//! Pure-Rust port of `modules/gui/qt/widgets/native/backdropblenditem.hpp`
//! from `videolan/vlc`.
//!
//! Upstream provenance:
//! - `modules/gui/qt/widgets/native/backdropblenditem.hpp`
//!   (Copyright (C) 2026 VLC authors and VideoLAN, GPL-2.0-or-later)
//!
//! Base abstraction for Qt Quick items that replace what is rendered beneath
//! them with `color`, weighted by a per-fragment `coverage` computed by the
//! subclass's fragment shader:
//!
//! ```text
//! dst = color * coverage + dst * (1 - coverage)
//! ```
//!
//! This blending is applied across all four channels, including the alpha
//! channel. Where `coverage == 1.0`, `color` is written verbatim (not blended
//! over the backdrop); where `coverage == 0.0`, the backdrop is unchanged.
//! `color` is supplied to the graphics pipeline as the blend constant while the
//! fragment shader outputs `coverage * qt_Opacity` in all channels.
//!
//! Fragment shaders receive `coord` at location 0 in item coordinates from
//! `BackdropBlend.vert` and declare an `std140` uniform block at binding 0:
//!
//! ```glsl
//! layout(std140, binding = 0) uniform buf {
//!     mat4 qt_Matrix;
//!     float qt_Opacity;
//!     float ...;
//! };
//! ```
//!
//! Rendering requires an RHI-based Qt Scene Graph backend; otherwise nothing is
//! rendered (see [`BackdropBlendItem::supported`]).

#![allow(dead_code)]

use crate::prelude::*;

/// Resource path for the shared vertex shader (`:/shaders/BackdropBlend.vert.qsb`).
pub const BACKDROP_BLEND_VERTEX_SHADER: &str = ":/shaders/BackdropBlend.vert.qsb";

/// Byte offset of `mat4 qt_Matrix` inside the `std140` uniform block.
pub const BACKDROP_BLEND_UNIFORM_MATRIX_OFFSET: usize = 0;

/// Byte size of `mat4 qt_Matrix` (16 x `f32`).
pub const BACKDROP_BLEND_UNIFORM_MATRIX_SIZE: usize = 64;

/// Byte offset of `float qt_Opacity` inside the `std140` uniform block.
pub const BACKDROP_BLEND_UNIFORM_OPACITY_OFFSET: usize = 64;

/// Byte size of `float qt_Opacity` (1 x `f32`).
pub const BACKDROP_BLEND_UNIFORM_OPACITY_SIZE: usize = 4;

/// Byte offset where subclass custom `float` uniforms begin (`std140`, tightly packed).
pub const BACKDROP_BLEND_UNIFORM_CUSTOM_OFFSET: usize = 68;

/// Normalized RGBA color representation mirroring Qt's `QColor`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct QtColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Default for QtColor {
    fn default() -> Self {
        Self::TRANSPARENT
    }
}

impl QtColor {
    /// `Qt::transparent` (`rgba(0.0, 0.0, 0.0, 0.0)`).
    pub const TRANSPARENT: Self = Self {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    };

    /// Constructs a color from normalized floating-point RGBA channels clamped to `[0.0, 1.0]`.
    pub const fn from_rgba_f32(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self {
            r: clamp_unit(r),
            g: clamp_unit(g),
            b: clamp_unit(b),
            a: clamp_unit(a),
        }
    }

    /// Constructs a color from 8-bit sRGB/RGBA components (`QColor(r, g, b, a)`).
    pub fn from_rgba8(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self {
            r: f32::from(r) / 255.0,
            g: f32::from(g) / 255.0,
            b: f32::from(b) / 255.0,
            a: f32::from(a) / 255.0,
        }
    }

    /// Packs the color into a 32-bit `0xAARRGGBB` (`QRgb`) integer.
    pub fn to_qrgb(self) -> u32 {
        let a = (clamp_unit(self.a) * 255.0).round() as u32;
        let r = (clamp_unit(self.r) * 255.0).round() as u32;
        let g = (clamp_unit(self.g) * 255.0).round() as u32;
        let b = (clamp_unit(self.b) * 255.0).round() as u32;
        (a << 24) | (r << 16) | (g << 8) | b
    }

