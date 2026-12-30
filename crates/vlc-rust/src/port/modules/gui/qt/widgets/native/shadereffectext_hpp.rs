//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/widgets/native/shadereffectext.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/widgets/native/shadereffectext.hpp`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with MediaStrike LGPL-2.1-or-later / GPL-2.0-or-later workspace)
//!
//! Extends Qt Quick's `QQuickShaderEffect` (`ShaderEffectExt`) to expose control over
//! `QSGMaterial::RequiresFullMatrix` when a custom vertex shader is active and to
//! re-declare `supportsAtlasTextures` without tying the QML type to a specific
//! `QtQuick` revision.

#[allow(unused_imports)]
use crate::prelude::*;

/// Material capability flags mirroring `QSGMaterial::Flags`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QsgMaterialFlags(u32);

impl QsgMaterialFlags {
    /// Empty flag set.
    pub const NONE: Self = Self(0);
    /// Mirrors `QSGMaterial::Blending`.
    pub const BLENDING: Self = Self(1 << 0);
    /// Mirrors `QSGMaterial::RequiresDeterminant`.
    pub const REQUIRES_DETERMINANT: Self = Self(1 << 1);
    /// Mirrors `QSGMaterial::RequiresFullMatrixExceptTranslate`.
    pub const REQUIRES_FULL_MATRIX_EXCEPT_TRANSLATE: Self = Self(1 << 2);
    /// Mirrors `QSGMaterial::RequiresFullMatrix`.
    pub const REQUIRES_FULL_MATRIX: Self = Self(1 << 3);
    /// Mirrors `QSGMaterial::CustomCompileStep`.
    pub const CUSTOM_COMPILE_STEP: Self = Self(1 << 4);
    /// Mirrors `QSGMaterial::NoBatching`.
    pub const NO_BATCHING: Self = Self(1 << 5);

    /// Returns the raw bitmask.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Constructs flags from a raw bitmask.
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    /// Tests whether all bits in `flag` are set (`QFlags::testFlag`).
    pub const fn test_flag(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0 && flag.0 != 0
    }

    /// Sets or clears `flag` (`setFlag(flag, on)`).
    pub fn set_flag(&mut self, flag: Self, on: bool) {
        if on {
            self.0 |= flag.0;
        } else {
            self.0 &= !flag.0;
        }
    }
}

/// Scene-graph node type mirroring `QSGNode::NodeType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum QsgNodeType {
    /// Generic scene-graph node (`QSGNode::BasicNodeType`).
    #[default]
    BasicNodeType,
    /// Geometry node (`QSGNode::GeometryNodeType`).
    GeometryNodeType,
    /// Transform node (`QSGNode::TransformNodeType`).
    TransformNodeType,
    /// Clip node (`QSGNode::ClipNodeType`).
    ClipNodeType,
    /// Opacity node (`QSGNode::OpacityNodeType`).
    OpacityNodeType,
    /// Root node (`QSGNode::RootNodeType`).
    RootNodeType,
    /// Render node (`QSGNode::RenderNodeType`).
    RenderNodeType,
}

/// Scene-graph dirty state bits mirroring `QSGNode::DirtyState`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QsgDirtyFlags(u32);

impl QsgDirtyFlags {
    /// No dirty bits set.
    pub const NONE: Self = Self(0);
    /// Mirrors `QSGNode::DirtyMatrix`.
    pub const DIRTY_MATRIX: Self = Self(1 << 8);
    /// Mirrors `QSGNode::DirtyNodeAdded`.
    pub const DIRTY_NODE_ADDED: Self = Self(1 << 10);
    /// Mirrors `QSGNode::DirtyNodeRemoved`.
    pub const DIRTY_NODE_REMOVED: Self = Self(1 << 11);
    /// Mirrors `QSGNode::DirtyGeometry`.
    pub const DIRTY_GEOMETRY: Self = Self(1 << 12);
    /// Mirrors `QSGNode::DirtyMaterial`.
    pub const DIRTY_MATERIAL: Self = Self(1 << 13);
    /// Mirrors `QSGNode::DirtyOpacity`.
    pub const DIRTY_OPACITY: Self = Self(1 << 14);

