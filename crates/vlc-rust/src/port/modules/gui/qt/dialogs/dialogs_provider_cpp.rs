//! Pure-Rust port of `modules/gui/qt/dialogs/dialogs_provider.cpp` (and its
//! companion interface declarations from `dialogs_provider.hpp`).
//!
//! Upstream provenance: `videolan/vlc` — `modules/gui/qt/dialogs/dialogs_provider.cpp`
//! Copyright (C) 2006-2009 the VideoLAN team
//! Authors: Clément Stenac <zorglub@videolan.org>, Jean-Baptiste Kempf <jb@videolan.org>
//! License: GPL-2.0-or-later (compatible with LGPL-2.1-or-later core primitives).

use std::collections::BTreeMap;
use std::fmt;

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Extension & UI String Constants (`vlc_interface.h`, `vlc_intf_strings.h`,
// `dialogs_provider.hpp`, `dialogs_provider.cpp`)
// ---------------------------------------------------------------------------

pub const TITLE_EXTENSIONS_MEDIA: &str = "Media Files";
pub const TITLE_EXTENSIONS_VIDEO: &str = "Video Files";
pub const TITLE_EXTENSIONS_AUDIO: &str = "Audio Files";
pub const TITLE_EXTENSIONS_IMAGE: &str = "Image Files";
pub const TITLE_EXTENSIONS_PLAYLIST: &str = "Playlist Files";
pub const TITLE_EXTENSIONS_SUBTITLE: &str = "Subtitle Files";
pub const TITLE_EXTENSIONS_ALL: &str = "All Files";

pub const EXTENSIONS_ALL: &str = "*";

pub const EXTENSIONS_AUDIO: &str = "*.3ga;*.669;*.a52;*.aac;*.ac3;*.adt;*.adts;*.aif;*.aifc;*.aiff;\
    *.alac;*.amb;*.amr;*.aob;*.ape;*.au;*.awb;*.caf;*.dts;*.dsf;*.dff;*.flac;*.it;*.kar;*.m4a;\
    *.m4b;*.m4p;*.m5p;*.mid;*.mka;*.mlp;*.mod;*.mpa;*.mp1;*.mp2;*.mp3;*.mpc;*.mpga;*.mus;*.oga;\
    *.ogg;*.oma;*.opus;*.qcp;*.ra;*.rmi;*.s3m;*.sid;*.spx;*.tak;*.thd;*.tta;*.voc;*.vqf;*.w64;\
    *.wav;*.wma;*.wv;*.xa;*.xm";

pub const EXTENSIONS_VIDEO: &str = "*.3g2;*.3gp;*.3gp2;*.3gpp;*.amrec;*.amv;*.asf;*.avi;*.bik;\
    *.bin;*.crf;*.dav;*.divx;*.drc;*.dv;*.dvr-ms;*.evo;*.f4v;*.flv;*.gvi;*.gxf;*.iso;*.k3g;\
    *.m1v;*.m2v;*.m2t;*.m2ts;*.m4v;*.mkv;*.mov;*.mp2;*.mp2v;*.mp4;*.mp4v;*.mpe;*.mpeg;*.mpeg1;\
    *.mpeg2;*.mpeg4;*.mpg;*.mpv2;*.mts;*.mtv;*.mxf;*.mxg;*.nsv;*.nuv;*.ogg;*.ogm;*.ogv;*.ogx;\
    *.ps;*.qt;*.rec;*.rm;*.rmvb;*.rpl;*.skm;*.thp;*.tod;*.tp;*.ts;*.tts;*.txd;*.vob;*.vp6;*.vro;\
    *.webm;*.wm;*.wmv;*.wtv;*.xesc";

pub const EXTENSIONS_PLAYLIST: &str = "*.asx;*.b4s;*.cue;*.ifo;*.m3u;*.m3u8;*.pls;*.ram;*.rar;\
    *.sdp;*.vlc;*.xspf;*.wax;*.wpl;*.wvx;*.zip;*.conf";

pub const EXTENSIONS_MEDIA: &str = const_concat_media();

const fn const_concat_media() -> &'static str {
    "*.3g2;*.3gp;*.3gp2;*.3gpp;*.amrec;*.amv;*.asf;*.avi;*.bik;*.bin;*.crf;*.dav;*.divx;*.drc;\
    *.dv;*.dvr-ms;*.evo;*.f4v;*.flv;*.gvi;*.gxf;*.iso;*.k3g;*.m1v;*.m2v;*.m2t;*.m2ts;*.m4v;*.mkv;\
    *.mov;*.mp2;*.mp2v;*.mp4;*.mp4v;*.mpe;*.mpeg;*.mpeg1;*.mpeg2;*.mpeg4;*.mpg;*.mpv2;*.mts;\
    *.mtv;*.mxf;*.mxg;*.nsv;*.nuv;*.ogg;*.ogm;*.ogv;*.ogx;*.ps;*.qt;*.rec;*.rm;*.rmvb;*.rpl;\
    *.skm;*.thp;*.tod;*.tp;*.ts;*.tts;*.txd;*.vob;*.vp6;*.vro;*.webm;*.wm;*.wmv;*.wtv;*.xesc;\
    *.3ga;*.669;*.a52;*.aac;*.ac3;*.adt;*.adts;*.aif;*.aifc;*.aiff;*.alac;*.amb;*.amr;*.aob;\
    *.ape;*.au;*.awb;*.caf;*.dts;*.dsf;*.dff;*.flac;*.it;*.kar;*.m4a;*.m4b;*.m4p;*.m5p;*.mid;\
    *.mka;*.mlp;*.mod;*.mpa;*.mp1;*.mp2;*.mp3;*.mpc;*.mpga;*.mus;*.oga;*.ogg;*.oma;*.opus;*.qcp;\
    *.ra;*.rmi;*.s3m;*.sid;*.spx;*.tak;*.thd;*.tta;*.voc;*.vqf;*.w64;*.wav;*.wma;*.wv;*.xa;*.xm;\
    *.asx;*.b4s;*.cue;*.ifo;*.m3u;*.m3u8;*.pls;*.ram;*.rar;*.sdp;*.vlc;*.xspf;*.wax;*.wpl;*.wvx;\
    *.zip;*.conf"
}

pub const EXTENSIONS_SUBTITLE: &str = "*.cdg;*.idx;*.srt;*.sub;*.utf;*.ass;*.ssa;*.aqt;*.jss;\
    *.psb;*.rt;*.sami;*.smi;*.txt;*.smil;*.stl;*.usf;*.dks;*.pjs;*.mpl2;*.mks;*.vtt;*.tt;*.ttml;\
    *.dfxp;*.scc";

pub const I_OP_SEL_FILES: &str = "Select one or more files to open";

#[cfg(any(target_os = "windows", target_os = "macos"))]
pub const I_OP_DIR_WINTITLE: &str = "Open Folder";
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub const I_OP_DIR_WINTITLE: &str = "Open Directory";

