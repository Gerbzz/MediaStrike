//! Pure-Rust port of `videolan/vlc` `modules/video_filter/puzzle/puzzle_mgt.c`
//! (and accompanying data structures from `puzzle_mgt.h`, `puzzle_pce.h`,
//! `puzzle_lib.h`, and `puzzle.h`).
//!
//! Upstream provenance:
//! - File: `modules/video_filter/puzzle/puzzle_mgt.c`
//! - Copyright (C) 2005-2009 VLC authors and VideoLAN
//! - Copyright (C) 2013 Vianney Boyer
//! - Authors: Antoine Cellerier, Vianney Boyer
//! - License: LGPL-2.1-or-later

#![allow(dead_code)]

use crate::prelude::*;

/// Sentinel indicating no puzzle piece is selected or found (`NO_PCE`).
pub const NO_PCE: i32 = -1;

/// Number of distinct Bezier curve shape families (`SHAPES_QTY`).
pub const SHAPES_QTY: i32 = 20;

/// Total number of piece edge shape slots (`PIECE_TYPE_NBR = 4 * 2 * (1 + SHAPES_QTY)`).
pub const PIECE_TYPE_NBR: i32 = 4 * 2 * (1 + SHAPES_QTY);

pub const PUZZLE_SHAPE_TOP: u8 = 1;
pub const PUZZLE_SHAPE_LEFT: u8 = 2;
pub const PUZZLE_SHAPE_RIGHT: u8 = 4;
pub const PUZZLE_SHAPE_BTM: u8 = 8;

/// Deterministic 48-bit linear congruential PRNG matching POSIX `mrand48` (`vlc_mrand48`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PuzzleRng {
    state: u64,
}

impl Default for PuzzleRng {
    fn default() -> Self {
        Self::new(0x1234_ABCD_330E)
    }
}

impl PuzzleRng {
    const MULTIPLIER: u64 = 0x5DEE_CE66_D;
    const ADDEND: u64 = 0xB;
    const MASK_48: u64 = (1u64 << 48) - 1;

    /// Creates a new deterministic PRNG seeded with `seed`.
    pub const fn new(seed: u64) -> Self {
        Self {
            state: seed & Self::MASK_48,
        }
    }

    /// Generates a signed 32-bit value matching `mrand48` (`[-2^31, 2^31 - 1]`).
    pub fn next_i32(&mut self) -> i32 {
        self.state = (self
            .state
            .wrapping_mul(Self::MULTIPLIER)
            .wrapping_add(Self::ADDEND))
            & Self::MASK_48;
        ((self.state >> 16) as u32) as i32
    }

    /// Generates an unsigned 32-bit value matching `(unsigned) vlc_mrand48()`.
    pub fn next_u32(&mut self) -> u32 {
        self.next_i32() as u32
    }
}

/// Plane descriptor extracted from an input or output video picture (`plane_t` subset).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PlaneSpec {
    pub visible_lines: i32,
    pub pitch: i32,
    pub visible_pitch: i32,
    pub pixel_pitch: u8,
}

/// Picture plane layout passed into [`puzzle_bake`] (`picture_t` subset).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PuzzlePictureDesc {
    pub planes: Vec<PlaneSpec>,
}

/// Per-plane desk or source-picture geometry (`puzzle_plane_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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

/// Grid cell coordinates and dimensions in a single plane (`puzzle_array_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PuzzleArrayCell {
    pub i_x: i32,
    pub i_y: i32,
    pub i_width: i32,
    pub i_lines: i32,
}

/// Serialized state of a single puzzle piece (`save_piece_t`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SavePiece {
    pub i_original_row: i32,
    pub i_original_col: i32,
    pub i_top_shape: i32,
    pub i_btm_shape: i32,
    pub i_right_shape: i32,
    pub i_left_shape: i32,
    pub f_pos_x: f32,
    pub f_pos_y: f32,
    /// `0 = 0 deg, 1 = 90 deg, 2 = 180 deg, 3 = 270 deg` (rotation center = top-left corner).
    pub i_actual_angle: i8,
    /// `+1 = without mirror`, `-1 = with mirror`.
    pub i_actual_mirror: i32,
}

/// Serialized puzzle snapshot (`save_game_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SaveGame {
    pub i_rows: i32,
    pub i_cols: i32,
    pub i_rotate: u8,
    pub ps_pieces: Vec<SavePiece>,
}

/// Game and geometry parameters (`param_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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
    /// `0 = none`, `1 = 0/180`, `2 = 0/90/180/270`, `3 = 0/90/180/270 w/ mirror`.
    pub i_rotate: u8,
    pub i_auto_shuffle_speed: i32,
    pub i_auto_solve_speed: i32,
}

/// Per-plane coordinates and dimensions for one piece (`piece_in_plane_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PieceInPlane {
    pub i_original_x: i32,
    pub i_original_y: i32,
    pub i_actual_x: i32,
    pub i_actual_y: i32,
    pub i_width: i32,
    pub i_lines: i32,
}

/// Runtime state of a single puzzle piece (`piece_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub i_original_row: i32,
    pub i_original_col: i32,
    pub i_top_shape: i32,
    pub i_btm_shape: i32,
    pub i_right_shape: i32,
    pub i_left_shape: i32,
    pub ps_piece_in_plane: Vec<PieceInPlane>,
    pub b_finished: bool,
    pub b_overlap: bool,
    /// `0 = 0 deg, 1 = 90 deg, 2 = 180 deg, 3 = 270 deg`.
    pub i_actual_angle: i8,
    /// `+1 = without mirror`, `-1 = with mirror`.
    pub i_actual_mirror: i32,
    pub i_step_x_x: i32,
    pub i_step_x_y: i32,
    pub i_step_y_y: i32,
    pub i_step_y_x: i32,
    /// Location of original piece's edges.
    pub i_orx: i32,
    pub i_oty: i32,
    pub i_olx: i32,
    pub i_oby: i32,
    /// Location of grabbed piece's corners.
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

impl Default for Piece {
    fn default() -> Self {
        Self {
            i_original_row: 0,
            i_original_col: 0,
            i_top_shape: 2,
            i_btm_shape: 4,
            i_right_shape: 6,
            i_left_shape: 0,
            ps_piece_in_plane: Vec::new(),
            b_finished: false,
            b_overlap: false,
            i_actual_angle: 0,
            i_actual_mirror: 1,
            i_step_x_x: 1,
            i_step_x_y: 0,
            i_step_y_y: 1,
            i_step_y_x: 0,
            i_orx: 0,
            i_oty: 0,
            i_olx: 0,
            i_oby: 0,
            i_tlx: 0,
            i_tly: 0,
            i_trx: 0,
            i_try: 0,
            i_blx: 0,
            i_bly: 0,
            i_brx: 0,
            i_bry: 0,
            i_max_x: 0,
            i_min_x: 0,
            i_max_y: 0,
            i_min_y: 0,
            i_center_x: 0,
            i_center_y: 0,
            i_group_id: 0,
        }
    }
}

/// Complete puzzle filter management state (`filter_sys_t`).
#[derive(Debug, Clone, Default)]
pub struct PuzzleFilterSys {
    pub b_init: bool,
    pub b_bake_request: bool,
    pub b_shape_init: bool,
    pub b_change_param: bool,
    pub b_finished: bool,
    pub b_shuffle_rqst: bool,
    pub b_mouse_drag: bool,
    pub b_mouse_mvt: bool,

    pub s_allocated: PuzzleParam,
    pub s_current_param: PuzzleParam,
    pub s_new_param: PuzzleParam,

    pub i_done_count: u32,
    pub i_tmp_done_count: u32,

    pub i_mouse_drag_pce: i32,
    pub i_mouse_x: i32,
    pub i_mouse_y: i32,
    pub i_pointed_pce: i16,
    pub i_mouse_action: i8,

    pub i_solve_acc_loop: u32,
    pub i_solve_grp_loop: u32,
    pub i_calc_corn_loop: u32,
    pub i_magnet_accuracy: i32,
    pub pi_group_qty: Vec<i32>,

    pub pi_order: Vec<i32>,
    /// `[row][col][plane]` grid of original piece positions and sizes.
    pub ps_puzzle_array: Vec<Vec<Vec<PuzzleArrayCell>>>,
    pub ps_pieces_shapes_baked: bool,
    pub ps_pieces: Vec<Piece>,
    pub ps_pieces_tmp: Vec<Piece>,

    pub ps_desk_planes: Vec<PuzzlePlane>,
    pub ps_pict_planes: Vec<PuzzlePlane>,

    pub i_preview_pos: u8,
    pub i_selected: i32,

    pub i_auto_shuffle_countdown_val: i32,
    pub i_auto_solve_countdown_val: i32,

    pub rng: PuzzleRng,
}

