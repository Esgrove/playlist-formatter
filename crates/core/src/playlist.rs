//! The playlist model: reading playlist files, printing them, and writing them as TXT, CSV, or XLSX.

use std::cmp::max;
use std::collections::BTreeMap;
use std::env;
use std::ffi::OsStr;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use anyhow::{Context, Result, anyhow};
use cli_tools_common::{append_extension_to_path, write_atomically};
use colored::Colorize;
use csv::{Reader, ReaderBuilder};
use encoding_rs_io::DecodeReaderBytes;
use jiff::SignedDuration;
use jiff::civil::DateTime;
use rust_xlsxwriter::{ColNum, Format, FormatAlign, FormatBorder, RowNum, Workbook, Worksheet};

use super::track::Track;
use super::types::{FileFormat, OutputFormat, PlaylistType};
use super::{formatted, rekordbox, serato, utils};

/// Holds imported playlist data
#[derive(Debug)]
pub struct Playlist {
    /// Date and start time of the playlist, from the playlist data or a date in its name.
    pub date: Option<DateTime>,
    /// File format the playlist was read from.
    pub file_format: FileFormat,
    /// Path of the playlist file.
    pub file: PathBuf,
    /// Playlist name, from the playlist data or the file name.
    pub name: String,
    /// DJ software the playlist comes from.
    pub playlist_type: PlaylistType,
    /// Played tracks in order, with consecutive duplicates merged.
    pub tracks: Vec<Track>,
}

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

impl Playlist {
    /// Initialize playlist from given filepath
    ///
    /// # Errors
    /// Returns an error if the file extension is not a supported playlist format,
    /// the file cannot be read, or its content is not a valid playlist.
    pub fn new(file: &Path) -> Result<Self> {
        match utils::playlist_format(file)? {
            FileFormat::Csv => {
                let reader =
                    File::open(file).with_context(|| format!("Failed to open CSV file: '{}'", file.display()))?;
                Self::from_csv_reader(reader, file)
            }
            FileFormat::Txt => {
                let reader =
                    File::open(file).with_context(|| format!("Failed to open TXT file: '{}'", file.display()))?;
                // Rekordbox encodes txt files in UTF-16 :(
                let mut decoder = DecodeReaderBytes::new(reader);
                let mut text = String::new();
                decoder.read_to_string(&mut text)?;
                Self::from_txt_str(&text, file)
            }
        }
    }

    /// Parse a TXT playlist from its decoded text content.
    ///
    /// This can be either a Rekordbox or Serato exported playlist.
    /// The `path` gives the playlist name and is stored in the playlist, but is not read.
    ///
    /// # Errors
    /// Returns an error if the content is empty, is not a Serato or Rekordbox playlist,
    /// or is missing a required column or the Serato playlist info row.
    pub fn from_txt_str(text: &str, path: &Path) -> Result<Self> {
        // The file reader strips the byte order mark, but content from other sources may still have it
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let lines = Self::read_txt_lines(text);
        log::trace!("Lines ({}):", lines.len());
        log::trace!("{lines:#?}");

        // Map each header name to the column index they correspond to in the data, for example:
        // {"#": 0, "Artist": 1, "Track Title": 2}
        let header_map: BTreeMap<String, usize> = {
            let headers = lines.first().context("Playlist file is empty")?;
            headers
                .iter()
                .enumerate()
                .map(|(index, value)| (value.clone(), index))
                .collect()
        };
        log::trace!("txt headers ({}): {:?}", header_map.keys().len(), header_map.keys());

        // Map track data to a dictionary (header key: track value)
        let data: Vec<BTreeMap<String, String>> = {
            lines
                .iter()
                .skip(1)
                .map(|line| {
                    let mut items: BTreeMap<String, String> = BTreeMap::new();
                    // header map contains the index of the value corresponding to the key
                    // Rows can have fewer columns than the header, so missing values are empty
                    for (key, index) in &header_map {
                        let value = line.get(*index).cloned().unwrap_or_default();
                        items.insert(key.clone(), value);
                    }
                    items
                })
                .collect()
        };

        log::trace!("Rows ({}):", data.len());
        for row in &data {
            log::trace!("{row:#?}");
        }

        // Drop the file extension from file name
        let name = path
            .with_extension("")
            .file_name()
            .ok_or_else(|| anyhow!("File name not found after dropping extension"))?
            .to_str()
            .ok_or_else(|| anyhow!("File name contains invalid Unicode"))?
            .to_string();

        // Check the playlist type
        if header_map.contains_key("name") {
            log::debug!("Detected Serato TXT");
            serato::read_serato_txt(path, name, &header_map, &data)
        } else if header_map.contains_key("#") {
            // Rekordbox txt: first line contains headers, line starts with '#'.
            log::debug!("Detected Rekordbox TXT");
            rekordbox::read_rekordbox_txt(path, name, &header_map, &data)
        } else {
            anyhow::bail!("Input file does not seem to be a valid Serato or Rekordbox txt playlist");
        }
    }

