//! Pure-Rust port of `videolan/vlc` `modules/access/v4l2/linux/videodev2.h`.
//!
//! Upstream source: `modules/access/v4l2/linux/videodev2.h` (Video for Linux Two UAPI header).
//! Provenance: Upstream VLC / Linux UAPI dual-licensed GPL-2.0-or-later / BSD-3-Clause,
//! ported in the context of `videolan/vlc` (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::fmt;

use crate::prelude::*;

// ============================================================================
// Common Constants & FourCC Helpers
// ============================================================================

pub const VIDEO_MAX_FRAME: usize = 32;
pub const VIDEO_MAX_PLANES: usize = 8;

/// Construct a little-endian V4L2 FourCC code (`v4l2_fourcc`).
#[inline]
pub const fn v4l2_fourcc(a: u8, b: u8, c: u8, d: u8) -> u32 {
    (a as u32) | ((b as u32) << 8) | ((c as u32) << 16) | ((d as u32) << 24)
}

/// Construct a big-endian V4L2 FourCC code (`v4l2_fourcc_be`).
#[inline]
pub const fn v4l2_fourcc_be(a: u8, b: u8, c: u8, d: u8) -> u32 {
    v4l2_fourcc(a, b, c, d) | (1u32 << 31)
}

/// Convert a raw V4L2 FourCC into a [`VlcFourcc`].
#[inline]
pub const fn v4l2_fourcc_to_vlc(fourcc: u32) -> VlcFourcc {
    VlcFourcc(fourcc)
}

/// Format a V4L2 FourCC into a human-readable 4-character string (plus `[BE]` marker if set).
pub fn v4l2_fourcc_display(fourcc: u32) -> String {
    let be = (fourcc & (1u32 << 31)) != 0;
    let raw = fourcc & !(1u32 << 31);
    let bytes = raw.to_le_bytes();
    let mut s = String::with_capacity(if be { 9 } else { 4 });
    for b in bytes {
        if b.is_ascii_graphic() || b == b' ' {
            s.push(b as char);
        } else {
            s.push('.');
        }
    }
    if be {
        s.push_str(" (BE)");
    }
    s
}

// ============================================================================
// Enums & Field / Type / Colorspace Helpers
// ============================================================================

pub const V4L2_FIELD_ANY: u32 = 0;
pub const V4L2_FIELD_NONE: u32 = 1;
pub const V4L2_FIELD_TOP: u32 = 2;
pub const V4L2_FIELD_BOTTOM: u32 = 3;
pub const V4L2_FIELD_INTERLACED: u32 = 4;
pub const V4L2_FIELD_SEQ_TB: u32 = 5;
pub const V4L2_FIELD_SEQ_BT: u32 = 6;
pub const V4L2_FIELD_ALTERNATE: u32 = 7;
pub const V4L2_FIELD_INTERLACED_TB: u32 = 8;
pub const V4L2_FIELD_INTERLACED_BT: u32 = 9;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum V4l2Field {
    #[default]
    Any = V4L2_FIELD_ANY,
    None = V4L2_FIELD_NONE,
    Top = V4L2_FIELD_TOP,
    Bottom = V4L2_FIELD_BOTTOM,
    Interlaced = V4L2_FIELD_INTERLACED,
    SeqTb = V4L2_FIELD_SEQ_TB,
    SeqBt = V4L2_FIELD_SEQ_BT,
    Alternate = V4L2_FIELD_ALTERNATE,
    InterlacedTb = V4L2_FIELD_INTERLACED_TB,
    InterlacedBt = V4L2_FIELD_INTERLACED_BT,
}

impl TryFrom<u32> for V4l2Field {
    type Error = VlcError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            V4L2_FIELD_ANY => Ok(Self::Any),
            V4L2_FIELD_NONE => Ok(Self::None),
            V4L2_FIELD_TOP => Ok(Self::Top),
            V4L2_FIELD_BOTTOM => Ok(Self::Bottom),
            V4L2_FIELD_INTERLACED => Ok(Self::Interlaced),
            V4L2_FIELD_SEQ_TB => Ok(Self::SeqTb),
            V4L2_FIELD_SEQ_BT => Ok(Self::SeqBt),
            V4L2_FIELD_ALTERNATE => Ok(Self::Alternate),
            V4L2_FIELD_INTERLACED_TB => Ok(Self::InterlacedTb),
            V4L2_FIELD_INTERLACED_BT => Ok(Self::InterlacedBt),
            other => Err(VlcError::InvalidArg(format!("unknown v4l2_field: {other}"))),
        }
    }
}

#[inline]
pub const fn v4l2_field_has_top(field: u32) -> bool {
    matches!(
        field,
        V4L2_FIELD_TOP
            | V4L2_FIELD_INTERLACED
            | V4L2_FIELD_INTERLACED_TB
            | V4L2_FIELD_INTERLACED_BT
            | V4L2_FIELD_SEQ_TB
            | V4L2_FIELD_SEQ_BT
    )
}

#[inline]
pub const fn v4l2_field_has_bottom(field: u32) -> bool {
    matches!(
        field,
        V4L2_FIELD_BOTTOM
            | V4L2_FIELD_INTERLACED
            | V4L2_FIELD_INTERLACED_TB
            | V4L2_FIELD_INTERLACED_BT
            | V4L2_FIELD_SEQ_TB
            | V4L2_FIELD_SEQ_BT
    )
}

#[inline]
pub const fn v4l2_field_has_both(field: u32) -> bool {
    matches!(
        field,
        V4L2_FIELD_INTERLACED
            | V4L2_FIELD_INTERLACED_TB
            | V4L2_FIELD_INTERLACED_BT
            | V4L2_FIELD_SEQ_TB
            | V4L2_FIELD_SEQ_BT
    )
}

#[inline]
pub const fn v4l2_field_has_t_or_b(field: u32) -> bool {
    matches!(
        field,
        V4L2_FIELD_BOTTOM | V4L2_FIELD_TOP | V4L2_FIELD_ALTERNATE
    )
}

pub const V4L2_BUF_TYPE_VIDEO_CAPTURE: u32 = 1;
pub const V4L2_BUF_TYPE_VIDEO_OUTPUT: u32 = 2;
pub const V4L2_BUF_TYPE_VIDEO_OVERLAY: u32 = 3;
pub const V4L2_BUF_TYPE_VBI_CAPTURE: u32 = 4;
pub const V4L2_BUF_TYPE_VBI_OUTPUT: u32 = 5;
pub const V4L2_BUF_TYPE_SLICED_VBI_CAPTURE: u32 = 6;
pub const V4L2_BUF_TYPE_SLICED_VBI_OUTPUT: u32 = 7;
pub const V4L2_BUF_TYPE_VIDEO_OUTPUT_OVERLAY: u32 = 8;
pub const V4L2_BUF_TYPE_VIDEO_CAPTURE_MPLANE: u32 = 9;
pub const V4L2_BUF_TYPE_VIDEO_OUTPUT_MPLANE: u32 = 10;
pub const V4L2_BUF_TYPE_SDR_CAPTURE: u32 = 11;
pub const V4L2_BUF_TYPE_SDR_OUTPUT: u32 = 12;
pub const V4L2_BUF_TYPE_PRIVATE: u32 = 0x80;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2BufType {
    VideoCapture = V4L2_BUF_TYPE_VIDEO_CAPTURE,
    VideoOutput = V4L2_BUF_TYPE_VIDEO_OUTPUT,
    VideoOverlay = V4L2_BUF_TYPE_VIDEO_OVERLAY,
    VbiCapture = V4L2_BUF_TYPE_VBI_CAPTURE,
    VbiOutput = V4L2_BUF_TYPE_VBI_OUTPUT,
    SlicedVbiCapture = V4L2_BUF_TYPE_SLICED_VBI_CAPTURE,
    SlicedVbiOutput = V4L2_BUF_TYPE_SLICED_VBI_OUTPUT,
    VideoOutputOverlay = V4L2_BUF_TYPE_VIDEO_OUTPUT_OVERLAY,
    VideoCaptureMplane = V4L2_BUF_TYPE_VIDEO_CAPTURE_MPLANE,
    VideoOutputMplane = V4L2_BUF_TYPE_VIDEO_OUTPUT_MPLANE,
    SdrCapture = V4L2_BUF_TYPE_SDR_CAPTURE,
    SdrOutput = V4L2_BUF_TYPE_SDR_OUTPUT,
    Private = V4L2_BUF_TYPE_PRIVATE,
}

impl TryFrom<u32> for V4l2BufType {
    type Error = VlcError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            V4L2_BUF_TYPE_VIDEO_CAPTURE => Ok(Self::VideoCapture),
            V4L2_BUF_TYPE_VIDEO_OUTPUT => Ok(Self::VideoOutput),
            V4L2_BUF_TYPE_VIDEO_OVERLAY => Ok(Self::VideoOverlay),
            V4L2_BUF_TYPE_VBI_CAPTURE => Ok(Self::VbiCapture),
            V4L2_BUF_TYPE_VBI_OUTPUT => Ok(Self::VbiOutput),
            V4L2_BUF_TYPE_SLICED_VBI_CAPTURE => Ok(Self::SlicedVbiCapture),
            V4L2_BUF_TYPE_SLICED_VBI_OUTPUT => Ok(Self::SlicedVbiOutput),
            V4L2_BUF_TYPE_VIDEO_OUTPUT_OVERLAY => Ok(Self::VideoOutputOverlay),
            V4L2_BUF_TYPE_VIDEO_CAPTURE_MPLANE => Ok(Self::VideoCaptureMplane),
            V4L2_BUF_TYPE_VIDEO_OUTPUT_MPLANE => Ok(Self::VideoOutputMplane),
            V4L2_BUF_TYPE_SDR_CAPTURE => Ok(Self::SdrCapture),
            V4L2_BUF_TYPE_SDR_OUTPUT => Ok(Self::SdrOutput),
            V4L2_BUF_TYPE_PRIVATE => Ok(Self::Private),
            other => Err(VlcError::InvalidArg(format!("unknown v4l2_buf_type: {other}"))),
        }
    }
}

#[inline]
pub const fn v4l2_type_is_multiplanar(buf_type: u32) -> bool {
    matches!(
        buf_type,
        V4L2_BUF_TYPE_VIDEO_CAPTURE_MPLANE | V4L2_BUF_TYPE_VIDEO_OUTPUT_MPLANE
    )
}

#[inline]
pub const fn v4l2_type_is_output(buf_type: u32) -> bool {
    matches!(
        buf_type,
        V4L2_BUF_TYPE_VIDEO_OUTPUT
            | V4L2_BUF_TYPE_VIDEO_OUTPUT_MPLANE
            | V4L2_BUF_TYPE_VIDEO_OVERLAY
            | V4L2_BUF_TYPE_VIDEO_OUTPUT_OVERLAY
            | V4L2_BUF_TYPE_VBI_OUTPUT
            | V4L2_BUF_TYPE_SLICED_VBI_OUTPUT
            | V4L2_BUF_TYPE_SDR_OUTPUT
    )
}

pub const V4L2_TUNER_RADIO: u32 = 1;
pub const V4L2_TUNER_ANALOG_TV: u32 = 2;
pub const V4L2_TUNER_DIGITAL_TV: u32 = 3;
pub const V4L2_TUNER_SDR: u32 = 4;
pub const V4L2_TUNER_RF: u32 = 5;
pub const V4L2_TUNER_ADC: u32 = V4L2_TUNER_SDR;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2TunerType {
    Radio = V4L2_TUNER_RADIO,
    AnalogTv = V4L2_TUNER_ANALOG_TV,
    DigitalTv = V4L2_TUNER_DIGITAL_TV,
    Sdr = V4L2_TUNER_SDR,
    Rf = V4L2_TUNER_RF,
}

impl TryFrom<u32> for V4l2TunerType {
    type Error = VlcError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            V4L2_TUNER_RADIO => Ok(Self::Radio),
            V4L2_TUNER_ANALOG_TV => Ok(Self::AnalogTv),
            V4L2_TUNER_DIGITAL_TV => Ok(Self::DigitalTv),
            V4L2_TUNER_SDR => Ok(Self::Sdr),
            V4L2_TUNER_RF => Ok(Self::Rf),
            other => Err(VlcError::InvalidArg(format!("unknown v4l2_tuner_type: {other}"))),
        }
    }
}

pub const V4L2_MEMORY_MMAP: u32 = 1;
pub const V4L2_MEMORY_USERPTR: u32 = 2;
pub const V4L2_MEMORY_OVERLAY: u32 = 3;
pub const V4L2_MEMORY_DMABUF: u32 = 4;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2Memory {
    Mmap = V4L2_MEMORY_MMAP,
    UserPtr = V4L2_MEMORY_USERPTR,
    Overlay = V4L2_MEMORY_OVERLAY,
    DmaBuf = V4L2_MEMORY_DMABUF,
}

impl TryFrom<u32> for V4l2Memory {
    type Error = VlcError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            V4L2_MEMORY_MMAP => Ok(Self::Mmap),
            V4L2_MEMORY_USERPTR => Ok(Self::UserPtr),
            V4L2_MEMORY_OVERLAY => Ok(Self::Overlay),
            V4L2_MEMORY_DMABUF => Ok(Self::DmaBuf),
            other => Err(VlcError::InvalidArg(format!("unknown v4l2_memory: {other}"))),
        }
    }
}

pub const V4L2_COLORSPACE_DEFAULT: u32 = 0;
pub const V4L2_COLORSPACE_SMPTE170M: u32 = 1;
pub const V4L2_COLORSPACE_SMPTE240M: u32 = 2;
pub const V4L2_COLORSPACE_REC709: u32 = 3;
pub const V4L2_COLORSPACE_BT878: u32 = 4;
pub const V4L2_COLORSPACE_470_SYSTEM_M: u32 = 5;
pub const V4L2_COLORSPACE_470_SYSTEM_BG: u32 = 6;
pub const V4L2_COLORSPACE_JPEG: u32 = 7;
pub const V4L2_COLORSPACE_SRGB: u32 = 8;
pub const V4L2_COLORSPACE_ADOBERGB: u32 = 9;
pub const V4L2_COLORSPACE_BT2020: u32 = 10;
pub const V4L2_COLORSPACE_RAW: u32 = 11;
pub const V4L2_COLORSPACE_DCI_P3: u32 = 12;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum V4l2Colorspace {
    #[default]
    Default = V4L2_COLORSPACE_DEFAULT,
    Smpte170m = V4L2_COLORSPACE_SMPTE170M,
    Smpte240m = V4L2_COLORSPACE_SMPTE240M,
    Rec709 = V4L2_COLORSPACE_REC709,
    Bt878 = V4L2_COLORSPACE_BT878,
    System470M = V4L2_COLORSPACE_470_SYSTEM_M,
    System470Bg = V4L2_COLORSPACE_470_SYSTEM_BG,
    Jpeg = V4L2_COLORSPACE_JPEG,
    Srgb = V4L2_COLORSPACE_SRGB,
    AdobeRgb = V4L2_COLORSPACE_ADOBERGB,
    Bt2020 = V4L2_COLORSPACE_BT2020,
    Raw = V4L2_COLORSPACE_RAW,
    DciP3 = V4L2_COLORSPACE_DCI_P3,
}

