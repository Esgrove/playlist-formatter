//! The look of the app: the light and dark color palettes and the bundled fonts.
//!
//! The palettes name each color by its role, and one function maps a palette to the theme of the gpui-kit components.
//! Views take their colors from the component theme, so they and the components always change together.
//! The colors are those of the `AudioBatch` app and its plugins.

use std::borrow::Cow;
use std::rc::Rc;

use gpui_kit::component::{Theme, ThemeConfig, ThemeConfigColors, ThemeMode};
use gpui_kit::{App, WindowAppearance};
use serde::{Deserialize, Serialize};

/// Colors of the dark theme.
static DARK_PALETTE: Palette = Palette {
    window: "#121315",
    panel: "#1A1C20",
    field: "#202329",
    control: "#30343C",
    control_hover: "#3A3F48",
    control_active: "#262A30",
    text_secondary: "#AAB0B9",
    text: "#DCE0E5",
    text_strong: "#F3F5F7",
    on_accent: "#121315",
    accent: "#76A8DA",
    accent_hover: "#8DB7E1",
    accent_active: "#5F94C9",
    accent_row: "#76A8DA38",
    success: "#69B786",
    alert: "#DD8B65",
    caution: "#CEAF6C",
    row_hover: "#FFFFFF08",
    scrollbar: "#686F7999",
    scrollbar_hover: "#808791",
};

/// Colors of the light theme.
static LIGHT_PALETTE: Palette = Palette {
    window: "#E4E7EC",
    panel: "#F4F5F7",
    field: "#FFFFFF",
    control: "#CDD2DA",
    control_hover: "#BFC5CF",
    control_active: "#B3BAC5",
    text_secondary: "#59616C",
    text: "#2B2F36",
    text_strong: "#15171A",
    on_accent: "#FFFFFF",
    accent: "#2F6FB5",
    accent_hover: "#3F80C7",
    accent_active: "#265C98",
    accent_row: "#2F6FB538",
    success: "#2E8053",
    alert: "#C25A30",
    caution: "#97700F",
    row_hover: "#15171A0A",
    scrollbar: "#7A828D99",
    scrollbar_hover: "#626A75",
};

/// Font of all text except the times.
const TEXT_FONT: &str = "Roboto";

/// Font of the times and track numbers, whose digits line up in the table columns.
pub const MONO_FONT: &str = "Roboto Mono";

/// Text size in pixels.
const FONT_SIZE: f32 = 14.0;

/// Corner radius of the controls in pixels.
const CORNER_RADIUS: usize = 4;

/// Corner radius of dialogs and menus in pixels.
const LARGE_CORNER_RADIUS: usize = 6;

/// A fully transparent color.
const TRANSPARENT: &str = "#00000000";

/// The embedded font files.
const FONTS: [&[u8]; 3] = [
    include_bytes!("../../../assets/fonts/Roboto-Regular.ttf"),
    include_bytes!("../../../assets/fonts/Roboto-SemiBold.ttf"),
    include_bytes!("../../../assets/fonts/RobotoMono-Regular.ttf"),
];

/// The colors of one theme, named by their role, as `#RRGGBB`, or as `#RRGGBBAA` for a translucent color.
#[derive(Debug)]
struct Palette {
    /// Window background.
    window: &'static str,
    /// Table, toolbar, and menu background.
    panel: &'static str,
    /// Text fields and every other table row.
    field: &'static str,
    /// Buttons and borders.
    control: &'static str,
    /// Hovered buttons.
    control_hover: &'static str,
    /// Pressed buttons.
    control_active: &'static str,
    /// Captions and other secondary text.
    text_secondary: &'static str,
    /// Ordinary text.
    text: &'static str,
    /// Headings and the text of buttons.
    text_strong: &'static str,
    /// Text on the accent color.
    on_accent: &'static str,
    /// Primary buttons, focus, and drop targets.
    accent: &'static str,
    /// Hovered primary buttons.
    accent_hover: &'static str,
    /// Pressed primary buttons.
    accent_active: &'static str,
    /// The translucent background of selected rows and selected text.
    accent_row: &'static str,
    /// Icon of a success message.
    success: &'static str,
    /// Icon and border of an error message.
    alert: &'static str,
    /// Icon of a warning, and the mark of unsaved changes.
    caution: &'static str,
    /// The translucent background of a hovered row.
    row_hover: &'static str,
    /// The translucent scrollbar thumb.
    scrollbar: &'static str,
    /// The hovered scrollbar thumb.
    scrollbar_hover: &'static str,
}

/// Which theme to use.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemePreference {
    /// Follow the appearance of the system, also when it changes.
    #[default]
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

impl ThemePreference {
    /// Get the theme mode to use with the given system appearance.
    fn mode(self, system: WindowAppearance) -> ThemeMode {
        match self {
            Self::System => system.into(),
            Self::Light => ThemeMode::Light,
            Self::Dark => ThemeMode::Dark,
        }
    }
}

