//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/home-library/VLCLibraryHomeViewSectionHeaderView.h`.
//!
//! Upstream source: `modules/gui/macosx/library/home-library/VLCLibraryHomeViewSectionHeaderView.h`
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (GPL-2.0-or-later), compatible with MediaStrike's LGPL-2.1-or-later /
//! GPL-2.0-or-later VLC port provenance.

use crate::prelude::*;

/// Default navigation state documented in `VLCLibraryHomeViewSectionHeaderView.h`
/// (`// Defaults to YES; non-navigable headings use a plain text label.`).
pub const DEFAULT_SECTION_HEADER_NAVIGABLE: bool = true;

/// Opacity of the header navigation button when unhighlighted vs. highlighted.
pub const HEADER_BUTTON_ALPHA_NORMAL: f64 = 1.0;
pub const HEADER_BUTTON_ALPHA_HIGHLIGHTED: f64 = 0.5;

/// Formats a section item count string (`"1 item"` vs. `"<n> items"`).
pub fn format_section_item_count(item_count: usize) -> String {
    if item_count == 1 {
        "1 item".to_string()
    } else {
        format!("{item_count} items")
    }
}

/// Formats the accessibility label and tooltip for the section navigation button.
pub fn format_library_button_accessibility_label(title: &str) -> String {
    format!("Open {title} in the library")
}

/// Pure-Rust representation of the Cocoa `NSButton` exposed as
/// `@property (readonly) NSButton *libraryButton;` on
/// `VLCLibraryHomeViewSectionHeaderView`.
#[derive(Debug, Clone, PartialEq)]
pub struct SectionHeaderLibraryButton {
    title: String,
    hidden: bool,
    enabled: bool,
    bordered: bool,
    highlighted: bool,
    alpha_value: f64,
    accessibility_label: String,
    tool_tip: String,
}

impl Default for SectionHeaderLibraryButton {
    fn default() -> Self {
        let accessibility_label = format_library_button_accessibility_label("");
        Self {
            title: String::new(),
            hidden: !DEFAULT_SECTION_HEADER_NAVIGABLE,
            enabled: DEFAULT_SECTION_HEADER_NAVIGABLE,
            bordered: false,
            highlighted: false,
            alpha_value: HEADER_BUTTON_ALPHA_NORMAL,
            tool_tip: accessibility_label.clone(),
            accessibility_label,
        }
    }
}

impl SectionHeaderLibraryButton {
    /// Returns the button's current title (`NSButton.title`).
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Returns whether the button is hidden (`NSView.hidden`).
    pub const fn is_hidden(&self) -> bool {
        self.hidden
    }

    /// Returns whether the button is enabled (`NSControl.enabled`).
    pub const fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Returns whether the button draws a border (`NSButton.bordered`).
    pub const fn is_bordered(&self) -> bool {
        self.bordered
    }

    /// Returns whether the button is currently highlighted.
    pub const fn is_highlighted(&self) -> bool {
        self.highlighted
    }

    /// Returns the current control alpha value (`1.0` normal, `0.5` highlighted).
    pub const fn alpha_value(&self) -> f64 {
        self.alpha_value
    }

    /// Sets the button highlight state and updates `alpha_value` accordingly.
    pub fn set_highlighted(&mut self, highlighted: bool) {
        self.highlighted = highlighted;
        self.alpha_value = if highlighted {
            HEADER_BUTTON_ALPHA_HIGHLIGHTED
        } else {
            HEADER_BUTTON_ALPHA_NORMAL
        };
    }

    /// Returns the button's accessibility label (`"Open <title> in the library"`).
    pub fn accessibility_label(&self) -> &str {
        &self.accessibility_label
    }

    /// Returns the button's tooltip string.
    pub fn tool_tip(&self) -> &str {
        &self.tool_tip
    }

    fn apply_title(&mut self, title: &str) {
        self.title.clear();
        self.title.push_str(title);
        self.accessibility_label = format_library_button_accessibility_label(title);
        self.tool_tip = self.accessibility_label.clone();
    }

    fn apply_navigable(&mut self, navigable: bool) {
        self.hidden = !navigable;
        self.enabled = navigable;
        if !navigable {
            self.set_highlighted(false);
        }
    }
}

/// Interface contract mirroring Objective-C
/// `@interface VLCLibraryHomeViewSectionHeaderView : NSView`.
pub trait LibraryHomeViewSectionHeaderView {
    /// Returns the section header title (`@property (readwrite, copy, nonatomic) NSString *title`).
    fn title(&self) -> &str;

    /// Sets the section header title, copying the string into owned view state.
    fn set_title(&mut self, title: &str);

