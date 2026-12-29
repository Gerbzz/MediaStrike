//! Pure-Rust port of `videolan/vlc` header `modules/video_filter/puzzle/puzzle_lib.h`.
//!
//! Useful helper declarations, icon/button sign bitmaps, countdown initialization,
//! and YUV plane drawing interfaces used by the VLC puzzle video filter.
//!
//! Upstream provenance:
//! - File: `modules/video_filter/puzzle/puzzle_lib.h`
//! - Copyright (C) 2005-2009 VLC authors and VideoLAN
//! - Copyright (C) 2013      Vianney Boyer
//! - Authors: Antoine Cellerier, Vianney Boyer
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#[allow(unused_imports)]
use crate::prelude::*;
use std::sync::atomic::{AtomicU64, Ordering};

/// Y plane index matching VLC `Y_PLANE`.
pub const Y_PLANE: usize = 0;
/// U plane index matching VLC `U_PLANE`.
pub const U_PLANE: usize = 1;
/// V plane index matching VLC `V_PLANE`.
pub const V_PLANE: usize = 2;

/// Width in characters of the shuffle button ASCII glyph (`SHUFFLE_WIDTH`).
pub const SHUFFLE_WIDTH: usize = 81;
/// Height in lines of the shuffle button ASCII glyph (`SHUFFLE_LINES`).
pub const SHUFFLE_LINES: usize = 13;

/// Width in characters of the rotation/mirror arrow ASCII glyphs (`ARROW_WIDTH`).
pub const ARROW_WIDTH: usize = 13;
/// Height in lines of the rotation/mirror arrow ASCII glyphs (`ARROW_LINES`).
pub const ARROW_LINES: usize = 13;

/// Shuffle button bitmap (`ppsz_shuffle_button[SHUFFLE_LINES]`).
pub const PPSZ_SHUFFLE_BUTTON: [&str; SHUFFLE_LINES] = [
    "ooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooo",
    "oooooooooooooo  oooooooooooooooooooooooooooo   oooooooo   oooooo  ooooooooooooooo",
    "oooooooooooooo  ooooooooooooooooooooooooooo  ooooooooo  oooooooo  ooooooooooooooo",
    "oooooooooooooo  ooooooooooooooooooooooooooo  ooooooooo  oooooooo  ooooooooooooooo",
    "oo     ooooooo  o    ooooooo  oooo  oooooo     oooooo     oooooo  oooooooo    ooo",
    "o  oooo oooooo   ooo  oooooo  oooo  ooooooo  ooooooooo  oooooooo  ooooooo  oo  oo",
    "o  ooooooooooo  oooo  oooooo  oooo  ooooooo  ooooooooo  oooooooo  oooooo  oooo  o",
    "o      ooooooo  oooo  oooooo  oooo  ooooooo  ooooooooo  oooooooo  oooooo        o",
    "oo      oooooo  oooo  oooooo  oooo  ooooooo  ooooooooo  oooooooo  oooooo  ooooooo",
    "oooooo  oooooo  oooo  oooooo  oooo  ooooooo  ooooooooo  oooooooo  oooooo  ooooooo",
    "o oooo  oooooo  oooo  oooooo  ooo   ooooooo  ooooooooo  oooooooo  ooooooo  oooo o",
    "oo     ooooooo  oooo  ooooooo    o  ooooooo  ooooooooo  oooooooo  oooooooo     oo",
    "ooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooooo",
];

/// Rotation arrow bitmap (`ppsz_rot_arrow_sign[ARROW_LINES]`).
pub const PPSZ_ROT_ARROW_SIGN: [&str; ARROW_LINES] = [
    "    .ooo.    ",
    "   .o. .oo.  ",
    "  .o.    .o. ",
    " .o.      .o.",
    " o.        .o",
    ".o          .",
    ".o   .       ",
    " o. .o.      ",
    " .o..o.      ",
    "  o..o       ",
    "   .o.       ",
    "ooooo.       ",
    "  ..         ",
];

