//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/widgets/native/fadingedgemask.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/widgets/native/fadingedgemask.hpp`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with MediaStrike `vlc-rust` LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! `FadingEdgeMask` fades whatever is rendered beneath it into `color`, from the
//! configured `edge` (where `color` fully replaces the underlying content, coverage = `1.0`)
//! to the opposite edge (where the underlying content is left untouched, coverage = `0.0`),
//! following the `BackdropBlendItem` blending contract:
//!
//! `dst = color * coverage + dst * (1.0 - coverage)` across all RGBA channels.

use std::fmt;

use crate::prelude::*;

/// Resource path of the compiled Qt RHI fragment shader used by `FadingEdgeMask`.
pub const FADING_EDGE_MASK_FRAGMENT_SHADER: &str = ":/shaders/FadingEdgeMask.frag.qsb";

/// Unique material type identifier for `FadingEdgeMask` (`QSGMaterialType`).
pub const FADING_EDGE_MASK_MATERIAL_TYPE: MaterialType = MaterialType::new("FadingEdgeMask");

/// Qt edge enum mirroring `Qt::Edge` (`qnamespace.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum QtEdge {
    #[default]
    TopEdge = 0x0001,
    BottomEdge = 0x0002,
    LeftEdge = 0x0004,
    RightEdge = 0x0008,
}

impl QtEdge {
    /// Returns the raw `Qt::Edge` bitflag value.
    pub const fn as_qt_flag(self) -> u32 {
        self as u32
    }

    /// Parses a raw `Qt::Edge` bitflag value.
    pub fn from_qt_flag(flag: u32) -> VlcResult<Self> {
        match flag {
            0x0001 => Ok(Self::TopEdge),
            0x0002 => Ok(Self::BottomEdge),
            0x0004 => Ok(Self::LeftEdge),
            0x0008 => Ok(Self::RightEdge),
            other => Err(VlcError::InvalidArg(format!(
                "invalid Qt::Edge flag: 0x{other:04x}"
            ))),
        }
    }

    /// Returns `true` when the fade gradient runs vertically (`TopEdge` or `BottomEdge`).
    pub const fn is_vertical(self) -> bool {
        matches!(self, Self::TopEdge | Self::BottomEdge)
    }

    /// Returns `true` when the fade gradient runs horizontally (`LeftEdge` or `RightEdge`).
    pub const fn is_horizontal(self) -> bool {
        !self.is_vertical()
    }

    /// Returns `true` when the gradient origin is at the far end of the axis
    /// (`BottomEdge` or `RightEdge`).
    pub const fn is_flipped(self) -> bool {
        matches!(self, Self::BottomEdge | Self::RightEdge)
    }

    /// Returns the opposite edge across the item.
    pub const fn opposite(self) -> Self {
        match self {
            Self::TopEdge => Self::BottomEdge,
            Self::BottomEdge => Self::TopEdge,
            Self::LeftEdge => Self::RightEdge,
            Self::RightEdge => Self::LeftEdge,
        }
    }
}

impl TryFrom<u32> for QtEdge {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        Self::from_qt_flag(value)
    }
}

impl TryFrom<&VlcValue> for QtEdge {
    type Error = VlcError;

    fn try_from(value: &VlcValue) -> VlcResult<Self> {
        match value {
            VlcValue::Int(v) if *v >= 0 => Self::from_qt_flag(*v as u32),
            VlcValue::String(s) => match s.trim().to_ascii_lowercase().as_str() {
                "top" | "topedge" | "qt::topedge" => Ok(Self::TopEdge),
                "bottom" | "bottomedge" | "qt::bottomedge" => Ok(Self::BottomEdge),
                "left" | "leftedge" | "qt::leftedge" => Ok(Self::LeftEdge),
                "right" | "rightedge" | "qt::rightedge" => Ok(Self::RightEdge),
                _ => Err(VlcError::InvalidArg(format!(
                    "unknown Qt::Edge string: {s}"
                ))),
            },
            _ => Err(VlcError::BadVar),
        }
    }
}

impl fmt::Display for QtEdge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::TopEdge => "TopEdge",
            Self::BottomEdge => "BottomEdge",
            Self::LeftEdge => "LeftEdge",
            Self::RightEdge => "RightEdge",
        };
        f.write_str(name)
    }
}

