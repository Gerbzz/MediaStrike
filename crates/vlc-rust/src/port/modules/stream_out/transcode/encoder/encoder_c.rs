//! Pure-Rust port of `videolan/vlc` `modules/stream_out/transcode/encoder/encoder.c`.
//!
//! Copyright (C) 2018 VideoLabs, VideoLAN and VLC authors
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, see <https://www.gnu.org/licenses/>.

use std::collections::VecDeque;
use std::sync::Mutex;

use crate::prelude::*;

/// Default transcode video framerate numerator (`ENC_FRAMERATE`).
pub const ENC_FRAMERATE: u32 = 25 * 1000;

/// Default transcode video framerate denominator (`ENC_FRAMERATE_BASE`).
pub const ENC_FRAMERATE_BASE: u32 = 1000;

/// Channel masks corresponding to channel counts `0..=9` (`pi_channels_maps`).
const PI_CHANNELS_MAPS: [u32; 10] = [
    0x0000, // 0
    0x0004, // AOUT_CHANS_MONO
    0x0003, // AOUT_CHANS_2_0 (AOUT_CHANS_STEREO)
    0x0007, // AOUT_CHANS_2_1
    0x0033, // AOUT_CHANS_4_0
    0x0037, // AOUT_CHANS_5_0
    0x003F, // AOUT_CHANS_5_1
    0x0337, // AOUT_CHANS_7_0
    0x033F, // AOUT_CHANS_7_1
    0x073F, // AOUT_CHANS_8_1
];

const AOUT_CHANS_STEREO: u32 = 0x0003;

/// Returns the first non-zero value among `a`, `b`, `c` (`FIRSTVALID(a, b, c)`).
pub const fn first_valid(a: u32, b: u32, c: u32) -> u32 {
    if a != 0 {
        a
    } else if b != 0 {
        b
    } else {
        c
    }
}

/// Configuration chain entry mirroring `config_chain_t`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConfigOption {
    pub name: String,
    pub value: Option<String>,
}

/// Video frame orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    Normal,
    Flipped,
    AntiFlipped,
    Rotated90,
    Rotated180,
    Rotated270,
}

/// Video stream format parameters (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
    pub i_frame_rate: u32,
    pub i_frame_rate_base: u32,
    pub orientation: VideoOrientation,
}

/// Audio stream format parameters (`audio_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioFormat {
    pub i_format: VlcFourcc,
    pub i_rate: u32,
    pub i_channels: u16,
    pub i_physical_channels: u32,
    pub i_bitspersample: u16,
    pub i_frame_length: u32,
    pub i_bytes_per_frame: u32,
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub i_cat: EsCategory,
    pub i_codec: VlcFourcc,
    pub i_id: i32,
    pub i_group: i32,
    pub i_bitrate: u32,
    pub psz_language: Option<String>,
    pub video: VideoFormat,
    pub audio: AudioFormat,
}

pub type es_format_t = EsFormat;
pub type video_format_t = VideoFormat;
pub type audio_format_t = AudioFormat;
pub type block_t = VlcFrame;

impl EsFormat {
    /// Initializes an `EsFormat` for a given category and codec (`es_format_Init`).
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            i_cat: cat,
            i_codec: codec,
            ..Self::default()
        }
    }

    /// Resets format fields and releases allocated metadata (`es_format_Clean`).
    pub fn clean(&mut self) {
        self.psz_language = None;
        *self = Self::default();
    }

    /// Deep-copies `src` into `self` (`es_format_Copy`).
    pub fn copy_from(&mut self, src: &EsFormat) {
        *self = src.clone();
    }
}

/// Decoded video frame (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Picture {
    pub format: VideoFormat,
    pub data: Vec<u8>,
    pub pts: VlcTick,
}

/// Subpicture unit (`subpicture_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Subpicture {
    pub i_start: VlcTick,
    pub i_stop: VlcTick,
    pub data: Vec<u8>,
}

/// Input item passed to `transcode_encoder_encode`.
#[derive(Debug, Clone, PartialEq)]
pub enum EncoderInput {
    Video(Option<Picture>),
    Audio(Option<VlcFrame>),
    Spu(Option<Subpicture>),
}

/// Threading options for video transcoding.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TranscodeVideoThreadsConfig {
    pub i_count: u32,
    pub pool_size: u32,
}

/// Video-specific transcode encoder settings.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct TranscodeVideoConfig {
    pub i_bitrate: u32,
    pub f_scale: f32,
    pub i_width: u32,
    pub i_maxwidth: u32,
    pub i_height: u32,
    pub i_maxheight: u32,
    pub b_hurry_up: bool,
    pub fps: VlcRational,
    pub threads: TranscodeVideoThreadsConfig,
}

/// Audio-specific transcode encoder settings.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TranscodeAudioConfig {
    pub i_bitrate: u32,
    pub i_sample_rate: u32,
    pub i_channels: u32,
}

/// SPU-specific transcode encoder settings.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TranscodeSpuConfig {
    pub i_width: u32,
    pub i_height: u32,
}

/// Transcode encoder configuration (`transcode_encoder_config_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TranscodeEncoderConfig {
    pub i_codec: VlcFourcc,
    pub psz_name: Option<String>,
    pub psz_lang: Option<String>,
    pub p_config_chain: Vec<ConfigOption>,
    pub video: TranscodeVideoConfig,
    pub audio: TranscodeAudioConfig,
    pub spu: TranscodeSpuConfig,
}

pub type transcode_encoder_config_t = TranscodeEncoderConfig;

/// Operations implemented by a loaded encoder module (`struct vlc_encoder_operations`).
pub trait EncoderOps: Send {
    fn encode_video(
        &mut self,
        _encoder: &mut Encoder,
        _pic: Option<&Picture>,
    ) -> VlcResult<Vec<VlcFrame>> {
        Err(VlcError::Unsupported(
            "video encoding not supported by this module".into(),
        ))
    }

