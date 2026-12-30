//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/VLCLibraryCollectionViewMediaItemSupplementaryDetailView.h`.
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <claudio.cambra@gmail.com>
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`)
//!   (compatible with MediaStrike's `LGPL-2.1-or-later` / `GPL-2.0-or-later` upstream provenance).
//!
//! Declares [`VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER`],
//! [`VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND`], the inherited
//! [`VlcLibraryCollectionViewSupplementaryDetailView`] base state, and
//! [`VlcLibraryCollectionViewMediaItemSupplementaryDetailView`] with all 26 outlet properties
//! and `playAction:` / `enqueueAction:` action handlers.

use std::fmt;
use std::ops::{Deref, DerefMut};
use std::sync::Arc;

use crate::prelude::*;

/// Collection view supplementary detail view reuse identifier mirroring
/// `extern NSString *const VLCLibraryCollectionViewMediaItemSupplementaryDetailViewIdentifier`.
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewIdentifier";

/// Collection view supplementary element kind mirroring
/// `extern NSCollectionViewSupplementaryElementKind const VLCLibraryCollectionViewMediaItemSupplementaryDetailViewKind`.
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewIdentifier";

/// Scroll direction mirroring `NSCollectionViewScrollDirection`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcCollectionViewScrollDirection {
    /// Vertical scrolling (`NSCollectionViewScrollDirectionVertical`).
    #[default]
    Vertical,
    /// Horizontal scrolling (`NSCollectionViewScrollDirectionHorizontal`).
    Horizontal,
}

/// Parent group category mirroring `VLCMediaLibraryParentGroupType` used by
/// `VLCLibraryRepresentedItem`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcLibraryParentGroupType {
    /// No parent group / unknown context.
    #[default]
    Unknown,
    /// Video library section.
    VideoLibrary,
    /// Audio library section.
    AudioLibrary,
    /// Album grouping.
    Album,
    /// Artist grouping.
    Artist,
    /// Genre grouping.
    Genre,
    /// Playlist grouping.
    Playlist,
    /// Show / series grouping.
    Show,
}

/// Action dispatched by `playAction:` / `enqueueAction:`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcSupplementaryDetailAction {
    /// Play the represented media item (`[self.representedItem play]`).
    Play {
        library_id: i64,
        title: String,
        sender: Option<String>,
    },
    /// Enqueue the represented media item (`[self.representedItem queue]`).
    Enqueue {
        library_id: i64,
        title: String,
        sender: Option<String>,
    },
}

/// Pure-Rust representation of `VLCMediaLibraryMediaItem` metadata presented by
/// [`VlcLibraryCollectionViewMediaItemSupplementaryDetailView`].
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryMediaItem {
    /// Persistent media library database identifier (`libraryID`).
    pub library_id: i64,
    /// Primary display title (`displayString`).
    pub display_string: String,
    /// Primary detail label (`primaryDetailString`).
    pub primary_detail_string: String,
    /// Secondary detail label (`secondaryDetailString`).
    pub secondary_detail_string: String,
    /// Whether `primaryDetailButton` navigates to a parent item.
    pub primary_actionable_detail: bool,
    /// Whether `secondaryDetailButton` navigates to a parent item.
    pub secondary_actionable_detail: bool,
    /// Formatted duration text (`durationString`).
    pub duration_string: String,
    /// Duration in VLC ticks (`VlcTick`).
    pub duration: VlcTick,
    /// Release year (`year`), or `0` if unset.
    pub year: u32,
    /// Human-readable media type (`readableMediaType`, e.g. `"Audio"` / `"Video"`).
    pub readable_media_type: String,
    /// Human-readable media subtype (`readableMediaSubType`).
    pub readable_media_subtype: String,
    /// Input file display name (`inputItem.name`).
    pub file_name: String,
    /// Decoded MRL / path (`inputItem.decodedMRL`).
    pub decoded_mrl: String,
    /// Disc number string (`inputItem.discNumber`).
    pub disc_number: String,
    /// Favorite state (`favorited`).
    pub favorited: bool,
    /// Rating on a `0..=100` scale (`rating`).
    pub rating: u8,
    /// Assigned media library labels (`labels`).
    pub labels: Vec<String>,
    /// Last played UNIX timestamp in seconds (`lastPlayedDate`), or `0` if never played.
    pub last_played_date: i64,
    /// Optional movie or episode summary (`movie.summary` / `showEpisode.summary`).
    pub summary: String,
    /// Copyright string (`inputItem.copyright`).
    pub copyright: String,
    /// Content description (`inputItem.contentDescription`).
    pub content_description: String,
    /// Director credit (`inputItem.director`).
    pub director: String,
    /// Actors credit (`inputItem.actors`).
    pub actors: String,
    /// Optional artwork identifier or path.
    pub artwork_name: Option<String>,
    /// Underlying VLC metadata map.
    pub meta: VlcMeta,
}

impl Default for VlcLibraryMediaItem {
    fn default() -> Self {
        Self {
            library_id: 0,
            display_string: String::new(),
            primary_detail_string: String::new(),
            secondary_detail_string: String::new(),
            primary_actionable_detail: false,
            secondary_actionable_detail: false,
            duration_string: String::new(),
            duration: VLC_TICK_INVALID,
            year: 0,
            readable_media_type: String::new(),
            readable_media_subtype: String::new(),
            file_name: String::new(),
            decoded_mrl: String::new(),
            disc_number: String::new(),
            favorited: false,
            rating: 0,
            labels: Vec::new(),
            last_played_date: 0,
            summary: String::new(),
            copyright: String::new(),
            content_description: String::new(),
            director: String::new(),
            actors: String::new(),
            artwork_name: None,
            meta: VlcMeta::new(),
        }
    }
}

impl VlcLibraryMediaItem {
    /// Creates a new [`VlcLibraryMediaItem`] with the given ID and title.
    pub fn new(library_id: i64, display_string: impl Into<String>) -> Self {
        Self {
            library_id,
            display_string: display_string.into(),
            ..Self::default()
        }
    }
}

/// Pure-Rust representation of `@class VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryRepresentedItem {
    /// Underlying media library item (`item`).
    pub item: Arc<VlcLibraryMediaItem>,
    /// Parent group classification (`parentType`).
    pub parent_type: VlcLibraryParentGroupType,
}

