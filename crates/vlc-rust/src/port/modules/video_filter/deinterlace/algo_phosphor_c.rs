//! Pure-Rust port of `videolan/vlc` `modules/video_filter/deinterlace/algo_phosphor.c`
//! (and matching declarations from `modules/video_filter/deinterlace/algo_phosphor.h`).
//!
//! Copyright (C) 2011 VLC authors and VideoLAN
//! Original author: Juha Jeronen <juha.jeronen@jyu.fi>
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (`LGPL-2.1-or-later`).
//!
//! Implements the "Phosphor" framerate-doubling CRT TV simulator deinterlace
//! algorithm, including field dimming (`darken_field`) to model CRT phosphor
//! light output decay, 4:2:0 chroma composition modes, and soft field repeat.

use crate::prelude::*;

/// Luma plane index (`Y_PLANE`).
pub const Y_PLANE: usize = 0;
/// U chroma plane index (`U_PLANE`).
pub const U_PLANE: usize = 1;
/// V chroma plane index (`V_PLANE`).
pub const V_PLANE: usize = 2;

/// Input frame history buffer depth (`HISTORY_SIZE` in `common.h`).
pub const HISTORY_SIZE: usize = 3;

/// YV12 four-character codec identifier (`VLC_CODEC_YV12`).
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");

/// Valid Phosphor 4:2:0 chroma handling modes (`phosphor_chroma_t`).
///
/// Value `0` is reserved because VLC `var_GetInteger()` returns `0` on error.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum PhosphorChroma {
    #[default]
    Latest = 1,
    AltLine = 2,
    Blend = 3,
    Upconvert = 4,
}

impl PhosphorChroma {
    /// Converts a VLC configuration integer into [`PhosphorChroma`].
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            1 => Some(Self::Latest),
            2 => Some(Self::AltLine),
            3 => Some(Self::Blend),
            4 => Some(Self::Upconvert),
            _ => None,
        }
    }

    /// Returns the human-readable configuration label for this mode.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Latest => "Latest",
            Self::AltLine => "AltLine",
            Self::Blend => "Blend",
            Self::Upconvert => "Upconvert",
        }
    }
}

/// Phosphor 4:2:0 chroma handling modes (`phosphor_chroma_list[]`).
pub const PHOSPHOR_CHROMA_LIST: [PhosphorChroma; 4] = [
    PhosphorChroma::Latest,
    PhosphorChroma::AltLine,
    PhosphorChroma::Blend,
    PhosphorChroma::Upconvert,
];

/// User labels for Phosphor 4:2:0 chroma handling modes (`phosphor_chroma_list_text[]`).
pub const PHOSPHOR_CHROMA_LIST_TEXT: [&str; 4] = ["Latest", "AltLine", "Blend", "Upconvert"];

/// Phosphor dimmer strengths (`phosphor_dimmer_list[]`).
///
/// Note: in VLC config items `1..=4` map to `"Off"`, `"Low"`, `"Medium"`, `"High"`,
/// while `PhosphorSys::i_dimmer_strength` uses `0` for Off and `1..=3` for Low/Medium/High.
pub const PHOSPHOR_DIMMER_LIST: [i32; 4] = [1, 2, 3, 4];

/// User labels for Phosphor dimmer strengths (`phosphor_dimmer_list_text[]`).
pub const PHOSPHOR_DIMMER_LIST_TEXT: [&str; 4] = ["Off", "Low", "Medium", "High"];

/// Chroma operation types for composing 4:2:0 frames (`compose_chroma_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ComposeChroma {
    AltLine,
    Upconvert,
    SourceTop,
    SourceBottom,
    Merge,
}

/// Single picture plane (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

impl Plane {
    /// Creates a zero-initialized plane with the given geometry.
    pub fn new(lines: usize, pitch: usize, visible_lines: usize, visible_pitch: usize) -> Self {
        Self::filled(lines, pitch, visible_lines, visible_pitch, 0)
    }

