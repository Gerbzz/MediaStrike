//! Pure-Rust port of `videolan/vlc` [`modules/gui/qt/util/sgmanipulator.hpp`].
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/util/sgmanipulator.hpp`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - License: GNU General Public License as published by the Free Software
//!   Foundation; either version 2 of the License, or (at your option) any later
//!   version (`GPL-2.0-or-later`).
//!
//! This module provides [`SgManipulator`], the scene-graph manipulator item
//! that overrides blending flags on a sibling target geometry node's material
//! during `update_paint_node` while preserving Qt Quick item property/signal
//! semantics (`blending`, `constantUpdate`).

use std::fmt;

use crate::prelude::{VlcError, VlcResult, VlcValue};

/// Opaque identifier for a `QQuickItem` parent or sibling reference.
pub type QuickItemId = u64;

/// Opaque index identifying a node inside a [`SceneGraph`] arena.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct SgNodeId(pub usize);

/// Subset of `QQuickItem::Flag` relevant to [`SgManipulator`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum QuickItemFlag {
    /// Mirrors `QQuickItem::ItemHasContents`.
    ItemHasContents,
}

/// Minimal pure-Rust representation of Qt's `QJSValue` used by the `blending`
/// property and `blendingChanged` signal.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum JsValue {
    /// Default-constructed `QJSValue{}` (`Undefined`).
    #[default]
    Undefined,
    /// Explicit JavaScript `null`.
    Null,
    /// JavaScript boolean.
    Bool(bool),
    /// JavaScript number.
    Number(f64),
    /// JavaScript string.
    String(String),
}

impl JsValue {
    /// Returns `true` if this value is `Undefined`.
    pub fn is_undefined(&self) -> bool {
        matches!(self, Self::Undefined)
    }

    /// Returns `true` if this value is `Null`.
    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    /// Returns `true` if this value is a boolean.
    pub fn is_bool(&self) -> bool {
        matches!(self, Self::Bool(_))
    }

    /// Converts the value to `bool` following `QJSValue::toBool()` /
    /// ECMAScript truthiness rules.
    pub fn to_bool(&self) -> bool {
        match self {
            Self::Undefined | Self::Null => false,
            Self::Bool(b) => *b,
            Self::Number(n) => *n != 0.0 && !n.is_nan(),
            Self::String(s) => !s.is_empty(),
        }
    }
}

impl From<bool> for JsValue {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<Option<bool>> for JsValue {
    fn from(value: Option<bool>) -> Self {
        match value {
            Some(b) => Self::Bool(b),
            None => Self::Undefined,
        }
    }
}

impl From<&VlcValue> for JsValue {
    fn from(value: &VlcValue) -> Self {
        match value {
            VlcValue::Bool(b) => Self::Bool(*b),
            VlcValue::Int(i) => Self::Number(*i as f64),
            VlcValue::Float(f) => Self::Number(*f as f64),
            VlcValue::String(s) => Self::String(s.clone()),
            VlcValue::Coords { .. } | VlcValue::Void => Self::Undefined,
        }
    }
}

impl fmt::Display for JsValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Undefined => f.write_str("undefined"),
            Self::Null => f.write_str("null"),
            Self::Bool(b) => write!(f, "{b}"),
            Self::Number(n) => write!(f, "{n}"),
            Self::String(s) => f.write_str(s),
        }
    }
}

/// Node discriminator mirroring `QSGNode::NodeType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SgNodeKind {
    #[default]
    Basic,
    Transform,
    Geometry,
    Render,
    Opacity,
    Clip,
}

/// Bitmask flags mirroring `QSGNode::DirtyStateBit`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DirtyFlags(pub u32);

impl DirtyFlags {
    pub const NONE: Self = Self(0);
    /// Mirrors `QSGNode::DirtyMaterial`.
    pub const MATERIAL: Self = Self(1 << 0);
    /// Mirrors `QSGNode::DirtyGeometry`.
    pub const GEOMETRY: Self = Self(1 << 1);
    /// Mirrors `QSGNode::DirtyMatrix`.
    pub const MATRIX: Self = Self(1 << 2);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }
}

/// Bitmask flags mirroring `QSGMaterial::Flag`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MaterialFlags(pub u32);

impl MaterialFlags {
    pub const NONE: Self = Self(0);
    /// Mirrors `QSGMaterial::Blending`.
    pub const BLENDING: Self = Self(1 << 0);
    /// Mirrors `QSGMaterial::RequiresDeterminant`.
    pub const REQUIRES_DETERMINANT: Self = Self(1 << 1);
    /// Mirrors `QSGMaterial::RequiresFullMatrixExceptTranslate`.
    pub const REQUIRES_FULL_MATRIX_EXCEPT_TRANSLATE: Self = Self(1 << 2);
    /// Mirrors `QSGMaterial::CustomCompileStep`.
    pub const CUSTOM_COMPILE_STEP: Self = Self(1 << 3);