pub const EXT_FILTER_MEDIA: u32 = 0x01;
pub const EXT_FILTER_VIDEO: u32 = 0x02;
pub const EXT_FILTER_AUDIO: u32 = 0x04;
pub const EXT_FILTER_PLAYLIST: u32 = 0x08;
pub const EXT_FILTER_SUBTITLE: u32 = 0x10;
pub const EXT_FILTER_DEFAULT: u32 =
    EXT_FILTER_MEDIA | EXT_FILTER_VIDEO | EXT_FILTER_AUDIO | EXT_FILTER_PLAYLIST;

// ---------------------------------------------------------------------------
// Enums & Dialog Identifiers
// ---------------------------------------------------------------------------

/// `vlc_intf_dialog` from `include/vlc_interface.h`.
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
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

impl TryFrom<i32> for IntfDialogId {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        match value {
            1 => Ok(Self::FileSimple),
            2 => Ok(Self::File),
            3 => Ok(Self::Disc),
            4 => Ok(Self::Net),
            5 => Ok(Self::Capture),
            6 => Ok(Self::Sat),
            7 => Ok(Self::Directory),
            8 => Ok(Self::StreamWizard),
            9 => Ok(Self::Wizard),
            10 => Ok(Self::Playlist),
            11 => Ok(Self::Playlists),
            12 => Ok(Self::Messages),
            13 => Ok(Self::FileInfo),
            14 => Ok(Self::Prefs),
            15 => Ok(Self::Bookmarks),
            16 => Ok(Self::Extended),
            17 => Ok(Self::Renderer),
            20 => Ok(Self::PopupMenu),
            21 => Ok(Self::AudioPopupMenu),
            22 => Ok(Self::VideoPopupMenu),
            23 => Ok(Self::MiscPopupMenu),
            30 => Ok(Self::FileGeneric),
            50 => Ok(Self::Interaction),
            51 => Ok(Self::SendKey),
            90 => Ok(Self::UpdateVlc),
            91 => Ok(Self::Vlm),
            99 => Ok(Self::Exit),
            other => Err(VlcError::InvalidArg(format!("unknown vlc_intf_dialog id: {other}"))),
        }
    }
}

/// `DialogsProvider::Mode` (`Show`, `Hide`, `Toggle`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DialogMode {
    Show,
    Hide,
    #[default]
    Toggle,
}

/// `OpenDialog::OpenTab`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum OpenTab {
    #[default]
    OpenFileTab = 0,
    OpenDiscTab = 1,
    OpenNetworkTab = 2,
    OpenCaptureTab = 3,
}

/// `OpenDialog::ActionFlag`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OpenActionFlag {
    #[default]
    OpenAndPlay,
    OpenAndEnqueue,
    OpenAndStream,
    OpenAndSave,
    Select,
}

/// `MediaInfoDialog::panel`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum MediaInfoPanel {
    #[default]
    MetaPanel = 0,
    ExtraMetaPanel = 1,
    InfoPanel = 2,
    InputStatsPanel = 3,
}

/// All managed singleton dialogs listed in `ALL_DIALOG(X)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum DialogId {
    Prefs,
    Open,
    FirstRun,
    Extended,
    Messages,
    GotoTime,
    Vlm,
    Help,
    About,
    MediaInfo,
    Bookmark,
    Podcast,
    Plugin,
    Epg,
    Update,
}

impl DialogId {
    pub const ALL: [Self; 15] = [
        Self::Prefs,
        Self::Open,
        Self::FirstRun,
        Self::Extended,
        Self::Messages,
        Self::GotoTime,
        Self::Vlm,
        Self::Help,
        Self::About,
        Self::MediaInfo,
        Self::Bookmark,
        Self::Podcast,
        Self::Plugin,
        Self::Epg,
        Self::Update,
    ];
}

/// Popup menu slots managed by `DialogsProvider`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum PopupMenuKind {
    Main,
    Audio,
    Video,
    Misc,
}

/// Event types handled by `DialogsProvider::eventFilter` and `customEvent`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum QtEventType {
    Hide,
    Show,
    Close,
    Destroy,
    DialogEvent,
    Other,
}

/// `QMessageBox::Icon` subset used by `DialogsProvider::messageDialog`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MessageIcon {
    #[default]
    NoIcon,
    Information,
    Warning,
    Critical,
    Question,
}

/// `QMessageBox::StandardButton` bitflags / selection.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum StandardButton {
    #[default]
    NoButton = 0x0000_0000,
    Ok = 0x0000_0400,
    Cancel = 0x0040_0000,
    Yes = 0x0000_4000,
    No = 0x0001_0000,
}

/// `MLPlaylistListModel::PlaylistType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaylistType {
    #[default]
    All,
    Audio,
    Video,
}

/// Signals emitted by `DialogsProvider`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum DialogSignal {
    ReleaseMouseEvents,
    ShowToolbarEditorDialog,
    VisibleChanged(DialogId),
}

// ---------------------------------------------------------------------------
// Playlist Export Table (`savePlayingToPlaylist`)
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PlaylistExportFormat {
    pub filter_name: &'static str,
    pub filter_pattern: &'static str,
    pub module: &'static str,
}

pub const PLAYLIST_EXPORT_FORMATS: [PlaylistExportFormat; 4] = [
    PlaylistExportFormat {
        filter_name: "XSPF playlist",
        filter_pattern: "xspf",
        module: "export-xspf",
    },
    PlaylistExportFormat {
        filter_name: "M3U playlist",
        filter_pattern: "m3u",
        module: "export-m3u",
    },
    PlaylistExportFormat {
        filter_name: "M3U8 playlist",
        filter_pattern: "m3u8",
        module: "export-m3u8",
    },
    PlaylistExportFormat {
        filter_name: "HTML playlist",
        filter_pattern: "html",
        module: "export-html",
    },
];

// ---------------------------------------------------------------------------
// Data Transfer Types
// ---------------------------------------------------------------------------

/// Rust equivalent of `intf_dialog_args_t`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IntfDialogArgs {
    pub title: String,
    pub extensions: String,
    pub save: bool,
    pub multiple: bool,
    pub results: Vec<String>,
}

/// Rust equivalent of `DialogEvent`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogEvent {
    pub dialog: i32,
    pub arg: i32,
    pub file_args: Option<IntfDialogArgs>,
}

impl DialogEvent {
    pub fn new(dialog: IntfDialogId, arg: i32, file_args: Option<IntfDialogArgs>) -> Self {
        Self {
            dialog: dialog.as_i32(),
            arg,
            file_args,
        }
    }
}

/// Return value of `DialogsProvider::getTextDialog` mirroring QML map vs C++ `ok*`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextDialogOutput {
    Text(String),
    Map { text: String, ok: bool },
}

/// `vlc::playlist::Media`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlaylistMedia {
    pub mrl: String,
    pub title: String,
    pub options: Vec<String>,
}

/// Target for `DialogsProvider::mediaInfoDialog` overloads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaInfoSource {
    CurrentPanel,
    SharedInputItem { uri: String },
    PlaylistItem { media_uri: Option<String> },
    MediaLibraryItem { item_id: i64, uri: String, preparsed: bool },
}

