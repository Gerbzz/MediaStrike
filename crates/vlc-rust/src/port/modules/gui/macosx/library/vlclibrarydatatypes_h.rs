//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryDataTypes.h`.
//!
//! Copyright (C) 2019 VLC authors and VideoLAN
//! Upstream authors: Felix Paul Kühne <fkuehne # videolan -dot- org>
//!
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version,
//! and aligned with VideoLAN's LGPL-2.1-or-later / GPL-2.0-or-later provenance.

use std::fmt;

use crate::prelude::*;

/// Uniform Type Identifier for dragged/serialized `VLCMediaLibraryMediaItem` instances.
pub const VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI: &str = "org.videolan.vlc.VLCMediaLibraryMediaItem";

/// Standard resolution width/height thresholds used by `VLCMediaLibraryTrack::resolution_label`.
pub const VLC_MEDIA_LIBRARY_8K_WIDTH: u32 = 7680;
pub const VLC_MEDIA_LIBRARY_8K_HEIGHT: u32 = 4320;
pub const VLC_MEDIA_LIBRARY_4K_WIDTH: u32 = 3840;
pub const VLC_MEDIA_LIBRARY_4K_HEIGHT: u32 = 2160;
pub const VLC_MEDIA_LIBRARY_1080P_WIDTH: u32 = 1920;
pub const VLC_MEDIA_LIBRARY_1080P_HEIGHT: u32 = 1080;
pub const VLC_MEDIA_LIBRARY_540P_WIDTH: u32 = 960;
pub const VLC_MEDIA_LIBRARY_540P_HEIGHT: u32 = 540;

/// Notification name constants used by `VlcMediaLibraryContainerItem`.
pub const VLC_MEDIA_LIBRARY_CONTAINER_UPDATED_NOTIFICATION: &str =
    "VLCMediaLibraryContainerUpdated";
pub const VLC_MEDIA_LIBRARY_CONTAINER_DELETED_NOTIFICATION: &str =
    "VLCMediaLibraryContainerDeleted";

/// Mirror of `vlc_ml_file_type_t` from `<vlc_media_library.h>`.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlFileType {
    #[default]
    Unknown = 0,
    Main = 1,
    Part = 2,
    Soundtrack = 3,
    Subtitle = 4,
    Playlist = 5,
}

impl VlcMlFileType {
    /// Converts a raw `vlc_ml_file_type_t` discriminant.
    pub const fn from_raw(raw: u32) -> Option<Self> {
        match raw {
            0 => Some(Self::Unknown),
            1 => Some(Self::Main),
            2 => Some(Self::Part),
            3 => Some(Self::Soundtrack),
            4 => Some(Self::Subtitle),
            5 => Some(Self::Playlist),
            _ => None,
        }
    }

    /// Returns a human-readable label matching `[VLCMediaLibraryFile readableFileType]`.
    pub const fn readable_name(self) -> &'static str {
        match self {
            Self::Main => "Main",
            Self::Part => "Part",
            Self::Playlist => "Playlist",
            Self::Subtitle => "Subtitle",
            Self::Soundtrack => "Soundtrack",
            Self::Unknown => "Unknown",
        }
    }
}

/// Mirror of `vlc_ml_track_type_t` from `<vlc_media_library.h>`.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlTrackType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
    Subtitle = 3,
}

impl VlcMlTrackType {
    /// Converts a raw `vlc_ml_track_type_t` discriminant.
    pub const fn from_raw(raw: u32) -> Option<Self> {
        match raw {
            0 => Some(Self::Unknown),
            1 => Some(Self::Video),
            2 => Some(Self::Audio),
            3 => Some(Self::Subtitle),
            _ => None,
        }
    }

    /// Returns a human-readable label matching `[VLCMediaLibraryTrack readableTrackType]`.
    pub const fn readable_name(self) -> &'static str {
        match self {
            Self::Audio => "Audio",
            Self::Video => "Video",
            Self::Subtitle => "Subtitle",
            Self::Unknown => "Unknown",
        }
    }

    /// Maps the media library track type to `crate::prelude::EsCategory`.
    pub const fn es_category(self) -> EsCategory {
        match self {
            Self::Unknown => EsCategory::Unknown,
            Self::Video => EsCategory::Video,
            Self::Audio => EsCategory::Audio,
            Self::Subtitle => EsCategory::Spu,
        }
    }
}

/// Mirror of `vlc_ml_media_type_t` from `<vlc_media_library.h>`.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
}

impl VlcMlMediaType {
    /// Converts a raw `vlc_ml_media_type_t` discriminant.
    pub const fn from_raw(raw: u32) -> Option<Self> {
        match raw {
            0 => Some(Self::Unknown),
            1 => Some(Self::Video),
            2 => Some(Self::Audio),
            _ => None,
        }
    }

    /// Returns a human-readable media type string.
    pub const fn readable_name(self) -> &'static str {
        match self {
            Self::Video => "Video",
            Self::Audio => "Audio",
            Self::Unknown => "Unknown",
        }
    }
}

/// Mirror of `vlc_ml_media_subtype_t` from `<vlc_media_library.h>`.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaSubType {
    #[default]
    Unknown = 0,
    ShowEpisode = 1,
    Movie = 2,
    AlbumTrack = 3,
}

impl VlcMlMediaSubType {
    /// Converts a raw `vlc_ml_media_subtype_t` discriminant.
    pub const fn from_raw(raw: u32) -> Option<Self> {
        match raw {
            0 => Some(Self::Unknown),
            1 => Some(Self::ShowEpisode),
            2 => Some(Self::Movie),
            3 => Some(Self::AlbumTrack),
            _ => None,
        }
    }

    /// Returns a human-readable media subtype string.
    pub const fn readable_name(self) -> &'static str {
        match self {
            Self::ShowEpisode => "Show Episode",
            Self::Movie => "Movie",
            Self::AlbumTrack => "Album Track",
            Self::Unknown => "Unknown",
        }
    }
}

/// Port of `VLCMediaLibraryParentGroupType` extending `enum vlc_ml_parent_type`.
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMediaLibraryParentGroupType {
    #[default]
    Unknown = 0,
    Album = 1,
    Artist = 2,
    Show = 3,
    Genre = 4,
    Group = 5,
    Folder = 6,
    Playlist = 7,
    // Additional types over vlc_ml_parent_type below
    AudioLibrary = 8,
    RecentAudios = 9,
    // Home's video groups are contiguous from RecentVideos to VideoLibrary.
    RecentVideos = 10,
    VideoLibrary = 11,
    RecentlyAddedVideos = 12,
    RecentlyAddedAudios = 13,
    FavoriteAudios = 14,
    MostPlayedAudios = 15,
    /// This should be last.
    AllFavorites = 16,
}

impl VlcMediaLibraryParentGroupType {
    /// Converts a raw `NSUInteger` / `vlc_ml_parent_type` value.
    pub const fn from_raw(raw: usize) -> Option<Self> {
        match raw {
            0 => Some(Self::Unknown),
            1 => Some(Self::Album),
            2 => Some(Self::Artist),
            3 => Some(Self::Show),
            4 => Some(Self::Genre),
            5 => Some(Self::Group),
            6 => Some(Self::Folder),
            7 => Some(Self::Playlist),
            8 => Some(Self::AudioLibrary),
            9 => Some(Self::RecentAudios),
            10 => Some(Self::RecentVideos),
            11 => Some(Self::VideoLibrary),
            12 => Some(Self::RecentlyAddedVideos),
            13 => Some(Self::RecentlyAddedAudios),
            14 => Some(Self::FavoriteAudios),
            15 => Some(Self::MostPlayedAudios),
            16 => Some(Self::AllFavorites),
            _ => None,
        }
    }

    /// Returns `true` if this type belongs to Home's contiguous video group range (`RecentVideos..=VideoLibrary`).
    pub const fn is_home_video_group(self) -> bool {
        let v = self as usize;
        v >= Self::RecentVideos as usize && v <= Self::VideoLibrary as usize
    }

