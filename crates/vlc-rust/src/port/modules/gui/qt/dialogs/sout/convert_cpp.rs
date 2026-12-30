//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/sout/convert.cpp`
//! (and matching declarations from `modules/gui/qt/dialogs/sout/convert.hpp`).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/qt/dialogs/sout/convert.cpp` (~266 LOC)
//! - Copyright (C) 2009 the VideoLAN team (Jean-Baptiste Kempf)
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   compatible with VideoLAN LGPL-2.1-or-later / GPL-2.0-or-later provenance.
//!
//! This module provides a self-contained, headless pure-Rust state machine for
//! VLC's media conversion dialog (`ConvertDialog`), including:
//! - Single-file and batch multi-file destination naming conventions
//! - Profile-driven transcode vs. raw input dump (`:demux=dump`) selection
//! - Optional deinterlacing and simultaneous local display (`duplicate{dst=display,...}`)
//! - `SoutChain` / `SoutModule` / `SoutOption` stream output MRL formatting
//! - `url_to_display_string` / `SimpleUrl` local-file normalization and extension completion

use std::fmt;
use std::path::MAIN_SEPARATOR;

use crate::prelude::*;

/// Escapes special characters (`\`, `'`, `"`) in a VLC sout option string,
/// mirroring `config_StringEscape` in upstream `src/config/chain.c`.
pub fn vlc_string_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if matches!(ch, '\\' | '\'' | '"') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// Option value inside a [`SoutModule`], mirroring `SoutOption` in `util/soutchain.hpp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoutOption {
    /// Unescaped string (automatically escaped and single-quoted if it contains `=`, `,`, ` `, or `\t`).
    String { value: String, escaped: bool },
    /// Nested stream output module (e.g. `access=file{no-overwrite}` or `dst=std{...}`).
    Nested(SoutModule),
}

impl SoutOption {
    pub fn new(value: impl Into<String>, escaped: bool) -> Self {
        Self::String {
            value: value.into(),
            escaped,
        }
    }

    pub fn nested(module: SoutModule) -> Self {
        Self::Nested(module)
    }

    pub fn to_sout_string(&self) -> String {
        match self {
            Self::String {
                value,
                escaped: true,
            } => value.clone(),
            Self::String {
                value,
                escaped: false,
            } => {
                if value.is_empty() {
                    return String::new();
                }
                let needs_quotes = value.contains(['=', ',', ' ', '\t']);
                let escaped = vlc_string_escape(value);
                if needs_quotes {
                    format!("'{escaped}'")
                } else {
                    escaped
                }
            }
            Self::Nested(module) => module.to_sout_string(),
        }
    }
}

impl fmt::Display for SoutOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_sout_string())
    }
}

impl From<&str> for SoutOption {
    fn from(value: &str) -> Self {
        Self::new(value, false)
    }
}

impl From<String> for SoutOption {
    fn from(value: String) -> Self {
        Self::new(value, false)
    }
}

impl From<SoutModule> for SoutOption {
    fn from(module: SoutModule) -> Self {
        Self::Nested(module)
    }
}

/// A single stream output module and its key/value options, mirroring `SoutModule`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoutModule {
    pub module_name: String,
    pub options: Vec<(String, SoutOption)>,
}

impl SoutModule {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            module_name: name.into(),
            options: Vec::new(),
        }
    }

    pub fn option(&mut self, name: impl Into<String>, value: impl Into<SoutOption>) {
        self.options.push((name.into(), value.into()));
    }

    pub fn option_escaped(&mut self, name: impl Into<String>, value: impl Into<String>, escaped: bool) {
        self.options
            .push((name.into(), SoutOption::new(value, escaped)));
    }

    pub fn option_flag(&mut self, name: impl Into<String>) {
        self.options.push((name.into(), SoutOption::new("", false)));
    }

    pub fn to_sout_string(&self) -> String {
        let mut s = self.module_name.clone();
        if !self.options.is_empty() {
            s.push('{');
            for (idx, (key, opt)) in self.options.iter().enumerate() {
                s.push_str(key);
                let val = opt.to_sout_string();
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

impl fmt::Display for SoutModule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_sout_string())
    }
}

