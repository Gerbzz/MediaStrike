//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/audio-library/VLCLibrarySongTableCellView.m`.
//!
//! Copyright (C) 2022 VLC authors and VideoLAN
//! Upstream author: Claudio Cambra <developer@claudiocambra.com>
//!
//! Preserves upstream license provenance (GPL-2.0-or-later / LGPL-2.1-or-later).

use std::fmt;

#[allow(unused_imports)]
use crate::prelude::*;

/// Cell identifier for audio library song rows (`VLCAudioLibrarySongCellIdentifier`).
pub const VLC_AUDIO_LIBRARY_SONG_CELL_IDENTIFIER: &str = "VLCAudioLibrarySongCellIdentifier";

/// Notification posted when the player's current media item changes
/// (`VLCPlayerCurrentMediaItemChanged`).
pub const VLC_PLAYER_CURRENT_MEDIA_ITEM_CHANGED: &str = "VLCPlayerCurrentMediaItemChanged";

/// Notification posted when the player's playback state changes (`VLCPlayerStateChanged`).
pub const VLC_PLAYER_STATE_CHANGED: &str = "VLCPlayerStateChanged";

/// Placeholder displayed when a song has `trackNumber == 0` (`"—"`).
pub const TRACK_NUMBER_UNKNOWN_SYMBOL: &str = "—";

/// Default AppKit system font size in points (`NSFont.systemFontSize`).
pub const NS_SYSTEM_FONT_SIZE: f64 = 13.0;

/// Target macOS version for availability-gated appearance configuration (`@available(macOS 10.14, *)`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd)]
pub struct MacOsVersion {
    pub major: u16,
    pub minor: u16,
}

impl MacOsVersion {
    pub const fn new(major: u16, minor: u16) -> Self {
        Self { major, minor }
    }

    pub const fn at_least(self, major: u16, minor: u16) -> bool {
        self.major > major || (self.major == major && self.minor >= minor)
    }
}

impl Default for MacOsVersion {
    fn default() -> Self {
        Self::new(14, 0)
    }
}

/// Semantic AppKit / VLC colors referenced by `VLCLibrarySongTableCellView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcColor {
    /// `NSColor.VLCAccentColor`
    VlcAccent,
}

/// Font weight used for song row text fields.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FontWeight {
    #[default]
    Regular,
    Bold,
}

/// AppKit font descriptor (`NSFont`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcFont {
    pub size: f64,
    pub weight: FontWeight,
}

impl VlcFont {
    pub const fn system_font_of_size(size: f64) -> Self {
        Self {
            size,
            weight: FontWeight::Regular,
        }
    }

    pub const fn bold_system_font_of_size(size: f64) -> Self {
        Self {
            size,
            weight: FontWeight::Bold,
        }
    }
}

impl Default for VlcFont {
    fn default() -> Self {
        Self::system_font_of_size(NS_SYSTEM_FONT_SIZE)
    }
}

/// Text field state mirroring Cocoa `NSTextField`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TextField {
    pub string_value: String,
    pub font: VlcFont,
    pub hidden: bool,
}

/// Button state mirroring Cocoa `NSButton`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Button {
    pub target: Option<String>,
    pub action: Option<String>,
    pub hidden: bool,
    pub content_tint_color: Option<VlcColor>,
}

/// Target outlet identifiers controlled by `VLCTrackingView` hover transitions.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TrackingOutlet {
    PlayInstantlyButton,
    TrackNumberTextField,
}

/// Hover-tracking view state mirroring `VLCTrackingView`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcTrackingView {
    pub view_to_hide: Option<TrackingOutlet>,
    pub view_to_show: Option<TrackingOutlet>,
    pub mouse_inside: bool,
}

/// Input item metadata carrying an MRL (`VLCInputItem`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcInputItem {
    pub mrl: String,
}

impl VlcInputItem {
    pub fn new(mrl: impl Into<String>) -> Self {
        Self { mrl: mrl.into() }
    }
}

/// Media item descriptor mirroring `VLCMediaLibraryMediaItem`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMediaLibraryMediaItem {
    pub display_string: String,
    pub duration_string: String,
    pub track_number: i32,
    pub duration_ticks: VlcTick,
    pub input_item: Option<VlcInputItem>,
}