    /// Returns `true` if this type maps directly to an upstream `vlc_ml_parent_type`.
    pub const fn is_core_ml_parent_type(self) -> bool {
        (self as usize) <= Self::Playlist as usize
    }
}

/// Port of `VLCMediaLibraryFile` (`vlc_ml_file_t` wrapper).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMediaLibraryFile {
    pub mrl: String,
    pub file_type: VlcMlFileType,
    pub external: bool,
    pub removable: bool,
    pub present: bool,
    pub last_modification_date: i64,
}

impl VlcMediaLibraryFile {
    /// Creates a new `VlcMediaLibraryFile` descriptor.
    pub fn new(
        mrl: impl Into<String>,
        file_type: VlcMlFileType,
        external: bool,
        removable: bool,
        present: bool,
        last_modification_date: i64,
    ) -> Self {
        Self {
            mrl: mrl.into(),
            file_type,
            external,
            removable,
            present,
            last_modification_date,
        }
    }

    /// Returns the URL string corresponding to `mrl`.
    pub fn file_url(&self) -> &str {
        &self.mrl
    }

    /// Returns the human-readable file type string.
    pub const fn readable_file_type(&self) -> &'static str {
        self.file_type.readable_name()
    }
}

impl fmt::Display for VlcMediaLibraryFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VlcMediaLibraryFile — type: {}, MRL: {}",
            self.file_type.readable_name(),
            self.mrl
        )
    }
}

/// Port of `VLCMediaLibraryTrack` (`vlc_ml_media_track_t` wrapper).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMediaLibraryTrack {
    pub codec: String,
    pub language: String,
    pub track_description: String,
    pub resolution_label: Option<String>,
    pub track_type: VlcMlTrackType,
    pub bitrate: u32,
    pub number_of_audio_channels: u32,
    pub audio_sample_rate: u32,
    pub video_height: u32,
    pub video_width: u32,
    pub source_aspect_ratio: u32,
    pub source_aspect_ratio_denominator: u32,
    pub frame_rate: u32,
    pub frame_rate_denominator: u32,
}

impl VlcMediaLibraryTrack {
    /// Computes the resolution badge (`"8K"`, `"4K"`, `"HD"`, `"SD"`) for video dimensions,
    /// matching `[VLCMediaLibraryTrack initWithTrack:]`.
    pub fn compute_resolution_label(width: u32, height: u32) -> Option<&'static str> {
        let real_height = width.min(height) as f64;
        let real_width = width.max(height) as f64;
        let aspect = 16.0_f64 / 9.0_f64;

        if real_height >= VLC_MEDIA_LIBRARY_8K_HEIGHT as f64
            || real_width >= (VLC_MEDIA_LIBRARY_8K_HEIGHT as f64) * aspect
        {
            Some("8K")
        } else if real_height >= VLC_MEDIA_LIBRARY_4K_HEIGHT as f64
            || real_width >= (VLC_MEDIA_LIBRARY_4K_HEIGHT as f64) * aspect
        {
            Some("4K")
        } else if real_height >= VLC_MEDIA_LIBRARY_1080P_HEIGHT as f64
            || real_width >= (VLC_MEDIA_LIBRARY_1080P_HEIGHT as f64) * aspect
        {
            Some("HD")
        } else if real_height >= VLC_MEDIA_LIBRARY_540P_HEIGHT as f64
            || real_width >= (VLC_MEDIA_LIBRARY_540P_HEIGHT as f64) * aspect
        {
            Some("SD")
        } else {
            None
        }
    }

    /// Creates a video track and automatically populates `resolution_label`.
    pub fn new_video(
        codec: impl Into<String>,
        language: impl Into<String>,
        track_description: impl Into<String>,
        bitrate: u32,
        video_width: u32,
        video_height: u32,
        sar: VlcRational,
        fps: VlcRational,
    ) -> Self {
        Self {
            codec: codec.into(),
            language: language.into(),
            track_description: track_description.into(),
            resolution_label: Self::compute_resolution_label(video_width, video_height)
                .map(str::to_owned),
            track_type: VlcMlTrackType::Video,
            bitrate,
            number_of_audio_channels: 0,
            audio_sample_rate: 0,
            video_height,
            video_width,
            source_aspect_ratio: sar.num,
            source_aspect_ratio_denominator: sar.den,
            frame_rate: fps.num,
            frame_rate_denominator: fps.den,
        }
    }

    /// Creates an audio track.
    pub fn new_audio(
        codec: impl Into<String>,
        language: impl Into<String>,
        track_description: impl Into<String>,
        bitrate: u32,
        channels: u32,
        sample_rate: u32,
    ) -> Self {
        Self {
            codec: codec.into(),
            language: language.into(),
            track_description: track_description.into(),
            resolution_label: None,
            track_type: VlcMlTrackType::Audio,
            bitrate,
            number_of_audio_channels: channels,
            audio_sample_rate: sample_rate,
            ..Self::default()
        }
    }

    /// Returns the source aspect ratio as a `VlcRational`.
    pub const fn source_aspect_ratio_rational(&self) -> VlcRational {
        VlcRational::new(self.source_aspect_ratio, self.source_aspect_ratio_denominator)
    }

    /// Returns the frame rate as a `VlcRational`.
    pub const fn frame_rate_rational(&self) -> VlcRational {
        VlcRational::new(self.frame_rate, self.frame_rate_denominator)
    }

    /// Parses the first 4 ASCII bytes of `codec` as a `VlcFourcc` if 4 bytes are present.
    pub fn codec_fourcc(&self) -> Option<VlcFourcc> {
        let bytes = self.codec.as_bytes();
        if bytes.len() == 4 {
            Some(VlcFourcc::from_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
        } else {
            None
        }
    }

    /// Returns a readable track type string matching `[VLCMediaLibraryTrack readableTrackType]`.
    pub const fn readable_track_type(&self) -> &'static str {
        self.track_type.readable_name()
    }
}

/// Port of `VLCMediaLibraryShowEpisode` (`vlc_ml_show_episode_t` wrapper).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMediaLibraryShowEpisode {
    pub summary: String,
    pub tvdb_id: String,
    pub episode_number: u32,
    pub season_number: u32,
}

/// Port of `VLCLocallyManipulableItemProtocol`.
pub trait VlcLocallyManipulableItem {
    /// Reveals the backing item in the platform file manager.
    fn reveal_in_finder(&self) -> VlcResult<()>;

    /// Moves the backing item to the system trash.
    fn move_to_trash(&mut self) -> VlcResult<()>;
}

/// Port of `VLCMediaLibraryItemProtocol`.
pub trait VlcMediaLibraryItem: VlcLocallyManipulableItem {
    fn library_id(&self) -> i64;
    fn small_artwork_generated(&self) -> bool;
    fn small_artwork_mrl(&self) -> &str;
    fn display_string(&self) -> &str;
    fn is_file_backed(&self) -> bool;
    fn primary_detail_string(&self) -> &str;
    fn secondary_detail_string(&self) -> &str;
    fn duration_string(&self) -> &str;
    fn first_media_item(&self) -> Option<&VlcMediaLibraryMediaItem>;
    fn media_items(&self) -> &[VlcMediaLibraryMediaItem];
    fn primary_actionable_detail(&self) -> bool;
    fn primary_actionable_detail_library_item(&self) -> Option<&dyn VlcMediaLibraryItem>;
    fn secondary_actionable_detail(&self) -> bool;
    fn secondary_actionable_detail_library_item(&self) -> Option<&dyn VlcMediaLibraryItem>;
    fn labels(&self) -> &[String];
    fn favorited(&self) -> bool;

    fn set_favorite(&mut self, favorite: bool) -> VlcResult<()>;

    fn toggle_favorite(&mut self) -> VlcResult<bool> {
        let next = !self.favorited();
        self.set_favorite(next)?;
        Ok(next)
    }

