//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/VLCLibraryCollectionViewItem.h`.
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne <fkuehne # videolan -dot- org>,
//!            Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`)
//!   (compatible with MediaStrike's `LGPL-2.1-or-later` / `GPL-2.0-or-later` upstream provenance).
//!
//! Declares [`VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER`], the
//! [`VlcLibraryRepresentedItemCollectionViewItem`] protocol trait, the inherited
//! [`VlcMediaItemCollectionViewItem`] base state, and
//! [`VlcLibraryCollectionViewItem`].

use std::fmt;
use std::ops::{Deref, DerefMut};
use std::sync::Arc;

use crate::prelude::*;

/// Collection view item reuse identifier mirroring
/// `extern NSString *VLCLibraryCollectionViewItemIdentifier`.
pub const VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCLibraryCollectionViewItemIdentifier";

/// Base media item collection view item reuse identifier mirroring
/// `extern NSString *VLCMediaItemCollectionViewItemIdentifier`.
pub const VLC_MEDIA_ITEM_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCMediaItemCollectionViewItemIdentifier";

/// Parent group category mirroring `VLCMediaLibraryParentGroupType` used by
/// `VLCLibraryRepresentedItem`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcLibraryParentGroupType {
    /// No parent group / unknown context (plays item individually).
    #[default]
    Unknown,
    /// Video library section.
    VideoLibrary,
    /// Audio library section.
    AudioLibrary,
    /// Album grouping.
    Album,
    /// Artist grouping.
    Artist,
    /// Genre grouping.
    Genre,
    /// Playlist grouping.
    Playlist,
    /// Show / series grouping.
    Show,
}

/// Pure-Rust representation of `id<VLCMediaLibraryItemProtocol>` metadata
/// carried by [`VlcLibraryRepresentedItem`].
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryMediaItem {
    /// Persistent media library database identifier (`libraryID`).
    pub library_id: i64,
    /// Primary display title (`displayString`).
    pub display_string: String,
    /// Secondary descriptive subtitle (`primaryDetailString` / `secondaryDetailString`).
    pub detail_string: String,
    /// Media duration in VLC ticks (`VlcTick`).
    pub duration: VlcTick,
    /// Number of completed plays (`playCount`).
    pub play_count: u32,
    /// Normalized playback progress in `[0.0, 1.0]`.
    pub progress: f64,
    /// Whether the item represents a video/movie rather than audio.
    pub is_video: bool,
    /// Associated VLC metadata key/value map.
    pub meta: VlcMeta,
}

impl Default for VlcLibraryMediaItem {
    fn default() -> Self {
        Self {
            library_id: 0,
            display_string: String::new(),
            detail_string: String::new(),
            duration: VLC_TICK_INVALID,
            play_count: 0,
            progress: 0.0,
            is_video: false,
            meta: VlcMeta::new(),
        }
    }
}

impl VlcLibraryMediaItem {
    /// Creates a new [`VlcLibraryMediaItem`] with the given ID and title.
    pub fn new(library_id: i64, display_string: impl Into<String>) -> Self {
        Self {
            library_id,
            display_string: display_string.into(),
            ..Self::default()
        }
    }

    /// Sets the detail string and returns `self`.
    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail_string = detail.into();
        self
    }

    /// Sets the duration in VLC ticks and returns `self`.
    pub fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }

    /// Sets the play count and normalized progress (clamped to `[0.0, 1.0]`).
    pub fn with_playback_state(mut self, play_count: u32, progress: f64) -> Self {
        self.play_count = play_count;
        self.progress = if progress.is_finite() {
            progress.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self
    }

    /// Returns `true` if the item has never been played (`play_count == 0`).
    pub const fn is_unplayed(&self) -> bool {
        self.play_count == 0
    }
}

/// Pure-Rust representation of `@class VLCLibraryRepresentedItem` referenced by
/// `VLCLibraryCollectionViewItem.h` and `VLCLibraryRepresentedItemCollectionViewItem.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryRepresentedItem {
    /// Underlying media library item (`@property (readonly) id<VLCMediaLibraryItemProtocol> item`).
    pub item: Arc<VlcLibraryMediaItem>,
    /// Parent group classification (`@property (readonly) VLCMediaLibraryParentGroupType parentType`).
    pub parent_type: VlcLibraryParentGroupType,
    /// Optional explicit parent item (e.g., containing playlist).
    pub parent_item: Option<Arc<VlcLibraryMediaItem>>,
    /// Index within the resolved parent media array.
    pub item_index_in_parent: isize,
    /// Explicit position inside a playlist when duplicate library IDs exist.
    pub position_in_parent: isize,
}

