//! Pure-Rust port of `modules/gui/qt/dialogs/sout/sout_widgets.hpp` from `videolan/vlc`.
//!
//! Stream output destination and input widgets for Qt stream output dialogs.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/qt/dialogs/sout/sout_widgets.hpp`
//! - Copyright (C) 2009 the VideoLAN team (Authors: Jean-Baptiste Kempf)
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later codebase)

use std::fmt;

use crate::prelude::{VlcError, VlcResult};

/// Minimum valid TCP/UDP destination port for stream output widgets.
pub const SOUT_PORT_MIN: u16 = 1;
/// Maximum valid TCP/UDP destination port for stream output widgets.
pub const SOUT_PORT_MAX: u16 = u16::MAX;

/// Default port for [`HTTPDestBox`].
pub const DEFAULT_HTTP_PORT: u16 = 8080;
/// Default port for [`MMSHDestBox`].
pub const DEFAULT_MMSH_PORT: u16 = 8080;
/// Default port for [`RTSPDestBox`].
pub const DEFAULT_RTSP_PORT: u16 = 8554;
/// Default port for [`UDPDestBox`].
pub const DEFAULT_UDP_PORT: u16 = 1234;
/// Default base port for [`SRTDestBox`].
pub const DEFAULT_SRT_PORT: u16 = 7001;
/// Default destination port for [`RISTDestBox`].
pub const DEFAULT_RIST_PORT: u16 = 1968;
/// Default base port for [`RTPDestBox`].
pub const DEFAULT_RTP_PORT: u16 = 5004;
/// Default port for [`ICEDestBox`].
pub const DEFAULT_ICE_PORT: u16 = 8000;

/// Supported file extensions filter string used by [`FileDestBox`] browse dialogs.
pub const FILE_DEST_CONTAINER_FILTER: &str =
    "Containers (*.ps *.ts *.mpg *.ogg *.asf *.mp4 *.mov *.wav *.raw *.flv *.webm)";

/// Default source type label when an input MRL has no explicit URI scheme.
pub const DEFAULT_SOURCE_TYPE_LABEL: &str = "File/Directory";

/// Validates that `port` is within `[SOUT_PORT_MIN, SOUT_PORT_MAX]`.
pub fn validate_sout_port(port: u16) -> VlcResult<u16> {
    if port < SOUT_PORT_MIN {
        return Err(VlcError::InvalidArg(format!(
            "stream output port must be >= {SOUT_PORT_MIN}, got {port}"
        )));
    }
    Ok(port)
}

/// Clamps an integer port value to `[SOUT_PORT_MIN, SOUT_PORT_MAX]`.
#[inline]
pub fn clamp_sout_port(port: i32) -> u16 {
    port.clamp(SOUT_PORT_MIN as i32, SOUT_PORT_MAX as i32) as u16
}

/// Escapes and optionally single-quotes a stream output option value matching VLC `SoutOption`.
fn format_sout_option_value(value: &str) -> String {
    if value.is_empty() {
        return String::new();
    }
    let needs_quotes = value
        .chars()
        .any(|c| matches!(c, '=' | ',' | ' ' | '\t'));
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' | '\'' | '"' => {
                escaped.push('\\');
                escaped.push(ch);
            }
            _ => escaped.push(ch),
        }
    }
    if needs_quotes {
        format!("'{escaped}'")
    } else {
        escaped
    }
}

/// Formats a single sout module expression (`module{k=v,flag,...}`).
fn format_sout_module(module_name: &str, options: &[(&str, Option<&str>, bool)]) -> String {
    let mut out = String::from(module_name);
    if options.is_empty() {
        return out;
    }
    out.push('{');
    for (idx, (key, val, raw)) in options.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push_str(key);
        if let Some(v) = val {
            let formatted = if *raw {
                (*v).to_string()
            } else {
                format_sout_option_value(v)
            };
            if !formatted.is_empty() {
                out.push('=');
                out.push_str(&formatted);
            }
        }
    }
    out.push('}');
    out
}

/// Returns the byte index of the trailing `.ext` if `s` ends with `.` followed by
/// `min_len..=max_len` characters (matching `\\..{min,max}$`).
fn trailing_extension_dot_index(s: &str, min_len: usize, max_len: usize) -> Option<usize> {
    let dot_idx = s.rfind('.')?;
    let ext = &s[dot_idx + 1..];
    if ext.contains('\n') || ext.contains('\r') {
        return None;
    }
    let count = ext.chars().count();
    if (min_len..=max_len).contains(&count) {
        Some(dot_idx)
    } else {
        None
    }
}

