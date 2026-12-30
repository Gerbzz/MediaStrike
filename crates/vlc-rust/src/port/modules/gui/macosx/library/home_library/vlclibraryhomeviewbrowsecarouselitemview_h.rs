//! Pure-Rust port of `modules/gui/macosx/library/home-library/VLCLibraryHomeViewBrowseCarouselItemView.h`.
//!
//! Upstream source: `videolan/vlc` (`modules/gui/macosx/library/home-library/VLCLibraryHomeViewBrowseCarouselItemView.h`)
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.

use std::sync::{Arc, Mutex, Weak};

use crate::prelude::*;

/// Semantic icon tint corresponding to the macOS NSColor selections used by
/// `VLCLibraryHomeViewBrowseCarouselItemView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum BrowseCarouselIconTint {
    #[default]
    SecondaryLabel,
    SystemBlue,
    SystemGreen,
    SystemOrange,
}

/// Optional filesystem/volume metadata resolved asynchronously for `file://` MRLs.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct BrowseCarouselResourceValues {
    pub localized_name: Option<String>,
    pub is_volume: Option<bool>,
    pub is_directory: Option<bool>,
    pub is_ubiquitous_item: Option<bool>,
    pub volume_is_local: Option<bool>,
    pub volume_is_internal: Option<bool>,
    pub volume_localized_name: Option<String>,
}

/// Forward-declared carousel container referenced weakly by
/// `VLCLibraryHomeViewBrowseCarouselItemView` (`@class VLCCarouselView;`).
#[derive(Debug, Default)]
pub struct VlcCarouselView {
    mouse_down_count: Mutex<u64>,
}

impl VlcCarouselView {
    /// Creates a new `VlcCarouselView`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Records a forwarded mouse-down event from a child carousel item view.
    pub fn record_mouse_down(&self) {
        if let Ok(mut count) = self.mouse_down_count.lock() {
            *count = count.saturating_add(1);
        }
    }

    /// Returns the number of forwarded mouse-down events observed by this carousel view.
    pub fn mouse_down_count(&self) -> u64 {
        self.mouse_down_count.lock().map(|c| *c).unwrap_or(0)
    }
}

/// Upstream Objective-C symbol alias for [`VlcCarouselView`].
pub type VLCCarouselView = VlcCarouselView;

/// Pure-Rust representation of `VLCLibraryHomeViewBrowseCarouselItemView : NSButton`.
///
/// Mirrors the declared Objective-C interface properties:
/// - `mrl` (`nonatomic, readwrite, copy`)
/// - `subtitle` (`nonatomic, readonly, copy`)
/// - `carousel_view` (`nonatomic, readwrite, weak, nullable`)
#[derive(Debug, Clone)]
pub struct VlcLibraryHomeViewBrowseCarouselItemView {
    mrl: String,
    subtitle: String,
    carousel_view: Option<Weak<VlcCarouselView>>,
    title: String,
    symbol_name: String,
    icon_tint: BrowseCarouselIconTint,
    tool_tip: String,
    accessibility_label: String,
    accessibility_help: String,
    enabled: bool,
    bordered: bool,
    highlighted: bool,
    needs_display: bool,
    resource_values_request: u64,
}

/// Upstream Objective-C symbol alias for [`VlcLibraryHomeViewBrowseCarouselItemView`].
pub type VLCLibraryHomeViewBrowseCarouselItemView = VlcLibraryHomeViewBrowseCarouselItemView;

impl Default for VlcLibraryHomeViewBrowseCarouselItemView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryHomeViewBrowseCarouselItemView {
    /// Initializes a browse carousel item view matching `initWithFrame:`.
    pub fn new() -> Self {
        let mut view = Self {
            mrl: String::new(),
            subtitle: String::from("Folder"),
            carousel_view: None,
            title: String::new(),
            symbol_name: String::from("folder"),
            icon_tint: BrowseCarouselIconTint::SecondaryLabel,
            tool_tip: String::new(),
            accessibility_label: String::new(),
            accessibility_help: String::new(),
            enabled: true,
            bordered: false,
            highlighted: false,
            needs_display: false,
            resource_values_request: 0,
        };
        view.set_mrl("");
        view
    }

