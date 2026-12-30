//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryCollectionViewMediaItemSupplementaryDetailView.m`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/macosx/library/VLCLibraryCollectionViewMediaItemSupplementaryDetailView.m`
//! - Original author: Claudio Cambra <claudio.cambra@gmail.com>
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC licensing)
//!
//! This module models the macOS library collection-view media-item supplementary detail view,
//! including its supplementary element identifiers, typography/color styling, year/duration/type
//! formatting, full last-played timestamp formatting, rating scaling, metadata visibility rules,
//! stale-thumbnail cancellation guard, and interactive view actions.

use std::fmt;

use crate::prelude::*;

/// Collection view supplementary view reuse identifier (`VLCLibraryCollectionViewMediaItemSupplementaryDetailViewIdentifier`).
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewIdentifier";

/// Collection view supplementary element kind (`VLCLibraryCollectionViewMediaItemSupplementaryDetailViewKind`).
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewIdentifier";

/// Maximum normalized media rating stored on `VLCMediaLibraryMediaItem` (`0..=100`).
pub const MEDIA_ITEM_MAX_RATING: f64 = 100.0;

/// Default rating indicator maximum value (5-star AppKit `NSLevelIndicator` default).
pub const DEFAULT_RATING_INDICATOR_MAX_VALUE: f64 = 5.0;

/// Font style tokens matching `NSFont+VLCAdditions`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibraryFontStyle {
    #[default]
    Default,
    SubsectionHeader,
    SubsectionSubheader,
}

/// Semantic color tokens matching `NSColor+VLCAdditions` and AppKit system colors.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibraryColor {
    #[default]
    Label,
    SecondaryLabel,
    VlcAccent,
}

/// Button / toggle control state matching `NSControlStateValue`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ControlStateValue {
    #[default]
    Off,
    On,
}

/// Actions wired in `awakeFromNib` and `updateRepresentation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DetailViewAction {
    Play,
    Enqueue,
    PrimaryDetail,
    SecondaryDetail,
    Favorite,
    Rating,
    OpenPath,
}

/// Parent container context carried by `VLCLibraryRepresentedItem`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibraryParentType {
    #[default]
    Unknown,
    Audio,
    Video,
    Album,
    Artist,
    Genre,
    Show,
    Playlist,
}

/// Model for a text field control (`NSTextField`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TextFieldState {
    pub string_value: String,
    pub font: LibraryFontStyle,
    pub hidden: bool,
}

/// Model for a button control (`NSButton`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ButtonState {
    pub title: String,
    pub font: LibraryFontStyle,
    pub enabled: bool,
    pub hidden: bool,
    pub state: ControlStateValue,
    pub content_tint_color: Option<LibraryColor>,
    pub bezel_color: Option<LibraryColor>,
    pub action: Option<DetailViewAction>,
}

/// Model for `VLCLibraryRatingIndicator` (`NSLevelIndicator` subclass).
#[derive(Debug, Clone, PartialEq)]
pub struct RatingIndicatorState {
    pub double_value: f64,
    pub max_value: f64,
    pub committed_value: f64,
    pub hidden: bool,
}

impl Default for RatingIndicatorState {
    fn default() -> Self {
        Self {
            double_value: 0.0,
            max_value: DEFAULT_RATING_INDICATOR_MAX_VALUE,
            committed_value: 0.0,
            hidden: false,
        }
    }
}

impl RatingIndicatorState {
    /// Commits `double_value` as `committed_value` (`[control commitCurrentValue]`).
    pub fn commit_current_value(&mut self) {
        self.committed_value = self.double_value;
    }
}

/// Model for `NSStackView` / `NSBox` visibility containers.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct VisibilityContainerState {
    pub hidden: bool,
}

/// Lightweight image handle representing an `NSImage` rendered into `VLCImageView`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LibraryImage {
    pub cache_key: String,
    pub width: u32,
    pub height: u32,
}

/// Model for `VLCImageView`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ImageViewState {
    pub image: Option<LibraryImage>,
}

/// Model for `VLCMediaLibraryFile`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MediaLibraryFile {
    pub mrl: String,
    pub last_modification_date: i64,
}

