//! Pure-Rust port of `videolan/vlc` upstream header:
//! `modules/gui/macosx/library/audio-library/VLCLibrarySongsTableViewSongPlayingTableCellView.h`
//!
//! Copyright (C) 2022 VLC authors and VideoLAN
//! Upstream author: Claudio Cambra <developer@claudiocambra.com>
//!
//! Licensed under the GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`; upstream VLC macOS interface module, alongside
//! `LGPL-2.1-or-later` / `GPL-2.0-or-later` project provenance).
//!
//! Declares `VLCLibrarySongsTableViewSongPlayingTableCellView`, an `NSTableCellView`
//! subclass displayed in the song-playing indicator column of the macOS audio
//! library songs table view. The cell holds a reference to the row's
//! `VLCMediaLibraryMediaItem` and renders the active playback indicator glyph
//! (`▶` when playing, `⏸︎` when paused, empty otherwise).

use std::fmt;

use crate::prelude::*;

/// Upstream VLC source path for this header.
pub const UPSTREAM_HEADER_PATH: &str =
    "modules/gui/macosx/library/audio-library/VLCLibrarySongsTableViewSongPlayingTableCellView.h";

/// Objective-C class name declared by this `@interface`.
pub const CLASS_NAME: &str = "VLCLibrarySongsTableViewSongPlayingTableCellView";

/// Objective-C superclass name (`NSTableCellView`).
pub const SUPERCLASS_NAME: &str = "NSTableCellView";

/// Cell reuse / column identifier for the song-playing table cell view.
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_SONG_PLAYING_CELL_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewSongPlayingTableCellViewIdentifier";

/// Notification name observed for active media item changes (`VLCPlayerCurrentMediaItemChanged`).
pub const VLC_PLAYER_CURRENT_MEDIA_ITEM_CHANGED: &str = "VLCPlayerCurrentMediaItemChanged";

/// Notification name observed for player playback state changes (`VLCPlayerStateChanged`).
pub const VLC_PLAYER_STATE_CHANGED: &str = "VLCPlayerStateChanged";

/// Indicator glyph rendered in the cell's text field while the row's song is playing (`▶`).
pub const PLAYING_INDICATOR_GLYPH: &str = "\u{25B6}";

/// Indicator glyph rendered in the cell's text field while the row's song is paused (`⏸︎`).
pub const PAUSED_INDICATOR_GLYPH: &str = "\u{23F8}\u{FE0E}";

/// Playback state of the VLC player (`enum vlc_player_state` / `VLCPlayerController.playerState`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerState {
    #[default]
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

impl fmt::Display for VlcPlayerState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stopped => write!(f, "VLC_PLAYER_STATE_STOPPED"),
            Self::Started => write!(f, "VLC_PLAYER_STATE_STARTED"),
            Self::Playing => write!(f, "VLC_PLAYER_STATE_PLAYING"),
            Self::Paused => write!(f, "VLC_PLAYER_STATE_PAUSED"),
            Self::Stopping => write!(f, "VLC_PLAYER_STATE_STOPPING"),
        }
    }
}

/// Pure-Rust representation of `@class VLCInputItem`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcInputItem {
    pub mrl: String,
    pub title: String,
    pub duration: VlcTick,
    pub category: EsCategory,
    pub meta: VlcMeta,
}

impl VlcInputItem {
    /// Creates a new `VlcInputItem` with the given MRL and title.
    pub fn new(mrl: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            mrl: mrl.into(),
            title: title.into(),
            duration: VLC_TICK_INVALID,
            category: EsCategory::Audio,
            meta: VlcMeta::new(),
        }
    }
}

/// Pure-Rust representation of forward-declared `@class VLCMediaLibraryMediaItem`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMediaLibraryMediaItem {
    pub media_id: i64,
    pub title: String,
    pub duration: VlcTick,
    pub input_item: Option<VlcInputItem>,
    pub meta: VlcMeta,
}

impl VlcMediaLibraryMediaItem {
    /// Creates a new media library item backed by an input item with the given MRL.
    pub fn new(media_id: i64, title: impl Into<String>, mrl: impl Into<String>) -> Self {
        let title_str = title.into();
        let input = VlcInputItem::new(mrl, title_str.clone());
        Self {
            media_id,
            title: title_str,
            duration: VLC_TICK_INVALID,
            input_item: Some(input),
            meta: VlcMeta::new(),
        }
    }

    /// Returns the item's MRL if an underlying `VlcInputItem` is attached.
    pub fn mrl(&self) -> Option<&str> {
        self.input_item.as_ref().map(|item| item.mrl.as_str())
    }
}

/// Pure-Rust representation of the inherited Cocoa `NSTableCellView.textField` (`NSTextField`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsTextField {
    pub string_value: String,
    pub placeholder_string: String,
    pub hidden: bool,
}

