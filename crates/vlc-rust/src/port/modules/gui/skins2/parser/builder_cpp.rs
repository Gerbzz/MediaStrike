//! Pure-Rust port of VLC `modules/gui/skins2/parser/builder.cpp`
//! (with companion data/geometry definitions from `builder.hpp`, `builder_data.hpp`,
//! `position.hpp`/`position.cpp`, and `bezier.hpp`/`bezier.cpp`).
//!
//! Upstream provenance:
//! - VideoLAN VLC: `modules/gui/skins2/parser/builder.cpp`
//! - Copyright (C) 2003 the VideoLAN team (Cyril Deguet, Olivier Teulière)
//! - Licensed under the GNU General Public License v2.0 or later / LGPL-2.1-or-later
//!   matching the VideoLAN VLC upstream source.

#![allow(dead_code)]

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

#[allow(unused_imports)]
use crate::prelude::*;

/// Maximum number of subdivision steps when rasterizing a Bezier curve (`MAX_BEZIER_POINT`).
pub const MAX_BEZIER_POINT: usize = 1023;

/// Default font size used when loading fallback `FreeSans.ttf` for `"defaultfont"`.
pub const DEFAULT_FONT_SIZE: i32 = 12;

/// Diagnostic log level emitted by `Builder` during theme construction.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

/// Diagnostic entry recorded while building a skin theme.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BuilderLog {
    pub level: LogLevel,
    pub message: String,
}

impl BuilderLog {
    pub fn new(level: LogLevel, message: impl Into<String>) -> Self {
        Self {
            level,
            message: message.into(),
        }
    }
}

/// Distinct-coordinate filter for Bezier rasterization (`Bezier::Flag_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum BezierFlag {
    #[default]
    CoordsBoth,
    CoordsX,
    CoordsY,
}

/// Discretized Bezier curve (`Bezier` in `utils/bezier.hpp` / `utils/bezier.cpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct BezierCurve {
    pub ctrl_x: Vec<f32>,
    pub ctrl_y: Vec<f32>,
    factorials: Vec<f32>,
    pub left_vect: Vec<i32>,
    pub top_vect: Vec<i32>,
    pub perc_vect: Vec<f32>,
}

impl BezierCurve {
    /// Construct a discretized Bezier curve from control point abscissas and ordinates.
    pub fn new(abscissas: &[f32], ordinates: &[f32], flag: BezierFlag) -> Self {
        let nb_ctrl = abscissas.len().min(ordinates.len());
        let ctrl_x = abscissas[..nb_ctrl].to_vec();
        let ctrl_y = ordinates[..nb_ctrl].to_vec();

        if nb_ctrl == 0 {
            return Self {
                ctrl_x,
                ctrl_y,
                factorials: Vec::new(),
                left_vect: vec![0, 0],
                top_vect: vec![0, 0],
                perc_vect: vec![0.0, 1.0],
            };
        }

        let mut factorials = Vec::with_capacity(nb_ctrl);
        factorials.push(1.0_f32);
        for i in 1..nb_ctrl {
            factorials.push((i as f32) * factorials[i - 1]);
        }

        let mut left_vect = Vec::new();
        let mut top_vect = Vec::new();
        let mut perc_vect = Vec::new();

        let (mut old_x, mut old_y) = Self::compute_point_raw(&ctrl_x, &ctrl_y, &factorials, 0.0);
        left_vect.push(old_x);
        top_vect.push(old_y);
        perc_vect.push(0.0);

        for j in 1..=MAX_BEZIER_POINT {
            let percentage = (j as f32) / (MAX_BEZIER_POINT as f32);
            let (cx, cy) = Self::compute_point_raw(&ctrl_x, &ctrl_y, &factorials, percentage);
            let keep = match flag {
                BezierFlag::CoordsBoth => cx != old_x || cy != old_y,
                BezierFlag::CoordsX => cx != old_x,
                BezierFlag::CoordsY => cy != old_y,
            };
            if keep {
                perc_vect.push(percentage);
                left_vect.push(cx);
                top_vect.push(cy);
                old_x = cx;
                old_y = cy;
            }
        }

        if left_vect.len() == 1 {
            left_vect.push(left_vect[0]);
            top_vect.push(top_vect[0]);
            perc_vect.push(1.0);
        }

        if let Some(last) = perc_vect.last_mut() {
            *last = 1.0;
        }

        Self {
            ctrl_x,
            ctrl_y,
            factorials,
            left_vect,
            top_vect,
            perc_vect,
        }
    }

    fn compute_coeff(factorials: &[f32], i: usize, n: usize, t: f32) -> f32 {
        let binom = factorials[n] / factorials[i] / factorials[n - i];
        t.powi(i as i32) * (1.0 - t).powi((n - i) as i32) * binom
    }

    fn compute_point_raw(
        ctrl_x: &[f32],
        ctrl_y: &[f32],
        factorials: &[f32],
        t: f32,
    ) -> (i32, i32) {
        let n = ctrl_x.len().saturating_sub(1);
        let mut x_pos = 0.0_f32;
        let mut y_pos = 0.0_f32;
        for i in 0..ctrl_x.len() {
            let coeff = Self::compute_coeff(factorials, i, n, t);
            x_pos += ctrl_x[i] * coeff;
            y_pos += ctrl_y[i] * coeff;
        }
        (x_pos.round() as i32, y_pos.round() as i32)
    }

    /// Number of control points defining the curve.
    pub fn nb_ctrl_points(&self) -> usize {
        self.ctrl_x.len()
    }

    /// Number of rasterized curve points.
    pub fn nb_points(&self) -> usize {
        self.left_vect.len()
    }

    /// Maximum abscissa + 1 (matches `Bezier::getWidth`).
    pub fn width(&self) -> i32 {
        let mut width = 0;
        for &x in &self.left_vect {
            if x >= width {
                width = x + 1;
            }
        }
        width
    }

    /// Maximum ordinate + 1 (matches `Bezier::getHeight`).
    pub fn height(&self) -> i32 {
        let mut height = 0;
        for &y in &self.top_vect {
            if y >= height {
                height = y + 1;
            }
        }
        height
    }

    /// Return coordinates `(x, y)` at parameter `t` in `[0.0, 1.0]`.
    pub fn point_at(&self, t: f32) -> (i32, i32) {
        if self.perc_vect.is_empty() {
            return (0, 0);
        }
        let mut ref_point = 0;
        let mut min_diff = (self.perc_vect[0] - t).abs();
        while ref_point < self.perc_vect.len() {
            let diff = (self.perc_vect[ref_point] - t).abs();
            if diff > min_diff {
                break;
            }
            min_diff = diff;
            ref_point += 1;
        }
        let idx = ref_point.saturating_sub(1);
        (self.left_vect[idx], self.top_vect[idx])
    }

    /// Return percentage in `[0.0, 1.0]` of the curve point nearest to `(x, y)`.
    pub fn nearest_percent(&self, x: i32, y: i32) -> f32 {
        let idx = self.find_nearest_point(x, y);
        self.perc_vect[idx]
    }

    /// Distance from `(x, y)` to the nearest curve point, scaled by `(x_scale, y_scale)`.
    pub fn min_dist(&self, x: i32, y: i32, x_scale: f32, y_scale: f32) -> f32 {
        let idx = self.find_nearest_point(x, y);
        let dx = (x_scale as f64) * ((self.left_vect[idx] - x) as f64);
        let dy = (y_scale as f64) * ((self.top_vect[idx] - y) as f64);
        (dx * dx + dy * dy).sqrt() as f32
    }

    fn find_nearest_point(&self, x: i32, y: i32) -> usize {
        let mut ref_point = 0;
        let dx0 = (self.left_vect[0] - x) as i64;
        let dy0 = (self.top_vect[0] - y) as i64;
        let mut min_dist = dx0 * dx0 + dy0 * dy0;
        for i in 1..self.left_vect.len() {
            let dx = (self.left_vect[i] - x) as i64;
            let dy = (self.top_vect[i] - y) as i64;
            let dist = dx * dx + dy * dy;
            if dist < min_dist {
                min_dist = dist;
                ref_point = i;
            }
        }
        ref_point
    }
}

/// Rectangle descriptor (`SkinsRect` in `utils/position.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SkinsRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl SkinsRect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub const fn width(&self) -> i32 {
        self.right - self.left
    }

    pub const fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

/// Reference corner for relative positioning (`Position::Ref_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PositionRef {
    #[default]
    LeftTop,
    RightTop,
    LeftBottom,
    RightBottom,
}

impl PositionRef {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "lefttop" => Some(Self::LeftTop),
            "righttop" => Some(Self::RightTop),
            "leftbottom" => Some(Self::LeftBottom),
            "rightbottom" => Some(Self::RightBottom),
            _ => None,
        }
    }
}

/// Parent rectangle container (`GenericRect` hierarchy).
#[derive(Debug, Clone, PartialEq)]
pub enum GenericRect {
    SkinsRect(SkinsRect),
    Position(Box<Position>),
}

impl GenericRect {
    pub fn left(&self) -> i32 {
        match self {
            Self::SkinsRect(r) => r.left,
            Self::Position(p) => p.left(),
        }
    }

    pub fn top(&self) -> i32 {
        match self {
            Self::SkinsRect(r) => r.top,
            Self::Position(p) => p.top(),
        }
    }

    pub fn width(&self) -> i32 {
        match self {
            Self::SkinsRect(r) => r.width(),
            Self::Position(p) => p.width(),
        }
    }

    pub fn height(&self) -> i32 {
        match self {
            Self::SkinsRect(r) => r.height(),
            Self::Position(p) => p.height(),
        }
    }
}

/// Relative position of a rectangle inside a container box (`Position` in `utils/position.cpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct Position {
    pub m_left: i32,
    pub m_top: i32,
    pub m_right: i32,
    pub m_bottom: i32,
    pub parent: GenericRect,
    pub ref_left_top: PositionRef,
    pub ref_right_bottom: PositionRef,
    pub x_keep_ratio: bool,
    pub y_keep_ratio: bool,
    pub x_ratio: f64,
    pub y_ratio: f64,
}