    /// Parse a CSV playlist from a reader.
    ///
    /// This can be either a Serato playlist or an already formatted file.
    /// The `path` gives the playlist name and is stored in the playlist, but is not read.
    ///
    /// # Errors
    /// Returns an error if the CSV header cannot be read,
    /// or a Serato playlist is missing a required column or the playlist info row.
    pub fn from_csv_reader<R: Read>(input: R, path: &Path) -> Result<Self> {
        // Flexible parsing keeps rows that have fewer fields than the header
        let mut reader = ReaderBuilder::new().flexible(true).from_reader(input);

        // map each header name to the column index they correspond to in the data, for example:
        // {"name": 0, "artist": 1, "start time": 2}
        let header_map: BTreeMap<String, usize> = {
            let headers = reader.headers()?;
            headers
                .iter()
                .enumerate()
                .map(|(index, value)| (value.to_string(), index))
                .collect()
        };

        log::trace!("CSV headers ({}): {:?}", header_map.keys().len(), header_map.keys());

        let data = Self::map_track_data(&mut reader, &header_map);
        log::trace!("Rows ({}):", data.len());
        for row in &data {
            log::trace!("{row:?}");
        }

        // Check if this is an already-formatted CSV
        let formatted_fields = ["Artist", "", "Title"];
        if formatted_fields.into_iter().all(|field| header_map.contains_key(field)) {
            Ok(formatted::read_formatted_csv(path, &data))
        } else {
            // This should be a Serato CSV
            let required_serato_fields = ["name", "artist"];
            for field in required_serato_fields {
                if !header_map.contains_key(field) {
                    anyhow::bail!("Serato CSV missing required field: '{field}'")
                }
            }
            serato::read_serato_csv(path, &data)
        }
    }

    /// Get the sum of the track play times,
    /// or `None` when no track has one or the sum is too large to represent.
    #[must_use]
    pub fn total_duration(&self) -> Option<SignedDuration> {
        self.tracks
            .iter()
            .filter_map(|track| track.play_time)
            .try_fold(SignedDuration::ZERO, |total, play_time| total.checked_add(play_time))
            .filter(|total| !total.is_zero())
    }

    /// Print playlist information (but not the tracks themselves)
    pub fn print_info(&self) {
        println!("Playlist: {}", self.name.green());
        println!("Filepath: {}", self.file.display());
        println!(
            "Format: {}, Type: {}, Date: {}",
            self.file_format.to_string().cyan(),
            self.playlist_type.to_string().cyan(),
            self.date.map_or_else(
                || "None".to_string().yellow(),
                |date| date.strftime("%Y.%m.%d %H:%M").to_string().magenta()
            )
        );
        print!("Tracks: {}", self.tracks.len());
        if let Some(duration) = self.total_duration() {
            print!(", Total duration: {}", utils::formatted_duration(duration));
            // Calculate average only if we have tracks
            if let Ok(track_count) = i64::try_from(self.tracks.len())
                && track_count > 0
            {
                let average = SignedDuration::from_secs(duration.as_secs() / track_count);
                print!(" (avg. {} per track)", utils::formatted_duration(average));
            }
        }
        println!("\n");
    }

    /// Print a simple playlist without any formatting.
    pub fn print_simple_playlist(&self) {
        for track in &self.tracks {
            println!("{track}");
        }
    }

    /// Print a simple playlist with track numbers.
    pub fn print_numbered_playlist(&self) {
        let index_width = self.tracks.len().to_string().chars().count();
        for (index, track) in self.tracks.iter().enumerate() {
            println!("{:>0index_width$}: {}", index + 1, track, index_width = index_width);
        }
    }

    /// Print a nicely formatted playlist.
    pub fn print_pretty_playlist(&self) {
        println!("{}", self.format_pretty_playlist());
    }

