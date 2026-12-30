//! Pure-Rust port of `videolan/vlc` `modules/access/jack.c` (JACK audio input module).
//!
//! Upstream provenance:
//! - File: `modules/access/jack.c`
//! - Copyright (C) 2007-2008 VLC authors and VideoLAN
//! - Copyright (C) 2007 Société des arts technologiques
//! - Copyright (C) 2007 Savoir-faire Linux
//! - Authors: Arnaud Sala, Julien Plissonneau Duquene, Pierre-Luc Beaudoin
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::VecDeque;

use crate::prelude::*;

/// FourCC for 32-bit native-endian IEEE float PCM (`VLC_CODEC_FL32`).
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"fl32");

/// JACK default audio port type string (`JACK_DEFAULT_AUDIO_TYPE`).
pub const JACK_DEFAULT_AUDIO_TYPE: &str = "32 bit float mono audio";

/// Size in bytes of a single JACK audio sample (`sizeof(jack_default_audio_sample_t)`).
pub const JACK_SAMPLE_SIZE: usize = std::mem::size_of::<f32>();

/// Default number of input channels exposed when neither MRL nor config specifies channels.
pub const DEFAULT_JACK_CHANNELS: u32 = 2;

/// Minimum readable bytes required in the ringbuffer before `grab_jack` allocates a block.
pub const MIN_GRAB_BYTES: usize = 100;

/// Microseconds `GrabJack` sleeps when fewer than `MIN_GRAB_BYTES` are available.
pub const IDLE_SLEEP_TICKS: VlcTick = 1_000;

/// Default `live-caching` delay in milliseconds when not overridden.
pub const DEFAULT_LIVE_CACHING_MS: i64 = 300;

/// Module descriptor constants mirroring `vlc_module_begin () ... vlc_module_end ()`.
pub const MODULE_DESCRIPTION: &str = "JACK audio input";
pub const MODULE_CAPABILITY: &str = "access";
pub const MODULE_SCORE: i32 = 0;
pub const MODULE_SHORTNAME: &str = "JACK Input";
pub const MODULE_SHORTCUT: &str = "jack";

pub const CFG_USE_VLC_PACE: &str = "jack-input-use-vlc-pace";
pub const CFG_USE_VLC_PACE_TEXT: &str = "Pace";
pub const CFG_USE_VLC_PACE_LONGTEXT: &str =
    "Read the audio stream at VLC pace rather than Jack pace.";

pub const CFG_AUTO_CONNECT: &str = "jack-input-auto-connect";
pub const CFG_AUTO_CONNECT_TEXT: &str = "Auto connection";
pub const CFG_AUTO_CONNECT_LONGTEXT: &str =
    "Automatically connect VLC input ports to available output ports.";

pub const CFG_CHANNELS: &str = "jack-input-channels";
pub const CFG_CHANNELS_TEXT: &str = "Channels";
pub const CFG_CHANNELS_LONGTEXT: &str =
    "Number of input channels VLC should expose to the jack server.";

pub const CFG_PORTS: &str = "jack-input-ports";
pub const CFG_PORTS_TEXT: &str = "Ports";
pub const CFG_PORTS_LONGTEXT: &str =
    "Output ports in jack that VLC should read from, URI-encoded and separated with a comma.";

pub const CFG_LIVE_CACHING: &str = "live-caching";

/// JACK port direction/attribute flags (`JackPortFlags`).
pub mod jack_port_flags {
    pub const IS_INPUT: u32 = 0x01;
    pub const IS_OUTPUT: u32 = 0x02;
    pub const IS_PHYSICAL: u32 = 0x04;
    pub const CAN_MONITOR: u32 = 0x08;
    pub const IS_TERMINAL: u32 = 0x10;
}

/// JACK client open options (`jack_options_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum JackOptions {
    #[default]
    NullOption,
    NoStartServer,
    UseExactName,
    ServerName,
    LoadName,
    LoadInit,
    SessionID,
}

/// Handle representing a registered JACK port (`jack_port_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct JackPortHandle {
    pub id: usize,
    pub name: String,
    pub port_type: String,
    pub flags: u32,
}

/// Configuration options for the JACK input demuxer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackConfig {
    pub use_vlc_pace: bool,
    pub auto_connect: bool,
    pub channels: u32,
    pub ports: Option<String>,
    pub live_caching_ms: i64,
    pub client_pid: u32,
}

