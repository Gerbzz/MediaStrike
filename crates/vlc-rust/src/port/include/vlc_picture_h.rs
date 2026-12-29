//! Pure-Rust port of `videolan/vlc` `include/vlc_picture.h` (and inline/core picture contracts).
//!
//! Upstream source: `include/vlc_picture.h` (~558 LOC)
//! Copyright (C) 1999 - 2009 VLC authors and VideoLAN
//! Authors: Vincent Seguin, Samuel Hocevar, Olivier Aubert
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), matching upstream VideoLAN VLC provenance.

use std::any::Any;
use std::collections::VecDeque;
use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Maximum number of planes supported by video output (`VOUT_MAX_PLANES`).
pub const VOUT_MAX_PLANES: usize = 5;

/// Maximum number of planes for a picture (`PICTURE_PLANE_MAX`).
pub const PICTURE_PLANE_MAX: usize = VOUT_MAX_PLANES;

/// Maximum software picture buffer allocation size (256 MiB: 8K * 8K * 4).
pub const PICTURE_SW_SIZE_MAX: usize = 1usize << 28;

/// Plane index for luma (`Y_PLANE`).
pub const Y_PLANE: usize = 0;
/// Plane index for Cb chroma (`U_PLANE`).
pub const U_PLANE: usize = 1;
/// Plane index for Cr chroma (`V_PLANE`).
pub const V_PLANE: usize = 2;
/// Plane index for alpha (`A_PLANE`).
pub const A_PLANE: usize = 3;

/// Plane indices enum mirroring the anonymous C enum (`Y_PLANE..=A_PLANE`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlaneIndex {
    Y = Y_PLANE,
    U = U_PLANE,
    V = V_PLANE,
    A = A_PLANE,
}

/// Description of a planar graphic field (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Plane {
    /// Backing storage for the plane's pixels (`p_pixels`).
    pub pixels: Vec<u8>,
    /// Number of lines, including margins (`i_lines`).
    pub lines: usize,
    /// Number of bytes in a line, including margins (`i_pitch`).
    pub pitch: usize,
    /// Size of a macropixel in bytes, defaults to 1 (`i_pixel_pitch`).
    pub pixel_pitch: usize,
    /// Number of visible lines (`i_visible_lines`).
    pub visible_lines: usize,
    /// Number of bytes for visible pixels in a line (`i_visible_pitch`).
    pub visible_pitch: usize,
}

impl Plane {
    /// Creates an empty, unallocated plane.
    pub fn empty() -> Self {
        Self::default()
    }

    /// Creates a zero-initialized plane with the given geometry.
    pub fn allocated(
        lines: usize,
        pitch: usize,
        pixel_pitch: usize,
        visible_lines: usize,
        visible_pitch: usize,
    ) -> VlcResult<Self> {
        let total = lines.checked_mul(pitch).ok_or(VlcError::NoMem)?;
        if total >= PICTURE_SW_SIZE_MAX {
            return Err(VlcError::NoMem);
        }
        Ok(Self {
            pixels: vec![0u8; total],
            lines,
            pitch,
            pixel_pitch,
            visible_lines,
            visible_pitch,
        })
    }

    /// Total byte size required by `lines * pitch`.
    pub fn required_bytes(&self) -> Option<usize> {
        self.lines.checked_mul(self.pitch)
    }

    /// Copies pixels from `src` into `self` (`plane_CopyPixels`).
    ///
    /// Copies only the overlapping visible region `min(visible_pitch) x min(visible_lines)`.
    /// Uses a single contiguous copy when pitches match and margins are less than 2x visible pitch.
    pub fn copy_pixels(&mut self, src: &Self) -> VlcResult<()> {
        let width = self.visible_pitch.min(src.visible_pitch);
        let height = self.visible_lines.min(src.visible_lines);
        if width == 0 || height == 0 {
            return Ok(());
        }

        if src.pitch == self.pitch && src.pitch < 2usize.saturating_mul(src.visible_pitch) {
            let copy_len = src.pitch.checked_mul(height).ok_or_else(|| {
                VlcError::InvalidArg("plane copy byte length overflow".to_string())
            })?;
            if src.pixels.len() < copy_len || self.pixels.len() < copy_len {
                return Err(VlcError::InvalidArg(
                    "plane pixel buffer smaller than pitch * visible_lines".to_string(),
                ));
            }
            self.pixels[..copy_len].copy_from_slice(&src.pixels[..copy_len]);
        } else {
            for line in 0..height {
                let src_off = line.checked_mul(src.pitch).ok_or_else(|| {
                    VlcError::InvalidArg("source plane offset overflow".to_string())
                })?;
                let dst_off = line.checked_mul(self.pitch).ok_or_else(|| {
                    VlcError::InvalidArg("destination plane offset overflow".to_string())
                })?;
                let src_end = src_off.checked_add(width).ok_or_else(|| {
                    VlcError::InvalidArg("source plane line end overflow".to_string())
                })?;
                let dst_end = dst_off.checked_add(width).ok_or_else(|| {
                    VlcError::InvalidArg("destination plane line end overflow".to_string())
                })?;
                if src_end > src.pixels.len() || dst_end > self.pixels.len() {
                    return Err(VlcError::InvalidArg(
                        "plane pixel buffer out of bounds during line copy".to_string(),
                    ));
                }
                self.pixels[dst_off..dst_end].copy_from_slice(&src.pixels[src_off..src_end]);
            }
        }
        Ok(())
    }
}

/// Standalone alias matching `plane_CopyPixels`.
pub fn plane_copy_pixels(dst: &mut Plane, src: &Plane) -> VlcResult<()> {
    dst.copy_pixels(src)
}

/// Decoder device handle (`vlc_decoder_device`).
#[derive(Debug, Clone)]
pub struct VlcDecoderDevice {
    pub name: String,
    pub device_type: Option<VlcVideoContextType>,
}

impl VlcDecoderDevice {
    pub fn new(name: impl Into<String>, device_type: Option<VlcVideoContextType>) -> Arc<Self> {
        Arc::new(Self {
            name: name.into(),
            device_type,
        })
    }
}

