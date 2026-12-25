//! Tests for editing a playlist document, with property tests for undo and redo.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use cli_tools_common::test_support::TempTree;
use jiff::SignedDuration;
use jiff::civil::{DateTime, date};
use proptest::prelude::*;

use playlist_formatter::document::{EditError, PlaylistDocument, TrackField};
use playlist_formatter::playlist::{Playlist, ScaleError};
use playlist_formatter::track::Track;
use playlist_formatter::types::{FileFormat, OutputFormat, PlaylistType};

/// An edit with any indices, including ones past the last track.
#[derive(Debug, Clone)]
enum Edit {
    Field(usize, TrackField, String),
    Name(String),
    Total(String),
    Date(Option<i16>),
    Insert(usize),
    Remove(BTreeSet<usize>),
    Move(BTreeSet<usize>, usize),
    Duplicate(BTreeSet<usize>),
    Swap(BTreeSet<usize>),
    Merge(usize),
    Recalculate,
}

#[test]
fn set_field_edits_every_field() {
    let mut document = late_night_document();
    assert_eq!(document.set_field(0, TrackField::Artist, " New\nArtist "), Ok(true));
    assert_eq!(document.set_field(0, TrackField::Title, "New Title"), Ok(true));
    assert_eq!(document.set_field(0, TrackField::PlayTime, "1:02:03"), Ok(true));
    let track = &document.playlist().tracks[0];
    assert_eq!(track.to_string(), "New Artist - New Title");
    assert_eq!(track.play_time, Some(SignedDuration::from_secs(3723)));
    assert_eq!(document.set_field(0, TrackField::PlayTime, ""), Ok(true));
    assert_eq!(document.playlist().tracks[0].play_time, None);
}

#[test]
fn set_field_rejects_invalid_values_without_changes() {
    let mut document = late_night_document();
    for text in ["25:00:00", "abc", "12", "-1:00"] {
        assert_eq!(
            document.set_field(0, TrackField::StartTime, text),
            Err(EditError::InvalidTime),
            "{text}"
        );
    }
    for text in ["1", "1:60", "abc", "-1:00"] {
        assert_eq!(
            document.set_field(0, TrackField::PlayTime, text),
            Err(EditError::InvalidDuration),
            "{text}"
        );
    }
    assert_eq!(
        document.set_field(9, TrackField::Artist, "A"),
        Err(EditError::TrackNotFound)
    );
    assert!(!document.is_modified());
    assert!(!document.can_undo());
}

#[test]
fn edited_times_stay_on_the_closest_day() {
    let mut document = late_night_document();
    let start = |document: &PlaylistDocument, index: usize| document.playlist().tracks[index].start_time;

    // The first track starts at 23:50, so an edit to a time past midnight continues to the next day
    document.set_field(0, TrackField::StartTime, "00:05").unwrap();
    assert_eq!(start(&document, 0), Some(date(2024, 3, 9).at(0, 5, 0, 0)));
    document.set_field(0, TrackField::StartTime, "23:45:30").unwrap();
    assert_eq!(start(&document, 0), Some(date(2024, 3, 8).at(23, 45, 30, 0)));
    document
        .set_field(0, TrackField::StartTime, "2024.03.10 12:00:00")
        .unwrap();
    assert_eq!(start(&document, 0), Some(date(2024, 3, 10).at(12, 0, 0, 0)));

    // A new track takes the day from the track before it
    let index = document.insert_track(3, Track::default());
    document.set_field(index, TrackField::StartTime, "00:20").unwrap();
    assert_eq!(start(&document, index), Some(date(2024, 3, 9).at(0, 20, 0, 0)));
}

#[test]
fn unchanged_text_keeps_the_exact_value() {
    let mut playlist = late_night_document().playlist().clone();
    playlist.tracks[0].play_time = Some(SignedDuration::from_millis(61_500));
    let mut document = PlaylistDocument::new(playlist);
    let text = document.field_text(0, TrackField::PlayTime).unwrap();
    assert_eq!(text, "1:01");
    assert_eq!(document.set_field(0, TrackField::PlayTime, &text), Ok(false));
    assert!(!document.is_modified());
}

