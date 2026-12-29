//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/adaptive.cpp`.
//!
//! Copyright © 2015 - VideoLAN and VLC Authors
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published
//! by the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! Upstream provenance: `modules/demux/adaptive/adaptive.cpp` (LGPL-2.1-or-later).

use std::collections::HashMap;

use crate::prelude::*;

/// Module descriptor metadata matching `vlc_module_begin () ... vlc_module_end ()`.
pub const MODULE_SHORTNAME: &str = "Adaptive";
pub const MODULE_DESCRIPTION: &str = "Unified adaptive streaming for DASH/HLS";
pub const MODULE_CAPABILITY: &str = "demux";
pub const MODULE_SCORE: i32 = 12;

/// Option UI strings matching `ADAPT_*_TEXT` / `ADAPT_*_LONGTEXT`.
pub const ADAPT_WIDTH_TEXT: &str = "Maximum device width";
pub const ADAPT_HEIGHT_TEXT: &str = "Maximum device height";

pub const ADAPT_BW_TEXT: &str = "Fixed Bandwidth in KiB/s";
pub const ADAPT_BW_LONGTEXT: &str = "Preferred bandwidth for non adaptive streams";

pub const ADAPT_BUFFER_TEXT: &str = "Live Playback delay (ms)";
pub const ADAPT_BUFFER_LONGTEXT: &str = "Tradeoff between stability and real time";

pub const ADAPT_MAXBUFFER_TEXT: &str = "Max buffering (ms)";

pub const ADAPT_LOGIC_TEXT: &str = "Adaptive Logic";

pub const ADAPT_ACCESS_TEXT: &str = "Use regular HTTP modules";
pub const ADAPT_ACCESS_LONGTEXT: &str = "Connect using HTTP access instead of custom HTTP code";

pub const ADAPT_LOWLATENCY_TEXT: &str = "Low latency";
pub const ADAPT_LOWLATENCY_LONGTEXT: &str = "Overrides low latency parameters";

/// Buffering defaults from `AbstractBufferingLogic` referenced by the module descriptor.
pub const DEFAULT_LIVE_BUFFERING: VlcTick = vlc_tick_from_sec(15);
pub const DEFAULT_MAX_BUFFERING: VlcTick = vlc_tick_from_sec(30);
pub const DEFAULT_LIVE_DELAY_MS: i64 = ms_from_vlc_tick(DEFAULT_LIVE_BUFFERING);
pub const DEFAULT_MAX_BUFFER_MS: i64 = ms_from_vlc_tick(DEFAULT_MAX_BUFFERING);
pub const DEFAULT_BANDWIDTH_KIB: i64 = 250;

/// Probe window sizes from `adaptive.cpp` (`vlc_stream_Peek(..., 2048)`) and
/// `HLSManager::isHTTPLiveStreaming` (`vlc_stream_Peek(..., 8192)`).
pub const PEEK_PROBE_SIZE: usize = 2048;
pub const HLS_PEEK_PROBE_SIZE: usize = 8192;

/// Adaptation logic selection (`AbstractAdaptationLogic::LogicType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum LogicType {
    #[default]
    Default = 0,
    AlwaysBest = 1,
    AlwaysLowest = 2,
    RateBased = 3,
    FixedRate = 4,
    Predictive = 5,
    NearOptimal = 6,
}

/// Ordered list of logic enum variants matching `pi_logics[]`.
pub const LOGIC_TYPES: [LogicType; 7] = [
    LogicType::Default,
    LogicType::Predictive,
    LogicType::NearOptimal,
    LogicType::RateBased,
    LogicType::FixedRate,
    LogicType::AlwaysLowest,
    LogicType::AlwaysBest,
];

/// Ordered list of CLI/config values matching `ppsz_logics_values[]`.
pub const LOGIC_VALUES: [&str; 7] = [
    "",
    "predictive",
    "nearoptimal",
    "rate",
    "fixedrate",
    "lowest",
    "highest",
];

/// Ordered list of display labels matching `ppsz_logics[]`.
pub const LOGIC_LABELS: [&str; 7] = [
    "Default",
    "Predictive",
    "Near Optimal",
    "Bandwidth Adaptive",
    "Fixed Bandwidth",
    "Lowest Bandwidth/Quality",
    "Highest Bandwidth/Quality",
];

