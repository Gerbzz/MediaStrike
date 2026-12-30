//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/audio-library/VLCLibraryMusicCompactCarouselCollectionViewItem.h`.
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`)
//!   (compatible with MediaStrike's `LGPL-2.1-or-later` / `GPL-2.0-or-later` upstream provenance).
//!
//! Declares [`VlcLibraryMusicCompactCarouselCollectionViewItem`], a compact horizontal
//! collection view item subclass of `VLCLibraryCarouselCollectionViewItem` used in the
//! macOS audio library carousel, along with [`VLC_LIBRARY_MUSIC_COMPACT_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER`],
//! [`NsSize`], and [`VlcLibraryMusicCompactCarouselCollectionViewItem::item_size`].

use std::fmt;

use crate::prelude::*;

/// Collection view reuse identifier matching
/// `extern NSString * const VLCLibraryMusicCompactCarouselCollectionViewItemIdentifier`.
pub const VLC_LIBRARY_MUSIC_COMPACT_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCLibraryMusicCompactCarouselCollectionViewItemIdentifier";

/// Default compact carousel item width in AppKit points (`+ (NSSize)itemSize`).
pub const COMPACT_CAROUSEL_ITEM_WIDTH: f64 = 220.0;

/// Default compact carousel item height in AppKit points (`+ (NSSize)itemSize`).
pub const COMPACT_CAROUSEL_ITEM_HEIGHT: f64 = 54.0;

/// Square cover artwork side length in AppKit points (`artworkSize`).
pub const COMPACT_CAROUSEL_ARTWORK_SIZE: f64 = 42.0;

/// Placeholder image identifier matching `NSImage.VLCNoArtImage`.
pub const VLC_NO_ART_IMAGE_NAME: &str = "VLCNoArtImage";

/// Fallback artist label matching `_NS("Unknown Artist")`.
pub const UNKNOWN_ARTIST_LABEL: &str = "Unknown Artist";

/// Pure-Rust representation of AppKit's `NSSize`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsSize {
    /// Width in points.
    pub width: f64,
    /// Height in points.
    pub height: f64,
}

impl NsSize {
    /// Creates an [`NsSize`] with the given dimensions (`NSMakeSize`).
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

impl fmt::Display for NsSize {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}x{}", self.width, self.height)
    }
}

/// Pure-Rust representation of AppKit's `NSRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsRect {
    /// Origin X coordinate in points.
    pub x: f64,
    /// Origin Y coordinate in points.
    pub y: f64,
    /// Rectangle width in points.
    pub width: f64,
    /// Rectangle height in points.
    pub height: f64,
}

impl NsRect {
    /// Creates an [`NsRect`] from origin and size (`NSMakeRect`).
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Creates an [`NsRect`] at `(0.0, 0.0)` with `size`.
    pub const fn from_size(size: NsSize) -> Self {
        Self::new(0.0, 0.0, size.width, size.height)
    }
}

/// Pure-Rust representation of `@class VLCImageView`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcImageView {
    /// Currently displayed cover artwork identifier or path (`image`).
    pub image: Option<String>,
    /// Whether the image view is hidden (`hidden`).
    pub hidden: bool,
    /// Whether this view exposes itself as an accessibility element.
    pub accessibility_element: bool,
}

impl VlcImageView {
    /// Creates an empty [`VlcImageView`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the displayed cover image identifier (`setImage:`).
    pub fn set_image(&mut self, image: Option<String>) {
        self.image = image;
    }

    /// Clears the displayed image (`image = nil`).
    pub fn clear_image(&mut self) {
        self.image = None;
    }
}

/// Pure-Rust representation of AppKit's `NSTextField` label outlet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsTextField {
    /// Text string displayed by the field (`stringValue`).
    pub string_value: String,
    /// Whether the text field is hidden (`hidden`).
    pub hidden: bool,
    /// Optional font style identifier (`font`).
    pub font_name: Option<String>,
    /// Optional text color identifier (`textColor`).
    pub text_color: Option<String>,
    /// Whether overflowing text truncates with a trailing ellipsis.
    pub line_break_truncating_tail: bool,
    /// Whether this field exposes itself as an accessibility element.
    pub accessibility_element: bool,
}

