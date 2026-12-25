//! Drawing the main view: the header with the toolbar, the message bar, and the empty state.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::table::{DataTable, TableState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
#[cfg(target_os = "windows")]
use gpui_kit::px;
use gpui_kit::{
    Action, AnyElement, App, Context, ExternalPaths, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window, assets, div,
};

use playlist_formatter::playlist::Playlist;
use playlist_formatter::types::{OutputFormat, PlaylistType};
use playlist_formatter::utils::formatted_duration;

use super::{AppView, KEY_CONTEXT};
use crate::menus::{
    About, AddTrack, ClearRecentFiles, CopyNumberedTracks, CopyTracks, DuplicateTracks, EditDetails, EditTrack, Export,
    ExportCsv, ExportExcel, ExportText, MergeWithPrevious, MoveTracksDown, MoveTracksUp, OpenFile, OpenRecentFile,
    RecalculatePlayTimes, Redo, RemoveTracks, RevealFile, Save, SaveAs, SwapArtistAndTitle, ToggleEmptyColumns, Undo,
    UseDarkTheme, UseLightTheme, UseSystemTheme,
};
use crate::theme::ThemePreference;
use crate::track_table::TrackTable;

/// Height of the menu bar in the window.
#[cfg(target_os = "windows")]
const MENU_BAR_HEIGHT: f32 = 30.0;

/// Number of recent files to list when no playlist is open.
const LISTED_RECENT_FILES: usize = 5;

/// Separator between the values in the header.
const SEPARATOR: &str = "   ·   ";

impl Render for AppView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.update_menus(cx);
        let content = if self.document.is_some() {
            self.render_table().into_any_element()
        } else {
            self.render_empty(cx)
        };
        let view = v_flex()
            .id("app")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|_, _: &About, window, cx| Self::show_about(window, cx)))
            .on_action(cx.listener(|_, _: &OpenFile, window, cx| Self::choose_file(window, cx)))
            .on_action(cx.listener(|view, action: &OpenRecentFile, window, cx| {
                view.open_file(action.0.clone(), window, cx);
            }))
            .on_action(cx.listener(|view, _: &ClearRecentFiles, _, cx| view.clear_recent_files(cx)))
            .on_action(table_command::<Undo>(cx, TrackTable::undo))
            .on_action(table_command::<Redo>(cx, TrackTable::redo))
            .on_action(table_command::<EditTrack>(cx, TrackTable::edit_selected))
            .on_action(table_command::<AddTrack>(cx, TrackTable::add_track))
            .on_action(table_command::<RemoveTracks>(cx, TrackTable::remove_selected))
            .on_action(table_command::<DuplicateTracks>(cx, TrackTable::duplicate_selected))
            .on_action(table_command::<MoveTracksUp>(cx, TrackTable::move_selected_up))
            .on_action(table_command::<MoveTracksDown>(cx, TrackTable::move_selected_down))
            .on_action(table_command::<SwapArtistAndTitle>(cx, TrackTable::swap_selected))
            .on_action(table_command::<MergeWithPrevious>(cx, TrackTable::merge_selected))
            .on_action(table_command::<RecalculatePlayTimes>(
                cx,
                TrackTable::recalculate_play_times,
            ))
            .on_action(cx.listener(|view, _: &Save, window, cx| view.save(window, cx)))
            .on_action(cx.listener(|view, _: &SaveAs, window, cx| view.save_as(window, cx)))
            .on_action(cx.listener(|view, _: &Export, window, cx| view.export(None, window, cx)))
            .on_action(cx.listener(|view, _: &ExportText, window, cx| view.export(Some(OutputFormat::Txt), window, cx)))
            .on_action(cx.listener(|view, _: &ExportCsv, window, cx| view.export(Some(OutputFormat::Csv), window, cx)))
            .on_action(
                cx.listener(|view, _: &ExportExcel, window, cx| view.export(Some(OutputFormat::Xlsx), window, cx)),
            )
            .on_action(cx.listener(|view, _: &RevealFile, _, cx| view.reveal_file(cx)))
            .on_action(cx.listener(|view, _: &EditDetails, window, cx| view.edit_details(window, cx)))
            .on_action(cx.listener(|view, _: &CopyTracks, _, cx| view.copy_tracks(false, cx)))
            .on_action(cx.listener(|view, _: &CopyNumberedTracks, _, cx| view.copy_tracks(true, cx)))
            .on_action(cx.listener(|view, _: &ToggleEmptyColumns, window, cx| view.toggle_empty_columns(window, cx)))
            .on_action(cx.listener(|view, _: &UseSystemTheme, _, cx| view.set_theme(ThemePreference::System, cx)))
            .on_action(cx.listener(|view, _: &UseLightTheme, _, cx| view.set_theme(ThemePreference::Light, cx)))
            .on_action(cx.listener(|view, _: &UseDarkTheme, _, cx| view.set_theme(ThemePreference::Dark, cx)))
            .on_drop(cx.listener(|view, dropped: &ExternalPaths, window, cx| view.drop_files(dropped, window, cx)))
            .drag_over::<ExternalPaths>(|style, _, _, cx| style.bg(cx.theme().drop_target))
            .size_full()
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
        view.when_some(self.playlist(cx), |view, playlist| {
            view.child(self.render_header(playlist, cx))
        })
        .children(self.message.as_ref().map(|message| Self::render_message(message, cx)))
        .child(content)
    }
}

impl AppView {
    /// Draw the table of the tracks.
    fn render_table(&self) -> impl IntoElement {
        div().flex_1().min_h_0().child(
            DataTable::new(&self.table)
                .accessibility_label("Tracks")
                .stripe(true)
                .bordered(false),
        )
    }

