//! Pure-Rust port of `videolan/vlc` `modules/hw/vdpau/sharpen.c`:
//! VDPAU sharpen video filter.
//!
//! Upstream provenance:
//! - Source: `modules/hw/vdpau/sharpen.c`
//! - Copyright (C) 2013 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

use crate::prelude::*;

/// Upstream VLC fourcc for VDPAU video surfaces: `VLC_FOURCC('V','D','V','Y')`.
pub const VLC_CODEC_VDPAU_VIDEO: VlcFourcc = VlcFourcc::from_bytes(*b"VDVY");

/// Configuration prefix passed to `config_ChainParse` in `Open()`.
pub const SHARPEN_CFG_PREFIX: &str = "sharpen-";

/// Variable name watched for runtime sharpen sigma updates.
pub const SHARPEN_SIGMA_VAR: &str = "sharpen-sigma";

/// Module configuration option names (`static const char *const options[]`).
pub const SHARPEN_OPTIONS: &[&str] = &["sigma"];

/// Module metadata matching `vlc_module_begin()` / `vlc_module_end()`.
pub const MODULE_DESCRIPTION: &str = "VDPAU sharpen video filter";
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_VIDEO_VFILTER";
pub const MODULE_SHORTCUT: &str = "sharpen";

/// Video context identifier (`enum vlc_video_context_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcVideoContextType {
    Vdpau,
    Other(u32),
}

/// Decoder device identifier (`enum vlc_decoder_device_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcDecoderDeviceType {
    Vdpau,
    Other(u32),
}

/// VDPAU status codes returned by `vdp_*` calls.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VdpStatus {
    Ok,
    NoImplementation,
    InvalidHandle,
    InvalidValue,
    Error(u32),
}

/// VDPAU video mixer features (`VdpVideoMixerFeature`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VdpVideoMixerFeature {
    DeinterlaceTemporal,
    DeinterlaceTemporalSpatial,
    InverseTelecine,
    NoiseReduction,
    Sharpness,
    LumaKey,
    HighQualityScalingL1,
}

/// VDPAU video mixer picture structure (`VdpVideoMixerPictureStructure`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VdpVideoMixerPictureStructure {
    #[default]
    Frame,
    TopField,
    BottomField,
}

/// VDPAU color procamp settings (`VdpProcamp`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VdpProcamp {
    pub struct_version: u32,
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub hue: f32,
}

impl Default for VdpProcamp {
    fn default() -> Self {
        Self {
            struct_version: 0,
            brightness: 0.0,
            contrast: 1.0,
            saturation: 1.0,
            hue: 0.0,
        }
    }
}

/// Opaque VDPAU decoder device handle (`vdpau_decoder_device_t` / `struct vlc_vdp_device`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VdpauDecoderDevice {
    pub device: u32,
    pub sharpness_supported: bool,
    pub query_status: VdpStatus,
}

impl VdpauDecoderDevice {
    pub const fn new(device: u32, sharpness_supported: bool) -> Self {
        Self {
            device,
            sharpness_supported,
            query_status: VdpStatus::Ok,
        }
    }

    /// Mirrors `vdp_video_mixer_query_feature_support(...)`.
    pub fn query_feature_support(&self, feature: VdpVideoMixerFeature) -> Result<bool, VdpStatus> {
        if self.query_status != VdpStatus::Ok {
            return Err(self.query_status);
        }
        match feature {
            VdpVideoMixerFeature::Sharpness => Ok(self.sharpness_supported),
            _ => Ok(false),
        }
    }
}

/// Decoder device wrapper (`vlc_decoder_device`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcDecoderDevice {
    pub device_type: VlcDecoderDeviceType,
    pub opaque: Option<VdpauDecoderDevice>,
}

