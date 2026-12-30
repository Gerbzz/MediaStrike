//! Pure-Rust port of `videolan/vlc` `modules/hw/vdpau/picture.c`.
//!
//! Upstream provenance:
//! - File: `modules/hw/vdpau/picture.c` (and associated definitions from `modules/hw/vdpau/vlc_vdpau.h`)
//! - Copyright (C) 2013 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Manages VDPAU video surface picture contexts (reference-counted shared
//! frame handles with per-field procamp/sharpen/structure metadata) and
//! VDPAU RGBA output surface picture pools.

use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// FourCC for VDPAU YCbCr video surfaces (`VLC_CODEC_VDPAU_VIDEO`, `'V','D','V','Y'`).
pub const VLC_CODEC_VDPAU_VIDEO: VlcFourcc = VlcFourcc::from_bytes(*b"VDVY");

/// FourCC for VDPAU RGBA output surfaces (`VLC_CODEC_VDPAU_OUTPUT`, `'V','D','O','R'`).
pub const VLC_CODEC_VDPAU_OUTPUT: VlcFourcc = VlcFourcc::from_bytes(*b"VDOR");

/// VDPAU ProcAmp structure version (`VDP_PROCAMP_VERSION`).
pub const VDP_PROCAMP_VERSION: u32 = 0;

/// Opaque VDPAU device handle (`VdpDevice`).
pub type VdpDevice = u32;

/// Opaque VDPAU video surface handle (`VdpVideoSurface`).
pub type VdpVideoSurface = u32;

/// Opaque VDPAU output surface handle (`VdpOutputSurface`).
pub type VdpOutputSurface = u32;

/// VDPAU status codes (`VdpStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum VdpStatus {
    Ok = 0,
    NoImplementation = 1,
    DisplayPreempted = 2,
    InvalidHandle = 3,
    InvalidPointer = 4,
    InvalidChromaType = 5,
    InvalidYCbCrFormat = 6,
    InvalidRgbaFormat = 7,
    InvalidIndexedFormat = 8,
    InvalidColorStandard = 9,
    InvalidColorTableFormat = 10,
    InvalidBlendFactor = 11,
    InvalidBlendEquation = 12,
    InvalidFlag = 13,
    InvalidDecoderProfile = 14,
    InvalidVideoMixerFeature = 15,
    InvalidVideoMixerParameter = 16,
    InvalidVideoMixerAttribute = 17,
    InvalidVideoMixerPictureStructure = 18,
    InvalidFuncId = 19,
    InvalidSize = 20,
    InvalidValue = 21,
    InvalidStructVersion = 22,
    Resources = 23,
    HandleOverflow = 24,
    NoSuchContext = 25,
    Error = 26,
}