/// Low-latency override mode matching `rgi_latency[]` / `ppsz_latency[]`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum LowLatencyMode {
    #[default]
    Auto = -1,
    Force = 1,
    Disable = 0,
}

impl LowLatencyMode {
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            -1 => Some(Self::Auto),
            1 => Some(Self::Force),
            0 => Some(Self::Disable),
            _ => None,
        }
    }
}

pub const LATENCY_VALUES: [i32; 3] = [-1, 1, 0];
pub const LATENCY_LABELS: [&str; 3] = ["Auto", "Force", "Disable"];

/// Module configuration options mirroring `add_string`/`add_integer`/`add_bool` in `adaptive.cpp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdaptiveConfig {
    pub adaptive_logic: String,
    pub max_width: i64,
    pub max_height: i64,
    pub bandwidth_kib: i64,
    pub use_access: bool,
    pub live_delay_ms: i64,
    pub max_buffer_ms: i64,
    pub low_latency: i32,
}

impl Default for AdaptiveConfig {
    fn default() -> Self {
        Self {
            adaptive_logic: String::new(),
            max_width: 0,
            max_height: 0,
            bandwidth_kib: DEFAULT_BANDWIDTH_KIB,
            use_access: false,
            live_delay_ms: DEFAULT_LIVE_DELAY_MS,
            max_buffer_ms: DEFAULT_MAX_BUFFER_MS,
            low_latency: LowLatencyMode::Auto as i32,
        }
    }
}

impl AdaptiveConfig {
    /// Resolves `"adaptive-logic"` against `LOGIC_VALUES` / `LOGIC_TYPES`.
    /// Returns the selected `LogicType` (defaulting to `LogicType::Default`)
    /// and an optional diagnostic message if an unknown string was configured.
    pub fn resolve_logic(&self) -> (LogicType, Option<String>) {
        resolve_logic_type(Some(self.adaptive_logic.as_str()))
    }

    pub fn low_latency_mode(&self) -> Option<LowLatencyMode> {
        LowLatencyMode::from_i32(self.low_latency)
    }
}

/// Static descriptor mirroring the module metadata declared by `vlc_module_begin ()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AdaptiveModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub default_bandwidth_kib: i64,
    pub default_live_delay_ms: i64,
    pub default_max_buffer_ms: i64,
    pub default_low_latency: i32,
}

pub const fn module_descriptor() -> AdaptiveModuleDescriptor {
    AdaptiveModuleDescriptor {
        shortname: MODULE_SHORTNAME,
        description: MODULE_DESCRIPTION,
        capability: MODULE_CAPABILITY,
        score: MODULE_SCORE,
        default_bandwidth_kib: DEFAULT_BANDWIDTH_KIB,
        default_live_delay_ms: DEFAULT_LIVE_DELAY_MS,
        default_max_buffer_ms: DEFAULT_MAX_BUFFER_MS,
        default_low_latency: LowLatencyMode::Auto as i32,
    }
}

/// Parses an `"adaptive-logic"` string value into `LogicType`.
pub fn parse_logic_type(value: &str) -> Option<LogicType> {
    for (idx, &candidate) in LOGIC_VALUES.iter().enumerate() {
        if value == candidate {
            return Some(LOGIC_TYPES[idx]);
        }
    }
    None
}

/// Returns the canonical string value for a `LogicType`.
pub const fn logic_type_value(logic: LogicType) -> &'static str {
    match logic {
        LogicType::Default => "",
        LogicType::Predictive => "predictive",
        LogicType::NearOptimal => "nearoptimal",
        LogicType::RateBased => "rate",
        LogicType::FixedRate => "fixedrate",
        LogicType::AlwaysLowest => "lowest",
        LogicType::AlwaysBest => "highest",
    }
}

/// Resolves an optional `"adaptive-logic"` string exactly like `Open()`:
/// falls back to `LogicType::Default` and returns an error log string if unknown.
pub fn resolve_logic_type(value: Option<&str>) -> (LogicType, Option<String>) {
    match value {
        None => (LogicType::Default, None),
        Some(raw) => match parse_logic_type(raw) {
            Some(logic) => (logic, None),
            None => (
                LogicType::Default,
                Some(format!("Unknown adaptive-logic value '{raw}'")),
            ),
        },
    }
}

