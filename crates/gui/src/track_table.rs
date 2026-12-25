//! The table of the tracks in a playlist.
//!
//! [`TrackTable`] tells the table component what to draw.
//! It reads the tracks from the playlist document that it shares with the main view,
//! and holds only the state of the table itself: which columns it has, and how wide they are.

use std::collections::BTreeMap;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::table::{Column, TableDelegate, TableState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Context, Entity, IntoElement, ParentElement as _, Pixels, SharedString, Styled as _, Window, div, px,
};

use playlist_formatter::document::{PlaylistDocument, TrackField};

/// Smallest width of the artist and title columns when they share the free width of the window.
const MINIMUM_NAME_WIDTH: Pixels = px(200.0);

/// Width that the table needs beside its columns, for the scrollbar.
const EDGE_WIDTH: Pixels = px(14.0);

/// Every column, in order.
const ALL_COLUMNS: [TrackColumn; 6] = [
    TrackColumn::Number,
    TrackColumn::Field(TrackField::Artist),
    TrackColumn::Field(TrackField::Title),
    TrackColumn::Field(TrackField::PlayTime),
    TrackColumn::Field(TrackField::StartTime),
    TrackColumn::Field(TrackField::EndTime),
];

/// Draws the tracks of the open playlist in the table component.
#[derive(Default)]
pub struct TrackTable {
    /// The open playlist.
    document: Option<Entity<PlaylistDocument>>,
    /// The visible columns, in order.
    columns: Vec<TrackColumn>,
    /// Whether to show columns that have no values.
    show_empty_columns: bool,
    /// Width of the artist and title columns that the user has not resized.
    name_width: Pixels,
    /// Widths of the columns that the user has resized.
    resized_widths: BTreeMap<TrackColumn, Pixels>,
}

/// A column of the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum TrackColumn {
    /// The position of the track in the playlist.
    Number,
    /// A value of the track.
    Field(TrackField),
}

impl TrackTable {
    /// Return true when columns without values are visible.
    pub const fn shows_empty_columns(&self) -> bool {
        self.show_empty_columns
    }

    /// Show another playlist, with only the columns that have values.
    pub fn set_document(&mut self, document: Entity<PlaylistDocument>, cx: &App) {
        self.document = Some(document);
        self.columns.clear();
        self.update_columns(cx);
    }

    /// Show or hide the columns that have no values.
    pub fn set_show_empty_columns(&mut self, show: bool, cx: &App) {
        self.show_empty_columns = show;
        self.columns.clear();
        self.update_columns(cx);
    }

    /// Add the columns that have got a value.
    ///
    /// A visible column stays when its last value is removed, so a cell does not disappear while its row is edited.
    pub fn update_columns(&mut self, cx: &App) {
        let columns = ALL_COLUMNS
            .into_iter()
            .filter(|column| self.show_empty_columns || self.columns.contains(column) || self.has_values(*column, cx));
        self.columns = columns.collect();
    }

    /// Divide the width that the other columns leave free between the artist and title.
    pub fn fit_width(&mut self, available: Pixels) {
        let mut free = available - EDGE_WIDTH;
        let mut shared = 0.0;
        for &column in &self.columns {
            match (self.resized_widths.get(&column), column.default_width()) {
                (Some(&width), _) | (None, Some(width)) => free -= width,
                (None, None) => shared += 1.0,
            }
        }
        if shared > 0.0 {
            self.name_width = (free / shared).floor().max(MINIMUM_NAME_WIDTH);
        }
    }

    /// Remember the columns that the user has resized, from the widths of all visible columns.
    pub fn remember_widths(&mut self, widths: &[Pixels]) {
        for (&column, &width) in self.columns.iter().zip(widths) {
            if width != self.width(column) {
                self.resized_widths.insert(column, width);
            }
        }
    }

    /// Get the current width of a column.
    fn width(&self, column: TrackColumn) -> Pixels {
        let resized = self.resized_widths.get(&column).copied();
        resized.or_else(|| column.default_width()).unwrap_or(self.name_width)
    }

