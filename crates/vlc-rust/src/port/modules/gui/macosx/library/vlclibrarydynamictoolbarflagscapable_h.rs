//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryDynamicToolbarFlagsCapable.h`.
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2025 VLC authors and VideoLAN (Author: Claudio Cambra)
//! - Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!   / LGPL-2.1-or-later compatibility per upstream VLC module headers.
//!
//! Defines the capability protocol (`VLCLibraryDynamicToolbarFlagsCapable`) for
//! macOS library segment view controllers whose desired toolbar item set depends
//! on transient UI state (such as an overlay being presented) rather than only
//! the static segment configuration.

#[allow(unused_imports)]
use crate::prelude::*;

use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, BitXor, BitXorAssign, Not};

/// Bitmask of toolbar items displayed by the macOS library window.
///
/// Mirrors `VLCLibraryWindowToolbarDisplayFlags` (`NS_OPTIONS(NSUInteger, ...)`)
/// referenced by `VLCLibraryDynamicToolbarFlagsCapable.h`.
#[derive(Copy, Clone, Debug, Default, Eq, PartialEq, Hash)]
#[repr(transparent)]
pub struct VlcLibraryWindowToolbarDisplayFlags(pub usize);

/// Upstream Objective-C type name alias for `VlcLibraryWindowToolbarDisplayFlags`.
pub type VLCLibraryWindowToolbarDisplayFlags = VlcLibraryWindowToolbarDisplayFlags;

impl VlcLibraryWindowToolbarDisplayFlags {
    /// No toolbar items displayed.
    pub const NONE: Self = Self(0);
    /// `VLCLibraryWindowToolbarDisplayFlagNavigationButtons` (`1 << 0`).
    pub const NAVIGATION_BUTTONS: Self = Self(1 << 0);
    /// `VLCLibraryWindowToolbarDisplayFlagToggleViewModeSegmentButton` (`1 << 1`).
    pub const TOGGLE_VIEW_MODE_SEGMENT_BUTTON: Self = Self(1 << 1);
    /// `VLCLibraryWindowToolbarDisplayFlagSortOrderButton` (`1 << 2`).
    pub const SORT_ORDER_BUTTON: Self = Self(1 << 2);
    /// `VLCLibraryWindowToolbarDisplayFlagLibrarySearchBar` (`1 << 3`).
    pub const LIBRARY_SEARCH_BAR: Self = Self(1 << 3);
    /// `VLCLibraryWindowToolbarDisplayFlagClearHistoryButton` (`1 << 4`).
    pub const CLEAR_HISTORY_BUTTON: Self = Self(1 << 4);
    /// `VLCLibraryWindowToolbarDisplayFlagBackButton` (`1 << 5`).
    pub const BACK_BUTTON: Self = Self(1 << 5);
    /// Mask containing all defined toolbar display flags.
    pub const ALL: Self = Self(
        Self::NAVIGATION_BUTTONS.0
            | Self::TOGGLE_VIEW_MODE_SEGMENT_BUTTON.0
            | Self::SORT_ORDER_BUTTON.0
            | Self::LIBRARY_SEARCH_BAR.0
            | Self::CLEAR_HISTORY_BUTTON.0
            | Self::BACK_BUTTON.0,
    );

    /// Creates an empty flag set (`0`).
    pub const fn empty() -> Self {
        Self::NONE
    }

    /// Returns the raw integer bit representation.
    pub const fn bits(self) -> usize {
        self.0
    }

    /// Constructs flags from a raw bitmask, preserving only known bits.
    pub const fn from_bits_truncate(bits: usize) -> Self {
        Self(bits & Self::ALL.0)
    }

    /// Returns `true` if no flags are set.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Returns `true` if all bits in `other` are present in `self`.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    /// Returns `true` if any bit in `other` is also present in `self`.
    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }

    /// Returns the union (`self | other`) of two flag sets.
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Returns the intersection (`self & other`) of two flag sets.
    pub const fn intersection(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    /// Returns the difference (`self & !other`) of two flag sets.
    pub const fn difference(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    /// Inserts all flags from `other` into `self`.
    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    /// Removes all flags in `other` from `self`.
    pub fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }
}

impl BitOr for VlcLibraryWindowToolbarDisplayFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for VlcLibraryWindowToolbarDisplayFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for VlcLibraryWindowToolbarDisplayFlags {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for VlcLibraryWindowToolbarDisplayFlags {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

impl BitXor for VlcLibraryWindowToolbarDisplayFlags {
    type Output = Self;

