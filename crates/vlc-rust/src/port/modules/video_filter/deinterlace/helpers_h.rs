//! Pure-Rust port of `videolan/vlc` `modules/video_filter/deinterlace/helpers.h`
//! (with faithful safe-Rust implementations of the declared helpers from `helpers.c`).
//!
//! Upstream provenance:
//! - Original file: `modules/video_filter/deinterlace/helpers.h`
//! - Copyright (C) 2011 VLC authors and VideoLAN
//! - Author: Juha Jeronen <juha.jeronen@jyu.fi>
//! - License: GNU Lesser General Public License as published by the Free Software
//!   Foundation; either version 2.1 of the License, or (at your option) any later
//!   version (LGPL-2.1-or-later).

#[allow(unused_imports)]
use crate::prelude::*;

/// Luma plane index (`Y_PLANE`).
pub const Y_PLANE: usize = 0;
/// Blue-difference chroma plane index (`U_PLANE`).
pub const U_PLANE: usize = 1;
/// Red-difference chroma plane index (`V_PLANE`).
pub const V_PLANE: usize = 2;

/// 8x8 macroblock dimension used by motion estimation.
pub const MOTION_BLOCK_SIZE: usize = 8;
/// Pixel luma/chroma absolute-difference threshold to detect motion (`T = 10`).
pub const MOTION_PIXEL_THRESHOLD: i32 = 10;
/// Minimum changed pixels in an 8x8 block to classify the block as moving (`8`).
pub const MOTION_BLOCK_THRESHOLD: usize = 8;
/// Minimum changed pixels in one field of an 8x8 block to classify that field as moving (`8`).
pub const MOTION_FIELD_THRESHOLD: usize = 8;

/// Comb metric threshold from Transcode 1.1.5 (`T = 100`).
pub const INTERLACE_COMB_THRESHOLD: i32 = 100;

/// Chroma operation types for composing 4:2:0 frames (`compose_chroma_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ComposeChroma {
    /// Alternate line copy, like for luma.
    ///
    /// Chroma line 0 comes from the top-field picture, line 1 from the
    /// bottom-field picture, line 2 from top, and so on. Usually the right
    /// choice for IVTCing NTSC DVD material.
    #[default]
    Altline,
    /// Upconvert 4:2:0 input chroma from both fields into 4:2:2 output chroma.
    ///
    /// Every output line receives independent chroma. Output picture planes
    /// for chroma must be allocated with 4:2:2 height.
    Upconvert,
    /// Copy chroma of source top-field picture; ignore bottom-field chroma.
    SourceTop,
    /// Copy chroma of source bottom-field picture; ignore top-field chroma.
    SourceBottom,
    /// Average the chroma of the input field pictures.
    Merge,
}

impl ComposeChroma {
    /// Upstream C enumerator alias (`CC_ALTLINE`).
    pub const CC_ALTLINE: Self = Self::Altline;
    /// Upstream C enumerator alias (`CC_UPCONVERT`).
    pub const CC_UPCONVERT: Self = Self::Upconvert;
    /// Upstream C enumerator alias (`CC_SOURCE_TOP`).
    pub const CC_SOURCE_TOP: Self = Self::SourceTop;
    /// Upstream C enumerator alias (`CC_SOURCE_BOTTOM`).
    pub const CC_SOURCE_BOTTOM: Self = Self::SourceBottom;
    /// Upstream C enumerator alias (`CC_MERGE`).
    pub const CC_MERGE: Self = Self::Merge;
}

/// Upstream C typedef alias (`compose_chroma_t`).
#[allow(non_camel_case_types)]
pub type compose_chroma_t = ComposeChroma;

/// Field selector for extracting even (`Top`) or odd (`Bottom`) lines from a plane.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FieldParity {
    /// Even-indexed scanlines (0, 2, 4, ...).
    Top = 0,
    /// Odd-indexed scanlines (1, 3, 5, ...).
    Bottom = 1,
}

/// A single planar video surface (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Plane {
    /// Contiguous row-major pixel storage (`i_lines * i_pitch`).
    pub pixels: Vec<u8>,
    /// Total allocated lines (`i_lines`).
    pub lines: usize,
    /// Byte stride between consecutive lines (`i_pitch`).
    pub pitch: usize,
    /// Number of visible lines (`i_visible_lines`).
    pub visible_lines: usize,
    /// Visible bytes per line (`i_visible_pitch`).
    pub visible_pitch: usize,
}