    /// Return true when any track has a value in the column.
    fn has_values(&self, column: TrackColumn, cx: &App) -> bool {
        let TrackColumn::Field(field) = column else {
            return true;
        };
        let Some(document) = &self.document else {
            return false;
        };
        document.read(cx).playlist().tracks.iter().any(|track| match field {
            TrackField::Artist | TrackField::Title => true,
            TrackField::PlayTime => track.play_time.is_some(),
            TrackField::StartTime => track.start_time.is_some(),
            TrackField::EndTime => track.end_time.is_some(),
        })
    }

    /// Get the text of a cell.
    fn text(&self, row: usize, column: usize, cx: &App) -> Option<SharedString> {
        match self.columns.get(column)? {
            TrackColumn::Number => Some((row + 1).to_string().into()),
            TrackColumn::Field(field) => self.document.as_ref()?.read(cx).field_text(row, *field).map(Into::into),
        }
    }
}

impl TableDelegate for TrackTable {
    fn columns_count(&self, _cx: &App) -> usize {
        self.columns.len()
    }

    fn rows_count(&self, cx: &App) -> usize {
        self.document
            .as_ref()
            .map_or(0, |document| document.read(cx).playlist().tracks.len())
    }

    fn column(&self, index: usize, _cx: &App) -> Column {
        let column = self.columns.get(index).copied().unwrap_or(TrackColumn::Number);
        let definition = Column::new(column.key(), column.label()).width(self.width(column));
        if column.is_name() {
            definition.min_width(px(80.0))
        } else {
            definition.min_width(px(40.0)).text_right()
        }
    }

    fn render_td(
        &mut self,
        row: usize,
        column: usize,
        _window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let is_name = self.columns.get(column).is_some_and(|column| column.is_name());
        let is_number = self.columns.get(column) == Some(&TrackColumn::Number);
        div()
            .w_full()
            .truncate()
            .when(!is_name, |cell| cell.font_family(cx.theme().mono_font_family.clone()))
            .when(is_number, |cell| cell.text_color(cx.theme().muted_foreground))
            .children(self.text(row, column, cx))
    }

    fn cell_label(&self, row: usize, column: usize, cx: &App) -> Option<SharedString> {
        self.text(row, column, cx)
    }

    fn render_empty(&mut self, _window: &mut Window, cx: &mut Context<TableState<Self>>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .text_color(cx.theme().muted_foreground)
            .child("The playlist has no tracks")
    }
}

impl TrackColumn {
    /// Get the identifier of the column.
    const fn key(self) -> &'static str {
        match self {
            Self::Number => "number",
            Self::Field(TrackField::Artist) => "artist",
            Self::Field(TrackField::Title) => "title",
            Self::Field(TrackField::PlayTime) => "play-time",
            Self::Field(TrackField::StartTime) => "start-time",
            Self::Field(TrackField::EndTime) => "end-time",
        }
    }

    /// Get the header text of the column.
    const fn label(self) -> &'static str {
        match self {
            Self::Number => "#",
            Self::Field(TrackField::Artist) => "Artist",
            Self::Field(TrackField::Title) => "Title",
            Self::Field(TrackField::PlayTime) => "Play time",
            Self::Field(TrackField::StartTime) => "Start",
            Self::Field(TrackField::EndTime) => "End",
        }
    }

    /// Get the width of a column with short values, or none for the names, which share the rest of the width.
    const fn default_width(self) -> Option<Pixels> {
        match self {
            Self::Number => Some(px(52.0)),
            Self::Field(TrackField::Artist | TrackField::Title) => None,
            Self::Field(TrackField::PlayTime | TrackField::StartTime | TrackField::EndTime) => Some(px(100.0)),
        }
    }

    /// Return true for the artist and title.
    const fn is_name(self) -> bool {
        matches!(self, Self::Field(TrackField::Artist | TrackField::Title))
    }
}
