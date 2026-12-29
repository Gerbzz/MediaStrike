//! Pure-Rust port of `videolan/vlc` `src/misc/picture.c` (and companion `src/misc/picture.h` / `include/vlc_picture.h`).
//!
//! Video picture allocation, plane layout calculation, deep/shallow copying,
//! reference-counted cloning, ancillary metadata attachment, and image export
//! geometry calculation.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `src/misc/picture.c` (~659 LOC)
//! - Copyright (C) 2000-2010 VLC authors and VideoLAN
//! - Copyright (C) 2009-2010 Laurent Aimar
//! - Authors: Vincent Seguin, Samuel Hocevar, Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//!   (compatible with `GPL-2.0-or-later` usage across VLC).

use std::any::Any;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use crate::prelude::*;

/// Maximum number of planes for a picture (`PICTURE_PLANE_MAX` / `VOUT_MAX_PLANES`).
pub const PICTURE_PLANE_MAX: usize = 5;

/// Maximum total software picture allocation size (`256 MiB`: `8K * 8K * 4`).
pub const PICTURE_SW_SIZE_MAX: usize = 1usize << 28;

/// Required byte alignment for plane pitches and buffer allocations.
pub const PICTURE_ALIGNMENT: usize = 64;

/// Standard Y plane index (`Y_PLANE`).
pub const Y_PLANE: usize = 0;
/// Standard U plane index (`U_PLANE`).
pub const U_PLANE: usize = 1;
/// Standard V plane index (`V_PLANE`).
pub const V_PLANE: usize = 2;
/// Standard alpha plane index (`A_PLANE`).
pub const A_PLANE: usize = 3;

/// Video orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    Normal = 0,
    Transposed = 1,
    AntiTransposed = 2,
    HFlipped = 3,
    VFlipped = 4,
    Rotated180 = 5,
    Rotated270 = 6,
    Rotated90 = 7,
}

/// Video chroma subtype (`enum vlc_chroma_subtype`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcChromaSubtype {
    Other,
    Yuv444,
    Yuv440,
    Yuv422,
    Yuv420,
    Yuv411,
    Yuv410,
    Yuv211,
    Rgb,
    Grey,
}

/// Per-plane scaling ratio in a [`VlcChromaDescription`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaPlaneScale {
    pub w: VlcRational,
    pub h: VlcRational,
}

impl ChromaPlaneScale {
    pub const fn new(w_num: u32, w_den: u32, h_num: u32, h_den: u32) -> Self {
        Self {
            w: VlcRational::new(w_num, w_den),
            h: VlcRational::new(h_num, h_den),
        }
    }

    pub const fn unit() -> Self {
        Self::new(1, 1, 1, 1)
    }
}

/// Chroma description (`vlc_chroma_description_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcChromaDescription {
    pub fcc: VlcFourcc,
    pub subtype: VlcChromaSubtype,
    pub plane_count: usize,
    pub p: [ChromaPlaneScale; 4],
    pub pixel_size: u32,
    pub pixel_bits: u32,
    pub color_bits: f32,
}

const fn fcc(b: [u8; 4]) -> VlcFourcc {
    VlcFourcc::from_bytes(b)
}

const fn planar(
    code: [u8; 4],
    subtype: VlcChromaSubtype,
    plane_count: usize,
    w_den: u32,
    h_den: u32,
    bits: u32,
) -> VlcChromaDescription {
    let uv = ChromaPlaneScale::new(1, w_den, 1, h_den);
    VlcChromaDescription {
        fcc: fcc(code),
        subtype,
        plane_count,
        p: [
            ChromaPlaneScale::unit(),
            uv,
            uv,
            ChromaPlaneScale::unit(),
        ],
        pixel_size: bits.div_ceil(8),
        pixel_bits: bits,
        color_bits: bits as f32,
    }
}

const fn semiplanar(
    code: [u8; 4],
    subtype: VlcChromaSubtype,
    w_den: u32,
    h_den: u32,
    bits: u32,
) -> VlcChromaDescription {
    VlcChromaDescription {
        fcc: fcc(code),
        subtype,
        plane_count: 2,
        p: [
            ChromaPlaneScale::unit(),
            ChromaPlaneScale::new(2, w_den, 1, h_den),
            ChromaPlaneScale::unit(),
            ChromaPlaneScale::unit(),
        ],
        pixel_size: bits.div_ceil(8),
        pixel_bits: bits,
        color_bits: bits as f32,
    }
}

const fn packed(
    code: [u8; 4],
    subtype: VlcChromaSubtype,
    pixel_size: u32,
    pixel_bits: u32,
    color_bits: f32,
) -> VlcChromaDescription {
    VlcChromaDescription {
        fcc: fcc(code),
        subtype,
        plane_count: 1,
        p: [
            ChromaPlaneScale::unit(),
            ChromaPlaneScale::unit(),
            ChromaPlaneScale::unit(),
            ChromaPlaneScale::unit(),
        ],
        pixel_size,
        pixel_bits,
        color_bits,
    }
}

const fn gpu_fmt(code: [u8; 4], subtype: VlcChromaSubtype, color_bits: f32) -> VlcChromaDescription {
    VlcChromaDescription {
        fcc: fcc(code),
        subtype,
        plane_count: 0,
        p: [
            ChromaPlaneScale::unit(),
            ChromaPlaneScale::unit(),
            ChromaPlaneScale::unit(),
            ChromaPlaneScale::unit(),
        ],
        pixel_size: 0,
        pixel_bits: 0,
        color_bits,
    }
}

