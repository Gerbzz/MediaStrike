//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryCarouselCollectionViewItem.m`
//! (with declarations from `VLCLibraryCarouselCollectionViewItem.h`).
//!
//! Upstream provenance:
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later);
//!   compatible with MediaStrike pure-Rust VLC port (LGPL-2.1-or-later / GPL-2.0-or-later).

use crate::prelude::*;

/// Collection view item reuse identifier matching `VLCLibraryCarouselCollectionViewItemIdentifier`.
pub const VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCLibraryCarouselCollectionViewItemIdentifier";

/// Lower exclusive bound for displaying the carousel item's linear playback progress bar.
pub const CAROUSEL_PROGRESS_MIN_THRESHOLD: f64 = 0.05;

/// Upper exclusive bound for displaying the carousel item's linear playback progress bar.
pub const CAROUSEL_PROGRESS_MAX_THRESHOLD: f64 = 0.95;

/// UI layout constants mirroring `VLCUIUnits`.
pub struct VlcUiUnits;

impl VlcUiUnits {
    /// Standard corner radius applied to carousel item cover art containers.
    pub const CORNER_RADIUS: f64 = 5.0;
}

/// Semantic color roles matching `NSColor+VLCAdditions`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcColorRole {
    VlcAccentColor,
    VlcLibraryAnnotationColor,
    VlcLibraryAnnotationBackgroundColor,
}

/// Semantic font roles matching `NSFont+VLCAdditions`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcFontRole {
    VlcLibrarySubsectionHeaderFont,
    VlcLibrarySubsectionSubheaderFont,
    VlcLibraryItemAnnotationFont,
}

/// Media library item classification matching `vlc_ml_media_type_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
}

/// Media track metadata matching the subset of `VLCMediaLibraryTrack` used by carousel items.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryTrack {
    pub resolution_label: Option<String>,
}

impl VlcMediaLibraryTrack {
    pub fn new(resolution_label: Option<String>) -> Self {
        Self { resolution_label }
    }
}

/// Media-specific properties matching `VLCMediaLibraryMediaItem`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryMediaItemData {
    pub media_type: VlcMlMediaType,
    pub first_video_track: Option<VlcMediaLibraryTrack>,
    pub progress: f64,
    pub duration: VlcTick,
}

impl Default for VlcMediaLibraryMediaItemData {
    fn default() -> Self {
        Self {
            media_type: VlcMlMediaType::Unknown,
            first_video_track: None,
            progress: 0.0,
            duration: VLC_TICK_INVALID,
        }
    }
}

/// Library item model mirroring `id<VLCMediaLibraryItemProtocol>` and `VLCMediaLibraryMediaItem`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryItem {
    pub id: u64,
    pub display_string: String,
    pub primary_detail_string: String,
    pub meta: VlcMeta,
    pub media_item: Option<VlcMediaLibraryMediaItemData>,
}

impl VlcMediaLibraryItem {
    /// Creates a generic non-media library item (e.g., artist, album, or genre).
    pub fn new(
        id: u64,
        display_string: impl Into<String>,
        primary_detail_string: impl Into<String>,
    ) -> Self {
        Self {
            id,
            display_string: display_string.into(),
            primary_detail_string: primary_detail_string.into(),
            meta: VlcMeta::new(),
            media_item: None,
        }
    }

    /// Creates a media library item (`VLCMediaLibraryMediaItem`).
    pub fn new_media(
        id: u64,
        display_string: impl Into<String>,
        primary_detail_string: impl Into<String>,
        media_item: VlcMediaLibraryMediaItemData,
    ) -> Self {
        Self {
            id,
            display_string: display_string.into(),
            primary_detail_string: primary_detail_string.into(),
            meta: VlcMeta::new(),
            media_item: Some(media_item),
        }
    }
}

/// Wrapper around a library item matching `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryRepresentedItem {
    pub item: VlcMediaLibraryItem,
    pub play_count: u64,
}

impl VlcLibraryRepresentedItem {
    pub fn new(item: VlcMediaLibraryItem) -> Self {
        Self { item, play_count: 0 }
    }

    /// Triggers playback of the represented item, mirroring `-[VLCLibraryRepresentedItem play]`.
    pub fn play(&mut self) {
        self.play_count = self.play_count.saturating_add(1);
    }
}

/// Lightweight image handle mirroring `NSImage` in `VLCImageView`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcImage {
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub name: String,
}

/// Cover artwork image view outlet (`VLCImageView`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcImageView {
    pub image: Option<VlcImage>,
    pub superview_corner_radius: f64,
}

impl VlcImageView {
    /// Mirrors `[self.coverImageView.superview vlc_clipToRoundedCornersWithRadius:...]`.
    pub fn clip_superview_to_rounded_corners(&mut self, radius: f64) {
        self.superview_corner_radius = radius.max(0.0);
    }
}

