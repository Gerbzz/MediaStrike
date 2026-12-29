//! Pure-Rust port of `videolan/vlc` `modules/video_filter/puzzle/puzzle_pce.c`
//! (Puzzle game filter - pieces geometry, Bezier shape generation, and rendering).
//!
//! Upstream provenance:
//! - Source: `modules/video_filter/puzzle/puzzle_pce.c` (and accompanying `puzzle_pce.h` contracts)
//! - Copyright (C) 2013 Vianney Boyer
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Number of distinct randomized Bezier jigsaw edge templates.
pub const SHAPES_QTY: usize = 20;

/// Total piece edge-shape slots: 4 sides * 2 polarities * (1 flat border + `SHAPES_QTY` Bezier shapes).
pub const PIECE_TYPE_NBR: usize = 4 * 2 * (1 + SHAPES_QTY);

/// Shape border selector: top edge.
pub const PUZZLE_SHAPE_TOP: u8 = 1;
/// Shape border selector: left edge.
pub const PUZZLE_SHAPE_LEFT: u8 = 2;
/// Shape border selector: right edge.
pub const PUZZLE_SHAPE_RIGHT: u8 = 4;
/// Shape border selector: bottom edge.
pub const PUZZLE_SHAPE_BTM: u8 = 8;

/// Sentinel piece index indicating no piece was found.
pub const NO_PCE: i32 = -1;

/// Maximum number of horizontal span sections per piece-shape scanline.
pub const MAX_SECT: usize = 10;

/// 2D floating-point Bezier control point (`point_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Point {
    pub f_x: f32,
    pub f_y: f32,
}

impl Point {
    pub const fn new(f_x: f32, f_y: f32) -> Self {
        Self { f_x, f_y }
    }
}

/// Horizontal run-length section inside a piece shape row (`row_section_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct RowSection {
    /// `0` = fill pixels from source image; `1` = transparent offset skip.
    pub i_type: u8,
    pub i_width: i32,
}

/// Single scanline of a piece quarter-shape (`piece_shape_row_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PieceShapeRow {
    pub ps_row_section: Vec<RowSection>,
}

/// Pre-baked scanline mask for one side of a puzzle piece in one plane (`piece_shape_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PieceShape {
    pub i_first_row_offset: i32,
    pub ps_piece_shape_row: Vec<PieceShapeRow>,
}

/// Per-plane coordinates and dimensions of a puzzle piece (`piece_in_plane_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PieceInPlane {
    pub i_original_x: i32,
    pub i_original_y: i32,
    pub i_actual_x: i32,
    pub i_actual_y: i32,
    pub i_width: i32,
    pub i_lines: i32,
}

/// Complete puzzle piece state (`piece_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Piece {
    pub i_original_row: i32,
    pub i_original_col: i32,

    pub i_top_shape: usize,
    pub i_btm_shape: usize,
    pub i_right_shape: usize,
    pub i_left_shape: usize,

    pub ps_piece_in_plane: Vec<PieceInPlane>,

    pub b_finished: bool,
    pub b_overlap: bool,

    /// Orientation: `0` = 0 deg, `1` = 90 deg, `2` = 180 deg, `3` = 270 deg.
    pub i_actual_angle: i8,
    /// Mirror factor: `+1` = normal, `-1` = horizontally mirrored.
    pub i_actual_mirror: i32,

    pub i_step_x_x: i32,
    pub i_step_x_y: i32,
    pub i_step_y_y: i32,
    pub i_step_y_x: i32,

    pub i_orx: i32,
    pub i_oty: i32,
    pub i_olx: i32,
    pub i_oby: i32,

    pub i_tlx: i32,
    pub i_tly: i32,
    pub i_trx: i32,
    pub i_try: i32,
    pub i_blx: i32,
    pub i_bly: i32,
    pub i_brx: i32,
    pub i_bry: i32,

    pub i_max_x: i32,
    pub i_min_x: i32,
    pub i_max_y: i32,
    pub i_min_y: i32,
    pub i_center_x: i32,
    pub i_center_y: i32,

    pub i_group_id: u32,
}

/// Desk plane geometry descriptor (`puzzle_plane_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PuzzlePlane {
    pub i_preview_width: i32,
    pub i_preview_lines: i32,
    pub i_border_width: i32,
    pub i_border_lines: i32,
    pub i_pce_max_width: i32,
    pub i_pce_max_lines: i32,
    pub i_width: i32,
    pub i_lines: i32,
    pub i_pitch: i32,
    pub i_visible_pitch: i32,
    pub i_pixel_pitch: u8,
}

/// Puzzle grid layout entry (`puzzle_array_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PuzzleArrayEntry {
    pub i_x: i32,
    pub i_y: i32,
    pub i_width: i32,
    pub i_lines: i32,
}

/// Puzzle configuration parameters (`param_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PuzzleParam {
    pub i_rows: i32,
    pub i_cols: i32,
    pub i_pict_width: i32,
    pub i_pict_height: i32,
    pub i_desk_width: i32,
    pub i_desk_height: i32,
    pub i_piece_types: i32,
    pub i_pieces_nbr: u32,
    pub i_preview_size: i32,
    pub i_shape_size: i32,
    pub i_border: i32,
    pub i_planes: u8,
    pub b_preview: bool,
    pub b_blackslot: bool,
    pub b_near: bool,
    pub b_advanced: bool,
    pub i_mode: u8,
    /// `0` = none, `1` = 0/180, `2` = 0/90/180/270, `3` = 0/90/180/270 + mirror.
    pub i_rotate: u8,
    pub i_auto_shuffle_speed: i32,
    pub i_auto_solve_speed: i32,
}

/// Single planar image buffer (`plane_t` inside `picture_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PicturePlane {
    pub p_pixels: Vec<u8>,
    pub i_pitch: i32,
    pub i_pixel_pitch: i32,
    pub i_visible_lines: i32,
}

/// Multi-plane video picture (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Picture {
    pub planes: Vec<PicturePlane>,
}

/// Puzzle filter runtime state (`filter_sys_t` / `filter_t` slice needed by piece routines).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PuzzleFilter {
    pub b_shape_init: bool,
    pub s_allocated: PuzzleParam,
    pub s_current_param: PuzzleParam,
    pub i_mouse_x: i32,
    pub i_mouse_y: i32,
    pub i_pointed_pce: i16,
    pub pi_group_qty: Vec<i32>,
    pub ps_puzzle_array: Option<Vec<Vec<Vec<PuzzleArrayEntry>>>>,
    pub ps_pieces_shapes: Option<Vec<Vec<PieceShape>>>,
    pub ps_pieces: Vec<Piece>,
    pub ps_desk_planes: Vec<PuzzlePlane>,
    pub ps_bezier_pts_h: Vec<Vec<Point>>,
}

/// Axis selector for `bezier_val`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum Axis {
    X,
    Y,
}

#[inline]
fn bezier_val(ps_pt: &[Point], f_sub_t: f32, i_main_t: usize, axis: Axis) -> f32 {
    let one_minus_t = 1.0 - f_sub_t;
    let b0 = one_minus_t * one_minus_t * one_minus_t;
    let b1 = 3.0 * f_sub_t * one_minus_t * one_minus_t;
    let b2 = 3.0 * f_sub_t * f_sub_t * one_minus_t;
    let b3 = f_sub_t * f_sub_t * f_sub_t;

    let base = 3 * i_main_t;
    let coord = |p: Point| match axis {
        Axis::X => p.f_x,
        Axis::Y => p.f_y,
    };

    b0 * coord(ps_pt[base])
        + b1 * coord(ps_pt[base + 1])
        + b2 * coord(ps_pt[base + 2])
        + b3 * coord(ps_pt[base + 3])
}

