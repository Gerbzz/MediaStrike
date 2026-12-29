//! Pure-Rust port of `videolan/vlc` `include/vlc_interface.h`.
//!
//! Upstream provenance:
//! - File: `include/vlc_interface.h`
//! - Copyright (C) 1999, 2000 VLC authors and VideoLAN
//! - Authors: Vincent Seguin <seguin@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module provides interface thread descriptors, dialog identifiers,
//! media/playlist/subtitle file extension filters, user interaction dialogs,
//! and LibVLC interface/playlist/logger entry points in safe pure Rust.

use std::any::Any;
use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Useful text message shared by interfaces (mirrors `INTF_ABOUT_MSG` / `LICENSE_MSG`).
pub const INTF_ABOUT_MSG: &str = "\
This program comes with NO WARRANTY, to the extent permitted by law.\n\
You may redistribute it under the terms of the GNU General Public License;\n\
see the file named COPYING for details.\n\
Written by the VideoLAN team; see the AUTHORS file.\n";

macro_rules! extensions_audio_lit {
    () => {
        "*.3ga;*.669;*.a52;*.aac;*.ac3;*.adt;*.adts;*.aif;*.aifc;*.aiff;*.alac;\
*.amb;*.amr;*.aob;*.ape;*.au;*.awb;*.caf;*.dts;*.dsf;*.dff;*.flac;*.it;*.kar;\
*.m4a;*.m4b;*.m4p;*.m5p;*.mid;*.mka;*.mlp;*.mod;*.mpa;*.mp1;*.mp2;*.mp3;*.mpc;*.mpga;*.mus;\
*.oga;*.ogg;*.oma;*.opus;*.qcp;*.ra;*.rmi;*.s3m;*.sid;*.spx;*.tak;*.thd;*.tta;\
*.voc;*.vqf;*.w64;*.wav;*.wma;*.wv;*.xa;*.xm"
    };
}

macro_rules! extensions_video_lit {
    () => {
        "*.3g2;*.3gp;*.3gp2;*.3gpp;*.amrec;*.amv;*.asf;*.avi;*.bik;*.bin;*.crf;*.dav;*.divx;*.drc;*.dv;*.dvr-ms;*.evo;*.f4v;*.flv;*.gvi;*.gxf;*.iso;*.k3g;*.m1v;*.m2v;\
*.m2t;*.m2ts;*.m4v;*.mkv;*.mov;*.mp2;*.mp2v;*.mp4;*.mp4v;*.mpe;*.mpeg;*.mpeg1;\
*.mpeg2;*.mpeg4;*.mpg;*.mpv2;*.mts;*.mtv;*.mxf;*.mxg;*.nsv;*.nuv;\
*.ogg;*.ogm;*.ogv;*.ogx;*.ps;*.qt;\
*.rec;*.rm;*.rmvb;*.rpl;*.skm;*.thp;*.tod;*.tp;*.ts;*.tts;*.txd;*.vob;*.vp6;*.vro;*.webm;*.wm;*.wmv;*.wtv;*.xesc"
    };
}

macro_rules! extensions_playlist_lit {
    () => {
        "*.asx;*.b4s;*.cue;*.ifo;*.m3u;*.m3u8;*.pls;*.ram;*.rar;*.sdp;*.vlc;*.xspf;*.wax;*.wpl;*.wvx;*.zip;*.conf"
    };
}

/// Audio extensions list (`EXTENSIONS_AUDIO_CSV`).
pub const EXTENSIONS_AUDIO_CSV: &[&str] = &[
    "3ga", "669", "a52", "aac", "ac3", "adt", "adts", "aif", "aifc", "aiff", "alac", "amb",
    "amr", "aob", "ape", "au", "awb", "caf", "dts", "dsf", "dff", "flac", "it", "kar", "m4a",
    "m4b", "m4p", "m5p", "mka", "mlp", "mod", "mpa", "mp1", "mp2", "mp3", "mpc", "mpga", "mus",
    "oga", "ogg", "oma", "opus", "qcp", "ra", "rmi", "s3m", "sid", "spx", "tak", "thd", "tta",
    "voc", "vqf", "w64", "wav", "wma", "wv", "xa", "xm",
];

