//! Editing one cell of the track table in place.
//!
//! Enter saves the text and Escape keeps the old value.
//! Tab and Shift+Tab save it and move to the next or previous cell, and the arrow keys to the one below or above.
//! A text that is not valid for the cell stays there with the reason below it, until it is corrected or cancelled.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::table::TableState;
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Anchor, AnyElement, AppContext as _, Context, Entity, Focusable as _, InteractiveElement as _, IntoElement as _,
    ParentElement as _, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window,
    anchored, deferred, div, px,
};

use playlist_formatter::document::TrackField;

use super::{TrackColumn, TrackTable};
use crate::menus::{CancelCellEdit, EditCellAbove, EditCellBelow, EditNextCell, EditPreviousCell};

/// Key context of the edited cell, which scopes its keys. The bindings in `menus` name it too.
const EDITOR_CONTEXT: &str = "TrackCellEditor";

/// The cell that is being edited.
pub struct CellEditor {
    /// Index of the edited track.
    row: usize,
    /// The edited value of the track.
    field: TrackField,
    /// The text field in the cell.
    input: Entity<InputState>,
    /// Why the text cannot be saved.
    error: Option<SharedString>,
    /// Listens to the text field.
    _events: Subscription,
}

impl CellEditor {
    /// Return true when this edits the given cell.
    pub fn is_at(&self, row: usize, column: TrackColumn) -> bool {
        self.row == row && column == TrackColumn::Field(self.field)
    }
}

impl TrackTable {
    /// Edit a value of a track. Does nothing when the text of the currently edited cell cannot be saved.
    pub fn start_editing(
        table: &mut TableState<Self>,
        row: usize,
        field: TrackField,
        window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) {
        let column = TrackColumn::Field(field);
        if table
            .delegate()
            .editor
            .as_ref()
            .is_some_and(|editor| editor.is_at(row, column))
        {
            return;
        }
        if !Self::finish_editing(table, window, cx) {
            return;
        }
        let delegate = table.delegate();
        let Some(column_index) = delegate.columns.iter().position(|visible| *visible == column) else {
            return;
        };
        let text = delegate
            .document
            .as_ref()
            .and_then(|document| document.read(cx).field_text(row, field));
        let Some(text) = text else {
            return;
        };

        let input = cx.new(|cx| InputState::new(window, cx).default_value(text));
        let events = cx.subscribe_in(&input, window, |table, _, event, window, cx| match event {
            InputEvent::PressEnter { .. } => {
                Self::finish_editing(table, window, cx);
            }
            // Switching to another app and back keeps the cell open
            InputEvent::Blur if window.is_window_active() => {
                Self::save_text(table, cx);
            }
            InputEvent::Change => {
                if let Some(editor) = &mut table.delegate_mut().editor {
                    editor.error = None;
                    cx.notify();
                }
            }
            InputEvent::Focus | InputEvent::Blur => {}
        });
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        let delegate = table.delegate_mut();
        delegate.active_field = field;
        delegate.editor = Some(CellEditor {
            row,
            field,
            input,
            error: None,
            _events: events,
        });
        table.set_selected_rows([row], cx);
        if !table.visible_range().rows().contains(&row) {
            table.scroll_to_row(row, cx);
        }
        table.scroll_to_col(column_index, cx);
        cx.notify();
    }

