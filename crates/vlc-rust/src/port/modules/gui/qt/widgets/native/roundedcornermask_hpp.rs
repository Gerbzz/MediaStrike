//! Pure-Rust port of `modules/gui/qt/widgets/native/roundedcornermask.hpp`
//! from `videolan/vlc` (with matching implementation contract from
//! `roundedcornermask.cpp`).
//!
//! Upstream provenance:
//! - `modules/gui/qt/widgets/native/roundedcornermask.hpp`
//!   (Copyright (C) 2026 VLC authors and VideoLAN, GPL-2.0-or-later)
//!
//! This item replaces the area outside of a rounded corner arc with `color`,
//! with anti-aliasing at the arc edge (see `BackdropBlendItem`). This allows
//! rounding the corner of arbitrary content without rendering it into an
//! intermediate texture, as long as this item is rendered after (above) the
//! content.
//!
//! The item is expected to be square, its size being the radius of the arc.
//! The arc center is placed at the opposite of the `corner` of the item.

#![allow(dead_code)]

use crate::prelude::*;

/// Resource path for the shared vertex shader (`:/shaders/BackdropBlend.vert.qsb`).
pub const BACKDROP_BLEND_VERTEX_SHADER: &str = ":/shaders/BackdropBlend.vert.qsb";

/// Resource path for the rounded corner arc fragment shader (`:/shaders/Arc.frag.qsb`).
pub const ROUNDED_CORNER_MASK_FRAGMENT_SHADER: &str = ":/shaders/Arc.frag.qsb";

/// Number of custom `float` uniforms appended after `qt_Opacity` (`flipX`, `flipY`).
pub const ROUNDED_CORNER_MASK_UNIFORM_COUNT: usize = 2;

/// Minimum derivative width floor used by `Arc.frag` (`max(fwidth(dist), 1e-4)`).
pub const ARC_MIN_AA_WIDTH: f32 = 1e-4;

/// Byte offset where subclass custom `float` uniforms start in the `std140` uniform block.
pub const STD140_CUSTOM_UNIFORM_OFFSET: usize = 68;

/// Corner of a rectangle (`Qt::Corner`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum QtCorner {
    /// Top-left corner (`Qt::TopLeftCorner`, default for `RoundedCornerMask`).
    #[default]
    TopLeftCorner,
    /// Top-right corner (`Qt::TopRightCorner`).
    TopRightCorner,
    /// Bottom-left corner (`Qt::BottomLeftCorner`).
    BottomLeftCorner,
    /// Bottom-right corner (`Qt::BottomRightCorner`).
    BottomRightCorner,
}

impl QtCorner {
    /// Returns `true` for right-side corners (`TopRightCorner` or `BottomRightCorner`).
    pub const fn is_right(self) -> bool {
        matches!(self, Self::TopRightCorner | Self::BottomRightCorner)
    }

    /// Returns `true` for bottom-side corners (`BottomLeftCorner` or `BottomRightCorner`).
    pub const fn is_bottom(self) -> bool {
        matches!(self, Self::BottomLeftCorner | Self::BottomRightCorner)
    }

    /// Returns `[flipX, flipY]` shader uniform values matching
    /// `RoundedCornerMask::uniforms()`.
    pub const fn flip_uniforms(self) -> [f32; 2] {
        [
            if self.is_right() { 1.0 } else { 0.0 },
            if self.is_bottom() { 1.0 } else { 0.0 },
        ]
    }

