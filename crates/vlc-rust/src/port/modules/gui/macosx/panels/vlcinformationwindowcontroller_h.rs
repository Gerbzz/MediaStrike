//! Pure-Rust port of `modules/gui/macosx/panels/VLCInformationWindowController.h` from `videolan/vlc`.
//!
//! Original C/Objective-C header:
//! - File: `modules/gui/macosx/panels/VLCInformationWindowController.h`
//! - Copyright (C) 2002-2019 VLC authors and VideoLAN
//! - Authors: Benjamin Pracht <bigben at videolan dot org>
//!            Felix Paul Kühne <fkuehne at videolan dot org>
//! - License provenance: GPL-2.0-or-later / LGPL-2.1-or-later (`videolan/vlc` upstream)
//!
//! Declares the macOS codec, metadata, and statistics information panel controller
//! (`VLCInformationWindowController`), its UI outlet bindings, forward-declared
//! media/library item types, and panel action interface.

use std::collections::BTreeSet;
use std::fmt;

use crate::prelude::*;

/// Supported image extensions for artwork selection in `choose_artwork`.
pub const ALLOWED_ARTWORK_EXTENSIONS: &[&str] =
    &["png", "jpg", "jpeg", "gif", "tiff", "tif", "bmp"];

/// Sentinel string matching `VLCInputItemCommonDataDifferingFlagString` when
/// multiple selected items disagree on a metadata field.
pub const COMMON_DATA_DIFFERING_FLAG: &str = "\u{FFFF}DIFFERING";

/// Segment tabs exposed by `NSSegmentedControl *segmentedView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InfoPanelSegment {
    #[default]
    General = 0,
    CodecDetails = 1,
    Statistics = 2,
}

/// Forward-declared protocol `@protocol VLCMediaLibraryAudioGroupProtocol`.
pub trait VlcMediaLibraryAudioGroupProtocol {
    fn group_title(&self) -> &str;
    fn media_items(&self) -> &[VlcInputItem];
}

/// Pure-Rust representation of `@class VLCImageView`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcImageView {
    pub image_location: Option<String>,
    pub placeholder_used: bool,
}

/// Pure-Rust representation of `NSTextField` outlets in the panel.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct TextFieldOutlet {
    pub string_value: String,
    pub placeholder_string: String,
}

impl TextFieldOutlet {
    pub fn new(value: impl Into<String>) -> Self {
        Self {
            string_value: value.into(),
            placeholder_string: String::new(),
        }
    }

    pub fn set_string_value(&mut self, value: impl Into<String>) {
        self.string_value = value.into();
    }

    pub fn set_int_value(&mut self, value: i64) {
        self.string_value = value.to_string();
    }
}

/// Pure-Rust representation of `@class VLCSettingTextField`.
/// Tracks an original baseline value and detects user modifications (`setting_changed`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcSettingTextField {
    pub original_state_string: String,
    pub string_value: String,
    pub placeholder_string: String,
}

impl VlcSettingTextField {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_original_state(&mut self, value: impl Into<String>) {
        let val = value.into();
        self.original_state_string = val.clone();
        self.string_value = val;
        self.placeholder_string.clear();
    }

    pub fn set_differing_placeholder(&mut self, placeholder: impl Into<String>) {
        self.placeholder_string = placeholder.into();
        self.original_state_string.clear();
        self.string_value.clear();
    }

    pub fn setting_changed(&self) -> bool {
        self.string_value != self.original_state_string
    }
}

/// Pure-Rust representation of `NSButton` outlets (`mrlCopyButton`, `artworkImageButton`, `saveMetaDataButton`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ButtonOutlet {
    pub title: String,
    pub tool_tip: String,
    pub accessibility_label: String,
    pub enabled: bool,
    pub image_location: Option<String>,
    pub alternate_image_location: Option<String>,
}

/// Pure-Rust representation of `VLCCodecInformationTreeItem` stored in `outlineView`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct CodecInformationTreeItem {
    pub property_name: String,
    pub property_value: String,
    pub children: Vec<CodecInformationTreeItem>,
}

impl fmt::Display for CodecInformationTreeItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "CodecInformationTreeItem: name: {} value: {} children: {}",
            self.property_name,
            self.property_value,
            self.children.len()
        )
    }
}

/// Pure-Rust representation of `NSOutlineView *outlineView`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct OutlineViewOutlet {
    pub root: CodecInformationTreeItem,
    pub expanded: bool,
    pub reload_count: u64,
}

/// Pure-Rust representation of `NSSegmentedControl *segmentedView`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SegmentedControlOutlet {
    pub segment_count: usize,
    pub labels: [String; 3],
    pub selected_segment: InfoPanelSegment,
}

impl Default for SegmentedControlOutlet {
    fn default() -> Self {
        Self {
            segment_count: 3,
            labels: [
                "General".to_string(),
                "Codec Details".to_string(),
                "Statistics".to_string(),
            ],
            selected_segment: InfoPanelSegment::General,
        }
    }
}