impl Position {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        parent: GenericRect,
        ref_left_top: PositionRef,
        ref_right_bottom: PositionRef,
        x_keep_ratio: bool,
        y_keep_ratio: bool,
    ) -> Self {
        let x_ratio = if x_keep_ratio {
            let free_space = parent.width() - (right - left);
            if free_space != 0 {
                (left as f64) / (free_space as f64)
            } else {
                0.5
            }
        } else {
            0.0
        };

        let y_ratio = if y_keep_ratio {
            let free_space = parent.height() - (bottom - top);
            if free_space != 0 {
                (top as f64) / (free_space as f64)
            } else {
                0.5
            }
        } else {
            0.0
        };

        Self {
            m_left: left,
            m_top: top,
            m_right: right,
            m_bottom: bottom,
            parent,
            ref_left_top,
            ref_right_bottom,
            x_keep_ratio,
            y_keep_ratio,
            x_ratio,
            y_ratio,
        }
    }

    pub fn left(&self) -> i32 {
        if self.x_keep_ratio {
            let free_space = self.parent.width() - (self.m_right - self.m_left);
            self.parent.left() + ((self.x_ratio * (free_space as f64)) as i32)
        } else {
            match self.ref_left_top {
                PositionRef::LeftTop | PositionRef::LeftBottom => self.parent.left() + self.m_left,
                PositionRef::RightTop | PositionRef::RightBottom => {
                    self.parent.left() + self.parent.width() + self.m_left - 1
                }
            }
        }
    }

    pub fn top(&self) -> i32 {
        if self.y_keep_ratio {
            let free_space = self.parent.height() - (self.m_bottom - self.m_top);
            self.parent.top() + ((self.y_ratio * (free_space as f64)) as i32)
        } else {
            match self.ref_left_top {
                PositionRef::LeftTop | PositionRef::RightTop => self.parent.top() + self.m_top,
                PositionRef::RightBottom | PositionRef::LeftBottom => {
                    self.parent.top() + self.parent.height() + self.m_top - 1
                }
            }
        }
    }

    pub fn right(&self) -> i32 {
        if self.x_keep_ratio {
            self.left() + self.m_right - self.m_left
        } else {
            match self.ref_right_bottom {
                PositionRef::LeftTop | PositionRef::LeftBottom => {
                    self.parent.left() + self.m_right
                }
                PositionRef::RightTop | PositionRef::RightBottom => {
                    self.parent.left() + self.parent.width() + self.m_right - 1
                }
            }
        }
    }

    pub fn bottom(&self) -> i32 {
        if self.y_keep_ratio {
            self.top() + self.m_bottom - self.m_top
        } else {
            match self.ref_right_bottom {
                PositionRef::LeftTop | PositionRef::RightTop => self.parent.top() + self.m_bottom,
                PositionRef::LeftBottom | PositionRef::RightBottom => {
                    self.parent.top() + self.parent.height() + self.m_bottom - 1
                }
            }
        }
    }

    pub fn width(&self) -> i32 {
        self.right() - self.left() + 1
    }

    pub fn height(&self) -> i32 {
        self.bottom() - self.top() + 1
    }
}

/// Resize method for image controls (`CtrlImage::resize_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ImageResizeMethod {
    Mosaic,
    Scale,
    #[default]
    ScaleAndRatioPreserved,
}

/// Scrolling behavior for text controls (`CtrlText::Scrolling_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TextScrolling {
    #[default]
    Automatic,
    Manual,
    None,
}

impl TextScrolling {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "auto" => Some(Self::Automatic),
            "manual" => Some(Self::Manual),
            "none" => Some(Self::None),
            _ => None,
        }
    }
}

/// Horizontal alignment for text controls (`CtrlText::Align_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

impl TextAlign {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "left" => Some(Self::Left),
            "center" | "centre" => Some(Self::Center),
            "right" => Some(Self::Right),
            _ => None,
        }
    }
}

/// Resize direction for resize controls (`WindowManager::Direction_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ResizeDirection {
    ResizeE,
    ResizeSE,
    ResizeS,
    #[default]
    None,
}

/// Window type (`TopWindow` vs `FscWindow` when `id == "fullscreenController"`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WindowKind {
    TopWindow,
    FullscreenController,
}

