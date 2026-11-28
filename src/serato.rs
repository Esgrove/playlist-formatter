use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::Context;
use chrono::{NaiveDate, NaiveDateTime, NaiveTime, TimeDelta, Timelike};

use super::playlist::Playlist;
use super::track::Track;
use super::types::{FileFormat, PlaylistType};
use super::utils;

/// Number of spaces that separate two columns in a Serato TXT header line.
const MIN_COLUMN_SEPARATOR_SPACES: usize = 2;

/// Read a Serato CSV playlist file.
pub fn read_serato_csv(path: &Path, data: &[BTreeMap<String, String>]) -> anyhow::Result<Playlist> {
    let info_row = data.first().context("Serato CSV has no playlist info row")?;
    let file_name = path
        .file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().to_string());
    let (playlist_name, playlist_date) = resolve_playlist_name_and_date(info_row, file_name);
    let tracks = parse_serato_tracks_from_data(data, playlist_date);
    let total_duration = utils::get_total_playtime(&tracks);
    let max_artist_length: usize = tracks.iter().map(Track::artist_length).max().unwrap_or(0);
    let max_title_length: usize = tracks.iter().map(Track::title_length).max().unwrap_or(0);
    let max_playtime_length: usize = utils::get_max_playtime_length(&tracks);

    Ok(Playlist {
        date: playlist_date,
        file: PathBuf::from(path),
        file_format: FileFormat::Csv,
        name: playlist_name,
        playlist_type: PlaylistType::Serato,
        tracks,
        max_artist_length,
        max_title_length,
        max_playtime_length,
        total_duration,
    })
}

/// Read data from a Serato txt playlist.
pub fn read_serato_txt(
    path: &Path,
    name: String,
    header: &BTreeMap<String, usize>,
    playlist_rows: &[BTreeMap<String, String>],
) -> anyhow::Result<Playlist> {
    let required_fields = ["artist", "name"];
    for field in required_fields {
        if !header.contains_key(field) {
            anyhow::bail!("Serato TXT missing required field: '{field}'")
        }
    }

    let info_row = playlist_rows.first().context("Serato TXT has no playlist info row")?;
    let (name, date) = resolve_playlist_name_and_date(info_row, name);
    let tracks = parse_serato_tracks_from_data(playlist_rows, date);
    let total_duration = utils::get_total_playtime(&tracks);
    let max_artist_length: usize = tracks.iter().map(Track::artist_length).max().unwrap_or(0);
    let max_title_length: usize = tracks.iter().map(Track::title_length).max().unwrap_or(0);
    let max_playtime_length: usize = utils::get_max_playtime_length(&tracks);

    Ok(Playlist {
        date,
        file: PathBuf::from(path),
        file_format: FileFormat::Txt,
        name,
        playlist_type: PlaylistType::Serato,
        tracks,
        max_artist_length,
        max_title_length,
        max_playtime_length,
        total_duration,
    })
}

/// Parse first row data from a Serato playlist.
///
/// This row should contain the playlist name and start datetime.
#[must_use]
pub fn parse_serato_playlist_info(data: &BTreeMap<String, String>) -> (String, Option<NaiveDateTime>) {
    let playlist_name = data
        .get("name")
        .map_or_else(String::new, std::string::ToString::to_string);
    // timestamp, for example "10.01.2019, 20.00.00 EET"
    let mut playlist_date = data
        .get("start time")
        .and_then(|time| NaiveDateTime::parse_from_str(time, "%d.%m.%Y, %H.%M.%S %Z").ok());
    if playlist_date.is_none() && !playlist_name.is_empty() {
        playlist_date = utils::extract_datetime_from_name(&playlist_name);
    }
    (playlist_name, playlist_date)
}

/// Parse Serato track data from dictionary
#[must_use]
pub fn parse_serato_tracks_from_data(
    data: &[BTreeMap<String, String>],
    playlist_date: Option<NaiveDateTime>,
) -> Vec<Track> {
    let start_date = playlist_date.unwrap_or_default().date();
    let initial_tracks: Vec<Track> = data
        .iter()
        .skip(1)
        .map(|row| parse_track_with_time_from_row(start_date, row))
        .collect();

    // Remove consecutive duplicates
    let mut deduped_tracks: Vec<Track> = Vec::new();
    for track in initial_tracks {
        if let Some(last_track) = deduped_tracks.last_mut()
            && *last_track == track
        {
            // Add playtime of duplicate track to previous
            *last_track += track.play_time;
            last_track.end_time = track.end_time;
            continue;
        }
        deduped_tracks.push(track);
    }

    deduped_tracks
}

