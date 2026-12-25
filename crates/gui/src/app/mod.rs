//! The main view: the window content and the handlers of the application actions.

mod render;
#[cfg(test)]
mod tests;

#[cfg(target_os = "windows")]
use gpui_kit::Entity;
#[cfg(target_os = "windows")]
use gpui_kit::component::menu::AppMenuBar;
use gpui_kit::{App, Context, FocusHandle, Focusable, PromptLevel, Window};

/// Name of the app in the title bar, the menus, and the dialogs.
pub const APP_TITLE: &str = "Playlist Formatter";

/// Key context of the main view, which scopes its shortcuts.
pub const KEY_CONTEXT: &str = "PlaylistFormatter";

/// The content of the main window.
pub struct AppView {
    /// Focus of the view itself, which has it when no control does, so the shortcuts always work.
    focus_handle: FocusHandle,
    /// The menu bar in the window, since Windows has no native one.
    #[cfg(target_os = "windows")]
    menu_bar: Entity<AppMenuBar>,
}

impl AppView {
    /// Create the view and focus it.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);
        Self {
            focus_handle,
            #[cfg(target_os = "windows")]
            menu_bar: AppMenuBar::new(cx),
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
