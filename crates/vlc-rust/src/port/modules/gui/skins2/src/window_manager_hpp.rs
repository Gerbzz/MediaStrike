//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/window_manager.hpp`.
//!
//! Original C++ copyright (C) 2003 the VideoLAN team.
//! Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>.
//! Licensed under the GNU General Public License as published by the Free
//! Software Foundation; either version 2 of the License, or (at your option) any
//! later version (GPL-2.0-or-later / LGPL-2.1-or-later).

use std::collections::{BTreeMap, BTreeSet};

use crate::prelude::*;

/// Default tooltip show delay in milliseconds used by `WindowManager::createTooltip`.
pub const DEFAULT_TOOLTIP_DELAY_MS: i32 = 500;

/// Full opaque alpha value (`0..=255`).
pub const FULL_OPACITY: i32 = 255;

/// Unique identifier for a registered [`TopWindow`].
pub type WindowId = u64;

/// Unique identifier for a [`GenericLayout`].
pub type LayoutId = u64;

/// Unique identifier for a [`Popup`].
pub type PopupId = u64;

/// Direction of window resizing (mirrors `WindowManager::Direction_t`).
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

/// Reference corner for relative layout positioning (mirrors `Position::Ref_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AnchorRefCorner {
    /// Coordinates relative to upper-left corner (`kLeftTop`).
    #[default]
    LeftTop,
    /// Coordinates relative to upper-right corner (`kRightTop`).
    RightTop,
    /// Coordinates relative to lower-left corner (`kLeftBottom`).
    LeftBottom,
    /// Coordinates relative to lower-right corner (`kRightBottom`).
    RightBottom,
}

/// Window type classification (mirrors `GenericWindow::WindowType_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowType {
    /// Standard top-level skin window (`GenericWindow::TopWindow`).
    #[default]
    TopWindow,
    /// Video output window (`GenericWindow::VoutWindow`).
    VoutWindow,
    /// Fullscreen controller window (`GenericWindow::FscWindow`).
    FscWindow,
    /// Fullscreen window (`GenericWindow::FullscreenWindow`).
    FullscreenWindow,
    /// Popup menu window (`GenericWindow::PopupWindow`).
    PopupWindow,
}

/// Characterization of a screen rectangle (mirrors `SkinsRect`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct SkinsRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl SkinsRect {
    /// Construct a `SkinsRect` from bounding coordinates `(left, top, right, bottom)`.
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    /// Construct a `SkinsRect` from origin and dimensions.
    pub const fn from_xywh(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self {
            left,
            top,
            right: left + width,
            bottom: top + height,
        }
    }

    /// Left edge coordinate.
    pub const fn get_left(&self) -> i32 {
        self.left
    }

    /// Top edge coordinate.
    pub const fn get_top(&self) -> i32 {
        self.top
    }

    /// Right edge coordinate.
    pub const fn get_right(&self) -> i32 {
        self.right
    }

    /// Bottom edge coordinate.
    pub const fn get_bottom(&self) -> i32 {
        self.bottom
    }

    /// Rectangle width (`right - left`).
    pub const fn get_width(&self) -> i32 {
        self.right - self.left
    }

    /// Rectangle height (`bottom - top`).
    pub const fn get_height(&self) -> i32 {
        self.bottom - self.top
    }
}

impl Default for SkinsRect {
    fn default() -> Self {
        Self::new(0, 0, 50, 50)
    }
}

/// Window anchor used for magnetic docking / snapping between layouts (mirrors `Anchor`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Anchor {
    /// Relative position inside the owning layout.
    rel_x: i32,
    rel_y: i32,
    /// Reference corner used during resize propagation (`getPosition().getRefLeftTop()`).
    ref_left_top: AnchorRefCorner,
    /// Range of magnetic attraction in pixels (`m_range`).
    range: i32,
    /// Priority (`m_priority`); higher priority anchors hang lower priority ones.
    priority: i32,
    /// Discretized curve points relative to `(rel_x, rel_y)` (1 point = point anchor).
    curve_points: Vec<(i32, i32)>,
}

impl Anchor {
    /// Construct a single-point anchor at `(rel_x, rel_y)` within its parent layout.
    pub fn point(
        rel_x: i32,
        rel_y: i32,
        ref_left_top: AnchorRefCorner,
        range: i32,
        priority: i32,
    ) -> Self {
        Self {
            rel_x,
            rel_y,
            ref_left_top,
            range,
            priority,
            curve_points: vec![(0, 0)],
        }
    }

    /// Construct a curve anchor defined by sampled local `(x, y)` points.
    ///
    /// If `curve_points` is empty, it falls back to a single point at `(0, 0)`.
    pub fn with_curve(
        rel_x: i32,
        rel_y: i32,
        ref_left_top: AnchorRefCorner,
        range: i32,
        priority: i32,
        curve_points: Vec<(i32, i32)>,
    ) -> Self {
        let points = if curve_points.is_empty() {
            vec![(0, 0)]
        } else {
            curve_points
        };
        Self {
            rel_x,
            rel_y,
            ref_left_top,
            range,
            priority,
            curve_points: points,
        }
    }

    /// Whether this anchor is reduced to a single point (`m_rCurve.getNbCtrlPoints() == 1`).
    pub fn is_point(&self) -> bool {
        self.curve_points.len() == 1
    }

    /// Reference corner of the anchor's top-left edge (`getPosition().getRefLeftTop()`).
    pub const fn get_ref_left_top(&self) -> AnchorRefCorner {
        self.ref_left_top
    }

    /// Snap range in pixels.
    pub const fn get_range(&self) -> i32 {
        self.range
    }

    /// Anchor priority.
    pub const fn get_priority(&self) -> i32 {
        self.priority
    }

    /// Absolute X coordinate given the owning layout's screen-space `layout_left`.
    pub const fn get_x_pos_abs(&self, layout_left: i32) -> i32 {
        self.rel_x + layout_left
    }

    /// Absolute Y coordinate given the owning layout's screen-space `layout_top`.
    pub const fn get_y_pos_abs(&self, layout_top: i32) -> i32 {
        self.rel_y + layout_top
    }

    /// Return `true` if `other` is currently hanged by `self` (`Anchor::isHanging`).
    pub fn is_hanging(
        &self,
        self_layout_pos: (i32, i32),
        other: &Anchor,
        other_layout_pos: (i32, i32),
    ) -> bool {
        if self.priority <= other.priority {
            return false;
        }

        let delta_x =
            self.get_x_pos_abs(self_layout_pos.0) - other.get_x_pos_abs(other_layout_pos.0);
        let delta_y =
            self.get_y_pos_abs(self_layout_pos.1) - other.get_y_pos_abs(other_layout_pos.1);

        (self.is_point() && other.min_dist(delta_x, delta_y) == 0.0)
            || (other.is_point() && self.min_dist(-delta_x, -delta_y) == 0.0)
    }

