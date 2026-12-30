//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCMediaItemCollectionViewItem.m`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/macosx/views/VLCMediaItemCollectionViewItem.m`
//! - Header file: `modules/gui/macosx/views/VLCMediaItemCollectionViewItem.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne, Claudio Cambra
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later tree)

use crate::prelude::*;

/// Collection view item reuse identifier (`VLCMediaItemCollectionViewItemIdentifier`).
pub const VLC_MEDIA_ITEM_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCMediaItemCollectionViewItemIdentifier";

/// Default XIB/Nib resource name loaded when `init_with_nib_name(None)` is invoked.
pub const VLC_MEDIA_ITEM_COLLECTION_VIEW_ITEM_NIB_NAME: &str = "VLCMediaItemCollectionViewItem";

/// Minimum playback progress ratio displayed by the item's progress indicator (`0.05`).
pub const VLC_MEDIA_ITEM_COLLECTION_VIEW_ITEM_MINIMAL_DISPLAYED_PROGRESS: f64 = 0.05;

/// Maximum playback progress ratio displayed by the item's progress indicator (`0.95`).
pub const VLC_MEDIA_ITEM_COLLECTION_VIEW_ITEM_MAXIMUM_DISPLAYED_PROGRESS: f64 = 0.95;

/// Corner radius from `VLCUIUnits.cornerRadius` (`4.0` pt).
pub const VLC_UI_UNITS_CORNER_RADIUS: f64 = 4.0;

/// Medium playback control button size from `VLCUIUnits.mediumPlaybackControlButtonSize` (`48.0` pt).
pub const VLC_UI_UNITS_MEDIUM_PLAYBACK_CONTROL_BUTTON_SIZE: f64 = 48.0;

/// Semantic VLC macOS UI color tokens referenced by `VLCMediaItemCollectionViewItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VlcColorToken {
    LibrarySubtitleColor,
    LibraryAnnotationColor,
    LibraryAnnotationBackgroundColor,
    AccentColor,
}

/// Semantic VLC macOS UI font tokens referenced by `VLCMediaItemCollectionViewItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VlcFontToken {
    LibraryItemAnnotationFont,
}

/// Button bezel style mirroring `NSBezelStyle`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum BezelStyle {
    #[default]
    Automatic,
    Glass,
}

/// Control border shape mirroring `NSControlBorderShape`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum ControlBorderShape {
    #[default]
    Automatic,
    Circle,
    Capsule,
}

/// Image scaling mode mirroring `NSImageScaling`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum ImageScaling {
    #[default]
    None,
    ProportionallyUpOrDown,
}

/// Control size mirroring `NSControlSize`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum ControlSize {
    #[default]
    Regular,
    Small,
    ExtraLarge,
}

/// Identifiers for child views managed by `VLCTrackingView` hover-hide behavior.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum TrackingViewTarget {
    PlayInstantlyButton,
    AddToPlayQueueButton,
}

/// Auto-layout constraint descriptor mirroring `NSLayoutConstraint` outlets.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct LayoutConstraint {
    pub constant: f64,
    pub multiplier: f64,
    pub active: bool,
}

impl Default for LayoutConstraint {
    fn default() -> Self {
        Self {
            constant: 0.0,
            multiplier: 1.0,
            active: false,
        }
    }
}

impl LayoutConstraint {
    pub const fn equal_to_constant(constant: f64) -> Self {
        Self {
            constant,
            multiplier: 1.0,
            active: true,
        }
    }
}

/// State of an `NSTextField` outlet on the collection view item.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TextFieldState {
    pub string_value: String,
    pub hidden: bool,
    pub text_color: Option<VlcColorToken>,
    pub background_color: Option<VlcColorToken>,
    pub font: Option<VlcFontToken>,
}

/// State of the `VLCImageView` outlet and its rounded superview clipping.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ImageViewState {
    pub image_id: Option<String>,
    pub superview_corner_radius: Option<f64>,
}