/// Video extensions list (`EXTENSIONS_VIDEO_CSV`).
pub const EXTENSIONS_VIDEO_CSV: &[&str] = &[
    "3g2", "3gp", "3gp2", "3gpp", "amrec", "amv", "asf", "avi", "bik", "crf", "dav", "divx", "drc",
    "dv", "dvr-ms", "evo", "f4v", "flv", "gvi", "gxf", "iso", "k3g", "m1v", "m2v", "m2t", "m2ts",
    "m4v", "mkv", "mov", "mp2", "mp2v", "mp4", "mp4v", "mpe", "mpeg", "mpeg1", "mpeg2", "mpeg4",
    "mpg", "mpv2", "mts", "mtv", "mxf", "mxg", "nsv", "nuv", "ogg", "ogm", "ogv", "ogx", "ps",
    "qt", "rec", "rm", "rmvb", "rpl", "skm", "thp", "tod", "ts", "tts", "txd", "vob", "vp6",
    "vro", "webm", "wm", "wmv", "wtv", "xesc",
];

/// Semicolon-delimited glob filter for audio files (`EXTENSIONS_AUDIO`).
pub const EXTENSIONS_AUDIO: &str = extensions_audio_lit!();

/// Semicolon-delimited glob filter for video files (`EXTENSIONS_VIDEO`).
pub const EXTENSIONS_VIDEO: &str = extensions_video_lit!();

/// Semicolon-delimited glob filter for playlist files (`EXTENSIONS_PLAYLIST`).
pub const EXTENSIONS_PLAYLIST: &str = extensions_playlist_lit!();

/// Combined semicolon-delimited glob filter for video, audio, and playlists (`EXTENSIONS_MEDIA`).
pub const EXTENSIONS_MEDIA: &str = concat!(
    extensions_video_lit!(),
    ";",
    extensions_audio_lit!(),
    ";",
    extensions_playlist_lit!()
);

/// Semicolon-delimited glob filter for subtitle files (`EXTENSIONS_SUBTITLE`).
pub const EXTENSIONS_SUBTITLE: &str = "\
*.cdg;*.idx;*.srt;\
*.sub;*.utf;*.ass;\
*.ssa;*.aqt;\
*.jss;*.psb;\
*.rt;*.sami;*.smi;*.txt;\
*.smil;*.stl;*.usf;\
*.dks;*.pjs;*.mpl2;*.mks;\
*.vtt;*.tt;*.ttml;*.dfxp;\
*.scc";

/// Parses a VLC semicolon-delimited glob filter (e.g. `EXTENSIONS_AUDIO`) into bare extensions.
pub fn parse_extension_filter(filter: &str) -> Vec<&str> {
    filter
        .split(';')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(|entry| entry.strip_prefix("*.").unwrap_or(entry))
        .collect()
}

/// Checks whether `filename_or_ext` matches any extension inside a VLC semicolon filter.
pub fn matches_extension_filter(filename_or_ext: &str, filter: &str) -> bool {
    let trimmed = filename_or_ext.trim();
    if trimmed.is_empty() {
        return false;
    }
    let ext = trimmed
        .rsplit_once('.')
        .map(|(_, e)| e)
        .unwrap_or(trimmed);
    if ext.is_empty() {
        return false;
    }
    parse_extension_filter(filter)
        .into_iter()
        .any(|candidate| candidate.eq_ignore_ascii_case(ext))
}

/// Returns `true` if `filename_or_ext` matches `EXTENSIONS_AUDIO`.
pub fn is_audio_extension(filename_or_ext: &str) -> bool {
    matches_extension_filter(filename_or_ext, EXTENSIONS_AUDIO)
}

/// Returns `true` if `filename_or_ext` matches `EXTENSIONS_VIDEO`.
pub fn is_video_extension(filename_or_ext: &str) -> bool {
    matches_extension_filter(filename_or_ext, EXTENSIONS_VIDEO)
}

/// Returns `true` if `filename_or_ext` matches `EXTENSIONS_PLAYLIST`.
pub fn is_playlist_extension(filename_or_ext: &str) -> bool {
    matches_extension_filter(filename_or_ext, EXTENSIONS_PLAYLIST)
}

/// Returns `true` if `filename_or_ext` matches `EXTENSIONS_SUBTITLE`.
pub fn is_subtitle_extension(filename_or_ext: &str) -> bool {
    matches_extension_filter(filename_or_ext, EXTENSIONS_SUBTITLE)
}

/// Returns `true` if `filename_or_ext` matches `EXTENSIONS_MEDIA`.
pub fn is_media_extension(filename_or_ext: &str) -> bool {
    matches_extension_filter(filename_or_ext, EXTENSIONS_MEDIA)
}

/// Interface dialog IDs for dialog providers (`enum vlc_intf_dialog`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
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
    /// Returns the numeric C enum value of this dialog ID.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }

    /// Converts a raw numeric ID into `VlcIntfDialog`, if valid.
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
}

impl TryFrom<i32> for VlcIntfDialog {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        Self::from_raw(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("unknown vlc_intf_dialog id: {value}"))
        })
    }
}

impl fmt::Display for VlcIntfDialog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}({})", self.as_raw())
    }
}

