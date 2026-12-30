//! Pure-Rust port of `videolan/vlc` `modules/access/screen/dxgi.cpp`.
//!
//! Upstream file: `modules/access/screen/dxgi.cpp` (Screen capture module for DXGI).
//! Upstream copyright: Copyright (C) 2018-2022 VLC authors and VideoLAN.
//! Upstream author: Steve Lhomme <robux4@gmail.com>.
//! License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//! GNU General Public License v2.0 or later (GPL-2.0-or-later), preserving upstream provenance.

use std::fmt;

use crate::prelude::*;

/// VLC variable name for capture fragment height (`0` = disabled, required by DXGI).
pub const VAR_SCREEN_FRAGMENT_SIZE: &str = "screen-fragment-size";
/// VLC variable name for optional mouse cursor overlay image path.
pub const VAR_SCREEN_MOUSE_IMAGE: &str = "screen-mouse-image";

/// Default timeout passed to `IDXGIOutputDuplication::AcquireNextFrame` (milliseconds).
pub const DXGI_ACQUIRE_TIMEOUT_MS: u32 = 1000;

/// Maximum shader view / resource slots per D3D11 picture (`DXGI_MAX_SHADER_VIEW`).
pub const DXGI_MAX_SHADER_VIEW: usize = 4;

/// Index for textures/resources using a single known DXGI format (`KNOWN_DXGI_INDEX`).
pub const KNOWN_DXGI_INDEX: usize = 0;

/// Default sample aspect ratio numerator/denominator passed to `video_format_Setup`.
pub const DEFAULT_SAR_NUM: u32 = 1;
pub const DEFAULT_SAR_DEN: u32 = 1;

/// Subset of `DXGI_FORMAT` values relevant to D3D11/DXGI desktop duplication.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DxgiFormat {
    #[default]
    Unknown,
    R16G16B16A16Float,
    R10G10B10A2Unorm,
    R8G8B8A8Unorm,
    B8G8R8A8Unorm,
    B8G8R8X8Unorm,
    Other(u32),
}

impl DxgiFormat {
    /// Numeric Windows `DXGI_FORMAT` discriminant.
    pub const fn as_raw(self) -> u32 {
        match self {
            Self::Unknown => 0,
            Self::R16G16B16A16Float => 10,
            Self::R10G10B10A2Unorm => 24,
            Self::R8G8B8A8Unorm => 28,
            Self::B8G8R8A8Unorm => 87,
            Self::B8G8R8X8Unorm => 88,
            Self::Other(v) => v,
        }
    }
}

impl fmt::Display for DxgiFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DXGI_FORMAT({})", self.as_raw())
    }
}

/// Mirrors `DXGI_RATIONAL`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct DxgiRational {
    pub numerator: u32,
    pub denominator: u32,
}

impl Default for DxgiRational {
    fn default() -> Self {
        Self {
            numerator: 0,
            denominator: 1,
        }
    }
}

/// Mirrors `DXGI_MODE_DESC`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DxgiModeDesc {
    pub width: u32,
    pub height: u32,
    pub refresh_rate: DxgiRational,
    pub format: DxgiFormat,
}

/// Mirrors `DXGI_OUTDUPL_DESC`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DxgiOutduplDesc {
    pub mode_desc: DxgiModeDesc,
    pub rotation: u32,
    pub desktop_image_in_system_memory: bool,
}

/// Mirrors `DXGI_OUTDUPL_FRAME_INFO`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DxgiOutduplFrameInfo {
    pub last_present_time: i64,
    pub last_mouse_update_time: i64,
    pub accumulated_frames: u32,
    pub rects_coalesced: bool,
    pub protected_content_masked_out: bool,
    pub total_metadata_buffer_size: u32,
}

/// Mirrors `D3D11_BOX` for `ID3D11DeviceContext::CopySubresourceRegion`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3d11Box {
    pub left: u32,
    pub top: u32,
    pub front: u32,
    pub right: u32,
    pub bottom: u32,
    pub back: u32,
}

