//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCStackView.h`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/views/VLCStackView.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (upstream macOS interface module; MediaStrike
//!   port preserves LGPL-2.1-or-later / GPL-2.0-or-later provenance).
//!
//! `VLCStackView` subclasses AppKit's `NSStackView` and exposes two
//! Interface-Builder-inspectable token properties (`spacingToken` and
//! `edgeInsetsToken`) that map semantic `VLCSpacingToken` values onto
//! stack inter-item `spacing` and uniform `edgeInsets`.

use std::fmt;

use crate::prelude::{VlcError, VlcResult};

/// Default `VLCSpacingTokenNone` raw `NSInteger` value (no override).
pub const VLC_SPACING_TOKEN_NONE: isize = 0;
/// `VLCSpacingTokenSmall` raw `NSInteger` value (`VLCUIUnits.smallSpacing`, 4 pt).
pub const VLC_SPACING_TOKEN_SMALL: isize = 1;
/// `VLCSpacingTokenMedium` raw `NSInteger` value (`VLCUIUnits.mediumSpacing`, 8 pt).
pub const VLC_SPACING_TOKEN_MEDIUM: isize = 2;
/// `VLCSpacingTokenLarge` raw `NSInteger` value (`VLCUIUnits.largeSpacing`, 16 pt).
pub const VLC_SPACING_TOKEN_LARGE: isize = 3;

/// Point values corresponding to `VLCUIUnits` spacing tokens.
pub const VLC_UI_SMALL_SPACING_PT: f64 = 4.0;
pub const VLC_UI_MEDIUM_SPACING_PT: f64 = 8.0;
pub const VLC_UI_LARGE_SPACING_PT: f64 = 16.0;

/// Semantic spacing token (`VLCSpacingToken`) used by [`VlcStackView`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(isize)]
pub enum VlcSpacingToken {
    #[default]
    None = VLC_SPACING_TOKEN_NONE,
    Small = VLC_SPACING_TOKEN_SMALL,
    Medium = VLC_SPACING_TOKEN_MEDIUM,
    Large = VLC_SPACING_TOKEN_LARGE,
}

impl VlcSpacingToken {
    /// Converts a raw `NSInteger` (`isize`) token value to a [`VlcSpacingToken`].
    pub const fn from_raw(raw: isize) -> Option<Self> {
        match raw {
            VLC_SPACING_TOKEN_NONE => Some(Self::None),
            VLC_SPACING_TOKEN_SMALL => Some(Self::Small),
            VLC_SPACING_TOKEN_MEDIUM => Some(Self::Medium),
            VLC_SPACING_TOKEN_LARGE => Some(Self::Large),
            _ => None,
        }
    }

    /// Returns the raw `NSInteger` discriminant of this token.
    pub const fn as_raw(self) -> isize {
        self as isize
    }

    /// Resolves this token to a point value in Cocoa layout coordinates.
    ///
    /// Returns `None` for [`VlcSpacingToken::None`], matching upstream's guard
    /// where `VLCSpacingTokenNone` leaves existing spacing/insets intact.
    pub const fn spacing_pt(self) -> Option<f64> {
        match self {
            Self::None => None,
            Self::Small => Some(VLC_UI_SMALL_SPACING_PT),
            Self::Medium => Some(VLC_UI_MEDIUM_SPACING_PT),
            Self::Large => Some(VLC_UI_LARGE_SPACING_PT),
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
    /// Equivalent to `NSEdgeInsetsMake(top, left, bottom, right)`.
    pub const fn new(top: f64, left: f64, bottom: f64, right: f64) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
        }
    }

    /// Constructs uniform edge insets across all four sides.
    pub const fn uniform(value: f64) -> Self {
        Self {
            top: value,
            left: value,
            bottom: value,
            right: value,
        }
    }
}

/// Layout axis for the underlying `NSStackView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum StackViewOrientation {
    #[default]
    Horizontal,
    Vertical,
}

/// Pure-Rust representation of `VLCStackView : NSStackView`.
///
/// Mirrors the two `IBInspectable` `NSInteger` properties declared in
/// `modules/gui/macosx/views/VLCStackView.h`:
/// - `spacingToken`
/// - `edgeInsetsToken`
#[derive(Debug, Clone, PartialEq)]
pub struct VlcStackView {
    spacing_token: isize,
    edge_insets_token: isize,
    spacing: f64,
    edge_insets: EdgeInsets,
    orientation: StackViewOrientation,
}

