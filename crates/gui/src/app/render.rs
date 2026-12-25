//! Drawing the main view.

use gpui_kit::component::ActiveTheme as _;
#[cfg(target_os = "windows")]
use gpui_kit::px;
use gpui_kit::{Context, InteractiveElement as _, IntoElement, ParentElement as _, Render, Styled as _, Window, div};

use super::{AppView, KEY_CONTEXT};
use crate::menus::{About, UseDarkTheme, UseLightTheme, UseSystemTheme};
use crate::theme::ThemePreference;

/// Height of the menu bar in the window.
#[cfg(target_os = "windows")]
const MENU_BAR_HEIGHT: f32 = 30.0;

impl Render for AppView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = div()
            .id("app")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|_, _: &About, window, cx| Self::show_about(window, cx)))
            .on_action(cx.listener(|view, _: &UseSystemTheme, _, cx| view.set_theme(ThemePreference::System, cx)))
            .on_action(cx.listener(|view, _: &UseLightTheme, _, cx| view.set_theme(ThemePreference::Light, cx)))
            .on_action(cx.listener(|view, _: &UseDarkTheme, _, cx| view.set_theme(ThemePreference::Dark, cx)))
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground);
        #[cfg(target_os = "windows")]
        let view = view.child(
            div()
                .w_full()
                .h(px(MENU_BAR_HEIGHT))
                .flex_none()
                .border_b_1()
                .border_color(cx.theme().border)
                .child(self.menu_bar.clone()),
        );
        view.child(div().flex_1())
    }
}
