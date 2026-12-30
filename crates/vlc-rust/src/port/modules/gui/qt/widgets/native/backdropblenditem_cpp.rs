//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/widgets/native/backdropblenditem.cpp`
//! (and its paired class contract in `backdropblenditem.hpp`).
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//! GNU General Public License for more details.
//!
//! You should have received a copy of the GNU General Public License along
//! with this program; if not, write to the Free Software Foundation, Inc.,
//! 51 Franklin Street, Fifth Floor, Boston, MA 02110-1301 USA.

use std::cmp::Ordering;

use crate::prelude::{VlcError, VlcResult};

/// Default vertex shader resource path used by [`BackdropBlendMaterialShader`].
pub const BACKDROP_BLEND_VERTEX_SHADER: &str = ":/shaders/BackdropBlend.vert.qsb";

/// Byte size of the `mat4 qt_Matrix` (64 bytes) + `float qt_Opacity` (4 bytes)
/// std140 uniform block header expected at binding 0.
pub const BACKDROP_BLEND_UNIFORM_HEADER_SIZE: usize = 68;

/// Byte size of the 4x4 matrix (`mat4 qt_Matrix`) inside the std140 uniform buffer.
pub const BACKDROP_BLEND_MATRIX_SIZE: usize = 64;

/// Byte offset of `float qt_Opacity` inside the std140 uniform buffer.
pub const BACKDROP_BLEND_OPACITY_OFFSET: usize = 64;

/// Unique identifier for a material type (mirrors `QSGMaterialType *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct MaterialTypeId(pub u64);

/// RGBA color value in `[0.0, 1.0]` floating-point space, mirroring `QColor`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct ColorRgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Default for ColorRgba {
    fn default() -> Self {
        Self::TRANSPARENT
    }
}

impl ColorRgba {
    /// `Qt::transparent` equivalent `(0.0, 0.0, 0.0, 0.0)`.
    pub const TRANSPARENT: Self = Self {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    };

    /// Constructs an RGBA color from normalized `[0.0, 1.0]` components.
    pub const fn from_rgbf(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    /// Constructs an RGBA color from 8-bit integer channels.
    pub fn from_rgba8(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self {
            r: f32::from(r) / 255.0,
            g: f32::from(g) / 255.0,
            b: f32::from(b) / 255.0,
            a: f32::from(a) / 255.0,
        }
    }

    /// Converts the normalized channels to a packed 32-bit `QRgb` (`0xAARRGGBB`).
    pub fn to_argb_u32(self) -> u32 {
        let to_u8 = |v: f32| -> u32 { (v.clamp(0.0, 1.0) * 255.0).round() as u32 };
        (to_u8(self.a) << 24)
            | (to_u8(self.r) << 16)
            | (to_u8(self.g) << 8)
            | to_u8(self.b)
    }

    /// Returns the premultiplied-alpha color used as the pipeline blend constant:
    /// `(r * a, g * a, b * a, a)`.
    pub fn premultiplied(self) -> Self {
        Self {
            r: self.r * self.a,
            g: self.g * self.a,
            b: self.b * self.a,
            a: self.a,
        }
    }
}

/// Graphics APIs exposed by `QSGRendererInterface::GraphicsApi`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RendererGraphicsApi {
    Unknown,
    Software,
    OpenVg,
    OpenGl,
    Direct3D11,
    Direct3D12,
    Vulkan,
    Metal,
    Null,
}

impl RendererGraphicsApi {
    /// Mirrors `QSGRendererInterface::isApiRhiBased(GraphicsApi)`.
    pub const fn is_api_rhi_based(self) -> bool {
        matches!(
            self,
            Self::OpenGl
                | Self::Direct3D11
                | Self::Direct3D12
                | Self::Vulkan
                | Self::Metal
                | Self::Null
        )
    }
}

/// Scene graph material render modes (`QSGRendererInterface::RenderMode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum RenderMode {
    #[default]
    RenderMode2D,
    RenderMode2DNoDepthBuffer,
    RenderMode3D,
}

