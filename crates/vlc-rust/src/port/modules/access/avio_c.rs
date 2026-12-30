//! Pure-Rust port of `videolan/vlc` `modules/access/avio.c` (and its companion
//! descriptor constants from `modules/access/avio.h`).
//!
//! Original upstream file: `modules/access/avio.c`
//! Copyright (C) 2009 Laurent Aimar <fenrir _AT_ videolan _DOT_ org>
//!
//! Licensed under the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version (LGPL-2.1-or-later).

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::prelude::{VlcError, VlcFrame, VlcResult, VlcTick, VlcValue, vlc_tick_from_ms};

/// Protocol shortcuts registered for the `access` capability in `AVIO_MODULE`.
pub const AVIO_INPUT_SHORTCUTS: &[&str] = &[
    "avio", "rtmp", "rtmpe", "rtmps", "rtmpt", "rtmpte", "rtmpts",
];

/// Protocol shortcuts registered for the `sout access` capability in `AVIO_MODULE`.
pub const AVIO_OUTPUT_SHORTCUTS: &[&str] = &["avio", "rtmp"];

/// Stream-output configuration option names (`ppsz_sout_options`).
pub const PPSZ_SOUT_OPTIONS: &[&str] = &["options"];

/// Variable name for input AVIO options (`"avio-options"`).
pub const CFG_AVIO_OPTIONS: &str = "avio-options";

/// Configuration prefix for stream-output AVIO options (`"sout-avio-"`).
pub const CFG_SOUT_AVIO_PREFIX: &str = "sout-avio-";

/// Variable name for stream-output AVIO options (`"sout-avio-options"`).
pub const CFG_SOUT_AVIO_OPTIONS: &str = "sout-avio-options";

/// Default network caching delay in milliseconds (`"network-caching"`).
pub const DEFAULT_NETWORK_CACHING_MS: i64 = 1_000;

/// AVIO open mode flags mirroring `AVIO_FLAG_READ` / `AVIO_FLAG_WRITE`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AvioOpenFlags {
    Read,
    Write,
    ReadWrite,
}

/// Interrupt callback handle mirroring `AVIOInterruptCB` and `UrlInterruptCallback`.
#[derive(Debug, Clone, Default)]
pub struct AvioInterruptCb {
    killed: Arc<AtomicBool>,
}

impl AvioInterruptCb {
    /// Creates a new interrupt handle sharing the given kill flag.
    pub fn new(killed: Arc<AtomicBool>) -> Self {
        Self { killed }
    }

    /// Signals that the owning VLC access object has been killed/interrupted.
    pub fn interrupt(&self) {
        self.killed.store(true, Ordering::SeqCst);
    }

    /// Mirrors `UrlInterruptCallback`: returns `true` (non-zero in C) if killed.
    pub fn is_interrupted(&self) -> bool {
        self.killed.load(Ordering::SeqCst)
    }
}

/// Mirrors `UrlInterruptCallback(void *access)` -> `vlc_killed()`.
pub fn url_interrupt_callback(cb: Option<&AvioInterruptCb>) -> i32 {
    match cb {
        Some(handle) if handle.is_interrupted() => 1,
        _ => 0,
    }
}

/// Key-value dictionary mirroring libavutil's `AVDictionary` as consumed by `avio_open2`.
///
/// Consumed keys are removed by the opener; any remaining keys are reported as
/// unknown options, matching the `av_dict_get(..., AV_DICT_IGNORE_SUFFIX)` loop.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AvioDictionary {
    entries: BTreeMap<String, String>,
}

impl AvioDictionary {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.entries.insert(key.into(), value.into());
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(String::as_str)
    }

    pub fn take(&mut self, key: &str) -> Option<String> {
        self.entries.remove(key)
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Parses an AVIO option string (mirrors `vlc_av_get_options`), accepting
/// comma-separated `key=value` pairs (optionally enclosed in `{...}`).
pub fn parse_avio_options(raw: &str) -> AvioDictionary {
    let mut dict = AvioDictionary::new();
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return dict;
    }

    let inner = trimmed
        .strip_prefix('{')
        .and_then(|s| s.strip_suffix('}'))
        .unwrap_or(trimmed);

    for token in inner.split(',') {
        let item = token.trim();
        if item.is_empty() {
            continue;
        }
        if let Some((k, v)) = item.split_once('=') {
            let key = k.trim();
            if !key.is_empty() {
                let val = unquote_option_value(v.trim());
                dict.insert(key, val);
            }
        } else {
            dict.insert(item, String::new());
        }
    }

    dict
}