/// Adaptive streaming protocol dispatched by `adaptive.cpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AdaptiveProtocol {
    Dash,
    Smooth,
    Hls,
}

/// Log severity level recorded by `DemuxInstance`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LogLevel {
    Debug,
    Error,
}

/// Demux execution outcome returned by `PlaylistManager::demux`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DemuxStatus {
    Success,
    Eof,
}

/// Control queries forwarded to `PlaylistManager::control`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum DemuxControl {
    GetMeta,
    GetTime,
    SetTime(VlcTick),
    GetLength,
    CanSeek,
    CanPause,
    SetPauseState(bool),
}

/// Input stream abstraction matching the fields of `demux_t` / `stream_t` read in `adaptive.cpp`.
pub trait AdaptiveStream {
    fn url(&self) -> Option<&str>;
    fn location(&self) -> &str;
    fn content_type(&self) -> Option<&str>;
    fn peek(&self, max_len: usize) -> &[u8];
    fn read_all(&self) -> VlcResult<&[u8]>;
    fn is_preparsing(&self) -> bool;
}

/// In-memory `AdaptiveStream` implementation for testing and pure-Rust demuxing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryAdaptiveStream {
    pub url: Option<String>,
    pub location: String,
    pub content_type: Option<String>,
    pub data: Vec<u8>,
    pub preparsing: bool,
}

impl MemoryAdaptiveStream {
    pub fn new(url: impl Into<String>, data: Vec<u8>) -> Self {
        let url_str = url.into();
        Self {
            location: url_str.clone(),
            url: Some(url_str),
            content_type: None,
            data,
            preparsing: false,
        }
    }

    pub fn with_content_type(mut self, mime: impl Into<String>) -> Self {
        self.content_type = Some(mime.into());
        self
    }

    pub fn with_preparsing(mut self, preparsing: bool) -> Self {
        self.preparsing = preparsing;
        self
    }
}

impl AdaptiveStream for MemoryAdaptiveStream {
    fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    fn location(&self) -> &str {
        &self.location
    }

    fn content_type(&self) -> Option<&str> {
        self.content_type.as_deref()
    }

    fn peek(&self, max_len: usize) -> &[u8] {
        let len = self.data.len().min(max_len);
        &self.data[..len]
    }

    fn read_all(&self) -> VlcResult<&[u8]> {
        Ok(&self.data)
    }

    fn is_preparsing(&self) -> bool {
        self.preparsing
    }
}

/// Parsed root element from an XML playlist/manifest stream (`DOMParser::getRootNode`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlRootElement {
    pub name: String,
    pub namespace: Option<String>,
}

/// Known MPEG-DASH MPD XML namespaces (`DASHManager::isDASH`).
pub const DASH_NAMESPACES: [&str; 4] = [
    "urn:mpeg:dash:schema:mpd:2011",
    "urn:mpeg:DASH:schema:MPD:2011",
    "urn:mpeg:schema:dash:mpd:2011",
    "urn:mpeg:mpegB:schema:DASH:MPD:DIS2011",
];

pub const DASH_MIME_TYPE: &str = "application/dash+xml";
pub const SMOOTH_MIME_TYPE: &str = "application/vnd.ms-sstr+xml";

/// Matches `DASHManager::mimeMatched`.
pub fn is_dash_mime(mime: &str) -> bool {
    mime == DASH_MIME_TYPE
}

/// Matches `SmoothManager::mimeMatched`.
pub fn is_smooth_mime(mime: &str) -> bool {
    mime == SMOOTH_MIME_TYPE
}

/// Matches `DASHManager::isDASH`.
pub fn is_dash_root(root: &XmlRootElement) -> bool {
    if root.name != "MPD" {
        return false;
    }
    match root.namespace.as_deref() {
        Some(ns) => DASH_NAMESPACES.contains(&ns),
        None => false,
    }
}

/// Matches `SmoothManager::isSmoothStreaming`.
pub fn is_smooth_root(root: &XmlRootElement) -> bool {
    root.name == "SmoothStreamingMedia"
}