/// Material flags mirroring `QSGMaterial::Flags`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MaterialFlags {
    pub blending: bool,
    pub requires_determinant: bool,
    pub requires_full_matrix_except_translate: bool,
    pub requires_full_matrix: bool,
    pub no_batching: bool,
}

/// Shader flags mirroring `QSGMaterialShader::Flags`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MaterialShaderFlags {
    pub updates_graphics_pipeline_state: bool,
}

/// Blend factors mirroring `QSGMaterialShader::GraphicsPipelineState::BlendFactor`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum BlendFactor {
    #[default]
    Zero,
    One,
    SrcColor,
    OneMinusSrcColor,
    DstColor,
    OneMinusDstColor,
    SrcAlpha,
    OneMinusSrcAlpha,
    DstAlpha,
    OneMinusDstAlpha,
    ConstantColor,
    OneMinusConstantColor,
    ConstantAlpha,
    OneMinusConstantAlpha,
}

/// Pipeline state subset updated by [`BackdropBlendMaterialShader::update_graphics_pipeline_state`].
#[derive(Debug, Clone, PartialEq)]
pub struct GraphicsPipelineState {
    pub blend_enable: bool,
    pub src_color: BlendFactor,
    pub dst_color: BlendFactor,
    pub blend_constant: ColorRgba,
}

impl Default for GraphicsPipelineState {
    fn default() -> Self {
        Self {
            blend_enable: false,
            src_color: BlendFactor::One,
            dst_color: BlendFactor::Zero,
            blend_constant: ColorRgba::TRANSPARENT,
        }
    }
}

/// Per-frame render state passed to [`BackdropBlendMaterialShader::update_uniform_data`].
#[derive(Debug, Clone)]
pub struct RenderState {
    pub matrix_dirty: bool,
    pub opacity_dirty: bool,
    pub combined_matrix: [f32; 16],
    pub opacity: f32,
    pub uniform_data: Vec<u8>,
}

impl RenderState {
    /// Creates a new `RenderState` with an identity matrix, unit opacity, and a
    /// zeroed uniform buffer sized for `extra_uniform_floats` custom floats.
    pub fn with_uniform_capacity(extra_uniform_floats: usize) -> Self {
        let identity = [
            1.0, 0.0, 0.0, 0.0, //
            0.0, 1.0, 0.0, 0.0, //
            0.0, 0.0, 1.0, 0.0, //
            0.0, 0.0, 0.0, 1.0, //
        ];
        Self {
            matrix_dirty: true,
            opacity_dirty: true,
            combined_matrix: identity,
            opacity: 1.0,
            uniform_data: vec![0u8; BACKDROP_BLEND_UNIFORM_HEADER_SIZE + extra_uniform_floats * 4],
        }
    }
}

/// Scene graph material driving backdrop blending in the alpha pass.
#[derive(Debug, Clone, PartialEq)]
pub struct BackdropBlendMaterial {
    material_type: MaterialTypeId,
    fragment_shader: String,
    flags: MaterialFlags,
    pub color: ColorRgba,
    pub uniforms: Vec<f32>,
}

impl BackdropBlendMaterial {
    /// Constructs a new `BackdropBlendMaterial` and enables `Blending` so the
    /// node is scheduled in the back-to-front alpha pass after opaque content.
    pub fn new(material_type: MaterialTypeId, fragment_shader: impl Into<String>) -> Self {
        Self {
            material_type,
            fragment_shader: fragment_shader.into(),
            flags: MaterialFlags {
                blending: true,
                ..MaterialFlags::default()
            },
            color: ColorRgba::TRANSPARENT,
            uniforms: Vec::new(),
        }
    }

    pub const fn material_type(&self) -> MaterialTypeId {
        self.material_type
    }

    pub fn fragment_shader(&self) -> &str {
        &self.fragment_shader
    }

    pub const fn flags(&self) -> MaterialFlags {
        self.flags
    }

