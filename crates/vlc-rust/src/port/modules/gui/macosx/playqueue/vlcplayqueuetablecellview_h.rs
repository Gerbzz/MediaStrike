//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/playqueue/VLCPlayQueueTableCellView.h`.
//!
//! Upstream source: `modules/gui/macosx/playqueue/VLCPlayQueueTableCellView.h`
//! Copyright (C) 2019 VLC authors and VideoLAN
//! Authors: Felix Paul Kühne <fkuehne # videolan -dot- org>
//!
//! Preserves upstream GPL-2.0-or-later / LGPL-2.1-or-later provenance.
//!
//! Declares the `VLCPlayQueueTableCellView` table-cell interface, its exported
//! user-defaults and notification keys, and safe pure-Rust representations of
//! the referenced Cocoa / VLC play-queue view properties.

use crate::prelude::*;

/// User-defaults key controlling whether track numbers are prepended to titles
/// in the play queue (`VLCDisplayTrackNumberPlayQueueKey`).
pub const VLC_DISPLAY_TRACK_NUMBER_PLAY_QUEUE_KEY: &str = "VLCDisplayTrackNumberPlayQueueKey";

/// Notification name posted when the play-queue track-number display setting
/// changes (`VLCDisplayTrackNumberPlayQueueSettingChanged`).
pub const VLC_DISPLAY_TRACK_NUMBER_PLAY_QUEUE_SETTING_CHANGED: &str =
    "VLCDisplayTrackNumberPlayQueueSettingChanged";

/// Content gravity modes mirroring `VLCImageViewContentGravity`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VLCImageViewContentGravity {
    #[default]
    Center,
    Top,
    Bottom,
    Left,
    Right,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Resize,
    ResizeAspect,
    ResizeAspectFill,
}

/// Safe pure-Rust representation of `VLCImageView` (`@interface VLCImageView : NSImageView`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VLCImageView {
    pub image: Option<String>,
    pub content_gravity: VLCImageViewContentGravity,
    pub crops_images_to_rounded_corners: bool,
    pub circular_artwork: bool,
    pub hidden: bool,
}

impl VLCImageView {
    /// Creates a new visible `VLCImageView` with default gravity and no image.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the image URI/identifier and an optional placeholder when none is loaded.
    pub fn set_image_url(&mut self, url: &str, placeholder: Option<&str>) {
        if url.is_empty() {
            self.image = placeholder.map(ToOwned::to_owned);
        } else {
            self.image = Some(url.to_owned());
        }
    }
}

/// Font sizing and weight roles used by `VLCPlayQueueTableCellView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CellFontStyle {
    #[default]
    SystemRegular,
    SystemBold,
    SmallSystemRegular,
    SmallSystemBold,
}

/// Semantic text color roles mirroring `NSColor.labelColor` / `secondaryLabelColor`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CellTextColor {
    #[default]
    Label,
    SecondaryLabel,
}

/// Safe pure-Rust representation of AppKit's `NSTextField` outlet state.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct NsTextField {
    pub string_value: String,
    pub hidden: bool,
    pub font: CellFontStyle,
    pub text_color: CellTextColor,
}

impl NsTextField {
    /// Creates an empty, visible `NsTextField` with default font and label color.
    pub fn new() -> Self {
        Self::default()
    }
}

/// Safe pure-Rust snapshot of `@class VLCPlayQueueItem` consumed by `VLCPlayQueueTableCellView`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VLCPlayQueueItem {
    pub unique_id: u64,
    pub title: String,
    pub library_title: Option<String>,
    pub input_title: Option<String>,
    pub track_number: Option<String>,
    pub artist_name: Option<String>,
    pub album_name: Option<String>,
    pub duration: VlcTick,
    pub artwork_url: Option<String>,
}

impl VLCPlayQueueItem {
    /// Creates a new `VLCPlayQueueItem` with the given unique ID, title, and duration.
    pub fn new(unique_id: u64, title: impl Into<String>, duration: VlcTick) -> Self {
        Self {
            unique_id,
            title: title.into(),
            library_title: None,
            input_title: None,
            track_number: None,
            artist_name: None,
            album_name: None,
            duration,
            artwork_url: None,
        }
    }
}