    /// Return `true` if `other`, moved by `(*x_offset, *y_offset)`, can be hanged by `self`
    /// (`Anchor::canHang`), snapping `*x_offset` and `*y_offset` to the nearest anchor point.
    pub fn can_hang(
        &self,
        self_layout_pos: (i32, i32),
        other: &Anchor,
        other_layout_pos: (i32, i32),
        x_offset: &mut i32,
        y_offset: &mut i32,
    ) -> bool {
        let self_x = self.get_x_pos_abs(self_layout_pos.0);
        let self_y = self.get_y_pos_abs(self_layout_pos.1);
        let other_x = other.get_x_pos_abs(other_layout_pos.0);
        let other_y = other.get_y_pos_abs(other_layout_pos.1);

        let delta_x = self_x - (other_x + *x_offset);
        let delta_y = self_y - (other_y + *y_offset);
        let range_f = self.range as f64;

        if self.is_point() && other.min_dist(delta_x, delta_y) < range_f {
            let (xx, yy) = other.nearest_point(delta_x, delta_y);
            *x_offset = self_x - (other_x + xx);
            *y_offset = self_y - (other_y + yy);
            true
        } else if other.is_point() && self.min_dist(-delta_x, -delta_y) < range_f {
            let (xx, yy) = self.nearest_point(-delta_x, -delta_y);
            *x_offset = (self_x + xx) - other_x;
            *y_offset = (self_y + yy) - other_y;
            true
        } else {
            false
        }
    }

    fn nearest_point(&self, x: i32, y: i32) -> (i32, i32) {
        let mut best = self.curve_points[0];
        let mut best_dist = Self::sq_dist(best.0 - x, best.1 - y);
        for &pt in &self.curve_points[1..] {
            let dist = Self::sq_dist(pt.0 - x, pt.1 - y);
            if dist < best_dist {
                best_dist = dist;
                best = pt;
            }
        }
        best
    }

    fn min_dist(&self, x: i32, y: i32) -> f64 {
        let pt = self.nearest_point(x, y);
        (Self::sq_dist(pt.0 - x, pt.1 - y) as f64).sqrt()
    }

    const fn sq_dist(dx: i32, dy: i32) -> i64 {
        let dx = dx as i64;
        let dy = dy as i64;
        dx * dx + dy * dy
    }
}

/// Skin layout attached to a [`TopWindow`] (mirrors `GenericLayout` surface used by `WindowManager`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GenericLayout {
    id: LayoutId,
    window_id: WindowId,
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    min_width: i32,
    max_width: i32,
    min_height: i32,
    max_height: i32,
    anchors: Vec<Anchor>,
    refresh_count: u64,
}

impl GenericLayout {
    /// Create a new layout for `window_id` with explicit dimensions and bounds.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: LayoutId,
        window_id: WindowId,
        width: i32,
        height: i32,
        min_width: i32,
        max_width: i32,
        min_height: i32,
        max_height: i32,
    ) -> Self {
        Self {
            id,
            window_id,
            left: 0,
            top: 0,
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

    /// Layout identifier.
    pub const fn id(&self) -> LayoutId {
        self.id
    }

    /// Owning window identifier (`getWindow()`).
    pub const fn get_window_id(&self) -> WindowId {
        self.window_id
    }

    /// Screen-space left origin.
    pub const fn get_left(&self) -> i32 {
        self.left
    }

    /// Screen-space top origin.
    pub const fn get_top(&self) -> i32 {
        self.top
    }

    /// Current layout width.
    pub const fn get_width(&self) -> i32 {
        self.width
    }

    /// Current layout height.
    pub const fn get_height(&self) -> i32 {
        self.height
    }

    /// Minimum allowed width.
    pub const fn get_min_width(&self) -> i32 {
        self.min_width
    }

    /// Maximum allowed width.
    pub const fn get_max_width(&self) -> i32 {
        self.max_width
    }

    /// Minimum allowed height.
    pub const fn get_min_height(&self) -> i32 {
        self.min_height
    }

    /// Maximum allowed height.
    pub const fn get_max_height(&self) -> i32 {
        self.max_height
    }

    /// Anchors registered on this layout (`getAnchorList()`).
    pub fn get_anchor_list(&self) -> &[Anchor] {
        &self.anchors
    }

    /// Add an anchor to this layout.
    pub fn add_anchor(&mut self, anchor: Anchor) {
        self.anchors.push(anchor);
    }

    /// Resize the layout (`GenericLayout::resize`).
    pub fn resize(&mut self, width: i32, height: i32) {
        self.width = width;
        self.height = height;
    }

    /// Refresh all layout controls (`GenericLayout::refreshAll`).
    pub fn refresh_all(&mut self) {
        self.refresh_count = self.refresh_count.saturating_add(1);
    }

    /// Number of times `refresh_all()` has been invoked.
    pub const fn refresh_count(&self) -> u64 {
        self.refresh_count
    }

    fn set_origin(&mut self, left: i32, top: i32) {
        self.left = left;
        self.top = top;
    }
}

/// Font descriptor passed to `WindowManager::createTooltip` (mirrors `GenericFont`).
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct GenericFont {
    pub name: String,
    pub size: i32,
}

impl GenericFont {
    /// Construct a new font descriptor.
    pub fn new(name: impl Into<String>, size: i32) -> Self {
        Self {
            name: name.into(),
            size,
        }
    }
}

/// Skin tooltip window managed by `WindowManager` (mirrors `Tooltip`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Tooltip {
    font: GenericFont,
    delay_ms: i32,
    visible: bool,
}

impl Tooltip {
    /// Create a tooltip with `font` and `delay_ms` (upstream passes `500` ms).
    pub fn new(font: GenericFont, delay_ms: i32) -> Self {
        Self {
            font,
            delay_ms,
            visible: false,
        }
    }

    /// Show the tooltip (`Tooltip::show`).
    pub fn show(&mut self) {
        self.visible = true;
    }

    /// Hide the tooltip (`Tooltip::hide`).
    pub fn hide(&mut self) {
        self.visible = false;
    }

    /// Whether the tooltip is currently shown.
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Font associated with the tooltip.
    pub const fn font(&self) -> &GenericFont {
        &self.font
    }

    /// Configured delay in milliseconds.
    pub const fn delay_ms(&self) -> i32 {
        self.delay_ms
    }

    /// Configured delay expressed as a [`VlcTick`].
    pub const fn delay_tick(&self) -> VlcTick {
        vlc_tick_from_ms(self.delay_ms as i64)
    }
}

/// Context popup menu descriptor tracked by `WindowManager` (mirrors `Popup`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Popup {
    pub id: PopupId,
    pub name: String,
    pub visible: bool,
}

