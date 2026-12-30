//! Pure-Rust port of `videolan/vlc` `modules/hw/d3d11/d3d11_processor.h`
//! (D3D11 VideoProcessor helper interface and state contracts).
//!
//! Upstream provenance:
//! - File: `modules/hw/d3d11/d3d11_processor.h` (Copyright © 2017 VLC authors, VideoLAN and VideoLabs;
//!   Author: Steve Lhomme)
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`),
//!   compatible with `GPL-2.0-or-later` / `LGPL-2.1-or-later`.
//!
//! This module provides a 100% safe, self-contained pure-Rust representation of the
//! `d3d11_processor_t` lifecycle, video processor content description, input view
//! assertion, and associated D3D11 helper declarations.

use std::fmt;

use crate::prelude::*;

/// Known primary DXGI subresource slot index (`KNOWN_DXGI_INDEX` in `d3d11_fmt.h`).
pub const KNOWN_DXGI_INDEX: usize = 0;

/// Win32 `HRESULT` wrapper for D3D11 status codes.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(transparent)]
pub struct HResult(pub i32);

impl HResult {
    /// Operation completed successfully (`S_OK`).
    pub const S_OK: Self = Self(0);
    /// Operation succeeded with false (`S_FALSE`).
    pub const S_FALSE: Self = Self(1);
    /// Unspecified failure (`E_FAIL`).
    pub const E_FAIL: Self = Self(-2_147_467_259_i32); // 0x80004005
    /// Invalid argument (`E_INVALIDARG`).
    pub const E_INVALIDARG: Self = Self(-2_147_024_809_i32); // 0x80070057
    /// No such interface supported (`E_NOINTERFACE`).
    pub const E_NOINTERFACE: Self = Self(-2_147_467_262_i32); // 0x80004002
    /// Not implemented (`E_NOTIMPL`).
    pub const E_NOTIMPL: Self = Self(-2_147_467_263_i32); // 0x80004001

    /// Returns `true` if `SUCCEEDED(hr)` (`self.0 >= 0`).
    #[inline]
    pub const fn succeeded(self) -> bool {
        self.0 >= 0
    }

    /// Returns `true` if `FAILED(hr)` (`self.0 < 0`).
    #[inline]
    pub const fn failed(self) -> bool {
        self.0 < 0
    }
}

impl Default for HResult {
    fn default() -> Self {
        Self::S_OK
    }
}

impl fmt::Display for HResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "0x{:08X}", self.0 as u32)
    }
}

/// C-compatible alias for `HRESULT`.
pub type HRESULT = HResult;

/// D3D11 video frame scan ordering (`D3D11_VIDEO_FRAME_FORMAT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum D3D11VideoFrameFormat {
    #[default]
    Progressive = 0,
    InterlacedTopFieldFirst = 1,
    InterlacedBottomFieldFirst = 2,
}

/// C-compatible alias for `D3D11_VIDEO_FRAME_FORMAT`.
pub type D3D11_VIDEO_FRAME_FORMAT = D3D11VideoFrameFormat;

/// Intended usage hint for a D3D11 video processor (`D3D11_VIDEO_USAGE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum D3D11VideoUsage {
    #[default]
    PlaybackNormal = 0,
    OptimalSpeed = 1,
    OptimalQuality = 2,
}

/// Resource view dimension for a D3D11 video processor input view (`D3D11_VPIV_DIMENSION`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum D3D11VpivDimension {
    Unknown = 0,
    #[default]
    Texture2D = 1,
}

/// Bitmask describing format support reported by a `D3D11VideoProcessorEnumerator`
/// (`D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct D3D11VideoProcessorFormatSupport(pub u32);

impl D3D11VideoProcessorFormatSupport {
    pub const NONE: Self = Self(0);
    pub const INPUT: Self = Self(0x0000_0001);
    pub const OUTPUT: Self = Self(0x0000_0002);
    pub const INPUT_OUTPUT: Self = Self(Self::INPUT.0 | Self::OUTPUT.0);

    #[inline]
    pub const fn supports_input(self) -> bool {
        (self.0 & Self::INPUT.0) != 0
    }

