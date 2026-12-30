//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/dialogs.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/src/dialogs.cpp` (and `dialogs.hpp` / `vlc_interface.h`)
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (skins2) / LGPL-2.1-or-later (interface definitions)

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Capability string requested from `module_need` for the skins2 dialogs provider.
pub const DIALOGS_PROVIDER_CAPABILITY: &str = "dialogs provider";

/// Interface variable name watched for popup-menu toggle requests.
pub const INTF_POPUPMENU_VAR: &str = "intf-popupmenu";

/// Playlist file extension filter list matching `EXTENSIONS_PLAYLIST` in `vlc_interface.h`.
pub const EXTENSIONS_PLAYLIST: &str = "*.asx;*.b4s;*.cue;*.ifo;*.m3u;*.m3u8;*.pls;*.ram;*.rar;*.sdp;*.vlc;*.xspf;*.wax;*.wpl;*.wvx;*.zip;*.conf";

/// Flags for `Dialogs::show_file_generic` (`Dialogs::flags_t` in `dialogs.hpp`).
pub mod dialog_flags {
    pub const OPEN: u32 = 0x01;
    pub const SAVE: u32 = 0x02;
    pub const MULTIPLE: u32 = 0x04;
}

/// Interface dialog identifiers matching `enum vlc_intf_dialog` in `vlc_interface.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum VlcIntfDialog {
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

impl VlcIntfDialog {
    /// Converts a raw `i32` dialog ID back into [`VlcIntfDialog`], if known.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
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
}

/// Asynchronous skin command pushed by dialog callbacks onto `AsyncQueue`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SkinCommand {
    /// `CmdChangeSkin(pIntf, psz_path)`
    ChangeSkin { path: String },
    /// `CmdQuit(pIntf)`
    Quit,
    /// `CmdPlaylistLoad(pIntf, psz_results[0])`
    PlaylistLoad { file: String },
    /// `CmdPlaylistSave(pIntf, psz_results[0])`
    PlaylistSave { file: String },
}

/// Asynchronous command queue (`AsyncQueue` in `skins2/commands/async_queue.hpp`).
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct AsyncQueue {
    commands: VecDeque<SkinCommand>,
}

impl AsyncQueue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, cmd: SkinCommand) {
        self.commands.push_back(cmd);
    }

    pub fn pop(&mut self) -> Option<SkinCommand> {
        self.commands.pop_front()
    }

    pub fn len(&self) -> usize {
        self.commands.len()
    }

    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    pub fn drain_all(&mut self) -> Vec<SkinCommand> {
        self.commands.drain(..).collect()
    }
}

/// User interaction dialog descriptor (`interaction_dialog_t` in `vlc_interface.h`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct InteractionDialog {
    pub dialog_type: i32,
    pub title: String,
    pub description: String,
    pub default_button: String,
    pub alternate_button: String,
    pub other_button: String,
    pub returned: Option<String>,
    pub time_to_go: i32,
    pub cancelled: bool,
    pub status: i32,
    pub action: i32,
    pub flags: i32,
    pub return_code: i32,
}

/// Callback signature matching `Dialogs::DlgCallback` (`void (*)(intf_dialog_args_t *)`).
pub type DlgCallback = fn(&mut SkinIntf, &IntfDialogArgs);

/// Arguments passed to a dialogs provider (`intf_dialog_args_t` in `vlc_interface.h`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct IntfDialogArgs {
    /// Owning interface identifier (`p_intf` / `p_arg`).
    pub intf_id: u64,
    pub title: String,
    pub results: Vec<String>,
    pub callback: Option<DlgCallback>,
    pub extensions: String,
    pub save: bool,
    pub multiple: bool,
    pub interaction: Option<InteractionDialog>,
}

/// Handle representing a loaded `"dialogs provider"` module (`module_t *`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DialogProviderModule {
    pub name: String,
    pub capability: String,
}

