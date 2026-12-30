//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryTableCellView.m`
//! (with public interface declarations from `VLCLibraryTableCellView.h`).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/macosx/library/VLCLibraryTableCellView.m`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Author: Felix Paul Kühne <fkuehne # videolan -dot- org>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later

#![allow(dead_code)]

use crate::prelude::*;

/// Cell reuse identifier matching `VLCLibraryTableCellViewIdentifier`.
pub const VLC_LIBRARY_TABLE_CELL_VIEW_IDENTIFIER: &str = "VLCLibraryTableCellViewIdentifier";

/// System symbol name applied to the instant-play button on macOS 26.0+.
pub const VLC_PLAY_INSTANTLY_SYMBOL_NAME: &str = "play.fill";

/// Fallback artwork asset identifier used for video library section headers.
pub const VLC_NO_ART_IMAGE_NAME: &str = "VLCNoArtImage";

/// Selector identifier for marking a media item as unplayed.
pub const VLC_ACTION_MARK_AS_UNPLAYED: &str = "markAsUnplayed:";

/// Selector identifier for playing a media library item immediately.
pub const VLC_ACTION_PLAY_MEDIA_ITEM_INSTANTLY: &str = "playMediaItemInstantly:";

/// Selector identifier for playing a represented input item immediately.
pub const VLC_ACTION_PLAY_INPUT_ITEM_INSTANTLY: &str = "playInputItemInstantly:";

/// Detail line display mode (`VLCLibraryTableCellDetailMode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcLibraryTableCellDetailMode {
    #[default]
    PrimaryDetail = 0,
    Duration = 1,
}

/// Artwork aspect-ratio preset (`VLCLibraryTableCellImageAspectRatio`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcLibraryTableCellImageAspectRatio {
    #[default]
    Square = 0,
    Video = 1,
}

impl VlcLibraryTableCellImageAspectRatio {
    /// Returns the Auto Layout width-to-height multiplier for this preset.
    pub const fn multiplier(self) -> f64 {
        match self {
            Self::Square => 1.0,
            Self::Video => 16.0 / 9.0,
        }
    }
}

/// Content gravity modes mirroring `VLCImageViewContentGravity`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcImageViewContentGravity {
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

/// Media classification matching `vlc_ml_media_type_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
    SubType = 3,
}

/// Parent group types matching `VLCMediaLibraryParentGroupType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(usize)]
pub enum VlcMediaLibraryParentGroupType {
    Unknown = 0,
    Album = 1,
    Artist = 2,
    Show = 3,
    Genre = 4,
    Group = 5,
    Folder = 6,
    Playlist = 7,
    AudioLibrary = 8,
    RecentAudios = 9,
    RecentVideos = 10,
    VideoLibrary = 11,
    RecentlyAddedVideos = 12,
    RecentlyAddedAudios = 13,
    FavoriteAudios = 14,
    MostPlayedAudios = 15,
    AllFavorites = 16,
}

impl VlcMediaLibraryParentGroupType {
    /// Converts a raw section index into a `VlcMediaLibraryParentGroupType`, if valid.
    pub const fn from_raw(value: usize) -> Option<Self> {
        match value {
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
}

/// Auto Layout width/height constraint state (`NSLayoutConstraint`).
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutConstraintState {
    pub multiplier: f64,
    pub priority: f32,
    pub identifier: Option<String>,
    pub active: bool,
}

impl Default for LayoutConstraintState {
    fn default() -> Self {
        Self {
            multiplier: 1.0,
            priority: 1000.0,
            identifier: None,
            active: true,
        }
    }
}

/// Text field widget state (`NSTextField`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TextFieldState {
    pub hidden: bool,
    pub string_value: String,
}

/// Artwork image view state (`VLCImageView`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ImageViewState {
    pub image: Option<String>,
    pub content_gravity: VlcImageViewContentGravity,
}

/// Button bezel style on macOS 26+.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum BezelStyle {
    Default,
    Glass,
}

/// Button border shape on macOS 26+.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ControlBorderShape {
    Automatic,
    Circle,
}

/// Image scaling mode (`NSImageScaling`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ImageScaling {
    ProportionallyDown,
    ProportionallyUpOrDown,
}

/// Control size (`NSControlSize`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ControlSize {
    Regular,
    ExtraLarge,
}