    /// Creates a plane filled with a constant byte value.
    pub fn filled(
        lines: usize,
        pitch: usize,
        visible_lines: usize,
        visible_pitch: usize,
        value: u8,
    ) -> Self {
        let len = lines.saturating_mul(pitch);
        Self {
            pixels: vec![value; len],
            lines,
            pitch,
            visible_lines: visible_lines.min(lines),
            visible_pitch: visible_pitch.min(pitch),
        }
    }

    #[inline]
    fn row_range(&self, line: usize, width: usize) -> VlcResult<std::ops::Range<usize>> {
        let start = line
            .checked_mul(self.pitch)
            .ok_or_else(|| VlcError::InvalidArg("plane row offset overflow".to_string()))?;
        let end = start
            .checked_add(width)
            .ok_or_else(|| VlcError::InvalidArg("plane row end overflow".to_string()))?;
        if end > self.pixels.len() {
            return Err(VlcError::InvalidArg(format!(
                "plane buffer too small: need {end} bytes, have {}",
                self.pixels.len()
            )));
        }
        Ok(start..end)
    }
}

/// Video picture buffer (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Picture {
    pub planes: Vec<Plane>,
}

impl Picture {
    /// Creates a picture from its constituent planes.
    pub fn new(planes: Vec<Plane>) -> Self {
        Self { planes }
    }
}

/// Subsampling ratios for a single plane in `vlc_chroma_description_t`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct ChromaPlaneDesc {
    pub w: VlcRational,
    pub h: VlcRational,
}

/// Chroma layout descriptor (`vlc_chroma_description_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChromaDescription {
    pub plane_count: usize,
    pub p: [ChromaPlaneDesc; 4],
}

impl ChromaDescription {
    /// Standard 4:2:0 planar YUV description (luma 1:1, chroma 1:2 horizontally and vertically).
    pub const fn yuv_420() -> Self {
        let full = ChromaPlaneDesc {
            w: VlcRational::new(1, 1),
            h: VlcRational::new(1, 1),
        };
        let half = ChromaPlaneDesc {
            w: VlcRational::new(1, 2),
            h: VlcRational::new(1, 2),
        };
        let empty = ChromaPlaneDesc {
            w: VlcRational::new(0, 1),
            h: VlcRational::new(0, 1),
        };
        Self {
            plane_count: 3,
            p: [full, half, half, empty],
        }
    }

    /// Standard 4:2:2 planar YUV description (luma 1:1, chroma 1:2 horizontally, 1:1 vertically).
    pub const fn yuv_422() -> Self {
        let full = ChromaPlaneDesc {
            w: VlcRational::new(1, 1),
            h: VlcRational::new(1, 1),
        };
        let half_w = ChromaPlaneDesc {
            w: VlcRational::new(1, 2),
            h: VlcRational::new(1, 1),
        };
        let empty = ChromaPlaneDesc {
            w: VlcRational::new(0, 1),
            h: VlcRational::new(0, 1),
        };
        Self {
            plane_count: 3,
            p: [full, half_w, half_w, empty],
        }
    }

    /// Returns `true` when U and V planes are vertically subsampled 2:1 (4:2:0-like).
    #[inline]
    pub const fn is_420_like(&self) -> bool {
        self.plane_count >= 3
            && 2 * self.p[1].h.num == self.p[1].h.den
            && 2 * self.p[2].h.num == self.p[2].h.den
    }

    /// Returns `true` when U and V planes have full vertical resolution (independent field chromas).
    #[inline]
    pub const fn has_independent_field_chroma(&self) -> bool {
        self.plane_count >= 3
            && self.p[1].h.num == self.p[1].h.den
            && self.p[2].h.num == self.p[2].h.den
    }
}

/// Algorithm-specific state for Phosphor (`phosphor_sys_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct PhosphorSys {
    pub i_chroma_for_420: PhosphorChroma,
    pub i_dimmer_strength: i32,
}

impl Default for PhosphorSys {
    fn default() -> Self {
        Self {
            i_chroma_for_420: PhosphorChroma::Latest,
            i_dimmer_strength: 1,
        }
    }
}

/// Deinterlacer history context (`struct deinterlace_ctx`).
#[derive(Debug, Clone, Default)]
pub struct DeinterlaceContext {
    pub pp_history: [Option<Picture>; HISTORY_SIZE],
}

