//! Pure-Rust port of `videolan/vlc` `modules/stream_out/es.c` (Elementary stream output module).
//!
//! Upstream provenance:
//! - Source: `modules/stream_out/es.c`
//! - Copyright (C) 2003-2004 VLC authors and VideoLAN
//! - Author: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;
use std::fmt;
use std::fmt::Write as _;

use crate::prelude::*;

/// Configuration option prefix (`SOUT_CFG_PREFIX`).
pub const SOUT_CFG_PREFIX: &str = "sout-es-";

/// Default destination URL template when `dst` is empty (`"stream-%n-%c.%m"`).
pub const DEFAULT_URL_FORMAT: &str = "stream-%n-%c.%m";

/// Module capability name (`set_capability("sout output", 50)`).
pub const MODULE_CAPABILITY: &str = "sout output";

/// Module capability priority score.
pub const MODULE_SCORE: i32 = 50;

/// Module short name (`set_shortname("ES")`).
pub const MODULE_SHORTNAME: &str = "ES";

/// Module description (`set_description("Elementary stream output")`).
pub const MODULE_DESCRIPTION: &str = "Elementary stream output";

/// Module shortcut (`add_shortcut("es")`).
pub const MODULE_SHORTCUT: &str = "es";

/// Module subcategory (`SUBCAT_SOUT_STREAM`).
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_SOUT_STREAM";

/// All supported option names (`ppsz_sout_options`).
pub const SOUT_OPTIONS: &[&str] = &[
    "access",
    "access-audio",
    "access-video",
    "mux",
    "mux-audio",
    "mux-video",
    "dst",
    "dst-audio",
    "dst-video",
];

pub const ACCESS_TEXT: &str = "Output access method";
pub const ACCESS_LONGTEXT: &str = "This is the default output access method that will be used.";

pub const ACCESSA_TEXT: &str = "Audio output access method";
pub const ACCESSA_LONGTEXT: &str = "This is the output access method that will be used for audio.";

pub const ACCESSV_TEXT: &str = "Video output access method";
pub const ACCESSV_LONGTEXT: &str = "This is the output access method that will be used for video.";

pub const MUX_TEXT: &str = "Output muxer";
pub const MUX_LONGTEXT: &str = "This is the default muxer method that will be used.";

pub const MUXA_TEXT: &str = "Audio output muxer";
pub const MUXA_LONGTEXT: &str = "This is the muxer that will be used for audio.";

pub const MUXV_TEXT: &str = "Video output muxer";
pub const MUXV_LONGTEXT: &str = "This is the muxer that will be used for video.";

pub const DEST_TEXT: &str = "Output URL";
pub const DEST_LONGTEXT: &str = "This is the default output URI.";

pub const DESTA_TEXT: &str = "Audio output URL";
pub const DESTA_LONGTEXT: &str = "This is the output URI that will be used for audio.";

pub const DESTV_TEXT: &str = "Video output URL";
pub const DESTV_LONGTEXT: &str = "This is the output URI that will be used for video.";

/// Option descriptor metadata mirroring the `vlc_module_begin()` declarations.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SoutEsOptionDesc {
    pub section: &'static str,
    pub key: &'static str,
    pub text: &'static str,
    pub longtext: &'static str,
    pub default_value: &'static str,
}

