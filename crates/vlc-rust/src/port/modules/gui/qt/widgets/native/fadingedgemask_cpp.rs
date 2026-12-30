//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/widgets/native/fadingedgemask.cpp`.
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
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU General Public License for more details.
//!
//! You should have received a copy of the GNU General Public License
//! along with this program; if not, write to the Free Software
//! Foundation, Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

#![allow(unused_imports)]
use crate::prelude::*;

/// Resource path to the compiled Qt fragment shader (`FadingEdgeMask::fragmentShader()`).
pub const FADING_EDGE_MASK_FRAGMENT_SHADER: &str = ":/shaders/FadingEdgeMask.frag.qsb";

/// Edge orientation matching `Qt::Edge` flags from Qt.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum QtEdge {
    #[default]
    TopEdge = 0x00001,
    LeftEdge = 0x00002,
    RightEdge = 0x00004,
    BottomEdge = 0x00008,
}

impl QtEdge {
    /// Returns the underlying Qt edge bitmask value.
    pub const fn as_u32(self) -> u32 {
        self as u32
    }

    /// Returns `true` if the fade runs vertically (`TopEdge` or `BottomEdge`).
    pub const fn is_vertical(self) -> bool {
        matches!(self, Self::TopEdge | Self::BottomEdge)
    }

    /// Returns `true` if the fade gradient direction is flipped (`BottomEdge` or `RightEdge`).
    pub const fn is_flipped(self) -> bool {
        matches!(self, Self::BottomEdge | Self::RightEdge)
    }
}

impl TryFrom<u32> for QtEdge {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0x00001 => Ok(Self::TopEdge),
            0x00002 => Ok(Self::LeftEdge),
            0x00004 => Ok(Self::RightEdge),
            0x00008 => Ok(Self::BottomEdge),
            other => Err(VlcError::InvalidArg(format!(
                "invalid Qt::Edge value: 0x{other:x}"
            ))),
        }
    }
}

/// Unique scene-graph material type token (`QSGMaterialType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct QsgMaterialType {
    pub name: &'static str,
}

static FADING_EDGE_MASK_MATERIAL_TYPE: QsgMaterialType = QsgMaterialType {
    name: "FadingEdgeMask",
};

/// Fades content rendered beneath this item into a backdrop color from the
/// configured edge to the opposite edge (`FadingEdgeMask` in `fadingedgemask.cpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FadingEdgeMask {
    edge: QtEdge,
    edge_changed_count: u64,
    update_count: u64,
    update_pending: bool,
}

impl Default for FadingEdgeMask {
    fn default() -> Self {
        Self::new()
    }
}

impl FadingEdgeMask {
    /// Creates a `FadingEdgeMask` with the upstream default edge (`Qt::TopEdge`).
    pub const fn new() -> Self {
        Self {
            edge: QtEdge::TopEdge,
            edge_changed_count: 0,
            update_count: 0,
            update_pending: false,
        }
    }

    /// Creates a `FadingEdgeMask` initialized to `edge`.
    pub const fn with_edge(edge: QtEdge) -> Self {
        Self {
            edge,
            edge_changed_count: 0,
            update_count: 0,
            update_pending: false,
        }
    }

    /// Returns the active fading edge (`FadingEdgeMask::edge()`).
    pub const fn edge(&self) -> QtEdge {
        self.edge
    }

    /// Updates the fading edge (`FadingEdgeMask::setEdge(Qt::Edge)`).
    ///
    /// No-ops if `edge` matches the current value; otherwise records an
    /// `edgeChanged` signal emission and schedules an item update, returning `true`.
    pub fn set_edge(&mut self, edge: QtEdge) -> bool {
        if self.edge as u32 == edge as u32 {
            return false;
        }
        self.edge = edge;
        self.edge_changed_count = self.edge_changed_count.saturating_add(1);
        self.update_count = self.update_count.saturating_add(1);
        self.update_pending = true;
        true
    }

