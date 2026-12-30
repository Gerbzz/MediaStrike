//! Pure-Rust port of `videolan/vlc` `modules/codec/avcodec/va.h`.
//!
//! Copyright (C) 2009 Laurent Aimar
//! Upstream authors: Laurent Aimar <fenrir_AT_ videolan _DOT_ org>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later, matching upstream VLC provenance.
//!
//! Video Acceleration (VA) API for libavcodec hardware-accelerated decoding:
//! defines the configuration contract (`VlcVaCfg`), backend operation trait
//! (`VlcVaOperations`), instance handle (`VlcVa`), module activation
//! descriptor (`VlcVaDescriptor` / `set_va_callback`), hardware surface types,
//! and lifecycle entry points (`vlc_va_might_decode`, `vlc_va_new`,
//! `vlc_va_get`, `vlc_va_delete`).

use std::fmt;

use crate::prelude::*;

/// Header guard constant matching `VLC_AVCODEC_VA_H`.
pub const VLC_AVCODEC_VA_H: bool = true;

/// Module capability string registered by `set_va_callback(activate, priority)`.
pub const VLC_VA_CAPABILITY: &str = "hw decoder";

/// Hardware pixel format corresponding to `enum AVPixelFormat` in FFmpeg/libavutil.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvPixelFormat {
    #[default]
    None,
    Vaapi,
    Dxva2Vld,
    D3d11vaVld,
    Vdpau,
    Videotoolbox,
    Cuda,
    Qsv,
    Mediacodec,
    Vulkan,
    DrmPrime,
    Other(i32),
}

impl AvPixelFormat {
    /// Returns the expected hardware surface kind for pixel formats documented
    /// in `vlc_va_Get`, or `None` when not mapped to a known VA surface handle.
    pub const fn surface_kind(self) -> Option<VlcVaSurfaceKind> {
        match self {
            Self::D3d11vaVld => Some(VlcVaSurfaceKind::D3d11vaView),
            Self::Dxva2Vld => Some(VlcVaSurfaceKind::Dxva2Surface),
            Self::Vdpau => Some(VlcVaSurfaceKind::VdpauSurface),
            Self::Vaapi => Some(VlcVaSurfaceKind::VaapiSurface),
            _ => None,
        }
    }

    /// Returns the canonical libavutil pixel format name when known.
    pub const fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Vaapi => "vaapi",
            Self::Dxva2Vld => "dxva2_vld",
            Self::D3d11vaVld => "d3d11va_vld",
            Self::Vdpau => "vdpau",
            Self::Videotoolbox => "videotoolbox",
            Self::Cuda => "cuda",
            Self::Qsv => "qsv",
            Self::Mediacodec => "mediacodec",
            Self::Vulkan => "vulkan",
            Self::DrmPrime => "drm_prime",
            Self::Other(_) => "other",
        }
    }
}

impl fmt::Display for AvPixelFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Other(id) => write!(f, "AVPixelFormat({id})"),
            _ => f.write_str(self.name()),
        }
    }
}

/// Description of a hardware pixel format (`AVPixFmtDescriptor`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AvPixFmtDescriptor {
    pub name: String,
    pub nb_components: u8,
    pub log2_chroma_w: u8,
    pub log2_chroma_h: u8,
    pub flags: u64,
    pub is_hwaccel: bool,
}

impl AvPixFmtDescriptor {
    /// Creates a descriptor for a hardware-accelerated pixel format.
    pub fn hwaccel(name: impl Into<String>, log2_chroma_w: u8, log2_chroma_h: u8) -> Self {
        Self {
            name: name.into(),
            nb_components: 0,
            log2_chroma_w,
            log2_chroma_h,
            flags: 0,
            is_hwaccel: true,
        }
    }
}

/// Classification of the hardware surface stored in a `Picture` by `vlc_va_Get`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcVaSurfaceKind {
    /// `AV_PIX_FMT_D3D11VA_VLD` -> `ID3D11VideoDecoderOutputView*`
    D3d11vaView,
    /// `AV_PIX_FMT_DXVA2_VLD` -> `IDirect3DSurface9*`
    Dxva2Surface,
    /// `AV_PIX_FMT_VDPAU` -> `VdpVideoSurface`
    VdpauSurface,
    /// `AV_PIX_FMT_VAAPI` -> `VASurfaceID`
    VaapiSurface,
    /// Custom or backend-specific hardware surface handle.
    Opaque,
}