impl VlcLibraryRepresentedItem {
    /// Initializes a represented item with a media item and parent group type.
    pub fn new(item: Arc<VlcLibraryMediaItem>, parent_type: VlcLibraryParentGroupType) -> Self {
        Self { item, parent_type }
    }
}

/// Pure-Rust outlet model mirroring AppKit `NSTextField`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcTextFieldOutlet {
    /// Text string displayed in the field (`stringValue`).
    pub string_value: String,
    /// Font role identifier (`font`).
    pub font_name: String,
    /// Whether the text field is hidden (`hidden`).
    pub hidden: bool,
}

impl VlcTextFieldOutlet {
    /// Sets `string_value` and returns `self`.
    pub fn with_value(mut self, value: impl Into<String>) -> Self {
        self.string_value = value.into();
        self
    }

    /// Resets the text value and marks the field visible.
    pub fn clear(&mut self) {
        self.string_value.clear();
        self.hidden = false;
    }
}

/// Pure-Rust outlet model mirroring AppKit `NSButton`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcButtonOutlet {
    /// Button title (`title`).
    pub title: String,
    /// Whether the button is enabled (`enabled`).
    pub enabled: bool,
    /// Control toggle state (`state`: `true` = `NSControlStateValueOn`).
    pub state_on: bool,
    /// Optional content tint color identifier (`contentTintColor`).
    pub content_tint_color: Option<String>,
    /// Optional bezel color identifier (`bezelColor`).
    pub bezel_color: Option<String>,
    /// Font role identifier (`font`).
    pub font_name: String,
    /// Selector name bound to the button (`action`).
    pub action_name: Option<String>,
    /// Whether the button is hidden (`hidden`).
    pub hidden: bool,
}

impl Default for VlcButtonOutlet {
    fn default() -> Self {
        Self {
            title: String::new(),
            enabled: true,
            state_on: false,
            content_tint_color: None,
            bezel_color: None,
            font_name: String::new(),
            action_name: None,
            hidden: false,
        }
    }
}

impl VlcButtonOutlet {
    /// Resets transient button state.
    pub fn clear(&mut self) {
        self.title.clear();
        self.enabled = true;
        self.state_on = false;
        self.action_name = None;
        self.hidden = false;
    }
}

/// Pure-Rust outlet model mirroring AppKit `NSLevelIndicator` / `VLCLibraryRatingIndicator`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLevelIndicatorOutlet {
    /// Current indicator value (`doubleValue`).
    pub double_value: f64,
    /// Maximum indicator value (`maxValue`, typically `5.0`).
    pub max_value: f64,
    /// Whether the indicator is hidden (`hidden`).
    pub hidden: bool,
}

impl Default for VlcLevelIndicatorOutlet {
    fn default() -> Self {
        Self {
            double_value: 0.0,
            max_value: 5.0,
            hidden: false,
        }
    }
}

impl VlcLevelIndicatorOutlet {
    /// Updates `double_value` from a `0..=100` media library rating.
    pub fn set_rating_percent(&mut self, rating: u8) {
        if self.max_value <= 0.0 || !self.max_value.is_finite() {
            self.double_value = 0.0;
            return;
        }
        let clamped_rating = (rating as f64).clamp(0.0, 100.0);
        let proportion_of_max_rating = 100.0 / self.max_value;
        self.double_value = clamped_rating / proportion_of_max_rating;
    }

