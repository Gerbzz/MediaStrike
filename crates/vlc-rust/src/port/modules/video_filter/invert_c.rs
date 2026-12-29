//! Pure-Rust port of `videolan/vlc` `modules/video_filter/invert.c`.
//!
//! Upstream provenance:
//! - File: `modules/video_filter/invert.c`
//! - Copyright (C) 2000-2006 VLC authors and VideoLAN
//! - Author: Samuel Hocevar `<sam@zoy.org>`
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Performs bitwise color/component inversion on planar and byte-aligned
//! packed video frames while preserving the alpha plane for `YUVA` pictures
//! and rejecting palettized, packed-alpha, or non-byte-packed bit-depth chromas.

use crate::prelude::*;

/// Module descriptor metadata mirroring `vlc_module_begin () ... vlc_module_end ()`.
pub const MODULE_DESCRIPTION: &str = "Invert video filter";
pub const MODULE_SHORTNAME: &str = "Color inversion";
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_VIDEO_VFILTER";
pub const MODULE_SHORTCUT: &str = "invert";

/// Plane indices matching `vlc_picture.h`.
pub const Y_PLANE: usize = 0;
pub const U_PLANE: usize = 1;
pub const V_PLANE: usize = 2;
pub const A_PLANE: usize = 3;

/// Chroma fourcc constants referenced by `invert.c`.
pub const VLC_CODEC_YUVP: VlcFourcc = VlcFourcc::from_bytes(*b"YUVP");
pub const VLC_CODEC_RGBP: VlcFourcc = VlcFourcc::from_bytes(*b"RGBP");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");

/// Additional common chromas for standalone chroma-description lookup.
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_I420_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I0FL");
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_NV21: VlcFourcc = VlcFourcc::from_bytes(*b"NV21");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"BGR3");
pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_GREY: VlcFourcc = VlcFourcc::from_bytes(*b"GREY");

/// Static module descriptor for the `invert` video filter.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct InvertModuleDescriptor {
    pub description: &'static str,
    pub shortname: &'static str,
    pub subcategory: &'static str,
    pub shortcut: &'static str,
}

pub const INVERT_MODULE: InvertModuleDescriptor = InvertModuleDescriptor {
    description: MODULE_DESCRIPTION,
    shortname: MODULE_SHORTNAME,
    subcategory: MODULE_SUBCATEGORY,
    shortcut: MODULE_SHORTCUT,
};

/// Chroma layout metadata mirroring `vlc_chroma_description_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaDescription {
    pub fcc: VlcFourcc,
    pub plane_count: u32,
    /// Number of bytes per pixel for a plane.
    pub pixel_size: u32,
    /// Number of bits actually used per pixel for a plane.
    pub pixel_bits: u32,
}

impl ChromaDescription {
    pub const fn new(fcc: VlcFourcc, plane_count: u32, pixel_size: u32, pixel_bits: u32) -> Self {
        Self {
            fcc,
            plane_count,
            pixel_size,
            pixel_bits,
        }
    }
}