    fn encode_audio(
        &mut self,
        _encoder: &mut Encoder,
        _block: Option<&VlcFrame>,
    ) -> VlcResult<Vec<VlcFrame>> {
        Err(VlcError::Unsupported(
            "audio encoding not supported by this module".into(),
        ))
    }

    fn encode_spu(
        &mut self,
        _encoder: &mut Encoder,
        _spu: Option<&Subpicture>,
    ) -> VlcResult<Vec<VlcFrame>> {
        Err(VlcError::Unsupported(
            "spu encoding not supported by this module".into(),
        ))
    }

    fn close(&mut self, _encoder: &mut Encoder) {}
}

/// Loader abstraction corresponding to `module_need` for encoder capabilities.
pub trait ModuleLoader: Send {
    fn load(
        &mut self,
        capability: &str,
        name: Option<&str>,
        encoder: &mut Encoder,
    ) -> Option<EncoderModule>;
}

/// Active encoder module handle (`module_t`).
pub struct EncoderModule {
    pub name: String,
    pub capability: String,
    pub ops: Box<dyn EncoderOps>,
}

/// Core VLC encoder object (`encoder_t`).
pub struct Encoder {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub p_cfg: Vec<ConfigOption>,
    pub i_threads: u32,
    pub p_module: Option<EncoderModule>,
    pub ops_active: bool,
    pub loader: Option<Box<dyn ModuleLoader>>,
}

pub type encoder_t = Encoder;

impl Default for Encoder {
    fn default() -> Self {
        Self::new()
    }
}

impl Encoder {
    /// Creates an unattached encoder instance with no module loader.
    pub fn new() -> Self {
        Self {
            fmt_in: EsFormat::default(),
            fmt_out: EsFormat::default(),
            p_cfg: Vec::new(),
            i_threads: 0,
            p_module: None,
            ops_active: false,
            loader: None,
        }
    }

    /// Creates an encoder instance equipped with a module loader.
    pub fn with_loader(loader: Box<dyn ModuleLoader>) -> Self {
        let mut enc = Self::new();
        enc.loader = Some(loader);
        enc
    }

    fn destroy(&mut self) {
        if let Some(mut module) = self.p_module.take() {
            if self.ops_active {
                module.ops.close(self);
                self.ops_active = false;
            }
        }
        self.fmt_in.clean();
        self.fmt_out.clean();
        self.p_cfg.clear();
    }
}

/// Transcoding encoder wrapper (`transcode_encoder_t`).
pub struct TranscodeEncoder {
    pub p_encoder: Option<Box<Encoder>>,
    lock_out: Mutex<Vec<VlcFrame>>,
    pub b_abort: bool,
    pp_pics: Option<Mutex<VecDeque<Picture>>>,
    pub b_threaded: bool,
}

pub type transcode_encoder_t = TranscodeEncoder;

impl Drop for TranscodeEncoder {
    fn drop(&mut self) {
        self.cleanup_inner();
    }
}

impl TranscodeEncoder {
    fn cleanup_inner(&mut self) {
        if let Some(mut encoder) = self.p_encoder.take() {
            if encoder.fmt_in.i_cat == EsCategory::Video {
                self.b_abort = true;
                self.b_threaded = false;
                if let Ok(mut bufs) = self.lock_out.lock() {
                    bufs.clear();
                }
                self.pp_pics = None;
            }
            encoder.destroy();
        }
    }

    /// Pushes a picture into the video FIFO when present.
    pub fn push_picture(&self, pic: Picture) -> VlcResult<()> {
        let fifo = self
            .pp_pics
            .as_ref()
            .ok_or_else(|| VlcError::InvalidArg("picture FIFO only exists for video".into()))?;
        let mut guard = fifo
            .lock()
            .map_err(|_| VlcError::Generic("picture FIFO lock poisoned".into()))?;
        guard.push_back(pic);
        Ok(())
    }

    /// Pops a picture from the video FIFO when present.
    pub fn pop_picture(&self) -> Option<Picture> {
        let fifo = self.pp_pics.as_ref()?;
        fifo.lock().ok()?.pop_front()
    }
}

/// Initializes a `TranscodeEncoderConfig` to its zeroed/default state
/// (`transcode_encoder_config_init`).
pub fn transcode_encoder_config_init(p_cfg: &mut TranscodeEncoderConfig) {
    *p_cfg = TranscodeEncoderConfig::default();
}

/// Releases heap resources owned by a `TranscodeEncoderConfig`
/// (`transcode_encoder_config_clean`).
pub fn transcode_encoder_config_clean(p_cfg: &mut TranscodeEncoderConfig) {
    p_cfg.psz_name = None;
    p_cfg.psz_lang = None;
    p_cfg.p_config_chain.clear();
}

/// Deletes a `TranscodeEncoder`, stopping video encoding, releasing queued output
/// buffers and picture FIFO, and destroying the underlying `Encoder`
/// (`transcode_encoder_delete`).
pub fn transcode_encoder_delete(mut p_enc: TranscodeEncoder) {
    if p_enc
        .p_encoder
        .as_ref()
        .is_some_and(|enc| enc.fmt_in.i_cat == EsCategory::Video)
    {
        transcode_encoder_video_stop(&mut p_enc);
        if let Ok(mut bufs) = p_enc.lock_out.lock() {
            bufs.clear();
        }
        p_enc.pp_pics = None;
    }

    if let Some(mut encoder) = p_enc.p_encoder.take() {
        encoder.destroy();
    }
}

