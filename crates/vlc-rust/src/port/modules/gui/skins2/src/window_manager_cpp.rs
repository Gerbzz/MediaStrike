//! Pure-Rust port of `videolan/vlc`: `modules/gui/skins2/src/window_manager.cpp`
//! (and companion interface declarations from `modules/gui/skins2/src/window_manager.hpp`).
//!
//! Copyright (C) 2003 the VideoLAN team
//! Upstream Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC licensing).

use std::collections::{BTreeMap, BTreeSet};

use crate::prelude::*;

/// Maximum sample steps along a Bezier anchor curve (`MAX_BEZIER_POINT` in `bezier.hpp`).
pub const MAX_BEZIER_POINT: usize = 1023;

/// Default tooltip show delay in milliseconds (500 ms in `WindowManager::createTooltip`).
pub const DEFAULT_TOOLTIP_DELAY_MS: i32 = 500;

/// Identifier for a registered `TopWindow` inside `WindowManager`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct WindowId(pub usize);

/// Identifier for a `GenericLayout` managed by `WindowManager`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct LayoutId(pub usize);

/// Identifier for an active `Popup` tracked by `WindowManager`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct PopupId(pub usize);

/// Direction of a resize operation (`WindowManager::Direction_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ResizeDirection {
    /// East (`kResizeE`).
    ResizeE,
    /// South-East (`kResizeSE`).
    ResizeSE,
    /// South (`kResizeS`).
    ResizeS,
    /// Reserved for internal use (`kNone`).
    #[default]
    None,
}

/// Reference corner for layout coordinates (`Position::Ref_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PositionRef {
    /// Relative to upper-left corner (`kLeftTop`).
    #[default]
    LeftTop,
    /// Relative to upper-right corner (`kRightTop`).
    RightTop,
    /// Relative to lower-left corner (`kLeftBottom`).
    LeftBottom,
    /// Relative to lower-right corner (`kRightBottom`).
    RightBottom,
}

/// Window role classification (`GenericWindow::WindowType_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowType {
    #[default]
    TopWindow,
    VoutWindow,
    FullscreenWindow,
    FscWindow,
}

/// Axis-aligned rectangle (`SkinsRect` from `utils/position.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct SkinsRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Default for SkinsRect {
    fn default() -> Self {
        Self::new(0, 0, 0, 0)
    }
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

    pub const fn from_xywh(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self {
            left,
            top,
            right: left + width,
            bottom: top + height,
        }
    }

    pub const fn left(self) -> i32 {
        self.left
    }

    pub const fn top(self) -> i32 {
        self.top
    }

    pub const fn right(self) -> i32 {
        self.right
    }

    pub const fn bottom(self) -> i32 {
        self.bottom
    }

    pub const fn width(self) -> i32 {
        self.right - self.left
    }

    pub const fn height(self) -> i32 {
        self.bottom - self.top
    }
}

/// Coordinate distinctiveness flag for `BezierCurve` sampling (`Bezier::Flag_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum BezierFlag {
    #[default]
    CoordsBoth,
    CoordsX,
    CoordsY,
}

/// Discretized Bezier curve used by window anchors (`Bezier` from `utils/bezier.cpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct BezierCurve {
    nb_ctrl_pt: usize,
    left_vect: Vec<i32>,
    top_vect: Vec<i32>,
    perc_vect: Vec<f32>,
}

impl BezierCurve {
    /// Construct a single-point anchor curve at `(x, y)`.
    pub fn from_point(x: i32, y: i32) -> Self {
        Self::new(&[x as f32], &[y as f32], BezierFlag::CoordsBoth)
    }

    /// Sample a Bezier curve from control-point abscissas and ordinates.
    pub fn new(abscissas: &[f32], ordinates: &[f32], flag: BezierFlag) -> Self {
        let count = abscissas.len().min(ordinates.len());
        if count == 0 {
            return Self {
                nb_ctrl_pt: 1,
                left_vect: vec![0, 0],
                top_vect: vec![0, 0],
                perc_vect: vec![0.0, 1.0],
            };
        }

        let ptx = &abscissas[..count];
        let pty = &ordinates[..count];

        let mut ft = Vec::with_capacity(count);
        ft.push(1.0_f32);
        for i in 1..count {
            ft.push((i as f32) * ft[i - 1]);
        }

        let (mut old_x, mut old_y) = Self::compute_point(ptx, pty, &ft, 0.0);
        let mut left_vect = vec![old_x];
        let mut top_vect = vec![old_y];
        let mut perc_vect = vec![0.0_f32];

        for j in 1..=MAX_BEZIER_POINT {
            let percentage = (j as f32) / (MAX_BEZIER_POINT as f32);
            let (cx, cy) = Self::compute_point(ptx, pty, &ft, percentage);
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
        } else if let Some(last) = perc_vect.last_mut() {
            *last = 1.0;
        }

        Self {
            nb_ctrl_pt: count,
            left_vect,
            top_vect,
            perc_vect,
        }
    }

    pub fn nb_ctrl_points(&self) -> usize {
        self.nb_ctrl_pt
    }

    pub fn nearest_percent(&self, x: i32, y: i32) -> f32 {
        let nearest = self.find_nearest_point(x, y);
        self.perc_vect[nearest]
    }

    pub fn min_dist(&self, x: i32, y: i32, x_scale: f32, y_scale: f32) -> f32 {
        let nearest = self.find_nearest_point(x, y);
        let x_dist = (x_scale as f64) * ((self.left_vect[nearest] - x) as f64);
        let y_dist = (y_scale as f64) * ((self.top_vect[nearest] - y) as f64);
        (x_dist * x_dist + y_dist * y_dist).sqrt() as f32
    }

    pub fn point(&self, t: f32) -> (i32, i32) {
        let mut ref_point = 0usize;
        let mut min_diff = (self.perc_vect[0] - t).abs();

        while ref_point < self.left_vect.len() {
            let diff = (self.perc_vect[ref_point] - t).abs();
            if diff <= min_diff {
                ref_point += 1;
                min_diff = diff;
            } else {
                break;
            }
        }

        let idx = ref_point.saturating_sub(1);
        (self.left_vect[idx], self.top_vect[idx])
    }