/// Trait implemented by a `"dialogs provider"` module (`intf_thread_t::pf_show_dialog`).
pub trait DialogsProvider: Send {
    /// Displays or dispatches the dialog identified by `dialog_id`.
    fn show_dialog(&mut self, dialog_id: i32, arg_int: i32, args: Option<IntfDialogArgs>);

    /// Optional diagnostic name of the loaded provider.
    fn provider_name(&self) -> &str {
        "dialogs provider"
    }
}

/// Factory closure/trait used to instantiate a dialogs provider during `Dialogs::init`.
pub type DialogsProviderFactory =
    Arc<dyn Fn(&str) -> Option<(DialogProviderModule, Box<dyn DialogsProvider>)> + Send + Sync>;

/// Callback type matching `vlc_callback_t` for `PopupMenuCB`.
pub type PopupMenuVarCallback =
    fn(u64, &str, &VlcValue, &VlcValue, &mut Dialogs) -> VlcResult<()>;

#[derive(Debug, Clone)]
struct RegisteredVarCallback {
    token: u64,
    var_name: String,
    callback: PopupMenuVarCallback,
}

/// Thread-safe variable callback registry mimicking `var_AddCallback` / `var_DelCallback`.
#[derive(Debug, Default)]
pub struct VarCallbackRegistry {
    next_token: u64,
    entries: Vec<RegisteredVarCallback>,
}

impl VarCallbackRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, var_name: &str, callback: PopupMenuVarCallback) -> u64 {
        self.next_token += 1;
        let token = self.next_token;
        self.entries.push(RegisteredVarCallback {
            token,
            var_name: var_name.to_owned(),
            callback,
        });
        token
    }

    pub fn remove(&mut self, var_name: &str, token: u64) -> bool {
        let before = self.entries.len();
        self.entries
            .retain(|entry| !(entry.var_name == var_name && entry.token == token));
        self.entries.len() != before
    }

    pub fn count_for(&self, var_name: &str) -> usize {
        self.entries.iter().filter(|e| e.var_name == var_name).count()
    }

    fn callbacks_for(&self, var_name: &str) -> Vec<PopupMenuVarCallback> {
        self.entries
            .iter()
            .filter(|e| e.var_name == var_name)
            .map(|e| e.callback)
            .collect()
    }
}

/// Pure-Rust representation of `intf_thread_t` + `intf_sys_t` for `skins2` dialogs.
pub struct SkinIntf {
    pub id: u64,
    /// Mirrors `pIntf->p_sys->p_theme != nullptr`.
    pub has_theme: bool,
    /// Mirrors `AsyncQueue::instance(pIntf)`.
    pub queue: AsyncQueue,
    /// Mirrors `pIntf->p_sys->p_dialogs`.
    pub dialogs: Option<Dialogs>,
    /// Variable callback table on `vlc_object_instance(pIntf)`.
    pub var_callbacks: Arc<Mutex<VarCallbackRegistry>>,
    /// Module loader hook for `module_need(..., "dialogs provider", ...)`.
    provider_factory: Option<DialogsProviderFactory>,
}

impl SkinIntf {
    /// Creates a new `SkinIntf` without a dialogs provider factory.
    pub fn new(id: u64) -> Self {
        Self {
            id,
            has_theme: false,
            queue: AsyncQueue::new(),
            dialogs: None,
            var_callbacks: Arc::new(Mutex::new(VarCallbackRegistry::new())),
            provider_factory: None,
        }
    }

    /// Creates a new `SkinIntf` wired to a dialogs provider factory.
    pub fn with_provider_factory(id: u64, factory: DialogsProviderFactory) -> Self {
        let mut intf = Self::new(id);
        intf.provider_factory = Some(factory);
        intf
    }

    /// Sets or clears the dialogs provider factory.
    pub fn set_provider_factory(&mut self, factory: Option<DialogsProviderFactory>) {
        self.provider_factory = factory;
    }

