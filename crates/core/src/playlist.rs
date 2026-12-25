//! The playlist model: the tracks of a playlist with its name, date, and source.
//!
//! `read.rs` creates a playlist from a file, `write.rs` saves one, and `text.rs` formats one as text.

use std::path::PathBuf;

use jiff::SignedDuration;
use jiff::civil::DateTime;

use super::track::{self, Track};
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
    /// Get the time when the first track started, or `None` when no track has a start time.
    #[must_use]
    pub fn start_time(&self) -> Option<DateTime> {
        self.tracks.iter().filter_map(|track| track.start_time).min()
    }

    /// Get the time when the last track stopped playing, or `None` when no track has the times for it.
    ///
    /// This is an estimate when the end time of the last track is not known.
    #[must_use]
    pub fn end_time(&self) -> Option<DateTime> {
        self.tracks.iter().filter_map(Track::estimated_end_time).max()
    }

    /// Return true when there was a break in the set before the track with the given index.
    ///
    /// Compares the start time to the closest track before it that has one.
    #[must_use]
    pub fn has_break_before(&self, index: usize) -> bool {
        let Some(start) = self.tracks.get(index).and_then(|track| track.start_time) else {
            return false;
        };
        let mut previous_starts = self
            .tracks
            .iter()
            .take(index)
            .rev()
            .filter_map(|track| track.start_time);
        previous_starts
            .next()
            .is_some_and(|previous| track::is_break(previous, start))
    }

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