/// Creates a new `TranscodeEncoder` wrapping `p_encoder` for elementary stream
/// format `p_fmt` (`transcode_encoder_new`).
///
/// Returns `None` if `p_encoder` is `None` or if `p_fmt.i_cat` is not `Video`,
/// `Audio`, or `Spu`.
pub fn transcode_encoder_new(
    p_encoder: Option<Box<Encoder>>,
    p_fmt: &EsFormat,
) -> Option<TranscodeEncoder> {
    let mut encoder = p_encoder?;

    match p_fmt.i_cat {
        EsCategory::Video | EsCategory::Audio | EsCategory::Spu => {}
        _ => return None,
    }

    encoder.p_module = None;
    encoder.ops_active = false;

    /* Create destination format */
    encoder.fmt_in = EsFormat::init(p_fmt.i_cat, VlcFourcc(0));
    encoder.fmt_in.copy_from(p_fmt);
    encoder.fmt_out = EsFormat::init(p_fmt.i_cat, VlcFourcc(0));
    encoder.fmt_out.i_id = p_fmt.i_id;
    encoder.fmt_out.i_group = p_fmt.i_group;
    if let Some(lang) = &encoder.fmt_in.psz_language {
        encoder.fmt_out.psz_language = Some(lang.clone());
    }

    let pp_pics = match p_fmt.i_cat {
        EsCategory::Video => Some(Mutex::new(VecDeque::new())),
        _ => None,
    };

    Some(TranscodeEncoder {
        p_encoder: Some(encoder),
        lock_out: Mutex::new(Vec::new()),
        b_abort: false,
        pp_pics,
        b_threaded: false,
    })
}

/// Returns the encoder input format (`transcode_encoder_format_in`).
pub fn transcode_encoder_format_in(p_enc: &TranscodeEncoder) -> Option<&EsFormat> {
    p_enc.p_encoder.as_ref().map(|enc| &enc.fmt_in)
}

/// Returns the encoder output format (`transcode_encoder_format_out`).
pub fn transcode_encoder_format_out(p_enc: &TranscodeEncoder) -> Option<&EsFormat> {
    p_enc.p_encoder.as_ref().map(|enc| &enc.fmt_out)
}

/// Updates the encoder input format if the encoder is not yet opened
/// (`transcode_encoder_update_format_in`).
pub fn transcode_encoder_update_format_in(
    p_enc: &mut TranscodeEncoder,
    fmt: &EsFormat,
    p_cfg: &TranscodeEncoderConfig,
) {
    if !transcode_encoder_opened(p_enc) {
        if let Some(encoder) = p_enc.p_encoder.as_mut() {
            encoder.fmt_in.clean();
            encoder.fmt_in.copy_from(fmt);
            if fmt.i_cat == EsCategory::Video {
                transcode_encoder_video_set_src(encoder, &fmt.video, p_cfg);
            }
        }
    }
}

/// Updates the encoder output format (`transcode_encoder_update_format_out`).
pub fn transcode_encoder_update_format_out(p_enc: &mut TranscodeEncoder, fmt: &EsFormat) {
    if let Some(encoder) = p_enc.p_encoder.as_mut() {
        encoder.fmt_out.clean();
        encoder.fmt_out.copy_from(fmt);
    }
}

/// Returns `true` if the underlying encoder has an active loaded module
/// (`transcode_encoder_opened`).
pub fn transcode_encoder_opened(p_enc: &TranscodeEncoder) -> bool {
    p_enc
        .p_encoder
        .as_ref()
        .is_some_and(|enc| enc.p_module.is_some())
}

/// Encodes one input unit (`Picture`, `VlcFrame`, or `Subpicture`) according to
/// the encoder's input category (`transcode_encoder_encode`).
pub fn transcode_encoder_encode(
    p_enc: &mut TranscodeEncoder,
    input: EncoderInput,
) -> VlcResult<Vec<VlcFrame>> {
    let cat = p_enc
        .p_encoder
        .as_ref()
        .map(|e| e.fmt_in.i_cat)
        .ok_or(VlcError::NoObj)?;

    match cat {
        EsCategory::Video => {
            let pic = match input {
                EncoderInput::Video(p) => p,
                _ => return Err(VlcError::InvalidArg("expected video picture input".into())),
            };
            transcode_encoder_video_encode(p_enc, pic)
        }
        EsCategory::Audio => {
            let blk = match input {
                EncoderInput::Audio(b) => b,
                _ => return Err(VlcError::InvalidArg("expected audio block input".into())),
            };
            transcode_encoder_audio_encode(p_enc, blk)
        }
        EsCategory::Spu => {
            let spu = match input {
                EncoderInput::Spu(s) => s,
                _ => return Err(VlcError::InvalidArg("expected spu input".into())),
            };
            transcode_encoder_spu_encode(p_enc, spu)
        }
        _ => Err(VlcError::InvalidArg(
            "unreachable elementary stream category in encoder".into(),
        )),
    }
}

/// Atomically takes any asynchronously buffered output blocks
/// (`transcode_encoder_get_output_async`).
pub fn transcode_encoder_get_output_async(p_enc: &mut TranscodeEncoder) -> Vec<VlcFrame> {
    match p_enc.lock_out.lock() {
        Ok(mut guard) => std::mem::take(&mut *guard),
        Err(poisoned) => std::mem::take(&mut *poisoned.into_inner()),
    }
}

/// Closes an opened encoder module and stops any video worker state
/// (`transcode_encoder_close`).
pub fn transcode_encoder_close(p_enc: &mut TranscodeEncoder) {
    let Some(encoder) = p_enc.p_encoder.as_ref() else {
        return;
    };
    if encoder.p_module.is_none() {
        return;
    }

    if encoder.fmt_in.i_cat == EsCategory::Video {
        transcode_encoder_video_stop(p_enc);
    }

    if let Some(encoder) = p_enc.p_encoder.as_mut() {
        if let Some(mut module) = encoder.p_module.take() {
            if encoder.ops_active {
                module.ops.close(encoder);
                encoder.ops_active = false;
            }
        }
    }
}

