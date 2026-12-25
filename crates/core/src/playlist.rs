//! The playlist model: the tracks of a playlist with its name, date, and source.
//!
//! `read.rs` creates a playlist from a file, `write.rs` saves one, and `text.rs` formats one as text.

use std::path::PathBuf;

use jiff::SignedDuration;
use jiff::civil::DateTime;

use super::track::Track;
use super::types::{FileFormat, PlaylistType};

/// Holds imported playlist data
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Playlist {
    /// Date and start time of the playlist, from the playlist data or a date in its name.
    pub date: Option<DateTime>,
    /// File format the playlist was read from.
    pub file_format: FileFormat,
    /// Path of the playlist file.
    pub file: PathBuf,
    /// Playlist name, from the playlist data or the file name.
    pub name: String,
    /// DJ software the playlist comes from.
    pub playlist_type: PlaylistType,
    /// Played tracks in order, with consecutive duplicates merged.
    pub tracks: Vec<Track>,
}

impl Playlist {
    /// Get the sum of the track play times,
    /// or `None` when no track has one or the sum is too large to represent.
    #[must_use]
    pub fn total_duration(&self) -> Option<SignedDuration> {
        self.tracks
            .iter()
            .filter_map(|track| track.play_time)
            .try_fold(SignedDuration::ZERO, SignedDuration::checked_add)
            .filter(|total| !total.is_zero())
    }

    /// Get the average play time of a track, or `None` when no track has a play time.
    #[must_use]
    pub fn average_duration(&self) -> Option<SignedDuration> {
        let track_count = i64::try_from(self.tracks.len()).ok().filter(|count| *count > 0)?;
        let total = self.total_duration()?;
        Some(SignedDuration::from_secs(total.as_secs() / track_count))
    }
}