    /// Mirrors `var_AddCallback` for `"intf-popupmenu"` callbacks.
    pub fn var_add_callback(&self, var_name: &str, cb: PopupMenuVarCallback) -> VlcResult<u64> {
        let mut guard = self
            .var_callbacks
            .lock()
            .map_err(|_| VlcError::Generic("var callback lock poisoned".to_owned()))?;
        Ok(guard.add(var_name, cb))
    }

    /// Mirrors `var_DelCallback`.
    pub fn var_del_callback(&self, var_name: &str, token: u64) -> bool {
        if let Ok(mut guard) = self.var_callbacks.lock() {
            guard.remove(var_name, token)
        } else {
            false
        }
    }

    /// Triggers registered callbacks for `var_name` on the active `Dialogs` singleton.
    pub fn trigger_var_callbacks(
        &mut self,
        var_name: &str,
        old_val: &VlcValue,
        new_val: &VlcValue,
    ) -> VlcResult<usize> {
        let callbacks = {
            let guard = self
                .var_callbacks
                .lock()
                .map_err(|_| VlcError::Generic("var callback lock poisoned".to_owned()))?;
            guard.callbacks_for(var_name)
        };

        let Some(dialogs) = self.dialogs.as_mut() else {
            return Ok(0);
        };

        let mut invoked = 0;
        for cb in callbacks {
            cb(self.id, var_name, old_val, new_val, dialogs)?;
            invoked += 1;
        }
        Ok(invoked)
    }

    /// Returns the number of registered callbacks for `var_name`.
    pub fn callback_count(&self, var_name: &str) -> usize {
        self.var_callbacks
            .lock()
            .map(|guard| guard.count_for(var_name))
            .unwrap_or(0)
    }
}

/// Callback called when the `"intf-popupmenu"` variable changes (`PopupMenuCB` in `dialogs.cpp`).
pub fn popup_menu_cb(
    _object_id: u64,
    _var_name: &str,
    _old_val: &VlcValue,
    new_val: &VlcValue,
    dialogs: &mut Dialogs,
) -> VlcResult<()> {
    let show = match new_val {
        VlcValue::Bool(b) => *b,
        VlcValue::Int(i) => *i != 0,
        _ => false,
    };
    dialogs.show_popup_menu(show, VlcIntfDialog::PopupMenu as i32);
    Ok(())
}

/// Dialogs provider wrapper for `skins2` (`class Dialogs: public SkinObject`).
pub struct Dialogs {
    intf_id: u64,
    provider: Option<Box<dyn DialogsProvider>>,
    module: Option<DialogProviderModule>,
    var_callbacks: Option<Arc<Mutex<VarCallbackRegistry>>>,
    popup_callback_token: Option<u64>,
}

impl Dialogs {
    /// Private constructor equivalent (`Dialogs::Dialogs(intf_thread_t *pIntf)`).
    fn new(intf_id: u64) -> Self {
        Self {
            intf_id,
            provider: None,
            module: None,
            var_callbacks: None,
            popup_callback_token: None,
        }
    }

    /// Returns the owning interface identifier (`SkinObject::getIntf()`).
    pub const fn intf_id(&self) -> u64 {
        self.intf_id
    }

    /// Returns a reference to the loaded dialogs provider, if initialized.
    pub fn provider(&self) -> Option<&dyn DialogsProvider> {
        self.provider.as_deref()
    }

    /// Returns a mutable reference to the loaded dialogs provider, if initialized.
    pub fn provider_mut(&mut self) -> Option<&mut (dyn DialogsProvider + 'static)> {
        match self.provider.as_deref_mut() {
            Some(p) => Some(p),
            None => None,
        }
    }

    /// Returns metadata for the loaded provider module, if initialized.
    pub fn module_info(&self) -> Option<&DialogProviderModule> {
        self.module.as_ref()
    }

    /// Returns `true` when both provider and module are active.
    pub fn is_initialized(&self) -> bool {
        self.provider.is_some() && self.module.is_some()
    }

