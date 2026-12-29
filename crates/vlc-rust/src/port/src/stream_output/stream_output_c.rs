//! Pure-Rust port of `videolan/vlc` `src/stream_output/stream_output.c`.
//!
//! Upstream provenance:
//! - Source file: `src/stream_output/stream_output.c` (and public/internal contracts in
//!   `include/vlc_sout.h`, `src/stream_output/stream_output.h`, `include/vlc_frame.h`).
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later), matching upstream VLC.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Frame discontinuity flag (`VLC_FRAME_FLAG_DISCONTINUITY` from `vlc_frame.h`).
pub const VLC_FRAME_FLAG_DISCONTINUITY: u32 = 0x0001;

/// Maximum valid tick value (`VLC_TICK_MAX`).
pub const VLC_TICK_MAX: VlcTick = i64::MAX;

/// Default mux caching duration in milliseconds (`sout-mux-caching`, 1.5 seconds).
pub const DEFAULT_SOUT_MUX_CACHING_MS: i64 = 1500;

/// Opaque elementary-stream identifier returned by `sout_StreamIdAdd`.
pub type SoutStreamId = u64;

/// Subtitle highlight geometry/palette data (`vlc_spu_highlight_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcSpuHighlight {
    pub x_start: i32,
    pub x_end: i32,
    pub y_start: i32,
    pub y_end: i32,
    pub palette: [u32; 4],
}

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
    pub bitrate: i32,
    pub extra: Vec<u8>,
    pub meta: VlcMeta,
}

impl EsFormat {
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            id: -1,
            bitrate: 0,
            extra: Vec::new(),
            meta: VlcMeta::new(),
        }
    }
}

/// Single key/value entry in a `config_chain_t` option list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigChainItem {
    pub name: String,
    pub value: Option<String>,
}

/// Parsed module configuration chain (`config_chain_t`).
pub type ConfigChain = Vec<ConfigChainItem>;

fn is_chain_space(b: u8) -> bool {
    b == b' ' || b == b'\t'
}

fn skip_chain_spaces(bytes: &[u8], mut idx: usize) -> usize {
    while idx < bytes.len() && is_chain_space(bytes[idx]) {
        idx += 1;
    }
    idx
}

fn skip_trailing_spaces(bytes: &[u8], start: usize, mut end: usize) -> usize {
    while end > start && is_chain_space(bytes[end - 1]) {
        end -= 1;
    }
    end
}

fn unescape_chain_value(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(&next) = chars.peek() {
                if next == '\'' || next == '"' || next == '\\' {
                    out.push(next);
                    chars.next();
                    continue;
                }
            }
        }
        out.push(c);
    }
    out
}

fn chain_get_end(bytes: &[u8], start: usize) -> usize {
    let mut idx = skip_chain_spaces(bytes, start);
    let open_quote: u8;

    loop {
        if idx >= bytes.len() || bytes[idx] == b',' || bytes[idx] == b'}' {
            return idx;
        }
        if bytes[idx] == b'{' || bytes[idx] == b'"' || bytes[idx] == b'\'' {
            open_quote = bytes[idx];
            break;
        }
        idx += 1;
    }

    let close_quote = if open_quote == b'{' { b'}' } else { open_quote };
    idx += 1;

    while idx < bytes.len() {
        if bytes[idx] == b'\\'
            && idx + 1 < bytes.len()
            && matches!(bytes[idx + 1], b'\'' | b'"' | b'\\')
        {
            idx += 2;
        } else if bytes[idx] == close_quote {
            return idx + 1;
        } else if bytes[idx] == b'{' && close_quote == b'}' {
            idx = chain_get_end(bytes, idx);
        } else {
            idx += 1;
        }
    }
    idx
}

fn chain_get_value(s: &str, start: usize) -> (Option<String>, usize) {
    let bytes = s.as_bytes();
    let keep_brackets = start < bytes.len() && bytes[start] == b'{';
    let mut p = start;
    if p < bytes.len() && bytes[p] == b'=' {
        p += 1;
    }

    let mut end = chain_get_end(bytes, p);
    if end > p {
        p = skip_chain_spaces(bytes, p);
    }

    let raw = if end <= p {
        None
    } else if bytes[p] == b'\'' || bytes[p] == b'"' || (!keep_brackets && bytes[p] == b'{') {
        let expected_close = if bytes[p] == b'{' { b'}' } else { bytes[p] };
        p += 1;
        if bytes[end - 1] != b'\'' && bytes[end - 1] == b'"' {
            end = skip_trailing_spaces(bytes, p, end);
        }
        if end > p && bytes[end - 1] == expected_close {
            end -= 1;
        }
        if end > p {
            Some(&s[p..end])
        } else {
            None
        }
    } else {
        end = skip_trailing_spaces(bytes, p, end);
        if end > p {
            Some(&s[p..end])
        } else {
            None
        }
    };

    (raw.map(unescape_chain_value), end)
}

fn config_chain_parse_options(s: &str, mut idx: usize) -> (ConfigChain, usize) {
    let bytes = s.as_bytes();
    let mut cfg = Vec::new();
    let mut first = true;

    loop {
        if !first && idx < bytes.len() {
            idx += 1;
        }
        idx = skip_chain_spaces(bytes, idx);
        first = false;

        let name_start = idx;
        while idx < bytes.len() && !matches!(bytes[idx], b'=' | b',' | b'{' | b'}' | b' ' | b'\t') {
            idx += 1;
        }
        let name_len = idx - name_start;

        if name_len > 0 {
            let name = s[name_start..idx].to_string();
            idx = skip_chain_spaces(bytes, idx);
            let value = if idx < bytes.len() && (bytes[idx] == b'=' || bytes[idx] == b'{') {
                let (val, next_idx) = chain_get_value(s, idx);
                idx = skip_chain_spaces(bytes, next_idx);
                val
            } else {
                None
            };
            cfg.push(ConfigChainItem { name, value });
        }

        if idx >= bytes.len() || bytes[idx] == b'}' {
            break;
        }
    }

    if idx < bytes.len() {
        idx += 1;
    }
    idx = skip_chain_spaces(bytes, idx);
    (cfg, idx)
}

