//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/sout/sout_widgets.cpp`
//! (and its paired declarations in `sout_widgets.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/dialogs/sout/sout_widgets.cpp`
//! - Copyright (C) 2007-2009 the VideoLAN team
//! - Copyright (C) 2007 Société des arts technologiques
//! - Copyright (C) 2007 Savoir-faire Linux
//! - Authors: Jean-Baptiste Kempf, Pierre-Luc Beaudoin
//! - License: GPL-2.0-or-later (preserving upstream VLC licensing)
//!
//! Provides the pure-Rust state machines, input MRL inspection, port validation,
//! and stream-output (`sout`) MRL chain builders for:
//! - [`SoutInputBox`]
//! - [`VirtualDestBox`] / [`SoutDestBox`]
//! - [`FileDestBox`], [`HTTPDestBox`], [`MMSHDestBox`], [`RTSPDestBox`],
//!   [`UDPDestBox`], [`SRTDestBox`], [`RISTDestBox`], [`RTPDestBox`], [`ICEDestBox`]

use std::fmt;
use std::path::MAIN_SEPARATOR;

use crate::prelude::*;

/// Platform-aware label for local files/directories (`I_FILE_SLASH_DIR`).
#[cfg(any(target_os = "windows", target_os = "macos"))]
pub const I_FILE_SLASH_DIR: &str = "File/Folder";
/// Platform-aware label for local files/directories (`I_FILE_SLASH_DIR`).
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub const I_FILE_SLASH_DIR: &str = "File/Directory";

/// File save dialog filter string from `FileDestBox::fileBrowse`.
pub const FILE_DIALOG_FILTER: &str =
    "Containers (*.ps *.ts *.mpg *.ogg *.asf *.mp4 *.mov *.wav *.raw *.flv *.webm)";

/// Minimum valid TCP/UDP destination port (`QSpinBox::setMinimum(1)`).
pub const MIN_PORT: u16 = 1;
/// Maximum valid TCP/UDP destination port (`QSpinBox::setMaximum(65535)`).
pub const MAX_PORT: u16 = 65535;

pub const DEFAULT_HTTP_PORT: u16 = 8080;
pub const DEFAULT_MMSH_PORT: u16 = 8080;
pub const DEFAULT_RTSP_PORT: u16 = 8554;
pub const DEFAULT_UDP_PORT: u16 = 1234;
pub const DEFAULT_SRT_PORT: u16 = 7001;
pub const DEFAULT_RIST_PORT: u16 = 1968;
pub const DEFAULT_RTP_PORT: u16 = 5004;
pub const DEFAULT_ICE_PORT: u16 = 8000;

/// Validates that a destination port lies within `[MIN_PORT, MAX_PORT]`.
pub fn validate_port(port: u16) -> VlcResult<u16> {
    if port < MIN_PORT {
        Err(VlcError::InvalidArg(format!(
            "port {port} out of range ({MIN_PORT}..={MAX_PORT})"
        )))
    } else {
        Ok(port)
    }
}

/// Converts `/` separators to the platform native separator (mirroring `toNativeSeparators`).
pub fn to_native_separators(path: &str) -> String {
    if MAIN_SEPARATOR == '/' {
        path.to_owned()
    } else {
        path.replace('/', &MAIN_SEPARATOR.to_string())
    }
}

/// Escapes `'`, `"`, and `\` with a leading `\` (matching VLC `config_StringEscape`).
fn config_string_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if matches!(ch, '\'' | '"' | '\\') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum SoutOptionKind {
    String(String),
    EscapedString(String),
    Nested(SoutModule),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SoutOption {
    kind: SoutOptionKind,
}

impl SoutOption {
    fn from_str(value: &str, escaped: bool) -> Self {
        Self {
            kind: if escaped {
                SoutOptionKind::EscapedString(value.to_owned())
            } else {
                SoutOptionKind::String(value.to_owned())
            },
        }
    }

    fn to_sout_string(&self) -> String {
        match &self.kind {
            SoutOptionKind::EscapedString(s) => s.clone(),
            SoutOptionKind::String(s) => {
                if s.is_empty() {
                    String::new()
                } else {
                    let quote = if s.contains(['=', ',', ' ', '\t']) {
                        "'"
                    } else {
                        ""
                    };
                    let escaped = config_string_escape(s);
                    format!("{quote}{escaped}{quote}")
                }
            }
            SoutOptionKind::Nested(module) => module.to_sout_string(),
        }
    }
}

/// Single module inside a VLC stream-output chain (`SoutModule` in `soutchain.cpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoutModule {
    module_name: String,
    options: Vec<(String, SoutOption)>,
}

impl SoutModule {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            module_name: name.into(),
            options: Vec::new(),
        }
    }

    pub fn option(&mut self, name: impl Into<String>, value: &str, escaped: bool) {
        self.options
            .push((name.into(), SoutOption::from_str(value, escaped)));
    }

    pub fn option_flag(&mut self, name: impl Into<String>) {
        self.options
            .push((name.into(), SoutOption::from_str("", false)));
    }

    pub fn option_module(&mut self, name: impl Into<String>, module: SoutModule) {
        self.options.push((
            name.into(),
            SoutOption {
                kind: SoutOptionKind::Nested(module),
            },
        ));
    }

    pub fn to_sout_string(&self) -> String {
        let mut s = self.module_name.clone();
        if !self.options.is_empty() {
            s.push('{');
            for (idx, (k, v)) in self.options.iter().enumerate() {
                s.push_str(k);
                let val = v.to_sout_string();
                if !val.is_empty() {
                    s.push('=');
                    s.push_str(&val);
                }
                if idx + 1 < self.options.len() {
                    s.push(',');
                }
            }
            s.push('}');
        }
        s
    }
}

