//! The commands that change the tracks of the playlist, and dragging tracks to another place.
//!
//! Each command first saves the text of the edited cell, and does nothing when that text is not valid.
//! Afterwards the tracks that it worked on are selected, so the next command continues with them.

use std::collections::BTreeSet;
use std::ops::Range;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::table::TableState;
use gpui_kit::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled as _, Window,
    div,
};

use playlist_formatter::document::{PlaylistDocument, TrackField};
use playlist_formatter::track::Track;

use super::TrackTable;

/// A track that is being dragged by its number. The other selected tracks move with it.
pub struct DraggedTrack {
    /// Index of the track.
    pub row: usize,
}

/// The label beside the pointer while tracks are dragged.
pub struct DragLabel {
    /// Which tracks are dragged.
    text: SharedString,
}

impl DraggedTrack {
    /// Create the label to show beside the pointer.
    pub fn label(&self, table: &Entity<TableState<TrackTable>>, cx: &mut App) -> Entity<DragLabel> {
        let table = table.read(cx);
        let rows = self.rows(table, cx);
        let text = if rows.len() > 1 {
            format!("{} tracks", rows.len()).into()
        } else {
            let delegate = table.delegate();
            delegate.track_label(self.row, cx).unwrap_or_default()
        };
        cx.new(|_| DragLabel { text })
    }

    /// Get the tracks to move: the whole selection when the dragged track is part of it, or else only that track.
    fn rows(&self, table: &TableState<TrackTable>, cx: &App) -> BTreeSet<usize> {
        let selected = TrackTable::selection(table, cx);
        if selected.contains(&self.row) {
            selected
        } else {
            BTreeSet::from([self.row])
        }
    }
}

impl Render for DragLabel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .px_2()
            .py_1()
            .bg(theme.popover)
            .text_color(theme.popover_foreground)
            .text_sm()
            .border_1()
            .border_color(theme.ring)
            .rounded(theme.radius)
            .child(self.text.clone())
    }
}

impl TrackTable {
    /// Undo the latest edit.
    pub fn undo(table: &mut TableState<Self>, window: &mut Window, cx: &mut Context<TableState<Self>>) {
        Self::edit_document(table, window, cx, PlaylistDocument::undo);
    }

    /// Apply the latest undone edit again.
    pub fn redo(table: &mut TableState<Self>, window: &mut Window, cx: &mut Context<TableState<Self>>) {
        Self::edit_document(table, window, cx, PlaylistDocument::redo);
    }

    /// Add an empty track after the selected ones, or at the end, and edit its artist.
    pub fn add_track(table: &mut TableState<Self>, window: &mut Window, cx: &mut Context<TableState<Self>>) {
        let selected = Self::selection(table, cx);
        let position = selected.last().map_or(usize::MAX, |last| last + 1);
        let added = Self::edit_document(table, window, cx, |document| {
            document.insert_track(position, Track::default())
        });
        if let Some(row) = added {
            Self::start_editing(table, row, TrackField::Artist, window, cx);
        }
    }

    /// Remove the selected tracks, and select the one that takes their place.
    pub fn remove_selected(table: &mut TableState<Self>, window: &mut Window, cx: &mut Context<TableState<Self>>) {
        let selected = Self::selection(table, cx);
        let Some(&first) = selected.first() else {
            return;
        };
        let remaining = Self::edit_document(table, window, cx, |document| {
            document.remove_tracks(&selected);
            document.playlist().tracks.len()
        });
        if let Some(remaining) = remaining {
            let row = first.min(remaining.saturating_sub(1));
            Self::select(table, row..row + 1, cx);
        }
    }

    /// Copy the selected tracks after the last one of them, and select the copies.
    pub fn duplicate_selected(table: &mut TableState<Self>, window: &mut Window, cx: &mut Context<TableState<Self>>) {
        let selected = Self::selection(table, cx);
        let copies = Self::edit_document(table, window, cx, |document| document.duplicate_tracks(&selected));
        if let Some(first) = copies.flatten() {
            Self::select(table, first..first + selected.len(), cx);
        }
    }