impl PuzzleFilterSys {
    /// Creates a new initialized `PuzzleFilterSys` with the provided parameters and RNG seed.
    pub fn with_param(param: PuzzleParam, seed: u64) -> Self {
        Self {
            s_current_param: param,
            s_new_param: param,
            i_selected: NO_PCE,
            rng: PuzzleRng::new(seed),
            ..Self::default()
        }
    }
}

/// Computes randomized countdown interval matching `init_countdown` in `puzzle_lib.h`.
pub fn init_countdown(init_val: i32, rng: &mut PuzzleRng) -> i32 {
    let base = (30_000 - init_val).max(1) / 20;
    let span = ((30_000 - init_val) / 20).max(1) as u32;
    base / 2 + (rng.next_u32() % span) as i32
}

/// Finds the first piece whose bounding box contains `(i_x, i_y)`, excluding `i_except`.
/// Matches `puzzle_find_piece` in `puzzle_pce.c`.
pub fn puzzle_find_piece(sys: &PuzzleFilterSys, i_x: i32, i_y: i32, i_except: i32) -> i32 {
    let count = (sys.s_allocated.i_pieces_nbr as usize).min(sys.ps_pieces.len());
    for (i, piece) in sys.ps_pieces.iter().take(count).enumerate() {
        if piece.i_min_x <= i_x
            && piece.i_max_x >= i_x
            && piece.i_min_y <= i_y
            && piece.i_max_y >= i_y
            && (i as i32) != i_except
        {
            return i as i32;
        }
    }
    NO_PCE
}

/// Recomputes step vectors, secondary plane coordinates, corners, bounding box, center,
/// and overlap flag for piece `i_piece`. Matches `puzzle_calculate_corners` in `puzzle_pce.c`.
pub fn puzzle_calculate_corners(sys: &mut PuzzleFilterSys, i_piece: usize) {
    if i_piece >= sys.ps_pieces.len() || sys.ps_pieces[i_piece].ps_piece_in_plane.is_empty() {
        return;
    }

    let (angle, mirror) = {
        let p = &mut sys.ps_pieces[i_piece];
        match p.i_actual_angle {
            0 => {
                p.i_step_x_x = p.i_actual_mirror;
                p.i_step_x_y = 0;
                p.i_step_y_y = 1;
                p.i_step_y_x = 0;
            }
            1 => {
                p.i_step_x_x = 0;
                p.i_step_x_y = -p.i_actual_mirror;
                p.i_step_y_y = 0;
                p.i_step_y_x = 1;
            }
            2 => {
                p.i_step_x_x = -p.i_actual_mirror;
                p.i_step_x_y = 0;
                p.i_step_y_y = -1;
                p.i_step_y_x = 0;
            }
            3 => {
                p.i_step_x_x = 0;
                p.i_step_x_y = p.i_actual_mirror;
                p.i_step_y_y = 0;
                p.i_step_y_x = -1;
            }
            _ => {}
        }
        (p.i_actual_angle, p.i_actual_mirror)
    };
    let _ = (angle, mirror);

    let planes = (sys.s_allocated.i_planes as usize)
        .min(sys.ps_desk_planes.len())
        .min(sys.ps_pieces[i_piece].ps_piece_in_plane.len());

    if planes > 1 && sys.ps_desk_planes[0].i_width != 0 && sys.ps_desk_planes[0].i_lines != 0 {
        let base_x = sys.ps_pieces[i_piece].ps_piece_in_plane[0].i_actual_x;
        let base_y = sys.ps_pieces[i_piece].ps_piece_in_plane[0].i_actual_y;
        let desk0_w = sys.ps_desk_planes[0].i_width;
        let desk0_h = sys.ps_desk_planes[0].i_lines;
        for i_plane in 1..planes {
            let dw = sys.ps_desk_planes[i_plane].i_width;
            let dh = sys.ps_desk_planes[i_plane].i_lines;
            sys.ps_pieces[i_piece].ps_piece_in_plane[i_plane].i_actual_x = base_x * dw / desk0_w;
            sys.ps_pieces[i_piece].ps_piece_in_plane[i_plane].i_actual_y = base_y * dh / desk0_h;
        }
    }

    let (center_x, center_y, group_id) = {
        let p = &mut sys.ps_pieces[i_piece];
        let i_width = p.ps_piece_in_plane[0].i_width;
        let i_lines = p.ps_piece_in_plane[0].i_lines;

        p.i_tlx = p.ps_piece_in_plane[0].i_actual_x;
        p.i_tly = p.ps_piece_in_plane[0].i_actual_y;
        p.i_trx = p.i_tlx + (i_width - 1) * p.i_step_x_x;
        p.i_try = p.i_tly + (i_width - 1) * p.i_step_x_y;
        p.i_brx = p.i_tlx + (i_width - 1) * p.i_step_x_x + (i_lines - 1) * p.i_step_y_x;
        p.i_bry = p.i_tly + (i_width - 1) * p.i_step_x_y + (i_lines - 1) * p.i_step_y_y;
        p.i_blx = p.i_tlx + (i_lines - 1) * p.i_step_y_x;
        p.i_bly = p.i_tly + (i_lines - 1) * p.i_step_y_y;

        p.i_max_x = p.i_tlx.max(p.i_trx).max(p.i_blx.max(p.i_brx));
        p.i_min_x = p.i_tlx.min(p.i_trx).min(p.i_blx.min(p.i_brx));
        p.i_max_y = p.i_tly.max(p.i_try).max(p.i_bly.max(p.i_bry));
        p.i_min_y = p.i_tly.min(p.i_try).min(p.i_bly.min(p.i_bry));

        p.i_center_x = (p.i_max_x + p.i_min_x) / 2;
        p.i_center_y = (p.i_max_y + p.i_min_y) / 2;

        (p.i_center_x, p.i_center_y, p.i_group_id)
    };

    let pce_overlap = puzzle_find_piece(sys, center_x, center_y, i_piece as i32);
    if pce_overlap != NO_PCE && sys.pi_group_qty.get(group_id as usize).copied() == Some(1) {
        sys.ps_pieces[i_piece].b_overlap = true;
    }
}

/// Rotates (and optionally mirrors) piece `i_piece` around `(i_center_x, i_center_y)`.
/// Matches `puzzle_rotate_pce` in `puzzle_pce.c`.
pub fn puzzle_rotate_pce(
    sys: &mut PuzzleFilterSys,
    i_piece: usize,
    i_rotate_mirror: i8,
    i_center_x: i32,
    i_center_y: i32,
    b_avoid_mirror: bool,
) {
    if i_piece >= sys.ps_pieces.len() || sys.ps_pieces[i_piece].ps_piece_in_plane.is_empty() {
        return;
    }
    if sys.s_current_param.i_rotate == 0 {
        return;
    }
    if sys.s_current_param.i_rotate == 1 && i_rotate_mirror != 2 {
        return;
    }

    let steps = i_rotate_mirror.unsigned_abs();
    for _ in 0..steps {
        {
            let ps_piece = &mut sys.ps_pieces[i_piece];
            let actual_x = ps_piece.ps_piece_in_plane[0].i_actual_x;
            let actual_y = ps_piece.ps_piece_in_plane[0].i_actual_y;

            let (tempx, tempy) = if i_rotate_mirror > 0 {
                ps_piece.i_actual_angle = (ps_piece.i_actual_angle + 1) & 0x03;
                (
                    -(i_center_y - actual_y) + i_center_x,
                    (i_center_x - actual_x) + i_center_y,
                )
            } else {
                ps_piece.i_actual_angle = (ps_piece.i_actual_angle - 1) & 0x03;
                (
                    (i_center_y - actual_y) + i_center_x,
                    -(i_center_x - actual_x) + i_center_y,
                )
            };

            ps_piece.ps_piece_in_plane[0].i_actual_x = tempx;
            ps_piece.ps_piece_in_plane[0].i_actual_y = tempy;

            if ps_piece.i_actual_angle == 0 && sys.s_current_param.i_rotate == 3 && !b_avoid_mirror {
                ps_piece.ps_piece_in_plane[0].i_actual_x =
                    2 * i_center_x - ps_piece.ps_piece_in_plane[0].i_actual_x;
                ps_piece.i_actual_mirror *= -1;
            }
        }
        puzzle_calculate_corners(sys, i_piece);
    }
}

/// Moves every piece sharing `ps_pieces[i_piece].i_group_id` by `(i_dx, i_dy)`.
/// Matches `puzzle_move_group` in `puzzle_pce.c`.
pub fn puzzle_move_group(sys: &mut PuzzleFilterSys, i_piece: usize, i_dx: i32, i_dy: i32) {
    if i_piece >= sys.ps_pieces.len() {
        return;
    }
    let group_id = sys.ps_pieces[i_piece].i_group_id;
    let count = (sys.s_allocated.i_pieces_nbr as usize).min(sys.ps_pieces.len());
    for i in 0..count {
        if sys.ps_pieces[i].i_group_id == group_id {
            sys.ps_pieces[i].b_finished = false;
            if let Some(plane0) = sys.ps_pieces[i].ps_piece_in_plane.first_mut() {
                plane0.i_actual_x += i_dx;
                plane0.i_actual_y += i_dy;
            }
            puzzle_calculate_corners(sys, i);
        }
    }
}