    #[inline]
    pub const fn supports_output(self) -> bool {
        (self.0 & Self::OUTPUT.0) != 0
    }

    #[inline]
    pub const fn label(self) -> Option<&'static str> {
        match (self.supports_input(), self.supports_output()) {
            (true, true) => Some("input/output"),
            (true, false) => Some("input"),
            (false, true) => Some("output"),
            (false, false) => None,
        }
    }
}

/// Video stream format descriptor mirroring the fields of VLC's `video_format_t`
/// consumed by `D3D11_CreateProcessor`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub frame_rate: VlcRational,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            frame_rate: VlcRational::default(),
        }
    }
}

impl VideoFormat {
    /// Creates a new `VideoFormat` with the given dimensions, chroma, and frame rate.
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32, frame_rate: VlcRational) -> Self {
        Self {
            chroma,
            width,
            height,
            frame_rate,
        }
    }

    /// Normalizes the frame rate to `{ num: 0, den: 0 }` when the denominator is zero,
    /// matching `fmt->i_frame_rate_base ? fmt->i_frame_rate : 0`.
    #[inline]
    pub const fn normalized_frame_rate(&self) -> VlcRational {
        if self.frame_rate.den == 0 {
            VlcRational::new(0, 0)
        } else {
            self.frame_rate
        }
    }
}

/// C-compatible alias for `video_format_t`.
pub type video_format_t = VideoFormat;

/// Description of a video stream processed by `ID3D11VideoProcessor`
/// (`D3D11_VIDEO_PROCESSOR_CONTENT_DESC`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct D3D11VideoProcessorContentDesc {
    pub input_frame_format: D3D11VideoFrameFormat,
    pub input_frame_rate: VlcRational,
    pub input_width: u32,
    pub input_height: u32,
    pub output_frame_rate: VlcRational,
    pub output_width: u32,
    pub output_height: u32,
    pub usage: D3D11VideoUsage,
}

impl D3D11VideoProcessorContentDesc {
    /// Constructs a `D3D11VideoProcessorContentDesc` from input/output `VideoFormat`s
    /// and source field ordering, defaulting `usage` to `PlaybackNormal`.
    pub const fn from_formats(
        src_fields: D3D11VideoFrameFormat,
        fmt_in: &VideoFormat,
        fmt_out: &VideoFormat,
    ) -> Self {
        Self {
            input_frame_format: src_fields,
            input_frame_rate: fmt_in.normalized_frame_rate(),
            input_width: fmt_in.width,
            input_height: fmt_in.height,
            output_frame_rate: fmt_out.normalized_frame_rate(),
            output_width: fmt_out.width,
            output_height: fmt_out.height,
            usage: D3D11VideoUsage::PlaybackNormal,
        }
    }
}

/// Descriptor for creating a `D3D11VideoProcessorInputView`
/// (`D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3D11VideoProcessorInputViewDesc {
    pub fourcc: u32,
    pub view_dimension: D3D11VpivDimension,
    pub mip_slice: u32,
    pub array_slice: u32,
}

/// Log severity level recorded on `VlcObject` during processor operations.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Error,
}

/// Lightweight diagnostic sink mirroring `vlc_object_t *` passed to
/// `D3D11_CreateProcessor` and `D3D11_Assert_ProcessorInput`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcObject {
    pub name: String,
    pub logs: Vec<(LogLevel, String)>,
}

impl VlcObject {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            logs: Vec::new(),
        }
    }

    pub fn msg_dbg(&mut self, msg: impl Into<String>) {
        self.logs.push((LogLevel::Debug, msg.into()));
    }

    pub fn msg_err(&mut self, msg: impl Into<String>) {
        self.logs.push((LogLevel::Error, msg.into()));
    }
}

/// C-compatible alias for `vlc_object_t`.
pub type vlc_object_t = VlcObject;

/// Pure-Rust handle representing `ID3D11VideoDevice`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3D11VideoDevice {
    pub enumerator_supported: bool,
    pub input_view_supported: bool,
}

