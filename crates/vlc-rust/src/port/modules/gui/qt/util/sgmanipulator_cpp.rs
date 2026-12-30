//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/sgmanipulator.cpp`
//! (with companion interface declarations from `modules/gui/qt/util/sgmanipulator.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - License: GNU General Public License as published by the Free Software Foundation;
//!   either version 2 of the License, or (at your option) any later version
//!   (`GPL-2.0-or-later`).
//!
//! `SgManipulator` inspects and overrides scene-graph node material blending on
//! the sibling/target `Geometry` node preceding a `Transform` node during
//! `update_paint_node`, while honoring Qt's software/OpenVG sentinel material
//! pointer (`reinterpret_cast<QSGMaterial*>(1)`).

use crate::prelude::*;

/// Bitmask flags for `SgMaterial` (mirrors `QSGMaterial::Flag`).
pub struct MaterialFlags;

impl MaterialFlags {
    /// Material uses alpha blending (`QSGMaterial::Blending`).
    pub const BLENDING: u32 = 0x0001;
}

/// Bitmask flags for `SgNode` dirty state (mirrors `QSGNode::DirtyStateBit`).
pub struct DirtyFlags;

impl DirtyFlags {
    /// Node material was modified (`QSGNode::DirtyMaterial`).
    pub const MATERIAL: u32 = 0x0008;
}

/// Scene-graph node type classification (mirrors `QSGNode::NodeType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SgNodeType {
    Basic,
    Geometry,
    Clip,
    Transform,
    Opacity,
    Root,
    Render,
}

/// Lightweight representation of `QJSValue` for QML property bindings.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum JsValue {
    #[default]
    Undefined,
    Null,
    Bool(bool),
    Number(f64),
    String(String),
}

impl JsValue {
    /// Returns `true` if this value represents JavaScript `null`.
    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    /// Returns `true` if this value represents JavaScript `undefined`.
    pub fn is_undefined(&self) -> bool {
        matches!(self, Self::Undefined)
    }

    /// Converts the value to a boolean following `QJSValue::toBool()` semantics.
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

/// Material descriptor on a geometry node (mirrors `QSGMaterial`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SgMaterial {
    pub flags: u32,
}

impl SgMaterial {
    /// Creates a new material with the given flag bitmask.
    pub const fn new(flags: u32) -> Self {
        Self { flags }
    }

    /// Tests whether `flag` is enabled (`QSGMaterial::flags().testFlag(...)`).
    pub const fn test_flag(&self, flag: u32) -> bool {
        (self.flags & flag) != 0
    }

    /// Sets or clears `flag` (`QSGMaterial::setFlag(...)`).
    pub fn set_flag(&mut self, flag: u32, enabled: bool) {
        if enabled {
            self.flags |= flag;
        } else {
            self.flags &= !flag;
        }
    }

    /// Returns whether `MaterialFlags::BLENDING` is active.
    pub const fn has_blending(&self) -> bool {
        self.test_flag(MaterialFlags::BLENDING)
    }

    /// Sets or clears `MaterialFlags::BLENDING`.
    pub fn set_blending(&mut self, enabled: bool) {
        self.set_flag(MaterialFlags::BLENDING, enabled);
    }
}

/// Safe representation of `QSGGeometryNode::material()`.
///
/// Upstream Qt explicitly sets the material pointer to `1`
/// (`reinterpret_cast<QSGMaterial*>(1)`) under software and OpenVG backends,
/// which must never be dereferenced.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub enum MaterialSlot {
    #[default]
    None,
    SoftwareSentinel,
    Owned(SgMaterial),
}

/// Node in a Qt Quick scene graph (mirrors `QSGNode` / `QSGGeometryNode`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SgNode {
    pub node_type: SgNodeType,
    pub previous_sibling: Option<usize>,
    pub material: MaterialSlot,
    pub dirty_flags: u32,
}

impl SgNode {
    /// Creates a scene-graph node of the specified type.
    pub fn new(node_type: SgNodeType) -> Self {
        Self {
            node_type,
            previous_sibling: None,
            material: MaterialSlot::None,
            dirty_flags: 0,
        }
    }