/// Matches `HLSManager::isHTTPLiveStreaming`:
/// checks `#EXTM3U` header and scans up to 8192 bytes for an `#EXT-X-` tag.
pub fn is_http_live_streaming(data: &[u8]) -> bool {
    const EXTS: [&[u8]; 9] = [
        b"TARGETDURATION",
        b"MEDIA-SEQUENCE",
        b"KEY",
        b"ALLOW-CACHE",
        b"ENDLIST",
        b"STREAM-INF",
        b"MEDIA",
        b"DISCONTINUITY",
        b"VERSION",
    ];

    let peek = &data[..data.len().min(HLS_PEEK_PROBE_SIZE)];
    if peek.len() < 7 || &peek[..7] != b"#EXTM3U" {
        return false;
    }

    let mut i = 7usize;
    while i < peek.len() {
        if peek[i] == b'#' {
            i += 1;
            if peek.len().saturating_sub(i) >= 6 && &peek[i..i + 6] == b"EXT-X-" {
                i += 6;
                let rest = &peek[i..];
                for ext in EXTS {
                    if rest.len() >= ext.len() && &rest[..ext.len()] == ext {
                        return true;
                    }
                }
            }
        } else {
            i += 1;
        }
    }

    false
}

/// Extracts the XML root element tag name and active XML namespace from UTF-8/ASCII bytes.
pub fn parse_xml_root_element(bytes: &[u8]) -> Option<XmlRootElement> {
    let mut input = std::str::from_utf8(bytes).ok()?;
    if let Some(stripped) = input.strip_prefix('\u{feff}') {
        input = stripped;
    }

    loop {
        input = input.trim_start();
        if let Some(rest) = input.strip_prefix("<?") {
            let end = rest.find("?>")?;
            input = &rest[end + 2..];
        } else if let Some(rest) = input.strip_prefix("<!--") {
            let end = rest.find("-->")?;
            input = &rest[end + 3..];
        } else if let Some(rest) = input.strip_prefix("<!") {
            let end = skip_doctype_or_decl(rest)?;
            input = &rest[end..];
        } else {
            break;
        }
    }

    let rest = input.strip_prefix('<')?;
    if rest.is_empty() || rest.starts_with('/') {
        return None;
    }

    let tag_end = find_tag_end(rest)?;
    let tag_body = &rest[..tag_end];
    let tag_body = tag_body.strip_suffix('/').unwrap_or(tag_body).trim();
    if tag_body.is_empty() {
        return None;
    }

    let name_end = tag_body
        .find(|c: char| c.is_ascii_whitespace())
        .unwrap_or(tag_body.len());
    let raw_name = &tag_body[..name_end];
    if raw_name.is_empty() {
        return None;
    }

    let (prefix, local_name) = match raw_name.split_once(':') {
        Some((p, l)) if !p.is_empty() && !l.is_empty() => (Some(p), l),
        Some(_) => return None,
        None => (None, raw_name),
    };

    let attrs = &tag_body[name_end..];
    let namespace = extract_xmlns_for_prefix(attrs, prefix);

    Some(XmlRootElement {
        name: local_name.to_string(),
        namespace,
    })
}

fn skip_doctype_or_decl(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    let mut bracket_depth = 0usize;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
        } else {
            match b {
                b'"' | b'\'' => quote = Some(b),
                b'[' => bracket_depth += 1,
                b']' => bracket_depth = bracket_depth.saturating_sub(1),
                b'>' if bracket_depth == 0 => return Some(i + 1),
                _ => {}
            }
        }
        i += 1;
    }
    None
}

fn find_tag_end(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
        } else {
            match b {
                b'"' | b'\'' => quote = Some(b),
                b'>' => return Some(i),
                _ => {}
            }
        }
        i += 1;
    }
    None
}

fn extract_xmlns_for_prefix(attrs: &str, prefix: Option<&str>) -> Option<String> {
    let target_attr = match prefix {
        Some(p) => format!("xmlns:{p}"),
        None => "xmlns".to_string(),
    };

    let bytes = attrs.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let name_start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'=' {
            i += 1;
        }
        let attr_name = &attrs[name_start..i];
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            i += 1;
            continue;
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let quote = bytes[i];
        if quote != b'"' && quote != b'\'' {
            while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            continue;
        }
        i += 1;
        let val_start = i;
        while i < bytes.len() && bytes[i] != quote {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let attr_val = &attrs[val_start..i];
        i += 1;
        if attr_name == target_attr {
            return Some(attr_val.to_string());
        }
    }
    None
}