/// Strips `user:password@` credentials from an `authority` while keeping `user@` if desired.
fn strip_uri_password(mrl: &str) -> String {
    let Some(scheme_end) = mrl.find("://") else {
        return mrl.to_string();
    };
    let after_scheme = scheme_end + 3;
    let rest = &mrl[after_scheme..];
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    if let Some(at_pos) = authority.rfind('@') {
        let userinfo = &authority[..at_pos];
        if let Some(colon_pos) = userinfo.find(':') {
            let user = &userinfo[..colon_pos];
            let host_and_port = &authority[at_pos + 1..];
            let tail = &rest[authority_end..];
            return if user.is_empty() {
                format!("{}{host_and_port}{tail}", &mrl[..after_scheme])
            } else {
                format!("{}{user}@{host_and_port}{tail}", &mrl[..after_scheme])
            };
        }
    }
    mrl.to_string()
}

/// Widget displaying the source MRL and detected input stream type (`SoutInputBox` in C++).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoutInputBox {
    title: String,
    source_line: String,
    source_value_label: String,
}

impl Default for SoutInputBox {
    fn default() -> Self {
        Self::new("")
    }
}

impl SoutInputBox {
    /// Creates a new `SoutInputBox` with optional initial `mrl`.
    pub fn new(mrl: &str) -> Self {
        let mut widget = Self {
            title: String::from("Source"),
            source_line: String::new(),
            source_value_label: String::new(),
        };
        if !mrl.is_empty() {
            widget.source_line = mrl.to_string();
        }
        widget
    }

    /// Updates the displayed source MRL and type label (`SoutInputBox::setMRL`).
    pub fn set_mrl(&mut self, mrl: &str) {
        if let Some(pos) = mrl.find("://") {
            let scheme = &mrl[..pos];
            if scheme.eq_ignore_ascii_case("window") {
                self.source_line = mrl.to_string();
                return;
            }
            if scheme.eq_ignore_ascii_case("file") {
                let local = &mrl[pos + 3..];
                let cleaned = local.strip_prefix("//").unwrap_or(local);
                self.source_line = cleaned.to_string();
                self.source_value_label = scheme.to_ascii_lowercase();
                return;
            }
            self.source_line = strip_uri_password(mrl);
            self.source_value_label = if scheme.is_empty() {
                String::from(DEFAULT_SOURCE_TYPE_LABEL)
            } else {
                scheme.to_ascii_lowercase()
            };
        } else {
            self.source_line = mrl.to_string();
            self.source_value_label = String::from(DEFAULT_SOURCE_TYPE_LABEL);
        }
    }

    /// Returns the group box title (`"Source"`).
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Returns the read-only source line text (`sourceLine->text()`).
    pub fn source_line(&self) -> &str {
        &self.source_line
    }

    /// Returns the detected source type label (`sourceValueLabel->text()`).
    pub fn source_type(&self) -> &str {
        &self.source_value_label
    }
}

/// Shared base state for destination widgets (`VirtualDestBox` protected members).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DestBoxState {
    /// Cached MRL string (`VirtualDestBox::mrl`).
    pub mrl: String,
    /// Explanatory description shown in the widget header (`VirtualDestBox::label`).
    pub label: String,
    /// Monotonic counter incremented when `mrlUpdated` is emitted.
    pub mrl_updated_count: u64,
}

impl DestBoxState {
    /// Creates a new base state with the given descriptive `label`.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            mrl: String::new(),
            label: label.into(),
            mrl_updated_count: 0,
        }
    }

    /// Records an `mrlUpdated` signal emission.
    pub fn notify_mrl_updated(&mut self) {
        self.mrl_updated_count = self.mrl_updated_count.saturating_add(1);
    }
}

/// Abstract stream output destination widget interface (`VirtualDestBox` in C++).
pub trait VirtualDestBox {
    /// Computes the VLC stream output MRL chain string for the requested `mux`.
    fn get_mrl(&self, mux: &str) -> String;

    /// Returns the descriptive label text displayed by this destination box.
    fn label(&self) -> &str;

    /// Returns the cached MRL string stored on this destination box.
    fn cached_mrl(&self) -> &str;

    /// Returns how many times `mrlUpdated` has been emitted for this widget.
    fn mrl_updated_count(&self) -> u64;
}

/// File stream output destination widget (`FileDestBox` in C++).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDestBox {
    state: DestBoxState,
    file_edit: String,
}

impl Default for FileDestBox {
    fn default() -> Self {
        Self::new()
    }
}

impl FileDestBox {
    /// Constructs a new `FileDestBox`.
    pub fn new() -> Self {
        Self {
            state: DestBoxState::new("This module writes the transcoded stream to a file."),
            file_edit: String::new(),
        }
    }

