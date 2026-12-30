//! Pure-Rust port of `modules/gui/macosx/views/VLCStackView.m` from `videolan/vlc`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/views/VLCStackView.m` (and `VLCStackView.h` / `VLCUIUnits.h`)
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (upstream macOS GUI module; crate provenance: LGPL-2.1-or-later / GPL-2.0-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

/// Small spacing unit in points (`VLCUIUnits.smallSpacing`, 4pt).
pub const VLC_UI_SMALL_SPACING: f64 = 4.0;
/// Medium spacing unit in points (`VLCUIUnits.mediumSpacing`, 8pt).
pub const VLC_UI_MEDIUM_SPACING: f64 = 8.0;
/// Large spacing unit in points (`VLCUIUnits.largeSpacing`, 16pt).
pub const VLC_UI_LARGE_SPACING: f64 = 16.0;

/// Raw token constant matching `VLCSpacingTokenNone`.
pub const VLC_SPACING_TOKEN_NONE: isize = 0;
/// Raw token constant matching `VLCSpacingTokenSmall`.
pub const VLC_SPACING_TOKEN_SMALL: isize = 1;
/// Raw token constant matching `VLCSpacingTokenMedium`.
pub const VLC_SPACING_TOKEN_MEDIUM: isize = 2;
/// Raw token constant matching `VLCSpacingTokenLarge`.
pub const VLC_SPACING_TOKEN_LARGE: isize = 3;

/// Spacing token enum mirroring `VLCSpacingToken` from `VLCUIUnits.h`.
#[repr(isize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcSpacingToken {
    #[default]
    None = VLC_SPACING_TOKEN_NONE,
    Small = VLC_SPACING_TOKEN_SMALL,
    Medium = VLC_SPACING_TOKEN_MEDIUM,
    Large = VLC_SPACING_TOKEN_LARGE,
}

impl VlcSpacingToken {
    /// Converts a raw `NSInteger` spacing token into a [`VlcSpacingToken`], if recognized.
    pub const fn from_raw(raw: isize) -> Option<Self> {
        match raw {
            VLC_SPACING_TOKEN_NONE => Some(Self::None),
            VLC_SPACING_TOKEN_SMALL => Some(Self::Small),
            VLC_SPACING_TOKEN_MEDIUM => Some(Self::Medium),
            VLC_SPACING_TOKEN_LARGE => Some(Self::Large),
            _ => None,
        }
    }

    /// Returns the raw `NSInteger` representation of this token.
    pub const fn to_raw(self) -> isize {
        self as isize
    }

    /// Resolves the point spacing for this token, returning `None` for `VlcSpacingToken::None`.
    pub const fn spacing_value(self) -> Option<f64> {
        match self {
            Self::None => None,
            Self::Small => Some(VLC_UI_SMALL_SPACING),
            Self::Medium => Some(VLC_UI_MEDIUM_SPACING),
            Self::Large => Some(VLC_UI_LARGE_SPACING),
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

/// Pure-Rust representation of AppKit's `NSEdgeInsets`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct EdgeInsets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

impl EdgeInsets {
    /// Constructs edge insets matching `NSEdgeInsetsMake(top, left, bottom, right)`.
    pub const fn new(top: f64, left: f64, bottom: f64, right: f64) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
        }
    }

    /// Constructs uniform edge insets with all four sides equal to `value`.
    pub const fn uniform(value: f64) -> Self {
        Self::new(value, value, value, value)
    }
}

/// Resolves a raw `NSInteger` spacing token to its point value in `VLCUIUnits`.
/// Returns `None` for `VLCSpacingTokenNone` or any unrecognized token, preserving
/// the upstream early-return behavior of `applySpacingToken` and `applyEdgeInsetsToken`.
pub const fn resolve_spacing_value(token: isize) -> Option<f64> {
    match VlcSpacingToken::from_raw(token) {
        Some(parsed) => parsed.spacing_value(),
        None => None,
    }
}

/// Pure-Rust state model of `VLCStackView` (`NSStackView` subclass).
///
/// Supports `IBInspectable`-style `spacing_token` and `edge_insets_token` properties
/// that resolve to `VLCUIUnits` spacing constants when applied or upon `awake_from_nib`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcStackView {
    spacing_token: isize,
    edge_insets_token: isize,
    spacing: f64,
    edge_insets: EdgeInsets,
    nib_awakened: bool,
}

