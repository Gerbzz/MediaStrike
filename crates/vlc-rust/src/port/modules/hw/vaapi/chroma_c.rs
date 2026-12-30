//! Pure-Rust port of `videolan/vlc` `modules/hw/vaapi/chroma.c`
//! ("VLC picture to VAAPI surface or vice versa").
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2017 VLC authors, VideoLAN and VideoLabs
//! Author: Victorien Le Couviour--Tuffet <victorien.lecouviour.tuffet@gmail.com>
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::VecDeque;

use crate::prelude::*;

/// Number of VAAPI surfaces allocated in the upload destination picture pool.
pub const DEST_PICS_POOL_SZ: usize = 3;

/// Invalid VAAPI object/image/surface identifier (`VA_INVALID_ID`).
pub const VA_INVALID_ID: u32 = u32::MAX;

/// Plane indices matching VLC's `Y_PLANE`, `U_PLANE`, `V_PLANE`.
pub const Y_PLANE: usize = 0;
pub const U_PLANE: usize = 1;
pub const V_PLANE: usize = 2;

// ---------------------------------------------------------------------------
// VAAPI FOURCC constants (`va/va.h`)
// ---------------------------------------------------------------------------

pub const VA_FOURCC_NV12: u32 = VlcFourcc::from_bytes(*b"NV12").0;
pub const VA_FOURCC_I420: u32 = VlcFourcc::from_bytes(*b"I420").0;
pub const VA_FOURCC_P010: u32 = VlcFourcc::from_bytes(*b"P010").0;
pub const VA_FOURCC_P012: u32 = VlcFourcc::from_bytes(*b"P012").0;
pub const VA_FOURCC_Y210: u32 = VlcFourcc::from_bytes(*b"Y210").0;
pub const VA_FOURCC_Y212: u32 = VlcFourcc::from_bytes(*b"Y212").0;
pub const VA_FOURCC_XYUV: u32 = VlcFourcc::from_bytes(*b"XYUV").0;
pub const VA_FOURCC_Y410: u32 = VlcFourcc::from_bytes(*b"Y410").0;
pub const VA_FOURCC_Y412: u32 = VlcFourcc::from_bytes(*b"Y412").0;

// ---------------------------------------------------------------------------
// VLC codec/chroma FOURCC constants (`include/vlc_fourcc.h`)
// ---------------------------------------------------------------------------

pub const VLC_CODEC_VAAPI_420: VlcFourcc = VlcFourcc::from_bytes(*b"VAOP");
pub const VLC_CODEC_VAAPI_420_10BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VAO0");
pub const VLC_CODEC_VAAPI_420_12BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VAO2");
pub const VLC_CODEC_VAAPI_422_10BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA20");
pub const VLC_CODEC_VAAPI_422_12BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA22");
pub const VLC_CODEC_VAAPI_444: VlcFourcc = VlcFourcc::from_bytes(*b"VA4P");
pub const VLC_CODEC_VAAPI_444_10BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA40");
pub const VLC_CODEC_VAAPI_444_12BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA42");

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

// ---------------------------------------------------------------------------
// Core VAAPI & VLC video abstractions
// ---------------------------------------------------------------------------

pub type VaSurfaceId = u32;
pub type VaImageId = u32;
pub type VaBufferId = u32;

/// Video orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    Normal,
    Flipped,
    Rotated90,
    Rotated180,
    Rotated270,
    AntiTransposed,
    Transposed,
    R90Flipped,
}

/// Video format subset used by the VAAPI chroma filter (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub orientation: VideoOrientation,
}

impl VideoFormat {
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            orientation: VideoOrientation::Normal,
        }
    }

    pub const fn with_orientation(
        chroma: VlcFourcc,
        width: u32,
        height: u32,
        orientation: VideoOrientation,
    ) -> Self {
        Self {
            chroma,
            width,
            height,
            orientation,
        }
    }
}

/// Single picture plane (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub lines: usize,
}

impl Plane {
    pub fn new(pitch: usize, lines: usize) -> Self {
        Self {
            pixels: vec![0u8; pitch.saturating_mul(lines)],
            pitch,
            lines,
        }
    }
}

/// VAAPI picture context (`struct vaapi_pic_context`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VaapiPicContext {
    pub surface: VaSurfaceId,
    pub display_id: usize,
}

/// Video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub date: VlcTick,
    pub b_force: bool,
    pub b_progressive: bool,
    pub b_top_field_first: bool,
    pub nb_fields: u32,
    pub meta: VlcMeta,
    pub vaapi_ctx: Option<VaapiPicContext>,
}

impl Picture {
    /// Allocates a `Picture` with plane geometry matching `fmt` (`picture_NewFromFormat`).
    pub fn from_format(fmt: &VideoFormat) -> VlcResult<Self> {
        let w = fmt.width as usize;
        let h = fmt.height as usize;
        let h_half = h.div_ceil(2);
        let w_half = w.div_ceil(2);

        let planes = match fmt.chroma {
            c if c == VLC_CODEC_I420 => vec![
                Plane::new(w, h),
                Plane::new(w_half, h_half),
                Plane::new(w_half, h_half),
            ],
            c if c == VLC_CODEC_I420_10L || c == VLC_CODEC_I420_12L => vec![
                Plane::new(w * 2, h),
                Plane::new(w_half * 2, h_half),
                Plane::new(w_half * 2, h_half),
            ],
            c if c == VLC_CODEC_P010 || c == VLC_CODEC_P012 => {
                vec![Plane::new(w * 2, h), Plane::new(w * 2, h_half)]
            }
            c if c == VLC_CODEC_Y210 || c == VLC_CODEC_Y212 => {
                // Packed 4:2:2 10/12-bit: 2 pixels (4x u16) per 8 bytes -> 4 bytes/pixel average.
                vec![Plane::new(w * 4, h)]
            }
            c if c == VLC_CODEC_VUYX || c == VLC_CODEC_Y410 => vec![Plane::new(w * 4, h)],
            c if c == VLC_CODEC_Y412 => vec![Plane::new(w * 8, h)],
            c if is_vaapi_opaque_chroma(c) => Vec::new(),
            other => {
                return Err(VlcError::Unsupported(format!(
                    "unsupported picture chroma {other}"
                )));
            }
        };

        Ok(Self {
            format: *fmt,
            planes,
            date: VLC_TICK_INVALID,
            b_force: false,
            b_progressive: true,
            b_top_field_first: false,
            nb_fields: 2,
            meta: VlcMeta::new(),
            vaapi_ctx: None,
        })
    }

    /// Copies timing, interlacing, and metadata properties from `src` (`picture_CopyProperties`).
    pub fn copy_properties(&mut self, src: &Picture) {
        self.date = src.date;
        self.b_force = src.b_force;
        self.b_progressive = src.b_progressive;
        self.b_top_field_first = src.b_top_field_first;
        self.nb_fields = src.nb_fields;
        self.meta = src.meta.clone();
    }

    /// Returns the attached `VASurfaceID` (`vlc_vaapi_PicGetSurface`).
    pub fn vaapi_surface(&self) -> VlcResult<VaSurfaceId> {
        self.vaapi_ctx
            .map(|ctx| ctx.surface)
            .ok_or_else(|| VlcError::InvalidArg("picture has no VAAPI context".to_string()))
    }
}

/// Returns `true` if `chroma` is one of VLC's opaque VAAPI surface chromas.
pub fn is_vaapi_opaque_chroma(chroma: VlcFourcc) -> bool {
    chroma == VLC_CODEC_VAAPI_420
        || chroma == VLC_CODEC_VAAPI_420_10BPP
        || chroma == VLC_CODEC_VAAPI_420_12BPP
        || chroma == VLC_CODEC_VAAPI_422_10BPP
        || chroma == VLC_CODEC_VAAPI_422_12BPP
        || chroma == VLC_CODEC_VAAPI_444
        || chroma == VLC_CODEC_VAAPI_444_10BPP
        || chroma == VLC_CODEC_VAAPI_444_12BPP
}

/// VAAPI image format descriptor (`VAImageFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VaImageFormat {
    pub fourcc: u32,
    pub byte_order: u32,
    pub bits_per_pixel: u32,
    pub depth: u32,
}