fn puzzle_scale_curve_h(
    i_width: i32,
    i_lines: i32,
    i_pts_nbr: u8,
    ps_pt: &[Point],
    i_shape_size: i32,
) -> Option<Vec<Point>> {
    if i_pts_nbr < 2 || i_width <= 0 || i_lines <= 0 {
        return None;
    }
    let i_last_pt = 3 * (i_pts_nbr as usize - 1) + 1;
    if ps_pt.len() < i_last_pt {
        return None;
    }

    let f_x_ratio = (i_width as f32) / 2.0;
    let f_y_ratio = (i_lines as f32) / 2.0;
    let f_x_offset = (i_width as f32) / 2.0;
    let f_y_offset = 0.0_f32;

    let mut f_current_scale = 1.0_f32;
    let mut ps_new_pt = vec![Point::default(); i_last_pt];
    let mut b_fit;

    loop {
        b_fit = true;
        for i_p in 0..i_last_pt {
            if i_p == 0 || i_p == 1 || i_p == i_last_pt - 2 || i_p == i_last_pt - 1 {
                ps_new_pt[i_p].f_x = ps_pt[i_p].f_x * f_x_ratio + f_x_offset;
            } else {
                ps_new_pt[i_p].f_x = ps_pt[i_p].f_x * f_x_ratio * f_current_scale + f_x_offset;
            }
            ps_new_pt[i_p].f_y = ps_pt[i_p].f_y * f_y_ratio * f_current_scale + f_y_offset;
        }

        let mut f_t = 0.0_f32;
        while f_t <= (i_pts_nbr - 1) as f32 {
            let mut i_main_t = f_t.floor() as usize;
            if i_main_t >= (i_pts_nbr - 1) as usize {
                i_main_t = (i_pts_nbr - 2) as usize;
            }
            let f_sub_t = f_t - (i_main_t as f32);

            let f_bez_x = bezier_val(&ps_new_pt, f_sub_t, i_main_t, Axis::X);
            let f_bez_y = bezier_val(&ps_new_pt, f_sub_t, i_main_t, Axis::Y);

            let slope = 0.9_f32 * (i_lines as f32) / (i_width as f32);
            if f_bez_x < (i_width as f32) / 2.0 {
                if f_bez_y.abs() > f_bez_x * slope {
                    b_fit = false;
                }
            } else if f_bez_y.abs() > ((i_width as f32) - f_bez_x) * slope {
                b_fit = false;
            }

            f_t += 0.1;
        }

        if !b_fit {
            f_current_scale *= 0.9;
        }
        if b_fit || f_current_scale <= 0.1 {
            break;
        }
    }

    if !b_fit {
        return None;
    }

    f_current_scale *= 0.5 + 0.5 * (i_shape_size as f32) / 100.0;
    for i_p in 0..i_last_pt {
        if i_p == 0 || i_p == 1 || i_p == i_last_pt - 2 || i_p == i_last_pt - 1 {
            ps_new_pt[i_p].f_x = ps_pt[i_p].f_x * f_x_ratio + f_x_offset;
        } else {
            ps_new_pt[i_p].f_x = ps_pt[i_p].f_x * f_x_ratio * f_current_scale + f_x_offset;
        }
        ps_new_pt[i_p].f_y = ps_pt[i_p].f_y * f_y_ratio * f_current_scale + f_y_offset;
    }

    Some(ps_new_pt)
}

fn puzzle_curve_h_2_v(i_pts_nbr: u8, ps_pt: &[Point]) -> Option<Vec<Point>> {
    if i_pts_nbr < 2 {
        return None;
    }
    let count = 3 * (i_pts_nbr as usize - 1) + 1;
    if ps_pt.len() < count {
        return None;
    }
    Some(
        ps_pt[..count]
            .iter()
            .map(|p| Point::new(p.f_y, p.f_x))
            .collect(),
    )
}

fn puzzle_h_2_scale_curve_v(
    i_width: i32,
    i_lines: i32,
    i_pts_nbr: u8,
    ps_pt: &[Point],
    i_shape_size: i32,
) -> Option<Vec<Point>> {
    let bezier_scale_h = puzzle_scale_curve_h(i_lines, i_width, i_pts_nbr, ps_pt, i_shape_size)?;
    puzzle_curve_h_2_v(i_pts_nbr, &bezier_scale_h)
}

fn puzzle_curve_h_2_negative(i_pts_nbr: u8, ps_pt: &[Point]) -> Option<Vec<Point>> {
    if i_pts_nbr < 2 {
        return None;
    }
    let count = 3 * (i_pts_nbr as usize - 1) + 1;
    if ps_pt.len() < count {
        return None;
    }
    Some(
        ps_pt[..count]
            .iter()
            .map(|p| Point::new(p.f_x, -p.f_y))
            .collect(),
    )
}

fn puzzle_curve_v_2_negative(i_pts_nbr: u8, ps_pt: &[Point]) -> Option<Vec<Point>> {
    if i_pts_nbr < 2 {
        return None;
    }
    let count = 3 * (i_pts_nbr as usize - 1) + 1;
    if ps_pt.len() < count {
        return None;
    }
    Some(
        ps_pt[..count]
            .iter()
            .map(|p| Point::new(-p.f_x, p.f_y))
            .collect(),
    )
}

/// Allocate and compute all border and Bezier piece shapes (`puzzle_bake_pieces_shapes`).
pub fn puzzle_bake_pieces_shapes(p_filter: &mut PuzzleFilter) -> VlcResult<()> {
    puzzle_free_ps_pieces_shapes(p_filter);

    let i_planes = p_filter.s_allocated.i_planes as usize;
    if i_planes == 0
        || p_filter.ps_desk_planes.len() < i_planes
        || p_filter.ps_bezier_pts_h.len() < SHAPES_QTY
    {
        return Err(VlcError::InvalidArg(
            "invalid plane or Bezier template count for puzzle_bake_pieces_shapes".to_owned(),
        ));
    }

    let mut shapes = vec![vec![PieceShape::default(); i_planes]; PIECE_TYPE_NBR];
    let mut i_currect_shape = 0usize;

    for i_plane in 0..i_planes {
        let p = i_plane as u8;
        shapes[i_currect_shape][i_plane] = puzzle_generate_sect_border(p_filter, p, PUZZLE_SHAPE_LEFT)?;
        shapes[i_currect_shape + 1][i_plane] =
            puzzle_generate_sect_border(p_filter, p, PUZZLE_SHAPE_LEFT)?;
        shapes[i_currect_shape + 2][i_plane] =
            puzzle_generate_sect_border(p_filter, p, PUZZLE_SHAPE_TOP)?;
        shapes[i_currect_shape + 3][i_plane] =
            puzzle_generate_sect_border(p_filter, p, PUZZLE_SHAPE_TOP)?;
        shapes[i_currect_shape + 4][i_plane] =
            puzzle_generate_sect_border(p_filter, p, PUZZLE_SHAPE_BTM)?;
        shapes[i_currect_shape + 5][i_plane] =
            puzzle_generate_sect_border(p_filter, p, PUZZLE_SHAPE_BTM)?;
        shapes[i_currect_shape + 6][i_plane] =
            puzzle_generate_sect_border(p_filter, p, PUZZLE_SHAPE_RIGHT)?;
        shapes[i_currect_shape + 7][i_plane] =
            puzzle_generate_sect_border(p_filter, p, PUZZLE_SHAPE_RIGHT)?;
    }

    i_currect_shape += 8;

    let i_width = p_filter.ps_desk_planes[0].i_pce_max_width;
    let i_lines = p_filter.ps_desk_planes[0].i_pce_max_lines;
    let i_shape_size = p_filter.s_allocated.i_shape_size;

    for i_shape in 0..SHAPES_QTY {
        let base_pts = &p_filter.ps_bezier_pts_h[i_shape];
        let ps_scale_pts_h = puzzle_scale_curve_h(i_width, i_lines, 7, base_pts, i_shape_size)
            .ok_or_else(|| VlcError::Generic("failed to scale horizontal Bezier curve".to_owned()))?;
        let ps_scale_pts_v = puzzle_h_2_scale_curve_v(i_width, i_lines, 7, base_pts, i_shape_size)
            .ok_or_else(|| VlcError::Generic("failed to scale vertical Bezier curve".to_owned()))?;
        let ps_neg_pts_h = puzzle_curve_h_2_negative(7, &ps_scale_pts_h)
            .ok_or_else(|| VlcError::Generic("failed to negate horizontal Bezier curve".to_owned()))?;
        let ps_neg_pts_v = puzzle_curve_v_2_negative(7, &ps_scale_pts_v)
            .ok_or_else(|| VlcError::Generic("failed to negate vertical Bezier curve".to_owned()))?;

        for i_plane in 0..i_planes {
            let p = i_plane as u8;
            let left_pos =
                puzzle_generate_sect_bezier(p_filter, 7, &ps_scale_pts_v, p, PUZZLE_SHAPE_LEFT)?;
            let left_neg =
                puzzle_generate_sect_bezier(p_filter, 7, &ps_neg_pts_v, p, PUZZLE_SHAPE_LEFT)?;
            let top_pos =
                puzzle_generate_sect_bezier(p_filter, 7, &ps_scale_pts_h, p, PUZZLE_SHAPE_TOP)?;
            let top_neg =
                puzzle_generate_sect_bezier(p_filter, 7, &ps_neg_pts_h, p, PUZZLE_SHAPE_TOP)?;

            let btm_pos = puzzle_generate_sect_top2btm(p_filter, &top_pos, p)?;
            let btm_neg = puzzle_generate_sect_top2btm(p_filter, &top_neg, p)?;
            let right_pos = puzzle_generate_sect_left2right(p_filter, &left_pos, p)?;
            let right_neg = puzzle_generate_sect_left2right(p_filter, &left_neg, p)?;

            shapes[i_currect_shape][i_plane] = left_pos;
            shapes[i_currect_shape + 1][i_plane] = left_neg;
            shapes[i_currect_shape + 2][i_plane] = top_pos;
            shapes[i_currect_shape + 3][i_plane] = top_neg;
            shapes[i_currect_shape + 4][i_plane] = btm_pos;
            shapes[i_currect_shape + 5][i_plane] = btm_neg;
            shapes[i_currect_shape + 6][i_plane] = right_pos;
            shapes[i_currect_shape + 7][i_plane] = right_neg;
        }

        i_currect_shape += 8;
    }

    p_filter.ps_pieces_shapes = Some(shapes);
    p_filter.b_shape_init = true;

    Ok(())
}

