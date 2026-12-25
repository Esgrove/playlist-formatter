//! Integration tests that parse playlist content and the fixtures in `tests/files`, and write output files.

#![expect(
    clippy::panic_in_result_fn,
    reason = "tests return Result to use the question mark operator, and their assertions are what they test"
)]

use std::fmt::Write;
#[cfg(unix)]
use std::fs::File;
#[cfg(unix)]
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use cli_tools_common::test_support::TempTree;
use jiff::SignedDuration;
use jiff::civil::{Time, date, time};

use playlist_formatter::playlist::Playlist;
use playlist_formatter::track::DEFAULT_PLAY_TIME;
use playlist_formatter::types::{FileFormat, OutputFormat, PlaylistType};
use playlist_formatter::write::{OutputFileExistsError, SaveOptions};

/// Path to the `tests/files` directory.
static TEST_FILES_DIR: LazyLock<PathBuf> =
    LazyLock::new(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("files"));

/// Rekordbox TXT content with two tracks, as it looks after decoding the UTF-16 export.
const REKORDBOX_TXT: &str =
    "#\tTrack Title\tArtist\tBPM\n1\tFirst Song\tFirst Artist\t120.00\n2\tSecond Song\tSecond Artist\t121.00\n";

/// Serato CSV content with the playlist info row and two tracks.
const SERATO_CSV: &str = "\"name\",\"artist\",\"start time\",\"end time\",\"playtime\"
\"Serato 30.3.2023\",\"\",\"30.3.2023, 16.04.53 EEST\",\"\",\"\"
\"First Song\",\"First Artist\",\"16.04.53 EEST\",\"16.05.22 EEST\",\"00:00:29\"
\"Second Song\",\"Second Artist\",\"16.05.22 EEST\",\"16.06.09 EEST\",\"00:00:47\"
";

/// Column widths of the Serato TXT export in `tests/files/serato.txt`, in characters.
const SERATO_TXT_COLUMN_WIDTHS: [usize; 6] = [36, 17, 29, 29, 13, 9];

#[test]
fn test_dir() {
    assert!(TEST_FILES_DIR.is_dir());
}

#[test]
fn test_serato_csv() -> anyhow::Result<()> {
    let test_file_path = TEST_FILES_DIR.join("serato.csv");
    assert!(
        test_file_path.is_file(),
        "File does not exist: {}",
        test_file_path.display()
    );
    let playlist = Playlist::new(&test_file_path)?;
    assert_eq!(playlist.file_format, FileFormat::Csv);
    assert_eq!(playlist.name, "Serato 30.3.2023".to_string());
    assert_eq!(playlist.playlist_type, PlaylistType::Serato);
    assert_eq!(playlist.tracks.len(), 4);
    assert_eq!(playlist.date, Some(date(2023, 3, 30).at(16, 4, 53, 0)));
    Ok(())
}

#[test]
fn test_serato_txt() -> anyhow::Result<()> {
    let test_file_path = TEST_FILES_DIR.join("serato.txt");
    assert!(
        test_file_path.is_file(),
        "File does not exist: {}",
        test_file_path.display()
    );
    let playlist = Playlist::new(&test_file_path)?;
    assert_eq!(playlist.file_format, FileFormat::Txt);
    assert_eq!(playlist.name, "Serato 30.3.2023".to_string());
    assert_eq!(playlist.playlist_type, PlaylistType::Serato);
    assert_eq!(playlist.tracks.len(), 4);
    assert_eq!(playlist.date, Some(date(2023, 3, 30).at(16, 4, 53, 0)));
    Ok(())
}

#[test]
fn test_rekordbox_txt() -> anyhow::Result<()> {
    let test_file_path = TEST_FILES_DIR.join("rekordbox.txt");
    assert!(
        test_file_path.is_file(),
        "File does not exist: {}",
        test_file_path.display()
    );
    let playlist = Playlist::new(&test_file_path)?;
    assert_eq!(playlist.file_format, FileFormat::Txt);
    assert_eq!(playlist.name, "rekordbox".to_string());
    assert_eq!(playlist.playlist_type, PlaylistType::Rekordbox);
    assert_eq!(playlist.tracks.len(), 28);
    assert_eq!(playlist.date, None);
    Ok(())
}

#[test]
fn test_rekordbox_txt_with_date() -> anyhow::Result<()> {
    let test_file_path = TEST_FILES_DIR.join("rekordbox-2020.12.20.txt");
    assert!(
        test_file_path.is_file(),
        "File does not exist: {}",
        test_file_path.display()
    );
    let playlist = Playlist::new(&test_file_path)?;
    assert_eq!(playlist.file_format, FileFormat::Txt);
    assert_eq!(playlist.name, "rekordbox-2020.12.20".to_string());
    assert_eq!(playlist.playlist_type, PlaylistType::Rekordbox);
    assert_eq!(playlist.tracks.len(), 28);
    assert_eq!(playlist.date, Some(date(2020, 12, 20).at(0, 0, 0, 0)));
    Ok(())
}

#[test]
fn test_formatted_csv() -> anyhow::Result<()> {
    let test_file_path = TEST_FILES_DIR.join("formatted.csv");
    assert!(
        test_file_path.is_file(),
        "File does not exist: {}",
        test_file_path.display()
    );
    let playlist = Playlist::new(&test_file_path)?;
    assert_eq!(playlist.file_format, FileFormat::Csv);
    assert_eq!(playlist.playlist_type, PlaylistType::Formatted);
    assert_eq!(playlist.date, None);
    assert_eq!(playlist.tracks.len(), 24);
    Ok(())
}

