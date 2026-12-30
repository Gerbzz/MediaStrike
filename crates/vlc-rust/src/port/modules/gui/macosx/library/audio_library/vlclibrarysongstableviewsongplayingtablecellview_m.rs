//! Pure-Rust port of `modules/gui/macosx/library/audio-library/VLCLibrarySongsTableViewSongPlayingTableCellView.m`.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` (`modules/gui/macosx/library/audio-library/VLCLibrarySongsTableViewSongPlayingTableCellView.m`
//!   and `.h`, Copyright (C) 2022 VLC authors and VideoLAN, Author: Claudio Cambra).
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   compatible with VLC LGPL-2.1-or-later provenance.

#[allow(unused_imports)]
use crate::prelude::*;

/// Notification name posted when the player's current media item changes
/// (`VLCPlayerCurrentMediaItemChanged`).
pub const VLC_PLAYER_CURRENT_MEDIA_ITEM_CHANGED: &str = "VLCPlayerCurrentMediaItemChanged";

/// Notification name posted when the player's playback state changes
/// (`VLCPlayerStateChanged`).
pub const VLC_PLAYER_STATE_CHANGED: &str = "VLCPlayerStateChanged";

/// Indicator glyph displayed when the represented song is actively playing (`"▶"`).
pub const SONG_PLAYING_GLYPH: &str = "\u{25B6}";

/// Indicator glyph displayed when the represented song is paused (`"⏸︎"`).
pub const SONG_PAUSED_GLYPH: &str = "\u{23F8}\u{FE0E}";

/// Playback state mirrored from `enum vlc_player_state` (`VLCPlayerController`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerState {
    #[default]
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

impl VlcPlayerState {
    /// Returns the cell indicator string corresponding to this player state
    /// when the cell represents the currently playing item.
    pub const fn indicator_glyph(self) -> &'static str {
        match self {
            Self::Paused => SONG_PAUSED_GLYPH,
            Self::Playing => SONG_PLAYING_GLYPH,
            Self::Stopped | Self::Started | Self::Stopping => "",
        }
    }
}

/// Minimal input item representation mirroring `VLCInputItem` (`MRL` identity).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcInputItem {
    pub mrl: String,
}

impl VlcInputItem {
    /// Creates a `VlcInputItem` with the given media resource locator (`MRL`).
    pub fn new(mrl: impl Into<String>) -> Self {
        Self { mrl: mrl.into() }
    }
}

/// Minimal media library item representation mirroring `VLCMediaLibraryMediaItem`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub input_item: Option<VlcInputItem>,
}

impl VlcMediaLibraryMediaItem {
    /// Creates a media library item with an optional associated `VlcInputItem`.
    pub fn new(library_id: i64, input_item: Option<VlcInputItem>) -> Self {
        Self {
            library_id,
            input_item,
        }
    }
}

/// Minimal player controller state mirroring `VLCPlayerController`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcPlayerController {
    pub player_state: VlcPlayerState,
}

impl VlcPlayerController {
    /// Creates a player controller snapshot with the specified `VlcPlayerState`.
    pub const fn new(player_state: VlcPlayerState) -> Self {
        Self { player_state }
    }
}

/// Minimal play queue controller mirroring `VLCPlayQueueController`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcPlayQueueController {
    pub currently_playing_input_item: Option<VlcInputItem>,
    pub player_controller: Option<VlcPlayerController>,
}

impl VlcPlayQueueController {
    /// Creates a play queue controller snapshot.
    pub fn new(
        currently_playing_input_item: Option<VlcInputItem>,
        player_controller: Option<VlcPlayerController>,
    ) -> Self {
        Self {
            currently_playing_input_item,
            player_controller,
        }
    }
}

/// Minimal main application context mirroring `VLCMain.sharedInstance`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMainContext {
    pub play_queue_controller: Option<VlcPlayQueueController>,
}

impl VlcMainContext {
    /// Creates a `VlcMainContext` with an optional `VlcPlayQueueController`.
    pub fn new(play_queue_controller: Option<VlcPlayQueueController>) -> Self {
        Self {
            play_queue_controller,
        }
    }
}

/// Text field state mirroring `NSTableCellView.textField`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TableCellTextField {
    pub string_value: String,
}