/// Hardware video surface handle attached to a decoded `Picture` / `AvFrame`.
///
/// Mirrors the pixel-format-dependent surface mapping documented on `vlc_va_Get`:
/// - `AV_PIX_FMT_D3D11VA_VLD` -> `ID3D11VideoDecoderOutputView*`
/// - `AV_PIX_FMT_DXVA2_VLD`   -> `IDirect3DSurface9*`
/// - `AV_PIX_FMT_VDPAU`       -> `VdpVideoSurface`
/// - `AV_PIX_FMT_VAAPI`       -> `VASurfaceID`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcVaSurface {
    D3d11vaView(u64),
    Dxva2Surface(u64),
    VdpauSurface(u32),
    VaapiSurface(u32),
    Opaque(u64),
}

impl VlcVaSurface {
    /// Returns the surface kind for this surface handle.
    pub const fn kind(self) -> VlcVaSurfaceKind {
        match self {
            Self::D3d11vaView(_) => VlcVaSurfaceKind::D3d11vaView,
            Self::Dxva2Surface(_) => VlcVaSurfaceKind::Dxva2Surface,
            Self::VdpauSurface(_) => VlcVaSurfaceKind::VdpauSurface,
            Self::VaapiSurface(_) => VlcVaSurfaceKind::VaapiSurface,
            Self::Opaque(_) => VlcVaSurfaceKind::Opaque,
        }
    }

    /// Returns `true` if this surface matches the expected `AvPixelFormat`.
    pub const fn matches_pixel_format(self, fmt: AvPixelFormat) -> bool {
        match (self, fmt) {
            (Self::D3d11vaView(_), AvPixelFormat::D3d11vaVld)
            | (Self::Dxva2Surface(_), AvPixelFormat::Dxva2Vld)
            | (Self::VdpauSurface(_), AvPixelFormat::Vdpau)
            | (Self::VaapiSurface(_), AvPixelFormat::Vaapi) => true,
            (Self::Opaque(_), _) => true,
            _ => false,
        }
    }
}

/// Safe representation of `AVCodecContext::hwaccel_context` configured by a VA backend.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcHwaccelContext {
    Vaapi { display_id: u64, context_id: u32 },
    Dxva2 { decoder_id: u64 },
    D3d11va { video_decoder_id: u64 },
    Vdpau { decoder_id: u32 },
    Custom { backend: String, handle: u64 },
}

/// Safe representation of `AVCodecContext` fields relied upon by VA backends.
///
/// Per `va.h`, the VA can assume `codec_id`, `coded_width`, `coded_height`,
/// `active_thread_type`, `thread_count`, `framerate`, `profile`, `refs` (H264),
/// and `hw_pix_fmt` are populated before opening.
#[derive(Debug, Clone, PartialEq)]
pub struct AvCodecContext {
    pub codec_id: u32,
    pub coded_width: u32,
    pub coded_height: u32,
    pub active_thread_type: i32,
    pub thread_count: i32,
    pub framerate: VlcRational,
    pub profile: i32,
    pub refs: i32,
    pub hw_pix_fmt: AvPixelFormat,
    pub hwaccel_context: Option<VlcHwaccelContext>,
}

impl Default for AvCodecContext {
    fn default() -> Self {
        Self {
            codec_id: 0,
            coded_width: 0,
            coded_height: 0,
            active_thread_type: 0,
            thread_count: 1,
            framerate: VlcRational::default(),
            profile: 0,
            refs: 0,
            hw_pix_fmt: AvPixelFormat::None,
            hwaccel_context: None,
        }
    }
}

/// Safe representation of `AVFrame` passed to `vlc_va_Get`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AvFrame {
    pub width: u32,
    pub height: u32,
    pub format: AvPixelFormat,
    pub pts: VlcTick,
    pub surface: Option<VlcVaSurface>,
    pub data: [u64; 4],
}