/// Mirror arrow bitmap (`ppsz_mir_arrow_sign[ARROW_LINES]`).
pub const PPSZ_MIR_ARROW_SIGN: [&str; ARROW_LINES] = [
    "             ",
    "             ",
    "    .   .    ",
    "  .o.   .o.  ",
    " .o.     .o. ",
    ".o.       .o.",
    "ooooooooooooo",
    ".o.       .o.",
    " .o.     .o. ",
    "  .o.   .o.  ",
    "    .   .    ",
    "             ",
    "             ",
];

/// Corner selection for the puzzle preview overlay (`i_preview_pos`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum PreviewCorner {
    #[default]
    TopLeft = 0,
    TopRight = 1,
    BottomRight = 2,
    BottomLeft = 3,
}

impl PreviewCorner {
    /// Converts a raw VLC `i_preview_pos` byte into a [`PreviewCorner`].
    pub const fn from_raw(pos: u8) -> Self {
        match pos {
            1 => Self::TopRight,
            2 => Self::BottomRight,
            3 => Self::BottomLeft,
            _ => Self::TopLeft,
        }
    }
}

/// YUV color triplet `(Y, U, V)` passed to puzzle drawing helpers.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct YuvColor {
    pub y: u8,
    pub u: u8,
    pub v: u8,
}

impl YuvColor {
    pub const fn new(y: u8, u: u8, v: u8) -> Self {
        Self { y, u, v }
    }
}

/// Safe Rust representation of VLC's `plane_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub lines: i32,
    pub pitch: i32,
    pub pixel_pitch: i32,
    pub visible_lines: i32,
    pub visible_pitch: i32,
}

impl PicturePlane {
    /// Allocates a zeroed planar buffer for the specified dimensions.
    pub fn new(
        lines: i32,
        pitch: i32,
        pixel_pitch: i32,
        visible_lines: i32,
        visible_pitch: i32,
    ) -> VlcResult<Self> {
        if lines < 0 || pitch < 0 || pixel_pitch <= 0 || visible_lines < 0 || visible_pitch < 0 {
            return Err(VlcError::InvalidArg(
                "negative plane geometry or non-positive pixel pitch".to_owned(),
            ));
        }
        let len = (lines as usize)
            .checked_mul(pitch as usize)
            .ok_or(VlcError::NoMem)?;
        Ok(Self {
            pixels: vec![0u8; len],
            lines,
            pitch,
            pixel_pitch,
            visible_lines,
            visible_pitch,
        })
    }
}

/// Safe Rust representation of VLC's `picture_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PictureBuffer {
    pub planes: Vec<PicturePlane>,
}

impl PictureBuffer {
    pub fn new(planes: Vec<PicturePlane>) -> Self {
        Self { planes }
    }

    pub fn plane_count(&self) -> usize {
        self.planes.len()
    }
}

/// Per-plane desk/picture geometry mirroring `puzzle_plane_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PuzzlePlaneGeom {
    pub width: i32,
    pub lines: i32,
    pub pitch: i32,
    pub pixel_pitch: i32,
    pub visible_pitch: i32,
    pub border_width: i32,
    pub border_lines: i32,
}

/// Parameters required by [`puzzle_draw_borders`].
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PuzzleBorderParams {
    pub pict_planes: Vec<PuzzlePlaneGeom>,
    pub desk_planes: Vec<PuzzlePlaneGeom>,
}

/// Parameters required by [`puzzle_draw_preview`].
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PuzzlePreviewParams {
    pub desk_planes: Vec<PuzzlePlaneGeom>,
    pub preview_size_pct: i32,
    pub preview_pos: PreviewCorner,
}

/// Internal 48-bit LCG state mirroring POSIX `mrand48` used by `vlc_mrand48()`.
static MRAND48_STATE: AtomicU64 = AtomicU64::new(0x1234_ABCD_330E);