impl NsTextField {
    /// Creates an empty, visible [`NsTextField`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Updates `string_value`.
    pub fn set_string_value(&mut self, value: impl Into<String>) {
        self.string_value = value.into();
    }
}

/// Pure-Rust representation of an AppKit `NSEvent` passed to `openContextMenu:`.
#[derive(Debug, Clone, PartialEq)]
pub struct NsEvent {
    /// Window X coordinate of the pointer event.
    pub location_x: f64,
    /// Window Y coordinate of the pointer event.
    pub location_y: f64,
    /// Mouse button index (e.g., `1` for secondary/right click).
    pub button_number: u32,
    /// Event timestamp in VLC ticks (`vlc_tick_t`).
    pub timestamp: VlcTick,
}

impl Default for NsEvent {
    fn default() -> Self {
        Self {
            location_x: 0.0,
            location_y: 0.0,
            button_number: 1,
            timestamp: VLC_TICK_INVALID,
        }
    }
}

impl NsEvent {
    /// Creates a new [`NsEvent`] at the given window coordinates.
    pub fn new(location_x: f64, location_y: f64, button_number: u32, timestamp: VlcTick) -> Self {
        Self {
            location_x,
            location_y,
            button_number,
            timestamp,
        }
    }
}

/// Pure-Rust representation of `@class VLCLibraryRepresentedItem` and its underlying
/// `VLCMediaLibraryItemProtocol` / `VLCMediaLibraryMediaItem` fields used by the
/// compact music carousel item.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryRepresentedItem {
    /// Unique identifier of the media library item (`libraryID`).
    pub item_id: i64,
    /// Primary display title (`displayString`).
    pub display_string: String,
    /// Secondary detail string (`primaryDetailString`).
    pub primary_detail_string: String,
    /// Whether this item represents an individual `VLCMediaLibraryMediaItem` track.
    pub is_media_item: bool,
    /// Elementary stream category (`EsCategory`).
    pub category: EsCategory,
    /// Optional cached artist name resolved by `VLCLibraryNameCache` or `inputItem.artist`.
    pub artist_name: Option<String>,
    /// Total duration of the item in VLC ticks (`duration`).
    pub duration: VlcTick,
    /// Optional preformatted duration string (`durationString`).
    pub duration_string: Option<String>,
    /// Optional cached thumbnail/artwork key (`thumbnailForLibraryItem:`).
    pub thumbnail: Option<String>,
    /// Associated metadata (`vlc_meta_t`).
    pub meta: VlcMeta,
}

impl VlcLibraryRepresentedItem {
    /// Creates a new collection-style [`VlcLibraryRepresentedItem`].
    pub fn new(
        item_id: i64,
        display_string: impl Into<String>,
        primary_detail_string: impl Into<String>,
    ) -> Self {
        Self {
            item_id,
            display_string: display_string.into(),
            primary_detail_string: primary_detail_string.into(),
            is_media_item: false,
            category: EsCategory::Audio,
            artist_name: None,
            duration: VLC_TICK_INVALID,
            duration_string: None,
            thumbnail: None,
            meta: VlcMeta::new(),
        }
    }

    /// Creates a [`VlcLibraryRepresentedItem`] representing an audio track
    /// (`VLCMediaLibraryMediaItem`).
    pub fn new_audio_track(
        item_id: i64,
        title: impl Into<String>,
        artist: Option<String>,
        duration: VlcTick,
    ) -> Self {
        let mut meta = VlcMeta::new();
        if let Some(ref artist_name) = artist {
            if !artist_name.is_empty() {
                meta.set("artist", artist_name.clone());
            }
        }
        Self {
            item_id,
            display_string: title.into(),
            primary_detail_string: artist.clone().unwrap_or_default(),
            is_media_item: true,
            category: EsCategory::Audio,
            artist_name: artist,
            duration,
            duration_string: None,
            thumbnail: None,
            meta,
        }
    }

