//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCSpacingConstraint.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/views/VLCSpacingConstraint.m` (and `VLCSpacingConstraint.h` / `VLCUIUnits.h`)
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (GNU General Public License, version 2 or any later version)

#[allow(unused_imports)]
use crate::prelude::*;

/// Small spacing token value in points (`VLCUIUnits.smallSpacing`).
pub const SMALL_SPACING: f64 = 4.0;
/// Medium spacing token value in points (`VLCUIUnits.mediumSpacing`).
pub const MEDIUM_SPACING: f64 = 8.0;
/// Large spacing token value in points (`VLCUIUnits.largeSpacing`).
pub const LARGE_SPACING: f64 = 16.0;

/// Design-system spacing tokens (`VLCSpacingToken` from `VLCUIUnits.h`).
#[repr(isize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcSpacingToken {
    /// No token override (`VLCSpacingTokenNone = 0`).
    #[default]
    None = 0,
    /// Small spacing (`VLCSpacingTokenSmall = 1`, 4 pt).
    Small = 1,
    /// Medium spacing (`VLCSpacingTokenMedium = 2`, 8 pt).
    Medium = 2,
    /// Large spacing (`VLCSpacingTokenLarge = 3`, 16 pt).
    Large = 3,
}

impl VlcSpacingToken {
    /// Converts a raw `NSInteger` (`isize`) token value to `VlcSpacingToken`, if valid.
    pub const fn from_raw(raw: isize) -> Option<Self> {
        match raw {
            0 => Some(Self::None),
            1 => Some(Self::Small),
            2 => Some(Self::Medium),
            3 => Some(Self::Large),
            _ => None,
        }
    }

    /// Returns the raw `NSInteger` (`isize`) representation of this token.
    pub const fn as_raw(self) -> isize {
        self as isize
    }

    /// Returns the magnitude in points corresponding to this token, or `None` for `None`.
    pub const fn spacing_value(self) -> Option<f64> {
        match self {
            Self::None => None,
            Self::Small => Some(SMALL_SPACING),
            Self::Medium => Some(MEDIUM_SPACING),
            Self::Large => Some(LARGE_SPACING),
        }
    }
}

impl TryFrom<isize> for VlcSpacingToken {
    type Error = VlcError;

    fn try_from(value: isize) -> VlcResult<Self> {
        Self::from_raw(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown VLCSpacingToken: {value}")))
    }
}

/// Auto-layout spacing constraint (`VLCSpacingConstraint : NSLayoutConstraint`).
///
/// Applies a standardized design-system spacing value (`VLCUIUnits`) to `constant`
/// while preserving the sign of any existing negative constant.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcSpacingConstraint {
    /// Raw inspectable spacing token (`IBInspectable NSInteger spacingToken`).
    spacing_token: isize,
    /// Layout constraint constant in points (`NSLayoutConstraint.constant` / `CGFloat`).
    constant: f64,
}

impl VlcSpacingConstraint {
    /// Creates a new `VlcSpacingConstraint` with `VLCSpacingTokenNone` and `constant = 0.0`.
    pub const fn new() -> Self {
        Self {
            spacing_token: VlcSpacingToken::None as isize,
            constant: 0.0,
        }
    }

    /// Creates a constraint with an initial `constant` and `VLCSpacingTokenNone`.
    pub const fn with_constant(constant: f64) -> Self {
        Self {
            spacing_token: VlcSpacingToken::None as isize,
            constant,
        }
    }

    /// Creates a constraint initialized with a raw `spacing_token` and `constant`
    /// prior to `awake_from_nib` being invoked (matching XIB/NIB decoding).
    pub const fn with_raw_token_and_constant(spacing_token: isize, constant: f64) -> Self {
        Self {
            spacing_token,
            constant,
        }
    }

    /// Creates a constraint initialized with a typed `VlcSpacingToken` and `constant`,
    /// immediately applying the token to `constant`.
    pub fn with_token(token: VlcSpacingToken, constant: f64) -> Self {
        let mut constraint = Self::with_constant(constant);
        constraint.set_token(token);
        constraint
    }

    /// Mirrors `-[VLCSpacingConstraint awakeFromNib]`.
    pub fn awake_from_nib(&mut self) {
        self.apply_spacing_token();
    }

    /// Returns the raw `spacingToken` integer value.
    pub const fn spacing_token(&self) -> isize {
        self.spacing_token
    }

