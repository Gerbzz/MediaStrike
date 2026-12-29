//! Basic deinterlacing algorithms ported from `videolan/vlc`.
//!
//! Upstream source: `modules/video_filter/deinterlace/algo_basic.c`
//! (and matching declarations in `modules/video_filter/deinterlace/algo_basic.h`
//! and line-merge helpers from `modules/video_filter/deinterlace/merge.c`).
//!
//! Preserves upstream GNU Lesser General Public License v2.1-or-later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later provenance from VideoLAN / VLC
//! (Copyright (C) 2000-2011 VLC authors and VideoLAN; authors: Sam Hocevar,
//! Damien Lucas, Laurent Aimar).

use crate::prelude::{VlcError, VlcResult};

/// Field selector passed to field-doubling algorithms (`i_field` in VLC).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Field {
    /// Top field (`i_field == 0`).
    #[default]
    Top = 0,
    /// Bottom field (`i_field == 1`).
    Bottom = 1,
}

impl TryFrom<i32> for Field {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Top),
            1 => Ok(Self::Bottom),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid deinterlace field index: {value} (expected 0 or 1)"
            ))),
        }
    }
}

/// Bit-depth selection for the line-blending (`Merge`) callback.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MergePrecision {
    /// 8-bit per component (`Merge8BitGeneric`).
    #[default]
    Bit8,
    /// 16-bit per component (`Merge16BitGeneric`).
    Bit16,
}

/// Callback signature equivalent to VLC's `merge_cb` (`pf_merge`).
pub type MergeFn = fn(&mut [u8], &[u8], &[u8]);

/// Basic deinterlacer algorithm selector matching `algo_basic.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum BasicDeinterlaceAlgo {
    Discard,
    Bob,
    Linear,
    Mean,
    Blend,
}

/// Single image plane (`plane_t` subset needed by basic deinterlacers).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Plane {
    /// Raw pixel buffer for this plane.
    pub pixels: Vec<u8>,
    /// Byte stride between consecutive scanlines (`i_pitch`).
    pub pitch: usize,
    /// Number of visible scanlines in this plane (`i_visible_lines`).
    pub visible_lines: usize,
}

impl Plane {
    /// Allocates a zero-initialized plane with `pitch * visible_lines` bytes.
    pub fn new(pitch: usize, visible_lines: usize) -> VlcResult<Self> {
        let len = pitch.checked_mul(visible_lines).ok_or_else(|| {
            VlcError::InvalidArg("plane byte size overflows usize".to_string())
        })?;
        Ok(Self {
            pixels: vec![0; len],
            pitch,
            visible_lines,
        })
    }

    /// Wraps an existing pixel buffer, validating that it covers `pitch * visible_lines`.
    pub fn from_pixels(
        pixels: Vec<u8>,
        pitch: usize,
        visible_lines: usize,
    ) -> VlcResult<Self> {
        let required = pitch.checked_mul(visible_lines).ok_or_else(|| {
            VlcError::InvalidArg("plane byte size overflows usize".to_string())
        })?;
        if pixels.len() < required {
            return Err(VlcError::InvalidArg(format!(
                "plane buffer too small: {} < {required}",
                pixels.len()
            )));
        }
        Ok(Self {
            pixels,
            pitch,
            visible_lines,
        })
    }
}

/// Planar video picture (`picture_t` subset needed by basic deinterlacers).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Picture {
    /// Image planes (`p[0..i_planes]`).
    pub planes: Vec<Plane>,
}

impl Picture {
    /// Constructs a `Picture` from its constituent planes.
    pub fn new(planes: Vec<Plane>) -> Self {
        Self { planes }
    }

    /// Number of planes (`i_planes`).
    pub fn plane_count(&self) -> usize {
        self.planes.len()
    }
}

/// Minimal deinterlace filter state (`filter_t` / `filter_sys_t` subset for `Merge`).
#[derive(Debug, Copy, Clone)]
pub struct DeinterlaceFilter {
    /// Precision used by the default line-blending implementation.
    pub merge_precision: MergePrecision,
    /// Optional custom line-merge override mirroring `p_sys->pf_merge`.
    pub custom_merge: Option<MergeFn>,
}

impl Default for DeinterlaceFilter {
    fn default() -> Self {
        Self::new(MergePrecision::Bit8)
    }
}