/// Advances the 48-bit LCG (`X_{n+1} = (0x5DEECE66D * X_n + 0xB) mod 2^48`)
/// and returns the upper 32 bits as an unsigned 32-bit sample.
fn next_mrand48_u32() -> u32 {
    const MULT: u64 = 0x5DEE_CE66_D;
    const ADD: u64 = 0xB;
    const MASK_48: u64 = (1u64 << 48) - 1;

    let mut current = MRAND48_STATE.load(Ordering::Relaxed);
    loop {
        let next = (current.wrapping_mul(MULT).wrapping_add(ADD)) & MASK_48;
        match MRAND48_STATE.compare_exchange_weak(
            current,
            next,
            Ordering::Relaxed,
            Ordering::Relaxed,
        ) {
            Ok(_) => return (next >> 16) as u32,
            Err(observed) => current = observed,
        }
    }
}

/// Deterministic version of `init_countdown` accepting an explicit 32-bit unsigned
/// random sample `(unsigned) vlc_mrand48()`.
///
/// Mirrors the C inline expression from `puzzle_lib.h`:
/// ```c
/// ((__MAX(1, 30000 - init_val) / 20) / 2
///     + ((unsigned) vlc_mrand48()) % (__MAX(1, ((30000 - init_val) / 20))))
/// ```
#[inline]
pub const fn init_countdown_with_rand(init_val: i32, rand_u32: u32) -> i32 {
    let diff = 30_000_i64 - init_val as i64;
    let clamped_diff = if diff > 1 { diff } else { 1 };
    let base_half = (clamped_diff / 20) / 2;

    let div_20 = diff / 20;
    let mod_bound = if div_20 > 1 { div_20 } else { 1 };
    let jitter = (rand_u32 as i64) % mod_bound;

    let total = base_half + jitter;
    if total > i32::MAX as i64 {
        i32::MAX
    } else if total < i32::MIN as i64 {
        i32::MIN
    } else {
        total as i32
    }
}

/// Pure-Rust equivalent of `static inline int32_t init_countdown(int32_t init_val)`.
#[inline]
pub fn init_countdown(init_val: i32) -> i32 {
    init_countdown_with_rand(init_val, next_mrand48_u32())
}

/// Selects the plane fill byte matching `Y_PLANE`, `U_PLANE`, `V_PLANE`.
#[inline]
const fn plane_color_byte(plane_idx: usize, color: YuvColor) -> Option<u8> {
    match plane_idx {
        Y_PLANE => Some(color.y),
        U_PLANE => Some(color.u),
        V_PLANE => Some(color.v),
        _ => None,
    }
}

/// Fills every row of each Y/U/V plane of `pic_out` with the corresponding background color
/// (`puzzle_preset_desk_background`).
pub fn puzzle_preset_desk_background(pic_out: &mut PictureBuffer, y: u8, u: u8, v: u8) {
    let color = YuvColor::new(y, u, v);
    let mut active_byte = 0u8;

    for (plane_idx, plane) in pic_out.planes.iter_mut().enumerate() {
        if let Some(c) = plane_color_byte(plane_idx, color) {
            active_byte = c;
        }
        if plane.pitch <= 0 || plane.lines <= 0 {
            continue;
        }
        let pitch = plane.pitch as usize;
        let lines = plane.lines as usize;
        for row in 0..lines {
            let start = row.saturating_mul(pitch);
            let end = start.saturating_add(pitch);
            if end <= plane.pixels.len() {
                plane.pixels[start..end].fill(active_byte);
            }
        }
    }
}