/// Model for `VLCMediaLibraryMovie`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MediaLibraryMovie {
    pub summary: String,
}

/// Model for `VLCMediaLibraryShowEpisode`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MediaLibraryShowEpisode {
    pub summary: String,
}

/// Model for `VLCInputItem`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LibraryInputItem {
    pub name: String,
    pub decoded_mrl: String,
    pub disc_number: String,
    pub copyright: String,
    pub content_description: String,
    pub director: String,
    pub actors: String,
}

impl LibraryInputItem {
    /// Populates a `VlcMeta` map from the input item's string metadata fields.
    pub fn to_vlc_meta(&self) -> VlcMeta {
        let mut meta = VlcMeta::new();
        if !self.name.is_empty() {
            meta.set("title", self.name.clone());
        }
        if !self.decoded_mrl.is_empty() {
            meta.set("url", self.decoded_mrl.clone());
        }
        if !self.disc_number.is_empty() {
            meta.set("disc_number", self.disc_number.clone());
        }
        if !self.copyright.is_empty() {
            meta.set("copyright", self.copyright.clone());
        }
        if !self.content_description.is_empty() {
            meta.set("description", self.content_description.clone());
        }
        if !self.director.is_empty() {
            meta.set("director", self.director.clone());
        }
        if !self.actors.is_empty() {
            meta.set("actors", self.actors.clone());
        }
        meta
    }
}

/// Target descriptor emitted when invoking `primaryDetailAction:` or `secondaryDetailAction:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetailNavigationTarget {
    pub library_id: i64,
    pub label: String,
}

/// Model for `VLCMediaLibraryMediaItem`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MediaLibraryMediaItem {
    pub library_id: i64,
    pub display_string: String,
    pub primary_detail_string: String,
    pub secondary_detail_string: String,
    pub duration_string: String,
    pub duration: VlcTick,
    pub readable_media_type: String,
    pub readable_media_sub_type: String,
    pub year: i64,
    pub last_played_date: i64,
    pub rating: i32,
    pub favorited: bool,
    pub primary_actionable_detail: bool,
    pub secondary_actionable_detail: bool,
    pub primary_detail_target: Option<DetailNavigationTarget>,
    pub secondary_detail_target: Option<DetailNavigationTarget>,
    pub labels: Vec<String>,
    pub files: Vec<MediaLibraryFile>,
    pub movie: Option<MediaLibraryMovie>,
    pub show_episode: Option<MediaLibraryShowEpisode>,
    pub input_item: LibraryInputItem,
}

impl MediaLibraryMediaItem {
    /// Returns a formatted `MM:SS` or `HH:MM:SS` duration string from a `VlcTick`.
    pub fn format_duration_tick(duration: VlcTick) -> String {
        if duration <= VLC_TICK_INVALID {
            return "00:00".to_string();
        }
        let total_secs = sec_from_vlc_tick(duration).max(0);
        let hours = total_secs / 3600;
        let minutes = (total_secs % 3600) / 60;
        let seconds = total_secs % 60;
        if hours > 0 {
            format!("{hours:02}:{minutes:02}:{seconds:02}")
        } else {
            format!("{minutes:02}:{seconds:02}")
        }
    }
}

/// Model for `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LibraryRepresentedItem {
    pub item: MediaLibraryMediaItem,
    pub parent_type: LibraryParentType,
}

/// Host callbacks required by the detail view's interactive `IBAction` handlers.
pub trait LibraryDetailHost {
    fn play_item(&mut self, item: &LibraryRepresentedItem) -> VlcResult<()>;
    fn queue_item(&mut self, item: &LibraryRepresentedItem) -> VlcResult<()>;
    fn reveal_in_finder(&mut self, item: &LibraryRepresentedItem) -> VlcResult<()>;
    fn present_library_item(&mut self, target: &DetailNavigationTarget) -> VlcResult<()>;
    fn toggle_favorite(&mut self, library_id: i64) -> VlcResult<()>;
    fn media_item_for_library_id(&self, library_id: i64) -> VlcResult<MediaLibraryMediaItem>;
    fn set_media_item_rating(&mut self, library_id: i64, rating: i32) -> VlcResult<()>;
}