impl VdpStatus {
    /// Human-readable error string equivalent to `vdp_get_error_string`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "No error.",
            Self::NoImplementation => "No backend implementation could be loaded.",
            Self::DisplayPreempted => "The display was preempted, or a fatal error occurred.",
            Self::InvalidHandle => "An invalid handle value was provided.",
            Self::InvalidPointer => "An invalid pointer was provided.",
            Self::InvalidChromaType => "An invalid/unsupported VdpChromaType value was supplied.",
            Self::InvalidYCbCrFormat => "An invalid/unsupported VdpYCbCrFormat value was supplied.",
            Self::InvalidRgbaFormat => "An invalid/unsupported VdpRGBAFormat value was supplied.",
            Self::InvalidIndexedFormat => {
                "An invalid/unsupported VdpIndexedFormat value was supplied."
            }
            Self::InvalidColorStandard => {
                "An invalid/unsupported VdpColorStandard value was supplied."
            }
            Self::InvalidColorTableFormat => {
                "An invalid/unsupported VdpColorTableFormat value was supplied."
            }
            Self::InvalidBlendFactor => {
                "An invalid/unsupported VdpOutputSurfaceRenderBlendFactor value was supplied."
            }
            Self::InvalidBlendEquation => {
                "An invalid/unsupported VdpOutputSurfaceRenderBlendEquation value was supplied."
            }
            Self::InvalidFlag => "An invalid/unsupported flag value/combination was supplied.",
            Self::InvalidDecoderProfile => {
                "An invalid/unsupported VdpDecoderProfile value was supplied."
            }
            Self::InvalidVideoMixerFeature => {
                "An invalid/unsupported VdpVideoMixerFeature value was supplied."
            }
            Self::InvalidVideoMixerParameter => {
                "An invalid/unsupported VdpVideoMixerParameter value was supplied."
            }
            Self::InvalidVideoMixerAttribute => {
                "An invalid/unsupported VdpVideoMixerAttribute value was supplied."
            }
            Self::InvalidVideoMixerPictureStructure => {
                "An invalid/unsupported VdpVideoMixerPictureStructure value was supplied."
            }
            Self::InvalidFuncId => "An invalid/unsupported VdpFuncId value was supplied.",
            Self::InvalidSize => "The size of a supplied object does not match the object it is being used with.",
            Self::InvalidValue => "An invalid/unsupported value was supplied.",
            Self::InvalidStructVersion => {
                "An invalid/unsupported structure version was specified in a versioned structure."
            }
            Self::Resources => "The system does not have enough resources to complete the requested operation.",
            Self::HandleOverflow => "The set of handles is full.",
            Self::NoSuchContext => "A context has not been initialized.",
            Self::Error => "A catch-all error, used when no other error code applies.",
        }
    }
}

impl fmt::Display for VdpStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// VDPAU RGBA surface format (`VdpRGBAFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum VdpRGBAFormat {
    B8G8R8A8 = 0,
    R8G8B8A8 = 1,
    R10G10B10A2 = 2,
    B10G10R10A2 = 3,
    A8 = 4,
}

/// Picture structure for `VdpVideoMixer` (`VdpVideoMixerPictureStructure`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VdpVideoMixerPictureStructure {
    TopField = 0,
    BottomField = 1,
    #[default]
    Frame = 2,
}

/// Color adjustment parameters (`VdpProcamp`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VdpProcamp {
    pub struct_version: u32,
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub hue: f32,
}

/// Default ProcAmp parameters matching `procamp_default` in `picture.c`.
pub const PROCAMP_DEFAULT: VdpProcamp = VdpProcamp {
    struct_version: VDP_PROCAMP_VERSION,
    brightness: 0.0,
    contrast: 1.0,
    saturation: 1.0,
    hue: 0.0,
};

impl Default for VdpProcamp {
    fn default() -> Self {
        PROCAMP_DEFAULT
    }
}

/// Safe abstraction over VDPAU driver entry points (`vdp_t`).
pub trait VdpBackend: Send + Sync {
    fn get_error_string(&self, status: VdpStatus) -> &str {
        status.as_str()
    }

    fn video_surface_destroy(&self, surface: VdpVideoSurface) -> VdpStatus;

    fn output_surface_create(
        &self,
        device: VdpDevice,
        rgb_fmt: VdpRGBAFormat,
        width: u32,
        height: u32,
    ) -> Result<VdpOutputSurface, VdpStatus>;

    fn output_surface_destroy(&self, surface: VdpOutputSurface) -> VdpStatus;
}

/// VDPAU device pair (`struct vlc_vdp_device` / `vdpau_decoder_device_t`).
pub struct VlcVdpDevice {
    pub device: VdpDevice,
    pub backend: Arc<dyn VdpBackend>,
}

impl VlcVdpDevice {
    pub fn new(device: VdpDevice, backend: Arc<dyn VdpBackend>) -> Self {
        Self { device, backend }
    }

    pub fn get_error_string(&self, status: VdpStatus) -> &str {
        self.backend.get_error_string(status)
    }

    pub fn video_surface_destroy(&self, surface: VdpVideoSurface) -> VdpStatus {
        self.backend.video_surface_destroy(surface)
    }

    pub fn output_surface_create(
        &self,
        rgb_fmt: VdpRGBAFormat,
        width: u32,
        height: u32,
    ) -> Result<VdpOutputSurface, VdpStatus> {
        self.backend
            .output_surface_create(self.device, rgb_fmt, width, height)
    }

