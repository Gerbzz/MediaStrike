//! Pure-Rust port of `modules/gui/macosx/windows/video/VLCMainVideoViewAudioMediaDecorativeView.m`.
//!
//! Copyright (C) 2023 VLC authors and VideoLAN
//!
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!          Serhii Bykov <esphynox@gmail.com>
//!
//! Upstream license: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//! compatible with videolan/vlc LGPL-2.1-or-later / GPL-2.0-or-later provenance.

use crate::prelude::*;

/// Identifier used for lyric table cell views in Interface Builder.
pub const LYRIC_CELL_IDENTIFIER: &str = "LyricCellIdentifier";

/// Font point size for the currently active lyric line.
pub const ACTIVE_LYRIC_FONT_SIZE: f64 = 22.0;

/// Font point size for inactive lyric lines.
pub const INACTIVE_LYRIC_FONT_SIZE: f64 = 16.0;

/// Table row height in points for the currently active lyric line.
pub const ACTIVE_LYRIC_ROW_HEIGHT: f64 = 60.0;

/// Table row height in points for inactive lyric lines.
pub const INACTIVE_LYRIC_ROW_HEIGHT: f64 = 40.0;

/// Notification name emitted when metadata changes for the current media item.
pub const VLC_PLAYER_METADATA_CHANGED_FOR_CURRENT_MEDIA: &str =
    "VLCPlayerMetadataChangedForCurrentMedia";

/// Notification name emitted when the player's current media item changes.
pub const VLC_PLAYER_CURRENT_MEDIA_ITEM_CHANGED: &str = "VLCPlayerCurrentMediaItemChanged";

/// Notification name emitted when playback time or position changes.
pub const VLC_PLAYER_TIME_AND_POSITION_CHANGED: &str = "VLCPlayerTimeAndPositionChanged";

/// Notification name emitted when the user toggles showing synchronized lyrics.
pub const VLC_PLAYER_SHOW_LYRICS_CHANGED: &str = "VLCPlayerShowLyricsChanged";

/// Player notifications observed by [`VlcMainVideoViewAudioMediaDecorativeView`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlayerNotification {
    MetadataChangedForCurrentMedia,
    CurrentMediaItemChanged,
    TimeAndPositionChanged,
    ShowLyricsChanged,
}

impl PlayerNotification {
    /// Returns the upstream `NSNotificationName` string constant.
    pub const fn name(self) -> &'static str {
        match self {
            Self::MetadataChangedForCurrentMedia => VLC_PLAYER_METADATA_CHANGED_FOR_CURRENT_MEDIA,
            Self::CurrentMediaItemChanged => VLC_PLAYER_CURRENT_MEDIA_ITEM_CHANGED,
            Self::TimeAndPositionChanged => VLC_PLAYER_TIME_AND_POSITION_CHANGED,
            Self::ShowLyricsChanged => VLC_PLAYER_SHOW_LYRICS_CHANGED,
        }
    }
}

/// Synchronized lyric entry (`VLCLyricEntry`) with timestamp and lyric line text.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LyricEntry {
    pub time: VlcTick,
    pub text: String,
}

impl LyricEntry {
    /// Creates a lyric entry from a VLC tick timestamp and line text.
    pub fn new(time: VlcTick, text: impl Into<String>) -> Self {
        Self {
            time,
            text: text.into(),
        }
    }

    /// Creates a lyric entry from a millisecond timestamp and line text.
    pub fn from_time_ms(time_ms: i64, text: impl Into<String>) -> Self {
        Self {
            time: vlc_tick_from_ms(time_ms),
            text: text.into(),
        }
    }

    /// Returns the lyric timestamp in milliseconds.
    pub const fn time_ms(&self) -> i64 {
        ms_from_vlc_tick(self.time)
    }

