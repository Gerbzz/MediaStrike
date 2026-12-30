//! Pure-Rust port of `videolan/vlc` `modules/stream_out/transcode/video.c`.
//!
//! Video transcoding stream-output pipeline: decoder setup, dynamic format
//! updates, deinterlace/FPS/user filter chains, subpicture blending, encoder
//! configuration and draining, and EOS block tagging.
//!
//! Upstream provenance: `modules/stream_out/transcode/video.c`
//! Copyright (C) 2003-2009 VLC authors and VideoLAN
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Frame/block flag marking the end of an elementary stream sequence
/// (`BLOCK_FLAG_END_OF_SEQUENCE`).
pub const BLOCK_FLAG_END_OF_SEQUENCE: u32 = 1 << 11;

/// Log severity levels mirroring `msg_Dbg` / `msg_Info` / `msg_Warn` / `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

/// Opaque handle representing a downstream stream ID (`sout_stream_id_sys_t::downstream_id`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct DownstreamId(pub u64);

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub orientation: u32,
}

impl VideoFormat {
    /// Checks structural equivalence between two video formats (`video_format_IsSimilar`).
    pub fn is_similar(&self, other: &Self) -> bool {
        if self.chroma != other.chroma
            || self.width != other.width
            || self.height != other.height
            || self.visible_width != other.visible_width
            || self.visible_height != other.visible_height
            || self.x_offset != other.x_offset
            || self.y_offset != other.y_offset
            || self.orientation != other.orientation
        {
            return false;
        }
        if (self.sar_num as u64) * (other.sar_den as u64)
            != (other.sar_num as u64) * (self.sar_den as u64)
        {
            return false;
        }
        if (self.frame_rate as u64) * (other.frame_rate_base as u64)
            != (other.frame_rate as u64) * (self.frame_rate_base as u64)
        {
            return false;
        }
        true
    }
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub video: VideoFormat,
    pub group: i32,
    pub id: i32,
    pub language: Option<String>,
    pub description: Option<String>,
}

impl EsFormat {
    /// Initializes an elementary stream format (`es_format_Init`).
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            video: VideoFormat::default(),
            group: 0,
            id: 0,
            language: None,
            description: None,
        }
    }

    /// Resets fields back to default (`es_format_Clean`).
    pub fn clean(&mut self) {
        *self = Self::default();
    }

    /// Copies group, ES ID, language, and description metadata (`es_format_SetMeta`).
    pub fn set_meta(&mut self, src: &Self) {
        self.group = src.group;
        self.id = src.id;
        if let Some(lang) = &src.language {
            self.language = Some(lang.clone());
        }
        if let Some(desc) = &src.description {
            self.description = Some(desc.clone());
        }
    }
}

/// Video frame buffer (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub date: VlcTick,
    pub data: Vec<u8>,
}

impl Picture {
    /// Allocates a picture buffer from a `VideoFormat` (`picture_NewFromFormat`).
    pub fn new_from_format(fmt: &VideoFormat) -> Self {
        let pixel_count = (fmt.width as usize).saturating_mul(fmt.height as usize);
        Self {
            format: fmt.clone(),
            date: VLC_TICK_INVALID,
            data: vec![0u8; pixel_count],
        }
    }

    /// Copies picture payload and timing into `dst` (`picture_Copy`).
    pub fn copy_to(&self, dst: &mut Picture) {
        dst.date = self.date;
        dst.format = self.format.clone();
        dst.data = self.data.clone();
    }
}

/// Subpicture overlay input (`subpicture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Subpicture {
    pub id: u64,
    pub pts: VlcTick,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub alpha: u8,
    pub pixels: Vec<u8>,
}

/// Rendered subpicture ready for blending (`vlc_render_subpicture`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RenderedSubpicture {
    pub subpictures: Vec<Subpicture>,
}

/// Hardware decoder device handle (`vlc_decoder_device`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DecoderDevice {
    pub name: String,
}

/// Video context shared across decoder, filters, and encoder (`vlc_video_context`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoContext {
    pub device: Option<Arc<DecoderDevice>>,
    pub chroma: VlcFourcc,
}

/// Video-specific filter configuration (`sout_filters_config_t::video`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SoutVideoFilterConfig {
    pub deinterlace: Option<String>,
    pub deinterlace_cfg: Vec<(String, String)>,
    pub spu_sources: Option<String>,
    pub reorient: bool,
}

/// Transcode filter chain configuration (`sout_filters_config_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SoutFiltersConfig {
    pub filters: Option<String>,
    pub video: SoutVideoFilterConfig,
}

/// Video encoder configuration (`transcode_encoder_config_t::video`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TranscodeEncoderVideoConfig {
    pub bitrate: u32,
    pub scale: f32,
    pub width: u32,
    pub maxwidth: u32,
    pub height: u32,
    pub maxheight: u32,
    pub hurry_up: bool,
    pub fps: VlcRational,
    pub threads_count: u32,
    pub threads_pool_size: u32,
}

/// Encoder configuration (`transcode_encoder_config_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TranscodeEncoderConfig {
    pub codec: VlcFourcc,
    pub name: Option<String>,
    pub lang: Option<String>,
    pub video: TranscodeEncoderVideoConfig,
}

/// Single stage in a `FilterChain` (`filter_t`).
pub trait FilterStage {
    fn name(&self) -> &str;
    fn fmt_out(&self) -> &EsFormat;
    fn vctx_out(&self) -> Option<&VideoContext> {
        None
    }
    fn filter(&mut self, pic: Option<Picture>) -> Option<Picture>;
    fn flush(&mut self) {}
}

/// Ordered chain of video filters (`filter_chain_t`).
pub struct FilterChain {
    pub allow_output_format_change: bool,
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub vctx_in: Option<VideoContext>,
    pub vctx_out: Option<VideoContext>,
    stages: Vec<Box<dyn FilterStage>>,
}

impl FilterChain {
    /// Creates a new video filter chain (`filter_chain_NewVideo`).
    pub fn new_video(allow_output_format_change: bool) -> Self {
        Self {
            allow_output_format_change,
            fmt_in: EsFormat::default(),
            fmt_out: EsFormat::default(),
            vctx_in: None,
            vctx_out: None,
            stages: Vec::new(),
        }
    }