impl Default for JackConfig {
    fn default() -> Self {
        Self {
            use_vlc_pace: false,
            auto_connect: false,
            channels: 0,
            ports: None,
            live_caching_ms: DEFAULT_LIVE_CACHING_MS,
            client_pid: std::process::id(),
        }
    }
}

impl JackConfig {
    /// Parses VLC MRL location options (`var_LocationParse(..., "jack-input-")`).
    ///
    /// Accepts `:`-, `;`-, or `&`-separated `key=value` segments such as
    /// `"channels=2:ports=system%3Acapture_1,system%3Acapture_2:use-vlc-pace=true"`.
    pub fn apply_mrl_location(&mut self, location: &str) {
        let trimmed = location.strip_prefix("jack://").unwrap_or(location);
        for segment in trimmed.split([':', ';', '&']) {
            if segment.is_empty() {
                continue;
            }
            let (raw_key, raw_val) = match segment.split_once('=') {
                Some((k, v)) => (k.trim(), Some(v.trim())),
                None => (segment.trim(), None),
            };
            let key = raw_key.strip_prefix("jack-input-").unwrap_or(raw_key);
            match key {
                "channels" => {
                    if let Some(v) = raw_val {
                        if let Ok(ch) = v.parse::<u32>() {
                            self.channels = ch;
                        }
                    }
                }
                "ports" => {
                    if let Some(v) = raw_val {
                        self.ports = if v.is_empty() {
                            None
                        } else {
                            Some(v.to_string())
                        };
                    }
                }
                "use-vlc-pace" => {
                    self.use_vlc_pace = raw_val.map(parse_vlc_bool).unwrap_or(true);
                }
                "auto-connect" => {
                    self.auto_connect = raw_val.map(parse_vlc_bool).unwrap_or(true);
                }
                _ => {}
            }
        }
    }
}

fn parse_vlc_bool(s: &str) -> bool {
    matches!(
        s.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

/// Percent-decodes a URI component (`vlc_uri_decode_duplicate`).
pub fn uri_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_nibble(bytes[i + 1]), hex_nibble(bytes[i + 2])) {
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

const fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Computes `stdc_bit_floor(n)`: the largest power of 2 less than or equal to `n` (or `0` if `n == 0`).
pub const fn bit_floor(n: usize) -> usize {
    if n == 0 {
        0
    } else {
        1usize << (usize::BITS - 1 - n.leading_zeros())
    }
}

/// VLC `date_t` fractional timestamp accumulator preserving exact sample-to-tick alignment.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcDate {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl Default for VlcDate {
    fn default() -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num: 1,
            divider_den: 1,
            remainder: 0,
        }
    }
}

impl VlcDate {
    /// Initializes the date accumulator (`date_Init`).
    pub fn init(num: u32, den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num: num.max(1),
            divider_den: den,
            remainder: 0,
        }
    }

    /// Sets the current timestamp (`date_Set`).
    pub fn set(&mut self, new_date: VlcTick) {
        self.date = new_date;
        self.remainder = 0;
    }

    /// Returns the current timestamp (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Advances the timestamp by `count` samples (`date_Increment`) and returns the new tick.
    pub fn increment(&mut self, count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID {
            return VLC_TICK_INVALID;
        }
        let num = self.divider_num as i128;
        let total =
            (count as i128) * (CLOCK_FREQ as i128) * (self.divider_den as i128) + (self.remainder as i128);
        let delta_ticks = total / num;
        let rem = total % num;
        self.date = self.date.saturating_add(delta_ticks as VlcTick);
        self.remainder = rem as u32;
        self.date
    }
}

/// Output elementary stream descriptor matching `es_format_t` for `AUDIO_ES`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub channels: u32,
    pub rate: u32,
    pub bits_per_sample: u32,
    pub block_align: u32,
    pub bitrate: u64,
}

impl AudioEsFormat {
    pub fn new_fl32(channels: u32, sample_rate: u32) -> Self {
        let bits_per_sample = (JACK_SAMPLE_SIZE as u32) * 8;
        let block_align = bits_per_sample / 8;
        let bitrate = (sample_rate as u64) * (bits_per_sample as u64) * (channels as u64);
        Self {
            category: EsCategory::Audio,
            codec: VLC_CODEC_FL32,
            channels,
            rate: sample_rate,
            bits_per_sample,
            block_align,
            bitrate,
        }
    }
}

/// Byte-oriented ringbuffer mirroring `jack_ringbuffer_t`.
#[derive(Debug, Clone)]
pub struct JackRingBuffer {
    buf: Vec<u8>,
    read_pos: usize,
    write_pos: usize,
    len: usize,
}

