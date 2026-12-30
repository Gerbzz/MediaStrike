//! Pure-Rust port of `videolan/vlc` upstream header:
//! `modules/gui/macosx/library/VLCLibraryTableCellView.h`
//!
//! Copyright (C) 2019 VLC authors and VideoLAN
//!
//! Authors: Felix Paul Kühne <fkuehne # videolan -dot- org>
//!
//! Upstream license: GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`), as published by the Free Software Foundation.
//!
//! `VLCLibraryTableCellView` is an `NSTableCellView` subclass conforming to
//! `VLCLibraryTableCellViewProtocol` that presents media-library items,
//! `VLCInputItem` entries, or video-library section headers with configurable
//! detail mode, artwork aspect ratio, hover play-instantly button, and
//! optional mark-as-unplayed button.

use std::sync::Arc;

use crate::prelude::*;

/// Cell reuse identifier matching `extern NSString * const VLCLibraryTableCellViewIdentifier`.
pub const VLC_LIBRARY_TABLE_CELL_VIEW_IDENTIFIER: &str = "VLCLibraryTableCellViewIdentifier";

/// Detail line display mode matching `VLCLibraryTableCellDetailMode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum VlcLibraryTableCellDetailMode {
    /// Show the item's `primaryDetailString` (e.g. artist, album, or subtitle).
    #[default]
    PrimaryDetail = 0,
    /// Show the item's formatted `durationString`.
    Duration = 1,
}

/// Type alias matching the exact Objective-C enum name `VLCLibraryTableCellDetailMode`.
pub type VLCLibraryTableCellDetailMode = VlcLibraryTableCellDetailMode;

/// Artwork aspect ratio mode matching `VLCLibraryTableCellImageAspectRatio`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum VlcLibraryTableCellImageAspectRatio {
    /// 1:1 square artwork (audio / default table cells).
    #[default]
    Square = 0,
    /// 16:9 widescreen artwork (video table cells).
    Video = 1,
}

/// Type alias matching the exact Objective-C enum name `VLCLibraryTableCellImageAspectRatio`.
pub type VLCLibraryTableCellImageAspectRatio = VlcLibraryTableCellImageAspectRatio;

impl VlcLibraryTableCellImageAspectRatio {
    /// Returns the width-to-height layout constraint multiplier (`1.0` or `16.0 / 9.0`).
    pub const fn multiplier(self) -> f64 {
        match self {
            Self::Square => 1.0,
            Self::Video => 16.0 / 9.0,
        }
    }
}

/// Media classification subset (`vlc_ml_media_type_t`) relevant to table-cell layout.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlMediaType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
    Stream = 3,
}

/// Parent group type subset matching `VLCMediaLibraryParentGroupType` video section indices.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum VlcMediaLibraryParentGroupType {
    #[default]
    Unknown = 0,
    RecentVideos = 10,
    VideoLibrary = 11,
}

/// Content gravity modes mirroring `VLCImageViewContentGravity`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcImageViewContentGravity {
    #[default]
    ResizeAspectFill,
    ResizeAspect,
    Resize,
}

/// Pure-Rust model of Cocoa's `NSTextField` used for cell title/indicator outlets.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NsTextField {
    pub string_value: String,
    pub hidden: bool,
}

impl Default for NsTextField {
    fn default() -> Self {
        Self {
            string_value: String::new(),
            hidden: true,
        }
    }
}

/// Pure-Rust model of Cocoa's `NSButton` used for `playInstantlyButton`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NsButton {
    pub hidden: bool,
    pub action: Option<String>,
    pub target_identifier: Option<String>,
}

impl Default for NsButton {
    fn default() -> Self {
        Self {
            hidden: true,
            action: None,
            target_identifier: None,
        }
    }
}

/// Pure-Rust model of `VLCTrackingView` tracking hover visibility of an associated view.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcTrackingView {
    pub view_to_hide_identifier: Option<String>,
}

/// Pure-Rust model of `VLCImageView` displaying cell artwork with aspect ratio & gravity.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcImageView {
    pub image_name: Option<String>,
    pub content_gravity: VlcImageViewContentGravity,
    pub aspect_ratio_multiplier: f64,
}

