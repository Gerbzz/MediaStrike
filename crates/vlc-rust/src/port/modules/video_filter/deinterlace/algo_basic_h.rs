//! Pure-Rust port of `videolan/vlc`
//! [`modules/video_filter/deinterlace/algo_basic.h`](https://code.videolan.org/videolan/vlc/-/blob/master/modules/video_filter/deinterlace/algo_basic.h)
//! (with faithful line-copy and line-merge behavior from `algo_basic.c` and `merge.c`).
//!
//! Copyright (C) 2000-2011 VLC authors and VideoLAN
//!
//! Authors: Sam Hocevar <sam@zoy.org>
//!          Damien Lucas <nitrox@videolan.org> (Bob, Blend)
//!          Laurent Aimar <fenrir@videolan.org> (Bob, Blend)
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version.
//!
//! Basic deinterlace algorithms: Discard, Bob, Linear, Mean, and Blend.

use std::fmt;

use crate::prelude::*;

/// Top field selector (`i_field = 0`) for [`render_bob`] and [`render_linear`].
pub const FIELD_TOP: i32 = 0;

/// Bottom field selector (`i_field = 1`) for [`render_bob`] and [`render_linear`].
pub const FIELD_BOTTOM: i32 = 1;

/// Maximum number of picture planes supported by VLC (`VOUT_MAX_PLANES`).
pub const PICTURE_MAX_PLANES: usize = 5;

/// Field parity selector (`0 = top field`, `1 = bottom field`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum DeinterlaceField {
    /// Even-indexed scanlines (`0, 2, 4, ...`).
    #[default]
    Top = FIELD_TOP,
    /// Odd-indexed scanlines (`1, 3, 5, ...`).
    Bottom = FIELD_BOTTOM,
}

impl DeinterlaceField {
    /// Returns the raw VLC C `i_field` integer value (`0` or `1`).
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

impl TryFrom<i32> for DeinterlaceField {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            FIELD_TOP => Ok(Self::Top),
            FIELD_BOTTOM => Ok(Self::Bottom),
            other => Err(VlcError::InvalidArg(format!(
                "invalid deinterlace field index {other}: expected 0 (top) or 1 (bottom)"
            ))),
        }
    }
}

/// Sample precision used by line-merging operations (`Merge8BitGeneric` vs `Merge16BitGeneric`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MergeBitDepth {
    /// 8-bit per component (`Merge8BitGeneric`).
    #[default]
    Bits8,
    /// 16-bit little-endian per component (`Merge16BitGeneric`).
    Bits16,
}

/// Basic deinterlace algorithm variants declared by `algo_basic.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum BasicDeinterlaceAlgo {
    /// Keep only one field and discard the other (1x rate, half height).
    Discard,
    /// Framerate-doubling field duplication (2x rate, full height).
    Bob,
    /// Bob with vertical linear interpolation (2x rate, full height).
    Linear,
    /// Mean of top and bottom fields (1x rate, half height).
    Mean,
    /// Full-resolution vertical blend of consecutive lines (1x rate, full height).
    Blend,
}

impl BasicDeinterlaceAlgo {
    /// Returns the canonical VLC module option name for this algorithm.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Discard => "discard",
            Self::Bob => "bob",
            Self::Linear => "linear",
            Self::Mean => "mean",
            Self::Blend => "blend",
        }
    }

    /// Parses a VLC deinterlace mode name (case-insensitive).
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "discard" => Some(Self::Discard),
            "bob" => Some(Self::Bob),
            "linear" => Some(Self::Linear),
            "mean" => Some(Self::Mean),
            "blend" => Some(Self::Blend),
            _ => None,
        }
    }

    /// Returns `true` if this algorithm doubles the output frame rate (`Bob`, `Linear`).
    pub const fn doubles_framerate(self) -> bool {
        matches!(self, Self::Bob | Self::Linear)
    }

    /// Returns `true` if this algorithm halves the vertical resolution (`Discard`, `Mean`).
    pub const fn halves_vertical_resolution(self) -> bool {
        matches!(self, Self::Discard | Self::Mean)
    }
}

