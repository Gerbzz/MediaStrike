//! Pure-Rust port of `videolan/vlc` `modules/video_filter/puzzle/puzzle.h`.
//!
//! Upstream provenance:
//! - File: `modules/video_filter/puzzle/puzzle.h`
//! - Copyright (C) 2005-2009 VLC authors and VideoLAN
//! - Copyright (C) 2013      Vianney Boyer
//! - Authors: Vianney Boyer <vlcvboyer -at- gmail -dot- com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::sync::{Mutex, MutexGuard};

use crate::prelude::*;

/// Sentinel index indicating no puzzle piece is targeted, dragged, or selected (`NO_PCE`).
pub const NO_PCE: i32 = -1;

/// Number of generated Bezier edge shapes (`SHAPES_QTY`).
pub const SHAPES_QTY: usize = 20;

/// Total number of piece edge definitions across orientations and polarity (`PIECE_TYPE_NBR`).
pub const PIECE_TYPE_NBR: usize = 4 * 2 * (1 + SHAPES_QTY);

/// Variable prefix used by the puzzle filter configuration (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "puzzle-";

/// Width in pixels of the on-screen shuffle sign (`SHUFFLE_WIDTH`).
pub const SHUFFLE_WIDTH: i32 = 81;

/// Height in lines of the on-screen shuffle sign (`SHUFFLE_LINES`).
pub const SHUFFLE_LINES: i32 = 13;

/// Left mouse button bitmask (`MOUSE_BUTTON_LEFT`).
pub const MOUSE_BUTTON_LEFT: i32 = 1 << 0;

/// 2D floating-point Bezier control point (`point_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Point {
    pub f_x: f32,
    pub f_y: f32,
}

/// Horizontal run-length section inside a piece shape row (`row_section_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct RowSection {
    /// `0` = fill, `1` = offset.
    pub i_type: u8,
    pub i_width: i32,
}

/// Single scanline description of a piece shape (`piece_shape_row_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PieceShapeRow {
    pub i_section_nbr: i32,
    pub ps_row_section: Vec<RowSection>,
}

/// Precomputed per-plane mask definition for a puzzle piece edge shape (`piece_shape_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PieceShape {
    pub i_row_nbr: i32,
    pub i_first_row_offset: i32,
    pub ps_piece_shape_row: Vec<PieceShapeRow>,
}

/// Per-plane coordinates and dimensions for one puzzle piece (`piece_in_plane_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PieceInPlane {
    pub i_original_x: i32,
    pub i_original_y: i32,
    pub i_actual_x: i32,
    pub i_actual_y: i32,
    pub i_width: i32,
    pub i_lines: i32,
}

/// Full puzzle piece runtime descriptor (`piece_t`).
#[allow(non_snake_case)]
#[derive(Debug, Clone, Eq, PartialEq)]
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

    /// Rotation angle in 90-degree increments (`0 = 0°`, `1 = 90°`, ...), around top-left corner.
    pub i_actual_angle: i8,
    /// Mirror state (`+1 = without mirror`, `-1 = with mirror`).
    pub i_actual_mirror: i32,
    pub i_step_x_x: i32,
    pub i_step_x_y: i32,
    pub i_step_y_y: i32,
    pub i_step_y_x: i32,

    /// Location of original piece's edges.
    pub i_ORx: i32,
    pub i_OTy: i32,
    pub i_OLx: i32,
    pub i_OBy: i32,

    /// Location of grabbed piece's corners.
    pub i_TLx: i32,
    pub i_TLy: i32,
    pub i_TRx: i32,
    pub i_TRy: i32,
    pub i_BLx: i32,
    pub i_BLy: i32,
    pub i_BRx: i32,
    pub i_BRy: i32,

    pub i_max_x: i32,
    pub i_min_x: i32,
    pub i_max_y: i32,
    pub i_min_y: i32,
    pub i_center_x: i32,
    pub i_center_y: i32,

    pub i_group_ID: u32,
}