    fn enumerate_media_items<F>(&self, mut media_item_block: F)
    where
        Self: Sized,
        F: FnMut(&VlcMediaLibraryMediaItem, &mut bool),
    {
        let mut stop = false;
        for item in self.media_items() {
            media_item_block(item, &mut stop);
            if stop {
                break;
            }
        }
    }

    fn iterate_media_items<F>(&self, mut media_item_block: F)
    where
        Self: Sized,
        F: FnMut(&VlcMediaLibraryMediaItem),
    {
        for item in self.media_items() {
            media_item_block(item);
        }
    }
}

/// Port of `VLCMediaLibraryContainerItem`.
pub trait VlcMediaLibraryContainerItem: VlcMediaLibraryItem {
    fn container_updated_notification(&self) -> &'static str;
    fn container_deleted_notification(&self) -> &'static str;
}

/// Port of `VLCMediaLibraryAudioGroupProtocol`.
pub trait VlcMediaLibraryAudioGroup: VlcMediaLibraryItem {
    fn number_of_tracks(&self) -> u32;
    fn artists(&self) -> &[VlcMediaLibraryArtist];
    fn albums(&self) -> &[VlcMediaLibraryAlbum];
    fn genres(&self) -> &[VlcMediaLibraryGenre];
    fn matching_parent_type(&self) -> VlcMediaLibraryParentGroupType;
}

/// Shared state backing `VLCAbstractMediaLibraryItem` and derived library items.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryItemBase {
    pub library_id: i64,
    pub small_artwork_generated: bool,
    pub small_artwork_mrl: String,
    pub display_string: String,
    pub is_file_backed: bool,
    pub primary_detail_string: String,
    pub secondary_detail_string: String,
    pub duration_string: String,
    pub media_items: Vec<VlcMediaLibraryMediaItem>,
    pub primary_actionable_detail: bool,
    pub secondary_actionable_detail: bool,
    pub labels: Vec<String>,
    pub favorited: bool,
    pub trashed: bool,
}

impl Default for VlcMediaLibraryItemBase {
    fn default() -> Self {
        Self {
            library_id: 0,
            small_artwork_generated: false,
            small_artwork_mrl: String::new(),
            display_string: String::new(),
            is_file_backed: true,
            primary_detail_string: String::new(),
            secondary_detail_string: String::new(),
            duration_string: String::new(),
            media_items: Vec::new(),
            primary_actionable_detail: false,
            secondary_actionable_detail: false,
            labels: Vec::new(),
            favorited: false,
            trashed: false,
        }
    }
}

/// Formats a millisecond duration as `MM:SS` or `HH:MM:SS` for library display strings.
pub fn format_library_duration_ms(duration_ms: i64) -> String {
    if duration_ms <= 0 {
        return "00:00".to_string();
    }
    let total_secs = duration_ms / 1_000;
    let hours = total_secs / 3_600;
    let mins = (total_secs % 3_600) / 60;
    let secs = total_secs % 60;
    if hours > 0 {
        format!("{hours:02}:{mins:02}:{secs:02}")
    } else {
        format!("{mins:02}:{secs:02}")
    }
}

/// Formats a list of genres into a concise display string matching `genreArrayDisplayString`.
pub fn format_genre_list(genres: &[VlcMediaLibraryGenre]) -> String {
    match genres.len() {
        0 => String::new(),
        1 => genres[0].name.clone(),
        2 => format!("{} and {}", genres[0].name, genres[1].name),
        n => format!("{}, {}, and {} other genres", genres[0].name, genres[1].name, n - 2),
    }
}

/// Port of `VLCMediaLibraryArtist`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMediaLibraryArtist {
    pub base: VlcMediaLibraryItemBase,
    pub name: String,
    pub genre_string: String,
    pub short_biography: String,
    pub music_brainz_id: String,
    pub number_of_albums: u32,
    pub number_of_tracks: u32,
    pub number_of_present_tracks: u32,
    pub artists: Vec<VlcMediaLibraryArtist>,
    pub albums: Vec<VlcMediaLibraryAlbum>,
    pub genres: Vec<VlcMediaLibraryGenre>,
}

impl VlcLocallyManipulableItem for VlcMediaLibraryArtist {
    fn reveal_in_finder(&self) -> VlcResult<()> {
        if self.base.is_file_backed && !self.base.trashed {
            Ok(())
        } else {
            Err(VlcError::NotFound("artist has no local file backing".into()))
        }
    }

    fn move_to_trash(&mut self) -> VlcResult<()> {
        self.base.trashed = true;
        Ok(())
    }
}

impl VlcMediaLibraryItem for VlcMediaLibraryArtist {
    fn library_id(&self) -> i64 {
        self.base.library_id
    }
    fn small_artwork_generated(&self) -> bool {
        self.base.small_artwork_generated
    }
    fn small_artwork_mrl(&self) -> &str {
        &self.base.small_artwork_mrl
    }
    fn display_string(&self) -> &str {
        if self.base.display_string.is_empty() {
            &self.name
        } else {
            &self.base.display_string
        }
    }
    fn is_file_backed(&self) -> bool {
        self.base.is_file_backed
    }
    fn primary_detail_string(&self) -> &str {
        &self.base.primary_detail_string
    }
    fn secondary_detail_string(&self) -> &str {
        &self.base.secondary_detail_string
    }
    fn duration_string(&self) -> &str {
        &self.base.duration_string
    }
    fn first_media_item(&self) -> Option<&VlcMediaLibraryMediaItem> {
        self.base.media_items.first()
    }
    fn media_items(&self) -> &[VlcMediaLibraryMediaItem] {
        &self.base.media_items
    }
    fn primary_actionable_detail(&self) -> bool {
        self.base.primary_actionable_detail
    }
    fn primary_actionable_detail_library_item(&self) -> Option<&dyn VlcMediaLibraryItem> {
        None
    }
    fn secondary_actionable_detail(&self) -> bool {
        self.base.secondary_actionable_detail
    }
    fn secondary_actionable_detail_library_item(&self) -> Option<&dyn VlcMediaLibraryItem> {
        None
    }
    fn labels(&self) -> &[String] {
        &self.base.labels
    }
    fn favorited(&self) -> bool {
        self.base.favorited
    }
    fn set_favorite(&mut self, favorite: bool) -> VlcResult<()> {
        self.base.favorited = favorite;
        Ok(())
    }
}

impl VlcMediaLibraryContainerItem for VlcMediaLibraryArtist {
    fn container_updated_notification(&self) -> &'static str {
        VLC_MEDIA_LIBRARY_CONTAINER_UPDATED_NOTIFICATION
    }
    fn container_deleted_notification(&self) -> &'static str {
        VLC_MEDIA_LIBRARY_CONTAINER_DELETED_NOTIFICATION
    }
}

impl VlcMediaLibraryAudioGroup for VlcMediaLibraryArtist {
    fn number_of_tracks(&self) -> u32 {
        self.number_of_tracks
    }
    fn artists(&self) -> &[VlcMediaLibraryArtist] {
        &self.artists
    }
    fn albums(&self) -> &[VlcMediaLibraryAlbum] {
        &self.albums
    }
    fn genres(&self) -> &[VlcMediaLibraryGenre] {
        &self.genres
    }
    fn matching_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        VlcMediaLibraryParentGroupType::Artist
    }
}

/// Port of `VLCMediaLibraryAlbum`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMediaLibraryAlbum {
    pub base: VlcMediaLibraryItemBase,
    pub title: String,
    pub summary: String,
    pub artist_name: String,
    pub genre_string: String,
    pub artist_id: i64,
    /// Duration in milliseconds.
    pub duration: i64,
    pub year: u32,
    pub number_of_tracks: u32,
    pub number_of_present_tracks: u32,
    pub artists: Vec<VlcMediaLibraryArtist>,
    pub albums: Vec<VlcMediaLibraryAlbum>,
    pub genres: Vec<VlcMediaLibraryGenre>,
}

impl VlcMediaLibraryAlbum {
    /// Converts the album duration (ms) to a `VlcTick`.
    pub const fn duration_tick(&self) -> VlcTick {
        vlc_tick_from_ms(self.duration)
    }
}

