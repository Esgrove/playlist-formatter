use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};

use playlist_formatter::playlist::Playlist;
use playlist_formatter::types::{FileFormat, PlaylistType};

/// Path to the `tests/files` directory.
static TEST_FILES_DIR: LazyLock<PathBuf> =
    LazyLock::new(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("files"));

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
    assert_eq!(
        playlist.date,
        Some(NaiveDateTime::new(
            NaiveDate::from_ymd_opt(2023, 3, 30).unwrap(),
            NaiveTime::from_hms_opt(16, 4, 53).unwrap()
        ))
    );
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
    assert_eq!(
        playlist.date,
        Some(NaiveDateTime::new(
            NaiveDate::from_ymd_opt(2023, 3, 30).unwrap(),
            NaiveTime::from_hms_opt(16, 4, 53).unwrap()
        ))
    );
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
    assert_eq!(
        playlist.date,
        Some(NaiveDateTime::new(
            NaiveDate::from_ymd_opt(2020, 12, 20).unwrap(),
            NaiveTime::from_hms_opt(0, 0, 0).unwrap()
        ))
    );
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

/// Rekordbox TXT content with two tracks, as it looks after decoding the UTF-16 export.
const REKORDBOX_TXT: &str =
    "#\tTrack Title\tArtist\tBPM\n1\tFirst Song\tFirst Artist\t120.00\n2\tSecond Song\tSecond Artist\t121.00\n";

/// Serato CSV content with the playlist info row and two tracks.
const SERATO_CSV: &str = "\"name\",\"artist\",\"start time\",\"end time\",\"playtime\"
\"Serato 30.3.2023\",\"\",\"30.3.2023, 16.04.53 EEST\",\"\",\"\"
\"First Song\",\"First Artist\",\"16.04.53 EEST\",\"16.05.22 EEST\",\"00:00:29\"
\"Second Song\",\"Second Artist\",\"16.05.22 EEST\",\"16.06.09 EEST\",\"00:00:47\"
";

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
