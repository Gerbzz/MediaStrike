//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/widgets/native/viewblockingrectangle.cpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/qt/widgets/native/viewblockingrectangle.cpp`
//! - Companion header: `modules/gui/qt/widgets/native/viewblockingrectangle.hpp`
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! Implements [`ViewBlockingRectangle`], [`SoftwareRenderNode`], and [`MatrixChangeObserverNode`]
//! for Qt Quick scene-graph view-blocking rectangles across hardware (`QSGRectangleNode`) and
//! software (`QPainter`-backed `QSGRenderNode`) rendering paths, including optional scene-matrix
//! position tracking and incompatible adaptation (e.g., OpenVG sentinel material) handling.

#[allow(unused_imports)]
use crate::prelude::*;

use std::ops::{BitAnd, BitOr, BitOrAssign};
use std::sync::{Arc, Mutex};

/// Graphics backend reported by the scene graph renderer interface (`QSGRendererInterface::GraphicsApi`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum GraphicsApi {
    #[default]
    Unknown,
    Software,
    OpenVg,
    OpenGl,
    Direct3d11,
    Vulkan,
    Metal,
}

/// Scene-graph node classification (`QSGNode::NodeType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum NodeType {
    BasicNodeType,
    GeometryNodeType,
    TransformNodeType,
    ClipNodeType,
    OpacityNodeType,
    RenderNodeType,
}

/// Painter composition mode (`QPainter::CompositionMode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CompositionMode {
    #[default]
    SourceOver,
    Source,
}

/// Painter clip operation (`Qt::ClipOperation`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ClipOperation {
    #[default]
    NoClip,
    ReplaceClip,
    IntersectClip,
}

/// Rendering capability flags (`QSGRenderNode::RenderingFlags`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct RenderingFlags(pub u32);

impl RenderingFlags {
    pub const BOUNDED_RECT_RENDERING: Self = Self(1 << 0);
    pub const DEPTH_AWARE_RENDERING: Self = Self(1 << 1);
    pub const OPAQUE_RENDERING: Self = Self(1 << 2);
    pub const NO_EXTERNAL_RENDERING: Self = Self(1 << 3);