    /// Creates the shader paired with this material.
    pub fn create_shader(&self, _render_mode: RenderMode) -> BackdropBlendMaterialShader {
        BackdropBlendMaterialShader::new(&self.fragment_shader)
    }

    /// Orders two `BackdropBlendMaterial` instances by packed RGBA color,
    /// uniform vector length, and element-wise uniform float values.
    pub fn compare(&self, other: &Self) -> Ordering {
        let a = self.color.to_argb_u32();
        let b = other.color.to_argb_u32();
        if a != b {
            return a.cmp(&b);
        }

        if self.uniforms.len() != other.uniforms.len() {
            return self.uniforms.len().cmp(&other.uniforms.len());
        }

        for (lhs, rhs) in self.uniforms.iter().zip(other.uniforms.iter()) {
            if lhs != rhs {
                return lhs.total_cmp(rhs);
            }
        }

        Ordering::Equal
    }
}

/// Shader state updater for [`BackdropBlendMaterial`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackdropBlendMaterialShader {
    vertex_shader: String,
    fragment_shader: String,
    flags: MaterialShaderFlags,
}

impl BackdropBlendMaterialShader {
    /// Configures the standard `BackdropBlend.vert.qsb` vertex shader, the
    /// subclass fragment shader, and `UpdatesGraphicsPipelineState`.
    pub fn new(fragment_shader: impl Into<String>) -> Self {
        Self {
            vertex_shader: BACKDROP_BLEND_VERTEX_SHADER.to_owned(),
            fragment_shader: fragment_shader.into(),
            flags: MaterialShaderFlags {
                updates_graphics_pipeline_state: true,
            },
        }
    }

    pub fn vertex_shader(&self) -> &str {
        &self.vertex_shader
    }

    pub fn fragment_shader(&self) -> &str {
        &self.fragment_shader
    }

    pub const fn flags(&self) -> MaterialShaderFlags {
        self.flags
    }

    /// Packs `qt_Matrix`, `qt_Opacity`, and trailing `std140` float uniforms
    /// into `state.uniform_data`. Returns `Ok(true)` if any bytes were updated.
    pub fn update_uniform_data(
        &self,
        state: &mut RenderState,
        new_material: &BackdropBlendMaterial,
        old_material: Option<&BackdropBlendMaterial>,
    ) -> VlcResult<bool> {
        let mut changed = false;

        if state.matrix_dirty {
            if state.uniform_data.len() < BACKDROP_BLEND_MATRIX_SIZE {
                return Err(VlcError::InvalidArg(format!(
                    "uniform buffer too small for matrix: {} < {}",
                    state.uniform_data.len(),
                    BACKDROP_BLEND_MATRIX_SIZE
                )));
            }
            for (idx, val) in state.combined_matrix.iter().enumerate() {
                let start = idx * 4;
                state.uniform_data[start..start + 4].copy_from_slice(&val.to_ne_bytes());
            }
            changed = true;
        }

        if state.opacity_dirty {
            if state.uniform_data.len() < BACKDROP_BLEND_UNIFORM_HEADER_SIZE {
                return Err(VlcError::InvalidArg(format!(
                    "uniform buffer too small for opacity: {} < {}",
                    state.uniform_data.len(),
                    BACKDROP_BLEND_UNIFORM_HEADER_SIZE
                )));
            }
            state.uniform_data[BACKDROP_BLEND_OPACITY_OFFSET..BACKDROP_BLEND_UNIFORM_HEADER_SIZE]
                .copy_from_slice(&state.opacity.to_ne_bytes());
            changed = true;
        }

        let uniforms_changed = match old_material {
            None => true,
            Some(old) => old.uniforms != new_material.uniforms,
        };

        if uniforms_changed {
            let extra_bytes = new_material.uniforms.len().saturating_mul(4);
            let required = BACKDROP_BLEND_UNIFORM_HEADER_SIZE + extra_bytes;
            if state.uniform_data.len() < required {
                return Err(VlcError::InvalidArg(format!(
                    "uniform buffer too small for custom uniforms: {} < {}",
                    state.uniform_data.len(),
                    required
                )));
            }
            for (idx, val) in new_material.uniforms.iter().enumerate() {
                let start = BACKDROP_BLEND_UNIFORM_HEADER_SIZE + idx * 4;
                state.uniform_data[start..start + 4].copy_from_slice(&val.to_ne_bytes());
            }
            changed = true;
        }

        Ok(changed)
    }