/// Complete list of module options declared in `modules/stream_out/es.c`.
pub const MODULE_OPTIONS: &[SoutEsOptionDesc] = &[
    SoutEsOptionDesc {
        section: "Generic",
        key: "sout-es-access",
        text: ACCESS_TEXT,
        longtext: ACCESS_LONGTEXT,
        default_value: "",
    },
    SoutEsOptionDesc {
        section: "Generic",
        key: "sout-es-mux",
        text: MUX_TEXT,
        longtext: MUX_LONGTEXT,
        default_value: "",
    },
    SoutEsOptionDesc {
        section: "Generic",
        key: "sout-es-dst",
        text: DEST_TEXT,
        longtext: DEST_LONGTEXT,
        default_value: "",
    },
    SoutEsOptionDesc {
        section: "Audio",
        key: "sout-es-access-audio",
        text: ACCESSA_TEXT,
        longtext: ACCESSA_LONGTEXT,
        default_value: "",
    },
    SoutEsOptionDesc {
        section: "Audio",
        key: "sout-es-mux-audio",
        text: MUXA_TEXT,
        longtext: MUXA_LONGTEXT,
        default_value: "",
    },
    SoutEsOptionDesc {
        section: "Audio",
        key: "sout-es-dst-audio",
        text: DESTA_TEXT,
        longtext: DESTA_LONGTEXT,
        default_value: "",
    },
    SoutEsOptionDesc {
        section: "Video",
        key: "sout-es-access-video",
        text: ACCESSV_TEXT,
        longtext: ACCESSV_LONGTEXT,
        default_value: "",
    },
    SoutEsOptionDesc {
        section: "Video",
        key: "sout-es-mux-video",
        text: MUXV_TEXT,
        longtext: MUXV_LONGTEXT,
        default_value: "",
    },
    SoutEsOptionDesc {
        section: "Video",
        key: "sout-es-dst-video",
        text: DESTV_TEXT,
        longtext: DESTV_LONGTEXT,
        default_value: "",
    },
];

/// Elementary stream format descriptor (`es_format_t` subset used by `sout-es`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub id: i32,
    pub bitrate: u32,
    pub extra: Vec<u8>,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            cat: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            original_fourcc: VlcFourcc::default(),
            id: -1,
            bitrate: 0,
            extra: Vec::new(),
        }
    }
}

impl EsFormat {
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            original_fourcc: codec,
            ..Self::default()
        }
    }
}

/// Opaque handle for an elementary stream registered with a muxer (`sout_input_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct SoutInputId(pub u64);

/// Opaque handle for an active stream entry in `SoutEsStream` (`void *id`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct SoutStreamId(pub u64);

/// Diagnostic severity level emitted during `Add` / `Open`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Error,
}

/// Access output sink interface (`sout_access_out_t`).
pub trait SoutAccessOut {
    fn access_name(&self) -> &str;
    fn url(&self) -> &str;
    fn can_control_pace(&self) -> bool;
    fn write(&mut self, data: &[u8]) -> VlcResult<usize>;
}

/// Muxer instance interface (`sout_mux_t`) owning an `SoutAccessOut`.
pub trait SoutMux {
    fn mux_name(&self) -> &str;
    fn add_stream(&mut self, fmt: &EsFormat) -> VlcResult<SoutInputId>;
    fn delete_stream(&mut self, input: SoutInputId) -> VlcResult<()>;
    fn send_buffer(&mut self, input: SoutInputId, frame: VlcFrame) -> VlcResult<()>;
    fn access_out(&self) -> &dyn SoutAccessOut;
    fn access_out_mut(&mut self) -> &mut dyn SoutAccessOut;
}

/// Factory/host interface backing `sout_AccessOutNew`, `sout_MuxNew`, logging, and dialog errors.
pub trait SoutEsBackend {
    fn access_out_new(&mut self, access: &str, dst: &str) -> VlcResult<Box<dyn SoutAccessOut>>;
    fn mux_new(&mut self, access: Box<dyn SoutAccessOut>, mux: &str) -> VlcResult<Box<dyn SoutMux>>;

    fn log(&mut self, _level: LogLevel, _message: &str) {}
    fn dialog_error(&mut self, _title: &str, _message: &str) {}
}

/// Stream output instance state (`sout_stream_sys_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SoutStreamSys {
    pub i_count_audio: i32,
    pub i_count_video: i32,
    pub i_count: i32,
    pub count_sync: u32,

    pub mux: String,
    pub mux_audio: String,
    pub mux_video: String,

    pub access: String,
    pub access_audio: String,
    pub access_video: String,

    pub dst: String,
    pub dst_audio: String,
    pub dst_video: String,
}