    /// Sets the target output file path (equivalent to editing `fileEdit` or `fileBrowse`).
    pub fn set_file_path(&mut self, path: impl Into<String>) {
        self.file_edit = path.into();
        self.state.notify_mrl_updated();
    }

    /// Applies the path selected by a file browse action (`FileDestBox::fileBrowse`).
    pub fn file_browse(&mut self, selected_path: impl Into<String>) {
        self.set_file_path(selected_path);
    }

    /// Returns the current destination filename.
    pub fn file_path(&self) -> &str {
        &self.file_edit
    }
}

impl VirtualDestBox for FileDestBox {
    fn get_mrl(&self, mux: &str) -> String {
        if self.file_edit.is_empty() {
            return String::new();
        }
        let mut output_file = self.file_edit.clone();
        let mut include_mux = false;
        if !mux.is_empty() {
            if let Some(dot_idx) = trailing_extension_dot_index(&output_file, 2, 4) {
                if !output_file.ends_with(mux) {
                    output_file.truncate(dot_idx + 1);
                    output_file.push_str(mux);
                }
            } else if !output_file.ends_with(mux) {
                include_mux = true;
            }
        }

        let mut opts: Vec<(&str, Option<&str>, bool)> = Vec::with_capacity(3);
        if include_mux {
            opts.push(("mux", Some(mux), false));
        }
        opts.push(("dst", Some(output_file.as_str()), false));
        opts.push(("no-overwrite", None, false));
        format_sout_module("file", &opts)
    }

    fn label(&self) -> &str {
        &self.state.label
    }

    fn cached_mrl(&self) -> &str {
        &self.state.mrl
    }

    fn mrl_updated_count(&self) -> u64 {
        self.state.mrl_updated_count
    }
}

/// HTTP stream output destination widget (`HTTPDestBox` in C++).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HTTPDestBox {
    state: DestBoxState,
    http_edit: String,
    http_port: u16,
}

impl Default for HTTPDestBox {
    fn default() -> Self {
        Self::new()
    }
}

impl HTTPDestBox {
    /// Constructs a new `HTTPDestBox` with path `"/"` and port `8080`.
    pub fn new() -> Self {
        Self {
            state: DestBoxState::new(
                "This module outputs the transcoded stream to a network via HTTP.",
            ),
            http_edit: String::from("/"),
            http_port: DEFAULT_HTTP_PORT,
        }
    }

    /// Sets the HTTP mount path (`HTTPEdit`).
    pub fn set_path(&mut self, path: impl Into<String>) {
        self.http_edit = path.into();
        self.state.notify_mrl_updated();
    }

    /// Sets and validates the HTTP listening port (`HTTPPort`).
    pub fn set_port(&mut self, port: u16) -> VlcResult<()> {
        self.http_port = validate_sout_port(port)?;
        self.state.notify_mrl_updated();
        Ok(())
    }

    /// Returns the configured HTTP path.
    pub fn path(&self) -> &str {
        &self.http_edit
    }

    /// Returns the configured HTTP port.
    pub fn port(&self) -> u16 {
        self.http_port
    }
}

impl VirtualDestBox for HTTPDestBox {
    fn get_mrl(&self, mux: &str) -> String {
        if self.http_edit.is_empty() {
            return String::new();
        }
        let path = if self.http_edit.starts_with('/') {
            self.http_edit.clone()
        } else {
            format!("/{}", self.http_edit)
        };
        let dst = format!(":{}{}", self.http_port, path);

        let mut opts: Vec<(&str, Option<&str>, bool)> = Vec::with_capacity(2);
        if trailing_extension_dot_index(&path, 2, 3).is_none() {
            if !mux.is_empty() && mux != "mp4" {
                opts.push(("mux", Some(mux), false));
            } else {
                opts.push(("mux", Some("ffmpeg{mux=flv}"), false));
            }
        }
        opts.push(("dst", Some(dst.as_str()), false));
        format_sout_module("http", &opts)
    }

    fn label(&self) -> &str {
        &self.state.label
    }

    fn cached_mrl(&self) -> &str {
        &self.state.mrl
    }

    fn mrl_updated_count(&self) -> u64 {
        self.state.mrl_updated_count
    }
}

/// MMSH stream output destination widget (`MMSHDestBox` in C++).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MMSHDestBox {
    state: DestBoxState,
    mmsh_edit: String,
    mmsh_port: u16,
}

impl Default for MMSHDestBox {
    fn default() -> Self {
        Self::new()
    }
}

impl MMSHDestBox {
    /// Constructs a new `MMSHDestBox` with address `"0.0.0.0"` and port `8080`.
    pub fn new() -> Self {
        Self {
            state: DestBoxState::new(
                "This module outputs the transcoded stream to a network via the mms protocol.",
            ),
            mmsh_edit: String::from("0.0.0.0"),
            mmsh_port: DEFAULT_MMSH_PORT,
        }
    }

