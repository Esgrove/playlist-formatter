//! Fuzz the CSV playlist parser with arbitrary file content.
//!
//! Parsing must return a playlist or an error, never panic.

#![no_main]

use std::path::Path;

use libfuzzer_sys::fuzz_target;
use playlist_formatter::playlist::Playlist;

fuzz_target!(|data: &[u8]| {
    if let Ok(playlist) = Playlist::from_csv_reader(data, Path::new("fuzz 8.3.2024.csv")) {
        let _ = playlist.format_pretty_playlist();
    }
});