    /// Save the text of the edited cell and return the focus to the table.
    ///
    /// Returns false when the text is not valid. The cell then stays open and shows the reason.
    pub fn finish_editing(
        table: &mut TableState<Self>,
        window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> bool {
        if table.delegate().editor.is_none() {
            return true;
        }
        let is_saved = Self::save_text(table, cx);
        if is_saved {
            table.focus_handle(cx).focus(window, cx);
        }
        is_saved
    }

    /// Draw the edited cell.
    pub(super) fn render_editor(editor: &CellEditor, cx: &Context<TableState<Self>>) -> AnyElement {
        let theme = cx.theme();
        let border_color = if editor.error.is_some() {
            theme.danger
        } else {
            theme.ring
        };
        div()
            .id("cell-editor")
            .test_support()
            .key_context(EDITOR_CONTEXT)
            .relative()
            .size_full()
            .flex()
            .items_center()
            .bg(theme.table_even)
            .border_1()
            .border_color(border_color)
            .on_action(cx.listener(|table, _: &CancelCellEdit, window, cx| Self::cancel_editing(table, window, cx)))
            .on_action(cx.listener(|table, _: &EditNextCell, window, cx| {
                Self::edit_adjacent(table, true, window, cx);
            }))
            .on_action(cx.listener(|table, _: &EditPreviousCell, window, cx| {
                Self::edit_adjacent(table, false, window, cx);
            }))
            .on_action(cx.listener(|table, _: &EditCellBelow, window, cx| {
                let next = table
                    .delegate()
                    .editor
                    .as_ref()
                    .map(|editor| (editor.row + 1, editor.field));
                Self::edit_after_saving(table, next, window, cx);
            }))
            .on_action(cx.listener(|table, _: &EditCellAbove, window, cx| {
                let editor = table.delegate().editor.as_ref();
                let previous = editor.and_then(|editor| Some((editor.row.checked_sub(1)?, editor.field)));
                Self::edit_after_saving(table, previous, window, cx);
            }))
            .child(
                Input::new(&editor.input)
                    .small()
                    .appearance(false)
                    .aria_label(TrackColumn::Field(editor.field).label()),
            )
            .when_some(editor.error.clone(), |cell, error| {
                // Drawn over the table, since the row cuts off what does not fit into it
                let reason = div()
                    .id("cell-error")
                    .test_support()
                    .role(Role::Alert)
                    .aria_label(error.clone())
                    .px_2()
                    .py_1()
                    .bg(theme.popover)
                    .text_color(theme.popover_foreground)
                    .font_family(theme.font_family.clone())
                    .border_1()
                    .border_color(theme.danger)
                    .rounded(theme.radius)
                    .child(error);
                let position = anchored().anchor(Anchor::TopRight).snap_to_window_with_margin(px(8.0));
                cell.child(
                    div()
                        .absolute()
                        .top_full()
                        .right_0()
                        .child(deferred(position.child(reason)).with_priority(1)),
                )
            })
            .into_any_element()
    }

    /// Close the edited cell and keep its old value.
    fn cancel_editing(table: &mut TableState<Self>, window: &mut Window, cx: &mut Context<TableState<Self>>) {
        table.delegate_mut().editor = None;
        table.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    /// Save the edited cell and edit the next or previous one, which can be on another row.
    fn edit_adjacent(
        table: &mut TableState<Self>,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) {
        let delegate = table.delegate();
        let Some(editor) = &delegate.editor else {
            return;
        };
        let fields: Vec<TrackField> = delegate.columns.iter().filter_map(|column| column.field()).collect();
        let current = fields.iter().position(|field| *field == editor.field).unwrap_or(0);
        let (row, field) = if forward {
            fields.get(current + 1).map_or_else(
                || (Some(editor.row + 1), fields.first()),
                |field| (Some(editor.row), Some(field)),
            )
        } else {
            current.checked_sub(1).map_or_else(
                || (editor.row.checked_sub(1), fields.last()),
                |previous| (Some(editor.row), fields.get(previous)),
            )
        };
        let next = row.zip(field.copied());
        Self::edit_after_saving(table, next, window, cx);
    }

    /// Save the edited cell and edit another one. The editing ends when there is no such cell.
    fn edit_after_saving(
        table: &mut TableState<Self>,
        next: Option<(usize, TrackField)>,
        window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) {
        if Self::finish_editing(table, window, cx)
            && let Some((row, field)) = next
        {
            Self::start_editing(table, row, field, window, cx);
        }
    }

    /// Save the text of the edited cell and close it. Returns false when the text is not valid.
    fn save_text(table: &mut TableState<Self>, cx: &mut Context<TableState<Self>>) -> bool {
        let delegate = table.delegate_mut();
        let (Some(editor), Some(document)) = (&mut delegate.editor, &delegate.document) else {
            return true;
        };
        let text = editor.input.read(cx).value();
        let result = document.update(cx, |document, cx| {
            let result = document.set_field(editor.row, editor.field, &text);
            if result == Ok(true) {
                cx.notify();
            }
            result
        });
        let is_saved = match result {
            Ok(_) => {
                delegate.editor = None;
                true
            }
            Err(error) => {
                editor.error = Some(error.to_string().into());
                false
            }
        };
        cx.notify();
        is_saved
    }
}
