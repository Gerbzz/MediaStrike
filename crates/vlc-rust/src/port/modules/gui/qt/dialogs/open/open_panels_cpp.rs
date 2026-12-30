//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/open/open_panels.cpp`
//! (and its companion `open_panels.hpp` panel declarations).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/qt/dialogs/open/open_panels.cpp`
//! - Copyright (C) 2006-2009 the VideoLAN team
//! - Copyright (C) 2007 Société des arts technologiques
//! - Copyright (C) 2007 Savoir-faire Linux
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! This module implements the state machines, MRL/URI builders, option
//! escaping, device pattern matchers, and panel logic for VLC's Qt Open
//! dialog panels: [`FileOpenPanel`], [`DiscOpenPanel`], [`NetOpenPanel`],
//! and [`CaptureOpenPanel`].

use std::collections::HashSet;
use std::fmt;

use crate::prelude::*;

/// Interactive dialog context (`OpenPanel::CONTEXT_INTERACTIVE`).
pub const CONTEXT_INTERACTIVE: i32 = 0;

/// Batch / non-interactive dialog context (`OpenPanel::CONTEXT_BATCH`).
pub const CONTEXT_BATCH: i32 = 1;

/// Tooltip shown for device/folder selection on Unix/Windows (`I_DEVICE_TOOLTIP`).
pub const DEVICE_TOOLTIP_DIR: &str = "Select a device or a VIDEO_TS directory";

/// Tooltip shown for device/folder selection on macOS (`I_DEVICE_TOOLTIP`).
pub const DEVICE_TOOLTIP_FOLDER: &str = "Select a device or a VIDEO_TS folder";

/// Capture module names indexed by [`CaptureDeviceType`] (`psz_devModule`).
pub const DEV_MODULES: [&str; 6] = ["v4l2", "pvr", "dtv", "dshow", "screen", "jack"];

/// Glob patterns used when scanning `/dev/` for optical disc devices (`ppsz_discdevices`).
pub const DISC_DEVICE_PATTERNS: [&str; 5] = ["sr*", "sg*", "scd*", "dvd*", "cd*"];

/// Glob patterns used when scanning `/dev/` for V4L2 video devices (`ppsz_v4lvdevices`).
pub const V4L2_VIDEO_PATTERNS: [&str; 1] = ["video*"];

/// Maximum number of recent network MRL entries retained in `NetOpenPanel`.
pub const MAX_RECENT_NET_URLS: usize = 10;

/// Default, minimum, and maximum screen capture FPS values.
pub const SCREEN_FPS_DEFAULT: f64 = 1.0;
pub const SCREEN_FPS_MIN: f64 = 0.01;
pub const SCREEN_FPS_MAX: f64 = 100.0;

/// Default and maximum JACK audio channel counts.
pub const JACK_CHANNELS_DEFAULT: u32 = 2;
pub const JACK_CHANNELS_MAX: u32 = 255;

/// DVB-C / Clear-QAM modulation choices `(display_label, option_value)`.
pub const DVB_QAM_MODULATIONS: [(&str, &str); 6] = [
    ("Automatic", "QAM"),
    ("256-QAM", "256QAM"),
    ("128-QAM", "128QAM"),
    ("64-QAM", "64QAM"),
    ("32-QAM", "32QAM"),
    ("16-QAM", "16QAM"),
];

/// DVB-S2 PSK/APSK modulation choices `(display_label, option_value)`.
pub const DVB_PSK_MODULATIONS: [(&str, &str); 5] = [
    ("QPSK", "QPSK"),
    ("DQPSK", "DQPSK"),
    ("8-PSK", "8PSK"),
    ("16-APSK", "16APSK"),
    ("32-APSK", "32APSK"),
];

/// Context mode for `OpenPanel` (`OpenPanel::CONTEXT_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum OpenContext {
    #[default]
    Interactive = CONTEXT_INTERACTIVE,
    Batch = CONTEXT_BATCH,
}

impl OpenContext {
    pub const fn from_raw(value: i32) -> Self {
        if value == CONTEXT_BATCH {
            Self::Batch
        } else {
            Self::Interactive
        }
    }
}

/// Capture device categories matching the upstream anonymous enum in `open_panels.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(usize)]
pub enum CaptureDeviceType {
    V4l2 = 0,
    Pvr = 1,
    Dtv = 2,
    Dshow = 3,
    Screen = 4,
    Jack = 5,
}

impl CaptureDeviceType {
    /// Returns the VLC module name associated with this capture device type.
    pub const fn module_name(self) -> &'static str {
        DEV_MODULES[self as usize]
    }

    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::V4l2),
            1 => Some(Self::Pvr),
            2 => Some(Self::Dtv),
            3 => Some(Self::Dshow),
            4 => Some(Self::Screen),
            5 => Some(Self::Jack),
            _ => None,
        }
    }
}

/// Optical disc types (`DiscOpenPanel::DiscType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DiscType {
    #[default]
    None,
    Dvd,
    Vcd,
    Cdda,
    Brd,
    Dvda,
}

/// Digital TV delivery systems supported by `CaptureOpenPanel` (`DTV_DEVICE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DvbDeliverySystem {
    DvbC,
    DvbS,
    DvbS2,
    #[default]
    DvbT,
    DvbT2,
    Atsc,
    Cqam,
}

impl DvbDeliverySystem {
    pub const fn scheme(self) -> &'static str {
        match self {
            Self::DvbC => "dvb-c://",
            Self::DvbS => "dvb-s://",
            Self::DvbS2 => "dvb-s2://",
            Self::DvbT => "dvb-t://",
            Self::DvbT2 => "dvb-t2://",
            Self::Atsc => "atsc://",
            Self::Cqam => "cqam://",
        }
    }
}

/// MRL emission payload produced by `updateMRL()`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MrlUpdate {
    /// Primary media items (`fileList` emitted via `mrlUpdated(fileList, mrl)`).
    pub items: Vec<String>,
    /// Input options string (`mrl` / `opts` emitted via `mrlUpdated(fileList, mrl)`).
    pub options: String,
    /// Caching variable name emitted via `methodChanged(...)`.
    pub caching_method: String,
}

/// Common panel contract corresponding to `OpenPanel` in `open_panels.hpp`.
pub trait OpenPanel {
    fn clear(&mut self);
    fn on_focus(&mut self) {}
    fn on_accept(&mut self) {}
    fn accept(&mut self) {}
    fn update_context(&mut self, context: OpenContext);
    fn context(&self) -> OpenContext;
    fn update_mrl(&mut self) -> VlcResult<MrlUpdate>;
}