impl VlcLibraryRepresentedItem {
    /// Initializes a represented item with a media item and parent group type
    /// (`- (instancetype)initWithItem:parentType:`).
    pub fn new(item: Arc<VlcLibraryMediaItem>, parent_type: VlcLibraryParentGroupType) -> Self {
        Self {
            item,
            parent_type,
            parent_item: None,
            item_index_in_parent: -1,
            position_in_parent: -1,
        }
    }

    /// Initializes a represented item with an explicit parent item and position
    /// (`- (instancetype)initWithItem:parentType:parentItem:positionInParent:`).
    pub fn with_parent(
        item: Arc<VlcLibraryMediaItem>,
        parent_type: VlcLibraryParentGroupType,
        parent_item: Option<Arc<VlcLibraryMediaItem>>,
        position_in_parent: isize,
    ) -> Self {
        Self {
            item,
            parent_type,
            parent_item,
            item_index_in_parent: position_in_parent,
            position_in_parent,
        }
    }
}

/// Protocol trait mirroring `@protocol VLCLibraryRepresentedItemCollectionViewItem <NSObject>`.
pub trait VlcLibraryRepresentedItemCollectionViewItem {
    /// Returns the currently represented library item, if any.
    fn represented_item(&self) -> Option<&Arc<VlcLibraryRepresentedItem>>;

    /// Replaces the represented library item (`@property (readwrite, strong, nonatomic, nullable)`).
    fn set_represented_item(&mut self, represented_item: Option<Arc<VlcLibraryRepresentedItem>>);
}

/// Base struct mirroring `@interface VLCMediaItemCollectionViewItem : NSCollectionViewItem`
/// from `views/VLCMediaItemCollectionViewItem.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaItemCollectionViewItem {
    /// Whether clicking an already selected item deselects it
    /// (`@property (readwrite, assign) BOOL deselectWhenClickedIfSelected`).
    pub deselect_when_clicked_if_selected: bool,
    /// Primary title text field value (`mediaTitleTextField`).
    pub media_title: String,
    /// Optional annotation badge text (`annotationTextField`).
    pub annotation: String,
    /// Unplayed badge text (`unplayedIndicatorTextField`).
    pub unplayed_indicator_text: String,
    /// Whether the unplayed indicator badge is hidden.
    pub unplayed_indicator_hidden: bool,
    /// Secondary subtitle/duration text (`secondaryInfoTextField`).
    pub secondary_info: String,
    /// Optional artwork identifier or path displayed in `mediaImageView`.
    pub media_image_name: Option<String>,
    /// Whether artwork uses circular cropping.
    pub circular_artwork: bool,
    /// Whether the instant-play overlay button is hidden (`playInstantlyButton`).
    pub play_instantly_button_hidden: bool,
    /// Whether the add-to-queue overlay button is hidden (`addToPlayQueueButton`).
    pub add_to_play_queue_button_hidden: bool,
    /// Normalized playback progress displayed in `progressIndicator`.
    pub progress: f64,
    /// Whether `progressIndicator` is hidden.
    pub progress_indicator_hidden: bool,
    /// Whether the selection highlight box is visible (`highlightBox`).
    pub highlighted: bool,
    /// Collection view item selection flag (`NSCollectionViewItem.selected`).
    pub selected: bool,
    /// Accessibility label attached to the root item view.
    pub accessibility_label: Option<String>,
}

impl Default for VlcMediaItemCollectionViewItem {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcMediaItemCollectionViewItem {
    /// Creates a new [`VlcMediaItemCollectionViewItem`] with default macOS nib state.
    pub fn new() -> Self {
        Self {
            deselect_when_clicked_if_selected: true,
            media_title: String::new(),
            annotation: String::new(),
            unplayed_indicator_text: String::new(),
            unplayed_indicator_hidden: true,
            secondary_info: String::new(),
            media_image_name: None,
            circular_artwork: false,
            play_instantly_button_hidden: true,
            add_to_play_queue_button_hidden: true,
            progress: 0.0,
            progress_indicator_hidden: true,
            highlighted: false,
            selected: false,
            accessibility_label: None,
        }
    }