    /// Computes the premultiplied RGBA blend constant used by `BackdropBlendMaterialShader`.
    pub const fn premultiplied_blend_constant(self) -> [f32; 4] {
        [
            self.r * self.a,
            self.g * self.a,
            self.b * self.a,
            self.a,
        ]
    }
}

const fn clamp_unit(v: f32) -> f32 {
    if v < 0.0 {
        0.0
    } else if v > 1.0 {
        1.0
    } else {
        v
    }
}

/// 2D floating-point rectangle mirroring `QRectF`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct QtRectF {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl QtRectF {
    /// Creates a new `QtRectF`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns `true` when the rectangle has non-positive area (`QRectF::isEmpty`).
    pub fn is_empty(self) -> bool {
        !self.width.is_finite()
            || !self.height.is_finite()
            || self.width <= 0.0
            || self.height <= 0.0
    }
}

/// Scene-graph graphics API backends mirroring `QSGRendererInterface::GraphicsApi`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum GraphicsApi {
    #[default]
    Unknown,
    Software,
    OpenVg,
    OpenGl,
    Direct3D11,
    Vulkan,
    Metal,
    Null,
    Direct3D12,
}

impl GraphicsApi {
    /// Mirrors `QSGRendererInterface::isApiRhiBased(GraphicsApi)`.
    pub const fn is_api_rhi_based(self) -> bool {
        matches!(
            self,
            Self::OpenGl | Self::Direct3D11 | Self::Vulkan | Self::Metal | Self::Direct3D12
        )
    }
}

/// Unique scene-graph material type identifier mirroring `QSGMaterialType *`.
///
/// Each `BackdropBlendItem` subclass must supply a distinct `SgMaterialType`
/// per fragment shader so Qt's scene-graph material batching remains sound.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct SgMaterialType {
    pub id: u64,
    pub name: &'static str,
}

impl SgMaterialType {
    /// Creates a unique material type token.
    pub const fn new(id: u64, name: &'static str) -> Self {
        Self { id, name }
    }
}

/// Signals emitted by `BackdropBlendItem` (`signals:` in `backdropblenditem.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum BackdropBlendSignal {
    ColorChanged,
    SupportedChanged,
}

/// Protected shader/material contract implemented by `BackdropBlendItem` subclasses.
///
/// Mirrors the protected pure-virtual and virtual methods of `BackdropBlendItem`:
/// - `materialType()`
/// - `fragmentShader()`
/// - `uniforms()`
pub trait BackdropBlendShader {
    /// Unique material type for this fragment shader (`materialType()`).
    fn material_type(&self) -> SgMaterialType;

    /// Fragment shader path or source identifier (`fragmentShader()`).
    fn fragment_shader(&self) -> &str;

    /// Values of the uniform block members following `qt_Opacity`, in declaration order.
    ///
    /// Defaults to an empty vector (`virtual QVector<float> uniforms() const { return {}; }`).
    fn uniforms(&self) -> Vec<f32> {
        Vec::new()
    }
}

/// Scene-graph material state synchronized by `BackdropBlendItem::updatePaintNode`.
#[derive(Debug, Clone, PartialEq)]
pub struct BackdropBlendMaterialState {
    pub material_type: SgMaterialType,
    pub vertex_shader: &'static str,
    pub fragment_shader: String,
    pub blending_enabled: bool,
    pub color: QtColor,
    pub uniforms: Vec<f32>,
}

/// Scene-graph geometry/material node produced by `BackdropBlendItem::update_paint_node`.
#[derive(Debug, Clone, PartialEq)]
pub struct BackdropBlendPaintNode {
    pub geometry_rect: QtRectF,
    pub tex_rect: QtRectF,
    pub material: BackdropBlendMaterialState,
    pub geometry_dirty: bool,
    pub material_dirty: bool,
}

/// Pure-Rust port of `BackdropBlendItem` (`modules/gui/qt/widgets/native/backdropblenditem.hpp`).
///
/// Generic over `S: BackdropBlendShader` to model the C++ protected virtual
/// subclass interface (`materialType()`, `fragmentShader()`, `uniforms()`)
/// cleanly without raw pointers or `unsafe` code.
#[derive(Debug, Clone, PartialEq)]
pub struct BackdropBlendItem<S: BackdropBlendShader> {
    shader: S,
    color: QtColor,
    supported: bool,
    dirty_geometry: bool,
    has_contents: bool,
    width: f64,
    height: f64,
    update_requested: bool,
    emitted_signals: Vec<BackdropBlendSignal>,
}