impl VlcLocallyManipulableItem for VlcMediaLibraryAlbum {
    fn reveal_in_finder(&self) -> VlcResult<()> {
        if self.base.is_file_backed && !self.base.trashed {
            Ok(())
        } else {
            Err(VlcError::NotFound("album has no local file backing".into()))
        }
    }

    fn move_to_trash(&mut self) -> VlcResult<()> {
        self.base.trashed = true;
        Ok(())
    }
}

impl VlcMediaLibraryItem for VlcMediaLibraryAlbum {
    fn library_id(&self) -> i64 {
        self.base.library_id
    }
    fn small_artwork_generated(&self) -> bool {
        self.base.small_artwork_generated
    }
    fn small_artwork_mrl(&self) -> &str {
        &self.base.small_artwork_mrl
    }
    fn display_string(&self) -> &str {
        if self.base.display_string.is_empty() {
            &self.title
        } else {
            &self.base.display_string
        }
    }
    fn is_file_backed(&self) -> bool {
        self.base.is_file_backed
    }
    fn primary_detail_string(&self) -> &str {
        if self.base.primary_detail_string.is_empty() {
            &self.artist_name
        } else {
            &self.base.primary_detail_string
        }
    }
    fn secondary_detail_string(&self) -> &str {
        &self.base.secondary_detail_string
    }
    fn duration_string(&self) -> &str {
        &self.base.duration_string
    }
    fn first_media_item(&self) -> Option<&VlcMediaLibraryMediaItem> {
        self.base.media_items.first()
    }
    fn media_items(&self) -> &[VlcMediaLibraryMediaItem] {
        &self.base.media_items
    }
    fn primary_actionable_detail(&self) -> bool {
        self.base.primary_actionable_detail
    }
    fn primary_actionable_detail_library_item(&self) -> Option<&dyn VlcMediaLibraryItem> {
        self.artists.first().map(|a| a as &dyn VlcMediaLibraryItem)
    }
    fn secondary_actionable_detail(&self) -> bool {
        self.base.secondary_actionable_detail
    }
    fn secondary_actionable_detail_library_item(&self) -> Option<&dyn VlcMediaLibraryItem> {
        None
    }
    fn labels(&self) -> &[String] {
        &self.base.labels
    }
    fn favorited(&self) -> bool {
        self.base.favorited
    }
    fn set_favorite(&mut self, favorite: bool) -> VlcResult<()> {
        self.base.favorited = favorite;
        Ok(())
    }
}

impl VlcMediaLibraryContainerItem for VlcMediaLibraryAlbum {
    fn container_updated_notification(&self) -> &'static str {
        VLC_MEDIA_LIBRARY_CONTAINER_UPDATED_NOTIFICATION
    }
    fn container_deleted_notification(&self) -> &'static str {
        VLC_MEDIA_LIBRARY_CONTAINER_DELETED_NOTIFICATION
    }
}

impl VlcMediaLibraryAudioGroup for VlcMediaLibraryAlbum {
    fn number_of_tracks(&self) -> u32 {
        self.number_of_tracks
    }
    fn artists(&self) -> &[VlcMediaLibraryArtist] {
        &self.artists
    }
    fn albums(&self) -> &[VlcMediaLibraryAlbum] {
        &self.albums
    }
    fn genres(&self) -> &[VlcMediaLibraryGenre] {
        &self.genres
    }
    fn matching_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        VlcMediaLibraryParentGroupType::Album
    }
}

/// Port of `VLCMediaLibraryGenre`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMediaLibraryGenre {
    pub base: VlcMediaLibraryItemBase,
    pub name: String,
    pub number_of_tracks: u32,
    pub artists: Vec<VlcMediaLibraryArtist>,
    pub albums: Vec<VlcMediaLibraryAlbum>,
    pub genres: Vec<VlcMediaLibraryGenre>,
}

impl VlcLocallyManipulableItem for VlcMediaLibraryGenre {
    fn reveal_in_finder(&self) -> VlcResult<()> {
        if self.base.is_file_backed && !self.base.trashed {
            Ok(())
        } else {
            Err(VlcError::NotFound("genre has no local file backing".into()))
        }
    }

    fn move_to_trash(&mut self) -> VlcResult<()> {
        self.base.trashed = true;
        Ok(())
    }
}

impl VlcMediaLibraryItem for VlcMediaLibraryGenre {
    fn library_id(&self) -> i64 {
        self.base.library_id
    }
    fn small_artwork_generated(&self) -> bool {
        self.base.small_artwork_generated
    }
    fn small_artwork_mrl(&self) -> &str {
        &self.base.small_artwork_mrl
    }
    fn display_string(&self) -> &str {
        if self.base.display_string.is_empty() {
            &self.name
        } else {
            &self.base.display_string
        }
    }
    fn is_file_backed(&self) -> bool {
        self.base.is_file_backed
    }
    fn primary_detail_string(&self) -> &str {
        &self.base.primary_detail_string
    }
    fn secondary_detail_string(&self) -> &str {
        &self.base.secondary_detail_string
    }
    fn duration_string(&self) -> &str {
        &self.base.duration_string
    }
    fn first_media_item(&self) -> Option<&VlcMediaLibraryMediaItem> {
        self.base.media_items.first()
    }
    fn media_items(&self) -> &[VlcMediaLibraryMediaItem] {
        &self.base.media_items
    }
    fn primary_actionable_detail(&self) -> bool {
        self.base.primary_actionable_detail
    }
    fn primary_actionable_detail_library_item(&self) -> Option<&dyn VlcMediaLibraryItem> {
        None
    }
    fn secondary_actionable_detail(&self) -> bool {
        self.base.secondary_actionable_detail
    }
    fn secondary_actionable_detail_library_item(&self) -> Option<&dyn VlcMediaLibraryItem> {
        None
    }
    fn labels(&self) -> &[String] {
        &self.base.labels
    }
    fn favorited(&self) -> bool {
        self.base.favorited
    }
    fn set_favorite(&mut self, favorite: bool) -> VlcResult<()> {
        self.base.favorited = favorite;
        Ok(())
    }
}

impl VlcMediaLibraryContainerItem for VlcMediaLibraryGenre {
    fn container_updated_notification(&self) -> &'static str {
        VLC_MEDIA_LIBRARY_CONTAINER_UPDATED_NOTIFICATION
    }
    fn container_deleted_notification(&self) -> &'static str {
        VLC_MEDIA_LIBRARY_CONTAINER_DELETED_NOTIFICATION
    }
}

impl VlcMediaLibraryAudioGroup for VlcMediaLibraryGenre {
    fn number_of_tracks(&self) -> u32 {
        self.number_of_tracks
    }
    fn artists(&self) -> &[VlcMediaLibraryArtist] {
        &self.artists
    }
    fn albums(&self) -> &[VlcMediaLibraryAlbum] {
        &self.albums
    }
    fn genres(&self) -> &[VlcMediaLibraryGenre] {
        &self.genres
    }
    fn matching_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        VlcMediaLibraryParentGroupType::Genre
    }
}

/// Port of `VLCMediaLibraryShow`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMediaLibraryShow {
    pub base: VlcMediaLibraryItemBase,
    pub name: String,
    pub summary: String,
    pub tvdb_id: String,
    pub release_year: u32,
    pub episode_count: u32,
    pub season_count: u32,
    pub episodes: Vec<VlcMediaLibraryMediaItem>,
}

impl VlcLocallyManipulableItem for VlcMediaLibraryShow {
    fn reveal_in_finder(&self) -> VlcResult<()> {
        if self.base.is_file_backed && !self.base.trashed {
            Ok(())
        } else {
            Err(VlcError::NotFound("show has no local file backing".into()))
        }
    }

    fn move_to_trash(&mut self) -> VlcResult<()> {
        self.base.trashed = true;
        Ok(())
    }
}