    /// Returns the unique static material type token (`FadingEdgeMask::materialType()`).
    pub fn material_type(&self) -> &'static QsgMaterialType {
        &FADING_EDGE_MASK_MATERIAL_TYPE
    }

    /// Returns the fragment shader resource path (`FadingEdgeMask::fragmentShader()`).
    pub const fn fragment_shader(&self) -> &'static str {
        FADING_EDGE_MASK_FRAGMENT_SHADER
    }

    /// Computes the shader uniform array `[vertical, flip]` (`FadingEdgeMask::uniforms()`).
    pub const fn uniforms_array(&self) -> [f32; 2] {
        let vertical = self.edge.is_vertical();
        let flip = self.edge.is_flipped();
        [if vertical { 1.0 } else { 0.0 }, if flip { 1.0 } else { 0.0 }]
    }

    /// Computes the shader uniform vector (`FadingEdgeMask::uniforms()`).
    pub fn uniforms(&self) -> Vec<f32> {
        self.uniforms_array().to_vec()
    }

    /// Returns the number of times `edgeChanged()` would have been emitted.
    pub const fn edge_changed_count(&self) -> u64 {
        self.edge_changed_count
    }

    /// Returns the number of times `update()` was scheduled by `set_edge`.
    pub const fn update_count(&self) -> u64 {
        self.update_count
    }

    /// Returns whether an update is currently pending, clearing the pending flag.
    pub fn take_update_pending(&mut self) -> bool {
        let pending = self.update_pending;
        self.update_pending = false;
        pending
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_state_and_shader_metadata() {
        let mask_a = FadingEdgeMask::new();
        let mask_b = FadingEdgeMask::default();

        assert_eq!(mask_a.edge(), QtEdge::TopEdge);
        assert_eq!(mask_a.fragment_shader(), ":/shaders/FadingEdgeMask.frag.qsb");
        assert!(std::ptr::eq(mask_a.material_type(), mask_b.material_type()));
        assert_eq!(mask_a.material_type().name, "FadingEdgeMask");
        assert_eq!(mask_a.edge_changed_count(), 0);
        assert_eq!(mask_a.update_count(), 0);
    }

    #[test]
    fn uniforms_match_all_qt_edges() {
        assert_eq!(FadingEdgeMask::with_edge(QtEdge::TopEdge).uniforms(), vec![1.0, 0.0]);
        assert_eq!(FadingEdgeMask::with_edge(QtEdge::BottomEdge).uniforms(), vec![1.0, 1.0]);
        assert_eq!(FadingEdgeMask::with_edge(QtEdge::LeftEdge).uniforms(), vec![0.0, 0.0]);
        assert_eq!(FadingEdgeMask::with_edge(QtEdge::RightEdge).uniforms(), vec![0.0, 1.0]);
    }

    #[test]
    fn set_edge_emits_and_updates_only_on_change() {
        let mut mask = FadingEdgeMask::new();

        assert!(!mask.set_edge(QtEdge::TopEdge));
        assert_eq!(mask.edge_changed_count(), 0);
        assert_eq!(mask.update_count(), 0);
        assert!(!mask.take_update_pending());

        assert!(mask.set_edge(QtEdge::RightEdge));
        assert_eq!(mask.edge(), QtEdge::RightEdge);
        assert_eq!(mask.edge_changed_count(), 1);
        assert_eq!(mask.update_count(), 1);
        assert!(mask.take_update_pending());
        assert!(!mask.take_update_pending());

        assert!(!mask.set_edge(QtEdge::RightEdge));
        assert_eq!(mask.edge_changed_count(), 1);
        assert_eq!(mask.update_count(), 1);
    }

    #[test]
    fn qt_edge_try_from_u32_valid_and_invalid() {
        assert_eq!(QtEdge::try_from(0x00001), Ok(QtEdge::TopEdge));
        assert_eq!(QtEdge::try_from(0x00002), Ok(QtEdge::LeftEdge));
        assert_eq!(QtEdge::try_from(0x00004), Ok(QtEdge::RightEdge));
        assert_eq!(QtEdge::try_from(0x00008), Ok(QtEdge::BottomEdge));
        assert!(matches!(QtEdge::try_from(0x00000), Err(VlcError::InvalidArg(_))));
        assert!(matches!(QtEdge::try_from(0x0000F), Err(VlcError::InvalidArg(_))));
    }
}
