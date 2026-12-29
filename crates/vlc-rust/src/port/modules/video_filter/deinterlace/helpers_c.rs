//! Generic helper functions for the VLC deinterlacer.
//!
//! Pure-Rust port of `videolan/vlc`:
//! - `modules/video_filter/deinterlace/helpers.c`
//! - Companion declarations from `modules/video_filter/deinterlace/helpers.h`
//! - Generic line-blending helpers from `modules/video_filter/deinterlace/merge.c`
//!
//! Preserves upstream GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`) / `GPL-2.0-or-later` provenance:
//! Copyright (C) 2011 VLC authors and VideoLAN
//! Author: Juha Jeronen <juha.jeronen@jyu.fi>

use std::cmp::min;
use std::mem::swap;

use crate::prelude::{VlcError, VlcResult};

/// Luma plane index (`Y_PLANE` in `vlc_picture.h`).
pub const Y_PLANE: usize = 0;
/// U chroma plane index (`U_PLANE` in `vlc_picture.h`).
pub const U_PLANE: usize = 1;
/// V chroma plane index (`V_PLANE` in `vlc_picture.h`).
pub const V_PLANE: usize = 2;
/// Alpha plane index (`A_PLANE` in `vlc_picture.h`).
pub const A_PLANE: usize = 3;

/// Pixel luma/chroma difference threshold (`T = 10`) in `TestForMotionInBlock`.
pub const MOTION_PIXEL_THRESHOLD: i32 = 10;

/// Full-block motion threshold (`(8 * 8) / 8 = 8`) in `TestForMotionInBlock`.
pub const MOTION_BLOCK_THRESHOLD: i32 = 8;

/// Per-field empirical motion threshold (`8`) in `TestForMotionInBlock`.
pub const MOTION_FIELD_THRESHOLD: i32 = 8;

/// Combing threshold (`T = 100`, from Transcode 1.1.5) in `CalculateInterlaceScore`.
pub const INTERLACE_COMB_THRESHOLD: i32 = 100;

/// Field selector (`i_field` in `FieldFromPlane`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Field {
    /// Top (even-indexed) field (`i_field == 0`).
    #[default]
    Top = 0,
    /// Bottom (odd-indexed) field (`i_field == 1`).
    Bottom = 1,
}

impl TryFrom<i32> for Field {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Top),
            1 => Ok(Self::Bottom),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid field index {value}: expected 0 (top) or 1 (bottom)"
            ))),
        }
    }
}

impl TryFrom<usize> for Field {
    type Error = VlcError;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Top),
            1 => Ok(Self::Bottom),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid field index {value}: expected 0 (top) or 1 (bottom)"
            ))),
        }
    }
}

/// Chroma operation types for composing 4:2:0 frames (`compose_chroma_t` in `helpers.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ComposeChroma {
    /// Alternate line copy, like for luma (`CC_ALTLINE`).
    #[default]
    AltLine = 0,
    /// Upconvert 4:2:0 chroma fields into 4:2:2 output (`CC_UPCONVERT`).
    Upconvert = 1,
    /// Copy chroma of input top field picture (`CC_SOURCE_TOP`).
    SourceTop = 2,
    /// Copy chroma of input bottom field picture (`CC_SOURCE_BOTTOM`).
    SourceBottom = 3,
    /// Average the chroma of the input field pictures (`CC_MERGE`).
    Merge = 4,
}

/// Line-blending callback signature equivalent to VLC's `merge_cb` (`pf_merge`).
///
/// The lengths of `dst`, `src1`, and `src2` are equal to the number of bytes to blend.
pub type MergeFn = fn(&mut [u8], &[u8], &[u8]);

/// Generic 8-bit line-blending routine (`Merge8BitGeneric` in `merge.c`).
///
/// Computes `(a + b + 1) >> 1` for each byte.
pub fn merge_8bit_generic(dst: &mut [u8], src1: &[u8], src2: &[u8]) {
    let len = min(dst.len(), min(src1.len(), src2.len()));
    for i in 0..len {
        dst[i] = ((u16::from(src1[i]) + u16::from(src2[i]) + 1) >> 1) as u8;
    }
}