impl Default for VlcImageView {
    fn default() -> Self {
        Self {
            image_name: None,
            content_gravity: VlcImageViewContentGravity::ResizeAspectFill,
            aspect_ratio_multiplier: VlcLibraryTableCellImageAspectRatio::Square.multiplier(),
        }
    }
}

/// Pure-Rust model of `VLCLibraryMarkUnplayedButton`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryMarkUnplayedButton {
    pub hidden: bool,
    pub image_name: Option<String>,
    pub tool_tip: Option<String>,
    pub accessibility_label: Option<String>,
    pub configured_media_type: Option<VlcMlMediaType>,
}

impl Default for VlcLibraryMarkUnplayedButton {
    fn default() -> Self {
        Self {
            hidden: true,
            image_name: None,
            tool_tip: None,
            accessibility_label: None,
            configured_media_type: None,
        }
    }
}

impl VlcLibraryMarkUnplayedButton {
    /// Configures visual metadata for the specified media type (`configureForMediaType:`).
    pub fn configure_for_media_type(&mut self, media_type: VlcMlMediaType) {
        self.configured_media_type = Some(media_type);
        self.tool_tip = Some("Mark as Unplayed".to_string());
        self.accessibility_label = Some("Mark as Unplayed".to_string());
        self.image_name = Some(match media_type {
            VlcMlMediaType::Audio => "VLCAudioUnplayed".to_string(),
            VlcMlMediaType::Video => "VLCVideoUnplayed".to_string(),
            VlcMlMediaType::Unknown | VlcMlMediaType::Stream => "VLCUnplayed".to_string(),
        });
    }
}

/// Pure-Rust trait corresponding to `@protocol VLCMediaLibraryItemProtocol`.
pub trait VlcMediaLibraryItemProtocol: Send + Sync {
    fn library_id(&self) -> i64;
    fn display_string(&self) -> &str;
    fn primary_detail_string(&self) -> &str;
    fn duration_string(&self) -> &str;
    fn media_type(&self) -> VlcMlMediaType;
    fn last_played_date(&self) -> i64;
    fn is_media_item(&self) -> bool;
}

/// Concrete media-library item record implementing `VlcMediaLibraryItemProtocol`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMediaLibraryItemRecord {
    pub library_id: i64,
    pub display_string: String,
    pub primary_detail_string: String,
    pub duration_string: String,
    pub media_type: VlcMlMediaType,
    pub last_played_date: i64,
    pub is_media_item: bool,
    pub thumbnail_name: Option<String>,
}

impl VlcMediaLibraryItemRecord {
    pub fn new(
        library_id: i64,
        display_string: impl Into<String>,
        media_type: VlcMlMediaType,
    ) -> Self {
        Self {
            library_id,
            display_string: display_string.into(),
            primary_detail_string: String::new(),
            duration_string: String::new(),
            media_type,
            last_played_date: 0,
            is_media_item: true,
            thumbnail_name: None,
        }
    }

    pub fn with_details(
        mut self,
        primary_detail: impl Into<String>,
        duration: impl Into<String>,
    ) -> Self {
        self.primary_detail_string = primary_detail.into();
        self.duration_string = duration.into();
        self
    }

    pub const fn with_last_played_date(mut self, last_played_date: i64) -> Self {
        self.last_played_date = last_played_date;
        self
    }

    pub fn with_thumbnail_name(mut self, thumbnail: impl Into<String>) -> Self {
        self.thumbnail_name = Some(thumbnail.into());
        self
    }
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryItemRecord {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.display_string
    }

    fn primary_detail_string(&self) -> &str {
        &self.primary_detail_string
    }

    fn duration_string(&self) -> &str {
        &self.duration_string
    }

    fn media_type(&self) -> VlcMlMediaType {
        self.media_type
    }

    fn last_played_date(&self) -> i64 {
        self.last_played_date
    }

    fn is_media_item(&self) -> bool {
        self.is_media_item
    }
}

/// Pure-Rust representation of `@class VLCLibraryRepresentedItem`.
#[derive(Clone)]
pub struct VlcLibraryRepresentedItem {
    pub item: Arc<dyn VlcMediaLibraryItemProtocol>,
    pub parent_type: VlcMediaLibraryParentGroupType,
    pub thumbnail_name: Option<String>,
}

