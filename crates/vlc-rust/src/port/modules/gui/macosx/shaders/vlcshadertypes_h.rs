//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/shaders/VLCShaderTypes.h`.
//!
//! Original upstream file: `modules/gui/macosx/shaders/VLCShaderTypes.h`
//! Copyright (C) 2025 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//! License: GPL-2.0-or-later (GNU General Public License v2 or later)
//!
//! Defines the SIMD vector primitives and shader data structures shared between
//! the macOS interface code and Metal shaders (`Snowflake`, `Uniforms`,
//! `VertexIn`, and `VertexOut`).

#[allow(unused_imports)]
use crate::prelude::*;

/// Two-component 32-bit float vector matching Apple `<simd/simd.h>` `vector_float2`
/// and Metal `float2` (8-byte size, 8-byte alignment).
#[repr(C, align(8))]
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VectorFloat2 {
    pub x: f32,
    pub y: f32,
}

/// Alias matching Metal's `float2` type name.
pub type Float2 = VectorFloat2;

impl VectorFloat2 {
    /// Creates a new 2D float vector.
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    /// Converts this vector into a `[f32; 2]` array.
    pub const fn to_array(self) -> [f32; 2] {
        [self.x, self.y]
    }
}

impl From<[f32; 2]> for VectorFloat2 {
    fn from([x, y]: [f32; 2]) -> Self {
        Self { x, y }
    }
}

impl From<VectorFloat2> for [f32; 2] {
    fn from(v: VectorFloat2) -> Self {
        [v.x, v.y]
    }
}

/// Three-component 32-bit float vector matching Apple `<simd/simd.h>` `vector_float3`
/// and Metal `float3` (16-byte size including 4-byte tail padding, 16-byte alignment).
#[repr(C, align(16))]
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VectorFloat3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

/// Alias matching Metal's `float3` type name.
pub type Float3 = VectorFloat3;

impl VectorFloat3 {
    /// Creates a new 3D float vector.
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    /// Converts this vector into a `[f32; 3]` array.
    pub const fn to_array(self) -> [f32; 3] {
        [self.x, self.y, self.z]
    }
}

impl From<[f32; 3]> for VectorFloat3 {
    fn from([x, y, z]: [f32; 3]) -> Self {
        Self { x, y, z }
    }
}

impl From<VectorFloat3> for [f32; 3] {
    fn from(v: VectorFloat3) -> Self {
        [v.x, v.y, v.z]
    }
}

/// Four-component 32-bit float vector matching Metal `float4` and `<simd/simd.h>`
/// `vector_float4` (16-byte size, 16-byte alignment).
#[repr(C, align(16))]
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Float4 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

/// Alias matching `<simd/simd.h>` `vector_float4`.
pub type VectorFloat4 = Float4;

impl Float4 {
    /// Creates a new 4D float vector.
    pub const fn new(x: f32, y: f32, z: f32, w: f32) -> Self {
        Self { x, y, z, w }
    }

    /// Converts this vector into a `[f32; 4]` array.
    pub const fn to_array(self) -> [f32; 4] {
        [self.x, self.y, self.z, self.w]
    }
}

impl From<[f32; 4]> for Float4 {
    fn from([x, y, z, w]: [f32; 4]) -> Self {
        Self { x, y, z, w }
    }
}

impl From<Float4> for [f32; 4] {
    fn from(v: Float4) -> Self {
        [v.x, v.y, v.z, v.w]
    }
}

/// Per-instance snowflake data shared between host code and Metal shaders.
///
/// Mirrors `Snowflake` from `VLCShaderTypes.h`:
/// - `initial_position`: `(x, y)` initial screen position, `z` depth/parallax factor (`0.0..=1.0`)
/// - `random_seed`: per-flake random seed (`0.0..=1.0`)
#[repr(C)]
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Snowflake {
    pub initial_position: VectorFloat3,
    pub random_seed: f32,
}

impl Snowflake {
    /// Constructs a [`Snowflake`] without range validation.
    pub const fn new(initial_position: VectorFloat3, random_seed: f32) -> Self {
        Self {
            initial_position,
            random_seed,
        }
    }

    /// Constructs a [`Snowflake`], validating finite coordinates and `0.0..=1.0` bounds
    /// on the parallax factor (`initial_position.z`) and `random_seed`.
    pub fn try_new(initial_position: VectorFloat3, random_seed: f32) -> VlcResult<Self> {
        if !initial_position.x.is_finite()
            || !initial_position.y.is_finite()
            || !initial_position.z.is_finite()
        {
            return Err(VlcError::InvalidArg(
                "Snowflake initial_position components must be finite".to_owned(),
            ));
        }
        if !(0.0..=1.0).contains(&initial_position.z) {
            return Err(VlcError::InvalidArg(
                "Snowflake depth/parallax factor (z) must be within 0.0..=1.0".to_owned(),
            ));
        }
        if !random_seed.is_finite() || !(0.0..=1.0).contains(&random_seed) {
            return Err(VlcError::InvalidArg(
                "Snowflake random_seed must be finite and within 0.0..=1.0".to_owned(),
            ));
        }
        Ok(Self {
            initial_position,
            random_seed,
        })
    }
}

/// Frame uniform parameters passed to the shader.
///
/// Mirrors `Uniforms` from `VLCShaderTypes.h`:
/// - `time`: current animation time
/// - `resolution`: viewport width and height
#[repr(C)]
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Uniforms {
    pub time: f32,
    pub resolution: VectorFloat2,
}