/// Stream-output MRL chain builder (`SoutChain` in `soutchain.cpp`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SoutChain {
    hdr: String,
    modules: Vec<SoutModule>,
}

impl SoutChain {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_header(header: impl Into<String>) -> Self {
        Self {
            hdr: header.into(),
            modules: Vec::new(),
        }
    }

    pub fn begin(&mut self, module: impl Into<String>) -> &mut SoutModule {
        self.modules.push(SoutModule::new(module));
        self.modules.last_mut().expect("module just pushed")
    }

    pub fn option(&mut self, name: &str, value: &str) {
        if let Some(last) = self.modules.last_mut() {
            last.option(name, value, false);
        }
    }

    pub fn option_flag(&mut self, name: &str) {
        if let Some(last) = self.modules.last_mut() {
            last.option_flag(name);
        }
    }

    pub fn option_int(&mut self, name: &str, value: i64) {
        let rendered = value.to_string();
        self.option(name, &rendered);
    }

    pub fn option_base_int(&mut self, name: &str, base: &str, value: i64) {
        let rendered = format!("{base}:{value}");
        self.option(name, &rendered);
    }

    pub fn option_module(&mut self, name: &str, module: SoutModule) {
        if let Some(last) = self.modules.last_mut() {
            last.option_module(name, module);
        }
    }

    pub fn end(&mut self) {}

    pub fn to_sout_string(&self) -> String {
        let mut chain = self.hdr.clone();
        for (idx, module) in self.modules.iter().enumerate() {
            chain.push_str(&module.to_sout_string());
            if idx + 1 < self.modules.len() {
                chain.push(':');
            }
        }
        chain
    }
}

impl fmt::Display for SoutChain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_sout_string())
    }
}

/// Finds the leftmost byte index of a trailing extension matching `\..{min_len,max_len}$`.
fn find_trailing_ext(s: &str, min_len: usize, max_len: usize) -> Option<usize> {
    for (idx, ch) in s.char_indices() {
        if ch == '.' {
            let rest = &s[idx + 1..];
            if !rest.contains('\n') && (min_len..=max_len).contains(&rest.chars().count()) {
                return Some(idx);
            }
        }
    }
    None
}

/// Normalizes `.` and `..` path segments (similar to `QUrl::NormalizePathSegments`).
fn normalize_path_segments(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    let leading_slash = path.starts_with('/');
    let trailing_slash = path.len() > 1 && path.ends_with('/');
    let mut stack: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if stack.last().is_some_and(|top| *top != "..") {
                    stack.pop();
                } else if !leading_slash {
                    stack.push("..");
                }
            }
            other => stack.push(other),
        }
    }
    let mut out = String::new();
    if leading_slash {
        out.push('/');
    }
    out.push_str(&stack.join("/"));
    if trailing_slash && !out.ends_with('/') {
        out.push('/');
    }
    out
}

