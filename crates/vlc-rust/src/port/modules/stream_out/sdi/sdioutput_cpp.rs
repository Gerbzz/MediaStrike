//! Pure-Rust port of `videolan/vlc` `modules/stream_out/sdi/SDIOutput.cpp`.
//!
//! Original provenance:
//! - Upstream file: `modules/stream_out/sdi/SDIOutput.cpp` (and `SDIOutput.hpp`)
//! - Copyright © 2018 VideoLabs, VideoLAN and VideoLAN Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module implements the core SDI stream-output (`sout`) coordinator:
//! - Inherits `sdiout-*` module configuration options
//! - Manages elementary stream addition (`Video`, `Audio`, `Spu` captions) filtered by program group
//! - Coordinates audio multiplexing slots and AES3 subframe mappings
//! - Dispatches frame sending, draining, control queries, and playback synchronization checks

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::prelude::*;

/// Configuration prefix matching `CFG_PREFIX` in `sdiout.hpp`.
pub const CFG_PREFIX: &str = "sdiout-";

/// Default VANC line for closed captions (`ancillary.captions_line = 15`).
pub const DEFAULT_CAPTIONS_LINE: u32 = 15;

/// Maximum number of AES3 audio frame pairs in the multiplex.
pub const MAX_AES3_AUDIO_FRAMES: usize = 8;

/// Subframe index within an AES3 channel pair (`0` = A, `1` = B).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Aes3AudioSubFrameIndex(pub usize);

/// Unique identifier for an SDI elementary stream (`sdi_sout::StreamID`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct StreamId {
    stream_id: i32,
    sequence_id: u32,
}

static NEXT_SEQUENCE_ID: AtomicU32 = AtomicU32::new(1);

impl StreamId {
    /// Creates a new `StreamId` with an auto-incremented sequence number.
    pub fn new(stream_id: i32) -> Self {
        let sequence_id = NEXT_SEQUENCE_ID.fetch_add(1, Ordering::Relaxed);
        Self {
            stream_id,
            sequence_id,
        }
    }

    pub fn stream_id(&self) -> i32 {
        self.stream_id
    }

    pub fn sequence_id(&self) -> u32 {
        self.sequence_id
    }
}

impl fmt::Display for StreamId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Stream#{}({})", self.stream_id, self.sequence_id)
    }
}

/// Video format subset (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub frame_rate: VlcRational,
    pub sar: VlcRational,
}

/// Audio format subset (`audio_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub channels: u8,
    pub rate: u32,
    pub bitspersample: u8,
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
    pub group: i32,
    pub video: VideoFormat,
    pub audio: AudioFormat,
}

impl EsFormat {
    /// Mirrors `es_format_Init(&fmt, cat, codec)`.
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            ..Self::default()
        }
    }
}

/// Decoded picture buffer (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub chroma: VlcFourcc,
    pub pts: VlcTick,
    pub data: Vec<u8>,
}

/// Output buffer for decoded video pictures (`PictureStreamOutputBuffer`).
#[derive(Debug, Default)]
pub struct PictureStreamOutputBuffer {
    queued: VecDeque<Picture>,
    draining: bool,
}

impl PictureStreamOutputBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn enqueue(&mut self, pic: Picture) {
        self.queued.push_back(pic);
    }

    pub fn dequeue(&mut self) -> Option<Picture> {
        self.queued.pop_front()
    }

    pub fn flush_queued(&mut self) {
        self.queued.clear();
    }

    pub fn drain(&mut self) {
        self.draining = true;
    }

    pub fn is_eos(&self) -> bool {
        self.draining && self.queued.is_empty()
    }

    pub fn len(&self) -> usize {
        self.queued.len()
    }

    pub fn is_empty(&self) -> bool {
        self.queued.is_empty()
    }
}

/// Output buffer for raw/captions blocks (`BlockStreamOutputBuffer`).
#[derive(Debug, Default)]
pub struct BlockStreamOutputBuffer {
    queued: VecDeque<VlcFrame>,
    draining: bool,
}

impl BlockStreamOutputBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn enqueue(&mut self, frame: VlcFrame) {
        self.queued.push_back(frame);
    }

    pub fn dequeue(&mut self) -> Option<VlcFrame> {
        self.queued.pop_front()
    }

    pub fn flush_queued(&mut self) {
        self.queued.clear();
    }

    pub fn drain(&mut self) {
        self.draining = true;
    }

    pub fn is_eos(&self) -> bool {
        self.draining && self.queued.is_empty()
    }

    pub fn len(&self) -> usize {
        self.queued.len()
    }

    pub fn is_empty(&self) -> bool {
        self.queued.is_empty()
    }
}

