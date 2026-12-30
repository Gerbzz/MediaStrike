//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/windows/VLCAboutWindowController.m`
//! (with declarations from `modules/gui/macosx/windows/VLCAboutWindowController.h`).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/windows/VLCAboutWindowController.m`
//! - Copyright (C) 2001-2014 VLC authors and VideoLAN
//! - Authors: Derk-Jan Hartman, Felix Paul Kühne
//! - License: GPL-2.0-or-later (compatible with VLC's LGPL-2.1-or-later / GPL-2.0-or-later codebase)

#[allow(unused_imports)]
use crate::prelude::*;

/// Window nib identifier used by `VLCAboutWindowController`.
pub const ABOUT_WINDOW_NIB_NAME: &str = "About";

/// Window frame autosave key used by `VLCAboutWindowController`.
pub const ABOUT_WINDOW_AUTOSAVE_NAME: &str = "about";

/// Platform architecture label matching `PLATFORM` in `VLCAboutWindowController.m`.
#[cfg(target_arch = "x86_64")]
pub const PLATFORM_NAME: &str = "Intel 64bit";

/// Platform architecture label matching `PLATFORM` in `VLCAboutWindowController.m`.
#[cfg(not(target_arch = "x86_64"))]
pub const PLATFORM_NAME: &str = "Apple Silicon";

/// Window title string (`_NS("About VLC media player")`).
pub const ABOUT_WINDOW_TITLE: &str = "About VLC media player";

/// Button label for the Credits view (`_NS("Credits")`).
pub const LABEL_CREDITS: &str = "Credits";

/// Button label for the License view (`_NS("License")`).
pub const LABEL_LICENSE: &str = "License";

/// Button label for the Authors view (`_NS("Authors")`).
pub const LABEL_AUTHORS: &str = "Authors";

/// Trademarks notice displayed in the About window.
pub const TRADEMARKS_NOTICE: &str =
    "VLC media player and VideoLAN are trademarks of the VideoLAN Association.";

/// HTML body fragment for the "Join us" field in `windowDidLoad`.
pub const JOIN_US_HTML_BODY: &str = concat!(
    "<p>VLC media player is a free and open source media player, encoder, and ",
    "streamer made by the volunteers of the <a href=\"https://www.videolan.org/",
    "\"><span style=\" text-decoration: underline; color:#0057ae;\">VideoLAN</",
    "span></a> community.</p><p>VLC uses its internal codecs, works on ",
    "essentially every popular platform, and can read almost all files, CDs, ",
    "DVDs, network streams, capture cards and other media formats!</p><p><a href=",
    "\"https://www.videolan.org/contribute/\"><span style=\" text-decoration: ",
    "underline; color:#0057ae;\">Help and join us!</span></a>"
);

/// Prefix length (`NSRangeFromString(@"0 30")`) scanned when normalizing author role headers.
const AUTHORS_HEADER_SCAN_LEN: usize = 30;

/// Offset and length (`NSRangeFromString(@"680 2")`) used when normalizing `psz_thanks`.
const CREDITS_PATCH_OFFSET: usize = 680;
const CREDITS_PATCH_LEN: usize = 2;

/// Page displayed inside the VLC About window (`VLCAboutPage`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcAboutPage {
    #[default]
    Overview,
    Authors,
    Credits,
    License,
}

/// Text attribute styling matching the Cocoa attributed-string descriptors in `VLCAboutWindowController`.
#[derive(Debug, Clone, PartialEq)]
pub struct AboutTextAttributes {
    pub underline_single: bool,
    pub use_secondary_label_color: bool,
    pub font_size_pt: f64,
}

impl AboutTextAttributes {
    /// Attributes used for the Credits / License / Authors link-style buttons (13 pt underlined).
    pub const fn action_button() -> Self {
        Self {
            underline_single: true,
            use_secondary_label_color: true,
            font_size_pt: 13.0,
        }
    }

    /// Attributes used for the Join Us blurb and scrolling detail text (12 pt).
    pub const fn body_text() -> Self {
        Self {
            underline_single: false,
            use_secondary_label_color: true,
            font_size_pt: 12.0,
        }
    }
}