/// Free allocated piece shapes data (`puzzle_free_ps_pieces_shapes`).
pub fn puzzle_free_ps_pieces_shapes(p_filter: &mut PuzzleFilter) {
    p_filter.ps_pieces_shapes = None;
}

/// Use piece bounding corners to find the piece at `(i_x, i_y)` excluding `i_except` (`puzzle_find_piece`).
pub fn puzzle_find_piece(
    p_filter: &PuzzleFilter,
    i_x: i32,
    i_y: i32,
    i_except: i32,
) -> i32 {
    let limit = (p_filter.s_allocated.i_pieces_nbr as usize).min(p_filter.ps_pieces.len());
    for (i, ps_current_piece) in p_filter.ps_pieces[..limit].iter().enumerate() {
        if ps_current_piece.i_min_x <= i_x
            && ps_current_piece.i_max_x >= i_x
            && ps_current_piece.i_min_y <= i_y
            && ps_current_piece.i_max_y >= i_y
            && (i as i32) != i_except
        {
            return i as i32;
        }
    }
    NO_PCE
}

/// Calculate corners location, step vectors, bounding box, and overlap (`puzzle_calculate_corners`).
pub fn puzzle_calculate_corners(p_filter: &mut PuzzleFilter, i_piece: i32) {
    if i_piece < 0 {
        return;
    }
    let idx = i_piece as usize;
    if idx >= p_filter.ps_pieces.len() || p_filter.ps_desk_planes.is_empty() {
        return;
    }

    {
        let ps_piece = &mut p_filter.ps_pieces[idx];
        match ps_piece.i_actual_angle {
            0 => {
                ps_piece.i_step_x_x = ps_piece.i_actual_mirror;
                ps_piece.i_step_x_y = 0;
                ps_piece.i_step_y_y = 1;
                ps_piece.i_step_y_x = 0;
            }
            1 => {
                ps_piece.i_step_x_x = 0;
                ps_piece.i_step_x_y = -ps_piece.i_actual_mirror;
                ps_piece.i_step_y_y = 0;
                ps_piece.i_step_y_x = 1;
            }
            2 => {
                ps_piece.i_step_x_x = -ps_piece.i_actual_mirror;
                ps_piece.i_step_x_y = 0;
                ps_piece.i_step_y_y = -1;
                ps_piece.i_step_y_x = 0;
            }
            3 => {
                ps_piece.i_step_x_x = 0;
                ps_piece.i_step_x_y = ps_piece.i_actual_mirror;
                ps_piece.i_step_y_y = 0;
                ps_piece.i_step_y_x = -1;
            }
            _ => {}
        }

        let plane0_x = ps_piece.ps_piece_in_plane[0].i_actual_x;
        let plane0_y = ps_piece.ps_piece_in_plane[0].i_actual_y;
        let desk0_w = p_filter.ps_desk_planes[0].i_width;
        let desk0_h = p_filter.ps_desk_planes[0].i_lines;

        let planes_limit = (p_filter.s_allocated.i_planes as usize)
            .min(ps_piece.ps_piece_in_plane.len())
            .min(p_filter.ps_desk_planes.len());

        for i_plane in 1..planes_limit {
            let desk_w = p_filter.ps_desk_planes[i_plane].i_width;
            let desk_h = p_filter.ps_desk_planes[i_plane].i_lines;
            if desk0_w != 0 {
                ps_piece.ps_piece_in_plane[i_plane].i_actual_x = plane0_x * desk_w / desk0_w;
            }
            if desk0_h != 0 {
                ps_piece.ps_piece_in_plane[i_plane].i_actual_y = plane0_y * desk_h / desk0_h;
            }
        }

        let i_width = ps_piece.ps_piece_in_plane[0].i_width;
        let i_lines = ps_piece.ps_piece_in_plane[0].i_lines;

        ps_piece.i_tlx = ps_piece.ps_piece_in_plane[0].i_actual_x;
        ps_piece.i_tly = ps_piece.ps_piece_in_plane[0].i_actual_y;
        ps_piece.i_trx = ps_piece.i_tlx + (i_width - 1) * ps_piece.i_step_x_x;
        ps_piece.i_try = ps_piece.i_tly + (i_width - 1) * ps_piece.i_step_x_y;
        ps_piece.i_brx =
            ps_piece.i_tlx + (i_width - 1) * ps_piece.i_step_x_x + (i_lines - 1) * ps_piece.i_step_y_x;
        ps_piece.i_bry =
            ps_piece.i_tly + (i_width - 1) * ps_piece.i_step_x_y + (i_lines - 1) * ps_piece.i_step_y_y;
        ps_piece.i_blx = ps_piece.i_tlx + (i_lines - 1) * ps_piece.i_step_y_x;
        ps_piece.i_bly = ps_piece.i_tly + (i_lines - 1) * ps_piece.i_step_y_y;

        ps_piece.i_max_x = ps_piece
            .i_tlx
            .max(ps_piece.i_trx)
            .max(ps_piece.i_blx)
            .max(ps_piece.i_brx);
        ps_piece.i_min_x = ps_piece
            .i_tlx
            .min(ps_piece.i_trx)
            .min(ps_piece.i_blx)
            .min(ps_piece.i_brx);
        ps_piece.i_max_y = ps_piece
            .i_tly
            .max(ps_piece.i_try)
            .max(ps_piece.i_bly)
            .max(ps_piece.i_bry);
        ps_piece.i_min_y = ps_piece
            .i_tly
            .min(ps_piece.i_try)
            .min(ps_piece.i_bly)
            .min(ps_piece.i_bry);

        ps_piece.i_center_x = (ps_piece.i_max_x + ps_piece.i_min_x) / 2;
        ps_piece.i_center_y = (ps_piece.i_max_y + ps_piece.i_min_y) / 2;
    }

    let center_x = p_filter.ps_pieces[idx].i_center_x;
    let center_y = p_filter.ps_pieces[idx].i_center_y;
    let group_id = p_filter.ps_pieces[idx].i_group_id as usize;

    let pce_overlap = puzzle_find_piece(p_filter, center_x, center_y, i_piece);
    if pce_overlap != NO_PCE
        && group_id < p_filter.pi_group_qty.len()
        && p_filter.pi_group_qty[group_id] == 1
    {
        p_filter.ps_pieces[idx].b_overlap = true;
    }
}