impl SegmentedControlOutlet {
    pub fn set_label(&mut self, label: impl Into<String>, segment: usize) {
        if let Some(slot) = self.labels.get_mut(segment) {
            *slot = label.into();
        }
    }

    pub fn set_segment_count(&mut self, count: usize) {
        self.segment_count = count.min(self.labels.len());
        if (self.selected_segment as usize) >= self.segment_count {
            self.selected_segment = InfoPanelSegment::General;
        }
    }
}

/// Codec/stream info category (`info_category_t`) attached to an input item.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct InputInfoCategory {
    pub name: String,
    pub hidden: bool,
    pub entries: Vec<(String, String)>,
}

/// Pure-Rust representation of `@class VLCInputItem`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcInputItem {
    pub mrl: String,
    pub name: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub copyright: String,
    pub date: String,
    pub content_description: String,
    pub encoded_by: String,
    pub genre: String,
    pub language: String,
    pub now_playing: String,
    pub publisher: String,
    pub track_number: String,
    pub track_total: String,
    pub show_name: String,
    pub season: String,
    pub episode: String,
    pub actors: String,
    pub director: String,
    pub artwork_url: Option<String>,
    pub preparsed: bool,
    pub categories: Vec<InputInfoCategory>,
    pub meta: VlcMeta,
}

impl VlcInputItem {
    pub fn new(mrl: impl Into<String>, title: impl Into<String>) -> Self {
        let title_str = title.into();
        let mut meta = VlcMeta::new();
        meta.set("title", title_str.clone());
        Self {
            mrl: mrl.into(),
            name: title_str.clone(),
            title: title_str,
            meta,
            ..Self::default()
        }
    }

    /// Synchronize editable metadata fields into the underlying `VlcMeta` map.
    pub fn sync_meta(&mut self) {
        self.meta.set("title", self.title.clone());
        self.meta.set("artist", self.artist.clone());
        self.meta.set("album", self.album.clone());
        self.meta.set("copyright", self.copyright.clone());
        self.meta.set("date", self.date.clone());
        self.meta.set("description", self.content_description.clone());
        self.meta.set("encoded_by", self.encoded_by.clone());
        self.meta.set("genre", self.genre.clone());
        self.meta.set("language", self.language.clone());
        self.meta.set("now_playing", self.now_playing.clone());
        self.meta.set("publisher", self.publisher.clone());
        self.meta.set("track_number", self.track_number.clone());
        self.meta.set("show_name", self.show_name.clone());
        self.meta.set("season", self.season.clone());
        self.meta.set("episode", self.episode.clone());
        self.meta.set("actors", self.actors.clone());
        self.meta.set("director", self.director.clone());
    }
}

/// Pure-Rust representation of `@class VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcLibraryRepresentedItem {
    pub group_name: String,
    pub media_items: Vec<VlcInputItem>,
    pub small_artwork_mrls: Vec<String>,
}

impl VlcMediaLibraryAudioGroupProtocol for VlcLibraryRepresentedItem {
    fn group_title(&self) -> &str {
        &self.group_name
    }

    fn media_items(&self) -> &[VlcInputItem] {
        &self.media_items
    }
}

/// Playback statistics snapshot (`VLCInputStats`) displayed in the Statistics tab.
#[derive(Debug, Copy, Clone, Default, PartialEq)]
pub struct VlcInputStats {
    pub input_read_bytes: u64,
    pub input_read_packets: u64,
    pub input_bitrate: f64,
    pub demux_read_bytes: u64,
    pub demux_read_packets: u64,
    pub demux_bitrate: f64,
    pub demux_corrupted: u64,
    pub demux_discontinuity: u64,
    pub decoded_video: u64,
    pub displayed_pictures: u64,
    pub late_pictures: u64,
    pub lost_pictures: u64,
    pub decoded_audio: u64,
    pub played_audio_buffers: u64,
    pub lost_audio_buffers: u64,
}

/// Pure-Rust equivalent of Cocoa's `NSTextFieldDelegate` protocol conformance.
pub trait TextFieldDelegate {
    fn control_text_did_change(&mut self);
}