impl Popup {
    /// Construct a new popup descriptor.
    pub fn new(id: PopupId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            visible: false,
        }
    }
}

/// Top-level skin window managed by [`WindowManager`] (mirrors `TopWindow` + `GenericWindow`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TopWindow {
    id: WindowId,
    window_type: WindowType,
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    visible: bool,
    initial_visibility: bool,
    opacity: i32,
    on_top: bool,
    maximized: bool,
    raise_count: u64,
    active_layout_id: Option<LayoutId>,
    layouts: BTreeMap<LayoutId, GenericLayout>,
}

impl TopWindow {
    /// Construct a new `TopWindow`.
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
            visible: initial_visibility,
            initial_visibility,
            opacity: FULL_OPACITY,
            on_top: false,
            maximized: false,
            raise_count: 0,
            active_layout_id: None,
            layouts: BTreeMap::new(),
        }
    }

    /// Window identifier.
    pub const fn id(&self) -> WindowId {
        self.id
    }

    /// Window type (`GenericWindow::getType`).
    pub const fn get_type(&self) -> WindowType {
        self.window_type
    }

    /// Left screen coordinate.
    pub const fn get_left(&self) -> i32 {
        self.left
    }

    /// Top screen coordinate.
    pub const fn get_top(&self) -> i32 {
        self.top
    }

    /// Window width.
    pub const fn get_width(&self) -> i32 {
        self.width
    }

    /// Window height.
    pub const fn get_height(&self) -> i32 {
        self.height
    }

    /// Visibility variable state (`getVisibleVar().get()`).
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Initial visibility from the skin XML (`getInitialVisibility`).
    pub const fn get_initial_visibility(&self) -> bool {
        self.initial_visibility
    }

    /// Current window opacity (`0..=255`).
    pub const fn opacity(&self) -> i32 {
        self.opacity
    }

    /// Whether the window is pinned on top.
    pub const fn is_on_top(&self) -> bool {
        self.on_top
    }

    /// Whether the window is currently maximized (`m_pVarMaximized`).
    pub const fn is_maximized(&self) -> bool {
        self.maximized
    }

    /// Number of times `raise()` has been invoked on this window.
    pub const fn raise_count(&self) -> u64 {
        self.raise_count
    }

    /// Move the window to `(left, top)` and synchronize its layouts' screen-space origin.
    pub fn move_to(&mut self, left: i32, top: i32) {
        self.left = left;
        self.top = top;
        for layout in self.layouts.values_mut() {
            layout.set_origin(left, top);
        }
    }

    /// Resize the window to `(width, height)`.
    pub fn resize(&mut self, width: i32, height: i32) {
        self.width = width;
        self.height = height;
    }

    /// Show the window (`TopWindow::show`).
    pub fn show(&mut self) {
        self.visible = true;
    }

    /// Inner show (`TopWindow::innerShow`, called by `synchVisibility`).
    pub fn inner_show(&mut self) {
        self.visible = true;
    }

    /// Hide the window (`TopWindow::hide`).
    pub fn hide(&mut self) {
        self.visible = false;
    }

    /// Raise the window (`TopWindow::raise`).
    pub fn raise(&mut self) {
        self.raise_count = self.raise_count.saturating_add(1);
    }

    /// Set window opacity (`0..=255`).
    pub fn set_opacity(&mut self, alpha: i32) {
        self.opacity = alpha.clamp(0, FULL_OPACITY);
    }

    /// Set or clear always-on-top state (`TopWindow::toggleOnTop`).
    pub fn toggle_on_top(&mut self, on_top: bool) {
        self.on_top = on_top;
    }

    /// Set maximized variable state (`m_pVarMaximized->set(...)`).
    pub fn set_maximized(&mut self, maximized: bool) {
        self.maximized = maximized;
    }

    /// Attach or replace a layout and mark it active (`TopWindow::setActiveLayout`).
    pub fn set_active_layout(&mut self, mut layout: GenericLayout) {
        let layout_id = layout.id();
        layout.set_origin(self.left, self.top);
        self.width = layout.get_width();
        self.height = layout.get_height();
        self.layouts.insert(layout_id, layout);
        self.active_layout_id = Some(layout_id);
    }

    /// Switch the active layout among layouts already stored on this window.
    pub fn activate_layout(&mut self, layout_id: LayoutId) -> VlcResult<()> {
        if let Some(layout) = self.layouts.get_mut(&layout_id) {
            layout.set_origin(self.left, self.top);
            self.width = layout.get_width();
            self.height = layout.get_height();
            self.active_layout_id = Some(layout_id);
            Ok(())
        } else {
            Err(VlcError::NotFound(format!(
                "layout {layout_id} not found on window {}",
                self.id
            )))
        }
    }

    /// Active layout, if one has been attached (`TopWindow::getActiveLayout`).
    pub fn get_active_layout(&self) -> Option<&GenericLayout> {
        self.active_layout_id.and_then(|id| self.layouts.get(&id))
    }

    /// Mutable active layout, if one has been attached.
    pub fn get_active_layout_mut(&mut self) -> Option<&mut GenericLayout> {
        self.active_layout_id
            .and_then(|id| self.layouts.get_mut(&id))
    }
}

/// Window manager for skin windows (ports `WindowManager` from `window_manager.hpp`).
#[derive(Debug, Clone)]
pub struct WindowManager {
    /// Graph of anchored windows (`m_dependencies`): maps each anchor-owning window
    /// to the windows directly anchored by it (non-transitive).
    dependencies: BTreeMap<WindowId, BTreeSet<WindowId>>,
    /// All registered windows (`m_allWindows`).
    all_windows: BTreeSet<WindowId>,
    /// Owned window states indexed by `WindowId`.
    windows: BTreeMap<WindowId, TopWindow>,
    /// Windows visible when `save_visibility()` was last called (`m_savedWindows`).
    saved_windows: BTreeSet<WindowId>,
    /// Windows moving together during the active drag/resize (`m_movingWindows`).
    moving_windows: BTreeSet<WindowId>,
    /// Windows moving horizontally during resize (`m_resizeMovingE`).
    resize_moving_e: BTreeSet<WindowId>,
    /// Windows moving vertically during resize (`m_resizeMovingS`).
    resize_moving_s: BTreeSet<WindowId>,
    /// Windows moving diagonally during resize (`m_resizeMovingSE`).
    resize_moving_se: BTreeSet<WindowId>,
    /// Whether windows are currently pinned on top (`m_cVarOnTop`, `"vlc.isOnTop"`).
    var_on_top: bool,
    /// Screen-edge magnetism in pixels (`m_magnet`).
    magnet: i32,
    /// Alpha value of static windows (`m_alpha`).
    alpha: i32,
    /// Alpha value of moving windows (`m_moveAlpha`).
    move_alpha: i32,
    /// Transparency enabled by user (`m_opacityEnabled` / `"skins2-transparency"`).
    opacity_enabled: bool,
    /// Opacity overridden by user (`m_opacity` / `"qt-opacity"`).
    opacity: i32,
    /// Direction of the current resizing (`m_direction`).
    direction: ResizeDirection,
    /// Rect of the window prior to maximizing (`m_maximizeRect`).
    maximize_rect: SkinsRect,
    /// Tooltip window (`m_pTooltip`).
    tooltip: Option<Tooltip>,
    /// Active popup, if any (`m_pPopup`).
    active_popup: Option<Popup>,
    /// Default screen work area used for magnetism and maximize operations.
    default_work_area: SkinsRect,
    /// Optional per-window work areas (for multi-monitor layouts).
    window_work_areas: BTreeMap<WindowId, SkinsRect>,
    /// Set to `true` when `on_window_hidden()` finds no visible `TopWindow`.
    quit_requested: bool,
}

