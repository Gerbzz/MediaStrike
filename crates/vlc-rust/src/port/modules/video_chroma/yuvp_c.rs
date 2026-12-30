//! Pure-Rust port of `videolan/vlc` `modules/video_chroma/yuvp.c`.
//!
//! `YUVP` (8-bit paletted YUVA) to planar `YUVA` and packed 32-bit `RGBA` /
//! `ARGB` / `BGRA` / `ABGR` chroma converter module.
//!
//! Upstream copyright and license provenance:
//! - File: `modules/video_chroma/yuvp.c`
//! - Copyright (C) 2008 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#![allow(dead_code)]

use crate::prelude::*;

/// Module description from `vlc_module_begin()`.
pub const MODULE_DESCRIPTION: &str = "YUVP converter";

/// Video converter callback priority (`set_callback_video_converter( Open, 10 )`).
pub const VIDEO_CONVERTER_PRIORITY: i32 = 10;

/// Chroma conversion probe cost (`vlc_chroma_conv_add_in_outlist(vec, 1, ...)`).
pub const CHROMA_PROBE_COST: u32 = 1;

/// Maximum number of entries in a video palette (`VIDEO_PALETTE_COLORS_MAX`).
pub const VIDEO_PALETTE_COLORS_MAX: usize = 256;

/// Default DVD/subpicture CLUT entry count (`VIDEO_PALETTE_CLUT_COUNT`).
pub const VIDEO_PALETTE_CLUT_COUNT: usize = 16;

/// Y plane index in planar `YUVA` pictures (`Y_PLANE`).
pub const Y_PLANE: usize = 0;
/// U plane index in planar `YUVA` pictures (`U_PLANE`).
pub const U_PLANE: usize = 1;
/// V plane index in planar `YUVA` pictures (`V_PLANE`).
pub const V_PLANE: usize = 2;
/// Alpha plane index in planar `YUVA` pictures (`A_PLANE`).
pub const A_PLANE: usize = 3;

/// Paletted 8-bit YUVA chroma FourCC (`VLC_CODEC_YUVP`).
pub const VLC_CODEC_YUVP: VlcFourcc = VlcFourcc::from_bytes(*b"YUVP");
/// Planar 8-bit YUVA 4:4:4:4 chroma FourCC (`VLC_CODEC_YUVA`).
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");
/// Packed 32-bit RGBA chroma FourCC (`VLC_CODEC_RGBA`).
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
/// Packed 32-bit ARGB chroma FourCC (`VLC_CODEC_ARGB`).
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
/// Packed 32-bit BGRA chroma FourCC (`VLC_CODEC_BGRA`).
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
/// Packed 32-bit ABGR chroma FourCC (`VLC_CODEC_ABGR`).
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");

/// Video picture orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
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

/// 256-entry 4-byte YUVA or RGBA video palette (`video_palette_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoPalette {
    /// Number of in-use palette entries (`i_entries`).
    pub entries: usize,
    /// 4-byte RGBA/YUVA palette entries (`palette[VIDEO_PALETTE_COLORS_MAX][4]`).
    pub palette: [[u8; 4]; VIDEO_PALETTE_COLORS_MAX],
}

impl Default for VideoPalette {
    fn default() -> Self {
        Self::new()
    }
}

impl VideoPalette {
    /// Creates an empty palette with zero active entries.
    pub const fn new() -> Self {
        Self {
            entries: 0,
            palette: [[0u8; 4]; VIDEO_PALETTE_COLORS_MAX],
        }
    }

    /// Creates a palette populated from `entries`, validating `entries.len() <= VIDEO_PALETTE_COLORS_MAX`.
    pub fn from_entries(entries: &[[u8; 4]]) -> VlcResult<Self> {
        if entries.len() > VIDEO_PALETTE_COLORS_MAX {
            return Err(VlcError::InvalidArg(format!(
                "palette entry count {} exceeds VIDEO_PALETTE_COLORS_MAX ({VIDEO_PALETTE_COLORS_MAX})",
                entries.len()
            )));
        }
        let mut out = Self::new();
        out.entries = entries.len();
        out.palette[..entries.len()].copy_from_slice(entries);
        Ok(out)
    }
}

/// Video elementary stream format subset used by `yuvp` (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub orientation: VideoOrientation,
    pub palette: Option<VideoPalette>,
}

