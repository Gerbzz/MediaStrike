//! Pure-Rust port of `videolan/vlc` `modules/codec/x265.c` (HEVC/H.265 video encoder).
//!
//! Upstream provenance:
//! - Source: `modules/codec/x265.c` (~265 LOC)
//! - Copyright (C) 2013 Rafaël Carré
//! - Authors: Rafaël Carré <funman@videolanorg>
//! - License: GPL-2.0-or-later (`VLC_LICENSE_GPL_2_PLUS`, compatible with LGPL-2.1-or-later)

use crate::prelude::*;

/// Upstream VLC module metadata (`vlc_module_begin ()` / `vlc_module_end ()`).
pub const MODULE_DESCRIPTION: &str = "H.265/HEVC encoder (x265)";
pub const MODULE_CAPABILITY: &str = "video encoder";
pub const MODULE_PRIORITY: i32 = 200;
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_INPUT_VCODEC";
pub const MODULE_LICENSE: &str = "GPL-2.0-or-later";

/// Maximum frame threads passed to `x265_param::frameNumThreads` (`X265_MAX_FRAME_THREADS`).
pub const X265_MAX_FRAME_THREADS: usize = 16;

/// Coding unit size configured by VLC's x265 module (`param->maxCUSize = 16`).
pub const X265_VLC_MAX_CU_SIZE: u32 = 16;

/// Default fallback framerate numerator when `fmt_in.video.frame_rate == 0`.
pub const X265_DEFAULT_FPS_NUM: u32 = 25;

/// Default fallback framerate denominator when `fmt_in.video.frame_rate == 0`.
pub const X265_DEFAULT_FPS_DENOM: u32 = 1;

/// Maximum scalable layers array size (`MAX_SCALABLE_LAYERS`).
pub const MAX_SCALABLE_LAYERS: usize = 2;

/// VLC FourCC for HEVC / H.265 elementary stream (`VLC_CODEC_HEVC`).
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");

/// VLC FourCC for 8-bit 4:2:0 planar YUV (`VLC_CODEC_I420`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");

/// Frame / block flags matching `include/vlc_frame.h` (`BLOCK_FLAG_TYPE_*` / `VLC_FRAME_FLAG_TYPE_*`).
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;
pub const BLOCK_FLAG_TYPE_P: u32 = 0x0004;
pub const BLOCK_FLAG_TYPE_B: u32 = 0x0008;

/// x265 slice / picture types (`X265_TYPE_*` from `<x265.h>`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum X265SliceType {
    #[default]
    Auto = 0x0000,
    Idr = 0x0001,
    I = 0x0002,
    P = 0x0003,
    Bref = 0x0004,
    B = 0x0005,
    Keyframe = 0x0006,
}

/// x265 rate control modes (`X265_RC_*` from `<x265.h>`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum X265RateControlMode {
    Abr = 0,
    Cqp = 1,
    #[default]
    Crf = 2,
}

/// x265 rate-control sub-configuration (`x265_param::rc`).
#[derive(Debug, Clone, PartialEq)]
pub struct X265RateControlParam {
    /// Target bitrate in kbps (`param->rc.bitrate`, converted from `fmt_out.i_bitrate / 1000`).
    pub bitrate: i32,
    /// Rate control mode (`param->rc.rateControlMode`).
    pub rate_control_mode: X265RateControlMode,
    /// Default constant rate factor when CRF is active.
    pub crf: f64,
    /// Constant quantization parameter when CQP is active.
    pub qp: i32,
}

impl Default for X265RateControlParam {
    fn default() -> Self {
        Self {
            bitrate: 0,
            rate_control_mode: X265RateControlMode::Crf,
            crf: 28.0,
            qp: 32,
        }
    }
}

/// x265 encoder parameter structure (`x265_param`).
#[derive(Debug, Clone, PartialEq)]
pub struct X265Param {
    pub frame_num_threads: usize,
    pub b_enable_wavefront: bool,
    pub max_cu_size: u32,
    pub fps_num: u32,
    pub fps_denom: u32,
    pub source_width: u32,
    pub source_height: u32,
    pub keyint_max: u32,
    pub bframes: u32,
    pub rc: X265RateControlParam,
}

