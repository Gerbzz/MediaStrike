//! Pure-Rust port of `videolan/vlc` upstream header:
//! `modules/gui/macosx/library/audio-library/VLCLibraryCollectionViewAudioGroupSupplementaryDetailView.h`
//!
//! Upstream provenance:
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - Author: Claudio Cambra <claudio.cambra@gmail.com>
//! - License: GPL-2.0-or-later
//!
//! Declares the supplementary detail view identifiers and outlet contract for
//! displaying an audio group (artist/genre/album group) header and its albums
//! table inside the macOS media library collection view.

use crate::prelude::*;

/// Upstream Objective-C identifier constant:
/// `VLCLibraryCollectionViewAudioGroupSupplementaryDetailViewIdentifier`.
pub const VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER: &str =
    "VLCLibraryCollectionViewAudioGroupSupplementaryDetailViewIdentifier";

/// Upstream `NSCollectionViewSupplementaryElementKind` constant:
/// `VLCLibraryCollectionViewAudioGroupSupplementaryDetailViewKind`.
pub const VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewAudioGroupSupplementaryDetailViewIdentifier";

/// Exact-name constant alias for `VLCLibraryCollectionViewAudioGroupSupplementaryDetailViewIdentifier`.
#[allow(non_upper_case_globals)]
pub const VLCLibraryCollectionViewAudioGroupSupplementaryDetailViewIdentifier: &str =
    VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER;

/// Exact-name constant alias for `VLCLibraryCollectionViewAudioGroupSupplementaryDetailViewKind`.
#[allow(non_upper_case_globals)]
pub const VLCLibraryCollectionViewAudioGroupSupplementaryDetailViewKind: &str =
    VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND;

/// Type alias mirroring `NSCollectionViewSupplementaryElementKind`.
pub type CollectionViewSupplementaryElementKind = &'static str;

/// Scroll direction mirroring `NSCollectionViewScrollDirection`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CollectionViewScrollDirection {
    #[default]
    Vertical,
    Horizontal,
}

/// Parent grouping category for a represented audio group item.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioGroupParentType {
    #[default]
    Unknown,
    Artist,
    Genre,
    Album,
}

/// Forward-declared `@class VLCImageView` handle representation.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VLCImageView {
    pub image_name: Option<String>,
    pub aspect_ratio: VlcRational,
    pub is_rounded: bool,
}

impl VLCImageView {
    pub fn new(image_name: impl Into<String>, aspect_ratio: VlcRational) -> Self {
        Self {
            image_name: Some(image_name.into()),
            aspect_ratio,
            is_rounded: false,
        }
    }
}

/// Outlet model mirroring `NSLayoutConstraint`.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutConstraint {
    pub constant: f64,
    pub active: bool,
    pub identifier: Option<String>,
}

impl Default for LayoutConstraint {
    fn default() -> Self {
        Self {
            constant: 0.0,
            active: true,
            identifier: None,
        }
    }
}

/// Outlet model mirroring `NSTextField`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TextFieldOutlet {
    pub string_value: String,
    pub font_name: Option<String>,
    pub hidden: bool,
}

/// Outlet model mirroring `NSTableView`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TableViewOutlet {
    pub row_count: usize,
    pub selected_row: Option<usize>,
    pub reload_count: usize,
}

impl TableViewOutlet {
    /// Updates row count and records a table reload cycle.
    pub fn reload_with_row_count(&mut self, row_count: usize) {
        self.row_count = row_count;
        if let Some(selected) = self.selected_row {
            if selected >= row_count {
                self.selected_row = None;
            }
        }
        self.reload_count = self.reload_count.saturating_add(1);
    }
}

/// Outlet model mirroring `NSClipView`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ClipViewOutlet {
    pub bounds_origin: (f64, f64),
    pub content_size: (f64, f64),
}

/// Outlet model mirroring `NSScrollView`.
#[derive(Debug, Clone, PartialEq)]
pub struct ScrollViewOutlet {
    pub has_vertical_scroller: bool,
    pub has_horizontal_scroller: bool,
    pub scroll_offset: (f64, f64),
}

impl Default for ScrollViewOutlet {
    fn default() -> Self {
        Self {
            has_vertical_scroller: true,
            has_horizontal_scroller: false,
            scroll_offset: (0.0, 0.0),
        }
    }
}

/// Audio group model represented by the supplementary detail view.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioGroupRepresentation {
    pub group_id: u64,
    pub display_string: String,
    pub parent_type: AudioGroupParentType,
    pub album_titles: Vec<String>,
    pub metadata: VlcMeta,
}