#[test]
fn set_date_moves_the_track_times_by_whole_days() {
    let mut document = late_night_document();
    assert_eq!(document.set_date(Some(date(2025, 1, 31))), Ok(true));
    let playlist = document.playlist();
    assert_eq!(playlist.date, Some(date(2025, 1, 31).at(23, 50, 0, 0)));
    let starts: Vec<_> = playlist.tracks.iter().map(|track| track.start_time.unwrap()).collect();
    assert_eq!(
        starts,
        [
            date(2025, 1, 31).at(23, 50, 0, 0),
            date(2025, 1, 31).at(23, 55, 0, 0),
            date(2025, 2, 1).at(0, 2, 0, 0)
        ]
    );

    // Without a date, only the order and the times of day matter
    assert_eq!(document.set_date(None), Ok(true));
    assert_eq!(document.playlist().date, None);
    assert_eq!(document.set_date(Some(date(2024, 3, 8))), Ok(true));
    assert_eq!(document.playlist().tracks, late_night_document().playlist().tracks);
}

#[test]
fn set_date_outside_the_supported_years_changes_nothing() {
    let mut document = late_night_document();
    assert_eq!(
        document.set_date(Some(date(9999, 12, 31))),
        Err(EditError::DateOutOfRange)
    );
    assert!(!document.is_modified());
}

#[test]
fn set_details_changes_the_name_and_date_as_one_edit() {
    let mut document = late_night_document();
    let before = document.playlist().clone();
    assert_eq!(document.set_details(" New name ", "1.2.2025", ""), Ok(true));
    assert_eq!(document.playlist().name, "New name");
    assert_eq!(document.date_text(), "01.02.2025");
    let days = before.date.unwrap().date().until(date(2025, 2, 1)).unwrap();
    for (track, old) in document.playlist().tracks.iter().zip(&before.tracks) {
        assert_eq!(track.start_time, old.start_time.map(|time| time + days));
    }
    assert!(document.undo());
    assert_eq!(document.playlist().name, before.name);
    assert_eq!(document.playlist().date, before.date);
    assert_eq!(document.playlist().tracks, before.tracks);
    assert!(!document.can_undo());
}

#[test]
fn set_details_accepts_the_common_date_formats() {
    for text in ["24.12.2024", "2024.12.24", "2024-12-24", " 24.12.2024 "] {
        let mut document = late_night_document();
        document.set_details("Name", text, "").unwrap();
        assert_eq!(document.date_text(), "24.12.2024", "{text}");
    }
    let mut document = late_night_document();
    document.set_details("Name", " ", "").unwrap();
    assert_eq!(document.playlist().date, None);
    assert_eq!(document.date_text(), "");
}

#[test]
fn set_details_rejects_invalid_values_without_changes() {
    let mut document = late_night_document();
    for (name, date, error) in [
        ("Name", "24.13.2024", EditError::InvalidDate),
        ("Name", "24.12.24", EditError::InvalidDate),
        ("Name", "yesterday", EditError::InvalidDate),
        (" ", "24.12.2024", EditError::EmptyName),
    ] {
        assert_eq!(document.set_details(name, date, ""), Err(error), "{name:?} {date:?}");
    }
    assert!(!document.is_modified());
    assert!(!document.can_undo());
}

#[test]
fn move_tracks_keeps_their_order() {
    let mut document = numbered_document(5);
    assert_eq!(document.move_tracks(&indices(&[3, 1]), 5), Some(3));
    assert_eq!(titles(&document), ["0", "2", "4", "1", "3"]);
    assert_eq!(document.move_tracks(&indices(&[3, 4]), 0), Some(0));
    assert_eq!(titles(&document), ["1", "3", "0", "2", "4"]);
    assert_eq!(document.move_tracks(&indices(&[0, 2]), 2), Some(1));
    assert_eq!(titles(&document), ["3", "1", "0", "2", "4"]);
    assert_eq!(document.move_tracks(&indices(&[7]), 0), None);
}

#[test]
fn moving_a_track_to_its_own_place_is_not_an_edit() {
    let mut document = numbered_document(3);
    assert_eq!(document.move_tracks(&indices(&[1]), 1), Some(1));
    assert_eq!(document.move_tracks(&indices(&[1]), 2), Some(1));
    assert!(!document.can_undo());
}

#[test]
fn remove_duplicate_and_swap_use_every_index() {
    let mut document = numbered_document(4);
    assert!(document.remove_tracks(&indices(&[0, 2, 9])));
    assert_eq!(titles(&document), ["1", "3"]);
    assert_eq!(document.duplicate_tracks(&indices(&[0, 1])), Some(2));
    assert_eq!(titles(&document), ["1", "3", "1", "3"]);
    assert!(document.swap_artist_and_title(&indices(&[0])));
    assert_eq!(titles(&document), ["Artist", "3", "1", "3"]);
    assert_eq!(document.duplicate_tracks(&indices(&[9])), None);
    assert!(!document.remove_tracks(&indices(&[9])));
}

