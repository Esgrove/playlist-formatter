//! Tests that drive the real view in a headless window.

use gpui_kit::component::Theme;
use gpui_kit::{AppContext as _, Focusable as _, TestAppContext, px, size};

use crate::menus::{About, UseDarkTheme, UseLightTheme};
use crate::settings::SettingsFile;
use crate::test_helpers::{SETTINGS_FILE, TestApp};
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
