//! An open playlist that can be edited: track and playlist edits, undo and redo, and the modified state.
//!
//! The document keeps a copy of the edited content for each undo step.
//! A playlist has at most some hundreds of short tracks, so the copies stay small and cannot drift from the playlist.

use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;
use std::mem;
use std::path::{Path, PathBuf};

use jiff::civil::{Date, DateTime, Time};
use jiff::{SignedDuration, ToSpan};

use super::formatted::{DATETIME_FORMAT, TIME_FORMAT};
use super::playlist::{Playlist, ScaleError};
use super::track::Track;
use super::types::{FileFormat, PlaylistType};
use super::utils;

/// Most undo steps to keep. The oldest step is dropped first.
const MAX_UNDO_STEPS: usize = 1000;

/// Time of day without seconds, accepted when editing a start or end time.
const SHORT_TIME_FORMAT: &str = "%H:%M";

/// Date formats accepted when editing the playlist date. The first one is used for showing it.
const DATE_FORMATS: [&str; 3] = ["%d.%m.%Y", "%Y.%m.%d", "%Y-%m-%d"];

/// Earliest year accepted when editing the playlist date, so a year with two digits is not taken as an ancient one.
const FIRST_YEAR: i16 = 1900;

/// Date format in the names of playlist files.
const NAME_DATE_FORMAT: &str = "%-d.%-m.%Y";

/// A playlist with its undo history and the version that was last read or saved.
#[derive(Debug, Clone)]
pub struct PlaylistDocument {
    /// The playlist with every edit applied.
    playlist: Playlist,
    /// Content as it was last read from a file or saved to one.
    saved: Content,
    /// Content before each edit, the latest last.
    undo_steps: Vec<Content>,
    /// Content after each undone edit, the next one to redo last.
    redo_steps: Vec<Content>,
}

/// The parts of a playlist that can be edited.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Content {
    /// Playlist name.
    name: String,
    /// Playlist date and start time.
    date: Option<DateTime>,
    /// Tracks in order.
    tracks: Vec<Track>,
}

/// An edit that cannot be applied. The document stays as it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditError {
    /// The text is not a time of day or a date and time.
    InvalidTime,
    /// The text is not a duration.
    InvalidDuration,
    /// The text is not a date.
    InvalidDate,
    /// The text is not a total time.
    InvalidTotal,
    /// The play times cannot be scaled to the total time.
    Scale(ScaleError),
    /// The playlist name is empty.
    EmptyName,
    /// The change would move a time outside the supported years.
    DateOutOfRange,
    /// The document has no track with the given index.
    TrackNotFound,
}

/// A field of a track that is edited as text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrackField {
    /// Artist name.
    Artist,
    /// Track title.
    Title,
    /// Play time as H:MM:SS or M:SS.
    PlayTime,
    /// Start time.
    StartTime,
    /// End time.
    EndTime,
}

impl PlaylistDocument {
    /// Create an unmodified document from a playlist that was read from a file.
    #[must_use]
    pub fn new(playlist: Playlist) -> Self {
        let saved = Content::of(&playlist);
        Self {
            playlist,
            saved,
            undo_steps: Vec::new(),
            redo_steps: Vec::new(),
        }
    }

    /// Get the playlist with every edit applied.
    #[must_use]
    pub const fn playlist(&self) -> &Playlist {
        &self.playlist
    }

    /// Return true when the content differs from what was last read or saved.
    ///
    /// Undoing or typing back every change makes the document unmodified again.
    #[must_use]
    pub fn is_modified(&self) -> bool {
        !self.saved.matches(&self.playlist)
    }

    /// Return true when there is an edit to undo.
    #[must_use]
    pub const fn can_undo(&self) -> bool {
        !self.undo_steps.is_empty()
    }

    /// Return true when there is an undone edit to apply again.
    #[must_use]
    pub const fn can_redo(&self) -> bool {
        !self.redo_steps.is_empty()
    }

    /// Get the text to show when a field of a track is edited, or `None` when there is no such track.
    ///
    /// Times have only the time of day, and a missing value is an empty text.
    #[must_use]
    pub fn field_text(&self, index: usize, field: TrackField) -> Option<String> {
        self.playlist
            .tracks
            .get(index)
            .map(|track| track_field_text(track, field))
    }

    /// Get the playlist date as text to show when it is edited. A missing date is an empty text.
    #[must_use]
    pub fn date_text(&self) -> String {
        date_of(self.playlist.date).map_or_else(String::new, |date| date.strftime(DATE_FORMATS[0]).to_string())
    }