/// Draws the outer desk borders from `pic_in` onto `pic_out` (`puzzle_draw_borders`).
pub fn puzzle_draw_borders(
    params: &PuzzleBorderParams,
    pic_in: &PictureBuffer,
    pic_out: &mut PictureBuffer,
) -> VlcResult<()> {
    let plane_count = pic_out.planes.len();
    if pic_in.planes.len() < plane_count
        || params.pict_planes.len() < plane_count
        || params.desk_planes.len() < plane_count
    {
        return Err(VlcError::InvalidArg(
            "plane geometry count mismatch in puzzle_draw_borders".to_owned(),
        ));
    }

    for plane_idx in 0..plane_count {
        let pict_geom = params.pict_planes[plane_idx];
        let desk_geom = params.desk_planes[plane_idx];
        let src_plane = &pic_in.planes[plane_idx];
        let dst_plane = &mut pic_out.planes[plane_idx];

        let in_pitch = pict_geom.pitch.max(0) as usize;
        let out_pitch = desk_geom.pitch.max(0) as usize;
        let lines = desk_geom.lines.max(0) as usize;
        let visible_pitch = desk_geom.visible_pitch.max(0) as usize;
        let border_pitch = desk_geom
            .border_width
            .max(0)
            .saturating_mul(desk_geom.pixel_pitch.max(0)) as usize;
        let border_lines = (desk_geom.border_lines.max(0) as usize).min(lines);

        for y in 0..border_lines {
            copy_plane_span(
                &src_plane.pixels,
                y.saturating_mul(in_pitch),
                &mut dst_plane.pixels,
                y.saturating_mul(out_pitch),
                visible_pitch,
            );
        }

        let bottom_start = lines.saturating_sub(border_lines);
        for y in bottom_start..lines {
            copy_plane_span(
                &src_plane.pixels,
                y.saturating_mul(in_pitch),
                &mut dst_plane.pixels,
                y.saturating_mul(out_pitch),
                visible_pitch,
            );
        }

        if border_lines < bottom_start && border_pitch <= visible_pitch {
            let right_offset = visible_pitch - border_pitch;
            for y in border_lines..bottom_start {
                let src_row = y.saturating_mul(in_pitch);
                let dst_row = y.saturating_mul(out_pitch);
                copy_plane_span(
                    &src_plane.pixels,
                    src_row,
                    &mut dst_plane.pixels,
                    dst_row,
                    border_pitch,
                );
                copy_plane_span(
                    &src_plane.pixels,
                    src_row.saturating_add(right_offset),
                    &mut dst_plane.pixels,
                    dst_row.saturating_add(right_offset),
                    border_pitch,
                );
            }
        }
    }

    Ok(())
}

/// Draws a scaled-down preview of `pic_in` in one corner of `pic_out` (`puzzle_draw_preview`).
pub fn puzzle_draw_preview(
    params: &PuzzlePreviewParams,
    pic_in: &PictureBuffer,
    pic_out: &mut PictureBuffer,
) -> VlcResult<()> {
    if params.preview_size_pct <= 0 {
        return Err(VlcError::InvalidArg(
            "preview_size_pct must be positive".to_owned(),
        ));
    }

    let plane_count = pic_out.planes.len();
    if pic_in.planes.len() < plane_count || params.desk_planes.len() < plane_count {
        return Err(VlcError::InvalidArg(
            "plane geometry count mismatch in puzzle_draw_preview".to_owned(),
        ));
    }

    let pct = params.preview_size_pct;

    for plane_idx in 0..plane_count {
        let desk_geom = params.desk_planes[plane_idx];
        let src_plane = &pic_in.planes[plane_idx];
        let dst_plane = &mut pic_out.planes[plane_idx];

        let preview_width = (desk_geom.width.saturating_mul(pct) / 100).max(0);
        let preview_lines = (dst_plane.visible_lines.saturating_mul(pct) / 100).max(0);
        let pixel_pitch = dst_plane.pixel_pitch.max(0);
        let src_pitch = src_plane.pitch.max(0);
        let dst_pitch = dst_plane.pitch.max(0);

        let preview_offset: isize = match params.preview_pos {
            PreviewCorner::TopLeft => 0,
            PreviewCorner::TopRight => {
                (desk_geom.width - 1 - preview_width) as isize * pixel_pitch as isize
            }
            PreviewCorner::BottomRight => {
                (desk_geom.width - 1 - preview_width) as isize * pixel_pitch as isize
                    + (desk_geom.lines - 1 - preview_lines) as isize * dst_pitch as isize
            }
            PreviewCorner::BottomLeft => {
                (desk_geom.lines - 1 - preview_lines) as isize * dst_pitch as isize
            }
        };

        if preview_offset < 0 {
            continue;
        }
        let preview_offset_u = preview_offset as usize;
        let pp_u = pixel_pitch as usize;

        for y in 0..preview_lines {
            let src_y = (y.saturating_mul(100)) / pct;
            for x in 0..preview_width {
                let src_x = (x.saturating_mul(100)) / pct;
                let dst_idx = (y as usize)
                    .saturating_mul(dst_pitch as usize)
                    .saturating_add((x as usize).saturating_mul(pp_u))
                    .saturating_add(preview_offset_u);
                let src_idx = (src_y as usize)
                    .saturating_mul(src_pitch as usize)
                    .saturating_add((src_x as usize).saturating_mul(pp_u));
                copy_plane_span(&src_plane.pixels, src_idx, &mut dst_plane.pixels, dst_idx, pp_u);
            }
        }
    }

    Ok(())
}