pub const INTF_DIALOG_FILE_SIMPLE: i32 = VlcIntfDialog::FileSimple.as_raw();
pub const INTF_DIALOG_FILE: i32 = VlcIntfDialog::File.as_raw();
pub const INTF_DIALOG_DISC: i32 = VlcIntfDialog::Disc.as_raw();
pub const INTF_DIALOG_NET: i32 = VlcIntfDialog::Net.as_raw();
pub const INTF_DIALOG_CAPTURE: i32 = VlcIntfDialog::Capture.as_raw();
pub const INTF_DIALOG_SAT: i32 = VlcIntfDialog::Sat.as_raw();
pub const INTF_DIALOG_DIRECTORY: i32 = VlcIntfDialog::Directory.as_raw();
pub const INTF_DIALOG_STREAMWIZARD: i32 = VlcIntfDialog::StreamWizard.as_raw();
pub const INTF_DIALOG_WIZARD: i32 = VlcIntfDialog::Wizard.as_raw();
pub const INTF_DIALOG_PLAYLIST: i32 = VlcIntfDialog::Playlist.as_raw();
pub const INTF_DIALOG_PLAYLISTS: i32 = VlcIntfDialog::Playlists.as_raw();
pub const INTF_DIALOG_MESSAGES: i32 = VlcIntfDialog::Messages.as_raw();
pub const INTF_DIALOG_FILEINFO: i32 = VlcIntfDialog::FileInfo.as_raw();
pub const INTF_DIALOG_PREFS: i32 = VlcIntfDialog::Prefs.as_raw();
pub const INTF_DIALOG_BOOKMARKS: i32 = VlcIntfDialog::Bookmarks.as_raw();
pub const INTF_DIALOG_EXTENDED: i32 = VlcIntfDialog::Extended.as_raw();
pub const INTF_DIALOG_RENDERER: i32 = VlcIntfDialog::Renderer.as_raw();
pub const INTF_DIALOG_POPUPMENU: i32 = VlcIntfDialog::PopupMenu.as_raw();
pub const INTF_DIALOG_AUDIOPOPUPMENU: i32 = VlcIntfDialog::AudioPopupMenu.as_raw();
pub const INTF_DIALOG_VIDEOPOPUPMENU: i32 = VlcIntfDialog::VideoPopupMenu.as_raw();
pub const INTF_DIALOG_MISCPOPUPMENU: i32 = VlcIntfDialog::MiscPopupMenu.as_raw();
pub const INTF_DIALOG_FILE_GENERIC: i32 = VlcIntfDialog::FileGeneric.as_raw();
pub const INTF_DIALOG_INTERACTION: i32 = VlcIntfDialog::Interaction.as_raw();
pub const INTF_DIALOG_SENDKEY: i32 = VlcIntfDialog::SendKey.as_raw();
pub const INTF_DIALOG_UPDATEVLC: i32 = VlcIntfDialog::UpdateVlc.as_raw();
pub const INTF_DIALOG_VLM: i32 = VlcIntfDialog::Vlm.as_raw();
pub const INTF_DIALOG_EXIT: i32 = VlcIntfDialog::Exit.as_raw();

/// Dialog flags and types (`DIALOG_*` constants).
pub const DIALOG_GOT_ANSWER: u32 = 0x01;
pub const DIALOG_YES_NO_CANCEL: u32 = 0x02;
pub const DIALOG_LOGIN_PW_OK_CANCEL: u32 = 0x04;
pub const DIALOG_PSZ_INPUT_OK_CANCEL: u32 = 0x08;
pub const DIALOG_BLOCKING_ERROR: u32 = 0x10;
pub const DIALOG_NONBLOCKING_ERROR: u32 = 0x20;
pub const DIALOG_USER_PROGRESS: u32 = 0x80;
pub const DIALOG_INTF_PROGRESS: u32 = 0x100;

/// Possible dialog return codes.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DialogReturnCode {
    #[default]
    OkYes = 0,
    No = 1,
    Cancelled = 2,
}

pub const DIALOG_OK_YES: i32 = DialogReturnCode::OkYes as i32;
pub const DIALOG_NO: i32 = DialogReturnCode::No as i32;
pub const DIALOG_CANCELLED: i32 = DialogReturnCode::Cancelled as i32;

/// Possible interaction dialog statuses.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DialogStatus {
    /// Got "answer" (`ANSWERED_DIALOG`).
    #[default]
    Answered = 0,
    /// Interface has destroyed it (`DESTROYED_DIALOG`).
    Destroyed = 1,
}

pub const ANSWERED_DIALOG: i32 = DialogStatus::Answered as i32;
pub const DESTROYED_DIALOG: i32 = DialogStatus::Destroyed as i32;