    pub const fn test_flag(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0
    }

    pub fn set_flag(&mut self, flag: Self, on: bool) {
        if on {
            self.0 |= flag.0;
        } else {
            self.0 &= !flag.0;
        }
    }
}

/// Scene-graph material state attached to a geometry node (`QSGMaterial`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SgMaterial {
    pub flags: MaterialFlags,
}

impl SgMaterial {
    pub const fn new(flags: MaterialFlags) -> Self {
        Self { flags }
    }

    pub const fn blending(&self) -> bool {
        self.flags.test_flag(MaterialFlags::BLENDING)
    }

    pub fn set_blending(&mut self, enabled: bool) {
        self.flags.set_flag(MaterialFlags::BLENDING, enabled);
    }
}

/// Safe representation of `QSGGeometryNode::material()`, accounting for Qt's
/// software / OpenVG sentinel pointer `(QSGMaterial*)1`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum MaterialSlot {
    #[default]
    None,
    /// Sentinel value (`0x1`) used by Qt software and OpenVG backends that must
    /// not be dereferenced.
    SoftwareOrOpenVgSentinel,
    /// Valid material instance.
    Attached(SgMaterial),
}

/// Scene-graph node stored inside [`SceneGraph`], mirroring `QSGNode` /
/// `QSGGeometryNode`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SgNode {
    pub kind: SgNodeKind,
    pub previous_sibling: Option<SgNodeId>,
    pub material: MaterialSlot,
    pub dirty_flags: DirtyFlags,
}

impl SgNode {
    pub fn new(kind: SgNodeKind) -> Self {
        Self {
            kind,
            previous_sibling: None,
            material: MaterialSlot::None,
            dirty_flags: DirtyFlags::NONE,
        }
    }

    pub fn geometry_with_material(material: MaterialSlot) -> Self {
        Self {
            kind: SgNodeKind::Geometry,
            previous_sibling: None,
            material,
            dirty_flags: DirtyFlags::NONE,
        }
    }

    pub fn mark_dirty(&mut self, flags: DirtyFlags) {
        self.dirty_flags.insert(flags);
    }
}

/// Arena storing scene-graph nodes linked by `previous_sibling`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SceneGraph {
    nodes: Vec<SgNode>,
}

impl SceneGraph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_node(&mut self, mut node: SgNode) -> SgNodeId {
        if node.previous_sibling.is_none() && !self.nodes.is_empty() {
            node.previous_sibling = Some(SgNodeId(self.nodes.len() - 1));
        }
        let id = SgNodeId(self.nodes.len());
        self.nodes.push(node);
        id
    }

    pub fn insert_node_raw(&mut self, node: SgNode) -> SgNodeId {
        let id = SgNodeId(self.nodes.len());
        self.nodes.push(node);
        id
    }

    pub fn get(&self, id: SgNodeId) -> Option<&SgNode> {
        self.nodes.get(id.0)
    }

    pub fn get_mut(&mut self, id: SgNodeId) -> Option<&mut SgNode> {
        self.nodes.get_mut(id.0)
    }
}

/// Mirrors `QQuickItem::UpdatePaintNodeData`.
#[derive(Debug)]
pub struct UpdatePaintNodeData<'a> {
    pub graph: &'a mut SceneGraph,
    pub transform_node: Option<SgNodeId>,
}

/// Signals emitted by [`SgManipulator`].
#[derive(Debug, Clone, PartialEq)]
pub enum SgManipulatorSignal {
    /// Mirrors `void blendingChanged(const QJSValue&)`.
    BlendingChanged(JsValue),
    /// Mirrors `void constantUpdateChanged(bool)`.
    ConstantUpdateChanged(bool),
}

/// Scene-graph manipulator item mirroring `SGManipulator` (`QQuickItem`).
///
/// Allows manipulating the parent item's preceding sibling scene-graph node
/// (for example, overriding `QSGMaterial::Blending` on a target geometry node).
/// Setting item visibility to `false` externally disables `updatePaintNode`
/// invocation in Qt Quick; when active, updates are scheduled automatically on
/// property changes or continuously when `constant_update` is enabled.
#[derive(Debug, Clone, PartialEq)]
pub struct SgManipulator {
    parent: Option<QuickItemId>,
    flags: Vec<QuickItemFlag>,
    blending: Option<bool>,
    constant_update: bool,
    update_scheduled: bool,
    signals: Vec<SgManipulatorSignal>,
}

impl Default for SgManipulator {
    fn default() -> Self {
        Self::new(None)
    }
}