/// Buffer for an audio stream within `SDIAudioMultiplex` (`SDIAudioMultiplexBuffer`).
#[derive(Debug, Default)]
pub struct SdiAudioMultiplexBuffer {
    codec: VlcFourcc,
    queued: VecDeque<VlcFrame>,
    draining: bool,
}

impl SdiAudioMultiplexBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_codec(&mut self, codec: VlcFourcc) {
        self.codec = codec;
    }

    pub fn codec(&self) -> VlcFourcc {
        self.codec
    }

    pub fn enqueue(&mut self, frame: VlcFrame) {
        self.queued.push_back(frame);
    }

    pub fn dequeue(&mut self) -> Option<VlcFrame> {
        self.queued.pop_front()
    }

    pub fn flush_queued(&mut self) {
        self.queued.clear();
    }

    pub fn drain(&mut self) {
        self.draining = true;
    }

    pub fn is_eos(&self) -> bool {
        self.draining && self.queued.is_empty()
    }
}

#[derive(Debug)]
struct AudioMapping {
    id: StreamId,
    fmt: EsFormat,
    decode: bool,
    buffer: SdiAudioMultiplexBuffer,
    subframe_slots: Vec<u8>,
}

/// Audio multiplex configuration (`SDIAudioMultiplexConfig`).
#[derive(Debug)]
pub struct SdiAudioMultiplexConfig {
    mappings: Vec<AudioMapping>,
    subframe_slot_bitmap: u32,
    frame_width: u8,
    accept_any: bool,
}

impl SdiAudioMultiplexConfig {
    pub fn new(channels: u8) -> Self {
        let clamped = channels.min((MAX_AES3_AUDIO_FRAMES * 2) as u8);
        Self {
            mappings: Vec::new(),
            subframe_slot_bitmap: 0,
            frame_width: clamped / 2,
            accept_any: true,
        }
    }

    /// Parses `"sdiout-audio"` configuration (e.g., `"0:1,2"` or `"none"`).
    pub fn parse_configuration(&mut self, conf: &str) {
        let trimmed = conf.trim();
        if trimmed.is_empty() {
            return;
        }
        if trimmed.eq_ignore_ascii_case("none") {
            self.accept_any = false;
            return;
        }
        for entry in trimmed.split(';') {
            let entry = entry.trim();
            if entry.is_empty() {
                continue;
            }
            if let Some((id_str, slots_str)) = entry.split_once(':') {
                if let Ok(es_id) = id_str.trim().parse::<i32>() {
                    let mut slots = Vec::new();
                    for tok in slots_str.split(',') {
                        if let Ok(slot) = tok.trim().parse::<u8>() {
                            if (slot as usize) < MAX_AES3_AUDIO_FRAMES * 2 {
                                slots.push(slot);
                                self.set_subframe_slot_used(slot);
                            }
                        }
                    }
                    let id = StreamId::new(es_id);
                    let mut fmt = EsFormat::init(EsCategory::Audio, VlcFourcc::from_bytes(*b"s16l"));
                    fmt.id = es_id;
                    fmt.audio.channels = slots.len() as u8;
                    self.mappings.push(AudioMapping {
                        id,
                        fmt,
                        decode: true,
                        buffer: SdiAudioMultiplexBuffer::new(),
                        subframe_slots: slots,
                    });
                }
            }
        }
    }

    pub fn subframe_slot_used(&self, slot: u8) -> bool {
        if slot >= 32 {
            return true;
        }
        (self.subframe_slot_bitmap & (1u32 << slot)) != 0
    }

    pub fn set_subframe_slot_used(&mut self, slot: u8) {
        if slot < 32 {
            self.subframe_slot_bitmap |= 1u32 << slot;
        }
    }

    pub fn get_free_subframe_slots(&self) -> Vec<u8> {
        let total = self.frame_width.saturating_mul(2);
        (0..total)
            .filter(|&slot| !self.subframe_slot_used(slot))
            .collect()
    }

    fn find_mapping_index(&self, id: &StreamId) -> Option<usize> {
        self.mappings
            .iter()
            .position(|m| m.id == *id || m.id.stream_id() == id.stream_id())
    }

    pub fn get_configuration_for_stream(&self, id: &StreamId) -> Option<&EsFormat> {
        self.find_mapping_index(id)
            .map(|idx| &self.mappings[idx].fmt)
    }

    pub fn add_mapping(&mut self, id: &StreamId, fmt: &EsFormat) -> bool {
        if !self.accept_any {
            return false;
        }
        let free = self.get_free_subframe_slots();
        let needed = (fmt.audio.channels as usize).max(1);
        if free.len() < needed {
            return false;
        }
        let assigned: Vec<u8> = free.into_iter().take(needed).collect();
        for &slot in &assigned {
            self.set_subframe_slot_used(slot);
        }
        let mut cfg = fmt.clone();
        cfg.audio.channels = assigned.len() as u8;
        self.mappings.push(AudioMapping {
            id: id.clone(),
            fmt: cfg,
            decode: true,
            buffer: SdiAudioMultiplexBuffer::new(),
            subframe_slots: assigned,
        });
        true
    }

