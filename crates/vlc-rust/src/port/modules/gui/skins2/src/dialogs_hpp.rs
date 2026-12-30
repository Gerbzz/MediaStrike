//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/dialogs.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/src/dialogs.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (compatible with LGPL-2.1-or-later core interfaces)
//!
//! Provides the skins2 `Dialogs` provider wrapper, open/save dialog flags,
//! dialog identifiers, generic file/interaction argument descriptors, callback
//! dispatch (`showChangeSkinCB`, `showPlaylistLoadCB`, `showPlaylistSaveCB`), and
//! popup-menu / hotkey routing.

use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Playlist file extension filter mirrored from `include/vlc_interface.h` (`EXTENSIONS_PLAYLIST`).
pub const EXTENSIONS_PLAYLIST: &str =
    "*.asx;*.b4s;*.cue;*.ifo;*.m3u;*.m3u8;*.pls;*.ram;*.rar;*.sdp;*.vlc;*.xspf;*.wax;*.wpl;*.wvx;*.zip;*.conf";

/// Possible flags for the open/save dialog (`Dialogs::flags_t` in `dialogs.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DialogFlags(u32);

impl DialogFlags {
    /// Open existing file(s) (`kOPEN = 0x01`).
    pub const K_OPEN: Self = Self(0x01);
    /// Save to a file (`kSAVE = 0x02`).
    pub const K_SAVE: Self = Self(0x02);
    /// Allow selecting multiple files (`kMULTIPLE = 0x04`).
    pub const K_MULTIPLE: Self = Self(0x04);

    /// Alias for `K_OPEN`.
    pub const OPEN: Self = Self::K_OPEN;
    /// Alias for `K_SAVE`.
    pub const SAVE: Self = Self::K_SAVE;
    /// Alias for `K_MULTIPLE`.
    pub const MULTIPLE: Self = Self::K_MULTIPLE;

    /// Empty flag set.
    pub const fn empty() -> Self {
        Self(0)
    }

    /// Construct flags from a raw bitmask, keeping only defined `flags_t` bits.
    pub const fn from_bits_truncate(bits: u32) -> Self {
        Self(bits & (Self::K_OPEN.0 | Self::K_SAVE.0 | Self::K_MULTIPLE.0))
    }

    /// Return the underlying bitmask.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Return `true` if all bits in `other` are set in `self`.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    /// Return `true` if the open flag is set.
    pub const fn is_open(self) -> bool {
        self.contains(Self::K_OPEN)
    }

    /// Return `true` if the save flag is set.
    pub const fn is_save(self) -> bool {
        self.contains(Self::K_SAVE)
    }

    /// Return `true` if multiple selection is enabled.
    pub const fn is_multiple(self) -> bool {
        self.contains(Self::K_MULTIPLE)
    }
}

impl BitOr for DialogFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for DialogFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for DialogFlags {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for DialogFlags {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

/// Interface dialog IDs (`enum vlc_intf_dialog` from `vlc_interface.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum IntfDialogId {
    FileSimple = 1,
    File = 2,
    Disc = 3,
    Net = 4,
    Capture = 5,
    Sat = 6,
    Directory = 7,
    StreamWizard = 8,
    Wizard = 9,
    Playlist = 10,
    Playlists = 11,
    Messages = 12,
    FileInfo = 13,
    Prefs = 14,
    Bookmarks = 15,
    Extended = 16,
    Renderer = 17,
    PopupMenu = 20,
    AudioPopupMenu = 21,
    VideoPopupMenu = 22,
    MiscPopupMenu = 23,
    FileGeneric = 30,
    Interaction = 50,
    SendKey = 51,
    UpdateVlc = 90,
    Vlm = 91,
    Exit = 99,
}

impl IntfDialogId {
    /// Convert a raw integer dialog identifier to `IntfDialogId`.
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            1 => Some(Self::FileSimple),
            2 => Some(Self::File),
            3 => Some(Self::Disc),
            4 => Some(Self::Net),
            5 => Some(Self::Capture),
            6 => Some(Self::Sat),
            7 => Some(Self::Directory),
            8 => Some(Self::StreamWizard),
            9 => Some(Self::Wizard),
            10 => Some(Self::Playlist),
            11 => Some(Self::Playlists),
            12 => Some(Self::Messages),
            13 => Some(Self::FileInfo),
            14 => Some(Self::Prefs),
            15 => Some(Self::Bookmarks),
            16 => Some(Self::Extended),
            17 => Some(Self::Renderer),
            20 => Some(Self::PopupMenu),
            21 => Some(Self::AudioPopupMenu),
            22 => Some(Self::VideoPopupMenu),
            23 => Some(Self::MiscPopupMenu),
            30 => Some(Self::FileGeneric),
            50 => Some(Self::Interaction),
            51 => Some(Self::SendKey),
            90 => Some(Self::UpdateVlc),
            91 => Some(Self::Vlm),
            99 => Some(Self::Exit),
            _ => None,
        }
    }

    /// Return the integer dialog ID expected by a dialogs provider.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