/// Text field outlet (`NSTextField`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcTextField {
    pub string_value: String,
    pub hidden: bool,
    pub font: Option<VlcFontRole>,
    pub text_color: Option<VlcColorRole>,
    pub background_color: Option<VlcColorRole>,
}

/// Linear playback progress bar outlet (`VLCLinearProgressIndicator`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcLinearProgressIndicator {
    pub progress: f64,
    pub hidden: bool,
}

/// Selection highlight frame outlet (`NSBox`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcHighlightBox {
    pub border_color: Option<VlcColorRole>,
    pub hidden: bool,
}

/// Backing view state loaded from the nib (`NSView`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcViewState {
    pub nib_name: String,
    pub owner_class: String,
    pub loaded: bool,
}

/// Mouse/UI event descriptor (`NSEvent`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcEvent {
    pub location_x: f64,
    pub location_y: f64,
    pub window_number: i64,
}

/// Context menu controller mirroring `VLCLibraryMenuController`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcLibraryMenuController {
    pub represented_items: Vec<VlcLibraryRepresentedItem>,
    pub last_popup_event: Option<VlcEvent>,
    pub last_popup_nib: Option<String>,
    pub popup_count: u64,
}

impl VlcLibraryMenuController {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `-[VLCLibraryMenuController popupMenuWithEvent:forView:]`.
    pub fn popup_menu_with_event(&mut self, event: VlcEvent, view: &VlcViewState) {
        self.last_popup_event = Some(event);
        self.last_popup_nib = if view.nib_name.is_empty() {
            None
        } else {
            Some(view.nib_name.clone())
        };
        self.popup_count = self.popup_count.saturating_add(1);
    }
}

/// Pure-Rust port of `VLCLibraryCarouselCollectionViewItem`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcLibraryCarouselCollectionViewItem {
    pub cover_image_view: VlcImageView,
    pub annotation_text_field: VlcTextField,
    pub progress_indicator: VlcLinearProgressIndicator,
    pub title_text_field: VlcTextField,
    pub detail_text_field: VlcTextField,
    pub highlight_box: VlcHighlightBox,
    pub view: VlcViewState,
    represented_item: Option<VlcLibraryRepresentedItem>,
    selected: bool,
    menu_controller: Option<VlcLibraryMenuController>,
}

impl VlcLibraryCarouselCollectionViewItem {
    /// Creates a new uninitialized carousel collection view item.
    pub fn new() -> Self {
        Self::default()
    }

    /// Loads the view from its nib descriptor and initializes subview styling (`- (void)loadView`).
    pub fn load_view(&mut self) {
        self.view = VlcViewState {
            nib_name: "VLCLibraryCarouselCollectionViewItem".to_string(),
            owner_class: "VLCLibraryCarouselCollectionViewItem".to_string(),
            loaded: true,
        };
        self.setup();
    }

    /// Configures rounded corners, fonts, colors, and initial reuse state (`- (void)setup`).
    pub fn setup(&mut self) {
        self.cover_image_view
            .clip_superview_to_rounded_corners(VlcUiUnits::CORNER_RADIUS);

        self.highlight_box.border_color = Some(VlcColorRole::VlcAccentColor);
        self.title_text_field.font = Some(VlcFontRole::VlcLibrarySubsectionHeaderFont);
        self.detail_text_field.font = Some(VlcFontRole::VlcLibrarySubsectionSubheaderFont);
        self.annotation_text_field.font = Some(VlcFontRole::VlcLibraryItemAnnotationFont);
        self.annotation_text_field.text_color = Some(VlcColorRole::VlcLibraryAnnotationColor);
        self.annotation_text_field.background_color =
            Some(VlcColorRole::VlcLibraryAnnotationBackgroundColor);

        self.prepare_for_reuse();
    }

    /// Returns the currently assigned represented item, if any.
    pub fn represented_item(&self) -> Option<&VlcLibraryRepresentedItem> {
        self.represented_item.as_ref()
    }

    /// Assigns a new represented item and updates the view if it changed (`- (void)setRepresentedItem:`).
    pub fn set_represented_item(&mut self, represented_item: Option<VlcLibraryRepresentedItem>) {
        if self.represented_item == represented_item {
            return;
        }
        self.represented_item = represented_item;
        self.update_representation();
    }

    /// Returns whether the collection view item is currently selected.
    pub fn is_selected(&self) -> bool {
        self.selected
    }

    /// Updates selection state and toggles the highlight box visibility (`- (void)setSelected:`).
    pub fn set_selected(&mut self, selected: bool) {
        self.selected = selected;
        self.highlight_box.hidden = !selected;
    }