static CHROMA_DESCRIPTIONS: &[VlcChromaDescription] = &[
    planar(*b"I411", VlcChromaSubtype::Yuv411, 3, 4, 1, 8),
    planar(*b"I410", VlcChromaSubtype::Yuv411, 3, 4, 4, 8),
    planar(*b"I420", VlcChromaSubtype::Yuv420, 3, 2, 2, 8),
    planar(*b"YV12", VlcChromaSubtype::Yuv420, 3, 2, 2, 8),
    semiplanar(*b"NV12", VlcChromaSubtype::Yuv420, 2, 2, 8),
    semiplanar(*b"NV21", VlcChromaSubtype::Yuv420, 2, 2, 8),
    planar(*b"I422", VlcChromaSubtype::Yuv422, 3, 2, 1, 8),
    semiplanar(*b"NV16", VlcChromaSubtype::Yuv422, 2, 1, 8),
    semiplanar(*b"NV61", VlcChromaSubtype::Yuv422, 2, 1, 8),
    planar(*b"I440", VlcChromaSubtype::Yuv440, 3, 1, 2, 8),
    planar(*b"I444", VlcChromaSubtype::Yuv444, 3, 1, 1, 8),
    semiplanar(*b"NV24", VlcChromaSubtype::Yuv444, 1, 1, 8),
    semiplanar(*b"NV42", VlcChromaSubtype::Yuv444, 1, 1, 8),
    planar(*b"YUVA", VlcChromaSubtype::Yuv444, 4, 1, 1, 8),
    planar(*b"I40A", VlcChromaSubtype::Yuv420, 4, 2, 2, 8),
    planar(*b"I42A", VlcChromaSubtype::Yuv422, 4, 2, 1, 8),
    planar(*b"G420", VlcChromaSubtype::Rgb, 3, 1, 1, 8), // GBR_PLANAR
    planar(*b"G308", VlcChromaSubtype::Rgb, 3, 1, 1, 8),
    planar(*b"G3A8", VlcChromaSubtype::Rgb, 4, 1, 1, 8),
    planar(*b"I0FL", VlcChromaSubtype::Yuv420, 3, 2, 2, 16),
    planar(*b"I0FB", VlcChromaSubtype::Yuv420, 3, 2, 2, 16),
    planar(*b"I0CL", VlcChromaSubtype::Yuv420, 3, 2, 2, 12),
    planar(*b"I0CB", VlcChromaSubtype::Yuv420, 3, 2, 2, 12),
    planar(*b"I0AL", VlcChromaSubtype::Yuv420, 3, 2, 2, 10),
    planar(*b"I0AB", VlcChromaSubtype::Yuv420, 3, 2, 2, 10),
    planar(*b"I09L", VlcChromaSubtype::Yuv420, 3, 2, 2, 9),
    planar(*b"I09B", VlcChromaSubtype::Yuv420, 3, 2, 2, 9),
    planar(*b"I2FL", VlcChromaSubtype::Yuv422, 3, 2, 1, 16),
    planar(*b"I2FB", VlcChromaSubtype::Yuv422, 3, 2, 1, 16),
    planar(*b"I2AL", VlcChromaSubtype::Yuv422, 3, 2, 1, 10),
    planar(*b"I2AB", VlcChromaSubtype::Yuv422, 3, 2, 1, 10),
    planar(*b"I4AL", VlcChromaSubtype::Yuv444, 3, 1, 1, 10),
    planar(*b"I4AB", VlcChromaSubtype::Yuv444, 3, 1, 1, 10),
    planar(*b"I4FL", VlcChromaSubtype::Yuv444, 3, 1, 1, 16),
    planar(*b"I4FB", VlcChromaSubtype::Yuv444, 3, 1, 1, 16),
    semiplanar(*b"P010", VlcChromaSubtype::Yuv420, 2, 2, 10),
    semiplanar(*b"P012", VlcChromaSubtype::Yuv420, 2, 2, 12),
    semiplanar(*b"P016", VlcChromaSubtype::Yuv420, 2, 2, 16),
    semiplanar(*b"P210", VlcChromaSubtype::Yuv422, 2, 1, 10),
    semiplanar(*b"P410", VlcChromaSubtype::Yuv444, 1, 1, 10),
    packed(*b"V308", VlcChromaSubtype::Yuv444, 1, 24, 8.0),
    packed(*b"YUY2", VlcChromaSubtype::Yuv422, 2, 16, 8.0),
    packed(*b"YVYU", VlcChromaSubtype::Yuv422, 2, 16, 8.0),
    packed(*b"UYVY", VlcChromaSubtype::Yuv422, 2, 16, 8.0),
    packed(*b"VYUY", VlcChromaSubtype::Yuv422, 2, 16, 8.0),
    packed(*b"YUVP", VlcChromaSubtype::Other, 1, 8, 0.0),
    packed(*b"RGBP", VlcChromaSubtype::Other, 1, 8, 0.0),
    packed(*b"GREY", VlcChromaSubtype::Grey, 1, 8, 8.0),
    packed(*b"G0FL", VlcChromaSubtype::Grey, 2, 16, 16.0),
    packed(*b"RV15", VlcChromaSubtype::Rgb, 2, 15, 5.0),
    packed(*b"RV16", VlcChromaSubtype::Rgb, 2, 16, 5.3),
    packed(*b"RV24", VlcChromaSubtype::Rgb, 3, 24, 8.0),
    packed(*b"BGR3", VlcChromaSubtype::Rgb, 3, 24, 8.0),
    packed(*b"RGBX", VlcChromaSubtype::Rgb, 4, 24, 8.0),
    packed(*b"XRGB", VlcChromaSubtype::Rgb, 4, 24, 8.0),
    packed(*b"BGRX", VlcChromaSubtype::Rgb, 4, 24, 8.0),
    packed(*b"XBGR", VlcChromaSubtype::Rgb, 4, 24, 8.0),
    packed(*b"RGBA", VlcChromaSubtype::Rgb, 4, 32, 8.0),
    packed(*b"ARGB", VlcChromaSubtype::Rgb, 4, 32, 8.0),
    packed(*b"BGRA", VlcChromaSubtype::Rgb, 4, 32, 8.0),
    packed(*b"ABGR", VlcChromaSubtype::Rgb, 4, 32, 8.0),
    packed(*b"RGA0", VlcChromaSubtype::Rgb, 4, 32, 10.0),
    packed(*b"RGA4", VlcChromaSubtype::Rgb, 8, 64, 16.0),
    packed(*b"VUYA", VlcChromaSubtype::Yuv444, 4, 32, 8.0),
    packed(*b"VUYX", VlcChromaSubtype::Yuv444, 4, 32, 8.0),
    VlcChromaDescription {
        fcc: fcc(*b"Y211"),
        subtype: VlcChromaSubtype::Yuv211,
        plane_count: 1,
        p: [
            ChromaPlaneScale::new(1, 4, 1, 1),
            ChromaPlaneScale::unit(),
            ChromaPlaneScale::unit(),
            ChromaPlaneScale::unit(),
        ],
        pixel_size: 4,
        pixel_bits: 32,
        color_bits: 8.0,
    },
    gpu_fmt(*b"VDV0", VlcChromaSubtype::Yuv420, 8.0),
    gpu_fmt(*b"DX11", VlcChromaSubtype::Yuv420, 8.0),
    gpu_fmt(*b"VAOP", VlcChromaSubtype::Yuv420, 8.0),
    gpu_fmt(*b"ANOP", VlcChromaSubtype::Other, 0.0),
];

/// Resolves common video chroma FourCC aliases (`vlc_fourcc_GetCodec(VIDEO_ES, ...)`).
pub fn vlc_fourcc_get_video_codec(fourcc: VlcFourcc) -> VlcFourcc {
    match &fourcc.to_bytes() {
        b"IYUV" | b"Y420" => fcc(*b"I420"),
        b"YUYV" | b"YUNV" => fcc(*b"YUY2"),
        b"UYNY" | b"UYNV" | b"2vuy" => fcc(*b"UYVY"),
        b"Y800" | b"Y8  " => fcc(*b"GREY"),
        b"RV32" => fcc(*b"RGBX"),
        _ => fourcc,
    }
}

/// Returns the [`VlcChromaDescription`] for `fourcc`, if known (`vlc_fourcc_GetChromaDescription`).
pub fn vlc_fourcc_get_chroma_description(fourcc: VlcFourcc) -> Option<&'static VlcChromaDescription> {
    let canonical = vlc_fourcc_get_video_codec(fourcc);
    CHROMA_DESCRIPTIONS
        .iter()
        .find(|d| d.fcc == fourcc || d.fcc == canonical)
}

/// Greatest common divisor using Euclidean algorithm (`GCD`).
#[inline]
pub const fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

/// Least common multiple (`LCM` in `src/misc/picture.c`).
#[inline]
pub fn lcm(a: u32, b: u32) -> Option<u32> {
    if a == 0 || b == 0 {
        return Some(0);
    }
    let g = gcd(a as u64, b as u64);
    let res = (a as u64 / g).checked_mul(b as u64)?;
    u32::try_from(res).ok()
}

