//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/widgets/native/viewblockingrectangle.hpp`
//! (and its paired `ViewBlockingRectangle` state/scene-graph contract).
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/widgets/native/viewblockingrectangle.hpp`
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later

use std::cell::{Cell, RefCell};
use std::fmt;
use std::ops::{BitAnd, BitOr};
use std::rc::{Rc, Weak};

use crate::prelude::*;

/// RGBA color value corresponding to Qt `QColor`.
#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    /// Fully transparent color (`Qt::transparent`).
    pub const TRANSPARENT: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };

    /// Construct an RGBA color.
    pub const fn from_rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

impl Default for Color {
    fn default() -> Self {
        Self::TRANSPARENT
    }
}

/// 2D floating-point size corresponding to `QSizeF`.
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct SizeF {
    pub width: f64,
    pub height: f64,
}

impl SizeF {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// 2D floating-point point corresponding to `QPointF`.
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct PointF {
    pub x: f64,
    pub y: f64,
}

impl PointF {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D floating-point rectangle corresponding to `QRectF`.
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct RectF {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl RectF {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn size(&self) -> SizeF {
        SizeF::new(self.width, self.height)
    }

    pub const fn top_left(&self) -> PointF {
        PointF::new(self.x, self.y)
    }
}

/// Row-major 4x4 transformation matrix corresponding to `QMatrix4x4`.
///
/// Matches Qt's default constructor by initializing to the identity matrix.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Matrix4x4 {
    pub data: [[f64; 4]; 4],
}

impl Matrix4x4 {
    /// Identity 4x4 matrix.
    pub const fn identity() -> Self {
        Self {
            data: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        }
    }

    /// Construct from 4 rows.
    pub const fn from_rows(data: [[f64; 4]; 4]) -> Self {
        Self { data }
    }

    /// Construct a translation matrix with `(x, y, z)` in column 3.
    pub const fn from_translation(x: f64, y: f64, z: f64) -> Self {
        Self {
            data: [
                [1.0, 0.0, 0.0, x],
                [0.0, 1.0, 0.0, y],
                [0.0, 0.0, 1.0, z],
                [0.0, 0.0, 0.0, 1.0],
            ],
        }
    }

    /// Return row `index` (`0..4`).
    pub const fn row(&self, index: usize) -> [f64; 4] {
        self.data[index]
    }

    /// Extract viewport/scene `(x, y)` translation (`row(0)[3]`, `row(1)[3]`).
    pub const fn translation_xy(&self) -> PointF {
        PointF::new(self.data[0][3], self.data[1][3])
    }
}

impl Default for Matrix4x4 {
    fn default() -> Self {
        Self::identity()
    }
}

/// Bitflags corresponding to `QSGRenderNode::RenderingFlags`.
#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash, Default)]
pub struct RenderingFlags(pub u32);

impl RenderingFlags {
    pub const BOUNDED_RECT_RENDERING: Self = Self(1 << 0);
    pub const DEPTH_AWARE_RENDERING: Self = Self(1 << 1);
    pub const OPAQUE_RENDERING: Self = Self(1 << 2);
    pub const NO_EXTERNAL_RENDERING: Self = Self(1 << 3);

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl BitOr for RenderingFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitAnd for RenderingFlags {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

/// Render-pass state passed to `MatrixChangeObserverNode::render`,
/// corresponding to `QSGRenderNode::RenderState`.
#[derive(Clone, Debug, PartialEq)]
pub struct RenderState {
    pub combined_matrix: Option<Matrix4x4>,
    pub clip_rect: Option<RectF>,
    pub opacity: f64,
}

impl RenderState {
    pub fn new(combined_matrix: Option<Matrix4x4>) -> Self {
        Self {
            combined_matrix,
            clip_rect: None,
            opacity: 1.0,
        }
    }

    pub fn matrix(&self) -> Option<&Matrix4x4> {
        self.combined_matrix.as_ref()
    }
}

impl Default for RenderState {
    fn default() -> Self {
        Self::new(Some(Matrix4x4::identity()))
    }
}

/// Scene-graph render node that observes combined transform matrix changes.
///
/// Mirrors `MatrixChangeObserverNode` from `viewblockingrectangle.hpp`:
/// uses `QSGRenderNode`-style `render()` instead of `QSGTransformNode`
/// preprocess because Qt does not guarantee calling preprocess when the
/// combined matrix changes.
pub struct MatrixChangeObserverNode {
    callback: Box<dyn FnMut(&Matrix4x4)>,
    last_combined_matrix: Matrix4x4,
    owned_by_parent: bool,
}

impl fmt::Debug for MatrixChangeObserverNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MatrixChangeObserverNode")
            .field("last_combined_matrix", &self.last_combined_matrix)
            .field("owned_by_parent", &self.owned_by_parent)
            .finish()
    }
}

impl MatrixChangeObserverNode {
    /// Create a new observer node invoking `callback` whenever the combined
    /// matrix differs from the previously observed matrix.
    pub fn new<F>(callback: F) -> Self
    where
        F: FnMut(&Matrix4x4) + 'static,
    {
        Self {
            callback: Box::new(callback),
            last_combined_matrix: Matrix4x4::default(),
            owned_by_parent: false,
        }
    }

    /// Observe the combined matrix from `state`, firing the callback if changed.
    ///
    /// Returns `Ok(true)` if the matrix changed and the callback ran, `Ok(false)`
    /// if the matrix matched `last_combined_matrix`, or `Err(VlcError::InvalidArg)`
    /// if `state.matrix()` is `None` (matching upstream `assert(matrix())`).
    pub fn render(&mut self, state: &RenderState) -> VlcResult<bool> {
        let m = state
            .matrix()
            .ok_or_else(|| VlcError::InvalidArg("RenderState missing combined matrix".into()))?;
        if self.last_combined_matrix != *m {
            (self.callback)(m);
            self.last_combined_matrix = *m;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Enable all optimizations, as this node renders no geometry itself.
    pub const fn flags(&self) -> RenderingFlags {
        RenderingFlags(
            RenderingFlags::BOUNDED_RECT_RENDERING.bits()
                | RenderingFlags::DEPTH_AWARE_RENDERING.bits()
                | RenderingFlags::OPAQUE_RENDERING.bits()
                | RenderingFlags::NO_EXTERNAL_RENDERING.bits(),
        )
    }

    pub const fn last_combined_matrix(&self) -> &Matrix4x4 {
        &self.last_combined_matrix
    }

    pub fn set_owned_by_parent(&mut self, owned: bool) {
        self.owned_by_parent = owned;
    }

    pub const fn owned_by_parent(&self) -> bool {
        self.owned_by_parent
    }
}

/// Graphics API backend classification for `ViewBlockingRectangle::updatePaintNode`.
#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash, Default)]
pub enum GraphicsApi {
    #[default]
    Hardware,
    Software,
    IncompatibleOpenVg,
}

/// Context passed into `ViewBlockingRectangle::update_paint_node`.
#[derive(Clone, Debug, PartialEq)]
pub struct UpdatePaintNodeData {
    pub has_window: bool,
    pub graphics_api: GraphicsApi,
    pub scene_origin: PointF,
}

impl Default for UpdatePaintNodeData {
    fn default() -> Self {
        Self {
            has_window: true,
            graphics_api: GraphicsApi::Hardware,
            scene_origin: PointF::new(0.0, 0.0),
        }
    }
}

/// Hardware rectangle scene-graph node (`QSGRectangleNode` representation).
#[derive(Debug)]
pub struct RectangleNode {
    pub rect: RectF,
    pub color: Color,
    pub blending: bool,
    pub observer: Option<Box<MatrixChangeObserverNode>>,
}

/// Software-rasterizer scene-graph node (`SoftwareRenderNode` representation).
#[derive(Debug)]
pub struct SoftwareRenderNode {
    pub rect: RectF,
    pub color: Color,
    pub window_bound: bool,
    pub dirty_geometry: bool,
    pub dirty_material: bool,
    pub dirty_force_update: bool,
    pub observer: Option<Box<MatrixChangeObserverNode>>,
}

impl SoftwareRenderNode {
    pub const fn flags(&self) -> RenderingFlags {
        RenderingFlags(
            RenderingFlags::BOUNDED_RECT_RENDERING.bits()
                | RenderingFlags::DEPTH_AWARE_RENDERING.bits()
                | RenderingFlags::OPAQUE_RENDERING.bits(),
        )
    }

    pub fn set_rect(&mut self, rect: RectF) {
        if self.rect != rect {
            self.rect = rect;
            self.dirty_geometry = true;
        }
    }

    pub fn set_color(&mut self, color: Color) {
        if self.color != color {
            self.color = color;
            self.dirty_material = true;
        }
    }

    pub fn set_window_bound(&mut self, bound: bool) {
        if self.window_bound != bound {
            self.window_bound = bound;
            self.dirty_force_update = true;
        }
    }
}

/// Scene-graph node union returned by `ViewBlockingRectangle::update_paint_node`.
#[derive(Debug)]
pub enum SceneNode {
    Rectangle(RectangleNode),
    SoftwareRender(SoftwareRenderNode),
    Observer(MatrixChangeObserverNode),
}

impl SceneNode {
    /// Invoke `render()` if this node is or owns a `MatrixChangeObserverNode`.
    pub fn observe_render(&mut self, state: &RenderState) -> VlcResult<bool> {
        match self {
            Self::Observer(node) => node.render(state),
            Self::Rectangle(rect) => match rect.observer.as_deref_mut() {
                Some(obs) => obs.render(state),
                None => Ok(false),
            },
            Self::SoftwareRender(sw) => match sw.observer.as_deref_mut() {
                Some(obs) => obs.render(state),
                None => Ok(false),
            },
        }
    }
}

/// Shared state bridged between `ViewBlockingRectangle` and any live
/// `MatrixChangeObserverNode` (mirrors `QPointer<ViewBlockingRectangle>`).
#[derive(Default)]
struct RenderPositionBridge {
    position: Cell<PointF>,
    scene_position_signal_count: Cell<u64>,
    scene_position_callbacks: RefCell<Vec<Box<dyn FnMut(PointF)>>>,
}

/// Quick item rectangle that punches/blocks the view surface behind QML content
/// (`ViewBlockingRectangle` in `viewblockingrectangle.hpp`).
pub struct ViewBlockingRectangle {
    color: Color,
    window_changed: bool,
    rendering_enabled: bool,
    update_render_position: bool,
    render_size: SizeF,
    position_bridge: Rc<RenderPositionBridge>,
    has_contents: bool,
    visible: bool,
    bounds: RectF,
    scene_origin: PointF,
    needs_update: bool,
    color_changed_callbacks: Vec<Box<dyn FnMut(Color)>>,
    rendering_enabled_callbacks: Vec<Box<dyn FnMut(bool)>>,
    color_signal_count: u64,
    rendering_enabled_signal_count: u64,
}

impl fmt::Debug for ViewBlockingRectangle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ViewBlockingRectangle")
            .field("color", &self.color)
            .field("window_changed", &self.window_changed)
            .field("rendering_enabled", &self.rendering_enabled)
            .field("update_render_position", &self.update_render_position)
            .field("render_size", &self.render_size)
            .field("render_position", &self.position_bridge.position.get())
            .field("has_contents", &self.has_contents)
            .field("visible", &self.visible)
            .field("bounds", &self.bounds)
            .finish()
    }
}

impl Default for ViewBlockingRectangle {
    fn default() -> Self {
        Self::new()
    }
}

impl ViewBlockingRectangle {
    /// Construct a new `ViewBlockingRectangle` with default properties matching
    /// upstream `ViewBlockingRectangle::ViewBlockingRectangle(QQuickItem *)`:
    /// - `color = transparent`
    /// - `rendering_enabled = true`
    /// - `update_render_position = false`
    /// - `render_position = (-1.0, -1.0)`
    pub fn new() -> Self {
        let rendering_enabled = true;
        let update_render_position = false;
        let bridge = Rc::new(RenderPositionBridge {
            position: Cell::new(PointF::new(-1.0, -1.0)),
            scene_position_signal_count: Cell::new(0),
            scene_position_callbacks: RefCell::new(Vec::new()),
        });

        Self {
            color: Color::TRANSPARENT,
            window_changed: false,
            rendering_enabled,
            update_render_position,
            render_size: SizeF::default(),
            position_bridge: bridge,
            has_contents: rendering_enabled || update_render_position,
            visible: true,
            bounds: RectF::default(),
            scene_origin: PointF::new(0.0, 0.0),
            needs_update: false,
            color_changed_callbacks: Vec::new(),
            rendering_enabled_callbacks: Vec::new(),
            color_signal_count: 0,
            rendering_enabled_signal_count: 0,
        }
    }

    pub const fn color(&self) -> Color {
        self.color
    }

    /// Set rectangle fill color, scheduling an item update and emitting `colorChanged`.
    pub fn set_color(&mut self, color: Color) {
        if self.color != color {
            self.color = color;
            self.needs_update = true;
            self.color_signal_count += 1;
            for cb in &mut self.color_changed_callbacks {
                cb(color);
            }
        }
    }

    pub const fn rendering_enabled(&self) -> bool {
        self.rendering_enabled
    }

    /// Enable or disable rendering while preserving `ItemHasContents` if
    /// `update_render_position` is active. Emits `renderingEnabledChanged`.
    pub fn set_rendering_enabled(&mut self, enabled: bool) {
        if self.rendering_enabled == enabled {
            return;
        }

        self.rendering_enabled = enabled;
        if enabled {
            self.has_contents = true;
            if self.visible {
                self.needs_update = true;
            }
        } else if !self.update_render_position {
            self.has_contents = false;
        }

        self.rendering_enabled_signal_count += 1;
        for cb in &mut self.rendering_enabled_callbacks {
            cb(enabled);
        }
    }

    /// Opt-in tracking of scene render position via `MatrixChangeObserverNode`.
    pub fn set_update_render_position(&mut self, update: bool) {
        if self.update_render_position == update {
            return;
        }

        self.update_render_position = update;
        if update {
            self.has_contents = true;
            if self.visible {
                self.needs_update = true;
            }
        } else if !self.rendering_enabled {
            self.has_contents = false;
        }
    }

    pub const fn update_render_position(&self) -> bool {
        self.update_render_position
    }

    /// Last recorded render size (updated from the render thread / `component_complete`).
    pub const fn render_size(&self) -> SizeF {
        self.render_size
    }

    /// Last recorded render position in scene coordinates (defaults to `(-1.0, -1.0)`).
    pub fn render_position(&self) -> PointF {
        self.position_bridge.position.get()
    }

    pub const fn has_contents(&self) -> bool {
        self.has_contents
    }

    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub const fn bounding_rect(&self) -> RectF {
        self.bounds
    }

    pub fn set_bounding_rect(&mut self, bounds: RectF) {
        self.bounds = bounds;
    }

    pub fn set_scene_origin(&mut self, origin: PointF) {
        self.scene_origin = origin;
    }

    pub const fn needs_update(&self) -> bool {
        self.needs_update
    }

    pub fn clear_needs_update(&mut self) {
        self.needs_update = false;
    }

    /// Notify the item that its `QQuickWindow` changed.
    pub fn notify_window_changed(&mut self, has_window: bool) {
        if has_window {
            self.has_contents = true;
            self.window_changed = true;
        }
    }

    /// Mirrors `QQuickItem::componentComplete()` override.
    pub fn component_complete(&mut self) {
        if self.visible {
            self.render_size = self.bounds.size();
            if self.update_render_position {
                self.position_bridge.position.set(self.scene_origin);
            }
        }
    }

    /// Connect a listener for the `scenePositionHasChanged()` signal.
    pub fn on_scene_position_changed<F>(&mut self, callback: F)
    where
        F: FnMut(PointF) + 'static,
    {
        self.position_bridge
            .scene_position_callbacks
            .borrow_mut()
            .push(Box::new(callback));
    }

    /// Connect a listener for the `colorChanged()` signal.
    pub fn on_color_changed<F>(&mut self, callback: F)
    where
        F: FnMut(Color) + 'static,
    {
        self.color_changed_callbacks.push(Box::new(callback));
    }

    /// Connect a listener for the `renderingEnabledChanged()` signal.
    pub fn on_rendering_enabled_changed<F>(&mut self, callback: F)
    where
        F: FnMut(bool) + 'static,
    {
        self.rendering_enabled_callbacks.push(Box::new(callback));
    }

    pub fn scene_position_signal_count(&self) -> u64 {
        self.position_bridge.scene_position_signal_count.get()
    }

    pub const fn color_signal_count(&self) -> u64 {
        self.color_signal_count
    }

    pub const fn rendering_enabled_signal_count(&self) -> u64 {
        self.rendering_enabled_signal_count
    }

    fn create_observer_node(&self) -> MatrixChangeObserverNode {
        let weak: Weak<RenderPositionBridge> = Rc::downgrade(&self.position_bridge);
        let mut node = MatrixChangeObserverNode::new(move |matrix: &Matrix4x4| {
            if let Some(bridge) = weak.upgrade() {
                let pos = matrix.translation_xy();
                bridge.position.set(pos);
                bridge
                    .scene_position_signal_count
                    .set(bridge.scene_position_signal_count.get() + 1);
                if let Ok(mut callbacks) = bridge.scene_position_callbacks.try_borrow_mut() {
                    for cb in callbacks.iter_mut() {
                        cb(pos);
                    }
                }
            }
        });
        node.set_owned_by_parent(true);
        node
    }

    /// Synchronize/create/update the scene-graph node, mirroring
    /// `ViewBlockingRectangle::updatePaintNode(QSGNode *, UpdatePaintNodeData *)`.
    pub fn update_paint_node(
        &mut self,
        mut old_node: Option<SceneNode>,
        data: &UpdatePaintNodeData,
    ) -> VlcResult<Option<SceneNode>> {
        if !data.has_window {
            return Err(VlcError::InvalidArg(
                "ViewBlockingRectangle::update_paint_node requires an active window".into(),
            ));
        }

        let software_mode = data.graphics_api == GraphicsApi::Software;

        if self.rendering_enabled {
            let mismatch = match &old_node {
                Some(SceneNode::SoftwareRender(_)) => !software_mode,
                Some(SceneNode::Rectangle(_)) => software_mode,
                Some(SceneNode::Observer(_)) => true,
                None => false,
            };
            if mismatch {
                old_node = None;
            }
        } else {
            let should_drop = match &old_node {
                Some(SceneNode::Rectangle(_)) | Some(SceneNode::SoftwareRender(_)) => true,
                Some(SceneNode::Observer(_)) => !self.update_render_position,
                None => false,
            };
            if should_drop {
                old_node = None;
            }
            if !self.update_render_position {
                return Ok(None);
            }
        }

        if old_node.is_none() {
            let observer_node = if self.update_render_position {
                self.position_bridge.position.set(data.scene_origin);
                Some(self.create_observer_node())
            } else {
                None
            };

            if self.rendering_enabled {
                if software_mode {
                    old_node = Some(SceneNode::SoftwareRender(SoftwareRenderNode {
                        rect: RectF::default(),
                        color: Color::TRANSPARENT,
                        window_bound: true,
                        dirty_geometry: false,
                        dirty_material: false,
                        dirty_force_update: false,
                        observer: observer_node.map(Box::new),
                    }));
                } else if data.graphics_api == GraphicsApi::IncompatibleOpenVg {
                    self.has_contents = false;
                    return Ok(None);
                } else {
                    old_node = Some(SceneNode::Rectangle(RectangleNode {
                        rect: RectF::default(),
                        color: Color::TRANSPARENT,
                        blending: false,
                        observer: observer_node.map(Box::new),
                    }));
                }
            } else if let Some(obs) = observer_node {
                old_node = Some(SceneNode::Observer(obs));
            }
        } else if self.rendering_enabled {
            let obs_slot = match &mut old_node {
                Some(SceneNode::Rectangle(r)) => Some(&mut r.observer),
                Some(SceneNode::SoftwareRender(s)) => Some(&mut s.observer),
                _ => None,
            };
            if let Some(slot) = obs_slot {
                if self.update_render_position {
                    if slot.is_none() {
                        *slot = Some(Box::new(self.create_observer_node()));
                    }
                } else {
                    *slot = None;
                }
            }
        }

        let rect = self.bounds;
        self.render_size = rect.size();
        self.needs_update = false;

        if self.rendering_enabled {
            match old_node {
                Some(SceneNode::SoftwareRender(mut sw)) => {
                    sw.set_rect(rect);
                    sw.set_color(self.color);
                    if self.window_changed {
                        sw.set_window_bound(true);
                        self.window_changed = false;
                    }
                    Ok(Some(SceneNode::SoftwareRender(sw)))
                }
                Some(SceneNode::Rectangle(mut r)) => {
                    if r.rect != rect {
                        r.rect = rect;
                    }
                    if r.color != self.color {
                        r.color = self.color;
                        r.blending = false;
                    }
                    Ok(Some(SceneNode::Rectangle(r)))
                }
                other => Ok(other),
            }
        } else if self.update_render_position {
            Ok(old_node)
        } else {
            self.has_contents = false;
            Ok(None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_properties_and_component_complete() {
        let mut vbr = ViewBlockingRectangle::new();
        assert_eq!(vbr.color(), Color::TRANSPARENT);
        assert!(vbr.rendering_enabled());
        assert!(!vbr.update_render_position());
        assert_eq!(vbr.render_position(), PointF::new(-1.0, -1.0));
        assert!(vbr.has_contents());

        vbr.set_bounding_rect(RectF::new(10.0, 20.0, 640.0, 360.0));
        vbr.set_scene_origin(PointF::new(12.0, 24.0));
        vbr.set_update_render_position(true);
        vbr.component_complete();

        assert_eq!(vbr.render_size(), SizeF::new(640.0, 360.0));
        assert_eq!(vbr.render_position(), PointF::new(12.0, 24.0));
    }

    #[test]
    fn matrix_observer_node_flags_and_change_detection() {
        let mut observed = Vec::new();
        let observed_ref = Rc::new(RefCell::new(Vec::new()));
        let sink = Rc::clone(&observed_ref);

        let mut node = MatrixChangeObserverNode::new(move |m| {
            sink.borrow_mut().push(m.translation_xy());
        });

        let flags = node.flags();
        assert!(flags.contains(RenderingFlags::BOUNDED_RECT_RENDERING));
        assert!(flags.contains(RenderingFlags::DEPTH_AWARE_RENDERING));
        assert!(flags.contains(RenderingFlags::OPAQUE_RENDERING));
        assert!(flags.contains(RenderingFlags::NO_EXTERNAL_RENDERING));

        // Identity matches default `last_combined_matrix`, so no callback fires.
        let id_state = RenderState::new(Some(Matrix4x4::identity()));
        assert_eq!(node.render(&id_state).unwrap(), false);
        assert!(observed_ref.borrow().is_empty());

        // Missing matrix yields an error.
        let empty_state = RenderState::new(None);
        assert!(node.render(&empty_state).is_err());

        // Translated matrix triggers callback once per unique change.
        let m1 = Matrix4x4::from_translation(150.0, 80.0, 0.0);
        assert_eq!(node.render(&RenderState::new(Some(m1))).unwrap(), true);
        assert_eq!(node.render(&RenderState::new(Some(m1))).unwrap(), false);

        observed.extend(observed_ref.borrow().iter().copied());
        assert_eq!(observed, vec![PointF::new(150.0, 80.0)]);
    }

    #[test]
    fn update_paint_node_tracks_position_and_switches_modes() {
        let mut vbr = ViewBlockingRectangle::new();
        vbr.set_bounding_rect(RectF::new(0.0, 0.0, 320.0, 240.0));
        vbr.set_color(Color::from_rgba(0, 0, 0, 255));
        vbr.set_update_render_position(true);

        let hw_data = UpdatePaintNodeData {
            has_window: true,
            graphics_api: GraphicsApi::Hardware,
            scene_origin: PointF::new(5.0, 6.0),
        };
        let mut node = vbr.update_paint_node(None, &hw_data).unwrap().unwrap();
        assert_eq!(vbr.render_position(), PointF::new(5.0, 6.0));
        assert_eq!(vbr.render_size(), SizeF::new(320.0, 240.0));

        match &node {
            SceneNode::Rectangle(r) => {
                assert!(!r.blending);
                assert_eq!(r.color, Color::from_rgba(0, 0, 0, 255));
                assert!(r.observer.is_some());
            }
            other => panic!("expected Rectangle node, got {other:?}"),
        }

        // Render-thread matrix update updates `render_position` and emits signal.
        let moved = Matrix4x4::from_translation(42.0, 99.0, 0.0);
        assert!(node.observe_render(&RenderState::new(Some(moved))).unwrap());
        assert_eq!(vbr.render_position(), PointF::new(42.0, 99.0));
        assert_eq!(vbr.scene_position_signal_count(), 1);

        // Disabling rendering while keeping `update_render_position` returns a standalone Observer.
        vbr.set_rendering_enabled(false);
        assert!(vbr.has_contents());
        assert_eq!(vbr.rendering_enabled_signal_count(), 1);
        let obs_only = vbr.update_paint_node(Some(node), &hw_data).unwrap().unwrap();
        assert!(matches!(obs_only, SceneNode::Observer(_)));
    }

    #[test]
    fn incompatible_openvg_disables_contents_and_software_node_works() {
        let mut vbr = ViewBlockingRectangle::new();
        let ovg_data = UpdatePaintNodeData {
            has_window: true,
            graphics_api: GraphicsApi::IncompatibleOpenVg,
            scene_origin: PointF::default(),
        };
        assert!(vbr.update_paint_node(None, &ovg_data).unwrap().is_none());
        assert!(!vbr.has_contents());

        vbr.notify_window_changed(true);
        assert!(vbr.has_contents());
        vbr.set_color(Color::from_rgba(12, 34, 56, 255));
        let sw_data = UpdatePaintNodeData {
            has_window: true,
            graphics_api: GraphicsApi::Software,
            scene_origin: PointF::default(),
        };
        let sw_node = vbr.update_paint_node(None, &sw_data).unwrap().unwrap();
        assert!(matches!(sw_node, SceneNode::SoftwareRender(_)));
    }
}