impl<S: BackdropBlendShader> BackdropBlendItem<S> {
    /// Constructs a new `BackdropBlendItem` with default `Qt::transparent` color,
    /// `supported = false`, `dirty_geometry = true`, and `ItemHasContents` enabled.
    pub fn new(shader: S) -> Self {
        Self {
            shader,
            color: QtColor::TRANSPARENT,
            supported: false,
            dirty_geometry: true,
            has_contents: true,
            width: 0.0,
            height: 0.0,
            update_requested: false,
            emitted_signals: Vec::new(),
        }
    }

    /// Returns the immutable reference to the subclass shader provider.
    pub const fn shader(&self) -> &S {
        &self.shader
    }

    /// Returns the mutable reference to the subclass shader provider.
    pub fn shader_mut(&mut self) -> &mut S {
        &mut self.shader
    }

    /// Returns the current blend color (`BackdropBlendItem::color`).
    pub const fn color(&self) -> QtColor {
        self.color
    }

    /// Sets the blend color (`BackdropBlendItem::setColor`).
    ///
    /// Returns `true` if the color changed (emitting [`BackdropBlendSignal::ColorChanged`]
    /// and scheduling an update).
    pub fn set_color(&mut self, color: QtColor) -> bool {
        if self.color == color {
            return false;
        }
        self.color = color;
        self.emitted_signals.push(BackdropBlendSignal::ColorChanged);
        self.update();
        true
    }

    /// Returns whether the current scene graph backend supports this item
    /// (`BackdropBlendItem::supported`).
    pub const fn supported(&self) -> bool {
        self.supported
    }

    /// Updates `supported` from the attached window's renderer graphics API
    /// (`BackdropBlendItem::updateSupported`).
    ///
    /// Returns `true` if `supported` changed (emitting [`BackdropBlendSignal::SupportedChanged`]).
    pub fn update_supported(&mut self, graphics_api: Option<GraphicsApi>) -> bool {
        let supported = graphics_api.is_some_and(GraphicsApi::is_api_rhi_based);
        if self.supported == supported {
            return false;
        }
        self.supported = supported;
        self.emitted_signals
            .push(BackdropBlendSignal::SupportedChanged);
        true
    }

    /// Updates item dimensions, marking geometry dirty on width/height changes
    /// (`widthChanged` / `heightChanged` -> `markDirtyGeometry`).
    pub fn set_size(&mut self, width: f64, height: f64) {
        if self.width != width || self.height != height {
            self.width = width;
            self.height = height;
            self.mark_dirty_geometry();
            self.update();
        }
    }

    /// Marks the item's textured quad geometry dirty (`BackdropBlendItem::markDirtyGeometry`).
    pub fn mark_dirty_geometry(&mut self) {
        self.dirty_geometry = true;
    }

    /// Returns whether `dirty_geometry` is currently set.
    pub const fn is_geometry_dirty(&self) -> bool {
        self.dirty_geometry
    }

    /// Returns `QQuickItem::ItemHasContents` flag state.
    pub const fn has_contents(&self) -> bool {
        self.has_contents
    }

    /// Returns the item's local bounding rectangle (`0, 0, width, height`).
    pub const fn bounding_rect(&self) -> QtRectF {
        QtRectF::new(0.0, 0.0, self.width, self.height)
    }

    /// Schedules a scene graph update (`QQuickItem::update`).
    pub fn update(&mut self) {
        self.update_requested = true;
    }

    /// Returns whether an update has been scheduled since the last `update_paint_node`.
    pub const fn is_update_requested(&self) -> bool {
        self.update_requested
    }

    /// Drains recorded signals emitted since the previous call.
    pub fn take_signals(&mut self) -> Vec<BackdropBlendSignal> {
        std::mem::take(&mut self.emitted_signals)
    }