    pub const fn empty() -> Self {
        Self(0)
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

impl BitOr for RenderingFlags {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for RenderingFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for RenderingFlags {
    type Output = Self;
    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

/// Scene-graph dirty state flags (`QSGNode::DirtyStateBit`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DirtyFlags(pub u32);

impl DirtyFlags {
    pub const DIRTY_GEOMETRY: Self = Self(1 << 0);
    pub const DIRTY_MATERIAL: Self = Self(1 << 1);
    pub const DIRTY_FORCE_UPDATE: Self = Self(1 << 2);

    pub const fn empty() -> Self {
        Self(0)
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

impl BitOr for DirtyFlags {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for DirtyFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

/// `QQuickItem` flags (`QQuickItem::Flag`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ItemFlags(pub u32);

impl ItemFlags {
    pub const ITEM_HAS_CONTENTS: Self = Self(1 << 0);

    pub const fn empty() -> Self {
        Self(0)
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub fn set(&mut self, flag: Self, enabled: bool) {
        if enabled {
            self.0 |= flag.0;
        } else {
            self.0 &= !flag.0;
        }
    }
}

/// `QSGNode` flags (`QSGNode::Flag`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct NodeFlags(pub u32);

impl NodeFlags {
    pub const OWNED_BY_PARENT: Self = Self(1 << 0);

    pub const fn empty() -> Self {
        Self(0)
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub fn set(&mut self, flag: Self, enabled: bool) {
        if enabled {
            self.0 |= flag.0;
        } else {
            self.0 &= !flag.0;
        }
    }
}

/// `QSGMaterial` flags (`QSGMaterial::Flag`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MaterialFlags(pub u32);

impl MaterialFlags {
    pub const BLENDING: Self = Self(1 << 0);

    pub const fn empty() -> Self {
        Self(0)
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub fn set(&mut self, flag: Self, enabled: bool) {
        if enabled {
            self.0 |= flag.0;
        } else {
            self.0 &= !flag.0;
        }
    }
}

/// RGBA color mirroring `QColor`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const TRANSPARENT: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

impl Default for Color {
    fn default() -> Self {
        Self::TRANSPARENT
    }
}

/// 2D floating-point point mirroring `QPointF`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PointF {
    pub x: f64,
    pub y: f64,
}

impl PointF {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D floating-point size mirroring `QSizeF`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct SizeF {
    pub width: f64,
    pub height: f64,
}

impl SizeF {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Integer 2D rectangle mirroring `QRect`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Floating-point 2D rectangle mirroring `QRectF`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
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

    /// Converts to an integer [`Rect`] matching `QRectF::toRect()` edge rounding.
    pub fn to_rect(&self) -> Rect {
        let rx = self.x.round() as i32;
        let ry = self.y.round() as i32;
        let rw = (self.x + self.width).round() as i32 - rx;
        let rh = (self.y + self.height).round() as i32 - ry;
        Rect::new(rx, ry, rw, rh)
    }
}

/// Clip region mirroring `QRegion`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ClipRegion {
    pub rects: Vec<Rect>,
}

impl ClipRegion {
    pub fn new(rects: Vec<Rect>) -> Self {
        Self { rects }
    }

    pub fn is_empty(&self) -> bool {
        self.rects.is_empty()
    }
}

/// 2D affine transform mirroring `QTransform`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct Transform2D {
    pub m11: f64,
    pub m12: f64,
    pub m21: f64,
    pub m22: f64,
    pub dx: f64,
    pub dy: f64,
}

impl Default for Transform2D {
    fn default() -> Self {
        Self {
            m11: 1.0,
            m12: 0.0,
            m21: 0.0,
            m22: 1.0,
            dx: 0.0,
            dy: 0.0,
        }
    }
}

/// 4x4 row-major matrix mirroring `QMatrix4x4`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct Matrix4x4 {
    pub data: [[f64; 4]; 4],
}

impl Matrix4x4 {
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

    pub const fn translation(x: f64, y: f64, z: f64) -> Self {
        Self {
            data: [
                [1.0, 0.0, 0.0, x],
                [0.0, 1.0, 0.0, y],
                [0.0, 0.0, 1.0, z],
                [0.0, 0.0, 0.0, 1.0],
            ],
        }
    }

    pub const fn row(&self, index: usize) -> Option<&[f64; 4]> {
        if index < 4 {
            Some(&self.data[index])
        } else {
            None
        }
    }

    pub const fn to_transform(&self) -> Transform2D {
        Transform2D {
            m11: self.data[0][0],
            m12: self.data[1][0],
            m21: self.data[0][1],
            m22: self.data[1][1],
            dx: self.data[0][3],
            dy: self.data[1][3],
        }
    }
}

impl Default for Matrix4x4 {
    fn default() -> Self {
        Self::identity()
    }
}

/// Recorded draw operation emitted by [`SoftwarePainter`].
#[derive(Debug, Clone, PartialEq)]
pub enum PainterCommand {
    SetCompositionMode(CompositionMode),
    SetClipRegion {
        region: ClipRegion,
        op: ClipOperation,
    },
    SetTransform(Transform2D),
    SetOpacity(f64),
    FillRect {
        rect: Rect,
        color: Color,
    },
}

/// Software raster painter mirroring `QPainter` for `SoftwareRenderNode::render`.
#[derive(Debug, Clone, PartialEq)]
pub struct SoftwarePainter {
    pub composition_mode: CompositionMode,
    pub clip_region: Option<ClipRegion>,
    pub clip_operation: ClipOperation,
    pub transform: Transform2D,
    pub opacity: f64,
    pub commands: Vec<PainterCommand>,
}

impl Default for SoftwarePainter {
    fn default() -> Self {
        Self {
            composition_mode: CompositionMode::SourceOver,
            clip_region: None,
            clip_operation: ClipOperation::NoClip,
            transform: Transform2D::default(),
            opacity: 1.0,
            commands: Vec::new(),
        }
    }
}

impl SoftwarePainter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_composition_mode(&mut self, mode: CompositionMode) {
        self.composition_mode = mode;
        self.commands.push(PainterCommand::SetCompositionMode(mode));
    }

    pub fn set_clip_region(&mut self, region: ClipRegion, op: ClipOperation) {
        self.clip_region = Some(region.clone());
        self.clip_operation = op;
        self.commands
            .push(PainterCommand::SetClipRegion { region, op });
    }

    pub fn set_transform(&mut self, transform: Transform2D) {
        self.transform = transform;
        self.commands.push(PainterCommand::SetTransform(transform));
    }

    pub fn set_opacity(&mut self, opacity: f64) {
        self.opacity = opacity;
        self.commands.push(PainterCommand::SetOpacity(opacity));
    }

    pub fn fill_rect(&mut self, rect: Rect, color: Color) {
        self.commands
            .push(PainterCommand::FillRect { rect, color });
    }
}

/// Scene-graph render state passed to [`SoftwareRenderNode::render`] (`QSGRenderNode::RenderState`).
#[derive(Debug, Clone, PartialEq)]
pub struct RenderState {
    pub matrix: Matrix4x4,
    pub clip_region: Option<ClipRegion>,
    pub inherited_opacity: f64,
}

impl Default for RenderState {
    fn default() -> Self {
        Self {
            matrix: Matrix4x4::identity(),
            clip_region: None,
            inherited_opacity: 1.0,
        }
    }
}

/// Material configuration mirroring `QSGMaterial`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Material {
    pub flags: MaterialFlags,
}

impl Material {
    pub fn new() -> Self {
        Self {
            flags: MaterialFlags::BLENDING,
        }
    }

    pub fn set_flag(&mut self, flag: MaterialFlags, enabled: bool) {
        self.flags.set(flag, enabled);
    }

    pub const fn has_flag(&self, flag: MaterialFlags) -> bool {
        self.flags.contains(flag)
    }
}

/// Material slot on a [`RectangleNode`], accounting for Qt's null or OpenVG sentinel pointer `(QSGMaterial*)1`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MaterialSlot {
    Null,
    OpenVgSentinel,
    Valid(Material),
}

impl MaterialSlot {
    pub fn as_valid_mut(&mut self) -> Option<&mut Material> {
        match self {
            Self::Valid(m) => Some(m),
            Self::Null | Self::OpenVgSentinel => None,
        }
    }

    pub const fn as_valid(&self) -> Option<&Material> {
        match self {
            Self::Valid(m) => Some(m),
            Self::Null | Self::OpenVgSentinel => None,
        }
    }
}

/// Material provisioning mode for a [`QuickWindow`] when creating rectangle nodes.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MaterialProvisioning {
    #[default]
    Valid,
    Null,
    OpenVgSentinel,
}

/// Window context mirroring `QQuickWindow` + `QSGRendererInterface`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QuickWindow {
    pub id: u64,
    pub graphics_api: GraphicsApi,
    pub material_provisioning: MaterialProvisioning,
}

impl QuickWindow {
    pub const fn new(id: u64, graphics_api: GraphicsApi) -> Self {
        Self {
            id,
            graphics_api,
            material_provisioning: MaterialProvisioning::Valid,
        }
    }

    pub const fn with_material_provisioning(mut self, mode: MaterialProvisioning) -> Self {
        self.material_provisioning = mode;
        self
    }

    pub fn create_rectangle_node(&self) -> RectangleNode {
        let material = match self.material_provisioning {
            MaterialProvisioning::Valid => MaterialSlot::Valid(Material::new()),
            MaterialProvisioning::Null => MaterialSlot::Null,
            MaterialProvisioning::OpenVgSentinel => MaterialSlot::OpenVgSentinel,
        };
        RectangleNode::new(material)
    }
}

/// Render-node observer that fires a callback whenever the combined scene-graph matrix changes.
pub struct MatrixChangeObserverNode {
    flags: NodeFlags,
    callback: Box<dyn FnMut(&Matrix4x4) + Send>,
    last_combined_matrix: Matrix4x4,
}

impl MatrixChangeObserverNode {
    pub fn new<F>(callback: F) -> Self
    where
        F: FnMut(&Matrix4x4) + Send + 'static,
    {
        Self {
            flags: NodeFlags::empty(),
            callback: Box::new(callback),
            last_combined_matrix: Matrix4x4::identity(),
        }
    }

    pub fn set_flag(&mut self, flag: NodeFlags, enabled: bool) {
        self.flags.set(flag, enabled);
    }

    pub const fn has_flag(&self, flag: NodeFlags) -> bool {
        self.flags.contains(flag)
    }

    pub const fn node_type(&self) -> NodeType {
        NodeType::RenderNodeType
    }

    pub const fn flags(&self) -> RenderingFlags {
        RenderingFlags(
            RenderingFlags::BOUNDED_RECT_RENDERING.0
                | RenderingFlags::DEPTH_AWARE_RENDERING.0
                | RenderingFlags::OPAQUE_RENDERING.0
                | RenderingFlags::NO_EXTERNAL_RENDERING.0,
        )
    }

    /// Evaluates the combined matrix and invokes the callback when it differs from the previous matrix.
    pub fn render(&mut self, matrix: &Matrix4x4) {
        if self.last_combined_matrix != *matrix {
            (self.callback)(matrix);
            self.last_combined_matrix = *matrix;
        }
    }
}

impl std::fmt::Debug for MatrixChangeObserverNode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MatrixChangeObserverNode")
            .field("flags", &self.flags)
            .field("last_combined_matrix", &self.last_combined_matrix)
            .finish()
    }
}