/// Controller for the codec, metadata, and statistics info panel.
///
/// Mirrors `@interface VLCInformationWindowController : NSWindowController<NSTextFieldDelegate>`
/// from `modules/gui/macosx/panels/VLCInformationWindowController.h`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcInformationWindowController {
    // Window & controller state
    pub window_title: String,
    pub window_visible: bool,
    pub window_is_key: bool,
    pub window_level: i64,
    pub statistics_enabled: bool,
    pub clipboard_text: Option<String>,
    pub new_artwork_url: Option<String>,
    pub artwork_preview: VlcImageView,

    // Outline and tab outlets
    pub outline_view: OutlineViewOutlet,
    pub segmented_view: SegmentedControlOutlet,

    // General metadata outlets
    pub mrl_copy_button: ButtonOutlet,
    pub decoded_mrl_label: TextFieldOutlet,
    pub title_label: TextFieldOutlet,
    pub decoded_mrl_text_field: VlcSettingTextField,
    pub title_text_field: VlcSettingTextField,
    pub artist_label: TextFieldOutlet,
    pub artist_text_field: VlcSettingTextField,
    pub album_label: TextFieldOutlet,
    pub album_text_field: VlcSettingTextField,
    pub copyright_label: TextFieldOutlet,
    pub copyright_text_field: VlcSettingTextField,
    pub date_label: TextFieldOutlet,
    pub date_text_field: VlcSettingTextField,
    pub content_description_label: TextFieldOutlet,
    pub content_description_text_field: VlcSettingTextField,
    pub encoded_by_label: TextFieldOutlet,
    pub encoded_by_text_field: VlcSettingTextField,
    pub genre_label: TextFieldOutlet,
    pub genre_text_field: VlcSettingTextField,
    pub language_label: TextFieldOutlet,
    pub language_text_field: VlcSettingTextField,
    pub now_playing_label: TextFieldOutlet,
    pub now_playing_text_field: VlcSettingTextField,
    pub publisher_label: TextFieldOutlet,
    pub publisher_text_field: VlcSettingTextField,
    pub track_number_label: TextFieldOutlet,
    pub track_number_text_field: VlcSettingTextField,
    pub track_total_label: TextFieldOutlet,
    pub track_total_text_field: VlcSettingTextField,
    pub show_name_label: TextFieldOutlet,
    pub show_name_text_field: VlcSettingTextField,
    pub season_label: TextFieldOutlet,
    pub season_text_field: VlcSettingTextField,
    pub episode_label: TextFieldOutlet,
    pub episode_text_field: VlcSettingTextField,
    pub actors_label: TextFieldOutlet,
    pub actors_text_field: VlcSettingTextField,
    pub director_label: TextFieldOutlet,
    pub director_text_field: VlcSettingTextField,
    pub artwork_image_button: ButtonOutlet,
    pub save_meta_data_button: ButtonOutlet,

    // Audio statistics outlets
    pub audio_label: TextFieldOutlet,
    pub audio_decoded_label: TextFieldOutlet,
    pub audio_decoded_text_field: TextFieldOutlet,
    pub played_audio_buffers_label: TextFieldOutlet,
    pub played_audio_buffers_text_field: TextFieldOutlet,
    pub lost_audio_buffers_label: TextFieldOutlet,
    pub lost_audio_buffers_text_field: TextFieldOutlet,

    // Video statistics outlets
    pub video_label: TextFieldOutlet,
    pub video_decoded_label: TextFieldOutlet,
    pub video_decoded_text_field: TextFieldOutlet,
    pub displayed_label: TextFieldOutlet,
    pub displayed_text_field: TextFieldOutlet,
    pub late_frames_label: TextFieldOutlet,
    pub late_frames_text_field: TextFieldOutlet,
    pub lost_frames_label: TextFieldOutlet,
    pub lost_frames_text_field: TextFieldOutlet,

    // Input and demux statistics outlets
    pub input_label: TextFieldOutlet,
    pub input_read_bytes_label: TextFieldOutlet,
    pub input_read_bytes_text_field: TextFieldOutlet,
    pub input_bitrate_label: TextFieldOutlet,
    pub input_bitrate_text_field: TextFieldOutlet,
    pub input_read_packets_label: TextFieldOutlet,
    pub input_read_packets_text_field: TextFieldOutlet,
    pub demux_read_bytes_label: TextFieldOutlet,
    pub demux_read_bytes_text_field: TextFieldOutlet,
    pub demux_bitrate_label: TextFieldOutlet,
    pub demux_bitrate_text_field: TextFieldOutlet,
    pub demux_read_packets_label: TextFieldOutlet,
    pub demux_read_packets_text_field: TextFieldOutlet,
    pub demux_corrupted_label: TextFieldOutlet,
    pub demux_corrupted_text_field: TextFieldOutlet,
    pub demux_discontinuities_label: TextFieldOutlet,
    pub demux_discontinuities_text_field: TextFieldOutlet,

    // Represented items & mode
    pub represented_input_items: Vec<VlcInputItem>,
    pub main_menu_instance: bool,
}

impl VlcInformationWindowController {
    /// Construct a new controller initialized with localized default labels and zeroed stats.
    pub fn new(main_menu_instance: bool, statistics_enabled: bool) -> Self {
        let mut controller = Self {
            main_menu_instance,
            statistics_enabled,
            ..Self::default()
        };
        controller.init_strings();
        if !statistics_enabled || !main_menu_instance {
            controller.segmented_view.set_segment_count(2);
        } else {
            controller.init_media_panel_stats();
        }
        controller
    }