    pub fn output_surface_destroy(&self, surface: VdpOutputSurface) -> VdpStatus {
        self.backend.output_surface_destroy(surface)
    }
}

impl fmt::Debug for VlcVdpDevice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcVdpDevice")
            .field("device", &self.device)
            .finish()
    }
}

/// Decoder device type (`enum vlc_decoder_device_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DecoderDeviceType {
    None,
    Vdpau,
    Other,
}

/// Decoder device container (`struct vlc_decoder_device`).
#[derive(Debug)]
pub struct VlcDecoderDevice {
    pub device_type: DecoderDeviceType,
    pub opaque: Option<Arc<VlcVdpDevice>>,
}

impl VlcDecoderDevice {
    pub fn new_vdpau(vdp_device: Arc<VlcVdpDevice>) -> Self {
        Self {
            device_type: DecoderDeviceType::Vdpau,
            opaque: Some(vdp_device),
        }
    }

    pub fn new_other() -> Self {
        Self {
            device_type: DecoderDeviceType::Other,
            opaque: None,
        }
    }
}

/// Video context holding a reference to a decoder device (`struct vlc_video_context`).
#[derive(Debug)]
pub struct VlcVideoContext {
    device: Arc<VlcDecoderDevice>,
}

impl VlcVideoContext {
    pub fn new(device: Arc<VlcDecoderDevice>) -> Self {
        Self { device }
    }

    pub fn device(&self) -> &Arc<VlcDecoderDevice> {
        &self.device
    }
}

/// Extracts the VDPAU device handle from a decoder device (`GetVDPAUOpaqueDevice`).
pub fn get_vdpau_opaque_device(device: Option<&VlcDecoderDevice>) -> Option<Arc<VlcVdpDevice>> {
    let dev = device?;
    if dev.device_type != DecoderDeviceType::Vdpau {
        return None;
    }
    dev.opaque.as_ref().map(Arc::clone)
}

/// Extracts the VDPAU device handle from a video context (`GetVDPAUOpaqueContext`).
pub fn get_vdpau_opaque_context(vctx: Option<&VlcVideoContext>) -> Option<Arc<VlcVdpDevice>> {
    let ctx = vctx?;
    let dev = ctx.device();
    if dev.device_type == DecoderDeviceType::Vdpau {
        get_vdpau_opaque_device(Some(dev.as_ref()))
    } else {
        None
    }
}

/// Video format subset required by VDPAU output surface allocation (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub sar: VlcRational,
}

impl VideoFormat {
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            i_chroma: chroma,
            i_width: width,
            i_height: height,
            i_visible_width: width,
            i_visible_height: height,
            i_x_offset: 0,
            i_y_offset: 0,
            sar: VlcRational::new(1, 1),
        }
    }
}

/// Reference-counted VDPAU video surface frame (`vlc_vdp_video_frame_t`).
///
/// The underlying `VdpVideoSurface` is destroyed automatically via the VDPAU
/// backend when the last field sharing this frame is dropped.
#[derive(Debug)]
pub struct VlcVdpVideoFrame {
    pub surface: VdpVideoSurface,
    refs: AtomicUsize,
    device: Arc<VlcVdpDevice>,
}

impl VlcVdpVideoFrame {
    /// Returns the atomic reference count tracked on the frame.
    pub fn ref_count(&self) -> usize {
        self.refs.load(Ordering::Acquire)
    }
}

impl Drop for VlcVdpVideoFrame {
    fn drop(&mut self) {
        let err = self.device.video_surface_destroy(self.surface);
        if err != VdpStatus::Ok {
            eprintln!(
                "video surface destruction failure: {}",
                self.device.get_error_string(err)
            );
        }
    }
}