/// State of an `NSButton` overlay outlet (`playInstantlyButton` / `addToPlayQueueButton`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ButtonState {
    pub hidden: bool,
    pub bordered: bool,
    pub bezel_style: BezelStyle,
    pub border_shape: ControlBorderShape,
    pub symbol_name: Option<String>,
    pub accessibility_description: Option<String>,
    pub image_scaling: ImageScaling,
    pub control_size: ControlSize,
    pub width_constraint: Option<LayoutConstraint>,
    pub height_constraint: Option<LayoutConstraint>,
}

/// State of `VLCLinearProgressIndicator`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct ProgressIndicatorState {
    pub hidden: bool,
    pub progress: f64,
}

impl Default for ProgressIndicatorState {
    fn default() -> Self {
        Self {
            hidden: true,
            progress: 0.0,
        }
    }
}

/// State of the selection `NSBox` highlight border.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HighlightBoxState {
    pub hidden: bool,
    pub border_color: Option<VlcColorToken>,
}

/// Mouse event descriptor mirroring `NSEvent` for right-click context menus.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct MouseEvent {
    pub location_x: f64,
    pub location_y: f64,
    pub button_number: i32,
    pub modifier_flags: u64,
}

/// Subclass hook for handling `openContextMenu:`.
pub trait MediaItemContextMenuDelegate {
    fn open_context_menu(&mut self, event: &MouseEvent) -> VlcResult<()>;
}

/// Formats a duration in seconds identically to `[NSString stringWithTime:]`.
pub fn format_time_seconds(time_sec: i64) -> String {
    if time_sec > 0 {
        if time_sec >= 3600 {
            format!(
                "{}:{:02}:{:02}",
                time_sec / 3600,
                (time_sec / 60) % 60,
                time_sec % 60
            )
        } else {
            format!("{:02}:{:02}", (time_sec / 60) % 60, time_sec % 60)
        }
    } else {
        "--:--".to_string()
    }
}

/// Formats a `VlcTick` duration using `sec_from_vlc_tick` and `format_time_seconds`.
pub fn format_time_from_tick(tick: VlcTick) -> String {
    if tick <= VLC_TICK_INVALID {
        return format_time_seconds(0);
    }
    format_time_seconds(sec_from_vlc_tick(tick))
}

/// Returns `true` when `progress` falls inside the visible progress window `[0.05, 0.95]`.
pub fn should_display_progress(progress: f64) -> bool {
    progress.is_finite()
        && progress >= VLC_MEDIA_ITEM_COLLECTION_VIEW_ITEM_MINIMAL_DISPLAYED_PROGRESS
        && progress <= VLC_MEDIA_ITEM_COLLECTION_VIEW_ITEM_MAXIMUM_DISPLAYED_PROGRESS
}

/// Pure-Rust representation of `VLCMediaItemCollectionViewItem` (`NSCollectionViewItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaItemCollectionViewItem {
    pub identifier: String,
    pub nib_name: Option<String>,
    pub nib_loaded: bool,
    pub selected: bool,
    pub deselect_when_clicked_if_selected: bool,
    pub macos_glass_available: bool,

    pub media_title_text_field: TextFieldState,
    pub annotation_text_field: TextFieldState,
    pub unplayed_indicator_text_field: TextFieldState,
    pub secondary_info_text_field: TextFieldState,
    pub media_image_view: ImageViewState,
    pub play_instantly_button: ButtonState,
    pub add_to_play_queue_button: ButtonState,
    pub progress_indicator: ProgressIndicatorState,
    pub highlight_box: HighlightBoxState,
    pub tracking_views_to_hide: Vec<TrackingViewTarget>,

    pub image_view_aspect_ratio_constraint: LayoutConstraint,
    pub trailing_title_text_to_trailing_superview_constraint: LayoutConstraint,
    pub trailing_unplayed_indicator_to_trailing_superview_constraint: LayoutConstraint,
    pub trailing_secondary_text_to_leading_unplayed_indicator_constraint: LayoutConstraint,
    pub trailing_secondary_text_to_trailing_superview_constraint: LayoutConstraint,
}