impl AudioGroupRepresentation {
    pub fn new(
        group_id: u64,
        display_string: impl Into<String>,
        parent_type: AudioGroupParentType,
        album_titles: Vec<String>,
    ) -> Self {
        Self {
            group_id,
            display_string: display_string.into(),
            parent_type,
            album_titles,
            metadata: VlcMeta::new(),
        }
    }
}

/// Base properties inherited from `VLCLibraryCollectionViewSupplementaryDetailView`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VLCLibraryCollectionViewSupplementaryDetailViewBase {
    pub represented_item: Option<AudioGroupRepresentation>,
    pub selected_item_index: Option<usize>,
    pub layout_scroll_direction: CollectionViewScrollDirection,
    pub content_view_top_constraint: Option<LayoutConstraint>,
    pub content_view_bottom_constraint: Option<LayoutConstraint>,
    pub content_view_left_constraint: Option<LayoutConstraint>,
    pub content_view_right_constraint: Option<LayoutConstraint>,
    pub internal_scroll_view: Option<ScrollViewOutlet>,
    pub play_button_enabled: bool,
    pub enqueue_button_enabled: bool,
}

/// Contract inherited from `VLCLibraryCollectionViewSupplementaryDetailView`.
pub trait SupplementaryDetailView {
    fn configure_play_and_enqueue(&mut self, play_enabled: bool, enqueue_enabled: bool);
    fn update_representation(&mut self) -> VlcResult<()>;
}

/// Pure-Rust representation of `VLCLibraryCollectionViewAudioGroupSupplementaryDetailView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCLibraryCollectionViewAudioGroupSupplementaryDetailView {
    pub base: VLCLibraryCollectionViewSupplementaryDetailViewBase,
    /// Mirrors `@property (readwrite, weak) IBOutlet NSTextField *audioGroupNameTextField`.
    pub audio_group_name_text_field: Option<TextFieldOutlet>,
    /// Mirrors `@property (readwrite, weak) IBOutlet NSTableView *audioGroupAlbumsTableView`.
    pub audio_group_albums_table_view: Option<TableViewOutlet>,
    /// Mirrors `@property (readwrite, weak) IBOutlet NSClipView *tableClipView`.
    pub table_clip_view: Option<ClipViewOutlet>,
    /// Mirrors `@property (readwrite, weak) IBOutlet NSScrollView *tableScrollView`.
    pub table_scroll_view: Option<ScrollViewOutlet>,
}

impl Default for VLCLibraryCollectionViewAudioGroupSupplementaryDetailView {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCLibraryCollectionViewAudioGroupSupplementaryDetailView {
    /// Creates a supplementary detail view with default-connected IBOutlets.
    pub fn new() -> Self {
        Self {
            base: VLCLibraryCollectionViewSupplementaryDetailViewBase::default(),
            audio_group_name_text_field: Some(TextFieldOutlet::default()),
            audio_group_albums_table_view: Some(TableViewOutlet::default()),
            table_clip_view: Some(ClipViewOutlet::default()),
            table_scroll_view: Some(ScrollViewOutlet::default()),
        }
    }

    /// Creates a view whose weak IBOutlets are initially unbound (`None`).
    pub fn detached() -> Self {
        Self {
            base: VLCLibraryCollectionViewSupplementaryDetailViewBase::default(),
            audio_group_name_text_field: None,
            audio_group_albums_table_view: None,
            table_clip_view: None,
            table_scroll_view: None,
        }
    }

    /// Returns the collection view reuse identifier.
    pub const fn identifier() -> &'static str {
        VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER
    }

    /// Returns the supplementary element kind.
    pub const fn supplementary_element_kind() -> CollectionViewSupplementaryElementKind {
        VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND
    }

    /// Assigns a new represented audio group and synchronizes outlet state when possible.
    pub fn set_represented_audio_group(
        &mut self,
        audio_group: AudioGroupRepresentation,
    ) -> VlcResult<()> {
        self.base.represented_item = Some(audio_group);
        self.update_representation()
    }

    /// Handles an audio group update notification if a represented item is present
    /// and shares the same `group_id`.
    pub fn handle_audio_group_updated(
        &mut self,
        updated_group: AudioGroupRepresentation,
    ) -> VlcResult<bool> {
        let Some(current) = self.base.represented_item.as_ref() else {
            return Ok(false);
        };
        if current.group_id != updated_group.group_id {
            return Ok(false);
        }

        let preserved_parent_type = current.parent_type;
        let mut replacement = updated_group;
        if replacement.parent_type == AudioGroupParentType::Unknown {
            replacement.parent_type = preserved_parent_type;
        }
        self.base.represented_item = Some(replacement);
        self.update_representation()?;
        Ok(true)
    }

