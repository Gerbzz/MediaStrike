//! Pure-Rust port of `videolan/vlc` header `modules/gui/skins2/parser/builder.hpp`
//! (Skins2 XML-to-Theme construction engine).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/gui/skins2/parser/builder.hpp`
//!   (with behavioral contracts from `modules/gui/skins2/parser/builder.cpp`
//!   and `modules/gui/skins2/parser/builder_data.hpp`)
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later),
//!   also compatible with LGPL-2.1-or-later provenance in MediaStrike.

use std::collections::HashMap;
use std::path::{MAIN_SEPARATOR_STR, Path};

use crate::prelude::*;

/// Reference corner for relative control positioning (`Position::Ref_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum RefCorner {
    /// Coordinates are relative to the upper-left corner (`"lefttop"`).
    #[default]
    LeftTop,
    /// Coordinates are relative to the upper-right corner (`"righttop"`).
    RightTop,
    /// Coordinates are relative to the lower-left corner (`"leftbottom"`).
    LeftBottom,
    /// Coordinates are relative to the lower-right corner (`"rightbottom"`).
    RightBottom,
}

impl RefCorner {
    /// Parses a skins2 XML corner attribute (`"lefttop"`, `"righttop"`,
    /// `"leftbottom"`, `"rightbottom"`).
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "lefttop" => Some(Self::LeftTop),
            "righttop" => Some(Self::RightTop),
            "leftbottom" => Some(Self::LeftBottom),
            "rightbottom" => Some(Self::RightBottom),
            _ => None,
        }
    }
}

/// Rectangular container bounds (`GenericRect` / `SkinsRect`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct GenericRect {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl GenericRect {
    /// Creates a rectangle at `(left, top)` with `(width, height)`.
    pub const fn new(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }

    /// Creates a rectangle from corner bounds `(left, top, right, bottom)`.
    pub const fn from_corners(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            width: right - left,
            height: bottom - top,
        }
    }

    pub const fn right(&self) -> i32 {
        self.left + self.width
    }

    pub const fn bottom(&self) -> i32 {
        self.top + self.height
    }
}

/// Relative position of a control inside a parent `GenericRect` (`Position`).
#[derive(Debug, Clone, PartialEq)]
pub struct Position {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub ref_left_top: RefCorner,
    pub ref_right_bottom: RefCorner,
    pub x_keep_ratio: bool,
    pub y_keep_ratio: bool,
    pub x_ratio: f64,
    pub y_ratio: f64,
    pub base_rect: GenericRect,
}

impl Position {
    /// Constructs a `Position` relative to `rect`, computing proportional ratios
    /// when `x_keep_ratio` or `y_keep_ratio` is enabled.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        rect: GenericRect,
        ref_left_top: RefCorner,
        ref_right_bottom: RefCorner,
        x_keep_ratio: bool,
        y_keep_ratio: bool,
    ) -> Self {
        let x_ratio = if x_keep_ratio {
            let free_space = rect.width - (right - left);
            if free_space != 0 {
                left as f64 / free_space as f64
            } else {
                0.5
            }
        } else {
            0.0
        };

        let y_ratio = if y_keep_ratio {
            let free_space = rect.height - (bottom - top);
            if free_space != 0 {
                top as f64 / free_space as f64
            } else {
                0.5
            }
        } else {
            0.0
        };

        Self {
            left,
            top,
            right,
            bottom,
            ref_left_top,
            ref_right_bottom,
            x_keep_ratio,
            y_keep_ratio,
            x_ratio,
            y_ratio,
            base_rect: rect,
        }
    }

    /// Computes the left coordinate relative to `rect`.
    pub fn left_in(&self, rect: &GenericRect) -> i32 {
        if self.x_keep_ratio {
            let free_space = rect.width - (self.right - self.left);
            rect.left + (self.x_ratio * free_space as f64) as i32
        } else {
            match self.ref_left_top {
                RefCorner::LeftTop | RefCorner::LeftBottom => rect.left + self.left,
                RefCorner::RightTop | RefCorner::RightBottom => {
                    rect.left + rect.width + self.left - 1
                }
            }
        }
    }

    /// Computes the top coordinate relative to `rect`.
    pub fn top_in(&self, rect: &GenericRect) -> i32 {
        if self.y_keep_ratio {
            let free_space = rect.height - (self.bottom - self.top);
            rect.top + (self.y_ratio * free_space as f64) as i32
        } else {
            match self.ref_left_top {
                RefCorner::LeftTop | RefCorner::RightTop => rect.top + self.top,
                RefCorner::RightBottom | RefCorner::LeftBottom => {
                    rect.top + rect.height + self.top - 1
                }
            }
        }
    }

    /// Computes the right coordinate relative to `rect`.
    pub fn right_in(&self, rect: &GenericRect) -> i32 {
        if self.x_keep_ratio {
            self.left_in(rect) + self.right - self.left
        } else {
            match self.ref_right_bottom {
                RefCorner::LeftTop | RefCorner::LeftBottom => rect.left + self.right,
                RefCorner::RightTop | RefCorner::RightBottom => {
                    rect.left + rect.width + self.right - 1
                }
            }
        }
    }

    /// Computes the bottom coordinate relative to `rect`.
    pub fn bottom_in(&self, rect: &GenericRect) -> i32 {
        if self.y_keep_ratio {
            self.top_in(rect) + self.bottom - self.top
        } else {
            match self.ref_right_bottom {
                RefCorner::LeftTop | RefCorner::RightTop => rect.top + self.bottom,
                RefCorner::LeftBottom | RefCorner::RightBottom => {
                    rect.top + rect.height + self.bottom - 1
                }
            }
        }
    }

    /// Computes the resolved width inside `rect`.
    pub fn width_in(&self, rect: &GenericRect) -> i32 {
        self.right_in(rect) - self.left_in(rect) + 1
    }

    /// Computes the resolved height inside `rect`.
    pub fn height_in(&self, rect: &GenericRect) -> i32 {
        self.bottom_in(rect) - self.top_in(rect) + 1
    }

    /// Converts this position to a `GenericRect` evaluated against `self.base_rect`.
    pub fn to_rect(&self) -> GenericRect {
        let left = self.left_in(&self.base_rect);
        let top = self.top_in(&self.base_rect);
        let width = self.width_in(&self.base_rect);
        let height = self.height_in(&self.base_rect);
        GenericRect::new(left, top, width, height)
    }
}

/// Bezier curve defined by control points (`Bezier`).
#[derive(Debug, Clone, PartialEq)]
pub struct Bezier {
    pub x_points: Vec<f32>,
    pub y_points: Vec<f32>,
}

impl Bezier {
    /// Creates a Bezier curve from parallel X and Y control point vectors.
    pub fn new(x_points: Vec<f32>, y_points: Vec<f32>) -> VlcResult<Self> {
        if x_points.is_empty() || x_points.len() != y_points.len() {
            return Err(VlcError::InvalidArg(
                "Bezier curve requires non-empty equal-length X/Y point vectors".to_owned(),
            ));
        }
        Ok(Self { x_points, y_points })
    }

    /// Number of control points.
    pub fn len(&self) -> usize {
        self.x_points.len()
    }

    /// Returns `true` if there are no control points.
    pub fn is_empty(&self) -> bool {
        self.x_points.is_empty()
    }

    /// Bounding width across control points (inclusive integer span, matching VLC).
    pub fn width(&self) -> i32 {
        let (min_x, max_x) = min_max_f32(&self.x_points);
        (max_x - min_x).round() as i32 + 1
    }

    /// Bounding height across control points (inclusive integer span, matching VLC).
    pub fn height(&self) -> i32 {
        let (min_y, max_y) = min_max_f32(&self.y_points);
        (max_y - min_y).round() as i32 + 1
    }

    /// Evaluates the Bezier curve at parameter `t` in `[0.0, 1.0]` using De Casteljau's algorithm.
    pub fn point_at(&self, t: f32) -> (i32, i32) {
        let clamped = t.clamp(0.0, 1.0);
        let mut xs = self.x_points.clone();
        let mut ys = self.y_points.clone();
        let n = xs.len();
        for k in 1..n {
            for i in 0..(n - k) {
                xs[i] = xs[i] * (1.0 - clamped) + xs[i + 1] * clamped;
                ys[i] = ys[i] * (1.0 - clamped) + ys[i + 1] * clamped;
            }
        }
        (xs[0].round() as i32, ys[0].round() as i32)
    }
}

fn min_max_f32(vals: &[f32]) -> (f32, f32) {
    let mut min_v = vals[0];
    let mut max_v = vals[0];
    for &v in &vals[1..] {
        if v < min_v {
            min_v = v;
        }
        if v > max_v {
            max_v = v;
        }
    }
    (min_v, max_v)
}

/// Generic command parsed from a skins2 action expression (`CmdGeneric`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum CmdGeneric {
    /// No-op command (`"none"` or empty action).
    None,
    /// Single action call, e.g. `vlc.play()` or `playlist.add(item)`.
    Call {
        target: String,
        method: String,
        args: Vec<String>,
    },
    /// Compound `;`-delimited sequence of commands.
    Sequence(Vec<CmdGeneric>),
}