/// Normalized RGBA color matching Qt's `QColor` blend constant (`[0.0, 1.0]` per channel).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct RgbaColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl RgbaColor {
    /// `Qt::transparent` (`rgba(0, 0, 0, 0)`).
    pub const TRANSPARENT: Self = Self {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    };

    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub fn from_rgba8(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self {
            r: f32::from(r) / 255.0,
            g: f32::from(g) / 255.0,
            b: f32::from(b) / 255.0,
            a: f32::from(a) / 255.0,
        }
    }

    pub const fn to_array(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }
}

/// Pure-Rust representation of `QSGMaterialType *`, uniquely identifying a fragment shader.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct MaterialType {
    pub name: &'static str,
}

impl MaterialType {
    pub const fn new(name: &'static str) -> Self {
        Self { name }
    }
}

/// Virtual material interface inherited from `BackdropBlendItem`.
pub trait BackdropBlendMaterial {
    /// Unique material type identifier per fragment shader (`materialType()`).
    fn material_type(&self) -> MaterialType;

    /// Resource path to the `.frag.qsb` shader (`fragmentShader()`).
    fn fragment_shader(&self) -> &'static str;

    /// Uniform block values following `qt_Opacity` in declaration order (`uniforms()`).
    fn uniforms(&self) -> Vec<f32>;
}

/// State inherited from `BackdropBlendItem` (`backdropblenditem.hpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct BackdropBlendState {
    color: RgbaColor,
    supported: bool,
    dirty_geometry: bool,
    update_count: u64,
    color_changed_count: u64,
    supported_changed_count: u64,
}

impl Default for BackdropBlendState {
    fn default() -> Self {
        Self::new()
    }
}

impl BackdropBlendState {
    pub const fn new() -> Self {
        Self {
            color: RgbaColor::TRANSPARENT,
            supported: false,
            dirty_geometry: true,
            update_count: 0,
            color_changed_count: 0,
            supported_changed_count: 0,
        }
    }

    pub const fn color(&self) -> RgbaColor {
        self.color
    }

    /// Updates `color`, emitting `colorChanged` and scheduling an item `update()` if modified.
    pub fn set_color(&mut self, color: RgbaColor) -> bool {
        if self.color == color {
            return false;
        }
        self.color = color;
        self.color_changed_count += 1;
        self.update();
        true
    }

    pub const fn supported(&self) -> bool {
        self.supported
    }

    /// Updates RHI scene-graph `supported` state, emitting `supportedChanged` if modified.
    pub fn set_supported(&mut self, supported: bool) -> bool {
        if self.supported == supported {
            return false;
        }
        self.supported = supported;
        self.supported_changed_count += 1;
        self.update();
        true
    }

    pub const fn dirty_geometry(&self) -> bool {
        self.dirty_geometry
    }

    pub fn mark_dirty_geometry(&mut self) {
        self.dirty_geometry = true;
    }

    pub fn clear_dirty_geometry(&mut self) {
        self.dirty_geometry = false;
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

    pub const fn supported_changed_count(&self) -> u64 {
        self.supported_changed_count
    }
}

/// Fading edge backdrop-blend mask (`class FadingEdgeMask : public BackdropBlendItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct FadingEdgeMask {
    base: BackdropBlendState,
    edge: QtEdge,
    edge_changed_count: u64,
}

impl Default for FadingEdgeMask {
    fn default() -> Self {
        Self::new()
    }
}

impl FadingEdgeMask {
    /// Creates a `FadingEdgeMask` with default `QtEdge::TopEdge` and `RgbaColor::TRANSPARENT`.
    pub const fn new() -> Self {
        Self {
            base: BackdropBlendState::new(),
            edge: QtEdge::TopEdge,
            edge_changed_count: 0,
        }
    }

    /// Creates a `FadingEdgeMask` configured for the specified `edge`.
    pub const fn with_edge(edge: QtEdge) -> Self {
        Self {
            base: BackdropBlendState::new(),
            edge,
            edge_changed_count: 0,
        }
    }

    /// Creates a `FadingEdgeMask` with explicit `color` and `edge`.
    pub fn with_color_and_edge(color: RgbaColor, edge: QtEdge) -> Self {
        let mut mask = Self::with_edge(edge);
        mask.base.color = color;
        mask
    }

    /// Returns the edge from which content fades into `color` (`edge()`).
    pub const fn edge(&self) -> QtEdge {
        self.edge
    }

