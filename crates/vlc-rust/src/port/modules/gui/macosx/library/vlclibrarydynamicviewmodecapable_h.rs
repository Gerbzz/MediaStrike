//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryDynamicViewModeCapable.h`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/macosx/library/VLCLibraryDynamicViewModeCapable.h` (~37 LOC)
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! In upstream macOS UI code, `VLCLibraryDynamicViewModeCapable` defines a
//! capability protocol for segment view controllers whose desired
//! `VLCLibraryViewModeSegment` depends on transient UI state (such as an
//! overlay being presented).

use std::fmt;

use crate::prelude::*;

/// Segment view mode matching `VLCLibraryViewModeSegment` from
/// `modules/gui/macosx/library/VLCLibraryWindow.h`.
#[repr(isize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum VlcLibraryViewModeSegment {
    /// Sentinel lower bound (`VLCLibrarySmallestSentinelViewModeSegment = -1`).
    SmallestSentinel = -1,
    /// Grid collection view mode (`VLCLibraryGridViewModeSegment = 0`).
    #[default]
    Grid = 0,
    /// List / table view mode (`VLCLibraryListViewModeSegment = 1`).
    List = 1,
    /// Sentinel upper bound (`VLCLibraryLargestSentinelViewModeSegment = 2`).
    LargestSentinel = 2,
}

impl VlcLibraryViewModeSegment {
    /// Converts a raw `NSInteger` (`isize`) segment index into a [`VlcLibraryViewModeSegment`].
    pub const fn from_raw(raw: isize) -> VlcResult<Self> {
        match raw {
            -1 => Ok(Self::SmallestSentinel),
            0 => Ok(Self::Grid),
            1 => Ok(Self::List),
            2 => Ok(Self::LargestSentinel),
            _ => Err(VlcError::InvalidArg(String::new())),
        }
    }

    /// Returns the raw `NSInteger` (`isize`) discriminant for this segment.
    pub const fn to_raw(self) -> isize {
        self as isize
    }

    /// Returns `true` if this value is one of the range-checking sentinel variants.
    pub const fn is_sentinel(self) -> bool {
        matches!(self, Self::SmallestSentinel | Self::LargestSentinel)
    }

    /// Returns `true` if this value is an active user-selectable view mode (`Grid` or `List`).
    pub const fn is_valid_mode(self) -> bool {
        matches!(self, Self::Grid | Self::List)
    }

    /// Returns the opposite active view mode (`Grid` <-> `List`), or `None` for sentinels.
    pub const fn toggled(self) -> Option<Self> {
        match self {
            Self::Grid => Some(Self::List),
            Self::List => Some(Self::Grid),
            Self::SmallestSentinel | Self::LargestSentinel => None,
        }
    }
}

impl TryFrom<isize> for VlcLibraryViewModeSegment {
    type Error = VlcError;

    fn try_from(value: isize) -> VlcResult<Self> {
        match value {
            -1 => Ok(Self::SmallestSentinel),
            0 => Ok(Self::Grid),
            1 => Ok(Self::List),
            2 => Ok(Self::LargestSentinel),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid VLCLibraryViewModeSegment value: {value}"
            ))),
        }
    }
}

impl From<VlcLibraryViewModeSegment> for isize {
    fn from(segment: VlcLibraryViewModeSegment) -> Self {
        segment.to_raw()
    }
}

impl fmt::Display for VlcLibraryViewModeSegment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SmallestSentinel => f.write_str("SmallestSentinel"),
            Self::Grid => f.write_str("Grid"),
            Self::List => f.write_str("List"),
            Self::LargestSentinel => f.write_str("LargestSentinel"),
        }
    }
}

/// Capability for segment view controllers whose desired view mode
/// depends on transient UI state (e.g. an overlay being presented).
///
/// Mirrors Objective-C `@protocol VLCLibraryDynamicViewModeCapable`:
/// `@property (readwrite) VLCLibraryViewModeSegment viewMode;`
pub trait VlcLibraryDynamicViewModeCapable {
    /// Returns the controller's current effective view mode (`-viewMode`).
    fn view_mode(&self) -> VlcLibraryViewModeSegment;