    /// Returns the number of items displayed in the section (`@property NSUInteger itemCount`).
    fn item_count(&self) -> usize;

    /// Sets the number of items displayed in the section.
    fn set_item_count(&mut self, item_count: usize);

    /// Returns whether the header navigates into the library (`@property BOOL navigable`).
    fn navigable(&self) -> bool;

    /// Toggles between the navigable `libraryButton` and plain-text heading label.
    fn set_navigable(&mut self, navigable: bool);

    /// Returns a read-only reference to the `libraryButton` control.
    fn library_button(&self) -> &SectionHeaderLibraryButton;
}

/// Pure-Rust representation of `VLCLibraryHomeViewSectionHeaderView`.
///
/// Mirrors the Objective-C class declared in
/// `modules/gui/macosx/library/home-library/VLCLibraryHomeViewSectionHeaderView.h`:
/// - `title`: section heading text (`NSString *`, copy semantics)
/// - `item_count`: item count badge (`NSUInteger`)
/// - `navigable`: defaults to `true` (`YES`); when `false`, a plain text label is shown
///   and `library_button` is hidden and disabled
/// - `library_button`: read-only reference to the navigation `NSButton`
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHomeViewSectionHeaderView {
    title: String,
    item_count: usize,
    navigable: bool,
    library_button: SectionHeaderLibraryButton,
    plain_title_label_hidden: bool,
    count_label_text: String,
}

/// Exact-case upstream type alias for `VLCLibraryHomeViewSectionHeaderView`.
#[allow(non_camel_case_types)]
pub type VLCLibraryHomeViewSectionHeaderView = VlcLibraryHomeViewSectionHeaderView;

impl Default for VlcLibraryHomeViewSectionHeaderView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryHomeViewSectionHeaderView {
    /// Creates a new `VLCLibraryHomeViewSectionHeaderView` with default state
    /// (`title = ""`, `item_count = 0`, `navigable = true`).
    pub fn new() -> Self {
        let mut view = Self {
            title: String::new(),
            item_count: 0,
            navigable: DEFAULT_SECTION_HEADER_NAVIGABLE,
            library_button: SectionHeaderLibraryButton::default(),
            plain_title_label_hidden: DEFAULT_SECTION_HEADER_NAVIGABLE,
            count_label_text: format_section_item_count(0),
        };
        view.set_navigable(DEFAULT_SECTION_HEADER_NAVIGABLE);
        view
    }

    /// Creates a header view initialized with the given title and item count.
    pub fn with_title_and_count(title: impl Into<String>, item_count: usize) -> Self {
        let mut view = Self::new();
        let title = title.into();
        view.set_title(&title);
        view.set_item_count(item_count);
        view
    }

    /// Builder-style helper to set the initial `navigable` state.
    pub fn with_navigable(mut self, navigable: bool) -> Self {
        self.set_navigable(navigable);
        self
    }

    /// Returns the section header title (`title`).
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Sets the section header title, updating the underlying button title,
    /// accessibility label, and tooltip.
    pub fn set_title(&mut self, title: impl AsRef<str>) {
        let title = title.as_ref();
        self.title.clear();
        self.title.push_str(title);
        self.library_button.apply_title(title);
    }

    /// Returns the section item count (`itemCount`).
    pub const fn item_count(&self) -> usize {
        self.item_count
    }

    /// Sets the section item count and refreshes the formatted count text.
    pub fn set_item_count(&mut self, item_count: usize) {
        self.item_count = item_count;
        self.count_label_text = format_section_item_count(item_count);
    }

    /// Returns the formatted count text (e.g. `"1 item"` or `"5 items"`).
    pub fn formatted_item_count(&self) -> &str {
        &self.count_label_text
    }

    /// Returns whether the header supports navigation (`navigable`, defaults to `true`).
    pub const fn navigable(&self) -> bool {
        self.navigable
    }

    /// Sets whether the header supports navigation.
    ///
    /// When `false`, `library_button` is hidden and disabled and the plain-text
    /// heading label becomes visible.
    pub fn set_navigable(&mut self, navigable: bool) {
        self.navigable = navigable;
        self.plain_title_label_hidden = navigable;
        self.library_button.apply_navigable(navigable);
    }

    /// Returns `true` when the header displays a plain text label instead of `libraryButton`.
    pub const fn is_plain_text_heading(&self) -> bool {
        !self.plain_title_label_hidden
    }

    /// Returns a read-only reference to the `libraryButton` control.
    pub const fn library_button(&self) -> &SectionHeaderLibraryButton {
        &self.library_button
    }

