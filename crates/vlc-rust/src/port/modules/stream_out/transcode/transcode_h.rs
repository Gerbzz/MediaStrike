//! Pure-Rust port of `videolan/vlc` `modules/stream_out/transcode/transcode.h`.
//!
//! Upstream provenance: `modules/stream_out/transcode/transcode.h` (~238 LOC),
//! licensed under LGPL-2.1-or-later / GPL-2.0-or-later as part of VideoLAN VLC.
//!
//! This module defines the internal configuration, stream state, decoder-owner,
//! filter-chain, synchronization, and track-processing contracts shared across
//! the `stream_out/transcode` audio, video, and SPU pipelines.

use std::collections::VecDeque;
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// 100ms is around the limit where people notice lipsync issues (`MASTER_SYNC_MAX_DRIFT`).
pub const MASTER_SYNC_MAX_DRIFT: VlcTick = vlc_tick_from_ms(100);

/// Single entry in a VLC `config_chain_t` linked option list.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConfigChainItem {
    pub name: String,
    pub value: Option<String>,
}

impl ConfigChainItem {
    pub fn new(name: impl Into<String>, value: Option<String>) -> Self {
        Self {
            name: name.into(),
            value,
        }
    }
}

/// Video-specific filter configuration within `sout_filters_config_t`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SoutVideoFiltersConfig {
    pub deinterlace: Option<String>,
    pub deinterlace_cfg: Vec<ConfigChainItem>,
    pub spu_sources: Option<String>,
    pub reorient: bool,
}

/// Filter chain configuration for an audio or video transcode stream (`sout_filters_config_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SoutFiltersConfig {
    pub filters: Option<String>,
    pub video: SoutVideoFiltersConfig,
}

impl SoutFiltersConfig {
    /// Initializes a zeroed/default `SoutFiltersConfig` (`sout_filters_config_init`).
    pub fn init() -> Self {
        Self::default()
    }

    /// Resets an existing config in place (`sout_filters_config_init`).
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Releases configured filter strings and deinterlace chain config (`sout_filters_config_clean`).
    pub fn clean(&mut self) {
        self.filters = None;
        if self.video.deinterlace.take().is_some() {
            self.video.deinterlace_cfg.clear();
        }
        self.video.spu_sources = None;
    }
}

/// Audio format descriptor (`audio_format_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u16,
    pub channels: u8,
    pub bitspersample: u8,
    pub blockalign: u32,
}

/// Video format descriptor (`video_format_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: VlcRational,
    pub sar: VlcRational,
}

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub group: i32,
    pub id: i32,
    pub language: Option<String>,
    pub description: Option<String>,
    pub bitrate: u32,
    pub audio: AudioFormat,
    pub video: VideoFormat,
    pub extra: Vec<u8>,
}

impl EsFormat {
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            ..Self::default()
        }
    }

    /// Releases heap-backed fields (`es_format_Clean`).
    pub fn clean(&mut self) {
        self.language = None;
        self.description = None;
        self.extra.clear();
    }
}

/// Copies group, ID, and non-empty language/description metadata (`es_format_SetMeta`).
///
/// Mirrors the C inline function: `language` and `description` on `dst` are only
/// replaced when `src` provides `Some(...)`.
pub fn es_format_set_meta(dst: &mut EsFormat, src: &EsFormat) {
    dst.group = src.group;
    dst.id = src.id;
    if let Some(lang) = &src.language {
        dst.language = Some(lang.clone());
    }
    if let Some(desc) = &src.description {
        dst.description = Some(desc.clone());
    }
}

/// Encoder configuration (`transcode_encoder_config_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TranscodeEncoderConfig {
    pub codec: VlcFourcc,
    pub codec_name: Option<String>,
    pub bitrate: u32,
    pub threads: u32,
    pub high_priority: bool,
    pub fps: VlcRational,
    pub width: u32,
    pub height: u32,
    pub max_width: u32,
    pub max_height: u32,
    pub channels: u8,
    pub sample_rate: u32,
    pub cfg: Vec<ConfigChainItem>,
}

/// Active transcode encoder instance (`transcode_encoder_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TranscodeEncoder {
    pub config: TranscodeEncoderConfig,
    pub fmt_out: EsFormat,
    pub opened: bool,
}

