//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_dialogs.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/commands/cmd_dialogs.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later (compatible with upstream VLC skins2 module licensing)

use std::fmt;
use std::sync::{Arc, Mutex};

#[allow(unused_imports)]
use crate::prelude::*;

/// Interface dialog ID for the main popup menu (`INTF_DIALOG_POPUPMENU` in `<vlc_interface.h>`).
pub const INTF_DIALOG_POPUPMENU: i32 = 20;
/// Interface dialog ID for the audio popup menu (`INTF_DIALOG_AUDIOPOPUPMENU` in `<vlc_interface.h>`).
pub const INTF_DIALOG_AUDIOPOPUPMENU: i32 = 21;
/// Interface dialog ID for the video popup menu (`INTF_DIALOG_VIDEOPOPUPMENU` in `<vlc_interface.h>`).
pub const INTF_DIALOG_VIDEOPOPUPMENU: i32 = 22;
/// Interface dialog ID for the miscellaneous popup menu (`INTF_DIALOG_MISCPOPUPMENU` in `<vlc_interface.h>`).
pub const INTF_DIALOG_MISCPOPUPMENU: i32 = 23;

/// Strongly-typed popup menu identifier matching the `INTF_DIALOG_*POPUPMENU` constants.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum PopupMenuKind {
    PopupMenu = INTF_DIALOG_POPUPMENU,
    AudioPopupMenu = INTF_DIALOG_AUDIOPOPUPMENU,
    VideoPopupMenu = INTF_DIALOG_VIDEOPOPUPMENU,
    MiscPopupMenu = INTF_DIALOG_MISCPOPUPMENU,
}

impl PopupMenuKind {
    /// Convert a raw `vlc_intf_dialog` popup menu ID into [`PopupMenuKind`].
    pub fn from_raw(raw: i32) -> VlcResult<Self> {
        match raw {
            INTF_DIALOG_POPUPMENU => Ok(Self::PopupMenu),
            INTF_DIALOG_AUDIOPOPUPMENU => Ok(Self::AudioPopupMenu),
            INTF_DIALOG_VIDEOPOPUPMENU => Ok(Self::VideoPopupMenu),
            INTF_DIALOG_MISCPOPUPMENU => Ok(Self::MiscPopupMenu),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown popup menu dialog id: {raw}"
            ))),
        }
    }

    /// Return the underlying `vlc_intf_dialog` integer constant.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }
}

/// Dialog provider interface corresponding to `Dialogs` in `modules/gui/skins2/src/dialogs.hpp`.
pub trait Dialogs: Send {
    /// Show the Change Skin dialog.
    fn show_change_skin(&mut self);
    /// Show the Quick Open File dialog (`play == false` only enqueues).
    fn show_file_simple(&mut self, play: bool);
    /// Show the Open File dialog (`play == false` only enqueues).
    fn show_file(&mut self, play: bool);
    /// Show the Open Disc dialog (`play == false` only enqueues).
    fn show_disc(&mut self, play: bool);
    /// Show the Open Network Stream dialog (`play == false` only enqueues).
    fn show_net(&mut self, play: bool);
    /// Show the Messages dialog.
    fn show_messages(&mut self);
    /// Show the Preferences dialog.
    fn show_prefs(&mut self);
    /// Show the FileInfo dialog.
    fn show_file_info(&mut self);
    /// Show the Load Playlist dialog.
    fn show_playlist_load(&mut self);
    /// Show the Save Playlist dialog.
    fn show_playlist_save(&mut self);
    /// Show the Open Directory dialog (`play == false` only enqueues).
    fn show_directory(&mut self, play: bool);
    /// Show the Streaming Wizard dialog.
    fn show_streaming_wizard(&mut self);
    /// Show the Playlist window/dialog.
    fn show_playlist(&mut self);
    /// Show or hide a popup menu (`popup_type` is one of `INTF_DIALOG_*POPUPMENU`).
    fn show_popup_menu(&mut self, show: bool, popup_type: i32);
}

/// Safe interface context handle mirroring `intf_thread_t*` with an attached `Dialogs` singleton.
#[derive(Clone, Default)]
pub struct IntfThread {
    dialogs: Arc<Mutex<Option<Box<dyn Dialogs>>>>,
}