impl SgManipulator {
    /// Constructs a new [`SgManipulator`] with `ItemHasContents` enabled and
    /// `constant_update` initialized to `false`.
    pub fn new(parent: Option<QuickItemId>) -> Self {
        Self {
            parent,
            flags: vec![QuickItemFlag::ItemHasContents],
            blending: None,
            constant_update: false,
            update_scheduled: false,
            signals: Vec::new(),
        }
    }

    /// Returns the optional parent item identifier.
    pub fn parent(&self) -> Option<QuickItemId> {
        self.parent
    }

    /// Returns whether the item has the given [`QuickItemFlag`] set.
    pub fn has_flag(&self, flag: QuickItemFlag) -> bool {
        self.flags.contains(&flag)
    }

    /// Returns the `blending` property as a [`JsValue`] (`Undefined` when
    /// unset, or `Bool(value)` when overridden).
    pub fn blending(&self) -> JsValue {
        match self.blending {
            Some(value) => JsValue::Bool(value),
            None => JsValue::Undefined,
        }
    }

    /// Returns the raw `Option<bool>` backing `m_blending`.
    pub fn blending_override(&self) -> Option<bool> {
        self.blending
    }

    /// Sets the `blending` property (`setBlending`), emitting
    /// [`SgManipulatorSignal::BlendingChanged`] and scheduling an update when
    /// the effective boolean override changes.
    pub fn set_blending(&mut self, blending: &JsValue) {
        let next = blending.to_bool();
        if (self.blending.is_none() && blending.is_null()) || self.blending == Some(next) {
            return;
        }

        self.blending = Some(next);
        self.signals
            .push(SgManipulatorSignal::BlendingChanged(blending.clone()));
        self.update();
    }

    /// Resets `blending` back to unset (`m_blending.reset()`).
    pub fn reset_blending(&mut self) {
        self.blending = None;
    }

    /// Returns `m_constantUpdate`.
    pub fn constant_update(&self) -> bool {
        self.constant_update
    }

    /// Sets `m_constantUpdate`, emitting
    /// [`SgManipulatorSignal::ConstantUpdateChanged`] on change and scheduling
    /// an update when set to `true`.
    pub fn set_constant_update(&mut self, constant_update: bool) {
        if self.constant_update == constant_update {
            return;
        }
        self.constant_update = constant_update;
        self.signals
            .push(SgManipulatorSignal::ConstantUpdateChanged(constant_update));
        if constant_update {
            self.update();
        }
    }

    /// Schedules a `QQuickItem::update()` pass.
    pub fn update(&mut self) {
        self.update_scheduled = true;
    }

    /// Returns whether an update is currently pending.
    pub fn is_update_scheduled(&self) -> bool {
        self.update_scheduled
    }

    /// Drains all pending signals emitted since the previous drain.
    pub fn drain_signals(&mut self) -> Vec<SgManipulatorSignal> {
        std::mem::take(&mut self.signals)
    }

