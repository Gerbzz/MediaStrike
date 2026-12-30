//! Pure-Rust port of `videolan/vlc` upstream file:
//! `modules/gui/macosx/views/VLCImageButton.h`
//!
//! Original copyright and license:
//! Copyright (C) 2017 VLC authors and VideoLAN
//! Authors: Cameron Mozie <camsw0rld14@gmail.com>
//!          Marvin Scholz <epirat07 at gmail dot com>
//! Licensed under the GNU General Public License v2.0 or later
//! (GPL-2.0-or-later) / compatible with MediaStrike's LGPL-2.1-or-later crate.
//!
//! `VLCImageButton.h` declares `VLCImageButton`, an `NSButton` subclass with an
//! inspectable `toggle` property controlling whether the button latches state
//! visually between clicks or behaves as a momentary image push button.

use std::fmt;

use crate::prelude::*;

/// Tri-state control value mirrored from AppKit's `NSControlStateValue`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i8)]
pub enum NsControlStateValue {
    /// Unchecked / inactive state (`NSControlStateValueOff`).
    #[default]
    Off = 0,
    /// Checked / active state (`NSControlStateValueOn`).
    On = 1,
    /// Indeterminate mixed state (`NSControlStateValueMixed`).
    Mixed = -1,
}

impl NsControlStateValue {
    /// Returns `true` when the control state is `On`.
    pub const fn is_on(self) -> bool {
        matches!(self, Self::On)
    }

    /// Returns the next binary state when toggled (`Off` <-> `On`; `Mixed` -> `On`).
    pub const fn toggled(self) -> Self {
        match self {
            Self::Off | Self::Mixed => Self::On,
            Self::On => Self::Off,
        }
    }
}

/// Bitmask mirrored from AppKit's `NSCellStyleMask` for button highlight and
/// state display behavior (`NSButtonCell.highlightsBy` / `showsStateBy`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct NsCellStyleMask(pub u32);

impl NsCellStyleMask {
    /// No cell styling applied (`NSNoCellMask`).
    pub const NO_CELL_MASK: Self = Self(0);
    /// Display alternate image or title (`NSContentsCellMask`).
    pub const CONTENTS_CELL_MASK: Self = Self(1 << 0);
    /// Draw the button pushed in (`NSPushInCellMask`).
    pub const PUSH_IN_CELL_MASK: Self = Self(1 << 1);
    /// Draw a gray highlight (`NSChangeGrayCellMask`).
    pub const CHANGE_GRAY_CELL_MASK: Self = Self(1 << 2);
    /// Swap background and foreground colors (`NSChangeBackgroundCellMask`).
    pub const CHANGE_BACKGROUND_CELL_MASK: Self = Self(1 << 3);

    /// Returns `true` if no bits are set.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Returns `true` if all bits in `other` are present in `self`.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    /// Combines two style masks.
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// Pure-Rust representation of AppKit's `NSButtonCell` state-display properties.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct NsButtonCell {
    highlights_by: NsCellStyleMask,
    shows_state_by: NsCellStyleMask,
    allows_mixed_state: bool,
}

impl Default for NsButtonCell {
    fn default() -> Self {
        Self::new()
    }
}

impl NsButtonCell {
    /// Creates a button cell configured for push-in highlight with no latched state mask.
    pub const fn new() -> Self {
        Self {
            highlights_by: NsCellStyleMask::PUSH_IN_CELL_MASK,
            shows_state_by: NsCellStyleMask::NO_CELL_MASK,
            allows_mixed_state: false,
        }
    }

    /// Returns the cell mask used when highlighting (`highlightsBy`).
    pub const fn highlights_by(&self) -> NsCellStyleMask {
        self.highlights_by
    }

    /// Sets the cell mask used when highlighting (`setHighlightsBy:`).
    pub fn set_highlights_by(&mut self, mask: NsCellStyleMask) {
        self.highlights_by = mask;
    }

    /// Returns the cell mask used to reflect control state (`showsStateBy`).
    pub const fn shows_state_by(&self) -> NsCellStyleMask {
        self.shows_state_by
    }

    /// Sets the cell mask used to reflect control state (`setShowsStateBy:`).
    pub fn set_shows_state_by(&mut self, mask: NsCellStyleMask) {
        self.shows_state_by = mask;
    }

    /// Returns whether `NsControlStateValue::Mixed` is permitted.
    pub const fn allows_mixed_state(&self) -> bool {
        self.allows_mixed_state
    }

    /// Configures whether `NsControlStateValue::Mixed` is permitted.
    pub fn set_allows_mixed_state(&mut self, allows: bool) {
        self.allows_mixed_state = allows;
    }
}

/// Behavioral contract mirrored from AppKit's `NSButton`.
pub trait NsButton {
    /// Returns the button's primary title string (`title`).
    fn title(&self) -> &str;

    /// Sets the button's primary title string (`setTitle:`).
    fn set_title(&mut self, title: impl Into<String>);