/// Instant-play button state (`NSButton`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlayButtonState {
    pub hidden: bool,
    pub target: Option<String>,
    pub action: Option<String>,
    pub bordered: bool,
    pub bezel_style: Option<BezelStyle>,
    pub border_shape: Option<ControlBorderShape>,
    pub image: Option<String>,
    pub image_scaling: Option<ImageScaling>,
    pub control_size: Option<ControlSize>,
}

/// Mark-as-unplayed button state (`VLCLibraryMarkUnplayedButton`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MarkUnplayedButtonState {
    pub hidden: bool,
    pub target: Option<String>,
    pub action: Option<String>,
    pub image: Option<String>,
    pub tool_tip: Option<String>,
    pub accessibility_label: Option<String>,
    pub configured_media_type: Option<VlcMlMediaType>,
}

impl MarkUnplayedButtonState {
    /// Mirrors `[VLCLibraryMarkUnplayedButton configureForMediaType:]`.
    pub fn configure_for_media_type(&mut self, media_type: VlcMlMediaType) {
        self.configured_media_type = Some(media_type);
        let (tip, label) = match media_type {
            VlcMlMediaType::Audio => ("Mark audio as unplayed", "Mark audio as unplayed"),
            VlcMlMediaType::Video => ("Mark video as unplayed", "Mark video as unplayed"),
            _ => ("Mark as unplayed", "Mark as unplayed"),
        };
        self.tool_tip = Some(tip.to_owned());
        self.accessibility_label = Some(label.to_owned());
    }
}

/// Hover tracking view state (`VLCTrackingView`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TrackingViewState {
    pub view_to_hide: Option<String>,
}

/// Media library item data model (`id<VLCMediaLibraryItemProtocol>` / `VLCMediaLibraryMediaItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryItem {
    pub library_id: i64,
    pub is_media_item: bool,
    pub first_media_type: VlcMlMediaType,
    pub last_played_date: i64,
    pub display_string: String,
    pub primary_detail_string: String,
    pub duration_string: String,
}

impl VlcMediaLibraryItem {
    /// Returns the detail string corresponding to `detail_mode`.
    pub fn detail_string(&self, detail_mode: VlcLibraryTableCellDetailMode) -> &str {
        match detail_mode {
            VlcLibraryTableCellDetailMode::PrimaryDetail => &self.primary_detail_string,
            VlcLibraryTableCellDetailMode::Duration => &self.duration_string,
        }
    }
}

/// Wrapper for a represented library item (`VLCLibraryRepresentedItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryRepresentedItem {
    pub item: VlcMediaLibraryItem,
    pub parent_type: VlcMediaLibraryParentGroupType,
    pub play_invocations: u64,
}

impl VlcLibraryRepresentedItem {
    pub fn new(item: VlcMediaLibraryItem, parent_type: VlcMediaLibraryParentGroupType) -> Self {
        Self {
            item,
            parent_type,
            play_invocations: 0,
        }
    }

    /// Mirrors `[VLCLibraryRepresentedItem play]`.
    pub fn play(&mut self) {
        self.play_invocations = self.play_invocations.saturating_add(1);
    }
}

/// Input item data model (`VLCInputItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcInputItemRecord {
    pub vlc_input_item_id: u64,
    pub name: String,
}

/// Pure-Rust state machine for `VLCLibraryTableCellView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryTableCellView {
    pub tracking_view: TrackingViewState,
    pub single_primary_title_text_field: TextFieldState,
    pub secondary_title_text_field: TextFieldState,
    pub primary_title_text_field: TextFieldState,
    pub represented_image_view: ImageViewState,
    pub play_instantly_button: PlayButtonState,
    pub audio_media_type_indicator: Option<TextFieldState>,
    pub mark_unplayed_button: Option<MarkUnplayedButtonState>,
    pub represented_image_aspect_ratio_constraint: Option<LayoutConstraintState>,

    detail_mode: VlcLibraryTableCellDetailMode,
    represented_image_aspect_ratio: VlcLibraryTableCellImageAspectRatio,
    shows_mark_unplayed_button: bool,
    audio_artwork_layout: bool,
    media_artwork_content_gravity: VlcImageViewContentGravity,
    represented_item: Option<VlcLibraryRepresentedItem>,
    represented_input_item: Option<VlcInputItemRecord>,
    represented_video_library_section: usize,
}