fn unquote_option_value(s: &str) -> &str {
    if s.len() >= 2
        && ((s.starts_with('\'') && s.ends_with('\''))
            || (s.starts_with('"') && s.ends_with('"')))
    {
        &s[1..s.len() - 1]
    } else {
        s
    }
}

/// Resolves the effective URL passed to `avio_open2` in `OpenAvio`:
/// - `"avio"` -> `location` verbatim (`avio://full_url`)
/// - any other shortcut (e.g. `"rtmp"`) -> `"{name}://{location}"`
pub fn resolve_avio_url(name: &str, location: &str) -> String {
    if name == "avio" {
        location.to_string()
    } else {
        format!("{name}://{location}")
    }
}

/// Stream control queries handled by `Control` (`STREAM_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetSize,
    GetPtsDelay,
    SetPauseState(bool),
    Unsupported(i32),
}

/// Result payload returned by `AvioAccess::control`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamControlResult {
    Bool(bool),
    Size(u64),
    PtsDelay(VlcTick),
    Unit,
}

/// Stream-output control queries handled by `OutControl` (`ACCESS_OUT_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AccessOutQuery {
    ControlsPace,
    Unsupported(i32),
}

/// Result payload returned by `AvioSoutAccess::control`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AccessOutControlResult {
    ControlsPace(bool),
}

/// Abstraction over libavformat's `AVIOContext`.
pub trait AvioContext: Send {
    /// Reads up to `buf.len()` bytes (`avio_read`). Returns `Ok(0)` at EOF.
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;

    /// Writes `data` into the context (`avio_write`).
    fn write(&mut self, data: &[u8]) -> VlcResult<()>;

    /// Flushes buffered write data (`avio_flush`).
    fn flush(&mut self) -> VlcResult<()>;

    /// Seeks to `offset` from the start of the stream (`avio_seek(..., SEEK_SET)`).
    fn seek(&mut self, offset: i64) -> VlcResult<i64>;

    /// Total stream size in bytes, or `< 0` if unknown (`avio_size`).
    fn size(&self) -> i64;

    /// Whether the underlying context supports seeking (`context->seekable`).
    fn is_seekable(&self) -> bool;

    /// Whether the underlying context supports pausing (`context->read_pause != NULL`).
    fn can_pause(&self) -> bool;

    /// Pauses or resumes the stream (`avio_pause`).
    fn pause(&mut self, paused: bool) -> VlcResult<()>;

    /// Current context error code (`context->error`, 0 means no error).
    fn error(&self) -> i32;

    /// Clears the context error field (`context->error = 0`).
    fn clear_error(&mut self);

    /// Closes the context (`avio_close`).
    fn close(&mut self) -> VlcResult<()>;
}

/// Factory opening an `AvioContext` (`avio_open2`).
pub trait AvioOpener {
    fn open(
        &self,
        url: &str,
        flags: AvioOpenFlags,
        interrupt_cb: Option<AvioInterruptCb>,
        options: &mut AvioDictionary,
    ) -> VlcResult<Box<dyn AvioContext>>;
}

/// Configuration snapshot mimicking `vlc_object_t` / `stream_t` / `sout_access_out_t`
/// fields and inherited variables needed by `OpenAvio` and `OutOpenAvio`.
#[derive(Debug, Clone)]
pub struct AvioObjectConfig {
    pub name: String,
    pub location: String,
    pub path: Option<String>,
    pub vars: BTreeMap<String, VlcValue>,
    pub chain_cfg: BTreeMap<String, String>,
    pub killed: Arc<AtomicBool>,
}