impl D3d11Box {
    /// Constructs a 2D slice box (`front = 0, back = 1`) matching `dxgi.cpp`.
    pub const fn for_region(left: u32, top: u32, width: u32, height: u32) -> Self {
        Self {
            left,
            top,
            front: 0,
            right: left.saturating_add(width),
            bottom: top.saturating_add(height),
            back: 1,
        }
    }
}

/// Mirrors `d3d_format_t` from `modules/video_chroma/dxgi_fmt.h`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3dFormat {
    pub name: &'static str,
    pub format_texture: DxgiFormat,
    pub alpha_texture: DxgiFormat,
    pub fourcc: VlcFourcc,
    pub bits_per_channel: u8,
    pub width_denominator: u8,
    pub height_denominator: u8,
    pub bits_for_alpha: u8,
    pub resource_factor: u8,
}

/// Mirrors `D3D11_RenderFormat` for common desktop-duplication formats.
pub fn d3d11_render_format(
    format: DxgiFormat,
    alpha_format: DxgiFormat,
    _want_alpha: bool,
) -> Option<D3dFormat> {
    if alpha_format != DxgiFormat::Unknown {
        return None;
    }
    match format {
        DxgiFormat::B8G8R8A8Unorm => Some(D3dFormat {
            name: "BGRA",
            format_texture: DxgiFormat::B8G8R8A8Unorm,
            alpha_texture: DxgiFormat::Unknown,
            fourcc: VlcFourcc::from_bytes(*b"BGRA"),
            bits_per_channel: 8,
            width_denominator: 1,
            height_denominator: 1,
            bits_for_alpha: 8,
            resource_factor: 1,
        }),
        DxgiFormat::B8G8R8X8Unorm => Some(D3dFormat {
            name: "BGRX",
            format_texture: DxgiFormat::B8G8R8X8Unorm,
            alpha_texture: DxgiFormat::Unknown,
            fourcc: VlcFourcc::from_bytes(*b"BGRX"),
            bits_per_channel: 8,
            width_denominator: 1,
            height_denominator: 1,
            bits_for_alpha: 0,
            resource_factor: 1,
        }),
        DxgiFormat::R8G8B8A8Unorm => Some(D3dFormat {
            name: "RGBA",
            format_texture: DxgiFormat::R8G8B8A8Unorm,
            alpha_texture: DxgiFormat::Unknown,
            fourcc: VlcFourcc::from_bytes(*b"RGBA"),
            bits_per_channel: 8,
            width_denominator: 1,
            height_denominator: 1,
            bits_for_alpha: 8,
            resource_factor: 1,
        }),
        DxgiFormat::R10G10B10A2Unorm => Some(D3dFormat {
            name: "R10G10B10A2",
            format_texture: DxgiFormat::R10G10B10A2Unorm,
            alpha_texture: DxgiFormat::Unknown,
            fourcc: VlcFourcc::from_bytes(*b"R10A"),
            bits_per_channel: 10,
            width_denominator: 1,
            height_denominator: 1,
            bits_for_alpha: 2,
            resource_factor: 1,
        }),
        DxgiFormat::R16G16B16A16Float => Some(D3dFormat {
            name: "RGBA16F",
            format_texture: DxgiFormat::R16G16B16A16Float,
            alpha_texture: DxgiFormat::Unknown,
            fourcc: VlcFourcc::from_bytes(*b"RGBA"),
            bits_per_channel: 16,
            width_denominator: 1,
            height_denominator: 1,
            bits_for_alpha: 16,
            resource_factor: 1,
        }),
        DxgiFormat::Unknown | DxgiFormat::Other(_) => None,
    }
}

/// Video color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorRange {
    #[default]
    Undefined,
    Full,
    Limited,
}

/// Mirrors `video_format_t` fields configured by `dxgi.cpp`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
    pub color_range: ColorRange,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

