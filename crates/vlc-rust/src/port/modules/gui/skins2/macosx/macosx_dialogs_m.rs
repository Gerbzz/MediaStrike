//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/macosx/macosx_dialogs.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/macosx/macosx_dialogs.m`
//! - Copyright (C) 2026 the VideoLAN team
//! - Author: Felix Paul Kühne <fkuehne@videolan.org>
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//!   matching upstream `macosx_dialogs.m` (within the `vlc-rust`
//!   `LGPL-2.1-or-later` / `GPL-2.0-or-later` pure-Rust port).
//!
//! Provides the macOS Cocoa (`NSOpenPanel` / `NSSavePanel`) dialogs provider
//! for the skins2 interface (`"dialogs provider"`, capability score `52`).
//! Platform UI dispatch (`dispatch_async` / `dispatch_sync` on the main queue
//! and modal file/save panel presentation) is modeled through the safe
//! [`DialogBackend`] trait so callers and tests can run deterministically
//! without Objective-C/FFI or `unsafe` code.

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard};

use crate::prelude::*;

/// Upstream `set_shortname( N_("macOS dialogs") )`.
pub const MODULE_SHORTNAME: &str = "macOS dialogs";
/// Upstream `set_description( N_("macOS dialogs provider") )`.
pub const MODULE_DESCRIPTION: &str = "macOS dialogs provider";
/// Upstream `set_capability( "dialogs provider", 52 )`.
pub const MODULE_CAPABILITY: &str = "dialogs provider";
/// Capability score registered by `macosx_dialogs.m`.
pub const MODULE_SCORE: i32 = 52;

/// Upstream `INTF_DIALOG_FILE_SIMPLE` (`vlc_interface.h`).
pub const INTF_DIALOG_FILE_SIMPLE: i32 = 1;
/// Upstream `INTF_DIALOG_FILE` (`vlc_interface.h`).
pub const INTF_DIALOG_FILE: i32 = 2;
/// Upstream `INTF_DIALOG_DIRECTORY` (`vlc_interface.h`).
pub const INTF_DIALOG_DIRECTORY: i32 = 7;
/// Upstream `INTF_DIALOG_FILE_GENERIC` (`vlc_interface.h`).
pub const INTF_DIALOG_FILE_GENERIC: i32 = 30;

/// Dialog identifiers handled by [`show_dialog`] (from `enum vlc_intf_dialog`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum IntfDialog {
    FileSimple = INTF_DIALOG_FILE_SIMPLE,
    File = INTF_DIALOG_FILE,
    Directory = INTF_DIALOG_DIRECTORY,
    FileGeneric = INTF_DIALOG_FILE_GENERIC,
}

impl IntfDialog {
    /// Converts a raw `i_dialog` integer into a known [`IntfDialog`].
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            INTF_DIALOG_FILE_SIMPLE => Some(Self::FileSimple),
            INTF_DIALOG_FILE => Some(Self::File),
            INTF_DIALOG_DIRECTORY => Some(Self::Directory),
            INTF_DIALOG_FILE_GENERIC => Some(Self::FileGeneric),
            _ => None,
        }
    }

    /// Returns the raw integer dialog identifier.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

impl TryFrom<i32> for IntfDialog {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        Self::from_i32(value)
            .ok_or_else(|| VlcError::Unsupported(format!("unsupported dialog id: {value}")))
    }
}

/// Type of Cocoa panel to present (`NSOpenPanel` vs `NSSavePanel`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PanelKind {
    Open,
    Save,
}

/// Configuration passed to the platform panel runner, mirroring the properties
/// set on `NSOpenPanel` and `NSSavePanel` in `macosx_dialogs.m`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DialogPanelConfig {
    pub kind: PanelKind,
    pub title: Option<String>,
    pub allows_multiple_selection: bool,
    pub can_choose_directories: bool,
    pub can_choose_files: bool,
    pub extensions: Option<String>,
}

