//! Reading playlist files: detects the format of a file and parses its rows into a [`Playlist`].
//!
//! `serato.rs`, `rekordbox.rs`, and `formatted.rs` turn the rows of their format into tracks.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use anyhow::{Context, Result, anyhow};
use csv::{ByteRecord, Reader, ReaderBuilder, StringRecord};
use encoding_rs::WINDOWS_1252;
use encoding_rs_io::DecodeReaderBytes;

use super::playlist::Playlist;
use super::types::FileFormat;
use super::{formatted, rekordbox, serato, utils};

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
        let lines = read_txt_lines(text);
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
    /// A row that is not valid UTF-8 is read as Windows-1252, which other programs can save a CSV file in.
    ///
    /// # Errors
    /// Returns an error if the input cannot be read,
    /// or a Serato playlist is missing a required column or the playlist info row.
    pub fn from_csv_reader<R: Read>(input: R, path: &Path) -> Result<Self> {
        // Flexible parsing keeps rows that have fewer fields than the header
        let mut reader = ReaderBuilder::new().flexible(true).from_reader(input);

        // map each header name to the column index they correspond to in the data, for example:
        // {"name": 0, "artist": 1, "start time": 2}
        let header_map: BTreeMap<String, usize> = {
            let headers = decode_record(reader.byte_headers()?.clone());
            headers
                .iter()
                .enumerate()
                .map(|(index, value)| (value.to_string(), index))
                .collect()
        };

        log::trace!("CSV headers ({}): {:?}", header_map.keys().len(), header_map.keys());

        let data = map_track_data(&mut reader, &header_map)?;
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
}

/// Map track data to a dictionary (header key: track value).
///
/// # Errors
/// Returns an error if the input cannot be read to its end, since the missing rows would be lost without a notice.
fn map_track_data<R: Read>(
    reader: &mut Reader<R>,
    header_map: &BTreeMap<String, usize>,
) -> Result<Vec<BTreeMap<String, String>>> {
    reader
        .byte_records()
        .map(|result| {
            let record = decode_record(result.context("Failed to read a CSV row")?);
            let mut items: BTreeMap<String, String> = BTreeMap::new();
            // Rows can have fewer fields than the header, so missing values are empty
            for (name, index) in header_map {
                let value = record.get(*index).unwrap_or_default();
                items.insert(name.clone(), value.to_string());
            }
            Ok(items)
        })
        .collect()
}

/// Decode a CSV row from UTF-8, or from Windows-1252 when it is not valid UTF-8.
///
/// Windows-1252 has a character for every byte, so no row is left out.
fn decode_record(record: ByteRecord) -> StringRecord {
    StringRecord::from_byte_record(record).unwrap_or_else(|error| {
        let record = error.into_byte_record();
        let line = record.position().map_or(1, csv::Position::line);
        log::warn!("CSV line {line} is not valid UTF-8, reading it as Windows-1252");
        record
            .iter()
            .map(|field| WINDOWS_1252.decode_without_bom_handling(field).0)
            .collect()
    })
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