impl SoutStreamSys {
    /// Constructs `SoutStreamSys` from a VLC variable map (mirroring `var_GetString` in `Open`).
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> Self {
        let get = |opt: &str| -> String {
            let prefixed = format!("{SOUT_CFG_PREFIX}{opt}");
            match vars.get(&prefixed).or_else(|| vars.get(opt)) {
                Some(VlcValue::String(s)) => s.clone(),
                _ => String::new(),
            }
        };

        Self {
            i_count_audio: 0,
            i_count_video: 0,
            i_count: 0,
            count_sync: 0,
            access: get("access"),
            access_audio: get("access-audio"),
            access_video: get("access-video"),
            mux: get("mux"),
            mux_audio: get("mux-audio"),
            mux_video: get("mux-video"),
            dst: get("dst"),
            dst_audio: get("dst-audio"),
            dst_video: get("dst-video"),
        }
    }

    /// Parses a VLC sout option chain string (mirroring `config_ChainParse` in `Open`),
    /// e.g. `access=file,mux=ts,dst="out-%n-%c.%m"`.
    pub fn from_chain(chain: &str) -> Self {
        let mut vars = HashMap::new();
        for (raw_key, val) in parse_chain_pairs(chain) {
            let key = raw_key.strip_prefix(SOUT_CFG_PREFIX).unwrap_or(&raw_key);
            if SOUT_OPTIONS.contains(&key) {
                vars.insert(format!("{SOUT_CFG_PREFIX}{key}"), VlcValue::String(val));
            }
        }
        Self::from_vars(&vars)
    }

    /// Resolves `(access, mux, dst)` for an incoming elementary stream without mutating counters.
    pub fn resolve_route(&self, cat: EsCategory, codec: VlcFourcc) -> ResolvedEsRoute {
        let access = match cat {
            EsCategory::Audio if !self.access_audio.is_empty() => self.access_audio.as_str(),
            EsCategory::Video if !self.access_video.is_empty() => self.access_video.as_str(),
            _ => self.access.as_str(),
        };

        let mux = match cat {
            EsCategory::Audio if !self.mux_audio.is_empty() => self.mux_audio.as_str(),
            EsCategory::Video if !self.mux_video.is_empty() => self.mux_video.as_str(),
            _ => self.mux.as_str(),
        };

        let dst = match cat {
            EsCategory::Audio if !self.dst_audio.is_empty() => {
                es_print_url(Some(&self.dst_audio), codec, self.i_count_audio, access, mux)
            }
            EsCategory::Video if !self.dst_video.is_empty() => {
                es_print_url(Some(&self.dst_video), codec, self.i_count_video, access, mux)
            }
            _ => {
                let count = match cat {
                    EsCategory::Video => self.i_count_video,
                    EsCategory::Audio => self.i_count_audio,
                    _ => self.i_count,
                };
                es_print_url(Some(&self.dst), codec, count, access, mux)
            }
        };

        ResolvedEsRoute {
            access: access.to_string(),
            mux: mux.to_string(),
            dst,
        }
    }
}

/// Resolved output target for a single elementary stream.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ResolvedEsRoute {
    pub access: String,
    pub mux: String,
    pub dst: String,
}

/// Per-ES stream state (`sout_stream_id_sys_t`).
struct SoutStreamIdSys {
    input: SoutInputId,
    mux: Box<dyn SoutMux>,
    synchronous: bool,
}

impl fmt::Debug for SoutStreamIdSys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SoutStreamIdSys")
            .field("input", &self.input)
            .field("mux_name", &self.mux.mux_name())
            .field("access_name", &self.mux.access_out().access_name())
            .field("url", &self.mux.access_out().url())
            .field("synchronous", &self.synchronous)
            .finish()
    }
}

/// Safe pure-Rust implementation of the VLC `es` stream-output module (`sout_stream_t`).
pub struct SoutEsStream<B: SoutEsBackend> {
    sys: SoutStreamSys,
    backend: B,
    streams: HashMap<u64, SoutStreamIdSys>,
    next_stream_id: u64,
}

impl<B: SoutEsBackend> SoutEsStream<B> {
    /// Opens a new `es` stream output from an explicit variable map (`Open`).
    pub fn open_with_vars(vars: &HashMap<String, VlcValue>, backend: B) -> Self {
        Self {
            sys: SoutStreamSys::from_vars(vars),
            backend,
            streams: HashMap::new(),
            next_stream_id: 1,
        }
    }