/// Possible interaction dialog actions.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InteractAction {
    #[default]
    New = 0,
    Update = 1,
    Hide = 2,
    Destroy = 3,
}

pub const INTERACT_NEW: i32 = InteractAction::New as i32;
pub const INTERACT_UPDATE: i32 = InteractAction::Update as i32;
pub const INTERACT_HIDE: i32 = InteractAction::Hide as i32;
pub const INTERACT_DESTROY: i32 = InteractAction::Destroy as i32;

/// Object header metadata mirroring `struct vlc_object_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcObjectHeader {
    pub id: u64,
    pub object_type: String,
    pub label: Option<String>,
}

/// Handle referencing the main playlist (`vlc_playlist_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlaylistRef {
    pub id: u64,
    pub name: String,
}

impl Default for VlcPlaylistRef {
    fn default() -> Self {
        Self {
            id: 1,
            name: String::from("main"),
        }
    }
}

/// Configuration chain item mirroring `config_chain_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ConfigChainItem {
    pub name: String,
    pub value: Option<String>,
}

impl ConfigChainItem {
    /// Parses a comma-separated option body (e.g. `foo=bar,flag,n=42`) into items.
    pub fn parse_options(opts: &str) -> Vec<Self> {
        opts.split(',')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .map(|part| match part.split_once('=') {
                Some((k, v)) => Self {
                    name: k.trim().to_owned(),
                    value: Some(v.trim().to_owned()),
                },
                None => Self {
                    name: part.to_owned(),
                    value: None,
                },
            })
            .collect()
    }
}

/// System-specific interface state (`intf_sys_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct IntfSys {
    pub backend: String,
    pub properties: HashMap<String, VlcValue>,
}

/// Logger operations trait mirroring `struct vlc_logger_operations`.
pub trait VlcLoggerOps: Send + Sync {
    fn log(&self, priority: i32, module: &str, message: &str);
}

/// LibVLC instance state (`libvlc_int_t`) relevant to interface creation, quit, and logging.
pub struct LibVlcInstance {
    pub id: u64,
    pub quit_requested: bool,
    pub interfaces: Vec<String>,
    pub playlist: VlcPlaylistRef,
    pub logger_ops: Option<Arc<dyn VlcLoggerOps>>,
    pub logger_data: Option<VlcValue>,
}

impl fmt::Debug for LibVlcInstance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LibVlcInstance")
            .field("id", &self.id)
            .field("quit_requested", &self.quit_requested)
            .field("interfaces", &self.interfaces)
            .field("playlist", &self.playlist)
            .field("has_logger_ops", &self.logger_ops.is_some())
            .field("logger_data", &self.logger_data)
            .finish()
    }
}

impl Default for LibVlcInstance {
    fn default() -> Self {
        Self::new(1)
    }
}

impl LibVlcInstance {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            quit_requested: false,
            interfaces: Vec::new(),
            playlist: VlcPlaylistRef::default(),
            logger_ops: None,
            logger_data: None,
        }
    }
}

/// Describes a piece of user interaction (`interaction_dialog_t`).
#[derive(Clone)]
pub struct InteractionDialog {
    /// Type identifier (`i_type`).
    pub dialog_type: i32,
    /// Title (`psz_title`).
    pub title: Option<String>,
    /// Description (`psz_description`).
    pub description: Option<String>,
    /// Default button title (~OK) (`psz_default_button`).
    pub default_button: Option<String>,
    /// Alternate button title (~NO) (`psz_alternate_button`).
    pub alternate_button: Option<String>,
    /// Other button title (optional, ~Cancel) (`psz_other_button`).
    pub other_button: Option<String>,

    /// Returned responses from the user (`psz_returned[1]`).
    pub returned: [Option<String>; 1],

    /// Time in seconds until shown progress is finished (`i_timeToGo`).
    pub time_to_go: i32,
    /// Whether the dialogue was cancelled (`b_cancelled`).
    pub cancelled: bool,

    /// Private interface data (`p_private`).
    pub private_data: Option<Arc<dyn Any + Send + Sync>>,

    /// Dialog status (`i_status`).
    pub status: DialogStatus,
    /// Action to perform (`i_action`).
    pub action: InteractAction,
    /// Misc dialog flags (`i_flags`).
    pub flags: u32,
    /// Return status (`i_return`).
    pub return_code: DialogReturnCode,

    /// Object ID of the VLC object that requested interaction (`p_parent`).
    pub parent_id: Option<u64>,
    /// Interface ID handling the dialog (`p_interface`).
    pub interface_id: Option<u64>,
    /// Synchronization lock (`p_lock`).
    pub lock: Arc<Mutex<()>>,
}