/// Abstract playlist manager interface mirroring `PlaylistManager` in `adaptive.cpp`.
pub trait PlaylistManager {
    fn protocol(&self) -> AdaptiveProtocol;
    fn logic(&self) -> LogicType;
    fn playlist_url(&self) -> &str;
    fn init(&mut self, preparsing: bool) -> bool;
    fn demux(&mut self) -> VlcResult<DemuxStatus>;
    fn control(&mut self, query: DemuxControl) -> VlcResult<VlcValue>;
    fn stop(&mut self);
    fn is_initialized(&self) -> bool;
    fn is_stopped(&self) -> bool;
}

/// Built-in `PlaylistManager` produced by `DefaultAdaptiveFactory`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManagedPlaylist {
    pub protocol: AdaptiveProtocol,
    pub playlist_url: String,
    pub logic: LogicType,
    pub preparsing: bool,
    pub initialized: bool,
    pub stopped: bool,
    pub payload_len: usize,
    pub root_tag: Option<String>,
    pub paused: bool,
    pub current_time: VlcTick,
    pub meta: VlcMeta,
}

impl ManagedPlaylist {
    pub fn new(
        protocol: AdaptiveProtocol,
        playlist_url: impl Into<String>,
        logic: LogicType,
        payload_len: usize,
        root_tag: Option<String>,
    ) -> Self {
        Self {
            protocol,
            playlist_url: playlist_url.into(),
            logic,
            preparsing: false,
            initialized: false,
            stopped: false,
            payload_len,
            root_tag,
            paused: false,
            current_time: VLC_TICK_0,
            meta: VlcMeta::new(),
        }
    }
}

impl PlaylistManager for ManagedPlaylist {
    fn protocol(&self) -> AdaptiveProtocol {
        self.protocol
    }

    fn logic(&self) -> LogicType {
        self.logic
    }

    fn playlist_url(&self) -> &str {
        &self.playlist_url
    }

    fn init(&mut self, preparsing: bool) -> bool {
        self.preparsing = preparsing;
        self.initialized = !self.playlist_url.is_empty() && self.payload_len > 0;
        self.initialized
    }

    fn demux(&mut self) -> VlcResult<DemuxStatus> {
        if !self.initialized {
            return Err(VlcError::Generic("playlist manager not initialized".into()));
        }
        if self.stopped {
            return Ok(DemuxStatus::Eof);
        }
        Ok(DemuxStatus::Success)
    }

    fn control(&mut self, query: DemuxControl) -> VlcResult<VlcValue> {
        match query {
            DemuxControl::GetMeta => Ok(VlcValue::Void),
            DemuxControl::GetTime => Ok(VlcValue::Int(self.current_time)),
            DemuxControl::SetTime(t) => {
                self.current_time = t.max(VLC_TICK_0);
                Ok(VlcValue::Void)
            }
            DemuxControl::GetLength => Ok(VlcValue::Int(0)),
            DemuxControl::CanSeek => Ok(VlcValue::Bool(true)),
            DemuxControl::CanPause => Ok(VlcValue::Bool(true)),
            DemuxControl::SetPauseState(paused) => {
                self.paused = paused;
                Ok(VlcValue::Void)
            }
        }
    }

    fn stop(&mut self) {
        self.stopped = true;
    }

    fn is_initialized(&self) -> bool {
        self.initialized
    }

    fn is_stopped(&self) -> bool {
        self.stopped
    }
}

/// Factory trait corresponding to `HandleDash`, `HandleSmooth`, and `HandleHLS` in `adaptive.cpp`.
pub trait AdaptiveDemuxFactory {
    fn handle_dash(
        &self,
        stream: &dyn AdaptiveStream,
        root: &XmlRootElement,
        playlist_url: &str,
        logic: LogicType,
    ) -> Result<Box<dyn PlaylistManager>, String>;

    fn handle_smooth(
        &self,
        stream: &dyn AdaptiveStream,
        root: &XmlRootElement,
        playlist_url: &str,
        logic: LogicType,
    ) -> Result<Box<dyn PlaylistManager>, String>;

