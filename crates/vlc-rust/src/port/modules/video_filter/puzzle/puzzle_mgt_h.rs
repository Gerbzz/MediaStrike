//! Puzzle game filter — game management definitions and contracts.
//!
//! Pure-Rust port of `videolan/vlc` `modules/video_filter/puzzle/puzzle_mgt.h`.
//!
//! Upstream provenance:
//! - Copyright (C) 2005-2009 VLC authors and VideoLAN
//! - Copyright (C) 2013 Vianney Boyer
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Sentinel value indicating no puzzle piece is assigned/selected (`NO_PCE`).
pub const NO_PCE: i32 = -1;

/// Mirror state constant representing an unmirrored piece (`+1`).
pub const MIRROR_NONE: i32 = 1;

/// Mirror state constant representing a mirrored piece (`-1`).
pub const MIRROR_FLIPPED: i32 = -1;

/// Rotation mode configured for the puzzle (`param_t::i_rotate`).
///
/// Matches upstream VLC documentation:
/// `0 = none`, `1 = 0/180`, `2 = 0/90/180/270`, `3 = 0/90/180/270 w/ mirror`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum PuzzleRotateMode {
    /// No piece rotation or mirroring (`0`).
    #[default]
    None = 0,
    /// Allow 0° and 180° rotations (`1`).
    HalfTurn = 1,
    /// Allow 0°, 90°, 180°, and 270° rotations (`2`).
    QuarterTurns = 2,
    /// Allow 0°, 90°, 180°, and 270° rotations with mirroring (`3`).
    QuarterTurnsWithMirror = 3,
}

impl PuzzleRotateMode {
    /// Converts a raw `i_rotate` byte into [`PuzzleRotateMode`].
    pub fn from_u8(value: u8) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::None),
            1 => Ok(Self::HalfTurn),
            2 => Ok(Self::QuarterTurns),
            3 => Ok(Self::QuarterTurnsWithMirror),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid puzzle rotate mode: {value}"
            ))),
        }
    }

    /// Returns the raw `u8` representation used by [`PuzzleParam::rotate`].
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

/// Discrete 90-degree rotation angle for a puzzle piece (`save_piece_t::i_actual_angle`).
///
/// Rotation center is the top-left corner (`0 = 0°`, `1 = 90°`, `2 = 180°`, `3 = 270°`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(i8)]
pub enum PieceAngle {
    #[default]
    Deg0 = 0,
    Deg90 = 1,
    Deg180 = 2,
    Deg270 = 3,
}

impl PieceAngle {
    /// Converts a raw `i_actual_angle` value into [`PieceAngle`].
    pub fn from_i8(value: i8) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Deg0),
            1 => Ok(Self::Deg90),
            2 => Ok(Self::Deg180),
            3 => Ok(Self::Deg270),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid puzzle piece angle: {value}"
            ))),
        }
    }

    /// Returns the raw `i8` angle index (`0..=3`).
    pub const fn as_i8(self) -> i8 {
        self as i8
    }
}

/// Piece mirror orientation (`save_piece_t::i_actual_mirror`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(i32)]
pub enum MirrorState {
    /// Without mirror (`+1`).
    #[default]
    Normal = MIRROR_NONE,
    /// With mirror (`-1`).
    Mirrored = MIRROR_FLIPPED,
}

impl MirrorState {
    /// Converts a raw `i_actual_mirror` integer (`+1` or `-1`) into [`MirrorState`].
    pub fn from_i32(value: i32) -> VlcResult<Self> {
        match value {
            MIRROR_NONE => Ok(Self::Normal),
            MIRROR_FLIPPED => Ok(Self::Mirrored),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid puzzle mirror state: {value}"
            ))),
        }
    }

    /// Returns the raw `i32` mirror factor (`+1` or `-1`).
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

