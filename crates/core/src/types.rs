//! Enums for the playlist file formats, output formats, and playlist sources.

use std::str::FromStr;

use anyhow::anyhow;
use serde::Deserialize;
use strum_macros::{Display, EnumIter};

/// Playlist file type
#[derive(Debug, Clone, PartialEq, Eq, EnumIter, Display)]
pub enum FileFormat {
    /// Serato or Rekordbox text export.
    Txt,
    /// Serato CSV export, or a CSV file written by this program.
    Csv,
}

/// Export file type
#[derive(Debug, Clone, PartialEq, Eq, Default, EnumIter, Display, Deserialize)]
#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    /// Plain text with one "artist - title" line for each track
    Txt,
    /// Comma separated values with the track times
    Csv,
    /// Excel workbook with the track times
    #[default]
    Xlsx,
}

/// Which DJ software is the playlist from.
///
/// Each software has its own formatting style.
/// `Formatted` means it was already processed by this program.
#[derive(Debug, Clone, PartialEq, Eq, Display)]
pub enum PlaylistType {
    /// Rekordbox export.
    Rekordbox,
    /// Serato DJ Pro export.
    Serato,
    /// CSV file written by this program.
    Formatted,
}

/// Convert string to `FileFormat` enum
impl FromStr for FileFormat {
    type Err = anyhow::Error;
    fn from_str(input: &str) -> anyhow::Result<Self> {
        match input.to_lowercase().trim() {
            "csv" => Ok(Self::Csv),
            "txt" => Ok(Self::Txt),
            "" => Err(anyhow!("Can't convert empty string to file format")),
            _ => Err(anyhow!("Unsupported file format: '{input}'")),
        }
    }
}

/// Convert string to `OutputFormat` enum
impl FromStr for OutputFormat {
    type Err = anyhow::Error;
    fn from_str(input: &str) -> anyhow::Result<Self> {
        match input.to_lowercase().trim() {
            "csv" => Ok(Self::Csv),
            "txt" => Ok(Self::Txt),
            "xlsx" => Ok(Self::Xlsx),
            "" => Err(anyhow!("Can't convert empty string to file format")),
            _ => Err(anyhow!("Unsupported file format: '{input}'")),
        }
    }
}

impl OutputFormat {
    /// Get the lowercase file extension for this format, without the dot.
    #[must_use]
    pub fn to_extension(&self) -> String {
        self.to_string().to_lowercase()
    }
}

#[cfg(test)]
mod tests {
    use super::{FileFormat, OutputFormat};
    use std::str::FromStr;

    #[test]
    fn file_format_valid_format() {
        assert_eq!(FileFormat::from_str("csv").unwrap(), FileFormat::Csv);
        assert_eq!(FileFormat::from_str("CSV").unwrap(), FileFormat::Csv);
        assert_eq!(FileFormat::from_str("txt").unwrap(), FileFormat::Txt);
        assert_eq!(FileFormat::from_str("TXT").unwrap(), FileFormat::Txt);
    }

    #[test]
    fn file_format_unsupported_format() {
        let result = FileFormat::from_str("mp3");
        assert!(
            result.is_err(),
            "Expected an error for unsupported format, but got {result:?}"
        );
        if let Err(e) = result {
            assert_eq!(e.to_string(), "Unsupported file format: 'mp3'");
        }
    }

    #[test]
    fn file_format_empty_string() {
        let result = FileFormat::from_str("");
        assert!(
            result.is_err(),
            "Expected an error for empty string, but got {result:?}"
        );
        if let Err(e) = result {
            assert_eq!(e.to_string(), "Can't convert empty string to file format");
        }
    }

    #[test]
    fn output_format() {
        assert_eq!(OutputFormat::from_str("csv").unwrap(), OutputFormat::Csv);
        assert_eq!(OutputFormat::from_str("CSV").unwrap(), OutputFormat::Csv);
        assert_eq!(OutputFormat::from_str("txt").unwrap(), OutputFormat::Txt);
        assert_eq!(OutputFormat::from_str("TXT").unwrap(), OutputFormat::Txt);
        assert_eq!(OutputFormat::from_str("xlsx").unwrap(), OutputFormat::Xlsx);
        assert_eq!(OutputFormat::from_str("XLSX").unwrap(), OutputFormat::Xlsx);
    }
}