    /// Returns `true`, matching `-[VLCLibraryHomeViewBrowseCarouselItemView isFlipped]`.
    pub const fn is_flipped(&self) -> bool {
        true
    }

    /// Returns the current Media Resource Locator (`mrl`).
    pub fn mrl(&self) -> &str {
        &self.mrl
    }

    /// Sets the Media Resource Locator (`mrl`) and updates derived display state.
    pub fn set_mrl(&mut self, mrl: impl Into<String>) {
        self.mrl = mrl.into();
        self.resource_values_request = self.resource_values_request.wrapping_add(1);
        self.apply_mrl_classification(None);
    }

    /// Validates and sets the Media Resource Locator (`mrl`), rejecting NUL characters.
    pub fn try_set_mrl(&mut self, mrl: &str) -> VlcResult<()> {
        if mrl.bytes().any(|b| b == 0) {
            return Err(VlcError::InvalidArg(
                "mrl must not contain interior NUL bytes".to_string(),
            ));
        }
        self.set_mrl(mrl);
        Ok(())
    }

    /// Applies asynchronously resolved filesystem/volume resource values if the request token matches.
    pub fn apply_resource_values(
        &mut self,
        request_id: u64,
        resource_values: &BrowseCarouselResourceValues,
    ) -> bool {
        if request_id != self.resource_values_request || !Self::is_file_mrl(&self.mrl) {
            return false;
        }
        self.apply_mrl_classification(Some(resource_values));
        true
    }

    /// Returns the current monotonic request generation counter for resource-value lookups.
    pub const fn resource_values_request(&self) -> u64 {
        self.resource_values_request
    }

    /// Read-only item subtitle (`@property (nonatomic, readonly, copy) NSString *subtitle;`).
    pub fn subtitle(&self) -> &str {
        &self.subtitle
    }

    /// Upgrades and returns the weak `carouselView` reference if still alive.
    pub fn carousel_view(&self) -> Option<Arc<VlcCarouselView>> {
        self.carousel_view.as_ref().and_then(Weak::upgrade)
    }

    /// Sets or clears the weak `carouselView` reference.
    pub fn set_carousel_view(&mut self, carousel_view: Option<&Arc<VlcCarouselView>>) {
        self.carousel_view = carousel_view.map(Arc::downgrade);
    }

    /// Returns the resolved display title.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Returns the SF Symbol / icon identifier selected for this item.
    pub fn symbol_name(&self) -> &str {
        &self.symbol_name
    }

    /// Returns the semantic icon tint selected for this item.
    pub const fn icon_tint(&self) -> BrowseCarouselIconTint {
        self.icon_tint
    }

    /// Returns the tooltip string for this item.
    pub fn tool_tip(&self) -> &str {
        &self.tool_tip
    }

    /// Returns the accessibility label (`title`).
    pub fn accessibility_label(&self) -> &str {
        &self.accessibility_label
    }

    /// Returns the accessibility help string (`"<subtitle> — <toolTip>"`).
    pub fn accessibility_help(&self) -> &str {
        &self.accessibility_help
    }

    /// Returns whether the button is enabled.
    pub const fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Enables or disables the button.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Returns whether the button draws a border (`NO` by default).
    pub const fn is_bordered(&self) -> bool {
        self.bordered
    }

    /// Returns whether the button is currently highlighted.
    pub const fn is_highlighted(&self) -> bool {
        self.highlighted
    }

    /// Returns whether the view is marked as needing redraw.
    pub const fn needs_display(&self) -> bool {
        self.needs_display
    }

    /// Handles a mouse-down action, forwarding to `carousel_view` if present and enabled.
    pub fn mouse_down(&mut self) {
        if !self.enabled {
            return;
        }
        if let Some(carousel) = self.carousel_view() {
            self.highlighted = true;
            carousel.record_mouse_down();
            self.highlighted = false;
        }
    }

    /// Exports the item's key display fields into a [`VlcMeta`] map.
    pub fn to_meta(&self) -> VlcMeta {
        let mut meta = VlcMeta::new();
        meta.set("mrl", self.mrl.as_str());
        meta.set("title", self.title.as_str());
        meta.set("subtitle", self.subtitle.as_str());
        meta.set("tooltip", self.tool_tip.as_str());
        meta
    }

