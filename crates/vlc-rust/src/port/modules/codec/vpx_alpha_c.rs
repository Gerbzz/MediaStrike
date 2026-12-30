//! Pure-Rust port of `videolan/vlc` [`modules/codec/vpx_alpha.c`](https://code.videolan.org/videolan/vlc/-/blob/master/modules/codec/vpx_alpha.c)
//! (VP8/VP9 pseudo-decoder with alpha side-channel).
//!
//! Upstream source: `videolan/vlc` `modules/codec/vpx_alpha.c`
//! Copyright (C) 2023 VideoLabs, VLC authors and VideoLAN
//! Authors: Steve Lhomme <robux4@videolabs.io>
//!          Alexandre Janniaux <ajanni@videolabs.io>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//! GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Module description (`set_description(N_("VPx+alpha video decoder"))`).
pub const MODULE_DESCRIPTION: &str = "VPx+alpha video decoder";

/// Module capability (`set_capability("video decoder", 150)`).
pub const MODULE_CAPABILITY: &str = "video decoder";

/// Module capability priority (`150`).
pub const MODULE_PRIORITY: i32 = 150;

/// VP8 video codec FourCC (`VLC_CODEC_VP8`).
pub const VLC_CODEC_VP8: VlcFourcc = VlcFourcc::from_bytes(*b"VP80");

/// VP8 alpha elementary stream FourCC (`VLC_CODEC_VP8ALPHA_ES`).
pub const VLC_CODEC_VP8ALPHA_ES: VlcFourcc = VlcFourcc::from_bytes(*b"VP8a");

/// VP9 video codec FourCC (`VLC_CODEC_VP9`).
pub const VLC_CODEC_VP9: VlcFourcc = VlcFourcc::from_bytes(*b"VP90");

/// VP9 alpha elementary stream FourCC (`VLC_CODEC_VP9ALPHA_ES`).
pub const VLC_CODEC_VP9ALPHA_ES: VlcFourcc = VlcFourcc::from_bytes(*b"VP9a");

/// Planar 8-bit 4:2:0 YUV chroma (`VLC_CODEC_I420`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");

/// Planar 8-bit 4:2:0 YUV + Alpha chroma (`VLC_CODEC_YUV420A`).
pub const VLC_CODEC_YUV420A: VlcFourcc = VlcFourcc::from_bytes(*b"I40A");

/// D3D11 8-bit 4:2:0 opaque surface chroma (`VLC_CODEC_D3D11_OPAQUE`).
pub const VLC_CODEC_D3D11_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"DX11");

/// D3D11 8-bit 4:2:0 surface with extra alpha plane (`VLC_CODEC_D3D11_OPAQUE_ALPHA`).
pub const VLC_CODEC_D3D11_OPAQUE_ALPHA: VlcFourcc = VlcFourcc::from_bytes(*b"DA11");

/// Ancillary identifier for VPx alpha side-channel (`VLC_ANCILLARY_ID_VPX_ALPHA`).
pub const VLC_ANCILLARY_ID_VPX_ALPHA: VlcFourcc = VlcFourcc::from_bytes(*b"vpxA");

/// `es_format_t::i_level` bitflag indicating an alpha side-channel is present.
pub const VPX_ALPHA_LEVEL_FLAG: i32 = 0x1000;

/// Number of pictures allocated in `SetupCPU` (`picture_t *pics[4]`).
pub const CPU_PICTURE_POOL_SIZE: usize = 4;

/// Decoder step return status (`VLCDEC_SUCCESS`, `VLCDEC_ECRITICAL`, `VLCDEC_RELOAD`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum DecodeStatus {
    Success = 0,
    Critical = -1,
    Reload = -2,
}

/// Identifies which child decoder emitted a callback.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DecoderRole {
    Opaque,
    Alpha,
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
    pub frame_rate: VlcRational,
}

impl VideoFormat {
    /// Creates a new `VideoFormat` with full visible dimensions and 1:1 SAR.
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            x_offset: 0,
            y_offset: 0,
            visible_width: width,
            visible_height: height,
            sar: VlcRational::new(1, 1),
            frame_rate: VlcRational::new(0, 1),
        }
    }

    /// Mirrors `video_format_CopyCropAr`: copies crop rectangle and sample aspect ratio.
    pub fn copy_crop_ar(&mut self, src: &Self) {
        self.x_offset = src.x_offset;
        self.y_offset = src.y_offset;
        self.visible_width = src.visible_width;
        self.visible_height = src.visible_height;
        self.sar = src.sar;
    }

    /// Mirrors `video_format_IsSimilar` for core geometry/chroma matching.
    pub fn is_similar(&self, other: &Self) -> bool {
        self.chroma == other.chroma
            && self.width == other.width
            && self.height == other.height
            && self.x_offset == other.x_offset
            && self.y_offset == other.y_offset
            && self.visible_width == other.visible_width
            && self.visible_height == other.visible_height
            && self.sar == other.sar
    }
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub level: i32,
    pub video: VideoFormat,
    pub extra: Vec<u8>,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            cat: EsCategory::Unknown,
            codec: VlcFourcc(0),
            level: -1,
            video: VideoFormat::default(),
            extra: Vec::new(),
        }
    }
}

impl EsFormat {
    /// Initializes an `EsFormat` (`es_format_Init`).
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            level: -1,
            video: VideoFormat::default(),
            extra: Vec::new(),
        }
    }

    /// Mirrors `es_format_HasVpxAlpha`: true when `i_level != -1` and bit `0x1000` is set.
    pub const fn has_vpx_alpha(&self) -> bool {
        self.level != -1 && (self.level & VPX_ALPHA_LEVEL_FLAG) == VPX_ALPHA_LEVEL_FLAG
    }

    /// Mirrors `es_format_IsSimilar`.
    pub fn is_similar(&self, other: &Self) -> bool {
        if self.cat != other.cat || self.codec != other.codec {
            return false;
        }
        match self.cat {
            EsCategory::Video => self.video.is_similar(&other.video),
            _ => true,
        }
    }

    /// Mirrors `es_format_Clean`: resets to default uninitialized video format.
    pub fn clean(&mut self) {
        *self = Self::default();
    }
}

/// VPx alpha side-channel payload (`vlc_vpx_alpha_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VpxAlphaAncillary {
    pub data: Vec<u8>,
}