    /// Resets the filter chain endpoints (`filter_chain_Reset`).
    pub fn reset(
        &mut self,
        fmt_in: &EsFormat,
        vctx_in: Option<VideoContext>,
        fmt_out: &EsFormat,
    ) {
        self.stages.clear();
        self.fmt_in = fmt_in.clone();
        self.fmt_out = fmt_out.clone();
        self.vctx_in = vctx_in.clone();
        self.vctx_out = vctx_in;
    }

    /// Returns true if no filter stages are attached (`filter_chain_IsEmpty`).
    pub fn is_empty(&self) -> bool {
        self.stages.is_empty()
    }

    /// Returns the chain output format (`filter_chain_GetFmtOut`).
    pub fn fmt_out(&self) -> &EsFormat {
        self.stages
            .last()
            .map(|s| s.fmt_out())
            .unwrap_or(&self.fmt_out)
    }

    /// Returns the chain output video context (`filter_chain_GetVideoCtxOut`).
    pub fn vctx_out(&self) -> Option<&VideoContext> {
        self.stages
            .last()
            .and_then(|s| s.vctx_out())
            .or(self.vctx_out.as_ref())
    }

    /// Appends a named filter stage (`filter_chain_AppendFilter`).
    pub fn append_filter(
        &mut self,
        name: &str,
        cfg: &[(String, String)],
        fmt_out: &EsFormat,
        backend: &mut dyn VideoBackend,
    ) -> VlcResult<()> {
        let cur_in = self.fmt_out().clone();
        let stage = backend.create_filter(name, cfg, &cur_in, fmt_out)?;
        if self.allow_output_format_change {
            self.fmt_out = stage.fmt_out().clone();
        } else {
            self.fmt_out = fmt_out.clone();
        }
        self.vctx_out = stage.vctx_out().cloned().or_else(|| self.vctx_out.clone());
        self.stages.push(stage);
        Ok(())
    }

    /// Parses a colon-separated filter string and appends each stage (`filter_chain_AppendFromString`).
    pub fn append_from_string(
        &mut self,
        spec: &str,
        backend: &mut dyn VideoBackend,
    ) -> VlcResult<()> {
        let target_out = self.fmt_out.clone();
        for (name, cfg) in parse_filter_chain_string(spec) {
            self.append_filter(&name, &cfg, &target_out, backend)?;
        }
        Ok(())
    }

    /// Appends a format converter stage (`filter_chain_AppendConverter`).
    pub fn append_converter(
        &mut self,
        fmt_out: Option<&EsFormat>,
        backend: &mut dyn VideoBackend,
    ) -> VlcResult<()> {
        let cur_in = self.fmt_out().clone();
        let target_out = fmt_out.unwrap_or(&self.fmt_out).clone();
        let stage = backend.create_converter(&cur_in, &target_out)?;
        self.fmt_out = stage.fmt_out().clone();
        self.vctx_out = stage.vctx_out().cloned().or_else(|| self.vctx_out.clone());
        self.stages.push(stage);
        Ok(())
    }

    /// Passes a picture (or `None` to drain) through every stage (`filter_chain_VideoFilter`).
    pub fn video_filter(&mut self, pic: Option<Picture>) -> Option<Picture> {
        let mut current = pic;
        for stage in &mut self.stages {
            current = stage.filter(current);
        }
        current
    }

    /// Flushes all stages in the chain (`filter_chain_VideoFlush`).
    pub fn video_flush(&mut self) {
        for stage in &mut self.stages {
            stage.flush();
        }
    }
}

/// Parses a VLC filter specification string like `"deinterlace:scale{width=1280,height=720}"`.
pub fn parse_filter_chain_string(spec: &str) -> Vec<(String, Vec<(String, String)>)> {
    let mut entries = Vec::new();
    let mut start = 0usize;
    let mut brace_depth = 0usize;
    for (idx, ch) in spec.char_indices() {
        match ch {
            '{' => brace_depth += 1,
            '}' => brace_depth = brace_depth.saturating_sub(1),
            ':' if brace_depth == 0 => {
                if let Some(parsed) = parse_single_filter_entry(&spec[start..idx]) {
                    entries.push(parsed);
                }
                start = idx + 1;
            }
            _ => {}
        }
    }
    if start < spec.len()
        && let Some(parsed) = parse_single_filter_entry(&spec[start..])
    {
        entries.push(parsed);
    }
    entries
}

fn parse_single_filter_entry(raw: &str) -> Option<(String, Vec<(String, String)>)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(open) = trimmed.find('{') {
        let name = trimmed[..open].trim().to_string();
        if name.is_empty() {
            return None;
        }
        let rest = trimmed[open + 1..].trim();
        let inner = rest.strip_suffix('}').unwrap_or(rest);
        let mut cfg = Vec::new();
        for pair in inner.split(',') {
            let p = pair.trim();
            if p.is_empty() {
                continue;
            }
            if let Some((k, v)) = p.split_once('=') {
                cfg.push((k.trim().to_string(), v.trim().to_string()));
            } else {
                cfg.push((p.to_string(), String::new()));
            }
        }
        Some((name, cfg))
    } else {
        Some((trimmed.to_string(), Vec::new()))
    }
}

/// Video decoder interface (`decoder_t`).
pub trait VideoDecoder {
    fn fmt_in(&self) -> &EsFormat;
    fn fmt_out(&self) -> &EsFormat;
    fn has_module(&self) -> bool;
    fn decode(
        &mut self,
        in_block: Option<VlcFrame>,
        ctx: &mut DecoderCallbackContext<'_>,
    ) -> VlcResult<()>;
}

/// Transcode video encoder interface (`transcode_encoder_t`).
pub trait VideoEncoder {
    fn is_opened(&self) -> bool;
    fn format_in(&self) -> &EsFormat;
    fn format_out(&self) -> &EsFormat;
    fn update_format_in(&mut self, fmt: &EsFormat, cfg: &TranscodeEncoderConfig);
    fn video_configure(
        &mut self,
        dec_out: &VideoFormat,
        cfg: &TranscodeEncoderConfig,
        src: &VideoFormat,
        vctx_in: Option<&VideoContext>,
    );
    fn open(&mut self, cfg: &TranscodeEncoderConfig) -> VlcResult<()>;
    fn close(&mut self);
    fn encode(&mut self, pic: Picture) -> Vec<VlcFrame>;
    fn drain(&mut self) -> VlcResult<Vec<VlcFrame>>;
}