    /// Resets outlets to their clean reusable state (`- (void)prepareForReuse`).
    pub fn prepare_for_reuse(&mut self) {
        self.highlight_box.hidden = true;
        self.annotation_text_field.hidden = true;
        self.progress_indicator.hidden = true;
        self.title_text_field.string_value.clear();
        self.detail_text_field.string_value.clear();
        self.cover_image_view.image = None;
    }

    /// Populates outlets from `represented_item` without fetching an external thumbnail (`- (void)updateRepresentation`).
    pub fn update_representation(&mut self) {
        self.update_representation_with_thumbnail_lookup(|_| None);
    }

    /// Populates outlets from `represented_item` and invokes `thumbnail_lookup` for the item's thumbnail.
    ///
    /// Mirrors the `VLCLibraryImageCache` completion check ensuring a thumbnail is only applied
    /// if the item identity still matches `self.represented_item`.
    pub fn update_representation_with_thumbnail_lookup<F>(&mut self, thumbnail_lookup: F)
    where
        F: FnOnce(&VlcMediaLibraryItem) -> Option<VlcImage>,
    {
        self.prepare_for_reuse();

        let Some(actual_item) = self.represented_item.as_ref().map(|r| r.item.clone()) else {
            return;
        };

        let expected_id = actual_item.id;
        let thumbnail = thumbnail_lookup(&actual_item);
        let _ = self.apply_thumbnail_completion(expected_id, thumbnail);

        self.title_text_field.string_value = actual_item.display_string.clone();
        self.detail_text_field.string_value = actual_item.primary_detail_string.clone();

        if let Some(media_item) = actual_item.media_item.as_ref() {
            if media_item.media_type == VlcMlMediaType::Video {
                if let Some(resolution_label) = media_item
                    .first_video_track
                    .as_ref()
                    .and_then(|t| t.resolution_label.as_ref())
                {
                    self.annotation_text_field.string_value = resolution_label.clone();
                    self.annotation_text_field.hidden = false;
                }
            }

            let position = media_item.progress;
            if position > CAROUSEL_PROGRESS_MIN_THRESHOLD
                && position < CAROUSEL_PROGRESS_MAX_THRESHOLD
            {
                self.progress_indicator.progress = position;
                self.progress_indicator.hidden = false;
            }
        }
    }

    /// Applies an asynchronously resolved thumbnail only if `self.represented_item` still has `expected_item_id`.
    ///
    /// Mirrors the weak-self + `weakSelf.representedItem.item != actualItem` guard in `updateRepresentation`.
    pub fn apply_thumbnail_completion(
        &mut self,
        expected_item_id: u64,
        thumbnail: Option<VlcImage>,
    ) -> bool {
        let matches_current = self
            .represented_item
            .as_ref()
            .is_some_and(|represented| represented.item.id == expected_item_id);

        if !matches_current {
            return false;
        }

        self.cover_image_view.image = thumbnail;
        true
    }

    /// Plays the represented item (`- (void)playRepresentedItem`).
    pub fn play_represented_item(&mut self) -> VlcResult<()> {
        match self.represented_item.as_mut() {
            Some(item) => {
                item.play();
                Ok(())
            }
            None => Err(VlcError::NoObj),
        }
    }

    /// Lazily creates the context menu controller and displays the menu (`- (void)openContextMenu:`).
    pub fn open_context_menu(&mut self, event: VlcEvent) {
        let controller = self
            .menu_controller
            .get_or_insert_with(VlcLibraryMenuController::new);

        controller.represented_items = match self.represented_item.as_ref() {
            Some(item) => vec![item.clone()],
            None => Vec::new(),
        };
        controller.popup_menu_with_event(event, &self.view);
    }