impl VpxAlphaAncillary {
    /// Creates an alpha ancillary buffer from raw encoded VP8/VP9 alpha bitstream bytes.
    pub fn new(data: Vec<u8>) -> Self {
        Self { data }
    }

    /// Returns the size of the alpha bitstream in bytes (`size`).
    pub fn size(&self) -> usize {
        self.data.len()
    }
}

/// Input packet paired with optional `VLC_ANCILLARY_ID_VPX_ALPHA` ancillary data.
#[derive(Debug, Clone, PartialEq)]
pub struct AlphaInputPacket {
    pub frame: VlcFrame,
    pub alpha: Option<VpxAlphaAncillary>,
}

impl AlphaInputPacket {
    /// Creates an input packet with optional alpha side-channel payload.
    pub fn new(frame: VlcFrame, alpha: Option<VpxAlphaAncillary>) -> Self {
        Self { frame, alpha }
    }
}

/// Split source packet mirroring `struct alpha_frame` (shared source + opaque/alpha views).
#[derive(Debug, Clone, PartialEq)]
pub struct AlphaFrameSplit {
    pub source: Arc<VlcFrame>,
    pub opaque: VlcFrame,
    pub alpha: Option<VlcFrame>,
}

impl AlphaFrameSplit {
    /// Splits an input `VlcFrame` and optional `VpxAlphaAncillary` into opaque and alpha frames,
    /// propagating `dts`, `pts`, `length`, and `flags` exactly as `Decode` does in `vpx_alpha.c`.
    pub fn from_packet(frame: VlcFrame, alpha: Option<&VpxAlphaAncillary>) -> Self {
        let mut opaque = VlcFrame::new(frame.data.clone());
        opaque.dts = frame.dts;
        opaque.pts = frame.pts;
        opaque.length = frame.length;
        opaque.flags = frame.flags;
        opaque.nb_samples = frame.nb_samples;

        let alpha_frame = alpha.map(|anc| {
            let mut f = VlcFrame::new(anc.data.clone());
            f.dts = frame.dts;
            f.pts = frame.pts;
            f.length = frame.length;
            f.flags = frame.flags;
            f
        });

        Self {
            source: Arc::new(frame),
            opaque,
            alpha: alpha_frame,
        }
    }
}

/// Decoded picture plane (`plane_t` / `struct pic_alpha_plane`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PicturePlane {
    pub lines: usize,
    pub visible_lines: usize,
    pub pitch: usize,
    pub visible_pitch: usize,
    pub pixel_pitch: usize,
    pub pixels: Vec<u8>,
}

impl PicturePlane {
    /// Allocates a dummy fully-opaque (`0xFF`) 8-bit alpha plane matching `CombinePicturesCPU`.
    pub fn dummy_opaque_alpha(video: &VideoFormat) -> VlcResult<Self> {
        let width = usize::try_from(video.width)
            .map_err(|_| VlcError::InvalidArg("video width overflow".into()))?;
        let height = usize::try_from(video.height)
            .map_err(|_| VlcError::InvalidArg("video height overflow".into()))?;
        let plane_size = width
            .checked_mul(height)
            .ok_or_else(|| VlcError::InvalidArg("alpha plane dimensions overflow".into()))?;

        let visible_lines = (video.y_offset as usize).saturating_add(video.visible_height as usize);
        let visible_pitch = (video.x_offset as usize).saturating_add(video.visible_width as usize);

        Ok(Self {
            lines: height,
            visible_lines,
            pitch: width,
            visible_pitch,
            pixel_pitch: 1,
            pixels: vec![0xFFu8; plane_size],
        })
    }
}

/// CPU alpha picture context (`struct cpu_alpha_context`).
#[derive(Debug, Clone, PartialEq)]
pub struct CpuAlphaContext {
    pub opaque: Picture,
    pub alpha: Option<Picture>,
    pub dummy_plane: Option<PicturePlane>,
}

/// Picture context attached to combined pictures (`picture_context_t`).
#[derive(Debug, Clone, PartialEq)]
pub enum PictureContext {
    CpuAlpha(Arc<CpuAlphaContext>),
    OpaqueHandle { tag: String, id: u64 },
}

/// Decoded video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub date: VlcTick,
    pub planes: Vec<PicturePlane>,
    pub progressive: bool,
    pub top_field_first: bool,
    pub nb_fields: u32,
    pub context: Option<PictureContext>,
}

impl Picture {
    /// Creates a new `Picture` from a `VideoFormat` (`picture_NewFromResource` / `picture_NewFromFormat`).
    pub fn new(format: VideoFormat) -> Self {
        Self {
            format,
            date: VLC_TICK_INVALID,
            planes: Vec::new(),
            progressive: true,
            top_field_first: true,
            nb_fields: 2,
            context: None,
        }
    }

    /// Mirrors `picture_CopyProperties`: copies timestamp and field/scan properties.
    pub fn copy_properties(&mut self, src: &Self) {
        self.date = src.date;
        self.progressive = src.progressive;
        self.top_field_first = src.top_field_first;
        self.nb_fields = src.nb_fields;
    }
}

/// Bounded CPU picture pool (`picture_pool_t`) used by `SetupCPU` / `CombinePicturesCPU`.
#[derive(Debug, Clone)]
pub struct PicturePool {
    capacity: usize,
    format: VideoFormat,
    available: VecDeque<Picture>,
}

impl PicturePool {
    /// Creates a pool of `capacity` pictures initialized from `format` (`picture_pool_New`).
    pub fn new(capacity: usize, format: VideoFormat) -> VlcResult<Self> {
        if capacity == 0 {
            return Err(VlcError::InvalidArg("picture pool capacity must be > 0".into()));
        }
        let mut available = VecDeque::with_capacity(capacity);
        for _ in 0..capacity {
            available.push_back(Picture::new(format.clone()));
        }
        Ok(Self {
            capacity,
            format,
            available,
        })
    }

    /// Returns the configured pool capacity.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Returns the number of currently available pictures in the pool.
    pub fn available_len(&self) -> usize {
        self.available.len()
    }

    /// Acquires a picture from the pool (`picture_pool_Wait`), or replenishes a fresh
    /// slot if the caller already released previous frames back or operates non-blocking.
    pub fn wait_picture(&mut self) -> Option<Picture> {
        self.available.pop_front()
    }