impl TranscodeEncoder {
    pub fn new(config: TranscodeEncoderConfig, fmt_out: EsFormat) -> Self {
        Self {
            config,
            fmt_out,
            opened: false,
        }
    }
}

/// Fractional timestamp accumulator (`date_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Date {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl Date {
    pub const fn new(divider_num: u32, divider_den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num,
            divider_den,
            remainder: 0,
        }
    }

    pub fn set(&mut self, new_date: VlcTick) {
        self.date = new_date;
        self.remainder = 0;
    }

    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Advances the timestamp by `sample_count` ticks of `divider_num / divider_den` Hz.
    pub fn increment(&mut self, sample_count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 || self.divider_den == 0 {
            return self.date;
        }
        let num = u64::from(sample_count) * (CLOCK_FREQ as u64) * u64::from(self.divider_den)
            + u64::from(self.remainder);
        let den = u64::from(self.divider_num);
        self.date = self.date.saturating_add((num / den) as i64);
        self.remainder = (num % den) as u32;
        self.date
    }
}

/// Subpicture unit (`subpicture_t`) queued for SPU transcoding or video overlay.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Subpicture {
    pub start: VlcTick,
    pub stop: VlcTick,
    pub ephemer: bool,
    pub fade: bool,
    pub channel: i32,
    pub original_picture_width: u32,
    pub original_picture_height: u32,
    pub payload: Vec<u8>,
}

/// Video or generic filter chain (`filter_chain_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FilterChain {
    pub category: EsCategory,
    pub filters: Vec<String>,
}

impl FilterChain {
    pub fn new(category: EsCategory) -> Self {
        Self {
            category,
            filters: Vec::new(),
        }
    }
}

/// Deletes and clears an optional filter chain (`transcode_remove_filters`).
pub fn transcode_remove_filters(chain: &mut Option<FilterChain>) {
    if chain.is_some() {
        *chain = None;
    }
}

/// Audio filter chain (`struct aout_filters`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AoutFilters {
    pub filters: Vec<String>,
    pub input_format: AudioFormat,
}

/// Subpicture blender state (`vlc_blender_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcBlender {
    pub target_chroma: VlcFourcc,
}

/// Subpicture compositor state (`spu_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SpuState {
    pub pending: VecDeque<Subpicture>,
}

/// Hardware decoder device handle (`vlc_decoder_device`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcDecoderDevice {
    pub device_name: String,
}

/// Hardware video context handle (`vlc_video_context`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcVideoContext {
    pub context_type: String,
}

/// Per-track PCR synchronization helper (`transcode_track_pcr_helper_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TranscodeTrackPcrHelper {
    pub last_pcr: VlcTick,
    pub dts_delay: VlcTick,
    pub initialized: bool,
}

/// Stream-wide PCR synchronizer (`vlc_pcr_sync_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VlcPcrSync {
    pub last_pcr: VlcTick,
    pub has_input: bool,
}

/// Opaque stream-output host context (`sout_stream_t`).
#[derive(Debug, Clone, Default)]
pub struct SoutStream {
    pub name: String,
    pub next_downstream_id: u64,
    pub sys: Option<Arc<Mutex<SoutStreamSys>>>,
}

impl SoutStream {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            next_downstream_id: 1,
            sys: None,
        }
    }

    pub fn allocate_downstream_id(&mut self) -> u64 {
        let id = self.next_downstream_id;
        self.next_downstream_id = self.next_downstream_id.saturating_add(1);
        id
    }
}

/// Decoder descriptor (`decoder_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Decoder {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub b_error: bool,
    pub cleaned: bool,
}

impl Decoder {
    /// Cleans decoder state (`decoder_Clean`).
    pub fn clean(&mut self) {
        self.fmt_in.clean();
        self.fmt_out.clean();
        self.cleaned = true;
    }
}

/// Wraps a decoder with its transcode ownership metadata (`struct decoder_owner`).
#[derive(Debug)]
pub struct DecoderOwner {
    pub dec: Decoder,
    pub fmt_in: EsFormat,
    pub stream_name: String,
    pub id: Option<Arc<Mutex<SoutStreamIdSys>>>,
}

impl DecoderOwner {
    pub fn new(fmt_in: EsFormat, stream_name: impl Into<String>) -> Self {
        let mut dec = Decoder::default();
        dec.fmt_in = fmt_in.clone();
        Self {
            dec,
            fmt_in,
            stream_name: stream_name.into(),
            id: None,
        }
    }

