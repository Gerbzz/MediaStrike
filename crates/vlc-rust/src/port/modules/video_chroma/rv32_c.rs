//! Pure-Rust port of `videolan/vlc` `modules/video_chroma/rv32.c`.
//!
//! Conversion plugin from 24-bit BGR (`VLC_CODEC_BGR24` / `"BGR3"`) to 32-bit
//! RGBA (`VLC_CODEC_RGBA` / `"RGBA"`).
//!
//! Upstream copyright and license provenance:
//! - Copyright (C) 2005 VLC authors and VideoLAN
//! - Author: Cyril Deguet <asmax@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::*;

/// Module description string matching `set_description( N_("RV32 conversion filter") )`.
pub const MODULE_DESCRIPTION: &str = "RV32 conversion filter";

/// Video converter module callback priority (`set_callback_video_converter( OpenFilter, 1 )`).
pub const CONVERTER_PRIORITY: i32 = 1;

/// Chroma probe submodule capability priority (`set_capability("chroma probe", 100)`).
pub const CHROMA_PROBE_PRIORITY: i32 = 100;

/// Chroma conversion probe cost factor registered by `ProbeChroma`.
pub const CHROMA_PROBE_COST_FACTOR: f32 = 1.0;

/// 24-bit BGR chroma FourCC (`VLC_CODEC_BGR24` = `VLC_FOURCC('B','G','R','3')`).
pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"BGR3");

/// 32-bit RGBA chroma FourCC (`VLC_CODEC_RGBA` = `VLC_FOURCC('R','G','B','A')`).
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");

/// Opaque alpha byte written to every converted RGBA pixel.
pub const ALPHA_OPAQUE: u8 = 0xff;

/// Chroma conversion entry (`struct vlc_chroma_conv_entry`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcChromaConvEntry {
    /// Cost factor (`1.0` for CPU conversions).
    pub cost_factor: f32,
    /// Input chroma FourCC.
    pub in_chroma: VlcFourcc,
    /// Output chroma FourCC.
    pub out_chroma: VlcFourcc,
}

/// Appends one (or two if `twoway`) chroma conversion entries (`vlc_chroma_conv_add`).
pub fn vlc_chroma_conv_add(
    vec: &mut Vec<VlcChromaConvEntry>,
    cost_factor: f32,
    in_chroma: VlcFourcc,
    out_chroma: VlcFourcc,
    twoway: bool,
) {
    vec.push(VlcChromaConvEntry {
        cost_factor,
        in_chroma,
        out_chroma,
    });
    if twoway {
        vec.push(VlcChromaConvEntry {
            cost_factor,
            in_chroma: out_chroma,
            out_chroma: in_chroma,
        });
    }
}

/// Registers supported chroma conversions (`ProbeChroma`).
pub fn probe_chroma(vec: &mut Vec<VlcChromaConvEntry>) {
    vlc_chroma_conv_add(
        vec,
        CHROMA_PROBE_COST_FACTOR,
        VLC_CODEC_BGR24,
        VLC_CODEC_RGBA,
        false,
    );
}

/// Video picture orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VideoOrientation {
    /// Top line represents top, left column left (`ORIENT_NORMAL`).
    #[default]
    TopLeft = 0,
    /// Flipped horizontally (`ORIENT_HFLIPPED`).
    TopRight = 1,
    /// Flipped vertically (`ORIENT_VFLIPPED`).
    BottomLeft = 2,
    /// Rotated 180 degrees (`ORIENT_ROTATED_180`).
    BottomRight = 3,
    /// Transposed (`ORIENT_TRANSPOSED`).
    LeftTop = 4,
    /// Rotated 90 degrees anti-clockwise (`ORIENT_ROTATED_270`).
    LeftBottom = 5,
    /// Rotated 90 degrees clockwise (`ORIENT_ROTATED_90`).
    RightTop = 6,
    /// Anti-transposed (`ORIENT_ANTI_TRANSPOSED`).
    RightBottom = 7,
}

