//! Pure-Rust port of `modules/gui/macosx/library/VLCLibraryCollectionViewItem.m`
//! from `videolan/vlc` (macOS Cocoa library collection view item controller).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCLibraryCollectionViewItem.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne, Claudio Cambra
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later provenance)

#[allow(unused_imports)]
use crate::prelude::*;

/// Collection view reuse identifier matching `VLCLibraryCollectionViewItemIdentifier`.
pub const VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER: &str = "VLCLibraryCollectionViewItemIdentifier";

/// Notification name for thumbnail generation matching `VLCLibraryModelMediaItemThumbnailGenerated`.
pub const VLC_LIBRARY_MODEL_MEDIA_ITEM_THUMBNAIL_GENERATED: &str =
    "VLCLibraryModelMediaItemThumbnailGenerated";

/// Localized label text displayed by the unplayed badge (`_NS("NEW")`).
pub const UNPLAYED_INDICATOR_TEXT: &str = "NEW";

/// Minimum playback progress fraction displayed by the progress bar (`VLCMediaItemCollectionViewItemMinimalDisplayedProgress`).
pub const MINIMAL_DISPLAYED_PROGRESS: f64 = 0.05;

/// Maximum playback progress fraction displayed by the progress bar (`VLCMediaItemCollectionViewItemMaximumDisplayedProgress`).
pub const MAXIMUM_DISPLAYED_PROGRESS: f64 = 0.95;

/// Default corner radius from `VLCUIUnits.cornerRadius`.
pub const VLC_UI_CORNER_RADIUS: f64 = 4.0;

/// Small icon button size from `VLCUIUnits.smallIconButtonSize`.
pub const VLC_UI_SMALL_ICON_BUTTON_SIZE: f64 = 28.0;

/// Small spacing from `VLCUIUnits.smallSpacing`.
pub const VLC_UI_SMALL_SPACING: f64 = 4.0;

/// Video item image view aspect ratio multiplier from `VLCUIUnits.videoItemCollectionViewImageViewAspectRatioMultiplier` (`10.0 / 16.0`).
pub const VIDEO_IMAGE_VIEW_ASPECT_RATIO_MULTIPLIER: f64 = 10.0 / 16.0;

/// Constant offset applied to `_videoImageViewAspectRatioConstraint`.
pub const VIDEO_IMAGE_VIEW_ASPECT_RATIO_CONSTANT: f64 = 1.0;

/// Required layout constraint priority (`NSLayoutPriorityRequired`).
pub const LAYOUT_PRIORITY_REQUIRED: f32 = 1000.0;

/// Media type classification mirroring `vlc_ml_media_type_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MediaLibraryMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
    Stream,
}

/// Font weight used for collection view text fields.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FontWeight {
    #[default]
    Regular,
    Bold,
}

/// Media item metadata used by `VLCLibraryCollectionViewItem`.
#[derive(Debug, Clone, PartialEq)]
pub struct MediaLibraryMediaItem {
    pub library_id: i64,
    pub media_type: MediaLibraryMediaType,
    pub last_played_date: i64,
    pub play_count: u32,
    pub progress: f64,
    pub resolution_label: Option<String>,
    pub display_string: String,
    pub primary_detail_string: String,
    pub can_mark_unplayed: bool,
}

impl Default for MediaLibraryMediaItem {
    fn default() -> Self {
        Self {
            library_id: 0,
            media_type: MediaLibraryMediaType::Unknown,
            last_played_date: 0,
            play_count: 0,
            progress: 0.0,
            resolution_label: None,
            display_string: String::new(),
            primary_detail_string: String::new(),
            can_mark_unplayed: true,
        }
    }
}

/// Variant of `id<VLCMediaLibraryItemProtocol>` represented by a collection view item.
#[derive(Debug, Clone, PartialEq)]
pub enum MediaLibraryItemKind {
    MediaItem(MediaLibraryMediaItem),
    Artist {
        library_id: i64,
        display_string: String,
        primary_detail_string: String,
    },
    Generic {
        library_id: i64,
        display_string: String,
        primary_detail_string: String,
    },
}

impl MediaLibraryItemKind {
    pub fn display_string(&self) -> &str {
        match self {
            Self::MediaItem(item) => &item.display_string,
            Self::Artist { display_string, .. } => display_string,
            Self::Generic { display_string, .. } => display_string,
        }
    }

