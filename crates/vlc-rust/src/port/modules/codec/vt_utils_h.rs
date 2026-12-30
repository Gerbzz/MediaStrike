//! Pure-Rust port of `videolan/vlc` `modules/codec/vt_utils.h` (and its
//! companion contract in `modules/codec/vt_utils.c`): VideoToolbox /
//! CoreVideo pixel buffer (`CVPixelBuffer`), pool, color property mapping,
//! Dolby Vision configuration dictionary, and CVPX video-context helpers.
//!
//! # Provenance
//! Upstream source: `modules/codec/vt_utils.h` (Copyright (C) 2017 VLC authors,
//! VideoLAN and VideoLabs).
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`), matching the upstream VLC module license.

#![allow(non_snake_case)]

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// CoreVideo pixel format OSType (`OSType` / big-endian four-character code).
pub type OsType = u32;

const fn cv_fourcc(b: [u8; 4]) -> OsType {
    u32::from_be_bytes(b)
}

// ---------------------------------------------------------------------------
// VLC Chroma FourCCs referenced by vt_utils
// ---------------------------------------------------------------------------

pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_NV16: VlcFourcc = VlcFourcc::from_bytes(*b"NV16");
pub const VLC_CODEC_NV24: VlcFourcc = VlcFourcc::from_bytes(*b"NV24");
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
pub const VLC_CODEC_P210: VlcFourcc = VlcFourcc::from_bytes(*b"P210");
pub const VLC_CODEC_P410: VlcFourcc = VlcFourcc::from_bytes(*b"P410");
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");

pub const VLC_CODEC_CVPX_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"CVPN");
pub const VLC_CODEC_CVPX_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"CVPY");
pub const VLC_CODEC_CVPX_I420: VlcFourcc = VlcFourcc::from_bytes(*b"CVPI");
pub const VLC_CODEC_CVPX_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"CVPB");
pub const VLC_CODEC_CVPX_P010: VlcFourcc = VlcFourcc::from_bytes(*b"CVPP");
pub const VLC_CODEC_CVPX_NV16: VlcFourcc = VlcFourcc::from_bytes(*b"CV16");
pub const VLC_CODEC_CVPX_NV24: VlcFourcc = VlcFourcc::from_bytes(*b"CV24");
pub const VLC_CODEC_CVPX_P210: VlcFourcc = VlcFourcc::from_bytes(*b"CV2P");
pub const VLC_CODEC_CVPX_P410: VlcFourcc = VlcFourcc::from_bytes(*b"CV4P");

// ---------------------------------------------------------------------------
// CoreVideo pixel format constants (kCVPixelFormatType_*)
// ---------------------------------------------------------------------------

pub const K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR8: OsType = cv_fourcc(*b"2vuy");
pub const K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR8_BI_PLANAR_VIDEO_RANGE: OsType =
    cv_fourcc(*b"420v");
pub const K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR8_BI_PLANAR_FULL_RANGE: OsType =
    cv_fourcc(*b"420f");
pub const K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR8_PLANAR: OsType = cv_fourcc(*b"y420");
pub const K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR8_PLANAR_FULL_RANGE: OsType = cv_fourcc(*b"f420");
pub const K_CV_PIXEL_FORMAT_TYPE_32_BGRA: OsType = cv_fourcc(*b"BGRA");
pub const K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR10_BI_PLANAR_VIDEO_RANGE: OsType =
    cv_fourcc(*b"x420");
pub const K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR10_BI_PLANAR_FULL_RANGE: OsType =
    cv_fourcc(*b"xf20");
pub const K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR8_BI_PLANAR_VIDEO_RANGE: OsType =
    cv_fourcc(*b"422v");
pub const K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR8_BI_PLANAR_FULL_RANGE: OsType =
    cv_fourcc(*b"422f");
pub const K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR8_BI_PLANAR_VIDEO_RANGE: OsType =
    cv_fourcc(*b"444v");
pub const K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR8_BI_PLANAR_FULL_RANGE: OsType =
    cv_fourcc(*b"444f");
pub const K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR10_BI_PLANAR_VIDEO_RANGE: OsType =
    cv_fourcc(*b"x422");
pub const K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR10_BI_PLANAR_FULL_RANGE: OsType =
    cv_fourcc(*b"xf22");
pub const K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR10_BI_PLANAR_VIDEO_RANGE: OsType =
    cv_fourcc(*b"x444");
pub const K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR10_BI_PLANAR_FULL_RANGE: OsType =
    cv_fourcc(*b"xf44");

// ---------------------------------------------------------------------------
// CoreVideo attachment & dictionary keys/values
// ---------------------------------------------------------------------------

pub const K_CV_IMAGE_BUFFER_YCB_CR_MATRIX_KEY: &str = "CVImageBufferYCbCrMatrix";
pub const K_CV_IMAGE_BUFFER_YCB_CR_MATRIX_ITU_R_709_2: &str = "ITU_R_709_2";
pub const K_CV_IMAGE_BUFFER_YCB_CR_MATRIX_ITU_R_601_4: &str = "ITU_R_601_4";
pub const K_CV_IMAGE_BUFFER_YCB_CR_MATRIX_ITU_R_2020: &str = "ITU_R_2020";

pub const K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_KEY: &str = "CVImageBufferColorPrimaries";
pub const K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_ITU_R_709_2: &str = "ITU_R_709_2";
pub const K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_EBU_3213: &str = "EBU_3213";
pub const K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_SMPTE_C: &str = "SMPTE_C";
pub const K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_ITU_R_2020: &str = "ITU_R_2020";

pub const K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_KEY: &str = "CVImageBufferTransferFunction";
pub const K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_ITU_R_709_2: &str = "ITU_R_709_2";
pub const K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_SMPTE_240M_1995: &str = "SMPTE_240M_1995";
pub const K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_USE_GAMMA: &str = "UseGamma";
pub const K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_SMPTE_ST_2084_PQ: &str = "SMPTE_ST_2084_PQ";
pub const K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_ITU_R_2100_HLG: &str = "ITU_R_2100_HLG";
pub const K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_LINEAR: &str = "Linear";

pub const K_CV_IMAGE_BUFFER_GAMMA_LEVEL_KEY: &str = "CVImageBufferGammaLevel";
pub const K_CV_IMAGE_BUFFER_CG_COLOR_SPACE_KEY: &str = "CVImageBufferCGColorSpace";

pub const K_CV_PIXEL_BUFFER_IO_SURFACE_PROPERTIES_KEY: &str = "IOSurfaceProperties";
pub const K_CV_PIXEL_BUFFER_PIXEL_FORMAT_TYPE_KEY: &str = "PixelFormatType";
pub const K_CV_PIXEL_BUFFER_WIDTH_KEY: &str = "Width";
pub const K_CV_PIXEL_BUFFER_HEIGHT_KEY: &str = "Height";
pub const K_CV_PIXEL_BUFFER_BYTES_PER_ROW_ALIGNMENT_KEY: &str = "BytesPerRowAlignment";
pub const K_CV_PIXEL_BUFFER_POOL_MINIMUM_BUFFER_COUNT_KEY: &str = "MinimumBufferCount";
pub const K_CV_PIXEL_BUFFER_POOL_MAXIMUM_BUFFER_AGE_KEY: &str = "MaximumBufferAge";

pub const CV_BYTES_PER_ROW_ALIGNMENT: usize = 16;

// ---------------------------------------------------------------------------
// Video color & format types (mirroring include/vlc_es.h)
// ---------------------------------------------------------------------------

/// Video color primaries (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorPrimaries {
    #[default]
    Undef,
    Bt601_525,
    Bt601_625,
    Bt709,
    Bt2020,
    DciP3,
    Fcc1953,
}

impl VideoColorPrimaries {
    pub const SRGB: Self = Self::Bt709;
    pub const SMPTE_170: Self = Self::Bt601_525;
    pub const SMPTE_240: Self = Self::Bt601_525;
    pub const SMPTE_RP145: Self = Self::Bt601_525;
    pub const EBU_3213: Self = Self::Bt601_625;
    pub const BT470_BG: Self = Self::Bt601_625;
    pub const BT470_M: Self = Self::Fcc1953;
}

/// Video transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef,
    Linear,
    Srgb,
    Bt470Bg,
    Bt470M,
    Bt709,
    SmpteSt2084,
    Smpte240,
    Hlg,
}

impl VideoTransferFunc {
    pub const BT2020: Self = Self::Bt709;
    pub const SMPTE_170: Self = Self::Bt709;
    pub const SMPTE_274: Self = Self::Bt709;
    pub const SMPTE_293: Self = Self::Bt709;
    pub const SMPTE_296: Self = Self::Bt709;
    pub const ARIB_B67: Self = Self::Hlg;
}

/// Video color space / YCbCr matrix (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

impl VideoColorSpace {
    pub const SRGB: Self = Self::Bt709;
    pub const SMPTE_170: Self = Self::Bt601;
    pub const SMPTE_240: Self = Self::Bt601;
}

/// Video color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

impl VideoColorRange {
    pub const STUDIO: Self = Self::Limited;
}

/// Dolby Vision configuration metadata (`video_format_t::dovi`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DoviMetadata {
    pub version_major: u8,
    pub version_minor: u8,
    pub profile: u8,
    pub level: u8,
    pub rpu_present: bool,
    pub el_present: bool,
    pub bl_present: bool,
    pub bl_signal_compatibility_id: u8,
    pub md_compression: u8,
}

/// Subset of `video_format_t` required by VideoToolbox / CVPX utilities.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
    pub color_range: VideoColorRange,
    pub dovi: DoviMetadata,
}

impl VideoFormat {
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            ..Self::default()
        }
    }
}

// ---------------------------------------------------------------------------
// CoreFoundation dictionary model (`CFMutableDictionaryRef`)
// ---------------------------------------------------------------------------

/// Typed value stored inside [`CfMutableDictionary`] or pixel-buffer attachments.
#[derive(Debug, Clone, PartialEq)]
pub enum CfValue {
    Int32(i32),
    Float32(f32),
    String(String),
    Data(Vec<u8>),
    Dict(CfMutableDictionary),
}

/// Pure-Rust representation of `CFMutableDictionaryRef`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CfMutableDictionary {
    entries: HashMap<String, CfValue>,
}

impl CfMutableDictionary {
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            entries: HashMap::with_capacity(capacity),
        }
    }

    pub fn set(&mut self, key: impl Into<String>, value: CfValue) {
        self.entries.insert(key.into(), value);
    }

    pub fn get(&self, key: &str) -> Option<&CfValue> {
        self.entries.get(key)
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.entries.contains_key(key)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Create a mutable dictionary with the given initial capacity (`cfdict_create`).
pub fn cfdict_create(capacity: usize) -> CfMutableDictionary {
    CfMutableDictionary::with_capacity(capacity)
}

/// Insert a 32-bit signed integer into a mutable dictionary (`cfdict_set_int32`).
pub fn cfdict_set_int32(dict: &mut CfMutableDictionary, key: &str, value: i32) {
    dict.set(key, CfValue::Int32(value));
}

/// Serialize the 24-byte Dolby Vision decoder configuration record (`dvcC` or
/// `dvvC` for `profile > 7`) from `fmt.dovi` into `dict` (`cfdict_set_dovi_config`).
pub fn cfdict_set_dovi_config(dict: &mut CfMutableDictionary, fmt: &VideoFormat) -> bool {
    let mut record = [0u8; 24];
    record[0] = fmt.dovi.version_major;
    record[1] = fmt.dovi.version_minor;
    record[2] = ((fmt.dovi.profile & 0x7f) << 1) | ((fmt.dovi.level >> 5) & 0x01);
    record[3] = ((fmt.dovi.level & 0x1f) << 3)
        | (u8::from(fmt.dovi.rpu_present) << 2)
        | (u8::from(fmt.dovi.el_present) << 1)
        | u8::from(fmt.dovi.bl_present);
    record[4] = ((fmt.dovi.bl_signal_compatibility_id & 0x0f) << 4)
        | ((fmt.dovi.md_compression & 0x03) << 2);

    let key = if fmt.dovi.profile > 7 { "dvvC" } else { "dvcC" };
    dict.set(key, CfValue::Data(record.to_vec()));
    true
}

// ---------------------------------------------------------------------------
// CVPX Video Context (`enum cvpx_video_context_type` & helpers)
// ---------------------------------------------------------------------------

/// Subtype of a CVPX video context (`enum cvpx_video_context_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CvpxVideoContextType {
    Default,
    VideoToolbox,
    CiFilters,
}