    /// Converts the current `double_value` back to a `0..=100` rating percentage.
    pub fn rating_percent(&self) -> u8 {
        if self.max_value <= 0.0 || !self.max_value.is_finite() || !self.double_value.is_finite() {
            return 0;
        }
        let proportion = 100.0 / self.max_value;
        (self.double_value * proportion).round().clamp(0.0, 100.0) as u8
    }
}

/// Pure-Rust outlet model mirroring `VLCImageView`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcImageViewOutlet {
    /// Loaded artwork image name or path (`image`).
    pub image_name: Option<String>,
    /// Whether the image view is hidden (`hidden`).
    pub hidden: bool,
}

/// Pure-Rust outlet model mirroring AppKit `NSBox`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcBoxOutlet {
    /// Whether the separator/box is hidden (`hidden`).
    pub hidden: bool,
}

/// Pure-Rust outlet model mirroring AppKit `NSStackView`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcStackViewOutlet {
    /// Whether the stack view is hidden (`hidden`).
    pub hidden: bool,
}

/// Pure-Rust outlet model mirroring AppKit `NSLayoutConstraint`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcLayoutConstraintOutlet {
    /// Constant constraint offset (`constant`).
    pub constant: f64,
    /// Whether the constraint is active (`active`).
    pub active: bool,
}

/// Pure-Rust outlet model mirroring `VLCSubScrollView`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcSubScrollViewOutlet {
    /// Whether vertical scrolling is active.
    pub has_vertical_scroller: bool,
    /// Whether horizontal scrolling is active.
    pub has_horizontal_scroller: bool,
}

/// Base struct mirroring `@interface VLCLibraryCollectionViewSupplementaryDetailView :
/// NSView <NSCollectionViewElement>` from `VLCLibraryCollectionViewSupplementaryDetailView.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryCollectionViewSupplementaryDetailView {
    /// Represented library item (`@property (readwrite, retain, nonatomic) VLCLibraryRepresentedItem *representedItem`).
    pub represented_item: Option<Arc<VlcLibraryRepresentedItem>>,
    /// Selected collection view item identifier (`@property (readwrite) NSCollectionViewItem *selectedItem`).
    pub selected_item_id: Option<String>,
    /// Collection layout scroll direction (`@property (readwrite, assign, nonatomic) NSCollectionViewScrollDirection layoutScrollDirection`).
    pub layout_scroll_direction: VlcCollectionViewScrollDirection,
    /// Top layout constraint (`contentViewTopConstraint`).
    pub content_view_top_constraint: VlcLayoutConstraintOutlet,
    /// Bottom layout constraint (`contentViewBottomConstraint`).
    pub content_view_bottom_constraint: VlcLayoutConstraintOutlet,
    /// Left layout constraint (`contentViewLeftConstraint`).
    pub content_view_left_constraint: VlcLayoutConstraintOutlet,
    /// Right layout constraint (`contentViewRightConstraint`).
    pub content_view_right_constraint: VlcLayoutConstraintOutlet,
    /// Internal scroll view (`internalScrollView`).
    pub internal_scroll_view: VlcSubScrollViewOutlet,
    /// Configured action selector for the play button via `configurePlayButton:enqueueButton:`.
    pub configured_play_action: Option<String>,
    /// Configured action selector for the enqueue button via `configurePlayButton:enqueueButton:`.
    pub configured_enqueue_action: Option<String>,
}

impl Default for VlcLibraryCollectionViewSupplementaryDetailView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryCollectionViewSupplementaryDetailView {
    /// Creates a new base supplementary detail view with default constraints and vertical scroll direction.
    pub fn new() -> Self {
        Self {
            represented_item: None,
            selected_item_id: None,
            layout_scroll_direction: VlcCollectionViewScrollDirection::Vertical,
            content_view_top_constraint: VlcLayoutConstraintOutlet {
                constant: 0.0,
                active: true,
            },
            content_view_bottom_constraint: VlcLayoutConstraintOutlet {
                constant: 0.0,
                active: true,
            },
            content_view_left_constraint: VlcLayoutConstraintOutlet {
                constant: 0.0,
                active: true,
            },
            content_view_right_constraint: VlcLayoutConstraintOutlet {
                constant: 0.0,
                active: true,
            },
            internal_scroll_view: VlcSubScrollViewOutlet::default(),
            configured_play_action: None,
            configured_enqueue_action: None,
        }
    }