    /// Returns the typed `VlcSpacingToken` if `spacing_token` is a known variant.
    pub const fn spacing_token_enum(&self) -> Option<VlcSpacingToken> {
        VlcSpacingToken::from_raw(self.spacing_token)
    }

    /// Mirrors `-[VLCSpacingConstraint setSpacingToken:]`.
    pub fn set_spacing_token(&mut self, spacing_token: isize) {
        self.spacing_token = spacing_token;
        self.apply_spacing_token();
    }

    /// Typed convenience wrapper around `set_spacing_token`.
    pub fn set_token(&mut self, token: VlcSpacingToken) {
        self.set_spacing_token(token.as_raw());
    }

    /// Returns the current constraint `constant` in points.
    pub const fn constant(&self) -> f64 {
        self.constant
    }

    /// Sets the constraint `constant` in points.
    pub fn set_constant(&mut self, constant: f64) {
        self.constant = constant;
    }

    /// Mirrors `-[VLCSpacingConstraint applySpacingToken]`.
    ///
    /// Resolves `spacing_token` to `VLCUIUnits` spacing (`small`, `medium`, or `large`),
    /// leaving `constant` untouched for `VLCSpacingTokenNone` or unknown token values,
    /// and preserves the sign of an existing negative `constant`.
    pub fn apply_spacing_token(&mut self) {
        if self.spacing_token == VlcSpacingToken::None as isize {
            return;
        }

        let spacing_value = match VlcSpacingToken::from_raw(self.spacing_token) {
            Some(token) => match token.spacing_value() {
                Some(v) => v,
                None => return,
            },
            None => return,
        };

        // Preserve the sign of the existing constant
        if self.constant < 0.0 {
            self.constant = -spacing_value;
        } else {
            self.constant = spacing_value;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn none_and_unknown_tokens_leave_constant_unchanged() {
        let mut c = VlcSpacingConstraint::with_constant(12.5);
        c.apply_spacing_token();
        assert_eq!(c.constant(), 12.5);

        c.set_spacing_token(99);
        assert_eq!(c.spacing_token(), 99);
        assert_eq!(c.constant(), 12.5);

        c.set_spacing_token(-1);
        assert_eq!(c.spacing_token(), -1);
        assert_eq!(c.constant(), 12.5);
    }

    #[test]
    fn apply_positive_and_zero_constants() {
        let mut c = VlcSpacingConstraint::new();
        c.set_token(VlcSpacingToken::Small);
        assert_eq!(c.constant(), SMALL_SPACING);

        c.set_token(VlcSpacingToken::Medium);
        assert_eq!(c.constant(), MEDIUM_SPACING);

        c.set_token(VlcSpacingToken::Large);
        assert_eq!(c.constant(), LARGE_SPACING);

        // Switching back to None preserves current constant
        c.set_token(VlcSpacingToken::None);
        assert_eq!(c.constant(), LARGE_SPACING);
    }

    #[test]
    fn apply_preserves_negative_sign() {
        let mut c = VlcSpacingConstraint::with_constant(-10.0);
        c.set_token(VlcSpacingToken::Small);
        assert_eq!(c.constant(), -SMALL_SPACING);

        c.set_token(VlcSpacingToken::Medium);
        assert_eq!(c.constant(), -MEDIUM_SPACING);

        c.set_token(VlcSpacingToken::Large);
        assert_eq!(c.constant(), -LARGE_SPACING);
    }

    #[test]
    fn awake_from_nib_applies_decoded_token() {
        let mut c = VlcSpacingConstraint::with_raw_token_and_constant(
            VlcSpacingToken::Medium.as_raw(),
            -24.0,
        );
        assert_eq!(c.constant(), -24.0);

        c.awake_from_nib();
        assert_eq!(c.constant(), -MEDIUM_SPACING);
        assert_eq!(c.spacing_token_enum(), Some(VlcSpacingToken::Medium));
    }

    #[test]
    fn token_try_from_roundtrip() {
        assert_eq!(VlcSpacingToken::try_from(0), Ok(VlcSpacingToken::None));
        assert_eq!(VlcSpacingToken::try_from(1), Ok(VlcSpacingToken::Small));
        assert_eq!(VlcSpacingToken::try_from(2), Ok(VlcSpacingToken::Medium));
        assert_eq!(VlcSpacingToken::try_from(3), Ok(VlcSpacingToken::Large));
        assert!(matches!(
            VlcSpacingToken::try_from(4),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