/// Opens the encoder module for the configured elementary stream category
/// (`transcode_encoder_open`).
pub fn transcode_encoder_open(
    p_enc: &mut TranscodeEncoder,
    p_cfg: &TranscodeEncoderConfig,
) -> VlcResult<()> {
    let cat = p_enc
        .p_encoder
        .as_ref()
        .map(|e| e.fmt_in.i_cat)
        .ok_or(VlcError::NoObj)?;

    match cat {
        EsCategory::Spu => transcode_encoder_spu_open(p_enc, p_cfg),
        EsCategory::Audio => transcode_encoder_audio_open(p_enc, p_cfg),
        EsCategory::Video => transcode_encoder_video_open(p_enc, p_cfg),
        _ => Err(VlcError::Generic(
            "unsupported elementary stream category".into(),
        )),
    }
}

/// Drains buffered frames from an opened encoder into `out`
/// (`transcode_encoder_drain`).
pub fn transcode_encoder_drain(
    p_enc: &mut TranscodeEncoder,
    out: &mut Vec<VlcFrame>,
) -> VlcResult<()> {
    if !transcode_encoder_opened(p_enc) {
        return Err(VlcError::Generic("encoder is not opened".into()));
    }

    let cat = p_enc
        .p_encoder
        .as_ref()
        .map(|e| e.fmt_in.i_cat)
        .ok_or(VlcError::NoObj)?;

    match cat {
        EsCategory::Video => transcode_encoder_video_drain(p_enc, out),
        EsCategory::Audio => transcode_encoder_audio_drain(p_enc, out),
        EsCategory::Spu => Ok(()),
        _ => Err(VlcError::Generic(
            "unsupported elementary stream category".into(),
        )),
    }
}

/// Tests whether an encoder can accept `i_codec_in` and writes the wanted
/// input format into `p_enc_wanted_in` (`transcode_encoder_test`).
pub fn transcode_encoder_test(
    p_encoder: Option<&mut Encoder>,
    p_cfg: &TranscodeEncoderConfig,
    p_dec_fmtin: &EsFormat,
    i_codec_in: VlcFourcc,
    p_enc_wanted_in: &mut EsFormat,
) -> VlcResult<()> {
    let Some(encoder) = p_encoder else {
        return Err(VlcError::Generic("null encoder".into()));
    };

    match p_dec_fmtin.i_cat {
        EsCategory::Audio => {
            transcode_encoder_audio_test(encoder, p_cfg, p_dec_fmtin, i_codec_in, p_enc_wanted_in)
        }
        _ => Err(VlcError::Generic(
            "encoder test only supported for audio".into(),
        )),
    }
}

// ---------------------------------------------------------------------------
// Category-specific helper implementations (self-contained mirrors of
// video.c, audio.c, and spu.c contracts referenced by encoder.c)
// ---------------------------------------------------------------------------

fn transcode_video_scale_apply(
    p_src: &VideoFormat,
    f_scale: f32,
    i_maxwidth: u32,
    i_maxheight: u32,
    p_dst: &mut VideoFormat,
) {
    let i_src_width = p_src.i_visible_width.max(1);
    let i_src_height = p_src.i_visible_height.max(1);

    let i_new_height = ((i_src_height as f32) * f_scale).max(16.0) as u32;
    let mut f_scale_width = f_scale;
    let mut f_scale_height = i_new_height as f32 / i_src_height as f32;

    if i_maxwidth != 0 && f_scale_width > (i_maxwidth as f32 / i_src_width as f32) {
        f_scale_width = i_maxwidth as f32 / i_src_width as f32;
    }
    if i_maxheight != 0 && f_scale_height > (i_maxheight as f32 / i_src_height as f32) {
        f_scale_height = i_maxheight as f32 / i_src_height as f32;
    }

    let mut i_dst_visible_width = (f_scale_width * i_src_width as f32).round().max(0.0) as u32;
    let mut i_dst_visible_height = (f_scale_height * i_src_height as f32).round().max(0.0) as u32;
    if (i_dst_visible_width & 1) != 0 {
        i_dst_visible_width = i_dst_visible_width.saturating_sub(1);
    }
    if (i_dst_visible_height & 1) != 0 {
        i_dst_visible_height = i_dst_visible_height.saturating_sub(1);
    }

    let i_dst_width = (i_dst_visible_width + 0x0F) & !0x0F;
    let i_dst_height = (i_dst_visible_height + 0x01) & !0x01;

    p_dst.i_width = i_dst_width;
    p_dst.i_visible_width = i_dst_visible_width;
    p_dst.i_height = i_dst_height;
    p_dst.i_visible_height = i_dst_visible_height;
}

fn transcode_video_size_config_apply(
    p_srcref: &VideoFormat,
    p_cfg: &TranscodeEncoderConfig,
    p_dst: &mut VideoFormat,
) {
    if p_cfg.video.f_scale == 0.0
        && (p_cfg.video.i_width & !1) != 0
        && (p_cfg.video.i_height & !1) != 0
    {
        p_dst.i_width = p_cfg.video.i_width & !1;
        p_dst.i_visible_width = p_dst.i_width;
        p_dst.i_height = p_cfg.video.i_height & !1;
        p_dst.i_visible_height = p_dst.i_height;
    } else if p_cfg.video.f_scale != 0.0 {
        transcode_video_scale_apply(
            p_srcref,
            p_cfg.video.f_scale,
            p_cfg.video.i_maxwidth,
            p_cfg.video.i_maxheight,
            p_dst,
        );
    } else if p_cfg.video.i_height != 0 || p_cfg.video.i_width != 0 {
        if p_cfg.video.i_height == 0 && p_srcref.i_visible_width != 0 {
            transcode_video_scale_apply(
                p_srcref,
                p_cfg.video.i_width as f32 / p_srcref.i_visible_width as f32,
                p_cfg.video.i_maxwidth,
                p_cfg.video.i_maxheight,
                p_dst,
            );
        } else if p_cfg.video.i_width == 0 && p_srcref.i_visible_height != 0 {
            transcode_video_scale_apply(
                p_srcref,
                p_cfg.video.i_height as f32 / p_srcref.i_visible_height as f32,
                p_cfg.video.i_maxwidth,
                p_cfg.video.i_maxheight,
                p_dst,
            );
        } else {
            p_dst.i_visible_width = p_cfg.video.i_width;
            p_dst.i_visible_height = p_cfg.video.i_height;
            if p_cfg.video.i_maxwidth != 0 && p_dst.i_visible_width > p_cfg.video.i_maxwidth {
                p_dst.i_visible_width = p_cfg.video.i_maxwidth;
            }
            if p_cfg.video.i_maxheight != 0 && p_dst.i_visible_height > p_cfg.video.i_maxheight {
                p_dst.i_visible_height = p_cfg.video.i_maxheight;
            }
            p_dst.i_width = (p_dst.i_visible_width + 1) & !1;
            p_dst.i_height = (p_dst.i_visible_height + 1) & !1;
        }
    } else {
        p_dst.i_width = p_srcref.i_width;
        p_dst.i_visible_width = p_srcref.i_visible_width;
        p_dst.i_height = p_srcref.i_height;
        p_dst.i_visible_height = p_srcref.i_visible_height;
    }
}