/// Video context category (`vlc_video_context` type tag).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcVideoContextType {
    None,
    Cvpx,
}

/// Placeholder decoder device handle (`vlc_decoder_device`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcDecoderDevice {
    pub name: String,
}

/// Operations table for a CVPX video context (`struct vlc_video_context_operations`).
#[derive(Clone, Default)]
pub struct VlcVideoContextOperations {
    pub destroy: Option<Arc<dyn Fn(&mut [u8]) + Send + Sync>>,
}

struct CvpxVideoContextInner {
    ops: VlcVideoContextOperations,
    context_type: CvpxVideoContextType,
    private_data: Mutex<Vec<u8>>,
}

impl Drop for CvpxVideoContextInner {
    fn drop(&mut self) {
        if let Some(ref destroy) = self.ops.destroy {
            if let Ok(mut buf) = self.private_data.lock() {
                destroy(&mut buf);
            }
        }
    }
}

/// Pure-Rust representation of `vlc_video_context` for CVPX pipelines.
pub struct VlcVideoContext {
    pub device: Option<VlcDecoderDevice>,
    pub context_type: VlcVideoContextType,
    cvpx: Option<CvpxVideoContextInner>,
}

/// Create a CVPX video context for a specific subtype (`vlc_video_context_CreateCVPX`).
pub fn vlc_video_context_CreateCVPX(
    device: Option<VlcDecoderDevice>,
    context_type: CvpxVideoContextType,
    type_size: usize,
    ops: VlcVideoContextOperations,
) -> Option<Arc<VlcVideoContext>> {
    Some(Arc::new(VlcVideoContext {
        device,
        context_type: VlcVideoContextType::Cvpx,
        cvpx: Some(CvpxVideoContextInner {
            ops,
            context_type,
            private_data: Mutex::new(vec![0u8; type_size]),
        }),
    }))
}

