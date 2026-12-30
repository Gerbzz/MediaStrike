//! Pure-Rust port of `videolan/vlc` `modules/hw/vaapi/filters.h` (VAAPI filters helper for VLC).
//!
//! Upstream provenance:
//! - Source path: `modules/hw/vaapi/filters.h`
//! - Copyright (C) 2017 VLC authors, VideoLAN and VideoLabs
//! - Authors: Thomas Guillem, Petri Hintukainen, Victorien Le Couviour--Tuffet
//! - License: LGPL-2.1-or-later

use crate::prelude::*;

/// Header include guard constant matching `VLC_VAAPI_FILTERS_H`.
pub const VLC_VAAPI_FILTERS_H: bool = true;

/// Destination picture pool size used by VAAPI chroma upload filters (`DEST_PICS_POOL_SZ`).
pub const DEST_PICS_POOL_SZ: usize = 3;

/// VAAPI opaque surface FourCCs (`include/vlc_fourcc.h`).
pub const VLC_CODEC_VAAPI_420: VlcFourcc = VlcFourcc::from_bytes(*b"VAOP");
pub const VLC_CODEC_VAAPI_420_10BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VAO0");
pub const VLC_CODEC_VAAPI_420_12BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VAO2");
pub const VLC_CODEC_VAAPI_422_10BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA20");
pub const VLC_CODEC_VAAPI_422_12BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA22");
pub const VLC_CODEC_VAAPI_444: VlcFourcc = VlcFourcc::from_bytes(*b"VA4P");
pub const VLC_CODEC_VAAPI_444_10BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA40");
pub const VLC_CODEC_VAAPI_444_12BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA42");

/// Software pixel formats supported for VAAPI chroma upload/download.
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_I420_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I0CL");
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
pub const VLC_CODEC_P012: VlcFourcc = VlcFourcc::from_bytes(*b"P012");
pub const VLC_CODEC_Y210: VlcFourcc = VlcFourcc::from_bytes(*b"Y210");
pub const VLC_CODEC_Y212: VlcFourcc = VlcFourcc::from_bytes(*b"Y212");
pub const VLC_CODEC_VUYX: VlcFourcc = VlcFourcc::from_bytes(*b"VUYX");
pub const VLC_CODEC_Y410: VlcFourcc = VlcFourcc::from_bytes(*b"Y410");
pub const VLC_CODEC_Y412: VlcFourcc = VlcFourcc::from_bytes(*b"Y412");

/// Video picture orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VaapiVideoOrientation {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    LeftTop,
    RightTop,
    LeftBottom,
    RightBottom,
}

/// Video format descriptor used to negotiate VAAPI chroma conversion (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VaapiVideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub orientation: VaapiVideoOrientation,
}

impl VaapiVideoFormat {
    /// Creates a new `VaapiVideoFormat` with default top-left orientation.
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            orientation: VaapiVideoOrientation::TopLeft,
        }
    }
}

/// Direction of the VAAPI chroma conversion filter.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VaapiChromaDirection {
    /// Upload software picture into a VAAPI surface.
    Upload,
    /// Download VAAPI surface into a software picture.
    Download,
}

/// Operation kind attached to `VaapiFilter` upon opening (`vlc_filter_operations`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VaapiChromaFilterOps {
    UploadSurface,
    DownloadSurface,
}

/// Private state for an opened VAAPI chroma filter (`filter_sys_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VaapiChromaSys {
    pub direction: VaapiChromaDirection,
    pub pixel_bytes: u8,
    pub pool_size: usize,
    pub has_video_context: bool,
    pub derive_failed: bool,
    pub image_fallback_failed: bool,
}

/// Pure-Rust representation of `filter_t` for VAAPI chroma filter callbacks.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VaapiFilter {
    pub fmt_in: VaapiVideoFormat,
    pub fmt_out: VaapiVideoFormat,
    /// Whether a VAAPI decoder device is available for upload contexts.
    pub has_vaapi_decoder_device: bool,
    pub ops: Option<VaapiChromaFilterOps>,
    pub p_sys: Option<VaapiChromaSys>,
}

