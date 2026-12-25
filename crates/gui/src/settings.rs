//! Preferences of the app that persist between launches: the theme, the window size, and the recent files.
//!
//! They are stored as JSON in the user data directory,
//! or in the directory that the `PLAYFMT_DATA_DIR` environment variable names.
//! A missing or unreadable file gives the defaults, so a broken file never stops the app from starting.
//! An unreadable file is kept beside the original with an `.invalid` suffix, so saving the defaults loses nothing.

use std::path::{Path, PathBuf};
use std::{env, fs, io};

use cli_tools_common::write_atomically;
use serde::{Deserialize, Serialize};

use crate::theme::ThemePreference;

/// Environment variable that overrides the data directory.
const DATA_DIRECTORY_ENV: &str = "PLAYFMT_DATA_DIR";

/// Name of the data directory in the user data directory of the system.
const DATA_DIRECTORY_NAME: &str = "playlist-formatter";

/// Name of the settings file in the data directory.
const SETTINGS_FILE_NAME: &str = "gui-settings.json";

/// Suffix of the backup of an unreadable settings file.
const INVALID_SUFFIX: &str = ".invalid";

/// Most recent files to remember.
const MAXIMUM_RECENT_FILES: usize = 10;

/// The settings with the file that stores them.
#[derive(Debug, Default)]
pub struct SettingsFile {
    /// The current settings. A change is stored with [`SettingsFile::save`].
    pub settings: Settings,
    /// Path of the settings file, or none when the system has no user data directory.
    path: Option<PathBuf>,
}

/// Preferences that persist between launches.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Which theme to use.
    pub theme: ThemePreference,
    /// Size of the window when the app last closed.
    pub window: Option<WindowSettings>,
    /// Files opened or saved lately, the latest first.
    pub recent_files: Vec<PathBuf>,
}

/// Size of the main window.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowSettings {
    /// Width in logical pixels, when the window is not maximized.
    pub width: f32,
    /// Height in logical pixels, when the window is not maximized.
    pub height: f32,
    /// Whether the window fills the screen.
    pub maximized: bool,
}

impl SettingsFile {
    /// Load the settings from the user data directory.
    pub fn load() -> Self {
        data_directory().map_or_else(Self::default, |directory| {
            Self::load_from(directory.join(SETTINGS_FILE_NAME))
        })
    }

    /// Load the settings from a file.
    ///
    /// A file that cannot be read is renamed with an `.invalid` suffix, and the defaults are used.
    pub fn load_from(path: PathBuf) -> Self {
        let settings = match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_else(|error| {
                keep_invalid_file(&path, &error.into());
                Settings::default()
            }),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Settings::default(),
            Err(error) => {
                keep_invalid_file(&path, &error);
                Settings::default()
            }
        };
        Self {
            settings,
            path: Some(path),
        }
    }

    /// Store the settings. A failure is only logged, since losing a preference must not interrupt the user.
    pub fn save(&self) {
        let Some(path) = &self.path else {
            return;
        };
        if let Err(error) = write(path, &self.settings) {
            log::error!("Failed to save the settings to {}: {error}", path.display());
        }
    }
}

impl Settings {
    /// Put a file first in the recent files, and drop the oldest one when there are too many.
    pub fn add_recent_file(&mut self, path: &Path) {
        self.remove_recent_file(path);
        self.recent_files.insert(0, path.to_path_buf());
        self.recent_files.truncate(MAXIMUM_RECENT_FILES);
    }

    /// Remove a file from the recent files.
    pub fn remove_recent_file(&mut self, path: &Path) {
        self.recent_files.retain(|recent| recent != path);
    }
}

/// Get the directory that holds the data of the app.
fn data_directory() -> Option<PathBuf> {
    env::var_os(DATA_DIRECTORY_ENV)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| dirs::data_dir().map(|directory| directory.join(DATA_DIRECTORY_NAME)))
}

/// Write the settings as JSON, creating the directory when needed.
fn write(path: &Path, settings: &Settings) -> io::Result<()> {
    if let Some(directory) = path.parent() {
        fs::create_dir_all(directory)?;
    }
    write_atomically(path, serde_json::to_string_pretty(settings)?)
}

/// Rename an unreadable settings file, so the next save does not replace what it held.
fn keep_invalid_file(path: &Path, error: &io::Error) {
    log::error!("Failed to read the settings from {}: {error}", path.display());
    let mut backup = path.as_os_str().to_owned();
    backup.push(INVALID_SUFFIX);
    if let Err(error) = fs::rename(path, &backup) {
        log::error!("Failed to keep the unreadable settings file: {error}");
    }
}

#[cfg(test)]
mod test_settings_file {
    use cli_tools_common::test_support::TempTree;

    use super::*;

    #[test]
    fn saved_settings_load_again() {
        let tree = TempTree::new();
        let path = tree.join("new/directory/settings.json");
        let mut file = SettingsFile::load_from(path.clone());
        assert_eq!(file.settings, Settings::default());

        file.settings.theme = ThemePreference::Light;
        file.settings.window = Some(WindowSettings {
            width: 1000.0,
            height: 700.5,
            maximized: true,
        });
        file.settings.add_recent_file(Path::new("set.csv"));
        file.save();
        assert_eq!(SettingsFile::load_from(path).settings, file.settings);
    }

    #[test]
    fn missing_and_unknown_keys_keep_the_rest() {
        let tree = TempTree::new();
        let path = tree.file_with("settings.json", r#"{"theme": "dark", "volume": 11}"#);
        let settings = SettingsFile::load_from(path).settings;
        assert_eq!(settings.theme, ThemePreference::Dark);
        assert_eq!(settings.window, None);
    }

    #[test]
    fn unreadable_file_is_kept_as_a_backup() {
        let tree = TempTree::new();
        let path = tree.file_with("settings.json", "{broken");
        let file = SettingsFile::load_from(path);
        assert_eq!(file.settings, Settings::default());
        file.save();
        assert_eq!(tree.read("settings.json.invalid"), "{broken");
        assert!(tree.read("settings.json").contains("theme"));
    }

    #[test]
    fn settings_without_a_path_are_not_saved() {
        SettingsFile::default().save();
    }
}

#[cfg(test)]
mod test_recent_files {
    use super::*;

    #[test]
    fn latest_file_is_first_and_listed_once() {
        let mut settings = Settings::default();
        for name in ["first.csv", "second.csv", "first.csv"] {
            settings.add_recent_file(Path::new(name));
        }
        assert_eq!(settings.recent_files, [Path::new("first.csv"), Path::new("second.csv")]);
        settings.remove_recent_file(Path::new("first.csv"));
        assert_eq!(settings.recent_files, [Path::new("second.csv")]);
    }

    #[test]
    fn oldest_files_are_dropped() {
        let mut settings = Settings::default();
        for number in 0..15 {
            settings.add_recent_file(Path::new(&format!("{number}.csv")));
        }
        assert_eq!(settings.recent_files.len(), MAXIMUM_RECENT_FILES);
        assert_eq!(settings.recent_files.last().unwrap(), Path::new("5.csv"));
    }
}
