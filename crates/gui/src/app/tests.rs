//! Tests that drive the real view in a headless window.

use gpui_kit::{AppContext as _, Focusable as _, TestAppContext};

use crate::menus::About;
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
