//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/tests/VLCLibraryHistoryItemViewTest.m`.
//!
//! Original provenance:
//! - Upstream file: `modules/gui/macosx/tests/VLCLibraryHistoryItemViewTest.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! Ports the native macOS History row and card integration test harness,
//! `VLCLibraryMarkUnplayedButton` media-type configuration, `VLCLibraryTableCellView`
//! reuse and mark-as-unplayed state machine, and deterministic fixture lifecycle
//! into self-contained safe Rust.

#![allow(dead_code)]

use std::collections::HashMap;

use crate::prelude::*;

/// Nib resource name instantiated by `VLCLibraryHistoryItemViewTest`.
pub const NIB_NAME_VIDEO_TABLE_CELL_VIEW: &str = "VLCLibraryVideoTableCellView";

/// Localized action titles / tooltips used by `VLCLibraryMarkUnplayedButton`.
pub const TOOLTIP_MARK_AS_UNHEARD: &str = "Mark as Unheard";
pub const TOOLTIP_MARK_AS_UNSEEN: &str = "Mark as Unseen";
pub const TOOLTIP_MARK_AS_UNPLAYED: &str = "Mark as Unplayed";

/// Default factory audio media ID provisioned by integration fixtures.
pub const FACTORY_AUDIO_MEDIA_ID: i64 = 101;
/// Default factory video media ID provisioned by integration fixtures.
pub const FACTORY_VIDEO_MEDIA_ID: i64 = 102;
/// Deterministic baseline POSIX timestamp assigned when marking media as played.
pub const DEFAULT_PLAYED_TIMESTAMP: i64 = 1_767_000_000;

/// Media type mirror for `vlc_ml_media_type_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
    SubType,
}

/// Parent group type mirror for `VLCMediaLibraryParentGroupType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VLCMediaLibraryParentGroupType {
    Invalid,
    #[default]
    Unknown,
    RecentVideos,
    VideoLibrary,
    AudioLibrary,
}

/// Representation of `VLCMediaLibraryMediaItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VLCMediaLibraryMediaItem {
    pub library_id: i64,
    pub media_type: VlcMlMediaType,
    pub last_played_date: i64,
    pub play_count: u32,
    pub display_string: String,
    pub duration_ticks: VlcTick,
}

impl VLCMediaLibraryMediaItem {
    pub fn new(library_id: i64, media_type: VlcMlMediaType, title: impl Into<String>) -> Self {
        Self {
            library_id,
            media_type,
            last_played_date: 0,
            play_count: 0,
            display_string: title.into(),
            duration_ticks: vlc_tick_from_sec(180),
        }
    }
}

/// Representation of `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VLCLibraryRepresentedItem {
    pub item: VLCMediaLibraryMediaItem,
    pub parent_type: VLCMediaLibraryParentGroupType,
}

impl VLCLibraryRepresentedItem {
    pub fn new(
        item: VLCMediaLibraryMediaItem,
        parent_type: VLCMediaLibraryParentGroupType,
    ) -> Self {
        Self { item, parent_type }
    }
}

/// Representation of `VLCLibraryMarkUnplayedButton`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VLCLibraryMarkUnplayedButton {
    pub hidden: bool,
    pub bordered: bool,
    pub shows_border_only_while_mouse_inside: bool,
    pub tool_tip: Option<String>,
    pub accessibility_label: Option<String>,
    pub symbol_name: Option<String>,
    pub has_image: bool,
}

impl Default for VLCLibraryMarkUnplayedButton {
    fn default() -> Self {
        Self {
            hidden: true,
            bordered: false,
            shows_border_only_while_mouse_inside: false,
            tool_tip: None,
            accessibility_label: None,
            symbol_name: None,
            has_image: false,
        }
    }
}