    /// Configures `dst = constant * src + dst * (1 - src)` blending across all
    /// channels (including alpha), using premultiplied `material.color` as
    /// the pipeline blend constant.
    pub fn update_graphics_pipeline_state(
        &self,
        ps: &mut GraphicsPipelineState,
        new_material: &BackdropBlendMaterial,
    ) -> bool {
        let mut change_made = false;

        if !ps.blend_enable {
            ps.blend_enable = true;
            change_made = true;
        }

        if ps.src_color != BlendFactor::ConstantColor {
            ps.src_color = BlendFactor::ConstantColor;
            change_made = true;
        }

        if ps.dst_color != BlendFactor::OneMinusSrcColor {
            ps.dst_color = BlendFactor::OneMinusSrcColor;
            change_made = true;
        }

        let blend_constant = new_material.color.premultiplied();
        if ps.blend_constant != blend_constant {
            ps.blend_constant = blend_constant;
            change_made = true;
        }

        change_made
    }
}

/// 2D rectangle mirroring `QRectF`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl RectF {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Mirrors `QRectF::isEmpty()` (true when width <= 0 or height <= 0).
    pub fn is_empty(self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }

    pub fn right(self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(self) -> f32 {
        self.y + self.height
    }
}

/// Vertex with 2D position and texture coordinates (`QSGGeometry::TexturedPoint2D`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct TexturedPoint2D {
    pub x: f32,
    pub y: f32,
    pub tx: f32,
    pub ty: f32,
}

/// Vertex buffer upload hint (`QSGGeometry::DataPattern`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DataPattern {
    AlwaysUploadPattern,
    StreamPattern,
    #[default]
    DynamicPattern,
    StaticPattern,
}

/// Quad geometry holding 4 textured 2D vertices (`QSGGeometry`).
#[derive(Debug, Clone, PartialEq)]
pub struct BackdropBlendGeometry {
    pub vertices: [TexturedPoint2D; 4],
    pub vertex_data_pattern: DataPattern,
    pub vertex_data_dirty: bool,
}

impl BackdropBlendGeometry {
    pub fn new(vertex_data_pattern: DataPattern) -> Self {
        Self {
            vertices: [TexturedPoint2D::default(); 4],
            vertex_data_pattern,
            vertex_data_dirty: false,
        }
    }

    /// Mirrors `QSGGeometry::updateTexturedRectGeometry(geometry, rect, textureRect)`
    /// for a 4-vertex triangle strip.
    pub fn update_textured_rect(&mut self, rect: RectF, texture_rect: RectF) {
        let x0 = rect.x;
        let x1 = rect.right();
        let y0 = rect.y;
        let y1 = rect.bottom();

        let u0 = texture_rect.x;
        let u1 = texture_rect.right();
        let v0 = texture_rect.y;
        let v1 = texture_rect.bottom();

        self.vertices = [
            TexturedPoint2D {
                x: x0,
                y: y0,
                tx: u0,
                ty: v0,
            },
            TexturedPoint2D {
                x: x0,
                y: y1,
                tx: u0,
                ty: v1,
            },
            TexturedPoint2D {
                x: x1,
                y: y0,
                tx: u1,
                ty: v0,
            },
            TexturedPoint2D {
                x: x1,
                y: y1,
                tx: u1,
                ty: v1,
            },
        ];
    }

    pub fn mark_vertex_data_dirty(&mut self) {
        self.vertex_data_dirty = true;
    }
}

/// Scene graph node flags (`QSGNode::Flag`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct NodeFlags {
    pub owns_geometry: bool,
    pub owns_material: bool,
}