    /// Returns the raw bitmask.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Tests whether `flag` is marked dirty.
    pub const fn contains(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0 && flag.0 != 0
    }

    /// Marks `flag` as dirty.
    pub fn insert(&mut self, flag: Self) {
        self.0 |= flag.0;
    }

    /// Clears `flag`.
    pub fn remove(&mut self, flag: Self) {
        self.0 &= !flag.0;
    }

    /// Clears all dirty bits.
    pub fn clear(&mut self) {
        self.0 = 0;
    }
}

/// Minimal pure-Rust representation of `QSGMaterial`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QsgMaterial {
    flags: QsgMaterialFlags,
}

impl QsgMaterial {
    /// Creates a new material with empty flags.
    pub const fn new() -> Self {
        Self {
            flags: QsgMaterialFlags::NONE,
        }
    }

    /// Creates a material with the given initial `flags`.
    pub const fn with_flags(flags: QsgMaterialFlags) -> Self {
        Self { flags }
    }

    /// Returns the current material flags (`QSGMaterial::flags()`).
    pub const fn flags(&self) -> QsgMaterialFlags {
        self.flags
    }

    /// Sets or clears a material flag (`QSGMaterial::setFlag(flag, on)`).
    pub fn set_flag(&mut self, flag: QsgMaterialFlags, on: bool) {
        self.flags.set_flag(flag, on);
    }
}

/// Minimal pure-Rust representation of `QSGNode` / `QSGGeometryNode`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QsgNode {
    node_type: QsgNodeType,
    material: Option<QsgMaterial>,
    dirty_state: QsgDirtyFlags,
}

impl Default for QsgNode {
    fn default() -> Self {
        Self::new(QsgNodeType::BasicNodeType)
    }
}

impl QsgNode {
    /// Creates a scene-graph node of the given `node_type`.
    pub const fn new(node_type: QsgNodeType) -> Self {
        Self {
            node_type,
            material: None,
            dirty_state: QsgDirtyFlags::NONE,
        }
    }

    /// Creates a `QSGGeometryNode` (`QSGNode::GeometryNodeType`) with an optional material.
    pub const fn new_geometry(material: Option<QsgMaterial>) -> Self {
        Self {
            node_type: QsgNodeType::GeometryNodeType,
            material,
            dirty_state: QsgDirtyFlags::NONE,
        }
    }

    /// Returns the node type (`QSGNode::type()`).
    pub const fn node_type(&self) -> QsgNodeType {
        self.node_type
    }

    /// Returns an immutable reference to the geometry node's material, if present.
    pub const fn material(&self) -> Option<&QsgMaterial> {
        match self.node_type {
            QsgNodeType::GeometryNodeType => self.material.as_ref(),
            _ => None,
        }
    }

    /// Returns a mutable reference to the geometry node's material, if present.
    pub fn material_mut(&mut self) -> Option<&mut QsgMaterial> {
        match self.node_type {
            QsgNodeType::GeometryNodeType => self.material.as_mut(),
            _ => None,
        }
    }

    /// Replaces the material on a `GeometryNodeType` node.
    pub fn set_material(&mut self, material: Option<QsgMaterial>) -> VlcResult<()> {
        if self.node_type != QsgNodeType::GeometryNodeType {
            return Err(VlcError::InvalidArg(
                "only GeometryNodeType nodes own a QSGMaterial".to_string(),
            ));
        }
        self.material = material;
        Ok(())
    }

    /// Marks the specified dirty bits on the node (`QSGNode::markDirty`).
    pub fn mark_dirty(&mut self, bits: QsgDirtyFlags) {
        self.dirty_state.insert(bits);
    }

    /// Returns the current dirty bits.
    pub const fn dirty_state(&self) -> QsgDirtyFlags {
        self.dirty_state
    }