impl Default for VlcMediaItemCollectionViewItem {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcMediaItemCollectionViewItem {
    /// Port of `- (instancetype)init`.
    pub fn new() -> Self {
        Self::init_with_nib_name(None)
    }

    /// Port of `- (instancetype)initWithNibName:(NSNibName)nibNameOrNil bundle:(NSBundle *)nibBundleOrNil`.
    ///
    /// When `nib_name_or_nil` is `None`, loads the default `"VLCMediaItemCollectionViewItem"` nib.
    pub fn init_with_nib_name(nib_name_or_nil: Option<&str>) -> Self {
        let (nib_name, nib_loaded) = match nib_name_or_nil {
            Some(name) => (Some(name.to_string()), false),
            None => (
                Some(VLC_MEDIA_ITEM_COLLECTION_VIEW_ITEM_NIB_NAME.to_string()),
                true,
            ),
        };

        Self {
            identifier: VLC_MEDIA_ITEM_COLLECTION_VIEW_ITEM_IDENTIFIER.to_string(),
            nib_name,
            nib_loaded,
            selected: false,
            deselect_when_clicked_if_selected: false,
            macos_glass_available: true,
            media_title_text_field: TextFieldState::default(),
            annotation_text_field: TextFieldState::default(),
            unplayed_indicator_text_field: TextFieldState::default(),
            secondary_info_text_field: TextFieldState::default(),
            media_image_view: ImageViewState::default(),
            play_instantly_button: ButtonState::default(),
            add_to_play_queue_button: ButtonState::default(),
            progress_indicator: ProgressIndicatorState::default(),
            highlight_box: HighlightBoxState::default(),
            tracking_views_to_hide: Vec::new(),
            image_view_aspect_ratio_constraint: LayoutConstraint::default(),
            trailing_title_text_to_trailing_superview_constraint: LayoutConstraint::default(),
            trailing_unplayed_indicator_to_trailing_superview_constraint: LayoutConstraint::default(),
            trailing_secondary_text_to_leading_unplayed_indicator_constraint:
                LayoutConstraint::default(),
            trailing_secondary_text_to_trailing_superview_constraint: LayoutConstraint::default(),
        }
    }

    /// Port of `- (void)awakeFromNib`.
    pub fn awake_from_nib(&mut self) {
        // Clip the progress overlay to the same rounded artwork bounds.
        self.media_image_view.superview_corner_radius = Some(VLC_UI_UNITS_CORNER_RADIUS);

        if self.macos_glass_available {
            self.play_instantly_button.bordered = true;
            self.play_instantly_button.bezel_style = BezelStyle::Glass;
            self.play_instantly_button.border_shape = ControlBorderShape::Circle;
            self.play_instantly_button.symbol_name = Some("play.fill".to_string());
            self.play_instantly_button.accessibility_description = None;
            self.play_instantly_button.image_scaling = ImageScaling::ProportionallyUpOrDown;
            self.play_instantly_button.control_size = ControlSize::ExtraLarge;

            let play_button_size = VLC_UI_UNITS_MEDIUM_PLAYBACK_CONTROL_BUTTON_SIZE;
            self.play_instantly_button.width_constraint =
                Some(LayoutConstraint::equal_to_constant(play_button_size));
            self.play_instantly_button.height_constraint =
                Some(LayoutConstraint::equal_to_constant(play_button_size));

            self.add_to_play_queue_button.bordered = true;
            self.add_to_play_queue_button.bezel_style = BezelStyle::Glass;
            self.add_to_play_queue_button.border_shape = ControlBorderShape::Capsule;
            self.add_to_play_queue_button.symbol_name = Some("ellipsis".to_string());
            self.add_to_play_queue_button.accessibility_description = None;
            self.add_to_play_queue_button.image_scaling = ImageScaling::ProportionallyUpOrDown;
            self.add_to_play_queue_button.control_size = ControlSize::Small;
        }

        self.tracking_views_to_hide = vec![
            TrackingViewTarget::PlayInstantlyButton,
            TrackingViewTarget::AddToPlayQueueButton,
        ];

        self.secondary_info_text_field.text_color = Some(VlcColorToken::LibrarySubtitleColor);
        self.annotation_text_field.font = Some(VlcFontToken::LibraryItemAnnotationFont);
        self.annotation_text_field.text_color = Some(VlcColorToken::LibraryAnnotationColor);
        self.annotation_text_field.background_color =
            Some(VlcColorToken::LibraryAnnotationBackgroundColor);
        self.highlight_box.border_color = Some(VlcColorToken::AccentColor);
        self.unplayed_indicator_text_field.text_color = Some(VlcColorToken::AccentColor);

        self.prepare_for_reuse();
    }