    /// Resets transient display state before collection view cell reuse
    /// (`- (void)prepareForReuse`).
    pub fn prepare_for_reuse(&mut self) {
        self.deselect_when_clicked_if_selected = true;
        self.media_title.clear();
        self.annotation.clear();
        self.unplayed_indicator_hidden = true;
        self.secondary_info.clear();
        self.media_image_name = None;
        self.circular_artwork = false;
        self.play_instantly_button_hidden = true;
        self.add_to_play_queue_button_hidden = true;
        self.progress = 0.0;
        self.progress_indicator_hidden = true;
        self.highlighted = false;
        self.selected = false;
        self.accessibility_label = None;
    }
}

/// Safe pure-Rust port of `@interface VLCLibraryCollectionViewItem :
/// VLCMediaItemCollectionViewItem <VLCLibraryRepresentedItemCollectionViewItem>`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryCollectionViewItem {
    /// Inherited `VLCMediaItemCollectionViewItem` state.
    pub base: VlcMediaItemCollectionViewItem,
    /// Represented library item (`@property (readwrite, strong, nonatomic, nullable)`).
    represented_item: Option<Arc<VlcLibraryRepresentedItem>>,
    /// Whether the "mark unplayed" action button is shown
    /// (`@property (readwrite, nonatomic) BOOL showsMarkUnplayedButton`).
    shows_mark_unplayed_button: bool,
}

impl Default for VlcLibraryCollectionViewItem {
    fn default() -> Self {
        Self::new()
    }
}

impl Deref for VlcLibraryCollectionViewItem {
    type Target = VlcMediaItemCollectionViewItem;

    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

impl DerefMut for VlcLibraryCollectionViewItem {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}

impl VlcLibraryCollectionViewItem {
    /// Creates a new [`VlcLibraryCollectionViewItem`] with empty represented item
    /// and `shows_mark_unplayed_button = false`.
    pub fn new() -> Self {
        Self {
            base: VlcMediaItemCollectionViewItem::new(),
            represented_item: None,
            shows_mark_unplayed_button: false,
        }
    }

    /// Returns the collection view reuse identifier (`VLCLibraryCollectionViewItemIdentifier`).
    pub const fn identifier(&self) -> &'static str {
        VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER
    }

    /// Returns the represented library item, if assigned
    /// (`@property (readwrite, strong, nonatomic, nullable) VLCLibraryRepresentedItem *representedItem`).
    pub fn represented_item(&self) -> Option<&Arc<VlcLibraryRepresentedItem>> {
        self.represented_item.as_ref()
    }

    /// Assigns or clears the represented library item and updates derived display state
    /// when a new item is bound.
    pub fn set_represented_item(
        &mut self,
        represented_item: Option<Arc<VlcLibraryRepresentedItem>>,
    ) {
        let same_ptr = match (&self.represented_item, &represented_item) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if same_ptr {
            return;
        }

        self.represented_item = represented_item;
        self.sync_from_represented_item();
    }

    /// Returns whether the mark-unplayed button should be shown
    /// (`@property (readwrite, nonatomic) BOOL showsMarkUnplayedButton`).
    pub const fn shows_mark_unplayed_button(&self) -> bool {
        self.shows_mark_unplayed_button
    }

    /// Sets whether the mark-unplayed button should be shown
    /// (`@property (readwrite, nonatomic) BOOL showsMarkUnplayedButton`).
    pub fn set_shows_mark_unplayed_button(&mut self, shows: bool) {
        self.shows_mark_unplayed_button = shows;
    }

    /// Resets both inherited [`VlcMediaItemCollectionViewItem`] fields and
    /// library-item-specific properties before view reuse.
    pub fn prepare_for_reuse(&mut self) {
        self.base.prepare_for_reuse();
        self.represented_item = None;
        self.shows_mark_unplayed_button = false;
    }

    /// Validates that a represented item is attached before dispatching playback
    /// or contextual actions.
    pub fn require_represented_item(&self) -> VlcResult<&Arc<VlcLibraryRepresentedItem>> {
        self.represented_item
            .as_ref()
            .ok_or_else(|| VlcError::NoObj)
    }

    fn sync_from_represented_item(&mut self) {
        let Some(represented) = &self.represented_item else {
            self.base.media_title.clear();
            self.base.secondary_info.clear();
            self.base.unplayed_indicator_hidden = true;
            self.base.progress = 0.0;
            self.base.progress_indicator_hidden = true;
            self.base.accessibility_label = None;
            return;
        };

        let media = &represented.item;
        self.base.media_title = media.display_string.clone();
        self.base.secondary_info = if media.detail_string.is_empty() && media.duration > VLC_TICK_INVALID {
            format!("{}s", sec_from_vlc_tick(media.duration))
        } else {
            media.detail_string.clone()
        };
        self.base.unplayed_indicator_hidden = !(media.is_video && media.is_unplayed());
        self.base.progress = media.progress;
        self.base.progress_indicator_hidden = media.progress <= 0.0;
        self.base.accessibility_label = Some(media.display_string.clone());
    }
}