#[test]
fn empty_txt_is_an_error() {
    assert!(Playlist::from_txt_str("", Path::new("empty.txt")).is_err());
}

#[test]
fn header_only_rekordbox_txt_has_no_tracks() -> anyhow::Result<()> {
    let playlist = Playlist::from_txt_str("#\tTrack Title\tArtist\n", Path::new("header.txt"))?;
    assert_eq!(playlist.tracks.len(), 0);
    Ok(())
}

#[test]
fn rekordbox_txt_with_trailing_blank_lines() -> anyhow::Result<()> {
    let text = format!("{REKORDBOX_TXT}\n\n");
    let playlist = Playlist::from_txt_str(&text, Path::new("rekordbox.txt"))?;
    assert_eq!(playlist.tracks.len(), 2);
    Ok(())
}

#[test]
fn rekordbox_txt_row_with_missing_columns() -> anyhow::Result<()> {
    let text = "#\tTrack Title\tArtist\tBPM\n1\tFirst Song\tFirst Artist\t120.00\n2\tSecond Song\n";
    let playlist = Playlist::from_txt_str(text, Path::new("rekordbox.txt"))?;
    assert_eq!(playlist.tracks.len(), 2);
    assert_eq!(playlist.tracks[1].title, "Second Song");
    assert_eq!(playlist.tracks[1].artist, "");
    Ok(())
}

#[test]
fn header_only_serato_csv_is_an_error() {
    let csv = "\"name\",\"artist\",\"start time\"\n";
    assert!(Playlist::from_csv_reader(csv.as_bytes(), Path::new("serato.csv")).is_err());
}

#[test]
fn serato_csv_row_with_missing_fields_is_kept() -> anyhow::Result<()> {
    let csv = format!("{SERATO_CSV}\"Third Song\",\"Third Artist\"\n");
    let playlist = Playlist::from_csv_reader(csv.as_bytes(), Path::new("serato.csv"))?;
    assert_eq!(playlist.tracks.len(), 3);
    assert_eq!(playlist.tracks[2].title, "Third Song");
    assert_eq!(playlist.tracks[2].artist, "Third Artist");
    Ok(())
}

#[test]
fn csv_rows_that_are_not_valid_utf8_are_read_as_windows_1252() -> anyhow::Result<()> {
    // Only the second track is not valid UTF-8, so the others keep their characters
    let formatted =
        b"Artist,,Title,Playtime\nH\xc3\xa4rk\xc3\xb6,-,One,1:00\nMy\xf6,-,Two \x96 Live,2:00\nC,-,Three,3:00\n";
    let playlist = Playlist::from_csv_reader(&formatted[..], Path::new("set.csv"))?;
    let tracks: Vec<String> = playlist.tracks.iter().map(ToString::to_string).collect();
    assert_eq!(tracks, ["Härkö - One", "Myö - Two – Live", "C - Three"]);
    assert_eq!(playlist.total_duration(), Some(SignedDuration::from_mins(6)));

    let serato = b"name,artist,start time\nJuhlay\xf6 8.3.2024,,\nOne,A,20.00.00 EET\nY\xf6,B,20.05.00 EET\n";
    let playlist = Playlist::from_csv_reader(&serato[..], Path::new("set.csv"))?;
    let tracks: Vec<String> = playlist.tracks.iter().map(ToString::to_string).collect();
    assert_eq!(playlist.name, "Juhlayö 8.3.2024");
    assert_eq!(playlist.date, Some(date(2024, 3, 8).at(0, 0, 0, 0)));
    assert_eq!(tracks, ["A - One", "B - Yö"]);
    Ok(())
}

#[test]
fn csv_header_that_is_not_valid_utf8_is_read() -> anyhow::Result<()> {
    let csv = b"name,artist,lis\xe4tieto\nParty,,\nOne,A,x\n";
    let playlist = Playlist::from_csv_reader(&csv[..], Path::new("set.csv"))?;
    assert_eq!(playlist.tracks.len(), 1);
    Ok(())
}

#[test]
fn csv_read_error_is_not_a_shorter_playlist() {
    /// Fails every read, like a disk that is disconnected.
    struct FailingReader;
    impl std::io::Read for FailingReader {
        fn read(&mut self, _buffer: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("disconnected"))
        }
    }
    let input = std::io::Read::chain(SERATO_CSV.as_bytes(), FailingReader);
    let error = Playlist::from_csv_reader(input, Path::new("serato.csv")).unwrap_err();
    assert!(format!("{error:#}").contains("disconnected"), "{error:#}");
}

/// Format one Serato TXT line by padding each value to its column width in characters.
fn serato_txt_line(values: [&str; 7]) -> String {
    let mut line = String::new();
    for (value, width) in values.iter().zip(SERATO_TXT_COLUMN_WIDTHS) {
        write!(line, "{value:<width$}").expect("write to a string");
    }
    line.push_str(values[6]);
    line.trim_end().to_string()
}

/// Build Serato TXT content from the info row and track rows, with the divider lines Serato writes.
fn serato_txt(rows: &[[&str; 7]]) -> String {
    let header = serato_txt_line(["name", "artist", "start time", "end time", "playtime", "deck", "notes"]);
    let divider = "-".repeat(header.chars().count());
    let mut lines = vec![header, divider.clone()];
    for row in rows {
        lines.push(serato_txt_line(*row));
        lines.push(divider.clone());
    }
    lines.join("\n")
}