    /// Scene-graph synchronization hook mirroring
    /// `SGManipulator::updatePaintNode(QSGNode*, UpdatePaintNodeData*)`.
    ///
    /// Walks `previous_sibling` backwards from `data.transform_node` skipping
    /// transform nodes to locate the target sibling node. When that node is a
    /// geometry node with a valid material (ignoring Qt's software/OpenVG
    /// sentinel), applies `m_blending` if it differs from the material's
    /// `Blending` flag and marks `DirtyFlags::MATERIAL`.
    ///
    /// Always returns `Ok(None)` because `SGManipulator` owns no paint node of
    /// its own.
    pub fn update_paint_node(
        &mut self,
        _old_node: Option<SgNodeId>,
        data: Option<&mut UpdatePaintNodeData<'_>>,
    ) -> VlcResult<Option<SgNodeId>> {
        self.update_scheduled = false;

        let data = data.ok_or_else(|| {
            VlcError::InvalidArg("UpdatePaintNodeData must not be null".to_owned())
        })?;

        let transform_id = data.transform_node.ok_or_else(|| {
            VlcError::InvalidArg("UpdatePaintNodeData::transform_node must not be null".to_owned())
        })?;

        let mut cursor = Some(transform_id);
        let mut target_geometry_id: Option<SgNodeId> = None;
        let mut steps = 0usize;
        let max_steps = data.graph.nodes.len();

        while let Some(node_id) = cursor {
            if steps > max_steps {
                return Err(VlcError::InvalidArg(
                    "Cycle detected in scene graph sibling chain".to_owned(),
                ));
            }
            steps += 1;

            let Some(node) = data.graph.get(node_id) else {
                break;
            };

            if node.kind == SgNodeKind::Transform {
                cursor = node.previous_sibling;
                continue;
            }

            if node.kind == SgNodeKind::Geometry {
                target_geometry_id = Some(node_id);
            }
            break;
        }

        if let (Some(geom_id), Some(desired_blending)) = (target_geometry_id, self.blending) {
            if let Some(geom_node) = data.graph.get_mut(geom_id) {
                if let MaterialSlot::Attached(mut material) = geom_node.material {
                    if desired_blending != material.blending() {
                        material.set_blending(desired_blending);
                        geom_node.material = MaterialSlot::Attached(material);
                        geom_node.mark_dirty(DirtyFlags::MATERIAL);
                    }
                }
            }
        }

        if self.constant_update {
            self.update();
        }

        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_blending_property_lifecycle() {
        let mut m = SgManipulator::new(Some(42));
        assert_eq!(m.parent(), Some(42));
        assert!(m.has_flag(QuickItemFlag::ItemHasContents));
        assert!(!m.constant_update());
        assert!(m.blending().is_undefined());
        assert_eq!(m.blending_override(), None);

        // Setting Null while m_blending is unset is a no-op.
        m.set_blending(&JsValue::Null);
        assert_eq!(m.blending_override(), None);
        assert!(!m.is_update_scheduled());
        assert!(m.drain_signals().is_empty());

        // Setting true updates property, emits signal, and schedules update.
        m.set_blending(&JsValue::Bool(true));
        assert_eq!(m.blending(), JsValue::Bool(true));
        assert!(m.is_update_scheduled());
        assert_eq!(
            m.drain_signals(),
            vec![SgManipulatorSignal::BlendingChanged(JsValue::Bool(true))]
        );

        // Setting equivalent truthy value is a no-op.
        m.set_blending(&JsValue::Number(1.0));
        assert!(m.drain_signals().is_empty());

        // Reset clears override without altering subsequent behavior.
        m.reset_blending();
        assert!(m.blending().is_undefined());
        assert_eq!(m.blending_override(), None);
    }

    #[test]
    fn update_paint_node_skips_transforms_and_overrides_blending() {
        let mut graph = SceneGraph::new();
        let geom_id = graph.push_node(SgNode::geometry_with_material(MaterialSlot::Attached(
            SgMaterial::new(MaterialFlags::NONE),
        )));
        let _xform_a = graph.push_node(SgNode::new(SgNodeKind::Transform));
        let xform_b = graph.push_node(SgNode::new(SgNodeKind::Transform));

        let mut manip = SgManipulator::default();
        manip.set_blending(&JsValue::Bool(true));

        let mut data = UpdatePaintNodeData {
            graph: &mut graph,
            transform_node: Some(xform_b),
        };
        let res = manip.update_paint_node(None, Some(&mut data));
        assert_eq!(res, Ok(None));
        assert!(!manip.is_update_scheduled());

        let geom = graph.get(geom_id).expect("geometry node exists");
        assert!(geom.dirty_flags.contains(DirtyFlags::MATERIAL));
        assert_eq!(
            geom.material,
            MaterialSlot::Attached(SgMaterial::new(MaterialFlags::BLENDING))
        );
    }

    #[test]
    fn update_paint_node_ignores_sentinel_material_and_reschedules_constant_update() {
        let mut graph = SceneGraph::new();
        let geom_id = graph.push_node(SgNode::geometry_with_material(
            MaterialSlot::SoftwareOrOpenVgSentinel,
        ));
        let xform_id = graph.push_node(SgNode::new(SgNodeKind::Transform));

        let mut manip = SgManipulator::default();
        manip.set_blending(&JsValue::Bool(false));
        manip.set_constant_update(true);
        assert!(manip.is_update_scheduled());

        let mut data = UpdatePaintNodeData {
            graph: &mut graph,
            transform_node: Some(xform_id),
        };
        let res = manip.update_paint_node(None, Some(&mut data));
        assert_eq!(res, Ok(None));
        assert!(manip.is_update_scheduled());

        let geom = graph.get(geom_id).expect("geometry node exists");
        assert_eq!(geom.dirty_flags, DirtyFlags::NONE);
        assert_eq!(geom.material, MaterialSlot::SoftwareOrOpenVgSentinel);
    }

    #[test]
    fn update_paint_node_rejects_missing_data_or_transform() {
        let mut manip = SgManipulator::default();
        assert!(matches!(
            manip.update_paint_node(None, None),
            Err(VlcError::InvalidArg(_))
        ));

        let mut graph = SceneGraph::new();
        let mut data = UpdatePaintNodeData {
            graph: &mut graph,
            transform_node: None,
        };
        assert!(matches!(
            manip.update_paint_node(None, Some(&mut data)),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