/// Table cell view displaying a play/pause glyph when its represented song matches
/// the currently active song in VLC's play queue.
///
/// Mirrors `VLCLibrarySongsTableViewSongPlayingTableCellView` (`NSTableCellView`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcLibrarySongsTableViewSongPlayingTableCellView {
    represented_media_item: Option<VlcMediaLibraryMediaItem>,
    pub text_field: TableCellTextField,
    observed_notifications: Vec<&'static str>,
}

impl VlcLibrarySongsTableViewSongPlayingTableCellView {
    /// Constructs a new empty song-playing indicator cell view.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers observers for `VLCPlayerCurrentMediaItemChanged` and
    /// `VLCPlayerStateChanged` (mirrors `-awakeFromNib`).
    pub fn awake_from_nib(&mut self) {
        for name in [
            VLC_PLAYER_CURRENT_MEDIA_ITEM_CHANGED,
            VLC_PLAYER_STATE_CHANGED,
        ] {
            if !self.observed_notifications.contains(&name) {
                self.observed_notifications.push(name);
            }
        }
    }

    /// Removes all notification observers (mirrors `-dealloc`).
    pub fn remove_observers(&mut self) {
        self.observed_notifications.clear();
    }

    /// Returns the currently registered notification names.
    pub fn observed_notifications(&self) -> &[&'static str] {
        &self.observed_notifications
    }

    /// Clears transient cell display state before table cell reuse (mirrors `-prepareForReuse`).
    pub fn prepare_for_reuse(&mut self) {
        self.text_field.string_value.clear();
    }

    /// Returns the currently represented media item, if any.
    pub fn represented_media_item(&self) -> Option<&VlcMediaLibraryMediaItem> {
        self.represented_media_item.as_ref()
    }

    /// Sets the represented media item and immediately refreshes the play state
    /// indicator (mirrors `-setRepresentedMediaItem:`).
    pub fn set_represented_media_item(
        &mut self,
        represented_media_item: Option<VlcMediaLibraryMediaItem>,
        main_ctx: Option<&VlcMainContext>,
    ) {
        self.represented_media_item = represented_media_item;
        self.update_play_state(main_ctx);
    }

    /// Returns `true` if `represented_media_item` has an `inputItem` whose `MRL`
    /// matches `VLCMain.sharedInstance.playQueueController.currentlyPlayingInputItem.MRL`
    /// (mirrors `-isCurrentSong`).
    pub fn is_current_song(&self, main_ctx: Option<&VlcMainContext>) -> bool {
        let Some(represented_input) = self
            .represented_media_item
            .as_ref()
            .and_then(|item| item.input_item.as_ref())
        else {
            return false;
        };

        let Some(current_input) = main_ctx
            .and_then(|main| main.play_queue_controller.as_ref())
            .and_then(|queue| queue.currently_playing_input_item.as_ref())
        else {
            return false;
        };

        represented_input.mrl == current_input.mrl
    }

    /// Updates `text_field.string_value` based on whether this cell represents the
    /// currently playing song and the active `playerState` (mirrors `-updatePlayState`).
    pub fn update_play_state(&mut self, main_ctx: Option<&VlcMainContext>) {
        if self.represented_media_item.is_none() || !self.is_current_song(main_ctx) {
            self.text_field.string_value.clear();
            return;
        }

        let state = main_ctx
            .and_then(|main| main.play_queue_controller.as_ref())
            .and_then(|queue| queue.player_controller.as_ref())
            .map(|player| player.player_state)
            .unwrap_or(VlcPlayerState::Stopped);

        self.text_field.string_value.clear();
        self.text_field
            .string_value
            .push_str(state.indicator_glyph());
    }

    /// Notification callback for player item or state changes
    /// (mirrors `-playStateOrItemChanged:`).
    pub fn play_state_or_item_changed(&mut self, main_ctx: Option<&VlcMainContext>) {
        self.update_play_state(main_ctx);
    }

    /// Dispatches a named notification to `play_state_or_item_changed` if this cell
    /// is currently observing `notification_name`. Returns `true` if handled.
    pub fn handle_notification(
        &mut self,
        notification_name: &str,
        main_ctx: Option<&VlcMainContext>,
    ) -> bool {
        if self
            .observed_notifications
            .iter()
            .any(|&name| name == notification_name)
        {
            self.play_state_or_item_changed(main_ctx);
            true
        } else {
            false
        }
    }

    /// Convenience accessor for the rendered indicator string.
    pub fn text(&self) -> &str {
        &self.text_field.string_value
    }
}