impl VlcDecoderDevice {
    /// Mirrors `GetVDPAUOpaqueDevice(vlc_decoder_device *device)`.
    pub fn vdpau_opaque(&self) -> Option<&VdpauDecoderDevice> {
        if self.device_type != VlcDecoderDeviceType::Vdpau {
            return None;
        }
        self.opaque.as_ref()
    }
}

/// Video context wrapper (`vlc_video_context`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcVideoContext {
    pub context_type: VlcVideoContextType,
    pub device: Option<VlcDecoderDevice>,
}

impl VlcVideoContext {
    pub fn new_vdpau(device: VdpauDecoderDevice) -> Self {
        Self {
            context_type: VlcVideoContextType::Vdpau,
            device: Some(VlcDecoderDevice {
                device_type: VlcDecoderDeviceType::Vdpau,
                opaque: Some(device),
            }),
        }
    }

    /// Mirrors `vlc_video_context_GetType`.
    pub const fn get_type(&self) -> VlcVideoContextType {
        self.context_type
    }

    /// Mirrors `vlc_video_context_HoldDevice`.
    pub fn hold_device(&self) -> Option<&VlcDecoderDevice> {
        self.device.as_ref()
    }
}

/// Minimal video format descriptor used for `video_format_IsSimilar` validation.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub sar: VlcRational,
}

impl VideoFormat {
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            i_chroma: chroma,
            i_width: width,
            i_height: height,
            i_visible_width: width,
            i_visible_height: height,
            sar: VlcRational::new(1, 1),
        }
    }

    /// Mirrors `video_format_IsSimilar(&fmt_in.video, &fmt_out.video)`.
    pub fn is_similar(&self, other: &Self) -> bool {
        self.i_chroma == other.i_chroma
            && self.i_width == other.i_width
            && self.i_height == other.i_height
            && self.i_visible_width == other.i_visible_width
            && self.i_visible_height == other.i_visible_height
            && self.sar == other.sar
    }
}

/// Shared VDPAU video surface frame (`vlc_vdp_video_frame_t`).
#[derive(Debug)]
pub struct VlcVdpVideoFrame {
    pub surface: u32,
    pub refs: AtomicUsize,
}

impl VlcVdpVideoFrame {
    pub fn new(surface: u32) -> Self {
        Self {
            surface,
            refs: AtomicUsize::new(1),
        }
    }
}

/// Per-picture VDPAU field context (`vlc_vdp_video_field_t`).
#[derive(Debug)]
pub struct VlcVdpVideoField {
    pub frame: Option<VlcVdpVideoFrame>,
    pub structure: VdpVideoMixerPictureStructure,
    pub procamp: VdpProcamp,
    pub sharpen: f32,
}

impl Default for VlcVdpVideoField {
    fn default() -> Self {
        Self {
            frame: None,
            structure: VdpVideoMixerPictureStructure::Frame,
            procamp: VdpProcamp::default(),
            sharpen: 0.0,
        }
    }
}

/// Picture carrying a generic frame buffer and optional VDPAU field context (`picture_t`).
#[derive(Debug)]
pub struct VdpauPicture {
    pub frame: VlcFrame,
    pub context: Option<VlcVdpVideoField>,
}

impl VdpauPicture {
    pub fn new(data: Vec<u8>, context: Option<VlcVdpVideoField>) -> Self {
        Self {
            frame: VlcFrame::new(data),
            context,
        }
    }
}

/// Converts VLC's `sharpen-sigma` range (`[-2.0, +2.0]`) to VDPAU sharpness (`[-1.0, +1.0]`).
///
/// Mirrors `vlc_to_vdp_sigma(float sigma)` in `sharpen.c`:
/// divides by `2.0` and clamps to `[-1.0, +1.0]`.
#[inline]
pub fn vlc_to_vdp_sigma(mut sigma: f32) -> f32 {
    sigma /= 2.0;
    if sigma > 1.0 {
        sigma = 1.0;
    }
    if sigma < -1.0 {
        sigma = -1.0;
    }
    sigma
}