    pub fn primary_detail_string(&self) -> &str {
        match self {
            Self::MediaItem(item) => &item.primary_detail_string,
            Self::Artist {
                primary_detail_string,
                ..
            } => primary_detail_string,
            Self::Generic {
                primary_detail_string,
                ..
            } => primary_detail_string,
        }
    }

    pub fn library_id(&self) -> i64 {
        match self {
            Self::MediaItem(item) => item.library_id,
            Self::Artist { library_id, .. } => *library_id,
            Self::Generic { library_id, .. } => *library_id,
        }
    }

    pub fn as_media_item(&self) -> Option<&MediaLibraryMediaItem> {
        match self {
            Self::MediaItem(item) => Some(item),
            _ => None,
        }
    }

    pub fn as_media_item_mut(&mut self) -> Option<&mut MediaLibraryMediaItem> {
        match self {
            Self::MediaItem(item) => Some(item),
            _ => None,
        }
    }

    pub fn is_artist(&self) -> bool {
        matches!(self, Self::Artist { .. })
    }
}

/// Pure-Rust representation of `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryRepresentedItem {
    /// Identity token used to prevent stale async thumbnail callbacks from overwriting reused cells.
    pub instance_id: u64,
    pub item: MediaLibraryItemKind,
    pub play_invocations: u64,
    pub queue_invocations: u64,
}

impl LibraryRepresentedItem {
    pub fn new(instance_id: u64, item: MediaLibraryItemKind) -> Self {
        Self {
            instance_id,
            item,
            play_invocations: 0,
            queue_invocations: 0,
        }
    }

    pub fn play(&mut self) {
        self.play_invocations = self.play_invocations.saturating_add(1);
    }

    pub fn queue(&mut self) {
        self.queue_invocations = self.queue_invocations.saturating_add(1);
    }
}

/// State of an `NSTextField` outlet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TextFieldState {
    pub string_value: String,
    pub hidden: bool,
    pub text_color_token: &'static str,
    pub font_weight: FontWeight,
}

/// State of `VLCImageView`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ImageViewState {
    pub circular_artwork: bool,
    pub image_id: Option<String>,
}

/// State of `VLCLinearProgressIndicator`.
#[derive(Debug, Clone, PartialEq)]
pub struct ProgressIndicatorState {
    pub progress: f64,
    pub hidden: bool,
}

impl Default for ProgressIndicatorState {
    fn default() -> Self {
        Self {
            progress: 0.0,
            hidden: true,
        }
    }
}

/// State of the selection/hover `NSBox` highlight container.
#[derive(Debug, Clone, PartialEq)]
pub struct HighlightBoxState {
    pub corner_radius: f64,
    pub width: f64,
    pub height: f64,
    pub hidden: bool,
}

impl Default for HighlightBoxState {
    fn default() -> Self {
        Self {
            corner_radius: VLC_UI_CORNER_RADIUS,
            width: 0.0,
            height: 0.0,
            hidden: true,
        }
    }
}

/// State of an Auto Layout `NSLayoutConstraint`.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutConstraintState {
    pub connected: bool,
    pub active: bool,
    pub constant: f64,
    pub priority: f32,
    pub multiplier: f64,
}

impl Default for LayoutConstraintState {
    fn default() -> Self {
        Self {
            connected: true,
            active: false,
            constant: 0.0,
            priority: LAYOUT_PRIORITY_REQUIRED,
            multiplier: 1.0,
        }
    }
}

/// State of `VLCLibraryMarkUnplayedButton`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MarkUnplayedButtonState {
    pub hidden: bool,
    pub configured_media_type: Option<MediaLibraryMediaType>,
}

/// Accessibility properties on the root item view.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AccessibilityState {
    pub element: bool,
    pub label: Option<String>,
    pub role: Option<String>,
    pub custom_actions: Vec<String>,
}

/// Collection view index path (`NSIndexPath`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct CollectionViewIndexPath {
    pub section: usize,
    pub item: usize,
}

impl CollectionViewIndexPath {
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// Simplified mouse event (`NSEvent`) passed to `open_context_menu` and `mouse_down`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MouseEvent {
    pub control_modifier: bool,
}

/// Outcome of handling `mouse_down`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MouseDownOutcome {
    OpenedContextMenu,
    DeselectedAndPassedToSuper,
    PassedToSuper,
}