    /// Builder helper setting a thumbnail resource identifier.
    pub fn with_thumbnail(mut self, thumbnail: impl Into<String>) -> Self {
        self.thumbnail = Some(thumbnail.into());
        self
    }

    /// Builder helper setting an explicit formatted duration string.
    pub fn with_duration_string(mut self, duration_string: impl Into<String>) -> Self {
        self.duration_string = Some(duration_string.into());
        self
    }

    /// Resolves the formatted duration string, computing `MM:SS` or `H:MM:SS`
    /// from [`Self::duration`] when [`Self::duration_string`] is unset.
    pub fn resolved_duration_string(&self) -> String {
        if let Some(ref explicit) = self.duration_string {
            return explicit.clone();
        }
        format_duration_from_tick(self.duration)
    }

    /// Resolves the detail label for this item, falling back to `meta["artist"]`
    /// or [`UNKNOWN_ARTIST_LABEL`] for individual media items.
    pub fn resolved_detail_string(&self) -> String {
        if !self.is_media_item {
            return self.primary_detail_string.clone();
        }
        if let Some(ref artist) = self.artist_name {
            if !artist.is_empty() {
                return artist.clone();
            }
        }
        if let Some(meta_artist) = self.meta.get("artist") {
            if !meta_artist.is_empty() {
                return meta_artist.to_string();
            }
        }
        UNKNOWN_ARTIST_LABEL.to_string()
    }
}

/// Pure-Rust port of `@protocol VLCLibraryRepresentedItemCollectionViewItem <NSObject>`.
pub trait VlcLibraryRepresentedItemCollectionViewItem {
    /// Returns the currently represented library item (`representedItem`).
    fn represented_item(&self) -> Option<&VlcLibraryRepresentedItem>;

    /// Replaces the represented library item (`setRepresentedItem:`).
    fn set_represented_item(&mut self, item: Option<VlcLibraryRepresentedItem>);
}

/// Record of the most recent context menu popup request triggered on the item.
#[derive(Debug, Clone, PartialEq)]
pub struct ContextMenuInvocation {
    /// Identifier of the represented item when the menu was opened.
    pub item_id: i64,
    /// Display string of the represented item.
    pub item_title: String,
    /// Event that triggered the context menu.
    pub event: NsEvent,
}

/// Pure-Rust port of
/// `@interface VLCLibraryMusicCompactCarouselCollectionViewItem : VLCLibraryCarouselCollectionViewItem`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryMusicCompactCarouselCollectionViewItem {
    /// Cover artwork image view outlet (`coverImageView`).
    pub cover_image_view: VlcImageView,
    /// Primary title field outlet (`titleTextField`).
    pub title_text_field: NsTextField,
    /// Secondary artist/detail field outlet (`detailTextField`).
    pub detail_text_field: NsTextField,
    /// Monospaced duration field outlet (`_durationTextField`).
    pub duration_text_field: NsTextField,
    /// Container view bounds initialized from [`Self::item_size`].
    pub view_frame: NsRect,
    /// Accessibility label derived from title, detail, and visible duration.
    pub accessibility_label: Option<String>,
    /// Whether the root container view acts as an accessibility group element.
    pub accessibility_element: bool,
    /// Represented media library item (`representedItem`).
    represented_item: Option<VlcLibraryRepresentedItem>,
    /// Selection state inherited from `NSCollectionViewItem`.
    selected: bool,
    /// Number of times playback has been invoked for this item.
    play_invocations: u64,
    /// Most recent context menu invocation.
    last_context_menu: Option<ContextMenuInvocation>,
}