/// Clamp a VDPAU sharpen value to `[-1.0, +1.0]`, matching `Sharpen()` in `sharpen.c`.
#[inline]
fn clamp_vdp_sharpen(mut value: f32) -> f32 {
    if value > 1.0 {
        value = 1.0;
    }
    if value < -1.0 {
        value = -1.0;
    }
    value
}

/// Filter private state (`filter_sys_t`), storing the IEEE-754 bit pattern of `sigma` atomically.
#[derive(Debug)]
pub struct FilterSys {
    sigma: AtomicU32,
}

impl FilterSys {
    pub fn new(initial_vlc_sigma: f32) -> Self {
        let vdp_sigma = vlc_to_vdp_sigma(initial_vlc_sigma);
        Self {
            sigma: AtomicU32::new(vdp_sigma.to_bits()),
        }
    }

    #[inline]
    pub fn load_vdp_sigma(&self) -> f32 {
        f32::from_bits(self.sigma.load(Ordering::SeqCst))
    }

    #[inline]
    pub fn store_vlc_sigma(&self, vlc_sigma: f32) {
        let vdp_sigma = vlc_to_vdp_sigma(vlc_sigma);
        self.sigma.store(vdp_sigma.to_bits(), Ordering::SeqCst);
    }

    /// Mirrors `SharpenCallback(vlc_object_t *, const char *, vlc_value_t, vlc_value_t, void *)`.
    pub fn sharpen_callback(
        &self,
        _varname: &str,
        _prev: &VlcValue,
        cur: &VlcValue,
    ) -> VlcResult<()> {
        match cur {
            VlcValue::Float(val) => {
                self.store_vlc_sigma(*val);
                Ok(())
            }
            _ => Err(VlcError::BadVar),
        }
    }
}

/// Safe pure-Rust VDPAU sharpen video filter instance (`filter_t` + `filter_sys_t`).
#[derive(Debug)]
pub struct VdpauSharpenFilter {
    pub sys: FilterSys,
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub vctx_in: VlcVideoContext,
    pub callback_registered: bool,
    pub is_open: bool,
}

impl VdpauSharpenFilter {
    /// Opens and validates the VDPAU sharpen video filter.
    ///
    /// Mirrors `Open(filter_t *filter)` in `modules/hw/vdpau/sharpen.c`:
    /// 1. Validates `vctx_in` is `VLC_VIDEO_CONTEXT_VDPAU`.
    /// 2. Validates `fmt_in.i_chroma == VLC_CODEC_VDPAU_VIDEO`.
    /// 3. Validates `video_format_IsSimilar(&fmt_in, &fmt_out)`.
    /// 4. Extracts the opaque `VdpauDecoderDevice` (`VLC_EINVAL` -> `InvalidArg` if missing).
    /// 5. Queries `VDP_VIDEO_MIXER_FEATURE_SHARPNESS` support.
    /// 6. Parses `"sharpen-"` chain options and initializes atomic `sigma`.
    pub fn open(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        vctx_in: Option<VlcVideoContext>,
        cfg: &[(String, VlcValue)],
    ) -> VlcResult<Self> {
        let vctx = vctx_in.ok_or_else(|| {
            VlcError::Generic("missing input video context for VDPAU sharpen".into())
        })?;
        if vctx.get_type() != VlcVideoContextType::Vdpau {
            return Err(VlcError::Generic("video context is not VDPAU".into()));
        }
        if fmt_in.i_chroma != VLC_CODEC_VDPAU_VIDEO {
            return Err(VlcError::Generic("input chroma is not VDPAU video".into()));
        }
        if !fmt_in.is_similar(&fmt_out) {
            return Err(VlcError::Generic(
                "input and output video formats are not similar".into(),
            ));
        }

        let dec_dev = vctx.hold_device().ok_or_else(|| {
            VlcError::InvalidArg("video context holds no decoder device".into())
        })?;
        let vdpau_decoder = dec_dev.vdpau_opaque().ok_or_else(|| {
            VlcError::InvalidArg("decoder device is not a VDPAU opaque device".into())
        })?;

        let ok = vdpau_decoder
            .query_feature_support(VdpVideoMixerFeature::Sharpness)
            .unwrap_or(false);
        if !ok {
            return Err(VlcError::Generic(
                "sharpening/blurring not supported by VDPAU device".into(),
            ));
        }

        let initial_sigma = parse_chain_sigma(cfg)?;
        let sys = FilterSys::new(initial_sigma);

        Ok(Self {
            sys,
            fmt_in,
            fmt_out,
            vctx_in: vctx,
            callback_registered: true,
            is_open: true,
        })
    }