    /// Configures play and enqueue buttons
    /// (`- (void)configurePlayButton:(NSButton *)playButton enqueueButton:(NSButton *)enqueueButton`).
    pub fn configure_play_button(
        &mut self,
        play_button: &mut VlcButtonOutlet,
        enqueue_button: Option<&mut VlcButtonOutlet>,
    ) {
        play_button.action_name = Some("playAction:".to_owned());
        self.configured_play_action = play_button.action_name.clone();
        if let Some(enqueue) = enqueue_button {
            enqueue.action_name = Some("enqueueAction:".to_owned());
            self.configured_enqueue_action = enqueue.action_name.clone();
        }
    }
}

/// Safe pure-Rust port of
/// `@interface VLCLibraryCollectionViewMediaItemSupplementaryDetailView : VLCLibraryCollectionViewSupplementaryDetailView`
/// from `modules/gui/macosx/library/VLCLibraryCollectionViewMediaItemSupplementaryDetailView.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryCollectionViewMediaItemSupplementaryDetailView {
    /// Inherited `VLCLibraryCollectionViewSupplementaryDetailView` state.
    pub base: VlcLibraryCollectionViewSupplementaryDetailView,
    /// `@property (readwrite, weak) IBOutlet NSTextField *mediaItemTitleTextField;`
    pub media_item_title_text_field: VlcTextFieldOutlet,
    /// `@property (readwrite, weak) IBOutlet NSButton *mediaItemPrimaryDetailButton;`
    pub media_item_primary_detail_button: VlcButtonOutlet,
    /// `@property (readwrite, weak) IBOutlet NSButton *mediaItemSecondaryDetailButton;`
    pub media_item_secondary_detail_button: VlcButtonOutlet,
    /// `@property (readwrite, weak) IBOutlet NSButton *mediaItemFavoriteButton;`
    pub media_item_favorite_button: VlcButtonOutlet,
    /// `@property (readwrite, weak) IBOutlet NSTextField *mediaItemYearAndDurationAndTypeTextField;`
    pub media_item_year_and_duration_and_type_text_field: VlcTextFieldOutlet,
    /// `@property (readwrite, weak) IBOutlet NSLevelIndicator *mediaItemRatingIndicator;`
    pub media_item_rating_indicator: VlcLevelIndicatorOutlet,
    /// `@property (readwrite, weak) IBOutlet NSTextField *mediaItemFileNameTextField;`
    pub media_item_file_name_text_field: VlcTextFieldOutlet,
    /// `@property (readwrite, weak) IBOutlet NSTextField *mediaItemPathTextField;`
    pub media_item_path_text_field: VlcTextFieldOutlet,
    /// `@property (readwrite, weak) IBOutlet NSButton *mediaItemPathTitleButton;`
    pub media_item_path_title_button: VlcButtonOutlet,
    /// `@property (readwrite, weak) IBOutlet NSTextField *mediaItemLabelsTitleTextField;`
    pub media_item_labels_title_text_field: VlcTextFieldOutlet,
    /// `@property (readwrite, weak) IBOutlet NSTextField *mediaItemLabelsTextField;`
    pub media_item_labels_text_field: VlcTextFieldOutlet,
    /// `@property (readwrite, weak) IBOutlet NSTextField *mediaItemLastPlayedTextField;`
    pub media_item_last_played_text_field: VlcTextFieldOutlet,
    /// `@property (readwrite, weak) IBOutlet NSTextField *mediaItemLastPlayedTitleTextField;`
    pub media_item_last_played_title_text_field: VlcTextFieldOutlet,
    /// `@property (readwrite, weak) IBOutlet NSTextField *mediaItemCopyrightTextField;`
    pub media_item_copyright_text_field: VlcTextFieldOutlet,
    /// `@property (readwrite, weak) IBOutlet NSTextField *mediaItemCopyrightTitleTextField;`
    pub media_item_copyright_title_text_field: VlcTextFieldOutlet,
    /// `@property (readwrite, weak) IBOutlet NSTextField *mediaItemContentDescriptionTextField;`
    pub media_item_content_description_text_field: VlcTextFieldOutlet,
    /// `@property (readwrite, weak) IBOutlet NSTextField *mediaItemContentDescriptionTitleTextField;`
    pub media_item_content_description_title_text_field: VlcTextFieldOutlet,
    /// `@property (readwrite, weak) IBOutlet VLCImageView *mediaItemArtworkImageView;`
    pub media_item_artwork_image_view: VlcImageViewOutlet,
    /// `@property (readwrite, weak) IBOutlet NSButton *playMediaItemButton;`
    pub play_media_item_button: VlcButtonOutlet,
    /// `@property (readwrite, weak) IBOutlet NSBox *mediaItemSummarySeparator;`
    pub media_item_summary_separator: VlcBoxOutlet,
    /// `@property (readwrite, weak) IBOutlet NSStackView *mediaItemSummaryStackView;`
    pub media_item_summary_stack_view: VlcStackViewOutlet,
    /// `@property (readwrite, weak) IBOutlet NSTextField *mediaItemSummaryTextField;`
    pub media_item_summary_text_field: VlcTextFieldOutlet,
    /// `@property (readwrite, weak) IBOutlet NSTextField *mediaItemDirectorTextField;`
    pub media_item_director_text_field: VlcTextFieldOutlet,
    /// `@property (readwrite, weak) IBOutlet NSTextField *mediaItemDirectorTitleTextField;`
    pub media_item_director_title_text_field: VlcTextFieldOutlet,
    /// `@property (readwrite, weak) IBOutlet NSTextField *mediaItemActorsTextField;`
    pub media_item_actors_text_field: VlcTextFieldOutlet,
    /// `@property (readwrite, weak) IBOutlet NSTextField *mediaItemActorsTitleTextField;`
    pub media_item_actors_title_text_field: VlcTextFieldOutlet,
}