impl JackRingBuffer {
    /// Creates a ringbuffer of `size` bytes (`jack_ringbuffer_create`).
    pub fn create(size: usize) -> VlcResult<Self> {
        if size == 0 {
            return Err(VlcError::InvalidArg("ringbuffer size must be > 0".into()));
        }
        Ok(Self {
            buf: vec![0u8; size],
            read_pos: 0,
            write_pos: 0,
            len: 0,
        })
    }

    pub fn capacity(&self) -> usize {
        self.buf.len()
    }

    /// Returns bytes available for reading (`jack_ringbuffer_read_space`).
    pub fn read_space(&self) -> usize {
        self.len
    }

    /// Returns bytes available for writing (`jack_ringbuffer_write_space`).
    pub fn write_space(&self) -> usize {
        self.buf.len() - self.len
    }

    /// Writes up to `src.len()` bytes (`jack_ringbuffer_write`) and returns bytes written.
    pub fn write(&mut self, src: &[u8]) -> usize {
        let to_write = src.len().min(self.write_space());
        if to_write == 0 {
            return 0;
        }
        let cap = self.buf.len();
        let first = to_write.min(cap - self.write_pos);
        self.buf[self.write_pos..self.write_pos + first].copy_from_slice(&src[..first]);
        let second = to_write - first;
        if second > 0 {
            self.buf[..second].copy_from_slice(&src[first..to_write]);
        }
        self.write_pos = (self.write_pos + to_write) % cap;
        self.len += to_write;
        to_write
    }

    /// Reads up to `dst.len()` bytes (`jack_ringbuffer_read`) and returns bytes read.
    pub fn read(&mut self, dst: &mut [u8]) -> usize {
        let to_read = dst.len().min(self.read_space());
        if to_read == 0 {
            return 0;
        }
        let cap = self.buf.len();
        let first = to_read.min(cap - self.read_pos);
        dst[..first].copy_from_slice(&self.buf[self.read_pos..self.read_pos + first]);
        let second = to_read - first;
        if second > 0 {
            dst[first..to_read].copy_from_slice(&self.buf[..second]);
        }
        self.read_pos = (self.read_pos + to_read) % cap;
        self.len -= to_read;
        to_read
    }

    /// Resets read/write pointers (`jack_ringbuffer_reset`).
    pub fn reset(&mut self) {
        self.read_pos = 0;
        self.write_pos = 0;
        self.len = 0;
    }
}

/// Abstract JACK client backend enabling pure-Rust execution and deterministic testing.
pub trait JackClientBackend {
    fn client_name(&self) -> &str;
    fn sample_rate(&self) -> u32;
    fn buffer_size(&self) -> u32;
    fn register_port(
        &mut self,
        name: &str,
        port_type: &str,
        flags: u32,
    ) -> VlcResult<JackPortHandle>;
    fn unregister_port(&mut self, port: &JackPortHandle) -> VlcResult<()>;
    fn activate(&mut self) -> VlcResult<()>;
    fn get_ports(
        &self,
        port_name_pattern: Option<&str>,
        type_name_pattern: Option<&str>,
        flags: u32,
    ) -> Vec<String>;
    fn connect(&mut self, source_port: &str, destination_port: &str) -> VlcResult<()>;
    fn get_port_buffer(&self, port: &JackPortHandle, nframes: u32) -> VlcResult<Vec<f32>>;
    fn close(&mut self);
}

/// In-memory pure-Rust JACK server/client implementation for headless operation and tests.
#[derive(Debug, Clone)]
pub struct InMemoryJackClient {
    name: String,
    sample_rate: u32,
    buffer_size: u32,
    active: bool,
    closed: bool,
    next_port_id: usize,
    ports: Vec<JackPortHandle>,
    connections: Vec<(String, String)>,
    port_buffers: Vec<(usize, Vec<f32>)>,
}

impl InMemoryJackClient {
    pub fn new(name: impl Into<String>, sample_rate: u32, buffer_size: u32) -> Self {
        Self {
            name: name.into(),
            sample_rate: sample_rate.max(1),
            buffer_size: buffer_size.max(1),
            active: false,
            closed: false,
            next_port_id: 1,
            ports: Vec::new(),
            connections: Vec::new(),
            port_buffers: Vec::new(),
        }
    }