impl Default for D3D11VideoDevice {
    fn default() -> Self {
        Self {
            enumerator_supported: true,
            input_view_supported: true,
        }
    }
}

/// Pure-Rust handle representing `ID3D11VideoContext`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct D3D11VideoContext {
    pub active: bool,
}

/// Pure-Rust handle representing `ID3D11VideoProcessorEnumerator`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3D11VideoProcessorEnumerator {
    pub content_desc: D3D11VideoProcessorContentDesc,
    pub format_support: Vec<(u32, D3D11VideoProcessorFormatSupport)>,
}

impl D3D11VideoProcessorEnumerator {
    /// Queries format support flags for a DXGI format index (`0..188` in upstream VLC).
    pub fn check_video_processor_format(
        &self,
        dxgi_format: u32,
    ) -> Option<D3D11VideoProcessorFormatSupport> {
        self.format_support
            .iter()
            .find(|(fmt, _)| *fmt == dxgi_format)
            .map(|(_, flags)| *flags)
    }
}

/// Pure-Rust handle representing `ID3D11VideoProcessor`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3D11VideoProcessor {
    pub rate_conversion_caps_index: u32,
    pub content_desc: D3D11VideoProcessorContentDesc,
}

/// Pure-Rust handle representing `ID3D11VideoProcessorInputView`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3D11VideoProcessorInputView {
    pub desc: D3D11VideoProcessorInputViewDesc,
    pub resource_id: u64,
}

/// Pure-Rust representation of `d3d11_device_t` from `d3d11_fmt.h` with the
/// capabilities queried by `D3D11_CreateProcessor`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3D11Device {
    pub has_video_device: bool,
    pub has_video_context: bool,
    pub supports_processor_enumerator: bool,
    pub supports_input_view: bool,
    pub supported_formats: Vec<(u32, D3D11VideoProcessorFormatSupport)>,
}

impl Default for D3D11Device {
    fn default() -> Self {
        Self {
            has_video_device: true,
            has_video_context: true,
            supports_processor_enumerator: true,
            supports_input_view: true,
            supported_formats: Vec::new(),
        }
    }
}

/// C-compatible alias for `d3d11_device_t`.
pub type d3d11_device_t = D3D11Device;

/// Pure-Rust representation of `picture_sys_d3d11_t` used by
/// `D3D11_Assert_ProcessorInput`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PictureSysD3D11 {
    /// Resource identifiers per DXGI plane (`resource[KNOWN_DXGI_INDEX]`).
    pub resource: [Option<u64>; 4],
    /// Texture array slice index (`slice_index`).
    pub slice_index: u32,
    /// Texture array length (for bounds validation; `0` means unspecified/1 slice).
    pub array_size: u32,
    /// Cached video processor input view (`processorInput`).
    pub processor_input: Option<D3D11VideoProcessorInputView>,
}

impl Default for PictureSysD3D11 {
    fn default() -> Self {
        Self {
            resource: [None; 4],
            slice_index: 0,
            array_size: 1,
            processor_input: None,
        }
    }
}

impl PictureSysD3D11 {
    /// Creates a `PictureSysD3D11` backed by a primary texture resource ID and slice index.
    pub fn with_texture(resource_id: u64, slice_index: u32, array_size: u32) -> Self {
        let mut sys = Self {
            resource: [None; 4],
            slice_index,
            array_size,
            processor_input: None,
        };
        sys.resource[KNOWN_DXGI_INDEX] = Some(resource_id);
        sys
    }
}

/// C-compatible alias for `picture_sys_d3d11_t`.
pub type picture_sys_d3d11_t = PictureSysD3D11;

/// D3D11 VideoProcessor state bundle (`d3d11_processor_t`).
///
/// Mirrors the four COM interface fields declared in `modules/hw/d3d11/d3d11_processor.h`:
/// - `d3dviddev` (`ID3D11VideoDevice *`)
/// - `d3dvidctx` (`ID3D11VideoContext *`)
/// - `proc_enumerator` (`ID3D11VideoProcessorEnumerator *`)
/// - `video_processor` (`ID3D11VideoProcessor *`)
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct D3D11Processor {
    pub d3dviddev: Option<D3D11VideoDevice>,
    pub d3dvidctx: Option<D3D11VideoContext>,
    pub proc_enumerator: Option<D3D11VideoProcessorEnumerator>,
    pub video_processor: Option<D3D11VideoProcessor>,
}