/// Applies source video framerate, orientation, and scaling configuration
/// (`transcode_encoder_video_set_src`).
pub fn transcode_encoder_video_set_src(
    p_encoder: &mut Encoder,
    p_src: &VideoFormat,
    p_cfg: &TranscodeEncoderConfig,
) {
    if p_cfg.video.fps.num != 0 {
        p_encoder.fmt_in.video.i_frame_rate = p_cfg.video.fps.num;
        p_encoder.fmt_in.video.i_frame_rate_base = p_cfg.video.fps.den.max(1);
    }
    p_encoder.fmt_in.video.orientation = VideoOrientation::Normal;
    transcode_video_size_config_apply(p_src, p_cfg, &mut p_encoder.fmt_in.video);
}

fn load_encoder_module(
    encoder: &mut Encoder,
    capability: &str,
    name: Option<&str>,
) -> Option<EncoderModule> {
    let mut loader = encoder.loader.take()?;
    let module = loader.load(capability, name, encoder);
    encoder.loader = Some(loader);
    module
}

fn transcode_encoder_video_stop(p_enc: &mut TranscodeEncoder) {
    if p_enc.b_threaded && !p_enc.b_abort {
        if let Ok(mut guard) = p_enc.lock_out.lock() {
            p_enc.b_abort = true;
            // Drain any remaining queued pictures synchronously if present
            if let Some(fifo) = &p_enc.pp_pics {
                if let Ok(mut pics) = fifo.lock() {
                    if let Some(encoder) = p_enc.p_encoder.as_mut() {
                        if let Some(mut module) = encoder.p_module.take() {
                            while let Some(pic) = pics.pop_front() {
                                if let Ok(mut frames) = module.ops.encode_video(encoder, Some(&pic))
                                {
                                    guard.append(&mut frames);
                                }
                            }
                            encoder.p_module = Some(module);
                        }
                    }
                }
            }
        }
        p_enc.b_threaded = false;
    }
}

fn transcode_encoder_video_open(
    p_enc: &mut TranscodeEncoder,
    p_cfg: &TranscodeEncoderConfig,
) -> VlcResult<()> {
    let encoder = p_enc.p_encoder.as_mut().ok_or(VlcError::NoObj)?;
    encoder.i_threads = p_cfg.video.threads.i_count;
    encoder.p_cfg = p_cfg.p_config_chain.clone();
    encoder.ops_active = false;

    let module = load_encoder_module(encoder, "video encoder", p_cfg.psz_name.as_deref())
        .ok_or_else(|| VlcError::NotFound("video encoder module not found".into()))?;
    encoder.p_module = Some(module);
    encoder.ops_active = true;
    encoder.fmt_in.video.i_chroma = encoder.fmt_in.i_codec;

    p_enc.b_abort = false;
    p_enc.b_threaded = p_cfg.video.threads.i_count > 0;
    if let Ok(mut bufs) = p_enc.lock_out.lock() {
        bufs.clear();
    }
    Ok(())
}

fn transcode_encoder_audio_open(
    p_enc: &mut TranscodeEncoder,
    p_cfg: &TranscodeEncoderConfig,
) -> VlcResult<()> {
    let encoder = p_enc.p_encoder.as_mut().ok_or(VlcError::NoObj)?;
    encoder.p_cfg = p_cfg.p_config_chain.clone();
    encoder.fmt_out.i_codec = p_cfg.i_codec;
    encoder.ops_active = false;

    let module = load_encoder_module(encoder, "audio encoder", p_cfg.psz_name.as_deref())
        .ok_or_else(|| VlcError::NotFound("audio encoder module not found".into()))?;
    encoder.p_module = Some(module);
    encoder.ops_active = true;
    Ok(())
}

fn transcode_encoder_spu_open(
    p_enc: &mut TranscodeEncoder,
    p_cfg: &TranscodeEncoderConfig,
) -> VlcResult<()> {
    let encoder = p_enc.p_encoder.as_mut().ok_or(VlcError::NoObj)?;
    encoder.p_cfg = p_cfg.p_config_chain.clone();
    encoder.fmt_out.i_codec = p_cfg.i_codec;
    encoder.ops_active = false;

    let module = load_encoder_module(encoder, "spu encoder", p_cfg.psz_name.as_deref())
        .ok_or_else(|| VlcError::NotFound("spu encoder module not found".into()))?;
    encoder.p_module = Some(module);
    encoder.ops_active = true;
    Ok(())
}

