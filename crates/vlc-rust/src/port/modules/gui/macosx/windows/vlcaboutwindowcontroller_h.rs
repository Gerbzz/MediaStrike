//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/windows/VLCAboutWindowController.h`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/windows/VLCAboutWindowController.h`
//! - Copyright (C) 2001-2013 VLC authors and VideoLAN
//! - Authors: Derk-Jan Hartman, Felix Paul Kühne
//! - License: GPL-2.0-or-later (GNU General Public License v2 or any later version)

#[allow(unused_imports)]
use crate::prelude::*;

/// Active content section displayed inside the macOS About window.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AboutSection {
    #[default]
    About,
    Authors,
    Credits,
    License,
}

/// Pure-Rust representation of an AppKit `NSTextField` outlet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsTextField {
    pub string_value: String,
    pub hidden: bool,
}

impl NsTextField {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            string_value: text.into(),
            hidden: false,
        }
    }
}

/// Pure-Rust representation of an AppKit `NSTextView` outlet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsTextView {
    pub string: String,
    pub editable: bool,
}

impl NsTextView {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            string: text.into(),
            editable: false,
        }
    }
}

/// Pure-Rust representation of an AppKit `NSScrollView` outlet.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NsScrollView {
    pub scroll_offset_y: f64,
    pub hidden: bool,
}

impl NsScrollView {
    pub fn scroll_to_top(&mut self) {
        self.scroll_offset_y = 0.0;
    }
}

/// Pure-Rust representation of an AppKit `NSButton` outlet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsButton {
    pub title: String,
    pub enabled: bool,
    pub selected: bool,
}

impl NsButton {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            enabled: true,
            selected: false,
        }
    }
}

/// Pure-Rust representation of an AppKit `NSImageView` outlet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsImageView {
    pub image_name: Option<String>,
}

/// Rust counterpart of Cocoa's `NSWindowDelegate` protocol callbacks used by
/// `VLCAboutWindowController`.
pub trait NsWindowDelegate {
    fn window_did_become_key(&mut self);
    fn window_will_close(&mut self);
}

/// Pure-Rust port of `@interface VLCAboutWindowController : NSWindowController<NSWindowDelegate>`.
///
/// Mirrors every `IBOutlet` property and `IBAction`/public method declared in
/// `VLCAboutWindowController.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcAboutWindowController {
    /// `IBOutlet NSTextField *nameVersionTextField`
    pub name_version_text_field: NsTextField,
    /// `IBOutlet NSTextField *revisionTextField`
    pub revision_text_field: NsTextField,
    /// `IBOutlet NSTextField *copyrightTextField`
    pub copyright_text_field: NsTextField,
    /// `IBOutlet NSTextView *creditsTextView`
    pub credits_text_view: NsTextView,
    /// `IBOutlet NSScrollView *creditsScrollView`
    pub credits_scroll_view: NsScrollView,
    /// `IBOutlet NSButton *licenseButton`
    pub license_button: NsButton,
    /// `IBOutlet NSButton *creditsButton`
    pub credits_button: NsButton,
    /// `IBOutlet NSButton *authorsButton`
    pub authors_button: NsButton,
    /// `IBOutlet NSTextField *nameTextField`
    pub name_text_field: NsTextField,
    /// `IBOutlet NSImageView *iconImageView`
    pub icon_image_view: NsImageView,
    /// `IBOutlet NSTextField *joinUsTextField`
    pub join_us_text_field: NsTextField,
    /// `IBOutlet NSTextField *trademarksTextField`
    pub trademarks_text_field: NsTextField,

    /// Current window visibility state.
    pub window_visible: bool,
    /// Whether the window is currently key.
    pub window_is_key: bool,
    /// Active view mode inside the About panel.
    pub active_section: AboutSection,

    authors_text: String,
    credits_text: String,
    license_text: String,
}

impl Default for VlcAboutWindowController {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcAboutWindowController {
    /// Creates a new `VlcAboutWindowController` with default outlet state.
    pub fn new() -> Self {
        Self {
            name_version_text_field: NsTextField::default(),
            revision_text_field: NsTextField::default(),
            copyright_text_field: NsTextField::default(),
            credits_text_view: NsTextView::default(),
            credits_scroll_view: NsScrollView::default(),
            license_button: NsButton::new("License"),
            credits_button: NsButton::new("Credits"),
            authors_button: NsButton::new("Authors"),
            name_text_field: NsTextField::new("VLC media player"),
            icon_image_view: NsImageView {
                image_name: Some("NSApplicationIcon".to_string()),
            },
            join_us_text_field: NsTextField::default(),
            trademarks_text_field: NsTextField::default(),
            window_visible: false,
            window_is_key: false,
            active_section: AboutSection::About,
            authors_text: "VLC authors and VideoLAN contributors".to_string(),
            credits_text: "VideoLAN non-profit organization".to_string(),
            license_text: "GNU General Public License v2.0 or later".to_string(),
        }
    }

    /// Configures the backing text payloads shown by `show_authors`,
    /// `show_credits`, and `show_license` / `show_gpl`.
    pub fn set_section_texts(
        &mut self,
        authors: impl Into<String>,
        credits: impl Into<String>,
        license: impl Into<String>,
    ) {
        self.authors_text = authors.into();
        self.credits_text = credits.into();
        self.license_text = license.into();
    }

