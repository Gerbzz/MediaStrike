//! Pure-Rust port of `videolan/vlc` `modules/hw/d3d11/d3d11_processor.c`
//! (D3D11 VideoProcessor helper).
//!
//! Upstream provenance:
//! - Source: `modules/hw/d3d11/d3d11_processor.c` (and `d3d11_processor.h`)
//! - Copyright © 2017 VLC authors, VideoLAN and VideoLabs
//! - Authors: Steve Lhomme <robux4@gmail.com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::sync::Arc;

use crate::prelude::*;

/// Index to use for texture/resource entries with a known DXGI format (`KNOWN_DXGI_INDEX`).
pub const KNOWN_DXGI_INDEX: usize = 0;

/// Maximum number of shader views stored per D3D11 picture (`DXGI_MAX_SHADER_VIEW`).
pub const DXGI_MAX_SHADER_VIEW: usize = 4;

/// Number of DXGI formats probed in `log_processor_support` (`0..188`).
pub const DXGI_FORMAT_PROBE_COUNT: u32 = 188;

/// `D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_INPUT` bitflag.
pub const D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_INPUT: u32 = 0x1;

/// `D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_OUTPUT` bitflag.
pub const D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_OUTPUT: u32 = 0x2;

/// `S_OK` HRESULT value.
pub const S_OK: i32 = 0;

/// `E_NOINTERFACE` HRESULT value (`0x80004002`).
pub const E_NOINTERFACE: i32 = -2147467262_i32;

/// `E_FAIL` HRESULT value (`0x80004005`).
pub const E_FAIL: i32 = -2147467259_i32;

/// `E_INVALIDARG` HRESULT value (`0x80070057`).
pub const E_INVALIDARG: i32 = -2147024809_i32;

/// Returns `true` when an `HRESULT` represents failure (negative value).
#[inline]
pub const fn hresult_failed(hr: i32) -> bool {
    hr < 0
}

/// D3D11 video frame field order (`D3D11_VIDEO_FRAME_FORMAT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum D3d11VideoFrameFormat {
    #[default]
    Progressive = 0,
    InterlacedTopFieldFirst = 1,
    InterlacedBottomFieldFirst = 2,
}

/// D3D11 video processor usage hint (`D3D11_VIDEO_USAGE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum D3d11VideoUsage {
    #[default]
    PlaybackNormal = 0,
    OptimalSpeed = 1,
    OptimalQuality = 2,
}

/// DXGI rational rate (`DXGI_RATIONAL`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DxgiRational {
    pub numerator: u32,
    pub denominator: u32,
}

/// Content description for enumerating a video processor (`D3D11_VIDEO_PROCESSOR_CONTENT_DESC`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct D3d11VideoProcessorContentDesc {
    pub input_frame_format: D3d11VideoFrameFormat,
    pub input_frame_rate: DxgiRational,
    pub input_width: u32,
    pub input_height: u32,
    pub output_frame_rate: DxgiRational,
    pub output_width: u32,
    pub output_height: u32,
    pub usage: D3d11VideoUsage,
}

/// Input view resource dimension (`D3D11_VPIV_DIMENSION`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum D3d11VpivDimension {
    #[default]
    Unknown = 0,
    Texture2D = 1,
}

/// Texture2D slice addressing for processor input views (`D3D11_TEX2D_VPIV`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct D3d11Tex2dVpiv {
    pub mip_slice: u32,
    pub array_slice: u32,
}

/// Descriptor for creating a D3D11 video processor input view (`D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct D3d11VideoProcessorInputViewDesc {
    pub fourcc: u32,
    pub view_dimension: D3d11VpivDimension,
    pub texture2d: D3d11Tex2dVpiv,
}

/// Subset of `video_format_t` fields consumed by `D3D11_CreateProcessor`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

/// Abstract `ID3D11Resource` handle.
pub trait D3d11Resource: Send + Sync {
    fn resource_id(&self) -> u64;
}

/// Abstract `ID3D11VideoProcessorInputView` handle.
pub trait D3d11VideoProcessorInputView: Send + Sync {
    fn slice_index(&self) -> u32;
}

/// Abstract `ID3D11VideoProcessor` handle.
pub trait D3d11VideoProcessor: Send + Sync {}

/// Abstract `ID3D11VideoContext` handle.
pub trait D3d11VideoContext: Send + Sync {}

