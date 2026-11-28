//! Fuzz the TXT playlist parser with arbitrary file content.
//!
//! The input is decoded the same way as a TXT playlist file,
//! which detects UTF-16 from a byte order mark like the Rekordbox exports have.
//! Parsing must return a playlist or an error, never panic.

#![no_main]

use std::io::Read;
use std::path::Path;

use encoding_rs_io::DecodeReaderBytes;
use libfuzzer_sys::fuzz_target;
use playlist_formatter::playlist::Playlist;

fuzz_target!(|data: &[u8]| {
    let mut text = String::new();
    if DecodeReaderBytes::new(data).read_to_string(&mut text).is_err() {
        return;
    }
    if let Ok(playlist) = Playlist::from_txt_str(&text, Path::new("fuzz 8.3.2024.txt")) {
        let _ = playlist.format_pretty_playlist();
    }
});
