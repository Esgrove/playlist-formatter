//! Formatting DJ playlists exported from Serato DJ Pro and Rekordbox.
//!
//! `playlist::Playlist` reads Serato CSV and TXT exports, Rekordbox TXT exports,
//! and CSV files already formatted by this program,
//! and prints or saves them as TXT, CSV, or XLSX.

pub mod completion;
pub mod config;
pub mod formatted;
pub mod playlist;
pub mod rekordbox;
pub mod serato;
pub mod track;
pub mod types;
pub mod utils;
