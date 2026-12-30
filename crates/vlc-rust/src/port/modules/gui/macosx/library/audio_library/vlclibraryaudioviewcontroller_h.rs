//! Pure-Rust port of `modules/gui/macosx/library/audio-library/VLCLibraryAudioViewController.h`.
//!
//! Upstream provenance:
//! - Source file: `videolan/vlc` `modules/gui/macosx/library/audio-library/VLCLibraryAudioViewController.h`
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <claudio.cambra@gmail.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Declares the macOS audio library view controller interface, its readonly view
//! and data-source property bindings, initialization from `VLCLibraryWindow`,
//! presentation/reload operations, and conformance to
//! `VLCLibraryItemPresentingCapable` and `VLCLibraryGroupHeaderDelegate`.

use std::fmt;

use crate::prelude::*;

/// Identifier for the placeholder audio view in the macOS library window.
pub const VLC_LIBRARY_PLACEHOLDER_AUDIO_VIEW_IDENTIFIER: &str =
    "VLCLibraryPlaceholderAudioViewIdentifier";

/// Audio sub-segments managed by `VLCLibraryAudioViewController`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcAudioLibrarySegment {
    Artists,
    Albums,
    Songs,
    Genres,
    #[default]
    Unknown,
}

/// View mode segment for presenting the audio library (list vs grid).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcLibraryViewModeSegment {
    #[default]
    List,
    Grid,
}

/// Kind of UI view outlet exposed by `VLCLibraryAudioViewController`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcAudioViewOutletKind {
    AudioLibraryView,
    AudioLibrarySplitView,
    AudioCollectionSelectionTableViewScrollView,
    AudioCollectionSelectionTableView,
    AudioGroupSelectionTableViewScrollView,
    AudioGroupSelectionTableView,
    AudioSongTableViewScrollView,
    AudioSongTableView,
    AudioCollectionViewScrollView,
    AudioLibraryCollectionView,
}

/// Weak/opaque UI view handle representing Cocoa `NSView` / `NSSplitView` /
/// `NSScrollView` / `NSTableView` / `VLCLibraryCollectionView` outlets.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcUiViewHandle {
    pub id: u64,
    pub kind: VlcAudioViewOutletKind,
    pub identifier: String,
    pub hidden: bool,
    pub selected_rows: Vec<usize>,
}

impl VlcUiViewHandle {
    pub fn new(id: u64, kind: VlcAudioViewOutletKind, identifier: impl Into<String>) -> Self {
        Self {
            id,
            kind,
            identifier: identifier.into(),
            hidden: false,
            selected_rows: Vec::new(),
        }
    }

    pub fn set_hidden(&mut self, hidden: bool) {
        self.hidden = hidden;
    }

    pub fn select_row(&mut self, row: usize) {
        self.selected_rows.clear();
        self.selected_rows.push(row);
    }
}

/// Media library item category for audio presentation routing
/// (`VLCMediaLibraryItemProtocol` concrete subclasses).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMediaLibraryAudioItemKind {
    Artist,
    Album,
    Genre,
    MediaItem,
}

impl VlcMediaLibraryAudioItemKind {
    /// Maps an audio library item kind to the corresponding audio segment.
    pub const fn to_audio_segment(self) -> VlcAudioLibrarySegment {
        match self {
            Self::Artist => VlcAudioLibrarySegment::Artists,
            Self::Album => VlcAudioLibrarySegment::Albums,
            Self::Genre => VlcAudioLibrarySegment::Genres,
            Self::MediaItem => VlcAudioLibrarySegment::Songs,
        }
    }
}

/// Pure-Rust representation of `id<VLCMediaLibraryItemProtocol>`.
pub trait VlcMediaLibraryItemProtocol {
    fn library_id(&self) -> i64;
    fn display_string(&self) -> &str;
    fn detail_string(&self) -> &str;
    fn duration(&self) -> VlcTick;
    fn item_kind(&self) -> VlcMediaLibraryAudioItemKind;
}

/// Concrete media library item descriptor implementing `VlcMediaLibraryItemProtocol`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryAudioItem {
    pub library_id: i64,
    pub title: String,
    pub detail: String,
    pub duration: VlcTick,
    pub kind: VlcMediaLibraryAudioItemKind,
    pub meta: VlcMeta,
}