/// Parses a VLC module chain specification (`name{k=v,...}:next`).
///
/// Mirrors `config_ChainCreate` in `src/config/chain.c`, returning
/// `(module_name, parsed_options, remaining_chain)`.
pub fn config_chain_create(chain: &str) -> (String, ConfigChain, Option<String>) {
    let bytes = chain.as_bytes();
    let start = skip_chain_spaces(bytes, 0);
    let mut idx = start;

    while idx < bytes.len() && !matches!(bytes[idx], b'{' | b':' | b' ' | b'\t') {
        idx += 1;
    }
    let name = chain[start..idx].to_string();

    idx = skip_chain_spaces(bytes, idx);
    let cfg = if idx < bytes.len() && bytes[idx] == b'{' {
        let (parsed, next_idx) = config_chain_parse_options(chain, idx);
        idx = next_idx;
        parsed
    } else {
        Vec::new()
    };

    let rest = if idx < bytes.len() && bytes[idx] == b':' {
        Some(chain[idx + 1..].to_string())
    } else {
        None
    };

    (name, cfg, rest)
}

/// Parsed Media Resource Locator (`mrl_t` in `src/stream_output/stream_output.c`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Mrl {
    pub access: String,
    pub way: String,
    pub name: String,
}

impl Mrl {
    /// Parses `mrl` into `(access, way, name)` following VLC's `mrl_Parse`.
    pub fn parse(mrl: &str) -> Self {
        Self::parse_with_platform(mrl, cfg!(windows))
    }

    /// Parses `mrl` with explicit Windows/OS2 drive-letter semantics (`X:...`).
    pub fn parse_with_platform(mrl: &str, treat_single_char_as_drive: bool) -> Self {
        let bytes = mrl.as_bytes();
        let mut idx = 0;

        while idx < bytes.len() && bytes[idx] != b':' {
            if bytes[idx] == b'{' {
                while idx < bytes.len() && bytes[idx] != b'}' {
                    idx += 1;
                }
                if idx < bytes.len() {
                    idx += 1;
                }
            } else {
                idx += 1;
            }
        }

        if treat_single_char_as_drive && idx == 1 && idx < bytes.len() {
            return Self {
                access: String::new(),
                way: String::new(),
                name: mrl.to_string(),
            };
        }

        if idx >= bytes.len() {
            return Self {
                access: String::new(),
                way: String::new(),
                name: mrl.to_string(),
            };
        }

        let prefix = &mrl[..idx];
        let mut after_colon = idx + 1;
        if after_colon + 1 < bytes.len()
            && bytes[after_colon] == b'/'
            && bytes[after_colon + 1] == b'/'
        {
            after_colon += 2;
        }
        let name = mrl[after_colon..].to_string();

        let pbytes = prefix.as_bytes();
        let mut pidx = 0;
        let access = if pbytes.is_empty() {
            String::new()
        } else if pbytes[0] == b'/' {
            pidx = 1;
            String::new()
        } else {
            let a_start = 0;
            while pidx < pbytes.len() && pbytes[pidx] != b'/' {
                if pbytes[pidx] == b'{' {
                    while pidx < pbytes.len() && pbytes[pidx] != b'}' {
                        pidx += 1;
                    }
                    if pidx < pbytes.len() {
                        pidx += 1;
                    }
                } else {
                    pidx += 1;
                }
            }
            let acc = prefix[a_start..pidx].to_string();
            if pidx < pbytes.len() && pbytes[pidx] == b'/' {
                pidx += 1;
            }
            acc
        };

        let way = if pidx >= pbytes.len() {
            String::new()
        } else {
            prefix[pidx..].to_string()
        };

        Self { access, way, name }
    }

    /// Clears all MRL fields (`mrl_Clean`).
    pub fn clean(&mut self) {
        self.access.clear();
        self.way.clear();
        self.name.clear();
    }
}

/// Converts a destination MRL/URL to a stream output chain string.
///
/// Mirrors `sout_stream_url_to_chain` in `src/stream_output/stream_output.c`.
pub fn sout_stream_url_to_chain(sout_display: bool, url: &str) -> String {
    let mut mrl = Mrl::parse(url);

    let mut is_rtp = matches!(mrl.access.as_str(), "dccp" | "sctp" | "tcp");
    if mrl.access == "rtp" {
        mrl.access = "udp".to_string();
        is_rtp = true;
    }

    let mut chain = if is_rtp {
        let port_sep = if mrl.name.starts_with('[') {
            mrl.name.find("]:").map(|pos| pos + 1)
        } else {
            mrl.name.find(':')
        };

        if let Some(colon) = port_sep {
            let dst = &mrl.name[..colon];
            let port = &mrl.name[colon + 1..];
            format!(
                "rtp{{mux=\"{}\",proto=\"{}\",dst=\"{}\",port=\"{}\"}}",
                mrl.way, mrl.access, dst, port
            )
        } else {
            format!(
                "rtp{{mux=\"{}\",proto=\"{}\",dst=\"{}\"}}",
                mrl.way, mrl.access, mrl.name
            )
        }
    } else {
        format!(
            "standard{{mux=\"{}\",access=\"{}\",dst=\"{}\"}}",
            mrl.way, mrl.access, mrl.name
        )
    };

    if sout_display {
        chain = format!("duplicate{{dst=display,dst={chain}}}");
    }

    mrl.clean();
    chain
}

/// Control queries for `sout_InputControl` (`enum sout_input_query_e`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoutInputQuery {
    SetSpuHighlight(VlcSpuHighlight),
}

/// Control queries for `sout_AccessOutControl` (`enum access_out_query_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AccessOutQuery {
    ControlsPace,
    CanSeek,
}

/// Control queries for `sout_MuxControl` (`enum sout_mux_query_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SoutMuxQuery {
    CanAddStreamWhileMuxing,
    GetMime,
}