    /// Returns a picture back to the pool (`picture_Release`).
    pub fn release_picture(&mut self, mut pic: Picture) {
        if self.available.len() < self.capacity {
            pic.planes.clear();
            pic.context = None;
            pic.date = VLC_TICK_INVALID;
            pic.format = self.format.clone();
            self.available.push_back(pic);
        }
    }
}

/// Opaque hardware decoder device handle (`vlc_decoder_device`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DecoderDevice {
    pub name: String,
    pub device_id: u64,
}

/// Video hardware context (`vlc_video_context`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoContext {
    pub kind: String,
    pub device_id: u64,
}

/// Input attachment metadata (`input_attachment_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub data: Vec<u8>,
}

/// Active plane-combining strategy selected in `FormatUpdate` (`p_sys->pf_combine`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CombineMode {
    #[default]
    Unset,
    KeepAlpha,
    KeepOpaque,
    CpuI420,
    D3d11,
}

/// Optional platform D3D11 combiner backend matching `alpha_combine.h`.
pub trait D3d11AlphaBackend {
    /// Mirrors `SetupD3D11(bdec, vctx, &p_sys->vctx)`.
    fn setup_d3d11(
        &mut self,
        bdec_fmt_out: &mut EsFormat,
        vctx: Option<&VideoContext>,
    ) -> VlcResult<VideoContext>;

    /// Mirrors `CombineD3D11(bdec, opaque, alpha, p_sys->vctx)`.
    fn combine_d3d11(
        &mut self,
        bdec_fmt_out: &EsFormat,
        opaque: &Picture,
        alpha: Option<&Picture>,
        vctx: Option<&VideoContext>,
    ) -> Option<Picture>;
}

/// Host callbacks corresponding to VLC's parent `decoder_t` APIs
/// (`decoder_GetDecoderDevice`, `decoder_UpdateVideoOutput`, `decoder_QueueVideo`, etc.).
pub trait DecoderHost {
    fn get_decoder_device(&mut self) -> Option<DecoderDevice>;
    fn update_video_output(
        &mut self,
        fmt_out: &EsFormat,
        vctx: Option<&VideoContext>,
    ) -> VlcResult<()>;
    fn queue_video(&mut self, pic: Picture);
    fn get_display_date(&self, sys_now: VlcTick, ts: VlcTick) -> VlcTick;
    fn get_display_rate(&self) -> f32;
    fn get_input_attachments(&mut self) -> VlcResult<Vec<InputAttachment>>;
}

/// Default in-memory `DecoderHost` recording queued pictures and format updates.
#[derive(Debug, Default)]
pub struct MemoryDecoderHost {
    pub device: Option<DecoderDevice>,
    pub output_updates: Vec<(EsFormat, Option<VideoContext>)>,
    pub queued_pictures: VecDeque<Picture>,
    pub display_rate: f32,
    pub attachments: Vec<InputAttachment>,
}

impl MemoryDecoderHost {
    /// Creates an empty `MemoryDecoderHost` with 1.0x playback rate.
    pub fn new() -> Self {
        Self {
            device: None,
            output_updates: Vec::new(),
            queued_pictures: VecDeque::new(),
            display_rate: 1.0,
            attachments: Vec::new(),
        }
    }
}

impl DecoderHost for MemoryDecoderHost {
    fn get_decoder_device(&mut self) -> Option<DecoderDevice> {
        self.device.clone()
    }

    fn update_video_output(
        &mut self,
        fmt_out: &EsFormat,
        vctx: Option<&VideoContext>,
    ) -> VlcResult<()> {
        self.output_updates.push((fmt_out.clone(), vctx.cloned()));
        Ok(())
    }

    fn queue_video(&mut self, pic: Picture) {
        self.queued_pictures.push_back(pic);
    }

    fn get_display_date(&self, sys_now: VlcTick, ts: VlcTick) -> VlcTick {
        if ts == VLC_TICK_INVALID {
            VLC_TICK_INVALID
        } else {
            sys_now.saturating_add(ts)
        }
    }

    fn get_display_rate(&self) -> f32 {
        self.display_rate
    }

    fn get_input_attachments(&mut self) -> VlcResult<Vec<InputAttachment>> {
        Ok(self.attachments.clone())
    }
}

/// Diagnostic log event emitted by `VpxAlphaDecoder`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VpxAlphaLog {
    Debug(String),
    Warn(String),
    Error(String),
}

/// Shared synchronized state corresponding to `vpx_alpha` in `vpx_alpha.c`.
struct VpxAlphaState {
    opaque_fmt_in: EsFormat,
    opaque_fmt_out: EsFormat,
    opaque_decoded: VecDeque<Picture>,
    alpha_fmt_in: EsFormat,
    alpha_fmt_out: EsFormat,
    alpha_decoded: VecDeque<Picture>,
    bdec_fmt_out: EsFormat,
    vctx: Option<VideoContext>,
    combine_mode: CombineMode,
    missing_alpha: Vec<VlcTick>,
    pool: Option<PicturePool>,
    d3d11_backend: Option<Box<dyn D3d11AlphaBackend>>,
    logs: Vec<VpxAlphaLog>,
}

impl fmt::Debug for VpxAlphaState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VpxAlphaState")
            .field("opaque_fmt_out", &self.opaque_fmt_out)
            .field("alpha_fmt_out", &self.alpha_fmt_out)
            .field("opaque_decoded_len", &self.opaque_decoded.len())
            .field("alpha_decoded_len", &self.alpha_decoded.len())
            .field("combine_mode", &self.combine_mode)
            .field("missing_alpha_len", &self.missing_alpha.len())
            .finish()
    }
}

impl VpxAlphaState {
    fn setup_cpu(&mut self) -> VlcResult<()> {
        self.pool = None;
        let pool = PicturePool::new(CPU_PICTURE_POOL_SIZE, self.bdec_fmt_out.video.clone())?;
        self.pool = Some(pool);
        Ok(())
    }

    /// Mirrors `CheckMissingAlpha` (ascending PTS order since VPx has no frame reordering).
    fn check_missing_alpha(&self, pts: VlcTick) -> bool {
        for &missing_pts in &self.missing_alpha {
            if missing_pts == pts {
                return true;
            }
            if missing_pts > pts {
                break;
            }
        }
        false
    }

