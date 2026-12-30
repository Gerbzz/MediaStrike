//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/audio-library/VLCLibraryMusicCompactCarouselCollectionViewItem.m`
//! (with header declarations from
//! `modules/gui/macosx/library/audio-library/VLCLibraryMusicCompactCarouselCollectionViewItem.h`).
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Original author: Claudio Cambra <developer@claudiocambra.com>
//!
//! Licensed under the GNU General Public License, version 2 or later
//! (GPL-2.0-or-later), matching upstream `VLCLibraryMusicCompactCarouselCollectionViewItem.m`.

#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::HashMap;

/// Reuse identifier matching `VLCLibraryMusicCompactCarouselCollectionViewItemIdentifier`.
pub const VLC_LIBRARY_MUSIC_COMPACT_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCLibraryMusicCompactCarouselCollectionViewItemIdentifier";

/// Default compact carousel item width in points (`220.0`).
pub const ITEM_WIDTH: f64 = 220.0;

/// Default compact carousel item height in points (`54.0`).
pub const ITEM_HEIGHT: f64 = 54.0;

/// Square artwork view edge length in points (`42.0`).
pub const ARTWORK_SIZE: f64 = 42.0;

/// `VLCUIUnits.mediumSpacing` (`8.0` pt) used between artwork, title, and duration.
pub const MEDIUM_SPACING: f64 = 8.0;

/// `VLCUIUnits.smallSpacing` (`4.0` pt) used for trailing duration inset.
pub const SMALL_SPACING: f64 = 4.0;

/// Localized fallback string when a media track has no cached or input-item artist.
pub const UNKNOWN_ARTIST_FALLBACK: &str = "Unknown Artist";

/// Localized accessibility action title for playing the represented item.
pub const ACCESSIBILITY_PLAY_ACTION_NAME: &str = "Play";

/// 2D point in Cocoa view coordinates.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size in Cocoa points (`NSSize`).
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

/// Rectangle in Cocoa view coordinates (`NSRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

impl Rect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: Point::new(x, y),
            size: Size::new(width, height),
        }
    }

    /// Returns `true` if `point` lies within `[origin.x, origin.x + size.width]`
    /// and `[origin.y, origin.y + size.height]` with non-negative dimensions.
    pub fn contains(&self, point: Point) -> bool {
        if self.size.width <= 0.0 || self.size.height <= 0.0 {
            return false;
        }
        point.x >= self.origin.x
            && point.x <= self.origin.x + self.size.width
            && point.y >= self.origin.y
            && point.y <= self.origin.y + self.size.height
    }
}

/// Typography role matching `NSFont` VLC additions and monospaced digit fonts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FontStyle {
    CompactSubsectionSubheader,
    SmallSubsectionSubheader,
    MonospacedDigitSmallMedium,
}

/// Semantic text color matching `NSColor` usage.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum TextColor {
    Label,
    SecondaryLabel,
}

/// Text line truncation mode (`NSLineBreakMode`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum LineBreakMode {
    ByTruncatingTail,
}

/// Layout priority matching `NSLayoutPriority`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum LayoutPriority {
    DefaultLow,
    DefaultHigh,
    Required,
}

/// Accessibility role (`NSAccessibilityRole`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum AccessibilityRole {
    None,
    Group,
}

/// Custom accessibility action descriptor (`NSAccessibilityCustomAction`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessibilityCustomAction {
    pub name: String,
    pub selector: String,
}

/// Declarative Auto Layout constraint captured during `loadView`.
#[derive(Debug, Clone, PartialEq)]
pub enum LayoutConstraint {
    LeadingToSuperviewLeading {
        view: &'static str,
        constant: f64,
    },
    LeadingToSiblingTrailing {
        view: &'static str,
        sibling: &'static str,
        constant: f64,
    },
    LeadingToSiblingLeading {
        view: &'static str,
        sibling: &'static str,
        constant: f64,
    },
    TrailingToSiblingLeading {
        view: &'static str,
        sibling: &'static str,
        constant: f64,
    },
    TrailingToSiblingTrailing {
        view: &'static str,
        sibling: &'static str,
        constant: f64,
    },
    TrailingToSuperviewTrailing {
        view: &'static str,
        constant: f64,
    },
    TopToSiblingBottom {
        view: &'static str,
        sibling: &'static str,
        constant: f64,
    },
    BottomToSuperviewCenterY {
        view: &'static str,
        constant: f64,
    },
    CenterYToSuperviewCenterY {
        view: &'static str,
        constant: f64,
    },
    WidthConstant {
        view: &'static str,
        constant: f64,
    },
    HeightConstant {
        view: &'static str,
        constant: f64,
    },
}

