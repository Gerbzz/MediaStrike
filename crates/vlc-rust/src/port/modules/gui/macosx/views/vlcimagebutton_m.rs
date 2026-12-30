//! Pure-Rust port of `modules/gui/macosx/views/VLCImageButton.m` from `videolan/vlc`.
//!
//! Upstream provenance:
//! - Path: `modules/gui/macosx/views/VLCImageButton.m` (and `VLCImageButton.h`)
//! - Copyright (C) 2017 VLC authors and VideoLAN
//! - Authors: Cameron Mozie, Marvin Scholz
//! - License: GPL-2.0-or-later (GNU General Public License, version 2 or later)

#[allow(unused_imports)]
use crate::prelude::*;

/// AppKit `NSCellStyleMask` bitmask equivalent used by `NSButtonCell` in `VLCImageButton.m`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CellStyleMask(pub u32);

/// Equivalent to Cocoa `NSNoCellMask` (`0`).
pub const NS_NO_CELL_MASK: CellStyleMask = CellStyleMask(0);
/// Equivalent to Cocoa `NSContentsCellMask` (`1 << 0`).
pub const NS_CONTENTS_CELL_MASK: CellStyleMask = CellStyleMask(1 << 0);
/// Equivalent to Cocoa `NSPushInCellMask` (`1 << 1`).
pub const NS_PUSH_IN_CELL_MASK: CellStyleMask = CellStyleMask(1 << 1);

impl CellStyleMask {
    /// Returns the raw integer bitmask value.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns `true` if all bits in `other` are present in `self`.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// Pure-Rust representation of the `NSButtonCell` state managed by `VLCImageButton`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ButtonCell {
    highlights_by: CellStyleMask,
    shows_state_by: CellStyleMask,
}

impl ButtonCell {
    /// Creates a new `ButtonCell` with default (`NS_NO_CELL_MASK`) display masks.
    pub const fn new() -> Self {
        Self {
            highlights_by: NS_NO_CELL_MASK,
            shows_state_by: NS_NO_CELL_MASK,
        }
    }

    /// Equivalent to `-[NSButtonCell setHighlightsBy:]`.
    pub fn set_highlights_by(&mut self, mask: CellStyleMask) {
        self.highlights_by = mask;
    }

    /// Returns the cell's highlight style mask (`highlightsBy`).
    pub const fn highlights_by(&self) -> CellStyleMask {
        self.highlights_by
    }

    /// Equivalent to `-[NSButtonCell setShowsStateBy:]`.
    pub fn set_shows_state_by(&mut self, mask: CellStyleMask) {
        self.shows_state_by = mask;
    }

    /// Returns the cell's state-display style mask (`showsStateBy`).
    pub const fn shows_state_by(&self) -> CellStyleMask {
        self.shows_state_by
    }
}

/// Pure-Rust port of `VLCImageButton` (`NSButton` subclass with IBInspectable `toggle`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcImageButton {
    toggle: bool,
    cell: ButtonCell,
}

impl Default for VlcImageButton {
    fn default() -> Self {
        Self::init_with_coder()
    }
}

impl VlcImageButton {
    /// Computes the `showsStateBy` mask for a given `toggle` state.
    const fn shows_state_mask_for_toggle(toggle: bool) -> CellStyleMask {
        if toggle {
            NS_CONTENTS_CELL_MASK
        } else {
            NS_NO_CELL_MASK
        }
    }

    /// Equivalent to `-[VLCImageButton initWithCoder:]`.
    ///
    /// Initializes `toggle` (`_toggle`) to `false` (`NO`).
    pub const fn init_with_coder() -> Self {
        Self {
            toggle: false,
            cell: ButtonCell::new(),
        }
    }

    /// Equivalent to `-[VLCImageButton awakeFromNib]`.
    ///
    /// Configures the cell to highlight with `NSPushInCellMask` and show state
    /// with `NSContentsCellMask` when `toggle` is enabled or `NSNoCellMask` otherwise.
    pub fn awake_from_nib(&mut self) {
        self.cell.set_highlights_by(NS_PUSH_IN_CELL_MASK);
        self.cell
            .set_shows_state_by(Self::shows_state_mask_for_toggle(self.toggle));
    }

    /// Returns whether toggle state display is enabled (`@property toggle`).
    pub const fn toggle(&self) -> bool {
        self.toggle
    }

    /// Equivalent to `-[VLCImageButton setToggle:]`.
    ///
    /// Updates `toggle` and synchronizes the button cell's `showsStateBy` mask.
    pub fn set_toggle(&mut self, toggle: bool) {
        self.toggle = toggle;
        self.cell
            .set_shows_state_by(Self::shows_state_mask_for_toggle(self.toggle));
    }

    /// Returns an immutable reference to the underlying `ButtonCell` (`[self cell]`).
    pub const fn cell(&self) -> &ButtonCell {
        &self.cell
    }

    /// Returns a mutable reference to the underlying `ButtonCell` (`[self cell]`).
    pub fn cell_mut(&mut self) -> &mut ButtonCell {
        &mut self.cell
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_with_coder_defaults_toggle_to_false() {
        let btn = VlcImageButton::init_with_coder();
        assert!(!btn.toggle());
        assert_eq!(btn.cell().highlights_by(), NS_NO_CELL_MASK);
        assert_eq!(btn.cell().shows_state_by(), NS_NO_CELL_MASK);
    }

    #[test]
    fn awake_from_nib_sets_push_in_highlight_and_state_mask() {
        let mut btn = VlcImageButton::init_with_coder();
        btn.awake_from_nib();
        assert_eq!(btn.cell().highlights_by(), NS_PUSH_IN_CELL_MASK);
        assert_eq!(btn.cell().shows_state_by(), NS_NO_CELL_MASK);

        btn.set_toggle(true);
        btn.awake_from_nib();
        assert_eq!(btn.cell().highlights_by(), NS_PUSH_IN_CELL_MASK);
        assert_eq!(btn.cell().shows_state_by(), NS_CONTENTS_CELL_MASK);
    }

    #[test]
    fn set_toggle_updates_cell_shows_state_by() {
        let mut btn = VlcImageButton::default();
        btn.awake_from_nib();

        btn.set_toggle(true);
        assert!(btn.toggle());
        assert_eq!(btn.cell().shows_state_by(), NS_CONTENTS_CELL_MASK);
        assert!(btn.cell().shows_state_by().contains(NS_CONTENTS_CELL_MASK));

        btn.set_toggle(false);
        assert!(!btn.toggle());
        assert_eq!(btn.cell().shows_state_by(), NS_NO_CELL_MASK);
        assert_eq!(btn.cell().highlights_by(), NS_PUSH_IN_CELL_MASK);
    }
}