    /// Returns a shared reference to the inner decoder (`dec_get_owner` inverse).
    pub fn decoder(&self) -> &Decoder {
        &self.dec
    }

    /// Returns a mutable reference to the inner decoder.
    pub fn decoder_mut(&mut self) -> &mut Decoder {
        &mut self.dec
    }
}

/// Cleans and drops an owned decoder (`dec_Delete`).
pub fn dec_delete(owner: Option<DecoderOwner>) {
    if let Some(mut p_owner) = owner {
        p_owner.dec.clean();
        p_owner.fmt_in.clean();
    }
}

/// Queue payload inside `sout_stream_id_sys_t::fifo`.
#[derive(Debug, Clone, PartialEq)]
pub enum StreamFifoQueue {
    Empty,
    Spu(VecDeque<Subpicture>),
    Audio(VecDeque<VlcFrame>),
}

impl Default for StreamFifoQueue {
    fn default() -> Self {
        Self::Empty
    }
}

/// Mutex-protected per-stream FIFO (`sout_stream_id_sys_t::fifo`).
#[derive(Debug, Default)]
pub struct StreamFifo {
    pub queue: Mutex<StreamFifoQueue>,
}

impl StreamFifo {
    pub fn new_audio() -> Self {
        Self {
            queue: Mutex::new(StreamFifoQueue::Audio(VecDeque::new())),
        }
    }

    pub fn new_spu() -> Self {
        Self {
            queue: Mutex::new(StreamFifoQueue::Spu(VecDeque::new())),
        }
    }

    pub fn push_audio(&self, frame: VlcFrame) -> VlcResult<()> {
        let mut guard = self
            .queue
            .lock()
            .map_err(|_| VlcError::Generic("audio fifo mutex poisoned".to_owned()))?;
        match &mut *guard {
            StreamFifoQueue::Audio(q) => q.push_back(frame),
            StreamFifoQueue::Empty => {
                let mut q = VecDeque::new();
                q.push_back(frame);
                *guard = StreamFifoQueue::Audio(q);
            }
            StreamFifoQueue::Spu(_) => {
                return Err(VlcError::InvalidArg("fifo is configured for SPU, not audio".to_owned()));
            }
        }
        Ok(())
    }

    pub fn pop_audio(&self) -> VlcResult<Option<VlcFrame>> {
        let mut guard = self
            .queue
            .lock()
            .map_err(|_| VlcError::Generic("audio fifo mutex poisoned".to_owned()))?;
        match &mut *guard {
            StreamFifoQueue::Audio(q) => Ok(q.pop_front()),
            StreamFifoQueue::Empty => Ok(None),
            StreamFifoQueue::Spu(_) => {
                Err(VlcError::InvalidArg("fifo is configured for SPU, not audio".to_owned()))
            }
        }
    }

    pub fn push_spu(&self, subpic: Subpicture) -> VlcResult<()> {
        let mut guard = self
            .queue
            .lock()
            .map_err(|_| VlcError::Generic("spu fifo mutex poisoned".to_owned()))?;
        match &mut *guard {
            StreamFifoQueue::Spu(q) => q.push_back(subpic),
            StreamFifoQueue::Empty => {
                let mut q = VecDeque::new();
                q.push_back(subpic);
                *guard = StreamFifoQueue::Spu(q);
            }
            StreamFifoQueue::Audio(_) => {
                return Err(VlcError::InvalidArg("fifo is configured for audio, not SPU".to_owned()));
            }
        }
        Ok(())
    }

    pub fn pop_spu(&self) -> VlcResult<Option<Subpicture>> {
        let mut guard = self
            .queue
            .lock()
            .map_err(|_| VlcError::Generic("spu fifo mutex poisoned".to_owned()))?;
        match &mut *guard {
            StreamFifoQueue::Spu(q) => Ok(q.pop_front()),
            StreamFifoQueue::Empty => Ok(None),
            StreamFifoQueue::Audio(_) => {
                Err(VlcError::InvalidArg("fifo is configured for audio, not SPU".to_owned()))
            }
        }
    }
}

/// Callback interface for downstream ES registration (`pf_transcode_downstream_add`).
pub type DownstreamAddCallback = Arc<
    dyn Fn(&mut SoutStream, &EsFormat, &EsFormat, Option<&str>) -> VlcResult<u64> + Send + Sync,