/// Abstract `ID3D11VideoProcessorEnumerator` handle.
pub trait D3d11VideoProcessorEnumerator: Send + Sync {
    /// Mirrors `ID3D11VideoProcessorEnumerator::CheckVideoProcessorFormat`.
    fn check_video_processor_format(&self, format: u32) -> Result<u32, i32>;
}

/// Abstract `ID3D11VideoDevice` handle.
pub trait D3d11VideoDevice: Send + Sync {
    /// Mirrors `ID3D11VideoDevice::CreateVideoProcessorEnumerator`.
    fn create_video_processor_enumerator(
        &self,
        desc: &D3d11VideoProcessorContentDesc,
    ) -> Result<Arc<dyn D3d11VideoProcessorEnumerator>, i32>;

    /// Mirrors `ID3D11VideoDevice::CreateVideoProcessorInputView`.
    fn create_video_processor_input_view(
        &self,
        resource: &dyn D3d11Resource,
        enumerator: &dyn D3d11VideoProcessorEnumerator,
        desc: &D3d11VideoProcessorInputViewDesc,
    ) -> Result<Arc<dyn D3d11VideoProcessorInputView>, i32>;
}

/// Abstract `d3d11_device_t` interface querying video device and video context.
pub trait D3d11Device: Send + Sync {
    fn query_video_device(&self) -> Result<Arc<dyn D3d11VideoDevice>, i32>;
    fn query_video_context(&self) -> Result<Arc<dyn D3d11VideoContext>, i32>;
}

/// Pure-Rust representation of `d3d11_processor_t`.
#[derive(Default, Clone)]
pub struct D3d11Processor {
    pub d3dviddev: Option<Arc<dyn D3d11VideoDevice>>,
    pub d3dvidctx: Option<Arc<dyn D3d11VideoContext>>,
    pub proc_enumerator: Option<Arc<dyn D3d11VideoProcessorEnumerator>>,
    pub video_processor: Option<Arc<dyn D3d11VideoProcessor>>,
}

/// Pure-Rust representation of `picture_sys_d3d11_t` fields used by the processor.
#[derive(Default, Clone)]
pub struct PictureSysD3d11 {
    pub resource: [Option<Arc<dyn D3d11Resource>>; DXGI_MAX_SHADER_VIEW],
    pub slice_index: u32,
    pub processor_input: Option<Arc<dyn D3d11VideoProcessorInputView>>,
}

/// Support classification for a DXGI format reported by `log_processor_support`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ProcessorFormatSupport {
    Input,
    Output,
    InputOutput,
}

impl ProcessorFormatSupport {
    /// Returns the human-readable support string matching upstream `d3d11_processor.c`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InputOutput => "input/output",
            Self::Input => "input",
            Self::Output => "output",
        }
    }

    /// Classifies `D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_*` flags.
    pub const fn from_flags(flags: u32) -> Option<Self> {
        let both = D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_INPUT
            | D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_OUTPUT;
        if (flags & both) == both {
            Some(Self::InputOutput)
        } else if (flags & D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_INPUT) != 0 {
            Some(Self::Input)
        } else if (flags & D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_OUTPUT) != 0 {
            Some(Self::Output)
        } else {
            None
        }
    }
}

/// Maps common `DXGI_FORMAT` numeric IDs to their symbolic names (`DxgiFormatToStr`).
pub const fn dxgi_format_to_str(format: u32) -> Option<&'static str> {
    match format {
        0 => Some("DXGI_FORMAT_UNKNOWN"),
        2 => Some("DXGI_FORMAT_R32G32B32A32_FLOAT"),
        10 => Some("DXGI_FORMAT_R16G16B16A16_FLOAT"),
        11 => Some("DXGI_FORMAT_R16G16B16A16_UNORM"),
        24 => Some("DXGI_FORMAT_R10G10B10A2_UNORM"),
        28 => Some("DXGI_FORMAT_R8G8B8A8_UNORM"),
        29 => Some("DXGI_FORMAT_R8G8B8A8_UNORM_SRGB"),
        49 => Some("DXGI_FORMAT_R8G8_UNORM"),
        61 => Some("DXGI_FORMAT_R8_UNORM"),
        87 => Some("DXGI_FORMAT_B8G8R8A8_UNORM"),
        88 => Some("DXGI_FORMAT_B8G8R8X8_UNORM"),
        103 => Some("DXGI_FORMAT_NV12"),
        104 => Some("DXGI_FORMAT_P010"),
        105 => Some("DXGI_FORMAT_P016"),
        106 => Some("DXGI_FORMAT_420_OPAQUE"),
        107 => Some("DXGI_FORMAT_YUY2"),
        111 => Some("DXGI_FORMAT_AI44"),
        112 => Some("DXGI_FORMAT_IA44"),
        113 => Some("DXGI_FORMAT_P8"),
        114 => Some("DXGI_FORMAT_A8P8"),
        115 => Some("DXGI_FORMAT_B4G4R4A4_UNORM"),
        _ => None,
    }
}