    fn find_nearest_point(&self, x: i32, y: i32) -> usize {
        let mut ref_point = 0usize;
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

    fn compute_point(ptx: &[f32], pty: &[f32], ft: &[f32], t: f32) -> (i32, i32) {
        let n = ptx.len() - 1;
        let mut x_pos = 0.0_f32;
        let mut y_pos = 0.0_f32;
        for i in 0..ptx.len() {
            let coeff = t.powi(i as i32)
                * (1.0 - t).powi((n - i) as i32)
                * (ft[n] / ft[i] / ft[n - i]);
            x_pos += ptx[i] * coeff;
            y_pos += pty[i] * coeff;
        }
        (x_pos.round() as i32, y_pos.round() as i32)
    }
}

/// Relative anchor position inside a `GenericLayout` (`Position` from `utils/position.hpp`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct AnchorPosition {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub ref_left_top: PositionRef,
    pub ref_right_bottom: PositionRef,
    pub x_keep_ratio: bool,
    pub y_keep_ratio: bool,
    x_ratio: f64,
    y_ratio: f64,
}

impl AnchorPosition {
    pub fn new(
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        container_width: i32,
        container_height: i32,
        ref_left_top: PositionRef,
        ref_right_bottom: PositionRef,
        x_keep_ratio: bool,
        y_keep_ratio: bool,
    ) -> Self {
        let x_ratio = if x_keep_ratio {
            let free_space = container_width - (right - left);
            if free_space != 0 {
                (left as f64) / (free_space as f64)
            } else {
                0.5
            }
        } else {
            0.0
        };

        let y_ratio = if y_keep_ratio {
            let free_space = container_height - (bottom - top);
            if free_space != 0 {
                (top as f64) / (free_space as f64)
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
        }
    }

    pub fn simple(left: i32, top: i32, ref_left_top: PositionRef) -> Self {
        Self::new(
            left,
            top,
            left,
            top,
            0,
            0,
            ref_left_top,
            ref_left_top,
            false,
            false,
        )
    }

    pub fn resolve_left(&self, layout_width: i32) -> i32 {
        if self.x_keep_ratio {
            let free_space = layout_width - (self.right - self.left);
            (self.x_ratio * (free_space as f64)) as i32
        } else {
            match self.ref_left_top {
                PositionRef::LeftTop | PositionRef::LeftBottom => self.left,
                PositionRef::RightTop | PositionRef::RightBottom => {
                    layout_width + self.left - 1
                }
            }
        }
    }

    pub fn resolve_top(&self, layout_height: i32) -> i32 {
        if self.y_keep_ratio {
            let free_space = layout_height - (self.bottom - self.top);
            (self.y_ratio * (free_space as f64)) as i32
        } else {
            match self.ref_left_top {
                PositionRef::LeftTop | PositionRef::RightTop => self.top,
                PositionRef::RightBottom | PositionRef::LeftBottom => {
                    layout_height + self.top - 1
                }
            }
        }
    }
}

/// Window anchor (`Anchor` from `src/anchor.cpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct Anchor {
    pub position: AnchorPosition,
    pub curve: BezierCurve,
    pub range: i32,
    pub priority: i32,
}

impl Anchor {
    pub fn new(position: AnchorPosition, curve: BezierCurve, range: i32, priority: i32) -> Self {
        Self {
            position,
            curve,
            range,
            priority,
        }
    }

    pub fn is_point(&self) -> bool {
        self.curve.nb_ctrl_points() == 1
    }

    pub fn x_pos_abs(&self, layout_rect: SkinsRect) -> i32 {
        self.position.resolve_left(layout_rect.width()) + layout_rect.left()
    }

    pub fn y_pos_abs(&self, layout_rect: SkinsRect) -> i32 {
        self.position.resolve_top(layout_rect.height()) + layout_rect.top()
    }

    /// Return true if `other` is currently hanged by `self` (`Anchor::isHanging`).
    pub fn is_hanging(
        &self,
        other: &Anchor,
        self_layout_rect: SkinsRect,
        other_layout_rect: SkinsRect,
    ) -> bool {
        if self.priority <= other.priority {
            return false;
        }

        let delta_x = self.x_pos_abs(self_layout_rect) - other.x_pos_abs(other_layout_rect);
        let delta_y = self.y_pos_abs(self_layout_rect) - other.y_pos_abs(other_layout_rect);

        (self.is_point() && other.curve.min_dist(delta_x, delta_y, 1.0, 1.0) == 0.0)
            || (other.is_point() && self.curve.min_dist(-delta_x, -delta_y, 1.0, 1.0) == 0.0)
    }

    /// Return true if `other`, moved by `(x_offset, y_offset)`, can snap onto `self`
    /// (`Anchor::canHang`), updating offsets to the snapped position.
    pub fn can_hang(
        &self,
        other: &Anchor,
        self_layout_rect: SkinsRect,
        other_layout_rect: SkinsRect,
        x_offset: &mut i32,
        y_offset: &mut i32,
    ) -> bool {
        let self_x = self.x_pos_abs(self_layout_rect);
        let self_y = self.y_pos_abs(self_layout_rect);
        let other_x = other.x_pos_abs(other_layout_rect);
        let other_y = other.y_pos_abs(other_layout_rect);

        let delta_x = self_x - (other_x + *x_offset);
        let delta_y = self_y - (other_y + *y_offset);

        if self.is_point()
            && other.curve.min_dist(delta_x, delta_y, 1.0, 1.0) < (self.range as f32)
        {
            let p = other.curve.nearest_percent(delta_x, delta_y);
            let (xx, yy) = other.curve.point(p);
            *x_offset = self_x - (other_x + xx);
            *y_offset = self_y - (other_y + yy);
            true
        } else if other.is_point()
            && self.curve.min_dist(-delta_x, -delta_y, 1.0, 1.0) < (self.range as f32)
        {
            let p = self.curve.nearest_percent(-delta_x, -delta_y);
            let (xx, yy) = self.curve.point(p);
            *x_offset = (self_x + xx) - other_x;
            *y_offset = (self_y + yy) - other_y;
            true
        } else {
            false
        }
    }
}

/// Layout model tracked by `WindowManager` (`GenericLayout`).
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutState {
    pub id: LayoutId,
    pub window: Option<WindowId>,
    pub width: i32,
    pub height: i32,
    pub min_width: i32,
    pub max_width: i32,
    pub min_height: i32,
    pub max_height: i32,
    pub anchors: Vec<Anchor>,
    pub refresh_count: u64,
}

impl LayoutState {
    pub fn new(
        id: LayoutId,
        width: i32,
        height: i32,
        min_width: i32,
        max_width: i32,
        min_height: i32,
        max_height: i32,
    ) -> Self {
        Self {
            id,
            window: None,
            width,
            height,
            min_width,
            max_width,
            min_height,
            max_height,
            anchors: Vec::new(),
            refresh_count: 0,
        }
    }