impl fmt::Display for BasicDeinterlaceAlgo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Pure-Rust representation of a single video plane (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    /// Raw pixel storage (`lines * pitch` bytes minimum).
    pub pixels: Vec<u8>,
    /// Number of bytes between the start of consecutive scanlines (`i_pitch`).
    pub pitch: usize,
    /// Number of visible bytes per scanline (`i_visible_pitch`).
    pub visible_pitch: usize,
    /// Total allocated scanlines (`i_lines`).
    pub lines: usize,
    /// Active visible scanlines (`i_visible_lines`).
    pub visible_lines: usize,
}

impl Plane {
    /// Allocates a zero-initialized [`Plane`] with the specified geometry.
    pub fn new(
        visible_pitch: usize,
        visible_lines: usize,
        pitch: usize,
        lines: usize,
    ) -> VlcResult<Self> {
        if pitch < visible_pitch {
            return Err(VlcError::InvalidArg(format!(
                "plane pitch ({pitch}) must be >= visible_pitch ({visible_pitch})"
            )));
        }
        if lines < visible_lines {
            return Err(VlcError::InvalidArg(format!(
                "plane lines ({lines}) must be >= visible_lines ({visible_lines})"
            )));
        }
        let len = pitch.checked_mul(lines).ok_or(VlcError::NoMem)?;
        Ok(Self {
            pixels: vec![0u8; len],
            pitch,
            visible_pitch,
            lines,
            visible_lines,
        })
    }

    /// Wraps an existing pixel buffer into a [`Plane`], validating bounds.
    pub fn from_pixels(
        pixels: Vec<u8>,
        pitch: usize,
        visible_pitch: usize,
        lines: usize,
        visible_lines: usize,
    ) -> VlcResult<Self> {
        let plane = Self {
            pixels,
            pitch,
            visible_pitch,
            lines,
            visible_lines,
        };
        plane.validate()?;
        Ok(plane)
    }

    /// Validates that the plane geometry fits safely within [`Self::pixels`].
    pub fn validate(&self) -> VlcResult<()> {
        if self.pitch < self.visible_pitch {
            return Err(VlcError::InvalidArg(format!(
                "plane pitch ({}) < visible_pitch ({})",
                self.pitch, self.visible_pitch
            )));
        }
        if self.lines < self.visible_lines {
            return Err(VlcError::InvalidArg(format!(
                "plane lines ({}) < visible_lines ({})",
                self.lines, self.visible_lines
            )));
        }
        let required = self
            .pitch
            .checked_mul(self.visible_lines)
            .ok_or(VlcError::InvalidArg("plane byte size overflow".to_string()))?;
        if self.pixels.len() < required {
            return Err(VlcError::InvalidArg(format!(
                "plane buffer too small: {} bytes < required {} bytes",
                self.pixels.len(),
                required
            )));
        }
        Ok(())
    }

    /// Returns an immutable slice for scanline `row` (`0..visible_lines`).
    pub fn line(&self, row: usize) -> Option<&[u8]> {
        if row >= self.visible_lines {
            return None;
        }
        let start = row.checked_mul(self.pitch)?;
        let end = start.checked_add(self.pitch)?;
        self.pixels.get(start..end)
    }

    /// Returns a mutable slice for scanline `row` (`0..visible_lines`).
    pub fn line_mut(&mut self, row: usize) -> Option<&mut [u8]> {
        if row >= self.visible_lines {
            return None;
        }
        let start = row.checked_mul(self.pitch)?;
        let end = start.checked_add(self.pitch)?;
        self.pixels.get_mut(start..end)
    }
}