/// Draws an ASCII-encoded sign/icon (`'o'` = solid contrast, `'.'` = 50% blend) onto the Y plane
/// of `pic_out` (`puzzle_draw_sign`).
pub fn puzzle_draw_sign(
    pic_out: &mut PictureBuffer,
    x: i32,
    y: i32,
    width: i32,
    lines: i32,
    sign: &[&str],
    reverse: bool,
) {
    let Some(plane) = pic_out.planes.get_mut(Y_PLANE) else {
        return;
    };
    if width <= 0 || lines <= 0 || plane.pitch <= 0 || plane.pixel_pitch <= 0 {
        return;
    }

    let sample_luma = if x >= 0 && y >= 0 {
        let sample_idx = (y as usize)
            .saturating_mul(plane.pitch as usize)
            .saturating_add(x as usize);
        plane.pixels.get(sample_idx).copied().unwrap_or(0)
    } else {
        0
    };
    let ink_y: u8 = if sample_luma >= 0x7F { 0x00 } else { 0xFF };
    let pixel_pitch = plane.pixel_pitch;

    for row in 0..lines {
        let Some(row_str) = sign.get(row as usize) else {
            break;
        };
        let row_bytes = row_str.as_bytes();
        let dst_y = y.saturating_add(row);
        if dst_y < 0 || dst_y >= plane.visible_lines {
            continue;
        }

        for col in 0..width {
            let src_col = if reverse { width - 1 - col } else { col } as usize;
            let Some(&ch) = row_bytes.get(src_col) else {
                continue;
            };
            let dst_x = x.saturating_add(col).saturating_mul(pixel_pitch);
            if dst_x < 0 || dst_x >= plane.visible_pitch {
                continue;
            }
            let offset = (dst_y as usize)
                .saturating_mul(plane.pitch as usize)
                .saturating_add(dst_x as usize);

            if ch == b'o' {
                let end = offset.saturating_add(pixel_pitch as usize);
                if end <= plane.pixels.len() {
                    plane.pixels[offset..end].fill(ink_y);
                }
            } else if ch == b'.' {
                if let Some(px) = plane.pixels.get_mut(offset) {
                    *px = (*px / 2).saturating_add(ink_y / 2);
                }
            }
        }
    }
}

