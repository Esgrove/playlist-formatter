//! Saving and exporting the open playlist, and asking before unsaved changes are lost.
//!
//! Saving writes a formatted CSV, the only format that can be read back with every value.
//! An imported playlist asks for a new file, since its original export has columns that a formatted CSV does not.
//! An export writes a copy in any output format, and the playlist keeps its own file and its unsaved changes.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr as _;
use std::time::SystemTime;

use anyhow::{Context as _, anyhow};
use cli_tools_common::{append_extension_to_path, paths_refer_to_same_file, reveal_path};
use gpui_kit::{AsyncWindowContext, Context, Entity, PromptButton, PromptLevel, WeakEntity, Window};

use playlist_formatter::document::PlaylistDocument;
use playlist_formatter::types::{OutputFormat, PlaylistType};

use super::AppView;

/// The state of a file on disk, which tells whether another program has changed it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct DiskVersion {
    /// Time of the last change, when the file system knows it.
    modified: Option<SystemTime>,
    /// Size in bytes.
    size: u64,
}

impl DiskVersion {
    /// Read the state of a file. Returns `None` when there is no such file.
    pub(super) fn read(path: &Path) -> Option<Self> {
        let metadata = fs::metadata(path).ok()?;
        Some(Self {
            modified: metadata.modified().ok(),
            size: metadata.len(),
        })
    }
}

impl AppView {
    /// Save the playlist, to a file that the user chooses when it has none yet.
    pub(super) fn save(&mut self, window: &Window, cx: &Context<Self>) {
        self.start_dialog(window, cx, async |view, cx| {
            Self::save_document(view, false, cx).await;
        });
    }

    /// Save the playlist to a file that the user chooses.
    pub(super) fn save_as(&mut self, window: &Window, cx: &Context<Self>) {
        self.start_dialog(window, cx, async |view, cx| {
            Self::save_document(view, true, cx).await;
        });
    }

    /// Write a copy of the playlist to a file that the user chooses.
    ///
    /// The format is the one of the user config when none is given,
    /// and a file name with the extension of another format uses that format.
    pub(super) fn export(&mut self, format: Option<OutputFormat>, window: &Window, cx: &Context<Self>) {
        let format = format.or_else(|| self.config.output_format.clone()).unwrap_or_default();
        self.start_dialog(window, cx, async move |view, cx| {
            Self::export_document(view, &format, cx).await;
        });
    }

    /// Quit the app, unless the user wants to keep working on unsaved changes.
    pub fn quit(&mut self, window: &Window, cx: &Context<Self>) {
        self.start_dialog(window, cx, async |view, cx| {
            if Self::confirm_discard(view, cx).await {
                // The app is already quitting when this fails
                let _ = cx.update(|_, cx| cx.quit());
            }
        });
    }

    /// Show the file of the playlist in the file manager.
    pub(super) fn reveal_file(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.playlist(cx).map(|playlist| playlist.file.clone()) else {
            return;
        };
        if let Err(error) = reveal_path(&path).with_context(|| format!("Failed to show {}", path.display())) {
            self.show_error(&error, cx);
        }
    }

    /// Run steps that show dialogs and wait for their answers.
    ///
    /// Does nothing while other such steps are waiting, since the window can be used behind some of the dialogs.
    pub(super) fn start_dialog<F>(&mut self, window: &Window, cx: &Context<Self>, steps: F)
    where
        F: AsyncFnOnce(&WeakEntity<Self>, &mut AsyncWindowContext) + 'static,
    {
        if self.dialog.is_some() {
            log::warn!("Another dialog is waiting for an answer");
            return;
        }
        self.dialog = Some(cx.spawn_in(window, async move |view, cx| {
            steps(&view, cx).await;
            // The view is gone when the window closed
            let _ = view.update(cx, |view, _| view.dialog = None);
        }));
    }