impl VlcStackView {
    /// Creates a new `VlcStackView` with default zeroed spacing, edge insets, and `None` tokens.
    pub const fn new() -> Self {
        Self {
            spacing_token: VLC_SPACING_TOKEN_NONE,
            edge_insets_token: VLC_SPACING_TOKEN_NONE,
            spacing: 0.0,
            edge_insets: EdgeInsets::uniform(0.0),
            nib_awakened: false,
        }
    }

    /// Creates a `VlcStackView` with pre-populated raw tokens (simulating NIB/XIB decoding
    /// prior to [`VlcStackView::awake_from_nib`]).
    pub const fn with_raw_tokens(spacing_token: isize, edge_insets_token: isize) -> Self {
        Self {
            spacing_token,
            edge_insets_token,
            spacing: 0.0,
            edge_insets: EdgeInsets::uniform(0.0),
            nib_awakened: false,
        }
    }

    /// Mirrors `-[VLCStackView awakeFromNib]`.
    pub fn awake_from_nib(&mut self) {
        self.nib_awakened = true;
        self.apply_spacing_token();
        self.apply_edge_insets_token();
    }

    /// Returns whether `awake_from_nib` has been invoked on this view.
    pub const fn is_nib_awakened(&self) -> bool {
        self.nib_awakened
    }

    /// Returns the raw `spacingToken` (`NSInteger`).
    pub const fn spacing_token(&self) -> isize {
        self.spacing_token
    }

    /// Mirrors `-[VLCStackView setSpacingToken:]`.
    pub fn set_spacing_token(&mut self, spacing_token: isize) {
        self.spacing_token = spacing_token;
        self.apply_spacing_token();
    }

    /// Typed convenience setter for `spacing_token`.
    pub fn set_spacing_token_enum(&mut self, token: VlcSpacingToken) {
        self.set_spacing_token(token.to_raw());
    }

    /// Returns the raw `edgeInsetsToken` (`NSInteger`).
    pub const fn edge_insets_token(&self) -> isize {
        self.edge_insets_token
    }

    /// Mirrors `-[VLCStackView setEdgeInsetsToken:]`.
    pub fn set_edge_insets_token(&mut self, edge_insets_token: isize) {
        self.edge_insets_token = edge_insets_token;
        self.apply_edge_insets_token();
    }

    /// Typed convenience setter for `edge_insets_token`.
    pub fn set_edge_insets_token_enum(&mut self, token: VlcSpacingToken) {
        self.set_edge_insets_token(token.to_raw());
    }

    /// Mirrors `-[VLCStackView applySpacingToken]`.
    pub fn apply_spacing_token(&mut self) {
        if let Some(spacing_value) = resolve_spacing_value(self.spacing_token) {
            self.spacing = spacing_value;
        }
    }

    /// Mirrors `-[VLCStackView applyEdgeInsetsToken]`.
    pub fn apply_edge_insets_token(&mut self) {
        if let Some(spacing_value) = resolve_spacing_value(self.edge_insets_token) {
            self.edge_insets = EdgeInsets::uniform(spacing_value);
        }
    }

    /// Returns the resolved `NSStackView.spacing` value.
    pub const fn spacing(&self) -> f64 {
        self.spacing
    }

    /// Sets `NSStackView.spacing` directly.
    pub fn set_spacing(&mut self, spacing: f64) {
        self.spacing = spacing;
    }

    /// Returns the resolved `NSStackView.edgeInsets` value.
    pub const fn edge_insets(&self) -> EdgeInsets {
        self.edge_insets
    }