    /// Registers an external output port (e.g., `"system:capture_1"`) on the virtual server.
    pub fn add_output_port(&mut self, full_name: impl Into<String>) -> JackPortHandle {
        let handle = JackPortHandle {
            id: self.next_port_id,
            name: full_name.into(),
            port_type: JACK_DEFAULT_AUDIO_TYPE.to_string(),
            flags: jack_port_flags::IS_OUTPUT | jack_port_flags::IS_PHYSICAL,
        };
        self.next_port_id += 1;
        self.ports.push(handle.clone());
        handle
    }

    /// Stages audio samples for a given registered input port ID for the next `process` cycle.
    pub fn set_port_samples(&mut self, port_id: usize, samples: Vec<f32>) {
        if let Some((_, buf)) = self.port_buffers.iter_mut().find(|(id, _)| *id == port_id) {
            *buf = samples;
        } else {
            self.port_buffers.push((port_id, samples));
        }
    }

    pub fn is_active(&self) -> bool {
        self.active && !self.closed
    }

    pub fn connections(&self) -> &[(String, String)] {
        &self.connections
    }
}

impl JackClientBackend for InMemoryJackClient {
    fn client_name(&self) -> &str {
        &self.name
    }

    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn buffer_size(&self) -> u32 {
        self.buffer_size
    }

    fn register_port(
        &mut self,
        name: &str,
        port_type: &str,
        flags: u32,
    ) -> VlcResult<JackPortHandle> {
        if self.closed {
            return Err(VlcError::Generic("JACK client is closed".into()));
        }
        let full_name = format!("{}:{name}", self.name);
        let handle = JackPortHandle {
            id: self.next_port_id,
            name: full_name,
            port_type: port_type.to_string(),
            flags,
        };
        self.next_port_id += 1;
        self.ports.push(handle.clone());
        Ok(handle)
    }

    fn unregister_port(&mut self, port: &JackPortHandle) -> VlcResult<()> {
        self.ports.retain(|p| p.id != port.id);
        self.port_buffers.retain(|(id, _)| *id != port.id);
        Ok(())
    }

    fn activate(&mut self) -> VlcResult<()> {
        if self.closed {
            return Err(VlcError::Generic("JACK client is closed".into()));
        }
        self.active = true;
        Ok(())
    }

    fn get_ports(
        &self,
        port_name_pattern: Option<&str>,
        type_name_pattern: Option<&str>,
        flags: u32,
    ) -> Vec<String> {
        self.ports
            .iter()
            .filter(|p| flags == 0 || (p.flags & flags) == flags)
            .filter(|p| match type_name_pattern {
                Some(pat) if !pat.is_empty() => simple_regex_match(pat, &p.port_type),
                _ => true,
            })
            .filter(|p| match port_name_pattern {
                Some(pat) if !pat.is_empty() => simple_regex_match(pat, &p.name),
                _ => true,
            })
            .map(|p| p.name.clone())
            .collect()
    }

    fn connect(&mut self, source_port: &str, destination_port: &str) -> VlcResult<()> {
        if !self.active {
            return Err(VlcError::Generic(
                "cannot connect ports before jack_activate".into(),
            ));
        }
        let src_exists = self.ports.iter().any(|p| p.name == source_port);
        let dst_exists = self.ports.iter().any(|p| p.name == destination_port);
        if !src_exists || !dst_exists {
            return Err(VlcError::NotFound(format!(
                "port connection not found: {source_port} -> {destination_port}"
            )));
        }
        let pair = (source_port.to_string(), destination_port.to_string());
        if !self.connections.contains(&pair) {
            self.connections.push(pair);
        }
        Ok(())
    }

    fn get_port_buffer(&self, port: &JackPortHandle, nframes: u32) -> VlcResult<Vec<f32>> {
        let count = nframes as usize;
        if let Some((_, samples)) = self.port_buffers.iter().find(|(id, _)| *id == port.id) {
            let mut out = Vec::with_capacity(count);
            if samples.len() >= count {
                out.extend_from_slice(&samples[..count]);
            } else {
                out.extend_from_slice(samples);
                out.resize(count, 0.0);
            }
            Ok(out)
        } else {
            Ok(vec![0.0; count])
        }
    }

    fn close(&mut self) {
        self.active = false;
        self.closed = true;
    }
}

