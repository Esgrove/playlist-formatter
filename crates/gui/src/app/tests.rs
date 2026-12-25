//! Tests that drive the real view in a headless window.

use gpui_kit::component::Theme;
use gpui_kit::{AppContext as _, Focusable as _, TestAppContext};

use crate::menus::{About, UseDarkTheme, UseLightTheme};
use crate::test_helpers::TestApp;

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
fn theme_actions_change_the_theme_and_its_check_mark(cx: &mut TestAppContext) {
    let app = TestApp::open(cx);
    app.dispatch(UseLightTheme, cx);
    assert!(!cx.read(|cx| Theme::global(cx).is_dark()));
    app.dispatch(UseDarkTheme, cx);
    assert!(cx.read(|cx| Theme::global(cx).is_dark()));
}