    /// Sets the MMSH bind address (`MMSHEdit`).
    pub fn set_address(&mut self, addr: impl Into<String>) {
        self.mmsh_edit = addr.into();
        self.state.notify_mrl_updated();
    }

    /// Sets and validates the MMSH port (`MMSHPort`).
    pub fn set_port(&mut self, port: u16) -> VlcResult<()> {
        self.mmsh_port = validate_sout_port(port)?;
        self.state.notify_mrl_updated();
        Ok(())
    }

    /// Returns the configured MMSH address.
    pub fn address(&self) -> &str {
        &self.mmsh_edit
    }

    /// Returns the configured MMSH port.
    pub fn port(&self) -> u16 {
        self.mmsh_port
    }
}

impl VirtualDestBox for MMSHDestBox {
    fn get_mrl(&self, _mux: &str) -> String {
        if self.mmsh_edit.is_empty() {
            return String::new();
        }
        let dst = format!("{}:{}", self.mmsh_edit, self.mmsh_port);
        format_sout_module(
            "std",
            &[
                ("access", Some("mmsh"), false),
                ("mux", Some("asfh"), false),
                ("dst", Some(dst.as_str()), false),
            ],
        )
    }

    fn label(&self) -> &str {
        &self.state.label
    }

    fn cached_mrl(&self) -> &str {
        &self.state.mrl
    }

    fn mrl_updated_count(&self) -> u64 {
        self.state.mrl_updated_count
    }
}

/// RTSP stream output destination widget (`RTSPDestBox` in C++).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RTSPDestBox {
    state: DestBoxState,
    rtsp_edit: String,
    rtsp_port: u16,
}

impl Default for RTSPDestBox {
    fn default() -> Self {
        Self::new()
    }
}

impl RTSPDestBox {
    /// Constructs a new `RTSPDestBox` with path `"/"` and port `8554`.
    pub fn new() -> Self {
        Self {
            state: DestBoxState::new(
                "This module outputs the transcoded stream to a network via RTSP.",
            ),
            rtsp_edit: String::from("/"),
            rtsp_port: DEFAULT_RTSP_PORT,
        }
    }

    /// Sets the RTSP stream path (`RTSPEdit`).
    pub fn set_path(&mut self, path: impl Into<String>) {
        self.rtsp_edit = path.into();
        self.state.notify_mrl_updated();
    }

    /// Sets and validates the RTSP port (`RTSPPort`).
    pub fn set_port(&mut self, port: u16) -> VlcResult<()> {
        self.rtsp_port = validate_sout_port(port)?;
        self.state.notify_mrl_updated();
        Ok(())
    }

    /// Returns the configured RTSP path.
    pub fn path(&self) -> &str {
        &self.rtsp_edit
    }

    /// Returns the configured RTSP port.
    pub fn port(&self) -> u16 {
        self.rtsp_port
    }
}

impl VirtualDestBox for RTSPDestBox {
    fn get_mrl(&self, _mux: &str) -> String {
        if self.rtsp_edit.is_empty() {
            return String::new();
        }
        let path = if self.rtsp_edit.starts_with('/') {
            self.rtsp_edit.clone()
        } else {
            format!("/{}", self.rtsp_edit)
        };
        let sdp = format!("rtsp://:{}{}", self.rtsp_port, path);
        format_sout_module("rtp", &[("sdp", Some(sdp.as_str()), false)])
    }

    fn label(&self) -> &str {
        &self.state.label
    }

    fn cached_mrl(&self) -> &str {
        &self.state.mrl
    }

    fn mrl_updated_count(&self) -> u64 {
        self.state.mrl_updated_count
    }
}

/// UDP stream output destination widget (`UDPDestBox` in C++).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UDPDestBox {
    state: DestBoxState,
    udp_edit: String,
    udp_port: u16,
}

impl Default for UDPDestBox {
    fn default() -> Self {
        Self::new()
    }
}

impl UDPDestBox {
    /// Constructs a new `UDPDestBox` with default port `1234`.
    pub fn new() -> Self {
        Self {
            state: DestBoxState::new(
                "This module outputs the transcoded stream to a network via UDP.",
            ),
            udp_edit: String::new(),
            udp_port: DEFAULT_UDP_PORT,
        }
    }

    /// Sets the UDP destination address (`UDPEdit`).
    pub fn set_address(&mut self, addr: impl Into<String>) {
        self.udp_edit = addr.into();
        self.state.notify_mrl_updated();
    }