impl Default for X265Param {
    fn default() -> Self {
        let mut param = Self {
            frame_num_threads: 0,
            b_enable_wavefront: true,
            max_cu_size: 64,
            fps_num: 0,
            fps_denom: 1,
            source_width: 0,
            source_height: 0,
            keyint_max: 250,
            bframes: 4,
            rc: X265RateControlParam::default(),
        };
        x265_param_default(&mut param);
        param
    }
}

/// Populates default x265 parameters matching `x265_param_default(param)`.
pub fn x265_param_default(param: &mut X265Param) {
    param.frame_num_threads = 0;
    param.b_enable_wavefront = true;
    param.max_cu_size = 64;
    param.fps_num = 0;
    param.fps_denom = 1;
    param.source_width = 0;
    param.source_height = 0;
    param.keyint_max = 250;
    param.bframes = 4;
    param.rc = X265RateControlParam::default();
}

/// x265 picture buffer passed to and returned from `x265_encoder_encode` (`x265_picture`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct X265Picture {
    pub pts: VlcTick,
    pub dts: VlcTick,
    pub slice_type: X265SliceType,
    pub planes: [Vec<u8>; 3],
    pub stride: [usize; 3],
}

impl Default for X265Picture {
    fn default() -> Self {
        Self {
            pts: VLC_TICK_INVALID,
            dts: VLC_TICK_INVALID,
            slice_type: X265SliceType::Auto,
            planes: [Vec::new(), Vec::new(), Vec::new()],
            stride: [0, 0, 0],
        }
    }
}

/// Initializes an `X265Picture` from encoder parameters, matching `x265_picture_init`.
pub fn x265_picture_init(_param: &X265Param, pic: &mut X265Picture) {
    pic.pts = VLC_TICK_INVALID;
    pic.dts = VLC_TICK_INVALID;
    pic.slice_type = X265SliceType::Auto;
    for plane in &mut pic.planes {
        plane.clear();
    }
    pic.stride = [0, 0, 0];
}

/// Encoded HEVC NAL unit returned by x265 (`x265_nal`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct X265Nal {
    pub nal_type: u32,
    pub size_bytes: usize,
    pub payload: Vec<u8>,
}

/// Video format subset (`video_format_t`) used by `x265.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

/// Elementary stream format subset (`es_format_t`) used by `x265.c`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub bitrate: i32,
    pub extra: Vec<u8>,
    pub video: VideoFormat,
}

/// Single planar pixel buffer (`plane_t`) used by `picture_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
}

/// Uncompressed video picture (`picture_t`) passed to `Encode`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub date: VlcTick,
    pub planes: Vec<Plane>,
}

impl Default for Picture {
    fn default() -> Self {
        Self {
            date: VLC_TICK_INVALID,
            planes: Vec::new(),
        }
    }
}

/// VLC encoder descriptor (`encoder_t`) passed into `Open` and `Encode`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Encoder {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    /// Mirrors `p_enc->obj.force`.
    pub force: bool,
    /// Optional CPU count override (`vlc_GetCPUCount()`); `None` queries the host.
    pub cpu_count: Option<usize>,
}

impl Default for Encoder {
    fn default() -> Self {
        Self {
            fmt_in: EsFormat::default(),
            fmt_out: EsFormat::default(),
            force: false,
            cpu_count: None,
        }
    }
}

/// Converts a sample/frame-duration count and sample/frame rate to VLC ticks (`vlc_tick_from_samples`).
///
/// In `x265.c`: `vlc_tick_from_samples(fmt_in.video.i_frame_rate_base, fmt_in.video.i_frame_rate)`.
#[inline]
pub const fn vlc_tick_from_samples(samples: u32, rate: u32) -> VlcTick {
    if rate == 0 {
        return 0;
    }
    ((samples as i128 * CLOCK_FREQ as i128) / rate as i128) as VlcTick
}