/// Interaction dialog payload (`struct interaction_dialog_t` forward-declared in `dialogs.hpp`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InteractionDialog {
    pub id: u64,
    pub title: String,
    pub description: String,
    pub kind: i32,
}

/// Asynchronous commands enqueued by skins2 dialog callbacks.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SkinAsyncCommand {
    ChangeSkin(String),
    Quit,
    PlaylistLoad(String),
    PlaylistSave(String),
}

/// Shared skins2 interface state referenced by `SkinObject` and dialog callbacks.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SkinIntfState {
    pub has_theme: bool,
    pub popup_menu_visible: bool,
    pub command_queue: Vec<SkinAsyncCommand>,
}

impl SkinIntfState {
    /// Push a command into the asynchronous command queue.
    pub fn push_command(&mut self, cmd: SkinAsyncCommand) {
        self.command_queue.push(cmd);
    }

    /// Drain all queued commands in FIFO order.
    pub fn drain_commands(&mut self) -> Vec<SkinAsyncCommand> {
        std::mem::take(&mut self.command_queue)
    }
}

/// Callback signature for open/save dialogs (`Dialogs::DlgCallback`).
pub type DlgCallback = fn(&mut IntfDialogArgs);

/// Arguments passed to a dialogs provider (`intf_dialog_args_t`).
#[derive(Debug, Clone, Default)]
pub struct IntfDialogArgs {
    pub title: String,
    pub extensions: String,
    pub results: Vec<String>,
    pub save: bool,
    pub multiple: bool,
    pub dialog: Option<InteractionDialog>,
    pub callback: Option<DlgCallback>,
    pub intf_state: Option<Arc<Mutex<SkinIntfState>>>,
}

impl IntfDialogArgs {
    /// Invoke the registered dialog callback, if present.
    pub fn invoke_callback(&mut self) {
        if let Some(cb) = self.callback {
            cb(self);
        }
    }
}

/// Backend dialogs provider module interface (`module_need(..., "dialogs provider", ...)`).
pub trait DialogsProvider {
    /// Return the provider module name.
    fn module_name(&self) -> &str;

    /// Dispatch a dialog request (`pf_show_dialog`).
    fn show_dialog(
        &mut self,
        dialog_id: IntfDialogId,
        arg: i32,
        args: Option<IntfDialogArgs>,
    ) -> VlcResult<()>;
}

/// Base class for all skin classes (`SkinObject` in `skin_common.hpp`).
#[derive(Debug, Clone)]
pub struct SkinObject {
    intf_state: Arc<Mutex<SkinIntfState>>,
}

impl SkinObject {
    /// Create a new `SkinObject` bound to the interface state.
    pub fn new(intf_state: Arc<Mutex<SkinIntfState>>) -> Self {
        Self { intf_state }
    }

    /// Access the underlying interface state (`getIntf()`).
    pub fn get_intf(&self) -> &Arc<Mutex<SkinIntfState>> {
        &self.intf_state
    }
}