>;

/// Sync and SPU callback hooks stored in `sout_stream_id_sys_t`.
#[derive(Clone, Default)]
pub enum StreamCallbacks {
    #[default]
    None,
    AudioVideo {
        drift_validate: Option<Arc<dyn Fn(VlcTick) -> VlcResult<()> + Send + Sync>>,
    },
    Spu {
        send_subpicture: Option<Arc<dyn Fn(Subpicture) + Send + Sync>>,
        get_output_dimensions: Option<Arc<dyn Fn() -> VlcResult<(u32, u32)> + Send + Sync>>,
        get_master_drift: Option<Arc<dyn Fn() -> VlcTick + Send + Sync>>,
    },
}

impl fmt::Debug for StreamCallbacks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => f.write_str("StreamCallbacks::None"),
            Self::AudioVideo { drift_validate } => f
                .debug_struct("StreamCallbacks::AudioVideo")
                .field("has_drift_validate", &drift_validate.is_some())
                .finish(),
            Self::Spu {
                send_subpicture,
                get_output_dimensions,
                get_master_drift,
            } => f
                .debug_struct("StreamCallbacks::Spu")
                .field("has_send_subpicture", &send_subpicture.is_some())
                .field("has_get_output_dimensions", &get_output_dimensions.is_some())
                .field("has_get_master_drift", &get_master_drift.is_some())
                .finish(),
        }
    }
}

/// Video-specific filter and context fields of `sout_stream_id_sys_t`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VideoPipelineState {
    /// Deinterlace & fps video filters (`p_f_chain`).
    pub p_f_chain: Option<FilterChain>,
    /// User-specified video filters (`p_uf_chain`).
    pub p_uf_chain: Option<FilterChain>,
    /// Converter to adapt filtered pictures to the encoder (`p_final_conv_static`).
    pub p_final_conv_static: Option<FilterChain>,
    pub p_spu_blender: Option<VlcBlender>,
    pub p_spu: Option<SpuState>,
    pub dec_dev: Option<VlcDecoderDevice>,
    pub enc_vctx_in: Option<VlcVideoContext>,
}

impl VideoPipelineState {
    pub fn remove_all_filters(&mut self) {
        transcode_remove_filters(&mut self.p_f_chain);
        transcode_remove_filters(&mut self.p_uf_chain);
        transcode_remove_filters(&mut self.p_final_conv_static);
    }
}

/// Audio-specific filter and input-format fields of `sout_stream_id_sys_t`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioPipelineState {
    /// Audio filters (`p_af_chain`).
    pub p_af_chain: Option<AoutFilters>,
    pub fmt_input_audio: AudioFormat,
}

/// Media-specific union of `sout_stream_id_sys_t`.
#[derive(Debug, Clone, PartialEq)]
pub enum StreamMediaState {
    Video(VideoPipelineState),
    Audio(AudioPipelineState),
    Spu,
}

impl Default for StreamMediaState {
    fn default() -> Self {
        Self::Spu
    }
}

/// Stream-output transcode module instance state (`sout_stream_sys_t`).
#[derive(Debug, Default)]
pub struct SoutStreamSys {
    pub b_soverlay: bool,

    /* Audio */
    pub aenc_cfg: TranscodeEncoderConfig,
    pub afilters_cfg: SoutFiltersConfig,

    /* Video */
    pub venc_cfg: TranscodeEncoderConfig,
    pub vfilters_cfg: SoutFiltersConfig,

    /* SPU */
    pub senc_cfg: TranscodeEncoderConfig,

    /* Shared between streams */
    pub lock: Mutex<()>,
    /* Sync */
    pub b_master_sync: bool,
    pub id_master_sync: Option<Arc<Mutex<SoutStreamIdSys>>>,
    /* SPU's video */
    pub id_video: Option<Arc<Mutex<SoutStreamIdSys>>>,

    pub pcr_forwarding_enabled: bool,
    pub pcr_sync: Option<VlcPcrSync>,
    pub first_pcr_sent: bool,
    pub pcr_sync_has_input: bool,
    pub transcoded_stream_nb: u32,
}

/// Per-elementary-stream transcode state (`struct sout_stream_id_sys_t`).
pub struct SoutStreamIdSys {
    pub b_transcode: bool,
    pub b_error: AtomicBool,