/// Subpicture unit engine (`spu_t`).
pub trait SpuEngine {
    fn change_sources(&mut self, sources: &str);
    fn put_subpicture(&mut self, subpic: Subpicture);
    fn render(
        &mut self,
        fmt_src: &VideoFormat,
        fmt_dst: &VideoFormat,
        now: VlcTick,
        pts: VlcTick,
    ) -> Option<RenderedSubpicture>;
}

/// Subpicture blender filter (`vlc_blender_t`).
pub trait SubpictureBlender {
    fn blend(&mut self, pic: &mut Picture, subpic: &RenderedSubpicture);
}

/// Host environment / module factory used by the video transcode pipeline.
pub trait VideoBackend {
    fn hw_dec_enabled(&self) -> bool;
    fn create_decoder_device(&mut self) -> Option<Arc<DecoderDevice>>;
    fn load_decoder(
        &mut self,
        fmt: &EsFormat,
        id: &mut SoutStreamIdSys,
    ) -> Option<Box<dyn VideoDecoder>>;
    fn create_encoder(&mut self, fmt_out: &EsFormat) -> VlcResult<Box<dyn VideoEncoder>>;
    fn create_filter(
        &mut self,
        name: &str,
        cfg: &[(String, String)],
        fmt_in: &EsFormat,
        fmt_out: &EsFormat,
    ) -> VlcResult<Box<dyn FilterStage>>;
    fn create_converter(
        &mut self,
        fmt_in: &EsFormat,
        fmt_out: &EsFormat,
    ) -> VlcResult<Box<dyn FilterStage>>;
    fn create_spu(&mut self) -> Option<Box<dyn SpuEngine>>;
    fn create_blender(&mut self, fmt: &VideoFormat) -> Option<Box<dyn SubpictureBlender>>;
    fn downstream_add(
        &mut self,
        orig: &EsFormat,
        current: &EsFormat,
        es_id: Option<&str>,
    ) -> Option<DownstreamId>;
    fn now(&self) -> VlcTick;
    fn log(&mut self, level: LogLevel, msg: &str);
}

/// Context passed into decoder callbacks (`decoder_owner` / `decoder_owner_callbacks`).
pub struct DecoderCallbackContext<'a> {
    pub id: &'a mut SoutStreamIdSys,
    pub backend: &'a mut dyn VideoBackend,
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
}

impl<'a> DecoderCallbackContext<'a> {
    /// Callback equivalent to `video_get_decoder_device`.
    pub fn get_decoder_device(&mut self) -> Option<Arc<DecoderDevice>> {
        video_get_decoder_device(self.id, self.backend)
    }

    /// Callback equivalent to `video_update_format_decoder`.
    pub fn update_format(&mut self, vctx: Option<VideoContext>) -> VlcResult<()> {
        video_update_format_decoder(
            self.id,
            self.backend,
            &self.fmt_in,
            &self.fmt_out,
            vctx,
        )
    }

    /// Callback equivalent to `decoder_queue_video`.
    pub fn queue_video(&mut self, pic: Picture) {
        decoder_queue_video(self.id, self.backend, pic);
    }
}

/// Per-stream transcode state (`sout_stream_id_sys_t`, video union fields).
pub struct SoutStreamIdSys {
    pub b_transcode: bool,
    pub b_error: AtomicBool,
    pub downstream_id: Option<DownstreamId>,
    pub output_fifo: Mutex<VecDeque<VlcFrame>>,
    pub decoder: Option<Box<dyn VideoDecoder>>,
    pub f_chain: Option<FilterChain>,
    pub uf_chain: Option<FilterChain>,
    pub final_conv_static: Option<FilterChain>,
    pub spu_blender: Option<Box<dyn SubpictureBlender>>,
    pub spu: Option<Box<dyn SpuEngine>>,
    pub dec_dev: Option<Arc<DecoderDevice>>,
    pub enc_vctx_in: Option<VideoContext>,
    pub decoder_out: Mutex<EsFormat>,
    pub reconfig_lock: Arc<Mutex<()>>,
    pub filterscfg: SoutFiltersConfig,
    pub enccfg: TranscodeEncoderConfig,
    pub encoder: Option<Box<dyn VideoEncoder>>,
    pub es_id: Option<String>,
}

impl SoutStreamIdSys {
    /// Creates a new video transcode stream state with the given filter & encoder configs.
    pub fn new(filterscfg: SoutFiltersConfig, enccfg: TranscodeEncoderConfig) -> Self {
        Self {
            b_transcode: false,
            b_error: AtomicBool::new(false),
            downstream_id: None,
            output_fifo: Mutex::new(VecDeque::new()),
            decoder: None,
            f_chain: None,
            uf_chain: None,
            final_conv_static: None,
            spu_blender: None,
            spu: None,
            dec_dev: None,
            enc_vctx_in: None,
            decoder_out: Mutex::new(EsFormat::default()),
            reconfig_lock: Arc::new(Mutex::new(())),
            filterscfg,
            enccfg,
            encoder: None,
            es_id: None,
        }
    }
}

/// Holds or lazily creates the shared decoder device (`TranscodeHoldDecoderDevice`).
pub fn transcode_hold_decoder_device(
    id: &mut SoutStreamIdSys,
    backend: &mut dyn VideoBackend,
) -> Option<Arc<DecoderDevice>> {
    if id.dec_dev.is_none() {
        id.dec_dev = backend.create_decoder_device();
    }
    id.dec_dev.as_ref().map(Arc::clone)
}

/// Encoder device callback (`video_get_encoder_device`).
pub fn video_get_encoder_device(
    id: &mut SoutStreamIdSys,
    backend: &mut dyn VideoBackend,
) -> Option<Arc<DecoderDevice>> {
    transcode_hold_decoder_device(id, backend)
}

/// Decoder device callback (`video_get_decoder_device`).
pub fn video_get_decoder_device(
    id: &mut SoutStreamIdSys,
    backend: &mut dyn VideoBackend,
) -> Option<Arc<DecoderDevice>> {
    if !backend.hw_dec_enabled() {
        return None;
    }
    transcode_hold_decoder_device(id, backend)
}

/// Formats the debug line emitted by `debug_format` in `video.c`.
pub fn format_debug_string(fmt: &EsFormat) -> String {
    format!(
        "format now {}/{} {}x{}({}x{}) ø{}",
        fmt.codec,
        fmt.video.chroma,
        fmt.video.visible_width,
        fmt.video.visible_height,
        fmt.video.width,
        fmt.video.height,
        fmt.video.orientation
    )
}