    /// Sets and validates the UDP destination port (`UDPPort`).
    pub fn set_port(&mut self, port: u16) -> VlcResult<()> {
        self.udp_port = validate_sout_port(port)?;
        self.state.notify_mrl_updated();
        Ok(())
    }

    /// Returns the configured UDP destination address.
    pub fn address(&self) -> &str {
        &self.udp_edit
    }

    /// Returns the configured UDP port.
    pub fn port(&self) -> u16 {
        self.udp_port
    }
}

impl VirtualDestBox for UDPDestBox {
    fn get_mrl(&self, mux: &str) -> String {
        if self.udp_edit.is_empty() {
            return String::new();
        }
        let dst = format!("{}:{}", self.udp_edit, self.udp_port);
        let mut opts: Vec<(&str, Option<&str>, bool)> = Vec::with_capacity(2);
        if mux == "ts" {
            opts.push(("mux", Some(mux), false));
        }
        opts.push(("dst", Some(dst.as_str()), false));
        format_sout_module("udp", &opts)
    }

    fn label(&self) -> &str {
        &self.state.label
    }

    fn cached_mrl(&self) -> &str {
        &self.state.mrl
    }

    fn mrl_updated_count(&self) -> u64 {
        self.state.mrl_updated_count
    }
}

/// SRT stream output destination widget (`SRTDestBox` in C++).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SRTDestBox {
    state: DestBoxState,
    srt_edit: String,
    srt_port: u16,
    sap_name: String,
    mux: String,
}

impl Default for SRTDestBox {
    fn default() -> Self {
        Self::new(None)
    }
}

impl SRTDestBox {
    /// Constructs a new `SRTDestBox` with optional fixed `mux` and default port `7001`.
    pub fn new(mux: Option<&str>) -> Self {
        Self {
            state: DestBoxState::new(
                "This module outputs the transcoded stream to a network via SRT.",
            ),
            srt_edit: String::new(),
            srt_port: DEFAULT_SRT_PORT,
            sap_name: String::new(),
            mux: mux.unwrap_or_default().to_string(),
        }
    }

    /// Sets the SRT destination address (`SRTEdit`).
    pub fn set_address(&mut self, addr: impl Into<String>) {
        self.srt_edit = addr.into();
        self.state.notify_mrl_updated();
    }

    /// Sets and validates the SRT base port (`SRTPort`).
    pub fn set_port(&mut self, port: u16) -> VlcResult<()> {
        self.srt_port = validate_sout_port(port)?;
        self.state.notify_mrl_updated();
        Ok(())
    }

    /// Sets the optional SAP announcement stream name (`SAPName`).
    pub fn set_stream_name(&mut self, name: impl Into<String>) {
        self.sap_name = name.into();
        self.state.notify_mrl_updated();
    }

    /// Returns the configured SRT address.
    pub fn address(&self) -> &str {
        &self.srt_edit
    }

    /// Returns the configured SRT base port.
    pub fn port(&self) -> u16 {
        self.srt_port
    }

    /// Returns the configured SAP stream name.
    pub fn stream_name(&self) -> &str {
        &self.sap_name
    }

    /// Returns the fixed muxer string passed at construction.
    pub fn mux(&self) -> &str {
        &self.mux
    }
}

impl VirtualDestBox for SRTDestBox {
    fn get_mrl(&self, _mux: &str) -> String {
        if self.srt_edit.is_empty() {
            return String::new();
        }
        let dst = format!("{}:{}", self.srt_edit, self.srt_port);
        let mut opts: Vec<(&str, Option<&str>, bool)> = Vec::with_capacity(4);
        opts.push(("dst", Some(dst.as_str()), false));
        if !self.mux.is_empty() {
            opts.push(("mux", Some(self.mux.as_str()), false));
        }
        if !self.sap_name.is_empty() {
            opts.push(("sap", None, false));
            opts.push(("name", Some(self.sap_name.as_str()), false));
        }
        format_sout_module("srt", &opts)
    }

    fn label(&self) -> &str {
        &self.state.label
    }

    fn cached_mrl(&self) -> &str {
        &self.state.mrl
    }

    fn mrl_updated_count(&self) -> u64 {
        self.state.mrl_updated_count
    }
}

/// RIST (TR-06) stream output destination widget (`RISTDestBox` in C++).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RISTDestBox {
    state: DestBoxState,
    rist_address: String,
    rist_port: u16,
    rist_name: String,
}

impl Default for RISTDestBox {
    fn default() -> Self {
        Self::new(None)
    }
}