impl IntfThread {
    /// Create an interface context with no `Dialogs` instance attached.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create an interface context with an initial [`Dialogs`] provider.
    pub fn with_dialogs<D: Dialogs + 'static>(dialogs: D) -> Self {
        Self {
            dialogs: Arc::new(Mutex::new(Some(Box::new(dialogs)))),
        }
    }

    /// Attach or replace the active [`Dialogs`] provider on this interface context.
    pub fn set_dialogs<D: Dialogs + 'static>(&self, dialogs: D) {
        if let Ok(mut guard) = self.dialogs.lock() {
            *guard = Some(Box::new(dialogs));
        }
    }

    /// Clear the active [`Dialogs`] provider (mirrors `Dialogs::destroy(pIntf)`).
    pub fn clear_dialogs(&self) {
        if let Ok(mut guard) = self.dialogs.lock() {
            *guard = None;
        }
    }

    /// Return whether a [`Dialogs`] provider is currently attached.
    pub fn has_dialogs(&self) -> bool {
        self.dialogs
            .lock()
            .map(|guard| guard.is_some())
            .unwrap_or(false)
    }

    /// Invoke `f` with the attached [`Dialogs`] instance if present (mirrors `Dialogs::instance(getIntf())`).
    pub fn with_dialogs_instance<F, R>(&self, f: F) -> Option<R>
    where
        F: FnOnce(&mut dyn Dialogs) -> R,
    {
        let mut guard = self.dialogs.lock().ok()?;
        let dlg = guard.as_deref_mut()?;
        Some(f(dlg))
    }
}

impl fmt::Debug for IntfThread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IntfThread")
            .field("has_dialogs", &self.has_dialogs())
            .finish()
    }
}

/// Base command trait mirroring `CmdGeneric` in `modules/gui/skins2/commands/cmd_generic.hpp`.
pub trait CmdGeneric: Send {
    /// Execute the command.
    fn execute(&mut self);

    /// Return the command type string.
    fn get_type(&self) -> String {
        String::new()
    }

    /// During queue reductions, check whether this command can be removed.
    fn check_remove(&self, _other: &dyn CmdGeneric) -> bool {
        true
    }
}

macro_rules! def_cmd_dlg {
    ($struct_name:ident, $type_name:literal, $method:ident ( $($arg:expr),* $(,)? )) => {
        #[doc = concat!("Skins2 dialog command for `", $type_name, "` (`DEFC(", $type_name, ", ...)`).")]
        #[derive(Clone)]
        pub struct $struct_name {
            intf: IntfThread,
        }

        impl $struct_name {
            /// Construct a new command bound to `intf`.
            pub fn new(intf: IntfThread) -> Self {
                Self { intf }
            }

            /// Return the bound interface context (`getIntf()`).
            pub fn get_intf(&self) -> &IntfThread {
                &self.intf
            }

            /// Execute the command if `Dialogs::instance(getIntf())` is available.
            pub fn execute(&mut self) {
                self.intf.with_dialogs_instance(|dlg| {
                    dlg.$method($($arg),*);
                });
            }

            /// Return the command type name (`"<Name> dialog"`).
            pub fn get_type(&self) -> String {
                concat!($type_name, " dialog").to_owned()
            }
        }

        impl fmt::Debug for $struct_name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_struct(stringify!($struct_name))
                    .field("type", &self.get_type())
                    .finish()
            }
        }

        impl CmdGeneric for $struct_name {
            fn execute(&mut self) {
                Self::execute(self);
            }

            fn get_type(&self) -> String {
                Self::get_type(self)
            }
        }
    };
}

def_cmd_dlg!(CmdDlgChangeSkin,         "ChangeSkin",         show_change_skin());
def_cmd_dlg!(CmdDlgFileSimple,         "FileSimple",         show_file_simple(true));
def_cmd_dlg!(CmdDlgFile,               "File",               show_file(true));
def_cmd_dlg!(CmdDlgDisc,               "Disc",               show_disc(true));
def_cmd_dlg!(CmdDlgNet,                "Net",                show_net(true));
def_cmd_dlg!(CmdDlgMessages,           "Messages",           show_messages());
def_cmd_dlg!(CmdDlgPrefs,              "Prefs",              show_prefs());
def_cmd_dlg!(CmdDlgFileInfo,           "FileInfo",           show_file_info());