/// Rotate (and optionally mirror) a piece around `(i_center_x, i_center_y)` (`puzzle_rotate_pce`).
pub fn puzzle_rotate_pce(
    p_filter: &mut PuzzleFilter,
    i_piece: i32,
    i_rotate_mirror: i8,
    i_center_x: i32,
    i_center_y: i32,
    b_avoid_mirror: bool,
) {
    if p_filter.s_current_param.i_rotate == 0 {
        return;
    }
    if p_filter.s_current_param.i_rotate == 1 && i_rotate_mirror != 2 {
        return;
    }
    if i_piece < 0 || (i_piece as usize) >= p_filter.ps_pieces.len() {
        return;
    }

    let steps = i_rotate_mirror.unsigned_abs();
    let idx = i_piece as usize;

    for _ in 0..steps {
        let (i_tempx, i_tempy);
        {
            let ps_piece = &mut p_filter.ps_pieces[idx];
            if i_rotate_mirror > 0 {
                ps_piece.i_actual_angle = (ps_piece.i_actual_angle.wrapping_add(1)) & 0x03;
                i_tempx = -(i_center_y - ps_piece.ps_piece_in_plane[0].i_actual_y) + i_center_x;
                i_tempy = (i_center_x - ps_piece.ps_piece_in_plane[0].i_actual_x) + i_center_y;
            } else {
                ps_piece.i_actual_angle = (ps_piece.i_actual_angle.wrapping_sub(1)) & 0x03;
                i_tempx = (i_center_y - ps_piece.ps_piece_in_plane[0].i_actual_y) + i_center_x;
                i_tempy = -(i_center_x - ps_piece.ps_piece_in_plane[0].i_actual_x) + i_center_y;
            }

            ps_piece.ps_piece_in_plane[0].i_actual_x = i_tempx;
            ps_piece.ps_piece_in_plane[0].i_actual_y = i_tempy;

            if ps_piece.i_actual_angle == 0
                && p_filter.s_current_param.i_rotate == 3
                && !b_avoid_mirror
            {
                ps_piece.ps_piece_in_plane[0].i_actual_x =
                    2 * i_center_x - ps_piece.ps_piece_in_plane[0].i_actual_x;
                ps_piece.i_actual_mirror *= -1;
            }
        }

        puzzle_calculate_corners(p_filter, i_piece);
    }
}

/// Move all pieces belonging to the same group as `i_piece` by `(i_dx, i_dy)` (`puzzle_move_group`).
pub fn puzzle_move_group(p_filter: &mut PuzzleFilter, i_piece: i32, i_dx: i32, i_dy: i32) {
    if i_piece < 0 || (i_piece as usize) >= p_filter.ps_pieces.len() {
        return;
    }
    let i_group_id = p_filter.ps_pieces[i_piece as usize].i_group_id;
    let limit = (p_filter.s_allocated.i_pieces_nbr as usize).min(p_filter.ps_pieces.len());

    for i in 0..limit {
        if p_filter.ps_pieces[i].i_group_id == i_group_id {
            p_filter.ps_pieces[i].b_finished = false;
            p_filter.ps_pieces[i].ps_piece_in_plane[0].i_actual_x += i_dx;
            p_filter.ps_pieces[i].ps_piece_in_plane[0].i_actual_y += i_dy;
            puzzle_calculate_corners(p_filter, i as i32);
        }
    }
}

/// Copy one pixel element safely between source and destination plane buffers.
#[inline]
fn copy_pixel(
    p_src: &[u8],
    src_offset: isize,
    p_dst: &mut [u8],
    dst_offset: isize,
    pixel_pitch: usize,
) {
    if src_offset < 0 || dst_offset < 0 || pixel_pitch == 0 {
        return;
    }
    let s = src_offset as usize;
    let d = dst_offset as usize;
    if s + pixel_pitch <= p_src.len() && d + pixel_pitch <= p_dst.len() {
        p_dst[d..d + pixel_pitch].copy_from_slice(&p_src[s..s + pixel_pitch]);
    }
}

/// Draw straight rectangular piece (`angle == 0`, `mirror == 1`) in `i_plane` (`puzzle_drw_basic_pce_in_plane`).
pub fn puzzle_drw_basic_pce_in_plane(
    p_filter: &PuzzleFilter,
    p_pic_in: &Picture,
    p_pic_out: &mut Picture,
    i_plane: u8,
    ps_piece: &Piece,
) {
    if p_filter.ps_puzzle_array.is_none() || p_filter.ps_pieces.is_empty() {
        return;
    }
    let plane_idx = i_plane as usize;
    if plane_idx >= p_pic_in.planes.len()
        || plane_idx >= p_pic_out.planes.len()
        || plane_idx >= ps_piece.ps_piece_in_plane.len()
    {
        return;
    }

    let src_plane = &p_pic_in.planes[plane_idx];
    let dst_plane = &mut p_pic_out.planes[plane_idx];
    if src_plane.i_pixel_pitch <= 0 || dst_plane.i_pixel_pitch <= 0 {
        return;
    }

    let i_src_pitch = src_plane.i_pitch;
    let i_dst_pitch = dst_plane.i_pitch;
    let i_src_width = src_plane.i_pitch / src_plane.i_pixel_pitch;
    let i_dst_width = dst_plane.i_pitch / dst_plane.i_pixel_pitch;
    let i_pixel_pitch = dst_plane.i_pixel_pitch;
    let i_src_visible_lines = src_plane.i_visible_lines;
    let i_dst_visible_lines = dst_plane.i_visible_lines;

    let piece_plane = &ps_piece.ps_piece_in_plane[plane_idx];
    let i_desk_start_x = piece_plane.i_actual_x;
    let i_desk_start_y = piece_plane.i_actual_y;
    let i_pic_start_x = piece_plane.i_original_x;
    let i_pic_start_y = piece_plane.i_original_y;
    let i_width = piece_plane.i_width;
    let i_lines = piece_plane.i_lines;

    let i_ofs_x = 0.max((-i_desk_start_x).max(-i_pic_start_x));
    let i_count_x = i_width
        - 0.max(
            (i_desk_start_x + i_width - i_dst_width).max(i_pic_start_x + i_width - i_src_width),
        );
    let i_ofs_y = 0.max((-i_desk_start_y).max(-i_pic_start_y));
    let i_count_y = i_lines
        - 0.max(
            (i_desk_start_y + i_lines - i_dst_visible_lines)
                .max(i_pic_start_y + i_lines - i_src_visible_lines),
        );

    if i_count_x <= i_ofs_x || i_count_y <= i_ofs_y {
        return;
    }

    let copy_bytes = ((i_count_x - i_ofs_x) * i_pixel_pitch) as usize;
    for i_y in i_ofs_y..i_count_y {
        let dst_off =
            (i_desk_start_y + i_y) as isize * i_dst_pitch as isize
                + (i_desk_start_x + i_ofs_x) as isize * i_pixel_pitch as isize;
        let src_off =
            (i_pic_start_y + i_y) as isize * i_src_pitch as isize
                + (i_pic_start_x + i_ofs_x) as isize * i_pixel_pitch as isize;
        if dst_off >= 0 && src_off >= 0 {
            let d = dst_off as usize;
            let s = src_off as usize;
            if d + copy_bytes <= dst_plane.p_pixels.len()
                && s + copy_bytes <= src_plane.p_pixels.len()
            {
                dst_plane.p_pixels[d..d + copy_bytes]
                    .copy_from_slice(&src_plane.p_pixels[s..s + copy_bytes]);
            }
        }
    }
}