/// Simulated `NSCollectionView` + `VLCLibraryCollectionViewDataSource` + `VLCLibraryCollectionViewFlowLayout`
/// environment used to execute context menu and selection/collapse logic without AppKit.
#[derive(Debug, Clone, Default)]
pub struct CollectionViewContext {
    pub conforms_to_library_data_source: bool,
    pub is_flow_layout: bool,
    pub selection_index_paths: Vec<CollectionViewIndexPath>,
    pub item_index_path: Option<CollectionViewIndexPath>,
    pub items_by_index_path: Vec<(CollectionViewIndexPath, LibraryRepresentedItem)>,
    pub collapsed_detail_sections: Vec<CollectionViewIndexPath>,
    pub last_deselected_index_paths: Vec<CollectionViewIndexPath>,
    pub menu_controller_represented_items: Vec<LibraryRepresentedItem>,
    pub menu_popup_count: u64,
    pub super_mouse_down_count: u64,
}

impl CollectionViewContext {
    pub fn represented_items_at_index_paths(
        &self,
        index_paths: &[CollectionViewIndexPath],
    ) -> Vec<LibraryRepresentedItem> {
        let mut out = Vec::new();
        for path in index_paths {
            if let Some((_, item)) = self.items_by_index_path.iter().find(|(p, _)| p == path) {
                out.push(item.clone());
            }
        }
        out
    }

    pub fn index_path_for_library_id(&self, library_id: i64) -> Option<CollectionViewIndexPath> {
        self.items_by_index_path
            .iter()
            .find(|(_, item)| item.item.library_id() == library_id)
            .map(|(path, _)| *path)
    }

    pub fn deselect_items_at_index_paths(&mut self, index_paths: &[CollectionViewIndexPath]) {
        self.last_deselected_index_paths = index_paths.to_vec();
        self.selection_index_paths
            .retain(|existing| !index_paths.contains(existing));
    }

    pub fn collapse_detail_section_at_index(&mut self, index_path: CollectionViewIndexPath) {
        if self.is_flow_layout {
            self.collapsed_detail_sections.push(index_path);
        }
    }
}

/// Format seconds into VLC's zero-duration string representation (`[NSString stringWithTime:0]`).
pub fn format_time_seconds(seconds: i64) -> String {
    let clamped = seconds.max(0);
    let hours = clamped / 3600;
    let minutes = (clamped % 3600) / 60;
    let secs = clamped % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{secs:02}")
    } else {
        format!("{minutes:02}:{secs:02}")
    }
}

/// Pure-Rust state and controller port of `VLCLibraryCollectionViewItem`.
#[derive(Debug, Clone)]
pub struct VlcLibraryCollectionViewItem {
    pub nib_name: Option<String>,
    pub observing_thumbnail_notifications: bool,
    pub represented_item: Option<LibraryRepresentedItem>,
    pub shows_mark_unplayed_button: bool,
    pub deselect_when_clicked_if_selected: bool,
    pub selected: bool,
    pub needs_layout: bool,

    // Outlets inherited from VLCMediaItemCollectionViewItem
    pub media_title_text_field: TextFieldState,
    pub annotation_text_field: TextFieldState,
    pub unplayed_indicator_text_field: TextFieldState,
    pub secondary_info_text_field: TextFieldState,
    pub media_image_view: ImageViewState,
    pub play_instantly_button_hidden: bool,
    pub add_to_play_queue_button_hidden: bool,
    pub progress_indicator: ProgressIndicatorState,
    pub highlight_box: HighlightBoxState,
    pub accessibility: AccessibilityState,

    // Layout constraints
    pub image_view_aspect_ratio_constraint: LayoutConstraintState,
    pub video_image_view_aspect_ratio_constraint: Option<LayoutConstraintState>,
    pub trailing_title_text_to_trailing_superview_constraint: LayoutConstraintState,
    pub trailing_unplayed_indicator_to_trailing_superview_constraint: LayoutConstraintState,
    pub trailing_secondary_text_to_leading_unplayed_indicator_constraint: LayoutConstraintState,
    pub trailing_secondary_text_to_trailing_superview_constraint: LayoutConstraintState,

    // Private state in VLCLibraryCollectionViewItem.m
    pub mark_unplayed_button: Option<MarkUnplayedButtonState>,
    pub has_menu_controller: bool,
}

impl Default for VlcLibraryCollectionViewItem {
    fn default() -> Self {
        Self::init_with_nib_name(None)
    }
}

impl Drop for VlcLibraryCollectionViewItem {
    fn drop(&mut self) {
        self.dealloc_cleanup();
    }
}