    fn is_file_mrl(mrl: &str) -> bool {
        mrl.starts_with('/') || mrl.to_ascii_lowercase().starts_with("file://")
    }

    fn parse_mrl_parts(mrl: &str) -> (Option<String>, Option<String>, String, bool) {
        if mrl.starts_with('/') {
            let trimmed = mrl.trim_end_matches('/');
            let last = if trimmed.is_empty() {
                "/".to_string()
            } else {
                trimmed
                    .rsplit('/')
                    .next()
                    .unwrap_or("")
                    .to_string()
            };
            return (
                Some(String::from("file")),
                None,
                last,
                true,
            );
        }

        if let Some((raw_scheme, rest)) = mrl.split_once("://") {
            let scheme = raw_scheme.to_ascii_lowercase();
            if scheme == "file" {
                let path = rest.strip_prefix("localhost").unwrap_or(rest);
                let trimmed = path.trim_end_matches('/');
                let last = if trimmed.is_empty() && path.starts_with('/') {
                    "/".to_string()
                } else {
                    trimmed
                        .rsplit('/')
                        .next()
                        .unwrap_or("")
                        .to_string()
                };
                return (Some(scheme), None, last, true);
            }

            let (authority, path_part) = match rest.split_once('/') {
                Some((auth, path)) => (auth, path),
                None => (rest, ""),
            };
            let host = authority
                .rsplit('@')
                .next()
                .unwrap_or(authority)
                .split(':')
                .next()
                .unwrap_or("")
                .to_string();
            let trimmed_path = path_part.trim_end_matches('/');
            let last = if trimmed_path.is_empty() {
                String::new()
            } else {
                trimmed_path
                    .rsplit('/')
                    .next()
                    .unwrap_or("")
                    .to_string()
            };
            return (
                Some(scheme),
                if host.is_empty() { None } else { Some(host) },
                last,
                false,
            );
        }

        if let Some((raw_scheme, _)) = mrl.split_once(':') {
            if !raw_scheme.is_empty()
                && raw_scheme
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'-' || b == b'.')
            {
                return (Some(raw_scheme.to_ascii_lowercase()), None, String::new(), false);
            }
        }