    /// Opens a new `es` stream output from an option chain string (`Open` + `config_ChainParse`).
    pub fn open(chain: &str, backend: B) -> Self {
        Self {
            sys: SoutStreamSys::from_chain(chain),
            backend,
            streams: HashMap::new(),
            next_stream_id: 1,
        }
    }

    /// Returns an immutable view of `sout_stream_sys_t`.
    pub fn sys(&self) -> &SoutStreamSys {
        &self.sys
    }

    /// Returns an immutable reference to the backend.
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Returns a mutable reference to the backend.
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Returns the number of currently active elementary streams.
    pub fn active_stream_count(&self) -> usize {
        self.streams.len()
    }

    /// Returns a reference to the underlying muxer for an active stream ID.
    pub fn stream_mux(&self, id: SoutStreamId) -> Option<&dyn SoutMux> {
        self.streams.get(&id.0).map(|entry| entry.mux.as_ref())
    }

    /// Returns whether an active stream is synchronous (`!sout_AccessOutCanControlPace`).
    pub fn is_stream_synchronous(&self, id: SoutStreamId) -> Option<bool> {
        self.streams.get(&id.0).map(|entry| entry.synchronous)
    }

    /// Adds an elementary stream (`Add`), creating a dedicated access-out and muxer instance.
    pub fn add(&mut self, fmt: &EsFormat, es_id: Option<&str>) -> VlcResult<SoutStreamId> {
        let _ = es_id;

        let route = self.sys.resolve_route(fmt.cat, fmt.codec);

        // Upstream increments counters before attempting access/mux creation.
        self.sys.i_count = self.sys.i_count.saturating_add(1);
        match fmt.cat {
            EsCategory::Video => {
                self.sys.i_count_video = self.sys.i_count_video.saturating_add(1);
            }
            EsCategory::Audio => {
                self.sys.i_count_audio = self.sys.i_count_audio.saturating_add(1);
            }
            _ => {}
        }

        self.backend.log(
            LogLevel::Debug,
            &format!("creating `{}/{}://{}'", route.access, route.mux, route.dst),
        );

        let access = match self.backend.access_out_new(&route.access, &route.dst) {
            Ok(access) => access,
            Err(err) => {
                let err_msg = format!(
                    "no suitable sout access module for `{}/{}://{}'",
                    route.access, route.mux, route.dst
                );
                self.backend.log(LogLevel::Error, &err_msg);
                self.backend.dialog_error(
                    "Streaming / Transcoding failed",
                    &format!(
                        "There is no suitable stream-output access module for \"{}/{}://{}\".",
                        route.access, route.mux, route.dst
                    ),
                );
                return Err(err);
            }
        };

        let synchronous = !access.can_control_pace();

        let mut mux = match self.backend.mux_new(access, &route.mux) {
            Ok(mux) => mux,
            Err(err) => {
                let err_msg = format!(
                    "no suitable sout mux module for `{}/{}://{}'",
                    route.access, route.mux, route.dst
                );
                self.backend.log(LogLevel::Error, &err_msg);
                self.backend.dialog_error(
                    "Streaming / Transcoding failed",
                    &format!(
                        "There is no suitable stream-output access module for \"{}/{}://{}\".",
                        route.access, route.mux, route.dst
                    ),
                );
                return Err(err);
            }
        };

        let input = mux.add_stream(fmt)?;

        self.sys.count_sync = self.sys.count_sync.saturating_add(u32::from(synchronous));
        let id = self.next_stream_id;
        self.next_stream_id = self.next_stream_id.saturating_add(1);

        self.streams.insert(
            id,
            SoutStreamIdSys {
                input,
                mux,
                synchronous,
            },
        );

        Ok(SoutStreamId(id))
    }

    /// Removes an elementary stream and closes its muxer and access output (`Del`).
    pub fn del(&mut self, id: SoutStreamId) -> VlcResult<()> {
        let mut entry = self
            .streams
            .remove(&id.0)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown sout-es stream id {}", id.0)))?;

        let del_res = entry.mux.delete_stream(entry.input);
        self.sys.count_sync = self.sys.count_sync.saturating_sub(u32::from(entry.synchronous));
        drop(entry.mux);
        del_res
    }