impl Plane {
    /// Allocates a zero-initialized plane and validates its dimensions.
    pub fn new(
        lines: usize,
        pitch: usize,
        visible_lines: usize,
        visible_pitch: usize,
    ) -> VlcResult<Self> {
        let len = lines
            .checked_mul(pitch)
            .ok_or_else(|| VlcError::InvalidArg("plane dimensions overflow".to_owned()))?;
        let plane = Self {
            pixels: vec![0u8; len],
            lines,
            pitch,
            visible_lines,
            visible_pitch,
        };
        plane.validate()?;
        Ok(plane)
    }

    /// Wraps an existing pixel buffer as a `Plane` after validating invariants.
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
            visible_lines,
            visible_pitch,
        };
        plane.validate()?;
        Ok(plane)
    }

    /// Validates that visible bounds fit within allocated stride and buffer length.
    pub fn validate(&self) -> VlcResult<()> {
        if self.visible_lines > self.lines {
            return Err(VlcError::InvalidArg(
                "visible_lines exceeds allocated lines".to_owned(),
            ));
        }
        if self.visible_pitch > self.pitch {
            return Err(VlcError::InvalidArg(
                "visible_pitch exceeds line pitch".to_owned(),
            ));
        }
        if self.visible_lines > 0 && self.visible_pitch > 0 {
            let needed = (self.visible_lines - 1)
                .checked_mul(self.pitch)
                .and_then(|off| off.checked_add(self.visible_pitch))
                .ok_or_else(|| VlcError::InvalidArg("plane byte offset overflow".to_owned()))?;
            if self.pixels.len() < needed {
                return Err(VlcError::InvalidArg(
                    "plane pixel buffer smaller than visible area".to_owned(),
                ));
            }
        }
        Ok(())
    }

    /// Returns an immutable slice of the visible pixels on row `y`.
    pub fn visible_row(&self, y: usize) -> Option<&[u8]> {
        if y >= self.visible_lines {
            return None;
        }
        let start = y.checked_mul(self.pitch)?;
        let end = start.checked_add(self.visible_pitch)?;
        self.pixels.get(start..end)
    }

    /// Returns a mutable slice of the visible pixels on row `y`.
    pub fn visible_row_mut(&mut self, y: usize) -> Option<&mut [u8]> {
        if y >= self.visible_lines {
            return None;
        }
        let start = y.checked_mul(self.pitch)?;
        let end = start.checked_add(self.visible_pitch)?;
        self.pixels.get_mut(start..end)
    }
}

/// Multi-plane video frame (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Picture {
    /// Pixel format / chroma FourCC (`format.i_chroma`).
    pub chroma: VlcFourcc,
    /// Image planes (typically `[Y, U, V]`).
    pub planes: Vec<Plane>,
}

impl Picture {
    /// Creates a `Picture` from a chroma FourCC and its planes.
    pub fn new(chroma: VlcFourcc, planes: Vec<Plane>) -> VlcResult<Self> {
        for plane in &planes {
            plane.validate()?;
        }
        Ok(Self { chroma, planes })
    }
}

/// Deinterlace filter context (`filter_t`) passed to [`compose_frame`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct FilterContext {
    /// Input video chroma FourCC (`fmt_in.video.i_chroma`).
    pub input_chroma: VlcFourcc,
    /// Output video chroma FourCC (`fmt_out.video.i_chroma`).
    pub output_chroma: VlcFourcc,
}

impl FilterContext {
    /// Creates a new filter context with input and output chroma FourCCs.
    pub const fn new(input_chroma: VlcFourcc, output_chroma: VlcFourcc) -> Self {
        Self {
            input_chroma,
            output_chroma,
        }
    }
}

/// Result of [`estimate_num_blocks_with_motion`].
///
/// Note that `total_blocks` is **not** simply `top_field_blocks + bottom_field_blocks`,
/// because the full 8x8 block and individual 8x4 fields use different thresholds.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MotionEstimate {
    /// Total 8x8 blocks with motion across all planes.
    pub total_blocks: usize,
    /// Total 8x8 blocks where the top field (`y % 2 == 0`) has motion.
    pub top_field_blocks: usize,
    /// Total 8x8 blocks where the bottom field (`y % 2 == 1`) has motion.
    pub bottom_field_blocks: usize,
}

