//! Copying the tracks of the open playlist as text.

use gpui_kit::{App, ClipboardItem};

use playlist_formatter::text::{format_numbered_tracks, format_simple_tracks};
use playlist_formatter::track::Track;

use super::AppView;
use crate::track_table::TrackTable;

impl AppView {
    /// Copy the selected tracks, or every track when none is selected, as one line of text for each track.
    pub(super) fn copy_tracks(&self, numbered: bool, cx: &App) {
        let Some(playlist) = self.playlist(cx) else {
            return;
        };
        let selected = TrackTable::selection(self.table.read(cx), cx);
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
}