/// Video elementary stream format subset used by `rv32` (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub orientation: VideoOrientation,
}

impl VideoFormat {
    /// Creates a `VideoFormat` with [`VideoOrientation::TopLeft`].
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            orientation: VideoOrientation::TopLeft,
        }
    }

    /// Creates a `VideoFormat` with an explicit orientation.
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
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
    pub visible_pitch: usize,
}

impl Plane {
    /// Allocates a zeroed plane with `lines` rows of stride `pitch`.
    pub fn new(pitch: usize, visible_pitch: usize, lines: usize) -> VlcResult<Self> {
        if visible_pitch > pitch {
            return Err(VlcError::InvalidArg(format!(
                "visible_pitch ({visible_pitch}) exceeds pitch ({pitch})"
            )));
        }
        let total = pitch
            .checked_mul(lines)
            .ok_or_else(|| VlcError::InvalidArg("plane size overflow".into()))?;
        Ok(Self {
            pixels: vec![0u8; total],
            lines,
            pitch,
            visible_pitch,
        })
    }

    /// Wraps an existing pixel buffer as a plane after validating its geometry.
    pub fn from_pixels(
        pixels: Vec<u8>,
        pitch: usize,
        visible_pitch: usize,
        lines: usize,
    ) -> VlcResult<Self> {
        if visible_pitch > pitch {
            return Err(VlcError::InvalidArg(format!(
                "visible_pitch ({visible_pitch}) exceeds pitch ({pitch})"
            )));
        }
        let required = pitch
            .checked_mul(lines)
            .ok_or_else(|| VlcError::InvalidArg("plane size overflow".into()))?;
        if pixels.len() < required {
            return Err(VlcError::InvalidArg(format!(
                "plane buffer too small: {} bytes < {required} bytes",
                pixels.len()
            )));
        }
        Ok(Self {
            pixels,
            lines,
            pitch,
            visible_pitch,
        })
    }
}

/// Picture timing and display properties copied by `picture_CopyProperties`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PictureProperties {
    pub date: VlcTick,
    pub force: bool,
    pub progressive: bool,
    pub top_field_first: bool,
    pub nb_fields: u32,
}

impl Default for PictureProperties {
    fn default() -> Self {
        Self {
            date: VLC_TICK_INVALID,
            force: false,
            progressive: false,
            top_field_first: false,
            nb_fields: 2,
        }
    }
}

/// Video picture buffer (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub properties: PictureProperties,
}

impl Picture {
    /// Creates a `Picture` from a format and pre-built planes.
    pub fn new(format: VideoFormat, planes: Vec<Plane>) -> Self {
        Self {
            format,
            planes,
            properties: PictureProperties::default(),
        }
    }

    /// Allocates a zeroed packed picture for `BGR24` or `RGBA`.
    pub fn allocate(format: VideoFormat) -> VlcResult<Self> {
        let bytes_per_pixel = if format.chroma == VLC_CODEC_BGR24 {
            3usize
        } else if format.chroma == VLC_CODEC_RGBA {
            4usize
        } else {
            return Err(VlcError::Unsupported(format!(
                "unsupported chroma {} for rv32 Picture::allocate",
                format.chroma
            )));
        };

        let width = format.width as usize;
        let lines = format.height as usize;
        let pitch = width
            .checked_mul(bytes_per_pixel)
            .ok_or_else(|| VlcError::InvalidArg("row stride overflow".into()))?;
        let plane = Plane::new(pitch, pitch, lines)?;
        Ok(Self::new(format, vec![plane]))
    }

    /// Copies picture properties (`picture_CopyProperties`).
    pub fn copy_properties_from(&mut self, src: &Self) {
        self.properties = src.properties;
    }
}

/// RV32 chroma conversion filter (`OpenFilter` / `Filter` in `rv32.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Rv32Filter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
}