impl VLCLibraryMarkUnplayedButton {
    /// Mirrors `-[VLCLibraryMarkUnplayedButton configureForMediaType:]`.
    pub fn configure_for_media_type(&mut self, media_type: VlcMlMediaType) {
        let (action_title, symbol_name) = match media_type {
            VlcMlMediaType::Audio => (TOOLTIP_MARK_AS_UNHEARD, "speaker.slash"),
            VlcMlMediaType::Video => (TOOLTIP_MARK_AS_UNSEEN, "eye.slash"),
            VlcMlMediaType::Unknown | VlcMlMediaType::SubType => {
                (TOOLTIP_MARK_AS_UNPLAYED, "arrow.counterclockwise")
            }
        };

        self.has_image = true;
        self.bordered = true;
        self.shows_border_only_while_mouse_inside = true;
        self.symbol_name = Some(symbol_name.to_string());
        self.tool_tip = Some(action_title.to_string());
        self.accessibility_label = Some(action_title.to_string());
    }

    /// Clears image and label state on cell reuse.
    pub fn reset_for_reuse(&mut self) {
        self.has_image = false;
        self.tool_tip = None;
        self.accessibility_label = None;
        self.symbol_name = None;
    }
}

/// Pure-Rust model of `VLCLibraryDataTypesIntegration` media library state.
#[derive(Debug, Clone)]
pub struct VLCMediaLibraryMock {
    started: bool,
    fixtures_prepared: bool,
    media_items: HashMap<i64, VLCMediaLibraryMediaItem>,
    next_played_timestamp: i64,
    thumbnail_override: Option<(u32, u32)>,
}

impl Default for VLCMediaLibraryMock {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCMediaLibraryMock {
    pub fn new() -> Self {
        Self {
            started: false,
            fixtures_prepared: false,
            media_items: HashMap::new(),
            next_played_timestamp: DEFAULT_PLAYED_TIMESTAMP,
            thumbnail_override: None,
        }
    }

    /// Mirrors `VLCLibraryDataTypesIntegrationStart()`.
    pub fn start(&mut self) -> bool {
        self.started = true;
        self.started
    }

    /// Mirrors `VLCLibraryDataTypesIntegrationPrepareFactoryFixtures()`.
    pub fn prepare_factory_fixtures(&mut self) -> bool {
        if !self.started {
            return false;
        }
        self.media_items.insert(
            FACTORY_AUDIO_MEDIA_ID,
            VLCMediaLibraryMediaItem::new(
                FACTORY_AUDIO_MEDIA_ID,
                VlcMlMediaType::Audio,
                "Factory Audio Fixture",
            ),
        );
        self.media_items.insert(
            FACTORY_VIDEO_MEDIA_ID,
            VLCMediaLibraryMediaItem::new(
                FACTORY_VIDEO_MEDIA_ID,
                VlcMlMediaType::Video,
                "Factory Video Fixture",
            ),
        );
        self.fixtures_prepared = true;
        true
    }

    /// Mirrors `VLCLibraryDataTypesIntegrationStop()`.
    pub fn stop(&mut self) {
        self.media_items.clear();
        self.fixtures_prepared = false;
        self.started = false;
        self.thumbnail_override = None;
    }

    pub fn is_started(&self) -> bool {
        self.started
    }

    pub fn fixtures_prepared(&self) -> bool {
        self.fixtures_prepared
    }

    /// Mirrors `VLCLibraryDataTypesIntegrationFactoryAudioMediaID()`.
    pub fn factory_audio_media_id(&self) -> i64 {
        FACTORY_AUDIO_MEDIA_ID
    }

    /// Mirrors `vlc_ml_media_set_played(library, mediaID, played)`.
    pub fn set_media_played(&mut self, media_id: i64, played: bool) -> VlcResult<()> {
        if !self.started {
            return Err(VlcError::NoObj);
        }
        let item = self
            .media_items
            .get_mut(&media_id)
            .ok_or_else(|| VlcError::NotFound(format!("media id {media_id}")))?;
        if played {
            self.next_played_timestamp += 1;
            item.last_played_date = self.next_played_timestamp;
            item.play_count = item.play_count.saturating_add(1);
        } else {
            item.last_played_date = 0;
            item.play_count = 0;
        }
        Ok(())
    }

