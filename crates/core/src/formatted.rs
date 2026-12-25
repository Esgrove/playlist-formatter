//! Reading formatted CSV playlists, written by this program or by the legacy Python version.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use jiff::civil::{DateTime, Time};

use super::playlist::Playlist;
use super::track::Track;
use super::types::{FileFormat, PlaylistType};
use super::utils::{self, TrackCalendar};

/// Format of the start and end times this program writes to a formatted CSV.
pub const DATETIME_FORMAT: &str = "%Y.%m.%d %H:%M:%S";

/// Format of the start and end times this program writes to a formatted CSV for a playlist without a date,
/// and of the start times in formatted CSV files from the legacy Python version.
pub const TIME_FORMAT: &str = "%H:%M:%S";

/// Column names of the formatted CSV this program writes.
///
/// The column without a name separates the artist from the title.
pub const HEADER: [&str; 6] = ["Artist", "", "Title", "Playtime", "Start time", "End time"];

/// Value of the column between the artist and the title on every track row.
pub const SEPARATOR: &str = "-";

/// Read a formatted CSV playlist file.
///
/// Reads both the files this program writes, with the "Playtime", "Start time", and "End time" columns,
/// and the files of the legacy Python version, which have only the time of day as the start time.
#[must_use]
pub fn read_formatted_csv(path: &Path, data: &[BTreeMap<String, String>]) -> Playlist {
    let playlist_name = path
        .file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().to_string());

    let name_date = utils::extract_datetime_from_name(&playlist_name);
    let tracks = parse_formatted_tracks_from_data(data, name_date);
    let playlist_date = name_date.or_else(|| {
        tracks
            .iter()
            .find_map(|track| track.start_time)
            .filter(|start| start.date() != utils::PLACEHOLDER_DATE)
    });

    Playlist {
        date: playlist_date,
        file: PathBuf::from(path),
        file_format: FileFormat::Csv,
        name: playlist_name,
        playlist_type: PlaylistType::Formatted,
        tracks,
    }
}

/// Parse track data from dictionary.
///
/// A track can have only an artist or a title, or neither of them.
/// The total play time row at the end is skipped, since it has no separator between the artist and the title.
/// A time with only the time of day gets its date from the tracks before it,
/// starting from the playlist date, or from the placeholder date when the date is unknown.
#[must_use]
pub fn parse_formatted_tracks_from_data(
    data: &[BTreeMap<String, String>],
    playlist_date: Option<DateTime>,
) -> Vec<Track> {
    let mut calendar = TrackCalendar::new(playlist_date);
    let mut tracks: Vec<Track> = Vec::new();
    for row in data {
        let artist = row.get("Artist").cloned().unwrap_or_default();
        let title = row.get("Title").cloned().unwrap_or_default();
        let is_track = !artist.is_empty() || !title.is_empty() || row.get("").is_some_and(|value| value == SEPARATOR);
        if !is_track {
            continue;
        }
        let play_time = row.get("Playtime").and_then(|value| utils::parse_duration(value));
        let start_time = row
            .get("Start time")
            .and_then(|value| parse_start_time(value, &mut calendar));
        let end_time = row
            .get("End time")
            .and_then(|value| parse_end_time(value, &calendar, start_time));
        tracks.push(Track::new_with_time(artist, title, start_time, end_time, play_time));
    }
    tracks
}

/// Parse a start time that is a full timestamp or a time of day, and continue the calendar from it.
fn parse_start_time(value: &str, calendar: &mut TrackCalendar) -> Option<DateTime> {
    if let Some(start) = parse_timestamp(value) {
        calendar.continue_from(start);
        return Some(start);
    }
    parse_time_of_day(value).map(|time| calendar.start_at(time))
}

/// Parse an end time that is a full timestamp or a time of day.
fn parse_end_time(value: &str, calendar: &TrackCalendar, start_time: Option<DateTime>) -> Option<DateTime> {
    parse_timestamp(value).or_else(|| parse_time_of_day(value).map(|time| calendar.end_at(time, start_time)))
}

/// Parse a time with its date.
fn parse_timestamp(value: &str) -> Option<DateTime> {
    DateTime::strptime(DATETIME_FORMAT, value.trim()).ok()
}

/// Parse a time without a date.
fn parse_time_of_day(value: &str) -> Option<Time> {
    Time::strptime(TIME_FORMAT, value.trim()).ok()
}
