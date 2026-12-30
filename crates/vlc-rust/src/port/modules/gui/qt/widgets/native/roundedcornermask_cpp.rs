//! Pure-Rust port of `videolan/vlc`:
//! `modules/gui/qt/widgets/native/roundedcornermask.cpp`
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//!
//! Provenance: Upstream VLC source (`modules/gui/qt/widgets/native/roundedcornermask.cpp`)
//! is licensed under the GNU General Public License, version 2 or (at your option)
//! any later version (`GPL-2.0-or-later`).
//!
//! `RoundedCornerMask` provides the material type identity, fragment shader
//! resource path, corner state transitions, and shader uniform vector (`right`,
//! `bottom`) for masking the outside of a rounded corner arc via backdrop
//! blending.

use crate::prelude::*;

/// Qt shader resource path returned by `RoundedCornerMask::fragmentShader()`.
pub const FRAGMENT_SHADER_PATH: &str = ":/shaders/Arc.frag.qsb";

/// Corner of a rectangle, matching `Qt::Corner`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum QtCorner {
    /// Top-left corner (`Qt::TopLeftCorner = 0x00000`).
    #[default]
    TopLeftCorner = 0,
    /// Top-right corner (`Qt::TopRightCorner = 0x00001`).
    TopRightCorner = 1,
    /// Bottom-left corner (`Qt::BottomLeftCorner = 0x00002`).
    BottomLeftCorner = 2,
    /// Bottom-right corner (`Qt::BottomRightCorner = 0x00003`).
    BottomRightCorner = 3,
}

impl QtCorner {
    /// Returns `true` when the corner lies on the right edge (`TopRightCorner` or `BottomRightCorner`).
    pub const fn is_right(self) -> bool {
        matches!(self, Self::TopRightCorner | Self::BottomRightCorner)
    }

    /// Returns `true` when the corner lies on the bottom edge (`BottomLeftCorner` or `BottomRightCorner`).
    pub const fn is_bottom(self) -> bool {
        matches!(self, Self::BottomLeftCorner | Self::BottomRightCorner)
    }

    /// Returns the `[right, bottom]` shader uniform pair (`1.0` or `0.0`) for this corner.
    pub const fn uniforms(self) -> [f32; 2] {
        [
            if self.is_right() { 1.0 } else { 0.0 },
            if self.is_bottom() { 1.0 } else { 0.0 },
        ]
    }
}

impl TryFrom<u32> for QtCorner {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::TopLeftCorner),
            1 => Ok(Self::TopRightCorner),
            2 => Ok(Self::BottomLeftCorner),
            3 => Ok(Self::BottomRightCorner),
            other => Err(VlcError::InvalidArg(format!(
                "invalid Qt::Corner value: {other}"
            ))),
        }
    }
}

/// Unique material type marker analogous to `QSGMaterialType`.
///
/// Upstream `RoundedCornerMask::materialType()` returns the address of a
/// function-local `static QSGMaterialType` so all instances share one
/// persistent material type identity.
#[derive(Debug, Eq, PartialEq)]
pub struct MaterialTypeToken {
    name: &'static str,
}

impl MaterialTypeToken {
    /// Returns the static type name of this material marker.
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// Returns a unique, stable integer identity derived from the static token address.
    pub fn identity(&self) -> usize {
        self as *const Self as usize
    }
}

static ROUNDED_CORNER_MASK_MATERIAL_TYPE: MaterialTypeToken = MaterialTypeToken {
    name: "RoundedCornerMask",
};

/// Pure-Rust representation of `RoundedCornerMask` (`BackdropBlendItem` subclass).
///
/// Replaces the area outside of a rounded corner arc with the item's backdrop
/// color using the `Arc.frag.qsb` shader, parameterized by `[right, bottom]`
/// corner uniforms.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct RoundedCornerMask {
    corner: QtCorner,
    dirty: bool,
    corner_changed_emissions: u64,
}

impl RoundedCornerMask {
    /// Creates a new `RoundedCornerMask` defaulting to `QtCorner::TopLeftCorner`.
    pub const fn new() -> Self {
        Self {
            corner: QtCorner::TopLeftCorner,
            dirty: false,
            corner_changed_emissions: 0,
        }
    }

    /// Creates a new `RoundedCornerMask` initialized to `corner`.
    pub const fn with_corner(corner: QtCorner) -> Self {
        Self {
            corner,
            dirty: false,
            corner_changed_emissions: 0,
        }
    }

    /// Returns the current masked corner (`corner()`).
    pub const fn corner(&self) -> QtCorner {
        self.corner
    }

    /// Sets the masked corner (`setCorner(Qt::Corner)`).
    ///
    /// Returns `false` with no side effects if `self.corner == corner`.
    /// When changed, updates `corner`, records a `cornerChanged()` emission,
    /// marks the item dirty (`update()`), and returns `true`.
    pub fn set_corner(&mut self, corner: QtCorner) -> bool {
        if self.corner == corner {
            return false;
        }
        self.corner = corner;
        self.corner_changed_emissions = self.corner_changed_emissions.saturating_add(1);
        self.dirty = true;
        true
    }