/// Per-dialog lifecycle & visibility state.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DialogState {
    pub exists: bool,
    pub visible: bool,
    pub current_tab: usize,
    pub action_flag: Option<OpenActionFlag>,
    pub delete_on_close: bool,
    pub event_filter_installed: bool,
    pub transient_parent_set: bool,
}

/// Active preparse state corresponding to `m_parser`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparseRequest {
    pub uri: String,
    pub subitems: bool,
    pub interact: bool,
}

// ---------------------------------------------------------------------------
// Pure Helper Functions (Filter Formatting, URI/Path Logic, Key Translation)
// ---------------------------------------------------------------------------

/// Converts VLC's `|`-delimited extension string into a Qt `QFileDialog` filter string.
///
/// Mirrors `DialogsProvider::openFileGenericDialog` lines 571–581:
/// - Iterates left-to-right over `|` separators; if the remaining count of `|`
///   (before replacement) is even, replaces with `");;"`, else replaces with `"("`.
/// - Replaces `";*"` with `" *"`.
/// - Appends `")"`.
pub fn convert_vlc_extensions_to_qt_filter(raw_extensions: &str) -> String {
    let mut extensions = raw_extensions.to_string();
    let mut search_from = 0usize;

    while let Some(rel_idx) = extensions[search_from..].find('|') {
        let idx = search_from + rel_idx;
        let pipe_count = extensions.matches('|').count();
        let replacement = if pipe_count % 2 == 0 { ");;" } else { "(" };
        extensions.replace_range(idx..idx + 1, replacement);
        search_from = idx + replacement.len();
    }

    extensions = extensions.replace(";*", " *");
    extensions.push(')');
    extensions
}

/// Builds the Qt file filter string used by `DialogsProvider::showSimpleOpen`.
pub fn build_simple_open_filter(filters: u32) -> String {
    let mut file_types = String::new();
    let mut append_filter = |title: &str, exts: &str| {
        file_types.push_str(&format!("{title} ( {exts} );;"));
    };

    if (filters & EXT_FILTER_MEDIA) != 0 {
        append_filter(TITLE_EXTENSIONS_MEDIA, EXTENSIONS_MEDIA);
    }
    if (filters & EXT_FILTER_VIDEO) != 0 {
        append_filter(TITLE_EXTENSIONS_VIDEO, EXTENSIONS_VIDEO);
    }
    if (filters & EXT_FILTER_AUDIO) != 0 {
        append_filter(TITLE_EXTENSIONS_AUDIO, EXTENSIONS_AUDIO);
    }
    if (filters & EXT_FILTER_PLAYLIST) != 0 {
        append_filter(TITLE_EXTENSIONS_PLAYLIST, EXTENSIONS_PLAYLIST);
    }
    if (filters & EXT_FILTER_SUBTITLE) != 0 {
        append_filter(TITLE_EXTENSIONS_SUBTITLE, EXTENSIONS_SUBTITLE);
    }
    append_filter(TITLE_EXTENSIONS_ALL, EXTENSIONS_ALL);

    let mut formatted = file_types.replace(";*", " *");
    if formatted.len() >= 2 {
        formatted.truncate(formatted.len() - 2);
    }
    formatted
}

/// Converts a local filesystem path into a VLC URI with optional scheme (`"file"`, `"directory"`,
/// `"dvd"`, `"bluray"`), mirroring `vlc_path2uri`.
pub fn vlc_path_to_uri(path: &str, scheme: Option<&str>) -> Option<String> {
    if path.is_empty() {
        return None;
    }
    let scheme = scheme.unwrap_or("file");
    let normalized = path.replace('\\', "/");
    let mut encoded = String::with_capacity(normalized.len() + 16);
    encoded.push_str(scheme);
    encoded.push_str("://");
    if !normalized.starts_with('/') {
        encoded.push('/');
    }
    for b in normalized.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' | b':' => {
                encoded.push(*b as char);
            }
            _ => {
                encoded.push_str(&format!("%{:02X}", b));
            }
        }
    }
    Some(encoded)
}

/// Minimal `vlc_uri_fixup` equivalent: trims surrounding whitespace and percent-encodes spaces.
pub fn vlc_uri_fixup(uri: &str) -> Option<String> {
    let trimmed = uri.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(trimmed.replace(' ', "%20"))
}

/// Converts path separators to native OS separators without trailing slash (`toNativeSepNoSlash`).
pub fn to_native_sep_no_slash(path: &str) -> String {
    let trimmed = path.trim_end_matches(['/', '\\']);
    if cfg!(windows) {
        trimmed.replace('/', "\\")
    } else {
        trimmed.replace('\\', "/")
    }
}

/// Converts path separators to native OS separators (`toNativeSeparators`).
pub fn to_native_separators(path: &str) -> String {
    if cfg!(windows) {
        path.replace('/', "\\")
    } else {
        path.replace('\\', "/")
    }
}

/// Resolves directory URI and disc scheme (`dvd` for `VIDEO_TS`, `bluray` for `BDMV`,
/// otherwise `directory`) as in `DialogsProvider::getDirectoryDialog`.
pub fn resolve_directory_uri(local_dir: &str) -> Option<String> {
    if local_dir.is_empty() {
        return None;
    }
    let clean = local_dir.trim_end_matches(['/', '\\']);
    let lower = clean.to_ascii_lowercase();
    let (scheme, target_dir) = if lower.ends_with("/video_ts") || lower.ends_with("\\video_ts") {
        ("dvd", clean.to_string())
    } else if lower.ends_with("/bdmv") || lower.ends_with("\\bdmv") {
        let stripped = &clean[..clean.len() - "bdmv".len()];
        ("bluray", stripped.to_string())
    } else {
        ("directory", clean.to_string())
    };
    vlc_path_to_uri(&to_native_separators(&target_dir), Some(scheme))
}

/// Strips the filename portion from a `file://` URL as in `loadMediaFile`.
pub fn parent_file_dir_from_uri(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file://")?;
    let slash = rest.rfind('/')?;
    Some(format!("file://{}/", &rest[..slash]))
}

/// Builds the ordered playlist export filter strings and resolves the export module for a path.
pub fn build_playlist_export_filters(last_ext: &str) -> Vec<String> {
    let mut filters = Vec::with_capacity(PLAYLIST_EXPORT_FORMATS.len());
    for fmt_entry in PLAYLIST_EXPORT_FORMATS {
        let line = format!("{} (*.{})", fmt_entry.filter_name, fmt_entry.filter_pattern);
        if !last_ext.is_empty() && last_ext == fmt_entry.filter_pattern {
            filters.insert(0, line);
        } else {
            filters.push(line);
        }
    }
    filters
}

/// Resolves `(resolved_path, module_name, ext)` for `savePlayingToPlaylist`.
pub fn resolve_playlist_export_target(
    file: &str,
    selected_filter: &str,
) -> Option<(String, &'static str, &'static str)> {
    if file.is_empty() {
        return None;
    }
    for fmt_entry in PLAYLIST_EXPORT_FORMATS {
        let suffix = format!(".{}", fmt_entry.filter_pattern);
        if file.ends_with(&suffix) {
            return Some((
                to_native_separators(file),
                fmt_entry.module,
                fmt_entry.filter_pattern,
            ));
        }
    }
    for fmt_entry in PLAYLIST_EXPORT_FORMATS {
        if selected_filter.starts_with(fmt_entry.filter_name) {
            let fixed = format!("{file}.{}", fmt_entry.filter_pattern);
            return Some((
                to_native_separators(&fixed),
                fmt_entry.module,
                fmt_entry.filter_pattern,
            ));
        }
    }
    None
}

