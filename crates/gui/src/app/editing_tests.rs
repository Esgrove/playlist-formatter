//! Tests that edit the playlist in the real view with clicks and keys.

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{ElementId, Modifiers, TestAppContext};

use crate::menus::{
    AddTrack, DuplicateTracks, EditDetails, MergeWithPrevious, RecalculatePlayTimes, Redo, SwapArtistAndTitle,
    ToggleEmptyColumns, Undo,
};
use crate::test_helpers::TestApp;

/// Indices of the table columns.
const NUMBER: usize = 0;
const ARTIST: usize = 1;
const TITLE: usize = 2;
const PLAY_TIME: usize = 3;
const START_TIME: usize = 4;
const END_TIME: usize = 5;

#[gpui_kit::test]
fn double_click_edits_the_cell_and_enter_saves_it(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    double_click(&app, 1, TITLE, cx);
    type_text(&app, "Sing It Back (Boris Mix)", cx);
    press(&app, "enter", cx);
    assert_eq!(app.playlist(cx).tracks[1].title, "Sing It Back (Boris Mix)");
    assert!(!is_editing(&app, cx));

    app.dispatch(Undo, cx);
    assert_eq!(app.playlist(cx).tracks[1].title, "Sing It Back");
    app.dispatch(Redo, cx);
    assert_eq!(app.playlist(cx).tracks[1].title, "Sing It Back (Boris Mix)");
}

#[gpui_kit::test]
fn escape_keeps_the_old_value(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    double_click(&app, 0, ARTIST, cx);
    type_text(&app, "Someone else", cx);
    press(&app, "escape", cx);
    assert!(!is_editing(&app, cx));
    assert_eq!(app.playlist(cx).tracks[0].artist, "Daft Punk");
}

#[gpui_kit::test]
fn keys_edit_the_selected_track_in_the_clicked_column(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    click(&app, 0, TITLE, Modifiers::default(), cx);
    for (key, title) in [("f2", "First"), ("enter", "Second")] {
        press(&app, key, cx);
        type_text(&app, title, cx);
        press(&app, "enter", cx);
        assert_eq!(app.playlist(cx).tracks[0].title, title);
    }
    // The table has the focus again, so its own keys work
    press(&app, "down", cx);
    press(&app, "f2", cx);
    type_text(&app, "Third", cx);
    press(&app, "enter", cx);
    assert_eq!(app.playlist(cx).tracks[1].title, "Third");
}

#[gpui_kit::test]
fn tab_saves_and_moves_through_the_cells(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    double_click(&app, 0, START_TIME, cx);
    type_text(&app, "21:59:00", cx);
    press(&app, "tab", cx);
    type_text(&app, "MOLOKO", cx);
    press(&app, "tab", cx);
    type_text(&app, "SING IT BACK", cx);
    press(&app, "shift-tab", cx);
    type_text(&app, "Moloko again", cx);
    press(&app, "enter", cx);

    let playlist = app.playlist(cx);
    assert_eq!(
        playlist.tracks[0].start_time.unwrap().to_string(),
        "2024-12-24T21:59:00"
    );
    assert_eq!(playlist.tracks[1].artist, "Moloko again");
    assert_eq!(playlist.tracks[1].title, "SING IT BACK");
}

#[gpui_kit::test]
fn tab_after_the_last_cell_and_before_the_first_ends_the_editing(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    for (row, column, key) in [(2, START_TIME, "tab"), (0, ARTIST, "shift-tab")] {
        double_click(&app, row, column, cx);
        assert!(is_editing(&app, cx));
        press(&app, key, cx);
        assert!(!is_editing(&app, cx), "{key}");
    }
}

#[gpui_kit::test]
fn invalid_value_stays_in_the_cell_with_the_reason(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    let before = app.playlist(cx);
    double_click(&app, 1, PLAY_TIME, cx);
    type_text(&app, "soon", cx);
    for key in ["enter", "tab"] {
        press(&app, key, cx);
        assert!(is_editing(&app, cx), "{key}");
        assert!(app.update(cx, |window, _| window.try_find("cell-error").is_some()));
    }
    // Another command does not discard the text either
    app.dispatch(Undo, cx);
    assert!(is_editing(&app, cx));
    assert_eq!(app.playlist(cx), before);

    type_text(&app, "5:00", cx);
    assert!(app.update(cx, |window, _| window.try_find("cell-error").is_none()));
    press(&app, "enter", cx);
    assert_eq!(app.playlist(cx).tracks[1].play_time.unwrap().as_secs(), 300);
}