impl VlcLibraryRepresentedItemCollectionViewItem for VlcLibraryCollectionViewItem {
    fn represented_item(&self) -> Option<&Arc<VlcLibraryRepresentedItem>> {
        VlcLibraryCollectionViewItem::represented_item(self)
    }

    fn set_represented_item(&mut self, represented_item: Option<Arc<VlcLibraryRepresentedItem>>) {
        VlcLibraryCollectionViewItem::set_represented_item(self, represented_item);
    }
}

impl fmt::Display for VlcLibraryCollectionViewItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let title = self
            .represented_item
            .as_ref()
            .map(|r| r.item.display_string.as_str())
            .unwrap_or("<none>");
        write!(
            f,
            "VlcLibraryCollectionViewItem(id={}, item={:?}, shows_mark_unplayed_button={})",
            self.identifier(),
            title,
            self.shows_mark_unplayed_button
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifier_constant_and_defaults_match_header() {
        assert_eq!(
            VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER,
            "VLCLibraryCollectionViewItemIdentifier"
        );
        assert_eq!(
            VLC_MEDIA_ITEM_COLLECTION_VIEW_ITEM_IDENTIFIER,
            "VLCMediaItemCollectionViewItemIdentifier"
        );

        let item = VlcLibraryCollectionViewItem::new();
        assert_eq!(item.identifier(), VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER);
        assert!(item.represented_item().is_none());
        assert!(!item.shows_mark_unplayed_button());
        assert!(item.deselect_when_clicked_if_selected);
        assert!(matches!(item.require_represented_item(), Err(VlcError::NoObj)));
    }

    #[test]
    fn represented_item_protocol_and_shows_mark_unplayed_button_roundtrip() {
        let mut media = VlcLibraryMediaItem::new(42, "Big Buck Bunny")
            .with_duration(vlc_tick_from_sec(596))
            .with_playback_state(0, 0.25);
        media.is_video = true;

        let represented = Arc::new(VlcLibraryRepresentedItem::new(
            Arc::new(media),
            VlcLibraryParentGroupType::VideoLibrary,
        ));

        let mut view_item = VlcLibraryCollectionViewItem::new();
        let proto: &mut dyn VlcLibraryRepresentedItemCollectionViewItem = &mut view_item;
        proto.set_represented_item(Some(Arc::clone(&represented)));

        assert!(
            proto
                .represented_item()
                .is_some_and(|r| Arc::ptr_eq(r, &represented))
        );
        assert_eq!(view_item.media_title, "Big Buck Bunny");
        assert_eq!(view_item.secondary_info, "596s");
        assert!(!view_item.unplayed_indicator_hidden);
        assert!(!view_item.progress_indicator_hidden);
        assert_eq!(view_item.progress, 0.25);

        view_item.set_shows_mark_unplayed_button(true);
        assert!(view_item.shows_mark_unplayed_button());
        assert!(view_item.require_represented_item().is_ok());
    }

    #[test]
    fn prepare_for_reuse_clears_represented_item_and_resets_flags() {
        let media = Arc::new(
            VlcLibraryMediaItem::new(7, "Audio Track")
                .with_detail("Album Artist")
                .with_playback_state(2, 0.75),
        );
        let represented = Arc::new(VlcLibraryRepresentedItem::with_parent(
            media,
            VlcLibraryParentGroupType::Playlist,
            None,
            3,
        ));

        let mut view_item = VlcLibraryCollectionViewItem::new();
        view_item.set_represented_item(Some(represented));
        view_item.set_shows_mark_unplayed_button(true);
        view_item.deselect_when_clicked_if_selected = false;
        view_item.circular_artwork = true;
        view_item.selected = true;

        view_item.prepare_for_reuse();

        assert!(view_item.represented_item().is_none());
        assert!(!view_item.shows_mark_unplayed_button());
        assert!(view_item.deselect_when_clicked_if_selected);
        assert!(!view_item.circular_artwork);
        assert!(!view_item.selected);
        assert!(view_item.media_title.is_empty());
        assert!(view_item.secondary_info.is_empty());
        assert!(view_item.unplayed_indicator_hidden);
        assert!(view_item.progress_indicator_hidden);
        assert_eq!(
            view_item.to_string(),
            "VlcLibraryCollectionViewItem(id=VLCLibraryCollectionViewItemIdentifier, item=\"<none>\", shows_mark_unplayed_button=false)"
        );
    }
}
