//! Pure-Rust port of `modules/gui/macosx/library/VLCLibraryCollectionViewMediaItemListSupplementaryDetailView.h`
//! from `videolan/vlc`.
//!
//! Copyright (C) 2022 VLC authors and VideoLAN
//!
//! Upstream license: GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (GPL-2.0-or-later).

use crate::prelude::*;

/// Collection view reuse identifier for
/// `VLCLibraryCollectionViewMediaItemListSupplementaryDetailView`.
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER: &str =
    "VLCLibraryCollectionViewMediaItemListSupplementaryDetailViewIdentifier";

/// Collection view supplementary element kind for
/// `VLCLibraryCollectionViewMediaItemListSupplementaryDetailView`.
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemListSupplementaryDetailViewIdentifier";

/// Rust alias matching `NSCollectionViewSupplementaryElementKind`.
pub type CollectionViewSupplementaryElementKind = &'static str;

/// Scroll direction mirroring `NSCollectionViewScrollDirection`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CollectionViewScrollDirection {
    #[default]
    Vertical,
    Horizontal,
}

/// State model for an `NSTextField` outlet.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TextFieldOutlet {
    pub string_value: String,
    pub hidden: bool,
    pub enabled: bool,
}

impl TextFieldOutlet {
    pub fn new() -> Self {
        Self {
            string_value: String::new(),
            hidden: false,
            enabled: true,
        }
    }

    pub fn set_text(&mut self, value: impl Into<String>) {
        self.string_value = value.into();
    }
}

/// State model for an `NSButton` outlet.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ButtonOutlet {
    pub title: String,
    pub action_selector: Option<&'static str>,
    pub enabled: bool,
    pub hidden: bool,
}

impl Default for ButtonOutlet {
    fn default() -> Self {
        Self {
            title: String::new(),
            action_selector: None,
            enabled: true,
            hidden: false,
        }
    }
}

impl ButtonOutlet {
    pub fn with_selector(selector: &'static str) -> Self {
        Self {
            title: String::new(),
            action_selector: Some(selector),
            enabled: true,
            hidden: false,
        }
    }
}

/// State model for a `VLCImageView` outlet.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ImageViewOutlet {
    pub artwork_mrl: Option<String>,
    pub has_image: bool,
}

impl ImageViewOutlet {
    pub fn set_artwork(&mut self, mrl: Option<String>) {
        self.has_image = mrl.as_ref().is_some_and(|s| !s.is_empty());
        self.artwork_mrl = mrl;
    }
}

/// State model for an `NSTableView` outlet listing media item tracks.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TableViewOutlet {
    pub row_count: usize,
    pub row_height: f64,
    pub selected_row: Option<usize>,
}

impl TableViewOutlet {
    pub fn new() -> Self {
        Self {
            row_count: 0,
            row_height: 24.0,
            selected_row: None,
        }
    }

    pub fn select_row(&mut self, row: usize) -> VlcResult<()> {
        if row >= self.row_count {
            return Err(VlcError::InvalidArg(format!(
                "row index {row} out of bounds for table with {} rows",
                self.row_count
            )));
        }
        self.selected_row = Some(row);
        Ok(())
    }
}

/// Represents a media library item summary displayed by the supplementary detail view.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RepresentedMediaItem {
    pub library_id: i64,
    pub title: String,
    pub primary_detail: String,
    pub secondary_detail: Option<String>,
    pub year: Option<u16>,
    pub duration: VlcTick,
    pub track_count: usize,
    pub artwork_mrl: Option<String>,
    pub meta: VlcMeta,
}

/// Actions declared as `IBAction` methods on
/// `VLCLibraryCollectionViewMediaItemListSupplementaryDetailView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MediaItemListDetailAction {
    Play,
    Enqueue,
    PrimaryDetail,
    SecondaryDetail,
}

/// Trait corresponding to the `IBAction` interface of
/// `VLCLibraryCollectionViewMediaItemListSupplementaryDetailView`.
pub trait MediaItemListSupplementaryDetailViewActions {
    fn play_action(&mut self, sender_tag: i64) -> VlcResult<MediaItemListDetailAction>;
    fn enqueue_action(&mut self, sender_tag: i64) -> VlcResult<MediaItemListDetailAction>;
    fn primary_detail_action(&mut self, sender_tag: i64) -> VlcResult<MediaItemListDetailAction>;
    fn secondary_detail_action(&mut self, sender_tag: i64) -> VlcResult<MediaItemListDetailAction>;
}