/// Non-owning strided view over a full plane or one field (`FieldFromPlane`).
struct PlaneView<'a> {
    pixels: &'a [u8],
    offset: usize,
    pitch: usize,
    visible_lines: usize,
    visible_pitch: usize,
}

/// Mutable strided view over a full plane or one field (`FieldFromPlane`).
struct PlaneViewMut<'a> {
    pixels: &'a mut [u8],
    offset: usize,
    pitch: usize,
    visible_lines: usize,
    visible_pitch: usize,
}

impl<'a> PlaneView<'a> {
    fn full(plane: &'a Plane) -> Self {
        Self {
            pixels: &plane.pixels,
            offset: 0,
            pitch: plane.pitch,
            visible_lines: plane.visible_lines,
            visible_pitch: plane.visible_pitch,
        }
    }

    fn field(plane: &'a Plane, field: FieldParity) -> VlcResult<Self> {
        let field_pitch = plane
            .pitch
            .checked_mul(2)
            .ok_or_else(|| VlcError::InvalidArg("field pitch overflow".to_owned()))?;
        let offset = match field {
            FieldParity::Top => 0,
            FieldParity::Bottom => plane.pitch,
        };
        Ok(Self {
            pixels: &plane.pixels,
            offset,
            pitch: field_pitch,
            visible_lines: plane.visible_lines / 2,
            visible_pitch: plane.visible_pitch,
        })
    }
}

impl<'a> PlaneViewMut<'a> {
    fn full(plane: &'a mut Plane) -> Self {
        Self {
            pixels: &mut plane.pixels,
            offset: 0,
            pitch: plane.pitch,
            visible_lines: plane.visible_lines,
            visible_pitch: plane.visible_pitch,
        }
    }

    fn field(plane: &'a mut Plane, field: FieldParity) -> VlcResult<Self> {
        let field_pitch = plane
            .pitch
            .checked_mul(2)
            .ok_or_else(|| VlcError::InvalidArg("field pitch overflow".to_owned()))?;
        let offset = match field {
            FieldParity::Top => 0,
            FieldParity::Bottom => plane.pitch,
        };
        Ok(Self {
            pixels: &mut plane.pixels,
            offset,
            pitch: field_pitch,
            visible_lines: plane.visible_lines / 2,
            visible_pitch: plane.visible_pitch,
        })
    }
}

/// Copies the compatible visible rectangle from `src` into `dst` (`plane_CopyPixels`).
fn copy_plane_view(dst: &mut PlaneViewMut<'_>, src: &PlaneView<'_>) {
    let lines = dst.visible_lines.min(src.visible_lines);
    let width = dst.visible_pitch.min(src.visible_pitch);
    if lines == 0 || width == 0 {
        return;
    }
    for y in 0..lines {
        let src_start = src.offset + y * src.pitch;
        let dst_start = dst.offset + y * dst.pitch;
        dst.pixels[dst_start..dst_start + width]
            .copy_from_slice(&src.pixels[src_start..src_start + width]);
    }
}