impl VlcMediaLibraryMediaItem {
    /// Creates a media item, formatting `duration_string` from `duration_ticks` (`MM:SS` or `HH:MM:SS`)
    /// when `duration_ticks > 0`.
    pub fn new(
        display_string: impl Into<String>,
        track_number: i32,
        duration_ticks: VlcTick,
        mrl: impl Into<String>,
    ) -> Self {
        let total_secs = sec_from_vlc_tick(duration_ticks).max(0);
        let hours = total_secs / 3600;
        let minutes = (total_secs % 3600) / 60;
        let seconds = total_secs % 60;
        let duration_string = if hours > 0 {
            format!("{hours}:{minutes:02}:{seconds:02}")
        } else {
            format!("{minutes:02}:{seconds:02}")
        };
        Self {
            display_string: display_string.into(),
            duration_string,
            track_number,
            duration_ticks,
            input_item: Some(VlcInputItem::new(mrl)),
        }
    }

    /// Mirrors `mediaItem.firstMediaItem` returning self.
    pub fn first_media_item(&self) -> &Self {
        self
    }
}

/// Library item variants assignable via `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcLibraryItem {
    MediaItem(VlcMediaLibraryMediaItem),
    Other { identifier: String },
}

/// Represented item wrapper mirroring `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryRepresentedItem {
    pub item: VlcLibraryItem,
    pub play_count: u64,
}

impl VlcLibraryRepresentedItem {
    pub fn from_media_item(media_item: VlcMediaLibraryMediaItem) -> Self {
        Self {
            item: VlcLibraryItem::MediaItem(media_item),
            play_count: 0,
        }
    }

    pub fn media_item(&self) -> Option<&VlcMediaLibraryMediaItem> {
        match &self.item {
            VlcLibraryItem::MediaItem(media) => Some(media),
            VlcLibraryItem::Other { .. } => None,
        }
    }

    /// Mirrors `[self.representedItem play]`.
    pub fn play(&mut self, play_queue: &mut VlcPlayQueueController) -> VlcResult<()> {
        self.play_count = self.play_count.saturating_add(1);
        if let Some(media) = self.media_item() {
            play_queue.currently_playing_input_item = media.input_item.clone();
            play_queue.is_playing = true;
            Ok(())
        } else {
            Err(VlcError::NoObj)
        }
    }
}

/// Play queue controller snapshot mirroring `VLCPlayQueueController`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcPlayQueueController {
    pub currently_playing_input_item: Option<VlcInputItem>,
    pub is_playing: bool,
}

impl VlcPlayQueueController {
    pub fn new() -> Self {
        Self::default()
    }
}

/// Registered observer entry in `NotificationCenter`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NotificationObserver {
    pub selector: String,
    pub name: String,
}

/// Lightweight notification center mirroring `NSNotificationCenter`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct NotificationCenter {
    pub observers: Vec<NotificationObserver>,
}

impl NotificationCenter {
    pub fn add_observer(&mut self, selector: impl Into<String>, name: impl Into<String>) {
        let selector = selector.into();
        let name = name.into();
        if !self
            .observers
            .iter()
            .any(|o| o.selector == selector && o.name == name)
        {
            self.observers.push(NotificationObserver { selector, name });
        }
    }

    pub fn observes(&self, name: &str) -> bool {
        self.observers.iter().any(|o| o.name == name)
    }
}

/// Private controller placeholder mirrored from `VLCLibraryController *_libraryController`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcLibraryController {
    pub initialized: bool,
}

/// Pure-Rust representation of `VLCLibrarySongTableCellView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibrarySongTableCellView {
    library_controller: Option<VlcLibraryController>,
    pub tracking_view: VlcTrackingView,
    pub song_name_text_field: TextField,
    pub duration_text_field: TextField,
    pub track_number_text_field: TextField,
    pub play_instantly_button: Button,
    represented_item: Option<VlcLibraryRepresentedItem>,
    pub notification_center: NotificationCenter,
    pub macos_version: MacOsVersion,
    pub reuse_count: u64,
    pub logs: Vec<String>,
}

impl Default for VlcLibrarySongTableCellView {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for VlcLibrarySongTableCellView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VLCLibrarySongTableCellView(track={:?}, song={:?}, duration={:?})",
            self.track_number_text_field.string_value,
            self.song_name_text_field.string_value,
            self.duration_text_field.string_value
        )
    }
}