#[test]
fn merge_with_previous_adds_the_play_time() {
    let mut document = late_night_document();
    assert!(document.merge_with_previous(1));
    let playlist = document.playlist();
    assert_eq!(playlist.tracks.len(), 2);
    assert_eq!(playlist.tracks[0].title, "First");
    assert_eq!(playlist.tracks[0].play_time, Some(SignedDuration::from_mins(12)));
    assert_eq!(playlist.tracks[0].end_time, Some(date(2024, 3, 9).at(0, 2, 0, 0)));
    assert!(!document.merge_with_previous(0));
    assert!(!document.merge_with_previous(2));
}

#[test]
fn recalculate_play_times_uses_the_next_start() {
    let mut document = late_night_document();
    document.set_field(1, TrackField::StartTime, "23:52").unwrap();
    assert!(document.recalculate_play_times());
    let minutes: Vec<_> = document
        .playlist()
        .tracks
        .iter()
        .map(|track| track.play_time.unwrap().as_mins())
        .collect();
    assert_eq!(minutes, [2, 10, 5]);

    // A track that starts after the next one keeps its play time
    document.set_field(0, TrackField::StartTime, "23:58").unwrap();
    assert!(!document.recalculate_play_times());
}

#[test]
fn recalculate_play_times_leaves_out_breaks() {
    let mut document = late_night_document();
    document.set_field(2, TrackField::StartTime, "0:30").unwrap();
    document.set_field(2, TrackField::EndTime, "").unwrap();
    document.set_field(2, TrackField::PlayTime, "").unwrap();
    document.set_field(1, TrackField::PlayTime, "35:00").unwrap();
    assert!(document.recalculate_play_times());
    let minutes = |document: &PlaylistDocument| {
        let tracks = document.playlist().tracks.iter();
        tracks
            .map(|track| track.play_time.unwrap().as_mins())
            .collect::<Vec<_>>()
    };
    // The track before the break uses its end time, and the last one has only the default
    assert_eq!(minutes(&document), [5, 7, 3]);

    document.set_field(1, TrackField::EndTime, "").unwrap();
    assert!(document.recalculate_play_times());
    assert_eq!(minutes(&document), [5, 3, 3]);
}

#[test]
fn set_details_scales_the_play_times_to_the_total() {
    let mut document = late_night_document();
    let original = document.playlist().clone();
    assert_eq!(document.total_text(), "0:17:00");
    assert_eq!(document.set_details("Late Night", "8.3.2024", "0:17:00"), Ok(false));
    assert_eq!(document.set_details("Late Night", "8.3.2024", "34min"), Ok(true));
    let tracks = &document.playlist().tracks;
    let minutes: Vec<_> = tracks.iter().map(|track| track.play_time.unwrap().as_mins()).collect();
    assert_eq!(minutes, [10, 14, 10]);
    // The recorded times stay
    for (track, original) in tracks.iter().zip(&original.tracks) {
        assert_eq!(
            (track.start_time, track.end_time),
            (original.start_time, original.end_time)
        );
    }
    assert!(document.undo());
    assert_eq!(document.playlist(), &original);

    for (total, error) in [
        ("2:00", EditError::InvalidTotal),
        ("2s", EditError::Scale(ScaleError::TotalTooShort)),
    ] {
        assert_eq!(document.set_details("Other", "", total), Err(error), "{total}");
        assert_eq!(document.playlist(), &original);
    }
    let error = EditError::Scale(ScaleError::NoPlayTimes);
    assert_eq!(numbered_document(2).set_details("Name", "", "2h"), Err(error));
}

#[test]
fn undo_back_to_the_saved_version_is_unmodified() {
    let directory = TempTree::new();
    let mut document = late_night_document();
    document.set_name("First name");
    document.mark_saved(directory.join("Saved.csv"));
    assert!(!document.is_modified());
    assert_eq!(document.playlist().name, "Saved");
    assert_eq!(document.playlist().playlist_type, PlaylistType::Formatted);

    document.remove_tracks(&indices(&[0]));
    assert!(document.is_modified());
    assert!(document.undo());
    assert!(!document.is_modified());
    assert!(document.undo());
    assert!(document.is_modified());
    assert_eq!(document.playlist().name, "Late Night");
    assert!(!document.undo());
}

#[test]
fn a_new_edit_drops_the_undone_ones() {
    let mut document = numbered_document(3);
    document.set_name("One");
    document.undo();
    assert!(document.can_redo());
    document.set_name("Two");
    assert!(!document.can_redo());
    assert!(!document.redo());
}

