//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/playqueue/VLCPlayQueueTableCellView.m`
//! (and its paired interface declarations in `VLCPlayQueueTableCellView.h`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/playqueue/VLCPlayQueueTableCellView.m`
//! - Copyright (C) 2019 VLC authors and VideoLAN (Felix Paul Kühne)
//! - License: GPL-2.0-or-later (upstream VLC provenance: LGPL-2.1-or-later / GPL-2.0-or-later)

use crate::prelude::*;

/// User-defaults key controlling whether track numbers are prefixed to play queue titles.
pub const VLC_DISPLAY_TRACK_NUMBER_PLAY_QUEUE_KEY: &str = "VLCDisplayTrackNumberPlayQueueKey";

/// Notification name emitted when the play-queue track-number display setting changes.
pub const VLC_DISPLAY_TRACK_NUMBER_PLAY_QUEUE_SETTING_CHANGED: &str =
    "VLCDisplayTrackNumberPlayQueueSettingChanged";

/// Logical font size buckets mirroring `NSFont.systemFontSize` and `NSFont.smallSystemFontSize`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CellFontSize {
    #[default]
    System,
    SmallSystem,
}

/// Logical font weight mirroring regular vs. bold system font selection.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CellFontWeight {
    #[default]
    Regular,
    Bold,
}

/// Font configuration applied to table cell text fields.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CellFont {
    pub size: CellFontSize,
    pub weight: CellFontWeight,
}

impl CellFont {
    pub const fn system(bold: bool) -> Self {
        Self {
            size: CellFontSize::System,
            weight: if bold {
                CellFontWeight::Bold
            } else {
                CellFontWeight::Regular
            },
        }
    }

    pub const fn small_system(bold: bool) -> Self {
        Self {
            size: CellFontSize::SmallSystem,
            weight: if bold {
                CellFontWeight::Bold
            } else {
                CellFontWeight::Regular
            },
        }
    }
}

/// Semantic label color mirroring `NSColor.labelColor` / `NSColor.secondaryLabelColor`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CellColor {
    #[default]
    SecondaryLabel,
    Label,
}

/// Content gravity mirroring `VLCImageViewContentGravity`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcImageViewContentGravity {
    #[default]
    ResizeAspect,
    ResizeAspectFill,
    Resize,
    Center,
}

/// Lightweight image payload stored in an image view outlet.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct CellImage {
    pub key: String,
    pub width: u32,
    pub height: u32,
}

impl CellImage {
    pub fn new(key: impl Into<String>, width: u32, height: u32) -> Self {
        Self {
            key: key.into(),
            width,
            height,
        }
    }
}

/// State model for an `NSTextField` outlet on `VLCPlayQueueTableCellView`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TextFieldState {
    pub string_value: String,
    pub hidden: bool,
    pub font: CellFont,
    pub text_color: CellColor,
}

impl Default for TextFieldState {
    fn default() -> Self {
        Self {
            string_value: String::new(),
            hidden: false,
            font: CellFont::default(),
            text_color: CellColor::Label,
        }
    }
}

/// State model for a `VLCImageView` outlet on `VLCPlayQueueTableCellView`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ImageViewState {
    pub image: Option<CellImage>,
    pub hidden: bool,
    pub content_gravity: VlcImageViewContentGravity,
}

impl Default for ImageViewState {
    fn default() -> Self {
        Self {
            image: None,
            hidden: false,
            content_gravity: VlcImageViewContentGravity::ResizeAspect,
        }
    }
}

/// Input-item metadata referenced by `VLCPlayQueueTableCellView::updateRepresentation`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcPlayQueueInputItem {
    pub title: Option<String>,
    pub track_number: Option<String>,
}

/// Media-library metadata referenced by `VLCPlayQueueTableCellView::updateRepresentation`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcPlayQueueMediaLibraryItem {
    pub title: Option<String>,
}

/// Play-queue item model mirroring the properties read from `VLCPlayQueueItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlayQueueItem {
    pub unique_id: u64,
    pub title: String,
    pub duration: VlcTick,
    pub artist_name: Option<String>,
    pub album_name: Option<String>,
    pub input_item: Option<VlcPlayQueueInputItem>,
    pub media_library_item: Option<VlcPlayQueueMediaLibraryItem>,
}

impl VlcPlayQueueItem {
    pub fn new(unique_id: u64, title: impl Into<String>, duration: VlcTick) -> Self {
        Self {
            unique_id,
            title: title.into(),
            duration,
            artist_name: None,
            album_name: None,
            input_item: None,
            media_library_item: None,
        }
    }
}