    /// Returns `true` if `update()` has been scheduled and not yet consumed.
    pub const fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Clears the pending `update()` dirty flag after rendering/synchronization.
    pub fn clear_dirty(&mut self) {
        self.dirty = false;
    }

    /// Returns the number of `cornerChanged()` signal emissions recorded.
    pub const fn corner_changed_emissions(&self) -> u64 {
        self.corner_changed_emissions
    }

    /// Returns the singleton `QSGMaterialType` equivalent for `RoundedCornerMask`.
    pub fn material_type(&self) -> &'static MaterialTypeToken {
        &ROUNDED_CORNER_MASK_MATERIAL_TYPE
    }

    /// Returns the fragment shader resource path (`":/shaders/Arc.frag.qsb"`).
    pub const fn fragment_shader(&self) -> &'static str {
        FRAGMENT_SHADER_PATH
    }

    /// Returns the `{ right, bottom }` shader uniforms (`[f32; 2]`).
    pub const fn uniforms(&self) -> [f32; 2] {
        self.corner.uniforms()
    }

    /// Returns the `{ right, bottom }` shader uniforms as a `Vec<f32>`,
    /// matching `QVector<float> RoundedCornerMask::uniforms() const`.
    pub fn uniforms_vec(&self) -> Vec<f32> {
        self.corner.uniforms().to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_static_material_metadata() {
        let a = RoundedCornerMask::new();
        let b = RoundedCornerMask::with_corner(QtCorner::BottomRightCorner);

        assert_eq!(a.corner(), QtCorner::TopLeftCorner);
        assert!(!a.is_dirty());
        assert_eq!(a.corner_changed_emissions(), 0);
        assert_eq!(a.fragment_shader(), ":/shaders/Arc.frag.qsb");
        assert_eq!(a.material_type().name(), "RoundedCornerMask");
        assert!(std::ptr::eq(a.material_type(), b.material_type()));
        assert_eq!(a.material_type().identity(), b.material_type().identity());
    }

    #[test]
    fn set_corner_skips_noop_and_emits_on_change() {
        let mut mask = RoundedCornerMask::new();

        // Setting the already-active TopLeftCorner must be a no-op.
        assert!(!mask.set_corner(QtCorner::TopLeftCorner));
        assert!(!mask.is_dirty());
        assert_eq!(mask.corner_changed_emissions(), 0);

        // Changing to BottomRightCorner must update, emit, and mark dirty.
        assert!(mask.set_corner(QtCorner::BottomRightCorner));
        assert_eq!(mask.corner(), QtCorner::BottomRightCorner);
        assert!(mask.is_dirty());
        assert_eq!(mask.corner_changed_emissions(), 1);

        // Clearing dirty and setting the same corner again must be a no-op.
        mask.clear_dirty();
        assert!(!mask.is_dirty());
        assert!(!mask.set_corner(QtCorner::BottomRightCorner));
        assert!(!mask.is_dirty());
        assert_eq!(mask.corner_changed_emissions(), 1);
    }

    #[test]
    fn uniforms_match_all_four_corners() {
        let mut mask = RoundedCornerMask::new();

        assert_eq!(mask.uniforms(), [0.0, 0.0]);
        assert_eq!(mask.uniforms_vec(), vec![0.0_f32, 0.0_f32]);

        mask.set_corner(QtCorner::TopRightCorner);
        assert_eq!(mask.uniforms(), [1.0, 0.0]);
        assert_eq!(mask.uniforms_vec(), vec![1.0_f32, 0.0_f32]);

        mask.set_corner(QtCorner::BottomLeftCorner);
        assert_eq!(mask.uniforms(), [0.0, 1.0]);
        assert_eq!(mask.uniforms_vec(), vec![0.0_f32, 1.0_f32]);

        mask.set_corner(QtCorner::BottomRightCorner);
        assert_eq!(mask.uniforms(), [1.0, 1.0]);
        assert_eq!(mask.uniforms_vec(), vec![1.0_f32, 1.0_f32]);
    }

    #[test]
    fn corner_try_from_u32_handles_valid_and_invalid_values() {
        assert_eq!(QtCorner::try_from(0), Ok(QtCorner::TopLeftCorner));
        assert_eq!(QtCorner::try_from(1), Ok(QtCorner::TopRightCorner));
        assert_eq!(QtCorner::try_from(2), Ok(QtCorner::BottomLeftCorner));
        assert_eq!(QtCorner::try_from(3), Ok(QtCorner::BottomRightCorner));
        assert!(matches!(QtCorner::try_from(4), Err(VlcError::InvalidArg(_))));
    }
}