    /// Sets the controller's view mode (`-setViewMode:`).
    fn set_view_mode(&mut self, view_mode: VlcLibraryViewModeSegment);
}

/// Pure-Rust state holder implementing [`VlcLibraryDynamicViewModeCapable`].
///
/// Tracks the controller's active `view_mode`, an optional transient override
/// (for example while an overlay is presented), and the saved base mode so it
/// can be restored cleanly when transient UI state ends.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DynamicViewModeState {
    view_mode: VlcLibraryViewModeSegment,
    saved_base_mode: Option<VlcLibraryViewModeSegment>,
}

impl DynamicViewModeState {
    /// Creates a new state holder initialized to the given [`VlcLibraryViewModeSegment`].
    pub const fn new(view_mode: VlcLibraryViewModeSegment) -> Self {
        Self {
            view_mode,
            saved_base_mode: None,
        }
    }

    /// Creates a validated state holder, rejecting sentinel values.
    pub fn try_new(view_mode: VlcLibraryViewModeSegment) -> VlcResult<Self> {
        if !view_mode.is_valid_mode() {
            return Err(VlcError::InvalidArg(format!(
                "cannot initialize dynamic view mode with sentinel: {view_mode}"
            )));
        }
        Ok(Self::new(view_mode))
    }

    /// Returns `true` when a transient view mode override (e.g., overlay) is active.
    pub const fn has_transient_override(&self) -> bool {
        self.saved_base_mode.is_some()
    }

    /// Returns the preserved base view mode if a transient override is active.
    pub const fn saved_base_mode(&self) -> Option<VlcLibraryViewModeSegment> {
        self.saved_base_mode
    }

    /// Sets `view_mode` after verifying it is a valid active mode (not a sentinel).
    pub fn try_set_view_mode(&mut self, view_mode: VlcLibraryViewModeSegment) -> VlcResult<()> {
        if !view_mode.is_valid_mode() {
            return Err(VlcError::InvalidArg(format!(
                "cannot assign sentinel view mode: {view_mode}"
            )));
        }
        self.set_view_mode(view_mode);
        Ok(())
    }

    /// Applies a transient view mode (e.g. when presenting an overlay), preserving
    /// the original base mode if one is not already saved.
    pub fn push_transient_view_mode(
        &mut self,
        transient_mode: VlcLibraryViewModeSegment,
    ) -> VlcResult<()> {
        if !transient_mode.is_valid_mode() {
            return Err(VlcError::InvalidArg(format!(
                "invalid transient view mode: {transient_mode}"
            )));
        }
        if self.saved_base_mode.is_none() {
            self.saved_base_mode = Some(self.view_mode);
        }
        self.view_mode = transient_mode;
        Ok(())
    }

    /// Restores the base view mode saved prior to a transient override, returning
    /// the restored mode if an override was active.
    pub fn pop_transient_view_mode(&mut self) -> Option<VlcLibraryViewModeSegment> {
        let restored = self.saved_base_mode.take()?;
        self.view_mode = restored;
        Some(restored)
    }
}

impl VlcLibraryDynamicViewModeCapable for DynamicViewModeState {
    fn view_mode(&self) -> VlcLibraryViewModeSegment {
        self.view_mode
    }