    /// Sets the fading edge (`setEdge`). Emits `edgeChanged` and schedules `update()` on change.
    /// Returns `true` if `edge` changed, `false` if it was already equal.
    pub fn set_edge(&mut self, edge: QtEdge) -> bool {
        if self.edge == edge {
            return false;
        }
        self.edge = edge;
        self.edge_changed_count += 1;
        self.base.update();
        true
    }

    /// Number of `edgeChanged()` signal emissions observed on this instance.
    pub const fn edge_changed_count(&self) -> u64 {
        self.edge_changed_count
    }

    /// Returns the target blend color inherited from `BackdropBlendItem::color()`.
    pub const fn color(&self) -> RgbaColor {
        self.base.color()
    }

    /// Sets the target blend color (`BackdropBlendItem::setColor()`).
    pub fn set_color(&mut self, color: RgbaColor) -> bool {
        self.base.set_color(color)
    }

    /// Returns whether an RHI scene-graph adaptation is active (`BackdropBlendItem::supported()`).
    pub const fn supported(&self) -> bool {
        self.base.supported()
    }

    /// Sets whether the RHI scene-graph adaptation is active.
    pub fn set_supported(&mut self, supported: bool) -> bool {
        self.base.set_supported(supported)
    }

    /// Borrows the underlying `BackdropBlendState`.
    pub const fn base(&self) -> &BackdropBlendState {
        &self.base
    }

    /// Mutably borrows the underlying `BackdropBlendState`.
    pub fn base_mut(&mut self) -> &mut BackdropBlendState {
        &mut self.base
    }

    /// Unique material type for `FadingEdgeMask` (`materialType()`).
    pub const fn material_type(&self) -> MaterialType {
        FADING_EDGE_MASK_MATERIAL_TYPE
    }

    /// Fragment shader path for `FadingEdgeMask` (`fragmentShader()`).
    pub const fn fragment_shader(&self) -> &'static str {
        FADING_EDGE_MASK_FRAGMENT_SHADER
    }

    /// Fixed-size uniform pair `[vertical, flip]` matching `FadingEdgeMask::uniforms()`.
    pub const fn uniform_pair(&self) -> [f32; 2] {
        let vertical = if self.edge.is_vertical() { 1.0 } else { 0.0 };
        let flip = if self.edge.is_flipped() { 1.0 } else { 0.0 };
        [vertical, flip]
    }

    /// Uniform vector `[vertical, flip]` following `qt_Opacity` (`uniforms()`).
    pub fn uniforms(&self) -> Vec<f32> {
        self.uniform_pair().to_vec()
    }

    /// Computes normalized shader coverage in `[0.0, 1.0]` at normalized item coordinates
    /// `(u, v)` in `[0.0, 1.0]`, where `(0.0, 0.0)` is top-left and `(1.0, 1.0)` is bottom-right.
    pub fn coverage_at(&self, u: f32, v: f32) -> f32 {
        let axis = if self.edge.is_vertical() { v } else { u }.clamp(0.0, 1.0);
        if self.edge.is_flipped() {
            axis
        } else {
            1.0 - axis
        }
    }

    /// Evaluates `dst = color * coverage + dst * (1.0 - coverage)` at normalized `(u, v)`
    /// scaled by `qt_opacity` in `[0.0, 1.0]`.
    pub fn blend_rgba(&self, dst: RgbaColor, u: f32, v: f32, qt_opacity: f32) -> RgbaColor {
        let coverage = (self.coverage_at(u, v) * qt_opacity.clamp(0.0, 1.0)).clamp(0.0, 1.0);
        let inv = 1.0 - coverage;
        RgbaColor {
            r: self.base.color.r * coverage + dst.r * inv,
            g: self.base.color.g * coverage + dst.g * inv,
            b: self.base.color.b * coverage + dst.b * inv,
            a: self.base.color.a * coverage + dst.a * inv,
        }
    }
}

impl BackdropBlendMaterial for FadingEdgeMask {
    fn material_type(&self) -> MaterialType {
        FadingEdgeMask::material_type(self)
    }

