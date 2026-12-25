//! Preferences of the app that persist between launches: the theme and the window size.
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