/// Reduces fraction `num / den` (`vlc_ureduce`).
///
/// Mirrors `vlc_ureduce(unsigned *dst_num, unsigned *dst_den, uint64_t num, uint64_t den, uint64_t max)`.
pub fn vlc_ureduce(mut num: u64, mut den: u64, max: u64) -> (u32, u32, bool) {
    let mut exact = true;
    if den == 0 {
        return (if num > 0 { 1 } else { 0 }, 0, true);
    }
    if num == 0 {
        return (0, 1, true);
    }
    let g = gcd(num, den);
    num /= g;
    den /= g;

    let limit = if max == 0 { u32::MAX as u64 } else { max };
    if num > limit || den > limit {
        // Continued fraction best rational approximation within `limit`.
        let mut a0 = (0u64, 1u64);
        let mut a1 = (1u64, 0u64);
        let mut x = num;
        let mut y = den;
        while y != 0 {
            let k = x / y;
            let next_num = a0.0.saturating_add(k.saturating_mul(a1.0));
            let next_den = a0.1.saturating_add(k.saturating_mul(a1.1));
            if next_num > limit || next_den > limit {
                let mut k2 = u64::MAX;
                if a1.0 > 0 {
                    k2 = k2.min((limit - a0.0) / a1.0);
                }
                if a1.1 > 0 {
                    k2 = k2.min((limit - a0.1) / a1.1);
                }
                if k2 > 0 && k2 != u64::MAX {
                    a1 = (a0.0 + k2 * a1.0, a0.1 + k2 * a1.1);
                }
                exact = false;
                break;
            }
            a0 = a1;
            a1 = (next_num, next_den);
            let rem = x % y;
            x = y;
            y = rem;
        }
        num = a1.0;
        den = a1.1;
    }

    (num as u32, den as u32, exact)
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
    pub i_frame_rate: u32,
    pub i_frame_rate_base: u32,
    pub orientation: VideoOrientation,
    pub palette: Option<Vec<u32>>,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            i_chroma: VlcFourcc::default(),
            i_width: 0,
            i_height: 0,
            i_x_offset: 0,
            i_y_offset: 0,
            i_visible_width: 0,
            i_visible_height: 0,
            i_sar_num: 0,
            i_sar_den: 0,
            i_frame_rate: 0,
            i_frame_rate_base: 0,
            orientation: VideoOrientation::Normal,
            palette: None,
        }
    }
}

impl VideoFormat {
    /// `video_format_Init`
    pub fn init(&mut self, chroma: VlcFourcc) {
        *self = Self::default();
        self.i_chroma = chroma;
    }

    /// `video_format_Setup`
    #[allow(clippy::too_many_arguments)]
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
        self.i_chroma = vlc_fourcc_get_video_codec(chroma);
        self.i_width = width;
        self.i_visible_width = visible_width;
        self.i_height = height;
        self.i_visible_height = visible_height;
        self.i_x_offset = 0;
        self.i_y_offset = 0;
        self.orientation = VideoOrientation::Normal;
        let (r_num, r_den, _) = vlc_ureduce(sar_num as u64, sar_den as u64, 0);
        self.i_sar_num = r_num;
        self.i_sar_den = r_den;
    }

    /// `video_format_CopyCrop`
    pub fn copy_crop(&mut self, src: &Self) {
        self.i_x_offset = src.i_x_offset;
        self.i_y_offset = src.i_y_offset;
        self.i_visible_width = src.i_visible_width;
        self.i_visible_height = src.i_visible_height;
    }

    /// `video_format_Clean`
    pub fn clean(&mut self) {
        *self = Self::default();
    }
}

/// Ancillary identifier (`vlc_ancillary_id`).
pub type VlcAncillaryId = u32;

/// Constructs a 4-byte ancillary ID (`VLC_ANCILLARY_ID`).
pub const fn vlc_ancillary_id(a: u8, b: u8, c: u8, d: u8) -> VlcAncillaryId {
    VlcFourcc::from_bytes([a, b, c, d]).0
}

/// Refcounted ancillary payload (`struct vlc_ancillary`).
#[derive(Debug, Clone)]
pub struct VlcAncillary {
    pub id: VlcAncillaryId,
    pub data: Arc<RwLock<Vec<u8>>>,
}

impl VlcAncillary {
    /// Creates an ancillary holding `data` (`vlc_ancillary_Create`).
    pub fn create(id: VlcAncillaryId, data: Vec<u8>) -> Self {
        Self {
            id,
            data: Arc::new(RwLock::new(data)),
        }
    }

    /// Allocates zero-initialized `size` bytes (`malloc` + `vlc_ancillary_Create`).
    pub fn allocate(id: VlcAncillaryId, size: usize) -> Self {
        Self::create(id, vec![0u8; size])
    }

    /// Returns a cloned byte snapshot of the ancillary data.
    pub fn read_bytes(&self) -> Vec<u8> {
        self.data.read().map(|g| g.clone()).unwrap_or_default()
    }
}

/// Collection of ancillaries attached to a picture (`vlc_ancillary_array`).
#[derive(Debug, Clone, Default)]
pub struct VlcAncillaryArray {
    items: Vec<Arc<VlcAncillary>>,
}

impl VlcAncillaryArray {
    pub fn init(&mut self) {
        self.items.clear();
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Inserts an ancillary; if one with the same ID already exists, the new one replaces it.
    pub fn insert(&mut self, ancillary: Arc<VlcAncillary>) {
        if let Some(slot) = self.items.iter_mut().find(|a| a.id == ancillary.id) {
            *slot = ancillary;
        } else {
            self.items.push(ancillary);
        }
    }

    /// Looks up an ancillary by ID (`vlc_ancillary_array_Get`).
    pub fn get(&self, id: VlcAncillaryId) -> Option<&Arc<VlcAncillary>> {
        self.items.iter().find(|a| a.id == id)
    }

    /// Merges `src` into `self`; entries from `src` take precedence on ID conflicts.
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

/// Opaque video context identifier/type (`enum vlc_video_context_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcVideoContextType {
    Vaapi = 1,
    Vdpau,
    Dxva2,
    D3d11va,
    Awindow,
    Nvdec,
    Cvpx,
    Mmal,
    GstDecode,
}

/// Refcounted video hardware/decoder context (`vlc_video_context`).
#[derive(Debug)]
pub struct VlcVideoContext {
    pub context_type: VlcVideoContextType,
    pub private_data: Vec<u8>,
    refs: AtomicUsize,
}

impl VlcVideoContext {
    pub fn create(context_type: VlcVideoContextType, private_size: usize) -> Arc<Self> {
        Arc::new(Self {
            context_type,
            private_data: vec![0u8; private_size],
            refs: AtomicUsize::new(1),
        })
    }

    pub fn hold(self: &Arc<Self>) -> Arc<Self> {
        self.refs.fetch_add(1, Ordering::Relaxed);
        Arc::clone(self)
    }

    pub fn release(&self) -> usize {
        self.refs
            .fetch_update(Ordering::Release, Ordering::Relaxed, |c| c.checked_sub(1))
            .map(|prev| prev - 1)
            .unwrap_or(0)
    }

    pub fn ref_count(&self) -> usize {
        self.refs.load(Ordering::Acquire)
    }
}

/// Hardware/format-specific per-picture context (`picture_context_t`).
pub trait PictureContext: Send + Sync + std::fmt::Debug {
    /// Clones this picture context (`ctx->copy(ctx)`).
    fn copy_context(&self) -> Box<dyn PictureContext>;

    /// Optional associated video context (`ctx->vctx`).
    fn video_context(&self) -> Option<&Arc<VlcVideoContext>> {
        None
    }

    /// Invoked on context destruction (`ctx->destroy(ctx)`).
    fn on_destroy(&mut self) {}
}

/// Simple generic implementation of [`PictureContext`].
#[derive(Debug, Clone)]
pub struct BasicPictureContext {
    pub vctx: Option<Arc<VlcVideoContext>>,
    pub tag: String,
}

impl PictureContext for BasicPictureContext {
    fn copy_context(&self) -> Box<dyn PictureContext> {
        Box::new(Self {
            vctx: self.vctx.as_ref().map(|v| v.hold()),
            tag: self.tag.clone(),
        })
    }

    fn video_context(&self) -> Option<&Arc<VlcVideoContext>> {
        self.vctx.as_ref()
    }
}

/// Backing pixel storage shared safely across planes and clones.
#[derive(Debug, Clone)]
pub struct PlaneStorage {
    pub buffer: Arc<RwLock<Vec<u8>>>,
    pub offset: usize,
    pub len: usize,
}

impl PlaneStorage {
    pub fn from_vec(data: Vec<u8>) -> Self {
        let len = data.len();
        Self {
            buffer: Arc::new(RwLock::new(data)),
            offset: 0,
            len,
        }
    }

    pub fn from_shared(buffer: Arc<RwLock<Vec<u8>>>, offset: usize, len: usize) -> Self {
        Self {
            buffer,
            offset,
            len,
        }
    }