/// Translates a VLC keycode into a human-readable Qt-style shortcut string (`VLCKeyToString`).
pub fn vlc_key_to_string(key: i32) -> String {
    let base = (key & 0x00FF_FFFF) as u32;
    let base_name = match base {
        0x20 => "Space".to_string(),
        0x0D | 0x0A => "Return".to_string(),
        0x1B => "Esc".to_string(),
        c if (0x21..=0x7E).contains(&c) => ((c as u8) as char).to_ascii_uppercase().to_string(),
        other => format!("Key(0x{other:x})"),
    };

    let mut parts: Vec<&str> = Vec::new();
    let mods = key & !0x00FF_FFFF;
    if (mods & 0x0400_0000) != 0 {
        parts.push("Ctrl");
    }
    if (mods & 0x0800_0000) != 0 {
        parts.push("Alt");
    }
    if (mods & 0x0200_0000) != 0 {
        parts.push("Shift");
    }
    if (mods & 0x1000_0000) != 0 {
        parts.push("Meta");
    }
    parts.push(&base_name);
    parts.join("+")
}

// ---------------------------------------------------------------------------
// Backend Abstraction & Default In-Memory Host
// ---------------------------------------------------------------------------

/// Decouples Qt widget/playlist/VLC-core side effects from `DialogsProvider` state logic.
pub trait DialogsBackend {
    fn free_renderer_menu(&mut self);
    fn libvlc_quit(&mut self);
    fn get_dialog_file_path(&self) -> String;
    fn set_dialog_file_path(&mut self, path: &str);
    fn get_setting(&self, key: &str) -> String;
    fn set_setting(&mut self, key: &str, value: &str);
    fn get_save_file_name(
        &mut self,
        caption: &str,
        dir: &str,
        filter: &str,
    ) -> Option<(String, String)>;
    fn get_open_file_urls(&mut self, caption: &str, dir: &str, filter: &str) -> Vec<String>;
    fn get_existing_directory_url(&mut self, caption: &str, dir: &str) -> Option<String>;
    fn get_text_dialog(&mut self, title: &str, label: &str, placeholder: &str) -> (String, bool);
    fn exec_message_box(
        &mut self,
        text: &str,
        title: &str,
        buttons_mask: u32,
        default_button: StandardButton,
        icon: MessageIcon,
    ) -> StandardButton;
    fn exec_open_url_dialog(&mut self) -> Option<(String, bool)>;
    fn exec_sout_dialog(&mut self, mrl: &str) -> Option<String>;
    fn exec_convert_dialog(&mut self, mrls: &[String]) -> Option<Vec<String>>;
    fn open_playlists_dialog(&mut self, medias: &[PlaylistMedia], playlist_type: PlaylistType);
    fn create_popup_menu(&mut self, kind: PopupMenuKind, show: bool) -> bool;
    fn destroy_popup_menu(&mut self, kind: PopupMenuKind);
    fn trigger_popup_shortcut(&mut self, key_sequence: &str) -> bool;
    fn var_set_key_pressed(&mut self, key: i32);
    fn playlist_append(&mut self, medias: Vec<PlaylistMedia>, start: bool);
    fn playlist_clear(&mut self);
    fn playlist_export(&mut self, path: &str, module: &str);
    fn current_input_uri(&self) -> Option<String>;
    fn add_associated_media(
        &mut self,
        category: EsCategory,
        url: &str,
        select: bool,
        notify: bool,
        check_ext: bool,
    ) -> VlcResult<()>;
}

/// Deterministic in-memory backend for pure-Rust execution and unit testing.
#[derive(Debug, Default)]
pub struct InMemoryDialogsBackend {
    pub renderer_menu_freed: bool,
    pub quit_requested: bool,
    pub dialog_file_path: String,
    pub settings: BTreeMap<String, String>,
    pub next_save_result: Option<(String, String)>,
    pub next_open_urls: Vec<String>,
    pub next_directory_url: Option<String>,
    pub next_text_result: (String, bool),
    pub next_message_button: StandardButton,
    pub next_open_url: Option<(String, bool)>,
    pub next_sout_chain: Option<String>,
    pub next_convert_mrls: Option<Vec<String>>,
    pub opened_playlists_dialogs: Vec<(Vec<PlaylistMedia>, PlaylistType)>,
    pub active_popup_menus: BTreeMap<PopupMenuKind, bool>,
    pub registered_shortcuts: Vec<String>,
    pub triggered_shortcuts: Vec<String>,
    pub forwarded_keys: Vec<i32>,
    pub playlist: Vec<PlaylistMedia>,
    pub last_playlist_start: Option<bool>,
    pub exported_playlists: Vec<(String, String)>,
    pub current_input: Option<String>,
    pub associated_media: Vec<(EsCategory, String)>,
    pub fail_associated_media: bool,
}

impl DialogsBackend for InMemoryDialogsBackend {
    fn free_renderer_menu(&mut self) {
        self.renderer_menu_freed = true;
    }

    fn libvlc_quit(&mut self) {
        self.quit_requested = true;
    }

    fn get_dialog_file_path(&self) -> String {
        self.dialog_file_path.clone()
    }

    fn set_dialog_file_path(&mut self, path: &str) {
        self.dialog_file_path = path.to_string();
    }

    fn get_setting(&self, key: &str) -> String {
        self.settings.get(key).cloned().unwrap_or_default()
    }

    fn set_setting(&mut self, key: &str, value: &str) {
        self.settings.insert(key.to_string(), value.to_string());
    }

    fn get_save_file_name(
        &mut self,
        _caption: &str,
        _dir: &str,
        _filter: &str,
    ) -> Option<(String, String)> {
        self.next_save_result.take()
    }

    fn get_open_file_urls(&mut self, _caption: &str, _dir: &str, _filter: &str) -> Vec<String> {
        std::mem::take(&mut self.next_open_urls)
    }

    fn get_existing_directory_url(&mut self, _caption: &str, _dir: &str) -> Option<String> {
        self.next_directory_url.take()
    }

    fn get_text_dialog(&mut self, _title: &str, _label: &str, _placeholder: &str) -> (String, bool) {
        self.next_text_result.clone()
    }

    fn exec_message_box(
        &mut self,
        _text: &str,
        _title: &str,
        _buttons_mask: u32,
        _default_button: StandardButton,
        _icon: MessageIcon,
    ) -> StandardButton {
        self.next_message_button
    }

    fn exec_open_url_dialog(&mut self) -> Option<(String, bool)> {
        self.next_open_url.take()
    }

    fn exec_sout_dialog(&mut self, _mrl: &str) -> Option<String> {
        self.next_sout_chain.take()
    }

    fn exec_convert_dialog(&mut self, _mrls: &[String]) -> Option<Vec<String>> {
        self.next_convert_mrls.take()
    }