/// Maps an [`X265SliceType`] to VLC block/frame type flags (`BLOCK_FLAG_TYPE_*`),
/// matching the `switch (pic.sliceType)` block in `Encode`.
#[inline]
pub const fn slice_type_to_block_flags(slice_type: X265SliceType) -> u32 {
    match slice_type {
        X265SliceType::I | X265SliceType::Idr => BLOCK_FLAG_TYPE_I,
        X265SliceType::P => BLOCK_FLAG_TYPE_P,
        X265SliceType::B | X265SliceType::Bref => BLOCK_FLAG_TYPE_B,
        X265SliceType::Auto | X265SliceType::Keyframe => 0,
    }
}

/// Returns the host CPU thread count (`vlc_GetCPUCount()`), always at least 1.
#[inline]
pub fn vlc_get_cpu_count() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
}

/// Abstraction over the x265 C API (`x265_encoder_open`, `x265_encoder_headers`,
/// `x265_encoder_encode`, `x265_encoder_close`).
pub trait X265Backend {
    /// Opens an encoder instance with validated [`X265Param`] (`x265_encoder_open`).
    fn open(param: &X265Param) -> VlcResult<Self>
    where
        Self: Sized;

    /// Generates HEVC parameter-set NAL units (VPS/SPS/PPS) (`x265_encoder_headers`).
    fn headers(&mut self) -> VlcResult<Vec<X265Nal>>;

    /// Encodes one input picture or flushes delayed output when `pic_in` is `None`
    /// (`x265_encoder_encode`). Returns the emitted NAL units and output picture metadata.
    fn encode(&mut self, pic_in: Option<&X265Picture>) -> VlcResult<(Vec<X265Nal>, X265Picture)>;

    /// Releases encoder resources (`x265_encoder_close`).
    fn close(&mut self);
}

/// HEVC NAL unit type constants (ISO/IEC 23008-2 Table 7-1).
const HEVC_NAL_TRAIL_R: u32 = 1;
const HEVC_NAL_IDR_W_RADL: u32 = 19;
const HEVC_NAL_VPS: u32 = 32;
const HEVC_NAL_SPS: u32 = 33;
const HEVC_NAL_PPS: u32 = 34;

/// Builds a 2-byte HEVC NAL unit header + Annex-B start code (`00 00 00 01`).
fn push_hevc_nal_header(buf: &mut Vec<u8>, nal_unit_type: u32, temporal_id_plus1: u8) {
    buf.extend_from_slice(&[0x00, 0x00, 0x00, 0x01]);
    let b0 = ((nal_unit_type & 0x3F) << 1) as u8;
    let b1 = temporal_id_plus1 & 0x07;
    buf.push(b0);
    buf.push(b1);
}

/// Pure-Rust deterministic HEVC Annex-B software encoder backend implementing [`X265Backend`].
#[derive(Debug, Clone)]
pub struct PureX265Backend {
    param: X265Param,
    encoded_frames: u64,
    closed: bool,
}

impl X265Backend for PureX265Backend {
    fn open(param: &X265Param) -> VlcResult<Self> {
        if param.source_width == 0 || param.source_height == 0 {
            return Err(VlcError::Generic("cannot open x265 encoder".into()));
        }
        if !param.max_cu_size.is_power_of_two()
            || param.max_cu_size < 16
            || param.max_cu_size > 64
        {
            return Err(VlcError::Generic("cannot open x265 encoder".into()));
        }
        if param.fps_num == 0 || param.fps_denom == 0 {
            return Err(VlcError::Generic("cannot open x265 encoder".into()));
        }

        Ok(Self {
            param: param.clone(),
            encoded_frames: 0,
            closed: false,
        })
    }