/// C-compatible type alias matching `filter_t` in `filters.h`.
pub type filter_t = VaapiFilter;

impl VaapiFilter {
    /// Constructs a filter descriptor ready to be passed to [`vlc_vaapi_OpenChroma`].
    pub fn new(
        fmt_in: VaapiVideoFormat,
        fmt_out: VaapiVideoFormat,
        has_vaapi_decoder_device: bool,
    ) -> Self {
        Self {
            fmt_in,
            fmt_out,
            has_vaapi_decoder_device,
            ops: None,
            p_sys: None,
        }
    }

    /// Returns `true` if the chroma filter currently has an active state.
    pub fn is_open(&self) -> bool {
        self.p_sys.is_some() && self.ops.is_some()
    }
}

/// Callback interface mirroring the declarations in `modules/hw/vaapi/filters.h`.
pub trait VaapiChromaCallbacks {
    fn open_chroma(&self, filter: &mut VaapiFilter) -> VlcResult<()>;
    fn close_chroma(&self, filter: &mut VaapiFilter);
}

/// Default implementation of [`VaapiChromaCallbacks`] delegating to
/// [`vlc_vaapi_OpenChroma`] and [`vlc_vaapi_CloseChroma`].
#[derive(Debug, Copy, Clone, Default)]
pub struct DefaultVaapiChromaFilter;

impl VaapiChromaCallbacks for DefaultVaapiChromaFilter {
    fn open_chroma(&self, filter: &mut VaapiFilter) -> VlcResult<()> {
        vlc_vaapi_OpenChroma(filter)
    }

    fn close_chroma(&self, filter: &mut VaapiFilter) {
        vlc_vaapi_CloseChroma(filter);
    }
}

/// Returns `true` when `chroma` is one of VLC's opaque VAAPI surface formats
/// (`vlc_vaapi_IsChromaOpaque` from `vlc_vaapi.h`).
pub const fn vlc_vaapi_is_chroma_opaque(chroma: VlcFourcc) -> bool {
    let x = chroma.0;
    x == VLC_CODEC_VAAPI_420.0
        || x == VLC_CODEC_VAAPI_420_10BPP.0
        || x == VLC_CODEC_VAAPI_420_12BPP.0
        || x == VLC_CODEC_VAAPI_422_10BPP.0
        || x == VLC_CODEC_VAAPI_422_12BPP.0
        || x == VLC_CODEC_VAAPI_444.0
        || x == VLC_CODEC_VAAPI_444_10BPP.0
        || x == VLC_CODEC_VAAPI_444_12BPP.0
}

/// Validates a `(vaapi_chroma, sw_chroma)` pair and returns the copy cache pixel width in bytes.
fn match_vaapi_sw_pair(vaapi_chroma: VlcFourcc, sw_chroma: VlcFourcc) -> Option<u8> {
    match vaapi_chroma.0 {
        x if x == VLC_CODEC_VAAPI_420.0 => (sw_chroma == VLC_CODEC_I420).then_some(1),
        x if x == VLC_CODEC_VAAPI_420_10BPP.0 => {
            (sw_chroma == VLC_CODEC_P010 || sw_chroma == VLC_CODEC_I420_10L).then_some(2)
        }
        x if x == VLC_CODEC_VAAPI_420_12BPP.0 => {
            (sw_chroma == VLC_CODEC_P012 || sw_chroma == VLC_CODEC_I420_12L).then_some(2)
        }
        x if x == VLC_CODEC_VAAPI_422_10BPP.0 => (sw_chroma == VLC_CODEC_Y210).then_some(4),
        x if x == VLC_CODEC_VAAPI_422_12BPP.0 => (sw_chroma == VLC_CODEC_Y212).then_some(4),
        x if x == VLC_CODEC_VAAPI_444.0 => (sw_chroma == VLC_CODEC_VUYX).then_some(4),
        x if x == VLC_CODEC_VAAPI_444_10BPP.0 => (sw_chroma == VLC_CODEC_Y410).then_some(4),
        x if x == VLC_CODEC_VAAPI_444_12BPP.0 => (sw_chroma == VLC_CODEC_Y412).then_some(8),
        _ => None,
    }
}