impl DeinterlaceFilter {
    /// Creates a filter configured for the specified component precision.
    pub const fn new(merge_precision: MergePrecision) -> Self {
        Self {
            merge_precision,
            custom_merge: None,
        }
    }

    /// Creates a filter with an explicit custom line-merge callback.
    pub const fn with_merge_fn(merge_fn: MergeFn) -> Self {
        Self {
            merge_precision: MergePrecision::Bit8,
            custom_merge: Some(merge_fn),
        }
    }

    /// Merges two scanlines into `dest` using the configured `Merge` routine.
    pub fn merge(&self, dest: &mut [u8], s1: &[u8], s2: &[u8]) {
        if let Some(func) = self.custom_merge {
            func(dest, s1, s2);
            return;
        }
        match self.merge_precision {
            MergePrecision::Bit8 => merge_8bit_generic(dest, s1, s2),
            MergePrecision::Bit16 => merge_16bit_generic(dest, s1, s2),
        }
    }
}

/// Generic 8-bit rounded line average: `(A + B + 1) >> 1` (`Merge8BitGeneric`).
pub fn merge_8bit_generic(dest: &mut [u8], s1: &[u8], s2: &[u8]) {
    for ((d, &a), &b) in dest.iter_mut().zip(s1.iter()).zip(s2.iter()) {
        *d = ((u16::from(a) + u16::from(b) + 1) >> 1) as u8;
    }
}

/// Generic 16-bit rounded line average: `(A + B + 1) >> 1` (`Merge16BitGeneric`).
///
/// Matches C's `uint16_t` element-wise averaging over `len / 2` native-endian words.
pub fn merge_16bit_generic(dest: &mut [u8], s1: &[u8], s2: &[u8]) {
    for ((d, a), b) in dest
        .chunks_exact_mut(2)
        .zip(s1.chunks_exact(2))
        .zip(s2.chunks_exact(2))
    {
        let va = u16::from_ne_bytes([a[0], a[1]]);
        let vb = u16::from_ne_bytes([b[0], b[1]]);
        let avg = ((u32::from(va) + u32::from(vb) + 1) >> 1) as u16;
        d.copy_from_slice(&avg.to_ne_bytes());
    }
}

fn validate_picture_planes(out_pic: &Picture, in_pic: &Picture) -> VlcResult<()> {
    if out_pic.planes.len() != in_pic.planes.len() {
        return Err(VlcError::InvalidArg(format!(
            "plane count mismatch: out={} vs in={}",
            out_pic.planes.len(),
            in_pic.planes.len()
        )));
    }
    Ok(())
}

fn line_slice(plane: &Plane, line: usize, width: usize) -> VlcResult<&[u8]> {
    let start = line
        .checked_mul(plane.pitch)
        .ok_or_else(|| VlcError::InvalidArg("input line offset overflow".to_string()))?;
    let end = start
        .checked_add(width)
        .ok_or_else(|| VlcError::InvalidArg("input line end overflow".to_string()))?;
    plane.pixels.get(start..end).ok_or_else(|| {
        VlcError::InvalidArg(format!(
            "input plane read out of bounds: {start}..{end} (len={})",
            plane.pixels.len()
        ))
    })
}

fn line_slice_mut(plane: &mut Plane, line: usize, width: usize) -> VlcResult<&mut [u8]> {
    let start = line
        .checked_mul(plane.pitch)
        .ok_or_else(|| VlcError::InvalidArg("output line offset overflow".to_string()))?;
    let end = start
        .checked_add(width)
        .ok_or_else(|| VlcError::InvalidArg("output line end overflow".to_string()))?;
    let total = plane.pixels.len();
    plane.pixels.get_mut(start..end).ok_or_else(|| {
        VlcError::InvalidArg(format!(
            "output plane write out of bounds: {start}..{end} (len={total})"
        ))
    })
}

fn copy_line(
    out_plane: &mut Plane,
    out_line: usize,
    in_plane: &Plane,
    in_line: usize,
) -> VlcResult<()> {
    let width = in_plane.pitch;
    let src = line_slice(in_plane, in_line, width)?;
    let dst = line_slice_mut(out_plane, out_line, width)?;
    dst.copy_from_slice(src);
    Ok(())
}