    /// Port of `- (void)prepareForReuse`.
    pub fn prepare_for_reuse(&mut self) {
        self.play_instantly_button.hidden = true;
        self.add_to_play_queue_button.hidden = true;
        self.media_title_text_field.string_value.clear();
        self.media_image_view.image_id = None;
        self.annotation_text_field.hidden = true;
        self.secondary_info_text_field.string_value = format_time_seconds(0);
        self.secondary_info_text_field.hidden = true;
        self.unplayed_indicator_text_field.hidden = true;
        self.progress_indicator.hidden = true;
        self.highlight_box.hidden = true;
    }

    /// Port of `- (void)setSelected:(BOOL)selected`.
    pub fn set_selected(&mut self, selected: bool) {
        self.selected = selected;
        self.highlight_box.hidden = !selected;
    }

    /// Port of `- (void)rightMouseDown:(NSEvent *)event`.
    pub fn right_mouse_down(
        &mut self,
        event: &MouseEvent,
        delegate: Option<&mut dyn MediaItemContextMenuDelegate>,
    ) -> VlcResult<()> {
        self.open_context_menu(event, delegate)
    }

    /// Port of `- (void)openContextMenu:(NSEvent *)event`.
    ///
    /// Upstream asserts that subclasses override `openContextMenu:`.
    /// Without a subclass delegate, returns `VlcError::Unsupported`.
    pub fn open_context_menu(
        &mut self,
        event: &MouseEvent,
        delegate: Option<&mut dyn MediaItemContextMenuDelegate>,
    ) -> VlcResult<()> {
        match delegate {
            Some(handler) => handler.open_context_menu(event),
            None => Err(VlcError::Unsupported(
                "Subclasses must override openContextMenu:".to_string(),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestMenuDelegate {
        opened_at: Option<(f64, f64)>,
    }

    impl MediaItemContextMenuDelegate for TestMenuDelegate {
        fn open_context_menu(&mut self, event: &MouseEvent) -> VlcResult<()> {
            self.opened_at = Some((event.location_x, event.location_y));
            Ok(())
        }
    }

    #[test]
    fn init_and_awake_from_nib_configure_outlets_and_reuse_state() {
        let mut item = VlcMediaItemCollectionViewItem::new();
        assert_eq!(
            item.identifier,
            VLC_MEDIA_ITEM_COLLECTION_VIEW_ITEM_IDENTIFIER
        );
        assert!(item.nib_loaded);
        assert_eq!(
            item.nib_name.as_deref(),
            Some(VLC_MEDIA_ITEM_COLLECTION_VIEW_ITEM_NIB_NAME)
        );

        item.media_title_text_field.string_value = "Sample".to_string();
        item.media_image_view.image_id = Some("cover.png".to_string());
        item.awake_from_nib();

        assert_eq!(
            item.media_image_view.superview_corner_radius,
            Some(VLC_UI_UNITS_CORNER_RADIUS)
        );
        assert_eq!(
            item.play_instantly_button.bezel_style,
            BezelStyle::Glass
        );
        assert_eq!(
            item.play_instantly_button.border_shape,
            ControlBorderShape::Circle
        );
        assert_eq!(
            item.play_instantly_button.symbol_name.as_deref(),
            Some("play.fill")
        );
        assert_eq!(
            item.play_instantly_button.width_constraint,
            Some(LayoutConstraint::equal_to_constant(48.0))
        );
        assert_eq!(
            item.add_to_play_queue_button.border_shape,
            ControlBorderShape::Capsule
        );
        assert_eq!(
            item.add_to_play_queue_button.symbol_name.as_deref(),
            Some("ellipsis")
        );
        assert_eq!(
            item.tracking_views_to_hide,
            vec![
                TrackingViewTarget::PlayInstantlyButton,
                TrackingViewTarget::AddToPlayQueueButton,
            ]
        );
        assert_eq!(
            item.secondary_info_text_field.text_color,
            Some(VlcColorToken::LibrarySubtitleColor)
        );
        assert_eq!(
            item.highlight_box.border_color,
            Some(VlcColorToken::AccentColor)
        );
        // `awake_from_nib` ends with `prepare_for_reuse`.
        assert!(item.play_instantly_button.hidden);
        assert!(item.add_to_play_queue_button.hidden);
        assert!(item.media_title_text_field.string_value.is_empty());
        assert!(item.media_image_view.image_id.is_none());
        assert_eq!(item.secondary_info_text_field.string_value, "--:--");
        assert!(item.secondary_info_text_field.hidden);
        assert!(item.progress_indicator.hidden);
        assert!(item.highlight_box.hidden);
    }

    #[test]
    fn selection_toggles_highlight_box_visibility() {
        let mut item = VlcMediaItemCollectionViewItem::init_with_nib_name(Some("CustomNib"));
        assert!(!item.nib_loaded);
        item.prepare_for_reuse();
        assert!(item.highlight_box.hidden);

        item.set_selected(true);
        assert!(item.selected);
        assert!(!item.highlight_box.hidden);

        item.set_selected(false);
        assert!(!item.selected);
        assert!(item.highlight_box.hidden);
    }

    #[test]
    fn right_mouse_down_requires_subclass_delegate() {
        let mut item = VlcMediaItemCollectionViewItem::new();
        let event = MouseEvent {
            location_x: 12.5,
            location_y: 34.0,
            button_number: 1,
            modifier_flags: 0,
        };

        let err = item.right_mouse_down(&event, None).unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));

        let mut delegate = TestMenuDelegate { opened_at: None };
        item.right_mouse_down(&event, Some(&mut delegate))
            .expect("delegate should handle context menu");
        assert_eq!(delegate.opened_at, Some((12.5, 34.0)));
    }

    #[test]
    fn progress_bounds_and_time_formatting_match_upstream() {
        assert!(!should_display_progress(0.04));
        assert!(should_display_progress(
            VLC_MEDIA_ITEM_COLLECTION_VIEW_ITEM_MINIMAL_DISPLAYED_PROGRESS
        ));
        assert!(should_display_progress(
            VLC_MEDIA_ITEM_COLLECTION_VIEW_ITEM_MAXIMUM_DISPLAYED_PROGRESS
        ));
        assert!(!should_display_progress(0.96));
        assert!(!should_display_progress(f64::NAN));

        assert_eq!(format_time_seconds(0), "--:--");
        assert_eq!(format_time_seconds(65), "01:05");
        assert_eq!(format_time_seconds(3661), "1:01:01");
        assert_eq!(format_time_from_tick(vlc_tick_from_sec(125)), "02:05");
    }
}