    /// Sends a frame buffer to the stream's muxer (`Send`).
    pub fn send(&mut self, id: SoutStreamId, frame: VlcFrame) -> VlcResult<()> {
        let entry = self
            .streams
            .get_mut(&id.0)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown sout-es stream id {}", id.0)))?;
        entry.mux.send_buffer(entry.input, frame)
    }

    /// Closes the stream output module and returns the backend (`Close`).
    pub fn close(mut self) -> B {
        let ids: Vec<SoutStreamId> = self.streams.keys().copied().map(SoutStreamId).collect();
        for id in ids {
            let _ = self.del(id);
        }
        self.backend
    }
}

/// Formats an output destination URI using VLC's `es_print_url` template rules:
/// - `%n`: stream count (`i_count`)
/// - `%c`: codec fourcc (up to 4 bytes, stopping at NUL, matching `%4.4s`)
/// - `%m`: mux name
/// - `%a`: access name
/// - trailing `%`: literal `%`
/// - any other `%<ch>`: literal `%<ch>`
/// - empty/`None` template: `"stream-%n-%c.%m"`
pub fn es_print_url(
    fmt_str: Option<&str>,
    fourcc: VlcFourcc,
    count: i32,
    access: &str,
    mux: &str,
) -> String {
    let pattern = match fmt_str {
        Some(s) if !s.is_empty() => s,
        _ => DEFAULT_URL_FORMAT,
    };

    let mut out = String::with_capacity(pattern.len() + 16);
    let mut chars = pattern.chars();

    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }

        match chars.next() {
            Some('n') => {
                let _ = write!(out, "{count}");
            }
            Some('c') => {
                for &fb in &fourcc.to_bytes() {
                    if fb == 0 {
                        break;
                    }
                    out.push(fb as char);
                }
            }
            Some('m') => out.push_str(mux),
            Some('a') => out.push_str(access),
            Some(other) => {
                out.push('%');
                out.push(other);
            }
            None => {
                out.push('%');
                break;
            }
        }
    }

    out
}

/// Parses comma-separated `key=value` pairs with optional single or double quotes.
fn parse_chain_pairs(chain: &str) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    let chars: Vec<char> = chain.chars().collect();
    let n = chars.len();
    let mut i = 0;

    while i < n {
        while i < n && (chars[i].is_ascii_whitespace() || chars[i] == ',') {
            i += 1;
        }
        if i >= n {
            break;
        }

        let key_start = i;
        while i < n && chars[i] != '=' && chars[i] != ',' {
            i += 1;
        }
        let key: String = chars[key_start..i].iter().collect();
        let key = key.trim().to_string();

        let mut value = String::new();
        if i < n && chars[i] == '=' {
            i += 1;
            while i < n && chars[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < n && (chars[i] == '"' || chars[i] == '\'') {
                let quote = chars[i];
                i += 1;
                while i < n && chars[i] != quote {
                    if chars[i] == '\\' && i + 1 < n {
                        i += 1;
                    }
                    value.push(chars[i]);
                    i += 1;
                }
                if i < n && chars[i] == quote {
                    i += 1;
                }
                while i < n && chars[i] != ',' {
                    i += 1;
                }
            } else {
                let val_start = i;
                while i < n && chars[i] != ',' {
                    i += 1;
                }
                value = chars[val_start..i].iter().collect::<String>().trim().to_string();
            }
        }

        if !key.is_empty() {
            pairs.push((key, value));
        }
        if i < n && chars[i] == ',' {
            i += 1;
        }
    }

    pairs
}

/// In-memory `SoutAccessOut` implementation useful for deterministic pipelines and testing.
#[derive(Debug, Clone)]
pub struct MemoryAccessOut {
    access: String,
    url: String,
    pace_control: bool,
    pub written: Vec<u8>,
}

impl MemoryAccessOut {
    pub fn new(access: impl Into<String>, url: impl Into<String>, pace_control: bool) -> Self {
        Self {
            access: access.into(),
            url: url.into(),
            pace_control,
            written: Vec::new(),
        }
    }
}