/// Cover artwork state displayed inside `VLCImageView`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoverImage {
    NoArtPlaceholder,
    Thumbnail {
        item_id: u64,
        label: String,
        width: u32,
        height: u32,
    },
}

/// Pure-Rust representation of `VLCImageView`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageViewState {
    pub translates_autoresizing_mask_into_constraints: bool,
    pub accessibility_element: bool,
    pub image: Option<CoverImage>,
}

impl Default for ImageViewState {
    fn default() -> Self {
        Self {
            translates_autoresizing_mask_into_constraints: false,
            accessibility_element: false,
            image: None,
        }
    }
}

/// Pure-Rust representation of an `NSTextField` label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextFieldState {
    pub string_value: String,
    pub font: FontStyle,
    pub text_color: TextColor,
    pub line_break_mode: Option<LineBreakMode>,
    pub translates_autoresizing_mask_into_constraints: bool,
    pub accessibility_element: bool,
    pub hidden: bool,
    pub horizontal_compression_resistance: LayoutPriority,
    pub horizontal_hugging_priority: LayoutPriority,
}

impl TextFieldState {
    pub fn label(font: FontStyle, text_color: TextColor, line_break_mode: Option<LineBreakMode>) -> Self {
        Self {
            string_value: String::new(),
            font,
            text_color,
            line_break_mode,
            translates_autoresizing_mask_into_constraints: false,
            accessibility_element: false,
            hidden: false,
            horizontal_compression_resistance: LayoutPriority::DefaultLow,
            horizontal_hugging_priority: LayoutPriority::DefaultLow,
        }
    }
}

/// Pure-Rust representation of `VLCLibraryMusicCompactCarouselItemView`.
///
/// Overrides hit-testing so artwork and text labels inside the cell do not
/// consume the carousel's mouse events.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryMusicCompactCarouselItemView {
    pub frame: Rect,
    pub accessibility_element: bool,
    pub accessibility_role: AccessibilityRole,
    pub accessibility_label: Option<String>,
    pub accessibility_custom_actions: Vec<AccessibilityCustomAction>,
    pub subview_ids: Vec<&'static str>,
    pub constraints: Vec<LayoutConstraint>,
}

impl VlcLibraryMusicCompactCarouselItemView {
    /// Creates the item view with frame `(0, 0, 220, 54)` and accessibility metadata.
    pub fn new(frame: Rect) -> Self {
        Self {
            frame,
            accessibility_element: true,
            accessibility_role: AccessibilityRole::Group,
            accessibility_label: None,
            accessibility_custom_actions: vec![AccessibilityCustomAction {
                name: ACCESSIBILITY_PLAY_ACTION_NAME.to_string(),
                selector: "accessibilityPlayItem".to_string(),
            }],
            subview_ids: Vec::new(),
            constraints: Vec::new(),
        }
    }

    /// Mirrors `-[VLCLibraryMusicCompactCarouselItemView hitTest:]`:
    /// returns `Some(self)` when `point` falls within the view's frame so
    /// artwork and labels never intercept carousel pointer events, or `None`
    /// when outside bounds.
    pub fn hit_test(&self, point: Point) -> Option<&Self> {
        if self.frame.contains(point) {
            Some(self)
        } else {
            None
        }
    }
}

/// Pure-Rust representation of `VLCInputItem` metadata relevant to tracks.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputItem {
    pub artist: Option<String>,
    pub meta: VlcMeta,
}

impl InputItem {
    pub fn with_artist(artist: impl Into<String>) -> Self {
        let artist_str = artist.into();
        let mut meta = VlcMeta::new();
        meta.set("artist", artist_str.clone());
        Self {
            artist: Some(artist_str),
            meta,
        }
    }
}

/// Pure-Rust representation of `VLCMediaLibraryMediaItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaLibraryMediaItem {
    pub library_id: u64,
    pub artist_id: u64,
    pub display_string: String,
    pub duration_string: String,
    pub duration: VlcTick,
    pub input_item: InputItem,
}