    /// Gets or initializes the `Dialogs` singleton on `intf` (`Dialogs::instance`).
    ///
    /// Returns `None` if initialization fails (matching C++ returning `NULL`).
    pub fn instance(intf: &mut SkinIntf) -> Option<&mut Self> {
        if intf.dialogs.is_none() {
            let mut dialogs = Self::new(intf.id);
            if dialogs.init(intf) {
                intf.dialogs = Some(dialogs);
            }
        }
        intf.dialogs.as_mut()
    }

    /// Destroys the `Dialogs` singleton on `intf` (`Dialogs::destroy`).
    pub fn destroy(intf: &mut SkinIntf) {
        intf.dialogs = None;
    }

    /// Initializes the dialogs provider module and registers `"intf-popupmenu"` (`Dialogs::init`).
    pub fn init(&mut self, intf: &SkinIntf) -> bool {
        let Some(factory) = intf.provider_factory.as_ref() else {
            return false;
        };

        let Some((module, provider)) = factory(DIALOGS_PROVIDER_CAPABILITY) else {
            self.provider = None;
            self.module = None;
            return false;
        };

        self.module = Some(module);
        self.provider = Some(provider);
        self.var_callbacks = Some(Arc::clone(&intf.var_callbacks));

        match intf.var_add_callback(INTF_POPUPMENU_VAR, popup_menu_cb) {
            Ok(token) => {
                self.popup_callback_token = Some(token);
                true
            }
            Err(_) => {
                self.provider = None;
                self.module = None;
                self.var_callbacks = None;
                false
            }
        }
    }

    /// Callback called when a new skin is chosen (`Dialogs::showChangeSkinCB`).
    pub fn show_change_skin_cb(intf: &mut SkinIntf, arg: &IntfDialogArgs) {
        if !arg.results.is_empty() {
            if let Some(uri) = arg.results.first().filter(|s| !s.is_empty()) {
                if let Some(path) = vlc_uri2path(uri) {
                    intf.queue.push(SkinCommand::ChangeSkin { path });
                }
            }
        } else if !intf.has_theme {
            // If no theme is already loaded, it's time to quit!
            intf.queue.push(SkinCommand::Quit);
        }
    }

    /// Callback called when a playlist file is chosen to load (`Dialogs::showPlaylistLoadCB`).
    pub fn show_playlist_load_cb(intf: &mut SkinIntf, arg: &IntfDialogArgs) {
        if let Some(file) = arg.results.first().filter(|s| !s.is_empty()) {
            intf.queue
                .push(SkinCommand::PlaylistLoad { file: file.clone() });
        }
    }

    /// Callback called when a playlist file is chosen to save (`Dialogs::showPlaylistSaveCB`).
    pub fn show_playlist_save_cb(intf: &mut SkinIntf, arg: &IntfDialogArgs) {
        if let Some(file) = arg.results.first().filter(|s| !s.is_empty()) {
            intf.queue
                .push(SkinCommand::PlaylistSave { file: file.clone() });
        }
    }

    /// Shows a generic open/save file dialog (`Dialogs::showFileGeneric`).
    pub fn show_file_generic(
        &mut self,
        title: &str,
        extensions: &str,
        callback: DlgCallback,
        flags: u32,
    ) {
        if let Some(provider) = self.provider.as_deref_mut() {
            let arg = IntfDialogArgs {
                intf_id: self.intf_id,
                title: title.to_owned(),
                results: Vec::new(),
                callback: Some(callback),
                extensions: extensions.to_owned(),
                save: (flags & dialog_flags::SAVE) != 0,
                multiple: (flags & dialog_flags::MULTIPLE) != 0,
                interaction: None,
            };
            provider.show_dialog(VlcIntfDialog::FileGeneric as i32, 0, Some(arg));
        }
    }

    /// Shows the Change Skin dialog (`Dialogs::showChangeSkin`).
    pub fn show_change_skin(&mut self) {
        self.show_file_generic(
            "Open a skin file",
            "Skin files |*.vlt;*.wsz;*.xml",
            Self::show_change_skin_cb,
            dialog_flags::OPEN,
        );
    }