def_cmd_dlg!(CmdDlgAdd,                "Add",                show_file(false));
def_cmd_dlg!(CmdDlgPlaylistLoad,       "PlaylistLoad",       show_playlist_load());
def_cmd_dlg!(CmdDlgPlaylistSave,       "PlaylistSave",       show_playlist_save());
def_cmd_dlg!(CmdDlgDirectory,          "Directory",          show_directory(true));
def_cmd_dlg!(CmdDlgStreamingWizard,    "StreamingWizard",    show_streaming_wizard());
def_cmd_dlg!(CmdDlgPlaylist,           "Playlist",           show_playlist());

def_cmd_dlg!(CmdDlgShowPopupMenu,      "ShowPopupMenu",      show_popup_menu(true, INTF_DIALOG_POPUPMENU));
def_cmd_dlg!(CmdDlgHidePopupMenu,      "HidePopupMenu",      show_popup_menu(false, INTF_DIALOG_POPUPMENU));
def_cmd_dlg!(CmdDlgShowAudioPopupMenu, "ShowAudioPopupMenu", show_popup_menu(true, INTF_DIALOG_AUDIOPOPUPMENU));
def_cmd_dlg!(CmdDlgHideAudioPopupMenu, "HideAudioPopupMenu", show_popup_menu(false, INTF_DIALOG_AUDIOPOPUPMENU));
def_cmd_dlg!(CmdDlgShowVideoPopupMenu, "ShowVideoPopupMenu", show_popup_menu(true, INTF_DIALOG_VIDEOPOPUPMENU));
def_cmd_dlg!(CmdDlgHideVideoPopupMenu, "HideVideoPopupMenu", show_popup_menu(false, INTF_DIALOG_VIDEOPOPUPMENU));
def_cmd_dlg!(CmdDlgShowMiscPopupMenu,  "ShowMiscPopupMenu",  show_popup_menu(true, INTF_DIALOG_MISCPOPUPMENU));
def_cmd_dlg!(CmdDlgHideMiscPopupMenu,  "HideMiscPopupMenu",  show_popup_menu(false, INTF_DIALOG_MISCPOPUPMENU));

/// Enumerates all 22 dialog commands defined in `cmd_dialogs.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DialogCommandKind {
    ChangeSkin,
    FileSimple,
    File,
    Disc,
    Net,
    Messages,
    Prefs,
    FileInfo,
    Add,
    PlaylistLoad,
    PlaylistSave,
    Directory,
    StreamingWizard,
    Playlist,
    ShowPopupMenu,
    HidePopupMenu,
    ShowAudioPopupMenu,
    HideAudioPopupMenu,
    ShowVideoPopupMenu,
    HideVideoPopupMenu,
    ShowMiscPopupMenu,
    HideMiscPopupMenu,
}

impl DialogCommandKind {
    /// Complete ordered list of all dialog command kinds.
    pub const ALL: [Self; 22] = [
        Self::ChangeSkin,
        Self::FileSimple,
        Self::File,
        Self::Disc,
        Self::Net,
        Self::Messages,
        Self::Prefs,
        Self::FileInfo,
        Self::Add,
        Self::PlaylistLoad,
        Self::PlaylistSave,
        Self::Directory,
        Self::StreamingWizard,
        Self::Playlist,
        Self::ShowPopupMenu,
        Self::HidePopupMenu,
        Self::ShowAudioPopupMenu,
        Self::HideAudioPopupMenu,
        Self::ShowVideoPopupMenu,
        Self::HideVideoPopupMenu,
        Self::ShowMiscPopupMenu,
        Self::HideMiscPopupMenu,
    ];

