//! Property tests for the playlist parsers and formatting helpers.
//!
//! The parsers read files exported by other programs,
//! so they must return an error for any malformed content instead of panicking.
//! Set `PROPTEST_CASES` to change the number of cases for each property.

use std::fmt::Write;
use std::path::Path;

use cli_tools_common::test_support::TempTree;
use cli_tools_common::{file_name_problem, windows_file_name_problem};
use jiff::SignedDuration;
use jiff::civil::{DateTime, date};
use proptest::prelude::*;

use playlist_formatter::playlist::Playlist;
use playlist_formatter::serato;
use playlist_formatter::track::Track;
use playlist_formatter::utils;
use playlist_formatter::write::SaveOptions;

/// Column widths of the Serato TXT export in `tests/files/serato.txt`, in characters.
const SERATO_TXT_COLUMN_WIDTHS: [usize; 6] = [36, 17, 29, 29, 13, 9];

/// Serato TXT header column names.
const SERATO_TXT_COLUMNS: [&str; 7] = ["name", "artist", "start time", "end time", "playtime", "deck", "notes"];

/// Pad each value to its Serato TXT column width in characters and join them into one line.
fn serato_txt_line(values: &[String]) -> String {
    let mut line = String::new();
    for (index, value) in values.iter().enumerate() {
        match SERATO_TXT_COLUMN_WIDTHS.get(index) {
            Some(width) => write!(line, "{value:<width$}").expect("write to a string"),
            None => line.push_str(value),
        }
    }
    line.trim_end().to_string()
}

/// A Serato TXT value that fits its column with room for the column separator:
/// words of letters, including non-ASCII ones, separated by single spaces.
fn serato_value(max_length: usize) -> impl Strategy<Value = String> {
    proptest::collection::vec("[a-zA-Z0-9ÄÖÅäöåéñÑ#&()]{1,8}", 0..4).prop_map(move |words| {
        let value = words.join(" ");
        let truncated: String = value.chars().take(max_length).collect();
        truncated.trim_end().to_string()
    })
}

/// One row of Serato TXT values, each fitting its column.
fn serato_row() -> impl Strategy<Value = Vec<String>> {
    let column_values: Vec<_> = SERATO_TXT_COLUMN_WIDTHS
        .iter()
        .map(|width| serato_value(width - 2).boxed())
        .chain(std::iter::once(serato_value(20).boxed()))
        .collect();
    column_values
}

/// A track with any text, with times within a week and to the second, as the formatted CSV stores them.
fn track() -> impl Strategy<Value = Track> {
    let time = || proptest::option::of((0_i64..604_800).prop_map(playlist_time));
    let play_time = proptest::option::of((1_i64..100_000).prop_map(SignedDuration::from_secs));
    ("\\PC{0,20}", "\\PC{0,20}", time(), time(), play_time)
        .prop_map(|(artist, title, start, end, play_time)| Track::new_with_time(artist, title, start, end, play_time))
}

/// The time the given number of seconds after the start of the test playlist.
fn playlist_time(seconds: i64) -> DateTime {
    date(2024, 3, 8).at(18, 0, 0, 0) + SignedDuration::from_secs(seconds)
}