fn merge_lines(
    filter: &DeinterlaceFilter,
    out_plane: &mut Plane,
    out_line: usize,
    in_plane: &Plane,
    in_line_a: usize,
    in_line_b: usize,
) -> VlcResult<()> {
    let width = in_plane.pitch;
    let s1 = line_slice(in_plane, in_line_a, width)?;
    let s2 = line_slice(in_plane, in_line_b, width)?;
    let dst = line_slice_mut(out_plane, out_line, width)?;
    filter.merge(dst, s1, s2);
    Ok(())
}

fn validate_plane_pitch(out_plane: &Plane, in_plane: &Plane) -> VlcResult<()> {
    if out_plane.pitch < in_plane.pitch {
        return Err(VlcError::InvalidArg(format!(
            "output pitch ({}) is smaller than input pitch ({})",
            out_plane.pitch, in_plane.pitch
        )));
    }
    Ok(())
}

/// `RenderDiscard`: only keep top or bottom field, discard the other.
///
/// Copies every second scanline (`0, 2, 4, ...`) from `in_pic` into `out_pic`.
pub fn render_discard(
    _filter: &DeinterlaceFilter,
    out_pic: &mut Picture,
    in_pic: &Picture,
) -> VlcResult<()> {
    validate_picture_planes(out_pic, in_pic)?;

    for (out_plane, in_plane) in out_pic.planes.iter_mut().zip(in_pic.planes.iter()) {
        validate_plane_pitch(out_plane, in_plane)?;
        let out_lines = out_plane.visible_lines;
        let mut in_line = 0usize;
        for out_line in 0..out_lines {
            copy_line(out_plane, out_line, in_plane, in_line)?;
            in_line += 2;
        }
    }
    Ok(())
}

/// `RenderBob`: renders a BOB picture by line-doubling the selected field.
///
/// `field == Field::Top` corresponds to `i_field == 0`, `Field::Bottom` to `i_field == 1`.
pub fn render_bob(
    _filter: &DeinterlaceFilter,
    out_pic: &mut Picture,
    in_pic: &Picture,
    _order: i32,
    field: Field,
) -> VlcResult<()> {
    validate_picture_planes(out_pic, in_pic)?;

    for (out_plane, in_plane) in out_pic.planes.iter_mut().zip(in_pic.planes.iter()) {
        validate_plane_pitch(out_plane, in_plane)?;
        let out_lines = out_plane.visible_lines;
        if out_lines == 0 {
            continue;
        }
        if out_lines < 2 {
            return Err(VlcError::InvalidArg(format!(
                "RenderBob requires at least 2 visible output lines, got {out_lines}"
            )));
        }

        let mut in_line = 0usize;
        let mut out_line = 0usize;

        // For BOTTOM field we need to add the first line.
        if field == Field::Bottom {
            copy_line(out_plane, out_line, in_plane, in_line)?;
            in_line += 1;
            out_line += 1;
        }

        let out_end = out_lines - 2;
        while out_line < out_end {
            copy_line(out_plane, out_line, in_plane, in_line)?;
            out_line += 1;
            copy_line(out_plane, out_line, in_plane, in_line)?;
            in_line += 2;
            out_line += 1;
        }

        copy_line(out_plane, out_line, in_plane, in_line)?;

        // For TOP field we need to add the last line.
        if field == Field::Top {
            in_line += 1;
            out_line += 1;
            copy_line(out_plane, out_line, in_plane, in_line)?;
        }
    }
    Ok(())
}