impl DialogPanelConfig {
    /// Builds the `NSOpenPanel` configuration used by [`open_file_panel`].
    pub fn for_open_file_panel(b_directories: bool) -> Self {
        Self {
            kind: PanelKind::Open,
            title: Some(if b_directories {
                "Open Directory".to_string()
            } else {
                "Open File".to_string()
            }),
            allows_multiple_selection: true,
            can_choose_directories: b_directories,
            can_choose_files: !b_directories,
            extensions: None,
        }
    }

    /// Builds the `NSSavePanel` or `NSOpenPanel` configuration used by
    /// `INTF_DIALOG_FILE_GENERIC`.
    pub fn for_generic_dialog(args: &IntfDialogArgs) -> Self {
        if args.b_save {
            Self {
                kind: PanelKind::Save,
                title: args.psz_title.clone(),
                allows_multiple_selection: false,
                can_choose_directories: false,
                can_choose_files: true,
                extensions: args.psz_extensions.clone(),
            }
        } else {
            Self {
                kind: PanelKind::Open,
                title: args.psz_title.clone(),
                allows_multiple_selection: args.b_multiple,
                can_choose_directories: false,
                can_choose_files: true,
                extensions: args.psz_extensions.clone(),
            }
        }
    }
}

/// Modal response returned by `runModal` (`NSModalResponseOK` vs cancel).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum PanelResponse {
    Ok(Vec<String>),
    Cancel,
}

/// Abstraction over macOS main-queue dispatch (`dispatch_async` / `dispatch_sync`
/// on `dispatch_get_main_queue()`, `[NSThread isMainThread]`) and Cocoa modal
/// panels (`NSOpenPanel` / `NSSavePanel`).
pub trait DialogBackend: Send + Sync {
    /// Equivalent to `[NSThread isMainThread]`.
    fn is_main_thread(&self) -> bool;

    /// Equivalent to `dispatch_async(dispatch_get_main_queue(), block)`.
    fn dispatch_async_main(&self, task: Box<dyn FnOnce() + Send>);

    /// Equivalent to `dispatch_sync(dispatch_get_main_queue(), block)`.
    fn dispatch_sync_main(&self, task: Box<dyn FnOnce() + Send>);

    /// Presents the configured `NSOpenPanel` or `NSSavePanel` and returns
    /// `PanelResponse::Ok(urls_or_paths)` on `NSModalResponseOK`.
    fn run_panel(&self, config: &DialogPanelConfig) -> PanelResponse;
}

/// Default headless [`DialogBackend`] that executes main-queue blocks inline
/// and cancels modal panels when no interactive UI host is attached.
#[derive(Debug, Default)]
pub struct DefaultDialogBackend;

impl DialogBackend for DefaultDialogBackend {
    fn is_main_thread(&self) -> bool {
        true
    }

    fn dispatch_async_main(&self, task: Box<dyn FnOnce() + Send>) {
        task();
    }

    fn dispatch_sync_main(&self, task: Box<dyn FnOnce() + Send>) {
        task();
    }

    fn run_panel(&self, _config: &DialogPanelConfig) -> PanelResponse {
        PanelResponse::Cancel
    }
}

/// Pure-Rust representation of `input_item_t` created via `input_item_New`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub uri: String,
    pub name: Option<String>,
    pub meta: VlcMeta,
}

impl InputItem {
    /// Mirrors `input_item_New(psz_uri, psz_name)`. Returns `None` for empty URIs.
    pub fn new(uri: &str, name: Option<&str>) -> Option<Self> {
        if uri.is_empty() {
            return None;
        }
        Some(Self {
            uri: uri.to_string(),
            name: name.map(ToOwned::to_owned),
            meta: VlcMeta::new(),
        })
    }
}

#[derive(Debug, Default)]
struct PlaylistState {
    items: Vec<InputItem>,
    playing_index: Option<usize>,
}

/// Pure-Rust representation of `vlc_playlist_t` with explicit lock/unlock,
/// append, count, and `play_at` operations.
#[derive(Debug, Default)]
pub struct VlcPlaylist {
    inner: Mutex<PlaylistState>,
}