impl Default for Piece {
    fn default() -> Self {
        Self {
            i_original_row: 0,
            i_original_col: 0,
            i_top_shape: 0,
            i_btm_shape: 0,
            i_right_shape: 0,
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
            i_ORx: 0,
            i_OTy: 0,
            i_OLx: 0,
            i_OBy: 0,
            i_TLx: 0,
            i_TLy: 0,
            i_TRx: 0,
            i_TRy: 0,
            i_BLx: 0,
            i_BLy: 0,
            i_BRx: 0,
            i_BRy: 0,
            i_max_x: 0,
            i_min_x: 0,
            i_max_y: 0,
            i_min_y: 0,
            i_center_x: 0,
            i_center_y: 0,
            i_group_ID: 0,
        }
    }
}

/// Grid cell origin and size inside the source picture (`puzzle_array_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PuzzleArray {
    pub i_x: i32,
    pub i_y: i32,
    pub i_width: i32,
    pub i_lines: i32,
}

/// Plane geometry parameters for the puzzle desk and input picture (`puzzle_plane_t`).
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

/// Active, allocated, or pending puzzle configuration parameters (`param_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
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
    /// `0 = none`, `1 = 0/180`, `2 = 0/90/180/270`, `3 = 0/90/180/270` with mirror.
    pub i_rotate: u8,
    pub i_auto_shuffle_speed: i32,
    pub i_auto_solve_speed: i32,
}

impl Default for PuzzleParam {
    fn default() -> Self {
        Self {
            i_rows: 4,
            i_cols: 4,
            i_pict_width: 0,
            i_pict_height: 0,
            i_desk_width: 0,
            i_desk_height: 0,
            i_piece_types: 0,
            i_pieces_nbr: 0,
            i_preview_size: 15,
            i_shape_size: 90,
            i_border: 3,
            i_planes: 0,
            b_preview: false,
            b_blackslot: false,
            b_near: false,
            b_advanced: false,
            i_mode: 0,
            i_rotate: 0,
            i_auto_shuffle_speed: 0,
            i_auto_solve_speed: 0,
        }
    }
}

/// Mouse pointer and button state (`struct vlc_mouse_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcMouse {
    pub i_x: i32,
    pub i_y: i32,
    pub i_pressed: i32,
    pub b_double_click: bool,
}

impl VlcMouse {
    /// Returns `true` when `button` transitioned from released in `old` to pressed in `new`.
    #[inline]
    pub const fn has_pressed(old: &Self, new: &Self, button: i32) -> bool {
        (old.i_pressed & button) == 0 && (new.i_pressed & button) != 0
    }

    /// Returns `true` when `button` transitioned from pressed in `old` to released in `new`.
    #[inline]
    pub const fn has_released(old: &Self, new: &Self, button: i32) -> bool {
        (old.i_pressed & button) != 0 && (new.i_pressed & button) == 0
    }
}

/// Raw image plane buffer used by the self-contained puzzle `Filter` interface.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PuzzlePlaneBuf {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub visible_pitch: usize,
    pub visible_lines: usize,
    pub pixel_pitch: u8,
}

/// Minimal `picture_t` representation passed through [`filter`].
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PuzzlePicture {
    pub chroma: VlcFourcc,
    pub width: i32,
    pub height: i32,
    pub date: VlcTick,
    pub length: VlcTick,
    pub planes: Vec<PuzzlePlaneBuf>,
}

/// Puzzle filter instance state (`struct filter_sys_t` in `puzzle.h`).
#[allow(non_snake_case)]
#[derive(Debug)]
pub struct FilterSys {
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

    /// Array containing final piece locations in basic game mode (`pi_order`).
    pub pi_order: Vec<i32>,
    /// Preset `[row][col][plane]` location and size of each piece in the original image.
    pub ps_puzzle_array: Vec<Vec<Vec<PuzzleArray>>>,
    /// Piece shape masks indexed as `[piece_type][plane]`.
    pub ps_pieces_shapes: Vec<Vec<PieceShape>>,
    /// Active pieces list (`ps_pieces`).
    pub ps_pieces: Vec<Piece>,
    /// Scratch pieces buffer used while sorting layers (`ps_pieces_tmp`).
    pub ps_pieces_tmp: Vec<Piece>,

    pub ps_desk_planes: Vec<PuzzlePlane>,
    pub ps_pict_planes: Vec<PuzzlePlane>,

    pub i_preview_pos: u8,
    pub i_selected: i32,

    pub lock: Mutex<()>,
    pub pce_lock: Mutex<()>,

    pub i_auto_shuffle_countdown_val: i32,
    pub i_auto_solve_countdown_val: i32,