/// Split the fixed-width lines of a Serato TXT export into column values.
///
/// The column positions come from the header line,
/// where columns are separated by runs of at least two spaces.
/// Positions count characters, since Serato pads the columns by characters, not bytes.
/// Divider lines are skipped, and every returned row has one value per header column.
#[must_use]
pub fn read_serato_txt_lines(lines: &[&str]) -> Vec<Vec<String>> {
    let Some(header_line) = lines.first() else {
        return Vec::new();
    };
    let column_starts = column_start_positions(header_line);
    lines
        .iter()
        .filter(|line| !is_divider_line(line))
        .map(|line| split_fixed_width_line(line, &column_starts))
        .collect()
}

/// Return true for a Serato TXT divider line, which consists of only dashes.
#[must_use]
pub fn is_divider_line(line: &str) -> bool {
    let trimmed = line.trim();
    !trimmed.is_empty() && trimmed.chars().all(|c| c == '-')
}

/// Get the character position where each column starts in a Serato TXT header line.
fn column_start_positions(header_line: &str) -> Vec<usize> {
    let mut starts = Vec::new();
    let mut spaces_before = usize::MAX;
    for (position, character) in header_line.chars().enumerate() {
        if character.is_whitespace() {
            spaces_before = spaces_before.saturating_add(1);
        } else {
            // A single space separates the words of a column name such as "start time"
            if spaces_before >= MIN_COLUMN_SEPARATOR_SPACES {
                starts.push(position);
            }
            spaces_before = 0;
        }
    }
    starts
}

/// Split one fixed-width line into the values starting at the given character positions.
fn split_fixed_width_line(line: &str, column_starts: &[usize]) -> Vec<String> {
    let characters: Vec<char> = line.chars().collect();
    column_starts
        .iter()
        .enumerate()
        .map(|(index, &start)| {
            let end = column_starts
                .get(index + 1)
                .copied()
                .unwrap_or(characters.len())
                .min(characters.len());
            characters
                .get(start..end)
                .map_or_default(|value| value.iter().collect::<String>().trim().to_string())
        })
        .collect()
}

/// Get the playlist name and date from the Serato playlist info row,
/// falling back to the file name for the name and to a date in the name for the date.
fn resolve_playlist_name_and_date(
    info_row: &BTreeMap<String, String>,
    file_name: String,
) -> (String, Option<NaiveDateTime>) {
    let (playlist_name, playlist_date) = parse_serato_playlist_info(info_row);
    let name = if playlist_name.is_empty() {
        file_name
    } else {
        playlist_name
    };
    let date = playlist_date.or_else(|| utils::extract_datetime_from_name(&name));
    (name, date)
}

fn parse_track_with_time_from_row(start_date: NaiveDate, row: &BTreeMap<String, String>) -> Track {
    let start_time: Option<NaiveDateTime> = row
        .get("start time")
        .and_then(|t| NaiveTime::parse_from_str(t, "%H.%M.%S %Z").ok())
        .map(|time| NaiveDateTime::new(start_date, time));

    let end_time: Option<NaiveDateTime> = row
        .get("end time")
        .and_then(|t| NaiveTime::parse_from_str(t, "%H.%M.%S %Z").ok())
        .map(|time| NaiveDateTime::new(start_date, time));

    let play_time = row.get("playtime").map_or_else(
        || start_time.and_then(|start| end_time.map(|end| end - start)),
        |t| {
            NaiveTime::parse_from_str(t, "%H:%M:%S").ok().and_then(|n| {
                let hours = TimeDelta::try_hours(i64::from(n.hour()))?;
                let minutes = TimeDelta::try_minutes(i64::from(n.minute()))?;
                let seconds = TimeDelta::try_seconds(i64::from(n.second()))?;
                Some(hours + minutes + seconds)
            })
        },
    );
    Track::new_with_time(
        row.get("artist").unwrap_or(&String::new()).clone(),
        row.get("name").unwrap_or(&String::new()).clone(),
        start_time,
        end_time,
        play_time,
    )
}
