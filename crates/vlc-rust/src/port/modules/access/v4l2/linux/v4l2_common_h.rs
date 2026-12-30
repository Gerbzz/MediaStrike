//! Pure-Rust port of `videolan/vlc` (`modules/access/v4l2/linux/v4l2-common.h`).
//!
//! Common V4L2 and V4L2 subdev selection interface definitions.
//!
//! # Upstream Provenance
//! - Upstream file: `modules/access/v4l2/linux/v4l2-common.h` (`include/linux/v4l2-common.h`)
//! - Upstream copyright: Copyright (C) 2012 Nokia Corporation (Sakari Ailus)
//! - License: GPL-2.0 (preserved alongside VLC LGPL-2.1-or-later / GPL-2.0-or-later provenance)

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign};

// ---------------------------------------------------------------------------
// Selection interface definitions — target identifiers
// ---------------------------------------------------------------------------

/// Current cropping area (`V4L2_SEL_TGT_CROP`).
pub const V4L2_SEL_TGT_CROP: u32 = 0x0000;
/// Default cropping area (`V4L2_SEL_TGT_CROP_DEFAULT`).
pub const V4L2_SEL_TGT_CROP_DEFAULT: u32 = 0x0001;
/// Cropping bounds (`V4L2_SEL_TGT_CROP_BOUNDS`).
pub const V4L2_SEL_TGT_CROP_BOUNDS: u32 = 0x0002;
/// Current composing area (`V4L2_SEL_TGT_COMPOSE`).
pub const V4L2_SEL_TGT_COMPOSE: u32 = 0x0100;
/// Default composing area (`V4L2_SEL_TGT_COMPOSE_DEFAULT`).
pub const V4L2_SEL_TGT_COMPOSE_DEFAULT: u32 = 0x0101;
/// Composing bounds (`V4L2_SEL_TGT_COMPOSE_BOUNDS`).
pub const V4L2_SEL_TGT_COMPOSE_BOUNDS: u32 = 0x0102;
/// Current composing area plus all padding pixels (`V4L2_SEL_TGT_COMPOSE_PADDED`).
pub const V4L2_SEL_TGT_COMPOSE_PADDED: u32 = 0x0103;

// Backward compatibility target definitions --- to be removed.

/// Deprecated alias for [`V4L2_SEL_TGT_CROP`].
pub const V4L2_SEL_TGT_CROP_ACTIVE: u32 = V4L2_SEL_TGT_CROP;
/// Deprecated alias for [`V4L2_SEL_TGT_COMPOSE`].
pub const V4L2_SEL_TGT_COMPOSE_ACTIVE: u32 = V4L2_SEL_TGT_COMPOSE;
/// Deprecated subdev alias for [`V4L2_SEL_TGT_CROP`].
pub const V4L2_SUBDEV_SEL_TGT_CROP_ACTUAL: u32 = V4L2_SEL_TGT_CROP;
/// Deprecated subdev alias for [`V4L2_SEL_TGT_COMPOSE`].
pub const V4L2_SUBDEV_SEL_TGT_COMPOSE_ACTUAL: u32 = V4L2_SEL_TGT_COMPOSE;
/// Deprecated subdev alias for [`V4L2_SEL_TGT_CROP_BOUNDS`].
pub const V4L2_SUBDEV_SEL_TGT_CROP_BOUNDS: u32 = V4L2_SEL_TGT_CROP_BOUNDS;
/// Deprecated subdev alias for [`V4L2_SEL_TGT_COMPOSE_BOUNDS`].
pub const V4L2_SUBDEV_SEL_TGT_COMPOSE_BOUNDS: u32 = V4L2_SEL_TGT_COMPOSE_BOUNDS;

// ---------------------------------------------------------------------------
// Selection flags
// ---------------------------------------------------------------------------