impl SoutAccessOut for MemoryAccessOut {
    fn access_name(&self) -> &str {
        &self.access
    }

    fn url(&self) -> &str {
        &self.url
    }

    fn can_control_pace(&self) -> bool {
        self.pace_control
    }

    fn write(&mut self, data: &[u8]) -> VlcResult<usize> {
        self.written.extend_from_slice(data);
        Ok(data.len())
    }
}

/// In-memory `SoutMux` implementation recording forwarded frames and writing payloads to `SoutAccessOut`.
pub struct MemoryMux {
    mux: String,
    access: Box<dyn SoutAccessOut>,
    next_input_id: u64,
    pub inputs: HashMap<SoutInputId, EsFormat>,
    pub frames_sent: usize,
}

impl MemoryMux {
    pub fn new(mux: impl Into<String>, access: Box<dyn SoutAccessOut>) -> Self {
        Self {
            mux: mux.into(),
            access,
            next_input_id: 1,
            inputs: HashMap::new(),
            frames_sent: 0,
        }
    }
}

impl SoutMux for MemoryMux {
    fn mux_name(&self) -> &str {
        &self.mux
    }

    fn add_stream(&mut self, fmt: &EsFormat) -> VlcResult<SoutInputId> {
        let id = SoutInputId(self.next_input_id);
        self.next_input_id = self.next_input_id.saturating_add(1);
        self.inputs.insert(id, fmt.clone());
        Ok(id)
    }

    fn delete_stream(&mut self, input: SoutInputId) -> VlcResult<()> {
        if self.inputs.remove(&input).is_some() {
            Ok(())
        } else {
            Err(VlcError::InvalidArg(format!("unknown mux input {}", input.0)))
        }
    }

    fn send_buffer(&mut self, input: SoutInputId, frame: VlcFrame) -> VlcResult<()> {
        if !self.inputs.contains_key(&input) {
            return Err(VlcError::InvalidArg(format!("unknown mux input {}", input.0)));
        }
        self.frames_sent += 1;
        let _ = self.access.write(&frame.data)?;
        Ok(())
    }

    fn access_out(&self) -> &dyn SoutAccessOut {
        self.access.as_ref()
    }

    fn access_out_mut(&mut self) -> &mut dyn SoutAccessOut {
        self.access.as_mut()
    }
}

/// Deterministic in-memory `SoutEsBackend` supporting configurable pace control and fault injection.
#[derive(Debug, Default)]
pub struct MemorySoutBackend {
    pub pace_control_default: bool,
    pub fail_access_for: Option<String>,
    pub fail_mux_for: Option<String>,
    pub logs: Vec<(LogLevel, String)>,
    pub dialog_errors: Vec<(String, String)>,
    pub created_urls: Vec<(String, String, String)>,
}

impl MemorySoutBackend {
    pub fn new(pace_control_default: bool) -> Self {
        Self {
            pace_control_default,
            ..Self::default()
        }
    }
}

impl SoutEsBackend for MemorySoutBackend {
    fn access_out_new(&mut self, access: &str, dst: &str) -> VlcResult<Box<dyn SoutAccessOut>> {
        if self.fail_access_for.as_deref() == Some(access) {
            return Err(VlcError::NotFound(format!("access module `{access}` unavailable")));
        }
        Ok(Box::new(MemoryAccessOut::new(
            access,
            dst,
            self.pace_control_default,
        )))
    }

    fn mux_new(&mut self, access: Box<dyn SoutAccessOut>, mux: &str) -> VlcResult<Box<dyn SoutMux>> {
        if self.fail_mux_for.as_deref() == Some(mux) {
            return Err(VlcError::NotFound(format!("mux module `{mux}` unavailable")));
        }
        self.created_urls.push((
            access.access_name().to_string(),
            mux.to_string(),
            access.url().to_string(),
        ));
        Ok(Box::new(MemoryMux::new(mux, access)))
    }

    fn log(&mut self, level: LogLevel, message: &str) {
        self.logs.push((level, message.to_string()));
    }