    pub fn update_from_real_es_config(&mut self, id: &StreamId, fmt: &EsFormat) -> Option<&EsFormat> {
        let idx = self.find_mapping_index(id)?;
        let mapping = &mut self.mappings[idx];
        mapping.fmt.audio.rate = if fmt.audio.rate != 0 {
            fmt.audio.rate
        } else {
            48_000
        };
        mapping.fmt.audio.bitspersample = if fmt.audio.bitspersample != 0 {
            fmt.audio.bitspersample
        } else {
            16
        };
        Some(&mapping.fmt)
    }

    pub fn get_buffer_index_for_stream(&self, id: &StreamId) -> Option<usize> {
        self.find_mapping_index(id)
    }

    pub fn get_buffer_for_stream_mut(&mut self, id: &StreamId) -> Option<&mut SdiAudioMultiplexBuffer> {
        let idx = self.find_mapping_index(id)?;
        Some(&mut self.mappings[idx].buffer)
    }

    pub fn decode(&self, id: &StreamId) -> bool {
        self.find_mapping_index(id)
            .map(|idx| self.mappings[idx].decode)
            .unwrap_or(true)
    }

    pub fn get_configured_slots(&self, id: &StreamId) -> Vec<u8> {
        self.find_mapping_index(id)
            .map(|idx| self.mappings[idx].subframe_slots.clone())
            .unwrap_or_default()
    }
}

/// Source binding for an AES3 subframe slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Aes3SubFrameBinding {
    pub buffer_index: usize,
    pub sub_frame: Aes3AudioSubFrameIndex,
}

/// Audio multiplexer (`SDIAudioMultiplex`).
#[derive(Debug)]
pub struct SdiAudioMultiplex {
    pub config: SdiAudioMultiplexConfig,
    pub head: VlcTick,
    subframe_sources: [Option<Aes3SubFrameBinding>; MAX_AES3_AUDIO_FRAMES * 2],
}

impl SdiAudioMultiplex {
    pub fn new(channels: u8) -> Self {
        Self {
            config: SdiAudioMultiplexConfig::new(channels),
            head: VLC_TICK_INVALID,
            subframe_sources: [None; MAX_AES3_AUDIO_FRAMES * 2],
        }
    }

    pub fn set_sub_frame_source(
        &mut self,
        slot: u8,
        buffer_index: usize,
        sub_frame: Aes3AudioSubFrameIndex,
    ) {
        if let Some(entry) = self.subframe_sources.get_mut(slot as usize) {
            *entry = Some(Aes3SubFrameBinding {
                buffer_index,
                sub_frame,
            });
        }
    }

    pub fn get_sub_frame_source(&self, slot: u8) -> Option<Aes3SubFrameBinding> {
        self.subframe_sources.get(slot as usize).copied().flatten()
    }
}

/// Concrete stream variant created by `SDIOutput::createStream`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SdiStreamKind {
    VideoDecoded,
    AudioDecoded,
    AudioCompressed,
    Captions,
}

/// Stream target buffer binding.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamBufferTarget {
    Video,
    Captions,
    AudioMultiplex(usize),
}

/// Ported `sdi_sout::AbstractStream` hierarchy.
#[derive(Debug)]
pub struct SdiStream {
    id: StreamId,
    kind: SdiStreamKind,
    target: StreamBufferTarget,
    initialized: bool,
    output_format: Option<EsFormat>,
    pcr: VlcTick,
    draining: bool,
    frames_sent: usize,
}

impl SdiStream {
    pub fn new(id: StreamId, kind: SdiStreamKind, target: StreamBufferTarget) -> Self {
        Self {
            id,
            kind,
            target,
            initialized: false,
            output_format: None,
            pcr: VLC_TICK_INVALID,
            draining: false,
            frames_sent: 0,
        }
    }

    /// Mirrors `AbstractStream::init(const es_format_t *)`.
    pub fn init(&mut self, fmt: &EsFormat) -> bool {
        let valid = match self.kind {
            SdiStreamKind::VideoDecoded => fmt.cat == EsCategory::Video,
            SdiStreamKind::AudioDecoded | SdiStreamKind::AudioCompressed => {
                fmt.cat == EsCategory::Audio
            }
            SdiStreamKind::Captions => fmt.cat == EsCategory::Spu,
        };
        if valid {
            self.initialized = true;
        }
        valid
    }