#[test]
fn imported_playlists_have_no_save_path() {
    let mut document = late_night_document();
    assert_eq!(document.save_path(), None);
    document.mark_saved(PathBuf::from("Late 8.3.2024.csv"));
    assert_eq!(document.save_path(), Some(Path::new("Late 8.3.2024.csv")));

    // The file name holds the name and the date, so changing either of them needs a new file name
    document.set_name("Other");
    assert_eq!(document.save_path(), None);
    document.undo();
    document.set_date(Some(date(2024, 3, 9))).unwrap();
    assert_eq!(document.save_path(), None);
    assert_eq!(document.suggested_file_name(), "Late 9.3.2024");
}

#[test]
fn suggested_file_name_keeps_the_date() {
    // The track times hold the date
    assert_eq!(late_night_document().suggested_file_name(), "Late Night");

    let mut document = numbered_document(2);
    assert_eq!(document.suggested_file_name(), "Numbered");
    document.set_date(Some(date(2024, 12, 6))).unwrap();
    assert_eq!(document.suggested_file_name(), "Numbered 6.12.2024");
    document.set_name("Set 2024.03.08 / Main");
    assert_eq!(document.suggested_file_name(), "Set 6.12.2024 - Main");
}

/// Collect the indices for an edit of several tracks.
fn indices(indices: &[usize]) -> BTreeSet<usize> {
    indices.iter().copied().collect()
}

/// Get the track titles in order.
fn titles(document: &PlaylistDocument) -> Vec<&str> {
    document
        .playlist()
        .tracks
        .iter()
        .map(|track| track.title.as_str())
        .collect()
}

/// A document without a date, with the track indices as the titles.
fn numbered_document(count: usize) -> PlaylistDocument {
    let tracks = (0..count)
        .map(|index| Track::new("Artist".to_string(), index.to_string()))
        .collect();
    PlaylistDocument::new(Playlist {
        date: None,
        file_format: FileFormat::Txt,
        file: PathBuf::from("Numbered.txt"),
        name: "Numbered".to_string(),
        playlist_type: PlaylistType::Rekordbox,
        tracks,
    })
}

/// A document with three tracks that starts before midnight and ends after it.
fn late_night_document() -> PlaylistDocument {
    let track = |title: &str, start: DateTime, minutes: i64| {
        let play_time = SignedDuration::from_mins(minutes);
        let names = ("Artist".to_string(), title.to_string());
        Track::new_with_time(names.0, names.1, Some(start), Some(start + play_time), Some(play_time))
    };
    let start = date(2024, 3, 8).at(23, 50, 0, 0);
    PlaylistDocument::new(Playlist {
        date: Some(start),
        file_format: FileFormat::Csv,
        file: PathBuf::from("late.csv"),
        name: "Late Night".to_string(),
        playlist_type: PlaylistType::Serato,
        tracks: vec![
            track("First", start, 5),
            track("Second", date(2024, 3, 8).at(23, 55, 0, 0), 7),
            track("Third", date(2024, 3, 9).at(0, 2, 0, 0), 5),
        ],
    })
}

/// Apply an edit, which can be rejected or change nothing.
fn apply(document: &mut PlaylistDocument, edit: &Edit) {
    match edit {
        Edit::Field(index, field, text) => drop(document.set_field(*index, *field, text)),
        Edit::Name(name) => drop(document.set_name(name)),
        Edit::Total(total) => drop(document.set_details("Late Night", "8.3.2024", total)),
        Edit::Date(year) => drop(document.set_date(year.map(|year| date(year, 2, 28)))),
        Edit::Insert(index) => drop(document.insert_track(*index, Track::default())),
        Edit::Remove(indices) => drop(document.remove_tracks(indices)),
        Edit::Move(indices, target) => drop(document.move_tracks(indices, *target)),
        Edit::Duplicate(indices) => drop(document.duplicate_tracks(indices)),
        Edit::Swap(indices) => drop(document.swap_artist_and_title(indices)),
        Edit::Merge(index) => drop(document.merge_with_previous(*index)),
        Edit::Recalculate => drop(document.recalculate_play_times()),
    }
}