/// Software-rendered scene-graph node backed by `SoftwarePainter` (mirrors `SoftwareRenderNode`).
#[derive(Debug)]
pub struct SoftwareRenderNode {
    window_id: Option<u64>,
    rect: RectF,
    color: Color,
    dirty_flags: DirtyFlags,
    observer_child: Option<MatrixChangeObserverNode>,
}

impl Default for SoftwareRenderNode {
    fn default() -> Self {
        Self::new()
    }
}

impl SoftwareRenderNode {
    pub fn new() -> Self {
        Self {
            window_id: None,
            rect: RectF::default(),
            color: Color::TRANSPARENT,
            dirty_flags: DirtyFlags::empty(),
            observer_child: None,
        }
    }

    pub const fn node_type(&self) -> NodeType {
        NodeType::RenderNodeType
    }

    /// Executes software fill rendering using `QPainter::CompositionMode_Source`.
    pub fn render(
        &self,
        render_state: &RenderState,
        painter: &mut SoftwarePainter,
    ) -> VlcResult<()> {
        if self.window_id.is_none() {
            return Err(VlcError::NoObj);
        }

        painter.set_composition_mode(CompositionMode::Source);

        if let Some(clip_region) = &render_state.clip_region {
            if !clip_region.is_empty() {
                painter.set_clip_region(clip_region.clone(), ClipOperation::ReplaceClip);
            }
        }

        painter.set_transform(render_state.matrix.to_transform());
        painter.set_opacity(render_state.inherited_opacity);
        painter.fill_rect(self.rect.to_rect(), self.color);

        Ok(())
    }