/// Decoder device type (`enum vlc_video_context_type`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcVideoContextType {
    Vaapi = 1,
    Vdpau = 2,
    Dxva2 = 3,
    D3d11va = 4,
    Awindow = 5,
    Nvdec = 6,
    Cvpx = 7,
    Mmal = 8,
    GstDecode = 9,
}

/// Destruction hook for `VlcVideoContext` private data (`struct vlc_video_context_operations`).
pub type VideoContextDestroyFn = Arc<dyn Fn(&mut dyn Any) + Send + Sync>;

/// Operations table for `vlc_video_context` (`struct vlc_video_context_operations`).
#[derive(Clone, Default)]
pub struct VlcVideoContextOperations {
    pub destroy: Option<VideoContextDestroyFn>,
}

impl fmt::Debug for VlcVideoContextOperations {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcVideoContextOperations")
            .field("has_destroy", &self.destroy.is_some())
            .finish()
    }
}

/// Hardware/decoder video context (`vlc_video_context`).
pub struct VlcVideoContext {
    device: Option<Arc<VlcDecoderDevice>>,
    context_type: VlcVideoContextType,
    private_size: usize,
    private_data: Option<Mutex<Box<dyn Any + Send + Sync>>>,
    ops: VlcVideoContextOperations,
}

impl fmt::Debug for VlcVideoContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcVideoContext")
            .field("context_type", &self.context_type)
            .field("private_size", &self.private_size)
            .field("has_device", &self.device.is_some())
            .field("has_private", &self.private_data.is_some())
            .finish()
    }
}

impl Drop for VlcVideoContext {
    fn drop(&mut self) {
        if let (Some(destroy), Some(priv_mutex)) = (&self.ops.destroy, &self.private_data) {
            if let Ok(mut guard) = priv_mutex.lock() {
                destroy(guard.as_mut());
            }
        }
    }
}

impl VlcVideoContext {
    /// Creates a new reference-counted video context (`vlc_video_context_Create`).
    pub fn create<T: Any + Send + Sync>(
        device: Option<Arc<VlcDecoderDevice>>,
        private_type: VlcVideoContextType,
        private_data: Option<T>,
        ops: VlcVideoContextOperations,
    ) -> Arc<Self> {
        let private_size = if private_data.is_some() {
            std::mem::size_of::<T>()
        } else {
            0
        };
        let boxed = private_data.map(|d| Mutex::new(Box::new(d) as Box<dyn Any + Send + Sync>));
        Arc::new(Self {
            device,
            context_type: private_type,
            private_size,
            private_data: boxed,
            ops,
        })
    }

    /// Creates an empty video context with no private payload.
    pub fn create_empty(
        device: Option<Arc<VlcDecoderDevice>>,
        private_type: VlcVideoContextType,
    ) -> Arc<Self> {
        Arc::new(Self {
            device,
            context_type: private_type,
            private_size: 0,
            private_data: None,
            ops: VlcVideoContextOperations::default(),
        })
    }

    /// Increments the reference count (`vlc_video_context_Hold`).
    pub fn hold(self: &Arc<Self>) -> Arc<Self> {
        Arc::clone(self)
    }

    /// Decrements the reference count (`vlc_video_context_Release`).
    pub fn release(ctx: Arc<Self>) {
        drop(ctx);
    }

    /// Returns the video context type (`vlc_video_context_GetType`).
    pub fn get_type(&self) -> VlcVideoContextType {
        self.context_type
    }

    /// Returns the declared private payload byte size.
    pub fn private_size(&self) -> usize {
        self.private_size
    }

    /// Runs `f` with a shared reference to typed private data if the type matches
    /// (`vlc_video_context_GetPrivate`).
    pub fn with_private<T: Any + Send + Sync, R>(
        &self,
        expected_type: VlcVideoContextType,
        f: impl FnOnce(&T) -> R,
    ) -> Option<R> {
        if self.context_type != expected_type {
            return None;
        }
        let guard = self.private_data.as_ref()?.lock().ok()?;
        guard.downcast_ref::<T>().map(f)
    }

    /// Runs `f` with a mutable reference to typed private data if the type matches.
    pub fn with_private_mut<T: Any + Send + Sync, R>(
        &self,
        expected_type: VlcVideoContextType,
        f: impl FnOnce(&mut T) -> R,
    ) -> Option<R> {
        if self.context_type != expected_type {
            return None;
        }
        let mut guard = self.private_data.as_ref()?.lock().ok()?;
        guard.downcast_mut::<T>().map(f)
    }

    /// Holds and returns the decoder device used by this context (`vlc_video_context_HoldDevice`).
    pub fn hold_device(&self) -> Option<Arc<VlcDecoderDevice>> {
        self.device.as_ref().map(Arc::clone)
    }
}

/// Trait representing picture format-specific context (`picture_context_t`).
pub trait PictureContextOps: Send + Sync + fmt::Debug {
    /// Returns the attached video context, if any (`context->vctx`).
    fn video_context(&self) -> Option<&Arc<VlcVideoContext>>;

    /// Shallowly or deeply clones this context for `picture_Clone` / `picture_CopyPixels`
    /// (`context->copy`).
    fn copy_context(&self) -> Box<dyn PictureContextOps>;
}

/// Default concrete picture context (`picture_context_t`).
#[derive(Debug, Clone)]
pub struct PictureContext {
    pub vctx: Option<Arc<VlcVideoContext>>,
}

impl PictureContext {
    pub fn new(vctx: Option<Arc<VlcVideoContext>>) -> Self {
        Self { vctx }
    }
}

impl PictureContextOps for PictureContext {
    fn video_context(&self) -> Option<&Arc<VlcVideoContext>> {
        self.vctx.as_ref()
    }

    fn copy_context(&self) -> Box<dyn PictureContextOps> {
        Box::new(self.clone())
    }
}

/// Backing buffer descriptor (`picture_buffer_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PictureBuffer {
    pub fd: Option<i32>,
    pub data: Vec<u8>,
    pub size: usize,
    pub offset: usize,
}

/// Picture orientation (`video_orientation_t`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    TopLeft = 0,
    TopRight = 1,
    BottomLeft = 2,
    BottomRight = 3,
    LeftTop = 4,
    LeftBottom = 5,
    RightTop = 6,
    RightBottom = 7,
}