impl VideoFormat {
    /// Mirrors `video_format_Setup`.
    pub fn setup(
        &mut self,
        chroma: VlcFourcc,
        width: u32,
        height: u32,
        visible_width: u32,
        visible_height: u32,
        sar_num: u32,
        sar_den: u32,
    ) {
        self.chroma = chroma;
        self.width = width;
        self.height = height;
        self.visible_width = visible_width;
        self.visible_height = visible_height;
        self.sar = VlcRational::new(sar_num, sar_den);
    }
}

/// Mirrors `es_format_t` for the screen demuxer.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub video: VideoFormat,
}

impl EsFormat {
    /// Mirrors `es_format_Init`.
    pub fn init(&mut self, category: EsCategory, codec: VlcFourcc) {
        *self = Self {
            category,
            codec,
            video: VideoFormat::default(),
        };
    }
}

/// Mirrors `vlc_video_context` + `d3d11_video_context_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3d11VideoContext {
    pub id: u64,
    pub format: DxgiFormat,
    pub secondary: DxgiFormat,
}

/// Mirrors `picture_sys_d3d11_t` + `picture_t` handle.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3d11Picture {
    pub resource: [Option<u64>; DXGI_MAX_SHADER_VIEW],
    pub slice_index: u32,
    pub width: u32,
    pub height: u32,
    pub format: DxgiFormat,
}

impl D3d11Picture {
    /// Returns the active resource handle at `KNOWN_DXGI_INDEX`.
    pub fn known_resource(&self) -> Option<u64> {
        self.resource[KNOWN_DXGI_INDEX]
    }
}

/// Mirrors `block_sys_d3d11_t` combining `block_t` (`VlcFrame`) with its `D3d11Picture`.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockSysD3d11 {
    pub self_frame: VlcFrame,
    pub d3d11_pic: Option<D3d11Picture>,
    pub frame_info: DxgiOutduplFrameInfo,
}

impl BlockSysD3d11 {
    /// Mirrors `CaptureBlockRelease` by releasing the underlying D3D11 picture reference.
    pub fn release(mut self) {
        self.d3d11_pic.take();
    }
}

/// Mirrors `demux_sys_t` fields used by `dxgi.cpp` and `FollowMouse`.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenDemuxSys {
    pub fmt: EsFormat,
    pub fps: f32,
    pub next_date: VlcTick,
    pub incr: VlcTick,
    pub start: VlcTick,
    pub follow_mouse: bool,
    pub screen_height: u32,
    pub screen_width: u32,
    pub top: u32,
    pub left: u32,
    pub height: u32,
    pub width: u32,
}

impl Default for ScreenDemuxSys {
    fn default() -> Self {
        Self {
            fmt: EsFormat::default(),
            fps: 1.0,
            next_date: VLC_TICK_INVALID,
            incr: 0,
            start: VLC_TICK_INVALID,
            follow_mouse: false,
            screen_height: 0,
            screen_width: 0,
            top: 0,
            left: 0,
            height: 0,
            width: 0,
        }
    }
}

impl ScreenDemuxSys {
    /// Ports `FollowMouse(demux_sys_t *p_sys, int i_x, int i_y)` from `screen.c`.
    pub fn follow_mouse_at(&mut self, mut x: i32, mut y: i32) {
        let half_w = (self.width / 2) as i32;
        x -= half_w;
        if x < 0 {
            x = 0;
        }
        let max_left = self.screen_width.saturating_sub(self.width);
        self.left = (x as u32).min(max_left);

        let half_h = (self.height / 2) as i32;
        y -= half_h;
        if y < 0 {
            y = 0;
        }
        let max_top = self.screen_height.saturating_sub(self.height);
        self.top = (y as u32).min(max_top);
    }