/// Control commands for `sout_StreamControl` (`enum sout_stream_query_e`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoutStreamControlCmd {
    WantsSubstreams,
    IdSpuHighlight {
        id: SoutStreamId,
        highlight: VlcSpuHighlight,
    },
    IsSynchronous,
}

/// Capability requested when instantiating a stream-output module.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SoutModuleCap {
    Filter,
    Output,
}

/// Module factory provider used by `sout_AccessOutNew`, `sout_MuxNew`, and `sout_StreamChainNew`.
pub trait SoutModuleProvider {
    fn create_access_out(
        &self,
        access: &str,
        cfg: &ConfigChain,
        path: &str,
    ) -> Option<Box<dyn SoutAccessOutOps>>;

    fn create_mux(&self, mux: &str, cfg: &ConfigChain) -> Option<Box<dyn SoutMuxOps>>;

    fn create_stream(
        &self,
        cap: SoutModuleCap,
        name: &str,
        cfg: &ConfigChain,
        has_next: bool,
    ) -> Option<Box<dyn SoutStreamOps>>;
}

/// No-op provider returning `None` for all module lookups.
#[derive(Debug, Default, Copy, Clone)]
pub struct EmptyModuleProvider;

impl SoutModuleProvider for EmptyModuleProvider {
    fn create_access_out(
        &self,
        _access: &str,
        _cfg: &ConfigChain,
        _path: &str,
    ) -> Option<Box<dyn SoutAccessOutOps>> {
        None
    }

    fn create_mux(&self, _mux: &str, _cfg: &ConfigChain) -> Option<Box<dyn SoutMuxOps>> {
        None
    }

    fn create_stream(
        &self,
        _cap: SoutModuleCap,
        _name: &str,
        _cfg: &ConfigChain,
        _has_next: bool,
    ) -> Option<Box<dyn SoutStreamOps>> {
        None
    }
}

/// Operations implemented by an access-output module (`sout_access_out_t`).
pub trait SoutAccessOutOps: Send {
    fn seek(&mut self, _pos: u64) -> VlcResult<()> {
        Err(VlcError::Generic("access_out seek unsupported".to_string()))
    }

    fn read(&mut self, _buf: &mut [u8]) -> VlcResult<usize> {
        Err(VlcError::Generic("access_out read unsupported".to_string()))
    }

    fn write(&mut self, frame: VlcFrame) -> VlcResult<usize>;

    fn control(&mut self, _query: AccessOutQuery) -> VlcResult<VlcValue> {
        Err(VlcError::Generic(
            "access_out control unsupported".to_string(),
        ))
    }

    fn close(&mut self) {}
}

/// Access output instance (`sout_access_out_t`).
pub struct SoutAccessOut {
    pub access: String,
    pub path: String,
    pub cfg: ConfigChain,
    ops: Box<dyn SoutAccessOutOps>,
}

/// Allocates and opens a new access-output instance (`sout_AccessOutNew`).
pub fn sout_access_out_new(
    access_spec: &str,
    path: Option<&str>,
    provider: &dyn SoutModuleProvider,
) -> VlcResult<SoutAccessOut> {
    let (access, cfg, _next) = config_chain_create(access_spec);
    let path_str = path.unwrap_or("").to_string();

    let ops = provider
        .create_access_out(&access, &cfg, &path_str)
        .ok_or_else(|| VlcError::NotFound(format!("sout access `{access}`")))?;

    Ok(SoutAccessOut {
        access,
        path: path_str,
        cfg,
        ops,
    })
}

/// Closes and drops an access-output instance (`sout_AccessOutDelete`).
pub fn sout_access_out_delete(mut access: SoutAccessOut) {
    access.ops.close();
}

/// Seeks an access-output instance (`sout_AccessOutSeek`).
pub fn sout_access_out_seek(access: &mut SoutAccessOut, pos: u64) -> VlcResult<()> {
    access.ops.seek(pos)
}

/// Reads from an access-output instance (`sout_AccessOutRead`).
pub fn sout_access_out_read(access: &mut SoutAccessOut, buf: &mut [u8]) -> VlcResult<usize> {
    access.ops.read(buf)
}

/// Writes a block/frame to an access-output instance (`sout_AccessOutWrite`).
pub fn sout_access_out_write(access: &mut SoutAccessOut, frame: VlcFrame) -> VlcResult<usize> {
    access.ops.write(frame)
}

/// Sends a control query to an access-output instance (`sout_AccessOutControl`).
pub fn sout_access_out_control(
    access: &mut SoutAccessOut,
    query: AccessOutQuery,
) -> VlcResult<VlcValue> {
    access.ops.control(query)
}

/// Queries whether the access-output controls pacing (`sout_AccessOutCanControlPace`).
pub fn sout_access_out_can_control_pace(access: &mut SoutAccessOut) -> bool {
    match sout_access_out_control(access, AccessOutQuery::ControlsPace) {
        Ok(VlcValue::Bool(b)) => b,
        _ => true,
    }
}

/// Elementary stream input queued into a muxer (`sout_input_t`).
#[derive(Debug, Clone)]
pub struct SoutMuxInput {
    pub id: usize,
    pub fmt: EsFormat,
    pub fifo: VecDeque<VlcFrame>,
}

/// Operations implemented by a muxer module (`sout_mux_t`).
pub trait SoutMuxOps: Send {
    fn add_stream(&mut self, input: &SoutMuxInput) -> VlcResult<()>;
    fn del_stream(&mut self, input: &SoutMuxInput);
    fn mux(&mut self, inputs: &mut [SoutMuxInput], access: &mut SoutAccessOut) -> VlcResult<()>;
    fn control(&mut self, _query: SoutMuxQuery) -> VlcResult<VlcValue> {
        Err(VlcError::Generic("mux control unsupported".to_string()))
    }
    fn close(&mut self) {}
}

/// Stream output muxer instance (`sout_mux_t`).
pub struct SoutMux {
    pub mux: String,
    pub cfg: ConfigChain,
    pub access: SoutAccessOut,
    pub inputs: Vec<SoutMuxInput>,
    pub add_stream_any_time: bool,
    pub waiting_stream: bool,
    pub add_stream_start: VlcTick,
    pub mux_caching_ms: i64,
    next_input_id: usize,
    ops: Box<dyn SoutMuxOps>,
}

