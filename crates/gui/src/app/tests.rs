//! Tests that drive the real view in a headless window.

use gpui_kit::component::Theme;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AppContext as _, Focusable as _, Pixels, TestAppContext, px, size};

use crate::menus::{
    About, CopyNumberedTracks, CopyTracks, OpenFile, OpenRecentFile, ToggleEmptyColumns, UseDarkTheme, UseLightTheme,
};
use crate::settings::SettingsFile;
use crate::test_helpers::{PLAYLIST, SETTINGS_FILE, TestApp};
use crate::theme::ThemePreference;

#[gpui_kit::test]
fn window_opens_with_the_view_focused(cx: &mut TestAppContext) {
    let app = TestApp::open(cx);
    let focused = cx
        .update_window(app.window, |_, window, cx| {
            app.view.read(cx).focus_handle(cx).is_focused(window)
        })
        .unwrap();
    assert!(focused);
}

#[gpui_kit::test]
fn about_shows_the_version(cx: &mut TestAppContext) {
    let app = TestApp::open(cx);
    app.dispatch(About, cx);
    let (title, detail) = cx.pending_prompt().unwrap();
    assert_eq!(title, "Playlist Formatter");
    assert!(detail.contains(env!("CARGO_PKG_VERSION")), "{detail}");
}

#[gpui_kit::test]
fn theme_actions_change_and_save_the_theme(cx: &mut TestAppContext) {
    let app = TestApp::open(cx);
    app.dispatch(UseLightTheme, cx);
    assert!(!cx.read(|cx| Theme::global(cx).is_dark()));
    let saved = SettingsFile::load_from(app.files.join(SETTINGS_FILE)).settings;
    assert_eq!(saved.theme, ThemePreference::Light);
    app.dispatch(UseDarkTheme, cx);
    assert!(cx.read(|cx| Theme::global(cx).is_dark()));
}

#[gpui_kit::test]
fn quitting_saves_the_window_size(cx: &TestAppContext) {
    let app = TestApp::open(cx);
    cx.simulate_window_resize(app.window, size(px(1000.0), px(640.0)));
    cx.run_until_parked();
    cx.quit();
    let window = SettingsFile::load_from(app.files.join(SETTINGS_FILE)).settings.window;
    let window = window.expect("the window size was saved");
    assert_eq!((window.width, window.height, window.maximized), (1000.0, 640.0, false));
}

#[gpui_kit::test]
fn choosing_a_file_opens_it(cx: &mut TestAppContext) {
    let app = TestApp::open(cx);
    let path = app.files.file_with("set 24.12.2024.csv", PLAYLIST);
    app.dispatch(OpenFile, cx);
    cx.simulate_path_prompt_response(|_| Some(vec![path.clone()]));
    cx.run_until_parked();

    assert_eq!(app.playlist(cx).tracks.len(), 3);
    let saved = SettingsFile::load_from(app.files.join(SETTINGS_FILE)).settings;
    assert_eq!(saved.recent_files, [path]);
}

#[gpui_kit::test]
fn cancelling_the_file_dialog_changes_nothing(cx: &mut TestAppContext) {
    let app = TestApp::open(cx);
    app.dispatch(OpenFile, cx);
    cx.simulate_path_prompt_response(|_| None);
    cx.run_until_parked();
    app.view.read_with(cx, |view, _| {
        assert!(view.document.is_none());
        assert_eq!(view.message, None);
    });
}

#[gpui_kit::test]
fn failing_to_open_keeps_the_playlist_and_shows_every_cause(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    let missing = app.files.join("missing.csv");
    app.dispatch(OpenRecentFile(missing.clone()), cx);

    app.view.read_with(cx, |view, _| {
        let message = view.message.as_ref().unwrap();
        assert!(message.contains("missing.csv"), "{message}");
        assert!(!view.settings.settings.recent_files.contains(&missing));
    });
    assert_eq!(app.playlist(cx).tracks.len(), 3);

    app.update(cx, |window, cx| window.click("close-message", cx));
    app.view.read_with(cx, |view, _| assert_eq!(view.message, None));
}

#[gpui_kit::test]
fn table_shows_the_tracks_and_only_columns_with_values(cx: &mut TestAppContext) {
    let app = TestApp::open_file("set.txt", "#\tTrack Title\tArtist\n1\tOne More Time\tDaft Punk\n", cx);
    let headers =
        |app: &TestApp, cx: &TestAppContext| app.view.read_with(cx, |view, cx| view.table.read(cx).headers(cx));
    assert_eq!(headers(&app, cx), ["#", "Artist", "Title"]);
    app.dispatch(ToggleEmptyColumns, cx);
    assert_eq!(headers(&app, cx), ["#", "Artist", "Title", "Play time", "Start", "End"]);
}

#[gpui_kit::test]
fn line_marks_a_break_in_the_set(cx: &mut TestAppContext) {
    let playlist = "Artist,,Title,Start time\nA,-,One,20:00:00\nB,-,Two,20:05:00\nC,-,Three,20:30:00\n";
    let app = TestApp::open_file("set.csv", playlist, cx);
    let breaks = app.update(cx, |window, _| {
        [0_usize, 1, 2].map(|row| window.try_find(("break", row)).is_some())
    });
    assert_eq!(breaks, [false, false, true]);
}

#[gpui_kit::test]
fn columns_fill_the_window(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    for width in [900.0, 1400.0] {
        cx.simulate_window_resize(app.window, size(px(width), px(600.0)));
        cx.run_until_parked();
        let total = app.view.read_with(cx, |view, cx| {
            let table = view.table.read(cx);
            (0..6).filter_map(|column| table.col_width(column)).sum::<Pixels>()
        });
        assert!(total <= px(width) && total > px(width - 20.0), "{total} of {width}");
    }
}

#[gpui_kit::test]
fn copying_takes_the_selection_or_else_every_track(cx: &mut TestAppContext) {
    let app = TestApp::open_playlist(cx);
    let clipboard = |cx: &TestAppContext| cx.read_from_clipboard().and_then(|item| item.text()).unwrap();
    app.dispatch(CopyNumberedTracks, cx);
    assert_eq!(clipboard(cx).lines().count(), 3);

    app.select(&[1, 2], cx);
    app.dispatch(CopyTracks, cx);
    assert_eq!(
        clipboard(cx),
        "Moloko - Sing It Back\nStardust - Music Sounds Better With You"
    );
}

#[gpui_kit::test]
fn copying_without_a_playlist_leaves_the_clipboard(cx: &mut TestAppContext) {
    let app = TestApp::open(cx);
    app.dispatch(CopyTracks, cx);
    assert!(cx.read_from_clipboard().is_none());
}