/// Pure-Rust representation of a video frame (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Picture {
    /// Planar image data (`p[0..i_planes]`).
    pub planes: Vec<Plane>,
    /// Presentation timestamp (`date`).
    pub date: VlcTick,
    /// Progressive frame flag (`b_progressive`).
    pub progressive: bool,
    /// Top-field-first parity flag (`b_top_field_first`).
    pub top_field_first: bool,
    /// Number of displayed fields (`i_nb_fields`).
    pub nb_fields: u32,
}

impl Picture {
    /// Constructs a [`Picture`] from its planes, validating plane count and buffers.
    pub fn new(planes: Vec<Plane>) -> VlcResult<Self> {
        if planes.len() > PICTURE_MAX_PLANES {
            return Err(VlcError::InvalidArg(format!(
                "plane count {} exceeds PICTURE_MAX_PLANES ({PICTURE_MAX_PLANES})",
                planes.len()
            )));
        }
        for plane in &planes {
            plane.validate()?;
        }
        Ok(Self {
            planes,
            date: VLC_TICK_INVALID,
            progressive: false,
            top_field_first: true,
            nb_fields: 2,
        })
    }

    /// Returns the number of planes (`i_planes`).
    pub fn plane_count(&self) -> usize {
        self.planes.len()
    }
}

/// Pure-Rust representation of the deinterlace filter instance (`filter_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DeinterlaceFilter {
    /// Component bit depth controlling `Merge` behavior (`8` vs `16` bits).
    pub bit_depth: MergeBitDepth,
    /// Chroma fourcc of the stream being filtered.
    pub chroma: VlcFourcc,
    /// Indicates whether the active mode outputs 2x frame rate.
    pub double_rate: bool,
}

impl DeinterlaceFilter {
    /// Creates a new [`DeinterlaceFilter`] configured with the given bit depth and chroma.
    pub const fn new(bit_depth: MergeBitDepth, chroma: VlcFourcc) -> Self {
        Self {
            bit_depth,
            chroma,
            double_rate: false,
        }
    }

    /// Dispatches one of the five basic deinterlace algorithms in `algo_basic.h`.
    pub fn render(
        &mut self,
        algo: BasicDeinterlaceAlgo,
        out_pic: &mut Picture,
        in_pic: &Picture,
        order: i32,
        field: i32,
    ) -> VlcResult<()> {
        self.double_rate = algo.doubles_framerate();
        match algo {
            BasicDeinterlaceAlgo::Discard => self.render_discard(out_pic, in_pic),
            BasicDeinterlaceAlgo::Bob => self.render_bob(out_pic, in_pic, order, field),
            BasicDeinterlaceAlgo::Linear => self.render_linear(out_pic, in_pic, order, field),
            BasicDeinterlaceAlgo::Mean => self.render_mean(out_pic, in_pic),
            BasicDeinterlaceAlgo::Blend => self.render_blend(out_pic, in_pic),
        }
    }
}

/// Trait mirroring the five C deinterlace functions declared in `algo_basic.h`.
pub trait BasicDeinterlaceOps {
    /// Only keep top or bottom field, discard the other (`RenderDiscard`).
    fn render_discard(&mut self, out_pic: &mut Picture, in_pic: &Picture) -> VlcResult<()>;

    /// Basic framerate doubler (`RenderBob`).
    fn render_bob(
        &mut self,
        out_pic: &mut Picture,
        in_pic: &Picture,
        order: i32,
        field: i32,
    ) -> VlcResult<()>;

    /// Bob with linear interpolation (`RenderLinear`).
    fn render_linear(
        &mut self,
        out_pic: &mut Picture,
        in_pic: &Picture,
        order: i32,
        field: i32,
    ) -> VlcResult<()>;

    /// Half-resolution blender (`RenderMean`).
    fn render_mean(&mut self, out_pic: &mut Picture, in_pic: &Picture) -> VlcResult<()>;

    /// Full-resolution blender (`RenderBlend`).
    fn render_blend(&mut self, out_pic: &mut Picture, in_pic: &Picture) -> VlcResult<()>;
}