/// Pure-Rust representation of `VLCLibraryCollectionViewMediaItemSupplementaryDetailView`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LibraryCollectionViewMediaItemSupplementaryDetailView {
    pub represented_item: Option<LibraryRepresentedItem>,
    pub media_item_title_text_field: TextFieldState,
    pub media_item_primary_detail_button: ButtonState,
    pub media_item_secondary_detail_button: ButtonState,
    pub media_item_favorite_button: ButtonState,
    pub media_item_year_and_duration_and_type_text_field: TextFieldState,
    pub media_item_rating_indicator: RatingIndicatorState,
    pub media_item_file_name_text_field: TextFieldState,
    pub media_item_path_text_field: TextFieldState,
    pub media_item_path_title_button: ButtonState,
    pub media_item_labels_title_text_field: TextFieldState,
    pub media_item_labels_text_field: TextFieldState,
    pub media_item_last_played_text_field: TextFieldState,
    pub media_item_last_played_title_text_field: TextFieldState,
    pub media_item_copyright_text_field: TextFieldState,
    pub media_item_copyright_title_text_field: TextFieldState,
    pub media_item_content_description_text_field: TextFieldState,
    pub media_item_content_description_title_text_field: TextFieldState,
    pub media_item_artwork_image_view: ImageViewState,
    pub play_media_item_button: ButtonState,
    pub enqueue_button: ButtonState,
    pub media_item_summary_separator: VisibilityContainerState,
    pub media_item_summary_stack_view: VisibilityContainerState,
    pub media_item_summary_text_field: TextFieldState,
    pub media_item_director_text_field: TextFieldState,
    pub media_item_director_title_text_field: TextFieldState,
    pub media_item_actors_text_field: TextFieldState,
    pub media_item_actors_title_text_field: TextFieldState,
    pub play_enqueue_configured: bool,
}

impl LibraryCollectionViewMediaItemSupplementaryDetailView {
    /// Creates a new detail view initialized with default AppKit outlet states.
    pub fn new() -> Self {
        Self::default()
    }

    /// Ports `- (void)awakeFromNib`.
    pub fn awake_from_nib(&mut self) {
        self.media_item_title_text_field.font = LibraryFontStyle::SubsectionHeader;
        self.media_item_primary_detail_button.font = LibraryFontStyle::SubsectionSubheader;
        self.media_item_secondary_detail_button.font = LibraryFontStyle::SubsectionSubheader;

        self.media_item_primary_detail_button.content_tint_color = Some(LibraryColor::VlcAccent);
        self.media_item_secondary_detail_button.content_tint_color =
            Some(LibraryColor::SecondaryLabel);

        self.play_media_item_button.bezel_color = Some(LibraryColor::VlcAccent);
        self.configure_play_and_enqueue_buttons();
    }

    fn configure_play_and_enqueue_buttons(&mut self) {
        self.play_media_item_button.action = Some(DetailViewAction::Play);
        self.enqueue_button.action = Some(DetailViewAction::Enqueue);
        self.media_item_path_title_button.action = Some(DetailViewAction::OpenPath);
        self.play_enqueue_configured = true;
    }

    /// Ports `+ (NSDateFormatter *)lastPlayedDateFormatter` formatting in full UTC date+time style.
    pub fn format_last_played_date(unix_timestamp_secs: i64) -> String {
        format_full_utc_datetime(unix_timestamp_secs)
    }

    /// Ports `- (NSString *)formattedYearAndDurationAndTypeString`.
    pub fn formatted_year_and_duration_and_type_string(&self) -> String {
        let Some(represented) = self.represented_item.as_ref() else {
            return String::new();
        };

        let actual_item = &represented.item;
        let mut strings: Vec<String> = Vec::new();

        if actual_item.year > 0 {
            let year = civil_from_unix_timestamp(actual_item.year).year;
            strings.push(year.to_string());
        } else if let Some(first_file) = actual_item.files.first() {
            if first_file.last_modification_date > 0 {
                let year = civil_from_unix_timestamp(first_file.last_modification_date).year;
                strings.push(year.to_string());
            }
        }

        if actual_item.primary_detail_string != actual_item.duration_string
            && !actual_item.duration_string.is_empty()
        {
            strings.push(actual_item.duration_string.clone());
        }

        if !actual_item.readable_media_type.is_empty() {
            strings.push(actual_item.readable_media_type.clone());
        }
        if !actual_item.readable_media_sub_type.is_empty() {
            strings.push(actual_item.readable_media_sub_type.clone());
        }

        let disc_number = &actual_item.input_item.disc_number;
        if !disc_number.is_empty() && disc_number != "0" {
            strings.push(format!("Disc {disc_number}"));
        }

        strings.join(" \u{00b7} ")
    }