/// Escapes `:` as `\:` for VLC MRL option strings (`colon_escape` in `qt_dirs.hpp`).
pub fn colon_escape(input: &str) -> String {
    input.replace(':', "\\:")
}

/// Unescapes `\:` back to `:` and trims surrounding whitespace (`colon_unescape`).
pub fn colon_unescape(input: &str) -> String {
    input.replace("\\:", ":").trim().to_string()
}

/// Removes a single trailing `'/'` when the string length is greater than 1 (`removeTrailingSlash`).
pub fn remove_trailing_slash(input: &str) -> String {
    if input.len() > 1 && input.ends_with('/') {
        input[..input.len() - 1].to_string()
    } else {
        input.to_string()
    }
}

/// Converts `'/'` separators to platform-native separators (`QDir::toNativeSeparators`).
pub fn to_native_separators(input: &str) -> String {
    if cfg!(windows) {
        input.replace('/', "\\")
    } else {
        input.to_string()
    }
}

/// Removes a trailing `'/'` and converts separators to native form (`toNativeSepNoSlash`).
pub fn to_native_sep_no_slash(input: &str) -> String {
    let trimmed = remove_trailing_slash(input);
    to_native_separators(&trimmed)
}

/// Matches a simple `*`-wildcard pattern such as `sr*`, `video*`, or `pcmC*D*c`.
pub fn glob_match_simple(pattern: &str, candidate: &str) -> bool {
    let p = pattern.as_bytes();
    let s = candidate.as_bytes();
    let (mut pi, mut si) = (0usize, 0usize);
    let (mut star_p, mut star_s) = (None, 0usize);

    while si < s.len() {
        if pi < p.len() && p[pi] == s[si] {
            pi += 1;
            si += 1;
        } else if pi < p.len() && p[pi] == b'*' {
            star_p = Some(pi);
            pi += 1;
            star_s = si;
        } else if let Some(sp) = star_p {
            pi = sp + 1;
            star_s += 1;
            si = star_s;
        } else {
            return false;
        }
    }

    while pi < p.len() && p[pi] == b'*' {
        pi += 1;
    }
    pi == p.len()
}

/// Converts an ALSA device node name (e.g. `pcmC0D1c`) into `hw:0,1`, matching
/// the regex chain in `CaptureOpenPanel::initialize()` for V4L2 and PVR panels.
pub fn format_alsa_device_node(node_name: &str) -> Option<String> {
    if !glob_match_simple("pcmC*D*c", node_name) {
        return None;
    }
    let stripped = node_name.strip_prefix("pcmC")?.strip_suffix('c')?;
    let mut parts = stripped.splitn(2, 'D');
    let card = parts.next()?;
    let dev = parts.next()?;
    if card.is_empty() || dev.is_empty() {
        return None;
    }
    Some(format!("hw:{card},{dev}"))
}

fn is_uri_unreserved(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~')
}

fn push_percent_encoded_path(out: &mut String, path: &str) {
    for &b in path.as_bytes() {
        if is_uri_unreserved(b) || b == b'/' || b == b':' {
            out.push(b as char);
        } else {
            use std::fmt::Write;
            let _ = write!(out, "%{b:02X}");
        }
    }
}

/// Pure-Rust equivalent of `vlc_path2uri(path, scheme)` used by `DiscOpenPanel`
/// and `FileOpenPanel`.
pub fn vlc_path_to_uri(path: &str, scheme: Option<&str>) -> VlcResult<String> {
    if path.is_empty() {
        return Err(VlcError::InvalidArg("empty path".to_string()));
    }
    let scheme = scheme.unwrap_or("file");
    if scheme.is_empty()
        || !scheme
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
    {
        return Err(VlcError::InvalidArg(format!("invalid URI scheme: {scheme}")));
    }

    let normalized = path.replace('\\', "/");
    let mut out = String::with_capacity(scheme.len() + normalized.len() + 8);
    out.push_str(scheme);
    out.push_str("://");

    let bytes = normalized.as_bytes();
    // UNC path: //server/share
    if let Some(unc) = normalized.strip_prefix("//") {
        push_percent_encoded_path(&mut out, unc);
        return Ok(out);
    }

    // Windows drive path: C:/...
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        out.push('/');
        push_percent_encoded_path(&mut out, &normalized);
        return Ok(out);
    }

    // POSIX absolute path: /dev/sr0
    if normalized.starts_with('/') {
        push_percent_encoded_path(&mut out, &normalized);
        return Ok(out);
    }

    // Relative path
    out.push('/');
    push_percent_encoded_path(&mut out, &normalized);
    Ok(out)
}

/// Extracts a local filesystem path from a `file://` URI or returns the input
/// if it is already a plain path (`QUrl::toLocalFile()` equivalent).
pub fn url_to_local_file(url: &str) -> String {
    if let Some(rest) = url.strip_prefix("file://") {
        let stripped = if rest.starts_with('/')
            && rest.as_bytes().get(2) == Some(&b':')
            && rest.as_bytes().get(1).is_some_and(u8::is_ascii_alphabetic)
        {
            &rest[1..]
        } else {
            rest
        };
        percent_decode(stripped)
    } else {
        url.to_string()
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Pure-Rust equivalent of `vlc_uri_fixup()` used by `NetOpenPanel::updateMRL()`.
///
/// Escapes whitespace and non-URI characters while preserving valid URI
/// delimiters and existing `%XX` escape sequences.
pub fn vlc_uri_fixup(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }

    let bytes = trimmed.as_bytes();
    let mut out = String::with_capacity(trimmed.len() + 8);
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'%'
            && i + 2 < bytes.len()
            && hex_val(bytes[i + 1]).is_some()
            && hex_val(bytes[i + 2]).is_some()
        {
            out.push('%');
            out.push(bytes[i + 1] as char);
            out.push(bytes[i + 2] as char);
            i += 3;
            continue;
        }
        let is_allowed_uri_char = is_uri_unreserved(b)
            || matches!(
                b,
                b':' | b'/'
                    | b'?'
                    | b'#'
                    | b'['
                    | b']'
                    | b'@'
                    | b'!'
                    | b'$'
                    | b'&'
                    | b'\''
                    | b'('
                    | b')'
                    | b'*'
                    | b'+'
                    | b','
                    | b';'
                    | b'='
            );
        if is_allowed_uri_char {
            out.push(b as char);
        } else {
            use std::fmt::Write;
            let _ = write!(out, "%{b:02X}");
        }
        i += 1;
    }

    Some(out)
}