/// `RenderLinear`: BOB with linear interpolation between adjacent lines of the selected field.
pub fn render_linear(
    filter: &DeinterlaceFilter,
    out_pic: &mut Picture,
    in_pic: &Picture,
    _order: i32,
    field: Field,
) -> VlcResult<()> {
    validate_picture_planes(out_pic, in_pic)?;

    for (out_plane, in_plane) in out_pic.planes.iter_mut().zip(in_pic.planes.iter()) {
        validate_plane_pitch(out_plane, in_plane)?;
        let out_lines = out_plane.visible_lines;
        if out_lines == 0 {
            continue;
        }
        if out_lines < 2 {
            return Err(VlcError::InvalidArg(format!(
                "RenderLinear requires at least 2 visible output lines, got {out_lines}"
            )));
        }

        let mut in_line = 0usize;
        let mut out_line = 0usize;

        // For BOTTOM field we need to add the first line.
        if field == Field::Bottom {
            copy_line(out_plane, out_line, in_plane, in_line)?;
            in_line += 1;
            out_line += 1;
        }

        let out_end = out_lines - 2;
        while out_line < out_end {
            copy_line(out_plane, out_line, in_plane, in_line)?;
            out_line += 1;
            merge_lines(filter, out_plane, out_line, in_plane, in_line, in_line + 2)?;
            in_line += 2;
            out_line += 1;
        }

        copy_line(out_plane, out_line, in_plane, in_line)?;

        // For TOP field we need to add the last line.
        if field == Field::Top {
            in_line += 1;
            out_line += 1;
            copy_line(out_plane, out_line, in_plane, in_line)?;
        }
    }
    Ok(())
}

/// `RenderMean`: half-resolution blender averaging consecutive pairs `(2n, 2n + 1)`.
pub fn render_mean(
    filter: &DeinterlaceFilter,
    out_pic: &mut Picture,
    in_pic: &Picture,
) -> VlcResult<()> {
    validate_picture_planes(out_pic, in_pic)?;

    for (out_plane, in_plane) in out_pic.planes.iter_mut().zip(in_pic.planes.iter()) {
        validate_plane_pitch(out_plane, in_plane)?;
        let out_lines = out_plane.visible_lines;
        let mut in_line = 0usize;
        for out_line in 0..out_lines {
            merge_lines(filter, out_plane, out_line, in_plane, in_line, in_line + 1)?;
            in_line += 2;
        }
    }
    Ok(())
}