fn is_valid_scheme(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

#[derive(Debug, Clone)]
struct ParsedUrl {
    is_valid: bool,
    scheme: String,
    has_authority: bool,
    userinfo: String,
    host: String,
    port: String,
    path: String,
    query: Option<String>,
    fragment: Option<String>,
}

impl ParsedUrl {
    fn parse(raw: &str) -> Self {
        if raw.is_empty() {
            return Self {
                is_valid: true,
                scheme: String::new(),
                has_authority: false,
                userinfo: String::new(),
                host: String::new(),
                port: String::new(),
                path: String::new(),
                query: None,
                fragment: None,
            };
        }

        let (without_frag, fragment) = match raw.find('#') {
            Some(pos) => (&raw[..pos], Some(raw[pos + 1..].to_owned())),
            None => (raw, None),
        };
        let (before_query, query) = match without_frag.find('?') {
            Some(pos) => (&without_frag[..pos], Some(without_frag[pos + 1..].to_owned())),
            None => (without_frag, None),
        };

        let mut scheme = String::new();
        let mut rest = before_query;
        if let Some(colon_pos) = before_query.find(':') {
            let candidate = &before_query[..colon_pos];
            // Single-letter Windows drive prefix (e.g. `C:\...` or `C:/...`) is a local path.
            let is_win_drive = candidate.len() == 1
                && candidate.chars().all(|c| c.is_ascii_alphabetic())
                && !before_query[colon_pos + 1..].starts_with("//");
            if !is_win_drive && !candidate.contains('/') && !candidate.contains('\\') {
                if !is_valid_scheme(candidate) {
                    return Self::invalid(raw);
                }
                scheme = candidate.to_ascii_lowercase();
                rest = &before_query[colon_pos + 1..];
            }
        }

        let mut has_authority = false;
        let mut userinfo = String::new();
        let mut host = String::new();
        let mut port = String::new();
        let mut is_valid = true;

        if let Some(after_slashes) = rest.strip_prefix("//") {
            has_authority = true;
            let (authority, path_part) = match after_slashes.find('/') {
                Some(pos) => (&after_slashes[..pos], &after_slashes[pos..]),
                None => (after_slashes, ""),
            };
            rest = path_part;

            let host_port = if let Some(at_pos) = authority.rfind('@') {
                userinfo = authority[..at_pos].to_owned();
                if userinfo.is_empty() && scheme != "http" && scheme != "ftp" {
                    // Mirrors Qt's rejection of empty userinfo like `udp://@:1234`.
                    is_valid = false;
                }
                &authority[at_pos + 1..]
            } else {
                authority
            };

            if host_port.contains(char::is_whitespace) {
                is_valid = false;
            }

            if let Some(stripped) = host_port.strip_prefix('[') {
                if let Some(end_bracket) = stripped.find(']') {
                    host = format!("[{}]", &stripped[..end_bracket]);
                    let after_bracket = &stripped[end_bracket + 1..];
                    if let Some(port_str) = after_bracket.strip_prefix(':') {
                        port = port_str.to_owned();
                    } else if !after_bracket.is_empty() {
                        is_valid = false;
                    }
                } else {
                    is_valid = false;
                    host = host_port.to_owned();
                }
            } else if let Some(colon) = host_port.rfind(':') {
                host = host_port[..colon].to_owned();
                port = host_port[colon + 1..].to_owned();
            } else {
                host = host_port.to_owned();
            }

            if !port.is_empty() {
                if !port.chars().all(|c| c.is_ascii_digit()) || port.parse::<u16>().is_err() {
                    is_valid = false;
                }
            } else if host_port.ends_with(':') {
                is_valid = false;
            }
        }

        Self {
            is_valid,
            scheme,
            has_authority,
            userinfo,
            host,
            port,
            path: rest.to_owned(),
            query,
            fragment,
        }
    }

    fn invalid(raw: &str) -> Self {
        Self {
            is_valid: false,
            scheme: String::new(),
            has_authority: false,
            userinfo: String::new(),
            host: String::new(),
            port: String::new(),
            path: raw.to_owned(),
            query: None,
            fragment: None,
        }
    }

    /// Mirrors `QUrl::toDisplayString(RemovePassword | PreferLocalFile | NormalizePathSegments)`.
    fn to_display_string(&self) -> String {
        let normalized_path = normalize_path_segments(&self.path);

        if self.scheme == "file" && (self.host.is_empty() || self.host.eq_ignore_ascii_case("localhost"))
        {
            // Strip leading `/` before a Windows drive letter (`file:///C:/foo` -> `C:/foo`).
            let bytes = normalized_path.as_bytes();
            if bytes.len() >= 3
                && bytes[0] == b'/'
                && bytes[1].is_ascii_alphabetic()
                && bytes[2] == b':'
            {
                return normalized_path[1..].to_owned();
            }
            return normalized_path;
        }

        let mut out = String::new();
        if !self.scheme.is_empty() {
            out.push_str(&self.scheme);
            out.push(':');
        }
        if self.has_authority {
            out.push_str("//");
            if !self.userinfo.is_empty() {
                let user = match self.userinfo.find(':') {
                    Some(colon) => &self.userinfo[..colon],
                    None => &self.userinfo,
                };
                if !user.is_empty() {
                    out.push_str(user);
                    out.push('@');
                }
            }
            out.push_str(&self.host);
            if !self.port.is_empty() {
                out.push(':');
                out.push_str(&self.port);
            }
        }
        out.push_str(&normalized_path);
        if let Some(q) = &self.query {
            out.push('?');
            out.push_str(q);
        }
        if let Some(f) = &self.fragment {
            out.push('#');
            out.push_str(f);
        }
        out
    }
}

/// Source display widget (`SoutInputBox` in `sout_widgets.cpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoutInputBox {
    title: String,
    source_label: String,
    source_type_label: String,
    source_line: String,
    source_value_label: String,
}

impl SoutInputBox {
    pub const TITLE: &'static str = "Source";
    pub const SOURCE_LABEL: &'static str = "Source:";
    pub const TYPE_LABEL: &'static str = "Type:";

    /// Constructs a new `SoutInputBox` initialized with `mrl`.
    pub fn new(mrl: &str) -> Self {
        Self {
            title: Self::TITLE.to_owned(),
            source_label: Self::SOURCE_LABEL.to_owned(),
            source_type_label: Self::TYPE_LABEL.to_owned(),
            source_line: mrl.to_owned(),
            source_value_label: String::new(),
        }
    }

    /// Updates displayed source MRL and derived stream type (`SoutInputBox::setMRL`).
    pub fn set_mrl(&mut self, mrl: &str) {
        let uri = ParsedUrl::parse(mrl);
        let mut kind = uri.scheme.clone();

        if !uri.is_valid
            && !mrl.starts_with("http")
            && !mrl.starts_with("ftp")
            && !mrl.starts_with('/')
        {
            if let Some(pos) = mrl.find("://") {
                self.source_value_label = mrl[..pos].to_owned();
                self.source_line = mrl.to_owned();
            }
        } else if kind == "window" {
            // QUrl mangles X11 Window identifiers so use the raw mrl.
            self.source_line = mrl.to_owned();
        } else {
            self.source_line = to_native_separators(&uri.to_display_string());
            if kind.is_empty() {
                kind = I_FILE_SLASH_DIR.to_owned();
            }
            self.source_value_label = kind;
        }
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn source_label(&self) -> &str {
        &self.source_label
    }

    pub fn source_type_label(&self) -> &str {
        &self.source_type_label
    }

    pub fn source_line(&self) -> &str {
        &self.source_line
    }

    pub fn source_type(&self) -> &str {
        &self.source_value_label
    }
}

/// Discriminant for concrete stream-output destination widgets.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum DestBoxKind {
    File,
    Http,
    Mmsh,
    Rtsp,
    Udp,
    Srt,
    Rist,
    Rtp,
    Ice,
}

/// Abstract destination box interface (`VirtualDestBox` in `sout_widgets.hpp`).
pub trait VirtualDestBox {
    /// Human-readable description label for this destination module.
    fn description(&self) -> &str;