    pub fn add_anchor(&mut self, anchor: Anchor) {
        self.anchors.push(anchor);
    }

    pub fn resize(&mut self, width: i32, height: i32) {
        self.width = width;
        self.height = height;
    }

    pub fn refresh_all(&mut self) {
        self.refresh_count += 1;
    }
}

/// Top-level window model tracked by `WindowManager` (`TopWindow` / `GenericWindow`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowState {
    pub id: WindowId,
    pub window_type: WindowType,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub visible: bool,
    pub initial_visibility: bool,
    pub maximized: bool,
    pub on_top: bool,
    pub opacity: u8,
    pub raise_count: u64,
    pub active_layout: Option<LayoutId>,
}

impl WindowState {
    pub fn new(
        id: WindowId,
        left: i32,
        top: i32,
        width: i32,
        height: i32,
        initial_visibility: bool,
        window_type: WindowType,
    ) -> Self {
        Self {
            id,
            window_type,
            left,
            top,
            width,
            height,
            visible: false,
            initial_visibility,
            maximized: false,
            on_top: false,
            opacity: 255,
            raise_count: 0,
            active_layout: None,
        }
    }

    pub fn move_to(&mut self, left: i32, top: i32) {
        self.left = left;
        self.top = top;
    }

    pub fn resize(&mut self, width: i32, height: i32) {
        self.width = width;
        self.height = height;
    }

    pub fn show(&mut self) {
        self.visible = true;
    }

    pub fn inner_show(&mut self) {
        self.visible = true;
    }

    pub fn hide(&mut self) {
        self.visible = false;
    }

    pub fn raise(&mut self) {
        self.raise_count += 1;
    }

    pub fn set_opacity(&mut self, value: u8) {
        self.opacity = value;
    }

    pub fn toggle_on_top(&mut self, on_top: bool) {
        self.on_top = on_top;
    }

    pub fn rect(&self) -> SkinsRect {
        SkinsRect::from_xywh(self.left, self.top, self.width, self.height)
    }
}

/// Tooltip window state created by `WindowManager::createTooltip`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TooltipState {
    pub font_name: String,
    pub delay_ms: i32,
    pub visible: bool,
}

impl TooltipState {
    pub fn new(font_name: impl Into<String>, delay_ms: i32) -> Self {
        Self {
            font_name: font_name.into(),
            delay_ms,
            visible: false,
        }
    }

    pub fn show(&mut self) {
        self.visible = true;
    }

    pub fn hide(&mut self) {
        self.visible = false;
    }
}

/// Configuration variables read by `WindowManager::WindowManager`.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowManagerConfig {
    /// Mirrors `var_InheritBool( pIntf, "skins2-transparency" )`.
    pub skins2_transparency: bool,
    /// Mirrors `config_FindConfig( "qt-opacity" )` / `var_InheritFloat( pIntf, "qt-opacity" )`.
    pub qt_opacity: Option<f32>,
}

impl Default for WindowManagerConfig {
    fn default() -> Self {
        Self {
            skins2_transparency: false,
            qt_opacity: None,
        }
    }
}

/// OS / LibVLC environment hooks required by `WindowManager`.
pub trait WindowSystemHost {
    /// Equivalent to `OSFactory::instance(getIntf())->getWorkArea(window)`.
    fn work_area(&self, window: &WindowState) -> SkinsRect;

    /// Equivalent to `msg_Warn(getIntf(), ...)`.
    fn warn(&mut self, message: &str);

    /// Equivalent to `libvlc_Quit(vlc_object_instance(getIntf()))`.
    fn quit(&mut self);
}

/// Default headless `WindowSystemHost` implementation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadlessWindowHost {
    pub default_work_area: SkinsRect,
    pub warnings: Vec<String>,
    pub quit_requested: bool,
}

impl Default for HeadlessWindowHost {
    fn default() -> Self {
        Self {
            default_work_area: SkinsRect::new(0, 0, 1920, 1080),
            warnings: Vec::new(),
            quit_requested: false,
        }
    }
}

impl HeadlessWindowHost {
    pub fn with_work_area(work_area: SkinsRect) -> Self {
        Self {
            default_work_area: work_area,
            warnings: Vec::new(),
            quit_requested: false,
        }
    }
}

impl WindowSystemHost for HeadlessWindowHost {
    fn work_area(&self, _window: &WindowState) -> SkinsRect {
        self.default_work_area
    }

    fn warn(&mut self, message: &str) {
        self.warnings.push(message.to_owned());
    }

    fn quit(&mut self) {
        self.quit_requested = true;
    }
}

/// Window manager for skin windows (`WindowManager` in `window_manager.cpp`).
pub struct WindowManager<H: WindowSystemHost = HeadlessWindowHost> {
    /// Host callbacks (work area, warnings, quit).
    host: H,
    /// Registry of windows owned/managed by this window manager.
    windows: BTreeMap<WindowId, WindowState>,
    /// Registry of layouts associated with managed windows.
    layouts: BTreeMap<LayoutId, LayoutState>,
    /// Graph of directly anchored windows (`m_dependencies`).
    dependencies: BTreeMap<WindowId, BTreeSet<WindowId>>,
    /// Set of all registered windows (`m_allWindows`).
    all_windows: BTreeSet<WindowId>,
    /// Windows that were visible when `save_visibility()` was last called (`m_savedWindows`).
    saved_windows: BTreeSet<WindowId>,
    /// Moving windows updated at every `start_move()` / `start_resize()` (`m_movingWindows`).
    moving_windows: BTreeSet<WindowId>,
    /// Windows moving on east-edge resize (`m_resizeMovingE`).
    resize_moving_e: BTreeSet<WindowId>,
    /// Windows moving on south-edge resize (`m_resizeMovingS`).
    resize_moving_s: BTreeSet<WindowId>,
    /// Windows moving on south-east resize (`m_resizeMovingSE`).
    resize_moving_se: BTreeSet<WindowId>,
    /// Whether windows are currently on top (`m_cVarOnTop` / `"vlc.isOnTop"`).
    var_on_top: bool,
    /// Magnetism of screen edges (`m_magnet`).
    magnet: i32,
    /// Alpha value of static windows (`m_alpha`).
    alpha: i32,
    /// Alpha value of moving windows (`m_moveAlpha`).
    move_alpha: i32,
    /// Transparency enabled by user (`m_opacityEnabled`).
    opacity_enabled: bool,
    /// Opacity override from `qt-opacity` (`m_opacity`).
    opacity: i32,
    /// Current resize direction (`m_direction`).
    direction: ResizeDirection,
    /// Saved bounds of the last maximized window (`m_maximizeRect`).
    maximize_rect: SkinsRect,
    /// Tooltip window (`m_pTooltip`).
    tooltip: Option<TooltipState>,
    /// Active popup, if any (`m_pPopup`).
    active_popup: Option<PopupId>,
}

