//! Pure-Rust port of `videolan/vlc` `modules/video_filter/puzzle/puzzle_lib.c`.
//!
//! Upstream provenance:
//! - Original file: `modules/video_filter/puzzle/puzzle_lib.c` (and paired declarations in `puzzle_lib.h`)
//! - Copyright (C) 2005-2009 VLC authors and VideoLAN, (C) 2013 Vianney Boyer
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) / GPL-2.0-or-later.
//!
//! Provides helper drawing primitives and static bitmap icons used by the VLC
//! interactive puzzle video filter (desk background clearing, border rendering,
//! corner preview rendering, bitmap sign blitting, and outline/filled rectangles).

#[allow(unused_imports)]
use crate::prelude::*;

/// Standard YUV plane index for luma (`Y_PLANE`).
pub const Y_PLANE: usize = 0;
/// Standard YUV plane index for U/Cb chroma (`U_PLANE`).
pub const U_PLANE: usize = 1;
/// Standard YUV plane index for V/Cr chroma (`V_PLANE`).
pub const V_PLANE: usize = 2;

/// Width in pixels of the "Shuffle" button ASCII bitmap.
pub const SHUFFLE_WIDTH: usize = 81;
/// Height in lines of the "Shuffle" button ASCII bitmap.
pub const SHUFFLE_LINES: usize = 13;

/// Width in pixels of the rotation/mirror arrow ASCII bitmaps.
pub const ARROW_WIDTH: usize = 13;
/// Height in lines of the rotation/mirror arrow ASCII bitmaps.
pub const ARROW_LINES: usize = 13;

/// ASCII bitmap for the "Shuffle" button (`ppsz_shuffle_button`).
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

/// ASCII bitmap for the rotation arrow sign (`ppsz_rot_arrow_sign`).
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

/// ASCII bitmap for the mirror arrow sign (`ppsz_mir_arrow_sign`).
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

/// Video picture plane buffer (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: i32,
    pub lines: i32,
    pub visible_pitch: i32,
    pub visible_lines: i32,
    pub pixel_pitch: i32,
}

impl Plane {
    /// Creates a zeroed plane with tightly packed pitch = `width * pixel_pitch`.
    pub fn new(width: i32, lines: i32, pixel_pitch: i32) -> Self {
        let w = width.max(0);
        let h = lines.max(0);
        let pp = pixel_pitch.max(1);
        let pitch = w.saturating_mul(pp);
        let size = (pitch as usize).saturating_mul(h as usize);
        Self {
            pixels: vec![0; size],
            pitch,
            lines: h,
            visible_pitch: pitch,
            visible_lines: h,
            pixel_pitch: pp,
        }
    }
}

/// Video picture containing planar pixel buffers (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Picture {
    pub planes: Vec<Plane>,
}

impl Picture {
    /// Creates a picture from explicit planes.
    pub fn new(planes: Vec<Plane>) -> Self {
        Self { planes }
    }

    /// Creates a 4:2:0 YUV planar picture (`Y_PLANE`, `U_PLANE`, `V_PLANE`).
    pub fn new_i420(width: i32, height: i32) -> Self {
        let uv_w = (width + 1) / 2;
        let uv_h = (height + 1) / 2;
        Self {
            planes: vec![
                Plane::new(width, height, 1),
                Plane::new(uv_w, uv_h, 1),
                Plane::new(uv_w, uv_h, 1),
            ],
        }
    }
}

/// Per-plane puzzle geometry metadata (`puzzle_plane_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PuzzlePlane {
    pub width: i32,
    pub lines: i32,
    pub pitch: i32,
    pub visible_pitch: i32,
    pub border_width: i32,
    pub border_lines: i32,
    pub pixel_pitch: u8,
}

/// Active puzzle parameters (`param_t` subset needed by `puzzle_lib.c`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PuzzleParam {
    pub preview_size: i32,
}

/// Filter private state (`filter_sys_t` subset needed by `puzzle_lib.c`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PuzzleFilterSys {
    pub pict_planes: Vec<PuzzlePlane>,
    pub desk_planes: Vec<PuzzlePlane>,
    pub current_param: PuzzleParam,
    pub preview_pos: u8,
}

#[inline]
fn plane_color(plane_idx: usize, y: u8, u: u8, v: u8) -> u8 {
    match plane_idx {
        Y_PLANE => y,
        U_PLANE => u,
        V_PLANE => v,
        _ => 0,
    }
}