impl VlcMediaLibraryItem for VlcMediaLibraryShow {
    fn library_id(&self) -> i64 {
        self.base.library_id
    }
    fn small_artwork_generated(&self) -> bool {
        self.base.small_artwork_generated
    }
    fn small_artwork_mrl(&self) -> &str {
        &self.base.small_artwork_mrl
    }
    fn display_string(&self) -> &str {
        if self.base.display_string.is_empty() {
            &self.name
        } else {
            &self.base.display_string
        }
    }
    fn is_file_backed(&self) -> bool {
        self.base.is_file_backed
    }
    fn primary_detail_string(&self) -> &str {
        &self.base.primary_detail_string
    }
    fn secondary_detail_string(&self) -> &str {
        &self.base.secondary_detail_string
    }
    fn duration_string(&self) -> &str {
        &self.base.duration_string
    }
    fn first_media_item(&self) -> Option<&VlcMediaLibraryMediaItem> {
        self.episodes.first().or_else(|| self.base.media_items.first())
    }
    fn media_items(&self) -> &[VlcMediaLibraryMediaItem] {
        if self.episodes.is_empty() {
            &self.base.media_items
        } else {
            &self.episodes
        }
    }
    fn primary_actionable_detail(&self) -> bool {
        self.base.primary_actionable_detail
    }
    fn primary_actionable_detail_library_item(&self) -> Option<&dyn VlcMediaLibraryItem> {
        None
    }
    fn secondary_actionable_detail(&self) -> bool {
        self.base.secondary_actionable_detail
    }
    fn secondary_actionable_detail_library_item(&self) -> Option<&dyn VlcMediaLibraryItem> {
        None
    }
    fn labels(&self) -> &[String] {
        &self.base.labels
    }
    fn favorited(&self) -> bool {
        self.base.favorited
    }
    fn set_favorite(&mut self, favorite: bool) -> VlcResult<()> {
        self.base.favorited = favorite;
        Ok(())
    }
}

impl VlcMediaLibraryContainerItem for VlcMediaLibraryShow {
    fn container_updated_notification(&self) -> &'static str {
        VLC_MEDIA_LIBRARY_CONTAINER_UPDATED_NOTIFICATION
    }
    fn container_deleted_notification(&self) -> &'static str {
        VLC_MEDIA_LIBRARY_CONTAINER_DELETED_NOTIFICATION
    }
}

/// Port of `VLCMediaLibraryMovie`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMediaLibraryMovie {
    pub base: VlcMediaLibraryItemBase,
    pub summary: String,
    pub imdb_id: String,
}

impl VlcLocallyManipulableItem for VlcMediaLibraryMovie {
    fn reveal_in_finder(&self) -> VlcResult<()> {
        if self.base.is_file_backed && !self.base.trashed {
            Ok(())
        } else {
            Err(VlcError::NotFound("movie has no local file backing".into()))
        }
    }

    fn move_to_trash(&mut self) -> VlcResult<()> {
        self.base.trashed = true;
        Ok(())
    }
}

impl VlcMediaLibraryItem for VlcMediaLibraryMovie {
    fn library_id(&self) -> i64 {
        self.base.library_id
    }
    fn small_artwork_generated(&self) -> bool {
        self.base.small_artwork_generated
    }
    fn small_artwork_mrl(&self) -> &str {
        &self.base.small_artwork_mrl
    }
    fn display_string(&self) -> &str {
        &self.base.display_string
    }
    fn is_file_backed(&self) -> bool {
        self.base.is_file_backed
    }
    fn primary_detail_string(&self) -> &str {
        &self.base.primary_detail_string
    }
    fn secondary_detail_string(&self) -> &str {
        &self.base.secondary_detail_string
    }
    fn duration_string(&self) -> &str {
        &self.base.duration_string
    }
    fn first_media_item(&self) -> Option<&VlcMediaLibraryMediaItem> {
        self.base.media_items.first()
    }
    fn media_items(&self) -> &[VlcMediaLibraryMediaItem] {
        &self.base.media_items
    }
    fn primary_actionable_detail(&self) -> bool {
        self.base.primary_actionable_detail
    }
    fn primary_actionable_detail_library_item(&self) -> Option<&dyn VlcMediaLibraryItem> {
        None
    }
    fn secondary_actionable_detail(&self) -> bool {
        self.base.secondary_actionable_detail
    }
    fn secondary_actionable_detail_library_item(&self) -> Option<&dyn VlcMediaLibraryItem> {
        None
    }
    fn labels(&self) -> &[String] {
        &self.base.labels
    }
    fn favorited(&self) -> bool {
        self.base.favorited
    }
    fn set_favorite(&mut self, favorite: bool) -> VlcResult<()> {
        self.base.favorited = favorite;
        Ok(())
    }
}

/// Port of `VLCMediaLibraryGroup`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMediaLibraryGroup {
    pub base: VlcMediaLibraryItemBase,
    pub name: String,
    pub number_of_total_items: usize,
    pub number_of_video_items: usize,
    pub number_of_audio_items: usize,
    pub number_of_unknown_items: usize,
    pub number_of_present_total_items: usize,
    pub number_of_present_video_items: usize,
    pub number_of_present_audio_items: usize,
    pub number_of_present_unknown_items: usize,
    pub number_of_seen_items: usize,
    pub number_of_present_seen_items: usize,
    /// Duration in milliseconds.
    pub duration: isize,
    pub creation_date: i64,
    pub last_modification_date: i64,
}

impl VlcMediaLibraryGroup {
    /// Converts the group duration (ms) to a `VlcTick`.
    pub const fn duration_tick(&self) -> VlcTick {
        vlc_tick_from_ms(self.duration as i64)
    }
}

impl VlcLocallyManipulableItem for VlcMediaLibraryGroup {
    fn reveal_in_finder(&self) -> VlcResult<()> {
        if self.base.is_file_backed && !self.base.trashed {
            Ok(())
        } else {
            Err(VlcError::NotFound("group has no local file backing".into()))
        }
    }

    fn move_to_trash(&mut self) -> VlcResult<()> {
        self.base.trashed = true;
        Ok(())
    }
}

impl VlcMediaLibraryItem for VlcMediaLibraryGroup {
    fn library_id(&self) -> i64 {
        self.base.library_id
    }
    fn small_artwork_generated(&self) -> bool {
        self.base.small_artwork_generated
    }
    fn small_artwork_mrl(&self) -> &str {
        &self.base.small_artwork_mrl
    }
    fn display_string(&self) -> &str {
        if self.base.display_string.is_empty() {
            &self.name
        } else {
            &self.base.display_string
        }
    }
    fn is_file_backed(&self) -> bool {
        self.base.is_file_backed
    }
    fn primary_detail_string(&self) -> &str {
        &self.base.primary_detail_string
    }
    fn secondary_detail_string(&self) -> &str {
        &self.base.secondary_detail_string
    }
    fn duration_string(&self) -> &str {
        &self.base.duration_string
    }
    fn first_media_item(&self) -> Option<&VlcMediaLibraryMediaItem> {
        self.base.media_items.first()
    }
    fn media_items(&self) -> &[VlcMediaLibraryMediaItem] {
        &self.base.media_items
    }
    fn primary_actionable_detail(&self) -> bool {
        self.base.primary_actionable_detail
    }
    fn primary_actionable_detail_library_item(&self) -> Option<&dyn VlcMediaLibraryItem> {
        None
    }
    fn secondary_actionable_detail(&self) -> bool {
        self.base.secondary_actionable_detail
    }
    fn secondary_actionable_detail_library_item(&self) -> Option<&dyn VlcMediaLibraryItem> {
        None
    }
    fn labels(&self) -> &[String] {
        &self.base.labels
    }
    fn favorited(&self) -> bool {
        self.base.favorited
    }
    fn set_favorite(&mut self, favorite: bool) -> VlcResult<()> {
        self.base.favorited = favorite;
        Ok(())
    }
}