/// Creates a new muxer instance (`sout_MuxNew`).
pub fn sout_mux_new(
    access: SoutAccessOut,
    mux_spec: &str,
    provider: &dyn SoutModuleProvider,
) -> VlcResult<SoutMux> {
    let (mux, cfg, _next) = config_chain_create(mux_spec);
    let mut ops = provider
        .create_mux(&mux, &cfg)
        .ok_or_else(|| VlcError::NotFound(format!("sout mux `{mux}`")))?;

    let add_stream_any_time = matches!(
        ops.control(SoutMuxQuery::CanAddStreamWhileMuxing),
        Ok(VlcValue::Bool(true))
    );

    Ok(SoutMux {
        mux,
        cfg,
        access,
        inputs: Vec::new(),
        add_stream_any_time,
        waiting_stream: true,
        add_stream_start: VLC_TICK_INVALID,
        mux_caching_ms: DEFAULT_SOUT_MUX_CACHING_MS,
        next_input_id: 1,
        ops,
    })
}

/// Closes and deletes a muxer instance (`sout_MuxDelete`).
pub fn sout_mux_delete(mut mux: SoutMux) {
    mux.ops.close();
    sout_access_out_delete(mux.access);
}

/// Sends a control query to a muxer (`sout_MuxControl`).
pub fn sout_mux_control(mux: &mut SoutMux, query: SoutMuxQuery) -> VlcResult<VlcValue> {
    mux.ops.control(query)
}

/// Adds an elementary stream to a muxer (`sout_MuxAddStream`).
///
/// Returns the stable `SoutMuxInput::id` handle on success.
pub fn sout_mux_add_stream(mux: &mut SoutMux, fmt: &EsFormat) -> VlcResult<usize> {
    if !mux.add_stream_any_time && !mux.waiting_stream {
        return Err(VlcError::Generic(
            "cannot add a new stream while muxing to this format".to_string(),
        ));
    }

    let id = mux.next_input_id;
    mux.next_input_id += 1;

    let input = SoutMuxInput {
        id,
        fmt: fmt.clone(),
        fifo: VecDeque::new(),
    };
    mux.inputs.push(input);

    let last_idx = mux.inputs.len() - 1;
    if let Err(err) = mux.ops.add_stream(&mux.inputs[last_idx]) {
        mux.inputs.pop();
        return Err(err);
    }

    Ok(id)
}

/// Removes an elementary stream from a muxer (`sout_MuxDeleteStream`).
pub fn sout_mux_delete_stream(mux: &mut SoutMux, input_id: usize) -> VlcResult<()> {
    if mux.waiting_stream {
        mux.waiting_stream = false;
        mux.ops.mux(&mut mux.inputs, &mut mux.access)?;
    }

    if let Some(pos) = mux.inputs.iter().position(|inp| inp.id == input_id) {
        let removed = mux.inputs.remove(pos);
        mux.ops.del_stream(&removed);
    }
    Ok(())
}

/// Queues a frame into a muxer input and drives muxing once caching window elapses (`sout_MuxSendBuffer`).
pub fn sout_mux_send_buffer(
    mux: &mut SoutMux,
    input_id: usize,
    frame: VlcFrame,
) -> VlcResult<()> {
    let pos = mux
        .inputs
        .iter()
        .position(|inp| inp.id == input_id)
        .ok_or_else(|| VlcError::NotFound(format!("mux input {input_id}")))?;

    let mut dts = frame.dts;
    if dts == VLC_TICK_INVALID {
        dts = frame.pts;
    }
    mux.inputs[pos].fifo.push_back(frame);

    if mux.waiting_stream && dts != VLC_TICK_INVALID {
        let caching = vlc_tick_from_ms(mux.mux_caching_ms);
        if mux.add_stream_start == VLC_TICK_INVALID {
            mux.add_stream_start = dts;
        }
        if caching > 0 && dts.abs_diff(mux.add_stream_start) < caching as u64 {
            return Ok(());
        }
        mux.waiting_stream = false;
    }

    mux.ops.mux(&mut mux.inputs, &mut mux.access)
}

/// Empties queued frames for a muxer input (`sout_MuxFlush`).
pub fn sout_mux_flush(mux: &mut SoutMux, input_id: usize) {
    if let Some(input) = mux.inputs.iter_mut().find(|inp| inp.id == input_id) {
        input.fifo.clear();
    }
}

/// Selects the next input stream index in `mux.inputs` ready to be muxed (`sout_MuxGetStream`).
///
/// Returns `Some((input_index, earliest_dts))` or `None` if an essential stream has fewer than
/// `nb_blocks` queued frames (or no stream has enough blocks).
pub fn sout_mux_get_stream(mux: &SoutMux, nb_blocks: usize) -> Option<(usize, VlcTick)> {
    assert!(nb_blocks > 0, "sout_mux_get_stream requires nb_blocks > 0");

    let mut best_dts = VLC_TICK_MAX;
    let mut best_stream: Option<usize> = None;

    for (i, input) in mux.inputs.iter().enumerate() {
        if input.fifo.len() < nb_blocks {
            if !mux.add_stream_any_time && input.fmt.cat != EsCategory::Spu {
                return None;
            }
            continue;
        }

        if let Some(front) = input.fifo.front() {
            if front.dts < best_dts {
                best_stream = Some(i);
                best_dts = front.dts;
            }
        }
    }

    best_stream.map(|idx| (idx, best_dts))
}

/// Operations implemented by a stream-output filter or sink (`struct sout_stream_operations`).
pub trait SoutStreamOps: Send {
    fn add(
        &mut self,
        fmt: &EsFormat,
        es_id: &str,
        next: Option<&SoutStream>,
    ) -> Option<SoutStreamId>;

    fn del(&mut self, id: SoutStreamId, next: Option<&SoutStream>);