impl BasicDeinterlaceOps for DeinterlaceFilter {
    fn render_discard(&mut self, out_pic: &mut Picture, in_pic: &Picture) -> VlcResult<()> {
        render_discard(self, out_pic, in_pic)
    }

    fn render_bob(
        &mut self,
        out_pic: &mut Picture,
        in_pic: &Picture,
        order: i32,
        field: i32,
    ) -> VlcResult<()> {
        render_bob(self, out_pic, in_pic, order, field)
    }

    fn render_linear(
        &mut self,
        out_pic: &mut Picture,
        in_pic: &Picture,
        order: i32,
        field: i32,
    ) -> VlcResult<()> {
        render_linear(self, out_pic, in_pic, order, field)
    }

    fn render_mean(&mut self, out_pic: &mut Picture, in_pic: &Picture) -> VlcResult<()> {
        render_mean(self, out_pic, in_pic)
    }

    fn render_blend(&mut self, out_pic: &mut Picture, in_pic: &Picture) -> VlcResult<()> {
        render_blend(self, out_pic, in_pic)
    }
}

/// Validates that `in_pic` and `out_pic` have valid buffers and identical plane counts.
fn validate_pictures(out_pic: &Picture, in_pic: &Picture) -> VlcResult<()> {
    if in_pic.planes.len() != out_pic.planes.len() {
        return Err(VlcError::InvalidArg(format!(
            "plane count mismatch: input has {}, output has {}",
            in_pic.planes.len(),
            out_pic.planes.len()
        )));
    }
    for plane in &in_pic.planes {
        plane.validate()?;
    }
    for plane in &out_pic.planes {
        plane.validate()?;
    }
    Ok(())
}

/// Copies a single scanline `in_row` from `in_plane` to `out_row` in `out_plane`.
fn copy_line(
    out_plane: &mut Plane,
    out_row: usize,
    in_plane: &Plane,
    in_row: usize,
    copy_bytes: usize,
) -> VlcResult<()> {
    let src = in_plane.line(in_row).ok_or_else(|| {
        VlcError::InvalidArg(format!(
            "input scanline {in_row} out of range (visible_lines = {})",
            in_plane.visible_lines
        ))
    })?;
    let out_visible_lines = out_plane.visible_lines;
    let dst = out_plane.line_mut(out_row).ok_or_else(|| {
        VlcError::InvalidArg(format!(
            "output scanline {out_row} out of range (visible_lines = {out_visible_lines})"
        ))
    })?;
    dst[..copy_bytes].copy_from_slice(&src[..copy_bytes]);
    Ok(())
}

/// Computes the rounded average `(a + b + 1) >> 1` matching VLC's `Merge8BitGeneric`
/// and `Merge16BitGeneric`.
pub fn merge_scanline(
    bit_depth: MergeBitDepth,
    dst: &mut [u8],
    s1: &[u8],
    s2: &[u8],
    bytes: usize,
) -> VlcResult<()> {
    if dst.len() < bytes || s1.len() < bytes || s2.len() < bytes {
        return Err(VlcError::InvalidArg(format!(
            "scanline slice shorter than {bytes} bytes"
        )));
    }
    match bit_depth {
        MergeBitDepth::Bits8 => {
            for i in 0..bytes {
                dst[i] = ((u16::from(s1[i]) + u16::from(s2[i]) + 1) >> 1) as u8;
            }
        }
        MergeBitDepth::Bits16 => {
            let word_bytes = bytes & !1;
            for offset in (0..word_bytes).step_by(2) {
                let a = u16::from_le_bytes([s1[offset], s1[offset + 1]]);
                let b = u16::from_le_bytes([s2[offset], s2[offset + 1]]);
                let avg = ((u32::from(a) + u32::from(b) + 1) >> 1) as u16;
                let le = avg.to_le_bytes();
                dst[offset] = le[0];
                dst[offset + 1] = le[1];
            }
            if bytes % 2 == 1 {
                let last = bytes - 1;
                dst[last] = ((u16::from(s1[last]) + u16::from(s2[last]) + 1) >> 1) as u8;
            }
        }
    }
    Ok(())
}