/// Per-plane pixel layout and puzzle geometry (`puzzle_plane_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PuzzlePlane {
    pub preview_width: i32,
    pub preview_lines: i32,
    pub border_width: i32,
    pub border_lines: i32,
    pub pce_max_width: i32,
    pub pce_max_lines: i32,
    pub width: i32,
    pub lines: i32,
    pub pitch: i32,
    pub visible_pitch: i32,
    pub pixel_pitch: u8,
}

impl PuzzlePlane {
    /// Computes plane geometry from picture plane metrics and puzzle parameters.
    ///
    /// Mirrors the plane initialization logic in upstream `puzzle_bake`.
    pub fn from_plane_metrics(
        visible_lines: i32,
        pitch: i32,
        visible_pitch: i32,
        pixel_pitch: u8,
        param: &PuzzleParam,
    ) -> VlcResult<Self> {
        if pixel_pitch == 0 {
            return Err(VlcError::InvalidArg(
                "plane pixel_pitch must be non-zero".to_string(),
            ));
        }
        if param.rows <= 0 || param.cols <= 0 {
            return Err(VlcError::InvalidArg(format!(
                "puzzle rows and cols must be positive (got {}x{})",
                param.rows, param.cols
            )));
        }
        if visible_lines <= 0 || visible_pitch <= 0 {
            return Err(VlcError::InvalidArg(
                "plane visible_lines and visible_pitch must be positive".to_string(),
            ));
        }

        let width = visible_pitch / i32::from(pixel_pitch);
        let lines = visible_lines;
        let preview_width = width * param.preview_size / 100;
        let preview_lines = lines * param.preview_size / 100;
        let border_width = width * param.border / 2 / 100;
        let border_lines = lines * param.border / 2 / 100;
        let pce_max_width = ((width - 2 * border_width) + param.cols - 1) / param.cols;
        let pce_max_lines = ((lines - 2 * border_lines) + param.rows - 1) / param.rows;

        Ok(Self {
            preview_width,
            preview_lines,
            border_width,
            border_lines,
            pce_max_width,
            pce_max_lines,
            width,
            lines,
            pitch,
            visible_pitch,
            pixel_pitch,
        })
    }
}

/// Location and dimensions of a puzzle cell in a plane (`puzzle_array_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PuzzleArray {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub lines: i32,
}

impl PuzzleArray {
    /// Builds the `rows x cols` grid of original piece bounds for a given plane.
    ///
    /// Mirrors the grid partitioning performed in upstream `puzzle_bake`.
    pub fn build_plane_grid(
        plane: &PuzzlePlane,
        rows: i32,
        cols: i32,
    ) -> VlcResult<Vec<Vec<Self>>> {
        if rows <= 0 || cols <= 0 {
            return Err(VlcError::InvalidArg(format!(
                "grid rows and cols must be positive (got {rows}x{cols})"
            )));
        }

        let rows_u = rows as usize;
        let cols_u = cols as usize;
        let mut grid = vec![vec![Self::default(); cols_u]; rows_u];

        for r in 0..rows_u {
            let mut cur_x = plane.border_width;
            for c in 0..cols_u {
                let cur_y = if r == 0 {
                    plane.border_lines
                } else {
                    grid[r - 1][c].y + grid[r - 1][c].lines
                };
                let width = (plane.width - plane.border_width - cur_x) / (cols - c as i32);
                let lines = (plane.lines - plane.border_lines - cur_y) / (rows - r as i32);

                grid[r][c] = Self {
                    x: cur_x,
                    y: cur_y,
                    width,
                    lines,
                };
                cur_x += width;
            }
        }

        Ok(grid)
    }
}

/// Serialized state of a single puzzle piece (`save_piece_t`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SavePiece {
    pub original_row: i32,
    pub original_col: i32,
    pub top_shape: i32,
    pub btm_shape: i32,
    pub right_shape: i32,
    pub left_shape: i32,
    pub pos_x: f32,
    pub pos_y: f32,
    /// `0 = 0°`, `1 = 90°`, `2 = 180°`, `3 = 270°` (rotation center = top-left corner).
    pub actual_angle: i8,
    /// `+1 = without mirror`, `-1 = with mirror`.
    pub actual_mirror: i32,
}