    /// Reads a slice copy of the plane's bytes.
    pub fn to_vec(&self) -> Vec<u8> {
        let guard = self.buffer.read().expect("plane buffer poisoned");
        let end = self.offset.saturating_add(self.len).min(guard.len());
        if self.offset >= end {
            return Vec::new();
        }
        guard[self.offset..end].to_vec()
    }
}

/// Description of a planar graphic field (`plane_t`).
#[derive(Debug, Clone, Default)]
pub struct Plane {
    /// Backing pixel storage (`p_pixels`).
    pub storage: Option<PlaneStorage>,
    /// Number of lines, including margins (`i_lines`).
    pub i_lines: i32,
    /// Number of bytes in a line, including margins (`i_pitch`).
    pub i_pitch: i32,
    /// Size of a macropixel (`i_pixel_pitch`).
    pub i_pixel_pitch: i32,
    /// Number of visible lines (`i_visible_lines`).
    pub i_visible_lines: i32,
    /// Number of bytes for visible pixels per line (`i_visible_pitch`).
    pub i_visible_pitch: i32,
}

impl Plane {
    /// Returns a copy of the plane's bytes if backing storage is attached.
    pub fn read_bytes(&self) -> Option<Vec<u8>> {
        self.storage.as_ref().map(PlaneStorage::to_vec)
    }

    /// Fills the plane's backing slice with a constant byte value (helper for tests/callers).
    pub fn fill(&mut self, value: u8) {
        if let Some(st) = &self.storage {
            let mut guard = st.buffer.write().expect("plane buffer poisoned");
            let end = st.offset.saturating_add(st.len).min(guard.len());
            if st.offset < end {
                guard[st.offset..end].fill(value);
            }
        }
    }
}

/// Allocated picture buffer descriptor (`picture_buffer_t`).
#[derive(Debug, Clone)]
pub struct PictureBuffer {
    pub fd: i32,
    pub base: Arc<RwLock<Vec<u8>>>,
    pub size: usize,
    pub offset: usize,
}

/// Per-plane input descriptor for [`picture_new_from_resource`] (`picture_resource_t` plane entry).
#[derive(Debug, Clone, Default)]
pub struct PlaneResource {
    pub storage: Option<PlaneStorage>,
    pub i_lines: i32,
    pub i_pitch: i32,
}

/// Destroy callback for [`PictureResource`].
pub type PictureDestroyCallback = Arc<dyn Fn(&mut Picture) + Send + Sync>;

/// External resource descriptor for [`picture_new_from_resource`] (`picture_resource_t`).
#[derive(Clone, Default)]
pub struct PictureResource {
    pub p_sys: Option<Arc<dyn Any + Send + Sync>>,
    pub pf_destroy: Option<PictureDestroyCallback>,
    pub p: [PlaneResource; PICTURE_PLANE_MAX],
}

impl std::fmt::Debug for PictureResource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PictureResource")
            .field("has_p_sys", &self.p_sys.is_some())
            .field("has_pf_destroy", &self.pf_destroy.is_some())
            .field("p", &self.p)
            .finish()
    }
}

/// Video picture (`picture_t` + `picture_priv_t` + optional `picture_buffer_t`).
pub struct Picture {
    pub format: VideoFormat,
    pub p: [Plane; PICTURE_PLANE_MAX],
    pub i_planes: usize,

    pub date: VlcTick,
    pub b_force: bool,
    pub b_still: bool,

    pub b_progressive: bool,
    pub b_top_field_first: bool,
    pub b_multiview_left_eye: bool,
    pub i_nb_fields: u32,
    pub context: Option<Box<dyn PictureContext>>,

    pub p_sys: Option<Arc<dyn Any + Send + Sync>>,

    // `picture_priv_t` fields:
    refs: AtomicUsize,
    gc_destroy: Option<PictureDestroyCallback>,
    gc_opaque: Option<Arc<Mutex<Picture>>>,
    ancillaries: VlcAncillaryArray,
    res: Option<PictureBuffer>,
}

/// Thread-safe shared reference handle to a [`Picture`], enabling [`picture_hold`],
/// [`picture_release`], and [`picture_clone`].
pub type SharedPicture = Arc<Mutex<Picture>>;

impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Picture")
            .field("format", &self.format)
            .field("i_planes", &self.i_planes)
            .field("date", &self.date)
            .field("b_force", &self.b_force)
            .field("b_still", &self.b_still)
            .field("b_progressive", &self.b_progressive)
            .field("b_top_field_first", &self.b_top_field_first)
            .field("i_nb_fields", &self.i_nb_fields)
            .field("refs", &self.refs.load(Ordering::Relaxed))
            .field("ancillaries_count", &self.ancillaries.len())
            .finish()
    }
}

impl Default for Picture {
    fn default() -> Self {
        Self {
            format: VideoFormat::default(),
            p: std::array::from_fn(|_| Plane::default()),
            i_planes: 0,
            date: VLC_TICK_INVALID,
            b_force: false,
            b_still: false,
            b_progressive: false,
            b_top_field_first: false,
            b_multiview_left_eye: false,
            i_nb_fields: 0,
            context: None,
            p_sys: None,
            refs: AtomicUsize::new(1),
            gc_destroy: None,
            gc_opaque: None,
            ancillaries: VlcAncillaryArray::default(),
            res: None,
        }
    }
}

impl Picture {
    /// Returns the current reference count (`vlc_atomic_rc_get(&picture->refs)`).
    pub fn ref_count(&self) -> usize {
        self.refs.load(Ordering::Acquire)
    }

    /// Returns the associated [`VlcVideoContext`] if a context is attached (`picture_GetVideoContext`).
    pub fn video_context(&self) -> Option<&Arc<VlcVideoContext>> {
        self.context.as_ref().and_then(|c| c.video_context())
    }

    /// Swaps the U and V planes of a 3-plane picture (`picture_SwapUV`).
    pub fn swap_uv(&mut self) {
        assert_eq!(self.i_planes, 3);
        self.p.swap(U_PLANE, V_PLANE);
    }

    /// Converts an owned [`Picture`] into a [`SharedPicture`] handle.
    pub fn into_shared(self) -> SharedPicture {
        Arc::new(Mutex::new(self))
    }
}

/// Destroys and clears `picture->context` (`PictureDestroyContext`).
fn picture_destroy_context(picture: &mut Picture) {
    if let Some(mut ctx) = picture.context.take() {
        let vctx = ctx.video_context().cloned();
        ctx.on_destroy();
        if let Some(v) = vctx {
            let _ = v.release();
        }
    }
}

/// No-op destructor for resource-backed pictures without custom `pf_destroy` (`picture_DestroyDummy`).
fn picture_destroy_dummy(_picture: &mut Picture) {}

/// Destructor for format-allocated pictures (`picture_DestroyFromFormat`).
fn picture_destroy_from_format(picture: &mut Picture) {
    if let Some(res) = picture.res.take() {
        picture_deallocate(res.fd, res.base, res.size);
    }
}

/// Allocates a 64-byte-aligned software picture buffer (`picture_Allocate`).
///
/// Mirrors `assert((size % 64) == 0); *fdp = -1;`.
pub fn picture_allocate(size: usize) -> VlcResult<(i32, Arc<RwLock<Vec<u8>>>)> {
    assert_eq!(size % PICTURE_ALIGNMENT, 0);
    let mut vec = Vec::new();
    vec.try_reserve_exact(size).map_err(|_| VlcError::NoMem)?;
    vec.resize(size, 0);
    Ok((-1, Arc::new(RwLock::new(vec))))
}

/// Deallocates a picture buffer allocated by [`picture_allocate`] (`picture_Deallocate`).
pub fn picture_deallocate(fd: i32, base: Arc<RwLock<Vec<u8>>>, size: usize) {
    assert_eq!(fd, -1);
    assert_eq!(size % PICTURE_ALIGNMENT, 0);
    drop(base);
}

