//! Editing the playlist name, date, and total time in place of the header text.
//!
//! Enter saves the values as one edit, Escape keeps the old ones, and Tab moves between the fields.
//! A value that is not valid keeps the form open with the reason, until it is corrected or cancelled.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AppContext as _, Context, Entity, Focusable as _, InteractiveElement as _, IntoElement, ParentElement as _, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px,
};

use super::AppView;
use crate::menus::{CancelEdit, EditNextField, EditPreviousField};
use crate::track_table::TrackTable;

/// Number of text fields in the form.
const FIELD_COUNT: usize = 3;

/// Key context of the form, which scopes its keys. The bindings in `menus` name it too.
const FORM_CONTEXT: &str = "DetailsForm";

/// The text fields of the playlist name, date, and total time.
pub(super) struct DetailsForm {
    /// The text field of the name.
    name: Entity<InputState>,
    /// The text field of the date.
    date: Entity<InputState>,
    /// The text field of the total time, which the play times are scaled to.
    total: Entity<InputState>,
    /// Why the values cannot be saved.
    error: Option<SharedString>,
    /// Listen to the text fields.
    _events: [Subscription; FIELD_COUNT],
}

impl AppView {
    /// Edit the name, date, and total time of the playlist.
    pub(super) fn edit_details(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(document) = &self.document else {
            return;
        };
        if self.details_form.is_some() {
            return;
        }
        let name = document.read(cx).playlist().name.clone();
        let date = document.read(cx).date_text();
        let document = document.clone();
        if !self.finish_cell(window, cx) {
            return;
        }
        // Saving the cell can change the play times
        let total = document.read(cx).total_text();
        let name = cx.new(|cx| InputState::new(window, cx).default_value(name).placeholder("Name"));
        let date = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(date)
                .placeholder("dd.mm.yyyy")
        });
        let total = cx.new(|cx| InputState::new(window, cx).default_value(total).placeholder("h:mm:ss"));
        let events = [&name, &date, &total].map(|input| {
            cx.subscribe_in(input, window, |view, _, event, window, cx| match event {
                InputEvent::PressEnter { .. } => {
                    view.finish_details(window, cx);
                }
                InputEvent::Change => {
                    if let Some(form) = &mut view.details_form {
                        form.error = None;
                        cx.notify();
                    }
                }
                InputEvent::Focus | InputEvent::Blur => {}
            })
        });
        focus_field(&name, window, cx);
        self.details_form = Some(DetailsForm {
            name,
            date,
            total,
            error: None,
            _events: events,
        });
        cx.notify();
    }

    /// Save everything that is being edited. Returns false when a value is not valid, and its editor stays open.
    pub(super) fn finish_editing(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.finish_cell(window, cx) && self.finish_details(window, cx)
    }

    /// Draw the form.
    pub(super) fn render_details_form(form: &DetailsForm, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        v_flex()
            .id("details-form")
            .test_support()
            .key_context(FORM_CONTEXT)
            .flex_1()
            .min_w_0()
            .gap_1()
            .on_action(cx.listener(|view, _: &CancelEdit, window, cx| view.close_details(window, cx)))
            .on_action(cx.listener(|view, _: &EditNextField, window, cx| view.switch_field(1, window, cx)))
            .on_action(
                cx.listener(|view, _: &EditPreviousField, window, cx| view.switch_field(FIELD_COUNT - 1, window, cx)),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&form.name).small().aria_label("Name")),
                    )
                    .child(
                        div()
                            .flex_none()
                            .w(px(130.0))
                            .child(Input::new(&form.date).small().aria_label("Date")),
                    )
                    .child(
                        div()
                            .id("total-time")
                            .flex_none()
                            .w(px(100.0))
                            .tooltip(|window, cx| {
                                Tooltip::new("Total time, which the play times are scaled to").build(window, cx)
                            })
                            .child(Input::new(&form.total).small().aria_label("Total time")),
                    )
                    .child(
                        Button::new("save-details")
                            .primary()
                            .small()
                            .label("OK")
                            .on_click(cx.listener(|view, _, window, cx| {
                                view.finish_details(window, cx);
                            })),
                    )
                    .child(
                        Button::new("cancel-details")
                            .ghost()
                            .small()
                            .label("Cancel")
                            .on_click(cx.listener(|view, _, window, cx| view.close_details(window, cx))),
                    ),
            )
            .children(form.error.clone().map(|error| {
                h_flex()
                    .id("details-error")
                    .test_support()
                    .role(Role::Alert)
                    .aria_label(error.clone())
                    .gap_2()
                    .text_sm()
                    .child(Icon::new(IconName::CircleX).text_color(theme.danger))
                    .child(error)
            }))
    }

    /// Save the text of the edited cell. Returns false when it is not valid.
    fn finish_cell(&self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.table
            .update(cx, |table, cx| TrackTable::finish_editing(table, window, cx))
    }

    /// Save the form and close it. Returns false when a value is not valid, and the form stays open.
    fn finish_details(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let (Some(form), Some(document)) = (&mut self.details_form, &self.document) else {
            return true;
        };
        let name = form.name.read(cx).value();
        let date = form.date.read(cx).value();
        let total = form.total.read(cx).value();
        let result = document.update(cx, |document, cx| {
            cx.notify();
            document.set_details(&name, &date, &total)
        });
        if let Err(error) = result {
            form.error = Some(error.to_string().into());
            cx.notify();
            return false;
        }
        self.close_details(window, cx);
        true
    }

    /// Close the form without saving it.
    fn close_details(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.details_form = None;
        self.table.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    /// Move the focus the given number of fields forward in the form, continuing from the first after the last.
    fn switch_field(&self, step: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(form) = &self.details_form {
            let fields: [_; FIELD_COUNT] = [&form.name, &form.date, &form.total];
            let focused = fields
                .iter()
                .position(|field| field.focus_handle(cx).is_focused(window))
                .unwrap_or(0);
            if let Some(field) = fields.get((focused + step) % FIELD_COUNT) {
                focus_field(field, window, cx);
            }
        }
    }
}

/// Focus a text field and select its text.
fn focus_field(input: &Entity<InputState>, window: &mut Window, cx: &mut Context<AppView>) {
    input.update(cx, |input, cx| {
        input.focus(window, cx);
        input.select_all(window, cx);
    });
}