/// Built-in chroma description lookup mirroring `vlc_fourcc_GetChromaDescription`
/// for common formats used with `invert`.
pub const fn get_chroma_description(fourcc: VlcFourcc) -> Option<ChromaDescription> {
    match fourcc.0 {
        x if x == VLC_CODEC_I420.0
            || x == VLC_CODEC_YV12.0
            || x == VLC_CODEC_I422.0
            || x == VLC_CODEC_I444.0 =>
        {
            Some(ChromaDescription::new(fourcc, 3, 1, 8))
        }
        x if x == VLC_CODEC_YUVA.0 => Some(ChromaDescription::new(fourcc, 4, 1, 8)),
        x if x == VLC_CODEC_NV12.0 || x == VLC_CODEC_NV21.0 => {
            Some(ChromaDescription::new(fourcc, 2, 1, 8))
        }
        x if x == VLC_CODEC_YUYV.0 || x == VLC_CODEC_UYVY.0 => {
            Some(ChromaDescription::new(fourcc, 1, 2, 16))
        }
        x if x == VLC_CODEC_RGB24.0 || x == VLC_CODEC_BGR24.0 => {
            Some(ChromaDescription::new(fourcc, 1, 3, 24))
        }
        x if x == VLC_CODEC_XRGB.0 => Some(ChromaDescription::new(fourcc, 1, 4, 24)),
        x if x == VLC_CODEC_RGBA.0
            || x == VLC_CODEC_ARGB.0
            || x == VLC_CODEC_BGRA.0
            || x == VLC_CODEC_ABGR.0 =>
        {
            Some(ChromaDescription::new(fourcc, 1, 4, 32))
        }
        x if x == VLC_CODEC_GREY.0
            || x == VLC_CODEC_YUVP.0
            || x == VLC_CODEC_RGBP.0 =>
        {
            Some(ChromaDescription::new(fourcc, 1, 1, 8))
        }
        x if x == VLC_CODEC_I420_10L.0 => Some(ChromaDescription::new(fourcc, 3, 2, 10)),
        x if x == VLC_CODEC_I420_16L.0 => Some(ChromaDescription::new(fourcc, 3, 2, 16)),
        _ => None,
    }
}

/// Returns `true` if `fourcc` is explicitly rejected by `invert.c`'s `Create()`.
pub const fn is_rejected_invert_chroma(fourcc: VlcFourcc) -> bool {
    fourcc.0 == VLC_CODEC_YUVP.0
        || fourcc.0 == VLC_CODEC_RGBP.0
        || fourcc.0 == VLC_CODEC_RGBA.0
        || fourcc.0 == VLC_CODEC_ARGB.0
        || fourcc.0 == VLC_CODEC_BGRA.0
        || fourcc.0 == VLC_CODEC_ABGR.0
}

/// Description of a planar graphic field (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    /// Number of lines, including margins (`i_lines`).
    pub lines: usize,
    /// Number of bytes in a line, including margins (`i_pitch`).
    pub pitch: usize,
    /// Size of a macropixel, defaults to 1 (`i_pixel_pitch`).
    pub pixel_pitch: usize,
    /// Number of visible lines (`i_visible_lines`).
    pub visible_lines: usize,
    /// Number of visible bytes per line (`i_visible_pitch`).
    pub visible_pitch: usize,
}

impl Plane {
    /// Creates a zero-initialized plane with the given dimensions.
    pub fn new(lines: usize, pitch: usize, visible_lines: usize, visible_pitch: usize) -> VlcResult<Self> {
        let len = lines
            .checked_mul(pitch)
            .ok_or_else(|| VlcError::InvalidArg("plane buffer size overflow".into()))?;
        let plane = Self {
            pixels: vec![0u8; len],
            lines,
            pitch,
            pixel_pitch: 1,
            visible_lines,
            visible_pitch,
        };
        plane.validate()?;
        Ok(plane)
    }

    /// Creates a plane wrapping an existing pixel buffer.
    pub fn from_pixels(
        pixels: Vec<u8>,
        lines: usize,
        pitch: usize,
        visible_lines: usize,
        visible_pitch: usize,
    ) -> VlcResult<Self> {
        let plane = Self {
            pixels,
            lines,
            pitch,
            pixel_pitch: 1,
            visible_lines,
            visible_pitch,
        };
        plane.validate()?;
        Ok(plane)
    }

    /// Validates that visible bounds and buffer length are consistent.
    pub fn validate(&self) -> VlcResult<()> {
        if self.visible_lines > self.lines {
            return Err(VlcError::InvalidArg(
                "visible_lines exceeds total plane lines".into(),
            ));
        }
        if self.visible_pitch > self.pitch {
            return Err(VlcError::InvalidArg(
                "visible_pitch exceeds plane pitch".into(),
            ));
        }
        let required = self
            .lines
            .checked_mul(self.pitch)
            .ok_or_else(|| VlcError::InvalidArg("plane buffer size overflow".into()))?;
        if self.pixels.len() < required {
            return Err(VlcError::InvalidArg(
                "plane pixel buffer smaller than lines * pitch".into(),
            ));
        }
        Ok(())
    }
}

