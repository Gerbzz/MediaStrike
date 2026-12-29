//! Pure-Rust port of `videolan/vlc` `include/vlc_sout.h` — Stream output module interface.
//!
//! Upstream provenance: `videolan/vlc` `include/vlc_sout.h`
//! Copyright (C) 2002-2008 VLC authors and VideoLAN
//! Authors: Christophe Massiot, Laurent Aimar, Eric Petit, Jean-Paul Saman, Rémi Denis-Courmont.
//! Licensed under LGPL-2.1-or-later (and compatible GPL-2.0-or-later VLC builds).

use std::collections::VecDeque;
use std::fmt;

use crate::prelude::*;

/// Frame flag indicating a stream discontinuity / PCR reset (`VLC_FRAME_FLAG_DISCONTINUITY`).
pub const VLC_FRAME_FLAG_DISCONTINUITY: u32 = 0x0001;

/// Duration the multiplexer waits after the first stream is added before starting muxing
/// when `b_add_stream_any_time` is `false` (1.5 seconds).
pub const SOUT_MUX_ADD_STREAM_WAIT_TICKS: VlcTick = vlc_tick_from_ms(1500);

/// Single key/value option inside a `config_chain_t` node.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SoutConfigOption {
    pub name: String,
    pub value: Option<String>,
}

impl SoutConfigOption {
    pub fn new(name: impl Into<String>, value: Option<String>) -> Self {
        Self {
            name: name.into(),
            value,
        }
    }
}

/// Parsed module configuration node (`objname{option=*,option=*,...}`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SoutConfigNode {
    pub name: String,
    pub options: Vec<SoutConfigOption>,
}

impl SoutConfigNode {
    pub fn new(name: impl Into<String>, options: Vec<SoutConfigOption>) -> Self {
        Self {
            name: name.into(),
            options,
        }
    }

    pub fn option(&self, key: &str) -> Option<&str> {
        self.options
            .iter()
            .rev()
            .find(|opt| opt.name == key)
            .and_then(|opt| opt.value.as_deref())
    }
}

fn split_top_level(input: &str, delimiters: &[char]) -> VlcResult<Vec<String>> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut brace_depth: usize = 0;
    let mut quote: Option<char> = None;
    let mut escaped = false;

    for ch in input.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            continue;
        }
        if let Some(q) = quote {
            if ch == '\\' {
                current.push(ch);
                escaped = true;
            } else if ch == q {
                current.push(ch);
                quote = None;
            } else {
                current.push(ch);
            }
            continue;
        }

        match ch {
            '"' | '\'' => {
                quote = Some(ch);
                current.push(ch);
            }
            '{' => {
                brace_depth += 1;
                current.push(ch);
            }
            '}' => {
                if brace_depth == 0 {
                    return Err(VlcError::InvalidArg("unexpected '}' in config chain".into()));
                }
                brace_depth -= 1;
                current.push(ch);
            }
            _ if brace_depth == 0 && delimiters.contains(&ch) => {
                parts.push(std::mem::take(&mut current));
            }
            _ => current.push(ch),
        }
    }

    if escaped {
        return Err(VlcError::InvalidArg("trailing escape in config chain".into()));
    }
    if quote.is_some() {
        return Err(VlcError::InvalidArg("unterminated quote in config chain".into()));
    }
    if brace_depth != 0 {
        return Err(VlcError::InvalidArg("unterminated '{' in config chain".into()));
    }

    parts.push(current);
    Ok(parts)
}

fn unquote_value(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.len() >= 2 {
        let first = trimmed.as_bytes()[0] as char;
        let last = trimmed.as_bytes()[trimmed.len() - 1] as char;
        if (first == '"' && last == '"') || (first == '\'' && last == '\'') {
            let inner = &trimmed[1..trimmed.len() - 1];
            let mut out = String::with_capacity(inner.len());
            let mut escaped = false;
            for ch in inner.chars() {
                if escaped {
                    out.push(ch);
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else {
                    out.push(ch);
                }
            }
            if escaped {
                out.push('\\');
            }
            return out;
        }
    }
    trimmed.to_string()
}

/// Parses a single stream-output config node of the form `objname{option=*,option=*,...}`.
pub fn parse_sout_config_node(input: &str) -> VlcResult<SoutConfigNode> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(VlcError::InvalidArg("empty sout config node".into()));
    }

    let mut brace_idx = None;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (idx, ch) in trimmed.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if let Some(q) = quote {
            if ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '{' => {
                brace_idx = Some(idx);
                break;
            }
            '}' => {
                return Err(VlcError::InvalidArg("unexpected '}' before '{'".into()));
            }
            _ => {}
        }
    }

    let (name, body) = match brace_idx {
        Some(idx) => {
            let name = trimmed[..idx].trim();
            let rest = trimmed[idx..].trim();
            if !rest.ends_with('}') {
                return Err(VlcError::InvalidArg("missing closing '}' in sout config node".into()));
            }
            (name, Some(&rest[1..rest.len() - 1]))
        }
        None => (trimmed, None),
    };

    if name.is_empty() {
        return Err(VlcError::InvalidArg("missing module name in sout config node".into()));
    }

    let mut options = Vec::new();
    if let Some(opt_str) = body {
        let opt_trimmed = opt_str.trim();
        if !opt_trimmed.is_empty() {
            for raw_opt in split_top_level(opt_trimmed, &[',', ':'])? {
                let item = raw_opt.trim();
                if item.is_empty() {
                    continue;
                }
                if let Some((k, v)) = item.split_once('=') {
                    let key = k.trim();
                    if key.is_empty() {
                        return Err(VlcError::InvalidArg("empty option key in sout config".into()));
                    }
                    options.push(SoutConfigOption::new(key, Some(unquote_value(v))));
                } else {
                    options.push(SoutConfigOption::new(item, None));
                }
            }
        }
    }

    Ok(SoutConfigNode::new(name, options))
}