/// Probes formats `0..188` on `processor_enumerator` and records diagnostic messages
/// matching `LogProcessorSupport` in `modules/hw/d3d11/d3d11_processor.c`.
pub fn log_processor_support(
    processor_enumerator: &dyn D3d11VideoProcessorEnumerator,
    logs: &mut Vec<String>,
) {
    for format in 0..DXGI_FORMAT_PROBE_COUNT {
        let Ok(flags) = processor_enumerator.check_video_processor_format(format) else {
            continue;
        };
        let Some(support) = ProcessorFormatSupport::from_flags(flags) else {
            continue;
        };
        if let Some(name) = dxgi_format_to_str(format) {
            logs.push(format!(
                "processor format {} is supported for {}",
                name,
                support.as_str()
            ));
        } else {
            logs.push(format!(
                "processor format ({}) is supported for {}",
                format,
                support.as_str()
            ));
        }
    }
}

/// Computes the `DXGI_RATIONAL` frame rate matching upstream `D3D11_CreateProcessor`:
/// sets `numerator = frame_rate` only when `frame_rate_base != 0`.
#[inline]
pub const fn frame_rate_from_video_format(fmt: &VideoFormat) -> DxgiRational {
    DxgiRational {
        numerator: if fmt.frame_rate_base != 0 {
            fmt.frame_rate
        } else {
            0
        },
        denominator: fmt.frame_rate_base,
    }
}

/// Builds the `D3D11_VIDEO_PROCESSOR_CONTENT_DESC` used by `D3D11_CreateProcessor`.
#[inline]
pub const fn build_processor_content_desc(
    src_fields: D3d11VideoFrameFormat,
    fmt_in: &VideoFormat,
    fmt_out: &VideoFormat,
) -> D3d11VideoProcessorContentDesc {
    D3d11VideoProcessorContentDesc {
        input_frame_format: src_fields,
        input_frame_rate: frame_rate_from_video_format(fmt_in),
        input_width: fmt_in.width,
        input_height: fmt_in.height,
        output_width: fmt_out.width,
        output_height: fmt_out.height,
        output_frame_rate: frame_rate_from_video_format(fmt_out),
        usage: D3d11VideoUsage::PlaybackNormal,
    }
}

/// Creates and initializes a `D3d11Processor` (`D3D11_CreateProcessor`).
///
/// Queries `ID3D11VideoDevice` and `ID3D11VideoContext`, constructs the
/// `D3D11_VIDEO_PROCESSOR_CONTENT_DESC`, creates the `ID3D11VideoProcessorEnumerator`,
/// and logs supported DXGI formats. On failure, releases any acquired interfaces
/// via `d3d11_release_processor` and returns `Err(VlcError::Unsupported(..))`.
pub fn d3d11_create_processor(
    d3d_dev: &dyn D3d11Device,
    src_fields: D3d11VideoFrameFormat,
    fmt_in: &VideoFormat,
    fmt_out: &VideoFormat,
    out: &mut D3d11Processor,
    logs: &mut Vec<String>,
) -> VlcResult<()> {
    *out = D3d11Processor::default();

    let vid_dev = match d3d_dev.query_video_device() {
        Ok(dev) => dev,
        Err(hr) => {
            logs.push(format!(
                "Could not Query ID3D11VideoDevice Interface. (hr=0x{:X})",
                hr as u32
            ));
            d3d11_release_processor(out);
            return Err(VlcError::Unsupported(format!(
                "ID3D11VideoDevice unavailable (hr=0x{:X})",
                hr as u32
            )));
        }
    };
    out.d3dviddev = Some(vid_dev);

    let vid_ctx = match d3d_dev.query_video_context() {
        Ok(ctx) => ctx,
        Err(hr) => {
            logs.push(format!(
                "Could not Query ID3D11VideoContext Interface. (hr=0x{:X})",
                hr as u32
            ));
            d3d11_release_processor(out);
            return Err(VlcError::Unsupported(format!(
                "ID3D11VideoContext unavailable (hr=0x{:X})",
                hr as u32
            )));
        }
    };
    out.d3dvidctx = Some(vid_ctx);

    let processor_desc = build_processor_content_desc(src_fields, fmt_in, fmt_out);
    let enumerator = match out
        .d3dviddev
        .as_ref()
        .ok_or_else(|| VlcError::Unsupported("missing ID3D11VideoDevice".to_string()))?
        .create_video_processor_enumerator(&processor_desc)
    {
        Ok(enumerator) => enumerator,
        Err(_) => {
            logs.push("Can't get a video processor for the video.".to_string());
            d3d11_release_processor(out);
            return Err(VlcError::Unsupported(
                "Can't get a video processor for the video.".to_string(),
            ));
        }
    };
    out.proc_enumerator = Some(enumerator);

    if let Some(ref proc_enum) = out.proc_enumerator {
        log_processor_support(proc_enum.as_ref(), logs);
    }

    Ok(())
}