/// Dialogs provider singleton (`class Dialogs: public SkinObject` in `dialogs.hpp`).
pub struct Dialogs {
    base: SkinObject,
    provider: Option<Box<dyn DialogsProvider + Send>>,
    module_loaded: bool,
    popup_cb_registered: bool,
}

impl Dialogs {
    /// Get the instance of `Dialogs` (or `None` if initialization failed).
    ///
    /// Mirrors `Dialogs *Dialogs::instance( intf_thread_t *pIntf )`.
    pub fn instance<F>(
        slot: &mut Option<Dialogs>,
        intf_state: Arc<Mutex<SkinIntfState>>,
        provider_factory: F,
    ) -> Option<&mut Dialogs>
    where
        F: FnOnce() -> VlcResult<Box<dyn DialogsProvider + Send>>,
    {
        if slot.is_none() {
            let mut dialogs = Self::create_uninit(intf_state);
            if dialogs.init(provider_factory) {
                *slot = Some(dialogs);
            }
        }
        slot.as_mut()
    }

    /// Delete the instance of `Dialogs`.
    ///
    /// Mirrors `void Dialogs::destroy( intf_thread_t *pIntf )`.
    pub fn destroy(slot: &mut Option<Dialogs>) {
        *slot = None;
    }

    /// Construct and initialize a `Dialogs` instance directly.
    pub fn new<F>(intf_state: Arc<Mutex<SkinIntfState>>, provider_factory: F) -> VlcResult<Self>
    where
        F: FnOnce() -> VlcResult<Box<dyn DialogsProvider + Send>>,
    {
        let mut dialogs = Self::create_uninit(intf_state);
        if dialogs.init(provider_factory) {
            Ok(dialogs)
        } else {
            Err(VlcError::NotFound(
                "dialogs provider module initialization failed".to_string(),
            ))
        }
    }

    fn create_uninit(intf_state: Arc<Mutex<SkinIntfState>>) -> Self {
        Self {
            base: SkinObject::new(intf_state),
            provider: None,
            module_loaded: false,
            popup_cb_registered: false,
        }
    }

    /// Initialization method (`bool Dialogs::init()`).
    fn init<F>(&mut self, provider_factory: F) -> bool
    where
        F: FnOnce() -> VlcResult<Box<dyn DialogsProvider + Send>>,
    {
        match provider_factory() {
            Ok(provider) => {
                self.provider = Some(provider);
                self.module_loaded = true;
                self.popup_cb_registered = true;
                true
            }
            Err(_) => {
                self.provider = None;
                self.module_loaded = false;
                self.popup_cb_registered = false;
                false
            }
        }
    }

    /// Return the base `SkinObject` reference.
    pub fn skin_object(&self) -> &SkinObject {
        &self.base
    }

    /// Return `true` if a dialogs provider module is attached and initialized.
    pub fn is_initialized(&self) -> bool {
        self.provider.is_some() && self.module_loaded
    }

    /// Return `true` if the `intf-popupmenu` callback is registered.
    pub fn has_popup_callback(&self) -> bool {
        self.popup_cb_registered
    }

    /// Access the attached dialogs provider, if any.
    pub fn provider(&self) -> Option<&(dyn DialogsProvider + Send)> {
        self.provider.as_deref()
    }

    /// Show the Change Skin dialog (`showChangeSkin()`).
    pub fn show_change_skin(&mut self) -> VlcResult<()> {
        self.show_file_generic(
            "Open a skin file",
            "Skin files |*.vlt;*.wsz;*.xml",
            Some(Self::show_change_skin_cb),
            DialogFlags::K_OPEN,
        )
    }

    /// Show the Load Playlist dialog (`showPlaylistLoad()`).
    pub fn show_playlist_load(&mut self) -> VlcResult<()> {
        let extensions = format!("Playlist Files |{EXTENSIONS_PLAYLIST}|All Files |*");
        self.show_file_generic(
            "Open playlist",
            &extensions,
            Some(Self::show_playlist_load_cb),
            DialogFlags::K_OPEN,
        )
    }