/// Video picture (`picture_t`) representation used by the invert filter.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub chroma: VlcFourcc,
    pub planes: Vec<Plane>,
    pub date: VlcTick,
}

impl Picture {
    pub fn new(chroma: VlcFourcc, planes: Vec<Plane>) -> Self {
        Self {
            chroma,
            planes,
            date: VLC_TICK_INVALID,
        }
    }
}

/// Stateful video filter instance created by `Create(filter_t *)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct InvertFilter {
    chroma: VlcFourcc,
    chroma_desc: ChromaDescription,
}

impl InvertFilter {
    /// Port of `Create(filter_t *p_filter)`.
    ///
    /// Rejects palettized (`YUVP`, `RGBP`) and packed RGBA-family formats
    /// (`RGBA`, `ARGB`, `BGRA`, `ABGR`), as well as formats whose chroma
    /// description has `plane_count == 0` or `pixel_size * 8 != pixel_bits`.
    pub fn create(chroma: VlcFourcc, chroma_desc: Option<ChromaDescription>) -> VlcResult<Self> {
        if is_rejected_invert_chroma(chroma) {
            return Err(VlcError::Generic(format!(
                "chroma {chroma} is not supported by invert filter"
            )));
        }

        let desc = chroma_desc
            .or_else(|| get_chroma_description(chroma))
            .ok_or_else(|| {
                VlcError::Unsupported(format!("unknown chroma description for {chroma}"))
            })?;

        if desc.plane_count == 0 || desc.pixel_size.saturating_mul(8) != desc.pixel_bits {
            return Err(VlcError::Generic(format!(
                "chroma {chroma} is not byte-packed (plane_count={}, pixel_size={}, pixel_bits={})",
                desc.plane_count, desc.pixel_size, desc.pixel_bits
            )));
        }

        Ok(Self {
            chroma,
            chroma_desc: desc,
        })
    }

    /// Convenience constructor using the built-in chroma table.
    pub fn create_from_chroma(chroma: VlcFourcc) -> VlcResult<Self> {
        Self::create(chroma, None)
    }

    pub const fn chroma(&self) -> VlcFourcc {
        self.chroma
    }

    pub const fn chroma_description(&self) -> ChromaDescription {
        self.chroma_desc
    }

    /// Port of `Filter(filter_t *p_filter, picture_t *p_pic, picture_t *p_outpic)`.
    ///
    /// For `VLC_CODEC_YUVA`, the alpha plane (`A_PLANE`) is copied unchanged and
    /// only the preceding `Y`, `U`, `V` planes are bitwise-inverted.
    pub fn filter(&self, pic: &Picture, out_pic: &mut Picture) -> VlcResult<()> {
        if pic.chroma != self.chroma || out_pic.chroma != self.chroma {
            return Err(VlcError::InvalidArg(format!(
                "picture chroma mismatch (expected {}, got in={} out={})",
                self.chroma, pic.chroma, out_pic.chroma
            )));
        }

        let planes_to_invert = if pic.chroma == VLC_CODEC_YUVA {
            if pic.planes.len() <= A_PLANE || out_pic.planes.len() <= A_PLANE {
                return Err(VlcError::InvalidArg(
                    "YUVA picture must contain at least 4 planes (Y, U, V, A)".into(),
                ));
            }
            copy_plane(&pic.planes[A_PLANE], &mut out_pic.planes[A_PLANE])?;
            pic.planes.len() - 1
        } else {
            pic.planes.len()
        };

        if out_pic.planes.len() < planes_to_invert {
            return Err(VlcError::InvalidArg(
                "output picture has fewer planes than input picture".into(),
            ));
        }

        for plane_idx in 0..planes_to_invert {
            invert_plane(&pic.planes[plane_idx], &mut out_pic.planes[plane_idx])?;
        }

        Ok(())
    }
}