/// Scene graph dirty flags (`QSGNode::DirtyStateBit`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DirtyState {
    pub dirty_geometry: bool,
    pub dirty_material: bool,
}

/// Scene graph geometry node (`QSGGeometryNode`) owned/updated by [`BackdropBlendItem`].
#[derive(Debug, Clone, PartialEq)]
pub struct BackdropBlendNode {
    pub geometry: BackdropBlendGeometry,
    pub material: BackdropBlendMaterial,
    pub flags: NodeFlags,
    pub dirty: DirtyState,
}

/// Subclass contract mirroring the protected pure-virtual methods of `BackdropBlendItem`:
/// `materialType()`, `fragmentShader()`, and `uniforms()`.
pub trait BackdropBlendProvider {
    fn material_type(&self) -> MaterialTypeId;
    fn fragment_shader(&self) -> &str;

    fn uniforms(&self) -> Vec<f32> {
        Vec::new()
    }
}

/// Base item state machine for rendering masked/blended backdrop overlays in a
/// RHI-based Qt Quick scene graph.
#[derive(Debug, Clone, PartialEq)]
pub struct BackdropBlendItem {
    color: ColorRgba,
    supported: bool,
    dirty_geometry: bool,
    has_contents: bool,
    bounding_rect: RectF,
    color_changed_count: u64,
    supported_changed_count: u64,
    update_count: u64,
}

impl Default for BackdropBlendItem {
    fn default() -> Self {
        Self::new()
    }
}

impl BackdropBlendItem {
    /// Initializes the item with `ItemHasContents = true`, `Qt::transparent`
    /// color, `supported = false`, and `dirty_geometry = true`.
    pub fn new() -> Self {
        Self {
            color: ColorRgba::TRANSPARENT,
            supported: false,
            dirty_geometry: true,
            has_contents: true,
            bounding_rect: RectF::default(),
            color_changed_count: 0,
            supported_changed_count: 0,
            update_count: 0,
        }
    }

    pub const fn has_contents(&self) -> bool {
        self.has_contents
    }

    pub const fn color(&self) -> ColorRgba {
        self.color
    }

    /// Sets the blend color, emitting `colorChanged` and scheduling `update()`
    /// only when the color actually changes. Returns `true` if changed.
    pub fn set_color(&mut self, color: ColorRgba) -> bool {
        if self.color == color {
            return false;
        }
        self.color = color;
        self.color_changed_count += 1;
        self.update_count += 1;
        true
    }

    pub const fn supported(&self) -> bool {
        self.supported
    }

    /// Updates `supported` from the window renderer interface's graphics API.
    /// Returns `true` if `supported` changed and emitted `supportedChanged`.
    pub fn update_supported(&mut self, graphics_api: Option<RendererGraphicsApi>) -> bool {
        let is_supported = graphics_api.is_some_and(RendererGraphicsApi::is_api_rhi_based);
        if self.supported == is_supported {
            return false;
        }
        self.supported = is_supported;
        self.supported_changed_count += 1;
        true
    }

    pub const fn bounding_rect(&self) -> RectF {
        self.bounding_rect
    }

    /// Updates the item's bounding rectangle and marks geometry dirty if width
    /// or height changed (mirroring `widthChanged` / `heightChanged` connections).
    pub fn set_bounding_rect(&mut self, rect: RectF) {
        let size_changed =
            self.bounding_rect.width != rect.width || self.bounding_rect.height != rect.height;
        self.bounding_rect = rect;
        if size_changed {
            self.mark_dirty_geometry();
        }
    }

    pub fn mark_dirty_geometry(&mut self) {
        self.dirty_geometry = true;
    }

    pub const fn is_geometry_dirty(&self) -> bool {
        self.dirty_geometry
    }

    pub const fn color_changed_count(&self) -> u64 {
        self.color_changed_count
    }

    pub const fn supported_changed_count(&self) -> u64 {
        self.supported_changed_count
    }

    pub const fn update_count(&self) -> u64 {
        self.update_count
    }