/// Parses a complete `"stream_out"` module chain (`module1{...}:module2{...}`).
pub fn parse_sout_config_chain(chain: &str) -> VlcResult<Vec<SoutConfigNode>> {
    let trimmed = chain.trim();
    if trimmed.is_empty() {
        return Err(VlcError::InvalidArg("empty sout module chain".into()));
    }
    let segments = split_top_level(trimmed, &[':'])?;
    let mut nodes = Vec::with_capacity(segments.len());
    for seg in segments {
        nodes.push(parse_sout_config_node(&seg)?);
    }
    Ok(nodes)
}

/// Elementary stream format descriptor (`es_format_t`) used by `sout` APIs.
#[derive(Debug, Clone, PartialEq)]
pub struct SoutEsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub id: i32,
    pub group: i32,
    pub bitrate: u32,
    pub profile: i32,
    pub level: i32,
    pub frame_rate: VlcRational,
    pub sample_rate: u32,
    pub channels: u32,
    pub width: u32,
    pub height: u32,
    pub language: Option<String>,
    pub description: Option<String>,
    pub extra: Vec<u8>,
}

impl Default for SoutEsFormat {
    fn default() -> Self {
        Self {
            cat: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            original_fourcc: VlcFourcc::default(),
            id: -1,
            group: 0,
            bitrate: 0,
            profile: -1,
            level: -1,
            frame_rate: VlcRational::default(),
            sample_rate: 0,
            channels: 0,
            width: 0,
            height: 0,
            language: None,
            description: None,
            extra: Vec::new(),
        }
    }
}

impl SoutEsFormat {
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            ..Self::default()
        }
    }
}

/// Subtitle/SPU highlight region descriptor (`vlc_spu_highlight_t`) for
/// `SOUT_STREAM_ID_SPU_HIGHLIGHT`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SoutSpuHighlight {
    pub x_start: i32,
    pub x_end: i32,
    pub y_start: i32,
    pub y_end: i32,
    pub palette: [u32; 4],
}

// ============================================================================
// Access output (`sout_access_out_t`, `access_out_query_e`)
// ============================================================================

/// Access output control queries (`enum access_out_query_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AccessOutQuery {
    /// `ACCESS_OUT_CONTROLS_PACE`: returns `bool`; if unsupported, assume `true`.
    ControlsPace,
    /// `ACCESS_OUT_CAN_SEEK`: returns `bool`; if unsupported, assume `false`.
    CanSeek,
}

/// Trait implementing raw output byte stream callbacks (`sout_access_out_t` operations).
pub trait SoutAccessOutOps: Send {
    fn seek(&mut self, pos: u64) -> VlcResult<()>;
    fn read(&mut self, frame: &mut VlcFrame) -> VlcResult<usize>;
    fn write(&mut self, frame: &VlcFrame) -> VlcResult<usize>;
    fn control(&mut self, query: AccessOutQuery) -> VlcResult<bool>;
}

/// In-memory seekable `SoutAccessOutOps` implementation useful for buffered sinks and tests.
#[derive(Debug, Clone)]
pub struct MemoryAccessOut {
    pub buffer: Vec<u8>,
    pub position: usize,
    pub controls_pace: bool,
    pub seekable: bool,
}

impl Default for MemoryAccessOut {
    fn default() -> Self {
        Self {
            buffer: Vec::new(),
            position: 0,
            controls_pace: true,
            seekable: true,
        }
    }
}

impl MemoryAccessOut {
    pub fn new(controls_pace: bool, seekable: bool) -> Self {
        Self {
            buffer: Vec::new(),
            position: 0,
            controls_pace,
            seekable,
        }
    }
}

impl SoutAccessOutOps for MemoryAccessOut {
    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        if !self.seekable {
            return Err(VlcError::Unsupported("access_out is not seekable".into()));
        }
        let target = usize::try_from(pos)
            .map_err(|_| VlcError::InvalidArg("seek position overflows usize".into()))?;
        if target > self.buffer.len() {
            self.buffer.resize(target, 0);
        }
        self.position = target;
        Ok(())
    }

    fn read(&mut self, frame: &mut VlcFrame) -> VlcResult<usize> {
        if self.position >= self.buffer.len() {
            frame.data.clear();
            return Ok(0);
        }
        let slice = &self.buffer[self.position..];
        frame.data.clear();
        frame.data.extend_from_slice(slice);
        self.position = self.buffer.len();
        Ok(frame.data.len())
    }

    fn write(&mut self, frame: &VlcFrame) -> VlcResult<usize> {
        let end = self
            .position
            .checked_add(frame.data.len())
            .ok_or(VlcError::NoMem)?;
        if end > self.buffer.len() {
            self.buffer.resize(end, 0);
        }
        self.buffer[self.position..end].copy_from_slice(&frame.data);
        self.position = end;
        Ok(frame.data.len())
    }

    fn control(&mut self, query: AccessOutQuery) -> VlcResult<bool> {
        match query {
            AccessOutQuery::ControlsPace => Ok(self.controls_pace),
            AccessOutQuery::CanSeek => Ok(self.seekable),
        }
    }
}

/// Stream output access_output (`struct sout_access_out_t`).
pub struct SoutAccessOut {
    pub access: String,
    pub path: String,
    pub cfg: Vec<SoutConfigOption>,
    ops: Box<dyn SoutAccessOutOps>,
}

impl fmt::Debug for SoutAccessOut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SoutAccessOut")
            .field("access", &self.access)
            .field("path", &self.path)
            .field("cfg", &self.cfg)
            .finish()
    }
}

impl SoutAccessOut {
    /// Creates a new stream output access (`sout_AccessOutNew`).
    pub fn new(
        access: impl Into<String>,
        path: impl Into<String>,
        cfg: Vec<SoutConfigOption>,
        ops: Box<dyn SoutAccessOutOps>,
    ) -> VlcResult<Self> {
        let access = access.into();
        if access.trim().is_empty() {
            return Err(VlcError::InvalidArg("access name must not be empty".into()));
        }
        Ok(Self {
            access,
            path: path.into(),
            cfg,
            ops,
        })
    }

