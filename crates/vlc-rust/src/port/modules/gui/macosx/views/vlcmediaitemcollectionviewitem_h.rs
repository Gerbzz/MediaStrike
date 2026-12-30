//! Pure-Rust port of `modules/gui/macosx/views/VLCMediaItemCollectionViewItem.h` from `videolan/vlc`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/views/VLCMediaItemCollectionViewItem.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne, Claudio Cambra
//! - License: GPL-2.0-or-later (compatible with upstream VLC macOS interface module)

use crate::prelude::*;

/// Reuse identifier corresponding to `VLCMediaItemCollectionViewItemIdentifier`.
pub const VLC_MEDIA_ITEM_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCMediaItemCollectionViewItemIdentifier";

/// Minimum playback progress fraction displayed by the collection item progress bar
/// (`VLCMediaItemCollectionViewItemMinimalDisplayedProgress`).
pub const VLC_MEDIA_ITEM_COLLECTION_VIEW_ITEM_MINIMAL_DISPLAYED_PROGRESS: f64 = 0.05;

/// Maximum playback progress fraction displayed by the collection item progress bar
/// (`VLCMediaItemCollectionViewItemMaximumDisplayedProgress`).
pub const VLC_MEDIA_ITEM_COLLECTION_VIEW_ITEM_MAXIMUM_DISPLAYED_PROGRESS: f64 = 0.95;

/// Pure-Rust representation of `NSTextField` outlet state used by collection view items.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TextField {
    pub string_value: String,
    pub hidden: bool,
    pub enabled: bool,
}

impl TextField {
    /// Creates a visible, enabled text field with an empty string.
    pub fn new() -> Self {
        Self {
            string_value: String::new(),
            hidden: false,
            enabled: true,
        }
    }

    /// Creates a hidden, enabled text field with an empty string.
    pub fn hidden() -> Self {
        Self {
            string_value: String::new(),
            hidden: true,
            enabled: true,
        }
    }
}

/// Pure-Rust representation of `NSButton` outlet state used for hover action buttons.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionButton {
    pub title: String,
    pub accessibility_description: Option<String>,
    pub hidden: bool,
    pub enabled: bool,
}

impl Default for ActionButton {
    fn default() -> Self {
        Self {
            title: String::new(),
            accessibility_description: None,
            hidden: true,
            enabled: true,
        }
    }
}

/// Pure-Rust representation of `NSBox` highlight state for item selection.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HighlightBox {
    pub hidden: bool,
    pub border_width: f64,
}

impl HighlightBox {
    /// Creates a hidden highlight box with a default 1.0 pt border width.
    pub fn new() -> Self {
        Self {
            hidden: true,
            border_width: 1.0,
        }
    }
}

/// Pure-Rust representation of an Auto Layout `NSLayoutConstraint`.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutConstraint {
    pub constant: f64,
    pub multiplier: f64,
    pub active: bool,
    pub priority: f32,
}

impl Default for LayoutConstraint {
    fn default() -> Self {
        Self {
            constant: 0.0,
            multiplier: 1.0,
            active: true,
            priority: 1000.0,
        }
    }
}

impl LayoutConstraint {
    /// Creates an active layout constraint with the given constant and multiplier.
    pub const fn with_multiplier(constant: f64, multiplier: f64) -> Self {
        Self {
            constant,
            multiplier,
            active: true,
            priority: 1000.0,
        }
    }
}

/// Forward-declared artwork image view (`@class VLCImageView`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcImageView {
    pub image_data: Option<Vec<u8>>,
    pub image_name: Option<String>,
    pub hidden: bool,
}

impl VlcImageView {
    /// Clears the displayed image (`image = nil`).
    pub fn clear(&mut self) {
        self.image_data = None;
        self.image_name = None;
    }

    /// Returns `true` when either raw image bytes or a named image asset is attached.
    pub fn has_image(&self) -> bool {
        self.image_data.is_some() || self.image_name.is_some()
    }
}

/// Forward-declared linear progress overlay (`@class VLCLinearProgressIndicator`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLinearProgressIndicator {
    pub progress: f64,
    pub hidden: bool,
}

impl Default for VlcLinearProgressIndicator {
    fn default() -> Self {
        Self {
            progress: 0.0,
            hidden: true,
        }
    }
}

