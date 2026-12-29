//! Pure-Rust port of `videolan/vlc` header `modules/video_filter/puzzle/puzzle_pce.h`.
//!
//! Puzzle game video filter — piece shapes, piece state, and piece operations contract.
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2013 Vianney Boyer (`modules/video_filter/puzzle/puzzle_pce.h`)
//! - Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GPL-2.0-or-later as distributed in VideoLAN / VLC.

use crate::prelude::*;

/// Number of distinct randomized Bézier edge profiles generated for puzzle pieces.
pub const SHAPES_QTY: usize = 20;

/// Total number of pre-baked piece edge shapes:
/// `4` borders (top/left/right/bottom) × `2` polarities (positive/negative) × `(1 border + SHAPES_QTY)`.
pub const PIECE_TYPE_NBR: usize = 4 * 2 * (1 + SHAPES_QTY);

/// Piece edge bitmask / identifier: top border (`puzzle_SHAPE_TOP`).
pub const puzzle_SHAPE_TOP: u8 = 1;
/// Piece edge bitmask / identifier: left border (`puzzle_SHAPE_LEFT`).
pub const puzzle_SHAPE_LEFT: u8 = 2;
/// Piece edge bitmask / identifier: right border (`puzzle_SHAPE_RIGHT`).
pub const puzzle_SHAPE_RIGHT: u8 = 4;
/// Piece edge bitmask / identifier: bottom border (`puzzle_SHAPE_BTM`).
pub const puzzle_SHAPE_BTM: u8 = 8;

/// Row section fill type (`row_section_t::i_type == 0`).
pub const ROW_SECTION_FILL: u8 = 0;
/// Row section offset/skip type (`row_section_t::i_type == 1`).
pub const ROW_SECTION_OFFSET: u8 = 1;

/// 2D floating-point Bézier control point (`point_t` from `puzzle_bezier.h`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct point_t {
    pub f_x: f32,
    pub f_y: f32,
}

impl point_t {
    /// Construct a new 2D point.
    pub const fn new(f_x: f32, f_y: f32) -> Self {
        Self { f_x, f_y }
    }
}

/// Typed representation of a puzzle piece edge border (`puzzle_SHAPE_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum PuzzleShapeBorder {
    Top = puzzle_SHAPE_TOP,
    Left = puzzle_SHAPE_LEFT,
    Right = puzzle_SHAPE_RIGHT,
    Bottom = puzzle_SHAPE_BTM,
}

impl PuzzleShapeBorder {
    /// Convert to the upstream `u8` constant value.
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

impl TryFrom<u8> for PuzzleShapeBorder {
    type Error = VlcError;

    fn try_from(value: u8) -> VlcResult<Self> {
        match value {
            puzzle_SHAPE_TOP => Ok(Self::Top),
            puzzle_SHAPE_LEFT => Ok(Self::Left),
            puzzle_SHAPE_RIGHT => Ok(Self::Right),
            puzzle_SHAPE_BTM => Ok(Self::Bottom),
            other => Err(VlcError::InvalidArg(format!(
                "invalid puzzle shape border: {other}"
            ))),
        }
    }
}

/// Typed representation of `row_section_t::i_type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum RowSectionType {
    /// Copy pixels from source piece (`0 = fill`).
    #[default]
    Fill = ROW_SECTION_FILL,
    /// Skip pixels horizontally (`1 = offset`).
    Offset = ROW_SECTION_OFFSET,
}

impl RowSectionType {
    /// Convert to the upstream `u8` discriminant.
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

impl TryFrom<u8> for RowSectionType {
    type Error = VlcError;

    fn try_from(value: u8) -> VlcResult<Self> {
        match value {
            ROW_SECTION_FILL => Ok(Self::Fill),
            ROW_SECTION_OFFSET => Ok(Self::Offset),
            other => Err(VlcError::InvalidArg(format!(
                "invalid row_section_t i_type: {other}"
            ))),
        }
    }
}

/// Typed 90-degree rotation angle (`piece_t::i_actual_angle`, `0..=3`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i8)]
pub enum PieceAngle {
    #[default]
    Deg0 = 0,
    Deg90 = 1,
    Deg180 = 2,
    Deg270 = 3,
}

impl PieceAngle {
    /// Normalize any signed quarter-turn count modulo 4 into `PieceAngle`.
    pub const fn from_quarter_turns(turns: i8) -> Self {
        match turns & 0x03 {
            0 => Self::Deg0,
            1 => Self::Deg90,
            2 => Self::Deg180,
            _ => Self::Deg270,
        }
    }