    /// Updates the highlight state of `libraryButton` when navigable.
    pub fn set_library_button_highlighted(&mut self, highlighted: bool) -> VlcResult<()> {
        if !self.navigable {
            return Err(VlcError::Unsupported(
                "non-navigable section header cannot highlight libraryButton".to_string(),
            ));
        }
        self.library_button.set_highlighted(highlighted);
        Ok(())
    }

    /// Validates and triggers navigation if the header is navigable.
    pub fn activate_navigation(&self) -> VlcResult<&str> {
        if !self.navigable || !self.library_button.is_enabled() {
            return Err(VlcError::Unsupported(
                "section header is not navigable".to_string(),
            ));
        }
        Ok(&self.title)
    }
}

impl LibraryHomeViewSectionHeaderView for VlcLibraryHomeViewSectionHeaderView {
    fn title(&self) -> &str {
        self.title()
    }

    fn set_title(&mut self, title: &str) {
        VlcLibraryHomeViewSectionHeaderView::set_title(self, title);
    }

    fn item_count(&self) -> usize {
        self.item_count()
    }

    fn set_item_count(&mut self, item_count: usize) {
        self.set_item_count(item_count);
    }

    fn navigable(&self) -> bool {
        self.navigable()
    }

    fn set_navigable(&mut self, navigable: bool) {
        self.set_navigable(navigable);
    }

    fn library_button(&self) -> &SectionHeaderLibraryButton {
        self.library_button()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_upstream_header_contract() {
        let header = VLCLibraryHomeViewSectionHeaderView::new();
        assert_eq!(header.title(), "");
        assert_eq!(header.item_count(), 0);
        assert_eq!(header.formatted_item_count(), "0 items");
        assert!(header.navigable());
        assert!(!header.is_plain_text_heading());
        assert!(!header.library_button().is_hidden());
        assert!(header.library_button().is_enabled());
        assert!(!header.library_button().is_bordered());
        assert_eq!(header.library_button().alpha_value(), HEADER_BUTTON_ALPHA_NORMAL);
    }

    #[test]
    fn title_and_item_count_update_button_and_labels() {
        let mut header = VLCLibraryHomeViewSectionHeaderView::with_title_and_count("Recents", 1);
        assert_eq!(header.title(), "Recents");
        assert_eq!(header.item_count(), 1);
        assert_eq!(header.formatted_item_count(), "1 item");
        assert_eq!(header.library_button().title(), "Recents");
        assert_eq!(
            header.library_button().accessibility_label(),
            "Open Recents in the library"
        );
        assert_eq!(
            header.library_button().tool_tip(),
            "Open Recents in the library"
        );

        header.set_title("Favorite Albums");
        header.set_item_count(12);
        assert_eq!(header.title(), "Favorite Albums");
        assert_eq!(header.library_button().title(), "Favorite Albums");
        assert_eq!(header.formatted_item_count(), "12 items");
    }

    #[test]
    fn navigable_toggle_switches_between_button_and_plain_label() {
        let mut header = VLCLibraryHomeViewSectionHeaderView::with_title_and_count("Continue Watching", 4);
        assert!(header.activate_navigation().is_ok());
        assert!(header.set_library_button_highlighted(true).is_ok());
        assert!(header.library_button().is_highlighted());
        assert_eq!(
            header.library_button().alpha_value(),
            HEADER_BUTTON_ALPHA_HIGHLIGHTED
        );

        header.set_navigable(false);
        assert!(!header.navigable());
        assert!(header.is_plain_text_heading());
        assert!(header.library_button().is_hidden());
        assert!(!header.library_button().is_enabled());
        assert!(!header.library_button().is_highlighted());
        assert_eq!(header.library_button().alpha_value(), HEADER_BUTTON_ALPHA_NORMAL);
        assert!(matches!(header.activate_navigation(), Err(VlcError::Unsupported(_))));
        assert!(matches!(
            header.set_library_button_highlighted(true),
            Err(VlcError::Unsupported(_))
        ));

        header.set_navigable(true);
        assert!(header.navigable());
        assert!(!header.is_plain_text_heading());
        assert!(!header.library_button().is_hidden());
        assert!(header.library_button().is_enabled());
        assert_eq!(header.activate_navigation(), Ok("Continue Watching"));
    }

    #[test]
    fn trait_interface_delegates_cleanly() {
        let mut header = VLCLibraryHomeViewSectionHeaderView::new().with_navigable(false);
        let view: &mut dyn LibraryHomeViewSectionHeaderView = &mut header;
        view.set_title("Playlists");
        view.set_item_count(3);
        view.set_navigable(true);

        assert_eq!(view.title(), "Playlists");
        assert_eq!(view.item_count(), 3);
        assert!(view.navigable());
        assert_eq!(view.library_button().title(), "Playlists");
    }
}