fn debug_format(backend: &mut dyn VideoBackend, fmt: &EsFormat) {
    let msg = format_debug_string(fmt);
    backend.log(LogLevel::Debug, &msg);
}

/// Allocates a buffer for a video filter (`transcode_video_filter_buffer_new`).
pub fn transcode_video_filter_buffer_new(fmt_out: &EsFormat) -> Picture {
    assert_eq!(
        fmt_out.video.chroma, fmt_out.codec,
        "filter output chroma must match codec"
    );
    Picture::new_from_format(&fmt_out.video)
}

/// Allocates an input buffer for the video encoder (`video_new_buffer_encoder`).
pub fn video_new_buffer_encoder(encoder: &dyn VideoEncoder) -> Picture {
    Picture::new_from_format(&encoder.format_in().video)
}

fn transcode_remove_filters(chain: &mut Option<FilterChain>) {
    *chain = None;
}

/// Handles decoder output format changes and initializes/reconfigures filters and encoder
/// (`video_update_format_decoder`).
pub fn video_update_format_decoder(
    id: &mut SoutStreamIdSys,
    backend: &mut dyn VideoBackend,
    dec_fmt_in: &EsFormat,
    dec_fmt_out: &EsFormat,
    vctx: Option<VideoContext>,
) -> VlcResult<()> {
    if id.b_error.load(Ordering::Acquire) {
        return Err(VlcError::Generic("stream is in error state".into()));
    }

    let reconfig_lock = Arc::clone(&id.reconfig_lock);
    let reconfig_guard = reconfig_lock
        .lock()
        .map_err(|_| VlcError::Generic("reconfig lock poisoned".into()))?;

    let encoder_opened = id.encoder.as_ref().is_some_and(|e| e.is_opened());
    if encoder_opened {
        let is_similar = id
            .decoder_out
            .lock()
            .map(|out| dec_fmt_out.video.is_similar(&out.video))
            .unwrap_or(false);
        if is_similar {
            drop(reconfig_guard);
            return Ok(());
        }

        transcode_remove_filters(&mut id.final_conv_static);
        transcode_remove_filters(&mut id.uf_chain);
        transcode_remove_filters(&mut id.f_chain);
    } else if id.encoder.is_none() {
        match backend.create_encoder(dec_fmt_out) {
            Ok(enc) => id.encoder = Some(enc),
            Err(err) => {
                drop(reconfig_guard);
                return Err(err);
            }
        }
    }

    let new_decoder_out = {
        let mut out = id
            .decoder_out
            .lock()
            .map_err(|_| VlcError::Generic("decoder_out lock poisoned".into()))?;
        *out = dec_fmt_out.clone();
        // Decoders sometimes reset fmt_out; preserve ES metadata from fmt_in.
        out.set_meta(dec_fmt_in);
        out.clone()
    };

    let init_res = transcode_video_filters_init(
        backend,
        &id.filterscfg.clone(),
        &new_decoder_out,
        vctx.clone(),
        &new_decoder_out,
        id,
    );
    if init_res.is_err() {
        backend.log(
            LogLevel::Error,
            "Could not update transcode chain to new format",
        );
        cleanup_on_format_update_error(id);
        drop(reconfig_guard);
        return Err(VlcError::Generic(
            "Could not update transcode chain to new format".into(),
        ));
    }

    let (enc_vctx, out_fmt) = if let Some(uf) = &id.uf_chain {
        (uf.vctx_out().cloned(), uf.fmt_out().clone())
    } else if let Some(f) = &id.f_chain {
        (f.vctx_out().cloned(), f.fmt_out().clone())
    } else {
        (vctx, new_decoder_out)
    };

    let need_open = id.encoder.as_ref().is_some_and(|e| !e.is_opened());
    if need_open {
        let enccfg = id.enccfg.clone();
        if let Some(enc) = id.encoder.as_mut() {
            enc.video_configure(
                &dec_fmt_out.video,
                &enccfg,
                &out_fmt.video,
                enc_vctx.as_ref(),
            );
            if enc.open(&enccfg).is_err() {
                cleanup_on_format_update_error(id);
                drop(reconfig_guard);
                return Err(VlcError::Generic("transcode encoder open failed".into()));
            }
        }
    }

    let encoder_fmt = id
        .encoder
        .as_ref()
        .ok_or_else(|| VlcError::Generic("missing encoder".into()))?
        .format_in()
        .clone();

    if !encoder_fmt.video.is_similar(&out_fmt.video) {
        if id.final_conv_static.is_none() {
            id.final_conv_static = Some(FilterChain::new_video(false));
        }
        if let Some(conv) = id.final_conv_static.as_mut() {
            conv.reset(&out_fmt, enc_vctx, &encoder_fmt);
            if conv.append_converter(None, backend).is_err() {
                cleanup_on_format_update_error(id);
                drop(reconfig_guard);
                return Err(VlcError::Generic(
                    "final converter filter chain failed".into(),
                ));
            }
        }
    }

    drop(reconfig_guard);

    if id.downstream_id.is_none() {
        let enc_fmt_out = id
            .encoder
            .as_ref()
            .ok_or_else(|| VlcError::Generic("missing encoder".into()))?
            .format_out()
            .clone();
        id.downstream_id =
            backend.downstream_add(dec_fmt_in, &enc_fmt_out, id.es_id.as_deref());
    }

    if id.downstream_id.is_none() {
        let reconfig_lock = Arc::clone(&id.reconfig_lock);
        let _guard = reconfig_lock.lock();
        cleanup_on_format_update_error(id);
        return Err(VlcError::Generic("downstream_add failed".into()));
    }

    backend.log(LogLevel::Info, "video format update success");
    Ok(())
}

fn cleanup_on_format_update_error(id: &mut SoutStreamIdSys) {
    id.b_error.store(true, Ordering::Release);
    transcode_remove_filters(&mut id.final_conv_static);
    if let Some(enc) = id.encoder.as_mut()
        && enc.is_opened()
    {
        enc.close();
    }
    transcode_remove_filters(&mut id.uf_chain);
    transcode_remove_filters(&mut id.f_chain);
}