    /// Updates or creates the scene-graph paint node (`BackdropBlendItem::updatePaintNode`).
    ///
    /// Returns `None` if `!self.supported` or `self.bounding_rect().is_empty()`.
    pub fn update_paint_node(
        &mut self,
        existing: Option<BackdropBlendPaintNode>,
    ) -> Option<BackdropBlendPaintNode> {
        self.update_requested = false;
        let rect = self.bounding_rect();
        let tex_rect = QtRectF::new(0.0, 0.0, 1.0, 1.0);

        if !self.supported || rect.is_empty() {
            return None;
        }

        let values = self.shader.uniforms();
        let mut node = match existing {
            Some(mut node) => {
                node.geometry_dirty = false;
                node.material_dirty = false;
                node
            }
            None => BackdropBlendPaintNode {
                geometry_rect: rect,
                tex_rect,
                material: BackdropBlendMaterialState {
                    material_type: self.shader.material_type(),
                    vertex_shader: BACKDROP_BLEND_VERTEX_SHADER,
                    fragment_shader: self.shader.fragment_shader().to_string(),
                    blending_enabled: true,
                    color: QtColor::TRANSPARENT,
                    uniforms: Vec::new(),
                },
                geometry_dirty: false,
                material_dirty: false,
            },
        };

        if self.dirty_geometry {
            node.geometry_rect = rect;
            node.tex_rect = tex_rect;
            node.geometry_dirty = true;
            self.dirty_geometry = false;
        }

        if node.material.color != self.color || node.material.uniforms != values {
            node.material.color = self.color;
            node.material.uniforms = values;
            node.material_dirty = true;
        }

        Some(node)
    }
}

/// Packs the `std140` uniform buffer expected by `BackdropBlend.vert` and
/// subclass fragment shaders:
///
/// - bytes `0..64`: `mat4 qt_Matrix`
/// - bytes `64..68`: `float qt_Opacity`
/// - bytes `68..`: tightly packed `f32` values returned by [`BackdropBlendShader::uniforms`]
pub fn pack_std140_uniform_buffer(
    matrix: &[f32; 16],
    opacity: f32,
    custom_uniforms: &[f32],
) -> VlcResult<Vec<u8>> {
    if !opacity.is_finite() {
        return Err(VlcError::InvalidArg(
            "qt_Opacity must be a finite float".to_string(),
        ));
    }
    if custom_uniforms.iter().any(|v| !v.is_finite()) {
        return Err(VlcError::InvalidArg(
            "custom backdrop blend uniforms must be finite floats".to_string(),
        ));
    }

    let total_bytes =
        BACKDROP_BLEND_UNIFORM_CUSTOM_OFFSET + custom_uniforms.len().saturating_mul(4);
    let mut buf = Vec::with_capacity(total_bytes);

    for &m in matrix {
        buf.extend_from_slice(&m.to_ne_bytes());
    }
    buf.extend_from_slice(&opacity.to_ne_bytes());
    for &u in custom_uniforms {
        buf.extend_from_slice(&u.to_ne_bytes());
    }

    Ok(buf)
}