impl VideoFormat {
    /// Creates a `VideoFormat` with `TopLeft` orientation and no palette.
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            orientation: VideoOrientation::TopLeft,
            palette: None,
        }
    }

    /// Sets the video orientation on this format.
    pub const fn with_orientation(mut self, orientation: VideoOrientation) -> Self {
        self.orientation = orientation;
        self
    }

    /// Attaches a `VideoPalette` to this format.
    pub fn with_palette(mut self, palette: VideoPalette) -> Self {
        self.palette = Some(palette);
        self
    }
}

/// Single picture plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub lines: usize,
}

impl Plane {
    /// Allocates a zero-initialized plane buffer with `pitch * lines` bytes.
    pub fn new(pitch: usize, lines: usize) -> VlcResult<Self> {
        let total = pitch
            .checked_mul(lines)
            .ok_or_else(|| VlcError::InvalidArg("plane size overflow".into()))?;
        Ok(Self {
            pixels: vec![0u8; total],
            pitch,
            lines,
        })
    }

    /// Wraps an existing pixel buffer after checking it covers `pitch * lines` bytes.
    pub fn from_pixels(pixels: Vec<u8>, pitch: usize, lines: usize) -> VlcResult<Self> {
        let needed = pitch
            .checked_mul(lines)
            .ok_or_else(|| VlcError::InvalidArg("plane size overflow".into()))?;
        if pixels.len() < needed {
            return Err(VlcError::InvalidArg(format!(
                "plane buffer length {} is smaller than pitch * lines ({needed})",
                pixels.len()
            )));
        }
        Ok(Self {
            pixels,
            pitch,
            lines,
        })
    }
}

/// Video frame container (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
}

impl Picture {
    /// Constructs a `Picture` from a format and pre-allocated planes.
    pub fn new(format: VideoFormat, planes: Vec<Plane>) -> Self {
        Self { format, planes }
    }

    /// Allocates a zeroed `Picture` matching one of the chromas supported by `yuvp`.
    pub fn allocate(format: VideoFormat) -> VlcResult<Self> {
        let w = format.width as usize;
        let h = format.height as usize;
        let planes = if format.chroma == VLC_CODEC_YUVP {
            vec![Plane::new(w, h)?]
        } else if format.chroma == VLC_CODEC_YUVA {
            vec![
                Plane::new(w, h)?,
                Plane::new(w, h)?,
                Plane::new(w, h)?,
                Plane::new(w, h)?,
            ]
        } else if is_packed_rgba(format.chroma) {
            let pitch = w
                .checked_mul(4)
                .ok_or_else(|| VlcError::InvalidArg("RGBA pitch overflow".into()))?;
            vec![Plane::new(pitch, h)?]
        } else {
            return Err(VlcError::Unsupported(format!(
                "unsupported chroma for Picture::allocate: {}",
                format.chroma
            )));
        };
        Ok(Self { format, planes })
    }
}

/// Entry registered in `vlc_chroma_conv_vec` by `ProbeChroma`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ChromaConvEntry {
    pub cost: u32,
    pub input: VlcFourcc,
    pub outputs: Vec<VlcFourcc>,
}

/// Registers `yuvp` supported conversions (`ProbeChroma` in `yuvp.c`).
pub fn probe_chroma(vec: &mut Vec<ChromaConvEntry>) {
    vec.push(ChromaConvEntry {
        cost: CHROMA_PROBE_COST,
        input: VLC_CODEC_YUVP,
        outputs: vec![
            VLC_CODEC_RGBA,
            VLC_CODEC_ARGB,
            VLC_CODEC_BGRA,
            VLC_CODEC_ABGR,
            VLC_CODEC_YUVA,
        ],
    });
}

/// Returns `true` if `chroma` matches `CASE_PACKED_RGBA` from `filter_picture.h`.
pub const fn is_packed_rgba(chroma: VlcFourcc) -> bool {
    chroma.0 == VLC_CODEC_RGBA.0
        || chroma.0 == VLC_CODEC_ARGB.0
        || chroma.0 == VLC_CODEC_BGRA.0
        || chroma.0 == VLC_CODEC_ABGR.0
}

/// Returns byte offsets `(r, g, b, a)` within a 4-byte packed RGBA pixel (`GetPackedRgbIndexes`).
pub fn get_packed_rgb_indexes(chroma: VlcFourcc) -> VlcResult<(usize, usize, usize, usize)> {
    match chroma {
        c if c == VLC_CODEC_RGBA => Ok((0, 1, 2, 3)),
        c if c == VLC_CODEC_ARGB => Ok((1, 2, 3, 0)),
        c if c == VLC_CODEC_BGRA => Ok((2, 1, 0, 3)),
        c if c == VLC_CODEC_ABGR => Ok((3, 2, 1, 0)),
        _ => Err(VlcError::Generic(format!(
            "unsupported packed RGBA chroma: {chroma}"
        ))),
    }
}