    /* id of the out stream */
    pub downstream_id: Option<u64>,
    pub pf_transcode_downstream_add: Option<DownstreamAddCallback>,

    pub output_fifo: Mutex<VecDeque<VlcFrame>>,

    /* Decoder */
    pub p_decoder: Option<DecoderOwner>,

    pub fifo: StreamFifo,

    pub callbacks: StreamCallbacks,

    pub media: StreamMediaState,

    /* only rw from pf_*_format_update() */
    pub decoder_out: EsFormat,

    pub p_filterscfg: Option<SoutFiltersConfig>,

    /* Encoder */
    pub p_enccfg: Option<TranscodeEncoderConfig>,
    pub encoder: Option<TranscodeEncoder>,

    /* Sync */
    /// Incoming calculated PTS (`next_input_pts`).
    pub next_input_pts: Date,
    /// How much buffer is ahead of calculated PTS (`i_drift`).
    pub i_drift: VlcTick,

    pub es_id: Option<String>,

    pub pcr_helper: Option<TranscodeTrackPcrHelper>,
}

impl Default for SoutStreamIdSys {
    fn default() -> Self {
        Self {
            b_transcode: false,
            b_error: AtomicBool::new(false),
            downstream_id: None,
            pf_transcode_downstream_add: None,
            output_fifo: Mutex::new(VecDeque::new()),
            p_decoder: None,
            fifo: StreamFifo::default(),
            callbacks: StreamCallbacks::None,
            media: StreamMediaState::default(),
            decoder_out: EsFormat::default(),
            p_filterscfg: None,
            p_enccfg: None,
            encoder: None,
            next_input_pts: Date::default(),
            i_drift: 0,
            es_id: None,
            pcr_helper: None,
        }
    }
}

impl fmt::Debug for SoutStreamIdSys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SoutStreamIdSys")
            .field("b_transcode", &self.b_transcode)
            .field("b_error", &self.b_error.load(Ordering::Relaxed))
            .field("downstream_id", &self.downstream_id)
            .field("has_downstream_add", &self.pf_transcode_downstream_add.is_some())
            .field("callbacks", &self.callbacks)
            .field("media", &self.media)
            .field("decoder_out", &self.decoder_out)
            .field("p_filterscfg", &self.p_filterscfg)
            .field("p_enccfg", &self.p_enccfg)
            .field("encoder", &self.encoder)
            .field("next_input_pts", &self.next_input_pts)
            .field("i_drift", &self.i_drift)
            .field("es_id", &self.es_id)
            .field("pcr_helper", &self.pcr_helper)
            .finish()
    }
}

impl SoutStreamIdSys {
    /// Creates a new stream ID initialized for the given elementary stream category.
    pub fn new(category: EsCategory, es_id: Option<String>) -> Self {
        let (fifo, media) = match category {
            EsCategory::Video => (
                StreamFifo::default(),
                StreamMediaState::Video(VideoPipelineState::default()),
            ),
            EsCategory::Audio => (
                StreamFifo::new_audio(),
                StreamMediaState::Audio(AudioPipelineState::default()),
            ),
            EsCategory::Spu => (StreamFifo::new_spu(), StreamMediaState::Spu),
            EsCategory::Unknown | EsCategory::Data => (StreamFifo::default(), StreamMediaState::Spu),
        };
        Self {
            fifo,
            media,
            es_id,
            ..Self::default()
        }
    }

    /// Marks the stream as errored (`atomic_store(&id->b_error, true)`).
    pub fn set_error(&self) {
        self.b_error.store(true, Ordering::Release);
    }

    /// Returns whether the stream has encountered an error.
    pub fn has_error(&self) -> bool {
        self.b_error.load(Ordering::Acquire)
    }

    /// Registers downstream output via `pf_transcode_downstream_add` if configured.
    pub fn add_downstream(&mut self, stream: &mut SoutStream, orig: &EsFormat, current: &EsFormat) -> VlcResult<u64> {
        let Some(cb) = self.pf_transcode_downstream_add.as_ref() else {
            return Err(VlcError::NoObj);
        };
        let id = cb(stream, orig, current, self.es_id.as_deref())?;
        self.downstream_id = Some(id);
        Ok(id)
    }