    pub fn id(&self) -> &StreamId {
        &self.id
    }

    pub fn kind(&self) -> SdiStreamKind {
        self.kind
    }

    pub fn target(&self) -> StreamBufferTarget {
        self.target
    }

    pub fn set_output_format(&mut self, fmt: EsFormat) {
        self.output_format = Some(fmt);
    }

    pub fn output_format(&self) -> Option<&EsFormat> {
        self.output_format.as_ref()
    }

    pub fn send(&mut self, frame: &VlcFrame) -> VlcResult<()> {
        if !self.initialized {
            return Err(VlcError::Generic("stream not initialized".to_string()));
        }
        let ts = if frame.pts != VLC_TICK_INVALID {
            frame.pts
        } else {
            frame.dts
        };
        if ts != VLC_TICK_INVALID && (self.pcr == VLC_TICK_INVALID || ts > self.pcr) {
            self.pcr = ts;
        }
        self.frames_sent += 1;
        Ok(())
    }

    pub fn drain(&mut self) {
        self.draining = true;
    }

    pub fn is_draining(&self) -> bool {
        self.draining
    }

    pub fn frames_sent(&self) -> usize {
        self.frames_sent
    }

    pub fn reached_playback_time(&self, t: VlcTick) -> bool {
        if self.draining {
            return true;
        }
        self.pcr != VLC_TICK_INVALID && self.pcr >= t
    }
}

/// Opaque handle returned by `SdiOutput::add` and passed to `send`/`del`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SdiStreamHandle {
    Video,
    Captions,
    Audio(usize),
}

/// Control query values for `SDIOutput::Control`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SdiControlQuery {
    WantsSubstreams,
    IsSynchronous,
    Other(i32),
}

/// Video configuration fields in `SDIOutput::video`.
#[derive(Debug, Clone)]
pub struct VideoOutputConfig {
    pub configured_fmt: EsFormat,
    pub tenbits: bool,
    pub nosignal_delay: i64,
    pub pic_nosignal: Option<Picture>,
}

impl Default for VideoOutputConfig {
    fn default() -> Self {
        Self {
            configured_fmt: EsFormat::init(EsCategory::Video, VlcFourcc(0)),
            tenbits: false,
            nosignal_delay: 0,
            pic_nosignal: None,
        }
    }
}

/// Audio configuration fields in `SDIOutput::audio`.
#[derive(Debug, Copy, Clone, Default)]
pub struct AudioOutputConfig {
    pub channels: u8,
    pub configured: bool,
}

/// Ancillary configuration fields in `SDIOutput::ancillary`.
#[derive(Debug, Copy, Clone)]
pub struct AncillaryOutputConfig {
    pub afd: u8,
    pub ar: u8,
    pub afd_line: u32,
    pub captions_line: u32,
}

impl Default for AncillaryOutputConfig {
    fn default() -> Self {
        Self {
            afd: 0,
            ar: 0,
            afd_line: 0,
            captions_line: DEFAULT_CAPTIONS_LINE,
        }
    }
}

/// Initial configuration options corresponding to `var_Inherit*` calls in `SDIOutput::SDIOutput`.
#[derive(Debug, Clone)]
pub struct SdiOutputOptions {
    pub tenbits: bool,
    pub nosignal_delay: i64,
    pub channels: u8,
    pub afd: u8,
    pub ar: u8,
    pub afd_line: u32,
    pub audio_config: Option<String>,
}

impl Default for SdiOutputOptions {
    fn default() -> Self {
        Self {
            tenbits: false,
            nosignal_delay: 0,
            channels: 2,
            afd: 0,
            ar: 0,
            afd_line: 0,
            audio_config: None,
        }
    }
}

impl SdiOutputOptions {
    /// Reads `"sdiout-*"` options from a VLC variable map (`var_Inherit*`).
    pub fn from_var_map(vars: &HashMap<String, VlcValue>) -> Self {
        let mut opts = Self::default();
        if let Some(VlcValue::Bool(v)) = vars.get(&format!("{CFG_PREFIX}tenbits")) {
            opts.tenbits = *v;
        }
        if let Some(VlcValue::Int(v)) = vars.get(&format!("{CFG_PREFIX}nosignal-delay")) {
            opts.nosignal_delay = *v;
        }
        if let Some(VlcValue::Int(v)) = vars.get(&format!("{CFG_PREFIX}channels")) {
            opts.channels = (*v).clamp(0, (MAX_AES3_AUDIO_FRAMES * 2) as i64) as u8;
        }
        if let Some(VlcValue::Int(v)) = vars.get(&format!("{CFG_PREFIX}afd")) {
            opts.afd = (*v).clamp(0, u8::MAX as i64) as u8;
        }
        if let Some(VlcValue::Int(v)) = vars.get(&format!("{CFG_PREFIX}ar")) {
            opts.ar = (*v).clamp(0, u8::MAX as i64) as u8;
        }
        if let Some(VlcValue::Int(v)) = vars.get(&format!("{CFG_PREFIX}afd-line")) {
            opts.afd_line = (*v).max(0) as u32;
        }
        if let Some(VlcValue::String(v)) = vars.get(&format!("{CFG_PREFIX}audio")) {
            opts.audio_config = Some(v.clone());
        }
        opts
    }
}

