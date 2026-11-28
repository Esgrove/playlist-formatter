use std::ffi::OsStr;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::string::String;
use std::sync::LazyLock;

use anyhow::Context;
use anyhow::Result;
use chrono::{NaiveDate, NaiveDateTime, TimeDelta};
use home::home_dir;
use regex::Regex;
use strum::IntoEnumIterator;

use super::track::Track;
use super::types::FileFormat;

/// Number of seconds in a day, the unit of Excel time values.
const SECONDS_PER_DAY: f64 = 86_400.0;

/// Maximum length of an Excel worksheet name in characters.
const MAX_SHEET_NAME_LENGTH: usize = 31;

/// Worksheet name to use when the playlist name has no valid characters left.
const DEFAULT_SHEET_NAME: &str = "Playlist";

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

/// Append extension to `PathBuf`, which is somehow missing completely from the standard lib :(
///
/// <https://internals.rust-lang.org/t/pathbuf-has-set-extension-but-no-add-extension-cannot-cleanly-turn-tar-to-tar-gz/14187/10>
pub fn append_extension_to_path(path: PathBuf, extension: impl AsRef<OsStr>) -> PathBuf {
    let mut os_string: OsString = path.into();
    os_string.push(".");
    os_string.push(extension);
    os_string.into()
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
        DEFAULT_SHEET_NAME.to_string()
    } else {
        sheet_name.to_string()
    }
}

/// Make a playlist name usable as a file name by replacing path separators
/// and the characters Windows does not allow in file names with a dash.
#[must_use]
pub fn sanitize_file_name(name: &str) -> String {
    replace_characters(name, &INVALID_FILE_NAME_CHARACTERS)
}

/// Get total playtime for a list of tracks
#[must_use]
pub fn get_total_playtime(tracks: &[Track]) -> Option<TimeDelta> {
    let mut sum = TimeDelta::try_seconds(0)?;
    for track in tracks {
        if let Some(duration) = track.play_time {
            sum += duration;
        }
    }
    if sum.is_zero() { None } else { Some(sum) }
}

/// Format duration as a string either as H:MM:SS or MM:SS depending on the duration.
#[must_use]
pub fn formatted_duration(duration: TimeDelta) -> String {
    let hours = duration.num_hours();
    let minutes = duration.num_minutes();
    let seconds = duration.num_seconds();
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
pub fn parse_duration(value: &str) -> Option<TimeDelta> {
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
    let duration = TimeDelta::try_hours(hours)?
        .checked_add(&TimeDelta::try_minutes(minutes)?)?
        .checked_add(&TimeDelta::try_seconds(seconds)?)?;
    Some(duration)
}

/// Convert a duration to an Excel time value, which counts days, so one hour is 1/24.
#[must_use]
#[allow(
    clippy::cast_precision_loss,
    reason = "play times are far below the 2^52 seconds where f64 loses precision"
)]
pub fn excel_duration(duration: TimeDelta) -> f64 {
    duration.num_seconds() as f64 / SECONDS_PER_DAY
}

pub fn extract_datetime_from_name(input: &str) -> Option<NaiveDateTime> {
    if let Some(caps) = RE_DD_MM_YYYY.captures(input) {
        let day = caps.get(1)?.as_str().parse::<u32>().ok()?;
        let month = caps.get(2)?.as_str().parse::<u32>().ok()?;
        let year = caps.get(3)?.as_str().parse::<i32>().ok()?;
        let date = NaiveDate::from_ymd_opt(year, month, day)?;
        return date.and_hms_opt(0, 0, 0);
    }
    if let Some(caps) = RE_YYYY_MM_DD.captures(input) {
        let year = caps.get(1)?.as_str().parse::<i32>().ok()?;
        let month = caps.get(2)?.as_str().parse::<u32>().ok()?;
        let day = caps.get(3)?.as_str().parse::<u32>().ok()?;
        let date = NaiveDate::from_ymd_opt(year, month, day)?;
        return date.and_hms_opt(0, 0, 0);
    }
    None
}

/// Get the DJ playlist directory path in Dropbox if it exists
#[must_use]
pub fn dropbox_save_dir() -> Option<PathBuf> {
    let path = if cfg!(target_os = "windows") {
        Some(dunce::simplified(Path::new("D:\\Dropbox\\DJ\\PLAYLIST")).to_path_buf())
    } else if let Some(mut home) = home_dir() {
        home.push("Dropbox/DJ/PLAYLIST");
        Some(home.clone())
    } else {
        None
    };
    path.filter(|p| p.is_dir())
}

