//! Tests that drive the real view in a headless window.

use gpui_kit::component::Theme;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AppContext as _, Focusable as _, TestAppContext, px, size};

use crate::menus::{About, OpenFile, OpenRecentFile, UseDarkTheme, UseLightTheme};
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
    let app = TestApp::open_playlist(PLAYLIST, cx);
    let missing = app.files.join("missing.csv");
    app.dispatch(OpenRecentFile(missing.clone()), cx);

    app.view.read_with(cx, |view, _| {
        let message = view.message.as_ref().unwrap();
        assert!(message.is_error);
        assert!(message.text.contains("missing.csv"), "{}", message.text);
        assert!(!view.settings.settings.recent_files.contains(&missing));
    });
    assert_eq!(app.playlist(cx).tracks.len(), 3);

    app.update(cx, |window, cx| window.click("close-message", cx));
    app.view.read_with(cx, |view, _| assert_eq!(view.message, None));
}