    /// Shows the Load Playlist dialog (`Dialogs::showPlaylistLoad`).
    pub fn show_playlist_load(&mut self) {
        let file_types = format!("Playlist Files |{EXTENSIONS_PLAYLIST}|All Files |*");
        self.show_file_generic(
            "Open playlist",
            &file_types,
            Self::show_playlist_load_cb,
            dialog_flags::OPEN,
        );
    }

    /// Shows the Save Playlist dialog (`Dialogs::showPlaylistSave`).
    pub fn show_playlist_save(&mut self) {
        self.show_file_generic(
            "Save playlist",
            "XSPF playlist |*.xspf|M3U file |*.m3u|HTML playlist |*.html",
            Self::show_playlist_save_cb,
            dialog_flags::SAVE,
        );
    }

    /// Shows the Playlist dialog (`Dialogs::showPlaylist`).
    pub fn show_playlist(&mut self) {
        self.dispatch_simple(VlcIntfDialog::Playlist as i32, 0);
    }

    /// Shows the Quick Open File dialog (`Dialogs::showFileSimple`).
    pub fn show_file_simple(&mut self, play: bool) {
        self.dispatch_simple(VlcIntfDialog::FileSimple as i32, i32::from(play));
    }

    /// Shows the Open File dialog (`Dialogs::showFile`).
    pub fn show_file(&mut self, play: bool) {
        self.dispatch_simple(VlcIntfDialog::File as i32, i32::from(play));
    }

    /// Shows the Open Directory dialog (`Dialogs::showDirectory`).
    pub fn show_directory(&mut self, play: bool) {
        self.dispatch_simple(VlcIntfDialog::Directory as i32, i32::from(play));
    }

    /// Shows the Open Disc dialog (`Dialogs::showDisc`).
    pub fn show_disc(&mut self, play: bool) {
        self.dispatch_simple(VlcIntfDialog::Disc as i32, i32::from(play));
    }

    /// Shows the Open Network Stream dialog (`Dialogs::showNet`).
    pub fn show_net(&mut self, play: bool) {
        self.dispatch_simple(VlcIntfDialog::Net as i32, i32::from(play));
    }

    /// Shows the Messages dialog (`Dialogs::showMessages`).
    pub fn show_messages(&mut self) {
        self.dispatch_simple(VlcIntfDialog::Messages as i32, 0);
    }

    /// Shows the Preferences dialog (`Dialogs::showPrefs`).
    pub fn show_prefs(&mut self) {
        self.dispatch_simple(VlcIntfDialog::Prefs as i32, 0);
    }

    /// Shows the File Info dialog (`Dialogs::showFileInfo`).
    pub fn show_file_info(&mut self) {
        self.dispatch_simple(VlcIntfDialog::FileInfo as i32, 0);
    }

    /// Shows the Streaming Wizard dialog (`Dialogs::showStreamingWizard`).
    pub fn show_streaming_wizard(&mut self) {
        self.dispatch_simple(VlcIntfDialog::Wizard as i32, 0);
    }

    /// Shows a popup menu (`Dialogs::showPopupMenu`).
    pub fn show_popup_menu(&mut self, show: bool, popup_type: i32) {
        self.dispatch_simple(popup_type, i32::from(show));
    }

    /// Shows the default popup menu (`INTF_DIALOG_POPUPMENU`).
    pub fn show_default_popup_menu(&mut self, show: bool) {
        self.show_popup_menu(show, VlcIntfDialog::PopupMenu as i32);
    }

    /// Shows an interaction dialog (`Dialogs::showInteraction`).
    pub fn show_interaction(&mut self, dialog: InteractionDialog) {
        if let Some(provider) = self.provider.as_deref_mut() {
            let arg = IntfDialogArgs {
                intf_id: self.intf_id,
                interaction: Some(dialog),
                ..IntfDialogArgs::default()
            };
            provider.show_dialog(VlcIntfDialog::Interaction as i32, 0, Some(arg));
        }
    }