    /// Computes the `D3D11_BOX` copy region for `screen_Capture`.
    pub fn compute_copy_box(&self, subscreen: bool) -> D3d11Box {
        if subscreen {
            D3d11Box::for_region(self.left, self.top, self.width, self.height)
        } else {
            D3d11Box::for_region(0, 0, self.fmt.video.width, self.fmt.video.height)
        }
    }
}

/// Configuration and environment inputs read during `screen_InitCaptureDXGI`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DxgiInitConfig {
    /// Value of `screen-fragment-size` (`0` required for DXGI).
    pub fragment_size: i64,
    /// Value of `screen-mouse-image` (`None` or empty string required for DXGI).
    pub mouse_image: Option<String>,
    /// True when targeting desktop partition (`WINAPI_PARTITION_DESKTOP`).
    pub desktop_partition: bool,
    /// Virtual screen origin (`SM_XVIRTUALSCREEN`, `SM_YVIRTUALSCREEN`).
    pub virtual_screen_origin: (i32, i32),
    /// Enable `SCREEN_SUBSCREEN` copy box and `FollowMouse` behavior.
    pub subscreen_enabled: bool,
}

/// Abstract `IDXGIOutputDuplication` surface.
pub trait DxgiOutputDuplication {
    fn get_desc(&self) -> DxgiOutduplDesc;
    fn acquire_next_frame(&mut self, timeout_ms: u32) -> VlcResult<(DxgiOutduplFrameInfo, u64)>;
    fn release_frame(&mut self) -> VlcResult<()>;
}

/// Abstract D3D11 / DXGI decoder-device and duplication backend.
pub trait D3d11DeviceBackend {
    /// Whether `vlc_decoder_device_Create` + `GetD3D11OpaqueDevice` yields a valid D3D11 device.
    fn has_d3d11_decoder_device(&self) -> bool;

    /// Whether `QueryInterface(ID3D11Device1)` succeeds for texture sharing.
    fn supports_shared_textures(&self) -> bool;

    /// Number of outputs on the DXGI adapter (`IDXGIAdapter::EnumOutputs`), if adapter lookup succeeds.
    fn adapter_output_count(&mut self) -> VlcResult<u32>;

    /// Attempts `output.As<IDXGIOutput1>()` followed by `DuplicateOutput` on output index `index`.
    fn duplicate_output(&mut self, index: u32) -> VlcResult<Box<dyn DxgiOutputDuplication>>;

    /// Resolves a `d3d_format_t` for `outDesc.ModeDesc.Format` (`D3D11_RenderFormat`).
    fn render_format(
        &self,
        format: DxgiFormat,
        alpha: DxgiFormat,
        want_alpha: bool,
    ) -> Option<D3dFormat> {
        d3d11_render_format(format, alpha, want_alpha)
    }

    /// Creates a `D3d11VideoContext` (`D3D11CreateVideoContext`).
    fn create_video_context(
        &mut self,
        format_texture: DxgiFormat,
        alpha_texture: DxgiFormat,
    ) -> VlcResult<D3d11VideoContext>;

    /// Allocates an output picture (`D3D11_AllocPicture`).
    fn alloc_picture(
        &mut self,
        video: &VideoFormat,
        vctx: &D3d11VideoContext,
        shared: bool,
        output_format: &D3dFormat,
    ) -> VlcResult<D3d11Picture>;

    /// Copies the duplicated desktop subresource region (`CopySubresourceRegion`) under device lock.
    #[allow(clippy::too_many_arguments)]
    fn copy_subresource_region(
        &mut self,
        dst_resource: u64,
        dst_subresource: u32,
        dst_x: u32,
        dst_y: u32,
        dst_z: u32,
        src_resource: u64,
        src_subresource: u32,
        copy_box: &D3d11Box,
    ) -> VlcResult<()>;
}