/// Retrieve the subtype-verified private buffer from a CVPX video context
/// (`vlc_video_context_GetCVPXPrivate`).
pub fn vlc_video_context_GetCVPXPrivate(
    vctx: &VlcVideoContext,
    expected_type: CvpxVideoContextType,
) -> Option<&Mutex<Vec<u8>>> {
    if vctx.context_type != VlcVideoContextType::Cvpx {
        return None;
    }
    let inner = vctx.cvpx.as_ref()?;
    if inner.context_type == expected_type {
        Some(&inner.private_data)
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// CoreVideo PixelBuffer & Pool
// ---------------------------------------------------------------------------

/// Backing storage for a single plane of a [`CvPixelBuffer`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CvPlaneStorage {
    pub pixels: Vec<u8>,
    pub height: usize,
    pub bytes_per_row: usize,
}

/// Pure-Rust representation of `CVPixelBuffer` (`CVPixelBufferRef`).
#[derive(Debug, Clone)]
pub struct CvPixelBuffer {
    pub pixel_format: OsType,
    pub width: usize,
    pub height: usize,
    pub planar: bool,
    pub planes: Vec<CvPlaneStorage>,
    pub attachments: CfMutableDictionary,
    lock_count: usize,
    locked_readonly: bool,
}

pub type CvPixelBufferRef = Arc<Mutex<CvPixelBuffer>>;

fn align_up(value: usize, align: usize) -> usize {
    if align <= 1 {
        return value;
    }
    let rem = value % align;
    if rem == 0 {
        value
    } else {
        value + (align - rem)
    }
}

fn build_planes_for_format(
    pixel_format: OsType,
    width: usize,
    height: usize,
) -> Option<(bool, Vec<CvPlaneStorage>)> {
    let make_plane = |h: usize, row_bytes: usize| -> CvPlaneStorage {
        let pitch = align_up(row_bytes, CV_BYTES_PER_ROW_ALIGNMENT);
        CvPlaneStorage {
            pixels: vec![0u8; pitch.saturating_mul(h)],
            height: h,
            bytes_per_row: pitch,
        }
    };

    match pixel_format {
        K_CV_PIXEL_FORMAT_TYPE_32_BGRA => Some((false, vec![make_plane(height, width * 4)])),
        K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR8 => Some((false, vec![make_plane(height, width * 2)])),
        K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR8_BI_PLANAR_VIDEO_RANGE
        | K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR8_BI_PLANAR_FULL_RANGE => Some((
            true,
            vec![
                make_plane(height, width),
                make_plane(height.div_ceil(2), width.div_ceil(2) * 2),
            ],
        )),
        K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR10_BI_PLANAR_VIDEO_RANGE
        | K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR10_BI_PLANAR_FULL_RANGE => Some((
            true,
            vec![
                make_plane(height, width * 2),
                make_plane(height.div_ceil(2), width.div_ceil(2) * 4),
            ],
        )),
        K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR8_BI_PLANAR_VIDEO_RANGE
        | K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR8_BI_PLANAR_FULL_RANGE => Some((
            true,
            vec![
                make_plane(height, width),
                make_plane(height, width.div_ceil(2) * 2),
            ],
        )),
        K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR10_BI_PLANAR_VIDEO_RANGE
        | K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR10_BI_PLANAR_FULL_RANGE => Some((
            true,
            vec![
                make_plane(height, width * 2),
                make_plane(height, width.div_ceil(2) * 4),
            ],
        )),
        K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR8_BI_PLANAR_VIDEO_RANGE
        | K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR8_BI_PLANAR_FULL_RANGE => Some((
            true,
            vec![make_plane(height, width), make_plane(height, width * 2)],
        )),
        K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR10_BI_PLANAR_VIDEO_RANGE
        | K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR10_BI_PLANAR_FULL_RANGE => Some((
            true,
            vec![
                make_plane(height, width * 2),
                make_plane(height, width * 4),
            ],
        )),
        K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR8_PLANAR
        | K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR8_PLANAR_FULL_RANGE => {
            let uv_w = width.div_ceil(2);
            let uv_h = height.div_ceil(2);
            Some((
                true,
                vec![
                    make_plane(height, width),
                    make_plane(uv_h, uv_w),
                    make_plane(uv_h, uv_w),
                ],
            ))
        }
        _ => None,
    }
}

impl CvPixelBuffer {
    pub fn new(pixel_format: OsType, width: usize, height: usize) -> VlcResult<Self> {
        let (planar, planes) = build_planes_for_format(pixel_format, width, height)
            .ok_or_else(|| VlcError::Unsupported(format!("unsupported CV pixel format 0x{pixel_format:08x}")))?;
        Ok(Self {
            pixel_format,
            width,
            height,
            planar,
            planes,
            attachments: CfMutableDictionary::default(),
            lock_count: 0,
            locked_readonly: false,
        })
    }

    pub fn plane_count(&self) -> usize {
        if self.planar {
            self.planes.len()
        } else {
            0
        }
    }

    pub fn is_locked(&self) -> bool {
        self.lock_count > 0
    }

    pub fn lock(&mut self, readonly: bool) -> VlcResult<()> {
        if self.lock_count > 0 && (!readonly || !self.locked_readonly) {
            return Err(VlcError::Generic(
                "CVPixelBuffer already locked with incompatible mode".to_string(),
            ));
        }
        if self.lock_count == 0 {
            self.locked_readonly = readonly;
        }
        self.lock_count += 1;
        Ok(())
    }

    pub fn unlock(&mut self) {
        if self.lock_count > 0 {
            self.lock_count -= 1;
            if self.lock_count == 0 {
                self.locked_readonly = false;
            }
        }
    }
}

/// Pure-Rust representation of `CVPixelBufferPool` (`CVPixelBufferPoolRef`).
#[derive(Debug)]
pub struct CvPixelBufferPool {
    pub pixel_format: OsType,
    pub width: usize,
    pub height: usize,
    pub min_buffer_count: usize,
    pub pixel_buffer_attributes: CfMutableDictionary,
    pub pool_attributes: CfMutableDictionary,
    buffers: Vec<CvPixelBufferRef>,
}

pub type CvPixelBufferPoolRef = Arc<Mutex<CvPixelBufferPool>>;

// ---------------------------------------------------------------------------
// Picture + CVPX attachment context
// ---------------------------------------------------------------------------

/// Callback invoked when the final reference to an attached CVPX picture
/// context is dropped (`on_released_cb(vctx, nb_fields)`).
pub type OnReleasedCb = Arc<dyn Fn(Option<&VlcVideoContext>, u32) + Send + Sync>;

/// Plane descriptor mirroring VLC `plane_t` for mapped CPU access.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
}

