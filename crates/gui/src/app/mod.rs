//! The main view: the window content and the handlers of the application actions.

mod copying;
mod details_form;
#[cfg(test)]
mod editing_tests;
mod files;
mod message;
mod render;
mod saving;
#[cfg(test)]
mod saving_tests;
#[cfg(test)]
mod tests;

#[cfg(target_os = "windows")]
use gpui_kit::component::menu::AppMenuBar;
use gpui_kit::component::table::{TableEvent, TableState};
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, PromptLevel, SharedString, Subscription, Task,
    Window, WindowBounds,
};

use playlist_formatter::config::UserConfig;
use playlist_formatter::document::PlaylistDocument;
use playlist_formatter::playlist::Playlist;

use self::details_form::DetailsForm;
use self::saving::DiskVersion;
use crate::menus::MenuState;
use crate::settings::{SettingsFile, WindowSettings};
use crate::theme::ThemePreference;
use crate::track_table::TrackTable;
use crate::{menus, theme};

/// Name of the app in the title bar, the menus, and the dialogs.
pub const APP_TITLE: &str = "Playlist Formatter";

/// Key context of the main view, which scopes its shortcuts.
pub const KEY_CONTEXT: &str = "PlaylistFormatter";

/// The content of the main window.
pub struct AppView {
    /// Focus of the view itself, which has it when no control does, so the shortcuts always work.
    focus_handle: FocusHandle,
    /// The open playlist.
    document: Option<Entity<PlaylistDocument>>,
    /// The table of its tracks.
    table: Entity<TableState<TrackTable>>,
    /// The name, date, and total time fields while those are edited.
    details_form: Option<DetailsForm>,
    /// Updates the window after each change to the open playlist.
    document_subscription: Option<Subscription>,
    /// The task that reads a file to open. Dropping it cancels opening the file.
    loading: Option<Task<()>>,
    /// The steps that wait for the answer to a dialog.
    dialog: Option<Task<()>>,
    /// The file of the playlist as it was last read or saved.
    disk_version: Option<DiskVersion>,
    /// The message in the message bar.
    message: Option<SharedString>,
    /// The settings and their file.
    settings: SettingsFile,
    /// The user config of `playfmt`, which has the defaults for saving.
    config: UserConfig,
    /// The state that the menus show now.
    menu_state: MenuState,
    /// Follow the system appearance and the window size, and save the settings when the app quits.
    _subscriptions: [Subscription; 5],
    /// The menu bar in the window, since Windows has no native one.
    #[cfg(target_os = "windows")]
    menu_bar: Entity<AppMenuBar>,
}