/// Per-field VDPAU picture context (`vlc_vdp_video_field_t`).
///
/// Multiple `VlcVdpVideoField` instances can share a single `VlcVdpVideoFrame`
/// (e.g. top/bottom fields or shallow picture copies). Cloning via `Clone` or
/// `vlc_vdp_video_copy` duplicates the field metadata while incrementing the
/// shared frame reference count and holding `vctx`.
#[derive(Debug)]
pub struct VlcVdpVideoField {
    pub vctx: Arc<VlcVideoContext>,
    pub frame: Arc<VlcVdpVideoFrame>,
    pub structure: VdpVideoMixerPictureStructure,
    pub procamp: VdpProcamp,
    pub sharpen: f32,
}

impl VlcVdpVideoField {
    /// Underlying VDPAU video surface handle.
    pub fn surface(&self) -> VdpVideoSurface {
        self.frame.surface
    }

    /// Current shared reference count of the underlying `VlcVdpVideoFrame`.
    pub fn ref_count(&self) -> usize {
        self.frame.ref_count()
    }

    /// Shallow copy matching `VideoSurfaceCopy` / `vlc_vdp_video_copy`.
    pub fn copy_field(&self) -> Self {
        self.frame.refs.fetch_add(1, Ordering::Relaxed);
        Self {
            vctx: Arc::clone(&self.vctx),
            frame: Arc::clone(&self.frame),
            structure: self.structure,
            procamp: self.procamp,
            sharpen: self.sharpen,
        }
    }
}

impl Clone for VlcVdpVideoField {
    fn clone(&self) -> Self {
        self.copy_field()
    }
}