    /// Pushes a packet into `output_fifo`.
    pub fn push_output(&self, frame: VlcFrame) -> VlcResult<()> {
        let mut guard = self
            .output_fifo
            .lock()
            .map_err(|_| VlcError::Generic("output fifo mutex poisoned".to_owned()))?;
        guard.push_back(frame);
        Ok(())
    }

    /// Pops all currently queued packets from `output_fifo`.
    pub fn drain_output(&self) -> VlcResult<Vec<VlcFrame>> {
        let mut guard = self
            .output_fifo
            .lock()
            .map_err(|_| VlcError::Generic("output fifo mutex poisoned".to_owned()))?;
        Ok(guard.drain(..).collect())
    }
}

/// SPU transcode operations declared in `transcode.h`.
pub trait TranscodeSpuOps {
    fn transcode_spu_init(
        &mut self,
        stream: &mut SoutStream,
        fmt: &EsFormat,
        id: &mut SoutStreamIdSys,
    ) -> VlcResult<()>;

    fn transcode_spu_process(
        &mut self,
        stream: &mut SoutStream,
        id: &mut SoutStreamIdSys,
        input: Option<VlcFrame>,
    ) -> VlcResult<Vec<VlcFrame>>;

    fn transcode_spu_clean(&mut self, stream: &mut SoutStream, id: &mut SoutStreamIdSys);
}

/// Audio transcode operations declared in `transcode.h`.
pub trait TranscodeAudioOps {
    fn transcode_audio_init(
        &mut self,
        stream: &mut SoutStream,
        fmt: &EsFormat,
        id: &mut SoutStreamIdSys,
    ) -> VlcResult<()>;

    fn transcode_audio_process(
        &mut self,
        stream: &mut SoutStream,
        id: &mut SoutStreamIdSys,
        input: Option<VlcFrame>,
    ) -> VlcResult<Vec<VlcFrame>>;

    fn transcode_audio_clean(&mut self, stream: &mut SoutStream, id: &mut SoutStreamIdSys);
}

/// Video transcode operations declared in `transcode.h`.
pub trait TranscodeVideoOps {
    fn transcode_video_init(
        &mut self,
        stream: &mut SoutStream,
        fmt: &EsFormat,
        id: &mut SoutStreamIdSys,
    ) -> VlcResult<()>;

    fn transcode_video_process(
        &mut self,
        stream: &mut SoutStream,
        id: &mut SoutStreamIdSys,
        input: Option<VlcFrame>,
    ) -> VlcResult<Vec<VlcFrame>>;

    fn transcode_video_flush(&mut self, id: &mut SoutStreamIdSys);

    fn transcode_video_clean(&mut self, id: &mut SoutStreamIdSys);

    fn transcode_video_get_output_dimensions(
        &self,
        id: &SoutStreamIdSys,
    ) -> VlcResult<(u32, u32)>;

    fn transcode_video_push_spu(
        &mut self,
        stream: &mut SoutStream,
        id: &mut SoutStreamIdSys,
        subpic: Subpicture,
    );
}

/// Resolves the output video dimensions `(width, height)` for a video stream ID
/// (`transcode_video_get_output_dimensions` contract).
pub fn video_output_dimensions(id: &SoutStreamIdSys) -> VlcResult<(u32, u32)> {
    if !matches!(id.media, StreamMediaState::Video(_)) {
        return Err(VlcError::InvalidArg("stream is not a video stream".to_owned()));
    }
    if let Some(enc) = &id.encoder {
        let w = if enc.fmt_out.video.visible_width != 0 {
            enc.fmt_out.video.visible_width
        } else {
            enc.fmt_out.video.width
        };
        let h = if enc.fmt_out.video.visible_height != 0 {
            enc.fmt_out.video.visible_height
        } else {
            enc.fmt_out.video.height
        };
        if w != 0 && h != 0 {
            return Ok((w, h));
        }
    }
    let w = if id.decoder_out.video.visible_width != 0 {
        id.decoder_out.video.visible_width
    } else {
        id.decoder_out.video.width
    };
    let h = if id.decoder_out.video.visible_height != 0 {
        id.decoder_out.video.visible_height
    } else {
        id.decoder_out.video.height
    };
    if w == 0 || h == 0 {
        return Err(VlcError::Generic("video output dimensions unavailable".to_owned()));
    }
    Ok((w, h))
}