/// Pure-Rust state model of `FileOpenPanel`.
#[derive(Debug, Clone)]
pub struct FileOpenPanel {
    context: OpenContext,
    pub embedded_open: bool,
    pub url_list: Vec<String>,
    pub dialog_selected_urls: Vec<String>,
    pub sub_url: Option<String>,
    pub sub_enabled: bool,
    pub dialog_file_path: String,
    pub file_dialog_state: Vec<u8>,
    pub remove_file_button_enabled: bool,
    pub sub_group_box_enabled: bool,
}

impl FileOpenPanel {
    /// Initializes a `FileOpenPanel` matching `FileOpenPanel::FileOpenPanel`.
    pub fn new(embedded_open: bool, initial_dir: impl Into<String>) -> Self {
        let mut panel = Self {
            context: OpenContext::Interactive,
            embedded_open,
            url_list: Vec::new(),
            dialog_selected_urls: Vec::new(),
            sub_url: None,
            sub_enabled: false,
            dialog_file_path: initial_dir.into(),
            file_dialog_state: Vec::new(),
            remove_file_button_enabled: false,
            sub_group_box_enabled: false,
        };
        panel.update_buttons();
        panel
    }

    /// Appends dropped URLs (`FileOpenPanel::dropEvent`).
    pub fn drop_urls(&mut self, urls: &[&str]) -> VlcResult<MrlUpdate> {
        for &u in urls {
            if !u.trim().is_empty() {
                self.url_list.push(u.to_string());
            }
        }
        self.update_buttons();
        self.update_mrl()
    }

    /// Appends browsed files (`FileOpenPanel::browseFile`).
    pub fn add_files(&mut self, files: &[&str]) -> VlcResult<MrlUpdate> {
        for &f in files {
            if !f.is_empty() {
                let encoded = if f.contains("://") {
                    f.to_string()
                } else {
                    vlc_path_to_uri(f, Some("file"))?
                };
                self.url_list.push(encoded);
                self.dialog_file_path = f.to_string();
            }
        }
        self.update_buttons();
        self.update_mrl()
    }

    /// Removes a file entry by index (`FileOpenPanel::removeFile`).
    pub fn remove_file(&mut self, index: usize) -> VlcResult<MrlUpdate> {
        if index < self.url_list.len() {
            self.url_list.remove(index);
        }
        self.update_buttons();
        self.update_mrl()
    }

    /// Sets the subtitle file URL (`FileOpenPanel::browseFileSub`).
    pub fn set_subtitle(&mut self, subtitle_url: &str) -> VlcResult<MrlUpdate> {
        if !subtitle_url.is_empty() {
            self.sub_url = Some(subtitle_url.to_string());
        }
        self.update_mrl()
    }

    /// Toggles the subtitle group box checkbox (`ui.subGroupBox::toggled`).
    pub fn set_subtitle_enabled(&mut self, enabled: bool) -> VlcResult<MrlUpdate> {
        self.sub_enabled = enabled;
        self.update_mrl()
    }

    /// Updates button enabled state (`FileOpenPanel::updateButtons`).
    pub fn update_buttons(&mut self) {
        let has_files = !self.url_list.is_empty();
        self.remove_file_button_enabled = has_files;
        self.sub_group_box_enabled = has_files;
    }
}

impl OpenPanel for FileOpenPanel {
    fn clear(&mut self) {
        self.url_list.clear();
        self.dialog_selected_urls.clear();
        self.sub_url = None;
        self.sub_enabled = false;
        self.update_buttons();
    }

    fn accept(&mut self) {
        self.url_list.clear();
        self.update_buttons();
    }

    fn update_context(&mut self, context: OpenContext) {
        self.context = context;
    }

    fn context(&self) -> OpenContext {
        self.context
    }

    fn update_mrl(&mut self) -> VlcResult<MrlUpdate> {
        let items = if !self.embedded_open {
            self.url_list.clone()
        } else {
            self.dialog_selected_urls.clone()
        };

        let mut options = String::new();
        if self.sub_group_box_enabled && self.sub_enabled {
            if let Some(sub) = &self.sub_url {
                if !sub.is_empty() {
                    let local = url_to_local_file(sub);
                    options.push_str(" :sub-file=");
                    options.push_str(&colon_escape(&to_native_separators(&local)));
                }
            }
        }

        Ok(MrlUpdate {
            items,
            options,
            caching_method: "file-caching".to_string(),
        })
    }
}

/// Entry stored in `DiscOpenPanel`'s `deviceCombo` `(display_text, item_data)`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DiscDeviceEntry {
    pub display: String,
    pub path: String,
}

/// Pure-Rust state model of `DiscOpenPanel`.
#[derive(Debug, Clone)]
pub struct DiscOpenPanel {
    context: OpenContext,
    pub dvd_disc_path: String,
    pub vcd_disc_path: String,
    pub cdda_disc_path: String,
    /// Mirrors `config_GetType("bluray-menu") != 0` and `var_InheritBool(..., "bluray-menu")`.
    pub bluray_menu_option: Option<bool>,
    pub disc_type: DiscType,
    pub selected_radio: DiscType,
    pub device_entries: Vec<DiscDeviceEntry>,
    pub current_device_index: Option<usize>,
    pub device_text: String,
    pub title: i32,
    pub chapter: i32,
    pub audio_track: i32,
    pub subtitles_track: i32,
    pub dvd_simple: bool,
    // Derived UI state updated by `update_buttons()`
    pub title_label: &'static str,
    pub chapter_visible: bool,
    pub disk_option_box_2_visible: bool,
    pub dvd_simple_enabled: bool,
}

impl DiscOpenPanel {
    /// Initializes a `DiscOpenPanel` matching `DiscOpenPanel::DiscOpenPanel`.
    pub fn new(
        dvd_disc_path: impl Into<String>,
        vcd_disc_path: impl Into<String>,
        cdda_disc_path: impl Into<String>,
        bluray_menu_option: Option<bool>,
    ) -> Self {
        let mut panel = Self {
            context: OpenContext::Interactive,
            dvd_disc_path: dvd_disc_path.into(),
            vcd_disc_path: vcd_disc_path.into(),
            cdda_disc_path: cdda_disc_path.into(),
            bluray_menu_option,
            disc_type: DiscType::None,
            selected_radio: DiscType::Dvd,
            device_entries: Vec::new(),
            current_device_index: None,
            device_text: String::new(),
            title: 0,
            chapter: 0,
            audio_track: -1,
            subtitles_track: -1,
            dvd_simple: false,
            title_label: "Title",
            chapter_visible: true,
            disk_option_box_2_visible: true,
            dvd_simple_enabled: true,
        };
        panel.update_buttons();
        panel
    }