    /// Initialize panel labels and control titles (`initStrings`).
    pub fn init_strings(&mut self) {
        self.window_title = "Media Information".to_string();

        self.decoded_mrl_label.set_string_value("Location");
        self.mrl_copy_button.tool_tip = "Copy Location".to_string();
        self.mrl_copy_button.accessibility_label = self.mrl_copy_button.tool_tip.clone();
        self.title_label.set_string_value("Title");
        self.artist_label.set_string_value("Artist");
        self.save_meta_data_button.title = "Save Metadata".to_string();

        self.segmented_view.set_label("General", 0);
        self.segmented_view.set_label("Codec Details", 1);
        self.segmented_view.set_label("Statistics", 2);

        self.genre_label.set_string_value("Genre");
        self.copyright_label.set_string_value("Copyright");
        self.album_label.set_string_value("Album");
        self.track_number_label.set_string_value("Track Number");
        self.track_total_label.set_string_value("Track Total");
        self.content_description_label.set_string_value("Description");
        self.date_label.set_string_value("Date");
        self.language_label.set_string_value("Language");
        self.now_playing_label.set_string_value("Now Playing");
        self.publisher_label.set_string_value("Publisher");
        self.encoded_by_label.set_string_value("Encoded by");
        self.show_name_label.set_string_value("Show Name");
        self.episode_label.set_string_value("Episode");
        self.season_label.set_string_value("Season");
        self.actors_label.set_string_value("Actors");
        self.director_label.set_string_value("Director");

        self.input_label.set_string_value("Input");
        self.input_read_bytes_label.set_string_value("Read at media");
        self.input_bitrate_label.set_string_value("Input bitrate");
        self.input_read_packets_label.set_string_value("Read packets");
        self.demux_read_bytes_label.set_string_value("Demuxed");
        self.demux_read_packets_label.set_string_value("Demuxed packets");
        self.demux_bitrate_label.set_string_value("Stream bitrate");
        self.demux_corrupted_label.set_string_value("Corrupted");
        self.demux_discontinuities_label.set_string_value("Discontinuities");

        self.video_label.set_string_value("Video");
        self.video_decoded_label.set_string_value("Decoded blocks");
        self.displayed_label.set_string_value("Displayed frames");
        self.lost_frames_label.set_string_value("Lost frames");
        self.late_frames_label.set_string_value("Late frames");

        self.audio_label.set_string_value("Audio");
        self.audio_decoded_label.set_string_value("Decoded blocks");
        self.played_audio_buffers_label.set_string_value("Played buffers");
        self.lost_audio_buffers_label.set_string_value("Lost buffers");
    }

    /// Initialize zeroed statistics display values (`initMediaPanelStats`).
    pub fn init_media_panel_stats(&mut self) {
        self.input_read_bytes_text_field.set_string_value(format!("{:.1} KiB", 0.0f32));
        self.input_read_packets_text_field.set_int_value(0);
        self.input_bitrate_text_field.set_string_value(format!("{:6.0} kb/s", 0.0f32));
        self.demux_read_bytes_text_field.set_string_value(format!("{:.1} KiB", 0.0f32));
        self.demux_read_packets_text_field.set_int_value(0);
        self.demux_bitrate_text_field.set_string_value(format!("{:6.0} kb/s", 0.0f32));
        self.demux_discontinuities_text_field.set_int_value(0);
        self.demux_corrupted_text_field.set_int_value(0);

        self.video_decoded_text_field.set_int_value(0);
        self.displayed_text_field.set_int_value(0);
        self.late_frames_text_field.set_int_value(0);
        self.lost_frames_text_field.set_int_value(0);

        self.audio_decoded_text_field.set_int_value(0);
        self.played_audio_buffers_text_field.set_int_value(0);
        self.lost_audio_buffers_text_field.set_int_value(0);
    }

    /// `- (IBAction)toggleWindow:(id)sender;`
    pub fn toggle_window(&mut self, status_window_level: i64) {
        if self.window_is_key {
            self.window_is_key = false;
            self.window_visible = false;
        } else {
            self.window_level = status_window_level;
            self.window_visible = true;
            self.window_is_key = true;
        }
    }

    /// `- (IBAction)copyMrl:(id)sender;`
    ///
    /// Copies the single item's MRL directly to `clipboard_text`, or copies the selected
    /// item index when multiple items are represented.
    pub fn copy_mrl(&mut self, selected_index: Option<usize>) -> VlcResult<&str> {
        if self.represented_input_items.is_empty() {
            return Err(VlcError::NoObj);
        }
        let idx = if self.represented_input_items.len() == 1 {
            0
        } else {
            selected_index.ok_or_else(|| {
                VlcError::InvalidArg("multiple input items require a selection index".into())
            })?
        };
        let item = self
            .represented_input_items
            .get(idx)
            .ok_or_else(|| VlcError::NotFound(format!("input item index {idx}")))?;
        self.clipboard_text = Some(item.mrl.clone());
        Ok(self.clipboard_text.as_deref().unwrap_or(""))
    }