/// Computes general puzzle data and allocates grid, plane, and piece structures.
/// Matches `puzzle_bake` in `puzzle_mgt.c`.
pub fn puzzle_bake(
    sys: &mut PuzzleFilterSys,
    pic_out: &PuzzlePictureDesc,
    pic_in: &PuzzlePictureDesc,
) -> VlcResult<()> {
    puzzle_free_ps_puzzle_array(sys);
    sys.ps_pieces_shapes_baked = false;
    sys.b_shape_init = false;
    puzzle_free_ps_pieces(sys);

    let rows = sys.s_current_param.i_rows;
    let cols = sys.s_current_param.i_cols;
    let planes = sys.s_current_param.i_planes;

    if rows <= 0 || cols <= 0 || planes == 0 {
        return Err(VlcError::InvalidArg(
            "puzzle dimensions and plane count must be positive".to_string(),
        ));
    }
    if pic_out.planes.len() < planes as usize || pic_in.planes.len() < planes as usize {
        return Err(VlcError::InvalidArg(
            "picture descriptors have fewer planes than configured".to_string(),
        ));
    }

    let pieces_nbr = u32::try_from(rows)
        .ok()
        .and_then(|r| u32::try_from(cols).ok().and_then(|c| r.checked_mul(c)))
        .ok_or(VlcError::NoMem)?;

    sys.s_allocated.i_rows = rows;
    sys.s_allocated.i_cols = cols;
    sys.s_allocated.i_planes = planes;
    sys.s_allocated.i_piece_types = if sys.s_current_param.b_advanced {
        PIECE_TYPE_NBR
    } else {
        0
    };
    sys.s_allocated.i_pieces_nbr = pieces_nbr;
    sys.s_allocated.b_preview = sys.s_current_param.b_preview;
    sys.s_allocated.i_preview_size = sys.s_current_param.i_preview_size;
    sys.s_allocated.i_border = sys.s_current_param.i_border;
    sys.s_allocated.b_blackslot = sys.s_current_param.b_blackslot;
    sys.s_allocated.b_near = sys.s_current_param.b_near;
    sys.s_allocated.i_shape_size = sys.s_current_param.i_shape_size;
    sys.s_allocated.b_advanced = sys.s_current_param.b_advanced;
    sys.s_allocated.i_auto_shuffle_speed = sys.s_current_param.i_auto_shuffle_speed;
    sys.s_allocated.i_auto_solve_speed = sys.s_current_param.i_auto_solve_speed;
    sys.s_allocated.i_rotate = sys.s_current_param.i_rotate;

    let rows_u = rows as usize;
    let cols_u = cols as usize;
    let planes_u = planes as usize;

    sys.ps_puzzle_array = vec![vec![vec![PuzzleArrayCell::default(); planes_u]; cols_u + 1]; rows_u + 1];
    sys.ps_desk_planes = vec![PuzzlePlane::default(); planes_u];
    sys.ps_pict_planes = vec![PuzzlePlane::default(); planes_u];

    for i_plane in 0..planes_u {
        let out_p = &pic_out.planes[i_plane];
        let in_p = &pic_in.planes[i_plane];
        if out_p.pixel_pitch == 0 || in_p.pixel_pitch == 0 {
            return Err(VlcError::InvalidArg(
                "plane pixel_pitch must be non-zero".to_string(),
            ));
        }

        let desk = &mut sys.ps_desk_planes[i_plane];
        desk.i_lines = out_p.visible_lines;
        desk.i_pitch = out_p.pitch;
        desk.i_visible_pitch = out_p.visible_pitch;
        desk.i_pixel_pitch = out_p.pixel_pitch;
        desk.i_width = out_p.visible_pitch / i32::from(out_p.pixel_pitch);

        desk.i_preview_width = desk.i_width * sys.s_current_param.i_preview_size / 100;
        desk.i_preview_lines = desk.i_lines * sys.s_current_param.i_preview_size / 100;

        desk.i_border_width = desk.i_width * sys.s_current_param.i_border / 2 / 100;
        desk.i_border_lines = desk.i_lines * sys.s_current_param.i_border / 2 / 100;

        desk.i_pce_max_width = ((desk.i_width - 2 * desk.i_border_width) + cols - 1) / cols;
        desk.i_pce_max_lines = ((desk.i_lines - 2 * desk.i_border_lines) + rows - 1) / rows;

        let desk_width_for_pict = desk.i_width;

        let pict = &mut sys.ps_pict_planes[i_plane];
        pict.i_lines = in_p.visible_lines;
        pict.i_pitch = in_p.pitch;
        pict.i_visible_pitch = in_p.visible_pitch;
        pict.i_pixel_pitch = in_p.pixel_pitch;
        pict.i_width = in_p.visible_pitch / i32::from(in_p.pixel_pitch);

        pict.i_preview_width = pict.i_width * sys.s_current_param.i_preview_size / 100;
        pict.i_preview_lines = pict.i_lines * sys.s_current_param.i_preview_size / 100;

        pict.i_border_width = pict.i_width * sys.s_current_param.i_border / 2 / 100;
        pict.i_border_lines = pict.i_lines * sys.s_current_param.i_border / 2 / 100;

        pict.i_pce_max_width = ((desk_width_for_pict - 2 * pict.i_border_width) + cols - 1) / cols;
        pict.i_pce_max_lines = ((pict.i_lines - 2 * pict.i_border_lines) + rows - 1) / rows;

        let pict_width = pict.i_width;
        let pict_lines = pict.i_lines;
        let pict_border_w = pict.i_border_width;
        let pict_border_l = pict.i_border_lines;

        for r in 0..rows_u {
            for c in 0..cols_u {
                if r == 0 {
                    sys.ps_puzzle_array[r][c][i_plane].i_y = pict_border_l;
                }
                if c == 0 {
                    sys.ps_puzzle_array[r][c][i_plane].i_x = pict_border_w;
                }
                let cur_x = sys.ps_puzzle_array[r][c][i_plane].i_x;
                let cur_y = sys.ps_puzzle_array[r][c][i_plane].i_y;
                let w = (pict_width - pict_border_w - cur_x) / (cols - c as i32);
                let l = (pict_lines - pict_border_l - cur_y) / (rows - r as i32);
                sys.ps_puzzle_array[r][c][i_plane].i_width = w;
                sys.ps_puzzle_array[r][c][i_plane].i_lines = l;
                sys.ps_puzzle_array[r][c + 1][i_plane].i_x = cur_x + w;
                sys.ps_puzzle_array[r + 1][c][i_plane].i_y = cur_y + l;
            }
        }
    }

    sys.i_magnet_accuracy = (sys.s_current_param.i_pict_width / 50) + 3;

    if sys.s_current_param.b_advanced && sys.s_allocated.i_shape_size != 0 {
        sys.ps_pieces_shapes_baked = true;
        sys.b_shape_init = true;
    }

    puzzle_bake_piece(sys)?;

    if !sys.pi_order.is_empty()
        && !sys.ps_desk_planes.is_empty()
        && !sys.ps_pict_planes.is_empty()
        && !sys.ps_puzzle_array.is_empty()
        && !sys.ps_pieces.is_empty()
    {
        sys.b_init = true;
    }

    if !sys.ps_pieces_shapes_baked
        && sys.s_current_param.b_advanced
        && sys.s_current_param.i_shape_size != 0
    {
        sys.b_init = false;
    }

    Ok(())
}

/// Frees the grid array and plane geometry arrays (`puzzle_free_ps_puzzle_array`).
pub fn puzzle_free_ps_puzzle_array(sys: &mut PuzzleFilterSys) {
    sys.ps_puzzle_array.clear();
    sys.ps_desk_planes.clear();
    sys.ps_pict_planes.clear();
}