    /// Populates optical drives on Unix (`POPULATE_WITH_DEVS` in `DiscOpenPanel`).
    pub fn populate_unix_devices(&mut self, dev_entries: &[&str], configured_dvd: Option<&str>) {
        self.device_entries.clear();
        for &entry in dev_entries {
            if DISC_DEVICE_PATTERNS
                .iter()
                .any(|pat| glob_match_simple(pat, entry))
            {
                let full = format!("/dev/{entry}");
                self.device_entries.push(DiscDeviceEntry {
                    display: full.clone(),
                    path: full,
                });
            }
        }
        if let Some(cfg) = configured_dvd {
            if let Some(idx) = self
                .device_entries
                .iter()
                .position(|e| e.path.starts_with(cfg))
            {
                self.current_device_index = Some(idx);
                self.device_text = self.device_entries[idx].display.clone();
            }
        }
    }

    /// Populates Windows CDROM drives (`DiscOpenPanel::onFocus()` under `_WIN32`).
    pub fn populate_windows_drives(
        &mut self,
        cdrom_drives: &[(&str, Option<&str>)],
        configured_dvd: Option<&str>,
    ) {
        self.device_entries.clear();
        for &(drive, volume_title) in cdrom_drives {
            let display = match volume_title {
                Some(title) if !title.is_empty() => format!("{drive} - {title}"),
                _ => drive.to_string(),
            };
            self.device_entries.push(DiscDeviceEntry {
                display,
                path: drive.to_string(),
            });
        }
        if let Some(cfg) = configured_dvd {
            if let Some(idx) = self
                .device_entries
                .iter()
                .position(|e| e.path.starts_with(cfg))
            {
                self.current_device_index = Some(idx);
                self.device_text = self.device_entries[idx].display.clone();
            }
        }
    }

    /// Selects a disc radio button and updates dependent controls (`updateButtons`).
    pub fn select_disc_type(&mut self, disc_type: DiscType) {
        self.selected_radio = disc_type;
        self.update_buttons();
    }

    /// Adds a browsed `VIDEO_TS` / disc directory (`DiscOpenPanel::browseDevice`).
    pub fn browse_device_dir(&mut self, dir: &str) {
        if !dir.is_empty() {
            let dir_no_slash = to_native_sep_no_slash(dir);
            let idx = if let Some(existing) = self
                .device_entries
                .iter()
                .position(|e| e.display == dir_no_slash)
            {
                existing
            } else {
                self.device_entries.push(DiscDeviceEntry {
                    display: dir_no_slash.clone(),
                    path: dir_no_slash.clone(),
                });
                self.device_entries.len() - 1
            };
            self.current_device_index = Some(idx);
            self.device_text = dir_no_slash;
        }
    }

    fn set_drive(&mut self, path: &str) {
        if cfg!(windows) {
            if let Some(idx) = self.device_entries.iter().position(|e| e.display == path) {
                self.current_device_index = Some(idx);
                self.device_text = self.device_entries[idx].display.clone();
            }
        } else {
            self.device_text = path.to_string();
        }
    }

    /// Applies UI rules for the selected disc type (`DiscOpenPanel::updateButtons`).
    pub fn update_buttons(&mut self) {
        match self.selected_radio {
            DiscType::Dvd => {
                if self.disc_type != DiscType::Dvd {
                    let p = self.dvd_disc_path.clone();
                    self.set_drive(&p);
                    self.disc_type = DiscType::Dvd;
                }
                self.title_label = "Title";
                self.chapter_visible = true;
                self.disk_option_box_2_visible = true;
                self.dvd_simple_enabled = true;
            }
            DiscType::Dvda => {
                if self.disc_type != DiscType::Dvda {
                    let p = self.dvd_disc_path.clone();
                    self.set_drive(&p);
                    self.disc_type = DiscType::Dvda;
                }
                self.title_label = "Title";
                self.chapter_visible = true;
                self.disk_option_box_2_visible = false;
                self.dvd_simple_enabled = false;
            }
            DiscType::Brd => {
                let mut dvdsimple_enable = true;
                if self.disc_type != DiscType::Brd {
                    let p = self.dvd_disc_path.clone();
                    self.set_drive(&p);
                    self.disc_type = DiscType::Brd;
                    if let Some(bluray_menu) = self.bluray_menu_option {
                        self.dvd_simple = !bluray_menu;
                    } else {
                        self.dvd_simple = true;
                        dvdsimple_enable = false;
                    }
                }
                self.title_label = "Title";
                self.chapter_visible = false;
                self.disk_option_box_2_visible = false;
                self.dvd_simple_enabled = dvdsimple_enable;
            }
            DiscType::Vcd => {
                if self.disc_type != DiscType::Vcd {
                    let p = self.vcd_disc_path.clone();
                    self.set_drive(&p);
                    self.disc_type = DiscType::Vcd;
                }
                self.title_label = "Entry";
                self.chapter_visible = false;
                self.disk_option_box_2_visible = true;
                self.dvd_simple_enabled = false;
            }
            DiscType::Cdda | DiscType::None => {
                if self.disc_type != DiscType::Cdda {
                    let p = self.cdda_disc_path.clone();
                    self.set_drive(&p);
                    self.disc_type = DiscType::Cdda;
                }
                self.title_label = "Track";
                self.chapter_visible = false;
                self.disk_option_box_2_visible = false;
                self.dvd_simple_enabled = false;
            }
        }
    }
}

impl OpenPanel for DiscOpenPanel {
    fn clear(&mut self) {
        self.title = 0;
        self.chapter = 0;
        self.subtitles_track = -1;
        self.audio_track = -1;
        self.disc_type = DiscType::None;
    }

    fn update_context(&mut self, context: OpenContext) {
        self.context = context;
        self.dvd_simple = context == OpenContext::Batch;
    }

    fn context(&self) -> OpenContext {
        self.context
    }

