//! Helpers for the tests that drive the main view in a headless window.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{Action, AnyWindowHandle, AppContext as _, Entity, TestAppContext, WindowOptions};

use crate::app::AppView;
use crate::theme::ThemePreference;

/// The main window with its view.
pub struct TestApp {
    /// Handle of the window.
    pub window: AnyWindowHandle,
    /// The production view.
    pub view: Entity<AppView>,
}

impl TestApp {
    /// Open the main window and wait until it is ready.
    pub fn open(cx: &TestAppContext) -> Self {
        let opened = Rc::new(RefCell::new(None));
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::theme::install(ThemePreference::Dark, cx);
            crate::menus::install(cx);
            let opening = gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| AppView::new(window, cx))
            });
            let opened = Rc::clone(&opened);
            cx.spawn(async move |_| *opened.borrow_mut() = Some(opening.await))
                .detach();
        });
        cx.run_until_parked();
        let (window, view) = opened.take().expect("the window opened").expect("no window error");
        Self { window, view }
    }

    /// Send an action to the focused element, as the menus and shortcuts do.
    pub fn dispatch(&self, action: impl Action, cx: &mut TestAppContext) {
        cx.dispatch_action(self.window, action);
        cx.run_until_parked();
    }
}