/// Stream output chain builder, mirroring `SoutChain` in `util/soutchain.hpp`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SoutChain {
    hdr: String,
    modules: Vec<SoutModule>,
}

impl SoutChain {
    pub fn new(header: impl Into<String>) -> Self {
        Self {
            hdr: header.into(),
            modules: Vec::new(),
        }
    }

    pub fn clear(&mut self) {
        self.hdr.clear();
        self.modules.clear();
    }

    pub fn header(&mut self, new_header: impl Into<String>) {
        self.hdr = new_header.into();
    }

    pub fn get_header(&self) -> &str {
        &self.hdr
    }

    pub fn begin(&mut self, module: impl Into<String>) -> &mut SoutModule {
        self.modules.push(SoutModule::new(module));
        self.modules.last_mut().expect("module just pushed")
    }

    /// Kept for compatibility with the upstream `SoutChain::end()` API.
    pub fn end(&mut self) {}

    pub fn module(&mut self, module: SoutModule) {
        self.modules.push(module);
    }

    pub fn modules(&self) -> &[SoutModule] {
        &self.modules
    }

    pub fn option(&mut self, name: impl Into<String>) {
        if let Some(last) = self.modules.last_mut() {
            last.option_flag(name);
        }
    }

    pub fn option_value(&mut self, name: impl Into<String>, value: impl Into<SoutOption>) {
        if let Some(last) = self.modules.last_mut() {
            last.option(name, value);
        }
    }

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

/// Decodes `%XX` percent-encoded UTF-8 sequences in a URL component.
fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = &input[i + 1..i + 3];
            if let Ok(b) = u8::from_str_radix(hex, 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

/// Normalizes `.` and `..` path segments (`QUrl::NormalizePathSegments`).
fn normalize_path_segments(path: &str) -> String {
    let replaced = path.replace('\\', "/");
    let leading_slash = replaced.starts_with('/');
    let trailing_slash = replaced.len() > 1 && replaced.ends_with('/');

    let mut stack: Vec<&str> = Vec::new();
    for seg in replaced.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if let Some(last) = stack.last() {
                    // Do not pop a Windows drive prefix like "C:"
                    let is_drive = last.len() == 2
                        && last.as_bytes()[0].is_ascii_alphabetic()
                        && last.as_bytes()[1] == b':';
                    if !is_drive {
                        stack.pop();
                    }
                }
            }
            s => stack.push(s),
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

/// Converts `/` separators to the host platform's native directory separator
/// (`QDir::toNativeSeparators`).
pub fn to_native_separators(path: &str) -> String {
    if MAIN_SEPARATOR == '/' {
        path.to_owned()
    } else {
        path.replace('/', &MAIN_SEPARATOR.to_string())
    }
}

/// Minimal `QUrl` model implementing the subset used by `convert.cpp`:
/// `isEmpty`, `fileName`, `path`, `setPath`, `toLocalFile`, and `toDisplayString`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SimpleUrl {
    raw: String,
    scheme: Option<String>,
    authority: Option<String>,
    path: String,
    query: Option<String>,
    fragment: Option<String>,
}

impl SimpleUrl {
    pub fn parse(raw: &str) -> Self {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Self::default();
        }

        // Split fragment and query first.
        let (before_frag, fragment) = match trimmed.split_once('#') {
            Some((a, f)) => (a, Some(f.to_owned())),
            None => (trimmed, None),
        };
        let (before_query, query) = match before_frag.split_once('?') {
            Some((a, q)) => (a, Some(q.to_owned())),
            None => (before_frag, None),
        };

        // Detect RFC 3986 scheme://... (avoid mistaking Windows "C:\..." for a scheme).
        if let Some(scheme_end) = before_query.find("://") {
            let candidate = &before_query[..scheme_end];
            if !candidate.is_empty()
                && candidate
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
            {
                let rest = &before_query[scheme_end + 3..];
                let (authority, path) = match rest.find('/') {
                    Some(idx) => (Some(rest[..idx].to_owned()), rest[idx..].to_owned()),
                    None => (Some(rest.to_owned()), String::new()),
                };
                return Self {
                    raw: trimmed.to_owned(),
                    scheme: Some(candidate.to_ascii_lowercase()),
                    authority,
                    path,
                    query,
                    fragment,
                };
            }
        }