/// Draws a 1-pixel-border outline rectangle across all YUV planes (`puzzle_draw_rectangle`).
pub fn puzzle_draw_rectangle(
    pic_out: &mut PictureBuffer,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    y_val: u8,
    u_val: u8,
    v_val: u8,
) {
    if pic_out.planes.is_empty() || w <= 0 || h <= 0 {
        return;
    }
    let luma_visible_pitch = pic_out.planes[0].visible_pitch;
    let luma_visible_lines = pic_out.planes[0].visible_lines;
    if luma_visible_pitch <= 0 || luma_visible_lines <= 0 {
        return;
    }

    let color = YuvColor::new(y_val, u_val, v_val);
    let mut active_byte = 0u8;

    for (plane_idx, plane) in pic_out.planes.iter_mut().enumerate() {
        if let Some(c) = plane_color_byte(plane_idx, color) {
            active_byte = c;
        }
        if plane.pitch <= 0 || plane.pixel_pitch <= 0 {
            continue;
        }
        let pp = plane.pixel_pitch;
        let x_min = (x.saturating_mul(plane.visible_pitch) / luma_visible_pitch)
            .saturating_mul(pp)
            .clamp(0, plane.pitch);
        let x_max = (x.saturating_add(w).saturating_mul(plane.visible_pitch) / luma_visible_pitch)
            .saturating_mul(pp)
            .clamp(0, plane.pitch);
        let y_min = (y.saturating_mul(plane.visible_lines) / luma_visible_lines)
            .clamp(0, plane.lines);
        let y_max = (y.saturating_add(h).saturating_mul(plane.visible_lines) / luma_visible_lines)
            .clamp(0, plane.lines);

        if x_max <= x_min || y_max <= y_min {
            continue;
        }

        let pitch = plane.pitch as usize;
        let x_min_u = x_min as usize;
        let x_max_u = x_max as usize;
        let pp_u = pp as usize;

        // Top line
        fill_plane_span(
            &mut plane.pixels,
            (y_min as usize).saturating_mul(pitch).saturating_add(x_min_u),
            x_max_u - x_min_u,
            active_byte,
        );

        // Left and right edges
        let inner_rows = (y_max - y_min).saturating_sub(2);
        for dy in 1..=inner_rows {
            let row_base = ((y_min + dy) as usize).saturating_mul(pitch);
            fill_plane_span(
                &mut plane.pixels,
                row_base.saturating_add(x_min_u),
                pp_u,
                active_byte,
            );
            let right_x = x_max_u.saturating_sub(1);
            fill_plane_span(
                &mut plane.pixels,
                row_base.saturating_add(right_x),
                pp_u,
                active_byte,
            );
        }

        // Bottom line
        let bottom_row = ((y_max - 1) as usize).saturating_mul(pitch);
        fill_plane_span(
            &mut plane.pixels,
            bottom_row.saturating_add(x_min_u),
            x_max_u - x_min_u,
            active_byte,
        );
    }
}

/// Fills a solid rectangle across all YUV planes (`puzzle_fill_rectangle`).
pub fn puzzle_fill_rectangle(
    pic_out: &mut PictureBuffer,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    y_val: u8,
    u_val: u8,
    v_val: u8,
) {
    if pic_out.planes.is_empty() || w <= 0 || h <= 0 {
        return;
    }
    let luma_visible_pitch = pic_out.planes[0].visible_pitch;
    let luma_visible_lines = pic_out.planes[0].visible_lines;
    if luma_visible_pitch <= 0 || luma_visible_lines <= 0 {
        return;
    }

    let color = YuvColor::new(y_val, u_val, v_val);
    let mut active_byte = 0u8;

    for (plane_idx, plane) in pic_out.planes.iter_mut().enumerate() {
        if let Some(c) = plane_color_byte(plane_idx, color) {
            active_byte = c;
        }
        if plane.pitch <= 0 || plane.pixel_pitch <= 0 {
            continue;
        }
        let pp = plane.pixel_pitch;
        let x_min = (x.saturating_mul(plane.visible_pitch) / luma_visible_pitch)
            .saturating_mul(pp)
            .clamp(0, plane.pitch);
        let x_max = (x.saturating_add(w).saturating_mul(plane.visible_pitch) / luma_visible_pitch)
            .saturating_mul(pp)
            .clamp(0, plane.pitch);
        let y_min = (y.saturating_mul(plane.visible_lines) / luma_visible_lines)
            .clamp(0, plane.lines);
        let y_max = (y.saturating_add(h).saturating_mul(plane.visible_lines) / luma_visible_lines)
            .clamp(0, plane.lines);

        if x_max <= x_min || y_max <= y_min {
            continue;
        }

        let pitch = plane.pitch as usize;
        let x_min_u = x_min as usize;
        let span = (x_max - x_min) as usize;

        for dy in 0..(y_max - y_min) {
            let row_base = ((y_min + dy) as usize).saturating_mul(pitch);
            fill_plane_span(
                &mut plane.pixels,
                row_base.saturating_add(x_min_u),
                span,
                active_byte,
            );
        }
    }
}