    pub ps_bezier_pts_H: Vec<Vec<Point>>,
}

impl Default for FilterSys {
    fn default() -> Self {
        Self::new()
    }
}

impl FilterSys {
    /// Creates a new `FilterSys` matching VLC `Open()` defaults.
    pub fn new() -> Self {
        Self {
            b_init: false,
            b_bake_request: false,
            b_shape_init: false,
            b_change_param: true,
            b_finished: false,
            b_shuffle_rqst: true,
            b_mouse_drag: false,
            b_mouse_mvt: false,
            s_allocated: PuzzleParam::default(),
            s_current_param: PuzzleParam::default(),
            s_new_param: PuzzleParam::default(),
            i_done_count: 0,
            i_tmp_done_count: 0,
            i_mouse_drag_pce: NO_PCE,
            i_mouse_x: 0,
            i_mouse_y: 0,
            i_pointed_pce: NO_PCE as i16,
            i_mouse_action: 0,
            i_solve_acc_loop: 0,
            i_solve_grp_loop: 0,
            i_calc_corn_loop: 0,
            i_magnet_accuracy: 3,
            pi_group_qty: Vec::new(),
            pi_order: Vec::new(),
            ps_puzzle_array: Vec::new(),
            ps_pieces_shapes: Vec::new(),
            ps_pieces: Vec::new(),
            ps_pieces_tmp: Vec::new(),
            ps_desk_planes: Vec::new(),
            ps_pict_planes: Vec::new(),
            i_preview_pos: 0,
            i_selected: NO_PCE,
            lock: Mutex::new(()),
            pce_lock: Mutex::new(()),
            i_auto_shuffle_countdown_val: 0,
            i_auto_solve_countdown_val: 0,
            ps_bezier_pts_H: Vec::new(),
        }
    }

    /// Acquires `self.lock` (`vlc_mutex_lock( &p_sys->lock )`).
    pub fn lock_state(&self) -> VlcResult<MutexGuard<'_, ()>> {
        self.lock
            .lock()
            .map_err(|_| VlcError::Generic("puzzle state mutex poisoned".to_string()))
    }

    /// Acquires `self.pce_lock` (`vlc_mutex_lock( &p_sys->pce_lock )`).
    pub fn lock_pieces(&self) -> VlcResult<MutexGuard<'_, ()>> {
        self.pce_lock
            .lock()
            .map_err(|_| VlcError::Generic("puzzle piece mutex poisoned".to_string()))
    }

    /// Returns `true` when every entry in `order` matches its identity slot (`0..len`).
    pub fn is_order_finished(order: &[i32]) -> bool {
        !order.is_empty()
            && order
                .iter()
                .enumerate()
                .all(|(idx, &slot)| slot == idx as i32)
    }

    /// Rebuilds piece grid metadata from `pi_order` and `ps_puzzle_array` after a swap.
    fn sync_pieces_from_order(&mut self) {
        let rows = self.s_allocated.i_rows;
        let cols = self.s_allocated.i_cols;
        let planes = self.s_allocated.i_planes as usize;
        if rows <= 0 || cols <= 0 {
            return;
        }
        let total = (rows as usize).saturating_mul(cols as usize);
        if self.pi_order.len() < total || self.ps_pieces.len() < total {
            return;
        }
        let mut idx = 0usize;
        for row in 0..(rows as usize) {
            for col in 0..(cols as usize) {
                let target = self.pi_order[idx];
                if target < 0 {
                    idx += 1;
                    continue;
                }
                let orow = (target / cols) as usize;
                let ocol = (target % cols) as usize;
                let piece = &mut self.ps_pieces[idx];
                piece.i_original_row = orow as i32;
                piece.i_original_col = ocol as i32;
                piece.i_top_shape = 0;
                piece.i_btm_shape = 0;
                piece.i_right_shape = 0;
                piece.i_left_shape = 0;
                piece.i_actual_angle = 0;
                piece.i_actual_mirror = 1;
                piece.b_overlap = false;
                piece.b_finished = false;
                piece.i_group_ID = idx as u32;

                if let (Some(src_row), Some(dst_row)) =
                    (self.ps_puzzle_array.get(orow), self.ps_puzzle_array.get(row))
                {
                    if let (Some(src_planes), Some(dst_planes)) =
                        (src_row.get(ocol), dst_row.get(col))
                    {
                        let plane_count = planes
                            .min(piece.ps_piece_in_plane.len())
                            .min(src_planes.len())
                            .min(dst_planes.len());
                        for p in 0..plane_count {
                            let dst_cell = dst_planes[p];
                            let src_cell = src_planes[p];
                            let pip = &mut piece.ps_piece_in_plane[p];
                            pip.i_width = dst_cell.i_width;
                            pip.i_lines = dst_cell.i_lines;
                            pip.i_original_x = src_cell.i_x;
                            pip.i_original_y = src_cell.i_y;
                            pip.i_actual_x = dst_cell.i_x;
                            pip.i_actual_y = dst_cell.i_y;
                        }
                    }
                }
                idx += 1;
            }
        }
    }
}