proptest! {
    #[test]
    fn formatted_csv_keeps_every_track(tracks in proptest::collection::vec(track(), 0..8)) {
        let csv = "name,artist,start time\nParty,,\"8.3.2024, 18.00.00 EET\"\n";
        let mut playlist = Playlist::from_csv_reader(csv.as_bytes(), Path::new("party.csv")).unwrap();
        playlist.tracks = tracks;
        let directory = TempTree::new();
        let output = directory.join("Party 8.3.2024.csv");
        let options = SaveOptions { path: Some(output.display().to_string()), ..SaveOptions::default() };
        playlist.save_to_file(&options).unwrap();

        let read = Playlist::new(&output).unwrap();
        prop_assert_eq!(read.tracks.len(), playlist.tracks.len());
        for (read, written) in read.tracks.iter().zip(&playlist.tracks) {
            prop_assert_eq!(&read.artist, &written.artist);
            prop_assert_eq!(&read.title, &written.title);
            prop_assert_eq!(read.start_time, written.start_time);
            prop_assert_eq!(read.end_time, written.end_time);
            prop_assert_eq!(read.play_time, written.play_time);
        }
    }

    #[test]
    fn parse_duration_reads_formatted_duration(seconds in 1_i64..1_000_000) {
        let duration = SignedDuration::from_secs(seconds);
        prop_assert_eq!(utils::parse_duration(&utils::formatted_duration(duration)), Some(duration));
    }

    #[test]
    fn parse_duration_never_panics(value in "\\PC{0,20}") {
        let _ = utils::parse_duration(&value);
    }

    #[test]
    fn extract_datetime_from_name_never_panics(name in "\\PC{0,40}|[0-9.]{0,20}") {
        let _ = utils::extract_datetime_from_name(&name);
    }

    #[test]
    fn sanitized_file_names_work_on_every_platform(name in "\\PC{0,300}|[ .]{0,5}|(CON|nul|Com1|LPT9)[ .a]{0,3}|\\s{0,3}[a-z\\x00-\\x1f]{0,5}") {
        let file_name = format!("{}.xlsx", utils::sanitize_file_name(&name));
        prop_assert_eq!(windows_file_name_problem(&file_name), None);
        prop_assert_eq!(file_name_problem(&file_name), None);
    }

    #[test]
    fn serato_txt_lines_split_back_into_their_values(rows in proptest::collection::vec(serato_row(), 1..5)) {
        let header: Vec<String> = SERATO_TXT_COLUMNS.iter().map(ToString::to_string).collect();
        let header_line = serato_txt_line(&header);
        let divider = "-".repeat(header_line.chars().count());
        let mut lines = vec![header_line, divider.clone()];
        for row in &rows {
            lines.push(serato_txt_line(row));
            lines.push(divider.clone());
        }
        let lines: Vec<&str> = lines.iter().map(String::as_str).filter(|line| !line.trim().is_empty()).collect();

        let split = serato::read_serato_txt_lines(&lines);
        let expected_rows: Vec<&Vec<String>> = rows.iter().filter(|row| row.iter().any(|value| !value.is_empty())).collect();
        prop_assert_eq!(split.len(), expected_rows.len() + 1);
        prop_assert_eq!(&split[0], &header);
        for (values, expected) in split.iter().skip(1).zip(expected_rows) {
            prop_assert_eq!(values, expected);
        }
    }

    #[test]
    fn serato_txt_lines_have_one_value_per_header_column(lines in proptest::collection::vec("\\PC{0,80}", 1..6)) {
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        let split = serato::read_serato_txt_lines(&lines);
        if let Some(header) = split.first() {
            for row in &split {
                prop_assert_eq!(row.len(), header.len());
            }
        }
    }

    #[test]
    fn txt_parsing_never_panics(text in "(\\PC{0,40}[\\t\\n]?){0,30}") {
        let _ = Playlist::from_txt_str(&text, Path::new("fuzz.txt"));
    }

    #[test]
    fn csv_parsing_never_panics(content in proptest::collection::vec(any::<u8>(), 0..400)) {
        let _ = Playlist::from_csv_reader(content.as_slice(), Path::new("fuzz.csv"));
    }

    #[test]
    fn serato_csv_like_parsing_never_panics(
        rows in proptest::collection::vec(proptest::collection::vec("[0-9.:, A-Za-z]{0,12}", 0..6), 0..8)
    ) {
        let mut content = String::from("name,artist,start time,end time,playtime\n");
        for row in rows {
            content.push_str(&row.join(","));
            content.push('\n');
        }
        let _ = Playlist::from_csv_reader(content.as_bytes(), Path::new("serato 8.3.2024.csv"));
    }
}
