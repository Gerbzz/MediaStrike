//! Pure-Rust port of `videolan/vlc` `modules/codec/jpeg.c`.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/codec/jpeg.c` (Copyright (C) 2013-2014, 2016 VLC authors and VideoLAN)
//! - EXIF APP1 orientation parsing derived from `io-jpeg.c` (Copyright (C) 1999 Michael Zucchi, LGPL-2.1-or-later)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) / GPL-2.0-or-later
//!
//! Provides pure-Rust JPEG decoding (RGB24 output, EXIF orientation, Adobe/Google
//! spherical XMP projection/viewpoint parsing, and ICC profile ancillary extraction)
//! and JPEG encoding (planar I420 YCbCr input, configurable quality 0..=100, and
//! Big-Endian TIFF EXIF orientation APP1 marker emission).

use std::f32::consts::PI;

use crate::prelude::*;

/// Encoder configuration prefix (`ENC_CFG_PREFIX`).
pub const ENC_CFG_PREFIX: &str = "sout-jpeg-";
/// Encoder quality option title (`ENC_QUALITY_TEXT`).
pub const ENC_QUALITY_TEXT: &str = "Quality level";
/// Encoder quality option description (`ENC_QUALITY_LONGTEXT`).
pub const ENC_QUALITY_LONGTEXT: &str =
    "Quality level for encoding (this can enlarge or reduce output image size).";
/// Encoder configuration option names (`ppsz_enc_options`).
pub const ENC_OPTIONS: &[&str] = &["quality"];

/// Default JPEG encoder quality (`0..=100`).
pub const ENC_DEFAULT_QUALITY: i32 = 95;
/// Minimum JPEG encoder quality.
pub const ENC_MIN_QUALITY: i32 = 0;
/// Maximum JPEG encoder quality.
pub const ENC_MAX_QUALITY: i32 = 100;

/// VLC JPEG codec FOURCC (`VLC_CODEC_JPEG`).
pub const VLC_CODEC_JPEG: VlcFourcc = VlcFourcc::from_bytes(*b"jpeg");
/// VLC 24-bit RGB FOURCC (`VLC_CODEC_RGB24`).
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
/// VLC planar 4:2:0 YCbCr FOURCC (`VLC_CODEC_I420`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
/// ICC profile ancillary identifier (`VLC_ANCILLARY_ID_ICC`).
pub const VLC_ANCILLARY_ID_ICC: VlcFourcc = VlcFourcc::from_bytes(*b"iCCP");

/// Corrupted block flag (`BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// Little-endian EXIF/TIFF tag marker (`G_LITTLE_ENDIAN`).
pub const G_LITTLE_ENDIAN: u32 = 1234;
/// Big-endian EXIF/TIFF tag marker (`G_BIG_ENDIAN`).
pub const G_BIG_ENDIAN: u32 = 4321;

/// JPEG APP1 marker byte used for EXIF and XMP metadata (`EXIF_JPEG_MARKER`).
pub const EXIF_JPEG_MARKER: u8 = 0xE1;
/// JPEG APP2 marker byte used for ICC profiles (`ICC_JPEG_MARKER = JPEG_APP0 + 2`).
pub const ICC_JPEG_MARKER: u8 = 0xE2;
/// XMP APP1 header signature (`EXIF_XMP_STRING`, 29 bytes including NUL).
pub const EXIF_XMP_STRING: &[u8; 29] = b"http://ns.adobe.com/xap/1.0/\0";
/// EXIF APP1 header signature (`EXIF_IDENT_STRING`, 6 bytes `"Exif\0\0"`).
pub const EXIF_IDENT_STRING: &[u8; 6] = b"Exif\0\0";
/// ICC APP2 header signature (`"ICC_PROFILE\0"`).
pub const ICC_IDENT_STRING: &[u8; 12] = b"ICC_PROFILE\0";
/// TIFF IFD0 Orientation tag ID (`EXIF_ORIENT_TAGID`).
pub const EXIF_ORIENT_TAGID: u16 = 0x0112;

/// Minimum spherical field of view in degrees (`FIELD_OF_VIEW_DEGREES_MIN`).
pub const FIELD_OF_VIEW_DEGREES_MIN: f32 = 20.0;
/// Maximum spherical field of view in degrees (`FIELD_OF_VIEW_DEGREES_MAX`).
pub const FIELD_OF_VIEW_DEGREES_MAX: f32 = 150.0;
/// Default spherical field of view in degrees (`FIELD_OF_VIEW_DEGREES_DEFAULT`).
pub const FIELD_OF_VIEW_DEGREES_DEFAULT: f32 = 80.0;

/// JPEG DCT block side length (`DCTSIZE`).
pub const DCTSIZE: usize = 8;
/// JPEG DCT block element count (`DCTSIZE2`).
pub const DCTSIZE2: usize = 64;

/// VLC module descriptor metadata mirrored from `vlc_module_begin()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JpegModuleDescriptor {
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub shortcut: &'static str,
}

/// Decoder module metadata.
pub const JPEG_DECODER_MODULE: JpegModuleDescriptor = JpegModuleDescriptor {
    description: "JPEG image decoder",
    capability: "video decoder",
    score: 1000,
    shortcut: "jpeg",
};

/// Video encoder submodule metadata.
pub const JPEG_VIDEO_ENCODER_MODULE: JpegModuleDescriptor = JpegModuleDescriptor {
    description: "JPEG video encoder",
    capability: "video encoder",
    score: 1000,
    shortcut: "jpeg",
};

/// Image encoder submodule metadata.
pub const JPEG_IMAGE_ENCODER_MODULE: JpegModuleDescriptor = JpegModuleDescriptor {
    description: "JPEG image encoder",
    capability: "image encoder",
    score: 1000,
    shortcut: "jpeg",
};

/// Video orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    TopLeft = 0,
    TopRight = 1,
    BottomRight = 2,
    BottomLeft = 3,
    LeftTop = 4,
    RightTop = 5,
    RightBottom = 6,
    LeftBottom = 7,
}

impl VideoOrientation {
    /// Converts a raw EXIF orientation tag (`1..=8`) into [`VideoOrientation`]
    /// (`ORIENT_FROM_EXIF`). Invalid or `0` values fall back to `TopLeft`.
    pub const fn from_exif(tag: i32) -> Self {
        match tag {
            1 => Self::TopLeft,
            2 => Self::TopRight,
            3 => Self::BottomRight,
            4 => Self::BottomLeft,
            5 => Self::LeftTop,
            6 => Self::RightTop,
            7 => Self::RightBottom,
            8 => Self::LeftBottom,
            _ => Self::TopLeft,
        }
    }

    /// Converts [`VideoOrientation`] into an EXIF orientation tag (`1..=8`,
    /// `ORIENT_TO_EXIF`).
    pub const fn to_exif(self) -> u8 {
        match self {
            Self::TopLeft => 1,
            Self::TopRight => 2,
            Self::BottomRight => 3,
            Self::BottomLeft => 4,
            Self::LeftTop => 5,
            Self::RightTop => 6,
            Self::RightBottom => 7,
            Self::LeftBottom => 8,
        }
    }
}

/// Spherical/video projection mode (`video_projection_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ProjectionMode {
    #[default]
    Rectangular,
    Equirectangular,
}

/// Transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TransferFunction {
    #[default]
    Undef,
    Srgb,
}

/// Color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorSpace {
    #[default]
    Undef,
    Srgb,
}

/// Color primaries (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorPrimaries {
    #[default]
    Undef,
    Srgb,
}

/// Color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

/// Camera / spherical viewpoint (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
    /// Unit quaternion `[x, y, z, w]` derived from Euler angles.
    pub rot: [f32; 4],
}

impl Default for VlcViewpoint {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: FIELD_OF_VIEW_DEGREES_DEFAULT,
            rot: [0.0, 0.0, 0.0, 1.0],
        }
    }
}

/// Populates `vp` from Euler angles in degrees (`vlc_viewpoint_from_euler`).
pub fn vlc_viewpoint_from_euler(vp: &mut VlcViewpoint, yaw: f32, pitch: f32, roll: f32) {
    vp.yaw = yaw;
    vp.pitch = pitch;
    vp.roll = roll;

    let half_yaw = (yaw * PI / 180.0) * 0.5;
    let half_pitch = (pitch * PI / 180.0) * 0.5;
    let half_roll = (roll * PI / 180.0) * 0.5;

    let (sy, cy) = half_yaw.sin_cos();
    let (sp, cp) = half_pitch.sin_cos();
    let (sr, cr) = half_roll.sin_cos();

    vp.rot = [
        sr * cp * cy - cr * sp * sy,
        cr * sp * cy + sr * cp * sy,
        cr * cp * sy - sr * sp * cy,
        cr * cp * cy + sr * sp * sy,
    ];
}