/// Load the fonts, register both themes, and use the preferred one.
pub fn install(preference: ThemePreference, cx: &mut App) {
    if let Err(error) = cx.text_system().add_fonts(FONTS.map(Cow::Borrowed).to_vec()) {
        log::error!("Failed to load the fonts: {error:#}");
    }
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        Theme::global_mut(cx).apply_config(&Rc::new(theme_config(mode)));
    }
    apply(preference, cx);
}

/// Use the preferred theme in every window.
///
/// The native title bars and menus of macOS follow it too. On Windows they follow the system.
pub fn apply(preference: ThemePreference, cx: &mut App) {
    // The system preference removes the override first, so the appearance read after it is that of the system
    cx.set_window_appearance(match preference {
        ThemePreference::System => None,
        ThemePreference::Light => Some(WindowAppearance::Light),
        ThemePreference::Dark => Some(WindowAppearance::Dark),
    });
    Theme::change(preference.mode(cx.window_appearance()), None, cx);
}

/// Get the palette of a theme mode.
fn palette_of(mode: ThemeMode) -> &'static Palette {
    if mode.is_dark() { &DARK_PALETTE } else { &LIGHT_PALETTE }
}

/// Map the palette of a theme mode to the theme of the gpui-kit components.
fn theme_config(mode: ThemeMode) -> ThemeConfig {
    let palette = palette_of(mode);
    let mut colors = ThemeConfigColors::default();

    colors.background = Some(palette.window.into());
    colors.foreground = Some(palette.text.into());
    colors.border = Some(palette.control.into());
    colors.input = Some(palette.control.into());
    colors.ring = Some(palette.accent.into());
    colors.caret = Some(palette.accent.into());
    colors.selection = Some(palette.accent_row.into());
    colors.muted = Some(palette.field.into());
    colors.muted_foreground = Some(palette.text_secondary.into());
    colors.accent = Some(palette.control.into());
    colors.accent_foreground = Some(palette.text_strong.into());
    colors.link = Some(palette.accent.into());
    colors.popover = Some(palette.panel.into());
    colors.popover_foreground = Some(palette.text.into());
    colors.title_bar = Some(palette.window.into());
    colors.title_bar_border = Some(palette.control.into());
    colors.window_border = Some(palette.control.into());

    colors.primary = Some(palette.accent.into());
    colors.primary_foreground = Some(palette.on_accent.into());
    colors.primary_hover = Some(palette.accent_hover.into());
    colors.primary_active = Some(palette.accent_active.into());
    colors.button_primary = Some(palette.accent.into());
    colors.button_primary_foreground = Some(palette.on_accent.into());
    colors.button_primary_hover = Some(palette.accent_hover.into());
    colors.button_primary_active = Some(palette.accent_active.into());
    colors.secondary = Some(palette.control.into());
    colors.secondary_foreground = Some(palette.text_strong.into());
    colors.secondary_hover = Some(palette.control_hover.into());
    colors.secondary_active = Some(palette.control_active.into());
    colors.button = Some(palette.control.into());
    colors.button_foreground = Some(palette.text_strong.into());
    colors.button_hover = Some(palette.control_hover.into());
    colors.button_active = Some(palette.control_active.into());

    colors.success = Some(palette.success.into());
    colors.success_foreground = Some(palette.on_accent.into());
    colors.warning = Some(palette.caution.into());
    colors.warning_foreground = Some(palette.on_accent.into());
    colors.danger = Some(palette.alert.into());
    colors.danger_foreground = Some(palette.on_accent.into());
    colors.info = Some(palette.accent.into());
    colors.info_foreground = Some(palette.on_accent.into());

    colors.table = Some(palette.panel.into());
    colors.table_even = Some(palette.field.into());
    colors.table_active = Some(palette.accent_row.into());
    colors.table_active_border = Some(palette.accent.into());
    colors.table_head = Some(palette.panel.into());
    colors.table_head_foreground = Some(palette.text_secondary.into());
    colors.table_hover = Some(palette.row_hover.into());
    colors.table_row_border = Some(TRANSPARENT.into());
    colors.drop_target = Some(palette.accent_row.into());
    colors.list = Some(palette.panel.into());
    colors.list_even = Some(palette.field.into());
    colors.list_active = Some(palette.accent_row.into());
    colors.list_active_border = Some(palette.accent.into());
    colors.list_hover = Some(palette.row_hover.into());
    colors.scrollbar = Some(TRANSPARENT.into());
    colors.scrollbar_thumb = Some(palette.scrollbar.into());
    colors.scrollbar_thumb_hover = Some(palette.scrollbar_hover.into());

    let mut config = ThemeConfig::default();
    config.name = crate::app::APP_TITLE.into();
    config.mode = mode;
    config.font_family = Some(TEXT_FONT.into());
    config.font_size = Some(FONT_SIZE);
    config.mono_font_family = Some(MONO_FONT.into());
    config.mono_font_size = Some(FONT_SIZE);
    config.radius = Some(CORNER_RADIUS);
    config.radius_lg = Some(LARGE_CORNER_RADIUS);
    config.shadow = Some(false);
    config.colors = colors;
    config
}

#[cfg(test)]
mod test_palette {
    use gpui_kit::Rgba;