impl Default for VlcLibraryTableCellView {
    fn default() -> Self {
        Self::new(true, true)
    }
}

impl VlcLibraryTableCellView {
    /// Creates a table cell view with optional audio-indicator and mark-unplayed outlets
    /// and a connected artwork aspect-ratio constraint.
    pub fn new(with_audio_indicator: bool, with_mark_unplayed_button: bool) -> Self {
        Self {
            tracking_view: TrackingViewState::default(),
            single_primary_title_text_field: TextFieldState::default(),
            secondary_title_text_field: TextFieldState::default(),
            primary_title_text_field: TextFieldState::default(),
            represented_image_view: ImageViewState::default(),
            play_instantly_button: PlayButtonState::default(),
            audio_media_type_indicator: if with_audio_indicator {
                Some(TextFieldState::default())
            } else {
                None
            },
            mark_unplayed_button: if with_mark_unplayed_button {
                Some(MarkUnplayedButtonState::default())
            } else {
                None
            },
            represented_image_aspect_ratio_constraint: Some(LayoutConstraintState::default()),
            detail_mode: VlcLibraryTableCellDetailMode::PrimaryDetail,
            represented_image_aspect_ratio: VlcLibraryTableCellImageAspectRatio::Square,
            shows_mark_unplayed_button: false,
            audio_artwork_layout: false,
            media_artwork_content_gravity: VlcImageViewContentGravity::Center,
            represented_item: None,
            represented_input_item: None,
            represented_video_library_section: 0,
        }
    }

    pub fn detail_mode(&self) -> VlcLibraryTableCellDetailMode {
        self.detail_mode
    }

    pub fn set_detail_mode(&mut self, detail_mode: VlcLibraryTableCellDetailMode) {
        self.detail_mode = detail_mode;
    }

    pub fn represented_image_aspect_ratio(&self) -> VlcLibraryTableCellImageAspectRatio {
        self.represented_image_aspect_ratio
    }

    pub fn shows_mark_unplayed_button(&self) -> bool {
        self.shows_mark_unplayed_button
    }

    pub fn audio_artwork_layout(&self) -> bool {
        self.audio_artwork_layout
    }

    pub fn represented_item(&self) -> Option<&VlcLibraryRepresentedItem> {
        self.represented_item.as_ref()
    }

    pub fn represented_input_item(&self) -> Option<&VlcInputItemRecord> {
        self.represented_input_item.as_ref()
    }

    pub fn represented_video_library_section(&self) -> usize {
        self.represented_video_library_section
    }

    /// Mirrors `-[VLCLibraryTableCellView awakeFromNib]`.
    pub fn awake_from_nib(&mut self, is_macos_26_or_later: bool) -> VlcResult<()> {
        if self.represented_image_aspect_ratio_constraint.is_none() {
            return Err(VlcError::InvalidArg(
                "Artwork aspect-ratio constraint must be connected".to_owned(),
            ));
        }

        if self.audio_media_type_indicator.is_some() {
            // The video nib starts with a widescreen constraint.
            self.represented_image_aspect_ratio = VlcLibraryTableCellImageAspectRatio::Video;
        }
        self.media_artwork_content_gravity = self.represented_image_view.content_gravity;

        if let Some(btn) = self.mark_unplayed_button.as_mut() {
            btn.target = Some("self".to_owned());
            btn.action = Some(VLC_ACTION_MARK_AS_UNPLAYED.to_owned());
        }

        self.prepare_for_reuse();

        if is_macos_26_or_later {
            self.play_instantly_button.bordered = true;
            self.play_instantly_button.bezel_style = Some(BezelStyle::Glass);
            self.play_instantly_button.border_shape = Some(ControlBorderShape::Circle);
            self.play_instantly_button.image = Some(VLC_PLAY_INSTANTLY_SYMBOL_NAME.to_owned());
            self.play_instantly_button.image_scaling = Some(ImageScaling::ProportionallyUpOrDown);
            self.play_instantly_button.control_size = Some(ControlSize::ExtraLarge);
        }

        Ok(())
    }