    fn send(
        &mut self,
        id: SoutStreamId,
        frame: VlcFrame,
        next: Option<&SoutStream>,
    ) -> VlcResult<()>;

    fn control(
        &mut self,
        _cmd: SoutStreamControlCmd,
        _next: Option<&SoutStream>,
    ) -> VlcResult<VlcValue> {
        Err(VlcError::Generic("sout stream control unsupported".to_string()))
    }

    fn flush(&mut self, _id: SoutStreamId, _next: Option<&SoutStream>) {}

    fn set_pcr(&mut self, _pcr: VlcTick, _next: Option<&SoutStream>) {}

    fn close(&mut self, _next: Option<&SoutStream>) {}
}

/// Stream output node (`sout_stream_t` + `struct sout_stream_private` lock).
pub struct SoutStream {
    pub name: String,
    pub cfg: ConfigChain,
    pub next: Option<Box<SoutStream>>,
    ops: Mutex<Option<Box<dyn SoutStreamOps>>>,
}

impl SoutStream {
    /// Allocates an empty stream output node (`sout_StreamNewEmpty`).
    pub fn new_empty(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            cfg: Vec::new(),
            next: None,
            ops: Mutex::new(None),
        }
    }

    /// Attaches or replaces the operations handler on an empty stream node.
    pub fn set_ops(&self, ops: Box<dyn SoutStreamOps>) {
        let mut guard = self.ops.lock().unwrap_or_else(|e| e.into_inner());
        *guard = Some(ops);
    }

    /// Adds an elementary stream (`sout_StreamIdAdd`).
    pub fn id_add(&self, fmt: &EsFormat, es_id: &str) -> Option<SoutStreamId> {
        debug_assert!(!es_id.is_empty());
        let mut guard = self.ops.lock().unwrap_or_else(|e| e.into_inner());
        guard
            .as_mut()
            .and_then(|ops| ops.add(fmt, es_id, self.next.as_deref()))
    }

    /// Deletes an elementary stream (`sout_StreamIdDel`).
    pub fn id_del(&self, id: SoutStreamId) {
        let mut guard = self.ops.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(ops) = guard.as_mut() {
            ops.del(id, self.next.as_deref());
        }
    }

    /// Sends a single frame through the stream output (`sout_StreamIdSend`).
    pub fn id_send(&self, id: SoutStreamId, frame: VlcFrame) -> VlcResult<()> {
        let mut guard = self.ops.lock().unwrap_or_else(|e| e.into_inner());
        match guard.as_mut() {
            Some(ops) => ops.send(id, frame, self.next.as_deref()),
            None => Err(VlcError::Generic("sout stream has no operations".to_string())),
        }
    }

    /// Flushes buffered data for an ES (`sout_StreamFlush`).
    pub fn flush(&self, id: SoutStreamId) {
        let mut guard = self.ops.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(ops) = guard.as_mut() {
            ops.flush(id, self.next.as_deref());
        }
    }

    /// Signals a PCR update (`sout_StreamSetPCR`).
    pub fn set_pcr(&self, pcr: VlcTick) {
        let mut guard = self.ops.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(ops) = guard.as_mut() {
            ops.set_pcr(pcr, self.next.as_deref());
        }
    }

    /// Forwards a control command (`sout_StreamControl` / `sout_StreamControlVa`).
    pub fn control(&self, cmd: SoutStreamControlCmd) -> VlcResult<VlcValue> {
        let mut guard = self.ops.lock().unwrap_or_else(|e| e.into_inner());
        match guard.as_mut() {
            Some(ops) => ops.control(cmd, self.next.as_deref()),
            None => Err(VlcError::Generic("sout stream has no operations".to_string())),
        }
    }

    /// Returns whether the stream output is input-paced (`sout_StreamIsSynchronous`).
    pub fn is_synchronous(&self) -> bool {
        matches!(
            self.control(SoutStreamControlCmd::IsSynchronous),
            Ok(VlcValue::Bool(true))
        )
    }

    fn close_self(&self) {
        let mut guard = self.ops.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(mut ops) = guard.take() {
            ops.close(self.next.as_deref());
        }
    }
}

/// Creates an empty `SoutStream` from a config string (`sout_StreamNew`).
pub fn sout_stream_new(config: &str) -> SoutStream {
    let (name, cfg, _leftover) = config_chain_create(config);
    SoutStream {
        name,
        cfg,
        next: None,
        ops: Mutex::new(None),
    }
}

/// Destroys a chain of stream-output modules from front to back (`sout_StreamChainDelete`).
///
/// If `stop_at_len` is `Some(tail_len)`, stops once the remaining tail has length `tail_len` and
/// returns that remaining tail (`end` parameter semantics). Otherwise closes and drops all nodes.
pub fn sout_stream_chain_delete(
    mut first: Option<Box<SoutStream>>,
    stop_at_len: Option<usize>,
) -> Option<Box<SoutStream>> {
    while let Some(mut node) = first {
        if let Some(target_len) = stop_at_len {
            if chain_len(&node) <= target_len {
                return Some(node);
            }
        }
        node.close_self();
        first = node.next.take();
    }
    None
}

fn chain_len(node: &SoutStream) -> usize {
    let mut len = 1;
    let mut cur = node.next.as_deref();
    while let Some(next) = cur {
        len += 1;
        cur = next.next.as_deref();
    }
    len
}

/// Creates a complete `stream_out` module chain (`sout_StreamChainNew`).
///
/// Modules are instantiated from back to front and linked via `next`. On failure, any
/// newly created front modules are destroyed in LIFO order.
pub fn sout_stream_chain_new(
    chain: &str,
    sink: Option<Box<SoutStream>>,
    provider: &dyn SoutModuleProvider,
) -> VlcResult<Option<Box<SoutStream>>> {
    sout_stream_chain_new_preserving_sink(chain, sink, provider).map_err(|(err, _)| err)
}