    fn open_playlists_dialog(&mut self, medias: &[PlaylistMedia], playlist_type: PlaylistType) {
        self.opened_playlists_dialogs.push((medias.to_vec(), playlist_type));
    }

    fn create_popup_menu(&mut self, kind: PopupMenuKind, show: bool) -> bool {
        self.active_popup_menus.insert(kind, show);
        true
    }

    fn destroy_popup_menu(&mut self, kind: PopupMenuKind) {
        self.active_popup_menus.remove(&kind);
    }

    fn trigger_popup_shortcut(&mut self, key_sequence: &str) -> bool {
        if self.registered_shortcuts.iter().any(|s| s == key_sequence) {
            self.triggered_shortcuts.push(key_sequence.to_string());
            true
        } else {
            false
        }
    }

    fn var_set_key_pressed(&mut self, key: i32) {
        self.forwarded_keys.push(key);
    }

    fn playlist_append(&mut self, medias: Vec<PlaylistMedia>, start: bool) {
        self.playlist.extend(medias);
        self.last_playlist_start = Some(start);
    }

    fn playlist_clear(&mut self) {
        self.playlist.clear();
    }

    fn playlist_export(&mut self, path: &str, module: &str) {
        self.exported_playlists.push((path.to_string(), module.to_string()));
    }

    fn current_input_uri(&self) -> Option<String> {
        self.current_input.clone()
    }

    fn add_associated_media(
        &mut self,
        category: EsCategory,
        url: &str,
        _select: bool,
        _notify: bool,
        _check_ext: bool,
    ) -> VlcResult<()> {
        if self.fail_associated_media {
            Err(VlcError::Generic("unable to load associated media".to_string()))
        } else {
            self.associated_media.push((category, url.to_string()));
            Ok(())
        }
    }
}

// ---------------------------------------------------------------------------
// DialogsProvider
// ---------------------------------------------------------------------------

/// Pure-Rust state and dispatch controller ported from `DialogsProvider` in
/// `modules/gui/qt/dialogs/dialogs_provider.cpp`.
pub struct DialogsProvider<B: DialogsBackend = InMemoryDialogsBackend> {
    pub backend: B,
    b_is_dying: bool,
    dialogs: BTreeMap<DialogId, DialogState>,
    standalone_media_info_windows: Vec<String>,
    m_parser: Option<PreparseRequest>,
    pub emitted_signals: Vec<DialogSignal>,
    pub warnings: Vec<String>,
}

impl Default for DialogsProvider<InMemoryDialogsBackend> {
    fn default() -> Self {
        Self::new(InMemoryDialogsBackend::default())
    }
}

impl<B: DialogsBackend> Drop for DialogsProvider<B> {
    fn drop(&mut self) {
        self.backend.free_renderer_menu();
    }
}

impl<B: DialogsBackend + fmt::Debug> fmt::Debug for DialogsProvider<B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DialogsProvider")
            .field("b_is_dying", &self.b_is_dying)
            .field("dialogs", &self.dialogs)
            .field("m_parser", &self.m_parser)
            .field("backend", &self.backend)
            .finish()
    }
}

impl<B: DialogsBackend> DialogsProvider<B> {
    pub fn new(backend: B) -> Self {
        Self {
            backend,
            b_is_dying: false,
            dialogs: BTreeMap::new(),
            standalone_media_info_windows: Vec::new(),
            m_parser: None,
            emitted_signals: Vec::new(),
            warnings: Vec::new(),
        }
    }

    pub fn is_dying(&self) -> bool {
        self.b_is_dying
    }

    pub fn standalone_media_info_windows(&self) -> &[String] {
        &self.standalone_media_info_windows
    }

    pub fn active_parser(&self) -> Option<&PreparseRequest> {
        self.m_parser.as_ref()
    }

    pub fn get_save_file_name(
        &mut self,
        caption: &str,
        dir: &str,
        filter: &str,
        selected_filter: Option<&mut String>,
    ) -> String {
        match self.backend.get_save_file_name(caption, dir, filter) {
            Some((path, chosen)) => {
                if let Some(out_filter) = selected_filter {
                    *out_filter = chosen;
                }
                path
            }
            None => String::new(),
        }
    }

    pub fn get_text_dialog(
        &mut self,
        title: &str,
        label: &str,
        placeholder: &str,
        has_ok_out: Option<&mut bool>,
    ) -> TextDialogOutput {
        let (ret, ok) = self.backend.get_text_dialog(title, label, placeholder);
        match has_ok_out {
            Some(out) => {
                *out = ok;
                TextDialogOutput::Text(ret)
            }
            None => TextDialogOutput::Map { text: ret, ok },
        }
    }

    pub fn quit(&mut self) {
        if self.b_is_dying {
            return;
        }
        self.b_is_dying = true;
        self.backend.libvlc_quit();
    }

    pub fn custom_event(&mut self, event: &mut DialogEvent) {
        let Ok(dialog_id) = IntfDialogId::try_from(event.dialog) else {
            self.warnings.push("unimplemented dialog".to_string());
            return;
        };

        match dialog_id {
            IntfDialogId::FileSimple | IntfDialogId::File => self.open_dialog(),
            IntfDialogId::FileGeneric => {
                self.open_file_generic_dialog(event.file_args.as_mut());
            }
            IntfDialogId::Disc => self.open_disc_dialog(),
            IntfDialogId::Net => self.open_net_dialog(),
            IntfDialogId::Sat | IntfDialogId::Capture => self.open_capture_dialog(),
            IntfDialogId::Directory => self.pl_append_dir(),
            IntfDialogId::Playlist => {
                // FIXME upstream: playlistDialog() commented out.
            }
            IntfDialogId::Messages => self.messages_dialog(0),
            IntfDialogId::FileInfo => self.media_info_dialog(),
            IntfDialogId::Prefs => self.prefs_dialog(),
            IntfDialogId::Bookmarks => self.bookmarks_dialog(),
            IntfDialogId::Extended => self.extended_dialog(),
            IntfDialogId::SendKey => self.send_key(event.arg),
            IntfDialogId::Vlm => self.vlm_dialog(),
            IntfDialogId::PopupMenu => {
                self.backend.destroy_popup_menu(PopupMenuKind::Main);
                let show = event.arg != 0;
                if show {
                    self.emitted_signals.push(DialogSignal::ReleaseMouseEvents);
                    self.backend.create_popup_menu(PopupMenuKind::Main, true);
                }
            }
            IntfDialogId::AudioPopupMenu => {
                self.backend.destroy_popup_menu(PopupMenuKind::Audio);
                let show = event.arg != 0;
                if show {
                    self.backend.create_popup_menu(PopupMenuKind::Audio, true);
                }
            }
            IntfDialogId::VideoPopupMenu => {
                self.backend.destroy_popup_menu(PopupMenuKind::Video);
                let show = event.arg != 0;
                if show {
                    self.backend.create_popup_menu(PopupMenuKind::Video, true);
                }
            }
            IntfDialogId::MiscPopupMenu => {
                self.backend.destroy_popup_menu(PopupMenuKind::Misc);
                let show = event.arg != 0;
                if show {
                    self.backend.create_popup_menu(PopupMenuKind::Misc, true);
                }
            }
            IntfDialogId::Wizard | IntfDialogId::StreamWizard => self.open_and_streaming_dialogs(),
            IntfDialogId::UpdateVlc => self.update_dialog(DialogMode::Toggle),
            IntfDialogId::Exit => self.quit(),
            IntfDialogId::Playlists | IntfDialogId::Renderer | IntfDialogId::Interaction => {
                self.warnings.push("unimplemented dialog".to_string());
            }
        }
    }