/// Generic 16-bit (native-endian) line-blending routine (`Merge16BitGeneric` in `merge.c`).
///
/// Computes `(a + b + 1) >> 1` for each 16-bit word (`len / 2` words).
pub fn merge_16bit_generic(dst: &mut [u8], src1: &[u8], src2: &[u8]) {
    let words = min(dst.len(), min(src1.len(), src2.len())) / 2;
    for w in 0..words {
        let idx = w * 2;
        let a = u16::from_ne_bytes([src1[idx], src1[idx + 1]]);
        let b = u16::from_ne_bytes([src2[idx], src2[idx + 1]]);
        let avg = ((u32::from(a) + u32::from(b) + 1) >> 1) as u16;
        let bytes = avg.to_ne_bytes();
        dst[idx] = bytes[0];
        dst[idx + 1] = bytes[1];
    }
}

/// Deinterlacer filter state subset required by `ComposeFrame` (`filter_sys_t`).
#[derive(Debug, Copy, Clone)]
pub struct FilterSys {
    /// Line-blending callback (`pf_merge`, invoked by the `Merge()` macro).
    pub pf_merge: MergeFn,
}

impl Default for FilterSys {
    fn default() -> Self {
        Self {
            pf_merge: merge_8bit_generic,
        }
    }
}

impl FilterSys {
    /// Creates a new `FilterSys` using the specified line-blending callback.
    pub const fn new(pf_merge: MergeFn) -> Self {
        Self { pf_merge }
    }
}

/// Single planar graphic buffer (`plane_t` in `vlc_picture.h`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Plane {
    /// Raw pixel buffer (`p_pixels`).
    pub pixels: Vec<u8>,
    /// Total number of lines including margins (`i_lines`).
    pub lines: usize,
    /// Byte stride between consecutive lines (`i_pitch`).
    pub pitch: usize,
    /// Size of a macropixel in bytes, defaults to 1 (`i_pixel_pitch`).
    pub pixel_pitch: usize,
    /// Number of visible scanlines (`i_visible_lines`).
    pub visible_lines: usize,
    /// Number of visible bytes per scanline (`i_visible_pitch`).
    pub visible_pitch: usize,
}

impl Plane {
    /// Allocates a zero-initialized plane with matching total and visible dimensions.
    pub fn new(pitch: usize, lines: usize) -> VlcResult<Self> {
        Self::with_visible(pitch, lines, pitch, lines)
    }

    /// Allocates a zero-initialized plane with explicit visible dimensions.
    pub fn with_visible(
        pitch: usize,
        lines: usize,
        visible_pitch: usize,
        visible_lines: usize,
    ) -> VlcResult<Self> {
        if visible_lines > lines {
            return Err(VlcError::InvalidArg(format!(
                "visible_lines ({visible_lines}) exceeds lines ({lines})"
            )));
        }
        if visible_pitch > pitch {
            return Err(VlcError::InvalidArg(format!(
                "visible_pitch ({visible_pitch}) exceeds pitch ({pitch})"
            )));
        }
        let size = pitch.checked_mul(lines).ok_or_else(|| {
            VlcError::InvalidArg("plane buffer size overflows usize".to_string())
        })?;
        Ok(Self {
            pixels: vec![0; size],
            lines,
            pitch,
            pixel_pitch: 1,
            visible_lines,
            visible_pitch,
        })
    }

    /// Wraps an existing pixel buffer, validating bounds against pitch and line counts.
    pub fn from_pixels(
        pixels: Vec<u8>,
        pitch: usize,
        lines: usize,
        visible_pitch: usize,
        visible_lines: usize,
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

    /// Validates that the backing buffer covers all visible lines and bytes.
    pub fn validate(&self) -> VlcResult<()> {
        self.as_view().validate()
    }

    /// Returns an immutable view over the full plane.
    pub fn as_view(&self) -> PlaneView<'_> {
        PlaneView {
            pixels: &self.pixels,
            offset: 0,
            lines: self.lines,
            pitch: self.pitch,
            pixel_pitch: self.pixel_pitch,
            visible_lines: self.visible_lines,
            visible_pitch: self.visible_pitch,
        }
    }

    /// Returns a mutable view over the full plane.
    pub fn as_view_mut(&mut self) -> PlaneViewMut<'_> {
        PlaneViewMut {
            pixels: &mut self.pixels,
            offset: 0,
            lines: self.lines,
            pitch: self.pitch,
            pixel_pitch: self.pixel_pitch,
            visible_lines: self.visible_lines,
            visible_pitch: self.visible_pitch,
        }
    }
}

/// Borrowed immutable view of a plane or field plane (`const plane_t *`).
#[derive(Debug, Copy, Clone)]
pub struct PlaneView<'a> {
    pub pixels: &'a [u8],
    pub offset: usize,
    pub lines: usize,
    pub pitch: usize,
    pub pixel_pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

