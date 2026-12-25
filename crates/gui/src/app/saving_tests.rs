//! Tests that save, export, and close playlists in the real view, and answer its dialogs.

use std::fs;
use std::path::Path;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{TestAppContext, VisualTestContext};

use playlist_formatter::playlist::Playlist;

use crate::menus::{Export, ExportCsv, ExportExcel, MoveTracksDown, Quit, RemoveTracks, Save, SaveAs, Undo};
use crate::test_helpers::{PLAYLIST, SAVE_DIRECTORY, TestApp};

/// Name of the file that `TestApp::open_playlist` opens.
const PLAYLIST_FILE: &str = "set 24.12.2024.csv";

/// A Rekordbox export with one track.
const REKORDBOX: &str = "#\tTrack Title\tArtist\n1\tOne More Time\tDaft Punk\n";

#[gpui_kit::test]
fn edited_playlist_is_saved_and_can_be_read_again(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    assert_eq!(title(&app, cx), "set 24.12.2024 - Playlist Formatter");
    app.select(&[0], cx);
    app.dispatch(MoveTracksDown, cx);
    assert_eq!(title(&app, cx), "set 24.12.2024* - Playlist Formatter");

    app.dispatch(Save, cx);
    assert!(!cx.has_pending_prompt());
    assert!(!cx.did_prompt_for_new_path());
    assert_eq!(title(&app, cx), "set 24.12.2024 - Playlist Formatter");
    assert_eq!(artists_in(&app, PLAYLIST_FILE), ["Moloko", "Daft Punk", "Stardust"]);

    // Undoing past the saved version is a new change
    app.dispatch(Undo, cx);
    assert_eq!(title(&app, cx), "set 24.12.2024* - Playlist Formatter");
    app.dispatch(Save, cx);
    assert!(!cx.has_pending_prompt());
    assert_eq!(artists_in(&app, PLAYLIST_FILE), ["Daft Punk", "Moloko", "Stardust"]);
}

#[gpui_kit::test]
fn saving_an_unchanged_playlist_does_not_write_it(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    app.dispatch(Save, cx);
    assert_eq!(app.files.read(PLAYLIST_FILE), PLAYLIST);
}

#[gpui_kit::test]
fn imported_playlist_asks_for_a_file_once(cx: &mut TestAppContext) {
    let app = TestApp::open_file("set.txt", REKORDBOX, cx);
    fs::create_dir(app.files.join(SAVE_DIRECTORY)).unwrap();
    app.dispatch(Save, cx);
    choose_file(&app, "saved/new.csv", cx);
    assert_eq!(app.playlist(cx).file, app.files.join("saved/new.csv"));
    assert_eq!(artists_in(&app, "saved/new.csv"), ["Daft Punk"]);
    assert_eq!(app.files.read("set.txt"), REKORDBOX);

    app.select(&[0], cx);
    app.dispatch(RemoveTracks, cx);
    app.dispatch(Undo, cx);
    app.dispatch(Save, cx);
    assert!(!cx.did_prompt_for_new_path());
}

#[gpui_kit::test]
fn save_dialog_starts_in_the_configured_directory(cx: &mut TestAppContext) {
    let app = TestApp::open_file("set.txt", REKORDBOX, cx);
    app.dispatch(Save, cx);
    let expected = app.files.join(SAVE_DIRECTORY);
    cx.simulate_new_path_selection(|directory| {
        assert_eq!(directory, expected);
        None
    });
    cx.run_until_parked();
    // The cancelled dialog does not block the next one
    app.dispatch(SaveAs, cx);
    assert!(cx.did_prompt_for_new_path());
}

#[gpui_kit::test]
fn original_export_is_never_replaced(cx: &mut TestAppContext) {
    let app = TestApp::open_file("set.txt", REKORDBOX, cx);
    app.dispatch(Export, cx);
    choose_file(&app, "set.txt", cx);
    assert!(has_message(&app, cx));
    assert_eq!(app.files.read("set.txt"), REKORDBOX);
}