    fn update_mrl(&mut self) -> VlcResult<MrlUpdate> {
        let mut disc_path = self.device_text.clone();
        if let Some(entry) = self
            .device_entries
            .iter()
            .find(|e| e.display == disc_path)
        {
            if !entry.path.is_empty() {
                disc_path = entry.path.clone();
            }
        }

        let scheme = match self.selected_radio {
            DiscType::Dvd => {
                if !self.dvd_simple {
                    "dvd"
                } else {
                    "dvdsimple"
                }
            }
            DiscType::Dvda => "dvda",
            DiscType::Brd => "bluray",
            DiscType::Vcd => "vcd",
            DiscType::Cdda | DiscType::None => "cdda",
        };

        let mrl = vlc_path_to_uri(&disc_path, Some(scheme))?;

        let mut anchor = String::new();
        if self.title > 0 {
            match self.selected_radio {
                DiscType::Dvd | DiscType::Brd | DiscType::Dvda => {
                    anchor = format!("#{}", self.title);
                    if self.chapter > 0 {
                        anchor.push_str(&format!(":{}", self.chapter));
                    }
                }
                DiscType::Vcd => {
                    anchor = format!("#{}", self.title);
                }
                DiscType::Cdda | DiscType::None => {}
            }
        }

        let mut opts = String::new();
        match self.selected_radio {
            DiscType::Dvd | DiscType::Vcd => {
                if self.audio_track >= 0 {
                    opts.push_str(&format!(" :audio-track={}", self.audio_track));
                }
                if self.subtitles_track >= 0 {
                    opts.push_str(&format!(" :sub-track={}", self.subtitles_track));
                }
            }
            DiscType::Cdda | DiscType::None => {
                if self.title > 0 {
                    opts.push_str(&format!(" :cdda-track={}", self.title));
                }
            }
            DiscType::Brd => {
                if self.dvd_simple {
                    opts.push_str(" :no-bluray-menu");
                }
            }
            DiscType::Dvda => {}
        }

        Ok(MrlUpdate {
            items: vec![format!("{mrl}{anchor}")],
            options: opts,
            caching_method: "disc-caching".to_string(),
        })
    }
}

/// Pure-Rust state model of `NetOpenPanel`.
#[derive(Debug, Clone)]
pub struct NetOpenPanel {
    context: OpenContext,
    pub recent_list_enabled: bool,
    pub history: Vec<String>,
    pub current_url: String,
    pub max_count: usize,
}

impl NetOpenPanel {
    /// Initializes a `NetOpenPanel` matching `NetOpenPanel::NetOpenPanel`.
    pub fn new(save_recentplay: bool, stored_history: Vec<String>) -> Self {
        let mut history = if save_recentplay {
            stored_history
        } else {
            Vec::new()
        };
        history.truncate(MAX_RECENT_NET_URLS);
        Self {
            context: OpenContext::Interactive,
            recent_list_enabled: save_recentplay,
            history,
            current_url: String::new(),
            max_count: MAX_RECENT_NET_URLS,
        }
    }

    /// Validates a network URL similarly to Qt's `UrlValidator` (`scheme://...` or path).
    pub fn validate_url(url: &str) -> bool {
        let trimmed = url.trim();
        if trimmed.is_empty() {
            return false;
        }
        !trimmed.chars().any(char::is_control)
    }

    /// Clears the stored MRL history (`NetOpenPanel::clearHistory`).
    pub fn clear_history(&mut self) {
        if !self.recent_list_enabled {
            return;
        }
        self.history.clear();
    }

    /// Returns a deduplicated history list suitable for saving on teardown (`~NetOpenPanel`).
    pub fn deduplicated_history(&self) -> Vec<String> {
        if !self.recent_list_enabled {
            return Vec::new();
        }
        let mut seen = HashSet::new();
        let mut out = Vec::with_capacity(self.history.len());
        for item in &self.history {
            if seen.insert(item.clone()) {
                out.push(item.clone());
            }
        }
        out
    }
}

impl OpenPanel for NetOpenPanel {
    fn clear(&mut self) {
        self.current_url.clear();
    }

    fn on_accept(&mut self) {
        if !self.history.iter().any(|item| item == &self.current_url) {
            self.history.insert(0, self.current_url.clone());
            if self.history.len() > self.max_count {
                self.history.truncate(self.max_count);
            }
        }
    }

    fn update_context(&mut self, context: OpenContext) {
        self.context = context;
    }

    fn context(&self) -> OpenContext {
        self.context
    }

    fn update_mrl(&mut self) -> VlcResult<MrlUpdate> {
        let mut url = self.current_url.trim().to_string();
        if url.contains("://") {
            url = vlc_uri_fixup(&url).unwrap_or_default();
        }

        let items = if url.is_empty() {
            Vec::new()
        } else {
            vec![url]
        };

        Ok(MrlUpdate {
            items,
            options: String::new(),
            caching_method: "network-caching".to_string(),
        })
    }
}

/// Option control value used by `CaptureOpenPanel::advancedDialog()`.
#[derive(Debug, Clone, PartialEq)]
pub enum AdvancedOptionValue {
    Bool(bool),
    String(String),
    Integer(i64),
    Float(f64),
}

/// Entry representing a module config control inside `CaptureOpenPanel::advancedDialog()`.
#[derive(Debug, Clone, PartialEq)]
pub struct AdvancedConfigItem {
    pub name: String,
    pub value: AdvancedOptionValue,
}

/// Builds the advanced option MRL suffix from `controls`, matching lines 1440-1471
/// of `open_panels.cpp` and skipping any item listed in `skip_list` (`configList`).
pub fn build_advanced_mrl(items: &[AdvancedConfigItem], skip_list: &[String]) -> String {
    let filtered: Vec<&AdvancedConfigItem> = items
        .iter()
        .filter(|item| !item.name.is_empty() && !skip_list.contains(&item.name))
        .collect();

    let mut temp_mrl = String::new();
    for (idx, control) in filtered.iter().enumerate() {
        temp_mrl.push_str(if idx > 0 { " :" } else { ":" });

        match &control.value {
            AdvancedOptionValue::Bool(enabled) => {
                if !*enabled {
                    temp_mrl.push_str("no-");
                }
                temp_mrl.push_str(&control.name);
            }
            AdvancedOptionValue::String(s) => {
                temp_mrl.push_str(&control.name);
                temp_mrl.push_str(&colon_escape(&format!("={s}")));
            }
            AdvancedOptionValue::Integer(v) => {
                temp_mrl.push_str(&control.name);
                temp_mrl.push_str(&format!("={v}"));
            }
            AdvancedOptionValue::Float(v) => {
                temp_mrl.push_str(&control.name);
                temp_mrl.push_str(&format!("={v}"));
            }
        }
    }
    temp_mrl
}