struct CvpxPicCtxInner {
    cvpx: CvPixelBufferRef,
    vctx: Option<Arc<VlcVideoContext>>,
    nb_fields: u32,
    mapped_readonly: Option<bool>,
    on_released_cb: Option<OnReleasedCb>,
}

impl Drop for CvpxPicCtxInner {
    fn drop(&mut self) {
        if self.mapped_readonly.is_some() {
            if let Ok(mut buf) = self.cvpx.lock() {
                buf.unlock();
            }
        }
        if let Some(ref cb) = self.on_released_cb {
            cb(self.vctx.as_deref(), self.nb_fields);
        }
    }
}

/// Reference-counted picture context holding a `CVPixelBufferRef` (`struct cvpxpic_ctx`).
#[derive(Clone)]
pub struct CvpxPicCtx {
    inner: Arc<CvpxPicCtxInner>,
}

impl CvpxPicCtx {
    pub fn strong_count(&self) -> usize {
        Arc::strong_count(&self.inner)
    }
}

/// Pure-Rust representation of `picture_t` for CVPX-backed and mapped frames.
#[derive(Clone)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<PicturePlane>,
    pub nb_fields: u32,
    pub pts: VlcTick,
    pub context: Option<CvpxPicCtx>,
}

impl Picture {
    pub fn from_format(format: VideoFormat) -> Self {
        Self {
            format,
            planes: Vec::new(),
            nb_fields: 2,
            pts: VLC_TICK_INVALID,
            context: None,
        }
    }

    pub fn copy_properties_from(&mut self, src: &Self) {
        self.nb_fields = src.nb_fields;
        self.pts = src.pts;
    }
}

fn cvpxpic_attach_common(
    pic: &mut Picture,
    cvpx: CvPixelBufferRef,
    vctx: Option<Arc<VlcVideoContext>>,
    mapped_readonly: Option<bool>,
    on_released_cb: Option<OnReleasedCb>,
) -> VlcResult<()> {
    let ctx = CvpxPicCtx {
        inner: Arc::new(CvpxPicCtxInner {
            cvpx,
            vctx,
            nb_fields: pic.nb_fields,
            mapped_readonly,
            on_released_cb,
        }),
    };
    pic.context = Some(ctx);
    Ok(())
}

/// Attach a `CVPixelBuffer` to a `Picture` (`cvpxpic_attach`).
///
/// The buffer reference is released when the picture (and any clones of its
/// context) is dropped, optionally notifying `on_released_cb`.
pub fn cvpxpic_attach(
    pic: &mut Picture,
    cvpx: CvPixelBufferRef,
    vctx: Option<Arc<VlcVideoContext>>,
    on_released_cb: Option<OnReleasedCb>,
) -> VlcResult<()> {
    cvpxpic_attach_common(pic, cvpx, vctx, None, on_released_cb)
}

/// Retrieve the `CVPixelBufferRef` attached to a `Picture` (`cvpxpic_get_ref`).
pub fn cvpxpic_get_ref(pic: &Picture) -> Option<CvPixelBufferRef> {
    pic.context.as_ref().map(|ctx| Arc::clone(&ctx.inner.cvpx))
}