/// C-compatible alias for `d3d11_processor_t`.
pub type d3d11_processor_t = D3D11Processor;

impl D3D11Processor {
    /// Creates and initializes a `D3D11Processor` from a `D3D11Device` and
    /// input/output `VideoFormat` descriptors.
    pub fn create(
        obj: &mut VlcObject,
        d3d_dev: &D3D11Device,
        src_fields: D3D11VideoFrameFormat,
        fmt_in: &VideoFormat,
        fmt_out: &VideoFormat,
    ) -> VlcResult<Self> {
        let mut proc_state = Self::default();
        D3D11_CreateProcessor(obj, d3d_dev, src_fields, fmt_in, fmt_out, &mut proc_state)?;
        Ok(proc_state)
    }

    /// Releases all acquired D3D11 video processor handles in the exact upstream
    /// teardown order (`videoProcessor`, `procEnumerator`, `d3dviddev`, `d3dvidctx`).
    pub fn release(&mut self) {
        D3D11_ReleaseProcessor(self);
    }

    /// Returns `true` if `d3dviddev`, `d3dvidctx`, and `proc_enumerator` are initialized.
    #[inline]
    pub const fn is_ready(&self) -> bool {
        self.d3dviddev.is_some() && self.d3dvidctx.is_some() && self.proc_enumerator.is_some()
    }

    /// Ensures `p_sys.processor_input` is populated for `p_sys.slice_index`.
    pub fn assert_processor_input(
        &self,
        obj: &mut VlcObject,
        p_sys: &mut PictureSysD3D11,
    ) -> HResult {
        D3D11_Assert_ProcessorInput(obj, self, p_sys)
    }
}

/// Initializes `out` with D3D11 video device, video context, and video processor
/// enumerator interfaces for `fmt_in -> fmt_out` (`D3D11_CreateProcessor`).
///
/// On any failure, `D3D11_ReleaseProcessor(out)` is invoked so no partial
/// handles remain, and `Err(VlcError::Unsupported(_))` is returned (mirroring
/// `VLC_ENOTSUP` in upstream VLC).
pub fn D3D11_CreateProcessor(
    obj: &mut VlcObject,
    d3d_dev: &D3D11Device,
    src_fields: D3D11VideoFrameFormat,
    fmt_in: &VideoFormat,
    fmt_out: &VideoFormat,
    out: &mut D3D11Processor,
) -> VlcResult<()> {
    *out = D3D11Processor::default();

    if !d3d_dev.has_video_device {
        let hr = HResult::E_NOINTERFACE;
        obj.msg_err(format!(
            "Could not Query ID3D11VideoDevice Interface. (hr={hr})"
        ));
        D3D11_ReleaseProcessor(out);
        return Err(VlcError::Unsupported(
            "ID3D11VideoDevice interface unavailable".to_owned(),
        ));
    }
    out.d3dviddev = Some(D3D11VideoDevice {
        enumerator_supported: d3d_dev.supports_processor_enumerator,
        input_view_supported: d3d_dev.supports_input_view,
    });

    if !d3d_dev.has_video_context {
        let hr = HResult::E_NOINTERFACE;
        obj.msg_err(format!(
            "Could not Query ID3D11VideoContext Interface. (hr={hr})"
        ));
        D3D11_ReleaseProcessor(out);
        return Err(VlcError::Unsupported(
            "ID3D11VideoContext interface unavailable".to_owned(),
        ));
    }
    out.d3dvidctx = Some(D3D11VideoContext { active: true });

    if fmt_in.width == 0 || fmt_in.height == 0 || fmt_out.width == 0 || fmt_out.height == 0 {
        obj.msg_dbg("Invalid zero video dimensions for D3D11 video processor.");
        D3D11_ReleaseProcessor(out);
        return Err(VlcError::Unsupported(
            "video processor requires non-zero input and output dimensions".to_owned(),
        ));
    }

    let processor_desc = D3D11VideoProcessorContentDesc::from_formats(src_fields, fmt_in, fmt_out);

    if !d3d_dev.supports_processor_enumerator {
        obj.msg_dbg("Can't get a video processor for the video.");
        D3D11_ReleaseProcessor(out);
        return Err(VlcError::Unsupported(
            "CreateVideoProcessorEnumerator failed".to_owned(),
        ));
    }

    let enumerator = D3D11VideoProcessorEnumerator {
        content_desc: processor_desc,
        format_support: d3d_dev.supported_formats.clone(),
    };

    for &(format, flags) in &enumerator.format_support {
        if let Some(support) = flags.label() {
            obj.msg_dbg(format!(
                "processor format ({format}) is supported for {support}"
            ));
        }
    }

    out.proc_enumerator = Some(enumerator);
    Ok(())
}