/// Self-contained video format description (`video_format_t` / `video_frame_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub orientation: VideoOrientation,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc(0),
            width: 0,
            height: 0,
            x_offset: 0,
            y_offset: 0,
            visible_width: 0,
            visible_height: 0,
            sar_num: 1,
            sar_den: 1,
            frame_rate: 0,
            frame_rate_base: 1,
            orientation: VideoOrientation::TopLeft,
        }
    }
}

/// Alias matching `typedef video_format_t video_frame_format_t`.
pub type VideoFrameFormat = VideoFormat;

impl VideoFormat {
    /// Initializes a `VideoFormat` with the given chroma (`video_format_Init`).
    pub fn init(chroma: VlcFourcc) -> Self {
        Self {
            chroma,
            ..Self::default()
        }
    }

    /// Populates dimensions and normalized SAR (`video_format_Setup`).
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
        self.visible_width = if visible_width > 0 { visible_width } else { width };
        self.visible_height = if visible_height > 0 { visible_height } else { height };
        self.x_offset = 0;
        self.y_offset = 0;
        if sar_num > 0 && sar_den > 0 {
            let g = gcd_u32(sar_num, sar_den);
            self.sar_num = sar_num / g;
            self.sar_den = sar_den / g;
        } else {
            self.sar_num = 1;
            self.sar_den = 1;
        }
    }

    /// Copies crop parameters from `src` (`video_format_CopyCrop`).
    pub fn copy_crop(&mut self, src: &Self) {
        self.x_offset = src.x_offset;
        self.y_offset = src.y_offset;
        self.visible_width = src.visible_width;
        self.visible_height = src.visible_height;
    }
}

/// Ancillary identifier (`vlc_ancillary_id`).
pub type VlcAncillaryId = u32;

/// Constructs a 4-byte ancillary ID (`VLC_ANCILLARY_ID`).
pub const fn vlc_ancillary_id(a: u8, b: u8, c: u8, d: u8) -> VlcAncillaryId {
    VlcFourcc::from_bytes([a, b, c, d]).0
}

/// Reference-counted opaque ancillary data (`struct vlc_ancillary`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcAncillary {
    pub id: VlcAncillaryId,
    pub data: Vec<u8>,
}

impl VlcAncillary {
    pub fn new(id: VlcAncillaryId, data: Vec<u8>) -> Arc<Self> {
        Arc::new(Self { id, data })
    }

    pub fn data(&self) -> &[u8] {
        &self.data
    }
}

/// Array of attached ancillaries (`vlc_ancillary_array`), preserving insertion order
/// with last-write-wins precedence per `VlcAncillaryId`.
#[derive(Debug, Clone, Default)]
pub struct VlcAncillaryArray {
    items: Vec<Arc<VlcAncillary>>,
}

impl VlcAncillaryArray {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Clears all ancillaries (`vlc_ancillary_array_Clear`).
    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Inserts or replaces an ancillary by ID (`vlc_ancillary_array_Insert`).
    pub fn insert(&mut self, ancillary: Arc<VlcAncillary>) {
        if let Some(existing) = self.items.iter_mut().find(|a| a.id == ancillary.id) {
            *existing = ancillary;
        } else {
            self.items.push(ancillary);
        }
    }

    /// Looks up an ancillary by ID (`vlc_ancillary_array_Get`).
    pub fn get(&self, id: VlcAncillaryId) -> Option<&Arc<VlcAncillary>> {
        self.items.iter().find(|a| a.id == id)
    }

    /// Merges all ancillaries from `src` into `self` (`vlc_ancillary_array_Merge`).
    /// On ID conflict, `src` takes precedence.
    pub fn merge(&mut self, src: &Self) {
        for item in &src.items {
            self.insert(Arc::clone(item));
        }
    }

    /// Merges `src` into `self` and clears `src` (`vlc_ancillary_array_MergeAndClear`).
    pub fn merge_and_clear(&mut self, src: &mut Self) {
        if self.items.is_empty() {
            std::mem::swap(&mut self.items, &mut src.items);
        } else {
            self.merge(src);
            src.clear();
        }
    }
}

/// Plane descriptor inside `PictureResource`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PicturePlaneResource {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
}

/// Resource descriptor for creating a picture from caller-supplied planes (`picture_resource_t`).
#[derive(Default)]
pub struct PictureResource {
    pub planes: [PicturePlaneResource; PICTURE_PLANE_MAX],
    pub destroy_cb: Option<Box<dyn Fn(&mut Picture) + Send + Sync>>,
}

impl fmt::Debug for PictureResource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PictureResource")
            .field("planes", &self.planes)
            .field("has_destroy_cb", &self.destroy_cb.is_some())
            .finish()
    }
}

/// Plane sampling description used by `picture_Setup`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct ChromaPlaneDesc {
    w: VlcRational,
    h: VlcRational,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct ChromaDescription {
    plane_count: usize,
    pixel_size: usize,
    planes: [ChromaPlaneDesc; PICTURE_PLANE_MAX],
}

const fn plane_desc(wn: u32, wd: u32, hn: u32, hd: u32) -> ChromaPlaneDesc {
    ChromaPlaneDesc {
        w: VlcRational::new(wn, wd),
        h: VlcRational::new(hn, hd),
    }
}

