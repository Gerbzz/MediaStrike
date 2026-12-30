//! Pure-Rust port of `videolan/vlc`:
//! `modules/gui/macosx/library/media-source/VLCMediaSourceCollectionViewItem.h`
//!
//! Upstream provenance:
//! - Original file: `modules/gui/macosx/library/media-source/VLCMediaSourceCollectionViewItem.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne, Claudio Cambra
//! - License: GPL-2.0-or-later (compatible with crate LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! Declares the collection-view reuse identifier and the
//! `VlcMediaSourceCollectionViewItem` interface/state model representing an
//! optional `VlcInputItem` in the macOS media-source collection view.

use crate::prelude::*;

/// Collection-view reuse identifier corresponding to
/// `extern NSString *VLCMediaSourceCollectionViewItemIdentifier`.
pub const VLC_MEDIA_SOURCE_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCMediaSourceCollectionViewItemIdentifier";

/// Default nib name used by `VLCMediaSourceCollectionViewItem` when inheriting
/// from `VLCMediaItemCollectionViewItem`.
pub const VLC_MEDIA_ITEM_COLLECTION_VIEW_ITEM_NIB: &str = "VLCMediaItemCollectionViewItem";

/// Input item classification (`enum input_item_type_e`) referenced by
/// `VLCInputItem` for media-source collection view presentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum InputItemType {
    #[default]
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Stream,
    Playlist,
    Node,
}

impl InputItemType {
    /// Returns the user-visible badge annotation for media-source items, if any.
    pub const fn annotation_label(self) -> Option<&'static str> {
        match self {
            Self::Stream => Some("Stream"),
            Self::Playlist => Some("Playlist"),
            Self::Disc => Some("Disk"),
            Self::Unknown | Self::File | Self::Directory | Self::Card | Self::Node => None,
        }
    }
}

/// Self-contained pure-Rust representation of `VLCInputItem` referenced by
/// `@property (readwrite, strong, nonatomic, nullable) VLCInputItem *representedItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcInputItem {
    pub mrl: String,
    pub name: String,
    pub duration: VlcTick,
    pub input_type: InputItemType,
    pub finder_tags: Vec<String>,
    pub meta: VlcMeta,
}

impl Default for VlcInputItem {
    fn default() -> Self {
        Self {
            mrl: String::new(),
            name: String::new(),
            duration: VLC_TICK_INVALID,
            input_type: InputItemType::Unknown,
            finder_tags: Vec::new(),
            meta: VlcMeta::new(),
        }
    }
}

impl VlcInputItem {
    /// Creates a new `VlcInputItem` with the given MRL and display name.
    pub fn new(mrl: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            mrl: mrl.into(),
            name: name.into(),
            ..Self::default()
        }
    }

    /// Sets the item's `InputItemType`.
    pub fn with_type(mut self, input_type: InputItemType) -> Self {
        self.input_type = input_type;
        self
    }

    /// Sets the item's duration in `VlcTick` units.
    pub fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }

    /// Attaches Finder tags displayed in the collection item's secondary info label.
    pub fn with_finder_tags<I, S>(mut self, tags: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.finder_tags = tags.into_iter().map(Into::into).collect();
        self
    }

    /// Validates that the represented input item has a non-empty MRL.
    pub fn validate(&self) -> VlcResult<()> {
        if self.mrl.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "VlcInputItem MRL must not be empty".to_string(),
            ));
        }
        Ok(())
    }
}

/// Inherited presentation state from `VLCMediaItemCollectionViewItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaItemCollectionViewBase {
    pub nib_name: String,
    pub deselect_when_clicked_if_selected: bool,
    pub media_title: String,
    pub annotation: String,
    pub annotation_hidden: bool,
    pub secondary_info: String,
    pub secondary_info_hidden: bool,
    pub unplayed_indicator_hidden: bool,
    pub progress_hidden: bool,
}

impl Default for MediaItemCollectionViewBase {
    fn default() -> Self {
        Self {
            nib_name: VLC_MEDIA_ITEM_COLLECTION_VIEW_ITEM_NIB.to_string(),
            deselect_when_clicked_if_selected: false,
            media_title: String::new(),
            annotation: String::new(),
            annotation_hidden: true,
            secondary_info: String::new(),
            secondary_info_hidden: true,
            unplayed_indicator_hidden: true,
            progress_hidden: true,
        }
    }
}