/// Map a `CVPixelBuffer` into CPU-accessible [`Picture`] planes (`cvpxpic_create_mapped`).
///
/// Supported chromas match upstream `vt_utils.c`: `BGRA`, `UYVY`, `NV12`,
/// `P010`, `NV16`, `NV24`, `P210`, `P410`, and `I420`.
pub fn cvpxpic_create_mapped(
    fmt: &VideoFormat,
    cvpx: CvPixelBufferRef,
    vctx: Option<Arc<VlcVideoContext>>,
    readonly: bool,
) -> VlcResult<Picture> {
    let expected_planes = match fmt.chroma {
        VLC_CODEC_BGRA | VLC_CODEC_UYVY => 0usize,
        VLC_CODEC_NV12
        | VLC_CODEC_P010
        | VLC_CODEC_NV16
        | VLC_CODEC_NV24
        | VLC_CODEC_P210
        | VLC_CODEC_P410 => 2usize,
        VLC_CODEC_I420 => 3usize,
        _ => {
            return Err(VlcError::Unsupported(format!(
                "unsupported mapped chroma {}",
                fmt.chroma
            )));
        }
    };

    let planes = {
        let mut guard = cvpx
            .lock()
            .map_err(|_| VlcError::Generic("CVPixelBuffer mutex poisoned".to_string()))?;

        if guard.plane_count() != expected_planes {
            return Err(VlcError::InvalidArg(format!(
                "plane count mismatch: expected {expected_planes}, got {}",
                guard.plane_count()
            )));
        }

        guard.lock(readonly)?;

        if expected_planes == 0 {
            let Some(p0) = guard.planes.first() else {
                guard.unlock();
                return Err(VlcError::Generic("missing packed plane 0".to_string()));
            };
            vec![PicturePlane {
                pixels: p0.pixels.clone(),
                lines: p0.height,
                pitch: p0.bytes_per_row,
            }]
        } else {
            guard
                .planes
                .iter()
                .take(expected_planes)
                .map(|p| PicturePlane {
                    pixels: p.pixels.clone(),
                    lines: p.height,
                    pitch: p.bytes_per_row,
                })
                .collect()
        }
    };

    let mut pic = Picture::from_format(fmt.clone());
    pic.planes = planes;
    cvpxpic_attach_common(&mut pic, cvpx, vctx, Some(readonly), None)?;
    Ok(pic)
}

/// Convert a CPU-mapped [`Picture`] back into an unmapped `VLC_CODEC_CVPX_*`
/// hardware picture (`cvpxpic_unmap`), consuming `mapped_pic` and unlocking it.
pub fn cvpxpic_unmap(mapped_pic: Picture) -> VlcResult<Picture> {
    let hw_chroma = match mapped_pic.format.chroma {
        VLC_CODEC_UYVY => VLC_CODEC_CVPX_UYVY,
        VLC_CODEC_NV12 => VLC_CODEC_CVPX_NV12,
        VLC_CODEC_P010 => VLC_CODEC_CVPX_P010,
        VLC_CODEC_I420 => VLC_CODEC_CVPX_I420,
        VLC_CODEC_BGRA => VLC_CODEC_CVPX_BGRA,
        other => {
            return Err(VlcError::InvalidArg(format!(
                "invalid mapped_pic chroma {other}"
            )));
        }
    };

    let cvpx = cvpxpic_get_ref(&mapped_pic)
        .ok_or_else(|| VlcError::InvalidArg("mapped_pic has no CVPX context".to_string()))?;

    let mut hw_fmt = mapped_pic.format.clone();
    hw_fmt.chroma = hw_chroma;

    let mut hw_pic = Picture::from_format(hw_fmt);
    cvpxpic_attach(&mut hw_pic, cvpx, None, None)?;
    hw_pic.copy_properties_from(&mapped_pic);
    drop(mapped_pic);
    Ok(hw_pic)
}

// ---------------------------------------------------------------------------
// Pixel format & pool creation
// ---------------------------------------------------------------------------

/// Map a VLC `VLC_CODEC_CVPX_*` chroma to a CoreVideo `OSType` pixel format
/// (`cvpx_map_vlc_chroma_to_cv_pixel_format`), returning `0` if unsupported.
pub const fn cvpx_map_vlc_chroma_to_cv_pixel_format(chroma: VlcFourcc) -> OsType {
    match chroma.0 {
        x if x == VLC_CODEC_CVPX_UYVY.0 => K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR8,
        x if x == VLC_CODEC_CVPX_NV12.0 => {
            K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR8_BI_PLANAR_VIDEO_RANGE
        }
        x if x == VLC_CODEC_CVPX_I420.0 => K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR8_PLANAR,
        x if x == VLC_CODEC_CVPX_BGRA.0 => K_CV_PIXEL_FORMAT_TYPE_32_BGRA,
        x if x == VLC_CODEC_CVPX_P010.0 => {
            K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR10_BI_PLANAR_VIDEO_RANGE
        }
        x if x == VLC_CODEC_CVPX_NV16.0 => {
            K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR8_BI_PLANAR_VIDEO_RANGE
        }
        x if x == VLC_CODEC_CVPX_NV24.0 => {
            K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR8_BI_PLANAR_VIDEO_RANGE
        }
        x if x == VLC_CODEC_CVPX_P210.0 => {
            K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR10_BI_PLANAR_VIDEO_RANGE
        }
        x if x == VLC_CODEC_CVPX_P410.0 => {
            K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR10_BI_PLANAR_VIDEO_RANGE
        }
        _ => 0,
    }
}