    /// `- (IBAction)saveMetaData:(id)sender;`
    ///
    /// Applies changed `VlcSettingTextField` values and any newly chosen artwork URL
    /// across all `represented_input_items`, then refreshes panel representation.
    pub fn save_meta_data(&mut self) -> VlcResult<usize> {
        if self.represented_input_items.is_empty() {
            return Err(VlcError::Generic("VLC was unable to save the meta data.".into()));
        }

        let new_artwork = self.new_artwork_url.clone();
        for item in &mut self.represented_input_items {
            if self.title_text_field.setting_changed() {
                item.name = self.title_text_field.string_value.clone();
                item.title = self.title_text_field.string_value.clone();
            }
            if self.artist_text_field.setting_changed() {
                item.artist = self.artist_text_field.string_value.clone();
            }
            if self.album_text_field.setting_changed() {
                item.album = self.album_text_field.string_value.clone();
            }
            if self.genre_text_field.setting_changed() {
                item.genre = self.genre_text_field.string_value.clone();
            }
            if self.track_number_text_field.setting_changed() {
                item.track_number = self.track_number_text_field.string_value.clone();
            }
            if self.date_text_field.setting_changed() {
                item.date = self.date_text_field.string_value.clone();
            }
            if self.actors_text_field.setting_changed() {
                item.actors = self.actors_text_field.string_value.clone();
            }
            if self.director_text_field.setting_changed() {
                item.director = self.director_text_field.string_value.clone();
            }
            if self.show_name_text_field.setting_changed() {
                item.show_name = self.show_name_text_field.string_value.clone();
            }
            if self.copyright_text_field.setting_changed() {
                item.copyright = self.copyright_text_field.string_value.clone();
            }
            if self.publisher_text_field.setting_changed() {
                item.publisher = self.publisher_text_field.string_value.clone();
            }
            if self.language_text_field.setting_changed() {
                item.language = self.language_text_field.string_value.clone();
            }
            if self.content_description_text_field.setting_changed() {
                item.content_description = self.content_description_text_field.string_value.clone();
            }
            if let Some(ref art_url) = new_artwork {
                item.artwork_url = Some(art_url.clone());
            }
            item.sync_meta();
        }

        let updated = self.represented_input_items.len();
        self.update_representation();
        Ok(updated)
    }

    /// `- (IBAction)chooseArtwork:(id)sender;`
    ///
    /// Validates the selected artwork file extension against `ALLOWED_ARTWORK_EXTENSIONS`,
    /// stages it in `new_artwork_url`, updates the artwork preview, and enables saving.
    pub fn choose_artwork(&mut self, artwork_url: &str) -> VlcResult<()> {
        let ext = artwork_url
            .rsplit('.')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if !ALLOWED_ARTWORK_EXTENSIONS.contains(&ext.as_str()) {
            return Err(VlcError::Unsupported(format!(
                "unsupported artwork extension '{ext}'"
            )));
        }

        self.artwork_image_button.image_location = Some(artwork_url.to_string());
        self.artwork_preview = VlcImageView {
            image_location: Some(artwork_url.to_string()),
            placeholder_used: false,
        };
        self.new_artwork_url = Some(artwork_url.to_string());
        self.save_meta_data_button.enabled = true;
        Ok(())
    }

    /// Setter for `@property representedInputItems`.
    pub fn set_represented_input_items(&mut self, items: Vec<VlcInputItem>) -> VlcResult<()> {
        if items.is_empty() {
            return Err(VlcError::InvalidArg(
                "representedInputItems must not be empty".into(),
            ));
        }
        self.represented_input_items = items;
        self.refresh_artwork_preview();
        self.update_representation();
        Ok(())
    }

    /// `- (void)setRepresentedMediaLibraryItems:(NSArray<VLCLibraryRepresentedItem *> *)representedMediaLibraryItems;`
    pub fn set_represented_media_library_items(
        &mut self,
        represented_media_library_items: &[VlcLibraryRepresentedItem],
    ) -> VlcResult<()> {
        let mut input_items = Vec::new();
        let mut seen_artwork_mrls = BTreeSet::new();

        for represented in represented_media_library_items {
            for item in &represented.media_items {
                if let Some(ref art) = item.artwork_url {
                    seen_artwork_mrls.insert(art.clone());
                }
                input_items.push(item.clone());
            }
            for art in &represented.small_artwork_mrls {
                seen_artwork_mrls.insert(art.clone());
            }
        }

        if input_items.is_empty() {
            return Err(VlcError::InvalidArg(
                "representedMediaLibraryItems produced no input items".into(),
            ));
        }

        self.represented_input_items = input_items;
        self.artwork_preview = match seen_artwork_mrls.into_iter().next() {
            Some(first_art) => VlcImageView {
                image_location: Some(first_art),
                placeholder_used: false,
            },
            None => VlcImageView {
                image_location: None,
                placeholder_used: true,
            },
        };
        self.update_representation();
        Ok(())
    }