    /// Get the sum of the play times as H:MM:SS to show when it is edited. An empty text means there are no play times.
    #[must_use]
    pub fn total_text(&self) -> String {
        self.playlist.total_duration().map_or_else(String::new, |total| {
            let seconds = total.as_secs();
            format!("{}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60)
        })
    }

    /// Get the path that saving can write to without asking for one.
    ///
    /// Returns `None` for an imported playlist, since a formatted CSV does not hold every column of the original file.
    /// Also returns `None` when the name or date was edited to something the current file name does not give,
    /// since a formatted CSV gets its name, and possibly its date, from the file name.
    #[must_use]
    pub fn save_path(&self) -> Option<&Path> {
        if self.playlist.playlist_type != PlaylistType::Formatted || self.playlist.file_format != FileFormat::Csv {
            return None;
        }
        let path = self.playlist.file.as_path();
        let name = file_stem(path);
        let is_name_kept = self.playlist.name == self.saved.name || self.playlist.name == name;
        let is_date_kept = date_of(self.playlist.date) == date_of(self.saved.date)
            || self.date_when_read_as(&name) == date_of(self.playlist.date);
        (is_name_kept && is_date_kept).then_some(path)
    }

    /// Get a file name without an extension that keeps the playlist name and date when the file is read again.
    ///
    /// The date is changed in the name or added to it only when the file would otherwise be read with another date.
    #[must_use]
    pub fn suggested_file_name(&self) -> String {
        let name = &self.playlist.name;
        let date = date_of(self.playlist.date);
        if let Some(date) = date
            && self.date_when_read_as(name) != Some(date)
        {
            let date = date.strftime(NAME_DATE_FORMAT).to_string();
            let name = utils::replace_date_in_name(name, &date).unwrap_or_else(|| format!("{name} {date}"));
            return utils::sanitize_file_name(name.trim());
        }
        utils::sanitize_file_name(name)
    }

    /// Record that the playlist was saved to the given formatted CSV file.
    ///
    /// The playlist takes its name from the file name, which is what reading the file gives.
    pub fn mark_saved(&mut self, path: PathBuf) {
        self.playlist.name = file_stem(&path);
        self.playlist.file = path;
        self.playlist.file_format = FileFormat::Csv;
        self.playlist.playlist_type = PlaylistType::Formatted;
        self.saved = Content::of(&self.playlist);
    }

    /// Undo the latest edit. Returns false when there is nothing to undo.
    pub fn undo(&mut self) -> bool {
        let Some(content) = self.undo_steps.pop() else {
            return false;
        };
        self.redo_steps.push(content.swap_into(&mut self.playlist));
        true
    }

    /// Apply the latest undone edit again. Returns false when there is nothing to redo.
    pub fn redo(&mut self) -> bool {
        let Some(content) = self.redo_steps.pop() else {
            return false;
        };
        self.undo_steps.push(content.swap_into(&mut self.playlist));
        true
    }

    /// Set a field of a track from text. Returns true when the value changed.
    ///
    /// An empty text removes a time or duration.
    /// A time of day gets the date that puts it closest to the current value,
    /// or else to the times of the nearest track,
    /// so times past midnight end up on the right day.
    ///
    /// # Errors
    /// Returns an error if there is no such track, or the text is not a valid value for the field.
    pub fn set_field(&mut self, index: usize, field: TrackField, text: &str) -> Result<bool, EditError> {
        let track = self.playlist.tracks.get(index).ok_or(EditError::TrackNotFound)?;
        // An unchanged text keeps the exact value, which can have more detail than the text
        if text == track_field_text(track, field) {
            return Ok(false);
        }
        let mut edited = track.clone();
        match field {
            TrackField::Artist => edited.artist = single_line(text),
            TrackField::Title => edited.title = single_line(text),
            TrackField::PlayTime => edited.play_time = parse_play_time(text)?,
            TrackField::StartTime => {
                edited.start_time = self.parse_time(text, track.start_time.or(track.end_time), index)?;
            }
            TrackField::EndTime => {
                edited.end_time = self.parse_time(text, track.end_time.or(track.start_time), index)?;
            }
        }
        Ok(self.edit(|playlist| {
            if let Some(track) = playlist.tracks.get_mut(index) {
                *track = edited;
            }
        }))
    }

    /// Set the playlist name. Returns true when it changed.
    pub fn set_name(&mut self, name: &str) -> bool {
        self.edit(|playlist| playlist.name = single_line(name))
    }

    /// Set or remove the playlist date. Returns true when it changed.
    ///
    /// The track times move by the same number of whole days as the date,
    /// so the tracks of a set that continues past midnight stay in order.
    ///
    /// # Errors
    /// Returns an error if a track time would move outside the supported years.
    pub fn set_date(&mut self, date: Option<Date>) -> Result<bool, EditError> {
        let tracks = self.tracks_on_date(date)?;
        Ok(self.edit(|playlist| change_date(playlist, date, tracks)))
    }

    /// Set the playlist name, date, and total time from text as one edit. Returns true when any of them changed.
    ///
    /// An empty date text removes the date. The track times move with the date as in [`Self::set_date`].
    /// The play times are scaled to a changed total time as in [`Playlist::scale_play_times`].
    /// An empty total text keeps them as they are.
    ///
    /// # Errors
    /// Returns an error if the name is empty, the date text is not a date,
    /// a track time would move outside the supported years,
    /// or the total text is not a total time that the play times can be scaled to.
    pub fn set_details(&mut self, name: &str, date: &str, total: &str) -> Result<bool, EditError> {
        let name = single_line(name);
        if name.is_empty() {
            return Err(EditError::EmptyName);
        }
        let date = parse_date(date)?;
        let mut edited = self.playlist.clone();
        edited.name = name;
        change_date(&mut edited, date, self.tracks_on_date(date)?);
        let total = total.trim();
        if !total.is_empty() && total != self.total_text() {
            let total = utils::parse_total_duration(total).ok_or(EditError::InvalidTotal)?;
            edited.scale_play_times(total).map_err(EditError::Scale)?;
        }
        Ok(self.edit(|playlist| *playlist = edited))
    }

    /// Insert a track before the given index, or at the end when the index is past the last track.
    ///
    /// Returns the index of the new track.
    pub fn insert_track(&mut self, index: usize, track: Track) -> usize {
        let index = index.min(self.playlist.tracks.len());
        self.edit(|playlist| playlist.tracks.insert(index, track));
        index
    }

    /// Remove the tracks with the given indices. Returns true when any track was removed.
    pub fn remove_tracks(&mut self, indices: &BTreeSet<usize>) -> bool {
        self.edit(|playlist| {
            take_tracks(&mut playlist.tracks, indices);
        })
    }

    /// Move the tracks with the given indices, in their current order, before the track that has the target index now.
    ///
    /// A target past the last track moves them to the end.
    /// Returns the index of the first moved track, or `None` when there are no tracks to move.
    pub fn move_tracks(&mut self, indices: &BTreeSet<usize>, target: usize) -> Option<usize> {
        let track_count = self.playlist.tracks.len();
        indices.first().filter(|index| **index < track_count)?;
        let target = target.min(track_count);
        let position = target - indices.range(..target).count();
        self.edit(|playlist| {
            let moved = take_tracks(&mut playlist.tracks, indices);
            playlist.tracks.splice(position..position, moved);
        });
        Some(position)
    }

    /// Insert copies of the tracks with the given indices after the last one of them.
    ///
    /// Returns the index of the first copy, or `None` when there are no tracks to copy.
    pub fn duplicate_tracks(&mut self, indices: &BTreeSet<usize>) -> Option<usize> {
        let copies: Vec<Track> = indices
            .iter()
            .filter_map(|index| self.playlist.tracks.get(*index).cloned())
            .collect();
        let last = indices.range(..self.playlist.tracks.len()).next_back()?;
        let position = last + 1;
        self.edit(|playlist| {
            playlist.tracks.splice(position..position, copies);
        });
        Some(position)
    }

    /// Swap the artist and title of the tracks with the given indices. Returns true when any track changed.
    pub fn swap_artist_and_title(&mut self, indices: &BTreeSet<usize>) -> bool {
        self.edit(|playlist| {
            for index in indices {
                if let Some(track) = playlist.tracks.get_mut(*index) {
                    mem::swap(&mut track.artist, &mut track.title);
                }
            }
        })
    }

    /// Merge a track into the one before it, which keeps its names and gets the play time and end time of both.
    ///
    /// Returns false when there is no track before it.
    pub fn merge_with_previous(&mut self, index: usize) -> bool {
        let Some(previous) = index.checked_sub(1) else {
            return false;
        };
        self.edit(|playlist| {
            if index < playlist.tracks.len() {
                let track = playlist.tracks.remove(index);
                if let Some(previous) = playlist.tracks.get_mut(previous) {
                    let end_time = track.end_time.or(previous.end_time);
                    previous.merge_next(&track);
                    previous.end_time = end_time;
                }
            }
        })
    }

    /// Calculate the play time of each track from its start time to the start of the next track.
    ///
    /// The last track and a track before a break use their end time, or a default play time when it is not known.
    /// A track without a start time keeps its play time.
    /// See [`Track::estimate_play_time`] for the details.
    /// Returns true when any play time changed.
    pub fn recalculate_play_times(&mut self) -> bool {
        self.edit(|playlist| {
            let starts: Vec<Option<DateTime>> = playlist.tracks.iter().skip(1).map(|track| track.start_time).collect();
            for (index, track) in playlist.tracks.iter_mut().enumerate() {
                let next_start = starts.get(index).copied().flatten();
                track.play_time = track.estimate_play_time(next_start).or(track.play_time);
            }
        })
    }

    /// Apply an edit and add an undo step for it. Returns false, without a new step, when nothing changed.
    fn edit(&mut self, edit: impl FnOnce(&mut Playlist)) -> bool {
        let before = Content::of(&self.playlist);
        edit(&mut self.playlist);
        if before.matches(&self.playlist) {
            return false;
        }
        if self.undo_steps.len() >= MAX_UNDO_STEPS {
            self.undo_steps.remove(0);
        }
        self.undo_steps.push(before);
        self.redo_steps.clear();
        true
    }

    /// Get the playlist date that reading the tracks from a formatted CSV with the given name gives.
    fn date_when_read_as(&self, name: &str) -> Option<Date> {
        date_of(utils::extract_datetime_from_name(name)).or_else(|| {
            // The times are saved without a date when the playlist has none
            self.playlist.date?;
            let mut times = self.playlist.tracks.iter().filter_map(|track| track.start_time);
            date_of(times.next())
        })
    }

    /// Get the tracks with their times moved to another playlist date.
    fn tracks_on_date(&self, date: Option<Date>) -> Result<Vec<Track>, EditError> {
        let mut tracks = self.playlist.tracks.clone();
        let current = date_of(self.playlist.date);
        if date == current {
            return Ok(tracks);
        }
        let first_track_date = || {
            let mut times = self.playlist.tracks.iter().filter_map(|track| track.start_time);
            times.next().map(DateTime::date)
        };
        let from = current.or_else(first_track_date).unwrap_or(utils::PLACEHOLDER_DATE);
        let to = date.unwrap_or(utils::PLACEHOLDER_DATE);
        let days = from.until(to).map_err(|_| EditError::DateOutOfRange)?;
        let shift = |time: Option<DateTime>| {
            time.map(|time| time.checked_add(days))
                .transpose()
                .map_err(|_| EditError::DateOutOfRange)
        };
        for track in &mut tracks {
            track.start_time = shift(track.start_time)?;
            track.end_time = shift(track.end_time)?;
        }
        Ok(tracks)
    }

    /// Parse an edited time of a track. A time of day gets the date that puts it closest to the reference time.
    fn parse_time(&self, text: &str, reference: Option<DateTime>, index: usize) -> Result<Option<DateTime>, EditError> {
        let text = text.trim();
        if text.is_empty() {
            return Ok(None);
        }
        if let Ok(time) = DateTime::strptime(DATETIME_FORMAT, text) {
            return Ok(Some(time));
        }
        let time = Time::strptime(TIME_FORMAT, text)
            .or_else(|_| Time::strptime(SHORT_TIME_FORMAT, text))
            .map_err(|_| EditError::InvalidTime)?;
        let Some(reference) = reference.or_else(|| self.nearest_time(index)) else {
            let date = date_of(self.playlist.date).unwrap_or(utils::PLACEHOLDER_DATE);
            return Ok(Some(date.to_datetime(time)));
        };
        let same_day = reference.date().to_datetime(time);
        [
            Some(same_day),
            same_day.checked_sub(1.day()).ok(),
            same_day.checked_add(1.day()).ok(),
        ]
        .into_iter()
        .flatten()
        .min_by_key(|candidate| candidate.duration_since(reference).abs())
        .map(Some)
        .ok_or(EditError::DateOutOfRange)
    }

    /// Get the end or start time of the closest track that has one, preferring the tracks before the given index.
    fn nearest_time(&self, index: usize) -> Option<DateTime> {
        let tracks = &self.playlist.tracks;
        let before = tracks.iter().take(index).rev();
        let after = tracks.iter().skip(index + 1);
        before
            .filter_map(|track| track.end_time.or(track.start_time))
            .chain(after.filter_map(|track| track.start_time.or(track.end_time)))
            .next()
    }
}

impl Content {
    /// Copy the content of a playlist.
    fn of(playlist: &Playlist) -> Self {
        Self {
            name: playlist.name.clone(),
            date: playlist.date,
            tracks: playlist.tracks.clone(),
        }
    }

