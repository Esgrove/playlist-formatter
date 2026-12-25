//! Writing a playlist to a TXT, CSV, or XLSX file, and choosing the path of the file.

use std::env;
use std::error::Error;
use std::ffi::OsStr;
use std::fmt;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use anyhow::{Context, Result, anyhow};
use cli_tools_common::{append_extension_to_path, write_atomically};
use jiff::civil::DateTime;
use rust_xlsxwriter::{ColNum, Format, FormatAlign, FormatBorder, RowNum, Workbook, Worksheet};

use super::playlist::Playlist;
use super::types::OutputFormat;
use super::{formatted, utils};

/// Options for saving a playlist to a file.
#[derive(Debug, Clone, Default)]
pub struct SaveOptions {
    /// Output file name or path. An empty value uses the playlist name in the default directory.
    pub path: Option<String>,
    /// Default directory for the output file, used instead of the Dropbox or input file directory.
    pub save_dir: Option<PathBuf>,
    /// Put the output file in the default directory even when the path has a directory.
    pub use_default_dir: bool,
    /// Overwrite an existing output file.
    pub overwrite: bool,
    /// Output format to use when the path has no supported extension.
    pub format: OutputFormat,
}

/// The output file exists, and the save options do not allow overwriting it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputFileExistsError {
    /// Path of the existing file.
    pub path: PathBuf,
}

impl Error for OutputFileExistsError {}

impl fmt::Display for OutputFileExistsError {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        write!(formatter, "Output file already exists: {}", self.path.display())
    }
}

impl Playlist {
    /// Get output file path.
    #[must_use]
    pub fn get_output_file_path(&self, options: &SaveOptions) -> PathBuf {
        let default_save_dir = self.default_save_dir(options.save_dir.as_deref());

        let potential_path: Option<PathBuf> = options
            .path
            .as_ref()
            .map(|value| value.trim().to_string())
            .filter(|trimmed| !trimmed.is_empty())
            .map(PathBuf::from);

        let output_path = potential_path.map_or_else(
            || default_save_dir.join(utils::sanitize_file_name(&self.name)),
            |path| {
                if options.use_default_dir {
                    path.file_name()
                        .map(|filename| default_save_dir.join(filename))
                        .unwrap_or(path)
                } else {
                    path
                }
            },
        );

        if output_path
            .extension()
            .and_then(OsStr::to_str)
            .is_some_and(|ext| OutputFormat::from_str(ext).is_ok())
        {
            output_path
        } else {
            append_extension_to_path(&output_path, options.format.to_extension())
        }
    }

    /// Save the playlist to a file, and return the path of the file.
    ///
    /// # Errors
    /// Returns an [`OutputFileExistsError`] if the output file exists and overwriting is not enabled,
    /// and another error if the output file extension is not a supported output format or writing the file fails.
    pub fn save_to_file(&self, options: &SaveOptions) -> Result<PathBuf> {
        let path = self.get_output_file_path(options);
        log::info!("Saving to: {}", path.display());
        if path.is_file() {
            if !options.overwrite {
                return Err(OutputFileExistsError { path }.into());
            }
            log::info!("Overwriting existing file");
        }
        let extension = path
            .extension()
            .ok_or_else(|| anyhow!("Output file has no extension"))?
            .to_str()
            .ok_or_else(|| anyhow!("Output file extension cannot be converted to string"))?;
        self.write_file(&path, &OutputFormat::from_str(extension)?)?;
        Ok(path)
    }

    /// Write the playlist to the given path in the given format, replacing an existing file.
    ///
    /// A failed write leaves an existing file as it was, since the new content replaces it only once it is complete.
    ///
    /// # Errors
    /// Returns an error naming the file if the content cannot be formatted or written.
    pub fn write_file(&self, path: &Path, format: &OutputFormat) -> Result<()> {
        let content = match format {
            OutputFormat::Txt => self.to_txt().into_bytes(),
            OutputFormat::Csv => self.to_csv()?,
            OutputFormat::Xlsx => self.to_xlsx()?,
        };
        write_atomically(path, content).with_context(|| format!("Failed to write '{}'", path.display()))
    }

    /// Get the default save directory for the playlist output file.
    ///
    /// This uses the given save directory when there is one,
    /// then the Dropbox playlist directory if it exists on disk,
    /// and then the directory of the input file.
    /// Otherwise, returns an empty path so the file will go to the current working directory.
    #[must_use]
    pub fn default_save_dir(&self, save_dir: Option<&Path>) -> PathBuf {
        if let Some(directory) = save_dir {
            return directory.to_path_buf();
        }
        utils::dropbox_save_dir().unwrap_or_else(|| {
            dunce::canonicalize(&self.file).map_or_else(
                |error| {
                    log::error!("Failed to resolve full path to input file: {error}");
                    env::current_dir().unwrap_or_else(|_| PathBuf::new())
                },
                |path| {
                    path.parent().map_or_else(
                        || env::current_dir().unwrap_or_else(|_| PathBuf::new()),
                        Path::to_path_buf,
                    )
                },
            )
        })
    }

