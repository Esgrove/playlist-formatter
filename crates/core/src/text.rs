//! Formatting a playlist as text, for printing it or copying it to other programs.

use std::cmp::max;

use colored::Colorize;

use super::playlist::Playlist;
use super::track::Track;
use super::utils;

impl Playlist {
    /// Format the playlist as one "artist - title" line for each track.
    #[must_use]
    pub fn format_simple_playlist(&self) -> String {
        format_simple_tracks(&self.tracks)
    }

    /// Format the playlist as one line for each track, starting with the track number.
    #[must_use]
    pub fn format_numbered_playlist(&self) -> String {
        format_numbered_tracks(&self.tracks)
    }

    /// Format the playlist as an aligned table with a header, track numbers, and play times when available.
    ///
    /// The play time column is left out when no track has a play time.
    #[must_use]
    pub fn format_pretty_playlist(&self) -> String {
        let index_width = self.tracks.len().to_string().chars().count();
        let artist_width = self.tracks.iter().map(Track::artist_length).max().unwrap_or(0);
        let title_width = self.tracks.iter().map(Track::title_length).max().unwrap_or(0);
        let play_times: Vec<String> = self
            .tracks
            .iter()
            .map(|track| track.play_time.map_or_else(String::new, utils::formatted_duration))
            .collect();
        let longest_playtime = play_times.iter().map(|text| text.chars().count()).max().unwrap_or(0);
        let has_playtime = longest_playtime > 0;
        let playtime_width = max(longest_playtime, "PLAYTIME".chars().count());

        let mut header = format!(
            "{:<index_width$}   {:<artist_width$}   {:<title_width$}",
            "#", "ARTIST", "TITLE",
        );
        if has_playtime {
            header = format!("{header}   {:>playtime_width$}", "PLAYTIME");
        }
        let divider = "-".repeat(header.chars().count());
        // Without the play time column, the padding of the last column would be left at the end of each line
        let header = header.trim_end().to_string();

        let mut lines = vec![header.bold().to_string(), divider.clone()];
        for (index, (track, playtime)) in self.tracks.iter().zip(&play_times).enumerate() {
            let mut line = format!(
                "{:>0index_width$}   {:<artist_width$}   {:<title_width$}",
                index + 1,
                track.artist,
                track.title,
            );
            if has_playtime {
                line = format!("{line}   {}", format!("{playtime:>playtime_width$}").green());
            }
            lines.push(line.trim_end().to_string());
        }
        lines.push(divider);
        lines.join("\n")
    }
}

/// Format the tracks as "artist - title" lines.
#[must_use]
pub fn format_simple_tracks(tracks: &[Track]) -> String {
    tracks.iter().map(ToString::to_string).collect::<Vec<_>>().join("\n")
}

/// Format the tracks as "artist - title" lines that start with a track number, padded to the same width.
#[must_use]
pub fn format_numbered_tracks(tracks: &[Track]) -> String {
    let index_width = tracks.len().to_string().chars().count();
    tracks
        .iter()
        .enumerate()
        .map(|(index, track)| format!("{:>0index_width$}: {track}", index + 1))
        .collect::<Vec<_>>()
        .join("\n")
}