    fn handle_hls(
        &self,
        stream: &dyn AdaptiveStream,
        playlist_url: &str,
        logic: LogicType,
    ) -> Result<Box<dyn PlaylistManager>, String>;
}

/// Default pure-Rust factory implementing `HandleDash`, `HandleSmooth`, and `HandleHLS`.
#[derive(Debug, Default, Copy, Clone)]
pub struct DefaultAdaptiveFactory;

impl AdaptiveDemuxFactory for DefaultAdaptiveFactory {
    fn handle_dash(
        &self,
        stream: &dyn AdaptiveStream,
        root: &XmlRootElement,
        playlist_url: &str,
        logic: LogicType,
    ) -> Result<Box<dyn PlaylistManager>, String> {
        let bytes = stream
            .read_all()
            .map_err(|_| "Cannot parse MPD".to_string())?;
        let full_root =
            parse_xml_root_element(bytes).ok_or_else(|| "Cannot parse MPD".to_string())?;
        let candidate = if full_root.name.is_empty() {
            root
        } else {
            &full_root
        };
        if !is_dash_root(candidate) {
            return Err("Cannot create/unknown MPD for profile".to_string());
        }
        Ok(Box::new(ManagedPlaylist::new(
            AdaptiveProtocol::Dash,
            playlist_url,
            logic,
            bytes.len(),
            Some(candidate.name.clone()),
        )))
    }

    fn handle_smooth(
        &self,
        stream: &dyn AdaptiveStream,
        root: &XmlRootElement,
        playlist_url: &str,
        logic: LogicType,
    ) -> Result<Box<dyn PlaylistManager>, String> {
        let bytes = stream
            .read_all()
            .map_err(|_| "Cannot parse Manifest".to_string())?;
        let full_root =
            parse_xml_root_element(bytes).ok_or_else(|| "Cannot parse Manifest".to_string())?;
        let candidate = if full_root.name.is_empty() {
            root
        } else {
            &full_root
        };
        if !is_smooth_root(candidate) {
            return Err("Cannot create Manifest".to_string());
        }
        Ok(Box::new(ManagedPlaylist::new(
            AdaptiveProtocol::Smooth,
            playlist_url,
            logic,
            bytes.len(),
            Some(candidate.name.clone()),
        )))
    }

    fn handle_hls(
        &self,
        stream: &dyn AdaptiveStream,
        playlist_url: &str,
        logic: LogicType,
    ) -> Result<Box<dyn PlaylistManager>, String> {
        let bytes = stream
            .read_all()
            .map_err(|_| "Could not parse playlist".to_string())?;
        if !is_http_live_streaming(bytes) {
            return Err("Could not parse playlist".to_string());
        }
        Ok(Box::new(ManagedPlaylist::new(
            AdaptiveProtocol::Hls,
            playlist_url,
            logic,
            bytes.len(),
            None,
        )))
    }
}

/// Live opened demux instance mirroring `demux_t` after `Open()` succeeds.
pub struct DemuxInstance {
    pub manager: Option<Box<dyn PlaylistManager>>,
    pub vars: HashMap<String, VlcValue>,
    pub logs: Vec<(LogLevel, String)>,
}

impl DemuxInstance {
    pub fn protocol(&self) -> Option<AdaptiveProtocol> {
        self.manager.as_ref().map(|m| m.protocol())
    }

    pub fn demux(&mut self) -> VlcResult<DemuxStatus> {
        match self.manager.as_mut() {
            Some(m) => m.demux(),
            None => Err(VlcError::Generic("demux manager closed".into())),
        }
    }

    pub fn control(&mut self, query: DemuxControl) -> VlcResult<VlcValue> {
        match self.manager.as_mut() {
            Some(m) => m.control(query),
            None => Err(VlcError::Generic("demux manager closed".into())),
        }
    }
}

/// Ports `HandleDash` from `adaptive.cpp`.
pub fn handle_dash(
    stream: &dyn AdaptiveStream,
    root: &XmlRootElement,
    playlist_url: &str,
    logic: LogicType,
    factory: &dyn AdaptiveDemuxFactory,
) -> Result<Box<dyn PlaylistManager>, String> {
    factory.handle_dash(stream, root, playlist_url, logic)
}