impl WindowManager<HeadlessWindowHost> {
    /// Construct a `WindowManager` with a default `HeadlessWindowHost`.
    pub fn new(config: WindowManagerConfig) -> Self {
        Self::with_host(config, HeadlessWindowHost::default())
    }
}

impl<H: WindowSystemHost> WindowManager<H> {
    /// Construct a `WindowManager` mirroring `WindowManager::WindowManager`.
    pub fn with_host(config: WindowManagerConfig, host: H) -> Self {
        let opacity = match config.qt_opacity {
            Some(qt_op) => (255.0_f32 * qt_op) as i32,
            None => 255,
        };

        Self {
            host,
            windows: BTreeMap::new(),
            layouts: BTreeMap::new(),
            dependencies: BTreeMap::new(),
            all_windows: BTreeSet::new(),
            saved_windows: BTreeSet::new(),
            moving_windows: BTreeSet::new(),
            resize_moving_e: BTreeSet::new(),
            resize_moving_s: BTreeSet::new(),
            resize_moving_se: BTreeSet::new(),
            var_on_top: false,
            magnet: 0,
            alpha: 255,
            move_alpha: 255,
            opacity_enabled: config.skins2_transparency,
            opacity,
            direction: ResizeDirection::None,
            maximize_rect: SkinsRect::new(0, 0, 50, 50),
            tooltip: None,
            active_popup: None,
        }
    }

    pub fn host(&self) -> &H {
        &self.host
    }

    pub fn host_mut(&mut self) -> &mut H {
        &mut self.host
    }

    /// Insert or update a `WindowState` record in the manager's backing store.
    pub fn insert_window_state(&mut self, window: WindowState) {
        self.windows.insert(window.id, window);
    }

    /// Insert or update a `LayoutState` record in the manager's backing store.
    pub fn insert_layout_state(&mut self, layout: LayoutState) {
        self.layouts.insert(layout.id, layout);
    }

    pub fn window(&self, id: WindowId) -> VlcResult<&WindowState> {
        self.windows.get(&id).ok_or(VlcError::NoObj)
    }

    pub fn window_mut(&mut self, id: WindowId) -> VlcResult<&mut WindowState> {
        self.windows.get_mut(&id).ok_or(VlcError::NoObj)
    }

    pub fn layout(&self, id: LayoutId) -> VlcResult<&LayoutState> {
        self.layouts.get(&id).ok_or(VlcError::NoObj)
    }

    pub fn layout_mut(&mut self, id: LayoutId) -> VlcResult<&mut LayoutState> {
        self.layouts.get_mut(&id).ok_or(VlcError::NoObj)
    }

    /// Add a window to the set of known windows (`WindowManager::registerWindow`).
    pub fn register_window(&mut self, window_id: WindowId) {
        self.all_windows.insert(window_id);
    }

    /// Remove a previously registered window (`WindowManager::unregisterWindow`).
    pub fn unregister_window(&mut self, window_id: WindowId) {
        self.all_windows.remove(&window_id);
        self.moving_windows.remove(&window_id);
        self.dependencies.remove(&window_id);
    }

    /// Initiate a move for `window_id` (`WindowManager::startMove`).
    pub fn start_move(&mut self, window_id: WindowId) {
        self.moving_windows.clear();
        let mut moving = BTreeSet::new();
        self.build_depend_set(&mut moving, window_id);
        self.moving_windows = moving;

        if self.is_opacity_needed() {
            let move_alpha = self.move_alpha.clamp(0, 255) as u8;
            for win_id in &self.moving_windows {
                if let Some(win) = self.windows.get_mut(win_id) {
                    win.set_opacity(move_alpha);
                }
            }
        }
    }

    /// End the current move and rebuild anchor dependencies (`WindowManager::stopMove`).
    pub fn stop_move(&mut self) {
        if self.is_opacity_needed() {
            let alpha = self.alpha.clamp(0, 255) as u8;
            for win_id in &self.moving_windows {
                if let Some(win) = self.windows.get_mut(win_id) {
                    win.set_opacity(alpha);
                }
            }
        }

        self.dependencies.clear();

        let all_ids: Vec<WindowId> = self.all_windows.iter().copied().collect();
        for (i, &win1_id) in all_ids.iter().enumerate() {
            let Some((rect1, anc1_list)) = self.window_layout_snapshot(win1_id) else {
                continue;
            };

            for &win2_id in all_ids.iter().skip(i) {
                if win2_id == win1_id {
                    continue;
                }
                let Some((rect2, anc2_list)) = self.window_layout_snapshot(win2_id) else {
                    continue;
                };

                for anc1 in &anc1_list {
                    for anc2 in &anc2_list {
                        if anc1.is_hanging(anc2, rect1, rect2) {
                            self.dependencies.entry(win1_id).or_default().insert(win2_id);
                        } else if anc2.is_hanging(anc1, rect2, rect1) {
                            self.dependencies.entry(win2_id).or_default().insert(win1_id);
                        }
                    }
                }
            }
        }
    }

    /// Move `window_id` to `(left, top)` and all anchored windows (`WindowManager::move`).
    pub fn move_window(&mut self, window_id: WindowId, left: i32, top: i32) {
        let Some((cur_left, cur_top)) = self.windows.get(&window_id).map(|w| (w.left, w.top))
        else {
            return;
        };

        let mut x_offset = left - cur_left;
        let mut y_offset = top - cur_top;

        self.check_anchors(window_id, &mut x_offset, &mut y_offset);

        for win_id in &self.moving_windows {
            if let Some(win) = self.windows.get_mut(win_id) {
                let new_left = win.left + x_offset;
                let new_top = win.top + y_offset;
                win.move_to(new_left, new_top);
            }
        }
    }

