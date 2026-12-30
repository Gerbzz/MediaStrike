//! Pure-Rust port of `videolan/vlc` `modules/stream_out/standard.c`
//! ("Standard stream output module").
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2003-2011 VLC authors and VideoLAN
//! - Author: Laurent Aimar `<fenrir@via.ecp.fr>`
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (`LGPL-2.1-or-later`).

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Configuration prefix used by the `standard` stream output module.
pub const SOUT_CFG_PREFIX: &str = "sout-standard-";

/// Module descriptor metadata mirroring `vlc_module_begin () ... vlc_module_end ()`.
pub const MODULE_SHORTNAME: &str = "Standard";
pub const MODULE_DESCRIPTION: &str = "Standard stream output";
pub const MODULE_CAPABILITY: &str = "sout output";
pub const MODULE_SCORE: i32 = 50;

/// Primary module shortcuts registered by `standard.c`.
pub const MODULE_SHORTCUTS: &[&str] = &["standard", "std", "file", "http"];

/// Optional SRT shortcut enabled when `ENABLE_SRT` is configured upstream.
pub const SRT_SHORTCUT: &str = "srt";

/// Accepted stream output configuration option names (`ppsz_sout_options`).
pub const SOUT_OPTIONS: &[&str] = &["access", "mux", "url", "dst", "bind", "path"];

/// Obsolete option names retained for compatibility diagnostics.
pub const OBSOLETE_OPTIONS: &[&str] = &["sap", "name", "description", "url", "email", "phone"];

pub const ACCESS_TEXT: &str = "Output access method";
pub const ACCESS_LONGTEXT: &str = "Output method to use for the stream.";
pub const MUX_TEXT: &str = "Output muxer";
pub const MUX_LONGTEXT: &str = "Muxer to use for the stream.";
pub const DEST_TEXT: &str = "Output destination";
pub const DEST_LONGTEXT: &str =
    "Destination (URL) to use for the stream. Overrides path and bind parameters";
pub const BIND_TEXT: &str = "Address to bind to (helper setting for dst)";
pub const BIND_LONGTEXT: &str = "address:port to bind vlc to listening incoming streams. \
    Helper setting for dst, dst=bind+'/'+path. dst-parameter overrides this.";
pub const PATH_TEXT: &str = "Filename for stream (helper setting for dst)";
pub const PATH_LONGTEXT: &str =
    "Filename for stream. Helper setting for dst, dst=bind+'/'+path. dst-parameter overrides this.";

/// File extension / mux alias mapping table (`mux_alias` in `getMuxFromAlias`).
pub const MUX_ALIASES: &[(&str, &str)] = &[
    ("avi", "avi"),
    ("ogg", "ogg"),
    ("ogm", "ogg"),
    ("ogv", "ogg"),
    ("flac", "raw"),
    ("mp3", "raw"),
    ("mp4", "mp4"),
    ("mov", "mov"),
    ("moov", "mov"),
    ("asf", "asf"),
    ("wma", "asf"),
    ("wmv", "asf"),
    ("trp", "ts"),
    ("ts", "ts"),
    ("mpg", "ps"),
    ("mpeg", "ps"),
    ("ps", "ps"),
    ("mpeg1", "mpeg1"),
    ("wav", "wav"),
    ("flv", "avformat{mux=flv}"),
    ("mkv", "avformat{mux=matroska}"),
    ("webm", "avformat{mux=webm}"),
];

/// Log severity level corresponding to `msg_Dbg`, `msg_Warn`, and `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SoutLogLevel {
    Debug,
    Warn,
    Error,
}

/// Structured diagnostic message emitted during stream setup and validation.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SoutLogEntry {
    pub level: SoutLogLevel,
    pub message: String,
}

impl SoutLogEntry {
    fn new(level: SoutLogLevel, message: impl Into<String>) -> Self {
        Self {
            level,
            message: message.into(),
        }
    }
}

/// Elementary stream descriptor passed to `sout_stream_t::add` (`es_format_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub bitrate: u32,
    pub language: Option<String>,
    pub extra: VlcMeta,
    pub pcr_offset: VlcTick,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            bitrate: 0,
            language: None,
            extra: VlcMeta::new(),
            pcr_offset: VLC_TICK_INVALID,
        }
    }
}