/// Releases all interfaces held by `out` (`D3D11_ReleaseProcessor`).
pub fn d3d11_release_processor(out: &mut D3d11Processor) {
    out.video_processor = None;
    out.proc_enumerator = None;
    out.d3dviddev = None;
    out.d3dvidctx = None;
}

/// Ensures `p_sys.processor_input` is populated (`D3D11_Assert_ProcessorInput`).
///
/// If `p_sys.processor_input` already exists, returns `Ok(())` (`S_OK`).
/// Otherwise creates a `Texture2D` input view for `p_sys.resource[KNOWN_DXGI_INDEX]`
/// at `p_sys.slice_index`.
pub fn d3d11_assert_processor_input(
    d3d_proc: &D3d11Processor,
    p_sys: &mut PictureSysD3d11,
    mut logs: Option<&mut Vec<String>>,
) -> Result<(), i32> {
    if p_sys.processor_input.is_some() {
        return Ok(());
    }

    let in_desc = D3d11VideoProcessorInputViewDesc {
        fourcc: 0,
        view_dimension: D3d11VpivDimension::Texture2D,
        texture2d: D3d11Tex2dVpiv {
            mip_slice: 0,
            array_slice: p_sys.slice_index,
        },
    };

    let vid_dev = d3d_proc.d3dviddev.as_deref().ok_or(E_INVALIDARG)?;
    let proc_enum = d3d_proc.proc_enumerator.as_deref().ok_or(E_INVALIDARG)?;
    let resource = p_sys.resource[KNOWN_DXGI_INDEX]
        .as_deref()
        .ok_or(E_INVALIDARG)?;

    match vid_dev.create_video_processor_input_view(resource, proc_enum, &in_desc) {
        Ok(view) => {
            p_sys.processor_input = Some(view);
            Ok(())
        }
        Err(hr) => {
            if let Some(ref mut log_buf) = logs {
                log_buf.push(format!(
                    "Failed to create processor input for slice {}. (hr=0x{:X})",
                    p_sys.slice_index, hr as u32
                ));
            }
            Err(hr)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct MockResource(u64);
    impl D3d11Resource for MockResource {
        fn resource_id(&self) -> u64 {
            self.0
        }
    }

    struct MockInputView {
        slice: u32,
    }
    impl D3d11VideoProcessorInputView for MockInputView {
        fn slice_index(&self) -> u32 {
            self.slice
        }
    }

    struct MockVideoContext;
    impl D3d11VideoContext for MockVideoContext {}

    struct MockEnumerator {
        fail_all: bool,
    }
    impl D3d11VideoProcessorEnumerator for MockEnumerator {
        fn check_video_processor_format(&self, format: u32) -> Result<u32, i32> {
            if self.fail_all {
                return Err(E_FAIL);
            }
            match format {
                87 => Ok(D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_INPUT
                    | D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_OUTPUT),
                103 => Ok(D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_INPUT),
                150 => Ok(D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_OUTPUT),
                _ => Err(E_FAIL),
            }
        }
    }

    struct MockVideoDevice {
        fail_enum: bool,
        fail_input_view: bool,
        last_desc: Mutex<Option<D3d11VideoProcessorContentDesc>>,
        view_calls: Mutex<u32>,
    }

    impl D3d11VideoDevice for MockVideoDevice {
        fn create_video_processor_enumerator(
            &self,
            desc: &D3d11VideoProcessorContentDesc,
        ) -> Result<Arc<dyn D3d11VideoProcessorEnumerator>, i32> {
            *self.last_desc.lock().unwrap() = Some(*desc);
            if self.fail_enum {
                Err(E_FAIL)
            } else {
                Ok(Arc::new(MockEnumerator { fail_all: false }))
            }
        }

        fn create_video_processor_input_view(
            &self,
            _resource: &dyn D3d11Resource,
            _enumerator: &dyn D3d11VideoProcessorEnumerator,
            desc: &D3d11VideoProcessorInputViewDesc,
        ) -> Result<Arc<dyn D3d11VideoProcessorInputView>, i32> {
            *self.view_calls.lock().unwrap() += 1;
            if self.fail_input_view {
                Err(E_FAIL)
            } else {
                assert_eq!(desc.view_dimension, D3d11VpivDimension::Texture2D);
                assert_eq!(desc.texture2d.mip_slice, 0);
                assert_eq!(desc.fourcc, 0);
                Ok(Arc::new(MockInputView {
                    slice: desc.texture2d.array_slice,
                }))
            }
        }
    }

    struct MockDevice {
        fail_vid_dev: bool,
        fail_vid_ctx: bool,
        vid_dev: Arc<MockVideoDevice>,
    }

    impl D3d11Device for MockDevice {
        fn query_video_device(&self) -> Result<Arc<dyn D3d11VideoDevice>, i32> {
            if self.fail_vid_dev {
                Err(E_NOINTERFACE)
            } else {
                Ok(self.vid_dev.clone())
            }
        }

        fn query_video_context(&self) -> Result<Arc<dyn D3d11VideoContext>, i32> {
            if self.fail_vid_ctx {
                Err(E_NOINTERFACE)
            } else {
                Ok(Arc::new(MockVideoContext))
            }
        }
    }

    #[test]
    fn create_and_release_processor_populates_desc_and_logs_formats() {
        let vid_dev = Arc::new(MockVideoDevice {
            fail_enum: false,
            fail_input_view: false,
            last_desc: Mutex::new(None),
            view_calls: Mutex::new(0),
        });
        let dev = MockDevice {
            fail_vid_dev: false,
            fail_vid_ctx: false,
            vid_dev: vid_dev.clone(),
        };
        let fmt_in = VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"NV12"),
            width: 1920,
            height: 1080,
            frame_rate: 60000,
            frame_rate_base: 1001,
        };
        let fmt_out = VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"RGBA"),
            width: 1280,
            height: 720,
            frame_rate: 60,
            frame_rate_base: 0, // zero base must yield 0 numerator
        };

        let mut proc_out = D3d11Processor::default();
        let mut logs = Vec::new();
        d3d11_create_processor(
            &dev,
            D3d11VideoFrameFormat::InterlacedTopFieldFirst,
            &fmt_in,
            &fmt_out,
            &mut proc_out,
            &mut logs,
        )
        .expect("processor creation should succeed");

        assert!(proc_out.d3dviddev.is_some());
        assert!(proc_out.d3dvidctx.is_some());
        assert!(proc_out.proc_enumerator.is_some());

        let desc = vid_dev.last_desc.lock().unwrap().unwrap();
        assert_eq!(
            desc.input_frame_format,
            D3d11VideoFrameFormat::InterlacedTopFieldFirst
        );
        assert_eq!(
            desc.input_frame_rate,
            DxgiRational {
                numerator: 60000,
                denominator: 1001
            }
        );
        assert_eq!(
            desc.output_frame_rate,
            DxgiRational {
                numerator: 0,
                denominator: 0
            }
        );
        assert_eq!(desc.input_width, 1920);
        assert_eq!(desc.output_height, 720);
        assert_eq!(desc.usage, D3d11VideoUsage::PlaybackNormal);

        assert!(logs.iter().any(|l| l == "processor format DXGI_FORMAT_B8G8R8A8_UNORM is supported for input/output"));
        assert!(logs.iter().any(|l| l == "processor format DXGI_FORMAT_NV12 is supported for input"));
        assert!(logs.iter().any(|l| l == "processor format (150) is supported for output"));

        d3d11_release_processor(&mut proc_out);
        assert!(proc_out.d3dviddev.is_none());
        assert!(proc_out.d3dvidctx.is_none());
        assert!(proc_out.proc_enumerator.is_none());
        assert!(proc_out.video_processor.is_none());
    }

    #[test]
    fn create_processor_cleans_up_on_context_or_enumerator_failure() {
        let vid_dev = Arc::new(MockVideoDevice {
            fail_enum: true,
            fail_input_view: false,
            last_desc: Mutex::new(None),
            view_calls: Mutex::new(0),
        });
        let dev = MockDevice {
            fail_vid_dev: false,
            fail_vid_ctx: false,
            vid_dev,
        };
        let fmt = VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"NV12"),
            width: 640,
            height: 480,
            frame_rate: 30,
            frame_rate_base: 1,
        };

        let mut proc_out = D3d11Processor::default();
        let mut logs = Vec::new();
        let err = d3d11_create_processor(
            &dev,
            D3d11VideoFrameFormat::Progressive,
            &fmt,
            &fmt,
            &mut proc_out,
            &mut logs,
        )
        .unwrap_err();

        assert!(matches!(err, VlcError::Unsupported(_)));
        assert!(proc_out.d3dviddev.is_none());
        assert!(proc_out.d3dvidctx.is_none());
        assert!(proc_out.proc_enumerator.is_none());
        assert_eq!(logs, vec!["Can't get a video processor for the video."]);
    }

    #[test]
    fn assert_processor_input_creates_once_and_logs_on_error() {
        let vid_dev = Arc::new(MockVideoDevice {
            fail_enum: false,
            fail_input_view: false,
            last_desc: Mutex::new(None),
            view_calls: Mutex::new(0),
        });
        let dev = MockDevice {
            fail_vid_dev: false,
            fail_vid_ctx: false,
            vid_dev: vid_dev.clone(),
        };
        let fmt = VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"NV12"),
            width: 1280,
            height: 720,
            frame_rate: 30,
            frame_rate_base: 1,
        };

        let mut proc_out = D3d11Processor::default();
        let mut logs = Vec::new();
        d3d11_create_processor(
            &dev,
            D3d11VideoFrameFormat::Progressive,
            &fmt,
            &fmt,
            &mut proc_out,
            &mut logs,
        )
        .unwrap();

        let mut p_sys = PictureSysD3d11 {
            slice_index: 5,
            ..Default::default()
        };
        p_sys.resource[KNOWN_DXGI_INDEX] = Some(Arc::new(MockResource(42)));

        d3d11_assert_processor_input(&proc_out, &mut p_sys, None).unwrap();
        assert_eq!(p_sys.processor_input.as_ref().unwrap().slice_index(), 5);
        assert_eq!(*vid_dev.view_calls.lock().unwrap(), 1);

        // Calling again must short-circuit with S_OK without creating another view.
        d3d11_assert_processor_input(&proc_out, &mut p_sys, None).unwrap();
        assert_eq!(*vid_dev.view_calls.lock().unwrap(), 1);

        // Failure path logs slice index and HRESULT.
        let fail_vid_dev = Arc::new(MockVideoDevice {
            fail_enum: false,
            fail_input_view: true,
            last_desc: Mutex::new(None),
            view_calls: Mutex::new(0),
        });
        proc_out.d3dviddev = Some(fail_vid_dev);
        p_sys.processor_input = None;
        let mut err_logs = Vec::new();
        let hr = d3d11_assert_processor_input(&proc_out, &mut p_sys, Some(&mut err_logs))
            .unwrap_err();
        assert!(hresult_failed(hr));
        assert_eq!(
            err_logs,
            vec!["Failed to create processor input for slice 5. (hr=0x80004005)"]
        );
    }

    #[test]
    fn format_support_classification_handles_all_bitmasks() {
        assert_eq!(ProcessorFormatSupport::from_flags(0), None);
        assert_eq!(
            ProcessorFormatSupport::from_flags(D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_INPUT),
            Some(ProcessorFormatSupport::Input)
        );
        assert_eq!(
            ProcessorFormatSupport::from_flags(D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_OUTPUT),
            Some(ProcessorFormatSupport::Output)
        );
        assert_eq!(
            ProcessorFormatSupport::from_flags(
                D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_INPUT
                    | D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_OUTPUT
            ),
            Some(ProcessorFormatSupport::InputOutput)
        );
    }
}