/// Creates a complete `stream_out` module chain, returning `sink` untouched on failure.
pub fn sout_stream_chain_new_preserving_sink(
    chain: &str,
    sink: Option<Box<SoutStream>>,
    provider: &dyn SoutModuleProvider,
) -> Result<Option<Box<SoutStream>>, (VlcError, Option<Box<SoutStream>>)> {
    if chain.is_empty() {
        return Ok(sink);
    }

    let mut segments: Vec<(String, ConfigChain)> = Vec::new();
    let mut parser = Some(chain.to_string());
    while let Some(current) = parser {
        let (name, cfg, rest) = config_chain_create(&current);
        segments.push((name, cfg));
        parser = rest;
    }

    let sink_len = sink.as_deref().map_or(0, chain_len);
    let mut front = sink;

    for (name, cfg) in segments.into_iter().rev() {
        let has_next = front.is_some();
        let cap = if has_next {
            SoutModuleCap::Filter
        } else {
            SoutModuleCap::Output
        };
        match provider.create_stream(cap, &name, &cfg, has_next) {
            Some(ops) => {
                front = Some(Box::new(SoutStream {
                    name,
                    cfg,
                    next: front,
                    ops: Mutex::new(Some(ops)),
                }));
            }
            None => {
                let remaining_sink = sout_stream_chain_delete(front, Some(sink_len));
                return Err((
                    VlcError::NotFound(format!("sout stream module `{name}`")),
                    remaining_sink,
                ));
            }
        }
    }

    Ok(front)
}

/// Creates a new stream output instance from a `#chain` or destination URL (`sout_NewInstance`).
pub fn sout_new_instance(
    sout_display: bool,
    dest: &str,
    provider: &dyn SoutModuleProvider,
) -> VlcResult<Box<SoutStream>> {
    let chain = if let Some(stripped) = dest.strip_prefix('#') {
        stripped.to_string()
    } else {
        sout_stream_url_to_chain(sout_display, dest)
    };

    match sout_stream_chain_new_preserving_sink(&chain, None, provider) {
        Ok(Some(stream)) => Ok(stream),
        Ok(None) => Err(VlcError::Generic(format!(
            "empty stream output chain `{chain}`"
        ))),
        Err((err, _)) => Err(err),
    }
}

/// Packetizer/input handle attached to a `SoutStream` (`sout_packetizer_input_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoutPacketizerInput {
    pub id: SoutStreamId,
    pub flushed: bool,
}

/// Adds an ES to `stream` and wraps it in a `SoutPacketizerInput` (`sout_InputNew`).
pub fn sout_input_new(
    stream: &SoutStream,
    fmt: &EsFormat,
    es_id: &str,
) -> VlcResult<SoutPacketizerInput> {
    if fmt.codec.0 == 0 {
        return Err(VlcError::InvalidArg("missing ES codec fourcc".to_string()));
    }
    let id = stream
        .id_add(fmt, es_id)
        .ok_or_else(|| VlcError::Generic(format!("failed to add output ES `{es_id}`")))?;
    Ok(SoutPacketizerInput { id, flushed: false })
}

/// Removes an ES from `stream` (`sout_InputDelete`).
pub fn sout_input_delete(stream: &SoutStream, input: SoutPacketizerInput) -> VlcResult<()> {
    stream.id_del(input.id);
    Ok(())
}

/// Sends a control command for a packetizer input (`sout_InputControl`).
pub fn sout_input_control(
    stream: &SoutStream,
    input: &SoutPacketizerInput,
    query: SoutInputQuery,
) -> VlcResult<VlcValue> {
    match query {
        SoutInputQuery::SetSpuHighlight(highlight) => {
            stream.control(SoutStreamControlCmd::IdSpuHighlight {
                id: input.id,
                highlight,
            })
        }
    }
}

/// Flushes `input` in `stream` and marks the next buffer as discontinuous (`sout_InputFlush`).
pub fn sout_input_flush(stream: &SoutStream, input: &mut SoutPacketizerInput) {
    stream.flush(input.id);
    input.flushed = true;
}

/// Sends a frame through `stream` for `input` (`sout_InputSendBuffer`).
pub fn sout_input_send_buffer(
    stream: &SoutStream,
    input: &mut SoutPacketizerInput,
    mut frame: VlcFrame,
) -> VlcResult<()> {
    if input.flushed {
        frame.flags |= VLC_FRAME_FLAG_DISCONTINUITY;
        input.flushed = false;
    }
    stream.id_send(input.id, frame)
}

/// Main clock state shared across a stream output clock bus (`vlc_clock_main_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SoutClockMain {
    pub first_pcr: VlcTick,
    pub system_start: VlcTick,
    pub reset_count: u64,
    pub slave_count: u64,
}

/// Slave clock handle (`vlc_clock_t`).
#[derive(Debug, Clone)]
pub struct VlcClock {
    pub id: u64,
    pub category: EsCategory,
    pub bus: Arc<Mutex<SoutClockMain>>,
}

impl PartialEq for VlcClock {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.category == other.category
            && Arc::ptr_eq(&self.bus, &other.bus)
    }
}

impl Eq for VlcClock {}

/// Stream output clock bus (`struct vlc_sout_clock_bus`).
#[derive(Debug)]
pub struct VlcSoutClockBus {
    pub bus: Arc<Mutex<SoutClockMain>>,
    pub input: VlcClock,
}

/// Creates a new stream output clock bus (`sout_ClockMainCreate`).
pub fn sout_clock_main_create() -> VlcSoutClockBus {
    let bus = Arc::new(Mutex::new(SoutClockMain {
        first_pcr: VLC_TICK_INVALID,
        system_start: VLC_TICK_INVALID,
        reset_count: 0,
        slave_count: 0,
    }));

    let input = {
        let mut guard = bus.lock().unwrap_or_else(|e| e.into_inner());
        guard.slave_count += 1;
        VlcClock {
            id: guard.slave_count,
            category: EsCategory::Unknown,
            bus: Arc::clone(&bus),
        }
    };

    VlcSoutClockBus { bus, input }
}

/// Deletes the stream output clock bus (`sout_ClockMainDelete`).
pub fn sout_clock_main_delete(bus: VlcSoutClockBus) {
    sout_clock_delete(bus.input);
}