impl VlcLibrarySongTableCellView {
    /// Creates an uninitialized cell view prior to `awake_from_nib`.
    pub fn new() -> Self {
        Self {
            library_controller: None,
            tracking_view: VlcTrackingView::default(),
            song_name_text_field: TextField::default(),
            duration_text_field: TextField::default(),
            track_number_text_field: TextField::default(),
            play_instantly_button: Button::default(),
            represented_item: None,
            notification_center: NotificationCenter::default(),
            macos_version: MacOsVersion::default(),
            reuse_count: 0,
            logs: Vec::new(),
        }
    }

    /// Creates a cell view with an explicit macOS version for availability checks.
    pub fn with_macos_version(macos_version: MacOsVersion) -> Self {
        let mut cell = Self::new();
        cell.macos_version = macos_version;
        cell
    }

    /// Returns the currently assigned `VLCLibraryRepresentedItem`, if any.
    pub fn represented_item(&self) -> Option<&VlcLibraryRepresentedItem> {
        self.represented_item.as_ref()
    }

    /// Returns the private library controller handle, if configured.
    pub fn library_controller(&self) -> Option<&VlcLibraryController> {
        self.library_controller.as_ref()
    }

    /// Sets the private library controller handle.
    pub fn set_library_controller(&mut self, controller: Option<VlcLibraryController>) {
        self.library_controller = controller;
    }

    /// Ports `-[VLCLibrarySongTableCellView awakeFromNib]`.
    pub fn awake_from_nib(&mut self, play_queue: &VlcPlayQueueController) {
        self.play_instantly_button.target = Some("self".to_string());
        self.play_instantly_button.action = Some("playInstantly:".to_string());

        self.tracking_view.view_to_hide = Some(TrackingOutlet::PlayInstantlyButton);
        self.tracking_view.view_to_show = Some(TrackingOutlet::TrackNumberTextField);

        if self.macos_version.at_least(10, 14) {
            self.play_instantly_button.content_tint_color = Some(VlcColor::VlcAccent);
        } else {
            self.play_instantly_button.content_tint_color = None;
        }

        self.notification_center.add_observer(
            "playStateOrItemChanged:",
            VLC_PLAYER_CURRENT_MEDIA_ITEM_CHANGED,
        );
        self.notification_center
            .add_observer("playStateOrItemChanged:", VLC_PLAYER_STATE_CHANGED);

        self.prepare_for_reuse(play_queue);
    }

    /// Ports `-[VLCLibrarySongTableCellView playStateOrItemChanged:]`.
    pub fn play_state_or_item_changed(
        &mut self,
        _notification_name: Option<&str>,
        play_queue: &VlcPlayQueueController,
    ) {
        let cell_mrl = self
            .represented_item
            .as_ref()
            .and_then(|rep| rep.media_item())
            .map(|media| media.first_media_item())
            .and_then(|media| media.input_item.as_ref())
            .map(|input| input.mrl.as_str());

        let playing_mrl = play_queue
            .currently_playing_input_item
            .as_ref()
            .map(|input| input.mrl.as_str());

        let is_current_item_and_is_playing = match (cell_mrl, playing_mrl) {
            (Some(a), Some(b)) => a == b,
            _ => false,
        };

        let font_to_use = if is_current_item_and_is_playing {
            VlcFont::bold_system_font_of_size(NS_SYSTEM_FONT_SIZE)
        } else {
            VlcFont::system_font_of_size(NS_SYSTEM_FONT_SIZE)
        };

        self.song_name_text_field.font = font_to_use;
        self.duration_text_field.font = font_to_use;
        self.track_number_text_field.font = font_to_use;
    }

    /// Ports `-[VLCLibrarySongTableCellView prepareForReuse]`.
    pub fn prepare_for_reuse(&mut self, play_queue: &VlcPlayQueueController) {
        self.reuse_count = self.reuse_count.saturating_add(1);
        self.song_name_text_field.string_value.clear();
        self.duration_text_field.string_value.clear();
        self.track_number_text_field.string_value.clear();
        self.play_instantly_button.hidden = true;
        self.track_number_text_field.hidden = false;
        self.play_state_or_item_changed(None, play_queue);
    }

    /// Ports `-[VLCLibrarySongTableCellView playInstantly:]`.
    pub fn play_instantly(&mut self, play_queue: &mut VlcPlayQueueController) -> VlcResult<()> {
        match self.represented_item.as_mut() {
            Some(item) => item.play(play_queue),
            None => Err(VlcError::NoObj),
        }
    }