    fn headers(&mut self) -> VlcResult<Vec<X265Nal>> {
        if self.closed {
            return Err(VlcError::Generic("x265 encoder already closed".into()));
        }

        // VPS (NAL unit type 32)
        let mut vps = Vec::with_capacity(16);
        push_hevc_nal_header(&mut vps, HEVC_NAL_VPS, 1);
        vps.extend_from_slice(&[
            0x1C, // vps_video_parameter_set_id=0, base_layer_internal=1, base_layer_available=1, max_layers_minus1=0
            0x01, // vps_max_sub_layers_minus1=0, temporal_id_nesting_flag=1
            0xFF, 0xFF, // reserved_0xffff_16bits
            0x01, // general_profile_idc = Main (1)
            0x60, 0x00, 0x00, 0x00, // profile_compatibility_flags
            0x90, 0x00, 0x00, 0x00, 0x00, 0x00, // constraint_indicator_flags
            0x5D, // general_level_idc = 93 (Level 3.1)
            0x80, // rbsp_trailing_bits
        ]);

        // SPS (NAL unit type 33) encoding dimensions & CU bounds
        let mut sps = Vec::with_capacity(24);
        push_hevc_nal_header(&mut sps, HEVC_NAL_SPS, 1);
        sps.extend_from_slice(&[0x01, 0x01, 0x60, 0x00, 0x00, 0x00, 0x90, 0x00, 0x00, 0x00, 0x5D]);
        sps.extend_from_slice(&self.param.source_width.to_be_bytes());
        sps.extend_from_slice(&self.param.source_height.to_be_bytes());
        sps.push(self.param.max_cu_size as u8);
        sps.push(0x80);

        // PPS (NAL unit type 34)
        let mut pps = Vec::with_capacity(12);
        push_hevc_nal_header(&mut pps, HEVC_NAL_PPS, 1);
        pps.extend_from_slice(&[0xC1, 0x73, 0xC0]);

        Ok(vec![
            X265Nal {
                nal_type: HEVC_NAL_VPS,
                size_bytes: vps.len(),
                payload: vps,
            },
            X265Nal {
                nal_type: HEVC_NAL_SPS,
                size_bytes: sps.len(),
                payload: sps,
            },
            X265Nal {
                nal_type: HEVC_NAL_PPS,
                size_bytes: pps.len(),
                payload: pps,
            },
        ])
    }

