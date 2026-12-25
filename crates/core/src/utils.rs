//! Shared helpers for durations, the dates of track times, dates in playlist names, output paths, and file names.

use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::LazyLock;

use anyhow::Context;
use anyhow::Result;
use cli_tools_common::windows_file_name_problem;
use jiff::SignedDuration;
use jiff::civil::{Date, DateTime, Time};
use regex::Regex;
use strum::IntoEnumIterator;

use super::types::FileFormat;

/// Placeholder date for the track times of a playlist that has no date.
///
/// The tracks keep their times of day on this date,
/// so the play times can be calculated and the tracks stay in order.
/// The output has only the time of day for a playlist without a date.
pub const PLACEHOLDER_DATE: Date = jiff::civil::date(1970, 1, 1);

/// How far back a track start time can jump before it counts as the next day.
///
/// Tracks on two decks can start slightly out of order,
/// but a jump of over half a day back only happens when a set continues past midnight.
const NEXT_DAY_THRESHOLD: SignedDuration = SignedDuration::from_hours(12);

/// How far ahead a track start time can jump before it counts as the previous day.
///
/// A track on the other deck can start a moment before midnight, after one that starts past it.
/// The decks overlap for much less than an hour, so a shorter jump is a break in the set.
const PREVIOUS_DAY_THRESHOLD: SignedDuration = SignedDuration::from_hours(23);

/// Number of seconds in a day, the unit of Excel time values.
const SECONDS_PER_DAY: f64 = 86_400.0;

/// Maximum length of an Excel worksheet name in characters.
const MAX_SHEET_NAME_LENGTH: usize = 31;

/// Maximum length of a sanitized file name in bytes, which leaves room for the extension in the 255 byte limit.
const MAX_FILE_NAME_BYTES: usize = 200;

/// Worksheet and file name to use when the playlist name has no valid characters left.
const DEFAULT_PLAYLIST_NAME: &str = "Playlist";

/// Characters that Excel does not allow in a worksheet name.
const INVALID_SHEET_NAME_CHARACTERS: [char; 7] = ['[', ']', ':', '*', '?', '/', '\\'];

/// Characters that are path separators or not allowed in Windows file names.
const INVALID_FILE_NAME_CHARACTERS: [char; 9] = ['/', '\\', '<', '>', ':', '"', '|', '?', '*'];

static RE_DD_MM_YYYY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(\d{1,2})\.(\d{1,2})\.(\d{4})").expect("Failed to create regex pattern for dd.mm.yyyy")
});
static RE_YYYY_MM_DD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(\d{4})\.(\d{1,2})\.(\d{1,2})").expect("Failed to create regex pattern for yyyy.mm.dd")
});

/// Gives the times of day of the tracks in a playlist their dates.
///
/// Most playlist files have only the time of day for each track, so the date comes from the tracks before it.
#[derive(Debug, Clone)]
pub(crate) struct TrackCalendar {
    /// Date of the latest track.
    date: Date,
    /// Date of the first track. No track is before it.
    first_date: Option<Date>,
    /// Start time of the latest track, or of the playlist before the first one.
    previous_start: Option<DateTime>,
}

impl TrackCalendar {
    /// Start from the date of the playlist, or from the placeholder date when it is unknown.
    pub(crate) fn new(playlist_date: Option<DateTime>) -> Self {
        Self {
            date: playlist_date.map_or(PLACEHOLDER_DATE, DateTime::date),
            first_date: None,
            previous_start: playlist_date,
        }
    }

    /// Get the start time of the next track from its time of day.
    pub(crate) fn start_at(&mut self, time: Time) -> DateTime {
        if let Some(previous) = self.previous_start {
            let jump = self.date.to_datetime(time).duration_since(previous);
            let has_earlier_date = self.first_date.is_some_and(|first| self.date > first);
            if jump < -NEXT_DAY_THRESHOLD {
                self.date = self.date.tomorrow().unwrap_or(self.date);
            } else if jump > PREVIOUS_DAY_THRESHOLD && has_earlier_date {
                self.date = self.date.yesterday().unwrap_or(self.date);
            }
        }
        let start = self.date.to_datetime(time);
        self.continue_from(start);
        start
    }

    /// Continue from a track whose start time already has a date.
    pub(crate) fn continue_from(&mut self, start: DateTime) {
        self.date = start.date();
        self.first_date.get_or_insert(self.date);
        self.previous_start = Some(start);
    }