        (None, None, String::new(), false)
    }

    fn apply_mrl_classification(&mut self, resource_values: Option<&BrowseCarouselResourceValues>) {
        let (scheme, host, last_path_component, is_file_url) = Self::parse_mrl_parts(&self.mrl);

        self.symbol_name = String::from("folder");
        self.icon_tint = BrowseCarouselIconTint::SecondaryLabel;
        self.subtitle = String::from("Folder");
        self.title = if !last_path_component.is_empty() {
            last_path_component
        } else if let Some(h) = host {
            h
        } else {
            self.mrl.clone()
        };

        if is_file_url {
            if let Some(rv) = resource_values {
                if let Some(localized) = &rv.localized_name {
                    if !localized.is_empty() {
                        self.title = localized.clone();
                    }
                }
                if rv.is_ubiquitous_item == Some(true) {
                    self.subtitle = String::from("Cloud");
                    self.symbol_name = String::from("cloud");
                    self.icon_tint = BrowseCarouselIconTint::SystemBlue;
                } else if rv.is_volume == Some(true) {
                    if let Some(vol_name) = &rv.volume_localized_name {
                        if !vol_name.is_empty() {
                            self.title = vol_name.clone();
                        }
                    }
                    if rv.volume_is_local == Some(false) {
                        self.subtitle = String::from("Network location");
                        self.symbol_name = String::from("server.rack");
                        self.icon_tint = BrowseCarouselIconTint::SystemGreen;
                    } else if rv.volume_is_internal == Some(false) {
                        self.subtitle = String::from("External drive");
                        self.symbol_name = String::from("externaldrive");
                        self.icon_tint = BrowseCarouselIconTint::SystemBlue;
                    } else {
                        self.subtitle = String::from("Local disk");
                        self.symbol_name = String::from("internaldrive");
                    }
                } else if rv.is_directory == Some(false) {
                    self.subtitle = String::from("File");
                    self.symbol_name = String::from("doc");
                }
            }
        } else if let Some(ref s) = scheme {
            match s.as_str() {
                "cdda" => {
                    self.subtitle = String::from("Audio CD");
                    self.symbol_name = String::from("opticaldisc");
                    self.icon_tint = BrowseCarouselIconTint::SystemOrange;
                }
                "dvd" | "dvdnav" => {
                    self.subtitle = String::from("DVD");
                    self.symbol_name = String::from("opticaldisc");
                    self.icon_tint = BrowseCarouselIconTint::SystemOrange;
                }
                "vcd" | "bluray" => {
                    self.subtitle = String::from("Disc");
                    self.symbol_name = String::from("opticaldisc");
                    self.icon_tint = BrowseCarouselIconTint::SystemOrange;
                }
                _ => {
                    self.subtitle = String::from("Network location");
                    self.symbol_name = String::from("server.rack");
                    self.icon_tint = BrowseCarouselIconTint::SystemGreen;
                }
            }
        }

        self.tool_tip = if self.mrl.starts_with('/') {
            self.mrl.clone()
        } else if let Some(path) = self.mrl.strip_prefix("file://") {
            path.strip_prefix("localhost").unwrap_or(path).to_string()
        } else {
            self.mrl.clone()
        };

        self.accessibility_label = self.title.clone();
        self.accessibility_help = format!("{} — {}", self.subtitle, self.tool_tip);
        self.needs_display = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_initialization_matches_header_contract() {
        let view = VlcLibraryHomeViewBrowseCarouselItemView::new();
        assert_eq!(view.mrl(), "");
        assert_eq!(view.subtitle(), "Folder");
        assert!(view.carousel_view().is_none());
        assert!(view.is_flipped());
        assert!(view.is_enabled());
        assert!(!view.is_bordered());
    }

    #[test]
    fn mrl_classification_covers_local_disc_and_network_schemes() {
        let mut view = VlcLibraryHomeViewBrowseCarouselItemView::new();

        view.set_mrl("/Users/vlc/Movies/");
        assert_eq!(view.title(), "Movies");
        assert_eq!(view.subtitle(), "Folder");
        assert_eq!(view.tool_tip(), "/Users/vlc/Movies/");

        let req = view.resource_values_request();
        assert!(view.apply_resource_values(
            req,
            &BrowseCarouselResourceValues {
                is_directory: Some(false),
                localized_name: Some(String::from("Trailer.mkv")),
                ..Default::default()
            }
        ));
        assert_eq!(view.title(), "Trailer.mkv");
        assert_eq!(view.subtitle(), "File");

        view.set_mrl("dvd:///dev/rdisk2");
        assert_eq!(view.subtitle(), "DVD");
        assert_eq!(view.icon_tint(), BrowseCarouselIconTint::SystemOrange);

        view.set_mrl("cdda:///dev/rdisk3");
        assert_eq!(view.subtitle(), "Audio CD");

        view.set_mrl("smb://media-server.local/share/Shows");
        assert_eq!(view.title(), "Shows");
        assert_eq!(view.subtitle(), "Network location");
        assert_eq!(view.icon_tint(), BrowseCarouselIconTint::SystemGreen);
    }

    #[test]
    fn weak_carousel_view_forwards_mouse_down_until_dropped() {
        let carousel = Arc::new(VlcCarouselView::new());
        let mut view = VlcLibraryHomeViewBrowseCarouselItemView::new();
        view.set_carousel_view(Some(&carousel));

        assert!(view.carousel_view().is_some());
        view.mouse_down();
        assert_eq!(carousel.mouse_down_count(), 1);
        assert!(!view.is_highlighted());

        view.set_enabled(false);
        view.mouse_down();
        assert_eq!(carousel.mouse_down_count(), 1);

        drop(carousel);
        assert!(view.carousel_view().is_none());
    }

    #[test]
    fn try_set_mrl_rejects_nul_and_exports_meta() {
        let mut view = VlcLibraryHomeViewBrowseCarouselItemView::new();
        assert!(view.try_set_mrl("/bad\0path").is_err());
        assert!(view.try_set_mrl("bluray:///Volumes/DISC").is_ok());

        let meta = view.to_meta();
        assert_eq!(meta.get("mrl"), Some("bluray:///Volumes/DISC"));
        assert_eq!(meta.get("subtitle"), Some("Disc"));
        assert_eq!(meta.get("title"), Some("DISC"));
    }
}