impl Drop for VlcVdpVideoField {
    fn drop(&mut self) {
        // Mirrors `atomic_fetch_sub(&frame->refs, 1)` in `VideoSurfaceDestroy`;
        // `Arc<VlcVdpVideoFrame>::drop` handles destroying the underlying surface
        // once the final reference drops.
        self.frame.refs.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Wraps a VDPAU video surface into a VLC picture context (`vlc_vdp_video_create`).
pub fn vlc_vdp_video_create(
    vctx: &Arc<VlcVideoContext>,
    surface: VdpVideoSurface,
) -> VlcResult<VlcVdpVideoField> {
    let device = get_vdpau_opaque_context(Some(vctx.as_ref())).ok_or_else(|| {
        VlcError::InvalidArg("video context is not backed by a VDPAU device".to_string())
    })?;

    let frame = Arc::new(VlcVdpVideoFrame {
        surface,
        refs: AtomicUsize::new(1),
        device,
    });

    Ok(VlcVdpVideoField {
        vctx: Arc::clone(vctx),
        frame,
        structure: VdpVideoMixerPictureStructure::Frame,
        procamp: PROCAMP_DEFAULT,
        sharpen: 0.0,
    })
}

/// Attaches a VDPAU video surface as context of a VLC picture (`vlc_vdp_video_attach`).
///
/// Matches upstream preconditions: `pic.format.i_chroma == VLC_CODEC_VDPAU_VIDEO`
/// and `pic.context.is_none()`.
pub fn vlc_vdp_video_attach(
    vctx: &Arc<VlcVideoContext>,
    surface: VdpVideoSurface,
    pic: &mut Picture,
) -> VdpStatus {
    let Ok(field) = vlc_vdp_video_create(vctx, surface) else {
        return VdpStatus::Resources;
    };

    assert_eq!(pic.format.i_chroma, VLC_CODEC_VDPAU_VIDEO);
    assert!(pic.context.is_none());
    pic.context = Some(PictureContext::VdpVideoField(field));
    VdpStatus::Ok
}

/// Destroys a VDPAU video surface field context (`vlc_vdp_video_destroy`).
pub fn vlc_vdp_video_destroy(field: VlcVdpVideoField) {
    drop(field);
}

/// Performs a shallow copy of a VDPAU video surface context (`vlc_vdp_video_copy`).
pub fn vlc_vdp_video_copy(fold: &VlcVdpVideoField) -> VlcVdpVideoField {
    fold.copy_field()
}

/// VDPAU RGBA output surface private state (`vlc_vdp_output_surface_t`).
///
/// Dropping this handle destroys the VDPAU output surface and releases `vctx`,
/// matching `vlc_vdp_output_surface_destroy`.
#[derive(Debug)]
pub struct VlcVdpOutputSurface {
    pub surface: VdpOutputSurface,
    pub vctx: Arc<VlcVideoContext>,
    pub gl_nv_surface: isize,
}

impl Drop for VlcVdpOutputSurface {
    fn drop(&mut self) {
        if let Some(device) = get_vdpau_opaque_context(Some(self.vctx.as_ref())) {
            let _ = device.output_surface_destroy(self.surface);
        }
    }
}

/// Picture context payload (`picture_context_t`).
#[derive(Debug, Clone)]
pub enum PictureContext {
    VdpVideoField(VlcVdpVideoField),
}

/// Picture buffer representation (`picture_t`) for VDPAU video and output surfaces.
#[derive(Debug)]
pub struct Picture {
    pub format: VideoFormat,
    pub context: Option<PictureContext>,
    pub output_surface: Option<VlcVdpOutputSurface>,
}

impl Picture {
    pub fn new(format: VideoFormat) -> Self {
        Self {
            format,
            context: None,
            output_surface: None,
        }
    }

    pub fn video_field(&self) -> Option<&VlcVdpVideoField> {
        match self.context.as_ref()? {
            PictureContext::VdpVideoField(field) => Some(field),
        }
    }

    pub fn video_field_mut(&mut self) -> Option<&mut VlcVdpVideoField> {
        match self.context.as_mut()? {
            PictureContext::VdpVideoField(field) => Some(field),
        }
    }
}

/// Allocates a single VDPAU output surface picture (`vlc_vdp_output_surface_create`).
pub fn vlc_vdp_output_surface_create(
    vctx: &Arc<VlcVideoContext>,
    rgb_fmt: VdpRGBAFormat,
    fmt: &VideoFormat,
) -> Option<Picture> {
    let device = get_vdpau_opaque_context(Some(vctx.as_ref()))?;
    let surface = device
        .output_surface_create(rgb_fmt, fmt.i_visible_width, fmt.i_visible_height)
        .ok()?;

    let sys = VlcVdpOutputSurface {
        surface,
        vctx: Arc::clone(vctx),
        gl_nv_surface: 0,
    };

    let mut pic = Picture::new(*fmt);
    pic.output_surface = Some(sys);
    Some(pic)
}

/// Pool of pre-allocated `Picture` buffers (`picture_pool_t`).
#[derive(Debug)]
pub struct PicturePool {
    capacity: usize,
    available: Mutex<Vec<Picture>>,
}

impl PicturePool {
    /// Creates a pool from an existing non-empty vector of pictures (`picture_pool_New`).
    pub fn new(pics: Vec<Picture>) -> Option<Self> {
        if pics.is_empty() {
            return None;
        }
        let capacity = pics.len();
        Some(Self {
            capacity,
            available: Mutex::new(pics),
        })
    }

    /// Total number of pictures managed by this pool.
    pub fn len(&self) -> usize {
        self.capacity
    }

    /// Whether the pool has zero capacity.
    pub fn is_empty(&self) -> bool {
        self.capacity == 0
    }

    /// Number of pictures currently available for checkout.
    pub fn available_count(&self) -> usize {
        self.available.lock().map(|g| g.len()).unwrap_or(0)
    }

    /// Acquires a picture from the pool (`picture_pool_Get`).
    pub fn get(&self) -> Option<Picture> {
        self.available.lock().ok()?.pop()
    }

    /// Returns a picture back to the pool.
    pub fn release(&self, pic: Picture) -> VlcResult<()> {
        let mut guard = self
            .available
            .lock()
            .map_err(|_| VlcError::Generic("picture pool lock poisoned".to_string()))?;
        if guard.len() >= self.capacity {
            return Err(VlcError::InvalidArg(
                "picture pool is already at full capacity".to_string(),
            ));
        }
        guard.push(pic);
        Ok(())
    }
}

/// Creates a pool of VDPAU RGBA output surface pictures (`vlc_vdp_output_pool_create`).
///
/// Attempts to allocate `requested_count` output surfaces, stopping early if
/// surface allocation fails. Returns `None` if zero surfaces could be created.
pub fn vlc_vdp_output_pool_create(
    vctx: &Arc<VlcVideoContext>,
    rgb_fmt: VdpRGBAFormat,
    fmt: &VideoFormat,
    requested_count: usize,
) -> Option<PicturePool> {
    let mut pics = Vec::with_capacity(requested_count);

    while pics.len() < requested_count {
        match vlc_vdp_output_surface_create(vctx, rgb_fmt, fmt) {
            Some(pic) => pics.push(pic),
            None => break,
        }
    }

    if pics.is_empty() {
        return None;
    }

    PicturePool::new(pics)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU32;

    struct MockVdpBackend {
        max_output_surfaces: usize,
        next_output_id: AtomicU32,
        live_output_surfaces: AtomicUsize,
        destroyed_video_surfaces: Mutex<Vec<VdpVideoSurface>>,
        destroyed_output_surfaces: Mutex<Vec<VdpOutputSurface>>,
    }

    impl MockVdpBackend {
        fn new(max_output_surfaces: usize) -> Arc<Self> {
            Arc::new(Self {
                max_output_surfaces,
                next_output_id: AtomicU32::new(100),
                live_output_surfaces: AtomicUsize::new(0),
                destroyed_video_surfaces: Mutex::new(Vec::new()),
                destroyed_output_surfaces: Mutex::new(Vec::new()),
            })
        }
    }

    impl VdpBackend for MockVdpBackend {
        fn video_surface_destroy(&self, surface: VdpVideoSurface) -> VdpStatus {
            self.destroyed_video_surfaces.lock().unwrap().push(surface);
            VdpStatus::Ok
        }

        fn output_surface_create(
            &self,
            _device: VdpDevice,
            _rgb_fmt: VdpRGBAFormat,
            width: u32,
            height: u32,
        ) -> Result<VdpOutputSurface, VdpStatus> {
            if width == 0 || height == 0 {
                return Err(VdpStatus::InvalidSize);
            }
            let current = self.live_output_surfaces.load(Ordering::SeqCst);
            if current >= self.max_output_surfaces {
                return Err(VdpStatus::Resources);
            }
            self.live_output_surfaces.fetch_add(1, Ordering::SeqCst);
            Ok(self.next_output_id.fetch_add(1, Ordering::SeqCst))
        }

        fn output_surface_destroy(&self, surface: VdpOutputSurface) -> VdpStatus {
            self.live_output_surfaces.fetch_sub(1, Ordering::SeqCst);
            self.destroyed_output_surfaces.lock().unwrap().push(surface);
            VdpStatus::Ok
        }
    }

    fn make_vdpau_vctx(backend: Arc<dyn VdpBackend>) -> Arc<VlcVideoContext> {
        let vdp_dev = Arc::new(VlcVdpDevice::new(1, backend));
        let dec_dev = Arc::new(VlcDecoderDevice::new_vdpau(vdp_dev));
        Arc::new(VlcVideoContext::new(dec_dev))
    }

    #[test]
    fn procamp_defaults_and_constants() {
        assert_eq!(VLC_CODEC_VDPAU_VIDEO, VlcFourcc::from_bytes(*b"VDVY"));
        assert_eq!(VLC_CODEC_VDPAU_OUTPUT, VlcFourcc::from_bytes(*b"VDOR"));
        assert_eq!(PROCAMP_DEFAULT.struct_version, VDP_PROCAMP_VERSION);
        assert_eq!(PROCAMP_DEFAULT.brightness, 0.0);
        assert_eq!(PROCAMP_DEFAULT.contrast, 1.0);
        assert_eq!(PROCAMP_DEFAULT.saturation, 1.0);
        assert_eq!(PROCAMP_DEFAULT.hue, 0.0);
        assert_eq!(VdpStatus::Ok.as_str(), "No error.");
    }

    #[test]
    fn video_surface_shared_copy_and_destruction() {
        let backend = MockVdpBackend::new(4);
        let vctx = make_vdpau_vctx(backend.clone());

        let field = vlc_vdp_video_create(&vctx, 42).expect("create should succeed");
        assert_eq!(field.surface(), 42);
        assert_eq!(field.structure, VdpVideoMixerPictureStructure::Frame);
        assert_eq!(field.procamp, PROCAMP_DEFAULT);
        assert_eq!(field.sharpen, 0.0);
        assert_eq!(field.ref_count(), 1);

        let mut field_copy = vlc_vdp_video_copy(&field);
        field_copy.structure = VdpVideoMixerPictureStructure::TopField;
        field_copy.sharpen = 0.5;
        assert_eq!(field.ref_count(), 2);
        assert_eq!(field_copy.ref_count(), 2);
        assert_eq!(field.structure, VdpVideoMixerPictureStructure::Frame);

        vlc_vdp_video_destroy(field);
        assert_eq!(field_copy.ref_count(), 1);
        assert!(backend.destroyed_video_surfaces.lock().unwrap().is_empty());

        vlc_vdp_video_destroy(field_copy);
        assert_eq!(
            backend.destroyed_video_surfaces.lock().unwrap().as_slice(),
            &[42]
        );
    }

    #[test]
    fn video_attach_handles_valid_and_non_vdpau_contexts() {
        let backend = MockVdpBackend::new(2);
        let vctx = make_vdpau_vctx(backend.clone());
        let mut pic = Picture::new(VideoFormat::new(VLC_CODEC_VDPAU_VIDEO, 1920, 1080));

        assert_eq!(vlc_vdp_video_attach(&vctx, 77, &mut pic), VdpStatus::Ok);
        assert_eq!(pic.video_field().unwrap().surface(), 77);
        drop(pic);
        assert_eq!(
            backend.destroyed_video_surfaces.lock().unwrap().as_slice(),
            &[77]
        );

        let non_vdpau_ctx = Arc::new(VlcVideoContext::new(Arc::new(VlcDecoderDevice::new_other())));
        let mut pic2 = Picture::new(VideoFormat::new(VLC_CODEC_VDPAU_VIDEO, 1280, 720));
        assert_eq!(
            vlc_vdp_video_attach(&non_vdpau_ctx, 88, &mut pic2),
            VdpStatus::Resources
        );
        assert!(pic2.context.is_none());
    }

    #[test]
    fn output_pool_partial_allocation_and_cleanup() {
        let backend = MockVdpBackend::new(2);
        let vctx = make_vdpau_vctx(backend.clone());
        let fmt = VideoFormat::new(VLC_CODEC_VDPAU_OUTPUT, 1920, 1080);

        // Zero requested surfaces yields None.
        assert!(vlc_vdp_output_pool_create(&vctx, VdpRGBAFormat::B8G8R8A8, &fmt, 0).is_none());

        // Backend caps at 2 output surfaces out of 5 requested.
        let pool = vlc_vdp_output_pool_create(&vctx, VdpRGBAFormat::B8G8R8A8, &fmt, 5)
            .expect("partial pool should succeed");
        assert_eq!(pool.len(), 2);
        assert_eq!(pool.available_count(), 2);
        assert_eq!(backend.live_output_surfaces.load(Ordering::SeqCst), 2);

        let pic = pool.get().expect("acquire picture");
        assert_eq!(pool.available_count(), 1);
        assert_eq!(pic.output_surface.as_ref().unwrap().gl_nv_surface, 0);
        pool.release(pic).expect("release picture");
        assert_eq!(pool.available_count(), 2);

        drop(pool);
        assert_eq!(backend.live_output_surfaces.load(Ordering::SeqCst), 0);
        assert_eq!(backend.destroyed_output_surfaces.lock().unwrap().len(), 2);

        // Zero-capacity backend returns None.
        let zero_backend = MockVdpBackend::new(0);
        let zero_vctx = make_vdpau_vctx(zero_backend);
        assert!(
            vlc_vdp_output_pool_create(&zero_vctx, VdpRGBAFormat::B8G8R8A8, &fmt, 3).is_none()
        );
    }
}