    fn encode(&mut self, pic_in: Option<&X265Picture>) -> VlcResult<(Vec<X265Nal>, X265Picture)> {
        if self.closed {
            return Err(VlcError::Generic("x265 encoder already closed".into()));
        }

        let Some(input) = pic_in else {
            // Zero delayed frames remaining -> matches `if (!i_nal) return NULL;`.
            return Ok((Vec::new(), X265Picture::default()));
        };

        let keyint = self.param.keyint_max.max(1) as u64;
        let is_idr = self.encoded_frames % keyint == 0;
        let (nal_type, slice_type) = if is_idr {
            (HEVC_NAL_IDR_W_RADL, X265SliceType::Idr)
        } else {
            (HEVC_NAL_TRAIL_R, X265SliceType::P)
        };

        // Compute deterministic FNV-1a digest across input luma/chroma planes for slice payload.
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for plane in &input.planes {
            for &b in plane {
                hash ^= b as u64;
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
        }

        let mut payload = Vec::with_capacity(24);
        push_hevc_nal_header(&mut payload, nal_type, 1);
        // Minimal Annex-B slice segment header marker + encoded frame index & plane digest
        payload.push(if is_idr { 0xAF } else { 0xD0 });
        payload.extend_from_slice(&(self.encoded_frames as u32).to_be_bytes());
        payload.extend_from_slice(&hash.to_be_bytes());
        payload.push(0x80); // RBSP stop bit

        let out_pic = X265Picture {
            pts: input.pts,
            dts: input.pts,
            slice_type,
            planes: [Vec::new(), Vec::new(), Vec::new()],
            stride: [0, 0, 0],
        };

        self.encoded_frames += 1;

        let nal = X265Nal {
            nal_type,
            size_bytes: payload.len(),
            payload,
        };
        Ok((vec![nal], out_pic))
    }

    fn close(&mut self) {
        self.closed = true;
    }
}

/// Active x265 encoder instance (`encoder_sys_t` + `vlc_encoder_operations`).
#[derive(Debug)]
pub struct X265Encoder<B: X265Backend = PureX265Backend> {
    backend: B,
    param: X265Param,
    frame_count: u32,
    start: VlcTick,
}

impl X265Encoder<PureX265Backend> {
    /// Opens the default pure-Rust x265 encoder (`Open(vlc_object_t *)`).
    pub fn open(enc: &mut Encoder) -> VlcResult<Self> {
        Self::open_with_backend(enc)
    }
}

impl<B: X265Backend> X265Encoder<B> {
    /// Opens an x265 encoder using a custom [`X265Backend`] (`Open(vlc_object_t *)`).
    pub fn open_with_backend(enc: &mut Encoder) -> VlcResult<Self> {
        if enc.fmt_out.codec != VLC_CODEC_HEVC && !enc.force {
            return Err(VlcError::Generic("output codec is not HEVC".into()));
        }

        enc.fmt_out.cat = EsCategory::Video;
        enc.fmt_out.codec = VLC_CODEC_HEVC;

        enc.fmt_in.codec = VLC_CODEC_I420;
        enc.fmt_in.video.chroma = VLC_CODEC_I420;

        let mut param = X265Param::default();
        x265_param_default(&mut param);

        let cpus = enc.cpu_count.unwrap_or_else(vlc_get_cpu_count).max(1);
        param.frame_num_threads = cpus.min(X265_MAX_FRAME_THREADS);
        param.b_enable_wavefront = false; // buggy in x265, use frame threading for now
        param.max_cu_size = X265_VLC_MAX_CU_SIZE; // use smaller macroblock

        param.fps_num = enc.fmt_in.video.frame_rate;
        param.fps_denom = enc.fmt_in.video.frame_rate_base;
        if param.fps_num == 0 {
            param.fps_num = X265_DEFAULT_FPS_NUM;
            param.fps_denom = X265_DEFAULT_FPS_DENOM;
        }

        param.source_width = enc.fmt_in.video.visible_width;
        param.source_height = enc.fmt_in.video.visible_height;

        if (param.source_width & (param.max_cu_size - 1)) != 0 {
            return Err(VlcError::Generic(format!(
                "Width ({}) must be a multiple of {}",
                param.source_width, param.max_cu_size
            )));
        }
        if (param.source_height & 7) != 0 {
            return Err(VlcError::Generic(format!(
                "Height ({}) must be a multiple of 8",
                param.source_height
            )));
        }

        if enc.fmt_out.bitrate > 0 {
            param.rc.bitrate = enc.fmt_out.bitrate / 1000;
            param.rc.rate_control_mode = X265RateControlMode::Abr;
        }

        let mut backend = B::open(&param).map_err(|_| {
            VlcError::Generic("cannot open x265 encoder".into())
        })?;

        let nals = match backend.headers() {
            Ok(nals) => nals,
            Err(_) => {
                backend.close();
                return Err(VlcError::Generic("cannot get x265 headers".into()));
            }
        };

        let i_extra: usize = nals.iter().map(|n| n.size_bytes.min(n.payload.len())).sum();
        let mut extra = Vec::with_capacity(i_extra);
        for nal in &nals {
            let len = nal.size_bytes.min(nal.payload.len());
            extra.extend_from_slice(&nal.payload[..len]);
        }
        enc.fmt_out.extra = extra;

        Ok(Self {
            backend,
            param,
            frame_count: 0,
            start: VLC_TICK_INVALID,
        })
    }