/// Port of `VLCMediaLibraryPlaylist`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMediaLibraryPlaylist {
    pub base: VlcMediaLibraryItemBase,
    pub mrl: String,
    pub number_of_media: u32,
    pub number_of_videos: u32,
    pub number_of_audios: u32,
    pub number_of_unknowns: u32,
    pub number_of_present_media: u32,
    pub number_of_present_videos: u32,
    pub number_of_present_audios: u32,
    pub number_of_present_unknowns: u32,
    pub creation_date: i64,
    /// Duration in milliseconds.
    pub duration: i64,
    pub number_duration_unknown: u32,
    pub read_only: bool,
}

impl VlcMediaLibraryPlaylist {
    /// Removes media items at the given 0-based positions, ignoring out-of-range indices.
    /// Fails if the playlist is read-only.
    pub fn remove_media_items_at_positions(&mut self, positions: &[usize]) -> VlcResult<()> {
        if self.read_only {
            return Err(VlcError::Unsupported("playlist is read-only".into()));
        }
        let mut sorted = positions.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        for &idx in sorted.iter().rev() {
            if idx < self.base.media_items.len() {
                self.base.media_items.remove(idx);
            }
        }
        self.recompute_counts_from_cached();
        Ok(())
    }

    /// Appends media items to the playlist. Returns `false` if the playlist is read-only.
    pub fn append_media_items(&mut self, media_items: Vec<VlcMediaLibraryMediaItem>) -> bool {
        if self.read_only {
            return false;
        }
        self.base.media_items.extend(media_items);
        self.recompute_counts_from_cached();
        true
    }

    /// Updates cached playback state for the matching media item (`library_id`), if present.
    pub fn update_playback_state_for_cached_media_item(
        &mut self,
        media_item: &VlcMediaLibraryMediaItem,
    ) {
        for cached in &mut self.base.media_items {
            if cached.base.library_id == media_item.base.library_id {
                cached.update_playback_state_from_media_item(media_item);
            }
        }
    }

    /// Renames the playlist. Returns `false` if the playlist is read-only or `name` is empty.
    pub fn rename_to(&mut self, name: impl Into<String>) -> bool {
        if self.read_only {
            return false;
        }
        let next = name.into();
        if next.is_empty() {
            return false;
        }
        self.base.display_string = next;
        true
    }

    fn recompute_counts_from_cached(&mut self) {
        self.number_of_media = self.base.media_items.len() as u32;
        self.number_of_videos = self
            .base
            .media_items
            .iter()
            .filter(|m| m.media_type == VlcMlMediaType::Video)
            .count() as u32;
        self.number_of_audios = self
            .base
            .media_items
            .iter()
            .filter(|m| m.media_type == VlcMlMediaType::Audio)
            .count() as u32;
        self.number_of_unknowns = self
            .base
            .media_items
            .iter()
            .filter(|m| m.media_type == VlcMlMediaType::Unknown)
            .count() as u32;
        self.duration = self
            .base
            .media_items
            .iter()
            .filter(|m| m.duration > 0)
            .map(|m| m.duration)
            .sum();
        self.number_duration_unknown = self
            .base
            .media_items
            .iter()
            .filter(|m| m.duration <= 0)
            .count() as u32;
        self.base.duration_string = format_library_duration_ms(self.duration);
    }
}

impl VlcLocallyManipulableItem for VlcMediaLibraryPlaylist {
    fn reveal_in_finder(&self) -> VlcResult<()> {
        if self.base.is_file_backed && !self.mrl.is_empty() && !self.base.trashed {
            Ok(())
        } else {
            Err(VlcError::NotFound("playlist has no local MRL".into()))
        }
    }

    fn move_to_trash(&mut self) -> VlcResult<()> {
        if self.read_only {
            return Err(VlcError::Unsupported("playlist is read-only".into()));
        }
        self.base.trashed = true;
        Ok(())
    }
}

impl VlcMediaLibraryItem for VlcMediaLibraryPlaylist {
    fn library_id(&self) -> i64 {
        self.base.library_id
    }
    fn small_artwork_generated(&self) -> bool {
        self.base.small_artwork_generated
    }
    fn small_artwork_mrl(&self) -> &str {
        &self.base.small_artwork_mrl
    }
    fn display_string(&self) -> &str {
        &self.base.display_string
    }
    fn is_file_backed(&self) -> bool {
        self.base.is_file_backed
    }
    fn primary_detail_string(&self) -> &str {
        &self.base.primary_detail_string
    }
    fn secondary_detail_string(&self) -> &str {
        &self.base.secondary_detail_string
    }
    fn duration_string(&self) -> &str {
        &self.base.duration_string
    }
    fn first_media_item(&self) -> Option<&VlcMediaLibraryMediaItem> {
        self.base.media_items.first()
    }
    fn media_items(&self) -> &[VlcMediaLibraryMediaItem] {
        &self.base.media_items
    }
    fn primary_actionable_detail(&self) -> bool {
        self.base.primary_actionable_detail
    }
    fn primary_actionable_detail_library_item(&self) -> Option<&dyn VlcMediaLibraryItem> {
        None
    }
    fn secondary_actionable_detail(&self) -> bool {
        self.base.secondary_actionable_detail
    }
    fn secondary_actionable_detail_library_item(&self) -> Option<&dyn VlcMediaLibraryItem> {
        None
    }
    fn labels(&self) -> &[String] {
        &self.base.labels
    }
    fn favorited(&self) -> bool {
        self.base.favorited
    }
    fn set_favorite(&mut self, favorite: bool) -> VlcResult<()> {
        self.base.favorited = favorite;
        Ok(())
    }
}

impl VlcMediaLibraryContainerItem for VlcMediaLibraryPlaylist {
    fn container_updated_notification(&self) -> &'static str {
        VLC_MEDIA_LIBRARY_CONTAINER_UPDATED_NOTIFICATION
    }
    fn container_deleted_notification(&self) -> &'static str {
        VLC_MEDIA_LIBRARY_CONTAINER_DELETED_NOTIFICATION
    }
}

/// Port of `VLCMediaLibraryMediaItem`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryMediaItem {
    pub base: VlcMediaLibraryItemBase,
    pub media_type: VlcMlMediaType,
    pub media_sub_type: VlcMlMediaSubType,
    pub input_item_mrl: Option<String>,
    pub input_item_meta: VlcMeta,
    pub files: Vec<VlcMediaLibraryFile>,
    pub tracks: Vec<VlcMediaLibraryTrack>,
    pub year: i32,
    /// Duration in milliseconds.
    pub duration: i64,
    pub play_count: u32,
    pub last_played_date: i64,
    pub progress: f32,
    pub title: String,
    pub show_episode: Option<VlcMediaLibraryShowEpisode>,
    pub movie: Option<VlcMediaLibraryMovie>,
    pub rating: i32,
    pub last_playback_rate: f32,
    pub last_title: i32,
    pub last_chapter: i32,
    pub last_program: i32,
    pub last_video_track: i32,
    pub last_aspect_ratio: String,
    pub last_zoom: String,
    pub last_crop: String,
    pub last_deinterlace_filter: String,
    pub last_video_filters: String,
    pub last_audio_track: i32,
    pub last_gain: f32,
    pub last_audio_delay: i32,
    pub last_subtitle_track: i32,
    pub last_subtitle_delay: i32,
    pub artist_id: i64,
    pub album_id: i64,
    pub genre_id: i64,
    pub track_number: i32,
    pub disc_number: i32,
}

impl Default for VlcMediaLibraryMediaItem {
    fn default() -> Self {
        Self {
            base: VlcMediaLibraryItemBase::default(),
            media_type: VlcMlMediaType::Unknown,
            media_sub_type: VlcMlMediaSubType::Unknown,
            input_item_mrl: None,
            input_item_meta: VlcMeta::new(),
            files: Vec::new(),
            tracks: Vec::new(),
            year: 0,
            duration: 0,
            play_count: 0,
            last_played_date: 0,
            progress: 0.0,
            title: String::new(),
            show_episode: None,
            movie: None,
            rating: 0,
            last_playback_rate: 1.0,
            last_title: -1,
            last_chapter: -1,
            last_program: -1,
            last_video_track: -1,
            last_aspect_ratio: String::new(),
            last_zoom: String::new(),
            last_crop: String::new(),
            last_deinterlace_filter: String::new(),
            last_video_filters: String::new(),
            last_audio_track: -1,
            last_gain: 1.0,
            last_audio_delay: 0,
            last_subtitle_track: -1,
            last_subtitle_delay: 0,
            artist_id: 0,
            album_id: 0,
            genre_id: 0,
            track_number: 0,
            disc_number: 0,
        }
    }
}