    /// Show the Save Playlist dialog (`showPlaylistSave()`).
    pub fn show_playlist_save(&mut self) -> VlcResult<()> {
        self.show_file_generic(
            "Save playlist",
            "XSPF playlist |*.xspf|M3U file |*.m3u|HTML playlist |*.html",
            Some(Self::show_playlist_save_cb),
            DialogFlags::K_SAVE,
        )
    }

    /// Show the Quick Open File dialog (`showFileSimple(bool play)`).
    ///
    /// If `play` is `false`, just add the item in the playlist.
    pub fn show_file_simple(&mut self, play: bool) -> VlcResult<()> {
        self.dispatch_simple(IntfDialogId::FileSimple, i32::from(play), None)
    }

    /// Show the Open File dialog (`showFile(bool play)`).
    ///
    /// If `play` is `false`, just add the item in the playlist.
    pub fn show_file(&mut self, play: bool) -> VlcResult<()> {
        self.dispatch_simple(IntfDialogId::File, i32::from(play), None)
    }

    /// Show the Open Directory dialog (`showDirectory(bool play)`).
    ///
    /// If `play` is `false`, just add the item in the playlist.
    pub fn show_directory(&mut self, play: bool) -> VlcResult<()> {
        self.dispatch_simple(IntfDialogId::Directory, i32::from(play), None)
    }

    /// Show the Open Disc dialog (`showDisc(bool play)`).
    ///
    /// If `play` is `false`, just add the item in the playlist.
    pub fn show_disc(&mut self, play: bool) -> VlcResult<()> {
        self.dispatch_simple(IntfDialogId::Disc, i32::from(play), None)
    }

    /// Show the Open Network Stream dialog (`showNet(bool play)`).
    ///
    /// If `play` is `false`, just add the item in the playlist.
    pub fn show_net(&mut self, play: bool) -> VlcResult<()> {
        self.dispatch_simple(IntfDialogId::Net, i32::from(play), None)
    }

    /// Show the Messages dialog (`showMessages()`).
    pub fn show_messages(&mut self) -> VlcResult<()> {
        self.dispatch_simple(IntfDialogId::Messages, 0, None)
    }

    /// Show the Preferences dialog (`showPrefs()`).
    pub fn show_prefs(&mut self) -> VlcResult<()> {
        self.dispatch_simple(IntfDialogId::Prefs, 0, None)
    }

    /// Show the FileInfo dialog (`showFileInfo()`).
    pub fn show_file_info(&mut self) -> VlcResult<()> {
        self.dispatch_simple(IntfDialogId::FileInfo, 0, None)
    }

    /// Show the Streaming Wizard dialog (`showStreamingWizard()`).
    pub fn show_streaming_wizard(&mut self) -> VlcResult<()> {
        self.dispatch_simple(IntfDialogId::Wizard, 0, None)
    }

    /// Show the Playlist (`showPlaylist()`).
    pub fn show_playlist(&mut self) -> VlcResult<()> {
        self.dispatch_simple(IntfDialogId::Playlist, 0, None)
    }

    /// Show a popup menu (`showPopupMenu(bool bShow, int popupType)`).
    pub fn show_popup_menu(&mut self, show: bool, popup_type: IntfDialogId) -> VlcResult<()> {
        if let Ok(mut state) = self.base.get_intf().lock() {
            state.popup_menu_visible = show;
        }
        self.dispatch_simple(popup_type, i32::from(show), None)
    }

    /// Handle an `intf-popupmenu` variable update (`PopupMenuCB`).
    pub fn handle_popup_menu_var(
        &mut self,
        _old_val: &VlcValue,
        new_val: &VlcValue,
    ) -> VlcResult<()> {
        let show = match new_val {
            VlcValue::Bool(b) => *b,
            VlcValue::Int(i) => *i != 0,
            _ => {
                return Err(VlcError::BadVar);
            }
        };
        self.show_popup_menu(show, IntfDialogId::PopupMenu)
    }