impl fmt::Debug for InteractionDialog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InteractionDialog")
            .field("dialog_type", &self.dialog_type)
            .field("title", &self.title)
            .field("description", &self.description)
            .field("default_button", &self.default_button)
            .field("alternate_button", &self.alternate_button)
            .field("other_button", &self.other_button)
            .field("returned", &self.returned)
            .field("time_to_go", &self.time_to_go)
            .field("cancelled", &self.cancelled)
            .field("has_private_data", &self.private_data.is_some())
            .field("status", &self.status)
            .field("action", &self.action)
            .field("flags", &self.flags)
            .field("return_code", &self.return_code)
            .field("parent_id", &self.parent_id)
            .field("interface_id", &self.interface_id)
            .finish()
    }
}

impl InteractionDialog {
    /// Creates a new interaction dialog in `InteractAction::New` state.
    pub fn new(
        dialog_type: i32,
        title: impl Into<String>,
        description: impl Into<String>,
        flags: u32,
    ) -> Self {
        Self {
            dialog_type,
            title: Some(title.into()),
            description: Some(description.into()),
            default_button: None,
            alternate_button: None,
            other_button: None,
            returned: [None],
            time_to_go: 0,
            cancelled: false,
            private_data: None,
            status: DialogStatus::Answered,
            action: InteractAction::New,
            flags,
            return_code: DialogReturnCode::OkYes,
            parent_id: None,
            interface_id: None,
            lock: Arc::new(Mutex::new(())),
        }
    }

    /// Sets button labels on the dialog.
    pub fn with_buttons(
        mut self,
        default_button: Option<String>,
        alternate_button: Option<String>,
        other_button: Option<String>,
    ) -> Self {
        self.default_button = default_button;
        self.alternate_button = alternate_button;
        self.other_button = other_button;
        self
    }

    /// Returns `true` if `flag` bit(s) are set in `self.flags`.
    pub const fn has_flag(&self, flag: u32) -> bool {
        (self.flags & flag) == flag
    }

    /// Returns `true` if this is a blocking or non-blocking error dialog.
    pub const fn is_error_dialog(&self) -> bool {
        (self.flags & (DIALOG_BLOCKING_ERROR | DIALOG_NONBLOCKING_ERROR)) != 0
    }

    /// Returns `true` if this is a user or interface progress dialog.
    pub const fn is_progress_dialog(&self) -> bool {
        (self.flags & (DIALOG_USER_PROGRESS | DIALOG_INTF_PROGRESS)) != 0
    }

    /// Records the user's answer unless the dialog has already been destroyed.
    pub fn answer(
        &mut self,
        code: DialogReturnCode,
        response: Option<String>,
    ) -> VlcResult<()> {
        if self.status == DialogStatus::Destroyed {
            return Err(VlcError::BadVar);
        }
        self.return_code = code;
        self.cancelled = code == DialogReturnCode::Cancelled;
        self.returned[0] = response;
        self.status = DialogStatus::Answered;
        self.flags |= DIALOG_GOT_ANSWER;
        Ok(())
    }

    /// Marks the dialog as cancelled (`DialogReturnCode::Cancelled`).
    pub fn cancel(&mut self) -> VlcResult<()> {
        self.answer(DialogReturnCode::Cancelled, None)
    }

    /// Updates progress ETA and optional description (`InteractAction::Update`).
    pub fn update_progress(
        &mut self,
        time_to_go_sec: i32,
        description: Option<String>,
    ) -> VlcResult<()> {
        if self.status == DialogStatus::Destroyed {
            return Err(VlcError::BadVar);
        }
        self.time_to_go = time_to_go_sec.max(0);
        if let Some(desc) = description {
            self.description = Some(desc);
        }
        self.action = InteractAction::Update;
        Ok(())
    }

    /// Transitions the dialog action to `InteractAction::Hide`.
    pub fn hide(&mut self) -> VlcResult<()> {
        if self.status == DialogStatus::Destroyed {
            return Err(VlcError::BadVar);
        }
        self.action = InteractAction::Hide;
        Ok(())
    }

    /// Marks the dialog as destroyed (`DialogStatus::Destroyed`, `InteractAction::Destroy`).
    pub fn destroy(&mut self) {
        self.status = DialogStatus::Destroyed;
        self.action = InteractAction::Destroy;
    }
}

/// Arguments passed to a dialogs provider (`struct intf_dialog_args_t`).
/// Mainly used with `INTF_DIALOG_FILE_GENERIC`.
pub struct IntfDialogArgs {
    /// Owning interface thread ID (`p_intf`).
    pub intf_id: Option<u64>,
    /// Dialog title (`psz_title`).
    pub title: Option<String>,

