//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/panels/VLCInformationWindowController.m`
//! (and its companion interface `VLCInformationWindowController.h`).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/panels/VLCInformationWindowController.m`
//! - Copyright (C) 2002-2019 VLC authors and VideoLAN
//! - Authors: Benjamin Pracht, Felix Paul Kühne
//! - License: GPL-2.0-or-later (compatible with MediaStrike's LGPL-2.1-or-later / GPL-2.0-or-later VLC port)
//!
//! This module provides the platform-independent state machine, metadata field
//! editing/dirty-tracking, multi-item common-data aggregation, codec stream tree
//! (`VLCCodecInformationTreeItem` + outline data-source helpers), artwork selection
//! & grid sizing, and playback statistics formatting for the macOS Media Information panel.

use std::collections::{HashMap, HashSet};
use std::fmt;

use crate::prelude::*;

/// Sentinel string placed in common-item dictionaries when selected items disagree
/// on a metadata field (`VLCInputItemCommonDataDifferingFlagString`).
pub const VLC_INPUT_ITEM_COMMON_DATA_DIFFERING_FLAG: &str = "__VLC_COMMON_DATA_DIFFERING__";

/// Allowed image file extensions for artwork selection in `chooseArtwork:`.
pub const ALLOWED_ARTWORK_EXTENSIONS: &[&str] =
    &["png", "jpg", "jpeg", "gif", "tiff", "tif", "bmp"];

/// Default artwork button dimension used when the button frame height is 0.
pub const DEFAULT_ARTWORK_DIMENSION: f64 = 256.0;

/// Metadata label constants mirroring `vlc_meta.h` `VLC_META_*`.
pub mod meta_labels {
    pub const TITLE: &str = "Title";
    pub const ARTIST: &str = "Artist";
    pub const GENRE: &str = "Genre";
    pub const COPYRIGHT: &str = "Copyright";
    pub const ALBUM: &str = "Album";
    pub const TRACK_NUMBER: &str = "Track Number";
    pub const DESCRIPTION: &str = "Description";
    pub const DATE: &str = "Date";
    pub const LANGUAGE: &str = "Language";
    pub const NOW_PLAYING: &str = "Now Playing";
    pub const PUBLISHER: &str = "Publisher";
    pub const ENCODED_BY: &str = "Encoded By";
    pub const SHOW_NAME: &str = "Show Name";
    pub const EPISODE: &str = "Episode";
    pub const SEASON: &str = "Season";
    pub const ACTORS: &str = "Actors";
    pub const DIRECTOR: &str = "Director";
}

/// Identifiers for every metadata text field managed by `VLCInformationWindowController`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MetadataFieldId {
    Title,
    Artist,
    Album,
    Genre,
    TrackNumber,
    Date,
    Actors,
    Director,
    ShowName,
    Copyright,
    Publisher,
    Language,
    ContentDescription,
    DecodedMrl,
    TrackTotal,
    Season,
    Episode,
    NowPlaying,
    EncodedBy,
}

impl MetadataFieldId {
    /// All 13 read-write fields (`PERFORM_ACTION_READWRITE_TEXTFIELDS`).
    pub const READWRITE_FIELDS: &'static [MetadataFieldId] = &[
        Self::Title,
        Self::Artist,
        Self::Album,
        Self::Genre,
        Self::TrackNumber,
        Self::Date,
        Self::Actors,
        Self::Director,
        Self::ShowName,
        Self::Copyright,
        Self::Publisher,
        Self::Language,
        Self::ContentDescription,
    ];

    /// All 19 fields (`PERFORM_ACTION_ALL_TEXTFIELDS`).
    pub const ALL_FIELDS: &'static [MetadataFieldId] = &[
        Self::Title,
        Self::Artist,
        Self::Album,
        Self::Genre,
        Self::TrackNumber,
        Self::Date,
        Self::Actors,
        Self::Director,
        Self::ShowName,
        Self::Copyright,
        Self::Publisher,
        Self::Language,
        Self::ContentDescription,
        Self::DecodedMrl,
        Self::TrackTotal,
        Self::Season,
        Self::Episode,
        Self::NowPlaying,
        Self::EncodedBy,
    ];

    /// Returns the Objective-C property / dictionary key name (`#field`).
    pub const fn dict_key(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Artist => "artist",
            Self::Album => "album",
            Self::Genre => "genre",
            Self::TrackNumber => "trackNumber",
            Self::Date => "date",
            Self::Actors => "actors",
            Self::Director => "director",
            Self::ShowName => "showName",
            Self::Copyright => "copyright",
            Self::Publisher => "publisher",
            Self::Language => "language",
            Self::ContentDescription => "contentDescription",
            Self::DecodedMrl => "decodedMRL",
            Self::TrackTotal => "trackTotal",
            Self::Season => "season",
            Self::Episode => "episode",
            Self::NowPlaying => "nowPlaying",
            Self::EncodedBy => "encodedBy",
        }
    }

    /// Returns `true` if this field is written back during `saveInputItemsMetadata:`.
    pub const fn is_readwrite(self) -> bool {
        matches!(
            self,
            Self::Title
                | Self::Artist
                | Self::Album
                | Self::Genre
                | Self::TrackNumber
                | Self::Date
                | Self::Actors
                | Self::Director
                | Self::ShowName
                | Self::Copyright
                | Self::Publisher
                | Self::Language
                | Self::ContentDescription
        )
    }
}

/// Tree node representing a codec category or info pair (`VLCCodecInformationTreeItem`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcCodecInformationTreeItem {
    pub property_name: String,
    pub property_value: String,
    pub children: Vec<VlcCodecInformationTreeItem>,
}