impl VlcMediaLibraryAudioItem {
    pub fn new(
        library_id: i64,
        title: impl Into<String>,
        detail: impl Into<String>,
        kind: VlcMediaLibraryAudioItemKind,
    ) -> Self {
        Self {
            library_id,
            title: title.into(),
            detail: detail.into(),
            duration: VLC_TICK_INVALID,
            kind,
            meta: VlcMeta::new(),
        }
    }

    pub fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryAudioItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.title
    }

    fn detail_string(&self) -> &str {
        &self.detail
    }

    fn duration(&self) -> VlcTick {
        self.duration
    }

    fn item_kind(&self) -> VlcMediaLibraryAudioItemKind {
        self.kind
    }
}

/// Pure-Rust representation of `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryRepresentedItem {
    pub item: VlcMediaLibraryAudioItem,
    pub parent_type: VlcAudioLibrarySegment,
}

impl VlcLibraryRepresentedItem {
    pub fn new(item: VlcMediaLibraryAudioItem, parent_type: VlcAudioLibrarySegment) -> Self {
        Self { item, parent_type }
    }
}

/// Pure-Rust representation of `VLCLibraryHeaderView`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcLibraryHeaderView {
    pub represented_item: Option<VlcLibraryRepresentedItem>,
    pub title: String,
    pub detail: String,
}

impl VlcLibraryHeaderView {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `-[VLCLibraryHeaderView updateWithRepresentedItem:fallbackTitle:fallbackDetail:]`.
    pub fn update_with_represented_item(
        &mut self,
        represented_item: Option<VlcLibraryRepresentedItem>,
        fallback_title: &str,
        fallback_detail: &str,
    ) {
        if let Some(item) = represented_item {
            self.title = item.item.title.clone();
            self.detail = item.item.detail.clone();
            self.represented_item = Some(item);
        } else {
            self.represented_item = None;
            self.title = fallback_title.to_string();
            self.detail = fallback_detail.to_string();
        }
    }
}

/// Pure-Rust representation of `VLCLibraryAudioDataSource`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcLibraryAudioDataSource {
    pub audio_library_segment: VlcAudioLibrarySegment,
    pub items: Vec<VlcMediaLibraryAudioItem>,
    pub displayed_collection_updating: bool,
    pub reload_count: u64,
    pub connected: bool,
}

impl VlcLibraryAudioDataSource {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn connect(&mut self) {
        self.connected = true;
    }

    pub fn disconnect(&mut self) {
        self.connected = false;
    }

    pub fn reload_data(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
        self.displayed_collection_updating = false;
    }

    pub fn collection_to_display_count(&self) -> usize {
        self.items
            .iter()
            .filter(|item| item.kind.to_audio_segment() == self.audio_library_segment)
            .count()
    }

    pub fn row_for_library_item(&self, library_id: i64) -> Option<usize> {
        self.items
            .iter()
            .filter(|item| item.kind.to_audio_segment() == self.audio_library_segment)
            .position(|item| item.library_id == library_id)
    }
}

/// Pure-Rust representation of `VLCLibraryAudioGroupDataSource`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcLibraryAudioGroupDataSource {
    pub registered_table_view_ids: Vec<u64>,
    pub reload_count: u64,
    pub connected: bool,
}

impl VlcLibraryAudioGroupDataSource {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn connect(&mut self) {
        self.connected = true;
    }

    pub fn disconnect(&mut self) {
        self.connected = false;
    }

    pub fn reload_data(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
    }

    pub fn contains_table_view(&self, table_view_id: u64) -> bool {
        self.registered_table_view_ids.contains(&table_view_id)
    }
}

/// Pure-Rust representation of `VLCLibraryWindow` context passed to
/// `-[VLCLibraryAudioViewController initWithLibraryWindow:]`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryWindow {
    pub window_id: u64,
    pub active_audio_segment: VlcAudioLibrarySegment,
    pub view_mode: VlcLibraryViewModeSegment,
    pub filter_string: String,
    pub loading_overlay_visible: bool,
    pub placeholder_visible: bool,
    pub no_results_visible: bool,
    pub presented_view_count: u64,
}

impl Default for VlcLibraryWindow {
    fn default() -> Self {
        Self {
            window_id: 1,
            active_audio_segment: VlcAudioLibrarySegment::Artists,
            view_mode: VlcLibraryViewModeSegment::List,
            filter_string: String::new(),
            loading_overlay_visible: false,
            placeholder_visible: false,
            no_results_visible: false,
            presented_view_count: 0,
        }
    }
}

impl VlcLibraryWindow {
    pub fn new(window_id: u64) -> Self {
        Self {
            window_id,
            ..Self::default()
        }
    }
}