impl VlcLinearProgressIndicator {
    /// Sets a normalized progress value clamped to `[0.0, 1.0]`.
    pub fn set_progress_clamped(&mut self, value: f64) -> VlcResult<()> {
        if !value.is_finite() {
            return Err(VlcError::InvalidArg(
                "progress value must be finite".to_string(),
            ));
        }
        self.progress = value.clamp(0.0, 1.0);
        Ok(())
    }
}

/// Pure-Rust representation of `VLCMediaItemCollectionViewItem : NSCollectionViewItem`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaItemCollectionViewItem {
    /// Whether clicking an already-selected item deselects it (`deselectWhenClickedIfSelected`).
    pub deselect_when_clicked_if_selected: bool,
    /// Selection state inherited from `NSCollectionViewItem`.
    pub selected: bool,

    /// Primary media title field (`mediaTitleTextField`).
    pub media_title_text_field: TextField,
    /// Annotation badge field (`annotationTextField`).
    pub annotation_text_field: TextField,
    /// Unplayed badge indicator field (`unplayedIndicatorTextField`).
    pub unplayed_indicator_text_field: TextField,
    /// Secondary metadata / duration field (`secondaryInfoTextField`).
    pub secondary_info_text_field: TextField,
    /// Artwork view (`mediaImageView`).
    pub media_image_view: VlcImageView,
    /// Hover button to immediately start playback (`playInstantlyButton`).
    pub play_instantly_button: ActionButton,
    /// Hover button to enqueue the media item (`addToPlayQueueButton`).
    pub add_to_play_queue_button: ActionButton,
    /// Playback progress bar overlay (`progressIndicator`).
    pub progress_indicator: VlcLinearProgressIndicator,
    /// Selection highlight box (`highlightBox`).
    pub highlight_box: HighlightBox,

    /// Aspect ratio constraint for `mediaImageView` (`imageViewAspectRatioConstraint`).
    pub image_view_aspect_ratio_constraint: LayoutConstraint,
    /// Trailing title text constraint (`trailingTitleTextToTrailingSuperviewConstraint`).
    pub trailing_title_text_to_trailing_superview_constraint: LayoutConstraint,
    /// Trailing unplayed indicator constraint (`trailingUnplayedIndicatorToTrailingSuperviewConstraint`).
    pub trailing_unplayed_indicator_to_trailing_superview_constraint: LayoutConstraint,
    /// Secondary text constraint pinned to unplayed indicator (`trailingSecondaryTextToLeadingUnplayedIndicatorConstraint`).
    pub trailing_secondary_text_to_leading_unplayed_indicator_constraint: LayoutConstraint,
    /// Secondary text constraint pinned to superview (`trailingSecondaryTextToTrailingSuperviewConstraint`).
    pub trailing_secondary_text_to_trailing_superview_constraint: LayoutConstraint,
}

impl Default for VlcMediaItemCollectionViewItem {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcMediaItemCollectionViewItem {
    /// Creates a new `VlcMediaItemCollectionViewItem` initialized in its reusable state.
    pub fn new() -> Self {
        let mut item = Self {
            deselect_when_clicked_if_selected: false,
            selected: false,
            media_title_text_field: TextField::new(),
            annotation_text_field: TextField::hidden(),
            unplayed_indicator_text_field: TextField::hidden(),
            secondary_info_text_field: TextField::hidden(),
            media_image_view: VlcImageView::default(),
            play_instantly_button: ActionButton::default(),
            add_to_play_queue_button: ActionButton::default(),
            progress_indicator: VlcLinearProgressIndicator::default(),
            highlight_box: HighlightBox::new(),
            image_view_aspect_ratio_constraint: LayoutConstraint::with_multiplier(0.0, 1.0),
            trailing_title_text_to_trailing_superview_constraint: LayoutConstraint::default(),
            trailing_unplayed_indicator_to_trailing_superview_constraint:
                LayoutConstraint::default(),
            trailing_secondary_text_to_leading_unplayed_indicator_constraint: LayoutConstraint {
                active: false,
                ..LayoutConstraint::default()
            },
            trailing_secondary_text_to_trailing_superview_constraint: LayoutConstraint::default(),
        };
        item.prepare_for_reuse();
        item
    }