impl VaImageFormat {
    pub const fn new(fourcc: u32, bits_per_pixel: u32, depth: u32) -> Self {
        Self {
            fourcc,
            byte_order: 1, // VA_LSB_FIRST
            bits_per_pixel,
            depth,
        }
    }
}

/// VAAPI image descriptor (`VAImage`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VaImage {
    pub image_id: VaImageId,
    pub format: VaImageFormat,
    pub buf: VaBufferId,
    pub width: u16,
    pub height: u16,
    pub data_size: u32,
    pub num_planes: u32,
    pub pitches: [u32; 3],
    pub offsets: [u32; 3],
}

/// Cache for line-buffered chroma plane copying (`copy_cache_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CopyCache {
    pub buffer: Vec<u8>,
    pub size: usize,
}

impl CopyCache {
    /// Initializes the copy cache (`CopyInitCache`).
    pub fn init(&mut self, width: usize) -> VlcResult<()> {
        let aligned = ((width + 0x3f) & !0x3f).max(16384);
        self.buffer.resize(aligned, 0);
        self.size = aligned;
        Ok(())
    }

    /// Releases the copy cache buffer (`CopyCleanCache`).
    pub fn clean(&mut self) {
        self.buffer.clear();
        self.buffer.shrink_to_fit();
        self.size = 0;
    }
}

/// Abstraction over `VADisplay` / libva + `vlc_vaapi_*` operations.
pub trait VaDisplayBackend {
    /// Identifier of this display instance (used in `VaapiPicContext`).
    fn display_id(&self) -> usize;

    /// Returns the maximum number of image formats (`vaMaxNumImageFormats`).
    fn max_num_image_formats(&self) -> usize;

    /// Queries supported VAImage formats (`vaQueryImageFormats`).
    fn query_image_formats(&self) -> VlcResult<Vec<VaImageFormat>>;

    /// Waits for pending operations on `surface` (`vaSyncSurface`).
    fn sync_surface(&mut self, surface: VaSurfaceId) -> VlcResult<()>;

    /// Derives a `VAImage` directly from `surface` (`vlc_vaapi_DeriveImage`).
    fn derive_image(&mut self, surface: VaSurfaceId) -> VlcResult<VaImage>;

    /// Creates an offscreen `VAImage` (`vlc_vaapi_CreateImage`).
    fn create_image(
        &mut self,
        format: &VaImageFormat,
        width: u32,
        height: u32,
    ) -> VlcResult<VaImage>;

    /// Copies pixels from `surface` into `image_id` (`vaGetImage`).
    fn get_image(
        &mut self,
        surface: VaSurfaceId,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        image_id: VaImageId,
    ) -> VlcResult<()>;

    /// Copies pixels from `image_id` onto `surface` (`vaPutImage`).
    #[allow(clippy::too_many_arguments)]
    fn put_image(
        &mut self,
        surface: VaSurfaceId,
        image_id: VaImageId,
        src_x: i32,
        src_y: i32,
        src_w: u32,
        src_h: u32,
        dst_x: i32,
        dst_y: i32,
        dst_w: u32,
        dst_h: u32,
    ) -> VlcResult<()>;

    /// Maps buffer `buf_id` into host memory (`vlc_vaapi_MapBuffer`).
    fn map_buffer(&mut self, buf_id: VaBufferId) -> VlcResult<Vec<u8>>;

    /// Unmaps buffer `buf_id`, committing `writeback` bytes when provided (`vlc_vaapi_UnmapBuffer`).
    fn unmap_buffer(&mut self, buf_id: VaBufferId, writeback: Option<Vec<u8>>) -> VlcResult<()>;

    /// Destroys a `VAImage` (`vlc_vaapi_DestroyImage`).
    fn destroy_image(&mut self, image_id: VaImageId) -> VlcResult<()>;

    /// Allocates `count` VAAPI surfaces for `fmt` (`vlc_vaapi_PoolNew`).
    fn create_surface_pool(&mut self, count: usize, fmt: &VideoFormat)
        -> VlcResult<Vec<VaSurfaceId>>;
}

/// Pool of VAAPI surface-backed destination pictures (`picture_pool_t` + `va_surface_ids`).
#[derive(Debug, Clone)]
pub struct VaapiPicturePool {
    pub fmt: VideoFormat,
    pub display_id: usize,
    pub surface_ids: Vec<VaSurfaceId>,
    free_surfaces: VecDeque<VaSurfaceId>,
}

impl VaapiPicturePool {
    pub fn new(fmt: VideoFormat, display_id: usize, surface_ids: Vec<VaSurfaceId>) -> Self {
        let free_surfaces = surface_ids.iter().copied().collect();
        Self {
            fmt,
            display_id,
            surface_ids,
            free_surfaces,
        }
    }

    /// Acquires a free VAAPI surface picture from the pool (`picture_pool_Wait`).
    pub fn wait_picture(&mut self) -> VlcResult<Picture> {
        let surface = self.free_surfaces.pop_front().ok_or_else(|| {
            VlcError::Generic("cannot retrieve picture from the dest pics pool".to_string())
        })?;
        let mut pic = Picture::from_format(&self.fmt)?;
        pic.vaapi_ctx = Some(VaapiPicContext {
            surface,
            display_id: self.display_id,
        });
        Ok(pic)
    }

    /// Returns a picture's surface back to the pool (`picture_Release` on pooled pic).
    pub fn release_picture(&mut self, pic: &Picture) {
        if let Some(ctx) = pic.vaapi_ctx {
            if ctx.display_id == self.display_id
                && self.surface_ids.contains(&ctx.surface)
                && !self.free_surfaces.contains(&ctx.surface)
            {
                self.free_surfaces.push_back(ctx.surface);
            }
        }
    }

    pub fn available(&self) -> usize {
        self.free_surfaces.len()
    }
}

// ---------------------------------------------------------------------------
// Ported chroma negotiation & format matching (`chroma.c`)
// ---------------------------------------------------------------------------

/// Direction and pixel byte width determined by `check_fmt`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaNegotiation {
    pub is_upload: bool,
    pub pixel_bytes: u8,
}

/// Checks whether a VAImage `fourcc` is compatible with `surface_chroma` for
/// fallback image creation (`FallbackFormatMatches`).
///
/// Note: `FillVAImageFromPicture()` only writes semi-planar images for 4:2:0,
/// so `VA_FOURCC_I420` is only accepted when `!upload`.
pub fn fallback_format_matches(surface_chroma: VlcFourcc, fourcc: u32, upload: bool) -> bool {
    match surface_chroma {
        c if c == VLC_CODEC_VAAPI_420 => {
            fourcc == VA_FOURCC_NV12 || (fourcc == VA_FOURCC_I420 && !upload)
        }
        c if c == VLC_CODEC_VAAPI_420_10BPP => fourcc == VA_FOURCC_P010,
        c if c == VLC_CODEC_VAAPI_420_12BPP => fourcc == VA_FOURCC_P012,
        c if c == VLC_CODEC_VAAPI_422_10BPP => fourcc == VA_FOURCC_Y210,
        c if c == VLC_CODEC_VAAPI_422_12BPP => fourcc == VA_FOURCC_Y212,
        c if c == VLC_CODEC_VAAPI_444 => fourcc == VA_FOURCC_XYUV,
        c if c == VLC_CODEC_VAAPI_444_10BPP => fourcc == VA_FOURCC_Y410,
        c if c == VLC_CODEC_VAAPI_444_12BPP => fourcc == VA_FOURCC_Y412,
        _ => false,
    }
}