        Self {
            raw: trimmed.to_owned(),
            scheme: None,
            authority: None,
            path: trimmed.replace('\\', "/"),
            query,
            fragment,
        }
    }

    pub fn from_local_file(path: &str) -> Self {
        let normalized = path.replace('\\', "/");
        let url_path = if normalized.len() >= 2
            && normalized.as_bytes()[0].is_ascii_alphabetic()
            && normalized.as_bytes()[1] == b':'
        {
            format!("/{normalized}")
        } else {
            normalized
        };
        Self {
            raw: format!("file://{url_path}"),
            scheme: Some("file".to_owned()),
            authority: Some(String::new()),
            path: url_path,
            query: None,
            fragment: None,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.raw.is_empty() && self.path.is_empty() && self.scheme.is_none()
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn set_path(&mut self, new_path: impl Into<String>) {
        self.path = new_path.into();
        self.raw = self.reconstruct_raw();
    }

    pub fn file_name(&self) -> &str {
        let clean = self.path.trim_end_matches('/');
        match clean.rsplit_once('/') {
            Some((_, name)) => name,
            None => clean,
        }
    }

    /// Mirrors `QUrl::toLocalFile()`: extracts a local filesystem path for `file://`
    /// or schemeless local paths, returning an empty string for non-local schemes.
    pub fn to_local_file(&self) -> String {
        match self.scheme.as_deref() {
            None => percent_decode(&self.path),
            Some("file") => {
                let decoded = percent_decode(&self.path);
                // Convert "/C:/foo" -> "C:/foo" (Windows drive letter in file:// URI).
                let bytes = decoded.as_bytes();
                if bytes.len() >= 3
                    && bytes[0] == b'/'
                    && bytes[1].is_ascii_alphabetic()
                    && bytes[2] == b':'
                {
                    decoded[1..].to_owned()
                } else if let Some(auth) = self.authority.as_deref().filter(|a| !a.is_empty()) {
                    // UNC host: file://server/share/file -> //server/share/file
                    format!("//{auth}{decoded}")
                } else {
                    decoded
                }
            }
            Some(_) => String::new(),
        }
    }

    /// Mirrors `QUrl::toDisplayString(QUrl::RemovePassword | QUrl::PreferLocalFile | QUrl::NormalizePathSegments)`.
    pub fn to_display_string_prefer_local(&self) -> String {
        if self.is_empty() {
            return String::new();
        }
        if self.scheme.is_none() || self.scheme.as_deref() == Some("file") {
            let local = self.to_local_file();
            return normalize_path_segments(&local);
        }

        let mut out = String::new();
        if let Some(scheme) = &self.scheme {
            out.push_str(scheme);
            out.push_str("://");
        }
        if let Some(auth) = &self.authority {
            if let Some((userinfo, host)) = auth.split_once('@') {
                let user = userinfo.split(':').next().unwrap_or(userinfo);
                if !user.is_empty() {
                    out.push_str(user);
                    out.push('@');
                }
                out.push_str(host);
            } else {
                out.push_str(auth);
            }
        }
        let norm_path = normalize_path_segments(&self.path);
        out.push_str(&norm_path);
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

    fn reconstruct_raw(&self) -> String {
        if let Some(scheme) = &self.scheme {
            let mut out = format!("{scheme}://");
            if let Some(auth) = &self.authority {
                out.push_str(auth);
            }
            out.push_str(&self.path);
            if let Some(q) = &self.query {
                out.push('?');
                out.push_str(q);
            }
            if let Some(f) = &self.fragment {
                out.push('#');
                out.push_str(f);
            }
            out
        } else {
            self.path.clone()
        }
    }
}

/// Mirrors the `urlToDisplayString(filestr)` macro in `convert.cpp`:
/// `toNativeSeparators(QUrl(filestr).toDisplayString(QUrl::RemovePassword | QUrl::PreferLocalFile | QUrl::NormalizePathSegments))`.
pub fn url_to_display_string(file_str: &str) -> String {
    let url = SimpleUrl::parse(file_str);
    url_to_display_string_from_url(&url)
}

/// Helper equivalent to `urlToDisplayString(outgoingMRL)` when already holding a [`SimpleUrl`].
pub fn url_to_display_string_from_url(url: &SimpleUrl) -> String {
    to_native_separators(&url.to_display_string_prefer_local())
}

/// Mirrors `SoutInputBox` from `dialogs/sout/sout_widgets.hpp`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SoutInputBox {
    pub mrl: String,
}

impl SoutInputBox {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_mrl(&mut self, mrl: impl Into<String>) {
        self.mrl = mrl.into();
    }
}

/// Mirrors `QLineEdit` properties used in `ConvertDialog`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineEditState {
    pub text: String,
    pub read_only: bool,
    pub minimum_width: u32,
    pub tool_tip: String,
}

impl Default for LineEditState {
    fn default() -> Self {
        Self {
            text: String::new(),
            read_only: true,
            minimum_width: 300,
            tool_tip: String::new(),
        }
    }
}

/// Mirrors `QCheckBox` properties used in `ConvertDialog`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckBoxState {
    pub label: String,
    pub checked: bool,
    pub tool_tip: String,
}