impl std::fmt::Debug for VlcLibraryRepresentedItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VlcLibraryRepresentedItem")
            .field("library_id", &self.item.library_id())
            .field("display_string", &self.item.display_string())
            .field("parent_type", &self.parent_type)
            .field("thumbnail_name", &self.thumbnail_name)
            .finish()
    }
}

impl VlcLibraryRepresentedItem {
    pub fn new(
        item: Arc<dyn VlcMediaLibraryItemProtocol>,
        parent_type: VlcMediaLibraryParentGroupType,
    ) -> Self {
        Self {
            item,
            parent_type,
            thumbnail_name: None,
        }
    }

    pub fn with_thumbnail_name(mut self, thumbnail: impl Into<String>) -> Self {
        self.thumbnail_name = Some(thumbnail.into());
        self
    }
}

/// Pure-Rust representation of `@class VLCInputItem`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcInputItem {
    pub name: String,
    pub mrl: String,
    pub duration: VlcTick,
    pub thumbnail_name: Option<String>,
}

impl VlcInputItem {
    pub fn new(name: impl Into<String>, mrl: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            mrl: mrl.into(),
            duration: VLC_TICK_INVALID,
            thumbnail_name: None,
        }
    }
}

/// Protocol corresponding to `@protocol VLCLibraryTableCellViewProtocol<NSObject>`.
pub trait VlcLibraryTableCellViewProtocol {
    fn set_represented_item(&mut self, represented_item: VlcLibraryRepresentedItem);
}

/// Pure-Rust port of `@interface VLCLibraryTableCellView : NSTableCellView<VLCLibraryTableCellViewProtocol>`
/// declared in `modules/gui/macosx/library/VLCLibraryTableCellView.h`.
#[derive(Debug, Clone)]
pub struct VlcLibraryTableCellView {
    // IBOutlet properties
    pub tracking_view: VlcTrackingView,
    pub single_primary_title_text_field: NsTextField,
    pub secondary_title_text_field: NsTextField,
    pub primary_title_text_field: NsTextField,
    pub represented_image_view: VlcImageView,
    pub play_instantly_button: NsButton,
    pub audio_media_type_indicator: Option<NsTextField>,
    pub mark_unplayed_button: Option<VlcLibraryMarkUnplayedButton>,

    // State properties
    detail_mode: VlcLibraryTableCellDetailMode,
    represented_image_aspect_ratio: VlcLibraryTableCellImageAspectRatio,
    shows_mark_unplayed_button: bool,
    represented_item: Option<VlcLibraryRepresentedItem>,
    represented_input_item: Option<VlcInputItem>,
    represented_video_library_section: usize,

    // Internal layout state matching VLCLibraryTableCellView.m
    default_media_artwork_content_gravity: VlcImageViewContentGravity,
    audio_artwork_layout: bool,
}

/// Type alias matching the exact Objective-C class name `VLCLibraryTableCellView`.
pub type VLCLibraryTableCellView = VlcLibraryTableCellView;

impl Default for VlcLibraryTableCellView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryTableCellView {
    /// Creates a standard (audio/square-default) `VLCLibraryTableCellView`.
    pub fn new() -> Self {
        let mut cell = Self {
            tracking_view: VlcTrackingView::default(),
            single_primary_title_text_field: NsTextField::default(),
            secondary_title_text_field: NsTextField::default(),
            primary_title_text_field: NsTextField::default(),
            represented_image_view: VlcImageView::default(),
            play_instantly_button: NsButton::default(),
            audio_media_type_indicator: None,
            mark_unplayed_button: None,
            detail_mode: VlcLibraryTableCellDetailMode::PrimaryDetail,
            represented_image_aspect_ratio: VlcLibraryTableCellImageAspectRatio::Square,
            shows_mark_unplayed_button: false,
            represented_item: None,
            represented_input_item: None,
            represented_video_library_section: 0,
            default_media_artwork_content_gravity: VlcImageViewContentGravity::ResizeAspectFill,
            audio_artwork_layout: false,
        };
        cell.prepare_for_reuse();
        cell
    }

    /// Creates a video-nib `VLCLibraryTableCellView` with `audioMediaTypeIndicator` and
    /// `markUnplayedButton` connected, defaulting to widescreen (`16:9`) aspect ratio.
    pub fn new_video_cell() -> Self {
        let mut cell = Self::new();
        cell.audio_media_type_indicator = Some(NsTextField {
            string_value: "Audio".to_string(),
            hidden: true,
        });
        cell.mark_unplayed_button = Some(VlcLibraryMarkUnplayedButton::default());
        cell.set_represented_image_aspect_ratio(VlcLibraryTableCellImageAspectRatio::Video);
        cell.prepare_for_reuse();
        cell
    }

