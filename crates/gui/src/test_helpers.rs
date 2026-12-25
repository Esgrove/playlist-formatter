//! Helpers for the tests that drive the main view in a headless window.

use std::cell::RefCell;
use std::rc::Rc;

use cli_tools_common::test_support::TempTree;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{Action, AnyWindowHandle, App, AppContext as _, Entity, TestAppContext, Window, WindowOptions};

use playlist_formatter::config::UserConfig;
use playlist_formatter::playlist::Playlist;
use playlist_formatter::types::OutputFormat;

use crate::app::AppView;
use crate::settings::SettingsFile;
use crate::theme::ThemePreference;

/// Path of the settings in the files of a test.
pub const SETTINGS_FILE: &str = "data/gui-settings.json";

/// Directory for saving in the files of a test, from the user config.
pub const SAVE_DIRECTORY: &str = "saved";

/// A formatted playlist with three tracks.
pub const PLAYLIST: &str = "Artist,,Title,Time,Playtime,Start time
Daft Punk,-,Around the World,0:00:00,0:07:09,22:00:00
Moloko,-,Sing It Back,0:07:09,0:04:51,22:07:09
Stardust,-,Music Sounds Better With You,0:12:00,0:06:43,22:12:00
";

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
        let config = UserConfig {
            save_dir: Some(files.join(SAVE_DIRECTORY)),
            output_format: Some(OutputFormat::Txt),
        };
        let opened = Rc::new(RefCell::new(None));
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::theme::install(ThemePreference::Dark, cx);
            crate::menus::install(cx);
            let opening = gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                window.activate_window();
                cx.new(|cx| AppView::new(settings, config, window, cx))
            });
            let opened = Rc::clone(&opened);
            cx.spawn(async move |_| *opened.borrow_mut() = Some(opening.await))
                .detach();
        });
        cx.run_until_parked();
        let (window, view) = opened.take().expect("the window opened").expect("no window error");
        Self { window, view, files }
    }

    /// Open the main window with the formatted test playlist.
    pub fn open_playlist(cx: &mut TestAppContext) -> Self {
        Self::open_file("set 24.12.2024.csv", PLAYLIST, cx)
    }

    /// Open the main window with a playlist file that has the given content.
    pub fn open_file(name: &str, content: &str, cx: &mut TestAppContext) -> Self {
        let app = Self::open(cx);
        let path = app.files.file_with(name, content);
        app.update(cx, |window, cx| {
            app.view.update(cx, |view, cx| view.open_file(path, window, cx));
        });
        app
    }

    /// Send an action to the focused element, as the menus and shortcuts do.
    pub fn dispatch(&self, action: impl Action, cx: &mut TestAppContext) {
        cx.dispatch_action(self.window, action);
        cx.run_until_parked();
    }

    /// Get a copy of the open playlist.
    pub fn playlist(&self, cx: &TestAppContext) -> Playlist {
        self.view
            .read_with(cx, |view, cx| view.playlist(cx).cloned())
            .expect("a playlist is open")
    }

    /// Select the tracks with the given indices in the table.
    pub fn select(&self, rows: &[usize], cx: &mut TestAppContext) {
        let table = self.view.read_with(cx, |view, _| view.table().clone());
        table.update(cx, |table, cx| table.set_selected_rows(rows.iter().copied(), cx));
        cx.run_until_parked();
    }

    /// Draw the window and run some steps in it, then wait until everything they started is done.
    pub fn update<R>(&self, cx: &mut TestAppContext, steps: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        let result = cx
            .update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                steps(window, cx)
            })
            .expect("the window is open");
        cx.run_until_parked();
        result
    }
}