/// Owned runtime state of `SDIOutput`.
#[derive(Debug)]
pub struct SdiOutputState {
    pub video_stream: Option<SdiStream>,
    pub audio_streams: Vec<SdiStream>,
    pub captions_stream: Option<SdiStream>,
    pub video_buffer: PictureStreamOutputBuffer,
    pub captions_buffer: BlockStreamOutputBuffer,
    pub audio_multiplex: SdiAudioMultiplex,
    pub program: i32,
    pub video: VideoOutputConfig,
    pub audio: AudioOutputConfig,
    pub ancillary: AncillaryOutputConfig,
    pub debug_logs: Vec<String>,
}

/// Hardware/driver backend callbacks corresponding to the pure-virtual methods of `SDIOutput`.
pub trait SdiOutputBackend {
    fn open(&mut self, state: &mut SdiOutputState) -> VlcResult<()>;
    fn process(&mut self, state: &mut SdiOutputState) -> VlcResult<()>;
    fn configure_video(
        &mut self,
        video_fmt: &VideoFormat,
        video_cfg: &mut VideoOutputConfig,
    ) -> VlcResult<()>;
    fn configure_audio(
        &mut self,
        audio_fmt: &AudioFormat,
        audio_cfg: &mut AudioOutputConfig,
    ) -> VlcResult<()>;
}

/// Pure-Rust port of `sdi_sout::SDIOutput`.
#[derive(Debug)]
pub struct SdiOutput<B: SdiOutputBackend> {
    pub state: SdiOutputState,
    pub backend: B,
}

impl<B: SdiOutputBackend> SdiOutput<B> {
    /// Mirrors `SDIOutput::SDIOutput(sout_stream_t *p_stream_)`.
    pub fn new(options: SdiOutputOptions, backend: B) -> Self {
        let mut audio_multiplex = SdiAudioMultiplex::new(options.channels);
        if let Some(ref channels_conf) = options.audio_config {
            audio_multiplex.config.parse_configuration(channels_conf);
        }

        let state = SdiOutputState {
            video_stream: None,
            audio_streams: Vec::new(),
            captions_stream: None,
            video_buffer: PictureStreamOutputBuffer::new(),
            captions_buffer: BlockStreamOutputBuffer::new(),
            audio_multiplex,
            program: -1,
            video: VideoOutputConfig {
                configured_fmt: EsFormat::init(EsCategory::Video, VlcFourcc(0)),
                tenbits: options.tenbits,
                nosignal_delay: options.nosignal_delay,
                pic_nosignal: None,
            },
            audio: AudioOutputConfig {
                channels: options.channels,
                configured: false,
            },
            ancillary: AncillaryOutputConfig {
                afd: options.afd,
                ar: options.ar,
                afd_line: options.afd_line,
                captions_line: DEFAULT_CAPTIONS_LINE,
            },
            debug_logs: Vec::new(),
        };

        Self { state, backend }
    }

    /// Constructs `SdiOutput` from a VLC variable map containing `"sdiout-*"` keys.
    pub fn from_vars(vars: &HashMap<String, VlcValue>, backend: B) -> Self {
        Self::new(SdiOutputOptions::from_var_map(vars), backend)
    }

    /// Invokes `Open()` on the concrete SDI output backend.
    pub fn open(&mut self) -> VlcResult<()> {
        self.backend.open(&mut self.state)
    }

    /// Invokes `Process()` on the concrete SDI output backend.
    pub fn process(&mut self) -> VlcResult<()> {
        self.backend.process(&mut self.state)
    }