/// Pure-Rust interface corresponding to Objective-C:
/// `@interface VLCLibrarySongsTableViewSongPlayingTableCellView : NSTableCellView`
///
/// Mirrors `@property (readwrite, weak, nonatomic) VLCMediaLibraryMediaItem *representedMediaItem;`
/// and the inherited `NSTableCellView` text field and reuse/notification lifecycle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibrarySongsTableViewSongPlayingTableCellView {
    /// Table cell reuse identifier.
    pub identifier: String,
    /// Inherited `NSTableCellView.textField` displaying the play/pause glyph.
    pub text_field: NsTextField,
    /// Mirrors `@property (readwrite, weak, nonatomic) VLCMediaLibraryMediaItem *representedMediaItem;`.
    represented_media_item: Option<VlcMediaLibraryMediaItem>,
    /// Tracks whether `awakeFromNib` has registered player state/item observers.
    observing_notifications: bool,
    /// Last observed MRL of the currently playing input item.
    last_current_playing_mrl: Option<String>,
    /// Last observed player state.
    last_player_state: VlcPlayerState,
}

impl Default for VlcLibrarySongsTableViewSongPlayingTableCellView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibrarySongsTableViewSongPlayingTableCellView {
    /// Creates a new `VLCLibrarySongsTableViewSongPlayingTableCellView` instance.
    pub fn new() -> Self {
        Self {
            identifier: String::from(VLC_LIBRARY_SONGS_TABLE_VIEW_SONG_PLAYING_CELL_IDENTIFIER),
            text_field: NsTextField::default(),
            represented_media_item: None,
            observing_notifications: false,
            last_current_playing_mrl: None,
            last_player_state: VlcPlayerState::Stopped,
        }
    }

    /// Mirrors `- (void)awakeFromNib;` by registering for
    /// `VLCPlayerCurrentMediaItemChanged` and `VLCPlayerStateChanged` notifications.
    pub fn awake_from_nib(&mut self) {
        self.observing_notifications = true;
    }

    /// Mirrors `- (void)dealloc;` by removing registered notification observers.
    pub fn dealloc(&mut self) {
        self.observing_notifications = false;
    }

    /// Returns whether the cell is actively registered for player notifications.
    pub const fn is_observing_notifications(&self) -> bool {
        self.observing_notifications
    }

    /// Returns the currently assigned `representedMediaItem`.
    pub fn represented_media_item(&self) -> Option<&VlcMediaLibraryMediaItem> {
        self.represented_media_item.as_ref()
    }

    /// Mirrors `- (void)setRepresentedMediaItem:(VLCMediaLibraryMediaItem *)representedMediaItem;`.
    /// Stores the represented media item and updates the cell's play-state indicator.
    pub fn set_represented_media_item(
        &mut self,
        represented_media_item: Option<VlcMediaLibraryMediaItem>,
    ) {
        self.represented_media_item = represented_media_item;
        self.refresh_play_state_display();
    }

    /// Sets `representedMediaItem` and immediately evaluates the indicator against
    /// the supplied current player item MRL and playback state.
    pub fn set_represented_media_item_with_player_state(
        &mut self,
        represented_media_item: Option<VlcMediaLibraryMediaItem>,
        current_playing_mrl: Option<&str>,
        player_state: VlcPlayerState,
    ) {
        self.represented_media_item = represented_media_item;
        self.update_play_state(current_playing_mrl, player_state);
    }

    /// Mirrors `- (void)prepareForReuse;`, clearing the text field before cell reuse.
    pub fn prepare_for_reuse(&mut self) {
        self.text_field.string_value.clear();
    }

    /// Mirrors `- (BOOL)isCurrentSong;` by comparing the represented media item's
    /// input MRL against `currentlyPlayingInputItem.MRL`.
    pub fn is_current_song(&self, current_playing_mrl: Option<&str>) -> bool {
        let Some(media_item) = self.represented_media_item.as_ref() else {
            return false;
        };
        let Some(input_item) = media_item.input_item.as_ref() else {
            return false;
        };
        let Some(playing_mrl) = current_playing_mrl else {
            return false;
        };

        input_item.mrl == playing_mrl
    }

    /// Mirrors `- (void)updatePlayState;` using the supplied player item MRL and state.
    pub fn update_play_state(
        &mut self,
        current_playing_mrl: Option<&str>,
        player_state: VlcPlayerState,
    ) {
        self.last_current_playing_mrl = current_playing_mrl.map(str::to_owned);
        self.last_player_state = player_state;
        self.refresh_play_state_display();
    }

    /// Mirrors `- (void)playStateOrItemChanged:(id)sender;`.
    pub fn play_state_or_item_changed(
        &mut self,
        current_playing_mrl: Option<&str>,
        player_state: VlcPlayerState,
    ) {
        self.update_play_state(current_playing_mrl, player_state);
    }