    /// Returns the normalized `[x, y]` arc center in item coordinates `[0.0, 1.0]^2`,
    /// placed at the opposite corner of `self`.
    pub const fn arc_center_normalized(self) -> [f32; 2] {
        [
            if self.is_right() { 0.0 } else { 1.0 },
            if self.is_bottom() { 0.0 } else { 1.0 },
        ]
    }
}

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

    /// Constructs a color from normalized RGBA components clamped to `[0.0, 1.0]`.
    pub const fn from_rgba_f32(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self {
            r: clamp_unit_const(r),
            g: clamp_unit_const(g),
            b: clamp_unit_const(b),
            a: clamp_unit_const(a),
        }
    }

    /// Constructs a color from 8-bit RGBA components (`QColor(r, g, b, a)`).
    pub fn from_rgba8(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self {
            r: f32::from(r) / 255.0,
            g: f32::from(g) / 255.0,
            b: f32::from(b) / 255.0,
            a: f32::from(a) / 255.0,
        }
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

const fn clamp_unit_const(v: f32) -> f32 {
    if v < 0.0 {
        0.0
    } else if v > 1.0 {
        1.0
    } else if v >= 0.0 {
        v
    } else {
        0.0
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

    /// Returns `true` when the rectangle has non-positive or non-finite dimensions (`QRectF::isEmpty`).
    pub fn is_empty(self) -> bool {
        !self.width.is_finite()
            || !self.height.is_finite()
            || self.width <= 0.0
            || self.height <= 0.0
    }

    /// Returns `true` when the rectangle is non-empty and square (`width == height`).
    pub fn is_square(self) -> bool {
        !self.is_empty() && (self.width - self.height).abs() <= f64::EPSILON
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

/// Unique scene-graph material type token mirroring `QSGMaterialType *`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct SgMaterialType {
    pub id: u64,
    pub name: &'static str,
}

/// Static unique material type returned by `RoundedCornerMask::materialType()`.
pub const ROUNDED_CORNER_MASK_MATERIAL_TYPE: SgMaterialType = SgMaterialType {
    id: 0x5243_4D4B,
    name: "RoundedCornerMaskMaterial",
};

/// Signals emitted by `RoundedCornerMask` and its `BackdropBlendItem` base class.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RoundedCornerMaskSignal {
    /// Emitted when `corner` changes (`void cornerChanged()`).
    CornerChanged,
    /// Emitted when `color` changes (`BackdropBlendItem::colorChanged()`).
    ColorChanged,
    /// Emitted when `supported` changes (`BackdropBlendItem::supportedChanged()`).
    SupportedChanged,
}

/// Material state synchronized for `RoundedCornerMask` in the Qt Scene Graph.
#[derive(Debug, Clone, PartialEq)]
pub struct RoundedCornerMaskMaterial {
    pub material_type: SgMaterialType,
    pub vertex_shader: &'static str,
    pub fragment_shader: &'static str,
    pub blending_enabled: bool,
    pub color: QtColor,
    pub uniforms: [f32; ROUNDED_CORNER_MASK_UNIFORM_COUNT],
}

/// Scene-graph geometry/material node produced by `RoundedCornerMask::update_paint_node`.
#[derive(Debug, Clone, PartialEq)]
pub struct RoundedCornerMaskPaintNode {
    pub geometry_rect: QtRectF,
    pub tex_rect: QtRectF,
    pub material: RoundedCornerMaskMaterial,
    pub geometry_dirty: bool,
    pub material_dirty: bool,
}

/// Pure-Rust port of `RoundedCornerMask`
/// (`modules/gui/qt/widgets/native/roundedcornermask.hpp`).
///
/// Inherits the backdrop-blending state and RHI scene-graph contract of
/// `BackdropBlendItem`, adding the `corner` property (`Qt::Corner`, defaulting
/// to `Qt::TopLeftCorner`) and binding `:/shaders/Arc.frag.qsb` with
/// `[flipX, flipY]` uniforms.
#[derive(Debug, Clone, PartialEq)]
pub struct RoundedCornerMask {
    corner: QtCorner,
    color: QtColor,
    supported: bool,
    dirty_geometry: bool,
    has_contents: bool,
    width: f64,
    height: f64,
    update_requested: bool,
    emitted_signals: Vec<RoundedCornerMaskSignal>,
}

impl Default for RoundedCornerMask {
    fn default() -> Self {
        Self::new()
    }
}

impl RoundedCornerMask {
    /// Constructs a new `RoundedCornerMask` with `corner = TopLeftCorner`,
    /// `color = Qt::transparent`, and `supported = false`.
    pub const fn new() -> Self {
        Self {
            corner: QtCorner::TopLeftCorner,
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

    /// Constructs a `RoundedCornerMask` initialized with a specific `corner`.
    pub const fn with_corner(corner: QtCorner) -> Self {
        let mut mask = Self::new();
        mask.corner = corner;
        mask
    }

    /// Returns the masked corner (`Qt::Corner corner() const`).
    pub const fn corner(&self) -> QtCorner {
        self.corner
    }

    /// Sets the masked corner (`void setCorner(Qt::Corner corner)`).
    ///
    /// Returns `true` if `corner` changed (emitting
    /// [`RoundedCornerMaskSignal::CornerChanged`] and scheduling `update()`).
    pub fn set_corner(&mut self, corner: QtCorner) -> bool {
        if self.corner == corner {
            return false;
        }
        self.corner = corner;
        self.emitted_signals
            .push(RoundedCornerMaskSignal::CornerChanged);
        self.update();
        true
    }

    /// Returns the mask fill color (`BackdropBlendItem::color`).
    pub const fn color(&self) -> QtColor {
        self.color
    }

    /// Sets the mask fill color (`BackdropBlendItem::setColor`).
    ///
    /// Returns `true` if `color` changed (emitting
    /// [`RoundedCornerMaskSignal::ColorChanged`] and scheduling `update()`).
    pub fn set_color(&mut self, color: QtColor) -> bool {
        if self.color == color {
            return false;
        }
        self.color = color;
        self.emitted_signals
            .push(RoundedCornerMaskSignal::ColorChanged);
        self.update();
        true
    }

    /// Returns whether the attached scene-graph backend is RHI-based
    /// (`BackdropBlendItem::supported`).
    pub const fn supported(&self) -> bool {
        self.supported
    }

    /// Updates `supported` from the attached window's renderer graphics API.
    ///
    /// Returns `true` if `supported` changed (emitting
    /// [`RoundedCornerMaskSignal::SupportedChanged`]).
    pub fn update_supported(&mut self, graphics_api: Option<GraphicsApi>) -> bool {
        let supported = graphics_api.is_some_and(GraphicsApi::is_api_rhi_based);
        if self.supported == supported {
            return false;
        }
        self.supported = supported;
        self.emitted_signals
            .push(RoundedCornerMaskSignal::SupportedChanged);
        true
    }

    /// Updates item width and height, marking geometry dirty on changes.
    pub fn set_size(&mut self, width: f64, height: f64) {
        if self.width != width || self.height != height {
            self.width = width;
            self.height = height;
            self.dirty_geometry = true;
            self.update();
        }
    }

    /// Returns the item's local bounding rectangle `(0, 0, width, height)`.
    pub const fn bounding_rect(&self) -> QtRectF {
        QtRectF::new(0.0, 0.0, self.width, self.height)
    }

    /// Validates that the item has finite, positive, square dimensions and
    /// returns the corner arc radius (`width == height`).
    pub fn validate_square_bounds(&self) -> VlcResult<f64> {
        let rect = self.bounding_rect();
        if rect.is_empty() {
            return Err(VlcError::InvalidArg(
                "RoundedCornerMask requires positive finite dimensions".to_string(),
            ));
        }
        if !rect.is_square() {
            return Err(VlcError::InvalidArg(format!(
                "RoundedCornerMask is expected to be square (got {}x{})",
                rect.width, rect.height
            )));
        }
        Ok(rect.width)
    }

    /// Returns whether geometry needs to be rebuilt on the next paint-node update.
    pub const fn is_geometry_dirty(&self) -> bool {
        self.dirty_geometry
    }

    /// Returns `QQuickItem::ItemHasContents` flag state.
    pub const fn has_contents(&self) -> bool {
        self.has_contents
    }

    /// Schedules a scene-graph update (`QQuickItem::update`).
    pub fn update(&mut self) {
        self.update_requested = true;
    }

    /// Returns whether an update has been scheduled since the last `update_paint_node`.
    pub const fn is_update_requested(&self) -> bool {
        self.update_requested
    }

    /// Drains recorded signals emitted since the previous call.
    pub fn take_signals(&mut self) -> Vec<RoundedCornerMaskSignal> {
        std::mem::take(&mut self.emitted_signals)
    }

    /// Returns the unique material type (`QSGMaterialType *materialType() const override`).
    pub const fn material_type(&self) -> SgMaterialType {
        ROUNDED_CORNER_MASK_MATERIAL_TYPE
    }

    /// Returns the fragment shader resource path (`QString fragmentShader() const override`).
    pub const fn fragment_shader(&self) -> &'static str {
        ROUNDED_CORNER_MASK_FRAGMENT_SHADER
    }

    /// Returns `[flipX, flipY]` shader uniforms (`QVector<float> uniforms() const override`):
    /// - `flipX = 1.0` if `corner` is `TopRightCorner` or `BottomRightCorner`, else `0.0`
    /// - `flipY = 1.0` if `corner` is `BottomLeftCorner` or `BottomRightCorner`, else `0.0`
    pub const fn uniforms(&self) -> [f32; ROUNDED_CORNER_MASK_UNIFORM_COUNT] {
        self.corner.flip_uniforms()
    }

    /// Convenience adapter returning `uniforms()` as a `Vec<f32>`.
    pub fn uniforms_vec(&self) -> Vec<f32> {
        self.uniforms().to_vec()
    }

    /// Synchronizes the scene-graph paint node (`BackdropBlendItem::updatePaintNode`).
    ///
    /// Returns `None` when `!self.supported` or `self.bounding_rect().is_empty()`.
    pub fn update_paint_node(
        &mut self,
        existing: Option<RoundedCornerMaskPaintNode>,
    ) -> Option<RoundedCornerMaskPaintNode> {
        self.update_requested = false;
        let rect = self.bounding_rect();
        let tex_rect = QtRectF::new(0.0, 0.0, 1.0, 1.0);

        if !self.supported || rect.is_empty() {
            return None;
        }

        let values = self.uniforms();
        let mut node = match existing {
            Some(mut node) => {
                node.geometry_dirty = false;
                node.material_dirty = false;
                node
            }
            None => RoundedCornerMaskPaintNode {
                geometry_rect: rect,
                tex_rect,
                material: RoundedCornerMaskMaterial {
                    material_type: self.material_type(),
                    vertex_shader: BACKDROP_BLEND_VERTEX_SHADER,
                    fragment_shader: self.fragment_shader(),
                    blending_enabled: true,
                    color: QtColor::TRANSPARENT,
                    uniforms: [0.0, 0.0],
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

/// Evaluates the arc mask coverage computed by `:/shaders/Arc.frag.qsb`
/// at normalized item coordinate `coord` in `[0.0, 1.0]^2`.
///
/// Matches `Arc.frag`:
/// - Mirrors `coord` according to `[flipX, flipY]` so the masked corner is at `(0, 0)`.
/// - Computes signed distance `dist = length(pos - (1, 1)) - 1` (`> 0` outside the arc).
/// - Anti-aliases using `aa = max(fwidth_dist, 1e-4)` and `clamp(dist / aa + 0.5, 0.0, 1.0)`.
pub fn evaluate_arc_coverage(coord: [f32; 2], corner: QtCorner, fwidth_dist: f32) -> f32 {
    let [flip_x, flip_y] = corner.flip_uniforms();
    let pos_x = coord[0] * (1.0 - flip_x) + (1.0 - coord[0]) * flip_x;
    let pos_y = coord[1] * (1.0 - flip_y) + (1.0 - coord[1]) * flip_y;

    let dist = (pos_x - 1.0).hypot(pos_y - 1.0) - 1.0;
    let aa = if fwidth_dist.is_finite() {
        fwidth_dist.max(ARC_MIN_AA_WIDTH)
    } else {
        ARC_MIN_AA_WIDTH
    };

    clamp_unit_const(dist / aa + 0.5)
}

/// Evaluates the fragment output `vec4(coverage * qt_Opacity)` of `Arc.frag`.
pub fn evaluate_arc_fragment(
    coord: [f32; 2],
    corner: QtCorner,
    fwidth_dist: f32,
    opacity: f32,
) -> [f32; 4] {
    let cov = evaluate_arc_coverage(coord, corner, fwidth_dist);
    let out = cov * clamp_unit_const(opacity);
    [out, out, out, out]
}

/// Applies the `BackdropBlendItem` blend equation `dst = color * coverage + dst * (1 - coverage)`
/// across all four RGBA channels.
pub fn blend_backdrop(dst: [f32; 4], color: QtColor, coverage: f32) -> [f32; 4] {
    let cov = clamp_unit_const(coverage);
    let inv = 1.0 - cov;
    let c = color.premultiplied_blend_constant();
    [
        c[0] * cov + dst[0] * inv,
        c[1] * cov + dst[1] * inv,
        c[2] * cov + dst[2] * inv,
        c[3] * cov + dst[3] * inv,
    ]
}

/// Packs the `std140` uniform buffer for `RoundedCornerMask`:
/// `mat4 qt_Matrix` (64 B) + `float qt_Opacity` (4 B) + `float flipX` (4 B) + `float flipY` (4 B).
pub fn pack_rounded_corner_std140_uniforms(
    matrix: &[f32; 16],
    opacity: f32,
    corner: QtCorner,
) -> VlcResult<[u8; STD140_CUSTOM_UNIFORM_OFFSET + 8]> {
    if !opacity.is_finite() {
        return Err(VlcError::InvalidArg(
            "qt_Opacity must be a finite float".to_string(),
        ));
    }

    let mut buf = [0u8; STD140_CUSTOM_UNIFORM_OFFSET + 8];
    let mut offset = 0;
    for &m in matrix {
        buf[offset..offset + 4].copy_from_slice(&m.to_ne_bytes());
        offset += 4;
    }
    buf[offset..offset + 4].copy_from_slice(&opacity.to_ne_bytes());
    offset += 4;

    for u in corner.flip_uniforms() {
        buf[offset..offset + 4].copy_from_slice(&u.to_ne_bytes());
        offset += 4;
    }

    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_corner_and_uniforms_mapping() {
        let mask = RoundedCornerMask::new();
        assert_eq!(mask.corner(), QtCorner::TopLeftCorner);
        assert_eq!(mask.fragment_shader(), ":/shaders/Arc.frag.qsb");
        assert_eq!(mask.material_type(), ROUNDED_CORNER_MASK_MATERIAL_TYPE);
        assert_eq!(mask.uniforms(), [0.0, 0.0]);

        assert_eq!(QtCorner::TopRightCorner.flip_uniforms(), [1.0, 0.0]);
        assert_eq!(QtCorner::BottomLeftCorner.flip_uniforms(), [0.0, 1.0]);
        assert_eq!(QtCorner::BottomRightCorner.flip_uniforms(), [1.0, 1.0]);

        assert_eq!(QtCorner::TopLeftCorner.arc_center_normalized(), [1.0, 1.0]);
        assert_eq!(QtCorner::BottomRightCorner.arc_center_normalized(), [0.0, 0.0]);
    }

    #[test]
    fn set_corner_emits_signal_and_schedules_update() {
        let mut mask = RoundedCornerMask::new();
        assert!(!mask.set_corner(QtCorner::TopLeftCorner));
        assert!(!mask.is_update_requested());
        assert!(mask.take_signals().is_empty());

        assert!(mask.set_corner(QtCorner::BottomRightCorner));
        assert_eq!(mask.corner(), QtCorner::BottomRightCorner);
        assert_eq!(mask.uniforms(), [1.0, 1.0]);
        assert!(mask.is_update_requested());
        assert_eq!(
            mask.take_signals(),
            vec![RoundedCornerMaskSignal::CornerChanged]
        );
    }

    #[test]
    fn paint_node_synchronization_and_square_validation() {
        let mut mask = RoundedCornerMask::with_corner(QtCorner::TopRightCorner);
        mask.set_size(16.0, 16.0);
        mask.set_color(QtColor::from_rgba8(18, 18, 18, 255));
        assert_eq!(mask.validate_square_bounds(), Ok(16.0));

        // Non-RHI graphics API produces no paint node.
        assert!(!mask.update_supported(Some(GraphicsApi::Software)));
        assert!(mask.update_paint_node(None).is_none());

        assert!(mask.update_supported(Some(GraphicsApi::Vulkan)));
        let node = mask.update_paint_node(None).expect("RHI node expected");
        assert!(node.geometry_dirty);
        assert!(node.material_dirty);
        assert_eq!(node.material.uniforms, [1.0, 0.0]);
        assert_eq!(node.material.fragment_shader, ROUNDED_CORNER_MASK_FRAGMENT_SHADER);

        // Changing corner updates uniforms and marks material dirty without re-dirtying geometry.
        mask.set_corner(QtCorner::BottomLeftCorner);
        let node = mask.update_paint_node(Some(node)).unwrap();
        assert!(!node.geometry_dirty);
        assert!(node.material_dirty);
        assert_eq!(node.material.uniforms, [0.0, 1.0]);

        // Non-square bounds are rejected by validate_square_bounds.
        mask.set_size(16.0, 24.0);
        assert!(mask.validate_square_bounds().is_err());
    }

    #[test]
    fn arc_coverage_and_std140_packing() {
        // Top-left corner: (0, 0) is outside the arc -> coverage 1.0;
        // (1, 1) is the arc center -> coverage 0.0; (0, 1) is on the arc -> 0.5.
        assert_eq!(
            evaluate_arc_coverage([0.0, 0.0], QtCorner::TopLeftCorner, 0.01),
            1.0
        );
        assert_eq!(
            evaluate_arc_coverage([1.0, 1.0], QtCorner::TopLeftCorner, 0.01),
            0.0
        );
        assert!(
            (evaluate_arc_coverage([0.0, 1.0], QtCorner::TopLeftCorner, 0.01) - 0.5).abs()
                < 1e-6
        );

        // Bottom-right corner flips both axes: (1, 1) is outside -> 1.0, (0, 0) is center -> 0.0.
        assert_eq!(
            evaluate_arc_coverage([1.0, 1.0], QtCorner::BottomRightCorner, 0.01),
            1.0
        );
        assert_eq!(
            evaluate_arc_coverage([0.0, 0.0], QtCorner::BottomRightCorner, 0.01),
            0.0
        );

        let bg = [0.2, 0.4, 0.6, 0.8];
        let mask_color = QtColor::from_rgba_f32(0.0, 0.0, 0.0, 1.0);
        assert_eq!(blend_backdrop(bg, mask_color, 1.0), [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(blend_backdrop(bg, mask_color, 0.0), bg);

        let identity = [
            1.0, 0.0, 0.0, 0.0,
            0.0, 1.0, 0.0, 0.0,
            0.0, 0.0, 1.0, 0.0,
            0.0, 0.0, 0.0, 1.0,
        ];
        let packed =
            pack_rounded_corner_std140_uniforms(&identity, 0.5, QtCorner::BottomLeftCorner)
                .unwrap();
        assert_eq!(&packed[64..68], &0.5_f32.to_ne_bytes());
        assert_eq!(&packed[68..72], &0.0_f32.to_ne_bytes());
        assert_eq!(&packed[72..76], &1.0_f32.to_ne_bytes());
        assert!(pack_rounded_corner_std140_uniforms(&identity, f32::NAN, QtCorner::TopLeftCorner).is_err());
    }
}