    /// Mirrors `PurgeMissingAlpha`.
    fn purge_missing_alpha(&mut self, pts: VlcTick) {
        let mut count = 0usize;
        for &missing_pts in &self.missing_alpha {
            if missing_pts > pts {
                break; // in VPx there are not frames out of order
            }
            count += 1;
        }
        if count > 0 {
            self.missing_alpha.drain(0..count);
        }
    }

    /// Mirrors `CombinePicturesCPU`.
    fn combine_pictures_cpu(&mut self, opaque: &Picture, alpha: Option<&Picture>) -> Option<Picture> {
        let pool = self.pool.as_mut()?;
        let mut out = pool.wait_picture()?;

        let dummy_plane = if alpha.is_none() {
            match PicturePlane::dummy_opaque_alpha(&self.bdec_fmt_out.video) {
                Ok(p) => Some(p),
                Err(_) => {
                    pool.release_picture(out);
                    return None;
                }
            }
        } else {
            None
        };

        let ctx = Arc::new(CpuAlphaContext {
            opaque: opaque.clone(),
            alpha: alpha.cloned(),
            dummy_plane: dummy_plane.clone(),
        });
        out.context = Some(PictureContext::CpuAlpha(ctx));
        out.planes.clear();
        out.planes.extend(opaque.planes.iter().cloned());

        if let Some(alpha_pic) = alpha {
            if let Some(alpha_plane0) = alpha_pic.planes.first() {
                out.planes.push(alpha_plane0.clone());
            } else {
                pool.release_picture(out);
                return None;
            }
        } else if let Some(p) = dummy_plane {
            out.planes.push(p);
        }

        Some(out)
    }

    /// Dispatches the configured `pf_combine` mode (`CombineKeepAlpha`, `CombineKeepOpaque`,
    /// `CombinePicturesCPU`, or `CombineD3D11`).
    fn combine_pictures(&mut self, opaque: &Picture, alpha: Option<&Picture>) -> Option<Picture> {
        match self.combine_mode {
            CombineMode::Unset => None,
            CombineMode::KeepAlpha => alpha.cloned(),
            CombineMode::KeepOpaque => Some(opaque.clone()),
            CombineMode::CpuI420 => self.combine_pictures_cpu(opaque, alpha),
            CombineMode::D3d11 => {
                let vctx = self.vctx.as_ref();
                let fmt_out = &self.bdec_fmt_out;
                self.d3d11_backend
                    .as_mut()
                    .and_then(|backend| backend.combine_d3d11(fmt_out, opaque, alpha, vctx))
            }
        }
    }

    /// Mirrors `SendMergedLocked`.
    fn send_merged_locked(&mut self, host: &mut dyn DecoderHost) -> bool {
        while let Some(opaque_front) = self.opaque_decoded.front() {
            let opaque_date = opaque_front.date;
            let alpha_front_date = self.alpha_decoded.front().map(|p| p.date);

            let can_proceed = alpha_front_date.is_some() || self.check_missing_alpha(opaque_date);
            if !can_proceed {
                break;
            }

            if alpha_front_date.is_none() || alpha_front_date == Some(opaque_date) {
                let opaque = match self.opaque_decoded.pop_front() {
                    Some(p) => p,
                    None => break,
                };
                let alpha = self.alpha_decoded.pop_front();

                let combined = self.combine_pictures(&opaque, alpha.as_ref());
                self.purge_missing_alpha(opaque_date);

                let Some(mut out) = combined else {
                    break;
                };
                out.format.copy_crop_ar(&opaque.format);
                out.copy_properties(&opaque);
                host.queue_video(out);
                return true;
            }

            // In case decoders drop some frames
            if let Some(alpha_date) = alpha_front_date {
                if opaque_date > alpha_date {
                    self.logs.push(VpxAlphaLog::Debug(format!(
                        "missing decoded opaque at {alpha_date} dropping alpha"
                    )));
                    self.alpha_decoded.pop_front();
                } else {
                    self.logs.push(VpxAlphaLog::Debug(format!(
                        "missing decoded alpha at {opaque_date} dropping opaque"
                    )));
                    self.opaque_decoded.pop_front();
                }
            }
        }
        false
    }

    /// Mirrors `FormatUpdate`.
    fn format_update(
        &mut self,
        role: DecoderRole,
        new_fmt_out: &EsFormat,
        mut vctx: Option<VideoContext>,
        host: &mut dyn DecoderHost,
    ) -> VlcResult<()> {
        match role {
            DecoderRole::Alpha => {
                if self.alpha_fmt_out.is_similar(new_fmt_out) {
                    return Ok(());
                }
                self.alpha_fmt_out = new_fmt_out.clone();
                if self.opaque_fmt_out.video.chroma == VlcFourcc(0) {
                    // opaque decoder not ready yet
                    self.bdec_fmt_out.video.chroma = new_fmt_out.video.chroma;
                    self.bdec_fmt_out.codec = new_fmt_out.video.chroma;
                    self.combine_mode = CombineMode::KeepAlpha;
                    return Ok(());
                }
            }
            DecoderRole::Opaque => {
                if self.opaque_fmt_out.is_similar(new_fmt_out) {
                    return Ok(());
                }
                self.opaque_fmt_out = new_fmt_out.clone();
                if self.alpha_fmt_out.video.chroma == VlcFourcc(0) {
                    // alpha decoder not ready yet
                    self.bdec_fmt_out.video.chroma = new_fmt_out.video.chroma;
                    self.bdec_fmt_out.codec = new_fmt_out.video.chroma;
                    self.combine_mode = CombineMode::KeepOpaque;
                    if self.missing_alpha.is_empty() {
                        return Ok(());
                    }
                    // we need to send pictures without waiting for the alpha
                }
            }
        }

        self.bdec_fmt_out = new_fmt_out.clone();

        let chroma = new_fmt_out.video.chroma;
        if chroma == VLC_CODEC_I420 {
            self.bdec_fmt_out.video.chroma = VLC_CODEC_YUV420A;
            self.bdec_fmt_out.codec = VLC_CODEC_YUV420A;
            self.setup_cpu()?;
            self.combine_mode = CombineMode::CpuI420;
        } else if chroma == VLC_CODEC_D3D11_OPAQUE
            && (cfg!(target_os = "windows") || self.d3d11_backend.is_some())
        {
            let other_chroma = match role {
                DecoderRole::Alpha => self.opaque_fmt_out.video.chroma,
                DecoderRole::Opaque => self.alpha_fmt_out.video.chroma,
            };
            if other_chroma == VLC_CODEC_D3D11_OPAQUE {
                if let Some(backend) = self.d3d11_backend.as_mut() {
                    let out_vctx = backend.setup_d3d11(&mut self.bdec_fmt_out, vctx.as_ref())?;
                    self.vctx = Some(out_vctx.clone());
                    vctx = Some(out_vctx);
                    self.combine_mode = CombineMode::D3d11;
                } else {
                    self.logs.push(VpxAlphaLog::Warn(format!(
                        "D3D11 backend unavailable for {chroma}, not handling alpha"
                    )));
                }
            } else {
                let msg = format!("unsupported opaque D3D11 combination {other_chroma}");
                self.logs.push(VpxAlphaLog::Error(msg.clone()));
                return Err(VlcError::Generic(msg));
            }
        } else {
            self.logs.push(VpxAlphaLog::Warn(format!(
                "unsupported decoder output {chroma}, not handling alpha"
            )));
        }

        host.update_video_output(&self.bdec_fmt_out, vctx.as_ref())
    }
}