fn transcode_encoder_video_encode(
    p_enc: &mut TranscodeEncoder,
    p_pic: Option<Picture>,
) -> VlcResult<Vec<VlcFrame>> {
    if p_enc.b_threaded {
        if let Some(pic) = p_pic {
            let encoder = p_enc.p_encoder.as_mut().ok_or(VlcError::NoObj)?;
            let mut module = encoder
                .p_module
                .take()
                .ok_or_else(|| VlcError::Generic("encoder module not opened".into()))?;
            let res = module.ops.encode_video(encoder, Some(&pic));
            encoder.p_module = Some(module);
            let mut frames = res?;
            if let Ok(mut bufs) = p_enc.lock_out.lock() {
                bufs.append(&mut frames);
            }
            return Ok(Vec::new());
        }
    }

    let encoder = p_enc.p_encoder.as_mut().ok_or(VlcError::NoObj)?;
    let mut module = encoder
        .p_module
        .take()
        .ok_or_else(|| VlcError::Generic("encoder module not opened".into()))?;
    let res = module.ops.encode_video(encoder, p_pic.as_ref());
    encoder.p_module = Some(module);
    res
}

fn transcode_encoder_audio_encode(
    p_enc: &mut TranscodeEncoder,
    p_block: Option<VlcFrame>,
) -> VlcResult<Vec<VlcFrame>> {
    let encoder = p_enc.p_encoder.as_mut().ok_or(VlcError::NoObj)?;
    let mut module = encoder
        .p_module
        .take()
        .ok_or_else(|| VlcError::Generic("encoder module not opened".into()))?;
    let res = module.ops.encode_audio(encoder, p_block.as_ref());
    encoder.p_module = Some(module);
    res
}

fn transcode_encoder_spu_encode(
    p_enc: &mut TranscodeEncoder,
    p_spu: Option<Subpicture>,
) -> VlcResult<Vec<VlcFrame>> {
    let encoder = p_enc.p_encoder.as_mut().ok_or(VlcError::NoObj)?;
    let mut module = encoder
        .p_module
        .take()
        .ok_or_else(|| VlcError::Generic("encoder module not opened".into()))?;
    let res = module.ops.encode_spu(encoder, p_spu.as_ref());
    encoder.p_module = Some(module);
    res
}

fn transcode_encoder_video_drain(
    p_enc: &mut TranscodeEncoder,
    out: &mut Vec<VlcFrame>,
) -> VlcResult<()> {
    if !p_enc.b_threaded {
        loop {
            let mut frames = transcode_encoder_video_encode(p_enc, None)?;
            if frames.is_empty() {
                break;
            }
            out.append(&mut frames);
        }
    } else {
        transcode_encoder_video_stop(p_enc);
        loop {
            let mut frames = {
                let encoder = p_enc.p_encoder.as_mut().ok_or(VlcError::NoObj)?;
                let mut module = encoder
                    .p_module
                    .take()
                    .ok_or_else(|| VlcError::Generic("encoder module not opened".into()))?;
                let res = module.ops.encode_video(encoder, None);
                encoder.p_module = Some(module);
                res?
            };
            if frames.is_empty() {
                break;
            }
            if let Ok(mut bufs) = p_enc.lock_out.lock() {
                bufs.append(&mut frames);
            }
        }
        let mut async_out = transcode_encoder_get_output_async(p_enc);
        out.append(&mut async_out);
    }
    Ok(())
}

fn transcode_encoder_audio_drain(
    p_enc: &mut TranscodeEncoder,
    out: &mut Vec<VlcFrame>,
) -> VlcResult<()> {
    loop {
        let mut frames = transcode_encoder_audio_encode(p_enc, None)?;
        if frames.is_empty() {
            break;
        }
        out.append(&mut frames);
    }
    Ok(())
}

fn encoder_audio_configure(
    p_cfg: &TranscodeEncoderConfig,
    p_dec_out: &AudioFormat,
    p_enc: &mut Encoder,
    b_keep_fmtin: bool,
) -> VlcResult<()> {
    p_enc.p_cfg = p_cfg.p_config_chain.clone();

    if let Some(lang) = &p_cfg.psz_lang {
        p_enc.fmt_in.psz_language = Some(lang.clone());
        p_enc.fmt_out.psz_language = Some(lang.clone());
    }

    p_enc.fmt_out.i_codec = p_cfg.i_codec;
    p_enc.fmt_out.audio.i_format = p_cfg.i_codec;
    p_enc.fmt_out.i_bitrate = p_cfg.audio.i_bitrate;
    p_enc.fmt_out.audio.i_rate = if p_cfg.audio.i_sample_rate != 0 {
        p_cfg.audio.i_sample_rate
    } else {
        p_dec_out.i_rate
    };
    p_enc.fmt_out.audio.i_bitspersample = p_dec_out.i_bitspersample;

    let mut out_channels = if p_cfg.audio.i_channels != 0 {
        p_cfg.audio.i_channels as usize
    } else {
        p_dec_out.i_channels as usize
    };
    if out_channels == 0 {
        return Err(VlcError::InvalidArg("audio channel count must be > 0".into()));
    }
    if out_channels >= PI_CHANNELS_MAPS.len() {
        out_channels = PI_CHANNELS_MAPS.len() - 1;
    }
    p_enc.fmt_out.audio.i_channels = out_channels as u16;
    p_enc.fmt_out.audio.i_physical_channels = PI_CHANNELS_MAPS[out_channels];

    if b_keep_fmtin {
        return Ok(());
    }

    p_enc.fmt_in.i_codec = p_dec_out.i_format;
    p_enc.fmt_in.audio.i_format = p_dec_out.i_format;
    p_enc.fmt_in.audio.i_rate = p_enc.fmt_out.audio.i_rate;
    p_enc.fmt_in.audio.i_channels = p_enc.fmt_out.audio.i_channels;
    p_enc.fmt_in.audio.i_physical_channels = p_enc.fmt_out.audio.i_physical_channels;
    if p_enc.fmt_in.audio.i_physical_channels == 0 {
        let ch = p_enc.fmt_in.audio.i_channels as usize;
        if ch < PI_CHANNELS_MAPS.len() {
            p_enc.fmt_in.audio.i_physical_channels = PI_CHANNELS_MAPS[ch];
        }
    }

    Ok(())
}