impl Default for VlcStackView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcStackView {
    /// Creates a new `VlcStackView` with `VLCSpacingTokenNone` and zero spacing/insets.
    pub const fn new() -> Self {
        Self {
            spacing_token: VLC_SPACING_TOKEN_NONE,
            edge_insets_token: VLC_SPACING_TOKEN_NONE,
            spacing: 0.0,
            edge_insets: EdgeInsets::uniform(0.0),
            orientation: StackViewOrientation::Horizontal,
        }
    }

    /// Creates a `VlcStackView` initialized with raw `spacingToken` and
    /// `edgeInsetsToken` values and immediately applies them as `awakeFromNib` does.
    pub fn with_tokens(spacing_token: isize, edge_insets_token: isize) -> Self {
        let mut view = Self {
            spacing_token,
            edge_insets_token,
            ..Self::new()
        };
        view.awake_from_nib();
        view
    }

    /// Mirrors `- (void)awakeFromNib` by applying configured spacing and edge-inset tokens.
    pub fn awake_from_nib(&mut self) {
        self.apply_spacing_token();
        self.apply_edge_insets_token();
    }

    /// Returns the raw `spacingToken` (`@property (nonatomic) IBInspectable NSInteger spacingToken`).
    pub const fn spacing_token(&self) -> isize {
        self.spacing_token
    }

    /// Sets `spacingToken` and applies the resolved spacing value to the stack view.
    ///
    /// Matches Objective-C setter behavior: `VLCSpacingTokenNone` (`0`) and
    /// unrecognized token integers store the token value and leave `spacing` untouched.
    pub fn set_spacing_token(&mut self, spacing_token: isize) {
        self.spacing_token = spacing_token;
        self.apply_spacing_token();
    }

    /// Strictly validates and sets `spacingToken`, returning `VlcError::InvalidArg`
    /// for unrecognized token values.
    pub fn try_set_spacing_token(&mut self, spacing_token: isize) -> VlcResult<()> {
        let _ = VlcSpacingToken::try_from(spacing_token)?;
        self.set_spacing_token(spacing_token);
        Ok(())
    }

    /// Returns the raw `edgeInsetsToken` (`@property (nonatomic) IBInspectable NSInteger edgeInsetsToken`).
    pub const fn edge_insets_token(&self) -> isize {
        self.edge_insets_token
    }

    /// Sets `edgeInsetsToken` and applies uniform `edge_insets` to the stack view.
    ///
    /// Matches Objective-C setter behavior: `VLCSpacingTokenNone` (`0`) and
    /// unrecognized token integers store the token value and leave `edge_insets` untouched.
    pub fn set_edge_insets_token(&mut self, edge_insets_token: isize) {
        self.edge_insets_token = edge_insets_token;
        self.apply_edge_insets_token();
    }

    /// Strictly validates and sets `edgeInsetsToken`, returning `VlcError::InvalidArg`
    /// for unrecognized token values.
    pub fn try_set_edge_insets_token(&mut self, edge_insets_token: isize) -> VlcResult<()> {
        let _ = VlcSpacingToken::try_from(edge_insets_token)?;
        self.set_edge_insets_token(edge_insets_token);
        Ok(())
    }

    /// Applies the current `spacing_token` to `self.spacing` if it resolves to a unit size.
    pub fn apply_spacing_token(&mut self) {
        if let Some(value) = VlcSpacingToken::from_raw(self.spacing_token).and_then(|t| t.spacing_pt())
        {
            self.spacing = value;
        }
    }

    /// Applies the current `edge_insets_token` uniformly to `self.edge_insets` if it resolves.
    pub fn apply_edge_insets_token(&mut self) {
        if let Some(value) =
            VlcSpacingToken::from_raw(self.edge_insets_token).and_then(|t| t.spacing_pt())
        {
            self.edge_insets = EdgeInsets::uniform(value);
        }
    }

    /// Current stack inter-item spacing (`NSStackView.spacing`).
    pub const fn spacing(&self) -> f64 {
        self.spacing
    }

    /// Sets stack inter-item spacing directly (`NSStackView.spacing`).
    pub fn set_spacing(&mut self, spacing: f64) {
        self.spacing = spacing;
    }