/// Video format metadata (`video_format_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
    pub orientation: VideoOrientation,
    pub projection_mode: ProjectionMode,
    pub pose: VlcViewpoint,
    pub transfer: TransferFunction,
    pub space: ColorSpace,
    pub primaries: ColorPrimaries,
    pub color_range: ColorRange,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            sar: VlcRational::new(1, 1),
            orientation: VideoOrientation::TopLeft,
            projection_mode: ProjectionMode::Rectangular,
            pose: VlcViewpoint::default(),
            transfer: TransferFunction::Undef,
            space: ColorSpace::Undef,
            primaries: ColorPrimaries::Undef,
            color_range: ColorRange::Undef,
        }
    }
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub video: VideoFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            codec: VlcFourcc::default(),
            video: VideoFormat::default(),
        }
    }
}

/// Image plane (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub lines: usize,
    pub pixel_pitch: usize,
}

/// Embedded ICC color profile ancillary (`vlc_icc_profile_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IccProfile {
    pub data: Vec<u8>,
}

/// Decoded or source video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub date: VlcTick,
    pub progressive: bool,
    pub icc_profile: Option<IccProfile>,
}

impl Picture {
    /// Allocates a packed `RV24` (RGB24) picture for `format`.
    pub fn new_rgb24(format: VideoFormat) -> VlcResult<Self> {
        let w = format.width as usize;
        let h = format.height as usize;
        let pitch = w.checked_mul(3).ok_or(VlcError::NoMem)?;
        let len = pitch.checked_mul(h).ok_or(VlcError::NoMem)?;
        Ok(Self {
            format,
            planes: vec![Plane {
                pixels: vec![0u8; len],
                pitch,
                lines: h,
                pixel_pitch: 3,
            }],
            date: VLC_TICK_INVALID,
            progressive: false,
            icc_profile: None,
        })
    }

    /// Allocates a planar `I420` (4:2:0 YCbCr) picture for `format`.
    pub fn new_i420(format: VideoFormat) -> VlcResult<Self> {
        let w = format.width as usize;
        let h = format.height as usize;
        let cw = w.div_ceil(2);
        let ch = h.div_ceil(2);
        let y_len = w.checked_mul(h).ok_or(VlcError::NoMem)?;
        let c_len = cw.checked_mul(ch).ok_or(VlcError::NoMem)?;
        Ok(Self {
            format,
            planes: vec![
                Plane {
                    pixels: vec![0u8; y_len],
                    pitch: w,
                    lines: h,
                    pixel_pitch: 1,
                },
                Plane {
                    pixels: vec![128u8; c_len],
                    pitch: cw,
                    lines: ch,
                    pixel_pitch: 1,
                },
                Plane {
                    pixels: vec![128u8; c_len],
                    pitch: cw,
                    lines: ch,
                    pixel_pitch: 1,
                },
            ],
            date: VLC_TICK_INVALID,
            progressive: false,
            icc_profile: None,
        })
    }
}

/// Common JPEG descriptor (`struct jpeg_sys_t`).
#[derive(Debug, Clone, Default)]
pub struct JpegSys {
    pub object_name: &'static str,
    pub last_error: Option<String>,
}

/// JPEG decoder descriptor (`decoder_sys_t`).
#[derive(Debug, Clone, Default)]
pub struct DecoderSys {
    pub common: JpegSys,
    pub frames_decoded: u64,
}

/// JPEG encoder descriptor (`encoder_sys_t`).
#[derive(Debug, Clone)]
pub struct EncoderSys {
    pub common: JpegSys,
    pub blocksize: usize,
    pub quality: i32,
}

/// Reads an unsigned 16-bit integer using EXIF endianness (`de_get16`).
pub fn de_get16(ptr: &[u8], endian: u32) -> Option<u16> {
    let bytes: [u8; 2] = ptr.get(..2)?.try_into().ok()?;
    Some(if endian == G_BIG_ENDIAN {
        u16::from_be_bytes(bytes)
    } else {
        u16::from_le_bytes(bytes)
    })
}

/// Reads an unsigned 32-bit integer using EXIF endianness (`de_get32`).
pub fn de_get32(ptr: &[u8], endian: u32) -> Option<u32> {
    let bytes: [u8; 4] = ptr.get(..4)?.try_into().ok()?;
    Some(if endian == G_BIG_ENDIAN {
        u32::from_be_bytes(bytes)
    } else {
        u32::from_le_bytes(bytes)
    })
}

fn find_ascii_case_insensitive(haystack: &str, needle: &str) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    if n.len() > h.len() {
        return None;
    }
    h.windows(n.len())
        .position(|w| w.eq_ignore_ascii_case(n))
}

/// Extracts a floating-point value from an RDF/XML attribute or element (`getRDFFloat`).
pub fn get_rdf_float(rdf: &str, var: &str) -> Option<f32> {
    let pos = find_ascii_case_insensitive(rdf, var)?;
    let rest = &rdf[pos + var.len()..];
    let inner = if let Some(after_gt) = rest.strip_prefix('>') {
        let end = after_gt.find('<')?;
        &after_gt[..end]
    } else if let Some(after_eq) = rest.strip_prefix("=\"") {
        let end = after_eq.find('"')?;
        &after_eq[..end]
    } else {
        return None;
    };

    let trimmed = inner.trim();
    if trimmed.is_empty() {
        return None;
    }
    trimmed.parse::<f32>().ok()
}

/// Parses XMP spherical metadata from an APP1 marker payload (`jpeg_ParseXMP`).
pub fn jpeg_parse_xmp(buf: &[u8], fmt: &mut VideoFormat) -> bool {
    if buf.len() < EXIF_XMP_STRING.len() {
        return false;
    }
    let raw_rdf = &buf[EXIF_XMP_STRING.len()..];
    let nul_end = raw_rdf
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(raw_rdf.len());
    let rdf = String::from_utf8_lossy(&raw_rdf[..nul_end]);

    if find_ascii_case_insensitive(&rdf, "ProjectionType=\"equirectangular\"").is_none()
        && find_ascii_case_insensitive(&rdf, "ProjectionType>equirectangular").is_none()
    {
        return false;
    }

    fmt.projection_mode = ProjectionMode::Equirectangular;

    let mut yaw = 0.0_f32;
    let mut pitch = 0.0_f32;
    let mut roll = 0.0_f32;

    if let Some(value) = get_rdf_float(&rdf, "PoseHeadingDegrees") {
        if (0.0..=360.0).contains(&value) {
            yaw = value;
        }
    }
    if let Some(value) = get_rdf_float(&rdf, "PosePitchDegrees") {
        pitch = value;
    }
    if let Some(value) = get_rdf_float(&rdf, "PoseRollDegrees") {
        roll = value;
    }

    if let Some(value) = get_rdf_float(&rdf, "InitialViewHeadingDegrees") {
        yaw = value;
    }
    if let Some(value) = get_rdf_float(&rdf, "InitialViewPitchDegrees") {
        pitch = value;
    }
    if let Some(value) = get_rdf_float(&rdf, "InitialViewRollDegrees") {
        roll = value;
    }

    if let Some(value) = get_rdf_float(&rdf, "InitialHorizontalFOVDegrees") {
        if (FIELD_OF_VIEW_DEGREES_MIN..=FIELD_OF_VIEW_DEGREES_MAX).contains(&value) {
            fmt.pose.fov = value;
        }
    }

    vlc_viewpoint_from_euler(&mut fmt.pose, yaw, pitch, roll);
    true
}

/// Scans saved JPEG markers for spherical XMP projection metadata (`jpeg_FillProjection`).
pub fn jpeg_fill_projection(markers: &[JpegMarker], fmt: &mut VideoFormat) {
    for cmarker in markers {
        if cmarker.marker == EXIF_JPEG_MARKER
            && cmarker.data.len() >= 32
            && cmarker.data.starts_with(EXIF_XMP_STRING)
            && jpeg_parse_xmp(&cmarker.data, fmt)
        {
            break;
        }
    }
}