    /// Builds the VLC stream-output MRL string given the selected muxer name.
    fn get_mrl(&self, mux: &str) -> String;

    /// Returns the destination box kind.
    fn kind(&self) -> DestBoxKind;
}

/// File destination widget (`FileDestBox` in `sout_widgets.cpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDestBox {
    label: String,
    file_edit: String,
    dialog_file_path: String,
    mrl_updated_count: u64,
}

impl Default for FileDestBox {
    fn default() -> Self {
        Self::new("")
    }
}

impl FileDestBox {
    pub const DESCRIPTION: &'static str =
        "This module writes the transcoded stream to a file.";

    pub fn new(dialog_file_path: &str) -> Self {
        Self {
            label: Self::DESCRIPTION.to_owned(),
            file_edit: String::new(),
            dialog_file_path: dialog_file_path.to_owned(),
            mrl_updated_count: 0,
        }
    }

    pub fn set_file(&mut self, file_name: &str) {
        self.file_edit = file_name.to_owned();
        self.mrl_updated_count += 1;
    }

    /// Applies a selected file path from the save dialog (`FileDestBox::fileBrowse`).
    pub fn file_browse(&mut self, selected_local_file: &str) {
        self.file_edit = to_native_separators(selected_local_file);
        self.mrl_updated_count += 1;
    }

    pub fn file(&self) -> &str {
        &self.file_edit
    }

    pub fn dialog_file_path(&self) -> &str {
        &self.dialog_file_path
    }

    pub fn dialog_filter(&self) -> &'static str {
        FILE_DIALOG_FILTER
    }

    pub fn mrl_updated_count(&self) -> u64 {
        self.mrl_updated_count
    }
}

impl VirtualDestBox for FileDestBox {
    fn description(&self) -> &str {
        &self.label
    }

    fn get_mrl(&self, mux: &str) -> String {
        if self.file_edit.is_empty() {
            return String::new();
        }

        let mut m = SoutChain::new();
        m.begin("file");
        let mut outputfile = self.file_edit.clone();
        if !mux.is_empty() {
            match find_trailing_ext(&outputfile, 2, 4) {
                Some(ext_pos) if !outputfile.ends_with(mux) => {
                    // Replace the extension according to muxer.
                    outputfile.replace_range(ext_pos.., &format!(".{mux}"));
                }
                _ if !outputfile.ends_with(mux) => {
                    m.option("mux", mux);
                }
                _ => {}
            }
        }
        m.option("dst", &outputfile);
        m.option_flag("no-overwrite");
        m.end();

        m.to_sout_string()
    }

    fn kind(&self) -> DestBoxKind {
        DestBoxKind::File
    }
}

/// HTTP destination widget (`HTTPDestBox` in `sout_widgets.cpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HTTPDestBox {
    label: String,
    http_edit: String,
    http_port: u16,
    mrl_updated_count: u64,
}

impl Default for HTTPDestBox {
    fn default() -> Self {
        Self::new()
    }
}

impl HTTPDestBox {
    pub const DESCRIPTION: &'static str =
        "This module outputs the transcoded stream to a network via HTTP.";

    pub fn new() -> Self {
        Self {
            label: Self::DESCRIPTION.to_owned(),
            http_edit: "/".to_owned(),
            http_port: DEFAULT_HTTP_PORT,
            mrl_updated_count: 0,
        }
    }

    pub fn set_path(&mut self, path: &str) {
        self.http_edit = path.to_owned();
        self.mrl_updated_count += 1;
    }

    pub fn set_port(&mut self, port: u16) -> VlcResult<()> {
        self.http_port = validate_port(port)?;
        self.mrl_updated_count += 1;
        Ok(())
    }

    pub fn path(&self) -> &str {
        &self.http_edit
    }

    pub fn port(&self) -> u16 {
        self.http_port
    }

    pub fn mrl_updated_count(&self) -> u64 {
        self.mrl_updated_count
    }
}

impl VirtualDestBox for HTTPDestBox {
    fn description(&self) -> &str {
        &self.label
    }

    fn get_mrl(&self, mux: &str) -> String {
        if self.http_edit.is_empty() {
            return String::new();
        }

        let mut path = self.http_edit.clone();
        if !path.starts_with('/') {
            path.insert(0, '/');
        }
        let dst = format!(":{}{}", self.http_port, path);

        let mut m = SoutChain::new();
        m.begin("http");
        // Path-extension is primary muxer to use if possible,
        // otherwise check for mux-choice and see that it isn't mp4,
        // then fallback to flv.
        if find_trailing_ext(&path, 2, 3).is_none() {
            if !mux.is_empty() && mux != "mp4" {
                m.option("mux", mux);
            } else {
                m.option("mux", "ffmpeg{mux=flv}");
            }
        }
        m.option("dst", &dst);
        m.end();

        m.to_sout_string()
    }

    fn kind(&self) -> DestBoxKind {
        DestBoxKind::Http
    }
}

/// MMSH destination widget (`MMSHDestBox` in `sout_widgets.cpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MMSHDestBox {
    label: String,
    mmsh_edit: String,
    mmsh_port: u16,
    mrl_updated_count: u64,
}

impl Default for MMSHDestBox {
    fn default() -> Self {
        Self::new()
    }
}

impl MMSHDestBox {
    pub const DESCRIPTION: &'static str =
        "This module outputs the transcoded stream to a network via the mms protocol.";

    pub fn new() -> Self {
        Self {
            label: Self::DESCRIPTION.to_owned(),
            mmsh_edit: "0.0.0.0".to_owned(),
            mmsh_port: DEFAULT_MMSH_PORT,
            mrl_updated_count: 0,
        }
    }