impl SavePiece {
    /// Normalizes pixel coordinates on plane 0 into `[0.0, 1.0]` relative desk coordinates.
    pub fn normalize_pos(
        actual_x: i32,
        actual_y: i32,
        plane: &PuzzlePlane,
    ) -> VlcResult<(f32, f32)> {
        let usable_w = plane.width - 2 * plane.border_width;
        let usable_h = plane.lines - 2 * plane.border_lines;
        if usable_w <= 0 || usable_h <= 0 {
            return Err(VlcError::InvalidArg(
                "usable puzzle desk dimensions must be positive".to_string(),
            ));
        }

        let fx = (actual_x - plane.border_width) as f32 / usable_w as f32;
        let fy = (actual_y - plane.border_lines) as f32 / usable_h as f32;
        Ok((fx, fy))
    }

    /// Converts stored normalized coordinates back into pixel coordinates on plane 0.
    pub fn denormalize_pos(&self, plane: &PuzzlePlane) -> (i32, i32) {
        let usable_w = (plane.width - 2 * plane.border_width) as f32;
        let usable_h = (plane.lines - 2 * plane.border_lines) as f32;
        let x = plane.border_width + (usable_w * self.pos_x) as i32;
        let y = plane.border_lines + (usable_h * self.pos_y) as i32;
        (x, y)
    }

    /// Validates that `actual_angle` and `actual_mirror` hold legal values.
    pub fn validate(&self) -> VlcResult<()> {
        let _ = PieceAngle::from_i8(self.actual_angle)?;
        let _ = MirrorState::from_i32(self.actual_mirror)?;
        Ok(())
    }
}

/// Serialized puzzle game snapshot (`save_game_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SaveGame {
    pub rows: i32,
    pub cols: i32,
    pub rotate: u8,
    pub pieces: Vec<SavePiece>,
}

impl SaveGame {
    /// Creates a validated [`SaveGame`] snapshot.
    pub fn new(rows: i32, cols: i32, rotate: u8, pieces: Vec<SavePiece>) -> VlcResult<Self> {
        if rows <= 0 || cols <= 0 {
            return Err(VlcError::InvalidArg(format!(
                "save game rows and cols must be positive (got {rows}x{cols})"
            )));
        }
        let expected = (rows as usize)
            .checked_mul(cols as usize)
            .ok_or_else(|| VlcError::InvalidArg("puzzle dimensions overflow".to_string()))?;
        if pieces.len() != expected {
            return Err(VlcError::InvalidArg(format!(
                "expected {expected} pieces for {rows}x{cols} puzzle, got {}",
                pieces.len()
            )));
        }
        let _ = PuzzleRotateMode::from_u8(rotate)?;
        for piece in &pieces {
            piece.validate()?;
        }

        Ok(Self {
            rows,
            cols,
            rotate,
            pieces,
        })
    }

    /// Checks whether this snapshot can be loaded into the active puzzle parameters.
    ///
    /// Mirrors the compatibility guard in upstream `puzzle_load`.
    pub const fn is_compatible_with(
        &self,
        current_param: &PuzzleParam,
        allocated: &PuzzleParam,
    ) -> bool {
        current_param.cols == self.cols
            && allocated.rows == self.rows
            && allocated.rotate == self.rotate
    }
}

/// Puzzle filter runtime and game configuration parameters (`param_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PuzzleParam {
    pub rows: i32,
    pub cols: i32,
    pub pict_width: i32,
    pub pict_height: i32,
    pub desk_width: i32,
    pub desk_height: i32,
    pub piece_types: i32,
    pub pieces_nbr: u32,
    pub preview_size: i32,
    pub shape_size: i32,
    pub border: i32,
    pub planes: u8,
    /* game settings */
    pub preview: bool,
    pub blackslot: bool,
    pub near: bool,
    pub advanced: bool,
    pub mode: u8,
    /// `0 = none`, `1 = 0/180`, `2 = 0/90/180/270`, `3 = 0/90/180/270 w/ mirror`.
    pub rotate: u8,
    pub auto_shuffle_speed: i32,
    pub auto_solve_speed: i32,
}