    /// Mirrors `BackdropBlendItem::updatePaintNode(QSGNode *oldNode, UpdatePaintNodeData *)`.
    ///
    /// Returns `None` (disposing any prior node) when the renderer is not RHI-based
    /// or the item bounding rect is empty. Otherwise creates or updates the
    /// geometry node and material, tracking `DirtyGeometry` and `DirtyMaterial`.
    pub fn update_paint_node(
        &mut self,
        old_node: Option<BackdropBlendNode>,
        provider: &dyn BackdropBlendProvider,
    ) -> Option<BackdropBlendNode> {
        let rect = self.bounding_rect;
        let tex_rect = RectF::new(0.0, 0.0, 1.0, 1.0);

        if !self.supported || rect.is_empty() {
            return None;
        }

        let mut node = old_node.unwrap_or_else(|| BackdropBlendNode {
            geometry: BackdropBlendGeometry::new(DataPattern::DynamicPattern),
            material: BackdropBlendMaterial::new(
                provider.material_type(),
                provider.fragment_shader(),
            ),
            flags: NodeFlags {
                owns_geometry: true,
                owns_material: true,
            },
            dirty: DirtyState::default(),
        });

        // Reset per-pass dirty notifications before evaluating changes.
        node.dirty = DirtyState::default();

        if self.dirty_geometry {
            node.geometry.update_textured_rect(rect, tex_rect);
            node.geometry.mark_vertex_data_dirty();
            node.dirty.dirty_geometry = true;
            self.dirty_geometry = false;
        }

        let values = provider.uniforms();
        if node.material.color != self.color || node.material.uniforms != values {
            node.material.color = self.color;
            node.material.uniforms = values;
            node.dirty.dirty_material = true;
        }

        Some(node)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestProvider {
        id: MaterialTypeId,
        shader: &'static str,
        uniforms: Vec<f32>,
    }

    impl BackdropBlendProvider for TestProvider {
        fn material_type(&self) -> MaterialTypeId {
            self.id
        }

        fn fragment_shader(&self) -> &str {
            self.shader
        }

        fn uniforms(&self) -> Vec<f32> {
            self.uniforms.clone()
        }
    }

    #[test]
    fn supported_requires_rhi_graphics_api() {
        let mut item = BackdropBlendItem::new();
        assert!(!item.supported());
        assert!(item.has_contents());

        // Non-RHI APIs keep supported = false and emit no change signal.
        assert!(!item.update_supported(None));
        assert!(!item.update_supported(Some(RendererGraphicsApi::Software)));
        assert_eq!(item.supported_changed_count(), 0);

        // RHI-based API transitions supported -> true once.
        assert!(item.update_supported(Some(RendererGraphicsApi::Vulkan)));
        assert!(item.supported());
        assert_eq!(item.supported_changed_count(), 1);

        // Re-evaluating another RHI API does not emit a duplicate signal.
        assert!(!item.update_supported(Some(RendererGraphicsApi::Direct3D11)));
        assert_eq!(item.supported_changed_count(), 1);
    }

    #[test]
    fn update_paint_node_lifecycle_and_dirty_tracking() {
        let mut item = BackdropBlendItem::new();
        let mut provider = TestProvider {
            id: MaterialTypeId(7),
            shader: ":/shaders/RoundedMask.frag.qsb",
            uniforms: vec![12.0, 2.5],
        };

        // Not supported or empty rect -> drops/omits node.
        assert!(item.update_paint_node(None, &provider).is_none());

        item.update_supported(Some(RendererGraphicsApi::Metal));
        assert!(item.update_paint_node(None, &provider).is_none());

        item.set_bounding_rect(RectF::new(10.0, 20.0, 200.0, 100.0));
        item.set_color(ColorRgba::from_rgbf(0.25, 0.5, 0.75, 0.5));

        let node = item
            .update_paint_node(None, &provider)
            .expect("node created when supported and non-empty");
        assert!(node.flags.owns_geometry && node.flags.owns_material);
        assert!(node.dirty.dirty_geometry);
        assert!(node.dirty.dirty_material);
        assert!(!item.is_geometry_dirty());
        assert_eq!(
            node.geometry.vertices[3],
            TexturedPoint2D {
                x: 210.0,
                y: 120.0,
                tx: 1.0,
                ty: 1.0
            }
        );

        // Steady-state update clears dirty bits.
        let node = item.update_paint_node(Some(node), &provider).unwrap();
        assert!(!node.dirty.dirty_geometry);
        assert!(!node.dirty.dirty_material);

        // Changing uniforms marks only material dirty.
        provider.uniforms = vec![16.0, 2.5];
        let node = item.update_paint_node(Some(node), &provider).unwrap();
        assert!(!node.dirty.dirty_geometry);
        assert!(node.dirty.dirty_material);
    }

    #[test]
    fn shader_packs_std140_uniforms_and_updates_pipeline_blend_state() {
        let mut mat = BackdropBlendMaterial::new(MaterialTypeId(1), ":/shaders/Test.frag.qsb");
        mat.color = ColorRgba::from_rgbf(0.8, 0.4, 0.2, 0.5);
        mat.uniforms = vec![4.0, 8.0];

        let shader = mat.create_shader(RenderMode::RenderMode2D);
        assert_eq!(shader.vertex_shader(), BACKDROP_BLEND_VERTEX_SHADER);
        assert!(shader.flags().updates_graphics_pipeline_state);

        let mut state = RenderState::with_uniform_capacity(2);
        state.opacity = 0.75;
        assert!(shader.update_uniform_data(&mut state, &mat, None).unwrap());

        let opacity_bytes =
            &state.uniform_data[BACKDROP_BLEND_OPACITY_OFFSET..BACKDROP_BLEND_UNIFORM_HEADER_SIZE];
        assert_eq!(f32::from_ne_bytes(opacity_bytes.try_into().unwrap()), 0.75);
        let u0 = &state.uniform_data
            [BACKDROP_BLEND_UNIFORM_HEADER_SIZE..BACKDROP_BLEND_UNIFORM_HEADER_SIZE + 4];
        let u1 = &state.uniform_data
            [BACKDROP_BLEND_UNIFORM_HEADER_SIZE + 4..BACKDROP_BLEND_UNIFORM_HEADER_SIZE + 8];
        assert_eq!(f32::from_ne_bytes(u0.try_into().unwrap()), 4.0);
        assert_eq!(f32::from_ne_bytes(u1.try_into().unwrap()), 8.0);

        let mut ps = GraphicsPipelineState::default();
        assert!(shader.update_graphics_pipeline_state(&mut ps, &mat));
        assert!(ps.blend_enable);
        assert_eq!(ps.src_color, BlendFactor::ConstantColor);
        assert_eq!(ps.dst_color, BlendFactor::OneMinusSrcColor);
        assert_eq!(
            ps.blend_constant,
            ColorRgba::from_rgbf(0.4, 0.2, 0.1, 0.5)
        );
        // Second call with identical state reports no changes.
        assert!(!shader.update_graphics_pipeline_state(&mut ps, &mat));
    }

    #[test]
    fn material_compare_orders_by_color_then_uniforms() {
        let mut a = BackdropBlendMaterial::new(MaterialTypeId(1), ":/s.frag.qsb");
        let mut b = BackdropBlendMaterial::new(MaterialTypeId(1), ":/s.frag.qsb");
        assert_eq!(a.compare(&b), Ordering::Equal);

        a.color = ColorRgba::from_rgba8(10, 20, 30, 255);
        b.color = ColorRgba::from_rgba8(10, 20, 31, 255);
        assert_eq!(a.compare(&b), Ordering::Less);

        b.color = a.color;
        a.uniforms = vec![1.0];
        b.uniforms = vec![1.0, 2.0];
        assert_eq!(a.compare(&b), Ordering::Less);

        b.uniforms = vec![0.5];
        assert_eq!(a.compare(&b), Ordering::Greater);
    }
}