    /// Marks dirty state bits (`QSGNode::markDirty`).
    pub fn mark_dirty(&mut self, bits: u32) {
        self.dirty_flags |= bits;
    }

    /// Returns whether all bits in `bits` are currently marked dirty.
    pub const fn is_dirty(&self, bits: u32) -> bool {
        (self.dirty_flags & bits) == bits
    }
}

/// Arena storing scene-graph nodes and sibling links safely without raw pointers.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SgNodeGraph {
    nodes: Vec<SgNode>,
}

impl SgNodeGraph {
    /// Creates an empty scene-graph node arena.
    pub fn new() -> Self {
        Self { nodes: Vec::new() }
    }

    /// Inserts a node and returns its index handle.
    pub fn add_node(&mut self, node: SgNode) -> usize {
        let id = self.nodes.len();
        self.nodes.push(node);
        id
    }

    /// Sets `previous_sibling` on `node_id`.
    pub fn set_previous_sibling(&mut self, node_id: usize, previous: Option<usize>) -> VlcResult<()> {
        let node = self
            .nodes
            .get_mut(node_id)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown scene graph node {node_id}")))?;
        node.previous_sibling = previous;
        Ok(())
    }

    /// Returns an immutable reference to a node by handle.
    pub fn node(&self, node_id: usize) -> VlcResult<&SgNode> {
        self.nodes
            .get(node_id)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown scene graph node {node_id}")))
    }

    /// Returns a mutable reference to a node by handle.
    pub fn node_mut(&mut self, node_id: usize) -> VlcResult<&mut SgNode> {
        self.nodes
            .get_mut(node_id)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown scene graph node {node_id}")))
    }
}

/// Paint-node update context (mirrors `QQuickItem::UpdatePaintNodeData`).
#[derive(Debug)]
pub struct UpdatePaintNodeData<'a> {
    pub graph: &'a mut SgNodeGraph,
    pub transform_node: Option<usize>,
}

/// Signals emitted by `SgManipulator`.
#[derive(Debug, Clone, PartialEq)]
pub enum SgManipulatorSignal {
    BlendingChanged(JsValue),
    ConstantUpdateChanged(bool),
    UpdateRequested,
}

/// Manipulates a parent item's scene-graph geometry node material blending.
///
/// Mirrors `SGManipulator` from `modules/gui/qt/util/sgmanipulator.cpp`.
#[derive(Debug, Clone, PartialEq)]
pub struct SgManipulator {
    item_has_contents: bool,
    blending: Option<bool>,
    constant_update: bool,
    update_count: u64,
    emitted_signals: Vec<SgManipulatorSignal>,
    last_debug_log: Option<String>,
}

impl Default for SgManipulator {
    fn default() -> Self {
        Self::new()
    }
}

impl SgManipulator {
    /// Constructs an `SgManipulator` with `ItemHasContents` enabled.
    pub fn new() -> Self {
        Self {
            item_has_contents: true,
            blending: None,
            constant_update: false,
            update_count: 0,
            emitted_signals: Vec::new(),
            last_debug_log: None,
        }
    }

    /// Returns whether `QQuickItem::ItemHasContents` is set.
    pub const fn item_has_contents(&self) -> bool {
        self.item_has_contents
    }

    /// Schedules a scene-graph update (`QQuickItem::update()`).
    pub fn update(&mut self) {
        self.update_count = self.update_count.saturating_add(1);
        self.emitted_signals
            .push(SgManipulatorSignal::UpdateRequested);
    }

    /// Returns how many times `update()` has been scheduled.
    pub const fn update_count(&self) -> u64 {
        self.update_count
    }

    /// Returns the optional blending override (`std::optional<bool> m_blending`).
    pub const fn blending_override(&self) -> Option<bool> {
        self.blending
    }

    /// Returns the `blending` property as a `JsValue` (`SGManipulator::blending()`).
    pub fn blending(&self) -> JsValue {
        match self.blending {
            Some(value) => JsValue::Bool(value),
            None => JsValue::Undefined,
        }
    }

