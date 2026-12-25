//! The playlist model: the tracks of a playlist with its name, date, and source.
//!
//! `read.rs` creates a playlist from a file, `write.rs` saves one, and `text.rs` formats one as text.

use std::error::Error;
use std::fmt;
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

/// The play times cannot be scaled to a total. The playlist stays as it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaleError {
    /// No track has a play time, or their sum is too large to represent.
    NoPlayTimes,
    /// The total is less than one second for each track.
    TotalTooShort,
}

impl Playlist {
    /// Scale the play times so that they add up to the given total, for a set whose exact length is known.
    ///
    /// The play times stay in proportion to each other, in whole seconds and at least one second each.
    /// Tracks without a play time stay without one, and the start and end times stay as they were recorded.
    ///
    /// # Errors
    /// Returns an error if there are no play times to scale, or the total is too short for the number of tracks.
    pub fn scale_play_times(&mut self, total: SignedDuration) -> Result<(), ScaleError> {
        let current = i128::from(self.total_duration().ok_or(ScaleError::NoPlayTimes)?.as_secs());
        let total = i128::from(total.as_secs());
        let play_times: Vec<&mut SignedDuration> = self
            .tracks
            .iter_mut()
            .filter_map(|track| track.play_time.as_mut())
            .filter(|play_time| play_time.as_secs() > 0)
            .collect();
        if play_times.is_empty() || current <= 0 {
            return Err(ScaleError::NoPlayTimes);
        }
        let mut remaining_tracks = play_times.len() as i128;
        if total < remaining_tracks {
            return Err(ScaleError::TotalTooShort);
        }
        // Scaling the running total instead of each play time keeps the rounding from adding up
        let mut elapsed = 0_i128;
        let mut scaled_elapsed = 0_i128;
        for play_time in play_times {
            remaining_tracks -= 1;
            elapsed += i128::from(play_time.as_secs());
            let scaled = (elapsed.saturating_mul(total).saturating_add(current / 2)) / current;
            let scaled = scaled.min(total - remaining_tracks).max(scaled_elapsed + 1);
            *play_time = SignedDuration::from_secs(i64::try_from(scaled - scaled_elapsed).unwrap_or(i64::MAX));
            scaled_elapsed = scaled;
        }
        Ok(())
    }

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

impl Error for ScaleError {}

impl fmt::Display for ScaleError {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str(match self {
            Self::NoPlayTimes => "The tracks have no play times to scale to the total time",
            Self::TotalTooShort => "The total time is too short for the number of tracks",
        })
    }
}