    fn fragment_shader(&self) -> &'static str {
        FadingEdgeMask::fragment_shader(self)
    }

    fn uniforms(&self) -> Vec<f32> {
        FadingEdgeMask::uniforms(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_state_and_shader_metadata() {
        let mask = FadingEdgeMask::default();
        assert_eq!(mask.edge(), QtEdge::TopEdge);
        assert_eq!(mask.color(), RgbaColor::TRANSPARENT);
        assert!(!mask.supported());
        assert_eq!(mask.edge_changed_count(), 0);
        assert_eq!(mask.base().update_count(), 0);
        assert_eq!(mask.material_type(), FADING_EDGE_MASK_MATERIAL_TYPE);
        assert_eq!(mask.fragment_shader(), ":/shaders/FadingEdgeMask.frag.qsb");
        assert_eq!(mask.uniforms(), vec![1.0, 0.0]);
    }

    #[test]
    fn set_edge_emits_only_on_change_and_sets_uniforms() {
        let mut mask = FadingEdgeMask::new();

        // Setting the same edge is a no-op.
        assert!(!mask.set_edge(QtEdge::TopEdge));
        assert_eq!(mask.edge_changed_count(), 0);
        assert_eq!(mask.base().update_count(), 0);

        let cases = [
            (QtEdge::BottomEdge, [1.0, 1.0]),
            (QtEdge::LeftEdge, [0.0, 0.0]),
            (QtEdge::RightEdge, [0.0, 1.0]),
            (QtEdge::TopEdge, [1.0, 0.0]),
        ];

        for (idx, (edge, expected_uniforms)) in cases.into_iter().enumerate() {
            assert!(mask.set_edge(edge));
            assert_eq!(mask.edge(), edge);
            assert_eq!(mask.edge_changed_count(), (idx + 1) as u64);
            assert_eq!(mask.base().update_count(), (idx + 1) as u64);
            assert_eq!(mask.uniform_pair(), expected_uniforms);
            assert_eq!(
                <FadingEdgeMask as BackdropBlendMaterial>::uniforms(&mask),
                expected_uniforms.to_vec()
            );
        }
    }

    #[test]
    fn qt_edge_conversions_and_validation() {
        assert_eq!(QtEdge::try_from(0x0001), Ok(QtEdge::TopEdge));
        assert_eq!(QtEdge::try_from(0x0002), Ok(QtEdge::BottomEdge));
        assert_eq!(QtEdge::try_from(0x0004), Ok(QtEdge::LeftEdge));
        assert_eq!(QtEdge::try_from(0x0008), Ok(QtEdge::RightEdge));
        assert!(matches!(QtEdge::try_from(0x0010), Err(VlcError::InvalidArg(_))));

        assert_eq!(
            QtEdge::try_from(&VlcValue::String("LeftEdge".into())),
            Ok(QtEdge::LeftEdge)
        );
        assert_eq!(
            QtEdge::try_from(&VlcValue::Int(0x0008)),
            Ok(QtEdge::RightEdge)
        );
        assert_eq!(
            QtEdge::try_from(&VlcValue::Bool(true)),
            Err(VlcError::BadVar)
        );
        assert_eq!(QtEdge::TopEdge.opposite(), QtEdge::BottomEdge);
        assert_eq!(QtEdge::LeftEdge.opposite(), QtEdge::RightEdge);
    }

    #[test]
    fn coverage_and_translucent_backdrop_blend() {
        let target = RgbaColor::new(0.2, 0.4, 0.6, 0.5);
        let underlying = RgbaColor::new(0.8, 0.2, 0.0, 1.0);

        let top_mask = FadingEdgeMask::with_color_and_edge(target, QtEdge::TopEdge);
        assert!((top_mask.coverage_at(0.5, 0.0) - 1.0).abs() < 1e-6);
        assert!((top_mask.coverage_at(0.5, 1.0) - 0.0).abs() < 1e-6);
        assert_eq!(top_mask.blend_rgba(underlying, 0.5, 0.0, 1.0), target);
        assert_eq!(top_mask.blend_rgba(underlying, 0.5, 1.0, 1.0), underlying);

        let right_mask = FadingEdgeMask::with_color_and_edge(target, QtEdge::RightEdge);
        assert!((right_mask.coverage_at(1.0, 0.5) - 1.0).abs() < 1e-6);
        assert!((right_mask.coverage_at(0.0, 0.5) - 0.0).abs() < 1e-6);
        let mid = right_mask.blend_rgba(underlying, 0.5, 0.5, 1.0);
        assert!((mid.r - 0.5).abs() < 1e-6);
        assert!((mid.g - 0.3).abs() < 1e-6);
        assert!((mid.b - 0.3).abs() < 1e-6);
        assert!((mid.a - 0.75).abs() < 1e-6);
    }
}