    /// Seeks to byte offset `pos` (`sout_AccessOutSeek`).
    pub fn seek(&mut self, pos: u64) -> VlcResult<()> {
        self.ops.seek(pos)
    }

    /// Reads data into `frame` (`sout_AccessOutRead`).
    pub fn read(&mut self, frame: &mut VlcFrame) -> VlcResult<usize> {
        self.ops.read(frame)
    }

    /// Writes `frame` bytes to the output (`sout_AccessOutWrite`).
    pub fn write(&mut self, frame: &VlcFrame) -> VlcResult<usize> {
        self.ops.write(frame)
    }

    /// Dispatches an access output control query (`sout_AccessOutControl`).
    pub fn control(&mut self, query: AccessOutQuery) -> VlcResult<bool> {
        self.ops.control(query)
    }

    /// Mirrors `sout_AccessOutCanControlPace`: returns `true` if the control query fails.
    pub fn can_control_pace(&mut self) -> bool {
        self.control(AccessOutQuery::ControlsPace).unwrap_or(true)
    }

    /// Mirrors `ACCESS_OUT_CAN_SEEK` fallback: returns `false` if the control query fails.
    pub fn can_seek(&mut self) -> bool {
        self.control(AccessOutQuery::CanSeek).unwrap_or(false)
    }
}

// ============================================================================
// Multiplexer (`sout_mux_t`, `sout_mux_query_e`, `sout_input_t`)
// ============================================================================

/// Multiplexer control queries (`enum sout_mux_query_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SoutMuxQuery {
    /// `MUX_CAN_ADD_STREAM_WHILE_MUXING`: returns `SoutMuxControlValue::Bool`.
    CanAddStreamWhileMuxing,
    /// `MUX_GET_MIME`: returns `SoutMuxControlValue::Mime`.
    GetMime,
}

/// Typed result for [`SoutMuxQuery`] controls.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SoutMuxControlValue {
    Bool(bool),
    Mime(String),
}

/// Per-input elementary stream FIFO (`block_fifo_t` abstraction).
#[derive(Debug, Clone, Default)]
pub struct SoutBlockFifo {
    frames: VecDeque<VlcFrame>,
}

impl SoutBlockFifo {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, frame: VlcFrame) {
        self.frames.push_back(frame);
    }

    pub fn pop(&mut self) -> Option<VlcFrame> {
        self.frames.pop_front()
    }

    pub fn peek(&self) -> Option<&VlcFrame> {
        self.frames.front()
    }

    pub fn clear(&mut self) {
        self.frames.clear();
    }

    pub fn len(&self) -> usize {
        self.frames.len()
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    /// Returns the earliest timestamp (`dts` if valid, otherwise `pts`) at the FIFO head.
    pub fn earliest_timestamp(&self) -> Option<VlcTick> {
        let head = self.frames.front()?;
        if head.dts != VLC_TICK_INVALID {
            Some(head.dts)
        } else if head.pts != VLC_TICK_INVALID {
            Some(head.pts)
        } else {
            None
        }
    }
}

/// Multiplexer input stream (`struct sout_input_t`).
#[derive(Debug, Clone)]
pub struct SoutInput {
    pub id: u64,
    pub fmt: SoutEsFormat,
    pub fifo: SoutBlockFifo,
}

impl SoutInput {
    pub fn new(id: u64, fmt: SoutEsFormat) -> Self {
        Self {
            id,
            fmt,
            fifo: SoutBlockFifo::new(),
        }
    }
}

/// Trait implementing multiplexer callbacks (`pf_addstream`, `pf_delstream`, `pf_mux`, `pf_control`).
pub trait SoutMuxOps: Send {
    fn add_stream(&mut self, input: &SoutInput) -> VlcResult<()>;
    fn del_stream(&mut self, input: &SoutInput);
    fn mux(&mut self, inputs: &mut [SoutInput], access: &mut SoutAccessOut) -> VlcResult<()>;
    fn control(&mut self, query: SoutMuxQuery) -> VlcResult<SoutMuxControlValue>;
}

/// Stream output multiplexer (`struct sout_mux_t`).
pub struct SoutMux {
    pub mux_name: String,
    pub cfg: Vec<SoutConfigOption>,
    pub access: SoutAccessOut,
    pub inputs: Vec<SoutInput>,
    pub add_stream_any_time: bool,
    pub waiting_stream: bool,
    pub add_stream_start: VlcTick,
    next_input_id: u64,
    ops: Box<dyn SoutMuxOps>,
}

impl fmt::Debug for SoutMux {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SoutMux")
            .field("mux_name", &self.mux_name)
            .field("inputs_count", &self.inputs.len())
            .field("add_stream_any_time", &self.add_stream_any_time)
            .field("waiting_stream", &self.waiting_stream)
            .field("add_stream_start", &self.add_stream_start)
            .finish()
    }
}

impl SoutMux {
    /// Creates a new multiplexer (`sout_MuxNew`).
    pub fn new(
        access: SoutAccessOut,
        mux_name: impl Into<String>,
        cfg: Vec<SoutConfigOption>,
        mut ops: Box<dyn SoutMuxOps>,
    ) -> VlcResult<Self> {
        let mux_name = mux_name.into();
        if mux_name.trim().is_empty() {
            return Err(VlcError::InvalidArg("muxer name must not be empty".into()));
        }
        let add_stream_any_time = match ops.control(SoutMuxQuery::CanAddStreamWhileMuxing) {
            Ok(SoutMuxControlValue::Bool(v)) => v,
            _ => false,
        };

        Ok(Self {
            mux_name,
            cfg,
            access,
            inputs: Vec::new(),
            add_stream_any_time,
            waiting_stream: !add_stream_any_time,
            add_stream_start: VLC_TICK_INVALID,
            next_input_id: 1,
            ops,
        })
    }