    /// Returns the primary image resource name (`image`), if set.
    fn image_name(&self) -> Option<&str>;

    /// Sets the primary image resource name (`setImage:`).
    fn set_image_name(&mut self, name: Option<String>);

    /// Returns the alternate image resource name (`alternateImage`), if set.
    fn alternate_image_name(&self) -> Option<&str>;

    /// Sets the alternate image resource name (`setAlternateImage:`).
    fn set_alternate_image_name(&mut self, name: Option<String>);

    /// Returns the current button state (`state`).
    fn state(&self) -> NsControlStateValue;

    /// Sets the button state (`setState:`), validating mixed-state support.
    fn set_state(&mut self, state: NsControlStateValue) -> VlcResult<()>;

    /// Returns whether the button is enabled (`isEnabled`).
    fn is_enabled(&self) -> bool;

    /// Sets whether the button is enabled (`setEnabled:`).
    fn set_enabled(&mut self, enabled: bool);

    /// Returns whether the button draws a border (`isBordered`).
    fn is_bordered(&self) -> bool;

    /// Sets whether the button draws a border (`setBordered:`).
    fn set_bordered(&mut self, bordered: bool);

    /// Simulates a user click (`performClick:`), returning the resulting state.
    fn perform_click(&mut self) -> VlcResult<NsControlStateValue>;
}

/// Pure-Rust representation of `@interface VLCImageButton : NSButton`.
///
/// Mirrors the single declared inspectable property `@property (nonatomic) IBInspectable BOOL toggle;`
/// along with its inherited `NSButton` state and `NSButtonCell` display masks.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcImageButton {
    toggle: bool,
    state: NsControlStateValue,
    cell: NsButtonCell,
    title: String,
    image_name: Option<String>,
    alternate_image_name: Option<String>,
    enabled: bool,
    bordered: bool,
    needs_display: bool,
    tag: isize,
}

impl Default for VlcImageButton {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcImageButton {
    /// Creates a new `VlcImageButton` with `toggle = false` (`initWithCoder:` default).
    pub const fn new() -> Self {
        Self {
            toggle: false,
            state: NsControlStateValue::Off,
            cell: NsButtonCell::new(),
            title: String::new(),
            image_name: None,
            alternate_image_name: None,
            enabled: true,
            bordered: false,
            needs_display: false,
            tag: 0,
        }
    }

    /// Creates a `VlcImageButton` with the specified `toggle` mode and synchronized cell mask.
    pub fn with_toggle(toggle: bool) -> Self {
        let mut button = Self::new();
        button.set_toggle(toggle);
        button.needs_display = false;
        button
    }

    /// Synchronizes the backing cell masks after nib/coder loading (`awakeFromNib`).
    pub fn awake_from_nib(&mut self) {
        self.cell.set_highlights_by(NsCellStyleMask::PUSH_IN_CELL_MASK);
        self.sync_shows_state_by();
        self.needs_display = true;
    }

    /// Returns whether the button operates as a latching toggle (`toggle`).
    pub const fn toggle(&self) -> bool {
        self.toggle
    }

    /// Sets whether the button operates as a latching toggle (`setToggle:`),
    /// updating `showsStateBy` on the button cell accordingly.
    pub fn set_toggle(&mut self, toggle: bool) {
        self.toggle = toggle;
        self.sync_shows_state_by();
        if !toggle && self.state == NsControlStateValue::On {
            self.state = NsControlStateValue::Off;
        }
        self.needs_display = true;
    }

    /// Returns a shared reference to the backing `NsButtonCell`.
    pub const fn cell(&self) -> &NsButtonCell {
        &self.cell
    }

    /// Returns a mutable reference to the backing `NsButtonCell`.
    pub fn cell_mut(&mut self) -> &mut NsButtonCell {
        &mut self.cell
    }

    /// Returns the image name that should currently be rendered given `toggle` and `state`.
    pub fn effective_image_name(&self) -> Option<&str> {
        if self.toggle
            && self.state.is_on()
            && self
                .cell
                .shows_state_by()
                .contains(NsCellStyleMask::CONTENTS_CELL_MASK)
        {
            if let Some(alt) = self.alternate_image_name.as_deref() {
                return Some(alt);
            }
        }
        self.image_name.as_deref()
    }

    /// Returns whether the button requires a redraw (`needsDisplay`).
    pub const fn needs_display(&self) -> bool {
        self.needs_display
    }

    /// Marks whether the button requires a redraw (`setNeedsDisplay:`).
    pub fn set_needs_display(&mut self, needs_display: bool) {
        self.needs_display = needs_display;
    }

    /// Returns the integer tag associated with the button (`tag`).
    pub const fn tag(&self) -> isize {
        self.tag
    }

    /// Sets the integer tag associated with the button (`setTag:`).
    pub fn set_tag(&mut self, tag: isize) {
        self.tag = tag;
    }