    /// Return true when the playlist has this content.
    fn matches(&self, playlist: &Playlist) -> bool {
        self.name == playlist.name && self.date == playlist.date && self.tracks == playlist.tracks
    }

    /// Put this content into the playlist, and return the content it had.
    const fn swap_into(mut self, playlist: &mut Playlist) -> Self {
        mem::swap(&mut self.name, &mut playlist.name);
        mem::swap(&mut self.date, &mut playlist.date);
        mem::swap(&mut self.tracks, &mut playlist.tracks);
        self
    }
}

impl Error for EditError {}

impl fmt::Display for EditError {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidTime => "Enter a time such as 21:30:00, or a date and time such as 2024.03.08 21:30:00",
            Self::InvalidDuration => "Enter a duration such as 3:45 or 1:02:30",
            Self::InvalidDate => "Enter a date such as 24.12.2024, or leave it empty",
            Self::InvalidTotal => "Enter a total time such as 2:00:00 or 1h 30min",
            Self::Scale(error) => return error.fmt(formatter),
            Self::EmptyName => "Enter a name for the playlist",
            Self::DateOutOfRange => "The date is outside the supported years",
            Self::TrackNotFound => "The track does not exist",
        })
    }
}

/// Remove the tracks with the given indices from the list, and return them in order.
fn take_tracks(tracks: &mut Vec<Track>, indices: &BTreeSet<usize>) -> Vec<Track> {
    let mut taken = Vec::with_capacity(indices.len());
    let mut kept = Vec::with_capacity(tracks.len());
    for (index, track) in mem::take(tracks).into_iter().enumerate() {
        if indices.contains(&index) {
            taken.push(track);
        } else {
            kept.push(track);
        }
    }
    *tracks = kept;
    taken
}