    /// Mirrors `SDIOutput::Add(const es_format_t *fmt)`.
    pub fn add(&mut self, fmt: &EsFormat) -> Option<SdiStreamHandle> {
        let mut handle: Option<SdiStreamHandle> = None;
        let id = StreamId::new(fmt.id);

        if self.state.program >= 0 && fmt.group != self.state.program {
            return None;
        }

        if fmt.cat == EsCategory::Video && self.state.video_stream.is_none() {
            if self
                .backend
                .configure_video(&fmt.video, &mut self.state.video)
                .is_ok()
            {
                if let Some(mut stream) =
                    Self::create_stream(&id, fmt, StreamBufferTarget::Video, true)
                {
                    stream.set_output_format(self.state.video.configured_fmt.clone());
                    self.state.video_stream = Some(stream);
                    handle = Some(SdiStreamHandle::Video);
                }
            }
        } else if fmt.cat == EsCategory::Audio && self.state.audio.channels > 0 {
            if self.state.audio.configured
                || self
                    .backend
                    .configure_audio(&fmt.audio, &mut self.state.audio)
                    .is_ok()
            {
                if self
                    .state
                    .audio_multiplex
                    .config
                    .get_configuration_for_stream(&id)
                    .is_none()
                    && !self.state.audio_multiplex.config.add_mapping(&id, fmt)
                {
                    return None;
                }

                let cfgfmt = self
                    .state
                    .audio_multiplex
                    .config
                    .update_from_real_es_config(&id, fmt)?
                    .clone();
                let buffer_index = self
                    .state
                    .audio_multiplex
                    .config
                    .get_buffer_index_for_stream(&id)?;
                let decode = self.state.audio_multiplex.config.decode(&id);

                if let Some(mut stream) = Self::create_stream(
                    &id,
                    fmt,
                    StreamBufferTarget::AudioMultiplex(buffer_index),
                    decode,
                ) {
                    if !decode {
                        if let Some(buffer) = self
                            .state
                            .audio_multiplex
                            .config
                            .get_buffer_for_stream_mut(&id)
                        {
                            buffer.set_codec(fmt.codec);
                        }
                    } else {
                        stream.set_output_format(cfgfmt);
                    }
                    let idx = self.state.audio_streams.len();
                    self.state.audio_streams.push(stream);
                    handle = Some(SdiStreamHandle::Audio(idx));

                    let slots = self
                        .state
                        .audio_multiplex
                        .config
                        .get_configured_slots(&id);
                    for (i, slot) in slots.into_iter().enumerate() {
                        self.state.debug_logs.push(format!(
                            "{} slot {} to read from channel {}",
                            id, slot, i
                        ));
                        self.state.audio_multiplex.set_sub_frame_source(
                            slot,
                            buffer_index,
                            Aes3AudioSubFrameIndex(i),
                        );
                    }
                }
            }
        } else if fmt.cat == EsCategory::Spu && self.state.captions_stream.is_none() {
            if let Some(stream) =
                Self::create_stream(&id, fmt, StreamBufferTarget::Captions, false)
            {
                self.state.captions_stream = Some(stream);
                handle = Some(SdiStreamHandle::Captions);
            }
        }

        if self.state.program == -1 {
            self.state.program = fmt.group;
        }

        handle
    }

    /// Mirrors `SDIOutput::Send(AbstractStream *id, block_t *p)`.
    pub fn send(&mut self, handle: SdiStreamHandle, frame: VlcFrame) -> VlcResult<()> {
        let send_res = match handle {
            SdiStreamHandle::Video => match self.state.video_stream.as_mut() {
                Some(s) => {
                    let r = s.send(&frame);
                    if r.is_ok() {
                        self.state.video_buffer.enqueue(Picture {
                            pts: frame.pts,
                            data: frame.data,
                            ..Picture::default()
                        });
                    }
                    r
                }
                None => Err(VlcError::NoObj),
            },
            SdiStreamHandle::Captions => match self.state.captions_stream.as_mut() {
                Some(s) => {
                    let r = s.send(&frame);
                    if r.is_ok() {
                        self.state.captions_buffer.enqueue(frame);
                    }
                    r
                }
                None => Err(VlcError::NoObj),
            },
            SdiStreamHandle::Audio(idx) => match self.state.audio_streams.get_mut(idx) {
                Some(s) => {
                    let r = s.send(&frame);
                    if r.is_ok() {
                        if let StreamBufferTarget::AudioMultiplex(buf_idx) = s.target() {
                            if let Some(mapping) =
                                self.state.audio_multiplex.config.mappings.get_mut(buf_idx)
                            {
                                mapping.buffer.enqueue(frame);
                            }
                        }
                    }
                    r
                }
                None => Err(VlcError::NoObj),
            },
        };
        self.backend.process(&mut self.state)?;
        send_res
    }