#[gpui_kit::test]
fn clicking_elsewhere_saves_the_cell(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    double_click(&app, 0, ARTIST, cx);
    type_text(&app, "Thomas", cx);
    click(&app, 2, TITLE, Modifiers::default(), cx);
    assert!(!is_editing(&app, cx));
    assert_eq!(app.playlist(cx).tracks[0].artist, "Thomas");
}

#[gpui_kit::test]
fn keys_of_the_table_do_nothing_while_a_cell_is_edited(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    let before = app.playlist(cx);
    double_click(&app, 1, TITLE, cx);
    for key in [
        "shift-up",
        "shift-down",
        "pageup",
        "pagedown",
        "home",
        "end",
        "backspace",
        "delete",
        "f2",
    ] {
        press(&app, key, cx);
        assert!(is_editing(&app, cx), "{key}");
        assert_eq!(selected(&app, cx), [1], "{key}");
    }
    press(&app, "escape", cx);
    assert_eq!(app.playlist(cx), before);
}

#[gpui_kit::test]
fn arrow_keys_save_and_edit_the_same_column_of_the_next_track(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    double_click(&app, 0, TITLE, cx);
    for (title, key) in [("One", "down"), ("Two", "down"), ("Three", "up"), ("2", "enter")] {
        type_text(&app, title, cx);
        press(&app, key, cx);
    }
    let titles: Vec<String> = app.playlist(cx).tracks.into_iter().map(|track| track.title).collect();
    assert_eq!(titles, ["One", "2", "Three"]);
}

#[gpui_kit::test]
fn added_track_follows_the_selection_and_is_edited(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    app.select(&[0], cx);
    app.dispatch(AddTrack, cx);
    type_text(&app, "New artist", cx);
    press(&app, "enter", cx);
    assert_eq!(artists(&app, cx), ["Daft Punk", "New artist", "Moloko", "Stardust"]);

    app.select(&[], cx);
    app.dispatch(AddTrack, cx);
    type_text(&app, "Last artist", cx);
    press(&app, "enter", cx);
    assert_eq!(
        artists(&app, cx),
        ["Daft Punk", "New artist", "Moloko", "Stardust", "Last artist"]
    );
}

#[gpui_kit::test]
fn delete_removes_the_selected_tracks_and_undo_brings_them_back(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    click(&app, 0, ARTIST, Modifiers::default(), cx);
    let secondary = app.update(cx, |_, cx| Modifiers::secondary_key(cx));
    click(&app, 2, ARTIST, secondary, cx);
    press(&app, "backspace", cx);
    assert_eq!(artists(&app, cx), ["Moloko"]);
    assert_eq!(selected(&app, cx), [0]);

    press(&app, "delete", cx);
    assert_eq!(artists(&app, cx), Vec::<String>::new());
    assert_eq!(selected(&app, cx), Vec::<usize>::new());

    app.dispatch(Undo, cx);
    app.dispatch(Undo, cx);
    assert_eq!(artists(&app, cx), ["Daft Punk", "Moloko", "Stardust"]);
}

#[gpui_kit::test]
fn copies_are_added_after_the_selection_and_selected(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    app.select(&[0, 1], cx);
    app.dispatch(DuplicateTracks, cx);
    assert_eq!(
        artists(&app, cx),
        ["Daft Punk", "Moloko", "Daft Punk", "Moloko", "Stardust"]
    );
    assert_eq!(selected(&app, cx), [2, 3]);
}

#[gpui_kit::test]
fn selection_follows_the_moved_tracks(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    click(&app, 0, ARTIST, Modifiers::default(), cx);
    for (key, order, row) in [
        ("alt-down", ["Moloko", "Daft Punk", "Stardust"], 1),
        ("alt-down", ["Moloko", "Stardust", "Daft Punk"], 2),
        ("alt-down", ["Moloko", "Stardust", "Daft Punk"], 2),
        ("alt-up", ["Moloko", "Daft Punk", "Stardust"], 1),
        ("alt-up", ["Daft Punk", "Moloko", "Stardust"], 0),
        ("alt-up", ["Daft Punk", "Moloko", "Stardust"], 0),
    ] {
        press(&app, key, cx);
        assert_eq!(artists(&app, cx), order, "{key}");
        assert_eq!(selected(&app, cx), [row], "{key}");
    }
}