    use super::*;

    /// Contrast of text that is comfortable to read, from the WCAG AA level.
    const TEXT_CONTRAST: f32 = 4.5;

    /// Contrast of icons, borders, and other marks, from the WCAG AA level.
    const MARK_CONTRAST: f32 = 3.0;

    #[test]
    fn text_is_readable_on_every_surface() {
        for (name, palette) in [("dark", &DARK_PALETTE), ("light", &LIGHT_PALETTE)] {
            for text in [palette.text_secondary, palette.text, palette.text_strong] {
                for surface in [palette.window, palette.panel, palette.field] {
                    assert_contrast(name, text, surface, TEXT_CONTRAST);
                }
            }
            assert_contrast(name, palette.text_strong, palette.control, TEXT_CONTRAST);
            assert_contrast(name, palette.text_strong, palette.control_hover, TEXT_CONTRAST);
            assert_contrast(name, palette.on_accent, palette.accent, TEXT_CONTRAST);
        }
    }

    #[test]
    fn marks_stand_out_from_every_surface() {
        for (name, palette) in [("dark", &DARK_PALETTE), ("light", &LIGHT_PALETTE)] {
            for mark in [palette.accent, palette.success, palette.alert, palette.caution] {
                for surface in [palette.window, palette.panel, palette.field] {
                    assert_contrast(name, mark, surface, MARK_CONTRAST);
                }
            }
        }
    }

    #[test]
    fn every_color_is_valid() {
        for palette in [&DARK_PALETTE, &LIGHT_PALETTE] {
            for color in all_colors(palette) {
                assert!(Rgba::try_from(color).is_ok(), "{color}");
            }
        }
    }

    #[test]
    fn both_themes_set_the_same_roles() {
        let roles = |mode| {
            let colors = serde_json::to_value(theme_config(mode).colors).unwrap();
            let set = |(role, color): (&String, &serde_json::Value)| (!color.is_null()).then(|| role.clone());
            colors.as_object().unwrap().iter().filter_map(set).collect::<Vec<_>>()
        };
        assert_eq!(roles(ThemeMode::Dark), roles(ThemeMode::Light));
        assert!(roles(ThemeMode::Dark).len() > 50);
    }

    /// Every color of a palette. Destructuring keeps the list complete.
    fn all_colors(palette: &Palette) -> Vec<&'static str> {
        let &Palette {
            window,
            panel,
            field,
            control,
            control_hover,
            control_active,
            text_secondary,
            text,
            text_strong,
            on_accent,
            accent,
            accent_hover,
            accent_active,
            accent_row,
            success,
            alert,
            caution,
            row_hover,
            scrollbar,
            scrollbar_hover,
        } = palette;
        vec![
            window,
            panel,
            field,
            control,
            control_hover,
            control_active,
            text_secondary,
            text,
            text_strong,
            on_accent,
            accent,
            accent_hover,
            accent_active,
            accent_row,
            success,
            alert,
            caution,
            row_hover,
            scrollbar,
            scrollbar_hover,
        ]
    }

    fn assert_contrast(name: &str, front: &str, back: &str, minimum: f32) {
        let (front_luminance, back_luminance) = (luminance(front), luminance(back));
        let (light, dark) = (front_luminance.max(back_luminance), front_luminance.min(back_luminance));
        let contrast = (light + 0.05) / (dark + 0.05);
        assert!(contrast >= minimum, "{name}: {front} on {back} is {contrast:.2}");
    }

    /// Relative luminance of an opaque color, as WCAG defines it.
    fn luminance(color: &str) -> f32 {
        let linear = |channel: f32| {
            if channel <= 0.04045 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        };
        let color = Rgba::try_from(color).unwrap();
        0.0722f32.mul_add(
            linear(color.b),
            0.2126f32.mul_add(linear(color.r), 0.7152 * linear(color.g)),
        )
    }
}

#[cfg(test)]
mod test_preference {
    use gpui_kit::{Hsla, Rgba, TestAppContext};

    use super::*;

    #[test]
    fn only_the_system_preference_follows_the_system() {
        for (system, mode) in [
            (WindowAppearance::Dark, ThemeMode::Dark),
            (WindowAppearance::VibrantLight, ThemeMode::Light),
        ] {
            assert_eq!(ThemePreference::System.mode(system), mode);
            assert_eq!(ThemePreference::Light.mode(system), ThemeMode::Light);
            assert_eq!(ThemePreference::Dark.mode(system), ThemeMode::Dark);
        }
    }

    #[gpui_kit::test]
    fn components_and_views_change_together(cx: &TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            install(ThemePreference::Dark, cx);
            for (preference, expected) in [
                (ThemePreference::Light, &LIGHT_PALETTE),
                (ThemePreference::Dark, &DARK_PALETTE),
            ] {
                apply(preference, cx);
                let color = |hex: &str| Hsla::from(Rgba::try_from(hex).unwrap());
                assert_eq!(Theme::global(cx).background, color(expected.window));
                assert_eq!(Theme::global(cx).table_even, color(expected.field));
            }
        });
    }
}