    /// Mirrors `+[VLCMediaLibraryMediaItem mediaItemForLibraryID:]`.
    pub fn media_item_for_library_id(&self, media_id: i64) -> Option<&VLCMediaLibraryMediaItem> {
        self.media_items.get(&media_id)
    }

    /// Installs a synchronous thumbnail override matching `[self replaceClassMethod:@selector(thumbnailForLibraryItem:withCompletion:)...]`.
    pub fn set_thumbnail_override(&mut self, width: u32, height: u32) {
        self.thumbnail_override = Some((width, height));
    }

    pub fn thumbnail_for_library_item(&self, _media_id: i64) -> Option<(u32, u32)> {
        self.thumbnail_override
    }
}

/// Representation of `VLCLibraryTableCellView` with `markUnplayedButton` and reuse lifecycle.
#[derive(Debug, Clone)]
pub struct VLCLibraryTableCellView {
    pub mark_unplayed_button: Option<VLCLibraryMarkUnplayedButton>,
    pub represented_item: Option<VLCLibraryRepresentedItem>,
    pub shows_mark_unplayed_button: bool,
    pub audio_artwork_layout: bool,
    pub represented_image_size: Option<(u32, u32)>,
    pub primary_title: Option<String>,
    pub play_instantly_hidden: bool,
}

impl VLCLibraryTableCellView {
    /// Mirrors instantiating `VLCLibraryVideoTableCellView` from its nib and running `awakeFromNib`.
    pub fn instantiate_from_nib(nib_name: &str) -> VlcResult<Self> {
        if nib_name != NIB_NAME_VIDEO_TABLE_CELL_VIEW {
            return Err(VlcError::NotFound(format!("nib {nib_name}")));
        }
        let mut cell = Self {
            mark_unplayed_button: Some(VLCLibraryMarkUnplayedButton::default()),
            represented_item: None,
            shows_mark_unplayed_button: false,
            audio_artwork_layout: false,
            represented_image_size: None,
            primary_title: None,
            play_instantly_hidden: true,
        };
        cell.prepare_for_reuse();
        Ok(cell)
    }

    /// Mirrors `-[VLCLibraryTableCellView prepareForReuse]`.
    pub fn prepare_for_reuse(&mut self) {
        self.represented_item = None;
        self.shows_mark_unplayed_button = false;
        if let Some(button) = self.mark_unplayed_button.as_mut() {
            button.hidden = true;
            button.reset_for_reuse();
        }
        self.represented_image_size = None;
        self.audio_artwork_layout = false;
        self.primary_title = None;
        self.play_instantly_hidden = true;
    }

    /// Mirrors `-[VLCLibraryTableCellView setRepresentedItem:]`.
    pub fn set_represented_item(
        &mut self,
        represented_item: VLCLibraryRepresentedItem,
        library: &VLCMediaLibraryMock,
    ) {
        let media_id = represented_item.item.library_id;
        self.audio_artwork_layout = represented_item.item.media_type == VlcMlMediaType::Audio;
        self.primary_title = Some(represented_item.item.display_string.clone());
        self.represented_image_size = library.thumbnail_for_library_item(media_id);
        self.represented_item = Some(represented_item);
        self.update_mark_unplayed_button(library);
    }

    /// Mirrors `-[VLCLibraryTableCellView setShowsMarkUnplayedButton:]`.
    pub fn set_shows_mark_unplayed_button(
        &mut self,
        shows: bool,
        library: &VLCMediaLibraryMock,
    ) -> VlcResult<()> {
        if shows && self.mark_unplayed_button.is_none() {
            return Err(VlcError::InvalidArg(
                "Mark as Unplayed button must be connected when enabled".to_string(),
            ));
        }
        self.shows_mark_unplayed_button = shows;
        self.update_mark_unplayed_button(library);
        Ok(())
    }