fn get_chroma_description(chroma: VlcFourcc) -> Option<ChromaDescription> {
    const ONE: ChromaPlaneDesc = plane_desc(1, 1, 1, 1);
    const HALF_WH: ChromaPlaneDesc = plane_desc(1, 2, 1, 2);
    const HALF_W: ChromaPlaneDesc = plane_desc(1, 2, 1, 1);
    const ZERO: ChromaPlaneDesc = plane_desc(0, 1, 0, 1);

    let b = chroma.to_bytes();
    match &b {
        b"I420" | b"IYUV" | b"YV12" | b"J420" => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            planes: [ONE, HALF_WH, HALF_WH, ZERO, ZERO],
        }),
        b"NV12" | b"NV21" => Some(ChromaDescription {
            plane_count: 2,
            pixel_size: 1,
            planes: [ONE, plane_desc(1, 1, 1, 2), ZERO, ZERO, ZERO],
        }),
        b"I422" | b"J422" => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            planes: [ONE, HALF_W, HALF_W, ZERO, ZERO],
        }),
        b"I444" | b"J444" => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            planes: [ONE, ONE, ONE, ZERO, ZERO],
        }),
        b"YUVA" | b"I42A" => Some(ChromaDescription {
            plane_count: 4,
            pixel_size: 1,
            planes: [
                ONE,
                if &b == b"YUVA" { ONE } else { HALF_WH },
                if &b == b"YUVA" { ONE } else { HALF_WH },
                ONE,
                ZERO,
            ],
        }),
        b"YUY2" | b"YUYV" | b"UYVY" | b"YVYU" => Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 2,
            planes: [ONE, ZERO, ZERO, ZERO, ZERO],
        }),
        b"RGB2" | b"RV24" => Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 3,
            planes: [ONE, ZERO, ZERO, ZERO, ZERO],
        }),
        b"RGBA" | b"BGRA" | b"ARGB" | b"ABGR" | b"RGBX" | b"BGRX" | b"XRGB" | b"XBGR"
        | b"RV32" => Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 4,
            planes: [ONE, ZERO, ZERO, ZERO, ZERO],
        }),
        b"GREY" | b"Y800" => Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 1,
            planes: [ONE, ZERO, ZERO, ZERO, ZERO],
        }),
        b"I0AL" | b"I09L" | b"I0BL" | b"I0CL" | b"P010" => {
            if &b == b"P010" {
                Some(ChromaDescription {
                    plane_count: 2,
                    pixel_size: 2,
                    planes: [ONE, plane_desc(1, 1, 1, 2), ZERO, ZERO, ZERO],
                })
            } else {
                Some(ChromaDescription {
                    plane_count: 3,
                    pixel_size: 2,
                    planes: [ONE, HALF_WH, HALF_WH, ZERO, ZERO],
                })
            }
        }
        _ => None,
    }
}

const fn gcd_u32(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    if a == 0 { 1 } else { a }
}

const fn gcd_usize(mut a: usize, mut b: usize) -> usize {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    if a == 0 { 1 } else { a }
}

const fn lcm_usize(a: usize, b: usize) -> usize {
    let g = gcd_usize(a, b);
    (a / g).saturating_mul(b)
}

/// Video picture (`struct picture_t`).
#[derive(Debug)]
pub struct Picture {
    /// Properties of the picture (`format`).
    pub format: VideoFrameFormat,
    /// Description of the planes (`p`).
    pub planes: [Plane; PICTURE_PLANE_MAX],
    /// Number of allocated planes (`i_planes`).
    pub i_planes: usize,

    /// Display timestamp (`date`).
    pub date: VlcTick,
    /// Force display (`b_force`).
    pub b_force: bool,
    /// Still picture flag (`b_still`).
    pub b_still: bool,

    /// Whether the frame is progressive (`b_progressive`).
    pub b_progressive: bool,
    /// Which field is first (`b_top_field_first`).
    pub b_top_field_first: bool,
    /// Left eye (`true`) or right eye (`false`) in multiview (`b_multiview_left_eye`).
    pub b_multiview_left_eye: bool,
    /// Number of displayed fields (`i_nb_fields`).
    pub i_nb_fields: u32,
    /// Video format-specific context (`context`).
    pub context: Option<Box<dyn PictureContextOps>>,

    /// Attached ancillaries.
    ancillaries: VlcAncillaryArray,
    /// Optional backing buffer metadata (`p_sys` for software-allocated pictures).
    pub buffer_info: Option<PictureBuffer>,
    /// Next picture in an inline FIFO chain (`p_next`).
    pub p_next: Option<Box<Picture>>,
    /// Atomic reference counter (`refs`).
    refs: AtomicUsize,
}

impl Default for Picture {
    fn default() -> Self {
        Self {
            format: VideoFormat::default(),
            planes: std::array::from_fn(|_| Plane::empty()),
            i_planes: 0,
            date: VLC_TICK_INVALID,
            b_force: false,
            b_still: false,
            b_progressive: false,
            b_top_field_first: false,
            b_multiview_left_eye: false,
            i_nb_fields: 2,
            context: None,
            ancillaries: VlcAncillaryArray::new(),
            buffer_info: None,
            p_next: None,
            refs: AtomicUsize::new(1),
        }
    }
}

impl Picture {
    /// Creates a new picture from basic parameters (`picture_New`).
    pub fn new(
        chroma: VlcFourcc,
        width: u32,
        height: u32,
        sar_num: u32,
        sar_den: u32,
    ) -> VlcResult<Self> {
        let mut fmt = VideoFormat::init(VlcFourcc(0));
        fmt.setup(chroma, width, height, width, height, sar_num, sar_den);
        Self::from_format(&fmt)
    }

    /// Creates a new picture using the given `VideoFormat` (`picture_NewFromFormat`).
    pub fn from_format(fmt: &VideoFormat) -> VlcResult<Self> {
        let mut pic = Self::default();
        pic.setup(fmt)?;

        if pic.i_planes == 0 {
            return Ok(pic);
        }

        let mut total_size: usize = 0;
        let mut plane_sizes = [0usize; PICTURE_PLANE_MAX];
        for i in 0..pic.i_planes {
            let plane_bytes = pic.planes[i]
                .lines
                .checked_mul(pic.planes[i].pitch)
                .ok_or(VlcError::NoMem)?;
            total_size = total_size.checked_add(plane_bytes).ok_or(VlcError::NoMem)?;
            plane_sizes[i] = plane_bytes;
        }

        if total_size >= PICTURE_SW_SIZE_MAX {
            return Err(VlcError::NoMem);
        }

        for i in 0..pic.i_planes {
            pic.planes[i].pixels = vec![0u8; plane_sizes[i]];
        }

        pic.buffer_info = Some(PictureBuffer {
            fd: None,
            data: Vec::new(),
            size: total_size,
            offset: 0,
        });

        Ok(pic)
    }