    /// Show an interaction dialog (`showInteraction(interaction_dialog_t *)`).
    pub fn show_interaction(&mut self, dialog: InteractionDialog) -> VlcResult<()> {
        let args = IntfDialogArgs {
            dialog: Some(dialog),
            intf_state: Some(Arc::clone(self.base.get_intf())),
            ..IntfDialogArgs::default()
        };
        self.dispatch_simple(IntfDialogId::Interaction, 0, Some(args))
    }

    /// Send hotkeys (key accelerators) (`sendKey(int key)`).
    pub fn send_key(&mut self, key: i32) -> VlcResult<()> {
        self.dispatch_simple(IntfDialogId::SendKey, key, None)
    }

    /// Show a generic open/save dialog initialized with the given parameters (`showFileGeneric`).
    pub(crate) fn show_file_generic(
        &mut self,
        title: &str,
        extensions: &str,
        callback: Option<DlgCallback>,
        flags: DialogFlags,
    ) -> VlcResult<()> {
        let args = IntfDialogArgs {
            title: title.to_string(),
            extensions: extensions.to_string(),
            results: Vec::new(),
            save: flags.is_save(),
            multiple: flags.is_multiple(),
            dialog: None,
            callback,
            intf_state: Some(Arc::clone(self.base.get_intf())),
        };
        self.dispatch_simple(IntfDialogId::FileGeneric, 0, Some(args))
    }

    fn dispatch_simple(
        &mut self,
        dialog_id: IntfDialogId,
        arg: i32,
        args: Option<IntfDialogArgs>,
    ) -> VlcResult<()> {
        match self.provider.as_mut() {
            Some(provider) => provider.show_dialog(dialog_id, arg, args),
            None => Err(VlcError::NoObj),
        }
    }

    /// Callback for the Change Skin dialog (`showChangeSkinCB`).
    pub fn show_change_skin_cb(arg: &mut IntfDialogArgs) {
        let Some(state_arc) = arg.intf_state.as_ref() else {
            return;
        };
        let Ok(mut state) = state_arc.lock() else {
            return;
        };

        if let Some(first) = arg.results.first() {
            if !first.is_empty() {
                if let Some(path) = uri_to_local_path(first) {
                    state.push_command(SkinAsyncCommand::ChangeSkin(path));
                }
            }
        } else if !state.has_theme {
            // If no theme is already loaded, it's time to quit.
            state.push_command(SkinAsyncCommand::Quit);
        }
    }

    /// Callback for the Load Playlist dialog (`showPlaylistLoadCB`).
    pub fn show_playlist_load_cb(arg: &mut IntfDialogArgs) {
        let Some(state_arc) = arg.intf_state.as_ref() else {
            return;
        };
        let Ok(mut state) = state_arc.lock() else {
            return;
        };

        if let Some(first) = arg.results.first() {
            if !first.is_empty() {
                state.push_command(SkinAsyncCommand::PlaylistLoad(first.clone()));
            }
        }
    }

    /// Callback for the Save Playlist dialog (`showPlaylistSaveCB`).
    pub fn show_playlist_save_cb(arg: &mut IntfDialogArgs) {
        let Some(state_arc) = arg.intf_state.as_ref() else {
            return;
        };
        let Ok(mut state) = state_arc.lock() else {
            return;
        };

        if let Some(first) = arg.results.first() {
            if !first.is_empty() {
                state.push_command(SkinAsyncCommand::PlaylistSave(first.clone()));
            }
        }
    }
}

impl Drop for Dialogs {
    fn drop(&mut self) {
        self.popup_cb_registered = false;
        self.module_loaded = false;
        self.provider = None;
    }
}