/// Pure-Rust representation of `dxgi_screen` from `modules/access/screen/dxgi.cpp`.
pub struct DxgiScreen {
    pub output_format: D3dFormat,
    pub vctx: D3d11VideoContext,
    pub screen_x: i32,
    pub screen_y: i32,
    pub subscreen_enabled: bool,
    pub desktop_partition: bool,
    pub duplication: Box<dyn DxgiOutputDuplication>,
}

impl DxgiScreen {
    /// Ports `screen_Capture(demux_t *p_demux)` from `dxgi.cpp`.
    pub fn screen_capture(
        &mut self,
        sys: &mut ScreenDemuxSys,
        backend: &mut dyn D3d11DeviceBackend,
        cursor_pos: Option<(i32, i32)>,
    ) -> VlcResult<BlockSysD3d11> {
        let d3d11_pic = backend.alloc_picture(&sys.fmt.video, &self.vctx, true, &self.output_format)?;

        let (frame_info, acquired_resource) =
            self.duplication.acquire_next_frame(DXGI_ACQUIRE_TIMEOUT_MS)?;

        if self.subscreen_enabled && self.desktop_partition && sys.follow_mouse {
            if let Some((cx, cy)) = cursor_pos {
                let rel_x = cx - self.screen_x;
                let rel_y = cy - self.screen_y;
                sys.follow_mouse_at(rel_x, rel_y);
            }
        }

        let dst_resource = d3d11_pic
            .known_resource()
            .ok_or_else(|| VlcError::Generic("missing destination D3D11 resource".to_string()))?;

        let copy_box = sys.compute_copy_box(self.subscreen_enabled);

        let copy_res = backend.copy_subresource_region(
            dst_resource,
            0,
            0,
            0,
            0,
            acquired_resource,
            0,
            &copy_box,
        );
        let release_res = self.duplication.release_frame();

        copy_res?;
        release_res?;

        Ok(BlockSysD3d11 {
            self_frame: VlcFrame::new(Vec::new()),
            d3d11_pic: Some(d3d11_pic),
            frame_info,
        })
    }

    /// Ports `screen_CloseCapture(void *opaque)` by consuming and dropping `DxgiScreen`.
    pub fn screen_close_capture(self) {
        drop(self);
    }
}

/// Ports `screen_InitCaptureDXGI(demux_t *p_demux)` from `dxgi.cpp`.
pub fn screen_init_capture_dxgi(
    sys: &mut ScreenDemuxSys,
    config: &DxgiInitConfig,
    backend: &mut dyn D3d11DeviceBackend,
) -> VlcResult<DxgiScreen> {
    if config.fragment_size != 0 {
        return Err(VlcError::Unsupported(format!(
            "{VAR_SCREEN_FRAGMENT_SIZE} not supported in DXGI"
        )));
    }

    if matches!(config.mouse_image.as_deref(), Some(path) if !path.is_empty()) {
        return Err(VlcError::Unsupported(format!(
            "{VAR_SCREEN_MOUSE_IMAGE} not supported in DXGI"
        )));
    }

    if !config.desktop_partition && sys.follow_mouse {
        return Err(VlcError::Unsupported(
            "screen-follow-mouse not supported in UWP DXGI".to_string(),
        ));
    }

    let (screen_x, screen_y) = if config.desktop_partition {
        config.virtual_screen_origin
    } else {
        (0, 0)
    };

    if !backend.has_d3d11_decoder_device() {
        return Err(VlcError::Generic("incompatible decoder device".to_string()));
    }

    if !backend.supports_shared_textures() {
        return Err(VlcError::Generic(
            "D3D11 device cannot share textures".to_string(),
        ));
    }

    let output_count = backend.adapter_output_count()?;
    let mut duplication: Option<Box<dyn DxgiOutputDuplication>> = None;
    for j in 0..output_count {
        if let Ok(dupl) = backend.duplicate_output(j) {
            duplication = Some(dupl);
            break;
        }
    }

    let duplication = duplication.ok_or_else(|| {
        VlcError::Generic("failed to acquire DXGI output duplication".to_string())
    })?;

    let out_desc = duplication.get_desc();
    let output_format = backend
        .render_format(out_desc.mode_desc.format, DxgiFormat::Unknown, true)
        .ok_or_else(|| {
            VlcError::Generic(format!(
                "Unknown texture format {}",
                out_desc.mode_desc.format
            ))
        })?;

    let vctx = backend.create_video_context(
        output_format.format_texture,
        output_format.alpha_texture,
    )?;

    sys.fmt.init(EsCategory::Video, output_format.fourcc);
    sys.fmt.video.setup(
        sys.fmt.codec,
        out_desc.mode_desc.width,
        out_desc.mode_desc.height,
        out_desc.mode_desc.width,
        out_desc.mode_desc.height,
        DEFAULT_SAR_NUM,
        DEFAULT_SAR_DEN,
    );
    sys.fmt.video.color_range = ColorRange::Full;
    sys.fmt.video.frame_rate = out_desc.mode_desc.refresh_rate.numerator;
    sys.fmt.video.frame_rate_base = out_desc.mode_desc.refresh_rate.denominator;

    Ok(DxgiScreen {
        output_format,
        vctx,
        screen_x,
        screen_y,
        subscreen_enabled: config.subscreen_enabled,
        desktop_partition: config.desktop_partition,
        duplication,
    })
}