impl VlcLibraryCollectionViewItem {
    /// Port of `- (instancetype)initWithNibName:bundle:`.
    pub fn init_with_nib_name(nib_name: Option<String>) -> Self {
        let mut image_aspect = LayoutConstraintState::default();
        image_aspect.active = true;

        Self {
            nib_name,
            observing_thumbnail_notifications: true,
            represented_item: None,
            shows_mark_unplayed_button: false,
            deselect_when_clicked_if_selected: true,
            selected: false,
            needs_layout: false,
            media_title_text_field: TextFieldState::default(),
            annotation_text_field: TextFieldState {
                hidden: true,
                ..TextFieldState::default()
            },
            unplayed_indicator_text_field: TextFieldState {
                hidden: true,
                ..TextFieldState::default()
            },
            secondary_info_text_field: TextFieldState {
                string_value: format_time_seconds(0),
                hidden: true,
                ..TextFieldState::default()
            },
            media_image_view: ImageViewState::default(),
            play_instantly_button_hidden: true,
            add_to_play_queue_button_hidden: true,
            progress_indicator: ProgressIndicatorState::default(),
            highlight_box: HighlightBoxState::default(),
            accessibility: AccessibilityState::default(),
            image_view_aspect_ratio_constraint: image_aspect,
            video_image_view_aspect_ratio_constraint: None,
            trailing_title_text_to_trailing_superview_constraint: LayoutConstraintState::default(),
            trailing_unplayed_indicator_to_trailing_superview_constraint:
                LayoutConstraintState::default(),
            trailing_secondary_text_to_leading_unplayed_indicator_constraint:
                LayoutConstraintState::default(),
            trailing_secondary_text_to_trailing_superview_constraint:
                LayoutConstraintState::default(),
            mark_unplayed_button: None,
            has_menu_controller: false,
        }
    }

    /// Port of `- (void)dealloc`.
    pub fn dealloc_cleanup(&mut self) {
        self.observing_thumbnail_notifications = false;
    }

    /// Port of `- (void)awakeFromNib`.
    pub fn awake_from_nib(&mut self) {
        self.deselect_when_clicked_if_selected = true;
        self.video_image_view_aspect_ratio_constraint = Some(LayoutConstraintState {
            connected: true,
            active: false,
            constant: VIDEO_IMAGE_VIEW_ASPECT_RATIO_CONSTANT,
            priority: LAYOUT_PRIORITY_REQUIRED,
            multiplier: VIDEO_IMAGE_VIEW_ASPECT_RATIO_MULTIPLIER,
        });

        // Superclass awakeFromNib calls prepareForReuse.
        self.prepare_for_reuse();

        self.secondary_info_text_field.text_color_token = "VLClibrarySubtitleColor";
        self.unplayed_indicator_text_field.string_value = UNPLAYED_INDICATOR_TEXT.to_string();
        self.unplayed_indicator_text_field.font_weight = FontWeight::Bold;
        self.unplayed_indicator_text_field.text_color_token = "VLCAccentColor";
    }

    /// Port of `- (void)prepareForReuse`.
    pub fn prepare_for_reuse(&mut self) {
        // Superclass VLCMediaItemCollectionViewItem prepareForReuse
        self.play_instantly_button_hidden = true;
        self.add_to_play_queue_button_hidden = true;
        self.media_title_text_field.string_value.clear();
        self.media_image_view.image_id = None;
        self.annotation_text_field.hidden = true;
        self.highlight_box.hidden = true;

        // VLCLibraryCollectionViewItem prepareForReuse
        self.represented_item = None;
        self.deselect_when_clicked_if_selected = true;
        self.media_image_view.circular_artwork = false;
        self.highlight_box.corner_radius = VLC_UI_CORNER_RADIUS;
        self.accessibility = AccessibilityState {
            element: false,
            label: None,
            role: None,
            custom_actions: Vec::new(),
        };
        self.shows_mark_unplayed_button = false;
        let _ = self.update_mark_unplayed_button();
        self.secondary_info_text_field.string_value = format_time_seconds(0);
        self.secondary_info_text_field.hidden = true;
        self.progress_indicator.hidden = true;
        self.set_unplayed_indicator_hidden(true);
    }

    /// Port of `- (void)setRepresentedItem:`.
    pub fn set_represented_item(&mut self, represented_item: Option<LibraryRepresentedItem>) {
        if self.represented_item == represented_item {
            return;
        }
        self.represented_item = represented_item;
        let _ = self.update_mark_unplayed_button();
        self.update_representation();
    }

    /// Port of `- (void)setShowsMarkUnplayedButton:`.
    pub fn set_shows_mark_unplayed_button(&mut self, shows: bool) {
        self.shows_mark_unplayed_button = shows;
        let _ = self.update_mark_unplayed_button();
    }