/// Pushes a subpicture onto a video stream's SPU compositor state (`transcode_video_push_spu` contract).
pub fn video_push_spu(id: &mut SoutStreamIdSys, subpic: Subpicture) -> VlcResult<()> {
    match &mut id.media {
        StreamMediaState::Video(video) => {
            let spu = video.p_spu.get_or_insert_with(SpuState::default);
            spu.pending.push_back(subpic);
            Ok(())
        }
        _ => Err(VlcError::InvalidArg("stream is not a video stream".to_owned())),
    }
}

/// Releases video filter chains, blender, and decoder/video contexts (`transcode_video_clean` contract).
pub fn video_clean(id: &mut SoutStreamIdSys) {
    if let StreamMediaState::Video(video) = &mut id.media {
        video.remove_all_filters();
        video.p_spu_blender = None;
        video.p_spu = None;
        video.dec_dev = None;
        video.enc_vctx_in = None;
    }
    dec_delete(id.p_decoder.take());
    id.encoder = None;
    id.decoder_out.clean();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn master_sync_max_drift_is_100ms() {
        assert_eq!(MASTER_SYNC_MAX_DRIFT, 100_000);
        assert_eq!(ms_from_vlc_tick(MASTER_SYNC_MAX_DRIFT), 100);
    }

    #[test]
    fn sout_filters_config_clean_preserves_reorient_and_clears_deinterlace_cfg() {
        let mut cfg = SoutFiltersConfig::init();
        cfg.filters = Some("scale".to_owned());
        cfg.video.deinterlace = Some("yadif".to_owned());
        cfg.video.deinterlace_cfg.push(ConfigChainItem::new("mode", Some("x2".to_owned())));
        cfg.video.spu_sources = Some("logo".to_owned());
        cfg.video.reorient = true;

        cfg.clean();

        assert!(cfg.filters.is_none());
        assert!(cfg.video.deinterlace.is_none());
        assert!(cfg.video.deinterlace_cfg.is_empty());
        assert!(cfg.video.spu_sources.is_none());
        assert!(cfg.video.reorient);
    }

    #[test]
    fn es_format_set_meta_only_overwrites_present_strings() {
        let mut dst = EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"));
        dst.group = 1;
        dst.id = 10;
        dst.language = Some("eng".to_owned());
        dst.description = Some("Original".to_owned());

        let mut src = EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"opus"));
        src.group = 2;
        src.id = 22;
        src.language = None;
        src.description = Some("Updated".to_owned());

        es_format_set_meta(&mut dst, &src);

        assert_eq!(dst.group, 2);
        assert_eq!(dst.id, 22);
        assert_eq!(dst.language.as_deref(), Some("eng"));
        assert_eq!(dst.description.as_deref(), Some("Updated"));
    }

    #[test]
    fn transcode_remove_filters_and_video_dimensions() {
        let mut chain = Some(FilterChain {
            category: EsCategory::Video,
            filters: vec!["deinterlace".to_owned()],
        });
        transcode_remove_filters(&mut chain);
        assert!(chain.is_none());

        let mut id = SoutStreamIdSys::new(EsCategory::Video, Some("video/0".to_owned()));
        id.decoder_out.video.width = 1920;
        id.decoder_out.video.height = 1080;
        assert_eq!(video_output_dimensions(&id), Ok((1920, 1080)));

        video_push_spu(
            &mut id,
            Subpicture {
                start: VLC_TICK_0,
                stop: VLC_TICK_0 + vlc_tick_from_sec(2),
                ..Subpicture::default()
            },
        )
        .expect("push spu");
        assert!(matches!(
            &id.media,
            StreamMediaState::Video(v) if v.p_spu.as_ref().is_some_and(|s| s.pending.len() == 1)
        ));

        video_clean(&mut id);
        assert!(matches!(
            &id.media,
            StreamMediaState::Video(v) if v.p_spu.is_none() && v.p_f_chain.is_none()
        ));
    }

    #[test]
    fn date_increment_tracks_remainder_accurately() {
        let mut d = Date::new(48_000, 1);
        d.set(VLC_TICK_0);
        // 1024 samples at 48 kHz = 21_333.333... us
        let t1 = d.increment(1024);
        let t2 = d.increment(1024);
        let t3 = d.increment(1024);
        assert_eq!(t1, VLC_TICK_0 + 21_333);
        assert_eq!(t2, VLC_TICK_0 + 42_666);
        assert_eq!(t3, VLC_TICK_0 + 64_000);
    }
}