#[test]
fn serato_txt_with_non_ascii_values() -> anyhow::Result<()> {
    let text = serato_txt(&[
        [
            "Serato 30.3.2023",
            "",
            "30.3.2023, 16.04.53 EEST",
            "",
            "00:01:16",
            "",
            "",
        ],
        [
            "Doctor Love (Clivillés Edit)",
            "Beyoncé & Ñandú",
            "16.04.53 EEST",
            "16.05.22 EEST",
            "00:00:29",
            "1",
            "",
        ],
        ["Ääni", "Ölö", "16.05.22 EEST", "16.06.09 EEST", "00:00:47", "2", "note"],
    ]);
    let playlist = Playlist::from_txt_str(&text, Path::new("serato.txt"))?;
    assert_eq!(playlist.tracks.len(), 2);
    assert_eq!(playlist.tracks[0].title, "Doctor Love (Clivillés Edit)");
    assert_eq!(playlist.tracks[0].artist, "Beyoncé & Ñandú");
    assert_eq!(playlist.tracks[0].play_time, Some(SignedDuration::from_secs(29)));
    assert_eq!(playlist.tracks[1].title, "Ääni");
    assert_eq!(playlist.tracks[1].artist, "Ölö");
    assert_eq!(playlist.tracks[1].play_time, Some(SignedDuration::from_secs(47)));
    Ok(())
}

#[test]
fn serato_txt_with_empty_first_column() -> anyhow::Result<()> {
    let text = serato_txt(&[
        [
            "Serato 30.3.2023",
            "",
            "30.3.2023, 16.04.53 EEST",
            "",
            "00:00:29",
            "",
            "",
        ],
        [
            "",
            "Nameless Artist",
            "16.04.53 EEST",
            "16.05.22 EEST",
            "00:00:29",
            "",
            "",
        ],
    ]);
    let playlist = Playlist::from_txt_str(&text, Path::new("serato.txt"))?;
    assert_eq!(playlist.tracks.len(), 1);
    assert_eq!(playlist.tracks[0].title, "");
    assert_eq!(playlist.tracks[0].artist, "Nameless Artist");
    Ok(())
}

#[test]
fn serato_txt_with_byte_order_mark() -> anyhow::Result<()> {
    let text = format!(
        "\u{feff}{}",
        serato_txt(&[
            [
                "Serato 30.3.2023",
                "",
                "30.3.2023, 16.04.53 EEST",
                "",
                "00:00:29",
                "",
                ""
            ],
            ["Song", "Artist", "16.04.53 EEST", "16.05.22 EEST", "00:00:29", "", ""],
        ])
    );
    let playlist = Playlist::from_txt_str(&text, Path::new("serato.txt"))?;
    assert_eq!(playlist.playlist_type, PlaylistType::Serato);
    assert_eq!(playlist.tracks.len(), 1);
    Ok(())
}

#[test]
fn serato_txt_track_times_use_the_date_from_the_file_name() -> anyhow::Result<()> {
    let text = serato_txt(&[
        ["", "", "", "", "00:00:29", "", ""],
        ["Song", "Artist", "16.04.53 EEST", "16.05.22 EEST", "00:00:29", "", ""],
    ]);
    let playlist = Playlist::from_txt_str(&text, Path::new("party 8.3.2024.txt"))?;
    let date = date(2024, 3, 8);
    assert_eq!(playlist.name, "party 8.3.2024");
    assert_eq!(playlist.date.map(jiff::civil::DateTime::date), Some(date));
    let track = &playlist.tracks[0];
    assert_eq!(track.start_time, Some(date.at(16, 4, 53, 0)));
    assert_eq!(track.end_time, Some(date.at(16, 5, 22, 0)));
    Ok(())
}

#[test]
fn serato_csv_uses_the_file_name_without_a_playlist_name() -> anyhow::Result<()> {
    let csv = "\"name\",\"artist\",\"start time\",\"end time\",\"playtime\"
\"\",\"\",\"\",\"\",\"\"
\"Song\",\"Artist\",\"16.04.53 EEST\",\"16.05.22 EEST\",\"00:00:29\"
";
    let playlist = Playlist::from_csv_reader(csv.as_bytes(), Path::new("party 8.3.2024.csv"))?;
    let date = date(2024, 3, 8);
    assert_eq!(playlist.name, "party 8.3.2024");
    assert_eq!(playlist.date.map(jiff::civil::DateTime::date), Some(date));
    assert_eq!(playlist.tracks[0].start_time, Some(date.at(16, 4, 53, 0)));
    Ok(())
}