impl VlcCodecInformationTreeItem {
    pub fn new(
        property_name: impl Into<String>,
        property_value: impl Into<String>,
        children: Vec<VlcCodecInformationTreeItem>,
    ) -> Self {
        Self {
            property_name: property_name.into(),
            property_value: property_value.into(),
            children,
        }
    }

    pub fn is_expandable(&self) -> bool {
        !self.children.is_empty()
    }
}

impl fmt::Display for VlcCodecInformationTreeItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VLCCodecInformationTreeItem: name: {} value: {} children: {}",
            self.property_name,
            self.property_value,
            self.children.len()
        )
    }
}

/// Individual codec/stream info entry (`info_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct InfoEntry {
    pub name: String,
    pub value: String,
}

/// Stream info category (`info_category_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct InfoCategory {
    pub name: String,
    pub hidden: bool,
    pub infos: Vec<InfoEntry>,
}

/// Port of `VLCSettingTextField` state tracking whether the user edited a field.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SettingTextField {
    pub original_state_string: String,
    pub string_value: String,
    pub placeholder_string: String,
}

impl SettingTextField {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets `originalStateString`, resetting the displayed `stringValue` to match.
    pub fn set_original_state_string(&mut self, value: impl Into<String>) {
        let s = value.into();
        self.original_state_string = s.clone();
        self.string_value = s;
    }

    /// Updates user-edited `stringValue`.
    pub fn set_string_value(&mut self, value: impl Into<String>) {
        self.string_value = value.into();
    }

    /// Returns `true` when `stringValue` differs from `originalStateString`.
    pub fn setting_changed(&self) -> bool {
        self.string_value != self.original_state_string
    }
}

/// Collection of all 19 metadata text fields in the General tab.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MetadataFields {
    pub title: SettingTextField,
    pub artist: SettingTextField,
    pub album: SettingTextField,
    pub genre: SettingTextField,
    pub track_number: SettingTextField,
    pub date: SettingTextField,
    pub actors: SettingTextField,
    pub director: SettingTextField,
    pub show_name: SettingTextField,
    pub copyright: SettingTextField,
    pub publisher: SettingTextField,
    pub language: SettingTextField,
    pub content_description: SettingTextField,
    pub decoded_mrl: SettingTextField,
    pub track_total: SettingTextField,
    pub season: SettingTextField,
    pub episode: SettingTextField,
    pub now_playing: SettingTextField,
    pub encoded_by: SettingTextField,
}

impl MetadataFields {
    pub fn get(&self, id: MetadataFieldId) -> &SettingTextField {
        match id {
            MetadataFieldId::Title => &self.title,
            MetadataFieldId::Artist => &self.artist,
            MetadataFieldId::Album => &self.album,
            MetadataFieldId::Genre => &self.genre,
            MetadataFieldId::TrackNumber => &self.track_number,
            MetadataFieldId::Date => &self.date,
            MetadataFieldId::Actors => &self.actors,
            MetadataFieldId::Director => &self.director,
            MetadataFieldId::ShowName => &self.show_name,
            MetadataFieldId::Copyright => &self.copyright,
            MetadataFieldId::Publisher => &self.publisher,
            MetadataFieldId::Language => &self.language,
            MetadataFieldId::ContentDescription => &self.content_description,
            MetadataFieldId::DecodedMrl => &self.decoded_mrl,
            MetadataFieldId::TrackTotal => &self.track_total,
            MetadataFieldId::Season => &self.season,
            MetadataFieldId::Episode => &self.episode,
            MetadataFieldId::NowPlaying => &self.now_playing,
            MetadataFieldId::EncodedBy => &self.encoded_by,
        }
    }

    pub fn get_mut(&mut self, id: MetadataFieldId) -> &mut SettingTextField {
        match id {
            MetadataFieldId::Title => &mut self.title,
            MetadataFieldId::Artist => &mut self.artist,
            MetadataFieldId::Album => &mut self.album,
            MetadataFieldId::Genre => &mut self.genre,
            MetadataFieldId::TrackNumber => &mut self.track_number,
            MetadataFieldId::Date => &mut self.date,
            MetadataFieldId::Actors => &mut self.actors,
            MetadataFieldId::Director => &mut self.director,
            MetadataFieldId::ShowName => &mut self.show_name,
            MetadataFieldId::Copyright => &mut self.copyright,
            MetadataFieldId::Publisher => &mut self.publisher,
            MetadataFieldId::Language => &mut self.language,
            MetadataFieldId::ContentDescription => &mut self.content_description,
            MetadataFieldId::DecodedMrl => &mut self.decoded_mrl,
            MetadataFieldId::TrackTotal => &mut self.track_total,
            MetadataFieldId::Season => &mut self.season,
            MetadataFieldId::Episode => &mut self.episode,
            MetadataFieldId::NowPlaying => &mut self.now_playing,
            MetadataFieldId::EncodedBy => &mut self.encoded_by,
        }
    }

    pub fn any_changed(&self) -> bool {
        MetadataFieldId::ALL_FIELDS
            .iter()
            .any(|&id| self.get(id).setting_changed())
    }
}

/// Static UI strings initialized by `initStrings`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InformationLabels {
    pub window_title: String,
    pub decoded_mrl_label: String,
    pub mrl_copy_tooltip: String,
    pub title_label: String,
    pub artist_label: String,
    pub save_metadata_button: String,
    pub segment_general: String,
    pub segment_codec_details: String,
    pub segment_statistics: String,
    pub genre_label: String,
    pub copyright_label: String,
    pub album_label: String,
    pub track_number_label: String,
    pub track_total_label: String,
    pub content_description_label: String,
    pub date_label: String,
    pub language_label: String,
    pub now_playing_label: String,
    pub publisher_label: String,
    pub encoded_by_label: String,
    pub show_name_label: String,
    pub episode_label: String,
    pub season_label: String,
    pub actors_label: String,
    pub director_label: String,
    pub input_label: String,
    pub input_read_bytes_label: String,
    pub input_bitrate_label: String,
    pub input_read_packets_label: String,
    pub demux_read_bytes_label: String,
    pub demux_read_packets_label: String,
    pub demux_bitrate_label: String,
    pub demux_corrupted_label: String,
    pub demux_discontinuities_label: String,
    pub video_label: String,
    pub video_decoded_label: String,
    pub displayed_label: String,
    pub lost_frames_label: String,
    pub late_frames_label: String,
    pub audio_label: String,
    pub audio_decoded_label: String,
    pub played_audio_buffers_label: String,
    pub lost_audio_buffers_label: String,
}