/// Parses an EXIF APP1 payload to extract the TIFF IFD0 orientation tag (`jpeg_ParseExifApp1`).
pub fn jpeg_parse_exif_app1(buf: &[u8]) -> Option<i32> {
    const LETH: [u8; 4] = [0x49, 0x49, 0x2a, 0x00];
    const BETH: [u8; 4] = [0x4d, 0x4d, 0x00, 0x2a];

    if buf.len() < 32 {
        return None;
    }

    let mut tiff = 0usize;
    let mut endian = 0u32;
    for i in 0..16 {
        let sig = buf.get(i..i + 4)?;
        if sig == LETH {
            endian = G_LITTLE_ENDIAN;
            tiff = i;
            break;
        } else if sig == BETH {
            endian = G_BIG_ENDIAN;
            tiff = i;
            break;
        }
    }

    if tiff == 0 {
        return None;
    }

    let offset = de_get32(buf.get(tiff + 4..)?, endian)? as usize;
    let mut i = tiff.checked_add(offset)?;
    if i > buf.len().saturating_sub(2) {
        return None;
    }

    let tags = de_get16(buf.get(i..)?, endian)? as usize;
    i += 2;

    let bytes_needed = tags.checked_mul(12)?;
    if bytes_needed > buf.len().saturating_sub(i) {
        return None;
    }

    for _ in 0..tags {
        let tag_type = de_get16(buf.get(i..)?, endian)?;
        if tag_type == EXIF_ORIENT_TAGID {
            let val_type = de_get16(buf.get(i + 2..)?, endian)?;
            let count = de_get32(buf.get(i + 4..)?, endian)?;
            if val_type != 3 || count != 1 {
                return None;
            }
            let ret = de_get16(buf.get(i + 8..)?, endian)?;
            return Some(if ret <= 8 { ret as i32 } else { 0 });
        }
        i += 12;
    }

    None
}

/// Returns the EXIF orientation (`1..=8`, or `0` if absent/unspecified) (`jpeg_GetOrientation`).
pub fn jpeg_get_orientation(markers: &[JpegMarker]) -> i32 {
    for cmarker in markers {
        if cmarker.marker == EXIF_JPEG_MARKER
            && cmarker.data.len() >= 32
            && cmarker.data.starts_with(EXIF_IDENT_STRING)
        {
            if let Some(orientation) = jpeg_parse_exif_app1(&cmarker.data) {
                return orientation;
            }
        }
    }
    0
}

/// Reassembles multi-chunk ICC profile APP2 markers (`jpeg_read_icc_profile`).
pub fn jpeg_read_icc_profile(markers: &[JpegMarker]) -> Option<IccProfile> {
    let mut total_markers: Option<u8> = None;
    let mut chunks: Vec<(u8, &[u8])> = Vec::new();

    for m in markers {
        if m.marker == ICC_JPEG_MARKER
            && m.data.len() > 14
            && m.data.starts_with(ICC_IDENT_STRING)
        {
            let seq_no = m.data[12];
            let num_markers = m.data[13];
            if seq_no == 0 || num_markers == 0 || seq_no > num_markers {
                return None;
            }
            match total_markers {
                None => total_markers = Some(num_markers),
                Some(prev) if prev != num_markers => return None,
                _ => {}
            }
            chunks.push((seq_no, &m.data[14..]));
        }
    }

    let expected = total_markers? as usize;
    if chunks.len() != expected {
        return None;
    }
    chunks.sort_by_key(|&(seq, _)| seq);

    let mut data = Vec::new();
    for (idx, &(seq, payload)) in chunks.iter().enumerate() {
        if seq as usize != idx + 1 {
            return None;
        }
        data.extend_from_slice(payload);
    }
    Some(IccProfile { data })
}

/// Builds the Big-Endian TIFF APP1 EXIF orientation payload emitted by `EncodeBlock`.
pub fn build_exif_orientation_app1(orientation: VideoOrientation) -> [u8; 38] {
    let mut exif: [u8; 38] = [
        b'E', b'x', b'i', b'f', 0x00, 0x00, // Exif\0\0
        0x4d, 0x4d, 0x00, 0x2a, // TIFF BE header
        0x00, 0x00, 0x00, 0x08, // IFD0 offset
        0x00, 0x01, // IFD0 tags count
        0x01, 0x12, // Orientation tag (0x0112)
        0x00, 0x03, // SHORT type (3)
        0x00, 0x00, 0x00, 0x01, // count = 1
        0x00, 0x01, 0x00, 0x00, // value (populated below)
        0x00, 0x00, 0x00, 0x00, // 0 last IFD
        0x00, 0x00, 0x00, 0x00, // 0 last IFD offset
        0x00, 0x00, // trailing padding matching sizeof(exif)-1 in jpeg.c
    ];
    exif[24] = 0x00;
    exif[25] = orientation.to_exif();
    exif
}

/// Saved JPEG APPn marker segment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JpegMarker {
    pub marker: u8,
    pub data: Vec<u8>,
}

/// JPEG decoder instance (`decoder_t` + `decoder_sys_t`).
#[derive(Debug, Clone)]
pub struct JpegDecoder {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub sys: DecoderSys,
}

impl JpegDecoder {
    /// Probes and opens the JPEG decoder (`OpenDecoder`).
    pub fn open(fmt_in: &EsFormat) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_JPEG {
            return Err(VlcError::Generic("unsupported codec: expected JPEG".into()));
        }

        let mut fmt_out = EsFormat {
            category: EsCategory::Video,
            codec: VLC_CODEC_RGB24,
            video: VideoFormat::default(),
        };
        fmt_out.video.chroma = VLC_CODEC_RGB24;
        fmt_out.video.transfer = TransferFunction::Srgb;
        fmt_out.video.space = ColorSpace::Srgb;
        fmt_out.video.primaries = ColorPrimaries::Srgb;
        fmt_out.video.color_range = ColorRange::Full;

        Ok(Self {
            fmt_in: fmt_in.clone(),
            fmt_out,
            sys: DecoderSys {
                common: JpegSys {
                    object_name: "jpeg-decoder",
                    last_error: None,
                },
                frames_decoded: 0,
            },
        })
    }

    /// Decodes a single complete JPEG compressed frame (`DecodeBlock`).
    pub fn decode_block(&mut self, block: Option<&VlcFrame>) -> VlcResult<Option<Picture>> {
        let Some(block) = block else {
            return Ok(None);
        };
        if (block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
            return Ok(None);
        }

        let decoded = decode_jpeg_frame(&block.data).inspect_err(|err| {
            self.sys.common.last_error = Some(err.to_string());
        })?;

        self.fmt_out.video.width = decoded.width;
        self.fmt_out.video.height = decoded.height;
        self.fmt_out.video.visible_width = decoded.width;
        self.fmt_out.video.visible_height = decoded.height;
        self.fmt_out.video.sar = VlcRational::new(1, 1);

        let otag = jpeg_get_orientation(&decoded.markers);
        if otag > 1 {
            self.fmt_out.video.orientation = VideoOrientation::from_exif(otag);
        }
        jpeg_fill_projection(&decoded.markers, &mut self.fmt_out.video);

        let mut pic = Picture::new_rgb24(self.fmt_out.video.clone())?;
        pic.progressive = true;
        pic.icc_profile = jpeg_read_icc_profile(&decoded.markers);
        pic.planes[0].pixels = decoded.rgb24;
        pic.date = if block.pts != VLC_TICK_INVALID {
            block.pts
        } else {
            block.dts
        };

        self.sys.frames_decoded = self.sys.frames_decoded.saturating_add(1);
        Ok(Some(pic))
    }

    /// Closes the JPEG decoder (`CloseDecoder`).
    pub fn close(self) {}
}

/// JPEG encoder instance (`encoder_t` + `encoder_sys_t`).
#[derive(Debug, Clone)]
pub struct JpegEncoder {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub sys: EncoderSys,
}

impl JpegEncoder {
    /// Probes and opens the JPEG encoder (`OpenEncoder`).
    pub fn open(fmt_in: &EsFormat, fmt_out: &EsFormat, quality: Option<i32>) -> VlcResult<Self> {
        if fmt_out.codec != VLC_CODEC_JPEG {
            return Err(VlcError::Generic("unsupported output codec: expected JPEG".into()));
        }

        let vis_w = fmt_in.video.visible_width as usize;
        let vis_h = fmt_in.video.visible_height as usize;
        let blocksize = 3usize
            .checked_mul(vis_w)
            .and_then(|v| v.checked_mul(vis_h))
            .ok_or_else(|| VlcError::Generic("JPEG encoder buffer size overflow".into()))?;

        let mut configured_in = fmt_in.clone();
        configured_in.codec = VLC_CODEC_I420;
        configured_in.video.chroma = VLC_CODEC_I420;
        configured_in.video.color_range = ColorRange::Full;

        let q = quality
            .unwrap_or(ENC_DEFAULT_QUALITY)
            .clamp(ENC_MIN_QUALITY, ENC_MAX_QUALITY);

        Ok(Self {
            fmt_in: configured_in,
            fmt_out: fmt_out.clone(),
            sys: EncoderSys {
                common: JpegSys {
                    object_name: "jpeg-encoder",
                    last_error: None,
                },
                blocksize,
                quality: q,
            },
        })
    }