/// Initializes the video filter chain (`transcode_video_filters_init`).
pub fn transcode_video_filters_init(
    backend: &mut dyn VideoBackend,
    cfg: &SoutFiltersConfig,
    src: &EsFormat,
    src_ctx: Option<VideoContext>,
    dst: &EsFormat,
    id: &mut SoutStreamIdSys,
) -> VlcResult<()> {
    let mut chain = FilterChain::new_video(false);
    chain.reset(src, src_ctx.clone(), src);

    let mut cur_src = src.clone();
    let mut cur_ctx = src_ctx;

    // Deinterlace
    if let Some(deinterlace) = &cfg.video.deinterlace {
        let _ = chain.append_filter(deinterlace, &cfg.video.deinterlace_cfg, &cur_src, backend);
        cur_src = chain.fmt_out().clone();
        cur_ctx = chain.vctx_out().cloned();
    }

    // FPS conversion
    if id.enccfg.video.fps.num > 0
        && id.enccfg.video.fps.den > 0
        && (id.enccfg.video.fps.num != cur_src.video.frame_rate
            || id.enccfg.video.fps.den != cur_src.video.frame_rate_base)
    {
        let mut fps_dst = cur_src.clone();
        fps_dst.video.frame_rate = id.enccfg.video.fps.num;
        fps_dst.video.frame_rate_base = id.enccfg.video.fps.den;
        let _ = chain.append_filter("fps", &[], &fps_dst, backend);
        cur_src = chain.fmt_out().clone();
        cur_ctx = chain.vctx_out().cloned();
    }

    id.f_chain = Some(chain);

    // User filters
    if let Some(user_filters) = &cfg.filters {
        backend.log(LogLevel::Debug, "adding user filters");
        let mut uf_chain = FilterChain::new_video(true);
        uf_chain.reset(&cur_src, cur_ctx, dst);
        let _ = uf_chain.append_from_string(user_filters, backend);
        cur_src = uf_chain.fmt_out().clone();
        debug_format(backend, &cur_src);
        id.uf_chain = Some(uf_chain);
    }

    // Update encoder so it matches filter output
    if let Some(enc) = id.encoder.as_mut() {
        enc.update_format_in(&cur_src, &id.enccfg);
    }

    // SPU sources
    if let Some(spu_sources) = &cfg.video.spu_sources {
        if id.spu.is_none() {
            id.spu = backend.create_spu();
        }
        if let Some(spu) = id.spu.as_mut() {
            spu.change_sources(spu_sources);
        }
    }

    Ok(())
}

/// Initializes a video transcoding stream (`transcode_video_init`).
pub fn transcode_video_init(
    backend: &mut dyn VideoBackend,
    fmt: &EsFormat,
    id: &mut SoutStreamIdSys,
) -> VlcResult<()> {
    let msg = format!(
        "creating video transcoding from fcc=`{}' to fcc=`{}'",
        fmt.codec, id.enccfg.codec
    );
    backend.log(LogLevel::Debug, &msg);

    if let Ok(mut fifo) = id.output_fifo.lock() {
        fifo.clear();
    } else {
        return Err(VlcError::NoMem);
    }

    id.b_transcode = true;
    if let Ok(mut out) = id.decoder_out.lock() {
        *out = EsFormat::init(EsCategory::Video, VlcFourcc(0));
    }

    let decoder = backend.load_decoder(fmt, id);
    match decoder {
        Some(dec) if dec.has_module() => {
            let dec_fmt_out = dec.fmt_out().clone();
            id.decoder = Some(dec);
            if let Ok(mut out) = id.decoder_out.lock()
                && out.codec == VlcFourcc(0)
            {
                *out = dec_fmt_out;
            }
            Ok(())
        }
        _ => {
            backend.log(LogLevel::Error, "cannot find video decoder");
            if let Ok(mut out) = id.decoder_out.lock() {
                out.clean();
            }
            Err(VlcError::Generic("cannot find video decoder".into()))
        }
    }
}

/// Flushes all active video filter chains (`transcode_video_flush`).
pub fn transcode_video_flush(id: &mut SoutStreamIdSys) {
    if let Some(chain) = id.f_chain.as_mut() {
        chain.video_flush();
    }
    if let Some(chain) = id.uf_chain.as_mut() {
        chain.video_flush();
    }
    if let Some(chain) = id.final_conv_static.as_mut() {
        chain.video_flush();
    }
}

/// Releases all video transcode resources (`transcode_video_clean`).
pub fn transcode_video_clean(id: &mut SoutStreamIdSys) {
    if let Some(mut enc) = id.encoder.take() {
        if enc.is_opened() {
            enc.close();
        }
    }
    if let Ok(mut out) = id.decoder_out.lock() {
        out.clean();
    }
    transcode_remove_filters(&mut id.f_chain);
    transcode_remove_filters(&mut id.uf_chain);
    transcode_remove_filters(&mut id.final_conv_static);
    id.spu_blender = None;
    id.spu = None;
    id.dec_dev = None;
    if let Ok(mut fifo) = id.output_fifo.lock() {
        fifo.clear();
    }
}

/// Pushes a subpicture into the stream's SPU engine (`transcode_video_push_spu`).
pub fn transcode_video_push_spu(
    backend: &mut dyn VideoBackend,
    id: &mut SoutStreamIdSys,
    subpicture: Subpicture,
) {
    if id.spu.is_none() {
        id.spu = backend.create_spu();
    }
    if let Some(spu) = id.spu.as_mut() {
        spu.put_subpicture(subpicture);
    }
}

/// Queries visible output dimensions (`transcode_video_get_output_dimensions`).
pub fn transcode_video_get_output_dimensions(id: &SoutStreamIdSys) -> VlcResult<(u32, u32)> {
    let out = id
        .decoder_out
        .lock()
        .map_err(|_| VlcError::Generic("decoder_out lock poisoned".into()))?;
    let w = out.video.visible_width;
    let h = out.video.visible_height;
    if w > 0 && h > 0 {
        Ok((w, h))
    } else {
        Err(VlcError::Generic(
            "output dimensions not yet initialized".into(),
        ))
    }
}