    /// Initiate a resize for `layout_id` (`WindowManager::startResize`).
    pub fn start_resize(&mut self, layout_id: LayoutId, direction: ResizeDirection) {
        self.direction = direction;

        self.resize_moving_e.clear();
        self.resize_moving_s.clear();
        self.resize_moving_se.clear();

        let Some(layout_win_id) = self.layouts.get(&layout_id).and_then(|l| l.window) else {
            self.moving_windows.clear();
            return;
        };
        let Some((rect1, anc1_list)) = self.window_layout_snapshot_by_layout(layout_win_id, layout_id)
        else {
            self.moving_windows.clear();
            return;
        };

        let deps: Vec<WindowId> = self
            .dependencies
            .get(&layout_win_id)
            .map(|s| s.iter().copied().collect())
            .unwrap_or_default();

        let mut move_e = BTreeSet::new();
        let mut move_s = BTreeSet::new();
        let mut move_se = BTreeSet::new();

        for dep_win_id in deps {
            let Some((rect2, anc2_list)) = self.window_layout_snapshot(dep_win_id) else {
                continue;
            };
            for anc1 in &anc1_list {
                for anc2 in &anc2_list {
                    if anc1.is_hanging(anc2, rect1, rect2) {
                        match anc1.position.ref_left_top {
                            PositionRef::RightTop => self.build_depend_set(&mut move_e, dep_win_id),
                            PositionRef::LeftBottom => self.build_depend_set(&mut move_s, dep_win_id),
                            PositionRef::RightBottom => {
                                self.build_depend_set(&mut move_se, dep_win_id)
                            }
                            PositionRef::LeftTop => {}
                        }
                        break;
                    }
                }
            }
        }

        self.resize_moving_e = move_e;
        self.resize_moving_s = move_s;
        self.resize_moving_se = move_se;

        self.moving_windows.clear();
        self.moving_windows.insert(layout_win_id);
        self.moving_windows.extend(self.resize_moving_e.iter().copied());
        self.moving_windows.extend(self.resize_moving_s.iter().copied());
        self.moving_windows.extend(self.resize_moving_se.iter().copied());
    }

    /// End the current resize (`WindowManager::stopResize`).
    pub fn stop_resize(&mut self) {
        self.stop_move();
    }

    /// Resize `layout_id` to `(width, height)` and update anchored windows (`WindowManager::resize`).
    pub fn resize(&mut self, layout_id: LayoutId, width: i32, height: i32) {
        let Some((
            layout_win_id,
            cur_width,
            cur_height,
            min_width,
            max_width,
            min_height,
            max_height,
        )) = self.layouts.get(&layout_id).and_then(|l| {
            l.window.map(|w| {
                (
                    w,
                    l.width,
                    l.height,
                    l.min_width,
                    l.max_width,
                    l.min_height,
                    l.max_height,
                )
            })
        })
        else {
            return;
        };

        let mut x_offset = width - cur_width;
        let mut y_offset = height - cur_height;

        self.check_anchors(layout_win_id, &mut x_offset, &mut y_offset);
        if self.direction == ResizeDirection::ResizeS {
            x_offset = 0;
        }
        if self.direction == ResizeDirection::ResizeE {
            y_offset = 0;
        }

        let mut new_width = cur_width + x_offset;
        let mut new_height = cur_height + y_offset;

        if new_width < min_width {
            new_width = min_width;
        }
        if new_width > max_width {
            new_width = max_width;
        }
        if new_height < min_height {
            new_height = min_height;
        }
        if new_height > max_height {
            new_height = max_height;
        }

        if new_width == cur_width && new_height == cur_height {
            return;
        }

        let x_new_offset = new_width - cur_width;
        let y_new_offset = new_height - cur_height;

        if let Some(win) = self.windows.get_mut(&layout_win_id) {
            win.resize(new_width, new_height);
        }
        if let Some(layout) = self.layouts.get_mut(&layout_id) {
            layout.resize(new_width, new_height);
            layout.refresh_all();
        }

        if matches!(
            self.direction,
            ResizeDirection::ResizeE | ResizeDirection::ResizeSE
        ) {
            for win_id in &self.resize_moving_e {
                if let Some(win) = self.windows.get_mut(win_id) {
                    let l = win.left + x_new_offset;
                    let t = win.top;
                    win.move_to(l, t);
                }
            }
        }
        if matches!(
            self.direction,
            ResizeDirection::ResizeS | ResizeDirection::ResizeSE
        ) {
            for win_id in &self.resize_moving_s {
                if let Some(win) = self.windows.get_mut(win_id) {
                    let l = win.left;
                    let t = win.top + y_new_offset;
                    win.move_to(l, t);
                }
            }
        }
        if matches!(
            self.direction,
            ResizeDirection::ResizeE | ResizeDirection::ResizeS | ResizeDirection::ResizeSE
        ) {
            for win_id in &self.resize_moving_se {
                if let Some(win) = self.windows.get_mut(win_id) {
                    let l = win.left + x_new_offset;
                    let t = win.top + y_new_offset;
                    win.move_to(l, t);
                }
            }
        }
    }

    /// Maximize `window_id` to its screen work area (`WindowManager::maximize`).
    pub fn maximize(&mut self, window_id: WindowId) {
        let Some((rect, work_area, active_layout)) = self.windows.get(&window_id).map(|w| {
            (
                SkinsRect::new(w.left, w.top, w.left + w.width, w.top + w.height),
                self.host.work_area(w),
                w.active_layout,
            )
        }) else {
            return;
        };

        self.maximize_rect = rect;

        self.start_move(window_id);
        self.move_window(window_id, work_area.left(), work_area.top());
        self.stop_move();

        if let Some(layout_id) = active_layout {
            self.start_resize(layout_id, ResizeDirection::ResizeSE);
            self.resize(layout_id, work_area.width(), work_area.height());
            self.stop_resize();
        }

        if let Some(win) = self.windows.get_mut(&window_id) {
            win.maximized = true;
        }
    }

    /// Restore `window_id` from maximized bounds (`WindowManager::unmaximize`).
    pub fn unmaximize(&mut self, window_id: WindowId) {
        let Some(active_layout) = self.windows.get(&window_id).and_then(|w| w.active_layout)
        else {
            return;
        };

        let restore_rect = self.maximize_rect;
        self.start_resize(active_layout, ResizeDirection::ResizeSE);
        self.resize(active_layout, restore_rect.width(), restore_rect.height());
        self.stop_resize();

        self.start_move(window_id);
        self.move_window(window_id, restore_rect.left(), restore_rect.top());
        self.stop_move();

        if let Some(win) = self.windows.get_mut(&window_id) {
            win.maximized = false;
        }
    }

    /// Synchronize all windows with their visibility flag (`WindowManager::synchVisibility`).
    pub fn synch_visibility(&mut self) {
        let ids: Vec<WindowId> = self.all_windows.iter().copied().collect();
        for win_id in ids {
            if let Some(win) = self.windows.get_mut(&win_id) {
                if win.visible {
                    win.inner_show();
                }
            }
        }
    }