/// Pure-Rust port of `@interface VLCPlayQueueTableCellView : NSTableCellView`.
///
/// Holds all properties and IBOutlet equivalents declared in
/// `VLCPlayQueueTableCellView.h`, along with deterministic representation,
/// font, color, and reuse-preparation state transitions.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VLCPlayQueueTableCellView {
    pub represented_play_queue_item: Option<VLCPlayQueueItem>,
    pub represents_current_play_queue_item: bool,

    pub artist_text_field: NsTextField,
    pub secondary_media_title_text_field: NsTextField,
    pub media_title_text_field: NsTextField,
    pub duration_text_field: NsTextField,
    pub media_image_view: VLCImageView,
    pub audio_media_type_indicator: NsTextField,
    pub audio_artwork_image_view: VLCImageView,

    display_track_number: bool,
}

impl VLCPlayQueueTableCellView {
    /// Creates a new `VLCPlayQueueTableCellView` in its initial default state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns whether track numbers are prepended to valid titles.
    pub fn display_track_number(&self) -> bool {
        self.display_track_number
    }

    /// Updates the `VLCDisplayTrackNumberPlayQueueKey` preference and refreshes
    /// the cell representation, mirroring the notification observer callback.
    pub fn set_display_track_number(&mut self, display_track_number: bool) {
        self.display_track_number = display_track_number;
        self.update_representation();
    }

    /// Handles a notification by name (such as
    /// [`VLC_DISPLAY_TRACK_NUMBER_PLAY_QUEUE_SETTING_CHANGED`]).
    ///
    /// Returns `true` if the notification triggered a representation update.
    pub fn handle_notification(&mut self, notification_name: &str) -> bool {
        if notification_name == VLC_DISPLAY_TRACK_NUMBER_PLAY_QUEUE_SETTING_CHANGED {
            self.update_representation();
            true
        } else {
            false
        }
    }

    /// Equivalent to `-[VLCPlayQueueTableCellView prepareForReuse]`.
    ///
    /// Refreshes fonts and colors and clears any previously loaded artwork/media images.
    pub fn prepare_for_reuse(&mut self) {
        self.update_fonts();
        self.update_coloured_elements();
        self.audio_artwork_image_view.image = None;
        self.media_image_view.image = None;
    }

    /// Equivalent to `-[VLCPlayQueueTableCellView setRepresentsCurrentPlayQueueItem:]`.
    pub fn set_represents_current_play_queue_item(&mut self, represents_current: bool) {
        self.represents_current_play_queue_item = represents_current;
        self.update_fonts();
        self.update_coloured_elements();
    }

    /// Equivalent to `-[VLCPlayQueueTableCellView setRepresentedPlayQueueItem:]`.
    pub fn set_represented_play_queue_item(&mut self, item: Option<VLCPlayQueueItem>) {
        self.represented_play_queue_item = item;
        self.update_representation();
    }

    /// Applies an asynchronously resolved thumbnail for `item_unique_id` only if
    /// it still matches the currently represented play-queue item.
    pub fn apply_thumbnail(&mut self, item_unique_id: u64, thumbnail: Option<String>) -> bool {
        let matches = self
            .represented_play_queue_item
            .as_ref()
            .is_some_and(|item| item.unique_id == item_unique_id);
        if !matches {
            return false;
        }
        self.audio_artwork_image_view.image = thumbnail.clone();
        self.media_image_view.image = thumbnail;
        true
    }

    /// Updates text field fonts according to `represents_current_play_queue_item`.
    pub fn update_fonts(&mut self) {
        let displayed_font = if self.represents_current_play_queue_item {
            CellFontStyle::SystemBold
        } else {
            CellFontStyle::SystemRegular
        };
        let subline_font = if self.represents_current_play_queue_item {
            CellFontStyle::SmallSystemBold
        } else {
            CellFontStyle::SmallSystemRegular
        };

        self.media_title_text_field.font = displayed_font;
        self.secondary_media_title_text_field.font = displayed_font;
        self.duration_text_field.font = displayed_font;
        self.artist_text_field.font = subline_font;
    }

    /// Updates semantic colors according to `represents_current_play_queue_item`.
    pub fn update_coloured_elements(&mut self) {
        self.audio_media_type_indicator.text_color = if self.represents_current_play_queue_item {
            CellTextColor::Label
        } else {
            CellTextColor::SecondaryLabel
        };
    }