/// Alias preserving upstream C struct naming (`param_t`).
pub type Param = PuzzleParam;

impl PuzzleParam {
    /// Returns the parsed [`PuzzleRotateMode`] for [`Self::rotate`].
    pub fn rotate_mode(&self) -> VlcResult<PuzzleRotateMode> {
        PuzzleRotateMode::from_u8(self.rotate)
    }
}

/// Checks whether a piece permutation is solvable (`puzzle_is_valid`).
///
/// When `blackslot` is `false`, any permutation is valid.
/// When `blackslot` is `true`, performs the sliding-puzzle inversion + blank-row
/// parity check matching upstream `puzzle_is_valid`.
pub fn puzzle_is_valid(cols: i32, blackslot: bool, pce_lst: &[i32]) -> bool {
    if !blackslot {
        return true;
    }
    if cols <= 0 || pce_lst.is_empty() {
        return false;
    }

    let count = pce_lst.len();
    let blank = (count as i32) - 1;
    let goal_blank_row = blank / cols;
    let mut d = 0i32;

    for i in 0..count {
        if pce_lst[i] == blank {
            // Vertical blank moves flip inversion parity by (cols - 1) mod 2 per row.
            if cols % 2 == 0 {
                d += goal_blank_row - (i as i32) / cols;
            }
            continue;
        }
        for j in (i + 1)..count {
            if pce_lst[j] == blank {
                continue;
            }
            if pce_lst[i] > pce_lst[j] {
                d += 1;
            }
        }
    }

    (d % 2) == 0
}

/// Returns `true` when every piece is in its solved slot (`puzzle_is_finished`).
pub fn puzzle_is_finished(pce_lst: &[i32]) -> bool {
    pce_lst
        .iter()
        .enumerate()
        .all(|(i, &piece)| piece == i as i32)
}

/// Generates a random piece permutation of length `pieces_nbr` (`puzzle_generate_rand_pce_list`).
///
/// Uses `next_rand` to place piece IDs `0..pieces_nbr` into unoccupied slots initialized
/// with [`NO_PCE`].
pub fn puzzle_generate_rand_pce_list<F>(
    pieces_nbr: usize,
    next_rand: &mut F,
) -> VlcResult<Vec<i32>>
where
    F: FnMut() -> u32,
{
    if pieces_nbr == 0 {
        return Ok(Vec::new());
    }

    let mut list = vec![NO_PCE; pieces_nbr];
    let mut placed = 0usize;
    let max_probes = pieces_nbr.saturating_mul(64).max(64);
    let mut probes = 0usize;

    while placed < pieces_nbr && probes < max_probes {
        let idx = (next_rand() as usize) % pieces_nbr;
        if list[idx] == NO_PCE {
            list[idx] = placed as i32;
            placed += 1;
        }
        probes += 1;
    }

    // Deterministic sweep fallback if the caller's RNG has high collision rate.
    if placed < pieces_nbr {
        for slot in &mut list {
            if *slot == NO_PCE {
                *slot = placed as i32;
                placed += 1;
            }
        }
    }

    Ok(list)
}