    /// Save the currently visible windows (`WindowManager::saveVisibility`).
    pub fn save_visibility(&mut self) {
        self.saved_windows.clear();
        for &win_id in &self.all_windows {
            if let Some(win) = self.windows.get(&win_id) {
                if win.visible {
                    self.saved_windows.insert(win_id);
                }
            }
        }
    }

    /// Restore visibility of previously saved windows (`WindowManager::restoreVisibility`).
    pub fn restore_visibility(&mut self) {
        if self.saved_windows.is_empty() {
            self.host.warn("restoring visibility for no window");
        }

        let ids: Vec<WindowId> = self.saved_windows.iter().copied().collect();
        for win_id in ids {
            if let Some(win) = self.windows.get_mut(&win_id) {
                win.show();
            }
        }
    }

    /// Raise all registered windows (`WindowManager::raiseAll`).
    pub fn raise_all(&mut self) {
        let ids: Vec<WindowId> = self.all_windows.iter().copied().collect();
        for win_id in ids {
            if let Some(win) = self.windows.get_mut(&win_id) {
                win.raise();
            }
        }
    }

    /// Show all registered windows (`WindowManager::showAll`).
    pub fn show_all(&mut self, first_time: bool) {
        let ids: Vec<WindowId> = self.all_windows.iter().copied().collect();
        for win_id in ids {
            if let Some(win) = self.windows.get_mut(&win_id) {
                if win.initial_visibility || !first_time {
                    win.show();
                }
            }
        }
    }

    /// Raise a single window (`WindowManager::raise`).
    pub fn raise(&mut self, window_id: WindowId) {
        if let Some(win) = self.windows.get_mut(&window_id) {
            win.raise();
        }
    }

    /// Show a single window, applying opacity if enabled (`WindowManager::show`).
    pub fn show(&mut self, window_id: WindowId) {
        let apply_opacity = self.is_opacity_needed();
        let alpha = self.alpha.clamp(0, 255) as u8;
        if let Some(win) = self.windows.get_mut(&window_id) {
            if apply_opacity {
                win.set_opacity(alpha);
            }
            win.show();
        }
    }

    /// Hide a single window (`WindowManager::hide`).
    pub fn hide(&mut self, window_id: WindowId) {
        if let Some(win) = self.windows.get_mut(&window_id) {
            win.hide();
        }
    }

    /// Hide all registered windows (`WindowManager::hideAll`).
    pub fn hide_all(&mut self) {
        let ids: Vec<WindowId> = self.all_windows.iter().copied().collect();
        for win_id in ids {
            if let Some(win) = self.windows.get_mut(&win_id) {
                win.hide();
            }
        }
    }

    /// Set/unset all windows on top (`WindowManager::setOnTop`).
    pub fn set_on_top(&mut self, on_top: bool) {
        self.var_on_top = on_top;
        let ids: Vec<WindowId> = self.all_windows.iter().copied().collect();
        for win_id in ids {
            if let Some(win) = self.windows.get_mut(&win_id) {
                win.toggle_on_top(on_top);
            }
        }
    }

    /// Toggle all windows on top (`WindowManager::toggleOnTop`).
    pub fn toggle_on_top(&mut self) {
        let next = !self.var_on_top;
        self.set_on_top(next);
    }

    /// Read `"vlc.isOnTop"` boolean state as a `VlcValue`.
    pub fn on_top_var(&self) -> VlcValue {
        VlcValue::Bool(self.var_on_top)
    }

    /// Set edge magnetism radius (`WindowManager::setMagnetValue`).
    pub fn set_magnet_value(&mut self, magnet: i32) {
        self.magnet = magnet;
    }

    pub fn magnet_value(&self) -> i32 {
        self.magnet
    }

    /// Set alpha value of static windows (`WindowManager::setAlphaValue`).
    pub fn set_alpha_value(&mut self, alpha: i32) {
        self.alpha = if self.opacity != 255 {
            self.opacity
        } else {
            alpha
        };
    }

    pub fn alpha_value(&self) -> i32 {
        self.alpha
    }

    /// Set alpha value of moving windows (`WindowManager::setMoveAlphaValue`).
    pub fn set_move_alpha_value(&mut self, move_alpha: i32) {
        self.move_alpha = if self.opacity != 255 {
            self.opacity
        } else {
            move_alpha
        };
    }

    pub fn move_alpha_value(&self) -> i32 {
        self.move_alpha
    }

    /// Whether opacity updates are needed (`WindowManager::isOpacityNeeded`).
    pub fn is_opacity_needed(&self) -> bool {
        self.opacity_enabled && (self.alpha != 255 || self.move_alpha != 255)
    }

    /// Create the tooltip window (`WindowManager::createTooltip`).
    pub fn create_tooltip(&mut self, tip_font: impl Into<String>) {
        if self.tooltip.is_none() {
            self.tooltip = Some(TooltipState::new(tip_font, DEFAULT_TOOLTIP_DELAY_MS));
        } else {
            self.host.warn("tooltip already created!");
        }
    }

    pub fn tooltip(&self) -> Option<&TooltipState> {
        self.tooltip.as_ref()
    }

    /// Show the tooltip window (`WindowManager::showTooltip`).
    pub fn show_tooltip(&mut self) {
        if let Some(tooltip) = self.tooltip.as_mut() {
            tooltip.show();
        }
    }

    /// Hide the tooltip window (`WindowManager::hideTooltip`).
    pub fn hide_tooltip(&mut self) {
        if let Some(tooltip) = self.tooltip.as_mut() {
            tooltip.hide();
        }
    }

    /// Add a layout to a window and make it active (`WindowManager::addLayout`).
    pub fn add_layout(&mut self, window_id: WindowId, layout_id: LayoutId) {
        if let Some(layout) = self.layouts.get_mut(&layout_id) {
            layout.window = Some(window_id);
        }
        if let Some(win) = self.windows.get_mut(&window_id) {
            win.active_layout = Some(layout_id);
        }
    }

    /// Change the active layout of a window and rebuild anchor dependencies (`WindowManager::setActiveLayout`).
    pub fn set_active_layout(&mut self, window_id: WindowId, layout_id: LayoutId) {
        if let Some(layout) = self.layouts.get_mut(&layout_id) {
            layout.window = Some(window_id);
        }
        if let Some(win) = self.windows.get_mut(&window_id) {
            win.active_layout = Some(layout_id);
        }
        self.stop_move();
    }

    /// Mark a popup as active (`WindowManager::setActivePopup`).
    pub fn set_active_popup(&mut self, popup_id: PopupId) {
        self.active_popup = Some(popup_id);
    }

    /// Return the active popup, if any (`WindowManager::getActivePopup`).
    pub fn active_popup(&self) -> Option<PopupId> {
        self.active_popup
    }