impl MediaLibraryMediaItem {
    /// Formats a `VlcTick` duration into `M:SS` or `H:MM:SS` when needed.
    pub fn format_duration(duration: VlcTick) -> String {
        if duration <= VLC_TICK_INVALID {
            return String::new();
        }
        let total_secs = sec_from_vlc_tick(duration).max(0);
        let hours = total_secs / 3600;
        let minutes = (total_secs % 3600) / 60;
        let seconds = total_secs % 60;
        if hours > 0 {
            format!("{hours}:{minutes:02}:{seconds:02}")
        } else {
            format!("{minutes}:{seconds:02}")
        }
    }
}

/// Pure-Rust representation of `VLCMediaLibraryItemProtocol` variants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaLibraryItem {
    Media(MediaLibraryMediaItem),
    Collection {
        library_id: u64,
        display_string: String,
        primary_detail_string: String,
    },
}

impl MediaLibraryItem {
    pub fn library_id(&self) -> u64 {
        match self {
            Self::Media(track) => track.library_id,
            Self::Collection { library_id, .. } => *library_id,
        }
    }

    pub fn display_string(&self) -> &str {
        match self {
            Self::Media(track) => &track.display_string,
            Self::Collection { display_string, .. } => display_string,
        }
    }

    pub fn primary_detail_string(&self) -> &str {
        match self {
            Self::Media(track) => track
                .input_item
                .artist
                .as_deref()
                .unwrap_or(UNKNOWN_ARTIST_FALLBACK),
            Self::Collection {
                primary_detail_string,
                ..
            } => primary_detail_string,
        }
    }
}

/// Pure-Rust representation of `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryRepresentedItem {
    pub item: MediaLibraryItem,
}

impl LibraryRepresentedItem {
    pub fn new(item: MediaLibraryItem) -> Self {
        Self { item }
    }
}

/// Pure-Rust representation of `VLCLibraryNameCache` artist lookup.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LibraryNameCache {
    artists: HashMap<u64, String>,
}

impl LibraryNameCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert_artist(&mut self, artist_id: u64, name: impl Into<String>) {
        self.artists.insert(artist_id, name.into());
    }

    pub fn artist_name_for_id(&self, artist_id: u64) -> Option<&str> {
        self.artists.get(&artist_id).map(|s| s.as_str())
    }
}

/// Pure-Rust port of `VLCLibraryMusicCompactCarouselCollectionViewItem`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryMusicCompactCarouselCollectionViewItem {
    pub view: VlcLibraryMusicCompactCarouselItemView,
    pub cover_image_view: ImageViewState,
    pub title_text_field: TextFieldState,
    pub detail_text_field: TextFieldState,
    pub duration_text_field: TextFieldState,
    pub represented_item: Option<LibraryRepresentedItem>,
    pub pending_thumbnail_item_id: Option<u64>,
    pub play_invocation_count: u64,
    pub last_played_item_id: Option<u64>,
}

impl Default for VlcLibraryMusicCompactCarouselCollectionViewItem {
    fn default() -> Self {
        Self::load_view()
    }
}

impl VlcLibraryMusicCompactCarouselCollectionViewItem {
    /// Mirrors `+[VLCLibraryMusicCompactCarouselCollectionViewItem itemSize]`.
    pub const fn item_size() -> Size {
        Size::new(ITEM_WIDTH, ITEM_HEIGHT)
    }