/// Lightweight POSIX-subset regex matcher for `jack_get_ports` (`^`, `$`, `.`, `*`, `+`, `?`, `|`).
fn simple_regex_match(pattern: &str, text: &str) -> bool {
    pattern.split('|').any(|alt| {
        let anchored_start = alt.starts_with('^');
        let anchored_end = alt.ends_with('$');
        let core = alt
            .strip_prefix('^')
            .unwrap_or(alt)
            .strip_suffix('$')
            .unwrap_or_else(|| alt.strip_prefix('^').unwrap_or(alt));
        let pat: Vec<char> = core.chars().collect();
        let txt: Vec<char> = text.chars().collect();
        if anchored_start {
            match_here(&pat, &txt, anchored_end)
        } else {
            (0..=txt.len()).any(|start| match_here(&pat, &txt[start..], anchored_end))
        }
    })
}

fn match_here(pat: &[char], txt: &[char], anchored_end: bool) -> bool {
    if pat.is_empty() {
        return !anchored_end || txt.is_empty();
    }
    if pat.len() >= 2 && pat[1] == '*' {
        return match_repeat(pat[0], &pat[2..], txt, 0, anchored_end);
    }
    if pat.len() >= 2 && pat[1] == '+' {
        return match_repeat(pat[0], &pat[2..], txt, 1, anchored_end);
    }
    if pat.len() >= 2 && pat[1] == '?' {
        if !txt.is_empty() && char_matches(pat[0], txt[0]) && match_here(&pat[2..], &txt[1..], anchored_end) {
            return true;
        }
        return match_here(&pat[2..], txt, anchored_end);
    }
    if pat[0] == '\\' && pat.len() >= 2 {
        return !txt.is_empty()
            && pat[1] == txt[0]
            && match_here(&pat[2..], &txt[1..], anchored_end);
    }
    !txt.is_empty()
        && char_matches(pat[0], txt[0])
        && match_here(&pat[1..], &txt[1..], anchored_end)
}

fn match_repeat(
    c: char,
    rest_pat: &[char],
    txt: &[char],
    min_count: usize,
    anchored_end: bool,
) -> bool {
    let mut max_match = 0;
    while max_match < txt.len() && char_matches(c, txt[max_match]) {
        max_match += 1;
    }
    if max_match < min_count {
        return false;
    }
    for count in (min_count..=max_match).rev() {
        if match_here(rest_pat, &txt[count..], anchored_end) {
            return true;
        }
    }
    false
}

const fn char_matches(p: char, t: char) -> bool {
    p == '.' || p == t
}

/// Demuxer control queries supported by `Control` in `modules/access/jack.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxQuery {
    CanPause,
    CanSeek,
    SetPauseState(bool),
    CanControlPace,
    GetPtsDelay,
    GetTime,
    Unsupported(i32),
}

/// Response returned by `JackDemux::control`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxControlResponse {
    Ack,
    Bool(bool),
    Tick(VlcTick),
}

/// Output packet plus its PCR timestamp emitted by `JackDemux::demux`.
#[derive(Debug, Clone, PartialEq)]
pub struct DemuxOutput {
    pub pcr: VlcTick,
    pub frame: VlcFrame,
}

/// Result of a single `Process` audio callback cycle.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ProcessStatus {
    Ok { frames_written: u32 },
    BufferOverflow { frames_written: u32 },
}

/// Internal state of the JACK audio input demuxer (`demux_sys_t`).
pub struct JackDemux<B: JackClientBackend> {
    pub config: JackConfig,
    pub es_format: AudioEsFormat,
    pub pts: VlcDate,
    pub client: B,
    pub input_ports: Vec<JackPortHandle>,
    pub ringbuffer: JackRingBuffer,
    pub jack_buffer_size: u32,
    pub jack_sample_rate: u32,
    pub jack_sample_size: usize,
    pub matched_ports: Vec<String>,
    pub emitted_queue: VecDeque<DemuxOutput>,
    closed: bool,
}