    /// Return the upstream `i8` encoding (`0 = 0°`, `1 = 90°`, `2 = 180°`, `3 = 270°`).
    pub const fn as_i8(self) -> i8 {
        self as i8
    }

    /// Compute `(i_step_x_x, i_step_x_y, i_step_y_y, i_step_y_x)` for the given mirror (`+1` or `-1`).
    pub const fn step_vectors(self, mirror: i32) -> (i32, i32, i32, i32) {
        match self {
            Self::Deg0 => (mirror, 0, 1, 0),
            Self::Deg90 => (0, -mirror, 0, 1),
            Self::Deg180 => (-mirror, 0, -1, 0),
            Self::Deg270 => (0, mirror, 0, -1),
        }
    }
}

impl TryFrom<i8> for PieceAngle {
    type Error = VlcError;

    fn try_from(value: i8) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Deg0),
            1 => Ok(Self::Deg90),
            2 => Ok(Self::Deg180),
            3 => Ok(Self::Deg270),
            other => Err(VlcError::InvalidArg(format!(
                "invalid piece angle (expected 0..=3): {other}"
            ))),
        }
    }
}

/// Horizontal run-length section inside a piece shape scanline (`row_section_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct row_section_t {
    /// `0 = fill ; 1 = offset`
    pub i_type: u8,
    pub i_width: i32,
}

impl row_section_t {
    /// Create a new row section.
    pub const fn new(section_type: RowSectionType, i_width: i32) -> Self {
        Self {
            i_type: section_type.as_u8(),
            i_width,
        }
    }

    /// Parse `i_type` as [`RowSectionType`].
    pub fn section_type(self) -> VlcResult<RowSectionType> {
        RowSectionType::try_from(self.i_type)
    }
}

/// Single scanline of run-length sections (`piece_shape_row_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct piece_shape_row_t {
    pub ps_row_section: Vec<row_section_t>,
}

impl piece_shape_row_t {
    /// Create a row from a vector of sections.
    pub fn new(ps_row_section: Vec<row_section_t>) -> Self {
        Self { ps_row_section }
    }

    /// Equivalent of upstream `i_section_nbr`.
    pub fn section_nbr(&self) -> i32 {
        self.ps_row_section.len() as i32
    }

    /// Sum of widths across all sections in this row.
    pub fn total_width(&self) -> i32 {
        self.ps_row_section.iter().map(|s| s.i_width).sum()
    }
}

/// Pre-baked scanline mask for one puzzle edge shape on one image plane (`piece_shape_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct piece_shape_t {
    pub i_first_row_offset: i32,
    pub ps_piece_shape_row: Vec<piece_shape_row_t>,
}

impl piece_shape_t {
    /// Create a piece shape from a first-row vertical offset and scanline rows.
    pub fn new(i_first_row_offset: i32, ps_piece_shape_row: Vec<piece_shape_row_t>) -> Self {
        Self {
            i_first_row_offset,
            ps_piece_shape_row,
        }
    }

    /// Equivalent of upstream `i_row_nbr`.
    pub fn row_nbr(&self) -> i32 {
        self.ps_piece_shape_row.len() as i32
    }
}

/// Per-plane coordinates and dimensions of a puzzle piece (`piece_in_plane_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct piece_in_plane_t {
    pub i_original_x: i32,
    pub i_original_y: i32,
    pub i_actual_x: i32,
    pub i_actual_y: i32,
    pub i_width: i32,
    pub i_lines: i32,
}

/// Full puzzle piece descriptor (`piece_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct piece_t {
    pub i_original_row: i32,
    pub i_original_col: i32,

    pub i_top_shape: i32,
    pub i_btm_shape: i32,
    pub i_right_shape: i32,
    pub i_left_shape: i32,

    pub ps_piece_in_plane: Vec<piece_in_plane_t>,

    pub b_finished: bool,
    pub b_overlap: bool,

    /// `0 = 0°`, `1 = 90°`, `2 = 180°`, `3 = 270°`; rotation center = top-left corner.
    pub i_actual_angle: i8,
    /// `+1 = without mirror` ; `-1 = with mirror`.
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