impl CheckBoxState {
    pub fn new(label: impl Into<String>, checked: bool) -> Self {
        Self {
            label: label.into(),
            checked,
            tool_tip: String::new(),
        }
    }

    pub fn with_tool_tip(mut self, tool_tip: impl Into<String>) -> Self {
        self.tool_tip = tool_tip.into();
        self
    }
}

/// Mirrors `QRadioButton` properties used in `ConvertDialog`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RadioButtonState {
    pub label: String,
    pub checked: bool,
}

impl RadioButtonState {
    pub fn new(label: impl Into<String>, checked: bool) -> Self {
        Self {
            label: label.into(),
            checked,
        }
    }
}

/// Mirrors `QPushButton` properties used in `ConvertDialog`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushButtonState {
    pub label: String,
    pub enabled: bool,
    pub is_default: bool,
}

impl PushButtonState {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            enabled: true,
            is_default: false,
        }
    }
}

/// Mirrors `VLCProfileSelector` interface consumed by `ConvertDialog`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcProfileSelector {
    enabled: bool,
    mux: String,
    transcode: SoutChain,
}

impl Default for VlcProfileSelector {
    fn default() -> Self {
        let mut transcode = SoutChain::new("");
        let module = transcode.begin("transcode");
        module.option("vcodec", "h264");
        module.option("acodec", "mpga");
        module.option("ab", "128");
        module.option("channels", "2");
        module.option("samplerate", "44100");
        module.option("scodec", "none");
        Self {
            enabled: true,
            mux: "mp4".to_owned(),
            transcode,
        }
    }
}

impl VlcProfileSelector {
    pub fn new(mux: impl Into<String>, transcode: SoutChain) -> Self {
        Self {
            enabled: true,
            mux: mux.into(),
            transcode,
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn get_mux(&self) -> &str {
        &self.mux
    }

    pub fn set_mux(&mut self, mux: impl Into<String>) {
        self.mux = mux.into();
    }

    pub fn get_transcode(&self) -> SoutChain {
        self.transcode.clone()
    }

    pub fn set_transcode(&mut self, transcode: SoutChain) {
        self.transcode = transcode;
    }
}

/// Pure-Rust port of `ConvertDialog` (`modules/gui/qt/dialogs/sout/convert.cpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConvertDialog {
    pub window_title: String,
    pub window_role: String,
    pub input_box: SoutInputBox,
    pub file_line: LineEditState,
    pub file_select_button: Option<PushButtonState>,
    pub append_box: Option<CheckBoxState>,
    pub convert_radio: RadioButtonState,
    pub dump_radio: RadioButtonState,
    pub convert_panel_enabled: bool,
    pub display_box: CheckBoxState,
    pub deinter_box: CheckBoxState,
    pub profile: VlcProfileSelector,
    pub ok_button: PushButtonState,
    pub cancel_button: PushButtonState,
    pub incoming_mrls: Vec<String>,
    pub single_file_selected: bool,
    pub outgoing_mrl: SimpleUrl,
    pub mrls: Vec<String>,
    pub visible: bool,
    pub accepted: bool,
    pub debug_logs: Vec<String>,
}

impl ConvertDialog {
    /// Constructs a new `ConvertDialog` for `input_mrls` and a default `VlcProfileSelector`.
    pub fn new(input_mrls: Vec<String>) -> Self {
        Self::with_profile(input_mrls, VlcProfileSelector::default())
    }