impl PlaneView<'_> {
    /// Validates that every visible scanline fits within `self.pixels`.
    pub fn validate(&self) -> VlcResult<()> {
        validate_plane_layout(
            self.pixels.len(),
            self.offset,
            self.lines,
            self.pitch,
            self.visible_lines,
            self.visible_pitch,
        )
    }
}

/// Borrowed mutable view of a plane or field plane (`plane_t *`).
#[derive(Debug)]
pub struct PlaneViewMut<'a> {
    pub pixels: &'a mut [u8],
    pub offset: usize,
    pub lines: usize,
    pub pitch: usize,
    pub pixel_pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

impl PlaneViewMut<'_> {
    /// Validates that every visible scanline fits within `self.pixels`.
    pub fn validate(&self) -> VlcResult<()> {
        validate_plane_layout(
            self.pixels.len(),
            self.offset,
            self.lines,
            self.pitch,
            self.visible_lines,
            self.visible_pitch,
        )
    }
}

fn validate_plane_layout(
    buf_len: usize,
    offset: usize,
    lines: usize,
    pitch: usize,
    visible_lines: usize,
    visible_pitch: usize,
) -> VlcResult<()> {
    if visible_lines > lines {
        return Err(VlcError::InvalidArg(format!(
            "visible_lines ({visible_lines}) exceeds lines ({lines})"
        )));
    }
    if visible_lines > 0 && visible_pitch > pitch {
        return Err(VlcError::InvalidArg(format!(
            "visible_pitch ({visible_pitch}) exceeds pitch ({pitch})"
        )));
    }
    if visible_lines == 0 || visible_pitch == 0 {
        return Ok(());
    }
    let last_row_offset = (visible_lines - 1)
        .checked_mul(pitch)
        .and_then(|v| offset.checked_add(v))
        .and_then(|v| v.checked_add(visible_pitch))
        .ok_or_else(|| VlcError::InvalidArg("plane byte offset overflow".to_string()))?;
    if last_row_offset > buf_len {
        return Err(VlcError::InvalidArg(format!(
            "plane buffer too small: need {last_row_offset} bytes, have {buf_len}"
        )));
    }
    Ok(())
}

/// Planar video picture (`picture_t` subset needed by deinterlace helpers).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Picture {
    /// Image planes (`p[0..i_planes]`).
    pub planes: Vec<Plane>,
}

impl Picture {
    /// Creates a picture from a list of planes.
    pub fn new(planes: Vec<Plane>) -> Self {
        Self { planes }
    }

    /// Validates all planes in the picture.
    pub fn validate(&self) -> VlcResult<()> {
        for plane in &self.planes {
            plane.validate()?;
        }
        Ok(())
    }
}

/// Result of `test_for_motion_in_block` for a single 8x8 block.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct BlockMotionResult {
    /// `true` if the full 8x8 block met `MOTION_BLOCK_THRESHOLD` (`>= 8`).
    pub block_motion: bool,
    /// `true` if the top field lines (even `y`) met `MOTION_FIELD_THRESHOLD` (`>= 8`).
    pub top_field_motion: bool,
    /// `true` if the bottom field lines (odd `y`) met `MOTION_FIELD_THRESHOLD` (`>= 8`).
    pub bottom_field_motion: bool,
}

/// Result of `estimate_num_blocks_with_motion` across all planes of two pictures.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MotionEstimate {
    /// Number of 8x8 blocks with full-block motion across all planes.
    pub total_blocks: usize,
    /// Number of 8x8 blocks where the top field had motion across all planes.
    pub top_field_blocks: usize,
    /// Number of 8x8 blocks where the bottom field had motion across all planes.
    pub bottom_field_blocks: usize,
}

/// Converts a full-frame `PlaneView` into a field `PlaneView` (`FieldFromPlane`).
///
/// The underlying pixel data is shared without copying; line counts are halved,
/// pitch is doubled, and for `Field::Bottom` the byte offset advances by one
/// source scanline (`src.pitch`).
pub fn field_from_plane<'a>(src: PlaneView<'a>, field: Field) -> VlcResult<PlaneView<'a>> {
    src.validate()?;
    let pitch = src
        .pitch
        .checked_mul(2)
        .ok_or_else(|| VlcError::InvalidArg("field pitch overflows usize".to_string()))?;
    let offset = match field {
        Field::Top => src.offset,
        Field::Bottom => src
            .offset
            .checked_add(src.pitch)
            .ok_or_else(|| VlcError::InvalidArg("field offset overflows usize".to_string()))?,
    };
    let dst = PlaneView {
        pixels: src.pixels,
        offset,
        lines: src.lines / 2,
        pitch,
        pixel_pitch: src.pixel_pitch,
        visible_lines: src.visible_lines / 2,
        visible_pitch: src.visible_pitch,
    };
    dst.validate()?;
    Ok(dst)
}