    /// Ports `- (void)updateRepresentation`.
    pub fn update_representation(&mut self) -> VlcResult<()> {
        let represented = self
            .represented_item
            .as_ref()
            .ok_or_else(|| VlcError::NoObj)?
            .clone();
        let actual_item = &represented.item;

        self.media_item_title_text_field.string_value = actual_item.display_string.clone();
        self.media_item_primary_detail_button.title = actual_item.primary_detail_string.clone();
        self.media_item_secondary_detail_button.title = actual_item.secondary_detail_string.clone();
        self.media_item_year_and_duration_and_type_text_field.string_value =
            self.formatted_year_and_duration_and_type_string();
        self.media_item_file_name_text_field.string_value = actual_item.input_item.name.clone();
        self.media_item_path_text_field.string_value = actual_item.input_item.decoded_mrl.clone();

        let primary_actionable_detail = actual_item.primary_actionable_detail;
        let secondary_actionable_detail = actual_item.secondary_actionable_detail;
        self.media_item_primary_detail_button.enabled = primary_actionable_detail;
        self.media_item_secondary_detail_button.enabled = secondary_actionable_detail;

        self.media_item_primary_detail_button.content_tint_color = Some(
            if primary_actionable_detail {
                LibraryColor::VlcAccent
            } else {
                LibraryColor::Label
            },
        );
        self.media_item_secondary_detail_button.content_tint_color = Some(
            if secondary_actionable_detail {
                LibraryColor::VlcAccent
            } else {
                LibraryColor::Label
            },
        );

        self.media_item_favorite_button.state = if actual_item.favorited {
            ControlStateValue::On
        } else {
            ControlStateValue::Off
        };

        self.media_item_primary_detail_button.action = Some(DetailViewAction::PrimaryDetail);
        self.media_item_secondary_detail_button.action = Some(DetailViewAction::SecondaryDetail);
        self.media_item_favorite_button.action = Some(DetailViewAction::Favorite);

        let rating_control_max = self.media_item_rating_indicator.max_value;
        if rating_control_max > 0.0 {
            let proportion_of_max_rating = MEDIA_ITEM_MAX_RATING / rating_control_max;
            self.media_item_rating_indicator.double_value =
                (actual_item.rating as f64) / proportion_of_max_rating;
        } else {
            self.media_item_rating_indicator.double_value = 0.0;
        }

        let labels_hidden = actual_item.labels.is_empty();
        self.media_item_labels_text_field.hidden = labels_hidden;
        self.media_item_labels_title_text_field.hidden = labels_hidden;
        if !labels_hidden {
            self.media_item_labels_text_field.string_value = actual_item.labels.join(", ");
        } else {
            self.media_item_labels_text_field.string_value.clear();
        }

        let last_played_hidden = actual_item.last_played_date == 0;
        self.media_item_last_played_text_field.hidden = last_played_hidden;
        self.media_item_last_played_title_text_field.hidden = last_played_hidden;
        if actual_item.last_played_date > 0 {
            self.media_item_last_played_text_field.string_value =
                Self::format_last_played_date(actual_item.last_played_date);
        } else {
            self.media_item_last_played_text_field.string_value.clear();
        }

        let summary = actual_item
            .movie
            .as_ref()
            .map(|movie| movie.summary.as_str())
            .or_else(|| {
                actual_item
                    .show_episode
                    .as_ref()
                    .map(|episode| episode.summary.as_str())
            })
            .unwrap_or("");
        let summary_hidden = summary.is_empty();
        self.media_item_summary_stack_view.hidden = summary_hidden;
        self.media_item_summary_separator.hidden = summary_hidden;
        self.media_item_summary_text_field.string_value = summary.to_string();

        let input_item = &actual_item.input_item;
        apply_optional_text_field(
            &mut self.media_item_copyright_text_field,
            &mut self.media_item_copyright_title_text_field,
            &input_item.copyright,
        );
        apply_optional_text_field(
            &mut self.media_item_content_description_text_field,
            &mut self.media_item_content_description_title_text_field,
            &input_item.content_description,
        );
        apply_optional_text_field(
            &mut self.media_item_director_text_field,
            &mut self.media_item_director_title_text_field,
            &input_item.director,
        );
        apply_optional_text_field(
            &mut self.media_item_actors_text_field,
            &mut self.media_item_actors_title_text_field,
            &input_item.actors,
        );

        Ok(())
    }

