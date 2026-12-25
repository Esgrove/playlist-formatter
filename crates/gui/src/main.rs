//! The Playlist Formatter desktop app: views, edits, and saves DJ playlists.
//!
//! This file parses the command line and opens the main window.
//! `app` holds the main view, `menus` the actions with their shortcuts and the menu bar,
//! `settings` what the app remembers, and `theme` the colors.

#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

// The Action derive generates `gpui::` paths, which resolve through the kit under this name.
extern crate gpui_kit as gpui;

mod app;
mod menus;
mod settings;
#[cfg(feature = "snapshot")]
mod snapshot;
#[cfg(test)]
mod test_helpers;
mod theme;

use clap::Parser;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Pixels, Size, TitlebarOptions, WindowBounds, WindowOptions, px, size,
};
use log::LevelFilter;

use crate::app::{APP_TITLE, AppView};
use crate::settings::{SettingsFile, WindowSettings};

/// Window size on a display that has room for it.
const DEFAULT_WINDOW_SIZE: Size<Pixels> = size(px(1200.0), px(800.0));

/// Smallest window size, which still fits the toolbar and the main table columns.
const MINIMUM_WINDOW_SIZE: Size<Pixels> = size(px(720.0), px(400.0));

/// View, edit, and save DJ playlists.
#[derive(Debug, Parser)]
#[command(version = env!("VERSION_INFO"), about)]
struct Args {
    /// Log level
    #[arg(short, long, value_name = "LEVEL", default_value = "info")]
    log: LevelFilter,
}

/// Parse the arguments and run the app until its window closes.
fn main() {
    let args = Args::parse();
    env_logger::Builder::new()
        .filter_level(LevelFilter::Warn)
        .filter_module(env!("CARGO_CRATE_NAME"), args.log)
        .filter_module("playlist_formatter", args.log)
        .init();

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx: &mut App| {
            let settings = SettingsFile::load();
            gpui_kit::init(cx);
            theme::install(settings.settings.theme, cx);
            menus::install(cx);
            open_main_window(settings, cx);
            cx.activate(true);
        });
}

/// Open the main window, and quit the app when it closes or cannot be opened.
fn open_main_window(settings: SettingsFile, cx: &mut App) {
    let options = window_options(settings.settings.window, cx);
    let opening = gpui_kit::open_window(options, cx, move |window, cx| {
        cx.new(|cx| AppView::new(settings, window, cx))
    });
    // The window opens asynchronously, so the rest of the setup waits for it
    cx.spawn(async move |cx| {
        let opened = opening.await;
        cx.update(|cx| match opened {
            Ok((window, _)) => watch_main_window(window, cx),
            Err(error) => {
                log::error!("Failed to open the main window: {error:#}");
                cx.quit();
            }
        });
    })
    .detach();
}

/// Quit the app when the main window closes, and take a snapshot of the window when that feature is on.
#[cfg_attr(
    not(feature = "snapshot"),
    expect(unused_variables, reason = "only a snapshot needs the window")
)]
fn watch_main_window(window: AnyWindowHandle, cx: &App) {
    #[cfg(feature = "snapshot")]
    snapshot::schedule(window, cx);
    cx.on_window_closed(|cx, _| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();
}

/// Get the options of the main window.
///
/// It opens in the center of the main display with its last size, made smaller when the display has no room for it.
fn window_options(saved: Option<WindowSettings>, cx: &App) -> WindowOptions {
    let mut window_size = saved.map_or(DEFAULT_WINDOW_SIZE, |saved| {
        size(px(saved.width), px(saved.height)).max(&MINIMUM_WINDOW_SIZE)
    });
    if let Some(display) = cx.primary_display() {
        window_size = window_size.min(&display.visible_bounds().size);
    }
    let bounds = Bounds::centered(None, window_size, cx);
    let maximized = saved.is_some_and(|saved| saved.maximized);
    WindowOptions {
        window_bounds: Some(if maximized {
            WindowBounds::Maximized(bounds)
        } else {
            WindowBounds::Windowed(bounds)
        }),
        window_min_size: Some(MINIMUM_WINDOW_SIZE),
        titlebar: Some(TitlebarOptions {
            title: Some(APP_TITLE.into()),
            ..TitlebarOptions::default()
        }),
        ..WindowOptions::default()
    }
}

#[cfg(test)]
mod test_args {
    use clap::CommandFactory;

    use super::*;

    #[test]
    fn arguments_are_valid() {
        Args::command().debug_assert();
    }
}