/// Adjust rectangle size to be greater than or equal to the requested size (`V4L2_SEL_FLAG_GE`).
pub const V4L2_SEL_FLAG_GE: u32 = 1 << 0;
/// Adjust rectangle size to be less than or equal to the requested size (`V4L2_SEL_FLAG_LE`).
pub const V4L2_SEL_FLAG_LE: u32 = 1 << 1;
/// Keep configuration of downstream/subsequent pipeline stages (`V4L2_SEL_FLAG_KEEP_CONFIG`).
pub const V4L2_SEL_FLAG_KEEP_CONFIG: u32 = 1 << 2;

/// Bitmask of all defined selection flags.
pub const V4L2_SEL_FLAGS_ALL: u32 =
    V4L2_SEL_FLAG_GE | V4L2_SEL_FLAG_LE | V4L2_SEL_FLAG_KEEP_CONFIG;

// Backward compatibility flag definitions --- to be removed.

/// Deprecated subdev alias for [`V4L2_SEL_FLAG_GE`].
pub const V4L2_SUBDEV_SEL_FLAG_SIZE_GE: u32 = V4L2_SEL_FLAG_GE;
/// Deprecated subdev alias for [`V4L2_SEL_FLAG_LE`].
pub const V4L2_SUBDEV_SEL_FLAG_SIZE_LE: u32 = V4L2_SEL_FLAG_LE;
/// Deprecated subdev alias for [`V4L2_SEL_FLAG_KEEP_CONFIG`].
pub const V4L2_SUBDEV_SEL_FLAG_KEEP_CONFIG: u32 = V4L2_SEL_FLAG_KEEP_CONFIG;

// ---------------------------------------------------------------------------
// Idiomatic Rust types
// ---------------------------------------------------------------------------

/// Typed representation of V4L2 selection targets (`V4L2_SEL_TGT_*`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2SelectionTarget {
    /// Current cropping area (`0x0000`).
    Crop = V4L2_SEL_TGT_CROP,
    /// Default cropping area (`0x0001`).
    CropDefault = V4L2_SEL_TGT_CROP_DEFAULT,
    /// Cropping bounds (`0x0002`).
    CropBounds = V4L2_SEL_TGT_CROP_BOUNDS,
    /// Current composing area (`0x0100`).
    Compose = V4L2_SEL_TGT_COMPOSE,
    /// Default composing area (`0x0101`).
    ComposeDefault = V4L2_SEL_TGT_COMPOSE_DEFAULT,
    /// Composing bounds (`0x0102`).
    ComposeBounds = V4L2_SEL_TGT_COMPOSE_BOUNDS,
    /// Current composing area plus all padding pixels (`0x0103`).
    ComposePadded = V4L2_SEL_TGT_COMPOSE_PADDED,
}

impl V4l2SelectionTarget {
    /// Returns the raw `u32` constant value for this selection target.
    pub const fn as_u32(self) -> u32 {
        self as u32
    }

    /// Converts a raw `u32` target identifier into a [`V4l2SelectionTarget`].
    pub fn from_raw(value: u32) -> VlcResult<Self> {
        match value {
            V4L2_SEL_TGT_CROP => Ok(Self::Crop),
            V4L2_SEL_TGT_CROP_DEFAULT => Ok(Self::CropDefault),
            V4L2_SEL_TGT_CROP_BOUNDS => Ok(Self::CropBounds),
            V4L2_SEL_TGT_COMPOSE => Ok(Self::Compose),
            V4L2_SEL_TGT_COMPOSE_DEFAULT => Ok(Self::ComposeDefault),
            V4L2_SEL_TGT_COMPOSE_BOUNDS => Ok(Self::ComposeBounds),
            V4L2_SEL_TGT_COMPOSE_PADDED => Ok(Self::ComposePadded),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown V4L2 selection target: 0x{value:04x}"
            ))),
        }
    }

    /// Returns `true` if this target belongs to the cropping group (`0x0000..=0x0002`).
    pub const fn is_crop(self) -> bool {
        matches!(self, Self::Crop | Self::CropDefault | Self::CropBounds)
    }

    /// Returns `true` if this target belongs to the composing group (`0x0100..=0x0103`).
    pub const fn is_compose(self) -> bool {
        matches!(
            self,
            Self::Compose | Self::ComposeDefault | Self::ComposeBounds | Self::ComposePadded
        )
    }
}