impl Default for WindowManager {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowManager {
    /// Construct a `WindowManager` with default opacity settings.
    pub fn new() -> Self {
        Self::with_opacity_config(false, None)
    }

    /// Construct a `WindowManager` mirroring `skins2-transparency` and `qt-opacity`.
    pub fn with_opacity_config(opacity_enabled: bool, qt_opacity: Option<f32>) -> Self {
        let opacity = match qt_opacity {
            Some(factor) => (255.0_f32 * factor).clamp(0.0, FULL_OPACITY as f32) as i32,
            None => FULL_OPACITY,
        };
        Self {
            dependencies: BTreeMap::new(),
            all_windows: BTreeSet::new(),
            windows: BTreeMap::new(),
            saved_windows: BTreeSet::new(),
            moving_windows: BTreeSet::new(),
            resize_moving_e: BTreeSet::new(),
            resize_moving_s: BTreeSet::new(),
            resize_moving_se: BTreeSet::new(),
            var_on_top: false,
            magnet: 0,
            alpha: FULL_OPACITY,
            move_alpha: FULL_OPACITY,
            opacity_enabled,
            opacity,
            direction: ResizeDirection::None,
            maximize_rect: SkinsRect::new(0, 0, 50, 50),
            tooltip: None,
            active_popup: None,
            default_work_area: SkinsRect::new(0, 0, 1920, 1080),
            window_work_areas: BTreeMap::new(),
            quit_requested: false,
        }
    }

    /// Configure the default screen work area used for edge magnetism and `maximize`.
    pub fn set_default_work_area(&mut self, rect: SkinsRect) {
        self.default_work_area = rect;
    }

    /// Configure a per-window screen work area (multi-screen support).
    pub fn set_window_work_area(&mut self, window_id: WindowId, rect: SkinsRect) {
        self.window_work_areas.insert(window_id, rect);
    }

    /// Query the work area associated with `window_id`.
    pub fn get_work_area(&self, window_id: WindowId) -> SkinsRect {
        self.window_work_areas
            .get(&window_id)
            .copied()
            .unwrap_or(self.default_work_area)
    }

    /// Borrow a registered window by ID.
    pub fn get_window(&self, window_id: WindowId) -> Option<&TopWindow> {
        self.windows.get(&window_id)
    }

    /// Mutably borrow a registered window by ID.
    pub fn get_window_mut(&mut self, window_id: WindowId) -> Option<&mut TopWindow> {
        self.windows.get_mut(&window_id)
    }

    /// Add a window to the list of known windows (`registerWindow`).
    pub fn register_window(&mut self, window: TopWindow) -> WindowId {
        let id = window.id();
        self.all_windows.insert(id);
        self.windows.insert(id, window);
        id
    }

    /// Remove a previously registered window (`unregisterWindow`).
    pub fn unregister_window(&mut self, window_id: WindowId) -> Option<TopWindow> {
        self.all_windows.remove(&window_id);
        self.moving_windows.remove(&window_id);
        self.saved_windows.remove(&window_id);
        self.resize_moving_e.remove(&window_id);
        self.resize_moving_s.remove(&window_id);
        self.resize_moving_se.remove(&window_id);
        self.dependencies.remove(&window_id);
        for deps in self.dependencies.values_mut() {
            deps.remove(&window_id);
        }
        self.window_work_areas.remove(&window_id);
        self.windows.remove(&window_id)
    }

    /// Tell the window manager that a move is initiated for `window_id` (`startMove`).
    pub fn start_move(&mut self, window_id: WindowId) {
        self.moving_windows.clear();
        if !self.all_windows.contains(&window_id) {
            return;
        }
        let mut moving = BTreeSet::new();
        self.build_depend_set(&mut moving, window_id);
        self.moving_windows = moving;

        if self.is_opacity_needed() {
            let move_alpha = self.move_alpha;
            for &id in &self.moving_windows {
                if let Some(win) = self.windows.get_mut(&id) {
                    win.set_opacity(move_alpha);
                }
            }
        }
    }

    /// Tell the window manager that the current move ended (`stopMove`),
    /// restoring opacity and rebuilding the anchor dependency graph.
    pub fn stop_move(&mut self) {
        if self.is_opacity_needed() {
            let alpha = self.alpha;
            for &id in &self.moving_windows {
                if let Some(win) = self.windows.get_mut(&id) {
                    win.set_opacity(alpha);
                }
            }
        }

        self.dependencies.clear();

        let ids: Vec<WindowId> = self.all_windows.iter().copied().collect();
        for i in 0..ids.len() {
            let win1_id = ids[i];
            let Some(win1) = self.windows.get(&win1_id) else {
                continue;
            };
            let Some(layout1) = win1.get_active_layout() else {
                continue;
            };
            let pos1 = (layout1.get_left(), layout1.get_top());
            let anchors1 = layout1.get_anchor_list();

            for &win2_id in &ids[(i + 1)..] {
                let Some(win2) = self.windows.get(&win2_id) else {
                    continue;
                };
                let Some(layout2) = win2.get_active_layout() else {
                    continue;
                };
                let pos2 = (layout2.get_left(), layout2.get_top());
                let anchors2 = layout2.get_anchor_list();

                for anc1 in anchors1 {
                    for anc2 in anchors2 {
                        if anc1.is_hanging(pos1, anc2, pos2) {
                            self.dependencies
                                .entry(win1_id)
                                .or_default()
                                .insert(win2_id);
                        } else if anc2.is_hanging(pos2, anc1, pos1) {
                            self.dependencies
                                .entry(win2_id)
                                .or_default()
                                .insert(win1_id);
                        }
                    }
                }
            }
        }
    }