    /// Mirrors `-[VLCLibraryTableCellView updateMarkUnplayedButton]`.
    pub fn update_mark_unplayed_button(&mut self, library: &VLCMediaLibraryMock) {
        let Some(button) = self.mark_unplayed_button.as_mut() else {
            return;
        };
        button.hidden = true;

        if !self.shows_mark_unplayed_button {
            return;
        }
        let Some(represented) = self.represented_item.as_ref() else {
            return;
        };
        let Some(current_item) = library.media_item_for_library_id(represented.item.library_id) else {
            return;
        };
        if current_item.last_played_date <= 0 {
            return;
        }

        button.configure_for_media_type(current_item.media_type);
        button.hidden = false;
    }

    /// Mirrors `[cell.markUnplayedButton performClick:nil]` -> `-[VLCLibraryTableCellView markAsUnplayed:]`.
    pub fn perform_mark_unplayed_click(&mut self, library: &mut VLCMediaLibraryMock) -> VlcResult<()> {
        let button_hidden = self
            .mark_unplayed_button
            .as_ref()
            .map(|b| b.hidden)
            .unwrap_or(true);
        if !self.shows_mark_unplayed_button || button_hidden {
            return Ok(());
        }

        let Some(represented) = self.represented_item.as_mut() else {
            return Ok(());
        };
        library.set_media_played(represented.item.library_id, false)?;
        represented.item.last_played_date = 0;
        represented.item.play_count = 0;
        if let Some(button) = self.mark_unplayed_button.as_mut() {
            button.hidden = true;
        }
        Ok(())
    }
}

/// Pure-Rust port of the `VLCLibraryHistoryItemViewTest` XCTestCase class.
#[derive(Debug, Default)]
pub struct VLCLibraryHistoryItemViewTest {
    pub library: VLCMediaLibraryMock,
}

impl VLCLibraryHistoryItemViewTest {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `-[VLCLibraryHistoryItemViewTest setUp]`.
    pub fn set_up(&mut self) -> VlcResult<()> {
        self.library.set_thumbnail_override(1, 1);
        let ready = self.library.start() && self.library.prepare_factory_fixtures();
        if !ready {
            return Err(VlcError::Generic(
                "failed to start medialibrary integration fixtures".to_string(),
            ));
        }
        Ok(())
    }

    /// Mirrors `-[VLCLibraryHistoryItemViewTest tearDown]`.
    pub fn tear_down(&mut self) {
        self.library.stop();
    }