impl Default for piece_t {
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

impl piece_t {
    /// Recompute `i_step_*`, corner coordinates (`TL`/`TR`/`BL`/`BR`), bounding box, and center
    /// from plane 0 dimensions, `i_actual_angle`, and `i_actual_mirror`.
    pub fn recalculate_corners_from_plane0(&mut self) -> VlcResult<()> {
        let plane0 = self.ps_piece_in_plane.first().copied().ok_or_else(|| {
            VlcError::InvalidArg("piece_t has no plane 0 geometry".to_string())
        })?;

        let angle = PieceAngle::from_quarter_turns(self.i_actual_angle);
        self.i_actual_angle = angle.as_i8();
        let mirror = if self.i_actual_mirror < 0 { -1 } else { 1 };
        self.i_actual_mirror = mirror;

        let (sxx, sxy, syy, syx) = angle.step_vectors(mirror);
        self.i_step_x_x = sxx;
        self.i_step_x_y = sxy;
        self.i_step_y_y = syy;
        self.i_step_y_x = syx;

        let w = plane0.i_width - 1;
        let h = plane0.i_lines - 1;

        self.i_TLx = plane0.i_actual_x;
        self.i_TLy = plane0.i_actual_y;
        self.i_TRx = self.i_TLx + w * sxx;
        self.i_TRy = self.i_TLy + w * sxy;
        self.i_BRx = self.i_TLx + w * sxx + h * syx;
        self.i_BRy = self.i_TLy + w * sxy + h * syy;
        self.i_BLx = self.i_TLx + h * syx;
        self.i_BLy = self.i_TLy + h * syy;

        self.i_max_x = self.i_TLx.max(self.i_TRx).max(self.i_BLx.max(self.i_BRx));
        self.i_min_x = self.i_TLx.min(self.i_TRx).min(self.i_BLx.min(self.i_BRx));
        self.i_max_y = self.i_TLy.max(self.i_TRy).max(self.i_BLy.max(self.i_BRy));
        self.i_min_y = self.i_TLy.min(self.i_TRy).min(self.i_BLy.min(self.i_BRy));

        self.i_center_x = (self.i_max_x + self.i_min_x) / 2;
        self.i_center_y = (self.i_max_y + self.i_min_y) / 2;

        Ok(())
    }

    /// Return `true` if `(i_x, i_y)` lies within this piece's inclusive bounding box.
    pub const fn contains_point(&self, i_x: i32, i_y: i32) -> bool {
        self.i_min_x <= i_x
            && self.i_max_x >= i_x
            && self.i_min_y <= i_y
            && self.i_max_y >= i_y
    }
}

/// Safe Rust API contract corresponding to the C function prototypes declared in `puzzle_pce.h`.
pub trait PuzzlePieceApi {
    type Filter;
    type Picture;

    /// Allocate and pre-compute all piece shapes (`puzzle_bake_pieces_shapes`).
    fn puzzle_bake_pieces_shapes(&mut self, filter: &mut Self::Filter) -> VlcResult<()>;

    /// Free/release allocated piece shapes (`puzzle_free_ps_pieces_shapes`).
    fn puzzle_free_ps_pieces_shapes(&mut self, filter: &mut Self::Filter);

    /// Locate a piece containing `(i_x, i_y)` excluding `i_except` (`puzzle_find_piece`).
    fn puzzle_find_piece(
        &self,
        filter: &Self::Filter,
        i_x: i32,
        i_y: i32,
        i_except: Option<usize>,
    ) -> Option<usize>;

    /// Recompute corner coordinates and plane geometry for piece `i_piece` (`puzzle_calculate_corners`).
    fn puzzle_calculate_corners(&mut self, filter: &mut Self::Filter, i_piece: usize);

    /// Rotate/mirror piece `i_piece` around `(i_center_x, i_center_y)` (`puzzle_rotate_pce`).
    fn puzzle_rotate_pce(
        &mut self,
        filter: &mut Self::Filter,
        i_piece: usize,
        i_rotate_mirror: i8,
        i_center_x: i32,
        i_center_y: i32,
        b_avoid_mirror: bool,
    );

    /// Translate all pieces sharing the group ID of `i_piece` (`puzzle_move_group`).
    fn puzzle_move_group(
        &mut self,
        filter: &mut Self::Filter,
        i_piece: usize,
        i_dx: i32,
        i_dy: i32,
    );