    /// Mirrors `SDIOutput::Del(AbstractStream *s)`.
    pub fn del(&mut self, handle: SdiStreamHandle) -> VlcResult<()> {
        match handle {
            SdiStreamHandle::Video => {
                if let Some(s) = self.state.video_stream.as_mut() {
                    s.drain();
                }
                self.state.video_buffer.drain();
            }
            SdiStreamHandle::Captions => {
                if let Some(s) = self.state.captions_stream.as_mut() {
                    s.drain();
                }
                self.state.captions_buffer.drain();
            }
            SdiStreamHandle::Audio(idx) => {
                if let Some(s) = self.state.audio_streams.get_mut(idx) {
                    s.drain();
                    if let StreamBufferTarget::AudioMultiplex(buf_idx) = s.target() {
                        if let Some(mapping) =
                            self.state.audio_multiplex.config.mappings.get_mut(buf_idx)
                        {
                            mapping.buffer.drain();
                        }
                    }
                }
            }
        }
        self.backend.process(&mut self.state)
    }

    /// Mirrors `SDIOutput::Control(int i_query, va_list args)`.
    pub fn control(&self, query: SdiControlQuery) -> VlcResult<bool> {
        match query {
            SdiControlQuery::WantsSubstreams | SdiControlQuery::IsSynchronous => Ok(true),
            SdiControlQuery::Other(_) => Err(VlcError::Generic(
                "unsupported SDI sout control query".to_string(),
            )),
        }
    }

    /// Mirrors `SDIOutput::ReachedPlaybackTime(vlc_tick_t t)`.
    pub fn reached_playback_time(&self, t: VlcTick) -> bool {
        if let Some(ref captions) = self.state.captions_stream {
            if !captions.reached_playback_time(t) {
                return false;
            }
        }

        for audio in &self.state.audio_streams {
            if !audio.reached_playback_time(t) {
                return false;
            }
        }

        match self.state.video_stream {
            Some(ref video) => video.reached_playback_time(t),
            None => false, // must have video
        }
    }

    /// Mirrors `SDIOutput::createStream(...)`.
    pub fn create_stream(
        id: &StreamId,
        fmt: &EsFormat,
        target: StreamBufferTarget,
        decoded: bool,
    ) -> Option<SdiStream> {
        let kind = if decoded {
            match fmt.cat {
                EsCategory::Video => SdiStreamKind::VideoDecoded,
                EsCategory::Audio => SdiStreamKind::AudioDecoded,
                _ => return None,
            }
        } else {
            match fmt.cat {
                EsCategory::Audio => SdiStreamKind::AudioCompressed,
                EsCategory::Spu => SdiStreamKind::Captions,
                _ => return None,
            }
        };

        let mut stream = SdiStream::new(id.clone(), kind, target);
        if !stream.init(fmt) {
            return None;
        }
        Some(stream)
    }
}