    /// Applies the configured sharpen delta to a VDPAU picture context.
    ///
    /// Mirrors `Sharpen(filter_t *filter, picture_t *pic)`:
    /// If `pic.context` is `None`, returns immediately without error.
    /// Otherwise adds the current atomic `sigma` to `field.sharpen` and clamps to `[-1.0, +1.0]`.
    pub fn filter_video(&self, pic: &mut VdpauPicture) -> VlcResult<()> {
        if !self.is_open {
            return Err(VlcError::Generic("VDPAU sharpen filter is closed".into()));
        }
        let Some(field) = pic.context.as_mut() else {
            return Ok(());
        };
        let delta = self.sys.load_vdp_sigma();
        field.sharpen = clamp_vdp_sharpen(field.sharpen + delta);
        Ok(())
    }

    /// Invokes the `"sharpen-sigma"` variable callback if still registered.
    pub fn update_sigma(&self, prev: &VlcValue, cur: &VlcValue) -> VlcResult<()> {
        if !self.callback_registered {
            return Err(VlcError::NoVar);
        }
        self.sys.sharpen_callback(SHARPEN_SIGMA_VAR, prev, cur)
    }

    /// Mirrors `Close(filter_t *filter)`: unregisters the callback and closes the filter.
    pub fn close(&mut self) {
        self.callback_registered = false;
        self.is_open = false;
    }
}

impl Drop for VdpauSharpenFilter {
    fn drop(&mut self) {
        self.close();
    }
}