impl Default for VlcLibraryCollectionViewMediaItemSupplementaryDetailView {
    fn default() -> Self {
        Self::new()
    }
}

impl Deref for VlcLibraryCollectionViewMediaItemSupplementaryDetailView {
    type Target = VlcLibraryCollectionViewSupplementaryDetailView;

    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

impl DerefMut for VlcLibraryCollectionViewMediaItemSupplementaryDetailView {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}

impl VlcLibraryCollectionViewMediaItemSupplementaryDetailView {
    /// Creates a new [`VlcLibraryCollectionViewMediaItemSupplementaryDetailView`]
    /// with default macOS nib outlet state (`awakeFromNib` defaults applied).
    pub fn new() -> Self {
        let mut view = Self {
            base: VlcLibraryCollectionViewSupplementaryDetailView::new(),
            media_item_title_text_field: VlcTextFieldOutlet {
                font_name: "VLCLibrarySubsectionHeaderFont".to_owned(),
                ..VlcTextFieldOutlet::default()
            },
            media_item_primary_detail_button: VlcButtonOutlet {
                font_name: "VLCLibrarySubsectionSubheaderFont".to_owned(),
                content_tint_color: Some("VLCAccentColor".to_owned()),
                ..VlcButtonOutlet::default()
            },
            media_item_secondary_detail_button: VlcButtonOutlet {
                font_name: "VLCLibrarySubsectionSubheaderFont".to_owned(),
                content_tint_color: Some("secondaryLabelColor".to_owned()),
                ..VlcButtonOutlet::default()
            },
            media_item_favorite_button: VlcButtonOutlet::default(),
            media_item_year_and_duration_and_type_text_field: VlcTextFieldOutlet::default(),
            media_item_rating_indicator: VlcLevelIndicatorOutlet::default(),
            media_item_file_name_text_field: VlcTextFieldOutlet::default(),
            media_item_path_text_field: VlcTextFieldOutlet::default(),
            media_item_path_title_button: VlcButtonOutlet::default(),
            media_item_labels_title_text_field: VlcTextFieldOutlet::default(),
            media_item_labels_text_field: VlcTextFieldOutlet::default(),
            media_item_last_played_text_field: VlcTextFieldOutlet::default(),
            media_item_last_played_title_text_field: VlcTextFieldOutlet::default(),
            media_item_copyright_text_field: VlcTextFieldOutlet::default(),
            media_item_copyright_title_text_field: VlcTextFieldOutlet::default(),
            media_item_content_description_text_field: VlcTextFieldOutlet::default(),
            media_item_content_description_title_text_field: VlcTextFieldOutlet::default(),
            media_item_artwork_image_view: VlcImageViewOutlet::default(),
            play_media_item_button: VlcButtonOutlet {
                bezel_color: Some("VLCAccentColor".to_owned()),
                ..VlcButtonOutlet::default()
            },
            media_item_summary_separator: VlcBoxOutlet::default(),
            media_item_summary_stack_view: VlcStackViewOutlet::default(),
            media_item_summary_text_field: VlcTextFieldOutlet::default(),
            media_item_director_text_field: VlcTextFieldOutlet::default(),
            media_item_director_title_text_field: VlcTextFieldOutlet::default(),
            media_item_actors_text_field: VlcTextFieldOutlet::default(),
            media_item_actors_title_text_field: VlcTextFieldOutlet::default(),
        };
        view.base
            .configure_play_button(&mut view.play_media_item_button, None);
        view
    }

    /// Returns the supplementary view reuse identifier
    /// (`VLCLibraryCollectionViewMediaItemSupplementaryDetailViewIdentifier`).
    pub const fn identifier(&self) -> &'static str {
        VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER
    }