    /// Ask what to do with unsaved changes. Returns true when the playlist can be closed.
    #[expect(clippy::future_not_send, reason = "the tasks of a view run on the main thread")]
    pub(super) async fn confirm_discard(view: &WeakEntity<Self>, cx: &mut AsyncWindowContext) -> bool {
        let unsaved_name = view.update_in(cx, |view, window, cx| {
            if !view.finish_editing(window, cx) {
                return Err(());
            }
            let document = view.document.as_ref().map(|document| document.read(cx));
            Ok(document
                .filter(|document| document.is_modified())
                .map(|document| document.playlist().name.clone()))
        });
        let name = match unsaved_name {
            Ok(Ok(Some(name))) => name,
            Ok(Ok(None)) => return true,
            Ok(Err(())) | Err(_) => return false,
        };
        let answers = [
            PromptButton::ok("Save"),
            PromptButton::new("Don't Save"),
            PromptButton::cancel("Cancel"),
        ];
        let title = format!("Save the changes to \"{name}\"?");
        match Self::ask(&title, "Your changes are lost if you don't save them.", &answers, cx).await {
            Some(0) => Self::save_document(view, false, cx).await,
            Some(1) => true,
            _ => false,
        }
    }

    /// Write the playlist to its new or current file. Returns false when it was not written.
    fn write_document(
        &mut self,
        document: &Entity<PlaylistDocument>,
        path: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.write_copy(document, path, &OutputFormat::Csv, window, cx) {
            return false;
        }
        document.update(cx, |document, cx| {
            document.mark_saved(path.to_path_buf());
            cx.notify();
        });
        self.disk_version = DiskVersion::read(path);
        self.remember_file(path, cx);
        true
    }

    /// Write the playlist to a file. Returns false when it was not written.
    ///
    /// The file is small, so it is written here and not in the background, where the playlist could change meanwhile.
    fn write_copy(
        &mut self,
        document: &Entity<PlaylistDocument>,
        path: &Path,
        format: &OutputFormat,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        // The window can be used behind the file dialog, so check the state again
        if self.document.as_ref() != Some(document) || !self.finish_editing(window, cx) {
            return false;
        }
        let playlist = document.read(cx).playlist();
        let is_original =
            playlist.playlist_type != PlaylistType::Formatted && paths_refer_to_same_file(path, &playlist.file);
        let result = if is_original {
            Err(anyhow!(
                "{} is the original export and has more columns than the saved file would. Choose another name",
                path.display()
            ))
        } else {
            playlist.write_file(path, format)
        };
        match result {
            Ok(()) => {
                log::info!("Saved {}", path.display());
                self.message = None;
                cx.notify();
                true
            }
            Err(error) => {
                self.show_error(&error, cx);
                false
            }
        }
    }

    /// Save the playlist and return true when it is saved.
    #[expect(clippy::future_not_send, reason = "the tasks of a view run on the main thread")]
    async fn save_document(view: &WeakEntity<Self>, choose_file: bool, cx: &mut AsyncWindowContext) -> bool {
        let Some(document) = Self::document_to_write(view, cx) else {
            return false;
        };
        let current_path = document.read_with(cx, |document, _| document.save_path().map(Path::to_path_buf));
        let path = if let Some(path) = current_path.filter(|_| !choose_file) {
            let version = DiskVersion::read(&path);
            let is_modified = document.read_with(cx, |document, _| document.is_modified());
            if !is_modified && version.is_some() {
                return true;
            }
            let known_version = view.read_with(cx, |view, _| view.disk_version).ok().flatten();
            let is_changed = version.is_some() && version != known_version;
            if is_changed && !Self::confirm_replace(&path, "Another program has changed it.", cx).await {
                return false;
            }
            path
        } else {
            let Some(path) = Self::choose_path(view, &document, &OutputFormat::Csv, true, cx).await else {
                return false;
            };
            path
        };
        view.update_in(cx, |view, window, cx| view.write_document(&document, &path, window, cx))
            .unwrap_or(false)
    }