impl<B: JackClientBackend> JackDemux<B> {
    /// Opens and configures the JACK client, registers input ports, connects requested
    /// output ports, and initializes the output `AUDIO_ES` format (`Open`).
    pub fn open(mut client: B, mut config: JackConfig) -> VlcResult<Self> {
        let matched_ports = if let Some(ref ports_expr) = config.ports {
            let found = port_finder(&client, ports_expr);
            if config.channels == 0 {
                config.channels = found.len() as u32;
            }
            found
        } else {
            Vec::new()
        };

        if config.channels == 0 {
            config.channels = DEFAULT_JACK_CHANNELS;
        }

        let sample_rate = client.sample_rate();
        let buffer_size = client.buffer_size();
        let ring_bytes = (config.channels as usize)
            .checked_mul(sample_rate as usize)
            .and_then(|n| n.checked_mul(JACK_SAMPLE_SIZE))
            .ok_or(VlcError::NoMem)?;

        let ringbuffer = match JackRingBuffer::create(ring_bytes) {
            Ok(rb) => rb,
            Err(e) => {
                client.close();
                return Err(e);
            }
        };

        let mut input_ports = Vec::with_capacity(config.channels as usize);
        for i in 0..config.channels {
            let port_name = format!("vlc_in_{}", i + 1);
            match client.register_port(
                &port_name,
                JACK_DEFAULT_AUDIO_TYPE,
                jack_port_flags::IS_INPUT,
            ) {
                Ok(handle) => input_ports.push(handle),
                Err(e) => {
                    for p in &input_ports {
                        let _ = client.unregister_port(p);
                    }
                    client.close();
                    return Err(e);
                }
            }
        }

        if let Err(e) = client.activate() {
            for p in &input_ports {
                let _ = client.unregister_port(p);
            }
            client.close();
            return Err(e);
        }

        if config.ports.is_some() {
            for (j, src_port) in matched_ports.iter().enumerate() {
                let dst_idx = j % (config.channels as usize);
                let _ = client.connect(src_port, &input_ports[dst_idx].name);
            }
        } else if config.auto_connect {
            let out_ports = client.get_ports(None, None, jack_port_flags::IS_OUTPUT);
            for (j, src_port) in out_ports.iter().enumerate() {
                let dst_idx = j % (config.channels as usize);
                let _ = client.connect(src_port, &input_ports[dst_idx].name);
            }
        }

        let es_format = AudioEsFormat::new_fl32(config.channels, sample_rate);
        let mut pts = VlcDate::init(es_format.rate, 1);
        pts.set(VLC_TICK_0);

        Ok(Self {
            config,
            es_format,
            pts,
            client,
            input_ports,
            ringbuffer,
            jack_buffer_size: buffer_size,
            jack_sample_rate: sample_rate,
            jack_sample_size: JACK_SAMPLE_SIZE,
            matched_ports,
            emitted_queue: VecDeque::new(),
            closed: false,
        })
    }

    /// Generates the canonical VLC JACK client name (`"vlc-input-<pid>"`).
    pub fn format_client_name(pid: u32) -> String {
        format!("vlc-input-{pid}")
    }

    /// Handles demuxer control queries (`Control`).
    pub fn control(&self, query: DemuxQuery) -> VlcResult<DemuxControlResponse> {
        match query {
            DemuxQuery::CanPause | DemuxQuery::CanSeek => Ok(DemuxControlResponse::Bool(true)),
            DemuxQuery::SetPauseState(_) => Ok(DemuxControlResponse::Ack),
            DemuxQuery::CanControlPace => {
                Ok(DemuxControlResponse::Bool(self.config.use_vlc_pace))
            }
            DemuxQuery::GetPtsDelay => Ok(DemuxControlResponse::Tick(vlc_tick_from_ms(
                self.config.live_caching_ms,
            ))),
            DemuxQuery::GetTime => Ok(DemuxControlResponse::Tick(self.pts.get())),
            DemuxQuery::Unsupported(code) => Err(VlcError::Unsupported(format!(
                "unsupported JACK demux query: {code}"
            ))),
        }
    }

    /// Executes the JACK audio process callback (`Process`), pulling `nframes` per
    /// registered input port from the backend and interlacing them into the ringbuffer.
    pub fn process(&mut self, nframes: u32) -> VlcResult<ProcessStatus> {
        let mut channel_buffers = Vec::with_capacity(self.input_ports.len());
        for port in &self.input_ports {
            channel_buffers.push(self.client.get_port_buffer(port, nframes)?);
        }
        let refs: Vec<&[f32]> = channel_buffers.iter().map(Vec::as_slice).collect();
        Ok(self.process_buffers(nframes, &refs))
    }

    /// Interlaces caller-supplied per-channel float slices directly into the ringbuffer.
    pub fn process_buffers(&mut self, nframes: u32, channel_buffers: &[&[f32]]) -> ProcessStatus {
        let channels = self.config.channels as usize;
        for j in 0..(nframes as usize) {
            for ch in 0..channels {
                if self.ringbuffer.write_space() < self.jack_sample_size {
                    return ProcessStatus::BufferOverflow {
                        frames_written: j as u32,
                    };
                }
                let sample = channel_buffers
                    .get(ch)
                    .and_then(|buf| buf.get(j))
                    .copied()
                    .unwrap_or(0.0);
                let _ = self.ringbuffer.write(&sample.to_ne_bytes());
            }
        }
        ProcessStatus::Ok {
            frames_written: nframes,
        }
    }