/// Opaque elementary stream input handle returned by `sout_MuxAddStream`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct SoutInputId(pub u64);

/// Control queries handled by `Control` (`sout_stream_query_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SoutStreamQuery {
    IsSynchronous,
    Other(i32),
}

/// Response returned by [`StandardStream::control`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SoutControlValue {
    Bool(bool),
}

/// Abstraction over a VLC stream output access sink (`sout_access_out_t`).
pub trait SoutAccessOut: fmt::Debug {
    fn access_name(&self) -> &str;
    fn url(&self) -> Option<&str>;
    fn can_control_pace(&self) -> bool;
}

/// Abstraction over a VLC stream output muxer (`sout_mux_t`).
pub trait SoutMux: fmt::Debug {
    fn mux_name(&self) -> &str;
    fn add_stream(&mut self, fmt: &EsFormat) -> VlcResult<SoutInputId>;
    fn delete_stream(&mut self, id: SoutInputId) -> VlcResult<()>;
    fn send_buffer(&mut self, id: SoutInputId, buffer: VlcFrame) -> VlcResult<()>;
    fn flush(&mut self, id: SoutInputId);
    /// Releases and returns the underlying access sink so `Close` deletes the
    /// mux before deleting the access module (`sout_MuxDelete` then `sout_AccessOutDelete`).
    fn into_access(self: Box<Self>) -> Box<dyn SoutAccessOut>;
}

/// Factory trait bridging `sout_AccessOutNew` and `sout_MuxNew`.
pub trait SoutBackend {
    fn open_access(
        &mut self,
        access: &str,
        url: Option<&str>,
    ) -> VlcResult<Box<dyn SoutAccessOut>>;

    fn open_mux(
        &mut self,
        access: Box<dyn SoutAccessOut>,
        mux: &str,
    ) -> Result<Box<dyn SoutMux>, Box<dyn SoutAccessOut>>;
}

/// Parsed options for the `standard` stream output module.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct StandardConfig {
    pub access: Option<String>,
    pub mux: Option<String>,
    pub dst: Option<String>,
    pub bind: Option<String>,
    pub path: Option<String>,
}

impl StandardConfig {
    /// Extracts `sout-standard-*` options from a VLC variable map (`var_GetNonEmptyString`).
    ///
    /// Empty string values are normalized to `None` to match VLC's `var_GetNonEmptyString`.
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> Self {
        let get_non_empty = |suffix: &str| -> Option<String> {
            let prefixed = format!("{SOUT_CFG_PREFIX}{suffix}");
            let val = vars.get(&prefixed).or_else(|| vars.get(suffix))?;
            match val {
                VlcValue::String(s) if !s.is_empty() => Some(s.clone()),
                _ => None,
            }
        };

        Self {
            access: get_non_empty("access"),
            mux: get_non_empty("mux"),
            dst: get_non_empty("dst"),
            bind: get_non_empty("bind"),
            path: get_non_empty("path"),
        }
    }

    /// Parses key/value option pairs from a `config_ChainParse` option list.
    pub fn from_chain<'a>(options: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let mut cfg = Self::default();
        for (raw_key, val) in options {
            let key = raw_key.strip_prefix(SOUT_CFG_PREFIX).unwrap_or(raw_key);
            if !SOUT_OPTIONS.contains(&key) || val.is_empty() {
                continue;
            }
            match key {
                "access" => cfg.access = Some(val.to_string()),
                "mux" => cfg.mux = Some(val.to_string()),
                "dst" => cfg.dst = Some(val.to_string()),
                "bind" => cfg.bind = Some(val.to_string()),
                "path" => cfg.path = Some(val.to_string()),
                _ => {}
            }
        }
        cfg
    }

    /// Resolves the output destination URL from `dst`, or `bind` + `'/'` + `path`.
    pub fn resolve_url(&self) -> Option<String> {
        if let Some(dst) = self.dst.as_deref().filter(|s| !s.is_empty()) {
            return Some(dst.to_string());
        }
        let bind = self.bind.as_deref().filter(|s| !s.is_empty())?;
        match self.path.as_deref().filter(|s| !s.is_empty()) {
            Some(path) => Some(format!("{bind}/{path}")),
            None => Some(bind.to_string()),
        }
    }
}