/// Capture backend selected by `screen_InitCapture`.
pub enum ScreenCaptureInit {
    Dxgi(DxgiScreen),
    GdiFallback,
}

/// Ports `screen_InitCapture(demux_t *p_demux)` from `dxgi.cpp`.
///
/// Attempts DXGI desktop duplication first; on desktop Windows (`desktop_partition == true`),
/// invokes `init_gdi` as a fallback if DXGI initialization fails.
pub fn screen_init_capture<F>(
    sys: &mut ScreenDemuxSys,
    config: &DxgiInitConfig,
    backend: &mut dyn D3d11DeviceBackend,
    init_gdi: F,
) -> VlcResult<ScreenCaptureInit>
where
    F: FnOnce(&mut ScreenDemuxSys) -> VlcResult<()>,
{
    match screen_init_capture_dxgi(sys, config, backend) {
        Ok(screen) => Ok(ScreenCaptureInit::Dxgi(screen)),
        Err(dxgi_err) => {
            if config.desktop_partition {
                init_gdi(sys)?;
                Ok(ScreenCaptureInit::GdiFallback)
            } else {
                Err(dxgi_err)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct DuplStats {
        acquire_calls: u32,
        release_calls: u32,
        last_timeout_ms: Option<u32>,
    }

    struct MockDuplication {
        desc: DxgiOutduplDesc,
        next_resource: u64,
        stats: Rc<RefCell<DuplStats>>,
    }

    impl DxgiOutputDuplication for MockDuplication {
        fn get_desc(&self) -> DxgiOutduplDesc {
            self.desc
        }

        fn acquire_next_frame(
            &mut self,
            timeout_ms: u32,
        ) -> VlcResult<(DxgiOutduplFrameInfo, u64)> {
            let mut st = self.stats.borrow_mut();
            st.acquire_calls += 1;
            st.last_timeout_ms = Some(timeout_ms);
            Ok((
                DxgiOutduplFrameInfo {
                    accumulated_frames: 1,
                    ..Default::default()
                },
                self.next_resource,
            ))
        }

        fn release_frame(&mut self) -> VlcResult<()> {
            self.stats.borrow_mut().release_calls += 1;
            Ok(())
        }
    }

    struct MockBackend {
        has_device: bool,
        can_share: bool,
        outputs: Vec<Option<DxgiOutduplDesc>>,
        dupl_stats: Rc<RefCell<DuplStats>>,
        copied_boxes: Vec<D3d11Box>,
        copied_pairs: Vec<(u64, u64)>,
    }

    impl MockBackend {
        fn new(outputs: Vec<Option<DxgiOutduplDesc>>) -> Self {
            Self {
                has_device: true,
                can_share: true,
                outputs,
                dupl_stats: Rc::new(RefCell::new(DuplStats::default())),
                copied_boxes: Vec::new(),
                copied_pairs: Vec::new(),
            }
        }
    }

    impl D3d11DeviceBackend for MockBackend {
        fn has_d3d11_decoder_device(&self) -> bool {
            self.has_device
        }

        fn supports_shared_textures(&self) -> bool {
            self.can_share
        }

        fn adapter_output_count(&mut self) -> VlcResult<u32> {
            Ok(self.outputs.len() as u32)
        }

        fn duplicate_output(&mut self, index: u32) -> VlcResult<Box<dyn DxgiOutputDuplication>> {
            match self.outputs.get(index as usize).copied().flatten() {
                Some(desc) => Ok(Box::new(MockDuplication {
                    desc,
                    next_resource: 0xAA00 + u64::from(index),
                    stats: Rc::clone(&self.dupl_stats),
                })),
                None => Err(VlcError::Generic("output unavailable".to_string())),
            }
        }

        fn create_video_context(
            &mut self,
            format_texture: DxgiFormat,
            alpha_texture: DxgiFormat,
        ) -> VlcResult<D3d11VideoContext> {
            Ok(D3d11VideoContext {
                id: 1,
                format: format_texture,
                secondary: alpha_texture,
            })
        }

        fn alloc_picture(
            &mut self,
            video: &VideoFormat,
            vctx: &D3d11VideoContext,
            _shared: bool,
            _output_format: &D3dFormat,
        ) -> VlcResult<D3d11Picture> {
            Ok(D3d11Picture {
                resource: [Some(0xBEEF), None, None, None],
                slice_index: 0,
                width: video.width,
                height: video.height,
                format: vctx.format,
            })
        }

        fn copy_subresource_region(
            &mut self,
            dst_resource: u64,
            _dst_subresource: u32,
            _dst_x: u32,
            _dst_y: u32,
            _dst_z: u32,
            src_resource: u64,
            _src_subresource: u32,
            copy_box: &D3d11Box,
        ) -> VlcResult<()> {
            self.copied_pairs.push((dst_resource, src_resource));
            self.copied_boxes.push(*copy_box);
            Ok(())
        }
    }

    fn sample_desc() -> DxgiOutduplDesc {
        DxgiOutduplDesc {
            mode_desc: DxgiModeDesc {
                width: 1920,
                height: 1080,
                refresh_rate: DxgiRational {
                    numerator: 60000,
                    denominator: 1001,
                },
                format: DxgiFormat::B8G8R8A8Unorm,
            },
            rotation: 1,
            desktop_image_in_system_memory: false,
        }
    }

    #[test]
    fn rejects_unsupported_options_before_device_init() {
        let mut sys = ScreenDemuxSys::default();
        let mut backend = MockBackend::new(vec![Some(sample_desc())]);

        let frag_cfg = DxgiInitConfig {
            fragment_size: 16,
            desktop_partition: true,
            ..Default::default()
        };
        assert!(matches!(
            screen_init_capture_dxgi(&mut sys, &frag_cfg, &mut backend),
            Err(VlcError::Unsupported(_))
        ));

        let mouse_cfg = DxgiInitConfig {
            mouse_image: Some("cursor.png".to_string()),
            desktop_partition: true,
            ..Default::default()
        };
        assert!(matches!(
            screen_init_capture_dxgi(&mut sys, &mouse_cfg, &mut backend),
            Err(VlcError::Unsupported(_))
        ));

        sys.follow_mouse = true;
        let uwp_cfg = DxgiInitConfig {
            desktop_partition: false,
            ..Default::default()
        };
        assert!(matches!(
            screen_init_capture_dxgi(&mut sys, &uwp_cfg, &mut backend),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn init_enumerates_outputs_and_sets_video_format() {
        let mut sys = ScreenDemuxSys::default();
        // Output 0 fails duplication; output 1 succeeds.
        let mut backend = MockBackend::new(vec![None, Some(sample_desc())]);
        let cfg = DxgiInitConfig {
            mouse_image: Some(String::new()),
            desktop_partition: true,
            virtual_screen_origin: (-1920, 0),
            subscreen_enabled: true,
            ..Default::default()
        };

        let screen = screen_init_capture_dxgi(&mut sys, &cfg, &mut backend).expect("dxgi init");
        assert_eq!(screen.screen_x, -1920);
        assert_eq!(screen.screen_y, 0);
        assert_eq!(sys.fmt.category, EsCategory::Video);
        assert_eq!(sys.fmt.codec, VlcFourcc::from_bytes(*b"BGRA"));
        assert_eq!(sys.fmt.video.width, 1920);
        assert_eq!(sys.fmt.video.height, 1080);
        assert_eq!(sys.fmt.video.sar, VlcRational::new(1, 1));
        assert_eq!(sys.fmt.video.color_range, ColorRange::Full);
        assert_eq!(sys.fmt.video.frame_rate, 60000);
        assert_eq!(sys.fmt.video.frame_rate_base, 1001);
        screen.screen_close_capture();
    }

    #[test]
    fn capture_follows_mouse_and_copies_subscreen_box() {
        let mut sys = ScreenDemuxSys {
            follow_mouse: true,
            screen_width: 1920,
            screen_height: 1080,
            width: 640,
            height: 480,
            ..Default::default()
        };
        let mut backend = MockBackend::new(vec![Some(sample_desc())]);
        let cfg = DxgiInitConfig {
            desktop_partition: true,
            virtual_screen_origin: (-1920, 0),
            subscreen_enabled: true,
            ..Default::default()
        };

        let mut screen = screen_init_capture_dxgi(&mut sys, &cfg, &mut backend).expect("init");
        // Cursor at (-960, 540) in virtual screen => (960, 540) on screen => centered box (640, 300).
        let block = screen
            .screen_capture(&mut sys, &mut backend, Some((-960, 540)))
            .expect("capture");

        assert_eq!(sys.left, 640);
        assert_eq!(sys.top, 300);
        assert_eq!(
            backend.copied_boxes,
            vec![D3d11Box {
                left: 640,
                top: 300,
                front: 0,
                right: 1280,
                bottom: 780,
                back: 1,
            }]
        );
        assert_eq!(backend.copied_pairs, vec![(0xBEEF, 0xAA00)]);
        let stats = backend.dupl_stats.borrow();
        assert_eq!(stats.acquire_calls, 1);
        assert_eq!(stats.release_calls, 1);
        assert_eq!(stats.last_timeout_ms, Some(DXGI_ACQUIRE_TIMEOUT_MS));
        block.release();
    }

    #[test]
    fn init_capture_falls_back_to_gdi_only_on_desktop() {
        let mut sys = ScreenDemuxSys::default();
        let mut failing_backend = MockBackend::new(vec![]);
        failing_backend.has_device = false;

        let desktop_cfg = DxgiInitConfig {
            desktop_partition: true,
            ..Default::default()
        };
        let mut gdi_called = false;
        let res = screen_init_capture(&mut sys, &desktop_cfg, &mut failing_backend, |_| {
            gdi_called = true;
            Ok(())
        });
        assert!(gdi_called);
        assert!(matches!(res, Ok(ScreenCaptureInit::GdiFallback)));

        let uwp_cfg = DxgiInitConfig {
            desktop_partition: false,
            ..Default::default()
        };
        let mut gdi_called_uwp = false;
        let err = screen_init_capture(&mut sys, &uwp_cfg, &mut failing_backend, |_| {
            gdi_called_uwp = true;
            Ok(())
        });
        assert!(!gdi_called_uwp);
        assert!(err.is_err());
    }
}