    /// Get the end time of the latest track from its time of day and its start time, when that is known.
    pub(crate) fn end_at(&self, time: Time, start: Option<DateTime>) -> DateTime {
        let end = start.map_or(self.date, DateTime::date).to_datetime(time);
        // A track that ends before it starts was playing at midnight
        if start.is_some_and(|start| end < start) {
            end.tomorrow().unwrap_or(end)
        } else {
            end
        }
    }
}

/// Make a playlist name valid as an Excel worksheet name.
///
/// Replaces the characters Excel does not allow with a dash,
/// removes the apostrophes Excel does not allow at either end,
/// and truncates the name to the 31 character limit.
#[must_use]
pub fn sanitize_sheet_name(name: &str) -> String {
    let replaced = replace_characters(name, &INVALID_SHEET_NAME_CHARACTERS);
    let truncated: String = replaced
        .trim_matches(|c: char| c == '\'' || c.is_whitespace())
        .chars()
        .take(MAX_SHEET_NAME_LENGTH)
        .collect();
    let sheet_name = truncated.trim_end_matches(|c: char| c == '\'' || c.is_whitespace());
    if sheet_name.is_empty() {
        DEFAULT_PLAYLIST_NAME.to_string()
    } else {
        sheet_name.to_string()
    }
}

/// Make a playlist name usable as a file name without its extension on every platform.
///
/// Replaces path separators, control characters, and the characters Windows does not allow with a dash,
/// and removes spaces from both ends and dots from the end.
/// Puts an underscore before a device name that Windows reserves, such as "NUL" or "COM1",
/// shortens a name that is too long, and uses "Playlist" when nothing is left.
#[must_use]
pub fn sanitize_file_name(name: &str) -> String {
    let replaced: String = replace_characters(name, &INVALID_FILE_NAME_CHARACTERS)
        .chars()
        .map(|c| if c.is_control() { '-' } else { c })
        .collect();
    let mut file_name = String::new();
    for character in replaced.trim_start().chars() {
        if file_name.len() + character.len_utf8() > MAX_FILE_NAME_BYTES {
            break;
        }
        file_name.push(character);
    }
    let file_name = file_name.trim_end_matches(|c: char| c == '.' || c.is_whitespace());
    if file_name.is_empty() {
        DEFAULT_PLAYLIST_NAME.to_string()
    } else if windows_file_name_problem(file_name).is_some() {
        // Only a reserved device name is left as a problem after the replacements above
        format!("_{file_name}")
    } else {
        file_name.to_string()
    }
}

/// Format duration as a string either as H:MM:SS or MM:SS depending on the duration.
#[must_use]
pub fn formatted_duration(duration: SignedDuration) -> String {
    let hours = duration.as_hours();
    let minutes = duration.as_mins();
    let seconds = duration.as_secs();
    if seconds > 0 {
        if minutes >= 60 {
            format!("{}:{:02}:{:02}", hours, minutes % 60, seconds % 60)
        } else {
            format!("{}:{:02}", minutes, seconds % 60)
        }
    } else {
        String::new()
    }
}

/// Parse a duration written as H:MM:SS or M:SS, the formats `formatted_duration` writes.
///
/// Returns `None` for an empty or invalid value.
#[must_use]
pub fn parse_duration(value: &str) -> Option<SignedDuration> {
    let parts: Vec<i64> = value
        .trim()
        .split(':')
        .map(|part| part.parse::<i64>().ok().filter(|number| *number >= 0))
        .collect::<Option<Vec<i64>>>()?;
    let (hours, minutes, seconds) = match parts.as_slice() {
        [minutes, seconds] => (0, *minutes, *seconds),
        [hours, minutes, seconds] if *minutes < 60 => (*hours, *minutes, *seconds),
        _ => return None,
    };
    if seconds >= 60 {
        return None;
    }
    let duration = SignedDuration::try_from_hours(hours)?
        .checked_add(SignedDuration::try_from_mins(minutes)?)?
        .checked_add(SignedDuration::from_secs(seconds))?;
    Some(duration)
}

/// Parse the total time of a playlist, written as H:MM:SS or with units such as "2h" or "1h 30min".
///
/// Returns `None` for an invalid value and for one shorter than a second.
/// A value such as "2:00" is not valid, since it could mean either hours or minutes.
#[must_use]
pub fn parse_total_duration(value: &str) -> Option<SignedDuration> {
    let value = value.trim();
    let duration = if value.contains(':') {
        parse_duration(value).filter(|_| value.matches(':').count() == 2)
    } else {
        value.parse().ok()
    };
    duration.filter(|duration| duration.as_secs() > 0)
}