    /// Ports the asynchronous thumbnail completion guard in `updateRepresentation`.
    ///
    /// Returns `true` if the thumbnail matched the currently represented media item and was applied.
    pub fn apply_thumbnail_if_matching(
        &mut self,
        expected_library_id: i64,
        thumbnail: LibraryImage,
    ) -> bool {
        let Some(represented) = self.represented_item.as_ref() else {
            return false;
        };
        if represented.item.library_id != expected_library_id {
            return false;
        }
        self.media_item_artwork_image_view.image = Some(thumbnail);
        true
    }

    /// Ports `- (IBAction)playAction:(id)sender`.
    pub fn play_action(&self, host: &mut dyn LibraryDetailHost) -> VlcResult<()> {
        let represented = self.represented_item.as_ref().ok_or(VlcError::NoObj)?;
        host.play_item(represented)
    }

    /// Ports `- (IBAction)enqueueAction:(id)sender`.
    pub fn enqueue_action(&self, host: &mut dyn LibraryDetailHost) -> VlcResult<()> {
        let represented = self.represented_item.as_ref().ok_or(VlcError::NoObj)?;
        host.queue_item(represented)
    }

    /// Ports `- (IBAction)primaryDetailAction:(id)sender`.
    pub fn primary_detail_action(&self, host: &mut dyn LibraryDetailHost) -> VlcResult<()> {
        let Some(represented) = self.represented_item.as_ref() else {
            return Ok(());
        };
        let actual_item = &represented.item;
        if !actual_item.primary_actionable_detail {
            return Ok(());
        }
        let target = actual_item
            .primary_detail_target
            .as_ref()
            .ok_or_else(|| VlcError::NotFound("primary actionable detail target".to_string()))?;
        host.present_library_item(target)
    }

    /// Ports `- (IBAction)secondaryDetailAction:(id)sender`.
    pub fn secondary_detail_action(&self, host: &mut dyn LibraryDetailHost) -> VlcResult<()> {
        let Some(represented) = self.represented_item.as_ref() else {
            return Ok(());
        };
        let actual_item = &represented.item;
        if !actual_item.secondary_actionable_detail {
            return Ok(());
        }
        let target = actual_item
            .secondary_detail_target
            .as_ref()
            .ok_or_else(|| VlcError::NotFound("secondary actionable detail target".to_string()))?;
        host.present_library_item(target)
    }

    /// Ports `- (IBAction)favoriteAction:(id)sender`.
    pub fn favorite_action(&mut self, host: &mut dyn LibraryDetailHost) -> VlcResult<()> {
        let (library_id, parent_type) = {
            let represented = self.represented_item.as_ref().ok_or(VlcError::NoObj)?;
            (represented.item.library_id, represented.parent_type)
        };

        host.toggle_favorite(library_id)?;
        let updated_item = host.media_item_for_library_id(library_id)?;
        self.represented_item = Some(LibraryRepresentedItem {
            item: updated_item,
            parent_type,
        });
        self.update_representation()
    }