/// Parses `"sigma"` / `"sharpen-sigma"` from configuration entries (`config_ChainParse`).
fn parse_chain_sigma(cfg: &[(String, VlcValue)]) -> VlcResult<f32> {
    let mut sigma = 0.0f32;
    for (key, val) in cfg {
        if key == SHARPEN_SIGMA_VAR || key == SHARPEN_OPTIONS[0] {
            match val {
                VlcValue::Float(f) => sigma = *f,
                VlcValue::Int(i) => sigma = *i as f32,
                _ => return Err(VlcError::BadVar),
            }
        }
    }
    Ok(sigma)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_vdpau_ctx(sharpness_supported: bool) -> VlcVideoContext {
        VlcVideoContext::new_vdpau(VdpauDecoderDevice::new(1, sharpness_supported))
    }

    fn valid_vdpau_fmt() -> VideoFormat {
        VideoFormat::new(VLC_CODEC_VDPAU_VIDEO, 1920, 1080)
    }

    #[test]
    fn vlc_to_vdp_sigma_scales_and_clamps() {
        assert_eq!(vlc_to_vdp_sigma(0.0), 0.0);
        assert_eq!(vlc_to_vdp_sigma(1.0), 0.5);
        assert_eq!(vlc_to_vdp_sigma(-1.0), -0.5);
        assert_eq!(vlc_to_vdp_sigma(2.0), 1.0);
        assert_eq!(vlc_to_vdp_sigma(-2.0), -1.0);
        assert_eq!(vlc_to_vdp_sigma(5.0), 1.0);
        assert_eq!(vlc_to_vdp_sigma(-10.0), -1.0);
    }

    #[test]
    fn open_rejects_invalid_context_chroma_format_and_unsupported_device() {
        let fmt = valid_vdpau_fmt();

        // Missing context
        assert!(VdpauSharpenFilter::open(fmt, fmt, None, &[]).is_err());

        // Non-VDPAU context type
        let non_vdpau_ctx = VlcVideoContext {
            context_type: VlcVideoContextType::Other(99),
            device: None,
        };
        assert!(VdpauSharpenFilter::open(fmt, fmt, Some(non_vdpau_ctx), &[]).is_err());

        // Wrong chroma
        let wrong_chroma = VideoFormat::new(VlcFourcc::from_bytes(*b"I420"), 1920, 1080);
        assert!(
            VdpauSharpenFilter::open(wrong_chroma, wrong_chroma, Some(valid_vdpau_ctx(true)), &[])
                .is_err()
        );

        // Mismatched output format
        let different_out = VideoFormat::new(VLC_CODEC_VDPAU_VIDEO, 1280, 720);
        assert!(
            VdpauSharpenFilter::open(fmt, different_out, Some(valid_vdpau_ctx(true)), &[]).is_err()
        );

        // Missing opaque VDPAU device -> InvalidArg (VLC_EINVAL)
        let bad_dev_ctx = VlcVideoContext {
            context_type: VlcVideoContextType::Vdpau,
            device: Some(VlcDecoderDevice {
                device_type: VlcDecoderDeviceType::Other(1),
                opaque: None,
            }),
        };
        assert!(matches!(
            VdpauSharpenFilter::open(fmt, fmt, Some(bad_dev_ctx), &[]),
            Err(VlcError::InvalidArg(_))
        ));

        // Unsupported sharpness feature
        assert!(VdpauSharpenFilter::open(fmt, fmt, Some(valid_vdpau_ctx(false)), &[]).is_err());
    }

    #[test]
    fn filter_video_accumulates_and_clamps_sharpen_and_handles_missing_ctx() {
        let fmt = valid_vdpau_fmt();
        let cfg = vec![(SHARPEN_SIGMA_VAR.to_string(), VlcValue::Float(1.5))];
        let mut filter =
            VdpauSharpenFilter::open(fmt, fmt, Some(valid_vdpau_ctx(true)), &cfg).unwrap();

        // Picture without VDPAU field context is returned untouched
        let mut empty_pic = VdpauPicture::new(vec![], None);
        filter.filter_video(&mut empty_pic).unwrap();
        assert!(empty_pic.context.is_none());

        // Accumulates 0.75 + 0.5 -> clamped to 1.0
        let mut pic = VdpauPicture::new(
            vec![1, 2, 3],
            Some(VlcVdpVideoField {
                sharpen: 0.5,
                ..Default::default()
            }),
        );
        filter.filter_video(&mut pic).unwrap();
        assert_eq!(pic.context.as_ref().unwrap().sharpen, 1.0);

        // Dynamic callback update to negative sigma (-3.0 -> -1.0)
        filter
            .update_sigma(&VlcValue::Float(1.5), &VlcValue::Float(-3.0))
            .unwrap();
        let mut pic2 = VdpauPicture::new(
            vec![],
            Some(VlcVdpVideoField {
                sharpen: -0.25,
                ..Default::default()
            }),
        );
        filter.filter_video(&mut pic2).unwrap();
        assert_eq!(pic2.context.as_ref().unwrap().sharpen, -1.0);

        filter.close();
        assert!(!filter.is_open);
        assert!(!filter.callback_registered);
    }

    #[test]
    fn callback_rejects_non_float_values() {
        let sys = FilterSys::new(0.0);
        let res = sys.sharpen_callback(
            SHARPEN_SIGMA_VAR,
            &VlcValue::Float(0.0),
            &VlcValue::String("bad".into()),
        );
        assert_eq!(res, Err(VlcError::BadVar));
    }
}