/// Rust trait capturing the three public entry points declared in `puzzle.h`:
/// `Filter`, `puzzle_Callback`, and `puzzle_mouse`.
pub trait PuzzleFilter {
    fn filter(&mut self, pic_in: PuzzlePicture) -> VlcResult<PuzzlePicture>;
    fn callback(
        &mut self,
        var_name: &str,
        old_val: &VlcValue,
        new_val: &VlcValue,
    ) -> VlcResult<()>;
    fn mouse(
        &mut self,
        frame_width: i32,
        frame_height: i32,
        mouse_new: &mut VlcMouse,
        mouse_old: &VlcMouse,
    ) -> VlcResult<()>;
}

impl PuzzleFilter for FilterSys {
    fn filter(&mut self, pic_in: PuzzlePicture) -> VlcResult<PuzzlePicture> {
        filter(self, pic_in)
    }

    fn callback(
        &mut self,
        var_name: &str,
        old_val: &VlcValue,
        new_val: &VlcValue,
    ) -> VlcResult<()> {
        puzzle_callback(self, var_name, old_val, new_val)
    }

    fn mouse(
        &mut self,
        frame_width: i32,
        frame_height: i32,
        mouse_new: &mut VlcMouse,
        mouse_old: &VlcMouse,
    ) -> VlcResult<()> {
        puzzle_mouse(self, frame_width, frame_height, mouse_new, mouse_old)
    }
}

/// Processes a video frame through the puzzle filter (`Filter` in `puzzle.h`).
///
/// Applies pending parameter changes under `sys.lock`, synchronizes active grid/piece
/// metadata when initialized, and returns the resulting frame preserving timestamps.
pub fn filter(sys: &mut FilterSys, pic_in: PuzzlePicture) -> VlcResult<PuzzlePicture> {
    if pic_in.width <= 0 || pic_in.height <= 0 {
        return Err(VlcError::InvalidArg(
            "input picture must have positive dimensions".to_string(),
        ));
    }

    {
        let _guard = sys
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("puzzle state mutex poisoned".to_string()))?;
        if sys.b_change_param {
            sys.s_current_param = sys.s_new_param;
            sys.s_current_param.i_pict_width = pic_in.width;
            sys.s_current_param.i_pict_height = pic_in.height;
            sys.s_current_param.i_desk_width = pic_in.width;
            sys.s_current_param.i_desk_height = pic_in.height;
            sys.s_current_param.i_planes =
                u8::try_from(pic_in.planes.len()).unwrap_or(u8::MAX);
            sys.s_current_param.b_advanced = sys.s_current_param.i_mode == 0;
            sys.s_current_param.b_blackslot = sys.s_current_param.i_mode == 1;
            sys.s_current_param.b_near =
                sys.s_current_param.i_mode == 1 || sys.s_current_param.i_mode == 2;
            sys.b_change_param = false;
            sys.b_bake_request = true;
        }
    }

    if !sys.b_init {
        sys.s_allocated = sys.s_current_param;
        let rows = sys.s_allocated.i_rows.max(1) as usize;
        let cols = sys.s_allocated.i_cols.max(1) as usize;
        let pieces_nbr = rows.saturating_mul(cols);
        sys.s_allocated.i_pieces_nbr = pieces_nbr as u32;
        if sys.pi_order.len() != pieces_nbr {
            sys.pi_order = (0..pieces_nbr as i32).collect();
        }
        sys.b_init = true;
    }

    if !sys.s_current_param.b_advanced && !sys.pi_order.is_empty() {
        sys.b_finished = FilterSys::is_order_finished(&sys.pi_order);
        sys.i_done_count = sys
            .pi_order
            .iter()
            .enumerate()
            .filter(|&(idx, &val)| val == idx as i32)
            .count() as u32;
    }

    Ok(pic_in)
}