#[inline]
fn fill_bytes(buf: &mut [u8], offset: i32, len: i32, val: u8) {
    if offset < 0 || len <= 0 {
        return;
    }
    let start = offset as usize;
    if start >= buf.len() {
        return;
    }
    let end = start.saturating_add(len as usize).min(buf.len());
    buf[start..end].fill(val);
}

#[inline]
fn copy_bytes(dst: &mut [u8], dst_off: i32, src: &[u8], src_off: i32, len: i32) {
    if dst_off < 0 || src_off < 0 || len <= 0 {
        return;
    }
    let d_start = dst_off as usize;
    let s_start = src_off as usize;
    if d_start >= dst.len() || s_start >= src.len() {
        return;
    }
    let avail = (len as usize)
        .min(dst.len() - d_start)
        .min(src.len() - s_start);
    dst[d_start..d_start + avail].copy_from_slice(&src[s_start..s_start + avail]);
}

/// Fill target image background across all planes (`puzzle_preset_desk_background`).
pub fn puzzle_preset_desk_background(pic_out: &mut Picture, y: u8, u: u8, v: u8) {
    for (i_plane, plane) in pic_out.planes.iter_mut().enumerate() {
        let color = plane_color(i_plane, y, u, v);
        let dst_pitch = plane.pitch;
        let dst_lines = plane.lines;
        if dst_pitch <= 0 || dst_lines <= 0 {
            continue;
        }
        for row in 0..dst_lines {
            fill_bytes(&mut plane.pixels, row.saturating_mul(dst_pitch), dst_pitch, color);
        }
    }
}

/// Draw the borders around the visible desk (`puzzle_draw_borders`).
pub fn puzzle_draw_borders(sys: &PuzzleFilterSys, pic_in: &Picture, pic_out: &mut Picture) {
    let plane_count = pic_out
        .planes
        .len()
        .min(pic_in.planes.len())
        .min(sys.pict_planes.len())
        .min(sys.desk_planes.len());

    for i_plane in 0..plane_count {
        let pict_plane = &sys.pict_planes[i_plane];
        let desk_plane = &sys.desk_planes[i_plane];

        let in_pitch = pict_plane.pitch;
        let out_pitch = desk_plane.pitch;
        let lines = desk_plane.lines;
        let visible_pitch = desk_plane.visible_pitch;
        let border_pitch = desk_plane
            .border_width
            .saturating_mul(desk_plane.pixel_pitch as i32);
        let border_lines = desk_plane.border_lines;

        if lines <= 0 || border_lines < 0 || visible_pitch <= 0 {
            continue;
        }

        let src = &pic_in.planes[i_plane].pixels;
        let dst = &mut pic_out.planes[i_plane].pixels;
        let top_end = border_lines.min(lines);
        let bottom_start = (lines - border_lines).max(0);

        for row in 0..top_end {
            copy_bytes(
                dst,
                row.saturating_mul(out_pitch),
                src,
                row.saturating_mul(in_pitch),
                visible_pitch,
            );
        }

        for row in bottom_start..lines {
            copy_bytes(
                dst,
                row.saturating_mul(out_pitch),
                src,
                row.saturating_mul(in_pitch),
                visible_pitch,
            );
        }

        if border_pitch > 0 && visible_pitch >= border_pitch {
            for row in top_end..bottom_start {
                let dst_row = row.saturating_mul(out_pitch);
                let src_row = row.saturating_mul(in_pitch);
                copy_bytes(dst, dst_row, src, src_row, border_pitch);
                copy_bytes(
                    dst,
                    dst_row + visible_pitch - border_pitch,
                    src,
                    src_row + visible_pitch - border_pitch,
                    border_pitch,
                );
            }
        }
    }
}