/// Draw rotated/mirrored rectangular piece in `i_plane` (`puzzle_drw_adv_pce_in_plane`).
pub fn puzzle_drw_adv_pce_in_plane(
    p_filter: &PuzzleFilter,
    p_pic_in: &Picture,
    p_pic_out: &mut Picture,
    i_plane: u8,
    ps_piece: &Piece,
) {
    if p_filter.ps_puzzle_array.is_none() || p_filter.ps_pieces.is_empty() {
        return;
    }
    let plane_idx = i_plane as usize;
    if plane_idx >= p_pic_in.planes.len()
        || plane_idx >= p_pic_out.planes.len()
        || plane_idx >= ps_piece.ps_piece_in_plane.len()
    {
        return;
    }

    let src_plane = &p_pic_in.planes[plane_idx];
    let dst_plane = &mut p_pic_out.planes[plane_idx];
    if src_plane.i_pixel_pitch <= 0 || dst_plane.i_pixel_pitch <= 0 {
        return;
    }

    let i_src_pitch = src_plane.i_pitch;
    let i_dst_pitch = dst_plane.i_pitch;
    let i_src_width = src_plane.i_pitch / src_plane.i_pixel_pitch;
    let i_dst_width = dst_plane.i_pitch / dst_plane.i_pixel_pitch;
    let i_pixel_pitch = dst_plane.i_pixel_pitch;
    let i_src_visible_lines = src_plane.i_visible_lines;
    let i_dst_visible_lines = dst_plane.i_visible_lines;

    let piece_plane = &ps_piece.ps_piece_in_plane[plane_idx];
    let i_desk_start_x = piece_plane.i_actual_x;
    let i_desk_start_y = piece_plane.i_actual_y;
    let i_pic_start_x = piece_plane.i_original_x;
    let i_pic_start_y = piece_plane.i_original_y;
    let i_width = piece_plane.i_width;
    let i_lines = piece_plane.i_lines;

    let pixel_bytes = i_pixel_pitch as usize;

    for i_y in 0..i_lines {
        let i_current_src_y = i_pic_start_y + i_y;
        if i_current_src_y >= 0 && i_current_src_y < i_src_visible_lines {
            for i_x in 0..i_width {
                let i_current_dst_x =
                    i_desk_start_x + i_x * ps_piece.i_step_x_x + i_y * ps_piece.i_step_y_x;
                let i_current_dst_y =
                    i_desk_start_y + i_x * ps_piece.i_step_x_y + i_y * ps_piece.i_step_y_y;
                let i_current_src_x = i_pic_start_x + i_x;

                if i_current_dst_x >= 0
                    && i_current_src_x >= 0
                    && i_current_dst_x < i_dst_width
                    && i_current_src_x < i_src_width
                    && i_current_dst_y >= 0
                    && i_current_dst_y < i_dst_visible_lines
                {
                    let dst_off = i_current_dst_y as isize * i_dst_pitch as isize
                        + i_current_dst_x as isize * i_pixel_pitch as isize;
                    let src_off = i_current_src_y as isize * i_src_pitch as isize
                        + i_current_src_x as isize * i_pixel_pitch as isize;
                    copy_pixel(
                        &src_plane.p_pixels,
                        src_off,
                        &mut dst_plane.p_pixels,
                        dst_off,
                        pixel_bytes,
                    );
                }
            }
        }
    }
}

/// Draw complex jigsaw-shaped piece in `i_plane` (`puzzle_drw_complex_pce_in_plane`).
pub fn puzzle_drw_complex_pce_in_plane(
    p_filter: &mut PuzzleFilter,
    p_pic_in: &Picture,
    p_pic_out: &mut Picture,
    i_plane: u8,
    i_pce: u32,
) {
    let piece_idx = i_pce as usize;
    let plane_idx = i_plane as usize;
    if p_filter.ps_puzzle_array.is_none()
        || piece_idx >= p_filter.ps_pieces.len()
        || plane_idx >= p_pic_in.planes.len()
        || plane_idx >= p_pic_out.planes.len()
    {
        return;
    }

    let shapes = match p_filter.ps_pieces_shapes.as_ref() {
        Some(s) => s,
        None => return,
    };

    let ps_piece = &p_filter.ps_pieces[piece_idx];
    if plane_idx >= ps_piece.ps_piece_in_plane.len() {
        return;
    }

    let src_plane = &p_pic_in.planes[plane_idx];
    let dst_plane = &mut p_pic_out.planes[plane_idx];
    if src_plane.i_pixel_pitch <= 0 || dst_plane.i_pixel_pitch <= 0 {
        return;
    }

    let i_src_pitch = src_plane.i_pitch;
    let i_dst_pitch = dst_plane.i_pitch;
    let i_src_width = src_plane.i_pitch / src_plane.i_pixel_pitch;
    let i_dst_width = dst_plane.i_pitch / dst_plane.i_pixel_pitch;
    let i_pixel_pitch = dst_plane.i_pixel_pitch;
    let i_src_visible_lines = src_plane.i_visible_lines;
    let i_dst_visible_lines = dst_plane.i_visible_lines;

    let piece_plane = &ps_piece.ps_piece_in_plane[plane_idx];
    let i_desk_start_x = piece_plane.i_actual_x;
    let i_desk_start_y = piece_plane.i_actual_y;
    let i_pic_start_x = piece_plane.i_original_x;
    let i_pic_start_y = piece_plane.i_original_y;

    let ps_top_shape = &shapes[ps_piece.i_top_shape][plane_idx];
    let ps_btm_shape = &shapes[ps_piece.i_btm_shape][plane_idx];
    let ps_right_shape = &shapes[ps_piece.i_right_shape][plane_idx];
    let ps_left_shape = &shapes[ps_piece.i_left_shape][plane_idx];

    let i_min_y = ps_top_shape.i_first_row_offset;
    let i_max_y = ps_btm_shape.i_first_row_offset + ps_btm_shape.ps_piece_shape_row.len() as i32 - 1;
    let pixel_bytes = i_pixel_pitch as usize;

    let mut pointed_hit = false;

    for i_y in i_min_y..=i_max_y {
        let i_current_src_y = i_pic_start_y + i_y;
        if i_current_src_y >= 0 && i_current_src_y < i_src_visible_lines {
            let mut i_sect_start_x = 0i32;

            for i_shape in 0..4u8 {
                let ps_shape = match i_shape {
                    0 => ps_left_shape,
                    1 => ps_top_shape,
                    2 => ps_btm_shape,
                    _ => ps_right_shape,
                };

                let i_r = i_y - ps_shape.i_first_row_offset;
                if i_r < 0 || (i_r as usize) >= ps_shape.ps_piece_shape_row.len() {
                    continue;
                }

                let ps_piece_shape_row = &ps_shape.ps_piece_shape_row[i_r as usize];
                for sec in &ps_piece_shape_row.ps_row_section {
                    if sec.i_type == 0 {
                        for i_x in 0..sec.i_width {
                            let i_current_dst_x = i_desk_start_x
                                + (i_sect_start_x + i_x) * ps_piece.i_step_x_x
                                + i_y * ps_piece.i_step_y_x;
                            let i_current_dst_y = i_desk_start_y
                                + (i_sect_start_x + i_x) * ps_piece.i_step_x_y
                                + i_y * ps_piece.i_step_y_y;
                            let i_current_src_x = i_pic_start_x + (i_sect_start_x + i_x);

                            if i_current_dst_x < 0
                                || i_current_dst_x >= i_dst_width
                                || i_current_src_x < 0
                                || i_current_src_x >= i_src_width
                                || i_current_dst_y < 0
                                || i_current_dst_y >= i_dst_visible_lines
                            {
                                continue;
                            }

                            let dst_off = i_current_dst_y as isize * i_dst_pitch as isize
                                + i_current_dst_x as isize * i_pixel_pitch as isize;
                            let src_off = i_current_src_y as isize * i_src_pitch as isize
                                + i_current_src_x as isize * i_pixel_pitch as isize;
                            copy_pixel(
                                &src_plane.p_pixels,
                                src_off,
                                &mut dst_plane.p_pixels,
                                dst_off,
                                pixel_bytes,
                            );

                            if i_plane == 0
                                && p_filter.i_mouse_x == i_current_dst_x
                                && p_filter.i_mouse_y == i_current_dst_y
                            {
                                pointed_hit = true;
                            }
                        }
                    }
                    i_sect_start_x += sec.i_width;
                }
            }
        }
    }

    if pointed_hit {
        p_filter.i_pointed_pce = i_pce as i16;
    }
}

/// Draw all puzzle pieces on the desk across all output planes (`puzzle_draw_pieces`).
pub fn puzzle_draw_pieces(p_filter: &mut PuzzleFilter, p_pic_in: &Picture, p_pic_out: &mut Picture) {
    if p_filter.ps_puzzle_array.is_none() || p_filter.ps_pieces.is_empty() {
        return;
    }

    let num_planes = p_pic_out.planes.len();
    let num_pieces = (p_filter.s_allocated.i_pieces_nbr as usize).min(p_filter.ps_pieces.len());

    for i_plane in 0..num_planes {
        let plane_u8 = i_plane as u8;
        for i in (0..num_pieces).rev() {
            let use_basic = !p_filter.s_current_param.b_advanced
                || (p_filter.ps_pieces[i].i_actual_mirror == 1
                    && p_filter.ps_pieces[i].i_actual_angle == 0
                    && p_filter.s_current_param.i_shape_size == 0);
            let use_adv = p_filter.s_current_param.i_shape_size == 0
                || p_filter.ps_pieces_shapes.is_none()
                || !p_filter.b_shape_init;

            if use_basic {
                let piece_snapshot = p_filter.ps_pieces[i].clone();
                puzzle_drw_basic_pce_in_plane(
                    p_filter,
                    p_pic_in,
                    p_pic_out,
                    plane_u8,
                    &piece_snapshot,
                );
            } else if use_adv {
                let piece_snapshot = p_filter.ps_pieces[i].clone();
                puzzle_drw_adv_pce_in_plane(
                    p_filter,
                    p_pic_in,
                    p_pic_out,
                    plane_u8,
                    &piece_snapshot,
                );
            } else {
                puzzle_drw_complex_pce_in_plane(p_filter, p_pic_in, p_pic_out, plane_u8, i as u32);
            }
        }
    }
}