/// Callback context passed to child `SubDecoder`s (`decoder_owner_callbacks`).
pub struct SubDecoderContext<'a> {
    role: DecoderRole,
    state: &'a Mutex<VpxAlphaState>,
    host: &'a mut dyn DecoderHost,
}

impl<'a> SubDecoderContext<'a> {
    /// Mirrors `GetDevice`.
    pub fn get_device(&mut self) -> Option<DecoderDevice> {
        let _guard = self.state.lock().ok()?;
        self.host.get_decoder_device()
    }

    /// Mirrors `FormatUpdate`.
    pub fn format_update(
        &mut self,
        fmt_out: &EsFormat,
        vctx: Option<VideoContext>,
    ) -> VlcResult<()> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("vpx_alpha state lock poisoned".into()))?;
        state.format_update(self.role, fmt_out, vctx, self.host)
    }

    /// Mirrors `QueuePic`.
    pub fn queue(&mut self, pic: Picture) {
        if let Ok(mut state) = self.state.lock() {
            match self.role {
                DecoderRole::Alpha => state.alpha_decoded.push_back(pic),
                DecoderRole::Opaque => state.opaque_decoded.push_back(pic),
            }
            state.send_merged_locked(self.host);
        }
    }

    /// Mirrors `GetDisplayDate`.
    pub fn get_display_date(&self, sys_now: VlcTick, ts: VlcTick) -> VlcTick {
        self.host.get_display_date(sys_now, ts)
    }

    /// Mirrors `GetDisplayRate`.
    pub fn get_display_rate(&self) -> f32 {
        self.host.get_display_rate()
    }

    /// Mirrors `GetAttachments`.
    pub fn get_attachments(&mut self) -> VlcResult<Vec<InputAttachment>> {
        self.host.get_input_attachments()
    }
}

/// Trait implemented by child VP8/VP9 opaque and alpha decoders (`decoder_t`).
pub trait SubDecoder {
    /// Decodes one frame (or drains when `None`), calling `ctx` callbacks as frames complete.
    fn decode(&mut self, frame: Option<&VlcFrame>, ctx: &mut SubDecoderContext<'_>) -> DecodeStatus;

    /// Flushes internal decoder buffers (`pf_flush`).
    fn flush(&mut self);
}

/// Factory function/trait corresponding to `decoder_LoadModule` for child decoders.
pub trait SubDecoderLoader {
    fn load_decoder(&mut self, fmt_in: &EsFormat) -> VlcResult<Box<dyn SubDecoder>>;
}

impl<F> SubDecoderLoader for F
where
    F: FnMut(&EsFormat) -> VlcResult<Box<dyn SubDecoder>>,
{
    fn load_decoder(&mut self, fmt_in: &EsFormat) -> VlcResult<Box<dyn SubDecoder>> {
        self(fmt_in)
    }
}

/// VPx+alpha pseudo-decoder coordinating separate opaque and alpha child decoders.
pub struct VpxAlphaDecoder {
    fmt_in: EsFormat,
    opaque_dec: Box<dyn SubDecoder>,
    alpha_dec: Box<dyn SubDecoder>,
    state: Arc<Mutex<VpxAlphaState>>,
}

impl VpxAlphaDecoder {
    /// Mirrors `OpenDecoder`: validates `VP8`/`VP9` with alpha flag `0x1000`,
    /// builds child `opaque` and `alpha` `EsFormat` descriptors, and loads both sub-decoders.
    pub fn open(fmt_in: &EsFormat, loader: &mut impl SubDecoderLoader) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_VP8 && fmt_in.codec != VLC_CODEC_VP9 {
            return Err(VlcError::Unsupported(format!(
                "unsupported codec {} for vpx_alpha",
                fmt_in.codec
            )));
        }
        if !fmt_in.has_vpx_alpha() {
            return Err(VlcError::Unsupported(
                "stream does not advertise VPx alpha flag (0x1000)".into(),
            ));
        }

        let mut opaque_fmt_in = fmt_in.clone();
        opaque_fmt_in.codec = if fmt_in.codec == VLC_CODEC_VP8 {
            VLC_CODEC_VP8
        } else {
            VLC_CODEC_VP9
        };
        opaque_fmt_in.level &= !VPX_ALPHA_LEVEL_FLAG;

        let mut alpha_fmt_in = opaque_fmt_in.clone();
        alpha_fmt_in.codec = if fmt_in.codec == VLC_CODEC_VP8 {
            VLC_CODEC_VP8ALPHA_ES
        } else {
            VLC_CODEC_VP9ALPHA_ES
        };

        let opaque_dec = loader
            .load_decoder(&opaque_fmt_in)
            .map_err(|e| VlcError::Generic(format!("failed to load opaque VPx decoder: {e}")))?;

        let alpha_dec = loader
            .load_decoder(&alpha_fmt_in)
            .map_err(|e| VlcError::Generic(format!("failed to load alpha VPx decoder: {e}")))?;