    /// Move the selected tracks one place towards the start.
    pub fn move_selected_up(table: &mut TableState<Self>, window: &mut Window, cx: &mut Context<TableState<Self>>) {
        let selected = Self::selection(table, cx);
        if let Some(target) = selected.first().and_then(|first| first.checked_sub(1)) {
            Self::move_tracks(table, &selected, target, window, cx);
        }
    }

    /// Move the selected tracks one place towards the end.
    pub fn move_selected_down(table: &mut TableState<Self>, window: &mut Window, cx: &mut Context<TableState<Self>>) {
        let selected = Self::selection(table, cx);
        if let Some(last) = selected.last() {
            Self::move_tracks(table, &selected, last + 2, window, cx);
        }
    }

    /// Move the dragged tracks to the place of the track they were dropped on.
    ///
    /// They go after it when dragged towards the end, and before it when dragged towards the start,
    /// so both the first and the last place can be reached.
    pub fn drop_tracks(
        table: &mut TableState<Self>,
        dragged: &DraggedTrack,
        row: usize,
        window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) {
        let rows = dragged.rows(table, cx);
        if !rows.contains(&row) {
            let target = if dragged.row < row { row + 1 } else { row };
            Self::move_tracks(table, &rows, target, window, cx);
        }
    }

    /// Swap the artist and title of the selected tracks.
    pub fn swap_selected(table: &mut TableState<Self>, window: &mut Window, cx: &mut Context<TableState<Self>>) {
        let selected = Self::selection(table, cx);
        Self::edit_document(table, window, cx, |document| document.swap_artist_and_title(&selected));
    }

    /// Merge the selected track into the one before it. Does nothing unless exactly one track is selected.
    pub fn merge_selected(table: &mut TableState<Self>, window: &mut Window, cx: &mut Context<TableState<Self>>) {
        let selected = Self::selection(table, cx);
        let (1, Some(&row)) = (selected.len(), selected.first()) else {
            return;
        };
        let merged = Self::edit_document(table, window, cx, |document| document.merge_with_previous(row));
        if merged == Some(true) {
            let previous = row.saturating_sub(1);
            Self::select(table, previous..row, cx);
        }
    }

    /// Calculate the play time of every track from the start times.
    pub fn recalculate_play_times(
        table: &mut TableState<Self>,
        window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) {
        Self::edit_document(table, window, cx, PlaylistDocument::recalculate_play_times);
    }

    /// Select the track that was clicked with the right button, unless it is already part of the selection.
    pub fn select_for_menu(table: &mut TableState<Self>, row: usize, cx: &mut Context<TableState<Self>>) {
        if !table.is_row_selected(row, cx) {
            table.set_selected_rows([row], cx);
        }
    }

    /// Get the indices of the selected tracks.
    pub fn selection(table: &TableState<Self>, cx: &App) -> BTreeSet<usize> {
        table.selected_rows(cx).into_iter().collect()
    }

    /// Move tracks before the track with the target index, and select them there.
    fn move_tracks(
        table: &mut TableState<Self>,
        rows: &BTreeSet<usize>,
        target: usize,
        window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) {
        let moved = Self::edit_document(table, window, cx, |document| document.move_tracks(rows, target));
        if let Some(first) = moved.flatten() {
            Self::select(table, first..first + rows.len(), cx);
        }
    }

    /// Run an edit on the document after saving the text of the edited cell.
    ///
    /// Returns the result of the edit, or `None` when no playlist is open or the text of the cell is not valid.
    fn edit_document<R>(
        table: &mut TableState<Self>,
        window: &mut Window,
        cx: &mut Context<TableState<Self>>,
        edit: impl FnOnce(&mut PlaylistDocument) -> R,
    ) -> Option<R> {
        let document = table.delegate().document.clone()?;
        if !Self::finish_editing(table, window, cx) {
            return None;
        }
        Some(document.update(cx, |document, cx| {
            cx.notify();
            edit(document)
        }))
    }

    /// Select the tracks in the range, and scroll the first one into view.
    fn select(table: &mut TableState<Self>, rows: Range<usize>, cx: &mut Context<TableState<Self>>) {
        let first = rows.start;
        table.set_selected_rows(rows, cx);
        if !table.visible_range().rows().contains(&first) {
            table.scroll_to_row(first, cx);
        }
    }
}
