//! Build script of the `playfmt` CLI.
//!
//! It records the version, build time, and git commit that the `--version` flag prints, see the `build-info` crate.

/// Emit the build metadata environment variables for the binary.
fn main() {
    build_info::emit();
}