    /// Ports `- (IBAction)ratingAction:(id)sender`.
    pub fn rating_action(
        &mut self,
        control_value: f64,
        control_max_value: f64,
        host: &mut dyn LibraryDetailHost,
    ) -> VlcResult<i32> {
        if !control_max_value.is_finite() || control_max_value <= 0.0 {
            return Err(VlcError::InvalidArg(
                "rating indicator maxValue must be finite and > 0".to_string(),
            ));
        }
        if !control_value.is_finite() {
            return Err(VlcError::InvalidArg(
                "rating indicator doubleValue must be finite".to_string(),
            ));
        }

        let proportion = MEDIA_ITEM_MAX_RATING / control_max_value;
        let rating = (control_value * proportion) as i32;

        let library_id = {
            let represented = self.represented_item.as_mut().ok_or(VlcError::NoObj)?;
            represented.item.rating = rating;
            represented.item.library_id
        };

        host.set_media_item_rating(library_id, rating)?;
        self.media_item_rating_indicator.max_value = control_max_value;
        self.media_item_rating_indicator.double_value = control_value;
        self.media_item_rating_indicator.commit_current_value();

        Ok(rating)
    }

    /// Ports `- (IBAction)openPathAction:(id)sender`.
    pub fn open_path_action(&self, host: &mut dyn LibraryDetailHost) -> VlcResult<()> {
        let represented = self.represented_item.as_ref().ok_or(VlcError::NoObj)?;
        host.reveal_in_finder(represented)
    }
}

fn apply_optional_text_field(
    value_field: &mut TextFieldState,
    title_field: &mut TextFieldState,
    value: &str,
) {
    let hidden = value.is_empty();
    value_field.hidden = hidden;
    title_field.hidden = hidden;
    value_field.string_value = value.to_string();
}

/// Decomposed UTC civil date and time components.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct UtcCivilDateTime {
    year: i64,
    month: u8,
    day: u8,
    weekday: u8,
    hour: u8,
    minute: u8,
    second: u8,
}

impl fmt::Display for UtcCivilDateTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const WEEKDAYS: [&str; 7] = [
            "Sunday",
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
        ];
        const MONTHS: [&str; 12] = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        let weekday_name = WEEKDAYS.get(self.weekday as usize).copied().unwrap_or("Unknown");
        let month_name = MONTHS
            .get((self.month.saturating_sub(1)) as usize)
            .copied()
            .unwrap_or("Unknown");
        write!(
            f,
            "{weekday_name}, {month_name} {}, {} at {:02}:{:02}:{:02} UTC",
            self.day, self.year, self.hour, self.minute, self.second
        )
    }
}

/// Converts a Unix timestamp (seconds since 1970-01-01T00:00:00Z) to UTC civil components.
fn civil_from_unix_timestamp(unix_secs: i64) -> UtcCivilDateTime {
    let days = unix_secs.div_euclid(86_400);
    let secs_of_day = unix_secs.rem_euclid(86_400);

    let hour = (secs_of_day / 3_600) as u8;
    let minute = ((secs_of_day % 3_600) / 60) as u8;
    let second = (secs_of_day % 60) as u8;

    // 1970-01-01 was Thursday (index 4 when Sunday = 0).
    let weekday = (days + 4).rem_euclid(7) as u8;

    // Civil-from-days algorithm (Howard Hinnant, public domain).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let year = y + if m <= 2 { 1 } else { 0 };

    UtcCivilDateTime {
        year,
        month: m as u8,
        day: d as u8,
        weekday,
        hour,
        minute,
        second,
    }
}