    /// Finds the active lyric index at `time` in chronologically ordered `entries`.
    ///
    /// Mirrors `+[VLCLyricEntry indexForTime:inEntries:currentIndex:]`:
    /// checks the current and next line first during forward playback, then falls
    /// back to a linear scan from the start after a seek or when starting playback.
    /// Returns `None` if `entries` is empty or `time` precedes the first entry.
    pub fn index_for_time(
        time: VlcTick,
        entries: &[LyricEntry],
        current_index: Option<usize>,
    ) -> Option<usize> {
        let count = entries.len();
        let time_ms = ms_from_vlc_tick(time);

        if let Some(cur) = current_index {
            if cur < count {
                let next_index = cur + 1;
                let reached_next_line =
                    next_index < count && entries[next_index].time_ms() <= time_ms;
                if !reached_next_line && entries[cur].time_ms() <= time_ms {
                    return Some(cur);
                }
                if reached_next_line
                    && (next_index + 1 == count || entries[next_index + 1].time_ms() > time_ms)
                {
                    return Some(next_index);
                }
            }
        }

        let mut index = 0;
        while index < count && entries[index].time_ms() <= time_ms {
            index += 1;
        }
        index.checked_sub(1)
    }
}

/// Platform-independent cover art bitmap representation (`NSImage`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CoverArtImage {
    pub id: String,
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl CoverArtImage {
    /// Creates a new cover art image descriptor.
    pub fn new(id: impl Into<String>, width: u32, height: u32, data: Vec<u8>) -> Self {
        Self {
            id: id.into(),
            width,
            height,
            data,
        }
    }
}

/// Media library metadata snapshot (`VLCMediaLibraryMediaItem`) relevant to artwork lookup.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MediaLibraryItemSnapshot {
    pub small_artwork_generated: bool,
    pub small_artwork_mrl: String,
    pub cached_thumbnail: Option<CoverArtImage>,
}

/// Input item snapshot (`VLCInputItem`) relevant to cover art and synchronized lyrics.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct InputItemSnapshot {
    pub identifier: String,
    pub synchronized_lyrics: Vec<LyricEntry>,
    pub cached_thumbnail: Option<CoverArtImage>,
}

/// Snapshot of `VLCPlayerController` state consumed by the decorative view.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct PlayerControllerSnapshot {
    pub current_media: Option<InputItemSnapshot>,
    pub current_media_library_item: Option<MediaLibraryItemSnapshot>,
    pub show_lyrics: bool,
    pub lyrics_available: bool,
    pub time: VlcTick,
}

/// Source selected by [`VlcMainVideoViewAudioMediaDecorativeView::prepare_cover_art_request`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum CoverArtLookupSource {
    LibraryItem { mrl: String },
    InputItem { identifier: String },
}

/// Pending asynchronous cover art fetch request bound to the active input item.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CoverArtRequest {
    pub input_item_identifier: String,
    pub source: CoverArtLookupSource,
}

/// Selection highlight style of `NSTableView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum TableViewSelectionHighlightStyle {
    Regular,
    #[default]
    None,
}

/// Text color role applied to lyric table cells (`NSColor`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LyricTextColor {
    Label,
    SecondaryLabel,
}

/// Configured cell representation returned by `tableView:viewForTableColumn:row:`.
#[derive(Debug, Clone, PartialEq)]
pub struct LyricCellViewState {
    pub identifier: String,
    pub text: String,
    pub font_size: f64,
    pub is_bold: bool,
    pub text_color: LyricTextColor,
}

impl Default for LyricCellViewState {
    fn default() -> Self {
        Self {
            identifier: LYRIC_CELL_IDENTIFIER.to_string(),
            text: String::new(),
            font_size: INACTIVE_LYRIC_FONT_SIZE,
            is_bold: false,
            text_color: LyricTextColor::SecondaryLabel,
        }
    }
}

/// State of an `NSImageView` cover art outlet.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct CoverArtViewState {
    pub image: Option<CoverArtImage>,
    pub hidden: bool,
}