        let state = VpxAlphaState {
            opaque_fmt_in,
            opaque_fmt_out: EsFormat::init(EsCategory::Video, VlcFourcc(0)),
            opaque_decoded: VecDeque::new(),
            alpha_fmt_in,
            alpha_fmt_out: EsFormat::init(EsCategory::Video, VlcFourcc(0)),
            alpha_decoded: VecDeque::new(),
            bdec_fmt_out: EsFormat::init(EsCategory::Video, VlcFourcc(0)),
            vctx: None,
            combine_mode: CombineMode::Unset,
            missing_alpha: Vec::new(),
            pool: None,
            d3d11_backend: None,
            logs: Vec::new(),
        };

        Ok(Self {
            fmt_in: fmt_in.clone(),
            opaque_dec,
            alpha_dec,
            state: Arc::new(Mutex::new(state)),
        })
    }

    /// Attaches an optional D3D11 plane-combining backend (`alpha_combine.h`).
    pub fn set_d3d11_backend(&mut self, backend: Box<dyn D3d11AlphaBackend>) {
        if let Ok(mut state) = self.state.lock() {
            state.d3d11_backend = Some(backend);
        }
    }

    /// Returns a clone of the parent input `EsFormat`.
    pub fn fmt_in(&self) -> &EsFormat {
        &self.fmt_in
    }

    /// Returns a snapshot of the merged output `EsFormat` (`bdec->fmt_out`).
    pub fn fmt_out(&self) -> VlcResult<EsFormat> {
        let state = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("vpx_alpha state lock poisoned".into()))?;
        Ok(state.bdec_fmt_out.clone())
    }

    /// Returns the opaque child decoder input `EsFormat`.
    pub fn opaque_fmt_in(&self) -> VlcResult<EsFormat> {
        let state = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("vpx_alpha state lock poisoned".into()))?;
        Ok(state.opaque_fmt_in.clone())
    }

    /// Returns the alpha child decoder input `EsFormat`.
    pub fn alpha_fmt_in(&self) -> VlcResult<EsFormat> {
        let state = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("vpx_alpha state lock poisoned".into()))?;
        Ok(state.alpha_fmt_in.clone())
    }

    /// Returns the active combine mode (`p_sys->pf_combine`).
    pub fn combine_mode(&self) -> VlcResult<CombineMode> {
        let state = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("vpx_alpha state lock poisoned".into()))?;
        Ok(state.combine_mode)
    }

    /// Returns a snapshot of PTS values currently recorded as missing alpha.
    pub fn missing_alpha_pts(&self) -> VlcResult<Vec<VlcTick>> {
        let state = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("vpx_alpha state lock poisoned".into()))?;
        Ok(state.missing_alpha.clone())
    }

    /// Returns diagnostic logs accumulated during decoding and format updates.
    pub fn logs(&self) -> VlcResult<Vec<VpxAlphaLog>> {
        let state = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("vpx_alpha state lock poisoned".into()))?;
        Ok(state.logs.clone())
    }

    /// Releases a picture back into the CPU pool (`picture_Release`), if a CPU pool is active.
    pub fn release_picture(&mut self, pic: Picture) {
        if let Ok(mut state) = self.state.lock() {
            if let Some(pool) = state.pool.as_mut() {
                pool.release_picture(pic);
            }
        }
    }

    /// Mirrors `Decode`: routes optional alpha side-channel to `alpha` sub-decoder (or records
    /// `missing_alpha`), routes main bitstream to `opaque` sub-decoder, or drains on `None`.
    pub fn decode(
        &mut self,
        packet: Option<AlphaInputPacket>,
        host: &mut dyn DecoderHost,
    ) -> DecodeStatus {
        let Some(pkt) = packet else {
            // drain
            let Ok(mut state) = self.state.lock() else {
                return DecodeStatus::Critical;
            };
            while !state.opaque_decoded.is_empty() && !state.alpha_decoded.is_empty() {
                if !state.send_merged_locked(host) {
                    break;
                }
            }
            state.alpha_decoded.clear();
            state.opaque_decoded.clear();
            return DecodeStatus::Success;
        };

        let pts = pkt.frame.pts;
        let has_alpha = pkt.alpha.is_some();
        let split = AlphaFrameSplit::from_packet(pkt.frame, pkt.alpha.as_ref());

        if has_alpha {
            if let Some(alpha_frame) = split.alpha.as_ref() {
                let mut ctx = SubDecoderContext {
                    role: DecoderRole::Alpha,
                    state: &self.state,
                    host,
                };
                if self.alpha_dec.decode(Some(alpha_frame), &mut ctx) != DecodeStatus::Success {
                    return DecodeStatus::Critical;
                }
            }
        } else {
            if pts == VLC_TICK_INVALID {
                return DecodeStatus::Critical;
            }
            let Ok(mut state) = self.state.lock() else {
                return DecodeStatus::Critical;
            };
            state.missing_alpha.push(pts);
        }

        let mut ctx = SubDecoderContext {
            role: DecoderRole::Opaque,
            state: &self.state,
            host,
        };
        if self.opaque_dec.decode(Some(&split.opaque), &mut ctx) != DecodeStatus::Success {
            return DecodeStatus::Critical;
        }

        DecodeStatus::Success
    }

    /// Mirrors `Flush`: flushes both child decoders and clears queued decoded picture chains.
    pub fn flush(&mut self) {
        self.opaque_dec.flush();
        self.alpha_dec.flush();
        if let Ok(mut state) = self.state.lock() {
            state.opaque_decoded.clear();
            state.alpha_decoded.clear();
        }
    }

    /// Mirrors `CloseDecoder`: cleans up picture pool, video context, and pending queues.
    pub fn close(self) {
        drop(self);
    }
}