    /// Mirrors `-[VLCLibraryTableCellView prepareForReuse]`.
    pub fn prepare_for_reuse(&mut self) {
        self.represented_item = None;
        self.represented_input_item = None;
        self.shows_mark_unplayed_button = false;

        if let Some(btn) = self.mark_unplayed_button.as_mut() {
            btn.image = None;
            btn.tool_tip = None;
            btn.accessibility_label = None;
            btn.hidden = true;
        }

        self.detail_mode = VlcLibraryTableCellDetailMode::PrimaryDetail;
        if self.audio_media_type_indicator.is_none() {
            self.set_represented_image_aspect_ratio(VlcLibraryTableCellImageAspectRatio::Square);
        }
        self.represented_image_view.image = None;
        self.set_audio_artwork_layout(false);
        self.primary_title_text_field.hidden = true;
        self.secondary_title_text_field.hidden = true;
        self.single_primary_title_text_field.hidden = true;
        self.tracking_view.view_to_hide = None;
        self.play_instantly_button.hidden = true;
    }

    /// Mirrors `-[VLCLibraryTableCellView setRepresentedImageAspectRatio:]`.
    pub fn set_represented_image_aspect_ratio(
        &mut self,
        represented_image_aspect_ratio: VlcLibraryTableCellImageAspectRatio,
    ) {
        if self.represented_image_aspect_ratio == represented_image_aspect_ratio {
            return;
        }

        self.represented_image_aspect_ratio = represented_image_aspect_ratio;
        let Some(previous) = self.represented_image_aspect_ratio_constraint.as_mut() else {
            return;
        };

        let multiplier = represented_image_aspect_ratio.multiplier();
        previous.active = false;
        let replacement = LayoutConstraintState {
            multiplier,
            priority: previous.priority,
            identifier: previous.identifier.clone(),
            active: true,
        };
        *previous = replacement;
    }

    /// Mirrors `-[VLCLibraryTableCellView setAudioArtworkLayout:]`.
    pub fn set_audio_artwork_layout(&mut self, audio: bool) {
        self.audio_artwork_layout = audio;
        let has_indicator = self.audio_media_type_indicator.is_some();
        if let Some(indicator) = self.audio_media_type_indicator.as_mut() {
            indicator.hidden = !audio;
        }
        if has_indicator {
            let ratio = if audio {
                VlcLibraryTableCellImageAspectRatio::Square
            } else {
                VlcLibraryTableCellImageAspectRatio::Video
            };
            self.set_represented_image_aspect_ratio(ratio);
        }
        self.represented_image_view.content_gravity = if audio {
            VlcImageViewContentGravity::ResizeAspect
        } else {
            self.media_artwork_content_gravity
        };
    }

    /// Mirrors `-[VLCLibraryTableCellView setShowsMarkUnplayedButton:]`.
    pub fn set_shows_mark_unplayed_button(&mut self, shows: bool) -> VlcResult<()> {
        if shows && self.mark_unplayed_button.is_none() {
            return Err(VlcError::InvalidArg(
                "Mark as Unplayed button must be connected when enabled".to_owned(),
            ));
        }
        self.shows_mark_unplayed_button = shows;
        self.update_mark_unplayed_button_from_represented_item();
        Ok(())
    }

    /// Mirrors `-[VLCLibraryTableCellView updateMarkUnplayedButton]` using a lookup closure
    /// for `[VLCMediaLibraryMediaItem mediaItemForLibraryID:]`.
    pub fn update_mark_unplayed_button_with_lookup<F>(&mut self, lookup_media_item: F)
    where
        F: FnOnce(i64) -> Option<(i64, VlcMlMediaType)>,
    {
        if let Some(btn) = self.mark_unplayed_button.as_mut() {
            btn.hidden = true;
        }

        let Some(represented) = self.represented_item.as_ref() else {
            return;
        };
        if !self.shows_mark_unplayed_button || !represented.item.is_media_item {
            return;
        }

        let Some((last_played_date, media_type)) = lookup_media_item(represented.item.library_id)
        else {
            return;
        };

        if last_played_date <= 0 {
            return;
        }

        if let Some(btn) = self.mark_unplayed_button.as_mut() {
            btn.configure_for_media_type(media_type);
            btn.hidden = false;
        }
    }

    /// Convenience variant that resolves `last_played_date` and `media_type` directly from
    /// the stored represented item.
    pub fn update_mark_unplayed_button_from_represented_item(&mut self) {
        let info = self
            .represented_item
            .as_ref()
            .map(|r| (r.item.last_played_date, r.item.first_media_type));
        self.update_mark_unplayed_button_with_lookup(|_| info);
    }