    /// Move `window_id` to `(left, top)`, and move all its anchored windows (`move`).
    ///
    /// If edge magnetism or a new anchoring is detected, all moving windows snap
    /// accordingly.
    pub fn move_window(&mut self, window_id: WindowId, left: i32, top: i32) {
        let Some(win) = self.windows.get(&window_id) else {
            return;
        };
        let mut x_offset = left - win.get_left();
        let mut y_offset = top - win.get_top();

        self.check_anchors(window_id, &mut x_offset, &mut y_offset);

        let moving_ids: Vec<WindowId> = self.moving_windows.iter().copied().collect();
        for id in moving_ids {
            if let Some(w) = self.windows.get_mut(&id) {
                let new_left = w.get_left() + x_offset;
                let new_top = w.get_top() + y_offset;
                w.move_to(new_left, new_top);
            }
        }
    }

    /// Tell the window manager that a resize is initiated for `window_id`'s `layout_id` (`startResize`).
    pub fn start_resize(
        &mut self,
        window_id: WindowId,
        layout_id: LayoutId,
        direction: ResizeDirection,
    ) {
        self.direction = direction;
        self.resize_moving_e.clear();
        self.resize_moving_s.clear();
        self.resize_moving_se.clear();

        let Some(win) = self.windows.get(&window_id) else {
            return;
        };
        let Some(layout1) = win
            .layouts
            .get(&layout_id)
            .or_else(|| win.get_active_layout())
        else {
            return;
        };
        let pos1 = (layout1.get_left(), layout1.get_top());
        let anchors1 = layout1.get_anchor_list().to_vec();

        let dep_ids: Vec<WindowId> = self
            .dependencies
            .get(&window_id)
            .map(|s| s.iter().copied().collect())
            .unwrap_or_default();

        for dep_id in dep_ids {
            let Some(dep_win) = self.windows.get(&dep_id) else {
                continue;
            };
            let Some(layout2) = dep_win.get_active_layout() else {
                continue;
            };
            let pos2 = (layout2.get_left(), layout2.get_top());
            let anchors2 = layout2.get_anchor_list();

            'anchor_pair: for anc1 in &anchors1 {
                for anc2 in anchors2 {
                    if anc1.is_hanging(pos1, anc2, pos2) {
                        match anc1.get_ref_left_top() {
                            AnchorRefCorner::RightTop => {
                                let mut set = std::mem::take(&mut self.resize_moving_e);
                                self.build_depend_set(&mut set, dep_id);
                                self.resize_moving_e = set;
                            }
                            AnchorRefCorner::LeftBottom => {
                                let mut set = std::mem::take(&mut self.resize_moving_s);
                                self.build_depend_set(&mut set, dep_id);
                                self.resize_moving_s = set;
                            }
                            AnchorRefCorner::RightBottom => {
                                let mut set = std::mem::take(&mut self.resize_moving_se);
                                self.build_depend_set(&mut set, dep_id);
                                self.resize_moving_se = set;
                            }
                            AnchorRefCorner::LeftTop => {}
                        }
                        break 'anchor_pair;
                    }
                }
            }
        }

        self.moving_windows.clear();
        self.moving_windows.insert(window_id);
        self.moving_windows.extend(&self.resize_moving_e);
        self.moving_windows.extend(&self.resize_moving_s);
        self.moving_windows.extend(&self.resize_moving_se);
    }

    /// Tell the window manager that the current resizing ended (`stopResize`).
    pub fn stop_resize(&mut self) {
        self.stop_move();
    }

    /// Resize `window_id`'s layout to `(width, height)`, and move anchored windows (`resize`).
    pub fn resize(
        &mut self,
        window_id: WindowId,
        layout_id: LayoutId,
        width: i32,
        height: i32,
    ) {
        let (cur_w, cur_h, min_w, max_w, min_h, max_h) = {
            let Some(win) = self.windows.get(&window_id) else {
                return;
            };
            let Some(layout) = win
                .layouts
                .get(&layout_id)
                .or_else(|| win.get_active_layout())
            else {
                return;
            };
            (
                layout.get_width(),
                layout.get_height(),
                layout.get_min_width(),
                layout.get_max_width(),
                layout.get_min_height(),
                layout.get_max_height(),
            )
        };

        let mut x_offset = width - cur_w;
        let mut y_offset = height - cur_h;

        self.check_anchors(window_id, &mut x_offset, &mut y_offset);
        if self.direction == ResizeDirection::ResizeS {
            x_offset = 0;
        }
        if self.direction == ResizeDirection::ResizeE {
            y_offset = 0;
        }

        let mut new_width = cur_w + x_offset;
        let mut new_height = cur_h + y_offset;

        if new_width < min_w {
            new_width = min_w;
        }
        if new_width > max_w {
            new_width = max_w;
        }
        if new_height < min_h {
            new_height = min_h;
        }
        if new_height > max_h {
            new_height = max_h;
        }

        if new_width == cur_w && new_height == cur_h {
            return;
        }

        let x_new_offset = new_width - cur_w;
        let y_new_offset = new_height - cur_h;

        if let Some(win) = self.windows.get_mut(&window_id) {
            win.resize(new_width, new_height);
            let layout = if win.layouts.contains_key(&layout_id) {
                win.layouts.get_mut(&layout_id)
            } else {
                win.get_active_layout_mut()
            };
            if let Some(layout) = layout {
                layout.resize(new_width, new_height);
                layout.refresh_all();
            }
        }

        if matches!(
            self.direction,
            ResizeDirection::ResizeE | ResizeDirection::ResizeSE
        ) {
            let ids: Vec<WindowId> = self.resize_moving_e.iter().copied().collect();
            for id in ids {
                if let Some(w) = self.windows.get_mut(&id) {
                    let nl = w.get_left() + x_new_offset;
                    let nt = w.get_top();
                    w.move_to(nl, nt);
                }
            }
        }

        if matches!(
            self.direction,
            ResizeDirection::ResizeS | ResizeDirection::ResizeSE
        ) {
            let ids: Vec<WindowId> = self.resize_moving_s.iter().copied().collect();
            for id in ids {
                if let Some(w) = self.windows.get_mut(&id) {
                    let nl = w.get_left();
                    let nt = w.get_top() + y_new_offset;
                    w.move_to(nl, nt);
                }
            }
        }

        if matches!(
            self.direction,
            ResizeDirection::ResizeE | ResizeDirection::ResizeS | ResizeDirection::ResizeSE
        ) {
            let ids: Vec<WindowId> = self.resize_moving_se.iter().copied().collect();
            for id in ids {
                if let Some(w) = self.windows.get_mut(&id) {
                    let nl = w.get_left() + x_new_offset;
                    let nt = w.get_top() + y_new_offset;
                    w.move_to(nl, nt);
                }
            }
        }
    }