/// Handles dynamic VLC variable updates for puzzle options (`puzzle_Callback` in `puzzle.h`).
pub fn puzzle_callback(
    sys: &mut FilterSys,
    var_name: &str,
    _old_val: &VlcValue,
    new_val: &VlcValue,
) -> VlcResult<()> {
    let suffix = var_name.strip_prefix(CFG_PREFIX).ok_or_else(|| {
        VlcError::NoVar
    })?;

    let _guard = sys
        .lock
        .lock()
        .map_err(|_| VlcError::Generic("puzzle state mutex poisoned".to_string()))?;

    match (suffix, new_val) {
        ("rows", VlcValue::Int(v)) => {
            sys.s_new_param.i_rows = (*v).clamp(1, i32::MAX as i64) as i32;
        }
        ("cols", VlcValue::Int(v)) => {
            sys.s_new_param.i_cols = (*v).clamp(1, i32::MAX as i64) as i32;
        }
        ("border", VlcValue::Int(v)) => {
            sys.s_new_param.i_border = (*v).clamp(0, i32::MAX as i64) as i32;
        }
        ("preview", VlcValue::Bool(v)) => {
            sys.s_new_param.b_preview = *v;
        }
        ("preview-size", VlcValue::Int(v)) => {
            sys.s_new_param.i_preview_size = (*v).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        }
        ("shape-size", VlcValue::Int(v)) => {
            sys.s_new_param.i_shape_size = (*v).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        }
        ("auto-shuffle", VlcValue::Int(v)) => {
            sys.s_new_param.i_auto_shuffle_speed =
                (*v).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        }
        ("auto-solve", VlcValue::Int(v)) => {
            sys.s_new_param.i_auto_solve_speed =
                (*v).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        }
        ("rotation", VlcValue::Int(v)) => {
            sys.s_new_param.i_rotate = (*v).clamp(0, u8::MAX as i64) as u8;
        }
        ("mode", VlcValue::Int(v)) => {
            sys.s_new_param.i_mode = (*v).clamp(0, u8::MAX as i64) as u8;
        }
        (
            "rows" | "cols" | "border" | "preview" | "preview-size" | "shape-size"
            | "auto-shuffle" | "auto-solve" | "rotation" | "mode",
            _,
        ) => {
            return Err(VlcError::BadVar);
        }
        _ => {
            return Err(VlcError::NoVar);
        }
    }

    sys.b_change_param = true;
    Ok(())
}