/// Determine the diagonal junction coordinate between adjacent piece sectors (`puzzle_diagonal_limit`).
pub fn puzzle_diagonal_limit(
    p_filter: &PuzzleFilter,
    i_y: i32,
    b_left: bool,
    i_plane: u8,
) -> i32 {
    let plane = &p_filter.ps_desk_planes[i_plane as usize];
    if b_left ^ (i_y >= plane.i_pce_max_lines / 2) {
        (i_y * plane.i_pce_max_width) / plane.i_pce_max_lines
    } else {
        plane.i_pce_max_width - ((i_y * plane.i_pce_max_width) / plane.i_pce_max_lines)
    }
}

/// Generate scanline sections for a flat-border piece sector (`puzzle_generate_sect_border`).
pub fn puzzle_generate_sect_border(
    p_filter: &PuzzleFilter,
    i_plane: u8,
    i_border: u8,
) -> VlcResult<PieceShape> {
    let plane = p_filter
        .ps_desk_planes
        .get(i_plane as usize)
        .ok_or_else(|| VlcError::InvalidArg("plane index out of bounds".to_owned()))?;

    let i_width = plane.i_pce_max_width;
    let i_lines = plane.i_pce_max_lines;

    let i_min_y = if i_border != PUZZLE_SHAPE_BTM {
        0
    } else {
        i_lines / 2
    };
    let i_nb_y = if i_border != PUZZLE_SHAPE_TOP {
        i_lines - i_min_y
    } else {
        i_lines / 2 - i_min_y
    };

    let mut rows = Vec::with_capacity(i_nb_y.max(0) as usize);

    for i_y in i_min_y..(i_nb_y + i_min_y) {
        let mut pi_sects = [0i32; MAX_SECT];
        let mut i_sect = 0usize;

        pi_sects[i_sect] = match i_border {
            PUZZLE_SHAPE_TOP | PUZZLE_SHAPE_BTM => {
                (puzzle_diagonal_limit(p_filter, i_y, false, i_plane) - 1)
                    - (puzzle_diagonal_limit(p_filter, i_y, true, i_plane) - 1)
            }
            PUZZLE_SHAPE_RIGHT => i_width - puzzle_diagonal_limit(p_filter, i_y, false, i_plane),
            _ => puzzle_diagonal_limit(p_filter, i_y, true, i_plane),
        };
        i_sect += 1;

        let sections = (0..i_sect)
            .map(|i| RowSection {
                i_type: (i % 2) as u8,
                i_width: pi_sects[i],
            })
            .collect();

        rows.push(PieceShapeRow {
            ps_row_section: sections,
        });
    }

    Ok(PieceShape {
        i_first_row_offset: i_min_y,
        ps_piece_shape_row: rows,
    })
}

/// Determine minimum scaled Bezier X and Y coordinates across the curve (`puzzle_get_min_bezier`).
pub fn puzzle_get_min_bezier(
    f_x_ratio: f32,
    f_y_ratio: f32,
    ps_pt: &[Point],
    i_pts_nbr: u8,
) -> (f32, f32) {
    let mut f_min_curve_x = ps_pt[0].f_x * f_x_ratio;
    let mut f_min_curve_y = ps_pt[0].f_y * f_y_ratio;

    let mut f_t = 0.0_f32;
    while f_t <= (i_pts_nbr - 1) as f32 {
        let mut i_main_t = f_t.floor() as usize;
        if i_main_t >= (i_pts_nbr - 1) as usize {
            i_main_t = (i_pts_nbr - 2) as usize;
        }
        let f_sub_t = f_t - (i_main_t as f32);

        f_min_curve_x = f_min_curve_x.min(bezier_val(ps_pt, f_sub_t, i_main_t, Axis::X) * f_x_ratio);
        f_min_curve_y = f_min_curve_y.min(bezier_val(ps_pt, f_sub_t, i_main_t, Axis::Y) * f_y_ratio);

        f_t += 0.1;
    }

    (f_min_curve_x, f_min_curve_y)
}

/// Detect all Bezier curve intersections with scanline `i_y` (`puzzle_detect_curve`).
#[allow(clippy::too_many_arguments)]
pub fn puzzle_detect_curve(
    p_filter: &PuzzleFilter,
    i_y: i32,
    f_x_ratio: f32,
    f_y_ratio: f32,
    ps_pt: &[Point],
    i_pts_nbr: u8,
    i_border: u8,
    i_plane: u8,
    pi_sects: &mut [i32; MAX_SECT],
) -> usize {
    let mut f_xo = ps_pt[0].f_x * f_x_ratio;
    let mut f_yo = ps_pt[0].f_y * f_y_ratio;
    let mut i_sect = 0usize;

    let y_mid = (i_y as f32) + 0.5;
    let mut f_t = 0.0_f32;
    while f_t <= (i_pts_nbr - 1) as f32 {
        let mut i_main_t = f_t.floor() as usize;
        if i_main_t >= (i_pts_nbr - 1) as usize {
            i_main_t = (i_pts_nbr - 2) as usize;
        }
        let f_sub_t = f_t - (i_main_t as f32);

        let f_xd = bezier_val(ps_pt, f_sub_t, i_main_t, Axis::X) * f_x_ratio;
        let f_yd = bezier_val(ps_pt, f_sub_t, i_main_t, Axis::Y) * f_y_ratio;

        if (f_yo < y_mid && f_yd >= y_mid) || (f_yo > y_mid && f_yd <= y_mid) {
            pi_sects[i_sect] = ((y_mid - f_yo) * (f_xd - f_xo) / (f_yd - f_yo) + f_xo).floor() as i32;
            if i_sect < MAX_SECT - 1 {
                i_sect += 1;
            }
        }

        f_xo = f_xd;
        f_yo = f_yd;
        f_t += 0.1;
    }

    if i_y >= 0 {
        pi_sects[i_sect] = if i_border == PUZZLE_SHAPE_TOP {
            puzzle_diagonal_limit(p_filter, i_y, false, i_plane)
        } else {
            puzzle_diagonal_limit(p_filter, i_y, true, i_plane)
        };
        if i_sect < MAX_SECT - 1 {
            i_sect += 1;
        }
    }

    pi_sects[..i_sect].sort_unstable();
    i_sect
}

/// Generate scanline section lists for a Bezier sector (`puzzle_generate_shape_lines`).
#[allow(clippy::too_many_arguments)]
pub fn puzzle_generate_shape_lines(
    p_filter: &PuzzleFilter,
    ps_piece_shape: &mut PieceShape,
    i_min_y: i32,
    i_nb_y: i32,
    f_x_ratio: f32,
    f_y_ratio: f32,
    ps_pt: &[Point],
    i_pts_nbr: u8,
    i_border: u8,
    i_plane: u8,
) -> VlcResult<()> {
    let mut rows = Vec::with_capacity(i_nb_y.max(0) as usize);

    for i_y in i_min_y..(i_nb_y + i_min_y) {
        let mut pi_sects = [0i32; MAX_SECT];
        let i_sect = puzzle_detect_curve(
            p_filter,
            i_y,
            f_x_ratio,
            f_y_ratio,
            ps_pt,
            i_pts_nbr,
            i_border,
            i_plane,
            &mut pi_sects,
        );

        let mut i_last_x = if i_border == PUZZLE_SHAPE_TOP && i_y >= 0 {
            puzzle_diagonal_limit(p_filter, i_y, true, i_plane)
        } else {
            0
        };

        for sect in &mut pi_sects[..i_sect] {
            let i_current_x = *sect;
            *sect = i_current_x - i_last_x;
            i_last_x = i_current_x;
        }

        let sections: Vec<RowSection> = match i_border {
            PUZZLE_SHAPE_TOP => {
                if i_y >= 0 {
                    (0..i_sect)
                        .map(|i| RowSection {
                            i_type: (i % 2) as u8,
                            i_width: pi_sects[i],
                        })
                        .collect()
                } else {
                    (0..i_sect)
                        .map(|i| RowSection {
                            i_type: ((i + 1) % 2) as u8,
                            i_width: pi_sects[i],
                        })
                        .collect()
                }
            }
            PUZZLE_SHAPE_LEFT => (0..i_sect)
                .map(|i| RowSection {
                    i_type: ((i + 1) % 2) as u8,
                    i_width: pi_sects[i],
                })
                .collect(),
            _ => Vec::new(),
        };

        rows.push(PieceShapeRow {
            ps_row_section: sections,
        });
    }

    ps_piece_shape.ps_piece_shape_row = rows;
    Ok(())
}