    /// Constructs a new `ConvertDialog` with an explicit [`VlcProfileSelector`].
    pub fn with_profile(input_mrls: Vec<String>, profile: VlcProfileSelector) -> Self {
        let single_file_selected = input_mrls.len() == 1;

        let mut input_box = SoutInputBox::new();
        if single_file_selected {
            input_box.set_mrl(input_mrls[0].clone());
        } else {
            input_box.set_mrl("Multiple files selected.");
        }

        let mut file_line = LineEditState::default();
        let (file_select_button, append_box) = if single_file_selected {
            (Some(PushButtonState::new("Browse")), None)
        } else {
            file_line.text = "Multiple Files Selected.".to_owned();
            file_line.read_only = true;
            file_line.tool_tip =
                "Files will be placed in the same directory with the same name.".to_owned();
            (
                None,
                Some(CheckBoxState::new("Append '-converted' to filename", false)),
            )
        };

        let convert_radio = RadioButtonState::new("Convert", true);
        let dump_radio = RadioButtonState::new("Dump raw input", false);

        let display_box = CheckBoxState::new("Display the output", false)
            .with_tool_tip("This displays the resulting media, but can slow things down.");
        let deinter_box = CheckBoxState::new("Deinterlace", false);

        let mut ok_button = PushButtonState::new("&Start");
        ok_button.is_default = true;
        let cancel_button = PushButtonState::new("&Cancel");

        let mut dlg = Self {
            window_title: "Convert".to_owned(),
            window_role: "vlc-convert".to_owned(),
            input_box,
            file_line,
            file_select_button,
            append_box,
            convert_radio,
            dump_radio,
            convert_panel_enabled: true,
            display_box,
            deinter_box,
            profile,
            ok_button,
            cancel_button,
            incoming_mrls: input_mrls,
            single_file_selected,
            outgoing_mrl: SimpleUrl::default(),
            mrls: Vec::new(),
            visible: true,
            accepted: false,
            debug_logs: Vec::new(),
        };
        dlg.validate();
        dlg
    }

    /// Returns the generated MRLs after `accept()` (`ConvertDialog::getMrls`).
    pub fn get_mrls(&self) -> &[String] {
        &self.mrls
    }

    /// Toggles between `Convert` mode and `Dump raw input` mode, updating
    /// `convert_panel_enabled` and `profile.is_enabled()` as in Qt's
    /// `connect(convertRadio, &QRadioButton::toggled, convertPanel, &QWidget::setEnabled)`.
    pub fn set_convert_mode(&mut self, convert: bool) {
        self.convert_radio.checked = convert;
        self.dump_radio.checked = !convert;
        self.convert_panel_enabled = convert;
        self.profile.set_enabled(convert);
    }

    /// Convenience inverse of [`Self::set_convert_mode`].
    pub fn set_dump_raw(&mut self, dump_raw: bool) {
        self.set_convert_mode(!dump_raw);
    }

    pub fn set_display_output(&mut self, display: bool) {
        self.display_box.checked = display;
    }

    pub fn set_deinterlace(&mut self, deinterlace: bool) {
        self.deinter_box.checked = deinterlace;
    }

    pub fn set_append_converted(&mut self, append: bool) {
        if let Some(box_state) = self.append_box.as_mut() {
            box_state.checked = append;
        }
    }

    /// Updates the profile selector and propagates `optionsChanged` -> `setDestinationFileExtension`.
    pub fn set_profile(&mut self, mut profile: VlcProfileSelector) {
        profile.set_enabled(self.convert_panel_enabled);
        self.profile = profile;
        self.set_destination_file_extension();
    }

    /// Computes the file filter string passed to `QFileDialog::getSaveFileUrl` in `fileBrowse()`.
    pub fn file_browse_filter(&self) -> String {
        let file_extension = if !self.profile.is_enabled() {
            ".*".to_owned()
        } else {
            format!(".{}", self.profile.get_mux())
        };
        format!("Containers (*{file_extension});;All (*.*)")
    }

