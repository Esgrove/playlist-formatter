//! The track model: one played track with its artist, title, and times.

use std::fmt;
use std::ops::{Add, AddAssign};

use jiff::SignedDuration;
use jiff::civil::DateTime;

/// Represents one played track.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Track {
    /// Artist name.
    pub artist: String,
    /// Track title.
    pub title: String,
    /// When the track started playing.
    pub start_time: Option<DateTime>,
    /// When the track stopped playing.
    pub end_time: Option<DateTime>,
    /// How long the track played.
    pub play_time: Option<SignedDuration>,
}

impl Track {
    /// Create a simple track with only artist name and song title.
    #[must_use]
    pub const fn new(artist: String, title: String) -> Self {
        Self {
            artist,
            title,
            start_time: None,
            end_time: None,
            play_time: None,
        }
    }

    /// Create a track with full information including start and play time.
    #[must_use]
    pub const fn new_with_time(
        artist: String,
        title: String,
        start_time: Option<DateTime>,
        end_time: Option<DateTime>,
        play_time: Option<SignedDuration>,
    ) -> Self {
        Self {
            artist,
            title,
            start_time,
            end_time,
            play_time,
        }
    }

    /// Add the play time of the same song played directly after this track, and take its end time.
    pub fn merge_next(&mut self, next: &Self) {
        *self += next.play_time;
        self.end_time = next.end_time;
    }

    /// Return true when the other track has the same artist and title, whatever their times.
    #[must_use]
    pub fn is_same_song(&self, other: &Self) -> bool {
        self.artist == other.artist && self.title == other.title
    }

    /// Get the number of characters the artist name has.
    #[must_use]
    pub fn artist_length(&self) -> usize {
        // .len() counts bytes, not chars
        self.artist.chars().count()
    }

    /// Get the number of characters the song title has.
    #[must_use]
    pub fn title_length(&self) -> usize {
        self.title.chars().count()
    }
}

impl Add<Option<SignedDuration>> for Track {
    type Output = Self;
    fn add(self, duration: Option<SignedDuration>) -> Self {
        let play_time = self.play_time.map_or(duration, |time| {
            duration.map_or(Some(time), |d| Some(time.saturating_add(d)))
        });
        Self {
            artist: self.artist,
            title: self.title,
            start_time: self.start_time,
            end_time: self.end_time,
            play_time,
        }
    }
}

impl AddAssign<SignedDuration> for Track {
    fn add_assign(&mut self, duration: SignedDuration) {
        if let Some(time) = self.play_time {
            self.play_time = Some(time.saturating_add(duration));
        } else {
            self.play_time = Some(duration);
        }
    }
}

impl AddAssign<Option<SignedDuration>> for Track {
    fn add_assign(&mut self, duration: Option<SignedDuration>) {
        if let Some(d) = duration {
            if let Some(time) = self.play_time {
                self.play_time = Some(time.saturating_add(d));
            } else {
                self.play_time = Some(d);
            }
        }
    }
}

impl Add<SignedDuration> for Track {
    type Output = Self;
    fn add(self, duration: SignedDuration) -> Self {
        Self {
            artist: self.artist,
            title: self.title,
            start_time: self.start_time,
            end_time: self.end_time,
            play_time: self
                .play_time
                .map_or(Some(duration), |time| Some(time.saturating_add(duration))),
        }
    }
}