/// Merges two scanlines (`in_row_a`, `in_row_b`) from `in_plane` into `out_row` of `out_plane`.
fn merge_plane_lines(
    bit_depth: MergeBitDepth,
    out_plane: &mut Plane,
    out_row: usize,
    in_plane: &Plane,
    in_row_a: usize,
    in_row_b: usize,
    bytes: usize,
) -> VlcResult<()> {
    let s1 = in_plane.line(in_row_a).ok_or_else(|| {
        VlcError::InvalidArg(format!(
            "input scanline {in_row_a} out of range (visible_lines = {})",
            in_plane.visible_lines
        ))
    })?;
    let s2 = in_plane.line(in_row_b).ok_or_else(|| {
        VlcError::InvalidArg(format!(
            "input scanline {in_row_b} out of range (visible_lines = {})",
            in_plane.visible_lines
        ))
    })?;
    let out_visible_lines = out_plane.visible_lines;
    let dst = out_plane.line_mut(out_row).ok_or_else(|| {
        VlcError::InvalidArg(format!(
            "output scanline {out_row} out of range (visible_lines = {out_visible_lines})"
        ))
    })?;
    merge_scanline(bit_depth, dst, s1, s2, bytes)
}

/// `RenderDiscard`: only keep top or bottom field, discard the other.
///
/// For a 2x (framerate-doubling) near-equivalent, see [`render_bob`].
pub fn render_discard(
    _filter: &DeinterlaceFilter,
    out_pic: &mut Picture,
    in_pic: &Picture,
) -> VlcResult<()> {
    validate_pictures(out_pic, in_pic)?;

    for (in_plane, out_plane) in in_pic.planes.iter().zip(out_pic.planes.iter_mut()) {
        let copy_bytes = in_plane.pitch.min(out_plane.pitch);
        for out_row in 0..out_plane.visible_lines {
            let in_row = out_row * 2;
            copy_line(out_plane, out_row, in_plane, in_row, copy_bytes)?;
        }
    }
    Ok(())
}

/// `RenderBob`: basic framerate doubler.
///
/// Creates an illusion of full vertical resolution while running.
/// For a 1x (non-doubling) near-equivalent, see [`render_discard`].
///
/// `field`: `0` = top field, `1` = bottom field.
pub fn render_bob(
    _filter: &DeinterlaceFilter,
    out_pic: &mut Picture,
    in_pic: &Picture,
    _order: i32,
    field: i32,
) -> VlcResult<()> {
    let field = DeinterlaceField::try_from(field)?;
    validate_pictures(out_pic, in_pic)?;

    for (in_plane, out_plane) in in_pic.planes.iter().zip(out_pic.planes.iter_mut()) {
        let out_lines = out_plane.visible_lines;
        if out_lines == 0 {
            continue;
        }
        let in_lines = in_plane.visible_lines;
        if in_lines < out_lines {
            return Err(VlcError::InvalidArg(format!(
                "input visible_lines ({in_lines}) < output visible_lines ({out_lines})"
            )));
        }
        let copy_bytes = in_plane.pitch.min(out_plane.pitch);

        match field {
            DeinterlaceField::Top => {
                for out_row in 0..out_lines {
                    let in_row = if out_row == out_lines - 1 {
                        out_row.min(in_lines - 1)
                    } else {
                        (out_row & !1).min(in_lines - 1)
                    };
                    copy_line(out_plane, out_row, in_plane, in_row, copy_bytes)?;
                }
            }
            DeinterlaceField::Bottom => {
                copy_line(out_plane, 0, in_plane, 0, copy_bytes)?;
                for out_row in 1..out_lines {
                    let in_row = (((out_row - 1) & !1) + 1).min(in_lines - 1);
                    copy_line(out_plane, out_row, in_plane, in_row, copy_bytes)?;
                }
            }
        }
    }
    Ok(())
}