    /// Write a copy of the playlist in the given format, or in the one that the chosen file name has.
    #[expect(clippy::future_not_send, reason = "the tasks of a view run on the main thread")]
    async fn export_document(view: &WeakEntity<Self>, format: &OutputFormat, cx: &mut AsyncWindowContext) {
        let Some(document) = Self::document_to_write(view, cx) else {
            return;
        };
        let Some(path) = Self::choose_path(view, &document, format, false, cx).await else {
            return;
        };
        let format = format_of(&path).unwrap_or_else(|| format.clone());
        // The view is gone when the window closed while the dialog was open
        let _ = view.update_in(cx, |view, window, cx| {
            let is_own_file = paths_refer_to_same_file(&path, &document.read(cx).playlist().file);
            if is_own_file && format == OutputFormat::Csv {
                view.write_document(&document, &path, window, cx);
            } else {
                view.write_copy(&document, &path, &format, window, cx);
            }
        });
    }

    /// Get the open playlist after saving the value that is being edited.
    fn document_to_write(view: &WeakEntity<Self>, cx: &mut AsyncWindowContext) -> Option<Entity<PlaylistDocument>> {
        view.update_in(cx, |view, window, cx| {
            let document = view.document.clone()?;
            view.finish_editing(window, cx).then_some(document)
        })
        .ok()
        .flatten()
    }

    /// Ask for the file to write.
    ///
    /// A name without the extension of an output format gets that of the given format,
    /// and so does one with another format when only the given one is possible.
    #[expect(clippy::future_not_send, reason = "the tasks of a view run on the main thread")]
    async fn choose_path(
        view: &WeakEntity<Self>,
        document: &Entity<PlaylistDocument>,
        format: &OutputFormat,
        only_this_format: bool,
        cx: &mut AsyncWindowContext,
    ) -> Option<PathBuf> {
        let extension = format.to_extension();
        let answer = view
            .update(cx, |view, cx| {
                let document = document.read(cx);
                let playlist = document.playlist();
                // A saved playlist stays in its directory, and everything else goes where playfmt saves
                let own_directory = playlist
                    .file
                    .parent()
                    .filter(|_| only_this_format && document.save_path().is_some());
                let directory = own_directory.map_or_else(
                    || playlist.default_save_dir(view.config.save_dir.as_deref()),
                    Path::to_path_buf,
                );
                let name = format!("{}.{extension}", document.suggested_file_name());
                cx.prompt_for_new_path(&directory, Some(&name))
            })
            .ok()?;
        let path = match answer.await {
            Ok(Ok(path)) => path?,
            Ok(Err(error)) => {
                // The view is gone when the window closed
                let _ = view.update(cx, |view, cx| {
                    view.show_error(&error.context("Failed to show the file dialog"), cx);
                });
                return None;
            }
            Err(_) => return None,
        };
        let has_extension = format_of(&path).is_some_and(|chosen| !only_this_format || chosen == *format);
        if has_extension {
            return Some(path);
        }
        // The dialog has only asked about replacing the name without the extension
        let path = append_extension_to_path(&path, extension);
        let can_write = !path.exists() || Self::confirm_replace(&path, "A file with this name exists.", cx).await;
        can_write.then_some(path)
    }

    /// Ask before replacing a file that the user may not expect to lose.
    #[expect(clippy::future_not_send, reason = "the tasks of a view run on the main thread")]
    async fn confirm_replace(path: &Path, reason: &str, cx: &mut AsyncWindowContext) -> bool {
        let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
        let answers = [PromptButton::new("Replace"), PromptButton::cancel("Cancel")];
        Self::ask(&format!("Replace \"{name}\"?"), reason, &answers, cx).await == Some(0)
    }

    /// Show a question and wait for the index of the answer. Returns `None` when the window closes without one.
    #[expect(clippy::future_not_send, reason = "the tasks of a view run on the main thread")]
    async fn ask(title: &str, detail: &str, answers: &[PromptButton], cx: &mut AsyncWindowContext) -> Option<usize> {
        let answer = cx.update(|window, cx| {
            // The question is easy to miss when the app quits from the background
            window.activate_window();
            window.prompt(PromptLevel::Warning, title, Some(detail), answers, cx)
        });
        answer.ok()?.await.ok()
    }
}

/// Get the output format of a file from its extension.
fn format_of(path: &Path) -> Option<OutputFormat> {
    let extension = path.extension().and_then(OsStr::to_str)?;
    OutputFormat::from_str(extension).ok()
}