/// Validates input/output formats and determines transfer direction and pixel byte stride.
pub fn check_chroma_fmt(
    fmt_in: &VaapiVideoFormat,
    fmt_out: &VaapiVideoFormat,
) -> VlcResult<(VaapiChromaDirection, u8)> {
    if let Some(pixel_bytes) = match_vaapi_sw_pair(fmt_in.chroma, fmt_out.chroma) {
        return Ok((VaapiChromaDirection::Download, pixel_bytes));
    }
    if let Some(pixel_bytes) = match_vaapi_sw_pair(fmt_out.chroma, fmt_in.chroma) {
        return Ok((VaapiChromaDirection::Upload, pixel_bytes));
    }
    Err(VlcError::Unsupported(format!(
        "unsupported VAAPI chroma conversion {} -> {}",
        fmt_in.chroma, fmt_out.chroma
    )))
}

/// Opens a VAAPI chroma upload/download filter (`vlc_vaapi_OpenChroma`).
pub fn vlc_vaapi_OpenChroma(filter: &mut VaapiFilter) -> VlcResult<()> {
    if filter.fmt_in.width == 0 || filter.fmt_in.height == 0 {
        return Err(VlcError::InvalidArg(
            "VAAPI chroma filter requires non-zero video dimensions".to_string(),
        ));
    }
    if filter.fmt_in.height != filter.fmt_out.height
        || filter.fmt_in.width != filter.fmt_out.width
        || filter.fmt_in.orientation != filter.fmt_out.orientation
    {
        return Err(VlcError::Unsupported(
            "input and output video dimensions/orientation must match".to_string(),
        ));
    }

    let (direction, pixel_bytes) = check_chroma_fmt(&filter.fmt_in, &filter.fmt_out)?;

    let (ops, pool_size, has_video_context) = match direction {
        VaapiChromaDirection::Upload => {
            if !filter.has_vaapi_decoder_device {
                return Err(VlcError::NoObj);
            }
            (VaapiChromaFilterOps::UploadSurface, DEST_PICS_POOL_SZ, true)
        }
        VaapiChromaDirection::Download => (VaapiChromaFilterOps::DownloadSurface, 0, false),
    };

    // Guard cache pitch multiplication against overflow on absurd widths.
    let _cache_pitch = filter
        .fmt_in
        .width
        .checked_mul(u32::from(pixel_bytes))
        .ok_or_else(|| VlcError::InvalidArg("line pitch overflow".to_string()))?;

    filter.ops = Some(ops);
    filter.p_sys = Some(VaapiChromaSys {
        direction,
        pixel_bytes,
        pool_size,
        has_video_context,
        derive_failed: false,
        image_fallback_failed: false,
    });

    Ok(())
}