    pub fn set_address(&mut self, addr: &str) {
        self.mmsh_edit = addr.to_owned();
        self.mrl_updated_count += 1;
    }

    pub fn set_port(&mut self, port: u16) -> VlcResult<()> {
        self.mmsh_port = validate_port(port)?;
        self.mrl_updated_count += 1;
        Ok(())
    }

    pub fn address(&self) -> &str {
        &self.mmsh_edit
    }

    pub fn port(&self) -> u16 {
        self.mmsh_port
    }

    pub fn mrl_updated_count(&self) -> u64 {
        self.mrl_updated_count
    }
}

impl VirtualDestBox for MMSHDestBox {
    fn description(&self) -> &str {
        &self.label
    }

    fn get_mrl(&self, _mux: &str) -> String {
        if self.mmsh_edit.is_empty() {
            return String::new();
        }

        let mut m = SoutChain::new();
        m.begin("std");
        m.option("access", "mmsh");
        m.option("mux", "asfh");
        m.option_base_int("dst", &self.mmsh_edit, i64::from(self.mmsh_port));
        m.end();

        m.to_sout_string()
    }

    fn kind(&self) -> DestBoxKind {
        DestBoxKind::Mmsh
    }
}

/// RTSP destination widget (`RTSPDestBox` in `sout_widgets.cpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RTSPDestBox {
    label: String,
    rtsp_edit: String,
    rtsp_port: u16,
    mrl_updated_count: u64,
}

impl Default for RTSPDestBox {
    fn default() -> Self {
        Self::new()
    }
}

impl RTSPDestBox {
    pub const DESCRIPTION: &'static str =
        "This module outputs the transcoded stream to a network via RTSP.";

    pub fn new() -> Self {
        Self {
            label: Self::DESCRIPTION.to_owned(),
            rtsp_edit: "/".to_owned(),
            rtsp_port: DEFAULT_RTSP_PORT,
            mrl_updated_count: 0,
        }
    }

    pub fn set_path(&mut self, path: &str) {
        self.rtsp_edit = path.to_owned();
        self.mrl_updated_count += 1;
    }

    pub fn set_port(&mut self, port: u16) -> VlcResult<()> {
        self.rtsp_port = validate_port(port)?;
        self.mrl_updated_count += 1;
        Ok(())
    }

    pub fn path(&self) -> &str {
        &self.rtsp_edit
    }

    pub fn port(&self) -> u16 {
        self.rtsp_port
    }

    pub fn mrl_updated_count(&self) -> u64 {
        self.mrl_updated_count
    }
}

impl VirtualDestBox for RTSPDestBox {
    fn description(&self) -> &str {
        &self.label
    }

    fn get_mrl(&self, _mux: &str) -> String {
        if self.rtsp_edit.is_empty() {
            return String::new();
        }

        let mut path = self.rtsp_edit.clone();
        if !path.starts_with('/') {
            path.insert(0, '/');
        }
        let sdp = format!("rtsp://:{}{}", self.rtsp_port, path);

        let mut m = SoutChain::new();
        m.begin("rtp");
        m.option("sdp", &sdp);
        m.end();

        m.to_sout_string()
    }

    fn kind(&self) -> DestBoxKind {
        DestBoxKind::Rtsp
    }
}

/// UDP destination widget (`UDPDestBox` in `sout_widgets.cpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UDPDestBox {
    label: String,
    udp_edit: String,
    udp_port: u16,
    mrl_updated_count: u64,
}

impl Default for UDPDestBox {
    fn default() -> Self {
        Self::new()
    }
}

impl UDPDestBox {
    pub const DESCRIPTION: &'static str =
        "This module outputs the transcoded stream to a network via UDP.";

    pub fn new() -> Self {
        Self {
            label: Self::DESCRIPTION.to_owned(),
            udp_edit: String::new(),
            udp_port: DEFAULT_UDP_PORT,
            mrl_updated_count: 0,
        }
    }

    pub fn set_address(&mut self, addr: &str) {
        self.udp_edit = addr.to_owned();
        self.mrl_updated_count += 1;
    }

    pub fn set_port(&mut self, port: u16) -> VlcResult<()> {
        self.udp_port = validate_port(port)?;
        self.mrl_updated_count += 1;
        Ok(())
    }

    pub fn address(&self) -> &str {
        &self.udp_edit
    }

    pub fn port(&self) -> u16 {
        self.udp_port
    }

    pub fn mrl_updated_count(&self) -> u64 {
        self.mrl_updated_count
    }
}

impl VirtualDestBox for UDPDestBox {
    fn description(&self) -> &str {
        &self.label
    }

    fn get_mrl(&self, mux: &str) -> String {
        if self.udp_edit.is_empty() {
            return String::new();
        }

        let mut m = SoutChain::new();
        m.begin("udp");
        // udp output, ts-mux is really only reasonable one to use.
        if !mux.is_empty() && mux == "ts" {
            m.option("mux", mux);
        }
        m.option_base_int("dst", &self.udp_edit, i64::from(self.udp_port));
        m.end();

        m.to_sout_string()
    }

    fn kind(&self) -> DestBoxKind {
        DestBoxKind::Udp
    }
}

/// SRT destination widget (`SRTDestBox` in `sout_widgets.cpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SRTDestBox {
    label: String,
    srt_edit: String,
    srt_port: u16,
    sap_name: String,
    mux: String,
    mrl_updated_count: u64,
}

impl Default for SRTDestBox {
    fn default() -> Self {
        Self::new(None)
    }
}