    /// Returns the collection view item reuse identifier.
    pub const fn identifier() -> &'static str {
        VLC_MEDIA_ITEM_COLLECTION_VIEW_ITEM_IDENTIFIER
    }

    /// Resets transient view state before the item is reused in a collection view.
    pub fn prepare_for_reuse(&mut self) {
        self.selected = false;
        self.play_instantly_button.hidden = true;
        self.add_to_play_queue_button.hidden = true;
        self.media_title_text_field.string_value.clear();
        self.media_image_view.clear();
        self.annotation_text_field.string_value.clear();
        self.annotation_text_field.hidden = true;
        self.secondary_info_text_field.string_value.clear();
        self.secondary_info_text_field.hidden = true;
        self.unplayed_indicator_text_field.hidden = true;
        self.progress_indicator.progress = 0.0;
        self.progress_indicator.hidden = true;
        self.highlight_box.hidden = true;
        self.trailing_secondary_text_to_leading_unplayed_indicator_constraint
            .active = false;
        self.trailing_secondary_text_to_trailing_superview_constraint
            .active = true;
    }

    /// Updates selection state and synchronizes `highlight_box` visibility.
    pub fn set_selected(&mut self, selected: bool) {
        self.selected = selected;
        self.highlight_box.hidden = !selected;
    }

    /// Applies click selection logic honoring `deselect_when_clicked_if_selected`.
    pub fn handle_click(&mut self) -> bool {
        if self.selected && self.deselect_when_clicked_if_selected {
            self.set_selected(false);
        } else {
            self.set_selected(true);
        }
        self.selected
    }

    /// Returns `true` if `progress` lies within the displayed threshold bounds
    /// `[VLC_MEDIA_ITEM_COLLECTION_VIEW_ITEM_MINIMAL_DISPLAYED_PROGRESS, VLC_MEDIA_ITEM_COLLECTION_VIEW_ITEM_MAXIMUM_DISPLAYED_PROGRESS]`.
    pub fn should_display_progress(progress: f64) -> bool {
        progress.is_finite()
            && (VLC_MEDIA_ITEM_COLLECTION_VIEW_ITEM_MINIMAL_DISPLAYED_PROGRESS
                ..=VLC_MEDIA_ITEM_COLLECTION_VIEW_ITEM_MAXIMUM_DISPLAYED_PROGRESS)
                .contains(&progress)
    }

    /// Updates the progress indicator value and hides it outside displayable thresholds.
    pub fn set_displayed_progress(&mut self, progress: f64) -> VlcResult<()> {
        self.progress_indicator.set_progress_clamped(progress)?;
        self.progress_indicator.hidden = !Self::should_display_progress(self.progress_indicator.progress);
        Ok(())
    }

    /// Toggles the unplayed indicator and switches the trailing constraint on `secondary_info_text_field`.
    pub fn set_unplayed_indicator_visible(&mut self, visible: bool) {
        self.unplayed_indicator_text_field.hidden = !visible;
        self.trailing_secondary_text_to_leading_unplayed_indicator_constraint
            .active = visible;
        self.trailing_secondary_text_to_trailing_superview_constraint
            .active = !visible;
    }

    /// Updates the image view aspect ratio constraint multiplier after validating positivity.
    pub fn set_image_aspect_ratio(&mut self, aspect_ratio: f64) -> VlcResult<()> {
        if !aspect_ratio.is_finite() || aspect_ratio <= 0.0 {
            return Err(VlcError::InvalidArg(
                "aspect ratio must be finite and greater than zero".to_string(),
            ));
        }
        self.image_view_aspect_ratio_constraint.multiplier = aspect_ratio;
        Ok(())
    }