    /// Mirrors `-[VLCLibraryHistoryItemViewTest testMarkUnheardButtonActsOnMediaAndResetsOnReuse]`.
    pub fn test_mark_unheard_button_acts_on_media_and_resets_on_reuse(&mut self) -> VlcResult<()> {
        let media_id = self.library.factory_audio_media_id();
        self.library.set_media_played(media_id, true)?;
        let audio = self
            .library
            .media_item_for_library_id(media_id)
            .cloned()
            .ok_or_else(|| VlcError::NotFound(format!("audio media {media_id}")))?;
        if audio.last_played_date <= 0 {
            return Err(VlcError::Generic(
                "expected lastPlayedDate > 0 after marking played".to_string(),
            ));
        }

        let item = VLCLibraryRepresentedItem::new(audio, VLCMediaLibraryParentGroupType::Unknown);
        let mut cell = VLCLibraryTableCellView::instantiate_from_nib(NIB_NAME_VIDEO_TABLE_CELL_VIEW)?;
        let button = cell
            .mark_unplayed_button
            .as_ref()
            .ok_or_else(|| VlcError::NoObj)?;
        if !button.hidden {
            return Err(VlcError::Generic("button should initially be hidden".to_string()));
        }

        cell.set_represented_item(item.clone(), &self.library);
        cell.set_shows_mark_unplayed_button(true, &self.library)?;
        let button = cell
            .mark_unplayed_button
            .as_ref()
            .ok_or_else(|| VlcError::NoObj)?;
        if button.hidden {
            return Err(VlcError::Generic(
                "button should be visible for played item".to_string(),
            ));
        }
        if button.tool_tip.as_deref() != Some(TOOLTIP_MARK_AS_UNHEARD) {
            return Err(VlcError::Generic(format!(
                "unexpected tooltip: {:?}",
                button.tool_tip
            )));
        }

        cell.prepare_for_reuse();
        cell.set_represented_item(item, &self.library);
        let button = cell
            .mark_unplayed_button
            .as_ref()
            .ok_or_else(|| VlcError::NoObj)?;
        if !button.hidden {
            return Err(VlcError::Generic(
                "button should be hidden after prepareForReuse".to_string(),
            ));
        }

        cell.set_shows_mark_unplayed_button(true, &self.library)?;
        cell.perform_mark_unplayed_click(&mut self.library)?;
        let updated_audio = self
            .library
            .media_item_for_library_id(media_id)
            .ok_or_else(|| VlcError::NotFound(format!("audio media {media_id}")))?;
        if updated_audio.last_played_date != 0 {
            return Err(VlcError::Generic(
                "expected lastPlayedDate == 0 after markAsUnplayed".to_string(),
            ));
        }
        let button = cell
            .mark_unplayed_button
            .as_ref()
            .ok_or_else(|| VlcError::NoObj)?;
        if !button.hidden {
            return Err(VlcError::Generic(
                "button should be hidden after performClick".to_string(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mark_unheard_button_acts_on_media_and_resets_on_reuse() {
        let mut suite = VLCLibraryHistoryItemViewTest::new();
        suite.set_up().expect("set_up should succeed");
        assert_eq!(
            suite.library.thumbnail_for_library_item(FACTORY_AUDIO_MEDIA_ID),
            Some((1, 1))
        );
        suite
            .test_mark_unheard_button_acts_on_media_and_resets_on_reuse()
            .expect("history item view reuse and unplayed test should pass");
        suite.tear_down();
        assert!(!suite.library.is_started());
        assert!(!suite.library.fixtures_prepared());
    }

    #[test]
    fn test_mark_unplayed_button_configures_tooltips_per_media_type() {
        let mut btn = VLCLibraryMarkUnplayedButton::default();
        btn.configure_for_media_type(VlcMlMediaType::Audio);
        assert_eq!(btn.tool_tip.as_deref(), Some(TOOLTIP_MARK_AS_UNHEARD));
        assert_eq!(btn.accessibility_label.as_deref(), Some(TOOLTIP_MARK_AS_UNHEARD));

        btn.configure_for_media_type(VlcMlMediaType::Video);
        assert_eq!(btn.tool_tip.as_deref(), Some(TOOLTIP_MARK_AS_UNSEEN));

        btn.configure_for_media_type(VlcMlMediaType::Unknown);
        assert_eq!(btn.tool_tip.as_deref(), Some(TOOLTIP_MARK_AS_UNPLAYED));
    }

    #[test]
    fn test_cell_hides_button_when_media_unplayed_or_unstarted() {
        let mut library = VLCMediaLibraryMock::new();
        assert_eq!(
            library.set_media_played(FACTORY_AUDIO_MEDIA_ID, true),
            Err(VlcError::NoObj)
        );
        assert!(library.start());
        assert!(library.prepare_factory_fixtures());

        let video = library
            .media_item_for_library_id(FACTORY_VIDEO_MEDIA_ID)
            .cloned()
            .expect("video fixture present");
        let item = VLCLibraryRepresentedItem::new(video, VLCMediaLibraryParentGroupType::RecentVideos);

        let mut cell =
            VLCLibraryTableCellView::instantiate_from_nib(NIB_NAME_VIDEO_TABLE_CELL_VIEW)
                .expect("nib loads");
        cell.set_represented_item(item, &library);
        cell.set_shows_mark_unplayed_button(true, &library)
            .expect("button connected");
        assert!(
            cell.mark_unplayed_button
                .as_ref()
                .expect("button present")
                .hidden
        );

        assert!(matches!(
            VLCLibraryTableCellView::instantiate_from_nib("MissingNib"),
            Err(VlcError::NotFound(_))
        ));
    }
}