    /// Clears all dirty bits after a render pass consumes them.
    pub fn clear_dirty(&mut self) {
        self.dirty_state.clear();
    }
}

/// Paint-node update context mirroring `QQuickItem::UpdatePaintNodeData`.
#[derive(Debug, Clone, PartialEq)]
pub struct UpdatePaintNodeData {
    /// Whether the scene graph item transform node is active.
    pub has_transform_node: bool,
}

impl Default for UpdatePaintNodeData {
    fn default() -> Self {
        Self {
            has_transform_node: false,
        }
    }
}

/// Signal events emitted by [`ShaderEffectExt`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ShaderEffectSignal {
    /// `requiresFullMatrixChanged(bool)`
    RequiresFullMatrixChanged(bool),
    /// `supportsAtlasTexturesChanged()`
    SupportsAtlasTexturesChanged,
}

/// Base `QQuickShaderEffect` / `QQuickItem` state modeled for pure-Rust execution.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QuickShaderEffectBase {
    parent_id: Option<u64>,
    vertex_shader: String,
    fragment_shader: String,
    supports_atlas_textures: bool,
    visible: bool,
    update_requested: bool,
}

impl Default for QuickShaderEffectBase {
    fn default() -> Self {
        Self {
            parent_id: None,
            vertex_shader: String::new(),
            fragment_shader: String::new(),
            supports_atlas_textures: false,
            visible: true,
            update_requested: false,
        }
    }
}

impl QuickShaderEffectBase {
    /// Creates a base `QQuickShaderEffect` with an optional parent item identifier.
    pub fn new(parent_id: Option<u64>) -> Self {
        Self {
            parent_id,
            ..Self::default()
        }
    }

    /// Returns the parent `QQuickItem` identifier, if any.
    pub const fn parent_id(&self) -> Option<u64> {
        self.parent_id
    }

    /// Returns the vertex shader source or URI (`QQuickShaderEffect::vertexShader()`).
    pub fn vertex_shader(&self) -> &str {
        &self.vertex_shader
    }

    /// Sets the vertex shader source or URI and schedules an item update.
    pub fn set_vertex_shader(&mut self, shader: impl Into<String>) {
        let shader = shader.into();
        if self.vertex_shader != shader {
            self.vertex_shader = shader;
            self.update();
        }
    }

    /// Returns the fragment shader source or URI (`QQuickShaderEffect::fragmentShader()`).
    pub fn fragment_shader(&self) -> &str {
        &self.fragment_shader
    }

    /// Sets the fragment shader source or URI and schedules an item update.
    pub fn set_fragment_shader(&mut self, shader: impl Into<String>) {
        let shader = shader.into();
        if self.fragment_shader != shader {
            self.fragment_shader = shader;
            self.update();
        }
    }

    /// Returns whether atlas textures are supported (`supportsAtlasTextures()`).
    pub const fn supports_atlas_textures(&self) -> bool {
        self.supports_atlas_textures
    }

    /// Sets whether atlas textures are supported (`setSupportsAtlasTextures()`).
    /// Returns `true` if the value changed.
    pub fn set_supports_atlas_textures(&mut self, supports: bool) -> bool {
        if self.supports_atlas_textures == supports {
            return false;
        }
        self.supports_atlas_textures = supports;
        self.update();
        true
    }

    /// Returns whether the item is visible for paint-node creation.
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Sets item visibility and requests an update if it changed.
    pub fn set_visible(&mut self, visible: bool) {
        if self.visible != visible {
            self.visible = visible;
            self.update();
        }
    }

    /// Requests a scene-graph node update (`QQuickItem::update()`).
    pub fn update(&mut self) {
        self.update_requested = true;
    }

    /// Returns whether an update is currently pending.
    pub const fn is_update_requested(&self) -> bool {
        self.update_requested
    }