/// Generates a shuffled, valid, unfinished piece order and selected slot (`puzzle_shuffle`).
///
/// Returns `(order, selected)` where `selected` is the index of the blank piece
/// (`pieces_nbr - 1`) when `blackslot` is `true`, or [`NO_PCE`] otherwise.
pub fn puzzle_shuffle_list<F>(
    cols: i32,
    pieces_nbr: usize,
    blackslot: bool,
    next_rand: &mut F,
) -> VlcResult<(Vec<i32>, i32)>
where
    F: FnMut() -> u32,
{
    if cols <= 0 || pieces_nbr == 0 || pieces_nbr % (cols as usize) != 0 {
        return Err(VlcError::InvalidArg(format!(
            "invalid puzzle geometry: cols={cols}, pieces_nbr={pieces_nbr}"
        )));
    }
    if pieces_nbr == 1 {
        let selected = if blackslot { 0 } else { NO_PCE };
        return Ok((vec![0], selected));
    }
    if pieces_nbr == 2 && blackslot {
        return Err(VlcError::InvalidArg(
            "2-piece sliding puzzle with blackslot has no valid unfinished state".to_string(),
        ));
    }

    const MAX_ATTEMPTS: usize = 64;
    let mut order = Vec::new();
    let mut found = false;

    for _ in 0..MAX_ATTEMPTS {
        let candidate = puzzle_generate_rand_pce_list(pieces_nbr, next_rand)?;
        if !puzzle_is_finished(&candidate) && puzzle_is_valid(cols, blackslot, &candidate) {
            order = candidate;
            found = true;
            break;
        }
    }

    if !found {
        // Construct a guaranteed valid non-finished permutation preserving blank parity.
        order = (0..pieces_nbr as i32).collect();
        if !blackslot {
            order.swap(0, 1);
        } else {
            // 3-cycle on the first three non-blank tiles preserves inversion parity.
            order.swap(0, 1);
            order.swap(1, 2);
        }
    }

    let selected = if blackslot {
        let blank = (pieces_nbr as i32) - 1;
        order
            .iter()
            .position(|&p| p == blank)
            .map(|i| i as i32)
            .unwrap_or(NO_PCE)
    } else {
        NO_PCE
    };

    Ok((order, selected))
}

/// Trait contract mirroring the game management functions declared in `puzzle_mgt.h`.
pub trait PuzzleManagement {
    /// Picture buffer type used by the video filter implementation.
    type Picture;

    fn puzzle_bake(
        &mut self,
        pic_out: &mut Self::Picture,
        pic_in: &Self::Picture,
    ) -> VlcResult<()>;
    fn puzzle_free_ps_puzzle_array(&mut self);
    fn puzzle_bake_piece(&mut self) -> VlcResult<()>;
    fn puzzle_set_left_top_shapes(&mut self);
    fn puzzle_random_rotate(&mut self);
    fn puzzle_free_ps_pieces(&mut self);
    fn puzzle_allocate_ps_pieces(&mut self) -> VlcResult<()>;

    fn puzzle_is_valid(&self, pce_lst: &[i32]) -> bool;
    fn puzzle_shuffle(&mut self) -> VlcResult<()>;
    fn puzzle_generate_rand_pce_list(&mut self) -> VlcResult<Vec<i32>>;
    fn puzzle_is_finished(&self, pce_lst: &[i32]) -> bool;
    fn puzzle_piece_foreground(&mut self, piece: i32) -> VlcResult<()>;
    fn puzzle_count_pce_group(&mut self);
    fn puzzle_solve_pces_group(&mut self);
    fn puzzle_solve_pces_accuracy(&mut self);
    fn puzzle_sort_layers(&mut self) -> VlcResult<()>;

    fn puzzle_auto_solve(&mut self);
    fn puzzle_auto_shuffle(&mut self);

    fn puzzle_save(&self) -> VlcResult<SaveGame>;
    fn puzzle_load(&mut self, save_game: &SaveGame);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_lcg(seed: &mut u32) -> u32 {
        *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        *seed
    }

    #[test]
    fn test_puzzle_is_valid_and_finished() {
        assert_eq!(NO_PCE, -1);
        let solved = [0, 1, 2, 3];
        assert!(puzzle_is_finished(&solved));
        assert!(puzzle_is_valid(2, true, &solved));
        assert!(puzzle_is_valid(2, false, &solved));

        // 2x2 sliding puzzle: swapping two non-blank pieces makes parity odd (unsolvable).
        let unsolvable = [1, 0, 2, 3];
        assert!(!puzzle_is_finished(&unsolvable));
        assert!(!puzzle_is_valid(2, true, &unsolvable));
        assert!(puzzle_is_valid(2, false, &unsolvable));

        // 3-cycle of non-blank pieces on 2x2 preserves solvability parity.
        let solvable = [1, 2, 0, 3];
        assert!(!puzzle_is_finished(&solvable));
        assert!(puzzle_is_valid(2, true, &solvable));
    }