    /// Resets cell outlets and represented state for table-row reuse (`prepareForReuse`).
    pub fn prepare_for_reuse(&mut self) {
        self.represented_item = None;
        self.represented_input_item = None;
        self.shows_mark_unplayed_button = false;
        if let Some(button) = &mut self.mark_unplayed_button {
            button.image_name = None;
            button.tool_tip = None;
            button.accessibility_label = None;
            button.hidden = true;
        }
        self.detail_mode = VlcLibraryTableCellDetailMode::PrimaryDetail;
        if self.audio_media_type_indicator.is_none() {
            self.set_represented_image_aspect_ratio(VlcLibraryTableCellImageAspectRatio::Square);
        }
        self.represented_image_view.image_name = None;
        self.set_audio_artwork_layout(false);
        self.primary_title_text_field.hidden = true;
        self.secondary_title_text_field.hidden = true;
        self.single_primary_title_text_field.hidden = true;
        self.tracking_view.view_to_hide_identifier = None;
        self.play_instantly_button.hidden = true;
    }

    pub const fn detail_mode(&self) -> VlcLibraryTableCellDetailMode {
        self.detail_mode
    }

    pub fn set_detail_mode(&mut self, detail_mode: VlcLibraryTableCellDetailMode) {
        self.detail_mode = detail_mode;
    }

    pub const fn represented_image_aspect_ratio(&self) -> VlcLibraryTableCellImageAspectRatio {
        self.represented_image_aspect_ratio
    }

    pub fn set_represented_image_aspect_ratio(
        &mut self,
        aspect_ratio: VlcLibraryTableCellImageAspectRatio,
    ) {
        if self.represented_image_aspect_ratio == aspect_ratio {
            return;
        }
        self.represented_image_aspect_ratio = aspect_ratio;
        self.represented_image_view.aspect_ratio_multiplier = aspect_ratio.multiplier();
    }

    pub const fn shows_mark_unplayed_button(&self) -> bool {
        self.shows_mark_unplayed_button
    }

    /// Sets `showsMarkUnplayedButton`, validating that `markUnplayedButton` is connected
    /// when enabled and updating its visibility.
    pub fn set_shows_mark_unplayed_button(&mut self, shows: bool) -> VlcResult<()> {
        if shows && self.mark_unplayed_button.is_none() {
            return Err(VlcError::InvalidArg(
                "Mark as Unplayed button must be connected when enabled".to_string(),
            ));
        }
        self.shows_mark_unplayed_button = shows;
        self.update_mark_unplayed_button();
        Ok(())
    }

    pub fn represented_item(&self) -> Option<&VlcLibraryRepresentedItem> {
        self.represented_item.as_ref()
    }

    pub fn represented_input_item(&self) -> Option<&VlcInputItem> {
        self.represented_input_item.as_ref()
    }

    pub const fn represented_video_library_section(&self) -> usize {
        self.represented_video_library_section
    }

    /// Port of `- (NSString *)primaryDetailStringForItem:(id<VLCMediaLibraryItemProtocol>)item;`.
    pub fn primary_detail_string_for_item(
        &self,
        item: &dyn VlcMediaLibraryItemProtocol,
    ) -> String {
        match self.detail_mode {
            VlcLibraryTableCellDetailMode::PrimaryDetail => {
                item.primary_detail_string().to_string()
            }
            VlcLibraryTableCellDetailMode::Duration => item.duration_string().to_string(),
        }
    }

    /// Binds a `VLCInputItem` to this cell (`setRepresentedInputItem:`), clearing any
    /// previous `representedItem` and configuring single-line title display.
    pub fn set_represented_input_item(&mut self, input_item: VlcInputItem) {
        self.represented_item = None;
        self.set_audio_artwork_layout(false);
        self.update_mark_unplayed_button();

        self.primary_title_text_field.hidden = true;
        self.secondary_title_text_field.hidden = true;
        self.single_primary_title_text_field.hidden = false;
        self.single_primary_title_text_field.string_value = input_item.name.clone();
        self.represented_image_view.image_name = input_item.thumbnail_name.clone();

        self.tracking_view.view_to_hide_identifier = Some("playInstantlyButton".to_string());
        self.play_instantly_button.action = Some("playInputItemInstantly:".to_string());
        self.play_instantly_button.target_identifier = Some("self".to_string());
        self.represented_input_item = Some(input_item);
    }