/// Resets dynamic picture properties, context, and ancillaries (`picture_Reset`).
pub fn picture_reset(picture: &mut Picture) {
    picture.date = VLC_TICK_INVALID;
    picture.b_force = false;
    picture.b_still = false;
    picture.b_progressive = false;
    picture.i_nb_fields = 2;
    picture.b_top_field_first = false;
    picture_destroy_context(picture);
    picture.ancillaries.clear();
}

/// Computes plane geometries on `picture` from `fmt` without allocating pixel memory (`picture_Setup`).
pub fn picture_setup(picture: &mut Picture, fmt: &VideoFormat) -> VlcResult<()> {
    let dsc = vlc_fourcc_get_chroma_description(fmt.i_chroma).ok_or_else(|| {
        VlcError::Unsupported(format!("unknown chroma {}", fmt.i_chroma))
    })?;

    picture.i_planes = 0;
    for plane in &mut picture.p {
        plane.storage = None;
        plane.i_pixel_pitch = 0;
    }

    picture.i_nb_fields = 2;

    picture.format.setup(
        fmt.i_chroma,
        fmt.i_width,
        fmt.i_height,
        fmt.i_visible_width,
        fmt.i_visible_height,
        fmt.i_sar_num,
        fmt.i_sar_den,
    );

    if fmt.i_x_offset < fmt.i_width
        && fmt.i_y_offset < fmt.i_height
        && fmt.i_visible_width > 0
        && fmt
            .i_x_offset
            .checked_add(fmt.i_visible_width)
            .is_some_and(|end| end <= fmt.i_width)
        && fmt.i_visible_height > 0
        && fmt
            .i_y_offset
            .checked_add(fmt.i_visible_height)
            .is_some_and(|end| end <= fmt.i_height)
    {
        picture.format.copy_crop(fmt);
    }

    let mut modulo_w: u32 = 1;
    let mut modulo_h: u32 = 1;

    for i in 0..dsc.plane_count {
        let w_align = 64u32
            .checked_mul(dsc.p[i].w.den)
            .ok_or_else(|| VlcError::Generic("width alignment overflow".into()))?;
        let h_align = 16u32
            .checked_mul(dsc.p[i].h.den)
            .ok_or_else(|| VlcError::Generic("height alignment overflow".into()))?;
        modulo_w = lcm(modulo_w, w_align)
            .ok_or_else(|| VlcError::Generic("width LCM overflow".into()))?;
        modulo_h = lcm(modulo_h, h_align)
            .ok_or_else(|| VlcError::Generic("height LCM overflow".into()))?;
    }
    modulo_h = lcm(modulo_h, 32)
        .ok_or_else(|| VlcError::Generic("height LCM(32) overflow".into()))?;

    let padded_w = fmt
        .i_width
        .checked_add(modulo_w - 1)
        .ok_or_else(|| VlcError::Generic("width overflow".into()))?;
    let padded_h = fmt
        .i_height
        .checked_add(modulo_h - 1)
        .ok_or_else(|| VlcError::Generic("height overflow".into()))?;

    let width = padded_w / modulo_w * modulo_w;
    let height = padded_h / modulo_h * modulo_h;

    for i in 0..dsc.plane_count {
        let h = dsc.p[i].h;
        let w = dsc.p[i].w;

        let mul_height = height
            .checked_mul(h.num)
            .ok_or_else(|| VlcError::Generic("plane height overflow".into()))?
            / h.den;
        if mul_height > i32::MAX as u32 {
            return Err(VlcError::Generic("plane height exceeds i32::MAX".into()));
        }

        let vis_lines = ((fmt.i_visible_height as u64 + (h.den as u64 - 1)) / h.den as u64)
            .checked_mul(h.num as u64)
            .and_then(|v| i32::try_from(v).ok())
            .ok_or_else(|| VlcError::Generic("visible lines overflow".into()))?;

        let mul_width = width
            .checked_mul(w.num)
            .ok_or_else(|| VlcError::Generic("plane width overflow".into()))?
            / w.den;
        let mul_width = mul_width
            .checked_mul(dsc.pixel_size)
            .ok_or_else(|| VlcError::Generic("plane pitch overflow".into()))?;
        if mul_width > i32::MAX as u32 {
            return Err(VlcError::Generic("plane pitch exceeds i32::MAX".into()));
        }

        let vis_pitch = ((fmt.i_visible_width as u64 + (w.den as u64 - 1)) / w.den as u64)
            .checked_mul(w.num as u64)
            .and_then(|v| v.checked_mul(dsc.pixel_size as u64))
            .and_then(|v| i32::try_from(v).ok())
            .ok_or_else(|| VlcError::Generic("visible pitch overflow".into()))?;

        let p = &mut picture.p[i];
        p.i_lines = mul_height as i32;
        p.i_visible_lines = vis_lines;
        p.i_pitch = mul_width as i32;
        p.i_visible_pitch = vis_pitch;
        p.i_pixel_pitch = dsc.pixel_size as i32;

        assert_eq!(p.i_pitch % PICTURE_ALIGNMENT as i32, 0);
    }

    picture.i_planes = dsc.plane_count;
    Ok(())
}

/// Initializes a [`Picture`] from format and resource metadata (`picture_InitPrivate`).
fn picture_init_private(
    fmt: &VideoFormat,
    picture: &mut Picture,
    resource: &PictureResource,
) -> VlcResult<()> {
    *picture = Picture::default();
    picture.date = VLC_TICK_INVALID;
    picture.format = fmt.clone();

    if let Err(e) = picture_setup(picture, fmt) {
        picture.format.clean();
        return Err(e);
    }

    picture.refs.store(1, Ordering::Release);
    picture.gc_opaque = None;
    picture.p_sys = resource.p_sys.clone();
    picture.gc_destroy = Some(
        resource
            .pf_destroy
            .clone()
            .unwrap_or_else(|| Arc::new(picture_destroy_dummy)),
    );
    picture.ancillaries.init();
    Ok(())
}

/// Creates a new [`Picture`] wrapping caller-supplied plane resources (`picture_NewFromResource`).
pub fn picture_new_from_resource(
    fmt: &VideoFormat,
    resource: &PictureResource,
) -> VlcResult<Picture> {
    let mut picture = Picture::default();
    picture_init_private(fmt, &mut picture, resource)?;

    for i in 0..picture.i_planes {
        picture.p[i].storage = resource.p[i].storage.clone();
        picture.p[i].i_lines = resource.p[i].i_lines;
        picture.p[i].i_pitch = resource.p[i].i_pitch;
    }

    Ok(picture)
}

/// Creates a new [`Picture`] and allocates its plane buffer according to `fmt` (`picture_NewFromFormat`).
pub fn picture_new_from_format(fmt: &VideoFormat) -> VlcResult<Picture> {
    let mut picture = Picture::default();
    let res_spec = PictureResource {
        p_sys: None,
        pf_destroy: Some(Arc::new(picture_destroy_from_format)),
        p: std::array::from_fn(|_| PlaneResource::default()),
    };

    picture_init_private(fmt, &mut picture, &res_spec)?;

    if picture.i_planes == 0 {
        picture.p_sys = None;
        return Ok(picture);
    }

    assert!(picture.i_planes <= PICTURE_PLANE_MAX);
    let mut plane_sizes = [0usize; PICTURE_PLANE_MAX];
    let mut pic_size: usize = 0;

    for (i, slot) in plane_sizes.iter_mut().enumerate().take(picture.i_planes) {
        let p = &picture.p[i];
        let pitch = usize::try_from(p.i_pitch)
            .map_err(|_| VlcError::Generic("negative plane pitch".into()))?;
        let lines = usize::try_from(p.i_lines)
            .map_err(|_| VlcError::Generic("negative plane lines".into()))?;
        let plane_sz = pitch
            .checked_mul(lines)
            .ok_or_else(|| VlcError::Generic("plane byte size overflow".into()))?;
        pic_size = pic_size
            .checked_add(plane_sz)
            .ok_or_else(|| VlcError::Generic("picture byte size overflow".into()))?;
        *slot = plane_sz;
    }

    if pic_size >= PICTURE_SW_SIZE_MAX {
        picture.format.clean();
        return Err(VlcError::Generic(format!(
            "picture size {pic_size} exceeds PICTURE_SW_SIZE_MAX ({PICTURE_SW_SIZE_MAX})"
        )));
    }

    let (fd, buf) = picture_allocate(pic_size)?;

    picture.res = Some(PictureBuffer {
        fd,
        base: Arc::clone(&buf),
        size: pic_size,
        offset: 0,
    });

    let mut offset = 0usize;
    for (i, &plane_sz) in plane_sizes.iter().enumerate().take(picture.i_planes) {
        picture.p[i].storage = Some(PlaneStorage::from_shared(
            Arc::clone(&buf),
            offset,
            plane_sz,
        ));
        offset += plane_sz;
    }

    Ok(picture)
}