    /// Draw an unrotated rectangular piece on `i_plane` (`puzzle_drw_basic_pce_in_plane`).
    fn puzzle_drw_basic_pce_in_plane(
        &self,
        filter: &Self::Filter,
        pic_in: &Self::Picture,
        pic_out: &mut Self::Picture,
        i_plane: u8,
        piece: &piece_t,
    );

    /// Draw a rotated/mirrored rectangular piece on `i_plane` (`puzzle_drw_adv_pce_in_plane`).
    fn puzzle_drw_adv_pce_in_plane(
        &self,
        filter: &Self::Filter,
        pic_in: &Self::Picture,
        pic_out: &mut Self::Picture,
        i_plane: u8,
        piece: &piece_t,
    );

    /// Draw a shaped puzzle piece on `i_plane` (`puzzle_drw_complex_pce_in_plane`).
    fn puzzle_drw_complex_pce_in_plane(
        &self,
        filter: &Self::Filter,
        pic_in: &Self::Picture,
        pic_out: &mut Self::Picture,
        i_plane: u8,
        piece: &piece_t,
        i_pce: u32,
    );

    /// Draw all puzzle pieces (`puzzle_draw_pieces`).
    fn puzzle_draw_pieces(
        &self,
        filter: &Self::Filter,
        pic_in: &Self::Picture,
        pic_out: &mut Self::Picture,
    );

    /// Compute diagonal border limit at scanline `i_y` (`puzzle_diagonal_limit`).
    fn puzzle_diagonal_limit(
        &self,
        filter: &Self::Filter,
        i_y: i32,
        b_left: bool,
        i_plane: u8,
    ) -> i32;

    /// Generate straight border sections (`puzzle_generate_sect_border`).
    fn puzzle_generate_sect_border(
        &self,
        filter: &Self::Filter,
        piece_shape: &mut piece_shape_t,
        i_plane: u8,
        i_border: u8,
    ) -> VlcResult<()>;

    /// Generate Bézier-curved border sections (`puzzle_generate_sect_bezier`).
    fn puzzle_generate_sect_bezier(
        &self,
        filter: &Self::Filter,
        piece_shape: &mut piece_shape_t,
        pts: &[point_t],
        i_plane: u8,
        i_border: u8,
    ) -> VlcResult<()>;

    /// Compute minimum `(x, y)` coordinates along scaled Bézier curve (`puzzle_get_min_bezier`).
    fn puzzle_get_min_bezier(
        &self,
        f_x_ratio: f32,
        f_y_ratio: f32,
        pts: &[point_t],
    ) -> (f32, f32);

    /// Generate scanline sections along a Bézier shape (`puzzle_generate_shape_lines`).
    #[allow(clippy::too_many_arguments)]
    fn puzzle_generate_shape_lines(
        &self,
        filter: &Self::Filter,
        piece_shape: &mut piece_shape_t,
        i_min_y: i32,
        i_nb_y: i32,
        f_x_ratio: f32,
        f_y_ratio: f32,
        pts: &[point_t],
        i_border: u8,
        i_plane: u8,
    ) -> VlcResult<()>;

    /// Detect curve intersections at row `i_y` (`puzzle_detect_curve`).
    #[allow(clippy::too_many_arguments)]
    fn puzzle_detect_curve(
        &self,
        filter: &Self::Filter,
        i_y: i32,
        f_x_ratio: f32,
        f_y_ratio: f32,
        pts: &[point_t],
        i_border: u8,
        i_plane: u8,
        sects: &mut i32,
    ) -> VlcResult<()>;

    /// Mirror a left edge shape into a right edge shape (`puzzle_generate_sectLeft2Right`).
    fn puzzle_generate_sectLeft2Right(
        &self,
        filter: &Self::Filter,
        piece_shape: &mut piece_shape_t,
        left_piece_shape: &piece_shape_t,
        i_plane: u8,
    ) -> VlcResult<()>;