/// Pure-Rust state model of `CaptureOpenPanel`.
#[derive(Debug, Clone)]
pub struct CaptureOpenPanel {
    context: OpenContext,
    pub is_initialized: bool,
    pub available_modules: Vec<CaptureDeviceType>,
    pub selected_device_index: usize,
    pub adv_mrl: String,
    pub config_list: Vec<String>,
    // DirectShow (`DSHOW_DEVICE`)
    pub dshow_vdev: String,
    pub dshow_adev: String,
    pub dshow_vsize: String,
    pub dshow_vsize_modified: bool,
    // V4L2 (`V4L2_DEVICE`)
    pub v4l2_video_device: String,
    pub v4l2_audio_device: String,
    pub v4l2_standard: String,
    pub v4l2_video_devices: Vec<String>,
    pub v4l2_audio_devices: Vec<String>,
    // JACK (`JACK_DEVICE`)
    pub jack_channels: u32,
    pub jack_ports_selected: String,
    pub jack_pace: bool,
    pub jack_connect: bool,
    // DTV / DVB (`DTV_DEVICE`)
    pub dvb_delivery: DvbDeliverySystem,
    pub dvb_card: i32,
    pub dvb_freq: i32,
    pub dvb_srate: i32,
    pub dvb_qam_modulation: String,
    pub dvb_psk_modulation: String,
    pub dvb_bandwidth: i32,
    // PVR (`PVR_DEVICE`)
    pub pvr_device: String,
    pub pvr_audio_device: String,
    pub pvr_norm: String,
    pub pvr_freq: i32,
    // Screen (`SCREEN_DEVICE`)
    pub screen_fps: f64,
    // Derived UI visibility state updated by `update_buttons()`
    pub options_box_visible: bool,
    pub advanced_button_visible: bool,
    pub advanced_button_enabled: bool,
    pub dvb_srate_visible: bool,
    pub dvb_qam_visible: bool,
    pub dvb_psk_visible: bool,
    pub dvb_mod_label_visible: bool,
    pub dvb_band_visible: bool,
}

impl CaptureOpenPanel {
    /// Creates an uninitialized `CaptureOpenPanel` (`CaptureOpenPanel::CaptureOpenPanel`).
    pub fn new() -> Self {
        Self {
            context: OpenContext::Interactive,
            is_initialized: false,
            available_modules: Vec::new(),
            selected_device_index: 0,
            adv_mrl: String::new(),
            config_list: Vec::new(),
            dshow_vdev: String::new(),
            dshow_adev: String::new(),
            dshow_vsize: String::new(),
            dshow_vsize_modified: false,
            v4l2_video_device: String::new(),
            v4l2_audio_device: String::new(),
            v4l2_standard: String::new(),
            v4l2_video_devices: Vec::new(),
            v4l2_audio_devices: Vec::new(),
            jack_channels: JACK_CHANNELS_DEFAULT,
            jack_ports_selected: ".*".to_string(),
            jack_pace: false,
            jack_connect: false,
            dvb_delivery: DvbDeliverySystem::DvbT,
            dvb_card: 0,
            dvb_freq: 0,
            dvb_srate: 0,
            dvb_qam_modulation: "QAM".to_string(),
            dvb_psk_modulation: "QPSK".to_string(),
            dvb_bandwidth: 0,
            pvr_device: String::new(),
            pvr_audio_device: String::new(),
            pvr_norm: String::new(),
            pvr_freq: 0,
            screen_fps: SCREEN_FPS_DEFAULT,
            options_box_visible: true,
            advanced_button_visible: true,
            advanced_button_enabled: false,
            dvb_srate_visible: false,
            dvb_qam_visible: false,
            dvb_psk_visible: false,
            dvb_mod_label_visible: false,
            dvb_band_visible: false,
        }
    }

    /// Initializes the capture panel given the set of available VLC modules
    /// (`CaptureOpenPanel::initialize()`). Idempotent once initialized.
    pub fn initialize(&mut self, existing_modules: &[&str]) {
        if self.is_initialized {
            return;
        }
        self.is_initialized = true;
        self.available_modules.clear();
        self.config_list.clear();

        let has = |name: &str| existing_modules.contains(&name);

        if cfg!(windows) {
            if has("dshow") {
                self.available_modules.push(CaptureDeviceType::Dshow);
                self.config_list
                    .extend(["dshow-vdev", "dshow-adev", "dshow-size"].map(str::to_string));
            }
        } else {
            if has("v4l2") {
                self.available_modules.push(CaptureDeviceType::V4l2);
                self.config_list.push("v4l2-standard".to_string());
            }
            if has("jack") {
                self.available_modules.push(CaptureDeviceType::Jack);
                self.config_list.extend(
                    ["jack-input-use-vlc-pace", "jack-input-auto-connect"].map(str::to_string),
                );
            }
        }

        if has("dtv") {
            self.available_modules.push(CaptureDeviceType::Dtv);
            self.config_list.extend(
                [
                    "dvb-adapter",
                    "dvb-frequency",
                    "dvb-modulation",
                    "dvb-bandwidth",
                ]
                .map(str::to_string),
            );
        }

        if !cfg!(windows) && has("v4l2") {
            self.available_modules.push(CaptureDeviceType::Pvr);
        }

        // Screen module is always added
        self.available_modules.push(CaptureDeviceType::Screen);
        self.selected_device_index = 0;
        self.enable_advanced_dialog(0, existing_modules);
        self.update_buttons();
    }

    /// Populates V4L2 video & ALSA audio device lists matching `CaptureOpenPanel::initialize`.
    pub fn populate_linux_devices(&mut self, dev_nodes: &[&str], snd_nodes: &[&str]) {
        self.v4l2_video_devices = dev_nodes
            .iter()
            .filter(|n| {
                V4L2_VIDEO_PATTERNS
                    .iter()
                    .any(|p| glob_match_simple(p, n))
            })
            .map(|n| format!("/dev/{n}"))
            .collect();
        if let Some(first) = self.v4l2_video_devices.first() {
            self.v4l2_video_device = first.clone();
        }

        self.v4l2_audio_devices = snd_nodes
            .iter()
            .filter_map(|n| format_alsa_device_node(n))
            .collect();
        self.v4l2_audio_device.clear();
    }

    /// Clamps screen capture FPS to `[SCREEN_FPS_MIN, SCREEN_FPS_MAX]`.
    pub fn set_screen_fps(&mut self, fps: f64) {
        self.screen_fps = fps.clamp(SCREEN_FPS_MIN, SCREEN_FPS_MAX);
    }