    pub fn event_filter(&mut self, watched: DialogId, event_type: QtEventType) -> bool {
        if matches!(
            event_type,
            QtEventType::Hide | QtEventType::Show | QtEventType::Close | QtEventType::Destroy
        ) {
            if self.dialogs.get(&watched).is_some_and(|d| d.exists) {
                self.emitted_signals.push(DialogSignal::VisibleChanged(watched));
            }
        }
        false
    }

    fn ensure_dialog(&mut self, id: DialogId) -> &mut DialogState {
        let entry = self.dialogs.entry(id).or_default();
        if !entry.exists {
            entry.exists = true;
            entry.event_filter_installed = true;
        }
        entry
    }

    fn toggle_dialog_visible(&mut self, id: DialogId) {
        let st = self.ensure_dialog(id);
        st.visible = !st.visible;
    }

    pub fn dialog_visible(&self, id: DialogId) -> bool {
        self.dialogs.get(&id).is_some_and(|d| d.exists && d.visible)
    }

    pub fn prefs_dialog(&mut self) {
        let exists = self.dialogs.get(&DialogId::Prefs).is_some_and(|d| d.exists);
        if !exists {
            let st = self.dialogs.entry(DialogId::Prefs).or_default();
            st.exists = true;
            st.delete_on_close = true;
            st.event_filter_installed = true;
            st.visible = true;
        } else {
            // reject() closes and deletes WA_DeleteOnClose dialog.
            if let Some(st) = self.dialogs.get_mut(&DialogId::Prefs) {
                st.visible = false;
                st.exists = false;
            }
        }
    }

    pub fn first_run_dialog(&mut self) {
        let st = self.ensure_dialog(DialogId::FirstRun);
        st.transient_parent_set = true;
        st.visible = true;
    }

    pub fn extended_dialog(&mut self) {
        let st = self.ensure_dialog(DialogId::Extended);
        if !st.visible || st.current_tab != 0 {
            st.current_tab = 0;
            st.visible = true;
        } else {
            st.visible = false;
        }
    }

    pub fn synchro_dialog(&mut self) {
        let st = self.ensure_dialog(DialogId::Extended);
        if !st.visible || st.current_tab != 2 {
            st.current_tab = 2;
            st.visible = true;
        } else {
            st.visible = false;
        }
    }

    pub fn messages_dialog(&mut self, page: usize) {
        let st = self.ensure_dialog(DialogId::Messages);
        if !st.visible || page != 0 {
            st.current_tab = page;
            st.visible = true;
        } else {
            st.visible = !st.visible;
        }
    }

    pub fn goto_time_dialog(&mut self) {
        self.toggle_dialog_visible(DialogId::GotoTime);
    }

    pub fn vlm_dialog(&mut self) {
        self.toggle_dialog_visible(DialogId::Vlm);
    }

    pub fn help_dialog(&mut self) {
        self.toggle_dialog_visible(DialogId::Help);
    }

    pub fn update_dialog(&mut self, mode: DialogMode) {
        self.ensure_dialog(DialogId::Update);
        match mode {
            DialogMode::Show => {
                if let Some(st) = self.dialogs.get_mut(&DialogId::Update) {
                    st.visible = true;
                }
            }
            DialogMode::Hide => {
                if let Some(st) = self.dialogs.get_mut(&DialogId::Update) {
                    st.visible = false;
                }
            }
            DialogMode::Toggle => self.toggle_dialog_visible(DialogId::Update),
        }
    }

    pub fn about_dialog(&mut self) {
        self.toggle_dialog_visible(DialogId::About);
    }

    pub fn media_info_dialog(&mut self) {
        let st = self.ensure_dialog(DialogId::MediaInfo);
        let meta_tab = MediaInfoPanel::MetaPanel as usize;
        if !st.visible || st.current_tab != meta_tab {
            st.current_tab = meta_tab;
            st.visible = true;
        } else {
            st.visible = false;
        }
    }

    pub fn media_info_dialog_for(&mut self, source: MediaInfoSource) {
        match source {
            MediaInfoSource::CurrentPanel => self.media_info_dialog(),
            MediaInfoSource::SharedInputItem { uri } => {
                self.standalone_media_info_windows.push(uri);
            }
            MediaInfoSource::PlaylistItem { media_uri } => {
                if let Some(uri) = media_uri {
                    self.standalone_media_info_windows.push(uri);
                }
            }
            MediaInfoSource::MediaLibraryItem {
                item_id: _,
                uri,
                preparsed,
            } => {
                if preparsed {
                    self.standalone_media_info_windows.push(uri);
                } else {
                    self.m_parser = Some(PreparseRequest {
                        uri,
                        subitems: true,
                        interact: false,
                    });
                }
            }
        }
    }

    /// Completes an active preparse request (`on_preparse_ended`).
    pub fn complete_preparse(&mut self, status: VlcResult<()>) {
        let Some(req) = self.m_parser.take() else {
            return;
        };
        if let Err(err) = status {
            self.warnings.push(format!(
                "Could not preparse input item {}: {err}",
                req.uri
            ));
        }
        self.standalone_media_info_windows.push(req.uri);
    }

    pub fn question_dialog(&mut self, text: &str, title: &str) -> bool {
        let mask = (StandardButton::Yes as u32) | (StandardButton::No as u32);
        let res = self.backend.exec_message_box(
            text,
            title,
            mask,
            StandardButton::No,
            MessageIcon::Question,
        );
        res == StandardButton::Yes
    }

    pub fn media_codec_dialog(&mut self) {
        let st = self.ensure_dialog(DialogId::MediaInfo);
        let info_tab = MediaInfoPanel::InfoPanel as usize;
        if !st.visible || st.current_tab != info_tab {
            st.current_tab = info_tab;
            st.visible = true;
        } else {
            st.visible = false;
        }
    }

    pub fn message_dialog(
        &mut self,
        text: &str,
        title: &str,
        buttons_mask: u32,
        default_button: StandardButton,
        icon: MessageIcon,
    ) -> StandardButton {
        self.backend
            .exec_message_box(text, title, buttons_mask, default_button, icon)
    }

    pub fn playlists_dialog(&mut self, medias: &[PlaylistMedia], playlist_type: PlaylistType) {
        self.backend.open_playlists_dialog(medias, playlist_type);
    }

    pub fn bookmarks_dialog(&mut self) {
        self.toggle_dialog_visible(DialogId::Bookmark);
    }

    pub fn podcast_configure_dialog(&mut self) {
        self.toggle_dialog_visible(DialogId::Podcast);
    }