    /// Creates a new picture using caller-provided plane resources (`picture_NewFromResource`).
    pub fn from_resource(fmt: &VideoFormat, res: &PictureResource) -> VlcResult<Self> {
        let mut pic = Self::default();
        pic.setup(fmt)?;

        for i in 0..pic.i_planes {
            pic.planes[i].pixels = res.planes[i].pixels.clone();
            pic.planes[i].lines = res.planes[i].lines;
            pic.planes[i].pitch = res.planes[i].pitch;
        }

        Ok(pic)
    }

    /// Sets up all fields and plane geometries of a `Picture` without allocating plane pixel buffers
    /// (`picture_Setup`).
    pub fn setup(&mut self, fmt: &VideoFormat) -> VlcResult<()> {
        let desc = get_chroma_description(fmt.chroma).ok_or_else(|| {
            VlcError::Unsupported(format!("unsupported picture chroma {}", fmt.chroma))
        })?;

        self.i_planes = 0;
        for plane in &mut self.planes {
            plane.pixels.clear();
            plane.lines = 0;
            plane.pitch = 0;
            plane.pixel_pitch = 0;
            plane.visible_lines = 0;
            plane.visible_pitch = 0;
        }
        self.i_nb_fields = 2;

        self.format = fmt.clone();
        self.format.setup(
            fmt.chroma,
            fmt.width,
            fmt.height,
            fmt.visible_width,
            fmt.visible_height,
            fmt.sar_num,
            fmt.sar_den,
        );
        if fmt.x_offset < fmt.width
            && fmt.y_offset < fmt.height
            && fmt.visible_width > 0
            && fmt.x_offset.saturating_add(fmt.visible_width) <= fmt.width
            && fmt.visible_height > 0
            && fmt.y_offset.saturating_add(fmt.visible_height) <= fmt.height
        {
            self.format.copy_crop(fmt);
        }

        let mut modulo_w: usize = 1;
        let mut modulo_h: usize = 1;
        for i in 0..desc.plane_count {
            let wd = desc.planes[i].w.den.max(1) as usize;
            let hd = desc.planes[i].h.den.max(1) as usize;
            modulo_w = lcm_usize(modulo_w, 64 * wd);
            modulo_h = lcm_usize(modulo_h, 16 * hd);
        }
        modulo_h = lcm_usize(modulo_h, 32);

        let raw_w = (fmt.width as usize)
            .checked_add(modulo_w - 1)
            .ok_or_else(|| VlcError::Generic("picture width alignment overflow".to_string()))?;
        let raw_h = (fmt.height as usize)
            .checked_add(modulo_h - 1)
            .ok_or_else(|| VlcError::Generic("picture height alignment overflow".to_string()))?;

        let aligned_w = (raw_w / modulo_w) * modulo_w;
        let aligned_h = (raw_h / modulo_h) * modulo_h;

        for i in 0..desc.plane_count {
            let h = desc.planes[i].h;
            let w = desc.planes[i].w;

            let mul_h = aligned_h
                .checked_mul(h.num as usize)
                .ok_or_else(|| VlcError::Generic("plane height overflow".to_string()))?
                / (h.den.max(1) as usize);
            if mul_h > i32::MAX as usize {
                return Err(VlcError::Generic("plane height exceeds i32::MAX".to_string()));
            }

            let vis_h = ((self.format.visible_height as usize) + (h.den.max(1) as usize - 1))
                / (h.den.max(1) as usize)
                * (h.num as usize);

            let mul_w = aligned_w
                .checked_mul(w.num as usize)
                .ok_or_else(|| VlcError::Generic("plane width overflow".to_string()))?
                / (w.den.max(1) as usize);
            let pitch = mul_w
                .checked_mul(desc.pixel_size)
                .ok_or_else(|| VlcError::Generic("plane pitch overflow".to_string()))?;
            if pitch > i32::MAX as usize {
                return Err(VlcError::Generic("plane pitch exceeds i32::MAX".to_string()));
            }

            let vis_pitch = ((self.format.visible_width as usize) + (w.den.max(1) as usize - 1))
                / (w.den.max(1) as usize)
                * (w.num as usize)
                * desc.pixel_size;

            debug_assert_eq!(pitch % 64, 0);

            self.planes[i].lines = mul_h;
            self.planes[i].visible_lines = vis_h;
            self.planes[i].pitch = pitch;
            self.planes[i].visible_pitch = vis_pitch;
            self.planes[i].pixel_pitch = desc.pixel_size;
        }
        self.i_planes = desc.plane_count;
        Ok(())
    }

    /// Returns the attached `VlcVideoContext`, if present (`picture_GetVideoContext`).
    pub fn get_video_context(&self) -> Option<&Arc<VlcVideoContext>> {
        self.context.as_ref().and_then(|ctx| ctx.video_context())
    }

    /// Checks whether this picture has chained pictures attached (`picture_HasChainedPics`).
    pub fn has_chained_pics(&self) -> bool {
        self.p_next.is_some()
    }

    /// Returns the current reference count (`refs`).
    pub fn ref_count(&self) -> usize {
        self.refs.load(Ordering::Relaxed)
    }