/// Generate scanlines for a Bezier-curved piece sector (`puzzle_generate_sect_bezier`).
pub fn puzzle_generate_sect_bezier(
    p_filter: &PuzzleFilter,
    i_pts_nbr: u8,
    ps_pt: &[Point],
    i_plane: u8,
    i_border: u8,
) -> VlcResult<PieceShape> {
    if i_pts_nbr < 2 || ps_pt.is_empty() {
        return Err(VlcError::InvalidArg("empty Bezier point slice".to_owned()));
    }
    let plane = p_filter
        .ps_desk_planes
        .get(i_plane as usize)
        .ok_or_else(|| VlcError::InvalidArg("plane index out of bounds".to_owned()))?;
    let plane0 = &p_filter.ps_desk_planes[0];
    if plane0.i_pce_max_width == 0 || plane0.i_pce_max_lines == 0 {
        return Err(VlcError::InvalidArg(
            "zero piece dimensions on plane 0".to_owned(),
        ));
    }

    let f_x_ratio = (plane.i_pce_max_width as f32) / (plane0.i_pce_max_width as f32);
    let f_y_ratio = (plane.i_pce_max_lines as f32) / (plane0.i_pce_max_lines as f32);

    let (_f_min_curve_x, mut f_min_curve_y) =
        puzzle_get_min_bezier(f_x_ratio, f_y_ratio, ps_pt, i_pts_nbr);
    f_min_curve_y = 0.0_f32.min(f_min_curve_y.floor());

    let i_min_y = if i_border == PUZZLE_SHAPE_TOP {
        f_min_curve_y.floor() as i32
    } else {
        0
    };
    let i_nb_y = if i_border == PUZZLE_SHAPE_TOP {
        plane.i_pce_max_lines / 2 - i_min_y
    } else {
        plane.i_pce_max_lines
    };

    let mut shape = PieceShape {
        i_first_row_offset: i_min_y,
        ps_piece_shape_row: Vec::new(),
    };

    puzzle_generate_shape_lines(
        p_filter,
        &mut shape,
        i_min_y,
        i_nb_y,
        f_x_ratio,
        f_y_ratio,
        ps_pt,
        i_pts_nbr,
        i_border,
        i_plane,
    )?;

    Ok(shape)
}

/// Generate Right sector shape data by mirroring Left sector shape data (`puzzle_generate_sectLeft2Right`).
pub fn puzzle_generate_sect_left2right(
    p_filter: &PuzzleFilter,
    ps_left_piece_shape: &PieceShape,
    i_plane: u8,
) -> VlcResult<PieceShape> {
    let plane = p_filter
        .ps_desk_planes
        .get(i_plane as usize)
        .ok_or_else(|| VlcError::InvalidArg("plane index out of bounds".to_owned()))?;

    let i_min_y = ps_left_piece_shape.i_first_row_offset;
    let i_nb_y = ps_left_piece_shape.ps_piece_shape_row.len() as i32;
    let i_width = plane.i_pce_max_width;

    let mut rows = Vec::with_capacity(i_nb_y as usize);

    for i_y in i_min_y..(i_nb_y + i_min_y) {
        let i_row = (i_y - i_min_y) as usize;
        let i_left_width = puzzle_diagonal_limit(p_filter, i_y, true, i_plane);
        let i_right_width = i_width - puzzle_diagonal_limit(p_filter, i_y, false, i_plane);

        let left_sections = &ps_left_piece_shape.ps_piece_shape_row[i_row].ps_row_section;
        let i_section_nbr = left_sections.len();

        let mut right_sections = Vec::with_capacity(i_section_nbr);
        for i_s in 0..i_section_nbr {
            let src_sec = left_sections[i_section_nbr - 1 - i_s];
            right_sections.push(RowSection {
                i_type: src_sec.i_type,
                i_width: src_sec.i_width + if i_s == 0 { i_right_width - i_left_width } else { 0 },
            });
        }

        rows.push(PieceShapeRow {
            ps_row_section: right_sections,
        });
    }

    Ok(PieceShape {
        i_first_row_offset: i_min_y,
        ps_piece_shape_row: rows,
    })
}