#[test]
fn serato_csv_without_a_date_writes_only_the_track_times_of_day() -> anyhow::Result<()> {
    let csv = "\"name\",\"artist\",\"start time\",\"end time\"
\"Late\",\"\",\"\",\"\"
\"Before\",\"Artist\",\"23.55.00 EET\",\"23.58.00 EET\"
\"Across\",\"Artist\",\"23.58.00 EET\",\"00.02.00 EET\"
";
    let playlist = Playlist::from_csv_reader(csv.as_bytes(), Path::new("late.csv"))?;
    assert_eq!(playlist.date, None);

    let before = &playlist.tracks[0];
    assert_eq!(
        before.start_time.map(jiff::civil::DateTime::time),
        Some(time(23, 55, 0, 0))
    );
    assert_eq!(
        before.end_time.map(jiff::civil::DateTime::time),
        Some(time(23, 58, 0, 0))
    );
    assert_eq!(before.play_time, Some(SignedDuration::from_mins(3)));

    let across = &playlist.tracks[1];
    assert_eq!(
        across.start_time.map(jiff::civil::DateTime::time),
        Some(time(23, 58, 0, 0))
    );
    assert_eq!(across.end_time.map(jiff::civil::DateTime::time), Some(time(0, 2, 0, 0)));
    assert_eq!(across.play_time, Some(SignedDuration::from_mins(4)));

    let directory = TempTree::new();
    let output = directory.join("late formatted.csv");
    playlist.save_to_file(&SaveOptions {
        path: Some(output.display().to_string()),
        format: OutputFormat::Csv,
        ..SaveOptions::default()
    })?;
    let written = std::fs::read_to_string(&output)?;
    assert!(written.contains("Artist,-,Before,3:00,23:55:00,23:58:00"), "{written}");
    assert!(written.contains("Artist,-,Across,4:00,23:58:00,00:02:00"), "{written}");

    let formatted = Playlist::new(&output)?;
    assert_eq!(formatted.date, None);
    for (read, original) in formatted.tracks.iter().zip(&playlist.tracks) {
        assert_eq!(
            read.start_time.map(jiff::civil::DateTime::time),
            original.start_time.map(jiff::civil::DateTime::time)
        );
        assert_eq!(read.play_time, original.play_time, "{read}");
    }
    Ok(())
}

#[test]
fn serato_csv_crossing_midnight() -> anyhow::Result<()> {
    let csv = "\"name\",\"artist\",\"start time\",\"end time\"
\"Late 13.12.2018\",\"\",\"13.12.2018, 23.55.00 EET\",\"\"
\"Before\",\"Artist\",\"23.55.00 EET\",\"23.58.00 EET\"
\"Across\",\"Artist\",\"23.58.00 EET\",\"00.02.00 EET\"
\"After\",\"Artist\",\"00.02.00 EET\",\"00.05.30 EET\"
";
    let playlist = Playlist::from_csv_reader(csv.as_bytes(), Path::new("late.csv"))?;
    let day = date(2018, 12, 13);
    let next_day = date(2018, 12, 14);

    let before = &playlist.tracks[0];
    assert_eq!(before.start_time, Some(day.at(23, 55, 0, 0)));
    assert_eq!(before.play_time, Some(SignedDuration::from_mins(3)));

    let across = &playlist.tracks[1];
    assert_eq!(across.start_time, Some(day.at(23, 58, 0, 0)));
    assert_eq!(across.end_time, Some(next_day.at(0, 2, 0, 0)));
    assert_eq!(across.play_time, Some(SignedDuration::from_mins(4)));

    let after = &playlist.tracks[2];
    assert_eq!(after.start_time, Some(next_day.at(0, 2, 0, 0)));
    assert_eq!(after.end_time, Some(next_day.at(0, 5, 30, 0)));
    assert_eq!(after.play_time, Some(SignedDuration::from_secs(210)));

    assert_eq!(playlist.total_duration(), Some(SignedDuration::from_secs(630)));
    Ok(())
}

#[test]
fn serato_csv_overlapping_decks_stay_on_the_same_day() -> anyhow::Result<()> {
    // The second deck can start a moment before the track on the first deck that was loaded earlier
    let csv = "\"name\",\"artist\",\"start time\",\"end time\"
\"Decks 13.12.2018\",\"\",\"13.12.2018, 20.00.00 EET\",\"\"
\"First\",\"Artist\",\"20.00.30 EET\",\"20.05.00 EET\"
\"Second\",\"Artist\",\"20.00.10 EET\",\"20.08.00 EET\"
";
    let playlist = Playlist::from_csv_reader(csv.as_bytes(), Path::new("decks.csv"))?;
    let day = date(2018, 12, 13);
    assert_eq!(playlist.tracks[1].start_time, Some(day.at(20, 0, 10, 0)));
    Ok(())
}

#[test]
fn serato_csv_overlapping_decks_at_midnight_stay_on_their_days() -> anyhow::Result<()> {
    // The third track starts on the other deck a moment before the second one, on the day before it
    let csv = "name,artist,start time
Decks,,\"8.3.2024, 23.00.00 EET\"
First,Artist,23.55.00 EET
Second,Artist,00.00.10 EET
Third,Artist,23.59.50 EET
Fourth,Artist,00.05.00 EET
";
    let playlist = Playlist::from_csv_reader(csv.as_bytes(), Path::new("decks.csv"))?;
    let day = date(2024, 3, 8);
    let next_day = date(2024, 3, 9);
    let starts: Vec<_> = playlist.tracks.iter().filter_map(|track| track.start_time).collect();
    assert_eq!(
        starts,
        [
            day.at(23, 55, 0, 0),
            next_day.at(0, 0, 10, 0),
            day.at(23, 59, 50, 0),
            next_day.at(0, 5, 0, 0)
        ]
    );
    // The second track, which has no later start after it, and the last one get the default play time
    assert_eq!(
        playlist.total_duration(),
        Some(SignedDuration::from_secs(620 + 2 * 180))
    );
    Ok(())
}

#[test]
fn serato_csv_long_break_after_midnight_stays_on_the_later_day() -> anyhow::Result<()> {
    let csv = "name,artist,start time
Breaks,,\"8.3.2024, 23.00.00 EET\"
First,Artist,23.55.00 EET
Second,Artist,00.30.00 EET
Third,Artist,20.00.00 EET
";
    let playlist = Playlist::from_csv_reader(csv.as_bytes(), Path::new("breaks.csv"))?;
    assert_eq!(playlist.tracks[2].start_time, Some(date(2024, 3, 9).at(20, 0, 0, 0)));
    Ok(())
}