/// Maps a file extension or short mux alias to its canonical VLC muxer string
/// (`getMuxFromAlias`), performing an ASCII case-insensitive lookup.
pub fn get_mux_from_alias(alias: &str) -> Option<&'static str> {
    for &(entry_alias, mux) in MUX_ALIASES {
        if alias.eq_ignore_ascii_case(entry_alias) {
            return Some(mux);
        }
    }
    None
}

/// Checks whether `target` starts with `prefix` and is not immediately followed
/// by a lowercase ASCII letter `'a'..='z'` (`exactMatch`).
///
/// This allows option suffixes such as `"file{sync}"` or `"mp4{faststart}"` to
/// match `"file"` or `"mp4"`, while rejecting `"filefoo"`.
pub fn exact_match(target: &str, prefix: &str) -> bool {
    let Some(rest) = target.strip_prefix(prefix) else {
        return false;
    };
    match rest.as_bytes().first() {
        None => true,
        Some(&b) => !(b'a'..=b'z').contains(&b),
    }
}

/// Resolves missing `access` and/or `mux` parameters using `url` file extension
/// heuristics and protocol defaults (`fixAccessMux`).
pub fn fix_access_mux(
    mux: &mut Option<String>,
    access: &mut Option<String>,
    url: Option<&str>,
    logs: &mut Vec<SoutLogEntry>,
) -> VlcResult<()> {
    let current_mux = mux.take().filter(|s| !s.is_empty());
    let current_access = access.take().filter(|s| !s.is_empty());

    match (current_mux, current_access) {
        (None, acc) => {
            let ext = url.and_then(|u| u.rsplit_once('.')).map(|(_, e)| e);
            let mux_by_ext = ext.and_then(get_mux_from_alias);

            match acc {
                None => {
                    let Some(resolved_mux) = mux_by_ext else {
                        let msg = "no access _and_ no muxer";
                        logs.push(SoutLogEntry::new(SoutLogLevel::Error, msg));
                        return Err(VlcError::Generic(msg.to_string()));
                    };
                    logs.push(SoutLogEntry::new(
                        SoutLogLevel::Warn,
                        format!("no access _and_ no muxer, extension gives file/{resolved_mux}"),
                    ));
                    *access = Some("file".to_string());
                    *mux = Some(resolved_mux.to_string());
                }
                Some(acc_val) => {
                    let resolved_mux = if acc_val.starts_with("mmsh") {
                        "asfh".to_string()
                    } else if let Some(ext_mux) = mux_by_ext {
                        ext_mux.to_string()
                    } else {
                        let msg = "no mux specified or found by extension";
                        logs.push(SoutLogEntry::new(SoutLogLevel::Error, msg));
                        return Err(VlcError::Generic(msg.to_string()));
                    };
                    *access = Some(acc_val);
                    *mux = Some(resolved_mux);
                }
            }
        }
        (Some(mux_val), None) => {
            let resolved_access = if mux_val.starts_with("asfh") {
                "mmsh".to_string()
            } else {
                "file".to_string()
            };
            *access = Some(resolved_access);
            *mux = Some(mux_val);
        }
        (Some(mux_val), Some(acc_val)) => {
            *access = Some(acc_val);
            *mux = Some(mux_val);
        }
    }

    Ok(())
}

/// Validates known incompatible `access`/`mux` combinations (`checkAccessMux`).
///
/// Mirrors upstream behavior: emits an error log entry when `mmsh` is paired
/// with a non-`asfh` mux, or `mov`/`mp4` is paired with a non-`file` access,
/// without aborting stream creation.
pub fn check_access_mux(
    access: &str,
    mux: &str,
    logs: &mut Vec<SoutLogEntry>,
) -> Option<&'static str> {
    if exact_match(access, "mmsh") && !exact_match(mux, "asfh") {
        let msg = "mmsh output is only valid with asfh mux";
        logs.push(SoutLogEntry::new(SoutLogLevel::Error, msg));
        Some(msg)
    } else if !exact_match(access, "file") && (exact_match(mux, "mov") || exact_match(mux, "mp4"))
    {
        let msg = "mov and mp4 mux are only valid with file output";
        logs.push(SoutLogEntry::new(SoutLogLevel::Error, msg));
        Some(msg)
    } else {
        None
    }
}