    /// Update displayed statistics outlets from a `VlcInputStats` snapshot.
    pub fn update_statistics(&mut self, stats: &VlcInputStats) -> VlcResult<()> {
        if !self.statistics_enabled {
            return Err(VlcError::Unsupported(
                "statistics updates are disabled".into(),
            ));
        }
        if self.represented_input_items.len() != 1 {
            return Err(VlcError::InvalidArg(
                "cannot update statistics unless exactly one input item is represented".into(),
            ));
        }

        self.input_read_bytes_text_field
            .set_string_value(format!("{:8.0} KiB", stats.input_read_bytes as f64 / 1024.0));
        self.input_read_packets_text_field
            .set_int_value(stats.input_read_packets as i64);
        self.input_bitrate_text_field
            .set_string_value(format!("{:6.0} kb/s", stats.input_bitrate * 8000.0));
        self.demux_read_bytes_text_field
            .set_string_value(format!("{:8.0} KiB", stats.demux_read_bytes as f64 / 1024.0));
        self.demux_read_packets_text_field
            .set_int_value(stats.demux_read_packets as i64);
        self.demux_bitrate_text_field
            .set_string_value(format!("{:6.0} kb/s", stats.demux_bitrate * 8000.0));
        self.demux_corrupted_text_field
            .set_int_value(stats.demux_corrupted as i64);
        self.demux_discontinuities_text_field
            .set_int_value(stats.demux_discontinuity as i64);

        self.video_decoded_text_field
            .set_int_value(stats.decoded_video as i64);
        self.displayed_text_field
            .set_int_value(stats.displayed_pictures as i64);
        self.late_frames_text_field
            .set_int_value(stats.late_pictures as i64);
        self.lost_frames_text_field
            .set_int_value(stats.lost_pictures as i64);

        self.audio_decoded_text_field
            .set_int_value(stats.decoded_audio as i64);
        self.played_audio_buffers_text_field
            .set_int_value(stats.played_audio_buffers as i64);
        self.lost_audio_buffers_text_field
            .set_int_value(stats.lost_audio_buffers as i64);

        Ok(())
    }

    /// Synchronize UI fields and codec outline tree from `represented_input_items`.
    pub fn update_representation(&mut self) {
        self.save_meta_data_button.enabled = false;
        self.new_artwork_url = None;
        self.artwork_image_button.image_location = self.artwork_preview.image_location.clone();
        self.artwork_image_button.alternate_image_location =
            self.artwork_preview.image_location.clone();

        match self.represented_input_items.len() {
            0 => {
                self.clear_all_text_fields();
                self.artwork_preview.placeholder_used = true;
                self.artwork_image_button.image_location = None;
            }
            1 => {
                self.fill_with_single_item();
            }
            _ => {
                self.fill_with_common_items();
            }
        }

        self.update_streams_list();
    }

    fn refresh_artwork_preview(&mut self) {
        let first_art = self
            .represented_input_items
            .iter()
            .find_map(|item| item.artwork_url.clone());
        self.artwork_preview = match first_art {
            Some(url) => VlcImageView {
                image_location: Some(url),
                placeholder_used: false,
            },
            None => VlcImageView {
                image_location: None,
                placeholder_used: true,
            },
        };
    }

    fn clear_all_text_fields(&mut self) {
        for field in self.all_text_fields_mut() {
            field.set_original_state("");
        }
    }

    fn fill_with_single_item(&mut self) {
        let Some(item) = self.represented_input_items.first() else {
            return;
        };
        self.decoded_mrl_text_field.set_original_state(item.mrl.clone());
        self.title_text_field.set_original_state(item.title.clone());
        self.artist_text_field.set_original_state(item.artist.clone());
        self.album_text_field.set_original_state(item.album.clone());
        self.copyright_text_field.set_original_state(item.copyright.clone());
        self.date_text_field.set_original_state(item.date.clone());
        self.content_description_text_field
            .set_original_state(item.content_description.clone());
        self.encoded_by_text_field.set_original_state(item.encoded_by.clone());
        self.genre_text_field.set_original_state(item.genre.clone());
        self.language_text_field.set_original_state(item.language.clone());
        self.now_playing_text_field.set_original_state(item.now_playing.clone());
        self.publisher_text_field.set_original_state(item.publisher.clone());
        self.track_number_text_field
            .set_original_state(item.track_number.clone());
        self.track_total_text_field
            .set_original_state(item.track_total.clone());
        self.show_name_text_field.set_original_state(item.show_name.clone());
        self.season_text_field.set_original_state(item.season.clone());
        self.episode_text_field.set_original_state(item.episode.clone());
        self.actors_text_field.set_original_state(item.actors.clone());
        self.director_text_field.set_original_state(item.director.clone());

        if !self.main_menu_instance {
            self.window_title = item.title.clone();
        }
    }