impl VlcMediaLibraryMediaItem {
    /// Creates an external-URL-backed `VlcMediaLibraryMediaItem`, returning `None` for empty URLs.
    pub fn with_external_url(url: &str) -> Option<Self> {
        if url.is_empty() {
            return None;
        }
        let mut item = Self::default();
        item.input_item_mrl = Some(url.to_string());
        item.files.push(VlcMediaLibraryFile::new(
            url,
            VlcMlFileType::Main,
            true,
            false,
            true,
            0,
        ));
        item.title = url.rsplit('/').next().unwrap_or(url).to_string();
        item.base.display_string = item.title.clone();
        Some(item)
    }

    /// Creates a stream-URL-backed `VlcMediaLibraryMediaItem`, returning `None` for empty URLs.
    pub fn with_stream_url(url: &str) -> Option<Self> {
        let mut item = Self::with_external_url(url)?;
        item.base.is_file_backed = false;
        Some(item)
    }

    /// Returns the first video track in `tracks`, if any.
    pub fn first_video_track(&self) -> Option<&VlcMediaLibraryTrack> {
        self.tracks
            .iter()
            .find(|t| t.track_type == VlcMlTrackType::Video)
    }

    /// Returns a human-readable media type string.
    pub const fn readable_media_type(&self) -> &'static str {
        self.media_type.readable_name()
    }

    /// Returns a human-readable media subtype string.
    pub const fn readable_media_sub_type(&self) -> &'static str {
        self.media_sub_type.readable_name()
    }

    /// Converts the media item's duration (ms) to a `VlcTick`.
    pub const fn duration_tick(&self) -> VlcTick {
        vlc_tick_from_ms(self.duration)
    }

    /// Copies mutable playback-state properties from `media_item`.
    pub fn update_playback_state_from_media_item(&mut self, media_item: &Self) {
        self.play_count = media_item.play_count;
        self.last_played_date = media_item.last_played_date;
        self.progress = media_item.progress;
        self.rating = media_item.rating;
        self.last_playback_rate = media_item.last_playback_rate;
        self.last_title = media_item.last_title;
        self.last_chapter = media_item.last_chapter;
        self.last_program = media_item.last_program;
        self.last_video_track = media_item.last_video_track;
        self.last_aspect_ratio = media_item.last_aspect_ratio.clone();
        self.last_zoom = media_item.last_zoom.clone();
        self.last_crop = media_item.last_crop.clone();
        self.last_deinterlace_filter = media_item.last_deinterlace_filter.clone();
        self.last_video_filters = media_item.last_video_filters.clone();
        self.last_audio_track = media_item.last_audio_track;
        self.last_gain = media_item.last_gain;
        self.last_audio_delay = media_item.last_audio_delay;
        self.last_subtitle_track = media_item.last_subtitle_track;
        self.last_subtitle_delay = media_item.last_subtitle_delay;
    }

    /// Resets playback progress and play count (`[VLCMediaLibraryMediaItem markAsUnplayed]`).
    pub fn mark_as_unplayed(&mut self) -> VlcResult<()> {
        self.play_count = 0;
        self.progress = 0.0;
        self.last_played_date = 0;
        Ok(())
    }
}

impl VlcLocallyManipulableItem for VlcMediaLibraryMediaItem {
    fn reveal_in_finder(&self) -> VlcResult<()> {
        if self.base.is_file_backed && !self.files.is_empty() && !self.base.trashed {
            Ok(())
        } else {
            Err(VlcError::NotFound("media item has no local file backing".into()))
        }
    }

    fn move_to_trash(&mut self) -> VlcResult<()> {
        if !self.base.is_file_backed {
            return Err(VlcError::Unsupported(
                "cannot trash non-file-backed media item".into(),
            ));
        }
        self.base.trashed = true;
        Ok(())
    }
}

impl VlcMediaLibraryItem for VlcMediaLibraryMediaItem {
    fn library_id(&self) -> i64 {
        self.base.library_id
    }
    fn small_artwork_generated(&self) -> bool {
        self.base.small_artwork_generated
    }
    fn small_artwork_mrl(&self) -> &str {
        &self.base.small_artwork_mrl
    }
    fn display_string(&self) -> &str {
        if self.base.display_string.is_empty() {
            &self.title
        } else {
            &self.base.display_string
        }
    }
    fn is_file_backed(&self) -> bool {
        self.base.is_file_backed
    }
    fn primary_detail_string(&self) -> &str {
        &self.base.primary_detail_string
    }
    fn secondary_detail_string(&self) -> &str {
        &self.base.secondary_detail_string
    }
    fn duration_string(&self) -> &str {
        &self.base.duration_string
    }
    fn first_media_item(&self) -> Option<&VlcMediaLibraryMediaItem> {
        Some(self)
    }
    fn media_items(&self) -> &[VlcMediaLibraryMediaItem] {
        std::slice::from_ref(self)
    }
    fn primary_actionable_detail(&self) -> bool {
        self.base.primary_actionable_detail
    }
    fn primary_actionable_detail_library_item(&self) -> Option<&dyn VlcMediaLibraryItem> {
        None
    }
    fn secondary_actionable_detail(&self) -> bool {
        self.base.secondary_actionable_detail
    }
    fn secondary_actionable_detail_library_item(&self) -> Option<&dyn VlcMediaLibraryItem> {
        None
    }
    fn labels(&self) -> &[String] {
        &self.base.labels
    }
    fn favorited(&self) -> bool {
        self.base.favorited
    }
    fn set_favorite(&mut self, favorite: bool) -> VlcResult<()> {
        self.base.favorited = favorite;
        Ok(())
    }
}

/// Port of `VLCMediaLibraryEntryPoint` (`vlc_ml_folder_t` wrapper).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMediaLibraryEntryPoint {
    pub mrl: String,
    pub decoded_mrl: String,
    pub is_present: bool,
    pub is_banned: bool,
}

impl VlcMediaLibraryEntryPoint {
    /// Creates an entry point, percent-decoding `mrl` into `decoded_mrl`.
    pub fn new(mrl: impl Into<String>, is_present: bool, is_banned: bool) -> Self {
        let mrl = mrl.into();
        let decoded_mrl = percent_decode_utf8(&mrl);
        Self {
            mrl,
            decoded_mrl,
            is_present,
            is_banned,
        }
    }
}