#[gpui_kit::test]
fn dragging_the_number_moves_the_track(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    drag(&app, 0, 2, cx);
    assert_eq!(artists(&app, cx), ["Moloko", "Stardust", "Daft Punk"]);
    assert_eq!(selected(&app, cx), [2]);
    drag(&app, 2, 0, cx);
    assert_eq!(artists(&app, cx), ["Daft Punk", "Moloko", "Stardust"]);
    assert_eq!(selected(&app, cx), [0]);
}

#[gpui_kit::test]
fn dragging_a_selected_track_moves_the_whole_selection(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    app.select(&[1, 2], cx);
    drag(&app, 1, 0, cx);
    assert_eq!(artists(&app, cx), ["Moloko", "Stardust", "Daft Punk"]);
    assert_eq!(selected(&app, cx), [0, 1]);
}

#[gpui_kit::test]
fn right_click_selects_the_track_unless_it_is_selected(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    app.select(&[0, 1], cx);
    app.update(cx, |window, cx| window.right_click(cell(1, ARTIST), cx));
    assert_eq!(selected(&app, cx), [0, 1]);
    press(&app, "escape", cx);
    app.update(cx, |window, cx| window.right_click(cell(2, ARTIST), cx));
    assert_eq!(selected(&app, cx), [2]);
}

#[gpui_kit::test]
fn tracks_are_swapped_and_merged(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    app.select(&[1], cx);
    app.dispatch(SwapArtistAndTitle, cx);
    let track = app.playlist(cx).tracks[1].clone();
    assert_eq!(
        (track.artist.as_str(), track.title.as_str()),
        ("Sing It Back", "Moloko")
    );

    // Merging needs exactly one track
    app.select(&[1, 2], cx);
    app.dispatch(MergeWithPrevious, cx);
    assert_eq!(app.playlist(cx).tracks.len(), 3);

    app.select(&[1], cx);
    app.dispatch(MergeWithPrevious, cx);
    assert_eq!(artists(&app, cx), ["Daft Punk", "Stardust"]);
    assert_eq!(selected(&app, cx), [0]);
}

#[gpui_kit::test]
fn recalculating_replaces_the_play_times(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    double_click(&app, 0, PLAY_TIME, cx);
    type_text(&app, "59:59", cx);
    press(&app, "enter", cx);
    app.dispatch(RecalculatePlayTimes, cx);
    let playlist = app.playlist(cx);
    let start_times: Vec<_> = playlist.tracks.iter().map(|track| track.start_time.unwrap()).collect();
    let expected = start_times[0].duration_until(start_times[1]);
    assert_eq!(playlist.tracks[0].play_time.unwrap().as_secs(), expected.as_secs());
}

#[gpui_kit::test]
fn invalid_cell_text_stops_the_other_commands(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    double_click(&app, 0, PLAY_TIME, cx);
    type_text(&app, "soon", cx);
    app.dispatch(DuplicateTracks, cx);
    app.dispatch(AddTrack, cx);
    assert!(is_editing(&app, cx));
    assert_eq!(app.playlist(cx).tracks.len(), 3);
}

#[gpui_kit::test]
fn name_and_date_are_edited_in_the_header(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    let before = app.playlist(cx);
    app.update(cx, |window, cx| window.click("edit-details", cx));
    type_text(&app, "New Year", cx);
    press(&app, "tab", cx);
    type_text(&app, "31.12.2024", cx);
    press(&app, "enter", cx);
    let playlist = app.playlist(cx);
    assert_eq!(playlist.name, "New Year");
    assert_eq!(playlist.date.unwrap().date().to_string(), "2024-12-31");
    assert!(!has_element(&app, "details-form", cx));

    app.dispatch(Undo, cx);
    assert_eq!(app.playlist(cx), before);
}

#[gpui_kit::test]
fn total_time_in_the_header_scales_the_play_times(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    let before = app.playlist(cx);
    app.dispatch(EditDetails, cx);
    press(&app, "shift-tab", cx);
    type_text(&app, "2:00", cx);
    press(&app, "enter", cx);
    assert!(has_element(&app, "details-error", cx));
    type_text(&app, "2h", cx);
    press(&app, "enter", cx);
    assert!(!has_element(&app, "details-form", cx));
    assert_eq!(app.playlist(cx).total_duration().unwrap().as_hours(), 2);

    app.dispatch(Undo, cx);
    assert_eq!(app.playlist(cx), before);
}