    /// Encodes a planar I420 picture into a JPEG bitstream (`EncodeBlock`).
    pub fn encode_block(&mut self, pic: Option<&Picture>) -> VlcResult<Option<VlcFrame>> {
        let Some(pic) = pic else {
            return Ok(None);
        };
        let bytes = encode_i420_to_jpeg(pic, self.sys.quality).inspect_err(|err| {
            self.sys.common.last_error = Some(err.to_string());
        })?;
        let mut frame = VlcFrame::new(bytes);
        frame.dts = pic.date;
        frame.pts = pic.date;
        Ok(Some(frame))
    }

    /// Closes the JPEG encoder (`CloseEncoder`).
    pub fn close(self) {}
}

// ============================================================================
// Pure-Rust Baseline JPEG Decoder & Encoder Engine
// ============================================================================

const ZIGZAG: [usize; DCTSIZE2] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27,
    20, 13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58,
    59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

const STD_LUMA_QUANT: [u16; DCTSIZE2] = [
    16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69,
    56, 14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104,
    113, 92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
];

const STD_CHROMA_QUANT: [u16; DCTSIZE2] = [
    17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99, 99,
    99, 47, 66, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
];

const STD_DC_LUMA_BITS: [u8; 16] = [0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0];
const STD_DC_LUMA_VALS: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];

const STD_DC_CHROMA_BITS: [u8; 16] = [0, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0];
const STD_DC_CHROMA_VALS: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];

const STD_AC_LUMA_BITS: [u8; 16] = [0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 125];
const STD_AC_LUMA_VALS: [u8; 162] = [
    0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61, 0x07,
    0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xa1, 0x08, 0x23, 0x42, 0xb1, 0xc1, 0x15, 0x52, 0xd1, 0xf0,
    0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0a, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x25, 0x26, 0x27, 0x28,
    0x29, 0x2a, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49,
    0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69,
    0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89,
    0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7,
    0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4, 0xc5,
    0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe1, 0xe2,
    0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8,
    0xf9, 0xfa,
];

const STD_AC_CHROMA_BITS: [u8; 16] = [0, 2, 1, 2, 4, 4, 3, 4, 7, 5, 4, 4, 0, 1, 2, 119];
const STD_AC_CHROMA_VALS: [u8; 162] = [
    0x00, 0x01, 0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07, 0x61, 0x71,
    0x13, 0x22, 0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xa1, 0xb1, 0xc1, 0x09, 0x23, 0x33, 0x52, 0xf0,
    0x15, 0x62, 0x72, 0xd1, 0x0a, 0x16, 0x24, 0x34, 0xe1, 0x25, 0xf1, 0x17, 0x18, 0x19, 0x1a, 0x26,
    0x27, 0x28, 0x29, 0x2a, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48,
    0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68,
    0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87,
    0x88, 0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5,
    0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3,
    0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda,
    0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8,
    0xf9, 0xfa,
];

fn dct_cos_table() -> [[f32; DCTSIZE]; DCTSIZE] {
    let mut table = [[0.0_f32; DCTSIZE]; DCTSIZE];
    let inv_sqrt2 = 1.0_f32 / 2.0_f32.sqrt();
    for (u, row) in table.iter_mut().enumerate() {
        let cu = if u == 0 { inv_sqrt2 } else { 1.0 };
        for (x, cell) in row.iter_mut().enumerate() {
            let angle = ((2 * x + 1) as f32) * (u as f32) * PI / 16.0;
            *cell = 0.5 * cu * angle.cos();
        }
    }
    table
}

fn forward_dct_8x8(cos: &[[f32; DCTSIZE]; DCTSIZE], block: &[f32; DCTSIZE2]) -> [f32; DCTSIZE2] {
    let mut tmp = [0.0_f32; DCTSIZE2];
    for y in 0..DCTSIZE {
        let row = &block[y * DCTSIZE..(y + 1) * DCTSIZE];
        for u in 0..DCTSIZE {
            let mut sum = 0.0_f32;
            for x in 0..DCTSIZE {
                sum += row[x] * cos[u][x];
            }
            tmp[y * DCTSIZE + u] = sum;
        }
    }
    let mut out = [0.0_f32; DCTSIZE2];
    for u in 0..DCTSIZE {
        for v in 0..DCTSIZE {
            let mut sum = 0.0_f32;
            for y in 0..DCTSIZE {
                sum += tmp[y * DCTSIZE + u] * cos[v][y];
            }
            out[v * DCTSIZE + u] = sum;
        }
    }
    out
}

fn inverse_dct_8x8(cos: &[[f32; DCTSIZE]; DCTSIZE], coeffs: &[f32; DCTSIZE2]) -> [u8; DCTSIZE2] {
    let mut tmp = [0.0_f32; DCTSIZE2];
    for v in 0..DCTSIZE {
        let row = &coeffs[v * DCTSIZE..(v + 1) * DCTSIZE];
        for x in 0..DCTSIZE {
            let mut sum = 0.0_f32;
            for u in 0..DCTSIZE {
                sum += row[u] * cos[u][x];
            }
            tmp[v * DCTSIZE + x] = sum;
        }
    }
    let mut out = [0u8; DCTSIZE2];
    for x in 0..DCTSIZE {
        for y in 0..DCTSIZE {
            let mut sum = 0.0_f32;
            for v in 0..DCTSIZE {
                sum += tmp[v * DCTSIZE + x] * cos[v][y];
            }
            let val = (sum + 128.0).round().clamp(0.0, 255.0);
            out[y * DCTSIZE + x] = val as u8;
        }
    }
    out
}

#[derive(Debug, Clone)]
struct HuffTable {
    mincode: [i32; 17],
    maxcode: [i32; 17],
    valptr: [usize; 17],
    vals: Vec<u8>,
}

impl HuffTable {
    fn from_bits_vals(bits: &[u8; 16], vals: &[u8]) -> VlcResult<Self> {
        let total: usize = bits.iter().map(|&b| b as usize).sum();
        if total > 256 || total != vals.len() {
            return Err(VlcError::InvalidArg("invalid JPEG Huffman table".into()));
        }
        let mut mincode = [0i32; 17];
        let mut maxcode = [-1i32; 17];
        let mut valptr = [0usize; 17];

        let mut code = 0i32;
        let mut p = 0usize;
        for l in 1..=16 {
            let count = bits[l - 1] as usize;
            if count == 0 {
                maxcode[l] = -1;
            } else {
                valptr[l] = p;
                mincode[l] = code;
                p += count;
                code += count as i32;
                maxcode[l] = code - 1;
            }
            code <<= 1;
        }

        Ok(Self {
            mincode,
            maxcode,
            valptr,
            vals: vals.to_vec(),
        })
    }
}

struct HuffEncTable {
    codes: [u16; 256],
    sizes: [u8; 256],
}