    /// Clamps JACK channel count to `[0, JACK_CHANNELS_MAX]`.
    pub fn set_jack_channels(&mut self, channels: u32) {
        self.jack_channels = channels.min(JACK_CHANNELS_MAX);
    }

    /// Returns the currently selected [`CaptureDeviceType`], if any.
    pub fn current_device_type(&self) -> Option<CaptureDeviceType> {
        self.available_modules
            .get(self.selected_device_index)
            .copied()
    }

    /// Updates `advanced_button_enabled` for the combo index (`enableAdvancedDialog`).
    pub fn enable_advanced_dialog(&mut self, index: usize, existing_modules: &[&str]) {
        if let Some(&dev_type) = self.available_modules.get(index) {
            self.advanced_button_enabled = existing_modules.contains(&dev_type.module_name());
        } else {
            self.advanced_button_enabled = false;
        }
    }

    /// Applies advanced options from a dialog run (`CaptureOpenPanel::advancedDialog`).
    pub fn apply_advanced_options(&mut self, items: &[AdvancedConfigItem]) -> VlcResult<MrlUpdate> {
        self.adv_mrl = build_advanced_mrl(items, &self.config_list);
        self.update_mrl()
    }

    /// Updates panel control visibility (`CaptureOpenPanel::updateButtons`).
    pub fn update_buttons(&mut self) {
        self.options_box_visible = true;
        self.advanced_button_visible = true;

        if let Some(dev_type) = self.current_device_type() {
            match dev_type {
                CaptureDeviceType::Dtv => {
                    self.dvb_srate_visible = false;
                    self.dvb_qam_visible = false;
                    self.dvb_psk_visible = false;
                    self.dvb_mod_label_visible = false;
                    self.dvb_band_visible = false;

                    match self.dvb_delivery {
                        DvbDeliverySystem::DvbC => {
                            self.dvb_srate_visible = true;
                            self.dvb_qam_visible = true;
                            self.dvb_mod_label_visible = true;
                        }
                        DvbDeliverySystem::DvbS => {
                            self.dvb_srate_visible = true;
                        }
                        DvbDeliverySystem::DvbS2 => {
                            self.dvb_srate_visible = true;
                            self.dvb_psk_visible = true;
                            self.dvb_mod_label_visible = true;
                        }
                        DvbDeliverySystem::DvbT | DvbDeliverySystem::DvbT2 => {
                            self.dvb_band_visible = true;
                        }
                        DvbDeliverySystem::Atsc | DvbDeliverySystem::Cqam => {}
                    }
                }
                CaptureDeviceType::Screen => {
                    self.advanced_button_visible = false;
                }
                _ => {}
            }
        }

        self.adv_mrl.clear();
    }
}

impl Default for CaptureOpenPanel {
    fn default() -> Self {
        Self::new()
    }
}

impl OpenPanel for CaptureOpenPanel {
    fn clear(&mut self) {
        self.adv_mrl.clear();
    }

    fn update_context(&mut self, context: OpenContext) {
        self.context = context;
    }

    fn context(&self) -> OpenContext {
        self.context
    }

    fn update_mrl(&mut self) -> VlcResult<MrlUpdate> {
        let dev_type = self.current_device_type().ok_or_else(|| {
            VlcError::NotFound("no capture device type selected".to_string())
        })?;

        let mut file_list = Vec::new();
        let mut mrl = String::new();

        match dev_type {
            CaptureDeviceType::Dshow => {
                file_list.push("dshow://".to_string());
                mrl.push_str(" :dshow-vdev=");
                mrl.push_str(&colon_escape(&self.dshow_vdev));
                mrl.push_str(" :dshow-adev=");
                mrl.push_str(&colon_escape(&self.dshow_adev));
                mrl.push(' ');
                if self.dshow_vsize_modified {
                    mrl.push_str(":dshow-size=");
                    mrl.push_str(&self.dshow_vsize);
                }
            }
            CaptureDeviceType::V4l2 => {
                file_list.push(format!("v4l2://{}", self.v4l2_video_device));
                mrl.push_str(":v4l2-standard=");
                mrl.push_str(&self.v4l2_standard);
                if !self.v4l2_audio_device.is_empty() {
                    mrl.push_str(" :input-slave=alsa://");
                    mrl.push_str(&self.v4l2_audio_device);
                }
            }
            CaptureDeviceType::Jack => {
                let item = format!(
                    "jack://channels={}:ports={}",
                    self.jack_channels, self.jack_ports_selected
                );
                file_list.push(item);
                if self.jack_pace {
                    mrl.push_str(" :jack-input-use-vlc-pace");
                }
                if self.jack_connect {
                    mrl.push_str(" :jack-input-auto-connect");
                }
            }
            CaptureDeviceType::Pvr => {
                file_list.push(format!("v4l2://{}", self.pvr_device));
                mrl.push_str(":v4l2-standard=");
                mrl.push_str(&self.pvr_norm);
                if self.pvr_freq != 0 {
                    mrl.push_str(&format!(":v4l2-tuner-frequency={}", self.pvr_freq));
                }
                if !self.pvr_audio_device.is_empty() {
                    mrl.push_str(" :input-slave=");
                    mrl.push_str(&self.pvr_audio_device);
                }
            }
            CaptureDeviceType::Dtv => {
                let mut item = String::from(self.dvb_delivery.scheme());
                item.push_str(&format!("frequency={}000", self.dvb_freq));

                if matches!(
                    self.dvb_delivery,
                    DvbDeliverySystem::DvbC | DvbDeliverySystem::Cqam
                ) {
                    item.push_str(":modulation=");
                    item.push_str(&self.dvb_qam_modulation);
                }
                if self.dvb_delivery == DvbDeliverySystem::DvbS2 {
                    item.push_str(":modulation=");
                    item.push_str(&self.dvb_psk_modulation);
                }
                if matches!(
                    self.dvb_delivery,
                    DvbDeliverySystem::DvbC
                        | DvbDeliverySystem::DvbS
                        | DvbDeliverySystem::DvbS2
                ) {
                    item.push_str(&format!(":srate={}", self.dvb_srate));
                }
                if matches!(
                    self.dvb_delivery,
                    DvbDeliverySystem::DvbT | DvbDeliverySystem::DvbT2
                ) {
                    item.push_str(&format!(":bandwidth={}", self.dvb_bandwidth));
                }

                file_list.push(item);
                mrl.push_str(&format!(" :dvb-adapter={}", self.dvb_card));
            }
            CaptureDeviceType::Screen => {
                file_list.push("screen://".to_string());
                mrl = format!(" :screen-fps={:.6}", self.screen_fps);
                self.update_buttons();
            }
        }

        if !self.adv_mrl.is_empty() {
            mrl.push(' ');
            mrl.push_str(&self.adv_mrl);
        }

        Ok(MrlUpdate {
            items: file_list,
            options: mrl,
            caching_method: "live-caching".to_string(),
        })
    }
}