/// Convert a duration to an Excel time value, which counts days, so one hour is 1/24.
#[must_use]
pub fn excel_duration(duration: SignedDuration) -> f64 {
    duration.as_secs() as f64 / SECONDS_PER_DAY
}

/// Find a date written as dd.mm.yyyy or yyyy.mm.dd in a playlist name, and return it at midnight.
#[must_use]
pub fn extract_datetime_from_name(input: &str) -> Option<DateTime> {
    if let Some(caps) = RE_DD_MM_YYYY.captures(input) {
        let day = caps.get(1)?.as_str().parse::<i8>().ok()?;
        let month = caps.get(2)?.as_str().parse::<i8>().ok()?;
        let year = caps.get(3)?.as_str().parse::<i16>().ok()?;
        let date = Date::new(year, month, day).ok()?;
        return Some(date.to_datetime(Time::midnight()));
    }
    if let Some(caps) = RE_YYYY_MM_DD.captures(input) {
        let year = caps.get(1)?.as_str().parse::<i16>().ok()?;
        let month = caps.get(2)?.as_str().parse::<i8>().ok()?;
        let day = caps.get(3)?.as_str().parse::<i8>().ok()?;
        let date = Date::new(year, month, day).ok()?;
        return Some(date.to_datetime(Time::midnight()));
    }
    None
}

/// Replace the date in a playlist name with the given text, or return `None` when the name has no date.
///
/// This replaces the date that `extract_datetime_from_name` finds.
#[must_use]
pub fn replace_date_in_name(input: &str, date: &str) -> Option<String> {
    extract_datetime_from_name(input)?;
    let pattern = if RE_DD_MM_YYYY.is_match(input) {
        &RE_DD_MM_YYYY
    } else {
        &RE_YYYY_MM_DD
    };
    Some(pattern.replace(input, regex::NoExpand(date)).into_owned())
}

/// Get the DJ playlist directory path in Dropbox if it exists
#[must_use]
pub fn dropbox_save_dir() -> Option<PathBuf> {
    let path = if cfg!(target_os = "windows") {
        Some(dunce::simplified(Path::new("D:\\Dropbox\\DJ\\PLAYLIST")).to_path_buf())
    } else if let Some(mut home) = dirs::home_dir() {
        home.push("Dropbox/DJ/PLAYLIST");
        Some(home.clone())
    } else {
        None
    };
    path.filter(|p| p.is_dir())
}

/// Get playlist format enum from the file extension.
///
/// # Errors
/// Returns an error if the file has no extension or the extension is not a supported playlist format.
pub fn playlist_format(file: &Path) -> Result<FileFormat> {
    let extension: &str = match file.extension() {
        None => {
            anyhow::bail!(
                "Input file has no file extension: '{}'. Supported file types are: {}",
                file.display(),
                FileFormat::iter()
                    .map(|f| f.to_string())
                    .collect::<Vec<String>>()
                    .join(", ")
            )
        }
        Some(ext) => ext.to_str().context("Failed to parse file extension")?,
    };
    FileFormat::from_str(extension)
}