    /// Populates title, annotation, and secondary duration text from `VlcMeta` and `VlcTick`.
    pub fn apply_metadata(&mut self, meta: &VlcMeta, duration: VlcTick) {
        if let Some(title) = meta.get("title") {
            self.media_title_text_field.string_value = title.to_string();
        }
        if let Some(annotation) = meta.get("annotation") {
            self.annotation_text_field.string_value = annotation.to_string();
            self.annotation_text_field.hidden = annotation.is_empty();
        }
        if duration > VLC_TICK_INVALID {
            let total_secs = sec_from_vlc_tick(duration).max(0);
            let mins = total_secs / 60;
            let secs = total_secs % 60;
            self.secondary_info_text_field.string_value = format!("{mins}:{secs:02}");
            self.secondary_info_text_field.hidden = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_upstream_definitions() {
        assert_eq!(
            VLC_MEDIA_ITEM_COLLECTION_VIEW_ITEM_IDENTIFIER,
            "VLCMediaItemCollectionViewItemIdentifier"
        );
        assert_eq!(VlcMediaItemCollectionViewItem::identifier(), VLC_MEDIA_ITEM_COLLECTION_VIEW_ITEM_IDENTIFIER);
        assert!((VLC_MEDIA_ITEM_COLLECTION_VIEW_ITEM_MINIMAL_DISPLAYED_PROGRESS - 0.05).abs() < f64::EPSILON);
        assert!((VLC_MEDIA_ITEM_COLLECTION_VIEW_ITEM_MAXIMUM_DISPLAYED_PROGRESS - 0.95).abs() < f64::EPSILON);
    }

    #[test]
    fn selection_and_prepare_for_reuse_manage_visibility() {
        let mut item = VlcMediaItemCollectionViewItem::new();
        assert!(!item.selected);
        assert!(item.highlight_box.hidden);

        item.deselect_when_clicked_if_selected = true;
        assert!(item.handle_click());
        assert!(!item.highlight_box.hidden);

        assert!(!item.handle_click());
        assert!(item.highlight_box.hidden);

        item.set_selected(true);
        item.media_title_text_field.string_value = "Big Buck Bunny".to_string();
        item.media_image_view.image_name = Some("thumb".to_string());
        item.play_instantly_button.hidden = false;
        item.prepare_for_reuse();

        assert!(!item.selected);
        assert!(item.highlight_box.hidden);
        assert!(item.play_instantly_button.hidden);
        assert!(item.media_title_text_field.string_value.is_empty());
        assert!(!item.media_image_view.has_image());
    }

    #[test]
    fn progress_thresholds_and_unplayed_constraints_update_consistently() {
        let mut item = VlcMediaItemCollectionViewItem::new();

        item.set_displayed_progress(0.02).expect("finite progress");
        assert!(item.progress_indicator.hidden);

        item.set_displayed_progress(0.50).expect("finite progress");
        assert!(!item.progress_indicator.hidden);
        assert!((item.progress_indicator.progress - 0.50).abs() < f64::EPSILON);

        item.set_displayed_progress(0.98).expect("finite progress");
        assert!(item.progress_indicator.hidden);

        assert!(item.set_displayed_progress(f64::NAN).is_err());

        item.set_unplayed_indicator_visible(true);
        assert!(!item.unplayed_indicator_text_field.hidden);
        assert!(
            item.trailing_secondary_text_to_leading_unplayed_indicator_constraint
                .active
        );
        assert!(
            !item.trailing_secondary_text_to_trailing_superview_constraint
                .active
        );

        item.set_unplayed_indicator_visible(false);
        assert!(item.unplayed_indicator_text_field.hidden);
        assert!(
            !item.trailing_secondary_text_to_leading_unplayed_indicator_constraint
                .active
        );
        assert!(
            item.trailing_secondary_text_to_trailing_superview_constraint
                .active
        );
    }

    #[test]
    fn aspect_ratio_validation_and_metadata_application() {
        let mut item = VlcMediaItemCollectionViewItem::new();
        assert!(item.set_image_aspect_ratio(0.0).is_err());
        assert!(item.set_image_aspect_ratio(-1.5).is_err());
        assert!(item.set_image_aspect_ratio(f64::INFINITY).is_err());
        item.set_image_aspect_ratio(16.0 / 9.0)
            .expect("positive aspect ratio");
        assert!((item.image_view_aspect_ratio_constraint.multiplier - (16.0 / 9.0)).abs() < 1e-12);

        let mut meta = VlcMeta::new();
        meta.set("title", "Test Clip");
        meta.set("annotation", "HD");
        item.apply_metadata(&meta, vlc_tick_from_sec(125));
        assert_eq!(item.media_title_text_field.string_value, "Test Clip");
        assert_eq!(item.annotation_text_field.string_value, "HD");
        assert!(!item.annotation_text_field.hidden);
        assert_eq!(item.secondary_info_text_field.string_value, "2:05");
        assert!(!item.secondary_info_text_field.hidden);
    }
}