    /// Mirrors `-[VLCLibraryTableCellView setRepresentedItem:]`.
    pub fn set_represented_item(&mut self, represented_item: VlcLibraryRepresentedItem) {
        self.represented_input_item = None; // Reset and ensure the change is obvious
        let is_audio = represented_item.item.first_media_type == VlcMlMediaType::Audio;
        self.set_audio_artwork_layout(is_audio);

        self.tracking_view.view_to_hide = Some("playInstantlyButton".to_owned());
        self.play_instantly_button.action =
            Some(VLC_ACTION_PLAY_MEDIA_ITEM_INSTANTLY.to_owned());
        self.play_instantly_button.target = Some("self".to_owned());

        let primary_detail_string = self
            .primary_detail_string_for_item(&represented_item.item)
            .to_owned();
        let display_string = represented_item.item.display_string.clone();

        if !primary_detail_string.is_empty() {
            self.primary_title_text_field.hidden = false;
            self.primary_title_text_field.string_value = display_string;
            self.secondary_title_text_field.hidden = false;
            self.secondary_title_text_field.string_value = primary_detail_string;
            self.single_primary_title_text_field.hidden = true;
        } else {
            self.primary_title_text_field.hidden = true;
            self.secondary_title_text_field.hidden = true;
            self.single_primary_title_text_field.hidden = false;
            self.single_primary_title_text_field.string_value = display_string;
        }

        self.represented_item = Some(represented_item);
        self.update_mark_unplayed_button_from_represented_item();
    }

    /// Applies an asynchronously loaded thumbnail if the cell still represents `expected_library_id`.
    /// Returns `true` if the image was applied, `false` if the cell was reused or rebound.
    pub fn apply_thumbnail_for_library_item(
        &mut self,
        expected_library_id: i64,
        thumbnail: Option<String>,
    ) -> bool {
        let matches = self
            .represented_item
            .as_ref()
            .is_some_and(|r| r.item.library_id == expected_library_id);
        if !matches {
            return false;
        }
        self.represented_image_view.image = thumbnail;
        true
    }

    /// Mirrors `-[VLCLibraryTableCellView setRepresentedInputItem:]`.
    pub fn set_represented_input_item(&mut self, represented_input_item: VlcInputItemRecord) {
        self.represented_item = None; // Reset and ensure the change is obvious
        self.set_audio_artwork_layout(false);
        self.update_mark_unplayed_button_from_represented_item();

        self.primary_title_text_field.hidden = true;
        self.secondary_title_text_field.hidden = true;
        self.single_primary_title_text_field.hidden = false;
        self.single_primary_title_text_field.string_value = represented_input_item.name.clone();

        self.represented_input_item = Some(represented_input_item);
        self.tracking_view.view_to_hide = Some("playInstantlyButton".to_owned());
        self.play_instantly_button.action =
            Some(VLC_ACTION_PLAY_INPUT_ITEM_INSTANTLY.to_owned());
        self.play_instantly_button.target = Some("self".to_owned());
    }

    /// Applies an asynchronously loaded thumbnail if the cell still represents `expected_input_item_id`.
    pub fn apply_thumbnail_for_input_item(
        &mut self,
        expected_input_item_id: u64,
        thumbnail: Option<String>,
    ) -> bool {
        let matches = self
            .represented_input_item
            .as_ref()
            .is_some_and(|item| item.vlc_input_item_id == expected_input_item_id);
        if !matches {
            return false;
        }
        self.represented_image_view.image = thumbnail;
        true
    }

    /// Mirrors `-[VLCLibraryTableCellView setRepresentedVideoLibrarySection:]`.
    pub fn set_represented_video_library_section(
        &mut self,
        section: usize,
        number_of_recent_media: usize,
    ) -> VlcResult<()> {
        let any_recents = number_of_recent_media > 0;
        let section_base = VlcMediaLibraryParentGroupType::RecentVideos as usize;
        let section_adjustment = if any_recents {
            section_base
        } else {
            section_base + 1
        };

        let raw_group = section
            .checked_add(section_adjustment)
            .ok_or_else(|| VlcError::InvalidArg("Video library section overflow".to_owned()))?;

        let section_string = match VlcMediaLibraryParentGroupType::from_raw(raw_group) {
            Some(VlcMediaLibraryParentGroupType::RecentVideos) => "Recents",
            Some(VlcMediaLibraryParentGroupType::VideoLibrary) => "Library",
            _ => {
                return Err(VlcError::InvalidArg(format!(
                    "Reached unreachable case for video library section ({raw_group})"
                )));
            }
        };

        self.single_primary_title_text_field.hidden = false;
        self.single_primary_title_text_field.string_value = section_string.to_owned();
        self.represented_image_view.image = Some(VLC_NO_ART_IMAGE_NAME.to_owned());
        self.represented_video_library_section = section;
        Ok(())
    }