    pub const fn flags(&self) -> RenderingFlags {
        RenderingFlags(
            RenderingFlags::BOUNDED_RECT_RENDERING.0
                | RenderingFlags::DEPTH_AWARE_RENDERING.0
                | RenderingFlags::OPAQUE_RENDERING.0,
        )
    }

    pub const fn rect(&self) -> RectF {
        self.rect
    }

    pub fn set_rect(&mut self, rect: RectF) {
        if self.rect != rect {
            self.rect = rect;
            self.dirty_flags |= DirtyFlags::DIRTY_GEOMETRY;
        }
    }

    pub fn set_window(&mut self, window_id: Option<u64>) {
        if self.window_id != window_id {
            self.window_id = window_id;
            self.dirty_flags |= DirtyFlags::DIRTY_FORCE_UPDATE;
        }
    }

    pub const fn window_id(&self) -> Option<u64> {
        self.window_id
    }

    pub const fn color(&self) -> Color {
        self.color
    }

    pub fn set_color(&mut self, color: Color) {
        if self.color != color {
            self.color = color;
            self.dirty_flags |= DirtyFlags::DIRTY_MATERIAL;
        }
    }

    pub const fn dirty_flags(&self) -> DirtyFlags {
        self.dirty_flags
    }

    pub fn clear_dirty(&mut self) {
        self.dirty_flags = DirtyFlags::empty();
    }

    pub fn append_child_node(&mut self, node: MatrixChangeObserverNode) {
        self.observer_child = Some(node);
    }

    pub const fn has_observer_child(&self) -> bool {
        self.observer_child.is_some()
    }

    pub fn observer_child_mut(&mut self) -> Option<&mut MatrixChangeObserverNode> {
        self.observer_child.as_mut()
    }

    pub fn take_observer_child(&mut self) -> Option<MatrixChangeObserverNode> {
        self.observer_child.take()
    }
}

/// Hardware-accelerated rectangle scene-graph node mirroring `QSGRectangleNode`.
#[derive(Debug)]
pub struct RectangleNode {
    rect: RectF,
    color: Color,
    material: MaterialSlot,
    observer_child: Option<MatrixChangeObserverNode>,
}

impl RectangleNode {
    pub fn new(material: MaterialSlot) -> Self {
        Self {
            rect: RectF::default(),
            color: Color::TRANSPARENT,
            material,
            observer_child: None,
        }
    }

    pub const fn node_type(&self) -> NodeType {
        NodeType::GeometryNodeType
    }

    pub const fn rect(&self) -> RectF {
        self.rect
    }

    pub fn set_rect(&mut self, rect: RectF) {
        self.rect = rect;
    }

    pub const fn color(&self) -> Color {
        self.color
    }

    pub fn set_color(&mut self, color: Color) {
        self.color = color;
    }

    pub const fn material(&self) -> &MaterialSlot {
        &self.material
    }

    pub fn material_mut(&mut self) -> &mut MaterialSlot {
        &mut self.material
    }

    pub fn append_child_node(&mut self, node: MatrixChangeObserverNode) {
        self.observer_child = Some(node);
    }

    pub const fn has_observer_child(&self) -> bool {
        self.observer_child.is_some()
    }

    pub fn observer_child_mut(&mut self) -> Option<&mut MatrixChangeObserverNode> {
        self.observer_child.as_mut()
    }

    pub fn take_observer_child(&mut self) -> Option<MatrixChangeObserverNode> {
        self.observer_child.take()
    }
}

/// Unified scene-graph node returned by [`ViewBlockingRectangle::update_paint_node`].
#[derive(Debug)]
pub enum SceneGraphNode {
    Rectangle(RectangleNode),
    SoftwareRender(SoftwareRenderNode),
    Observer(MatrixChangeObserverNode),
}