/// Closes a VAAPI chroma filter and releases its internal state (`vlc_vaapi_CloseChroma`).
pub fn vlc_vaapi_CloseChroma(filter: &mut VaapiFilter) {
    filter.p_sys = None;
    filter.ops = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_and_close_download_filter() {
        let fmt_in = VaapiVideoFormat::new(VLC_CODEC_VAAPI_420, 1920, 1080);
        let fmt_out = VaapiVideoFormat::new(VLC_CODEC_I420, 1920, 1080);
        let mut filter = VaapiFilter::new(fmt_in, fmt_out, false);

        vlc_vaapi_OpenChroma(&mut filter).expect("download filter should open");
        assert!(filter.is_open());
        assert_eq!(filter.ops, Some(VaapiChromaFilterOps::DownloadSurface));
        let sys = filter.p_sys.as_ref().expect("sys state initialized");
        assert_eq!(sys.direction, VaapiChromaDirection::Download);
        assert_eq!(sys.pixel_bytes, 1);
        assert_eq!(sys.pool_size, 0);
        assert!(!sys.has_video_context);

        vlc_vaapi_CloseChroma(&mut filter);
        assert!(!filter.is_open());
        vlc_vaapi_CloseChroma(&mut filter);
        assert!(!filter.is_open());
    }

    #[test]
    fn open_upload_filter_requires_decoder_device() {
        let fmt_in = VaapiVideoFormat::new(VLC_CODEC_I420_10L, 1280, 720);
        let fmt_out = VaapiVideoFormat::new(VLC_CODEC_VAAPI_420_10BPP, 1280, 720);

        let mut no_dev = VaapiFilter::new(fmt_in, fmt_out, false);
        assert_eq!(vlc_vaapi_OpenChroma(&mut no_dev), Err(VlcError::NoObj));
        assert!(!no_dev.is_open());

        let mut with_dev = VaapiFilter::new(fmt_in, fmt_out, true);
        DefaultVaapiChromaFilter
            .open_chroma(&mut with_dev)
            .expect("upload filter should open with device");
        assert_eq!(with_dev.ops, Some(VaapiChromaFilterOps::UploadSurface));
        let sys = with_dev.p_sys.as_ref().unwrap();
        assert_eq!(sys.direction, VaapiChromaDirection::Upload);
        assert_eq!(sys.pixel_bytes, 2);
        assert_eq!(sys.pool_size, DEST_PICS_POOL_SZ);
        assert!(sys.has_video_context);
        DefaultVaapiChromaFilter.close_chroma(&mut with_dev);
        assert!(!with_dev.is_open());
    }

    #[test]
    fn rejects_mismatched_dimensions_or_orientation() {
        let fmt_in = VaapiVideoFormat::new(VLC_CODEC_VAAPI_444_12BPP, 1920, 1080);
        let mut fmt_out = VaapiVideoFormat::new(VLC_CODEC_Y412, 1280, 1080);

        let mut dim_mismatch = VaapiFilter::new(fmt_in, fmt_out, false);
        assert!(vlc_vaapi_OpenChroma(&mut dim_mismatch).is_err());

        fmt_out.width = 1920;
        fmt_out.orientation = VaapiVideoOrientation::BottomRight;
        let mut orient_mismatch = VaapiFilter::new(fmt_in, fmt_out, false);
        assert!(vlc_vaapi_OpenChroma(&mut orient_mismatch).is_err());

        let zero_in = VaapiVideoFormat::new(VLC_CODEC_VAAPI_420, 0, 1080);
        let zero_out = VaapiVideoFormat::new(VLC_CODEC_I420, 0, 1080);
        let mut zero_filter = VaapiFilter::new(zero_in, zero_out, false);
        assert!(matches!(
            vlc_vaapi_OpenChroma(&mut zero_filter),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn opaque_check_and_pixel_byte_widths() {
        assert!(vlc_vaapi_is_chroma_opaque(VLC_CODEC_VAAPI_420));
        assert!(vlc_vaapi_is_chroma_opaque(VLC_CODEC_VAAPI_420_10BPP));
        assert!(vlc_vaapi_is_chroma_opaque(VLC_CODEC_VAAPI_420_12BPP));
        assert!(vlc_vaapi_is_chroma_opaque(VLC_CODEC_VAAPI_422_10BPP));
        assert!(vlc_vaapi_is_chroma_opaque(VLC_CODEC_VAAPI_422_12BPP));
        assert!(vlc_vaapi_is_chroma_opaque(VLC_CODEC_VAAPI_444));
        assert!(vlc_vaapi_is_chroma_opaque(VLC_CODEC_VAAPI_444_10BPP));
        assert!(vlc_vaapi_is_chroma_opaque(VLC_CODEC_VAAPI_444_12BPP));
        assert!(!vlc_vaapi_is_chroma_opaque(VLC_CODEC_I420));

        let (_, bytes_444_12) = check_chroma_fmt(
            &VaapiVideoFormat::new(VLC_CODEC_VAAPI_444_12BPP, 640, 480),
            &VaapiVideoFormat::new(VLC_CODEC_Y412, 640, 480),
        )
        .unwrap();
        assert_eq!(bytes_444_12, 8);

        assert!(
            check_chroma_fmt(
                &VaapiVideoFormat::new(VLC_CODEC_VAAPI_420, 640, 480),
                &VaapiVideoFormat::new(VLC_CODEC_P010, 640, 480),
            )
            .is_err()
        );
    }
}