/// `RenderLinear`: Bob with linear interpolation.
///
/// There is no 1x (non-doubling) equivalent for this filter.
///
/// `field`: `0` = top field, `1` = bottom field.
pub fn render_linear(
    filter: &DeinterlaceFilter,
    out_pic: &mut Picture,
    in_pic: &Picture,
    _order: i32,
    field: i32,
) -> VlcResult<()> {
    let field = DeinterlaceField::try_from(field)?;
    validate_pictures(out_pic, in_pic)?;

    for (in_plane, out_plane) in in_pic.planes.iter().zip(out_pic.planes.iter_mut()) {
        let out_lines = out_plane.visible_lines;
        if out_lines == 0 {
            continue;
        }
        let in_lines = in_plane.visible_lines;
        if in_lines < out_lines {
            return Err(VlcError::InvalidArg(format!(
                "input visible_lines ({in_lines}) < output visible_lines ({out_lines})"
            )));
        }
        let copy_bytes = in_plane.pitch.min(out_plane.pitch);

        match field {
            DeinterlaceField::Top => {
                for out_row in 0..out_lines {
                    if out_row % 2 == 0 || out_row == out_lines - 1 || out_row + 1 >= in_lines {
                        let in_row = out_row.min(in_lines - 1);
                        copy_line(out_plane, out_row, in_plane, in_row, copy_bytes)?;
                    } else {
                        merge_plane_lines(
                            filter.bit_depth,
                            out_plane,
                            out_row,
                            in_plane,
                            out_row - 1,
                            out_row + 1,
                            copy_bytes,
                        )?;
                    }
                }
            }
            DeinterlaceField::Bottom => {
                copy_line(out_plane, 0, in_plane, 0, copy_bytes)?;
                for out_row in 1..out_lines {
                    if out_row % 2 == 1 {
                        let in_row = out_row.min(in_lines - 1);
                        copy_line(out_plane, out_row, in_plane, in_row, copy_bytes)?;
                    } else if out_row + 1 < in_lines {
                        merge_plane_lines(
                            filter.bit_depth,
                            out_plane,
                            out_row,
                            in_plane,
                            out_row - 1,
                            out_row + 1,
                            copy_bytes,
                        )?;
                    } else {
                        let in_row = (out_row - 1).min(in_lines - 1);
                        copy_line(out_plane, out_row, in_plane, in_row, copy_bytes)?;
                    }
                }
            }
        }
    }
    Ok(())
}

/// `RenderMean`: half-resolution blender.
///
/// Renders the mean of the top and bottom fields (`(line[2*n] + line[2*n + 1] + 1) >> 1`).
/// There is no 2x equivalent for this filter.
pub fn render_mean(
    filter: &DeinterlaceFilter,
    out_pic: &mut Picture,
    in_pic: &Picture,
) -> VlcResult<()> {
    validate_pictures(out_pic, in_pic)?;

    for (in_plane, out_plane) in in_pic.planes.iter().zip(out_pic.planes.iter_mut()) {
        let copy_bytes = in_plane.pitch.min(out_plane.pitch);
        for out_row in 0..out_plane.visible_lines {
            let in_row = out_row * 2;
            merge_plane_lines(
                filter.bit_depth,
                out_plane,
                out_row,
                in_plane,
                in_row,
                in_row + 1,
                copy_bytes,
            )?;
        }
    }
    Ok(())
}