/// Formats `vlc_tick_t` matching VLC's `vlc_tick_to_str` / `+[NSString stringWithTimeFromTicks:]`:
/// `h:mm:ss` when `hours > 0`, otherwise `mm:ss`, prefixed with `-` when negative.
pub fn string_with_time_from_ticks(ticks: VlcTick) -> String {
    if ticks < 0 {
        let abs_ticks = ticks.unsigned_abs();
        let formatted = format_unsigned_ticks(abs_ticks);
        return format!("-{formatted}");
    }
    format_unsigned_ticks(ticks as u64)
}

fn format_unsigned_ticks(abs_ticks: u64) -> String {
    let freq = CLOCK_FREQ as u64;
    let total_seconds = abs_ticks / freq;
    let seconds = total_seconds % 60;
    let total_minutes = total_seconds / 60;
    let minutes = total_minutes % 60;
    let hours = total_minutes / 60;

    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

/// Pure-Rust representation of `VLCPlayQueueTableCellView`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlayQueueTableCellView {
    pub represented_play_queue_item: Option<VlcPlayQueueItem>,
    pub represents_current_play_queue_item: bool,

    pub artist_text_field: TextFieldState,
    pub secondary_media_title_text_field: TextFieldState,
    pub media_title_text_field: TextFieldState,
    pub duration_text_field: TextFieldState,
    pub media_image_view: ImageViewState,
    pub audio_media_type_indicator: TextFieldState,
    pub audio_artwork_image_view: ImageViewState,

    display_track_number_play_queue: bool,
    observing_setting_changes: bool,
}

impl Default for VlcPlayQueueTableCellView {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for VlcPlayQueueTableCellView {
    fn drop(&mut self) {
        self.dealloc();
    }
}

impl VlcPlayQueueTableCellView {
    /// Creates a new `VlcPlayQueueTableCellView` with default outlet states.
    pub fn new() -> Self {
        Self {
            represented_play_queue_item: None,
            represents_current_play_queue_item: false,
            artist_text_field: TextFieldState::default(),
            secondary_media_title_text_field: TextFieldState::default(),
            media_title_text_field: TextFieldState::default(),
            duration_text_field: TextFieldState::default(),
            media_image_view: ImageViewState::default(),
            audio_media_type_indicator: TextFieldState::default(),
            audio_artwork_image_view: ImageViewState::default(),
            display_track_number_play_queue: false,
            observing_setting_changes: false,
        }
    }

    /// Mirrors `- (void)dealloc`: unregisters notification observation.
    pub fn dealloc(&mut self) {
        self.observing_setting_changes = false;
    }

    /// Mirrors `- (void)awakeFromNib`: subscribes to `VLCDisplayTrackNumberPlayQueueSettingChanged`.
    pub fn awake_from_nib(&mut self) {
        self.observing_setting_changes = true;
    }

    /// Returns whether the cell is currently registered for setting-change notifications.
    pub fn is_observing_setting_changes(&self) -> bool {
        self.observing_setting_changes
    }

    /// Returns the current `VLCDisplayTrackNumberPlayQueueKey` preference cached by this view.
    pub fn display_track_number_play_queue(&self) -> bool {
        self.display_track_number_play_queue
    }

    /// Updates the `VLCDisplayTrackNumberPlayQueueKey` preference value.
    /// If the cell is observing setting notifications, refreshes the representation immediately.
    pub fn set_display_track_number_play_queue(&mut self, enabled: bool) {
        self.display_track_number_play_queue = enabled;
        if self.observing_setting_changes {
            self.update_representation();
        }
    }

    /// Delivers a notification (e.g. `VLC_DISPLAY_TRACK_NUMBER_PLAY_QUEUE_SETTING_CHANGED`)
    /// if the view has called `awake_from_nib` and has not been deallocated.
    pub fn handle_notification(&mut self, name: &str, display_track_number: bool) -> bool {
        if !self.observing_setting_changes {
            return false;
        }
        if name == VLC_DISPLAY_TRACK_NUMBER_PLAY_QUEUE_SETTING_CHANGED {
            self.display_track_number_play_queue = display_track_number;
            self.update_representation();
            return true;
        }
        false
    }

    /// Mirrors `- (void)prepareForReuse`.
    pub fn prepare_for_reuse(&mut self) {
        self.update_fonts();
        self.update_coloured_elements();
        self.audio_artwork_image_view.image = None;
        self.media_image_view.image = None;
    }

    /// Mirrors `- (void)setRepresentsCurrentPlayQueueItem:`.
    pub fn set_represents_current_play_queue_item(&mut self, represents_current: bool) {
        self.represents_current_play_queue_item = represents_current;
        self.update_fonts();
        self.update_coloured_elements();
    }