/// Create a `CVPixelBufferPool` configured for `fmt` and pre-warmed with
/// `count` buffers (`cvpxpool_create`).
pub fn cvpxpool_create(fmt: &VideoFormat, count: usize) -> Option<CvPixelBufferPoolRef> {
    let mut cvpx_format = cvpx_map_vlc_chroma_to_cv_pixel_format(fmt.chroma);
    if cvpx_format == 0 {
        return None;
    }

    if fmt.color_range == VideoColorRange::Full {
        cvpx_format = match cvpx_format {
            K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR8_BI_PLANAR_VIDEO_RANGE => {
                K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR8_BI_PLANAR_FULL_RANGE
            }
            K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR10_BI_PLANAR_VIDEO_RANGE => {
                K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR10_BI_PLANAR_FULL_RANGE
            }
            K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR8_PLANAR => {
                K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR8_PLANAR_FULL_RANGE
            }
            K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR8_BI_PLANAR_VIDEO_RANGE => {
                K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR8_BI_PLANAR_FULL_RANGE
            }
            K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR8_BI_PLANAR_VIDEO_RANGE => {
                K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR8_BI_PLANAR_FULL_RANGE
            }
            K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR10_BI_PLANAR_VIDEO_RANGE => {
                K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR10_BI_PLANAR_FULL_RANGE
            }
            K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR10_BI_PLANAR_VIDEO_RANGE => {
                K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR10_BI_PLANAR_FULL_RANGE
            }
            other => other,
        };
    }

    let width = fmt.visible_width as usize;
    let height = fmt.visible_height as usize;

    let mut cvpx_attrs_dict = cfdict_create(5);
    let io_dict = cfdict_create(0);
    cvpx_attrs_dict.set(
        K_CV_PIXEL_BUFFER_IO_SURFACE_PROPERTIES_KEY,
        CfValue::Dict(io_dict),
    );
    cfdict_set_int32(
        &mut cvpx_attrs_dict,
        K_CV_PIXEL_BUFFER_PIXEL_FORMAT_TYPE_KEY,
        cvpx_format as i32,
    );
    cfdict_set_int32(&mut cvpx_attrs_dict, K_CV_PIXEL_BUFFER_WIDTH_KEY, width as i32);
    cfdict_set_int32(
        &mut cvpx_attrs_dict,
        K_CV_PIXEL_BUFFER_HEIGHT_KEY,
        height as i32,
    );
    cfdict_set_int32(
        &mut cvpx_attrs_dict,
        K_CV_PIXEL_BUFFER_BYTES_PER_ROW_ALIGNMENT_KEY,
        CV_BYTES_PER_ROW_ALIGNMENT as i32,
    );

    let mut pool_dict = cfdict_create(2);
    cfdict_set_int32(
        &mut pool_dict,
        K_CV_PIXEL_BUFFER_POOL_MINIMUM_BUFFER_COUNT_KEY,
        count as i32,
    );
    cfdict_set_int32(
        &mut pool_dict,
        K_CV_PIXEL_BUFFER_POOL_MAXIMUM_BUFFER_AGE_KEY,
        0,
    );

    let mut buffers = Vec::with_capacity(count);
    for _ in 0..count {
        let buf = CvPixelBuffer::new(cvpx_format, width, height).ok()?;
        buffers.push(Arc::new(Mutex::new(buf)));
    }

    Some(Arc::new(Mutex::new(CvPixelBufferPool {
        pixel_format: cvpx_format,
        width,
        height,
        min_buffer_count: count,
        pixel_buffer_attributes: cvpx_attrs_dict,
        pool_attributes: pool_dict,
        buffers,
    })))
}

/// Allocate or recycle an idle [`CvPixelBufferRef`] from `pool` (`cvpxpool_new_cvpx`).
pub fn cvpxpool_new_cvpx(pool: &CvPixelBufferPoolRef) -> Option<CvPixelBufferRef> {
    let mut guard = pool.lock().ok()?;

    // Reuse an existing idle buffer (no external strong references and unlocked).
    for existing in &guard.buffers {
        if Arc::strong_count(existing) == 1 {
            if let Ok(mut buf) = existing.lock() {
                if !buf.is_locked() {
                    buf.attachments = CfMutableDictionary::default();
                    return Some(Arc::clone(existing));
                }
            }
        }
    }

    let fresh = CvPixelBuffer::new(guard.pixel_format, guard.width, guard.height).ok()?;
    let handle = Arc::new(Mutex::new(fresh));
    guard.buffers.push(Arc::clone(&handle));
    Some(handle)
}

// ---------------------------------------------------------------------------
// Color property mapping & attachment helpers
// ---------------------------------------------------------------------------

/// Map `video_color_space_t` to `kCVImageBufferYCbCrMatrix_*`
/// (`cvpx_map_YCbCrMatrix_from_vcs`).
pub fn cvpx_map_YCbCrMatrix_from_vcs(color_space: VideoColorSpace) -> Option<&'static str> {
    match color_space {
        VideoColorSpace::Bt601 => Some(K_CV_IMAGE_BUFFER_YCB_CR_MATRIX_ITU_R_601_4),
        VideoColorSpace::Bt2020 => Some(K_CV_IMAGE_BUFFER_YCB_CR_MATRIX_ITU_R_2020),
        VideoColorSpace::Bt709 => Some(K_CV_IMAGE_BUFFER_YCB_CR_MATRIX_ITU_R_709_2),
        VideoColorSpace::Undef => None,
    }
}

/// Map `video_color_primaries_t` to `kCVImageBufferColorPrimaries_*`
/// (`cvpx_map_ColorPrimaries_from_vcp`).
pub fn cvpx_map_ColorPrimaries_from_vcp(
    color_primaries: VideoColorPrimaries,
) -> Option<&'static str> {
    match color_primaries {
        VideoColorPrimaries::Bt2020 => Some(K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_ITU_R_2020),
        VideoColorPrimaries::Bt709 => Some(K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_ITU_R_709_2),
        VideoColorPrimaries::Bt601_525 => Some(K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_SMPTE_C),
        VideoColorPrimaries::Bt601_625 => Some(K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_EBU_3213),
        // ISO/IEC 23001-8 code points for remaining primaries (e.g., DCI-P3 = 12, BT.470M = 4)
        VideoColorPrimaries::DciP3 => Some("P3_D65"),
        VideoColorPrimaries::Fcc1953 | VideoColorPrimaries::Undef => None,
    }
}

/// Map `video_transfer_func_t` to `kCVImageBufferTransferFunction_*`
/// (`cvpx_map_TransferFunction_from_vtf`).
pub fn cvpx_map_TransferFunction_from_vtf(
    transfer_func: VideoTransferFunc,
) -> Option<&'static str> {
    match transfer_func {
        VideoTransferFunc::SmpteSt2084 => Some(K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_SMPTE_ST_2084_PQ),
        VideoTransferFunc::Bt709 => Some(K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_ITU_R_709_2),
        VideoTransferFunc::Smpte240 => Some(K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_SMPTE_240M_1995),
        VideoTransferFunc::Hlg => Some(K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_ITU_R_2100_HLG),
        VideoTransferFunc::Linear => Some(K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_LINEAR),
        VideoTransferFunc::Srgb => Some(K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_USE_GAMMA),
        VideoTransferFunc::Bt470Bg | VideoTransferFunc::Bt470M | VideoTransferFunc::Undef => None,
    }
}