/// Creates a new [`Picture`] for a chroma, dimensions, and sample aspect ratio (`picture_New`).
pub fn picture_new(
    chroma: VlcFourcc,
    width: u32,
    height: u32,
    sar_num: u32,
    sar_den: u32,
) -> VlcResult<Picture> {
    let mut fmt = VideoFormat::default();
    fmt.init(VlcFourcc::default());
    fmt.setup(chroma, width, height, width, height, sar_num, sar_den);
    picture_new_from_format(&fmt)
}

/// Destroys a picture whose reference count has reached zero (`picture_Destroy`).
pub fn picture_destroy(picture: &mut Picture) {
    assert_eq!(picture.ref_count(), 0);
    picture_destroy_context(picture);
    let destroy = picture
        .gc_destroy
        .take()
        .expect("picture gc.destroy must be set");
    destroy(picture);
    picture.ancillaries.clear();
    picture.format.clean();
}

/// Increments the reference count of a shared picture (`picture_Hold`).
pub fn picture_hold(picture: &SharedPicture) -> SharedPicture {
    {
        let guard = picture.lock().expect("picture mutex poisoned");
        guard.refs.fetch_add(1, Ordering::Relaxed);
    }
    Arc::clone(picture)
}

/// Decrements the reference count of a shared picture and destroys it at zero (`picture_Release`).
///
/// Returns `true` if the reference count reached `0` and [`picture_destroy`] ran.
pub fn picture_release(picture: &SharedPicture) -> bool {
    let mut guard = picture.lock().expect("picture mutex poisoned");
    let prev = guard
        .refs
        .fetch_update(Ordering::Release, Ordering::Relaxed, |c| c.checked_sub(1))
        .expect("picture_release called with refcount 0");
    if prev == 1 {
        std::sync::atomic::fence(Ordering::Acquire);
        picture_destroy(&mut guard);
        true
    } else {
        false
    }
}

/// Copies pixel data from `src` plane to `dst` plane (`plane_CopyPixels`).
///
/// Uses the fast single-memcpy path when pitches match and `src.i_pitch < 2 * src.i_visible_pitch`;
/// otherwise copies line-by-line up to `min(visible_pitch)` x `min(visible_lines)`.
pub fn plane_copy_pixels(dst: &mut Plane, src: &Plane) {
    let width = dst.i_visible_pitch.min(src.i_visible_pitch).max(0) as usize;
    let height = dst.i_visible_lines.min(src.i_visible_lines).max(0) as usize;

    if width == 0 || height == 0 {
        return;
    }

    let (Some(dst_st), Some(src_st)) = (&dst.storage, &src.storage) else {
        return;
    };

    let src_pitch = src.i_pitch.max(0) as usize;
    let dst_pitch = dst.i_pitch.max(0) as usize;
    let src_vis_pitch = src.i_visible_pitch.max(0) as usize;

    let fast_path = src.i_pitch == dst.i_pitch && src_pitch < 2 * src_vis_pitch;

    if Arc::ptr_eq(&dst_st.buffer, &src_st.buffer) {
        let mut buf = dst_st.buffer.write().expect("plane buffer poisoned");
        if fast_path {
            let count = (src_pitch * height)
                .min(src_st.len)
                .min(dst_st.len)
                .min(buf.len().saturating_sub(src_st.offset))
                .min(buf.len().saturating_sub(dst_st.offset));
            buf.copy_within(src_st.offset..src_st.offset + count, dst_st.offset);
        } else {
            // Copy line by line; iterate backwards if dst overlaps after src in the same buffer.
            let forward = dst_st.offset <= src_st.offset;
            for line_idx in 0..height {
                let line = if forward { line_idx } else { height - 1 - line_idx };
                let s_off = src_st.offset + line * src_pitch;
                let d_off = dst_st.offset + line * dst_pitch;
                if s_off + width <= buf.len() && d_off + width <= buf.len() {
                    buf.copy_within(s_off..s_off + width, d_off);
                }
            }
        }
        return;
    }

    // Distinct backing buffers: lock in address order to guarantee zero AB-BA deadlocks.
    let src_ptr = Arc::as_ptr(&src_st.buffer) as usize;
    let dst_ptr = Arc::as_ptr(&dst_st.buffer) as usize;
    let (src_guard, mut dst_guard) = if src_ptr < dst_ptr {
        let s = src_st.buffer.read().expect("src plane buffer poisoned");
        let d = dst_st.buffer.write().expect("dst plane buffer poisoned");
        (s, d)
    } else {
        let d = dst_st.buffer.write().expect("dst plane buffer poisoned");
        let s = src_st.buffer.read().expect("src plane buffer poisoned");
        (s, d)
    };

    if fast_path {
        let count = (src_pitch * height)
            .min(src_st.len)
            .min(dst_st.len)
            .min(src_guard.len().saturating_sub(src_st.offset))
            .min(dst_guard.len().saturating_sub(dst_st.offset));
        dst_guard[dst_st.offset..dst_st.offset + count]
            .copy_from_slice(&src_guard[src_st.offset..src_st.offset + count]);
    } else {
        for line in 0..height {
            let s_off = src_st.offset + line * src_pitch;
            let d_off = dst_st.offset + line * dst_pitch;
            if s_off + width <= src_guard.len() && d_off + width <= dst_guard.len() {
                dst_guard[d_off..d_off + width].copy_from_slice(&src_guard[s_off..s_off + width]);
            }
        }
    }
}

/// Copies picture dynamic properties and merges ancillaries (`picture_CopyProperties`).
pub fn picture_copy_properties(dst: &mut Picture, src: &Picture) {
    dst.date = src.date;
    dst.b_force = src.b_force;
    dst.b_still = src.b_still;

    dst.b_progressive = src.b_progressive;
    dst.i_nb_fields = src.i_nb_fields;
    dst.b_top_field_first = src.b_top_field_first;

    dst.ancillaries.merge(&src.ancillaries);
}

/// Copies all plane pixels and clones the hardware context (`picture_CopyPixels`).
pub fn picture_copy_pixels(dst: &mut Picture, src: &Picture) {
    let plane_count = src.i_planes.min(dst.i_planes).min(PICTURE_PLANE_MAX);
    for i in 0..plane_count {
        plane_copy_pixels(&mut dst.p[i], &src.p[i]);
    }

    assert!(dst.context.is_none());
    if let Some(ctx) = &src.context {
        dst.context = Some(ctx.copy_context());
    }
}

/// Copies both pixels and properties from `src` to `dst` (`picture_Copy`).
pub fn picture_copy(dst: &mut Picture, src: &Picture) {
    picture_copy_pixels(dst, src);
    picture_copy_properties(dst, src);
}

/// Destroy callback for shallow clones (`picture_DestroyClone`).
fn picture_destroy_clone(clone: &mut Picture) {
    if let Some(parent) = clone.gc_opaque.take() {
        picture_release(&parent);
    }
}