    /// Port of `- (void)updateMarkUnplayedButton`.
    pub fn update_mark_unplayed_button(&mut self) -> VlcResult<()> {
        if !self.shows_mark_unplayed_button && self.mark_unplayed_button.is_none() {
            return Ok(());
        }

        let media_info = self
            .represented_item
            .as_ref()
            .and_then(|rep| rep.item.as_media_item())
            .map(|media| (media.last_played_date, media.media_type));

        let show_button = match media_info {
            Some((last_played_date, _)) => self.shows_mark_unplayed_button && last_played_date > 0,
            None => false,
        };

        if show_button {
            if self.mark_unplayed_button.is_none() {
                self.add_mark_unplayed_button()?;
            }
            if let (Some(btn), Some((_, media_type))) =
                (self.mark_unplayed_button.as_mut(), media_info)
            {
                btn.configured_media_type = Some(media_type);
            }
        }

        let Some(btn) = self.mark_unplayed_button.as_mut() else {
            return Ok(());
        };

        btn.hidden = !show_button;
        let text_inset = if show_button {
            VLC_UI_SMALL_ICON_BUTTON_SIZE + VLC_UI_SMALL_SPACING
        } else {
            0.0
        };
        self.trailing_title_text_to_trailing_superview_constraint.constant = text_inset;
        self.trailing_secondary_text_to_trailing_superview_constraint.constant = text_inset;
        self.trailing_unplayed_indicator_to_trailing_superview_constraint
            .constant = text_inset;

        Ok(())
    }

    /// Port of `- (void)addMarkUnplayedButton`.
    pub fn add_mark_unplayed_button(&mut self) -> VlcResult<()> {
        if !self
            .trailing_title_text_to_trailing_superview_constraint
            .connected
            || !self
                .trailing_secondary_text_to_trailing_superview_constraint
                .connected
            || !self
                .trailing_unplayed_indicator_to_trailing_superview_constraint
                .connected
        {
            return Err(VlcError::InvalidArg(
                "Footer constraints must be connected when showing the Mark as Unplayed button"
                    .to_string(),
            ));
        }

        self.mark_unplayed_button = Some(MarkUnplayedButtonState::default());
        Ok(())
    }

    /// Port of `- (void)viewDidLayout`.
    pub fn view_did_layout(&mut self) {
        self.highlight_box.corner_radius = if self.media_image_view.circular_artwork {
            self.highlight_box.width.min(self.highlight_box.height) / 2.0
        } else {
            VLC_UI_CORNER_RADIUS
        };
        self.needs_layout = false;
    }

    /// Port of `- (void)mediaItemThumbnailGenerated:(NSNotification *)aNotification`.
    pub fn media_item_thumbnail_generated(&mut self, updated_media_library_id: Option<i64>) {
        let Some(updated_id) = updated_media_library_id else {
            return;
        };
        let current_media_id = self
            .represented_item
            .as_ref()
            .and_then(|rep| rep.item.as_media_item())
            .map(|m| m.library_id);

        if current_media_id == Some(updated_id) {
            self.update_representation();
        }
    }

    /// Port of `- (void)updateRepresentation`.
    pub fn update_representation(&mut self) {
        let Some(library_item) = self.represented_item.clone() else {
            return;
        };

        let actual_item = &library_item.item;
        self.media_image_view.circular_artwork = actual_item.is_artist();
        self.needs_layout = true;

        self.media_title_text_field.string_value = actual_item.display_string().to_string();
        self.secondary_info_text_field.string_value =
            actual_item.primary_detail_string().to_string();
        self.secondary_info_text_field.hidden = false;

        if let Some(media_item) = actual_item.as_media_item() {
            if matches!(
                media_item.media_type,
                MediaLibraryMediaType::Video | MediaLibraryMediaType::Unknown
            ) {
                if let Some(resolution_label) = media_item.resolution_label.as_ref() {
                    self.annotation_text_field.string_value = resolution_label.clone();
                    self.annotation_text_field.hidden = false;
                }
                self.activate_video_aspect_ratio_constraint(true);
            } else {
                self.activate_video_aspect_ratio_constraint(false);
            }

            let position = media_item.progress;
            if position > MINIMAL_DISPLAYED_PROGRESS && position < MAXIMUM_DISPLAYED_PROGRESS {
                self.progress_indicator.progress = position;
                self.progress_indicator.hidden = false;
            }

            self.set_unplayed_indicator_hidden(media_item.play_count != 0);
        } else {
            self.set_unplayed_indicator_hidden(true);
            self.progress_indicator.hidden = true;
            self.activate_video_aspect_ratio_constraint(false);
        }
    }