impl SRTDestBox {
    pub const DESCRIPTION: &'static str =
        "This module outputs the transcoded stream to a network via SRT.";

    pub fn new(mux: Option<&str>) -> Self {
        Self {
            label: Self::DESCRIPTION.to_owned(),
            srt_edit: String::new(),
            srt_port: DEFAULT_SRT_PORT,
            sap_name: String::new(),
            mux: mux.unwrap_or("").to_owned(),
            mrl_updated_count: 0,
        }
    }

    pub fn set_address(&mut self, addr: &str) {
        self.srt_edit = addr.to_owned();
        self.mrl_updated_count += 1;
    }

    pub fn set_port(&mut self, port: u16) -> VlcResult<()> {
        self.srt_port = validate_port(port)?;
        self.mrl_updated_count += 1;
        Ok(())
    }

    pub fn set_stream_name(&mut self, name: &str) {
        self.sap_name = name.to_owned();
        self.mrl_updated_count += 1;
    }

    pub fn set_mux(&mut self, mux: &str) {
        self.mux = mux.to_owned();
        self.mrl_updated_count += 1;
    }

    pub fn address(&self) -> &str {
        &self.srt_edit
    }

    pub fn port(&self) -> u16 {
        self.srt_port
    }

    pub fn stream_name(&self) -> &str {
        &self.sap_name
    }

    pub fn mux(&self) -> &str {
        &self.mux
    }

    pub fn mrl_updated_count(&self) -> u64 {
        self.mrl_updated_count
    }
}

impl VirtualDestBox for SRTDestBox {
    fn description(&self) -> &str {
        &self.label
    }

    fn get_mrl(&self, _mux: &str) -> String {
        if self.srt_edit.is_empty() {
            return String::new();
        }

        let destination = format!("{}:{}", self.srt_edit, self.srt_port);
        let mut m = SoutChain::new();
        m.begin("srt");
        m.option("dst", &destination);
        if !self.mux.is_empty() {
            m.option("mux", &self.mux);
        }
        if !self.sap_name.is_empty() {
            m.option_flag("sap");
            m.option("name", &self.sap_name);
        }
        m.end();

        m.to_sout_string()
    }

    fn kind(&self) -> DestBoxKind {
        DestBoxKind::Srt
    }
}

/// RIST destination widget (`RISTDestBox` in `sout_widgets.cpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RISTDestBox {
    label: String,
    rist_address: String,
    rist_port: u16,
    rist_name: String,
    mrl_updated_count: u64,
}

impl Default for RISTDestBox {
    fn default() -> Self {
        Self::new(None)
    }
}

impl RISTDestBox {
    pub const DESCRIPTION: &'static str =
        "This module outputs the stream using the RIST protocol (TR06).";

    pub fn new(_mux: Option<&str>) -> Self {
        Self {
            label: Self::DESCRIPTION.to_owned(),
            rist_address: String::new(),
            rist_port: DEFAULT_RIST_PORT,
            rist_name: String::new(),
            mrl_updated_count: 0,
        }
    }

    pub fn set_address(&mut self, addr: &str) {
        self.rist_address = addr.to_owned();
        self.mrl_updated_count += 1;
    }

    pub fn set_port(&mut self, port: u16) -> VlcResult<()> {
        self.rist_port = validate_port(port)?;
        self.mrl_updated_count += 1;
        Ok(())
    }

    pub fn set_stream_name(&mut self, name: &str) {
        self.rist_name = name.to_owned();
        self.mrl_updated_count += 1;
    }

    pub fn address(&self) -> &str {
        &self.rist_address
    }

    pub fn port(&self) -> u16 {
        self.rist_port
    }

    pub fn stream_name(&self) -> &str {
        &self.rist_name
    }

    pub fn mrl_updated_count(&self) -> u64 {
        self.mrl_updated_count
    }
}

impl VirtualDestBox for RISTDestBox {
    fn description(&self) -> &str {
        &self.label
    }

    fn get_mrl(&self, _mux: &str) -> String {
        if self.rist_address.is_empty() {
            return String::new();
        }

        let destination = format!("{}:{}", self.rist_address, self.rist_port);
        let mut m = SoutChain::new();
        m.begin("std");
        if !self.rist_name.is_empty() {
            let access = format!("rist{{cname={}}}", self.rist_name);
            m.option("access", &access);
        } else {
            m.option("access", "rist");
        }
        m.option("mux", "ts");
        m.option("dst", &destination);
        m.end();

        m.to_sout_string()
    }

    fn kind(&self) -> DestBoxKind {
        DestBoxKind::Rist
    }
}

/// RTP destination widget (`RTPDestBox` in `sout_widgets.cpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RTPDestBox {
    label: String,
    rtp_edit: String,
    rtp_port: u16,
    sap_name: String,
    mux: String,
    mrl_updated_count: u64,
}

impl Default for RTPDestBox {
    fn default() -> Self {
        Self::new(None)
    }
}

impl RTPDestBox {
    pub const DESCRIPTION: &'static str =
        "This module outputs the transcoded stream to a network via RTP.";

    pub fn new(mux: Option<&str>) -> Self {
        Self {
            label: Self::DESCRIPTION.to_owned(),
            rtp_edit: String::new(),
            rtp_port: DEFAULT_RTP_PORT,
            sap_name: String::new(),
            mux: mux.unwrap_or("").to_owned(),
            mrl_updated_count: 0,
        }
    }

    pub fn set_address(&mut self, addr: &str) {
        self.rtp_edit = addr.to_owned();
        self.mrl_updated_count += 1;
    }