    /// Sends a hotkey / key accelerator (`Dialogs::sendKey`).
    pub fn send_key(&mut self, key: i32) {
        self.dispatch_simple(VlcIntfDialog::SendKey as i32, key);
    }

    fn dispatch_simple(&mut self, dialog_id: i32, arg_int: i32) {
        if let Some(provider) = self.provider.as_deref_mut() {
            provider.show_dialog(dialog_id, arg_int, None);
        }
    }
}

impl Drop for Dialogs {
    fn drop(&mut self) {
        if self.provider.is_some() && self.module.is_some() {
            if let (Some(token), Some(registry)) =
                (self.popup_callback_token.take(), self.var_callbacks.take())
            {
                if let Ok(mut guard) = registry.lock() {
                    guard.remove(INTF_POPUPMENU_VAR, token);
                }
            }
            self.module = None;
            self.provider = None;
        }
    }
}

/// Decodes percent-encoded URI bytes (`vlc_uri_decode` in `src/text/url.c`).
pub fn vlc_uri_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = hex_digit(bytes[i + 1])?;
            let lo = hex_digit(bytes[i + 2])?;
            let decoded = (hi << 4) | lo;
            if decoded == 0 {
                return None;
            }
            out.push(decoded);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }

    String::from_utf8(out).ok()
}