/// State of the `NSScrollView` containing the lyrics table view.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct LyricsScrollViewState {
    pub hidden: bool,
}

/// State of the `NSTableView` displaying synchronized lyrics.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LyricsTableViewState {
    pub data_source_connected: bool,
    pub delegate_connected: bool,
    pub has_header_view: bool,
    pub background_is_clear: bool,
    pub selection_highlight_style: TableViewSelectionHighlightStyle,
    pub clicked_row: Option<usize>,
    pub last_scrolled_row: Option<usize>,
    pub reload_count: usize,
    pub last_height_changed_rows: Vec<usize>,
    pub last_reloaded_rows: Vec<usize>,
    pub last_reloaded_columns: Vec<usize>,
}

impl Default for LyricsTableViewState {
    fn default() -> Self {
        Self {
            data_source_connected: false,
            delegate_connected: false,
            has_header_view: true,
            background_is_clear: false,
            selection_highlight_style: TableViewSelectionHighlightStyle::Regular,
            clicked_row: None,
            last_scrolled_row: None,
            reload_count: 0,
            last_height_changed_rows: Vec::new(),
            last_reloaded_rows: Vec::new(),
            last_reloaded_columns: Vec::new(),
        }
    }
}

impl LyricsTableViewState {
    fn reload_data(&mut self) {
        self.reload_count += 1;
    }

    fn note_height_of_rows_with_indexes_changed(&mut self, indexes: &[usize]) {
        self.last_height_changed_rows = indexes.to_vec();
    }

    fn reload_data_for_row_and_column_indexes(&mut self, rows: &[usize], columns: &[usize]) {
        self.last_reloaded_rows = rows.to_vec();
        self.last_reloaded_columns = columns.to_vec();
    }

    fn scroll_row_to_visible(&mut self, row: usize) {
        self.last_scrolled_row = Some(row);
    }
}

/// Audio media decorative view showing blurred background cover art and either
/// foreground cover art or synchronized scrolling lyrics.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMainVideoViewAudioMediaDecorativeView {
    pub foreground_cover_art_view: CoverArtViewState,
    pub background_cover_art_view: CoverArtViewState,
    pub lyrics_scroll_view: LyricsScrollViewState,
    pub lyrics_table_view: LyricsTableViewState,
    lyrics_entries: Vec<LyricEntry>,
    current_lyric_index: Option<usize>,
    registered_notifications: Vec<PlayerNotification>,
    awake_from_nib_called: bool,
}

impl Default for VlcMainVideoViewAudioMediaDecorativeView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcMainVideoViewAudioMediaDecorativeView {
    /// Creates an uninitialized decorative view before `awakeFromNib`.
    pub fn new() -> Self {
        Self {
            foreground_cover_art_view: CoverArtViewState::default(),
            background_cover_art_view: CoverArtViewState::default(),
            lyrics_scroll_view: LyricsScrollViewState::default(),
            lyrics_table_view: LyricsTableViewState::default(),
            lyrics_entries: Vec::new(),
            current_lyric_index: None,
            registered_notifications: Vec::new(),
            awake_from_nib_called: false,
        }
    }

    /// Returns the currently loaded synchronized lyric entries.
    pub fn lyrics_entries(&self) -> &[LyricEntry] {
        &self.lyrics_entries
    }

    /// Returns the active lyric index (`None` corresponds to Objective-C `-1`).
    pub const fn current_lyric_index(&self) -> Option<usize> {
        self.current_lyric_index
    }

    /// Returns the active lyric index using Objective-C `-1`-based convention.
    pub fn current_lyric_index_signed(&self) -> isize {
        match self.current_lyric_index {
            Some(idx) => idx as isize,
            None => -1,
        }
    }

    /// Returns the notifications registered during [`Self::awake_from_nib`].
    pub fn registered_notifications(&self) -> &[PlayerNotification] {
        &self.registered_notifications
    }

    /// Returns whether [`Self::awake_from_nib`] has been executed.
    pub const fn is_awake_from_nib(&self) -> bool {
        self.awake_from_nib_called
    }