    /// Sets the `blending` property (`SGManipulator::setBlending()`).
    pub fn set_blending(&mut self, blending: JsValue) {
        let as_bool = blending.to_bool();
        if (self.blending.is_none() && blending.is_null()) || (self.blending == Some(as_bool)) {
            return;
        }

        self.blending = Some(as_bool);
        self.emitted_signals
            .push(SgManipulatorSignal::BlendingChanged(blending));
        self.update();
    }

    /// Resets the blending override to unset (`SGManipulator::resetBlending()`).
    pub fn reset_blending(&mut self) {
        self.blending = None;
    }

    /// Returns whether `constantUpdate` is enabled.
    pub const fn constant_update(&self) -> bool {
        self.constant_update
    }

    /// Sets `constantUpdate`, emitting `ConstantUpdateChanged` and scheduling
    /// an update when transitioning to `true`.
    pub fn set_constant_update(&mut self, constant_update: bool) {
        if self.constant_update == constant_update {
            return;
        }

        self.constant_update = constant_update;
        self.emitted_signals
            .push(SgManipulatorSignal::ConstantUpdateChanged(constant_update));
        if constant_update {
            self.update();
        }
    }

    /// Drains and returns all recorded signals in emission order.
    pub fn take_signals(&mut self) -> Vec<SgManipulatorSignal> {
        std::mem::take(&mut self.emitted_signals)
    }

    /// Returns the most recent debug override message, if any.
    pub fn last_debug_log(&self) -> Option<&str> {
        self.last_debug_log.as_deref()
    }