    /// Mirrors `- (void)updateFonts`.
    pub fn update_fonts(&mut self) {
        let displayed_font = CellFont::system(self.represents_current_play_queue_item);
        let subline_displayed_font =
            CellFont::small_system(self.represents_current_play_queue_item);

        self.media_title_text_field.font = displayed_font;
        self.secondary_media_title_text_field.font = displayed_font;
        self.duration_text_field.font = displayed_font;
        self.artist_text_field.font = subline_displayed_font;
    }

    /// Mirrors `- (void)updateColouredElements`.
    pub fn update_coloured_elements(&mut self) {
        self.audio_media_type_indicator.text_color = if self.represents_current_play_queue_item {
            CellColor::Label
        } else {
            CellColor::SecondaryLabel
        };
    }

    /// Mirrors `- (void)setRepresentedPlayQueueItem:`.
    pub fn set_represented_play_queue_item(&mut self, item: Option<VlcPlayQueueItem>) {
        self.represented_play_queue_item = item;
        self.update_representation();
    }

    /// Mirrors the asynchronous completion block of
    /// `[VLCLibraryImageCache thumbnailForPlayQueueItem:item withCompletion:]`.
    /// Ignores stale thumbnails whose `item_unique_id` no longer matches `represented_play_queue_item`.
    pub fn apply_thumbnail_completion(
        &mut self,
        item_unique_id: u64,
        thumbnail: Option<CellImage>,
    ) -> bool {
        let Some(current) = &self.represented_play_queue_item else {
            return false;
        };
        if current.unique_id != item_unique_id {
            return false;
        }
        self.audio_artwork_image_view.image = thumbnail.clone();
        self.media_image_view.image = thumbnail;
        true
    }