#[gpui_kit::test]
fn missing_extension_is_added_and_an_existing_file_needs_an_answer(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    let existing = app.files.file_with("copy.csv", "old");
    for (answer, is_replaced) in [("Cancel", false), ("Replace", true)] {
        app.dispatch(SaveAs, cx);
        choose_file(&app, "copy", cx);
        assert_eq!(cx.pending_prompt().unwrap().0, "Replace \"copy.csv\"?");
        cx.simulate_prompt_answer(answer);
        cx.run_until_parked();
        assert_eq!(fs::read_to_string(&existing).unwrap() != "old", is_replaced, "{answer}");
    }
    assert_eq!(app.playlist(cx).name, "copy");
}

#[gpui_kit::test]
fn export_writes_a_copy_and_keeps_the_changes_unsaved(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    app.select(&[0], cx);
    app.dispatch(RemoveTracks, cx);
    // The user config of the test has TXT as the output format
    app.dispatch(Export, cx);
    choose_file(&app, "copy", cx);
    app.dispatch(ExportCsv, cx);
    choose_file(&app, "copy.csv", cx);
    app.dispatch(ExportExcel, cx);
    choose_file(&app, "copy.xlsx", cx);

    assert!(app.files.read("copy.txt").contains("Moloko"));
    assert_eq!(artists_in(&app, "copy.csv"), ["Moloko", "Stardust"]);
    assert!(fs::read(app.files.join("copy.xlsx")).unwrap().starts_with(b"PK"));
    assert_eq!(app.files.read(PLAYLIST_FILE), PLAYLIST);
    assert_eq!(title(&app, cx), "set 24.12.2024* - Playlist Formatter");
}

#[gpui_kit::test]
fn file_changed_by_another_program_needs_an_answer(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    app.files.file_with(PLAYLIST_FILE, "changed elsewhere");
    app.select(&[0], cx);
    app.dispatch(RemoveTracks, cx);
    app.dispatch(Save, cx);
    cx.simulate_prompt_answer("Cancel");
    cx.run_until_parked();
    assert_eq!(app.files.read(PLAYLIST_FILE), "changed elsewhere");

    app.dispatch(Save, cx);
    cx.simulate_prompt_answer("Replace");
    cx.run_until_parked();
    assert_eq!(artists_in(&app, PLAYLIST_FILE), ["Moloko", "Stardust"]);
}

#[gpui_kit::test]
fn failed_save_keeps_the_changes_and_shows_why(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    app.select(&[0], cx);
    app.dispatch(RemoveTracks, cx);
    app.dispatch(SaveAs, cx);
    choose_file(&app, "missing directory/set.csv", cx);
    assert!(has_message(&app, cx));
    assert_eq!(title(&app, cx), "set 24.12.2024* - Playlist Formatter");

    // Quitting stops as well when its save fails
    fs::remove_file(app.files.join(PLAYLIST_FILE)).unwrap();
    fs::create_dir(app.files.join(PLAYLIST_FILE)).unwrap();
    app.dispatch(Quit, cx);
    cx.simulate_prompt_answer("Save");
    cx.run_until_parked();
    cx.simulate_prompt_answer("Replace");
    cx.run_until_parked();
    assert!(has_message(&app, cx));
}

#[gpui_kit::test]
fn opening_another_playlist_asks_about_unsaved_changes(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    let other = app.files.file_with("other.txt", REKORDBOX);
    app.select(&[0], cx);
    app.dispatch(RemoveTracks, cx);

    open(&app, &other, cx);
    assert_eq!(
        cx.pending_prompt().unwrap().0,
        "Save the changes to \"set 24.12.2024\"?"
    );
    cx.simulate_prompt_answer("Cancel");
    cx.run_until_parked();
    assert_eq!(app.playlist(cx).tracks.len(), 2);

    open(&app, &other, cx);
    cx.simulate_prompt_answer("Save");
    cx.run_until_parked();
    assert_eq!(app.playlist(cx).file, other);
    assert_eq!(artists_in(&app, PLAYLIST_FILE), ["Moloko", "Stardust"]);

    // An unchanged import has nothing to lose
    open(&app, &app.files.join(PLAYLIST_FILE), cx);
    assert!(!cx.has_pending_prompt());
    assert_eq!(app.playlist(cx).tracks.len(), 2);
}

