//! Editing the playlist name and date in place of the header text.
//!
//! Enter saves both values as one edit, Escape keeps the old ones, and Tab moves between the fields.
//! A value that is not valid keeps the form open with the reason, until it is corrected or cancelled.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AppContext as _, Context, Entity, Focusable as _, InteractiveElement as _, IntoElement, ParentElement as _, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px,
};

use super::AppView;
use crate::menus::{CancelEdit, EditNextField, EditPreviousField};
use crate::track_table::TrackTable;

/// Key context of the form, which scopes its keys. The bindings in `menus` name it too.
const FORM_CONTEXT: &str = "DetailsForm";

/// The text fields of the playlist name and date.
pub(super) struct DetailsForm {
    /// The text field of the name.
    name: Entity<InputState>,
    /// The text field of the date.
    date: Entity<InputState>,
    /// Why the values cannot be saved.
    error: Option<SharedString>,
    /// Listen to the text fields.
    _events: [Subscription; 2],
}

impl AppView {
    /// Edit the name and date of the playlist.
    pub(super) fn edit_details(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(document) = &self.document else {
            return;
        };
        if self.details_form.is_some() {
            return;
        }
        let name = document.read(cx).playlist().name.clone();
        let date = document.read(cx).date_text();
        if !self.finish_cell(window, cx) {
            return;
        }
        let name = cx.new(|cx| InputState::new(window, cx).default_value(name).placeholder("Name"));
        let date = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(date)
                .placeholder("dd.mm.yyyy")
        });
        let events = [&name, &date].map(|input| {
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
            .on_action(cx.listener(|view, _: &EditNextField, window, cx| view.switch_field(window, cx)))
            .on_action(cx.listener(|view, _: &EditPreviousField, window, cx| view.switch_field(window, cx)))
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
        let result = document.update(cx, |document, cx| {
            cx.notify();
            document.set_details(&name, &date)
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

    /// Move the focus to the other field of the form.
    fn switch_field(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(form) = &self.details_form {
            let is_name_focused = form.name.focus_handle(cx).is_focused(window);
            let other = if is_name_focused { &form.date } else { &form.name };
            focus_field(other, window, cx);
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