impl fmt::Display for Track {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{} - {}", self.artist, self.title)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn new_track() {
        let track = Track::new("Artist".to_string(), "Title".to_string());
        assert_eq!(track.artist, "Artist");
        assert_eq!(track.title, "Title");
        assert!(track.start_time.is_none());
        assert!(track.end_time.is_none());
        assert!(track.play_time.is_none());
    }

    #[test]
    fn new_track_with_time() {
        let start_time = date(2023, 1, 1).at(12, 0, 0, 0);
        let end_time = date(2023, 1, 1).at(13, 0, 0, 0);
        let play_time = SignedDuration::from_hours(1);
        let track = Track::new_with_time(
            "Artist".to_string(),
            "Title".to_string(),
            Some(start_time),
            Some(end_time),
            Some(play_time),
        );
        assert_eq!(track.start_time.unwrap(), start_time);
        assert_eq!(track.end_time.unwrap(), end_time);
        assert_eq!(track.play_time.unwrap(), play_time);
    }

    #[test]
    fn same_song_with_different_times_is_not_equal() {
        let start_time = date(2023, 1, 1).at(12, 0, 0, 0);
        let end_time = date(2023, 1, 1).at(13, 0, 0, 0);
        let play_time = SignedDuration::from_mins(2);
        let track1 = Track::new_with_time(
            "Some Artist".to_string(),
            "Song Title (Remix)".to_string(),
            Some(start_time),
            Some(end_time),
            Some(play_time),
        );
        let track2 = Track::new("Some Artist".to_string(), "Song Title (Remix)".to_string());
        assert!(track1.is_same_song(&track2));
        assert_ne!(track1, track2);
        assert_eq!(track1, track1.clone());
        assert!(!track1.is_same_song(&Track::new("Some Artist".to_string(), "Other".to_string())));
    }

    #[test]
    fn merge_next_adds_the_play_time_and_takes_the_end_time() {
        let start = date(2023, 1, 1).at(12, 0, 0, 0);
        let track = |minutes: i64| {
            let play_time = SignedDuration::from_mins(5);
            let start = start + SignedDuration::from_mins(minutes);
            let names = ("Artist".to_string(), "Title".to_string());
            Track::new_with_time(names.0, names.1, Some(start), Some(start + play_time), Some(play_time))
        };
        let mut merged = track(0);
        merged.merge_next(&track(5));
        assert_eq!(merged.start_time, Some(start));
        assert_eq!(merged.end_time, Some(start + SignedDuration::from_mins(10)));
        assert_eq!(merged.play_time, Some(SignedDuration::from_mins(10)));
    }

    #[test]
    fn lengths() {
        let track = Track::new("Artist".to_string(), "Title".to_string());
        assert_eq!(track.artist_length(), 6);
        assert_eq!(track.title_length(), 5);
    }

    #[test]
    fn add_duration_to_track_without_initial_play_time() {
        let track = Track::new("Artist".to_string(), "Title".to_string());
        let duration = Some(SignedDuration::from_mins(5));
        let result = track + duration;
        assert_eq!(result.play_time.unwrap(), SignedDuration::from_mins(5));
    }

    #[test]
    fn add_duration_to_track_with_initial_play_time() {
        let start_time = date(2023, 1, 1).at(12, 0, 0, 0);
        let end_time = start_time + SignedDuration::from_mins(30);
        let track = Track::new_with_time(
            "Artist".to_string(),
            "Title".to_string(),
            Some(start_time),
            Some(end_time),
            Some(SignedDuration::from_mins(30)),
        );
        let duration = Some(SignedDuration::from_mins(15));
        let result = track + duration;
        assert_eq!(result.play_time, Some(SignedDuration::from_mins(45)));
    }

    #[test]
    fn add_none_to_track() {
        let mut track = Track::new("Artist".to_string(), "Title".to_string());
        track += None;
        assert!(track.play_time.is_none());
    }

    #[test]
    fn add_some_duration_to_track_without_initial_play_time() {
        let mut track = Track::new("Artist".to_string(), "Title".to_string());
        let duration = Some(SignedDuration::from_mins(10));
        track += duration;
        assert_eq!(track.play_time, Some(SignedDuration::from_mins(10)));
    }

    #[test]
    fn add_some_duration_to_track_with_initial_play_time() {
        let start_time = date(2023, 1, 1).at(12, 0, 0, 0);
        let end_time = start_time + SignedDuration::from_hours(1);
        let mut track = Track::new_with_time(
            "Artist".to_string(),
            "Title".to_string(),
            Some(start_time),
            Some(end_time),
            Some(SignedDuration::from_hours(1)),
        );
        let duration = Some(SignedDuration::from_mins(30));
        track += duration;
        assert_eq!(track.play_time, Some(SignedDuration::from_mins(90)));
    }
}