/// Computes per-piece positions, shapes, and rotations (`puzzle_bake_piece`).
pub fn puzzle_bake_piece(sys: &mut PuzzleFilterSys) -> VlcResult<()> {
    puzzle_allocate_ps_pieces(sys)?;
    puzzle_shuffle(sys)?;

    let rows = sys.s_allocated.i_rows;
    let cols = sys.s_allocated.i_cols;
    let planes = sys.s_allocated.i_planes as usize;
    let has_array = !sys.ps_puzzle_array.is_empty();
    let has_order = sys.pi_order.len() >= (rows * cols) as usize;

    let mut i = 0usize;
    for row in 0..rows {
        for col in 0..cols {
            let (orow, ocol) = if has_order {
                let ord = sys.pi_order[i];
                (ord / cols, ord % cols)
            } else {
                (row, col)
            };

            let btm_shape = if sys.s_allocated.i_shape_size > 0 && orow < rows - 1 {
                4 + 8 + 8 * (sys.rng.next_u32() % (SHAPES_QTY as u32)) as i32
                    + (sys.rng.next_i32() & 0x01)
            } else {
                4
            };
            let right_shape = if sys.s_allocated.i_shape_size > 0 && ocol < cols - 1 {
                6 + 8 + 8 * (sys.rng.next_u32() % (SHAPES_QTY as u32)) as i32
                    + (sys.rng.next_i32() & 0x01)
            } else {
                6
            };

            let (rand_x, rand_y) = if sys.s_current_param.b_advanced && !sys.ps_desk_planes.is_empty()
            {
                let max_w = sys.ps_desk_planes[0].i_pce_max_width.max(0);
                let max_h = sys.ps_desk_planes[0].i_pce_max_lines.max(0);
                let rx = (sys.rng.next_u32() % (max_w as u32 + 1)) as i32 - max_w / 2;
                let ry = (sys.rng.next_u32() % (max_h as u32 + 1)) as i32 - max_h / 2;
                (rx, ry)
            } else {
                (0, 0)
            };

            {
                let piece = &mut sys.ps_pieces[i];
                piece.i_original_row = orow;
                piece.i_original_col = ocol;
                piece.i_left_shape = 0;
                piece.i_top_shape = 2;
                piece.i_btm_shape = btm_shape;
                piece.i_right_shape = right_shape;
                piece.i_actual_angle = 0;
                piece.b_overlap = false;
                piece.i_actual_mirror = 1;
                piece.b_finished = (ocol == col) && (orow == row);
                piece.i_group_id = i as u32;
            }

            if has_array && !sys.ps_desk_planes.is_empty() {
                let desk0_w = sys.ps_desk_planes[0].i_width;
                let desk0_h = sys.ps_desk_planes[0].i_lines;
                for i_plane in 0..planes {
                    let cell = sys.ps_puzzle_array[row as usize][col as usize][i_plane];
                    let ocell = sys.ps_puzzle_array[orow as usize][ocol as usize][i_plane];
                    let dw = sys.ps_desk_planes[i_plane].i_width;
                    let dh = sys.ps_desk_planes[i_plane].i_lines;

                    let actual_x = if desk0_w != 0 {
                        cell.i_x + rand_x * dw / desk0_w
                    } else {
                        cell.i_x
                    };
                    let actual_y = if desk0_h != 0 {
                        cell.i_y + rand_y * dh / desk0_h
                    } else {
                        cell.i_y
                    };

                    {
                        let p_plane = &mut sys.ps_pieces[i].ps_piece_in_plane[i_plane];
                        p_plane.i_width = cell.i_width;
                        p_plane.i_lines = cell.i_lines;
                        p_plane.i_original_x = ocell.i_x;
                        p_plane.i_original_y = ocell.i_y;
                        p_plane.i_actual_x = actual_x;
                        p_plane.i_actual_y = actual_y;
                    }

                    if i_plane == 0 {
                        {
                            let piece = &mut sys.ps_pieces[i];
                            let p0 = piece.ps_piece_in_plane[0];
                            piece.i_olx = p0.i_original_x;
                            piece.i_oty = p0.i_original_y;
                            piece.i_orx = p0.i_original_x + p0.i_width - 1;
                            piece.i_oby = p0.i_original_y + p0.i_lines - 1;
                        }
                        puzzle_calculate_corners(sys, i);
                    }
                }
            }
            i += 1;
        }
    }

    puzzle_set_left_top_shapes(sys);
    puzzle_random_rotate(sys);

    Ok(())
}

/// Sets the top and left shape IDs of each piece to the negative complement of its
/// adjacent neighbor's bottom and right shapes (`puzzle_set_left_top_shapes`).
pub fn puzzle_set_left_top_shapes(sys: &mut PuzzleFilterSys) {
    let count = (sys.s_allocated.i_pieces_nbr as usize).min(sys.ps_pieces.len());
    for i_pce_b in 0..count {
        let b_row = sys.ps_pieces[i_pce_b].i_original_row;
        let b_col = sys.ps_pieces[i_pce_b].i_original_col;

        let mut left_from_a = None;
        let mut top_from_a = None;

        for i_pce_a in 0..count {
            let a = &sys.ps_pieces[i_pce_a];
            if a.i_original_row == b_row && a.i_original_col == b_col - 1 {
                left_from_a = Some((a.i_right_shape - 6) ^ 0x01);
            }
            if a.i_original_row == b_row - 1 && a.i_original_col == b_col {
                top_from_a = Some((a.i_btm_shape - 2) ^ 0x01);
            }
        }

        if let Some(shape) = left_from_a {
            sys.ps_pieces[i_pce_b].i_left_shape = shape;
        }
        if let Some(shape) = top_from_a {
            sys.ps_pieces[i_pce_b].i_top_shape = shape;
        }
    }
}

/// Applies random rotation (and mirroring when `i_rotate == 3`) to all pieces
/// (`puzzle_random_rotate`).
pub fn puzzle_random_rotate(sys: &mut PuzzleFilterSys) {
    let count = (sys.s_allocated.i_pieces_nbr as usize).min(sys.ps_pieces.len());
    for i in 0..count {
        let (cx, cy) = {
            let p = &mut sys.ps_pieces[i];
            p.i_actual_angle = 0;
            p.i_actual_mirror = 1;
            (p.i_center_x, p.i_center_y)
        };

        match sys.s_current_param.i_rotate {
            1 => {
                let rot = ((sys.rng.next_u32() % 2) * 2) as i8;
                puzzle_rotate_pce(sys, i, rot, cx, cy, false);
            }
            2 => {
                let rot = (sys.rng.next_u32() % 4) as i8;
                puzzle_rotate_pce(sys, i, rot, cx, cy, false);
            }
            3 => {
                let rot = (sys.rng.next_u32() % 8) as i8;
                puzzle_rotate_pce(sys, i, rot, cx, cy, false);
            }
            _ => {}
        }

        puzzle_calculate_corners(sys, i);
    }
}

/// Frees piece arrays and temporary buffers (`puzzle_free_ps_pieces`).
pub fn puzzle_free_ps_pieces(sys: &mut PuzzleFilterSys) {
    sys.ps_pieces.clear();
    sys.pi_order.clear();
    sys.ps_pieces_tmp.clear();
    sys.pi_group_qty.clear();
}

/// Allocates `ps_pieces`, `ps_pieces_tmp`, and `pi_group_qty` (`puzzle_allocate_ps_pieces`).
pub fn puzzle_allocate_ps_pieces(sys: &mut PuzzleFilterSys) -> VlcResult<()> {
    puzzle_free_ps_pieces(sys);

    let rows = sys.s_allocated.i_rows;
    let cols = sys.s_allocated.i_cols;
    let planes = sys.s_allocated.i_planes as usize;

    if rows <= 0 || cols <= 0 || planes == 0 {
        return Err(VlcError::InvalidArg(
            "rows, cols, and planes must be positive".to_string(),
        ));
    }

    let pieces_nbr = u32::try_from(rows)
        .ok()
        .and_then(|r| u32::try_from(cols).ok().and_then(|c| r.checked_mul(c)))
        .ok_or(VlcError::NoMem)?;

    sys.s_allocated.i_pieces_nbr = pieces_nbr;
    let count = pieces_nbr as usize;

    let template = Piece {
        ps_piece_in_plane: vec![PieceInPlane::default(); planes],
        ..Piece::default()
    };

    sys.ps_pieces = vec![template; count];
    sys.ps_pieces_tmp = Vec::with_capacity(count);
    sys.pi_group_qty = vec![0; count];

    Ok(())
}

/// Checks sliding-puzzle solvability parity when `b_blackslot` is enabled (`puzzle_is_valid`).
pub fn puzzle_is_valid(sys: &PuzzleFilterSys, pi_pce_lst: &[i32]) -> bool {
    let i_count = sys.s_allocated.i_pieces_nbr as i32;
    if pi_pce_lst.len() < i_count as usize {
        return false;
    }

    if !sys.s_current_param.b_blackslot {
        return true;
    }

    let cols = sys.s_allocated.i_cols;
    if cols <= 0 {
        return false;
    }

    let blank = i_count - 1;
    let goal_blank_row = blank / cols;
    let mut d: i32 = 0;
    for i in 0..i_count {
        let val_i = pi_pce_lst[i as usize];
        if val_i == blank {
            // Vertical blank moves flip inversion parity by (cols - 1) mod 2 per row.
            if cols % 2 == 0 {
                d += goal_blank_row - (i / cols);
            }
            continue;
        }
        for j in (i + 1)..i_count {
            let val_j = pi_pce_lst[j as usize];
            if val_j == blank {
                continue;
            }
            if val_i > val_j {
                d += 1;
            }
        }
    }

    (d % 2) == 0
}