    /// Return the exact `getType()` string for this command kind.
    pub const fn type_name(self) -> &'static str {
        match self {
            Self::ChangeSkin => "ChangeSkin dialog",
            Self::FileSimple => "FileSimple dialog",
            Self::File => "File dialog",
            Self::Disc => "Disc dialog",
            Self::Net => "Net dialog",
            Self::Messages => "Messages dialog",
            Self::Prefs => "Prefs dialog",
            Self::FileInfo => "FileInfo dialog",
            Self::Add => "Add dialog",
            Self::PlaylistLoad => "PlaylistLoad dialog",
            Self::PlaylistSave => "PlaylistSave dialog",
            Self::Directory => "Directory dialog",
            Self::StreamingWizard => "StreamingWizard dialog",
            Self::Playlist => "Playlist dialog",
            Self::ShowPopupMenu => "ShowPopupMenu dialog",
            Self::HidePopupMenu => "HidePopupMenu dialog",
            Self::ShowAudioPopupMenu => "ShowAudioPopupMenu dialog",
            Self::HideAudioPopupMenu => "HideAudioPopupMenu dialog",
            Self::ShowVideoPopupMenu => "ShowVideoPopupMenu dialog",
            Self::HideVideoPopupMenu => "HideVideoPopupMenu dialog",
            Self::ShowMiscPopupMenu => "ShowMiscPopupMenu dialog",
            Self::HideMiscPopupMenu => "HideMiscPopupMenu dialog",
        }
    }

    /// Look up a [`DialogCommandKind`] by its `getType()` string.
    pub fn from_type_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.type_name() == name)
    }

    /// Instantiate the corresponding concrete command boxed as `dyn CmdGeneric`.
    pub fn build(self, intf: IntfThread) -> Box<dyn CmdGeneric> {
        match self {
            Self::ChangeSkin => Box::new(CmdDlgChangeSkin::new(intf)),
            Self::FileSimple => Box::new(CmdDlgFileSimple::new(intf)),
            Self::File => Box::new(CmdDlgFile::new(intf)),
            Self::Disc => Box::new(CmdDlgDisc::new(intf)),
            Self::Net => Box::new(CmdDlgNet::new(intf)),
            Self::Messages => Box::new(CmdDlgMessages::new(intf)),
            Self::Prefs => Box::new(CmdDlgPrefs::new(intf)),
            Self::FileInfo => Box::new(CmdDlgFileInfo::new(intf)),
            Self::Add => Box::new(CmdDlgAdd::new(intf)),
            Self::PlaylistLoad => Box::new(CmdDlgPlaylistLoad::new(intf)),
            Self::PlaylistSave => Box::new(CmdDlgPlaylistSave::new(intf)),
            Self::Directory => Box::new(CmdDlgDirectory::new(intf)),
            Self::StreamingWizard => Box::new(CmdDlgStreamingWizard::new(intf)),
            Self::Playlist => Box::new(CmdDlgPlaylist::new(intf)),
            Self::ShowPopupMenu => Box::new(CmdDlgShowPopupMenu::new(intf)),
            Self::HidePopupMenu => Box::new(CmdDlgHidePopupMenu::new(intf)),
            Self::ShowAudioPopupMenu => Box::new(CmdDlgShowAudioPopupMenu::new(intf)),
            Self::HideAudioPopupMenu => Box::new(CmdDlgHideAudioPopupMenu::new(intf)),
            Self::ShowVideoPopupMenu => Box::new(CmdDlgShowVideoPopupMenu::new(intf)),
            Self::HideVideoPopupMenu => Box::new(CmdDlgHideVideoPopupMenu::new(intf)),
            Self::ShowMiscPopupMenu => Box::new(CmdDlgShowMiscPopupMenu::new(intf)),
            Self::HideMiscPopupMenu => Box::new(CmdDlgHideMiscPopupMenu::new(intf)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone)]
    struct RecordingDialogs {
        calls: Arc<Mutex<Vec<String>>>,
    }

    impl RecordingDialogs {
        fn new() -> (Self, Arc<Mutex<Vec<String>>>) {
            let calls = Arc::new(Mutex::new(Vec::new()));
            (Self { calls: Arc::clone(&calls) }, calls)
        }

        fn push(&self, entry: impl Into<String>) {
            self.calls.lock().unwrap().push(entry.into());
        }
    }

    impl Dialogs for RecordingDialogs {
        fn show_change_skin(&mut self) {
            self.push("showChangeSkin()");
        }
        fn show_file_simple(&mut self, play: bool) {
            self.push(format!("showFileSimple({play})"));
        }
        fn show_file(&mut self, play: bool) {
            self.push(format!("showFile({play})"));
        }
        fn show_disc(&mut self, play: bool) {
            self.push(format!("showDisc({play})"));
        }
        fn show_net(&mut self, play: bool) {
            self.push(format!("showNet({play})"));
        }
        fn show_messages(&mut self) {
            self.push("showMessages()");
        }
        fn show_prefs(&mut self) {
            self.push("showPrefs()");
        }
        fn show_file_info(&mut self) {
            self.push("showFileInfo()");
        }
        fn show_playlist_load(&mut self) {
            self.push("showPlaylistLoad()");
        }
        fn show_playlist_save(&mut self) {
            self.push("showPlaylistSave()");
        }
        fn show_directory(&mut self, play: bool) {
            self.push(format!("showDirectory({play})"));
        }
        fn show_streaming_wizard(&mut self) {
            self.push("showStreamingWizard()");
        }
        fn show_playlist(&mut self) {
            self.push("showPlaylist()");
        }
        fn show_popup_menu(&mut self, show: bool, popup_type: i32) {
            self.push(format!("showPopupMenu({show},{popup_type})"));
        }
    }

    #[test]
    fn popup_menu_constants_and_kind_roundtrip() {
        assert_eq!(INTF_DIALOG_POPUPMENU, 20);
        assert_eq!(INTF_DIALOG_AUDIOPOPUPMENU, 21);
        assert_eq!(INTF_DIALOG_VIDEOPOPUPMENU, 22);
        assert_eq!(INTF_DIALOG_MISCPOPUPMENU, 23);

        for (raw, expected) in [
            (20, PopupMenuKind::PopupMenu),
            (21, PopupMenuKind::AudioPopupMenu),
            (22, PopupMenuKind::VideoPopupMenu),
            (23, PopupMenuKind::MiscPopupMenu),
        ] {
            let parsed = PopupMenuKind::from_raw(raw).unwrap();
            assert_eq!(parsed, expected);
            assert_eq!(parsed.as_raw(), raw);
        }

        assert!(matches!(
            PopupMenuKind::from_raw(99),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn null_dialogs_instance_is_noop() {
        let intf = IntfThread::new();
        assert!(!intf.has_dialogs());

        let mut cmd_skin = CmdDlgChangeSkin::new(intf.clone());
        let mut cmd_file = CmdDlgFile::new(intf.clone());
        let mut cmd_popup = CmdDlgShowPopupMenu::new(intf);

        assert_eq!(cmd_skin.get_type(), "ChangeSkin dialog");
        assert_eq!(cmd_file.get_type(), "File dialog");
        assert_eq!(cmd_popup.get_type(), "ShowPopupMenu dialog");

        cmd_skin.execute();
        cmd_file.execute();
        cmd_popup.execute();
    }

    #[test]
    fn all_dialog_commands_dispatch_expected_calls() {
        let (recorder, calls) = RecordingDialogs::new();
        let intf = IntfThread::with_dialogs(recorder);
        assert!(intf.has_dialogs());

        for kind in DialogCommandKind::ALL {
            let mut cmd = kind.build(intf.clone());
            let cmd_type = cmd.get_type();
            assert_eq!(cmd_type, kind.type_name());
            assert_eq!(DialogCommandKind::from_type_name(&cmd_type), Some(kind));
            cmd.execute();
        }

        let recorded = calls.lock().unwrap().clone();
        assert_eq!(
            recorded,
            vec![
                "showChangeSkin()",
                "showFileSimple(true)",
                "showFile(true)",
                "showDisc(true)",
                "showNet(true)",
                "showMessages()",
                "showPrefs()",
                "showFileInfo()",
                "showFile(false)",
                "showPlaylistLoad()",
                "showPlaylistSave()",
                "showDirectory(true)",
                "showStreamingWizard()",
                "showPlaylist()",
                "showPopupMenu(true,20)",
                "showPopupMenu(false,20)",
                "showPopupMenu(true,21)",
                "showPopupMenu(false,21)",
                "showPopupMenu(true,22)",
                "showPopupMenu(false,22)",
                "showPopupMenu(true,23)",
                "showPopupMenu(false,23)",
            ]
        );
    }

    #[test]
    fn clear_dialogs_stops_subsequent_dispatch() {
        let (recorder, calls) = RecordingDialogs::new();
        let intf = IntfThread::with_dialogs(recorder);

        let mut prefs = CmdDlgPrefs::new(intf.clone());
        let mut messages = CmdDlgMessages::new(intf.clone());

        prefs.execute();
        intf.clear_dialogs();
        assert!(!intf.has_dialogs());
        messages.execute();

        let recorded = calls.lock().unwrap().clone();
        assert_eq!(recorded, vec!["showPrefs()"]);
    }
}
