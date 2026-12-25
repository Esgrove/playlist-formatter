//! Saves an image of the main window, for the README and for checking the layout without screen recording permission.
//!
//! Built only with the `snapshot` feature, which turns on the gpui test support that draws a frame into an image.
//! `PLAYFMT_SNAPSHOT=<path>` saves the window as a PNG file and quits.
//! `PLAYFMT_SNAPSHOT_ACTIONS` is a comma separated list of actions to run first,
//! such as `playlist_formatter::EditTrack`.

use std::env;
use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::{AnyWindowHandle, App};

/// Time for the window to open its playlist, and for the actions to take effect.
const SETTLE_TIME: Duration = Duration::from_millis(1500);

/// Schedule the snapshot when `PLAYFMT_SNAPSHOT` is set.
pub fn schedule(window: AnyWindowHandle, cx: &App) {
    let Some(path) = env::var_os("PLAYFMT_SNAPSHOT").map(PathBuf::from) else {
        return;
    };
    let actions = env::var("PLAYFMT_SNAPSHOT_ACTIONS").unwrap_or_default();
    cx.spawn(async move |cx| {
        cx.background_executor().timer(SETTLE_TIME).await;
        for name in actions.split(',').map(str::trim).filter(|name| !name.is_empty()) {
            let result = window.update(cx, |_, window, cx| match cx.build_action(name, None) {
                Ok(action) => window.dispatch_action(action, cx),
                Err(error) => log::error!("Unknown action {name}: {error}"),
            });
            if let Err(error) = result {
                log::error!("Failed to run {name}: {error:#}");
            }
            cx.background_executor().timer(SETTLE_TIME).await;
        }
        let result = window.update(cx, |_, window, _| window.render_to_image());
        match result.and_then(|image| image) {
            Ok(image) => match image.save(&path) {
                Ok(()) => log::info!("Saved a snapshot to {}", path.display()),
                Err(error) => log::error!("Failed to save the snapshot: {error}"),
            },
            Err(error) => log::error!("Failed to draw the snapshot: {error:#}"),
        }
        cx.update(|cx| cx.quit());
    })
    .detach();
}