/// Check whether `pixel_buffer` already has an attachment for `key` (`cvpx_has_attachment`).
pub fn cvpx_has_attachment(pixel_buffer: &CvPixelBufferRef, key: &str) -> bool {
    pixel_buffer
        .lock()
        .map(|buf| buf.attachments.contains_key(key))
        .unwrap_or(false)
}

/// Attach mapped color matrix, primaries, transfer function, gamma level (2.2 for
/// sRGB), and derived CGColorSpace descriptor to `cvpx` without overwriting
/// existing keys (`cvpx_attach_mapped_color_properties`).
pub fn cvpx_attach_mapped_color_properties(cvpx: &CvPixelBufferRef, fmt: &VideoFormat) {
    let Ok(mut buf) = cvpx.lock() else {
        return;
    };

    if !buf.attachments.contains_key(K_CV_IMAGE_BUFFER_YCB_CR_MATRIX_KEY) {
        if let Some(matrix) = cvpx_map_YCbCrMatrix_from_vcs(fmt.space) {
            buf.attachments.set(
                K_CV_IMAGE_BUFFER_YCB_CR_MATRIX_KEY,
                CfValue::String(matrix.to_string()),
            );
        }
    }

    if !buf
        .attachments
        .contains_key(K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_KEY)
    {
        if let Some(primaries) = cvpx_map_ColorPrimaries_from_vcp(fmt.primaries) {
            buf.attachments.set(
                K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_KEY,
                CfValue::String(primaries.to_string()),
            );
        }
    }

    if !buf
        .attachments
        .contains_key(K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_KEY)
    {
        if let Some(transfer) = cvpx_map_TransferFunction_from_vtf(fmt.transfer) {
            buf.attachments.set(
                K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_KEY,
                CfValue::String(transfer.to_string()),
            );
        }
    }

    if !buf.attachments.contains_key(K_CV_IMAGE_BUFFER_GAMMA_LEVEL_KEY)
        && fmt.transfer == VideoTransferFunc::Srgb
    {
        buf.attachments
            .set(K_CV_IMAGE_BUFFER_GAMMA_LEVEL_KEY, CfValue::Float32(2.2));
    }

    if !buf
        .attachments
        .contains_key(K_CV_IMAGE_BUFFER_CG_COLOR_SPACE_KEY)
    {
        let primaries = buf
            .attachments
            .get(K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_KEY)
            .and_then(|v| match v {
                CfValue::String(s) => Some(s.as_str()),
                _ => None,
            });
        let transfer = buf
            .attachments
            .get(K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_KEY)
            .and_then(|v| match v {
                CfValue::String(s) => Some(s.as_str()),
                _ => None,
            });

        if primaries.is_some() || transfer.is_some() {
            let desc = format!(
                "primaries={};transfer={}",
                primaries.unwrap_or("undef"),
                transfer.unwrap_or("undef")
            );
            buf.attachments
                .set(K_CV_IMAGE_BUFFER_CG_COLOR_SPACE_KEY, CfValue::String(desc));
        }
    }
}

/// Check whether a Metal GPU device is available on the current target
/// (`cvpx_system_has_metal_device`).
///
/// In this pure-Rust portable implementation without Objective-C FFI bindings,
/// reports `true` only on Apple targets where Metal is part of the platform ABI.
pub const fn cvpx_system_has_metal_device() -> bool {
    cfg!(target_vendor = "apple")
}

/// Monotonic helper to track active buffer IDs in diagnostics/tests if needed.
static NEXT_POOL_TRACE_ID: AtomicUsize = AtomicUsize::new(1);