    /// Adds an elementary stream to the muxer (`sout_MuxAddStream`).
    ///
    /// If `add_stream_any_time` is `false` and the initial wait window has ended,
    /// new streams are rejected.
    pub fn add_stream(&mut self, fmt: SoutEsFormat, now: VlcTick) -> VlcResult<u64> {
        if !self.add_stream_any_time && !self.waiting_stream {
            return Err(VlcError::Unsupported(
                "muxer does not support adding streams while muxing".into(),
            ));
        }

        let id = self.next_input_id;
        self.next_input_id += 1;

        let input = SoutInput::new(id, fmt);
        self.ops.add_stream(&input)?;

        if self.add_stream_start == VLC_TICK_INVALID && now != VLC_TICK_INVALID {
            self.add_stream_start = now;
        }
        self.inputs.push(input);
        Ok(id)
    }

    /// Removes an input stream from the muxer (`sout_MuxDeleteStream`).
    pub fn delete_stream(&mut self, input_id: u64) -> VlcResult<()> {
        let pos = self
            .inputs
            .iter()
            .position(|input| input.id == input_id)
            .ok_or_else(|| VlcError::NotFound(format!("mux input {input_id} not found")))?;
        let removed = self.inputs.remove(pos);
        self.ops.del_stream(&removed);
        Ok(())
    }

    /// Enqueues a frame on `input_id` and runs `pf_mux` when ready (`sout_MuxSendBuffer`).
    pub fn send_buffer(&mut self, input_id: u64, frame: VlcFrame, now: VlcTick) -> VlcResult<()> {
        let input = self
            .inputs
            .iter_mut()
            .find(|i| i.id == input_id)
            .ok_or_else(|| VlcError::NotFound(format!("mux input {input_id} not found")))?;
        input.fifo.push(frame);

        if self.waiting_stream
            && self.add_stream_start != VLC_TICK_INVALID
            && now != VLC_TICK_INVALID
            && now.saturating_sub(self.add_stream_start) >= SOUT_MUX_ADD_STREAM_WAIT_TICKS
        {
            self.waiting_stream = false;
        }

        if !self.waiting_stream {
            self.ops.mux(&mut self.inputs, &mut self.access)?;
        }

        Ok(())
    }

    /// Selects the input index with the earliest buffered timestamp when at least
    /// `min_ready` streams have queued frames (`sout_MuxGetStream`).
    pub fn get_stream(&self, min_ready: usize) -> Option<(usize, VlcTick)> {
        let non_empty = self.inputs.iter().filter(|i| !i.fifo.is_empty()).count();
        if self.inputs.is_empty() || non_empty < min_ready {
            return None;
        }

        let mut best: Option<(usize, VlcTick)> = None;
        for (idx, input) in self.inputs.iter().enumerate() {
            if input.fifo.is_empty() {
                continue;
            }
            let ts = input.fifo.earliest_timestamp().unwrap_or(VlcTick::MAX);
            match best {
                None => best = Some((idx, ts)),
                Some((_, best_ts)) if ts < best_ts => best = Some((idx, ts)),
                _ => {}
            }
        }
        best
    }

    /// Drops all buffered frames for `input_id` (`sout_MuxFlush`).
    pub fn flush(&mut self, input_id: u64) -> VlcResult<()> {
        let input = self
            .inputs
            .iter_mut()
            .find(|i| i.id == input_id)
            .ok_or_else(|| VlcError::NotFound(format!("mux input {input_id} not found")))?;
        input.fifo.clear();
        Ok(())
    }

    /// Forwards a multiplexer control query (`sout_MuxControl`).
    pub fn control(&mut self, query: SoutMuxQuery) -> VlcResult<SoutMuxControlValue> {
        self.ops.control(query)
    }

    /// Queries `MUX_CAN_ADD_STREAM_WHILE_MUXING`.
    pub fn can_add_stream_while_muxing(&mut self) -> bool {
        matches!(
            self.control(SoutMuxQuery::CanAddStreamWhileMuxing),
            Ok(SoutMuxControlValue::Bool(true))
        )
    }

    /// Queries `MUX_GET_MIME`.
    pub fn mime(&mut self) -> VlcResult<String> {
        match self.control(SoutMuxQuery::GetMime)? {
            SoutMuxControlValue::Mime(mime) => Ok(mime),
            SoutMuxControlValue::Bool(_) => {
                Err(VlcError::Generic("unexpected bool reply for MUX_GET_MIME".into()))
            }
        }
    }
}

// ============================================================================
// Stream output (`sout_stream_query_e`, `sout_stream_operations`, `sout_stream_t`)
// ============================================================================

/// Opaque elementary stream identifier returned by [`SoutStream::id_add`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct SoutStreamId(pub u64);

/// Stream output control query identifiers (`enum sout_stream_query_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SoutStreamQuery {
    /// `SOUT_STREAM_WANTS_SUBSTREAMS`
    WantsSubstreams,
    /// `SOUT_STREAM_ID_SPU_HIGHLIGHT`
    IdSpuHighlight,
    /// `SOUT_STREAM_IS_SYNCHRONOUS`
    IsSynchronous,
}

/// Typed stream output control requests passed to [`SoutStream::control`].
#[derive(Debug, Clone, PartialEq)]
pub enum SoutStreamControl {
    WantsSubstreams,
    IdSpuHighlight {
        id: SoutStreamId,
        highlight: SoutSpuHighlight,
    },
    IsSynchronous,
}

impl SoutStreamControl {
    pub const fn query(&self) -> SoutStreamQuery {
        match self {
            Self::WantsSubstreams => SoutStreamQuery::WantsSubstreams,
            Self::IdSpuHighlight { .. } => SoutStreamQuery::IdSpuHighlight,
            Self::IsSynchronous => SoutStreamQuery::IsSynchronous,
        }
    }
}