    fn refresh_play_state_display(&mut self) {
        if self.represented_media_item.is_none()
            || !self.is_current_song(self.last_current_playing_mrl.as_deref())
        {
            self.text_field.string_value.clear();
            return;
        }

        let glyph = match self.last_player_state {
            VlcPlayerState::Paused => PAUSED_INDICATOR_GLYPH,
            VlcPlayerState::Playing => PLAYING_INDICATOR_GLYPH,
            VlcPlayerState::Stopped | VlcPlayerState::Started | VlcPlayerState::Stopping => "",
        };

        self.text_field.string_value.clear();
        self.text_field.string_value.push_str(glyph);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_defaults_match_upstream() {
        assert_eq!(
            UPSTREAM_HEADER_PATH,
            "modules/gui/macosx/library/audio-library/VLCLibrarySongsTableViewSongPlayingTableCellView.h"
        );
        assert_eq!(CLASS_NAME, "VLCLibrarySongsTableViewSongPlayingTableCellView");
        assert_eq!(SUPERCLASS_NAME, "NSTableCellView");
        assert_eq!(
            VLC_LIBRARY_SONGS_TABLE_VIEW_SONG_PLAYING_CELL_IDENTIFIER,
            "VLCLibrarySongsTableViewSongPlayingTableCellViewIdentifier"
        );
        assert_eq!(PLAYING_INDICATOR_GLYPH, "▶");
        assert_eq!(PAUSED_INDICATOR_GLYPH, "⏸︎");

        let cell = VlcLibrarySongsTableViewSongPlayingTableCellView::default();
        assert!(cell.represented_media_item().is_none());
        assert!(cell.text_field.string_value.is_empty());
        assert!(!cell.is_observing_notifications());
    }

    #[test]
    fn is_current_song_matches_mrl_and_rejects_missing_fields() {
        let mut cell = VlcLibrarySongsTableViewSongPlayingTableCellView::new();
        assert!(!cell.is_current_song(Some("file:///music/track1.flac")));

        let item_without_input = VlcMediaLibraryMediaItem {
            media_id: 1,
            title: String::from("No Input"),
            duration: vlc_tick_from_sec(180),
            input_item: None,
            meta: VlcMeta::new(),
        };
        cell.set_represented_media_item(Some(item_without_input));
        assert!(!cell.is_current_song(Some("file:///music/track1.flac")));

        let valid_item =
            VlcMediaLibraryMediaItem::new(2, "Track 1", "file:///music/track1.flac");
        cell.set_represented_media_item(Some(valid_item));
        assert!(!cell.is_current_song(None));
        assert!(!cell.is_current_song(Some("file:///music/track2.flac")));
        assert!(cell.is_current_song(Some("file:///music/track1.flac")));
    }

    #[test]
    fn update_play_state_sets_expected_glyphs_for_player_states() {
        let mut cell = VlcLibrarySongsTableViewSongPlayingTableCellView::new();
        let mrl = "file:///music/so_what.flac";
        let item = VlcMediaLibraryMediaItem::new(42, "So What", mrl);

        cell.set_represented_media_item_with_player_state(
            Some(item),
            Some(mrl),
            VlcPlayerState::Playing,
        );
        assert_eq!(cell.text_field.string_value, PLAYING_INDICATOR_GLYPH);

        cell.play_state_or_item_changed(Some(mrl), VlcPlayerState::Paused);
        assert_eq!(cell.text_field.string_value, PAUSED_INDICATOR_GLYPH);

        cell.play_state_or_item_changed(Some(mrl), VlcPlayerState::Stopped);
        assert_eq!(cell.text_field.string_value, "");

        cell.play_state_or_item_changed(Some(mrl), VlcPlayerState::Started);
        assert_eq!(cell.text_field.string_value, "");

        cell.play_state_or_item_changed(Some("file:///music/other.flac"), VlcPlayerState::Playing);
        assert_eq!(cell.text_field.string_value, "");
    }

    #[test]
    fn prepare_for_reuse_and_notification_lifecycle() {
        let mut cell = VlcLibrarySongsTableViewSongPlayingTableCellView::new();
        cell.awake_from_nib();
        assert!(cell.is_observing_notifications());

        let mrl = "file:///music/blue_in_green.flac";
        let item = VlcMediaLibraryMediaItem::new(9, "Blue in Green", mrl);
        cell.update_play_state(Some(mrl), VlcPlayerState::Playing);
        cell.set_represented_media_item(Some(item));
        assert_eq!(cell.text_field.string_value, PLAYING_INDICATOR_GLYPH);

        cell.prepare_for_reuse();
        assert!(cell.text_field.string_value.is_empty());

        cell.dealloc();
        assert!(!cell.is_observing_notifications());
    }
}