/// Pure-Rust representation of the Objective-C class
/// `VLCLibraryCollectionViewMediaItemListSupplementaryDetailView`
/// (subclass of `VLCLibraryCollectionViewSupplementaryDetailView`).
#[derive(Debug, Clone, PartialEq)]
pub struct VLCLibraryCollectionViewMediaItemListSupplementaryDetailView {
    /// Inherited `representedItem` reference.
    pub represented_item: Option<RepresentedMediaItem>,
    /// Inherited `layoutScrollDirection` property.
    pub layout_scroll_direction: CollectionViewScrollDirection,
    /// `IBOutlet NSTextField *titleTextField`
    pub title_text_field: TextFieldOutlet,
    /// `IBOutlet NSButton *primaryDetailTextButton`
    pub primary_detail_text_button: ButtonOutlet,
    /// `IBOutlet NSButton *secondaryDetailTextButton`
    pub secondary_detail_text_button: ButtonOutlet,
    /// `IBOutlet NSTextField *yearAndDurationTextField`
    pub year_and_duration_text_field: TextFieldOutlet,
    /// `IBOutlet VLCImageView *artworkImageView`
    pub artwork_image_view: ImageViewOutlet,
    /// `IBOutlet NSTableView *tableView`
    pub table_view: TableViewOutlet,
    /// `IBOutlet NSButton *playButton`
    pub play_button: ButtonOutlet,
    /// Recorded sequence of dispatched actions and `(sender_tag)` pairs.
    pub dispatched_actions: Vec<(MediaItemListDetailAction, i64)>,
}

impl Default for VLCLibraryCollectionViewMediaItemListSupplementaryDetailView {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCLibraryCollectionViewMediaItemListSupplementaryDetailView {
    /// Creates a new detail view state matching nib initialization defaults.
    pub fn new() -> Self {
        let mut view = Self {
            represented_item: None,
            layout_scroll_direction: CollectionViewScrollDirection::Vertical,
            title_text_field: TextFieldOutlet::new(),
            primary_detail_text_button: ButtonOutlet::with_selector("primaryDetailAction:"),
            secondary_detail_text_button: ButtonOutlet::with_selector("secondaryDetailAction:"),
            year_and_duration_text_field: TextFieldOutlet::new(),
            artwork_image_view: ImageViewOutlet::default(),
            table_view: TableViewOutlet::new(),
            play_button: ButtonOutlet::with_selector("playAction:"),
            dispatched_actions: Vec::new(),
        };
        view.update_representation();
        view
    }

    /// Returns the reuse identifier declared in the header.
    pub const fn identifier() -> &'static str {
        VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER
    }

    /// Returns the supplementary element kind declared in the header.
    pub const fn supplementary_element_kind() -> CollectionViewSupplementaryElementKind {
        VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND
    }

    /// Sets `representedItem` and refreshes all outlet fields accordingly.
    pub fn set_represented_item(&mut self, item: Option<RepresentedMediaItem>) {
        self.represented_item = item;
        self.update_representation();
    }

    /// Synchronizes outlets with the current `represented_item`.
    pub fn update_representation(&mut self) {
        let Some(item) = &self.represented_item else {
            self.title_text_field.set_text("");
            self.primary_detail_text_button.title.clear();
            self.primary_detail_text_button.hidden = true;
            self.secondary_detail_text_button.title.clear();
            self.secondary_detail_text_button.hidden = true;
            self.year_and_duration_text_field.set_text("");
            self.artwork_image_view.set_artwork(None);
            self.table_view.row_count = 0;
            self.table_view.selected_row = None;
            self.play_button.enabled = false;
            return;
        };

        self.title_text_field.set_text(item.title.clone());
        self.primary_detail_text_button.title = item.primary_detail.clone();
        self.primary_detail_text_button.hidden = item.primary_detail.is_empty();

        match &item.secondary_detail {
            Some(detail) if !detail.is_empty() => {
                self.secondary_detail_text_button.title = detail.clone();
                self.secondary_detail_text_button.hidden = false;
            }
            _ => {
                self.secondary_detail_text_button.title.clear();
                self.secondary_detail_text_button.hidden = true;
            }
        }

        let duration_secs = if item.duration > 0 {
            sec_from_vlc_tick(item.duration)
        } else {
            0
        };
        let duration_str = format_duration_mm_ss(duration_secs);
        let year_and_duration = match item.year {
            Some(year) => format!("{year} · {duration_str}"),
            None => duration_str,
        };
        self.year_and_duration_text_field.set_text(year_and_duration);

        self.artwork_image_view.set_artwork(item.artwork_mrl.clone());
        self.table_view.row_count = item.track_count;
        self.table_view.selected_row = None;
        self.play_button.enabled = item.library_id > 0;
    }

    fn require_represented_item(&self) -> VlcResult<&RepresentedMediaItem> {
        self.represented_item
            .as_ref()
            .ok_or(VlcError::NoObj)
    }

    fn record_action(
        &mut self,
        action: MediaItemListDetailAction,
        sender_tag: i64,
    ) -> VlcResult<MediaItemListDetailAction> {
        self.require_represented_item()?;
        self.dispatched_actions.push((action, sender_tag));
        Ok(action)
    }
}