/// Typed reply from [`SoutStream::control`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoutStreamControlResult {
    Bool(bool),
    Ack,
}

/// Stream output module operations (`struct sout_stream_operations`).
pub trait SoutStreamOps: Send {
    /// Mandatory callback (`sout_StreamIdAdd`).
    fn add(
        &mut self,
        fmt: &SoutEsFormat,
        es_id: &str,
        next: Option<&mut SoutStream>,
    ) -> VlcResult<SoutStreamId>;

    /// Mandatory callback (`sout_StreamIdDel`).
    fn del(&mut self, id: SoutStreamId, next: Option<&mut SoutStream>);

    /// Mandatory callback (`sout_StreamIdSend`).
    fn send(
        &mut self,
        id: SoutStreamId,
        frame: VlcFrame,
        next: Option<&mut SoutStream>,
    ) -> VlcResult<()>;

    /// Optional callback (`sout_StreamControl`).
    fn control(
        &mut self,
        ctrl: SoutStreamControl,
        next: Option<&mut SoutStream>,
    ) -> VlcResult<SoutStreamControlResult> {
        match next {
            Some(n) => n.control(ctrl),
            None => Err(VlcError::Unsupported(format!(
                "stream control {:?} not implemented",
                ctrl.query()
            ))),
        }
    }

    /// Optional callback (`sout_StreamFlush`).
    fn flush(&mut self, id: SoutStreamId, next: Option<&mut SoutStream>) {
        if let Some(n) = next {
            n.flush(id);
        }
    }

    /// Optional callback (`sout_StreamSetPCR`).
    fn set_pcr(&mut self, pcr: VlcTick, next: Option<&mut SoutStream>) {
        if let Some(n) = next {
            n.set_pcr(pcr);
        }
    }

    /// Optional callback (`close`).
    fn close(&mut self) {}
}

/// Stream output chain node (`struct sout_stream_t`).
pub struct SoutStream {
    pub name: String,
    pub cfg: Vec<SoutConfigOption>,
    pub next: Option<Box<SoutStream>>,
    ops: Box<dyn SoutStreamOps>,
}

impl fmt::Debug for SoutStream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SoutStream")
            .field("name", &self.name)
            .field("cfg", &self.cfg)
            .field("has_next", &self.next.is_some())
            .finish()
    }
}

impl SoutStream {
    /// Allocates a single Stream Output object from a config string `"objname{opt=val,...}"`
    /// (`sout_StreamNew`).
    pub fn new(config: &str, ops: Box<dyn SoutStreamOps>) -> VlcResult<Self> {
        let node = parse_sout_config_node(config)?;
        Ok(Self {
            name: node.name,
            cfg: node.options,
            next: None,
            ops,
        })
    }

    /// Constructs a Stream Output node with an explicit next downstream stage.
    pub fn with_next(
        name: impl Into<String>,
        cfg: Vec<SoutConfigOption>,
        ops: Box<dyn SoutStreamOps>,
        next: Option<Box<SoutStream>>,
    ) -> Self {
        Self {
            name: name.into(),
            cfg,
            next,
            ops,
        }
    }

    /// Creates a complete `"stream_out"` module chain (`sout_StreamChainNew`).
    ///
    /// Chain format: `module1{option=*:option=*}[:module2{option=*:...}]`.
    /// Modules are instantiated starting from the last one and linked together.
    pub fn chain_new<F>(
        chain: &str,
        tail: Option<Box<SoutStream>>,
        mut factory: F,
    ) -> VlcResult<Box<SoutStream>>
    where
        F: FnMut(&SoutConfigNode, Option<&SoutStream>) -> VlcResult<Box<dyn SoutStreamOps>>,
    {
        let nodes = parse_sout_config_chain(chain)?;
        let mut current = tail;
        for node in nodes.into_iter().rev() {
            let ops = match factory(&node, current.as_deref()) {
                Ok(ops) => ops,
                Err(err) => {
                    if let Some(created) = current {
                        Self::chain_delete(created);
                    }
                    return Err(err);
                }
            };
            current = Some(Box::new(Self::with_next(
                node.name,
                node.options,
                ops,
                current,
            )));
        }
        current.ok_or_else(|| VlcError::InvalidArg("empty sout module chain".into()))
    }

    /// Closes and destroys every module in a stream output chain (`sout_StreamChainDelete`).
    pub fn chain_delete(mut stream: Box<SoutStream>) {
        loop {
            stream.ops.close();
            match stream.next.take() {
                Some(next) => stream = next,
                None => break,
            }
        }
    }

    /// Adds an elementary stream to the stream output (`sout_StreamIdAdd`).
    pub fn id_add(&mut self, fmt: &SoutEsFormat, es_id: &str) -> VlcResult<SoutStreamId> {
        if es_id.is_empty() {
            return Err(VlcError::InvalidArg("es_id must not be empty".into()));
        }
        self.ops.add(fmt, es_id, self.next.as_deref_mut())
    }

    /// Deletes an elementary stream from the stream output (`sout_StreamIdDel`).
    pub fn id_del(&mut self, id: SoutStreamId) {
        self.ops.del(id, self.next.as_deref_mut());
    }

    /// Passes a single frame to the stream output (`sout_StreamIdSend`).
    pub fn id_send(&mut self, id: SoutStreamId, frame: VlcFrame) -> VlcResult<()> {
        self.ops.send(id, frame, self.next.as_deref_mut())
    }

    /// Signals a flush of an ES to the stream output (`sout_StreamFlush`).
    pub fn flush(&mut self, id: SoutStreamId) {
        self.ops.flush(id, self.next.as_deref_mut());
    }

    /// Signals a PCR update to the stream output (`sout_StreamSetPCR`).
    pub fn set_pcr(&mut self, pcr: VlcTick) {
        self.ops.set_pcr(pcr, self.next.as_deref_mut());
    }