impl TryFrom<u32> for V4l2SelectionTarget {
    type Error = VlcError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        Self::from_raw(value)
    }
}

impl From<V4l2SelectionTarget> for u32 {
    fn from(target: V4l2SelectionTarget) -> Self {
        target.as_u32()
    }
}

impl fmt::Display for V4l2SelectionTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Crop => "V4L2_SEL_TGT_CROP",
            Self::CropDefault => "V4L2_SEL_TGT_CROP_DEFAULT",
            Self::CropBounds => "V4L2_SEL_TGT_CROP_BOUNDS",
            Self::Compose => "V4L2_SEL_TGT_COMPOSE",
            Self::ComposeDefault => "V4L2_SEL_TGT_COMPOSE_DEFAULT",
            Self::ComposeBounds => "V4L2_SEL_TGT_COMPOSE_BOUNDS",
            Self::ComposePadded => "V4L2_SEL_TGT_COMPOSE_PADDED",
        };
        f.write_str(name)
    }
}

/// Bitflag wrapper for V4L2 selection flags (`V4L2_SEL_FLAG_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct V4l2SelectionFlags(pub u32);

impl V4l2SelectionFlags {
    /// Empty flag set (`0`).
    pub const EMPTY: Self = Self(0);
    /// `V4L2_SEL_FLAG_GE` (`1 << 0`).
    pub const GE: Self = Self(V4L2_SEL_FLAG_GE);
    /// `V4L2_SEL_FLAG_LE` (`1 << 1`).
    pub const LE: Self = Self(V4L2_SEL_FLAG_LE);
    /// `V4L2_SEL_FLAG_KEEP_CONFIG` (`1 << 2`).
    pub const KEEP_CONFIG: Self = Self(V4L2_SEL_FLAG_KEEP_CONFIG);

    /// Wraps raw flag bits, rejecting any unknown bits.
    pub fn from_raw(bits: u32) -> VlcResult<Self> {
        let unknown = bits & !V4L2_SEL_FLAGS_ALL;
        if unknown != 0 {
            return Err(VlcError::InvalidArg(format!(
                "unknown V4L2 selection flags: 0x{unknown:x}"
            )));
        }
        Ok(Self(bits))
    }

    /// Wraps raw flag bits, discarding any undefined bits.
    pub const fn from_bits_truncate(bits: u32) -> Self {
        Self(bits & V4L2_SEL_FLAGS_ALL)
    }

    /// Returns the underlying `u32` bitmask.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns `true` if no flags are set.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Returns `true` if all bits in `other` are set in `self`.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    /// Returns the union of `self` and `other`.
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Returns `true` if [`Self::GE`] is set.
    pub const fn is_ge(self) -> bool {
        self.contains(Self::GE)
    }

    /// Returns `true` if [`Self::LE`] is set.
    pub const fn is_le(self) -> bool {
        self.contains(Self::LE)
    }

    /// Returns `true` if [`Self::KEEP_CONFIG`] is set.
    pub const fn is_keep_config(self) -> bool {
        self.contains(Self::KEEP_CONFIG)
    }
}

impl BitOr for V4l2SelectionFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for V4l2SelectionFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for V4l2SelectionFlags {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for V4l2SelectionFlags {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

impl TryFrom<u32> for V4l2SelectionFlags {
    type Error = VlcError;