/// XML-parsed builder data structures (`BuilderData` in `parser/builder_data.hpp`).
pub mod builder_data {
    #[derive(Debug, Clone, PartialEq)]
    pub struct Theme {
        pub tooltipfont: String,
        pub magnet: i32,
        pub alpha: u32,
        pub move_alpha: u32,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct Bitmap {
        pub id: String,
        pub file_name: String,
        pub alpha_color: u32,
        pub nb_frames: i32,
        pub fps: i32,
        pub nb_loops: i32,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct SubBitmap {
        pub id: String,
        pub parent: String,
        pub x: i32,
        pub y: i32,
        pub width: i32,
        pub height: i32,
        pub nb_frames: i32,
        pub fps: i32,
        pub nb_loops: i32,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct BitmapFont {
        pub id: String,
        pub file: String,
        pub font_type: String,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct Font {
        pub id: String,
        pub font_file: String,
        pub size: i32,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct PopupMenu {
        pub id: String,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct MenuItem {
        pub label: String,
        pub action: String,
        pub pos: i32,
        pub popup_id: String,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct MenuSeparator {
        pub pos: i32,
        pub popup_id: String,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct Window {
        pub id: String,
        pub x_pos: i32,
        pub y_pos: i32,
        pub position: String,
        pub x_offset: String,
        pub y_offset: String,
        pub x_margin: String,
        pub y_margin: String,
        pub visible: bool,
        pub drag_drop: bool,
        pub play_on_drop: bool,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct Layout {
        pub id: String,
        pub width: i32,
        pub height: i32,
        pub min_width: i32,
        pub max_width: i32,
        pub min_height: i32,
        pub max_height: i32,
        pub window_id: String,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct Anchor {
        pub x_pos: i32,
        pub y_pos: i32,
        pub left_top: String,
        pub range: i32,
        pub priority: i32,
        pub points: String,
        pub layout_id: String,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct Button {
        pub id: String,
        pub x_pos: i32,
        pub y_pos: i32,
        pub left_top: String,
        pub right_bottom: String,
        pub x_keep_ratio: bool,
        pub y_keep_ratio: bool,
        pub visible: String,
        pub up_id: String,
        pub down_id: String,
        pub over_id: String,
        pub action_id: String,
        pub tooltip: String,
        pub help: String,
        pub layer: i32,
        pub window_id: String,
        pub layout_id: String,
        pub panel_id: String,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct Checkbox {
        pub id: String,
        pub x_pos: i32,
        pub y_pos: i32,
        pub left_top: String,
        pub right_bottom: String,
        pub x_keep_ratio: bool,
        pub y_keep_ratio: bool,
        pub visible: String,
        pub up1_id: String,
        pub down1_id: String,
        pub over1_id: String,
        pub up2_id: String,
        pub down2_id: String,
        pub over2_id: String,
        pub state: String,
        pub action1: String,
        pub action2: String,
        pub tooltip1: String,
        pub tooltip2: String,
        pub help: String,
        pub layer: i32,
        pub window_id: String,
        pub layout_id: String,
        pub panel_id: String,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct Image {
        pub id: String,
        pub x_pos: i32,
        pub y_pos: i32,
        pub width: i32,
        pub height: i32,
        pub left_top: String,
        pub right_bottom: String,
        pub x_keep_ratio: bool,
        pub y_keep_ratio: bool,
        pub visible: String,
        pub bmp_id: String,
        pub action_id: String,
        pub action2_id: String,
        pub resize: String,
        pub help: String,
        pub art: bool,
        pub layer: i32,
        pub window_id: String,
        pub layout_id: String,
        pub panel_id: String,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct IniFile {
        pub id: String,
        pub file: String,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct Panel {
        pub id: String,
        pub x_pos: i32,
        pub y_pos: i32,
        pub left_top: String,
        pub right_bottom: String,
        pub x_keep_ratio: bool,
        pub y_keep_ratio: bool,
        pub width: i32,
        pub height: i32,
        pub layer: i32,
        pub window_id: String,
        pub layout_id: String,
        pub panel_id: String,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct Text {
        pub id: String,
        pub x_pos: i32,
        pub y_pos: i32,
        pub visible: String,
        pub font_id: String,
        pub text: String,
        pub width: i32,
        pub left_top: String,
        pub right_bottom: String,
        pub x_keep_ratio: bool,
        pub y_keep_ratio: bool,
        pub color: u32,
        pub scrolling: String,
        pub alignment: String,
        pub focus: String,
        pub help: String,
        pub layer: i32,
        pub window_id: String,
        pub layout_id: String,
        pub panel_id: String,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct RadialSlider {
        pub id: String,
        pub visible: String,
        pub x_pos: i32,
        pub y_pos: i32,
        pub left_top: String,
        pub right_bottom: String,
        pub x_keep_ratio: bool,
        pub y_keep_ratio: bool,
        pub sequence: String,
        pub nb_images: i32,
        pub min_angle: f32,
        pub max_angle: f32,
        pub value: String,
        pub tooltip: String,
        pub help: String,
        pub layer: i32,
        pub window_id: String,
        pub layout_id: String,
        pub panel_id: String,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct Slider {
        pub id: String,
        pub visible: String,
        pub x_pos: i32,
        pub y_pos: i32,
        pub width: i32,
        pub height: i32,
        pub left_top: String,
        pub right_bottom: String,
        pub x_keep_ratio: bool,
        pub y_keep_ratio: bool,
        pub up_id: String,
        pub down_id: String,
        pub over_id: String,
        pub points: String,
        pub thickness: i32,
        pub value: String,
        pub image_id: String,
        pub nb_horiz: i32,
        pub nb_vert: i32,
        pub pad_horiz: i32,
        pub pad_vert: i32,
        pub tooltip: String,
        pub help: String,
        pub layer: i32,
        pub window_id: String,
        pub layout_id: String,
        pub panel_id: String,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct List {
        pub id: String,
        pub x_pos: i32,
        pub y_pos: i32,
        pub visible: String,
        pub width: i32,
        pub height: i32,
        pub left_top: String,
        pub right_bottom: String,
        pub x_keep_ratio: bool,
        pub y_keep_ratio: bool,
        pub font_id: String,
        pub var: String,
        pub bg_image_id: String,
        pub fg_color: String,
        pub play_color: String,
        pub bg_color1: String,
        pub bg_color2: String,
        pub sel_color: String,
        pub help: String,
        pub layer: i32,
        pub window_id: String,
        pub layout_id: String,
        pub panel_id: String,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct Tree {
        pub id: String,
        pub x_pos: i32,
        pub y_pos: i32,
        pub visible: String,
        pub flat: String,
        pub width: i32,
        pub height: i32,
        pub left_top: String,
        pub right_bottom: String,
        pub x_keep_ratio: bool,
        pub y_keep_ratio: bool,
        pub font_id: String,
        pub var: String,
        pub bg_image_id: String,
        pub item_image_id: String,
        pub open_image_id: String,
        pub closed_image_id: String,
        pub fg_color: String,
        pub play_color: String,
        pub bg_color1: String,
        pub bg_color2: String,
        pub sel_color: String,
        pub help: String,
        pub layer: i32,
        pub window_id: String,
        pub layout_id: String,
        pub panel_id: String,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct Video {
        pub id: String,
        pub x_pos: i32,
        pub y_pos: i32,
        pub width: i32,
        pub height: i32,
        pub left_top: String,
        pub right_bottom: String,
        pub x_keep_ratio: bool,
        pub y_keep_ratio: bool,
        pub visible: String,
        pub auto_resize: bool,
        pub help: String,
        pub layer: i32,
        pub window_id: String,
        pub layout_id: String,
        pub panel_id: String,
    }

    /// Aggregate XML parser output consumed by `Builder::build`.
    #[derive(Debug, Clone, Default, PartialEq)]
    pub struct BuilderData {
        pub list_theme: Vec<Theme>,
        pub list_bitmap: Vec<Bitmap>,
        pub list_sub_bitmap: Vec<SubBitmap>,
        pub list_bitmap_font: Vec<BitmapFont>,
        pub list_font: Vec<Font>,
        pub list_popup_menu: Vec<PopupMenu>,
        pub list_menu_item: Vec<MenuItem>,
        pub list_menu_separator: Vec<MenuSeparator>,
        pub list_window: Vec<Window>,
        pub list_layout: Vec<Layout>,
        pub list_anchor: Vec<Anchor>,
        pub list_button: Vec<Button>,
        pub list_checkbox: Vec<Checkbox>,
        pub list_image: Vec<Image>,
        pub list_ini_file: Vec<IniFile>,
        pub list_panel: Vec<Panel>,
        pub list_text: Vec<Text>,
        pub list_radial_slider: Vec<RadialSlider>,
        pub list_slider: Vec<Slider>,
        pub list_list: Vec<List>,
        pub list_tree: Vec<Tree>,
        pub list_video: Vec<Video>,
    }
}

pub use builder_data::BuilderData;

/// Loaded bitmap metadata and sub-bitmap provenance.
#[derive(Debug, Clone, PartialEq)]
pub struct BitmapSpec {
    pub id: String,
    pub source_path: Option<String>,
    pub parent_id: Option<String>,
    pub sub_x: i32,
    pub sub_y: i32,
    pub width: i32,
    pub height: i32,
    pub alpha_color: u32,
    pub nb_frames: i32,
    pub fps: i32,
    pub nb_loops: i32,
}

/// Loaded font descriptor (`BitmapFont` or `FT2Font`).
#[derive(Debug, Clone, PartialEq)]
pub struct FontSpec {
    pub id: String,
    pub source_path: Option<String>,
    pub size: i32,
    pub bitmap_font_type: Option<String>,
}

/// Parsed command / action string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedAction {
    pub raw: String,
}

/// Popup menu entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PopupEntry {
    Item {
        label: String,
        action: ParsedAction,
        pos: i32,
    },
    Separator {
        pos: i32,
    },
}

/// Popup menu (`Popup`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PopupMenu {
    pub id: String,
    pub entries: Vec<PopupEntry>,
}

impl PopupMenu {
    pub fn add_item(&mut self, label: String, action: ParsedAction, pos: i32) {
        self.entries.push(PopupEntry::Item { label, action, pos });
    }

    pub fn add_separator(&mut self, pos: i32) {
        self.entries.push(PopupEntry::Separator { pos });
    }
}

/// Window manager state (`WindowManager`).
#[derive(Debug, Clone, PartialEq)]
pub struct WindowManager {
    pub magnet: i32,
    pub alpha: u32,
    pub move_alpha: u32,
    pub tooltip_font: Option<FontSpec>,
    pub window_layouts: Vec<(String, String)>,
}

impl Default for WindowManager {
    fn default() -> Self {
        Self {
            magnet: 15,
            alpha: 255,
            move_alpha: 255,
            tooltip_font: None,
            window_layouts: Vec::new(),
        }
    }
}

impl WindowManager {
    pub fn set_magnet_value(&mut self, value: i32) {
        self.magnet = value;
    }

    pub fn set_alpha_value(&mut self, value: u32) {
        self.alpha = value;
    }

    pub fn set_move_alpha_value(&mut self, value: u32) {
        self.move_alpha = value;
    }

    pub fn create_tooltip(&mut self, font: FontSpec) {
        self.tooltip_font = Some(font);
    }

    pub fn add_layout(&mut self, window_id: String, layout_id: String) {
        self.window_layouts.push((window_id, layout_id));
    }
}

/// Top-level skin window (`TopWindow` / `FscWindow`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopWindow {
    pub id: String,
    pub kind: WindowKind,
    pub x_pos: i32,
    pub y_pos: i32,
    pub drag_drop: bool,
    pub play_on_drop: bool,
    pub visible: bool,
}

/// Layout anchor (`Anchor`).
#[derive(Debug, Clone, PartialEq)]
pub struct Anchor {
    pub position: Position,
    pub range: i32,
    pub priority: i32,
    pub curve_index: usize,
    pub layout_id: String,
}

/// Control placement entry inside a `GenericLayout`.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutControlRef {
    pub control_id: String,
    pub position: Position,
    pub layer: i32,
}

/// Skin layout (`GenericLayout`).
#[derive(Debug, Clone, PartialEq)]
pub struct GenericLayout {
    pub id: String,
    pub window_id: String,
    pub width: i32,
    pub height: i32,
    pub min_width: i32,
    pub max_width: i32,
    pub min_height: i32,
    pub max_height: i32,
    pub rect: SkinsRect,
    pub anchors: Vec<Anchor>,
    pub controls: Vec<LayoutControlRef>,
}

impl GenericLayout {
    pub fn add_anchor(&mut self, anchor: Anchor) {
        self.anchors.push(anchor);
    }

    pub fn add_control(&mut self, control_id: String, position: Position, layer: i32) {
        self.controls.push(LayoutControlRef {
            control_id,
            position,
            layer,
        });
    }
}

/// Constructed skin control (`Ctrl*` variants).
#[derive(Debug, Clone, PartialEq)]
pub enum SkinControl {
    Button {
        id: String,
        up_id: String,
        over_id: String,
        down_id: String,
        command: ParsedAction,
        tooltip: String,
        help: String,
        visible_var: Option<String>,
    },
    Checkbox {
        id: String,
        up1_id: String,
        over1_id: String,
        down1_id: String,
        up2_id: String,
        over2_id: String,
        down2_id: String,
        command1: ParsedAction,
        command2: ParsedAction,
        tooltip1: String,
        tooltip2: String,
        state_var: String,
        help: String,
        visible_var: Option<String>,
    },
    Image {
        id: String,
        bmp_id: String,
        command: ParsedAction,
        resize_method: ImageResizeMethod,
        help: String,
        visible_var: Option<String>,
        art: bool,
    },
    Move {
        id: String,
        image_control_id: String,
        window_id: String,
        help: String,
        visible_var: Option<String>,
    },
    Resize {
        id: String,
        image_control_id: String,
        layout_id: String,
        help: String,
        visible_var: Option<String>,
        direction: ResizeDirection,
    },
    Text {
        id: String,
        var_index: usize,
        font_id: String,
        help: String,
        color: u32,
        visible_var: Option<String>,
        focus_var: Option<String>,
        scrolling: TextScrolling,
        alignment: TextAlign,
    },
    RadialSlider {
        id: String,
        sequence_bmp_id: String,
        nb_images: i32,
        value_var: String,
        min_angle: f32,
        max_angle: f32,
        help: String,
        visible_var: Option<String>,
    },
    SliderBg {
        id: String,
        curve_index: usize,
        value_var: String,
        thickness: i32,
        bg_image_id: Option<String>,
        nb_horiz: i32,
        nb_vert: i32,
        pad_horiz: i32,
        pad_vert: i32,
        visible_var: Option<String>,
        help: String,
        associated_cursor_id: Option<String>,
    },
    SliderCursor {
        id: String,
        up_id: String,
        over_id: String,
        down_id: String,
        curve_index: usize,
        value_var: String,
        visible_var: Option<String>,
        tooltip: String,
        help: String,
    },
    List {
        id: String,
        var_name: String,
        font_id: String,
        bg_bmp_id: Option<String>,
        fg_color: u32,
        play_color: u32,
        bg_color1: u32,
        bg_color2: u32,
        sel_color: u32,
        help: String,
        visible_var: Option<String>,
    },
    Tree {
        id: String,
        var_name: String,
        font_id: String,
        bg_bmp_id: Option<String>,
        item_bmp_id: Option<String>,
        open_bmp_id: Option<String>,
        closed_bmp_id: Option<String>,
        fg_color: u32,
        play_color: u32,
        bg_color1: u32,
        bg_color2: u32,
        sel_color: u32,
        help: String,
        visible_var: Option<String>,
        flat_var: Option<String>,
    },
    Video {
        id: String,
        layout_id: String,
        auto_resize: bool,
        help: String,
        visible_var: Option<String>,
    },
}

/// Constructed skin variable (`Variable` / `VarText`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkinTextVar {
    pub text: String,
}

/// Constructed skins2 `Theme` object populated by `Builder`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Theme {
    pub window_manager: WindowManager,
    pub bitmaps: BTreeMap<String, BitmapSpec>,
    pub fonts: BTreeMap<String, FontSpec>,
    pub popups: BTreeMap<String, PopupMenu>,
    pub windows: BTreeMap<String, TopWindow>,
    pub layouts: BTreeMap<String, GenericLayout>,
    pub positions: BTreeMap<String, Position>,
    pub controls: BTreeMap<String, SkinControl>,
    pub curves: Vec<BezierCurve>,
    pub vars: Vec<SkinTextVar>,
    pub ini_files: Vec<(String, String)>,
    pub logs: Vec<BuilderLog>,
}

impl Theme {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_bitmap_by_id(&self, id: &str) -> Option<&BitmapSpec> {
        self.bitmaps.get(id)
    }

    pub fn get_font_by_id(&self, id: &str) -> Option<&FontSpec> {
        self.fonts.get(id)
    }

    pub fn get_popup_by_id_mut(&mut self, id: &str) -> Option<&mut PopupMenu> {
        self.popups.get_mut(id)
    }

    pub fn get_window_by_id(&self, id: &str) -> Option<&TopWindow> {
        self.windows.get(id)
    }

    pub fn get_layout_by_id(&self, id: &str) -> Option<&GenericLayout> {
        self.layouts.get(id)
    }

    pub fn get_layout_by_id_mut(&mut self, id: &str) -> Option<&mut GenericLayout> {
        self.layouts.get_mut(id)
    }

    pub fn get_position_by_id(&self, id: &str) -> Option<&Position> {
        self.positions.get(id)
    }
}

/// Host environment callbacks required by `Builder` (filesystem, image/font loaders, interpreter).
pub trait SkinEnvironment {
    fn dir_separator(&self) -> &str;
    fn resource_paths(&self) -> &[String];
    fn file_exists(&self, path: &str) -> bool;
    fn load_bitmap(
        &self,
        id: &str,
        full_path: &str,
        alpha_color: u32,
        nb_frames: i32,
        fps: i32,
        nb_loops: i32,
    ) -> Option<BitmapSpec>;
    fn load_bitmap_font(&self, id: &str, bitmap: &BitmapSpec, font_type: &str) -> Option<FontSpec>;
    fn load_font(&self, id: &str, full_path: &str, size: i32) -> Option<FontSpec>;
    fn parse_ini_file(&mut self, id: &str, full_path: &str);
    fn parse_action(&self, action: &str, theme: &Theme) -> Option<ParsedAction>;
    fn get_var_bool(&self, expr: &str, theme: &Theme) -> Option<String>;
    fn get_var_percent(&self, expr: &str, theme: &Theme) -> Option<String>;
    fn get_var_list(&self, expr: &str, theme: &Theme) -> Option<String>;
    fn get_var_tree(&self, expr: &str, theme: &Theme) -> Option<String>;
    fn get_constant(&self, val: &str) -> String;
}

/// Default pure-Rust `SkinEnvironment` backed by in-memory registries and `std::path::Path`.
#[derive(Debug, Clone)]
pub struct DefaultSkinEnvironment {
    pub separator: String,
    pub res_paths: Vec<String>,
    pub virtual_files: HashMap<String, (i32, i32)>,
    pub virtual_fonts: HashMap<String, i32>,
    pub constants: HashMap<String, String>,
    pub bool_vars: HashMap<String, String>,
    pub percent_vars: HashMap<String, String>,
    pub list_vars: HashMap<String, String>,
    pub tree_vars: HashMap<String, String>,
    pub parsed_inis: Vec<(String, String)>,
    pub allow_real_fs: bool,
}

impl Default for DefaultSkinEnvironment {
    fn default() -> Self {
        Self {
            separator: std::path::MAIN_SEPARATOR.to_string(),
            res_paths: Vec::new(),
            virtual_files: HashMap::new(),
            virtual_fonts: HashMap::new(),
            constants: HashMap::new(),
            bool_vars: HashMap::new(),
            percent_vars: HashMap::new(),
            list_vars: HashMap::new(),
            tree_vars: HashMap::new(),
            parsed_inis: Vec::new(),
            allow_real_fs: true,
        }
    }
}

impl SkinEnvironment for DefaultSkinEnvironment {
    fn dir_separator(&self) -> &str {
        &self.separator
    }

    fn resource_paths(&self) -> &[String] {
        &self.res_paths
    }

    fn file_exists(&self, path: &str) -> bool {
        if self.virtual_files.contains_key(path) || self.virtual_fonts.contains_key(path) {
            return true;
        }
        self.allow_real_fs && Path::new(path).exists()
    }

    fn load_bitmap(
        &self,
        id: &str,
        full_path: &str,
        alpha_color: u32,
        nb_frames: i32,
        fps: i32,
        nb_loops: i32,
    ) -> Option<BitmapSpec> {
        let (width, height) = if let Some(&dims) = self.virtual_files.get(full_path) {
            dims
        } else if self.allow_real_fs && Path::new(full_path).exists() {
            (1, 1)
        } else {
            return None;
        };

        if width <= 0 || height <= 0 {
            return None;
        }

        Some(BitmapSpec {
            id: id.to_string(),
            source_path: Some(full_path.to_string()),
            parent_id: None,
            sub_x: 0,
            sub_y: 0,
            width,
            height,
            alpha_color,
            nb_frames: if nb_frames > 0 { nb_frames } else { 1 },
            fps,
            nb_loops,
        })
    }

    fn load_bitmap_font(&self, id: &str, bitmap: &BitmapSpec, font_type: &str) -> Option<FontSpec> {
        if bitmap.width <= 0 || bitmap.height <= 0 {
            return None;
        }
        Some(FontSpec {
            id: id.to_string(),
            source_path: bitmap.source_path.clone(),
            size: bitmap.height,
            bitmap_font_type: Some(font_type.to_string()),
        })
    }

    fn load_font(&self, id: &str, full_path: &str, size: i32) -> Option<FontSpec> {
        let exists = self.virtual_fonts.contains_key(full_path)
            || (self.allow_real_fs && Path::new(full_path).exists());
        if !exists {
            return None;
        }
        let resolved_size = self.virtual_fonts.get(full_path).copied().unwrap_or(size);
        Some(FontSpec {
            id: id.to_string(),
            source_path: Some(full_path.to_string()),
            size: resolved_size,
            bitmap_font_type: None,
        })
    }

    fn parse_ini_file(&mut self, id: &str, full_path: &str) {
        self.parsed_inis
            .push((id.to_string(), full_path.to_string()));
    }

    fn parse_action(&self, action: &str, _theme: &Theme) -> Option<ParsedAction> {
        if action.is_empty() {
            return None;
        }
        Some(ParsedAction {
            raw: action.to_string(),
        })
    }

    fn get_var_bool(&self, expr: &str, _theme: &Theme) -> Option<String> {
        if expr.is_empty() {
            return None;
        }
        if let Some(v) = self.bool_vars.get(expr) {
            return Some(v.clone());
        }
        if matches!(expr, "true" | "false") || expr.starts_with("vlc.") {
            Some(expr.to_string())
        } else {
            None
        }
    }

    fn get_var_percent(&self, expr: &str, _theme: &Theme) -> Option<String> {
        if expr.is_empty() {
            return None;
        }
        if let Some(v) = self.percent_vars.get(expr) {
            return Some(v.clone());
        }
        if expr == "time" || expr == "volume" || expr.starts_with("vlc.") {
            Some(expr.to_string())
        } else {
            None
        }
    }

    fn get_var_list(&self, expr: &str, _theme: &Theme) -> Option<String> {
        if expr.is_empty() {
            return None;
        }
        if let Some(v) = self.list_vars.get(expr) {
            return Some(v.clone());
        }
        if expr == "playlist" || expr.starts_with("vlc.") {
            Some(expr.to_string())
        } else {
            None
        }
    }

    fn get_var_tree(&self, expr: &str, _theme: &Theme) -> Option<String> {
        if expr.is_empty() {
            return None;
        }
        if let Some(v) = self.tree_vars.get(expr) {
            return Some(v.clone());
        }
        if expr == "playtree" || expr == "playlist" || expr.starts_with("vlc.") {
            Some(expr.to_string())
        } else {
            None
        }
    }

    fn get_constant(&self, val: &str) -> String {
        self.constants
            .get(val)
            .cloned()
            .unwrap_or_else(|| val.to_string())
    }
}

/// Convert a skin color string (`#RRGGBB`) into `0x00RRGGBB`, matching `SkinParser::convertColor`.
pub fn convert_color(transcolor: &str) -> u32 {
    let Some(rest) = transcolor.strip_prefix('#') else {
        return 0;
    };
    let bytes = rest.as_bytes();
    let parse_pair = |idx: usize| -> Option<(u32, usize)> {
        if idx >= bytes.len() {
            return None;
        }
        let mut val = 0_u32;
        let mut consumed = 0_usize;
        while consumed < 2 && idx + consumed < bytes.len() {
            let b = bytes[idx + consumed];
            let digit = match b {
                b'0'..=b'9' => (b - b'0') as u32,
                b'a'..=b'f' => (b - b'a' + 10) as u32,
                b'A'..=b'F' => (b - b'A' + 10) as u32,
                _ => break,
            };
            val = (val << 4) | digit;
            consumed += 1;
        }
        if consumed == 0 {
            None
        } else {
            Some((val, idx + consumed))
        }
    };

    let (r, next) = match parse_pair(0) {
        Some(v) => v,
        None => return 0,
    };
    let (g, next) = match parse_pair(next) {
        Some(v) => v,
        None => return r << 16,
    };
    let (b, _) = match parse_pair(next) {
        Some(v) => v,
        None => return (r << 16) | (g << 8),
    };
    (r << 16) | (g << 8) | b
}

/// Skin theme builder (`Builder` in `modules/gui/skins2/parser/builder.cpp`).
pub struct Builder<'a, E: SkinEnvironment> {
    data: &'a BuilderData,
    path: String,
    env: &'a mut E,
    theme: Theme,
}

impl<'a, E: SkinEnvironment> Builder<'a, E> {
    /// Create a new `Builder` for `data` located under `path`.
    pub fn new(data: &'a BuilderData, path: impl Into<String>, env: &'a mut E) -> Self {
        Self {
            data,
            path: path.into(),
            env,
            theme: Theme::new(),
        }
    }

    /// Build a `Theme` object in the exact upstream object-creation order.
    pub fn build(mut self) -> Theme {
        self.theme = Theme::new();
        let data = self.data;

        for item in &data.list_theme {
            self.add_theme(item);
        }
        for item in &data.list_ini_file {
            self.add_ini_file(item);
        }
        for item in &data.list_bitmap {
            self.add_bitmap(item);
        }
        for item in &data.list_sub_bitmap {
            self.add_sub_bitmap(item);
        }
        for item in &data.list_bitmap_font {
            self.add_bitmap_font(item);
        }
        for item in &data.list_font {
            self.add_font(item);
        }
        for item in &data.list_window {
            self.add_window(item);
        }
        // PopupMenus are created after the windows, so platform factories can
        // attach valid window handles to OSPopup objects.
        for item in &data.list_popup_menu {
            self.add_popup_menu(item);
        }
        for item in &data.list_layout {
            self.add_layout(item);
        }
        for item in &data.list_panel {
            self.add_panel(item);
        }
        for item in &data.list_anchor {
            self.add_anchor(item);
        }
        for item in &data.list_button {
            self.add_button(item);
        }
        for item in &data.list_checkbox {
            self.add_checkbox(item);
        }
        for item in &data.list_image {
            self.add_image(item);
        }
        for item in &data.list_text {
            self.add_text(item);
        }
        for item in &data.list_radial_slider {
            self.add_radial_slider(item);
        }
        for item in &data.list_slider {
            self.add_slider(item);
        }
        for item in &data.list_list {
            self.add_list(item);
        }
        for item in &data.list_tree {
            self.add_tree(item);
        }
        for item in &data.list_video {
            self.add_video(item);
        }
        // MenuItems must be created after all the rest, so that the IDs of the
        // other elements exist and can be parsed in the actions.
        for item in &data.list_menu_item {
            self.add_menu_item(item);
        }
        for item in &data.list_menu_separator {
            self.add_menu_separator(item);
        }

        self.theme
    }

    /// Build a `Theme`, returning `VlcResult<Theme>` (always `Ok` unless fatal).
    pub fn try_build(self) -> VlcResult<Theme> {
        Ok(self.build())
    }

    /// Parse an action tag and return a command (`Builder::parseAction`).
    pub fn parse_action(&self, action: &str) -> Option<ParsedAction> {
        self.env.parse_action(action, &self.theme)
    }

    fn log(&mut self, level: LogLevel, message: impl Into<String>) {
        self.theme.logs.push(BuilderLog::new(level, message));
    }

    /// Equivalent to `GET_BMP( pBmp, id, abort )`.
    fn get_bitmap(
        &mut self,
        id: &str,
        required: bool,
        owner_id: &str,
    ) -> Result<Option<BitmapSpec>, ()> {
        if id != "none" {
            match self.theme.get_bitmap_by_id(id).cloned() {
                Some(bmp) => Ok(Some(bmp)),
                None => {
                    self.log(LogLevel::Error, format!("unknown bitmap id: {id}"));
                    Err(())
                }
            }
        } else if required {
            self.log(
                LogLevel::Error,
                format!("bitmap required for id: {owner_id}"),
            );
            Err(())
        } else {
            Ok(None)
        }
    }

    /// Equivalent to `CHECK_BMP( pBmp, pBmpRef, id )`.
    fn check_bitmap_sizes(&mut self, bmp: &BitmapSpec, bmp_ref: &BitmapSpec, id: &str) {
        if bmp.id == bmp_ref.id {
            return;
        }
        let frames_ref = bmp_ref.nb_frames.max(1);
        let frames = bmp.nb_frames.max(1);
        let w_ref = bmp_ref.width;
        let h_ref = bmp_ref.height / frames_ref;
        let w = bmp.width;
        let h = bmp.height / frames;
        if w != w_ref || h != h_ref {
            self.log(
                LogLevel::Error,
                format!("pls, check bitmap sizes for id: {id}"),
            );
        }
    }

    /// Equivalent to `CHECK_RESIZE_POLICY( lefttop, rightbottom, xkeepratio, ykeepratio, id )`.
    fn check_resize_policy(
        &mut self,
        left_top: &str,
        right_bottom: &mut String,
        x_keep_ratio: bool,
        y_keep_ratio: bool,
        id: &str,
    ) {
        if (!x_keep_ratio && left_top != right_bottom.as_str())
            || (!y_keep_ratio && left_top != right_bottom.as_str())
        {
            self.log(
                LogLevel::Error,
                format!("pls, check resize policy for id: {id}"),
            );
            *right_bottom = left_top.to_string();
        }
    }

    /// Equivalent to `GET_BOX( pRect, id, pLayout )`.
    fn resolve_box(&mut self, panel_id: &str, layout_id: &str) -> Result<GenericRect, ()> {
        if panel_id == "none" {
            let layout = self
                .theme
                .get_layout_by_id(layout_id)
                .ok_or(())?;
            Ok(GenericRect::SkinsRect(layout.rect))
        } else {
            match self.theme.get_position_by_id(panel_id).cloned() {
                Some(pos) => Ok(GenericRect::Position(Box::new(pos))),
                None => {
                    self.log(
                        LogLevel::Error,
                        format!("parent panel could not be found: {panel_id}"),
                    );
                    Err(())
                }
            }
        }
    }

    fn add_theme(&mut self, data: &builder_data::Theme) {
        self.theme.window_manager.set_magnet_value(data.magnet);
        self.theme.window_manager.set_alpha_value(data.alpha);
        self.theme
            .window_manager
            .set_move_alpha_value(data.move_alpha);
        if let Some(font) = self.get_font(&data.tooltipfont) {
            self.theme.window_manager.create_tooltip(font);
        } else {
            self.log(
                LogLevel::Warn,
                format!("invalid tooltip font: {}", data.tooltipfont),
            );
        }
    }

    fn add_ini_file(&mut self, data: &builder_data::IniFile) {
        let Some(full_path) = self.get_file_path(&data.file) else {
            return;
        };
        self.env.parse_ini_file(&data.id, &full_path);
        self.theme.ini_files.push((data.id.clone(), full_path));
    }

    fn add_bitmap(&mut self, data: &builder_data::Bitmap) {
        let Some(full_path) = self.get_file_path(&data.file_name) else {
            return;
        };
        if let Some(bmp) = self.env.load_bitmap(
            &data.id,
            &full_path,
            data.alpha_color,
            data.nb_frames,
            data.fps,
            data.nb_loops,
        ) {
            self.theme.bitmaps.insert(data.id.clone(), bmp);
        }
    }

    fn add_sub_bitmap(&mut self, data: &builder_data::SubBitmap) {
        if self.theme.bitmaps.contains_key(&data.id) {
            self.log(
                LogLevel::Debug,
                format!("bitmap {} already exists", data.id),
            );
            return;
        }

        let parent = match self.get_bitmap(&data.parent, true, &data.id) {
            Ok(Some(b)) => b,
            _ => return,
        };

        let valid_bounds = data.x >= 0
            && data.y >= 0
            && data.width > 0
            && data.height > 0
            && data.x.saturating_add(data.width) <= parent.width
            && data.y.saturating_add(data.height) <= parent.height;

        if !valid_bounds {
            self.log(
                LogLevel::Warn,
                format!("sub-bitmap {} ignored", data.id),
            );
            return;
        }

        let sub = BitmapSpec {
            id: data.id.clone(),
            source_path: parent.source_path.clone(),
            parent_id: Some(parent.id),
            sub_x: data.x,
            sub_y: data.y,
            width: data.width,
            height: data.height,
            alpha_color: parent.alpha_color,
            nb_frames: if data.nb_frames > 0 {
                data.nb_frames
            } else {
                1
            },
            fps: data.fps,
            nb_loops: data.nb_loops,
        };
        self.theme.bitmaps.insert(data.id.clone(), sub);
    }

    fn add_bitmap_font(&mut self, data: &builder_data::BitmapFont) {
        if self.theme.fonts.contains_key(&data.id) {
            self.log(LogLevel::Debug, format!("font {} already exists", data.id));
            return;
        }

        let Some(full_path) = self.get_file_path(&data.file) else {
            return;
        };

        let Some(bmp) = self.env.load_bitmap(&data.id, &full_path, 0, 1, 0, 0) else {
            return;
        };

        self.theme.bitmaps.insert(data.id.clone(), bmp.clone());

        if let Some(font) = self.env.load_bitmap_font(&data.id, &bmp, &data.font_type) {
            self.theme.fonts.insert(data.id.clone(), font);
        }
    }

    fn add_font(&mut self, data: &builder_data::Font) {
        if let Some(full_path) = self.get_file_path(&data.font_file) {
            if let Some(font) = self.env.load_font(&data.id, &full_path, data.size) {
                self.theme.fonts.insert(data.id.clone(), font);
                return;
            }
        }

        let sep = self.env.dir_separator().to_string();
        let res_paths: Vec<String> = self.env.resource_paths().to_vec();
        for res in res_paths {
            let path = format!("{res}{sep}fonts{sep}{}", data.font_file);
            if let Some(font) = self.env.load_font(&data.id, &path, data.size) {
                self.theme.fonts.insert(data.id.clone(), font);
                return;
            }
        }
    }

    fn add_popup_menu(&mut self, data: &builder_data::PopupMenu) {
        self.theme.popups.insert(
            data.id.clone(),
            PopupMenu {
                id: data.id.clone(),
                entries: Vec::new(),
            },
        );
    }

    fn add_menu_item(&mut self, data: &builder_data::MenuItem) {
        if !self.theme.popups.contains_key(&data.popup_id) {
            self.log(
                LogLevel::Error,
                format!("unknown popup id: {}", data.popup_id),
            );
            return;
        }
        let Some(command) = self.parse_action(&data.action) else {
            self.log(
                LogLevel::Error,
                format!("invalid action: {}", data.action),
            );
            return;
        };
        if let Some(popup) = self.theme.get_popup_by_id_mut(&data.popup_id) {
            popup.add_item(data.label.clone(), command, data.pos);
        }
    }

    fn add_menu_separator(&mut self, data: &builder_data::MenuSeparator) {
        if let Some(popup) = self.theme.get_popup_by_id_mut(&data.popup_id) {
            popup.add_separator(data.pos);
        } else {
            self.log(
                LogLevel::Error,
                format!("unknown popup id: {}", data.popup_id),
            );
        }
    }

    fn add_window(&mut self, data: &builder_data::Window) {
        let kind = if data.id == "fullscreenController" {
            WindowKind::FullscreenController
        } else {
            WindowKind::TopWindow
        };
        let win = TopWindow {
            id: data.id.clone(),
            kind,
            x_pos: data.x_pos,
            y_pos: data.y_pos,
            drag_drop: data.drag_drop,
            play_on_drop: data.play_on_drop,
            visible: data.visible,
        };
        self.theme.windows.insert(data.id.clone(), win);
    }

    fn add_layout(&mut self, data: &builder_data::Layout) {
        if !self.theme.windows.contains_key(&data.window_id) {
            self.log(
                LogLevel::Error,
                format!("unknown window id: {}", data.window_id),
            );
            return;
        }

        let min_width = if data.min_width != -1 {
            data.min_width
        } else {
            data.width
        };
        let max_width = if data.max_width != -1 {
            data.max_width
        } else {
            data.width
        };
        let min_height = if data.min_height != -1 {
            data.min_height
        } else {
            data.height
        };
        let max_height = if data.max_height != -1 {
            data.max_height
        } else {
            data.height
        };

        let layout = GenericLayout {
            id: data.id.clone(),
            window_id: data.window_id.clone(),
            width: data.width,
            height: data.height,
            min_width,
            max_width,
            min_height,
            max_height,
            rect: SkinsRect::new(0, 0, data.width, data.height),
            anchors: Vec::new(),
            controls: Vec::new(),
        };
        self.theme.layouts.insert(data.id.clone(), layout);
        self.theme
            .window_manager
            .add_layout(data.window_id.clone(), data.id.clone());
    }

    fn add_anchor(&mut self, data: &builder_data::Anchor) {
        let layout_rect = match self.theme.get_layout_by_id(&data.layout_id) {
            Some(l) => GenericRect::SkinsRect(l.rect),
            None => {
                self.log(
                    LogLevel::Error,
                    format!("unknown layout id: {}", data.layout_id),
                );
                return;
            }
        };

        let Some(curve) = self.get_points(&data.points) else {
            self.log(
                LogLevel::Error,
                format!("invalid format in tag points=\"{}\"", data.points),
            );
            return;
        };
        let curve_width = curve.width();
        let curve_height = curve.height();
        let curve_index = self.theme.curves.len();
        self.theme.curves.push(curve);

        let pos = Self::make_position(
            &data.left_top,
            &data.left_top,
            data.x_pos,
            data.y_pos,
            curve_width,
            curve_height,
            layout_rect,
            false,
            false,
        );

        let anchor = Anchor {
            position: pos,
            range: data.range,
            priority: data.priority,
            curve_index,
            layout_id: data.layout_id.clone(),
        };
        if let Some(layout) = self.theme.get_layout_by_id_mut(&data.layout_id) {
            layout.add_anchor(anchor);
        }
    }

    fn add_button(&mut self, data: &builder_data::Button) {
        let bmp_up = match self.get_bitmap(&data.up_id, true, &data.id) {
            Ok(Some(b)) => b,
            _ => return,
        };
        let bmp_down = match self.get_bitmap(&data.down_id, false, &data.id) {
            Ok(Some(b)) => b,
            Ok(None) => bmp_up.clone(),
            Err(()) => return,
        };
        let bmp_over = match self.get_bitmap(&data.over_id, false, &data.id) {
            Ok(Some(b)) => b,
            Ok(None) => bmp_up.clone(),
            Err(()) => return,
        };

        if !self.theme.layouts.contains_key(&data.layout_id) {
            self.log(
                LogLevel::Error,
                format!("unknown layout id: {}", data.layout_id),
            );
            return;
        }

        let Some(command) = self.parse_action(&data.action_id) else {
            self.log(
                LogLevel::Error,
                format!("invalid action: {}", data.action_id),
            );
            return;
        };

        let visible_var = self.env.get_var_bool(&data.visible, &self.theme);

        let button = SkinControl::Button {
            id: data.id.clone(),
            up_id: bmp_up.id.clone(),
            over_id: bmp_over.id.clone(),
            down_id: bmp_down.id.clone(),
            command,
            tooltip: data.tooltip.clone(),
            help: data.help.clone(),
            visible_var,
        };
        self.theme.controls.insert(data.id.clone(), button);

        let width = bmp_up.width;
        let height = bmp_up.height / bmp_up.nb_frames.max(1);
        let x_keep_ratio = data.x_keep_ratio;
        let y_keep_ratio = data.y_keep_ratio;
        let left_top = data.left_top.clone();
        let mut right_bottom = data.right_bottom.clone();

        self.check_bitmap_sizes(&bmp_down, &bmp_up, &data.id);
        self.check_bitmap_sizes(&bmp_over, &bmp_up, &data.id);
        self.check_resize_policy(
            &left_top,
            &mut right_bottom,
            x_keep_ratio,
            y_keep_ratio,
            &data.id,
        );

        let Ok(parent_rect) = self.resolve_box(&data.panel_id, &data.layout_id) else {
            return;
        };
        let pos = Self::make_position(
            &left_top,
            &right_bottom,
            data.x_pos,
            data.y_pos,
            width,
            height,
            parent_rect,
            x_keep_ratio,
            y_keep_ratio,
        );

        if let Some(layout) = self.theme.get_layout_by_id_mut(&data.layout_id) {
            layout.add_control(data.id.clone(), pos, data.layer);
        }
    }

    fn add_checkbox(&mut self, data: &builder_data::Checkbox) {
        let bmp_up1 = match self.get_bitmap(&data.up1_id, true, &data.id) {
            Ok(Some(b)) => b,
            _ => return,
        };
        let bmp_down1 = match self.get_bitmap(&data.down1_id, false, &data.id) {
            Ok(Some(b)) => b,
            Ok(None) => bmp_up1.clone(),
            Err(()) => return,
        };
        let bmp_over1 = match self.get_bitmap(&data.over1_id, false, &data.id) {
            Ok(Some(b)) => b,
            Ok(None) => bmp_up1.clone(),
            Err(()) => return,
        };

        let bmp_up2 = match self.get_bitmap(&data.up2_id, true, &data.id) {
            Ok(Some(b)) => b,
            _ => return,
        };
        let bmp_down2 = match self.get_bitmap(&data.down2_id, false, &data.id) {
            Ok(Some(b)) => b,
            Ok(None) => bmp_up2.clone(),
            Err(()) => return,
        };
        let bmp_over2 = match self.get_bitmap(&data.over2_id, false, &data.id) {
            Ok(Some(b)) => b,
            Ok(None) => bmp_up2.clone(),
            Err(()) => return,
        };

        if !self.theme.layouts.contains_key(&data.layout_id) {
            self.log(
                LogLevel::Error,
                format!("unknown layout id: {}", data.layout_id),
            );
            return;
        }

        let Some(command1) = self.parse_action(&data.action1) else {
            self.log(
                LogLevel::Error,
                format!("invalid action: {}", data.action1),
            );
            return;
        };
        let Some(command2) = self.parse_action(&data.action2) else {
            self.log(
                LogLevel::Error,
                format!("invalid action: {}", data.action2),
            );
            return;
        };

        let Some(state_var) = self.env.get_var_bool(&data.state, &self.theme) else {
            return;
        };
        let visible_var = self.env.get_var_bool(&data.visible, &self.theme);

        let width = bmp_up1.width;
        let height = bmp_up1.height / bmp_up1.nb_frames.max(1);
        let x_keep_ratio = data.x_keep_ratio;
        let y_keep_ratio = data.y_keep_ratio;
        let left_top = data.left_top.clone();
        let mut right_bottom = data.right_bottom.clone();

        self.check_bitmap_sizes(&bmp_down1, &bmp_up1, &data.id);
        self.check_bitmap_sizes(&bmp_over1, &bmp_up1, &data.id);
        self.check_bitmap_sizes(&bmp_up2, &bmp_up1, &data.id);
        self.check_bitmap_sizes(&bmp_down2, &bmp_up1, &data.id);
        self.check_bitmap_sizes(&bmp_over2, &bmp_up1, &data.id);
        self.check_resize_policy(
            &left_top,
            &mut right_bottom,
            x_keep_ratio,
            y_keep_ratio,
            &data.id,
        );

        let checkbox = SkinControl::Checkbox {
            id: data.id.clone(),
            up1_id: bmp_up1.id.clone(),
            over1_id: bmp_over1.id.clone(),
            down1_id: bmp_down1.id.clone(),
            up2_id: bmp_up2.id.clone(),
            over2_id: bmp_over2.id.clone(),
            down2_id: bmp_down2.id.clone(),
            command1,
            command2,
            tooltip1: data.tooltip1.clone(),
            tooltip2: data.tooltip2.clone(),
            state_var,
            help: data.help.clone(),
            visible_var,
        };
        self.theme.controls.insert(data.id.clone(), checkbox);

        let Ok(parent_rect) = self.resolve_box(&data.panel_id, &data.layout_id) else {
            return;
        };
        let pos = Self::make_position(
            &left_top,
            &right_bottom,
            data.x_pos,
            data.y_pos,
            width,
            height,
            parent_rect,
            x_keep_ratio,
            y_keep_ratio,
        );

        if let Some(layout) = self.theme.get_layout_by_id_mut(&data.layout_id) {
            layout.add_control(data.id.clone(), pos, data.layer);
        }
    }

    fn add_image(&mut self, data: &builder_data::Image) {
        let bmp = match self.get_bitmap(&data.bmp_id, true, &data.id) {
            Ok(Some(b)) => b,
            _ => return,
        };

        if !self.theme.layouts.contains_key(&data.layout_id) {
            self.log(
                LogLevel::Error,
                format!("unknown layout id: {}", data.layout_id),
            );
            return;
        }

        if !self.theme.windows.contains_key(&data.window_id) {
            self.log(
                LogLevel::Error,
                format!("unknown window id: {}", data.window_id),
            );
            return;
        }

        let Some(command) = self.parse_action(&data.action2_id) else {
            self.log(
                LogLevel::Error,
                format!("invalid action: {}", data.action2_id),
            );
            return;
        };

        let visible_var = self.env.get_var_bool(&data.visible, &self.theme);

        let resize_method = match data.resize.as_str() {
            "scale" => ImageResizeMethod::Scale,
            "mosaic" => ImageResizeMethod::Mosaic,
            _ => ImageResizeMethod::ScaleAndRatioPreserved,
        };

        let image = SkinControl::Image {
            id: data.id.clone(),
            bmp_id: bmp.id.clone(),
            command,
            resize_method,
            help: data.help.clone(),
            visible_var: visible_var.clone(),
            art: data.art,
        };
        self.theme.controls.insert(data.id.clone(), image);

        let width = if data.width > 0 {
            data.width
        } else {
            bmp.width
        };
        let height = if data.height > 0 {
            data.height
        } else {
            bmp.height
        };
        let Ok(parent_rect) = self.resolve_box(&data.panel_id, &data.layout_id) else {
            return;
        };
        let pos = Self::make_position(
            &data.left_top,
            &data.right_bottom,
            data.x_pos,
            data.y_pos,
            width,
            height,
            parent_rect,
            data.x_keep_ratio,
            data.y_keep_ratio,
        );

        let layout_control_id = match data.action_id.as_str() {
            "move" => {
                let move_id = format!("{}_move", data.id);
                let ctrl = SkinControl::Move {
                    id: move_id.clone(),
                    image_control_id: data.id.clone(),
                    window_id: data.window_id.clone(),
                    help: data.help.clone(),
                    visible_var,
                };
                self.theme.controls.insert(move_id.clone(), ctrl);
                move_id
            }
            "resizeS" | "resizeE" | "resizeSE" => {
                let direction = match data.action_id.as_str() {
                    "resizeS" => ResizeDirection::ResizeS,
                    "resizeE" => ResizeDirection::ResizeE,
                    _ => ResizeDirection::ResizeSE,
                };
                let rsz_id = format!("{}_rsz", data.id);
                let ctrl = SkinControl::Resize {
                    id: rsz_id.clone(),
                    image_control_id: data.id.clone(),
                    layout_id: data.layout_id.clone(),
                    help: data.help.clone(),
                    visible_var,
                    direction,
                };
                self.theme.controls.insert(rsz_id.clone(), ctrl);
                rsz_id
            }
            _ => data.id.clone(),
        };

        if let Some(layout) = self.theme.get_layout_by_id_mut(&data.layout_id) {
            layout.add_control(layout_control_id, pos, data.layer);
        }
    }

    fn add_panel(&mut self, data: &builder_data::Panel) {
        if !self.theme.layouts.contains_key(&data.layout_id) {
            self.log(
                LogLevel::Error,
                format!("unknown layout id: {}", data.layout_id),
            );
            return;
        }

        let Ok(parent_rect) = self.resolve_box(&data.panel_id, &data.layout_id) else {
            return;
        };
        let pos = Self::make_position(
            &data.left_top,
            &data.right_bottom,
            data.x_pos,
            data.y_pos,
            data.width,
            data.height,
            parent_rect,
            data.x_keep_ratio,
            data.y_keep_ratio,
        );
        self.theme.positions.insert(data.id.clone(), pos);
    }

    fn add_text(&mut self, data: &builder_data::Text) {
        if !self.theme.layouts.contains_key(&data.layout_id) {
            self.log(
                LogLevel::Error,
                format!("unknown layout id: {}", data.layout_id),
            );
            return;
        }

        let Some(font) = self.get_font(&data.font_id) else {
            self.log(LogLevel::Error, format!("unknown font id: {}", data.font_id));
            return;
        };

        let Some(scrolling) = TextScrolling::parse(&data.scrolling) else {
            self.log(
                LogLevel::Error,
                format!("invalid scrolling mode: {}", data.scrolling),
            );
            return;
        };

        let Some(alignment) = TextAlign::parse(&data.alignment) else {
            self.log(
                LogLevel::Error,
                format!("invalid alignment: {}", data.alignment),
            );
            return;
        };

        let var_index = self.theme.vars.len();
        self.theme.vars.push(SkinTextVar {
            text: data.text.clone(),
        });

        let visible_var = self.env.get_var_bool(&data.visible, &self.theme);
        let focus_var = self.env.get_var_bool(&data.focus, &self.theme);

        let text_ctrl = SkinControl::Text {
            id: data.id.clone(),
            var_index,
            font_id: font.id.clone(),
            help: data.help.clone(),
            color: data.color,
            visible_var,
            focus_var,
            scrolling,
            alignment,
        };
        self.theme.controls.insert(data.id.clone(), text_ctrl);

        let height = font.size;
        let Ok(parent_rect) = self.resolve_box(&data.panel_id, &data.layout_id) else {
            return;
        };
        let pos = Self::make_position(
            &data.left_top,
            &data.right_bottom,
            data.x_pos,
            data.y_pos,
            data.width,
            height,
            parent_rect,
            data.x_keep_ratio,
            data.y_keep_ratio,
        );

        if let Some(layout) = self.theme.get_layout_by_id_mut(&data.layout_id) {
            layout.add_control(data.id.clone(), pos, data.layer);
        }
    }

    fn add_radial_slider(&mut self, data: &builder_data::RadialSlider) {
        let seq = match self.get_bitmap(&data.sequence, true, &data.id) {
            Ok(Some(b)) => b,
            _ => return,
        };

        if !self.theme.layouts.contains_key(&data.layout_id) {
            self.log(
                LogLevel::Error,
                format!("unknown layout id: {}", data.layout_id),
            );
            return;
        }

        let Some(value_var) = self.env.get_var_percent(&data.value, &self.theme) else {
            self.log(
                LogLevel::Error,
                format!("unknown slider value: {}", data.value),
            );
            return;
        };

        let visible_var = self.env.get_var_bool(&data.visible, &self.theme);

        let radial = SkinControl::RadialSlider {
            id: data.id.clone(),
            sequence_bmp_id: seq.id.clone(),
            nb_images: data.nb_images,
            value_var,
            min_angle: data.min_angle,
            max_angle: data.max_angle,
            help: data.help.clone(),
            visible_var,
        };
        self.theme.controls.insert(data.id.clone(), radial);

        let nb_images = data.nb_images.max(1);
        let Ok(parent_rect) = self.resolve_box(&data.panel_id, &data.layout_id) else {
            return;
        };
        let pos = Self::make_position(
            &data.left_top,
            &data.right_bottom,
            data.x_pos,
            data.y_pos,
            seq.width,
            seq.height / nb_images,
            parent_rect,
            data.x_keep_ratio,
            data.y_keep_ratio,
        );

        if let Some(layout) = self.theme.get_layout_by_id_mut(&data.layout_id) {
            layout.add_control(data.id.clone(), pos, data.layer);
        }
    }

    fn add_slider(&mut self, data: &builder_data::Slider) {
        let bg_image = match self.get_bitmap(&data.image_id, false, &data.id) {
            Ok(opt) => opt,
            Err(()) => return,
        };

        if !self.theme.layouts.contains_key(&data.layout_id) {
            self.log(
                LogLevel::Error,
                format!("unknown layout id: {}", data.layout_id),
            );
            return;
        }

        let Some(curve) = self.get_points(&data.points) else {
            self.log(
                LogLevel::Error,
                format!("invalid format in tag points=\"{}\"", data.points),
            );
            return;
        };
        let curve_width = curve.width();
        let curve_height = curve.height();
        let curve_index = self.theme.curves.len();
        self.theme.curves.push(curve);

        let visible_var = self.env.get_var_bool(&data.visible, &self.theme);

        let Some(value_var) = self.env.get_var_percent(&data.value, &self.theme) else {
            self.log(
                LogLevel::Error,
                format!("unknown slider value: {}", data.value),
            );
            return;
        };

        let bg_id = format!("{}_bg", data.id);
        let bg_ctrl = SkinControl::SliderBg {
            id: bg_id.clone(),
            curve_index,
            value_var: value_var.clone(),
            thickness: data.thickness,
            bg_image_id: bg_image.map(|b| b.id),
            nb_horiz: data.nb_horiz,
            nb_vert: data.nb_vert,
            pad_horiz: data.pad_horiz,
            pad_vert: data.pad_vert,
            visible_var: visible_var.clone(),
            help: data.help.clone(),
            associated_cursor_id: None,
        };
        self.theme.controls.insert(bg_id.clone(), bg_ctrl);

        let width = if data.width > 0 {
            data.width
        } else {
            curve_width
        };
        let height = if data.height > 0 {
            data.height
        } else {
            curve_height
        };
        let Ok(parent_rect) = self.resolve_box(&data.panel_id, &data.layout_id) else {
            return;
        };
        let pos = Self::make_position(
            &data.left_top,
            &data.right_bottom,
            data.x_pos,
            data.y_pos,
            width,
            height,
            parent_rect,
            data.x_keep_ratio,
            data.y_keep_ratio,
        );

        if let Some(layout) = self.theme.get_layout_by_id_mut(&data.layout_id) {
            layout.add_control(bg_id.clone(), pos.clone(), data.layer);
        }

        // Cursor bitmaps: background was added first so partial Winamp2 skins remain usable.
        let bmp_up = match self.get_bitmap(&data.up_id, true, &data.id) {
            Ok(Some(b)) => b,
            _ => return,
        };
        let bmp_down = match self.get_bitmap(&data.down_id, false, &data.id) {
            Ok(Some(b)) => b,
            Ok(None) => bmp_up.clone(),
            Err(()) => return,
        };
        let bmp_over = match self.get_bitmap(&data.over_id, false, &data.id) {
            Ok(Some(b)) => b,
            Ok(None) => bmp_up.clone(),
            Err(()) => return,
        };

        let cursor_ctrl = SkinControl::SliderCursor {
            id: data.id.clone(),
            up_id: bmp_up.id,
            over_id: bmp_over.id,
            down_id: bmp_down.id,
            curve_index,
            value_var,
            visible_var,
            tooltip: data.tooltip.clone(),
            help: data.help.clone(),
        };
        self.theme.controls.insert(data.id.clone(), cursor_ctrl);

        if let Some(layout) = self.theme.get_layout_by_id_mut(&data.layout_id) {
            layout.add_control(data.id.clone(), pos, data.layer);
        }

        if let Some(SkinControl::SliderBg {
            associated_cursor_id,
            ..
        }) = self.theme.controls.get_mut(&bg_id)
        {
            *associated_cursor_id = Some(data.id.clone());
        }
    }

    fn add_list(&mut self, data: &builder_data::List) {
        let bg_bmp = match self.get_bitmap(&data.bg_image_id, false, &data.id) {
            Ok(opt) => opt,
            Err(()) => return,
        };

        if !self.theme.layouts.contains_key(&data.layout_id) {
            self.log(
                LogLevel::Error,
                format!("unknown layout id: {}", data.layout_id),
            );
            return;
        }

        let Some(font) = self.get_font(&data.font_id) else {
            self.log(LogLevel::Error, format!("unknown font id: {}", data.font_id));
            return;
        };

        let Some(var_name) = self.env.get_var_list(&data.var, &self.theme) else {
            self.log(
                LogLevel::Error,
                format!("no such list variable: {}", data.var),
            );
            return;
        };

        let visible_var = self.env.get_var_bool(&data.visible, &self.theme);

        let fg_color = self.get_color(&data.fg_color);
        let play_color = self.get_color(&data.play_color);
        let bg_color1 = self.get_color(&data.bg_color1);
        let bg_color2 = self.get_color(&data.bg_color2);
        let sel_color = self.get_color(&data.sel_color);

        let list_ctrl = SkinControl::List {
            id: data.id.clone(),
            var_name,
            font_id: font.id,
            bg_bmp_id: bg_bmp.map(|b| b.id),
            fg_color,
            play_color,
            bg_color1,
            bg_color2,
            sel_color,
            help: data.help.clone(),
            visible_var,
        };
        self.theme.controls.insert(data.id.clone(), list_ctrl);

        let Ok(parent_rect) = self.resolve_box(&data.panel_id, &data.layout_id) else {
            return;
        };
        let pos = Self::make_position(
            &data.left_top,
            &data.right_bottom,
            data.x_pos,
            data.y_pos,
            data.width,
            data.height,
            parent_rect,
            data.x_keep_ratio,
            data.y_keep_ratio,
        );

        if let Some(layout) = self.theme.get_layout_by_id_mut(&data.layout_id) {
            layout.add_control(data.id.clone(), pos, data.layer);
        }
    }

    fn add_tree(&mut self, data: &builder_data::Tree) {
        let bg_bmp = match self.get_bitmap(&data.bg_image_id, false, &data.id) {
            Ok(opt) => opt,
            Err(()) => return,
        };
        let item_bmp = match self.get_bitmap(&data.item_image_id, false, &data.id) {
            Ok(opt) => opt,
            Err(()) => return,
        };
        let open_bmp = match self.get_bitmap(&data.open_image_id, false, &data.id) {
            Ok(opt) => opt,
            Err(()) => return,
        };
        let closed_bmp = match self.get_bitmap(&data.closed_image_id, false, &data.id) {
            Ok(opt) => opt,
            Err(()) => return,
        };

        if !self.theme.layouts.contains_key(&data.layout_id) {
            self.log(
                LogLevel::Error,
                format!("unknown layout id: {}", data.layout_id),
            );
            return;
        }

        let Some(font) = self.get_font(&data.font_id) else {
            self.log(LogLevel::Error, format!("unknown font id: {}", data.font_id));
            return;
        };

        let Some(var_name) = self.env.get_var_tree(&data.var, &self.theme) else {
            self.log(
                LogLevel::Error,
                format!("no such list variable: {}", data.var),
            );
            return;
        };

        let visible_var = self.env.get_var_bool(&data.visible, &self.theme);
        let flat_var = self.env.get_var_bool(&data.flat, &self.theme);

        let fg_color = self.get_color(&data.fg_color);
        let play_color = self.get_color(&data.play_color);
        let bg_color1 = self.get_color(&data.bg_color1);
        let bg_color2 = self.get_color(&data.bg_color2);
        let sel_color = self.get_color(&data.sel_color);

        let tree_ctrl = SkinControl::Tree {
            id: data.id.clone(),
            var_name,
            font_id: font.id,
            bg_bmp_id: bg_bmp.map(|b| b.id),
            item_bmp_id: item_bmp.map(|b| b.id),
            open_bmp_id: open_bmp.map(|b| b.id),
            closed_bmp_id: closed_bmp.map(|b| b.id),
            fg_color,
            play_color,
            bg_color1,
            bg_color2,
            sel_color,
            help: data.help.clone(),
            visible_var,
            flat_var,
        };
        self.theme.controls.insert(data.id.clone(), tree_ctrl);

        let Ok(parent_rect) = self.resolve_box(&data.panel_id, &data.layout_id) else {
            return;
        };
        let pos = Self::make_position(
            &data.left_top,
            &data.right_bottom,
            data.x_pos,
            data.y_pos,
            data.width,
            data.height,
            parent_rect,
            data.x_keep_ratio,
            data.y_keep_ratio,
        );

        if let Some(layout) = self.theme.get_layout_by_id_mut(&data.layout_id) {
            layout.add_control(data.id.clone(), pos, data.layer);
        }
    }

    fn add_video(&mut self, data: &builder_data::Video) {
        if !self.theme.layouts.contains_key(&data.layout_id) {
            self.log(
                LogLevel::Error,
                format!("unknown layout id: {}", data.layout_id),
            );
            return;
        }

        let mut auto_resize = data.auto_resize;
        if auto_resize
            && (data.x_keep_ratio
                || data.y_keep_ratio
                || !(data.left_top == "lefttop" && data.right_bottom == "rightbottom"))
        {
            self.log(
                LogLevel::Error,
                "video: resize policy and autoresize are not compatible",
            );
            auto_resize = false;
        }

        if !(data.width > 0 && data.height > 0) {
            self.log(
                LogLevel::Error,
                format!(
                    "pls, provide a valid size for the video control id: {} (dropping the video control)",
                    data.id
                ),
            );
            return;
        }

        let visible_var = self.env.get_var_bool(&data.visible, &self.theme);

        let video_ctrl = SkinControl::Video {
            id: data.id.clone(),
            layout_id: data.layout_id.clone(),
            auto_resize,
            help: data.help.clone(),
            visible_var,
        };
        self.theme.controls.insert(data.id.clone(), video_ctrl);

        let Ok(parent_rect) = self.resolve_box(&data.panel_id, &data.layout_id) else {
            return;
        };
        let pos = Self::make_position(
            &data.left_top,
            &data.right_bottom,
            data.x_pos,
            data.y_pos,
            data.width,
            data.height,
            parent_rect,
            data.x_keep_ratio,
            data.y_keep_ratio,
        );

        if let Some(layout) = self.theme.get_layout_by_id_mut(&data.layout_id) {
            layout.add_control(data.id.clone(), pos, data.layer);
        }
    }

    /// Compute the relative `Position` of a control (`Builder::makePosition`).
    #[allow(clippy::too_many_arguments)]
    pub fn make_position(
        left_top_attr: &str,
        right_bottom_attr: &str,
        x_pos: i32,
        y_pos: i32,
        width: i32,
        height: i32,
        parent_rect: GenericRect,
        x_keep_ratio: bool,
        y_keep_ratio: bool,
    ) -> Position {
        let mut left = 0;
        let mut top = 0;
        let mut right = 0;
        let mut bottom = 0;
        let mut ref_left_top = PositionRef::LeftTop;
        let mut ref_right_bottom = PositionRef::LeftTop;

        let box_width = parent_rect.width();
        let box_height = parent_rect.height();

        match left_top_attr {
            "lefttop" => {
                left = x_pos;
                top = y_pos;
                ref_left_top = PositionRef::LeftTop;
            }
            "righttop" => {
                left = x_pos - box_width + 1;
                top = y_pos;
                ref_left_top = PositionRef::RightTop;
            }
            "leftbottom" => {
                left = x_pos;
                top = y_pos - box_height + 1;
                ref_left_top = PositionRef::LeftBottom;
            }
            "rightbottom" => {
                left = x_pos - box_width + 1;
                top = y_pos - box_height + 1;
                ref_left_top = PositionRef::RightBottom;
            }
            _ => {}
        }

        match right_bottom_attr {
            "lefttop" => {
                right = x_pos + width - 1;
                bottom = y_pos + height - 1;
                ref_right_bottom = PositionRef::LeftTop;
            }
            "righttop" => {
                right = x_pos + width - box_width;
                bottom = y_pos + height - 1;
                ref_right_bottom = PositionRef::RightTop;
            }
            "leftbottom" => {
                right = x_pos + width - 1;
                bottom = y_pos + height - box_height;
                ref_right_bottom = PositionRef::LeftBottom;
            }
            "rightbottom" => {
                right = x_pos + width - box_width;
                bottom = y_pos + height - box_height;
                ref_right_bottom = PositionRef::RightBottom;
            }
            _ => {}
        }

        if x_keep_ratio {
            left = x_pos;
            right = x_pos + width;
        }
        if y_keep_ratio {
            top = y_pos;
            bottom = y_pos + height;
        }

        Position::new(
            left,
            top,
            right,
            bottom,
            parent_rect,
            ref_left_top,
            ref_right_bottom,
            x_keep_ratio,
            y_keep_ratio,
        )
    }

    /// Look up a font by ID, loading `FreeSans.ttf` when `font_id == "defaultfont"`.
    pub fn get_font(&mut self, font_id: &str) -> Option<FontSpec> {
        if let Some(font) = self.theme.get_font_by_id(font_id) {
            return Some(font.clone());
        }

        if font_id == "defaultfont" {
            let sep = self.env.dir_separator().to_string();
            let res_paths: Vec<String> = self.env.resource_paths().to_vec();
            for res in res_paths {
                let path = format!("{res}{sep}fonts{sep}FreeSans.ttf");
                if let Some(font) = self.env.load_font("defaultfont", &path, DEFAULT_FONT_SIZE) {
                    self.theme
                        .fonts
                        .insert("defaultfont".to_string(), font.clone());
                    return Some(font);
                }
            }
            self.log(LogLevel::Error, "failed to open the default font");
        }
        None
    }

    /// Resolve a theme-relative file path and verify existence (`Builder::getFilePath`).
    pub fn get_file_path(&mut self, file_name: &str) -> Option<String> {
        let sep = self.env.dir_separator().to_string();
        let mut file = file_name.to_string();

        if file.contains('\\') {
            self.log(
                LogLevel::Warn,
                "use of '/' is preferred to '\\' for paths",
            );
            file = file.replace('\\', "/");
        }

        if sep != "/" {
            file = file.replace('/', &sep);
        }

        let full_path = format!("{}{sep}{file}", self.path);
        if !self.env.file_exists(&full_path) {
            self.log(LogLevel::Error, format!("missing file: {file}"));
            return None;
        }
        Some(full_path)
    }

    /// Parse `"points"` attribute formatted as `"(x,y),(x,y),..."` (`Builder::getPoints`).
    pub fn get_points(&self, tag: &str) -> Option<BezierCurve> {
        let mut rest = tag;
        let mut x_bez = Vec::new();
        let mut y_bez = Vec::new();

        loop {
            rest = rest.strip_prefix('(')?;
            let (x, after_x) = parse_c_int(rest)?;
            let after_comma = after_x.strip_prefix(',')?;
            let (y, after_y) = parse_c_int(after_comma)?;
            rest = after_y.strip_prefix(')')?;

            x_bez.push(x as f32);
            y_bez.push(y as f32);

            if rest.is_empty() {
                break;
            }
            rest = rest.strip_prefix(',')?;
        }

        Some(BezierCurve::new(&x_bez, &y_bez, BezierFlag::CoordsBoth))
    }

    /// Resolve a color constant/literal into `0x00RRGGBB` (`Builder::getColor`).
    pub fn get_color(&self, val: &str) -> u32 {
        let resolved = self.env.get_constant(val);
        convert_color(&resolved)
    }
}

/// Parse an optional-whitespace-prefixed base-10 signed integer matching `sscanf(..., "%d")`.
fn parse_c_int(input: &str) -> Option<(i32, &str)> {
    let trimmed = input.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let bytes = trimmed.as_bytes();
    if bytes.is_empty() {
        return None;
    }

    let mut idx = 0;
    if bytes[0] == b'-' || bytes[0] == b'+' {
        idx = 1;
    }
    let digit_start = idx;
    while idx < bytes.len() && bytes[idx].is_ascii_digit() {
        idx += 1;
    }
    if idx == digit_start {
        return None;
    }

    let num: i32 = trimmed[..idx].parse().ok()?;
    Some((num, &trimmed[idx..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_points_and_bezier_bounds() {
        let data = BuilderData::default();
        let mut env = DefaultSkinEnvironment {
            allow_real_fs: false,
            ..Default::default()
        };
        let builder = Builder::new(&data, "/theme", &mut env);

        let curve = builder
            .get_points("(0,0),(50, 20),(100,0)")
            .expect("valid bezier points");
        assert_eq!(curve.nb_ctrl_points(), 3);
        assert_eq!(curve.width(), 101);
        assert!(curve.height() >= 10);
        assert_eq!(curve.point_at(0.0), (0, 0));
        assert_eq!(curve.point_at(1.0), (100, 0));

        assert!(builder.get_points("").is_none());
        assert!(builder.get_points("(0,0) (10,10)").is_none());
        assert!(builder.get_points("(10,abc)").is_none());
    }

    #[test]
    fn test_make_position_corners_and_keep_ratio() {
        let layout_rect = GenericRect::SkinsRect(SkinsRect::new(0, 0, 200, 100));
        let pos = Builder::<'static, DefaultSkinEnvironment>::make_position(
            "lefttop",
            "rightbottom",
            10,
            20,
            50,
            30,
            layout_rect.clone(),
            false,
            false,
        );
        assert_eq!(pos.left(), 10);
        assert_eq!(pos.top(), 20);
        assert_eq!(pos.width(), 50);
        assert_eq!(pos.height(), 30);

        let resized_parent = GenericRect::SkinsRect(SkinsRect::new(0, 0, 300, 150));
        let mut resized = pos.clone();
        resized.parent = resized_parent;
        assert_eq!(resized.left(), 10);
        assert_eq!(resized.top(), 20);
        assert_eq!(resized.width(), 150);
        assert_eq!(resized.height(), 80);

        let ratio_pos = Builder::<'static, DefaultSkinEnvironment>::make_position(
            "lefttop",
            "lefttop",
            50,
            20,
            40,
            20,
            layout_rect,
            true,
            true,
        );
        assert!((ratio_pos.x_ratio - (50.0 / 160.0)).abs() < 1e-9);
        assert_eq!(ratio_pos.left(), 50);
        assert_eq!(ratio_pos.right(), 90);
    }

    #[test]
    fn test_build_theme_controls_and_validations() {
        let mut env = DefaultSkinEnvironment {
            separator: "/".to_string(),
            res_paths: vec!["/usr/share/vlc/skins2".to_string()],
            allow_real_fs: false,
            ..Default::default()
        };
        env.virtual_files
            .insert("/skin/btn_up.png".to_string(), (32, 16));
        env.virtual_files
            .insert("/skin/btn_down.png".to_string(), (32, 16));
        env.virtual_fonts
            .insert("/usr/share/vlc/skins2/fonts/FreeSans.ttf".to_string(), 12);
        env.constants
            .insert("$FG".to_string(), "#112233".to_string());
        env.bool_vars
            .insert("vlc.isPlaying".to_string(), "vlc.isPlaying".to_string());

        let mut data = BuilderData::default();
        data.list_theme.push(builder_data::Theme {
            tooltipfont: "defaultfont".to_string(),
            magnet: 15,
            alpha: 255,
            move_alpha: 200,
        });
        data.list_bitmap.push(builder_data::Bitmap {
            id: "bmp_up".to_string(),
            file_name: "btn_up.png".to_string(),
            alpha_color: 0,
            nb_frames: 1,
            fps: 0,
            nb_loops: 0,
        });
        data.list_bitmap.push(builder_data::Bitmap {
            id: "bmp_down".to_string(),
            file_name: "btn_down.png".to_string(),
            alpha_color: 0,
            nb_frames: 1,
            fps: 0,
            nb_loops: 0,
        });
        data.list_window.push(builder_data::Window {
            id: "fullscreenController".to_string(),
            x_pos: 0,
            y_pos: 0,
            position: "-1".to_string(),
            x_offset: "0".to_string(),
            y_offset: "0".to_string(),
            x_margin: "0".to_string(),
            y_margin: "0".to_string(),
            visible: true,
            drag_drop: false,
            play_on_drop: false,
        });
        data.list_layout.push(builder_data::Layout {
            id: "main_layout".to_string(),
            width: 300,
            height: 120,
            min_width: -1,
            max_width: -1,
            min_height: -1,
            max_height: -1,
            window_id: "fullscreenController".to_string(),
        });
        data.list_button.push(builder_data::Button {
            id: "play_btn".to_string(),
            x_pos: 10,
            y_pos: 10,
            left_top: "lefttop".to_string(),
            right_bottom: "righttop".to_string(),
            x_keep_ratio: false,
            y_keep_ratio: false,
            visible: "vlc.isPlaying".to_string(),
            up_id: "bmp_up".to_string(),
            down_id: "bmp_down".to_string(),
            over_id: "none".to_string(),
            action_id: "vlc.play()".to_string(),
            tooltip: "Play".to_string(),
            help: "".to_string(),
            layer: 1,
            window_id: "fullscreenController".to_string(),
            layout_id: "main_layout".to_string(),
            panel_id: "none".to_string(),
        });
        data.list_video.push(builder_data::Video {
            id: "vid".to_string(),
            x_pos: 0,
            y_pos: 0,
            width: 100,
            height: 80,
            left_top: "lefttop".to_string(),
            right_bottom: "lefttop".to_string(),
            x_keep_ratio: false,
            y_keep_ratio: false,
            visible: "true".to_string(),
            auto_resize: true,
            help: "".to_string(),
            layer: 2,
            window_id: "fullscreenController".to_string(),
            layout_id: "main_layout".to_string(),
            panel_id: "none".to_string(),
        });
        data.list_popup_menu.push(builder_data::PopupMenu {
            id: "ctx".to_string(),
        });
        data.list_menu_item.push(builder_data::MenuItem {
            label: "Play".to_string(),
            action: "vlc.play()".to_string(),
            pos: 0,
            popup_id: "ctx".to_string(),
        });

        let builder = Builder::new(&data, "/skin", &mut env);
        assert_eq!(builder.get_color("$FG"), 0x0011_2233);
        let theme = builder.build();

        assert_eq!(
            theme.windows.get("fullscreenController").map(|w| w.kind),
            Some(WindowKind::FullscreenController)
        );
        assert!(theme.window_manager.tooltip_font.is_some());
        assert_eq!(theme.layouts["main_layout"].min_width, 300);
        assert_eq!(theme.layouts["main_layout"].controls.len(), 2);
        assert_eq!(theme.popups["ctx"].entries.len(), 1);
        assert!(matches!(
            theme.controls.get("vid"),
            Some(SkinControl::Video {
                auto_resize: false,
                ..
            })
        ));
        // CHECK_RESIZE_POLICY + video autoresize error messages logged cleanly
        assert!(theme.logs.iter().any(|l| l.message.contains("resize policy")));
        assert!(theme
            .logs
            .iter()
            .any(|l| l.message.contains("autoresize are not compatible")));
    }

    #[test]
    fn test_get_file_path_backslash_warning_and_subbitmap_bounds() {
        let mut env = DefaultSkinEnvironment {
            separator: "/".to_string(),
            allow_real_fs: false,
            ..Default::default()
        };
        env.virtual_files
            .insert("/skin/sub/atlas.png".to_string(), (64, 64));

        let mut data = BuilderData::default();
        data.list_bitmap.push(builder_data::Bitmap {
            id: "atlas".to_string(),
            file_name: "sub\\atlas.png".to_string(),
            alpha_color: 0,
            nb_frames: 1,
            fps: 0,
            nb_loops: 0,
        });
        data.list_sub_bitmap.push(builder_data::SubBitmap {
            id: "valid_sub".to_string(),
            parent: "atlas".to_string(),
            x: 16,
            y: 16,
            width: 32,
            height: 32,
            nb_frames: 2,
            fps: 10,
            nb_loops: 0,
        });
        data.list_sub_bitmap.push(builder_data::SubBitmap {
            id: "oob_sub".to_string(),
            parent: "atlas".to_string(),
            x: 48,
            y: 48,
            width: 32,
            height: 32,
            nb_frames: 1,
            fps: 0,
            nb_loops: 0,
        });

        let theme = Builder::new(&data, "/skin", &mut env).build();
        assert!(theme.bitmaps.contains_key("valid_sub"));
        assert!(!theme.bitmaps.contains_key("oob_sub"));
        assert!(theme
            .logs
            .iter()
            .any(|l| l.level == LogLevel::Warn && l.message.contains("preferred to '\\'")));
        assert!(theme
            .logs
            .iter()
            .any(|l| l.level == LogLevel::Warn && l.message.contains("oob_sub ignored")));
    }
}