/// Copies the full alpha plane buffer (`i_pitch * i_lines`) without inversion.
fn copy_plane(src: &Plane, dst: &mut Plane) -> VlcResult<()> {
    src.validate()?;
    dst.validate()?;
    let copy_bytes = src
        .pitch
        .checked_mul(src.lines)
        .ok_or_else(|| VlcError::InvalidArg("alpha plane size overflow".into()))?;
    if dst.pixels.len() < copy_bytes {
        return Err(VlcError::InvalidArg(
            "destination alpha plane is smaller than source alpha plane".into(),
        ));
    }
    dst.pixels[..copy_bytes].copy_from_slice(&src.pixels[..copy_bytes]);
    Ok(())
}

/// Bitwise-inverts all visible bytes of `src` into `dst`, leaving padding margins intact.
pub fn invert_plane(src: &Plane, dst: &mut Plane) -> VlcResult<()> {
    src.validate()?;
    dst.validate()?;
    if dst.visible_lines < src.visible_lines || dst.visible_pitch < src.visible_pitch {
        return Err(VlcError::InvalidArg(
            "destination plane visible region is smaller than source".into(),
        ));
    }

    for line in 0..src.visible_lines {
        let src_start = line * src.pitch;
        let dst_start = line * dst.pitch;
        let src_slice = &src.pixels[src_start..src_start + src.visible_pitch];
        let dst_slice = &mut dst.pixels[dst_start..dst_start + src.visible_pitch];
        invert_line(src_slice, dst_slice);
    }

    Ok(())
}