    /// Completes the weak/strong asynchronous thumbnail callback started in `updateRepresentation`.
    pub fn apply_thumbnail_if_matching(
        &mut self,
        expected_instance_id: u64,
        thumbnail_id: Option<String>,
    ) -> bool {
        let matches_current = self
            .represented_item
            .as_ref()
            .is_some_and(|rep| rep.instance_id == expected_instance_id);
        if !matches_current {
            return false;
        }
        self.media_image_view.image_id = thumbnail_id;
        true
    }

    fn activate_video_aspect_ratio_constraint(&mut self, use_video: bool) {
        let Some(video_constraint) = self.video_image_view_aspect_ratio_constraint.as_mut() else {
            return;
        };
        if use_video {
            if !video_constraint.active {
                self.image_view_aspect_ratio_constraint.active = false;
                video_constraint.active = true;
            }
        } else if video_constraint.active {
            video_constraint.active = false;
            self.image_view_aspect_ratio_constraint.active = true;
        }
    }

    /// Port of `- (void)setUnplayedIndicatorHidden:(BOOL)indicatorHidden`.
    pub fn set_unplayed_indicator_hidden(&mut self, indicator_hidden: bool) {
        self.unplayed_indicator_text_field.hidden = indicator_hidden;
        self.trailing_secondary_text_to_leading_unplayed_indicator_constraint
            .active = !indicator_hidden;
        self.trailing_secondary_text_to_trailing_superview_constraint.active = indicator_hidden;
    }

    /// Port of `- (IBAction)markAsUnplayed:(NSButton *)sender`.
    pub fn mark_as_unplayed(&mut self, sender_hidden: bool) -> VlcResult<bool> {
        if sender_hidden || !self.shows_mark_unplayed_button {
            return Ok(false);
        }
        let Some(media_item) = self
            .represented_item
            .as_mut()
            .and_then(|rep| rep.item.as_media_item_mut())
        else {
            return Err(VlcError::InvalidArg(
                "representedItem is not a media item".to_string(),
            ));
        };

        if !media_item.can_mark_unplayed {
            return Err(VlcError::Generic(
                "media item failed to mark as unplayed".to_string(),
            ));
        }

        media_item.play_count = 0;
        media_item.last_played_date = 0;
        self.update_mark_unplayed_button()?;
        Ok(true)
    }

    /// Port of `- (IBAction)playInstantly:(id)sender`.
    pub fn play_instantly(&mut self) {
        if let Some(rep) = self.represented_item.as_mut() {
            rep.play();
        }
    }

    /// Port of `- (IBAction)addToPlayQueue:(id)sender`.
    pub fn add_to_play_queue(&mut self) {
        if let Some(rep) = self.represented_item.as_mut() {
            rep.queue();
        }
    }

    /// Port of `- (void)openContextMenu:(NSEvent *)event`.
    pub fn open_context_menu(
        &mut self,
        collection_view: &mut CollectionViewContext,
    ) -> Vec<LibraryRepresentedItem> {
        if !self.has_menu_controller {
            self.has_menu_controller = true;
        }
        if !collection_view.conforms_to_library_data_source {
            return Vec::new();
        }

        let selected_items = collection_view
            .represented_items_at_index_paths(&collection_view.selection_index_paths);

        let items = match collection_view.item_index_path {
            Some(clicked_path)
                if collection_view.selection_index_paths.contains(&clicked_path) =>
            {
                selected_items
            }
            _ => self.represented_item.iter().cloned().collect(),
        };

        collection_view.menu_controller_represented_items = items.clone();
        collection_view.menu_popup_count = collection_view.menu_popup_count.saturating_add(1);
        items
    }