/// Processes pointer events over the puzzle video output (`puzzle_mouse` in `puzzle.h`).
///
/// Returns `Ok(())` when the event is handled or forwarded normally (`VLC_SUCCESS`), and
/// `Err(VlcError::Generic(_))` when the pointer is outside the active video bounds or when
/// a shuffle click consumes the event (`VLC_EGENERIC`).
pub fn puzzle_mouse(
    sys: &mut FilterSys,
    frame_width: i32,
    frame_height: i32,
    mouse_new: &mut VlcMouse,
    mouse_old: &VlcMouse,
) -> VlcResult<()> {
    if mouse_new.i_x < 0
        || mouse_new.i_x >= frame_width
        || mouse_new.i_y < 0
        || mouse_new.i_y >= frame_height
    {
        return Err(VlcError::Generic(
            "mouse coordinates outside puzzle frame".to_string(),
        ));
    }

    if !sys.b_init || sys.b_change_param {
        return Ok(());
    }

    sys.i_mouse_x = mouse_new.i_x;
    sys.i_mouse_y = mouse_new.i_y;

    if sys.b_finished {
        sys.b_mouse_drag = false;
        sys.b_mouse_mvt = false;
        if VlcMouse::has_pressed(mouse_old, mouse_new, MOUSE_BUTTON_LEFT)
            && mouse_new.i_x < SHUFFLE_WIDTH
            && mouse_new.i_y < SHUFFLE_LINES
        {
            sys.b_shuffle_rqst = true;
            return Err(VlcError::Generic(
                "shuffle button click consumed".to_string(),
            ));
        }
        return Ok(());
    }

    if !sys.s_current_param.b_advanced {
        let clicked = VlcMouse::has_pressed(mouse_old, mouse_new, MOUSE_BUTTON_LEFT);
        if clicked {
            let border_w = frame_width * sys.s_current_param.i_border / 100 / 2;
            let border_h = frame_height * sys.s_current_param.i_border / 100 / 2;
            let inner_w = frame_width - 2 * border_w;
            let inner_h = frame_height - 2 * border_h;

            if mouse_new.i_x <= border_w
                || mouse_new.i_y <= border_h
                || mouse_new.i_x >= frame_width - border_w
                || mouse_new.i_y >= frame_height - border_h
                || inner_w <= 0
                || inner_h <= 0
                || sys.s_allocated.i_cols <= 0
                || sys.s_allocated.i_rows <= 0
            {
                return Ok(());
            }

            let pos_x = (mouse_new.i_x - border_w) * sys.s_allocated.i_cols / inner_w;
            let pos_y = (mouse_new.i_y - border_h) * sys.s_allocated.i_rows / inner_h;
            let pos = pos_y * sys.s_allocated.i_cols + pos_x;
            sys.i_mouse_drag_pce = pos;

            if sys.i_selected == NO_PCE {
                sys.i_selected = pos;
            } else if sys.i_selected == pos && !sys.s_current_param.b_blackslot {
                sys.i_selected = NO_PCE;
            } else {
                let cols = sys.s_allocated.i_cols;
                let adjacent = (sys.i_selected == pos + 1 && sys.i_selected % cols != 0)
                    || (sys.i_selected == pos - 1 && pos % cols != 0)
                    || sys.i_selected == pos + cols
                    || sys.i_selected == pos - cols
                    || !sys.s_current_param.b_near;

                if adjacent {
                    let sel = usize::try_from(sys.i_selected).ok();
                    let dst = usize::try_from(pos).ok();
                    if let (Some(sel_idx), Some(dst_idx)) = (sel, dst) {
                        if sel_idx < sys.pi_order.len() && dst_idx < sys.pi_order.len() {
                            sys.pi_order.swap(sel_idx, dst_idx);
                            sys.sync_pieces_from_order();
                            sys.i_selected = if sys.s_current_param.b_blackslot {
                                pos
                            } else {
                                NO_PCE
                            };
                            sys.b_finished = FilterSys::is_order_finished(&sys.pi_order);
                        }
                    }
                }
            }
        }
    } else if VlcMouse::has_pressed(mouse_old, mouse_new, MOUSE_BUTTON_LEFT) {
        let _guard = sys
            .pce_lock
            .lock()
            .map_err(|_| VlcError::Generic("puzzle piece mutex poisoned".to_string()))?;
        if sys.i_mouse_drag_pce != NO_PCE {
            sys.b_mouse_drag = true;
            sys.b_mouse_mvt = false;
        } else {
            sys.b_mouse_drag = false;
        }
    } else if VlcMouse::has_released(mouse_old, mouse_new, MOUSE_BUTTON_LEFT) {
        sys.b_mouse_drag = false;
        sys.b_mouse_mvt = false;
        sys.i_mouse_drag_pce = NO_PCE;
    } else if mouse_new.i_x != mouse_old.i_x || mouse_new.i_y != mouse_old.i_y {
        sys.b_mouse_mvt = true;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_sys_defaults_match_upstream() {
        let sys = FilterSys::new();
        assert!(!sys.b_init);
        assert!(sys.b_shuffle_rqst);
        assert!(sys.b_change_param);
        assert_eq!(sys.i_mouse_drag_pce, NO_PCE);
        assert_eq!(sys.i_pointed_pce, NO_PCE as i16);
        assert_eq!(sys.i_selected, NO_PCE);
        assert_eq!(sys.i_magnet_accuracy, 3);
        assert_eq!(PIECE_TYPE_NBR, 168);
        assert_eq!(sys.s_new_param.i_rows, 4);
        assert_eq!(sys.s_new_param.i_cols, 4);
    }

    #[test]
    fn puzzle_callback_updates_params_and_clamps_bounds() {
        let mut sys = FilterSys::new();
        sys.b_change_param = false;

        puzzle_callback(&mut sys, "puzzle-rows", &VlcValue::Void, &VlcValue::Int(0))
            .expect("rows update succeeds");
        assert_eq!(sys.s_new_param.i_rows, 1);
        assert!(sys.b_change_param);

        puzzle_callback(
            &mut sys,
            "puzzle-preview",
            &VlcValue::Void,
            &VlcValue::Bool(true),
        )
        .expect("preview update succeeds");
        assert!(sys.s_new_param.b_preview);

        puzzle_callback(&mut sys, "puzzle-mode", &VlcValue::Void, &VlcValue::Int(2))
            .expect("mode update succeeds");
        assert_eq!(sys.s_new_param.i_mode, 2);

        let err = puzzle_callback(
            &mut sys,
            "puzzle-rows",
            &VlcValue::Void,
            &VlcValue::Bool(true),
        );
        assert_eq!(err, Err(VlcError::BadVar));

        let unknown = puzzle_callback(&mut sys, "other-var", &VlcValue::Void, &VlcValue::Int(1));
        assert_eq!(unknown, Err(VlcError::NoVar));
    }

    #[test]
    fn filter_initializes_state_and_detects_completion() {
        let mut sys = FilterSys::new();
        puzzle_callback(&mut sys, "puzzle-rows", &VlcValue::Void, &VlcValue::Int(2))
            .expect("rows update");
        puzzle_callback(&mut sys, "puzzle-cols", &VlcValue::Void, &VlcValue::Int(2))
            .expect("cols update");
        puzzle_callback(&mut sys, "puzzle-mode", &VlcValue::Void, &VlcValue::Int(2))
            .expect("swap mode");

        let pic = PuzzlePicture {
            chroma: VlcFourcc::from_bytes(*b"I420"),
            width: 320,
            height: 240,
            date: vlc_tick_from_ms(40),
            length: vlc_tick_from_ms(40),
            planes: vec![PuzzlePlaneBuf::default(); 3],
        };

        let out = filter(&mut sys, pic.clone()).expect("filter succeeds");
        assert_eq!(out, pic);
        assert!(sys.b_init);
        assert!(!sys.b_change_param);
        assert_eq!(sys.s_allocated.i_pieces_nbr, 4);
        assert_eq!(sys.pi_order, vec![0, 1, 2, 3]);
        assert!(sys.b_finished);
        assert_eq!(sys.i_done_count, 4);
    }

    #[test]
    fn puzzle_mouse_swaps_pieces_and_handles_shuffle_click() {
        let mut sys = FilterSys::new();
        sys.b_init = true;
        sys.b_change_param = false;
        sys.s_current_param.b_advanced = false;
        sys.s_current_param.i_border = 0;
        sys.s_current_param.b_near = false;
        sys.s_allocated.i_rows = 2;
        sys.s_allocated.i_cols = 2;
        sys.pi_order = vec![1, 0, 2, 3];

        let old_up = VlcMouse {
            i_x: 20,
            i_y: 20,
            i_pressed: 0,
            b_double_click: false,
        };
        let mut click_first = VlcMouse {
            i_x: 20,
            i_y: 20,
            i_pressed: MOUSE_BUTTON_LEFT,
            b_double_click: false,
        };
        puzzle_mouse(&mut sys, 200, 200, &mut click_first, &old_up).expect("select piece 0");
        assert_eq!(sys.i_selected, 0);

        let mut click_second = VlcMouse {
            i_x: 150,
            i_y: 20,
            i_pressed: MOUSE_BUTTON_LEFT,
            b_double_click: false,
        };
        puzzle_mouse(&mut sys, 200, 200, &mut click_second, &old_up).expect("swap with piece 1");
        assert_eq!(sys.pi_order, vec![0, 1, 2, 3]);
        assert!(sys.b_finished);

        sys.b_shuffle_rqst = false;
        let mut click_shuffle = VlcMouse {
            i_x: 10,
            i_y: 5,
            i_pressed: MOUSE_BUTTON_LEFT,
            b_double_click: false,
        };
        let res = puzzle_mouse(&mut sys, 200, 200, &mut click_shuffle, &old_up);
        assert!(res.is_err());
        assert!(sys.b_shuffle_rqst);
    }
}