/// Inverts a single visible scanline in 64-byte (`8 * u64`) chunks followed by byte tail.
#[inline]
fn invert_line(src: &[u8], dst: &mut [u8]) {
    let mut src_chunks = src.chunks_exact(64);
    let mut dst_chunks = dst.chunks_exact_mut(64);

    for (s_blk, d_blk) in src_chunks.by_ref().zip(dst_chunks.by_ref()) {
        for word_idx in 0..8 {
            let offset = word_idx * 8;
            let val = u64::from_ne_bytes([
                s_blk[offset],
                s_blk[offset + 1],
                s_blk[offset + 2],
                s_blk[offset + 3],
                s_blk[offset + 4],
                s_blk[offset + 5],
                s_blk[offset + 6],
                s_blk[offset + 7],
            ]);
            let inv = (!val).to_ne_bytes();
            d_blk[offset..offset + 8].copy_from_slice(&inv);
        }
    }

    for (s_byte, d_byte) in src_chunks
        .remainder()
        .iter()
        .zip(dst_chunks.into_remainder().iter_mut())
    {
        *d_byte = !*s_byte;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_rejects_palettized_packed_alpha_and_non_byte_packed_chromas() {
        for rejected in [
            VLC_CODEC_YUVP,
            VLC_CODEC_RGBP,
            VLC_CODEC_RGBA,
            VLC_CODEC_ARGB,
            VLC_CODEC_BGRA,
            VLC_CODEC_ABGR,
        ] {
            assert!(
                InvertFilter::create_from_chroma(rejected).is_err(),
                "expected {rejected} to be rejected"
            );
        }

        // pixel_size * 8 != pixel_bits: 10-bit planar and XRGB (4 bytes, 24 bits)
        assert!(InvertFilter::create_from_chroma(VLC_CODEC_I420_10L).is_err());
        assert!(InvertFilter::create_from_chroma(VLC_CODEC_XRGB).is_err());

        // Zero-plane chroma description is rejected
        let zero_plane = ChromaDescription::new(VLC_CODEC_GREY, 0, 1, 8);
        assert!(InvertFilter::create(VLC_CODEC_GREY, Some(zero_plane)).is_err());

        // Valid planar and packed byte-aligned formats succeed
        assert!(InvertFilter::create_from_chroma(VLC_CODEC_I420).is_ok());
        assert!(InvertFilter::create_from_chroma(VLC_CODEC_YUVA).is_ok());
        assert!(InvertFilter::create_from_chroma(VLC_CODEC_RGB24).is_ok());
    }

    #[test]
    fn filter_inverts_64_byte_blocks_and_tail_preserving_margins() {
        let filter = InvertFilter::create_from_chroma(VLC_CODEC_GREY).expect("GREY supported");

        // 75 visible bytes (1x64-byte chunk + 11-byte tail), pitch 80, 2 visible lines + 1 margin line
        let visible_pitch = 75;
        let in_pitch = 80;
        let out_pitch = 84;
        let lines = 3;
        let visible_lines = 2;

        let mut in_pixels = vec![0xAAu8; lines * in_pitch];
        for row in 0..visible_lines {
            for col in 0..visible_pitch {
                in_pixels[row * in_pitch + col] = ((row * 37 + col) & 0xFF) as u8;
            }
        }
        let in_plane =
            Plane::from_pixels(in_pixels, lines, in_pitch, visible_lines, visible_pitch).unwrap();

        let out_plane =
            Plane::from_pixels(vec![0x5Au8; lines * out_pitch], lines, out_pitch, visible_lines, visible_pitch)
                .unwrap();

        let src = Picture::new(VLC_CODEC_GREY, vec![in_plane.clone()]);
        let mut dst = Picture::new(VLC_CODEC_GREY, vec![out_plane]);

        filter.filter(&src, &mut dst).expect("filter succeeds");

        let out_p = &dst.planes[0];
        for row in 0..visible_lines {
            for col in 0..visible_pitch {
                let expected = !in_plane.pixels[row * in_pitch + col];
                assert_eq!(out_p.pixels[row * out_pitch + col], expected);
            }
            // Horizontal margin remains untouched
            for col in visible_pitch..out_pitch {
                assert_eq!(out_p.pixels[row * out_pitch + col], 0x5Au8);
            }
        }
        // Bottom margin line remains untouched
        for col in 0..out_pitch {
            assert_eq!(out_p.pixels[2 * out_pitch + col], 0x5Au8);
        }
    }

    #[test]
    fn yuva_preserves_alpha_plane_and_inverts_yuv_planes() {
        let filter = InvertFilter::create_from_chroma(VLC_CODEC_YUVA).expect("YUVA supported");

        let make_plane = |fill: u8| {
            Plane::from_pixels(vec![fill; 16], 2, 8, 2, 8).unwrap()
        };

        let src = Picture::new(
            VLC_CODEC_YUVA,
            vec![
                make_plane(0x10), // Y
                make_plane(0x80), // U
                make_plane(0xC3), // V
                make_plane(0xFE), // A (must be copied verbatim)
            ],
        );
        let mut dst = Picture::new(
            VLC_CODEC_YUVA,
            vec![
                make_plane(0x00),
                make_plane(0x00),
                make_plane(0x00),
                make_plane(0x00),
            ],
        );

        filter.filter(&src, &mut dst).expect("YUVA filter succeeds");

        assert!(dst.planes[Y_PLANE].pixels.iter().all(|&b| b == !0x10u8));
        assert!(dst.planes[U_PLANE].pixels.iter().all(|&b| b == !0x80u8));
        assert!(dst.planes[V_PLANE].pixels.iter().all(|&b| b == !0xC3u8));
        assert!(dst.planes[A_PLANE].pixels.iter().all(|&b| b == 0xFEu8));
    }

    #[test]
    fn double_inversion_is_identity() {
        let filter = InvertFilter::create_from_chroma(VLC_CODEC_I420).expect("I420 supported");

        let y_in = Plane::from_pixels((0u8..128u8).collect(), 2, 64, 2, 64).unwrap();
        let u_in = Plane::from_pixels(vec![0x33u8; 32], 1, 32, 1, 32).unwrap();
        let v_in = Plane::from_pixels(vec![0x99u8; 32], 1, 32, 1, 32).unwrap();

        let original = Picture::new(VLC_CODEC_I420, vec![y_in, u_in, v_in]);
        let mut mid = Picture::new(
            VLC_CODEC_I420,
            vec![
                Plane::new(2, 64, 2, 64).unwrap(),
                Plane::new(1, 32, 1, 32).unwrap(),
                Plane::new(1, 32, 1, 32).unwrap(),
            ],
        );
        let mut roundtrip = mid.clone();

        filter.filter(&original, &mut mid).unwrap();
        filter.filter(&mid, &mut roundtrip).unwrap();

        assert_eq!(roundtrip.planes, original.planes);
    }
}