fn percent_decode_utf8(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_nibble(bytes[i + 1]), hex_nibble(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

const fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Port of `VLCMediaLibraryDummyItem`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMediaLibraryDummyItem {
    pub base: VlcMediaLibraryItemBase,
}

impl VlcMediaLibraryDummyItem {
    /// Port of `initWithDisplayString:withPrimaryDetailString:withSecondaryDetailString:`.
    pub fn with_display_strings(
        display_string: impl Into<String>,
        primary_detail_string: Option<&str>,
        secondary_detail_string: Option<&str>,
    ) -> Self {
        Self {
            base: VlcMediaLibraryItemBase {
                display_string: display_string.into(),
                primary_detail_string: primary_detail_string.unwrap_or_default().to_string(),
                secondary_detail_string: secondary_detail_string.unwrap_or_default().to_string(),
                is_file_backed: false,
                ..VlcMediaLibraryItemBase::default()
            },
        }
    }

    /// Port of `initWithDisplayString:withMediaItems:`.
    pub fn with_media_items(
        display_string: impl Into<String>,
        media_items: Vec<VlcMediaLibraryMediaItem>,
    ) -> Self {
        Self {
            base: VlcMediaLibraryItemBase {
                display_string: display_string.into(),
                media_items,
                is_file_backed: false,
                ..VlcMediaLibraryItemBase::default()
            },
        }
    }
}

impl VlcLocallyManipulableItem for VlcMediaLibraryDummyItem {
    fn reveal_in_finder(&self) -> VlcResult<()> {
        Err(VlcError::Unsupported("dummy item is not file-backed".into()))
    }

    fn move_to_trash(&mut self) -> VlcResult<()> {
        Err(VlcError::Unsupported("dummy item cannot be moved to trash".into()))
    }
}

impl VlcMediaLibraryItem for VlcMediaLibraryDummyItem {
    fn library_id(&self) -> i64 {
        self.base.library_id
    }
    fn small_artwork_generated(&self) -> bool {
        self.base.small_artwork_generated
    }
    fn small_artwork_mrl(&self) -> &str {
        &self.base.small_artwork_mrl
    }
    fn display_string(&self) -> &str {
        &self.base.display_string
    }
    fn is_file_backed(&self) -> bool {
        self.base.is_file_backed
    }
    fn primary_detail_string(&self) -> &str {
        &self.base.primary_detail_string
    }
    fn secondary_detail_string(&self) -> &str {
        &self.base.secondary_detail_string
    }
    fn duration_string(&self) -> &str {
        &self.base.duration_string
    }
    fn first_media_item(&self) -> Option<&VlcMediaLibraryMediaItem> {
        self.base.media_items.first()
    }
    fn media_items(&self) -> &[VlcMediaLibraryMediaItem] {
        &self.base.media_items
    }
    fn primary_actionable_detail(&self) -> bool {
        self.base.primary_actionable_detail
    }
    fn primary_actionable_detail_library_item(&self) -> Option<&dyn VlcMediaLibraryItem> {
        None
    }
    fn secondary_actionable_detail(&self) -> bool {
        self.base.secondary_actionable_detail
    }
    fn secondary_actionable_detail_library_item(&self) -> Option<&dyn VlcMediaLibraryItem> {
        None
    }
    fn labels(&self) -> &[String] {
        &self.base.labels
    }
    fn favorited(&self) -> bool {
        self.base.favorited
    }
    fn set_favorite(&mut self, favorite: bool) -> VlcResult<()> {
        self.base.favorited = favorite;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parent_group_type_discriminants_and_home_video_range() {
        assert_eq!(
            VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI,
            "org.videolan.vlc.VLCMediaLibraryMediaItem"
        );
        assert_eq!(VlcMediaLibraryParentGroupType::Unknown as usize, 0);
        assert_eq!(VlcMediaLibraryParentGroupType::Playlist as usize, 7);
        assert_eq!(VlcMediaLibraryParentGroupType::AllFavorites as usize, 16);
        assert_eq!(
            VlcMediaLibraryParentGroupType::from_raw(10),
            Some(VlcMediaLibraryParentGroupType::RecentVideos)
        );
        assert_eq!(VlcMediaLibraryParentGroupType::from_raw(99), None);

        assert!(VlcMediaLibraryParentGroupType::RecentVideos.is_home_video_group());
        assert!(VlcMediaLibraryParentGroupType::VideoLibrary.is_home_video_group());
        assert!(!VlcMediaLibraryParentGroupType::RecentAudios.is_home_video_group());
        assert!(!VlcMediaLibraryParentGroupType::RecentlyAddedVideos.is_home_video_group());
    }

    #[test]
    fn track_resolution_labels_and_rationals() {
        let uhd8 = VlcMediaLibraryTrack::new_video(
            "hevc",
            "eng",
            "Main",
            25_000_000,
            7680,
            4320,
            VlcRational::new(1, 1),
            VlcRational::new(60_000, 1001),
        );
        assert_eq!(uhd8.resolution_label.as_deref(), Some("8K"));
        assert_eq!(uhd8.codec_fourcc(), Some(VlcFourcc::from_bytes(*b"hevc")));
        assert_eq!(uhd8.track_type.es_category(), EsCategory::Video);
        assert!((uhd8.frame_rate_rational().as_f64() - 59.94).abs() < 0.01);

        assert_eq!(VlcMediaLibraryTrack::compute_resolution_label(3840, 2160), Some("4K"));
        assert_eq!(VlcMediaLibraryTrack::compute_resolution_label(1920, 1080), Some("HD"));
        assert_eq!(VlcMediaLibraryTrack::compute_resolution_label(960, 540), Some("SD"));
        assert_eq!(VlcMediaLibraryTrack::compute_resolution_label(640, 360), None);
    }

    #[test]
    fn media_item_playback_state_and_item_protocol() {
        let mut item = VlcMediaLibraryMediaItem::with_external_url("file:///Movies/demo%20clip.mkv")
            .expect("valid URL");
        item.base.library_id = 42;
        item.duration = 90_000;
        item.tracks.push(VlcMediaLibraryTrack::new_audio(
            "aac",
            "eng",
            "Stereo",
            192_000,
            2,
            48_000,
        ));
        item.tracks.push(VlcMediaLibraryTrack::new_video(
            "h264",
            "und",
            "Video",
            8_000_000,
            1920,
            1080,
            VlcRational::new(1, 1),
            VlcRational::new(24, 1),
        ));

        assert_eq!(item.duration_tick(), vlc_tick_from_ms(90_000));
        assert_eq!(
            item.first_video_track().and_then(|t| t.resolution_label.as_deref()),
            Some("HD")
        );
        assert_eq!(item.toggle_favorite(), Ok(true));
        assert!(item.favorited());

        let mut updated = item.clone();
        updated.play_count = 3;
        updated.progress = 0.75;
        updated.last_playback_rate = 1.5;
        updated.last_audio_delay = -50;
        item.update_playback_state_from_media_item(&updated);
        assert_eq!(item.play_count, 3);
        assert_eq!(item.last_audio_delay, -50);

        item.mark_as_unplayed().unwrap();
        assert_eq!(item.play_count, 0);
        assert_eq!(item.progress, 0.0);
    }

    #[test]
    fn playlist_mutations_and_entry_point_decoding() {
        let mut playlist = VlcMediaLibraryPlaylist::default();
        playlist.base.library_id = 7;

        let mut m1 = VlcMediaLibraryMediaItem::default();
        m1.base.library_id = 101;
        m1.media_type = VlcMlMediaType::Video;
        m1.duration = 12_000;

        let mut m2 = VlcMediaLibraryMediaItem::default();
        m2.base.library_id = 102;
        m2.media_type = VlcMlMediaType::Audio;
        m2.duration = 8_000;

        assert!(playlist.append_media_items(vec![m1, m2]));
        assert_eq!(playlist.number_of_media, 2);
        assert_eq!(playlist.number_of_videos, 1);
        assert_eq!(playlist.number_of_audios, 1);
        assert_eq!(playlist.duration, 20_000);
        assert_eq!(playlist.duration_string(), "00:20");

        let mut visited = Vec::new();
        playlist.enumerate_media_items(|m, stop| {
            visited.push(m.library_id());
            *stop = true;
        });
        assert_eq!(visited, vec![101]);

        playlist.remove_media_items_at_positions(&[0]).unwrap();
        assert_eq!(playlist.media_items().len(), 1);
        assert_eq!(playlist.media_items()[0].library_id(), 102);
        assert!(playlist.rename_to("Favorites Mix"));
        assert_eq!(playlist.display_string(), "Favorites Mix");

        playlist.read_only = true;
        assert!(!playlist.rename_to("Blocked"));
        assert!(playlist.remove_media_items_at_positions(&[0]).is_err());

        let ep = VlcMediaLibraryEntryPoint::new("file:///Users/vlc/My%20Videos/", true, false);
        assert_eq!(ep.decoded_mrl, "file:///Users/vlc/My Videos/");
        assert!(ep.is_present);
        assert!(!ep.is_banned);
    }
}
