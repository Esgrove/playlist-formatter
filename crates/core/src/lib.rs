//! Formatting DJ playlists exported from Serato DJ Pro and Rekordbox.
//!
//! `playlist::Playlist` reads Serato CSV and TXT exports, Rekordbox TXT exports,
//! and CSV files already formatted by this program,
//! formats them as text, and saves them as TXT, CSV, or XLSX.

pub mod config;
pub mod document;
pub mod formatted;
pub mod playlist;
mod read;
pub mod rekordbox;
pub mod serato;
pub mod text;
pub mod track;
pub mod types;
pub mod utils;
pub mod write;