    /// Recomputes title, artist/album detail line, audio/video outlet visibility,
    /// image content gravity, and formatted duration from `represented_play_queue_item`.
    pub fn update_representation(&mut self) {
        self.audio_artwork_image_view.content_gravity = VLCImageViewContentGravity::ResizeAspect;
        self.media_image_view.content_gravity = VLCImageViewContentGravity::ResizeAspect;

        let Some(item) = self.represented_play_queue_item.as_ref() else {
            self.media_title_text_field.string_value.clear();
            self.secondary_media_title_text_field.string_value.clear();
            self.artist_text_field.string_value.clear();
            self.duration_text_field.string_value.clear();
            self.media_title_text_field.hidden = false;
            self.secondary_media_title_text_field.hidden = true;
            self.artist_text_field.hidden = true;
            self.audio_media_type_indicator.hidden = true;
            self.audio_artwork_image_view.hidden = true;
            self.media_image_view.hidden = false;
            self.audio_artwork_image_view.image = None;
            self.media_image_view.image = None;
            return;
        };

        let valid_artist = item.artist_name.as_deref().is_some_and(|s| !s.is_empty());
        let valid_album = item.album_name.as_deref().is_some_and(|s| !s.is_empty());

        let library_title = item.library_title.as_deref().filter(|s| !s.is_empty());
        let input_title = item.input_title.as_deref().filter(|s| !s.is_empty());
        let valid_title_string = library_title.is_some() || input_title.is_some();

        let base_title = library_title.or(input_title).unwrap_or(&item.title);
        let play_title = if valid_title_string && self.display_track_number {
            if let Some(track) = item
                .track_number
                .as_deref()
                .filter(|t| !t.is_empty() && *t != "0")
            {
                format!("{track} · {base_title}")
            } else {
                base_title.to_owned()
            }
        } else {
            base_title.to_owned()
        };

        let song_detail_string = match (valid_artist, valid_album) {
            (true, true) => format!(
                "{} · {}",
                item.artist_name.as_deref().unwrap_or_default(),
                item.album_name.as_deref().unwrap_or_default()
            ),
            (true, false) => item.artist_name.as_deref().unwrap_or_default().to_owned(),
            _ => String::new(),
        };

        if !song_detail_string.is_empty() {
            self.media_title_text_field.hidden = true;
            self.secondary_media_title_text_field.hidden = false;
            self.artist_text_field.hidden = false;
            self.secondary_media_title_text_field.string_value = play_title;
            self.artist_text_field.string_value = song_detail_string;
            self.audio_media_type_indicator.hidden = false;
            self.audio_artwork_image_view.hidden = false;
            self.media_image_view.hidden = true;
        } else {
            self.media_title_text_field.hidden = false;
            self.secondary_media_title_text_field.hidden = true;
            self.artist_text_field.hidden = true;
            self.media_title_text_field.string_value = play_title;
            self.audio_media_type_indicator.hidden = true;
            self.audio_artwork_image_view.hidden = true;
            self.media_image_view.hidden = false;
        }

        self.audio_artwork_image_view.image = item.artwork_url.clone();
        self.media_image_view.image = item.artwork_url.clone();
        self.duration_text_field.string_value = format_duration_from_ticks(item.duration);
    }
}