/// Replace each of the given characters in the input with a dash.
fn replace_characters(input: &str, characters: &[char]) -> String {
    input
        .chars()
        .map(|c| if characters.contains(&c) { '-' } else { c })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_formatted_duration() {
        let duration = SignedDuration::from_secs(59);
        assert_eq!(formatted_duration(duration), "0:59");

        let duration = SignedDuration::from_secs(77);
        assert_eq!(formatted_duration(duration), "1:17");

        let duration = SignedDuration::from_mins(45);
        assert_eq!(formatted_duration(duration), "45:00");

        let duration = SignedDuration::from_mins(60);
        assert_eq!(formatted_duration(duration), "1:00:00");

        let duration = SignedDuration::from_mins(31) + SignedDuration::from_secs(33);
        assert_eq!(formatted_duration(duration), "31:33");
    }

    #[test]
    fn test_parse_total_duration() {
        for value in ["2:00:00", " 2h ", "120min", "1h 60m", "7200s"] {
            assert_eq!(
                parse_total_duration(value),
                Some(SignedDuration::from_hours(2)),
                "{value}"
            );
        }
        for value in ["", "2", "2:00", "0:00:00", "0h", "-2h", "1:99:00", "long"] {
            assert_eq!(parse_total_duration(value), None, "{value}");
        }
    }

    #[test]
    fn test_sanitize_sheet_name() {
        assert_eq!(sanitize_sheet_name("Serato 30.3.2023"), "Serato 30.3.2023");
        assert_eq!(sanitize_sheet_name("Part [1/2]: Live?"), "Part -1-2-- Live-");
        assert_eq!(sanitize_sheet_name("'Quoted'"), "Quoted");
        assert_eq!(sanitize_sheet_name(""), "Playlist");
        assert_eq!(sanitize_sheet_name("  ''  "), "Playlist");

        let long_name = "Ääni ".repeat(10);
        let sheet_name = sanitize_sheet_name(&long_name);
        assert_eq!(sheet_name.chars().count(), 31);
        assert!(long_name.starts_with(&sheet_name));
    }

    #[test]
    fn test_sanitize_file_name() {
        assert_eq!(sanitize_file_name("Serato 30.3.2023"), "Serato 30.3.2023");
        assert_eq!(sanitize_file_name("Part 1/2"), "Part 1-2");
        assert_eq!(sanitize_file_name(r"A\B:C*D?"), "A-B-C-D-");
        assert_eq!(sanitize_file_name("Tab\there"), "Tab-here");
    }

    #[test]
    fn test_sanitize_file_name_avoids_windows_device_names() {
        assert_eq!(sanitize_file_name("NUL"), "_NUL");
        assert_eq!(sanitize_file_name("com1"), "_com1");
        assert_eq!(sanitize_file_name("Aux.8.3.2024"), "_Aux.8.3.2024");
        assert_eq!(sanitize_file_name("Nuloja"), "Nuloja");
    }

    #[test]
    fn test_sanitize_file_name_always_has_a_name() {
        assert_eq!(sanitize_file_name(""), "Playlist");
        assert_eq!(sanitize_file_name("  "), "Playlist");
        assert_eq!(sanitize_file_name(" Mix. "), "Mix");
    }

    #[test]
    fn test_sanitize_file_name_limits_the_length() {
        let name = sanitize_file_name(&"Ääni ".repeat(100));
        assert!(name.len() <= MAX_FILE_NAME_BYTES, "{}", name.len());
        assert!(name.starts_with("Ääni Ääni"));
    }

    #[test]
    fn test_parse_duration() {
        assert_eq!(parse_duration("0:59"), Some(SignedDuration::from_secs(59)));
        assert_eq!(parse_duration("7:06"), Some(SignedDuration::from_secs(426)));
        assert_eq!(parse_duration("0:07:06"), Some(SignedDuration::from_secs(426)));
        assert_eq!(parse_duration("1:00:00"), Some(SignedDuration::from_hours(1)));
        assert_eq!(parse_duration(" 45:00 "), Some(SignedDuration::from_mins(45)));
        assert_eq!(parse_duration(""), None);
        assert_eq!(parse_duration("abc"), None);
        assert_eq!(parse_duration("1:60"), None);
        assert_eq!(parse_duration("1:60:00"), None);
        assert_eq!(parse_duration("-1:00"), None);
        assert_eq!(parse_duration("1:2:3:4"), None);
    }

    #[test]
    fn test_parse_duration_reads_formatted_duration() {
        for seconds in [1, 59, 60, 61, 599, 3599, 3600, 3661, 36_000] {
            let duration = SignedDuration::from_secs(seconds);
            assert_eq!(parse_duration(&formatted_duration(duration)), Some(duration));
        }
    }

    #[test]
    fn test_excel_duration() {
        assert!((excel_duration(SignedDuration::from_hours(24)) - 1.0).abs() < f64::EPSILON);
        assert!((excel_duration(SignedDuration::from_hours(6)) - 0.25).abs() < f64::EPSILON);
        assert!((excel_duration(SignedDuration::from_secs(426)) - 426.0 / 86_400.0).abs() < f64::EPSILON);
        assert!(excel_duration(SignedDuration::ZERO).abs() < f64::EPSILON);
    }

    #[test]
    fn test_extract_datetime_from_name() {
        let midnight = |year, month, day| Some(jiff::civil::date(year, month, day).at(0, 0, 0, 0));
        assert_eq!(extract_datetime_from_name("Basso 13.12.2018"), midnight(2018, 12, 13));
        assert_eq!(extract_datetime_from_name("SUBRHYTHM 8.3.2024"), midnight(2024, 3, 8));
        assert_eq!(
            extract_datetime_from_name("rekordbox-2020.12.20"),
            midnight(2020, 12, 20)
        );
        assert_eq!(extract_datetime_from_name("Linko 2018.04.07 #2"), midnight(2018, 4, 7));
        assert_eq!(extract_datetime_from_name("32.13.2020"), None);
        assert_eq!(extract_datetime_from_name("rekordbox"), None);
        assert_eq!(extract_datetime_from_name(""), None);
    }
}