    /// Maximize `window_id` within its screen work area (`maximize`).
    pub fn maximize(&mut self, window_id: WindowId) {
        let Some(win) = self.windows.get(&window_id) else {
            return;
        };
        self.maximize_rect = SkinsRect::new(
            win.get_left(),
            win.get_top(),
            win.get_left() + win.get_width(),
            win.get_top() + win.get_height(),
        );
        let Some(layout_id) = win.get_active_layout().map(|l| l.id()) else {
            return;
        };
        let work_area = self.get_work_area(window_id);

        self.start_move(window_id);
        self.move_window(window_id, work_area.get_left(), work_area.get_top());
        self.stop_move();

        self.start_resize(window_id, layout_id, ResizeDirection::ResizeSE);
        self.resize(
            window_id,
            layout_id,
            work_area.get_width(),
            work_area.get_height(),
        );
        self.stop_resize();

        if let Some(win) = self.windows.get_mut(&window_id) {
            win.set_maximized(true);
        }
    }

    /// Restore `window_id` from its maximized state back to `m_maximizeRect` (`unmaximize`).
    pub fn unmaximize(&mut self, window_id: WindowId) {
        let Some(layout_id) = self
            .windows
            .get(&window_id)
            .and_then(|w| w.get_active_layout().map(|l| l.id()))
        else {
            return;
        };
        let restore_rect = self.maximize_rect;

        self.start_resize(window_id, layout_id, ResizeDirection::ResizeSE);
        self.resize(
            window_id,
            layout_id,
            restore_rect.get_width(),
            restore_rect.get_height(),
        );
        self.stop_resize();

        self.start_move(window_id);
        self.move_window(window_id, restore_rect.get_left(), restore_rect.get_top());
        self.stop_move();

        if let Some(win) = self.windows.get_mut(&window_id) {
            win.set_maximized(false);
        }
    }

    /// Raise all registered windows (`raiseAll`).
    pub fn raise_all(&mut self) {
        let ids: Vec<WindowId> = self.all_windows.iter().copied().collect();
        for id in ids {
            if let Some(win) = self.windows.get_mut(&id) {
                win.raise();
            }
        }
    }

    /// Show all registered windows (`showAll`).
    ///
    /// When `first_time` is `true`, only windows whose initial XML visibility is
    /// `true` are shown.
    pub fn show_all(&mut self, first_time: bool) {
        let ids: Vec<WindowId> = self.all_windows.iter().copied().collect();
        for id in ids {
            if let Some(win) = self.windows.get_mut(&id) {
                if win.get_initial_visibility() || !first_time {
                    win.show();
                }
            }
        }
    }

    /// Hide all registered windows (`hideAll`).
    pub fn hide_all(&mut self) {
        let ids: Vec<WindowId> = self.all_windows.iter().copied().collect();
        for id in ids {
            if let Some(win) = self.windows.get_mut(&id) {
                win.hide();
            }
        }
    }

    /// Synchronize windows with their visibility variable (`synchVisibility`).
    pub fn synch_visibility(&mut self) {
        let ids: Vec<WindowId> = self.all_windows.iter().copied().collect();
        for id in ids {
            if let Some(win) = self.windows.get_mut(&id) {
                if win.is_visible() {
                    win.inner_show();
                }
            }
        }
    }

    /// Save the current visibility of all registered windows (`saveVisibility`).
    pub fn save_visibility(&mut self) {
        self.saved_windows.clear();
        for &id in &self.all_windows {
            if let Some(win) = self.windows.get(&id) {
                if win.is_visible() {
                    self.saved_windows.insert(id);
                }
            }
        }
    }

    /// Restore the saved visibility of windows (`restoreVisibility`).
    ///
    /// Returns the number of windows restored.
    pub fn restore_visibility(&mut self) -> usize {
        let saved: Vec<WindowId> = self.saved_windows.iter().copied().collect();
        let mut restored = 0usize;
        for id in saved {
            if let Some(win) = self.windows.get_mut(&id) {
                win.show();
                restored += 1;
            }
        }
        restored
    }

    /// Raise the given window (`raise`).
    pub fn raise(&mut self, window_id: WindowId) {
        if let Some(win) = self.windows.get_mut(&window_id) {
            win.raise();
        }
    }

    /// Show the given window, applying static opacity if enabled (`show`).
    pub fn show(&mut self, window_id: WindowId) {
        let apply_opacity = self.is_opacity_needed();
        let alpha = self.alpha;
        if let Some(win) = self.windows.get_mut(&window_id) {
            if apply_opacity {
                win.set_opacity(alpha);
            }
            win.show();
        }
    }

    /// Hide the given window (`hide`).
    pub fn hide(&mut self, window_id: WindowId) {
        if let Some(win) = self.windows.get_mut(&window_id) {
            win.hide();
        }
    }

    /// Set/unset all registered windows on top (`setOnTop`).
    pub fn set_on_top(&mut self, on_top: bool) {
        self.var_on_top = on_top;
        let ids: Vec<WindowId> = self.all_windows.iter().copied().collect();
        for id in ids {
            if let Some(win) = self.windows.get_mut(&id) {
                win.toggle_on_top(on_top);
            }
        }
    }

    /// Toggle all windows on top (`toggleOnTop`).
    pub fn toggle_on_top(&mut self) {
        self.set_on_top(!self.var_on_top);
    }

    /// Whether windows are currently marked always-on-top (`vlc.isOnTop`).
    pub const fn is_on_top(&self) -> bool {
        self.var_on_top
    }

    /// Set the magnetism range of screen edges in pixels (`setMagnetValue`).
    pub fn set_magnet_value(&mut self, magnet: i32) {
        self.magnet = magnet;
    }

    /// Get the current magnetism range in pixels.
    pub const fn magnet_value(&self) -> i32 {
        self.magnet
    }

    /// Set the alpha value of static windows (`setAlphaValue`).
    pub fn set_alpha_value(&mut self, alpha: i32) {
        self.alpha = if self.opacity != FULL_OPACITY {
            self.opacity
        } else {
            alpha
        };
    }

    /// Set the alpha value of moving windows (`setMoveAlphaValue`).
    pub fn set_move_alpha_value(&mut self, move_alpha: i32) {
        self.move_alpha = if self.opacity != FULL_OPACITY {
            self.opacity
        } else {
            move_alpha
        };
    }

    /// Create the tooltip window with the default 500 ms delay (`createTooltip`).
    ///
    /// Returns `true` if a new tooltip was created, or `false` if one already exists.
    pub fn create_tooltip(&mut self, tip_font: GenericFont) -> bool {
        if self.tooltip.is_none() {
            self.tooltip = Some(Tooltip::new(tip_font, DEFAULT_TOOLTIP_DELAY_MS));
            true
        } else {
            false
        }
    }