fn transcode_encoder_audio_test(
    p_encoder: &mut Encoder,
    p_cfg: &TranscodeEncoderConfig,
    p_dec_out: &EsFormat,
    i_codec_in: VlcFourcc,
    p_enc_wanted_in: &mut EsFormat,
) -> VlcResult<()> {
    p_encoder.p_cfg = p_cfg.p_config_chain.clone();
    p_encoder.ops_active = false;

    p_encoder.fmt_in = EsFormat::init(EsCategory::Audio, i_codec_in);
    p_encoder.fmt_in.audio = p_dec_out.audio.clone();
    p_encoder.fmt_out = EsFormat::init(EsCategory::Audio, p_cfg.i_codec);

    if let Err(err) = encoder_audio_configure(p_cfg, &p_dec_out.audio, p_encoder, false) {
        p_encoder.destroy();
        return Err(err);
    }

    p_encoder.fmt_in.audio.i_format = i_codec_in;
    if p_encoder.fmt_out.audio.i_channels == 0 {
        p_encoder.fmt_out.audio.i_channels = 2;
        p_encoder.fmt_out.audio.i_physical_channels = AOUT_CHANS_STEREO;
    }

    let loaded = load_encoder_module(p_encoder, "audio encoder", p_cfg.psz_name.as_deref());
    let has_module = loaded.is_some();
    if let Some(module) = loaded {
        p_encoder.p_module = Some(module);
        p_encoder.ops_active = true;
    }

    p_encoder.fmt_in.audio.i_format = p_encoder.fmt_in.i_codec;
    p_enc_wanted_in.copy_from(&p_encoder.fmt_in);

    p_encoder.destroy();

    if has_module {
        Ok(())
    } else {
        Err(VlcError::NotFound("cannot find audio encoder".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    struct MockOps {
        flushed: bool,
        close_count: Arc<AtomicUsize>,
    }

    impl EncoderOps for MockOps {
        fn encode_video(
            &mut self,
            _encoder: &mut Encoder,
            pic: Option<&Picture>,
        ) -> VlcResult<Vec<VlcFrame>> {
            match pic {
                Some(p) => {
                    let mut frame = VlcFrame::new(p.data.clone());
                    frame.pts = p.pts;
                    Ok(vec![frame])
                }
                None if !self.flushed => {
                    self.flushed = true;
                    Ok(vec![VlcFrame::new(b"FLUSH_V".to_vec())])
                }
                None => Ok(Vec::new()),
            }
        }

        fn encode_audio(
            &mut self,
            _encoder: &mut Encoder,
            block: Option<&VlcFrame>,
        ) -> VlcResult<Vec<VlcFrame>> {
            match block {
                Some(b) => Ok(vec![b.clone()]),
                None if !self.flushed => {
                    self.flushed = true;
                    Ok(vec![VlcFrame::new(b"FLUSH_A".to_vec())])
                }
                None => Ok(Vec::new()),
            }
        }

        fn encode_spu(
            &mut self,
            _encoder: &mut Encoder,
            spu: Option<&Subpicture>,
        ) -> VlcResult<Vec<VlcFrame>> {
            match spu {
                Some(s) => Ok(vec![VlcFrame::new(s.data.clone())]),
                None => Ok(Vec::new()),
            }
        }

        fn close(&mut self, _encoder: &mut Encoder) {
            self.close_count.fetch_add(1, Ordering::SeqCst);
        }
    }

    struct MockLoader {
        close_count: Arc<AtomicUsize>,
    }

    impl ModuleLoader for MockLoader {
        fn load(
            &mut self,
            capability: &str,
            name: Option<&str>,
            _encoder: &mut Encoder,
        ) -> Option<EncoderModule> {
            if name == Some("missing") {
                return None;
            }
            Some(EncoderModule {
                name: name.unwrap_or("mock").to_string(),
                capability: capability.to_string(),
                ops: Box::new(MockOps {
                    flushed: false,
                    close_count: Arc::clone(&self.close_count),
                }),
            })
        }
    }

    #[test]
    fn config_init_and_clean_resets_fields() {
        let mut cfg = TranscodeEncoderConfig {
            i_codec: VlcFourcc::from_bytes(*b"H264"),
            psz_name: Some("x264".into()),
            psz_lang: Some("eng".into()),
            p_config_chain: vec![ConfigOption {
                name: "preset".into(),
                value: Some("fast".into()),
            }],
            ..TranscodeEncoderConfig::default()
        };

        transcode_encoder_config_clean(&mut cfg);
        assert!(cfg.psz_name.is_none());
        assert!(cfg.psz_lang.is_none());
        assert!(cfg.p_config_chain.is_empty());

        transcode_encoder_config_init(&mut cfg);
        assert_eq!(cfg.i_codec, VlcFourcc(0));
        assert_eq!(first_valid(0, 42, 99), 42);
        assert_eq!(ENC_FRAMERATE / ENC_FRAMERATE_BASE, 25);
    }

    #[test]
    fn new_validates_encoder_and_category_and_initializes_formats() {
        let mut fmt = EsFormat::init(EsCategory::Unknown, VlcFourcc::from_bytes(*b"H264"));
        assert!(transcode_encoder_new(Some(Box::new(Encoder::new())), &fmt).is_none());
        assert!(transcode_encoder_new(None, &fmt).is_none());

        fmt.i_cat = EsCategory::Video;
        fmt.i_id = 7;
        fmt.i_group = 2;
        fmt.psz_language = Some("fra".into());

        let enc = transcode_encoder_new(Some(Box::new(Encoder::new())), &fmt)
            .expect("video encoder should initialize");
        assert!(!transcode_encoder_opened(&enc));
        assert_eq!(transcode_encoder_format_in(&enc).unwrap().i_id, 7);
        assert_eq!(transcode_encoder_format_out(&enc).unwrap().i_id, 7);
        assert_eq!(transcode_encoder_format_out(&enc).unwrap().i_group, 2);
        assert_eq!(
            transcode_encoder_format_out(&enc)
                .unwrap()
                .psz_language
                .as_deref(),
            Some("fra")
        );
        assert!(enc.pp_pics.is_some());

        transcode_encoder_delete(enc);
    }

    #[test]
    fn update_format_in_applies_video_src_only_when_closed() {
        let close_count = Arc::new(AtomicUsize::new(0));
        let loader = MockLoader {
            close_count: Arc::clone(&close_count),
        };
        let mut fmt = EsFormat::init(EsCategory::Video, VlcFourcc::from_bytes(*b"I420"));
        fmt.video.i_width = 1920;
        fmt.video.i_height = 1080;
        fmt.video.i_visible_width = 1920;
        fmt.video.i_visible_height = 1080;

        let mut enc = transcode_encoder_new(Some(Box::new(Encoder::with_loader(Box::new(loader)))), &fmt)
            .unwrap();

        let mut cfg = TranscodeEncoderConfig::default();
        cfg.i_codec = VlcFourcc::from_bytes(*b"H264");
        cfg.video.f_scale = 0.5;
        cfg.video.fps = VlcRational::new(30, 1);

        transcode_encoder_update_format_in(&mut enc, &fmt, &cfg);
        let fmt_in = transcode_encoder_format_in(&enc).unwrap();
        assert_eq!(fmt_in.video.i_visible_width, 960);
        assert_eq!(fmt_in.video.i_visible_height, 540);
        assert_eq!(fmt_in.video.i_frame_rate, 30);

        transcode_encoder_open(&mut enc, &cfg).unwrap();
        assert!(transcode_encoder_opened(&enc));

        let mut other = fmt.clone();
        other.video.i_visible_width = 640;
        transcode_encoder_update_format_in(&mut enc, &other, &cfg);
        assert_eq!(
            transcode_encoder_format_in(&enc)
                .unwrap()
                .video
                .i_visible_width,
            960
        );

        let mut new_out = EsFormat::init(EsCategory::Video, VlcFourcc::from_bytes(*b"HEVC"));
        new_out.i_bitrate = 4_000_000;
        transcode_encoder_update_format_out(&mut enc, &new_out);
        assert_eq!(transcode_encoder_format_out(&enc).unwrap().i_bitrate, 4_000_000);

        transcode_encoder_close(&mut enc);
        assert!(!transcode_encoder_opened(&enc));
        assert_eq!(close_count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn open_encode_drain_and_async_output_round_trip() {
        let close_count = Arc::new(AtomicUsize::new(0));
        let loader = MockLoader {
            close_count: Arc::clone(&close_count),
        };
        let fmt = EsFormat::init(EsCategory::Video, VlcFourcc::from_bytes(*b"I420"));
        let mut enc = transcode_encoder_new(Some(Box::new(Encoder::with_loader(Box::new(loader)))), &fmt)
            .unwrap();

        let mut cfg = TranscodeEncoderConfig::default();
        cfg.i_codec = VlcFourcc::from_bytes(*b"H264");
        cfg.video.threads.i_count = 2;

        // Drain before open must fail.
        let mut out = Vec::new();
        assert!(transcode_encoder_drain(&mut enc, &mut out).is_err());

        transcode_encoder_open(&mut enc, &cfg).unwrap();

        let pic = Picture {
            data: vec![1, 2, 3, 4],
            pts: vlc_tick_from_ms(40),
            ..Picture::default()
        };
        let sync_out = transcode_encoder_encode(&mut enc, EncoderInput::Video(Some(pic))).unwrap();
        assert!(sync_out.is_empty());

        transcode_encoder_drain(&mut enc, &mut out).unwrap();
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].data, vec![1, 2, 3, 4]);
        assert_eq!(out[1].data, b"FLUSH_V");
        assert!(transcode_encoder_get_output_async(&mut enc).is_empty());

        transcode_encoder_close(&mut enc);
        assert_eq!(close_count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn test_audio_encoder_probe_and_category_guards() {
        let close_count = Arc::new(AtomicUsize::new(0));
        let loader = MockLoader {
            close_count: Arc::clone(&close_count),
        };
        let mut encoder = Encoder::with_loader(Box::new(loader));
        let mut wanted = EsFormat::default();
        let mut dec_fmt = EsFormat::init(EsCategory::Audio, VlcFourcc::from_bytes(*b"f32l"));
        dec_fmt.audio.i_format = VlcFourcc::from_bytes(*b"f32l");
        dec_fmt.audio.i_rate = 48_000;
        dec_fmt.audio.i_channels = 2;
        dec_fmt.audio.i_bitspersample = 32;

        let mut cfg = TranscodeEncoderConfig::default();
        cfg.i_codec = VlcFourcc::from_bytes(*b"mp4a");
        cfg.audio.i_bitrate = 192_000;

        assert!(
            transcode_encoder_test(None, &cfg, &dec_fmt, dec_fmt.i_codec, &mut wanted).is_err()
        );

        let video_fmt = EsFormat::init(EsCategory::Video, VlcFourcc::from_bytes(*b"I420"));
        assert!(
            transcode_encoder_test(
                Some(&mut encoder),
                &cfg,
                &video_fmt,
                video_fmt.i_codec,
                &mut wanted
            )
            .is_err()
        );

        transcode_encoder_test(
            Some(&mut encoder),
            &cfg,
            &dec_fmt,
            VlcFourcc::from_bytes(*b"s16l"),
            &mut wanted,
        )
        .expect("audio test probe should succeed");
        assert_eq!(wanted.i_cat, EsCategory::Audio);
        assert_eq!(wanted.audio.i_rate, 48_000);
        assert_eq!(wanted.audio.i_channels, 2);
        assert_eq!(close_count.load(Ordering::SeqCst), 1);
    }
}