    /// Format the playlist as an aligned table with a header, track numbers, and play times when available.
    ///
    /// The play time column is left out when no track has a play time.
    #[must_use]
    pub fn format_pretty_playlist(&self) -> String {
        let index_width = self.tracks.len().to_string().chars().count();
        let artist_width = self.tracks.iter().map(Track::artist_length).max().unwrap_or(0);
        let title_width = self.tracks.iter().map(Track::title_length).max().unwrap_or(0);
        let play_times: Vec<String> = self
            .tracks
            .iter()
            .map(|track| track.play_time.map_or_else(String::new, utils::formatted_duration))
            .collect();
        let longest_playtime = play_times.iter().map(|text| text.chars().count()).max().unwrap_or(0);
        let has_playtime = longest_playtime > 0;
        let playtime_width = max(longest_playtime, "PLAYTIME".chars().count());

        let mut header = format!(
            "{:<index_width$}   {:<artist_width$}   {:<title_width$}",
            "#", "ARTIST", "TITLE",
        );
        if has_playtime {
            header = format!("{header}   {:>playtime_width$}", "PLAYTIME");
        }
        let divider = "-".repeat(header.chars().count());
        // Without the play time column, the padding of the last column would be left at the end of each line
        let header = header.trim_end().to_string();

        let mut lines = vec![header.bold().to_string(), divider.clone()];
        for (index, (track, playtime)) in self.tracks.iter().zip(&play_times).enumerate() {
            let mut line = format!(
                "{:>0index_width$}   {:<artist_width$}   {:<title_width$}",
                index + 1,
                track.artist,
                track.title,
            );
            if has_playtime {
                line = format!("{line}   {}", format!("{playtime:>playtime_width$}").green());
            }
            lines.push(line.trim_end().to_string());
        }
        lines.push(divider);
        lines.join("\n")
    }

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

    /// Write playlist to given file.
    ///
    /// A failed write leaves an existing file as it was, since the new content replaces it only once it is complete.
    ///
    /// # Errors
    /// Returns an error if the output file exists and overwriting is not enabled,
    /// the output file extension is not a supported output format, or writing the file fails.
    pub fn save_to_file(&self, options: &SaveOptions) -> Result<()> {
        let path = self.get_output_file_path(options);
        log::info!("Saving to: {}", path.display());
        if path.is_file() {
            if !options.overwrite {
                anyhow::bail!(
                    "Output file already exists: {}. Use the --force option to overwrite it",
                    path.display()
                );
            }
            log::info!("Overwriting existing file");
        }

        let extension = path
            .extension()
            .ok_or_else(|| anyhow!("Output file has no extension"))?
            .to_str()
            .ok_or_else(|| anyhow!("Output file extension cannot be converted to string"))?
            .to_lowercase();

        let content = match extension.as_str() {
            "csv" => self.to_csv()?,
            "txt" => self.to_txt().into_bytes(),
            "xlsx" => self.to_xlsx()?,
            _ => anyhow::bail!("Unsupported file extension"),
        };
        write_atomically(&path, content).with_context(|| format!("Failed to write '{}'", path.display()))
    }

    /// Return default save directory for the playlist output file.
    ///
    /// This uses the given save directory when there is one,
    /// then the Dropbox playlist directory if it exists on disk,
    /// and then the directory of the input file.
    /// Otherwise, returns an empty path so the file will go to the current working directory.
    fn default_save_dir(&self, save_dir: Option<&Path>) -> PathBuf {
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
        let mut text = String::new();
        for track in &self.tracks {
            text.push_str(&track.to_string());
            text.push('\n');
        }
        text
    }

    /// Map track data to a dictionary (header key: track value).
    fn map_track_data<R: Read>(
        reader: &mut Reader<R>,
        header_map: &BTreeMap<String, usize>,
    ) -> Vec<BTreeMap<String, String>> {
        reader
            .records()
            .filter_map(|result| match result {
                Ok(record) => Some(record),
                Err(error) => {
                    log::warn!("Skipping unreadable CSV row: {error}");
                    None
                }
            })
            .map(|record| {
                let mut items: BTreeMap<String, String> = BTreeMap::new();
                // Rows can have fewer fields than the header, so missing values are empty
                for (name, index) in header_map {
                    let value = record.get(*index).unwrap_or_default();
                    items.insert(name.clone(), value.to_string());
                }
                items
            })
            .collect()
    }

    /// Split txt content string to lines, and each line to separate items
    fn read_txt_lines(text: &str) -> Vec<Vec<String>> {
        // Blank lines, such as the ones at the end of a file, carry no data.
        let lines: Vec<&str> = text.lines().filter(|line| !line.trim().is_empty()).collect();

        // Check if this is a Serato txt: Serato has a divider on the second line
        if lines.get(1).is_some_and(|line| serato::is_divider_line(line)) {
            // Serato uses fixed-width columns, so keep the lines untrimmed for the column positions
            serato::read_serato_txt_lines(&lines)
        } else {
            // Rekordbox separates the columns with tabs
            lines
                .iter()
                .map(|line| line.split('\t').map(|value| value.trim().to_string()).collect())
                .collect()
        }
    }
}