    /// Releases all weak IBOutlet bindings (simulating weak reference zeroing).
    pub fn clear_outlets(&mut self) {
        self.audio_group_name_text_field = None;
        self.audio_group_albums_table_view = None;
        self.table_clip_view = None;
        self.table_scroll_view = None;
    }
}

impl SupplementaryDetailView for VLCLibraryCollectionViewAudioGroupSupplementaryDetailView {
    fn configure_play_and_enqueue(&mut self, play_enabled: bool, enqueue_enabled: bool) {
        self.base.play_button_enabled = play_enabled;
        self.base.enqueue_button_enabled = enqueue_enabled;
    }

    fn update_representation(&mut self) -> VlcResult<()> {
        let Some(audio_group) = self.base.represented_item.as_ref() else {
            return Err(VlcError::NoObj);
        };

        if let Some(text_field) = self.audio_group_name_text_field.as_mut() {
            text_field.string_value = audio_group.display_string.clone();
        }
        if let Some(table_view) = self.audio_group_albums_table_view.as_mut() {
            table_view.reload_with_row_count(audio_group.album_titles.len());
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifier_and_kind_constants_match_upstream() {
        assert_eq!(
            VLCLibraryCollectionViewAudioGroupSupplementaryDetailView::identifier(),
            "VLCLibraryCollectionViewAudioGroupSupplementaryDetailViewIdentifier"
        );
        assert_eq!(
            VLCLibraryCollectionViewAudioGroupSupplementaryDetailView::supplementary_element_kind(),
            "VLCLibraryCollectionViewAudioGroupSupplementaryDetailViewIdentifier"
        );
        assert_eq!(
            VLCLibraryCollectionViewAudioGroupSupplementaryDetailViewIdentifier,
            VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER
        );
        assert_eq!(
            VLCLibraryCollectionViewAudioGroupSupplementaryDetailViewKind,
            VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND
        );
    }

    #[test]
    fn update_representation_requires_item_and_populates_outlets() {
        let mut view = VLCLibraryCollectionViewAudioGroupSupplementaryDetailView::new();
        assert_eq!(view.update_representation(), Err(VlcError::NoObj));

        let group = AudioGroupRepresentation::new(
            42,
            "Miles Davis",
            AudioGroupParentType::Artist,
            vec!["Kind of Blue".to_string(), "Bitches Brew".to_string()],
        );
        view.set_represented_audio_group(group)
            .expect("represented group should update outlets");

        let text_field = view
            .audio_group_name_text_field
            .as_ref()
            .expect("text field outlet present");
        assert_eq!(text_field.string_value, "Miles Davis");

        let table_view = view
            .audio_group_albums_table_view
            .as_ref()
            .expect("table view outlet present");
        assert_eq!(table_view.row_count, 2);
        assert_eq!(table_view.reload_count, 1);
    }

    #[test]
    fn audio_group_update_notification_filters_and_preserves_parent_type() {
        let mut view = VLCLibraryCollectionViewAudioGroupSupplementaryDetailView::new();
        let initial = AudioGroupRepresentation::new(
            7,
            "Jazz",
            AudioGroupParentType::Genre,
            vec!["Album A".to_string()],
        );
        view.set_represented_audio_group(initial).unwrap();

        let unrelated = AudioGroupRepresentation::new(
            99,
            "Rock",
            AudioGroupParentType::Genre,
            vec!["Other".to_string()],
        );
        assert_eq!(view.handle_audio_group_updated(unrelated), Ok(false));

        let updated = AudioGroupRepresentation::new(
            7,
            "Jazz Classics",
            AudioGroupParentType::Unknown,
            vec!["Album A".to_string(), "Album B".to_string()],
        );
        assert_eq!(view.handle_audio_group_updated(updated), Ok(true));

        let current = view.base.represented_item.as_ref().unwrap();
        assert_eq!(current.parent_type, AudioGroupParentType::Genre);
        assert_eq!(current.display_string, "Jazz Classics");
        assert_eq!(
            view.audio_group_albums_table_view.as_ref().unwrap().row_count,
            2
        );
    }

    #[test]
    fn detached_outlets_and_button_configuration_behave_safely() {
        let mut view = VLCLibraryCollectionViewAudioGroupSupplementaryDetailView::detached();
        view.configure_play_and_enqueue(true, false);
        assert!(view.base.play_button_enabled);
        assert!(!view.base.enqueue_button_enabled);

        let group = AudioGroupRepresentation::new(
            1,
            "Ambient",
            AudioGroupParentType::Genre,
            vec!["Selected Ambient Works".to_string()],
        );
        assert!(view.set_represented_audio_group(group).is_ok());
        assert!(view.table_clip_view.is_none());
        assert!(view.table_scroll_view.is_none());
    }
}