impl SceneGraphNode {
    pub const fn node_type(&self) -> NodeType {
        match self {
            Self::Rectangle(_) => NodeType::GeometryNodeType,
            Self::SoftwareRender(_) | Self::Observer(_) => NodeType::RenderNodeType,
        }
    }

    pub const fn has_observer(&self) -> bool {
        match self {
            Self::Rectangle(node) => node.has_observer_child(),
            Self::SoftwareRender(node) => node.has_observer_child(),
            Self::Observer(_) => true,
        }
    }

    /// Triggers matrix-change observation on either a standalone observer or an attached child observer.
    pub fn observe_matrix(&mut self, matrix: &Matrix4x4) {
        match self {
            Self::Rectangle(node) => {
                if let Some(observer) = node.observer_child_mut() {
                    observer.render(matrix);
                }
            }
            Self::SoftwareRender(node) => {
                if let Some(observer) = node.observer_child_mut() {
                    observer.render(matrix);
                }
            }
            Self::Observer(observer) => {
                observer.render(matrix);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct SharedRenderPosition {
    position: PointF,
    scene_position_changed_count: u64,
}

impl Default for SharedRenderPosition {
    fn default() -> Self {
        Self {
            position: PointF::new(-1.0, -1.0),
            scene_position_changed_count: 0,
        }
    }
}

/// `QQuickItem` subclass that punches or blocks video/view area in Qt Quick's scene graph.
#[derive(Debug)]
pub struct ViewBlockingRectangle {
    color: Color,
    window_changed: bool,
    rendering_enabled: bool,
    update_render_position: bool,
    render_size: SizeF,
    shared_render_position: Arc<Mutex<SharedRenderPosition>>,
    item_flags: ItemFlags,
    visible: bool,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    scene_offset: PointF,
    window: Option<QuickWindow>,
    update_count: u64,
    color_changed_count: u64,
    rendering_enabled_changed_count: u64,
    warnings: Vec<String>,
}

impl Default for ViewBlockingRectangle {
    fn default() -> Self {
        Self::new()
    }
}

impl ViewBlockingRectangle {
    /// Constructs a new `ViewBlockingRectangle` matching `ViewBlockingRectangle::ViewBlockingRectangle`.
    pub fn new() -> Self {
        let rendering_enabled = true;
        let update_render_position = false;
        let mut item_flags = ItemFlags::empty();
        if rendering_enabled || update_render_position {
            item_flags.set(ItemFlags::ITEM_HAS_CONTENTS, true);
        }

        Self {
            color: Color::TRANSPARENT,
            window_changed: false,
            rendering_enabled,
            update_render_position,
            render_size: SizeF::default(),
            shared_render_position: Arc::new(Mutex::new(SharedRenderPosition::default())),
            item_flags,
            visible: true,
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
            scene_offset: PointF::default(),
            window: None,
            update_count: 0,
            color_changed_count: 0,
            rendering_enabled_changed_count: 0,
            warnings: Vec::new(),
        }
    }

    pub const fn color(&self) -> Color {
        self.color
    }

    pub fn set_color(&mut self, color: Color) {
        if self.color != color {
            self.color = color;
            self.color_changed_count += 1;
            self.update();
        }
    }

    pub fn set_geometry(&mut self, x: f64, y: f64, width: f64, height: f64) {
        self.x = x;
        self.y = y;
        self.width = width;
        self.height = height;
    }

    pub const fn width(&self) -> f64 {
        self.width
    }

    pub const fn height(&self) -> f64 {
        self.height
    }

    pub const fn bounding_rect(&self) -> RectF {
        RectF::new(0.0, 0.0, self.width, self.height)
    }

    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub fn set_scene_offset(&mut self, offset: PointF) {
        self.scene_offset = offset;
    }

    pub const fn map_to_scene(&self, point: PointF) -> PointF {
        PointF::new(
            self.scene_offset.x + self.x + point.x,
            self.scene_offset.y + self.y + point.y,
        )
    }

    pub const fn window(&self) -> Option<&QuickWindow> {
        self.window.as_ref()
    }

    /// Assigns the attached window, mirroring the `windowChanged` slot connection.
    pub fn set_window(&mut self, window: Option<QuickWindow>) {
        self.window = window;
        if self.window.is_some() {
            // The new window might use an appropriate graphics API:
            self.set_flag(ItemFlags::ITEM_HAS_CONTENTS, true);
            self.window_changed = true;
        }
    }

    pub fn set_flag(&mut self, flag: ItemFlags, enabled: bool) {
        self.item_flags.set(flag, enabled);
    }

    pub const fn has_flag(&self, flag: ItemFlags) -> bool {
        self.item_flags.contains(flag)
    }

    pub fn update(&mut self) {
        self.update_count += 1;
    }

    pub const fn update_count(&self) -> u64 {
        self.update_count
    }

    pub const fn color_changed_count(&self) -> u64 {
        self.color_changed_count
    }

    pub const fn rendering_enabled_changed_count(&self) -> u64 {
        self.rendering_enabled_changed_count
    }

    pub fn scene_position_changed_count(&self) -> u64 {
        self.shared_render_position
            .lock()
            .map(|guard| guard.scene_position_changed_count)
            .unwrap_or(0)
    }

    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    pub const fn render_size(&self) -> SizeF {
        self.render_size
    }

    pub fn render_position(&self) -> PointF {
        self.shared_render_position
            .lock()
            .map(|guard| guard.position)
            .unwrap_or(PointF::new(-1.0, -1.0))
    }

    pub const fn rendering_enabled(&self) -> bool {
        self.rendering_enabled
    }

    pub fn set_rendering_enabled(&mut self, enabled: bool) {
        if self.rendering_enabled == enabled {
            return;
        }

        self.rendering_enabled = enabled;

        if enabled {
            self.set_flag(ItemFlags::ITEM_HAS_CONTENTS, true);
            if self.is_visible() {
                self.update();
            }
        } else if !self.update_render_position {
            self.set_flag(ItemFlags::ITEM_HAS_CONTENTS, false);
        }

        self.rendering_enabled_changed_count += 1;
    }

    pub fn set_update_render_position(&mut self, update: bool) {
        if self.update_render_position == update {
            return;
        }

        self.update_render_position = update;

        if update {
            self.set_flag(ItemFlags::ITEM_HAS_CONTENTS, true);
            if self.is_visible() {
                self.update();
            }
        } else if !self.rendering_enabled {
            self.set_flag(ItemFlags::ITEM_HAS_CONTENTS, false);
        }
    }

    pub const fn update_render_position(&self) -> bool {
        self.update_render_position
    }

    pub fn component_complete(&mut self) {
        if self.is_visible() {
            self.render_size = SizeF::new(self.width, self.height);

            if self.update_render_position {
                self.store_render_position(self.map_to_scene(PointF::new(0.0, 0.0)));
            }
        }
    }

    fn store_render_position(&self, pos: PointF) {
        if let Ok(mut guard) = self.shared_render_position.lock() {
            guard.position = pos;
        }
    }

    fn create_observer_node(&self) -> MatrixChangeObserverNode {
        let shared = Arc::clone(&self.shared_render_position);
        let mut node = MatrixChangeObserverNode::new(move |matrix: &Matrix4x4| {
            if let (Some(r0), Some(r1)) = (matrix.row(0), matrix.row(1)) {
                if let Ok(mut guard) = shared.lock() {
                    guard.position = PointF::new(r0[3], r1[3]);
                    guard.scene_position_changed_count += 1;
                }
            }
        });
        node.set_flag(NodeFlags::OWNED_BY_PARENT, true);
        node
    }

    /// Synchronizes and returns the scene-graph node (`ViewBlockingRectangle::updatePaintNode`).
    pub fn update_paint_node(
        &mut self,
        mut old_node: Option<SceneGraphNode>,
    ) -> VlcResult<Option<SceneGraphNode>> {
        let window = self.window.clone().ok_or(VlcError::NoObj)?;
        let software_mode = window.graphics_api == GraphicsApi::Software;

        let (is_rect_node, is_sw_node) = match &old_node {
            Some(SceneGraphNode::Rectangle(_)) => (true, false),
            Some(SceneGraphNode::SoftwareRender(_)) => (false, true),
            Some(SceneGraphNode::Observer(_)) | None => (false, false),
        };

        if self.rendering_enabled {
            if old_node.is_some()
                && ((software_mode && !is_sw_node) || (!software_mode && !is_rect_node))
            {
                old_node = None;
            }
        } else {
            if is_rect_node || is_sw_node || (!self.update_render_position && old_node.is_some()) {
                // If `m_updateRenderPosition` is true, new node will be the observer node;
                // otherwise, early return because a scene graph node is not necessary.
                old_node = None;
            }

            if !self.update_render_position {
                return Ok(None);
            }
        }

        if old_node.is_none() {
            let observer_node = if self.update_render_position {
                let node = self.create_observer_node();
                // Initial position:
                self.store_render_position(self.map_to_scene(PointF::new(0.0, 0.0)));
                Some(node)
            } else {
                None
            };

            if self.rendering_enabled {
                if software_mode {
                    let mut sw_node = SoftwareRenderNode::new();
                    sw_node.set_window(Some(window.id));
                    if let Some(obs) = observer_node {
                        sw_node.append_child_node(obs);
                    }
                    old_node = Some(SceneGraphNode::SoftwareRender(sw_node));
                } else {
                    let mut rect_node = window.create_rectangle_node();
                    if let Some(obs) = observer_node {
                        rect_node.append_child_node(obs);
                    }

                    match rect_node.material_mut().as_valid_mut() {
                        Some(material) => {
                            material.set_flag(MaterialFlags::BLENDING, false);
                        }
                        None => {
                            // Scene graph adaptation does not support shading (null or OpenVG sentinel 1).
                            self.warnings.push(
                                "ViewBlockingRectangle is being used under an incompatible scene graph adaptation."
                                    .to_string(),
                            );
                            self.set_flag(ItemFlags::ITEM_HAS_CONTENTS, false);
                            return Ok(None);
                        }
                    }

                    old_node = Some(SceneGraphNode::Rectangle(rect_node));
                }
            } else if let Some(obs) = observer_node {
                old_node = Some(SceneGraphNode::Observer(obs));
            }
        } else if self.rendering_enabled {
            match &mut old_node {
                Some(SceneGraphNode::SoftwareRender(sw_node)) => {
                    if self.update_render_position {
                        if !sw_node.has_observer_child() {
                            sw_node.append_child_node(self.create_observer_node());
                        }
                    } else if let Some(mut obs) = sw_node.take_observer_child() {
                        obs.set_flag(NodeFlags::OWNED_BY_PARENT, false);
                    }
                }
                Some(SceneGraphNode::Rectangle(rect_node)) => {
                    if self.update_render_position {
                        if !rect_node.has_observer_child() {
                            rect_node.append_child_node(self.create_observer_node());
                        }
                    } else if let Some(mut obs) = rect_node.take_observer_child() {
                        obs.set_flag(NodeFlags::OWNED_BY_PARENT, false);
                    }
                }
                _ => {}
            }
        }

        let rect = self.bounding_rect();
        self.render_size = rect.size();

        if self.rendering_enabled {
            match old_node {
                Some(SceneGraphNode::SoftwareRender(mut sw_node)) => {
                    sw_node.set_rect(rect);
                    sw_node.set_color(self.color);

                    if self.window_changed {
                        sw_node.set_window(Some(window.id));
                        self.window_changed = false;
                    }

                    Ok(Some(SceneGraphNode::SoftwareRender(sw_node)))
                }
                Some(SceneGraphNode::Rectangle(mut rect_node)) => {
                    if rect_node.rect() != rect {
                        rect_node.set_rect(rect);
                    }

                    if rect_node.color() != self.color {
                        rect_node.set_color(self.color);
                        let material = rect_node
                            .material_mut()
                            .as_valid_mut()
                            .ok_or(VlcError::NoObj)?;
                        material.set_flag(MaterialFlags::BLENDING, false);
                    }

                    Ok(Some(SceneGraphNode::Rectangle(rect_node)))
                }
                _ => Err(VlcError::Generic(
                    "missing scene graph node when rendering is enabled".to_string(),
                )),
            }
        } else if self.update_render_position {
            match old_node {
                Some(node) => Ok(Some(node)),
                None => Err(VlcError::Generic(
                    "missing observer node when update_render_position is enabled".to_string(),
                )),
            }
        } else {
            self.set_flag(ItemFlags::ITEM_HAS_CONTENTS, false);
            Ok(None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hardware_mode_sets_blending_false_and_tracks_matrix_observer() {
        let mut item = ViewBlockingRectangle::new();
        assert!(item.has_flag(ItemFlags::ITEM_HAS_CONTENTS));
        assert_eq!(item.color(), Color::TRANSPARENT);
        assert_eq!(item.render_position(), PointF::new(-1.0, -1.0));

        item.set_geometry(10.0, 20.0, 320.0, 240.0);
        item.set_scene_offset(PointF::new(5.0, 6.0));
        item.set_update_render_position(true);
        item.set_color(Color::rgba(0, 0, 0, 255));
        item.set_window(Some(QuickWindow::new(1, GraphicsApi::OpenGl)));

        let node = item.update_paint_node(None).unwrap().unwrap();
        assert_eq!(node.node_type(), NodeType::GeometryNodeType);
        assert!(node.has_observer());
        assert_eq!(item.render_size(), SizeF::new(320.0, 240.0));
        assert_eq!(item.render_position(), PointF::new(15.0, 26.0));

        let mut node = node;
        if let SceneGraphNode::Rectangle(ref rect_node) = node {
            assert_eq!(rect_node.color(), Color::rgba(0, 0, 0, 255));
            assert_eq!(rect_node.rect(), RectF::new(0.0, 0.0, 320.0, 240.0));
            let mat = rect_node.material().as_valid().unwrap();
            assert!(!mat.has_flag(MaterialFlags::BLENDING));
        } else {
            panic!("expected hardware rectangle node");
        }

        // Combined matrix change triggers observer callback and updates render_position.
        node.observe_matrix(&Matrix4x4::translation(42.5, 99.25, 0.0));
        assert_eq!(item.render_position(), PointF::new(42.5, 99.25));
        assert_eq!(item.scene_position_changed_count(), 1);
    }

    #[test]
    fn software_mode_renders_with_source_composition_and_clip() {
        let mut item = ViewBlockingRectangle::new();
        item.set_geometry(0.0, 0.0, 100.4, 50.6);
        item.set_color(Color::rgba(12, 34, 56, 255));
        item.set_window(Some(QuickWindow::new(7, GraphicsApi::Software)));

        let node = item.update_paint_node(None).unwrap().unwrap();
        assert_eq!(node.node_type(), NodeType::RenderNodeType);

        let SceneGraphNode::SoftwareRender(sw_node) = node else {
            panic!("expected software render node");
        };
        assert!(sw_node
            .flags()
            .contains(
                RenderingFlags::BOUNDED_RECT_RENDERING
                    | RenderingFlags::DEPTH_AWARE_RENDERING
                    | RenderingFlags::OPAQUE_RENDERING
            ));

        let mut painter = SoftwarePainter::new();
        let state = RenderState {
            matrix: Matrix4x4::translation(8.0, 12.0, 0.0),
            clip_region: Some(ClipRegion::new(vec![Rect::new(0, 0, 50, 50)])),
            inherited_opacity: 0.75,
        };
        sw_node.render(&state, &mut painter).unwrap();

        assert_eq!(painter.composition_mode, CompositionMode::Source);
        assert_eq!(painter.clip_operation, ClipOperation::ReplaceClip);
        assert_eq!(painter.opacity, 0.75);
        assert_eq!(painter.transform.dx, 8.0);
        assert_eq!(painter.transform.dy, 12.0);
        assert_eq!(
            painter.commands.last(),
            Some(&PainterCommand::FillRect {
                rect: Rect::new(0, 0, 100, 51),
                color: Color::rgba(12, 34, 56, 255),
            })
        );
    }

    #[test]
    fn openvg_sentinel_material_disables_contents_and_returns_none() {
        let mut item = ViewBlockingRectangle::new();
        item.set_window(Some(
            QuickWindow::new(2, GraphicsApi::OpenVg)
                .with_material_provisioning(MaterialProvisioning::OpenVgSentinel),
        ));

        let result = item.update_paint_node(None).unwrap();
        assert!(result.is_none());
        assert!(!item.has_flag(ItemFlags::ITEM_HAS_CONTENTS));
        assert_eq!(item.warnings().len(), 1);
    }

    #[test]
    fn disabling_rendering_retains_observer_only_when_position_tracking_enabled() {
        let mut item = ViewBlockingRectangle::new();
        item.set_geometry(0.0, 0.0, 64.0, 48.0);
        item.set_window(Some(QuickWindow::new(3, GraphicsApi::OpenGl)));
        item.set_update_render_position(true);

        let rect_node = item.update_paint_node(None).unwrap();
        assert!(matches!(rect_node, Some(SceneGraphNode::Rectangle(_))));

        // Disable rendering while position tracking remains on -> transitions to Observer node.
        item.set_rendering_enabled(false);
        assert!(item.has_flag(ItemFlags::ITEM_HAS_CONTENTS));
        let obs_node = item.update_paint_node(rect_node).unwrap();
        assert!(matches!(obs_node, Some(SceneGraphNode::Observer(_))));

        // Disabling position tracking clears ItemHasContents and drops the node.
        item.set_update_render_position(false);
        assert!(!item.has_flag(ItemFlags::ITEM_HAS_CONTENTS));
        let cleared = item.update_paint_node(obs_node).unwrap();
        assert!(cleared.is_none());
    }

    #[test]
    fn component_complete_and_backend_switch_preserve_consistency() {
        let mut item = ViewBlockingRectangle::new();
        item.set_geometry(3.0, 4.0, 200.0, 100.0);
        item.set_scene_offset(PointF::new(10.0, 20.0));
        item.set_update_render_position(true);
        item.component_complete();
        assert_eq!(item.render_size(), SizeF::new(200.0, 100.0));
        assert_eq!(item.render_position(), PointF::new(13.0, 24.0));

        item.set_window(Some(QuickWindow::new(10, GraphicsApi::OpenGl)));
        let hw = item.update_paint_node(None).unwrap();
        assert!(matches!(hw, Some(SceneGraphNode::Rectangle(_))));

        // Switching to a software window discards the old RectangleNode and builds SoftwareRenderNode.
        item.set_window(Some(QuickWindow::new(11, GraphicsApi::Software)));
        let sw = item.update_paint_node(hw).unwrap();
        assert!(matches!(sw, Some(SceneGraphNode::SoftwareRender(_))));
    }
}