/// Creates a shallow clone with custom destroy callback and parent handle (`picture_InternalClone`).
pub fn picture_internal_clone(
    picture: &SharedPicture,
    pf_destroy: PictureDestroyCallback,
    opaque: Option<SharedPicture>,
) -> VlcResult<SharedPicture> {
    let (res, format, context_copy) = {
        let guard = picture.lock().expect("picture mutex poisoned");
        let mut res = PictureResource {
            p_sys: guard.p_sys.clone(),
            pf_destroy: Some(pf_destroy),
            p: std::array::from_fn(|_| PlaneResource::default()),
        };

        for i in 0..guard.i_planes.min(PICTURE_PLANE_MAX) {
            res.p[i] = PlaneResource {
                storage: guard.p[i].storage.clone(),
                i_lines: guard.p[i].i_lines,
                i_pitch: guard.p[i].i_pitch,
            };
        }

        let ctx_copy = guard.context.as_ref().map(|c| c.copy_context());
        (res, guard.format.clone(), ctx_copy)
    };

    let mut clone = picture_new_from_resource(&format, &res)?;
    clone.gc_opaque = opaque;
    clone.context = context_copy;
    let _ = picture_hold(picture);
    Ok(clone.into_shared())
}

/// Creates a shallow clone sharing plane buffers and holding a refcount on `picture` (`picture_Clone`).
pub fn picture_clone(picture: &SharedPicture) -> VlcResult<SharedPicture> {
    let clone = picture_internal_clone(
        picture,
        Arc::new(picture_destroy_clone),
        Some(Arc::clone(picture)),
    )?;

    {
        let src_guard = picture.lock().expect("picture mutex poisoned");
        let mut clone_guard = clone.lock().expect("clone mutex poisoned");
        clone_guard.ancillaries.merge(&src_guard.ancillaries);
    }

    Ok(clone)
}

/// Merges `src_array` into `pic`'s ancillaries (`picture_MergeAncillaries`).
pub fn picture_merge_ancillaries(pic: &mut Picture, src_array: &VlcAncillaryArray) {
    pic.ancillaries.merge(src_array);
}

/// Merges `src_array` into `pic`'s ancillaries and clears `src_array` (`picture_MergeAndClearAncillaries`).
pub fn picture_merge_and_clear_ancillaries(pic: &mut Picture, src_array: &mut VlcAncillaryArray) {
    pic.ancillaries.merge_and_clear(src_array);
}

/// Attaches an ancillary to `pic` (`picture_AttachAncillary`).
pub fn picture_attach_ancillary(pic: &mut Picture, ancillary: Arc<VlcAncillary>) {
    pic.ancillaries.insert(ancillary);
}

/// Allocates a zero-initialized ancillary buffer of `size` bytes and attaches it (`picture_AttachNewAncillary`).
pub fn picture_attach_new_ancillary(
    pic: &mut Picture,
    id: VlcAncillaryId,
    size: usize,
) -> Arc<RwLock<Vec<u8>>> {
    let ancillary = Arc::new(VlcAncillary::allocate(id, size));
    let data_handle = Arc::clone(&ancillary.data);
    picture_attach_ancillary(pic, ancillary);
    data_handle
}

/// Retrieves an ancillary attached to `pic` by ID (`picture_GetAncillary`).
pub fn picture_get_ancillary(pic: &Picture, id: VlcAncillaryId) -> Option<&Arc<VlcAncillary>> {
    pic.ancillaries.get(id)
}

/// Image encoder interface used by [`picture_export`] (`image_handler_t` / `image_Write`).
pub trait ImageEncoder {
    fn write_image(
        &mut self,
        picture: &Picture,
        fmt_in: &VideoFormat,
        codec: VlcFourcc,
        fmt_out: &VideoFormat,
    ) -> VlcResult<VlcFrame>;
}

/// Computes input-crop and output formats for [`picture_export`] matching `src/misc/picture.c`.
pub fn picture_export_compute_formats(
    picture_format: &VideoFormat,
    override_width: i32,
    override_height: i32,
    crop: bool,
) -> VlcResult<(VideoFormat, VideoFormat)> {
    let mut fmt_in = picture_format.clone();
    if fmt_in.i_sar_num == 0 || fmt_in.i_sar_den == 0 {
        fmt_in.i_sar_num = 1;
        fmt_in.i_sar_den = 1;
    }

    let mut fmt_out = VideoFormat::default();
    fmt_out.i_sar_num = 1;
    fmt_out.i_sar_den = 1;

    let (i_width, i_height) = if fmt_in.i_visible_width > 0 && fmt_in.i_visible_height > 0 {
        (fmt_in.i_visible_width, fmt_in.i_visible_height)
    } else {
        (fmt_in.i_width, fmt_in.i_height)
    };

    if i_width == 0 || i_height == 0 {
        return Err(VlcError::InvalidArg(
            "picture_export requires non-zero source dimensions".into(),
        ));
    }

    let (i_original_width, i_original_height) = if fmt_in.i_sar_num >= fmt_in.i_sar_den {
        let w = (i_width as u64 * fmt_in.i_sar_num as u64) / fmt_in.i_sar_den as u64;
        (w as u32, i_height)
    } else {
        let h = (i_height as u64 * fmt_in.i_sar_den as u64) / fmt_in.i_sar_num as u64;
        (i_width, h as u32)
    };

    if crop && override_width > 0 && override_height > 0 {
        let f_ar_dest = override_width as f32 / override_height as f32;
        let f_ar_src = i_width as f32 / i_height as f32;
        let (i_crop_width, i_crop_height) = if f_ar_dest > f_ar_src {
            let cw = i_width;
            let ch = (cw as f32 / f_ar_dest) as u32;
            (cw, ch)
        } else {
            let ch = i_height;
            let cw = (ch as f32 * f_ar_dest) as u32;
            (cw, ch)
        };
        fmt_out.i_width = override_width as u32;
        fmt_out.i_height = override_height as u32;
        fmt_in.i_visible_width = i_crop_width;
        fmt_in.i_visible_height = i_crop_height;
        fmt_in.i_x_offset += i_width.saturating_sub(i_crop_width) / 2;
        fmt_in.i_y_offset += i_height.saturating_sub(i_crop_height) / 2;
    } else {
        fmt_out.i_width = if override_width < 0 {
            i_original_width
        } else {
            override_width as u32
        };
        fmt_out.i_height = if override_height < 0 {
            i_original_height
        } else {
            override_height as u32
        };
    }

    if fmt_out.i_height == 0 && fmt_out.i_width > 0 {
        let h = (i_height as u64 * fmt_out.i_width as u64 * fmt_in.i_sar_den as u64)
            / i_width as u64
            / fmt_in.i_sar_num as u64;
        fmt_out.i_height = h as u32;
    } else if fmt_out.i_width == 0 && fmt_out.i_height > 0 {
        let w = (i_width as u64 * fmt_out.i_height as u64 * fmt_in.i_sar_num as u64)
            / i_height as u64
            / fmt_in.i_sar_den as u64;
        fmt_out.i_width = w as u32;
    }

    fmt_out.i_visible_width = fmt_out.i_width;
    fmt_out.i_visible_height = fmt_out.i_height;

    Ok((fmt_in, fmt_out))
}

/// Exports `picture` into an encoded [`VlcFrame`] using `encoder` (`picture_Export`).
pub fn picture_export<E: ImageEncoder>(
    encoder: &mut E,
    out_fmt: Option<&mut VideoFormat>,
    picture: &Picture,
    codec: VlcFourcc,
    override_width: i32,
    override_height: i32,
    crop: bool,
) -> VlcResult<VlcFrame> {
    let (fmt_in, fmt_out) =
        picture_export_compute_formats(&picture.format, override_width, override_height, crop)?;

    let mut frame = encoder.write_image(picture, &fmt_in, codec, &fmt_out)?;
    frame.pts = picture.date;
    frame.dts = picture.date;

    if let Some(dst_fmt) = out_fmt {
        *dst_fmt = fmt_out;
    }

    Ok(frame)
}