    #[test]
    fn test_plane_metrics_and_grid_partition() {
        let param = PuzzleParam {
            rows: 3,
            cols: 4,
            preview_size: 20,
            border: 10,
            ..PuzzleParam::default()
        };

        let plane = PuzzlePlane::from_plane_metrics(300, 400, 400, 1, &param).unwrap();
        assert_eq!(plane.width, 400);
        assert_eq!(plane.lines, 300);
        assert_eq!(plane.preview_width, 80);
        assert_eq!(plane.preview_lines, 60);
        assert_eq!(plane.border_width, 20);
        assert_eq!(plane.border_lines, 15);
        assert_eq!(plane.pce_max_width, 90);
        assert_eq!(plane.pce_max_lines, 90);

        let grid = PuzzleArray::build_plane_grid(&plane, param.rows, param.cols).unwrap();
        assert_eq!(grid.len(), 3);
        assert_eq!(grid[0].len(), 4);
        assert_eq!(grid[0][0].x, 20);
        assert_eq!(grid[0][0].y, 15);

        let total_w: i32 = grid[0].iter().map(|c| c.width).sum();
        let total_h: i32 = grid.iter().map(|r| r[0].lines).sum();
        assert_eq!(total_w, plane.width - 2 * plane.border_width);
        assert_eq!(total_h, plane.lines - 2 * plane.border_lines);
    }

    #[test]
    fn test_shuffle_list_produces_valid_unfinished_permutation() {
        let mut seed = 0x1234_5678u32;
        let (order, selected) =
            puzzle_shuffle_list(4, 16, true, &mut || test_lcg(&mut seed)).unwrap();

        assert_eq!(order.len(), 16);
        assert!(!puzzle_is_finished(&order));
        assert!(puzzle_is_valid(4, true, &order));
        assert!(selected >= 0 && (selected as usize) < 16);
        assert_eq!(order[selected as usize], 15);

        // Even with a constant-0 RNG, shuffle falls back cleanly without looping.
        let (fallback_order, fallback_sel) =
            puzzle_shuffle_list(3, 9, true, &mut || 0).unwrap();
        assert!(!puzzle_is_finished(&fallback_order));
        assert!(puzzle_is_valid(3, true, &fallback_order));
        assert_eq!(fallback_order[fallback_sel as usize], 8);
    }

    #[test]
    fn test_save_game_validation_and_coord_roundtrip() {
        let param = PuzzleParam {
            rows: 2,
            cols: 2,
            preview_size: 15,
            border: 10,
            rotate: PuzzleRotateMode::QuarterTurnsWithMirror.as_u8(),
            ..PuzzleParam::default()
        };
        let plane = PuzzlePlane::from_plane_metrics(200, 200, 200, 1, &param).unwrap();
        let (fx, fy) = SavePiece::normalize_pos(55, 100, &plane).unwrap();
        let piece = SavePiece {
            original_row: 0,
            original_col: 1,
            top_shape: 2,
            btm_shape: 4,
            right_shape: 6,
            left_shape: 0,
            pos_x: fx,
            pos_y: fy,
            actual_angle: PieceAngle::Deg90.as_i8(),
            actual_mirror: MirrorState::Mirrored.as_i32(),
        };

        let (rx, ry) = piece.denormalize_pos(&plane);
        assert!((rx - 55).abs() <= 1);
        assert!((ry - 100).abs() <= 1);

        let save = SaveGame::new(2, 2, param.rotate, vec![piece; 4]).unwrap();
        assert!(save.is_compatible_with(&param, &param));

        let mut incompatible = param;
        incompatible.cols = 3;
        assert!(!save.is_compatible_with(&incompatible, &param));
        assert!(PuzzleRotateMode::from_u8(99).is_err());
    }
}