/// Top-level deinterlace subsystem state (`filter_sys_t`).
#[derive(Debug, Clone)]
pub struct FilterSys {
    pub chroma: ChromaDescription,
    pub context: DeinterlaceContext,
    pub phosphor: PhosphorSys,
}

/// Filter instance state needed by `RenderPhosphor` (`filter_t`).
#[derive(Debug, Clone)]
pub struct PhosphorFilter {
    pub in_chroma: VlcFourcc,
    pub sys: FilterSys,
}

/// Dims (darkens) the specified field (`0` = top, `1` = bottom) of `dst` in-place
/// by dividing luma (and optionally chroma centered around `128`) by `2^i_strength`.
///
/// Mirrors `DarkenField()` in `modules/video_filter/deinterlace/algo_phosphor.c`.
///
/// - `i_field`: `0` = top field (even lines), `1` = bottom field (odd lines).
/// - `i_strength`: `1`, `2`, or `3` (division by 2, 4, or 8).
/// - `process_chroma`: `true` for 4:2:2 (independent field chromas), `false` for 4:2:0.
pub fn darken_field(
    dst: &mut Picture,
    i_field: i32,
    i_strength: i32,
    process_chroma: bool,
) -> VlcResult<()> {
    if i_field != 0 && i_field != 1 {
        return Err(VlcError::InvalidArg(format!(
            "i_field must be 0 or 1, got {i_field}"
        )));
    }
    if !(1..=3).contains(&i_strength) {
        return Err(VlcError::InvalidArg(format!(
            "i_strength must be in 1..=3, got {i_strength}"
        )));
    }
    if dst.planes.is_empty() {
        return Err(VlcError::InvalidArg(
            "destination picture has no planes".to_string(),
        ));
    }

    let shift = i_strength as u32;
    // Bitwise ANDing with this clears the `i_strength` highest bits of each byte.
    let remove_high_u8: u8 = 0xFFu8 >> shift;
    let remove_high_u64: u64 = (remove_high_u8 as u64).wrapping_mul(0x0101_0101_0101_0101u64);

    // Process luma: shift + bitwise AND, vectorized in 64-bit chunks with byte remainder.
    {
        let plane = &mut dst.planes[Y_PLANE];
        let w = plane.visible_pitch;
        let start_line = if i_field == 1 { 1 } else { 0 };
        let visible_lines = plane.visible_lines;

        let mut line = start_line;
        while line < visible_lines {
            let range = plane.row_range(line, w)?;
            let row = &mut plane.pixels[range];
            let (chunks, remainder) = row.split_at_mut(w - (w % 8));

            for chunk in chunks.chunks_exact_mut(8) {
                let mut bytes = [0u8; 8];
                bytes.copy_from_slice(chunk);
                let word = u64::from_ne_bytes(bytes);
                let darkened = (word >> shift) & remove_high_u64;
                chunk.copy_from_slice(&darkened.to_ne_bytes());
            }

            for px in remainder {
                *px = (*px >> shift) & remove_high_u8;
            }

            line += 2;
        }
    }

    // Process chroma if the field chromas are independent.
    // Origin (black) is at YUV = (0, 128, 128) in uint8 format.
    if process_chroma {
        let divisor = 1i32 << shift;
        for plane in dst.planes.iter_mut().skip(Y_PLANE + 1) {
            let w = plane.visible_pitch;
            let start_line = if i_field == 1 { 1 } else { 0 };
            let visible_lines = plane.visible_lines;

            let mut line = start_line;
            while line < visible_lines {
                let range = plane.row_range(line, w)?;
                for px in &mut plane.pixels[range] {
                    // Preserve C signed truncation toward zero around 128.
                    *px = (128 + ((*px as i32 - 128) / divisor)) as u8;
                }
                line += 2;
            }
        }
    }

    Ok(())
}