impl TryFrom<u32> for V4l2Colorspace {
    type Error = VlcError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            V4L2_COLORSPACE_DEFAULT => Ok(Self::Default),
            V4L2_COLORSPACE_SMPTE170M => Ok(Self::Smpte170m),
            V4L2_COLORSPACE_SMPTE240M => Ok(Self::Smpte240m),
            V4L2_COLORSPACE_REC709 => Ok(Self::Rec709),
            V4L2_COLORSPACE_BT878 => Ok(Self::Bt878),
            V4L2_COLORSPACE_470_SYSTEM_M => Ok(Self::System470M),
            V4L2_COLORSPACE_470_SYSTEM_BG => Ok(Self::System470Bg),
            V4L2_COLORSPACE_JPEG => Ok(Self::Jpeg),
            V4L2_COLORSPACE_SRGB => Ok(Self::Srgb),
            V4L2_COLORSPACE_ADOBERGB => Ok(Self::AdobeRgb),
            V4L2_COLORSPACE_BT2020 => Ok(Self::Bt2020),
            V4L2_COLORSPACE_RAW => Ok(Self::Raw),
            V4L2_COLORSPACE_DCI_P3 => Ok(Self::DciP3),
            other => Err(VlcError::InvalidArg(format!("unknown v4l2_colorspace: {other}"))),
        }
    }
}

#[inline]
pub const fn v4l2_map_colorspace_default(is_sdtv: bool, is_hdtv: bool) -> u32 {
    if is_sdtv {
        V4L2_COLORSPACE_SMPTE170M
    } else if is_hdtv {
        V4L2_COLORSPACE_REC709
    } else {
        V4L2_COLORSPACE_SRGB
    }
}

pub const V4L2_XFER_FUNC_DEFAULT: u32 = 0;
pub const V4L2_XFER_FUNC_709: u32 = 1;
pub const V4L2_XFER_FUNC_SRGB: u32 = 2;
pub const V4L2_XFER_FUNC_ADOBERGB: u32 = 3;
pub const V4L2_XFER_FUNC_SMPTE240M: u32 = 4;
pub const V4L2_XFER_FUNC_NONE: u32 = 5;
pub const V4L2_XFER_FUNC_DCI_P3: u32 = 6;
pub const V4L2_XFER_FUNC_SMPTE2084: u32 = 7;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum V4l2XferFunc {
    #[default]
    Default = V4L2_XFER_FUNC_DEFAULT,
    Rec709 = V4L2_XFER_FUNC_709,
    Srgb = V4L2_XFER_FUNC_SRGB,
    AdobeRgb = V4L2_XFER_FUNC_ADOBERGB,
    Smpte240m = V4L2_XFER_FUNC_SMPTE240M,
    None = V4L2_XFER_FUNC_NONE,
    DciP3 = V4L2_XFER_FUNC_DCI_P3,
    Smpte2084 = V4L2_XFER_FUNC_SMPTE2084,
}

impl TryFrom<u32> for V4l2XferFunc {
    type Error = VlcError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            V4L2_XFER_FUNC_DEFAULT => Ok(Self::Default),
            V4L2_XFER_FUNC_709 => Ok(Self::Rec709),
            V4L2_XFER_FUNC_SRGB => Ok(Self::Srgb),
            V4L2_XFER_FUNC_ADOBERGB => Ok(Self::AdobeRgb),
            V4L2_XFER_FUNC_SMPTE240M => Ok(Self::Smpte240m),
            V4L2_XFER_FUNC_NONE => Ok(Self::None),
            V4L2_XFER_FUNC_DCI_P3 => Ok(Self::DciP3),
            V4L2_XFER_FUNC_SMPTE2084 => Ok(Self::Smpte2084),
            other => Err(VlcError::InvalidArg(format!("unknown v4l2_xfer_func: {other}"))),
        }
    }
}

#[inline]
pub const fn v4l2_map_xfer_func_default(colsp: u32) -> u32 {
    match colsp {
        V4L2_COLORSPACE_ADOBERGB => V4L2_XFER_FUNC_ADOBERGB,
        V4L2_COLORSPACE_SMPTE240M => V4L2_XFER_FUNC_SMPTE240M,
        V4L2_COLORSPACE_DCI_P3 => V4L2_XFER_FUNC_DCI_P3,
        V4L2_COLORSPACE_RAW => V4L2_XFER_FUNC_NONE,
        V4L2_COLORSPACE_SRGB | V4L2_COLORSPACE_JPEG => V4L2_XFER_FUNC_SRGB,
        _ => V4L2_XFER_FUNC_709,
    }
}

pub const V4L2_YCBCR_ENC_DEFAULT: u32 = 0;
pub const V4L2_YCBCR_ENC_601: u32 = 1;
pub const V4L2_YCBCR_ENC_709: u32 = 2;
pub const V4L2_YCBCR_ENC_XV601: u32 = 3;
pub const V4L2_YCBCR_ENC_XV709: u32 = 4;
pub const V4L2_YCBCR_ENC_SYCC: u32 = 5;
pub const V4L2_YCBCR_ENC_BT2020: u32 = 6;
pub const V4L2_YCBCR_ENC_BT2020_CONST_LUM: u32 = 7;
pub const V4L2_YCBCR_ENC_SMPTE240M: u32 = 8;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum V4l2YcbcrEncoding {
    #[default]
    Default = V4L2_YCBCR_ENC_DEFAULT,
    Enc601 = V4L2_YCBCR_ENC_601,
    Enc709 = V4L2_YCBCR_ENC_709,
    Xv601 = V4L2_YCBCR_ENC_XV601,
    Xv709 = V4L2_YCBCR_ENC_XV709,
    Sycc = V4L2_YCBCR_ENC_SYCC,
    Bt2020 = V4L2_YCBCR_ENC_BT2020,
    Bt2020ConstLum = V4L2_YCBCR_ENC_BT2020_CONST_LUM,
    Smpte240m = V4L2_YCBCR_ENC_SMPTE240M,
}

impl TryFrom<u32> for V4l2YcbcrEncoding {
    type Error = VlcError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            V4L2_YCBCR_ENC_DEFAULT => Ok(Self::Default),
            V4L2_YCBCR_ENC_601 => Ok(Self::Enc601),
            V4L2_YCBCR_ENC_709 => Ok(Self::Enc709),
            V4L2_YCBCR_ENC_XV601 => Ok(Self::Xv601),
            V4L2_YCBCR_ENC_XV709 => Ok(Self::Xv709),
            V4L2_YCBCR_ENC_SYCC => Ok(Self::Sycc),
            V4L2_YCBCR_ENC_BT2020 => Ok(Self::Bt2020),
            V4L2_YCBCR_ENC_BT2020_CONST_LUM => Ok(Self::Bt2020ConstLum),
            V4L2_YCBCR_ENC_SMPTE240M => Ok(Self::Smpte240m),
            other => Err(VlcError::InvalidArg(format!("unknown v4l2_ycbcr_encoding: {other}"))),
        }
    }
}

#[inline]
pub const fn v4l2_map_ycbcr_enc_default(colsp: u32) -> u32 {
    match colsp {
        V4L2_COLORSPACE_REC709 | V4L2_COLORSPACE_DCI_P3 => V4L2_YCBCR_ENC_709,
        V4L2_COLORSPACE_BT2020 => V4L2_YCBCR_ENC_BT2020,
        V4L2_COLORSPACE_SMPTE240M => V4L2_YCBCR_ENC_SMPTE240M,
        _ => V4L2_YCBCR_ENC_601,
    }
}

pub const V4L2_QUANTIZATION_DEFAULT: u32 = 0;
pub const V4L2_QUANTIZATION_FULL_RANGE: u32 = 1;
pub const V4L2_QUANTIZATION_LIM_RANGE: u32 = 2;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum V4l2Quantization {
    #[default]
    Default = V4L2_QUANTIZATION_DEFAULT,
    FullRange = V4L2_QUANTIZATION_FULL_RANGE,
    LimRange = V4L2_QUANTIZATION_LIM_RANGE,
}

impl TryFrom<u32> for V4l2Quantization {
    type Error = VlcError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            V4L2_QUANTIZATION_DEFAULT => Ok(Self::Default),
            V4L2_QUANTIZATION_FULL_RANGE => Ok(Self::FullRange),
            V4L2_QUANTIZATION_LIM_RANGE => Ok(Self::LimRange),
            other => Err(VlcError::InvalidArg(format!("unknown v4l2_quantization: {other}"))),
        }
    }
}

#[inline]
pub const fn v4l2_map_quantization_default(is_rgb: bool, colsp: u32, ycbcr_enc: u32) -> u32 {
    if is_rgb && colsp == V4L2_COLORSPACE_BT2020 {
        V4L2_QUANTIZATION_LIM_RANGE
    } else if is_rgb
        || ycbcr_enc == V4L2_YCBCR_ENC_XV601
        || ycbcr_enc == V4L2_YCBCR_ENC_XV709
        || colsp == V4L2_COLORSPACE_JPEG
    {
        V4L2_QUANTIZATION_FULL_RANGE
    } else {
        V4L2_QUANTIZATION_LIM_RANGE
    }
}

pub const V4L2_PRIORITY_UNSET: u32 = 0;
pub const V4L2_PRIORITY_BACKGROUND: u32 = 1;
pub const V4L2_PRIORITY_INTERACTIVE: u32 = 2;
pub const V4L2_PRIORITY_RECORD: u32 = 3;
pub const V4L2_PRIORITY_DEFAULT: u32 = V4L2_PRIORITY_INTERACTIVE;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum V4l2Priority {
    #[default]
    Unset = V4L2_PRIORITY_UNSET,
    Background = V4L2_PRIORITY_BACKGROUND,
    Interactive = V4L2_PRIORITY_INTERACTIVE,
    Record = V4L2_PRIORITY_RECORD,
}

impl TryFrom<u32> for V4l2Priority {
    type Error = VlcError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            V4L2_PRIORITY_UNSET => Ok(Self::Unset),
            V4L2_PRIORITY_BACKGROUND => Ok(Self::Background),
            V4L2_PRIORITY_INTERACTIVE => Ok(Self::Interactive),
            V4L2_PRIORITY_RECORD => Ok(Self::Record),
            other => Err(VlcError::InvalidArg(format!("unknown v4l2_priority: {other}"))),
        }
    }
}