impl fmt::Display for DiscType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::None => "None",
            Self::Dvd => "DVD",
            Self::Vcd => "VCD",
            Self::Cdda => "Audio CD",
            Self::Brd => "Blu-ray",
            Self::Dvda => "DVD-Audio",
        };
        f.write_str(label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_open_panel_mrl_and_subtitle_escaping() {
        let mut panel = FileOpenPanel::new(false, "/media");
        assert!(!panel.remove_file_button_enabled);
        assert!(!panel.sub_group_box_enabled);

        panel
            .add_files(&["/media/movie.mkv"])
            .expect("add_files should succeed");
        assert!(panel.remove_file_button_enabled);
        assert!(panel.sub_group_box_enabled);

        panel
            .set_subtitle("file:///subs/en:hd.srt")
            .expect("set_subtitle should succeed");
        let update = panel
            .set_subtitle_enabled(true)
            .expect("set_subtitle_enabled should succeed");
        assert_eq!(update.caching_method, "file-caching");
        assert_eq!(update.items, vec!["file:///media/movie.mkv"]);
        assert!(update.options.starts_with(" :sub-file="));
        assert!(update.options.contains("en\\:hd.srt"));
    }

    #[test]
    fn disc_open_panel_schemes_anchors_and_context() {
        let mut panel = DiscOpenPanel::new("/dev/sr0", "/dev/sr1", "/dev/cdrom", Some(true));
        panel.device_text = "/dev/sr0".to_string();
        panel.update_context(OpenContext::Batch);
        assert!(panel.dvd_simple);

        panel.title = 2;
        panel.chapter = 5;
        panel.audio_track = 1;
        panel.subtitles_track = 0;

        let dvd_mrl = panel.update_mrl().expect("dvd update_mrl should succeed");
        assert_eq!(dvd_mrl.caching_method, "disc-caching");
        assert_eq!(dvd_mrl.items, vec!["dvdsimple:///dev/sr0#2:5"]);
        assert_eq!(dvd_mrl.options, " :audio-track=1 :sub-track=0");

        panel.select_disc_type(DiscType::Brd);
        assert!(!panel.dvd_simple); // bluray-menu = true => dvdsimple = false
        panel.device_text = "/dev/sr0".to_string();
        panel.dvd_simple = true;
        let bd_mrl = panel.update_mrl().expect("bd update_mrl should succeed");
        assert_eq!(bd_mrl.items, vec!["bluray:///dev/sr0#2:5"]);
        assert_eq!(bd_mrl.options, " :no-bluray-menu");

        panel.populate_windows_drives(&[("D:\\", Some("MOVIE"))], Some("D:\\"));
        panel.select_disc_type(DiscType::Vcd);
        panel.device_text = "D:\\ - MOVIE".to_string();
        panel.chapter = 0;
        let vcd_mrl = panel.update_mrl().expect("vcd update_mrl should succeed");
        assert_eq!(vcd_mrl.items, vec!["vcd:///D:/#2"]);
    }

    #[test]
    fn net_open_panel_fixup_and_history_dedup() {
        let mut panel = NetOpenPanel::new(
            true,
            vec![
                "https://example.org/a.m3u8".to_string(),
                "https://example.org/a.m3u8".to_string(),
            ],
        );
        panel.current_url = "  https://example.org/my stream.mp4  ".to_string();
        let update = panel.update_mrl().expect("net update_mrl should succeed");
        assert_eq!(update.caching_method, "network-caching");
        assert_eq!(update.items, vec!["https://example.org/my%20stream.mp4"]);
        assert_eq!(update.options, "");

        panel.on_accept();
        let dedup = panel.deduplicated_history();
        assert_eq!(dedup.len(), 2);
        panel.clear_history();
        assert!(panel.history.is_empty());
    }

    #[test]
    fn capture_open_panel_dtv_and_advanced_mrl() {
        let mut panel = CaptureOpenPanel::new();
        panel.initialize(&["dtv", "v4l2", "jack", "screen"]);
        assert!(panel.is_initialized);

        let dtv_idx = panel
            .available_modules
            .iter()
            .position(|&m| m == CaptureDeviceType::Dtv)
            .expect("dtv module should be registered");
        panel.selected_device_index = dtv_idx;
        panel.dvb_delivery = DvbDeliverySystem::DvbS2;
        panel.dvb_freq = 11_720;
        panel.dvb_srate = 27_500;
        panel.dvb_psk_modulation = "8PSK".to_string();
        panel.dvb_card = 1;
        panel.update_buttons();
        assert!(panel.dvb_srate_visible);
        assert!(panel.dvb_psk_visible);
        assert!(!panel.dvb_qam_visible);

        let adv_items = vec![
            AdvancedConfigItem {
                name: "dvb-adapter".to_string(), // in configList -> skipped
                value: AdvancedOptionValue::Integer(9),
            },
            AdvancedConfigItem {
                name: "dvb-budget-mode".to_string(),
                value: AdvancedOptionValue::Bool(false),
            },
            AdvancedConfigItem {
                name: "dvb-satno".to_string(),
                value: AdvancedOptionValue::Integer(2),
            },
        ];
        let update = panel
            .apply_advanced_options(&adv_items)
            .expect("apply_advanced_options should succeed");
        assert_eq!(update.caching_method, "live-caching");
        assert_eq!(
            update.items,
            vec!["dvb-s2://frequency=11720000:modulation=8PSK:srate=27500"]
        );
        assert_eq!(
            update.options,
            " :dvb-adapter=1 :no-dvb-budget-mode :dvb-satno=2"
        );
    }

    #[test]
    fn alsa_node_and_colon_escape_helpers() {
        assert_eq!(
            format_alsa_device_node("pcmC1D2c").as_deref(),
            Some("hw:1,2")
        );
        assert_eq!(format_alsa_device_node("controlC0"), None);
        assert_eq!(colon_escape("C:\\a:b"), "C\\:\\a\\:b");
        assert_eq!(colon_unescape(" a\\:b "), "a:b");
    }
}