impl RISTDestBox {
    /// Constructs a new `RISTDestBox` with default port `1968` (`_mux` unused upstream).
    pub fn new(_mux: Option<&str>) -> Self {
        Self {
            state: DestBoxState::new(
                "This module outputs the stream using the RIST protocol (TR06).",
            ),
            rist_address: String::new(),
            rist_port: DEFAULT_RIST_PORT,
            rist_name: String::new(),
        }
    }

    /// Sets the RIST destination address (`RISTAddress`).
    pub fn set_address(&mut self, addr: impl Into<String>) {
        self.rist_address = addr.into();
        self.state.notify_mrl_updated();
    }

    /// Sets and validates the RIST destination port (`RISTPort`).
    pub fn set_port(&mut self, port: u16) -> VlcResult<()> {
        self.rist_port = validate_sout_port(port)?;
        self.state.notify_mrl_updated();
        Ok(())
    }

    /// Sets the optional RIST stream `cname` (`RISTName`).
    pub fn set_stream_name(&mut self, name: impl Into<String>) {
        self.rist_name = name.into();
        self.state.notify_mrl_updated();
    }

    /// Returns the configured RIST destination address.
    pub fn address(&self) -> &str {
        &self.rist_address
    }

    /// Returns the configured RIST destination port.
    pub fn port(&self) -> u16 {
        self.rist_port
    }

    /// Returns the configured RIST stream name (`cname`).
    pub fn stream_name(&self) -> &str {
        &self.rist_name
    }
}

impl VirtualDestBox for RISTDestBox {
    fn get_mrl(&self, _mux: &str) -> String {
        if self.rist_address.is_empty() {
            return String::new();
        }
        let dst = format!("{}:{}", self.rist_address, self.rist_port);
        let access = if self.rist_name.is_empty() {
            String::from("rist")
        } else {
            format!("rist{{cname={}}}", self.rist_name)
        };
        format_sout_module(
            "std",
            &[
                ("access", Some(access.as_str()), false),
                ("mux", Some("ts"), false),
                ("dst", Some(dst.as_str()), false),
            ],
        )
    }

    fn label(&self) -> &str {
        &self.state.label
    }

    fn cached_mrl(&self) -> &str {
        &self.state.mrl
    }

    fn mrl_updated_count(&self) -> u64 {
        self.state.mrl_updated_count
    }
}

/// RTP stream output destination widget (`RTPDestBox` in C++).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RTPDestBox {
    state: DestBoxState,
    rtp_edit: String,
    rtp_port: u16,
    sap_name: String,
    mux: String,
}

impl Default for RTPDestBox {
    fn default() -> Self {
        Self::new(None)
    }
}

impl RTPDestBox {
    /// Constructs a new `RTPDestBox` with optional `mux` and default port `5004`.
    pub fn new(mux: Option<&str>) -> Self {
        Self {
            state: DestBoxState::new(
                "This module outputs the transcoded stream to a network via RTP.",
            ),
            rtp_edit: String::new(),
            rtp_port: DEFAULT_RTP_PORT,
            sap_name: String::new(),
            mux: mux.unwrap_or_default().to_string(),
        }
    }

    /// Sets the RTP destination address (`RTPEdit`).
    pub fn set_address(&mut self, addr: impl Into<String>) {
        self.rtp_edit = addr.into();
        self.state.notify_mrl_updated();
    }

    /// Sets and validates the RTP base port (`RTPPort`).
    pub fn set_port(&mut self, port: u16) -> VlcResult<()> {
        self.rtp_port = validate_sout_port(port)?;
        self.state.notify_mrl_updated();
        Ok(())
    }

    /// Sets the optional SAP announcement stream name (`SAPName`).
    pub fn set_stream_name(&mut self, name: impl Into<String>) {
        self.sap_name = name.into();
        self.state.notify_mrl_updated();
    }

    /// Returns the configured RTP destination address.
    pub fn address(&self) -> &str {
        &self.rtp_edit
    }

    /// Returns the configured RTP base port.
    pub fn port(&self) -> u16 {
        self.rtp_port
    }

    /// Returns the configured SAP stream name.
    pub fn stream_name(&self) -> &str {
        &self.sap_name
    }

    /// Returns the fixed muxer string passed at construction.
    pub fn mux(&self) -> &str {
        &self.mux
    }
}

impl VirtualDestBox for RTPDestBox {
    fn get_mrl(&self, _mux: &str) -> String {
        if self.rtp_edit.is_empty() {
            return String::new();
        }
        let port_str = self.rtp_port.to_string();
        let mut opts: Vec<(&str, Option<&str>, bool)> = Vec::with_capacity(5);
        opts.push(("dst", Some(self.rtp_edit.as_str()), false));
        opts.push(("port", Some(port_str.as_str()), false));
        if !self.mux.is_empty() {
            opts.push(("mux", Some(self.mux.as_str()), false));
        }
        if !self.sap_name.is_empty() {
            opts.push(("sap", None, false));
            opts.push(("name", Some(self.sap_name.as_str()), false));
        }
        format_sout_module("rtp", &opts)
    }