/// Simple registry helper mapping ancillary metadata in standalone snapshots (unused by C ABI, helpful for debugging).
pub fn picture_ancillary_snapshot(pic: &Picture) -> HashMap<VlcAncillaryId, Vec<u8>> {
    pic.ancillaries
        .items
        .iter()
        .map(|a| (a.id, a.read_bytes()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockEncoder;

    impl ImageEncoder for MockEncoder {
        fn write_image(
            &mut self,
            _picture: &Picture,
            _fmt_in: &VideoFormat,
            codec: VlcFourcc,
            fmt_out: &VideoFormat,
        ) -> VlcResult<VlcFrame> {
            let mut payload = Vec::from(codec.to_bytes());
            payload.extend_from_slice(&fmt_out.i_width.to_le_bytes());
            payload.extend_from_slice(&fmt_out.i_height.to_le_bytes());
            Ok(VlcFrame::new(payload))
        }
    }

    #[test]
    fn picture_new_i420_layout_and_alignment() {
        let pic = picture_new(VlcFourcc::from_bytes(*b"I420"), 100, 50, 1, 1)
            .expect("I420 picture allocation succeeds");
        assert_eq!(pic.i_planes, 3);
        assert_eq!(pic.date, VLC_TICK_INVALID);
        assert_eq!(pic.i_nb_fields, 2);

        // I420: w_den=2 -> modulo_w = 128; h_den=2 -> modulo_h = 32
        // 100 aligned up to 128 -> 128; 50 aligned up to 64 -> 64
        assert_eq!(pic.p[Y_PLANE].i_pitch, 128);
        assert_eq!(pic.p[Y_PLANE].i_lines, 64);
        assert_eq!(pic.p[Y_PLANE].i_visible_pitch, 100);
        assert_eq!(pic.p[Y_PLANE].i_visible_lines, 50);

        assert_eq!(pic.p[U_PLANE].i_pitch, 64);
        assert_eq!(pic.p[U_PLANE].i_lines, 32);
        assert_eq!(pic.p[V_PLANE].i_pitch, 64);
        assert_eq!(pic.p[V_PLANE].i_lines, 32);

        for i in 0..pic.i_planes {
            assert_eq!(pic.p[i].i_pitch % 64, 0);
            assert!(pic.p[i].storage.is_some());
        }
    }

    #[test]
    fn picture_copy_and_swap_uv() {
        let mut src = picture_new(VlcFourcc::from_bytes(*b"I420"), 64, 32, 4, 3).unwrap();
        let mut dst = picture_new(VlcFourcc::from_bytes(*b"I420"), 64, 32, 4, 3).unwrap();

        src.date = vlc_tick_from_ms(1250);
        src.b_progressive = true;
        src.p[Y_PLANE].fill(0xAA);
        src.p[U_PLANE].fill(0xBB);
        src.p[V_PLANE].fill(0xCC);
        let anc_id = vlc_ancillary_id(b'T', b'E', b'S', b'T');
        let anc_buf = picture_attach_new_ancillary(&mut src, anc_id, 4);
        anc_buf.write().unwrap().copy_from_slice(&[1, 2, 3, 4]);

        picture_copy(&mut dst, &src);
        assert_eq!(dst.date, vlc_tick_from_ms(1250));
        assert!(dst.b_progressive);
        assert_eq!(dst.p[Y_PLANE].read_bytes().unwrap()[0], 0xAA);
        assert_eq!(dst.p[U_PLANE].read_bytes().unwrap()[0], 0xBB);
        assert_eq!(dst.p[V_PLANE].read_bytes().unwrap()[0], 0xCC);
        assert_eq!(
            picture_get_ancillary(&dst, anc_id).unwrap().read_bytes(),
            vec![1, 2, 3, 4]
        );

        dst.swap_uv();
        assert_eq!(dst.p[U_PLANE].read_bytes().unwrap()[0], 0xCC);
        assert_eq!(dst.p[V_PLANE].read_bytes().unwrap()[0], 0xBB);
    }

    #[test]
    fn picture_clone_and_refcount_lifecycle() {
        let mut orig = picture_new(VlcFourcc::from_bytes(*b"RGBA"), 32, 16, 1, 1).unwrap();
        orig.p[0].fill(0x55);
        orig.context = Some(Box::new(BasicPictureContext {
            vctx: Some(VlcVideoContext::create(VlcVideoContextType::Vaapi, 8)),
            tag: "vaapi".into(),
        }));
        let shared = orig.into_shared();
        assert_eq!(shared.lock().unwrap().ref_count(), 1);

        let clone = picture_clone(&shared).expect("clone succeeds");
        assert_eq!(shared.lock().unwrap().ref_count(), 2);
        assert_eq!(clone.lock().unwrap().ref_count(), 1);
        assert_eq!(clone.lock().unwrap().p[0].read_bytes().unwrap()[0], 0x55);

        // Releasing original first only drops its refcount from 2 -> 1.
        assert!(!picture_release(&shared));
        assert_eq!(shared.lock().unwrap().ref_count(), 1);

        // Releasing clone drops clone to 0 and triggers picture_DestroyClone -> releases original to 0.
        assert!(picture_release(&clone));
        assert_eq!(shared.lock().unwrap().ref_count(), 0);
    }

    #[test]
    fn picture_export_crop_and_scaling() {
        let mut pic = picture_new(VlcFourcc::from_bytes(*b"I420"), 1920, 1080, 1, 1).unwrap();
        pic.date = vlc_tick_from_sec(42);
        let mut encoder = MockEncoder;
        let mut out_fmt = VideoFormat::default();

        // Scale keeping aspect ratio when only width is specified (height == 0).
        let frame = picture_export(
            &mut encoder,
            Some(&mut out_fmt),
            &pic,
            VlcFourcc::from_bytes(*b"png "),
            960,
            0,
            false,
        )
        .unwrap();
        assert_eq!(out_fmt.i_width, 960);
        assert_eq!(out_fmt.i_height, 540);
        assert_eq!(frame.pts, vlc_tick_from_sec(42));
        assert_eq!(frame.dts, vlc_tick_from_sec(42));

        // Center crop 16:9 -> 1:1 square thumbnail (1080x1080 -> 200x200).
        let (fmt_in, fmt_out) = picture_export_compute_formats(&pic.format, 200, 200, true).unwrap();
        assert_eq!(fmt_out.i_width, 200);
        assert_eq!(fmt_out.i_height, 200);
        assert_eq!(fmt_in.i_visible_width, 1080);
        assert_eq!(fmt_in.i_visible_height, 1080);
        assert_eq!(fmt_in.i_x_offset, (1920 - 1080) / 2);
        assert_eq!(fmt_in.i_y_offset, 0);
    }

    #[test]
    fn picture_reset_clears_state_and_ancillaries() {
        let mut pic = picture_new(VlcFourcc::from_bytes(*b"NV12"), 64, 64, 1, 1).unwrap();
        pic.date = vlc_tick_from_ms(500);
        pic.b_force = true;
        pic.b_still = true;
        pic.b_progressive = true;
        pic.i_nb_fields = 3;
        pic.b_top_field_first = true;
        let _ = picture_attach_new_ancillary(&mut pic, vlc_ancillary_id(b'D', b'O', b'V', b'I'), 8);

        picture_reset(&mut pic);
        assert_eq!(pic.date, VLC_TICK_INVALID);
        assert!(!pic.b_force);
        assert!(!pic.b_still);
        assert!(!pic.b_progressive);
        assert_eq!(pic.i_nb_fields, 2);
        assert!(!pic.b_top_field_first);
        assert!(picture_ancillary_snapshot(&pic).is_empty());
    }
}