    /// Applies the URL chosen in the save-file dialog (`ConvertDialog::fileBrowse()`).
    pub fn file_browse_selected(&mut self, save_file_url: &str) {
        self.outgoing_mrl = SimpleUrl::parse(save_file_url);
        let display = url_to_display_string_from_url(&self.outgoing_mrl);
        self.set_file_line_text(display);
        self.set_destination_file_extension();
    }

    /// Updates `file_line.text` and triggers `validate()`.
    pub fn set_file_line_text(&mut self, text: impl Into<String>) {
        self.file_line.text = text.into();
        self.validate();
    }

    /// Mirrors `QLineEdit::editingFinished` -> `setDestinationFileExtension`.
    pub fn editing_finished(&mut self) {
        self.set_destination_file_extension();
    }

    /// Mirrors `ConvertDialog::setDestinationFileExtension()`:
    /// appends `.<mux>` to `outgoing_mrl` when `outgoing_mrl` is non-empty,
    /// `profile` is enabled, and `outgoing_mrl.fileName()` has no `'.'`.
    pub fn set_destination_file_extension(&mut self) {
        if !self.outgoing_mrl.is_empty()
            && self.profile.is_enabled()
            && !self.outgoing_mrl.file_name().contains('.')
        {
            let extension = format!(".{}", self.profile.get_mux());
            let new_path = format!("{}{}", self.outgoing_mrl.path(), extension);
            self.outgoing_mrl.set_path(new_path);
            let display = url_to_display_string_from_url(&self.outgoing_mrl);
            self.set_file_line_text(display);
        }
    }

    /// Mirrors `ConvertDialog::validate()`: enables `ok_button` iff `file_line` is non-empty.
    pub fn validate(&mut self) {
        self.ok_button.enabled = !self.file_line.text.is_empty();
    }

    /// Mirrors `ConvertDialog::reject()`.
    pub fn reject(&mut self) {
        self.visible = false;
        self.accepted = false;
    }

    /// Validated wrapper over [`Self::accept`] returning [`VlcResult`].
    pub fn try_accept(&mut self) -> VlcResult<&[String]> {
        if self.file_line.text.is_empty() {
            return Err(VlcError::InvalidArg(
                "destination file path cannot be empty".to_owned(),
            ));
        }
        if self.incoming_mrls.is_empty() {
            return Err(VlcError::InvalidArg(
                "no incoming MRLs provided to ConvertDialog".to_owned(),
            ));
        }
        self.accept();
        Ok(&self.mrls)
    }