impl Rv32Filter {
    /// Probes and opens the RV24 (`BGR24`) -> RV32 (`RGBA`) conversion filter (`OpenFilter`).
    pub fn open(fmt_in: VideoFormat, fmt_out: VideoFormat) -> VlcResult<Self> {
        // XXX Only support RV24 -> RV32 conversion
        if fmt_in.chroma != VLC_CODEC_BGR24 || fmt_out.chroma != VLC_CODEC_RGBA {
            return Err(VlcError::Generic(
                "only BGR24 to RGBA conversion is supported".into(),
            ));
        }

        if fmt_in.width != fmt_out.width
            || fmt_in.height != fmt_out.height
            || fmt_in.orientation != fmt_out.orientation
        {
            return Err(VlcError::Generic(
                "input and output video dimensions or orientation do not match".into(),
            ));
        }

        Ok(Self { fmt_in, fmt_out })
    }

    /// Converts an input `BGR24` picture into a newly allocated `RGBA` picture (`Filter`).
    pub fn filter(&self, src: &Picture) -> VlcResult<Picture> {
        let mut dst = Picture::allocate(self.fmt_out)?;
        self.filter_into(src, &mut dst)?;
        Ok(dst)
    }

    /// Converts an input `BGR24` picture into a caller-provided `RGBA` picture.
    pub fn filter_into(&self, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
        if src.format.chroma != self.fmt_in.chroma
            || dst.format.chroma != self.fmt_out.chroma
            || src.format.width != self.fmt_in.width
            || src.format.height != self.fmt_in.height
            || dst.format.width != self.fmt_out.width
            || dst.format.height != self.fmt_out.height
            || src.format.orientation != self.fmt_in.orientation
            || dst.format.orientation != self.fmt_out.orientation
        {
            return Err(VlcError::InvalidArg(
                "picture format does not match filter configuration".into(),
            ));
        }

        if src.planes.len() < dst.planes.len() {
            return Err(VlcError::InvalidArg(format!(
                "source plane count ({}) is smaller than destination plane count ({})",
                src.planes.len(),
                dst.planes.len()
            )));
        }

        let width = self.fmt_out.width as usize;
        let src_row_bytes = width
            .checked_mul(3)
            .ok_or_else(|| VlcError::InvalidArg("source row width overflow".into()))?;
        let dst_row_bytes = width
            .checked_mul(4)
            .ok_or_else(|| VlcError::InvalidArg("destination row width overflow".into()))?;

        for (src_plane, dst_plane) in src.planes.iter().zip(dst.planes.iter_mut()) {
            if src_plane.lines < dst_plane.lines {
                return Err(VlcError::InvalidArg(format!(
                    "source lines ({}) < destination lines ({})",
                    src_plane.lines, dst_plane.lines
                )));
            }
            if src_plane.pitch < src_row_bytes {
                return Err(VlcError::InvalidArg(format!(
                    "source pitch ({}) < required row bytes ({src_row_bytes})",
                    src_plane.pitch
                )));
            }
            if dst_plane.pitch < dst_row_bytes {
                return Err(VlcError::InvalidArg(format!(
                    "destination pitch ({}) < required row bytes ({dst_row_bytes})",
                    dst_plane.pitch
                )));
            }

            let required_src = dst_plane
                .lines
                .checked_mul(src_plane.pitch)
                .ok_or_else(|| VlcError::InvalidArg("source plane size overflow".into()))?;
            let required_dst = dst_plane
                .lines
                .checked_mul(dst_plane.pitch)
                .ok_or_else(|| VlcError::InvalidArg("destination plane size overflow".into()))?;
            if src_plane.pixels.len() < required_src || dst_plane.pixels.len() < required_dst {
                return Err(VlcError::InvalidArg(
                    "plane pixel buffer smaller than pitch * lines".into(),
                ));
            }

            for line in 0..dst_plane.lines {
                let src_start = line * src_plane.pitch;
                let dst_start = line * dst_plane.pitch;
                let src_row = &src_plane.pixels[src_start..src_start + src_row_bytes];
                let dst_row = &mut dst_plane.pixels[dst_start..dst_start + dst_row_bytes];

                for (bgr, rgba) in src_row.chunks_exact(3).zip(dst_row.chunks_exact_mut(4)) {
                    rgba[0] = bgr[2];
                    rgba[1] = bgr[1];
                    rgba[2] = bgr[0];
                    rgba[3] = ALPHA_OPAQUE;
                }
            }
        }

        dst.copy_properties_from(src);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_chroma_registers_bgr24_to_rgba_only() {
        let mut entries = Vec::new();
        probe_chroma(&mut entries);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].cost_factor, 1.0);
        assert_eq!(entries[0].in_chroma, VLC_CODEC_BGR24);
        assert_eq!(entries[0].out_chroma, VLC_CODEC_RGBA);
    }

    #[test]
    fn open_filter_validates_chromas_dimensions_and_orientation() {
        let in_fmt = VideoFormat::new(VLC_CODEC_BGR24, 4, 2);
        let out_fmt = VideoFormat::new(VLC_CODEC_RGBA, 4, 2);
        assert!(Rv32Filter::open(in_fmt, out_fmt).is_ok());

        let bad_chroma = VideoFormat::new(VLC_CODEC_RGBA, 4, 2);
        assert!(Rv32Filter::open(bad_chroma, out_fmt).is_err());

        let bad_size = VideoFormat::new(VLC_CODEC_RGBA, 8, 2);
        assert!(Rv32Filter::open(in_fmt, bad_size).is_err());

        let bad_orient = VideoFormat::with_orientation(
            VLC_CODEC_RGBA,
            4,
            2,
            VideoOrientation::BottomRight,
        );
        assert!(Rv32Filter::open(in_fmt, bad_orient).is_err());
    }

    #[test]
    fn filter_converts_bgr24_to_rgba_with_padding_and_properties() {
        let in_fmt = VideoFormat::new(VLC_CODEC_BGR24, 2, 2);
        let out_fmt = VideoFormat::new(VLC_CODEC_RGBA, 2, 2);
        let filter = Rv32Filter::open(in_fmt, out_fmt).unwrap();

        // 2x2 BGR24 with pitch 8 (2 padding bytes per line).
        let src_pixels = vec![
            0x10, 0x20, 0x30, 0x40, 0x50, 0x60, 0xaa, 0xaa, // row 0
            0x01, 0x02, 0x03, 0xfe, 0xdc, 0xba, 0xbb, 0xbb, // row 1
        ];
        let src_plane = Plane::from_pixels(src_pixels, 8, 6, 2).unwrap();
        let mut src = Picture::new(in_fmt, vec![src_plane]);
        src.properties = PictureProperties {
            date: vlc_tick_from_ms(42),
            force: true,
            progressive: true,
            top_field_first: false,
            nb_fields: 2,
        };

        // Destination RGBA with pitch 12 (4 padding bytes per line).
        let dst_plane = Plane::new(12, 8, 2).unwrap();
        let mut dst = Picture::new(out_fmt, vec![dst_plane]);
        filter.filter_into(&src, &mut dst).unwrap();

        assert_eq!(
            &dst.planes[0].pixels[0..8],
            &[0x30, 0x20, 0x10, 0xff, 0x60, 0x50, 0x40, 0xff]
        );
        assert_eq!(
            &dst.planes[0].pixels[12..20],
            &[0x03, 0x02, 0x01, 0xff, 0xba, 0xdc, 0xfe, 0xff]
        );
        assert_eq!(dst.properties, src.properties);

        // Also verify allocating path (`filter`).
        let allocated_dst = filter.filter(&src).unwrap();
        assert_eq!(
            allocated_dst.planes[0].pixels,
            vec![
                0x30, 0x20, 0x10, 0xff, 0x60, 0x50, 0x40, 0xff, // row 0
                0x03, 0x02, 0x01, 0xff, 0xba, 0xdc, 0xfe, 0xff, // row 1
            ]
        );
        assert_eq!(allocated_dst.properties, src.properties);
    }
}