/// Releases all interfaces held in `out` and resets its fields to `None`
/// (`D3D11_ReleaseProcessor`).
pub fn D3D11_ReleaseProcessor(out: &mut D3D11Processor) {
    out.video_processor = None;
    out.proc_enumerator = None;
    out.d3dviddev = None;
    out.d3dvidctx = None;
}

/// Lazily creates `p_sys.processor_input` for `p_sys.slice_index` when absent
/// (`D3D11_Assert_ProcessorInput`).
pub fn D3D11_Assert_ProcessorInput(
    obj: &mut VlcObject,
    d3d_proc: &D3D11Processor,
    p_sys: &mut PictureSysD3D11,
) -> HResult {
    if p_sys.processor_input.is_some() {
        return HResult::S_OK;
    }

    let (Some(vid_dev), Some(_enumerator)) = (&d3d_proc.d3dviddev, &d3d_proc.proc_enumerator)
    else {
        let hr = HResult::E_INVALIDARG;
        obj.msg_dbg(format!(
            "Failed to create processor input for slice {}. (hr={hr})",
            p_sys.slice_index
        ));
        return hr;
    };

    let Some(resource_id) = p_sys.resource[KNOWN_DXGI_INDEX] else {
        let hr = HResult::E_INVALIDARG;
        obj.msg_dbg(format!(
            "Failed to create processor input for slice {}. (hr={hr})",
            p_sys.slice_index
        ));
        return hr;
    };

    if p_sys.array_size > 0 && p_sys.slice_index >= p_sys.array_size {
        let hr = HResult::E_INVALIDARG;
        obj.msg_dbg(format!(
            "Failed to create processor input for slice {}. (hr={hr})",
            p_sys.slice_index
        ));
        return hr;
    }

    if !vid_dev.input_view_supported {
        let hr = HResult::E_FAIL;
        obj.msg_dbg(format!(
            "Failed to create processor input for slice {}. (hr={hr})",
            p_sys.slice_index
        ));
        return hr;
    }

    let in_desc = D3D11VideoProcessorInputViewDesc {
        fourcc: 0,
        view_dimension: D3D11VpivDimension::Texture2D,
        mip_slice: 0,
        array_slice: p_sys.slice_index,
    };

    p_sys.processor_input = Some(D3D11VideoProcessorInputView {
        desc: in_desc,
        resource_id,
    });

    HResult::S_OK
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_and_release_processor_lifecycle() {
        let mut obj = VlcObject::new("d3d11-test");
        let dev = D3D11Device {
            supported_formats: vec![(87, D3D11VideoProcessorFormatSupport::INPUT_OUTPUT)],
            ..D3D11Device::default()
        };
        let fmt_in = VideoFormat::new(
            VlcFourcc::from_bytes(*b"NV12"),
            1920,
            1080,
            VlcRational::new(60_000, 1001),
        );
        let fmt_out = VideoFormat::new(
            VlcFourcc::from_bytes(*b"RGBA"),
            1280,
            720,
            VlcRational::new(0, 0),
        );

        let mut proc_state = D3D11Processor::default();
        let res = D3D11_CreateProcessor(
            &mut obj,
            &dev,
            D3D11VideoFrameFormat::InterlacedTopFieldFirst,
            &fmt_in,
            &fmt_out,
            &mut proc_state,
        );
        assert!(res.is_ok());
        assert!(proc_state.is_ready());
        assert!(proc_state.video_processor.is_none());

        let enum_ref = proc_state.proc_enumerator.as_ref().unwrap();
        assert_eq!(
            enum_ref.content_desc.input_frame_format,
            D3D11VideoFrameFormat::InterlacedTopFieldFirst
        );
        assert_eq!(
            enum_ref.content_desc.input_frame_rate,
            VlcRational::new(60_000, 1001)
        );
        assert_eq!(
            enum_ref.content_desc.output_frame_rate,
            VlcRational::new(0, 0)
        );
        assert_eq!(
            enum_ref.content_desc.usage,
            D3D11VideoUsage::PlaybackNormal
        );
        assert_eq!(
            enum_ref.check_video_processor_format(87),
            Some(D3D11VideoProcessorFormatSupport::INPUT_OUTPUT)
        );

        D3D11_ReleaseProcessor(&mut proc_state);
        assert_eq!(proc_state, D3D11Processor::default());
        assert!(!proc_state.is_ready());
    }

    #[test]
    fn create_processor_cleans_up_on_missing_interfaces() {
        let mut obj = VlcObject::new("d3d11-err");
        let dev = D3D11Device {
            has_video_context: false,
            ..D3D11Device::default()
        };
        let fmt = VideoFormat::new(
            VlcFourcc::from_bytes(*b"NV12"),
            1920,
            1080,
            VlcRational::new(30, 1),
        );

        let mut proc_state = D3D11Processor::default();
        let err = D3D11_CreateProcessor(
            &mut obj,
            &dev,
            D3D11VideoFrameFormat::Progressive,
            &fmt,
            &fmt,
            &mut proc_state,
        )
        .unwrap_err();

        assert!(matches!(err, VlcError::Unsupported(_)));
        // Verify partial d3dviddev handle was released on error.
        assert_eq!(proc_state, D3D11Processor::default());
        assert_eq!(obj.logs.len(), 1);
        assert_eq!(obj.logs[0].0, LogLevel::Error);
    }

    #[test]
    fn assert_processor_input_is_idempotent_and_validates_slice() {
        let mut obj = VlcObject::new("d3d11-input");
        let dev = D3D11Device::default();
        let fmt = VideoFormat::new(
            VlcFourcc::from_bytes(*b"NV12"),
            640,
            480,
            VlcRational::new(24, 1),
        );
        let proc_state = D3D11Processor::create(
            &mut obj,
            &dev,
            D3D11VideoFrameFormat::Progressive,
            &fmt,
            &fmt,
        )
        .unwrap();

        let mut pic = PictureSysD3D11::with_texture(42, 3, 8);
        let hr1 = D3D11_Assert_ProcessorInput(&mut obj, &proc_state, &mut pic);
        assert_eq!(hr1, HResult::S_OK);
        assert!(hr1.succeeded());
        let view = pic.processor_input.clone().unwrap();
        assert_eq!(view.resource_id, 42);
        assert_eq!(view.desc.view_dimension, D3D11VpivDimension::Texture2D);
        assert_eq!(view.desc.array_slice, 3);

        // Second call must return S_OK immediately without replacing cached view.
        pic.resource[KNOWN_DXGI_INDEX] = None;
        let hr2 = D3D11_Assert_ProcessorInput(&mut obj, &proc_state, &mut pic);
        assert_eq!(hr2, HResult::S_OK);
        assert_eq!(pic.processor_input.as_ref().unwrap().resource_id, 42);

        // Out-of-bounds slice fails cleanly when no input view is cached.
        let mut bad_pic = PictureSysD3D11::with_texture(99, 8, 8);
        let hr_bad = D3D11_Assert_ProcessorInput(&mut obj, &proc_state, &mut bad_pic);
        assert!(hr_bad.failed());
        assert_eq!(hr_bad, HResult::E_INVALIDARG);
        assert!(bad_pic.processor_input.is_none());
    }
}