    /// Selected result strings (`psz_results` / `i_results`).
    pub results: Vec<String>,

    /// Completion callback (`pf_callback`).
    pub callback: Option<Box<dyn FnMut(&mut IntfDialogArgs) + Send>>,
    /// User argument (`p_arg`).
    pub arg: Option<VlcValue>,

    /// Extension filter for `INTF_DIALOG_FILE_GENERIC` (`psz_extensions`).
    pub extensions: Option<String>,
    /// Save-dialog mode (`b_save`).
    pub save: bool,
    /// Multi-selection mode (`b_multiple`).
    pub multiple: bool,

    /// Interaction payload for `INTF_DIALOG_INTERACTION` (`p_dialog`).
    pub dialog: Option<InteractionDialog>,
}

impl fmt::Debug for IntfDialogArgs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IntfDialogArgs")
            .field("intf_id", &self.intf_id)
            .field("title", &self.title)
            .field("results", &self.results)
            .field("has_callback", &self.callback.is_some())
            .field("arg", &self.arg)
            .field("extensions", &self.extensions)
            .field("save", &self.save)
            .field("multiple", &self.multiple)
            .field("dialog", &self.dialog)
            .finish()
    }
}

impl Default for IntfDialogArgs {
    fn default() -> Self {
        Self {
            intf_id: None,
            title: None,
            results: Vec::new(),
            callback: None,
            arg: None,
            extensions: None,
            save: false,
            multiple: false,
            dialog: None,
        }
    }
}

impl IntfDialogArgs {
    /// Creates dialog arguments with an optional title.
    pub fn new(title: Option<String>) -> Self {
        Self {
            title,
            ..Self::default()
        }
    }

    /// Creates file-chooser dialog arguments (`INTF_DIALOG_FILE_GENERIC`).
    pub fn file_dialog(
        title: impl Into<String>,
        extensions: Option<String>,
        save: bool,
        multiple: bool,
    ) -> Self {
        Self {
            title: Some(title.into()),
            extensions,
            save,
            multiple,
            ..Self::default()
        }
    }

    /// Replaces the result list (`psz_results` / `i_results`).
    pub fn set_results(&mut self, results: Vec<String>) {
        self.results = results;
    }

    /// Returns the number of results (`i_results`).
    pub fn result_count(&self) -> usize {
        self.results.len()
    }

    /// Invokes `pf_callback` if present and returns `true` when invoked.
    pub fn invoke_callback(&mut self) -> bool {
        if let Some(mut cb) = self.callback.take() {
            cb(self);
            if self.callback.is_none() {
                self.callback = Some(cb);
            }
            true
        } else {
            false
        }
    }
}

/// Callback type for interface dialog providers (`pf_show_dialog`).
pub type ShowDialogFn =
    Arc<dyn Fn(&mut IntfThread, VlcIntfDialog, i32, &mut IntfDialogArgs) + Send + Sync>;

/// Interface-specific data of the interface thread (`intf_thread_t`).
pub struct IntfThread {
    /// Base VLC object header (`obj`).
    pub obj: VlcObjectHeader,
    /// Next interface in LibVLC interfaces bookkeeping list (`p_next`).
    pub next: Option<Box<IntfThread>>,
    /// System interface state (`p_sys`).
    pub sys: Option<IntfSys>,
    /// Loaded interface module name (`p_module`).
    pub module: Option<String>,
    /// Dialog provider callback (`pf_show_dialog`).
    pub show_dialog: Option<ShowDialogFn>,
    /// Interface module configuration chain (`p_cfg`).
    pub cfg: Vec<ConfigChainItem>,
    /// Main playlist handle recovered by `vlc_intf_GetMainPlaylist`.
    pub main_playlist: Option<VlcPlaylistRef>,
}

impl fmt::Debug for IntfThread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IntfThread")
            .field("obj", &self.obj)
            .field("next", &self.next)
            .field("sys", &self.sys)
            .field("module", &self.module)
            .field("has_show_dialog", &self.show_dialog.is_some())
            .field("cfg", &self.cfg)
            .field("main_playlist", &self.main_playlist)
            .finish()
    }
}

impl IntfThread {
    /// Constructs a new `IntfThread` for a module and main playlist reference.
    pub fn new(id: u64, module: impl Into<String>, main_playlist: VlcPlaylistRef) -> Self {
        let module_name = module.into();
        Self {
            obj: VlcObjectHeader {
                id,
                object_type: String::from("interface"),
                label: Some(module_name.clone()),
            },
            next: None,
            sys: Some(IntfSys {
                backend: module_name.clone(),
                properties: HashMap::new(),
            }),
            module: Some(module_name),
            show_dialog: None,
            cfg: Vec::new(),
            main_playlist: Some(main_playlist),
        }
    }