// ============================================================================
// Basic Geometry & Time Types
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct V4l2Rect {
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct V4l2Fract {
    pub numerator: u32,
    pub denominator: u32,
}

impl Default for V4l2Fract {
    fn default() -> Self {
        Self {
            numerator: 0,
            denominator: 1,
        }
    }
}

impl V4l2Fract {
    pub const fn new(numerator: u32, denominator: u32) -> Self {
        Self {
            numerator,
            denominator,
        }
    }

    pub const fn to_vlc_rational(self) -> VlcRational {
        VlcRational::new(self.numerator, self.denominator)
    }

    pub fn as_f64(self) -> f64 {
        if self.denominator == 0 {
            0.0
        } else {
            self.numerator as f64 / self.denominator as f64
        }
    }
}

impl From<VlcRational> for V4l2Fract {
    fn from(r: VlcRational) -> Self {
        Self {
            numerator: r.num,
            denominator: r.den,
        }
    }
}

impl From<V4l2Fract> for VlcRational {
    fn from(f: V4l2Fract) -> Self {
        f.to_vlc_rational()
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct V4l2Timeval {
    pub tv_sec: i64,
    pub tv_usec: i64,
}

impl V4l2Timeval {
    pub const fn to_vlc_tick(self) -> VlcTick {
        self.tv_sec
            .saturating_mul(CLOCK_FREQ)
            .saturating_add(self.tv_usec)
    }

    pub const fn from_vlc_tick(tick: VlcTick) -> Self {
        Self {
            tv_sec: tick / CLOCK_FREQ,
            tv_usec: tick % CLOCK_FREQ,
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct V4l2Timespec {
    pub tv_sec: i64,
    pub tv_nsec: i64,
}

impl V4l2Timespec {
    pub const fn to_vlc_tick(self) -> VlcTick {
        self.tv_sec
            .saturating_mul(CLOCK_FREQ)
            .saturating_add(self.tv_nsec / 1_000)
    }

    pub const fn from_vlc_tick(tick: VlcTick) -> Self {
        Self {
            tv_sec: tick / CLOCK_FREQ,
            tv_nsec: (tick % CLOCK_FREQ) * 1_000,
        }
    }
}

// ============================================================================
// Device Capabilities
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Capability {
    pub driver: [u8; 16],
    pub card: [u8; 32],
    pub bus_info: [u8; 32],
    pub version: u32,
    pub capabilities: u32,
    pub device_caps: u32,
    pub reserved: [u32; 3],
}

impl V4l2Capability {
    /// Effective capabilities for the opened device node.
    #[inline]
    pub const fn effective_caps(&self) -> u32 {
        if (self.capabilities & V4L2_CAP_DEVICE_CAPS) != 0 {
            self.device_caps
        } else {
            self.capabilities
        }
    }

    pub fn driver_str(&self) -> String {
        c_bytes_to_string(&self.driver)
    }

    pub fn card_str(&self) -> String {
        c_bytes_to_string(&self.card)
    }

    pub fn bus_info_str(&self) -> String {
        c_bytes_to_string(&self.bus_info)
    }
}

pub const V4L2_CAP_VIDEO_CAPTURE: u32 = 0x0000_0001;
pub const V4L2_CAP_VIDEO_OUTPUT: u32 = 0x0000_0002;
pub const V4L2_CAP_VIDEO_OVERLAY: u32 = 0x0000_0004;
pub const V4L2_CAP_VBI_CAPTURE: u32 = 0x0000_0010;
pub const V4L2_CAP_VBI_OUTPUT: u32 = 0x0000_0020;
pub const V4L2_CAP_SLICED_VBI_CAPTURE: u32 = 0x0000_0040;
pub const V4L2_CAP_SLICED_VBI_OUTPUT: u32 = 0x0000_0080;
pub const V4L2_CAP_RDS_CAPTURE: u32 = 0x0000_0100;
pub const V4L2_CAP_VIDEO_OUTPUT_OVERLAY: u32 = 0x0000_0200;
pub const V4L2_CAP_HW_FREQ_SEEK: u32 = 0x0000_0400;
pub const V4L2_CAP_RDS_OUTPUT: u32 = 0x0000_0800;
pub const V4L2_CAP_VIDEO_CAPTURE_MPLANE: u32 = 0x0000_1000;
pub const V4L2_CAP_VIDEO_OUTPUT_MPLANE: u32 = 0x0000_2000;
pub const V4L2_CAP_VIDEO_M2M_MPLANE: u32 = 0x0000_4000;
pub const V4L2_CAP_VIDEO_M2M: u32 = 0x0000_8000;
pub const V4L2_CAP_TUNER: u32 = 0x0001_0000;
pub const V4L2_CAP_AUDIO: u32 = 0x0002_0000;
pub const V4L2_CAP_RADIO: u32 = 0x0004_0000;
pub const V4L2_CAP_MODULATOR: u32 = 0x0008_0000;
pub const V4L2_CAP_SDR_CAPTURE: u32 = 0x0010_0000;
pub const V4L2_CAP_EXT_PIX_FORMAT: u32 = 0x0020_0000;
pub const V4L2_CAP_SDR_OUTPUT: u32 = 0x0040_0000;
pub const V4L2_CAP_READWRITE: u32 = 0x0100_0000;
pub const V4L2_CAP_ASYNCIO: u32 = 0x0200_0000;
pub const V4L2_CAP_STREAMING: u32 = 0x0400_0000;
pub const V4L2_CAP_DEVICE_CAPS: u32 = 0x8000_0000;

// ============================================================================
// Video Image Format & Pixel Format FourCCs
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2PixFormat {
    pub width: u32,
    pub height: u32,
    pub pixelformat: u32,
    pub field: u32,
    pub bytesperline: u32,
    pub sizeimage: u32,
    pub colorspace: u32,
    pub priv_data: u32,
    pub flags: u32,
    pub ycbcr_enc: u32,
    pub quantization: u32,
    pub xfer_func: u32,
}

impl V4l2PixFormat {
    #[inline]
    pub const fn has_ext_fields(&self) -> bool {
        self.priv_data == V4L2_PIX_FMT_PRIV_MAGIC
    }

    #[inline]
    pub const fn vlc_fourcc(&self) -> VlcFourcc {
        VlcFourcc(self.pixelformat)
    }
}

// RGB formats
pub const V4L2_PIX_FMT_RGB332: u32 = v4l2_fourcc(b'R', b'G', b'B', b'1');
pub const V4L2_PIX_FMT_RGB444: u32 = v4l2_fourcc(b'R', b'4', b'4', b'4');
pub const V4L2_PIX_FMT_ARGB444: u32 = v4l2_fourcc(b'A', b'R', b'1', b'2');
pub const V4L2_PIX_FMT_XRGB444: u32 = v4l2_fourcc(b'X', b'R', b'1', b'2');
pub const V4L2_PIX_FMT_RGB555: u32 = v4l2_fourcc(b'R', b'G', b'B', b'O');
pub const V4L2_PIX_FMT_ARGB555: u32 = v4l2_fourcc(b'A', b'R', b'1', b'5');
pub const V4L2_PIX_FMT_XRGB555: u32 = v4l2_fourcc(b'X', b'R', b'1', b'5');
pub const V4L2_PIX_FMT_RGB565: u32 = v4l2_fourcc(b'R', b'G', b'B', b'P');
pub const V4L2_PIX_FMT_RGB555X: u32 = v4l2_fourcc(b'R', b'G', b'B', b'Q');
pub const V4L2_PIX_FMT_ARGB555X: u32 = v4l2_fourcc_be(b'A', b'R', b'1', b'5');
pub const V4L2_PIX_FMT_XRGB555X: u32 = v4l2_fourcc_be(b'X', b'R', b'1', b'5');
pub const V4L2_PIX_FMT_RGB565X: u32 = v4l2_fourcc(b'R', b'G', b'B', b'R');
pub const V4L2_PIX_FMT_BGR666: u32 = v4l2_fourcc(b'B', b'G', b'R', b'H');
pub const V4L2_PIX_FMT_BGR24: u32 = v4l2_fourcc(b'B', b'G', b'R', b'3');
pub const V4L2_PIX_FMT_RGB24: u32 = v4l2_fourcc(b'R', b'G', b'B', b'3');
pub const V4L2_PIX_FMT_BGR32: u32 = v4l2_fourcc(b'B', b'G', b'R', b'4');
pub const V4L2_PIX_FMT_ABGR32: u32 = v4l2_fourcc(b'A', b'R', b'2', b'4');
pub const V4L2_PIX_FMT_XBGR32: u32 = v4l2_fourcc(b'X', b'R', b'2', b'4');
pub const V4L2_PIX_FMT_RGB32: u32 = v4l2_fourcc(b'R', b'G', b'B', b'4');
pub const V4L2_PIX_FMT_ARGB32: u32 = v4l2_fourcc(b'B', b'A', b'2', b'4');
pub const V4L2_PIX_FMT_XRGB32: u32 = v4l2_fourcc(b'B', b'X', b'2', b'4');

// Grey formats
pub const V4L2_PIX_FMT_GREY: u32 = v4l2_fourcc(b'G', b'R', b'E', b'Y');
pub const V4L2_PIX_FMT_Y4: u32 = v4l2_fourcc(b'Y', b'0', b'4', b' ');
pub const V4L2_PIX_FMT_Y6: u32 = v4l2_fourcc(b'Y', b'0', b'6', b' ');
pub const V4L2_PIX_FMT_Y10: u32 = v4l2_fourcc(b'Y', b'1', b'0', b' ');
pub const V4L2_PIX_FMT_Y12: u32 = v4l2_fourcc(b'Y', b'1', b'2', b' ');
pub const V4L2_PIX_FMT_Y16: u32 = v4l2_fourcc(b'Y', b'1', b'6', b' ');
pub const V4L2_PIX_FMT_Y16_BE: u32 = v4l2_fourcc_be(b'Y', b'1', b'6', b' ');

// Grey bit-packed formats
pub const V4L2_PIX_FMT_Y10BPACK: u32 = v4l2_fourcc(b'Y', b'1', b'0', b'B');

// Palette formats
pub const V4L2_PIX_FMT_PAL8: u32 = v4l2_fourcc(b'P', b'A', b'L', b'8');

// Chrominance formats
pub const V4L2_PIX_FMT_UV8: u32 = v4l2_fourcc(b'U', b'V', b'8', b' ');

// Luminance+Chrominance formats
pub const V4L2_PIX_FMT_YVU410: u32 = v4l2_fourcc(b'Y', b'V', b'U', b'9');
pub const V4L2_PIX_FMT_YVU420: u32 = v4l2_fourcc(b'Y', b'V', b'1', b'2');
pub const V4L2_PIX_FMT_YUYV: u32 = v4l2_fourcc(b'Y', b'U', b'Y', b'V');
pub const V4L2_PIX_FMT_YYUV: u32 = v4l2_fourcc(b'Y', b'Y', b'U', b'V');
pub const V4L2_PIX_FMT_YVYU: u32 = v4l2_fourcc(b'Y', b'V', b'Y', b'U');
pub const V4L2_PIX_FMT_UYVY: u32 = v4l2_fourcc(b'U', b'Y', b'V', b'Y');
pub const V4L2_PIX_FMT_VYUY: u32 = v4l2_fourcc(b'V', b'Y', b'U', b'Y');
pub const V4L2_PIX_FMT_YUV422P: u32 = v4l2_fourcc(b'4', b'2', b'2', b'P');
pub const V4L2_PIX_FMT_YUV411P: u32 = v4l2_fourcc(b'4', b'1', b'1', b'P');
pub const V4L2_PIX_FMT_Y41P: u32 = v4l2_fourcc(b'Y', b'4', b'1', b'P');
pub const V4L2_PIX_FMT_YUV444: u32 = v4l2_fourcc(b'Y', b'4', b'4', b'4');
pub const V4L2_PIX_FMT_YUV555: u32 = v4l2_fourcc(b'Y', b'U', b'V', b'O');
pub const V4L2_PIX_FMT_YUV565: u32 = v4l2_fourcc(b'Y', b'U', b'V', b'P');
pub const V4L2_PIX_FMT_YUV32: u32 = v4l2_fourcc(b'Y', b'U', b'V', b'4');
pub const V4L2_PIX_FMT_YUV410: u32 = v4l2_fourcc(b'Y', b'U', b'V', b'9');
pub const V4L2_PIX_FMT_YUV420: u32 = v4l2_fourcc(b'Y', b'U', b'1', b'2');
pub const V4L2_PIX_FMT_HI240: u32 = v4l2_fourcc(b'H', b'I', b'2', b'4');
pub const V4L2_PIX_FMT_HM12: u32 = v4l2_fourcc(b'H', b'M', b'1', b'2');
pub const V4L2_PIX_FMT_M420: u32 = v4l2_fourcc(b'M', b'4', b'2', b'0');

// Two planes -- one Y, one Cr + Cb interleaved
pub const V4L2_PIX_FMT_NV12: u32 = v4l2_fourcc(b'N', b'V', b'1', b'2');
pub const V4L2_PIX_FMT_NV21: u32 = v4l2_fourcc(b'N', b'V', b'2', b'1');
pub const V4L2_PIX_FMT_NV16: u32 = v4l2_fourcc(b'N', b'V', b'1', b'6');
pub const V4L2_PIX_FMT_NV61: u32 = v4l2_fourcc(b'N', b'V', b'6', b'1');
pub const V4L2_PIX_FMT_NV24: u32 = v4l2_fourcc(b'N', b'V', b'2', b'4');
pub const V4L2_PIX_FMT_NV42: u32 = v4l2_fourcc(b'N', b'V', b'4', b'2');

// Two non-contiguous planes - one Y, one Cr + Cb interleaved
pub const V4L2_PIX_FMT_NV12M: u32 = v4l2_fourcc(b'N', b'M', b'1', b'2');
pub const V4L2_PIX_FMT_NV21M: u32 = v4l2_fourcc(b'N', b'M', b'2', b'1');
pub const V4L2_PIX_FMT_NV16M: u32 = v4l2_fourcc(b'N', b'M', b'1', b'6');
pub const V4L2_PIX_FMT_NV61M: u32 = v4l2_fourcc(b'N', b'M', b'6', b'1');
pub const V4L2_PIX_FMT_NV12MT: u32 = v4l2_fourcc(b'T', b'M', b'1', b'2');
pub const V4L2_PIX_FMT_NV12MT_16X16: u32 = v4l2_fourcc(b'V', b'M', b'1', b'2');

// Three non-contiguous planes - Y, Cb, Cr
pub const V4L2_PIX_FMT_YUV420M: u32 = v4l2_fourcc(b'Y', b'M', b'1', b'2');
pub const V4L2_PIX_FMT_YVU420M: u32 = v4l2_fourcc(b'Y', b'M', b'2', b'1');

// Bayer formats
pub const V4L2_PIX_FMT_SBGGR8: u32 = v4l2_fourcc(b'B', b'A', b'8', b'1');
pub const V4L2_PIX_FMT_SGBRG8: u32 = v4l2_fourcc(b'G', b'B', b'R', b'G');
pub const V4L2_PIX_FMT_SGRBG8: u32 = v4l2_fourcc(b'G', b'R', b'B', b'G');
pub const V4L2_PIX_FMT_SRGGB8: u32 = v4l2_fourcc(b'R', b'G', b'G', b'B');
pub const V4L2_PIX_FMT_SBGGR10: u32 = v4l2_fourcc(b'B', b'G', b'1', b'0');
pub const V4L2_PIX_FMT_SGBRG10: u32 = v4l2_fourcc(b'G', b'B', b'1', b'0');
pub const V4L2_PIX_FMT_SGRBG10: u32 = v4l2_fourcc(b'B', b'A', b'1', b'0');
pub const V4L2_PIX_FMT_SRGGB10: u32 = v4l2_fourcc(b'R', b'G', b'1', b'0');
pub const V4L2_PIX_FMT_SBGGR10P: u32 = v4l2_fourcc(b'p', b'B', b'A', b'A');
pub const V4L2_PIX_FMT_SGBRG10P: u32 = v4l2_fourcc(b'p', b'G', b'A', b'A');
pub const V4L2_PIX_FMT_SGRBG10P: u32 = v4l2_fourcc(b'p', b'g', b'A', b'A');
pub const V4L2_PIX_FMT_SRGGB10P: u32 = v4l2_fourcc(b'p', b'R', b'A', b'A');
pub const V4L2_PIX_FMT_SBGGR10ALAW8: u32 = v4l2_fourcc(b'a', b'B', b'A', b'8');
pub const V4L2_PIX_FMT_SGBRG10ALAW8: u32 = v4l2_fourcc(b'a', b'G', b'A', b'8');
pub const V4L2_PIX_FMT_SGRBG10ALAW8: u32 = v4l2_fourcc(b'a', b'g', b'A', b'8');
pub const V4L2_PIX_FMT_SRGGB10ALAW8: u32 = v4l2_fourcc(b'a', b'R', b'A', b'8');
pub const V4L2_PIX_FMT_SBGGR10DPCM8: u32 = v4l2_fourcc(b'b', b'B', b'A', b'8');
pub const V4L2_PIX_FMT_SGBRG10DPCM8: u32 = v4l2_fourcc(b'b', b'G', b'A', b'8');
pub const V4L2_PIX_FMT_SGRBG10DPCM8: u32 = v4l2_fourcc(b'B', b'D', b'1', b'0');
pub const V4L2_PIX_FMT_SRGGB10DPCM8: u32 = v4l2_fourcc(b'b', b'R', b'A', b'8');
pub const V4L2_PIX_FMT_SBGGR12: u32 = v4l2_fourcc(b'B', b'G', b'1', b'2');
pub const V4L2_PIX_FMT_SGBRG12: u32 = v4l2_fourcc(b'G', b'B', b'1', b'2');
pub const V4L2_PIX_FMT_SGRBG12: u32 = v4l2_fourcc(b'B', b'A', b'1', b'2');
pub const V4L2_PIX_FMT_SRGGB12: u32 = v4l2_fourcc(b'R', b'G', b'1', b'2');
pub const V4L2_PIX_FMT_SBGGR16: u32 = v4l2_fourcc(b'B', b'Y', b'R', b'2');

// Compressed formats
pub const V4L2_PIX_FMT_MJPEG: u32 = v4l2_fourcc(b'M', b'J', b'P', b'G');
pub const V4L2_PIX_FMT_JPEG: u32 = v4l2_fourcc(b'J', b'P', b'E', b'G');
pub const V4L2_PIX_FMT_DV: u32 = v4l2_fourcc(b'd', b'v', b's', b'd');
pub const V4L2_PIX_FMT_MPEG: u32 = v4l2_fourcc(b'M', b'P', b'E', b'G');
pub const V4L2_PIX_FMT_H264: u32 = v4l2_fourcc(b'H', b'2', b'6', b'4');
pub const V4L2_PIX_FMT_H264_NO_SC: u32 = v4l2_fourcc(b'A', b'V', b'C', b'1');
pub const V4L2_PIX_FMT_H264_MVC: u32 = v4l2_fourcc(b'M', b'2', b'6', b'4');
pub const V4L2_PIX_FMT_H263: u32 = v4l2_fourcc(b'H', b'2', b'6', b'3');
pub const V4L2_PIX_FMT_MPEG1: u32 = v4l2_fourcc(b'M', b'P', b'G', b'1');
pub const V4L2_PIX_FMT_MPEG2: u32 = v4l2_fourcc(b'M', b'P', b'G', b'2');
pub const V4L2_PIX_FMT_MPEG4: u32 = v4l2_fourcc(b'M', b'P', b'G', b'4');
pub const V4L2_PIX_FMT_XVID: u32 = v4l2_fourcc(b'X', b'V', b'I', b'D');
pub const V4L2_PIX_FMT_VC1_ANNEX_G: u32 = v4l2_fourcc(b'V', b'C', b'1', b'G');
pub const V4L2_PIX_FMT_VC1_ANNEX_L: u32 = v4l2_fourcc(b'V', b'C', b'1', b'L');
pub const V4L2_PIX_FMT_VP8: u32 = v4l2_fourcc(b'V', b'P', b'8', b'0');

// Vendor-specific formats
pub const V4L2_PIX_FMT_CPIA1: u32 = v4l2_fourcc(b'C', b'P', b'I', b'A');
pub const V4L2_PIX_FMT_WNVA: u32 = v4l2_fourcc(b'W', b'N', b'V', b'A');
pub const V4L2_PIX_FMT_SN9C10X: u32 = v4l2_fourcc(b'S', b'9', b'1', b'0');
pub const V4L2_PIX_FMT_SN9C20X_I420: u32 = v4l2_fourcc(b'S', b'9', b'2', b'0');
pub const V4L2_PIX_FMT_PWC1: u32 = v4l2_fourcc(b'P', b'W', b'C', b'1');
pub const V4L2_PIX_FMT_PWC2: u32 = v4l2_fourcc(b'P', b'W', b'C', b'2');
pub const V4L2_PIX_FMT_ET61X251: u32 = v4l2_fourcc(b'E', b'6', b'2', b'5');
pub const V4L2_PIX_FMT_SPCA501: u32 = v4l2_fourcc(b'S', b'5', b'0', b'1');
pub const V4L2_PIX_FMT_SPCA505: u32 = v4l2_fourcc(b'S', b'5', b'0', b'5');
pub const V4L2_PIX_FMT_SPCA508: u32 = v4l2_fourcc(b'S', b'5', b'0', b'8');
pub const V4L2_PIX_FMT_SPCA561: u32 = v4l2_fourcc(b'S', b'5', b'6', b'1');
pub const V4L2_PIX_FMT_PAC207: u32 = v4l2_fourcc(b'P', b'2', b'0', b'7');
pub const V4L2_PIX_FMT_MR97310A: u32 = v4l2_fourcc(b'M', b'3', b'1', b'0');
pub const V4L2_PIX_FMT_JL2005BCD: u32 = v4l2_fourcc(b'J', b'L', b'2', b'0');
pub const V4L2_PIX_FMT_SN9C2028: u32 = v4l2_fourcc(b'S', b'O', b'N', b'X');
pub const V4L2_PIX_FMT_SQ905C: u32 = v4l2_fourcc(b'9', b'0', b'5', b'C');
pub const V4L2_PIX_FMT_PJPG: u32 = v4l2_fourcc(b'P', b'J', b'P', b'G');
pub const V4L2_PIX_FMT_OV511: u32 = v4l2_fourcc(b'O', b'5', b'1', b'1');
pub const V4L2_PIX_FMT_OV518: u32 = v4l2_fourcc(b'O', b'5', b'1', b'8');
pub const V4L2_PIX_FMT_STV0680: u32 = v4l2_fourcc(b'S', b'6', b'8', b'0');
pub const V4L2_PIX_FMT_TM6000: u32 = v4l2_fourcc(b'T', b'M', b'6', b'0');
pub const V4L2_PIX_FMT_CIT_YYVYUY: u32 = v4l2_fourcc(b'C', b'I', b'T', b'V');
pub const V4L2_PIX_FMT_KONICA420: u32 = v4l2_fourcc(b'K', b'O', b'N', b'I');
pub const V4L2_PIX_FMT_JPGL: u32 = v4l2_fourcc(b'J', b'P', b'G', b'L');
pub const V4L2_PIX_FMT_SE401: u32 = v4l2_fourcc(b'S', b'4', b'0', b'1');
pub const V4L2_PIX_FMT_S5C_UYVY_JPG: u32 = v4l2_fourcc(b'S', b'5', b'C', b'I');

// SDR formats
pub const V4L2_SDR_FMT_CU8: u32 = v4l2_fourcc(b'C', b'U', b'0', b'8');
pub const V4L2_SDR_FMT_CU16LE: u32 = v4l2_fourcc(b'C', b'U', b'1', b'6');
pub const V4L2_SDR_FMT_CS8: u32 = v4l2_fourcc(b'C', b'S', b'0', b'8');
pub const V4L2_SDR_FMT_CS14LE: u32 = v4l2_fourcc(b'C', b'S', b'1', b'4');
pub const V4L2_SDR_FMT_RU12LE: u32 = v4l2_fourcc(b'R', b'U', b'1', b'2');

pub const V4L2_PIX_FMT_PRIV_MAGIC: u32 = 0xfeed_cafe;
pub const V4L2_PIX_FMT_FLAG_PREMUL_ALPHA: u32 = 0x0000_0001;

// ============================================================================
// Format, Frame Size, Frame Interval Enumeration
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Fmtdesc {
    pub index: u32,
    pub buf_type: u32,
    pub flags: u32,
    pub description: [u8; 32],
    pub pixelformat: u32,
    pub reserved: [u32; 4],
}

impl V4l2Fmtdesc {
    pub fn description_str(&self) -> String {
        c_bytes_to_string(&self.description)
    }
}

pub const V4L2_FMT_FLAG_COMPRESSED: u32 = 0x0001;
pub const V4L2_FMT_FLAG_EMULATED: u32 = 0x0002;

pub const V4L2_FRMSIZE_TYPE_DISCRETE: u32 = 1;
pub const V4L2_FRMSIZE_TYPE_CONTINUOUS: u32 = 2;
pub const V4L2_FRMSIZE_TYPE_STEPWISE: u32 = 3;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2FrmsizeTypes {
    Discrete = V4L2_FRMSIZE_TYPE_DISCRETE,
    Continuous = V4L2_FRMSIZE_TYPE_CONTINUOUS,
    Stepwise = V4L2_FRMSIZE_TYPE_STEPWISE,
}

impl TryFrom<u32> for V4l2FrmsizeTypes {
    type Error = VlcError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            V4L2_FRMSIZE_TYPE_DISCRETE => Ok(Self::Discrete),
            V4L2_FRMSIZE_TYPE_CONTINUOUS => Ok(Self::Continuous),
            V4L2_FRMSIZE_TYPE_STEPWISE => Ok(Self::Stepwise),
            other => Err(VlcError::InvalidArg(format!("unknown v4l2_frmsizetypes: {other}"))),
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2FrmsizeDiscrete {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2FrmsizeStepwise {
    pub min_width: u32,
    pub max_width: u32,
    pub step_width: u32,
    pub min_height: u32,
    pub max_height: u32,
    pub step_height: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum V4l2FrmsizeData {
    Discrete(V4l2FrmsizeDiscrete),
    Stepwise(V4l2FrmsizeStepwise),
}

impl Default for V4l2FrmsizeData {
    fn default() -> Self {
        Self::Discrete(V4l2FrmsizeDiscrete::default())
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Frmsizeenum {
    pub index: u32,
    pub pixel_format: u32,
    pub frmsize_type: u32,
    pub size: V4l2FrmsizeData,
    pub reserved: [u32; 2],
}

pub const V4L2_FRMIVAL_TYPE_DISCRETE: u32 = 1;
pub const V4L2_FRMIVAL_TYPE_CONTINUOUS: u32 = 2;
pub const V4L2_FRMIVAL_TYPE_STEPWISE: u32 = 3;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2FrmivalTypes {
    Discrete = V4L2_FRMIVAL_TYPE_DISCRETE,
    Continuous = V4L2_FRMIVAL_TYPE_CONTINUOUS,
    Stepwise = V4L2_FRMIVAL_TYPE_STEPWISE,
}

impl TryFrom<u32> for V4l2FrmivalTypes {
    type Error = VlcError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            V4L2_FRMIVAL_TYPE_DISCRETE => Ok(Self::Discrete),
            V4L2_FRMIVAL_TYPE_CONTINUOUS => Ok(Self::Continuous),
            V4L2_FRMIVAL_TYPE_STEPWISE => Ok(Self::Stepwise),
            other => Err(VlcError::InvalidArg(format!("unknown v4l2_frmivaltypes: {other}"))),
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2FrmivalStepwise {
    pub min: V4l2Fract,
    pub max: V4l2Fract,
    pub step: V4l2Fract,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum V4l2FrmivalData {
    Discrete(V4l2Fract),
    Stepwise(V4l2FrmivalStepwise),
}

impl Default for V4l2FrmivalData {
    fn default() -> Self {
        Self::Discrete(V4l2Fract::default())
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Frmivalenum {
    pub index: u32,
    pub pixel_format: u32,
    pub width: u32,
    pub height: u32,
    pub frmival_type: u32,
    pub interval: V4l2FrmivalData,
    pub reserved: [u32; 2],
}

// ============================================================================
// Timecode & JPEG Compression
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Timecode {
    pub tc_type: u32,
    pub flags: u32,
    pub frames: u8,
    pub seconds: u8,
    pub minutes: u8,
    pub hours: u8,
    pub userbits: [u8; 4],
}

pub const V4L2_TC_TYPE_24FPS: u32 = 1;
pub const V4L2_TC_TYPE_25FPS: u32 = 2;
pub const V4L2_TC_TYPE_30FPS: u32 = 3;
pub const V4L2_TC_TYPE_50FPS: u32 = 4;
pub const V4L2_TC_TYPE_60FPS: u32 = 5;

pub const V4L2_TC_FLAG_DROPFRAME: u32 = 0x0001;
pub const V4L2_TC_FLAG_COLORFRAME: u32 = 0x0002;
pub const V4L2_TC_USERBITS_FIELD: u32 = 0x000C;
#[allow(non_upper_case_globals)]
pub const V4L2_TC_USERBITS_field: u32 = V4L2_TC_USERBITS_FIELD;
pub const V4L2_TC_USERBITS_USERDEFINED: u32 = 0x0000;
pub const V4L2_TC_USERBITS_8BITCHARS: u32 = 0x0008;

pub const V4L2_JPEG_MARKER_DHT: u32 = 1 << 3;
pub const V4L2_JPEG_MARKER_DQT: u32 = 1 << 4;
pub const V4L2_JPEG_MARKER_DRI: u32 = 1 << 5;
pub const V4L2_JPEG_MARKER_COM: u32 = 1 << 6;
pub const V4L2_JPEG_MARKER_APP: u32 = 1 << 7;

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct V4l2Jpegcompression {
    pub quality: i32,
    pub app_n: i32,
    pub app_len: i32,
    pub app_data: [u8; 60],
    pub com_len: i32,
    pub com_data: [u8; 60],
    pub jpeg_markers: u32,
}

impl Default for V4l2Jpegcompression {
    fn default() -> Self {
        Self {
            quality: 0,
            app_n: 0,
            app_len: 0,
            app_data: [0; 60],
            com_len: 0,
            com_data: [0; 60],
            jpeg_markers: 0,
        }
    }
}

// ============================================================================
// Memory-Mapping Buffers & Planes
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Requestbuffers {
    pub count: u32,
    pub buf_type: u32,
    pub memory: u32,
    pub reserved: [u32; 2],
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum V4l2PlaneMemory {
    MemOffset(u32),
    UserPtr(usize),
    Fd(i32),
}

impl Default for V4l2PlaneMemory {
    fn default() -> Self {
        Self::MemOffset(0)
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Plane {
    pub bytesused: u32,
    pub length: u32,
    pub m: V4l2PlaneMemory,
    pub data_offset: u32,
    pub reserved: [u32; 11],
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum V4l2BufferMemory {
    Offset(u32),
    UserPtr(usize),
    Planes(Vec<V4l2Plane>),
    Fd(i32),
}

impl Default for V4l2BufferMemory {
    fn default() -> Self {
        Self::Offset(0)
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct V4l2Buffer {
    pub index: u32,
    pub buf_type: u32,
    pub bytesused: u32,
    pub flags: u32,
    pub field: u32,
    pub timestamp: V4l2Timeval,
    pub timecode: V4l2Timecode,
    pub sequence: u32,
    pub memory: u32,
    pub m: V4l2BufferMemory,
    pub length: u32,
    pub reserved2: u32,
    pub reserved: u32,
}

pub const V4L2_BUF_FLAG_MAPPED: u32 = 0x0000_0001;
pub const V4L2_BUF_FLAG_QUEUED: u32 = 0x0000_0002;
pub const V4L2_BUF_FLAG_DONE: u32 = 0x0000_0004;
pub const V4L2_BUF_FLAG_KEYFRAME: u32 = 0x0000_0008;
pub const V4L2_BUF_FLAG_PFRAME: u32 = 0x0000_0010;
pub const V4L2_BUF_FLAG_BFRAME: u32 = 0x0000_0020;
pub const V4L2_BUF_FLAG_ERROR: u32 = 0x0000_0040;
pub const V4L2_BUF_FLAG_TIMECODE: u32 = 0x0000_0100;
pub const V4L2_BUF_FLAG_PREPARED: u32 = 0x0000_0400;
pub const V4L2_BUF_FLAG_NO_CACHE_INVALIDATE: u32 = 0x0000_0800;
pub const V4L2_BUF_FLAG_NO_CACHE_CLEAN: u32 = 0x0000_1000;
pub const V4L2_BUF_FLAG_TIMESTAMP_MASK: u32 = 0x0000_e000;
pub const V4L2_BUF_FLAG_TIMESTAMP_UNKNOWN: u32 = 0x0000_0000;
pub const V4L2_BUF_FLAG_TIMESTAMP_MONOTONIC: u32 = 0x0000_2000;
pub const V4L2_BUF_FLAG_TIMESTAMP_COPY: u32 = 0x0000_4000;
pub const V4L2_BUF_FLAG_TSTAMP_SRC_MASK: u32 = 0x0007_0000;
pub const V4L2_BUF_FLAG_TSTAMP_SRC_EOF: u32 = 0x0000_0000;
pub const V4L2_BUF_FLAG_TSTAMP_SRC_SOE: u32 = 0x0001_0000;
pub const V4L2_BUF_FLAG_LAST: u32 = 0x0010_0000;

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Exportbuffer {
    pub buf_type: u32,
    pub index: u32,
    pub plane: u32,
    pub flags: u32,
    pub fd: i32,
    pub reserved: [u32; 11],
}

// ============================================================================
// Overlay Preview
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2FramebufferFmt {
    pub width: u32,
    pub height: u32,
    pub pixelformat: u32,
    pub field: u32,
    pub bytesperline: u32,
    pub sizeimage: u32,
    pub colorspace: u32,
    pub priv_data: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Framebuffer {
    pub capability: u32,
    pub flags: u32,
    pub base: usize,
    pub fmt: V4l2FramebufferFmt,
}

pub const V4L2_FBUF_CAP_EXTERNOVERLAY: u32 = 0x0001;
pub const V4L2_FBUF_CAP_CHROMAKEY: u32 = 0x0002;
pub const V4L2_FBUF_CAP_LIST_CLIPPING: u32 = 0x0004;
pub const V4L2_FBUF_CAP_BITMAP_CLIPPING: u32 = 0x0008;
pub const V4L2_FBUF_CAP_LOCAL_ALPHA: u32 = 0x0010;
pub const V4L2_FBUF_CAP_GLOBAL_ALPHA: u32 = 0x0020;
pub const V4L2_FBUF_CAP_LOCAL_INV_ALPHA: u32 = 0x0040;
pub const V4L2_FBUF_CAP_SRC_CHROMAKEY: u32 = 0x0080;

pub const V4L2_FBUF_FLAG_PRIMARY: u32 = 0x0001;
pub const V4L2_FBUF_FLAG_OVERLAY: u32 = 0x0002;
pub const V4L2_FBUF_FLAG_CHROMAKEY: u32 = 0x0004;
pub const V4L2_FBUF_FLAG_LOCAL_ALPHA: u32 = 0x0008;
pub const V4L2_FBUF_FLAG_GLOBAL_ALPHA: u32 = 0x0010;
pub const V4L2_FBUF_FLAG_LOCAL_INV_ALPHA: u32 = 0x0020;
pub const V4L2_FBUF_FLAG_SRC_CHROMAKEY: u32 = 0x0040;

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct V4l2Clip {
    pub c: V4l2Rect,
    pub next: Option<Box<V4l2Clip>>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct V4l2Window {
    pub w: V4l2Rect,
    pub field: u32,
    pub chromakey: u32,
    pub clips: Vec<V4l2Clip>,
    pub clipcount: u32,
    pub bitmap: Vec<u8>,
    pub global_alpha: u8,
}

// ============================================================================
// Capture / Output Parameters, Cropping, Selection
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Captureparm {
    pub capability: u32,
    pub capturemode: u32,
    pub timeperframe: V4l2Fract,
    pub extendedmode: u32,
    pub readbuffers: u32,
    pub reserved: [u32; 4],
}

pub const V4L2_MODE_HIGHQUALITY: u32 = 0x0001;
pub const V4L2_CAP_TIMEPERFRAME: u32 = 0x1000;

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Outputparm {
    pub capability: u32,
    pub outputmode: u32,
    pub timeperframe: V4l2Fract,
    pub extendedmode: u32,
    pub writebuffers: u32,
    pub reserved: [u32; 4],
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Cropcap {
    pub buf_type: u32,
    pub bounds: V4l2Rect,
    pub defrect: V4l2Rect,
    pub pixelaspect: V4l2Fract,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Crop {
    pub buf_type: u32,
    pub c: V4l2Rect,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Selection {
    pub buf_type: u32,
    pub target: u32,
    pub flags: u32,
    pub r: V4l2Rect,
    pub reserved: [u32; 9],
}

// ============================================================================
// Analog Video Standards
// ============================================================================

pub type V4l2StdId = u64;

pub const V4L2_STD_PAL_B: V4l2StdId = 0x0000_0001;
pub const V4L2_STD_PAL_B1: V4l2StdId = 0x0000_0002;
pub const V4L2_STD_PAL_G: V4l2StdId = 0x0000_0004;
pub const V4L2_STD_PAL_H: V4l2StdId = 0x0000_0008;
pub const V4L2_STD_PAL_I: V4l2StdId = 0x0000_0010;
pub const V4L2_STD_PAL_D: V4l2StdId = 0x0000_0020;
pub const V4L2_STD_PAL_D1: V4l2StdId = 0x0000_0040;
pub const V4L2_STD_PAL_K: V4l2StdId = 0x0000_0080;

pub const V4L2_STD_PAL_M: V4l2StdId = 0x0000_0100;
pub const V4L2_STD_PAL_N: V4l2StdId = 0x0000_0200;
pub const V4L2_STD_PAL_NC: V4l2StdId = 0x0000_0400;
#[allow(non_upper_case_globals)]
pub const V4L2_STD_PAL_Nc: V4l2StdId = V4L2_STD_PAL_NC;
pub const V4L2_STD_PAL_60: V4l2StdId = 0x0000_0800;

pub const V4L2_STD_NTSC_M: V4l2StdId = 0x0000_1000;
pub const V4L2_STD_NTSC_M_JP: V4l2StdId = 0x0000_2000;
pub const V4L2_STD_NTSC_443: V4l2StdId = 0x0000_4000;
pub const V4L2_STD_NTSC_M_KR: V4l2StdId = 0x0000_8000;

pub const V4L2_STD_SECAM_B: V4l2StdId = 0x0001_0000;
pub const V4L2_STD_SECAM_D: V4l2StdId = 0x0002_0000;
pub const V4L2_STD_SECAM_G: V4l2StdId = 0x0004_0000;
pub const V4L2_STD_SECAM_H: V4l2StdId = 0x0008_0000;
pub const V4L2_STD_SECAM_K: V4l2StdId = 0x0010_0000;
pub const V4L2_STD_SECAM_K1: V4l2StdId = 0x0020_0000;
pub const V4L2_STD_SECAM_L: V4l2StdId = 0x0040_0000;
pub const V4L2_STD_SECAM_LC: V4l2StdId = 0x0080_0000;

pub const V4L2_STD_ATSC_8_VSB: V4l2StdId = 0x0100_0000;
pub const V4L2_STD_ATSC_16_VSB: V4l2StdId = 0x0200_0000;

pub const V4L2_STD_NTSC: V4l2StdId =
    V4L2_STD_NTSC_M | V4L2_STD_NTSC_M_JP | V4L2_STD_NTSC_M_KR;
pub const V4L2_STD_SECAM_DK: V4l2StdId =
    V4L2_STD_SECAM_D | V4L2_STD_SECAM_K | V4L2_STD_SECAM_K1;
pub const V4L2_STD_SECAM: V4l2StdId = V4L2_STD_SECAM_B
    | V4L2_STD_SECAM_G
    | V4L2_STD_SECAM_H
    | V4L2_STD_SECAM_DK
    | V4L2_STD_SECAM_L
    | V4L2_STD_SECAM_LC;
pub const V4L2_STD_PAL_BG: V4l2StdId = V4L2_STD_PAL_B | V4L2_STD_PAL_B1 | V4L2_STD_PAL_G;
pub const V4L2_STD_PAL_DK: V4l2StdId = V4L2_STD_PAL_D | V4L2_STD_PAL_D1 | V4L2_STD_PAL_K;
pub const V4L2_STD_PAL: V4l2StdId =
    V4L2_STD_PAL_BG | V4L2_STD_PAL_DK | V4L2_STD_PAL_H | V4L2_STD_PAL_I;
pub const V4L2_STD_B: V4l2StdId = V4L2_STD_PAL_B | V4L2_STD_PAL_B1 | V4L2_STD_SECAM_B;
pub const V4L2_STD_G: V4l2StdId = V4L2_STD_PAL_G | V4L2_STD_SECAM_G;
pub const V4L2_STD_H: V4l2StdId = V4L2_STD_PAL_H | V4L2_STD_SECAM_H;
pub const V4L2_STD_L: V4l2StdId = V4L2_STD_SECAM_L | V4L2_STD_SECAM_LC;
pub const V4L2_STD_GH: V4l2StdId = V4L2_STD_G | V4L2_STD_H;
pub const V4L2_STD_DK: V4l2StdId = V4L2_STD_PAL_DK | V4L2_STD_SECAM_DK;
pub const V4L2_STD_BG: V4l2StdId = V4L2_STD_B | V4L2_STD_G;
pub const V4L2_STD_MN: V4l2StdId =
    V4L2_STD_PAL_M | V4L2_STD_PAL_N | V4L2_STD_PAL_NC | V4L2_STD_NTSC;
pub const V4L2_STD_MTS: V4l2StdId =
    V4L2_STD_NTSC_M | V4L2_STD_PAL_M | V4L2_STD_PAL_N | V4L2_STD_PAL_NC;
pub const V4L2_STD_525_60: V4l2StdId =
    V4L2_STD_PAL_M | V4L2_STD_PAL_60 | V4L2_STD_NTSC | V4L2_STD_NTSC_443;
pub const V4L2_STD_625_50: V4l2StdId =
    V4L2_STD_PAL | V4L2_STD_PAL_N | V4L2_STD_PAL_NC | V4L2_STD_SECAM;
pub const V4L2_STD_ATSC: V4l2StdId = V4L2_STD_ATSC_8_VSB | V4L2_STD_ATSC_16_VSB;
pub const V4L2_STD_UNKNOWN: V4l2StdId = 0;
pub const V4L2_STD_ALL: V4l2StdId = V4L2_STD_525_60 | V4L2_STD_625_50;

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Standard {
    pub index: u32,
    pub id: V4l2StdId,
    pub name: [u8; 24],
    pub frameperiod: V4l2Fract,
    pub framelines: u32,
    pub reserved: [u32; 4],
}

impl V4l2Standard {
    pub fn name_str(&self) -> String {
        c_bytes_to_string(&self.name)
    }
}

// ============================================================================
// DV BT Timings
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2BtTimings {
    pub width: u32,
    pub height: u32,
    pub interlaced: u32,
    pub polarities: u32,
    pub pixelclock: u64,
    pub hfrontporch: u32,
    pub hsync: u32,
    pub hbackporch: u32,
    pub vfrontporch: u32,
    pub vsync: u32,
    pub vbackporch: u32,
    pub il_vfrontporch: u32,
    pub il_vsync: u32,
    pub il_vbackporch: u32,
    pub standards: u32,
    pub flags: u32,
    pub reserved: [u32; 14],
}

pub const V4L2_DV_PROGRESSIVE: u32 = 0;
pub const V4L2_DV_INTERLACED: u32 = 1;

pub const V4L2_DV_VSYNC_POS_POL: u32 = 0x0000_0001;
pub const V4L2_DV_HSYNC_POS_POL: u32 = 0x0000_0002;

pub const V4L2_DV_BT_STD_CEA861: u32 = 1 << 0;
pub const V4L2_DV_BT_STD_DMT: u32 = 1 << 1;
pub const V4L2_DV_BT_STD_CVT: u32 = 1 << 2;
pub const V4L2_DV_BT_STD_GTF: u32 = 1 << 3;

pub const V4L2_DV_FL_REDUCED_BLANKING: u32 = 1 << 0;
pub const V4L2_DV_FL_CAN_REDUCE_FPS: u32 = 1 << 1;
pub const V4L2_DV_FL_REDUCED_FPS: u32 = 1 << 2;
pub const V4L2_DV_FL_HALF_LINE: u32 = 1 << 3;
pub const V4L2_DV_FL_IS_CE_VIDEO: u32 = 1 << 4;

#[inline]
pub const fn v4l2_dv_bt_blanking_width(bt: &V4l2BtTimings) -> u32 {
    bt.hfrontporch + bt.hsync + bt.hbackporch
}

#[inline]
pub const fn v4l2_dv_bt_frame_width(bt: &V4l2BtTimings) -> u32 {
    bt.width + v4l2_dv_bt_blanking_width(bt)
}

#[inline]
pub const fn v4l2_dv_bt_blanking_height(bt: &V4l2BtTimings) -> u32 {
    bt.vfrontporch + bt.vsync + bt.vbackporch + bt.il_vfrontporch + bt.il_vsync + bt.il_vbackporch
}

#[inline]
pub const fn v4l2_dv_bt_frame_height(bt: &V4l2BtTimings) -> u32 {
    bt.height + v4l2_dv_bt_blanking_height(bt)
}

pub const V4L2_DV_BT_656_1120: u32 = 0;

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum V4l2DvTimingsData {
    Bt(V4l2BtTimings),
    Reserved([u32; 32]),
}

impl Default for V4l2DvTimingsData {
    fn default() -> Self {
        Self::Bt(V4l2BtTimings::default())
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2DvTimings {
    pub timing_type: u32,
    pub data: V4l2DvTimingsData,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2EnumDvTimings {
    pub index: u32,
    pub pad: u32,
    pub reserved: [u32; 2],
    pub timings: V4l2DvTimings,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2BtTimingsCap {
    pub min_width: u32,
    pub max_width: u32,
    pub min_height: u32,
    pub max_height: u32,
    pub min_pixelclock: u64,
    pub max_pixelclock: u64,
    pub standards: u32,
    pub capabilities: u32,
    pub reserved: [u32; 16],
}

pub const V4L2_DV_BT_CAP_INTERLACED: u32 = 1 << 0;
pub const V4L2_DV_BT_CAP_PROGRESSIVE: u32 = 1 << 1;
pub const V4L2_DV_BT_CAP_REDUCED_BLANKING: u32 = 1 << 2;
pub const V4L2_DV_BT_CAP_CUSTOM: u32 = 1 << 3;

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum V4l2DvTimingsCapData {
    Bt(V4l2BtTimingsCap),
    RawData([u32; 32]),
}

impl Default for V4l2DvTimingsCapData {
    fn default() -> Self {
        Self::Bt(V4l2BtTimingsCap::default())
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2DvTimingsCap {
    pub timing_type: u32,
    pub pad: u32,
    pub reserved: [u32; 2],
    pub data: V4l2DvTimingsCapData,
}

// ============================================================================
// Video Inputs & Outputs
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Input {
    pub index: u32,
    pub name: [u8; 32],
    pub input_type: u32,
    pub audioset: u32,
    pub tuner: u32,
    pub std: V4l2StdId,
    pub status: u32,
    pub capabilities: u32,
    pub reserved: [u32; 3],
}

impl V4l2Input {
    pub fn name_str(&self) -> String {
        c_bytes_to_string(&self.name)
    }
}

pub const V4L2_INPUT_TYPE_TUNER: u32 = 1;
pub const V4L2_INPUT_TYPE_CAMERA: u32 = 2;

pub const V4L2_IN_ST_NO_POWER: u32 = 0x0000_0001;
pub const V4L2_IN_ST_NO_SIGNAL: u32 = 0x0000_0002;
pub const V4L2_IN_ST_NO_COLOR: u32 = 0x0000_0004;
pub const V4L2_IN_ST_HFLIP: u32 = 0x0000_0010;
pub const V4L2_IN_ST_VFLIP: u32 = 0x0000_0020;
pub const V4L2_IN_ST_NO_H_LOCK: u32 = 0x0000_0100;
pub const V4L2_IN_ST_COLOR_KILL: u32 = 0x0000_0200;
pub const V4L2_IN_ST_NO_SYNC: u32 = 0x0001_0000;
pub const V4L2_IN_ST_NO_EQU: u32 = 0x0002_0000;
pub const V4L2_IN_ST_NO_CARRIER: u32 = 0x0004_0000;
pub const V4L2_IN_ST_MACROVISION: u32 = 0x0100_0000;
pub const V4L2_IN_ST_NO_ACCESS: u32 = 0x0200_0000;
pub const V4L2_IN_ST_VTR: u32 = 0x0400_0000;

pub const V4L2_IN_CAP_DV_TIMINGS: u32 = 0x0000_0002;
pub const V4L2_IN_CAP_CUSTOM_TIMINGS: u32 = V4L2_IN_CAP_DV_TIMINGS;
pub const V4L2_IN_CAP_STD: u32 = 0x0000_0004;
pub const V4L2_IN_CAP_NATIVE_SIZE: u32 = 0x0000_0008;

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Output {
    pub index: u32,
    pub name: [u8; 32],
    pub output_type: u32,
    pub audioset: u32,
    pub modulator: u32,
    pub std: V4l2StdId,
    pub capabilities: u32,
    pub reserved: [u32; 3],
}

impl V4l2Output {
    pub fn name_str(&self) -> String {
        c_bytes_to_string(&self.name)
    }
}

pub const V4L2_OUTPUT_TYPE_MODULATOR: u32 = 1;
pub const V4L2_OUTPUT_TYPE_ANALOG: u32 = 2;
pub const V4L2_OUTPUT_TYPE_ANALOGVGAOVERLAY: u32 = 3;

pub const V4L2_OUT_CAP_DV_TIMINGS: u32 = 0x0000_0002;
pub const V4L2_OUT_CAP_CUSTOM_TIMINGS: u32 = V4L2_OUT_CAP_DV_TIMINGS;
pub const V4L2_OUT_CAP_STD: u32 = 0x0000_0004;
pub const V4L2_OUT_CAP_NATIVE_SIZE: u32 = 0x0000_0008;

// ============================================================================
// Controls & EDID
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Control {
    pub id: u32,
    pub value: i32,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum V4l2ExtControlValue {
    Value(i32),
    Value64(i64),
    String(String),
    U8(Vec<u8>),
    U16(Vec<u16>),
    U32(Vec<u32>),
    Bytes(Vec<u8>),
}

impl Default for V4l2ExtControlValue {
    fn default() -> Self {
        Self::Value(0)
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct V4l2ExtControl {
    pub id: u32,
    pub size: u32,
    pub reserved2: [u32; 1],
    pub value: V4l2ExtControlValue,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct V4l2ExtControls {
    pub which: u32,
    pub count: u32,
    pub error_idx: u32,
    pub reserved: [u32; 2],
    pub controls: Vec<V4l2ExtControl>,
}

pub const V4L2_CTRL_ID_MASK: u32 = 0x0fff_ffff;
pub const V4L2_CTRL_MAX_DIMS: usize = 4;
pub const V4L2_CTRL_WHICH_CUR_VAL: u32 = 0;
pub const V4L2_CTRL_WHICH_DEF_VAL: u32 = 0x0f00_0000;

#[inline]
pub const fn v4l2_ctrl_id2class(id: u32) -> u32 {
    id & 0x0fff_0000
}

#[inline]
pub const fn v4l2_ctrl_id2which(id: u32) -> u32 {
    id & 0x0fff_0000
}

#[inline]
pub const fn v4l2_ctrl_driver_priv(id: u32) -> bool {
    (id & 0xffff) >= 0x1000
}

pub const V4L2_CTRL_TYPE_INTEGER: u32 = 1;
pub const V4L2_CTRL_TYPE_BOOLEAN: u32 = 2;
pub const V4L2_CTRL_TYPE_MENU: u32 = 3;
pub const V4L2_CTRL_TYPE_BUTTON: u32 = 4;
pub const V4L2_CTRL_TYPE_INTEGER64: u32 = 5;
pub const V4L2_CTRL_TYPE_CTRL_CLASS: u32 = 6;
pub const V4L2_CTRL_TYPE_STRING: u32 = 7;
pub const V4L2_CTRL_TYPE_BITMASK: u32 = 8;
pub const V4L2_CTRL_TYPE_INTEGER_MENU: u32 = 9;
pub const V4L2_CTRL_COMPOUND_TYPES: u32 = 0x0100;
pub const V4L2_CTRL_TYPE_U8: u32 = 0x0100;
pub const V4L2_CTRL_TYPE_U16: u32 = 0x0101;
pub const V4L2_CTRL_TYPE_U32: u32 = 0x0102;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2CtrlType {
    Integer = V4L2_CTRL_TYPE_INTEGER,
    Boolean = V4L2_CTRL_TYPE_BOOLEAN,
    Menu = V4L2_CTRL_TYPE_MENU,
    Button = V4L2_CTRL_TYPE_BUTTON,
    Integer64 = V4L2_CTRL_TYPE_INTEGER64,
    CtrlClass = V4L2_CTRL_TYPE_CTRL_CLASS,
    String = V4L2_CTRL_TYPE_STRING,
    Bitmask = V4L2_CTRL_TYPE_BITMASK,
    IntegerMenu = V4L2_CTRL_TYPE_INTEGER_MENU,
    U8 = V4L2_CTRL_TYPE_U8,
    U16 = V4L2_CTRL_TYPE_U16,
    U32 = V4L2_CTRL_TYPE_U32,
}

impl TryFrom<u32> for V4l2CtrlType {
    type Error = VlcError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            V4L2_CTRL_TYPE_INTEGER => Ok(Self::Integer),
            V4L2_CTRL_TYPE_BOOLEAN => Ok(Self::Boolean),
            V4L2_CTRL_TYPE_MENU => Ok(Self::Menu),
            V4L2_CTRL_TYPE_BUTTON => Ok(Self::Button),
            V4L2_CTRL_TYPE_INTEGER64 => Ok(Self::Integer64),
            V4L2_CTRL_TYPE_CTRL_CLASS => Ok(Self::CtrlClass),
            V4L2_CTRL_TYPE_STRING => Ok(Self::String),
            V4L2_CTRL_TYPE_BITMASK => Ok(Self::Bitmask),
            V4L2_CTRL_TYPE_INTEGER_MENU => Ok(Self::IntegerMenu),
            V4L2_CTRL_TYPE_U8 => Ok(Self::U8),
            V4L2_CTRL_TYPE_U16 => Ok(Self::U16),
            V4L2_CTRL_TYPE_U32 => Ok(Self::U32),
            other => Err(VlcError::InvalidArg(format!("unknown v4l2_ctrl_type: {other}"))),
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Queryctrl {
    pub id: u32,
    pub ctrl_type: u32,
    pub name: [u8; 32],
    pub minimum: i32,
    pub maximum: i32,
    pub step: i32,
    pub default_value: i32,
    pub flags: u32,
    pub reserved: [u32; 2],
}

impl V4l2Queryctrl {
    pub fn name_str(&self) -> String {
        c_bytes_to_string(&self.name)
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2QueryExtCtrl {
    pub id: u32,
    pub ctrl_type: u32,
    pub name: [u8; 32],
    pub minimum: i64,
    pub maximum: i64,
    pub step: u64,
    pub default_value: i64,
    pub flags: u32,
    pub elem_size: u32,
    pub elems: u32,
    pub nr_of_dims: u32,
    pub dims: [u32; V4L2_CTRL_MAX_DIMS],
    pub reserved: [u32; 32],
}

impl V4l2QueryExtCtrl {
    pub fn name_str(&self) -> String {
        c_bytes_to_string(&self.name)
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum V4l2QuerymenuItem {
    Name([u8; 32]),
    Value(i64),
}

impl Default for V4l2QuerymenuItem {
    fn default() -> Self {
        Self::Name([0; 32])
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Querymenu {
    pub id: u32,
    pub index: u32,
    pub item: V4l2QuerymenuItem,
    pub reserved: u32,
}

pub const V4L2_CTRL_FLAG_DISABLED: u32 = 0x0001;
pub const V4L2_CTRL_FLAG_GRABBED: u32 = 0x0002;
pub const V4L2_CTRL_FLAG_READ_ONLY: u32 = 0x0004;
pub const V4L2_CTRL_FLAG_UPDATE: u32 = 0x0008;
pub const V4L2_CTRL_FLAG_INACTIVE: u32 = 0x0010;
pub const V4L2_CTRL_FLAG_SLIDER: u32 = 0x0020;
pub const V4L2_CTRL_FLAG_WRITE_ONLY: u32 = 0x0040;
pub const V4L2_CTRL_FLAG_VOLATILE: u32 = 0x0080;
pub const V4L2_CTRL_FLAG_HAS_PAYLOAD: u32 = 0x0100;
pub const V4L2_CTRL_FLAG_EXECUTE_ON_WRITE: u32 = 0x0200;

pub const V4L2_CTRL_FLAG_NEXT_CTRL: u32 = 0x8000_0000;
pub const V4L2_CTRL_FLAG_NEXT_COMPOUND: u32 = 0x4000_0000;

pub const V4L2_CID_MAX_CTRLS: u32 = 1024;
pub const V4L2_CID_PRIVATE_BASE: u32 = 0x0800_0000;

/// EDID payload structure referenced by `VIDIOC_G_EDID` and `VIDIOC_S_EDID`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct V4l2Edid {
    pub pad: u32,
    pub start_block: u32,
    pub blocks: u32,
    pub reserved: [u32; 5],
    pub edid: Vec<u8>,
}

// ============================================================================
// Tuning, Modulators, Frequency Bands, RDS, Audio
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Tuner {
    pub index: u32,
    pub name: [u8; 32],
    pub tuner_type: u32,
    pub capability: u32,
    pub rangelow: u32,
    pub rangehigh: u32,
    pub rxsubchans: u32,
    pub audmode: u32,
    pub signal: i32,
    pub afc: i32,
    pub reserved: [u32; 4],
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Modulator {
    pub index: u32,
    pub name: [u8; 32],
    pub capability: u32,
    pub rangelow: u32,
    pub rangehigh: u32,
    pub txsubchans: u32,
    pub tuner_type: u32,
    pub reserved: [u32; 3],
}

pub const V4L2_TUNER_CAP_LOW: u32 = 0x0001;
pub const V4L2_TUNER_CAP_NORM: u32 = 0x0002;
pub const V4L2_TUNER_CAP_HWSEEK_BOUNDED: u32 = 0x0004;
pub const V4L2_TUNER_CAP_HWSEEK_WRAP: u32 = 0x0008;
pub const V4L2_TUNER_CAP_STEREO: u32 = 0x0010;
pub const V4L2_TUNER_CAP_LANG2: u32 = 0x0020;
pub const V4L2_TUNER_CAP_SAP: u32 = 0x0020;
pub const V4L2_TUNER_CAP_LANG1: u32 = 0x0040;
pub const V4L2_TUNER_CAP_RDS: u32 = 0x0080;
pub const V4L2_TUNER_CAP_RDS_BLOCK_IO: u32 = 0x0100;
pub const V4L2_TUNER_CAP_RDS_CONTROLS: u32 = 0x0200;
pub const V4L2_TUNER_CAP_FREQ_BANDS: u32 = 0x0400;
pub const V4L2_TUNER_CAP_HWSEEK_PROG_LIM: u32 = 0x0800;
pub const V4L2_TUNER_CAP_1HZ: u32 = 0x1000;

pub const V4L2_TUNER_SUB_MONO: u32 = 0x0001;
pub const V4L2_TUNER_SUB_STEREO: u32 = 0x0002;
pub const V4L2_TUNER_SUB_LANG2: u32 = 0x0004;
pub const V4L2_TUNER_SUB_SAP: u32 = 0x0004;
pub const V4L2_TUNER_SUB_LANG1: u32 = 0x0008;
pub const V4L2_TUNER_SUB_RDS: u32 = 0x0010;

pub const V4L2_TUNER_MODE_MONO: u32 = 0x0000;
pub const V4L2_TUNER_MODE_STEREO: u32 = 0x0001;
pub const V4L2_TUNER_MODE_LANG2: u32 = 0x0002;
pub const V4L2_TUNER_MODE_SAP: u32 = 0x0002;
pub const V4L2_TUNER_MODE_LANG1: u32 = 0x0003;
pub const V4L2_TUNER_MODE_LANG1_LANG2: u32 = 0x0004;

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Frequency {
    pub tuner: u32,
    pub tuner_type: u32,
    pub frequency: u32,
    pub reserved: [u32; 8],
}

pub const V4L2_BAND_MODULATION_VSB: u32 = 1 << 1;
pub const V4L2_BAND_MODULATION_FM: u32 = 1 << 2;
pub const V4L2_BAND_MODULATION_AM: u32 = 1 << 3;

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2FrequencyBand {
    pub tuner: u32,
    pub tuner_type: u32,
    pub index: u32,
    pub capability: u32,
    pub rangelow: u32,
    pub rangehigh: u32,
    pub modulation: u32,
    pub reserved: [u32; 9],
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2HwFreqSeek {
    pub tuner: u32,
    pub tuner_type: u32,
    pub seek_upward: u32,
    pub wrap_around: u32,
    pub spacing: u32,
    pub rangelow: u32,
    pub rangehigh: u32,
    pub reserved: [u32; 5],
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2RdsData {
    pub lsb: u8,
    pub msb: u8,
    pub block: u8,
}

pub const V4L2_RDS_BLOCK_MSK: u8 = 0x7;
pub const V4L2_RDS_BLOCK_A: u8 = 0;
pub const V4L2_RDS_BLOCK_B: u8 = 1;
pub const V4L2_RDS_BLOCK_C: u8 = 2;
pub const V4L2_RDS_BLOCK_D: u8 = 3;
pub const V4L2_RDS_BLOCK_C_ALT: u8 = 4;
pub const V4L2_RDS_BLOCK_INVALID: u8 = 7;

pub const V4L2_RDS_BLOCK_CORRECTED: u8 = 0x40;
pub const V4L2_RDS_BLOCK_ERROR: u8 = 0x80;

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Audio {
    pub index: u32,
    pub name: [u8; 32],
    pub capability: u32,
    pub mode: u32,
    pub reserved: [u32; 2],
}

pub const V4L2_AUDCAP_STEREO: u32 = 0x00001;
pub const V4L2_AUDCAP_AVL: u32 = 0x00002;
pub const V4L2_AUDMODE_AVL: u32 = 0x00001;

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Audioout {
    pub index: u32,
    pub name: [u8; 32],
    pub capability: u32,
    pub mode: u32,
    pub reserved: [u32; 2],
}

// ============================================================================
// MPEG Services (Encoder/Decoder Index & Commands)
// ============================================================================

pub const V4L2_ENC_IDX_FRAME_I: u32 = 0;
pub const V4L2_ENC_IDX_FRAME_P: u32 = 1;
pub const V4L2_ENC_IDX_FRAME_B: u32 = 2;
pub const V4L2_ENC_IDX_FRAME_MASK: u32 = 0xf;

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2EncIdxEntry {
    pub offset: u64,
    pub pts: u64,
    pub length: u32,
    pub flags: u32,
    pub reserved: [u32; 2],
}

pub const V4L2_ENC_IDX_ENTRIES: usize = 64;

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct V4l2EncIdx {
    pub entries: u32,
    pub entries_cap: u32,
    pub reserved: [u32; 4],
    pub entry: [V4l2EncIdxEntry; V4L2_ENC_IDX_ENTRIES],
}

impl Default for V4l2EncIdx {
    fn default() -> Self {
        Self {
            entries: 0,
            entries_cap: 0,
            reserved: [0; 4],
            entry: [V4l2EncIdxEntry::default(); V4L2_ENC_IDX_ENTRIES],
        }
    }
}

pub const V4L2_ENC_CMD_START: u32 = 0;
pub const V4L2_ENC_CMD_STOP: u32 = 1;
pub const V4L2_ENC_CMD_PAUSE: u32 = 2;
pub const V4L2_ENC_CMD_RESUME: u32 = 3;
pub const V4L2_ENC_CMD_STOP_AT_GOP_END: u32 = 1 << 0;

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum V4l2EncoderCmdData {
    Raw { data: [u32; 8] },
}

impl Default for V4l2EncoderCmdData {
    fn default() -> Self {
        Self::Raw { data: [0; 8] }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2EncoderCmd {
    pub cmd: u32,
    pub flags: u32,
    pub data: V4l2EncoderCmdData,
}

pub const V4L2_DEC_CMD_START: u32 = 0;
pub const V4L2_DEC_CMD_STOP: u32 = 1;
pub const V4L2_DEC_CMD_PAUSE: u32 = 2;
pub const V4L2_DEC_CMD_RESUME: u32 = 3;

pub const V4L2_DEC_CMD_START_MUTE_AUDIO: u32 = 1 << 0;
pub const V4L2_DEC_CMD_PAUSE_TO_BLACK: u32 = 1 << 0;
pub const V4L2_DEC_CMD_STOP_TO_BLACK: u32 = 1 << 0;
pub const V4L2_DEC_CMD_STOP_IMMEDIATELY: u32 = 1 << 1;

pub const V4L2_DEC_START_FMT_NONE: u32 = 0;
pub const V4L2_DEC_START_FMT_GOP: u32 = 1;

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum V4l2DecoderCmdData {
    Stop { pts: u64 },
    Start { speed: i32, format: u32 },
    Raw { data: [u32; 16] },
}

impl Default for V4l2DecoderCmdData {
    fn default() -> Self {
        Self::Raw { data: [0; 16] }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2DecoderCmd {
    pub cmd: u32,
    pub flags: u32,
    pub data: V4l2DecoderCmdData,
}

// ============================================================================
// Data Services (VBI)
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2VbiFormat {
    pub sampling_rate: u32,
    pub offset: u32,
    pub samples_per_line: u32,
    pub sample_format: u32,
    pub start: [i32; 2],
    pub count: [u32; 2],
    pub flags: u32,
    pub reserved: [u32; 2],
}

pub const V4L2_VBI_UNSYNC: u32 = 1 << 0;
pub const V4L2_VBI_INTERLACED: u32 = 1 << 1;

pub const V4L2_VBI_ITU_525_F1_START: i32 = 1;
pub const V4L2_VBI_ITU_525_F2_START: i32 = 264;
pub const V4L2_VBI_ITU_625_F1_START: i32 = 1;
pub const V4L2_VBI_ITU_625_F2_START: i32 = 314;

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2SlicedVbiFormat {
    pub service_set: u16,
    pub service_lines: [[u16; 24]; 2],
    pub io_size: u32,
    pub reserved: [u32; 2],
}

pub const V4L2_SLICED_TELETEXT_B: u16 = 0x0001;
pub const V4L2_SLICED_VPS: u16 = 0x0400;
pub const V4L2_SLICED_CAPTION_525: u16 = 0x1000;
pub const V4L2_SLICED_WSS_625: u16 = 0x4000;
pub const V4L2_SLICED_VBI_525: u16 = V4L2_SLICED_CAPTION_525;
pub const V4L2_SLICED_VBI_625: u16 =
    V4L2_SLICED_TELETEXT_B | V4L2_SLICED_VPS | V4L2_SLICED_WSS_625;

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2SlicedVbiCap {
    pub service_set: u16,
    pub service_lines: [[u16; 24]; 2],
    pub buf_type: u32,
    pub reserved: [u32; 3],
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct V4l2SlicedVbiData {
    pub id: u32,
    pub field: u32,
    pub line: u32,
    pub reserved: u32,
    pub data: [u8; 48],
}

impl Default for V4l2SlicedVbiData {
    fn default() -> Self {
        Self {
            id: 0,
            field: 0,
            line: 0,
            reserved: 0,
            data: [0; 48],
        }
    }
}

pub const V4L2_MPEG_VBI_IVTV_TELETEXT_B: u8 = 1;
pub const V4L2_MPEG_VBI_IVTV_CAPTION_525: u8 = 4;
pub const V4L2_MPEG_VBI_IVTV_WSS_625: u8 = 5;
pub const V4L2_MPEG_VBI_IVTV_VPS: u8 = 7;

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct V4l2MpegVbiItv0Line {
    pub id: u8,
    pub data: [u8; 42],
}

impl Default for V4l2MpegVbiItv0Line {
    fn default() -> Self {
        Self {
            id: 0,
            data: [0; 42],
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct V4l2MpegVbiItv0 {
    pub linemask: [u32; 2],
    pub line: [V4l2MpegVbiItv0Line; 35],
}

impl Default for V4l2MpegVbiItv0 {
    fn default() -> Self {
        Self {
            linemask: [0; 2],
            line: [V4l2MpegVbiItv0Line::default(); 35],
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct V4l2MpegVbiCapItv0 {
    pub line: [V4l2MpegVbiItv0Line; 36],
}

impl Default for V4l2MpegVbiCapItv0 {
    fn default() -> Self {
        Self {
            line: [V4l2MpegVbiItv0Line::default(); 36],
        }
    }
}

pub const V4L2_MPEG_VBI_IVTV_MAGIC0: &[u8; 4] = b"itv0";
pub const V4L2_MPEG_VBI_IVTV_MAGIC1: &[u8; 4] = b"ITV0";

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum V4l2MpegVbiIvtvPayload {
    Itv0(V4l2MpegVbiItv0),
    CapItv0(V4l2MpegVbiCapItv0),
}

impl Default for V4l2MpegVbiIvtvPayload {
    fn default() -> Self {
        Self::Itv0(V4l2MpegVbiItv0::default())
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2MpegVbiFmtIvtv {
    pub magic: [u8; 4],
    pub payload: V4l2MpegVbiIvtvPayload,
}

// ============================================================================
// Aggregate Structures (Multiplanar, SDR, Format, Streamparm)
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2PlanePixFormat {
    pub sizeimage: u32,
    pub bytesperline: u32,
    pub reserved: [u16; 6],
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2PixFormatMplane {
    pub width: u32,
    pub height: u32,
    pub pixelformat: u32,
    pub field: u32,
    pub colorspace: u32,
    pub plane_fmt: [V4l2PlanePixFormat; VIDEO_MAX_PLANES],
    pub num_planes: u8,
    pub flags: u8,
    pub ycbcr_enc: u8,
    pub quantization: u8,
    pub xfer_func: u8,
    pub reserved: [u8; 7],
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2SdrFormat {
    pub pixelformat: u32,
    pub buffersize: u32,
    pub reserved: [u8; 24],
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum V4l2FormatData {
    Pix(V4l2PixFormat),
    PixMp(V4l2PixFormatMplane),
    Win(V4l2Window),
    Vbi(V4l2VbiFormat),
    Sliced(V4l2SlicedVbiFormat),
    Sdr(V4l2SdrFormat),
    RawData([u8; 200]),
}

impl Default for V4l2FormatData {
    fn default() -> Self {
        Self::Pix(V4l2PixFormat::default())
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct V4l2Format {
    pub buf_type: u32,
    pub fmt: V4l2FormatData,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum V4l2StreamparmData {
    Capture(V4l2Captureparm),
    Output(V4l2Outputparm),
    RawData([u8; 200]),
}

impl Default for V4l2StreamparmData {
    fn default() -> Self {
        Self::Capture(V4l2Captureparm::default())
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Streamparm {
    pub buf_type: u32,
    pub parm: V4l2StreamparmData,
}

// ============================================================================
// Events
// ============================================================================

pub const V4L2_EVENT_ALL: u32 = 0;
pub const V4L2_EVENT_VSYNC: u32 = 1;
pub const V4L2_EVENT_EOS: u32 = 2;
pub const V4L2_EVENT_CTRL: u32 = 3;
pub const V4L2_EVENT_FRAME_SYNC: u32 = 4;
pub const V4L2_EVENT_SOURCE_CHANGE: u32 = 5;
pub const V4L2_EVENT_MOTION_DET: u32 = 6;
pub const V4L2_EVENT_PRIVATE_START: u32 = 0x0800_0000;

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2EventVsync {
    pub field: u8,
}

pub const V4L2_EVENT_CTRL_CH_VALUE: u32 = 1 << 0;
pub const V4L2_EVENT_CTRL_CH_FLAGS: u32 = 1 << 1;
pub const V4L2_EVENT_CTRL_CH_RANGE: u32 = 1 << 2;

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum V4l2EventCtrlValue {
    Value(i32),
    Value64(i64),
}

impl Default for V4l2EventCtrlValue {
    fn default() -> Self {
        Self::Value(0)
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2EventCtrl {
    pub changes: u32,
    pub ctrl_type: u32,
    pub value: V4l2EventCtrlValue,
    pub flags: u32,
    pub minimum: i32,
    pub maximum: i32,
    pub step: i32,
    pub default_value: i32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2EventFrameSync {
    pub frame_sequence: u32,
}

pub const V4L2_EVENT_SRC_CH_RESOLUTION: u32 = 1 << 0;

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2EventSrcChange {
    pub changes: u32,
}

pub const V4L2_EVENT_MD_FL_HAVE_FRAME_SEQ: u32 = 1 << 0;

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2EventMotionDet {
    pub flags: u32,
    pub frame_sequence: u32,
    pub region_mask: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum V4l2EventData {
    Vsync(V4l2EventVsync),
    Ctrl(V4l2EventCtrl),
    FrameSync(V4l2EventFrameSync),
    SrcChange(V4l2EventSrcChange),
    MotionDet(V4l2EventMotionDet),
    Raw([u8; 64]),
}

impl Default for V4l2EventData {
    fn default() -> Self {
        Self::Raw([0; 64])
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Event {
    pub event_type: u32,
    pub u: V4l2EventData,
    pub pending: u32,
    pub sequence: u32,
    pub timestamp: V4l2Timespec,
    pub id: u32,
    pub reserved: [u32; 8],
}

pub const V4L2_EVENT_SUB_FL_SEND_INITIAL: u32 = 1 << 0;
pub const V4L2_EVENT_SUB_FL_ALLOW_FEEDBACK: u32 = 1 << 1;

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2EventSubscription {
    pub event_type: u32,
    pub id: u32,
    pub flags: u32,
    pub reserved: [u32; 5],
}

// ============================================================================
// Advanced Debugging & Create Buffers
// ============================================================================

pub const V4L2_CHIP_MATCH_BRIDGE: u32 = 0;
pub const V4L2_CHIP_MATCH_SUBDEV: u32 = 4;
pub const V4L2_CHIP_MATCH_HOST: u32 = V4L2_CHIP_MATCH_BRIDGE;
pub const V4L2_CHIP_MATCH_I2C_DRIVER: u32 = 1;
pub const V4L2_CHIP_MATCH_I2C_ADDR: u32 = 2;
pub const V4L2_CHIP_MATCH_AC97: u32 = 3;

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum V4l2DbgMatchTarget {
    Addr(u32),
    Name([u8; 32]),
}

impl Default for V4l2DbgMatchTarget {
    fn default() -> Self {
        Self::Addr(0)
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2DbgMatch {
    pub match_type: u32,
    pub target: V4l2DbgMatchTarget,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2DbgRegister {
    pub match_info: V4l2DbgMatch,
    pub size: u32,
    pub reg: u64,
    pub val: u64,
}

pub const V4L2_CHIP_FL_READABLE: u32 = 1 << 0;
pub const V4L2_CHIP_FL_WRITABLE: u32 = 1 << 1;

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2DbgChipInfo {
    pub match_info: V4l2DbgMatch,
    pub name: [u8; 32],
    pub flags: u32,
    pub reserved: [u32; 32],
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct V4l2CreateBuffers {
    pub index: u32,
    pub count: u32,
    pub memory: u32,
    pub format: V4l2Format,
    pub reserved: [u32; 8],
}

// ============================================================================
// IOCTL Encoding & Codes (Linux Generic 64-bit UAPI Layout)
// ============================================================================

const IOC_NRBITS: u32 = 8;
const IOC_TYPEBITS: u32 = 8;
const IOC_SIZEBITS: u32 = 14;

const IOC_NRSHIFT: u32 = 0;
const IOC_TYPESHIFT: u32 = IOC_NRSHIFT + IOC_NRBITS;
const IOC_SIZESHIFT: u32 = IOC_TYPESHIFT + IOC_TYPEBITS;
const IOC_DIRSHIFT: u32 = IOC_SIZESHIFT + IOC_SIZEBITS;

const IOC_NONE: u32 = 0;
const IOC_WRITE: u32 = 1;
const IOC_READ: u32 = 2;

#[inline]
pub const fn v4l2_ioc(dir: u32, ioc_type: u8, nr: u32, size: u32) -> u32 {
    (dir << IOC_DIRSHIFT)
        | ((ioc_type as u32) << IOC_TYPESHIFT)
        | (nr << IOC_NRSHIFT)
        | (size << IOC_SIZESHIFT)
}

#[inline]
pub const fn v4l2_io(ioc_type: u8, nr: u32) -> u32 {
    v4l2_ioc(IOC_NONE, ioc_type, nr, 0)
}

#[inline]
pub const fn v4l2_ior(ioc_type: u8, nr: u32, size: u32) -> u32 {
    v4l2_ioc(IOC_READ, ioc_type, nr, size)
}

#[inline]
pub const fn v4l2_iow(ioc_type: u8, nr: u32, size: u32) -> u32 {
    v4l2_ioc(IOC_WRITE, ioc_type, nr, size)
}

#[inline]
pub const fn v4l2_iowr(ioc_type: u8, nr: u32, size: u32) -> u32 {
    v4l2_ioc(IOC_READ | IOC_WRITE, ioc_type, nr, size)
}

/// Extract the `nr` (command number) from an ioctl request code.
#[inline]
pub const fn v4l2_ioc_nr(req: u32) -> u32 {
    (req >> IOC_NRSHIFT) & ((1 << IOC_NRBITS) - 1)
}

/// Extract the `type` magic byte from an ioctl request code.
#[inline]
pub const fn v4l2_ioc_type(req: u32) -> u8 {
    ((req >> IOC_TYPESHIFT) & ((1 << IOC_TYPEBITS) - 1)) as u8
}

/// Extract the encoded argument payload size from an ioctl request code.
#[inline]
pub const fn v4l2_ioc_size(req: u32) -> u32 {
    (req >> IOC_SIZESHIFT) & ((1 << IOC_SIZEBITS) - 1)
}

// Linux LP64 UAPI C struct sizes for exact ioctl number generation
const C_SIZE_INT: u32 = 4;
const C_SIZE_U32: u32 = 4;
const C_SIZE_STD_ID: u32 = 8;
const C_SIZE_CAPABILITY: u32 = 104;
const C_SIZE_FMTDESC: u32 = 64;
const C_SIZE_FORMAT: u32 = 208;
const C_SIZE_REQUESTBUFFERS: u32 = 20;
const C_SIZE_BUFFER: u32 = 88;
const C_SIZE_FRAMEBUFFER: u32 = 48;
const C_SIZE_EXPORTBUFFER: u32 = 64;
const C_SIZE_STREAMPARM: u32 = 204;
const C_SIZE_STANDARD: u32 = 72;
const C_SIZE_INPUT: u32 = 80;
const C_SIZE_CONTROL: u32 = 8;
const C_SIZE_TUNER: u32 = 84;
const C_SIZE_AUDIO: u32 = 52;
const C_SIZE_QUERYCTRL: u32 = 68;
const C_SIZE_QUERYMENU: u32 = 44;
const C_SIZE_EDID: u32 = 40;
const C_SIZE_OUTPUT: u32 = 72;
const C_SIZE_AUDIOOUT: u32 = 52;
const C_SIZE_MODULATOR: u32 = 68;
const C_SIZE_FREQUENCY: u32 = 44;
const C_SIZE_CROPCAP: u32 = 44;
const C_SIZE_CROP: u32 = 20;
const C_SIZE_JPEGCOMPRESSION: u32 = 140;
const C_SIZE_SLICED_VBI_CAP: u32 = 116;
const C_SIZE_EXT_CONTROLS: u32 = 32;
const C_SIZE_FRMSIZEENUM: u32 = 44;
const C_SIZE_FRMIVALENUM: u32 = 52;
const C_SIZE_ENC_IDX: u32 = 2072;
const C_SIZE_ENCODER_CMD: u32 = 40;
const C_SIZE_DBG_REGISTER: u32 = 56;
const C_SIZE_HW_FREQ_SEEK: u32 = 48;
const C_SIZE_DV_TIMINGS: u32 = 132;
const C_SIZE_EVENT: u32 = 136;
const C_SIZE_EVENT_SUBSCRIPTION: u32 = 32;
const C_SIZE_CREATE_BUFFERS: u32 = 256;
const C_SIZE_SELECTION: u32 = 64;
const C_SIZE_DECODER_CMD: u32 = 72;
const C_SIZE_ENUM_DV_TIMINGS: u32 = 148;
const C_SIZE_DV_TIMINGS_CAP: u32 = 144;
const C_SIZE_FREQUENCY_BAND: u32 = 64;
const C_SIZE_DBG_CHIP_INFO: u32 = 200;
const C_SIZE_QUERY_EXT_CTRL: u32 = 232;

pub const VIDIOC_QUERYCAP: u32 = v4l2_ior(b'V', 0, C_SIZE_CAPABILITY);
pub const VIDIOC_RESERVED: u32 = v4l2_io(b'V', 1);
pub const VIDIOC_ENUM_FMT: u32 = v4l2_iowr(b'V', 2, C_SIZE_FMTDESC);
pub const VIDIOC_G_FMT: u32 = v4l2_iowr(b'V', 4, C_SIZE_FORMAT);
pub const VIDIOC_S_FMT: u32 = v4l2_iowr(b'V', 5, C_SIZE_FORMAT);
pub const VIDIOC_REQBUFS: u32 = v4l2_iowr(b'V', 8, C_SIZE_REQUESTBUFFERS);
pub const VIDIOC_QUERYBUF: u32 = v4l2_iowr(b'V', 9, C_SIZE_BUFFER);
pub const VIDIOC_G_FBUF: u32 = v4l2_ior(b'V', 10, C_SIZE_FRAMEBUFFER);
pub const VIDIOC_S_FBUF: u32 = v4l2_iow(b'V', 11, C_SIZE_FRAMEBUFFER);
pub const VIDIOC_OVERLAY: u32 = v4l2_iow(b'V', 14, C_SIZE_INT);
pub const VIDIOC_QBUF: u32 = v4l2_iowr(b'V', 15, C_SIZE_BUFFER);
pub const VIDIOC_EXPBUF: u32 = v4l2_iowr(b'V', 16, C_SIZE_EXPORTBUFFER);
pub const VIDIOC_DQBUF: u32 = v4l2_iowr(b'V', 17, C_SIZE_BUFFER);
pub const VIDIOC_STREAMON: u32 = v4l2_iow(b'V', 18, C_SIZE_INT);
pub const VIDIOC_STREAMOFF: u32 = v4l2_iow(b'V', 19, C_SIZE_INT);
pub const VIDIOC_G_PARM: u32 = v4l2_iowr(b'V', 21, C_SIZE_STREAMPARM);
pub const VIDIOC_S_PARM: u32 = v4l2_iowr(b'V', 22, C_SIZE_STREAMPARM);
pub const VIDIOC_G_STD: u32 = v4l2_ior(b'V', 23, C_SIZE_STD_ID);
pub const VIDIOC_S_STD: u32 = v4l2_iow(b'V', 24, C_SIZE_STD_ID);
pub const VIDIOC_ENUMSTD: u32 = v4l2_iowr(b'V', 25, C_SIZE_STANDARD);
pub const VIDIOC_ENUMINPUT: u32 = v4l2_iowr(b'V', 26, C_SIZE_INPUT);
pub const VIDIOC_G_CTRL: u32 = v4l2_iowr(b'V', 27, C_SIZE_CONTROL);
pub const VIDIOC_S_CTRL: u32 = v4l2_iowr(b'V', 28, C_SIZE_CONTROL);
pub const VIDIOC_G_TUNER: u32 = v4l2_iowr(b'V', 29, C_SIZE_TUNER);
pub const VIDIOC_S_TUNER: u32 = v4l2_iow(b'V', 30, C_SIZE_TUNER);
pub const VIDIOC_G_AUDIO: u32 = v4l2_ior(b'V', 33, C_SIZE_AUDIO);
pub const VIDIOC_S_AUDIO: u32 = v4l2_iow(b'V', 34, C_SIZE_AUDIO);
pub const VIDIOC_QUERYCTRL: u32 = v4l2_iowr(b'V', 36, C_SIZE_QUERYCTRL);
pub const VIDIOC_QUERYMENU: u32 = v4l2_iowr(b'V', 37, C_SIZE_QUERYMENU);
pub const VIDIOC_G_INPUT: u32 = v4l2_ior(b'V', 38, C_SIZE_INT);
pub const VIDIOC_S_INPUT: u32 = v4l2_iowr(b'V', 39, C_SIZE_INT);
pub const VIDIOC_G_EDID: u32 = v4l2_iowr(b'V', 40, C_SIZE_EDID);
pub const VIDIOC_S_EDID: u32 = v4l2_iowr(b'V', 41, C_SIZE_EDID);
pub const VIDIOC_G_OUTPUT: u32 = v4l2_ior(b'V', 46, C_SIZE_INT);
pub const VIDIOC_S_OUTPUT: u32 = v4l2_iowr(b'V', 47, C_SIZE_INT);
pub const VIDIOC_ENUMOUTPUT: u32 = v4l2_iowr(b'V', 48, C_SIZE_OUTPUT);
pub const VIDIOC_G_AUDOUT: u32 = v4l2_ior(b'V', 49, C_SIZE_AUDIOOUT);
pub const VIDIOC_S_AUDOUT: u32 = v4l2_iow(b'V', 50, C_SIZE_AUDIOOUT);
pub const VIDIOC_G_MODULATOR: u32 = v4l2_iowr(b'V', 54, C_SIZE_MODULATOR);
pub const VIDIOC_S_MODULATOR: u32 = v4l2_iow(b'V', 55, C_SIZE_MODULATOR);
pub const VIDIOC_G_FREQUENCY: u32 = v4l2_iowr(b'V', 56, C_SIZE_FREQUENCY);
pub const VIDIOC_S_FREQUENCY: u32 = v4l2_iow(b'V', 57, C_SIZE_FREQUENCY);
pub const VIDIOC_CROPCAP: u32 = v4l2_iowr(b'V', 58, C_SIZE_CROPCAP);
pub const VIDIOC_G_CROP: u32 = v4l2_iowr(b'V', 59, C_SIZE_CROP);
pub const VIDIOC_S_CROP: u32 = v4l2_iow(b'V', 60, C_SIZE_CROP);
pub const VIDIOC_G_JPEGCOMP: u32 = v4l2_ior(b'V', 61, C_SIZE_JPEGCOMPRESSION);
pub const VIDIOC_S_JPEGCOMP: u32 = v4l2_iow(b'V', 62, C_SIZE_JPEGCOMPRESSION);
pub const VIDIOC_QUERYSTD: u32 = v4l2_ior(b'V', 63, C_SIZE_STD_ID);
pub const VIDIOC_TRY_FMT: u32 = v4l2_iowr(b'V', 64, C_SIZE_FORMAT);
pub const VIDIOC_ENUMAUDIO: u32 = v4l2_iowr(b'V', 65, C_SIZE_AUDIO);
pub const VIDIOC_ENUMAUDOUT: u32 = v4l2_iowr(b'V', 66, C_SIZE_AUDIOOUT);
pub const VIDIOC_G_PRIORITY: u32 = v4l2_ior(b'V', 67, C_SIZE_U32);
pub const VIDIOC_S_PRIORITY: u32 = v4l2_iow(b'V', 68, C_SIZE_U32);
pub const VIDIOC_G_SLICED_VBI_CAP: u32 = v4l2_iowr(b'V', 69, C_SIZE_SLICED_VBI_CAP);
pub const VIDIOC_LOG_STATUS: u32 = v4l2_io(b'V', 70);
pub const VIDIOC_G_EXT_CTRLS: u32 = v4l2_iowr(b'V', 71, C_SIZE_EXT_CONTROLS);
pub const VIDIOC_S_EXT_CTRLS: u32 = v4l2_iowr(b'V', 72, C_SIZE_EXT_CONTROLS);
pub const VIDIOC_TRY_EXT_CTRLS: u32 = v4l2_iowr(b'V', 73, C_SIZE_EXT_CONTROLS);
pub const VIDIOC_ENUM_FRAMESIZES: u32 = v4l2_iowr(b'V', 74, C_SIZE_FRMSIZEENUM);
pub const VIDIOC_ENUM_FRAMEINTERVALS: u32 = v4l2_iowr(b'V', 75, C_SIZE_FRMIVALENUM);
pub const VIDIOC_G_ENC_INDEX: u32 = v4l2_ior(b'V', 76, C_SIZE_ENC_IDX);
pub const VIDIOC_ENCODER_CMD: u32 = v4l2_iowr(b'V', 77, C_SIZE_ENCODER_CMD);
pub const VIDIOC_TRY_ENCODER_CMD: u32 = v4l2_iowr(b'V', 78, C_SIZE_ENCODER_CMD);
pub const VIDIOC_DBG_S_REGISTER: u32 = v4l2_iow(b'V', 79, C_SIZE_DBG_REGISTER);
pub const VIDIOC_DBG_G_REGISTER: u32 = v4l2_iowr(b'V', 80, C_SIZE_DBG_REGISTER);
pub const VIDIOC_S_HW_FREQ_SEEK: u32 = v4l2_iow(b'V', 82, C_SIZE_HW_FREQ_SEEK);
pub const VIDIOC_S_DV_TIMINGS: u32 = v4l2_iowr(b'V', 87, C_SIZE_DV_TIMINGS);
pub const VIDIOC_G_DV_TIMINGS: u32 = v4l2_iowr(b'V', 88, C_SIZE_DV_TIMINGS);
pub const VIDIOC_DQEVENT: u32 = v4l2_ior(b'V', 89, C_SIZE_EVENT);
pub const VIDIOC_SUBSCRIBE_EVENT: u32 = v4l2_iow(b'V', 90, C_SIZE_EVENT_SUBSCRIPTION);
pub const VIDIOC_UNSUBSCRIBE_EVENT: u32 = v4l2_iow(b'V', 91, C_SIZE_EVENT_SUBSCRIPTION);
pub const VIDIOC_CREATE_BUFS: u32 = v4l2_iowr(b'V', 92, C_SIZE_CREATE_BUFFERS);
pub const VIDIOC_PREPARE_BUF: u32 = v4l2_iowr(b'V', 93, C_SIZE_BUFFER);
pub const VIDIOC_G_SELECTION: u32 = v4l2_iowr(b'V', 94, C_SIZE_SELECTION);
pub const VIDIOC_S_SELECTION: u32 = v4l2_iowr(b'V', 95, C_SIZE_SELECTION);
pub const VIDIOC_DECODER_CMD: u32 = v4l2_iowr(b'V', 96, C_SIZE_DECODER_CMD);
pub const VIDIOC_TRY_DECODER_CMD: u32 = v4l2_iowr(b'V', 97, C_SIZE_DECODER_CMD);
pub const VIDIOC_ENUM_DV_TIMINGS: u32 = v4l2_iowr(b'V', 98, C_SIZE_ENUM_DV_TIMINGS);
pub const VIDIOC_QUERY_DV_TIMINGS: u32 = v4l2_ior(b'V', 99, C_SIZE_DV_TIMINGS);
pub const VIDIOC_DV_TIMINGS_CAP: u32 = v4l2_iowr(b'V', 100, C_SIZE_DV_TIMINGS_CAP);
pub const VIDIOC_ENUM_FREQ_BANDS: u32 = v4l2_iowr(b'V', 101, C_SIZE_FREQUENCY_BAND);
pub const VIDIOC_DBG_G_CHIP_INFO: u32 = v4l2_iowr(b'V', 102, C_SIZE_DBG_CHIP_INFO);
pub const VIDIOC_QUERY_EXT_CTRL: u32 = v4l2_iowr(b'V', 103, C_SIZE_QUERY_EXT_CTRL);

pub const BASE_VIDIOC_PRIVATE: u32 = 192;

// ============================================================================
// Internal Helpers & Display Implementations
// ============================================================================

fn c_bytes_to_string(bytes: &[u8]) -> String {
    let len = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..len]).into_owned()
}

impl fmt::Display for V4l2Fract {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.numerator, self.denominator)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fourcc_and_pixel_formats() {
        assert_eq!(V4L2_PIX_FMT_YUYV, u32::from_le_bytes(*b"YUYV"));
        assert_eq!(V4L2_PIX_FMT_MJPEG, u32::from_le_bytes(*b"MJPG"));
        assert_eq!(V4L2_PIX_FMT_H264, u32::from_le_bytes(*b"H264"));
        assert_eq!(
            V4L2_PIX_FMT_Y16_BE,
            u32::from_le_bytes(*b"Y16 ") | (1u32 << 31)
        );
        assert_eq!(v4l2_fourcc_to_vlc(V4L2_PIX_FMT_NV12), VlcFourcc::from_bytes(*b"NV12"));
        assert_eq!(v4l2_fourcc_display(V4L2_PIX_FMT_Y16_BE), "Y16  (BE)");
    }

    #[test]
    fn field_and_buf_type_predicates() {
        assert!(v4l2_field_has_top(V4L2_FIELD_INTERLACED));
        assert!(v4l2_field_has_bottom(V4L2_FIELD_INTERLACED));
        assert!(v4l2_field_has_both(V4L2_FIELD_SEQ_BT));
        assert!(!v4l2_field_has_both(V4L2_FIELD_TOP));
        assert!(v4l2_field_has_t_or_b(V4L2_FIELD_ALTERNATE));

        assert!(v4l2_type_is_multiplanar(V4L2_BUF_TYPE_VIDEO_CAPTURE_MPLANE));
        assert!(!v4l2_type_is_multiplanar(V4L2_BUF_TYPE_VIDEO_CAPTURE));
        assert!(v4l2_type_is_output(V4L2_BUF_TYPE_VIDEO_OUTPUT_MPLANE));
        assert!(!v4l2_type_is_output(V4L2_BUF_TYPE_VIDEO_CAPTURE));
    }

    #[test]
    fn colorspace_and_quantization_mappings() {
        assert_eq!(v4l2_map_colorspace_default(true, false), V4L2_COLORSPACE_SMPTE170M);
        assert_eq!(v4l2_map_colorspace_default(false, true), V4L2_COLORSPACE_REC709);
        assert_eq!(v4l2_map_colorspace_default(false, false), V4L2_COLORSPACE_SRGB);

        assert_eq!(v4l2_map_xfer_func_default(V4L2_COLORSPACE_SRGB), V4L2_XFER_FUNC_SRGB);
        assert_eq!(v4l2_map_xfer_func_default(V4L2_COLORSPACE_RAW), V4L2_XFER_FUNC_NONE);

        assert_eq!(v4l2_map_ycbcr_enc_default(V4L2_COLORSPACE_BT2020), V4L2_YCBCR_ENC_BT2020);
        assert_eq!(v4l2_map_ycbcr_enc_default(V4L2_COLORSPACE_REC709), V4L2_YCBCR_ENC_709);

        assert_eq!(
            v4l2_map_quantization_default(true, V4L2_COLORSPACE_BT2020, V4L2_YCBCR_ENC_BT2020),
            V4L2_QUANTIZATION_LIM_RANGE
        );
        assert_eq!(
            v4l2_map_quantization_default(false, V4L2_COLORSPACE_JPEG, V4L2_YCBCR_ENC_601),
            V4L2_QUANTIZATION_FULL_RANGE
        );
    }

    #[test]
    fn dv_bt_timings_and_ioctl_encoding() {
        let bt = V4l2BtTimings {
            width: 1920,
            height: 1080,
            hfrontporch: 88,
            hsync: 44,
            hbackporch: 148,
            vfrontporch: 4,
            vsync: 5,
            vbackporch: 36,
            ..V4l2BtTimings::default()
        };
        assert_eq!(v4l2_dv_bt_blanking_width(&bt), 280);
        assert_eq!(v4l2_dv_bt_frame_width(&bt), 2200);
        assert_eq!(v4l2_dv_bt_blanking_height(&bt), 45);
        assert_eq!(v4l2_dv_bt_frame_height(&bt), 1125);

        assert_eq!(v4l2_ioc_type(VIDIOC_QUERYCAP), b'V');
        assert_eq!(v4l2_ioc_nr(VIDIOC_QUERYCAP), 0);
        assert_eq!(v4l2_ioc_size(VIDIOC_QUERYCAP), 104);
        assert_eq!(v4l2_ioc_nr(VIDIOC_G_FMT), 4);
        assert_eq!(v4l2_ioc_size(VIDIOC_G_FMT), 208);
        assert_eq!(v4l2_ioc_nr(VIDIOC_QUERY_EXT_CTRL), 103);
        assert_eq!(v4l2_ioc_size(VIDIOC_QUERY_EXT_CTRL), 232);
    }

    #[test]
    fn timeval_timespec_and_enum_conversions() {
        let tv = V4l2Timeval { tv_sec: 2, tv_usec: 500_000 };
        assert_eq!(tv.to_vlc_tick(), 2_500_000);
        assert_eq!(V4l2Timeval::from_vlc_tick(2_500_000), tv);

        let ts = V4l2Timespec { tv_sec: 1, tv_nsec: 250_000_000 };
        assert_eq!(ts.to_vlc_tick(), 1_250_000);
        assert_eq!(V4l2Timespec::from_vlc_tick(1_250_000), ts);

        assert_eq!(V4l2Field::try_from(V4L2_FIELD_INTERLACED_TB), Ok(V4l2Field::InterlacedTb));
        assert!(V4l2Field::try_from(999).is_err());
        assert_eq!(V4l2CtrlType::try_from(V4L2_CTRL_TYPE_U16), Ok(V4l2CtrlType::U16));
        assert!(!v4l2_ctrl_driver_priv(V4L2_CID_PRIVATE_BASE));
        assert!(v4l2_ctrl_driver_priv(V4L2_CID_PRIVATE_BASE | 0x1000));
        assert!(v4l2_ctrl_driver_priv(0x0098_1000));
    }
}