    /// Port of `- (void)mouseDown:(NSEvent *)event`.
    pub fn mouse_down(
        &mut self,
        event: &MouseEvent,
        collection_view: &mut CollectionViewContext,
    ) -> MouseDownOutcome {
        if event.control_modifier {
            self.open_context_menu(collection_view);
            return MouseDownOutcome::OpenedContextMenu;
        }

        let mut outcome = MouseDownOutcome::PassedToSuper;
        if self.deselect_when_clicked_if_selected
            && self.selected
            && collection_view.conforms_to_library_data_source
        {
            if let Some(library_id) = self
                .represented_item
                .as_ref()
                .map(|rep| rep.item.library_id())
            {
                if let Some(index_path) = collection_view.index_path_for_library_id(library_id) {
                    collection_view.deselect_items_at_index_paths(&[index_path]);
                    if collection_view.is_flow_layout {
                        collection_view.collapse_detail_section_at_index(index_path);
                    }
                    outcome = MouseDownOutcome::DeselectedAndPassedToSuper;
                }
            }
        }

        collection_view.super_mouse_down_count =
            collection_view.super_mouse_down_count.saturating_add(1);
        outcome
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn awake_from_nib_and_prepare_for_reuse_initialize_expected_defaults() {
        let mut item = VlcLibraryCollectionViewItem::init_with_nib_name(Some(
            "VLCLibraryCollectionViewItem".to_string(),
        ));
        assert!(item.observing_thumbnail_notifications);

        item.awake_from_nib();
        assert!(item.deselect_when_clicked_if_selected);
        assert_eq!(item.unplayed_indicator_text_field.string_value, "NEW");
        assert_eq!(
            item.unplayed_indicator_text_field.font_weight,
            FontWeight::Bold
        );
        assert_eq!(
            item.secondary_info_text_field.text_color_token,
            "VLClibrarySubtitleColor"
        );
        let video_constraint = item
            .video_image_view_aspect_ratio_constraint
            .as_ref()
            .expect("video aspect constraint must be created on awake_from_nib");
        assert!(!video_constraint.active);
        assert_eq!(video_constraint.multiplier, 10.0 / 16.0);
        assert_eq!(video_constraint.constant, 1.0);
        assert_eq!(video_constraint.priority, 1000.0);

        item.media_image_view.circular_artwork = true;
        item.shows_mark_unplayed_button = true;
        item.prepare_for_reuse();
        assert!(item.represented_item.is_none());
        assert!(!item.media_image_view.circular_artwork);
        assert_eq!(item.highlight_box.corner_radius, VLC_UI_CORNER_RADIUS);
        assert!(!item.shows_mark_unplayed_button);
        assert!(item.progress_indicator.hidden);
        assert!(item.unplayed_indicator_text_field.hidden);
        assert_eq!(item.secondary_info_text_field.string_value, "00:00");
    }

    #[test]
    fn set_represented_item_updates_video_and_artist_representations() {
        let mut item = VlcLibraryCollectionViewItem::default();
        item.awake_from_nib();

        let video_media = MediaLibraryMediaItem {
            library_id: 42,
            media_type: MediaLibraryMediaType::Video,
            last_played_date: 0,
            play_count: 0,
            progress: 0.45,
            resolution_label: Some("1080p".to_string()),
            display_string: "Big Buck Bunny".to_string(),
            primary_detail_string: "09:56".to_string(),
            can_mark_unplayed: true,
        };
        item.set_represented_item(Some(LibraryRepresentedItem::new(
            1,
            MediaLibraryItemKind::MediaItem(video_media),
        )));

        assert!(!item.media_image_view.circular_artwork);
        assert_eq!(item.media_title_text_field.string_value, "Big Buck Bunny");
        assert_eq!(item.secondary_info_text_field.string_value, "09:56");
        assert!(!item.secondary_info_text_field.hidden);
        assert_eq!(item.annotation_text_field.string_value, "1080p");
        assert!(!item.annotation_text_field.hidden);
        assert!(!item.image_view_aspect_ratio_constraint.active);
        assert!(
            item.video_image_view_aspect_ratio_constraint
                .as_ref()
                .expect("video constraint")
                .active
        );
        assert!(!item.progress_indicator.hidden);
        assert!((item.progress_indicator.progress - 0.45).abs() < f64::EPSILON);
        assert!(!item.unplayed_indicator_text_field.hidden);
        assert!(
            item.trailing_secondary_text_to_leading_unplayed_indicator_constraint
                .active
        );
        assert!(
            !item
                .trailing_secondary_text_to_trailing_superview_constraint
                .active
        );

        item.set_represented_item(Some(LibraryRepresentedItem::new(
            2,
            MediaLibraryItemKind::Artist {
                library_id: 7,
                display_string: "Artist Name".to_string(),
                primary_detail_string: "3 albums".to_string(),
            },
        )));
        assert!(item.media_image_view.circular_artwork);
        assert!(item.unplayed_indicator_text_field.hidden);
        assert!(item.progress_indicator.hidden);
        assert!(item.image_view_aspect_ratio_constraint.active);
        assert!(
            !item
                .video_image_view_aspect_ratio_constraint
                .as_ref()
                .expect("video constraint")
                .active
        );

        item.highlight_box.width = 100.0;
        item.highlight_box.height = 80.0;
        item.view_did_layout();
        assert_eq!(item.highlight_box.corner_radius, 40.0);
    }

    #[test]
    fn mark_unplayed_button_insets_and_action_update_item_state() {
        let mut item = VlcLibraryCollectionViewItem::default();
        item.awake_from_nib();

        let played_media = MediaLibraryMediaItem {
            library_id: 99,
            media_type: MediaLibraryMediaType::Audio,
            last_played_date: 1_700_000_000,
            play_count: 3,
            progress: 0.98, // outside MAXIMUM_DISPLAYED_PROGRESS (0.95)
            resolution_label: None,
            display_string: "Track One".to_string(),
            primary_detail_string: "03:20".to_string(),
            can_mark_unplayed: true,
        };
        item.set_represented_item(Some(LibraryRepresentedItem::new(
            10,
            MediaLibraryItemKind::MediaItem(played_media),
        )));
        assert!(item.progress_indicator.hidden);
        assert!(item.unplayed_indicator_text_field.hidden);

        item.set_shows_mark_unplayed_button(true);
        let btn = item
            .mark_unplayed_button
            .as_ref()
            .expect("button should be added lazily");
        assert!(!btn.hidden);
        assert_eq!(btn.configured_media_type, Some(MediaLibraryMediaType::Audio));
        assert_eq!(
            item.trailing_title_text_to_trailing_superview_constraint
                .constant,
            32.0
        );

        let marked = item
            .mark_as_unplayed(false)
            .expect("mark_as_unplayed should succeed");
        assert!(marked);
        assert!(item.mark_unplayed_button.as_ref().expect("button").hidden);
        assert_eq!(
            item.trailing_title_text_to_trailing_superview_constraint
                .constant,
            0.0
        );
    }

    #[test]
    fn thumbnail_callback_and_mouse_interactions_match_upstream_logic() {
        let mut item = VlcLibraryCollectionViewItem::default();
        item.awake_from_nib();

        let p0 = CollectionViewIndexPath::new(0, 0);
        let p1 = CollectionViewIndexPath::new(0, 1);
        let rep0 = LibraryRepresentedItem::new(
            101,
            MediaLibraryItemKind::MediaItem(MediaLibraryMediaItem {
                library_id: 500,
                display_string: "Clip A".to_string(),
                ..MediaLibraryMediaItem::default()
            }),
        );
        let rep1 = LibraryRepresentedItem::new(
            102,
            MediaLibraryItemKind::MediaItem(MediaLibraryMediaItem {
                library_id: 501,
                display_string: "Clip B".to_string(),
                ..MediaLibraryMediaItem::default()
            }),
        );

        item.set_represented_item(Some(rep0.clone()));
        item.view_did_layout();
        assert!(!item.needs_layout);
        assert!(!item.apply_thumbnail_if_matching(999, Some("stale".to_string())));
        assert!(item.apply_thumbnail_if_matching(101, Some("thumb_500".to_string())));
        assert_eq!(
            item.media_image_view.image_id.as_deref(),
            Some("thumb_500")
        );

        // Notification for another library ID is ignored; matching ID triggers update.
        item.media_item_thumbnail_generated(Some(999));
        assert!(!item.needs_layout);
        item.media_item_thumbnail_generated(Some(500));
        assert!(item.needs_layout);

        let mut cv = CollectionViewContext {
            conforms_to_library_data_source: true,
            is_flow_layout: true,
            selection_index_paths: vec![p0, p1],
            item_index_path: Some(p0),
            items_by_index_path: vec![(p0, rep0), (p1, rep1)],
            ..CollectionViewContext::default()
        };

        let ctrl_click = MouseEvent {
            control_modifier: true,
        };
        assert_eq!(
            item.mouse_down(&ctrl_click, &mut cv),
            MouseDownOutcome::OpenedContextMenu
        );
        assert_eq!(cv.menu_controller_represented_items.len(), 2);
        assert_eq!(cv.menu_popup_count, 1);

        item.selected = true;
        let normal_click = MouseEvent {
            control_modifier: false,
        };
        assert_eq!(
            item.mouse_down(&normal_click, &mut cv),
            MouseDownOutcome::DeselectedAndPassedToSuper
        );
        assert_eq!(cv.last_deselected_index_paths, vec![p0]);
        assert_eq!(cv.collapsed_detail_sections, vec![p0]);
        assert_eq!(cv.super_mouse_down_count, 1);
    }
}