/// Draw scaled preview of the input picture in a corner of the desk (`puzzle_draw_preview`).
pub fn puzzle_draw_preview(sys: &PuzzleFilterSys, pic_in: &Picture, pic_out: &mut Picture) {
    let preview_size = sys.current_param.preview_size;
    if preview_size <= 0 {
        return;
    }

    let plane_count = pic_out
        .planes
        .len()
        .min(pic_in.planes.len())
        .min(sys.desk_planes.len());

    for i_plane in 0..plane_count {
        let desk_plane = &sys.desk_planes[i_plane];
        let src_plane = &pic_in.planes[i_plane];
        let dst_plane = &mut pic_out.planes[i_plane];

        let preview_width = desk_plane.width.saturating_mul(preview_size) / 100;
        let preview_lines = dst_plane.visible_lines.saturating_mul(preview_size) / 100;
        let pixel_pitch = dst_plane.pixel_pitch;

        if preview_width <= 0 || preview_lines <= 0 || pixel_pitch <= 0 {
            continue;
        }

        let src_pitch = src_plane.pitch;
        let dst_pitch = dst_plane.pitch;

        let preview_offset = match sys.preview_pos {
            0 => 0,
            1 => (desk_plane.width - 1 - preview_width).saturating_mul(pixel_pitch),
            2 => (desk_plane.width - 1 - preview_width)
                .saturating_mul(pixel_pitch)
                .saturating_add((desk_plane.lines - 1 - preview_lines).saturating_mul(dst_pitch)),
            3 => (desk_plane.lines - 1 - preview_lines).saturating_mul(dst_pitch),
            _ => 0,
        };

        for row in 0..preview_lines {
            let src_y = row.saturating_mul(100) / preview_size;
            let dst_row_off = row.saturating_mul(dst_pitch).saturating_add(preview_offset);
            let src_row_off = src_y.saturating_mul(src_pitch);
            for col in 0..preview_width {
                let src_x = col.saturating_mul(100) / preview_size;
                copy_bytes(
                    &mut dst_plane.pixels,
                    dst_row_off.saturating_add(col.saturating_mul(pixel_pitch)),
                    &src_plane.pixels,
                    src_row_off.saturating_add(src_x.saturating_mul(pixel_pitch)),
                    pixel_pitch,
                );
            }
        }
    }
}

/// Draw an ASCII-encoded sign/icon/symbol on the luma plane (`puzzle_draw_sign`).
///
/// `'o'` draws solid high-contrast pixels (`0x00` on bright background `>= 0x7F`,
/// `0xFF` on dark background), and `'.'` blends 50% with the existing pixel.
pub fn puzzle_draw_sign(
    pic_out: &mut Picture,
    x: i32,
    y: i32,
    width: i32,
    lines: i32,
    sign: &[&str],
    reverse: bool,
) {
    let Some(out_plane) = pic_out.planes.get_mut(Y_PLANE) else {
        return;
    };
    if width <= 0 || lines <= 0 || out_plane.pixel_pitch <= 0 {
        return;
    }

    let pixel_pitch = out_plane.pixel_pitch;
    let luma_y: u8 = if x >= 0 && y >= 0 && out_plane.pitch > 0 {
        let sample_idx = (y as usize)
            .saturating_mul(out_plane.pitch as usize)
            .saturating_add(x as usize);
        match out_plane.pixels.get(sample_idx) {
            Some(&val) if val >= 0x7F => 0x00,
            _ => 0xFF,
        }
    } else {
        0xFF
    };

    for row in 0..lines {
        let Some(row_str) = sign.get(row as usize) else {
            break;
        };
        let row_bytes = row_str.as_bytes();
        let dst_y = row.saturating_add(y);
        if dst_y < 0 || dst_y >= out_plane.visible_lines {
            continue;
        }
        for col in 0..width {
            let src_col = if reverse { width - 1 - col } else { col };
            let Some(&ch) = row_bytes.get(src_col as usize) else {
                continue;
            };
            let dst_x = col.saturating_add(x).saturating_mul(pixel_pitch);
            if dst_x < 0 || dst_x >= out_plane.visible_pitch {
                continue;
            }
            let offset = dst_y.saturating_mul(out_plane.pitch).saturating_add(dst_x);
            if ch == b'o' {
                fill_bytes(&mut out_plane.pixels, offset, pixel_pitch, luma_y);
            } else if ch == b'.' && offset >= 0 {
                if let Some(px) = out_plane.pixels.get_mut(offset as usize) {
                    *px = *px / 2 + luma_y / 2;
                }
            }
        }
    }
}