impl Default for VlcLibraryMusicCompactCarouselCollectionViewItem {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryMusicCompactCarouselCollectionViewItem {
    /// Collection view item reuse identifier constant matching
    /// `VLCLibraryMusicCompactCarouselCollectionViewItemIdentifier`.
    pub const IDENTIFIER: &'static str =
        VLC_LIBRARY_MUSIC_COMPACT_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER;

    /// Returns the fixed compact carousel cell size matching `+ (NSSize)itemSize`.
    pub const fn item_size() -> NsSize {
        NsSize::new(COMPACT_CAROUSEL_ITEM_WIDTH, COMPACT_CAROUSEL_ITEM_HEIGHT)
    }

    /// Creates a new [`VlcLibraryMusicCompactCarouselCollectionViewItem`] with
    /// view outlets initialized via [`Self::load_view`].
    pub fn new() -> Self {
        let mut item = Self {
            cover_image_view: VlcImageView::new(),
            title_text_field: NsTextField::new(),
            detail_text_field: NsTextField::new(),
            duration_text_field: NsTextField::new(),
            view_frame: NsRect::from_size(Self::item_size()),
            accessibility_label: None,
            accessibility_element: true,
            represented_item: None,
            selected: false,
            play_invocations: 0,
            last_context_menu: None,
        };
        item.load_view();
        item
    }

    /// Initializes the compact item's view layout and outlet styling (`- (void)loadView`).
    pub fn load_view(&mut self) {
        self.view_frame = NsRect::from_size(Self::item_size());
        self.accessibility_element = true;

        self.cover_image_view.accessibility_element = false;

        self.title_text_field.font_name =
            Some("VLCLibraryCompactSubsectionSubheaderFont".to_string());
        self.title_text_field.line_break_truncating_tail = true;
        self.title_text_field.accessibility_element = false;

        self.detail_text_field.font_name =
            Some("VLCLibrarySmallSubsectionSubheaderFont".to_string());
        self.detail_text_field.text_color = Some("secondaryLabelColor".to_string());
        self.detail_text_field.line_break_truncating_tail = true;
        self.detail_text_field.accessibility_element = false;

        self.duration_text_field.font_name =
            Some("monospacedDigitSystemFontOfSize:weight:Medium".to_string());
        self.duration_text_field.text_color = Some("secondaryLabelColor".to_string());
        self.duration_text_field.accessibility_element = false;
        self.duration_text_field.hidden = true;
    }

    /// Resets selection, represented item, and UI outlets for collection view reuse
    /// (`- (void)prepareForReuse`).
    pub fn prepare_for_reuse(&mut self) {
        self.selected = false;
        self.represented_item = None;
        self.update_representation();
    }

    /// Returns whether the collection view item is currently selected.
    pub fn is_selected(&self) -> bool {
        self.selected
    }

    /// Updates the item selection state (`- (void)setSelected:`).
    pub fn set_selected(&mut self, selected: bool) {
        self.selected = selected;
    }

    /// Returns the number of times playback has been requested on this item.
    pub fn play_invocations(&self) -> u64 {
        self.play_invocations
    }

    /// Returns the most recent context menu popup request, if any.
    pub fn last_context_menu(&self) -> Option<&ContextMenuInvocation> {
        self.last_context_menu.as_ref()
    }

    /// Updates all outlets and accessibility metadata from the current
    /// `represented_item` (`- (void)updateRepresentation`).
    pub fn update_representation(&mut self) {
        let Some(item) = self.represented_item.as_ref() else {
            self.title_text_field.set_string_value("");
            self.detail_text_field.set_string_value("");
            self.duration_text_field.set_string_value("");
            self.duration_text_field.hidden = true;
            self.cover_image_view.clear_image();
            self.accessibility_label = None;
            return;
        };

        let detail = item.resolved_detail_string();
        let duration = if item.is_media_item {
            item.resolved_duration_string()
        } else {
            String::new()
        };

        self.title_text_field
            .set_string_value(item.display_string.clone());
        self.detail_text_field.set_string_value(detail.clone());
        self.duration_text_field.set_string_value(duration.clone());
        self.duration_text_field.hidden = duration.is_empty();

        self.accessibility_label = Some(if self.duration_text_field.hidden {
            format!("{}, {}", item.display_string, detail)
        } else {
            format!("{}, {}, {}", item.display_string, detail, duration)
        });

        let artwork = item
            .thumbnail
            .clone()
            .unwrap_or_else(|| VLC_NO_ART_IMAGE_NAME.to_string());
        self.cover_image_view.set_image(Some(artwork));
    }