impl Default for InformationLabels {
    fn default() -> Self {
        Self {
            window_title: "Media Information".to_owned(),
            decoded_mrl_label: "Location".to_owned(),
            mrl_copy_tooltip: "Copy Location".to_owned(),
            title_label: meta_labels::TITLE.to_owned(),
            artist_label: meta_labels::ARTIST.to_owned(),
            save_metadata_button: "Save Metadata".to_owned(),
            segment_general: "General".to_owned(),
            segment_codec_details: "Codec Details".to_owned(),
            segment_statistics: "Statistics".to_owned(),
            genre_label: meta_labels::GENRE.to_owned(),
            copyright_label: meta_labels::COPYRIGHT.to_owned(),
            album_label: meta_labels::ALBUM.to_owned(),
            track_number_label: meta_labels::TRACK_NUMBER.to_owned(),
            track_total_label: "Track Total".to_owned(),
            content_description_label: meta_labels::DESCRIPTION.to_owned(),
            date_label: meta_labels::DATE.to_owned(),
            language_label: meta_labels::LANGUAGE.to_owned(),
            now_playing_label: meta_labels::NOW_PLAYING.to_owned(),
            publisher_label: meta_labels::PUBLISHER.to_owned(),
            encoded_by_label: meta_labels::ENCODED_BY.to_owned(),
            show_name_label: meta_labels::SHOW_NAME.to_owned(),
            episode_label: meta_labels::EPISODE.to_owned(),
            season_label: meta_labels::SEASON.to_owned(),
            actors_label: meta_labels::ACTORS.to_owned(),
            director_label: meta_labels::DIRECTOR.to_owned(),
            input_label: "Input".to_owned(),
            input_read_bytes_label: "Read at media".to_owned(),
            input_bitrate_label: "Input bitrate".to_owned(),
            input_read_packets_label: "Read packets".to_owned(),
            demux_read_bytes_label: "Demuxed".to_owned(),
            demux_read_packets_label: "Demuxed packets".to_owned(),
            demux_bitrate_label: "Stream bitrate".to_owned(),
            demux_corrupted_label: "Corrupted".to_owned(),
            demux_discontinuities_label: "Discontinuities".to_owned(),
            video_label: "Video".to_owned(),
            video_decoded_label: "Decoded blocks".to_owned(),
            displayed_label: "Displayed frames".to_owned(),
            lost_frames_label: "Lost frames".to_owned(),
            late_frames_label: "Late frames".to_owned(),
            audio_label: "Audio".to_owned(),
            audio_decoded_label: "Decoded blocks".to_owned(),
            played_audio_buffers_label: "Played buffers".to_owned(),
            lost_audio_buffers_label: "Lost buffers".to_owned(),
        }
    }
}

/// Playback statistics snapshot (`VLCInputStats`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct InputStats {
    pub input_read_bytes: u64,
    pub input_read_packets: i64,
    pub input_bitrate: f32,
    pub demux_read_bytes: u64,
    pub demux_read_packets: i64,
    pub demux_bitrate: f32,
    pub demux_corrupted: i64,
    pub demux_discontinuity: i64,
    pub decoded_video: i64,
    pub displayed_pictures: i64,
    pub late_pictures: i64,
    pub lost_pictures: i64,
    pub decoded_audio: i64,
    pub played_audio_buffers: i64,
    pub lost_audio_buffers: i64,
}

/// Formatted statistics values displayed in the Statistics tab.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct StatisticsPanelFields {
    pub input_read_bytes: String,
    pub input_read_packets: i64,
    pub input_bitrate: String,
    pub demux_read_bytes: String,
    pub demux_read_packets: i64,
    pub demux_bitrate: String,
    pub demux_discontinuities: i64,
    pub demux_corrupted: i64,
    pub video_decoded: i64,
    pub displayed: i64,
    pub late_frames: i64,
    pub lost_frames: i64,
    pub audio_decoded: i64,
    pub played_audio_buffers: i64,
    pub lost_audio_buffers: i64,
}

impl StatisticsPanelFields {
    /// Initializes statistics fields to zero (`initMediaPanelStats`).
    pub fn init_zero() -> Self {
        Self {
            input_read_bytes: format!("{:.1} KiB", 0.0_f32),
            input_read_packets: 0,
            input_bitrate: format!("{:6.0} kb/s", 0.0_f32),
            demux_read_bytes: format!("{:.1} KiB", 0.0_f32),
            demux_read_packets: 0,
            demux_bitrate: format!("{:6.0} kb/s", 0.0_f32),
            demux_discontinuities: 0,
            demux_corrupted: 0,
            video_decoded: 0,
            displayed: 0,
            late_frames: 0,
            lost_frames: 0,
            audio_decoded: 0,
            played_audio_buffers: 0,
            lost_audio_buffers: 0,
        }
    }