    /// Initializes the lyrics table view, registers player notifications, and
    /// performs the initial cover art and lyrics update.
    pub fn awake_from_nib(&mut self, player: &PlayerControllerSnapshot) {
        self.lyrics_entries.clear();
        self.current_lyric_index = None;

        self.lyrics_table_view.data_source_connected = true;
        self.lyrics_table_view.delegate_connected = true;
        self.lyrics_table_view.has_header_view = false;
        self.lyrics_table_view.background_is_clear = true;
        self.lyrics_table_view.selection_highlight_style = TableViewSelectionHighlightStyle::None;

        self.registered_notifications = vec![
            PlayerNotification::MetadataChangedForCurrentMedia,
            PlayerNotification::CurrentMediaItemChanged,
            PlayerNotification::TimeAndPositionChanged,
            PlayerNotification::ShowLyricsChanged,
        ];
        self.awake_from_nib_called = true;

        self.update_cover_art(player);
        self.update_lyrics_data(player);
    }

    /// Dispatches a player notification to the corresponding handler.
    pub fn handle_notification(
        &mut self,
        notification: PlayerNotification,
        player: &PlayerControllerSnapshot,
    ) {
        match notification {
            PlayerNotification::MetadataChangedForCurrentMedia
            | PlayerNotification::CurrentMediaItemChanged => {
                self.player_metadata_changed(player);
            }
            PlayerNotification::TimeAndPositionChanged => {
                self.player_time_changed(player);
            }
            PlayerNotification::ShowLyricsChanged => {
                self.player_lyrics_preference_changed(player);
            }
        }
    }

    /// Handles `VLCPlayerMetadataChangedForCurrentMedia` and `VLCPlayerCurrentMediaItemChanged`.
    pub fn player_metadata_changed(&mut self, player: &PlayerControllerSnapshot) {
        self.update_cover_art(player);
        self.update_lyrics_data(player);
    }

    /// Handles `VLCPlayerShowLyricsChanged`.
    pub fn player_lyrics_preference_changed(&mut self, player: &PlayerControllerSnapshot) {
        self.update_lyrics_data(player);
    }

    /// Handles `VLCPlayerTimeAndPositionChanged`.
    pub fn player_time_changed(&mut self, player: &PlayerControllerSnapshot) {
        self.update_current_lyric(player);
    }

    /// Determines the cover art lookup request for the current media item, if any.
    pub fn prepare_cover_art_request(
        &self,
        player: &PlayerControllerSnapshot,
    ) -> Option<CoverArtRequest> {
        let current_input_item = player.current_media.as_ref()?;
        let source = match player.current_media_library_item.as_ref() {
            Some(media_item)
                if media_item.small_artwork_generated && !media_item.small_artwork_mrl.is_empty() =>
            {
                CoverArtLookupSource::LibraryItem {
                    mrl: media_item.small_artwork_mrl.clone(),
                }
            }
            _ => CoverArtLookupSource::InputItem {
                identifier: current_input_item.identifier.clone(),
            },
        };

        Some(CoverArtRequest {
            input_item_identifier: current_input_item.identifier.clone(),
            source,
        })
    }

    /// Completes an asynchronous cover art request if the current media item has not changed.
    ///
    /// Returns `true` if the thumbnail was applied, or `false` if discarded as stale.
    pub fn complete_cover_art_request(
        &mut self,
        request: &CoverArtRequest,
        current_player: &PlayerControllerSnapshot,
        thumbnail: Option<CoverArtImage>,
    ) -> bool {
        let Some(current_media) = current_player.current_media.as_ref() else {
            return false;
        };
        if current_media.identifier != request.input_item_identifier {
            return false;
        }
        self.set_cover_art(thumbnail);
        true
    }