impl MediaItemCollectionViewBase {
    /// Resets transient display fields when a collection view item is recycled.
    pub fn prepare_for_reuse(&mut self) {
        self.media_title.clear();
        self.annotation.clear();
        self.annotation_hidden = true;
        self.secondary_info.clear();
        self.secondary_info_hidden = true;
        self.unplayed_indicator_hidden = true;
        self.progress_hidden = true;
    }
}

/// Pure-Rust port of `@interface VLCMediaSourceCollectionViewItem : VLCMediaItemCollectionViewItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaSourceCollectionViewItem {
    pub base: MediaItemCollectionViewBase,
    represented_item: Option<VlcInputItem>,
}

impl Default for VlcMediaSourceCollectionViewItem {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcMediaSourceCollectionViewItem {
    /// Creates an empty collection view item initialized with the standard nib name.
    pub fn new() -> Self {
        Self {
            base: MediaItemCollectionViewBase::default(),
            represented_item: None,
        }
    }

    /// Returns the static reuse identifier (`VLCMediaSourceCollectionViewItemIdentifier`).
    pub const fn identifier() -> &'static str {
        VLC_MEDIA_SOURCE_COLLECTION_VIEW_ITEM_IDENTIFIER
    }

    /// Reads `@property (readwrite, strong, nonatomic, nullable) VLCInputItem *representedItem`.
    pub fn represented_item(&self) -> Option<&VlcInputItem> {
        self.represented_item.as_ref()
    }

    /// Returns a mutable reference to `represented_item` if present.
    pub fn represented_item_mut(&mut self) -> Option<&mut VlcInputItem> {
        self.represented_item.as_mut()
    }

    /// Returns `true` when a `VlcInputItem` is currently bound.
    pub fn has_represented_item(&self) -> bool {
        self.represented_item.is_some()
    }

    /// Assigns `represented_item` and refreshes presentation fields if the item changed.
    pub fn set_represented_item(&mut self, item: Option<VlcInputItem>) {
        if self.represented_item == item {
            return;
        }
        self.represented_item = item;
        self.update_representation();
    }

    /// Clears `represented_item` and resets inherited view fields for reuse.
    pub fn prepare_for_reuse(&mut self) {
        self.base.prepare_for_reuse();
        self.represented_item = None;
    }

    /// Synchronizes title, media-type annotation, and tag text with `represented_item`.
    pub fn update_representation(&mut self) {
        let Some(item) = self.represented_item.as_ref() else {
            self.base.prepare_for_reuse();
            return;
        };

        self.base.media_title = item.name.clone();

        if let Some(label) = item.input_type.annotation_label() {
            self.base.annotation = label.to_string();
            self.base.annotation_hidden = false;
        } else {
            self.base.annotation.clear();
            self.base.annotation_hidden = true;
        }

        if item.finder_tags.is_empty() {
            self.base.secondary_info.clear();
            self.base.secondary_info_hidden = true;
        } else {
            self.base.secondary_info = item.finder_tags.join(", ");
            self.base.secondary_info_hidden = false;
        }
    }

    /// Validates that a `represented_item` is attached and carries a valid MRL.
    pub fn validate_represented_item(&self) -> VlcResult<()> {
        let item = self.represented_item.as_ref().ok_or(VlcError::NoObj)?;
        item.validate()
    }
}

/// Trait capturing the public interface contract of `VLCMediaSourceCollectionViewItem.h`.
pub trait MediaSourceCollectionViewItemProtocol {
    fn item_identifier(&self) -> &'static str;
    fn represented_item(&self) -> Option<&VlcInputItem>;
    fn set_represented_item(&mut self, item: Option<VlcInputItem>);
    fn prepare_for_reuse(&mut self);
}

