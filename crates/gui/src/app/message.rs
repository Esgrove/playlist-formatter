//! The message bar, which tells what failed or needs attention until it is closed.

use anyhow::Error;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex};
use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, div,
};

use super::AppView;

/// A message in the message bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// What happened, in full.
    pub text: SharedString,
    /// Whether something failed, instead of only needing attention.
    pub is_error: bool,
}

impl Message {
    /// Create a message about something that needs attention.
    pub fn warning(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            is_error: false,
        }
    }

    /// Create a message from an error with all its causes.
    fn error(error: &Error) -> Self {
        Self {
            text: format!("{error:#}").into(),
            is_error: true,
        }
    }
}

impl AppView {
    /// Log an error and show it with all its causes.
    pub(super) fn show_error(&mut self, error: &Error, cx: &mut Context<Self>) {
        log::error!("{error:#}");
        self.message = Some(Message::error(error));
        cx.notify();
    }

    /// Draw the message bar. The text has the ordinary text color, since the colors of the marks are too faint for it.
    pub(super) fn render_message(message: &Message, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (icon, color) = if message.is_error {
            (IconName::CircleX, theme.danger)
        } else {
            (IconName::TriangleAlert, theme.warning)
        };
        h_flex()
            .id("message")
            .role(Role::Alert)
            .aria_label(message.text.clone())
            .flex_none()
            .gap_3()
            .px_4()
            .py_2()
            .bg(theme.popover)
            .border_b_1()
            .border_color(color)
            .child(Icon::new(icon).text_color(color))
            .child(div().flex_1().min_w_0().child(message.text.clone()))
            .child(
                Button::new("close-message")
                    .ghost()
                    .small()
                    .icon(IconName::Close)
                    .accessibility_label("Close message")
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.message = None;
                        cx.notify();
                    })),
            )
    }
}