#[gpui_kit::test]
fn escape_closes_the_name_and_date_fields(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    let before = app.playlist(cx);
    app.dispatch(EditDetails, cx);
    type_text(&app, "Other", cx);
    press(&app, "escape", cx);
    assert!(!has_element(&app, "details-form", cx));
    assert_eq!(app.playlist(cx), before);
}

#[gpui_kit::test]
fn invalid_date_keeps_the_fields_open(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    let before = app.playlist(cx);
    app.dispatch(EditDetails, cx);
    press(&app, "tab", cx);
    type_text(&app, "32.12.2024", cx);
    press(&app, "enter", cx);
    assert!(has_element(&app, "details-error", cx));
    app.dispatch(AddTrack, cx);
    assert!(has_element(&app, "details-form", cx));
    assert_eq!(app.playlist(cx), before);

    type_text(&app, "", cx);
    press(&app, "backspace", cx);
    press(&app, "enter", cx);
    assert_eq!(app.playlist(cx).date, None);
}

#[gpui_kit::test]
fn other_commands_save_the_name_and_date_first(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    app.dispatch(EditDetails, cx);
    type_text(&app, "New name", cx);
    app.dispatch(AddTrack, cx);
    assert_eq!(app.playlist(cx).name, "New name");
    assert_eq!(app.playlist(cx).tracks.len(), 4);
    assert!(is_editing(&app, cx));
}

#[gpui_kit::test]
fn hiding_empty_columns_saves_the_cell_first(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    app.dispatch(ToggleEmptyColumns, cx);
    double_click(&app, 0, END_TIME, cx);
    type_text(&app, "later", cx);
    app.dispatch(ToggleEmptyColumns, cx);
    // The invalid text would otherwise stay in a cell that nobody sees
    assert!(has_element(&app, "cell-error", cx));

    type_text(&app, "", cx);
    press(&app, "backspace", cx);
    app.dispatch(ToggleEmptyColumns, cx);
    assert!(!is_editing(&app, cx));
    let has_editor = app
        .view
        .read_with(cx, |view, cx| view.table().read(cx).delegate().is_editing());
    assert!(!has_editor);
}

/// Get the element id of a table cell, which the table component makes from the row and the column.
fn cell(row: usize, column: usize) -> ElementId {
    ("table-cell", (row as u64) << 32 | column as u64).into()
}

/// Click a table cell with the given modifier keys held.
fn click(app: &TestApp, row: usize, column: usize, modifiers: Modifiers, cx: &mut TestAppContext) {
    app.update(cx, |window, cx| {
        window.click_with_modifiers(cell(row, column), modifiers, cx);
    });
}

/// Double-click a table cell.
fn double_click(app: &TestApp, row: usize, column: usize, cx: &mut TestAppContext) {
    app.update(cx, |window, cx| window.double_click(cell(row, column), cx));
}

/// Press a key or a shortcut.
fn press(app: &TestApp, key: &str, cx: &mut TestAppContext) {
    app.update(cx, |window, cx| window.press(key, cx));
}

/// Replace the text of the edited cell.
fn type_text(app: &TestApp, text: &str, cx: &mut TestAppContext) {
    let select_all = if cfg!(target_os = "macos") { "cmd-a" } else { "ctrl-a" };
    press(app, select_all, cx);
    app.update(cx, |window, cx| window.input(text, cx));
}

/// Return true when a table cell is being edited.
fn is_editing(app: &TestApp, cx: &mut TestAppContext) -> bool {
    has_element(app, "cell-editor", cx)
}

/// Return true when the window shows the element with the given id.
fn has_element(app: &TestApp, id: &'static str, cx: &mut TestAppContext) -> bool {
    app.update(cx, |window, _| window.try_find(id).is_some())
}

/// Get the indices of the selected tracks.
fn selected(app: &TestApp, cx: &TestAppContext) -> Vec<usize> {
    app.view
        .read_with(cx, |view, cx| view.table().read(cx).selected_rows(cx))
}

/// Get the artists of the open playlist in order.
fn artists(app: &TestApp, cx: &TestAppContext) -> Vec<String> {
    let tracks = app.playlist(cx).tracks;
    tracks.into_iter().map(|track| track.artist).collect()
}

/// Drag a track by its number onto another one.
fn drag(app: &TestApp, from: usize, to: usize, cx: &mut TestAppContext) {
    app.update(cx, |window, cx| {
        window.drag_to(cell(from, NUMBER), cell(to, NUMBER), cx);
    });
}