#[test]
fn serato_csv_with_utc_offsets_estimates_the_times_around_a_break() -> anyhow::Result<()> {
    let csv = "\"artist\",\"name\",\"start time\"
\"\",\"Tanssit 25.12.2016\",\"25.12.2016 11.55.30 UTC+2\"
\"A\",\"First\",\"23.40.26 UTC+2\"
\"B\",\"Before\",\"23.43.03 UTC+2\"
\"C\",\"After\",\"0.26.01 UTC+2\"
\"D\",\"Last\",\"0.30.33 UTC+2\"
";
    let playlist = Playlist::from_csv_reader(csv.as_bytes(), Path::new("tanssit.csv"))?;
    assert_eq!(playlist.date, Some(date(2016, 12, 25).at(11, 55, 30, 0)));
    let seconds: Vec<_> = playlist
        .tracks
        .iter()
        .map(|track| track.play_time.unwrap().as_secs())
        .collect();
    assert_eq!(seconds, [157, 180, 272, 180]);
    let breaks: Vec<_> = (0..5).filter(|index| playlist.has_break_before(*index)).collect();
    assert_eq!(breaks, [2]);
    assert_eq!(playlist.start_time(), Some(date(2016, 12, 25).at(23, 40, 26, 0)));
    assert_eq!(playlist.end_time(), Some(date(2016, 12, 26).at(0, 33, 33, 0)));
    Ok(())
}

#[test]
fn break_needs_over_15_minutes_between_the_starts() -> anyhow::Result<()> {
    let csv = "name,artist,start time
Set 8.3.2024,,
One,Artist,20.00.00 EET
Two,Artist,20.15.00 EET
Three,Artist,20.30.01 EET
";
    let playlist = Playlist::from_csv_reader(csv.as_bytes(), Path::new("set.csv"))?;
    assert!(!playlist.has_break_before(1));
    assert_eq!(playlist.tracks[0].play_time, Some(SignedDuration::from_mins(15)));
    assert!(playlist.has_break_before(2));
    assert_eq!(playlist.tracks[1].play_time, Some(DEFAULT_PLAY_TIME));
    Ok(())
}

#[test]
fn same_song_is_merged_only_without_a_break() -> anyhow::Result<()> {
    let csv = "name,artist,start time
Set 8.3.2024,,
Song,Artist,20.00.00 EET
Song,Artist,20.10.00 EET
Song,Artist,20.40.00 EET
";
    let playlist = Playlist::from_csv_reader(csv.as_bytes(), Path::new("set.csv"))?;
    assert_eq!(playlist.tracks.len(), 2);
    assert_eq!(playlist.tracks[0].play_time, Some(SignedDuration::from_mins(13)));
    assert!(playlist.has_break_before(1));
    Ok(())
}

#[test]
fn playlist_without_track_times_has_no_start_end_or_breaks() -> anyhow::Result<()> {
    let playlist = Playlist::new(&TEST_FILES_DIR.join("rekordbox.txt"))?;
    assert_eq!(playlist.start_time(), None);
    assert_eq!(playlist.end_time(), None);
    assert_eq!(playlist.total_duration(), None);
    assert!((0..playlist.tracks.len()).all(|index| !playlist.has_break_before(index)));
    Ok(())
}

#[test]
fn serato_csv_first_track_is_never_before_the_playlist_date() -> anyhow::Result<()> {
    // The date in the name is at midnight, over 23 hours before the first track
    let csv = "name,artist,start time\nLate 8.3.2024,,\nFirst,Artist,23.55.00 EET\nSecond,Artist,00.02.00 EET\n";
    let playlist = Playlist::from_csv_reader(csv.as_bytes(), Path::new("late.csv"))?;
    assert_eq!(playlist.tracks[0].start_time, Some(date(2024, 3, 8).at(23, 55, 0, 0)));
    assert_eq!(playlist.tracks[1].start_time, Some(date(2024, 3, 9).at(0, 2, 0, 0)));
    Ok(())
}

#[test]
fn serato_csv_empty_playtime_uses_the_track_times() -> anyhow::Result<()> {
    let csv = "\"name\",\"artist\",\"start time\",\"end time\",\"playtime\"
\"Serato 30.3.2023\",\"\",\"30.3.2023, 16.04.53 EEST\",\"\",\"\"
\"Song\",\"Artist\",\"16.04.53 EEST\",\"16.05.22 EEST\",\"\"
";
    let playlist = Playlist::from_csv_reader(csv.as_bytes(), Path::new("serato.csv"))?;
    assert_eq!(playlist.tracks[0].play_time, Some(SignedDuration::from_secs(29)));
    Ok(())
}

/// Read the Serato CSV fixture.
fn serato_csv_playlist() -> Playlist {
    Playlist::new(&TEST_FILES_DIR.join("serato.csv")).expect("valid Serato CSV fixture")
}

#[test]
fn xlsx_with_a_long_playlist_name_and_invalid_sheet_characters() -> anyhow::Result<()> {
    let directory = TempTree::new();
    let mut playlist = serato_csv_playlist();
    playlist.name = "Saturday Night [Live] at The Club: Part 1/2?".to_string();
    let output = directory.join("playlist.xlsx");
    playlist.save_to_file(&SaveOptions {
        path: Some(output.display().to_string()),
        format: OutputFormat::Xlsx,
        ..SaveOptions::default()
    })?;
    assert!(output.is_file());
    Ok(())
}