    /// Show the tooltip window (`showTooltip`).
    pub fn show_tooltip(&mut self) {
        if let Some(tooltip) = self.tooltip.as_mut() {
            tooltip.show();
        }
    }

    /// Hide the tooltip window (`hideTooltip`).
    pub fn hide_tooltip(&mut self) {
        if let Some(tooltip) = self.tooltip.as_mut() {
            tooltip.hide();
        }
    }

    /// Inspect the managed tooltip, if created.
    pub const fn tooltip(&self) -> Option<&Tooltip> {
        self.tooltip.as_ref()
    }

    /// Add a layout to `window_id` and make it active (`addLayout`).
    pub fn add_layout(&mut self, window_id: WindowId, layout: GenericLayout) -> VlcResult<()> {
        let win = self
            .windows
            .get_mut(&window_id)
            .ok_or_else(|| VlcError::NotFound(format!("window {window_id} not registered")))?;
        win.set_active_layout(layout);
        Ok(())
    }

    /// Change the active layout of `window_id` and rebuild anchor dependencies (`setActiveLayout`).
    pub fn set_active_layout(
        &mut self,
        window_id: WindowId,
        layout: GenericLayout,
    ) -> VlcResult<()> {
        let win = self
            .windows
            .get_mut(&window_id)
            .ok_or_else(|| VlcError::NotFound(format!("window {window_id} not registered")))?;
        win.set_active_layout(layout);
        self.stop_move();
        Ok(())
    }

    /// Mark the given popup as active (`setActivePopup`).
    pub fn set_active_popup(&mut self, popup: Popup) {
        self.active_popup = Some(popup);
    }

    /// Clear the active popup.
    pub fn clear_active_popup(&mut self) {
        self.active_popup = None;
    }

    /// Return the active popup, or `None` if none is active (`getActivePopup`).
    pub const fn get_active_popup(&self) -> Option<&Popup> {
        self.active_popup.as_ref()
    }

    /// Return whether opacity updates are needed (`isOpacityNeeded`).
    pub const fn is_opacity_needed(&self) -> bool {
        self.opacity_enabled && (self.alpha != FULL_OPACITY || self.move_alpha != FULL_OPACITY)
    }

    /// Once a window is hidden, check if any `WindowType::TopWindow` remains visible (`onWindowHidden`).
    ///
    /// Returns `true` if no visible `TopWindow` remains and quit was requested.
    pub fn on_window_hidden(&mut self) -> bool {
        for &id in &self.all_windows {
            if let Some(win) = self.windows.get(&id) {
                if win.get_type() != WindowType::TopWindow {
                    continue;
                }
                if win.is_visible() {
                    return false;
                }
            }
        }
        self.quit_requested = true;
        true
    }

    /// Whether `on_window_hidden` triggered application quit.
    pub const fn is_quit_requested(&self) -> bool {
        self.quit_requested
    }

    /// Inspect current direct anchor dependencies for `window_id`.
    pub fn dependencies_of(&self, window_id: WindowId) -> Option<&BTreeSet<WindowId>> {
        self.dependencies.get(&window_id)
    }

    /// Inspect the current moving window set.
    pub const fn moving_windows(&self) -> &BTreeSet<WindowId> {
        &self.moving_windows
    }

    /// Inspect the saved maximize restore rectangle.
    pub const fn maximize_rect(&self) -> SkinsRect {
        self.maximize_rect
    }

    /// Recursively build a set of windows anchored to `window_id` (`buildDependSet`).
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

