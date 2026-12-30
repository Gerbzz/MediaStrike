//! Pure-Rust port of `videolan/vlc` header `modules/gui/macosx/views/VLCSpacingConstraint.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/views/VLCSpacingConstraint.h` (MacOS X interface module)
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (GNU General Public License v2.0 or later)

use crate::prelude::*;

/// Raw `NSInteger` spacing token value for no automatic spacing override (`VLCSpacingTokenNone`).
pub const VLC_SPACING_TOKEN_NONE: isize = 0;

/// Raw `NSInteger` spacing token value for small spacing (`VLCSpacingTokenSmall`).
pub const VLC_SPACING_TOKEN_SMALL: isize = 1;

/// Raw `NSInteger` spacing token value for medium spacing (`VLCSpacingTokenMedium`).
pub const VLC_SPACING_TOKEN_MEDIUM: isize = 2;

/// Raw `NSInteger` spacing token value for large spacing (`VLCSpacingTokenLarge`).
pub const VLC_SPACING_TOKEN_LARGE: isize = 3;

/// Small UI spacing in points (`VLCUIUnits.smallSpacing`, 4 pt).
pub const SMALL_SPACING_PT: f64 = 4.0;

/// Medium UI spacing in points (`VLCUIUnits.mediumSpacing`, 8 pt).
pub const MEDIUM_SPACING_PT: f64 = 8.0;

/// Large UI spacing in points (`VLCUIUnits.largeSpacing`, 16 pt).
pub const LARGE_SPACING_PT: f64 = 16.0;

/// Design-system spacing token (`VLCSpacingToken` from `views/VLCUIUnits.h`).
#[repr(isize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcSpacingToken {
    /// Do not override the constraint constant.
    #[default]
    None = VLC_SPACING_TOKEN_NONE,
    /// Small spacing (`4.0` pt).
    Small = VLC_SPACING_TOKEN_SMALL,
    /// Medium spacing (`8.0` pt).
    Medium = VLC_SPACING_TOKEN_MEDIUM,
    /// Large spacing (`16.0` pt).
    Large = VLC_SPACING_TOKEN_LARGE,
}

impl VlcSpacingToken {
    /// Converts a raw `NSInteger` token value into a known [`VlcSpacingToken`].
    pub const fn from_raw(raw: isize) -> Option<Self> {
        match raw {
            VLC_SPACING_TOKEN_NONE => Some(Self::None),
            VLC_SPACING_TOKEN_SMALL => Some(Self::Small),
            VLC_SPACING_TOKEN_MEDIUM => Some(Self::Medium),
            VLC_SPACING_TOKEN_LARGE => Some(Self::Large),
            _ => None,
        }
    }

    /// Returns the raw `NSInteger` representation of this spacing token.
    pub const fn as_raw(self) -> isize {
        self as isize
    }

    /// Returns the point magnitude associated with this spacing token, if any.
    pub const fn spacing_points(self) -> Option<f64> {
        match self {
            Self::None => None,
            Self::Small => Some(SMALL_SPACING_PT),
            Self::Medium => Some(MEDIUM_SPACING_PT),
            Self::Large => Some(LARGE_SPACING_PT),
        }
    }
}

impl TryFrom<isize> for VlcSpacingToken {
    type Error = VlcError;

    fn try_from(value: isize) -> VlcResult<Self> {
        Self::from_raw(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("unknown VLCSpacingToken value: {value}"))
        })
    }
}

/// Auto-layout spacing constraint (`VLCSpacingConstraint : NSLayoutConstraint`).
///
/// Mirrors the `@interface VLCSpacingConstraint : NSLayoutConstraint` declaration in
/// `VLCSpacingConstraint.h`, exposing the inspectable `spacing_token` (`spacingToken`)
/// alongside the inherited `NSLayoutConstraint` `constant` value.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcSpacingConstraint {
    /// Inspectable `NSInteger spacingToken` property.
    spacing_token: isize,
    /// Inherited `NSLayoutConstraint.constant` (`CGFloat` in points).
    constant: f64,
}

impl VlcSpacingConstraint {
    /// Creates a new `VlcSpacingConstraint` with `VLCSpacingTokenNone` and `0.0` constant.
    pub const fn new() -> Self {
        Self {
            spacing_token: VLC_SPACING_TOKEN_NONE,
            constant: 0.0,
        }
    }

    /// Creates a constraint initialized with an existing layout `constant`.
    pub const fn with_constant(constant: f64) -> Self {
        Self {
            spacing_token: VLC_SPACING_TOKEN_NONE,
            constant,
        }
    }

    /// Creates a constraint with an initial `constant` and `spacing_token`, applying the token.
    pub fn with_spacing_token(constant: f64, spacing_token: isize) -> Self {
        let mut constraint = Self::with_constant(constant);
        constraint.set_spacing_token(spacing_token);
        constraint
    }