    /// Invokes `pf_show_dialog` if a dialog provider is attached.
    pub fn dispatch_dialog(
        &mut self,
        dialog: VlcIntfDialog,
        arg: i32,
        args: &mut IntfDialogArgs,
    ) -> VlcResult<()> {
        let Some(handler) = self.show_dialog.clone() else {
            return Err(VlcError::Unsupported(
                "interface has no dialog provider registered".to_owned(),
            ));
        };
        args.intf_id = Some(self.obj.id);
        handler(self, dialog, arg, args);
        Ok(())
    }
}

/// Parses an interface chain string (`module` or `module{opt1=val1,opt2}`) and creates an
/// interface thread attached to `libvlc` (mirrors `intf_Create`).
pub fn intf_create(libvlc: &mut LibVlcInstance, chain: &str) -> VlcResult<IntfThread> {
    let trimmed = chain.trim();
    if trimmed.is_empty() {
        return Err(VlcError::InvalidArg(
            "interface chain cannot be empty".to_owned(),
        ));
    }

    let (module_name, cfg) = if let Some((name, rest)) = trimmed.split_once('{') {
        let opts = rest.strip_suffix('}').ok_or_else(|| {
            VlcError::InvalidArg(format!("unclosed option block in interface chain: {trimmed}"))
        })?;
        let name = name.trim();
        if name.is_empty() {
            return Err(VlcError::InvalidArg(
                "missing interface module name before '{'".to_owned(),
            ));
        }
        (name, ConfigChainItem::parse_options(opts))
    } else {
        (trimmed, Vec::new())
    };

    let intf_id = libvlc.interfaces.len() as u64 + 1;
    libvlc.interfaces.push(module_name.to_owned());

    let mut intf = IntfThread::new(intf_id, module_name, libvlc.playlist.clone());
    intf.cfg = cfg;
    Ok(intf)
}

/// Signals the `LibVlcInstance` to terminate (`libvlc_Quit`).
pub fn libvlc_quit(libvlc: &mut LibVlcInstance) {
    libvlc.quit_requested = true;
}

/// Recovers the main playlist from an interface module (`vlc_intf_GetMainPlaylist`).
///
/// Mirrors the C contract where the main playlist is always present for a valid interface.
pub fn vlc_intf_get_main_playlist(intf: &IntfThread) -> VlcResult<&VlcPlaylistRef> {
    intf.main_playlist.as_ref().ok_or(VlcError::NoObj)
}

/// Configures the logger callbacks on a `LibVlcInstance` (`vlc_LogSet`).
pub fn vlc_log_set(
    libvlc: &mut LibVlcInstance,
    ops: Option<Arc<dyn VlcLoggerOps>>,
    data: Option<VlcValue>,
) {
    libvlc.logger_ops = ops;
    libvlc.logger_data = data;
}

/// Deprecated C macro `intf_UserStringInput` (always evaluates to `VLC_EGENERIC`).
pub fn intf_user_string_input(
    _obj: &VlcObjectHeader,
    _title: &str,
    _message: &str,
    _out: &mut String,
) -> VlcResult<()> {
    Err(VlcError::Generic(
        "intf_UserStringInput is deprecated".to_owned(),
    ))
}

/// Deprecated C macro `interaction_Register` (always evaluates to `VLC_EGENERIC`).
pub fn interaction_register(_dialog: &InteractionDialog) -> VlcResult<()> {
    Err(VlcError::Generic(
        "interaction_Register is deprecated".to_owned(),
    ))
}

