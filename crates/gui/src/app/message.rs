//! The message bar, which tells what failed until it is closed.

use anyhow::Error;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex};
use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, div,
};

use super::AppView;

impl AppView {
    /// Log an error and show it with all its causes.
    pub(super) fn show_error(&mut self, error: &Error, cx: &mut Context<Self>) {
        log::error!("{error:#}");
        self.message = Some(format!("{error:#}").into());
        cx.notify();
    }

    /// Draw the message bar. The text has the ordinary text color, since the colors of the marks are too faint for it.
    pub(super) fn render_message(message: &SharedString, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        h_flex()
            .id("message")
            .test_support()
            .role(Role::Alert)
            .aria_label(message.clone())
            .flex_none()
            .gap_3()
            .px_4()
            .py_2()
            .bg(theme.popover)
            .border_b_1()
            .border_color(theme.danger)
            .child(Icon::new(IconName::CircleX).text_color(theme.danger))
            .child(div().flex_1().min_w_0().child(message.clone()))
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