/// Draw an outline rectangle across all YUV planes (`puzzle_draw_rectangle`).
#[allow(clippy::too_many_arguments)]
pub fn puzzle_draw_rectangle(
    pic_out: &mut Picture,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    luma_y: u8,
    u: u8,
    v: u8,
) {
    let Some(ref_plane) = pic_out.planes.first() else {
        return;
    };
    let ref_vis_pitch = ref_plane.visible_pitch;
    let ref_vis_lines = ref_plane.visible_lines;
    if ref_vis_pitch <= 0 || ref_vis_lines <= 0 {
        return;
    }

    for (i_plane, oyp) in pic_out.planes.iter_mut().enumerate() {
        let color = plane_color(i_plane, luma_y, u, v);
        let pixel_pitch = oyp.pixel_pitch;
        if pixel_pitch <= 0 {
            continue;
        }

        let x_min = (x.saturating_mul(oyp.visible_pitch) / ref_vis_pitch).saturating_mul(pixel_pitch);
        let x_max = ((x.saturating_add(w)).saturating_mul(oyp.visible_pitch) / ref_vis_pitch)
            .saturating_mul(pixel_pitch);
        let y_min = y.saturating_mul(oyp.visible_lines) / ref_vis_lines;
        let y_max = (y.saturating_add(h)).saturating_mul(oyp.visible_lines) / ref_vis_lines;

        let rect_w = x_max - x_min;
        let rect_h = y_max - y_min;
        if rect_w <= 0 || rect_h <= 0 {
            continue;
        }

        // Top line
        fill_bytes(
            &mut oyp.pixels,
            y_min.saturating_mul(oyp.pitch).saturating_add(x_min),
            rect_w,
            color,
        );

        // Left and right edges
        for dy in 1..rect_h.saturating_sub(1) {
            let row_base = (y_min + dy).saturating_mul(oyp.pitch);
            fill_bytes(
                &mut oyp.pixels,
                row_base.saturating_add(x_min),
                pixel_pitch,
                color,
            );
            fill_bytes(
                &mut oyp.pixels,
                row_base.saturating_add(x_max - 1),
                pixel_pitch,
                color,
            );
        }

        // Bottom line
        fill_bytes(
            &mut oyp.pixels,
            (y_max - 1).saturating_mul(oyp.pitch).saturating_add(x_min),
            rect_w,
            color,
        );
    }
}