/// Shuffles `pi_order` until a valid, non-finished permutation is obtained (`puzzle_shuffle`).
pub fn puzzle_shuffle(sys: &mut PuzzleFilterSys) -> VlcResult<()> {
    let i_pieces_nbr = sys.s_allocated.i_pieces_nbr as i32;
    if i_pieces_nbr < 2 {
        return Err(VlcError::InvalidArg(
            "cannot shuffle puzzle with fewer than 2 pieces".to_string(),
        ));
    }
    if sys.s_current_param.b_blackslot && i_pieces_nbr == 2 && sys.s_allocated.i_cols == 1 {
        return Err(VlcError::InvalidArg(
            "1x2 sliding puzzle with blackslot has no valid unfinished permutation".to_string(),
        ));
    }

    const MAX_SHUFFLE_ATTEMPTS: usize = 10_000;
    let mut found = false;
    for _ in 0..MAX_SHUFFLE_ATTEMPTS {
        let order = puzzle_generate_rand_pce_list(sys)?;
        let finished = puzzle_is_finished(sys, &order);
        let valid = puzzle_is_valid(sys, &order);
        sys.pi_order = order;
        if !finished && valid {
            found = true;
            break;
        }
    }

    if !found {
        return Err(VlcError::Generic(
            "unable to find a valid unfinished shuffle".to_string(),
        ));
    }

    if sys.s_current_param.b_blackslot {
        sys.i_selected = sys
            .pi_order
            .iter()
            .position(|&v| v == i_pieces_nbr - 1)
            .map(|idx| idx as i32)
            .unwrap_or(NO_PCE);
    } else {
        sys.i_selected = NO_PCE;
    }

    sys.b_shuffle_rqst = false;
    sys.b_finished = false;

    Ok(())
}

/// Generates a random permutation of `0..i_pieces_nbr` (`puzzle_generate_rand_pce_list`).
pub fn puzzle_generate_rand_pce_list(sys: &mut PuzzleFilterSys) -> VlcResult<Vec<i32>> {
    let count = sys.s_allocated.i_pieces_nbr as usize;
    if count == 0 {
        return Ok(Vec::new());
    }

    let mut list: Vec<i32> = (0..count as i32).collect();
    for i in (1..count).rev() {
        let j = (sys.rng.next_u32() as usize) % (i + 1);
        list.swap(i, j);
    }
    Ok(list)
}

/// Returns `true` if `pi_pce_lst` is the identity permutation (`puzzle_is_finished`).
pub fn puzzle_is_finished(sys: &PuzzleFilterSys, pi_pce_lst: &[i32]) -> bool {
    let count = sys.s_allocated.i_pieces_nbr as usize;
    if pi_pce_lst.len() < count {
        return false;
    }
    for (i, &val) in pi_pce_lst.iter().take(count).enumerate() {
        if i as i32 != val {
            return false;
        }
    }
    true
}

/// Moves `i_piece` and all pieces in its group to the foreground (`puzzle_piece_foreground`).
pub fn puzzle_piece_foreground(sys: &mut PuzzleFilterSys, i_piece: usize) -> VlcResult<()> {
    let count = (sys.s_allocated.i_pieces_nbr as usize).min(sys.ps_pieces.len());
    if i_piece >= count {
        return Err(VlcError::InvalidArg("piece index out of range".to_string()));
    }

    let group_id = sys.ps_pieces[i_piece].i_group_id;
    let mut reordered = Vec::with_capacity(count);
    reordered.push(sys.ps_pieces[i_piece].clone());

    for (i, piece) in sys.ps_pieces.iter().take(count).enumerate() {
        if piece.i_group_id == group_id && i != i_piece {
            reordered.push(piece.clone());
        }
    }
    for piece in sys.ps_pieces.iter().take(count) {
        if piece.i_group_id != group_id {
            reordered.push(piece.clone());
        }
    }

    sys.ps_pieces.splice(0..count, reordered);
    Ok(())
}

/// Counts the number of pieces in each group ID (`puzzle_count_pce_group`).
pub fn puzzle_count_pce_group(sys: &mut PuzzleFilterSys) {
    let count = (sys.s_allocated.i_pieces_nbr as usize).min(sys.ps_pieces.len());
    if sys.pi_group_qty.len() < count {
        sys.pi_group_qty.resize(count, 0);
    }
    for qty in sys.pi_group_qty.iter_mut() {
        *qty = 0;
    }
    for piece in sys.ps_pieces.iter().take(count) {
        if let Some(slot) = sys.pi_group_qty.get_mut(piece.i_group_id as usize) {
            *slot += 1;
        }
    }
}

/// Checks if pieces are close enough to snap together and combines them into one group
/// (`puzzle_solve_pces_group`).
pub fn puzzle_solve_pces_group(sys: &mut PuzzleFilterSys) {
    let count = (sys.s_allocated.i_pieces_nbr as usize).min(sys.ps_pieces.len());
    if count == 0 {
        return;
    }

    sys.i_solve_grp_loop = (sys.i_solve_grp_loop + 1) % (count as u32);
    let i_piece_a = sys.i_solve_grp_loop as usize;
    let mag = sys.i_magnet_accuracy;

    for i_piece_b in 0..count {
        if i_piece_a == i_piece_b {
            continue;
        }

        let a = sys.ps_pieces[i_piece_a].clone();
        let b = sys.ps_pieces[i_piece_b].clone();

        if a.i_actual_angle != b.i_actual_angle || a.i_actual_mirror != b.i_actual_mirror {
            continue;
        }

        let horiz_match = (a.i_oty - b.i_oty).abs() < 3
            && (a.i_orx - b.i_olx + 1).abs() < 3
            && (a.i_trx - b.i_tlx + 1).abs() < mag
            && (a.i_try - b.i_tly).abs() < mag
            && (a.i_brx - b.i_blx + 1).abs() < mag
            && (a.i_bry - b.i_bly).abs() < mag;

        let vert_match = !horiz_match
            && (a.i_olx - b.i_olx).abs() < 3
            && (a.i_oby - b.i_oty + 1).abs() < 3
            && (b.i_tlx - a.i_blx).abs() < mag
            && (b.i_tly - 1 - a.i_bly).abs() < mag
            && (b.i_trx - a.i_brx).abs() < mag
            && (b.i_try - 1 - a.i_bry).abs() < mag;

        if b.i_group_id != a.i_group_id {
            if horiz_match {
                let i_dx = a.i_trx - b.i_tlx + a.i_step_x_x;
                let i_dy = a.i_try - b.i_tly;

                if !b.b_finished {
                    puzzle_move_group(sys, i_piece_b, i_dx, i_dy);
                } else {
                    puzzle_move_group(sys, i_piece_a, -i_dx, -i_dy);
                }

                let old_group = b.i_group_id;
                let new_group = sys.ps_pieces[i_piece_a].i_group_id;
                for piece in sys.ps_pieces.iter_mut().take(count) {
                    if piece.i_group_id == old_group {
                        piece.i_group_id = new_group;
                    }
                }
            } else if vert_match {
                let i_dx = a.i_blx - b.i_tlx;
                let i_dy = a.i_bly - b.i_tly + a.i_step_y_y;

                if !b.b_finished {
                    puzzle_move_group(sys, i_piece_b, i_dx, i_dy);
                } else {
                    puzzle_move_group(sys, i_piece_a, -i_dx, -i_dy);
                }

                let old_group = b.i_group_id;
                let new_group = sys.ps_pieces[i_piece_a].i_group_id;
                for piece in sys.ps_pieces.iter_mut().take(count) {
                    if piece.i_group_id == old_group {
                        piece.i_group_id = new_group;
                    }
                }
            }
        }

        if horiz_match {
            sys.ps_pieces[i_piece_b].i_left_shape = 0;
            sys.ps_pieces[i_piece_a].i_right_shape = 6;
        } else if vert_match {
            sys.ps_pieces[i_piece_b].i_top_shape = 2;
            sys.ps_pieces[i_piece_a].i_btm_shape = 4;
        }
    }
}