pub fn next_cvpx_trace_id() -> usize {
    NEXT_POOL_TRACE_ID.fetch_add(1, Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU32;

    #[test]
    fn dovi_config_record_packs_fields_and_selects_box_key() {
        let mut dict = cfdict_create(2);
        let mut fmt = VideoFormat::new(VLC_CODEC_CVPX_P010, 3840, 2160);
        fmt.dovi = DoviMetadata {
            version_major: 1,
            version_minor: 0,
            profile: 8,
            level: 6,
            rpu_present: true,
            el_present: false,
            bl_present: true,
            bl_signal_compatibility_id: 1,
            md_compression: 2,
        };

        assert!(cfdict_set_dovi_config(&mut dict, &fmt));
        assert!(!dict.contains_key("dvcC"));
        let Some(CfValue::Data(bytes)) = dict.get("dvvC") else {
            panic!("expected dvvC data entry");
        };
        assert_eq!(bytes.len(), 24);
        assert_eq!(bytes[0], 1);
        assert_eq!(bytes[1], 0);
        assert_eq!(bytes[2], (8 << 1) | (6 >> 5));
        assert_eq!(bytes[3], ((6 & 0x1f) << 3) | (1 << 2) | 1);
        assert_eq!(bytes[4], (1 << 4) | (2 << 2));
        assert!(bytes[5..].iter().all(|&b| b == 0));

        // Profile <= 7 selects "dvcC"
        fmt.dovi.profile = 5;
        assert!(cfdict_set_dovi_config(&mut dict, &fmt));
        assert!(dict.contains_key("dvcC"));
    }

    #[test]
    fn chroma_mapping_and_full_range_pool_roundtrip() {
        assert_eq!(
            cvpx_map_vlc_chroma_to_cv_pixel_format(VLC_CODEC_CVPX_NV12),
            K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR8_BI_PLANAR_VIDEO_RANGE
        );
        assert_eq!(
            cvpx_map_vlc_chroma_to_cv_pixel_format(VLC_CODEC_CVPX_P010),
            K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR10_BI_PLANAR_VIDEO_RANGE
        );
        assert_eq!(cvpx_map_vlc_chroma_to_cv_pixel_format(VLC_CODEC_I420), 0);

        let mut fmt = VideoFormat::new(VLC_CODEC_CVPX_NV12, 1920, 1080);
        fmt.color_range = VideoColorRange::Full;
        let pool = cvpxpool_create(&fmt, 2).expect("pool creation should succeed");
        {
            let guard = pool.lock().unwrap();
            assert_eq!(
                guard.pixel_format,
                K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR8_BI_PLANAR_FULL_RANGE
            );
            assert_eq!(guard.min_buffer_count, 2);
        }

        let buf = cvpxpool_new_cvpx(&pool).expect("should acquire buffer from pool");
        assert!(!buf.lock().unwrap().is_locked());
    }

    #[test]
    fn mapped_picture_locks_and_unmap_unlocks_and_preserves_properties() {
        let mut fmt = VideoFormat::new(VLC_CODEC_CVPX_NV12, 64, 32);
        fmt.color_range = VideoColorRange::Limited;
        let pool = cvpxpool_create(&fmt, 1).unwrap();
        let cvpx = cvpxpool_new_cvpx(&pool).unwrap();

        let sw_fmt = VideoFormat::new(VLC_CODEC_NV12, 64, 32);
        let mut mapped = cvpxpic_create_mapped(&sw_fmt, Arc::clone(&cvpx), None, true)
            .expect("mapping NV12 buffer should succeed");
        mapped.pts = vlc_tick_from_ms(1250);
        assert_eq!(mapped.planes.len(), 2);
        assert!(cvpx.lock().unwrap().is_locked());

        let hw_pic = cvpxpic_unmap(mapped).expect("unmap should succeed");
        assert_eq!(hw_pic.format.chroma, VLC_CODEC_CVPX_NV12);
        assert_eq!(hw_pic.pts, vlc_tick_from_ms(1250));
        assert!(!cvpx.lock().unwrap().is_locked());
        assert!(cvpxpic_get_ref(&hw_pic).is_some());
    }

    #[test]
    fn color_properties_preserve_existing_and_attach_srgb_gamma() {
        let buf = Arc::new(Mutex::new(
            CvPixelBuffer::new(K_CV_PIXEL_FORMAT_TYPE_32_BGRA, 16, 16).unwrap(),
        ));
        // Pre-seed matrix key to verify existing attachment is kept.
        buf.lock().unwrap().attachments.set(
            K_CV_IMAGE_BUFFER_YCB_CR_MATRIX_KEY,
            CfValue::String("CustomMatrix".to_string()),
        );

        let mut fmt = VideoFormat::new(VLC_CODEC_BGRA, 16, 16);
        fmt.space = VideoColorSpace::Bt709;
        fmt.primaries = VideoColorPrimaries::Bt709;
        fmt.transfer = VideoTransferFunc::Srgb;

        cvpx_attach_mapped_color_properties(&buf, &fmt);

        assert!(cvpx_has_attachment(
            &buf,
            K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_KEY
        ));
        assert!(cvpx_has_attachment(&buf, K_CV_IMAGE_BUFFER_GAMMA_LEVEL_KEY));
        assert!(cvpx_has_attachment(
            &buf,
            K_CV_IMAGE_BUFFER_CG_COLOR_SPACE_KEY
        ));

        let guard = buf.lock().unwrap();
        assert_eq!(
            guard.attachments.get(K_CV_IMAGE_BUFFER_YCB_CR_MATRIX_KEY),
            Some(&CfValue::String("CustomMatrix".to_string()))
        );
        assert_eq!(
            guard.attachments.get(K_CV_IMAGE_BUFFER_GAMMA_LEVEL_KEY),
            Some(&CfValue::Float32(2.2))
        );
    }

    #[test]
    fn cvpx_video_context_checks_subtype_and_runs_destroy_callback() {
        let destroyed = Arc::new(AtomicU32::new(0));
        let destroyed_clone = Arc::clone(&destroyed);

        let ops = VlcVideoContextOperations {
            destroy: Some(Arc::new(move |priv_bytes: &mut [u8]| {
                if priv_bytes.first() == Some(&42) {
                    destroyed_clone.fetch_add(1, Ordering::SeqCst);
                }
            })),
        };

        let vctx = vlc_video_context_CreateCVPX(
            Some(VlcDecoderDevice {
                name: "videotoolbox".to_string(),
            }),
            CvpxVideoContextType::VideoToolbox,
            16,
            ops,
        )
        .unwrap();

        assert!(
            vlc_video_context_GetCVPXPrivate(&vctx, CvpxVideoContextType::CiFilters).is_none()
        );
        {
            let priv_lock =
                vlc_video_context_GetCVPXPrivate(&vctx, CvpxVideoContextType::VideoToolbox)
                    .expect("matching subtype should return private buffer");
            let mut buf = priv_lock.lock().unwrap();
            assert_eq!(buf.len(), 16);
            buf[0] = 42;
        }

        drop(vctx);
        assert_eq!(destroyed.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn packed_bgra_map_and_missing_plane_unlocks_buffer() {
        let cvpx = Arc::new(Mutex::new(
            CvPixelBuffer::new(K_CV_PIXEL_FORMAT_TYPE_32_BGRA, 16, 8).unwrap(),
        ));
        let sw_fmt = VideoFormat::new(VLC_CODEC_BGRA, 16, 8);
        let mapped = cvpxpic_create_mapped(&sw_fmt, Arc::clone(&cvpx), None, true)
            .expect("mapping packed BGRA buffer should succeed");
        assert_eq!(mapped.planes.len(), 1);
        assert_eq!(mapped.planes[0].lines, 8);
        assert!(cvpx.lock().unwrap().is_locked());

        let hw_pic = cvpxpic_unmap(mapped).expect("unmap BGRA should succeed");
        assert_eq!(hw_pic.format.chroma, VLC_CODEC_CVPX_BGRA);
        assert!(!cvpx.lock().unwrap().is_locked());
        drop(hw_pic);

        // Missing packed plane 0 must unlock the buffer before returning an error.
        cvpx.lock().unwrap().planes.clear();
        let err = cvpxpic_create_mapped(&sw_fmt, Arc::clone(&cvpx), None, true)
            .err()
            .expect("mapping packed buffer with no planes should fail");
        assert!(matches!(err, VlcError::Generic(_)));
        assert!(!cvpx.lock().unwrap().is_locked());
    }
}