/// Overlays any active subpictures onto `pic` (`RenderSubpictures`).
pub fn render_subpictures(
    id: &mut SoutStreamIdSys,
    backend: &mut dyn VideoBackend,
    mut pic: Picture,
) -> Picture {
    if id.spu.is_none() {
        return pic;
    }

    let outfmt = match id.decoder_out.lock() {
        Ok(guard) => guard.video.clone(),
        Err(_) => return pic,
    };

    let mut fmt = pic.format.clone();
    if fmt.visible_width == 0 || fmt.visible_height == 0 {
        fmt.visible_width = fmt.width;
        fmt.visible_height = fmt.height;
        fmt.x_offset = 0;
        fmt.y_offset = 0;
    }
    fmt.sar_den = 1;
    fmt.sar_num = 1;

    let now = backend.now();
    let rendered = id
        .spu
        .as_mut()
        .and_then(|spu| spu.render(&fmt, &outfmt, now, pic.date));

    if let Some(subpic) = rendered {
        let f_chain_empty = id.f_chain.as_ref().is_none_or(|c| c.is_empty());
        if f_chain_empty
            && let Some(enc) = id.encoder.as_deref()
        {
            // Input picture may be read-only when no filter copied it.
            let mut tmp = video_new_buffer_encoder(enc);
            pic.copy_to(&mut tmp);
            pic = tmp;
        }
        if id.spu_blender.is_none() {
            id.spu_blender = backend.create_blender(&fmt);
        }
        if let Some(blender) = id.spu_blender.as_mut() {
            blender.blend(&mut pic, &subpic);
        }
    }

    pic
}

/// Sets `flag` on the last frame in `out` (`tag_last_block_with_flag`).
pub fn tag_last_block_with_flag(out: &mut [VlcFrame], flag: u32) {
    if let Some(last) = out.last_mut() {
        last.flags |= flag;
    }
}

/// Runs a decoded picture through primary/secondary filter chains, SPU overlay,
/// and the encoder, draining buffered frames (`transcode_process_picture`).
pub fn transcode_process_picture(
    id: &mut SoutStreamIdSys,
    backend: &mut dyn VideoBackend,
    pic: Picture,
    out: &mut Vec<VlcFrame>,
) -> VlcResult<()> {
    let mut p_in = Some(pic);
    loop {
        if let Some(f_chain) = id.f_chain.as_mut() {
            p_in = f_chain.video_filter(p_in.take());
        } else {
            p_in = p_in.take();
        }

        let Some(inner_pic) = p_in.take() else {
            break;
        };

        let mut inner_opt = Some(inner_pic);
        loop {
            if let Some(uf_chain) = id.uf_chain.as_mut() {
                inner_opt = uf_chain.video_filter(inner_opt.take());
            }
            if let Some(conv) = id.final_conv_static.as_mut() {
                inner_opt = conv.video_filter(inner_opt.take());
            }

            let Some(filtered) = inner_opt.take() else {
                break;
            };

            let rendered_pic = render_subpictures(id, backend, filtered);
            if let Some(enc) = id.encoder.as_mut() {
                let mut encoded = enc.encode(rendered_pic);
                out.append(&mut encoded);
            }
        }
    }

    Ok(())
}

/// Decoder picture queue callback (`decoder_queue_video`).
pub fn decoder_queue_video(
    id: &mut SoutStreamIdSys,
    backend: &mut dyn VideoBackend,
    pic: Picture,
) {
    let mut blocks = Vec::new();
    let res = transcode_process_picture(id, backend, pic, &mut blocks);
    if blocks.is_empty() {
        return;
    }

    if res.is_err() {
        id.b_error.store(true, Ordering::Release);
    }

    if let Ok(mut fifo) = id.output_fifo.lock() {
        if id.b_error.load(Ordering::Acquire) {
            return;
        }
        for blk in blocks {
            fifo.push_back(blk);
        }
    }
}