#[gpui_kit::test]
fn reopening_the_open_file_shows_what_was_saved(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    let path = app.files.join(PLAYLIST_FILE);
    app.select(&[0], cx);
    app.dispatch(RemoveTracks, cx);
    open(&app, &path, cx);
    cx.simulate_prompt_answer("Save");
    cx.run_until_parked();
    assert_eq!(artists_in(&app, PLAYLIST_FILE), ["Moloko", "Stardust"]);
    assert_eq!(shown_artists(&app, cx), ["Moloko", "Stardust"]);

    // The app knows its own save, so the next one does not ask about another program
    app.select(&[0], cx);
    app.dispatch(RemoveTracks, cx);
    app.dispatch(Save, cx);
    assert!(!cx.has_pending_prompt());
    assert_eq!(artists_in(&app, PLAYLIST_FILE), ["Stardust"]);
}

#[gpui_kit::test]
fn reopening_the_open_file_without_saving_brings_back_its_tracks(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    app.select(&[0], cx);
    app.dispatch(RemoveTracks, cx);
    open(&app, &app.files.join(PLAYLIST_FILE), cx);
    cx.simulate_prompt_answer("Don't Save");
    cx.run_until_parked();
    assert_eq!(shown_artists(&app, cx), ["Daft Punk", "Moloko", "Stardust"]);
    assert_eq!(app.files.read(PLAYLIST_FILE), PLAYLIST);
}

#[gpui_kit::test]
fn file_that_breaks_during_the_question_keeps_the_playlist(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    let other = app.files.file_with("other.txt", REKORDBOX);
    app.select(&[0], cx);
    app.dispatch(RemoveTracks, cx);
    open(&app, &other, cx);
    app.files.file_with("other.txt", "not a playlist");
    cx.simulate_prompt_answer("Don't Save");
    cx.run_until_parked();
    assert!(has_message(&app, cx));
    assert_eq!(shown_artists(&app, cx), ["Moloko", "Stardust"]);
    assert_eq!(title(&app, cx), "set 24.12.2024* - Playlist Formatter");
}

#[gpui_kit::test]
fn quitting_and_closing_ask_about_unsaved_changes(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    app.select(&[0], cx);
    app.dispatch(RemoveTracks, cx);
    app.dispatch(Quit, cx);
    assert!(cx.has_pending_prompt());
    // Quitting again does not ask twice
    app.dispatch(Quit, cx);
    cx.simulate_prompt_answer("Cancel");
    cx.run_until_parked();
    assert!(!cx.has_pending_prompt());

    let is_closed = VisualTestContext::from_window(app.window, cx).simulate_close();
    cx.run_until_parked();
    assert!(!is_closed);
    assert!(cx.has_pending_prompt());
    cx.simulate_prompt_answer("Don't Save");
    cx.run_until_parked();
    assert_eq!(app.files.read(PLAYLIST_FILE), PLAYLIST);
}

/// Answer the open file dialog with a path in the files of the test.
fn choose_file(app: &TestApp, name: &str, cx: &TestAppContext) {
    let path = app.files.join(name);
    cx.simulate_new_path_selection(|_| Some(path));
    cx.run_until_parked();
}

/// Open a playlist file in the window.
fn open(app: &TestApp, path: &Path, cx: &mut TestAppContext) {
    app.update(cx, |window, cx| {
        app.view
            .update(cx, |view, cx| view.open_file(path.to_path_buf(), window, cx));
    });
}

/// Get the text of the title bar.
fn title(app: &TestApp, cx: &TestAppContext) -> String {
    VisualTestContext::from_window(app.window, cx).window_title().unwrap()
}

/// Return true when the message bar is visible.
fn has_message(app: &TestApp, cx: &mut TestAppContext) -> bool {
    app.update(cx, |window, _| window.try_find("message").is_some())
}

/// Get the artists in order from a playlist file of the test.
fn artists_in(app: &TestApp, name: &str) -> Vec<String> {
    let playlist = Playlist::new(&app.files.join(name)).unwrap();
    playlist.tracks.into_iter().map(|track| track.artist).collect()
}

/// Get the artists of the tracks that the window shows, in order.
fn shown_artists(app: &TestApp, cx: &TestAppContext) -> Vec<String> {
    let playlist = app.playlist(cx);
    playlist.tracks.into_iter().map(|track| track.artist).collect()
}