    /// Forwards a control request through the stream output chain (`sout_StreamControl`).
    pub fn control(&mut self, ctrl: SoutStreamControl) -> VlcResult<SoutStreamControlResult> {
        self.ops.control(ctrl, self.next.as_deref_mut())
    }

    /// Queries `SOUT_STREAM_WANTS_SUBSTREAMS`, returning `false` if the control fails.
    pub fn wants_substreams(&mut self) -> bool {
        matches!(
            self.control(SoutStreamControl::WantsSubstreams),
            Ok(SoutStreamControlResult::Bool(true))
        )
    }

    /// Mirrors `sout_StreamIsSynchronous`: returns `false` if the control fails.
    pub fn is_synchronous(&mut self) -> bool {
        matches!(
            self.control(SoutStreamControl::IsSynchronous),
            Ok(SoutStreamControlResult::Bool(true))
        )
    }

    /// Sends `SOUT_STREAM_ID_SPU_HIGHLIGHT` to select the displayed subtitle highlight.
    pub fn set_spu_highlight(
        &mut self,
        id: SoutStreamId,
        highlight: SoutSpuHighlight,
    ) -> VlcResult<()> {
        self.control(SoutStreamControl::IdSpuHighlight { id, highlight })?;
        Ok(())
    }
}

// ============================================================================
// Clock Bus (`vlc_sout_clock_bus`, `sout_Clock*`)
// ============================================================================

/// Per-ES stream output clock (`vlc_clock_t` created by `sout_ClockCreate`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SoutClock {
    pub id: u64,
    pub category: EsCategory,
    pub stream_id: i32,
    pub first_pcr: VlcTick,
    pub last_pcr: VlcTick,
}

/// Main clock bus coordinating PCR and ES clocks for a `sout_stream_t`
/// (`struct vlc_sout_clock_bus`).
#[derive(Debug, Clone)]
pub struct SoutClockBus {
    pub stream_name: String,
    pub first_pcr: VlcTick,
    pub current_pcr: VlcTick,
    next_clock_id: u64,
    clocks: Vec<SoutClock>,
}

impl SoutClockBus {
    /// Creates the main clock bus for a stream output (`sout_ClockMainCreate`).
    pub fn create(stream: &SoutStream) -> Self {
        Self {
            stream_name: stream.name.clone(),
            first_pcr: VLC_TICK_INVALID,
            current_pcr: VLC_TICK_INVALID,
            next_clock_id: 1,
            clocks: Vec::new(),
        }
    }

    /// Sets the initial PCR on the clock bus (`sout_ClockMainSetFirstPcr`).
    pub fn set_first_pcr(&mut self, pcr: VlcTick) {
        self.first_pcr = pcr;
        if self.current_pcr == VLC_TICK_INVALID {
            self.current_pcr = pcr;
        }
        for clock in &mut self.clocks {
            clock.first_pcr = pcr;
            if clock.last_pcr == VLC_TICK_INVALID {
                clock.last_pcr = pcr;
            }
        }
    }

    /// Updates the current PCR across the bus and registered child clocks.
    pub fn update_pcr(&mut self, pcr: VlcTick) {
        if self.first_pcr == VLC_TICK_INVALID {
            self.first_pcr = pcr;
        }
        self.current_pcr = pcr;
        for clock in &mut self.clocks {
            if clock.first_pcr == VLC_TICK_INVALID {
                clock.first_pcr = self.first_pcr;
            }
            clock.last_pcr = pcr;
        }
    }

    /// Creates a child clock for an elementary stream (`sout_ClockCreate`).
    pub fn create_clock(&mut self, fmt: &SoutEsFormat) -> SoutClock {
        let id = self.next_clock_id;
        self.next_clock_id += 1;
        let clock = SoutClock {
            id,
            category: fmt.cat,
            stream_id: fmt.id,
            first_pcr: self.first_pcr,
            last_pcr: self.current_pcr,
        };
        self.clocks.push(clock.clone());
        clock
    }

    /// Deletes a previously created child clock (`sout_ClockDelete`).
    pub fn delete_clock(&mut self, clock_id: u64) -> bool {
        if let Some(idx) = self.clocks.iter().position(|c| c.id == clock_id) {
            self.clocks.remove(idx);
            true
        } else {
            false
        }
    }

    pub fn clock_count(&self) -> usize {
        self.clocks.len()
    }
}

// ============================================================================
// Encoder & Announce Handler
// ============================================================================

/// Stream output encoder handle (`encoder_t` created by `sout_EncoderCreate`).
#[derive(Debug, Clone)]
pub struct SoutEncoder {
    pub fmt_in: SoutEsFormat,
    pub fmt_out: SoutEsFormat,
    pub extra_size: usize,
    pub opened: bool,
}

impl SoutEncoder {
    /// Creates an encoder descriptor (`sout_EncoderCreate`).
    pub fn create(extra_size: usize) -> Self {
        Self {
            fmt_in: SoutEsFormat::default(),
            fmt_out: SoutEsFormat::default(),
            extra_size,
            opened: false,
        }
    }
}

/// Registered SDP session descriptor (`session_descriptor_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SoutSessionDescriptor {
    pub id: u64,
    pub sdp: String,
    pub addr: String,
}

/// Registry managing SAP/SDP announcements (`sout_AnnounceRegisterSDP` / `sout_AnnounceUnRegister`).
#[derive(Debug, Default)]
pub struct SoutAnnounceRegistry {
    next_id: u64,
    sessions: Vec<SoutSessionDescriptor>,
}

