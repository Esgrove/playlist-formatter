//! Helpers for the tests that drive the main view in a headless window.

use std::cell::RefCell;
use std::rc::Rc;

use cli_tools_common::test_support::TempTree;
use gpui_kit::{Action, AnyWindowHandle, AppContext as _, Entity, TestAppContext, WindowOptions};

use crate::app::AppView;
use crate::settings::SettingsFile;
use crate::theme::ThemePreference;

/// Path of the settings in the files of a test.
pub const SETTINGS_FILE: &str = "data/gui-settings.json";

/// The main window with its view.
pub struct TestApp {
    /// Handle of the window.
    pub window: AnyWindowHandle,
    /// The production view.
    pub view: Entity<AppView>,
    /// The user data of this window, and the files that a test needs.
    pub files: TempTree,
}

impl TestApp {
    /// Open the main window and wait until it is ready.
    pub fn open(cx: &TestAppContext) -> Self {
        let files = TempTree::new();
        let settings = SettingsFile::load_from(files.join(SETTINGS_FILE));
        let opened = Rc::new(RefCell::new(None));
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::theme::install(ThemePreference::Dark, cx);
            crate::menus::install(cx);
            let opening = gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| AppView::new(settings, window, cx))
            });
            let opened = Rc::clone(&opened);
            cx.spawn(async move |_| *opened.borrow_mut() = Some(opening.await))
                .detach();
        });
        cx.run_until_parked();
        let (window, view) = opened.take().expect("the window opened").expect("no window error");
        Self { window, view, files }
    }

    /// Send an action to the focused element, as the menus and shortcuts do.
    pub fn dispatch(&self, action: impl Action, cx: &mut TestAppContext) {
        cx.dispatch_action(self.window, action);
        cx.run_until_parked();
    }
}