impl MediaItemListSupplementaryDetailViewActions
    for VLCLibraryCollectionViewMediaItemListSupplementaryDetailView
{
    fn play_action(&mut self, sender_tag: i64) -> VlcResult<MediaItemListDetailAction> {
        if !self.play_button.enabled {
            return Err(VlcError::NoObj);
        }
        self.record_action(MediaItemListDetailAction::Play, sender_tag)
    }

    fn enqueue_action(&mut self, sender_tag: i64) -> VlcResult<MediaItemListDetailAction> {
        self.record_action(MediaItemListDetailAction::Enqueue, sender_tag)
    }

    fn primary_detail_action(&mut self, sender_tag: i64) -> VlcResult<MediaItemListDetailAction> {
        if self.primary_detail_text_button.hidden {
            return Err(VlcError::NotFound(
                "primary detail action unavailable when button is hidden".to_string(),
            ));
        }
        self.record_action(MediaItemListDetailAction::PrimaryDetail, sender_tag)
    }

    fn secondary_detail_action(&mut self, sender_tag: i64) -> VlcResult<MediaItemListDetailAction> {
        if self.secondary_detail_text_button.hidden {
            return Err(VlcError::NotFound(
                "secondary detail action unavailable when button is hidden".to_string(),
            ));
        }
        self.record_action(MediaItemListDetailAction::SecondaryDetail, sender_tag)
    }
}

fn format_duration_mm_ss(total_seconds: i64) -> String {
    let clamped = total_seconds.max(0);
    let minutes = clamped / 60;
    let seconds = clamped % 60;
    format!("{minutes}:{seconds:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifier_and_kind_constants_match_upstream() {
        assert_eq!(
            VLCLibraryCollectionViewMediaItemListSupplementaryDetailView::identifier(),
            "VLCLibraryCollectionViewMediaItemListSupplementaryDetailViewIdentifier"
        );
        assert_eq!(
            VLCLibraryCollectionViewMediaItemListSupplementaryDetailView::supplementary_element_kind(),
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER
        );
    }

    #[test]
    fn update_representation_populates_and_clears_outlets() {
        let mut view = VLCLibraryCollectionViewMediaItemListSupplementaryDetailView::new();
        assert!(!view.play_button.enabled);

        let mut meta = VlcMeta::new();
        meta.set("album", "Kind of Blue");
        let item = RepresentedMediaItem {
            library_id: 42,
            title: "Kind of Blue".to_string(),
            primary_detail: "Miles Davis".to_string(),
            secondary_detail: Some("Jazz".to_string()),
            year: Some(1959),
            duration: vlc_tick_from_sec(2744),
            track_count: 5,
            artwork_mrl: Some("file:///cover.jpg".to_string()),
            meta,
        };

        view.set_represented_item(Some(item));
        assert_eq!(view.title_text_field.string_value, "Kind of Blue");
        assert_eq!(view.primary_detail_text_button.title, "Miles Davis");
        assert!(!view.primary_detail_text_button.hidden);
        assert_eq!(view.secondary_detail_text_button.title, "Jazz");
        assert!(!view.secondary_detail_text_button.hidden);
        assert_eq!(view.year_and_duration_text_field.string_value, "1959 · 45:44");
        assert!(view.artwork_image_view.has_image);
        assert_eq!(view.table_view.row_count, 5);
        assert!(view.play_button.enabled);

        view.set_represented_item(None);
        assert_eq!(view.title_text_field.string_value, "");
        assert!(view.primary_detail_text_button.hidden);
        assert!(view.secondary_detail_text_button.hidden);
        assert!(!view.artwork_image_view.has_image);
        assert_eq!(view.table_view.row_count, 0);
        assert!(!view.play_button.enabled);
    }

    #[test]
    fn actions_validate_state_and_record_dispatches() {
        let mut view = VLCLibraryCollectionViewMediaItemListSupplementaryDetailView::new();
        assert_eq!(view.play_action(0), Err(VlcError::NoObj));
        assert_eq!(view.enqueue_action(0), Err(VlcError::NoObj));

        view.set_represented_item(Some(RepresentedMediaItem {
            library_id: 7,
            title: "Track Collection".to_string(),
            primary_detail: "Artist".to_string(),
            secondary_detail: None,
            year: None,
            duration: vlc_tick_from_sec(185),
            track_count: 3,
            artwork_mrl: None,
            meta: VlcMeta::new(),
        }));

        assert_eq!(view.play_action(1), Ok(MediaItemListDetailAction::Play));
        assert_eq!(view.enqueue_action(2), Ok(MediaItemListDetailAction::Enqueue));
        assert_eq!(
            view.primary_detail_action(3),
            Ok(MediaItemListDetailAction::PrimaryDetail)
        );
        assert!(matches!(
            view.secondary_detail_action(4),
            Err(VlcError::NotFound(_))
        ));
        assert_eq!(
            view.dispatched_actions,
            vec![
                (MediaItemListDetailAction::Play, 1),
                (MediaItemListDetailAction::Enqueue, 2),
                (MediaItemListDetailAction::PrimaryDetail, 3),
            ]
        );
        assert!(view.table_view.select_row(2).is_ok());
        assert!(matches!(view.table_view.select_row(3), Err(VlcError::InvalidArg(_))));
    }
}