/// Pure-Rust trait mirroring `@protocol VLCLibraryItemPresentingCapable`.
pub trait VlcLibraryItemPresentingCapable {
    fn present_library_item(
        &mut self,
        library_item: &dyn VlcMediaLibraryItemProtocol,
    ) -> VlcResult<()>;
}

/// Pure-Rust trait mirroring `@protocol VLCLibraryGroupHeaderDelegate`.
pub trait VlcLibraryGroupHeaderDelegate {
    fn update_header_for_table_view(
        &mut self,
        table_view: &VlcUiViewHandle,
        represented_item: Option<VlcLibraryRepresentedItem>,
        fallback_title: &str,
        fallback_detail: &str,
    );
}

/// Pure-Rust port of `@interface VLCLibraryAudioViewController : VLCLibraryAbstractMediaLibrarySegmentViewController`.
///
/// Manages audio-library view outlets, split/table/collection presentation modes,
/// audio data sources, and header delegation for `VLCLibraryWindow`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryAudioViewController {
    library_window: VlcLibraryWindow,
    connected: bool,
    awaiting_presenting_library_item_id: Option<i64>,

    audio_library_view: VlcUiViewHandle,
    audio_library_split_view: VlcUiViewHandle,
    audio_collection_selection_table_view_scroll_view: VlcUiViewHandle,
    audio_collection_selection_table_view: VlcUiViewHandle,
    audio_collection_header_view: VlcLibraryHeaderView,
    audio_group_selection_table_view_scroll_view: VlcUiViewHandle,
    audio_group_selection_table_view: VlcUiViewHandle,
    audio_song_table_view_scroll_view: VlcUiViewHandle,
    audio_song_table_view: VlcUiViewHandle,
    audio_collection_view_scroll_view: VlcUiViewHandle,
    audio_library_collection_view: VlcUiViewHandle,

    audio_data_source: VlcLibraryAudioDataSource,
    audio_group_data_source: VlcLibraryAudioGroupDataSource,
}

impl fmt::Display for VlcLibraryAudioViewController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VLCLibraryAudioViewController(window={}, segment={:?}, connected={})",
            self.library_window.window_id,
            self.audio_data_source.audio_library_segment,
            self.connected
        )
    }
}

impl VlcLibraryAudioViewController {
    /// Mirrors `-[VLCLibraryAudioViewController initWithLibraryWindow:]`.
    pub fn init_with_library_window(library_window: VlcLibraryWindow) -> Self {
        let active_segment = library_window.active_audio_segment;
        let mut audio_data_source = VlcLibraryAudioDataSource::new();
        audio_data_source.audio_library_segment = active_segment;

        let audio_group_selection_table_view = VlcUiViewHandle::new(
            7,
            VlcAudioViewOutletKind::AudioGroupSelectionTableView,
            "VLCAudioGroupSelectionTableView",
        );

        let mut audio_group_data_source = VlcLibraryAudioGroupDataSource::new();
        audio_group_data_source
            .registered_table_view_ids
            .push(audio_group_selection_table_view.id);

        Self {
            library_window,
            connected: false,
            awaiting_presenting_library_item_id: None,
            audio_library_view: VlcUiViewHandle::new(
                1,
                VlcAudioViewOutletKind::AudioLibraryView,
                "VLCAudioLibraryView",
            ),
            audio_library_split_view: VlcUiViewHandle::new(
                2,
                VlcAudioViewOutletKind::AudioLibrarySplitView,
                "VLCAudioLibrarySplitView",
            ),
            audio_collection_selection_table_view_scroll_view: VlcUiViewHandle::new(
                3,
                VlcAudioViewOutletKind::AudioCollectionSelectionTableViewScrollView,
                "VLCAudioCollectionSelectionTableViewScrollView",
            ),
            audio_collection_selection_table_view: VlcUiViewHandle::new(
                4,
                VlcAudioViewOutletKind::AudioCollectionSelectionTableView,
                "VLCAudioCollectionSelectionTableView",
            ),
            audio_collection_header_view: VlcLibraryHeaderView::new(),
            audio_group_selection_table_view_scroll_view: VlcUiViewHandle::new(
                6,
                VlcAudioViewOutletKind::AudioGroupSelectionTableViewScrollView,
                "VLCAudioGroupSelectionTableViewScrollView",
            ),
            audio_group_selection_table_view,
            audio_song_table_view_scroll_view: VlcUiViewHandle::new(
                8,
                VlcAudioViewOutletKind::AudioSongTableViewScrollView,
                "VLCAudioSongTableViewScrollView",
            ),
            audio_song_table_view: VlcUiViewHandle::new(
                9,
                VlcAudioViewOutletKind::AudioSongTableView,
                "VLCAudioSongTableView",
            ),
            audio_collection_view_scroll_view: VlcUiViewHandle::new(
                10,
                VlcAudioViewOutletKind::AudioCollectionViewScrollView,
                "VLCAudioCollectionViewScrollView",
            ),
            audio_library_collection_view: VlcUiViewHandle::new(
                11,
                VlcAudioViewOutletKind::AudioLibraryCollectionView,
                "VLCAudioLibraryCollectionView",
            ),
            audio_data_source,
            audio_group_data_source,
        }
    }