/// Pure-Rust equivalent of `vlc_uri2path` for local `file://` URIs and filesystem paths.
fn uri_to_local_path(uri: &str) -> Option<String> {
    if uri.is_empty() {
        return None;
    }
    if let Some(rest) = uri.strip_prefix("file://") {
        let path_part = if let Some(stripped) = rest.strip_prefix("localhost/") {
            format!("/{stripped}")
        } else if rest.starts_with('/') {
            rest.to_string()
        } else {
            return None;
        };
        let decoded = percent_decode(&path_part)?;
        // Handle Windows drive URI form `/C:/path` -> `C:/path`.
        let bytes = decoded.as_bytes();
        if bytes.len() >= 3
            && bytes[0] == b'/'
            && bytes[1].is_ascii_alphabetic()
            && bytes[2] == b':'
        {
            Some(decoded[1..].to_string())
        } else {
            Some(decoded)
        }
    } else if uri.contains("://") {
        None
    } else {
        Some(uri.to_string())
    }
}

fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = hex_val(bytes[i + 1])?;
            let lo = hex_val(bytes[i + 2])?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, Default)]
    struct MockProvider {
        calls: Arc<Mutex<Vec<(IntfDialogId, i32, Option<IntfDialogArgs>)>>>,
    }

    impl DialogsProvider for MockProvider {
        fn module_name(&self) -> &str {
            "mock_dialogs_provider"
        }

        fn show_dialog(
            &mut self,
            dialog_id: IntfDialogId,
            arg: i32,
            args: Option<IntfDialogArgs>,
        ) -> VlcResult<()> {
            self.calls.lock().unwrap().push((dialog_id, arg, args));
            Ok(())
        }
    }

    #[test]
    fn flags_and_dialog_ids_match_upstream_constants() {
        let open_multi = DialogFlags::K_OPEN | DialogFlags::K_MULTIPLE;
        assert_eq!(DialogFlags::K_OPEN.bits(), 0x01);
        assert_eq!(DialogFlags::K_SAVE.bits(), 0x02);
        assert_eq!(DialogFlags::K_MULTIPLE.bits(), 0x04);
        assert_eq!(open_multi.bits(), 0x05);
        assert!(open_multi.is_open());
        assert!(!open_multi.is_save());
        assert!(open_multi.is_multiple());

        assert_eq!(IntfDialogId::PopupMenu.as_i32(), 20);
        assert_eq!(IntfDialogId::FileGeneric.as_i32(), 30);
        assert_eq!(IntfDialogId::Interaction.as_i32(), 50);
        assert_eq!(IntfDialogId::SendKey.as_i32(), 51);
        assert_eq!(IntfDialogId::from_raw(30), Some(IntfDialogId::FileGeneric));
        assert_eq!(IntfDialogId::from_raw(999), None);
    }

    #[test]
    fn singleton_lifecycle_and_fail_on_missing_provider() {
        let state = Arc::new(Mutex::new(SkinIntfState::default()));
        let mut slot: Option<Dialogs> = None;

        // Failed provider initialization leaves singleton unpopulated.
        let failed = Dialogs::instance(&mut slot, Arc::clone(&state), || {
            Err(VlcError::NotFound("no dialogs provider".to_string()))
        });
        assert!(failed.is_none());
        assert!(slot.is_none());

        // Successful initialization populates singleton and registers popup callback.
        let created = Dialogs::instance(&mut slot, Arc::clone(&state), || {
            Ok(Box::new(MockProvider::default()))
        })
        .expect("provider should initialize");
        assert!(created.is_initialized());
        assert!(created.has_popup_callback());
        assert_eq!(
            created.provider().map(|p| p.module_name()),
            Some("mock_dialogs_provider")
        );

        Dialogs::destroy(&mut slot);
        assert!(slot.is_none());
    }

    #[test]
    fn dispatch_dialogs_and_callbacks_enqueue_expected_commands() {
        let state = Arc::new(Mutex::new(SkinIntfState {
            has_theme: false,
            popup_menu_visible: false,
            command_queue: Vec::new(),
        }));
        let recorded = Arc::new(Mutex::new(Vec::new()));
        let recorded_clone = Arc::clone(&recorded);
        let mut dialogs = Dialogs::new(Arc::clone(&state), move || {
            Ok(Box::new(MockProvider {
                calls: recorded_clone,
            }))
        })
        .expect("dialogs init");

        dialogs.show_change_skin().expect("show_change_skin");
        dialogs.show_playlist_load().expect("show_playlist_load");
        dialogs.show_playlist_save().expect("show_playlist_save");
        dialogs.show_file_simple(true).expect("show_file_simple");
        dialogs
            .handle_popup_menu_var(&VlcValue::Bool(false), &VlcValue::Bool(true))
            .expect("popup var");
        dialogs.send_key(0x41).expect("send_key");

        assert!(state.lock().unwrap().popup_menu_visible);
        {
            let calls = recorded.lock().unwrap();
            assert_eq!(calls.len(), 6);
            assert_eq!(calls[0].0, IntfDialogId::FileGeneric);
            assert!(!calls[0].2.as_ref().unwrap().save);
            assert_eq!(calls[2].0, IntfDialogId::FileGeneric);
            assert!(calls[2].2.as_ref().unwrap().save);
            assert_eq!(calls[3].0, IntfDialogId::FileSimple);
            assert_eq!(calls[3].1, 1);
            assert_eq!(calls[4].0, IntfDialogId::PopupMenu);
            assert_eq!(calls[4].1, 1);
            assert_eq!(calls[5].0, IntfDialogId::SendKey);
            assert_eq!(calls[5].1, 0x41);
        }

        // Simulate empty skin dialog cancel when no theme is loaded -> Quit command.
        let mut cancel_args = IntfDialogArgs {
            intf_state: Some(Arc::clone(&state)),
            callback: Some(Dialogs::show_change_skin_cb),
            ..IntfDialogArgs::default()
        };
        cancel_args.invoke_callback();

        // Simulate selecting a skin URI and playlist paths.
        let mut skin_args = IntfDialogArgs {
            results: vec!["file:///tmp/my%20skin.vlt".to_string()],
            intf_state: Some(Arc::clone(&state)),
            callback: Some(Dialogs::show_change_skin_cb),
            ..IntfDialogArgs::default()
        };
        skin_args.invoke_callback();

        let mut load_args = IntfDialogArgs {
            results: vec!["/media/list.m3u".to_string()],
            intf_state: Some(Arc::clone(&state)),
            callback: Some(Dialogs::show_playlist_load_cb),
            ..IntfDialogArgs::default()
        };
        load_args.invoke_callback();

        let mut save_args = IntfDialogArgs {
            results: vec!["/media/out.xspf".to_string()],
            intf_state: Some(Arc::clone(&state)),
            callback: Some(Dialogs::show_playlist_save_cb),
            ..IntfDialogArgs::default()
        };
        save_args.invoke_callback();

        let cmds = state.lock().unwrap().drain_commands();
        assert_eq!(
            cmds,
            vec![
                SkinAsyncCommand::Quit,
                SkinAsyncCommand::ChangeSkin("/tmp/my skin.vlt".to_string()),
                SkinAsyncCommand::PlaylistLoad("/media/list.m3u".to_string()),
                SkinAsyncCommand::PlaylistSave("/media/out.xspf".to_string()),
            ]
        );
    }

    #[test]
    fn bad_popup_var_type_returns_bad_var_and_windows_file_uri_decodes() {
        let state = Arc::new(Mutex::new(SkinIntfState::default()));
        let mut dialogs = Dialogs::new(Arc::clone(&state), || Ok(Box::new(MockProvider::default())))
            .expect("dialogs init");

        let err = dialogs
            .handle_popup_menu_var(&VlcValue::Void, &VlcValue::String("invalid".to_string()))
            .unwrap_err();
        assert_eq!(err, VlcError::BadVar);

        assert_eq!(
            uri_to_local_path("file:///C:/Skins/default.vlt").as_deref(),
            Some("C:/Skins/default.vlt")
        );
        assert_eq!(uri_to_local_path("https://example.com/skin.vlt"), None);
    }
}