    /// Mirrors `-[VLCLibraryMusicCompactCarouselCollectionViewItem loadView]`.
    pub fn load_view() -> Self {
        let item_size = Self::item_size();
        let mut view = VlcLibraryMusicCompactCarouselItemView::new(Rect::new(
            0.0,
            0.0,
            item_size.width,
            item_size.height,
        ));

        let cover_image_view = ImageViewState::default();
        let title_text_field = TextFieldState::label(
            FontStyle::CompactSubsectionSubheader,
            TextColor::Label,
            Some(LineBreakMode::ByTruncatingTail),
        );
        let detail_text_field = TextFieldState::label(
            FontStyle::SmallSubsectionSubheader,
            TextColor::SecondaryLabel,
            Some(LineBreakMode::ByTruncatingTail),
        );
        let mut duration_text_field = TextFieldState::label(
            FontStyle::MonospacedDigitSmallMedium,
            TextColor::SecondaryLabel,
            None,
        );
        duration_text_field.horizontal_compression_resistance = LayoutPriority::Required;
        duration_text_field.horizontal_hugging_priority = LayoutPriority::Required;

        view.subview_ids = vec![
            "coverImageView",
            "titleTextField",
            "detailTextField",
            "durationTextField",
        ];

        view.constraints = vec![
            LayoutConstraint::LeadingToSuperviewLeading {
                view: "coverImageView",
                constant: 0.0,
            },
            LayoutConstraint::CenterYToSuperviewCenterY {
                view: "coverImageView",
                constant: 0.0,
            },
            LayoutConstraint::WidthConstant {
                view: "coverImageView",
                constant: ARTWORK_SIZE,
            },
            LayoutConstraint::HeightConstant {
                view: "coverImageView",
                constant: ARTWORK_SIZE,
            },
            LayoutConstraint::LeadingToSiblingTrailing {
                view: "titleTextField",
                sibling: "coverImageView",
                constant: MEDIUM_SPACING,
            },
            LayoutConstraint::TrailingToSiblingLeading {
                view: "titleTextField",
                sibling: "durationTextField",
                constant: -MEDIUM_SPACING,
            },
            LayoutConstraint::BottomToSuperviewCenterY {
                view: "titleTextField",
                constant: 0.0,
            },
            LayoutConstraint::LeadingToSiblingLeading {
                view: "detailTextField",
                sibling: "titleTextField",
                constant: 0.0,
            },
            LayoutConstraint::TrailingToSiblingTrailing {
                view: "detailTextField",
                sibling: "titleTextField",
                constant: 0.0,
            },
            LayoutConstraint::TopToSiblingBottom {
                view: "detailTextField",
                sibling: "titleTextField",
                constant: 0.0,
            },
            LayoutConstraint::TrailingToSuperviewTrailing {
                view: "durationTextField",
                constant: -SMALL_SPACING,
            },
            LayoutConstraint::CenterYToSuperviewCenterY {
                view: "durationTextField",
                constant: 0.0,
            },
        ];

        Self {
            view,
            cover_image_view,
            title_text_field,
            detail_text_field,
            duration_text_field,
            represented_item: None,
            pending_thumbnail_item_id: None,
            play_invocation_count: 0,
            last_played_item_id: None,
        }
    }

    /// Assigns `represented_item` and refreshes UI fields via `update_representation`.
    pub fn set_represented_item(
        &mut self,
        represented_item: Option<LibraryRepresentedItem>,
        name_cache: &LibraryNameCache,
    ) {
        self.represented_item = represented_item;
        self.update_representation(name_cache);
    }

    /// Mirrors `-[VLCLibraryMusicCompactCarouselCollectionViewItem prepareForReuse]`.
    pub fn prepare_for_reuse(&mut self, name_cache: &LibraryNameCache) {
        self.represented_item = None;
        self.update_representation(name_cache);
    }

    /// Mirrors `-[VLCLibraryMusicCompactCarouselCollectionViewItem updateRepresentation]`.
    pub fn update_representation(&mut self, name_cache: &LibraryNameCache) {
        let Some(item) = self.represented_item.as_ref().map(|rep| &rep.item) else {
            self.title_text_field.string_value.clear();
            self.detail_text_field.string_value.clear();
            self.duration_text_field.string_value.clear();
            self.duration_text_field.hidden = true;
            self.cover_image_view.image = None;
            self.view.accessibility_label = None;
            self.pending_thumbnail_item_id = None;
            return;
        };

        let (detail, duration) = match item {
            MediaLibraryItem::Media(track) => {
                let mut resolved_detail = name_cache
                    .artist_name_for_id(track.artist_id)
                    .unwrap_or("")
                    .to_string();
                if resolved_detail.is_empty() {
                    resolved_detail = track
                        .input_item
                        .artist
                        .as_deref()
                        .unwrap_or("")
                        .to_string();
                }
                if resolved_detail.is_empty() {
                    resolved_detail = UNKNOWN_ARTIST_FALLBACK.to_string();
                }
                (resolved_detail, track.duration_string.clone())
            }
            MediaLibraryItem::Collection {
                primary_detail_string,
                ..
            } => (primary_detail_string.clone(), String::new()),
        };

        let display_string = item.display_string().to_string();
        let duration_hidden = duration.is_empty();

        self.title_text_field.string_value = display_string.clone();
        self.detail_text_field.string_value = detail.clone();
        self.duration_text_field.string_value = duration.clone();
        self.duration_text_field.hidden = duration_hidden;

        self.view.accessibility_label = Some(if duration_hidden {
            format!("{display_string}, {detail}")
        } else {
            format!("{display_string}, {detail}, {duration}")
        });

        self.cover_image_view.image = Some(CoverImage::NoArtPlaceholder);
        self.pending_thumbnail_item_id = Some(item.library_id());
    }

