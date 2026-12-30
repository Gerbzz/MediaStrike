//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/home-library/VLCLibraryHomeViewBrowseCarouselItemView.m`.
//!
//! Copyright (C) 2026 VLC authors and VideoLAN.
//! Ported from upstream GPL-2.0-or-later / LGPL-2.1-or-later VLC source.

use crate::prelude::*;

/// Compact card width from `VLCUIUnits.libraryCompactCardSize`.
pub const LIBRARY_COMPACT_CARD_WIDTH: f64 = 200.0;

/// Compact card height from `VLCUIUnits.libraryCompactCardSize`.
pub const LIBRARY_COMPACT_CARD_HEIGHT: f64 = 72.0;

/// Default intrinsic size of a browse carousel item view.
pub const LIBRARY_COMPACT_CARD_SIZE: Size = Size {
    width: LIBRARY_COMPACT_CARD_WIDTH,
    height: LIBRARY_COMPACT_CARD_HEIGHT,
};

/// 2D size mirroring `NSSize` / `CGSize`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// 2D rectangle mirroring `NSRect` / `CGRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Button behavior mirroring `NSButtonType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ButtonType {
    #[default]
    MomentaryPushIn,
}

/// Focus ring drawing mode mirroring `NSFocusRingType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FocusRingType {
    None,
    Default,
    #[default]
    Exterior,
}

/// Semantic icon tint colors matching `NSColor` properties used in `updateContentWithURL:resourceValues:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum IconTint {
    #[default]
    SecondaryLabel,
    SystemBlue,
    SystemGreen,
    SystemOrange,
}

/// Fallback AppKit image names (`NSImageName*`) for pre-macOS 11 systems.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FallbackImageName {
    #[default]
    Folder,
    Network,
    Computer,
    MultipleDocuments,
    FolderBurnable,
}

impl FallbackImageName {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Folder => "NSFolder",
            Self::Network => "NSNetwork",
            Self::Computer => "NSComputer",
            Self::MultipleDocuments => "NSMultipleDocuments",
            Self::FolderBurnable => "NSFolderBurnable",
        }
    }
}

/// Cell state mirroring `VLCLibraryHomeViewBrowseCarouselItemCell`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BrowseCarouselItemCell {
    pub subtitle: String,
    pub icon_tint: IconTint,
}

/// Lightweight parsed URL/MRL representation matching `NSURL` fields inspected by the item view.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ParsedUrl {
    pub raw: String,
    pub scheme: Option<String>,
    pub host: Option<String>,
    pub path: String,
    pub last_path_component: String,
    pub is_file_url: bool,
    pub is_directory_hint: bool,
}

impl ParsedUrl {
    /// Parses an MRL string using the same file-path vs URL distinction as `setMrl:`.
    ///
    /// Strings starting with `/` are treated as local filesystem paths (`NSURL fileURLWithPath:isDirectory:`);
    /// other strings are parsed as URLs (`NSURL URLWithString:`).
    pub fn parse(mrl: &str) -> Self {
        if mrl.starts_with('/') {
            return Self {
                raw: mrl.to_owned(),
                scheme: Some("file".to_owned()),
                host: None,
                path: mrl.to_owned(),
                last_path_component: extract_last_path_component(mrl),
                is_file_url: true,
                is_directory_hint: mrl.ends_with('/'),
            };
        }

        let Some(colon_idx) = mrl.find(':') else {
            return Self {
                raw: mrl.to_owned(),
                scheme: None,
                host: None,
                path: mrl.to_owned(),
                last_path_component: extract_last_path_component(mrl),
                is_file_url: false,
                is_directory_hint: false,
            };
        };

        let raw_scheme = &mrl[..colon_idx];
        if raw_scheme.is_empty()
            || !raw_scheme
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
        {
            return Self {
                raw: mrl.to_owned(),
                scheme: None,
                host: None,
                path: mrl.to_owned(),
                last_path_component: extract_last_path_component(mrl),
                is_file_url: false,
                is_directory_hint: false,
            };
        }

        let scheme = raw_scheme.to_ascii_lowercase();
        let is_file_url = scheme == "file";
        let after_colon = &mrl[colon_idx + 1..];

        let (host, path) = if let Some(after_slashes) = after_colon.strip_prefix("//") {
            let authority_end = after_slashes
                .find(['/', '?', '#'])
                .unwrap_or(after_slashes.len());
            let authority = &after_slashes[..authority_end];
            let remainder = &after_slashes[authority_end..];
            let path_part = remainder
                .split(['?', '#'])
                .next()
                .unwrap_or("")
                .to_owned();
            (parse_host(authority), path_part)
        } else {
            let path_part = after_colon
                .split(['?', '#'])
                .next()
                .unwrap_or("")
                .to_owned();
            (None, path_part)
        };

        let last_path_component = extract_last_path_component(&path);
        let is_directory_hint = path.ends_with('/');

        Self {
            raw: mrl.to_owned(),
            scheme: Some(scheme),
            host,
            path,
            last_path_component,
            is_file_url,
            is_directory_hint,
        }
    }
}

