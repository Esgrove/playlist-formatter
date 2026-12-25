//! The commands that work on the tracks of the open playlist.

use std::collections::BTreeSet;

use gpui_kit::{App, ClipboardItem, Context, Window};

use playlist_formatter::document::PlaylistDocument;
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

    /// Edit the selected track in the table.
    pub(super) fn edit_track(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.table
            .update(cx, |table, cx| TrackTable::edit_selected(table, window, cx));
    }

    /// Undo the latest edit.
    pub(super) fn undo(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.edit_document(window, cx, PlaylistDocument::undo);
    }

    /// Apply the latest undone edit again.
    pub(super) fn redo(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.edit_document(window, cx, PlaylistDocument::redo);
    }

    /// Save the text of the edited cell. Returns false when it is not valid, and the cell stays open.
    fn finish_editing(&self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.table
            .update(cx, |table, cx| TrackTable::finish_editing(table, window, cx))
    }

    /// Run an edit on the document after saving the text of the edited cell.
    ///
    /// Returns the result of the edit, or `None` when no playlist is open or the text of the cell is not valid.
    fn edit_document<R>(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
        edit: impl FnOnce(&mut PlaylistDocument) -> R,
    ) -> Option<R> {
        let document = self.document.as_ref()?;
        if !self.finish_editing(window, cx) {
            return None;
        }
        Some(document.update(cx, |document, cx| {
            cx.notify();
            edit(document)
        }))
    }

    /// Get the indices of the selected tracks.
    fn selected_rows(&self, cx: &App) -> BTreeSet<usize> {
        self.table.read(cx).selected_rows(cx).into_iter().collect()
    }
}