/// Set the date of a playlist, with the tracks whose times are on that date. The start time of the playlist stays.
fn change_date(playlist: &mut Playlist, date: Option<Date>, tracks: Vec<Track>) {
    if date != date_of(playlist.date) {
        let time = playlist.date.map_or_else(Time::midnight, DateTime::time);
        playlist.date = date.map(|date| date.to_datetime(time));
        playlist.tracks = tracks;
    }
}

/// Get the text of a track field for editing. A missing value is an empty text.
fn track_field_text(track: &Track, field: TrackField) -> String {
    let time_text =
        |time: Option<DateTime>| time.map_or_else(String::new, |time| time.strftime(TIME_FORMAT).to_string());
    match field {
        TrackField::Artist => track.artist.clone(),
        TrackField::Title => track.title.clone(),
        TrackField::PlayTime => track.play_time.map_or_else(String::new, utils::formatted_duration),
        TrackField::StartTime => time_text(track.start_time),
        TrackField::EndTime => time_text(track.end_time),
    }
}

/// Parse an edited play time. An empty text and a zero duration both mean that there is no play time.
fn parse_play_time(text: &str) -> Result<Option<SignedDuration>, EditError> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    utils::parse_duration(text)
        .map(|duration| Some(duration).filter(|duration| !duration.is_zero()))
        .ok_or(EditError::InvalidDuration)
}

/// Parse an edited playlist date. An empty text means that there is no date.
fn parse_date(text: &str) -> Result<Option<Date>, EditError> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    DATE_FORMATS
        .iter()
        .filter_map(|format| Date::strptime(format, text).ok())
        .find(|date| date.year() >= FIRST_YEAR)
        .map(Some)
        .ok_or(EditError::InvalidDate)
}

/// Trim an edited name and replace line breaks and other control characters with spaces,
/// since every track is one line in the text output.
fn single_line(text: &str) -> String {
    text.trim().replace(char::is_control, " ")
}

/// Get the file name without its extension, which is the name of a formatted CSV playlist.
fn file_stem(path: &Path) -> String {
    path.file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().to_string())
}

/// Get the date of an optional date and time.
fn date_of(datetime: Option<DateTime>) -> Option<Date> {
    datetime.map(DateTime::date)
}