    /// Reads interleaved audio from the ringbuffer as a power-of-two sized `VlcFrame` (`GrabJack`).
    ///
    /// Returns `None` without blocking when fewer than `MIN_GRAB_BYTES` (100) are buffered.
    pub fn grab_jack(&mut self) -> Option<VlcFrame> {
        let available = self.ringbuffer.read_space();
        if available < MIN_GRAB_BYTES {
            return None;
        }

        let to_read = bit_floor(available);
        let mut data = vec![0u8; to_read];
        let actual_read = self.ringbuffer.read(&mut data);
        data.truncate(actual_read);

        let frame_stride = (self.config.channels as usize) * self.jack_sample_size;
        let nb_samples = if frame_stride > 0 {
            actual_read / frame_stride
        } else {
            0
        };

        let pts = self.pts.increment(nb_samples as u32);
        let mut frame = VlcFrame::new(data);
        frame.pts = pts;
        frame.dts = pts;
        frame.nb_samples = nb_samples as u32;
        Some(frame)
    }

    /// Performs one demux step (`Demux`), returning the emitted PCR and `VlcFrame` if ready.
    pub fn demux(&mut self) -> Option<DemuxOutput> {
        let frame = self.grab_jack()?;
        let out = DemuxOutput {
            pcr: frame.pts,
            frame,
        };
        self.emitted_queue.push_back(out.clone());
        Some(out)
    }

    /// Disconnects from the JACK server and releases associated resources (`Close`).
    pub fn close(&mut self) {
        if !self.closed {
            self.client.close();
            self.ringbuffer.reset();
            self.input_ports.clear();
            self.matched_ports.clear();
            self.closed = true;
        }
    }
}

impl<B: JackClientBackend> Drop for JackDemux<B> {
    fn drop(&mut self) {
        self.close();
    }
}