/// `RenderBlend`: full-resolution blender.
///
/// The first line is copied; for the rest of the lines, line `N` is the mean of
/// lines `N` and `N - 1` in the input. There is no 2x equivalent for this filter.
pub fn render_blend(
    filter: &DeinterlaceFilter,
    out_pic: &mut Picture,
    in_pic: &Picture,
) -> VlcResult<()> {
    validate_pictures(out_pic, in_pic)?;

    for (in_plane, out_plane) in in_pic.planes.iter().zip(out_pic.planes.iter_mut()) {
        let out_lines = out_plane.visible_lines;
        if out_lines == 0 {
            continue;
        }
        if in_plane.visible_lines < out_lines {
            return Err(VlcError::InvalidArg(format!(
                "input visible_lines ({}) < output visible_lines ({out_lines})",
                in_plane.visible_lines
            )));
        }
        let copy_bytes = in_plane.pitch.min(out_plane.pitch);

        copy_line(out_plane, 0, in_plane, 0, copy_bytes)?;
        for row in 1..out_lines {
            merge_plane_lines(
                filter.bit_depth,
                out_plane,
                row,
                in_plane,
                row - 1,
                row,
                copy_bytes,
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_test_picture(rows: &[&[u8]]) -> Picture {
        let height = rows.len();
        let width = rows.first().map_or(0, |r| r.len());
        let mut pixels = Vec::with_capacity(width * height);
        for row in rows {
            pixels.extend_from_slice(row);
        }
        let plane = Plane::from_pixels(pixels, width, width, height, height).unwrap();
        Picture::new(vec![plane]).unwrap()
    }

    fn make_blank_picture(width: usize, height: usize) -> Picture {
        let plane = Plane::new(width, height, width, height).unwrap();
        Picture::new(vec![plane]).unwrap()
    }

    #[test]
    fn algo_metadata_and_field_conversions() {
        assert_eq!(BasicDeinterlaceAlgo::from_name("BOB"), Some(BasicDeinterlaceAlgo::Bob));
        assert_eq!(BasicDeinterlaceAlgo::from_name("linear"), Some(BasicDeinterlaceAlgo::Linear));
        assert_eq!(BasicDeinterlaceAlgo::from_name("unknown"), None);

        assert!(!BasicDeinterlaceAlgo::Discard.doubles_framerate());
        assert!(BasicDeinterlaceAlgo::Discard.halves_vertical_resolution());
        assert!(BasicDeinterlaceAlgo::Bob.doubles_framerate());
        assert!(!BasicDeinterlaceAlgo::Bob.halves_vertical_resolution());
        assert!(BasicDeinterlaceAlgo::Linear.doubles_framerate());
        assert!(BasicDeinterlaceAlgo::Mean.halves_vertical_resolution());
        assert!(!BasicDeinterlaceAlgo::Blend.doubles_framerate());

        assert_eq!(DeinterlaceField::try_from(FIELD_TOP), Ok(DeinterlaceField::Top));
        assert_eq!(DeinterlaceField::try_from(FIELD_BOTTOM), Ok(DeinterlaceField::Bottom));
        assert!(DeinterlaceField::try_from(2).is_err());
    }

    #[test]
    fn discard_and_mean_half_resolution() {
        let filter = DeinterlaceFilter::default();
        let input = make_test_picture(&[
            &[10, 20, 30, 40],
            &[20, 31, 40, 51],
            &[100, 110, 120, 130],
            &[102, 111, 120, 131],
        ]);

        let mut discard_out = make_blank_picture(4, 2);
        render_discard(&filter, &mut discard_out, &input).unwrap();
        assert_eq!(discard_out.planes[0].line(0).unwrap(), &[10, 20, 30, 40]);
        assert_eq!(discard_out.planes[0].line(1).unwrap(), &[100, 110, 120, 130]);

        let mut mean_out = make_blank_picture(4, 2);
        render_mean(&filter, &mut mean_out, &input).unwrap();
        // Rounded average: (a + b + 1) >> 1
        assert_eq!(mean_out.planes[0].line(0).unwrap(), &[15, 26, 35, 46]);
        assert_eq!(mean_out.planes[0].line(1).unwrap(), &[101, 111, 120, 131]);
    }

    #[test]
    fn bob_top_and_bottom_fields() {
        let mut filter = DeinterlaceFilter::default();
        let input = make_test_picture(&[
            &[0, 0],
            &[1, 1],
            &[2, 2],
            &[3, 3],
            &[4, 4],
            &[5, 5],
        ]);

        let mut top_out = make_blank_picture(2, 6);
        filter
            .render_bob(&mut top_out, &input, 0, FIELD_TOP)
            .unwrap();
        let top_rows: Vec<&[u8]> = (0..6).map(|r| top_out.planes[0].line(r).unwrap()).collect();
        assert_eq!(
            top_rows,
            vec![
                &[0, 0][..],
                &[0, 0][..],
                &[2, 2][..],
                &[2, 2][..],
                &[4, 4][..],
                &[5, 5][..],
            ]
        );

        let mut bot_out = make_blank_picture(2, 6);
        filter
            .render_bob(&mut bot_out, &input, 0, FIELD_BOTTOM)
            .unwrap();
        let bot_rows: Vec<&[u8]> = (0..6).map(|r| bot_out.planes[0].line(r).unwrap()).collect();
        assert_eq!(
            bot_rows,
            vec![
                &[0, 0][..],
                &[1, 1][..],
                &[1, 1][..],
                &[3, 3][..],
                &[3, 3][..],
                &[5, 5][..],
            ]
        );
    }

    #[test]
    fn linear_top_bottom_and_16bit_merge() {
        let mut filter = DeinterlaceFilter::new(
            MergeBitDepth::Bits8,
            VlcFourcc::from_bytes(*b"I420"),
        );
        let input = make_test_picture(&[
            &[10, 20],
            &[30, 40],
            &[50, 60],
            &[70, 80],
        ]);

        let mut top_out = make_blank_picture(2, 4);
        filter
            .render(BasicDeinterlaceAlgo::Linear, &mut top_out, &input, 0, FIELD_TOP)
            .unwrap();
        assert!(filter.double_rate);
        assert_eq!(top_out.planes[0].line(0).unwrap(), &[10, 20]);
        assert_eq!(top_out.planes[0].line(1).unwrap(), &[30, 40]); // avg(10,50)=30, avg(20,60)=40
        assert_eq!(top_out.planes[0].line(2).unwrap(), &[50, 60]);
        assert_eq!(top_out.planes[0].line(3).unwrap(), &[70, 80]);

        let mut bot_out = make_blank_picture(2, 4);
        filter
            .render(BasicDeinterlaceAlgo::Linear, &mut bot_out, &input, 0, FIELD_BOTTOM)
            .unwrap();
        assert_eq!(bot_out.planes[0].line(0).unwrap(), &[10, 20]);
        assert_eq!(bot_out.planes[0].line(1).unwrap(), &[30, 40]);
        assert_eq!(bot_out.planes[0].line(2).unwrap(), &[50, 60]); // avg(30,70)=50, avg(40,80)=60
        assert_eq!(bot_out.planes[0].line(3).unwrap(), &[70, 80]);

        // 16-bit little-endian merge precision check: (1000 + 1003 + 1) >> 1 = 1002
        let a = 1000u16.to_le_bytes();
        let b = 1003u16.to_le_bytes();
        let mut dst = [0u8; 2];
        merge_scanline(MergeBitDepth::Bits16, &mut dst, &a, &b, 2).unwrap();
        assert_eq!(u16::from_le_bytes(dst), 1002);
    }

    #[test]
    fn blend_and_error_validation() {
        let mut filter = DeinterlaceFilter::default();
        let input = make_test_picture(&[
            &[10, 20],
            &[20, 31],
            &[40, 50],
        ]);
        let mut out = make_blank_picture(2, 3);
        filter.render_blend(&mut out, &input).unwrap();

        assert_eq!(out.planes[0].line(0).unwrap(), &[10, 20]);
        assert_eq!(out.planes[0].line(1).unwrap(), &[15, 26]);
        assert_eq!(out.planes[0].line(2).unwrap(), &[30, 41]);

        let mut bad_out = make_blank_picture(2, 4);
        assert!(render_blend(&filter, &mut bad_out, &input).is_err());
        assert!(render_bob(&filter, &mut out, &input, 0, -1).is_err());
    }
}