    /// Formats live `InputStats` matching `updateStatistics:`.
    pub fn apply_stats(&mut self, stats: &InputStats) {
        self.input_read_bytes = format!("{:8.0} KiB", (stats.input_read_bytes as f32) / 1024.0);
        self.input_read_packets = stats.input_read_packets;
        self.input_bitrate = format!("{:6.0} kb/s", stats.input_bitrate * 8000.0);
        self.demux_read_bytes = format!("{:8.0} KiB", (stats.demux_read_bytes as f32) / 1024.0);
        self.demux_read_packets = stats.demux_read_packets;
        self.demux_bitrate = format!("{:6.0} kb/s", stats.demux_bitrate * 8000.0);
        self.demux_corrupted = stats.demux_corrupted;
        self.demux_discontinuities = stats.demux_discontinuity;

        self.video_decoded = stats.decoded_video;
        self.displayed = stats.displayed_pictures;
        self.late_frames = stats.late_pictures;
        self.lost_frames = stats.lost_pictures;

        self.audio_decoded = stats.decoded_audio;
        self.played_audio_buffers = stats.played_audio_buffers;
        self.lost_audio_buffers = stats.lost_audio_buffers;
    }
}

/// Representation of a `VLCInputItem` with metadata, categories, and artwork URLs.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct InputItem {
    pub mrl: String,
    pub name: String,
    pub preparsed: bool,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub genre: Option<String>,
    pub track_number: Option<String>,
    pub date: Option<String>,
    pub actors: Option<String>,
    pub director: Option<String>,
    pub show_name: Option<String>,
    pub copyright: Option<String>,
    pub publisher: Option<String>,
    pub language: Option<String>,
    pub content_description: Option<String>,
    pub decoded_mrl: Option<String>,
    pub track_total: Option<String>,
    pub season: Option<String>,
    pub episode: Option<String>,
    pub now_playing: Option<String>,
    pub encoded_by: Option<String>,
    pub artwork_url: Option<String>,
    pub small_artwork_mrl: Option<String>,
    pub categories: Vec<InfoCategory>,
    pub metadata_writes: usize,
}

impl InputItem {
    pub fn new(mrl: impl Into<String>, title: impl Into<String>) -> Self {
        let title_str = title.into();
        let mrl_str = mrl.into();
        Self {
            decoded_mrl: Some(mrl_str.clone()),
            mrl: mrl_str,
            name: title_str.clone(),
            title: Some(title_str),
            preparsed: true,
            ..Self::default()
        }
    }

    pub fn field_value(&self, id: MetadataFieldId) -> Option<&str> {
        match id {
            MetadataFieldId::Title => self.title.as_deref(),
            MetadataFieldId::Artist => self.artist.as_deref(),
            MetadataFieldId::Album => self.album.as_deref(),
            MetadataFieldId::Genre => self.genre.as_deref(),
            MetadataFieldId::TrackNumber => self.track_number.as_deref(),
            MetadataFieldId::Date => self.date.as_deref(),
            MetadataFieldId::Actors => self.actors.as_deref(),
            MetadataFieldId::Director => self.director.as_deref(),
            MetadataFieldId::ShowName => self.show_name.as_deref(),
            MetadataFieldId::Copyright => self.copyright.as_deref(),
            MetadataFieldId::Publisher => self.publisher.as_deref(),
            MetadataFieldId::Language => self.language.as_deref(),
            MetadataFieldId::ContentDescription => self.content_description.as_deref(),
            MetadataFieldId::DecodedMrl => self.decoded_mrl.as_deref(),
            MetadataFieldId::TrackTotal => self.track_total.as_deref(),
            MetadataFieldId::Season => self.season.as_deref(),
            MetadataFieldId::Episode => self.episode.as_deref(),
            MetadataFieldId::NowPlaying => self.now_playing.as_deref(),
            MetadataFieldId::EncodedBy => self.encoded_by.as_deref(),
        }
    }

    pub fn set_field_value(&mut self, id: MetadataFieldId, value: String) {
        match id {
            MetadataFieldId::Title => self.title = Some(value),
            MetadataFieldId::Artist => self.artist = Some(value),
            MetadataFieldId::Album => self.album = Some(value),
            MetadataFieldId::Genre => self.genre = Some(value),
            MetadataFieldId::TrackNumber => self.track_number = Some(value),
            MetadataFieldId::Date => self.date = Some(value),
            MetadataFieldId::Actors => self.actors = Some(value),
            MetadataFieldId::Director => self.director = Some(value),
            MetadataFieldId::ShowName => self.show_name = Some(value),
            MetadataFieldId::Copyright => self.copyright = Some(value),
            MetadataFieldId::Publisher => self.publisher = Some(value),
            MetadataFieldId::Language => self.language = Some(value),
            MetadataFieldId::ContentDescription => self.content_description = Some(value),
            MetadataFieldId::DecodedMrl => self.decoded_mrl = Some(value),
            MetadataFieldId::TrackTotal => self.track_total = Some(value),
            MetadataFieldId::Season => self.season = Some(value),
            MetadataFieldId::Episode => self.episode = Some(value),
            MetadataFieldId::NowPlaying => self.now_playing = Some(value),
            MetadataFieldId::EncodedBy => self.encoded_by = Some(value),
        }
    }

    /// Exports current metadata into a `VlcMeta` container.
    pub fn to_vlc_meta(&self) -> VlcMeta {
        let mut meta = VlcMeta::new();
        for &id in MetadataFieldId::ALL_FIELDS {
            if let Some(val) = self.field_value(id) {
                meta.set(id.dict_key(), val);
            }
        }
        meta
    }

    /// Simulates `[inputItem parseInputItem]`.
    pub fn parse_input_item(&mut self) {
        self.preparsed = true;
    }

    /// Simulates `[inputItem writeMetadataToFile]`.
    pub fn write_metadata_to_file(&mut self) {
        self.metadata_writes += 1;
    }
}

/// Library item wrapper (`VLCLibraryRepresentedItem`) carrying nested media items.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct LibraryRepresentedItem {
    pub media_items: Vec<InputItem>,
}

