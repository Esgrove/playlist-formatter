//! Application actions, their keyboard shortcuts, and the native menu bar.
//!
//! The main view handles most actions, so they work the same from the menu bar, the shortcuts, and the toolbar.
//! Shortcuts use Command on macOS and Control on Windows.

#[cfg(target_os = "windows")]
use gpui_kit::base::GlobalState;
use gpui_kit::{App, KeyBinding, Menu, MenuItem, SystemMenuType};

use crate::app::APP_TITLE;
use crate::theme::ThemePreference;

/// Add the main modifier of the platform to a key, which is Command on macOS and Control elsewhere.
macro_rules! primary {
    ($key:literal) => {
        if cfg!(target_os = "macos") {
            concat!("cmd-", $key)
        } else {
            concat!("ctrl-", $key)
        }
    };
}

/// Define actions without data. The `actions` macro of gpui-kit does not derive `Eq`, which Clippy asks for.
macro_rules! unit_actions {
    ($($(#[$attribute:meta])* $name:ident),* $(,)?) => {
        $(
            $(#[$attribute])*
            #[derive(Debug, Clone, Default, PartialEq, Eq, gpui_kit::Action)]
            #[action(namespace = playlist_formatter)]
            pub struct $name;
        )*
    };
}

unit_actions!(
    /// Quits the app.
    Quit,
    /// Shows the version and build information.
    About,
    /// Follows the light or dark appearance of the system.
    UseSystemTheme,
    /// Uses the light theme.
    UseLightTheme,
    /// Uses the dark theme.
    UseDarkTheme,
);

/// Bind the shortcuts and set the menu bar.
pub fn install(cx: &mut App) {
    cx.on_action(|_: &Quit, cx: &mut App| cx.quit());
    cx.bind_keys([KeyBinding::new(primary!("q"), Quit, None)]);
    set_menus(ThemePreference::default(), cx);
}

/// Build the menu bar, with a check mark on the theme in use.
///
/// macOS has the application menu, and other platforms have About and Quit in the other menus.
#[cfg_attr(
    not(target_os = "windows"),
    expect(
        clippy::needless_pass_by_ref_mut,
        reason = "only Windows changes the app, to give the menus to the menu bar in the window"
    )
)]
pub fn set_menus(theme: ThemePreference, cx: &mut App) {
    let mut menus = Vec::new();
    if cfg!(target_os = "macos") {
        menus.push(Menu::new(APP_TITLE).items([
            MenuItem::action(format!("About {APP_TITLE}"), About),
            MenuItem::separator(),
            MenuItem::os_submenu("Services", SystemMenuType::Services),
            MenuItem::separator(),
            MenuItem::action(format!("Quit {APP_TITLE}"), Quit),
        ]));
    } else {
        menus.push(Menu::new("File").items([MenuItem::action("Quit", Quit)]));
    }
    menus.push(Menu::new("View").items([MenuItem::submenu(Menu::new("Theme").items([
        MenuItem::action("System", UseSystemTheme).checked(theme == ThemePreference::System),
        MenuItem::action("Light", UseLightTheme).checked(theme == ThemePreference::Light),
        MenuItem::action("Dark", UseDarkTheme).checked(theme == ThemePreference::Dark),
    ]))]));
    if !cfg!(target_os = "macos") {
        menus.push(Menu::new("Help").items([MenuItem::action(format!("About {APP_TITLE}"), About)]));
    }
    cx.set_menus(menus);
    #[cfg(target_os = "windows")]
    {
        let menus = cx.get_menus().unwrap_or_default();
        GlobalState::global_mut(cx).set_app_menus(menus);
    }
}
