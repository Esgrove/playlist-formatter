//! The commands that work on the tracks of the open playlist.

use std::collections::BTreeSet;

use gpui_kit::{App, ClipboardItem};

use playlist_formatter::text::{format_numbered_tracks, format_simple_tracks};
use playlist_formatter::track::Track;

use super::AppView;

impl AppView {
    /// Copy the selected tracks, or every track when none is selected, as one line of text for each track.
    pub(super) fn copy_tracks(&self, numbered: bool, cx: &App) {
        let Some(playlist) = self.playlist(cx) else {
            return;
        };
        let selected = self.selected_rows(cx);
        let tracks: Vec<Track> = playlist
            .tracks
            .iter()
            .enumerate()
            .filter(|(index, _)| selected.is_empty() || selected.contains(index))
            .map(|(_, track)| track.clone())
            .collect();
        let text = if numbered {
            format_numbered_tracks(&tracks)
        } else {
            format_simple_tracks(&tracks)
        };
        cx.write_to_clipboard(ClipboardItem::new_string(text));
    }

    /// Get the indices of the selected tracks.
    fn selected_rows(&self, cx: &App) -> BTreeSet<usize> {
        self.table.read(cx).selected_rows(cx).into_iter().collect()
    }
}