    pub fn set_port(&mut self, port: u16) -> VlcResult<()> {
        self.rtp_port = validate_port(port)?;
        self.mrl_updated_count += 1;
        Ok(())
    }

    pub fn set_stream_name(&mut self, name: &str) {
        self.sap_name = name.to_owned();
        self.mrl_updated_count += 1;
    }

    pub fn set_mux(&mut self, mux: &str) {
        self.mux = mux.to_owned();
        self.mrl_updated_count += 1;
    }

    pub fn address(&self) -> &str {
        &self.rtp_edit
    }

    pub fn port(&self) -> u16 {
        self.rtp_port
    }

    pub fn stream_name(&self) -> &str {
        &self.sap_name
    }

    pub fn mux(&self) -> &str {
        &self.mux
    }

    pub fn mrl_updated_count(&self) -> u64 {
        self.mrl_updated_count
    }
}

impl VirtualDestBox for RTPDestBox {
    fn description(&self) -> &str {
        &self.label
    }

    fn get_mrl(&self, _mux: &str) -> String {
        if self.rtp_edit.is_empty() {
            return String::new();
        }

        let mut m = SoutChain::new();
        m.begin("rtp");
        m.option("dst", &self.rtp_edit);
        m.option_int("port", i64::from(self.rtp_port));
        if !self.mux.is_empty() {
            m.option("mux", &self.mux);
        }
        if !self.sap_name.is_empty() {
            m.option_flag("sap");
            m.option("name", &self.sap_name);
        }
        m.end();

        m.to_sout_string()
    }

    fn kind(&self) -> DestBoxKind {
        DestBoxKind::Rtp
    }
}

/// Icecast destination widget (`ICEDestBox` in `sout_widgets.cpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ICEDestBox {
    label: String,
    ice_edit: String,
    ice_port: u16,
    ice_mount_edit: String,
    ice_pass_edit: String,
    mrl_updated_count: u64,
}

impl Default for ICEDestBox {
    fn default() -> Self {
        Self::new()
    }
}

impl ICEDestBox {
    pub const DESCRIPTION: &'static str =
        "This module outputs the transcoded stream to an Icecast server.";

    pub fn new() -> Self {
        Self {
            label: Self::DESCRIPTION.to_owned(),
            ice_edit: String::new(),
            ice_port: DEFAULT_ICE_PORT,
            ice_mount_edit: String::new(),
            ice_pass_edit: String::new(),
            mrl_updated_count: 0,
        }
    }

    pub fn set_address(&mut self, addr: &str) {
        self.ice_edit = addr.to_owned();
        self.mrl_updated_count += 1;
    }

    pub fn set_port(&mut self, port: u16) -> VlcResult<()> {
        self.ice_port = validate_port(port)?;
        self.mrl_updated_count += 1;
        Ok(())
    }

    pub fn set_mount_point(&mut self, mount: &str) {
        self.ice_mount_edit = mount.to_owned();
        self.mrl_updated_count += 1;
    }

    pub fn set_login_pass(&mut self, login_pass: &str) {
        self.ice_pass_edit = login_pass.to_owned();
        self.mrl_updated_count += 1;
    }

    pub fn address(&self) -> &str {
        &self.ice_edit
    }

    pub fn port(&self) -> u16 {
        self.ice_port
    }

    pub fn mount_point(&self) -> &str {
        &self.ice_mount_edit
    }

    pub fn login_pass(&self) -> &str {
        &self.ice_pass_edit
    }

    pub fn mrl_updated_count(&self) -> u64 {
        self.mrl_updated_count
    }
}

impl VirtualDestBox for ICEDestBox {
    fn description(&self) -> &str {
        &self.label
    }

    fn get_mrl(&self, _mux: &str) -> String {
        if self.ice_edit.is_empty() {
            return String::new();
        }

        let mut m = SoutChain::new();
        m.begin("std");
        m.option("access", "shout");
        m.option("mux", "ogg");

        let url = format!(
            "//{}@{}:{}/{}",
            self.ice_pass_edit, self.ice_edit, self.ice_port, self.ice_mount_edit
        );
        m.option("dst", &url);
        m.end();

        m.to_sout_string()
    }

    fn kind(&self) -> DestBoxKind {
        DestBoxKind::Ice
    }
}

/// Polymorphic enum wrapper over all concrete [`VirtualDestBox`] implementations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoutDestBox {
    File(FileDestBox),
    Http(HTTPDestBox),
    Mmsh(MMSHDestBox),
    Rtsp(RTSPDestBox),
    Udp(UDPDestBox),
    Srt(SRTDestBox),
    Rist(RISTDestBox),
    Rtp(RTPDestBox),
    Ice(ICEDestBox),
}

impl VirtualDestBox for SoutDestBox {
    fn description(&self) -> &str {
        match self {
            Self::File(b) => b.description(),
            Self::Http(b) => b.description(),
            Self::Mmsh(b) => b.description(),
            Self::Rtsp(b) => b.description(),
            Self::Udp(b) => b.description(),
            Self::Srt(b) => b.description(),
            Self::Rist(b) => b.description(),
            Self::Rtp(b) => b.description(),
            Self::Ice(b) => b.description(),
        }
    }

    fn get_mrl(&self, mux: &str) -> String {
        match self {
            Self::File(b) => b.get_mrl(mux),
            Self::Http(b) => b.get_mrl(mux),
            Self::Mmsh(b) => b.get_mrl(mux),
            Self::Rtsp(b) => b.get_mrl(mux),
            Self::Udp(b) => b.get_mrl(mux),
            Self::Srt(b) => b.get_mrl(mux),
            Self::Rist(b) => b.get_mrl(mux),
            Self::Rtp(b) => b.get_mrl(mux),
            Self::Ice(b) => b.get_mrl(mux),
        }
    }