    /// Sets `NSStackView.edgeInsets` directly.
    pub fn set_edge_insets(&mut self, edge_insets: EdgeInsets) {
        self.edge_insets = edge_insets;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn awake_from_nib_applies_preconfigured_tokens() {
        let mut stack = VlcStackView::with_raw_tokens(
            VLC_SPACING_TOKEN_MEDIUM,
            VLC_SPACING_TOKEN_LARGE,
        );
        assert!(!stack.is_nib_awakened());
        assert_eq!(stack.spacing(), 0.0);
        assert_eq!(stack.edge_insets(), EdgeInsets::uniform(0.0));

        stack.awake_from_nib();
        assert!(stack.is_nib_awakened());
        assert_eq!(stack.spacing(), VLC_UI_MEDIUM_SPACING);
        assert_eq!(stack.edge_insets(), EdgeInsets::uniform(VLC_UI_LARGE_SPACING));
    }

    #[test]
    fn setters_apply_small_medium_large_spacing_and_insets() {
        let mut stack = VlcStackView::new();

        stack.set_spacing_token_enum(VlcSpacingToken::Small);
        assert_eq!(stack.spacing(), 4.0);

        stack.set_spacing_token_enum(VlcSpacingToken::Medium);
        assert_eq!(stack.spacing(), 8.0);

        stack.set_spacing_token_enum(VlcSpacingToken::Large);
        assert_eq!(stack.spacing(), 16.0);

        stack.set_edge_insets_token(VLC_SPACING_TOKEN_SMALL);
        assert_eq!(stack.edge_insets(), EdgeInsets::new(4.0, 4.0, 4.0, 4.0));

        stack.set_edge_insets_token(VLC_SPACING_TOKEN_MEDIUM);
        assert_eq!(stack.edge_insets(), EdgeInsets::new(8.0, 8.0, 8.0, 8.0));

        stack.set_edge_insets_token(VLC_SPACING_TOKEN_LARGE);
        assert_eq!(stack.edge_insets(), EdgeInsets::new(16.0, 16.0, 16.0, 16.0));
    }

    #[test]
    fn none_and_unknown_tokens_preserve_existing_values() {
        let mut stack = VlcStackView::new();
        stack.set_spacing(12.0);
        stack.set_edge_insets(EdgeInsets::new(1.0, 2.0, 3.0, 4.0));

        stack.set_spacing_token(VLC_SPACING_TOKEN_NONE);
        stack.set_edge_insets_token(VLC_SPACING_TOKEN_NONE);
        assert_eq!(stack.spacing(), 12.0);
        assert_eq!(stack.edge_insets(), EdgeInsets::new(1.0, 2.0, 3.0, 4.0));

        stack.set_spacing_token(99);
        stack.set_edge_insets_token(-1);
        assert_eq!(stack.spacing_token(), 99);
        assert_eq!(stack.edge_insets_token(), -1);
        assert_eq!(stack.spacing(), 12.0);
        assert_eq!(stack.edge_insets(), EdgeInsets::new(1.0, 2.0, 3.0, 4.0));
    }

    #[test]
    fn token_parsing_and_try_from_handle_invalid_values() {
        assert_eq!(VlcSpacingToken::try_from(0), Ok(VlcSpacingToken::None));
        assert_eq!(VlcSpacingToken::try_from(1), Ok(VlcSpacingToken::Small));
        assert_eq!(VlcSpacingToken::try_from(2), Ok(VlcSpacingToken::Medium));
        assert_eq!(VlcSpacingToken::try_from(3), Ok(VlcSpacingToken::Large));
        assert!(matches!(VlcSpacingToken::try_from(42), Err(VlcError::InvalidArg(_))));
        assert_eq!(resolve_spacing_value(VLC_SPACING_TOKEN_NONE), None);
        assert_eq!(resolve_spacing_value(VLC_SPACING_TOKEN_LARGE), Some(16.0));
    }
}