impl AppView {
    /// Create the view and focus it.
    pub fn new(settings: SettingsFile, config: UserConfig, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);
        window.on_window_should_close(cx, |window, cx| {
            window.dispatch_action(Box::new(menus::Quit), cx);
            false
        });
        // A handler of the app and not of the view, since the menus also work when no window is active
        let view = cx.weak_entity();
        let handle = window.window_handle();
        App::on_action(cx, move |_: &menus::Quit, cx: &mut App| {
            let view = view.clone();
            // The window is in use while it handles the action itself
            cx.defer(move |cx| {
                let quitting = handle.update(cx, |_, window, cx| view.update(cx, |view, cx| view.quit(window, cx)));
                if !matches!(quitting, Ok(Ok(()))) {
                    cx.quit();
                }
            });
        });
        let table = cx.new(|cx| {
            TableState::new(TrackTable::default(), window, cx)
                .multiple(true)
                .sortable(false)
                .col_movable(false)
        });
        let subscriptions = [
            cx.observe_window_appearance(window, |view, _, cx| theme::apply(view.settings.settings.theme, cx)),
            cx.observe_window_bounds(window, |view, window, cx| {
                view.remember_window_size(window);
                view.fit_columns(window, cx);
            }),
            cx.subscribe(&table, |_, table, event, cx| match event {
                TableEvent::ColumnWidthsChanged(widths) => {
                    table.update(cx, |table, _| table.delegate_mut().remember_widths(widths));
                }
                TableEvent::RightClickedRow(Some(row)) => {
                    table.update(cx, |table, cx| TrackTable::select_for_menu(table, *row, cx));
                }
                _ => {}
            }),
            // The menus and the toolbar show whether anything is selected
            cx.observe(&table, |_, _, cx| cx.notify()),
            cx.on_app_quit(|view, _| {
                view.settings.save();
                async {}
            }),
        ];
        let view = Self {
            focus_handle,
            document: None,
            table,
            details_form: None,
            document_subscription: None,
            loading: None,
            dialog: None,
            disk_version: None,
            message: None,
            config,
            menu_state: MenuState::default(),
            settings,
            _subscriptions: subscriptions,
            #[cfg(target_os = "windows")]
            menu_bar: AppMenuBar::new(cx),
        };
        menus::set_menus(&view.menu_state, cx);
        view
    }

    /// Get the open playlist.
    pub fn playlist<'a>(&self, cx: &'a App) -> Option<&'a Playlist> {
        self.document.as_ref().map(|document| document.read(cx).playlist())
    }

    /// Get the table of the tracks.
    #[cfg(test)]
    pub const fn table(&self) -> &Entity<TableState<TrackTable>> {
        &self.table
    }

    /// Change the theme.
    fn set_theme(&mut self, theme: ThemePreference, cx: &mut Context<Self>) {
        self.settings.settings.theme = theme;
        self.settings.save();
        theme::apply(theme, cx);
        cx.notify();
    }

    /// Update everything that shows the playlist after it has changed.
    fn document_changed(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.table
            .update(cx, |table, cx| table.delegate_mut().update_columns(cx));
        self.fit_columns(window, cx);
        self.update_title(window, cx);
        cx.notify();
    }

    /// Fit the columns to the window, and make the table read its rows and columns again.
    fn fit_columns(&self, window: &Window, cx: &mut Context<Self>) {
        self.table.update(cx, |table, cx| {
            table.delegate_mut().fit_width(window.viewport_size().width);
            table.refresh(cx);
        });
    }

    /// Show or hide the table columns that have no values.
    fn toggle_empty_columns(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // An edited cell can be in a column that disappears
        if !self.finish_editing(window, cx) {
            return;
        }
        self.table.update(cx, |table, cx| {
            let show = !table.delegate().shows_empty_columns();
            table.delegate_mut().set_show_empty_columns(show, cx);
        });
        self.fit_columns(window, cx);
        cx.notify();
    }

    /// Remember the window size, which is saved when the app quits.
    fn remember_window_size(&mut self, window: &Window) {
        let bounds = window.window_bounds();
        let size = bounds.get_bounds().size;
        self.settings.settings.window = Some(WindowSettings {
            width: size.width.into(),
            height: size.height.into(),
            maximized: matches!(bounds, WindowBounds::Maximized(_)),
        });
    }

    /// Update the menus when something they show has changed.
    fn update_menus(&mut self, cx: &mut Context<Self>) {
        let document = self.document.as_ref().map(|document| document.read(cx));
        let state = MenuState {
            theme: self.settings.settings.theme,
            recent_files: self.settings.settings.recent_files.clone(),
            has_playlist: self.document.is_some(),
            selected_tracks: TrackTable::selection(self.table.read(cx), cx).len(),
            can_undo: document.is_some_and(PlaylistDocument::can_undo),
            can_redo: document.is_some_and(PlaylistDocument::can_redo),
            shows_empty_columns: self.table.read(cx).delegate().shows_empty_columns(),
        };
        if state != self.menu_state {
            menus::set_menus(&state, cx);
            self.menu_state = state;
            #[cfg(target_os = "windows")]
            self.menu_bar.update(cx, AppMenuBar::reload);
        }
    }

    /// Show the version and build information.
    fn show_about(window: &mut Window, cx: &mut Context<Self>) {
        let detail = concat!("Version ", env!("VERSION_INFO"));
        // Nothing waits for the only answer
        drop(window.prompt(PromptLevel::Info, APP_TITLE, Some(detail), &["OK"], cx));
    }
}

impl Focusable for AppView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}