fn parse_host(authority: &str) -> Option<String> {
    if authority.is_empty() {
        return None;
    }
    let host_port = authority
        .rsplit_once('@')
        .map_or(authority, |(_, right)| right);
    if host_port.is_empty() {
        return None;
    }
    let host = if host_port.starts_with('[') {
        host_port
            .find(']')
            .map_or(host_port, |end| &host_port[..=end])
    } else {
        host_port.split(':').next().unwrap_or(host_port)
    };
    if host.is_empty() {
        None
    } else {
        Some(host.to_owned())
    }
}

fn extract_last_path_component(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() {
        return "/".to_owned();
    }
    match trimmed.rsplit_once('/') {
        Some((_, last)) => last.to_owned(),
        None => trimmed.to_owned(),
    }
}

/// Resource attributes fetched asynchronously for local file URLs (`NSURLResourceKey`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct UrlResourceValues {
    pub localized_name: Option<String>,
    pub is_volume: Option<bool>,
    pub is_directory: Option<bool>,
    pub is_ubiquitous_item: Option<bool>,
    pub volume_is_local: Option<bool>,
    pub volume_is_internal: Option<bool>,
    pub volume_localized_name: Option<String>,
}

/// Mouse event payload passed to `mouse_down`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct MouseEvent {
    pub x: f64,
    pub y: f64,
    pub click_count: u32,
}

/// Outcome of `mouse_down` event handling.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MouseDownAction {
    IgnoredDisabled,
    ForwardedToSuper,
    ForwardedToCarousel,
}

/// Carousel delegate target receiving forwarded mouse-down events.
pub trait CarouselEventTarget {
    fn on_carousel_mouse_down(&mut self, event: MouseEvent);
}

/// Pure-Rust representation of `VLCLibraryHomeViewBrowseCarouselItemView`.
#[derive(Debug, Clone, PartialEq)]
pub struct BrowseCarouselItemView {
    pub frame: Rect,
    pub button_type: ButtonType,
    pub bordered: bool,
    pub focus_ring_type: FocusRingType,
    pub enabled: bool,
    pub highlighted: bool,
    pub needs_display: bool,
    pub macos_11_or_later: bool,
    pub mrl: String,
    pub title: String,
    pub symbol_name: String,
    pub fallback_image_name: FallbackImageName,
    pub image_name: String,
    pub tool_tip: String,
    pub accessibility_label: String,
    pub accessibility_help: String,
    pub cell: BrowseCarouselItemCell,
    resource_values_request: u64,
}

impl Default for BrowseCarouselItemView {
    fn default() -> Self {
        Self::new(Rect::default())
    }
}