impl Default for AvFrame {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            format: AvPixelFormat::None,
            pts: VLC_TICK_INVALID,
            surface: None,
            data: [0; 4],
        }
    }
}

/// Elementary stream input format (`es_format_t`) passed in `VlcVaCfg::fmt_in`.
#[derive(Debug, Clone, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub profile: i32,
    pub level: i32,
    pub width: u32,
    pub height: u32,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            codec: VlcFourcc(0),
            profile: -1,
            level: -1,
            width: 0,
            height: 0,
        }
    }
}

/// Output video format (`video_format_t`) negotiated by the VA backend.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
    pub frame_rate: VlcRational,
}

/// Decoder device kind (`vlc_decoder_device` backend).
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcDecoderDeviceType {
    #[default]
    None,
    Vaapi,
    Dxva2,
    D3d11va,
    Vdpau,
    Videotoolbox,
    Nvdec,
    Other(String),
}

impl VlcDecoderDeviceType {
    /// Returns `true` if this decoder device type is compatible with `hwfmt`.
    pub fn supports_pixel_format(&self, hwfmt: AvPixelFormat) -> bool {
        matches!(
            (self, hwfmt),
            (Self::Vaapi, AvPixelFormat::Vaapi)
                | (Self::Dxva2, AvPixelFormat::Dxva2Vld)
                | (Self::D3d11va, AvPixelFormat::D3d11vaVld)
                | (Self::Vdpau, AvPixelFormat::Vdpau)
                | (Self::Videotoolbox, AvPixelFormat::Videotoolbox)
                | (Self::Nvdec, AvPixelFormat::Cuda)
        )
    }
}

/// Decoder device (`vlc_decoder_device`) used to allocate a `VlcVideoContext`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcDecoderDevice {
    pub device_type: VlcDecoderDeviceType,
    pub id: u64,
    pub name: String,
}

/// Video context (`vlc_video_context`) created or reused during VA configuration.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcVideoContext {
    pub device_type: VlcDecoderDeviceType,
    pub hwfmt: AvPixelFormat,
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub extra_pictures: u32,
    pub id: u64,
}

impl VlcVideoContext {
    /// Checks whether this video context matches the target pixel format and
    /// output video dimensions/chroma for reuse when recreating a VA module.
    pub fn matches_cfg(&self, hwfmt: AvPixelFormat, video_fmt_out: &VideoFormat) -> bool {
        self.hwfmt == hwfmt
            && self.chroma == video_fmt_out.chroma
            && self.width == video_fmt_out.width
            && self.height == video_fmt_out.height
    }
}

/// Output video picture (`picture_t`) carrying the acquired hardware surface.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Picture {
    pub format: VideoFormat,
    pub pts: VlcTick,
    pub surface: Option<VlcVaSurface>,
    pub context: Option<VlcVideoContext>,
}

/// Parent / instance VLC object metadata (`vlc_object_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcObject {
    pub name: String,
    pub id: u64,
    pub flags: u32,
}

impl VlcObject {
    pub fn new(name: impl Into<String>, id: u64) -> Self {
        Self {
            name: name.into(),
            id,
            flags: 0,
        }
    }
}

/// Configuration structure passed to a VA module open callback (`struct vlc_va_cfg`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcVaCfg {
    /// AVContext to set `hwaccel_context` on.
    pub avctx: AvCodecContext,
    /// avcodec hardware `AVPixelFormat`.
    pub hwfmt: AvPixelFormat,
    /// Description of the hardware format.
    pub desc: Option<AvPixFmtDescriptor>,
    /// VLC format of the content to decode.
    pub fmt_in: EsFormat,
    /// Decoder device that will be used to create the video context.
    pub dec_device: Option<VlcDecoderDevice>,
    /// Resulting video format; can be modified by the module to adjust size or chroma.
    pub video_fmt_out: VideoFormat,
    /// Previous video context (only valid when `use_hwframes` is `true` and recreating).
    pub vctx_prev: Option<VlcVideoContext>,
    /// Output video context allocated/held from `dec_device` and populated by the module.
    pub vctx_out: Option<VlcVideoContext>,
    /// Indicates whether the module uses the `AVHWFramesContext` API (`false` by default).
    pub use_hwframes: bool,
    /// Additional picture surfaces requested by the module (`0` by default).
    pub extra_pictures: u32,
}