impl HuffEncTable {
    fn from_bits_vals(bits: &[u8; 16], vals: &[u8]) -> Self {
        let mut codes = [0u16; 256];
        let mut sizes = [0u8; 256];
        let mut code = 0u32;
        let mut k = 0usize;
        for (len_idx, &count) in bits.iter().enumerate() {
            let bit_len = (len_idx + 1) as u8;
            for _ in 0..count {
                let sym = vals[k] as usize;
                codes[sym] = code as u16;
                sizes[sym] = bit_len;
                code += 1;
                k += 1;
            }
            code <<= 1;
        }
        Self { codes, sizes }
    }
}

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    bit_buf: u32,
    bit_cnt: u8,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8], pos: usize) -> Self {
        Self {
            data,
            pos,
            bit_buf: 0,
            bit_cnt: 0,
        }
    }

    fn next_entropy_byte(&mut self) -> VlcResult<u8> {
        loop {
            if self.pos >= self.data.len() {
                return Err(VlcError::Eof);
            }
            let b = self.data[self.pos];
            self.pos += 1;
            if b != 0xFF {
                return Ok(b);
            }
            while self.pos < self.data.len() && self.data[self.pos] == 0xFF {
                self.pos += 1;
            }
            if self.pos >= self.data.len() {
                return Err(VlcError::Eof);
            }
            let marker = self.data[self.pos];
            self.pos += 1;
            if marker == 0x00 {
                return Ok(0xFF);
            }
            if (0xD0..=0xD7).contains(&marker) {
                continue;
            }
            self.pos -= 2;
            return Err(VlcError::Eof);
        }
    }

    fn ensure_bits(&mut self, n: u8) -> VlcResult<()> {
        while self.bit_cnt < n {
            let b = self.next_entropy_byte()?;
            self.bit_buf = (self.bit_buf << 8) | (b as u32);
            self.bit_cnt += 8;
        }
        Ok(())
    }

    fn read_bits(&mut self, n: u8) -> VlcResult<i32> {
        if n == 0 {
            return Ok(0);
        }
        self.ensure_bits(n)?;
        let shift = self.bit_cnt - n;
        let val = (self.bit_buf >> shift) & ((1u32 << n) - 1);
        self.bit_cnt -= n;
        Ok(val as i32)
    }

    fn read_bit(&mut self) -> VlcResult<i32> {
        self.read_bits(1)
    }

    fn decode_huff(&mut self, table: &HuffTable) -> VlcResult<u8> {
        let mut code = 0i32;
        for l in 1..=16 {
            code = (code << 1) | self.read_bit()?;
            if table.maxcode[l] >= 0 && code <= table.maxcode[l] {
                let idx = table.valptr[l] + (code - table.mincode[l]) as usize;
                return table
                    .vals
                    .get(idx)
                    .copied()
                    .ok_or_else(|| VlcError::Generic("Huffman index out of range".into()));
            }
        }
        Err(VlcError::Generic("invalid Huffman code in JPEG scan".into()))
    }

    fn receive_extend(&mut self, nbits: u8) -> VlcResult<i32> {
        if nbits == 0 {
            return Ok(0);
        }
        let v = self.read_bits(nbits)?;
        let threshold = 1i32 << (nbits - 1);
        if v < threshold {
            Ok(v - ((1i32 << nbits) - 1))
        } else {
            Ok(v)
        }
    }

    fn handle_restart_if_needed(&mut self) {
        self.bit_buf = 0;
        self.bit_cnt = 0;
        if self.pos + 1 < self.data.len()
            && self.data[self.pos] == 0xFF
            && (0xD0..=0xD7).contains(&self.data[self.pos + 1])
        {
            self.pos += 2;
        }
    }
}

struct BitWriter<'a> {
    out: &'a mut Vec<u8>,
    bit_buf: u32,
    bit_cnt: u8,
}

impl<'a> BitWriter<'a> {
    fn new(out: &'a mut Vec<u8>) -> Self {
        Self {
            out,
            bit_buf: 0,
            bit_cnt: 0,
        }
    }

    fn emit_byte(&mut self, b: u8) {
        self.out.push(b);
        if b == 0xFF {
            self.out.push(0x00);
        }
    }

    fn write_bits(&mut self, bits: u16, len: u8) {
        if len == 0 {
            return;
        }
        self.bit_buf = (self.bit_buf << len) | ((bits as u32) & ((1u32 << len) - 1));
        self.bit_cnt += len;
        while self.bit_cnt >= 8 {
            self.bit_cnt -= 8;
            let b = ((self.bit_buf >> self.bit_cnt) & 0xFF) as u8;
            self.emit_byte(b);
        }
    }