/// Copies lines from `src` (starting at `src_start_line`, stepping by `src_step`)
/// into `dst` (starting at `dst_start_line`, stepping by `dst_step`).
fn copy_strided_lines(
    dst: &mut Plane,
    dst_start_line: usize,
    dst_step: usize,
    src: &Plane,
    src_start_line: usize,
    src_step: usize,
) -> VlcResult<()> {
    let w = dst.visible_pitch.min(src.visible_pitch);
    let mut dy = dst_start_line;
    let mut sy = src_start_line;

    while dy < dst.visible_lines && sy < src.visible_lines {
        let dst_range = dst.row_range(dy, w)?;
        let src_range = src.row_range(sy, w)?;
        dst.pixels[dst_range].copy_from_slice(&src.pixels[src_range]);
        dy += dst_step;
        sy += src_step;
    }

    Ok(())
}

/// Composes a frame from the given top and bottom field source pictures.
///
/// Mirrors `ComposeFrame()` in `modules/video_filter/deinterlace/helpers.c`
/// so `render_phosphor` operates self-contained without cross-module dependencies.
pub fn compose_frame(
    dst: &mut Picture,
    in_top: &Picture,
    in_bottom: &Picture,
    output_chroma: ComposeChroma,
    swapped_uv_conversion: bool,
) -> VlcResult<()> {
    if in_top.planes.len() != in_bottom.planes.len() {
        return Err(VlcError::InvalidArg(
            "top and bottom input pictures have differing plane counts".to_string(),
        ));
    }
    if dst.planes.len() < in_top.planes.len() {
        return Err(VlcError::InvalidArg(
            "destination picture has fewer planes than input".to_string(),
        ));
    }

    let upconvert_chroma = output_chroma == ComposeChroma::Upconvert;

    for i_plane in 0..in_top.planes.len() {
        let is_chroma_plane = i_plane == U_PLANE || i_plane == V_PLANE;
        let i_out_plane = if is_chroma_plane && upconvert_chroma && swapped_uv_conversion {
            if i_plane == U_PLANE {
                V_PLANE
            } else {
                U_PLANE
            }
        } else {
            i_plane
        };

        if i_out_plane >= dst.planes.len() {
            return Err(VlcError::InvalidArg(format!(
                "destination plane index {i_out_plane} out of bounds"
            )));
        }

        let src_top = &in_top.planes[i_plane];
        let src_bot = &in_bottom.planes[i_plane];
        let dst_plane = &mut dst.planes[i_out_plane];

        if !is_chroma_plane || output_chroma == ComposeChroma::AltLine {
            copy_strided_lines(dst_plane, 0, 2, src_top, 0, 2)?;
            copy_strided_lines(dst_plane, 1, 2, src_bot, 1, 2)?;
        } else {
            match output_chroma {
                ComposeChroma::Upconvert => {
                    copy_strided_lines(dst_plane, 0, 2, src_top, 0, 1)?;
                    copy_strided_lines(dst_plane, 1, 2, src_bot, 0, 1)?;
                }
                ComposeChroma::SourceTop => {
                    copy_strided_lines(dst_plane, 0, 1, src_top, 0, 1)?;
                }
                ComposeChroma::SourceBottom => {
                    copy_strided_lines(dst_plane, 0, 1, src_bot, 0, 1)?;
                }
                ComposeChroma::Merge => {
                    let w = src_top
                        .visible_pitch
                        .min(src_bot.visible_pitch)
                        .min(dst_plane.visible_pitch);
                    let lines = dst_plane
                        .visible_lines
                        .min(src_top.visible_lines)
                        .min(src_bot.visible_lines);
                    for line in 0..lines {
                        let dst_range = dst_plane.row_range(line, w)?;
                        let top_range = src_top.row_range(line, w)?;
                        let bot_range = src_bot.row_range(line, w)?;
                        let dst_row = &mut dst_plane.pixels[dst_range];
                        let top_row = &src_top.pixels[top_range];
                        let bot_row = &src_bot.pixels[bot_range];
                        for x in 0..w {
                            dst_row[x] = ((top_row[x] as u16 + bot_row[x] as u16 + 1) >> 1) as u8;
                        }
                    }
                }
                ComposeChroma::AltLine => {}
            }
        }
    }

    Ok(())
}