impl VlcVaCfg {
    /// Creates a new configuration with `use_hwframes = false` and `extra_pictures = 0`.
    pub fn new(
        avctx: AvCodecContext,
        hwfmt: AvPixelFormat,
        fmt_in: EsFormat,
        video_fmt_out: VideoFormat,
    ) -> Self {
        Self {
            avctx,
            hwfmt,
            desc: None,
            fmt_in,
            dec_device: None,
            video_fmt_out,
            vctx_prev: None,
            vctx_out: None,
            use_hwframes: false,
            extra_pictures: 0,
        }
    }

    /// Reuses `vctx_prev` into `vctx_out` if `use_hwframes` is enabled and the
    /// previous context's internal format and size match the new configuration.
    pub fn try_reuse_prev_vctx(&mut self) -> bool {
        if !self.use_hwframes {
            return false;
        }
        if let Some(prev) = self.vctx_prev.as_ref() {
            if prev.matches_cfg(self.hwfmt, &self.video_fmt_out) {
                self.vctx_out = Some(prev.clone());
                return true;
            }
        }
        false
    }
}

/// Operations implemented by a hardware video acceleration back-end
/// (`struct vlc_va_operations`).
pub trait VlcVaOperations {
    /// Acquires a hardware video surface for `frame` and attaches it to `pic`.
    fn get(
        &mut self,
        obj: &mut VlcObject,
        pic: &mut Picture,
        ctx: &mut AvCodecContext,
        frame: &mut AvFrame,
    ) -> VlcResult<()>;

    /// Releases back-end resources and optionally cleans up `ctx` on close.
    fn close(&mut self, _obj: &mut VlcObject, _ctx: Option<&mut AvCodecContext>) {}
}

/// Lifecycle state of a `VlcVa` back-end instance.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcVaState {
    Initialized,
    Open,
    Closed,
}

/// Accelerated video decoding back-end instance (`struct vlc_va_t`).
pub struct VlcVa {
    pub obj: VlcObject,
    ops: Option<Box<dyn VlcVaOperations>>,
    state: VlcVaState,
}

impl fmt::Debug for VlcVa {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcVa")
            .field("obj", &self.obj)
            .field("has_ops", &self.ops.is_some())
            .field("state", &self.state)
            .finish()
    }
}

impl VlcVa {
    /// Creates an unattached `VlcVa` instance in `VlcVaState::Initialized`.
    pub fn new(obj: VlcObject) -> Self {
        Self {
            obj,
            ops: None,
            state: VlcVaState::Initialized,
        }
    }

    /// Creates a `VlcVa` instance already bound to `ops` in `VlcVaState::Open`.
    pub fn with_ops(obj: VlcObject, ops: Box<dyn VlcVaOperations>) -> Self {
        Self {
            obj,
            ops: Some(ops),
            state: VlcVaState::Open,
        }
    }

    /// Installs the `VlcVaOperations` backend and marks the instance `Open`.
    pub fn set_ops(&mut self, ops: Box<dyn VlcVaOperations>) {
        self.ops = Some(ops);
        self.state = VlcVaState::Open;
    }

    /// Returns `true` if a backend operations implementation is attached.
    pub fn has_ops(&self) -> bool {
        self.ops.is_some()
    }

    /// Returns the current lifecycle state.
    pub const fn state(&self) -> VlcVaState {
        self.state
    }

    /// Acquires a hardware video surface (`vlc_va_Get`).
    pub fn get(
        &mut self,
        pic: &mut Picture,
        ctx: &mut AvCodecContext,
        frame: &mut AvFrame,
    ) -> VlcResult<()> {
        if self.state != VlcVaState::Open {
            return Err(VlcError::Generic(
                "vlc_va_t is not in Open state".to_owned(),
            ));
        }
        let ops = self.ops.as_mut().ok_or_else(|| {
            VlcError::Generic("vlc_va_t has no operations table installed".to_owned())
        })?;
        ops.get(&mut self.obj, pic, ctx, frame)
    }