impl Drop for VlcLibrarySongsTableViewSongPlayingTableCellView {
    fn drop(&mut self) {
        self.remove_observers();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_context(current_mrl: Option<&str>, state: VlcPlayerState) -> VlcMainContext {
        VlcMainContext::new(Some(VlcPlayQueueController::new(
            current_mrl.map(VlcInputItem::new),
            Some(VlcPlayerController::new(state)),
        )))
    }

    #[test]
    fn test_awake_from_nib_and_notification_dispatch() {
        let mut cell = VlcLibrarySongsTableViewSongPlayingTableCellView::new();
        assert!(cell.observed_notifications().is_empty());

        cell.awake_from_nib();
        // Calling awake_from_nib twice must not duplicate observer entries.
        cell.awake_from_nib();
        assert_eq!(
            cell.observed_notifications(),
            &[
                VLC_PLAYER_CURRENT_MEDIA_ITEM_CHANGED,
                VLC_PLAYER_STATE_CHANGED
            ]
        );

        let song = VlcMediaLibraryMediaItem::new(1, Some(VlcInputItem::new("file:///music/a.flac")));
        let ctx_playing = make_context(Some("file:///music/a.flac"), VlcPlayerState::Playing);

        cell.set_represented_media_item(Some(song), None);
        assert_eq!(cell.text(), "");

        assert!(cell.handle_notification(VLC_PLAYER_STATE_CHANGED, Some(&ctx_playing)));
        assert_eq!(cell.text(), SONG_PLAYING_GLYPH);

        assert!(!cell.handle_notification("UnrelatedNotification", Some(&ctx_playing)));

        cell.remove_observers();
        assert!(cell.observed_notifications().is_empty());
        assert!(!cell.handle_notification(VLC_PLAYER_CURRENT_MEDIA_ITEM_CHANGED, Some(&ctx_playing)));
    }

    #[test]
    fn test_play_state_glyphs_and_prepare_for_reuse() {
        let mut cell = VlcLibrarySongsTableViewSongPlayingTableCellView::new();
        let song = VlcMediaLibraryMediaItem::new(42, Some(VlcInputItem::new("file:///track.mp3")));

        let playing_ctx = make_context(Some("file:///track.mp3"), VlcPlayerState::Playing);
        cell.set_represented_media_item(Some(song), Some(&playing_ctx));
        assert!(cell.is_current_song(Some(&playing_ctx)));
        assert_eq!(cell.text(), "▶");

        let paused_ctx = make_context(Some("file:///track.mp3"), VlcPlayerState::Paused);
        cell.play_state_or_item_changed(Some(&paused_ctx));
        assert_eq!(cell.text(), "⏸︎");

        let stopped_ctx = make_context(Some("file:///track.mp3"), VlcPlayerState::Stopped);
        cell.play_state_or_item_changed(Some(&stopped_ctx));
        assert_eq!(cell.text(), "");

        cell.play_state_or_item_changed(Some(&playing_ctx));
        assert_eq!(cell.text(), "▶");
        cell.prepare_for_reuse();
        assert_eq!(cell.text(), "");
    }

    #[test]
    fn test_non_matching_or_missing_items_clear_text() {
        let mut cell = VlcLibrarySongsTableViewSongPlayingTableCellView::new();
        let song_a = VlcMediaLibraryMediaItem::new(10, Some(VlcInputItem::new("file:///a.ogg")));
        let ctx_a = make_context(Some("file:///a.ogg"), VlcPlayerState::Playing);
        let ctx_b = make_context(Some("file:///b.ogg"), VlcPlayerState::Playing);

        cell.set_represented_media_item(Some(song_a), Some(&ctx_a));
        assert_eq!(cell.text(), SONG_PLAYING_GLYPH);

        // Switching the playing item to another MRL clears the cell text.
        cell.play_state_or_item_changed(Some(&ctx_b));
        assert!(!cell.is_current_song(Some(&ctx_b)));
        assert_eq!(cell.text(), "");

        // Missing input item or missing main context always yields false / empty.
        let song_without_input = VlcMediaLibraryMediaItem::new(11, None);
        cell.set_represented_media_item(Some(song_without_input), Some(&ctx_a));
        assert!(!cell.is_current_song(Some(&ctx_a)));
        assert_eq!(cell.text(), "");

        cell.set_represented_media_item(None, Some(&ctx_a));
        assert!(!cell.is_current_song(Some(&ctx_a)));
        assert_eq!(cell.text(), "");
    }
}