/// Generate Bottom sector shape data by reflecting Top sector shape data (`puzzle_generate_sectTop2Btm`).
pub fn puzzle_generate_sect_top2btm(
    p_filter: &PuzzleFilter,
    ps_top_piece_shape: &PieceShape,
    i_plane: u8,
) -> VlcResult<PieceShape> {
    let plane = p_filter
        .ps_desk_planes
        .get(i_plane as usize)
        .ok_or_else(|| VlcError::InvalidArg("plane index out of bounds".to_owned()))?;

    let i_top_min_y = ps_top_piece_shape.i_first_row_offset;
    let i_top_nb_y = ps_top_piece_shape.ps_piece_shape_row.len() as i32;
    let i_lines = plane.i_pce_max_lines;
    let i_max_y = i_lines - i_top_min_y;

    let i_min_y = i_lines / 2;
    let i_nb_y = i_max_y - i_min_y;

    let mut rows = Vec::with_capacity(i_nb_y.max(0) as usize);

    for i_y in i_min_y..(i_nb_y + i_min_y) {
        let i_top_y = 2 * i_min_y - i_y + (i_nb_y - i_top_nb_y);
        let i_top_row = i_top_y - i_top_min_y;

        if i_top_row < 0 || i_top_row >= i_top_nb_y {
            let width = (puzzle_diagonal_limit(p_filter, i_y, false, i_plane) - 1)
                - (puzzle_diagonal_limit(p_filter, i_y, true, i_plane) - 1);
            rows.push(PieceShapeRow {
                ps_row_section: vec![RowSection {
                    i_type: 0,
                    i_width: width,
                }],
            });
        } else {
            let i_top_width = (puzzle_diagonal_limit(p_filter, i_top_y, false, i_plane) - 1)
                - (puzzle_diagonal_limit(p_filter, i_top_y, true, i_plane) - 1);
            let i_width = (puzzle_diagonal_limit(p_filter, i_y, false, i_plane) - 1)
                - (puzzle_diagonal_limit(p_filter, i_y, true, i_plane) - 1);
            let i_left_adjust = (i_width - i_top_width) / 2;
            let i_right_adjust = (i_width - i_top_width) - i_left_adjust;

            let top_sections = &ps_top_piece_shape.ps_piece_shape_row[i_top_row as usize].ps_row_section;
            let i_section_nbr = top_sections.len();

            let mut btm_sections = Vec::with_capacity(i_section_nbr);
            for (i_s, sec) in top_sections.iter().enumerate() {
                let adj = if i_s == 0 {
                    i_left_adjust
                } else if i_s == i_section_nbr - 1 {
                    i_right_adjust
                } else {
                    0
                };
                btm_sections.push(RowSection {
                    i_type: sec.i_type,
                    i_width: sec.i_width + adj,
                });
            }

            rows.push(PieceShapeRow {
                ps_row_section: btm_sections,
            });
        }
    }

    Ok(PieceShape {
        i_first_row_offset: i_min_y,
        ps_piece_shape_row: rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_bezier_template() -> Vec<Point> {
        vec![
            Point::new(-1.0, 0.0),
            Point::new(-0.7083333, 0.0),
            Point::new(-0.375, -0.3333333),
            Point::new(-0.1666667, 0.0833333),
            Point::new(-0.0833333, 0.2083333),
            Point::new(-0.375, 0.4166667),
            Point::new(-0.4, 0.5833333),
            Point::new(-0.4166667, 0.8333333),
            Point::new(-0.25, 1.0),
            Point::new(0.0, 1.0),
            Point::new(0.25, 1.0),
            Point::new(0.4166667, 0.8333333),
            Point::new(0.4, 0.5833333),
            Point::new(0.375, 0.4166667),
            Point::new(0.0833333, 0.2083333),
            Point::new(0.1666667, 0.0833333),
            Point::new(0.375, -0.3333333),
            Point::new(0.7083333, 0.0),
            Point::new(1.0, 0.0),
        ]
    }

    fn make_filter(width: i32, lines: i32) -> PuzzleFilter {
        let mut filter = PuzzleFilter::default();
        filter.s_allocated.i_planes = 1;
        filter.s_allocated.i_shape_size = 50;
        filter.s_allocated.i_pieces_nbr = 2;
        filter.s_allocated.i_piece_types = PIECE_TYPE_NBR as i32;
        filter.s_current_param.b_advanced = true;
        filter.s_current_param.i_rotate = 3;
        filter.s_current_param.i_shape_size = 50;
        filter.ps_desk_planes = vec![PuzzlePlane {
            i_pce_max_width: width,
            i_pce_max_lines: lines,
            i_width: width * 2,
            i_lines: lines * 2,
            i_pixel_pitch: 1,
            ..Default::default()
        }];
        filter.ps_bezier_pts_h = vec![sample_bezier_template(); SHAPES_QTY];
        filter.ps_puzzle_array = Some(vec![vec![vec![PuzzleArrayEntry::default()]]]);
        filter.pi_group_qty = vec![1, 1];
        filter.i_pointed_pce = -1;
        filter
    }

    #[test]
    fn diagonal_limit_and_border_shapes() {
        let filter = make_filter(40, 40);
        assert_eq!(puzzle_diagonal_limit(&filter, 0, true, 0), 0);
        assert_eq!(puzzle_diagonal_limit(&filter, 0, false, 0), 40);
        assert_eq!(puzzle_diagonal_limit(&filter, 20, true, 0), 20);
        assert_eq!(puzzle_diagonal_limit(&filter, 20, false, 0), 20);

        let top = puzzle_generate_sect_border(&filter, 0, PUZZLE_SHAPE_TOP).unwrap();
        assert_eq!(top.i_first_row_offset, 0);
        assert_eq!(top.ps_piece_shape_row.len(), 20);
        assert_eq!(top.ps_piece_shape_row[0].ps_row_section[0].i_width, 40);

        let btm = puzzle_generate_sect_border(&filter, 0, PUZZLE_SHAPE_BTM).unwrap();
        assert_eq!(btm.i_first_row_offset, 20);
        assert_eq!(btm.ps_piece_shape_row.len(), 20);
        assert_eq!(btm.ps_piece_shape_row[19].ps_row_section[0].i_width, 38);
    }

    #[test]
    fn corners_rotation_mirror_and_group_move() {
        let mut filter = make_filter(20, 10);
        filter.ps_pieces = vec![
            Piece {
                ps_piece_in_plane: vec![PieceInPlane {
                    i_actual_x: 10,
                    i_actual_y: 10,
                    i_width: 20,
                    i_lines: 10,
                    ..Default::default()
                }],
                i_actual_angle: 0,
                i_actual_mirror: 1,
                i_group_id: 0,
                ..Default::default()
            },
            Piece {
                ps_piece_in_plane: vec![PieceInPlane {
                    i_actual_x: 50,
                    i_actual_y: 50,
                    i_width: 20,
                    i_lines: 10,
                    ..Default::default()
                }],
                i_actual_angle: 0,
                i_actual_mirror: 1,
                i_group_id: 1,
                ..Default::default()
            },
        ];

        puzzle_calculate_corners(&mut filter, 0);
        puzzle_calculate_corners(&mut filter, 1);
        assert_eq!(filter.ps_pieces[0].i_min_x, 10);
        assert_eq!(filter.ps_pieces[0].i_max_x, 29);
        assert_eq!(filter.ps_pieces[0].i_min_y, 10);
        assert_eq!(filter.ps_pieces[0].i_max_y, 19);
        assert_eq!(puzzle_find_piece(&filter, 15, 15, NO_PCE), 0);

        // Rotate 4 steps clockwise to return to angle 0 and trigger mirror flip (i_rotate == 3).
        puzzle_rotate_pce(&mut filter, 0, 4, 20, 15, false);
        assert_eq!(filter.ps_pieces[0].i_actual_angle, 0);
        assert_eq!(filter.ps_pieces[0].i_actual_mirror, -1);

        // Move group 0 and confirm group 1 stays fixed.
        puzzle_move_group(&mut filter, 0, 5, -3);
        assert_eq!(filter.ps_pieces[0].ps_piece_in_plane[0].i_actual_x, 35);
        assert_eq!(filter.ps_pieces[0].ps_piece_in_plane[0].i_actual_y, 7);
        assert_eq!(filter.ps_pieces[1].ps_piece_in_plane[0].i_actual_x, 50);
    }

    #[test]
    fn bake_and_free_all_shapes() {
        let mut filter = make_filter(32, 32);
        puzzle_bake_pieces_shapes(&mut filter).unwrap();
        assert!(filter.b_shape_init);
        let shapes = filter.ps_pieces_shapes.as_ref().unwrap();
        assert_eq!(shapes.len(), PIECE_TYPE_NBR);
        assert_eq!(shapes[8][0].ps_piece_shape_row.len(), 32);
        assert!(!shapes[10][0].ps_piece_shape_row.is_empty());
        assert!(!shapes[12][0].ps_piece_shape_row.is_empty());
        assert_eq!(shapes[14][0].ps_piece_shape_row.len(), 32);

        puzzle_free_ps_pieces_shapes(&mut filter);
        assert!(filter.ps_pieces_shapes.is_none());
    }

    #[test]
    fn draw_basic_and_complex_pieces() {
        let mut filter = make_filter(4, 4);
        filter.s_allocated.i_pieces_nbr = 1;
        filter.s_current_param.b_advanced = false;
        filter.s_current_param.i_shape_size = 0;

        filter.ps_pieces = vec![Piece {
            ps_piece_in_plane: vec![PieceInPlane {
                i_original_x: 0,
                i_original_y: 0,
                i_actual_x: 2,
                i_actual_y: 2,
                i_width: 4,
                i_lines: 4,
            }],
            i_actual_angle: 0,
            i_actual_mirror: 1,
            i_step_x_x: 1,
            i_step_y_y: 1,
            i_top_shape: 2,
            i_btm_shape: 4,
            i_left_shape: 0,
            i_right_shape: 6,
            ..Default::default()
        }];

        let mut src_pixels = vec![0u8; 8 * 8];
        for (idx, px) in src_pixels.iter_mut().enumerate() {
            *px = (idx as u8).wrapping_add(1);
        }
        let pic_in = Picture {
            planes: vec![PicturePlane {
                p_pixels: src_pixels,
                i_pitch: 8,
                i_pixel_pitch: 1,
                i_visible_lines: 8,
            }],
        };
        let mut pic_out = Picture {
            planes: vec![PicturePlane {
                p_pixels: vec![0u8; 8 * 8],
                i_pitch: 8,
                i_pixel_pitch: 1,
                i_visible_lines: 8,
            }],
        };

        puzzle_draw_pieces(&mut filter, &pic_in, &mut pic_out);
        assert_eq!(pic_out.planes[0].p_pixels[2 * 8 + 2], 1);
        assert_eq!(pic_out.planes[0].p_pixels[5 * 8 + 5], 3 * 8 + 4);

        // Exercise complex shape drawing and mouse hit detection.
        puzzle_bake_pieces_shapes(&mut filter).unwrap();
        filter.s_current_param.b_advanced = true;
        filter.s_current_param.i_shape_size = 50;
        filter.i_mouse_x = 3;
        filter.i_mouse_y = 3;
        pic_out.planes[0].p_pixels.fill(0);

        puzzle_draw_pieces(&mut filter, &pic_in, &mut pic_out);
        assert_eq!(filter.i_pointed_pce, 0);
        assert_ne!(pic_out.planes[0].p_pixels[3 * 8 + 3], 0);
    }
}