    fn flush(&mut self) {
        if self.bit_cnt > 0 {
            let pad = 8 - self.bit_cnt;
            let b = (((self.bit_buf << pad) | ((1u32 << pad) - 1)) & 0xFF) as u8;
            self.emit_byte(b);
            self.bit_cnt = 0;
            self.bit_buf = 0;
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct SofComponent {
    id: u8,
    h_samp: u8,
    v_samp: u8,
    qt_idx: usize,
}

struct DecodedJpegFrame {
    width: u32,
    height: u32,
    rgb24: Vec<u8>,
    markers: Vec<JpegMarker>,
}

fn read_be_u16(data: &[u8], pos: usize) -> VlcResult<u16> {
    let bytes: [u8; 2] = data
        .get(pos..pos + 2)
        .and_then(|s| s.try_into().ok())
        .ok_or_else(|| VlcError::Generic("unexpected EOF in JPEG header".into()))?;
    Ok(u16::from_be_bytes(bytes))
}

fn decode_jpeg_frame(data: &[u8]) -> VlcResult<DecodedJpegFrame> {
    if data.len() < 4 || data[0] != 0xFF || data[1] != 0xD8 {
        return Err(VlcError::Generic("not a valid JPEG SOI header".into()));
    }

    let mut pos = 2usize;
    let mut markers = Vec::new();
    let mut qtables: [Option<[u16; DCTSIZE2]>; 4] = [None, None, None, None];
    let mut dc_tables: [Option<HuffTable>; 4] = [None, None, None, None];
    let mut ac_tables: [Option<HuffTable>; 4] = [None, None, None, None];
    let mut restart_interval: u16 = 0;

    let mut width: u32 = 0;
    let mut height: u32 = 0;
    let mut components: Vec<SofComponent> = Vec::new();
    let mut scan_selectors: Vec<(usize, usize, usize)> = Vec::new();
    let mut scan_start: Option<usize> = None;

    while pos < data.len() {
        while pos < data.len() && data[pos] != 0xFF {
            pos += 1;
        }
        while pos < data.len() && data[pos] == 0xFF {
            pos += 1;
        }
        if pos >= data.len() {
            break;
        }
        let marker = data[pos];
        pos += 1;

        if marker == 0x00 || (0xD0..=0xD8).contains(&marker) {
            continue;
        }
        if marker == 0xD9 {
            break;
        }

        let seg_len = read_be_u16(data, pos)? as usize;
        if seg_len < 2 || pos + seg_len > data.len() {
            return Err(VlcError::Generic("invalid JPEG marker segment length".into()));
        }
        let seg = &data[pos + 2..pos + seg_len];
        pos += seg_len;

        match marker {
            EXIF_JPEG_MARKER | ICC_JPEG_MARKER => {
                markers.push(JpegMarker {
                    marker,
                    data: seg.to_vec(),
                });
            }
            0xDB => {
                // DQT
                let mut qpos = 0usize;
                while qpos < seg.len() {
                    let info = seg[qpos];
                    qpos += 1;
                    let prec = info >> 4;
                    let idx = (info & 0x0F) as usize;
                    if idx >= 4 {
                        return Err(VlcError::Generic("invalid DQT table index".into()));
                    }
                    let mut qt = [0u16; DCTSIZE2];
                    if prec == 0 {
                        if qpos + DCTSIZE2 > seg.len() {
                            return Err(VlcError::Generic("truncated 8-bit DQT".into()));
                        }
                        for k in 0..DCTSIZE2 {
                            qt[ZIGZAG[k]] = seg[qpos + k] as u16;
                        }
                        qpos += DCTSIZE2;
                    } else if prec == 1 {
                        if qpos + DCTSIZE2 * 2 > seg.len() {
                            return Err(VlcError::Generic("truncated 16-bit DQT".into()));
                        }
                        for k in 0..DCTSIZE2 {
                            qt[ZIGZAG[k]] = u16::from_be_bytes([
                                seg[qpos + k * 2],
                                seg[qpos + k * 2 + 1],
                            ]);
                        }
                        qpos += DCTSIZE2 * 2;
                    } else {
                        return Err(VlcError::Generic("unsupported DQT precision".into()));
                    }
                    qtables[idx] = Some(qt);
                }
            }
            0xC4 => {
                // DHT
                let mut hpos = 0usize;
                while hpos < seg.len() {
                    if hpos + 17 > seg.len() {
                        return Err(VlcError::Generic("truncated DHT header".into()));
                    }
                    let info = seg[hpos];
                    let tc = info >> 4;
                    let th = (info & 0x0F) as usize;
                    if th >= 4 || tc > 1 {
                        return Err(VlcError::Generic("invalid DHT selector".into()));
                    }
                    let bits: [u8; 16] = seg[hpos + 1..hpos + 17].try_into().map_err(|_| {
                        VlcError::Generic("invalid DHT bit counts".into())
                    })?;
                    let val_count: usize = bits.iter().map(|&b| b as usize).sum();
                    let val_start = hpos + 17;
                    let val_end = val_start + val_count;
                    if val_end > seg.len() {
                        return Err(VlcError::Generic("truncated DHT values".into()));
                    }
                    let table = HuffTable::from_bits_vals(&bits, &seg[val_start..val_end])?;
                    if tc == 0 {
                        dc_tables[th] = Some(table);
                    } else {
                        ac_tables[th] = Some(table);
                    }
                    hpos = val_end;
                }
            }
            0xDD => {
                if seg.len() < 2 {
                    return Err(VlcError::Generic("invalid DRI marker".into()));
                }
                restart_interval = u16::from_be_bytes([seg[0], seg[1]]);
            }
            0xC0 | 0xC1 => {
                if seg.len() < 6 {
                    return Err(VlcError::Generic("truncated SOF marker".into()));
                }
                let precision = seg[0];
                if precision != 8 {
                    return Err(VlcError::Unsupported(format!(
                        "unsupported JPEG bit depth {precision}"
                    )));
                }
                height = u16::from_be_bytes([seg[1], seg[2]]) as u32;
                width = u16::from_be_bytes([seg[3], seg[4]]) as u32;
                let ncomp = seg[5] as usize;
                if width == 0 || height == 0 || (ncomp != 1 && ncomp != 3) {
                    return Err(VlcError::Unsupported("unsupported JPEG dimensions/components".into()));
                }
                if seg.len() < 6 + ncomp * 3 {
                    return Err(VlcError::Generic("truncated SOF components".into()));
                }
                components.clear();
                for c in 0..ncomp {
                    let base = 6 + c * 3;
                    let id = seg[base];
                    let samp = seg[base + 1];
                    let h_samp = samp >> 4;
                    let v_samp = samp & 0x0F;
                    let qt_idx = seg[base + 2] as usize;
                    if h_samp == 0 || v_samp == 0 || h_samp > 4 || v_samp > 4 || qt_idx >= 4 {
                        return Err(VlcError::Generic("invalid SOF sampling/qt".into()));
                    }
                    components.push(SofComponent {
                        id,
                        h_samp,
                        v_samp,
                        qt_idx,
                    });
                }
            }
            0xC2 => {
                return Err(VlcError::Unsupported(
                    "progressive JPEG scans require sequential baseline input".into(),
                ));
            }
            0xDA => {
                if components.is_empty() || seg.is_empty() {
                    return Err(VlcError::Generic("SOS before SOF".into()));
                }
                let ns = seg[0] as usize;
                if ns != components.len() || seg.len() < 1 + ns * 2 + 3 {
                    return Err(VlcError::Generic("invalid SOS component count".into()));
                }
                scan_selectors.clear();
                for s in 0..ns {
                    let cs = seg[1 + s * 2];
                    let td_ta = seg[2 + s * 2];
                    let dc_idx = (td_ta >> 4) as usize;
                    let ac_idx = (td_ta & 0x0F) as usize;
                    let comp_idx = components
                        .iter()
                        .position(|c| c.id == cs)
                        .ok_or_else(|| VlcError::Generic("unknown SOS component ID".into()))?;
                    if dc_idx >= 4 || ac_idx >= 4 {
                        return Err(VlcError::Generic("invalid SOS Huffman index".into()));
                    }
                    scan_selectors.push((comp_idx, dc_idx, ac_idx));
                }
                scan_start = Some(pos);
                break;
            }
            _ => {}
        }
    }

    let scan_offset = scan_start.ok_or_else(|| VlcError::Generic("missing JPEG SOS marker".into()))?;
    if width == 0 || height == 0 || components.is_empty() {
        return Err(VlcError::Generic("missing JPEG SOF dimensions".into()));
    }

    let max_h = components.iter().map(|c| c.h_samp as usize).max().unwrap_or(1);
    let max_v = components.iter().map(|c| c.v_samp as usize).max().unwrap_or(1);
    let mcu_w = max_h * DCTSIZE;
    let mcu_h = max_v * DCTSIZE;
    let mcus_x = (width as usize).div_ceil(mcu_w);
    let mcus_y = (height as usize).div_ceil(mcu_h);

    let mut planes: Vec<Vec<u8>> = components
        .iter()
        .map(|c| {
            let pw = mcus_x * (c.h_samp as usize) * DCTSIZE;
            let ph = mcus_y * (c.v_samp as usize) * DCTSIZE;
            vec![128u8; pw * ph]
        })
        .collect();
    let plane_widths: Vec<usize> = components
        .iter()
        .map(|c| mcus_x * (c.h_samp as usize) * DCTSIZE)
        .collect();

    let cos = dct_cos_table();
    let mut reader = BitReader::new(data, scan_offset);
    let mut dc_pred = vec![0i32; components.len()];
    let mut mcu_counter = 0usize;

    for my in 0..mcus_y {
        for mx in 0..mcus_x {
            if restart_interval > 0
                && mcu_counter > 0
                && (mcu_counter % restart_interval as usize) == 0
            {
                dc_pred.fill(0);
                reader.handle_restart_if_needed();
            }

            for &(comp_idx, dc_idx, ac_idx) in &scan_selectors {
                let comp = components[comp_idx];
                let qtable = qtables[comp.qt_idx]
                    .as_ref()
                    .ok_or_else(|| VlcError::Generic("missing DQT table".into()))?;
                let dc_tab = dc_tables[dc_idx]
                    .as_ref()
                    .ok_or_else(|| VlcError::Generic("missing DC Huffman table".into()))?;
                let ac_tab = ac_tables[ac_idx]
                    .as_ref()
                    .ok_or_else(|| VlcError::Generic("missing AC Huffman table".into()))?;

                for bv in 0..comp.v_samp as usize {
                    for bh in 0..comp.h_samp as usize {
                        let mut coeffs = [0.0_f32; DCTSIZE2];
                        let dc_cat = reader.decode_huff(dc_tab)?;
                        let dc_diff = reader.receive_extend(dc_cat)?;
                        dc_pred[comp_idx] += dc_diff;
                        coeffs[0] = (dc_pred[comp_idx] as f32) * (qtable[0] as f32);

                        let mut k = 1usize;
                        while k < DCTSIZE2 {
                            let sym = reader.decode_huff(ac_tab)?;
                            if sym == 0x00 {
                                break;
                            }
                            let run = (sym >> 4) as usize;
                            let cat = sym & 0x0F;
                            if sym == 0xF0 {
                                k += 16;
                                continue;
                            }
                            k += run;
                            if k >= DCTSIZE2 {
                                return Err(VlcError::Generic("JPEG AC coefficient overflow".into()));
                            }
                            let ac_val = reader.receive_extend(cat)?;
                            let nat = ZIGZAG[k];
                            coeffs[nat] = (ac_val as f32) * (qtable[nat] as f32);
                            k += 1;
                        }

                        let pixels_8x8 = inverse_dct_8x8(&cos, &coeffs);
                        let bx = (mx * comp.h_samp as usize + bh) * DCTSIZE;
                        let by = (my * comp.v_samp as usize + bv) * DCTSIZE;
                        let stride = plane_widths[comp_idx];
                        let plane = &mut planes[comp_idx];
                        for py in 0..DCTSIZE {
                            let dst_row = (by + py) * stride + bx;
                            let src_row = py * DCTSIZE;
                            plane[dst_row..dst_row + DCTSIZE]
                                .copy_from_slice(&pixels_8x8[src_row..src_row + DCTSIZE]);
                        }
                    }
                }
            }

            mcu_counter += 1;
        }
    }

    let w = width as usize;
    let h = height as usize;
    let mut rgb24 = vec![0u8; w * h * 3];

    if components.len() == 1 {
        let y_stride = plane_widths[0];
        let y_plane = &planes[0];
        for y in 0..h {
            for x in 0..w {
                let lum = y_plane[y * y_stride + x];
                let dst = (y * w + x) * 3;
                rgb24[dst] = lum;
                rgb24[dst + 1] = lum;
                rgb24[dst + 2] = lum;
            }
        }
    } else {
        let c0 = components[0];
        let c1 = components[1];
        let c2 = components[2];
        for y in 0..h {
            let y0 = (y * c0.v_samp as usize) / max_v;
            let y1 = (y * c1.v_samp as usize) / max_v;
            let y2 = (y * c2.v_samp as usize) / max_v;
            for x in 0..w {
                let x0 = (x * c0.h_samp as usize) / max_h;
                let x1 = (x * c1.h_samp as usize) / max_h;
                let x2 = (x * c2.h_samp as usize) / max_h;

                let yy = planes[0][y0 * plane_widths[0] + x0] as f32;
                let cb = planes[1][y1 * plane_widths[1] + x1] as f32 - 128.0;
                let cr = planes[2][y2 * plane_widths[2] + x2] as f32 - 128.0;

                let r = (yy + 1.402 * cr).round().clamp(0.0, 255.0) as u8;
                let g = (yy - 0.344_136 * cb - 0.714_136 * cr)
                    .round()
                    .clamp(0.0, 255.0) as u8;
                let b = (yy + 1.772 * cb).round().clamp(0.0, 255.0) as u8;

                let dst = (y * w + x) * 3;
                rgb24[dst] = r;
                rgb24[dst + 1] = g;
                rgb24[dst + 2] = b;
            }
        }
    }

    Ok(DecodedJpegFrame {
        width,
        height,
        rgb24,
        markers,
    })
}

fn scale_quant_table(base: &[u16; DCTSIZE2], quality: i32) -> [u16; DCTSIZE2] {
    let q = quality.clamp(1, 100);
    let scale = if q < 50 { 5000 / q } else { 200 - q * 2 };
    let mut out = [0u16; DCTSIZE2];
    for i in 0..DCTSIZE2 {
        let scaled = ((base[i] as i32) * scale + 50) / 100;
        out[i] = scaled.clamp(1, 255) as u16;
    }
    out
}

fn write_dht_segment(out: &mut Vec<u8>, tc: u8, th: u8, bits: &[u8; 16], vals: &[u8]) {
    let len = 2 + 1 + 16 + vals.len();
    out.push(0xFF);
    out.push(0xC4);
    out.extend_from_slice(&(len as u16).to_be_bytes());
    out.push((tc << 4) | (th & 0x0F));
    out.extend_from_slice(bits);
    out.extend_from_slice(vals);
}

fn write_dqt_segment(out: &mut Vec<u8>, id: u8, qtable: &[u16; DCTSIZE2]) {
    out.push(0xFF);
    out.push(0xDB);
    out.extend_from_slice(&((2 + 1 + DCTSIZE2) as u16).to_be_bytes());
    out.push(id & 0x0F);
    for &nat in &ZIGZAG {
        out.push(qtable[nat].clamp(1, 255) as u8);
    }
}

fn encode_vli(val: i32) -> (u8, u16) {
    if val == 0 {
        return (0, 0);
    }
    let abs = val.unsigned_abs();
    let cat = (32 - abs.leading_zeros()) as u8;
    let bits = if val > 0 {
        val as u16
    } else {
        ((1i32 << cat) - 1 + val) as u16
    };
    (cat, bits)
}

#[allow(clippy::too_many_arguments)]
fn encode_8x8_block(
    bw: &mut BitWriter<'_>,
    cos: &[[f32; DCTSIZE]; DCTSIZE],
    samples: &[f32; DCTSIZE2],
    qtable: &[u16; DCTSIZE2],
    dc_huff: &HuffEncTable,
    ac_huff: &HuffEncTable,
    dc_pred: &mut i32,
) {
    let dct = forward_dct_8x8(cos, samples);
    let mut zz = [0i32; DCTSIZE2];
    for (k, &nat) in ZIGZAG.iter().enumerate() {
        zz[k] = (dct[nat] / (qtable[nat] as f32)).round() as i32;
    }

    let dc_diff = zz[0] - *dc_pred;
    *dc_pred = zz[0];
    let (dc_cat, dc_bits) = encode_vli(dc_diff);
    let dc_sym = dc_cat as usize;
    bw.write_bits(dc_huff.codes[dc_sym], dc_huff.sizes[dc_sym]);
    bw.write_bits(dc_bits, dc_cat);

    let mut last_nonzero = 0usize;
    for k in (1..DCTSIZE2).rev() {
        if zz[k] != 0 {
            last_nonzero = k;
            break;
        }
    }

    let mut k = 1usize;
    while k <= last_nonzero {
        let mut zero_run = 0usize;
        while k <= last_nonzero && zz[k] == 0 {
            zero_run += 1;
            k += 1;
        }
        while zero_run >= 16 {
            bw.write_bits(ac_huff.codes[0xF0], ac_huff.sizes[0xF0]);
            zero_run -= 16;
        }
        let (ac_cat, ac_bits) = encode_vli(zz[k]);
        let sym = ((zero_run as u8) << 4) | ac_cat;
        bw.write_bits(ac_huff.codes[sym as usize], ac_huff.sizes[sym as usize]);
        bw.write_bits(ac_bits, ac_cat);
        k += 1;
    }

    if last_nonzero < DCTSIZE2 - 1 {
        bw.write_bits(ac_huff.codes[0x00], ac_huff.sizes[0x00]);
    }
}

fn sample_plane_clamped(plane: &Plane, x: usize, y: usize, max_w: usize, max_h: usize) -> f32 {
    let cx = x.min(max_w.saturating_sub(1));
    let cy = y.min(max_h.saturating_sub(1));
    let idx = cy * plane.pitch + cx;
    plane.pixels.get(idx).copied().unwrap_or(128) as f32 - 128.0
}

fn encode_i420_to_jpeg(pic: &Picture, quality: i32) -> VlcResult<Vec<u8>> {
    if pic.planes.len() < 3 {
        return Err(VlcError::InvalidArg("I420 picture requires 3 planes".into()));
    }
    let w = pic.format.visible_width as usize;
    let h = pic.format.visible_height as usize;
    if w == 0 || h == 0 || w > u16::MAX as usize || h > u16::MAX as usize {
        return Err(VlcError::InvalidArg("invalid JPEG encoder dimensions".into()));
    }

    let y_plane = &pic.planes[0];
    let u_plane = &pic.planes[1];
    let v_plane = &pic.planes[2];
    if y_plane.pixels.len() < y_plane.pitch.saturating_mul(h) {
        return Err(VlcError::InvalidArg("truncated Y plane".into()));
    }

    let qt_luma = scale_quant_table(&STD_LUMA_QUANT, quality);
    let qt_chroma = scale_quant_table(&STD_CHROMA_QUANT, quality);

    let dc_luma = HuffEncTable::from_bits_vals(&STD_DC_LUMA_BITS, &STD_DC_LUMA_VALS);
    let dc_chroma = HuffEncTable::from_bits_vals(&STD_DC_CHROMA_BITS, &STD_DC_CHROMA_VALS);
    let ac_luma = HuffEncTable::from_bits_vals(&STD_AC_LUMA_BITS, &STD_AC_LUMA_VALS);
    let ac_chroma = HuffEncTable::from_bits_vals(&STD_AC_CHROMA_BITS, &STD_AC_CHROMA_VALS);

    let mut out = Vec::with_capacity(w * h + 1024);

    // SOI
    out.extend_from_slice(&[0xFF, 0xD8]);

    // APP1 EXIF Orientation (mirrors jpeg.c lines 692-705)
    let exif = build_exif_orientation_app1(pic.format.orientation);
    out.extend_from_slice(&[0xFF, EXIF_JPEG_MARKER]);
    out.extend_from_slice(&((2 + exif.len()) as u16).to_be_bytes());
    out.extend_from_slice(&exif);

    // DQT
    write_dqt_segment(&mut out, 0, &qt_luma);
    write_dqt_segment(&mut out, 1, &qt_chroma);

    // SOF0 (Baseline DCT, 4:2:0 YCbCr)
    out.extend_from_slice(&[0xFF, 0xC0]);
    out.extend_from_slice(&17u16.to_be_bytes());
    out.push(8);
    out.extend_from_slice(&(h as u16).to_be_bytes());
    out.extend_from_slice(&(w as u16).to_be_bytes());
    out.push(3);
    out.extend_from_slice(&[1, 0x22, 0]);
    out.extend_from_slice(&[2, 0x11, 1]);
    out.extend_from_slice(&[3, 0x11, 1]);

    // DHT
    write_dht_segment(&mut out, 0, 0, &STD_DC_LUMA_BITS, &STD_DC_LUMA_VALS);
    write_dht_segment(&mut out, 1, 0, &STD_AC_LUMA_BITS, &STD_AC_LUMA_VALS);
    write_dht_segment(&mut out, 0, 1, &STD_DC_CHROMA_BITS, &STD_DC_CHROMA_VALS);
    write_dht_segment(&mut out, 1, 1, &STD_AC_CHROMA_BITS, &STD_AC_CHROMA_VALS);

    // SOS
    out.extend_from_slice(&[0xFF, 0xDA]);
    out.extend_from_slice(&12u16.to_be_bytes());
    out.push(3);
    out.extend_from_slice(&[1, 0x00]);
    out.extend_from_slice(&[2, 0x11]);
    out.extend_from_slice(&[3, 0x11]);
    out.extend_from_slice(&[0x00, 0x3F, 0x00]);

    let cos = dct_cos_table();
    let mcus_x = w.div_ceil(16);
    let mcus_y = h.div_ceil(16);
    let cw = w.div_ceil(2);
    let ch = h.div_ceil(2);

    let mut dc_pred = [0i32; 3];
    let mut bw = BitWriter::new(&mut out);

    for my in 0..mcus_y {
        for mx in 0..mcus_x {
            // 4 Y blocks in 2x2 MCU order
            for by in 0..2 {
                for bx in 0..2 {
                    let mut block = [0.0_f32; DCTSIZE2];
                    let base_x = mx * 16 + bx * DCTSIZE;
                    let base_y = my * 16 + by * DCTSIZE;
                    for py in 0..DCTSIZE {
                        for px in 0..DCTSIZE {
                            block[py * DCTSIZE + px] =
                                sample_plane_clamped(y_plane, base_x + px, base_y + py, w, h);
                        }
                    }
                    encode_8x8_block(
                        &mut bw,
                        &cos,
                        &block,
                        &qt_luma,
                        &dc_luma,
                        &ac_luma,
                        &mut dc_pred[0],
                    );
                }
            }

            // Cb block
            let mut u_block = [0.0_f32; DCTSIZE2];
            let c_base_x = mx * DCTSIZE;
            let c_base_y = my * DCTSIZE;
            for py in 0..DCTSIZE {
                for px in 0..DCTSIZE {
                    u_block[py * DCTSIZE + px] =
                        sample_plane_clamped(u_plane, c_base_x + px, c_base_y + py, cw, ch);
                }
            }
            encode_8x8_block(
                &mut bw,
                &cos,
                &u_block,
                &qt_chroma,
                &dc_chroma,
                &ac_chroma,
                &mut dc_pred[1],
            );

            // Cr block
            let mut v_block = [0.0_f32; DCTSIZE2];
            for py in 0..DCTSIZE {
                for px in 0..DCTSIZE {
                    v_block[py * DCTSIZE + px] =
                        sample_plane_clamped(v_plane, c_base_x + px, c_base_y + py, cw, ch);
                }
            }
            encode_8x8_block(
                &mut bw,
                &cos,
                &v_block,
                &qt_chroma,
                &dc_chroma,
                &ac_chroma,
                &mut dc_pred[2],
            );
        }
    }

    bw.flush();
    // EOI
    out.extend_from_slice(&[0xFF, 0xD9]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exif_orientation_roundtrip_and_app1_parser() {
        for raw in 1..=8 {
            let orient = VideoOrientation::from_exif(raw);
            assert_eq!(orient.to_exif() as i32, raw);
            let app1 = build_exif_orientation_app1(orient);
            assert!(app1.starts_with(EXIF_IDENT_STRING));
            assert_eq!(jpeg_parse_exif_app1(&app1), Some(raw));
        }
        assert_eq!(VideoOrientation::from_exif(0), VideoOrientation::TopLeft);
        assert_eq!(VideoOrientation::from_exif(99), VideoOrientation::TopLeft);
        assert_eq!(jpeg_parse_exif_app1(&[0u8; 16]), None);
    }

    #[test]
    fn xmp_spherical_projection_and_viewpoint_parse() {
        let xml = concat!(
            "<x:xmpmeta><rdf:RDF><rdf:Description ",
            "GPano:ProjectionType=\"equirectangular\" ",
            "GPano:PoseHeadingDegrees=\"90.0\" ",
            "GPano:PosePitchDegrees=\"15.0\" ",
            "GPano:InitialViewRollDegrees=\"-5.0\" ",
            "GPano:InitialHorizontalFOVDegrees=\"110.0\"/>",
            "</rdf:RDF></x:xmpmeta>"
        );
        let mut payload = Vec::from(EXIF_XMP_STRING.as_slice());
        payload.extend_from_slice(xml.as_bytes());

        let mut fmt = VideoFormat::default();
        assert!(jpeg_parse_xmp(&payload, &mut fmt));
        assert_eq!(fmt.projection_mode, ProjectionMode::Equirectangular);
        assert!((fmt.pose.yaw - 90.0).abs() < 1e-4);
        assert!((fmt.pose.pitch - 15.0).abs() < 1e-4);
        assert!((fmt.pose.roll + 5.0).abs() < 1e-4);
        assert!((fmt.pose.fov - 110.0).abs() < 1e-4);
    }

    #[test]
    fn encode_and_decode_i420_jpeg_roundtrip_with_exif_and_icc() {
        let mut enc_in = EsFormat {
            category: EsCategory::Video,
            codec: VLC_CODEC_I420,
            video: VideoFormat {
                chroma: VLC_CODEC_I420,
                width: 16,
                height: 16,
                visible_width: 16,
                visible_height: 16,
                orientation: VideoOrientation::RightTop,
                ..VideoFormat::default()
            },
        };
        let enc_out = EsFormat {
            category: EsCategory::Video,
            codec: VLC_CODEC_JPEG,
            ..EsFormat::default()
        };

        let mut encoder = JpegEncoder::open(&enc_in, &enc_out, Some(95)).unwrap();
        assert_eq!(encoder.sys.quality, 95);
        assert_eq!(encoder.sys.blocksize, 16 * 16 * 3);

        let mut pic = Picture::new_i420(enc_in.video.clone()).unwrap();
        pic.date = vlc_tick_from_ms(42);
        // Solid neutral mid-gray Y=200, Cb=128, Cr=128 -> R=G=B ~= 200
        pic.planes[0].pixels.fill(200);
        pic.planes[1].pixels.fill(128);
        pic.planes[2].pixels.fill(128);

        let mut encoded = encoder.encode_block(Some(&pic)).unwrap().unwrap();
        assert!(encoded.data.starts_with(&[0xFF, 0xD8]));
        assert!(encoded.data.ends_with(&[0xFF, 0xD9]));
        assert_eq!(encoded.pts, vlc_tick_from_ms(42));
        assert_eq!(encoded.dts, vlc_tick_from_ms(42));

        // Inject a synthetic APP2 ICC profile chunk after SOI (before SOS) to test ancillary assembly
        let icc_bytes = b"TEST_ICC_PROFILE_BYTES";
        let mut app2 = Vec::new();
        app2.extend_from_slice(&[0xFF, ICC_JPEG_MARKER]);
        app2.extend_from_slice(&((2 + 14 + icc_bytes.len()) as u16).to_be_bytes());
        app2.extend_from_slice(ICC_IDENT_STRING);
        app2.push(1);
        app2.push(1);
        app2.extend_from_slice(icc_bytes);
        encoded.data.splice(2..2, app2);

        enc_in.codec = VLC_CODEC_JPEG;
        let mut decoder = JpegDecoder::open(&enc_in).unwrap();
        assert_eq!(decoder.fmt_out.codec, VLC_CODEC_RGB24);
        assert_eq!(decoder.fmt_out.video.transfer, TransferFunction::Srgb);
        assert_eq!(decoder.fmt_out.video.color_range, ColorRange::Full);

        let decoded = decoder.decode_block(Some(&encoded)).unwrap().unwrap();
        assert_eq!(decoded.format.width, 16);
        assert_eq!(decoded.format.height, 16);
        assert_eq!(decoded.format.orientation, VideoOrientation::RightTop);
        assert!(decoded.progressive);
        assert_eq!(decoded.date, vlc_tick_from_ms(42));
        assert_eq!(decoded.icc_profile.unwrap().data, icc_bytes);
        assert_eq!(decoded.planes[0].pixels.len(), 16 * 16 * 3);
        for &channel in &decoded.planes[0].pixels {
            assert!((channel as i32 - 200).abs() <= 4);
        }

        // Corrupted blocks and None drains return Ok(None)
        let mut corrupted = VlcFrame::new(vec![0x00, 0x01]);
        corrupted.flags = BLOCK_FLAG_CORRUPTED;
        assert_eq!(decoder.decode_block(Some(&corrupted)).unwrap(), None);
        assert_eq!(decoder.decode_block(None).unwrap(), None);
        assert_eq!(encoder.encode_block(None).unwrap(), None);
    }

    #[test]
    fn encoder_rejects_overflow_and_wrong_codec() {
        let mut fmt_in = EsFormat::default();
        fmt_in.video.visible_width = u32::MAX;
        fmt_in.video.visible_height = u32::MAX;
        let fmt_out = EsFormat {
            codec: VLC_CODEC_JPEG,
            ..EsFormat::default()
        };
        assert!(JpegEncoder::open(&fmt_in, &fmt_out, None).is_err());

        let wrong_codec = EsFormat {
            codec: VLC_CODEC_RGB24,
            ..EsFormat::default()
        };
        assert!(JpegDecoder::open(&wrong_codec).is_err());
        assert!(JpegEncoder::open(&fmt_in, &wrong_codec, None).is_err());
    }
}