    fn label(&self) -> &str {
        &self.state.label
    }

    fn cached_mrl(&self) -> &str {
        &self.state.mrl
    }

    fn mrl_updated_count(&self) -> u64 {
        self.state.mrl_updated_count
    }
}

/// Icecast stream output destination widget (`ICEDestBox` in C++).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ICEDestBox {
    state: DestBoxState,
    ice_edit: String,
    ice_mount_edit: String,
    ice_pass_edit: String,
    ice_port: u16,
}

impl Default for ICEDestBox {
    fn default() -> Self {
        Self::new()
    }
}

impl ICEDestBox {
    /// Constructs a new `ICEDestBox` with default port `8000`.
    pub fn new() -> Self {
        Self {
            state: DestBoxState::new(
                "This module outputs the transcoded stream to an Icecast server.",
            ),
            ice_edit: String::new(),
            ice_mount_edit: String::new(),
            ice_pass_edit: String::new(),
            ice_port: DEFAULT_ICE_PORT,
        }
    }

    /// Sets the Icecast server address (`ICEEdit`).
    pub fn set_address(&mut self, addr: impl Into<String>) {
        self.ice_edit = addr.into();
        self.state.notify_mrl_updated();
    }

    /// Sets the Icecast mount point (`ICEMountEdit`).
    pub fn set_mount_point(&mut self, mount: impl Into<String>) {
        self.ice_mount_edit = mount.into();
        self.state.notify_mrl_updated();
    }

    /// Sets the `login:pass` credentials (`ICEPassEdit`).
    pub fn set_credentials(&mut self, login_pass: impl Into<String>) {
        self.ice_pass_edit = login_pass.into();
        self.state.notify_mrl_updated();
    }

    /// Sets and validates the Icecast server port (`ICEPort`).
    pub fn set_port(&mut self, port: u16) -> VlcResult<()> {
        self.ice_port = validate_sout_port(port)?;
        self.state.notify_mrl_updated();
        Ok(())
    }

    /// Returns the configured Icecast server address.
    pub fn address(&self) -> &str {
        &self.ice_edit
    }

    /// Returns the configured Icecast mount point.
    pub fn mount_point(&self) -> &str {
        &self.ice_mount_edit
    }

    /// Returns the configured `login:pass` string.
    pub fn credentials(&self) -> &str {
        &self.ice_pass_edit
    }

    /// Returns the configured Icecast port.
    pub fn port(&self) -> u16 {
        self.ice_port
    }
}

impl VirtualDestBox for ICEDestBox {
    fn get_mrl(&self, _mux: &str) -> String {
        if self.ice_edit.is_empty() {
            return String::new();
        }
        let url = format!(
            "//{}@{}:{}/{}",
            self.ice_pass_edit, self.ice_edit, self.ice_port, self.ice_mount_edit
        );
        format_sout_module(
            "std",
            &[
                ("access", Some("shout"), false),
                ("mux", Some("ogg"), false),
                ("dst", Some(url.as_str()), false),
            ],
        )
    }

    fn label(&self) -> &str {
        &self.state.label
    }

    fn cached_mrl(&self) -> &str {
        &self.state.mrl
    }

    fn mrl_updated_count(&self) -> u64 {
        self.state.mrl_updated_count
    }
}

/// Unified enum over all `VirtualDestBox` implementations declared in `sout_widgets.hpp`.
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

    fn label(&self) -> &str {
        match self {
            Self::File(b) => b.label(),
            Self::Http(b) => b.label(),
            Self::Mmsh(b) => b.label(),
            Self::Rtsp(b) => b.label(),
            Self::Udp(b) => b.label(),
            Self::Srt(b) => b.label(),
            Self::Rist(b) => b.label(),
            Self::Rtp(b) => b.label(),
            Self::Ice(b) => b.label(),
        }
    }

    fn cached_mrl(&self) -> &str {
        match self {
            Self::File(b) => b.cached_mrl(),
            Self::Http(b) => b.cached_mrl(),
            Self::Mmsh(b) => b.cached_mrl(),
            Self::Rtsp(b) => b.cached_mrl(),
            Self::Udp(b) => b.cached_mrl(),
            Self::Srt(b) => b.cached_mrl(),
            Self::Rist(b) => b.cached_mrl(),
            Self::Rtp(b) => b.cached_mrl(),
            Self::Ice(b) => b.cached_mrl(),
        }
    }

    fn mrl_updated_count(&self) -> u64 {
        match self {
            Self::File(b) => b.mrl_updated_count(),
            Self::Http(b) => b.mrl_updated_count(),
            Self::Mmsh(b) => b.mrl_updated_count(),
            Self::Rtsp(b) => b.mrl_updated_count(),
            Self::Udp(b) => b.mrl_updated_count(),
            Self::Srt(b) => b.mrl_updated_count(),
            Self::Rist(b) => b.mrl_updated_count(),
            Self::Rtp(b) => b.mrl_updated_count(),
            Self::Ice(b) => b.mrl_updated_count(),
        }
    }
}