    /// Check screen-edge magnetism and inter-window anchor snapping (`checkAnchors`).
    fn check_anchors(&self, _window_id: WindowId, x_offset: &mut i32, y_offset: &mut i32) {
        // Check magnetism with screen edges if magnet is positive.
        if self.magnet > 0 {
            for &moving_id in &self.moving_windows {
                let Some(moving) = self.windows.get(&moving_id) else {
                    continue;
                };
                if !moving.is_visible() {
                    continue;
                }

                let work_area = self.get_work_area(moving_id);
                let new_left = moving.get_left() + *x_offset;
                let new_top = moving.get_top() + *y_offset;

                if new_left > work_area.get_left() - self.magnet
                    && new_left < work_area.get_left() + self.magnet
                {
                    *x_offset = work_area.get_left() - moving.get_left();
                }
                if new_top > work_area.get_top() - self.magnet
                    && new_top < work_area.get_top() + self.magnet
                {
                    *y_offset = work_area.get_top() - moving.get_top();
                }

                let right = work_area.get_left() + work_area.get_width();
                if new_left + moving.get_width() > right - self.magnet
                    && new_left + moving.get_width() < right + self.magnet
                {
                    *x_offset = right - moving.get_left() - moving.get_width();
                }

                let bottom = work_area.get_top() + work_area.get_height();
                if new_top + moving.get_height() > bottom - self.magnet
                    && new_top + moving.get_height() < bottom + self.magnet
                {
                    *y_offset = bottom - moving.get_top() - moving.get_height();
                }
            }
        }

        // Check anchoring against static visible windows.
        for &moving_id in &self.moving_windows {
            let Some(moving) = self.windows.get(&moving_id) else {
                continue;
            };
            if !moving.is_visible() {
                continue;
            }
            let Some(mov_layout) = moving.get_active_layout() else {
                continue;
            };
            let mov_pos = (mov_layout.get_left(), mov_layout.get_top());
            let mov_anchors = mov_layout.get_anchor_list();

            for &static_id in &self.all_windows {
                if self.moving_windows.contains(&static_id) {
                    continue;
                }
                let Some(static_win) = self.windows.get(&static_id) else {
                    continue;
                };
                if !static_win.is_visible() {
                    continue;
                }
                let Some(sta_layout) = static_win.get_active_layout() else {
                    continue;
                };
                let sta_pos = (sta_layout.get_left(), sta_layout.get_top());
                let sta_anchors = sta_layout.get_anchor_list();

                for mov_anchor in mov_anchors {
                    for sta_anchor in sta_anchors {
                        if sta_anchor.can_hang(sta_pos, mov_anchor, mov_pos, x_offset, y_offset) {
                            return;
                        } else {
                            let mut x_offset_temp = -(*x_offset);
                            let mut y_offset_temp = -(*y_offset);
                            if mov_anchor.can_hang(
                                mov_pos,
                                sta_anchor,
                                sta_pos,
                                &mut x_offset_temp,
                                &mut y_offset_temp,
                            ) {
                                *x_offset = -x_offset_temp;
                                *y_offset = -y_offset_temp;
                                return;
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_win_with_layout(
        id: WindowId,
        layout_id: LayoutId,
        left: i32,
        top: i32,
        width: i32,
        height: i32,
        anchors: Vec<Anchor>,
    ) -> TopWindow {
        let mut win = TopWindow::new(id, left, top, width, height, true, WindowType::TopWindow);
        let mut layout = GenericLayout::new(layout_id, id, width, height, 50, 2000, 50, 2000);
        for anchor in anchors {
            layout.add_anchor(anchor);
        }
        win.set_active_layout(layout);
        win
    }

    #[test]
    fn move_magnetism_and_anchor_snapping() {
        let mut wm = WindowManager::new();
        wm.set_default_work_area(SkinsRect::new(0, 0, 1000, 800));
        wm.set_magnet_value(12);

        // Main window anchored with high priority at its right-top corner (200, 0).
        let main_anchor = Anchor::point(200, 0, AnchorRefCorner::RightTop, 15, 10);
        let main = make_win_with_layout(1, 101, 100, 100, 200, 100, vec![main_anchor]);
        // Playlist window with lower priority anchor at its left-top corner (0, 0).
        let pl_anchor = Anchor::point(0, 0, AnchorRefCorner::LeftTop, 15, 5);
        let playlist = make_win_with_layout(2, 102, 500, 500, 150, 100, vec![pl_anchor]);

        wm.register_window(main);
        wm.register_window(playlist);

        // Move main near the left screen edge (within magnet=12 -> snaps to x=0).
        wm.start_move(1);
        wm.move_window(1, 8, 50);
        wm.stop_move();
        assert_eq!(wm.get_window(1).unwrap().get_left(), 0);
        assert_eq!(wm.get_window(1).unwrap().get_top(), 50);

        // Move playlist near main's right-top anchor (200, 50) -> snaps onto (200, 50).
        wm.start_move(2);
        wm.move_window(2, 194, 55);
        wm.stop_move();
        assert_eq!(wm.get_window(2).unwrap().get_left(), 200);
        assert_eq!(wm.get_window(2).unwrap().get_top(), 50);
        assert!(wm.dependencies_of(1).unwrap().contains(&2));

        // Moving main now drags the anchored playlist along with it.
        wm.start_move(1);
        wm.move_window(1, 40, 90);
        wm.stop_move();
        assert_eq!(wm.get_window(1).unwrap().get_left(), 40);
        assert_eq!(wm.get_window(2).unwrap().get_left(), 240);
        assert_eq!(wm.get_window(2).unwrap().get_top(), 90);
    }

    #[test]
    fn resize_propagates_to_anchored_east_south_windows() {
        let mut wm = WindowManager::new();
        let east_anchor = Anchor::point(200, 0, AnchorRefCorner::RightTop, 10, 10);
        let south_anchor = Anchor::point(0, 100, AnchorRefCorner::LeftBottom, 10, 10);
        let main = make_win_with_layout(1, 10, 100, 100, 200, 100, vec![east_anchor, south_anchor]);

        let east_child = make_win_with_layout(
            2,
            20,
            300,
            100,
            100,
            100,
            vec![Anchor::point(0, 0, AnchorRefCorner::LeftTop, 10, 1)],
        );
        let south_child = make_win_with_layout(
            3,
            30,
            100,
            200,
            200,
            80,
            vec![Anchor::point(0, 0, AnchorRefCorner::LeftTop, 10, 1)],
        );

        wm.register_window(main);
        wm.register_window(east_child);
        wm.register_window(south_child);
        wm.stop_move(); // Build initial dependency graph.

        wm.start_resize(1, 10, ResizeDirection::ResizeSE);
        wm.resize(1, 10, 250, 140);
        wm.stop_resize();

        assert_eq!(wm.get_window(1).unwrap().get_width(), 250);
        assert_eq!(wm.get_window(1).unwrap().get_height(), 140);
        assert_eq!(wm.get_window(2).unwrap().get_left(), 350);
        assert_eq!(wm.get_window(2).unwrap().get_top(), 100);
        assert_eq!(wm.get_window(3).unwrap().get_left(), 100);
        assert_eq!(wm.get_window(3).unwrap().get_top(), 240);
    }

    #[test]
    fn maximize_and_unmaximize_restore_original_bounds() {
        let mut wm = WindowManager::new();
        wm.set_default_work_area(SkinsRect::new(20, 30, 1300, 750));
        let main = make_win_with_layout(1, 11, 120, 140, 320, 180, Vec::new());
        wm.register_window(main);

        wm.maximize(1);
        let max_win = wm.get_window(1).unwrap();
        assert!(max_win.is_maximized());
        assert_eq!(max_win.get_left(), 20);
        assert_eq!(max_win.get_top(), 30);
        assert_eq!(max_win.get_width(), 1280);
        assert_eq!(max_win.get_height(), 720);

        wm.unmaximize(1);
        let rest_win = wm.get_window(1).unwrap();
        assert!(!rest_win.is_maximized());
        assert_eq!(rest_win.get_left(), 120);
        assert_eq!(rest_win.get_top(), 140);
        assert_eq!(rest_win.get_width(), 320);
        assert_eq!(rest_win.get_height(), 180);
    }

    #[test]
    fn opacity_visibility_tooltip_popup_and_quit() {
        let mut wm = WindowManager::with_opacity_config(true, None);
        wm.set_alpha_value(220);
        wm.set_move_alpha_value(160);
        assert!(wm.is_opacity_needed());

        let w1 = make_win_with_layout(1, 1, 0, 0, 100, 100, Vec::new());
        let mut w2 = TopWindow::new(2, 10, 10, 100, 100, false, WindowType::FscWindow);
        w2.set_active_layout(GenericLayout::new(2, 2, 100, 100, 50, 500, 50, 500));
        wm.register_window(w1);
        wm.register_window(w2);

        wm.start_move(1);
        assert_eq!(wm.get_window(1).unwrap().opacity(), 160);
        wm.stop_move();
        assert_eq!(wm.get_window(1).unwrap().opacity(), 220);

        wm.save_visibility();
        wm.hide_all();
        assert!(!wm.get_window(1).unwrap().is_visible());
        assert!(wm.on_window_hidden());
        assert!(wm.is_quit_requested());

        assert_eq!(wm.restore_visibility(), 1);
        assert!(wm.get_window(1).unwrap().is_visible());

        assert!(wm.create_tooltip(GenericFont::new("Sans", 11)));
        assert!(!wm.create_tooltip(GenericFont::new("Mono", 12)));
        wm.show_tooltip();
        assert!(wm.tooltip().unwrap().is_visible());
        assert_eq!(wm.tooltip().unwrap().delay_tick(), vlc_tick_from_ms(500));
        wm.hide_tooltip();
        assert!(!wm.tooltip().unwrap().is_visible());

        wm.set_active_popup(Popup::new(7, "audio_menu"));
        assert_eq!(wm.get_active_popup().unwrap().id, 7);
        wm.clear_active_popup();
        assert!(wm.get_active_popup().is_none());
    }
}