/// Composes a frame from the given field pair (`ComposeFrame`).
///
/// The inputs are full pictures; only the top field of `inpic_top` and the
/// bottom field of `inpic_bottom` are used for luma (and for 4:2:2 chroma, or
/// 4:2:0 chroma in [`ComposeChroma::Altline`] mode).
///
/// For 4:2:0 inputs, `output_chroma` selects how the `U` and `V` planes are
/// composed. When `output_chroma == ComposeChroma::Upconvert` and
/// `swapped_uv_conversion` is `true`, `U` and `V` planes are swapped in `outpic`
/// (supporting `YV12 -> I422` conversion).
pub fn compose_frame(
    _filter: &FilterContext,
    outpic: &mut Picture,
    inpic_top: &Picture,
    inpic_bottom: &Picture,
    output_chroma: ComposeChroma,
    swapped_uv_conversion: bool,
) -> VlcResult<()> {
    let num_planes = inpic_top.planes.len();
    if inpic_bottom.planes.len() != num_planes {
        return Err(VlcError::InvalidArg(
            "input pictures have different plane counts".to_owned(),
        ));
    }
    if outpic.planes.len() < num_planes {
        return Err(VlcError::InvalidArg(
            "output picture has fewer planes than input".to_owned(),
        ));
    }

    for plane in &inpic_top.planes {
        plane.validate()?;
    }
    for plane in &inpic_bottom.planes {
        plane.validate()?;
    }
    for plane in &outpic.planes {
        plane.validate()?;
    }

    let upconvert_chroma = output_chroma == ComposeChroma::Upconvert;

    for plane_idx in 0..num_planes {
        let is_chroma_plane = plane_idx == U_PLANE || plane_idx == V_PLANE;
        let out_plane_idx = if is_chroma_plane && upconvert_chroma && swapped_uv_conversion {
            if plane_idx == U_PLANE {
                V_PLANE
            } else {
                U_PLANE
            }
        } else {
            plane_idx
        };

        if out_plane_idx >= outpic.planes.len() {
            return Err(VlcError::InvalidArg(
                "output picture missing target chroma plane".to_owned(),
            ));
        }

        let in_top_plane = &inpic_top.planes[plane_idx];
        let in_bot_plane = &inpic_bottom.planes[plane_idx];
        let out_plane = &mut outpic.planes[out_plane_idx];

        if !is_chroma_plane || output_chroma == ComposeChroma::Altline {
            let src_top = PlaneView::field(in_top_plane, FieldParity::Top)?;
            let mut dst_top = PlaneViewMut::field(out_plane, FieldParity::Top)?;
            copy_plane_view(&mut dst_top, &src_top);

            let src_bottom = PlaneView::field(in_bot_plane, FieldParity::Bottom)?;
            let mut dst_bottom = PlaneViewMut::field(out_plane, FieldParity::Bottom)?;
            copy_plane_view(&mut dst_bottom, &src_bottom);
        } else {
            match output_chroma {
                ComposeChroma::Upconvert => {
                    let src_top = PlaneView::full(in_top_plane);
                    let mut dst_top = PlaneViewMut::field(out_plane, FieldParity::Top)?;
                    copy_plane_view(&mut dst_top, &src_top);

                    let src_bottom = PlaneView::full(in_bot_plane);
                    let mut dst_bottom = PlaneViewMut::field(out_plane, FieldParity::Bottom)?;
                    copy_plane_view(&mut dst_bottom, &src_bottom);
                }
                ComposeChroma::SourceTop => {
                    let src_top = PlaneView::full(in_top_plane);
                    let mut dst = PlaneViewMut::full(out_plane);
                    copy_plane_view(&mut dst, &src_top);
                }
                ComposeChroma::SourceBottom => {
                    let src_bottom = PlaneView::full(in_bot_plane);
                    let mut dst = PlaneViewMut::full(out_plane);
                    copy_plane_view(&mut dst, &src_bottom);
                }
                ComposeChroma::Merge => {
                    let w = in_top_plane
                        .visible_pitch
                        .min(in_bot_plane.visible_pitch)
                        .min(out_plane.visible_pitch);
                    let h = in_top_plane
                        .visible_lines
                        .min(in_bot_plane.visible_lines)
                        .min(out_plane.visible_lines);
                    for y in 0..h {
                        let t_start = y * in_top_plane.pitch;
                        let b_start = y * in_bot_plane.pitch;
                        let o_start = y * out_plane.pitch;
                        let t_row = &in_top_plane.pixels[t_start..t_start + w];
                        let b_row = &in_bot_plane.pixels[b_start..b_start + w];
                        let o_row = &mut out_plane.pixels[o_start..o_start + w];
                        for x in 0..w {
                            o_row[x] = ((t_row[x] as u16 + b_row[x] as u16 + 1) >> 1) as u8;
                        }
                    }
                }
                ComposeChroma::Altline => unreachable!("handled in alternating-line branch"),
            }
        }
    }

    Ok(())
}