/// Styled string model corresponding to `NSAttributedString` payloads.
#[derive(Debug, Clone, PartialEq)]
pub struct AttributedText {
    pub text: String,
    pub attributes: AboutTextAttributes,
}

impl AttributedText {
    pub fn new(text: impl Into<String>, attributes: AboutTextAttributes) -> Self {
        Self {
            text: text.into(),
            attributes,
        }
    }
}

/// Build and bundle metadata supplied when loading the About window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AboutBuildMetadata {
    pub human_readable_copyright: String,
    pub compile_by: String,
    pub compiler_name: String,
    pub compiler_version: String,
    pub compile_date: String,
    pub compile_time: String,
    pub version_message: String,
    pub platform: String,
    pub authors_raw: String,
    pub thanks_raw: String,
    pub license_raw: String,
}

impl Default for AboutBuildMetadata {
    fn default() -> Self {
        Self {
            human_readable_copyright: "Copyright (C) VideoLAN and VLC authors".to_string(),
            compile_by: "videolan".to_string(),
            compiler_name: "clang".to_string(),
            compiler_version: "16.0.0".to_string(),
            compile_date: "Jan 01 2025".to_string(),
            compile_time: "00:00:00".to_string(),
            version_message: "4.0.0-dev".to_string(),
            platform: PLATFORM_NAME.to_string(),
            authors_raw: String::new(),
            thanks_raw: String::new(),
            license_raw: String::new(),
        }
    }
}

/// State of the scrolling clip view (`VLCScrollingClipView`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ScrollingClipState {
    pub is_scrolling: bool,
    pub scroll_reset_count: u64,
}

impl ScrollingClipState {
    pub fn start_scrolling(&mut self) {
        self.is_scrolling = true;
    }

    pub fn stop_scrolling(&mut self) {
        self.is_scrolling = false;
    }

    pub fn reset_scrolling(&mut self) {
        self.scroll_reset_count = self.scroll_reset_count.saturating_add(1);
    }
}

/// Pure-Rust representation of `VLCAboutWindowController` UI outlets and window state.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcAboutWindowController {
    pub nib_name: String,
    pub frame_autosave_name: String,
    pub window_loaded: bool,
    pub window_visible: bool,
    pub window_is_key: bool,
    pub window_title: String,
    pub full_screen_auxiliary: bool,
    pub excluded_from_windows_menu: bool,
    pub has_window_menu: bool,

    pub current_page: VlcAboutPage,

    pub name_version_text: String,
    pub name_version_hidden: bool,
    pub revision_text: String,
    pub revision_hidden: bool,
    pub copyright_text: String,
    pub copyright_hidden: bool,
    pub trademarks_text: String,

    pub join_us_html: String,
    pub join_us_attributed: Option<AttributedText>,
    pub join_us_allows_editing_attributes: bool,
    pub join_us_selectable: bool,
    pub join_us_hidden: bool,

    pub credits_button_title: Option<AttributedText>,
    pub license_button_title: Option<AttributedText>,
    pub authors_button_title: Option<AttributedText>,

    pub credits_text: Option<AttributedText>,
    pub credits_text_view_draws_background: bool,
    pub credits_scroll_view_draws_background: bool,
    pub credits_scroll_view_hidden: bool,
    pub credits_clip_view: ScrollingClipState,

    pub app_icon_loaded: bool,

    authors_string: String,
    thanks_raw: String,
    license_raw: String,
    metadata: AboutBuildMetadata,
}

impl Default for VlcAboutWindowController {
    fn default() -> Self {
        Self::new(AboutBuildMetadata::default())
    }
}