/// Guard representing a locked `vlc_playlist_t` (`vlc_playlist_Lock` .. `vlc_playlist_Unlock`).
pub struct VlcPlaylistGuard<'a> {
    guard: MutexGuard<'a, PlaylistState>,
}

impl VlcPlaylist {
    /// Creates an empty main playlist.
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `vlc_playlist_Lock(playlist)`.
    pub fn lock(&self) -> VlcResult<VlcPlaylistGuard<'_>> {
        self.inner
            .lock()
            .map(|guard| VlcPlaylistGuard { guard })
            .map_err(|_| VlcError::Generic("playlist mutex poisoned".to_string()))
    }

    /// Mirrors `vlc_playlist_Unlock(playlist)`.
    pub fn unlock(_guard: VlcPlaylistGuard<'_>) {}

    /// Snapshot of currently queued items for inspection.
    pub fn items_snapshot(&self) -> VlcResult<Vec<InputItem>> {
        let guard = self.lock()?;
        Ok(guard.guard.items.clone())
    }

    /// Snapshot of the index selected by `vlc_playlist_PlayAt`, if any.
    pub fn playing_index(&self) -> VlcResult<Option<usize>> {
        let guard = self.lock()?;
        Ok(guard.guard.playing_index)
    }
}

impl<'a> VlcPlaylistGuard<'a> {
    /// Mirrors `vlc_playlist_AppendOne(playlist, p_input)`.
    pub fn append_one(&mut self, item: InputItem) {
        self.guard.items.push(item);
    }

    /// Mirrors `vlc_playlist_Count(playlist)`.
    pub fn count(&self) -> usize {
        self.guard.items.len()
    }

    /// Mirrors `vlc_playlist_PlayAt(playlist, index)`.
    pub fn play_at(&mut self, index: usize) -> VlcResult<()> {
        if index < self.guard.items.len() {
            self.guard.playing_index = Some(index);
            Ok(())
        } else {
            Err(VlcError::InvalidArg(format!(
                "playlist index {index} out of bounds (count {})",
                self.guard.items.len()
            )))
        }
    }
}

/// Callback invoked at the end of `INTF_DIALOG_FILE_GENERIC` (`pf_callback`).
pub type DialogCallback = Box<dyn FnMut(&IntfDialogArgs) + Send>;

/// Pure-Rust representation of `intf_dialog_args_t` (`vlc_interface.h`).
pub struct IntfDialogArgs {
    pub psz_title: Option<String>,
    pub psz_results: Vec<String>,
    pub pf_callback: Option<DialogCallback>,
    pub psz_extensions: Option<String>,
    pub b_save: bool,
    pub b_multiple: bool,
}

impl Default for IntfDialogArgs {
    fn default() -> Self {
        Self {
            psz_title: None,
            psz_results: Vec::new(),
            pf_callback: None,
            psz_extensions: None,
            b_save: false,
            b_multiple: false,
        }
    }
}

impl fmt::Debug for IntfDialogArgs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IntfDialogArgs")
            .field("psz_title", &self.psz_title)
            .field("psz_results", &self.psz_results)
            .field("has_callback", &self.pf_callback.is_some())
            .field("psz_extensions", &self.psz_extensions)
            .field("b_save", &self.b_save)
            .field("b_multiple", &self.b_multiple)
            .finish()
    }
}

impl IntfDialogArgs {
    /// Mirrors `i_results` (`int`) from `intf_dialog_args_t`.
    pub fn i_results(&self) -> i32 {
        self.psz_results.len() as i32
    }
}

/// Function pointer type matching `intf_thread_t::pf_show_dialog`.
pub type ShowDialogFn = fn(&IntfThread, i32, i32, Option<&mut IntfDialogArgs>);

/// Pure-Rust representation of `intf_thread_t` (`vlc_interface.h`) for the
/// macOS skins2 dialogs provider.
pub struct IntfThread {
    pub pf_show_dialog: Option<ShowDialogFn>,
    playlist: Arc<VlcPlaylist>,
    backend: Arc<dyn DialogBackend>,
}