/// Evaluates motion in a single 8x8 block (`TestForMotionInBlock`).
///
/// Returns `(full_block_motion, top_field_motion, bottom_field_motion)`.
fn test_for_motion_in_block(
    prev: &Plane,
    curr: &Plane,
    start_x: usize,
    start_y: usize,
) -> (bool, bool, bool) {
    let mut motion = 0usize;
    let mut top_motion = 0usize;
    let mut bot_motion = 0usize;

    for y in 0..MOTION_BLOCK_SIZE {
        let p_off = (start_y + y) * prev.pitch + start_x;
        let c_off = (start_y + y) * curr.pitch + start_x;
        let p_row = &prev.pixels[p_off..p_off + MOTION_BLOCK_SIZE];
        let c_row = &curr.pixels[c_off..c_off + MOTION_BLOCK_SIZE];

        let mut score = 0usize;
        for x in 0..MOTION_BLOCK_SIZE {
            let diff = (c_row[x] as i32 - p_row[x] as i32).abs();
            if diff > MOTION_PIXEL_THRESHOLD {
                score += 1;
            }
        }

        motion += score;
        if y % 2 == 0 {
            top_motion += score;
        } else {
            bot_motion += score;
        }
    }

    (
        motion >= MOTION_BLOCK_THRESHOLD,
        top_motion >= MOTION_FIELD_THRESHOLD,
        bot_motion >= MOTION_FIELD_THRESHOLD,
    )
}

/// Estimates the number of 8x8 blocks with motion between `prev` and `curr`
/// (`EstimateNumBlocksWithMotion`).
///
/// Plane counts and `visible_lines` in each plane must match; otherwise returns
/// `Err(VlcError::InvalidArg(...))` (matching `-1` in C). If `visible_pitch`
/// differs, only the compatible smaller width is tested. Trailing partial
/// pixels/lines that do not form a complete 8x8 block are ignored.
pub fn estimate_num_blocks_with_motion(
    prev: &Picture,
    curr: &Picture,
) -> VlcResult<MotionEstimate> {
    if prev.planes.len() != curr.planes.len() {
        return Err(VlcError::InvalidArg(
            "pictures have different plane counts".to_owned(),
        ));
    }

    let mut estimate = MotionEstimate::default();

    for (p_plane, c_plane) in prev.planes.iter().zip(curr.planes.iter()) {
        p_plane.validate()?;
        c_plane.validate()?;

        if p_plane.visible_lines != c_plane.visible_lines {
            return Err(VlcError::InvalidArg(
                "plane visible_lines mismatch".to_owned(),
            ));
        }

        let mby = p_plane.visible_lines / MOTION_BLOCK_SIZE;
        let w = p_plane.visible_pitch.min(c_plane.visible_pitch);
        let mbx = w / MOTION_BLOCK_SIZE;

        for by in 0..mby {
            let start_y = by * MOTION_BLOCK_SIZE;
            for bx in 0..mbx {
                let start_x = bx * MOTION_BLOCK_SIZE;
                let (full, top, bot) = test_for_motion_in_block(p_plane, c_plane, start_x, start_y);
                estimate.total_blocks += usize::from(full);
                estimate.top_field_blocks += usize::from(top);
                estimate.bottom_field_blocks += usize::from(bot);
            }
        }
    }

    Ok(estimate)
}