    /// Returns the supplementary element kind
    /// (`VLCLibraryCollectionViewMediaItemSupplementaryDetailViewKind`).
    pub const fn supplementary_element_kind(&self) -> &'static str {
        VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND
    }

    /// Assigns `representedItem` and refreshes outlet representation.
    pub fn set_represented_item(&mut self, represented_item: Option<Arc<VlcLibraryRepresentedItem>>) {
        self.base.represented_item = represented_item;
        let _ = self.update_representation();
    }

    /// Formats the combined year, duration, media type, subtype, and disc number metadata line
    /// joined by `" · "`.
    pub fn formatted_year_and_duration_and_type_string(&self) -> String {
        let Some(represented) = &self.base.represented_item else {
            return String::new();
        };
        let item = &represented.item;
        let mut parts: Vec<String> = Vec::new();

        if item.year > 0 {
            parts.push(item.year.to_string());
        }

        let duration = if !item.duration_string.is_empty() {
            item.duration_string.clone()
        } else if item.duration > VLC_TICK_INVALID {
            format!("{}s", sec_from_vlc_tick(item.duration))
        } else {
            String::new()
        };
        if !duration.is_empty() && duration != item.primary_detail_string {
            parts.push(duration);
        }

        if !item.readable_media_type.is_empty() {
            parts.push(item.readable_media_type.clone());
        }
        if !item.readable_media_subtype.is_empty() {
            parts.push(item.readable_media_subtype.clone());
        }
        if !item.disc_number.is_empty() && item.disc_number != "0" {
            parts.push(format!("Disc {}", item.disc_number));
        }

        parts.join(" · ")
    }

    /// Synchronizes all 26 outlet properties from `self.base.represented_item`.
    /// Returns `Err(VlcError::NoObj)` when no represented item is assigned.
    pub fn update_representation(&mut self) -> VlcResult<()> {
        let Some(represented) = self.base.represented_item.clone() else {
            self.clear_outlets();
            return Err(VlcError::NoObj);
        };
        let item = &represented.item;

        self.media_item_title_text_field.string_value = item.display_string.clone();
        self.media_item_primary_detail_button.title = item.primary_detail_string.clone();
        self.media_item_secondary_detail_button.title = item.secondary_detail_string.clone();
        self.media_item_year_and_duration_and_type_text_field.string_value =
            self.formatted_year_and_duration_and_type_string();
        self.media_item_file_name_text_field.string_value = item.file_name.clone();
        self.media_item_path_text_field.string_value = item.decoded_mrl.clone();

        self.media_item_primary_detail_button.enabled = item.primary_actionable_detail;
        self.media_item_secondary_detail_button.enabled = item.secondary_actionable_detail;
        self.media_item_primary_detail_button.content_tint_color = Some(
            if item.primary_actionable_detail {
                "VLCAccentColor"
            } else {
                "labelColor"
            }
            .to_owned(),
        );
        self.media_item_secondary_detail_button.content_tint_color = Some(
            if item.secondary_actionable_detail {
                "VLCAccentColor"
            } else {
                "labelColor"
            }
            .to_owned(),
        );
        self.media_item_primary_detail_button.action_name = Some("primaryDetailAction:".to_owned());
        self.media_item_secondary_detail_button.action_name =
            Some("secondaryDetailAction:".to_owned());

        self.media_item_favorite_button.state_on = item.favorited;
        self.media_item_favorite_button.action_name = Some("favoriteAction:".to_owned());

        self.media_item_rating_indicator
            .set_rating_percent(item.rating);

        let labels_hidden = item.labels.is_empty();
        self.media_item_labels_text_field.hidden = labels_hidden;
        self.media_item_labels_title_text_field.hidden = labels_hidden;
        self.media_item_labels_text_field.string_value = if labels_hidden {
            String::new()
        } else {
            item.labels.join(", ")
        };

        let last_played_hidden = item.last_played_date <= 0;
        self.media_item_last_played_text_field.hidden = last_played_hidden;
        self.media_item_last_played_title_text_field.hidden = last_played_hidden;
        self.media_item_last_played_text_field.string_value = if last_played_hidden {
            String::new()
        } else {
            item.last_played_date.to_string()
        };

        let summary_hidden = item.summary.is_empty();
        self.media_item_summary_stack_view.hidden = summary_hidden;
        self.media_item_summary_separator.hidden = summary_hidden;
        self.media_item_summary_text_field.string_value = item.summary.clone();

        let copyright_hidden = item.copyright.is_empty();
        self.media_item_copyright_text_field.hidden = copyright_hidden;
        self.media_item_copyright_title_text_field.hidden = copyright_hidden;
        self.media_item_copyright_text_field.string_value = item.copyright.clone();

        let description_hidden = item.content_description.is_empty();
        self.media_item_content_description_text_field.hidden = description_hidden;
        self.media_item_content_description_title_text_field.hidden = description_hidden;
        self.media_item_content_description_text_field.string_value =
            item.content_description.clone();

        let director_hidden = item.director.is_empty();
        self.media_item_director_text_field.hidden = director_hidden;
        self.media_item_director_title_text_field.hidden = director_hidden;
        self.media_item_director_text_field.string_value = item.director.clone();

        let actors_hidden = item.actors.is_empty();
        self.media_item_actors_text_field.hidden = actors_hidden;
        self.media_item_actors_title_text_field.hidden = actors_hidden;
        self.media_item_actors_text_field.string_value = item.actors.clone();

        self.media_item_artwork_image_view.image_name = item.artwork_name.clone();

        Ok(())
    }

    /// Mirrors `- (IBAction)playAction:(id)sender;`.
    pub fn play_action(&self, sender: Option<&str>) -> VlcResult<VlcSupplementaryDetailAction> {
        let represented = self
            .base
            .represented_item
            .as_ref()
            .ok_or(VlcError::NoObj)?;
        Ok(VlcSupplementaryDetailAction::Play {
            library_id: represented.item.library_id,
            title: represented.item.display_string.clone(),
            sender: sender.map(str::to_owned),
        })
    }

    /// Mirrors `- (IBAction)enqueueAction:(id)sender;`.
    pub fn enqueue_action(&self, sender: Option<&str>) -> VlcResult<VlcSupplementaryDetailAction> {
        let represented = self
            .base
            .represented_item
            .as_ref()
            .ok_or(VlcError::NoObj)?;
        Ok(VlcSupplementaryDetailAction::Enqueue {
            library_id: represented.item.library_id,
            title: represented.item.display_string.clone(),
            sender: sender.map(str::to_owned),
        })
    }

    /// Resets transient outlet values when no represented item is bound.
    pub fn clear_outlets(&mut self) {
        self.media_item_title_text_field.clear();
        self.media_item_primary_detail_button.clear();
        self.media_item_secondary_detail_button.clear();
        self.media_item_favorite_button.clear();
        self.media_item_year_and_duration_and_type_text_field
            .clear();
        self.media_item_rating_indicator.double_value = 0.0;
        self.media_item_file_name_text_field.clear();
        self.media_item_path_text_field.clear();
        self.media_item_path_title_button.clear();
        self.media_item_labels_title_text_field.hidden = true;
        self.media_item_labels_text_field.clear();
        self.media_item_labels_text_field.hidden = true;
        self.media_item_last_played_title_text_field.hidden = true;
        self.media_item_last_played_text_field.clear();
        self.media_item_last_played_text_field.hidden = true;
        self.media_item_copyright_title_text_field.hidden = true;
        self.media_item_copyright_text_field.clear();
        self.media_item_copyright_text_field.hidden = true;
        self.media_item_content_description_title_text_field.hidden = true;
        self.media_item_content_description_text_field.clear();
        self.media_item_content_description_text_field.hidden = true;
        self.media_item_artwork_image_view.image_name = None;
        self.media_item_summary_separator.hidden = true;
        self.media_item_summary_stack_view.hidden = true;
        self.media_item_summary_text_field.clear();
        self.media_item_director_title_text_field.hidden = true;
        self.media_item_director_text_field.clear();
        self.media_item_director_text_field.hidden = true;
        self.media_item_actors_title_text_field.hidden = true;
        self.media_item_actors_text_field.clear();
        self.media_item_actors_text_field.hidden = true;
    }
}