    // ---- Inherited VLCLibraryAbstractMediaLibrarySegmentViewController API ----

    /// Returns whether the view controller is connected to library model notifications.
    pub fn connected(&self) -> bool {
        self.connected
    }

    /// Connects the controller and its audio data sources to library model updates.
    pub fn connect(&mut self) {
        self.connected = true;
        self.audio_data_source.connect();
        self.audio_group_data_source.connect();
    }

    /// Disconnects the controller and its audio data sources from library model updates.
    pub fn disconnect(&mut self) {
        self.connected = false;
        self.audio_data_source.disconnect();
        self.audio_group_data_source.disconnect();
    }

    // ---- Readonly property accessors from VLCLibraryAudioViewController.h ----

    pub fn audio_library_view(&self) -> &VlcUiViewHandle {
        &self.audio_library_view
    }

    pub fn audio_library_split_view(&self) -> &VlcUiViewHandle {
        &self.audio_library_split_view
    }

    pub fn audio_collection_selection_table_view_scroll_view(&self) -> &VlcUiViewHandle {
        &self.audio_collection_selection_table_view_scroll_view
    }

    pub fn audio_collection_selection_table_view(&self) -> &VlcUiViewHandle {
        &self.audio_collection_selection_table_view
    }

    pub fn audio_collection_header_view(&self) -> &VlcLibraryHeaderView {
        &self.audio_collection_header_view
    }

    pub fn audio_group_selection_table_view_scroll_view(&self) -> &VlcUiViewHandle {
        &self.audio_group_selection_table_view_scroll_view
    }

    pub fn audio_group_selection_table_view(&self) -> &VlcUiViewHandle {
        &self.audio_group_selection_table_view
    }

    pub fn audio_song_table_view_scroll_view(&self) -> &VlcUiViewHandle {
        &self.audio_song_table_view_scroll_view
    }

    pub fn audio_song_table_view(&self) -> &VlcUiViewHandle {
        &self.audio_song_table_view
    }

    pub fn audio_collection_view_scroll_view(&self) -> &VlcUiViewHandle {
        &self.audio_collection_view_scroll_view
    }

    pub fn audio_library_collection_view(&self) -> &VlcUiViewHandle {
        &self.audio_library_collection_view
    }

    pub fn audio_data_source(&self) -> &VlcLibraryAudioDataSource {
        &self.audio_data_source
    }

    pub fn audio_data_source_mut(&mut self) -> &mut VlcLibraryAudioDataSource {
        &mut self.audio_data_source
    }

    pub fn audio_group_data_source(&self) -> &VlcLibraryAudioGroupDataSource {
        &self.audio_group_data_source
    }

    pub fn audio_group_data_source_mut(&mut self) -> &mut VlcLibraryAudioGroupDataSource {
        &mut self.audio_group_data_source
    }

    pub fn library_window(&self) -> &VlcLibraryWindow {
        &self.library_window
    }

    pub fn library_window_mut(&mut self) -> &mut VlcLibraryWindow {
        &mut self.library_window
    }

    pub fn awaiting_presenting_library_item_id(&self) -> Option<i64> {
        self.awaiting_presenting_library_item_id
    }

    // ---- Methods declared in VLCLibraryAudioViewController.h ----