/// Estimates how interlaced the given field pair is (`CalculateInterlaceScore`).
///
/// Uses the Gunnar Thalin combing metric `(P - C) * (N - C) > 100` from
/// Transcode 1.1.5 across every interior line of every plane (no subsampling).
/// `pic_top` and `pic_bot` may be the same picture or different pictures with
/// matching plane counts and `visible_lines`. Returns `Err(VlcError::InvalidArg(...))`
/// on incompatible pictures (matching `-1` in C).
pub fn calculate_interlace_score(pic_top: &Picture, pic_bot: &Picture) -> VlcResult<u64> {
    if pic_top.planes.len() != pic_bot.planes.len() {
        return Err(VlcError::InvalidArg(
            "pictures have different plane counts".to_owned(),
        ));
    }

    let mut score = 0u64;

    for (top_plane, bot_plane) in pic_top.planes.iter().zip(pic_bot.planes.iter()) {
        top_plane.validate()?;
        bot_plane.validate()?;

        if top_plane.visible_lines != bot_plane.visible_lines {
            return Err(VlcError::InvalidArg(
                "plane visible_lines mismatch".to_owned(),
            ));
        }

        let last_y = top_plane.visible_lines.saturating_sub(1);
        let w = top_plane.visible_pitch.min(bot_plane.visible_pitch);
        if last_y <= 1 || w == 0 {
            continue;
        }

        let mut cur = bot_plane;
        let mut ngh = top_plane;

        for y in 1..last_y {
            let c_start = y * cur.pitch;
            let p_start = (y - 1) * ngh.pitch;
            let n_start = (y + 1) * ngh.pitch;

            let c_row = &cur.pixels[c_start..c_start + w];
            let p_row = &ngh.pixels[p_start..p_start + w];
            let n_row = &ngh.pixels[n_start..n_start + w];

            for x in 0..w {
                let c = c_row[x] as i32;
                let p = p_row[x] as i32;
                let n = n_row[x] as i32;
                let comb = (p - c) * (n - c);
                if comb > INTERLACE_COMB_THRESHOLD {
                    score += 1;
                }
            }

            std::mem::swap(&mut cur, &mut ngh);
        }
    }

    Ok(score)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_solid_plane(lines: usize, width: usize, val: u8) -> Plane {
        Plane::from_pixels(vec![val; lines * width], lines, width, lines, width).unwrap()
    }

    #[test]
    fn compose_frame_altline_and_upconvert_swapped_uv() {
        let i420 = VlcFourcc::from_bytes(*b"I420");
        let i422 = VlcFourcc::from_bytes(*b"I422");
        let filter = FilterContext::new(i420, i422);

        let top = Picture::new(
            i420,
            vec![
                make_solid_plane(4, 4, 0x10),
                make_solid_plane(2, 2, 0x20),
                make_solid_plane(2, 2, 0x30),
            ],
        )
        .unwrap();
        let bot = Picture::new(
            i420,
            vec![
                make_solid_plane(4, 4, 0x90),
                make_solid_plane(2, 2, 0xA0),
                make_solid_plane(2, 2, 0xB0),
            ],
        )
        .unwrap();

        let mut out_alt = Picture::new(
            i420,
            vec![
                Plane::new(4, 4, 4, 4).unwrap(),
                Plane::new(2, 2, 2, 2).unwrap(),
                Plane::new(2, 2, 2, 2).unwrap(),
            ],
        )
        .unwrap();
        compose_frame(&filter, &mut out_alt, &top, &bot, ComposeChroma::Altline, false).unwrap();
        assert_eq!(out_alt.planes[Y_PLANE].visible_row(0).unwrap(), &[0x10; 4]);
        assert_eq!(out_alt.planes[Y_PLANE].visible_row(1).unwrap(), &[0x90; 4]);
        assert_eq!(out_alt.planes[U_PLANE].visible_row(0).unwrap(), &[0x20; 2]);
        assert_eq!(out_alt.planes[U_PLANE].visible_row(1).unwrap(), &[0xA0; 2]);

        let mut out_up = Picture::new(
            i422,
            vec![
                Plane::new(4, 4, 4, 4).unwrap(),
                Plane::new(4, 2, 4, 2).unwrap(),
                Plane::new(4, 2, 4, 2).unwrap(),
            ],
        )
        .unwrap();
        compose_frame(&filter, &mut out_up, &top, &bot, ComposeChroma::Upconvert, true).unwrap();
        // Swapped UV: output U receives input V, output V receives input U.
        assert_eq!(out_up.planes[U_PLANE].visible_row(0).unwrap(), &[0x30; 2]);
        assert_eq!(out_up.planes[U_PLANE].visible_row(1).unwrap(), &[0xB0; 2]);
        assert_eq!(out_up.planes[U_PLANE].visible_row(2).unwrap(), &[0x30; 2]);
        assert_eq!(out_up.planes[U_PLANE].visible_row(3).unwrap(), &[0xB0; 2]);
        assert_eq!(out_up.planes[V_PLANE].visible_row(0).unwrap(), &[0x20; 2]);
        assert_eq!(out_up.planes[V_PLANE].visible_row(1).unwrap(), &[0xA0; 2]);
    }

    #[test]
    fn compose_frame_source_and_merge_rounding() {
        let i420 = VlcFourcc::from_bytes(*b"I420");
        let filter = FilterContext::new(i420, i420);

        let top = Picture::new(
            i420,
            vec![
                make_solid_plane(4, 4, 100),
                make_solid_plane(2, 2, 10),
                make_solid_plane(2, 2, 20),
            ],
        )
        .unwrap();
        let bot = Picture::new(
            i420,
            vec![
                make_solid_plane(4, 4, 200),
                make_solid_plane(2, 2, 11),
                make_solid_plane(2, 2, 40),
            ],
        )
        .unwrap();
        let mut out = Picture::new(
            i420,
            vec![
                Plane::new(4, 4, 4, 4).unwrap(),
                Plane::new(2, 2, 2, 2).unwrap(),
                Plane::new(2, 2, 2, 2).unwrap(),
            ],
        )
        .unwrap();

        compose_frame(&filter, &mut out, &top, &bot, ComposeChroma::SourceTop, false).unwrap();
        assert_eq!(out.planes[U_PLANE].pixels, vec![10; 4]);
        assert_eq!(out.planes[V_PLANE].pixels, vec![20; 4]);

        compose_frame(&filter, &mut out, &top, &bot, ComposeChroma::SourceBottom, false).unwrap();
        assert_eq!(out.planes[U_PLANE].pixels, vec![11; 4]);
        assert_eq!(out.planes[V_PLANE].pixels, vec![40; 4]);

        compose_frame(&filter, &mut out, &top, &bot, ComposeChroma::Merge, false).unwrap();
        // (10 + 11 + 1) >> 1 == 11; (20 + 40 + 1) >> 1 == 30
        assert_eq!(out.planes[U_PLANE].pixels, vec![11; 4]);
        assert_eq!(out.planes[V_PLANE].pixels, vec![30; 4]);
    }

    #[test]
    fn estimate_motion_distinguishes_block_and_field_thresholds() {
        let i420 = VlcFourcc::from_bytes(*b"I420");
        let prev = Picture::new(i420, vec![Plane::new(8, 8, 8, 8).unwrap()]).unwrap();
        let mut curr = prev.clone();

        // Identical pictures -> zero motion.
        let est_zero = estimate_num_blocks_with_motion(&prev, &curr).unwrap();
        assert_eq!(est_zero, MotionEstimate::default());

        // 4 changed pixels in row 0 (top field) and 4 in row 1 (bottom field):
        // full block hits 8 (>= 8), while each field only hits 4 (< 8).
        for x in 0..4 {
            curr.planes[0].pixels[x] = 11;
            curr.planes[0].pixels[8 + x] = 11;
        }
        let est_split = estimate_num_blocks_with_motion(&prev, &curr).unwrap();
        assert_eq!(
            est_split,
            MotionEstimate {
                total_blocks: 1,
                top_field_blocks: 0,
                bottom_field_blocks: 0,
            }
        );

        // Add 4 more changed pixels in row 2 (top field) -> top field reaches 8.
        for x in 0..4 {
            curr.planes[0].pixels[16 + x] = 11;
        }
        let est_top = estimate_num_blocks_with_motion(&prev, &curr).unwrap();
        assert_eq!(
            est_top,
            MotionEstimate {
                total_blocks: 1,
                top_field_blocks: 1,
                bottom_field_blocks: 0,
            }
        );
    }

    #[test]
    fn calculate_interlace_score_and_error_cases() {
        let y800 = VlcFourcc::from_bytes(*b"Y800");

        // Monotonic vertical gradient is progressive (comb <= 0 everywhere).
        let mut grad = Plane::new(6, 4, 6, 4).unwrap();
        for y in 0..6 {
            for x in 0..4 {
                grad.pixels[y * 4 + x] = (y * 20) as u8;
            }
        }
        let prog = Picture::new(y800, vec![grad]).unwrap();
        assert_eq!(calculate_interlace_score(&prog, &prog).unwrap(), 0);

        // Alternating 0 / 50 lines produce comb = (0 - 50) * (0 - 50) = 2500 > 100
        // on all 4 interior lines across 4 columns -> 16.
        let mut combed_plane = Plane::new(6, 4, 6, 4).unwrap();
        for y in 0..6 {
            let val = if y % 2 == 0 { 0 } else { 50 };
            for x in 0..4 {
                combed_plane.pixels[y * 4 + x] = val;
            }
        }
        let combed = Picture::new(y800, vec![combed_plane]).unwrap();
        assert_eq!(calculate_interlace_score(&combed, &combed).unwrap(), 16);

        // Mismatched plane count or visible_lines yields InvalidArg.
        let mismatch = Picture::new(y800, vec![make_solid_plane(4, 4, 0)]).unwrap();
        assert!(matches!(
            calculate_interlace_score(&combed, &mismatch),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            estimate_num_blocks_with_motion(&combed, &mismatch),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