#[test]
fn default_output_file_name_replaces_path_separators() {
    let mut playlist = serato_csv_playlist();
    playlist.name = "Part 1/2".to_string();
    let path = playlist.get_output_file_path(&SaveOptions {
        format: OutputFormat::Csv,
        ..SaveOptions::default()
    });
    assert_eq!(path.file_name().and_then(|name| name.to_str()), Some("Part 1-2.csv"));
}

#[test]
fn existing_output_file_is_a_typed_error() -> anyhow::Result<()> {
    let directory = TempTree::new();
    let output = directory.file_with("playlist.txt", "existing");
    let playlist = serato_csv_playlist();
    let error = playlist
        .save_to_file(&SaveOptions {
            path: Some(output.display().to_string()),
            format: OutputFormat::Txt,
            ..SaveOptions::default()
        })
        .unwrap_err();
    let expected = OutputFileExistsError { path: output.clone() };
    assert_eq!(error.downcast_ref::<OutputFileExistsError>(), Some(&expected));
    assert_eq!(std::fs::read_to_string(&output)?, "existing");
    Ok(())
}

#[test]
fn pretty_playlist_without_playtimes_has_no_trailing_whitespace() -> anyhow::Result<()> {
    colored::control::set_override(false);
    let playlist = Playlist::new(&TEST_FILES_DIR.join("rekordbox.txt"))?;
    let output = playlist.format_pretty_playlist();
    assert_eq!(output.lines().count(), playlist.tracks.len() + 3);
    for line in output.lines() {
        assert_eq!(line, line.trim_end(), "trailing whitespace in {line:?}");
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn saving_replaces_the_old_file_instead_of_writing_into_it() -> anyhow::Result<()> {
    for extension in ["csv", "txt", "xlsx"] {
        let directory = TempTree::new();
        let output = directory.file_with(&format!("playlist.{extension}"), "existing");
        let mut old_file = File::open(&output)?;
        serato_csv_playlist().save_to_file(&SaveOptions {
            path: Some(output.display().to_string()),
            overwrite: true,
            ..SaveOptions::default()
        })?;

        // A reader of the old file still sees all of it, so an interrupted save cannot leave a partly written file
        let mut old_content = String::new();
        old_file.read_to_string(&mut old_content)?;
        assert_eq!(old_content, "existing", "{extension}");
        assert_ne!(std::fs::read(&output)?, b"existing", "{extension}");
        assert_eq!(directory.files(), [format!("playlist.{extension}")]);
    }
    Ok(())
}

#[test]
fn failed_save_leaves_nothing_behind_and_names_the_file() {
    let directory = TempTree::with_entries(&["other.txt"]);
    for extension in ["csv", "txt", "xlsx"] {
        let output = directory.join("missing").join(format!("playlist.{extension}"));
        let error = serato_csv_playlist()
            .save_to_file(&SaveOptions {
                path: Some(output.display().to_string()),
                ..SaveOptions::default()
            })
            .unwrap_err();
        assert!(
            format!("{error:#}").contains(&output.display().to_string()),
            "{error:#}"
        );
    }
    assert_eq!(directory.snapshot(), ["other.txt"]);
}

/// Parse a play time such as "0:07:06" from the legacy formatted CSV.
fn parse_legacy_playtime(value: &str) -> SignedDuration {
    Time::strptime("%H:%M:%S", value)
        .expect("valid play time")
        .duration_since(Time::midnight())
}

#[test]
fn serato_csv_with_only_start_times_uses_the_next_start_time() -> anyhow::Result<()> {
    let playlist = Playlist::new(&TEST_FILES_DIR.join("serato 13.12.2018.csv"))?;
    assert_eq!(playlist.name, "Basso 13.12.2018");
    assert_eq!(playlist.tracks.len(), 24);

    // The legacy formatted CSV of the same set has the play time in its fifth column
    let mut reader = csv::Reader::from_path(TEST_FILES_DIR.join("formatted.csv"))?;
    let expected: Vec<SignedDuration> = reader
        .records()
        .map(|record| parse_legacy_playtime(&record.unwrap()[4]))
        .collect();
    assert_eq!(expected.len(), playlist.tracks.len());

    // The last track has no following start time
    let (last, tracks) = playlist.tracks.split_last().unwrap();
    for (track, playtime) in tracks.iter().zip(&expected) {
        assert_eq!(track.play_time, Some(*playtime), "{track}");
    }
    assert_eq!(last.play_time, Some(DEFAULT_PLAY_TIME));
    Ok(())
}

#[test]
fn formatted_csv_play_times() -> anyhow::Result<()> {
    let playlist = Playlist::new(&TEST_FILES_DIR.join("formatted.csv"))?;
    let mut reader = csv::Reader::from_path(TEST_FILES_DIR.join("formatted.csv"))?;
    let expected: Vec<SignedDuration> = reader
        .records()
        .map(|record| parse_legacy_playtime(&record.unwrap()[4]))
        .collect();
    let play_times: Vec<Option<SignedDuration>> = playlist.tracks.iter().map(|track| track.play_time).collect();
    let expected_play_times: Vec<Option<SignedDuration>> = expected.iter().copied().map(Some).collect();
    assert_eq!(play_times, expected_play_times);
    assert_eq!(playlist.total_duration(), Some(expected.iter().copied().sum()));
    Ok(())
}

#[test]
fn totals_and_column_widths_follow_the_tracks() {
    colored::control::set_override(false);
    let mut playlist = serato_csv_playlist();
    playlist.tracks.truncate(1);
    playlist.tracks[0].artist = "An artist name longer than any other".to_string();
    playlist.tracks[0].play_time = Some(SignedDuration::from_hours(2));
    assert_eq!(playlist.total_duration(), Some(SignedDuration::from_hours(2)));
    let table = playlist.format_pretty_playlist();
    let widths: Vec<usize> = table.lines().map(|line| line.chars().count()).collect();
    assert_eq!(widths, [widths[0]; 4], "{table}");

    playlist.tracks.clear();
    assert_eq!(playlist.total_duration(), None);
}

#[test]
fn play_times_too_large_to_add_up_have_no_total() -> anyhow::Result<()> {
    let csv = "Artist,,Title,Playtime\nA,-,B,2500000000000000:00:00\nC,-,D,2500000000000000:00:00\n";
    let playlist = Playlist::from_csv_reader(csv.as_bytes(), Path::new("long.csv"))?;
    assert!(playlist.tracks.iter().all(|track| track.play_time.is_some()));
    assert_eq!(playlist.total_duration(), None);
    Ok(())
}

#[test]
fn formatted_csv_round_trip() -> anyhow::Result<()> {
    let directory = TempTree::new();
    let original = serato_csv_playlist();
    let output = directory.join("Serato 30.3.2023.csv");
    original.save_to_file(&SaveOptions {
        path: Some(output.display().to_string()),
        format: OutputFormat::Csv,
        ..SaveOptions::default()
    })?;

    let formatted = Playlist::new(&output)?;
    assert_eq!(formatted.playlist_type, PlaylistType::Formatted);
    assert_eq!(formatted.name, "Serato 30.3.2023");
    assert_eq!(formatted.date.map(jiff::civil::DateTime::date), Some(date(2023, 3, 30)));
    assert_eq!(formatted.tracks.len(), original.tracks.len());
    for (read, written) in formatted.tracks.iter().zip(&original.tracks) {
        assert_eq!(read.artist, written.artist);
        assert_eq!(read.title, written.title);
        assert_eq!(read.play_time, written.play_time, "{read}");
        assert_eq!(read.start_time, written.start_time, "{read}");
        assert_eq!(read.end_time, written.end_time, "{read}");
    }
    assert_eq!(formatted.total_duration(), original.total_duration());
    Ok(())
}

#[test]
fn legacy_formatted_csv_continues_past_midnight() -> anyhow::Result<()> {
    let csv = "Artist,,Title,Time,Playtime,Start time
A,-,Before,0:00:00,0:10:00,23:50:00
B,-,Midnight,0:10:00,0:10:00,00:00:00
C,-,After,0:20:00,0:10:00,00:10:00
";
    let playlist = Playlist::from_csv_reader(csv.as_bytes(), Path::new("Set 7.3.2024.csv"))?;
    let starts: Vec<_> = playlist.tracks.iter().filter_map(|track| track.start_time).collect();
    let next_day = date(2024, 3, 8);
    assert_eq!(
        starts,
        [
            date(2024, 3, 7).at(23, 50, 0, 0),
            next_day.at(0, 0, 0, 0),
            next_day.at(0, 10, 0, 0)
        ]
    );
    Ok(())
}

#[test]
fn undated_playlist_keeps_its_times_past_midnight_when_read_again() -> anyhow::Result<()> {
    let csv = "name,artist,start time,end time
Late,,,
Before,Artist,23.55.00 EET,23.58.00 EET
Across,Artist,23.58.00 EET,00.02.00 EET
After,Artist,00.02.00 EET,00.05.30 EET
";
    let playlist = Playlist::from_csv_reader(csv.as_bytes(), Path::new("late.csv"))?;
    let directory = TempTree::new();
    let output = directory.join("late formatted.csv");
    playlist.write_file(&output, &OutputFormat::Csv)?;
    assert_eq!(Playlist::new(&output)?.tracks, playlist.tracks);
    Ok(())
}

#[test]
fn formatted_csv_time_of_day_follows_a_full_timestamp() -> anyhow::Result<()> {
    // The full timestamps are exact, also when they are out of order
    let csv = "Artist,,Title,Playtime,Start time,End time
A,-,One,,2024.03.09 23:50:00,2024.03.09 23:55:00
B,-,Two,,00:05:00,
C,-,Three,,2024.03.08 12:00:00,2024.03.07 12:00:00
";
    let playlist = Playlist::from_csv_reader(csv.as_bytes(), Path::new("Set 8.3.2024.csv"))?;
    let starts: Vec<_> = playlist.tracks.iter().filter_map(|track| track.start_time).collect();
    assert_eq!(
        starts,
        [
            date(2024, 3, 9).at(23, 50, 0, 0),
            date(2024, 3, 10).at(0, 5, 0, 0),
            date(2024, 3, 8).at(12, 0, 0, 0)
        ]
    );
    assert_eq!(playlist.tracks[2].end_time, Some(date(2024, 3, 7).at(12, 0, 0, 0)));
    Ok(())
}

#[test]
fn formatted_csv_round_trip_keeps_tracks_with_missing_names() -> anyhow::Result<()> {
    let csv = "\"name\",\"artist\",\"start time\",\"end time\"
\"Late 13.12.2018\",\"\",\"13.12.2018, 20.00.00 EET\",\"\"
\"Only Title\",\"\",\"20.00.00 EET\",\"20.03.00 EET\"
\"\",\"Only Artist\",\"20.03.00 EET\",\"20.05.00 EET\"
\"\",\"\",\"20.05.00 EET\",\"20.06.00 EET\"
\"Song\",\"Artist\",\"20.06.00 EET\",\"20.09.00 EET\"
";
    let original = Playlist::from_csv_reader(csv.as_bytes(), Path::new("late.csv"))?;
    assert_eq!(original.tracks.len(), 4);
    let directory = TempTree::new();
    let output = directory.join("Late 13.12.2018.csv");
    original.save_to_file(&SaveOptions {
        path: Some(output.display().to_string()),
        ..SaveOptions::default()
    })?;

    let formatted = Playlist::new(&output)?;
    let names = |playlist: &Playlist| playlist.tracks.iter().map(ToString::to_string).collect::<Vec<_>>();
    assert_eq!(names(&formatted), names(&original));
    assert_eq!(formatted.total_duration(), original.total_duration());
    Ok(())
}

#[test]
fn serato_csv_with_overlapping_tracks() -> anyhow::Result<()> {
    let path = TEST_FILES_DIR.join("serato 8.3.2024.csv");
    let playlist = Playlist::new(&path)?;
    assert_eq!(playlist.name, "SUBRHYTHM 8.3.2024");
    assert_eq!(playlist.playlist_type, PlaylistType::Serato);
    assert_eq!(playlist.date, Some(date(2024, 3, 8).at(18, 38, 31, 0)));

    // The track rows have their own play times, except the last track that was still playing and gets the default
    let mut reader = csv::Reader::from_path(&path)?;
    let track_rows: Vec<csv::StringRecord> = reader.records().skip(1).map(Result::unwrap).collect();
    let play_times: Vec<SignedDuration> = track_rows
        .iter()
        .filter(|record| !record[4].is_empty())
        .map(|record| parse_legacy_playtime(&record[4]))
        .collect();
    assert_eq!(playlist.tracks.len(), track_rows.len());
    assert_eq!(play_times.len(), track_rows.len() - 1);
    assert_eq!(playlist.tracks.last().unwrap().play_time, Some(DEFAULT_PLAY_TIME));
    let total = play_times.iter().copied().sum::<SignedDuration>() + DEFAULT_PLAY_TIME;
    assert_eq!(playlist.total_duration(), Some(total));
    Ok(())
}

#[test]
fn output_file_path_keeps_a_supported_extension() {
    let playlist = serato_csv_playlist();
    let path = playlist.get_output_file_path(&SaveOptions {
        path: Some("out/playlist.csv".to_string()),
        format: OutputFormat::Xlsx,
        ..SaveOptions::default()
    });
    assert_eq!(path, PathBuf::from("out/playlist.csv"));
}

#[test]
fn output_file_path_adds_the_output_format_extension() {
    let playlist = serato_csv_playlist();
    let path = playlist.get_output_file_path(&SaveOptions {
        path: Some("playlist".to_string()),
        format: OutputFormat::Txt,
        ..SaveOptions::default()
    });
    assert_eq!(path, PathBuf::from("playlist.txt"));

    // A date in the name is not an extension
    let path = playlist.get_output_file_path(&SaveOptions {
        path: Some("Mix 30.3.2023".to_string()),
        format: OutputFormat::Xlsx,
        ..SaveOptions::default()
    });
    assert_eq!(path, PathBuf::from("Mix 30.3.2023.xlsx"));
}

#[test]
fn output_file_path_defaults_to_the_playlist_name() {
    let playlist = serato_csv_playlist();
    let default_path = playlist.get_output_file_path(&SaveOptions {
        format: OutputFormat::Xlsx,
        ..SaveOptions::default()
    });
    assert_eq!(
        default_path.file_name().and_then(|name| name.to_str()),
        Some("Serato 30.3.2023.xlsx")
    );
    let blank_path = playlist.get_output_file_path(&SaveOptions {
        path: Some("  ".to_string()),
        format: OutputFormat::Xlsx,
        ..SaveOptions::default()
    });
    assert_eq!(blank_path, default_path);
}

#[test]
fn output_file_path_in_the_default_directory() {
    let playlist = serato_csv_playlist();
    let default_path = playlist.get_output_file_path(&SaveOptions {
        format: OutputFormat::Csv,
        ..SaveOptions::default()
    });
    let path = playlist.get_output_file_path(&SaveOptions {
        path: Some("some/dir/mix.csv".to_string()),
        use_default_dir: true,
        format: OutputFormat::Csv,
        ..SaveOptions::default()
    });
    assert_eq!(path.parent(), default_path.parent());
    assert_eq!(path.file_name().and_then(|name| name.to_str()), Some("mix.csv"));
}

#[test]
fn output_file_path_in_the_given_save_directory() {
    let playlist = serato_csv_playlist();
    let save_dir = PathBuf::from("configured/playlists");
    let path = playlist.get_output_file_path(&SaveOptions {
        save_dir: Some(save_dir.clone()),
        ..SaveOptions::default()
    });
    assert_eq!(path, save_dir.join("Serato 30.3.2023.xlsx"));

    let path = playlist.get_output_file_path(&SaveOptions {
        path: Some("other/dir/mix.txt".to_string()),
        save_dir: Some(save_dir.clone()),
        use_default_dir: true,
        ..SaveOptions::default()
    });
    assert_eq!(path, save_dir.join("mix.txt"));
}