    /// Increments the internal reference count (`picture_Hold` semantics).
    pub fn hold_ref(&self) -> usize {
        self.refs.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// Decrements the internal reference count; returns `true` when it reaches zero
    /// (`picture_Release` semantics).
    pub fn release_ref(&self) -> bool {
        self.refs.fetch_sub(1, Ordering::AcqRel) == 1
    }

    /// Resets dynamic picture properties, context, and ancillaries (`picture_Reset`).
    pub fn reset(&mut self) {
        self.date = VLC_TICK_INVALID;
        self.b_force = false;
        self.b_still = false;
        self.b_progressive = false;
        self.i_nb_fields = 2;
        self.b_top_field_first = false;
        self.context = None;
        self.ancillaries.clear();
    }

    /// Copies dynamic properties and merges ancillaries from `src` (`picture_CopyProperties`).
    pub fn copy_properties(&mut self, src: &Self) {
        self.date = src.date;
        self.b_force = src.b_force;
        self.b_still = src.b_still;
        self.b_progressive = src.b_progressive;
        self.i_nb_fields = src.i_nb_fields;
        self.b_top_field_first = src.b_top_field_first;
        self.b_multiview_left_eye = src.b_multiview_left_eye;
        self.ancillaries.merge(&src.ancillaries);
    }

    /// Copies picture pixels and optional picture context from `src` (`picture_CopyPixels`).
    pub fn copy_pixels(&mut self, src: &Self) -> VlcResult<()> {
        let count = src.i_planes.min(self.i_planes).min(PICTURE_PLANE_MAX);
        for i in 0..count {
            self.planes[i].copy_pixels(&src.planes[i])?;
        }
        if let Some(src_ctx) = &src.context {
            self.context = Some(src_ctx.copy_context());
        }
        Ok(())
    }

    /// Copies both dynamic properties and pixels from `src` (`picture_Copy`).
    pub fn copy(&mut self, src: &Self) -> VlcResult<()> {
        self.copy_pixels(src)?;
        self.copy_properties(src);
        Ok(())
    }

    /// Clones a picture, duplicating plane layout/buffers, properties, context, and ancillaries
    /// (`picture_Clone`).
    pub fn clone_picture(&self) -> VlcResult<Self> {
        Ok(Self {
            format: self.format.clone(),
            planes: self.planes.clone(),
            i_planes: self.i_planes,
            date: self.date,
            b_force: self.b_force,
            b_still: self.b_still,
            b_progressive: self.b_progressive,
            b_top_field_first: self.b_top_field_first,
            b_multiview_left_eye: self.b_multiview_left_eye,
            i_nb_fields: self.i_nb_fields,
            context: self.context.as_ref().map(|c| c.copy_context()),
            ancillaries: self.ancillaries.clone(),
            buffer_info: self.buffer_info.clone(),
            p_next: None,
            refs: AtomicUsize::new(1),
        })
    }

    /// Merges ancillaries from `src_array` into this picture (`picture_MergeAncillaries`).
    pub fn merge_ancillaries(&mut self, src_array: &VlcAncillaryArray) {
        self.ancillaries.merge(src_array);
    }

    /// Merges ancillaries from `src_array` and clears `src_array`
    /// (`picture_MergeAndClearAncillaries`).
    pub fn merge_and_clear_ancillaries(&mut self, src_array: &mut VlcAncillaryArray) {
        self.ancillaries.merge_and_clear(src_array);
    }

    /// Attaches an ancillary to the picture (`picture_AttachAncillary`).
    pub fn attach_ancillary(&mut self, ancillary: Arc<VlcAncillary>) {
        self.ancillaries.insert(ancillary);
    }

    /// Allocates a zero-initialized ancillary buffer of `size` bytes and attaches it
    /// (`picture_AttachNewAncillary`).
    pub fn attach_new_ancillary(&mut self, id: VlcAncillaryId, size: usize) -> Arc<VlcAncillary> {
        let ancillary = VlcAncillary::new(id, vec![0u8; size]);
        self.ancillaries.insert(Arc::clone(&ancillary));
        ancillary
    }

    /// Returns the ancillary matching `id`, if present (`picture_GetAncillary`).
    pub fn get_ancillary(&self, id: VlcAncillaryId) -> Option<&Arc<VlcAncillary>> {
        self.ancillaries.get(id)
    }

    /// Swaps the U and V planes of a tri-planar picture without copying pixels (`picture_SwapUV`).
    pub fn swap_uv(&mut self) -> VlcResult<()> {
        if self.i_planes != 3 {
            return Err(VlcError::InvalidArg(format!(
                "picture_SwapUV requires 3 planes, got {}",
                self.i_planes
            )));
        }
        self.planes.swap(U_PLANE, V_PLANE);
        Ok(())
    }

    /// Shortcut access to Y plane pixels (`Y_PIXELS`).
    pub fn y_pixels(&self) -> &[u8] {
        &self.planes[Y_PLANE].pixels
    }
    /// Shortcut access to Y plane pitch (`Y_PITCH`).
    pub fn y_pitch(&self) -> usize {
        self.planes[Y_PLANE].pitch
    }
    /// Shortcut access to U plane pixels (`U_PIXELS`).
    pub fn u_pixels(&self) -> &[u8] {
        &self.planes[U_PLANE].pixels
    }
    /// Shortcut access to U plane pitch (`U_PITCH`).
    pub fn u_pitch(&self) -> usize {
        self.planes[U_PLANE].pitch
    }
    /// Shortcut access to V plane pixels (`V_PIXELS`).
    pub fn v_pixels(&self) -> &[u8] {
        &self.planes[V_PLANE].pixels
    }
    /// Shortcut access to V plane pitch (`V_PITCH`).
    pub fn v_pitch(&self) -> usize {
        self.planes[V_PLANE].pitch
    }
    /// Shortcut access to A plane pixels (`A_PIXELS`).
    pub fn a_pixels(&self) -> &[u8] {
        &self.planes[A_PLANE].pixels
    }
    /// Shortcut access to A plane pitch (`A_PITCH`).
    pub fn a_pitch(&self) -> usize {
        self.planes[A_PLANE].pitch
    }
}

/// Thread-safe reference-counted handle for `Picture` (`picture_Hold` / `picture_Release`).
pub type SharedPicture = Arc<Mutex<Picture>>;

/// Increments the reference count of a shared picture (`picture_Hold`).
pub fn picture_hold(pic: &SharedPicture) -> SharedPicture {
    if let Ok(guard) = pic.lock() {
        guard.hold_ref();
    }
    Arc::clone(pic)
}

/// Decrements the reference count of a shared picture (`picture_Release`).
pub fn picture_release(pic: SharedPicture) {
    if let Ok(guard) = pic.lock() {
        let _ = guard.release_ref();
    }
    drop(pic);
}

/// Picture chain queue (`vlc_picture_chain_t`).
#[derive(Debug, Default)]
pub struct PictureChain {
    queue: VecDeque<Box<Picture>>,
}

impl PictureChain {
    /// Initializes or resets a picture chain (`vlc_picture_chain_Init`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Resets a picture chain in place (`vlc_picture_chain_Init`).
    pub fn init(&mut self) {
        self.queue.clear();
    }