/// Draw a solid filled rectangle across all YUV planes (`puzzle_fill_rectangle`).
#[allow(clippy::too_many_arguments)]
pub fn puzzle_fill_rectangle(
    pic_out: &mut Picture,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    luma_y: u8,
    u: u8,
    v: u8,
) {
    let Some(ref_plane) = pic_out.planes.first() else {
        return;
    };
    let ref_vis_pitch = ref_plane.visible_pitch;
    let ref_vis_lines = ref_plane.visible_lines;
    if ref_vis_pitch <= 0 || ref_vis_lines <= 0 {
        return;
    }

    for (i_plane, oyp) in pic_out.planes.iter_mut().enumerate() {
        let color = plane_color(i_plane, luma_y, u, v);
        let pixel_pitch = oyp.pixel_pitch;
        if pixel_pitch <= 0 {
            continue;
        }

        let x_min = (x.saturating_mul(oyp.visible_pitch) / ref_vis_pitch).saturating_mul(pixel_pitch);
        let x_max = ((x.saturating_add(w)).saturating_mul(oyp.visible_pitch) / ref_vis_pitch)
            .saturating_mul(pixel_pitch);
        let y_min = y.saturating_mul(oyp.visible_lines) / ref_vis_lines;
        let y_max = (y.saturating_add(h)).saturating_mul(oyp.visible_lines) / ref_vis_lines;

        let rect_w = x_max - x_min;
        let rect_h = y_max - y_min;
        if rect_w <= 0 || rect_h <= 0 {
            continue;
        }

        for dy in 0..rect_h {
            fill_bytes(
                &mut oyp.pixels,
                (y_min + dy).saturating_mul(oyp.pitch).saturating_add(x_min),
                rect_w,
                color,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bitmap_dimensions() {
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
    fn test_background_fill_and_outline_rectangles() {
        let mut pic = Picture::new_i420(16, 16);
        puzzle_preset_desk_background(&mut pic, 16, 128, 128);
        assert!(pic.planes[Y_PLANE].pixels.iter().all(|&b| b == 16));
        assert!(pic.planes[U_PLANE].pixels.iter().all(|&b| b == 128));
        assert!(pic.planes[V_PLANE].pixels.iter().all(|&b| b == 128));

        // Fill a 6x6 rectangle at (4, 4) in Y plane coordinates -> 3x3 in U/V planes.
        puzzle_fill_rectangle(&mut pic, 4, 4, 6, 6, 200, 64, 192);
        assert_eq!(pic.planes[Y_PLANE].pixels[4 * 16 + 4], 200);
        assert_eq!(pic.planes[Y_PLANE].pixels[9 * 16 + 9], 200);
        assert_eq!(pic.planes[Y_PLANE].pixels[3 * 16 + 4], 16);
        assert_eq!(pic.planes[U_PLANE].pixels[2 * 8 + 2], 64);
        assert_eq!(pic.planes[V_PLANE].pixels[4 * 8 + 4], 192);

        // Draw an outline rectangle inside a clean background.
        puzzle_preset_desk_background(&mut pic, 10, 128, 128);
        puzzle_draw_rectangle(&mut pic, 2, 2, 6, 6, 240, 200, 50);
        // Top, bottom, left, right borders are 240; interior (4,4) stays 10.
        assert_eq!(pic.planes[Y_PLANE].pixels[2 * 16 + 4], 240);
        assert_eq!(pic.planes[Y_PLANE].pixels[7 * 16 + 4], 240);
        assert_eq!(pic.planes[Y_PLANE].pixels[4 * 16 + 2], 240);
        assert_eq!(pic.planes[Y_PLANE].pixels[4 * 16 + 7], 240);
        assert_eq!(pic.planes[Y_PLANE].pixels[4 * 16 + 4], 10);
    }

    #[test]
    fn test_draw_borders_and_preview() {
        let mut pic_in = Picture::new(vec![Plane::new(10, 10, 1)]);
        for y in 0..10 {
            for x in 0..10 {
                pic_in.planes[0].pixels[y * 10 + x] = (y * 10 + x) as u8;
            }
        }
        let mut pic_out = Picture::new(vec![Plane::new(10, 10, 1)]);
        puzzle_preset_desk_background(&mut pic_out, 255, 0, 0);

        let pplane = PuzzlePlane {
            width: 10,
            lines: 10,
            pitch: 10,
            visible_pitch: 10,
            border_width: 2,
            border_lines: 2,
            pixel_pitch: 1,
        };
        let mut sys = PuzzleFilterSys {
            pict_planes: vec![pplane],
            desk_planes: vec![pplane],
            current_param: PuzzleParam { preview_size: 50 },
            preview_pos: 0,
        };

        puzzle_draw_borders(&sys, &pic_in, &mut pic_out);
        // Border pixels match pic_in, center pixel remains 255.
        assert_eq!(pic_out.planes[0].pixels[0], 0);
        assert_eq!(pic_out.planes[0].pixels[9 * 10 + 9], 99);
        assert_eq!(pic_out.planes[0].pixels[5 * 10 + 0], 50);
        assert_eq!(pic_out.planes[0].pixels[5 * 10 + 9], 59);
        assert_eq!(pic_out.planes[0].pixels[5 * 10 + 5], 255);

        // Preview at 50% (5x5) in bottom-right corner (preview_pos = 2).
        // Offset x = 10 - 1 - 5 = 4, offset y = 10 - 1 - 5 = 4.
        sys.preview_pos = 2;
        puzzle_draw_preview(&sys, &pic_in, &mut pic_out);
        // Preview (0,0) samples pic_in(0,0) = 0 -> placed at (4,4).
        assert_eq!(pic_out.planes[0].pixels[4 * 10 + 4], 0);
        // Preview (2,1) samples pic_in(4,2) = 24 -> placed at (6,5).
        assert_eq!(pic_out.planes[0].pixels[5 * 10 + 6], 24);
    }

    #[test]
    fn test_draw_sign_contrast_and_reverse() {
        let mut pic = Picture::new(vec![Plane::new(16, 16, 1)]);
        // Dark background (40 < 0x7F) => 'o' becomes 0xFF, '.' becomes 40/2 + 255/2 = 147.
        puzzle_preset_desk_background(&mut pic, 40, 128, 128);
        puzzle_draw_sign(
            &mut pic,
            1,
            1,
            ARROW_WIDTH as i32,
            ARROW_LINES as i32,
            &PPSZ_ROT_ARROW_SIGN,
            false,
        );
        // Row 0 of PPSZ_ROT_ARROW_SIGN is "    .ooo.    "
        assert_eq!(pic.planes[Y_PLANE].pixels[16 + 1 + 4], 147);
        assert_eq!(pic.planes[Y_PLANE].pixels[16 + 1 + 5], 0xFF);
        assert_eq!(pic.planes[Y_PLANE].pixels[16 + 1 + 6], 0xFF);
        assert_eq!(pic.planes[Y_PLANE].pixels[16 + 1 + 3], 40);

        // Bright background (200 >= 0x7F) with reverse = true => 'o' becomes 0x00.
        puzzle_preset_desk_background(&mut pic, 200, 128, 128);
        let tiny_sign = ["o. "];
        puzzle_draw_sign(&mut pic, 2, 2, 3, 1, &tiny_sign, true);
        // Reversed "o. " -> " .o" at x=2,3,4
        assert_eq!(pic.planes[Y_PLANE].pixels[2 * 16 + 2], 200);
        assert_eq!(pic.planes[Y_PLANE].pixels[2 * 16 + 3], 100);
        assert_eq!(pic.planes[Y_PLANE].pixels[2 * 16 + 4], 0x00);
    }
}