    /// Mirrors `ConvertDialog::accept()`, building `SoutChain` MRLs for every incoming MRL.
    pub fn accept(&mut self) {
        self.visible = false;
        self.mrls.clear();
        self.debug_logs.clear();

        for i in 0..self.incoming_mrls.len() {
            let mut mrl = SoutChain::default();

            if self.dump_radio.checked {
                mrl.header(format!(" :demux=dump :demuxdump-file={}", self.file_line.text));
            } else {
                mrl = self.profile.get_transcode();
                let existing_header = mrl.get_header().to_owned();
                mrl.header(format!(" :sout=#{existing_header}"));
                if self.deinter_box.checked {
                    mrl.option("deinterlace");
                }

                let new_file_name = if self.single_file_selected {
                    self.outgoing_mrl.to_local_file()
                } else {
                    let file_extension = if !self.profile.is_enabled() {
                        ".*".to_owned()
                    } else {
                        format!(".{}", self.profile.get_mux())
                    };

                    let mut name = SimpleUrl::parse(&self.incoming_mrls[i]).to_local_file();

                    // Remove the existing extension (if any)
                    if let Some(ext_pos) = name.rfind('.') {
                        name.truncate(ext_pos);
                    }

                    // If we have multiple files (i.e. we have an append_box) and it's checked
                    if self.append_box.as_ref().is_some_and(|b| b.checked) {
                        name.push_str("-converted");
                    }

                    // Stick our new extension on
                    name.push_str(&file_extension);
                    name
                };

                mrl.end();
                let mut dst_module = SoutModule::new("std");
                let mut file = SoutModule::new("file");
                file.option_flag("no-overwrite");
                dst_module.option("access", file);
                dst_module.option("mux", self.profile.get_mux());
                dst_module.option("dst", new_file_name);

                if self.display_box.checked {
                    let mut duplicate = SoutModule::new("duplicate");
                    duplicate.option("dst", "display");
                    duplicate.option("dst", dst_module);
                    mrl.module(duplicate);
                } else {
                    mrl.module(dst_module);
                }
            }

            let mrl_str = mrl.to_sout_string();
            self.debug_logs.push(format!("Transcode chain: {mrl_str}"));
            self.mrls.push(mrl_str);
        }

        self.accepted = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_file_convert_and_extension_completion() {
        let mut dlg = ConvertDialog::new(vec!["file:///media/input.mkv".to_owned()]);
        assert!(dlg.single_file_selected);
        assert_eq!(dlg.input_box.mrl, "file:///media/input.mkv");
        assert!(!dlg.ok_button.enabled);
        assert_eq!(dlg.file_browse_filter(), "Containers (*.mp4);;All (*.*)");

        // Selecting a path without an extension appends ".mp4" from the active profile.
        dlg.file_browse_selected("file:///tmp/output");
        assert_eq!(dlg.outgoing_mrl.to_local_file(), "/tmp/output.mp4");
        assert!(dlg.ok_button.enabled);

        dlg.set_deinterlace(true);
        dlg.set_display_output(true);
        let mrls = dlg.try_accept().expect("accept succeeds");
        assert_eq!(mrls.len(), 1);
        assert_eq!(
            mrls[0],
            " :sout=#transcode{vcodec=h264,acodec=mpga,ab=128,channels=2,samplerate=44100,scodec=none,deinterlace}:duplicate{dst=display,dst=std{access=file{no-overwrite},mux=mp4,dst=/tmp/output.mp4}}"
        );
        assert!(!dlg.visible);
        assert!(dlg.accepted);
    }

    #[test]
    fn multi_file_batch_naming_with_append_converted() {
        let mut dlg = ConvertDialog::new(vec![
            "file:///videos/clip1.avi".to_owned(),
            "file:///videos/my%20clip2.mov".to_owned(),
        ]);
        assert!(!dlg.single_file_selected);
        assert_eq!(dlg.input_box.mrl, "Multiple files selected.");
        assert_eq!(dlg.file_line.text, "Multiple Files Selected.");
        assert!(dlg.ok_button.enabled);

        dlg.set_append_converted(true);
        let mrls = dlg.try_accept().expect("batch accept succeeds");
        assert_eq!(mrls.len(), 2);
        assert!(mrls[0].ends_with(":std{access=file{no-overwrite},mux=mp4,dst=/videos/clip1-converted.mp4}"));
        // Spaces in destination path trigger SoutOption single-quoting.
        assert!(mrls[1].ends_with(
            ":std{access=file{no-overwrite},mux=mp4,dst='/videos/my clip2-converted.mp4'}"
        ));
    }

    #[test]
    fn dump_raw_mode_and_filter_behave_like_upstream() {
        let mut dlg = ConvertDialog::new(vec!["file:///tmp/stream.ts".to_owned()]);
        dlg.set_dump_raw(true);
        assert!(!dlg.convert_panel_enabled);
        assert!(!dlg.profile.is_enabled());
        assert_eq!(dlg.file_browse_filter(), "Containers (*.*);;All (*.*)");

        // Profile disabled -> setDestinationFileExtension does not append ".mp4".
        dlg.file_browse_selected("file:///tmp/raw_capture");
        assert_eq!(dlg.outgoing_mrl.to_local_file(), "/tmp/raw_capture");

        dlg.accept();
        assert_eq!(
            dlg.get_mrls(),
            &[format!(" :demux=dump :demuxdump-file={}", dlg.file_line.text)]
        );
    }

    #[test]
    fn url_display_removes_password_and_normalizes_segments() {
        let displayed = url_to_display_string("http://alice:secret@example.com/a/b/../c/./stream");
        assert_eq!(
            displayed,
            to_native_separators("http://alice@example.com/a/c/stream")
        );

        let local = url_to_display_string("file:///C:/Users/demo/../video.mp4");
        assert_eq!(local, to_native_separators("C:/Users/video.mp4"));
    }
}