/// Validates input and output video formats and determines transfer direction
/// and pixel byte stride (`CheckFmt`).
pub fn check_fmt(in_fmt: &VideoFormat, out_fmt: &VideoFormat) -> VlcResult<ChromaNegotiation> {
    match in_fmt.chroma {
        c if c == VLC_CODEC_VAAPI_420 && out_fmt.chroma == VLC_CODEC_I420 => {
            return Ok(ChromaNegotiation {
                is_upload: false,
                pixel_bytes: 1,
            });
        }
        c if c == VLC_CODEC_VAAPI_420_10BPP
            && (out_fmt.chroma == VLC_CODEC_P010 || out_fmt.chroma == VLC_CODEC_I420_10L) =>
        {
            return Ok(ChromaNegotiation {
                is_upload: false,
                pixel_bytes: 2,
            });
        }
        c if c == VLC_CODEC_VAAPI_420_12BPP
            && (out_fmt.chroma == VLC_CODEC_P012 || out_fmt.chroma == VLC_CODEC_I420_12L) =>
        {
            return Ok(ChromaNegotiation {
                is_upload: false,
                pixel_bytes: 2,
            });
        }
        c if c == VLC_CODEC_VAAPI_422_10BPP && out_fmt.chroma == VLC_CODEC_Y210 => {
            return Ok(ChromaNegotiation {
                is_upload: false,
                pixel_bytes: 4,
            });
        }
        c if c == VLC_CODEC_VAAPI_422_12BPP && out_fmt.chroma == VLC_CODEC_Y212 => {
            return Ok(ChromaNegotiation {
                is_upload: false,
                pixel_bytes: 4,
            });
        }
        c if c == VLC_CODEC_VAAPI_444 && out_fmt.chroma == VLC_CODEC_VUYX => {
            return Ok(ChromaNegotiation {
                is_upload: false,
                pixel_bytes: 4,
            });
        }
        c if c == VLC_CODEC_VAAPI_444_10BPP && out_fmt.chroma == VLC_CODEC_Y410 => {
            return Ok(ChromaNegotiation {
                is_upload: false,
                pixel_bytes: 4,
            });
        }
        c if c == VLC_CODEC_VAAPI_444_12BPP && out_fmt.chroma == VLC_CODEC_Y412 => {
            return Ok(ChromaNegotiation {
                is_upload: false,
                pixel_bytes: 8,
            });
        }
        _ => {}
    }

    match out_fmt.chroma {
        c if c == VLC_CODEC_VAAPI_420 && in_fmt.chroma == VLC_CODEC_I420 => {
            return Ok(ChromaNegotiation {
                is_upload: true,
                pixel_bytes: 1,
            });
        }
        c if c == VLC_CODEC_VAAPI_420_10BPP
            && (in_fmt.chroma == VLC_CODEC_P010 || in_fmt.chroma == VLC_CODEC_I420_10L) =>
        {
            return Ok(ChromaNegotiation {
                is_upload: true,
                pixel_bytes: 2,
            });
        }
        c if c == VLC_CODEC_VAAPI_420_12BPP
            && (in_fmt.chroma == VLC_CODEC_P012 || in_fmt.chroma == VLC_CODEC_I420_12L) =>
        {
            return Ok(ChromaNegotiation {
                is_upload: true,
                pixel_bytes: 2,
            });
        }
        c if c == VLC_CODEC_VAAPI_422_10BPP && in_fmt.chroma == VLC_CODEC_Y210 => {
            return Ok(ChromaNegotiation {
                is_upload: true,
                pixel_bytes: 4,
            });
        }
        c if c == VLC_CODEC_VAAPI_422_12BPP && in_fmt.chroma == VLC_CODEC_Y212 => {
            return Ok(ChromaNegotiation {
                is_upload: true,
                pixel_bytes: 4,
            });
        }
        c if c == VLC_CODEC_VAAPI_444 && in_fmt.chroma == VLC_CODEC_VUYX => {
            return Ok(ChromaNegotiation {
                is_upload: true,
                pixel_bytes: 4,
            });
        }
        c if c == VLC_CODEC_VAAPI_444_10BPP && in_fmt.chroma == VLC_CODEC_Y410 => {
            return Ok(ChromaNegotiation {
                is_upload: true,
                pixel_bytes: 4,
            });
        }
        c if c == VLC_CODEC_VAAPI_444_12BPP && in_fmt.chroma == VLC_CODEC_Y412 => {
            return Ok(ChromaNegotiation {
                is_upload: true,
                pixel_bytes: 8,
            });
        }
        _ => {}
    }

    Err(VlcError::Generic(format!(
        "unsupported VAAPI chroma conversion {} -> {}",
        in_fmt.chroma, out_fmt.chroma
    )))
}

/// Queries supported VAImage formats and creates a matching fallback image
/// (`CreateFallbackImage`).
pub fn create_fallback_image(
    src_pic: &Picture,
    va_dpy: &mut dyn VaDisplayBackend,
    upload: bool,
) -> VlcResult<VaImage> {
    let max_count = va_dpy.max_num_image_formats();
    if max_count == 0 {
        return Err(VlcError::Generic("no VA image formats available".to_string()));
    }

    let fmts = va_dpy.query_image_formats()?;
    for fmt in fmts.iter().take(max_count) {
        if !fallback_format_matches(src_pic.format.chroma, fmt.fourcc, upload) {
            continue;
        }
        if let Ok(img) = va_dpy.create_image(fmt, src_pic.format.width, src_pic.format.height) {
            return Ok(img);
        }
    }

    Err(VlcError::Generic(
        "no matching VAAPI fallback image format found".to_string(),
    ))
}

// ---------------------------------------------------------------------------
// Pure-Rust pixel plane copy primitives (`video_chroma/copy.c` equivalents)
// ---------------------------------------------------------------------------

fn copy_plane_bytes(
    dst: &mut [u8],
    dst_pitch: usize,
    src: &[u8],
    src_pitch: usize,
    height: usize,
    bitshift: i32,
) -> VlcResult<()> {
    let copy_pitch = src_pitch.min(dst_pitch);
    if bitshift == 0 {
        for y in 0..height {
            let src_start = y * src_pitch;
            let dst_start = y * dst_pitch;
            let src_row = src
                .get(src_start..src_start + copy_pitch)
                .ok_or_else(|| VlcError::InvalidArg("source plane out of bounds".to_string()))?;
            let dst_row = dst
                .get_mut(dst_start..dst_start + copy_pitch)
                .ok_or_else(|| VlcError::InvalidArg("dest plane out of bounds".to_string()))?;
            dst_row.copy_from_slice(src_row);
        }
        return Ok(());
    }

    let shift = (bitshift.unsigned_abs() & 0xf) as u32;
    let elems = copy_pitch / 2;
    for y in 0..height {
        let src_start = y * src_pitch;
        let dst_start = y * dst_pitch;
        let src_row = src
            .get(src_start..src_start + elems * 2)
            .ok_or_else(|| VlcError::InvalidArg("source 16-bit plane out of bounds".to_string()))?;
        let dst_row = dst
            .get_mut(dst_start..dst_start + elems * 2)
            .ok_or_else(|| VlcError::InvalidArg("dest 16-bit plane out of bounds".to_string()))?;

        for x in 0..elems {
            let val = u16::from_le_bytes([src_row[2 * x], src_row[2 * x + 1]]);
            let shifted = if bitshift > 0 {
                val >> shift
            } else {
                val << shift
            };
            let out = shifted.to_le_bytes();
            dst_row[2 * x] = out[0];
            dst_row[2 * x + 1] = out[1];
        }
    }
    Ok(())
}

fn split_planes_8(
    dst_u: &mut [u8],
    dst_u_pitch: usize,
    dst_v: &mut [u8],
    dst_v_pitch: usize,
    src_uv: &[u8],
    src_pitch: usize,
    height: usize,
) -> VlcResult<()> {
    let copy_elems = (src_pitch / 2).min(dst_u_pitch).min(dst_v_pitch);
    for y in 0..height {
        let s_off = y * src_pitch;
        let u_off = y * dst_u_pitch;
        let v_off = y * dst_v_pitch;
        let s_row = src_uv
            .get(s_off..s_off + copy_elems * 2)
            .ok_or_else(|| VlcError::InvalidArg("semi-planar UV source out of bounds".to_string()))?;
        let u_row = dst_u
            .get_mut(u_off..u_off + copy_elems)
            .ok_or_else(|| VlcError::InvalidArg("planar U dest out of bounds".to_string()))?;
        let v_row = dst_v
            .get_mut(v_off..v_off + copy_elems)
            .ok_or_else(|| VlcError::InvalidArg("planar V dest out of bounds".to_string()))?;

        for x in 0..copy_elems {
            u_row[x] = s_row[2 * x];
            v_row[x] = s_row[2 * x + 1];
        }
    }
    Ok(())
}