impl Default for AvioObjectConfig {
    fn default() -> Self {
        Self {
            name: "avio".to_string(),
            location: String::new(),
            path: None,
            vars: BTreeMap::new(),
            chain_cfg: BTreeMap::new(),
            killed: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl AvioObjectConfig {
    /// Creates an input access config (`stream_t`).
    pub fn for_input(name: impl Into<String>, location: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            location: location.into(),
            ..Self::default()
        }
    }

    /// Creates a stream-output access config (`sout_access_out_t`).
    pub fn for_output(name: impl Into<String>, path: Option<impl Into<String>>) -> Self {
        Self {
            name: name.into(),
            path: path.map(Into::into),
            ..Self::default()
        }
    }

    pub fn set_var(&mut self, key: impl Into<String>, val: VlcValue) {
        self.vars.insert(key.into(), val);
    }

    pub fn inherit_string(&self, key: &str) -> Option<String> {
        match self.vars.get(key) {
            Some(VlcValue::String(s)) => Some(s.clone()),
            _ => None,
        }
    }

    pub fn inherit_integer(&self, key: &str, default: i64) -> i64 {
        match self.vars.get(key) {
            Some(VlcValue::Int(v)) => *v,
            _ => default,
        }
    }

    /// Mirrors `config_ChainParse(access, "sout-avio-", ppsz_sout_options, access->p_cfg)`.
    pub fn config_chain_parse(&mut self, prefix: &str, options: &[&str]) {
        for &opt in options {
            if let Some(val) = self.chain_cfg.get(opt).cloned() {
                self.vars.insert(format!("{prefix}{opt}"), VlcValue::String(val));
            }
        }
    }
}

/// Internal state of an input AVIO stream (`access_sys_t`).
pub struct AccessSys {
    pub context: Box<dyn AvioContext>,
    pub size: i64,
}

/// Internal state of an output AVIO stream (`sout_access_out_sys_t`).
pub struct SoutAccessOutSys {
    pub context: Box<dyn AvioContext>,
}

/// Pure-Rust representation of an opened `stream_t` AVIO access instance.
pub struct AvioAccess {
    sys: Option<AccessSys>,
    config: AvioObjectConfig,
    /// Diagnostic messages emitted during open/seek/control (mirrors `msg_Err`/`msg_Dbg`).
    pub diagnostics: Vec<String>,
}

impl AvioAccess {
    /// Mirrors `OpenAvio(vlc_object_t *object)`.
    pub fn open(config: AvioObjectConfig, opener: &dyn AvioOpener) -> VlcResult<Self> {
        let url = resolve_avio_url(&config.name, &config.location);
        let cb = AvioInterruptCb::new(Arc::clone(&config.killed));

        let mut options = match config.inherit_string(CFG_AVIO_OPTIONS) {
            Some(raw) => parse_avio_options(&raw),
            None => AvioDictionary::new(),
        };

        let mut diagnostics = Vec::new();
        let open_res = opener.open(&url, AvioOpenFlags::Read, Some(cb), &mut options);

        for key in options.keys() {
            diagnostics.push(format!("unknown option \"{key}\""));
        }

        let context = match open_res {
            Ok(ctx) => ctx,
            Err(err) => {
                diagnostics.push(format!("Failed to open {url}: {err}"));
                return Err(VlcError::Generic(format!("Failed to open {url}: {err}")));
            }
        };

        let size = context.size();
        let seekable = context.is_seekable();
        diagnostics.push(format!(
            "{}seekable, size={size}",
            if seekable { "" } else { "not " }
        ));

        Ok(Self {
            sys: Some(AccessSys { context, size }),
            config,
            diagnostics,
        })
    }

    /// Mirrors `CloseAvio(vlc_object_t *object)`.
    pub fn close(&mut self) -> VlcResult<()> {
        if let Some(mut sys) = self.sys.take() {
            sys.context.close()?;
        }
        Ok(())
    }

    /// Returns the cached stream size (`sys->size`), if available.
    pub fn cached_size(&self) -> i64 {
        self.sys.as_ref().map_or(-1, |s| s.size)
    }

    /// Mirrors `Read(stream_t *access, void *data, size_t size)`.
    ///
    /// Negative/error results from `avio_read` are clamped to `0`.
    pub fn read(&mut self, data: &mut [u8]) -> usize {
        let Some(sys) = self.sys.as_mut() else {
            return 0;
        };
        match sys.context.read(data) {
            Ok(n) => n,
            Err(_) => 0,
        }
    }

    /// Mirrors `Seek(stream_t *access, uint64_t position)`.
    pub fn seek(&mut self, position: u64) -> VlcResult<()> {
        let sys = self
            .sys
            .as_mut()
            .ok_or_else(|| VlcError::Generic("access is closed".to_string()))?;

        let seek_res = match i64::try_from(position) {
            Ok(pos_i64) => sys.context.seek(pos_i64).map(|_| ()),
            Err(_) => Err(VlcError::InvalidArg("EOVERFLOW".to_string())),
        };

        if let Err(err) = seek_res {
            self.diagnostics
                .push(format!("Seek to {position} failed: {err}"));
            if sys.size < 0 || position != sys.size as u64 {
                return Err(VlcError::Generic(format!(
                    "Seek to {position} failed: {err}"
                )));
            }
        }
        Ok(())
    }

    /// Mirrors `Control(stream_t *access, int query, va_list args)`.
    pub fn control(&mut self, query: StreamQuery) -> VlcResult<StreamControlResult> {
        let sys = self
            .sys
            .as_mut()
            .ok_or_else(|| VlcError::Generic("access is closed".to_string()))?;

        match query {
            StreamQuery::CanSeek | StreamQuery::CanFastSeek => {
                Ok(StreamControlResult::Bool(sys.context.is_seekable()))
            }
            StreamQuery::CanPause => Ok(StreamControlResult::Bool(sys.context.can_pause())),
            StreamQuery::CanControlPace => Ok(StreamControlResult::Bool(true)),
            StreamQuery::GetSize => {
                if sys.size < 0 {
                    Err(VlcError::Generic("stream size unknown".to_string()))
                } else {
                    Ok(StreamControlResult::Size(sys.size as u64))
                }
            }
            StreamQuery::GetPtsDelay => {
                let caching_ms = self
                    .config
                    .inherit_integer("network-caching", DEFAULT_NETWORK_CACHING_MS);
                Ok(StreamControlResult::PtsDelay(vlc_tick_from_ms(caching_ms)))
            }
            StreamQuery::SetPauseState(is_paused) => {
                sys.context
                    .pause(is_paused)
                    .map_err(|e| VlcError::Generic(format!("avio_pause failed: {e}")))?;
                Ok(StreamControlResult::Unit)
            }
            StreamQuery::Unsupported(code) => Err(VlcError::Generic(format!(
                "unsupported stream control query {code}"
            ))),
        }
    }
}

impl Drop for AvioAccess {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

/// Pure-Rust representation of an opened `sout_access_out_t` AVIO output instance.
pub struct AvioSoutAccess {
    sys: Option<SoutAccessOutSys>,
    /// Diagnostic messages emitted during open/write (mirrors `msg_Err`).
    pub diagnostics: Vec<String>,
}

impl AvioSoutAccess {
    /// Mirrors `OutOpenAvio(vlc_object_t *object)`.
    pub fn open(mut config: AvioObjectConfig, opener: &dyn AvioOpener) -> VlcResult<Self> {
        config.config_chain_parse(CFG_SOUT_AVIO_PREFIX, PPSZ_SOUT_OPTIONS);

        let path = config
            .path
            .as_deref()
            .ok_or_else(|| VlcError::Generic("missing output path".to_string()))?;

        let mut options = match config.inherit_string(CFG_SOUT_AVIO_OPTIONS) {
            Some(raw) => parse_avio_options(&raw),
            None => AvioDictionary::new(),
        };

        let mut diagnostics = Vec::new();
        let open_res = opener.open(path, AvioOpenFlags::Write, None, &mut options);

        for key in options.keys() {
            diagnostics.push(format!("unknown option \"{key}\""));
        }

        let context = match open_res {
            Ok(ctx) => ctx,
            Err(err) => {
                diagnostics.push(format!("Failed to open {path}"));
                return Err(VlcError::Generic(format!("Failed to open {path}: {err}")));
            }
        };

        Ok(Self {
            sys: Some(SoutAccessOutSys { context }),
            diagnostics,
        })
    }

    /// Mirrors `OutCloseAvio(vlc_object_t *object)`.
    pub fn close(&mut self) -> VlcResult<()> {
        if let Some(mut sys) = self.sys.take() {
            sys.context.close()?;
        }
        Ok(())
    }

    /// Mirrors `Write(sout_access_out_t *p_access, block_t *p_buffer)`.
    ///
    /// Writes each `VlcFrame` in the chain sequentially, flushing after each frame.
    /// On context error, clears the context error, releases any remaining frames,
    /// records a diagnostic, and returns the byte count written before the failure.
    pub fn write<I>(&mut self, blocks: I) -> usize
    where
        I: IntoIterator<Item = VlcFrame>,
    {
        let Some(sys) = self.sys.as_mut() else {
            return 0;
        };

        let mut written: usize = 0;
        let mut iter = blocks.into_iter();
        for block in &mut iter {
            let write_res = sys.context.write(&block.data);
            let flush_res = sys.context.flush();
            let ctx_err = sys.context.error();

            if ctx_err != 0 || write_res.is_err() || flush_res.is_err() {
                if ctx_err != 0 {
                    sys.context.clear_error();
                }
                let reason = match (write_res, flush_res) {
                    (Err(e), _) | (_, Err(e)) => e.to_string(),
                    _ => format!("avio error {ctx_err}"),
                };
                self.diagnostics
                    .push(format!("Wrote only {written} bytes: {reason}"));
                // Consume/release remaining blocks in the chain (`block_ChainRelease`).
                drop(iter);
                return written;
            }
            written += block.data.len();
        }
        written
    }

    /// Mirrors `OutSeek(sout_access_out_t *p_access, uint64_t i_pos)`.
    pub fn seek(&mut self, pos: u64) -> VlcResult<()> {
        let sys = self
            .sys
            .as_mut()
            .ok_or_else(|| VlcError::Generic("sout access is closed".to_string()))?;

        let pos_i64 = i64::try_from(pos)
            .map_err(|_| VlcError::Generic("seek offset exceeds i64::MAX".to_string()))?;
        sys.context
            .seek(pos_i64)
            .map(|_| ())
            .map_err(|e| VlcError::Generic(format!("OutSeek failed: {e}")))
    }

    /// Mirrors `OutControl(sout_access_out_t *p_access, int i_query, va_list args)`.
    pub fn control(&self, query: AccessOutQuery) -> VlcResult<AccessOutControlResult> {
        let _sys = self
            .sys
            .as_ref()
            .ok_or_else(|| VlcError::Generic("sout access is closed".to_string()))?;

        match query {
            AccessOutQuery::ControlsPace => Ok(AccessOutControlResult::ControlsPace(false)),
            AccessOutQuery::Unsupported(code) => Err(VlcError::Generic(format!(
                "unsupported sout control query {code}"
            ))),
        }
    }
}

impl Drop for AvioSoutAccess {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

/// Self-contained in-memory `AvioContext` implementation useful for pure-Rust
/// buffering, pipeline adapters, and deterministic unit verification.
#[derive(Debug, Clone)]
pub struct MemoryAvioContext {
    buffer: Vec<u8>,
    pos: usize,
    seekable: bool,
    can_pause: bool,
    paused: bool,
    unknown_size: bool,
    error_code: i32,
    closed: bool,
    interrupt_cb: Option<AvioInterruptCb>,
    fail_on_write_after: Option<usize>,
}

impl MemoryAvioContext {
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            buffer: data,
            pos: 0,
            seekable: true,
            can_pause: false,
            paused: false,
            unknown_size: false,
            error_code: 0,
            closed: false,
            interrupt_cb: None,
            fail_on_write_after: None,
        }
    }

    pub fn with_seekable(mut self, seekable: bool) -> Self {
        self.seekable = seekable;
        self
    }

    pub fn with_can_pause(mut self, can_pause: bool) -> Self {
        self.can_pause = can_pause;
        self
    }

    pub fn with_unknown_size(mut self, unknown_size: bool) -> Self {
        self.unknown_size = unknown_size;
        self
    }

    pub fn with_interrupt_cb(mut self, cb: Option<AvioInterruptCb>) -> Self {
        self.interrupt_cb = cb;
        self
    }

    pub fn with_fail_on_write_after(mut self, limit: usize) -> Self {
        self.fail_on_write_after = Some(limit);
        self
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    pub fn contents(&self) -> &[u8] {
        &self.buffer
    }

    fn check_interrupted(&self) -> VlcResult<()> {
        if url_interrupt_callback(self.interrupt_cb.as_ref()) != 0 {
            return Err(VlcError::Io("interrupted".to_string()));
        }
        if self.closed {
            return Err(VlcError::Io("context closed".to_string()));
        }
        Ok(())
    }
}

impl AvioContext for MemoryAvioContext {
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        self.check_interrupted()?;
        if self.pos >= self.buffer.len() {
            return Ok(0);
        }
        let avail = self.buffer.len() - self.pos;
        let to_copy = avail.min(buf.len());
        buf[..to_copy].copy_from_slice(&self.buffer[self.pos..self.pos + to_copy]);
        self.pos += to_copy;
        Ok(to_copy)
    }

    fn write(&mut self, data: &[u8]) -> VlcResult<()> {
        self.check_interrupted()?;
        if let Some(limit) = self.fail_on_write_after {
            if self.pos + data.len() > limit {
                self.error_code = -5; // EIO
                return Err(VlcError::Io("simulated write error".to_string()));
            }
        }
        let end = self.pos + data.len();
        if end > self.buffer.len() {
            self.buffer.resize(end, 0);
        }
        self.buffer[self.pos..end].copy_from_slice(data);
        self.pos = end;
        Ok(())
    }

    fn flush(&mut self) -> VlcResult<()> {
        self.check_interrupted()
    }

    fn seek(&mut self, offset: i64) -> VlcResult<i64> {
        self.check_interrupted()?;
        if !self.seekable || offset < 0 {
            return Err(VlcError::Io("seek unsupported or negative offset".to_string()));
        }
        let target = usize::try_from(offset)
            .map_err(|_| VlcError::InvalidArg("offset overflow".to_string()))?;
        if target > self.buffer.len() {
            return Err(VlcError::Io("seek past end of stream".to_string()));
        }
        self.pos = target;
        Ok(offset)
    }

    fn size(&self) -> i64 {
        if self.unknown_size {
            -1
        } else {
            i64::try_from(self.buffer.len()).unwrap_or(-1)
        }
    }

    fn is_seekable(&self) -> bool {
        self.seekable
    }

    fn can_pause(&self) -> bool {
        self.can_pause
    }

    fn pause(&mut self, paused: bool) -> VlcResult<()> {
        if !self.can_pause {
            return Err(VlcError::Unsupported("pause not supported".to_string()));
        }
        self.paused = paused;
        Ok(())
    }

    fn error(&self) -> i32 {
        self.error_code
    }

    fn clear_error(&mut self) {
        self.error_code = 0;
    }

    fn close(&mut self) -> VlcResult<()> {
        self.closed = true;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct MockOpener {
        known_options: &'static [&'static str],
        initial_data: Vec<u8>,
        seekable: bool,
        can_pause: bool,
        unknown_size: bool,
        fail_on_write_after: Option<usize>,
        last_url: Mutex<Option<String>>,
    }

    impl MockOpener {
        fn new(data: Vec<u8>) -> Self {
            Self {
                known_options: &["rtmp_live", "timeout"],
                initial_data: data,
                seekable: true,
                can_pause: true,
                unknown_size: false,
                fail_on_write_after: None,
                last_url: Mutex::new(None),
            }
        }
    }

    impl AvioOpener for MockOpener {
        fn open(
            &self,
            url: &str,
            _flags: AvioOpenFlags,
            interrupt_cb: Option<AvioInterruptCb>,
            options: &mut AvioDictionary,
        ) -> VlcResult<Box<dyn AvioContext>> {
            *self.last_url.lock().expect("lock") = Some(url.to_string());
            for &known in self.known_options {
                options.take(known);
            }
            let mut ctx = MemoryAvioContext::new(self.initial_data.clone())
                .with_seekable(self.seekable)
                .with_can_pause(self.can_pause)
                .with_unknown_size(self.unknown_size)
                .with_interrupt_cb(interrupt_cb);
            if let Some(limit) = self.fail_on_write_after {
                ctx = ctx.with_fail_on_write_after(limit);
            }
            Ok(Box::new(ctx))
        }
    }

    #[test]
    fn url_resolution_and_option_diagnostics() {
        assert_eq!(
            resolve_avio_url("avio", "https://example.com/stream.flv"),
            "https://example.com/stream.flv"
        );
        assert_eq!(
            resolve_avio_url("rtmp", "live.example.com/app/key"),
            "rtmp://live.example.com/app/key"
        );

        let mut cfg = AvioObjectConfig::for_input("rtmps", "host/app");
        cfg.set_var(
            CFG_AVIO_OPTIONS,
            VlcValue::String("rtmp_live=live, bogus_opt='123'".to_string()),
        );
        let opener = MockOpener::new(b"abcdef".to_vec());
        let access = AvioAccess::open(cfg, &opener).expect("open succeeds");

        assert_eq!(
            opener.last_url.lock().expect("lock").as_deref(),
            Some("rtmps://host/app")
        );
        assert!(access.diagnostics.iter().any(|d| d == "unknown option \"bogus_opt\""));
        assert!(!access.diagnostics.iter().any(|d| d.contains("rtmp_live")));
        assert!(access.diagnostics.iter().any(|d| d == "seekable, size=6"));
    }

    #[test]
    fn input_read_seek_eof_edge_case_and_control() {
        let mut cfg = AvioObjectConfig::for_input("avio", "mem://test");
        cfg.set_var("network-caching", VlcValue::Int(250));
        let opener = MockOpener::new(b"hello world".to_vec());
        let mut access = AvioAccess::open(cfg, &opener).expect("open");

        assert_eq!(
            access.control(StreamQuery::CanSeek).expect("can_seek"),
            StreamControlResult::Bool(true)
        );
        assert_eq!(
            access.control(StreamQuery::CanPause).expect("can_pause"),
            StreamControlResult::Bool(true)
        );
        assert_eq!(
            access.control(StreamQuery::CanControlPace).expect("pace"),
            StreamControlResult::Bool(true)
        );
        assert_eq!(
            access.control(StreamQuery::GetSize).expect("size"),
            StreamControlResult::Size(11)
        );
        assert_eq!(
            access.control(StreamQuery::GetPtsDelay).expect("pts_delay"),
            StreamControlResult::PtsDelay(vlc_tick_from_ms(250))
        );

        let mut buf = [0u8; 5];
        assert_eq!(access.read(&mut buf), 5);
        assert_eq!(&buf, b"hello");

        assert!(access.seek(6).is_ok());
        assert_eq!(access.read(&mut buf), 5);
        assert_eq!(&buf, b"world");

        // Seeking past INT64_MAX fails with error unless equal to size (impossible).
        assert!(access.seek((i64::MAX as u64) + 1).is_err());

        // Seeking to exact EOF when size >= 0 succeeds even if underlying seek fails.
        let mut unseekable = MockOpener::new(b"1234".to_vec());
        unseekable.seekable = false;
        let mut acc2 = AvioAccess::open(AvioObjectConfig::for_input("avio", "x"), &unseekable)
            .expect("open unseekable");
        assert!(acc2.seek(4).is_ok());
        assert!(acc2.seek(2).is_err());
    }

    #[test]
    fn interrupt_callback_aborts_read() {
        let cfg = AvioObjectConfig::for_input("avio", "mem://live");
        let killed = Arc::clone(&cfg.killed);
        let opener = MockOpener::new(b"payload".to_vec());
        let mut access = AvioAccess::open(cfg, &opener).expect("open");

        let mut buf = [0u8; 4];
        assert_eq!(access.read(&mut buf), 4);
        assert_eq!(&buf, b"payl");

        killed.store(true, Ordering::SeqCst);
        // C Read() clamps negative avio_read() error returns to 0.
        assert_eq!(access.read(&mut buf), 0);
    }

    #[test]
    fn sout_open_write_partial_error_and_control() {
        let cfg_missing_path = AvioObjectConfig::for_output("avio", None::<&str>);
        let opener = MockOpener::new(Vec::new());
        assert!(AvioSoutAccess::open(cfg_missing_path, &opener).is_err());

        let mut cfg = AvioObjectConfig::for_output("rtmp", Some("rtmp://out/live"));
        cfg.chain_cfg
            .insert("options".to_string(), "timeout=5000,bad=1".to_string());
        let mut fail_opener = MockOpener::new(Vec::new());
        fail_opener.fail_on_write_after = Some(6);

        let mut sout = AvioSoutAccess::open(cfg, &fail_opener).expect("sout open");
        assert!(sout.diagnostics.iter().any(|d| d == "unknown option \"bad\""));
        assert_eq!(
            sout.control(AccessOutQuery::ControlsPace).expect("pace"),
            AccessOutControlResult::ControlsPace(false)
        );
        assert!(sout.control(AccessOutQuery::Unsupported(99)).is_err());

        let frames = vec![
            VlcFrame::new(b"abcd".to_vec()),
            VlcFrame::new(b"efgh".to_vec()),
            VlcFrame::new(b"ijkl".to_vec()),
        ];
        // First frame (4 bytes) succeeds; second frame hits limit 6 -> returns 4.
        let written = sout.write(frames);
        assert_eq!(written, 4);
        assert!(sout.diagnostics.iter().any(|d| d.starts_with("Wrote only 4 bytes:")));
        assert!(sout.seek(0).is_ok());
    }
}