    /// Closes the VA backend (`vlc_va_Delete` inner close step).
    pub fn close(&mut self, avctx: Option<&mut AvCodecContext>) {
        if self.state == VlcVaState::Closed {
            return;
        }
        if let Some(mut ops) = self.ops.take() {
            ops.close(&mut self.obj, avctx);
        }
        self.state = VlcVaState::Closed;
    }
}

impl Drop for VlcVa {
    fn drop(&mut self) {
        if self.state != VlcVaState::Closed {
            if let Some(mut ops) = self.ops.take() {
                ops.close(&mut self.obj, None);
            }
            self.state = VlcVaState::Closed;
        }
    }
}

/// Callback signature matching `typedef int (*vlc_va_open)(vlc_va_t *, struct vlc_va_cfg *cfg)`.
pub type VlcVaOpenFn = fn(&mut VlcVa, &mut VlcVaCfg) -> VlcResult<()>;

/// Descriptor emitted by the `set_va_callback(activate, priority)` macro.
#[derive(Copy, Clone)]
pub struct VlcVaDescriptor {
    pub name: &'static str,
    pub capability: &'static str,
    pub priority: i32,
    pub activate: VlcVaOpenFn,
}

impl fmt::Debug for VlcVaDescriptor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcVaDescriptor")
            .field("name", &self.name)
            .field("capability", &self.capability)
            .field("priority", &self.priority)
            .finish()
    }
}

impl VlcVaDescriptor {
    /// Mirrors `set_va_callback(activate, priority)` by binding the `"hw decoder"`
    /// capability and priority to `activate`.
    pub const fn new(name: &'static str, priority: i32, activate: VlcVaOpenFn) -> Self {
        Self {
            name,
            capability: VLC_VA_CAPABILITY,
            priority,
            activate,
        }
    }
}

/// Registry of `"hw decoder"` VA modules ordered by descending priority.
#[derive(Debug, Default, Clone)]
pub struct VlcVaRegistry {
    modules: Vec<VlcVaDescriptor>,
}

impl VlcVaRegistry {
    pub const fn new() -> Self {
        Self {
            modules: Vec::new(),
        }
    }

    /// Registers a VA descriptor and keeps modules sorted by descending priority.
    pub fn register(&mut self, desc: VlcVaDescriptor) {
        if desc.capability != VLC_VA_CAPABILITY || desc.priority <= 0 {
            return;
        }
        self.modules.push(desc);
        self.modules.sort_by(|a, b| b.priority.cmp(&a.priority));
    }

    pub fn modules(&self) -> &[VlcVaDescriptor] {
        &self.modules
    }

    /// Probes registered modules using `vlc_va_new`.
    pub fn create(&self, obj: VlcObject, cfg: &mut VlcVaCfg) -> VlcResult<VlcVa> {
        vlc_va_new(obj, cfg, &self.modules)
    }
}

/// Determines whether the hardware acceleration `AvPixelFormat` can be used to
/// decode pixels (`vlc_va_MightDecode`).
pub const fn vlc_va_might_decode(hwfmt: AvPixelFormat) -> bool {
    matches!(
        hwfmt,
        AvPixelFormat::Vaapi
            | AvPixelFormat::Dxva2Vld
            | AvPixelFormat::D3d11vaVld
            | AvPixelFormat::Vdpau
    )
}

/// Creates an accelerated video decoding back-end for libavcodec (`vlc_va_New`).
///
/// Modules matching `"hw decoder"` are probed in descending priority order until
/// one returns `Ok(())` and installs an operations table on `VlcVa`.
pub fn vlc_va_new(
    obj: VlcObject,
    cfg: &mut VlcVaCfg,
    modules: &[VlcVaDescriptor],
) -> VlcResult<VlcVa> {
    if !vlc_va_might_decode(cfg.hwfmt) {
        return Err(VlcError::Unsupported(format!(
            "unsupported hardware pixel format: {}",
            cfg.hwfmt
        )));
    }

    let mut sorted: Vec<&VlcVaDescriptor> = modules
        .iter()
        .filter(|m| m.capability == VLC_VA_CAPABILITY)
        .collect();
    sorted.sort_by(|a, b| b.priority.cmp(&a.priority));

    for module in sorted {
        let mut va = VlcVa::new(obj.clone());
        if (module.activate)(&mut va, cfg).is_ok() && va.has_ops() {
            return Ok(va);
        }
    }

    Err(VlcError::NotFound(format!(
        "no suitable hw decoder module for {}",
        cfg.hwfmt
    )))
}