/// Trait capturing the complete `puzzle_lib.h` drawing interface contract.
pub trait PuzzleLib {
    fn preset_desk_background(&self, pic_out: &mut PictureBuffer, y: u8, u: u8, v: u8);
    fn draw_borders(
        &self,
        params: &PuzzleBorderParams,
        pic_in: &PictureBuffer,
        pic_out: &mut PictureBuffer,
    ) -> VlcResult<()>;
    fn draw_preview(
        &self,
        params: &PuzzlePreviewParams,
        pic_in: &PictureBuffer,
        pic_out: &mut PictureBuffer,
    ) -> VlcResult<()>;
    fn draw_sign(
        &self,
        pic_out: &mut PictureBuffer,
        x: i32,
        y: i32,
        width: i32,
        lines: i32,
        sign: &[&str],
        reverse: bool,
    );
    fn draw_rectangle(
        &self,
        pic_out: &mut PictureBuffer,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        y_val: u8,
        u_val: u8,
        v_val: u8,
    );
    fn fill_rectangle(
        &self,
        pic_out: &mut PictureBuffer,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        y_val: u8,
        u_val: u8,
        v_val: u8,
    );
}

/// Default implementation of [`PuzzleLib`] delegating to the pure-Rust helpers.
#[derive(Debug, Copy, Clone, Default)]
pub struct DefaultPuzzleLib;

impl PuzzleLib for DefaultPuzzleLib {
    fn preset_desk_background(&self, pic_out: &mut PictureBuffer, y: u8, u: u8, v: u8) {
        puzzle_preset_desk_background(pic_out, y, u, v);
    }

    fn draw_borders(
        &self,
        params: &PuzzleBorderParams,
        pic_in: &PictureBuffer,
        pic_out: &mut PictureBuffer,
    ) -> VlcResult<()> {
        puzzle_draw_borders(params, pic_in, pic_out)
    }

    fn draw_preview(
        &self,
        params: &PuzzlePreviewParams,
        pic_in: &PictureBuffer,
        pic_out: &mut PictureBuffer,
    ) -> VlcResult<()> {
        puzzle_draw_preview(params, pic_in, pic_out)
    }

    fn draw_sign(
        &self,
        pic_out: &mut PictureBuffer,
        x: i32,
        y: i32,
        width: i32,
        lines: i32,
        sign: &[&str],
        reverse: bool,
    ) {
        puzzle_draw_sign(pic_out, x, y, width, lines, sign, reverse);
    }

    fn draw_rectangle(
        &self,
        pic_out: &mut PictureBuffer,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        y_val: u8,
        u_val: u8,
        v_val: u8,
    ) {
        puzzle_draw_rectangle(pic_out, x, y, w, h, y_val, u_val, v_val);
    }

    fn fill_rectangle(
        &self,
        pic_out: &mut PictureBuffer,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        y_val: u8,
        u_val: u8,
        v_val: u8,
    ) {
        puzzle_fill_rectangle(pic_out, x, y, w, h, y_val, u_val, v_val);
    }
}

#[inline]
fn copy_plane_span(src: &[u8], src_off: usize, dst: &mut [u8], dst_off: usize, len: usize) {
    let Some(src_end) = src_off.checked_add(len) else {
        return;
    };
    let Some(dst_end) = dst_off.checked_add(len) else {
        return;
    };
    if src_end <= src.len() && dst_end <= dst.len() {
        dst[dst_off..dst_end].copy_from_slice(&src[src_off..src_end]);
    }
}