impl Uniforms {
    /// Constructs [`Uniforms`] directly.
    pub const fn new(time: f32, resolution: VectorFloat2) -> Self {
        Self { time, resolution }
    }

    /// Constructs [`Uniforms`], validating finite `time` and finite non-negative `resolution`.
    pub fn try_new(time: f32, resolution: VectorFloat2) -> VlcResult<Self> {
        if !time.is_finite() {
            return Err(VlcError::InvalidArg(
                "Uniforms time must be finite".to_owned(),
            ));
        }
        if !resolution.x.is_finite()
            || !resolution.y.is_finite()
            || resolution.x < 0.0
            || resolution.y < 0.0
        {
            return Err(VlcError::InvalidArg(
                "Uniforms resolution dimensions must be finite and non-negative".to_owned(),
            ));
        }
        Ok(Self { time, resolution })
    }
}

/// Per-vertex quad offset input passed to the vertex shader.
///
/// Mirrors `VertexIn` from `VLCShaderTypes.h`:
/// - `position`: local offset for the quad vertex (e.g., `-0.5` to `0.5`)
#[repr(C)]
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VertexIn {
    pub position: VectorFloat2,
}

impl VertexIn {
    /// Constructs a [`VertexIn`] quad vertex offset.
    pub const fn new(position: VectorFloat2) -> Self {
        Self { position }
    }
}

/// Vertex shader output / fragment shader input (`#ifdef __METAL_VERSION__` in `VLCShaderTypes.h`).
///
/// Mirrors `VertexOut`:
/// - `position`: clip-space position (`[[position]]` in Metal)
/// - `tex_coord`: texture coordinate (`0..=1`) across the snowflake quad
#[repr(C)]
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VertexOut {
    pub position: Float4,
    pub tex_coord: Float2,
}

impl VertexOut {
    /// Constructs a [`VertexOut`] value.
    pub const fn new(position: Float4, tex_coord: Float2) -> Self {
        Self {
            position,
            tex_coord,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, offset_of, size_of};

    #[test]
    fn metal_simd_abi_layout_matches_upstream_header() {
        assert_eq!(size_of::<VectorFloat2>(), 8);
        assert_eq!(align_of::<VectorFloat2>(), 8);
        assert_eq!(size_of::<VectorFloat3>(), 16);
        assert_eq!(align_of::<VectorFloat3>(), 16);
        assert_eq!(size_of::<Float4>(), 16);
        assert_eq!(align_of::<Float4>(), 16);

        assert_eq!(size_of::<Snowflake>(), 32);
        assert_eq!(align_of::<Snowflake>(), 16);
        assert_eq!(offset_of!(Snowflake, initial_position), 0);
        assert_eq!(offset_of!(Snowflake, random_seed), 16);

        assert_eq!(size_of::<Uniforms>(), 16);
        assert_eq!(align_of::<Uniforms>(), 8);
        assert_eq!(offset_of!(Uniforms, time), 0);
        assert_eq!(offset_of!(Uniforms, resolution), 8);

        assert_eq!(size_of::<VertexIn>(), 8);
        assert_eq!(align_of::<VertexIn>(), 8);
        assert_eq!(offset_of!(VertexIn, position), 0);

        assert_eq!(size_of::<VertexOut>(), 32);
        assert_eq!(align_of::<VertexOut>(), 16);
        assert_eq!(offset_of!(VertexOut, position), 0);
        assert_eq!(offset_of!(VertexOut, tex_coord), 16);
    }

    #[test]
    fn snowflake_and_uniforms_validation() {
        let valid_flake = Snowflake::try_new(VectorFloat3::new(120.0, 45.0, 0.75), 0.42)
            .expect("valid snowflake parameters should succeed");
        assert_eq!(valid_flake.initial_position.to_array(), [120.0, 45.0, 0.75]);
        assert_eq!(valid_flake.random_seed, 0.42);

        assert!(Snowflake::try_new(VectorFloat3::new(0.0, 0.0, 1.25), 0.5).is_err());
        assert!(Snowflake::try_new(VectorFloat3::new(0.0, 0.0, 0.5), -0.1).is_err());
        assert!(Snowflake::try_new(VectorFloat3::new(f32::NAN, 0.0, 0.5), 0.5).is_err());

        let uniforms = Uniforms::try_new(12.5, VectorFloat2::new(1920.0, 1080.0))
            .expect("valid uniforms should succeed");
        assert_eq!(uniforms.time, 12.5);
        assert_eq!(uniforms.resolution.to_array(), [1920.0, 1080.0]);

        assert!(Uniforms::try_new(f32::INFINITY, VectorFloat2::new(100.0, 100.0)).is_err());
        assert!(Uniforms::try_new(1.0, VectorFloat2::new(-1.0, 100.0)).is_err());
    }

    #[test]
    fn vertex_and_vector_conversions() {
        let v_in = VertexIn::new([-0.5, 0.5].into());
        assert_eq!(<[f32; 2]>::from(v_in.position), [-0.5, 0.5]);

        let v_out = VertexOut::new([0.0, 0.0, 0.5, 1.0].into(), Float2::new(1.0, 0.0));
        assert_eq!(v_out.position.to_array(), [0.0, 0.0, 0.5, 1.0]);
        assert_eq!(v_out.tex_coord.to_array(), [1.0, 0.0]);
    }
}