/// Outcome of `commonInputItemData(representedInputItems)`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum CommonInputData {
    SingleItem(InputItem),
    CommonDictionary(HashMap<String, String>),
}

/// Aggregates common metadata across multiple `InputItem`s (`commonInputItemData`).
pub fn common_input_item_data(items: &[InputItem]) -> CommonInputData {
    if items.len() == 1 {
        return CommonInputData::SingleItem(items[0].clone());
    }

    let mut dict = HashMap::new();
    if items.is_empty() {
        return CommonInputData::CommonDictionary(dict);
    }

    for &field in MetadataFieldId::ALL_FIELDS {
        let first = items[0].field_value(field);
        let all_equal = items[1..].iter().all(|item| item.field_value(field) == first);
        if all_equal {
            if let Some(val) = first {
                dict.insert(field.dict_key().to_owned(), val.to_owned());
            }
        } else {
            dict.insert(
                field.dict_key().to_owned(),
                VLC_INPUT_ITEM_COMMON_DATA_DIFFERING_FLAG.to_owned(),
            );
        }
    }

    CommonInputData::CommonDictionary(dict)
}

/// Square-grid frame rectangle matching `NSImage+VLCAdditions` grid framing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArtworkFrame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Composite or single artwork state stored by the controller.
#[derive(Debug, Clone, PartialEq)]
pub enum ArtworkImage {
    NoArt,
    SingleUrl(String),
    CompositeGrid {
        sources: Vec<String>,
        frames: Vec<ArtworkFrame>,
        width: f64,
        height: f64,
    },
}

/// Computes square-grid tile frames (`framesForCompositeImageSquareGridWithImages:size:gridItemCount:`).
pub fn frames_for_composite_square_grid(
    artwork_width: f64,
    artwork_height: f64,
    item_count: usize,
) -> Vec<ArtworkFrame> {
    if item_count == 0 {
        return Vec::new();
    }
    let cols = (item_count as f64).sqrt().ceil() as usize;
    let rows = (item_count + cols - 1) / cols;
    let cell_w = artwork_width / (cols as f64);
    let cell_h = artwork_height / (rows as f64);

    let mut frames = Vec::with_capacity(item_count);
    for idx in 0..item_count {
        let col = idx % cols;
        let row = idx / cols;
        frames.push(ArtworkFrame {
            x: (col as f64) * cell_w,
            y: (row as f64) * cell_h,
            width: cell_w,
            height: cell_h,
        });
    }
    frames
}

/// Menu entry produced by `copyMrl:` when multiple items are selected.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CopyMrlMenuItem {
    pub title: String,
    pub mrl: String,
}

/// Result of invoking `copyMrl:`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum CopyMrlAction {
    NoSelection,
    CopiedToClipboard(String),
    ShowChoiceMenu(Vec<CopyMrlMenuItem>),
}

/// Alert payload produced by `saveMetaData:` when no represented items exist.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SaveMetadataAlert {
    pub message_text: String,
    pub informative_text: String,
    pub button_title: String,
}

/// Pure-Rust controller mirroring `VLCInformationWindowController`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcInformationWindowController {
    pub main_menu_instance: bool,
    pub statistics_enabled: bool,
    pub window_visible: bool,
    pub window_is_key: bool,
    pub window_level: i64,
    pub window_title: String,
    pub segment_count: usize,
    pub artwork_button_height: f64,
    pub save_metadata_button_enabled: bool,
    pub labels: InformationLabels,
    pub fields: MetadataFields,
    pub stats_fields: StatisticsPanelFields,
    pub represented_input_items: Vec<InputItem>,
    pub root_codec_information_item: VlcCodecInformationTreeItem,
    pub artwork: ArtworkImage,
    pub new_artwork_url: Option<String>,
    pub clipboard_mrl: Option<String>,
    pub media_library_reload_count: usize,
}

impl Default for VlcInformationWindowController {
    fn default() -> Self {
        Self::new(false, true)
    }
}

impl VlcInformationWindowController {
    /// Creates a new controller and performs `awakeFromNib` initialization.
    pub fn new(main_menu_instance: bool, statistics_enabled: bool) -> Self {
        let mut controller = Self {
            main_menu_instance,
            statistics_enabled,
            window_visible: false,
            window_is_key: false,
            window_level: 0,
            window_title: String::new(),
            segment_count: 3,
            artwork_button_height: 0.0,
            save_metadata_button_enabled: false,
            labels: InformationLabels::default(),
            fields: MetadataFields::default(),
            stats_fields: StatisticsPanelFields::default(),
            represented_input_items: Vec::new(),
            root_codec_information_item: VlcCodecInformationTreeItem::default(),
            artwork: ArtworkImage::NoArt,
            new_artwork_url: None,
            clipboard_mrl: None,
            media_library_reload_count: 0,
        };
        controller.awake_from_nib();
        controller
    }

    /// Mirrors `awakeFromNib` + `initStrings`.
    pub fn awake_from_nib(&mut self) {
        self.init_strings();

        if !self.statistics_enabled || !self.main_menu_instance {
            if self.segment_count >= 3 {
                self.segment_count = 2;
            }
        } else {
            self.init_media_panel_stats();
        }

        self.update_representation();
    }

    /// Mirrors `initStrings`.
    pub fn init_strings(&mut self) {
        self.labels = InformationLabels::default();
        self.window_title = self.labels.window_title.clone();
    }

    /// Mirrors `initMediaPanelStats`.
    pub fn init_media_panel_stats(&mut self) {
        self.stats_fields = StatisticsPanelFields::init_zero();
    }

    /// Mirrors `updateCocoaWindowLevel:`.
    pub fn update_cocoa_window_level(&mut self, window_level: i64) {
        if self.window_visible && self.window_level != window_level {
            self.window_level = window_level;
        }
    }