    /// Configures this cell as a video library section row (`setRepresentedVideoLibrarySection:`).
    pub fn set_represented_video_library_section(
        &mut self,
        section: usize,
        has_recent_media: bool,
    ) -> VlcResult<()> {
        let section_base = VlcMediaLibraryParentGroupType::RecentVideos as usize;
        let adjustment = if has_recent_media {
            section_base
        } else {
            section_base + 1
        };
        let resolved = section + adjustment;
        let section_string = if resolved == VlcMediaLibraryParentGroupType::RecentVideos as usize {
            "Recents"
        } else if resolved == VlcMediaLibraryParentGroupType::VideoLibrary as usize {
            "Library"
        } else {
            return Err(VlcError::InvalidArg(format!(
                "invalid video library section index {section}"
            )));
        };

        self.single_primary_title_text_field.hidden = false;
        self.single_primary_title_text_field.string_value = section_string.to_string();
        self.represented_image_view.image_name = Some("VLCNoArtImage".to_string());
        self.represented_video_library_section = section;
        Ok(())
    }

    /// Clears the mark-as-unplayed button visibility when an unplayed mark action succeeds.
    pub fn mark_as_unplayed(&mut self) -> bool {
        let Some(rep) = &self.represented_item else {
            return false;
        };
        let button_hidden = self
            .mark_unplayed_button
            .as_ref()
            .is_none_or(|b| b.hidden);
        if !self.shows_mark_unplayed_button || button_hidden || !rep.item.is_media_item() {
            return false;
        }
        if let Some(button) = &mut self.mark_unplayed_button {
            button.hidden = true;
        }
        true
    }

    fn set_audio_artwork_layout(&mut self, audio: bool) {
        self.audio_artwork_layout = audio;
        if let Some(indicator) = &mut self.audio_media_type_indicator {
            indicator.hidden = !audio;
        }
        if self.audio_media_type_indicator.is_some() {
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
            self.default_media_artwork_content_gravity
        };
    }

    fn update_mark_unplayed_button(&mut self) {
        if let Some(button) = &mut self.mark_unplayed_button {
            button.hidden = true;
        }
        if !self.shows_mark_unplayed_button {
            return;
        }
        let Some(rep) = &self.represented_item else {
            return;
        };
        if !rep.item.is_media_item() || rep.item.last_played_date() <= 0 {
            return;
        }
        let media_type = rep.item.media_type();
        if let Some(button) = &mut self.mark_unplayed_button {
            button.configure_for_media_type(media_type);
            button.hidden = false;
        }
    }
}