    /// Plays the currently represented library item (`- (void)playRepresentedItem`).
    ///
    /// Returns [`VlcError::NoObj`] when no `represented_item` is attached.
    pub fn play_represented_item(&mut self) -> VlcResult<()> {
        if self.represented_item.is_none() {
            return Err(VlcError::NoObj);
        }
        self.play_invocations = self.play_invocations.saturating_add(1);
        Ok(())
    }

    /// Accessibility custom action callback (`- (BOOL)accessibilityPlayItem`).
    pub fn accessibility_play_item(&mut self) -> bool {
        self.play_represented_item().is_ok()
    }

    /// Opens the context menu for the represented item at `event` (`- (void)openContextMenu:`).
    ///
    /// Returns [`VlcError::NoObj`] when no `represented_item` is attached.
    pub fn open_context_menu(&mut self, event: &NsEvent) -> VlcResult<()> {
        let item = self.represented_item.as_ref().ok_or(VlcError::NoObj)?;
        self.last_context_menu = Some(ContextMenuInvocation {
            item_id: item.item_id,
            item_title: item.display_string.clone(),
            event: event.clone(),
        });
        Ok(())
    }
}

impl VlcLibraryRepresentedItemCollectionViewItem
    for VlcLibraryMusicCompactCarouselCollectionViewItem
{
    fn represented_item(&self) -> Option<&VlcLibraryRepresentedItem> {
        self.represented_item.as_ref()
    }

    fn set_represented_item(&mut self, item: Option<VlcLibraryRepresentedItem>) {
        if self.represented_item == item {
            return;
        }
        self.represented_item = item;
        self.update_representation();
    }
}

impl fmt::Display for VlcLibraryMusicCompactCarouselCollectionViewItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.represented_item {
            Some(item) => write!(
                f,
                "{} ({}) [{}]",
                item.display_string,
                item.resolved_detail_string(),
                Self::item_size()
            ),
            None => write!(f, "<empty compact carousel item> [{}]", Self::item_size()),
        }
    }
}