    /// Returns the raw `spacingToken` (`NSInteger`) value.
    pub const fn spacing_token(&self) -> isize {
        self.spacing_token
    }

    /// Returns the parsed [`VlcSpacingToken`] if `spacing_token` matches a defined token.
    pub const fn token(&self) -> Option<VlcSpacingToken> {
        VlcSpacingToken::from_raw(self.spacing_token)
    }

    /// Sets `spacingToken` (`NSInteger`) and applies the corresponding spacing constant.
    pub fn set_spacing_token(&mut self, spacing_token: isize) {
        self.spacing_token = spacing_token;
        self.apply_spacing_token();
    }

    /// Validates and sets a typed [`VlcSpacingToken`] from a raw `NSInteger` value.
    pub fn try_set_spacing_token(&mut self, spacing_token: isize) -> VlcResult<()> {
        let token = VlcSpacingToken::try_from(spacing_token)?;
        self.set_token(token);
        Ok(())
    }

    /// Sets a typed [`VlcSpacingToken`] and applies the corresponding spacing constant.
    pub fn set_token(&mut self, token: VlcSpacingToken) {
        self.spacing_token = token.as_raw();
        self.apply_spacing_token();
    }

    /// Returns the current constraint `constant` in points.
    pub const fn constant(&self) -> f64 {
        self.constant
    }

    /// Sets the underlying constraint `constant` in points.
    pub fn set_constant(&mut self, constant: f64) {
        self.constant = constant;
    }

    /// Applies the configured `spacing_token` (`awakeFromNib` lifecycle hook).
    pub fn awake_from_nib(&mut self) {
        self.apply_spacing_token();
    }

    /// Applies the current `spacing_token` to `constant`, preserving `constant`'s sign.
    pub fn apply_spacing_token(&mut self) {
        let Some(token) = VlcSpacingToken::from_raw(self.spacing_token) else {
            return;
        };
        let Some(spacing_value) = token.spacing_points() else {
            return;
        };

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
    fn token_raw_mapping_and_points() {
        assert_eq!(VlcSpacingToken::try_from(0), Ok(VlcSpacingToken::None));
        assert_eq!(VlcSpacingToken::try_from(1), Ok(VlcSpacingToken::Small));
        assert_eq!(VlcSpacingToken::try_from(2), Ok(VlcSpacingToken::Medium));
        assert_eq!(VlcSpacingToken::try_from(3), Ok(VlcSpacingToken::Large));
        assert!(matches!(
            VlcSpacingToken::try_from(99),
            Err(VlcError::InvalidArg(_))
        ));

        assert_eq!(VlcSpacingToken::None.spacing_points(), None);
        assert_eq!(VlcSpacingToken::Small.spacing_points(), Some(4.0));
        assert_eq!(VlcSpacingToken::Medium.spacing_points(), Some(8.0));
        assert_eq!(VlcSpacingToken::Large.spacing_points(), Some(16.0));
    }

    #[test]
    fn set_spacing_token_updates_non_negative_constant() {
        let mut constraint = VlcSpacingConstraint::new();
        assert_eq!(constraint.spacing_token(), VLC_SPACING_TOKEN_NONE);
        assert_eq!(constraint.constant(), 0.0);

        constraint.set_spacing_token(VLC_SPACING_TOKEN_SMALL);
        assert_eq!(constraint.token(), Some(VlcSpacingToken::Small));
        assert_eq!(constraint.constant(), 4.0);

        constraint.set_token(VlcSpacingToken::Medium);
        assert_eq!(constraint.constant(), 8.0);

        constraint.set_spacing_token(VLC_SPACING_TOKEN_LARGE);
        assert_eq!(constraint.constant(), 16.0);
    }

    #[test]
    fn apply_spacing_token_preserves_negative_sign() {
        let mut constraint = VlcSpacingConstraint::with_spacing_token(-12.0, VLC_SPACING_TOKEN_SMALL);
        assert_eq!(constraint.constant(), -4.0);

        constraint.set_spacing_token(VLC_SPACING_TOKEN_MEDIUM);
        assert_eq!(constraint.constant(), -8.0);

        constraint.set_spacing_token(VLC_SPACING_TOKEN_LARGE);
        assert_eq!(constraint.constant(), -16.0);
    }

    #[test]
    fn none_and_unknown_tokens_preserve_constant_and_awake_reapplies() {
        let mut constraint = VlcSpacingConstraint::with_constant(12.5);
        constraint.set_spacing_token(VLC_SPACING_TOKEN_NONE);
        assert_eq!(constraint.constant(), 12.5);

        constraint.set_spacing_token(-5);
        assert_eq!(constraint.token(), None);
        assert_eq!(constraint.constant(), 12.5);

        assert!(constraint.try_set_spacing_token(2).is_ok());
        assert_eq!(constraint.constant(), 8.0);

        constraint.set_constant(-1.0);
        constraint.awake_from_nib();
        assert_eq!(constraint.constant(), -8.0);
    }
}