#[inline]
fn fill_plane_span(dst: &mut [u8], dst_off: usize, len: usize, value: u8) {
    let Some(dst_end) = dst_off.checked_add(len) else {
        return;
    };
    if dst_end <= dst.len() {
        dst[dst_off..dst_end].fill(value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_yuv_picture(w: i32, h: i32) -> PictureBuffer {
        let y = PicturePlane::new(h, w, 1, h, w).unwrap();
        let u = PicturePlane::new(h / 2, w / 2, 1, h / 2, w / 2).unwrap();
        let v = PicturePlane::new(h / 2, w / 2, 1, h / 2, w / 2).unwrap();
        PictureBuffer::new(vec![y, u, v])
    }

    #[test]
    fn test_sign_bitmap_dimensions() {
        assert_eq!(PPSZ_SHUFFLE_BUTTON.len(), SHUFFLE_LINES);
        for row in PPSZ_SHUFFLE_BUTTON {
            assert_eq!(row.len(), SHUFFLE_WIDTH);
        }

        assert_eq!(PPSZ_ROT_ARROW_SIGN.len(), ARROW_LINES);
        for row in PPSZ_ROT_ARROW_SIGN {
            assert_eq!(row.len(), ARROW_WIDTH);
        }

        assert_eq!(PPSZ_MIR_ARROW_SIGN.len(), ARROW_LINES);
        for row in PPSZ_MIR_ARROW_SIGN {
            assert_eq!(row.len(), ARROW_WIDTH);
        }
    }

    #[test]
    fn test_init_countdown_deterministic_and_bounded() {
        assert_eq!(init_countdown_with_rand(0, 0), 750);
        assert_eq!(init_countdown_with_rand(0, 1499), 750 + 1499);
        assert_eq!(init_countdown_with_rand(0, 1500), 750);
        assert_eq!(init_countdown_with_rand(30_000, 42), 0);
        assert_eq!(init_countdown_with_rand(35_000, 99), 0);

        let sample = init_countdown(10_000);
        assert!((500..1500).contains(&sample));
    }

    #[test]
    fn test_preset_background_and_fill_rectangle() {
        let mut pic = make_yuv_picture(16, 16);
        puzzle_preset_desk_background(&mut pic, 16, 128, 128);
        assert!(pic.planes[Y_PLANE].pixels.iter().all(|&p| p == 16));
        assert!(pic.planes[U_PLANE].pixels.iter().all(|&p| p == 128));
        assert!(pic.planes[V_PLANE].pixels.iter().all(|&p| p == 128));

        puzzle_fill_rectangle(&mut pic, 4, 4, 8, 8, 235, 64, 192);
        assert_eq!(pic.planes[Y_PLANE].pixels[4 * 16 + 4], 235);
        assert_eq!(pic.planes[Y_PLANE].pixels[11 * 16 + 11], 235);
        assert_eq!(pic.planes[Y_PLANE].pixels[3 * 16 + 4], 16);
        assert_eq!(pic.planes[U_PLANE].pixels[2 * 8 + 2], 64);
        assert_eq!(pic.planes[V_PLANE].pixels[2 * 8 + 2], 192);
    }

    #[test]
    fn test_draw_sign_and_rectangle_outline() {
        let mut pic = make_yuv_picture(20, 20);
        puzzle_preset_desk_background(&mut pic, 20, 128, 128);

        puzzle_draw_sign(
            &mut pic,
            2,
            2,
            ARROW_WIDTH as i32,
            ARROW_LINES as i32,
            &PPSZ_MIR_ARROW_SIGN,
            false,
        );
        // Row 6 of mirror arrow is "ooooooooooooo" -> full ink (0xFF on dark bg).
        assert_eq!(pic.planes[Y_PLANE].pixels[(2 + 6) * 20 + 2], 0xFF);
        // Row 2 has '.' at col 4 -> blended 20/2 + 255/2 = 137.
        assert_eq!(pic.planes[Y_PLANE].pixels[(2 + 2) * 20 + (2 + 4)], 137);

        puzzle_draw_rectangle(&mut pic, 0, 0, 10, 10, 200, 100, 50);
        assert_eq!(pic.planes[Y_PLANE].pixels[0], 200);
        assert_eq!(pic.planes[Y_PLANE].pixels[9 * 20 + 9], 200);
        // Interior of outline should remain untouched (20).
        assert_eq!(pic.planes[Y_PLANE].pixels[1 * 20 + 1], 20);
    }
}