    /// Returns a reference to the lazily created menu controller, if initialized.
    pub fn menu_controller(&self) -> Option<&VlcLibraryMenuController> {
        self.menu_controller.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_video_item(id: u64, progress: f64, resolution: Option<&str>) -> VlcLibraryRepresentedItem {
        let track = VlcMediaLibraryTrack::new(resolution.map(str::to_string));
        let media = VlcMediaLibraryMediaItemData {
            media_type: VlcMlMediaType::Video,
            first_video_track: Some(track),
            progress,
            duration: vlc_tick_from_sec(120),
        };
        let item = VlcMediaLibraryItem::new_media(id, "Big Buck Bunny", "120s", media);
        VlcLibraryRepresentedItem::new(item)
    }

    #[test]
    fn load_view_setup_and_prepare_for_reuse() {
        let mut cell = VlcLibraryCarouselCollectionViewItem::new();
        assert_eq!(
            VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER,
            "VLCLibraryCarouselCollectionViewItemIdentifier"
        );

        cell.load_view();

        assert!(cell.view.loaded);
        assert_eq!(cell.view.nib_name, "VLCLibraryCarouselCollectionViewItem");
        assert_eq!(
            cell.cover_image_view.superview_corner_radius,
            VlcUiUnits::CORNER_RADIUS
        );
        assert_eq!(
            cell.highlight_box.border_color,
            Some(VlcColorRole::VlcAccentColor)
        );
        assert_eq!(
            cell.title_text_field.font,
            Some(VlcFontRole::VlcLibrarySubsectionHeaderFont)
        );
        assert_eq!(
            cell.detail_text_field.font,
            Some(VlcFontRole::VlcLibrarySubsectionSubheaderFont)
        );
        assert_eq!(
            cell.annotation_text_field.font,
            Some(VlcFontRole::VlcLibraryItemAnnotationFont)
        );
        assert_eq!(
            cell.annotation_text_field.text_color,
            Some(VlcColorRole::VlcLibraryAnnotationColor)
        );
        assert_eq!(
            cell.annotation_text_field.background_color,
            Some(VlcColorRole::VlcLibraryAnnotationBackgroundColor)
        );
        assert!(cell.highlight_box.hidden);
        assert!(cell.annotation_text_field.hidden);
        assert!(cell.progress_indicator.hidden);
        assert!(cell.title_text_field.string_value.is_empty());
        assert!(cell.detail_text_field.string_value.is_empty());
        assert!(cell.cover_image_view.image.is_none());
    }

    #[test]
    fn represented_item_populates_video_annotation_progress_and_dedups() {
        let mut cell = VlcLibraryCarouselCollectionViewItem::new();
        cell.load_view();

        let item = sample_video_item(42, 0.45, Some("1080p"));
        cell.set_represented_item(Some(item.clone()));

        assert_eq!(cell.title_text_field.string_value, "Big Buck Bunny");
        assert_eq!(cell.detail_text_field.string_value, "120s");
        assert!(!cell.annotation_text_field.hidden);
        assert_eq!(cell.annotation_text_field.string_value, "1080p");
        assert!(!cell.progress_indicator.hidden);
        assert!((cell.progress_indicator.progress - 0.45).abs() < f64::EPSILON);

        // Apply a thumbnail and confirm setting an equal representedItem does not trigger reuse/reset.
        let thumb = VlcImage {
            id: 7,
            width: 320,
            height: 180,
            name: "thumb".to_string(),
        };
        assert!(cell.apply_thumbnail_completion(42, Some(thumb.clone())));
        cell.set_represented_item(Some(item));
        assert_eq!(cell.cover_image_view.image, Some(thumb));

        // Progress outside (0.05, 0.95) and non-video items hide progress and annotation.
        let edge_item = sample_video_item(43, 0.95, None);
        cell.set_represented_item(Some(edge_item));
        assert!(cell.annotation_text_field.hidden);
        assert!(cell.progress_indicator.hidden);
    }

    #[test]
    fn thumbnail_completion_ignores_stale_item_and_accepts_current() {
        let mut cell = VlcLibraryCarouselCollectionViewItem::new();
        cell.load_view();

        let first = sample_video_item(1, 0.2, Some("720p"));
        let second = sample_video_item(2, 0.5, Some("4K"));
        cell.set_represented_item(Some(first));
        cell.set_represented_item(Some(second));

        let stale_thumb = VlcImage {
            id: 100,
            width: 100,
            height: 100,
            name: "stale".to_string(),
        };
        assert!(!cell.apply_thumbnail_completion(1, Some(stale_thumb)));
        assert!(cell.cover_image_view.image.is_none());

        let current_thumb = VlcImage {
            id: 200,
            width: 200,
            height: 200,
            name: "current".to_string(),
        };
        assert!(cell.apply_thumbnail_completion(2, Some(current_thumb.clone())));
        assert_eq!(cell.cover_image_view.image, Some(current_thumb));
    }

    #[test]
    fn selection_playback_and_context_menu_behavior() {
        let mut cell = VlcLibraryCarouselCollectionViewItem::new();
        cell.load_view();

        assert_eq!(cell.play_represented_item(), Err(VlcError::NoObj));

        cell.set_selected(true);
        assert!(cell.is_selected());
        assert!(!cell.highlight_box.hidden);
        cell.set_selected(false);
        assert!(!cell.is_selected());
        assert!(cell.highlight_box.hidden);

        let item = sample_video_item(9, 0.5, Some("1080p"));
        cell.set_represented_item(Some(item));
        assert_eq!(cell.play_represented_item(), Ok(()));
        assert_eq!(cell.represented_item().map(|r| r.play_count), Some(1));

        let event = VlcEvent {
            location_x: 12.0,
            location_y: 24.0,
            window_number: 3,
        };
        cell.open_context_menu(event);

        let menu = cell.menu_controller().expect("menu controller initialized");
        assert_eq!(menu.popup_count, 1);
        assert_eq!(menu.last_popup_event, Some(event));
        assert_eq!(menu.represented_items.len(), 1);
        assert_eq!(menu.represented_items[0].item.id, 9);
    }
}