impl fmt::Display for VlcLibraryCollectionViewMediaItemSupplementaryDetailView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let title = self
            .base
            .represented_item
            .as_ref()
            .map(|r| r.item.display_string.as_str())
            .unwrap_or("<none>");
        write!(
            f,
            "VlcLibraryCollectionViewMediaItemSupplementaryDetailView(id={}, kind={}, item={:?})",
            self.identifier(),
            self.supplementary_element_kind(),
            title
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_defaults_match_header_contract() {
        assert_eq!(
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER,
            "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewIdentifier"
        );
        assert_eq!(
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND,
            "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewIdentifier"
        );

        let view = VlcLibraryCollectionViewMediaItemSupplementaryDetailView::new();
        assert_eq!(
            view.identifier(),
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER
        );
        assert_eq!(
            view.supplementary_element_kind(),
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND
        );
        assert_eq!(
            view.layout_scroll_direction,
            VlcCollectionViewScrollDirection::Vertical
        );
        assert_eq!(
            view.configured_play_action.as_deref(),
            Some("playAction:")
        );
        assert!(matches!(view.play_action(None), Err(VlcError::NoObj)));
        assert!(matches!(view.enqueue_action(None), Err(VlcError::NoObj)));
    }

    #[test]
    fn update_representation_populates_all_outlets_and_hides_empty_optional_fields() {
        let mut media = VlcLibraryMediaItem::new(101, "Interstellar");
        media.primary_detail_string = "Hans Zimmer".to_owned();
        media.secondary_detail_string = "Soundtrack".to_owned();
        media.primary_actionable_detail = true;
        media.secondary_actionable_detail = false;
        media.year = 2014;
        media.duration = vlc_tick_from_sec(169 * 60);
        media.readable_media_type = "Video".to_owned();
        media.readable_media_subtype = "Movie".to_owned();
        media.disc_number = "2".to_owned();
        media.file_name = "interstellar.mkv".to_owned();
        media.decoded_mrl = "/Movies/interstellar.mkv".to_owned();
        media.favorited = true;
        media.rating = 80;
        media.labels = vec!["Sci-Fi".to_owned(), "4K".to_owned()];
        media.director = "Christopher Nolan".to_owned();
        media.artwork_name = Some("thumb_101".to_owned());

        let represented = Arc::new(VlcLibraryRepresentedItem::new(
            Arc::new(media),
            VlcLibraryParentGroupType::VideoLibrary,
        ));

        let mut view = VlcLibraryCollectionViewMediaItemSupplementaryDetailView::new();
        view.set_represented_item(Some(represented));

        assert_eq!(view.media_item_title_text_field.string_value, "Interstellar");
        assert_eq!(view.media_item_primary_detail_button.title, "Hans Zimmer");
        assert!(view.media_item_primary_detail_button.enabled);
        assert!(!view.media_item_secondary_detail_button.enabled);
        assert!(view.media_item_favorite_button.state_on);
        assert_eq!(view.media_item_rating_indicator.double_value, 4.0);
        assert_eq!(view.media_item_rating_indicator.rating_percent(), 80);
        assert_eq!(
            view.media_item_year_and_duration_and_type_text_field
                .string_value,
            "2014 · 10140s · Video · Movie · Disc 2"
        );
        assert_eq!(view.media_item_file_name_text_field.string_value, "interstellar.mkv");
        assert_eq!(
            view.media_item_path_text_field.string_value,
            "/Movies/interstellar.mkv"
        );
        assert!(!view.media_item_labels_text_field.hidden);
        assert!(!view.media_item_labels_title_text_field.hidden);
        assert_eq!(view.media_item_labels_text_field.string_value, "Sci-Fi, 4K");
        assert!(!view.media_item_director_text_field.hidden);
        assert_eq!(
            view.media_item_director_text_field.string_value,
            "Christopher Nolan"
        );
        assert!(view.media_item_last_played_text_field.hidden);
        assert!(view.media_item_summary_stack_view.hidden);
        assert!(view.media_item_summary_separator.hidden);
        assert!(view.media_item_copyright_text_field.hidden);
        assert!(view.media_item_content_description_text_field.hidden);
        assert!(view.media_item_actors_text_field.hidden);
        assert_eq!(
            view.media_item_artwork_image_view.image_name.as_deref(),
            Some("thumb_101")
        );
    }

    #[test]
    fn play_and_enqueue_actions_return_bound_media_item_metadata() {
        let media = Arc::new(VlcLibraryMediaItem::new(77, "Demo Track"));
        let represented = Arc::new(VlcLibraryRepresentedItem::new(
            media,
            VlcLibraryParentGroupType::AudioLibrary,
        ));

        let mut view = VlcLibraryCollectionViewMediaItemSupplementaryDetailView::new();
        view.set_represented_item(Some(represented));

        assert_eq!(
            view.play_action(Some("playMediaItemButton")).unwrap(),
            VlcSupplementaryDetailAction::Play {
                library_id: 77,
                title: "Demo Track".to_owned(),
                sender: Some("playMediaItemButton".to_owned()),
            }
        );
        assert_eq!(
            view.enqueue_action(Some("enqueueButton")).unwrap(),
            VlcSupplementaryDetailAction::Enqueue {
                library_id: 77,
                title: "Demo Track".to_owned(),
                sender: Some("enqueueButton".to_owned()),
            }
        );

        view.set_represented_item(None);
        assert!(view.media_item_title_text_field.string_value.is_empty());
        assert!(view.media_item_labels_text_field.hidden);
        assert!(matches!(view.play_action(None), Err(VlcError::NoObj)));
    }

    #[test]
    fn base_configure_play_and_enqueue_buttons_sets_selectors() {
        let mut view = VlcLibraryCollectionViewMediaItemSupplementaryDetailView::new();
        let mut play_btn = VlcButtonOutlet::default();
        let mut enqueue_btn = VlcButtonOutlet::default();

        view.layout_scroll_direction = VlcCollectionViewScrollDirection::Horizontal;
        view.configure_play_button(&mut play_btn, Some(&mut enqueue_btn));

        assert_eq!(play_btn.action_name.as_deref(), Some("playAction:"));
        assert_eq!(enqueue_btn.action_name.as_deref(), Some("enqueueAction:"));
        assert_eq!(
            view.configured_enqueue_action.as_deref(),
            Some("enqueueAction:")
        );
    }
}