    /// Mirrors `toggleWindow:`.
    pub fn toggle_window(&mut self, current_status_window_level: i64) {
        if self.window_is_key {
            self.window_is_key = false;
            self.window_visible = false;
        } else {
            self.window_level = current_status_window_level;
            self.window_visible = true;
            self.window_is_key = true;
        }
    }

    /// Mirrors `copyMrl:`.
    pub fn copy_mrl(&mut self) -> CopyMrlAction {
        if self.represented_input_items.is_empty() {
            CopyMrlAction::NoSelection
        } else if self.represented_input_items.len() == 1 {
            let mrl = self.represented_input_items[0].mrl.clone();
            self.clipboard_mrl = Some(mrl.clone());
            CopyMrlAction::CopiedToClipboard(mrl)
        } else {
            let items = self
                .represented_input_items
                .iter()
                .map(|item| CopyMrlMenuItem {
                    title: item.title.clone().unwrap_or_else(|| item.name.clone()),
                    mrl: item.mrl.clone(),
                })
                .collect();
            CopyMrlAction::ShowChoiceMenu(items)
        }
    }

    /// Mirrors `copyMrlFromMenuItem:`.
    pub fn copy_mrl_from_menu_item(&mut self, item: &InputItem) -> String {
        self.clipboard_mrl = Some(item.mrl.clone());
        item.mrl.clone()
    }

    /// Mirrors `setRepresentedInputItems:`.
    pub fn set_represented_input_items(&mut self, items: Vec<InputItem>) -> VlcResult<()> {
        if items.is_empty() {
            return Err(VlcError::InvalidArg(
                "representedInputItems must not be empty".to_owned(),
            ));
        }
        if items == self.represented_input_items {
            return Ok(());
        }

        let artwork_sources: Vec<String> = items
            .iter()
            .filter_map(|item| item.small_artwork_mrl.clone().or_else(|| item.artwork_url.clone()))
            .collect();

        self.represented_input_items = items;
        self.artwork = self.build_artwork_from_sources(&artwork_sources);
        self.update_representation();
        Ok(())
    }

    /// Mirrors `setRepresentedMediaLibraryItems:`.
    pub fn set_represented_media_library_items(
        &mut self,
        library_items: &[LibraryRepresentedItem],
    ) -> VlcResult<()> {
        let mut input_items = Vec::new();
        let mut seen_artworks = HashSet::new();
        let mut artwork_sources = Vec::new();

        for represented in library_items {
            for media_item in &represented.media_items {
                input_items.push(media_item.clone());
                if let Some(mrl) = &media_item.small_artwork_mrl {
                    if seen_artworks.insert(mrl.clone()) {
                        artwork_sources.push(mrl.clone());
                    }
                }
            }
        }

        if input_items.is_empty() {
            return Err(VlcError::InvalidArg(
                "representedMediaLibraryItems yielded zero input items".to_owned(),
            ));
        }

        self.represented_input_items = input_items;
        self.artwork = self.build_artwork_from_sources(&artwork_sources);
        self.update_representation();
        Ok(())
    }

    fn build_artwork_from_sources(&self, sources: &[String]) -> ArtworkImage {
        if sources.is_empty() {
            return ArtworkImage::NoArt;
        }
        let dim = if self.artwork_button_height == 0.0 {
            DEFAULT_ARTWORK_DIMENSION
        } else {
            self.artwork_button_height
        };
        let frames = frames_for_composite_square_grid(dim, dim, sources.len());
        ArtworkImage::CompositeGrid {
            sources: sources.to_vec(),
            frames,
            width: dim,
            height: dim,
        }
    }

    /// Mirrors `mediaItemWasParsed:`.
    pub fn media_item_was_parsed(&mut self) {
        self.update_representation();
    }

    /// Mirrors `updateStatistics:`.
    pub fn update_statistics(
        &mut self,
        current_playing_item: Option<&InputItem>,
        input_stats: &InputStats,
    ) -> VlcResult<()> {
        if self.represented_input_items.len() != 1 {
            return Err(VlcError::InvalidArg(
                "Should not be updating stats for many or zero items".to_owned(),
            ));
        }
        if !self.statistics_enabled {
            return Err(VlcError::Unsupported(
                "Statistics should not be updated when they are disabled".to_owned(),
            ));
        }

        if self.main_menu_instance {
            if let Some(current) = current_playing_item {
                if current.mrl != self.represented_input_items[0].mrl {
                    self.set_represented_input_items(vec![current.clone()])?;
                }
            }
        }

        self.stats_fields.apply_stats(input_stats);
        Ok(())
    }

    /// Mirrors `fillWindowWithInputItemData:`.
    pub fn fill_window_with_input_item_data(&mut self, index: usize) {
        if index >= self.represented_input_items.len() {
            return;
        }
        if !self.represented_input_items[index].preparsed {
            self.represented_input_items[index].parse_input_item();
        }

        let item = self.represented_input_items[index].clone();
        for &id in MetadataFieldId::ALL_FIELDS {
            let val = item.field_value(id).unwrap_or("");
            let tf = self.fields.get_mut(id);
            tf.placeholder_string.clear();
            tf.set_original_state_string(val);
        }

        if !self.main_menu_instance {
            if let Some(title) = &item.title {
                self.window_title = title.clone();
            }
        }
    }

    /// Mirrors `fillWindowWithDictionaryData:`.
    pub fn fill_window_with_dictionary_data(&mut self, dict: &HashMap<String, String>) {
        for &id in MetadataFieldId::ALL_FIELDS {
            let key = id.dict_key();
            let tf = self.fields.get_mut(id);
            match dict.get(key) {
                Some(v) if v == VLC_INPUT_ITEM_COMMON_DATA_DIFFERING_FLAG => {
                    tf.placeholder_string = "(Multiple values)".to_owned();
                    tf.set_original_state_string("");
                }
                Some(v) => {
                    tf.placeholder_string.clear();
                    tf.set_original_state_string(v);
                }
                None => {
                    tf.placeholder_string.clear();
                    tf.set_original_state_string("");
                }
            }
        }
    }