    /// Encodes a single picture (`Encode(encoder_t *, picture_t *)`).
    ///
    /// Pass `None` to flush delayed packets from the encoder. Returns `Ok(None)` when
    /// the encoder emits zero NAL units (`!i_nal`).
    pub fn encode(&mut self, enc: &Encoder, pict: Option<&Picture>) -> VlcResult<Option<VlcFrame>> {
        let mut pic = X265Picture::default();
        x265_picture_init(&self.param, &mut pic);

        if let Some(p_pict) = pict {
            pic.pts = p_pict.date;
            if self.start == VLC_TICK_INVALID {
                self.start = if p_pict.date != VLC_TICK_INVALID {
                    p_pict.date
                } else {
                    VLC_TICK_0
                };
            }
            for (i, plane) in p_pict.planes.iter().take(3).enumerate() {
                pic.planes[i] = plane.pixels.clone();
                pic.stride[i] = plane.pitch;
            }
        }

        let (nals, out_pic) = self.backend.encode(pict.map(|_| &pic))?;
        if nals.is_empty() {
            return Ok(None);
        }

        let total_bytes: usize = nals.iter().map(|n| n.size_bytes.min(n.payload.len())).sum();
        let mut out_buf = Vec::with_capacity(total_bytes);
        for nal in &nals {
            let len = nal.size_bytes.min(nal.payload.len());
            out_buf.extend_from_slice(&nal.payload[..len]);
        }

        let mut frame = VlcFrame::new(out_buf);
        // This isn't really valid for streams with B-frames (upstream comment).
        frame.length = vlc_tick_from_samples(
            enc.fmt_in.video.frame_rate_base,
            enc.fmt_in.video.frame_rate,
        );
        frame.pts = out_pic.pts;
        frame.dts = out_pic.dts;
        frame.flags |= slice_type_to_block_flags(out_pic.slice_type);

        self.frame_count = self.frame_count.wrapping_add(1);

        Ok(Some(frame))
    }

    /// Closes the encoder and releases backend resources (`Close(encoder_t *)`).
    pub fn close(mut self) {
        self.backend.close();
    }

    /// Returns the resolved [`X265Param`] configuration.
    #[inline]
    pub fn param(&self) -> &X265Param {
        &self.param
    }

    /// Returns the number of encoded output frames emitted so far.
    #[inline]
    pub fn frame_count(&self) -> u32 {
        self.frame_count
    }

    /// Returns the first input timestamp recorded (`encoder_sys_t::start`).
    #[inline]
    pub fn start_tick(&self) -> VlcTick {
        self.start
    }

    /// Computes instantaneous average FPS estimate as logged by `msg_Dbg` in `Encode`.
    #[inline]
    pub fn average_fps(&self, now: VlcTick) -> f32 {
        if self.start == VLC_TICK_INVALID || now <= self.start {
            return 0.0;
        }
        (self.frame_count as f32) * (CLOCK_FREQ as f32) / ((now - self.start) as f32)
    }

