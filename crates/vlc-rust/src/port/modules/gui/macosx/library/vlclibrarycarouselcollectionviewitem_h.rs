//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/VLCLibraryCarouselCollectionViewItem.h`.
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`)
//!   (compatible with MediaStrike's `LGPL-2.1-or-later` / `GPL-2.0-or-later` upstream provenance).
//!
//! Declares [`VlcLibraryCarouselCollectionViewItem`], the collection view item model
//! representing a media library entry inside macOS carousel views, along with its
//! UI outlet abstractions (`VlcImageView`, `VlcLinearProgressIndicator`, `NsTextField`,
//! `NsBox`), [`VlcLibraryRepresentedItemCollectionViewItem`] protocol trait, and
//! [`VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER`].

use std::fmt;

use crate::prelude::*;

/// Collection view reuse identifier matching
/// `extern NSString * const VLCLibraryCarouselCollectionViewItemIdentifier`.
pub const VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCLibraryCarouselCollectionViewItemIdentifier";

/// Minimum playback progress threshold above which the progress bar becomes visible.
pub const CAROUSEL_PROGRESS_MIN_VISIBLE: f64 = 0.05;

/// Maximum playback progress threshold below which the progress bar remains visible.
pub const CAROUSEL_PROGRESS_MAX_VISIBLE: f64 = 0.95;

/// Pure-Rust representation of `@class VLCImageView`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcImageView {
    /// Currently displayed cover artwork identifier or path (`image`).
    pub image: Option<String>,
    /// Whether the image view is hidden (`hidden`).
    pub hidden: bool,
    /// Corner radius applied to the image container (`cornerRadius`).
    pub corner_radius: u32,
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

/// Pure-Rust representation of `@class VLCLinearProgressIndicator`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcLinearProgressIndicator {
    /// Normalized playback progress in `[0.0, 1.0]` (`progress`).
    pub progress: f64,
    /// Whether the progress indicator is hidden (`hidden`).
    pub hidden: bool,
}

impl VlcLinearProgressIndicator {
    /// Creates a hidden [`VlcLinearProgressIndicator`] with zero progress.
    pub fn new() -> Self {
        Self {
            progress: 0.0,
            hidden: true,
        }
    }

    /// Sets the normalized progress clamped to `[0.0, 1.0]`.
    pub fn set_progress(&mut self, progress: f64) {
        self.progress = if progress.is_finite() {
            progress.clamp(0.0, 1.0)
        } else {
            0.0
        };
    }
}

/// Pure-Rust representation of AppKit's `NSTextField` outlet.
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
    /// Optional background color identifier (`backgroundColor`).
    pub background_color: Option<String>,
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

/// Pure-Rust representation of AppKit's `NSBox` highlight container outlet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsBox {
    /// Whether the highlight box is hidden (`hidden`).
    pub hidden: bool,
    /// Optional border color identifier (`borderColor`).
    pub border_color: Option<String>,
}

impl NsBox {
    /// Creates a hidden [`NsBox`].
    pub fn new() -> Self {
        Self {
            hidden: true,
            border_color: None,
        }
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

/// Media classification used by represented library items.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcLibraryMediaType {
    /// Unclassified or collection item (album, artist, genre, etc.).
    #[default]
    Unknown,
    /// Video media item (`VLC_ML_MEDIA_TYPE_VIDEO`).
    Video,
    /// Audio media item (`VLC_ML_MEDIA_TYPE_AUDIO`).
    Audio,
}

/// Pure-Rust representation of `@class VLCLibraryRepresentedItem` and its underlying
/// `VLCMediaLibraryItemProtocol` fields needed by the carousel collection view item.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryRepresentedItem {
    /// Unique identifier of the media library item (`libraryID`).
    pub item_id: i64,
    /// Primary title string (`displayString`).
    pub display_string: String,
    /// Secondary detail string (`primaryDetailString`).
    pub primary_detail_string: String,
    /// Media type (`mediaType`).
    pub media_type: VlcLibraryMediaType,
    /// Optional video resolution annotation label (e.g. `"1080p"`, `"4K"`).
    pub resolution_label: Option<String>,
    /// Playback progress in `[0.0, 1.0]` (`progress`).
    pub progress: f64,
    /// Optional cached thumbnail/artwork key (`thumbnailForLibraryItem:`).
    pub thumbnail: Option<String>,
    /// Total duration of the item in VLC ticks (`duration`).
    pub duration: VlcTick,
    /// Associated metadata (`vlc_meta_t`).
    pub meta: VlcMeta,
}

impl VlcLibraryRepresentedItem {
    /// Creates a new [`VlcLibraryRepresentedItem`] with required display fields.
    pub fn new(
        item_id: i64,
        display_string: impl Into<String>,
        primary_detail_string: impl Into<String>,
    ) -> Self {
        Self {
            item_id,
            display_string: display_string.into(),
            primary_detail_string: primary_detail_string.into(),
            media_type: VlcLibraryMediaType::Unknown,
            resolution_label: None,
            progress: 0.0,
            thumbnail: None,
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }

    /// Builder helper setting [`VlcLibraryMediaType`] and optional resolution annotation.
    pub fn with_video_details(
        mut self,
        resolution_label: Option<String>,
        progress: f64,
        duration: VlcTick,
    ) -> Self {
        self.media_type = VlcLibraryMediaType::Video;
        self.resolution_label = resolution_label;
        self.progress = if progress.is_finite() {
            progress.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.duration = duration;
        self
    }

    /// Builder helper setting a thumbnail resource identifier.
    pub fn with_thumbnail(mut self, thumbnail: impl Into<String>) -> Self {
        self.thumbnail = Some(thumbnail.into());
        self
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
/// `@interface VLCLibraryCarouselCollectionViewItem : NSCollectionViewItem <VLCLibraryRepresentedItemCollectionViewItem>`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryCarouselCollectionViewItem {
    /// Cover artwork image view (`@property (readwrite, weak) IBOutlet VLCImageView *coverImageView`).
    pub cover_image_view: VlcImageView,
    /// Resolution/badge annotation field (`@property (readwrite, weak) IBOutlet NSTextField *annotationTextField`).
    pub annotation_text_field: NsTextField,
    /// Playback resume progress bar (`@property (readwrite, weak) IBOutlet VLCLinearProgressIndicator *progressIndicator`).
    pub progress_indicator: VlcLinearProgressIndicator,
    /// Primary title field (`@property (readwrite, weak) IBOutlet NSTextField *titleTextField`).
    pub title_text_field: NsTextField,
    /// Secondary detail field (`@property (readwrite, weak) IBOutlet NSTextField *detailTextField`).
    pub detail_text_field: NsTextField,
    /// Selection border highlight box (`@property (readwrite, weak) IBOutlet NSBox *highlightBox`).
    pub highlight_box: NsBox,
    /// Represented media library item (`@property (readwrite, strong, nonatomic, nullable) VLCLibraryRepresentedItem *representedItem`).
    represented_item: Option<VlcLibraryRepresentedItem>,
    /// Selection state inherited from `NSCollectionViewItem`.
    selected: bool,
    /// Number of times `play_represented_item` has succeeded for the current item/session.
    play_invocations: u64,
    /// Last context menu invocation recorded by `open_context_menu`.
    last_context_menu: Option<ContextMenuInvocation>,
}

impl Default for VlcLibraryCarouselCollectionViewItem {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryCarouselCollectionViewItem {
    /// Collection view item reuse identifier constant.
    pub const IDENTIFIER: &'static str = VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER;

    /// Creates a new [`VlcLibraryCarouselCollectionViewItem`] with default outlet styling
    /// matching `setup` and `prepareForReuse`.
    pub fn new() -> Self {
        let mut item = Self {
            cover_image_view: VlcImageView::new(),
            annotation_text_field: NsTextField::new(),
            progress_indicator: VlcLinearProgressIndicator::new(),
            title_text_field: NsTextField::new(),
            detail_text_field: NsTextField::new(),
            highlight_box: NsBox::new(),
            represented_item: None,
            selected: false,
            play_invocations: 0,
            last_context_menu: None,
        };
        item.setup();
        item
    }

    /// Applies initial outlet configuration matching `- (void)setup` and resets outlets.
    pub fn setup(&mut self) {
        self.cover_image_view.corner_radius = 4;
        self.highlight_box.border_color = Some("VLCAccentColor".to_string());
        self.title_text_field.font_name = Some("VLCLibrarySubsectionHeaderFont".to_string());
        self.detail_text_field.font_name = Some("VLCLibrarySubsectionSubheaderFont".to_string());
        self.annotation_text_field.font_name = Some("VLCLibraryItemAnnotationFont".to_string());
        self.annotation_text_field.text_color = Some("VLClibraryAnnotationColor".to_string());
        self.annotation_text_field.background_color =
            Some("VLClibraryAnnotationBackgroundColor".to_string());
        self.prepare_for_reuse();
    }

    /// Resets outlets to their clean reusable state (`- (void)prepareForReuse`).
    pub fn prepare_for_reuse(&mut self) {
        self.selected = false;
        self.highlight_box.hidden = true;
        self.annotation_text_field.hidden = true;
        self.annotation_text_field.string_value.clear();
        self.progress_indicator.hidden = true;
        self.progress_indicator.progress = 0.0;
        self.title_text_field.string_value.clear();
        self.detail_text_field.string_value.clear();
        self.cover_image_view.clear_image();
    }

    /// Returns whether the collection view item is currently selected.
    pub fn is_selected(&self) -> bool {
        self.selected
    }

    /// Updates selection state and synchronizes `highlight_box.hidden` (`- (void)setSelected:`).
    pub fn set_selected(&mut self, selected: bool) {
        self.selected = selected;
        self.highlight_box.hidden = !selected;
    }

    /// Returns the count of playback triggers emitted via [`Self::play_represented_item`].
    pub fn play_invocations(&self) -> u64 {
        self.play_invocations
    }

    /// Returns the most recent context menu popup request, if any.
    pub fn last_context_menu(&self) -> Option<&ContextMenuInvocation> {
        self.last_context_menu.as_ref()
    }

    /// Updates all UI outlets from the current `represented_item` (`- (void)updateRepresentation`).
    pub fn update_representation(&mut self) {
        let was_selected = self.selected;
        self.prepare_for_reuse();
        self.set_selected(was_selected);

        let Some(item) = self.represented_item.as_ref() else {
            return;
        };

        self.cover_image_view.set_image(item.thumbnail.clone());
        self.title_text_field
            .set_string_value(item.display_string.clone());
        self.detail_text_field
            .set_string_value(item.primary_detail_string.clone());

        if item.media_type == VlcLibraryMediaType::Video {
            if let Some(label) = item.resolution_label.as_deref() {
                if !label.is_empty() {
                    self.annotation_text_field.set_string_value(label);
                    self.annotation_text_field.hidden = false;
                }
            }
        }

        if item.progress > CAROUSEL_PROGRESS_MIN_VISIBLE
            && item.progress < CAROUSEL_PROGRESS_MAX_VISIBLE
        {
            self.progress_indicator.set_progress(item.progress);
            self.progress_indicator.hidden = false;
        }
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

impl VlcLibraryRepresentedItemCollectionViewItem for VlcLibraryCarouselCollectionViewItem {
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

impl fmt::Display for VlcLibraryCarouselCollectionViewItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.represented_item {
            Some(item) => write!(f, "{} ({})", item.display_string, item.primary_detail_string),
            None => write!(f, "<empty carousel item>"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_identifier_and_initial_reuse_state() {
        assert_eq!(
            VlcLibraryCarouselCollectionViewItem::IDENTIFIER,
            "VLCLibraryCarouselCollectionViewItemIdentifier"
        );
        let mut item = VlcLibraryCarouselCollectionViewItem::new();
        assert!(item.highlight_box.hidden);
        assert!(item.annotation_text_field.hidden);
        assert!(item.progress_indicator.hidden);
        assert_eq!(item.title_text_field.string_value, "");
        assert_eq!(item.detail_text_field.string_value, "");
        assert_eq!(item.cover_image_view.image, None);

        item.set_selected(true);
        assert!(item.is_selected());
        assert!(!item.highlight_box.hidden);

        item.prepare_for_reuse();
        assert!(!item.is_selected());
        assert!(item.highlight_box.hidden);
    }

    #[test]
    fn test_update_representation_for_video_with_progress_and_annotation() {
        let mut view_item = VlcLibraryCarouselCollectionViewItem::new();
        let media = VlcLibraryRepresentedItem::new(42, "Big Buck Bunny", "10m 34s")
            .with_video_details(Some("4K".to_string()), 0.42, vlc_tick_from_sec(634))
            .with_thumbnail("thumb://42");

        view_item.set_represented_item(Some(media));

        assert_eq!(view_item.title_text_field.string_value, "Big Buck Bunny");
        assert_eq!(view_item.detail_text_field.string_value, "10m 34s");
        assert_eq!(
            view_item.cover_image_view.image.as_deref(),
            Some("thumb://42")
        );
        assert!(!view_item.annotation_text_field.hidden);
        assert_eq!(view_item.annotation_text_field.string_value, "4K");
        assert!(!view_item.progress_indicator.hidden);
        assert!((view_item.progress_indicator.progress - 0.42).abs() < f64::EPSILON);
    }

    #[test]
    fn test_progress_visibility_boundaries_and_non_video_annotation() {
        let mut view_item = VlcLibraryCarouselCollectionViewItem::new();

        // Progress at 0.05 or 0.95 must stay hidden; non-video must not show annotation.
        let mut audio = VlcLibraryRepresentedItem::new(7, "Track 7", "Artist");
        audio.media_type = VlcLibraryMediaType::Audio;
        audio.resolution_label = Some("FLAC".to_string());
        audio.progress = 0.05;
        view_item.set_represented_item(Some(audio));

        assert!(view_item.annotation_text_field.hidden);
        assert!(view_item.progress_indicator.hidden);

        let video_near_end = VlcLibraryRepresentedItem::new(8, "Short", "0m 30s")
            .with_video_details(None, 0.95, vlc_tick_from_sec(30));
        view_item.set_represented_item(Some(video_near_end));

        assert!(view_item.annotation_text_field.hidden);
        assert!(view_item.progress_indicator.hidden);
    }

    #[test]
    fn test_play_and_context_menu_actions() {
        let mut view_item = VlcLibraryCarouselCollectionViewItem::new();
        let event = NsEvent::new(120.0, 48.0, 1, vlc_tick_from_ms(1_500));

        assert_eq!(view_item.play_represented_item(), Err(VlcError::NoObj));
        assert_eq!(view_item.open_context_menu(&event), Err(VlcError::NoObj));

        let media = VlcLibraryRepresentedItem::new(99, "Demo Clip", "01:00");
        view_item.set_represented_item(Some(media));

        assert_eq!(view_item.play_represented_item(), Ok(()));
        assert_eq!(view_item.play_invocations(), 1);
        assert_eq!(view_item.open_context_menu(&event), Ok(()));

        let menu = view_item
            .last_context_menu()
            .expect("context menu invocation recorded");
        assert_eq!(menu.item_id, 99);
        assert_eq!(menu.item_title, "Demo Clip");
        assert_eq!(menu.event, event);
    }
}
