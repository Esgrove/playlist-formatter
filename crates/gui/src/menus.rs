//! Application actions, their keyboard shortcuts, and the native menu bar.
//!
//! The main view handles most actions, so they work the same from the menu bar, the shortcuts, and the toolbar.
//! Shortcuts use Command on macOS and Control on Windows.

use std::path::PathBuf;

#[cfg(target_os = "windows")]
use gpui_kit::base::GlobalState;
use gpui_kit::{App, KeyBinding, Menu, MenuItem, NoAction, SystemMenuType};

use crate::app::APP_TITLE;
use crate::theme::ThemePreference;

/// Add the main modifier of the platform to a key, which is Command on macOS and Control elsewhere.
macro_rules! primary {
    ($key:literal) => {
        if cfg!(target_os = "macos") {
            concat!("cmd-", $key)
        } else {
            concat!("ctrl-", $key)
        }
    };
}

/// Define actions without data. The `actions` macro of gpui-kit does not derive `Eq`, which Clippy asks for.
macro_rules! unit_actions {
    ($($(#[$attribute:meta])* $name:ident),* $(,)?) => {
        $(
            $(#[$attribute])*
            #[derive(Debug, Clone, Default, PartialEq, Eq, gpui_kit::Action)]
            #[action(namespace = playlist_formatter)]
            pub struct $name;
        )*
    };
}

unit_actions!(
    /// Quits the app.
    Quit,
    /// Shows the version and build information.
    About,
    /// Asks for a playlist file and opens it.
    OpenFile,
    /// Forgets the recently opened files.
    ClearRecentFiles,
    /// Saves the playlist as a formatted CSV.
    Save,
    /// Saves the playlist to another file.
    SaveAs,
    /// Exports the playlist in the format of the user config.
    Export,
    /// Exports the playlist as text.
    ExportText,
    /// Exports the playlist as CSV.
    ExportCsv,
    /// Exports the playlist as an Excel file.
    ExportExcel,
    /// Shows the file of the playlist in the file manager.
    RevealFile,
    /// Undoes the latest edit.
    Undo,
    /// Applies the latest undone edit again.
    Redo,
    /// Edits the playlist name, date, and total time.
    EditDetails,
    /// Edits the selected track in the table.
    EditTrack,
    /// Stops editing and keeps the old values.
    CancelEdit,
    /// Moves from the edited value to the next one.
    EditNextField,
    /// Moves from the edited value to the previous one.
    EditPreviousField,
    /// Saves the edited cell and edits the one above it.
    EditCellAbove,
    /// Saves the edited cell and edits the one below it.
    EditCellBelow,
    /// Adds an empty track after the selected ones and edits it.
    AddTrack,
    /// Removes the selected tracks.
    RemoveTracks,
    /// Copies the selected tracks after them.
    DuplicateTracks,
    /// Moves the selected tracks one place towards the start.
    MoveTracksUp,
    /// Moves the selected tracks one place towards the end.
    MoveTracksDown,
    /// Swaps the artist and title of the selected tracks.
    SwapArtistAndTitle,
    /// Merges the selected track into the one before it.
    MergeWithPrevious,
    /// Calculates the play times from the start times.
    RecalculatePlayTimes,
    /// Copies the tracks as plain text lines.
    CopyTracks,
    /// Copies the tracks as numbered text lines.
    CopyNumberedTracks,
    /// Shows or hides the table columns that have no values.
    ToggleEmptyColumns,
    /// Follows the light or dark appearance of the system.
    UseSystemTheme,
    /// Uses the light theme.
    UseLightTheme,
    /// Uses the dark theme.
    UseDarkTheme,
);

/// Name of the command that shows the file of the playlist.
const REVEAL_LABEL: &str = if cfg!(target_os = "macos") {
    "Show in Finder"
} else {
    "Show in Explorer"
};

/// Where the keys that work on tracks apply: in the table, but not while a cell is edited.
const TABLE_CONTEXT: &str = "DataTable && !Input";

/// Where the keys of the edited cell apply. They replace what the text field does with them.
const CELL_CONTEXT: &str = "TrackCellEditor > Input";

/// Where the keys of the name, date, and total time fields apply.
const FORM_CONTEXT: &str = "DetailsForm > Input";

/// Opens a file from the recent files.
#[derive(Debug, Clone, Default, PartialEq, Eq, gpui_kit::Action)]
#[action(namespace = playlist_formatter, no_json)]
pub struct OpenRecentFile(pub PathBuf);

/// What the menus show of the state of the app.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MenuState {
    /// The theme with the check mark.
    pub theme: ThemePreference,
    /// The files in the Open Recent menu.
    pub recent_files: Vec<PathBuf>,
    /// Whether a playlist is open.
    pub has_playlist: bool,
    /// Number of selected tracks.
    pub selected_tracks: usize,
    /// Whether there is an edit to undo.
    pub can_undo: bool,
    /// Whether there is an undone edit to apply again.
    pub can_redo: bool,
    /// Whether table columns without values are visible.
    pub shows_empty_columns: bool,
}

/// Bind the shortcuts. The main view sets the menu bar, since the menus show its state.
pub fn install(cx: &mut App) {
    // The text field passes these on to the table, which would change the selection under the edited cell
    let table_keys = [
        "shift-up",
        "shift-down",
        "pageup",
        "pagedown",
        "shift-pageup",
        "shift-pagedown",
    ];
    cx.bind_keys(table_keys.map(|key| KeyBinding::new(key, NoAction {}, Some(CELL_CONTEXT))));
    cx.bind_keys([
        KeyBinding::new(primary!("q"), Quit, None),
        KeyBinding::new(primary!("o"), OpenFile, None),
        KeyBinding::new(primary!("s"), Save, None),
        KeyBinding::new(primary!("shift-s"), SaveAs, None),
        KeyBinding::new(primary!("e"), Export, None),
        KeyBinding::new(primary!("z"), Undo, None),
        KeyBinding::new(primary!("shift-z"), Redo, None),
        #[cfg(target_os = "windows")]
        KeyBinding::new("ctrl-y", Redo, None),
        KeyBinding::new(primary!("i"), EditDetails, None),
        KeyBinding::new("enter", EditTrack, Some(TABLE_CONTEXT)),
        KeyBinding::new("f2", EditTrack, Some(TABLE_CONTEXT)),
        KeyBinding::new(primary!("shift-n"), AddTrack, None),
        KeyBinding::new("backspace", RemoveTracks, Some(TABLE_CONTEXT)),
        KeyBinding::new("delete", RemoveTracks, Some(TABLE_CONTEXT)),
        KeyBinding::new(primary!("d"), DuplicateTracks, None),
        KeyBinding::new("alt-up", MoveTracksUp, Some(TABLE_CONTEXT)),
        KeyBinding::new("alt-down", MoveTracksDown, Some(TABLE_CONTEXT)),
        KeyBinding::new("escape", CancelEdit, Some(CELL_CONTEXT)),
        KeyBinding::new("tab", EditNextField, Some(CELL_CONTEXT)),
        KeyBinding::new("shift-tab", EditPreviousField, Some(CELL_CONTEXT)),
        KeyBinding::new("escape", CancelEdit, Some(FORM_CONTEXT)),
        KeyBinding::new("tab", EditNextField, Some(FORM_CONTEXT)),
        KeyBinding::new("shift-tab", EditPreviousField, Some(FORM_CONTEXT)),
        KeyBinding::new("up", EditCellAbove, Some(CELL_CONTEXT)),
        KeyBinding::new("down", EditCellBelow, Some(CELL_CONTEXT)),
        KeyBinding::new(primary!("c"), CopyTracks, None),
        KeyBinding::new(primary!("shift-c"), CopyNumberedTracks, None),
    ]);
}

/// Build the menu bar for the given state.
///
/// macOS has the application menu, and other platforms have About and Quit in the other menus.
#[cfg_attr(
    not(target_os = "windows"),
    expect(
        clippy::needless_pass_by_ref_mut,
        reason = "only Windows changes the app, to give the menus to the menu bar in the window"
    )
)]
pub fn set_menus(state: &MenuState, cx: &mut App) {
    let mut menus = Vec::new();
    if cfg!(target_os = "macos") {
        menus.push(Menu::new(APP_TITLE).items([
            MenuItem::action(format!("About {APP_TITLE}"), About),
            MenuItem::separator(),
            MenuItem::os_submenu("Services", SystemMenuType::Services),
            MenuItem::separator(),
            MenuItem::action(format!("Quit {APP_TITLE}"), Quit),
        ]));
    }
    let mut file_items = vec![
        MenuItem::action("Open...", OpenFile),
        MenuItem::submenu(recent_files_menu(&state.recent_files)),
        MenuItem::separator(),
        MenuItem::action("Save", Save).disabled(!state.has_playlist),
        MenuItem::action("Save As...", SaveAs).disabled(!state.has_playlist),
        MenuItem::submenu(Menu::new("Export").items([
            MenuItem::action("Text...", ExportText).disabled(!state.has_playlist),
            MenuItem::action("CSV...", ExportCsv).disabled(!state.has_playlist),
            MenuItem::action("Excel...", ExportExcel).disabled(!state.has_playlist),
        ])),
        MenuItem::separator(),
        MenuItem::action(REVEAL_LABEL, RevealFile).disabled(!state.has_playlist),
    ];
    if !cfg!(target_os = "macos") {
        file_items.extend([MenuItem::separator(), MenuItem::action("Quit", Quit)]);
    }
    menus.push(Menu::new("File").items(file_items));
    menus.push(Menu::new("Edit").items([
        MenuItem::action("Undo", Undo).disabled(!state.can_undo),
        MenuItem::action("Redo", Redo).disabled(!state.can_redo),
        MenuItem::separator(),
        MenuItem::action("Name, Date, and Total Time", EditDetails).disabled(!state.has_playlist),
        MenuItem::separator(),
        MenuItem::action("Copy Tracks", CopyTracks).disabled(!state.has_playlist),
        MenuItem::action("Copy Numbered Tracks", CopyNumberedTracks).disabled(!state.has_playlist),
    ]));
    let has_selection = state.selected_tracks > 0;
    menus.push(Menu::new("Track").items([
        MenuItem::action("Edit", EditTrack).disabled(!has_selection),
        MenuItem::action("Add Track", AddTrack).disabled(!state.has_playlist),
        MenuItem::action("Duplicate", DuplicateTracks).disabled(!has_selection),
        MenuItem::action("Remove", RemoveTracks).disabled(!has_selection),
        MenuItem::separator(),
        MenuItem::action("Move Up", MoveTracksUp).disabled(!has_selection),
        MenuItem::action("Move Down", MoveTracksDown).disabled(!has_selection),
        MenuItem::separator(),
        MenuItem::action("Swap Artist and Title", SwapArtistAndTitle).disabled(!has_selection),
        MenuItem::action("Merge with Previous", MergeWithPrevious).disabled(state.selected_tracks != 1),
        MenuItem::separator(),
        MenuItem::action("Recalculate Play Times", RecalculatePlayTimes).disabled(!state.has_playlist),
    ]));
    menus.push(Menu::new("View").items([
        MenuItem::action("Show Empty Columns", ToggleEmptyColumns).checked(state.shows_empty_columns),
        MenuItem::separator(),
        MenuItem::submenu(Menu::new("Theme").items([
            MenuItem::action("System", UseSystemTheme).checked(state.theme == ThemePreference::System),
            MenuItem::action("Light", UseLightTheme).checked(state.theme == ThemePreference::Light),
            MenuItem::action("Dark", UseDarkTheme).checked(state.theme == ThemePreference::Dark),
        ])),
    ]));
    if !cfg!(target_os = "macos") {
        menus.push(Menu::new("Help").items([MenuItem::action(format!("About {APP_TITLE}"), About)]));
    }
    cx.set_menus(menus);
    #[cfg(target_os = "windows")]
    {
        let menus = cx.get_menus().unwrap_or_default();
        GlobalState::global_mut(cx).set_app_menus(menus);
    }
}

/// Build the menu of the recent files.
fn recent_files_menu(files: &[PathBuf]) -> Menu {
    let menu = Menu::new("Open Recent");
    if files.is_empty() {
        return menu.items([MenuItem::action("No Recent Files", ClearRecentFiles).disabled(true)]);
    }
    let file_items = files.iter().map(|path| {
        let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
        MenuItem::action(name.into_owned(), OpenRecentFile(path.clone()))
    });
    let clear_items = [
        MenuItem::separator(),
        MenuItem::action("Clear Recent Files", ClearRecentFiles),
    ];
    menu.items(file_items.chain(clear_items))
}