/// Clamps an integer sample to `[0, 255]` (`vlc_uint8` in `filter_picture.h`).
#[inline]
pub const fn vlc_uint8(v: i32) -> u8 {
    if v > 255 {
        255
    } else if v < 0 {
        0
    } else {
        v as u8
    }
}

/// Converts a single YUV pixel to RGB using VLC's fixed-point `Yuv2Rgb` coefficients.
#[inline]
pub const fn yuv_to_rgb(y1: u8, u1: u8, v1: u8) -> (u8, u8, u8) {
    const SCALEBITS: i32 = 10;
    const ONE_HALF: i32 = 1 << (SCALEBITS - 1);
    const SCALE: f64 = (1 << SCALEBITS) as f64;

    const FIX_V_R: i32 = ((1.40200_f64 * 255.0 / 224.0) * SCALE + 0.5) as i32;
    const FIX_U_G: i32 = ((0.34414_f64 * 255.0 / 224.0) * SCALE + 0.5) as i32;
    const FIX_V_G: i32 = ((0.71414_f64 * 255.0 / 224.0) * SCALE + 0.5) as i32;
    const FIX_U_B: i32 = ((1.77200_f64 * 255.0 / 224.0) * SCALE + 0.5) as i32;
    const FIX_Y: i32 = ((255.0_f64 / 219.0) * SCALE + 0.5) as i32;

    let cb = (u1 as i32) - 128;
    let cr = (v1 as i32) - 128;
    let r_add = FIX_V_R * cr + ONE_HALF;
    let g_add = -FIX_U_G * cb - FIX_V_G * cr + ONE_HALF;
    let b_add = FIX_U_B * cb + ONE_HALF;
    let y = ((y1 as i32) - 16) * FIX_Y;

    let r = vlc_uint8((y + r_add) >> SCALEBITS);
    let g = vlc_uint8((y + g_add) >> SCALEBITS);
    let b = vlc_uint8((y + b_add) >> SCALEBITS);
    (r, g, b)
}

/// Converts a YUVA `VideoPalette` into a packed RGBA-ordered `VideoPalette` for `out_chroma`.
///
/// Entries with alpha `== 0` are zeroed out (`[0, 0, 0, 0]`) matching upstream `Convert`.
pub fn build_rgba_palette(yuvp: &VideoPalette, out_chroma: VlcFourcc) -> VlcResult<VideoPalette> {
    if yuvp.entries > VIDEO_PALETTE_COLORS_MAX {
        return Err(VlcError::InvalidArg(format!(
            "palette entry count {} exceeds VIDEO_PALETTE_COLORS_MAX ({VIDEO_PALETTE_COLORS_MAX})",
            yuvp.entries
        )));
    }
    let (r_idx, g_idx, b_idx, a_idx) = get_packed_rgb_indexes(out_chroma)?;
    let mut rgbp = VideoPalette::new();
    rgbp.entries = yuvp.entries;

    for i in 0..yuvp.entries {
        let entry = yuvp.palette[i];
        if entry[3] == 0 {
            rgbp.palette[i] = [0, 0, 0, 0];
            continue;
        }
        let (r, g, b) = yuv_to_rgb(entry[0], entry[1], entry[2]);
        rgbp.palette[i][r_idx] = r;
        rgbp.palette[i][g_idx] = g;
        rgbp.palette[i][b_idx] = b;
        rgbp.palette[i][a_idx] = entry[3];
    }

    Ok(rgbp)
}

/// Stateful `YUVP` -> `YUVA` / packed `RGBA` video converter filter (`filter_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct YuvpFilter {
    fmt_in: VideoFormat,
    fmt_out: VideoFormat,
}