/// Active `standard` stream output instance (`sout_stream_t` + `sout_stream_sys_t`).
#[derive(Debug)]
pub struct StandardStream {
    mux: Box<dyn SoutMux>,
    synchronous: bool,
    access_name: String,
    mux_name: String,
    url: Option<String>,
    logs: Vec<SoutLogEntry>,
}

impl StandardStream {
    /// Opens and initializes a `standard` stream output (`Open`).
    ///
    /// `stream_name` corresponds to `p_stream->psz_name` (used as fallback for
    /// `access` when `cfg.access` is unset, e.g. `#http{...}` or `#file{...}`).
    pub fn open<B: SoutBackend>(
        backend: &mut B,
        cfg: &StandardConfig,
        stream_name: Option<&str>,
    ) -> VlcResult<Self> {
        let mut logs = Vec::new();
        let mut mux = cfg.mux.as_deref().filter(|s| !s.is_empty()).map(str::to_owned);
        let mut access = cfg
            .access
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .or_else(|| {
                stream_name
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
            });
        let url = cfg.resolve_url();

        fix_access_mux(&mut mux, &mut access, url.as_deref(), &mut logs)?;

        let access_str = access
            .ok_or_else(|| VlcError::Generic("missing resolved access".to_string()))?;
        let mux_str = mux
            .ok_or_else(|| VlcError::Generic("missing resolved mux".to_string()))?;

        check_access_mux(&access_str, &mux_str, &mut logs);

        let url_display = url.as_deref().unwrap_or("");
        let p_access = backend.open_access(&access_str, url.as_deref()).map_err(|_| {
            let msg = format!(
                "no suitable sout access module for `{access_str}/{mux_str}://{url_display}'"
            );
            logs.push(SoutLogEntry::new(SoutLogLevel::Error, msg.clone()));
            VlcError::NotFound(msg)
        })?;

        let synchronous = !p_access.can_control_pace();

        let p_mux = match backend.open_mux(p_access, &mux_str) {
            Ok(m) => m,
            Err(returned_access) => {
                let retry_res = match get_mux_from_alias(&mux_str) {
                    Some(mux_guess) if mux_guess != mux_str => {
                        logs.push(SoutLogEntry::new(
                            SoutLogLevel::Debug,
                            format!("Couldn't open mux `{mux_str}', trying `{mux_guess}' instead"),
                        ));
                        backend.open_mux(returned_access, mux_guess)
                    }
                    _ => Err(returned_access),
                };

                match retry_res {
                    Ok(m) => m,
                    Err(returned_access) => {
                        let msg = format!(
                            "no suitable sout mux module for `{access_str}/{mux_str}://{url_display}'"
                        );
                        logs.push(SoutLogEntry::new(SoutLogLevel::Error, msg.clone()));
                        drop(returned_access);
                        return Err(VlcError::NotFound(msg));
                    }
                }
            }
        };

        logs.push(SoutLogEntry::new(
            SoutLogLevel::Debug,
            format!("using `{access_str}/{mux_str}://{url_display}'"),
        ));

        Ok(Self {
            mux: p_mux,
            synchronous,
            access_name: access_str,
            mux_name: mux_str,
            url,
            logs,
        })
    }

    /// Adds an elementary stream to the underlying mux (`Add`).
    pub fn add(&mut self, fmt: &EsFormat, _es_id: Option<&str>) -> VlcResult<SoutInputId> {
        self.mux.add_stream(fmt)
    }

    /// Removes an elementary stream from the underlying mux (`Del`).
    pub fn del(&mut self, id: SoutInputId) -> VlcResult<()> {
        self.mux.delete_stream(id)
    }

    /// Sends a buffer/frame for the given elementary stream input (`Send`).
    pub fn send(&mut self, id: SoutInputId, buffer: VlcFrame) -> VlcResult<()> {
        self.mux.send_buffer(id, buffer)
    }

    /// Flushes queued buffers for the given elementary stream input (`Flush`).
    pub fn flush(&mut self, id: SoutInputId) {
        self.mux.flush(id);
    }

    /// Handles stream control queries (`Control`).
    pub fn control(&self, query: SoutStreamQuery) -> VlcResult<SoutControlValue> {
        match query {
            SoutStreamQuery::IsSynchronous => Ok(SoutControlValue::Bool(self.synchronous)),
            SoutStreamQuery::Other(code) => Err(VlcError::Unsupported(format!(
                "unsupported sout control query {code}"
            ))),
        }
    }