    /// Mirrors the weak-self completion guard in `thumbnailForLibraryItem:withCompletion:`:
    /// updates `cover_image_view.image` only when the item is still displaying `expected_item_id`.
    pub fn complete_thumbnail_load(
        &mut self,
        expected_item_id: u64,
        thumbnail: CoverImage,
    ) -> VlcResult<bool> {
        let Some(current_id) = self.represented_item.as_ref().map(|r| r.item.library_id()) else {
            return Ok(false);
        };
        if current_id != expected_item_id {
            return Ok(false);
        }
        if matches!(thumbnail, CoverImage::Thumbnail { item_id, .. } if item_id != expected_item_id)
        {
            return Err(VlcError::InvalidArg(
                "thumbnail item_id does not match expected_item_id".to_string(),
            ));
        }
        self.cover_image_view.image = Some(thumbnail);
        self.pending_thumbnail_item_id = None;
        Ok(true)
    }

    /// Mirrors `-[VLCLibraryMusicCompactCarouselCollectionViewItem accessibilityPlayItem]`.
    pub fn accessibility_play_item(&mut self) -> bool {
        let Some(item_id) = self.represented_item.as_ref().map(|r| r.item.library_id()) else {
            return false;
        };
        self.play_invocation_count = self.play_invocation_count.saturating_add(1);
        self.last_played_item_id = Some(item_id);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_track(library_id: u64, artist_id: u64, input_artist: Option<&str>, duration: &str) -> MediaLibraryItem {
        MediaLibraryItem::Media(MediaLibraryMediaItem {
            library_id,
            artist_id,
            display_string: format!("Track {library_id}"),
            duration_string: duration.to_string(),
            duration: vlc_tick_from_sec(215),
            input_item: InputItem {
                artist: input_artist.map(ToString::to_string),
                meta: VlcMeta::new(),
            },
        })
    }

    #[test]
    fn test_item_size_constraints_and_hit_test() {
        let size = VlcLibraryMusicCompactCarouselCollectionViewItem::item_size();
        assert_eq!(size, Size::new(220.0, 54.0));

        let item = VlcLibraryMusicCompactCarouselCollectionViewItem::load_view();
        assert_eq!(
            VLC_LIBRARY_MUSIC_COMPACT_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER,
            "VLCLibraryMusicCompactCarouselCollectionViewItemIdentifier"
        );
        assert!(item.view.accessibility_element);
        assert_eq!(item.view.accessibility_role, AccessibilityRole::Group);
        assert_eq!(item.view.constraints.len(), 12);
        assert_eq!(
            item.duration_text_field.horizontal_compression_resistance,
            LayoutPriority::Required
        );
        assert_eq!(
            item.duration_text_field.horizontal_hugging_priority,
            LayoutPriority::Required
        );

        assert!(item.view.hit_test(Point::new(10.0, 10.0)).is_some());
        assert!(item.view.hit_test(Point::new(220.0, 54.0)).is_some());
        assert!(item.view.hit_test(Point::new(-1.0, 10.0)).is_none());
        assert!(item.view.hit_test(Point::new(221.0, 10.0)).is_none());
    }

    #[test]
    fn test_update_representation_artist_resolution_fallbacks() {
        let mut cache = LibraryNameCache::new();
        cache.insert_artist(42, "Cached Artist");

        let mut cell = VlcLibraryMusicCompactCarouselCollectionViewItem::load_view();

        // 1. Cached artist takes precedence over input item artist
        cell.set_represented_item(
            Some(LibraryRepresentedItem::new(sample_track(
                1,
                42,
                Some("Input Artist"),
                "3:35",
            ))),
            &cache,
        );
        assert_eq!(cell.title_text_field.string_value, "Track 1");
        assert_eq!(cell.detail_text_field.string_value, "Cached Artist");
        assert_eq!(cell.duration_text_field.string_value, "3:35");
        assert!(!cell.duration_text_field.hidden);
        assert_eq!(
            cell.view.accessibility_label.as_deref(),
            Some("Track 1, Cached Artist, 3:35")
        );
        assert_eq!(cell.cover_image_view.image, Some(CoverImage::NoArtPlaceholder));

        // 2. Falls back to input_item.artist when name cache misses or is empty
        cache.insert_artist(99, "");
        cell.set_represented_item(
            Some(LibraryRepresentedItem::new(sample_track(
                2,
                99,
                Some("Input Artist"),
                "4:10",
            ))),
            &cache,
        );
        assert_eq!(cell.detail_text_field.string_value, "Input Artist");

        // 3. Falls back to "Unknown Artist" when both cache and input_item.artist are empty
        cell.set_represented_item(
            Some(LibraryRepresentedItem::new(sample_track(3, 777, Some(""), ""))),
            &cache,
        );
        assert_eq!(cell.detail_text_field.string_value, UNKNOWN_ARTIST_FALLBACK);
        assert!(cell.duration_text_field.hidden);
        assert_eq!(
            cell.view.accessibility_label.as_deref(),
            Some("Track 3, Unknown Artist")
        );
    }

    #[test]
    fn test_collection_item_and_prepare_for_reuse() {
        let cache = LibraryNameCache::new();
        let mut cell = VlcLibraryMusicCompactCarouselCollectionViewItem::load_view();

        cell.set_represented_item(
            Some(LibraryRepresentedItem::new(MediaLibraryItem::Collection {
                library_id: 10,
                display_string: "Kind of Blue".to_string(),
                primary_detail_string: "Miles Davis".to_string(),
            })),
            &cache,
        );

        assert_eq!(cell.title_text_field.string_value, "Kind of Blue");
        assert_eq!(cell.detail_text_field.string_value, "Miles Davis");
        assert_eq!(cell.duration_text_field.string_value, "");
        assert!(cell.duration_text_field.hidden);
        assert_eq!(
            cell.view.accessibility_label.as_deref(),
            Some("Kind of Blue, Miles Davis")
        );

        cell.prepare_for_reuse(&cache);
        assert!(cell.represented_item.is_none());
        assert_eq!(cell.title_text_field.string_value, "");
        assert_eq!(cell.detail_text_field.string_value, "");
        assert_eq!(cell.duration_text_field.string_value, "");
        assert!(cell.duration_text_field.hidden);
        assert_eq!(cell.cover_image_view.image, None);
        assert_eq!(cell.view.accessibility_label, None);
    }

    #[test]
    fn test_thumbnail_guard_and_accessibility_play() {
        let cache = LibraryNameCache::new();
        let mut cell = VlcLibraryMusicCompactCarouselCollectionViewItem::load_view();

        // Play fails when no represented item is set
        assert!(!cell.accessibility_play_item());
        assert_eq!(cell.play_invocation_count, 0);

        cell.set_represented_item(
            Some(LibraryRepresentedItem::new(sample_track(
                55,
                1,
                Some("Artist"),
                "2:45",
            ))),
            &cache,
        );

        // Stale thumbnail from previous item id must be ignored
        let applied_stale = cell
            .complete_thumbnail_load(
                12,
                CoverImage::Thumbnail {
                    item_id: 12,
                    label: "old".to_string(),
                    width: 42,
                    height: 42,
                },
            )
            .unwrap();
        assert!(!applied_stale);
        assert_eq!(cell.cover_image_view.image, Some(CoverImage::NoArtPlaceholder));

        // Matching thumbnail updates coverImageView
        let applied_current = cell
            .complete_thumbnail_load(
                55,
                CoverImage::Thumbnail {
                    item_id: 55,
                    label: "cover".to_string(),
                    width: 42,
                    height: 42,
                },
            )
            .unwrap();
        assert!(applied_current);
        assert!(matches!(
            cell.cover_image_view.image,
            Some(CoverImage::Thumbnail { item_id: 55, .. })
        ));

        assert!(cell.accessibility_play_item());
        assert_eq!(cell.play_invocation_count, 1);
        assert_eq!(cell.last_played_item_id, Some(55));
        assert_eq!(
            MediaLibraryMediaItem::format_duration(vlc_tick_from_sec(215)),
            "3:35"
        );
    }
}