/// `RenderBlend`: full-resolution blender copying line 0 and averaging `(n - 1, n)` thereafter.
pub fn render_blend(
    filter: &DeinterlaceFilter,
    out_pic: &mut Picture,
    in_pic: &Picture,
) -> VlcResult<()> {
    validate_picture_planes(out_pic, in_pic)?;

    for (out_plane, in_plane) in out_pic.planes.iter_mut().zip(in_pic.planes.iter()) {
        validate_plane_pitch(out_plane, in_plane)?;
        let out_lines = out_plane.visible_lines;
        if out_lines == 0 {
            continue;
        }

        // First line: simple copy.
        copy_line(out_plane, 0, in_plane, 0)?;

        // Remaining lines: mean value of consecutive input lines.
        let mut in_line = 0usize;
        for out_line in 1..out_lines {
            merge_lines(filter, out_plane, out_line, in_plane, in_line, in_line + 1)?;
            in_line += 1;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_striped_pic(lines: &[&[u8]]) -> Picture {
        let pitch = lines.first().map_or(0, |r| r.len());
        let mut pixels = Vec::with_capacity(pitch * lines.len());
        for row in lines {
            pixels.extend_from_slice(row);
        }
        let plane = Plane::from_pixels(pixels, pitch, lines.len()).expect("valid test plane");
        Picture::new(vec![plane])
    }

    #[test]
    fn test_render_discard_keeps_even_lines() {
        let filter = DeinterlaceFilter::default();
        let in_pic = make_striped_pic(&[
            &[10, 11, 12],
            &[20, 21, 22],
            &[30, 31, 32],
            &[40, 41, 42],
        ]);
        let mut out_pic = Picture::new(vec![Plane::new(3, 2).unwrap()]);

        render_discard(&filter, &mut out_pic, &in_pic).unwrap();
        assert_eq!(out_pic.planes[0].pixels, vec![10, 11, 12, 30, 31, 32]);
    }

    #[test]
    fn test_render_bob_top_and_bottom_fields() {
        let filter = DeinterlaceFilter::default();
        let in_pic = make_striped_pic(&[
            &[0, 1],
            &[10, 11],
            &[20, 21],
            &[30, 31],
            &[40, 41],
            &[50, 51],
        ]);

        let mut top_out = Picture::new(vec![Plane::new(2, 6).unwrap()]);
        render_bob(&filter, &mut top_out, &in_pic, 0, Field::Top).unwrap();
        assert_eq!(
            top_out.planes[0].pixels,
            vec![0, 1, 0, 1, 20, 21, 20, 21, 40, 41, 50, 51]
        );

        let mut bot_out = Picture::new(vec![Plane::new(2, 6).unwrap()]);
        render_bob(&filter, &mut bot_out, &in_pic, 0, Field::Bottom).unwrap();
        assert_eq!(
            bot_out.planes[0].pixels,
            vec![0, 1, 10, 11, 10, 11, 30, 31, 30, 31, 50, 51]
        );
    }

    #[test]
    fn test_render_linear_top_and_bottom_8bit() {
        let filter = DeinterlaceFilter::new(MergePrecision::Bit8);
        let in_pic = make_striped_pic(&[
            &[0, 1],
            &[10, 11],
            &[20, 22],
            &[30, 32],
            &[40, 41],
            &[50, 51],
        ]);

        let mut top_out = Picture::new(vec![Plane::new(2, 6).unwrap()]);
        render_linear(&filter, &mut top_out, &in_pic, 0, Field::Top).unwrap();
        // Line 1: avg([0,1], [20,22]) = [10, (1+22+1)>>1 = 12]
        // Line 3: avg([20,22], [40,41]) = [30, (22+41+1)>>1 = 32]
        assert_eq!(
            top_out.planes[0].pixels,
            vec![0, 1, 10, 12, 20, 22, 30, 32, 40, 41, 50, 51]
        );

        let mut bot_out = Picture::new(vec![Plane::new(2, 6).unwrap()]);
        render_linear(&filter, &mut bot_out, &in_pic, 0, Field::Bottom).unwrap();
        // Line 2: avg([10,11], [30,32]) = [20, (11+32+1)>>1 = 22]
        // Line 4: avg([30,32], [50,51]) = [40, (32+51+1)>>1 = 42]
        assert_eq!(
            bot_out.planes[0].pixels,
            vec![0, 1, 10, 11, 20, 22, 30, 32, 40, 42, 50, 51]
        );
    }

    #[test]
    fn test_render_mean_and_blend_8bit_and_16bit() {
        let filter8 = DeinterlaceFilter::new(MergePrecision::Bit8);
        let in_pic = make_striped_pic(&[&[0, 10], &[2, 13], &[10, 20], &[20, 31]]);

        let mut mean_out = Picture::new(vec![Plane::new(2, 2).unwrap()]);
        render_mean(&filter8, &mut mean_out, &in_pic).unwrap();
        assert_eq!(mean_out.planes[0].pixels, vec![1, 12, 15, 26]);

        let mut blend_out = Picture::new(vec![Plane::new(2, 4).unwrap()]);
        render_blend(&filter8, &mut blend_out, &in_pic).unwrap();
        assert_eq!(
            blend_out.planes[0].pixels,
            vec![0, 10, 1, 12, 6, 17, 15, 26]
        );

        let filter16 = DeinterlaceFilter::new(MergePrecision::Bit16);
        let mut p16_in_bytes = Vec::new();
        p16_in_bytes.extend_from_slice(&1000u16.to_ne_bytes());
        p16_in_bytes.extend_from_slice(&2001u16.to_ne_bytes());
        let in16 = Picture::new(vec![Plane::from_pixels(p16_in_bytes, 2, 2).unwrap()]);
        let mut out16 = Picture::new(vec![Plane::new(2, 1).unwrap()]);
        render_mean(&filter16, &mut out16, &in16).unwrap();
        // (1000 + 2001 + 1) >> 1 = 1501
        assert_eq!(
            u16::from_ne_bytes([out16.planes[0].pixels[0], out16.planes[0].pixels[1]]),
            1501
        );
    }

    #[test]
    fn test_validation_errors() {
        let filter = DeinterlaceFilter::default();
        let in_pic = make_striped_pic(&[&[1, 2, 3], &[4, 5, 6]]);
        let mut small_pitch_out = Picture::new(vec![Plane::new(2, 1).unwrap()]);
        assert!(matches!(
            render_discard(&filter, &mut small_pitch_out, &in_pic),
            Err(VlcError::InvalidArg(_))
        ));

        let mut bad_planes_out = Picture::new(vec![]);
        assert!(matches!(
            render_blend(&filter, &mut bad_planes_out, &in_pic),
            Err(VlcError::InvalidArg(_))
        ));

        assert!(Field::try_from(2).is_err());
    }
}