    /// Ports `-[VLCLibrarySongTableCellView setRepresentedItem:]`.
    ///
    /// If `represented_item` is `None`, logs a diagnostic message and leaves the
    /// cell unchanged, matching upstream Objective-C behavior. If `represented_item`
    /// is `Some` but does not wrap a `VlcMediaLibraryMediaItem`, returns
    /// `VlcError::InvalidArg` mirroring the upstream `NSAssert`.
    pub fn set_represented_item(
        &mut self,
        represented_item: Option<VlcLibraryRepresentedItem>,
        play_queue: &VlcPlayQueueController,
    ) -> VlcResult<()> {
        let Some(represented_item) = represented_item else {
            self.logs.push(
                "Represented item is nil, cannot set in song table cell view".to_string(),
            );
            return Ok(());
        };

        let media_item = match represented_item.media_item() {
            Some(media) => media.clone(),
            None => {
                return Err(VlcError::InvalidArg(
                    "Represented item should be a medialibrarymediaitem!".to_string(),
                ));
            }
        };

        self.represented_item = Some(represented_item);
        self.song_name_text_field.string_value = media_item.display_string;
        self.duration_text_field.string_value = media_item.duration_string;

        if media_item.track_number == 0 {
            self.track_number_text_field.string_value = TRACK_NUMBER_UNKNOWN_SYMBOL.to_string();
        } else {
            self.track_number_text_field.string_value = format!("{}", media_item.track_number);
        }

        self.play_state_or_item_changed(None, play_queue);
        Ok(())
    }

    /// Applies mouse-enter / mouse-exit hover transitions configured by `tracking_view`.
    pub fn set_hovered(&mut self, hovered: bool) {
        self.tracking_view.mouse_inside = hovered;
        if let Some(outlet) = self.tracking_view.view_to_hide {
            self.set_outlet_hidden(outlet, !hovered);
        }
        if let Some(outlet) = self.tracking_view.view_to_show {
            self.set_outlet_hidden(outlet, hovered);
        }
    }