/// Splits comma-separated URI-encoded port regexes and queries `jack_get_ports` (`Port_finder`).
pub fn port_finder<B: JackClientBackend>(client: &B, ports_expr: &str) -> Vec<String> {
    let mut matched = Vec::new();
    for token in ports_expr.split(',') {
        if token.is_empty() {
            continue;
        }
        let decoded = uri_decode(token);
        let out_ports = client.get_ports(Some(&decoded), None, jack_port_flags::IS_OUTPUT);
        matched.extend(out_ports);
    }
    matched
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bit_floor_and_uri_decode_and_mrl_parse() {
        assert_eq!(bit_floor(0), 0);
        assert_eq!(bit_floor(99), 64);
        assert_eq!(bit_floor(100), 64);
        assert_eq!(bit_floor(128), 128);
        assert_eq!(bit_floor(1023), 512);

        assert_eq!(
            uri_decode("system%3Acapture_%5B12%5D"),
            "system:capture_[12]"
        );

        let mut cfg = JackConfig::default();
        cfg.apply_mrl_location(
            "jack://channels=4:ports=system%3Acapture_1,system%3Acapture_2:use-vlc-pace=true:auto-connect=1",
        );
        assert_eq!(cfg.channels, 4);
        assert_eq!(
            cfg.ports.as_deref(),
            Some("system%3Acapture_1,system%3Acapture_2")
        );
        assert!(cfg.use_vlc_pace);
        assert!(cfg.auto_connect);
    }

    #[test]
    fn test_open_port_finder_and_auto_connect() {
        let mut client = InMemoryJackClient::new(JackDemux::<InMemoryJackClient>::format_client_name(42), 48_000, 256);
        client.add_output_port("system:capture_1");
        client.add_output_port("system:capture_2");
        client.add_output_port("synth:out_L");

        let mut cfg = JackConfig::default();
        cfg.ports = Some("system%3Acapture_.*".to_string());

        let demux = JackDemux::open(client, cfg).expect("open should succeed");
        assert_eq!(demux.config.channels, 2);
        assert_eq!(
            demux.matched_ports,
            vec!["system:capture_1", "system:capture_2"]
        );
        assert_eq!(demux.input_ports.len(), 2);
        assert_eq!(demux.es_format.codec, VLC_CODEC_FL32);
        assert_eq!(demux.es_format.rate, 48_000);
        assert_eq!(demux.es_format.bits_per_sample, 32);
        assert_eq!(demux.es_format.block_align, 4);
        assert_eq!(demux.es_format.bitrate, 48_000 * 32 * 2);
        assert_eq!(
            demux.client.connections(),
            &[
                (
                    "system:capture_1".to_string(),
                    "vlc-input-42:vlc_in_1".to_string()
                ),
                (
                    "system:capture_2".to_string(),
                    "vlc-input-42:vlc_in_2".to_string()
                ),
            ]
        );
    }

    #[test]
    fn test_process_interleave_and_grab_jack_pts() {
        let client = InMemoryJackClient::new("vlc-input-1", 48_000, 128);
        let cfg = JackConfig {
            channels: 2,
            ..Default::default()
        };
        let mut demux = JackDemux::open(client, cfg).expect("open should succeed");

        // 10 frames * 2 channels * 4 bytes = 80 bytes (< MIN_GRAB_BYTES 100) -> None
        let left_small = vec![0.25f32; 10];
        let right_small = vec![-0.5f32; 10];
        assert_eq!(
            demux.process_buffers(10, &[&left_small, &right_small]),
            ProcessStatus::Ok { frames_written: 10 }
        );
        assert!(demux.grab_jack().is_none());

        // Add 22 more frames -> total 32 frames = 256 bytes -> bit_floor(256) = 256 bytes
        let left_more: Vec<f32> = (0..22).map(|i| i as f32).collect();
        let right_more: Vec<f32> = (0..22).map(|i| -(i as f32)).collect();
        assert_eq!(
            demux.process_buffers(22, &[&left_more, &right_more]),
            ProcessStatus::Ok { frames_written: 22 }
        );

        let out = demux.demux().expect("demux should emit 256-byte frame");
        assert_eq!(out.frame.data.len(), 256);
        assert_eq!(out.frame.nb_samples, 32);
        // 32 samples at 48000 Hz = 32 * 1_000_000 / 48_000 = 666 ticks (+ remainder)
        let expected_pts = VLC_TICK_0 + (32 * CLOCK_FREQ) / 48_000;
        assert_eq!(out.pcr, expected_pts);
        assert_eq!(out.frame.pts, expected_pts);
        assert_eq!(out.frame.dts, expected_pts);

        // Verify interleaved first frame bytes: L=0.25, R=-0.5
        let first_l = f32::from_ne_bytes(out.frame.data[0..4].try_into().unwrap());
        let first_r = f32::from_ne_bytes(out.frame.data[4..8].try_into().unwrap());
        assert_eq!(first_l, 0.25);
        assert_eq!(first_r, -0.5);
    }

    #[test]
    fn test_control_queries_and_ringbuffer_overflow() {
        let client = InMemoryJackClient::new("vlc-input-7", 10, 4);
        let cfg = JackConfig {
            channels: 1,
            use_vlc_pace: true,
            live_caching_ms: 250,
            ..Default::default()
        };
        let mut demux = JackDemux::open(client, cfg).expect("open should succeed");

        assert_eq!(
            demux.control(DemuxQuery::CanPause),
            Ok(DemuxControlResponse::Bool(true))
        );
        assert_eq!(
            demux.control(DemuxQuery::CanSeek),
            Ok(DemuxControlResponse::Bool(true))
        );
        assert_eq!(
            demux.control(DemuxQuery::SetPauseState(true)),
            Ok(DemuxControlResponse::Ack)
        );
        assert_eq!(
            demux.control(DemuxQuery::CanControlPace),
            Ok(DemuxControlResponse::Bool(true))
        );
        assert_eq!(
            demux.control(DemuxQuery::GetPtsDelay),
            Ok(DemuxControlResponse::Tick(vlc_tick_from_ms(250)))
        );
        assert_eq!(
            demux.control(DemuxQuery::GetTime),
            Ok(DemuxControlResponse::Tick(VLC_TICK_0))
        );
        assert!(matches!(
            demux.control(DemuxQuery::Unsupported(999)),
            Err(VlcError::Unsupported(_))
        ));

        // Ringbuffer capacity is 1 sec = 10 samples * 4 bytes = 40 bytes. Writing 12 frames overflows at 10.
        let mono = vec![1.0f32; 12];
        assert_eq!(
            demux.process_buffers(12, &[&mono]),
            ProcessStatus::BufferOverflow { frames_written: 10 }
        );
    }
}