/// Deprecated C macro `interaction_Unregister` (always evaluates to `VLC_EGENERIC`).
pub fn interaction_unregister(_dialog: &InteractionDialog) -> VlcResult<()> {
    Err(VlcError::Generic(
        "interaction_Unregister is deprecated".to_owned(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dialog_ids_and_constants_match_upstream() {
        assert_eq!(INTF_DIALOG_FILE_SIMPLE, 1);
        assert_eq!(INTF_DIALOG_RENDERER, 17);
        assert_eq!(INTF_DIALOG_POPUPMENU, 20);
        assert_eq!(INTF_DIALOG_FILE_GENERIC, 30);
        assert_eq!(INTF_DIALOG_INTERACTION, 50);
        assert_eq!(INTF_DIALOG_SENDKEY, 51);
        assert_eq!(INTF_DIALOG_UPDATEVLC, 90);
        assert_eq!(INTF_DIALOG_VLM, 91);
        assert_eq!(INTF_DIALOG_EXIT, 99);

        assert_eq!(VlcIntfDialog::try_from(30), Ok(VlcIntfDialog::FileGeneric));
        assert_eq!(VlcIntfDialog::try_from(99), Ok(VlcIntfDialog::Exit));
        assert!(VlcIntfDialog::from_raw(18).is_none());
        assert!(VlcIntfDialog::try_from(18).is_err());
    }

    #[test]
    fn extension_filters_and_media_composition() {
        let expected_media = format!("{EXTENSIONS_VIDEO};{EXTENSIONS_AUDIO};{EXTENSIONS_PLAYLIST}");
        assert_eq!(EXTENSIONS_MEDIA, expected_media);

        for ext in EXTENSIONS_AUDIO_CSV {
            assert!(
                is_audio_extension(ext),
                "audio CSV extension {ext} should match EXTENSIONS_AUDIO"
            );
        }
        for ext in EXTENSIONS_VIDEO_CSV {
            assert!(
                is_video_extension(ext),
                "video CSV extension {ext} should match EXTENSIONS_VIDEO"
            );
        }

        assert!(is_audio_extension("track.FLAC"));
        assert!(is_video_extension("movie.mkv"));
        assert!(is_playlist_extension("list.m3u8"));
        assert!(is_subtitle_extension("captions.vtt"));
        assert!(is_media_extension("clip.MP4"));
        assert!(!is_media_extension("notes.vtt"));
        assert!(!is_audio_extension(""));
    }

    #[test]
    fn interaction_dialog_state_transitions() {
        let mut dlg = InteractionDialog::new(
            INTF_DIALOG_INTERACTION,
            "Auth",
            "Enter token",
            DIALOG_PSZ_INPUT_OK_CANCEL,
        )
        .with_buttons(Some("OK".into()), None, Some("Cancel".into()));

        assert_eq!(dlg.action, InteractAction::New);
        assert!(dlg.has_flag(DIALOG_PSZ_INPUT_OK_CANCEL));
        assert!(!dlg.is_error_dialog());

        dlg.update_progress(12, Some("Waiting...".into())).unwrap();
        assert_eq!(dlg.action, InteractAction::Update);
        assert_eq!(dlg.time_to_go, 12);

        dlg.answer(DialogReturnCode::OkYes, Some("secret".into()))
            .unwrap();
        assert!(dlg.has_flag(DIALOG_GOT_ANSWER));
        assert!(!dlg.cancelled);
        assert_eq!(dlg.returned[0].as_deref(), Some("secret"));

        dlg.destroy();
        assert_eq!(dlg.status, DialogStatus::Destroyed);
        assert_eq!(dlg.action, InteractAction::Destroy);
        assert!(dlg.cancel().is_err());
        assert!(dlg.update_progress(1, None).is_err());
    }

    #[test]
    fn interface_creation_playlist_quit_and_dialog_callback() {
        let mut libvlc = LibVlcInstance::new(7);
        let mut intf = intf_create(&mut libvlc, "qt{maximized=1,icon=default}").unwrap();
        assert_eq!(intf.module.as_deref(), Some("qt"));
        assert_eq!(intf.cfg.len(), 2);
        assert_eq!(intf.cfg[0].name, "maximized");
        assert_eq!(intf.cfg[0].value.as_deref(), Some("1"));
        assert_eq!(libvlc.interfaces, vec!["qt"]);

        let playlist = vlc_intf_get_main_playlist(&intf).unwrap();
        assert_eq!(playlist.id, libvlc.playlist.id);

        intf.show_dialog = Some(Arc::new(|_intf, dlg, _arg, args| {
            if dlg == VlcIntfDialog::FileGeneric {
                args.set_results(vec!["dispatched.mp4".to_owned()]);
            }
        }));
        let mut dispatch_args = IntfDialogArgs::file_dialog("Open", None, false, false);
        intf.dispatch_dialog(VlcIntfDialog::FileGeneric, 0, &mut dispatch_args)
            .unwrap();
        assert_eq!(dispatch_args.intf_id, Some(intf.obj.id));
        assert_eq!(dispatch_args.results, vec!["dispatched.mp4"]);

        assert!(!libvlc.quit_requested);
        libvlc_quit(&mut libvlc);
        assert!(libvlc.quit_requested);

        let mut args = IntfDialogArgs::file_dialog(
            "Open Media",
            Some(EXTENSIONS_MEDIA.to_owned()),
            false,
            true,
        );
        args.callback = Some(Box::new(|d| {
            d.set_results(vec!["sample.mkv".to_owned()]);
        }));
        assert!(args.invoke_callback());
        assert_eq!(args.result_count(), 1);
        assert_eq!(args.results, vec!["sample.mkv"]);

        assert!(intf_create(&mut libvlc, "qt{unclosed").is_err());
        assert!(interaction_register(&InteractionDialog::new(0, "t", "d", 0)).is_err());
    }
}