/// Formats a [`VlcTick`] duration into `MM:SS` or `H:MM:SS`, returning an empty
/// string when `duration <= VLC_TICK_INVALID`.
pub fn format_duration_from_tick(duration: VlcTick) -> String {
    if duration <= VLC_TICK_INVALID {
        return String::new();
    }
    let total_seconds = sec_from_vlc_tick(duration);
    if total_seconds <= 0 {
        return "0:00".to_string();
    }
    let hours = total_seconds / 3_600;
    let minutes = (total_seconds % 3_600) / 60;
    let seconds = total_seconds % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_identifier_and_item_size_contract() {
        assert_eq!(
            VLC_LIBRARY_MUSIC_COMPACT_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER,
            "VLCLibraryMusicCompactCarouselCollectionViewItemIdentifier"
        );
        assert_eq!(
            VlcLibraryMusicCompactCarouselCollectionViewItem::IDENTIFIER,
            VLC_LIBRARY_MUSIC_COMPACT_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER
        );

        let size = VlcLibraryMusicCompactCarouselCollectionViewItem::item_size();
        assert_eq!(size, NsSize::new(220.0, 54.0));

        let item = VlcLibraryMusicCompactCarouselCollectionViewItem::new();
        assert_eq!(item.view_frame, NsRect::new(0.0, 0.0, 220.0, 54.0));
        assert!(item.duration_text_field.hidden);
        assert!(item.accessibility_element);
    }

    #[test]
    fn test_audio_track_representation_and_reuse_reset() {
        let mut cell = VlcLibraryMusicCompactCarouselCollectionViewItem::new();
        let track = VlcLibraryRepresentedItem::new_audio_track(
            101,
            "Clair de Lune",
            Some("Claude Debussy".to_string()),
            vlc_tick_from_sec(305),
        )
        .with_thumbnail("thumb://debussy");

        cell.set_represented_item(Some(track));
        assert_eq!(cell.title_text_field.string_value, "Clair de Lune");
        assert_eq!(cell.detail_text_field.string_value, "Claude Debussy");
        assert_eq!(cell.duration_text_field.string_value, "5:05");
        assert!(!cell.duration_text_field.hidden);
        assert_eq!(
            cell.cover_image_view.image.as_deref(),
            Some("thumb://debussy")
        );
        assert_eq!(
            cell.accessibility_label.as_deref(),
            Some("Clair de Lune, Claude Debussy, 5:05")
        );

        cell.set_selected(true);
        assert!(cell.is_selected());

        cell.prepare_for_reuse();
        assert!(!cell.is_selected());
        assert!(cell.represented_item().is_none());
        assert_eq!(cell.title_text_field.string_value, "");
        assert_eq!(cell.detail_text_field.string_value, "");
        assert_eq!(cell.duration_text_field.string_value, "");
        assert!(cell.duration_text_field.hidden);
        assert_eq!(cell.cover_image_view.image, None);
        assert_eq!(cell.accessibility_label, None);
    }

    #[test]
    fn test_unknown_artist_fallback_and_collection_item_hides_duration() {
        let mut cell = VlcLibraryMusicCompactCarouselCollectionViewItem::new();

        let track_without_artist =
            VlcLibraryRepresentedItem::new_audio_track(202, "Untitled Demo", None, vlc_tick_from_sec(3661));
        cell.set_represented_item(Some(track_without_artist));
        assert_eq!(cell.detail_text_field.string_value, UNKNOWN_ARTIST_LABEL);
        assert_eq!(cell.duration_text_field.string_value, "1:01:01");
        assert_eq!(
            cell.cover_image_view.image.as_deref(),
            Some(VLC_NO_ART_IMAGE_NAME)
        );

        let album = VlcLibraryRepresentedItem::new(303, "Kind of Blue", "5 tracks");
        cell.set_represented_item(Some(album));
        assert_eq!(cell.title_text_field.string_value, "Kind of Blue");
        assert_eq!(cell.detail_text_field.string_value, "5 tracks");
        assert!(cell.duration_text_field.hidden);
        assert_eq!(
            cell.accessibility_label.as_deref(),
            Some("Kind of Blue, 5 tracks")
        );
    }

    #[test]
    fn test_accessibility_play_and_context_menu_actions() {
        let mut cell = VlcLibraryMusicCompactCarouselCollectionViewItem::new();
        let event = NsEvent::new(64.0, 27.0, 1, vlc_tick_from_ms(2_500));

        assert!(!cell.accessibility_play_item());
        assert_eq!(cell.play_represented_item(), Err(VlcError::NoObj));
        assert_eq!(cell.open_context_menu(&event), Err(VlcError::NoObj));

        let track = VlcLibraryRepresentedItem::new_audio_track(
            404,
            "Blue in Green",
            Some("Miles Davis".to_string()),
            vlc_tick_from_sec(327),
        );
        cell.set_represented_item(Some(track));

        assert!(cell.accessibility_play_item());
        assert_eq!(cell.play_invocations(), 1);
        assert_eq!(cell.open_context_menu(&event), Ok(()));

        let menu = cell
            .last_context_menu()
            .expect("context menu invocation should be recorded");
        assert_eq!(menu.item_id, 404);
        assert_eq!(menu.item_title, "Blue in Green");
        assert_eq!(menu.event, event);
    }
}