/// Get the longest formatted track playtime length in number of chars.
#[must_use]
pub fn get_max_playtime_length(tracks: &[Track]) -> usize {
    tracks
        .iter()
        .map(|t| {
            formatted_duration(t.play_time.unwrap_or(TimeDelta::zero()))
                .chars()
                .count()
        })
        .max()
        .unwrap_or(0)
}

/// Get playlist format enum from the file extension.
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

/// Normalize a path that might not exist.
// Copied from Cargo
// https://github.com/rust-lang/cargo/blob/fede83ccf973457de319ba6fa0e36ead454d2e20/src/cargo/util/paths.rs#L61
#[must_use]
pub fn normalize_path(path: &Path) -> PathBuf {
    let mut components = path.components().peekable();
    let mut ret = if let Some(c @ std::path::Component::Prefix(..)) = components.peek().copied() {
        components.next();
        PathBuf::from(c.as_os_str())
    } else {
        PathBuf::new()
    };

    for component in components {
        match component {
            std::path::Component::Prefix(..) => unreachable!(),
            std::path::Component::RootDir => {
                ret.push(component.as_os_str());
            }
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                ret.pop();
            }
            std::path::Component::Normal(c) => {
                ret.push(c);
            }
        }
    }
    ret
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
    fn test_append_extension_to_path() {
        let path = PathBuf::from("/path/to/file");
        let result = append_extension_to_path(path, "csv");
        assert_eq!(result.to_str().unwrap(), "/path/to/file.csv");

        let path = PathBuf::from("/path/to/file-2024.01.01");
        let result = append_extension_to_path(path, "csv");
        assert_eq!(result.to_str().unwrap(), "/path/to/file-2024.01.01.csv");

        let path = PathBuf::from("14.5.2001");
        let result = append_extension_to_path(path, "txt");
        assert_eq!(result.to_str().unwrap(), "14.5.2001.txt");
    }

    #[test]
    fn test_get_total_playtime() {
        let tracks: Vec<Track> = Vec::new();
        assert_eq!(get_total_playtime(&tracks), None);
    }

    #[test]
    fn test_formatted_duration() {
        let duration = TimeDelta::try_seconds(59).unwrap();
        assert_eq!(formatted_duration(duration), "0:59");

        let duration = TimeDelta::try_seconds(77).unwrap();
        assert_eq!(formatted_duration(duration), "1:17");

        let duration = TimeDelta::try_minutes(45).unwrap();
        assert_eq!(formatted_duration(duration), "45:00");

        let duration = TimeDelta::try_minutes(60).unwrap();
        assert_eq!(formatted_duration(duration), "1:00:00");

        let duration = TimeDelta::try_minutes(31).unwrap() + TimeDelta::try_seconds(33).unwrap();
        assert_eq!(formatted_duration(duration), "31:33");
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
    }

    #[test]
    fn test_parse_duration() {
        assert_eq!(parse_duration("0:59"), TimeDelta::try_seconds(59));
        assert_eq!(parse_duration("7:06"), TimeDelta::try_seconds(426));
        assert_eq!(parse_duration("0:07:06"), TimeDelta::try_seconds(426));
        assert_eq!(parse_duration("1:00:00"), TimeDelta::try_hours(1));
        assert_eq!(parse_duration(" 45:00 "), TimeDelta::try_minutes(45));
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
            let duration = TimeDelta::try_seconds(seconds).unwrap();
            assert_eq!(parse_duration(&formatted_duration(duration)), Some(duration));
        }
    }

    #[test]
    fn test_excel_duration() {
        assert!((excel_duration(TimeDelta::try_hours(24).unwrap()) - 1.0).abs() < f64::EPSILON);
        assert!((excel_duration(TimeDelta::try_hours(6).unwrap()) - 0.25).abs() < f64::EPSILON);
        assert!((excel_duration(TimeDelta::try_seconds(426).unwrap()) - 426.0 / 86_400.0).abs() < f64::EPSILON);
        assert!(excel_duration(TimeDelta::zero()).abs() < f64::EPSILON);
    }

    #[test]
    fn test_extract_datetime_from_name() {
        let midnight = |year, month, day| NaiveDate::from_ymd_opt(year, month, day).unwrap().and_hms_opt(0, 0, 0);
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