const fn hex_digit(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Converts a URI to a local filesystem path (`vlc_uri2path` in `src/text/url.c`).
pub fn vlc_uri2path(url: &str) -> Option<String> {
    vlc_uri2path_for_platform(url, cfg!(windows))
}

/// Platform-explicit helper implementing `vlc_uri2path` for both Windows and POSIX rules.
pub fn vlc_uri2path_for_platform(url: &str, windows: bool) -> Option<String> {
    let scheme_sep = url.find("://")?;
    let before_sep = &url[..scheme_sep];
    let scheme_end = before_sep.find('/').unwrap_or(scheme_sep);
    let scheme = &url[..scheme_end];

    let after_sep = &url[scheme_sep + 3..];
    let path_end = after_sep.find(['?', '#']).unwrap_or(after_sep.len());
    let raw_path = &after_sep[..path_end];

    let decoded = vlc_uri_decode(raw_path)?;

    if scheme.eq_ignore_ascii_case("file") {
        if windows {
            if decoded.starts_with(' ') {
                return None;
            }
            let win_path = decoded.replace('/', "\\");
            if let Some(rest) = win_path.strip_prefix('\\') {
                return Some(rest.to_owned());
            }
            if win_path
                .get(..10)
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case("localhost\\"))
            {
                return Some(win_path[10..].to_owned());
            }
            if !win_path.is_empty() {
                return Some(format!("\\\\{win_path}"));
            }
            None
        } else {
            if decoded.starts_with('/') {
                return Some(decoded);
            }
            if decoded
                .get(..10)
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case("localhost/"))
            {
                return Some(decoded[9..].to_owned());
            }
            None
        }
    } else if scheme.eq_ignore_ascii_case("fd") {
        let fd: i64 = decoded.parse().ok()?;
        if fd < 0 || fd > i32::MAX as i64 {
            return None;
        }
        if windows {
            if fd < 2 {
                Some("CON".to_owned())
            } else {
                None
            }
        } else {
            match fd {
                0 => Some("/dev/stdin".to_owned()),
                1 => Some("/dev/stdout".to_owned()),
                2 => Some("/dev/stderr".to_owned()),
                _ => Some(format!("/dev/fd/{fd}")),
            }
        }
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct RecordedCall {
        dialog_id: i32,
        arg_int: i32,
        args: Option<IntfDialogArgs>,
    }

    struct MockProvider {
        calls: Arc<Mutex<Vec<RecordedCall>>>,
    }

    impl DialogsProvider for MockProvider {
        fn show_dialog(&mut self, dialog_id: i32, arg_int: i32, args: Option<IntfDialogArgs>) {
            self.calls.lock().unwrap().push(RecordedCall {
                dialog_id,
                arg_int,
                args,
            });
        }
    }

    fn make_factory(
        calls: Arc<Mutex<Vec<RecordedCall>>>,
        succeed: bool,
    ) -> DialogsProviderFactory {
        Arc::new(move |cap| {
            if !succeed || cap != DIALOGS_PROVIDER_CAPABILITY {
                return None;
            }
            let module = DialogProviderModule {
                name: "qt".to_owned(),
                capability: cap.to_owned(),
            };
            let provider: Box<dyn DialogsProvider> = Box::new(MockProvider {
                calls: Arc::clone(&calls),
            });
            Some((module, provider))
        })
    }

    #[test]
    fn singleton_lifecycle_registers_and_unregisters_popup_callback() {
        let calls = Arc::new(Mutex::new(Vec::new()));

        let mut unavail_intf = SkinIntf::with_provider_factory(1, make_factory(Arc::clone(&calls), false));
        assert!(Dialogs::instance(&mut unavail_intf).is_none());
        assert_eq!(unavail_intf.callback_count(INTF_POPUPMENU_VAR), 0);

        let mut intf = SkinIntf::with_provider_factory(7, make_factory(Arc::clone(&calls), true));
        {
            let dialogs = Dialogs::instance(&mut intf).expect("dialogs should initialize");
            assert!(dialogs.is_initialized());
            assert_eq!(dialogs.intf_id(), 7);
        }
        assert_eq!(intf.callback_count(INTF_POPUPMENU_VAR), 1);

        let invoked = intf
            .trigger_var_callbacks(INTF_POPUPMENU_VAR, &VlcValue::Bool(false), &VlcValue::Bool(true))
            .expect("callback should succeed");
        assert_eq!(invoked, 1);

        {
            let recorded = calls.lock().unwrap();
            assert_eq!(recorded.len(), 1);
            assert_eq!(recorded[0].dialog_id, VlcIntfDialog::PopupMenu as i32);
            assert_eq!(recorded[0].arg_int, 1);
        }

        Dialogs::destroy(&mut intf);
        assert!(intf.dialogs.is_none());
        assert_eq!(intf.callback_count(INTF_POPUPMENU_VAR), 0);
    }

    #[test]
    fn show_dialogs_and_file_generic_dispatch_expected_arguments() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let mut intf = SkinIntf::with_provider_factory(42, make_factory(Arc::clone(&calls), true));
        let dialogs = Dialogs::instance(&mut intf).unwrap();

        dialogs.show_change_skin();
        dialogs.show_playlist_load();
        dialogs.show_playlist_save();
        dialogs.show_file(true);
        dialogs.show_directory(false);
        dialogs.send_key(123);
        dialogs.show_interaction(InteractionDialog {
            title: "Auth".to_owned(),
            ..InteractionDialog::default()
        });

        let recorded = calls.lock().unwrap();
        assert_eq!(recorded.len(), 7);

        assert_eq!(recorded[0].dialog_id, VlcIntfDialog::FileGeneric as i32);
        let skin_args = recorded[0].args.as_ref().unwrap();
        assert_eq!(skin_args.title, "Open a skin file");
        assert_eq!(skin_args.extensions, "Skin files |*.vlt;*.wsz;*.xml");
        assert!(!skin_args.save);
        assert!(!skin_args.multiple);
        assert_eq!(skin_args.intf_id, 42);

        let pl_load_args = recorded[1].args.as_ref().unwrap();
        assert!(pl_load_args.extensions.contains(EXTENSIONS_PLAYLIST));
        assert!(!pl_load_args.save);

        let pl_save_args = recorded[2].args.as_ref().unwrap();
        assert!(pl_save_args.save);

        assert_eq!(recorded[3].dialog_id, VlcIntfDialog::File as i32);
        assert_eq!(recorded[3].arg_int, 1);

        assert_eq!(recorded[4].dialog_id, VlcIntfDialog::Directory as i32);
        assert_eq!(recorded[4].arg_int, 0);

        assert_eq!(recorded[5].dialog_id, VlcIntfDialog::SendKey as i32);
        assert_eq!(recorded[5].arg_int, 123);

        assert_eq!(recorded[6].dialog_id, VlcIntfDialog::Interaction as i32);
        assert_eq!(
            recorded[6]
                .args
                .as_ref()
                .and_then(|a| a.interaction.as_ref())
                .map(|d| d.title.as_str()),
            Some("Auth")
        );
    }

    #[test]
    fn dialog_callbacks_push_commands_and_quit_when_no_theme_loaded() {
        let mut intf = SkinIntf::new(1);

        // Cancelled change-skin with no theme loaded -> CmdQuit.
        Dialogs::show_change_skin_cb(&mut intf, &IntfDialogArgs::default());
        assert_eq!(intf.queue.pop(), Some(SkinCommand::Quit));

        // Cancelled change-skin when a theme IS loaded -> no quit command.
        intf.has_theme = true;
        Dialogs::show_change_skin_cb(&mut intf, &IntfDialogArgs::default());
        assert!(intf.queue.is_empty());

        // Valid skin URI -> CmdChangeSkin with decoded path.
        let uri = if cfg!(windows) {
            "file:///C:/skins/my%20skin.vlt"
        } else {
            "file:///tmp/skins/my%20skin.vlt"
        };
        let expected_path = if cfg!(windows) {
            r"C:\skins\my skin.vlt"
        } else {
            "/tmp/skins/my skin.vlt"
        };
        Dialogs::show_change_skin_cb(
            &mut intf,
            &IntfDialogArgs {
                results: vec![uri.to_owned()],
                ..IntfDialogArgs::default()
            },
        );
        assert_eq!(
            intf.queue.pop(),
            Some(SkinCommand::ChangeSkin {
                path: expected_path.to_owned()
            })
        );

        // Playlist load & save callbacks.
        Dialogs::show_playlist_load_cb(
            &mut intf,
            &IntfDialogArgs {
                results: vec!["list.xspf".to_owned()],
                ..IntfDialogArgs::default()
            },
        );
        Dialogs::show_playlist_save_cb(
            &mut intf,
            &IntfDialogArgs {
                results: vec!["out.m3u".to_owned()],
                ..IntfDialogArgs::default()
            },
        );
        assert_eq!(
            intf.queue.drain_all(),
            vec![
                SkinCommand::PlaylistLoad {
                    file: "list.xspf".to_owned()
                },
                SkinCommand::PlaylistSave {
                    file: "out.m3u".to_owned()
                },
            ]
        );
    }

    #[test]
    fn uri_to_path_handles_windows_posix_and_invalid_inputs() {
        assert_eq!(
            vlc_uri2path_for_platform("file:///C:/Program%20Files/VLC/skin.vlt?x=1#frag", true),
            Some(r"C:\Program Files\VLC\skin.vlt".to_owned())
        );
        assert_eq!(
            vlc_uri2path_for_platform("file://localhost/D:/skin.wsz", true),
            Some(r"D:\skin.wsz".to_owned())
        );
        assert_eq!(
            vlc_uri2path_for_platform("file://server/share/skin.xml", true),
            Some(r"\\server\share\skin.xml".to_owned())
        );
        assert_eq!(
            vlc_uri2path_for_platform("file:///usr/share/vlc/skins2/default.vlt", false),
            Some("/usr/share/vlc/skins2/default.vlt".to_owned())
        );
        assert_eq!(
            vlc_uri2path_for_platform("http://example.com/skin.vlt", false),
            None
        );
        assert_eq!(vlc_uri2path_for_platform("file:///bad%ZZ", false), None);
    }
}