    /// Mirrors `-[VLCLibraryTableCellView primaryDetailStringForItem:]`.
    pub fn primary_detail_string_for_item<'a>(
        &self,
        item: &'a VlcMediaLibraryItem,
    ) -> &'a str {
        item.detail_string(self.detail_mode)
    }

    /// Mirrors `-[VLCLibraryTableCellView playMediaItemInstantly:]`.
    pub fn play_media_item_instantly(&mut self) -> VlcResult<i64> {
        let represented = self.represented_item.as_mut().ok_or(VlcError::NoObj)?;
        represented.play();
        Ok(represented.item.library_id)
    }

    /// Mirrors `-[VLCLibraryTableCellView markAsUnplayed:]`.
    /// Returns `Ok(true)` if the item was marked as unplayed and the button hidden,
    /// `Ok(false)` if preconditions were not met.
    pub fn mark_as_unplayed<F>(&mut self, mark_item_unplayed: F) -> VlcResult<bool>
    where
        F: FnOnce(i64) -> VlcResult<()>,
    {
        let button_hidden = self
            .mark_unplayed_button
            .as_ref()
            .is_none_or(|btn| btn.hidden);
        let Some(represented) = self.represented_item.as_ref() else {
            return Ok(false);
        };
        if !self.shows_mark_unplayed_button || button_hidden || !represented.item.is_media_item {
            return Ok(false);
        }

        mark_item_unplayed(represented.item.library_id)?;
        if let Some(btn) = self.mark_unplayed_button.as_mut() {
            btn.hidden = true;
        }
        Ok(true)
    }

    /// Mirrors `-[VLCLibraryTableCellView playInputItemInstantly:]`, returning the queued
    /// `vlc_input_item_id` for immediate playback at position `-1`.
    pub fn play_input_item_instantly(&self) -> VlcResult<u64> {
        self.represented_input_item
            .as_ref()
            .map(|item| item.vlc_input_item_id)
            .ok_or(VlcError::NoObj)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_media_item(id: i64, media_type: VlcMlMediaType, last_played: i64) -> VlcMediaLibraryItem {
        VlcMediaLibraryItem {
            library_id: id,
            is_media_item: true,
            first_media_type: media_type,
            last_played_date: last_played,
            display_string: format!("Track {id}"),
            primary_detail_string: "Artist".to_owned(),
            duration_string: "03:45".to_owned(),
        }
    }

    #[test]
    fn awake_from_nib_and_aspect_ratio_transitions() {
        let mut cell = VlcLibraryTableCellView::new(true, true);
        cell.represented_image_view.content_gravity = VlcImageViewContentGravity::ResizeAspectFill;
        cell.awake_from_nib(true).expect("constraint is connected");

        assert_eq!(
            cell.represented_image_aspect_ratio(),
            VlcLibraryTableCellImageAspectRatio::Video
        );
        assert!(cell.play_instantly_button.hidden);
        assert_eq!(
            cell.play_instantly_button.image.as_deref(),
            Some(VLC_PLAY_INSTANTLY_SYMBOL_NAME)
        );
        assert_eq!(cell.play_instantly_button.bezel_style, Some(BezelStyle::Glass));

        cell.set_audio_artwork_layout(true);
        assert_eq!(
            cell.represented_image_aspect_ratio(),
            VlcLibraryTableCellImageAspectRatio::Square
        );
        assert_eq!(
            cell.represented_image_view.content_gravity,
            VlcImageViewContentGravity::ResizeAspect
        );
        assert!((cell.represented_image_aspect_ratio().multiplier() - 1.0).abs() < f64::EPSILON);

        cell.set_audio_artwork_layout(false);
        assert_eq!(
            cell.represented_image_aspect_ratio(),
            VlcLibraryTableCellImageAspectRatio::Video
        );
        assert_eq!(
            cell.represented_image_view.content_gravity,
            VlcImageViewContentGravity::ResizeAspectFill
        );
        assert!(
            (cell.represented_image_aspect_ratio().multiplier() - (16.0 / 9.0)).abs()
                < 1e-12
        );
    }

    #[test]
    fn represented_item_detail_modes_and_stale_thumbnail_guard() {
        let mut cell = VlcLibraryTableCellView::new(true, true);
        cell.awake_from_nib(false).unwrap();
        cell.set_detail_mode(VlcLibraryTableCellDetailMode::Duration);

        let item = sample_media_item(42, VlcMlMediaType::Audio, 1_700_000_000);
        cell.set_represented_item(VlcLibraryRepresentedItem::new(
            item,
            VlcMediaLibraryParentGroupType::AudioLibrary,
        ));

        assert!(cell.audio_artwork_layout());
        assert!(!cell.primary_title_text_field.hidden);
        assert_eq!(cell.primary_title_text_field.string_value, "Track 42");
        assert_eq!(cell.secondary_title_text_field.string_value, "03:45");
        assert!(cell.single_primary_title_text_field.hidden);

        // Stale completion for a different library ID must be ignored.
        assert!(!cell.apply_thumbnail_for_library_item(99, Some("wrong.png".to_owned())));
        assert_eq!(cell.represented_image_view.image, None);

        // Matching completion updates the image view.
        assert!(cell.apply_thumbnail_for_library_item(42, Some("cover.png".to_owned())));
        assert_eq!(
            cell.represented_image_view.image.as_deref(),
            Some("cover.png")
        );
    }

    #[test]
    fn mark_as_unplayed_lifecycle_and_validation() {
        let mut no_btn_cell = VlcLibraryTableCellView::new(false, false);
        assert!(no_btn_cell.set_shows_mark_unplayed_button(true).is_err());

        let mut cell = VlcLibraryTableCellView::new(false, true);
        cell.awake_from_nib(false).unwrap();
        cell.set_shows_mark_unplayed_button(true).unwrap();

        let unplayed = sample_media_item(7, VlcMlMediaType::Video, 0);
        cell.set_represented_item(VlcLibraryRepresentedItem::new(
            unplayed,
            VlcMediaLibraryParentGroupType::VideoLibrary,
        ));
        assert!(cell.mark_unplayed_button.as_ref().unwrap().hidden);

        let played = sample_media_item(8, VlcMlMediaType::Video, 1_700_000_123);
        cell.set_represented_item(VlcLibraryRepresentedItem::new(
            played,
            VlcMediaLibraryParentGroupType::VideoLibrary,
        ));
        let btn = cell.mark_unplayed_button.as_ref().unwrap();
        assert!(!btn.hidden);
        assert_eq!(btn.configured_media_type, Some(VlcMlMediaType::Video));

        let marked = cell.mark_as_unplayed(|id| {
            assert_eq!(id, 8);
            Ok(())
        });
        assert_eq!(marked, Ok(true));
        assert!(cell.mark_unplayed_button.as_ref().unwrap().hidden);
    }

    #[test]
    fn video_library_section_mapping_and_input_item_playback() {
        let mut cell = VlcLibraryTableCellView::new(true, false);
        cell.awake_from_nib(false).unwrap();

        cell.set_represented_video_library_section(0, 3).unwrap();
        assert_eq!(cell.single_primary_title_text_field.string_value, "Recents");
        assert_eq!(
            cell.represented_image_view.image.as_deref(),
            Some(VLC_NO_ART_IMAGE_NAME)
        );

        cell.set_represented_video_library_section(1, 3).unwrap();
        assert_eq!(cell.single_primary_title_text_field.string_value, "Library");

        // When no recents exist, section 0 maps directly to Library.
        cell.set_represented_video_library_section(0, 0).unwrap();
        assert_eq!(cell.single_primary_title_text_field.string_value, "Library");
        assert!(cell.set_represented_video_library_section(1, 0).is_err());

        cell.set_represented_input_item(VlcInputItemRecord {
            vlc_input_item_id: 555,
            name: "Stream.mkv".to_owned(),
        });
        assert_eq!(cell.single_primary_title_text_field.string_value, "Stream.mkv");
        assert_eq!(cell.play_input_item_instantly(), Ok(555));
    }
}