    /// Walks backward from `data.transform_node` across non-transform siblings
    /// to locate the target geometry node and apply the blending override.
    ///
    /// Always returns `Ok(None)` because `SgManipulator` owns no `QSGNode`
    /// of its own (`SGManipulator::updatePaintNode()`).
    pub fn update_paint_node(
        &mut self,
        _old_node: Option<usize>,
        data: &mut UpdatePaintNodeData<'_>,
    ) -> VlcResult<Option<usize>> {
        let transform_node = data
            .transform_node
            .ok_or_else(|| VlcError::InvalidArg("UpdatePaintNodeData.transform_node is None".into()))?;

        let mut target_node: Option<usize> = None;
        let mut target_geometry_node: Option<usize> = None;

        let mut cursor = Some(transform_node);
        while let Some(node_id) = cursor {
            let node = data.graph.node(node_id)?;
            if node.node_type == SgNodeType::Transform {
                cursor = node.previous_sibling;
                continue;
            }

            target_node = Some(node_id);
            target_geometry_node = match node.node_type {
                SgNodeType::Geometry => Some(node_id),
                _ => None,
            };
            break;
        }

        if target_node.is_some() {
            if let Some(geom_id) = target_geometry_node {
                let node = data.graph.node_mut(geom_id)?;
                let mut material_change_made = false;

                if let MaterialSlot::Owned(ref mut material) = node.material {
                    if let Some(desired_blending) = self.blending {
                        if desired_blending != material.has_blending() {
                            self.last_debug_log = Some(format!(
                                "SGManipulator: Blending is overridden as {desired_blending} for target material {geom_id}"
                            ));
                            material.set_blending(desired_blending);
                            material_change_made = true;
                        }
                    }
                }

                if material_change_made {
                    node.mark_dirty(DirtyFlags::MATERIAL);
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
    fn blending_property_lifecycle_matches_upstream() {
        let mut manip = SgManipulator::new();
        assert!(manip.item_has_contents());
        assert!(manip.blending().is_undefined());
        assert_eq!(manip.update_count(), 0);

        // Unset + Null is a no-op.
        manip.set_blending(JsValue::Null);
        assert!(manip.blending().is_undefined());
        assert!(manip.take_signals().is_empty());

        // Setting Bool(true) stores Some(true), emits BlendingChanged, schedules update.
        manip.set_blending(JsValue::Bool(true));
        assert_eq!(manip.blending(), JsValue::Bool(true));
        assert_eq!(manip.update_count(), 1);
        assert_eq!(
            manip.take_signals(),
            vec![
                SgManipulatorSignal::BlendingChanged(JsValue::Bool(true)),
                SgManipulatorSignal::UpdateRequested,
            ]
        );

        // Setting equivalent value again is a no-op.
        manip.set_blending(JsValue::Number(1.0));
        assert!(manip.take_signals().is_empty());

        // reset_blending clears m_blending without scheduling an update.
        manip.reset_blending();
        assert!(manip.blending().is_undefined());
        assert_eq!(manip.update_count(), 1);
    }

    #[test]
    fn update_paint_node_skips_transforms_and_overrides_material_blending() {
        let mut graph = SgNodeGraph::new();

        let mut geom = SgNode::new(SgNodeType::Geometry);
        geom.material = MaterialSlot::Owned(SgMaterial::new(0));
        let geom_id = graph.add_node(geom);

        let mut xform_inner = SgNode::new(SgNodeType::Transform);
        xform_inner.previous_sibling = Some(geom_id);
        let xform_inner_id = graph.add_node(xform_inner);

        let mut xform_outer = SgNode::new(SgNodeType::Transform);
        xform_outer.previous_sibling = Some(xform_inner_id);
        let xform_outer_id = graph.add_node(xform_outer);

        let mut manip = SgManipulator::new();
        manip.set_blending(JsValue::Bool(true));
        let _ = manip.take_signals();

        let mut data = UpdatePaintNodeData {
            graph: &mut graph,
            transform_node: Some(xform_outer_id),
        };
        let res = manip.update_paint_node(None, &mut data).unwrap();
        assert_eq!(res, None);

        let updated = graph.node(geom_id).unwrap();
        assert!(updated.is_dirty(DirtyFlags::MATERIAL));
        assert_eq!(
            updated.material,
            MaterialSlot::Owned(SgMaterial::new(MaterialFlags::BLENDING))
        );
        assert!(manip.last_debug_log().is_some());
    }

    #[test]
    fn software_sentinel_material_is_ignored_and_constant_update_reschedules() {
        let mut graph = SgNodeGraph::new();

        let mut geom = SgNode::new(SgNodeType::Geometry);
        geom.material = MaterialSlot::SoftwareSentinel;
        let geom_id = graph.add_node(geom);

        let mut xform = SgNode::new(SgNodeType::Transform);
        xform.previous_sibling = Some(geom_id);
        let xform_id = graph.add_node(xform);

        let mut manip = SgManipulator::new();
        manip.set_blending(JsValue::Bool(false));
        manip.set_constant_update(true);
        let count_before = manip.update_count();

        let mut data = UpdatePaintNodeData {
            graph: &mut graph,
            transform_node: Some(xform_id),
        };
        manip.update_paint_node(None, &mut data).unwrap();

        let updated = graph.node(geom_id).unwrap();
        assert!(!updated.is_dirty(DirtyFlags::MATERIAL));
        assert_eq!(updated.material, MaterialSlot::SoftwareSentinel);
        assert_eq!(manip.update_count(), count_before + 1);
    }

    #[test]
    fn non_geometry_target_node_does_not_fail_or_mark_dirty() {
        let mut graph = SgNodeGraph::new();

        let clip = SgNode::new(SgNodeType::Clip);
        let clip_id = graph.add_node(clip);

        let mut xform = SgNode::new(SgNodeType::Transform);
        xform.previous_sibling = Some(clip_id);
        let xform_id = graph.add_node(xform);

        let mut manip = SgManipulator::new();
        manip.set_blending(JsValue::Bool(true));

        let mut data = UpdatePaintNodeData {
            graph: &mut graph,
            transform_node: Some(xform_id),
        };
        assert_eq!(manip.update_paint_node(None, &mut data).unwrap(), None);
        assert!(!graph.node(clip_id).unwrap().is_dirty(DirtyFlags::MATERIAL));
    }
}