impl fmt::Debug for IntfThread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IntfThread")
            .field("has_show_dialog", &self.pf_show_dialog.is_some())
            .finish()
    }
}

impl IntfThread {
    /// Creates an `IntfThread` backed by [`DefaultDialogBackend`].
    pub fn new() -> Self {
        Self::with_backend(Arc::new(DefaultDialogBackend))
    }

    /// Creates an `IntfThread` with a custom [`DialogBackend`] and fresh playlist.
    pub fn with_backend(backend: Arc<dyn DialogBackend>) -> Self {
        Self {
            pf_show_dialog: None,
            playlist: Arc::new(VlcPlaylist::new()),
            backend,
        }
    }

    /// Mirrors `vlc_intf_GetMainPlaylist(p_intf)`.
    pub fn main_playlist(&self) -> Arc<VlcPlaylist> {
        Arc::clone(&self.playlist)
    }

    /// Returns a handle to the configured [`DialogBackend`].
    pub fn backend(&self) -> Arc<dyn DialogBackend> {
        Arc::clone(&self.backend)
    }

    /// Dispatches a dialog request through the registered `pf_show_dialog`
    /// callback if the module is currently open.
    pub fn invoke_show_dialog(
        &self,
        i_dialog: i32,
        i_arg: i32,
        p_arg: Option<&mut IntfDialogArgs>,
    ) -> VlcResult<()> {
        match self.pf_show_dialog {
            Some(cb) => {
                cb(self, i_dialog, i_arg, p_arg);
                Ok(())
            }
            None => Err(VlcError::NoObj),
        }
    }
}

impl Default for IntfThread {
    fn default() -> Self {
        Self::new()
    }
}

/// Module `Open` callback (`Open(vlc_object_t *p_this)`).
///
/// Registers [`show_dialog`] on `p_intf.pf_show_dialog` and returns `Ok(())`
/// (`VLC_SUCCESS`).
pub fn open(p_intf: &mut IntfThread) -> VlcResult<()> {
    p_intf.pf_show_dialog = Some(show_dialog);
    Ok(())
}

/// Module `Close` callback (`Close(vlc_object_t *p_this)`).
///
/// Upstream performs `VLC_UNUSED(p_this)`; here we also detach `pf_show_dialog`
/// cleanly on module teardown.
pub fn close(p_intf: &mut IntfThread) {
    p_intf.pf_show_dialog = None;
}

/// Mirrors `OpenFilePanel(intf_thread_t *p_intf, bool b_play, bool b_directories)`.
///
/// Dispatches asynchronously onto the main thread (`dispatch_async_main`),
/// runs a multi-select `NSOpenPanel` for files or directories, appends every
/// selected URL as an [`InputItem`] to the main playlist, and starts playback
/// at the first newly appended item when `b_play` is true.
pub fn open_file_panel(p_intf: &IntfThread, b_play: bool, b_directories: bool) {
    let backend = p_intf.backend();
    let playlist = p_intf.main_playlist();
    let backend_for_task = Arc::clone(&backend);

    backend.dispatch_async_main(Box::new(move || {
        let config = DialogPanelConfig::for_open_file_panel(b_directories);
        if let PanelResponse::Ok(urls) = backend_for_task.run_panel(&config) {
            if let Ok(mut guard) = playlist.lock() {
                let mut appended = 0usize;
                for url in &urls {
                    if let Some(item) = InputItem::new(url, None) {
                        guard.append_one(item);
                        appended += 1;
                    }
                }

                let total = guard.count();
                if b_play && total > 0 && appended > 0 {
                    // Matches upstream:
                    // vlc_playlist_Count(playlist) - (int)[[panel URLs] count]
                    // while guarding against underflow if any URL failed input_item_New.
                    let start_index = total.saturating_sub(urls.len()).min(total - 1);
                    let _ = guard.play_at(start_index);
                }

                VlcPlaylist::unlock(guard);
            }
        }
    }));
}