/// Checks if the current piece is close enough to its target home position and snaps
/// its group into place (`puzzle_solve_pces_accuracy`).
pub fn puzzle_solve_pces_accuracy(sys: &mut PuzzleFilterSys) {
    let count = (sys.s_allocated.i_pieces_nbr as usize).min(sys.ps_pieces.len());
    if count == 0 {
        return;
    }

    sys.i_solve_acc_loop += 1;
    if sys.i_solve_acc_loop >= count as u32 {
        sys.i_done_count = sys.i_tmp_done_count;
        sys.i_tmp_done_count = 0;
        sys.i_solve_acc_loop = 0;
        sys.b_finished = sys.i_done_count == count as u32;
    }

    let idx = sys.i_solve_acc_loop as usize;
    let mag = sys.i_magnet_accuracy;
    let (matches, group_id) = {
        let p = &mut sys.ps_pieces[idx];
        p.b_finished = false;
        let ok = p.i_actual_mirror == 1
            && (p.i_trx - p.i_orx).abs() < mag
            && (p.i_try - p.i_oty).abs() < mag
            && (p.i_tlx - p.i_olx).abs() < mag
            && (p.i_tly - p.i_oty).abs() < mag;
        (ok, p.i_group_id)
    };

    if matches {
        sys.i_tmp_done_count += 1;
        for i in 0..count {
            if sys.ps_pieces[i].i_group_id == group_id && !sys.ps_pieces[i].b_finished {
                {
                    let p = &mut sys.ps_pieces[i];
                    let olx = p.i_olx;
                    let oty = p.i_oty;
                    if let Some(plane0) = p.ps_piece_in_plane.first_mut() {
                        plane0.i_actual_x = olx;
                        plane0.i_actual_y = oty;
                    }
                    p.i_actual_mirror = 1;
                }
                puzzle_calculate_corners(sys, i);
                sys.ps_pieces[i].b_finished = true;
            }
        }
    }
}

/// Sorts pieces by group size and finished status so standalone and unfinished pieces
/// render in the foreground (`puzzle_sort_layers`).
pub fn puzzle_sort_layers(sys: &mut PuzzleFilterSys) -> VlcResult<()> {
    let count = (sys.s_allocated.i_pieces_nbr as usize).min(sys.ps_pieces.len());
    let max_qty = sys.s_current_param.i_pieces_nbr.min(count as u32);

    sys.ps_pieces_tmp.clear();
    sys.ps_pieces_tmp.reserve(count);

    for i_qty in 1..=max_qty {
        // Pieces at the wrong place are in foreground.
        for i_pce_loop in 0..count {
            let i_grp = sys.ps_pieces[i_pce_loop].i_group_id;
            if sys.pi_group_qty.get(i_grp as usize).copied() == Some(i_qty as i32) {
                let already_added = sys
                    .ps_pieces_tmp
                    .iter()
                    .any(|p| p.i_group_id == i_grp);
                if !already_added {
                    for i_pce in i_pce_loop..count {
                        let piece = &sys.ps_pieces[i_pce];
                        if piece.i_group_id == i_grp && !piece.b_finished {
                            sys.ps_pieces_tmp.push(piece.clone());
                        }
                    }
                }
            }
        }

        // Pieces at the final location are in background.
        for i_pce_loop in 0..count {
            let i_grp = sys.ps_pieces[i_pce_loop].i_group_id;
            if sys.pi_group_qty.get(i_grp as usize).copied() == Some(i_qty as i32) {
                let already_added = sys
                    .ps_pieces_tmp
                    .iter()
                    .any(|p| p.i_group_id == i_grp && p.b_finished);
                if !already_added {
                    for i_pce in i_pce_loop..count {
                        let piece = &sys.ps_pieces[i_pce];
                        if piece.i_group_id == i_grp && piece.b_finished {
                            sys.ps_pieces_tmp.push(piece.clone());
                        }
                    }
                }
            }
        }
    }

    if sys.ps_pieces_tmp.len() == count {
        std::mem::swap(&mut sys.ps_pieces, &mut sys.ps_pieces_tmp);
        sys.ps_pieces_tmp.clear();
    } else if !sys.ps_pieces_tmp.is_empty() {
        sys.ps_pieces.splice(0..sys.ps_pieces_tmp.len(), sys.ps_pieces_tmp.drain(..));
    }

    Ok(())
}

/// Periodically moves one unfinished group to its final home position (`puzzle_auto_solve`).
pub fn puzzle_auto_solve(sys: &mut PuzzleFilterSys) {
    if sys.s_current_param.i_auto_solve_speed < 500 {
        return;
    }

    sys.i_auto_solve_countdown_val -= 1;
    if sys.i_auto_solve_countdown_val > 0 {
        return;
    }

    sys.i_auto_solve_countdown_val =
        init_countdown(sys.s_current_param.i_auto_solve_speed, &mut sys.rng);

    let count = (sys.s_allocated.i_pieces_nbr as usize).min(sys.ps_pieces.len());
    if count == 0 {
        return;
    }

    let i_start = (sys.rng.next_u32() as usize) % count;

    for i_l in 0..count {
        let i = (i_l + i_start) % count;
        if !sys.ps_pieces[i].b_finished {
            let group_id = sys.ps_pieces[i].i_group_id;
            for j in 0..count {
                if sys.ps_pieces[j].i_group_id == group_id {
                    {
                        let p = &mut sys.ps_pieces[j];
                        p.i_actual_angle = 0;
                        p.i_actual_mirror = 1;
                        if let Some(p0) = p.ps_piece_in_plane.first_mut() {
                            p0.i_actual_x = p0.i_original_x;
                            p0.i_actual_y = p0.i_original_y;
                        }
                    }
                    puzzle_calculate_corners(sys, j);
                }
            }
            break;
        }
    }
}

/// Periodically dismantles one piece from a multi-piece group and moves/rotates it randomly
/// (`puzzle_auto_shuffle`).
pub fn puzzle_auto_shuffle(sys: &mut PuzzleFilterSys) {
    if sys.s_current_param.i_auto_shuffle_speed < 500 {
        return;
    }

    sys.i_auto_shuffle_countdown_val -= 1;
    if sys.i_auto_shuffle_countdown_val > 0 {
        return;
    }

    sys.i_auto_shuffle_countdown_val =
        init_countdown(sys.s_current_param.i_auto_shuffle_speed, &mut sys.rng);

    let count = (sys.s_allocated.i_pieces_nbr as usize).min(sys.ps_pieces.len());
    if count == 0 || sys.ps_desk_planes.is_empty() {
        return;
    }

    let i_start = (sys.rng.next_u32() as usize) % count;

    for i_l in 0..count {
        let i = (i_l + i_start) % count;
        let grp = sys.ps_pieces[i].i_group_id as usize;
        if sys.pi_group_qty.get(grp).copied().unwrap_or(0) > 1 {
            let mut i_new_group = 0usize;
            while i_new_group < count {
                if sys.pi_group_qty.get(i_new_group).copied() == Some(0) {
                    break;
                }
                i_new_group += 1;
            }

            let (cx, cy) = {
                let p = &mut sys.ps_pieces[i];
                p.i_group_id = i_new_group as u32;
                p.b_finished = false;
                (p.i_center_x, p.i_center_y)
            };

            match sys.s_current_param.i_rotate {
                1 => {
                    let rot = ((sys.rng.next_u32() % 2) * 2) as i8;
                    puzzle_rotate_pce(sys, i, rot, cx, cy, false);
                }
                2 => {
                    let rot = (sys.rng.next_u32() % 4) as i8;
                    puzzle_rotate_pce(sys, i, rot, cx, cy, false);
                }
                3 => {
                    let rot = (sys.rng.next_u32() % 8) as i8;
                    puzzle_rotate_pce(sys, i, rot, cx, cy, false);
                }
                _ => {}
            }

            let desk0 = sys.ps_desk_planes[0];
            if !sys.ps_pieces[i].ps_piece_in_plane.is_empty() {
                let p0_w = sys.ps_pieces[i].ps_piece_in_plane[0].i_width;
                let p0_h = sys.ps_pieces[i].ps_piece_in_plane[0].i_lines;
                let span_x = (desk0.i_width - 2 * desk0.i_border_width - p0_w).max(1) as u32;
                let span_y = (desk0.i_lines - 2 * desk0.i_border_lines - p0_h).max(1) as u32;
                let rand_x = (sys.rng.next_u32() % span_x) as i32;
                let rand_y = (sys.rng.next_u32() % span_y) as i32;

                let p = &mut sys.ps_pieces[i];
                p.ps_piece_in_plane[0].i_actual_x = desk0.i_border_width
                    + rand_x
                    + p0_w / 2 * (1 - p.i_step_x_x)
                    - (p0_h / 2) * p.i_step_y_x;
                p.ps_piece_in_plane[0].i_actual_y = desk0.i_border_lines
                    + rand_y
                    + p0_h / 2 * (1 - p.i_step_y_y)
                    - (p0_w / 2) * p.i_step_x_y;
            }

            let mut i_left_pce: Option<usize> = None;
            let mut i_right_pce: Option<usize> = None;
            let mut i_top_pce: Option<usize> = None;
            let mut i_btm_pce: Option<usize> = None;

            let orig_row = sys.ps_pieces[i].i_original_row;
            let orig_col = sys.ps_pieces[i].i_original_col;

            let mut i_pce = 0usize;
            for _i_row in 0..sys.s_allocated.i_rows {
                for _i_col in 0..sys.s_allocated.i_cols {
                    if i_pce >= count {
                        break;
                    }
                    let other_row = sys.ps_pieces[i_pce].i_original_row;
                    let other_col = sys.ps_pieces[i_pce].i_original_col;
                    if orig_row == other_row {
                        if orig_col == other_col - 1 {
                            i_right_pce = Some(i_pce);
                        } else if orig_col == other_col + 1 {
                            i_left_pce = Some(i_pce);
                        }
                    } else if orig_col == other_col {
                        if orig_row == other_row - 1 {
                            i_btm_pce = Some(i_pce);
                        } else if orig_row == other_row + 1 {
                            i_top_pce = Some(i_pce);
                        }
                    }
                    i_pce += 1;
                }
            }

            if sys.ps_pieces[i].i_left_shape == 0 && orig_col != 0 {
                if let Some(left_idx) = i_left_pce {
                    let shape = 6
                        + 8
                        + 8 * (sys.rng.next_u32() % (SHAPES_QTY as u32)) as i32
                        + (sys.rng.next_i32() & 0x01);
                    sys.ps_pieces[left_idx].i_right_shape = shape;
                    sys.ps_pieces[i].i_left_shape = (shape - 6) ^ 0x01;
                }
            }

            if sys.ps_pieces[i].i_right_shape == 6 && orig_col != sys.s_allocated.i_cols - 1 {
                if let Some(right_idx) = i_right_pce {
                    let shape = 6
                        + 8
                        + 8 * (sys.rng.next_u32() % (SHAPES_QTY as u32)) as i32
                        + (sys.rng.next_i32() & 0x01);
                    sys.ps_pieces[i].i_right_shape = shape;
                    sys.ps_pieces[right_idx].i_left_shape = (shape - 6) ^ 0x01;
                }
            }

            if sys.ps_pieces[i].i_top_shape == 2 && orig_row != 0 {
                if let Some(top_idx) = i_top_pce {
                    let shape = 4
                        + 8
                        + 8 * (sys.rng.next_u32() % (SHAPES_QTY as u32)) as i32
                        + (sys.rng.next_i32() & 0x01);
                    sys.ps_pieces[top_idx].i_btm_shape = shape;
                    sys.ps_pieces[i].i_top_shape = (shape - 2) ^ 0x01;
                }
            }

            if sys.ps_pieces[i].i_btm_shape == 4 && orig_row != sys.s_allocated.i_rows - 1 {
                if let Some(btm_idx) = i_btm_pce {
                    let shape = 4
                        + 8
                        + 8 * (sys.rng.next_u32() % (SHAPES_QTY as u32)) as i32
                        + (sys.rng.next_i32() & 0x01);
                    sys.ps_pieces[i].i_btm_shape = shape;
                    sys.ps_pieces[btm_idx].i_top_shape = (shape - 2) ^ 0x01;
                }
            }

            puzzle_calculate_corners(sys, i);
            break;
        }
    }
}