    /// Get the content of a formatted CSV file with the tracks.
    fn to_csv(&self) -> Result<Vec<u8>> {
        let time_format = self.track_time_format();
        let mut writer = csv::Writer::from_writer(Vec::new());
        writer.write_record(formatted::HEADER)?;
        for track in &self.tracks {
            let duration = track.play_time.map_or_else(String::new, utils::formatted_duration);
            let start_time = track
                .start_time
                .map_or_else(String::new, |t| t.strftime(time_format).to_string());
            let end_time = track
                .end_time
                .map_or_else(String::new, |t| t.strftime(time_format).to_string());
            writer.write_record([
                track.artist.clone(),
                formatted::SEPARATOR.to_string(),
                track.title.clone(),
                duration,
                start_time,
                end_time,
            ])?;
        }
        // Add total duration
        if let Some(t) = self.total_duration() {
            writer.write_record([
                String::new(),
                String::new(),
                String::new(),
                utils::formatted_duration(t),
                String::new(),
                String::new(),
            ])?;
        }
        writer
            .into_inner()
            .map_err(csv::IntoInnerError::into_error)
            .context("Failed to format the CSV content")
    }

    /// Get the content of an Excel file with the tracks.
    fn to_xlsx(&self) -> Result<Vec<u8>> {
        let mut workbook = Workbook::new();
        let sheet = workbook
            .add_worksheet()
            .set_name(utils::sanitize_sheet_name(&self.name))?;

        let header_format = Format::new()
            .set_bold()
            .set_border_bottom(FormatBorder::Medium)
            .set_background_color("C6E0B4");

        // Write header
        sheet.write_string_with_format(0, 0, "Artist", &header_format)?;
        sheet.write_string_with_format(0, 1, "", &header_format)?;
        sheet.write_string_with_format(0, 2, "Title", &header_format)?;
        sheet.write_string_with_format(0, 3, "Playtime", &header_format)?;
        sheet.write_string_with_format(0, 4, "Start Time", &header_format)?;
        sheet.write_string_with_format(0, 5, "End Time", &header_format)?;

        // Excel shows the numbers as durations and timestamps with these formats,
        // so the values can be summed and sorted in the spreadsheet
        let duration_format = Format::new().set_align(FormatAlign::Right).set_num_format("[h]:mm:ss");
        let datetime_format = Format::new().set_num_format(if self.date.is_some() {
            "yyyy.mm.dd hh:mm:ss"
        } else {
            "hh:mm:ss"
        });

        // Write tracks
        for (i, track) in self.tracks.iter().enumerate() {
            let row = RowNum::try_from(i + 1)?;
            sheet.write_string(row, 0, &track.artist)?;
            sheet.write_string(row, 1, formatted::SEPARATOR)?;
            sheet.write_string(row, 2, &track.title)?;
            if let Some(play_time) = track.play_time {
                sheet.write_number_with_format(row, 3, utils::excel_duration(play_time), &duration_format)?;
            }
            if let Some(start_time) = track.start_time {
                self.write_track_time(sheet, row, 4, start_time, &datetime_format)?;
            }
            if let Some(end_time) = track.end_time {
                self.write_track_time(sheet, row, 5, end_time, &datetime_format)?;
            }
        }

        // Add total duration at the end
        if let Some(total) = self.total_duration() {
            let total_row = RowNum::try_from(self.tracks.len() + 1)?;
            sheet.write_number_with_format(total_row, 3, utils::excel_duration(total), &duration_format)?;
        }

        sheet.autofit();

        workbook.save_to_buffer().context("Failed to format the Excel content")
    }

    /// Write a track start or end time to an Excel cell.
    ///
    /// The time has only the time of day when the playlist has no date,
    /// since the track times are then on the placeholder date.
    fn write_track_time(
        &self,
        sheet: &mut Worksheet,
        row: RowNum,
        column: ColNum,
        time: DateTime,
        format: &Format,
    ) -> Result<()> {
        if self.date.is_some() {
            sheet.write_datetime_with_format(row, column, time, format)?;
        } else {
            sheet.write_datetime_with_format(row, column, time.time(), format)?;
        }
        Ok(())
    }

    /// Get the format of the track start and end times in a formatted CSV.
    ///
    /// A playlist without a date has only the time of day, since the track times are then on the placeholder date.
    const fn track_time_format(&self) -> &'static str {
        if self.date.is_some() {
            formatted::DATETIME_FORMAT
        } else {
            formatted::TIME_FORMAT
        }
    }

    /// Get the content of a TXT file with one line for each track.
    fn to_txt(&self) -> String {
        let mut text = self.format_simple_playlist();
        if !text.is_empty() {
            text.push('\n');
        }
        text
    }
}