impl BrowseCarouselItemView {
    /// Returns the Objective-C cell class name (`+cellClass`).
    pub const fn cell_class_name() -> &'static str {
        "VLCLibraryHomeViewBrowseCarouselItemCell"
    }

    /// Creates a new item view matching `-initWithFrame:`.
    pub fn new(frame: Rect) -> Self {
        let mut view = Self {
            frame,
            button_type: ButtonType::MomentaryPushIn,
            bordered: false,
            focus_ring_type: FocusRingType::Exterior,
            enabled: true,
            highlighted: false,
            needs_display: false,
            macos_11_or_later: true,
            mrl: String::new(),
            title: String::new(),
            symbol_name: String::new(),
            fallback_image_name: FallbackImageName::Folder,
            image_name: String::new(),
            tool_tip: String::new(),
            accessibility_label: String::new(),
            accessibility_help: String::new(),
            cell: BrowseCarouselItemCell::default(),
            resource_values_request: 0,
        };
        view.set_mrl("");
        view
    }

    /// Mirrors `-isFlipped` returning `YES`.
    pub const fn is_flipped(&self) -> bool {
        true
    }

    /// Mirrors `-intrinsicContentSize` returning `VLCUIUnits.libraryCompactCardSize`.
    pub const fn intrinsic_content_size(&self) -> Size {
        LIBRARY_COMPACT_CARD_SIZE
    }

    /// Returns the cell subtitle (`-subtitle`).
    pub fn subtitle(&self) -> &str {
        &self.cell.subtitle
    }

    /// Returns the current async resource-values request generation counter.
    pub const fn current_request_id(&self) -> u64 {
        self.resource_values_request
    }

    /// Handles `-mouseDown:`, highlighting during carousel forwarding when enabled.
    pub fn mouse_down(
        &mut self,
        event: MouseEvent,
        carousel: Option<&mut dyn CarouselEventTarget>,
    ) -> MouseDownAction {
        if !self.enabled {
            return MouseDownAction::IgnoredDisabled;
        }
        let Some(carousel_view) = carousel else {
            return MouseDownAction::ForwardedToSuper;
        };
        self.highlighted = true;
        carousel_view.on_carousel_mouse_down(event);
        self.highlighted = false;
        MouseDownAction::ForwardedToCarousel
    }

    /// Updates the MRL (`-setMrl:`), refreshing display metadata immediately and
    /// returning `Some(request_id)` when an async file-URL resource lookup is needed.
    pub fn set_mrl(&mut self, mrl: impl Into<String>) -> Option<u64> {
        self.mrl = mrl.into();
        self.resource_values_request = self.resource_values_request.wrapping_add(1);
        let request = self.resource_values_request;
        let url = ParsedUrl::parse(&self.mrl);
        self.update_content_with_url(&url, None);
        if url.is_file_url {
            Some(request)
        } else {
            None
        }
    }

    /// Applies asynchronously resolved `NSURLResourceKey` values if `request_id` is still current.
    ///
    /// Returns `true` when the values were non-empty and applied; `false` if ignored/stale.
    pub fn apply_async_resource_values(
        &mut self,
        request_id: u64,
        url: &ParsedUrl,
        resource_values: Option<&UrlResourceValues>,
    ) -> bool {
        let Some(values) = resource_values else {
            return false;
        };
        if self.resource_values_request != request_id {
            return false;
        }
        self.update_content_with_url(url, Some(values));
        true
    }

    /// Updates title, subtitle, symbol, fallback icon, tint, tooltip, and accessibility metadata
    /// from the parsed URL and optional filesystem resource values (`-updateContentWithURL:resourceValues:`).
    pub fn update_content_with_url(
        &mut self,
        url: &ParsedUrl,
        resource_values: Option<&UrlResourceValues>,
    ) {
        let scheme = url.scheme.as_deref().unwrap_or("");
        let mut symbol_name = "folder";
        let mut fallback_image_name = FallbackImageName::Folder;

        self.cell.icon_tint = IconTint::SecondaryLabel;
        self.cell.subtitle = "Folder".to_owned();
        self.title = if !url.last_path_component.is_empty() {
            url.last_path_component.clone()
        } else if let Some(host) = url.host.as_deref().filter(|h| !h.is_empty()) {
            host.to_owned()
        } else {
            self.mrl.clone()
        };

        if url.is_file_url {
            if let Some(values) = resource_values {
                if let Some(localized_name) =
                    values.localized_name.as_deref().filter(|s| !s.is_empty())
                {
                    self.title = localized_name.to_owned();
                }

                if values.is_ubiquitous_item == Some(true) {
                    self.cell.subtitle = "Cloud".to_owned();
                    symbol_name = "cloud";
                    self.cell.icon_tint = IconTint::SystemBlue;
                } else if values.is_volume == Some(true) {
                    if let Some(volume_name) = values
                        .volume_localized_name
                        .as_deref()
                        .filter(|s| !s.is_empty())
                    {
                        self.title = volume_name.to_owned();
                    }

                    if values.volume_is_local == Some(false) {
                        self.cell.subtitle = "Network location".to_owned();
                        symbol_name = "server.rack";
                        fallback_image_name = FallbackImageName::Network;
                        self.cell.icon_tint = IconTint::SystemGreen;
                    } else if values.volume_is_internal == Some(false) {
                        self.cell.subtitle = "External drive".to_owned();
                        symbol_name = "externaldrive";
                        fallback_image_name = FallbackImageName::Computer;
                        self.cell.icon_tint = IconTint::SystemBlue;
                    } else {
                        self.cell.subtitle = "Local disk".to_owned();
                        symbol_name = "internaldrive";
                        fallback_image_name = FallbackImageName::Computer;
                    }
                } else if values.is_directory == Some(false) {
                    self.cell.subtitle = "File".to_owned();
                    symbol_name = "doc";
                    fallback_image_name = FallbackImageName::MultipleDocuments;
                }
            }
        } else if matches!(scheme, "dvd" | "dvdnav" | "cdda" | "vcd" | "bluray") {
            self.cell.subtitle = match scheme {
                "cdda" => "Audio CD",
                "dvd" | "dvdnav" => "DVD",
                _ => "Disc",
            }
            .to_owned();
            symbol_name = "opticaldisc";
            fallback_image_name = FallbackImageName::FolderBurnable;
            self.cell.icon_tint = IconTint::SystemOrange;
        } else if !scheme.is_empty() {
            self.cell.subtitle = "Network location".to_owned();
            symbol_name = "server.rack";
            fallback_image_name = FallbackImageName::Network;
            self.cell.icon_tint = IconTint::SystemGreen;
        }

        self.symbol_name = symbol_name.to_owned();
        self.fallback_image_name = fallback_image_name;
        self.image_name = if self.macos_11_or_later {
            symbol_name.to_owned()
        } else {
            fallback_image_name.as_str().to_owned()
        };
        self.tool_tip = if url.is_file_url {
            url.path.clone()
        } else {
            self.mrl.clone()
        };
        self.accessibility_label = self.title.clone();
        self.accessibility_help = format!("{} — {}", self.cell.subtitle, self.tool_tip);
        self.needs_display = true;
    }

    /// Exports the current item display fields into a `VlcMeta` snapshot.
    pub fn to_vlc_meta(&self) -> VlcMeta {
        let mut meta = VlcMeta::new();
        meta.set("title", &self.title);
        meta.set("subtitle", &self.cell.subtitle);
        meta.set("url", &self.mrl);
        meta
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockCarousel {
        events: Vec<MouseEvent>,
        saw_highlighted: bool,
    }

    impl CarouselEventTarget for MockCarousel {
        fn on_carousel_mouse_down(&mut self, event: MouseEvent) {
            self.saw_highlighted = true;
            self.events.push(event);
        }
    }

    #[test]
    fn defaults_and_intrinsic_size_match_upstream() {
        let view = BrowseCarouselItemView::new(Rect::new(0.0, 0.0, 100.0, 50.0));
        assert_eq!(
            BrowseCarouselItemView::cell_class_name(),
            "VLCLibraryHomeViewBrowseCarouselItemCell"
        );
        assert_eq!(view.button_type, ButtonType::MomentaryPushIn);
        assert!(!view.bordered);
        assert_eq!(view.focus_ring_type, FocusRingType::Exterior);
        assert!(view.is_flipped());
        assert_eq!(
            view.intrinsic_content_size(),
            Size::new(200.0, 72.0)
        );
        assert_eq!(view.mrl, "");
        assert_eq!(view.subtitle(), "Folder");
    }

    #[test]
    fn local_file_and_stale_async_resource_values_behave_accurately() {
        let mut view = BrowseCarouselItemView::default();
        let req1 = view.set_mrl("/Volumes/ExternalSSD/").expect("file URL requests async values");
        assert_eq!(view.title, "ExternalSSD");
        assert_eq!(view.tool_tip, "/Volumes/ExternalSSD/");
        assert_eq!(view.subtitle(), "Folder");

        // Supersede request 1 with a new MRL before req1 completes.
        let req2 = view.set_mrl("/Users/alice/video.mkv").expect("file URL requests async values");
        assert_ne!(req1, req2);

        let stale_url = ParsedUrl::parse("/Volumes/ExternalSSD/");
        let vol_values = UrlResourceValues {
            is_volume: Some(true),
            volume_is_local: Some(true),
            volume_is_internal: Some(false),
            volume_localized_name: Some("ExternalSSD".to_owned()),
            ..Default::default()
        };
        assert!(!view.apply_async_resource_values(req1, &stale_url, Some(&vol_values)));
        assert_eq!(view.title, "video.mkv");

        let current_url = ParsedUrl::parse("/Users/alice/video.mkv");
        let file_values = UrlResourceValues {
            localized_name: Some("video.mkv".to_owned()),
            is_directory: Some(false),
            ..Default::default()
        };
        assert!(view.apply_async_resource_values(req2, &current_url, Some(&file_values)));
        assert_eq!(view.subtitle(), "File");
        assert_eq!(view.symbol_name, "doc");
        assert_eq!(view.fallback_image_name, FallbackImageName::MultipleDocuments);
        assert_eq!(view.accessibility_help, "File — /Users/alice/video.mkv");
    }

    #[test]
    fn volume_cloud_disc_and_network_schemes_classify_correctly() {
        let mut view = BrowseCarouselItemView::default();

        // Disc schemes
        assert_eq!(view.set_mrl("cdda:///dev/disk3"), None);
        assert_eq!(view.subtitle(), "Audio CD");
        assert_eq!(view.symbol_name, "opticaldisc");
        assert_eq!(view.cell.icon_tint, IconTint::SystemOrange);

        assert_eq!(view.set_mrl("DVDNAV:///dev/rdisk2"), None);
        assert_eq!(view.subtitle(), "DVD");

        assert_eq!(view.set_mrl("bluray:///Volumes/Movie"), None);
        assert_eq!(view.subtitle(), "Disc");

        // Network scheme without path falls back to host for title
        assert_eq!(view.set_mrl("smb://nas.local"), None);
        assert_eq!(view.title, "nas.local");
        assert_eq!(view.subtitle(), "Network location");
        assert_eq!(view.symbol_name, "server.rack");
        assert_eq!(view.cell.icon_tint, IconTint::SystemGreen);
        assert_eq!(view.to_vlc_meta().get("title"), Some("nas.local"));

        // Ubiquitous cloud file with fallback icon mode
        view.macos_11_or_later = false;
        let req = view.set_mrl("/Users/alice/iCloud/clip.mov").unwrap();
        let url = ParsedUrl::parse("/Users/alice/iCloud/clip.mov");
        let cloud_values = UrlResourceValues {
            is_ubiquitous_item: Some(true),
            ..Default::default()
        };
        assert!(view.apply_async_resource_values(req, &url, Some(&cloud_values)));
        assert_eq!(view.subtitle(), "Cloud");
        assert_eq!(view.cell.icon_tint, IconTint::SystemBlue);
        assert_eq!(view.image_name, "NSFolder");
    }

    #[test]
    fn mouse_down_respects_enabled_and_forwards_to_carousel() {
        let mut view = BrowseCarouselItemView::default();
        let mut carousel = MockCarousel {
            events: Vec::new(),
            saw_highlighted: false,
        };
        let ev = MouseEvent {
            x: 12.0,
            y: 24.0,
            click_count: 1,
        };

        assert_eq!(
            view.mouse_down(ev, Some(&mut carousel)),
            MouseDownAction::ForwardedToCarousel
        );
        assert!(carousel.saw_highlighted);
        assert_eq!(carousel.events, vec![ev]);
        assert!(!view.highlighted);

        assert_eq!(view.mouse_down(ev, None), MouseDownAction::ForwardedToSuper);

        view.enabled = false;
        assert_eq!(
            view.mouse_down(ev, Some(&mut carousel)),
            MouseDownAction::IgnoredDisabled
        );
        assert_eq!(carousel.events.len(), 1);
    }
}