    fn set_view_mode(&mut self, view_mode: VlcLibraryViewModeSegment) {
        self.view_mode = view_mode;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_mode_segment_raw_values_and_sentinels() {
        assert_eq!(VlcLibraryViewModeSegment::SmallestSentinel.to_raw(), -1);
        assert_eq!(VlcLibraryViewModeSegment::Grid.to_raw(), 0);
        assert_eq!(VlcLibraryViewModeSegment::List.to_raw(), 1);
        assert_eq!(VlcLibraryViewModeSegment::LargestSentinel.to_raw(), 2);

        assert_eq!(
            VlcLibraryViewModeSegment::try_from(-1),
            Ok(VlcLibraryViewModeSegment::SmallestSentinel)
        );
        assert_eq!(
            VlcLibraryViewModeSegment::try_from(0),
            Ok(VlcLibraryViewModeSegment::Grid)
        );
        assert_eq!(
            VlcLibraryViewModeSegment::try_from(1),
            Ok(VlcLibraryViewModeSegment::List)
        );
        assert_eq!(
            VlcLibraryViewModeSegment::try_from(2),
            Ok(VlcLibraryViewModeSegment::LargestSentinel)
        );
        assert!(matches!(
            VlcLibraryViewModeSegment::try_from(99),
            Err(VlcError::InvalidArg(_))
        ));

        assert!(VlcLibraryViewModeSegment::SmallestSentinel.is_sentinel());
        assert!(VlcLibraryViewModeSegment::LargestSentinel.is_sentinel());
        assert!(!VlcLibraryViewModeSegment::Grid.is_sentinel());
        assert!(VlcLibraryViewModeSegment::Grid.is_valid_mode());
        assert!(VlcLibraryViewModeSegment::List.is_valid_mode());
        assert_eq!(
            VlcLibraryViewModeSegment::Grid.toggled(),
            Some(VlcLibraryViewModeSegment::List)
        );
        assert_eq!(VlcLibraryViewModeSegment::SmallestSentinel.toggled(), None);
    }

    #[test]
    fn trait_get_and_set_view_mode_via_dyn_object() {
        let mut state = DynamicViewModeState::default();
        let capable: &mut dyn VlcLibraryDynamicViewModeCapable = &mut state;

        assert_eq!(capable.view_mode(), VlcLibraryViewModeSegment::Grid);
        capable.set_view_mode(VlcLibraryViewModeSegment::List);
        assert_eq!(capable.view_mode(), VlcLibraryViewModeSegment::List);
    }

    #[test]
    fn checked_view_mode_rejects_sentinels() {
        assert!(matches!(
            DynamicViewModeState::try_new(VlcLibraryViewModeSegment::SmallestSentinel),
            Err(VlcError::InvalidArg(_))
        ));

        let mut state = DynamicViewModeState::try_new(VlcLibraryViewModeSegment::Grid)
            .expect("Grid is a valid initial view mode");
        assert!(matches!(
            state.try_set_view_mode(VlcLibraryViewModeSegment::LargestSentinel),
            Err(VlcError::InvalidArg(_))
        ));
        assert_eq!(state.view_mode(), VlcLibraryViewModeSegment::Grid);

        state
            .try_set_view_mode(VlcLibraryViewModeSegment::List)
            .expect("List is a valid active view mode");
        assert_eq!(state.view_mode(), VlcLibraryViewModeSegment::List);
    }

    #[test]
    fn transient_overlay_state_overrides_and_restores_view_mode() {
        let mut state = DynamicViewModeState::new(VlcLibraryViewModeSegment::Grid);
        assert!(!state.has_transient_override());
        assert_eq!(state.pop_transient_view_mode(), None);

        state
            .push_transient_view_mode(VlcLibraryViewModeSegment::List)
            .expect("overlay view mode should apply");
        assert!(state.has_transient_override());
        assert_eq!(state.saved_base_mode(), Some(VlcLibraryViewModeSegment::Grid));
        assert_eq!(state.view_mode(), VlcLibraryViewModeSegment::List);

        // Nested transient updates keep the original base mode intact.
        state
            .push_transient_view_mode(VlcLibraryViewModeSegment::Grid)
            .expect("nested transient update should succeed");
        assert_eq!(state.saved_base_mode(), Some(VlcLibraryViewModeSegment::Grid));
        assert_eq!(state.view_mode(), VlcLibraryViewModeSegment::Grid);

        let restored = state.pop_transient_view_mode();
        assert_eq!(restored, Some(VlcLibraryViewModeSegment::Grid));
        assert!(!state.has_transient_override());
        assert_eq!(state.view_mode(), VlcLibraryViewModeSegment::Grid);
    }
}