impl VlcAboutWindowController {
    /// Mirrors `-[VLCAboutWindowController init]`.
    pub fn new(metadata: AboutBuildMetadata) -> Self {
        Self {
            nib_name: ABOUT_WINDOW_NIB_NAME.to_string(),
            frame_autosave_name: ABOUT_WINDOW_AUTOSAVE_NAME.to_string(),
            window_loaded: false,
            window_visible: false,
            window_is_key: false,
            window_title: String::new(),
            full_screen_auxiliary: false,
            excluded_from_windows_menu: false,
            has_window_menu: true,

            current_page: VlcAboutPage::Overview,

            name_version_text: String::new(),
            name_version_hidden: false,
            revision_text: String::new(),
            revision_hidden: false,
            copyright_text: String::new(),
            copyright_hidden: false,
            trademarks_text: String::new(),

            join_us_html: String::new(),
            join_us_attributed: None,
            join_us_allows_editing_attributes: false,
            join_us_selectable: false,
            join_us_hidden: false,

            credits_button_title: None,
            license_button_title: None,
            authors_button_title: None,

            credits_text: None,
            credits_text_view_draws_background: true,
            credits_scroll_view_draws_background: true,
            credits_scroll_view_hidden: true,
            credits_clip_view: ScrollingClipState::default(),

            app_icon_loaded: false,

            authors_string: String::new(),
            thanks_raw: String::new(),
            license_raw: String::new(),
            metadata,
        }
    }

    /// Replaces build metadata; if the window was already loaded, reloads the window state.
    pub fn set_metadata(&mut self, metadata: AboutBuildMetadata) {
        self.metadata = metadata;
        if self.window_loaded {
            self.window_did_load();
        }
    }

    /// Ensures the window is loaded (`[self window]`), calling `window_did_load` on first access.
    pub fn ensure_window_loaded(&mut self) {
        if !self.window_loaded {
            self.window_loaded = true;
            self.window_did_load();
        }
    }

    /// Mirrors `-[VLCAboutWindowController showAbout]`.
    pub fn show_about(&mut self) {
        self.ensure_window_loaded();
        self.display_page(VlcAboutPage::Overview);
        self.window_visible = true;
    }

    /// Mirrors `-[VLCAboutWindowController showGPL]`.
    pub fn show_gpl(&mut self) {
        self.ensure_window_loaded();
        self.display_page(VlcAboutPage::License);
        self.window_visible = true;
    }

    /// Mirrors `-[VLCAboutWindowController windowDidLoad]`.
    pub fn window_did_load(&mut self) {
        self.window_loaded = true;
        self.full_screen_auxiliary = true;

        self.copyright_text = self.metadata.human_readable_copyright.clone();
        self.window_title = ABOUT_WINDOW_TITLE.to_string();

        let button_attrs = AboutTextAttributes::action_button();
        self.credits_button_title = Some(AttributedText::new(LABEL_CREDITS, button_attrs.clone()));
        self.license_button_title = Some(AttributedText::new(LABEL_LICENSE, button_attrs.clone()));
        self.authors_button_title = Some(AttributedText::new(LABEL_AUTHORS, button_attrs));

        self.trademarks_text = TRADEMARKS_NOTICE.to_string();

        let compiler = format!(
            "{} {}",
            self.metadata.compiler_name, self.metadata.compiler_version
        );
        self.revision_text = format!(
            "Compiled by {} with {} ({} {})",
            self.metadata.compile_by,
            compiler,
            self.metadata.compile_date,
            self.metadata.compile_time
        );

        let platform = if self.metadata.platform.is_empty() {
            PLATFORM_NAME
        } else {
            self.metadata.platform.as_str()
        };
        self.name_version_text = format!("Version {} ({})", self.metadata.version_message, platform);

        self.authors_string = format_authors_string(&self.metadata.authors_raw);
        self.thanks_raw = self.metadata.thanks_raw.clone();
        self.license_raw = self.metadata.license_raw.clone();

        let join_us_with_style = format_join_us_html(JOIN_US_HTML_BODY);
        self.join_us_html = join_us_with_style.clone();
        self.join_us_attributed = Some(AttributedText::new(
            join_us_with_style,
            AboutTextAttributes::body_text(),
        ));
        self.join_us_allows_editing_attributes = true;
        self.join_us_selectable = true;

        self.credits_text = Some(AttributedText::new(
            String::new(),
            AboutTextAttributes::body_text(),
        ));

        self.credits_text_view_draws_background = false;
        self.credits_scroll_view_draws_background = false;
        self.excluded_from_windows_menu = true;
        self.has_window_menu = false;
        self.app_icon_loaded = true;
    }