    fn bitxor(self, rhs: Self) -> Self::Output {
        Self(self.0 ^ rhs.0)
    }
}

impl BitXorAssign for VlcLibraryWindowToolbarDisplayFlags {
    fn bitxor_assign(&mut self, rhs: Self) {
        self.0 ^= rhs.0;
    }
}

impl Not for VlcLibraryWindowToolbarDisplayFlags {
    type Output = Self;

    fn not(self) -> Self::Output {
        Self(Self::ALL.0 & !self.0)
    }
}

/// Capability for segment view controllers whose desired toolbar item set
/// depends on transient UI state (e.g. an overlay being presented), not just
/// the static segment configuration.
///
/// Mirrors `@protocol VLCLibraryDynamicToolbarFlagsCapable`.
///
/// The window reads [`toolbar_display_flags`](Self::toolbar_display_flags)
/// from any conforming view controller in preference to the segment's static
/// value. Conforming controllers are responsible for notifying the window via
/// `updateToolbarDisplayFlags` when the returned value would change.
pub trait VlcLibraryDynamicToolbarFlagsCapable {
    /// Returns the toolbar display flags currently desired by this controller.
    fn toolbar_display_flags(&self) -> VlcLibraryWindowToolbarDisplayFlags;
}

/// Window-side notification interface paired with [`VlcLibraryDynamicToolbarFlagsCapable`].
///
/// Conforming controllers call [`update_toolbar_display_flags`](Self::update_toolbar_display_flags)
/// on the window when the value returned by `toolbar_display_flags` changes.
pub trait VlcLibraryDynamicToolbarUpdateTarget {
    /// Refreshes toolbar item visibility on the target window.
    fn update_toolbar_display_flags(&mut self);
}

/// Resolves the active toolbar display flags for a window segment.
///
/// When `dynamic_controller` conforms to [`VlcLibraryDynamicToolbarFlagsCapable`],
/// its `toolbar_display_flags()` takes precedence over `static_segment_flags`.
pub fn resolve_toolbar_display_flags(
    dynamic_controller: Option<&dyn VlcLibraryDynamicToolbarFlagsCapable>,
    static_segment_flags: VlcLibraryWindowToolbarDisplayFlags,
) -> VlcLibraryWindowToolbarDisplayFlags {
    match dynamic_controller {
        Some(controller) => controller.toolbar_display_flags(),
        None => static_segment_flags,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockSegmentController {
        overlay_presented: bool,
        base_flags: VlcLibraryWindowToolbarDisplayFlags,
        overlay_flags: VlcLibraryWindowToolbarDisplayFlags,
    }

    impl MockSegmentController {
        fn set_overlay_presented(
            &mut self,
            presented: bool,
            window: &mut dyn VlcLibraryDynamicToolbarUpdateTarget,
        ) {
            if self.overlay_presented != presented {
                self.overlay_presented = presented;
                window.update_toolbar_display_flags();
            }
        }
    }

    impl VlcLibraryDynamicToolbarFlagsCapable for MockSegmentController {
        fn toolbar_display_flags(&self) -> VlcLibraryWindowToolbarDisplayFlags {
            if self.overlay_presented {
                self.overlay_flags
            } else {
                self.base_flags
            }
        }
    }

    struct MockWindow {
        update_count: usize,
        applied_flags: VlcLibraryWindowToolbarDisplayFlags,
    }

    impl VlcLibraryDynamicToolbarUpdateTarget for MockWindow {
        fn update_toolbar_display_flags(&mut self) {
            self.update_count += 1;
        }
    }

    #[test]
    fn flag_constants_and_truncation_match_upstream() {
        assert_eq!(VlcLibraryWindowToolbarDisplayFlags::NONE.bits(), 0);
        assert_eq!(VlcLibraryWindowToolbarDisplayFlags::NAVIGATION_BUTTONS.bits(), 1 << 0);
        assert_eq!(
            VlcLibraryWindowToolbarDisplayFlags::TOGGLE_VIEW_MODE_SEGMENT_BUTTON.bits(),
            1 << 1
        );
        assert_eq!(VlcLibraryWindowToolbarDisplayFlags::SORT_ORDER_BUTTON.bits(), 1 << 2);
        assert_eq!(VlcLibraryWindowToolbarDisplayFlags::LIBRARY_SEARCH_BAR.bits(), 1 << 3);
        assert_eq!(VlcLibraryWindowToolbarDisplayFlags::CLEAR_HISTORY_BUTTON.bits(), 1 << 4);
        assert_eq!(VlcLibraryWindowToolbarDisplayFlags::BACK_BUTTON.bits(), 1 << 5);
        assert_eq!(VlcLibraryWindowToolbarDisplayFlags::ALL.bits(), 0b11_1111);

        let truncated = VlcLibraryWindowToolbarDisplayFlags::from_bits_truncate(usize::MAX);
        assert_eq!(truncated, VlcLibraryWindowToolbarDisplayFlags::ALL);
    }

    #[test]
    fn flag_bitwise_operations_work_correctly() {
        let mut flags = VlcLibraryWindowToolbarDisplayFlags::NAVIGATION_BUTTONS
            | VlcLibraryWindowToolbarDisplayFlags::LIBRARY_SEARCH_BAR;

        assert!(flags.contains(VlcLibraryWindowToolbarDisplayFlags::NAVIGATION_BUTTONS));
        assert!(flags.contains(VlcLibraryWindowToolbarDisplayFlags::LIBRARY_SEARCH_BAR));
        assert!(!flags.contains(VlcLibraryWindowToolbarDisplayFlags::BACK_BUTTON));
        assert!(flags.intersects(VlcLibraryWindowToolbarDisplayFlags::LIBRARY_SEARCH_BAR));

        flags.insert(VlcLibraryWindowToolbarDisplayFlags::SORT_ORDER_BUTTON);
        assert!(flags.contains(VlcLibraryWindowToolbarDisplayFlags::SORT_ORDER_BUTTON));

        flags.remove(VlcLibraryWindowToolbarDisplayFlags::NAVIGATION_BUTTONS);
        assert!(!flags.contains(VlcLibraryWindowToolbarDisplayFlags::NAVIGATION_BUTTONS));

        let inverted = !VlcLibraryWindowToolbarDisplayFlags::BACK_BUTTON;
        assert!(!inverted.contains(VlcLibraryWindowToolbarDisplayFlags::BACK_BUTTON));
        assert!(inverted.contains(VlcLibraryWindowToolbarDisplayFlags::CLEAR_HISTORY_BUTTON));
    }

    #[test]
    fn dynamic_controller_takes_precedence_over_static_segment_flags() {
        let static_flags = VlcLibraryWindowToolbarDisplayFlags::NAVIGATION_BUTTONS
            | VlcLibraryWindowToolbarDisplayFlags::TOGGLE_VIEW_MODE_SEGMENT_BUTTON
            | VlcLibraryWindowToolbarDisplayFlags::SORT_ORDER_BUTTON
            | VlcLibraryWindowToolbarDisplayFlags::LIBRARY_SEARCH_BAR;

        let controller = MockSegmentController {
            overlay_presented: true,
            base_flags: static_flags,
            overlay_flags: VlcLibraryWindowToolbarDisplayFlags::BACK_BUTTON,
        };

        assert_eq!(
            resolve_toolbar_display_flags(Some(&controller), static_flags),
            VlcLibraryWindowToolbarDisplayFlags::BACK_BUTTON
        );
        assert_eq!(
            resolve_toolbar_display_flags(None, static_flags),
            static_flags
        );
    }

    #[test]
    fn transient_ui_state_change_triggers_window_update() {
        let base_flags = VlcLibraryWindowToolbarDisplayFlags::NAVIGATION_BUTTONS
            | VlcLibraryWindowToolbarDisplayFlags::LIBRARY_SEARCH_BAR;
        let overlay_flags = VlcLibraryWindowToolbarDisplayFlags::BACK_BUTTON;

        let mut controller = MockSegmentController {
            overlay_presented: false,
            base_flags,
            overlay_flags,
        };
        let mut window = MockWindow {
            update_count: 0,
            applied_flags: VlcLibraryWindowToolbarDisplayFlags::empty(),
        };

        window.applied_flags = resolve_toolbar_display_flags(Some(&controller), base_flags);
        assert_eq!(window.applied_flags, base_flags);
        assert_eq!(window.update_count, 0);

        controller.set_overlay_presented(true, &mut window);
        window.applied_flags = resolve_toolbar_display_flags(Some(&controller), base_flags);
        assert_eq!(window.update_count, 1);
        assert_eq!(window.applied_flags, overlay_flags);

        // Idempotent state change does not emit redundant updates.
        controller.set_overlay_presented(true, &mut window);
        assert_eq!(window.update_count, 1);
    }
}
