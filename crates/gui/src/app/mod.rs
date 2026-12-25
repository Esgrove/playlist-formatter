//! The main view: the window content and the handlers of the application actions.

mod files;
mod message;
mod render;
#[cfg(test)]
mod tests;

#[cfg(target_os = "windows")]
use gpui_kit::component::menu::AppMenuBar;
use gpui_kit::{App, Context, Entity, FocusHandle, Focusable, PromptLevel, Subscription, Task, Window, WindowBounds};

use playlist_formatter::document::PlaylistDocument;
use playlist_formatter::playlist::Playlist;

use self::message::Message;
use crate::menus::MenuState;
use crate::settings::{SettingsFile, WindowSettings};
use crate::theme::ThemePreference;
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
    /// The task that reads a file to open. Dropping it cancels opening the file.
    loading: Option<Task<()>>,
    /// The message in the message bar.
    message: Option<Message>,
    /// The settings and their file.
    settings: SettingsFile,
    /// The state that the menus show now.
    menu_state: MenuState,
    /// Follow the system appearance and the window size, and save the settings when the app quits.
    _subscriptions: [Subscription; 3],
    /// The menu bar in the window, since Windows has no native one.
    #[cfg(target_os = "windows")]
    menu_bar: Entity<AppMenuBar>,
}

impl AppView {
    /// Create the view and focus it.
    pub fn new(settings: SettingsFile, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);
        window.on_window_should_close(cx, |window, cx| {
            window.dispatch_action(Box::new(menus::Quit), cx);
            false
        });
        let subscriptions = [
            cx.observe_window_appearance(window, |view, _, cx| theme::apply(view.settings.settings.theme, cx)),
            cx.observe_window_bounds(window, |view, window, _| view.remember_window_size(window)),
            cx.on_app_quit(|view, _| {
                view.settings.save();
                async {}
            }),
        ];
        let view = Self {
            focus_handle,
            document: None,
            loading: None,
            message: None,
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

    /// Change the theme.
    fn set_theme(&mut self, theme: ThemePreference, cx: &mut Context<Self>) {
        self.settings.settings.theme = theme;
        self.settings.save();
        theme::apply(theme, cx);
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
        let state = MenuState {
            theme: self.settings.settings.theme,
            recent_files: self.settings.settings.recent_files.clone(),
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