fn format_full_utc_datetime(unix_secs: i64) -> String {
    civil_from_unix_timestamp(unix_secs).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockHost {
        played: Vec<i64>,
        queued: Vec<i64>,
        revealed: Vec<i64>,
        presented: Vec<DetailNavigationTarget>,
        favorited_state: bool,
        stored_rating: i32,
        base_item: MediaLibraryMediaItem,
    }

    impl LibraryDetailHost for MockHost {
        fn play_item(&mut self, item: &LibraryRepresentedItem) -> VlcResult<()> {
            self.played.push(item.item.library_id);
            Ok(())
        }

        fn queue_item(&mut self, item: &LibraryRepresentedItem) -> VlcResult<()> {
            self.queued.push(item.item.library_id);
            Ok(())
        }

        fn reveal_in_finder(&mut self, item: &LibraryRepresentedItem) -> VlcResult<()> {
            self.revealed.push(item.item.library_id);
            Ok(())
        }

        fn present_library_item(&mut self, target: &DetailNavigationTarget) -> VlcResult<()> {
            self.presented.push(target.clone());
            Ok(())
        }

        fn toggle_favorite(&mut self, _library_id: i64) -> VlcResult<()> {
            self.favorited_state = !self.favorited_state;
            Ok(())
        }

        fn media_item_for_library_id(&self, _library_id: i64) -> VlcResult<MediaLibraryMediaItem> {
            let mut updated = self.base_item.clone();
            updated.favorited = self.favorited_state;
            updated.rating = self.stored_rating;
            Ok(updated)
        }

        fn set_media_item_rating(&mut self, _library_id: i64, rating: i32) -> VlcResult<()> {
            self.stored_rating = rating;
            Ok(())
        }
    }

    fn sample_item() -> MediaLibraryMediaItem {
        MediaLibraryMediaItem {
            library_id: 42,
            display_string: "Example Track".to_string(),
            primary_detail_string: "Artist Name".to_string(),
            secondary_detail_string: "Album Title".to_string(),
            duration_string: MediaLibraryMediaItem::format_duration_tick(vlc_tick_from_sec(215)),
            duration: vlc_tick_from_sec(215),
            readable_media_type: "Audio".to_string(),
            readable_media_sub_type: "FLAC".to_string(),
            year: 1_704_067_200, // 2024-01-01T00:00:00Z
            last_played_date: 1_735_689_600, // 2025-01-01T00:00:00Z
            rating: 80,
            favorited: false,
            primary_actionable_detail: true,
            secondary_actionable_detail: false,
            primary_detail_target: Some(DetailNavigationTarget {
                library_id: 7,
                label: "Artist Name".to_string(),
            }),
            secondary_detail_target: None,
            labels: vec!["Ambient".to_string(), "Lossless".to_string()],
            files: vec![MediaLibraryFile {
                mrl: "file:///music/track.flac".to_string(),
                last_modification_date: 1_672_531_200,
            }],
            movie: Some(MediaLibraryMovie {
                summary: "Test summary".to_string(),
            }),
            show_episode: None,
            input_item: LibraryInputItem {
                name: "track.flac".to_string(),
                decoded_mrl: "/music/track.flac".to_string(),
                disc_number: "2".to_string(),
                copyright: "2024 Example".to_string(),
                content_description: String::new(),
                director: String::new(),
                actors: "Performer A".to_string(),
            },
        }
    }

    #[test]
    fn constants_and_awake_from_nib_match_upstream() {
        assert_eq!(
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER,
            "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewIdentifier"
        );
        assert_eq!(
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND,
            "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewIdentifier"
        );

        let mut view = LibraryCollectionViewMediaItemSupplementaryDetailView::new();
        view.awake_from_nib();

        assert_eq!(view.media_item_title_text_field.font, LibraryFontStyle::SubsectionHeader);
        assert_eq!(
            view.media_item_primary_detail_button.font,
            LibraryFontStyle::SubsectionSubheader
        );
        assert_eq!(
            view.media_item_primary_detail_button.content_tint_color,
            Some(LibraryColor::VlcAccent)
        );
        assert_eq!(
            view.media_item_secondary_detail_button.content_tint_color,
            Some(LibraryColor::SecondaryLabel)
        );
        assert_eq!(view.play_media_item_button.bezel_color, Some(LibraryColor::VlcAccent));
        assert!(view.play_enqueue_configured);
    }

    #[test]
    fn formatting_year_duration_type_and_update_representation() {
        let mut view = LibraryCollectionViewMediaItemSupplementaryDetailView::new();
        view.awake_from_nib();
        assert_eq!(view.formatted_year_and_duration_and_type_string(), "");

        view.represented_item = Some(LibraryRepresentedItem {
            item: sample_item(),
            parent_type: LibraryParentType::Album,
        });
        view.update_representation().expect("representation updates");

        assert_eq!(
            view.media_item_year_and_duration_and_type_text_field.string_value,
            "2024 \u{00b7} 03:35 \u{00b7} Audio \u{00b7} FLAC \u{00b7} Disc 2"
        );
        assert!(!view.media_item_labels_text_field.hidden);
        assert_eq!(view.media_item_labels_text_field.string_value, "Ambient, Lossless");
        assert!(!view.media_item_last_played_text_field.hidden);
        assert_eq!(
            view.media_item_last_played_text_field.string_value,
            "Wednesday, January 1, 2025 at 00:00:00 UTC"
        );
        assert!(!view.media_item_summary_stack_view.hidden);
        assert_eq!(view.media_item_summary_text_field.string_value, "Test summary");
        assert!(view.media_item_content_description_text_field.hidden);
        assert!(view.media_item_director_text_field.hidden);
        assert!(!view.media_item_actors_text_field.hidden);
        assert!((view.media_item_rating_indicator.double_value - 4.0).abs() < f64::EPSILON);
        assert!(view.media_item_primary_detail_button.enabled);
        assert!(!view.media_item_secondary_detail_button.enabled);
        assert_eq!(
            view.media_item_secondary_detail_button.content_tint_color,
            Some(LibraryColor::Label)
        );
    }

    #[test]
    fn actions_thumbnail_guard_and_rating_scaling() {
        let item = sample_item();
        let mut host = MockHost {
            base_item: item.clone(),
            ..MockHost::default()
        };
        let mut view = LibraryCollectionViewMediaItemSupplementaryDetailView::new();
        view.represented_item = Some(LibraryRepresentedItem {
            item,
            parent_type: LibraryParentType::Audio,
        });
        view.update_representation().unwrap();

        // Stale thumbnail for another library ID must be ignored.
        assert!(!view.apply_thumbnail_if_matching(
            999,
            LibraryImage {
                cache_key: "stale".to_string(),
                width: 64,
                height: 64,
            }
        ));
        assert!(view.media_item_artwork_image_view.image.is_none());

        assert!(view.apply_thumbnail_if_matching(
            42,
            LibraryImage {
                cache_key: "thumb-42".to_string(),
                width: 128,
                height: 128,
            }
        ));
        assert_eq!(
            view.media_item_artwork_image_view
                .image
                .as_ref()
                .map(|img| img.cache_key.as_str()),
            Some("thumb-42")
        );

        view.play_action(&mut host).unwrap();
        view.enqueue_action(&mut host).unwrap();
        view.open_path_action(&mut host).unwrap();
        view.primary_detail_action(&mut host).unwrap();
        view.secondary_detail_action(&mut host).unwrap();
        assert_eq!(host.played, vec![42]);
        assert_eq!(host.queued, vec![42]);
        assert_eq!(host.revealed, vec![42]);
        assert_eq!(host.presented.len(), 1);
        assert_eq!(host.presented[0].library_id, 7);

        let scaled_rating = view.rating_action(3.5, 5.0, &mut host).unwrap();
        assert_eq!(scaled_rating, 70);
        assert_eq!(host.stored_rating, 70);
        assert!((view.media_item_rating_indicator.committed_value - 3.5).abs() < f64::EPSILON);

        view.favorite_action(&mut host).unwrap();
        assert_eq!(view.media_item_favorite_button.state, ControlStateValue::On);
    }

    #[test]
    fn year_falls_back_to_file_mtime_and_invalid_rating_errors() {
        let mut item = sample_item();
        item.year = 0;
        item.primary_detail_string = item.duration_string.clone();
        item.input_item.disc_number = "0".to_string();

        let mut view = LibraryCollectionViewMediaItemSupplementaryDetailView::new();
        view.represented_item = Some(LibraryRepresentedItem {
            item,
            parent_type: LibraryParentType::Video,
        });

        // Falls back to first file's mtime (1_672_531_200 -> 2023), suppresses duplicate duration and disc "0".
        assert_eq!(
            view.formatted_year_and_duration_and_type_string(),
            "2023 \u{00b7} Audio \u{00b7} FLAC"
        );

        let mut host = MockHost::default();
        let err = view.rating_action(2.0, 0.0, &mut host).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