impl YuvpFilter {
    /// Probes and opens a `YUVP` converter (`Open` in `yuvp.c`).
    ///
    /// Only supports `YUVP` -> `YUVA` or `RGBA`/`ARGB`/`BGRA`/`ABGR` without scaling
    /// or orientation change.
    pub fn open(fmt_in: VideoFormat, fmt_out: VideoFormat) -> VlcResult<Self> {
        if fmt_in.chroma != VLC_CODEC_YUVP {
            return Err(VlcError::Generic(format!(
                "unsupported input chroma {}: expected YUVP",
                fmt_in.chroma
            )));
        }
        if fmt_out.chroma != VLC_CODEC_YUVA && !is_packed_rgba(fmt_out.chroma) {
            return Err(VlcError::Generic(format!(
                "unsupported output chroma {}: expected YUVA or packed RGBA",
                fmt_out.chroma
            )));
        }
        if fmt_in.width != fmt_out.width
            || fmt_in.height != fmt_out.height
            || fmt_in.orientation != fmt_out.orientation
        {
            return Err(VlcError::Generic(
                "YUVP converter does not support scaling or orientation changes".into(),
            ));
        }

        Ok(Self { fmt_in, fmt_out })
    }

    /// Returns the configured input video format.
    pub fn fmt_in(&self) -> &VideoFormat {
        &self.fmt_in
    }

    /// Returns the configured output video format.
    pub fn fmt_out(&self) -> &VideoFormat {
        &self.fmt_out
    }

    /// Converts `source` (`YUVP`) into `dest` (`YUVA` or packed RGBA) (`Convert` in `yuvp.c`).
    pub fn convert(&self, source: &Picture, dest: &mut Picture) -> VlcResult<()> {
        let yuvp = self
            .fmt_in
            .palette
            .as_ref()
            .or(source.format.palette.as_ref())
            .ok_or_else(|| VlcError::InvalidArg("missing YUVP input palette".into()))?;

        if yuvp.entries > VIDEO_PALETTE_COLORS_MAX {
            return Err(VlcError::InvalidArg(format!(
                "palette entry count {} exceeds VIDEO_PALETTE_COLORS_MAX ({VIDEO_PALETTE_COLORS_MAX})",
                yuvp.entries
            )));
        }

        if source.format.chroma != VLC_CODEC_YUVP {
            return Err(VlcError::InvalidArg(format!(
                "source chroma {} is not YUVP",
                source.format.chroma
            )));
        }
        if source.format.width != self.fmt_in.width || source.format.height != self.fmt_in.height {
            return Err(VlcError::InvalidArg(
                "source dimensions do not match filter input format".into(),
            ));
        }
        if dest.format.chroma != self.fmt_out.chroma {
            return Err(VlcError::InvalidArg(format!(
                "destination chroma {} does not match filter output chroma {}",
                dest.format.chroma, self.fmt_out.chroma
            )));
        }
        if dest.format.width != self.fmt_out.width || dest.format.height != self.fmt_out.height {
            return Err(VlcError::InvalidArg(
                "destination dimensions do not match filter output format".into(),
            ));
        }

        let width = self.fmt_in.width as usize;
        let height = self.fmt_in.height as usize;

        let src_plane = source
            .planes
            .first()
            .ok_or_else(|| VlcError::InvalidArg("source picture has no planes".into()))?;
        validate_plane_bounds(src_plane, width, height, "source")?;

        if self.fmt_out.chroma == VLC_CODEC_YUVA {
            if dest.planes.len() < 4 {
                return Err(VlcError::InvalidArg(format!(
                    "YUVA destination picture requires 4 planes, got {}",
                    dest.planes.len()
                )));
            }
            for (idx, name) in [(Y_PLANE, "Y"), (U_PLANE, "U"), (V_PLANE, "V"), (A_PLANE, "A")] {
                validate_plane_bounds(&dest.planes[idx], width, height, name)?;
            }

            let (plane_y, rest) = dest.planes.split_at_mut(1);
            let (plane_u, rest) = rest.split_at_mut(1);
            let (plane_v, rest) = rest.split_at_mut(1);
            let plane_a = &mut rest[0];

            for y in 0..height {
                let src_row = &src_plane.pixels[y * src_plane.pitch..y * src_plane.pitch + width];
                let y_row =
                    &mut plane_y[0].pixels[y * plane_y[0].pitch..y * plane_y[0].pitch + width];
                let u_row =
                    &mut plane_u[0].pixels[y * plane_u[0].pitch..y * plane_u[0].pitch + width];
                let v_row =
                    &mut plane_v[0].pixels[y * plane_v[0].pitch..y * plane_v[0].pitch + width];
                let a_row = &mut plane_a.pixels[y * plane_a.pitch..y * plane_a.pitch + width];

                for x in 0..width {
                    let v = src_row[x] as usize;
                    if v >= yuvp.entries {
                        continue;
                    }
                    let entry = yuvp.palette[v];
                    y_row[x] = entry[0];
                    u_row[x] = entry[1];
                    v_row[x] = entry[2];
                    a_row[x] = entry[3];
                }
            }
            return Ok(());
        }

        let rgbp = build_rgba_palette(yuvp, self.fmt_out.chroma)?;
        let dst_row_bytes = width
            .checked_mul(4)
            .ok_or_else(|| VlcError::InvalidArg("RGBA row byte count overflow".into()))?;
        let dst_plane = dest
            .planes
            .first_mut()
            .ok_or_else(|| VlcError::InvalidArg("destination picture has no planes".into()))?;
        validate_plane_bounds(dst_plane, dst_row_bytes, height, "destination")?;

        for y in 0..height {
            let src_row = &src_plane.pixels[y * src_plane.pitch..y * src_plane.pitch + width];
            let dst_row = &mut dst_plane.pixels
                [y * dst_plane.pitch..y * dst_plane.pitch + dst_row_bytes];

            for x in 0..width {
                let v = src_row[x] as usize;
                if v >= rgbp.entries {
                    continue;
                }
                dst_row[4 * x..4 * x + 4].copy_from_slice(&rgbp.palette[v]);
            }
        }

        Ok(())
    }
}