    fn try_from(bits: u32) -> Result<Self, Self::Error> {
        Self::from_raw(bits)
    }
}

impl From<V4l2SelectionFlags> for u32 {
    fn from(flags: V4l2SelectionFlags) -> Self {
        flags.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_target_constants_and_aliases() {
        assert_eq!(V4L2_SEL_TGT_CROP, 0x0000);
        assert_eq!(V4L2_SEL_TGT_CROP_DEFAULT, 0x0001);
        assert_eq!(V4L2_SEL_TGT_CROP_BOUNDS, 0x0002);
        assert_eq!(V4L2_SEL_TGT_COMPOSE, 0x0100);
        assert_eq!(V4L2_SEL_TGT_COMPOSE_DEFAULT, 0x0101);
        assert_eq!(V4L2_SEL_TGT_COMPOSE_BOUNDS, 0x0102);
        assert_eq!(V4L2_SEL_TGT_COMPOSE_PADDED, 0x0103);

        assert_eq!(V4L2_SEL_TGT_CROP_ACTIVE, V4L2_SEL_TGT_CROP);
        assert_eq!(V4L2_SEL_TGT_COMPOSE_ACTIVE, V4L2_SEL_TGT_COMPOSE);
        assert_eq!(V4L2_SUBDEV_SEL_TGT_CROP_ACTUAL, V4L2_SEL_TGT_CROP);
        assert_eq!(V4L2_SUBDEV_SEL_TGT_COMPOSE_ACTUAL, V4L2_SEL_TGT_COMPOSE);
        assert_eq!(V4L2_SUBDEV_SEL_TGT_CROP_BOUNDS, V4L2_SEL_TGT_CROP_BOUNDS);
        assert_eq!(
            V4L2_SUBDEV_SEL_TGT_COMPOSE_BOUNDS,
            V4L2_SEL_TGT_COMPOSE_BOUNDS
        );
    }

    #[test]
    fn selection_flag_constants_and_aliases() {
        assert_eq!(V4L2_SEL_FLAG_GE, 1);
        assert_eq!(V4L2_SEL_FLAG_LE, 2);
        assert_eq!(V4L2_SEL_FLAG_KEEP_CONFIG, 4);

        assert_eq!(V4L2_SUBDEV_SEL_FLAG_SIZE_GE, V4L2_SEL_FLAG_GE);
        assert_eq!(V4L2_SUBDEV_SEL_FLAG_SIZE_LE, V4L2_SEL_FLAG_LE);
        assert_eq!(V4L2_SUBDEV_SEL_FLAG_KEEP_CONFIG, V4L2_SEL_FLAG_KEEP_CONFIG);
    }

    #[test]
    fn selection_target_enum_roundtrip_and_groups() {
        let crop = V4l2SelectionTarget::try_from(V4L2_SEL_TGT_CROP).unwrap();
        assert_eq!(crop, V4l2SelectionTarget::Crop);
        assert!(crop.is_crop());
        assert!(!crop.is_compose());
        assert_eq!(u32::from(crop), 0x0000);

        let compose_padded =
            V4l2SelectionTarget::try_from(V4L2_SEL_TGT_COMPOSE_PADDED).unwrap();
        assert_eq!(compose_padded, V4l2SelectionTarget::ComposePadded);
        assert!(!compose_padded.is_crop());
        assert!(compose_padded.is_compose());
        assert_eq!(compose_padded.to_string(), "V4L2_SEL_TGT_COMPOSE_PADDED");

        assert!(matches!(
            V4l2SelectionTarget::from_raw(0xFFFF),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn selection_flags_bitops_and_validation() {
        let combined = V4l2SelectionFlags::GE | V4l2SelectionFlags::KEEP_CONFIG;
        assert_eq!(combined.bits(), V4L2_SEL_FLAG_GE | V4L2_SEL_FLAG_KEEP_CONFIG);
        assert!(combined.is_ge());
        assert!(!combined.is_le());
        assert!(combined.is_keep_config());

        let truncated = V4l2SelectionFlags::from_bits_truncate(0xFF);
        assert_eq!(truncated.bits(), V4L2_SEL_FLAGS_ALL);

        assert!(matches!(
            V4l2SelectionFlags::from_raw(1 << 3),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