    fn fill_with_common_items(&mut self) {
        fn merge_field(items: &[VlcInputItem], getter: impl Fn(&VlcInputItem) -> &str) -> String {
            let Some(first) = items.first().map(&getter) else {
                return String::new();
            };
            if items.iter().all(|it| getter(it) == first) {
                first.to_string()
            } else {
                COMMON_DATA_DIFFERING_FLAG.to_string()
            }
        }

        let items = self.represented_input_items.as_slice();

        let merged = [
            merge_field(items, |i| &i.mrl),
            merge_field(items, |i| &i.title),
            merge_field(items, |i| &i.artist),
            merge_field(items, |i| &i.album),
            merge_field(items, |i| &i.copyright),
            merge_field(items, |i| &i.date),
            merge_field(items, |i| &i.content_description),
            merge_field(items, |i| &i.encoded_by),
            merge_field(items, |i| &i.genre),
            merge_field(items, |i| &i.language),
            merge_field(items, |i| &i.now_playing),
            merge_field(items, |i| &i.publisher),
            merge_field(items, |i| &i.track_number),
            merge_field(items, |i| &i.track_total),
            merge_field(items, |i| &i.show_name),
            merge_field(items, |i| &i.season),
            merge_field(items, |i| &i.episode),
            merge_field(items, |i| &i.actors),
            merge_field(items, |i| &i.director),
        ];

        let fields = [
            &mut self.decoded_mrl_text_field,
            &mut self.title_text_field,
            &mut self.artist_text_field,
            &mut self.album_text_field,
            &mut self.copyright_text_field,
            &mut self.date_text_field,
            &mut self.content_description_text_field,
            &mut self.encoded_by_text_field,
            &mut self.genre_text_field,
            &mut self.language_text_field,
            &mut self.now_playing_text_field,
            &mut self.publisher_text_field,
            &mut self.track_number_text_field,
            &mut self.track_total_text_field,
            &mut self.show_name_text_field,
            &mut self.season_text_field,
            &mut self.episode_text_field,
            &mut self.actors_text_field,
            &mut self.director_text_field,
        ];

        for (field, value) in fields.into_iter().zip(merged) {
            if value == COMMON_DATA_DIFFERING_FLAG {
                field.set_differing_placeholder("(Multiple values)");
            } else {
                field.set_original_state(value);
            }
        }
    }

    fn update_streams_list(&mut self) {
        let mut root = CodecInformationTreeItem::default();
        if let Some(last_item) = self.represented_input_items.last() {
            let mut streams = Vec::new();
            for cat in &last_item.categories {
                if cat.hidden {
                    continue;
                }
                let children = cat
                    .entries
                    .iter()
                    .map(|(k, v)| CodecInformationTreeItem {
                        property_name: k.clone(),
                        property_value: v.clone(),
                        children: Vec::new(),
                    })
                    .collect();
                streams.push(CodecInformationTreeItem {
                    property_name: cat.name.clone(),
                    property_value: String::new(),
                    children,
                });
            }
            root.children = streams;
        }
        self.outline_view.root = root;
        self.outline_view.expanded = true;
        self.outline_view.reload_count = self.outline_view.reload_count.saturating_add(1);
    }

    fn all_text_fields(&self) -> [&VlcSettingTextField; 19] {
        [
            &self.decoded_mrl_text_field,
            &self.title_text_field,
            &self.artist_text_field,
            &self.album_text_field,
            &self.copyright_text_field,
            &self.date_text_field,
            &self.content_description_text_field,
            &self.encoded_by_text_field,
            &self.genre_text_field,
            &self.language_text_field,
            &self.now_playing_text_field,
            &self.publisher_text_field,
            &self.track_number_text_field,
            &self.track_total_text_field,
            &self.show_name_text_field,
            &self.season_text_field,
            &self.episode_text_field,
            &self.actors_text_field,
            &self.director_text_field,
        ]
    }

    fn all_text_fields_mut(&mut self) -> [&mut VlcSettingTextField; 19] {
        [
            &mut self.decoded_mrl_text_field,
            &mut self.title_text_field,
            &mut self.artist_text_field,
            &mut self.album_text_field,
            &mut self.copyright_text_field,
            &mut self.date_text_field,
            &mut self.content_description_text_field,
            &mut self.encoded_by_text_field,
            &mut self.genre_text_field,
            &mut self.language_text_field,
            &mut self.now_playing_text_field,
            &mut self.publisher_text_field,
            &mut self.track_number_text_field,
            &mut self.track_total_text_field,
            &mut self.show_name_text_field,
            &mut self.season_text_field,
            &mut self.episode_text_field,
            &mut self.actors_text_field,
            &mut self.director_text_field,
        ]
    }
}

