//! Opening playlist files from the file dialog, a drop, the recent files, and the command line.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, Error, Result};
use gpui_kit::{AppContext as _, Context, ExternalPaths, Focusable as _, PathPromptOptions, Window};

use playlist_formatter::document::PlaylistDocument;
use playlist_formatter::playlist::Playlist;

use super::saving::DiskVersion;
use super::{APP_TITLE, AppView};

/// A playlist that was read from a file, before the window shows it.
struct ReadFile {
    /// The content of the file.
    playlist: Playlist,
    /// The state of the file that has this content.
    version: Option<DiskVersion>,
}

impl ReadFile {
    /// Read a playlist file.
    fn read(path: &Path) -> Result<Self> {
        // The version comes first, so a change during the reading is noticed when saving
        let version = DiskVersion::read(path);
        let playlist = Playlist::new(path).with_context(|| format!("Failed to open {}", path.display()))?;
        Ok(Self { playlist, version })
    }

    /// Read the file again when it has changed since this was read.
    fn refresh(self, path: &Path) -> Result<Self> {
        if DiskVersion::read(path) == self.version {
            Ok(self)
        } else {
            Self::read(path)
        }
    }
}

impl AppView {
    /// Open the dropped file.
    pub(super) fn drop_files(&mut self, dropped: &ExternalPaths, window: &Window, cx: &Context<Self>) {
        self.open_first(dropped.paths(), window, cx);
    }

    /// Read a playlist in the background and show it.
    ///
    /// The current playlist stays open when the file cannot be read, or the user wants to keep its unsaved changes.
    /// Opening another file before this one is ready replaces it.
    pub fn open_file(&mut self, path: PathBuf, window: &Window, cx: &Context<Self>) {
        let reading = cx.background_spawn({
            let path = path.clone();
            async move { ReadFile::read(&path) }
        });
        self.loading = Some(cx.spawn_in(window, async move |view, cx| {
            let file = reading.await;
            let _ = view.update_in(cx, |view, window, cx| {
                view.loading = None;
                match file {
                    Ok(file) => view.start_dialog(window, cx, async move |view, cx| {
                        if Self::confirm_discard(view, cx).await {
                            // The view is gone when the window closed while the dialog was open
                            let _ = view.update_in(cx, |view, window, cx| {
                                // The answer can have saved the open playlist to this same file.
                                // The file is small, so it is read here, where the playlist cannot change meanwhile.
                                match file.refresh(&path) {
                                    Ok(file) => view.show_playlist(file, window, cx),
                                    Err(error) => view.show_open_error(&path, &error, cx),
                                }
                            });
                        }
                    }),
                    Err(error) => view.show_open_error(&path, &error, cx),
                }
            });
        }));
    }

    /// Forget the recently opened files.
    pub(super) fn clear_recent_files(&mut self, cx: &mut Context<Self>) {
        self.settings.settings.recent_files.clear();
        self.settings.save();
        cx.notify();
    }

    /// Put a file first in the list of recent files, and in that of the system.
    pub(super) fn remember_file(&mut self, path: &Path, cx: &Context<Self>) {
        self.settings.settings.add_recent_file(path);
        self.settings.save();
        cx.add_recent_document(path);
    }

    /// Show the document in the title bar, with an asterisk and the system's own mark when it has unsaved changes.
    pub(super) fn update_title(&self, window: &mut Window, cx: &Context<Self>) {
        let Some(document) = self.document.as_ref().map(|document| document.read(cx)) else {
            return;
        };
        let playlist = document.playlist();
        let is_modified = document.is_modified();
        let mark = if is_modified { "*" } else { "" };
        window.set_window_title(&format!("{}{mark} - {APP_TITLE}", playlist.name));
        window.set_window_edited(is_modified);
        window.set_document_path(Some(&playlist.file));
    }

    /// Ask for a playlist file and open it.
    pub(super) fn choose_file(window: &Window, cx: &Context<Self>) {
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open".into()),
        });
        cx.spawn_in(window, async move |view, cx| {
            let answer = answer.await;
            // The view is gone when the window closed while the dialog was open
            let _ = view.update_in(cx, |view, window, cx| match answer {
                Ok(Ok(Some(paths))) => view.open_first(&paths, window, cx),
                Ok(Err(error)) => view.show_error(&error.context("Failed to show the file dialog"), cx),
                Ok(Ok(None)) | Err(_) => {}
            });
        })
        .detach();
    }

    /// Open the first of the given files, since the app shows one playlist at a time.
    fn open_first(&mut self, paths: &[PathBuf], window: &Window, cx: &Context<Self>) {
        if let Some(path) = paths.first() {
            self.open_file(path.clone(), window, cx);
        }
    }

    /// Show why a file cannot be opened, and forget it.
    fn show_open_error(&mut self, path: &Path, error: &Error, cx: &mut Context<Self>) {
        self.settings.settings.remove_recent_file(path);
        self.settings.save();
        self.show_error(error, cx);
    }

    /// Show a playlist that was read from a file.
    fn show_playlist(&mut self, file: ReadFile, window: &mut Window, cx: &mut Context<Self>) {
        let ReadFile { playlist, version } = file;
        self.message = None;
        self.disk_version = version;
        self.remember_file(&playlist.file, cx);
        let document = cx.new(|_| PlaylistDocument::new(playlist));
        self.table.update(cx, |table, cx| {
            table.clear_selection(cx);
            table.delegate_mut().set_document(document.clone(), cx);
        });
        self.document_subscription = Some(cx.observe_in(&document, window, |view, _, window, cx| {
            view.document_changed(window, cx);
        }));
        self.document = Some(document);
        self.details_form = None;
        self.document_changed(window, cx);
        self.table.focus_handle(cx).focus(window, cx);
    }
}