    /// Validates that core identity outlets are populated before presentation.
    pub fn validate(&self) -> VlcResult<()> {
        if self.name_text_field.string_value.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "name_text_field must not be empty".to_string(),
            ));
        }
        Ok(())
    }

    /// Port of `- (void)showAbout;`.
    ///
    /// Presents the About window in its default overview state and resets the
    /// credits scroll position.
    pub fn show_about(&mut self) {
        self.window_visible = true;
        self.window_is_key = true;
        self.active_section = AboutSection::About;
        self.credits_scroll_view.scroll_to_top();
        self.sync_button_selection();
    }

    /// Port of `- (void)showGPL;`.
    ///
    /// Opens the About window directly to the GNU GPL license view.
    pub fn show_gpl(&mut self) {
        self.show_about();
        self.show_license(None);
    }

    /// Port of `- (IBAction)showAuthors:(NSButton *)sender;`.
    pub fn show_authors(&mut self, sender: Option<&NsButton>) {
        self.switch_section(AboutSection::Authors, sender);
    }

    /// Port of `- (IBAction)showCredits:(NSButton *)sender;`.
    pub fn show_credits(&mut self, sender: Option<&NsButton>) {
        self.switch_section(AboutSection::Credits, sender);
    }

    /// Port of `- (IBAction)showLicense:(NSButton *)sender;`.
    pub fn show_license(&mut self, sender: Option<&NsButton>) {
        self.switch_section(AboutSection::License, sender);
    }

    fn switch_section(&mut self, section: AboutSection, sender: Option<&NsButton>) {
        if sender.is_some_and(|btn| !btn.enabled) {
            return;
        }
        self.active_section = section;
        self.credits_text_view.string = match section {
            AboutSection::About => String::new(),
            AboutSection::Authors => self.authors_text.clone(),
            AboutSection::Credits => self.credits_text.clone(),
            AboutSection::License => self.license_text.clone(),
        };
        self.credits_scroll_view.scroll_to_top();
        self.sync_button_selection();
    }

    fn sync_button_selection(&mut self) {
        self.authors_button.selected = self.active_section == AboutSection::Authors;
        self.credits_button.selected = self.active_section == AboutSection::Credits;
        self.license_button.selected = self.active_section == AboutSection::License;
    }
}

impl NsWindowDelegate for VlcAboutWindowController {
    fn window_did_become_key(&mut self) {
        self.window_is_key = true;
    }

    fn window_will_close(&mut self) {
        self.window_visible = false;
        self.window_is_key = false;
        self.credits_scroll_view.scroll_to_top();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_controller_initializes_outlets() {
        let ctrl = VlcAboutWindowController::new();
        assert!(!ctrl.window_visible);
        assert_eq!(ctrl.active_section, AboutSection::About);
        assert_eq!(ctrl.name_text_field.string_value, "VLC media player");
        assert!(ctrl.validate().is_ok());
    }

    #[test]
    fn show_about_and_gpl_transitions() {
        let mut ctrl = VlcAboutWindowController::new();
        ctrl.credits_scroll_view.scroll_offset_y = 42.0;

        ctrl.show_about();
        assert!(ctrl.window_visible);
        assert!(ctrl.window_is_key);
        assert_eq!(ctrl.active_section, AboutSection::About);
        assert_eq!(ctrl.credits_scroll_view.scroll_offset_y, 0.0);

        ctrl.show_gpl();
        assert!(ctrl.window_visible);
        assert_eq!(ctrl.active_section, AboutSection::License);
        assert!(ctrl.license_button.selected);
        assert!(!ctrl.credits_button.selected);
        assert!(!ctrl.authors_button.selected);
        assert!(ctrl.credits_text_view.string.contains("General Public License"));
    }

    #[test]
    fn action_buttons_switch_sections_and_respect_disabled_sender() {
        let mut ctrl = VlcAboutWindowController::new();
        ctrl.set_section_texts("Author List", "Credits List", "GPLv2+");

        ctrl.show_authors(Some(&NsButton::new("Authors")));
        assert_eq!(ctrl.active_section, AboutSection::Authors);
        assert_eq!(ctrl.credits_text_view.string, "Author List");
        assert!(ctrl.authors_button.selected);

        let disabled = NsButton {
            title: "Credits".to_string(),
            enabled: false,
            selected: false,
        };
        ctrl.show_credits(Some(&disabled));
        assert_eq!(ctrl.active_section, AboutSection::Authors);

        ctrl.show_credits(None);
        assert_eq!(ctrl.active_section, AboutSection::Credits);
        assert_eq!(ctrl.credits_text_view.string, "Credits List");
        assert!(ctrl.credits_button.selected);
        assert!(!ctrl.authors_button.selected);
    }

    #[test]
    fn window_delegate_resets_state_on_close() {
        let mut ctrl = VlcAboutWindowController::new();
        ctrl.show_about();
        ctrl.credits_scroll_view.scroll_offset_y = 120.0;

        ctrl.window_will_close();
        assert!(!ctrl.window_visible);
        assert!(!ctrl.window_is_key);
        assert_eq!(ctrl.credits_scroll_view.scroll_offset_y, 0.0);
    }
}