    fn kind(&self) -> DestBoxKind {
        match self {
            Self::File(b) => b.kind(),
            Self::Http(b) => b.kind(),
            Self::Mmsh(b) => b.kind(),
            Self::Rtsp(b) => b.kind(),
            Self::Udp(b) => b.kind(),
            Self::Srt(b) => b.kind(),
            Self::Rist(b) => b.kind(),
            Self::Rtp(b) => b.kind(),
            Self::Ice(b) => b.kind(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sout_input_box_parses_schemes_passwords_and_window_mrls() {
        let mut box_ui = SoutInputBox::new("");

        // Standard HTTP URL strips password and normalizes path segments.
        box_ui.set_mrl("http://alice:secret@example.com:8080/a/../live");
        assert_eq!(box_ui.source_type(), "http");
        assert_eq!(
            box_ui.source_line(),
            to_native_separators("http://alice@example.com:8080/live")
        );

        // Window scheme preserves raw MRL without mangling X11 window IDs.
        box_ui.set_mrl("window://0x00400003");
        assert_eq!(box_ui.source_line(), "window://0x00400003");

        // Invalid authority MRL (e.g. `udp://@:1234`) falls back to scheme before `://`.
        box_ui.set_mrl("udp://@:1234");
        assert_eq!(box_ui.source_type(), "udp");
        assert_eq!(box_ui.source_line(), "udp://@:1234");

        // Empty scheme defaults to `I_FILE_SLASH_DIR`.
        box_ui.set_mrl("/media/clip.ts");
        assert_eq!(box_ui.source_type(), I_FILE_SLASH_DIR);
        assert_eq!(box_ui.source_line(), to_native_separators("/media/clip.ts"));
    }

    #[test]
    fn file_and_http_dest_boxes_handle_extensions_and_mux_fallbacks() {
        let mut file_box = FileDestBox::new("/tmp");
        assert_eq!(file_box.get_mrl("mp4"), "");

        file_box.set_file("/tmp/out.avi");
        assert_eq!(
            file_box.get_mrl("mp4"),
            "file{dst=/tmp/out.mp4,no-overwrite}"
        );

        file_box.set_file("/tmp/my output");
        assert_eq!(
            file_box.get_mrl("mkv"),
            "file{mux=mkv,dst='/tmp/my output',no-overwrite}"
        );

        let mut http_box = HTTPDestBox::new();
        assert_eq!(
            http_box.get_mrl("mp4"),
            "http{mux='ffmpeg{mux=flv}',dst=:8080/}"
        );
        assert_eq!(http_box.get_mrl("ts"), "http{mux=ts,dst=:8080/}");

        http_box.set_path("stream.ts");
        http_box.set_port(9090).unwrap();
        assert_eq!(http_box.get_mrl("mp4"), "http{dst=:9090/stream.ts}");
    }

    #[test]
    fn network_dest_boxes_build_expected_sout_chains() {
        let mmsh = MMSHDestBox::new();
        assert_eq!(mmsh.get_mrl(""), "std{access=mmsh,mux=asfh,dst=0.0.0.0:8080}");

        let mut rtsp = RTSPDestBox::new();
        rtsp.set_path("live/cam1");
        assert_eq!(rtsp.get_mrl(""), "rtp{sdp=rtsp://:8554/live/cam1}");

        let mut udp = UDPDestBox::new();
        udp.set_address("239.255.0.1");
        assert_eq!(udp.get_mrl("ts"), "udp{mux=ts,dst=239.255.0.1:1234}");
        assert_eq!(udp.get_mrl("ogg"), "udp{dst=239.255.0.1:1234}");

        let mut srt = SRTDestBox::new(Some("ts"));
        srt.set_address("10.0.0.5");
        srt.set_stream_name("Main Feed");
        assert_eq!(
            srt.get_mrl(""),
            "srt{dst=10.0.0.5:7001,mux=ts,sap,name='Main Feed'}"
        );

        let mut rist = RISTDestBox::new(None);
        rist.set_address("192.168.1.2");
        assert_eq!(rist.get_mrl(""), "std{access=rist,mux=ts,dst=192.168.1.2:1968}");
        rist.set_stream_name("link1");
        assert_eq!(
            rist.get_mrl(""),
            "std{access='rist{cname=link1}',mux=ts,dst=192.168.1.2:1968}"
        );

        let mut rtp = RTPDestBox::new(Some("ts"));
        rtp.set_address("239.1.2.3");
        rtp.set_stream_name("Ch1");
        assert_eq!(
            rtp.get_mrl(""),
            "rtp{dst=239.1.2.3,port=5004,mux=ts,sap,name=Ch1}"
        );

        let mut ice = ICEDestBox::new();
        ice.set_address("radio.example.org");
        ice.set_mount_point("stream.ogg");
        ice.set_login_pass("source:pw");
        assert_eq!(
            ice.get_mrl(""),
            "std{access=shout,mux=ogg,dst=//source:pw@radio.example.org:8000/stream.ogg}"
        );
    }

    #[test]
    fn port_validation_rejects_zero_and_preserves_previous_value() {
        let mut udp = UDPDestBox::new();
        assert_eq!(udp.port(), DEFAULT_UDP_PORT);
        assert!(udp.set_port(0).is_err());
        assert_eq!(udp.port(), DEFAULT_UDP_PORT);
        assert!(udp.set_port(65535).is_ok());
        assert_eq!(udp.port(), 65535);
    }
}