/// Gets a hardware video surface for a libavcodec frame (`vlc_va_Get`).
pub fn vlc_va_get(
    va: &mut VlcVa,
    pic: &mut Picture,
    ctx: &mut AvCodecContext,
    frame: &mut AvFrame,
) -> VlcResult<()> {
    va.get(pic, ctx, frame)
}

/// Destroys a libavcodec hardware acceleration back-end (`vlc_va_Delete`).
///
/// `avctx` is passed as `Some(&mut ctx)` when the `AVCodecContext` needs to be
/// cleaned up, or `None` otherwise.
pub fn vlc_va_delete(mut va: VlcVa, avctx: Option<&mut AvCodecContext>) {
    va.close(avctx);
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockVaBackend {
        surface_counter: u32,
    }

    impl VlcVaOperations for MockVaBackend {
        fn get(
            &mut self,
            _obj: &mut VlcObject,
            pic: &mut Picture,
            ctx: &mut AvCodecContext,
            frame: &mut AvFrame,
        ) -> VlcResult<()> {
            self.surface_counter += 1;
            let surface = match ctx.hw_pix_fmt {
                AvPixelFormat::Vaapi => VlcVaSurface::VaapiSurface(self.surface_counter),
                AvPixelFormat::Dxva2Vld => {
                    VlcVaSurface::Dxva2Surface(u64::from(self.surface_counter))
                }
                AvPixelFormat::D3d11vaVld => {
                    VlcVaSurface::D3d11vaView(u64::from(self.surface_counter))
                }
                AvPixelFormat::Vdpau => VlcVaSurface::VdpauSurface(self.surface_counter),
                other => {
                    return Err(VlcError::Unsupported(format!(
                        "unsupported surface format {other}"
                    )));
                }
            };
            pic.surface = Some(surface);
            pic.pts = frame.pts;
            frame.surface = Some(surface);
            Ok(())
        }

        fn close(&mut self, _obj: &mut VlcObject, ctx: Option<&mut AvCodecContext>) {
            if let Some(c) = ctx {
                c.hwaccel_context = None;
            }
        }
    }

    fn reject_open(_va: &mut VlcVa, _cfg: &mut VlcVaCfg) -> VlcResult<()> {
        Err(VlcError::Unsupported("not my device".to_owned()))
    }

    fn vaapi_open(va: &mut VlcVa, cfg: &mut VlcVaCfg) -> VlcResult<()> {
        if cfg.hwfmt != AvPixelFormat::Vaapi {
            return Err(VlcError::Unsupported("expected VAAPI".to_owned()));
        }
        cfg.avctx.hwaccel_context = Some(VlcHwaccelContext::Vaapi {
            display_id: 1,
            context_id: 42,
        });
        cfg.extra_pictures = 2;
        va.set_ops(Box::new(MockVaBackend {
            surface_counter: 100,
        }));
        Ok(())
    }

    #[test]
    fn might_decode_matches_upstream_hw_pixel_formats() {
        assert!(vlc_va_might_decode(AvPixelFormat::Vaapi));
        assert!(vlc_va_might_decode(AvPixelFormat::Dxva2Vld));
        assert!(vlc_va_might_decode(AvPixelFormat::D3d11vaVld));
        assert!(vlc_va_might_decode(AvPixelFormat::Vdpau));

        assert!(!vlc_va_might_decode(AvPixelFormat::None));
        assert!(!vlc_va_might_decode(AvPixelFormat::Cuda));
        assert!(!vlc_va_might_decode(AvPixelFormat::Other(999)));

        assert_eq!(
            AvPixelFormat::D3d11vaVld.surface_kind(),
            Some(VlcVaSurfaceKind::D3d11vaView)
        );
        assert_eq!(
            AvPixelFormat::Vaapi.surface_kind(),
            Some(VlcVaSurfaceKind::VaapiSurface)
        );
    }

    #[test]
    fn va_new_get_and_delete_lifecycle() {
        let mut registry = VlcVaRegistry::new();
        registry.register(VlcVaDescriptor::new("reject", 90, reject_open));
        registry.register(VlcVaDescriptor::new("vaapi", 50, vaapi_open));

        let mut avctx = AvCodecContext {
            codec_id: 27,
            coded_width: 1920,
            coded_height: 1080,
            hw_pix_fmt: AvPixelFormat::Vaapi,
            ..AvCodecContext::default()
        };
        let video_fmt = VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"VAOP"),
            width: 1920,
            height: 1080,
            ..VideoFormat::default()
        };
        let mut cfg = VlcVaCfg::new(avctx.clone(), AvPixelFormat::Vaapi, EsFormat::default(), video_fmt);

        let mut va = registry
            .create(VlcObject::new("avcodec", 1), &mut cfg)
            .expect("vaapi module should activate");
        assert_eq!(va.state(), VlcVaState::Open);
        assert_eq!(cfg.extra_pictures, 2);
        assert!(cfg.avctx.hwaccel_context.is_some());

        avctx.hwaccel_context = cfg.avctx.hwaccel_context.clone();
        let mut pic = Picture::default();
        let mut frame = AvFrame {
            width: 1920,
            height: 1080,
            format: AvPixelFormat::Vaapi,
            pts: vlc_tick_from_ms(33),
            ..AvFrame::default()
        };

        vlc_va_get(&mut va, &mut pic, &mut avctx, &mut frame).expect("surface get succeeds");
        assert_eq!(pic.surface, Some(VlcVaSurface::VaapiSurface(101)));
        assert_eq!(frame.surface, Some(VlcVaSurface::VaapiSurface(101)));
        assert_eq!(pic.pts, vlc_tick_from_ms(33));
        assert!(pic.surface.unwrap().matches_pixel_format(AvPixelFormat::Vaapi));

        vlc_va_delete(va, Some(&mut avctx));
        assert!(avctx.hwaccel_context.is_none());
    }

    #[test]
    fn reuse_prev_vctx_only_when_hwframes_and_format_match() {
        let chroma = VlcFourcc::from_bytes(*b"DX11");
        let prev = VlcVideoContext {
            device_type: VlcDecoderDeviceType::D3d11va,
            hwfmt: AvPixelFormat::D3d11vaVld,
            chroma,
            width: 1280,
            height: 720,
            extra_pictures: 1,
            id: 7,
        };
        let video_fmt = VideoFormat {
            chroma,
            width: 1280,
            height: 720,
            ..VideoFormat::default()
        };
        let mut cfg = VlcVaCfg::new(
            AvCodecContext::default(),
            AvPixelFormat::D3d11vaVld,
            EsFormat::default(),
            video_fmt,
        );
        cfg.vctx_prev = Some(prev.clone());

        assert!(!cfg.try_reuse_prev_vctx());
        assert!(cfg.vctx_out.is_none());

        cfg.use_hwframes = true;
        assert!(cfg.try_reuse_prev_vctx());
        assert_eq!(cfg.vctx_out, Some(prev));

        cfg.video_fmt_out.width = 1920;
        cfg.vctx_out = None;
        assert!(!cfg.try_reuse_prev_vctx());
        assert!(cfg.vctx_out.is_none());
    }

    #[test]
    fn uninitialized_or_closed_va_rejects_get_and_unsupported_fmt_fails_new() {
        let mut va = VlcVa::new(VlcObject::new("empty", 2));
        let mut pic = Picture::default();
        let mut ctx = AvCodecContext::default();
        let mut frame = AvFrame::default();
        assert!(vlc_va_get(&mut va, &mut pic, &mut ctx, &mut frame).is_err());

        let mut bad_cfg = VlcVaCfg::new(
            AvCodecContext::default(),
            AvPixelFormat::Cuda,
            EsFormat::default(),
            VideoFormat::default(),
        );
        let err = vlc_va_new(
            VlcObject::new("avcodec", 3),
            &mut bad_cfg,
            &[VlcVaDescriptor::new("vaapi", 50, vaapi_open)],
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));
    }
}