    /// Mirrors `-[VLCLibraryAudioViewController presentAudioView]`.
    pub fn present_audio_view(&mut self) {
        self.audio_data_source.audio_library_segment = self.library_window.active_audio_segment;
        let has_results = self.audio_data_source.collection_to_display_count() > 0;

        if has_results {
            self.library_window.placeholder_visible = false;
            self.library_window.no_results_visible = false;
            self.library_window.presented_view_count =
                self.library_window.presented_view_count.saturating_add(1);
            self.hide_all_views();

            match self.library_window.view_mode {
                VlcLibraryViewModeSegment::List => self.present_audio_table_view(),
                VlcLibraryViewModeSegment::Grid => self.present_audio_grid_mode_view(),
            }
        } else if !self.library_window.filter_string.is_empty() {
            self.hide_all_views();
            self.library_window.placeholder_visible = false;
            self.library_window.no_results_visible = true;
        } else {
            self.hide_all_views();
            self.library_window.no_results_visible = false;
            self.library_window.placeholder_visible = true;
        }
    }

    /// Mirrors `-[VLCLibraryAudioViewController reloadData]`.
    pub fn reload_data(&mut self) {
        self.audio_data_source.reload_data();
        self.audio_group_data_source.reload_data();
    }

    fn hide_all_views(&mut self) {
        self.audio_library_split_view.set_hidden(true);
        self.audio_collection_selection_table_view_scroll_view
            .set_hidden(true);
        self.audio_group_selection_table_view_scroll_view
            .set_hidden(true);
        self.audio_song_table_view_scroll_view.set_hidden(true);
        self.audio_collection_view_scroll_view.set_hidden(true);
    }

    fn present_audio_table_view(&mut self) {
        match self.audio_data_source.audio_library_segment {
            VlcAudioLibrarySegment::Songs => {
                self.audio_song_table_view_scroll_view.set_hidden(false);
            }
            VlcAudioLibrarySegment::Artists
            | VlcAudioLibrarySegment::Albums
            | VlcAudioLibrarySegment::Genres => {
                self.audio_library_split_view.set_hidden(false);
                self.audio_collection_selection_table_view_scroll_view
                    .set_hidden(false);
                self.audio_group_selection_table_view_scroll_view
                    .set_hidden(false);
            }
            VlcAudioLibrarySegment::Unknown => {}
        }
    }

    fn present_audio_grid_mode_view(&mut self) {
        self.audio_collection_view_scroll_view.set_hidden(false);
    }
}

impl VlcLibraryItemPresentingCapable for VlcLibraryAudioViewController {
    fn present_library_item(
        &mut self,
        library_item: &dyn VlcMediaLibraryItemProtocol,
    ) -> VlcResult<()> {
        let target_segment = library_item.item_kind().to_audio_segment();
        if target_segment == VlcAudioLibrarySegment::Unknown {
            return Err(VlcError::InvalidArg(
                "cannot present unknown audio library segment".to_string(),
            ));
        }

        let item_id = library_item.library_id();
        self.awaiting_presenting_library_item_id = Some(item_id);
        self.library_window.active_audio_segment = target_segment;
        self.audio_data_source.audio_library_segment = target_segment;

        if self.library_window.view_mode == VlcLibraryViewModeSegment::List {
            if let Some(row) = self.audio_data_source.row_for_library_item(item_id) {
                match library_item.item_kind() {
                    VlcMediaLibraryAudioItemKind::MediaItem => {
                        self.audio_song_table_view.select_row(row);
                    }
                    VlcMediaLibraryAudioItemKind::Artist
                    | VlcMediaLibraryAudioItemKind::Album
                    | VlcMediaLibraryAudioItemKind::Genre => {
                        self.audio_collection_selection_table_view.select_row(row);
                    }
                }
                self.awaiting_presenting_library_item_id = None;
            }
        } else if let Some(row) = self.audio_data_source.row_for_library_item(item_id) {
            self.audio_library_collection_view.select_row(row);
            self.awaiting_presenting_library_item_id = None;
        }

        self.present_audio_view();
        Ok(())
    }
}