fn validate_plane_bounds(
    plane: &Plane,
    row_bytes: usize,
    height: usize,
    label: &str,
) -> VlcResult<()> {
    if height == 0 || row_bytes == 0 {
        return Ok(());
    }
    if plane.pitch < row_bytes {
        return Err(VlcError::InvalidArg(format!(
            "{label} plane pitch ({}) is smaller than required row bytes ({row_bytes})",
            plane.pitch
        )));
    }
    if plane.lines < height {
        return Err(VlcError::InvalidArg(format!(
            "{label} plane lines ({}) is smaller than height ({height})",
            plane.lines
        )));
    }
    let required_len = (height - 1)
        .checked_mul(plane.pitch)
        .and_then(|offset| offset.checked_add(row_bytes))
        .ok_or_else(|| VlcError::InvalidArg(format!("{label} plane size overflow")))?;
    if plane.pixels.len() < required_len {
        return Err(VlcError::InvalidArg(format!(
            "{label} plane buffer length ({}) is smaller than required ({required_len})",
            plane.pixels.len()
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_chroma_registers_expected_conversions() {
        let mut vec = Vec::new();
        probe_chroma(&mut vec);
        assert_eq!(vec.len(), 1);
        assert_eq!(vec[0].cost, 1);
        assert_eq!(vec[0].input, VLC_CODEC_YUVP);
        assert_eq!(
            vec[0].outputs,
            vec![
                VLC_CODEC_RGBA,
                VLC_CODEC_ARGB,
                VLC_CODEC_BGRA,
                VLC_CODEC_ABGR,
                VLC_CODEC_YUVA,
            ]
        );
    }

    #[test]
    fn open_validates_chromas_dimensions_and_orientation() {
        for out_chroma in [
            VLC_CODEC_YUVA,
            VLC_CODEC_RGBA,
            VLC_CODEC_ARGB,
            VLC_CODEC_BGRA,
            VLC_CODEC_ABGR,
        ] {
            let fmt_in = VideoFormat::new(VLC_CODEC_YUVP, 16, 8);
            let fmt_out = VideoFormat::new(out_chroma, 16, 8);
            assert!(YuvpFilter::open(fmt_in, fmt_out).is_ok());
        }

        // Wrong input chroma
        assert!(
            YuvpFilter::open(
                VideoFormat::new(VLC_CODEC_RGBA, 16, 8),
                VideoFormat::new(VLC_CODEC_YUVA, 16, 8),
            )
            .is_err()
        );
        // Unsupported output chroma
        assert!(
            YuvpFilter::open(
                VideoFormat::new(VLC_CODEC_YUVP, 16, 8),
                VideoFormat::new(VlcFourcc::from_bytes(*b"I420"), 16, 8),
            )
            .is_err()
        );
        // Dimension mismatch (no scaling)
        assert!(
            YuvpFilter::open(
                VideoFormat::new(VLC_CODEC_YUVP, 16, 8),
                VideoFormat::new(VLC_CODEC_RGBA, 32, 8),
            )
            .is_err()
        );
        // Orientation mismatch
        assert!(
            YuvpFilter::open(
                VideoFormat::new(VLC_CODEC_YUVP, 16, 8)
                    .with_orientation(VideoOrientation::TopLeft),
                VideoFormat::new(VLC_CODEC_RGBA, 16, 8)
                    .with_orientation(VideoOrientation::RightTop),
            )
            .is_err()
        );
    }

    #[test]
    fn yuv_to_rgb_matches_vlc_fixed_point_math() {
        // Limited-range BT.601 black and white
        assert_eq!(yuv_to_rgb(16, 128, 128), (0, 0, 0));
        assert_eq!(yuv_to_rgb(235, 128, 128), (255, 255, 255));

        // Clamping extremes
        assert_eq!(yuv_to_rgb(0, 128, 128), (0, 0, 0));
        assert_eq!(yuv_to_rgb(255, 255, 255), (255, 125, 255));

        // Mid-grey neutral chroma
        let (r, g, b) = yuv_to_rgb(126, 128, 128);
        assert_eq!((r, g, b), (128, 128, 128));
    }

    #[test]
    fn convert_yuvp_to_yuva_copies_palette_planes_and_skips_oob() {
        let palette = VideoPalette::from_entries(&[
            [16, 128, 128, 0],
            [235, 128, 128, 255],
            [100, 90, 200, 128],
        ])
        .unwrap();

        let fmt_in = VideoFormat::new(VLC_CODEC_YUVP, 4, 1).with_palette(palette);
        let fmt_out = VideoFormat::new(VLC_CODEC_YUVA, 4, 1);
        let filter = YuvpFilter::open(fmt_in.clone(), fmt_out.clone()).unwrap();

        let mut src = Picture::allocate(fmt_in).unwrap();
        // Pixel index 3 is >= entries (3) and should leave destination untouched.
        src.planes[0].pixels = vec![0, 1, 2, 3];

        let mut dst = Picture::allocate(fmt_out).unwrap();
        dst.planes[Y_PLANE].pixels[3] = 77;
        dst.planes[U_PLANE].pixels[3] = 77;
        dst.planes[V_PLANE].pixels[3] = 77;
        dst.planes[A_PLANE].pixels[3] = 77;

        filter.convert(&src, &mut dst).unwrap();

        assert_eq!(dst.planes[Y_PLANE].pixels, vec![16, 235, 100, 77]);
        assert_eq!(dst.planes[U_PLANE].pixels, vec![128, 128, 90, 77]);
        assert_eq!(dst.planes[V_PLANE].pixels, vec![128, 128, 200, 77]);
        assert_eq!(dst.planes[A_PLANE].pixels, vec![0, 255, 128, 77]);
    }

    #[test]
    fn convert_yuvp_to_packed_rgba_variants_and_transparent_zeroing() {
        let palette = VideoPalette::from_entries(&[
            // Alpha == 0 must zero all 4 output channels even if Y/U/V are non-zero.
            [200, 50, 220, 0],
            // Opaque limited-range white -> (255, 255, 255)
            [235, 128, 128, 255],
            // Semi-transparent color
            [81, 90, 240, 180],
        ])
        .unwrap();

        let expected_rgb2 = yuv_to_rgb(81, 90, 240);

        for chroma in [
            VLC_CODEC_RGBA,
            VLC_CODEC_ARGB,
            VLC_CODEC_BGRA,
            VLC_CODEC_ABGR,
        ] {
            let fmt_in = VideoFormat::new(VLC_CODEC_YUVP, 3, 1).with_palette(palette.clone());
            let fmt_out = VideoFormat::new(chroma, 3, 1);
            let filter = YuvpFilter::open(fmt_in.clone(), fmt_out.clone()).unwrap();

            let mut src = Picture::allocate(fmt_in).unwrap();
            src.planes[0].pixels = vec![0, 1, 2];

            let mut dst = Picture::allocate(fmt_out).unwrap();
            filter.convert(&src, &mut dst).unwrap();

            let (r, g, b, a) = get_packed_rgb_indexes(chroma).unwrap();
            let px = &dst.planes[0].pixels;
            // Pixel 0: fully transparent -> [0, 0, 0, 0]
            assert_eq!(&px[0..4], &[0, 0, 0, 0]);
            // Pixel 1: opaque white
            assert_eq!((px[4 + r], px[4 + g], px[4 + b], px[4 + a]), (255, 255, 255, 255));
            // Pixel 2: semi-transparent colored pixel
            assert_eq!(
                (px[8 + r], px[8 + g], px[8 + b], px[8 + a]),
                (expected_rgb2.0, expected_rgb2.1, expected_rgb2.2, 180)
            );
        }
    }
}