/// Captures current piece positions, shapes, and orientations into a `SaveGame` snapshot
/// (`puzzle_save`).
pub fn puzzle_save(sys: &PuzzleFilterSys) -> VlcResult<SaveGame> {
    if sys.ps_desk_planes.is_empty() {
        return Err(VlcError::InvalidArg(
            "desk plane geometry is not initialized".to_string(),
        ));
    }

    let i_cols = sys.s_allocated.i_cols;
    let i_rows = sys.s_allocated.i_rows;
    if i_cols <= 0 || i_rows <= 0 {
        return Err(VlcError::InvalidArg(
            "allocated rows and cols must be positive".to_string(),
        ));
    }

    let total = (i_cols as usize) * (i_rows as usize);
    if sys.ps_pieces.len() < total {
        return Err(VlcError::InvalidArg(
            "allocated piece list is shorter than rows * cols".to_string(),
        ));
    }

    let i_border_width = sys.ps_desk_planes[0].i_border_width;
    let i_border_lines = sys.ps_desk_planes[0].i_border_lines;
    let usable_w = (sys.ps_desk_planes[0].i_width - 2 * i_border_width) as f32;
    let usable_h = (sys.ps_desk_planes[0].i_lines - 2 * i_border_lines) as f32;

    let mut ps_pieces = Vec::with_capacity(total);
    for p in sys.ps_pieces.iter().take(total) {
        let (ax, ay) = p
            .ps_piece_in_plane
            .first()
            .map(|pl| (pl.i_actual_x, pl.i_actual_y))
            .unwrap_or((0, 0));

        let f_pos_x = if usable_w != 0.0 {
            (ax - i_border_width) as f32 / usable_w
        } else {
            0.0
        };
        let f_pos_y = if usable_h != 0.0 {
            (ay - i_border_lines) as f32 / usable_h
        } else {
            0.0
        };

        ps_pieces.push(SavePiece {
            i_original_row: p.i_original_row,
            i_original_col: p.i_original_col,
            i_top_shape: p.i_top_shape,
            i_btm_shape: p.i_btm_shape,
            i_right_shape: p.i_right_shape,
            i_left_shape: p.i_left_shape,
            f_pos_x,
            f_pos_y,
            i_actual_angle: p.i_actual_angle,
            i_actual_mirror: p.i_actual_mirror,
        });
    }

    Ok(SaveGame {
        i_rows,
        i_cols,
        i_rotate: sys.s_allocated.i_rotate,
        ps_pieces,
    })
}