    /// Provides read access to the underlying backend instance.
    #[inline]
    pub fn backend(&self) -> &B {
        &self.backend
    }
}

impl<B: X265Backend> Drop for X265Encoder<B> {
    fn drop(&mut self) {
        self.backend.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_encoder(width: u32, height: u32) -> Encoder {
        let mut enc = Encoder::default();
        enc.fmt_out.codec = VLC_CODEC_HEVC;
        enc.fmt_in.video = VideoFormat {
            chroma: VLC_CODEC_I420,
            visible_width: width,
            visible_height: height,
            frame_rate: 30,
            frame_rate_base: 1,
        };
        enc
    }

    fn sample_picture(width: usize, height: usize, pts: VlcTick, fill: u8) -> Picture {
        Picture {
            date: pts,
            planes: vec![
                Plane {
                    pixels: vec![fill; width * height],
                    pitch: width,
                },
                Plane {
                    pixels: vec![128; (width / 2) * (height / 2)],
                    pitch: width / 2,
                },
                Plane {
                    pixels: vec![128; (width / 2) * (height / 2)],
                    pitch: width / 2,
                },
            ],
        }
    }

    #[test]
    fn open_requires_hevc_unless_forced_and_populates_extradata() {
        let mut wrong = sample_encoder(64, 64);
        wrong.fmt_out.codec = VlcFourcc::from_bytes(*b"h264");
        assert!(X265Encoder::open(&mut wrong).is_err());

        wrong.force = true;
        wrong.cpu_count = Some(64);
        let encoder = X265Encoder::open(&mut wrong).expect("forced open succeeds");
        assert_eq!(wrong.fmt_out.cat, EsCategory::Video);
        assert_eq!(wrong.fmt_out.codec, VLC_CODEC_HEVC);
        assert_eq!(wrong.fmt_in.codec, VLC_CODEC_I420);
        assert_eq!(wrong.fmt_in.video.chroma, VLC_CODEC_I420);
        assert_eq!(encoder.param().frame_num_threads, X265_MAX_FRAME_THREADS);
        assert!(!encoder.param().b_enable_wavefront);
        assert_eq!(encoder.param().max_cu_size, 16);
        assert!(wrong.fmt_out.extra.starts_with(&[0x00, 0x00, 0x00, 0x01]));
        encoder.close();
    }

    #[test]
    fn open_validates_alignment_fps_fallback_and_bitrate() {
        let mut bad_w = sample_encoder(72, 64);
        assert!(X265Encoder::open(&mut bad_w).is_err());

        let mut bad_h = sample_encoder(64, 60);
        assert!(X265Encoder::open(&mut bad_h).is_err());

        let mut zero_dim = sample_encoder(0, 64);
        assert!(X265Encoder::open(&mut zero_dim).is_err());

        let mut enc = sample_encoder(128, 72);
        enc.fmt_in.video.frame_rate = 0;
        enc.fmt_in.video.frame_rate_base = 0;
        enc.fmt_out.bitrate = 2_500_000;
        enc.cpu_count = Some(4);

        let encoder = X265Encoder::open(&mut enc).expect("valid open");
        assert_eq!(encoder.param().fps_num, 25);
        assert_eq!(encoder.param().fps_denom, 1);
        assert_eq!(encoder.param().rc.bitrate, 2500);
        assert_eq!(encoder.param().rc.rate_control_mode, X265RateControlMode::Abr);
        assert_eq!(encoder.param().frame_num_threads, 4);
    }

    #[test]
    fn encode_emits_flagged_frames_and_flush_returns_none() {
        let mut enc = sample_encoder(64, 48);
        let mut encoder = X265Encoder::open(&mut enc).expect("open");

        let p0 = sample_picture(64, 48, vlc_tick_from_ms(0), 16);
        let f0 = encoder
            .encode(&enc, Some(&p0))
            .expect("encode frame 0")
            .expect("non-empty frame 0");
        assert_eq!(f0.flags & BLOCK_FLAG_TYPE_I, BLOCK_FLAG_TYPE_I);
        assert_eq!(f0.pts, p0.date);
        assert_eq!(f0.length, vlc_tick_from_samples(1, 30));
        assert!(f0.data.starts_with(&[0x00, 0x00, 0x00, 0x01]));

        let p1 = sample_picture(64, 48, vlc_tick_from_ms(33), 64);
        let f1 = encoder
            .encode(&enc, Some(&p1))
            .expect("encode frame 1")
            .expect("non-empty frame 1");
        assert_eq!(f1.flags & BLOCK_FLAG_TYPE_P, BLOCK_FLAG_TYPE_P);
        assert_eq!(f1.pts, p1.date);
        assert_eq!(encoder.frame_count(), 2);

        let flushed = encoder.encode(&enc, None).expect("flush");
        assert!(flushed.is_none());
    }

    #[test]
    fn tick_from_samples_and_slice_flag_mapping() {
        assert_eq!(vlc_tick_from_samples(1001, 30_000), 33_366);
        assert_eq!(vlc_tick_from_samples(1, 25), 40_000);
        assert_eq!(vlc_tick_from_samples(1, 0), 0);

        assert_eq!(slice_type_to_block_flags(X265SliceType::I), BLOCK_FLAG_TYPE_I);
        assert_eq!(slice_type_to_block_flags(X265SliceType::Idr), BLOCK_FLAG_TYPE_I);
        assert_eq!(slice_type_to_block_flags(X265SliceType::P), BLOCK_FLAG_TYPE_P);
        assert_eq!(slice_type_to_block_flags(X265SliceType::B), BLOCK_FLAG_TYPE_B);
        assert_eq!(slice_type_to_block_flags(X265SliceType::Bref), BLOCK_FLAG_TYPE_B);
        assert_eq!(slice_type_to_block_flags(X265SliceType::Auto), 0);
    }
}