    /// Mirrors `updateRepresentation`.
    pub fn update_representation(&mut self) {
        self.save_metadata_button_enabled = false;
        self.new_artwork_url = None;

        if self.represented_input_items.is_empty() {
            for &id in MetadataFieldId::ALL_FIELDS {
                let tf = self.fields.get_mut(id);
                tf.placeholder_string.clear();
                tf.set_original_state_string("");
            }
            self.artwork = ArtworkImage::NoArt;
        } else if self.represented_input_items.len() == 1 {
            self.fill_window_with_input_item_data(0);
        } else {
            match common_input_item_data(&self.represented_input_items) {
                CommonInputData::SingleItem(item) => {
                    let _ = self.set_represented_input_items(vec![item]);
                    return;
                }
                CommonInputData::CommonDictionary(dict) => {
                    self.fill_window_with_dictionary_data(&dict);
                }
            }
        }

        self.update_streams_list();
    }

    /// Mirrors `updateStreamsForInputItems:`.
    pub fn update_streams_for_input_items(&mut self) {
        for item in &self.represented_input_items {
            let mut streams = Vec::new();
            for cat in &item.categories {
                if cat.hidden {
                    continue;
                }
                let infos = cat
                    .infos
                    .iter()
                    .map(|info| {
                        VlcCodecInformationTreeItem::new(
                            info.name.clone(),
                            info.value.clone(),
                            Vec::new(),
                        )
                    })
                    .collect();
                streams.push(VlcCodecInformationTreeItem::new(
                    cat.name.clone(),
                    String::new(),
                    infos,
                ));
            }
            self.root_codec_information_item.children = streams;
        }
    }

    /// Mirrors `updateStreamsList`.
    pub fn update_streams_list(&mut self) {
        self.root_codec_information_item = VlcCodecInformationTreeItem::default();
        if !self.represented_input_items.is_empty() {
            self.update_streams_for_input_items();
        }
    }

    /// Mirrors `controlTextDidChange:`.
    pub fn control_text_did_change(&mut self) {
        let settings_changed = self.fields.any_changed() || self.new_artwork_url.is_some();
        self.save_metadata_button_enabled = settings_changed;
    }

    /// Mirrors `saveInputItemsMetadata:`.
    pub fn save_input_items_metadata(&mut self) {
        let title_changed = self.fields.title.setting_changed();
        let title_val = self.fields.title.string_value.clone();
        let new_art = self.new_artwork_url.clone();

        let changed_readwrite: Vec<(MetadataFieldId, String)> = MetadataFieldId::READWRITE_FIELDS
            .iter()
            .filter_map(|&id| {
                let tf = self.fields.get(id);
                if tf.setting_changed() {
                    Some((id, tf.string_value.clone()))
                } else {
                    None
                }
            })
            .collect();

        for item in &mut self.represented_input_items {
            if title_changed {
                item.name = title_val.clone();
            }
            for (id, value) in &changed_readwrite {
                item.set_field_value(*id, value.clone());
            }
            if let Some(url) = &new_art {
                item.artwork_url = Some(url.clone());
            }
            item.write_metadata_to_file();
        }

        self.update_representation();
        self.media_library_reload_count += 1;
    }

    /// Mirrors `saveMetaData:`.
    pub fn save_metadata(&mut self) -> Result<(), SaveMetadataAlert> {
        if self.represented_input_items.is_empty() {
            Err(SaveMetadataAlert {
                message_text: "Error while saving meta".to_owned(),
                informative_text: "VLC was unable to save the meta data.".to_owned(),
                button_title: "OK".to_owned(),
            })
        } else {
            self.save_input_items_metadata();
            Ok(())
        }
    }

    /// Mirrors `chooseArtwork:` completion handler after file extension validation.
    pub fn choose_artwork(&mut self, file_url: &str) -> VlcResult<()> {
        let ext = file_url
            .rsplit('.')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if !ALLOWED_ARTWORK_EXTENSIONS.contains(&ext.as_str()) {
            return Err(VlcError::Unsupported(format!(
                "unsupported artwork extension: {ext}"
            )));
        }
        self.artwork = ArtworkImage::SingleUrl(file_url.to_owned());
        self.new_artwork_url = Some(file_url.to_owned());
        self.save_metadata_button_enabled = true;
        Ok(())
    }

    // --- NSOutlineViewDataSource & NSOutlineViewDelegate ---

    /// Mirrors `outlineView:numberOfChildrenOfItem:`.
    pub fn outline_number_of_children(
        &self,
        item: Option<&VlcCodecInformationTreeItem>,
    ) -> usize {
        match item {
            None => self.root_codec_information_item.children.len(),
            Some(node) => node.children.len(),
        }
    }

    /// Mirrors `outlineView:isItemExpandable:`.
    pub fn outline_is_item_expandable(
        &self,
        item: Option<&VlcCodecInformationTreeItem>,
    ) -> bool {
        item.is_some_and(VlcCodecInformationTreeItem::is_expandable)
    }