/// Restores piece positions, shapes, and orientations from a `SaveGame` snapshot (`puzzle_load`).
pub fn puzzle_load(sys: &mut PuzzleFilterSys, save_game: &SaveGame) {
    if sys.s_current_param.i_cols != save_game.i_cols
        || sys.s_allocated.i_rows != save_game.i_rows
        || sys.s_allocated.i_rotate != save_game.i_rotate
        || sys.ps_desk_planes.is_empty()
    {
        return;
    }

    let count = (sys.s_allocated.i_pieces_nbr as usize)
        .min(sys.ps_pieces.len())
        .min(save_game.ps_pieces.len());

    let i_border_width = sys.ps_desk_planes[0].i_border_width;
    let i_border_lines = sys.ps_desk_planes[0].i_border_lines;
    let usable_w = (sys.ps_desk_planes[0].i_width - 2 * i_border_width) as f32;
    let usable_h = (sys.ps_desk_planes[0].i_lines - 2 * i_border_lines) as f32;

    for i_pce in 0..count {
        let saved = &save_game.ps_pieces[i_pce];
        for i in 0..count {
            if sys.ps_pieces[i].i_original_row == saved.i_original_row
                && sys.ps_pieces[i].i_original_col == saved.i_original_col
            {
                {
                    let p = &mut sys.ps_pieces[i];
                    let new_x = i_border_width + (usable_w * saved.f_pos_x) as i32;
                    let new_y = i_border_lines + (usable_h * saved.f_pos_y) as i32;
                    if let Some(plane0) = p.ps_piece_in_plane.first_mut() {
                        plane0.i_actual_x = new_x;
                        plane0.i_actual_y = new_y;
                    }
                    p.i_top_shape = saved.i_top_shape;
                    p.i_btm_shape = saved.i_btm_shape;
                    p.i_right_shape = saved.i_right_shape;
                    p.i_left_shape = saved.i_left_shape;
                    p.i_actual_angle = saved.i_actual_angle;
                    p.i_actual_mirror = saved.i_actual_mirror;
                    p.i_group_id = i_pce as u32;
                    p.b_finished = false;
                }
                puzzle_calculate_corners(sys, i);
                break;
            }
        }
    }

    for i_pce in 0..count {
        let mut i_left_pce: Option<usize> = None;
        let mut i_right_pce: Option<usize> = None;
        let mut i_top_pce: Option<usize> = None;
        let mut i_btm_pce: Option<usize> = None;

        let orig_row = sys.ps_pieces[i_pce].i_original_row;
        let orig_col = sys.ps_pieces[i_pce].i_original_col;

        let mut i_pce_pair = 0usize;
        for _i_row in 0..sys.s_allocated.i_rows {
            for _i_col in 0..sys.s_allocated.i_cols {
                if i_pce_pair >= count {
                    break;
                }
                let pair_row = sys.ps_pieces[i_pce_pair].i_original_row;
                let pair_col = sys.ps_pieces[i_pce_pair].i_original_col;
                if orig_row == pair_row {
                    if orig_col == pair_col - 1 {
                        i_right_pce = Some(i_pce_pair);
                    } else if orig_col == pair_col + 1 {
                        i_left_pce = Some(i_pce_pair);
                    }
                } else if orig_col == pair_col {
                    if orig_row == pair_row - 1 {
                        i_btm_pce = Some(i_pce_pair);
                    } else if orig_row == pair_row + 1 {
                        i_top_pce = Some(i_pce_pair);
                    }
                }
                i_pce_pair += 1;
            }
        }

        if sys.ps_pieces[i_pce].i_left_shape == 0 && orig_col != 0 {
            if let Some(left_idx) = i_left_pce {
                let shape = 6
                    + 8
                    + 8 * (sys.rng.next_u32() % (SHAPES_QTY as u32)) as i32
                    + (sys.rng.next_i32() & 0x01);
                sys.ps_pieces[left_idx].i_right_shape = shape;
                sys.ps_pieces[i_pce].i_left_shape = (shape - 6) ^ 0x01;
            }
        }

        if sys.ps_pieces[i_pce].i_right_shape == 6 && orig_col != sys.s_allocated.i_cols - 1 {
            if let Some(right_idx) = i_right_pce {
                let shape = 6
                    + 8
                    + 8 * (sys.rng.next_u32() % (SHAPES_QTY as u32)) as i32
                    + (sys.rng.next_i32() & 0x01);
                sys.ps_pieces[i_pce].i_right_shape = shape;
                sys.ps_pieces[right_idx].i_left_shape = (shape - 6) ^ 0x01;
            }
        }

        if sys.ps_pieces[i_pce].i_top_shape == 2 && orig_row != 0 {
            if let Some(top_idx) = i_top_pce {
                let shape = 4
                    + 8
                    + 8 * (sys.rng.next_u32() % (SHAPES_QTY as u32)) as i32
                    + (sys.rng.next_i32() & 0x01);
                sys.ps_pieces[top_idx].i_btm_shape = shape;
                sys.ps_pieces[i_pce].i_top_shape = (shape - 2) ^ 0x01;
            }
        }

        if sys.ps_pieces[i_pce].i_btm_shape == 4 && orig_row != sys.s_allocated.i_rows - 1 {
            if let Some(btm_idx) = i_btm_pce {
                let shape = 4
                    + 8
                    + 8 * (sys.rng.next_u32() % (SHAPES_QTY as u32)) as i32
                    + (sys.rng.next_i32() & 0x01);
                sys.ps_pieces[i_pce].i_btm_shape = shape;
                sys.ps_pieces[btm_idx].i_top_shape = (shape - 2) ^ 0x01;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_param(rows: i32, cols: i32) -> PuzzleParam {
        PuzzleParam {
            i_rows: rows,
            i_cols: cols,
            i_pict_width: 640,
            i_pict_height: 480,
            i_desk_width: 640,
            i_desk_height: 480,
            i_piece_types: PIECE_TYPE_NBR,
            i_pieces_nbr: (rows * cols) as u32,
            i_preview_size: 20,
            i_shape_size: 90,
            i_border: 10,
            i_planes: 3,
            b_preview: true,
            b_blackslot: false,
            b_near: true,
            b_advanced: true,
            i_mode: 0,
            i_rotate: 3,
            i_auto_shuffle_speed: 1000,
            i_auto_solve_speed: 1000,
        }
    }

    fn sample_picture(w: i32, h: i32) -> PuzzlePictureDesc {
        PuzzlePictureDesc {
            planes: vec![
                PlaneSpec {
                    visible_lines: h,
                    pitch: w,
                    visible_pitch: w,
                    pixel_pitch: 1,
                },
                PlaneSpec {
                    visible_lines: h / 2,
                    pitch: w / 2,
                    visible_pitch: w / 2,
                    pixel_pitch: 1,
                },
                PlaneSpec {
                    visible_lines: h / 2,
                    pitch: w / 2,
                    visible_pitch: w / 2,
                    pixel_pitch: 1,
                },
            ],
        }
    }

    #[test]
    fn bake_and_shape_complements() {
        let mut sys = PuzzleFilterSys::with_param(sample_param(3, 4), 42);
        let pic = sample_picture(640, 480);
        puzzle_bake(&mut sys, &pic, &pic).expect("puzzle_bake should succeed");

        assert!(sys.b_init);
        assert_eq!(sys.ps_pieces.len(), 12);
        assert_eq!(sys.ps_puzzle_array.len(), 4);
        assert_eq!(sys.ps_puzzle_array[0].len(), 5);
        assert_eq!(sys.i_magnet_accuracy, (640 / 50) + 3);

        // Verify adjacent interior pieces share complementary left/right & top/btm shape IDs.
        for b in &sys.ps_pieces {
            for a in &sys.ps_pieces {
                if a.i_original_row == b.i_original_row && a.i_original_col + 1 == b.i_original_col
                {
                    assert_eq!(b.i_left_shape, (a.i_right_shape - 6) ^ 0x01);
                }
                if a.i_original_col == b.i_original_col && a.i_original_row + 1 == b.i_original_row
                {
                    assert_eq!(b.i_top_shape, (a.i_btm_shape - 2) ^ 0x01);
                }
            }
        }
    }

    #[test]
    fn sliding_puzzle_solvability_and_shuffle() {
        let mut param = sample_param(3, 3);
        param.b_blackslot = true;
        param.b_advanced = false;
        param.i_rotate = 0;
        let mut sys = PuzzleFilterSys::with_param(param, 99);
        sys.s_allocated = param;

        // Solved order [0..9] is valid and finished.
        let solved: Vec<i32> = (0..9).collect();
        assert!(puzzle_is_finished(&sys, &solved));
        assert!(puzzle_is_valid(&sys, &solved));

        // Swapping tiles 0 and 1 changes parity -> unsolvable.
        let mut unsolvable = solved.clone();
        unsolvable.swap(0, 1);
        assert!(!puzzle_is_valid(&sys, &unsolvable));

        puzzle_shuffle(&mut sys).expect("puzzle_shuffle should succeed");
        assert!(!puzzle_is_finished(&sys, &sys.pi_order));
        assert!(puzzle_is_valid(&sys, &sys.pi_order));
        assert_ne!(sys.i_selected, NO_PCE);
    }

    #[test]
    fn save_load_roundtrip_and_layer_ordering() {
        let mut sys = PuzzleFilterSys::with_param(sample_param(2, 3), 7);
        let pic = sample_picture(600, 400);
        puzzle_bake(&mut sys, &pic, &pic).expect("bake failed");

        let saved = puzzle_save(&sys).expect("save failed");
        assert_eq!(saved.i_rows, 2);
        assert_eq!(saved.i_cols, 3);
        assert_eq!(saved.ps_pieces.len(), 6);

        // Perturb piece coordinates and restore via puzzle_load.
        let expected_x = sys.ps_pieces[0].ps_piece_in_plane[0].i_actual_x;
        let expected_y = sys.ps_pieces[0].ps_piece_in_plane[0].i_actual_y;
        sys.ps_pieces[0].ps_piece_in_plane[0].i_actual_x += 77;
        sys.ps_pieces[0].ps_piece_in_plane[0].i_actual_y -= 33;

        puzzle_load(&mut sys, &saved);
        assert!(
            (sys.ps_pieces[0].ps_piece_in_plane[0].i_actual_x - expected_x).abs() <= 1,
            "restored x should match within float rounding"
        );
        assert!(
            (sys.ps_pieces[0].ps_piece_in_plane[0].i_actual_y - expected_y).abs() <= 1,
            "restored y should match within float rounding"
        );

        puzzle_count_pce_group(&mut sys);
        puzzle_sort_layers(&mut sys).expect("sort layers failed");
        assert_eq!(sys.ps_pieces.len(), 6);

        let target_group = sys.ps_pieces[3].i_group_id;
        puzzle_piece_foreground(&mut sys, 3).expect("foreground failed");
        assert_eq!(sys.ps_pieces[0].i_group_id, target_group);
    }

    #[test]
    fn group_snapping_and_accuracy_completion() {
        let mut param = sample_param(1, 2);
        param.b_advanced = false;
        param.i_rotate = 0;
        let mut sys = PuzzleFilterSys::with_param(param, 5);
        let pic = sample_picture(200, 100);
        puzzle_bake(&mut sys, &pic, &pic).expect("bake failed");

        // Place both pieces near their original locations and un-finish them.
        for p in &mut sys.ps_pieces {
            p.b_finished = false;
            p.i_actual_angle = 0;
            p.i_actual_mirror = 1;
            p.ps_piece_in_plane[0].i_actual_x = p.ps_piece_in_plane[0].i_original_x + 1;
            p.ps_piece_in_plane[0].i_actual_y = p.ps_piece_in_plane[0].i_original_y;
        }
        for i in 0..sys.ps_pieces.len() {
            puzzle_calculate_corners(&mut sys, i);
        }

        // Run group solve twice to cover both pieces in the loop.
        puzzle_solve_pces_group(&mut sys);
        puzzle_solve_pces_group(&mut sys);
        assert_eq!(sys.ps_pieces[0].i_group_id, sys.ps_pieces[1].i_group_id);

        // Run accuracy check across two full cycles to snap and mark finished.
        for _ in 0..(2 * sys.ps_pieces.len()) {
            puzzle_solve_pces_accuracy(&mut sys);
        }
        assert!(sys.b_finished);
        assert!(sys.ps_pieces.iter().all(|p| p.b_finished));
    }
}