    pub fn plugin_dialog(&mut self) {
        self.toggle_dialog_visible(DialogId::Plugin);
    }

    pub fn epg_dialog(&mut self) {
        self.toggle_dialog_visible(DialogId::Epg);
    }

    pub fn set_popup_menu(&mut self) {
        self.backend.create_popup_menu(PopupMenuKind::Main, true);
    }

    pub fn destroy_popup_menu(&mut self) {
        self.backend.destroy_popup_menu(PopupMenuKind::Main);
    }

    pub fn open_file_generic_dialog(&mut self, arg: Option<&mut IntfDialogArgs>) {
        let Some(p_arg) = arg else {
            self.warnings
                .push("openFileGenericDialog() called with NULL arg".to_string());
            return;
        };

        let extensions = convert_vlc_extensions_to_qt_filter(&p_arg.extensions);
        let dir = self.backend.get_dialog_file_path();

        if p_arg.save {
            let file = self.get_save_file_name(&p_arg.title, &dir, &extensions, None);
            if !file.is_empty() {
                p_arg.results = vec![to_native_sep_no_slash(&file)];
            } else {
                p_arg.results.clear();
            }
        } else {
            let urls = self
                .backend
                .get_open_file_urls(&p_arg.title, &dir, &extensions);
            if let Some(last) = urls.last() {
                self.backend.set_dialog_file_path(last);
            }
            p_arg.results = urls;
        }
    }

    pub fn open_dialog_tab(&mut self, tab: OpenTab) {
        let st = self.ensure_dialog(DialogId::Open);
        st.current_tab = tab as usize;
        st.action_flag = Some(OpenActionFlag::OpenAndPlay);
        st.visible = true;
    }

    pub fn open_dialog(&mut self) {
        self.open_dialog_tab(OpenTab::OpenFileTab);
    }

    pub fn open_file_dialog(&mut self) {
        self.open_dialog_tab(OpenTab::OpenFileTab);
    }

    pub fn open_disc_dialog(&mut self) {
        self.open_dialog_tab(OpenTab::OpenDiscTab);
    }

    pub fn open_net_dialog(&mut self) {
        self.open_dialog_tab(OpenTab::OpenNetworkTab);
    }

    pub fn open_capture_dialog(&mut self) {
        self.open_dialog_tab(OpenTab::OpenCaptureTab);
    }

    pub fn pl_append_dialog(&mut self, tab: OpenTab) {
        let st = self.ensure_dialog(DialogId::Open);
        st.current_tab = tab as usize;
        st.action_flag = Some(OpenActionFlag::OpenAndEnqueue);
        st.visible = true;
    }

    pub fn show_simple_open(
        &mut self,
        help: &str,
        filters: u32,
        path: &str,
    ) -> Vec<String> {
        let file_types = build_simple_open_filter(filters);
        let caption = if help.is_empty() { I_OP_SEL_FILES } else { help };
        let dir = if path.is_empty() {
            self.backend.get_dialog_file_path()
        } else {
            path.to_string()
        };

        let urls = self.backend.get_open_file_urls(caption, &dir, &file_types);
        if let Some(last) = urls.last() {
            self.backend.set_dialog_file_path(last);
        }
        urls
    }

    pub fn simple_open_dialog(&mut self, start: bool) {
        let mut urls = self.show_simple_open("", EXT_FILTER_DEFAULT, "");
        urls.sort();
        let medias: Vec<PlaylistMedia> = urls
            .into_iter()
            .map(|mrl| PlaylistMedia {
                mrl,
                title: String::new(),
                options: Vec::new(),
            })
            .collect();
        if !medias.is_empty() {
            self.backend.playlist_append(medias, start);
        }
    }

    pub fn open_url_dialog(&mut self) {
        let Some((raw_url, should_enqueue)) = self.backend.exec_open_url_dialog() else {
            return;
        };
        if raw_url.is_empty() {
            return;
        }
        let fixed = if !raw_url.contains("://") {
            vlc_path_to_uri(&raw_url, None)
        } else {
            vlc_uri_fixup(&raw_url)
        };
        let Some(url) = fixed else {
            return;
        };
        let medias = vec![PlaylistMedia {
            mrl: url,
            title: String::new(),
            options: Vec::new(),
        }];
        self.backend.playlist_append(medias, !should_enqueue);
    }

    pub fn get_directory_dialog(&mut self) -> String {
        let dir_path = self.backend.get_dialog_file_path();
        let Some(dir_url) = self
            .backend
            .get_existing_directory_url(I_OP_DIR_WINTITLE, &dir_path)
        else {
            return String::new();
        };
        if dir_url.is_empty() {
            return String::new();
        }
        self.backend.set_dialog_file_path(&dir_url);
        let local_dir = dir_url.strip_prefix("file://").unwrap_or(&dir_url);
        resolve_directory_uri(local_dir).unwrap_or_default()
    }

    fn open_directory(&mut self, go: bool) {
        let uri = self.get_directory_dialog();
        if !uri.is_empty() {
            let medias = vec![PlaylistMedia {
                mrl: uri,
                title: String::new(),
                options: Vec::new(),
            }];
            self.backend.playlist_append(medias, go);
        }
    }

    pub fn pl_open_dir(&mut self) {
        self.open_directory(true);
    }

    pub fn pl_append_dir(&mut self) {
        self.open_directory(false);
    }

    pub fn save_playing_to_playlist(&mut self) {
        let ext = self.backend.get_setting("last-playlist-ext");
        let filters = build_playlist_export_filters(&ext).join(";;");
        let mut selected = String::new();
        let dir = self.backend.get_dialog_file_path();
        let file = self.get_save_file_name(
            "Save play queue as...",
            &dir,
            &filters,
            Some(&mut selected),
        );

        if let Some((native_file, module, last_ext)) =
            resolve_playlist_export_target(&file, &selected)
        {
            self.backend.playlist_export(&native_file, module);
            self.backend.set_setting("last-playlist-ext", last_ext);
        }
    }

    pub fn streaming_dialog(
        &mut self,
        mrls: &[String],
        b_transcode_only: bool,
        options: &[String],
    ) {
        let output_mrls: Vec<String> = if !b_transcode_only {
            if mrls.is_empty() {
                return;
            }
            match self.backend.exec_sout_dialog(&mrls[0]) {
                Some(chain) => vec![chain],
                None => return,
            }
        } else {
            match self.backend.exec_convert_dialog(mrls) {
                Some(chains) => {
                    self.backend.playlist_clear();
                    chains
                }
                None => return,
            }
        };

        let mut output_medias = Vec::with_capacity(output_mrls.len());
        for (idx, chain) in output_mrls.iter().enumerate() {
            let Some(mrl) = mrls.get(idx) else {
                break;
            };
            let title = format!("Converting {mrl}");
            let mut combined_options = options.to_vec();
            combined_options.extend(chain.split(" :").map(str::to_string));
            output_medias.push(PlaylistMedia {
                mrl: mrl.clone(),
                title,
                options: combined_options,
            });
        }

        if !output_medias.is_empty() {
            self.backend.playlist_append(output_medias, true);
        }
    }