    /// Mirrors `-[VLCAboutWindowController updateAutoScrollingForKeyWindow:]`.
    pub fn update_auto_scrolling_for_key_window(&mut self, is_key_window: bool) {
        if is_key_window && !self.credits_scroll_view_hidden {
            self.credits_clip_view.start_scrolling();
        } else {
            self.credits_clip_view.stop_scrolling();
        }
    }

    /// Mirrors `-[VLCAboutWindowController displayPage:]`.
    pub fn display_page(&mut self, page: VlcAboutPage) {
        self.current_page = page;
        let shows_details = page != VlcAboutPage::Overview;

        self.credits_scroll_view_hidden = !shows_details;
        self.join_us_hidden = shows_details;
        self.copyright_hidden = shows_details;
        self.revision_hidden = shows_details;
        self.name_version_hidden = shows_details;

        let string_to_display = match page {
            VlcAboutPage::Overview => None,
            VlcAboutPage::Authors => Some(self.authors_string.clone()),
            VlcAboutPage::Credits => Some(format_credits_string(&self.thanks_raw)),
            VlcAboutPage::License => Some(self.license_raw.clone()),
        };

        if let Some(text) = string_to_display {
            self.credits_text = Some(AttributedText::new(text, AboutTextAttributes::body_text()));
        }

        self.credits_clip_view.reset_scrolling();
        self.update_auto_scrolling_for_key_window(self.window_is_key);
    }

    /// Mirrors `-[VLCAboutWindowController windowDidBecomeKey:]`.
    pub fn window_did_become_key(&mut self) {
        self.window_is_key = true;
        self.update_auto_scrolling_for_key_window(true);
    }

    /// Mirrors `-[VLCAboutWindowController windowDidResignKey:]`.
    pub fn window_did_resign_key(&mut self) {
        self.window_is_key = false;
        self.update_auto_scrolling_for_key_window(false);
    }

    /// Mirrors `-[VLCAboutWindowController showAuthors:]`.
    pub fn show_authors(&mut self) {
        self.display_page(VlcAboutPage::Authors);
    }

    /// Mirrors `-[VLCAboutWindowController showCredits:]`.
    pub fn show_credits(&mut self) {
        self.display_page(VlcAboutPage::Credits);
    }

    /// Mirrors `-[VLCAboutWindowController showLicense:]`.
    pub fn show_license(&mut self) {
        self.display_page(VlcAboutPage::License);
    }

    /// Returns the formatted authors text prepared during `window_did_load`.
    pub fn formatted_authors(&self) -> &str {
        &self.authors_string
    }
}

/// Wraps the Join Us HTML body in the exact styled `<div>` used in `windowDidLoad`.
pub fn format_join_us_html(body: &str) -> String {
    format!(
        "<div style=\"text-align:left;font-family: -apple-system, Helvetica Neue;\">{body}</div>"
    )
}