impl fmt::Display for SoutDestBox {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.get_mrl(""))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sout_input_box_parses_schemes_and_redacts_passwords() {
        let mut box_w = SoutInputBox::new("");
        assert_eq!(box_w.title(), "Source");

        box_w.set_mrl("http://alice:secret@example.org:8080/live.ts");
        assert_eq!(box_w.source_type(), "http");
        assert_eq!(box_w.source_line(), "http://alice@example.org:8080/live.ts");

        box_w.set_mrl("window://0x12345");
        assert_eq!(box_w.source_line(), "window://0x12345");

        box_w.set_mrl("/media/sample.mp4");
        assert_eq!(box_w.source_type(), DEFAULT_SOURCE_TYPE_LABEL);
    }

    #[test]
    fn file_and_http_dest_boxes_generate_expected_mrls() {
        let mut file_box = FileDestBox::new();
        assert_eq!(file_box.get_mrl("mp4"), "");
        file_box.file_browse("/tmp/out.mkv");
        assert_eq!(file_box.mrl_updated_count(), 1);
        assert_eq!(file_box.get_mrl("mp4"), "file{dst=/tmp/out.mp4,no-overwrite}");
        file_box.set_file_path("/tmp/out");
        assert_eq!(file_box.get_mrl("ts"), "file{mux=ts,dst=/tmp/out,no-overwrite}");

        let mut http_box = HTTPDestBox::new();
        assert_eq!(http_box.port(), DEFAULT_HTTP_PORT);
        assert_eq!(
            http_box.get_mrl("mp4"),
            "http{mux='ffmpeg{mux=flv}',dst=:8080/}"
        );
        http_box.set_path("stream.ts");
        assert_eq!(http_box.get_mrl("ts"), "http{dst=:8080/stream.ts}");
    }

    #[test]
    fn network_dest_boxes_generate_expected_mrls_and_validate_ports() {
        let mut mmsh = MMSHDestBox::new();
        assert_eq!(
            mmsh.get_mrl(""),
            "std{access=mmsh,mux=asfh,dst=0.0.0.0:8080}"
        );
        assert!(mmsh.set_port(0).is_err());

        let rtsp = RTSPDestBox::new();
        assert_eq!(rtsp.port(), DEFAULT_RTSP_PORT);
        assert_eq!(rtsp.get_mrl(""), "rtp{sdp=rtsp://:8554/}");

        let mut udp = UDPDestBox::new();
        udp.set_address("239.255.1.1");
        assert_eq!(udp.get_mrl("ts"), "udp{mux=ts,dst=239.255.1.1:1234}");
        assert_eq!(udp.get_mrl("mp4"), "udp{dst=239.255.1.1:1234}");
    }

    #[test]
    fn srt_rist_rtp_ice_dest_boxes_generate_expected_mrls() {
        let mut srt = SRTDestBox::new(Some("ts"));
        srt.set_address("10.0.0.2");
        srt.set_stream_name("Main Feed");
        assert_eq!(
            srt.get_mrl(""),
            "srt{dst=10.0.0.2:7001,mux=ts,sap,name='Main Feed'}"
        );

        let mut rist = RISTDestBox::new(None);
        rist.set_address("192.168.1.10");
        rist.set_stream_name("uplink");
        assert_eq!(
            rist.get_mrl(""),
            "std{access='rist{cname=uplink}',mux=ts,dst=192.168.1.10:1968}"
        );

        let mut rtp = RTPDestBox::new(Some("ts"));
        rtp.set_address("224.0.0.1");
        assert_eq!(rtp.get_mrl(""), "rtp{dst=224.0.0.1,port=5004,mux=ts}");

        let mut ice = ICEDestBox::new();
        ice.set_address("ice.example.org");
        ice.set_mount_point("radio.ogg");
        ice.set_credentials("source:hackme");
        let wrapped = SoutDestBox::Ice(ice);
        assert_eq!(
            wrapped.get_mrl(""),
            "std{access=shout,mux=ogg,dst=//source:hackme@ice.example.org:8000/radio.ogg}"
        );
    }
}