impl<B: SdiOutputBackend> Drop for SdiOutput<B> {
    /// Mirrors `SDIOutput::~SDIOutput()`.
    fn drop(&mut self) {
        self.state.video_buffer.flush_queued();
        self.state.captions_buffer.flush_queued();
        self.state.audio_streams.clear();
        self.state.captions_stream = None;
        self.state.video_stream = None;
        self.state.video.pic_nosignal = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockSdiBackend {
        process_calls: usize,
        allow_video: bool,
        allow_audio: bool,
    }

    impl MockSdiBackend {
        fn allowing_all() -> Self {
            Self {
                process_calls: 0,
                allow_video: true,
                allow_audio: true,
            }
        }
    }

    impl SdiOutputBackend for MockSdiBackend {
        fn open(&mut self, _state: &mut SdiOutputState) -> VlcResult<()> {
            Ok(())
        }

        fn process(&mut self, _state: &mut SdiOutputState) -> VlcResult<()> {
            self.process_calls += 1;
            Ok(())
        }

        fn configure_video(
            &mut self,
            video_fmt: &VideoFormat,
            video_cfg: &mut VideoOutputConfig,
        ) -> VlcResult<()> {
            if !self.allow_video {
                return Err(VlcError::Unsupported("video rejected".into()));
            }
            video_cfg.configured_fmt = EsFormat::init(
                EsCategory::Video,
                if video_cfg.tenbits {
                    VlcFourcc::from_bytes(*b"v210")
                } else {
                    VlcFourcc::from_bytes(*b"UYVY")
                },
            );
            video_cfg.configured_fmt.video = video_fmt.clone();
            Ok(())
        }

        fn configure_audio(
            &mut self,
            _audio_fmt: &AudioFormat,
            audio_cfg: &mut AudioOutputConfig,
        ) -> VlcResult<()> {
            if !self.allow_audio {
                return Err(VlcError::Unsupported("audio rejected".into()));
            }
            audio_cfg.configured = true;
            Ok(())
        }
    }

    #[test]
    fn inherits_options_and_defaults() {
        let mut vars = HashMap::new();
        vars.insert(format!("{CFG_PREFIX}tenbits"), VlcValue::Bool(true));
        vars.insert(format!("{CFG_PREFIX}nosignal-delay"), VlcValue::Int(5));
        vars.insert(format!("{CFG_PREFIX}channels"), VlcValue::Int(4));
        vars.insert(format!("{CFG_PREFIX}afd"), VlcValue::Int(8));
        vars.insert(format!("{CFG_PREFIX}ar"), VlcValue::Int(1));
        vars.insert(format!("{CFG_PREFIX}afd-line"), VlcValue::Int(11));

        let sdi = SdiOutput::from_vars(&vars, MockSdiBackend::allowing_all());
        assert!(sdi.state.video.tenbits);
        assert_eq!(sdi.state.video.nosignal_delay, 5);
        assert_eq!(sdi.state.audio.channels, 4);
        assert_eq!(sdi.state.ancillary.afd, 8);
        assert_eq!(sdi.state.ancillary.ar, 1);
        assert_eq!(sdi.state.ancillary.afd_line, 11);
        assert_eq!(sdi.state.ancillary.captions_line, DEFAULT_CAPTIONS_LINE);
        assert_eq!(sdi.state.program, -1);
    }

    #[test]
    fn add_filters_by_program_and_wires_audio_slots() {
        let opts = SdiOutputOptions {
            channels: 4,
            tenbits: true,
            ..Default::default()
        };
        let mut sdi = SdiOutput::new(opts, MockSdiBackend::allowing_all());

        let mut vfmt = EsFormat::init(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        vfmt.id = 10;
        vfmt.group = 2;
        vfmt.video.width = 1920;
        vfmt.video.height = 1080;

        let vh = sdi.add(&vfmt).expect("video stream added");
        assert_eq!(vh, SdiStreamHandle::Video);
        assert_eq!(sdi.state.program, 2);

        // Different program group must be rejected
        let mut other_grp = EsFormat::init(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"));
        other_grp.id = 20;
        other_grp.group = 99;
        other_grp.audio.channels = 2;
        assert!(sdi.add(&other_grp).is_none());

        // Matching program group audio stream gets 2 slots wired
        let mut afmt = other_grp;
        afmt.group = 2;
        let ah = sdi.add(&afmt).expect("audio stream added");
        assert_eq!(ah, SdiStreamHandle::Audio(0));
        assert_eq!(
            sdi.state.audio_multiplex.get_sub_frame_source(0),
            Some(Aes3SubFrameBinding {
                buffer_index: 0,
                sub_frame: Aes3AudioSubFrameIndex(0),
            })
        );
        assert_eq!(
            sdi.state.audio_multiplex.get_sub_frame_source(1),
            Some(Aes3SubFrameBinding {
                buffer_index: 0,
                sub_frame: Aes3AudioSubFrameIndex(1),
            })
        );
    }

    #[test]
    fn send_del_control_and_playback_time_sync() {
        let mut sdi = SdiOutput::new(SdiOutputOptions::default(), MockSdiBackend::allowing_all());
        assert_eq!(sdi.control(SdiControlQuery::WantsSubstreams), Ok(true));
        assert_eq!(sdi.control(SdiControlQuery::IsSynchronous), Ok(true));
        assert!(sdi.control(SdiControlQuery::Other(999)).is_err());

        // Must have video for ReachedPlaybackTime
        assert!(!sdi.reached_playback_time(vlc_tick_from_ms(10)));

        let mut vfmt = EsFormat::init(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        vfmt.id = 1;
        vfmt.group = 1;
        let vh = sdi.add(&vfmt).unwrap();

        let mut afmt = EsFormat::init(EsCategory::Audio, VlcFourcc::from_bytes(*b"s16l"));
        afmt.id = 2;
        afmt.group = 1;
        afmt.audio.channels = 2;
        let ah = sdi.add(&afmt).unwrap();

        let mut cfmt = EsFormat::init(EsCategory::Spu, VlcFourcc::from_bytes(*b"cc60"));
        cfmt.id = 3;
        cfmt.group = 1;
        let ch = sdi.add(&cfmt).unwrap();

        let mut f1 = VlcFrame::new(vec![1, 2, 3]);
        f1.pts = vlc_tick_from_ms(50);
        sdi.send(vh, f1.clone()).unwrap();
        sdi.send(ah, f1.clone()).unwrap();
        assert!(!sdi.reached_playback_time(vlc_tick_from_ms(40))); // captions not at 40ms yet

        sdi.send(ch, f1).unwrap();
        assert!(sdi.reached_playback_time(vlc_tick_from_ms(40)));
        assert!(!sdi.reached_playback_time(vlc_tick_from_ms(60)));

        sdi.del(vh).unwrap();
        sdi.del(ah).unwrap();
        sdi.del(ch).unwrap();
        assert_eq!(sdi.backend.process_calls, 6);
        assert!(sdi.reached_playback_time(vlc_tick_from_ms(100)));
    }
}