/// Any edit of a document with a few tracks.
fn edit() -> impl Strategy<Value = Edit> {
    let index = || 0_usize..8;
    let indices = || proptest::collection::btree_set(0_usize..8, 0..4);
    let field = prop_oneof![
        Just(TrackField::Artist),
        Just(TrackField::Title),
        Just(TrackField::PlayTime),
        Just(TrackField::StartTime),
        Just(TrackField::EndTime),
    ];
    let text = prop_oneof![
        "\\PC{0,8}",
        "[0-2]?[0-9]:[0-5][0-9](:[0-5][0-9])?",
        "[0-9]{4}\\.0[1-9]\\.[0-2][1-8] 12:00:00"
    ];
    prop_oneof![
        4 => (index(), field, text).prop_map(|(index, field, text)| Edit::Field(index, field, text)),
        1 => "\\PC{0,8}".prop_map(Edit::Name),
        1 => "[0-3]:[0-5][0-9]:[0-5][0-9]".prop_map(Edit::Total),
        1 => proptest::option::of(-9999_i16..=9999).prop_map(Edit::Date),
        1 => index().prop_map(Edit::Insert),
        1 => indices().prop_map(Edit::Remove),
        2 => (indices(), index()).prop_map(|(indices, target)| Edit::Move(indices, target)),
        1 => indices().prop_map(Edit::Duplicate),
        1 => indices().prop_map(Edit::Swap),
        1 => index().prop_map(Edit::Merge),
        1 => Just(Edit::Recalculate),
    ]
}

proptest! {
    #[test]
    fn undo_restores_the_original_and_redo_the_result(edits in proptest::collection::vec(edit(), 0..20)) {
        let mut document = late_night_document();
        let original = document.playlist().clone();
        for edit in &edits {
            apply(&mut document, edit);
        }
        let edited = document.playlist().clone();
        while document.undo() {}
        prop_assert_eq!(document.playlist(), &original);
        prop_assert!(!document.is_modified());
        while document.redo() {}
        prop_assert_eq!(document.playlist(), &edited);
        prop_assert_eq!(document.is_modified(), edited != original);
    }

    #[test]
    fn scaled_play_times_add_up_to_the_total(
        seconds in proptest::collection::vec(proptest::option::of(1_i64..10_000), 1..60),
        total in 60_i64..100_000,
    ) {
        let mut playlist = numbered_document(seconds.len()).playlist().clone();
        for (track, seconds) in playlist.tracks.iter_mut().zip(&seconds) {
            track.play_time = seconds.map(SignedDuration::from_secs);
        }
        let result = playlist.scale_play_times(SignedDuration::from_secs(total));
        if seconds.iter().all(Option::is_none) {
            prop_assert_eq!(result, Err(ScaleError::NoPlayTimes));
        } else {
            prop_assert_eq!(result, Ok(()));
            prop_assert_eq!(playlist.total_duration(), Some(SignedDuration::from_secs(total)));
        }
        for (track, seconds) in playlist.tracks.iter().zip(&seconds) {
            prop_assert_eq!(track.play_time.is_some(), seconds.is_some());
            prop_assert!(track.play_time.is_none_or(|play_time| play_time.as_secs() >= 1));
        }
    }

    #[test]
    fn moving_tracks_loses_none(
        moved in proptest::collection::btree_set(0_usize..8, 0..8),
        target in 0_usize..10,
    ) {
        let mut document = numbered_document(6);
        let selected: Vec<String> = moved.range(..6).map(ToString::to_string).collect();
        let position = document.move_tracks(&moved, target);
        let titles = titles(&document);
        if let Some(position) = position {
            prop_assert_eq!(&titles[position..position + selected.len()], selected.as_slice());
        }
        let mut sorted = titles;
        sorted.sort_unstable();
        prop_assert_eq!(sorted, ["0", "1", "2", "3", "4", "5"]);
    }

    #[test]
    fn a_saved_document_reads_back_the_same(edits in proptest::collection::vec(edit(), 0..12)) {
        let mut document = late_night_document();
        for edit in &edits {
            apply(&mut document, edit);
        }
        // Years before 1000 and negative ones are outside what the file format is meant for
        prop_assume!(document.playlist().date.is_some_and(|date| date.year() >= 1000));
        let directory = TempTree::new();
        let path = directory.join(&format!("{}.csv", document.suggested_file_name()));
        document.playlist().write_file(&path, &OutputFormat::Csv).unwrap();
        document.mark_saved(path.clone());
        prop_assert_eq!(document.save_path(), Some(path.as_path()));

        let read = Playlist::new(&path).unwrap();
        prop_assert_eq!(&read.tracks, &document.playlist().tracks);
        prop_assert_eq!(&read.name, &document.playlist().name);
        prop_assert_eq!(read.date.map(DateTime::date), document.playlist().date.map(DateTime::date));
    }
}