/// Loaded font descriptor (`GenericFont`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GenericFont {
    pub id: String,
    pub file_path: String,
    pub size: i32,
    pub is_bitmap: bool,
    pub bitmap_type: Option<String>,
}

/// Loaded bitmap descriptor stored in [`Theme::bitmaps`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ThemeBitmap {
    pub id: String,
    pub file_path: String,
    pub parent_id: Option<String>,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub alpha_color: u32,
    pub nb_frames: i32,
    pub fps: i32,
    pub nb_loops: i32,
}

impl ThemeBitmap {
    /// Single-frame height (`height / nb_frames.max(1)`).
    pub fn frame_height(&self) -> i32 {
        self.height / self.nb_frames.max(1)
    }
}

/// Menu item inside a [`ThemePopup`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum PopupEntry {
    Item {
        label: String,
        command: CmdGeneric,
        pos: i32,
    },
    Separator {
        pos: i32,
    },
}

/// Popup menu (`Popup`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ThemePopup {
    pub id: String,
    pub entries: Vec<PopupEntry>,
}

/// Top-level skin window (`TopWindow` / `FscWindow`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ThemeWindow {
    pub id: String,
    pub x_pos: i32,
    pub y_pos: i32,
    pub visible: bool,
    pub drag_drop: bool,
    pub play_on_drop: bool,
    pub is_fullscreen_controller: bool,
}

/// Anchor attached to a layout (`Anchor`).
#[derive(Debug, Clone, PartialEq)]
pub struct ThemeAnchor {
    pub position: Position,
    pub range: i32,
    pub priority: i32,
    pub curve_index: usize,
}

/// Text scrolling policy (`CtrlText::Scrolling_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TextScrolling {
    Automatic,
    Manual,
    None,
}

impl TextScrolling {
    pub fn parse(val: &str) -> Option<Self> {
        match val {
            "auto" => Some(Self::Automatic),
            "manual" => Some(Self::Manual),
            "none" => Some(Self::None),
            _ => None,
        }
    }
}

/// Text alignment (`CtrlText::Align_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TextAlignment {
    Left,
    Center,
    Right,
}

impl TextAlignment {
    pub fn parse(val: &str) -> Option<Self> {
        match val {
            "left" => Some(Self::Left),
            "center" | "centre" => Some(Self::Center),
            "right" => Some(Self::Right),
            _ => None,
        }
    }
}

/// Image resize mode (`CtrlImage::resize_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ImageResizeMode {
    Scale,
    Mosaic,
    ScaleAndRatioPreserved,
}

impl ImageResizeMode {
    pub fn parse(val: &str) -> Self {
        match val {
            "scale" => Self::Scale,
            "mosaic" => Self::Mosaic,
            _ => Self::ScaleAndRatioPreserved,
        }
    }
}

/// Control variant stored in [`Theme::controls`].
#[derive(Debug, Clone, PartialEq)]
pub enum ControlKind {
    Button {
        up_id: String,
        over_id: String,
        down_id: String,
        action: CmdGeneric,
        tooltip: String,
        help: String,
        visible: String,
    },
    Checkbox {
        up1_id: String,
        over1_id: String,
        down1_id: String,
        up2_id: String,
        over2_id: String,
        down2_id: String,
        action1: CmdGeneric,
        action2: CmdGeneric,
        tooltip1: String,
        tooltip2: String,
        state: String,
        help: String,
        visible: String,
    },
    Image {
        bmp_id: String,
        action2: CmdGeneric,
        resize: ImageResizeMode,
        art: bool,
        help: String,
        visible: String,
        wrapper_kind: Option<String>,
    },
    Text {
        font_id: String,
        text: String,
        color: u32,
        scrolling: TextScrolling,
        alignment: TextAlignment,
        focus: String,
        help: String,
        visible: String,
    },
    RadialSlider {
        sequence_id: String,
        nb_images: i32,
        min_angle: f32,
        max_angle: f32,
        value: String,
        tooltip: String,
        help: String,
        visible: String,
    },
    SliderBg {
        curve_index: usize,
        value: String,
        thickness: i32,
        image_id: String,
        nb_horiz: i32,
        nb_vert: i32,
        pad_horiz: i32,
        pad_vert: i32,
        help: String,
        visible: String,
    },
    SliderCursor {
        up_id: String,
        over_id: String,
        down_id: String,
        curve_index: usize,
        value: String,
        tooltip: String,
        help: String,
        visible: String,
    },
    List {
        font_id: String,
        var: String,
        bg_image_id: String,
        fg_color: u32,
        play_color: u32,
        bg_color1: u32,
        bg_color2: u32,
        sel_color: u32,
        help: String,
        visible: String,
    },
    Tree {
        font_id: String,
        var: String,
        bg_image_id: String,
        item_image_id: String,
        open_image_id: String,
        closed_image_id: String,
        fg_color: u32,
        play_color: u32,
        bg_color1: u32,
        bg_color2: u32,
        sel_color: u32,
        flat: String,
        help: String,
        visible: String,
    },
    Video {
        auto_resize: bool,
        help: String,
        visible: String,
    },
}

/// Control placement entry attached to a layout.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutControlRef {
    pub control_id: String,
    pub position: Position,
    pub layer: i32,
}

/// Window layout (`GenericLayout`).
#[derive(Debug, Clone, PartialEq)]
pub struct ThemeLayout {
    pub id: String,
    pub window_id: String,
    pub rect: GenericRect,
    pub min_width: i32,
    pub max_width: i32,
    pub min_height: i32,
    pub max_height: i32,
    pub anchors: Vec<ThemeAnchor>,
    pub controls: Vec<LayoutControlRef>,
}

/// Constructed skins2 theme (`Theme`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Theme {
    pub magnet: i32,
    pub alpha: u32,
    pub move_alpha: u32,
    pub tooltip_font: Option<String>,
    pub ini_files: Vec<(String, String)>,
    pub bitmaps: HashMap<String, ThemeBitmap>,
    pub fonts: HashMap<String, GenericFont>,
    pub popups: HashMap<String, ThemePopup>,
    pub windows: HashMap<String, ThemeWindow>,
    pub layouts: HashMap<String, ThemeLayout>,
    pub positions: HashMap<String, Position>,
    pub controls: HashMap<String, ControlKind>,
    pub curves: Vec<Bezier>,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
}

impl Theme {
    pub fn bitmap(&self, id: &str) -> Option<&ThemeBitmap> {
        self.bitmaps.get(id)
    }

    pub fn font(&self, id: &str) -> Option<&GenericFont> {
        self.fonts.get(id)
    }

    pub fn popup(&self, id: &str) -> Option<&ThemePopup> {
        self.popups.get(id)
    }

    pub fn popup_mut(&mut self, id: &str) -> Option<&mut ThemePopup> {
        self.popups.get_mut(id)
    }

    pub fn window(&self, id: &str) -> Option<&ThemeWindow> {
        self.windows.get(id)
    }

    pub fn layout(&self, id: &str) -> Option<&ThemeLayout> {
        self.layouts.get(id)
    }

    pub fn layout_mut(&mut self, id: &str) -> Option<&mut ThemeLayout> {
        self.layouts.get_mut(id)
    }

    pub fn position(&self, id: &str) -> Option<&Position> {
        self.positions.get(id)
    }
}