impl VlcLibraryGroupHeaderDelegate for VlcLibraryAudioViewController {
    fn update_header_for_table_view(
        &mut self,
        table_view: &VlcUiViewHandle,
        represented_item: Option<VlcLibraryRepresentedItem>,
        fallback_title: &str,
        fallback_detail: &str,
    ) {
        let is_managed_table = table_view.id == self.audio_collection_selection_table_view.id
            || table_view.id == self.audio_group_selection_table_view.id
            || self
                .audio_group_data_source
                .contains_table_view(table_view.id);

        if !is_managed_table {
            return;
        }

        self.audio_collection_header_view
            .update_with_represented_item(represented_item, fallback_title, fallback_detail);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_and_connect_lifecycle() {
        let window = VlcLibraryWindow::new(42);
        let mut controller = VlcLibraryAudioViewController::init_with_library_window(window);

        assert_eq!(controller.library_window().window_id, 42);
        assert!(!controller.connected());
        assert!(!controller.audio_data_source().connected);
        assert!(!controller.audio_group_data_source().connected);

        controller.connect();
        assert!(controller.connected());
        assert!(controller.audio_data_source().connected);
        assert!(controller.audio_group_data_source().connected);

        controller.reload_data();
        assert_eq!(controller.audio_data_source().reload_count, 1);
        assert_eq!(controller.audio_group_data_source().reload_count, 1);

        controller.disconnect();
        assert!(!controller.connected());
    }

    #[test]
    fn present_audio_view_handles_placeholder_no_results_and_list_grid_modes() {
        let mut controller =
            VlcLibraryAudioViewController::init_with_library_window(VlcLibraryWindow::default());

        // Empty library without filter -> placeholder visible.
        controller.present_audio_view();
        assert!(controller.library_window().placeholder_visible);
        assert!(!controller.library_window().no_results_visible);

        // Empty results with filter -> no results visible.
        controller.library_window_mut().filter_string = "bach".to_string();
        controller.present_audio_view();
        assert!(!controller.library_window().placeholder_visible);
        assert!(controller.library_window().no_results_visible);

        // Populated songs in list mode -> song table visible.
        controller.library_window_mut().filter_string.clear();
        controller.library_window_mut().active_audio_segment = VlcAudioLibrarySegment::Songs;
        controller.audio_data_source_mut().items.push(
            VlcMediaLibraryAudioItem::new(
                101,
                "Goldberg Variations",
                "Glenn Gould",
                VlcMediaLibraryAudioItemKind::MediaItem,
            )
            .with_duration(vlc_tick_from_sec(240)),
        );
        controller.present_audio_view();
        assert!(!controller.audio_song_table_view_scroll_view().hidden);
        assert!(controller.audio_collection_view_scroll_view().hidden);

        // Grid mode -> collection scroll view visible.
        controller.library_window_mut().view_mode = VlcLibraryViewModeSegment::Grid;
        controller.present_audio_view();
        assert!(controller.audio_song_table_view_scroll_view().hidden);
        assert!(!controller.audio_collection_view_scroll_view().hidden);
    }

    #[test]
    fn present_library_item_selects_matching_segment_and_row() {
        let mut controller =
            VlcLibraryAudioViewController::init_with_library_window(VlcLibraryWindow::default());
        let album = VlcMediaLibraryAudioItem::new(
            77,
            "Kind of Blue",
            "Miles Davis",
            VlcMediaLibraryAudioItemKind::Album,
        );
        controller.audio_data_source_mut().items.push(album.clone());

        controller
            .present_library_item(&album)
            .expect("album should be presentable");

        assert_eq!(
            controller.library_window().active_audio_segment,
            VlcAudioLibrarySegment::Albums
        );
        assert_eq!(
            controller.audio_collection_selection_table_view().selected_rows,
            vec![0]
        );
        assert_eq!(controller.awaiting_presenting_library_item_id(), None);
    }

    #[test]
    fn group_header_delegate_updates_only_managed_table_views() {
        let mut controller =
            VlcLibraryAudioViewController::init_with_library_window(VlcLibraryWindow::default());

        let unmanaged = VlcUiViewHandle::new(
            999,
            VlcAudioViewOutletKind::AudioSongTableView,
            "UnmanagedTable",
        );
        controller.update_header_for_table_view(&unmanaged, None, "Ignored", "Ignored");
        assert_eq!(controller.audio_collection_header_view().title, "");

        let managed = controller.audio_collection_selection_table_view().clone();
        controller.update_header_for_table_view(
            &managed,
            None,
            "All Artists",
            "0 artists",
        );
        assert_eq!(controller.audio_collection_header_view().title, "All Artists");
        assert_eq!(controller.audio_collection_header_view().detail, "0 artists");

        let artist = VlcMediaLibraryAudioItem::new(
            12,
            "Johann Sebastian Bach",
            "42 albums",
            VlcMediaLibraryAudioItemKind::Artist,
        );
        let represented = VlcLibraryRepresentedItem::new(artist, VlcAudioLibrarySegment::Artists);
        controller.update_header_for_table_view(
            &managed,
            Some(represented),
            "Fallback",
            "Fallback",
        );
        assert_eq!(
            controller.audio_collection_header_view().title,
            "Johann Sebastian Bach"
        );
        assert_eq!(
            controller.audio_collection_header_view().detail,
            "42 albums"
        );
    }
}