impl SoutAnnounceRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers an SDP announcement for `addr` (`sout_AnnounceRegisterSDP`).
    pub fn register_sdp(&mut self, sdp: &str, addr: &str) -> VlcResult<SoutSessionDescriptor> {
        if sdp.trim().is_empty() {
            return Err(VlcError::InvalidArg("SDP payload must not be empty".into()));
        }
        if addr.trim().is_empty() {
            return Err(VlcError::InvalidArg("announce address must not be empty".into()));
        }
        self.next_id += 1;
        let desc = SoutSessionDescriptor {
            id: self.next_id,
            sdp: sdp.to_string(),
            addr: addr.to_string(),
        };
        self.sessions.push(desc.clone());
        Ok(desc)
    }

    /// Unregisters an SDP announcement (`sout_AnnounceUnRegister`).
    pub fn unregister(&mut self, session_id: u64) -> VlcResult<()> {
        let pos = self
            .sessions
            .iter()
            .position(|s| s.id == session_id)
            .ok_or_else(|| VlcError::NotFound(format!("session descriptor {session_id} not found")))?;
        self.sessions.remove(pos);
        Ok(())
    }

    pub fn active_sessions(&self) -> &[SoutSessionDescriptor] {
        &self.sessions
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct DummyMuxOps {
        mux_calls: std::sync::Arc<std::sync::atomic::AtomicUsize>,
        allow_late_add: bool,
    }

    impl SoutMuxOps for DummyMuxOps {
        fn add_stream(&mut self, _input: &SoutInput) -> VlcResult<()> {
            Ok(())
        }

        fn del_stream(&mut self, _input: &SoutInput) {}

        fn mux(&mut self, inputs: &mut [SoutInput], access: &mut SoutAccessOut) -> VlcResult<()> {
            self.mux_calls
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            for input in inputs {
                while let Some(frame) = input.fifo.pop() {
                    access.write(&frame)?;
                }
            }
            Ok(())
        }

        fn control(&mut self, query: SoutMuxQuery) -> VlcResult<SoutMuxControlValue> {
            match query {
                SoutMuxQuery::CanAddStreamWhileMuxing => {
                    Ok(SoutMuxControlValue::Bool(self.allow_late_add))
                }
                SoutMuxQuery::GetMime => Ok(SoutMuxControlValue::Mime("video/mp2t".into())),
            }
        }
    }

    struct PassThroughStream {
        tag: String,
        closed_log: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
        sync_flag: bool,
        pcrs: std::sync::Arc<std::sync::Mutex<Vec<VlcTick>>>,
    }

    impl SoutStreamOps for PassThroughStream {
        fn add(
            &mut self,
            fmt: &SoutEsFormat,
            es_id: &str,
            next: Option<&mut SoutStream>,
        ) -> VlcResult<SoutStreamId> {
            if let Some(n) = next {
                n.id_add(fmt, es_id)
            } else {
                Ok(SoutStreamId(fmt.id.max(1) as u64))
            }
        }

        fn del(&mut self, id: SoutStreamId, next: Option<&mut SoutStream>) {
            if let Some(n) = next {
                n.id_del(id);
            }
        }

        fn send(
            &mut self,
            id: SoutStreamId,
            frame: VlcFrame,
            next: Option<&mut SoutStream>,
        ) -> VlcResult<()> {
            if let Some(n) = next {
                n.id_send(id, frame)
            } else {
                Ok(())
            }
        }

        fn control(
            &mut self,
            ctrl: SoutStreamControl,
            next: Option<&mut SoutStream>,
        ) -> VlcResult<SoutStreamControlResult> {
            match ctrl {
                SoutStreamControl::IsSynchronous => {
                    Ok(SoutStreamControlResult::Bool(self.sync_flag))
                }
                other => match next {
                    Some(n) => n.control(other),
                    None => Err(VlcError::Unsupported("not implemented".into())),
                },
            }
        }

        fn set_pcr(&mut self, pcr: VlcTick, next: Option<&mut SoutStream>) {
            self.pcrs.lock().unwrap().push(pcr);
            if let Some(n) = next {
                n.set_pcr(pcr);
            }
        }

        fn close(&mut self) {
            self.closed_log.lock().unwrap().push(self.tag.clone());
        }
    }

    #[test]
    fn test_config_chain_parsing() {
        let chain = "transcode{vcodec=h264,vb=800}:standard{access=\"http\",mux=ts,dst=':8080/live'}";
        let nodes = parse_sout_config_chain(chain).expect("valid config chain");
        assert_eq!(nodes.len(), 2);
        assert_eq!(nodes[0].name, "transcode");
        assert_eq!(nodes[0].option("vcodec"), Some("h264"));
        assert_eq!(nodes[0].option("vb"), Some("800"));
        assert_eq!(nodes[1].name, "standard");
        assert_eq!(nodes[1].option("access"), Some("http"));
        assert_eq!(nodes[1].option("dst"), Some(":8080/live"));

        assert!(parse_sout_config_chain("").is_err());
        assert!(parse_sout_config_chain("std{access=file").is_err());
        assert!(parse_sout_config_chain("std{access='unclosed}").is_err());
    }

    #[test]
    fn test_access_out_defaults_and_io() {
        let mem = MemoryAccessOut::new(false, true);
        let mut ao = SoutAccessOut::new("file", "/tmp/out.ts", vec![], Box::new(mem)).unwrap();

        assert!(!ao.can_control_pace());
        assert!(ao.can_seek());

        let mut frame = VlcFrame::new(b"hello".to_vec());
        assert_eq!(ao.write(&frame).unwrap(), 5);
        ao.seek(0).unwrap();
        frame.data.clear();
        assert_eq!(ao.read(&mut frame).unwrap(), 5);
        assert_eq!(frame.data, b"hello");

        struct UnsupportedControlAccess;
        impl SoutAccessOutOps for UnsupportedControlAccess {
            fn seek(&mut self, _pos: u64) -> VlcResult<()> {
                Err(VlcError::Unsupported("no seek".into()))
            }
            fn read(&mut self, _frame: &mut VlcFrame) -> VlcResult<usize> {
                Ok(0)
            }
            fn write(&mut self, frame: &VlcFrame) -> VlcResult<usize> {
                Ok(frame.data.len())
            }
            fn control(&mut self, _query: AccessOutQuery) -> VlcResult<bool> {
                Err(VlcError::Unsupported("no control".into()))
            }
        }

        let mut fallback =
            SoutAccessOut::new("dummy", "-", vec![], Box::new(UnsupportedControlAccess)).unwrap();
        assert!(fallback.can_control_pace());
        assert!(!fallback.can_seek());
    }

    #[test]
    fn test_mux_wait_window_and_get_stream() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;

        let access =
            SoutAccessOut::new("memory", "mem://", vec![], Box::new(MemoryAccessOut::default()))
                .unwrap();
        let mux_calls = Arc::new(AtomicUsize::new(0));
        let ops = Box::new(DummyMuxOps {
            mux_calls: Arc::clone(&mux_calls),
            allow_late_add: false,
        });
        let mut mux = SoutMux::new(access, "ts", vec![], ops).unwrap();
        assert!(mux.waiting_stream);
        assert_eq!(mux.mime().unwrap(), "video/mp2t");

        let mut v_fmt = SoutEsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        v_fmt.id = 1;
        let mut a_fmt = SoutEsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"));
        a_fmt.id = 2;

        let t0 = VLC_TICK_0 + vlc_tick_from_sec(10);
        let v_id = mux.add_stream(v_fmt, t0).unwrap();
        let a_id = mux.add_stream(a_fmt.clone(), t0 + vlc_tick_from_ms(100)).unwrap();

        let mut f_v = VlcFrame::new(vec![1, 2, 3]);
        f_v.dts = t0 + vlc_tick_from_ms(200);
        let mut f_a = VlcFrame::new(vec![4, 5]);
        f_a.dts = t0 + vlc_tick_from_ms(50);

        // Before the 1.5s wait expires, frames stay buffered and muxer stays waiting.
        mux.send_buffer(v_id, f_v, t0 + vlc_tick_from_ms(300)).unwrap();
        mux.send_buffer(a_id, f_a, t0 + vlc_tick_from_ms(400)).unwrap();
        assert!(mux.waiting_stream);
        assert_eq!(mux_calls.load(Ordering::Relaxed), 0);
        assert_eq!(mux.get_stream(2), Some((1, t0 + vlc_tick_from_ms(50))));

        // Once 1.5s has elapsed since first stream was added, muxing starts and late adds fail.
        let mut f_v2 = VlcFrame::new(vec![6]);
        f_v2.dts = t0 + SOUT_MUX_ADD_STREAM_WAIT_TICKS;
        mux.send_buffer(v_id, f_v2, t0 + SOUT_MUX_ADD_STREAM_WAIT_TICKS)
            .unwrap();
        assert!(!mux.waiting_stream);
        assert_eq!(mux_calls.load(Ordering::Relaxed), 1);
        assert!(mux.add_stream(a_fmt, t0 + vlc_tick_from_sec(2)).is_err());
    }

    #[test]
    fn test_stream_chain_reverse_build_and_controls() {
        use std::sync::{Arc, Mutex};

        let created_order = Arc::new(Mutex::new(Vec::new()));
        let closed_order = Arc::new(Mutex::new(Vec::new()));
        let pcrs = Arc::new(Mutex::new(Vec::new()));

        let created_ref = Arc::clone(&created_order);
        let closed_ref = Arc::clone(&closed_order);
        let pcrs_ref = Arc::clone(&pcrs);

        let mut chain = SoutStream::chain_new("filter{mode=fast}:sink{dst=mem}", None, move |node, _| {
            created_ref.lock().unwrap().push(node.name.clone());
            Ok(Box::new(PassThroughStream {
                tag: node.name.clone(),
                closed_log: Arc::clone(&closed_ref),
                sync_flag: node.name == "filter",
                pcrs: Arc::clone(&pcrs_ref),
            }))
        })
        .unwrap();

        // Chain creation builds from last module to first.
        assert_eq!(*created_order.lock().unwrap(), vec!["sink", "filter"]);
        assert!(chain.is_synchronous());
        assert!(!chain.wants_substreams());

        let fmt = SoutEsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        let id = chain.id_add(&fmt, "video/0").unwrap();
        chain.set_pcr(VLC_TICK_0 + vlc_tick_from_ms(500));
        chain.id_send(id, VlcFrame::new(vec![0xAA, 0xBB])).unwrap();
        chain.flush(id);
        chain.id_del(id);

        assert_eq!(pcrs.lock().unwrap().len(), 2);

        SoutStream::chain_delete(chain);
        assert_eq!(*closed_order.lock().unwrap(), vec!["filter", "sink"]);
    }

    #[test]
    fn test_clock_bus_encoder_and_announce() {
        let sink = SoutStream::new(
            "dummy",
            Box::new(PassThroughStream {
                tag: "dummy".into(),
                closed_log: std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
                sync_flag: false,
                pcrs: std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
            }),
        )
        .unwrap();

        let mut bus = SoutClockBus::create(&sink);
        let fmt = SoutEsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"aac "));
        let clk = bus.create_clock(&fmt);
        assert_eq!(bus.clock_count(), 1);

        let first_pcr = VLC_TICK_0 + vlc_tick_from_sec(1);
        bus.set_first_pcr(first_pcr);
        assert_eq!(bus.first_pcr, first_pcr);
        assert!(bus.delete_clock(clk.id));
        assert_eq!(bus.clock_count(), 0);

        let enc = SoutEncoder::create(64);
        assert_eq!(enc.extra_size, 64);
        assert!(!enc.opened);

        let mut announce = SoutAnnounceRegistry::new();
        let desc = announce
            .register_sdp("v=0\r\no=- 0 0 IN IP4 127.0.0.1\r\n", "239.255.1.1")
            .unwrap();
        assert_eq!(announce.active_sessions().len(), 1);
        announce.unregister(desc.id).unwrap();
        assert!(announce.active_sessions().is_empty());
    }
}