/// Parsed XML input structures (`BuilderData`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BuilderData {
    pub themes: Vec<BuilderTheme>,
    pub ini_files: Vec<BuilderIniFile>,
    pub bitmaps: Vec<BuilderBitmap>,
    pub sub_bitmaps: Vec<BuilderSubBitmap>,
    pub bitmap_fonts: Vec<BuilderBitmapFont>,
    pub fonts: Vec<BuilderFont>,
    pub popup_menus: Vec<BuilderPopupMenu>,
    pub menu_items: Vec<BuilderMenuItem>,
    pub menu_separators: Vec<BuilderMenuSeparator>,
    pub windows: Vec<BuilderWindow>,
    pub layouts: Vec<BuilderLayout>,
    pub anchors: Vec<BuilderAnchor>,
    pub buttons: Vec<BuilderButton>,
    pub checkboxes: Vec<BuilderCheckbox>,
    pub images: Vec<BuilderImage>,
    pub panels: Vec<BuilderPanel>,
    pub texts: Vec<BuilderText>,
    pub radial_sliders: Vec<BuilderRadialSlider>,
    pub sliders: Vec<BuilderSlider>,
    pub lists: Vec<BuilderList>,
    pub trees: Vec<BuilderTree>,
    pub videos: Vec<BuilderVideo>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BuilderTheme {
    pub tooltip_font: String,
    pub magnet: i32,
    pub alpha: u32,
    pub move_alpha: u32,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BuilderIniFile {
    pub id: String,
    pub file: String,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BuilderBitmap {
    pub id: String,
    pub file_name: String,
    pub alpha_color: u32,
    pub nb_frames: i32,
    pub fps: i32,
    pub nb_loops: i32,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BuilderSubBitmap {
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

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BuilderBitmapFont {
    pub id: String,
    pub file: String,
    pub font_type: String,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BuilderFont {
    pub id: String,
    pub font_file: String,
    pub size: i32,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BuilderPopupMenu {
    pub id: String,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BuilderMenuItem {
    pub label: String,
    pub action: String,
    pub pos: i32,
    pub popup_id: String,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BuilderMenuSeparator {
    pub pos: i32,
    pub popup_id: String,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BuilderWindow {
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

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BuilderLayout {
    pub id: String,
    pub width: i32,
    pub height: i32,
    pub min_width: i32,
    pub max_width: i32,
    pub min_height: i32,
    pub max_height: i32,
    pub window_id: String,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BuilderAnchor {
    pub x_pos: i32,
    pub y_pos: i32,
    pub left_top: String,
    pub range: i32,
    pub priority: i32,
    pub points: String,
    pub layout_id: String,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BuilderButton {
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

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BuilderCheckbox {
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

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BuilderImage {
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

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BuilderPanel {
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

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BuilderText {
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

#[derive(Debug, Clone, PartialEq, Default)]
pub struct BuilderRadialSlider {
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

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BuilderSlider {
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

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BuilderList {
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

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BuilderTree {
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

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BuilderVideo {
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

/// Class for skin construction (`Builder` in `builder.hpp`).
#[derive(Debug, Clone)]
pub struct Builder {
    /// Data from the XML (`m_rData`).
    data: BuilderData,
    /// Path of the theme (`m_path`).
    path: String,
    /// Theme under construction (`m_pTheme`).
    theme: Option<Theme>,
    /// Registered color/skin constants (mirrors `Interpreter::getConstant`).
    constants: HashMap<String, String>,
    /// Resource search paths for fallback `"defaultfont"` / fonts.
    resource_paths: Vec<String>,
    /// Whether `get_file_path` checks filesystem existence via `Path::exists`.
    verify_files: bool,
}

impl Builder {
    /// Creates a new skin [`Builder`] for `data` rooted at `path`.
    pub fn new(data: BuilderData, path: impl Into<String>) -> Self {
        Self {
            data,
            path: path.into(),
            theme: None,
            constants: HashMap::new(),
            resource_paths: Vec::new(),
            verify_files: true,
        }
    }

    /// Configures whether [`Self::get_file_path`] verifies file existence on disk.
    pub fn with_verify_files(mut self, verify: bool) -> Self {
        self.verify_files = verify;
        self
    }

    /// Registers a constant value for `get_color` resolution.
    pub fn register_constant(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.constants.insert(name.into(), value.into());
    }

    /// Adds a fallback resource directory for font lookup.
    pub fn add_resource_path(&mut self, path: impl Into<String>) {
        self.resource_paths.push(path.into());
    }

    /// Returns the base theme path.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Returns a reference to the underlying XML [`BuilderData`].
    pub fn data(&self) -> &BuilderData {
        &self.data
    }

    /// Create a [`Theme`] object, ready to use (`Builder::build`).
    ///
    /// Processes object lists in the exact upstream construction order so
    /// dependencies (bitmaps -> fonts -> windows -> popups -> layouts -> panels ->
    /// controls -> menu items) resolve consistently.
    pub fn build(&mut self) -> VlcResult<Theme> {
        let mut theme = Theme::default();

        let themes = self.data.themes.clone();
        let ini_files = self.data.ini_files.clone();
        let bitmaps = self.data.bitmaps.clone();
        let sub_bitmaps = self.data.sub_bitmaps.clone();
        let bitmap_fonts = self.data.bitmap_fonts.clone();
        let fonts = self.data.fonts.clone();
        let windows = self.data.windows.clone();
        let popup_menus = self.data.popup_menus.clone();
        let layouts = self.data.layouts.clone();
        let panels = self.data.panels.clone();
        let anchors = self.data.anchors.clone();
        let buttons = self.data.buttons.clone();
        let checkboxes = self.data.checkboxes.clone();
        let images = self.data.images.clone();
        let texts = self.data.texts.clone();
        let radial_sliders = self.data.radial_sliders.clone();
        let sliders = self.data.sliders.clone();
        let lists = self.data.lists.clone();
        let trees = self.data.trees.clone();
        let videos = self.data.videos.clone();
        let menu_items = self.data.menu_items.clone();
        let menu_separators = self.data.menu_separators.clone();

        Self::add_objects(&themes, |item| self.add_theme(&mut theme, item));
        Self::add_objects(&ini_files, |item| self.add_ini_file(&mut theme, item));
        Self::add_objects(&bitmaps, |item| self.add_bitmap(&mut theme, item));
        Self::add_objects(&sub_bitmaps, |item| self.add_sub_bitmap(&mut theme, item));
        Self::add_objects(&bitmap_fonts, |item| self.add_bitmap_font(&mut theme, item));
        Self::add_objects(&fonts, |item| self.add_font(&mut theme, item));
        Self::add_objects(&windows, |item| Self::add_window(&mut theme, item));
        Self::add_objects(&popup_menus, |item| Self::add_popup_menu(&mut theme, item));
        Self::add_objects(&layouts, |item| Self::add_layout(&mut theme, item));
        Self::add_objects(&panels, |item| self.add_panel(&mut theme, item));
        Self::add_objects(&anchors, |item| self.add_anchor(&mut theme, item));
        Self::add_objects(&buttons, |item| self.add_button(&mut theme, item));
        Self::add_objects(&checkboxes, |item| self.add_checkbox(&mut theme, item));
        Self::add_objects(&images, |item| self.add_image(&mut theme, item));
        Self::add_objects(&texts, |item| self.add_text(&mut theme, item));
        Self::add_objects(&radial_sliders, |item| self.add_radial_slider(&mut theme, item));
        Self::add_objects(&sliders, |item| self.add_slider(&mut theme, item));
        Self::add_objects(&lists, |item| self.add_list(&mut theme, item));
        Self::add_objects(&trees, |item| self.add_tree(&mut theme, item));
        Self::add_objects(&videos, |item| self.add_video(&mut theme, item));
        Self::add_objects(&menu_items, |item| self.add_menu_item(&mut theme, item));
        Self::add_objects(&menu_separators, |item| self.add_menu_separator(&mut theme, item));

        self.theme = Some(theme.clone());
        Ok(theme)
    }

    /// Helper for `build()`, gluing slice elements to per-type builders (`Builder::add_objects`).
    fn add_objects<T>(list: &[T], mut add_fn: impl FnMut(&T)) {
        for item in list {
            add_fn(item);
        }
    }

    /// Parse an action tag and return a [`CmdGeneric`] (`Builder::parseAction`).
    pub fn parse_action(&self, action: &str) -> VlcResult<CmdGeneric> {
        let trimmed = action.trim();
        if trimmed.is_empty() || trimmed == "none" {
            return Ok(CmdGeneric::None);
        }

        let parts = split_action_statements(trimmed)?;
        if parts.len() == 1 {
            return parse_single_action(parts[0]);
        }

        let mut seq = Vec::with_capacity(parts.len());
        for part in parts {
            seq.push(parse_single_action(part)?);
        }
        Ok(CmdGeneric::Sequence(seq))
    }

    /// Compute the [`Position`] of a control (`Builder::makePosition`).
    #[allow(clippy::too_many_arguments)]
    pub fn make_position(
        &self,
        left_top: &str,
        right_bottom: &str,
        x_pos: i32,
        y_pos: i32,
        width: i32,
        height: i32,
        rect: &GenericRect,
        x_keep_ratio: bool,
        y_keep_ratio: bool,
    ) -> Position {
        let mut left = 0;
        let mut top = 0;
        let mut right = 0;
        let mut bottom = 0;
        let mut ref_left_top = RefCorner::LeftTop;
        let mut ref_right_bottom = RefCorner::LeftTop;

        let box_width = rect.width;
        let box_height = rect.height;

        match RefCorner::parse(left_top) {
            Some(RefCorner::LeftTop) => {
                left = x_pos;
                top = y_pos;
                ref_left_top = RefCorner::LeftTop;
            }
            Some(RefCorner::RightTop) => {
                left = x_pos - box_width + 1;
                top = y_pos;
                ref_left_top = RefCorner::RightTop;
            }
            Some(RefCorner::LeftBottom) => {
                left = x_pos;
                top = y_pos - box_height + 1;
                ref_left_top = RefCorner::LeftBottom;
            }
            Some(RefCorner::RightBottom) => {
                left = x_pos - box_width + 1;
                top = y_pos - box_height + 1;
                ref_left_top = RefCorner::RightBottom;
            }
            None => {}
        }

        match RefCorner::parse(right_bottom) {
            Some(RefCorner::LeftTop) => {
                right = x_pos + width - 1;
                bottom = y_pos + height - 1;
                ref_right_bottom = RefCorner::LeftTop;
            }
            Some(RefCorner::RightTop) => {
                right = x_pos + width - box_width;
                bottom = y_pos + height - 1;
                ref_right_bottom = RefCorner::RightTop;
            }
            Some(RefCorner::LeftBottom) => {
                right = x_pos + width - 1;
                bottom = y_pos + height - box_height;
                ref_right_bottom = RefCorner::LeftBottom;
            }
            Some(RefCorner::RightBottom) => {
                right = x_pos + width - box_width;
                bottom = y_pos + height - box_height;
                ref_right_bottom = RefCorner::RightBottom;
            }
            None => {}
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
            *rect,
            ref_left_top,
            ref_right_bottom,
            x_keep_ratio,
            y_keep_ratio,
        )
    }

    /// Build the full path of a file (`Builder::getFilePath`).
    ///
    /// Normalizes backslashes to the host separator. Returns an empty string if
    /// file verification is enabled and the target path does not exist.
    pub fn get_file_path(&self, file_name: &str) -> String {
        let mut normalized = file_name.replace('\\', "/");
        if MAIN_SEPARATOR_STR != "/" {
            normalized = normalized.replace('/', MAIN_SEPARATOR_STR);
        }

        let trimmed_base = self.path.trim_end_matches(['/', '\\']);
        let full_path = if trimmed_base.is_empty() {
            normalized
        } else {
            format!("{trimmed_base}{MAIN_SEPARATOR_STR}{normalized}")
        };

        if self.verify_files && !Path::new(&full_path).exists() {
            return String::new();
        }
        full_path
    }

    /// Get a font from its id (`Builder::getFont`), falling back to `"defaultfont"`
    /// in configured resource paths if needed.
    pub fn get_font(&mut self, font_id: &str) -> Option<&GenericFont> {
        let theme = self.theme.as_mut()?;
        Self::resolve_font_in_theme(theme, font_id, &self.resource_paths, self.verify_files);
        theme.fonts.get(font_id)
    }

    /// Function to parse `"points"` tags into a [`Bezier`] (`Builder::getPoints`).
    ///
    /// Expects comma-separated `(x,y)` integer pairs, e.g. `"(0,0),(50,0),(100,20)"`.
    pub fn get_points(&self, tag: &str) -> Option<Bezier> {
        let mut x_bez = Vec::new();
        let mut y_bez = Vec::new();
        let mut rest = tag;

        loop {
            let after_open = rest.strip_prefix('(')?;
            let comma_idx = after_open.find(',')?;
            let x_str = &after_open[..comma_idx];
            let x: i32 = x_str.trim().parse().ok()?;

            let after_comma = &after_open[comma_idx + 1..];
            let close_idx = after_comma.find(')')?;
            let y_str = &after_comma[..close_idx];
            let y: i32 = y_str.trim().parse().ok()?;

            x_bez.push(x as f32);
            y_bez.push(y as f32);

            rest = &after_comma[close_idx + 1..];
            if rest.is_empty() {
                break;
            }
            rest = rest.strip_prefix(',')?;
        }

        Bezier::new(x_bez, y_bez).ok()
    }

    /// Compute a 24-bit RGB color value (`Builder::getColor`), resolving registered
    /// constants first and parsing `#RRGGBB` hex colors.
    pub fn get_color(&self, val: &str) -> u32 {
        let resolved = self.constants.get(val).map(String::as_str).unwrap_or(val);
        convert_color(resolved)
    }

    fn resolve_font_in_theme(
        theme: &mut Theme,
        font_id: &str,
        resource_paths: &[String],
        verify_files: bool,
    ) {
        if theme.fonts.contains_key(font_id) || font_id != "defaultfont" {
            return;
        }

        for base in resource_paths {
            let candidate = format!(
                "{}{}fonts{}FreeSans.ttf",
                base.trim_end_matches(['/', '\\']),
                MAIN_SEPARATOR_STR,
                MAIN_SEPARATOR_STR
            );
            if !verify_files || Path::new(&candidate).exists() {
                theme.fonts.insert(
                    "defaultfont".to_owned(),
                    GenericFont {
                        id: "defaultfont".to_owned(),
                        file_path: candidate,
                        size: 12,
                        is_bitmap: false,
                        bitmap_type: None,
                    },
                );
                return;
            }
        }
        theme
            .errors
            .push("failed to open the default font".to_owned());
    }

    fn add_theme(&self, theme: &mut Theme, data: &BuilderTheme) {
        theme.magnet = data.magnet;
        theme.alpha = data.alpha;
        theme.move_alpha = data.move_alpha;
        Self::resolve_font_in_theme(
            theme,
            &data.tooltip_font,
            &self.resource_paths,
            self.verify_files,
        );
        if theme.fonts.contains_key(&data.tooltip_font) {
            theme.tooltip_font = Some(data.tooltip_font.clone());
        } else if !data.tooltip_font.is_empty() {
            theme
                .warnings
                .push(format!("invalid tooltip font: {}", data.tooltip_font));
        }
    }

    fn add_ini_file(&self, theme: &mut Theme, data: &BuilderIniFile) {
        let full_path = self.get_file_path(&data.file);
        if full_path.is_empty() {
            theme.errors.push(format!("missing file: {}", data.file));
            return;
        }
        theme.ini_files.push((data.id.clone(), full_path));
    }

    fn add_bitmap(&self, theme: &mut Theme, data: &BuilderBitmap) {
        let full_path = self.get_file_path(&data.file_name);
        if full_path.is_empty() {
            theme
                .errors
                .push(format!("missing file: {}", data.file_name));
            return;
        }
        theme.bitmaps.insert(
            data.id.clone(),
            ThemeBitmap {
                id: data.id.clone(),
                file_path: full_path,
                parent_id: None,
                x: 0,
                y: 0,
                width: 0,
                height: 0,
                alpha_color: data.alpha_color,
                nb_frames: data.nb_frames.max(1),
                fps: data.fps,
                nb_loops: data.nb_loops,
            },
        );
    }

    fn add_sub_bitmap(&self, theme: &mut Theme, data: &BuilderSubBitmap) {
        if theme.bitmaps.contains_key(&data.id) {
            theme
                .warnings
                .push(format!("bitmap {} already exists", data.id));
            return;
        }
        if data.parent == "none" || !theme.bitmaps.contains_key(&data.parent) {
            theme.errors.push(format!(
                "unknown parent bitmap id: {} for sub-bitmap {}",
                data.parent, data.id
            ));
            return;
        }
        if data.width <= 0 || data.height <= 0 {
            theme
                .warnings
                .push(format!("sub-bitmap {} ignored", data.id));
            return;
        }
        theme.bitmaps.insert(
            data.id.clone(),
            ThemeBitmap {
                id: data.id.clone(),
                file_path: String::new(),
                parent_id: Some(data.parent.clone()),
                x: data.x,
                y: data.y,
                width: data.width,
                height: data.height,
                alpha_color: 0,
                nb_frames: data.nb_frames.max(1),
                fps: data.fps,
                nb_loops: data.nb_loops,
            },
        );
    }

    fn add_bitmap_font(&self, theme: &mut Theme, data: &BuilderBitmapFont) {
        if theme.fonts.contains_key(&data.id) {
            theme
                .warnings
                .push(format!("font {} already exists", data.id));
            return;
        }
        let full_path = self.get_file_path(&data.file);
        if full_path.is_empty() {
            theme.errors.push(format!("missing file: {}", data.file));
            return;
        }
        theme.bitmaps.insert(
            data.id.clone(),
            ThemeBitmap {
                id: data.id.clone(),
                file_path: full_path.clone(),
                parent_id: None,
                x: 0,
                y: 0,
                width: 0,
                height: 0,
                alpha_color: 0,
                nb_frames: 1,
                fps: 0,
                nb_loops: 0,
            },
        );
        theme.fonts.insert(
            data.id.clone(),
            GenericFont {
                id: data.id.clone(),
                file_path: full_path,
                size: 0,
                is_bitmap: true,
                bitmap_type: Some(data.font_type.clone()),
            },
        );
    }

    fn add_font(&self, theme: &mut Theme, data: &BuilderFont) {
        let full_path = self.get_file_path(&data.font_file);
        if !full_path.is_empty() {
            theme.fonts.insert(
                data.id.clone(),
                GenericFont {
                    id: data.id.clone(),
                    file_path: full_path,
                    size: data.size,
                    is_bitmap: false,
                    bitmap_type: None,
                },
            );
            return;
        }

        for base in &self.resource_paths {
            let candidate = format!(
                "{}{}fonts{}{}",
                base.trim_end_matches(['/', '\\']),
                MAIN_SEPARATOR_STR,
                MAIN_SEPARATOR_STR,
                data.font_file
            );
            if !self.verify_files || Path::new(&candidate).exists() {
                theme.fonts.insert(
                    data.id.clone(),
                    GenericFont {
                        id: data.id.clone(),
                        file_path: candidate,
                        size: data.size,
                        is_bitmap: false,
                        bitmap_type: None,
                    },
                );
                return;
            }
        }

        theme
            .errors
            .push(format!("missing font file: {}", data.font_file));
    }

    fn add_popup_menu(theme: &mut Theme, data: &BuilderPopupMenu) {
        theme.popups.insert(
            data.id.clone(),
            ThemePopup {
                id: data.id.clone(),
                entries: Vec::new(),
            },
        );
    }

    fn add_menu_item(&self, theme: &mut Theme, data: &BuilderMenuItem) {
        if !theme.popups.contains_key(&data.popup_id) {
            theme
                .errors
                .push(format!("unknown popup id: {}", data.popup_id));
            return;
        }
        let Ok(command) = self.parse_action(&data.action) else {
            theme
                .errors
                .push(format!("invalid action: {}", data.action));
            return;
        };
        if let Some(popup) = theme.popup_mut(&data.popup_id) {
            popup.entries.push(PopupEntry::Item {
                label: data.label.clone(),
                command,
                pos: data.pos,
            });
        }
    }

    fn add_menu_separator(&self, theme: &mut Theme, data: &BuilderMenuSeparator) {
        if let Some(popup) = theme.popup_mut(&data.popup_id) {
            popup.entries.push(PopupEntry::Separator { pos: data.pos });
        } else {
            theme
                .errors
                .push(format!("unknown popup id: {}", data.popup_id));
        }
    }

    fn add_window(theme: &mut Theme, data: &BuilderWindow) {
        theme.windows.insert(
            data.id.clone(),
            ThemeWindow {
                id: data.id.clone(),
                x_pos: data.x_pos,
                y_pos: data.y_pos,
                visible: data.visible,
                drag_drop: data.drag_drop,
                play_on_drop: data.play_on_drop,
                is_fullscreen_controller: data.id == "fullscreenController",
            },
        );
    }

    fn add_layout(theme: &mut Theme, data: &BuilderLayout) {
        if !theme.windows.contains_key(&data.window_id) {
            theme
                .errors
                .push(format!("unknown window id: {}", data.window_id));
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

        theme.layouts.insert(
            data.id.clone(),
            ThemeLayout {
                id: data.id.clone(),
                window_id: data.window_id.clone(),
                rect: GenericRect::new(0, 0, data.width, data.height),
                min_width,
                max_width,
                min_height,
                max_height,
                anchors: Vec::new(),
                controls: Vec::new(),
            },
        );
    }

    fn add_anchor(&self, theme: &mut Theme, data: &BuilderAnchor) {
        let Some(layout_rect) = theme.layout(&data.layout_id).map(|l| l.rect) else {
            theme
                .errors
                .push(format!("unknown layout id: {}", data.layout_id));
            return;
        };
        let Some(curve) = self.get_points(&data.points) else {
            theme.errors.push(format!(
                "invalid format in tag points=\"{}\"",
                data.points
            ));
            return;
        };
        let pos = self.make_position(
            &data.left_top,
            &data.left_top,
            data.x_pos,
            data.y_pos,
            curve.width(),
            curve.height(),
            &layout_rect,
            false,
            false,
        );
        let curve_index = theme.curves.len();
        theme.curves.push(curve);
        if let Some(layout) = theme.layout_mut(&data.layout_id) {
            layout.anchors.push(ThemeAnchor {
                position: pos,
                range: data.range,
                priority: data.priority,
                curve_index,
            });
        }
    }

    fn add_button(&self, theme: &mut Theme, data: &BuilderButton) {
        let Some(bmp_up) = resolve_bitmap(theme, &data.up_id, true, &data.id).cloned() else {
            return;
        };
        let bmp_down = resolve_bitmap_or_fallback(theme, &data.down_id, &bmp_up, &data.id);
        let bmp_over = resolve_bitmap_or_fallback(theme, &data.over_id, &bmp_up, &data.id);
        let (Some(bmp_down), Some(bmp_over)) = (bmp_down, bmp_over) else {
            return;
        };

        if !theme.layouts.contains_key(&data.layout_id) {
            theme
                .errors
                .push(format!("unknown layout id: {}", data.layout_id));
            return;
        }
        let Ok(action) = self.parse_action(&data.action_id) else {
            theme
                .errors
                .push(format!("invalid action: {}", data.action_id));
            return;
        };

        check_bitmap_size(&bmp_down, &bmp_up, &data.id, &mut theme.errors);
        check_bitmap_size(&bmp_over, &bmp_up, &data.id, &mut theme.errors);

        let mut right_bottom = data.right_bottom.clone();
        check_resize_policy(
            &data.left_top,
            &mut right_bottom,
            data.x_keep_ratio,
            data.y_keep_ratio,
            &data.id,
            &mut theme.errors,
        );

        let Some(parent_rect) = resolve_box_rect(theme, &data.panel_id, &data.layout_id) else {
            return;
        };
        let pos = self.make_position(
            &data.left_top,
            &right_bottom,
            data.x_pos,
            data.y_pos,
            bmp_up.width,
            bmp_up.frame_height(),
            &parent_rect,
            data.x_keep_ratio,
            data.y_keep_ratio,
        );

        theme.controls.insert(
            data.id.clone(),
            ControlKind::Button {
                up_id: bmp_up.id,
                over_id: bmp_over.id,
                down_id: bmp_down.id,
                action,
                tooltip: data.tooltip.clone(),
                help: data.help.clone(),
                visible: data.visible.clone(),
            },
        );
        if let Some(layout) = theme.layout_mut(&data.layout_id) {
            layout.controls.push(LayoutControlRef {
                control_id: data.id.clone(),
                position: pos,
                layer: data.layer,
            });
        }
    }

    fn add_checkbox(&self, theme: &mut Theme, data: &BuilderCheckbox) {
        let Some(bmp_up1) = resolve_bitmap(theme, &data.up1_id, true, &data.id).cloned() else {
            return;
        };
        let Some(bmp_down1) = resolve_bitmap_or_fallback(theme, &data.down1_id, &bmp_up1, &data.id) else {
            return;
        };
        let Some(bmp_over1) = resolve_bitmap_or_fallback(theme, &data.over1_id, &bmp_up1, &data.id) else {
            return;
        };
        let Some(bmp_up2) = resolve_bitmap(theme, &data.up2_id, true, &data.id).cloned() else {
            return;
        };
        let Some(bmp_down2) = resolve_bitmap_or_fallback(theme, &data.down2_id, &bmp_up2, &data.id) else {
            return;
        };
        let Some(bmp_over2) = resolve_bitmap_or_fallback(theme, &data.over2_id, &bmp_up2, &data.id) else {
            return;
        };

        if !theme.layouts.contains_key(&data.layout_id) {
            theme
                .errors
                .push(format!("unknown layout id: {}", data.layout_id));
            return;
        }
        let Ok(action1) = self.parse_action(&data.action1) else {
            theme
                .errors
                .push(format!("invalid action: {}", data.action1));
            return;
        };
        let Ok(action2) = self.parse_action(&data.action2) else {
            theme
                .errors
                .push(format!("invalid action: {}", data.action2));
            return;
        };

        check_bitmap_size(&bmp_down1, &bmp_up1, &data.id, &mut theme.errors);
        check_bitmap_size(&bmp_over1, &bmp_up1, &data.id, &mut theme.errors);
        check_bitmap_size(&bmp_up2, &bmp_up1, &data.id, &mut theme.errors);
        check_bitmap_size(&bmp_down2, &bmp_up1, &data.id, &mut theme.errors);
        check_bitmap_size(&bmp_over2, &bmp_up1, &data.id, &mut theme.errors);

        let mut right_bottom = data.right_bottom.clone();
        check_resize_policy(
            &data.left_top,
            &mut right_bottom,
            data.x_keep_ratio,
            data.y_keep_ratio,
            &data.id,
            &mut theme.errors,
        );

        let Some(parent_rect) = resolve_box_rect(theme, &data.panel_id, &data.layout_id) else {
            return;
        };
        let pos = self.make_position(
            &data.left_top,
            &right_bottom,
            data.x_pos,
            data.y_pos,
            bmp_up1.width,
            bmp_up1.frame_height(),
            &parent_rect,
            data.x_keep_ratio,
            data.y_keep_ratio,
        );

        theme.controls.insert(
            data.id.clone(),
            ControlKind::Checkbox {
                up1_id: bmp_up1.id,
                over1_id: bmp_over1.id,
                down1_id: bmp_down1.id,
                up2_id: bmp_up2.id,
                over2_id: bmp_over2.id,
                down2_id: bmp_down2.id,
                action1,
                action2,
                tooltip1: data.tooltip1.clone(),
                tooltip2: data.tooltip2.clone(),
                state: data.state.clone(),
                help: data.help.clone(),
                visible: data.visible.clone(),
            },
        );
        if let Some(layout) = theme.layout_mut(&data.layout_id) {
            layout.controls.push(LayoutControlRef {
                control_id: data.id.clone(),
                position: pos,
                layer: data.layer,
            });
        }
    }

    fn add_image(&self, theme: &mut Theme, data: &BuilderImage) {
        let Some(bmp) = resolve_bitmap(theme, &data.bmp_id, true, &data.id).cloned() else {
            return;
        };
        if !theme.layouts.contains_key(&data.layout_id) {
            theme
                .errors
                .push(format!("unknown layout id: {}", data.layout_id));
            return;
        }
        if !theme.windows.contains_key(&data.window_id) {
            theme
                .errors
                .push(format!("unknown window id: {}", data.window_id));
            return;
        }
        let Ok(action2) = self.parse_action(&data.action2_id) else {
            theme
                .errors
                .push(format!("invalid action: {}", data.action2_id));
            return;
        };

        let width = if data.width > 0 { data.width } else { bmp.width };
        let height = if data.height > 0 { data.height } else { bmp.height };
        let Some(parent_rect) = resolve_box_rect(theme, &data.panel_id, &data.layout_id) else {
            return;
        };
        let pos = self.make_position(
            &data.left_top,
            &data.right_bottom,
            data.x_pos,
            data.y_pos,
            width,
            height,
            &parent_rect,
            data.x_keep_ratio,
            data.y_keep_ratio,
        );

        let wrapper_kind = match data.action_id.as_str() {
            "move" | "resizeS" | "resizeE" | "resizeSE" => Some(data.action_id.clone()),
            _ => None,
        };
        theme.controls.insert(
            data.id.clone(),
            ControlKind::Image {
                bmp_id: bmp.id,
                action2,
                resize: ImageResizeMode::parse(&data.resize),
                art: data.art,
                help: data.help.clone(),
                visible: data.visible.clone(),
                wrapper_kind,
            },
        );
        if let Some(layout) = theme.layout_mut(&data.layout_id) {
            layout.controls.push(LayoutControlRef {
                control_id: data.id.clone(),
                position: pos,
                layer: data.layer,
            });
        }
    }

    fn add_panel(&self, theme: &mut Theme, data: &BuilderPanel) {
        if !theme.layouts.contains_key(&data.layout_id) {
            theme
                .errors
                .push(format!("unknown layout id: {}", data.layout_id));
            return;
        }
        let Some(parent_rect) = resolve_box_rect(theme, &data.panel_id, &data.layout_id) else {
            return;
        };
        let pos = self.make_position(
            &data.left_top,
            &data.right_bottom,
            data.x_pos,
            data.y_pos,
            data.width,
            data.height,
            &parent_rect,
            data.x_keep_ratio,
            data.y_keep_ratio,
        );
        theme.positions.insert(data.id.clone(), pos);
    }

    fn add_text(&self, theme: &mut Theme, data: &BuilderText) {
        if !theme.layouts.contains_key(&data.layout_id) {
            theme
                .errors
                .push(format!("unknown layout id: {}", data.layout_id));
            return;
        }
        Self::resolve_font_in_theme(
            theme,
            &data.font_id,
            &self.resource_paths,
            self.verify_files,
        );
        let Some(font_size) = theme.fonts.get(&data.font_id).map(|f| f.size) else {
            theme
                .errors
                .push(format!("unknown font id: {}", data.font_id));
            return;
        };
        let Some(scrolling) = TextScrolling::parse(&data.scrolling) else {
            theme
                .errors
                .push(format!("invalid scrolling mode: {}", data.scrolling));
            return;
        };
        let Some(alignment) = TextAlignment::parse(&data.alignment) else {
            theme
                .errors
                .push(format!("invalid alignment: {}", data.alignment));
            return;
        };

        let Some(parent_rect) = resolve_box_rect(theme, &data.panel_id, &data.layout_id) else {
            return;
        };
        let pos = self.make_position(
            &data.left_top,
            &data.right_bottom,
            data.x_pos,
            data.y_pos,
            data.width,
            font_size,
            &parent_rect,
            data.x_keep_ratio,
            data.y_keep_ratio,
        );
        theme.controls.insert(
            data.id.clone(),
            ControlKind::Text {
                font_id: data.font_id.clone(),
                text: data.text.clone(),
                color: data.color,
                scrolling,
                alignment,
                focus: data.focus.clone(),
                help: data.help.clone(),
                visible: data.visible.clone(),
            },
        );
        if let Some(layout) = theme.layout_mut(&data.layout_id) {
            layout.controls.push(LayoutControlRef {
                control_id: data.id.clone(),
                position: pos,
                layer: data.layer,
            });
        }
    }

    fn add_radial_slider(&self, theme: &mut Theme, data: &BuilderRadialSlider) {
        let Some(seq) = resolve_bitmap(theme, &data.sequence, true, &data.id).cloned() else {
            return;
        };
        if !theme.layouts.contains_key(&data.layout_id) {
            theme
                .errors
                .push(format!("unknown layout id: {}", data.layout_id));
            return;
        }
        let Some(parent_rect) = resolve_box_rect(theme, &data.panel_id, &data.layout_id) else {
            return;
        };
        let pos = self.make_position(
            &data.left_top,
            &data.right_bottom,
            data.x_pos,
            data.y_pos,
            seq.width,
            seq.height / data.nb_images.max(1),
            &parent_rect,
            data.x_keep_ratio,
            data.y_keep_ratio,
        );
        theme.controls.insert(
            data.id.clone(),
            ControlKind::RadialSlider {
                sequence_id: seq.id,
                nb_images: data.nb_images,
                min_angle: data.min_angle,
                max_angle: data.max_angle,
                value: data.value.clone(),
                tooltip: data.tooltip.clone(),
                help: data.help.clone(),
                visible: data.visible.clone(),
            },
        );
        if let Some(layout) = theme.layout_mut(&data.layout_id) {
            layout.controls.push(LayoutControlRef {
                control_id: data.id.clone(),
                position: pos,
                layer: data.layer,
            });
        }
    }

    fn add_slider(&self, theme: &mut Theme, data: &BuilderSlider) {
        if data.image_id != "none" && !theme.bitmaps.contains_key(&data.image_id) {
            theme
                .errors
                .push(format!("unknown bitmap id: {}", data.image_id));
            return;
        }
        if !theme.layouts.contains_key(&data.layout_id) {
            theme
                .errors
                .push(format!("unknown layout id: {}", data.layout_id));
            return;
        }
        let Some(curve) = self.get_points(&data.points) else {
            theme.errors.push(format!(
                "invalid format in tag points=\"{}\"",
                data.points
            ));
            return;
        };
        let curve_width = curve.width();
        let curve_height = curve.height();
        let curve_index = theme.curves.len();
        theme.curves.push(curve);

        let width = if data.width > 0 { data.width } else { curve_width };
        let height = if data.height > 0 { data.height } else { curve_height };
        let Some(parent_rect) = resolve_box_rect(theme, &data.panel_id, &data.layout_id) else {
            return;
        };
        let pos = self.make_position(
            &data.left_top,
            &data.right_bottom,
            data.x_pos,
            data.y_pos,
            width,
            height,
            &parent_rect,
            data.x_keep_ratio,
            data.y_keep_ratio,
        );

        let bg_id = format!("{}_bg", data.id);
        theme.controls.insert(
            bg_id.clone(),
            ControlKind::SliderBg {
                curve_index,
                value: data.value.clone(),
                thickness: data.thickness,
                image_id: data.image_id.clone(),
                nb_horiz: data.nb_horiz,
                nb_vert: data.nb_vert,
                pad_horiz: data.pad_horiz,
                pad_vert: data.pad_vert,
                help: data.help.clone(),
                visible: data.visible.clone(),
            },
        );
        if let Some(layout) = theme.layout_mut(&data.layout_id) {
            layout.controls.push(LayoutControlRef {
                control_id: bg_id,
                position: pos.clone(),
                layer: data.layer,
            });
        }

        let Some(bmp_up) = resolve_bitmap(theme, &data.up_id, true, &data.id).cloned() else {
            return;
        };
        let Some(bmp_down) = resolve_bitmap_or_fallback(theme, &data.down_id, &bmp_up, &data.id) else {
            return;
        };
        let Some(bmp_over) = resolve_bitmap_or_fallback(theme, &data.over_id, &bmp_up, &data.id) else {
            return;
        };

        theme.controls.insert(
            data.id.clone(),
            ControlKind::SliderCursor {
                up_id: bmp_up.id,
                over_id: bmp_over.id,
                down_id: bmp_down.id,
                curve_index,
                value: data.value.clone(),
                tooltip: data.tooltip.clone(),
                help: data.help.clone(),
                visible: data.visible.clone(),
            },
        );
        if let Some(layout) = theme.layout_mut(&data.layout_id) {
            layout.controls.push(LayoutControlRef {
                control_id: data.id.clone(),
                position: pos,
                layer: data.layer,
            });
        }
    }

    fn add_list(&self, theme: &mut Theme, data: &BuilderList) {
        if data.bg_image_id != "none" && !theme.bitmaps.contains_key(&data.bg_image_id) {
            theme
                .errors
                .push(format!("unknown bitmap id: {}", data.bg_image_id));
            return;
        }
        if !theme.layouts.contains_key(&data.layout_id) {
            theme
                .errors
                .push(format!("unknown layout id: {}", data.layout_id));
            return;
        }
        Self::resolve_font_in_theme(
            theme,
            &data.font_id,
            &self.resource_paths,
            self.verify_files,
        );
        if !theme.fonts.contains_key(&data.font_id) {
            theme
                .errors
                .push(format!("unknown font id: {}", data.font_id));
            return;
        }
        let Some(parent_rect) = resolve_box_rect(theme, &data.panel_id, &data.layout_id) else {
            return;
        };
        let pos = self.make_position(
            &data.left_top,
            &data.right_bottom,
            data.x_pos,
            data.y_pos,
            data.width,
            data.height,
            &parent_rect,
            data.x_keep_ratio,
            data.y_keep_ratio,
        );
        theme.controls.insert(
            data.id.clone(),
            ControlKind::List {
                font_id: data.font_id.clone(),
                var: data.var.clone(),
                bg_image_id: data.bg_image_id.clone(),
                fg_color: self.get_color(&data.fg_color),
                play_color: self.get_color(&data.play_color),
                bg_color1: self.get_color(&data.bg_color1),
                bg_color2: self.get_color(&data.bg_color2),
                sel_color: self.get_color(&data.sel_color),
                help: data.help.clone(),
                visible: data.visible.clone(),
            },
        );
        if let Some(layout) = theme.layout_mut(&data.layout_id) {
            layout.controls.push(LayoutControlRef {
                control_id: data.id.clone(),
                position: pos,
                layer: data.layer,
            });
        }
    }

    fn add_tree(&self, theme: &mut Theme, data: &BuilderTree) {
        for bmp_id in [
            &data.bg_image_id,
            &data.item_image_id,
            &data.open_image_id,
            &data.closed_image_id,
        ] {
            if bmp_id != "none" && !theme.bitmaps.contains_key(bmp_id) {
                theme.errors.push(format!("unknown bitmap id: {bmp_id}"));
                return;
            }
        }
        if !theme.layouts.contains_key(&data.layout_id) {
            theme
                .errors
                .push(format!("unknown layout id: {}", data.layout_id));
            return;
        }
        Self::resolve_font_in_theme(
            theme,
            &data.font_id,
            &self.resource_paths,
            self.verify_files,
        );
        if !theme.fonts.contains_key(&data.font_id) {
            theme
                .errors
                .push(format!("unknown font id: {}", data.font_id));
            return;
        }
        let Some(parent_rect) = resolve_box_rect(theme, &data.panel_id, &data.layout_id) else {
            return;
        };
        let pos = self.make_position(
            &data.left_top,
            &data.right_bottom,
            data.x_pos,
            data.y_pos,
            data.width,
            data.height,
            &parent_rect,
            data.x_keep_ratio,
            data.y_keep_ratio,
        );
        theme.controls.insert(
            data.id.clone(),
            ControlKind::Tree {
                font_id: data.font_id.clone(),
                var: data.var.clone(),
                bg_image_id: data.bg_image_id.clone(),
                item_image_id: data.item_image_id.clone(),
                open_image_id: data.open_image_id.clone(),
                closed_image_id: data.closed_image_id.clone(),
                fg_color: self.get_color(&data.fg_color),
                play_color: self.get_color(&data.play_color),
                bg_color1: self.get_color(&data.bg_color1),
                bg_color2: self.get_color(&data.bg_color2),
                sel_color: self.get_color(&data.sel_color),
                flat: data.flat.clone(),
                help: data.help.clone(),
                visible: data.visible.clone(),
            },
        );
        if let Some(layout) = theme.layout_mut(&data.layout_id) {
            layout.controls.push(LayoutControlRef {
                control_id: data.id.clone(),
                position: pos,
                layer: data.layer,
            });
        }
    }

    fn add_video(&self, theme: &mut Theme, data: &BuilderVideo) {
        if !theme.layouts.contains_key(&data.layout_id) {
            theme
                .errors
                .push(format!("unknown layout id: {}", data.layout_id));
            return;
        }
        let mut auto_resize = data.auto_resize;
        if auto_resize
            && (data.x_keep_ratio
                || data.y_keep_ratio
                || !(data.left_top == "lefttop" && data.right_bottom == "rightbottom"))
        {
            theme
                .errors
                .push("video: resize policy and autoresize are not compatible".to_owned());
            auto_resize = false;
        }
        if !(data.width > 0 && data.height > 0) {
            theme.errors.push(format!(
                "pls, provide a valid size for the video control id: {} (dropping the video control)",
                data.id
            ));
            return;
        }

        let Some(parent_rect) = resolve_box_rect(theme, &data.panel_id, &data.layout_id) else {
            return;
        };
        let pos = self.make_position(
            &data.left_top,
            &data.right_bottom,
            data.x_pos,
            data.y_pos,
            data.width,
            data.height,
            &parent_rect,
            data.x_keep_ratio,
            data.y_keep_ratio,
        );
        theme.controls.insert(
            data.id.clone(),
            ControlKind::Video {
                auto_resize,
                help: data.help.clone(),
                visible: data.visible.clone(),
            },
        );
        if let Some(layout) = theme.layout_mut(&data.layout_id) {
            layout.controls.push(LayoutControlRef {
                control_id: data.id.clone(),
                position: pos,
                layer: data.layer,
            });
        }
    }
}

fn resolve_bitmap<'a>(
    theme: &'a mut Theme,
    id: &str,
    required: bool,
    owner_id: &str,
) -> Option<&'a ThemeBitmap> {
    if id == "none" {
        if required {
            theme
                .errors
                .push(format!("bitmap required for id: {owner_id}"));
        }
        return None;
    }
    if !theme.bitmaps.contains_key(id) {
        theme.errors.push(format!("unknown bitmap id: {id}"));
        return None;
    }
    theme.bitmaps.get(id)
}

fn resolve_bitmap_or_fallback(
    theme: &mut Theme,
    id: &str,
    fallback: &ThemeBitmap,
    owner_id: &str,
) -> Option<ThemeBitmap> {
    if id == "none" {
        return Some(fallback.clone());
    }
    resolve_bitmap(theme, id, false, owner_id).cloned()
}

fn check_bitmap_size(
    bmp: &ThemeBitmap,
    ref_bmp: &ThemeBitmap,
    id: &str,
    errors: &mut Vec<String>,
) {
    if bmp.id != ref_bmp.id
        && (bmp.width != ref_bmp.width || bmp.frame_height() != ref_bmp.frame_height())
    {
        errors.push(format!("pls, check bitmap sizes for id: {id}"));
    }
}

fn check_resize_policy(
    left_top: &str,
    right_bottom: &mut String,
    x_keep_ratio: bool,
    y_keep_ratio: bool,
    id: &str,
    errors: &mut Vec<String>,
) {
    if (!x_keep_ratio && left_top != right_bottom)
        || (!y_keep_ratio && left_top != right_bottom)
    {
        errors.push(format!("pls, check resize policy for id: {id}"));
        *right_bottom = left_top.to_owned();
    }
}

fn resolve_box_rect(theme: &mut Theme, panel_id: &str, layout_id: &str) -> Option<GenericRect> {
    if panel_id == "none" {
        return theme.layouts.get(layout_id).map(|l| l.rect);
    }
    match theme.positions.get(panel_id) {
        Some(pos) => Some(pos.to_rect()),
        None => {
            theme
                .errors
                .push(format!("parent panel could not be found: {panel_id}"));
            None
        }
    }
}

fn split_action_statements(action: &str) -> VlcResult<Vec<&str>> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (idx, ch) in action.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                if depth == 0 {
                    return Err(VlcError::InvalidArg(format!(
                        "unmatched ')' in action: {action}"
                    )));
                }
                depth -= 1;
            }
            ';' if depth == 0 => {
                let seg = action[start..idx].trim();
                if !seg.is_empty() {
                    parts.push(seg);
                }
                start = idx + 1;
            }
            _ => {}
        }
    }
    if depth != 0 {
        return Err(VlcError::InvalidArg(format!(
            "unclosed '(' in action: {action}"
        )));
    }
    let tail = action[start..].trim();
    if !tail.is_empty() {
        parts.push(tail);
    }
    if parts.is_empty() {
        return Err(VlcError::InvalidArg(format!("empty action: {action}")));
    }
    Ok(parts)
}

fn parse_single_action(stmt: &str) -> VlcResult<CmdGeneric> {
    if stmt == "none" {
        return Ok(CmdGeneric::None);
    }
    if let Some(open_idx) = stmt.find('(') {
        let Some(stripped) = stmt.strip_suffix(')') else {
            return Err(VlcError::InvalidArg(format!(
                "missing closing ')' in action: {stmt}"
            )));
        };
        let head = stripped[..open_idx].trim();
        let arg_str = stripped[open_idx + 1..].trim();
        let (target, method) = match head.split_once('.') {
            Some((t, m)) if !t.is_empty() && !m.is_empty() => (t.to_owned(), m.to_owned()),
            _ if !head.is_empty() => ("global".to_owned(), head.to_owned()),
            _ => {
                return Err(VlcError::InvalidArg(format!(
                    "missing command name in action: {stmt}"
                )));
            }
        };
        let args = if arg_str.is_empty() {
            Vec::new()
        } else {
            arg_str
                .split(',')
                .map(|s| s.trim().to_owned())
                .collect()
        };
        Ok(CmdGeneric::Call {
            target,
            method,
            args,
        })
    } else if let Some((target, method)) = stmt.split_once('.') {
        if target.is_empty() || method.is_empty() {
            return Err(VlcError::InvalidArg(format!(
                "invalid dotted action: {stmt}"
            )));
        }
        Ok(CmdGeneric::Call {
            target: target.trim().to_owned(),
            method: method.trim().to_owned(),
            args: Vec::new(),
        })
    } else {
        Ok(CmdGeneric::Call {
            target: "global".to_owned(),
            method: stmt.to_owned(),
            args: Vec::new(),
        })
    }
}

/// Converts a `#RRGGBB` hex string into a 24-bit RGB `u32` (`SkinParser::convertColor`).
pub fn convert_color(transcolor: &str) -> u32 {
    let hex = transcolor.trim().strip_prefix('#').unwrap_or(transcolor.trim());
    if hex.len() < 6 {
        return 0;
    }
    let Ok(r) = u32::from_str_radix(&hex[0..2], 16) else {
        return 0;
    };
    let Ok(g) = u32::from_str_radix(&hex[2..4], 16) else {
        return 0;
    };
    let Ok(b) = u32::from_str_radix(&hex[4..6], 16) else {
        return 0;
    };
    (r << 16) | (g << 8) | b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn make_position_computes_corners_and_keep_ratio() {
        let builder = Builder::new(BuilderData::default(), "/skins/default");
        let rect = GenericRect::new(0, 0, 200, 100);

        let pos_rt = builder.make_position(
            "righttop",
            "rightbottom",
            150,
            10,
            30,
            20,
            &rect,
            false,
            false,
        );
        assert_eq!(pos_rt.ref_left_top, RefCorner::RightTop);
        assert_eq!(pos_rt.ref_right_bottom, RefCorner::RightBottom);
        assert_eq!(pos_rt.left_in(&rect), 150);
        assert_eq!(pos_rt.top_in(&rect), 10);
        assert_eq!(pos_rt.right_in(&rect), 179);
        assert_eq!(pos_rt.bottom_in(&rect), 29);
        assert_eq!(pos_rt.width_in(&rect), 30);
        assert_eq!(pos_rt.height_in(&rect), 20);

        let pos_ratio = builder.make_position(
            "lefttop",
            "lefttop",
            50,
            20,
            100,
            60,
            &rect,
            true,
            true,
        );
        let wider_rect = GenericRect::new(0, 0, 300, 140);
        assert_eq!(pos_ratio.left_in(&wider_rect), 100);
        assert_eq!(pos_ratio.top_in(&wider_rect), 40);
    }

    #[test]
    fn get_points_parses_bezier_and_rejects_malformed() {
        let builder = Builder::new(BuilderData::default(), "/skins/default");
        let curve = builder
            .get_points("(0,0),(50,10),(100,20)")
            .expect("valid points tag");
        assert_eq!(curve.len(), 3);
        assert_eq!(curve.width(), 101);
        assert_eq!(curve.height(), 21);
        assert_eq!(curve.point_at(0.0), (0, 0));
        assert_eq!(curve.point_at(1.0), (100, 20));

        assert!(builder.get_points("(0,0),(10,20),").is_none());
        assert!(builder.get_points("0,0").is_none());
    }

    #[test]
    fn get_color_resolves_constants_and_hex() {
        let mut builder = Builder::new(BuilderData::default(), "/skins/default");
        builder.register_constant("accent", "#12AB34");
        assert_eq!(builder.get_color("#FF8040"), 0x00FF_8040);
        assert_eq!(builder.get_color("accent"), 0x0012_AB34);
        assert_eq!(builder.get_color("invalid"), 0);
    }

    #[test]
    fn parse_action_handles_none_calls_and_sequences() {
        let builder = Builder::new(BuilderData::default(), "/skins/default");
        assert_eq!(builder.parse_action("none").unwrap(), CmdGeneric::None);
        assert_eq!(
            builder.parse_action("vlc.play(); playlist.next(1, 2)").unwrap(),
            CmdGeneric::Sequence(vec![
                CmdGeneric::Call {
                    target: "vlc".to_owned(),
                    method: "play".to_owned(),
                    args: Vec::new(),
                },
                CmdGeneric::Call {
                    target: "playlist".to_owned(),
                    method: "next".to_owned(),
                    args: vec!["1".to_owned(), "2".to_owned()],
                },
            ])
        );
        assert!(builder.parse_action("vlc.play(").is_err());
    }

    #[test]
    fn build_constructs_complete_theme_in_memory() {
        let mut data = BuilderData::default();
        data.themes.push(BuilderTheme {
            tooltip_font: "defaultfont".to_owned(),
            magnet: 15,
            alpha: 255,
            move_alpha: 200,
        });
        data.bitmaps.push(BuilderBitmap {
            id: "btn_up".to_owned(),
            file_name: "images/btn.png".to_owned(),
            alpha_color: 0xFF00FF,
            nb_frames: 1,
            fps: 4,
            nb_loops: 0,
        });
        data.windows.push(BuilderWindow {
            id: "main".to_owned(),
            x_pos: 100,
            y_pos: 100,
            visible: true,
            drag_drop: true,
            play_on_drop: false,
            ..BuilderWindow::default()
        });
        data.layouts.push(BuilderLayout {
            id: "main_layout".to_owned(),
            width: 300,
            height: 200,
            min_width: -1,
            max_width: -1,
            min_height: -1,
            max_height: -1,
            window_id: "main".to_owned(),
        });
        data.buttons.push(BuilderButton {
            id: "play_btn".to_owned(),
            x_pos: 10,
            y_pos: 20,
            left_top: "lefttop".to_owned(),
            right_bottom: "lefttop".to_owned(),
            up_id: "btn_up".to_owned(),
            down_id: "none".to_owned(),
            over_id: "none".to_owned(),
            action_id: "vlc.play()".to_owned(),
            panel_id: "none".to_owned(),
            layout_id: "main_layout".to_owned(),
            window_id: "main".to_owned(),
            ..BuilderButton::default()
        });

        let mut builder = Builder::new(data, "/skins/demo").with_verify_files(false);
        builder.add_resource_path("/usr/share/vlc/skins2");
        let theme = builder.build().expect("theme should build");

        assert!(theme.errors.is_empty(), "unexpected errors: {:?}", theme.errors);
        assert_eq!(theme.magnet, 15);
        assert_eq!(theme.tooltip_font.as_deref(), Some("defaultfont"));
        assert!(theme.bitmap("btn_up").is_some());
        assert!(theme.controls.contains_key("play_btn"));
        assert_eq!(theme.layout("main_layout").unwrap().controls.len(), 1);
    }

    #[test]
    fn build_adds_panels_videos_and_menu_separators() {
        let mut data = BuilderData::default();
        data.windows.push(BuilderWindow {
            id: "main".to_owned(),
            visible: true,
            ..BuilderWindow::default()
        });
        data.layouts.push(BuilderLayout {
            id: "main_layout".to_owned(),
            width: 400,
            height: 300,
            min_width: -1,
            max_width: -1,
            min_height: -1,
            max_height: -1,
            window_id: "main".to_owned(),
        });
        data.panels.push(BuilderPanel {
            id: "video_panel".to_owned(),
            x_pos: 10,
            y_pos: 20,
            left_top: "lefttop".to_owned(),
            right_bottom: "rightbottom".to_owned(),
            width: 320,
            height: 240,
            window_id: "main".to_owned(),
            layout_id: "main_layout".to_owned(),
            panel_id: "none".to_owned(),
            ..BuilderPanel::default()
        });
        data.videos.push(BuilderVideo {
            id: "main_video".to_owned(),
            x_pos: 0,
            y_pos: 0,
            width: 320,
            height: 240,
            left_top: "lefttop".to_owned(),
            right_bottom: "rightbottom".to_owned(),
            auto_resize: true,
            window_id: "main".to_owned(),
            layout_id: "main_layout".to_owned(),
            panel_id: "video_panel".to_owned(),
            ..BuilderVideo::default()
        });
        data.popup_menus.push(BuilderPopupMenu {
            id: "ctx_menu".to_owned(),
        });
        data.menu_separators.push(BuilderMenuSeparator {
            pos: 1,
            popup_id: "ctx_menu".to_owned(),
        });

        let mut builder = Builder::new(data, "/skins/demo").with_verify_files(false);
        let theme = builder.build().expect("theme should build");

        assert!(theme.errors.is_empty(), "unexpected errors: {:?}", theme.errors);
        assert!(theme.position("video_panel").is_some());
        assert!(matches!(
            theme.controls.get("main_video"),
            Some(ControlKind::Video { auto_resize: true, .. })
        ));
        assert_eq!(
            theme.popup("ctx_menu").unwrap().entries,
            vec![PopupEntry::Separator { pos: 1 }]
        );
    }
}