fn split_planes_16(
    dst_u: &mut [u8],
    dst_u_pitch: usize,
    dst_v: &mut [u8],
    dst_v_pitch: usize,
    src_uv: &[u8],
    src_pitch: usize,
    height: usize,
    bitshift: i32,
) -> VlcResult<()> {
    let copy_elems = (src_pitch / 4).min(dst_u_pitch / 2).min(dst_v_pitch / 2);
    let shift = (bitshift.unsigned_abs() & 0xf) as u32;
    for y in 0..height {
        let s_off = y * src_pitch;
        let u_off = y * dst_u_pitch;
        let v_off = y * dst_v_pitch;
        let s_row = src_uv
            .get(s_off..s_off + copy_elems * 4)
            .ok_or_else(|| VlcError::InvalidArg("16-bit UV source out of bounds".to_string()))?;
        let u_row = dst_u
            .get_mut(u_off..u_off + copy_elems * 2)
            .ok_or_else(|| VlcError::InvalidArg("16-bit U dest out of bounds".to_string()))?;
        let v_row = dst_v
            .get_mut(v_off..v_off + copy_elems * 2)
            .ok_or_else(|| VlcError::InvalidArg("16-bit V dest out of bounds".to_string()))?;

        for x in 0..copy_elems {
            let u_raw = u16::from_le_bytes([s_row[4 * x], s_row[4 * x + 1]]);
            let v_raw = u16::from_le_bytes([s_row[4 * x + 2], s_row[4 * x + 3]]);
            let (u_val, v_val) = if bitshift == 0 {
                (u_raw, v_raw)
            } else if bitshift > 0 {
                (u_raw >> shift, v_raw >> shift)
            } else {
                (u_raw << shift, v_raw << shift)
            };
            let ub = u_val.to_le_bytes();
            let vb = v_val.to_le_bytes();
            u_row[2 * x] = ub[0];
            u_row[2 * x + 1] = ub[1];
            v_row[2 * x] = vb[0];
            v_row[2 * x + 1] = vb[1];
        }
    }
    Ok(())
}