/// Ports `HandleSmooth` from `adaptive.cpp`.
pub fn handle_smooth(
    stream: &dyn AdaptiveStream,
    root: &XmlRootElement,
    playlist_url: &str,
    logic: LogicType,
    factory: &dyn AdaptiveDemuxFactory,
) -> Result<Box<dyn PlaylistManager>, String> {
    factory.handle_smooth(stream, root, playlist_url, logic)
}

/// Ports `HandleHLS` from `adaptive.cpp`.
pub fn handle_hls(
    stream: &dyn AdaptiveStream,
    playlist_url: &str,
    logic: LogicType,
    factory: &dyn AdaptiveDemuxFactory,
) -> Result<Box<dyn PlaylistManager>, String> {
    factory.handle_hls(stream, playlist_url, logic)
}

/// Ports `Open(vlc_object_t *)` from `adaptive.cpp`.
pub fn open(
    stream: &dyn AdaptiveStream,
    config: &AdaptiveConfig,
    factory: &dyn AdaptiveDemuxFactory,
) -> VlcResult<DemuxInstance> {
    let playlist_url = match stream.url() {
        Some(url) => url.to_string(),
        None => return Err(VlcError::Generic("missing stream URL".into())),
    };

    let mime_type = stream.content_type().unwrap_or("");
    let mut logs = Vec::new();

    let (logic, logic_err) = config.resolve_logic();
    if let Some(err_msg) = logic_err {
        logs.push((LogLevel::Error, err_msg));
    }

    let dash_mime = is_dash_mime(mime_type);
    let smooth_mime = is_smooth_mime(mime_type);

    let manager_res: Option<Result<Box<dyn PlaylistManager>, String>> =
        if !dash_mime && !smooth_mime && is_http_live_streaming(stream.peek(HLS_PEEK_PROBE_SIZE)) {
            Some(handle_hls(stream, &playlist_url, logic, factory))
        } else if dash_mime {
            let root = stream
                .read_all()
                .ok()
                .and_then(parse_xml_root_element)
                .unwrap_or(XmlRootElement {
                    name: String::new(),
                    namespace: None,
                });
            Some(handle_dash(stream, &root, &playlist_url, logic, factory))
        } else if smooth_mime {
            let root = stream
                .read_all()
                .ok()
                .and_then(parse_xml_root_element)
                .unwrap_or(XmlRootElement {
                    name: String::new(),
                    namespace: None,
                });
            Some(handle_smooth(stream, &root, &playlist_url, logic, factory))
        } else {
            let peek = stream.peek(PEEK_PROBE_SIZE);
            if let Some(root) = (!peek.is_empty()).then(|| parse_xml_root_element(peek)).flatten() {
                if is_dash_root(&root) {
                    Some(handle_dash(stream, &root, &playlist_url, logic, factory))
                } else if is_smooth_root(&root) {
                    Some(handle_smooth(stream, &root, &playlist_url, logic, factory))
                } else {
                    None
                }
            } else {
                None
            }
        };

    let mut manager = match manager_res {
        Some(Ok(m)) => m,
        Some(Err(msg)) => {
            logs.push((LogLevel::Error, msg.clone()));
            return Err(VlcError::Generic(msg));
        }
        None => return Err(VlcError::Generic("unrecognized adaptive stream".into())),
    };

    if !manager.init(stream.is_preparsing()) {
        return Err(VlcError::Generic("playlist manager init failed".into()));
    }

    let mut vars = HashMap::new();
    // Matches: var_Create(p_demux, "lua", VLC_VAR_BOOL); var_SetBool(p_demux, "lua", false);
    vars.insert("lua".to_string(), VlcValue::Bool(false));

    logs.push((
        LogLevel::Debug,
        format!("opening playlist file ({})", stream.location()),
    ));

    Ok(DemuxInstance {
        manager: Some(manager),
        vars,
        logs,
    })
}