impl MediaSourceCollectionViewItemProtocol for VlcMediaSourceCollectionViewItem {
    fn item_identifier(&self) -> &'static str {
        Self::identifier()
    }

    fn represented_item(&self) -> Option<&VlcInputItem> {
        self.represented_item()
    }

    fn set_represented_item(&mut self, item: Option<VlcInputItem>) {
        self.set_represented_item(item);
    }

    fn prepare_for_reuse(&mut self) {
        self.prepare_for_reuse();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_identifier_and_initial_state() {
        assert_eq!(
            VLC_MEDIA_SOURCE_COLLECTION_VIEW_ITEM_IDENTIFIER,
            "VLCMediaSourceCollectionViewItemIdentifier"
        );
        assert_eq!(
            VlcMediaSourceCollectionViewItem::identifier(),
            VLC_MEDIA_SOURCE_COLLECTION_VIEW_ITEM_IDENTIFIER
        );

        let item = VlcMediaSourceCollectionViewItem::new();
        assert_eq!(item.base.nib_name, "VLCMediaItemCollectionViewItem");
        assert!(!item.has_represented_item());
        assert!(item.represented_item().is_none());
        assert!(item.base.annotation_hidden);
        assert!(item.base.secondary_info_hidden);
    }

    #[test]
    fn test_set_represented_item_updates_presentation() {
        let mut view_item = VlcMediaSourceCollectionViewItem::new();
        let stream = VlcInputItem::new("https://example.org/live.m3u8", "Example Stream")
            .with_type(InputItemType::Stream)
            .with_duration(vlc_tick_from_sec(120))
            .with_finder_tags(["4K", "Live"]);

        view_item.set_represented_item(Some(stream));
        assert!(view_item.has_represented_item());
        assert_eq!(view_item.base.media_title, "Example Stream");
        assert_eq!(view_item.base.annotation, "Stream");
        assert!(!view_item.base.annotation_hidden);
        assert_eq!(view_item.base.secondary_info, "4K, Live");
        assert!(!view_item.base.secondary_info_hidden);

        let disc = VlcInputItem::new("dvd:///dev/rdisk2", "Movie Disc").with_type(InputItemType::Disc);
        view_item.set_represented_item(Some(disc));
        assert_eq!(view_item.base.annotation, "Disk");
        assert!(!view_item.base.annotation_hidden);
        assert!(view_item.base.secondary_info_hidden);

        let file = VlcInputItem::new("file:///media/clip.mkv", "Clip").with_type(InputItemType::File);
        view_item.set_represented_item(Some(file));
        assert!(view_item.base.annotation_hidden);
        assert!(view_item.base.annotation.is_empty());
    }

    #[test]
    fn test_prepare_for_reuse_resets_represented_item() {
        let mut view_item = VlcMediaSourceCollectionViewItem::new();
        let playlist = VlcInputItem::new("file:///music/mix.m3u", "Weekend Mix")
            .with_type(InputItemType::Playlist)
            .with_finder_tags(["Favorites"]);

        view_item.set_represented_item(Some(playlist));
        assert_eq!(view_item.base.annotation, "Playlist");

        view_item.prepare_for_reuse();
        assert!(!view_item.has_represented_item());
        assert!(view_item.represented_item().is_none());
        assert!(view_item.base.media_title.is_empty());
        assert!(view_item.base.annotation.is_empty());
        assert!(view_item.base.annotation_hidden);
        assert!(view_item.base.secondary_info.is_empty());
        assert!(view_item.base.secondary_info_hidden);
    }

    #[test]
    fn test_validation_and_protocol_contract() {
        let mut view_item = VlcMediaSourceCollectionViewItem::new();
        assert_eq!(view_item.validate_represented_item(), Err(VlcError::NoObj));

        let invalid = VlcInputItem::new("   ", "Blank MRL");
        view_item.set_represented_item(Some(invalid));
        assert!(matches!(
            view_item.validate_represented_item(),
            Err(VlcError::InvalidArg(_))
        ));

        let valid = VlcInputItem::new("file:///tmp/demo.mp4", "Demo").with_duration(VLC_TICK_0);
        MediaSourceCollectionViewItemProtocol::set_represented_item(&mut view_item, Some(valid));
        assert_eq!(
            view_item.item_identifier(),
            VLC_MEDIA_SOURCE_COLLECTION_VIEW_ITEM_IDENTIFIER
        );
        assert_eq!(view_item.validate_represented_item(), Ok(()));
    }
}
