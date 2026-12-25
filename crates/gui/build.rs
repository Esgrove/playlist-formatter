//! Build script of the desktop app.
//!
//! It records the version, build time, and git commit that `--version` and the About dialog show,
//! see the `build-info` crate.
//!
//! On Windows it also embeds the app icon as icon resource 1, which GPUI loads for the window and the taskbar,
//! and the version information that Explorer shows.
//! On macOS the icon is in the app bundle that `bundle.sh` creates.

/// The Windows icon, relative to the crate directory.
#[cfg(windows)]
const ICON: &str = "../../assets/icon.ico";

/// Emit the build metadata, and embed the Windows resources.
#[cfg(windows)]
fn main() -> std::io::Result<()> {
    build_info::emit();
    println!("cargo::rerun-if-changed={ICON}");
    winresource::WindowsResource::new()
        .set_icon(ICON)
        .set("FileDescription", "Playlist Formatter")
        .set("ProductName", "Playlist Formatter")
        .compile()
}

/// Emit the build metadata.
#[cfg(not(windows))]
fn main() {
    build_info::emit();
}