/// Formats `psz_authors` identically to lines 117-125 of `VLCAboutWindowController.m`.
///
/// For each `"\n\n"`-separated block:
/// 1. Replaces `"\n"` with `", "`.
/// 2. Within the leading 30 UTF-16 code units (clamped safely), replaces `", -"` with `"\n-"`.
/// 3. Within the leading 30 UTF-16 code units (clamped safely), replaces `"-, "` with `"-\n"`.
/// 4. Trims leading and trailing `','`.
/// 5. Joins blocks back with `"\n\n"`.
pub fn format_authors_string(raw_authors: &str) -> String {
    raw_authors
        .split("\n\n")
        .map(|block| {
            let step1 = block.replace('\n', ", ");
            let step2 = replace_in_utf16_prefix(&step1, AUTHORS_HEADER_SCAN_LEN, ", -", "\n-");
            let step3 = replace_in_utf16_prefix(&step2, AUTHORS_HEADER_SCAN_LEN, "-, ", "-\n");
            step3.trim_matches(',').to_string()
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Formats `psz_thanks` identically to lines 190-193 of `VLCAboutWindowController.m`.
///
/// Replaces `"\n"` with `" "` within the UTF-16 range `[680, 682)` when the string covers that
/// range, without panicking on shorter inputs or multi-byte character boundaries.
pub fn format_credits_string(raw_thanks: &str) -> String {
    replace_in_utf16_range(
        raw_thanks,
        CREDITS_PATCH_OFFSET,
        CREDITS_PATCH_LEN,
        "\n",
        " ",
    )
}

fn replace_in_utf16_prefix(input: &str, max_utf16_len: usize, from: &str, to: &str) -> String {
    replace_in_utf16_range(input, 0, max_utf16_len, from, to)
}

fn replace_in_utf16_range(
    input: &str,
    start_utf16: usize,
    len_utf16: usize,
    from: &str,
    to: &str,
) -> String {
    let mut utf16_pos = 0usize;
    let mut byte_start = None;
    let mut byte_end = None;
    let target_end_utf16 = start_utf16.saturating_add(len_utf16);

    for (byte_idx, ch) in input.char_indices() {
        if byte_start.is_none() && utf16_pos >= start_utf16 {
            byte_start = Some(byte_idx);
        }
        let next_utf16 = utf16_pos.saturating_add(ch.len_utf16());
        if byte_end.is_none() && next_utf16 > target_end_utf16 {
            byte_end = Some(byte_idx);
            break;
        }
        utf16_pos = next_utf16;
    }

    let Some(start_b) = byte_start else {
        return input.to_string();
    };
    let end_b = byte_end.unwrap_or(input.len());
    if start_b >= end_b {
        return input.to_string();
    }

    let mut out = String::with_capacity(input.len());
    out.push_str(&input[..start_b]);
    out.push_str(&input[start_b..end_b].replace(from, to));
    out.push_str(&input[end_b..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authors_formatting_normalizes_headers_and_commas() {
        let raw = ",Programming\n-----------\nAlice\nBob,\n\nArtwork\n---\nCarol,";
        let formatted = format_authors_string(raw);
        assert_eq!(
            formatted,
            "Programming\n-----------\nAlice, Bob\n\nArtwork\n---\nCarol"
        );
    }

    #[test]
    fn credits_formatting_patches_newline_at_offset_680_safely() {
        let short = "Short thanks\nline";
        assert_eq!(format_credits_string(short), short);

        let mut long_text = "a".repeat(680);
        long_text.push_str("\n\nrest");
        let formatted = format_credits_string(&long_text);
        assert_eq!(&formatted[680..682], "  ");
        assert!(formatted.ends_with("rest"));
    }

    #[test]
    fn show_about_and_show_gpl_manage_visibility_and_pages() {
        let meta = AboutBuildMetadata {
            authors_raw: "Dev\n---\nJane".to_string(),
            thanks_raw: "Many contributors".to_string(),
            license_raw: "GPL v2+".to_string(),
            ..Default::default()
        };
        let mut ctrl = VlcAboutWindowController::new(meta);

        ctrl.show_about();
        assert!(ctrl.window_loaded);
        assert!(ctrl.window_visible);
        assert_eq!(ctrl.current_page, VlcAboutPage::Overview);
        assert!(ctrl.credits_scroll_view_hidden);
        assert!(!ctrl.join_us_hidden);
        assert!(!ctrl.name_version_hidden);

        ctrl.show_gpl();
        assert_eq!(ctrl.current_page, VlcAboutPage::License);
        assert!(!ctrl.credits_scroll_view_hidden);
        assert!(ctrl.join_us_hidden);
        assert!(ctrl.copyright_hidden);
        assert_eq!(
            ctrl.credits_text.as_ref().map(|t| t.text.as_str()),
            Some("GPL v2+")
        );
    }

    #[test]
    fn key_window_transitions_control_auto_scrolling() {
        let mut ctrl = VlcAboutWindowController::default();
        ctrl.show_about();
        ctrl.window_did_become_key();
        // Overview hides the scroll view, so scrolling must remain stopped.
        assert!(!ctrl.credits_clip_view.is_scrolling);

        ctrl.show_authors();
        assert!(ctrl.credits_clip_view.is_scrolling);
        assert_eq!(ctrl.credits_clip_view.scroll_reset_count, 2);

        ctrl.window_did_resign_key();
        assert!(!ctrl.credits_clip_view.is_scrolling);
    }
}