    /// Mirror a top edge shape into a bottom edge shape (`puzzle_generate_sectTop2Btm`).
    fn puzzle_generate_sectTop2Btm(
        &self,
        filter: &Self::Filter,
        piece_shape: &mut piece_shape_t,
        top_piece_shape: &piece_shape_t,
        i_plane: u8,
    ) -> VlcResult<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_upstream_header() {
        assert_eq!(SHAPES_QTY, 20);
        assert_eq!(PIECE_TYPE_NBR, 168);
        assert_eq!(puzzle_SHAPE_TOP, 1);
        assert_eq!(puzzle_SHAPE_LEFT, 2);
        assert_eq!(puzzle_SHAPE_RIGHT, 4);
        assert_eq!(puzzle_SHAPE_BTM, 8);
        assert_eq!(
            puzzle_SHAPE_TOP | puzzle_SHAPE_LEFT | puzzle_SHAPE_RIGHT | puzzle_SHAPE_BTM,
            0x0F
        );
    }

    #[test]
    fn border_and_section_type_conversions() {
        assert_eq!(PuzzleShapeBorder::try_from(puzzle_SHAPE_TOP), Ok(PuzzleShapeBorder::Top));
        assert_eq!(PuzzleShapeBorder::try_from(puzzle_SHAPE_LEFT), Ok(PuzzleShapeBorder::Left));
        assert_eq!(PuzzleShapeBorder::try_from(puzzle_SHAPE_RIGHT), Ok(PuzzleShapeBorder::Right));
        assert_eq!(PuzzleShapeBorder::try_from(puzzle_SHAPE_BTM), Ok(PuzzleShapeBorder::Bottom));
        assert!(PuzzleShapeBorder::try_from(3).is_err());

        let fill = row_section_t::new(RowSectionType::Fill, 12);
        let offset = row_section_t::new(RowSectionType::Offset, 4);
        assert_eq!(fill.section_type(), Ok(RowSectionType::Fill));
        assert_eq!(offset.section_type(), Ok(RowSectionType::Offset));
        assert!(row_section_t { i_type: 9, i_width: 1 }.section_type().is_err());

        let row = piece_shape_row_t::new(vec![offset, fill]);
        assert_eq!(row.section_nbr(), 2);
        assert_eq!(row.total_width(), 16);

        let shape = piece_shape_t::new(-3, vec![row]);
        assert_eq!(shape.i_first_row_offset, -3);
        assert_eq!(shape.row_nbr(), 1);
    }

    #[test]
    fn piece_angle_steps_and_corner_calculation() {
        let mut piece = piece_t {
            ps_piece_in_plane: vec![piece_in_plane_t {
                i_original_x: 0,
                i_original_y: 0,
                i_actual_x: 100,
                i_actual_y: 50,
                i_width: 21,
                i_lines: 11,
            }],
            i_actual_angle: 0,
            i_actual_mirror: 1,
            ..Default::default()
        };

        piece.recalculate_corners_from_plane0().unwrap();
        assert_eq!((piece.i_TLx, piece.i_TLy), (100, 50));
        assert_eq!((piece.i_TRx, piece.i_TRy), (120, 50));
        assert_eq!((piece.i_BLx, piece.i_BLy), (100, 60));
        assert_eq!((piece.i_BRx, piece.i_BRy), (120, 60));
        assert_eq!((piece.i_min_x, piece.i_max_x), (100, 120));
        assert_eq!((piece.i_min_y, piece.i_max_y), (50, 60));
        assert_eq!((piece.i_center_x, piece.i_center_y), (110, 55));
        assert!(piece.contains_point(110, 55));
        assert!(!piece.contains_point(121, 55));

        // Rotate 90 degrees (angle = 1) with mirror = -1
        piece.i_actual_angle = 1;
        piece.i_actual_mirror = -1;
        piece.recalculate_corners_from_plane0().unwrap();
        assert_eq!(
            (piece.i_step_x_x, piece.i_step_x_y, piece.i_step_y_y, piece.i_step_y_x),
            (0, 1, 0, 1)
        );
        assert_eq!((piece.i_TRx, piece.i_TRy), (100, 70));
        assert_eq!((piece.i_BRx, piece.i_BRy), (110, 70));
        assert_eq!((piece.i_BLx, piece.i_BLy), (110, 50));
    }

    #[test]
    fn piece_angle_validation_and_missing_plane0_error() {
        assert_eq!(PieceAngle::from_quarter_turns(-1), PieceAngle::Deg270);
        assert_eq!(PieceAngle::from_quarter_turns(4), PieceAngle::Deg0);
        assert!(PieceAngle::try_from(4).is_err());

        let mut empty_piece = piece_t::default();
        assert!(empty_piece.recalculate_corners_from_plane0().is_err());
    }
}