/// Mirrors `ShowDialog(intf_thread_t *p_intf, int i_dialog, int i_arg, intf_dialog_args_t *p_arg)`.
pub fn show_dialog(
    p_intf: &IntfThread,
    i_dialog: i32,
    i_arg: i32,
    p_arg: Option<&mut IntfDialogArgs>,
) {
    match IntfDialog::from_i32(i_dialog) {
        Some(IntfDialog::FileSimple | IntfDialog::File) => {
            open_file_panel(p_intf, i_arg != 0, false);
        }
        Some(IntfDialog::Directory) => {
            open_file_panel(p_intf, i_arg != 0, true);
        }
        Some(IntfDialog::FileGeneric) => {
            let Some(args) = p_arg else {
                return;
            };

            let backend = p_intf.backend();
            let config = DialogPanelConfig::for_generic_dialog(args);
            let is_save = args.b_save;
            let response_slot = Arc::new(Mutex::new(PanelResponse::Cancel));

            if backend.is_main_thread() {
                let response = backend.run_panel(&config);
                if let Ok(mut slot) = response_slot.lock() {
                    *slot = response;
                }
            } else {
                let backend_for_task = Arc::clone(&backend);
                let slot_for_task = Arc::clone(&response_slot);
                backend.dispatch_sync_main(Box::new(move || {
                    let response = backend_for_task.run_panel(&config);
                    if let Ok(mut slot) = slot_for_task.lock() {
                        *slot = response;
                    }
                }));
            }

            if let Ok(mut slot) = response_slot.lock() {
                let response = std::mem::replace(&mut *slot, PanelResponse::Cancel);
                if let PanelResponse::Ok(paths) = response {
                    if is_save {
                        args.psz_results = paths.into_iter().take(1).collect();
                    } else {
                        args.psz_results = paths;
                    }
                }
            }

            if let Some(mut callback) = args.pf_callback.take() {
                callback(args);
                args.pf_callback = Some(callback);
            }
        }
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct RecordingBackend {
        main_thread: bool,
        responses: Mutex<VecDeque<PanelResponse>>,
        recorded_configs: Mutex<Vec<DialogPanelConfig>>,
        async_dispatches: Mutex<usize>,
        sync_dispatches: Mutex<usize>,
    }

    impl RecordingBackend {
        fn new(main_thread: bool, responses: Vec<PanelResponse>) -> Self {
            Self {
                main_thread,
                responses: Mutex::new(VecDeque::from(responses)),
                recorded_configs: Mutex::new(Vec::new()),
                async_dispatches: Mutex::new(0),
                sync_dispatches: Mutex::new(0),
            }
        }

        fn configs(&self) -> Vec<DialogPanelConfig> {
            self.recorded_configs.lock().unwrap().clone()
        }

        fn async_count(&self) -> usize {
            *self.async_dispatches.lock().unwrap()
        }

        fn sync_count(&self) -> usize {
            *self.sync_dispatches.lock().unwrap()
        }
    }

    impl DialogBackend for RecordingBackend {
        fn is_main_thread(&self) -> bool {
            self.main_thread
        }

        fn dispatch_async_main(&self, task: Box<dyn FnOnce() + Send>) {
            *self.async_dispatches.lock().unwrap() += 1;
            task();
        }

        fn dispatch_sync_main(&self, task: Box<dyn FnOnce() + Send>) {
            *self.sync_dispatches.lock().unwrap() += 1;
            task();
        }

        fn run_panel(&self, config: &DialogPanelConfig) -> PanelResponse {
            self.recorded_configs.lock().unwrap().push(config.clone());
            self.responses
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or(PanelResponse::Cancel)
        }
    }

    #[test]
    fn module_metadata_and_dialog_id_conversions() {
        assert_eq!(MODULE_SHORTNAME, "macOS dialogs");
        assert_eq!(MODULE_DESCRIPTION, "macOS dialogs provider");
        assert_eq!(MODULE_CAPABILITY, "dialogs provider");
        assert_eq!(MODULE_SCORE, 52);

        assert_eq!(
            IntfDialog::try_from(INTF_DIALOG_FILE_SIMPLE),
            Ok(IntfDialog::FileSimple)
        );
        assert_eq!(IntfDialog::try_from(INTF_DIALOG_FILE), Ok(IntfDialog::File));
        assert_eq!(
            IntfDialog::try_from(INTF_DIALOG_DIRECTORY),
            Ok(IntfDialog::Directory)
        );
        assert_eq!(
            IntfDialog::try_from(INTF_DIALOG_FILE_GENERIC),
            Ok(IntfDialog::FileGeneric)
        );
        assert!(IntfDialog::try_from(999).is_err());
        assert_eq!(IntfDialog::FileGeneric.as_i32(), 30);
    }

    #[test]
    fn open_and_close_register_and_detach_show_dialog() {
        let mut intf = IntfThread::new();
        assert!(intf.pf_show_dialog.is_none());
        assert_eq!(
            intf.invoke_show_dialog(INTF_DIALOG_FILE, 0, None),
            Err(VlcError::NoObj)
        );

        assert_eq!(open(&mut intf), Ok(()));
        assert!(intf.pf_show_dialog.is_some());
        assert_eq!(intf.invoke_show_dialog(INTF_DIALOG_FILE, 0, None), Ok(()));

        close(&mut intf);
        assert!(intf.pf_show_dialog.is_none());
    }

    #[test]
    fn open_file_and_directory_panels_append_and_play_at_expected_index() {
        let backend = Arc::new(RecordingBackend::new(
            true,
            vec![
                PanelResponse::Ok(vec![
                    "file:///media/track1.mp4".to_string(),
                    "file:///media/track2.mp4".to_string(),
                ]),
                PanelResponse::Ok(vec![
                    "file:///albums/dir1".to_string(),
                    "file:///albums/dir2".to_string(),
                ]),
            ],
        ));
        let mut intf = IntfThread::with_backend(backend.clone());
        open(&mut intf).unwrap();

        // First call: open files without autoplay (i_arg == 0).
        intf.invoke_show_dialog(INTF_DIALOG_FILE_SIMPLE, 0, None)
            .unwrap();
        let playlist = intf.main_playlist();
        assert_eq!(playlist.items_snapshot().unwrap().len(), 2);
        assert_eq!(playlist.playing_index().unwrap(), None);

        // Second call: open directories with autoplay (i_arg == 1).
        intf.invoke_show_dialog(INTF_DIALOG_DIRECTORY, 1, None)
            .unwrap();
        let items = playlist.items_snapshot().unwrap();
        assert_eq!(items.len(), 4);
        assert_eq!(items[2].uri, "file:///albums/dir1");
        assert_eq!(items[3].uri, "file:///albums/dir2");
        assert_eq!(playlist.playing_index().unwrap(), Some(2));

        let configs = backend.configs();
        assert_eq!(configs.len(), 2);
        assert_eq!(backend.async_count(), 2);

        assert_eq!(configs[0].title.as_deref(), Some("Open File"));
        assert!(configs[0].allows_multiple_selection);
        assert!(!configs[0].can_choose_directories);
        assert!(configs[0].can_choose_files);

        assert_eq!(configs[1].title.as_deref(), Some("Open Directory"));
        assert!(configs[1].allows_multiple_selection);
        assert!(configs[1].can_choose_directories);
        assert!(!configs[1].can_choose_files);
    }

    #[test]
    fn generic_dialog_handles_save_and_open_across_threads_and_invokes_callback() {
        // Non-main thread should use dispatch_sync_main.
        let backend = Arc::new(RecordingBackend::new(
            false,
            vec![
                PanelResponse::Ok(vec![
                    "/tmp/export.xspf".to_string(),
                    "/tmp/ignored_second.xspf".to_string(),
                ]),
                PanelResponse::Ok(vec![
                    "/tmp/sub1.srt".to_string(),
                    "/tmp/sub2.srt".to_string(),
                ]),
            ],
        ));
        let mut intf = IntfThread::with_backend(backend.clone());
        open(&mut intf).unwrap();

        let callback_count = Arc::new(Mutex::new(0usize));
        let callback_count_save = Arc::clone(&callback_count);
        let mut save_args = IntfDialogArgs {
            psz_title: Some("Save Playlist".to_string()),
            b_save: true,
            b_multiple: true,
            pf_callback: Some(Box::new(move |args| {
                assert_eq!(args.i_results(), 1);
                *callback_count_save.lock().unwrap() += 1;
            })),
            ..IntfDialogArgs::default()
        };

        intf.invoke_show_dialog(INTF_DIALOG_FILE_GENERIC, 0, Some(&mut save_args))
            .unwrap();
        assert_eq!(save_args.psz_results, vec!["/tmp/export.xspf".to_string()]);
        assert_eq!(save_args.i_results(), 1);
        assert!(save_args.pf_callback.is_some());

        let callback_count_open = Arc::clone(&callback_count);
        let mut open_args = IntfDialogArgs {
            psz_title: Some("Select Subtitles".to_string()),
            psz_extensions: Some("*.srt;*.ass".to_string()),
            b_save: false,
            b_multiple: true,
            pf_callback: Some(Box::new(move |args| {
                assert_eq!(args.i_results(), 2);
                *callback_count_open.lock().unwrap() += 1;
            })),
            ..IntfDialogArgs::default()
        };

        intf.invoke_show_dialog(INTF_DIALOG_FILE_GENERIC, 0, Some(&mut open_args))
            .unwrap();
        assert_eq!(
            open_args.psz_results,
            vec!["/tmp/sub1.srt".to_string(), "/tmp/sub2.srt".to_string()]
        );
        assert_eq!(*callback_count.lock().unwrap(), 2);
        assert_eq!(backend.sync_count(), 2);

        let configs = backend.configs();
        assert_eq!(configs[0].kind, PanelKind::Save);
        assert_eq!(configs[0].title.as_deref(), Some("Save Playlist"));
        assert_eq!(configs[1].kind, PanelKind::Open);
        assert!(configs[1].allows_multiple_selection);
        assert!(!configs[1].can_choose_directories);
        assert!(configs[1].can_choose_files);
    }

    #[test]
    fn edge_cases_null_args_cancel_empty_urls_and_unknown_dialog() {
        let backend = Arc::new(RecordingBackend::new(
            true,
            vec![
                PanelResponse::Ok(vec!["".to_string(), "file:///valid.mkv".to_string()]),
                PanelResponse::Cancel,
            ],
        ));
        let mut intf = IntfThread::with_backend(backend.clone());
        open(&mut intf).unwrap();

        // Unknown dialog id and generic dialog with None args must be no-ops.
        intf.invoke_show_dialog(4242, 1, None).unwrap();
        intf.invoke_show_dialog(INTF_DIALOG_FILE_GENERIC, 0, None)
            .unwrap();
        assert_eq!(backend.configs().len(), 0);

        // Empty URL skipped by InputItem::new without underflow on play_at.
        intf.invoke_show_dialog(INTF_DIALOG_FILE, 1, None).unwrap();
        let playlist = intf.main_playlist();
        let items = playlist.items_snapshot().unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].uri, "file:///valid.mkv");
        assert_eq!(playlist.playing_index().unwrap(), Some(0));

        // Cancel leaves results empty and still invokes callback.
        let called = Arc::new(Mutex::new(false));
        let called_flag = Arc::clone(&called);
        let mut args = IntfDialogArgs {
            pf_callback: Some(Box::new(move |_| {
                *called_flag.lock().unwrap() = true;
            })),
            ..IntfDialogArgs::default()
        };
        intf.invoke_show_dialog(INTF_DIALOG_FILE_GENERIC, 0, Some(&mut args))
            .unwrap();
        assert!(args.psz_results.is_empty());
        assert_eq!(args.i_results(), 0);
        assert!(*called.lock().unwrap());
    }
}