    /// Mirrors `- (void)updateRepresentation`.
    pub fn update_representation(&mut self) {
        self.audio_artwork_image_view.content_gravity = VlcImageViewContentGravity::ResizeAspect;
        self.media_image_view.content_gravity = VlcImageViewContentGravity::ResizeAspect;

        let Some(item) = self.represented_play_queue_item.as_ref() else {
            self.media_title_text_field.hidden = false;
            self.secondary_media_title_text_field.hidden = true;
            self.artist_text_field.hidden = true;
            self.media_title_text_field.string_value.clear();
            self.audio_media_type_indicator.hidden = true;

            self.audio_artwork_image_view.hidden = true;
            self.media_image_view.hidden = false;
            self.duration_text_field.string_value = string_with_time_from_ticks(0);
            return;
        };

        let valid_artist_string = item
            .artist_name
            .as_deref()
            .is_some_and(|name| !name.is_empty());
        let valid_album_string = item
            .album_name
            .as_deref()
            .is_some_and(|album| !album.is_empty());

        let library_title = item
            .media_library_item
            .as_ref()
            .and_then(|media_item| media_item.title.as_deref());
        let input_title = item
            .input_item
            .as_ref()
            .and_then(|input_item| input_item.title.as_deref());
        let valid_title_string = library_title.is_some_and(|title| !title.is_empty())
            || input_title.is_some_and(|title| !title.is_empty());

        let mut play_title = match library_title {
            Some(title) if !title.is_empty() => title.to_string(),
            _ => match input_title {
                Some(title) => title.to_string(),
                None => item.title.clone(),
            },
        };

        if valid_title_string && self.display_track_number_play_queue {
            if let Some(track_number) = item
                .input_item
                .as_ref()
                .and_then(|input_item| input_item.track_number.as_deref())
            {
                if !track_number.is_empty() && track_number != "0" {
                    play_title = format!("{track_number} · {play_title}");
                }
            }
        }

        let song_detail_string = if valid_artist_string && valid_album_string {
            let artist = item.artist_name.as_deref().unwrap_or_default();
            let album = item.album_name.as_deref().unwrap_or_default();
            format!("{artist} · {album}")
        } else if valid_artist_string {
            item.artist_name.clone().unwrap_or_default()
        } else {
            String::new()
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

        self.duration_text_field.string_value = string_with_time_from_ticks(item.duration);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_item_styling_and_prepare_for_reuse() {
        let mut cell = VlcPlayQueueTableCellView::new();
        cell.audio_artwork_image_view.image = Some(CellImage::new("art", 128, 128));
        cell.media_image_view.image = Some(CellImage::new("thumb", 128, 128));

        cell.set_represents_current_play_queue_item(true);
        assert_eq!(cell.media_title_text_field.font, CellFont::system(true));
        assert_eq!(
            cell.secondary_media_title_text_field.font,
            CellFont::system(true)
        );
        assert_eq!(cell.duration_text_field.font, CellFont::system(true));
        assert_eq!(cell.artist_text_field.font, CellFont::small_system(true));
        assert_eq!(cell.audio_media_type_indicator.text_color, CellColor::Label);

        cell.set_represents_current_play_queue_item(false);
        cell.prepare_for_reuse();
        assert_eq!(cell.media_title_text_field.font, CellFont::system(false));
        assert_eq!(cell.artist_text_field.font, CellFont::small_system(false));
        assert_eq!(
            cell.audio_media_type_indicator.text_color,
            CellColor::SecondaryLabel
        );
        assert_eq!(cell.audio_artwork_image_view.image, None);
        assert_eq!(cell.media_image_view.image, None);
    }

    #[test]
    fn audio_item_layout_track_number_and_setting_notification() {
        let mut cell = VlcPlayQueueTableCellView::new();
        cell.awake_from_nib();
        assert!(cell.is_observing_setting_changes());

        let mut item = VlcPlayQueueItem::new(42, "Fallback Title", vlc_tick_from_sec(215));
        item.artist_name = Some("Daft Punk".to_string());
        item.album_name = Some("Discovery".to_string());
        item.media_library_item = Some(VlcPlayQueueMediaLibraryItem {
            title: Some("Digital Love".to_string()),
        });
        item.input_item = Some(VlcPlayQueueInputItem {
            title: Some("Input Title".to_string()),
            track_number: Some("3".to_string()),
        });

        cell.set_represented_play_queue_item(Some(item));
        assert!(cell.media_title_text_field.hidden);
        assert!(!cell.secondary_media_title_text_field.hidden);
        assert!(!cell.artist_text_field.hidden);
        assert!(!cell.audio_media_type_indicator.hidden);
        assert!(!cell.audio_artwork_image_view.hidden);
        assert!(cell.media_image_view.hidden);
        assert_eq!(
            cell.secondary_media_title_text_field.string_value,
            "Digital Love"
        );
        assert_eq!(cell.artist_text_field.string_value, "Daft Punk · Discovery");
        assert_eq!(cell.duration_text_field.string_value, "03:35");

        assert!(cell.handle_notification(VLC_DISPLAY_TRACK_NUMBER_PLAY_QUEUE_SETTING_CHANGED, true));
        assert_eq!(
            cell.secondary_media_title_text_field.string_value,
            "3 · Digital Love"
        );

        cell.dealloc();
        assert!(!cell.is_observing_setting_changes());
        assert!(!cell.handle_notification(VLC_DISPLAY_TRACK_NUMBER_PLAY_QUEUE_SETTING_CHANGED, false));
    }

    #[test]
    fn video_fallback_zero_track_number_and_stale_thumbnail_guard() {
        let mut cell = VlcPlayQueueTableCellView::new();
        cell.awake_from_nib();
        cell.set_display_track_number_play_queue(true);

        let mut item = VlcPlayQueueItem::new(7, "Big Buck Bunny", vlc_tick_from_sec(3661));
        item.input_item = Some(VlcPlayQueueInputItem {
            title: Some("Big Buck Bunny".to_string()),
            track_number: Some("0".to_string()),
        });

        cell.set_represented_play_queue_item(Some(item));
        assert!(!cell.media_title_text_field.hidden);
        assert!(cell.secondary_media_title_text_field.hidden);
        assert!(cell.artist_text_field.hidden);
        assert!(cell.audio_media_type_indicator.hidden);
        assert!(cell.audio_artwork_image_view.hidden);
        assert!(!cell.media_image_view.hidden);
        assert_eq!(cell.media_title_text_field.string_value, "Big Buck Bunny");
        assert_eq!(cell.duration_text_field.string_value, "1:01:01");

        // Stale thumbnail completion for a different item is ignored.
        let stale_thumb = Some(CellImage::new("stale", 64, 64));
        assert!(!cell.apply_thumbnail_completion(999, stale_thumb));
        assert_eq!(cell.media_image_view.image, None);

        // Matching thumbnail updates both artwork and media image views.
        let live_thumb = Some(CellImage::new("live", 256, 256));
        assert!(cell.apply_thumbnail_completion(7, live_thumb.clone()));
        assert_eq!(cell.audio_artwork_image_view.image, live_thumb);
        assert_eq!(cell.media_image_view.image, live_thumb);
    }

    #[test]
    fn time_formatting_edge_cases() {
        assert_eq!(string_with_time_from_ticks(0), "00:00");
        assert_eq!(string_with_time_from_ticks(vlc_tick_from_sec(59)), "00:59");
        assert_eq!(string_with_time_from_sec_negative_check(), "-01:05");
    }

    fn string_with_time_from_sec_negative_check() -> String {
        string_with_time_from_ticks(-vlc_tick_from_sec(65))
    }
}