    /// Updates cover art synchronously from the snapshot's cached library or input thumbnail.
    ///
    /// Returns the selected [`CoverArtRequest`] when a current media item is present.
    pub fn update_cover_art(
        &mut self,
        player: &PlayerControllerSnapshot,
    ) -> Option<CoverArtRequest> {
        let request = self.prepare_cover_art_request(player)?;
        let thumbnail = match &request.source {
            CoverArtLookupSource::LibraryItem { .. } => player
                .current_media_library_item
                .as_ref()
                .and_then(|item| item.cached_thumbnail.clone()),
            CoverArtLookupSource::InputItem { .. } => player
                .current_media
                .as_ref()
                .and_then(|item| item.cached_thumbnail.clone()),
        };
        self.set_cover_art(thumbnail);
        Some(request)
    }

    /// Assigns `cover_art_image` to both background and foreground cover art views.
    pub fn set_cover_art(&mut self, cover_art_image: Option<CoverArtImage>) {
        self.background_cover_art_view.image = cover_art_image.clone();
        self.foreground_cover_art_view.image = cover_art_image;
    }

    /// Reloads synchronized lyrics from the current player state and toggles
    /// visibility between the lyrics scroll view and foreground cover art view.
    pub fn update_lyrics_data(&mut self, player: &PlayerControllerSnapshot) {
        let show_lyrics = player.show_lyrics && player.lyrics_available;
        self.lyrics_entries = if show_lyrics {
            player
                .current_media
                .as_ref()
                .map(|media| media.synchronized_lyrics.clone())
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        self.current_lyric_index = None;
        self.lyrics_table_view.reload_data();

        let has_lyrics = !self.lyrics_entries.is_empty();
        self.lyrics_scroll_view.hidden = !has_lyrics;
        self.foreground_cover_art_view.hidden = has_lyrics;

        self.update_current_lyric(player);
    }

    /// Updates the active lyric index to match `player.time`.
    pub fn update_current_lyric(&mut self, player: &PlayerControllerSnapshot) {
        if self.lyrics_entries.is_empty() {
            return;
        }

        let index =
            LyricEntry::index_for_time(player.time, &self.lyrics_entries, self.current_lyric_index);
        if index != self.current_lyric_index {
            self.update_to_lyric_index(index);
        }
    }

    /// Transitions `current_lyric_index` to `new_index`, invalidating old and new
    /// row heights/cells and scrolling the newly active row into view.
    pub fn update_to_lyric_index(&mut self, new_index: Option<usize>) {
        let lyric_count = self.lyrics_entries.len();
        let mut indices_to_update = Vec::with_capacity(2);

        if let Some(old_index) = self.current_lyric_index {
            if old_index < lyric_count {
                indices_to_update.push(old_index);
            }
        }

        self.current_lyric_index = new_index;

        if let Some(cur_index) = self.current_lyric_index {
            if cur_index < lyric_count && !indices_to_update.contains(&cur_index) {
                indices_to_update.push(cur_index);
            }
        }
        indices_to_update.sort_unstable();

        if !indices_to_update.is_empty() {
            self.lyrics_table_view
                .note_height_of_rows_with_indexes_changed(&indices_to_update);
            self.lyrics_table_view
                .reload_data_for_row_and_column_indexes(&indices_to_update, &[0]);
        }

        if let Some(cur_index) = self.current_lyric_index {
            self.lyrics_table_view.scroll_row_to_visible(cur_index);
        }
    }

    /// `NSTableViewDataSource`: returns the number of lyric rows.
    pub fn number_of_rows_in_table_view(&self) -> usize {
        self.lyrics_entries.len()
    }

    /// `NSTableViewDelegate`: builds the cell view state for `row`.
    pub fn table_view_cell_for_row(&self, row: usize) -> LyricCellViewState {
        let mut cell_view = LyricCellViewState::default();
        let Some(entry) = self.lyrics_entries.get(row) else {
            return cell_view;
        };

        cell_view.text = entry.text.clone();
        if Some(row) == self.current_lyric_index {
            cell_view.font_size = ACTIVE_LYRIC_FONT_SIZE;
            cell_view.is_bold = true;
            cell_view.text_color = LyricTextColor::Label;
        } else {
            cell_view.font_size = INACTIVE_LYRIC_FONT_SIZE;
            cell_view.is_bold = false;
            cell_view.text_color = LyricTextColor::SecondaryLabel;
        }

        cell_view
    }

    /// `NSTableViewDelegate`: returns the height in points for `row`.
    pub fn table_view_height_of_row(&self, row: usize) -> f64 {
        if Some(row) == self.current_lyric_index {
            ACTIVE_LYRIC_ROW_HEIGHT
        } else {
            INACTIVE_LYRIC_ROW_HEIGHT
        }
    }

    /// `IBAction` (`tableViewAction:`): returns the seek target timestamp for the
    /// clicked lyric row, or `None` if no valid row is clicked.
    pub fn table_view_action(&self) -> Option<VlcTick> {
        let clicked_row = self.lyrics_table_view.clicked_row?;
        self.lyrics_entries.get(clicked_row).map(|entry| entry.time)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_lyrics() -> Vec<LyricEntry> {
        vec![
            LyricEntry::from_time_ms(1_000, "First line"),
            LyricEntry::from_time_ms(5_000, "Second line"),
            LyricEntry::from_time_ms(10_000, "Third line"),
        ]
    }

    fn sample_player(with_lyrics: bool, show_lyrics: bool) -> PlayerControllerSnapshot {
        let cover = CoverArtImage::new("art-1", 64, 64, vec![1, 2, 3, 4]);
        PlayerControllerSnapshot {
            current_media: Some(InputItemSnapshot {
                identifier: "track-1".to_string(),
                synchronized_lyrics: if with_lyrics {
                    sample_lyrics()
                } else {
                    Vec::new()
                },
                cached_thumbnail: Some(cover),
            }),
            current_media_library_item: None,
            show_lyrics,
            lyrics_available: with_lyrics,
            time: vlc_tick_from_ms(5_500),
        }
    }

    #[test]
    fn awake_from_nib_configures_table_and_loads_lyrics() {
        let mut view = VlcMainVideoViewAudioMediaDecorativeView::new();
        let player = sample_player(true, true);

        view.awake_from_nib(&player);

        assert!(view.is_awake_from_nib());
        assert!(view.lyrics_table_view.data_source_connected);
        assert!(view.lyrics_table_view.delegate_connected);
        assert!(!view.lyrics_table_view.has_header_view);
        assert!(view.lyrics_table_view.background_is_clear);
        assert_eq!(
            view.lyrics_table_view.selection_highlight_style,
            TableViewSelectionHighlightStyle::None
        );
        assert_eq!(view.registered_notifications().len(), 4);

        assert_eq!(view.number_of_rows_in_table_view(), 3);
        assert!(!view.lyrics_scroll_view.hidden);
        assert!(view.foreground_cover_art_view.hidden);
        assert!(view.foreground_cover_art_view.image.is_some());
        assert_eq!(
            view.foreground_cover_art_view.image,
            view.background_cover_art_view.image
        );
        assert_eq!(view.current_lyric_index(), Some(1));
        assert_eq!(view.current_lyric_index_signed(), 1);
        assert_eq!(view.lyrics_table_view.last_scrolled_row, Some(1));
    }

    #[test]
    fn lyric_cell_styling_heights_and_click_seek() {
        let mut view = VlcMainVideoViewAudioMediaDecorativeView::new();
        let player = sample_player(true, true);
        view.awake_from_nib(&player);

        let active_cell = view.table_view_cell_for_row(1);
        assert_eq!(active_cell.identifier, LYRIC_CELL_IDENTIFIER);
        assert_eq!(active_cell.text, "Second line");
        assert_eq!(active_cell.font_size, ACTIVE_LYRIC_FONT_SIZE);
        assert!(active_cell.is_bold);
        assert_eq!(active_cell.text_color, LyricTextColor::Label);
        assert_eq!(view.table_view_height_of_row(1), ACTIVE_LYRIC_ROW_HEIGHT);

        let inactive_cell = view.table_view_cell_for_row(0);
        assert_eq!(inactive_cell.text, "First line");
        assert_eq!(inactive_cell.font_size, INACTIVE_LYRIC_FONT_SIZE);
        assert!(!inactive_cell.is_bold);
        assert_eq!(inactive_cell.text_color, LyricTextColor::SecondaryLabel);
        assert_eq!(view.table_view_height_of_row(0), INACTIVE_LYRIC_ROW_HEIGHT);

        view.lyrics_table_view.clicked_row = Some(2);
        assert_eq!(view.table_view_action(), Some(vlc_tick_from_ms(10_000)));

        view.lyrics_table_view.clicked_row = Some(99);
        assert_eq!(view.table_view_action(), None);
    }

    #[test]
    fn cover_art_prefers_library_item_and_drops_stale_completion() {
        let mut view = VlcMainVideoViewAudioMediaDecorativeView::new();
        let lib_art = CoverArtImage::new("lib-art", 128, 128, vec![9, 9]);
        let mut player = sample_player(false, false);
        player.current_media_library_item = Some(MediaLibraryItemSnapshot {
            small_artwork_generated: true,
            small_artwork_mrl: "file:///tmp/art.jpg".to_string(),
            cached_thumbnail: None,
        });

        let req = view
            .prepare_cover_art_request(&player)
            .expect("request should exist");
        assert_eq!(
            req.source,
            CoverArtLookupSource::LibraryItem {
                mrl: "file:///tmp/art.jpg".to_string()
            }
        );

        let mut switched_player = player.clone();
        switched_player.current_media = Some(InputItemSnapshot {
            identifier: "track-2".to_string(),
            synchronized_lyrics: Vec::new(),
            cached_thumbnail: None,
        });
        assert!(!view.complete_cover_art_request(&req, &switched_player, Some(lib_art.clone())));
        assert!(view.foreground_cover_art_view.image.is_none());

        assert!(view.complete_cover_art_request(&req, &player, Some(lib_art.clone())));
        assert_eq!(view.foreground_cover_art_view.image, Some(lib_art.clone()));
        assert_eq!(view.background_cover_art_view.image, Some(lib_art));
    }

    #[test]
    fn lyric_index_updates_on_playback_and_preference_toggle() {
        let mut view = VlcMainVideoViewAudioMediaDecorativeView::new();
        let mut player = sample_player(true, true);
        player.time = vlc_tick_from_ms(200);
        view.awake_from_nib(&player);
        assert_eq!(view.current_lyric_index(), None);
        assert_eq!(view.current_lyric_index_signed(), -1);

        player.time = vlc_tick_from_ms(1_000);
        view.handle_notification(PlayerNotification::TimeAndPositionChanged, &player);
        assert_eq!(view.current_lyric_index(), Some(0));
        assert_eq!(view.lyrics_table_view.last_reloaded_rows, vec![0]);

        player.time = vlc_tick_from_ms(5_100);
        view.handle_notification(PlayerNotification::TimeAndPositionChanged, &player);
        assert_eq!(view.current_lyric_index(), Some(1));
        assert_eq!(view.lyrics_table_view.last_height_changed_rows, vec![0, 1]);
        assert_eq!(view.lyrics_table_view.last_reloaded_rows, vec![0, 1]);
        assert_eq!(view.lyrics_table_view.last_reloaded_columns, vec![0]);

        player.show_lyrics = false;
        view.handle_notification(PlayerNotification::ShowLyricsChanged, &player);
        assert_eq!(view.number_of_rows_in_table_view(), 0);
        assert!(view.lyrics_scroll_view.hidden);
        assert!(!view.foreground_cover_art_view.hidden);
    }
}