/// Resets the clock bus and sets the first PCR (`sout_ClockMainSetFirstPcr`).
pub fn sout_clock_main_set_first_pcr(bus: &VlcSoutClockBus, system_now: VlcTick, pcr: VlcTick) {
    let mut guard = bus.bus.lock().unwrap_or_else(|e| e.into_inner());
    guard.reset_count += 1;
    guard.system_start = system_now;
    guard.first_pcr = pcr;
}

/// Creates a slave clock on `bus` for `fmt` (`sout_ClockCreate`).
pub fn sout_clock_create(bus: &VlcSoutClockBus, fmt: &EsFormat) -> VlcClock {
    let mut guard = bus.bus.lock().unwrap_or_else(|e| e.into_inner());
    guard.slave_count += 1;
    VlcClock {
        id: guard.slave_count,
        category: fmt.cat,
        bus: Arc::clone(&bus.bus),
    }
}

/// Releases a slave clock (`sout_ClockDelete`).
pub fn sout_clock_delete(clock: VlcClock) {
    drop(clock);
}

/// Stream output encoder descriptor (`encoder_t` created by `sout_EncoderCreate`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoutEncoder {
    pub object_name: &'static str,
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub threads: i32,
}

/// Creates an encoder object (`sout_EncoderCreate`).
pub fn sout_encoder_create() -> SoutEncoder {
    SoutEncoder {
        object_name: "encoder",
        fmt_in: EsFormat::default(),
        fmt_out: EsFormat::default(),
        threads: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    struct RecordingStreamOps {
        next_id: u64,
        received_flags: Arc<Mutex<Vec<u32>>>,
        pcr_log: Arc<Mutex<Vec<VlcTick>>>,
        closed_count: Arc<AtomicU64>,
        synchronous: bool,
    }

    impl SoutStreamOps for RecordingStreamOps {
        fn add(
            &mut self,
            _fmt: &EsFormat,
            _es_id: &str,
            next: Option<&SoutStream>,
        ) -> Option<SoutStreamId> {
            self.next_id += 1;
            let _ = next;
            Some(self.next_id)
        }

        fn del(&mut self, _id: SoutStreamId, _next: Option<&SoutStream>) {}

        fn send(
            &mut self,
            _id: SoutStreamId,
            frame: VlcFrame,
            _next: Option<&SoutStream>,
        ) -> VlcResult<()> {
            self.received_flags.lock().unwrap().push(frame.flags);
            Ok(())
        }

        fn control(
            &mut self,
            cmd: SoutStreamControlCmd,
            _next: Option<&SoutStream>,
        ) -> VlcResult<VlcValue> {
            match cmd {
                SoutStreamControlCmd::IsSynchronous => Ok(VlcValue::Bool(self.synchronous)),
                SoutStreamControlCmd::WantsSubstreams => Ok(VlcValue::Bool(false)),
                SoutStreamControlCmd::IdSpuHighlight { .. } => Ok(VlcValue::Void),
            }
        }

        fn set_pcr(&mut self, pcr: VlcTick, _next: Option<&SoutStream>) {
            self.pcr_log.lock().unwrap().push(pcr);
        }

        fn close(&mut self, _next: Option<&SoutStream>) {
            self.closed_count.fetch_add(1, Ordering::SeqCst);
        }
    }

    struct TestProvider {
        closed_count: Arc<AtomicU64>,
    }

    impl SoutModuleProvider for TestProvider {
        fn create_access_out(
            &self,
            _access: &str,
            _cfg: &ConfigChain,
            _path: &str,
        ) -> Option<Box<dyn SoutAccessOutOps>> {
            Some(Box::new(VecAccessOut::default()))
        }

        fn create_mux(&self, mux: &str, _cfg: &ConfigChain) -> Option<Box<dyn SoutMuxOps>> {
            if mux == "ts" {
                Some(Box::new(TestMuxOps::default()))
            } else {
                None
            }
        }

        fn create_stream(
            &self,
            _cap: SoutModuleCap,
            name: &str,
            _cfg: &ConfigChain,
            _has_next: bool,
        ) -> Option<Box<dyn SoutStreamOps>> {
            if name == "fail" {
                return None;
            }
            Some(Box::new(RecordingStreamOps {
                next_id: 0,
                received_flags: Arc::new(Mutex::new(Vec::new())),
                pcr_log: Arc::new(Mutex::new(Vec::new())),
                closed_count: Arc::clone(&self.closed_count),
                synchronous: name == "sync",
            }))
        }
    }

    #[derive(Default)]
    struct VecAccessOut {
        written: Vec<Vec<u8>>,
    }

    impl SoutAccessOutOps for VecAccessOut {
        fn write(&mut self, frame: VlcFrame) -> VlcResult<usize> {
            let len = frame.data.len();
            self.written.push(frame.data);
            Ok(len)
        }
    }

    #[derive(Default)]
    struct TestMuxOps {
        mux_calls: usize,
    }

    impl SoutMuxOps for TestMuxOps {
        fn add_stream(&mut self, _input: &SoutMuxInput) -> VlcResult<()> {
            Ok(())
        }

        fn del_stream(&mut self, _input: &SoutMuxInput) {}

        fn mux(
            &mut self,
            inputs: &mut [SoutMuxInput],
            access: &mut SoutAccessOut,
        ) -> VlcResult<()> {
            self.mux_calls += 1;
            for inp in inputs {
                while let Some(frame) = inp.fifo.pop_front() {
                    let _ = sout_access_out_write(access, frame)?;
                }
            }
            Ok(())
        }
    }

    #[test]
    fn test_mrl_parse_and_url_to_chain() {
        let mrl = Mrl::parse_with_platform("http/ts://0.0.0.0:8080/live.ts", false);
        assert_eq!(mrl.access, "http");
        assert_eq!(mrl.way, "ts");
        assert_eq!(mrl.name, "0.0.0.0:8080/live.ts");

        let win_mrl = Mrl::parse_with_platform(r"C:\media\out.mp4", true);
        assert_eq!(win_mrl.access, "");
        assert_eq!(win_mrl.way, "");
        assert_eq!(win_mrl.name, r"C:\media\out.mp4");

        let rtp_chain = sout_stream_url_to_chain(false, "rtp/ts://[fe80::1]:5004");
        assert_eq!(
            rtp_chain,
            "rtp{mux=\"ts\",proto=\"udp\",dst=\"[fe80::1]\",port=\"5004\"}"
        );

        let dup_chain = sout_stream_url_to_chain(true, "file/mkv:///tmp/out.mkv");
        assert_eq!(
            dup_chain,
            "duplicate{dst=display,dst=standard{mux=\"mkv\",access=\"file\",dst=\"/tmp/out.mkv\"}}"
        );
    }

    #[test]
    fn test_config_chain_and_stream_chain_lifecycle() {
        let (name, cfg, rest) =
            config_chain_create("transcode{vcodec=\"h264\",ab=128}:standard{access=file,dst=out.ts}");
        assert_eq!(name, "transcode");
        assert_eq!(cfg.len(), 2);
        assert_eq!(cfg[0].name, "vcodec");
        assert_eq!(cfg[0].value.as_deref(), Some("h264"));
        assert_eq!(cfg[1].name, "ab");
        assert_eq!(cfg[1].value.as_deref(), Some("128"));
        assert_eq!(rest.as_deref(), Some("standard{access=file,dst=out.ts}"));

        let closed = Arc::new(AtomicU64::new(0));
        let provider = TestProvider {
            closed_count: Arc::clone(&closed),
        };

        // Failure in front of an already-instantiated tail must close the tail in LIFO order.
        let err = sout_stream_chain_new_preserving_sink("fail:sync", None, &provider);
        assert!(err.is_err());
        assert_eq!(closed.load(Ordering::SeqCst), 1);

        let stream = sout_new_instance(false, "#sync:display", &provider).expect("chain builds");
        assert!(stream.is_synchronous());
        assert_eq!(stream.next.as_ref().map(|n| n.name.as_str()), Some("display"));
        sout_stream_chain_delete(Some(stream), None);
        assert_eq!(closed.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn test_input_flush_sets_discontinuity_flag() {
        let flags = Arc::new(Mutex::new(Vec::new()));
        let pcr_log = Arc::new(Mutex::new(Vec::new()));
        let stream = SoutStream::new_empty("test");
        stream.set_ops(Box::new(RecordingStreamOps {
            next_id: 0,
            received_flags: Arc::clone(&flags),
            pcr_log: Arc::clone(&pcr_log),
            closed_count: Arc::new(AtomicU64::new(0)),
            synchronous: false,
        }));

        let fmt = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        let mut input = sout_input_new(&stream, &fmt, "es/video/0").expect("input added");

        sout_input_send_buffer(&stream, &mut input, VlcFrame::new(vec![1, 2])).unwrap();
        sout_input_flush(&stream, &mut input);
        assert!(input.flushed);
        sout_input_send_buffer(&stream, &mut input, VlcFrame::new(vec![3, 4])).unwrap();
        assert!(!input.flushed);
        stream.set_pcr(vlc_tick_from_ms(40));

        assert_eq!(*flags.lock().unwrap(), vec![0, VLC_FRAME_FLAG_DISCONTINUITY]);
        assert_eq!(*pcr_log.lock().unwrap(), vec![vlc_tick_from_ms(40)]);
        sout_input_delete(&stream, input).unwrap();
    }

    #[test]
    fn test_mux_caching_and_get_stream_ordering() {
        let provider = TestProvider {
            closed_count: Arc::new(AtomicU64::new(0)),
        };
        let access = sout_access_out_new("file", Some("/tmp/test.ts"), &provider).unwrap();
        let mut mux = sout_mux_new(access, "ts", &provider).unwrap();
        mux.mux_caching_ms = 100;

        let vid_id =
            sout_mux_add_stream(&mut mux, &EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"mp4v"))).unwrap();
        let aud_id =
            sout_mux_add_stream(&mut mux, &EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"))).unwrap();

        let mut f1 = VlcFrame::new(vec![0xAA]);
        f1.dts = vlc_tick_from_ms(50);
        sout_mux_send_buffer(&mut mux, vid_id, f1).unwrap();
        assert!(mux.waiting_stream);

        let mut f2 = VlcFrame::new(vec![0xBB]);
        f2.dts = vlc_tick_from_ms(20);
        sout_mux_send_buffer(&mut mux, aud_id, f2).unwrap();
        assert!(mux.waiting_stream);

        // Audio has earlier DTS (20ms vs 50ms) and both streams have 1 block queued.
        assert_eq!(sout_mux_get_stream(&mux, 1), Some((1, vlc_tick_from_ms(20))));

        // Past the 100ms caching window from start (50ms -> 200ms), muxing triggers.
        let mut f3 = VlcFrame::new(vec![0xCC]);
        f3.dts = vlc_tick_from_ms(200);
        sout_mux_send_buffer(&mut mux, vid_id, f3).unwrap();
        assert!(!mux.waiting_stream);
        assert!(mux.inputs[0].fifo.is_empty());
        assert!(mux.inputs[1].fifo.is_empty());

        sout_mux_delete(mux);
    }

    #[test]
    fn test_clock_bus_lifecycle() {
        let bus = sout_clock_main_create();
        sout_clock_main_set_first_pcr(&bus, vlc_tick_from_sec(10), vlc_tick_from_ms(500));

        let fmt = EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"s16l"));
        let slave = sout_clock_create(&bus, &fmt);
        assert_eq!(slave.category, EsCategory::Audio);
        assert_eq!(slave, slave.clone());
        assert_ne!(slave, bus.input);
        {
            let guard = bus.bus.lock().unwrap();
            assert_eq!(guard.first_pcr, vlc_tick_from_ms(500));
            assert_eq!(guard.system_start, vlc_tick_from_sec(10));
            assert_eq!(guard.reset_count, 1);
            assert_eq!(guard.slave_count, 2);
        }
        sout_clock_delete(slave);
        sout_clock_main_delete(bus);
    }
}