/// Mutable counterpart of `field_from_plane` (`FieldFromPlane` for destination planes).
pub fn field_from_plane_mut<'a>(
    src: PlaneViewMut<'a>,
    field: Field,
) -> VlcResult<PlaneViewMut<'a>> {
    src.validate()?;
    let pitch = src
        .pitch
        .checked_mul(2)
        .ok_or_else(|| VlcError::InvalidArg("field pitch overflows usize".to_string()))?;
    let offset = match field {
        Field::Top => src.offset,
        Field::Bottom => src
            .offset
            .checked_add(src.pitch)
            .ok_or_else(|| VlcError::InvalidArg("field offset overflows usize".to_string()))?,
    };
    let dst = PlaneViewMut {
        pixels: src.pixels,
        offset,
        lines: src.lines / 2,
        pitch,
        pixel_pitch: src.pixel_pitch,
        visible_lines: src.visible_lines / 2,
        visible_pitch: src.visible_pitch,
    };
    dst.validate()?;
    Ok(dst)
}

/// Copies the compatible visible rectangle of pixels from `src` to `dst` (`plane_CopyPixels`).
pub fn plane_copy_pixels(dst: &mut PlaneViewMut<'_>, src: &PlaneView<'_>) -> VlcResult<()> {
    dst.validate()?;
    src.validate()?;
    let width = min(dst.visible_pitch, src.visible_pitch);
    let height = min(dst.visible_lines, src.visible_lines);
    if width == 0 || height == 0 {
        return Ok(());
    }
    for y in 0..height {
        let src_start = src.offset + y * src.pitch;
        let dst_start = dst.offset + y * dst.pitch;
        dst.pixels[dst_start..dst_start + width]
            .copy_from_slice(&src.pixels[src_start..src_start + width]);
    }
    Ok(())
}