    /// Draw what the window shows when no playlist is open.
    fn render_empty(&self, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let recent_files = &self.settings.settings.recent_files;
        let recent_buttons = recent_files
            .iter()
            .take(LISTED_RECENT_FILES)
            .enumerate()
            .map(|(index, path)| {
                let name = path
                    .file_name()
                    .unwrap_or(path.as_os_str())
                    .to_string_lossy()
                    .into_owned();
                let file = path.clone();
                Button::new(("recent-file", index))
                    .ghost()
                    .small()
                    .icon(IconName::FileText)
                    .label(name)
                    .tooltip(path.display().to_string())
                    .on_click(cx.listener(move |view, _, window, cx| view.open_file(file.clone(), window, cx)))
            });
        v_flex()
            .id("empty")
            .flex_1()
            .items_center()
            .justify_center()
            .gap_4()
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.accent_foreground)
                    .child("Open a playlist"),
            )
            .child(
                div()
                    .text_color(theme.muted_foreground)
                    .child("Drop a CSV or TXT file from Serato or Rekordbox here, or choose one."),
            )
            .child(
                Button::new("open-first")
                    .primary()
                    .icon(IconName::FolderOpen)
                    .label("Open...")
                    .on_click(cx.listener(|_, _, window, cx| Self::choose_file(window, cx))),
            )
            .when(!recent_files.is_empty(), |view| {
                view.child(
                    v_flex()
                        .items_center()
                        .gap_1()
                        .child(div().text_color(theme.muted_foreground).child("Recent files"))
                        .children(recent_buttons),
                )
            })
            .into_any_element()
    }

    /// Draw the header with the playlist name, its details, and the toolbar.
    fn render_header(&self, playlist: &Playlist, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        h_flex()
            .id("header")
            .flex_none()
            .gap_4()
            .px_4()
            .py_3()
            .bg(theme.popover)
            .border_b_1()
            .border_color(theme.border)
            .child(self.details_form.as_ref().map_or_else(
                || Self::render_details(playlist, cx).into_any_element(),
                |form| Self::render_details_form(form, cx).into_any_element(),
            ))
            .child(
                h_flex()
                    .flex_none()
                    .gap_2()
                    .child(command_button("undo", IconName::Undo2, "Undo", Undo).disabled(!self.menu_state.can_undo))
                    .child(command_button("redo", IconName::Redo2, "Redo", Redo).disabled(!self.menu_state.can_redo))
                    .child(command_button("add-track", IconName::Plus, "Add a track", AddTrack))
                    .child(command_button(
                        "open",
                        IconName::FolderOpen,
                        "Open a playlist",
                        OpenFile,
                    ))
                    .child(command_button("save", assets::IconName::Save, "Save", Save))
                    .child(command_button("export", assets::IconName::Download, "Export", Export)),
            )
    }

    /// Draw the playlist name and its details. A click on them edits the name, date, and total time.
    fn render_details(playlist: &Playlist, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        v_flex()
            .id("edit-details")
            .test_support()
            .role(Role::Button)
            .aria_label("Edit the name, date, and total time")
            .flex_1()
            .min_w_0()
            .gap_1()
            .cursor_text()
            .tooltip(|window, cx| Tooltip::new("Edit the name, date, and total time").build(window, cx))
            .on_click(cx.listener(|view, _, window, cx| view.edit_details(window, cx)))
            .child(
                div()
                    .truncate()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.accent_foreground)
                    .child(playlist.name.clone()),
            )
            .child(
                div()
                    .id("details")
                    .truncate()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(details(playlist)),
            )
    }
}

/// Make a toolbar button that shows an icon and runs an action.
fn command_button(
    id: &'static str,
    icon: impl Into<Icon>,
    tooltip: &'static str,
    action: impl Action + Clone,
) -> Button {
    Button::new(id)
        .ghost()
        .icon(icon)
        .accessibility_label(tooltip)
        .tooltip_with_action(tooltip, &action, Some(KEY_CONTEXT))
        .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
}

/// Make the handler of an action that runs a command of the track table.
///
/// It first saves what is being edited, and does nothing when that is not valid.
fn table_command<A: Action>(
    cx: &Context<AppView>,
    command: fn(&mut TableState<TrackTable>, &mut Window, &mut Context<TableState<TrackTable>>),
) -> impl Fn(&A, &mut Window, &mut App) + 'static {
    cx.listener(move |view: &mut AppView, _: &A, window, cx| {
        if view.finish_editing(window, cx) {
            view.table.update(cx, |table, cx| command(table, window, cx));
        }
    })
}

/// Describe a playlist on one line with its date, start and end time, source, number of tracks, and durations.
fn details(playlist: &Playlist) -> SharedString {
    let source = match playlist.playlist_type {
        PlaylistType::Rekordbox => "Rekordbox",
        PlaylistType::Serato => "Serato",
        PlaylistType::Formatted => "Formatted playlist",
    };
    let count = playlist.tracks.len();
    let tracks = if count == 1 {
        "1 track".to_string()
    } else {
        format!("{count} tracks")
    };
    let date = playlist.date.map(|date| date.strftime("%d.%m.%Y").to_string());
    let times = playlist
        .start_time()
        .zip(playlist.end_time())
        .map(|(start, end)| format!("{}–{}", start.strftime("%H:%M"), end.strftime("%H:%M")));
    let total = playlist
        .total_duration()
        .map(|total| format!("{} total", formatted_duration(total)));
    let average = playlist
        .average_duration()
        .map(|average| format!("{} average", formatted_duration(average)));
    [date, times, Some(source.to_string()), Some(tracks), total, average]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(SEPARATOR)
        .into()
}