/// Ports `Close(vlc_object_t *)` from `adaptive.cpp`.
pub fn close(demux: &mut DemuxInstance) {
    if let Some(mut manager) = demux.manager.take() {
        manager.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_descriptor_and_tables_match_upstream() {
        assert_eq!(LOGIC_TYPES.len(), LOGIC_VALUES.len());
        assert_eq!(LOGIC_TYPES.len(), LOGIC_LABELS.len());
        assert_eq!(LATENCY_VALUES.len(), LATENCY_LABELS.len());

        let desc = module_descriptor();
        assert_eq!(desc.shortname, "Adaptive");
        assert_eq!(desc.capability, "demux");
        assert_eq!(desc.score, 12);
        assert_eq!(desc.default_bandwidth_kib, 250);
        assert_eq!(desc.default_live_delay_ms, 15_000);
        assert_eq!(desc.default_max_buffer_ms, 30_000);
        assert_eq!(desc.default_low_latency, -1);

        let cfg = AdaptiveConfig::default();
        assert_eq!(cfg.low_latency_mode(), Some(LowLatencyMode::Auto));
        assert_eq!(cfg.resolve_logic(), (LogicType::Default, None));
    }

    #[test]
    fn resolve_logic_type_matches_known_and_warns_on_unknown() {
        assert_eq!(parse_logic_type(""), Some(LogicType::Default));
        assert_eq!(parse_logic_type("predictive"), Some(LogicType::Predictive));
        assert_eq!(parse_logic_type("nearoptimal"), Some(LogicType::NearOptimal));
        assert_eq!(parse_logic_type("rate"), Some(LogicType::RateBased));
        assert_eq!(parse_logic_type("fixedrate"), Some(LogicType::FixedRate));
        assert_eq!(parse_logic_type("lowest"), Some(LogicType::AlwaysLowest));
        assert_eq!(parse_logic_type("highest"), Some(LogicType::AlwaysBest));
        assert_eq!(parse_logic_type("bogus"), None);

        let (logic, err) = resolve_logic_type(Some("bogus"));
        assert_eq!(logic, LogicType::Default);
        assert_eq!(err.as_deref(), Some("Unknown adaptive-logic value 'bogus'"));
    }

    #[test]
    fn open_and_close_dispatches_dash_via_xml_probe() {
        let mpd = br#"<?xml version="1.0" encoding="utf-8"?>
<!-- DASH MPD -->
<MPD xmlns="urn:mpeg:dash:schema:mpd:2011" type="static">
  <Period id="1"/>
</MPD>"#;
        let stream = MemoryAdaptiveStream::new("https://example.org/manifest.mpd", mpd.to_vec());
        let mut cfg = AdaptiveConfig::default();
        cfg.adaptive_logic = "rate".to_string();

        let mut demux = open(&stream, &cfg, &DefaultAdaptiveFactory).expect("DASH should open");
        assert_eq!(demux.protocol(), Some(AdaptiveProtocol::Dash));
        assert_eq!(demux.vars.get("lua"), Some(&VlcValue::Bool(false)));
        assert_eq!(
            demux.manager.as_ref().map(|m| m.logic()),
            Some(LogicType::RateBased)
        );
        assert_eq!(demux.demux(), Ok(DemuxStatus::Success));

        close(&mut demux);
        assert!(demux.manager.is_none());
    }

    #[test]
    fn open_dispatches_smooth_and_hls_and_rejects_missing_url() {
        let smooth_xml = br#"<SmoothStreamingMedia MajorVersion="2" MinorVersion="1"/>"#;
        let smooth_stream =
            MemoryAdaptiveStream::new("https://example.org/Manifest", smooth_xml.to_vec())
                .with_content_type(SMOOTH_MIME_TYPE);
        let smooth_demux =
            open(&smooth_stream, &AdaptiveConfig::default(), &DefaultAdaptiveFactory)
                .expect("Smooth should open");
        assert_eq!(smooth_demux.protocol(), Some(AdaptiveProtocol::Smooth));

        let hls_m3u8 = b"#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:6\n";
        let hls_stream =
            MemoryAdaptiveStream::new("https://example.org/master.m3u8", hls_m3u8.to_vec());
        let hls_demux = open(&hls_stream, &AdaptiveConfig::default(), &DefaultAdaptiveFactory)
            .expect("HLS should open");
        assert_eq!(hls_demux.protocol(), Some(AdaptiveProtocol::Hls));

        let mut missing_url = MemoryAdaptiveStream::new("", hls_m3u8.to_vec());
        missing_url.url = None;
        let err = open(&missing_url, &AdaptiveConfig::default(), &DefaultAdaptiveFactory)
            .err()
            .expect("missing URL must fail");
        assert!(matches!(err, VlcError::Generic(_)));
    }
}