    /// Current stack edge insets (`NSStackView.edgeInsets`).
    pub const fn edge_insets(&self) -> EdgeInsets {
        self.edge_insets
    }

    /// Sets stack edge insets directly (`NSStackView.edgeInsets`).
    pub fn set_edge_insets(&mut self, edge_insets: EdgeInsets) {
        self.edge_insets = edge_insets;
    }

    /// Current stack orientation (`NSStackView.orientation`).
    pub const fn orientation(&self) -> StackViewOrientation {
        self.orientation
    }

    /// Sets stack orientation (`NSStackView.orientation`).
    pub fn set_orientation(&mut self, orientation: StackViewOrientation) {
        self.orientation = orientation;
    }
}

impl fmt::Display for VlcSpacingToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => f.write_str("none"),
            Self::Small => f.write_str("small"),
            Self::Medium => f.write_str("medium"),
            Self::Large => f.write_str("large"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_spacing_token_mapping() {
        assert_eq!(VlcSpacingToken::from_raw(VLC_SPACING_TOKEN_NONE), Some(VlcSpacingToken::None));
        assert_eq!(VlcSpacingToken::from_raw(VLC_SPACING_TOKEN_SMALL), Some(VlcSpacingToken::Small));
        assert_eq!(VlcSpacingToken::from_raw(VLC_SPACING_TOKEN_MEDIUM), Some(VlcSpacingToken::Medium));
        assert_eq!(VlcSpacingToken::from_raw(VLC_SPACING_TOKEN_LARGE), Some(VlcSpacingToken::Large));
        assert_eq!(VlcSpacingToken::from_raw(99), None);

        assert_eq!(VlcSpacingToken::None.spacing_pt(), None);
        assert_eq!(VlcSpacingToken::Small.spacing_pt(), Some(4.0));
        assert_eq!(VlcSpacingToken::Medium.spacing_pt(), Some(8.0));
        assert_eq!(VlcSpacingToken::Large.spacing_pt(), Some(16.0));
    }

    #[test]
    fn test_setters_apply_tokens() {
        let mut stack = VlcStackView::new();
        assert_eq!(stack.spacing_token(), VLC_SPACING_TOKEN_NONE);
        assert_eq!(stack.edge_insets_token(), VLC_SPACING_TOKEN_NONE);
        assert_eq!(stack.spacing(), 0.0);
        assert_eq!(stack.edge_insets(), EdgeInsets::uniform(0.0));

        stack.set_spacing_token(VLC_SPACING_TOKEN_MEDIUM);
        assert_eq!(stack.spacing_token(), VLC_SPACING_TOKEN_MEDIUM);
        assert_eq!(stack.spacing(), 8.0);

        stack.set_edge_insets_token(VLC_SPACING_TOKEN_LARGE);
        assert_eq!(stack.edge_insets_token(), VLC_SPACING_TOKEN_LARGE);
        assert_eq!(stack.edge_insets(), EdgeInsets::new(16.0, 16.0, 16.0, 16.0));
    }

    #[test]
    fn test_none_and_unknown_tokens_preserve_existing_layout() {
        let mut stack = VlcStackView::new();
        stack.set_spacing(12.0);
        stack.set_edge_insets(EdgeInsets::new(2.0, 4.0, 6.0, 8.0));

        stack.set_spacing_token(VLC_SPACING_TOKEN_NONE);
        stack.set_edge_insets_token(-42);

        assert_eq!(stack.spacing_token(), VLC_SPACING_TOKEN_NONE);
        assert_eq!(stack.edge_insets_token(), -42);
        assert_eq!(stack.spacing(), 12.0);
        assert_eq!(stack.edge_insets(), EdgeInsets::new(2.0, 4.0, 6.0, 8.0));
    }

    #[test]
    fn test_with_tokens_and_strict_validation() {
        let mut stack = VlcStackView::with_tokens(VLC_SPACING_TOKEN_SMALL, VLC_SPACING_TOKEN_MEDIUM);
        assert_eq!(stack.spacing(), 4.0);
        assert_eq!(stack.edge_insets(), EdgeInsets::uniform(8.0));

        assert!(stack.try_set_spacing_token(VLC_SPACING_TOKEN_LARGE).is_ok());
        assert_eq!(stack.spacing(), 16.0);

        let err = stack.try_set_edge_insets_token(7).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
        assert_eq!(stack.edge_insets(), EdgeInsets::uniform(8.0));
    }
}