    /// Base `QQuickShaderEffect::updatePaintNode(oldNode, updatePaintNodeData)` behavior.
    pub fn update_paint_node(
        &mut self,
        old_node: Option<QsgNode>,
        _update_paint_node_data: &mut UpdatePaintNodeData,
    ) -> Option<QsgNode> {
        self.update_requested = false;
        if !self.visible {
            return None;
        }
        match old_node {
            Some(node) => Some(node),
            None => Some(QsgNode::new_geometry(Some(QsgMaterial::new()))),
        }
    }
}

/// Extension of `QQuickShaderEffect` ported from `ShaderEffectExt`.
///
/// Mirrors:
/// - `Q_PROPERTY(bool requiresFullMatrix MEMBER m_requiresFullMatrix NOTIFY requiresFullMatrixChanged FINAL)`
/// - `Q_PROPERTY(bool supportsAtlasTextures READ supportsAtlasTextures WRITE setSupportsAtlasTextures NOTIFY supportsAtlasTexturesChanged FINAL)`
/// - `connect(this, &ShaderEffectExt::requiresFullMatrixChanged, this, &QQuickItem::update)`
/// - `updatePaintNode(QSGNode *oldNode, UpdatePaintNodeData *updatePaintNodeData) override`
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ShaderEffectExt {
    base: QuickShaderEffectBase,
    requires_full_matrix: bool,
    emitted_signals: Vec<ShaderEffectSignal>,
}

impl Default for ShaderEffectExt {
    fn default() -> Self {
        Self::new(None)
    }
}

impl ShaderEffectExt {
    /// Constructs a `ShaderEffectExt` (`ShaderEffectExt(QQuickItem *parent = nullptr)`).
    ///
    /// Initializes `m_requiresFullMatrix = true` and wires `requiresFullMatrixChanged`
    /// to trigger `QQuickItem::update()`.
    pub fn new(parent_id: Option<u64>) -> Self {
        Self {
            base: QuickShaderEffectBase::new(parent_id),
            requires_full_matrix: true,
            emitted_signals: Vec::new(),
        }
    }

    /// Returns an immutable reference to the underlying `QQuickShaderEffect` base state.
    pub const fn base(&self) -> &QuickShaderEffectBase {
        &self.base
    }

    /// Returns a mutable reference to the underlying `QQuickShaderEffect` base state.
    pub fn base_mut(&mut self) -> &mut QuickShaderEffectBase {
        &mut self.base
    }

    /// Returns `m_requiresFullMatrix` (`true` by default).
    ///
    /// Note from upstream: this property is only respected when the vertex shader is custom.
    pub const fn requires_full_matrix(&self) -> bool {
        self.requires_full_matrix
    }

    /// Sets `m_requiresFullMatrix`.
    ///
    /// If the value changes, emits [`ShaderEffectSignal::RequiresFullMatrixChanged`]
    /// and invokes `QQuickItem::update()` via the constructor connection.
    pub fn set_requires_full_matrix(&mut self, requires_full_matrix: bool) {
        if self.requires_full_matrix != requires_full_matrix {
            self.requires_full_matrix = requires_full_matrix;
            self.emitted_signals
                .push(ShaderEffectSignal::RequiresFullMatrixChanged(requires_full_matrix));
            self.base.update();
        }
    }

    /// Returns `supportsAtlasTextures` from the base `QQuickShaderEffect`.
    pub const fn supports_atlas_textures(&self) -> bool {
        self.base.supports_atlas_textures()
    }

    /// Sets `supportsAtlasTextures` and emits [`ShaderEffectSignal::SupportsAtlasTexturesChanged`]
    /// if the value changed.
    pub fn set_supports_atlas_textures(&mut self, supports: bool) {
        if self.base.set_supports_atlas_textures(supports) {
            self.emitted_signals
                .push(ShaderEffectSignal::SupportsAtlasTexturesChanged);
        }
    }

    /// Returns the vertex shader string (`vertexShader()`).
    pub fn vertex_shader(&self) -> &str {
        self.base.vertex_shader()
    }