/// Applies the documented backdrop blend equation across all four RGBA channels:
///
/// `dst_out = color_premul * coverage + dst * (1.0 - coverage)`
pub fn blend_backdrop_channelwise(dst: [f32; 4], color: QtColor, coverage: f32) -> [f32; 4] {
    let cov = clamp_unit(coverage);
    let inv = 1.0 - cov;
    let c = color.premultiplied_blend_constant();
    [
        c[0] * cov + dst[0] * inv,
        c[1] * cov + dst[1] * inv,
        c[2] * cov + dst[2] * inv,
        c[3] * cov + dst[3] * inv,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestMaskShader {
        radius: f32,
    }

    impl BackdropBlendShader for TestMaskShader {
        fn material_type(&self) -> SgMaterialType {
            SgMaterialType::new(1, "TestMaskMaterial")
        }

        fn fragment_shader(&self) -> &str {
            ":/shaders/TestMask.frag.qsb"
        }

        fn uniforms(&self) -> Vec<f32> {
            vec![self.radius]
        }
    }

    #[test]
    fn default_state_and_property_signals() {
        let mut item = BackdropBlendItem::new(TestMaskShader { radius: 8.0 });
        assert_eq!(item.color(), QtColor::TRANSPARENT);
        assert!(!item.supported());
        assert!(item.is_geometry_dirty());
        assert!(item.has_contents());

        // Setting the same color emits no signal.
        assert!(!item.set_color(QtColor::TRANSPARENT));
        assert!(item.take_signals().is_empty());

        let tint = QtColor::from_rgba8(32, 64, 128, 255);
        assert!(item.set_color(tint));
        assert_eq!(item.color(), tint);
        assert!(item.is_update_requested());
        assert_eq!(item.take_signals(), vec![BackdropBlendSignal::ColorChanged]);

        // Software / Null backends are not RHI-based; Vulkan is.
        assert!(!item.update_supported(Some(GraphicsApi::Software)));
        assert!(item.update_supported(Some(GraphicsApi::Vulkan)));
        assert!(item.supported());
        assert_eq!(
            item.take_signals(),
            vec![BackdropBlendSignal::SupportedChanged]
        );
    }

    #[test]
    fn update_paint_node_lifecycle_and_dirty_flags() {
        let mut item = BackdropBlendItem::new(TestMaskShader { radius: 12.0 });
        item.set_size(200.0, 100.0);
        item.set_color(QtColor::from_rgba_f32(1.0, 0.5, 0.0, 1.0));

        // Unsupported backend yields no paint node.
        assert!(item.update_paint_node(None).is_none());

        item.update_supported(Some(GraphicsApi::Direct3D11));
        let node = item
            .update_paint_node(None)
            .expect("RHI backend with non-empty rect should create node");
        assert!(node.geometry_dirty);
        assert!(node.material_dirty);
        assert!(node.material.blending_enabled);
        assert_eq!(node.material.vertex_shader, BACKDROP_BLEND_VERTEX_SHADER);
        assert_eq!(node.material.fragment_shader, ":/shaders/TestMask.frag.qsb");
        assert_eq!(node.material.uniforms, vec![12.0]);
        assert!(!item.is_geometry_dirty());

        // Subsequent update with no changes clears dirty flags on node.
        let node = item.update_paint_node(Some(node)).unwrap();
        assert!(!node.geometry_dirty);
        assert!(!node.material_dirty);

        // Changing a subclass uniform marks only material dirty.
        item.shader_mut().radius = 24.0;
        let node = item.update_paint_node(Some(node)).unwrap();
        assert!(!node.geometry_dirty);
        assert!(node.material_dirty);
        assert_eq!(node.material.uniforms, vec![24.0]);

        // Empty bounding rect drops the node.
        item.set_size(0.0, 100.0);
        assert!(item.update_paint_node(Some(node)).is_none());
    }

    #[test]
    fn std140_uniform_packing_and_coverage_blending() {
        let identity = [
            1.0, 0.0, 0.0, 0.0,
            0.0, 1.0, 0.0, 0.0,
            0.0, 0.0, 1.0, 0.0,
            0.0, 0.0, 0.0, 1.0,
        ];
        let buf = pack_std140_uniform_buffer(&identity, 0.75, &[4.0, 8.0]).unwrap();
        assert_eq!(buf.len(), BACKDROP_BLEND_UNIFORM_CUSTOM_OFFSET + 8);
        assert_eq!(
            &buf[BACKDROP_BLEND_UNIFORM_OPACITY_OFFSET..BACKDROP_BLEND_UNIFORM_CUSTOM_OFFSET],
            &0.75_f32.to_ne_bytes()
        );
        assert_eq!(&buf[68..72], &4.0_f32.to_ne_bytes());
        assert_eq!(&buf[72..76], &8.0_f32.to_ne_bytes());

        assert!(pack_std140_uniform_buffer(&identity, f32::NAN, &[]).is_err());

        let dst = [0.2, 0.4, 0.6, 0.8];
        let color = QtColor::from_rgba_f32(1.0, 0.0, 0.5, 1.0);
        // Full coverage replaces destination verbatim.
        assert_eq!(
            blend_backdrop_channelwise(dst, color, 1.0),
            [1.0, 0.0, 0.5, 1.0]
        );
        // Zero coverage leaves destination untouched.
        assert_eq!(blend_backdrop_channelwise(dst, color, 0.0), dst);
    }
}