    pub fn streaming_dialog_from_urls(&mut self, urls: &[String], b_stream: bool) {
        if urls.is_empty() {
            return;
        }
        self.streaming_dialog(urls, b_stream, &[]);
    }

    pub fn open_and_streaming_dialogs(&mut self) {
        let st = self.ensure_dialog(DialogId::Open);
        st.current_tab = OpenTab::OpenFileTab as usize;
        st.action_flag = Some(OpenActionFlag::OpenAndStream);
        st.visible = true;
    }

    pub fn open_and_transcoding_dialogs(&mut self) {
        let st = self.ensure_dialog(DialogId::Open);
        st.current_tab = OpenTab::OpenFileTab as usize;
        st.action_flag = Some(OpenActionFlag::OpenAndSave);
        st.visible = true;
    }

    fn load_media_file(&mut self, category: EsCategory, filter: u32, dialog_title: &str) {
        let Some(input_uri) = self.backend.current_input_uri() else {
            return;
        };
        let dir_url = parent_file_dir_from_uri(&input_uri).unwrap_or_default();
        let urls = self.show_simple_open(dialog_title, filter, &dir_url);

        for url in urls {
            if self
                .backend
                .add_associated_media(category, &url, true, true, false)
                .is_err()
            {
                self.warnings.push(format!(
                    "unable to load media from '{}', category({:?})",
                    url, category
                ));
            }
        }
    }

    pub fn load_subtitles_file(&mut self) {
        self.load_media_file(EsCategory::Spu, EXT_FILTER_SUBTITLE, "Open subtitles...");
    }

    pub fn load_audio_file(&mut self) {
        self.load_media_file(EsCategory::Audio, EXT_FILTER_AUDIO, "Open audio...");
    }

    pub fn load_video_file(&mut self) {
        self.load_media_file(EsCategory::Video, EXT_FILTER_VIDEO, "Open video...");
    }

    pub fn send_key(&mut self, key: i32) {
        let kseq0 = vlc_key_to_string(key);
        self.backend.create_popup_menu(PopupMenuKind::Main, false);

        if self.backend.trigger_popup_shortcut(&kseq0) {
            return;
        }
        self.backend.var_set_key_pressed(key);
    }
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_vlc_extensions_and_simple_open_filters() {
        let qt_filter = convert_vlc_extensions_to_qt_filter("Images|*.png;*.jpg|Text|*.txt");
        assert_eq!(qt_filter, "Images(*.png *.jpg);;Text(*.txt)");

        let simple = build_simple_open_filter(EXT_FILTER_SUBTITLE);
        assert!(simple.starts_with("Subtitle Files ( *.cdg *.idx"));
        assert!(simple.ends_with("All Files ( * )"));
        assert!(!simple.ends_with(";;"));
    }

    #[test]
    fn resolves_directory_schemes_and_playlist_export() {
        let dvd = resolve_directory_uri("/media/movie/VIDEO_TS").unwrap();
        assert!(dvd.starts_with("dvd://"));

        let bluray = resolve_directory_uri("/media/disc/BDMV").unwrap();
        assert!(bluray.starts_with("bluray://"));
        assert!(!bluray.contains("BDMV"));

        let filters = build_playlist_export_filters("m3u8");
        assert_eq!(filters[0], "M3U8 playlist (*.m3u8)");

        let target = resolve_playlist_export_target("/tmp/queue", "XSPF playlist (*.xspf)").unwrap();
        assert_eq!(target.1, "export-xspf");
        assert_eq!(target.2, "xspf");
        assert!(target.0.ends_with(".xspf"));
    }

    #[test]
    fn toggles_dialogs_and_tracks_visibility_and_quit() {
        let mut dp = DialogsProvider::default();

        // Prefs toggle: open then reject/close
        dp.prefs_dialog();
        assert!(dp.dialog_visible(DialogId::Prefs));
        dp.prefs_dialog();
        assert!(!dp.dialog_visible(DialogId::Prefs));

        // Extended vs Synchro tab switching
        dp.extended_dialog();
        assert!(dp.dialog_visible(DialogId::Extended));
        dp.synchro_dialog();
        assert!(dp.dialog_visible(DialogId::Extended));
        dp.synchro_dialog();
        assert!(!dp.dialog_visible(DialogId::Extended));

        // Event filter emits visibility signal only for instantiated dialogs
        dp.event_filter(DialogId::Extended, QtEventType::Hide);
        assert_eq!(
            dp.emitted_signals,
            vec![DialogSignal::VisibleChanged(DialogId::Extended)]
        );

        dp.quit();
        assert!(dp.is_dying());
        assert!(dp.backend.quit_requested);
    }

    #[test]
    fn custom_event_dispatches_open_popup_sendkey_and_streaming() {
        let mut dp = DialogsProvider::default();
        dp.backend.registered_shortcuts.push("Ctrl+P".to_string());

        let mut popup_evt = DialogEvent::new(IntfDialogId::PopupMenu, 1, None);
        dp.custom_event(&mut popup_evt);
        assert!(dp
            .emitted_signals
            .contains(&DialogSignal::ReleaseMouseEvents));
        assert_eq!(
            dp.backend.active_popup_menus.get(&PopupMenuKind::Main),
            Some(&true)
        );

        // Matched shortcut triggers menu action; unmatched forwards to key-pressed
        dp.send_key(0x0400_0000 | (b'p' as i32));
        dp.send_key(b' ' as i32);
        assert_eq!(dp.backend.triggered_shortcuts, vec!["Ctrl+P"]);
        assert_eq!(dp.backend.forwarded_keys, vec![b' ' as i32]);

        // Streaming / transcode chain splitting on " :"
        dp.backend.next_convert_mrls = Some(vec![":sout=#transcode{}:std{} :no-sout-all".to_string()]);
        dp.streaming_dialog(&["file:///tmp/in.mkv".to_string()], true, &["--quiet".to_string()]);
        assert_eq!(dp.backend.playlist.len(), 1);
        assert_eq!(dp.backend.playlist[0].title, "Converting file:///tmp/in.mkv");
        assert_eq!(
            dp.backend.playlist[0].options,
            vec![
                "--quiet".to_string(),
                ":sout=#transcode{}:std{}".to_string(),
                "no-sout-all".to_string()
            ]
        );
    }

    #[test]
    fn loads_associated_media_and_preparses_ml_items() {
        let mut dp = DialogsProvider::default();
        dp.backend.current_input = Some("file:///movies/demo.mkv".to_string());
        dp.backend.next_open_urls = vec!["file:///movies/demo.srt".to_string()];
        dp.load_subtitles_file();
        assert_eq!(
            dp.backend.associated_media,
            vec![(EsCategory::Spu, "file:///movies/demo.srt".to_string())]
        );

        dp.media_info_dialog_for(MediaInfoSource::MediaLibraryItem {
            item_id: 42,
            uri: "file:///music/track.flac".to_string(),
            preparsed: false,
        });
        assert!(dp.active_parser().is_some());
        dp.complete_preparse(Ok(()));
        assert!(dp.active_parser().is_none());
        assert_eq!(
            dp.standalone_media_info_windows(),
            &["file:///music/track.flac".to_string()]
        );
    }
}