    /// Sets the vertex shader string.
    pub fn set_vertex_shader(&mut self, shader: impl Into<String>) {
        self.base.set_vertex_shader(shader);
    }

    /// Returns whether an update (`QQuickItem::update()`) is pending.
    pub const fn is_update_requested(&self) -> bool {
        self.base.is_update_requested()
    }

    /// Drains and returns all signals emitted since the last call.
    pub fn take_signals(&mut self) -> Vec<ShaderEffectSignal> {
        std::mem::take(&mut self.emitted_signals)
    }

    /// Port of `ShaderEffectExt::updatePaintNode(QSGNode *oldNode, UpdatePaintNodeData *updatePaintNodeData)`.
    ///
    /// Calls `QQuickShaderEffect::updatePaintNode` and, when a custom `vertexShader`
    /// is non-empty and the returned node is a `QSGGeometryNode` with a `QSGMaterial`,
    /// synchronizes `QSGMaterial::RequiresFullMatrix` with `m_requiresFullMatrix`
    /// and marks `QSGNode::DirtyMaterial` if the flag changed.
    pub fn update_paint_node(
        &mut self,
        old_node: Option<QsgNode>,
        update_paint_node_data: &mut UpdatePaintNodeData,
    ) -> Option<QsgNode> {
        let mut node = self
            .base
            .update_paint_node(old_node, update_paint_node_data);

        if !self.base.vertex_shader().is_empty() {
            if let Some(ref mut sg_node) = node {
                if sg_node.node_type() == QsgNodeType::GeometryNodeType {
                    let desired = self.requires_full_matrix;
                    let mut changed = false;
                    if let Some(material) = sg_node.material_mut() {
                        if material
                            .flags()
                            .test_flag(QsgMaterialFlags::REQUIRES_FULL_MATRIX)
                            != desired
                        {
                            material.set_flag(QsgMaterialFlags::REQUIRES_FULL_MATRIX, desired);
                            changed = true;
                        }
                    }
                    if changed {
                        sg_node.mark_dirty(QsgDirtyFlags::DIRTY_MATERIAL);
                    }
                }
            }
        }

        node
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_state_and_property_signals() {
        let mut effect = ShaderEffectExt::default();
        assert!(effect.requires_full_matrix());
        assert!(!effect.supports_atlas_textures());
        assert!(!effect.is_update_requested());
        assert!(effect.take_signals().is_empty());

        // Setting identical value does not emit signal or schedule update.
        effect.set_requires_full_matrix(true);
        assert!(!effect.is_update_requested());
        assert!(effect.take_signals().is_empty());

        // Changing requires_full_matrix emits signal and triggers QQuickItem::update().
        effect.set_requires_full_matrix(false);
        assert!(!effect.requires_full_matrix());
        assert!(effect.is_update_requested());
        assert_eq!(
            effect.take_signals(),
            vec![ShaderEffectSignal::RequiresFullMatrixChanged(false)]
        );

        // Changing supports_atlas_textures emits SupportsAtlasTexturesChanged.
        effect.set_supports_atlas_textures(true);
        effect.set_supports_atlas_textures(true);
        assert!(effect.supports_atlas_textures());
        assert_eq!(
            effect.take_signals(),
            vec![ShaderEffectSignal::SupportsAtlasTexturesChanged]
        );
    }

    #[test]
    fn update_paint_node_respects_custom_vertex_shader_only() {
        let mut effect = ShaderEffectExt::new(Some(42));
        let mut data = UpdatePaintNodeData::default();

        // Empty vertex shader: RequiresFullMatrix must NOT be applied.
        let node = effect
            .update_paint_node(None, &mut data)
            .expect("visible shader effect produces a geometry node");
        assert_eq!(node.node_type(), QsgNodeType::GeometryNodeType);
        let mat = node.material().expect("geometry node has material");
        assert!(!mat.flags().test_flag(QsgMaterialFlags::REQUIRES_FULL_MATRIX));
        assert!(!node.dirty_state().contains(QsgDirtyFlags::DIRTY_MATERIAL));

        // Custom vertex shader: default m_requiresFullMatrix (true) is synchronized.
        effect.set_vertex_shader("void main() { gl_Position = qt_Matrix * qt_Vertex; }");
        let node = effect
            .update_paint_node(Some(node), &mut data)
            .expect("reused geometry node");
        let mat = node.material().expect("geometry node has material");
        assert!(mat.flags().test_flag(QsgMaterialFlags::REQUIRES_FULL_MATRIX));
        assert!(node.dirty_state().contains(QsgDirtyFlags::DIRTY_MATERIAL));
    }

    #[test]
    fn update_paint_node_skips_dirty_mark_when_flag_already_matches() {
        let mut effect = ShaderEffectExt::default();
        effect.set_vertex_shader("custom.vert.qsb");
        let mut data = UpdatePaintNodeData::default();

        let mut node = effect
            .update_paint_node(None, &mut data)
            .expect("node created");
        assert!(node.dirty_state().contains(QsgDirtyFlags::DIRTY_MATERIAL));
        node.clear_dirty();

        // Re-running with matching flag must not re-mark DirtyMaterial.
        let node = effect
            .update_paint_node(Some(node), &mut data)
            .expect("node reused");
        assert!(!node.dirty_state().contains(QsgDirtyFlags::DIRTY_MATERIAL));

        // Flipping requires_full_matrix to false clears the flag and marks DirtyMaterial.
        effect.set_requires_full_matrix(false);
        let node = effect
            .update_paint_node(Some(node), &mut data)
            .expect("node reused");
        let mat = node.material().expect("material");
        assert!(!mat.flags().test_flag(QsgMaterialFlags::REQUIRES_FULL_MATRIX));
        assert!(node.dirty_state().contains(QsgDirtyFlags::DIRTY_MATERIAL));
    }

    #[test]
    fn update_paint_node_handles_non_geometry_missing_material_and_hidden_item() {
        let mut effect = ShaderEffectExt::default();
        effect.set_vertex_shader("custom.vert");
        let mut data = UpdatePaintNodeData::default();

        // Non-geometry node passes through unmodified.
        let basic = QsgNode::new(QsgNodeType::BasicNodeType);
        let out_basic = effect
            .update_paint_node(Some(basic), &mut data)
            .expect("basic node");
        assert_eq!(out_basic.node_type(), QsgNodeType::BasicNodeType);
        assert!(!out_basic.dirty_state().contains(QsgDirtyFlags::DIRTY_MATERIAL));

        // Geometry node without material passes through unmodified.
        let no_mat = QsgNode::new_geometry(None);
        let out_no_mat = effect
            .update_paint_node(Some(no_mat), &mut data)
            .expect("geometry node without material");
        assert!(out_no_mat.material().is_none());
        assert!(!out_no_mat.dirty_state().contains(QsgDirtyFlags::DIRTY_MATERIAL));

        // Invisible item returns None without panicking.
        effect.base_mut().set_visible(false);
        assert!(effect.update_paint_node(None, &mut data).is_none());
    }

    #[test]
    fn bitflags_and_geometry_material_validation() {
        let mut flags = QsgMaterialFlags::NONE;
        assert!(!flags.test_flag(QsgMaterialFlags::NONE));
        flags.set_flag(QsgMaterialFlags::BLENDING, true);
        flags.set_flag(QsgMaterialFlags::REQUIRES_FULL_MATRIX, true);
        assert!(flags.test_flag(QsgMaterialFlags::BLENDING));
        assert!(flags.test_flag(QsgMaterialFlags::REQUIRES_FULL_MATRIX));
        flags.set_flag(QsgMaterialFlags::BLENDING, false);
        assert!(!flags.test_flag(QsgMaterialFlags::BLENDING));

        let mut basic = QsgNode::new(QsgNodeType::BasicNodeType);
        assert!(basic.set_material(Some(QsgMaterial::new())).is_err());
    }
}