    fn set_outlet_hidden(&mut self, outlet: TrackingOutlet, hidden: bool) {
        match outlet {
            TrackingOutlet::PlayInstantlyButton => self.play_instantly_button.hidden = hidden,
            TrackingOutlet::TrackNumberTextField => self.track_number_text_field.hidden = hidden,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn awake_from_nib_wires_controls_observers_and_reuse_state() {
        let queue = VlcPlayQueueController::new();
        let mut cell = VlcLibrarySongTableCellView::with_macos_version(MacOsVersion::new(10, 14));
        cell.awake_from_nib(&queue);

        assert_eq!(cell.play_instantly_button.target.as_deref(), Some("self"));
        assert_eq!(
            cell.play_instantly_button.action.as_deref(),
            Some("playInstantly:")
        );
        assert_eq!(
            cell.tracking_view.view_to_hide,
            Some(TrackingOutlet::PlayInstantlyButton)
        );
        assert_eq!(
            cell.tracking_view.view_to_show,
            Some(TrackingOutlet::TrackNumberTextField)
        );
        assert_eq!(
            cell.play_instantly_button.content_tint_color,
            Some(VlcColor::VlcAccent)
        );
        assert!(cell
            .notification_center
            .observes(VLC_PLAYER_CURRENT_MEDIA_ITEM_CHANGED));
        assert!(cell.notification_center.observes(VLC_PLAYER_STATE_CHANGED));
        assert!(cell.play_instantly_button.hidden);
        assert!(!cell.track_number_text_field.hidden);
        assert_eq!(cell.reuse_count, 1);

        let mut legacy_cell =
            VlcLibrarySongTableCellView::with_macos_version(MacOsVersion::new(10, 13));
        legacy_cell.awake_from_nib(&queue);
        assert_eq!(legacy_cell.play_instantly_button.content_tint_color, None);
    }

    #[test]
    fn set_represented_item_populates_fields_and_handles_zero_and_nil() {
        let queue = VlcPlayQueueController::new();
        let mut cell = VlcLibrarySongTableCellView::new();
        cell.awake_from_nib(&queue);

        // Nil represented item logs and leaves existing fields untouched.
        assert!(cell.set_represented_item(None, &queue).is_ok());
        assert_eq!(cell.logs.len(), 1);
        assert!(cell.represented_item().is_none());

        // Track number 0 displays em-dash placeholder.
        let zero_track = VlcMediaLibraryMediaItem::new(
            "Intro",
            0,
            vlc_tick_from_sec(95),
            "file:///music/intro.flac",
        );
        cell.set_represented_item(
            Some(VlcLibraryRepresentedItem::from_media_item(zero_track)),
            &queue,
        )
        .expect("media item should set");
        assert_eq!(cell.song_name_text_field.string_value, "Intro");
        assert_eq!(cell.duration_text_field.string_value, "01:35");
        assert_eq!(
            cell.track_number_text_field.string_value,
            TRACK_NUMBER_UNKNOWN_SYMBOL
        );

        // Positive track number formats as decimal string.
        let numbered = VlcMediaLibraryMediaItem::new(
            "Finale",
            12,
            vlc_tick_from_sec(245),
            "file:///music/finale.flac",
        );
        cell.set_represented_item(
            Some(VlcLibraryRepresentedItem::from_media_item(numbered)),
            &queue,
        )
        .expect("media item should set");
        assert_eq!(cell.song_name_text_field.string_value, "Finale");
        assert_eq!(cell.duration_text_field.string_value, "04:05");
        assert_eq!(cell.track_number_text_field.string_value, "12");

        // Non-media represented item fails validation (NSAssert parity).
        let non_media = VlcLibraryRepresentedItem {
            item: VlcLibraryItem::Other {
                identifier: "album-1".to_string(),
            },
            play_count: 0,
        };
        assert!(matches!(
            cell.set_represented_item(Some(non_media), &queue),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn play_state_updates_font_weight_and_play_instantly_triggers_playback() {
        let mut queue = VlcPlayQueueController::new();
        let mut cell = VlcLibrarySongTableCellView::new();
        cell.awake_from_nib(&queue);

        let song = VlcMediaLibraryMediaItem::new(
            "Track One",
            1,
            vlc_tick_from_sec(180),
            "file:///music/track1.mp3",
        );
        cell.set_represented_item(
            Some(VlcLibraryRepresentedItem::from_media_item(song)),
            &queue,
        )
        .expect("media item should set");

        assert_eq!(cell.song_name_text_field.font.weight, FontWeight::Regular);
        assert_eq!(cell.duration_text_field.font.weight, FontWeight::Regular);
        assert_eq!(
            cell.track_number_text_field.font.weight,
            FontWeight::Regular
        );

        cell.play_instantly(&mut queue)
            .expect("play_instantly should update queue");
        assert!(queue.is_playing);
        assert_eq!(
            queue
                .currently_playing_input_item
                .as_ref()
                .map(|i| i.mrl.as_str()),
            Some("file:///music/track1.mp3")
        );
        assert_eq!(cell.represented_item().map(|r| r.play_count), Some(1));

        cell.play_state_or_item_changed(Some(VLC_PLAYER_CURRENT_MEDIA_ITEM_CHANGED), &queue);
        assert_eq!(cell.song_name_text_field.font.weight, FontWeight::Bold);
        assert_eq!(cell.duration_text_field.font.weight, FontWeight::Bold);
        assert_eq!(cell.track_number_text_field.font.weight, FontWeight::Bold);

        // Switching to a different track reverts fonts back to Regular.
        queue.currently_playing_input_item = Some(VlcInputItem::new("file:///music/other.mp3"));
        cell.play_state_or_item_changed(Some(VLC_PLAYER_STATE_CHANGED), &queue);
        assert_eq!(cell.song_name_text_field.font.weight, FontWeight::Regular);
    }

    #[test]
    fn prepare_for_reuse_and_hover_toggle_outlets_cleanly() {
        let queue = VlcPlayQueueController::new();
        let mut cell = VlcLibrarySongTableCellView::new();
        cell.awake_from_nib(&queue);

        cell.set_hovered(true);
        assert!(!cell.play_instantly_button.hidden);
        assert!(cell.track_number_text_field.hidden);

        cell.prepare_for_reuse(&queue);
        assert!(cell.song_name_text_field.string_value.is_empty());
        assert!(cell.duration_text_field.string_value.is_empty());
        assert!(cell.track_number_text_field.string_value.is_empty());
        assert!(cell.play_instantly_button.hidden);
        assert!(!cell.track_number_text_field.hidden);
        assert_eq!(
            VLC_AUDIO_LIBRARY_SONG_CELL_IDENTIFIER,
            "VLCAudioLibrarySongCellIdentifier"
        );
    }
}