    /// Returns whether this stream output runs synchronously (`!can_control_pace`).
    pub fn is_synchronous(&self) -> bool {
        self.synchronous
    }

    /// Returns the resolved access module name.
    pub fn access_name(&self) -> &str {
        &self.access_name
    }

    /// Returns the resolved mux module name.
    pub fn mux_name(&self) -> &str {
        &self.mux_name
    }

    /// Returns the resolved destination URL, if any.
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    /// Returns diagnostics recorded while opening/checking this stream.
    pub fn logs(&self) -> &[SoutLogEntry] {
        &self.logs
    }

    /// Closes the stream output (`Close`), deleting the mux before the access sink.
    pub fn close(self) {
        let access = self.mux.into_access();
        drop(access);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    #[derive(Debug, Default)]
    struct MockEvents {
        sent_bytes: usize,
        flushed: Vec<SoutInputId>,
        deleted: Vec<SoutInputId>,
        drop_order: Vec<&'static str>,
    }

    #[derive(Debug)]
    struct MockAccess {
        name: String,
        url: Option<String>,
        pace: bool,
        events: Arc<Mutex<MockEvents>>,
    }

    impl Drop for MockAccess {
        fn drop(&mut self) {
            self.events.lock().unwrap().drop_order.push("access");
        }
    }

    impl SoutAccessOut for MockAccess {
        fn access_name(&self) -> &str {
            &self.name
        }
        fn url(&self) -> Option<&str> {
            self.url.as_deref()
        }
        fn can_control_pace(&self) -> bool {
            self.pace
        }
    }

    #[derive(Debug)]
    struct MockMux {
        name: String,
        access: Option<Box<dyn SoutAccessOut>>,
        next_id: u64,
        events: Arc<Mutex<MockEvents>>,
    }

    impl Drop for MockMux {
        fn drop(&mut self) {
            self.events.lock().unwrap().drop_order.push("mux");
        }
    }

    impl SoutMux for MockMux {
        fn mux_name(&self) -> &str {
            &self.name
        }
        fn add_stream(&mut self, _fmt: &EsFormat) -> VlcResult<SoutInputId> {
            self.next_id += 1;
            Ok(SoutInputId(self.next_id))
        }
        fn delete_stream(&mut self, id: SoutInputId) -> VlcResult<()> {
            self.events.lock().unwrap().deleted.push(id);
            Ok(())
        }
        fn send_buffer(&mut self, _id: SoutInputId, buffer: VlcFrame) -> VlcResult<()> {
            self.events.lock().unwrap().sent_bytes += buffer.data.len();
            Ok(())
        }
        fn flush(&mut self, id: SoutInputId) {
            self.events.lock().unwrap().flushed.push(id);
        }
        fn into_access(mut self: Box<Self>) -> Box<dyn SoutAccessOut> {
            self.access.take().expect("access present")
        }
    }

    struct MockBackend {
        pace: bool,
        reject_aliases: bool,
        events: Arc<Mutex<MockEvents>>,
    }

    impl SoutBackend for MockBackend {
        fn open_access(
            &mut self,
            access: &str,
            url: Option<&str>,
        ) -> VlcResult<Box<dyn SoutAccessOut>> {
            Ok(Box::new(MockAccess {
                name: access.to_string(),
                url: url.map(str::to_owned),
                pace: self.pace,
                events: Arc::clone(&self.events),
            }))
        }

        fn open_mux(
            &mut self,
            access: Box<dyn SoutAccessOut>,
            mux: &str,
        ) -> Result<Box<dyn SoutMux>, Box<dyn SoutAccessOut>> {
            if self.reject_aliases && mux == "mkv" {
                return Err(access);
            }
            Ok(Box::new(MockMux {
                name: mux.to_string(),
                access: Some(access),
                next_id: 0,
                events: Arc::clone(&self.events),
            }))
        }
    }

    #[test]
    fn alias_lookup_and_exact_match() {
        assert_eq!(get_mux_from_alias("MKV"), Some("avformat{mux=matroska}"));
        assert_eq!(get_mux_from_alias("Mp3"), Some("raw"));
        assert_eq!(get_mux_from_alias("unknown"), None);

        assert!(exact_match("file", "file"));
        assert!(exact_match("file{sync}", "file"));
        assert!(!exact_match("filefoo", "file"));
        assert!(exact_match("mp4{faststart}", "mp4"));
        assert!(!exact_match("mp4a", "mp4"));
    }

    #[test]
    fn fix_and_check_access_mux_heuristics() {
        let mut logs = Vec::new();
        let mut mux = None;
        let mut access = None;
        fix_access_mux(&mut mux, &mut access, Some("/tmp/out.webm"), &mut logs).unwrap();
        assert_eq!(access.as_deref(), Some("file"));
        assert_eq!(mux.as_deref(), Some("avformat{mux=webm}"));
        assert_eq!(logs[0].level, SoutLogLevel::Warn);

        let mut mmsh_mux = None;
        let mut mmsh_acc = Some("mmsh".to_string());
        fix_access_mux(&mut mmsh_mux, &mut mmsh_acc, None, &mut logs).unwrap();
        assert_eq!(mmsh_mux.as_deref(), Some("asfh"));

        let mut err_logs = Vec::new();
        assert_eq!(
            check_access_mux("mmsh", "ts", &mut err_logs),
            Some("mmsh output is only valid with asfh mux")
        );
        assert_eq!(
            check_access_mux("http", "mp4{faststart}", &mut err_logs),
            Some("mov and mp4 mux are only valid with file output")
        );
        assert_eq!(check_access_mux("file{sync}", "mp4", &mut err_logs), None);
    }

    #[test]
    fn config_bind_path_and_vars_parsing() {
        let mut vars = HashMap::new();
        vars.insert(
            format!("{SOUT_CFG_PREFIX}bind"),
            VlcValue::String("0.0.0.0:8080".into()),
        );
        vars.insert(
            format!("{SOUT_CFG_PREFIX}path"),
            VlcValue::String("stream.ts".into()),
        );
        vars.insert(
            format!("{SOUT_CFG_PREFIX}access"),
            VlcValue::String(String::new()),
        );

        let cfg = StandardConfig::from_vars(&vars);
        assert_eq!(cfg.access, None);
        assert_eq!(cfg.resolve_url().as_deref(), Some("0.0.0.0:8080/stream.ts"));

        let mut cfg_override = cfg;
        cfg_override.dst = Some("127.0.0.1:9000/live.ts".into());
        assert_eq!(
            cfg_override.resolve_url().as_deref(),
            Some("127.0.0.1:9000/live.ts")
        );
    }

    #[test]
    fn open_retries_mux_alias_and_controls_lifecycle() {
        let events = Arc::new(Mutex::new(MockEvents::default()));
        let mut backend = MockBackend {
            pace: false,
            reject_aliases: true,
            events: Arc::clone(&events),
        };
        let cfg = StandardConfig::from_chain([("access", "file"), ("mux", "mkv"), ("dst", "out.mkv")]);
        let mut stream = StandardStream::open(&mut backend, &cfg, Some("std")).unwrap();

        assert_eq!(stream.access_name(), "file");
        assert_eq!(stream.mux_name(), "mkv");
        assert_eq!(stream.url(), Some("out.mkv"));
        assert!(stream.is_synchronous());
        assert_eq!(
            stream.control(SoutStreamQuery::IsSynchronous),
            Ok(SoutControlValue::Bool(true))
        );
        assert!(matches!(
            stream.control(SoutStreamQuery::Other(99)),
            Err(VlcError::Unsupported(_))
        ));
        assert!(stream
            .logs()
            .iter()
            .any(|e| e.message.contains("trying `avformat{mux=matroska}' instead")));

        let id = stream
            .add(
                &EsFormat {
                    category: EsCategory::Video,
                    codec: VlcFourcc::from_bytes(*b"h264"),
                    ..EsFormat::default()
                },
                Some("video/0"),
            )
            .unwrap();
        stream.send(id, VlcFrame::new(vec![1, 2, 3, 4])).unwrap();
        stream.flush(id);
        stream.del(id).unwrap();
        stream.close();

        let recorded = events.lock().unwrap();
        assert_eq!(recorded.sent_bytes, 4);
        assert_eq!(recorded.flushed, vec![id]);
        assert_eq!(recorded.deleted, vec![id]);
        assert_eq!(recorded.drop_order, vec!["mux", "access"]);
    }
}