    fn dialog_error(&mut self, title: &str, message: &str) {
        self.dialog_errors.push((title.to_string(), message.to_string()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn es_print_url_formats_all_specifiers_and_edge_cases() {
        let h264 = VlcFourcc::from_bytes(*b"h264");
        assert_eq!(
            es_print_url(None, h264, 3, "file", "ts"),
            "stream-3-h264.ts"
        );
        assert_eq!(
            es_print_url(Some(""), h264, 0, "http", "mp4"),
            "stream-0-h264.mp4"
        );
        assert_eq!(
            es_print_url(Some("%a/%n-%c.%m/%q%"), h264, 12, "udp", "raw"),
            "udp/12-h264.raw/%q%"
        );

        let short_fcc = VlcFourcc::from_bytes(*b"ts\0\0");
        assert_eq!(
            es_print_url(Some("%c"), short_fcc, 0, "file", "raw"),
            "ts"
        );
    }

    #[test]
    fn per_category_routing_and_counters() {
        let chain = "access=file,access-audio=http,mux=ts,mux-video=mp4,dst=\"out-%n-%c.%m\",dst-audio=\"aud-%a-%n.%m\"";
        let backend = MemorySoutBackend::new(true);
        let mut sout = SoutEsStream::open(chain, backend);

        let audio_fmt = EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"));
        let video_fmt1 = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        let video_fmt2 = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"hevc"));
        let spu_fmt = EsFormat::new(EsCategory::Spu, VlcFourcc::from_bytes(*b"subt"));

        let id_a = sout.add(&audio_fmt, Some("es/0")).expect("audio stream");
        let id_v1 = sout.add(&video_fmt1, Some("es/1")).expect("video stream 1");
        let id_v2 = sout.add(&video_fmt2, Some("es/2")).expect("video stream 2");
        let id_s = sout.add(&spu_fmt, None).expect("spu stream");

        assert_eq!(sout.sys().i_count, 4);
        assert_eq!(sout.sys().i_count_audio, 1);
        assert_eq!(sout.sys().i_count_video, 2);
        assert_eq!(sout.sys().count_sync, 0);

        assert_eq!(
            sout.backend().created_urls,
            vec![
                ("http".to_string(), "ts".to_string(), "aud-http-0.ts".to_string()),
                ("file".to_string(), "mp4".to_string(), "out-0-h264.mp4".to_string()),
                ("file".to_string(), "mp4".to_string(), "out-1-hevc.mp4".to_string()),
                ("file".to_string(), "ts".to_string(), "out-3-subt.ts".to_string()),
            ]
        );

        sout.send(id_a, VlcFrame::new(vec![1, 2, 3])).unwrap();
        sout.send(id_v1, VlcFrame::new(vec![4, 5])).unwrap();
        assert_eq!(
            sout.stream_mux(id_a).unwrap().access_out().url(),
            "aud-http-0.ts"
        );
        assert_eq!(sout.active_stream_count(), 4);

        sout.del(id_v2).unwrap();
        sout.del(id_s).unwrap();
        assert_eq!(sout.active_stream_count(), 2);
        let _backend = sout.close();
    }

    #[test]
    fn synchronous_pace_tracking_and_error_dialogs() {
        let mut backend = MemorySoutBackend::new(false);
        backend.fail_mux_for = Some("badmux".to_string());
        let mut sout = SoutEsStream::open("access=udp,mux=ts", backend);

        let fmt = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        let id1 = sout.add(&fmt, None).unwrap();
        assert_eq!(sout.is_stream_synchronous(id1), Some(true));
        assert_eq!(sout.sys().count_sync, 1);

        sout.del(id1).unwrap();
        assert_eq!(sout.sys().count_sync, 0);

        let mut bad_mux_sout = SoutEsStream::open("access=file,mux=badmux", sout.close());
        let err = bad_mux_sout.add(&fmt, None).unwrap_err();
        assert!(matches!(err, VlcError::NotFound(_)));
        assert_eq!(bad_mux_sout.active_stream_count(), 0);
        assert_eq!(bad_mux_sout.backend().dialog_errors.len(), 1);
    }
}