    fn sync_shows_state_by(&mut self) {
        let mask = if self.toggle {
            NsCellStyleMask::CONTENTS_CELL_MASK
        } else {
            NsCellStyleMask::NO_CELL_MASK
        };
        self.cell.set_shows_state_by(mask);
    }
}

impl NsButton for VlcImageButton {
    fn title(&self) -> &str {
        &self.title
    }

    fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
        self.needs_display = true;
    }

    fn image_name(&self) -> Option<&str> {
        self.image_name.as_deref()
    }

    fn set_image_name(&mut self, name: Option<String>) {
        self.image_name = name;
        self.needs_display = true;
    }

    fn alternate_image_name(&self) -> Option<&str> {
        self.alternate_image_name.as_deref()
    }

    fn set_alternate_image_name(&mut self, name: Option<String>) {
        self.alternate_image_name = name;
        self.needs_display = true;
    }

    fn state(&self) -> NsControlStateValue {
        self.state
    }

    fn set_state(&mut self, state: NsControlStateValue) -> VlcResult<()> {
        if state == NsControlStateValue::Mixed && !self.cell.allows_mixed_state() {
            return Err(VlcError::InvalidArg(
                "VlcImageButton cell does not allow mixed state".to_owned(),
            ));
        }
        self.state = state;
        self.needs_display = true;
        Ok(())
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        if self.enabled != enabled {
            self.enabled = enabled;
            self.needs_display = true;
        }
    }

    fn is_bordered(&self) -> bool {
        self.bordered
    }

    fn set_bordered(&mut self, bordered: bool) {
        if self.bordered != bordered {
            self.bordered = bordered;
            self.needs_display = true;
        }
    }

    fn perform_click(&mut self) -> VlcResult<NsControlStateValue> {
        if !self.enabled {
            return Err(VlcError::InvalidArg(
                "VlcImageButton cannot perform click while disabled".to_owned(),
            ));
        }
        if self.toggle {
            self.state = self.state.toggled();
        } else {
            self.state = NsControlStateValue::Off;
        }
        self.needs_display = true;
        Ok(self.state)
    }
}

impl fmt::Display for VlcImageButton {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VlcImageButton(toggle={}, state={:?}, enabled={}, image={:?})",
            self.toggle, self.state, self.enabled, self.image_name
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_image_button_has_toggle_disabled_and_off_state() {
        let button = VlcImageButton::new();
        assert!(!button.toggle());
        assert_eq!(button.state(), NsControlStateValue::Off);
        assert!(button.is_enabled());
        assert!(!button.is_bordered());
        assert!(!button.needs_display());
        assert_eq!(
            button.cell().highlights_by(),
            NsCellStyleMask::PUSH_IN_CELL_MASK
        );
        assert_eq!(button.cell().shows_state_by(), NsCellStyleMask::NO_CELL_MASK);
    }

    #[test]
    fn set_toggle_updates_shows_state_mask_and_resets_latched_state() {
        let mut button = VlcImageButton::with_toggle(true);
        assert!(button.toggle());
        assert_eq!(
            button.cell().shows_state_by(),
            NsCellStyleMask::CONTENTS_CELL_MASK
        );

        button.set_state(NsControlStateValue::On).expect("set On");
        button.set_needs_display(false);

        button.set_toggle(false);
        assert!(!button.toggle());
        assert_eq!(button.state(), NsControlStateValue::Off);
        assert_eq!(button.cell().shows_state_by(), NsCellStyleMask::NO_CELL_MASK);
        assert!(button.needs_display());
    }

    #[test]
    fn perform_click_toggles_only_when_toggle_and_enabled() {
        let mut momentary = VlcImageButton::new();
        assert_eq!(
            momentary.perform_click().expect("momentary click"),
            NsControlStateValue::Off
        );

        let mut latch = VlcImageButton::with_toggle(true);
        latch.awake_from_nib();
        assert_eq!(
            latch.perform_click().expect("first toggle click"),
            NsControlStateValue::On
        );
        assert_eq!(
            latch.perform_click().expect("second toggle click"),
            NsControlStateValue::Off
        );

        latch.set_enabled(false);
        assert!(matches!(latch.perform_click(), Err(VlcError::InvalidArg(_))));
    }

    #[test]
    fn effective_image_and_mixed_state_validation() {
        let mut button = VlcImageButton::with_toggle(true);
        button.set_image_name(Some("play".to_owned()));
        button.set_alternate_image_name(Some("pause".to_owned()));
        assert_eq!(button.effective_image_name(), Some("play"));

        button.perform_click().expect("toggle to On");
        assert_eq!(button.effective_image_name(), Some("pause"));

        assert!(matches!(
            button.set_state(NsControlStateValue::Mixed),
            Err(VlcError::InvalidArg(_))
        ));
        button.cell_mut().set_allows_mixed_state(true);
        button
            .set_state(NsControlStateValue::Mixed)
            .expect("mixed state allowed");
        assert_eq!(button.effective_image_name(), Some("play"));
    }
}