fn interleave_planes_8(
    dst_uv: &mut [u8],
    dst_pitch: usize,
    src_u: &[u8],
    src_u_pitch: usize,
    src_v: &[u8],
    src_v_pitch: usize,
    height: usize,
) -> VlcResult<()> {
    let copy_elems = src_u_pitch.min(src_v_pitch).min(dst_pitch / 2);
    for y in 0..height {
        let d_off = y * dst_pitch;
        let u_off = y * src_u_pitch;
        let v_off = y * src_v_pitch;
        let d_row = dst_uv
            .get_mut(d_off..d_off + copy_elems * 2)
            .ok_or_else(|| VlcError::InvalidArg("semi-planar UV dest out of bounds".to_string()))?;
        let u_row = src_u
            .get(u_off..u_off + copy_elems)
            .ok_or_else(|| VlcError::InvalidArg("planar U source out of bounds".to_string()))?;
        let v_row = src_v
            .get(v_off..v_off + copy_elems)
            .ok_or_else(|| VlcError::InvalidArg("planar V source out of bounds".to_string()))?;

        for x in 0..copy_elems {
            d_row[2 * x] = u_row[x];
            d_row[2 * x + 1] = v_row[x];
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn interleave_planes_16(
    dst_uv: &mut [u8],
    dst_pitch: usize,
    src_u: &[u8],
    src_u_pitch: usize,
    src_v: &[u8],
    src_v_pitch: usize,
    height: usize,
    bitshift: i32,
) -> VlcResult<()> {
    let copy_elems = (src_u_pitch / 2).min(src_v_pitch / 2).min(dst_pitch / 4);
    let shift = (bitshift.unsigned_abs() & 0xf) as u32;
    for y in 0..height {
        let d_off = y * dst_pitch;
        let u_off = y * src_u_pitch;
        let v_off = y * src_v_pitch;
        let d_row = dst_uv
            .get_mut(d_off..d_off + copy_elems * 4)
            .ok_or_else(|| VlcError::InvalidArg("16-bit UV dest out of bounds".to_string()))?;
        let u_row = src_u
            .get(u_off..u_off + copy_elems * 2)
            .ok_or_else(|| VlcError::InvalidArg("16-bit U source out of bounds".to_string()))?;
        let v_row = src_v
            .get(v_off..v_off + copy_elems * 2)
            .ok_or_else(|| VlcError::InvalidArg("16-bit V source out of bounds".to_string()))?;

        for x in 0..copy_elems {
            let u_raw = u16::from_le_bytes([u_row[2 * x], u_row[2 * x + 1]]);
            let v_raw = u16::from_le_bytes([v_row[2 * x], v_row[2 * x + 1]]);
            let (u_val, v_val) = if bitshift == 0 {
                (u_raw, v_raw)
            } else if bitshift > 0 {
                (u_raw >> shift, v_raw >> shift)
            } else {
                (u_raw << shift, v_raw << shift)
            };
            let ub = u_val.to_le_bytes();
            let vb = v_val.to_le_bytes();
            d_row[4 * x] = ub[0];
            d_row[4 * x + 1] = ub[1];
            d_row[4 * x + 2] = vb[0];
            d_row[4 * x + 3] = vb[1];
        }
    }
    Ok(())
}

/// Copies a `VAImage` buffer into a host `Picture` (`FillPictureFromVAImage`).
pub fn fill_picture_from_va_image(
    dest: &mut Picture,
    src_img: &VaImage,
    src_buf: &[u8],
    _cache: &CopyCache,
) -> VlcResult<()> {
    let height = src_img.height as usize;
    let h_half = height.div_ceil(2);

    let off0 = src_img.offsets[0] as usize;
    let off1 = src_img.offsets[1] as usize;
    let off2 = src_img.offsets[2] as usize;
    let pitch0 = src_img.pitches[0] as usize;
    let pitch1 = src_img.pitches[1] as usize;
    let pitch2 = src_img.pitches[2] as usize;

    let src0 = src_buf
        .get(off0..)
        .ok_or_else(|| VlcError::InvalidArg("VAImage plane 0 offset out of bounds".to_string()))?;

    match src_img.format.fourcc {
        VA_FOURCC_NV12 => {
            if dest.format.chroma != VLC_CODEC_I420 || dest.planes.len() < 3 {
                return Err(VlcError::InvalidArg("expected I420 dest picture".to_string()));
            }
            let src1 = src_buf.get(off1..).ok_or_else(|| {
                VlcError::InvalidArg("VAImage plane 1 offset out of bounds".to_string())
            })?;
            let (p0, rest) = dest.planes.split_at_mut(1);
            let (p1, p2) = rest.split_at_mut(1);
            copy_plane_bytes(&mut p0[0].pixels, p0[0].pitch, src0, pitch0, height, 0)?;
            split_planes_8(
                &mut p1[0].pixels,
                p1[0].pitch,
                &mut p2[0].pixels,
                p2[0].pitch,
                src1,
                pitch1,
                h_half,
            )?;
        }
        VA_FOURCC_I420 => {
            if dest.format.chroma != VLC_CODEC_I420 || dest.planes.len() < 3 {
                return Err(VlcError::InvalidArg("expected I420 dest picture".to_string()));
            }
            let src1 = src_buf.get(off1..).ok_or_else(|| {
                VlcError::InvalidArg("VAImage plane 1 offset out of bounds".to_string())
            })?;
            let src2 = src_buf.get(off2..).ok_or_else(|| {
                VlcError::InvalidArg("VAImage plane 2 offset out of bounds".to_string())
            })?;
            let p0 = &mut dest.planes[0];
            copy_plane_bytes(&mut p0.pixels, p0.pitch, src0, pitch0, height, 0)?;
            let p1 = &mut dest.planes[1];
            copy_plane_bytes(&mut p1.pixels, p1.pitch, src1, pitch1, h_half, 0)?;
            let p2 = &mut dest.planes[2];
            copy_plane_bytes(&mut p2.pixels, p2.pitch, src2, pitch2, h_half, 0)?;
        }
        VA_FOURCC_P010 | VA_FOURCC_P012 => {
            let src1 = src_buf.get(off1..).ok_or_else(|| {
                VlcError::InvalidArg("VAImage plane 1 offset out of bounds".to_string())
            })?;
            match dest.format.chroma {
                c if c == VLC_CODEC_P010 || c == VLC_CODEC_P012 => {
                    if dest.planes.len() < 2 {
                        return Err(VlcError::InvalidArg("expected 2-plane dest".to_string()));
                    }
                    let p0 = &mut dest.planes[0];
                    copy_plane_bytes(&mut p0.pixels, p0.pitch, src0, pitch0, height, 0)?;
                    let p1 = &mut dest.planes[1];
                    copy_plane_bytes(&mut p1.pixels, p1.pitch, src1, pitch1, h_half, 0)?;
                }
                c if c == VLC_CODEC_I420_10L => {
                    if dest.planes.len() < 3 {
                        return Err(VlcError::InvalidArg("expected 3-plane dest".to_string()));
                    }
                    let (p0, rest) = dest.planes.split_at_mut(1);
                    let (p1, p2) = rest.split_at_mut(1);
                    copy_plane_bytes(&mut p0[0].pixels, p0[0].pitch, src0, pitch0, height, 6)?;
                    split_planes_16(
                        &mut p1[0].pixels,
                        p1[0].pitch,
                        &mut p2[0].pixels,
                        p2[0].pitch,
                        src1,
                        pitch1,
                        h_half,
                        6,
                    )?;
                }
                c if c == VLC_CODEC_I420_12L => {
                    if dest.planes.len() < 3 {
                        return Err(VlcError::InvalidArg("expected 3-plane dest".to_string()));
                    }
                    let (p0, rest) = dest.planes.split_at_mut(1);
                    let (p1, p2) = rest.split_at_mut(1);
                    copy_plane_bytes(&mut p0[0].pixels, p0[0].pitch, src0, pitch0, height, 4)?;
                    split_planes_16(
                        &mut p1[0].pixels,
                        p1[0].pitch,
                        &mut p2[0].pixels,
                        p2[0].pitch,
                        src1,
                        pitch1,
                        h_half,
                        4,
                    )?;
                }
                other => {
                    return Err(VlcError::Unsupported(format!(
                        "unreachable dest chroma {other} for P010/P012"
                    )));
                }
            }
        }
        VA_FOURCC_Y210 | VA_FOURCC_Y212 | VA_FOURCC_XYUV | VA_FOURCC_Y410 | VA_FOURCC_Y412 => {
            if dest.planes.is_empty() {
                return Err(VlcError::InvalidArg("expected packed dest plane".to_string()));
            }
            let p0 = &mut dest.planes[0];
            copy_plane_bytes(&mut p0.pixels, p0.pitch, src0, pitch0, height, 0)?;
        }
        other => {
            return Err(VlcError::Unsupported(format!(
                "unsupported VAImage fourcc 0x{other:08x}"
            )));
        }
    }

    Ok(())
}

/// Copies a host `Picture` into a mapped `VAImage` buffer (`FillVAImageFromPicture`).
pub fn fill_va_image_from_picture(
    dest_img: &VaImage,
    dest_buf: &mut [u8],
    dest_pic: &Picture,
    src: &Picture,
    _cache: &CopyCache,
) -> VlcResult<()> {
    let height = src.format.height as usize;
    let h_half = height.div_ceil(2);
    let off0 = dest_img.offsets[0] as usize;
    let off1 = dest_img.offsets[1] as usize;
    let pitch0 = dest_img.pitches[0] as usize;
    let pitch1 = dest_img.pitches[1] as usize;

    match src.format.chroma {
        c if c == VLC_CODEC_I420 => {
            if dest_pic.format.chroma != VLC_CODEC_VAAPI_420 || src.planes.len() < 3 {
                return Err(VlcError::InvalidArg(
                    "expected VAAPI_420 dest and 3-plane I420 src".to_string(),
                ));
            }
            if off1 < off0 {
                return Err(VlcError::InvalidArg("invalid VAImage plane offsets".to_string()));
            }
            let (buf0, buf1) = dest_buf.split_at_mut(off1);
            let dst0 = buf0.get_mut(off0..).ok_or_else(|| {
                VlcError::InvalidArg("VAImage plane 0 offset out of bounds".to_string())
            })?;
            copy_plane_bytes(
                dst0,
                pitch0,
                &src.planes[Y_PLANE].pixels,
                src.planes[Y_PLANE].pitch,
                height,
                0,
            )?;
            interleave_planes_8(
                buf1,
                pitch1,
                &src.planes[U_PLANE].pixels,
                src.planes[U_PLANE].pitch,
                &src.planes[V_PLANE].pixels,
                src.planes[V_PLANE].pitch,
                h_half,
            )?;
        }
        c if c == VLC_CODEC_I420_10L => {
            if dest_pic.format.chroma != VLC_CODEC_VAAPI_420_10BPP || src.planes.len() < 3 {
                return Err(VlcError::InvalidArg(
                    "expected VAAPI_420_10BPP dest and 3-plane I420_10L src".to_string(),
                ));
            }
            if off1 < off0 {
                return Err(VlcError::InvalidArg("invalid VAImage plane offsets".to_string()));
            }
            let (buf0, buf1) = dest_buf.split_at_mut(off1);
            let dst0 = buf0.get_mut(off0..).ok_or_else(|| {
                VlcError::InvalidArg("VAImage plane 0 offset out of bounds".to_string())
            })?;
            copy_plane_bytes(
                dst0,
                pitch0,
                &src.planes[Y_PLANE].pixels,
                src.planes[Y_PLANE].pitch,
                height,
                -6,
            )?;
            interleave_planes_16(
                buf1,
                pitch1,
                &src.planes[U_PLANE].pixels,
                src.planes[U_PLANE].pitch,
                &src.planes[V_PLANE].pixels,
                src.planes[V_PLANE].pitch,
                h_half,
                -6,
            )?;
        }
        c if c == VLC_CODEC_I420_12L => {
            if dest_pic.format.chroma != VLC_CODEC_VAAPI_420_12BPP || src.planes.len() < 3 {
                return Err(VlcError::InvalidArg(
                    "expected VAAPI_420_12BPP dest and 3-plane I420_12L src".to_string(),
                ));
            }
            if off1 < off0 {
                return Err(VlcError::InvalidArg("invalid VAImage plane offsets".to_string()));
            }
            let (buf0, buf1) = dest_buf.split_at_mut(off1);
            let dst0 = buf0.get_mut(off0..).ok_or_else(|| {
                VlcError::InvalidArg("VAImage plane 0 offset out of bounds".to_string())
            })?;
            copy_plane_bytes(
                dst0,
                pitch0,
                &src.planes[Y_PLANE].pixels,
                src.planes[Y_PLANE].pitch,
                height,
                -4,
            )?;
            interleave_planes_16(
                buf1,
                pitch1,
                &src.planes[U_PLANE].pixels,
                src.planes[U_PLANE].pitch,
                &src.planes[V_PLANE].pixels,
                src.planes[V_PLANE].pitch,
                h_half,
                -4,
            )?;
        }
        c if c == VLC_CODEC_P010 || c == VLC_CODEC_P012 => {
            if (dest_pic.format.chroma != VLC_CODEC_VAAPI_420_10BPP
                && dest_pic.format.chroma != VLC_CODEC_VAAPI_420_12BPP)
                || src.planes.len() < 2
            {
                return Err(VlcError::InvalidArg(
                    "expected VAAPI_420_10BPP/12BPP dest and 2-plane P010/P012 src".to_string(),
                ));
            }
            if off1 < off0 {
                return Err(VlcError::InvalidArg("invalid VAImage plane offsets".to_string()));
            }
            let (buf0, buf1) = dest_buf.split_at_mut(off1);
            let dst0 = buf0.get_mut(off0..).ok_or_else(|| {
                VlcError::InvalidArg("VAImage plane 0 offset out of bounds".to_string())
            })?;
            copy_plane_bytes(
                dst0,
                pitch0,
                &src.planes[0].pixels,
                src.planes[0].pitch,
                height,
                0,
            )?;
            copy_plane_bytes(
                buf1,
                pitch1,
                &src.planes[1].pixels,
                src.planes[1].pitch,
                h_half,
                0,
            )?;
        }
        c if c == VLC_CODEC_VUYX || c == VLC_CODEC_Y410 || c == VLC_CODEC_Y412 => {
            if src.planes.is_empty() {
                return Err(VlcError::InvalidArg("expected packed src plane".to_string()));
            }
            let dst0 = dest_buf.get_mut(off0..).ok_or_else(|| {
                VlcError::InvalidArg("VAImage plane 0 offset out of bounds".to_string())
            })?;
            copy_plane_bytes(
                dst0,
                pitch0,
                &src.planes[0].pixels,
                src.planes[0].pitch,
                height,
                0,
            )?;
        }
        other => {
            return Err(VlcError::Unsupported(format!(
                "unsupported upload source chroma {other}"
            )));
        }
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// VAAPI chroma filter state machine (`filter_sys_t`, Open/Close/Download/Upload)
// ---------------------------------------------------------------------------

/// VAAPI chroma conversion filter (`filter_sys_t` + `filter_t` operations).
pub struct VaapiChromaFilter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub is_upload: bool,
    pub dpy: Option<Box<dyn VaDisplayBackend>>,
    pub dest_pics: Option<VaapiPicturePool>,
    pub va_surface_ids: Vec<VaSurfaceId>,
    pub cache: CopyCache,
    pub derive_failed: bool,
    pub image_fallback_failed: bool,
    pub has_vctx_out: bool,
}

impl VaapiChromaFilter {
    /// Opens the VAAPI chroma filter (`vlc_vaapi_OpenChroma`).
    ///
    /// For upload filters (`SW -> VAAPI`), `upload_dpy` must be `Some(...)`.
    /// For download filters (`VAAPI -> SW`), `upload_dpy` may be `None` since
    /// the VAAPI display may not exist yet at open time.
    pub fn open(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        upload_dpy: Option<Box<dyn VaDisplayBackend>>,
    ) -> VlcResult<Self> {
        if fmt_in.height != fmt_out.height
            || fmt_in.width != fmt_out.width
            || fmt_in.orientation != fmt_out.orientation
        {
            return Err(VlcError::Generic(
                "input and output dimensions/orientation must match".to_string(),
            ));
        }

        let negotiation = check_fmt(&fmt_in, &fmt_out)?;

        let mut dpy = None;
        let mut dest_pics = None;
        let mut va_surface_ids = Vec::new();
        let mut has_vctx_out = false;

        if negotiation.is_upload {
            let mut backend = upload_dpy.ok_or_else(|| {
                VlcError::Generic("VAAPI decoder device required for upload filter".to_string())
            })?;
            let display_id = backend.display_id();
            let surfaces = backend.create_surface_pool(DEST_PICS_POOL_SZ, &fmt_out)?;
            if surfaces.is_empty() {
                return Err(VlcError::Generic(
                    "failed to allocate VAAPI destination surface pool".to_string(),
                ));
            }
            let pool = VaapiPicturePool::new(fmt_out, display_id, surfaces.clone());
            va_surface_ids = surfaces;
            dest_pics = Some(pool);
            dpy = Some(backend);
            has_vctx_out = true;
        }

        let mut cache = CopyCache::default();
        cache.init((fmt_in.width as usize).saturating_mul(negotiation.pixel_bytes as usize))?;

        Ok(Self {
            fmt_in,
            fmt_out,
            is_upload: negotiation.is_upload,
            dpy,
            dest_pics,
            va_surface_ids,
            cache,
            derive_failed: false,
            image_fallback_failed: false,
            has_vctx_out,
        })
    }

    /// Downloads a VAAPI surface picture into a host software picture (`DownloadSurface`).
    pub fn download_surface(
        &mut self,
        src_pic: &Picture,
        va_dpy: &mut dyn VaDisplayBackend,
    ) -> VlcResult<Picture> {
        if self.is_upload {
            return Err(VlcError::InvalidArg(
                "download_surface called on an upload filter".to_string(),
            ));
        }

        let mut dest = Picture::from_format(&self.fmt_out)?;
        let surface = src_pic.vaapi_surface()?;
        va_dpy.sync_surface(surface)?;

        let mut image_fallback_id: VaImageId = VA_INVALID_ID;
        let derived = if !self.derive_failed {
            va_dpy.derive_image(surface).ok()
        } else {
            None
        };
        let src_img = match derived {
            Some(img) => img,
            None => {
                if self.image_fallback_failed {
                    return Err(VlcError::Generic(
                        "VAAPI derive and image fallback both failed".to_string(),
                    ));
                }
                self.derive_failed = true;
                let fallback = match create_fallback_image(src_pic, va_dpy, false) {
                    Ok(img) => img,
                    Err(err) => {
                        self.image_fallback_failed = true;
                        return Err(err);
                    }
                };
                image_fallback_id = fallback.image_id;
                if let Err(err) = va_dpy.get_image(
                    surface,
                    0,
                    0,
                    src_pic.format.width,
                    src_pic.format.height,
                    image_fallback_id,
                ) {
                    self.image_fallback_failed = true;
                    let _ = va_dpy.destroy_image(image_fallback_id);
                    return Err(err);
                }
                fallback
            }
        };

        let map_res = va_dpy.map_buffer(src_img.buf);
        let src_buf = match map_res {
            Ok(buf) => buf,
            Err(err) => {
                if image_fallback_id != VA_INVALID_ID {
                    let _ = va_dpy.destroy_image(image_fallback_id);
                } else {
                    let _ = va_dpy.destroy_image(src_img.image_id);
                }
                return Err(err);
            }
        };

        let fill_res = fill_picture_from_va_image(&mut dest, &src_img, &src_buf, &self.cache);
        let _ = va_dpy.unmap_buffer(src_img.buf, None);
        let _ = va_dpy.destroy_image(src_img.image_id);
        fill_res?;

        dest.copy_properties(src_pic);
        Ok(dest)
    }

    /// Uploads a host software picture into a VAAPI surface picture (`UploadSurface`).
    pub fn upload_surface(&mut self, src: &Picture) -> VlcResult<Picture> {
        if !self.is_upload {
            return Err(VlcError::InvalidArg(
                "upload_surface called on a download filter".to_string(),
            ));
        }

        let pool = self
            .dest_pics
            .as_mut()
            .ok_or_else(|| VlcError::Generic("missing destination picture pool".to_string()))?;
        let va_dpy = self
            .dpy
            .as_deref_mut()
            .ok_or_else(|| VlcError::Generic("missing VAAPI display backend".to_string()))?;

        let mut dest_pic = pool.wait_picture()?;
        dest_pic.copy_properties(src);

        let surface = match dest_pic.vaapi_surface() {
            Ok(s) => s,
            Err(err) => {
                pool.release_picture(&dest_pic);
                return Err(err);
            }
        };

        let derived = if !self.derive_failed {
            va_dpy.derive_image(surface).ok()
        } else {
            None
        };
        let dest_img = match derived {
            Some(img) => img,
            None => {
                if self.image_fallback_failed {
                    pool.release_picture(&dest_pic);
                    return Err(VlcError::Generic(
                        "VAAPI derive and upload fallback both failed".to_string(),
                    ));
                }
                self.derive_failed = true;
                match create_fallback_image(&dest_pic, va_dpy, true) {
                    Ok(img) => img,
                    Err(err) => {
                        self.image_fallback_failed = true;
                        pool.release_picture(&dest_pic);
                        return Err(err);
                    }
                }
            }
        };

        let mut dest_buf = match va_dpy.map_buffer(dest_img.buf) {
            Ok(buf) => buf,
            Err(err) => {
                let _ = va_dpy.destroy_image(dest_img.image_id);
                pool.release_picture(&dest_pic);
                return Err(err);
            }
        };

        if let Err(err) =
            fill_va_image_from_picture(&dest_img, &mut dest_buf, &dest_pic, src, &self.cache)
        {
            let _ = va_dpy.unmap_buffer(dest_img.buf, None);
            let _ = va_dpy.destroy_image(dest_img.image_id);
            pool.release_picture(&dest_pic);
            return Err(err);
        }

        if let Err(err) = va_dpy.unmap_buffer(dest_img.buf, Some(dest_buf)) {
            let _ = va_dpy.destroy_image(dest_img.image_id);
            pool.release_picture(&dest_pic);
            return Err(err);
        }

        if self.derive_failed {
            if let Err(err) = va_dpy.put_image(
                surface,
                dest_img.image_id,
                0,
                0,
                dest_pic.format.width,
                dest_pic.format.height,
                0,
                0,
                dest_pic.format.width,
                dest_pic.format.height,
            ) {
                let _ = va_dpy.destroy_image(dest_img.image_id);
                pool.release_picture(&dest_pic);
                return Err(err);
            }
        }

        if let Err(err) = va_dpy.destroy_image(dest_img.image_id) {
            pool.release_picture(&dest_pic);
            return Err(err);
        }

        Ok(dest_pic)
    }

    /// Returns a previously uploaded picture's surface back to the internal pool.
    pub fn release_uploaded_picture(&mut self, pic: &Picture) {
        if let Some(pool) = self.dest_pics.as_mut() {
            pool.release_picture(pic);
        }
    }

    /// Dispatches video filtering according to the negotiated direction.
    pub fn filter_video(
        &mut self,
        src_pic: &Picture,
        download_dpy: Option<&mut dyn VaDisplayBackend>,
    ) -> VlcResult<Picture> {
        if self.is_upload {
            self.upload_surface(src_pic)
        } else {
            let dpy = download_dpy.ok_or_else(|| {
                VlcError::InvalidArg("VAAPI display required for download_surface".to_string())
            })?;
            self.download_surface(src_pic, dpy)
        }
    }

    /// Closes the filter and frees pool/cache resources (`vlc_vaapi_CloseChroma`).
    pub fn close(mut self) {
        self.dest_pics = None;
        self.va_surface_ids.clear();
        self.cache.clean();
        self.has_vctx_out = false;
        self.dpy = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;

    #[derive(Default)]
    struct MockVaState {
        display_id: usize,
        fail_derive: bool,
        supported_formats: Vec<VaImageFormat>,
        surfaces: HashMap<VaSurfaceId, (u32, u32, Vec<u8>)>,
        images: HashMap<VaImageId, (VaImage, Vec<u8>)>,
        next_surface_id: VaSurfaceId,
        next_image_id: VaImageId,
        next_buf_id: VaBufferId,
        derive_calls: usize,
        get_image_calls: usize,
        put_image_calls: usize,
    }

    #[derive(Clone)]
    struct MockVaDisplay(Rc<RefCell<MockVaState>>);

    impl MockVaDisplay {
        fn new(fail_derive: bool) -> Self {
            Self(Rc::new(RefCell::new(MockVaState {
                display_id: 1,
                fail_derive,
                supported_formats: vec![
                    VaImageFormat::new(VA_FOURCC_NV12, 12, 8),
                    VaImageFormat::new(VA_FOURCC_P010, 24, 10),
                    VaImageFormat::new(VA_FOURCC_I420, 12, 8),
                ],
                surfaces: HashMap::new(),
                images: HashMap::new(),
                next_surface_id: 100,
                next_image_id: 200,
                next_buf_id: 300,
                derive_calls: 0,
                get_image_calls: 0,
                put_image_calls: 0,
            })))
        }

        fn make_nv12_image(state: &mut MockVaState, width: u32, height: u32) -> (VaImage, Vec<u8>) {
            let image_id = state.next_image_id;
            state.next_image_id += 1;
            let buf_id = state.next_buf_id;
            state.next_buf_id += 1;
            let y_size = width * height;
            let uv_size = width * height.div_ceil(2);
            let total = (y_size + uv_size) as usize;
            let img = VaImage {
                image_id,
                format: VaImageFormat::new(VA_FOURCC_NV12, 12, 8),
                buf: buf_id,
                width: width as u16,
                height: height as u16,
                data_size: total as u32,
                num_planes: 2,
                pitches: [width, width, 0],
                offsets: [0, y_size, 0],
            };
            (img, vec![0u8; total])
        }
    }

    impl VaDisplayBackend for MockVaDisplay {
        fn display_id(&self) -> usize {
            self.0.borrow().display_id
        }

        fn max_num_image_formats(&self) -> usize {
            self.0.borrow().supported_formats.len()
        }

        fn query_image_formats(&self) -> VlcResult<Vec<VaImageFormat>> {
            Ok(self.0.borrow().supported_formats.clone())
        }

        fn sync_surface(&mut self, surface: VaSurfaceId) -> VlcResult<()> {
            if self.0.borrow().surfaces.contains_key(&surface) {
                Ok(())
            } else {
                Err(VlcError::NotFound("surface".to_string()))
            }
        }

        fn derive_image(&mut self, surface: VaSurfaceId) -> VlcResult<VaImage> {
            let mut state = self.0.borrow_mut();
            state.derive_calls += 1;
            if state.fail_derive {
                return Err(VlcError::Unsupported("derive disabled".to_string()));
            }
            let (w, h, data) = state
                .surfaces
                .get(&surface)
                .ok_or_else(|| VlcError::NotFound("surface".to_string()))?
                .clone();
            let (img, _) = Self::make_nv12_image(&mut state, w, h);
            state.images.insert(img.image_id, (img, data));
            Ok(img)
        }

        fn create_image(
            &mut self,
            format: &VaImageFormat,
            width: u32,
            height: u32,
        ) -> VlcResult<VaImage> {
            if format.fourcc != VA_FOURCC_NV12 {
                return Err(VlcError::Unsupported("only NV12 in mock".to_string()));
            }
            let mut state = self.0.borrow_mut();
            let (img, buf) = Self::make_nv12_image(&mut state, width, height);
            state.images.insert(img.image_id, (img, buf));
            Ok(img)
        }

        fn get_image(
            &mut self,
            surface: VaSurfaceId,
            _x: i32,
            _y: i32,
            _width: u32,
            _height: u32,
            image_id: VaImageId,
        ) -> VlcResult<()> {
            let mut state = self.0.borrow_mut();
            state.get_image_calls += 1;
            let (_, _, src) = state
                .surfaces
                .get(&surface)
                .ok_or_else(|| VlcError::NotFound("surface".to_string()))?
                .clone();
            let (_, dst) = state
                .images
                .get_mut(&image_id)
                .ok_or_else(|| VlcError::NotFound("image".to_string()))?;
            dst.copy_from_slice(&src);
            Ok(())
        }

        fn put_image(
            &mut self,
            surface: VaSurfaceId,
            image_id: VaImageId,
            _src_x: i32,
            _src_y: i32,
            _src_w: u32,
            _src_h: u32,
            _dst_x: i32,
            _dst_y: i32,
            dst_w: u32,
            dst_h: u32,
        ) -> VlcResult<()> {
            let mut state = self.0.borrow_mut();
            state.put_image_calls += 1;
            let (_, src) = state
                .images
                .get(&image_id)
                .ok_or_else(|| VlcError::NotFound("image".to_string()))?
                .clone();
            state.surfaces.insert(surface, (dst_w, dst_h, src));
            Ok(())
        }

        fn map_buffer(&mut self, buf_id: VaBufferId) -> VlcResult<Vec<u8>> {
            self.0
                .borrow()
                .images
                .values()
                .find(|(img, _)| img.buf == buf_id)
                .map(|(_, data)| data.clone())
                .ok_or_else(|| VlcError::NotFound("buffer".to_string()))
        }

        fn unmap_buffer(
            &mut self,
            buf_id: VaBufferId,
            writeback: Option<Vec<u8>>,
        ) -> VlcResult<()> {
            if let Some(wb) = writeback {
                let mut state = self.0.borrow_mut();
                let entry = state
                    .images
                    .values_mut()
                    .find(|(img, _)| img.buf == buf_id)
                    .ok_or_else(|| VlcError::NotFound("buffer".to_string()))?;
                entry.1 = wb;
            }
            Ok(())
        }

        fn destroy_image(&mut self, image_id: VaImageId) -> VlcResult<()> {
            self.0
                .borrow_mut()
                .images
                .remove(&image_id)
                .map(|_| ())
                .ok_or_else(|| VlcError::NotFound("image".to_string()))
        }

        fn create_surface_pool(
            &mut self,
            count: usize,
            fmt: &VideoFormat,
        ) -> VlcResult<Vec<VaSurfaceId>> {
            let sz = (fmt.width * fmt.height * 3 / 2) as usize;
            let mut state = self.0.borrow_mut();
            let mut ids = Vec::with_capacity(count);
            for _ in 0..count {
                let id = state.next_surface_id;
                state.next_surface_id += 1;
                state.surfaces.insert(id, (fmt.width, fmt.height, vec![0u8; sz]));
                ids.push(id);
            }
            Ok(ids)
        }
    }

    #[test]
    fn check_fmt_and_fallback_format_rules() {
        let va420 = VideoFormat::new(VLC_CODEC_VAAPI_420, 1920, 1080);
        let i420 = VideoFormat::new(VLC_CODEC_I420, 1920, 1080);
        let neg_down = check_fmt(&va420, &i420).expect("download VA420->I420");
        assert_eq!(
            neg_down,
            ChromaNegotiation {
                is_upload: false,
                pixel_bytes: 1
            }
        );

        let neg_up = check_fmt(&i420, &va420).expect("upload I420->VA420");
        assert_eq!(
            neg_up,
            ChromaNegotiation {
                is_upload: true,
                pixel_bytes: 1
            }
        );

        let va444_12 = VideoFormat::new(VLC_CODEC_VAAPI_444_12BPP, 1920, 1080);
        let y412 = VideoFormat::new(VLC_CODEC_Y412, 1920, 1080);
        assert_eq!(check_fmt(&va444_12, &y412).unwrap().pixel_bytes, 8);

        assert!(fallback_format_matches(VLC_CODEC_VAAPI_420, VA_FOURCC_NV12, true));
        assert!(fallback_format_matches(VLC_CODEC_VAAPI_420, VA_FOURCC_NV12, false));
        assert!(!fallback_format_matches(VLC_CODEC_VAAPI_420, VA_FOURCC_I420, true));
        assert!(fallback_format_matches(VLC_CODEC_VAAPI_420, VA_FOURCC_I420, false));
        assert!(fallback_format_matches(VLC_CODEC_VAAPI_444, VA_FOURCC_XYUV, false));
        assert!(check_fmt(&i420, &y412).is_err());
    }

    #[test]
    fn open_rejects_dimension_and_orientation_mismatch() {
        let fmt_in = VideoFormat::with_orientation(
            VLC_CODEC_VAAPI_420,
            640,
            480,
            VideoOrientation::Normal,
        );
        let fmt_bad_size = VideoFormat::with_orientation(
            VLC_CODEC_I420,
            640,
            482,
            VideoOrientation::Normal,
        );
        assert!(VaapiChromaFilter::open(fmt_in, fmt_bad_size, None).is_err());

        let fmt_bad_orient = VideoFormat::with_orientation(
            VLC_CODEC_I420,
            640,
            480,
            VideoOrientation::Rotated90,
        );
        assert!(VaapiChromaFilter::open(fmt_in, fmt_bad_orient, None).is_err());
    }

    #[test]
    fn upload_and_download_roundtrip_with_fallback_latch() {
        let fmt_sw = VideoFormat::new(VLC_CODEC_I420, 4, 4);
        let fmt_va = VideoFormat::new(VLC_CODEC_VAAPI_420, 4, 4);

        let mut src = Picture::from_format(&fmt_sw).unwrap();
        src.date = vlc_tick_from_ms(42);
        src.meta.set("title", "vaapi-test");
        src.planes[Y_PLANE].pixels = (0u8..16).collect();
        src.planes[U_PLANE].pixels = vec![10, 20, 30, 40];
        src.planes[V_PLANE].pixels = vec![110, 120, 130, 140];

        // Force derive failure to exercise CreateFallbackImage + vaPutImage + derive_failed latch.
        let mock_up = MockVaDisplay::new(true);
        let mut mock_dl = mock_up.clone();
        let mut up_filter =
            VaapiChromaFilter::open(fmt_sw, fmt_va, Some(Box::new(mock_up))).unwrap();
        assert_eq!(up_filter.va_surface_ids.len(), DEST_PICS_POOL_SZ);

        let uploaded = up_filter.upload_surface(&src).unwrap();
        assert!(up_filter.derive_failed);
        assert_eq!(mock_dl.0.borrow().derive_calls, 1);
        assert_eq!(mock_dl.0.borrow().put_image_calls, 1);
        assert_eq!(uploaded.date, vlc_tick_from_ms(42));
        assert_eq!(uploaded.meta.get("title"), Some("vaapi-test"));

        // Download back using the same shared VAAPI surface store (with derive re-enabled).
        mock_dl.0.borrow_mut().fail_derive = false;
        let mut dl_filter = VaapiChromaFilter::open(fmt_va, fmt_sw, None).unwrap();
        let downloaded = dl_filter.download_surface(&uploaded, &mut mock_dl).unwrap();
        assert_eq!(downloaded.planes[Y_PLANE].pixels, src.planes[Y_PLANE].pixels);
        assert_eq!(downloaded.planes[U_PLANE].pixels, src.planes[U_PLANE].pixels);
        assert_eq!(downloaded.planes[V_PLANE].pixels, src.planes[V_PLANE].pixels);
        assert_eq!(downloaded.date, src.date);
        assert_eq!(downloaded.meta.get("title"), Some("vaapi-test"));
        assert_eq!(mock_dl.0.borrow().get_image_calls, 0);

        // Also verify download fallback (CreateFallbackImage + vaGetImage) when derive fails.
        mock_dl.0.borrow_mut().fail_derive = true;
        let mut dl_filter_fb = VaapiChromaFilter::open(fmt_va, fmt_sw, None).unwrap();
        let downloaded_fb = dl_filter_fb
            .filter_video(&uploaded, Some(&mut mock_dl))
            .unwrap();
        assert!(dl_filter_fb.derive_failed);
        assert_eq!(mock_dl.0.borrow().get_image_calls, 1);
        assert_eq!(downloaded_fb.planes[Y_PLANE].pixels, src.planes[Y_PLANE].pixels);

        up_filter.release_uploaded_picture(&uploaded);
        up_filter.close();
        dl_filter.close();
        dl_filter_fb.close();
    }

    #[test]
    fn p010_and_i420_10l_bitshift_conversion() {
        let img_p010 = VaImage {
            image_id: 1,
            format: VaImageFormat::new(VA_FOURCC_P010, 24, 10),
            buf: 1,
            width: 2,
            height: 2,
            data_size: 12,
            num_planes: 2,
            pitches: [4, 4, 0],
            offsets: [0, 8, 0],
        };

        let src_10l_fmt = VideoFormat::new(VLC_CODEC_I420_10L, 2, 2);
        let va_10_fmt = VideoFormat::new(VLC_CODEC_VAAPI_420_10BPP, 2, 2);
        let mut src = Picture::from_format(&src_10l_fmt).unwrap();
        // 10-bit values stored in low 10 bits: Y=[1,2,3,4], U=[5], V=[6]
        src.planes[Y_PLANE].pixels = vec![1, 0, 2, 0, 3, 0, 4, 0];
        src.planes[U_PLANE].pixels = vec![5, 0];
        src.planes[V_PLANE].pixels = vec![6, 0];

        let va_pic = Picture::from_format(&va_10_fmt).unwrap();
        let mut va_buf = vec![0u8; 12];
        let cache = CopyCache::default();
        fill_va_image_from_picture(&img_p010, &mut va_buf, &va_pic, &src, &cache).unwrap();

        // P010 shifts left by 6 bits (1 << 6 = 64, 5 << 6 = 320, 6 << 6 = 384)
        assert_eq!(&va_buf[0..8], &[64, 0, 128, 0, 192, 0, 0, 1]);
        assert_eq!(&va_buf[8..12], &[64, 1, 128, 1]);

        let mut dst = Picture::from_format(&src_10l_fmt).unwrap();
        fill_picture_from_va_image(&mut dst, &img_p010, &va_buf, &cache).unwrap();

        assert_eq!(dst.planes[Y_PLANE].pixels, src.planes[Y_PLANE].pixels);
        assert_eq!(dst.planes[U_PLANE].pixels, src.planes[U_PLANE].pixels);
        assert_eq!(dst.planes[V_PLANE].pixels, src.planes[V_PLANE].pixels);
    }
}