    /// Returns `true` if the chain holds no pictures (`vlc_picture_chain_IsEmpty`).
    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    /// Returns `true` if the chain holds more than one picture (`vlc_picture_chain_HasNext`).
    pub fn has_next(&self) -> bool {
        self.queue.len() > 1
    }

    /// Number of pictures currently in the chain.
    pub fn len(&self) -> usize {
        self.queue.len()
    }

    /// Pops and returns the front picture from the chain (`vlc_picture_chain_PopFront`).
    pub fn pop_front(&mut self) -> Option<Box<Picture>> {
        let mut front = self.queue.pop_front()?;
        front.p_next = None;
        Some(front)
    }

    /// Peeks at the front picture without removing it (`vlc_picture_chain_PeekFront`).
    pub fn peek_front(&self) -> Option<&Picture> {
        self.queue.front().map(|p| p.as_ref())
    }

    /// Appends a single unchained picture to the tail of the chain (`vlc_picture_chain_Append`).
    pub fn append(&mut self, mut pic: Box<Picture>) -> VlcResult<()> {
        if pic.has_chained_pics() {
            return Err(VlcError::InvalidArg(
                "cannot append a picture that already has chained pictures".to_string(),
            ));
        }
        pic.p_next = None;
        self.queue.push_back(pic);
        Ok(())
    }

    /// Appends a picture tail onto `chain_head.p_next` (`vlc_picture_chain_AppendChain`).
    pub fn append_chain(chain_head: &mut Picture, tail: Box<Picture>) {
        let mut cursor = chain_head;
        while let Some(ref mut next) = cursor.p_next {
            cursor = next;
        }
        cursor.p_next = Some(tail);
    }

    /// Moves all pictures from `self` into a new `PictureChain` and clears `self`
    /// (`vlc_picture_chain_GetAndClear`).
    pub fn get_and_clear(&mut self) -> Self {
        let out = std::mem::take(&mut self.queue);
        Self { queue: out }
    }
}

/// Extracts and resets the linked picture chain attached to `pic.p_next`
/// (`picture_GetAndResetChain`).
pub fn picture_get_and_reset_chain(pic: &mut Picture) -> PictureChain {
    let mut chain = PictureChain::new();
    let mut current = pic.p_next.take();
    while let Some(mut node) = current {
        current = node.p_next.take();
        let _ = chain.append(node);
    }
    chain
}

/// Computed input (cropped) and output (scaled) formats for `picture_Export`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ExportGeometry {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
}

/// Computes cropped input format and scaled output format according to `picture_Export` rules.
pub fn compute_export_geometry(
    src_fmt: &VideoFormat,
    codec: VlcFourcc,
    override_width: i32,
    override_height: i32,
    crop: bool,
) -> VlcResult<ExportGeometry> {
    let mut fmt_in = src_fmt.clone();
    if fmt_in.sar_num == 0 || fmt_in.sar_den == 0 {
        fmt_in.sar_num = 1;
        fmt_in.sar_den = 1;
    }

    let mut fmt_out = VideoFormat::init(codec);
    fmt_out.sar_num = 1;
    fmt_out.sar_den = 1;

    let (width, height) = if fmt_in.visible_width > 0 && fmt_in.visible_height > 0 {
        (fmt_in.visible_width, fmt_in.visible_height)
    } else {
        (fmt_in.width, fmt_in.height)
    };

    if width == 0 || height == 0 {
        return Err(VlcError::InvalidArg(
            "cannot export picture with zero width or height".to_string(),
        ));
    }

    let (original_width, original_height) = if fmt_in.sar_num >= fmt_in.sar_den {
        (
            ((width as u64) * (fmt_in.sar_num as u64) / (fmt_in.sar_den as u64)) as u32,
            height,
        )
    } else {
        (
            width,
            ((height as u64) * (fmt_in.sar_den as u64) / (fmt_in.sar_num as u64)) as u32,
        )
    };

    if crop && override_width > 0 && override_height > 0 {
        let ow = override_width as u32;
        let oh = override_height as u32;
        let ar_dest = (ow as f64) / (oh as f64);
        let ar_src = (width as f64) / (height as f64);
        let (crop_w, crop_h) = if ar_dest > ar_src {
            (width, ((width as f64) / ar_dest).floor().max(1.0) as u32)
        } else {
            (((height as f64) * ar_dest).floor().max(1.0) as u32, height)
        };
        fmt_out.width = ow;
        fmt_out.height = oh;
        fmt_in.visible_width = crop_w;
        fmt_in.visible_height = crop_h;
        fmt_in.x_offset = fmt_in.x_offset.saturating_add((width - crop_w) / 2);
        fmt_in.y_offset = fmt_in.y_offset.saturating_add((height - crop_h) / 2);
    } else {
        fmt_out.width = if override_width < 0 {
            original_width
        } else {
            override_width as u32
        };
        fmt_out.height = if override_height < 0 {
            original_height
        } else {
            override_height as u32
        };
    }

    if fmt_out.height == 0 && fmt_out.width > 0 {
        fmt_out.height = (((height as u64) * (fmt_out.width as u64) * (fmt_in.sar_den as u64))
            / ((width as u64) * (fmt_in.sar_num as u64))) as u32;
    } else if fmt_out.width == 0 && fmt_out.height > 0 {
        fmt_out.width = (((width as u64) * (fmt_out.height as u64) * (fmt_in.sar_num as u64))
            / ((height as u64) * (fmt_in.sar_den as u64))) as u32;
    }

    fmt_out.visible_width = fmt_out.width;
    fmt_out.visible_height = fmt_out.height;

    Ok(ExportGeometry { fmt_in, fmt_out })
}

