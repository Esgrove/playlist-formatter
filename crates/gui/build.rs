//! Build script of the desktop app.
//!
//! It records the version, build time, and git commit that `--version` and the About dialog show,
//! see the `build-info` crate.

/// Emit the build metadata environment variables for the app.
fn main() {
    build_info::emit();
}