impl Drop for VpxAlphaDecoder {
    fn drop(&mut self) {
        if let Ok(mut state) = self.state.lock() {
            state.opaque_decoded.clear();
            state.alpha_decoded.clear();
            state.pool = None;
            state.vctx = None;
            state.missing_alpha.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockSubDecoder {
        chroma: VlcFourcc,
        width: u32,
        height: u32,
        format_sent: bool,
    }

    impl MockSubDecoder {
        fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
            Self {
                chroma,
                width,
                height,
                format_sent: false,
            }
        }
    }

    impl SubDecoder for MockSubDecoder {
        fn decode(
            &mut self,
            frame: Option<&VlcFrame>,
            ctx: &mut SubDecoderContext<'_>,
        ) -> DecodeStatus {
            let Some(frame) = frame else {
                return DecodeStatus::Success;
            };

            if !self.format_sent {
                let mut fmt = EsFormat::init(EsCategory::Video, self.chroma);
                fmt.video = VideoFormat::new(self.chroma, self.width, self.height);
                if ctx.format_update(&fmt, None).is_err() {
                    return DecodeStatus::Critical;
                }
                self.format_sent = true;
            }

            // Sentinel payload drives simulated frame drop for testing mismatched PTS.
            if frame.data == b"DROP" {
                return DecodeStatus::Success;
            }

            let mut pic = Picture::new(VideoFormat::new(self.chroma, self.width, self.height));
            pic.date = frame.pts;
            pic.planes.push(PicturePlane {
                lines: self.height as usize,
                visible_lines: self.height as usize,
                pitch: self.width as usize,
                visible_pitch: self.width as usize,
                pixel_pitch: 1,
                pixels: vec![
                    frame.data.first().copied().unwrap_or(0x80);
                    (self.width * self.height) as usize
                ],
            });
            if self.chroma == VLC_CODEC_I420 {
                let uv_w = (self.width / 2) as usize;
                let uv_h = (self.height / 2) as usize;
                for _ in 0..2 {
                    pic.planes.push(PicturePlane {
                        lines: uv_h,
                        visible_lines: uv_h,
                        pitch: uv_w,
                        visible_pitch: uv_w,
                        pixel_pitch: 1,
                        pixels: vec![0x80; uv_w * uv_h],
                    });
                }
            }
            ctx.queue(pic);
            DecodeStatus::Success
        }

        fn flush(&mut self) {}
    }

    #[test]
    fn open_validates_codec_and_vpx_alpha_level_flag() {
        let mut loader = |_fmt: &EsFormat| -> VlcResult<Box<dyn SubDecoder>> {
            Ok(Box::new(MockSubDecoder::new(VLC_CODEC_I420, 64, 64)))
        };

        let mut fmt = EsFormat::init(EsCategory::Video, VLC_CODEC_VP9);
        assert!(!fmt.has_vpx_alpha());
        assert!(VpxAlphaDecoder::open(&fmt, &mut loader).is_err());

        fmt.level = 0x1001;
        assert!(fmt.has_vpx_alpha());
        let dec = VpxAlphaDecoder::open(&fmt, &mut loader).expect("VP9+alpha should open");
        assert_eq!(dec.opaque_fmt_in().unwrap().codec, VLC_CODEC_VP9);
        assert_eq!(dec.opaque_fmt_in().unwrap().level, 0x0001);
        assert_eq!(dec.alpha_fmt_in().unwrap().codec, VLC_CODEC_VP9ALPHA_ES);
        assert_eq!(dec.alpha_fmt_in().unwrap().level, 0x0001);

        let mut vp8_fmt = EsFormat::init(EsCategory::Video, VLC_CODEC_VP8);
        vp8_fmt.level = VPX_ALPHA_LEVEL_FLAG;
        let vp8_dec = VpxAlphaDecoder::open(&vp8_fmt, &mut loader).expect("VP8+alpha should open");
        assert_eq!(vp8_dec.alpha_fmt_in().unwrap().codec, VLC_CODEC_VP8ALPHA_ES);
    }

    #[test]
    fn cpu_i420_merges_opaque_and_alpha_into_yuv420a() {
        let mut loader = |_fmt: &EsFormat| -> VlcResult<Box<dyn SubDecoder>> {
            Ok(Box::new(MockSubDecoder::new(VLC_CODEC_I420, 16, 16)))
        };

        let mut fmt = EsFormat::init(EsCategory::Video, VLC_CODEC_VP9);
        fmt.level = VPX_ALPHA_LEVEL_FLAG;
        let mut dec = VpxAlphaDecoder::open(&fmt, &mut loader).unwrap();
        let mut host = MemoryDecoderHost::new();

        let mut frame = VlcFrame::new(vec![0x44]);
        frame.pts = vlc_tick_from_ms(33);
        frame.dts = vlc_tick_from_ms(33);
        let alpha = VpxAlphaAncillary::new(vec![0x77]);

        let status = dec.decode(Some(AlphaInputPacket::new(frame, Some(alpha))), &mut host);
        assert_eq!(status, DecodeStatus::Success);
        assert_eq!(dec.combine_mode().unwrap(), CombineMode::CpuI420);
        assert_eq!(dec.fmt_out().unwrap().video.chroma, VLC_CODEC_YUV420A);
        assert_eq!(host.output_updates.len(), 1);
        assert_eq!(host.queued_pictures.len(), 1);

        let pic = host.queued_pictures.pop_front().unwrap();
        assert_eq!(pic.date, vlc_tick_from_ms(33));
        assert_eq!(pic.planes.len(), 4);
        assert_eq!(pic.planes[0].pixels[0], 0x44);
        assert_eq!(pic.planes[3].pixels[0], 0x77);
        dec.release_picture(pic);
    }

    #[test]
    fn missing_alpha_generates_opaque_dummy_plane_and_purges_tracker() {
        let mut loader = |_fmt: &EsFormat| -> VlcResult<Box<dyn SubDecoder>> {
            Ok(Box::new(MockSubDecoder::new(VLC_CODEC_I420, 8, 8)))
        };

        let mut fmt = EsFormat::init(EsCategory::Video, VLC_CODEC_VP9);
        fmt.level = VPX_ALPHA_LEVEL_FLAG;
        let mut dec = VpxAlphaDecoder::open(&fmt, &mut loader).unwrap();
        let mut host = MemoryDecoderHost::new();

        // Packet 1 with alpha initializes both decoders to I420 -> YUV420A.
        let mut f1 = VlcFrame::new(vec![0x11]);
        f1.pts = vlc_tick_from_ms(10);
        assert_eq!(
            dec.decode(
                Some(AlphaInputPacket::new(f1, Some(VpxAlphaAncillary::new(vec![0x22])))),
                &mut host
            ),
            DecodeStatus::Success
        );
        assert_eq!(host.queued_pictures.len(), 1);
        let p1 = host.queued_pictures.pop_front().unwrap();
        dec.release_picture(p1);

        // Packet 2 has no alpha ancillary; must synthesize 0xFF plane and purge PTS 20ms.
        let mut f2 = VlcFrame::new(vec![0x33]);
        f2.pts = vlc_tick_from_ms(20);
        assert_eq!(
            dec.decode(Some(AlphaInputPacket::new(f2, None)), &mut host),
            DecodeStatus::Success
        );
        assert!(dec.missing_alpha_pts().unwrap().is_empty());
        assert_eq!(host.queued_pictures.len(), 1);

        let p2 = host.queued_pictures.pop_front().unwrap();
        assert_eq!(p2.planes.len(), 4);
        assert_eq!(p2.planes[3].pixels.len(), 64);
        assert!(p2.planes[3].pixels.iter().all(|&b| b == 0xFF));
    }

    #[test]
    fn mismatched_pts_drops_stale_frame_and_flush_clears_queues() {
        let mut loader = |_fmt: &EsFormat| -> VlcResult<Box<dyn SubDecoder>> {
            Ok(Box::new(MockSubDecoder::new(VLC_CODEC_I420, 8, 8)))
        };

        let mut fmt = EsFormat::init(EsCategory::Video, VLC_CODEC_VP8);
        fmt.level = VPX_ALPHA_LEVEL_FLAG;
        let mut dec = VpxAlphaDecoder::open(&fmt, &mut loader).unwrap();
        let mut host = MemoryDecoderHost::new();

        // Frame 1: opaque drops ("DROP"), alpha emits at 10ms.
        let mut f1 = VlcFrame::new(b"DROP".to_vec());
        f1.pts = vlc_tick_from_ms(10);
        assert_eq!(
            dec.decode(
                Some(AlphaInputPacket::new(f1, Some(VpxAlphaAncillary::new(vec![0x55])))),
                &mut host
            ),
            DecodeStatus::Success
        );
        assert_eq!(host.queued_pictures.len(), 0);

        // Frame 2: both emit at 20ms; stale alpha at 10ms is dropped and 20ms merges cleanly.
        let mut f2 = VlcFrame::new(vec![0x66]);
        f2.pts = vlc_tick_from_ms(20);
        assert_eq!(
            dec.decode(
                Some(AlphaInputPacket::new(f2, Some(VpxAlphaAncillary::new(vec![0x88])))),
                &mut host
            ),
            DecodeStatus::Success
        );
        assert_eq!(host.queued_pictures.len(), 1);
        assert_eq!(host.queued_pictures[0].date, vlc_tick_from_ms(20));

        // Drain + flush operate cleanly.
        assert_eq!(dec.decode(None, &mut host), DecodeStatus::Success);
        dec.flush();
        dec.close();
    }

    #[test]
    fn d3d11_combine_and_mismatch_error_handling() {
        struct MockD3d11Backend;
        impl D3d11AlphaBackend for MockD3d11Backend {
            fn setup_d3d11(
                &mut self,
                bdec_fmt_out: &mut EsFormat,
                _vctx: Option<&VideoContext>,
            ) -> VlcResult<VideoContext> {
                bdec_fmt_out.video.chroma = VLC_CODEC_D3D11_OPAQUE_ALPHA;
                bdec_fmt_out.codec = VLC_CODEC_D3D11_OPAQUE_ALPHA;
                Ok(VideoContext {
                    kind: "d3d11-alpha".into(),
                    device_id: 42,
                })
            }

            fn combine_d3d11(
                &mut self,
                bdec_fmt_out: &EsFormat,
                opaque: &Picture,
                _alpha: Option<&Picture>,
                _vctx: Option<&VideoContext>,
            ) -> Option<Picture> {
                let mut pic = Picture::new(bdec_fmt_out.video.clone());
                pic.date = opaque.date;
                pic.context = Some(PictureContext::OpaqueHandle {
                    tag: "DA11".into(),
                    id: 42,
                });
                Some(pic)
            }
        }

        let mut loader = |_fmt: &EsFormat| -> VlcResult<Box<dyn SubDecoder>> {
            Ok(Box::new(MockSubDecoder::new(VLC_CODEC_D3D11_OPAQUE, 32, 32)))
        };

        let mut fmt = EsFormat::init(EsCategory::Video, VLC_CODEC_VP9);
        fmt.level = VPX_ALPHA_LEVEL_FLAG;
        let mut dec = VpxAlphaDecoder::open(&fmt, &mut loader).unwrap();
        dec.set_d3d11_backend(Box::new(MockD3d11Backend));
        let mut host = MemoryDecoderHost::new();

        let mut f1 = VlcFrame::new(vec![0xAA]);
        f1.pts = vlc_tick_from_ms(15);
        assert_eq!(
            dec.decode(
                Some(AlphaInputPacket::new(f1, Some(VpxAlphaAncillary::new(vec![0xBB])))),
                &mut host
            ),
            DecodeStatus::Success
        );
        assert_eq!(dec.combine_mode().unwrap(), CombineMode::D3d11);
        assert_eq!(
            dec.fmt_out().unwrap().video.chroma,
            VLC_CODEC_D3D11_OPAQUE_ALPHA
        );
        assert_eq!(host.queued_pictures.len(), 1);
        assert_eq!(
            host.queued_pictures[0].context,
            Some(PictureContext::OpaqueHandle {
                tag: "DA11".into(),
                id: 42
            })
        );

        // Mismatched alpha (I420) vs opaque (DX11) must fail FormatUpdate with Critical.
        let mut mismatch_loader = |mfmt: &EsFormat| -> VlcResult<Box<dyn SubDecoder>> {
            if mfmt.codec == VLC_CODEC_VP9ALPHA_ES {
                Ok(Box::new(MockSubDecoder::new(VLC_CODEC_I420, 32, 32)))
            } else {
                Ok(Box::new(MockSubDecoder::new(VLC_CODEC_D3D11_OPAQUE, 32, 32)))
            }
        };
        let mut mismatch_dec = VpxAlphaDecoder::open(&fmt, &mut mismatch_loader).unwrap();
        mismatch_dec.set_d3d11_backend(Box::new(MockD3d11Backend));
        let mut mismatch_host = MemoryDecoderHost::new();
        let mut f2 = VlcFrame::new(vec![0xCC]);
        f2.pts = vlc_tick_from_ms(20);
        assert_eq!(
            mismatch_dec.decode(
                Some(AlphaInputPacket::new(
                    f2,
                    Some(VpxAlphaAncillary::new(vec![0xDD]))
                )),
                &mut mismatch_host
            ),
            DecodeStatus::Critical
        );
    }
}