/// Exports a picture to an encoded `VlcFrame` using an encoder callback (`picture_Export`).
pub fn picture_export<F>(
    picture: &Picture,
    codec: VlcFourcc,
    override_width: i32,
    override_height: i32,
    crop: bool,
    encoder: F,
) -> VlcResult<(VlcFrame, VideoFormat)>
where
    F: FnOnce(&Picture, &VideoFormat, &VideoFormat) -> VlcResult<Vec<u8>>,
{
    let geom = compute_export_geometry(
        &picture.format,
        codec,
        override_width,
        override_height,
        crop,
    )?;
    let encoded = encoder(picture, &geom.fmt_in, &geom.fmt_out)?;
    let mut frame = VlcFrame::new(encoded);
    frame.pts = picture.date;
    frame.dts = picture.date;
    Ok((frame, geom.fmt_out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_picture_new_i420_layout_and_swap_uv() {
        let i420 = VlcFourcc::from_bytes(*b"I420");
        let mut pic = Picture::new(i420, 1920, 1080, 1, 1).expect("I420 picture");
        assert_eq!(pic.i_planes, 3);
        assert_eq!(pic.planes[Y_PLANE].visible_pitch, 1920);
        assert_eq!(pic.planes[Y_PLANE].visible_lines, 1080);
        assert_eq!(pic.planes[U_PLANE].visible_pitch, 960);
        assert_eq!(pic.planes[U_PLANE].visible_lines, 540);
        assert_eq!(pic.planes[V_PLANE].visible_pitch, 960);
        assert_eq!(pic.planes[Y_PLANE].pitch % 64, 0);
        assert_eq!(pic.planes[U_PLANE].pitch % 64, 0);

        pic.planes[U_PLANE].pixels[0] = 0x11;
        pic.planes[V_PLANE].pixels[0] = 0x22;
        pic.swap_uv().expect("swap UV on 3-plane picture");
        assert_eq!(pic.u_pixels()[0], 0x22);
        assert_eq!(pic.v_pixels()[0], 0x11);

        let rgba = VlcFourcc::from_bytes(*b"RGBA");
        let mut single = Picture::new(rgba, 64, 64, 1, 1).expect("RGBA picture");
        assert!(single.swap_uv().is_err());
    }

    #[test]
    fn test_picture_chain_operations() {
        let rgba = VlcFourcc::from_bytes(*b"RGBA");
        let mut chain = PictureChain::new();
        assert!(chain.is_empty());
        assert!(!chain.has_next());

        let mut p1 = Box::new(Picture::new(rgba, 16, 16, 1, 1).unwrap());
        p1.date = 100;
        let mut p2 = Box::new(Picture::new(rgba, 16, 16, 1, 1).unwrap());
        p2.date = 200;

        chain.append(p1).unwrap();
        assert!(!chain.is_empty());
        assert!(!chain.has_next());

        chain.append(p2).unwrap();
        assert!(chain.has_next());
        assert_eq!(chain.peek_front().unwrap().date, 100);

        let moved = chain.get_and_clear();
        assert!(chain.is_empty());
        assert_eq!(moved.len(), 2);

        let mut head = Picture::new(rgba, 16, 16, 1, 1).unwrap();
        let mut tail_a = Box::new(Picture::new(rgba, 16, 16, 1, 1).unwrap());
        tail_a.date = 300;
        let mut tail_b = Box::new(Picture::new(rgba, 16, 16, 1, 1).unwrap());
        tail_b.date = 400;
        PictureChain::append_chain(&mut head, tail_a);
        PictureChain::append_chain(&mut head, tail_b);
        assert!(head.has_chained_pics());

        let mut extracted = picture_get_and_reset_chain(&mut head);
        assert!(!head.has_chained_pics());
        assert_eq!(extracted.pop_front().unwrap().date, 300);
        assert_eq!(extracted.pop_front().unwrap().date, 400);
        assert!(extracted.is_empty());
    }

    #[test]
    fn test_copy_pixels_properties_and_ancillaries() {
        let grey = VlcFourcc::from_bytes(*b"GREY");
        let mut src = Picture::new(grey, 32, 32, 1, 1).unwrap();
        let mut dst = Picture::new(grey, 32, 32, 1, 1).unwrap();
        src.date = 42_000;
        src.b_progressive = true;
        src.b_top_field_first = true;
        src.planes[Y_PLANE].pixels[0] = 0xAA;
        src.planes[Y_PLANE].pixels[src.planes[Y_PLANE].pitch + 5] = 0x55;

        let hdr_id = vlc_ancillary_id(b'H', b'D', b'R', b'+');
        src.attach_ancillary(VlcAncillary::new(hdr_id, vec![1, 2, 3, 4]));

        dst.copy(&src).unwrap();
        assert_eq!(dst.date, 42_000);
        assert!(dst.b_progressive);
        assert!(dst.b_top_field_first);
        assert_eq!(dst.y_pixels()[0], 0xAA);
        assert_eq!(dst.y_pixels()[dst.y_pitch() + 5], 0x55);
        assert_eq!(dst.get_ancillary(hdr_id).unwrap().data(), &[1, 2, 3, 4]);

        dst.reset();
        assert_eq!(dst.date, VLC_TICK_INVALID);
        assert!(!dst.b_progressive);
        assert!(dst.get_ancillary(hdr_id).is_none());
    }

    #[test]
    fn test_video_context_and_export_geometry() {
        #[derive(Debug)]
        struct VaapiPriv {
            profile: u32,
        }

        let dev = VlcDecoderDevice::new("vaapi0", Some(VlcVideoContextType::Vaapi));
        let vctx = VlcVideoContext::create(
            Some(dev),
            VlcVideoContextType::Vaapi,
            Some(VaapiPriv { profile: 100 }),
            VlcVideoContextOperations::default(),
        );
        assert_eq!(vctx.get_type(), VlcVideoContextType::Vaapi);
        assert_eq!(
            vctx.with_private::<VaapiPriv, _>(VlcVideoContextType::Vaapi, |p| p.profile),
            Some(100)
        );
        assert_eq!(
            vctx.with_private::<VaapiPriv, _>(VlcVideoContextType::Nvdec, |p| p.profile),
            None
        );
        assert_eq!(vctx.hold_device().unwrap().name, "vaapi0");

        let mut fmt = VideoFormat::init(VlcFourcc::from_bytes(*b"I420"));
        fmt.setup(VlcFourcc::from_bytes(*b"I420"), 1920, 1080, 1920, 1080, 1, 1);
        let geom = compute_export_geometry(
            &fmt,
            VlcFourcc::from_bytes(*b"PNG "),
            640,
            0,
            false,
        )
        .unwrap();
        assert_eq!(geom.fmt_out.width, 640);
        assert_eq!(geom.fmt_out.height, 360);
    }
}
