//! Reading Serato DJ Pro CSV and TXT playlist exports.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::Context;
use jiff::SignedDuration;
use jiff::civil::{Date, DateTime, Time};

use super::playlist::Playlist;
use super::track::Track;
use super::types::{FileFormat, PlaylistType};
use super::utils;

/// Number of spaces that separate two columns in a Serato TXT header line.
const MIN_COLUMN_SEPARATOR_SPACES: usize = 2;

/// How far back a track start time can jump before it counts as the next day.
///
/// Tracks on two decks can start slightly out of order,
/// but a jump of over half a day back only happens when a set continues past midnight.
const MIDNIGHT_ROLLOVER_THRESHOLD: SignedDuration = SignedDuration::from_hours(12);

/// Date for the track times of a playlist that has no date.
const DEFAULT_PLAYLIST_DATE: Date = jiff::civil::date(1970, 1, 1);

/// Read a Serato CSV playlist file.
///
/// # Errors
/// Returns an error if there is no playlist info row.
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
///
/// # Errors
/// Returns an error if the header is missing the artist or name column, or there is no playlist info row.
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
pub fn parse_serato_playlist_info(data: &BTreeMap<String, String>) -> (String, Option<DateTime>) {
    let playlist_name = data
        .get("name")
        .map_or_else(String::new, std::string::ToString::to_string);
    // timestamp, for example "10.01.2019, 20.00.00 EET"
    let mut playlist_date = data
        .get("start time")
        .and_then(|time| DateTime::strptime("%d.%m.%Y, %H.%M.%S", strip_time_zone_abbreviation(time)).ok());
    if playlist_date.is_none() && !playlist_name.is_empty() {
        playlist_date = utils::extract_datetime_from_name(&playlist_name);
    }
    (playlist_name, playlist_date)
}

/// Parse Serato track data from dictionary
#[must_use]
pub fn parse_serato_tracks_from_data(data: &[BTreeMap<String, String>], playlist_date: Option<DateTime>) -> Vec<Track> {
    let mut current_date = playlist_date.map_or(DEFAULT_PLAYLIST_DATE, jiff::civil::DateTime::date);
    let mut previous_start = playlist_date;
    let mut initial_tracks: Vec<Track> = Vec::new();
    for row in data.iter().skip(1) {
        let start_time = parse_time(row, "start time").map(|time| {
            let mut start = current_date.to_datetime(time);
            // The rows only have times, so a jump far back in time means the set continued past midnight
            if previous_start.is_some_and(|previous| previous.duration_since(start) > MIDNIGHT_ROLLOVER_THRESHOLD) {
                current_date = current_date.tomorrow().unwrap_or(current_date);
                start = current_date.to_datetime(time);
            }
            start
        });
        if start_time.is_some() {
            previous_start = start_time;
        }
        let end_time = parse_time(row, "end time").map(|time| {
            let end = start_time
                .map_or(current_date, jiff::civil::DateTime::date)
                .to_datetime(time);
            // A track that ends before it starts was playing at midnight
            if start_time.is_some_and(|start| end < start) {
                end.tomorrow().unwrap_or(end)
            } else {
                end
            }
        });
        initial_tracks.push(parse_track_from_row(row, start_time, end_time));
    }
    fill_playtimes_from_next_start(&mut initial_tracks);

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
) -> (String, Option<DateTime>) {
    let (playlist_name, playlist_date) = parse_serato_playlist_info(info_row);
    let name = if playlist_name.is_empty() {
        file_name
    } else {
        playlist_name
    };
    let date = playlist_date.or_else(|| utils::extract_datetime_from_name(&name));
    (name, date)
}

/// Fill in the play time of tracks that only have a start time
/// with the time until the next track starts.
///
/// Older Serato exports have only the start time of each track.
/// The last track has no following start time, so its play time stays unknown.
fn fill_playtimes_from_next_start(tracks: &mut [Track]) {
    let next_starts: Vec<Option<DateTime>> = tracks
        .iter()
        .skip(1)
        .map(|track| track.start_time)
        .chain(std::iter::once(None))
        .collect();
    for (track, next_start) in tracks.iter_mut().zip(next_starts) {
        if track.play_time.is_some() || track.end_time.is_some() {
            continue;
        }
        if let (Some(start), Some(next)) = (track.start_time, next_start)
            && next > start
        {
            track.play_time = Some(next.duration_since(start));
        }
    }
}

/// Parse a time of day such as "16.04.53 EEST" from the given column of a Serato row.
fn parse_time(row: &BTreeMap<String, String>, column: &str) -> Option<Time> {
    row.get(column)
        .and_then(|value| Time::strptime("%H.%M.%S", strip_time_zone_abbreviation(value)).ok())
}

/// Remove the time zone abbreviation, such as "EEST", from the end of a Serato timestamp.
///
/// The playlists use local time, so the abbreviation is not needed to place the tracks in time.
fn strip_time_zone_abbreviation(value: &str) -> &str {
    let value = value.trim();
    value
        .rsplit_once(' ')
        .filter(|(_, zone)| !zone.is_empty() && zone.chars().all(|c| c.is_ascii_alphabetic()))
        .map_or(value, |(time, _)| time.trim_end())
}

/// Create a track from a Serato row and its already dated start and end times.
///
/// The play time comes from the playtime column when it has a value,
/// and otherwise from the difference of the end and start times.
fn parse_track_from_row(
    row: &BTreeMap<String, String>,
    start_time: Option<DateTime>,
    end_time: Option<DateTime>,
) -> Track {
    let play_time = row
        .get("playtime")
        .and_then(|value| Time::strptime("%H:%M:%S", value).ok())
        .map(|time| time.duration_since(Time::midnight()))
        .or_else(|| start_time.and_then(|start| end_time.map(|end| end.duration_since(start))));
    Track::new_with_time(
        row.get("artist").cloned().unwrap_or_default(),
        row.get("name").cloned().unwrap_or_default(),
        start_time,
        end_time,
        play_time,
    )
}