    pub fn clear_active_popup(&mut self) {
        self.active_popup = None;
    }

    /// Check if any `TopWindow` remains visible after a hide; quit otherwise (`WindowManager::onWindowHidden`).
    pub fn on_window_hidden(&mut self) {
        for win_id in &self.all_windows {
            if let Some(win) = self.windows.get(win_id) {
                if win.window_type != WindowType::TopWindow {
                    continue;
                }
                if win.visible {
                    return;
                }
            }
        }
        self.host.quit();
    }

    /// Inspect direct anchored dependents for `window_id`.
    pub fn dependencies_of(&self, window_id: WindowId) -> Option<&BTreeSet<WindowId>> {
        self.dependencies.get(&window_id)
    }

    /// Inspect the current moving set.
    pub fn moving_windows(&self) -> &BTreeSet<WindowId> {
        &self.moving_windows
    }

    /// Inspect the last saved maximize rectangle.
    pub fn maximize_rect(&self) -> SkinsRect {
        self.maximize_rect
    }

    /// Recursively build the set of windows anchored to `window_id` (`WindowManager::buildDependSet`).
    fn build_depend_set(&self, win_set: &mut BTreeSet<WindowId>, window_id: WindowId) {
        win_set.insert(window_id);

        if let Some(anchored) = self.dependencies.get(&window_id) {
            for &dep_id in anchored {
                if !win_set.contains(&dep_id) {
                    self.build_depend_set(win_set, dep_id);
                }
            }
        }
    }

    /// Check screen-edge magnetism and anchor-to-anchor snapping (`WindowManager::checkAnchors`).
    fn check_anchors(&self, _window_id: WindowId, x_offset: &mut i32, y_offset: &mut i32) {
        if self.magnet > 0 {
            for &moving_id in &self.moving_windows {
                let Some(moving) = self.windows.get(&moving_id) else {
                    continue;
                };
                if !moving.visible {
                    continue;
                }

                let work_area = self.host.work_area(moving);
                let new_left = moving.left + *x_offset;
                let new_top = moving.top + *y_offset;

                if new_left > work_area.left() - self.magnet
                    && new_left < work_area.left() + self.magnet
                {
                    *x_offset = work_area.left() - moving.left;
                }
                if new_top > work_area.top() - self.magnet
                    && new_top < work_area.top() + self.magnet
                {
                    *y_offset = work_area.top() - moving.top;
                }
                let right = work_area.left() + work_area.width();
                if new_left + moving.width > right - self.magnet
                    && new_left + moving.width < right + self.magnet
                {
                    *x_offset = right - moving.left - moving.width;
                }
                let bottom = work_area.top() + work_area.height();
                if new_top + moving.height > bottom - self.magnet
                    && new_top + moving.height < bottom + self.magnet
                {
                    *y_offset = bottom - moving.top - moving.height;
                }
            }
        }

        for &moving_id in &self.moving_windows {
            let Some(moving) = self.windows.get(&moving_id) else {
                continue;
            };
            if !moving.visible {
                continue;
            }
            let Some((mov_rect, mov_anchors)) = self.window_layout_snapshot(moving_id) else {
                continue;
            };

            for &static_id in &self.all_windows {
                if self.moving_windows.contains(&static_id) {
                    continue;
                }
                let Some(static_win) = self.windows.get(&static_id) else {
                    continue;
                };
                if !static_win.visible {
                    continue;
                }
                let Some((sta_rect, sta_anchors)) = self.window_layout_snapshot(static_id) else {
                    continue;
                };

                for mov_anchor in &mov_anchors {
                    for sta_anchor in &sta_anchors {
                        if sta_anchor.can_hang(mov_anchor, sta_rect, mov_rect, x_offset, y_offset) {
                            return;
                        } else {
                            let mut x_temp = -*x_offset;
                            let mut y_temp = -*y_offset;
                            if mov_anchor.can_hang(
                                sta_anchor,
                                mov_rect,
                                sta_rect,
                                &mut x_temp,
                                &mut y_temp,
                            ) {
                                *x_offset = -x_temp;
                                *y_offset = -y_temp;
                                return;
                            }
                        }
                    }
                }
            }
        }
    }

    fn window_layout_snapshot(&self, window_id: WindowId) -> Option<(SkinsRect, Vec<Anchor>)> {
        let win = self.windows.get(&window_id)?;
        let layout_id = win.active_layout?;
        let layout = self.layouts.get(&layout_id)?;
        Some((
            SkinsRect::from_xywh(win.left, win.top, layout.width, layout.height),
            layout.anchors.clone(),
        ))
    }