/// Processes one input packet (or `None` to drain) through the video transcode pipeline
/// (`transcode_video_process`).
pub fn transcode_video_process(
    backend: &mut dyn VideoBackend,
    id: &mut SoutStreamIdSys,
    in_block: Option<VlcFrame>,
    out: &mut Vec<VlcFrame>,
) -> VlcResult<()> {
    out.clear();

    let is_drain = in_block.is_none();
    let b_eos = in_block
        .as_ref()
        .is_some_and(|b| (b.flags & BLOCK_FLAG_END_OF_SEQUENCE) != 0);

    let mut decoder = id
        .decoder
        .take()
        .ok_or_else(|| VlcError::Generic("missing video decoder".into()))?;
    let dec_fmt_in = decoder.fmt_in().clone();
    let dec_fmt_out = decoder.fmt_out().clone();

    let dec_res = {
        let mut ctx = DecoderCallbackContext {
            id,
            backend,
            fmt_in: dec_fmt_in,
            fmt_out: dec_fmt_out,
        };
        decoder.decode(in_block, &mut ctx)
    };
    id.decoder = Some(decoder);

    if dec_res.is_err() {
        return Err(VlcError::Generic("video decoder error".into()));
    }

    // Encoder creation depends on decoder's format_update callback.
    if id.encoder.is_none() {
        return Ok(());
    }

    let mut drained = Vec::new();
    let has_error = {
        let mut fifo = id
            .output_fifo
            .lock()
            .map_err(|_| VlcError::Generic("output_fifo lock poisoned".into()))?;
        let has_error = id.b_error.load(Ordering::Acquire);

        if !has_error
            && is_drain
            && id.encoder.as_ref().is_some_and(|e| e.is_opened())
        {
            backend.log(LogLevel::Debug, "Draining thread and waiting for that");
            if let Some(enc) = id.encoder.as_mut() {
                match enc.drain() {
                    Ok(blocks) => {
                        drained = blocks;
                        backend.log(LogLevel::Debug, "Draining done");
                    }
                    Err(_) => {
                        backend.log(LogLevel::Warn, "Draining failed");
                    }
                }
            }
        }

        if !has_error {
            out.extend(fifo.drain(..));
            out.append(&mut drained);
        }

        has_error
    };

    if b_eos {
        tag_last_block_with_flag(out, BLOCK_FLAG_END_OF_SEQUENCE);
    }

    if has_error {
        Err(VlcError::Generic("video transcode error".into()))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
    const NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
    const H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");

    fn make_video_fmt(chroma: VlcFourcc, w: u32, h: u32, fps_num: u32, fps_den: u32) -> EsFormat {
        let mut fmt = EsFormat::init(EsCategory::Video, chroma);
        fmt.video = VideoFormat {
            chroma,
            width: w,
            height: h,
            visible_width: w,
            visible_height: h,
            x_offset: 0,
            y_offset: 0,
            sar_num: 1,
            sar_den: 1,
            frame_rate: fps_num,
            frame_rate_base: fps_den,
            orientation: 0,
        };
        fmt
    }

    #[allow(dead_code)]
    struct PassThroughFilter {
        name: String,
        fmt_out: EsFormat,
        flushed: bool,
    }

    impl FilterStage for PassThroughFilter {
        fn name(&self) -> &str {
            &self.name
        }
        fn fmt_out(&self) -> &EsFormat {
            &self.fmt_out
        }
        fn filter(&mut self, pic: Option<Picture>) -> Option<Picture> {
            pic.map(|mut p| {
                p.format = self.fmt_out.video.clone();
                p
            })
        }
        fn flush(&mut self) {
            self.flushed = true;
        }
    }

    #[allow(dead_code)]
    struct TestEncoder {
        opened: bool,
        fmt_in: EsFormat,
        fmt_out: EsFormat,
        encoded_count: usize,
    }

    impl VideoEncoder for TestEncoder {
        fn is_opened(&self) -> bool {
            self.opened
        }
        fn format_in(&self) -> &EsFormat {
            &self.fmt_in
        }
        fn format_out(&self) -> &EsFormat {
            &self.fmt_out
        }
        fn update_format_in(&mut self, fmt: &EsFormat, _cfg: &TranscodeEncoderConfig) {
            self.fmt_in = fmt.clone();
        }
        fn video_configure(
            &mut self,
            _dec_out: &VideoFormat,
            cfg: &TranscodeEncoderConfig,
            src: &VideoFormat,
            _vctx_in: Option<&VideoContext>,
        ) {
            self.fmt_in.video = src.clone();
            self.fmt_in.video.chroma = NV12;
            self.fmt_in.codec = NV12;
            self.fmt_out = EsFormat::init(EsCategory::Video, cfg.codec);
            self.fmt_out.video = src.clone();
        }
        fn open(&mut self, _cfg: &TranscodeEncoderConfig) -> VlcResult<()> {
            self.opened = true;
            Ok(())
        }
        fn close(&mut self) {
            self.opened = false;
        }
        fn encode(&mut self, pic: Picture) -> Vec<VlcFrame> {
            self.encoded_count += 1;
            let mut frame = VlcFrame::new(vec![0xAA; 4]);
            frame.pts = pic.date;
            vec![frame]
        }
        fn drain(&mut self) -> VlcResult<Vec<VlcFrame>> {
            let mut tail = VlcFrame::new(vec![0xBB; 2]);
            tail.pts = VLC_TICK_0 + 99;
            Ok(vec![tail])
        }
    }

    struct TestDecoder {
        fmt_in: EsFormat,
        fmt_out: EsFormat,
        sent_format: bool,
    }

    impl VideoDecoder for TestDecoder {
        fn fmt_in(&self) -> &EsFormat {
            &self.fmt_in
        }
        fn fmt_out(&self) -> &EsFormat {
            &self.fmt_out
        }
        fn has_module(&self) -> bool {
            true
        }
        fn decode(
            &mut self,
            in_block: Option<VlcFrame>,
            ctx: &mut DecoderCallbackContext<'_>,
        ) -> VlcResult<()> {
            if !self.sent_format {
                self.sent_format = true;
                ctx.update_format(None)?;
            }
            if let Some(blk) = in_block {
                let mut pic = Picture::new_from_format(&self.fmt_out.video);
                pic.date = blk.pts;
                ctx.queue_video(pic);
            }
            Ok(())
        }
    }

    #[allow(dead_code)]
    struct TestSpu {
        sources: Vec<String>,
        queued: Vec<Subpicture>,
    }

    impl SpuEngine for TestSpu {
        fn change_sources(&mut self, sources: &str) {
            self.sources.push(sources.to_string());
        }
        fn put_subpicture(&mut self, subpic: Subpicture) {
            self.queued.push(subpic);
        }
        fn render(
            &mut self,
            _fmt_src: &VideoFormat,
            _fmt_dst: &VideoFormat,
            _now: VlcTick,
            _pts: VlcTick,
        ) -> Option<RenderedSubpicture> {
            if self.queued.is_empty() {
                None
            } else {
                Some(RenderedSubpicture {
                    subpictures: self.queued.clone(),
                })
            }
        }
    }

    struct TestBlender;
    impl SubpictureBlender for TestBlender {
        fn blend(&mut self, pic: &mut Picture, _subpic: &RenderedSubpicture) {
            if let Some(first) = pic.data.first_mut() {
                *first = 0x7F;
            }
        }
    }

    struct MockBackend {
        hw_dec: bool,
        logs: Vec<(LogLevel, String)>,
        filters_created: Vec<String>,
        converters_created: usize,
        next_downstream: u64,
    }

    impl MockBackend {
        fn new(hw_dec: bool) -> Self {
            Self {
                hw_dec,
                logs: Vec::new(),
                filters_created: Vec::new(),
                converters_created: 0,
                next_downstream: 1,
            }
        }
    }

    impl VideoBackend for MockBackend {
        fn hw_dec_enabled(&self) -> bool {
            self.hw_dec
        }
        fn create_decoder_device(&mut self) -> Option<Arc<DecoderDevice>> {
            Some(Arc::new(DecoderDevice {
                name: "mock-vaapi".into(),
            }))
        }
        fn load_decoder(
            &mut self,
            fmt: &EsFormat,
            _id: &mut SoutStreamIdSys,
        ) -> Option<Box<dyn VideoDecoder>> {
            Some(Box::new(TestDecoder {
                fmt_in: fmt.clone(),
                fmt_out: make_video_fmt(I420, 1280, 720, 30, 1),
                sent_format: false,
            }))
        }
        fn create_encoder(&mut self, fmt_out: &EsFormat) -> VlcResult<Box<dyn VideoEncoder>> {
            Ok(Box::new(TestEncoder {
                opened: false,
                fmt_in: fmt_out.clone(),
                fmt_out: fmt_out.clone(),
                encoded_count: 0,
            }))
        }
        fn create_filter(
            &mut self,
            name: &str,
            _cfg: &[(String, String)],
            _fmt_in: &EsFormat,
            fmt_out: &EsFormat,
        ) -> VlcResult<Box<dyn FilterStage>> {
            self.filters_created.push(name.to_string());
            Ok(Box::new(PassThroughFilter {
                name: name.to_string(),
                fmt_out: fmt_out.clone(),
                flushed: false,
            }))
        }
        fn create_converter(
            &mut self,
            _fmt_in: &EsFormat,
            fmt_out: &EsFormat,
        ) -> VlcResult<Box<dyn FilterStage>> {
            self.converters_created += 1;
            Ok(Box::new(PassThroughFilter {
                name: "converter".into(),
                fmt_out: fmt_out.clone(),
                flushed: false,
            }))
        }
        fn create_spu(&mut self) -> Option<Box<dyn SpuEngine>> {
            Some(Box::new(TestSpu {
                sources: Vec::new(),
                queued: Vec::new(),
            }))
        }
        fn create_blender(&mut self, _fmt: &VideoFormat) -> Option<Box<dyn SubpictureBlender>> {
            Some(Box::new(TestBlender))
        }
        fn downstream_add(
            &mut self,
            _orig: &EsFormat,
            _current: &EsFormat,
            _es_id: Option<&str>,
        ) -> Option<DownstreamId> {
            let id = DownstreamId(self.next_downstream);
            self.next_downstream += 1;
            Some(id)
        }
        fn now(&self) -> VlcTick {
            VLC_TICK_0 + 1_000
        }
        fn log(&mut self, level: LogLevel, msg: &str) {
            self.logs.push((level, msg.to_string()));
        }
    }

    #[test]
    fn test_video_format_similarity_and_metadata() {
        let mut a = make_video_fmt(I420, 1920, 1080, 30000, 1001);
        a.language = Some("eng".into());
        a.group = 7;
        a.id = 42;

        let mut b = make_video_fmt(I420, 1920, 1080, 60000, 2002);
        assert!(a.video.is_similar(&b.video));

        b.video.chroma = NV12;
        assert!(!a.video.is_similar(&b.video));

        let mut dst = EsFormat::init(EsCategory::Video, I420);
        dst.set_meta(&a);
        assert_eq!(dst.group, 7);
        assert_eq!(dst.id, 42);
        assert_eq!(dst.language.as_deref(), Some("eng"));
    }

    #[test]
    fn test_filter_string_parsing_and_debug_format() {
        let parsed = parse_filter_chain_string("deinterlace{mode=yadif}:scale{w=640,h=360}:invert");
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].0, "deinterlace");
        assert_eq!(parsed[0].1, vec![("mode".into(), "yadif".into())]);
        assert_eq!(parsed[1].0, "scale");
        assert_eq!(
            parsed[1].1,
            vec![("w".into(), "640".into()), ("h".into(), "360".into())]
        );
        assert_eq!(parsed[2].0, "invert");
        assert!(parsed[2].1.is_empty());

        let fmt = make_video_fmt(I420, 1280, 720, 30, 1);
        assert_eq!(
            format_debug_string(&fmt),
            "format now I420/I420 1280x720(1280x720) ø0"
        );
    }

    #[test]
    fn test_transcode_video_pipeline_eos_and_drain() {
        let mut backend = MockBackend::new(true);
        let mut fcfg = SoutFiltersConfig::default();
        fcfg.video.deinterlace = Some("yadif".into());
        fcfg.filters = Some("sharpen{amount=2}".into());
        fcfg.video.spu_sources = Some("logo".into());

        let mut ecfg = TranscodeEncoderConfig::default();
        ecfg.codec = H264;
        ecfg.video.fps = VlcRational::new(60, 1);

        let mut id = SoutStreamIdSys::new(fcfg, ecfg);
        let in_fmt = make_video_fmt(H264, 1280, 720, 30, 1);

        transcode_video_init(&mut backend, &in_fmt, &mut id).unwrap();
        assert!(id.b_transcode);
        assert_eq!(
            transcode_video_get_output_dimensions(&id).unwrap(),
            (1280, 720)
        );

        let mut in_pkt = VlcFrame::new(vec![1, 2, 3]);
        in_pkt.pts = VLC_TICK_0 + 10;
        in_pkt.flags = BLOCK_FLAG_END_OF_SEQUENCE;

        let mut out = Vec::new();
        transcode_video_process(&mut backend, &mut id, Some(in_pkt), &mut out).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].flags & BLOCK_FLAG_END_OF_SEQUENCE, BLOCK_FLAG_END_OF_SEQUENCE);
        assert!(backend.filters_created.contains(&"yadif".to_string()));
        assert!(backend.filters_created.contains(&"fps".to_string()));
        assert!(backend.filters_created.contains(&"sharpen".to_string()));
        assert_eq!(backend.converters_created, 1);
        assert!(!backend.logs.is_empty());

        let mut drained = Vec::new();
        transcode_video_process(&mut backend, &mut id, None, &mut drained).unwrap();
        assert_eq!(drained.len(), 1);
        assert_eq!(drained[0].data, vec![0xBB, 0xBB]);

        transcode_video_flush(&mut id);
        transcode_video_clean(&mut id);
        assert!(id.encoder.is_none());
        assert!(id.f_chain.is_none());
    }

    #[test]
    fn test_spu_push_render_and_device_gating() {
        let mut backend_no_hw = MockBackend::new(false);
        let mut id = SoutStreamIdSys::new(
            SoutFiltersConfig::default(),
            TranscodeEncoderConfig::default(),
        );
        assert!(video_get_decoder_device(&mut id, &mut backend_no_hw).is_none());

        let mut backend_hw = MockBackend::new(true);
        let dev = video_get_decoder_device(&mut id, &mut backend_hw).unwrap();
        assert_eq!(dev.name, "mock-vaapi");

        {
            let mut out = id.decoder_out.lock().unwrap();
            *out = make_video_fmt(I420, 640, 480, 25, 1);
        }

        transcode_video_push_spu(
            &mut backend_hw,
            &mut id,
            Subpicture {
                id: 1,
                pts: VLC_TICK_0,
                x: 0,
                y: 0,
                width: 32,
                height: 32,
                alpha: 255,
                pixels: vec![1; 32],
            },
        );

        let mut pic = Picture::new_from_format(&make_video_fmt(I420, 640, 480, 25, 1).video);
        pic.format.visible_width = 0;
        pic.format.visible_height = 0;
        let blended = render_subpictures(&mut id, &mut backend_hw, pic);
        assert_eq!(blended.data[0], 0x7F);
    }
}