impl TextFieldDelegate for VlcInformationWindowController {
    fn control_text_did_change(&mut self) {
        let any_changed = self.all_text_fields().iter().any(|f| f.setting_changed());
        self.save_meta_data_button.enabled = any_changed || self.new_artwork_url.is_some();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialization_respects_main_menu_and_stats_segments() {
        let non_main = VlcInformationWindowController::new(false, true);
        assert_eq!(non_main.window_title, "Media Information");
        assert_eq!(non_main.segmented_view.segment_count, 2);

        let main_with_stats = VlcInformationWindowController::new(true, true);
        assert_eq!(main_with_stats.segmented_view.segment_count, 3);
        assert_eq!(main_with_stats.input_read_packets_text_field.string_value, "0");
        assert_eq!(main_with_stats.demux_discontinuities_text_field.string_value, "0");
    }

    #[test]
    fn single_item_metadata_edit_and_save_updates_item() {
        let mut ctrl = VlcInformationWindowController::new(false, false);
        let mut item = VlcInputItem::new("file:///media/track.flac", "Original Title");
        item.artist = "Old Artist".to_string();
        item.categories.push(InputInfoCategory {
            name: "Stream 0".to_string(),
            hidden: false,
            entries: vec![("Codec".to_string(), "FLAC".to_string())],
        });

        ctrl.set_represented_input_items(vec![item]).unwrap();
        assert_eq!(ctrl.window_title, "Original Title");
        assert!(!ctrl.save_meta_data_button.enabled);
        assert_eq!(ctrl.outline_view.root.children.len(), 1);

        ctrl.title_text_field.string_value = "Updated Title".to_string();
        ctrl.artist_text_field.string_value = "New Artist".to_string();
        ctrl.control_text_did_change();
        assert!(ctrl.save_meta_data_button.enabled);

        let count = ctrl.save_meta_data().unwrap();
        assert_eq!(count, 1);
        assert_eq!(ctrl.represented_input_items[0].title, "Updated Title");
        assert_eq!(ctrl.represented_input_items[0].name, "Updated Title");
        assert_eq!(ctrl.represented_input_items[0].artist, "New Artist");
        assert_eq!(
            ctrl.represented_input_items[0].meta.get("artist"),
            Some("New Artist")
        );
        assert!(!ctrl.save_meta_data_button.enabled);
    }

    #[test]
    fn multiple_items_common_metadata_and_copy_mrl() {
        let mut ctrl = VlcInformationWindowController::new(true, true);
        let mut a = VlcInputItem::new("file:///a.mp4", "Clip A");
        a.album = "Shared Album".to_string();
        let mut b = VlcInputItem::new("file:///b.mp4", "Clip B");
        b.album = "Shared Album".to_string();

        ctrl.set_represented_input_items(vec![a, b]).unwrap();
        assert_eq!(ctrl.album_text_field.original_state_string, "Shared Album");
        assert_eq!(ctrl.title_text_field.placeholder_string, "(Multiple values)");

        assert!(ctrl.copy_mrl(None).is_err());
        assert_eq!(ctrl.copy_mrl(Some(1)).unwrap(), "file:///b.mp4");
        assert_eq!(ctrl.clipboard_text.as_deref(), Some("file:///b.mp4"));

        let lib_item = VlcLibraryRepresentedItem {
            group_name: "Album Group".to_string(),
            media_items: vec![VlcInputItem::new("file:///lib1.flac", "Lib Track")],
            small_artwork_mrls: vec!["file:///thumb.jpg".to_string()],
        };
        assert_eq!(lib_item.group_title(), "Album Group");
        assert_eq!(lib_item.media_items().len(), 1);
        ctrl.set_represented_media_library_items(&[lib_item]).unwrap();
        assert_eq!(ctrl.title_text_field.original_state_string, "Lib Track");
        assert_eq!(
            ctrl.artwork_preview.image_location.as_deref(),
            Some("file:///thumb.jpg")
        );
    }

    #[test]
    fn artwork_selection_statistics_and_window_toggle() {
        let mut ctrl = VlcInformationWindowController::new(true, true);
        let item = VlcInputItem::new("file:///movie.mkv", "Movie");
        ctrl.set_represented_input_items(vec![item]).unwrap();

        assert!(ctrl.choose_artwork("file:///cover.webp").is_err());
        ctrl.choose_artwork("file:///cover.png").unwrap();
        assert!(ctrl.save_meta_data_button.enabled);
        assert_eq!(ctrl.new_artwork_url.as_deref(), Some("file:///cover.png"));

        let stats = VlcInputStats {
            input_read_bytes: 2048,
            input_read_packets: 12,
            input_bitrate: 0.5,
            decoded_video: 240,
            displayed_pictures: 238,
            late_pictures: 2,
            lost_pictures: 0,
            decoded_audio: 480,
            played_audio_buffers: 479,
            lost_audio_buffers: 1,
            ..VlcInputStats::default()
        };
        ctrl.update_statistics(&stats).unwrap();
        assert_eq!(ctrl.input_read_packets_text_field.string_value, "12");
        assert_eq!(ctrl.displayed_text_field.string_value, "238");
        assert_eq!(ctrl.lost_audio_buffers_text_field.string_value, "1");

        ctrl.toggle_window(5);
        assert!(ctrl.window_visible);
        assert!(ctrl.window_is_key);
        assert_eq!(ctrl.window_level, 5);
        ctrl.toggle_window(5);
        assert!(!ctrl.window_visible);
        assert!(!ctrl.window_is_key);
    }
}