    fn window_layout_snapshot_by_layout(
        &self,
        window_id: WindowId,
        layout_id: LayoutId,
    ) -> Option<(SkinsRect, Vec<Anchor>)> {
        let win = self.windows.get(&window_id)?;
        let layout = self.layouts.get(&layout_id)?;
        Some((
            SkinsRect::from_xywh(win.left, win.top, layout.width, layout.height),
            layout.anchors.clone(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn magnet_snaps_moving_window_and_anchored_dependent() {
        let host = HeadlessWindowHost::with_work_area(SkinsRect::new(0, 0, 1000, 800));
        let mut wm = WindowManager::with_host(WindowManagerConfig::default(), host);
        wm.set_magnet_value(15);

        let main_id = WindowId(1);
        let child_id = WindowId(2);
        let main_layout_id = LayoutId(10);
        let child_layout_id = LayoutId(20);

        let mut main_win = WindowState::new(main_id, 100, 100, 200, 100, true, WindowType::TopWindow);
        main_win.visible = true;
        let mut child_win = WindowState::new(child_id, 300, 100, 150, 100, true, WindowType::TopWindow);
        child_win.visible = true;

        let mut main_layout = LayoutState::new(main_layout_id, 200, 100, 100, 500, 50, 400);
        main_layout.add_anchor(Anchor::new(
            AnchorPosition::simple(1, 0, PositionRef::RightTop),
            BezierCurve::from_point(0, 0),
            10,
            2,
        ));

        let mut child_layout = LayoutState::new(child_layout_id, 150, 100, 100, 500, 50, 400);
        child_layout.add_anchor(Anchor::new(
            AnchorPosition::simple(0, 0, PositionRef::LeftTop),
            BezierCurve::from_point(0, 0),
            10,
            1,
        ));

        wm.insert_window_state(main_win);
        wm.insert_window_state(child_win);
        wm.insert_layout_state(main_layout);
        wm.insert_layout_state(child_layout);
        wm.register_window(main_id);
        wm.register_window(child_id);
        wm.add_layout(main_id, main_layout_id);
        wm.add_layout(child_id, child_layout_id);

        // Build anchor dependency graph via stop_move()
        wm.stop_move();
        assert!(wm.dependencies_of(main_id).unwrap().contains(&child_id));

        // Moving main window near left/top work area (within magnet=15) snaps both
        wm.start_move(main_id);
        wm.move_window(main_id, 8, 10);
        wm.stop_move();

        let main_after = wm.window(main_id).unwrap();
        let child_after = wm.window(child_id).unwrap();
        assert_eq!((main_after.left, main_after.top), (0, 0));
        assert_eq!((child_after.left, child_after.top), (200, 0));
    }

    #[test]
    fn resize_clamps_bounds_and_shifts_anchored_east_south_windows() {
        let mut wm = WindowManager::new(WindowManagerConfig::default());

        let main_id = WindowId(1);
        let east_id = WindowId(2);
        let south_id = WindowId(3);
        let main_layout_id = LayoutId(1);
        let east_layout_id = LayoutId(2);
        let south_layout_id = LayoutId(3);

        let mut main_win = WindowState::new(main_id, 0, 0, 200, 100, true, WindowType::TopWindow);
        main_win.visible = true;
        let mut east_win = WindowState::new(east_id, 200, 0, 100, 100, true, WindowType::TopWindow);
        east_win.visible = true;
        let mut south_win = WindowState::new(south_id, 0, 100, 200, 80, true, WindowType::TopWindow);
        south_win.visible = true;

        let mut main_layout = LayoutState::new(main_layout_id, 200, 100, 120, 300, 60, 200);
        main_layout.add_anchor(Anchor::new(
            AnchorPosition::simple(1, 0, PositionRef::RightTop),
            BezierCurve::from_point(0, 0),
            10,
            5,
        ));
        main_layout.add_anchor(Anchor::new(
            AnchorPosition::simple(0, 1, PositionRef::LeftBottom),
            BezierCurve::from_point(0, 0),
            10,
            5,
        ));

        let mut east_layout = LayoutState::new(east_layout_id, 100, 100, 50, 300, 50, 300);
        east_layout.add_anchor(Anchor::new(
            AnchorPosition::simple(0, 0, PositionRef::LeftTop),
            BezierCurve::from_point(0, 0),
            10,
            1,
        ));

        let mut south_layout = LayoutState::new(south_layout_id, 200, 80, 50, 300, 50, 300);
        south_layout.add_anchor(Anchor::new(
            AnchorPosition::simple(0, 0, PositionRef::LeftTop),
            BezierCurve::from_point(0, 0),
            10,
            1,
        ));

        wm.insert_window_state(main_win);
        wm.insert_window_state(east_win);
        wm.insert_window_state(south_win);
        wm.insert_layout_state(main_layout);
        wm.insert_layout_state(east_layout);
        wm.insert_layout_state(south_layout);

        wm.register_window(main_id);
        wm.register_window(east_id);
        wm.register_window(south_id);
        wm.add_layout(main_id, main_layout_id);
        wm.add_layout(east_id, east_layout_id);
        wm.add_layout(south_id, south_layout_id);
        wm.stop_move();

        wm.start_resize(main_layout_id, ResizeDirection::ResizeSE);
        // Request 500x400, clamped to max 300x200 (+100, +100)
        wm.resize(main_layout_id, 500, 400);
        wm.stop_resize();

        let l = wm.layout(main_layout_id).unwrap();
        assert_eq!((l.width, l.height, l.refresh_count), (300, 200, 1));
        assert_eq!((wm.window(east_id).unwrap().left, wm.window(east_id).unwrap().top), (300, 0));
        assert_eq!((wm.window(south_id).unwrap().left, wm.window(south_id).unwrap().top), (0, 200));
    }

    #[test]
    fn maximize_unmaximize_opacity_and_visibility_lifecycle() {
        let host = HeadlessWindowHost::with_work_area(SkinsRect::new(10, 20, 1290, 740));
        let cfg = WindowManagerConfig {
            skins2_transparency: true,
            qt_opacity: Some(0.5),
        };
        let mut wm = WindowManager::with_host(cfg, host);
        assert!(!wm.is_opacity_needed());
        wm.set_alpha_value(200);
        assert_eq!(wm.alpha_value(), 127);
        assert!(wm.is_opacity_needed());

        let win_id = WindowId(7);
        let layout_id = LayoutId(70);
        wm.insert_window_state(WindowState::new(
            win_id,
            50,
            60,
            300,
            200,
            true,
            WindowType::TopWindow,
        ));
        wm.insert_layout_state(LayoutState::new(layout_id, 300, 200, 100, 2000, 100, 2000));
        wm.register_window(win_id);
        wm.add_layout(win_id, layout_id);

        wm.show_all(true);
        assert!(wm.window(win_id).unwrap().visible);

        wm.maximize(win_id);
        let w = wm.window(win_id).unwrap();
        assert!(w.maximized);
        assert_eq!((w.left, w.top, w.width, w.height), (10, 20, 1280, 720));

        wm.unmaximize(win_id);
        let w = wm.window(win_id).unwrap();
        assert!(!w.maximized);
        assert_eq!((w.left, w.top, w.width, w.height), (50, 60, 300, 200));

        wm.save_visibility();
        wm.hide_all();
        wm.on_window_hidden();
        assert!(wm.host().quit_requested);

        wm.restore_visibility();
        assert!(wm.window(win_id).unwrap().visible);
    }

    #[test]
    fn on_top_tooltip_and_popup_state() {
        let mut wm = WindowManager::new(WindowManagerConfig::default());
        let win_id = WindowId(1);
        wm.insert_window_state(WindowState::new(
            win_id,
            0,
            0,
            100,
            100,
            false,
            WindowType::VoutWindow,
        ));
        wm.register_window(win_id);

        wm.toggle_on_top();
        assert_eq!(wm.on_top_var(), VlcValue::Bool(true));
        assert!(wm.window(win_id).unwrap().on_top);

        wm.create_tooltip("DejaVuSans");
        wm.create_tooltip("Duplicate");
        assert_eq!(wm.host().warnings.len(), 1);
        wm.show_tooltip();
        assert!(wm.tooltip().unwrap().visible);
        wm.hide_tooltip();
        assert!(!wm.tooltip().unwrap().visible);

        wm.set_active_popup(PopupId(42));
        assert_eq!(wm.active_popup(), Some(PopupId(42)));
        wm.clear_active_popup();
        assert_eq!(wm.active_popup(), None);
    }
}