/// "Phosphor" deinterlace algorithm: framerate-doubling CRT TV simulator.
///
/// Mirrors `RenderPhosphor()` in `modules/video_filter/deinterlace/algo_phosphor.c`.
///
/// - `i_order`: Temporal field number (`0` = first, `1` = second, `2` = soft repeat first).
/// - `i_field`: Output field to render as the bright ("new") field (`0` = top, `1` = bottom).
///
/// Returns `Err(VlcError::Generic(_))` (`VLC_EGENERIC`) if the history buffer has no
/// current input frame (`pp_history[HISTORY_SIZE - 1]` is `None`).
pub fn render_phosphor(
    filter: &PhosphorFilter,
    dst: &mut Picture,
    _pic: Option<&Picture>,
    i_order: i32,
    i_field: i32,
) -> VlcResult<()> {
    if !(0..=2).contains(&i_order) {
        return Err(VlcError::InvalidArg(format!(
            "i_order must be in 0..=2, got {i_order}"
        )));
    }
    if i_field != 0 && i_field != 1 {
        return Err(VlcError::InvalidArg(format!(
            "i_field must be 0 or 1, got {i_field}"
        )));
    }

    // Last two input frames.
    let p_in = filter.sys.context.pp_history[HISTORY_SIZE - 1]
        .as_ref()
        .ok_or_else(|| VlcError::Generic("no pictures in history buffer".to_string()))?;

    // Use the same input picture as "old" at the first frame after startup.
    let p_old = filter.sys.context.pp_history[HISTORY_SIZE - 2]
        .as_ref()
        .unwrap_or(p_in);

    // Decide sources for top & bottom fields of output.
    let mut p_in_top = p_in;
    let mut p_in_bottom = p_in;

    // For the first output field this frame, grab "old" field from previous frame.
    if i_order == 0 {
        if i_field == 0 {
            // Rendering top field
            p_in_bottom = p_old;
        } else {
            // i_field == 1, rendering bottom field
            p_in_top = p_old;
        }
    }

    let mut cc = ComposeChroma::AltLine;
    if filter.sys.chroma.is_420_like() {
        cc = match filter.sys.phosphor.i_chroma_for_420 {
            PhosphorChroma::Blend => ComposeChroma::Merge,
            PhosphorChroma::Latest => {
                if i_field == 0 {
                    ComposeChroma::SourceTop
                } else {
                    ComposeChroma::SourceBottom
                }
            }
            PhosphorChroma::AltLine => ComposeChroma::AltLine,
            PhosphorChroma::Upconvert => ComposeChroma::Upconvert,
        };
    }

    let swapped_uv = filter.in_chroma == VLC_CODEC_YV12;
    compose_frame(dst, p_in_top, p_in_bottom, cc, swapped_uv)?;

    // Simulate phosphor light output decay for the old field.
    if filter.sys.phosphor.i_dimmer_strength > 0 {
        let decay_field = i32::from(i_field == 0);
        let process_chroma = filter.sys.chroma.has_independent_field_chroma();
        darken_field(
            dst,
            decay_field,
            filter.sys.phosphor.i_dimmer_strength,
            process_chroma,
        )?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_yuv_picture(
        width: usize,
        height: usize,
        chroma_h_div: usize,
        y_val: u8,
        u_val: u8,
        v_val: u8,
    ) -> Picture {
        let cw = width / 2;
        let ch = height / chroma_h_div;
        Picture::new(vec![
            Plane::filled(height, width, height, width, y_val),
            Plane::filled(ch, cw, ch, cw, u_val),
            Plane::filled(ch, cw, ch, cw, v_val),
        ])
    }

    #[test]
    fn phosphor_constants_and_chroma_descriptors() {
        assert_eq!(PhosphorChroma::from_i32(0), None);
        assert_eq!(PhosphorChroma::from_i32(1), Some(PhosphorChroma::Latest));
        assert_eq!(PhosphorChroma::from_i32(2), Some(PhosphorChroma::AltLine));
        assert_eq!(PhosphorChroma::from_i32(3), Some(PhosphorChroma::Blend));
        assert_eq!(PhosphorChroma::from_i32(4), Some(PhosphorChroma::Upconvert));
        assert_eq!(PHOSPHOR_CHROMA_LIST.len(), PHOSPHOR_CHROMA_LIST_TEXT.len());
        assert_eq!(PHOSPHOR_DIMMER_LIST, [1, 2, 3, 4]);
        assert_eq!(PHOSPHOR_DIMMER_LIST_TEXT, ["Off", "Low", "Medium", "High"]);
        assert_eq!(VLC_CODEC_YV12.to_string(), "YV12");

        let c420 = ChromaDescription::yuv_420();
        assert!(c420.is_420_like());
        assert!(!c420.has_independent_field_chroma());

        let c422 = ChromaDescription::yuv_422();
        assert!(!c422.is_420_like());
        assert!(c422.has_independent_field_chroma());
    }

    #[test]
    fn darken_field_handles_word_remainder_and_signed_chroma_truncation() {
        // Width 11 exercises 1 x 8-byte word + 3 remainder bytes in luma.
        let mut pic = Picture::new(vec![
            Plane::filled(4, 16, 4, 11, 200),
            Plane::new(4, 8, 4, 6),
            Plane::filled(4, 8, 4, 6, 255),
        ]);
        // Populate U plane with edge values around 128 on both fields.
        let u_samples = [0u8, 127, 128, 129, 255, 64];
        for row in 0..4 {
            let start = row * 8;
            pic.planes[U_PLANE].pixels[start..start + 6].copy_from_slice(&u_samples);
        }

        // Darken bottom field (odd lines 1 and 3) with strength 1 (/ 2), processing chroma.
        darken_field(&mut pic, 1, 1, true).unwrap();

        // Top field (line 0) untouched; bottom field (line 1) halved in visible width 0..11.
        assert!(pic.planes[Y_PLANE].pixels[0..11].iter().all(|&b| b == 200));
        assert!(pic.planes[Y_PLANE].pixels[16..27].iter().all(|&b| b == 100));
        // Padding bytes beyond visible_pitch (11..16) untouched.
        assert!(pic.planes[Y_PLANE].pixels[27..32].iter().all(|&b| b == 200));

        // U plane line 0 untouched; line 1 darkened toward 128 with C signed truncation.
        assert_eq!(&pic.planes[U_PLANE].pixels[0..6], &u_samples);
        assert_eq!(&pic.planes[U_PLANE].pixels[8..14], &[64, 128, 128, 128, 191, 96]);

        // V plane line 1: 128 + (255 - 128) / 2 = 191.
        assert!(pic.planes[V_PLANE].pixels[8..14].iter().all(|&b| b == 191));
    }

    #[test]
    fn render_phosphor_missing_history_and_startup_fallback() {
        let mut filter = PhosphorFilter {
            in_chroma: VlcFourcc::from_bytes(*b"I420"),
            sys: FilterSys {
                chroma: ChromaDescription::yuv_420(),
                context: DeinterlaceContext::default(),
                phosphor: PhosphorSys {
                    i_chroma_for_420: PhosphorChroma::Latest,
                    i_dimmer_strength: 2, // / 4
                },
            },
        };
        let mut dst = make_yuv_picture(8, 4, 2, 0, 128, 128);

        // Empty history -> VLC_EGENERIC equivalent.
        let err = render_phosphor(&filter, &mut dst, None, 0, 0).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));

        // Only current frame present -> startup uses p_in as p_old.
        let p_in = make_yuv_picture(8, 4, 2, 160, 200, 40);
        filter.sys.context.pp_history[HISTORY_SIZE - 1] = Some(p_in);

        render_phosphor(&filter, &mut dst, None, 0, 0).unwrap();
        // Top field = 160 (undimmed), bottom field = 160 >> 2 = 40.
        assert!(dst.planes[Y_PLANE].pixels[0..8].iter().all(|&b| b == 160));
        assert!(dst.planes[Y_PLANE].pixels[8..16].iter().all(|&b| b == 40));
        // 4:2:0 chroma is not darkened by darken_field.
        assert!(dst.planes[U_PLANE].pixels.iter().all(|&b| b == 200));
        assert!(dst.planes[V_PLANE].pixels.iter().all(|&b| b == 40));
    }

    #[test]
    fn render_phosphor_weaving_blend_and_soft_repeat() {
        let p_old = make_yuv_picture(8, 4, 2, 80, 100, 140);
        let p_in = make_yuv_picture(8, 4, 2, 200, 160, 180);

        let mut filter = PhosphorFilter {
            in_chroma: VlcFourcc::from_bytes(*b"I420"),
            sys: FilterSys {
                chroma: ChromaDescription::yuv_420(),
                context: DeinterlaceContext {
                    pp_history: [None, Some(p_old), Some(p_in)],
                },
                phosphor: PhosphorSys {
                    i_chroma_for_420: PhosphorChroma::Blend,
                    i_dimmer_strength: 1, // / 2
                },
            },
        };

        let mut dst = make_yuv_picture(8, 4, 2, 0, 0, 0);

        // i_order = 0, i_field = 0: top from p_in (200), bottom from p_old darkened (80 / 2 = 40).
        render_phosphor(&filter, &mut dst, None, 0, 0).unwrap();
        assert!(dst.planes[Y_PLANE].pixels[0..8].iter().all(|&b| b == 200));
        assert!(dst.planes[Y_PLANE].pixels[8..16].iter().all(|&b| b == 40));
        // Blended 4:2:0 chroma: (160 + 100 + 1) / 2 = 130, (180 + 140 + 1) / 2 = 160.
        assert!(dst.planes[U_PLANE].pixels.iter().all(|&b| b == 130));
        assert!(dst.planes[V_PLANE].pixels.iter().all(|&b| b == 160));

        // i_order = 2 (soft field repeat), i_field = 1: both fields from p_in, top field darkened.
        render_phosphor(&filter, &mut dst, None, 2, 1).unwrap();
        assert!(dst.planes[Y_PLANE].pixels[0..8].iter().all(|&b| b == 100));
        assert!(dst.planes[Y_PLANE].pixels[8..16].iter().all(|&b| b == 200));

        // Dimmer strength 0 ("Off"): no darkening on either field.
        filter.sys.phosphor.i_dimmer_strength = 0;
        render_phosphor(&filter, &mut dst, None, 0, 1).unwrap();
        // i_order = 0, i_field = 1: top from p_old (80), bottom from p_in (200), both undimmed.
        assert!(dst.planes[Y_PLANE].pixels[0..8].iter().all(|&b| b == 80));
        assert!(dst.planes[Y_PLANE].pixels[8..16].iter().all(|&b| b == 200));
    }

    #[test]
    fn render_phosphor_420_upconvert_yv12_swaps_uv() {
        let p_old = make_yuv_picture(8, 4, 2, 64, 96, 160);
        let p_in = make_yuv_picture(8, 4, 2, 128, 112, 144);

        let filter = PhosphorFilter {
            in_chroma: VLC_CODEC_YV12,
            sys: FilterSys {
                chroma: ChromaDescription::yuv_420(),
                context: DeinterlaceContext {
                    pp_history: [None, Some(p_old), Some(p_in)],
                },
                phosphor: PhosphorSys {
                    i_chroma_for_420: PhosphorChroma::Upconvert,
                    i_dimmer_strength: 1,
                },
            },
        };

        // Destination is 4:2:2 (chroma height = 4, same as luma).
        let mut dst = make_yuv_picture(8, 4, 1, 0, 0, 0);
        render_phosphor(&filter, &mut dst, None, 0, 0).unwrap();

        // Luma: top = p_in (128), bottom = p_old / 2 (32).
        assert!(dst.planes[Y_PLANE].pixels[0..8].iter().all(|&b| b == 128));
        assert!(dst.planes[Y_PLANE].pixels[8..16].iter().all(|&b| b == 32));
        // YV12 UV swap on upconvert: dst[U] receives input plane V (144 top, 160 bottom),
        // dst[V] receives input plane U (112 top, 96 bottom). Chroma is 4:2:0 input so not dimmed.
        assert!(dst.planes[U_PLANE].pixels[0..4].iter().all(|&b| b == 144));
        assert!(dst.planes[U_PLANE].pixels[4..8].iter().all(|&b| b == 160));
        assert!(dst.planes[V_PLANE].pixels[0..4].iter().all(|&b| b == 112));
        assert!(dst.planes[V_PLANE].pixels[4..8].iter().all(|&b| b == 96));
    }
}