/// Formats a `VlcTick` duration in `MM:SS` or `HH:MM:SS` form, mirroring
/// `[NSString stringWithTimeFromTicks:]` for play-queue duration labels.
pub fn format_duration_from_ticks(ticks: VlcTick) -> String {
    if ticks <= VLC_TICK_INVALID {
        return "--:--".to_owned();
    }
    let total_secs = sec_from_vlc_tick(ticks);
    let hours = total_secs / 3600;
    let minutes = (total_secs % 3600) / 60;
    let seconds = total_secs % 60;
    if hours > 0 {
        format!("{hours:02}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exported_keys_match_upstream_constants() {
        assert_eq!(
            VLC_DISPLAY_TRACK_NUMBER_PLAY_QUEUE_KEY,
            "VLCDisplayTrackNumberPlayQueueKey"
        );
        assert_eq!(
            VLC_DISPLAY_TRACK_NUMBER_PLAY_QUEUE_SETTING_CHANGED,
            "VLCDisplayTrackNumberPlayQueueSettingChanged"
        );
    }

    #[test]
    fn current_item_state_updates_fonts_and_colors() {
        let mut cell = VLCPlayQueueTableCellView::new();
        assert_eq!(cell.media_title_text_field.font, CellFontStyle::SystemRegular);
        assert_eq!(cell.artist_text_field.font, CellFontStyle::SystemRegular);

        cell.set_represents_current_play_queue_item(true);
        assert_eq!(cell.media_title_text_field.font, CellFontStyle::SystemBold);
        assert_eq!(
            cell.secondary_media_title_text_field.font,
            CellFontStyle::SystemBold
        );
        assert_eq!(cell.duration_text_field.font, CellFontStyle::SystemBold);
        assert_eq!(cell.artist_text_field.font, CellFontStyle::SmallSystemBold);
        assert_eq!(
            cell.audio_media_type_indicator.text_color,
            CellTextColor::Label
        );

        cell.set_represents_current_play_queue_item(false);
        assert_eq!(cell.media_title_text_field.font, CellFontStyle::SystemRegular);
        assert_eq!(
            cell.artist_text_field.font,
            CellFontStyle::SmallSystemRegular
        );
        assert_eq!(
            cell.audio_media_type_indicator.text_color,
            CellTextColor::SecondaryLabel
        );
    }

    #[test]
    fn audio_item_displays_detail_line_and_optional_track_number() {
        let mut cell = VLCPlayQueueTableCellView::new();
        let mut item = VLCPlayQueueItem::new(42, "Fallback Title", vlc_tick_from_sec(185));
        item.input_title = Some("Opening Theme".to_owned());
        item.track_number = Some("03".to_owned());
        item.artist_name = Some("Composer".to_owned());
        item.album_name = Some("Soundtrack".to_owned());
        item.artwork_url = Some("file:///cover.png".to_owned());

        cell.set_represented_play_queue_item(Some(item));
        assert!(cell.media_title_text_field.hidden);
        assert!(!cell.secondary_media_title_text_field.hidden);
        assert!(!cell.artist_text_field.hidden);
        assert!(!cell.audio_media_type_indicator.hidden);
        assert!(!cell.audio_artwork_image_view.hidden);
        assert!(cell.media_image_view.hidden);
        assert_eq!(
            cell.secondary_media_title_text_field.string_value,
            "Opening Theme"
        );
        assert_eq!(cell.artist_text_field.string_value, "Composer · Soundtrack");
        assert_eq!(cell.duration_text_field.string_value, "03:05");
        assert_eq!(
            cell.audio_artwork_image_view.content_gravity,
            VLCImageViewContentGravity::ResizeAspect
        );

        cell.set_display_track_number(true);
        assert_eq!(
            cell.secondary_media_title_text_field.string_value,
            "03 · Opening Theme"
        );
        assert!(cell.handle_notification(VLC_DISPLAY_TRACK_NUMBER_PLAY_QUEUE_SETTING_CHANGED));
        assert!(!cell.handle_notification("UnrelatedNotification"));
    }

    #[test]
    fn video_item_and_prepare_for_reuse_clear_images() {
        let mut cell = VLCPlayQueueTableCellView::new();
        let mut item = VLCPlayQueueItem::new(7, "Big Buck Bunny", vlc_tick_from_sec(3661));
        item.artwork_url = Some("file:///frame.jpg".to_owned());

        cell.set_represented_play_queue_item(Some(item));
        assert!(!cell.media_title_text_field.hidden);
        assert!(cell.secondary_media_title_text_field.hidden);
        assert!(cell.artist_text_field.hidden);
        assert!(cell.audio_artwork_image_view.hidden);
        assert!(!cell.media_image_view.hidden);
        assert_eq!(cell.media_title_text_field.string_value, "Big Buck Bunny");
        assert_eq!(cell.duration_text_field.string_value, "01:01:01");

        // Stale thumbnail completion for a different item ID is ignored.
        assert!(!cell.apply_thumbnail(999, Some("file:///stale.jpg".to_owned())));
        assert_eq!(cell.media_image_view.image.as_deref(), Some("file:///frame.jpg"));

        // Matching item ID updates both image views, and prepare_for_reuse clears them.
        assert!(cell.apply_thumbnail(7, Some("file:///thumb.jpg".to_owned())));
        assert_eq!(cell.media_image_view.image.as_deref(), Some("file:///thumb.jpg"));
        cell.prepare_for_reuse();
        assert_eq!(cell.media_image_view.image, None);
        assert_eq!(cell.audio_artwork_image_view.image, None);
    }
}
