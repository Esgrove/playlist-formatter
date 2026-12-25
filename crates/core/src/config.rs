//! User configuration file for `playfmt`.
//!
//! Reads `~/.config/playfmt.toml`, or the file named by the `PLAYFMT_CONFIG` environment variable,
//! and returns the defaults when the file does not exist.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::types::OutputFormat;

/// Environment variable that overrides the config file path.
pub const CONFIG_PATH_ENV: &str = "PLAYFMT_CONFIG";

/// Name of the config file in the user config directory.
const CONFIG_FILE_NAME: &str = "playfmt.toml";

/// Settings from the user config file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UserConfig {
    /// Default directory for saved playlists. A leading `~` expands to the home directory.
    pub save_dir: Option<PathBuf>,
    /// Output format to use when the command line does not give one.
    pub output_format: Option<OutputFormat>,
}

impl UserConfig {
    /// Load the user config from the active config file path.
    ///
    /// Returns the defaults when the config path cannot be resolved or the file does not exist.
    ///
    /// # Errors
    /// Returns an error if the config file cannot be read or has invalid content.
    pub fn load() -> Result<Self> {
        config_path().map_or_else(|| Ok(Self::default()), |path| Self::load_from(&path))
    }

    /// Load the user config from the given file.
    ///
    /// Returns the defaults when the file does not exist.
    ///
    /// # Errors
    /// Returns an error naming the file if it cannot be read or has invalid content.
    pub fn load_from(path: &Path) -> Result<Self> {
        match fs::read_to_string(path) {
            Ok(content) => {
                let config =
                    Self::parse(&content).with_context(|| format!("Failed to parse config file {}", path.display()))?;
                log::debug!("Config file {}: {config:?}", path.display());
                Ok(config)
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error).with_context(|| format!("Failed to read config file {}", path.display())),
        }
    }

    /// Parse the user config from TOML content.
    ///
    /// # Errors
    /// Returns an error if the content is not valid TOML or has unknown keys or invalid values.
    pub fn parse(content: &str) -> Result<Self> {
        let mut config: Self = toml::from_str(content).context("Invalid config")?;
        config.save_dir = config.save_dir.map(expand_home_dir);
        Ok(config)
    }
}

/// Get the active config file path: the `PLAYFMT_CONFIG` path when set, otherwise `~/.config/playfmt.toml`.
#[must_use]
pub fn config_path() -> Option<PathBuf> {
    env::var_os(CONFIG_PATH_ENV)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| home::home_dir().map(|home| home.join(".config").join(CONFIG_FILE_NAME)))
}

/// Replace a leading `~` in the path with the home directory.
fn expand_home_dir(path: PathBuf) -> PathBuf {
    match (path.strip_prefix("~"), home::home_dir()) {
        (Ok(rest), Some(home)) => home.join(rest),
        _ => path,
    }
}

#[cfg(test)]
mod test_user_config {
    use super::*;

    #[test]
    fn empty_content_gives_the_defaults() {
        assert_eq!(UserConfig::parse("").unwrap(), UserConfig::default());
    }

    #[test]
    fn parses_every_setting() {
        let config = UserConfig::parse("save_dir = \"/music/playlists\"\noutput_format = \"csv\"\n").unwrap();
        assert_eq!(
            config,
            UserConfig {
                save_dir: Some(PathBuf::from("/music/playlists")),
                output_format: Some(OutputFormat::Csv),
            }
        );
    }

    #[test]
    fn expands_the_home_directory() {
        let home = home::home_dir().unwrap();
        let config = UserConfig::parse("save_dir = \"~/Dropbox/DJ\"\n").unwrap();
        assert_eq!(config.save_dir, Some(home.join("Dropbox/DJ")));
    }

    #[test]
    fn rejects_unknown_keys() {
        let error = UserConfig::parse("unknown_key = true\n").unwrap_err();
        assert!(format!("{error:#}").contains("unknown_key"), "{error:#}");
    }

    #[test]
    fn rejects_an_unsupported_output_format() {
        let error = UserConfig::parse("output_format = \"mp3\"\n").unwrap_err();
        assert!(format!("{error:#}").contains("mp3"), "{error:#}");
    }

    #[test]
    fn missing_file_gives_the_defaults() {
        let directory = tempfile::tempdir().unwrap();
        let config = UserConfig::load_from(&directory.path().join("missing.toml")).unwrap();
        assert_eq!(config, UserConfig::default());
    }

    #[test]
    fn invalid_file_names_the_file_in_the_error() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("broken.toml");
        fs::write(&file, "save_dir = ").unwrap();
        let error = UserConfig::load_from(&file).unwrap_err();
        assert!(format!("{error:#}").contains("broken.toml"), "{error:#}");
    }
}