/// Estimates whether there is motion in an 8x8 block on one plane between two images
/// (`TestForMotionInBlock`).
///
/// The block as a whole and its top/bottom fields (even/odd `y`) are evaluated
/// separately. Assumes the block starts on an even-numbered line (top field).
pub fn test_for_motion_in_block(
    prev_pixels: &[u8],
    curr_pixels: &[u8],
    pitch_prev: usize,
    pitch_curr: usize,
) -> VlcResult<BlockMotionResult> {
    let min_prev = 7usize
        .checked_mul(pitch_prev)
        .and_then(|v| v.checked_add(8))
        .ok_or_else(|| VlcError::InvalidArg("prev block stride overflow".to_string()))?;
    let min_curr = 7usize
        .checked_mul(pitch_curr)
        .and_then(|v| v.checked_add(8))
        .ok_or_else(|| VlcError::InvalidArg("curr block stride overflow".to_string()))?;
    if prev_pixels.len() < min_prev || curr_pixels.len() < min_curr {
        return Err(VlcError::InvalidArg(
            "8x8 block extends past plane buffer".to_string(),
        ));
    }

    let mut motion: i32 = 0;
    let mut top_motion: i32 = 0;
    let mut bot_motion: i32 = 0;

    for y in 0..8 {
        let pp = &prev_pixels[y * pitch_prev..y * pitch_prev + 8];
        let pc = &curr_pixels[y * pitch_curr..y * pitch_curr + 8];
        let mut score: i32 = 0;
        for x in 0..8 {
            let diff = (i32::from(pc[x]) - i32::from(pp[x])).abs();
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

    Ok(BlockMotionResult {
        block_motion: motion >= MOTION_BLOCK_THRESHOLD,
        top_field_motion: top_motion >= MOTION_FIELD_THRESHOLD,
        bottom_field_motion: bot_motion >= MOTION_FIELD_THRESHOLD,
    })
}

/// Composes a frame from the given field pair (`ComposeFrame`).
///
/// Extracts the top field from `inpic_top` and the bottom field from
/// `inpic_bottom`, handling 4:2:0 chroma according to `output_chroma` and
/// optionally swapping U/V during 4:2:0 -> 4:2:2 upconversion.
pub fn compose_frame(
    sys: &FilterSys,
    outpic: &mut Picture,
    inpic_top: &Picture,
    inpic_bottom: &Picture,
    output_chroma: ComposeChroma,
    swapped_uv_conversion: bool,
) -> VlcResult<()> {
    inpic_top.validate()?;
    inpic_bottom.validate()?;
    outpic.validate()?;

    let num_planes = inpic_top.planes.len();
    if inpic_bottom.planes.len() != num_planes {
        return Err(VlcError::InvalidArg(format!(
            "plane count mismatch between top ({num_planes}) and bottom ({}) input pictures",
            inpic_bottom.planes.len()
        )));
    }
    if outpic.planes.len() < num_planes {
        return Err(VlcError::InvalidArg(format!(
            "output picture has {} planes, need at least {num_planes}",
            outpic.planes.len()
        )));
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
            return Err(VlcError::InvalidArg(format!(
                "output plane index {out_plane_idx} out of range (len {})",
                outpic.planes.len()
            )));
        }

        if !is_chroma_plane || output_chroma == ComposeChroma::AltLine {
            // Alternating line copy: luma, 4:2:2 chroma, or 4:2:0 with CC_ALTLINE.
            {
                let mut dst_top = field_from_plane_mut(
                    outpic.planes[out_plane_idx].as_view_mut(),
                    Field::Top,
                )?;
                let src_top =
                    field_from_plane(inpic_top.planes[plane_idx].as_view(), Field::Top)?;
                plane_copy_pixels(&mut dst_top, &src_top)?;
            }
            {
                let mut dst_bottom = field_from_plane_mut(
                    outpic.planes[out_plane_idx].as_view_mut(),
                    Field::Bottom,
                )?;
                let src_bottom =
                    field_from_plane(inpic_bottom.planes[plane_idx].as_view(), Field::Bottom)?;
                plane_copy_pixels(&mut dst_bottom, &src_bottom)?;
            }
        } else {
            match output_chroma {
                ComposeChroma::Upconvert => {
                    // Upconverting copy: 4:2:0 field chroma -> 4:2:2 output lines.
                    {
                        let mut dst_top = field_from_plane_mut(
                            outpic.planes[out_plane_idx].as_view_mut(),
                            Field::Top,
                        )?;
                        let src_top = inpic_top.planes[plane_idx].as_view();
                        plane_copy_pixels(&mut dst_top, &src_top)?;
                    }
                    {
                        let mut dst_bottom = field_from_plane_mut(
                            outpic.planes[out_plane_idx].as_view_mut(),
                            Field::Bottom,
                        )?;
                        let src_bottom = inpic_bottom.planes[plane_idx].as_view();
                        plane_copy_pixels(&mut dst_bottom, &src_bottom)?;
                    }
                }
                ComposeChroma::SourceTop => {
                    let mut dst = outpic.planes[out_plane_idx].as_view_mut();
                    let src = inpic_top.planes[plane_idx].as_view();
                    plane_copy_pixels(&mut dst, &src)?;
                }
                ComposeChroma::SourceBottom => {
                    let mut dst = outpic.planes[out_plane_idx].as_view_mut();
                    let src = inpic_bottom.planes[plane_idx].as_view();
                    plane_copy_pixels(&mut dst, &src)?;
                }
                ComposeChroma::Merge => {
                    let top_plane = &inpic_top.planes[plane_idx];
                    let bot_plane = &inpic_bottom.planes[plane_idx];
                    let out_plane = &mut outpic.planes[out_plane_idx];

                    let lines = out_plane.visible_lines;
                    if top_plane.visible_lines < lines || bot_plane.visible_lines < lines {
                        return Err(VlcError::InvalidArg(format!(
                            "CC_MERGE chroma plane {plane_idx} input lines ({}, {}) smaller than output ({lines})",
                            top_plane.visible_lines, bot_plane.visible_lines
                        )));
                    }
                    let w = min(
                        min(top_plane.visible_pitch, bot_plane.visible_pitch),
                        out_plane.visible_pitch,
                    );
                    if w > 0 && lines > 0 {
                        for y in 0..lines {
                            let out_off = y * out_plane.pitch;
                            let top_off = y * top_plane.pitch;
                            let bot_off = y * bot_plane.pitch;
                            (sys.pf_merge)(
                                &mut out_plane.pixels[out_off..out_off + w],
                                &top_plane.pixels[top_off..top_off + w],
                                &bot_plane.pixels[bot_off..bot_off + w],
                            );
                        }
                    }
                }
                ComposeChroma::AltLine => {}
            }
        }
    }

    Ok(())
}

/// Estimates the number of 8x8 blocks that have motion between `prev` and `curr`
/// (`EstimateNumBlocksWithMotion`).
///
/// Motion in each plane counts separately and is summed across all planes.
/// Trailing partial pixels/lines smaller than 8x8 are ignored.
pub fn estimate_num_blocks_with_motion(
    prev: &Picture,
    curr: &Picture,
) -> VlcResult<MotionEstimate> {
    prev.validate()?;
    curr.validate()?;

    if prev.planes.len() != curr.planes.len() {
        return Err(VlcError::InvalidArg(format!(
            "plane count mismatch: prev={}, curr={}",
            prev.planes.len(),
            curr.planes.len()
        )));
    }

    let mut total_blocks: usize = 0;
    let mut top_field_blocks: usize = 0;
    let mut bottom_field_blocks: usize = 0;

    for (plane_idx, (prev_plane, curr_plane)) in
        prev.planes.iter().zip(curr.planes.iter()).enumerate()
    {
        if prev_plane.visible_lines != curr_plane.visible_lines {
            return Err(VlcError::InvalidArg(format!(
                "visible_lines mismatch on plane {plane_idx}: {} vs {}",
                prev_plane.visible_lines, curr_plane.visible_lines
            )));
        }

        let pitch_prev = prev_plane.pitch;
        let pitch_curr = curr_plane.pitch;

        let mby = prev_plane.visible_lines / 8;
        let w = min(prev_plane.visible_pitch, curr_plane.visible_pitch);
        let mbx = w / 8;

        for by in 0..mby {
            let row_prev = by * 8 * pitch_prev;
            let row_curr = by * 8 * pitch_curr;
            for bx in 0..mbx {
                let res = test_for_motion_in_block(
                    &prev_plane.pixels[row_prev + bx * 8..],
                    &curr_plane.pixels[row_curr + bx * 8..],
                    pitch_prev,
                    pitch_curr,
                )?;
                if res.block_motion {
                    total_blocks += 1;
                }
                if res.top_field_motion {
                    top_field_blocks += 1;
                }
                if res.bottom_field_motion {
                    bottom_field_blocks += 1;
                }
            }
        }
    }

    Ok(MotionEstimate {
        total_blocks,
        top_field_blocks,
        bottom_field_blocks,
    })
}

/// Estimates "how much interlaced" the given field pair is (`CalculateInterlaceScore`).
///
/// Uses Gunnar Thalin's comb metric from Transcode 1.1.5's IVTC filter:
/// `(P - C) * (N - C) > INTERLACE_COMB_THRESHOLD` across every interior scanline
/// (`1 .. visible_lines - 1`) and every plane without subsampling.
pub fn calculate_interlace_score(pic_top: &Picture, pic_bot: &Picture) -> VlcResult<usize> {
    pic_top.validate()?;
    pic_bot.validate()?;

    if pic_top.planes.len() != pic_bot.planes.len() {
        return Err(VlcError::InvalidArg(format!(
            "plane count mismatch: top={}, bot={}",
            pic_top.planes.len(),
            pic_bot.planes.len()
        )));
    }

    let mut score: usize = 0;

    for (plane_idx, (top_plane, bot_plane)) in
        pic_top.planes.iter().zip(pic_bot.planes.iter()).enumerate()
    {
        if top_plane.visible_lines != bot_plane.visible_lines {
            return Err(VlcError::InvalidArg(format!(
                "visible_lines mismatch on plane {plane_idx}: {} vs {}",
                top_plane.visible_lines, bot_plane.visible_lines
            )));
        }

        let visible_lines = top_plane.visible_lines;
        if visible_lines < 3 {
            continue;
        }
        let last_y = visible_lines - 1;
        let w = min(top_plane.visible_pitch, bot_plane.visible_pitch);
        if w == 0 {
            continue;
        }

        // At y = 1 (odd line), current line comes from pic_bot and neighbours from pic_top.
        let mut cur = bot_plane;
        let mut ngh = top_plane;

        for y in 1..last_y {
            let p_c = &cur.pixels[y * cur.pitch..y * cur.pitch + w];
            let p_p = &ngh.pixels[(y - 1) * ngh.pitch..(y - 1) * ngh.pitch + w];
            let p_n = &ngh.pixels[(y + 1) * ngh.pitch..(y + 1) * ngh.pitch + w];

            for ((&c, &p), &n) in p_c.iter().zip(p_p.iter()).zip(p_n.iter()) {
                let c = i32::from(c);
                let p = i32::from(p);
                let n = i32::from(n);
                let comb = (p - c) * (n - c);
                if comb > INTERLACE_COMB_THRESHOLD {
                    score += 1;
                }
            }

            // Now the other field - swap current and neighbour pictures.
            swap(&mut cur, &mut ngh);
        }
    }

    Ok(score)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill_plane_rows(pitch: usize, rows: &[&[u8]]) -> Plane {
        let mut plane = Plane::with_visible(pitch, rows.len(), rows[0].len(), rows.len())
            .expect("valid plane dimensions");
        for (y, row) in rows.iter().enumerate() {
            let start = y * pitch;
            plane.pixels[start..start + row.len()].copy_from_slice(row);
        }
        plane
    }

    #[test]
    fn test_compose_frame_altline_interleaves_fields() {
        let top_y = fill_plane_rows(
            4,
            &[&[10, 10, 10, 10], &[11, 11, 11, 11], &[12, 12, 12, 12], &[13, 13, 13, 13]],
        );
        let bot_y = fill_plane_rows(
            4,
            &[&[20, 20, 20, 20], &[21, 21, 21, 21], &[22, 22, 22, 22], &[23, 23, 23, 23]],
        );
        let top_u = fill_plane_rows(2, &[&[30, 30], &[31, 31]]);
        let bot_u = fill_plane_rows(2, &[&[40, 40], &[41, 41]]);
        let top_v = fill_plane_rows(2, &[&[50, 50], &[51, 51]]);
        let bot_v = fill_plane_rows(2, &[&[60, 60], &[61, 61]]);

        let in_top = Picture::new(vec![top_y, top_u, top_v]);
        let in_bot = Picture::new(vec![bot_y, bot_u, bot_v]);
        let mut out = Picture::new(vec![
            Plane::new(4, 4).unwrap(),
            Plane::new(2, 2).unwrap(),
            Plane::new(2, 2).unwrap(),
        ]);

        compose_frame(
            &FilterSys::default(),
            &mut out,
            &in_top,
            &in_bot,
            ComposeChroma::AltLine,
            false,
        )
        .unwrap();

        assert_eq!(
            out.planes[Y_PLANE].pixels,
            vec![10, 10, 10, 10, 21, 21, 21, 21, 12, 12, 12, 12, 23, 23, 23, 23]
        );
        assert_eq!(out.planes[U_PLANE].pixels, vec![30, 30, 41, 41]);
        assert_eq!(out.planes[V_PLANE].pixels, vec![50, 50, 61, 61]);
    }

    #[test]
    fn test_compose_frame_upconvert_swapped_uv_and_merge() {
        let top_y = fill_plane_rows(2, &[&[1, 1], &[2, 2], &[3, 3], &[4, 4]]);
        let bot_y = fill_plane_rows(2, &[&[5, 5], &[6, 6], &[7, 7], &[8, 8]]);
        let top_u = fill_plane_rows(2, &[&[10, 12], &[14, 16]]);
        let bot_u = fill_plane_rows(2, &[&[21, 23], &[25, 27]]);
        let top_v = fill_plane_rows(2, &[&[100, 101], &[102, 103]]);
        let bot_v = fill_plane_rows(2, &[&[200, 201], &[202, 203]]);

        let in_top = Picture::new(vec![top_y, top_u, top_v]);
        let in_bot = Picture::new(vec![bot_y, bot_u, bot_v]);

        // Upconvert 4:2:0 -> 4:2:2 with swapped_uv_conversion = true.
        let mut out_up = Picture::new(vec![
            Plane::new(2, 4).unwrap(),
            Plane::new(2, 4).unwrap(),
            Plane::new(2, 4).unwrap(),
        ]);
        compose_frame(
            &FilterSys::default(),
            &mut out_up,
            &in_top,
            &in_bot,
            ComposeChroma::Upconvert,
            true,
        )
        .unwrap();
        // U plane in output received V planes interleaved, V received U planes interleaved.
        assert_eq!(out_up.planes[U_PLANE].pixels, vec![100, 101, 200, 201, 102, 103, 202, 203]);
        assert_eq!(out_up.planes[V_PLANE].pixels, vec![10, 12, 21, 23, 14, 16, 25, 27]);

        // Merge 4:2:0 chroma: (10+21+1)>>1 = 16, (12+23+1)>>1 = 18, etc.
        let mut out_merge = Picture::new(vec![
            Plane::new(2, 4).unwrap(),
            Plane::new(2, 2).unwrap(),
            Plane::new(2, 2).unwrap(),
        ]);
        compose_frame(
            &FilterSys::default(),
            &mut out_merge,
            &in_top,
            &in_bot,
            ComposeChroma::Merge,
            false,
        )
        .unwrap();
        assert_eq!(out_merge.planes[U_PLANE].pixels, vec![16, 18, 20, 22]);
        assert_eq!(out_merge.planes[V_PLANE].pixels, vec![150, 151, 152, 153]);
    }

    #[test]
    fn test_motion_in_block_and_estimate() {
        let prev_plane = Plane::new(16, 8).unwrap();
        let mut curr_plane = Plane::new(16, 8).unwrap();

        // Block 0 (x in 0..8): 4 pixels in top field (y=0) and 4 pixels in bottom field (y=1)
        // differ by 11 (> T=10). Total = 8 >= 8, but each field has 4 < 8.
        for x in 0..4 {
            curr_plane.pixels[x] = 11;
            curr_plane.pixels[16 + x] = 11;
        }
        // Block 1 (x in 8..16): 8 pixels in top field (y=0) differ by 11 (> 10).
        // Total = 8 >= 8, top_field = 8 >= 8, bottom_field = 0 < 8.
        for x in 8..16 {
            curr_plane.pixels[x] = 11;
        }

        let b0 = test_for_motion_in_block(&prev_plane.pixels, &curr_plane.pixels, 16, 16).unwrap();
        assert_eq!(
            b0,
            BlockMotionResult {
                block_motion: true,
                top_field_motion: false,
                bottom_field_motion: false,
            }
        );

        let b1 = test_for_motion_in_block(
            &prev_plane.pixels[8..],
            &curr_plane.pixels[8..],
            16,
            16,
        )
        .unwrap();
        assert_eq!(
            b1,
            BlockMotionResult {
                block_motion: true,
                top_field_motion: true,
                bottom_field_motion: false,
            }
        );

        let prev = Picture::new(vec![prev_plane]);
        let curr = Picture::new(vec![curr_plane]);
        let est = estimate_num_blocks_with_motion(&prev, &curr).unwrap();
        assert_eq!(
            est,
            MotionEstimate {
                total_blocks: 2,
                top_field_blocks: 1,
                bottom_field_blocks: 0,
            }
        );
    }

    #[test]
    fn test_calculate_interlace_score() {
        // Identical progressive frame -> comb <= 0 everywhere -> score 0.
        let prog = Picture::new(vec![fill_plane_rows(
            4,
            &[&[10, 10, 10, 10], &[20, 20, 20, 20], &[30, 30, 30, 30], &[40, 40, 40, 40]],
        )]);
        assert_eq!(calculate_interlace_score(&prog, &prog).unwrap(), 0);

        // Interlaced combing: top field rows = 0, bottom field rows = 20 -> (0-20)*(0-20) = 400 > 100
        // and at y=2: (20-0)*(20-0) = 400 > 100 across 4 pixels * 2 interior lines = 8.
        let top = Picture::new(vec![fill_plane_rows(
            4,
            &[&[0, 0, 0, 0], &[0, 0, 0, 0], &[0, 0, 0, 0], &[0, 0, 0, 0]],
        )]);
        let bot = Picture::new(vec![fill_plane_rows(
            4,
            &[&[20, 20, 20, 20], &[20, 20, 20, 20], &[20, 20, 20, 20], &[20, 20, 20, 20]],
        )]);
        assert_eq!(calculate_interlace_score(&top, &bot).unwrap(), 8);

        // Mismatched plane counts return InvalidArg error.
        let two_planes = Picture::new(vec![Plane::new(4, 4).unwrap(), Plane::new(4, 4).unwrap()]);
        assert!(calculate_interlace_score(&top, &two_planes).is_err());
    }

    #[test]
    fn test_merge_16bit_generic_rounding() {
        let mut dst = [0u8; 4];
        let mut s1 = [0u8; 4];
        let mut s2 = [0u8; 4];
        s1[0..2].copy_from_slice(&100u16.to_ne_bytes());
        s2[0..2].copy_from_slice(&101u16.to_ne_bytes());
        s1[2..4].copy_from_slice(&65535u16.to_ne_bytes());
        s2[2..4].copy_from_slice(&65535u16.to_ne_bytes());

        merge_16bit_generic(&mut dst, &s1, &s2);
        assert_eq!(u16::from_ne_bytes([dst[0], dst[1]]), 101);
        assert_eq!(u16::from_ne_bytes([dst[2], dst[3]]), 65535);
    }
}