    /// Mirrors `outlineView:child:ofItem:`.
    pub fn outline_child_of_item<'a>(
        &'a self,
        index: usize,
        item: Option<&'a VlcCodecInformationTreeItem>,
    ) -> Option<&'a VlcCodecInformationTreeItem> {
        match item {
            None => self.root_codec_information_item.children.get(index),
            Some(node) => node.children.get(index),
        }
    }

    /// Mirrors `outlineView:objectValueForTableColumn:byItem:`.
    pub fn outline_object_value_for_column<'a>(
        &self,
        column_identifier: &str,
        item: Option<&'a VlcCodecInformationTreeItem>,
    ) -> &'a str {
        let Some(node) = item else {
            return "";
        };
        if column_identifier == "0" {
            &node.property_name
        } else {
            &node.property_value
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_window_init_and_toggle_level() {
        let mut ctrl = VlcInformationWindowController::new(false, true);
        assert_eq!(ctrl.segment_count, 2);
        assert_eq!(ctrl.window_title, "Media Information");
        assert!(!ctrl.window_visible);

        ctrl.toggle_window(5);
        assert!(ctrl.window_visible);
        assert!(ctrl.window_is_key);
        assert_eq!(ctrl.window_level, 5);

        ctrl.update_cocoa_window_level(12);
        assert_eq!(ctrl.window_level, 12);

        ctrl.toggle_window(99);
        assert!(!ctrl.window_visible);
        assert!(!ctrl.window_is_key);
    }

    #[test]
    fn test_statistics_initialization_and_formatting() {
        let mut ctrl = VlcInformationWindowController::new(true, true);
        assert_eq!(ctrl.segment_count, 3);
        assert_eq!(ctrl.stats_fields.input_read_bytes, "0.0 KiB");
        assert_eq!(ctrl.stats_fields.input_bitrate, "     0 kb/s");

        let item = InputItem::new("file:///movie.mkv", "Movie");
        ctrl.set_represented_input_items(vec![item]).unwrap();

        let stats = InputStats {
            input_read_bytes: 2048,
            input_read_packets: 42,
            input_bitrate: 1.5,
            demux_read_bytes: 1024,
            demux_read_packets: 21,
            demux_bitrate: 1.0,
            demux_corrupted: 1,
            demux_discontinuity: 2,
            decoded_video: 120,
            displayed_pictures: 118,
            late_pictures: 1,
            lost_pictures: 0,
            decoded_audio: 300,
            played_audio_buffers: 299,
            lost_audio_buffers: 1,
        };
        ctrl.update_statistics(None, &stats).unwrap();

        assert_eq!(ctrl.stats_fields.input_read_bytes, "       2 KiB");
        assert_eq!(ctrl.stats_fields.input_bitrate, " 12000 kb/s");
        assert_eq!(ctrl.stats_fields.demux_read_bytes, "       1 KiB");
        assert_eq!(ctrl.stats_fields.demux_bitrate, "  8000 kb/s");
        assert_eq!(ctrl.stats_fields.video_decoded, 120);
        assert_eq!(ctrl.stats_fields.lost_audio_buffers, 1);
    }

    #[test]
    fn test_multi_item_common_data_and_save_metadata() {
        let mut item_a = InputItem::new("file:///a.mp3", "Track A");
        item_a.artist = Some("Shared Band".to_owned());
        item_a.album = Some("Album 1".to_owned());

        let mut item_b = InputItem::new("file:///b.mp3", "Track B");
        item_b.artist = Some("Shared Band".to_owned());
        item_b.album = Some("Album 2".to_owned());

        let mut ctrl = VlcInformationWindowController::new(true, false);
        ctrl.set_represented_input_items(vec![item_a, item_b]).unwrap();

        assert_eq!(ctrl.fields.artist.string_value, "Shared Band");
        assert_eq!(ctrl.fields.album.placeholder_string, "(Multiple values)");
        assert_eq!(ctrl.fields.album.string_value, "");
        assert!(!ctrl.save_metadata_button_enabled);

        ctrl.fields.album.set_string_value("Unified Album");
        ctrl.control_text_did_change();
        assert!(ctrl.save_metadata_button_enabled);

        ctrl.save_metadata().unwrap();
        assert_eq!(ctrl.media_library_reload_count, 1);
        assert_eq!(ctrl.represented_input_items[0].album.as_deref(), Some("Unified Album"));
        assert_eq!(ctrl.represented_input_items[1].album.as_deref(), Some("Unified Album"));
        assert_eq!(ctrl.represented_input_items[0].metadata_writes, 1);
        assert!(!ctrl.save_metadata_button_enabled);
    }

    #[test]
    fn test_codec_outline_view_and_artwork_validation() {
        let mut item = InputItem::new("file:///clip.mp4", "Clip");
        item.categories = vec![
            InfoCategory {
                name: "Hidden".to_owned(),
                hidden: true,
                infos: vec![InfoEntry {
                    name: "Secret".to_owned(),
                    value: "1".to_owned(),
                }],
            },
            InfoCategory {
                name: "Stream 0".to_owned(),
                hidden: false,
                infos: vec![InfoEntry {
                    name: "Codec".to_owned(),
                    value: "H264 - MPEG-4 AVC".to_owned(),
                }],
            },
        ];

        let mut ctrl = VlcInformationWindowController::new(false, false);
        ctrl.set_represented_input_items(vec![item]).unwrap();

        assert_eq!(ctrl.outline_number_of_children(None), 1);
        let stream0 = ctrl.outline_child_of_item(0, None).unwrap();
        assert!(ctrl.outline_is_item_expandable(Some(stream0)));
        assert_eq!(ctrl.outline_object_value_for_column("0", Some(stream0)), "Stream 0");

        let codec = ctrl.outline_child_of_item(0, Some(stream0)).unwrap();
        assert_eq!(ctrl.outline_object_value_for_column("0", Some(codec)), "Codec");
        assert_eq!(
            ctrl.outline_object_value_for_column("1", Some(codec)),
            "H264 - MPEG-4 AVC"
        );

        assert!(ctrl.choose_artwork("file:///cover.exe").is_err());
        assert!(ctrl.choose_artwork("file:///cover.PNG").is_ok());
        assert!(ctrl.save_metadata_button_enabled);
    }
}