impl VlcLibraryTableCellViewProtocol for VlcLibraryTableCellView {
    fn set_represented_item(&mut self, represented_item: VlcLibraryRepresentedItem) {
        self.represented_input_item = None;

        let is_audio = represented_item.item.media_type() == VlcMlMediaType::Audio;
        self.set_audio_artwork_layout(is_audio);

        self.tracking_view.view_to_hide_identifier = Some("playInstantlyButton".to_string());
        self.play_instantly_button.action = Some("playMediaItemInstantly:".to_string());
        self.play_instantly_button.target_identifier = Some("self".to_string());
        self.represented_image_view.image_name = represented_item.thumbnail_name.clone();

        let detail = self.primary_detail_string_for_item(represented_item.item.as_ref());
        let display = represented_item.item.display_string().to_string();
        if !detail.is_empty() {
            self.single_primary_title_text_field.hidden = true;
            self.primary_title_text_field.hidden = false;
            self.primary_title_text_field.string_value = display;
            self.secondary_title_text_field.hidden = false;
            self.secondary_title_text_field.string_value = detail;
        } else {
            self.primary_title_text_field.hidden = true;
            self.secondary_title_text_field.hidden = true;
            self.single_primary_title_text_field.hidden = false;
            self.single_primary_title_text_field.string_value = display;
        }

        self.represented_item = Some(represented_item);
        self.update_mark_unplayed_button();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifier_and_enum_discriminants_match_header() {
        assert_eq!(
            VLC_LIBRARY_TABLE_CELL_VIEW_IDENTIFIER,
            "VLCLibraryTableCellViewIdentifier"
        );
        assert_eq!(VlcLibraryTableCellDetailMode::PrimaryDetail as usize, 0);
        assert_eq!(VlcLibraryTableCellDetailMode::Duration as usize, 1);
        assert_eq!(VlcLibraryTableCellImageAspectRatio::Square as usize, 0);
        assert_eq!(VlcLibraryTableCellImageAspectRatio::Video as usize, 1);
        assert!((VlcLibraryTableCellImageAspectRatio::Square.multiplier() - 1.0).abs() < 1e-12);
        assert!(
            (VlcLibraryTableCellImageAspectRatio::Video.multiplier() - (16.0 / 9.0)).abs()
                < 1e-12
        );
    }

    #[test]
    fn primary_detail_string_follows_detail_mode() {
        let mut cell = VlcLibraryTableCellView::new();
        let track = VlcMediaLibraryItemRecord::new(1, "Track One", VlcMlMediaType::Audio)
            .with_details("Artist Name", "03:45");

        assert_eq!(cell.primary_detail_string_for_item(&track), "Artist Name");

        cell.set_detail_mode(VlcLibraryTableCellDetailMode::Duration);
        assert_eq!(cell.primary_detail_string_for_item(&track), "03:45");
    }

    #[test]
    fn set_represented_item_updates_titles_aspect_ratio_and_unplayed_button() {
        let mut cell = VlcLibraryTableCellView::new_video_cell();
        cell.set_shows_mark_unplayed_button(true)
            .expect("video cell has markUnplayedButton");

        let audio_item = Arc::new(
            VlcMediaLibraryItemRecord::new(42, "Podcast Ep 1", VlcMlMediaType::Audio)
                .with_details("Host", "45:00")
                .with_last_played_date(1_700_000_000),
        );
        let rep = VlcLibraryRepresentedItem::new(audio_item, VlcMediaLibraryParentGroupType::Unknown)
            .with_thumbnail_name("cover.png");
        cell.set_represented_item(rep);

        assert_eq!(
            cell.represented_image_aspect_ratio(),
            VlcLibraryTableCellImageAspectRatio::Square
        );
        assert_eq!(
            cell.audio_media_type_indicator.as_ref().map(|t| t.hidden),
            Some(false)
        );
        assert!(!cell.primary_title_text_field.hidden);
        assert_eq!(cell.primary_title_text_field.string_value, "Podcast Ep 1");
        assert!(!cell.secondary_title_text_field.hidden);
        assert_eq!(cell.secondary_title_text_field.string_value, "Host");
        assert!(cell.single_primary_title_text_field.hidden);
        assert_eq!(
            cell.represented_image_view.image_name.as_deref(),
            Some("cover.png")
        );
        assert_eq!(
            cell.mark_unplayed_button.as_ref().map(|b| b.hidden),
            Some(false)
        );
        assert!(cell.mark_as_unplayed());
        assert_eq!(
            cell.mark_unplayed_button.as_ref().map(|b| b.hidden),
            Some(true)
        );
    }

    #[test]
    fn input_item_and_video_library_sections_configure_cell_cleanly() {
        let mut cell = VlcLibraryTableCellView::new();
        assert!(cell.set_shows_mark_unplayed_button(true).is_err());

        cell.set_represented_input_item(VlcInputItem::new("clip.mkv", "file:///clip.mkv"));
        assert!(cell.represented_item().is_none());
        assert!(cell.represented_input_item().is_some());
        assert!(!cell.single_primary_title_text_field.hidden);
        assert_eq!(cell.single_primary_title_text_field.string_value, "clip.mkv");

        cell.set_represented_video_library_section(0, true)
            .expect("recents section");
        assert_eq!(cell.single_primary_title_text_field.string_value, "Recents");

        cell.set_represented_video_library_section(0, false)
            .expect("library section when no recents");
        assert_eq!(cell.single_primary_title_text_field.string_value, "Library");
        assert_eq!(cell.represented_video_library_section(), 0);
        assert!(cell.set_represented_video_library_section(5, true).is_err());
    }
}
