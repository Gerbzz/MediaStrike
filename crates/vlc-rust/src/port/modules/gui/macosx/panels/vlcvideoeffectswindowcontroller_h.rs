//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/panels/VLCVideoEffectsWindowController.h`.
//!
//! Upstream source: `modules/gui/macosx/panels/VLCVideoEffectsWindowController.h`
//! Copyright (C) 2011-2019 VLC authors and VideoLAN
//! Authors: Felix Paul Kühne <fkuehne # videolan dot org>
//!          David Fuhrmann <dfuhrmann # videolan dot org>
//!
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (GPL-2.0-or-later), and compatible with MediaStrike's LGPL-2.1-or-later /
//! GPL-2.0-or-later VLC port provenance.

use std::collections::{BTreeMap, BTreeSet};

use crate::prelude::*;

/// Forward-declared dialog controller from `@class VLCPopupPanelController;`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VLCPopupPanelController {
    pub title: String,
    pub subtitle: String,
    pub ok_button_title: String,
    pub cancel_button_title: String,
    pub items: Vec<String>,
    pub selected_index: usize,
}

/// Forward-declared dialog controller from `@class VLCTextfieldPanelController;`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VLCTextfieldPanelController {
    pub title: String,
    pub subtitle: String,
    pub ok_button_title: String,
    pub cancel_button_title: String,
    pub text_value: String,
}

/// Pure-Rust representation of an AppKit `NSButton` (push button or checkbox).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NsButton {
    pub state: bool,
    pub title: String,
    pub enabled: bool,
    pub tool_tip: String,
    pub accessibility_label: String,
}

impl NsButton {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            state: false,
            title: title.into(),
            enabled: true,
            tool_tip: String::new(),
            accessibility_label: String::new(),
        }
    }
}

/// Pure-Rust representation of an AppKit `NSTextField` (label or editable input).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NsTextField {
    pub string_value: String,
    pub int_value: i32,
    pub enabled: bool,
}

impl NsTextField {
    pub fn label(text: impl Into<String>) -> Self {
        Self {
            string_value: text.into(),
            int_value: 0,
            enabled: true,
        }
    }

    pub fn with_int(value: i32) -> Self {
        Self {
            string_value: value.to_string(),
            int_value: value,
            enabled: true,
        }
    }

    pub fn with_text(text: impl Into<String>) -> Self {
        let s = text.into();
        let parsed = s.trim().parse::<i32>().unwrap_or(0);
        Self {
            string_value: s,
            int_value: parsed,
            enabled: true,
        }
    }

    pub fn set_int_value(&mut self, value: i32) {
        self.int_value = value;
        self.string_value = value.to_string();
    }

    pub fn set_string_value(&mut self, value: impl Into<String>) {
        let s = value.into();
        if let Ok(parsed) = s.trim().parse::<i32>() {
            self.int_value = parsed;
        }
        self.string_value = s;
    }
}

/// Pure-Rust representation of an AppKit `NSSlider`.
#[derive(Debug, Clone, PartialEq)]
pub struct NsSlider {
    pub float_value: f32,
    pub int_value: i32,
    pub enabled: bool,
    pub tool_tip: String,
}

impl Default for NsSlider {
    fn default() -> Self {
        Self {
            float_value: 0.0,
            int_value: 0,
            enabled: true,
            tool_tip: String::new(),
        }
    }
}

impl NsSlider {
    pub fn with_float(value: f32) -> Self {
        Self {
            float_value: value,
            int_value: value.round() as i32,
            enabled: true,
            tool_tip: format!("{value:.3}"),
        }
    }

    pub fn with_int(value: i32) -> Self {
        Self {
            float_value: value as f32,
            int_value: value,
            enabled: true,
            tool_tip: value.to_string(),
        }
    }

    pub fn set_float_value(&mut self, value: f32) {
        self.float_value = value;
        self.int_value = value.round() as i32;
    }

    pub fn set_int_value(&mut self, value: i32) {
        self.int_value = value;
        self.float_value = value as f32;
    }
}

/// Pure-Rust representation of an AppKit `NSStepper`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NsStepper {
    pub int_value: i32,
    pub enabled: bool,
}

impl NsStepper {
    pub fn with_int(value: i32) -> Self {
        Self {
            int_value: value,
            enabled: true,
        }
    }
}

/// Item stored inside an `NsPopUpButton`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NsMenuItem {
    pub title: String,
    pub represented_object: Option<String>,
    pub tag: i64,
}

impl NsMenuItem {
    pub fn new(title: impl Into<String>, represented_object: Option<&str>, tag: i64) -> Self {
        Self {
            title: title.into(),
            represented_object: represented_object.map(str::to_owned),
            tag,
        }
    }
}

/// Pure-Rust representation of an AppKit `NSPopUpButton`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NsPopUpButton {
    pub items: Vec<NsMenuItem>,
    pub selected_index: usize,
    pub enabled: bool,
}

impl NsPopUpButton {
    pub fn new(items: Vec<NsMenuItem>) -> Self {
        Self {
            items,
            selected_index: 0,
            enabled: true,
        }
    }

    pub fn selected_item(&self) -> Option<&NsMenuItem> {
        self.items.get(self.selected_index)
    }

    pub fn select_item_with_tag(&mut self, tag: i64) -> bool {
        if let Some(idx) = self.items.iter().position(|item| item.tag == tag) {
            self.selected_index = idx;
            true
        } else {
            false
        }
    }

    pub fn select_item_with_represented_object(&mut self, obj: &str) -> bool {
        if let Some(idx) = self
            .items
            .iter()
            .position(|item| item.represented_object.as_deref() == Some(obj))
        {
            self.selected_index = idx;
            true
        } else {
            false
        }
    }
}

/// Pure-Rust representation of an AppKit `NSSegmentedControl`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NsSegmentedControl {
    pub labels: Vec<String>,
    pub selected_segment: usize,
    pub enabled: bool,
}

impl NsSegmentedControl {
    pub fn new(labels: Vec<String>) -> Self {
        Self {
            labels,
            selected_segment: 0,
            enabled: true,
        }
    }
}

/// Identifies the Cocoa sender widget passed to an `IBAction` method.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VideoEffectsActionSender {
    Generic,
    AdjustResetButton,
    AdjustBrightnessSlider,
    AdjustContrastSlider,
    AdjustGammaSlider,
    AdjustHueSlider,
    AdjustSaturationSlider,
    CropTopTextField,
    CropTopStepper,
    CropBottomTextField,
    CropBottomStepper,
    CropLeftTextField,
    CropLeftStepper,
    CropRightTextField,
    CropRightStepper,
    PuzzleRowsTextField,
    PuzzleRowsStepper,
    PuzzleColumnsTextField,
    PuzzleColumnsStepper,
    WallRowsTextField,
    WallRowsStepper,
    WallColumnsTextField,
    WallColumnsStepper,
    ThresholdColorTextField,
    ThresholdSaturationSlider,
    ThresholdSimilaritySlider,
    GradientModePopup,
    GradientColorCheckbox,
    GradientCartoonCheckbox,
    AddTextTextTextField,
    AddTextPositionPopup,
    AddLogoLogoTextField,
    AddLogoPositionPopup,
    AddLogoTransparencySlider,
}

/// Pure-Rust interface contract mirroring `@interface VLCVideoEffectsWindowController : NSWindowController`.
pub trait VideoEffectsWindowControllerActions {
    fn toggle_window(&mut self, sender: Option<VideoEffectsActionSender>);
    fn profile_selector_action(&mut self, sender: Option<VideoEffectsActionSender>) -> VlcResult<()>;
    fn apply_profile_checkbox_changed(&mut self, sender: Option<VideoEffectsActionSender>);

    fn enable_adjust(&mut self, sender: Option<VideoEffectsActionSender>);
    fn adjust_slider_changed(&mut self, sender: VideoEffectsActionSender) -> VlcResult<()>;
    fn enable_sharpen(&mut self, sender: Option<VideoEffectsActionSender>);
    fn sharpen_slider_changed(&mut self, sender: Option<VideoEffectsActionSender>);
    fn enable_banding(&mut self, sender: Option<VideoEffectsActionSender>);
    fn banding_slider_changed(&mut self, sender: Option<VideoEffectsActionSender>);
    fn enable_grain(&mut self, sender: Option<VideoEffectsActionSender>);
    fn grain_slider_changed(&mut self, sender: Option<VideoEffectsActionSender>);

    fn crop_object_changed(&mut self, sender: Option<VideoEffectsActionSender>);

    fn enable_transform(&mut self, sender: Option<VideoEffectsActionSender>);
    fn transform_modifier_changed(&mut self, sender: Option<VideoEffectsActionSender>);
    fn enable_zoom(&mut self, sender: Option<VideoEffectsActionSender>);
    fn enable_puzzle(&mut self, sender: Option<VideoEffectsActionSender>);
    fn puzzle_modifier_changed(&mut self, sender: Option<VideoEffectsActionSender>);
    fn enable_clone(&mut self, sender: Option<VideoEffectsActionSender>);
    fn clone_modifier_changed(&mut self, sender: Option<VideoEffectsActionSender>);
    fn enable_wall(&mut self, sender: Option<VideoEffectsActionSender>);
    fn wall_modifier_changed(&mut self, sender: Option<VideoEffectsActionSender>);

    fn enable_threshold(&mut self, sender: Option<VideoEffectsActionSender>);
    fn threshold_modifier_changed(&mut self, sender: Option<VideoEffectsActionSender>);
    fn enable_sepia(&mut self, sender: Option<VideoEffectsActionSender>);
    fn sepia_modifier_changed(&mut self, sender: Option<VideoEffectsActionSender>);
    fn enable_gradient(&mut self, sender: Option<VideoEffectsActionSender>);
    fn gradient_modifier_changed(&mut self, sender: Option<VideoEffectsActionSender>);
    fn enable_extract(&mut self, sender: Option<VideoEffectsActionSender>);
    fn extract_modifier_changed(&mut self, sender: Option<VideoEffectsActionSender>);
    fn enable_invert(&mut self, sender: Option<VideoEffectsActionSender>);
    fn enable_posterize(&mut self, sender: Option<VideoEffectsActionSender>);
    fn posterize_modifier_changed(&mut self, sender: Option<VideoEffectsActionSender>);
    fn enable_blur(&mut self, sender: Option<VideoEffectsActionSender>);
    fn blur_modifier_changed(&mut self, sender: Option<VideoEffectsActionSender>);
    fn enable_motion_detect(&mut self, sender: Option<VideoEffectsActionSender>);
    fn enable_water_effect(&mut self, sender: Option<VideoEffectsActionSender>);
    fn enable_waves(&mut self, sender: Option<VideoEffectsActionSender>);
    fn enable_psychedelic(&mut self, sender: Option<VideoEffectsActionSender>);

    fn enable_add_text(&mut self, sender: Option<VideoEffectsActionSender>);
    fn add_text_modifier_changed(&mut self, sender: Option<VideoEffectsActionSender>);
    fn enable_add_logo(&mut self, sender: Option<VideoEffectsActionSender>);
    fn add_logo_modifier_changed(&mut self, sender: Option<VideoEffectsActionSender>);
    fn enable_anaglyph(&mut self, sender: Option<VideoEffectsActionSender>);
}

/// Pure-Rust port of `@interface VLCVideoEffectsWindowController : NSWindowController`
/// declared in `modules/gui/macosx/panels/VLCVideoEffectsWindowController.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCVideoEffectsWindowController {
    /* generic */
    /// `@property (readwrite, weak) IBOutlet NSSegmentedControl *segmentView;`
    pub segment_view: NsSegmentedControl,
    /// `@property (readwrite, weak) IBOutlet NSPopUpButton *profilePopup;`
    pub profile_popup: NsPopUpButton,
    /// `@property (readwrite, weak) IBOutlet NSButton *applyProfileCheckbox;`
    pub apply_profile_checkbox: NsButton,

    /* basic */
    /// `@property (readwrite, weak) IBOutlet NSButton *adjustCheckbox;`
    pub adjust_checkbox: NsButton,
    /// `@property (readwrite, weak) IBOutlet NSTextField *adjustHueLabel;`
    pub adjust_hue_label: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSSlider *adjustHueSlider;`
    pub adjust_hue_slider: NsSlider,
    /// `@property (readwrite, weak) IBOutlet NSTextField *adjustContrastLabel;`
    pub adjust_contrast_label: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSSlider *adjustContrastSlider;`
    pub adjust_contrast_slider: NsSlider,
    /// `@property (readwrite, weak) IBOutlet NSTextField *adjustBrightnessLabel;`
    pub adjust_brightness_label: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSSlider *adjustBrightnessSlider;`
    pub adjust_brightness_slider: NsSlider,
    /// `@property (readwrite, weak) IBOutlet NSTextField *adjustSaturationLabel;`
    pub adjust_saturation_label: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSSlider *adjustSaturationSlider;`
    pub adjust_saturation_slider: NsSlider,
    /// `@property (readwrite, weak) IBOutlet NSTextField *adjustGammaLabel;`
    pub adjust_gamma_label: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSSlider *adjustGammaSlider;`
    pub adjust_gamma_slider: NsSlider,
    /// `@property (readwrite, weak) IBOutlet NSButton *adjustResetButton;`
    pub adjust_reset_button: NsButton,
    /// `@property (readwrite, weak) IBOutlet NSButton *sharpenCheckbox;`
    pub sharpen_checkbox: NsButton,
    /// `@property (readwrite, weak) IBOutlet NSTextField *sharpenLabel;`
    pub sharpen_label: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSSlider *sharpenSlider;`
    pub sharpen_slider: NsSlider,
    /// `@property (readwrite, weak) IBOutlet NSButton *bandingCheckbox;`
    pub banding_checkbox: NsButton,
    /// `@property (readwrite, weak) IBOutlet NSTextField *bandingLabel;`
    pub banding_label: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSSlider *bandingSlider;`
    pub banding_slider: NsSlider,
    /// `@property (readwrite, weak) IBOutlet NSButton *grainCheckbox;`
    pub grain_checkbox: NsButton,
    /// `@property (readwrite, weak) IBOutlet NSSlider *grainSlider;`
    pub grain_slider: NsSlider,
    /// `@property (readwrite, weak) IBOutlet NSTextField *grainLabel;`
    pub grain_label: NsTextField,

    /* crop */
    /// `@property (readwrite, weak) IBOutlet NSTextField *cropTopLabel;`
    pub crop_top_label: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSTextField *cropTopTextField;`
    pub crop_top_text_field: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSStepper *cropTopStepper;`
    pub crop_top_stepper: NsStepper,
    /// `@property (readwrite, weak) IBOutlet NSTextField *cropLeftLabel;`
    pub crop_left_label: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSTextField *cropLeftTextField;`
    pub crop_left_text_field: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSStepper *cropLeftStepper;`
    pub crop_left_stepper: NsStepper,
    /// `@property (readwrite, weak) IBOutlet NSTextField *cropRightLabel;`
    pub crop_right_label: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSTextField *cropRightTextField;`
    pub crop_right_text_field: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSStepper *cropRightStepper;`
    pub crop_right_stepper: NsStepper,
    /// `@property (readwrite, weak) IBOutlet NSTextField *cropBottomLabel;`
    pub crop_bottom_label: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSTextField *cropBottomTextField;`
    pub crop_bottom_text_field: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSStepper *cropBottomStepper;`
    pub crop_bottom_stepper: NsStepper,
    /// `@property (readwrite, weak) IBOutlet NSButton *cropSyncTopBottomCheckbox;`
    pub crop_sync_top_bottom_checkbox: NsButton,
    /// `@property (readwrite, weak) IBOutlet NSButton *cropSyncLeftRightCheckbox;`
    pub crop_sync_left_right_checkbox: NsButton,

    /* geometry */
    /// `@property (readwrite, weak) IBOutlet NSButton *transformCheckbox;`
    pub transform_checkbox: NsButton,
    /// `@property (readwrite, weak) IBOutlet NSPopUpButton *transformPopup;`
    pub transform_popup: NsPopUpButton,
    /// `@property (readwrite, weak) IBOutlet NSButton *zoomCheckbox;`
    pub zoom_checkbox: NsButton,
    /// `@property (readwrite, weak) IBOutlet NSButton *puzzleCheckbox;`
    pub puzzle_checkbox: NsButton,
    /// `@property (readwrite, weak) IBOutlet NSTextField *puzzleRowsLabel;`
    pub puzzle_rows_label: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSTextField *puzzleRowsTextField;`
    pub puzzle_rows_text_field: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSStepper *puzzleRowsStepper;`
    pub puzzle_rows_stepper: NsStepper,
    /// `@property (readwrite, weak) IBOutlet NSTextField *puzzleColumnsLabel;`
    pub puzzle_columns_label: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSTextField *puzzleColumnsTextField;`
    pub puzzle_columns_text_field: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSStepper *puzzleColumnsStepper;`
    pub puzzle_columns_stepper: NsStepper,
    /// `@property (readwrite, weak) IBOutlet NSButton *cloneCheckbox;`
    pub clone_checkbox: NsButton,
    /// `@property (readwrite, weak) IBOutlet NSTextField *cloneNumberTextField;`
    pub clone_number_text_field: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSStepper *cloneNumberStepper;`
    pub clone_number_stepper: NsStepper,
    /// `@property (readwrite, weak) IBOutlet NSTextField *cloneNumberLabel;`
    pub clone_number_label: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSButton *wallCheckbox;`
    pub wall_checkbox: NsButton,
    /// `@property (readwrite, weak) IBOutlet NSTextField *wallNumbersOfRowsTextField;`
    pub wall_numbers_of_rows_text_field: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSStepper *wallNumbersOfRowsStepper;`
    pub wall_numbers_of_rows_stepper: NsStepper,
    /// `@property (readwrite, weak) IBOutlet NSTextField *wallNumbersOfRowsLabel;`
    pub wall_numbers_of_rows_label: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSTextField *wallNumberOfColumnsTextField;`
    pub wall_number_of_columns_text_field: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSStepper *wallNumberOfColumnsStepper;`
    pub wall_number_of_columns_stepper: NsStepper,
    /// `@property (readwrite, weak) IBOutlet NSTextField *wallNumberOfColumnsLabel;`
    pub wall_number_of_columns_label: NsTextField,

    /* color */
    /// `@property (readwrite, weak) IBOutlet NSButton *thresholdCheckbox;`
    pub threshold_checkbox: NsButton,
    /// `@property (readwrite, weak) IBOutlet NSTextField *thresholdColorLabel;`
    pub threshold_color_label: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSTextField *thresholdColorTextField;`
    pub threshold_color_text_field: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSTextField *thresholdSaturationLabel;`
    pub threshold_saturation_label: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSSlider *thresholdSaturationSlider;`
    pub threshold_saturation_slider: NsSlider,
    /// `@property (readwrite, weak) IBOutlet NSTextField *thresholdSimilarityLabel;`
    pub threshold_similarity_label: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSSlider *thresholdSimilaritySlider;`
    pub threshold_similarity_slider: NsSlider,
    /// `@property (readwrite, weak) IBOutlet NSButton *sepiaCheckbox;`
    pub sepia_checkbox: NsButton,
    /// `@property (readwrite, weak) IBOutlet NSTextField *sepiaLabel;`
    pub sepia_label: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSTextField *sepiaTextField;`
    pub sepia_text_field: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSStepper *sepiaStepper;`
    pub sepia_stepper: NsStepper,
    /// `@property (readwrite, weak) IBOutlet NSButton *gradientCheckbox;`
    pub gradient_checkbox: NsButton,
    /// `@property (readwrite, weak) IBOutlet NSTextField *gradientModeLabel;`
    pub gradient_mode_label: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSPopUpButton *gradientModePopup;`
    pub gradient_mode_popup: NsPopUpButton,
    /// `@property (readwrite, weak) IBOutlet NSButton *gradientColorCheckbox;`
    pub gradient_color_checkbox: NsButton,
    /// `@property (readwrite, weak) IBOutlet NSButton *gradientCartoonCheckbox;`
    pub gradient_cartoon_checkbox: NsButton,
    /// `@property (readwrite, weak) IBOutlet NSButton *extractCheckbox;`
    pub extract_checkbox: NsButton,
    /// `@property (readwrite, weak) IBOutlet NSTextField *extractLabel;`
    pub extract_label: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSTextField *extractTextField;`
    pub extract_text_field: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSButton *invertCheckbox;`
    pub invert_checkbox: NsButton,
    /// `@property (readwrite, weak) IBOutlet NSButton *posterizeCheckbox;`
    pub posterize_checkbox: NsButton,
    /// `@property (readwrite, weak) IBOutlet NSTextField *posterizeLabel;`
    pub posterize_label: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSTextField *posterizeTextField;`
    pub posterize_text_field: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSStepper *posterizeStepper;`
    pub posterize_stepper: NsStepper,
    /// `@property (readwrite, weak) IBOutlet NSButton *blurCheckbox;`
    pub blur_checkbox: NsButton,
    /// `@property (readwrite, weak) IBOutlet NSSlider *blurSlider;`
    pub blur_slider: NsSlider,
    /// `@property (readwrite, weak) IBOutlet NSTextField *blurLabel;`
    pub blur_label: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSButton *motiondetectCheckbox;`
    pub motiondetect_checkbox: NsButton,
    /// `@property (readwrite, weak) IBOutlet NSButton *watereffectCheckbox;`
    pub watereffect_checkbox: NsButton,
    /// `@property (readwrite, weak) IBOutlet NSButton *wavesCheckbox;`
    pub waves_checkbox: NsButton,
    /// `@property (readwrite, weak) IBOutlet NSButton *psychedelicCheckbox;`
    pub psychedelic_checkbox: NsButton,

    /* misc */
    /// `@property (readwrite, weak) IBOutlet NSButton *addTextCheckbox;`
    pub add_text_checkbox: NsButton,
    /// `@property (readwrite, weak) IBOutlet NSTextField *addTextTextTextField;`
    pub add_text_text_text_field: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSTextField *addTextTextLabel;`
    pub add_text_text_label: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSTextField *addTextPositionLabel;`
    pub add_text_position_label: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSPopUpButton *addTextPositionPopup;`
    pub add_text_position_popup: NsPopUpButton,
    /// `@property (readwrite, weak) IBOutlet NSButton *addLogoCheckbox;`
    pub add_logo_checkbox: NsButton,
    /// `@property (readwrite, weak) IBOutlet NSTextField *addLogoLogoLabel;`
    pub add_logo_logo_label: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSTextField *addLogoLogoTextField;`
    pub add_logo_logo_text_field: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSTextField *addLogoPositionLabel;`
    pub add_logo_position_label: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSPopUpButton *addLogoPositionPopup;`
    pub add_logo_position_popup: NsPopUpButton,
    /// `@property (readwrite, weak) IBOutlet NSTextField *addLogoTransparencyLabel;`
    pub add_logo_transparency_label: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSSlider *addLogoTransparencySlider;`
    pub add_logo_transparency_slider: NsSlider,
    /// `@property (readwrite, weak) IBOutlet NSButton *anaglyphCheckbox;`
    pub anaglyph_checkbox: NsButton,

    /* text field / stepper binding values */
    crop_left_value: i32,
    crop_top_value: i32,
    crop_right_value: i32,
    crop_bottom_value: i32,
    puzzle_rows_value: i32,
    puzzle_columns_value: i32,
    wall_rows_value: i32,
    wall_columns_value: i32,
    clone_value: i32,
    sepia_value: i32,
    posterize_value: i32,

    /* internal controller state mirroring NSWindowController / vout filters */
    window_visible: bool,
    selected_profile_index: usize,
    apply_profile_on_startup: bool,
    active_video_filters: BTreeSet<String>,
    active_sub_sources: BTreeSet<String>,
    active_video_splitters: BTreeSet<String>,
    filter_properties: BTreeMap<(String, String), VlcValue>,
    vout_variables: BTreeMap<String, VlcValue>,
}

/// Idiomatic snake/Camel alias matching sibling macOS controller ports.
#[allow(non_camel_case_types)]
pub type VlcVideoEffectsWindowController = VLCVideoEffectsWindowController;

fn alignment_position_items() -> Vec<NsMenuItem> {
    vec![
        NsMenuItem::new("Center", None, 0),
        NsMenuItem::new("Left", None, 1),
        NsMenuItem::new("Right", None, 2),
        NsMenuItem::new("Top", None, 4),
        NsMenuItem::new("Bottom", None, 8),
        NsMenuItem::new("Top-Left", None, 5),
        NsMenuItem::new("Top-Right", None, 6),
        NsMenuItem::new("Bottom-Left", None, 9),
        NsMenuItem::new("Bottom-Right", None, 10),
    ]
}

impl Default for VLCVideoEffectsWindowController {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCVideoEffectsWindowController {
    /// Creates a new `VLCVideoEffectsWindowController` populated with VLC's
    /// default controls, menu choices, and initial parameter values.
    pub fn new() -> Self {
        let mut reset_btn = NsButton::new("");
        reset_btn.tool_tip = "Reset".to_owned();
        reset_btn.accessibility_label = "Reset".to_owned();
        reset_btn.enabled = false;

        let mut controller = Self {
            segment_view: NsSegmentedControl::new(vec![
                "Basic".to_owned(),
                "Crop".to_owned(),
                "Geometry".to_owned(),
                "Color".to_owned(),
                "Miscellaneous".to_owned(),
            ]),
            profile_popup: NsPopUpButton::new(vec![NsMenuItem::new("Default", None, 0)]),
            apply_profile_checkbox: NsButton::new("Apply profile at next launch"),

            adjust_checkbox: NsButton::new("Image Adjust"),
            adjust_hue_label: NsTextField::label("Hue"),
            adjust_hue_slider: NsSlider::with_float(0.0),
            adjust_contrast_label: NsTextField::label("Contrast"),
            adjust_contrast_slider: NsSlider::with_float(1.0),
            adjust_brightness_label: NsTextField::label("Brightness"),
            adjust_brightness_slider: NsSlider::with_float(1.0),
            adjust_saturation_label: NsTextField::label("Saturation"),
            adjust_saturation_slider: NsSlider::with_float(1.0),
            adjust_gamma_label: NsTextField::label("Gamma"),
            adjust_gamma_slider: NsSlider::with_float(1.0),
            adjust_reset_button: reset_btn,
            sharpen_checkbox: NsButton::new("Sharpen"),
            sharpen_label: NsTextField::label("Sigma"),
            sharpen_slider: NsSlider::with_float(0.05),
            banding_checkbox: NsButton::new("Banding removal"),
            banding_label: NsTextField::label("Radius"),
            banding_slider: NsSlider::with_int(16),
            grain_checkbox: NsButton::new("Film Grain"),
            grain_slider: NsSlider::with_float(2.0),
            grain_label: NsTextField::label("Variance"),

            crop_top_label: NsTextField::label("Top"),
            crop_top_text_field: NsTextField::with_int(0),
            crop_top_stepper: NsStepper::with_int(0),
            crop_left_label: NsTextField::label("Left"),
            crop_left_text_field: NsTextField::with_int(0),
            crop_left_stepper: NsStepper::with_int(0),
            crop_right_label: NsTextField::label("Right"),
            crop_right_text_field: NsTextField::with_int(0),
            crop_right_stepper: NsStepper::with_int(0),
            crop_bottom_label: NsTextField::label("Bottom"),
            crop_bottom_text_field: NsTextField::with_int(0),
            crop_bottom_stepper: NsStepper::with_int(0),
            crop_sync_top_bottom_checkbox: NsButton::new("Synchronize top and bottom"),
            crop_sync_left_right_checkbox: NsButton::new("Synchronize left and right"),

            transform_checkbox: NsButton::new("Transform"),
            transform_popup: NsPopUpButton::new(vec![
                NsMenuItem::new("Rotate by 90 degrees", Some("90"), 90),
                NsMenuItem::new("Rotate by 180 degrees", Some("180"), 180),
                NsMenuItem::new("Rotate by 270 degrees", Some("270"), 270),
                NsMenuItem::new("Flip horizontally", Some("hflip"), 1),
                NsMenuItem::new("Flip vertically", Some("vflip"), 2),
            ]),
            zoom_checkbox: NsButton::new("Magnification/Zoom"),
            puzzle_checkbox: NsButton::new("Puzzle game"),
            puzzle_rows_label: NsTextField::label("Rows"),
            puzzle_rows_text_field: NsTextField::with_int(4),
            puzzle_rows_stepper: NsStepper::with_int(4),
            puzzle_columns_label: NsTextField::label("Columns"),
            puzzle_columns_text_field: NsTextField::with_int(4),
            puzzle_columns_stepper: NsStepper::with_int(4),
            clone_checkbox: NsButton::new("Clone"),
            clone_number_text_field: NsTextField::with_int(2),
            clone_number_stepper: NsStepper::with_int(2),
            clone_number_label: NsTextField::label("Number of clones"),
            wall_checkbox: NsButton::new("Wall"),
            wall_numbers_of_rows_text_field: NsTextField::with_int(3),
            wall_numbers_of_rows_stepper: NsStepper::with_int(3),
            wall_numbers_of_rows_label: NsTextField::label("Rows"),
            wall_number_of_columns_text_field: NsTextField::with_int(3),
            wall_number_of_columns_stepper: NsStepper::with_int(3),
            wall_number_of_columns_label: NsTextField::label("Columns"),

            threshold_checkbox: NsButton::new("Color threshold"),
            threshold_color_label: NsTextField::label("Color"),
            threshold_color_text_field: NsTextField::with_int(16_711_680),
            threshold_saturation_label: NsTextField::label("Saturation"),
            threshold_saturation_slider: NsSlider::with_int(20),
            threshold_similarity_label: NsTextField::label("Similarity"),
            threshold_similarity_slider: NsSlider::with_int(15),
            sepia_checkbox: NsButton::new("Sepia"),
            sepia_label: NsTextField::label("Intensity"),
            sepia_text_field: NsTextField::with_int(120),
            sepia_stepper: NsStepper::with_int(120),
            gradient_checkbox: NsButton::new("Gradient"),
            gradient_mode_label: NsTextField::label("Mode"),
            gradient_mode_popup: NsPopUpButton::new(vec![
                NsMenuItem::new("Gradient", Some("gradient"), 1),
                NsMenuItem::new("Edge", Some("edge"), 2),
                NsMenuItem::new("Hough", Some("hough"), 3),
            ]),
            gradient_color_checkbox: NsButton::new("Color"),
            gradient_cartoon_checkbox: NsButton::new("Cartoon"),
            extract_checkbox: NsButton::new("Color extraction"),
            extract_label: NsTextField::label("Color"),
            extract_text_field: NsTextField::with_int(16_711_680),
            invert_checkbox: NsButton::new("Invert colors"),
            posterize_checkbox: NsButton::new("Posterize"),
            posterize_label: NsTextField::label("Posterize level"),
            posterize_text_field: NsTextField::with_int(6),
            posterize_stepper: NsStepper::with_int(6),
            blur_checkbox: NsButton::new("Motion blur"),
            blur_slider: NsSlider::with_int(80),
            blur_label: NsTextField::label("Factor"),
            motiondetect_checkbox: NsButton::new("Motion Detect"),
            watereffect_checkbox: NsButton::new("Water effect"),
            waves_checkbox: NsButton::new("Waves"),
            psychedelic_checkbox: NsButton::new("Psychedelic"),

            add_text_checkbox: NsButton::new("Add text"),
            add_text_text_text_field: NsTextField::with_text("VLC"),
            add_text_text_label: NsTextField::label("Text"),
            add_text_position_label: NsTextField::label("Position"),
            add_text_position_popup: NsPopUpButton::new(alignment_position_items()),
            add_logo_checkbox: NsButton::new("Add logo"),
            add_logo_logo_label: NsTextField::label("Logo"),
            add_logo_logo_text_field: NsTextField::with_text(""),
            add_logo_position_label: NsTextField::label("Position"),
            add_logo_position_popup: NsPopUpButton::new(alignment_position_items()),
            add_logo_transparency_label: NsTextField::label("Transparency"),
            add_logo_transparency_slider: NsSlider::with_int(255),
            anaglyph_checkbox: NsButton::new("Anaglyph"),

            crop_left_value: 0,
            crop_top_value: 0,
            crop_right_value: 0,
            crop_bottom_value: 0,
            puzzle_rows_value: 4,
            puzzle_columns_value: 4,
            wall_rows_value: 3,
            wall_columns_value: 3,
            clone_value: 2,
            sepia_value: 120,
            posterize_value: 6,

            window_visible: false,
            selected_profile_index: 0,
            apply_profile_on_startup: false,
            active_video_filters: BTreeSet::new(),
            active_sub_sources: BTreeSet::new(),
            active_video_splitters: BTreeSet::new(),
            filter_properties: BTreeMap::new(),
            vout_variables: BTreeMap::new(),
        };

        controller.sync_enabled_states();
        controller
    }

    /// Returns whether the video effects panel window is currently visible.
    pub fn is_window_visible(&self) -> bool {
        self.window_visible
    }

    /// Returns the currently selected profile index.
    pub fn selected_profile_index(&self) -> usize {
        self.selected_profile_index
    }

    /// Returns whether profiles are applied automatically on startup.
    pub fn apply_profile_on_startup(&self) -> bool {
        self.apply_profile_on_startup
    }

    /// Returns the active `"video-filter"` module names.
    pub fn active_video_filters(&self) -> &BTreeSet<String> {
        &self.active_video_filters
    }

    /// Returns the active `"sub-source"` module names.
    pub fn active_sub_sources(&self) -> &BTreeSet<String> {
        &self.active_sub_sources
    }

    /// Returns the active `"video-splitter"` module names.
    pub fn active_video_splitters(&self) -> &BTreeSet<String> {
        &self.active_video_splitters
    }

    /// Looks up a filter property recorded by controller actions.
    pub fn filter_property(&self, filter: &str, property: &str) -> Option<&VlcValue> {
        self.filter_properties
            .get(&(filter.to_owned(), property.to_owned()))
    }

    /// Looks up a vout variable updated by controller actions (e.g. `"crop-top"`).
    pub fn vout_variable(&self, name: &str) -> Option<&VlcValue> {
        self.vout_variables.get(name)
    }

    /* text field / stepper binding getters and setters */

    pub fn crop_left_value(&self) -> i32 {
        self.crop_left_value
    }

    pub fn set_crop_left_value(&mut self, value: i32) {
        self.crop_left_value = value;
        self.crop_left_text_field.set_int_value(value);
        self.crop_left_stepper.int_value = value;
    }

    pub fn crop_top_value(&self) -> i32 {
        self.crop_top_value
    }

    pub fn set_crop_top_value(&mut self, value: i32) {
        self.crop_top_value = value;
        self.crop_top_text_field.set_int_value(value);
        self.crop_top_stepper.int_value = value;
    }

    pub fn crop_right_value(&self) -> i32 {
        self.crop_right_value
    }

    pub fn set_crop_right_value(&mut self, value: i32) {
        self.crop_right_value = value;
        self.crop_right_text_field.set_int_value(value);
        self.crop_right_stepper.int_value = value;
    }

    pub fn crop_bottom_value(&self) -> i32 {
        self.crop_bottom_value
    }

    pub fn set_crop_bottom_value(&mut self, value: i32) {
        self.crop_bottom_value = value;
        self.crop_bottom_text_field.set_int_value(value);
        self.crop_bottom_stepper.int_value = value;
    }

    pub fn puzzle_rows_value(&self) -> i32 {
        self.puzzle_rows_value
    }

    pub fn set_puzzle_rows_value(&mut self, value: i32) {
        self.puzzle_rows_value = value;
        self.puzzle_rows_text_field.set_int_value(value);
        self.puzzle_rows_stepper.int_value = value;
    }

    pub fn puzzle_columns_value(&self) -> i32 {
        self.puzzle_columns_value
    }

    pub fn set_puzzle_columns_value(&mut self, value: i32) {
        self.puzzle_columns_value = value;
        self.puzzle_columns_text_field.set_int_value(value);
        self.puzzle_columns_stepper.int_value = value;
    }

    pub fn wall_rows_value(&self) -> i32 {
        self.wall_rows_value
    }

    pub fn set_wall_rows_value(&mut self, value: i32) {
        self.wall_rows_value = value;
        self.wall_numbers_of_rows_text_field.set_int_value(value);
        self.wall_numbers_of_rows_stepper.int_value = value;
    }

    pub fn wall_columns_value(&self) -> i32 {
        self.wall_columns_value
    }

    pub fn set_wall_columns_value(&mut self, value: i32) {
        self.wall_columns_value = value;
        self.wall_number_of_columns_text_field.set_int_value(value);
        self.wall_number_of_columns_stepper.int_value = value;
    }

    pub fn clone_value(&self) -> i32 {
        self.clone_value
    }

    pub fn set_clone_value(&mut self, value: i32) {
        self.clone_value = value;
        self.clone_number_text_field.set_int_value(value);
        self.clone_number_stepper.int_value = value;
    }

    pub fn sepia_value(&self) -> i32 {
        self.sepia_value
    }

    pub fn set_sepia_value(&mut self, value: i32) {
        self.sepia_value = value;
        self.sepia_text_field.set_int_value(value);
        self.sepia_stepper.int_value = value;
    }

    pub fn posterize_value(&self) -> i32 {
        self.posterize_value
    }

    pub fn set_posterize_value(&mut self, value: i32) {
        self.posterize_value = value;
        self.posterize_text_field.set_int_value(value);
        self.posterize_stepper.int_value = value;
    }

    /* generic */

    /// Port of `- (void)toggleWindow:(id)sender;`.
    pub fn toggle_window(&mut self, _sender: Option<VideoEffectsActionSender>) {
        self.window_visible = !self.window_visible;
    }

    /// Port of `- (IBAction)profileSelectorAction:(id)sender;`.
    pub fn profile_selector_action(
        &mut self,
        _sender: Option<VideoEffectsActionSender>,
    ) -> VlcResult<()> {
        if self.profile_popup.selected_index >= self.profile_popup.items.len() {
            return Err(VlcError::InvalidArg(
                "selected profile index out of range".to_owned(),
            ));
        }
        self.selected_profile_index = self.profile_popup.selected_index;
        Ok(())
    }

    /// Port of `- (IBAction)applyProfileCheckboxChanged:(id)sender;`.
    pub fn apply_profile_checkbox_changed(&mut self, _sender: Option<VideoEffectsActionSender>) {
        self.apply_profile_on_startup = self.apply_profile_checkbox.state;
    }

    /* basic */

    /// Port of `- (IBAction)enableAdjust:(id)sender;`.
    pub fn enable_adjust(&mut self, sender: Option<VideoEffectsActionSender>) {
        if matches!(sender, Some(VideoEffectsActionSender::AdjustResetButton)) {
            self.adjust_brightness_slider.set_float_value(1.0);
            self.adjust_contrast_slider.set_float_value(1.0);
            self.adjust_gamma_slider.set_float_value(1.0);
            self.adjust_hue_slider.set_float_value(0.0);
            self.adjust_saturation_slider.set_float_value(1.0);
            self.adjust_brightness_slider.tool_tip = format!("{:.3}", 1.0);
            self.adjust_contrast_slider.tool_tip = format!("{:.3}", 1.0);
            self.adjust_gamma_slider.tool_tip = format!("{:.3}", 1.0);
            self.adjust_hue_slider.tool_tip = format!("{:.0}", 0.0);
            self.adjust_saturation_slider.tool_tip = format!("{:.3}", 1.0);

            self.set_filter_property("adjust", "brightness", VlcValue::Float(1.0));
            self.set_filter_property("adjust", "contrast", VlcValue::Float(1.0));
            self.set_filter_property("adjust", "gamma", VlcValue::Float(1.0));
            self.set_filter_property("adjust", "hue", VlcValue::Float(0.0));
            self.set_filter_property("adjust", "saturation", VlcValue::Float(1.0));
        } else {
            let state = self.adjust_checkbox.state;
            self.set_video_filter("adjust", state);
            self.set_adjust_controls_enabled(state);
        }
    }

    /// Port of `- (IBAction)adjustSliderChanged:(id)sender;`.
    pub fn adjust_slider_changed(&mut self, sender: VideoEffectsActionSender) -> VlcResult<()> {
        let (property, value) = match sender {
            VideoEffectsActionSender::AdjustBrightnessSlider => {
                let v = self.adjust_brightness_slider.float_value;
                self.adjust_brightness_slider.tool_tip = format!("{v:.3}");
                ("brightness", v)
            }
            VideoEffectsActionSender::AdjustContrastSlider => {
                let v = self.adjust_contrast_slider.float_value;
                self.adjust_contrast_slider.tool_tip = format!("{v:.3}");
                ("contrast", v)
            }
            VideoEffectsActionSender::AdjustGammaSlider => {
                let v = self.adjust_gamma_slider.float_value;
                self.adjust_gamma_slider.tool_tip = format!("{v:.3}");
                ("gamma", v)
            }
            VideoEffectsActionSender::AdjustHueSlider => {
                let v = self.adjust_hue_slider.float_value;
                self.adjust_hue_slider.tool_tip = format!("{v:.0}");
                ("hue", v)
            }
            VideoEffectsActionSender::AdjustSaturationSlider => {
                let v = self.adjust_saturation_slider.float_value;
                self.adjust_saturation_slider.tool_tip = format!("{v:.3}");
                ("saturation", v)
            }
            _ => {
                return Err(VlcError::InvalidArg(
                    "invalid sender for adjust_slider_changed".to_owned(),
                ));
            }
        };
        self.set_filter_property("adjust", property, VlcValue::Float(value));
        Ok(())
    }

    /// Port of `- (IBAction)enableSharpen:(id)sender;`.
    pub fn enable_sharpen(&mut self, _sender: Option<VideoEffectsActionSender>) {
        let state = self.sharpen_checkbox.state;
        self.set_video_filter("sharpen", state);
        self.sharpen_slider.enabled = state;
        self.sharpen_label.enabled = state;
    }

    /// Port of `- (IBAction)sharpenSliderChanged:(id)sender;`.
    pub fn sharpen_slider_changed(&mut self, _sender: Option<VideoEffectsActionSender>) {
        let val = self.sharpen_slider.float_value;
        self.sharpen_slider.tool_tip = format!("{val:.3}");
        self.set_filter_property("sharpen", "sharpen-sigma", VlcValue::Float(val));
    }

    /// Port of `- (IBAction)enableBanding:(id)sender;`.
    pub fn enable_banding(&mut self, _sender: Option<VideoEffectsActionSender>) {
        let state = self.banding_checkbox.state;
        self.set_video_filter("gradfun", state);
        self.banding_slider.enabled = state;
        self.banding_label.enabled = state;
    }

    /// Port of `- (IBAction)bandingSliderChanged:(id)sender;`.
    pub fn banding_slider_changed(&mut self, _sender: Option<VideoEffectsActionSender>) {
        let val = self.banding_slider.int_value;
        self.banding_slider.tool_tip = val.to_string();
        self.set_filter_property("gradfun", "gradfun-radius", VlcValue::Int(i64::from(val)));
    }

    /// Port of `- (IBAction)enableGrain:(id)sender;`.
    pub fn enable_grain(&mut self, _sender: Option<VideoEffectsActionSender>) {
        let state = self.grain_checkbox.state;
        self.set_video_filter("grain", state);
        self.grain_slider.enabled = state;
        self.grain_label.enabled = state;
    }

    /// Port of `- (IBAction)grainSliderChanged:(id)sender;`.
    pub fn grain_slider_changed(&mut self, _sender: Option<VideoEffectsActionSender>) {
        let val = self.grain_slider.float_value;
        self.grain_slider.tool_tip = format!("{val:.3}");
        self.set_filter_property("grain", "grain-variance", VlcValue::Float(val));
    }

    /* crop */

    /// Port of `- (IBAction)cropObjectChanged:(id)sender;`.
    pub fn crop_object_changed(&mut self, sender: Option<VideoEffectsActionSender>) {
        match sender {
            Some(VideoEffectsActionSender::CropTopTextField) => {
                self.set_crop_top_value(self.crop_top_text_field.int_value);
            }
            Some(VideoEffectsActionSender::CropTopStepper) => {
                self.set_crop_top_value(self.crop_top_stepper.int_value);
            }
            Some(VideoEffectsActionSender::CropBottomTextField) => {
                self.set_crop_bottom_value(self.crop_bottom_text_field.int_value);
            }
            Some(VideoEffectsActionSender::CropBottomStepper) => {
                self.set_crop_bottom_value(self.crop_bottom_stepper.int_value);
            }
            Some(VideoEffectsActionSender::CropLeftTextField) => {
                self.set_crop_left_value(self.crop_left_text_field.int_value);
            }
            Some(VideoEffectsActionSender::CropLeftStepper) => {
                self.set_crop_left_value(self.crop_left_stepper.int_value);
            }
            Some(VideoEffectsActionSender::CropRightTextField) => {
                self.set_crop_right_value(self.crop_right_text_field.int_value);
            }
            Some(VideoEffectsActionSender::CropRightStepper) => {
                self.set_crop_right_value(self.crop_right_stepper.int_value);
            }
            _ => {}
        }

        if self.crop_sync_top_bottom_checkbox.state {
            if matches!(
                sender,
                Some(
                    VideoEffectsActionSender::CropBottomTextField
                        | VideoEffectsActionSender::CropBottomStepper
                )
            ) {
                let bottom = self.crop_bottom_value;
                self.set_crop_top_value(bottom);
            } else {
                let top = self.crop_top_value;
                self.set_crop_bottom_value(top);
            }
        }

        if self.crop_sync_left_right_checkbox.state {
            if matches!(
                sender,
                Some(
                    VideoEffectsActionSender::CropRightTextField
                        | VideoEffectsActionSender::CropRightStepper
                )
            ) {
                let right = self.crop_right_value;
                self.set_crop_left_value(right);
            } else {
                let left = self.crop_left_value;
                self.set_crop_right_value(left);
            }
        }

        self.vout_variables.insert(
            "crop-top".to_owned(),
            VlcValue::Int(i64::from(self.crop_top_text_field.int_value)),
        );
        self.vout_variables.insert(
            "crop-bottom".to_owned(),
            VlcValue::Int(i64::from(self.crop_bottom_text_field.int_value)),
        );
        self.vout_variables.insert(
            "crop-left".to_owned(),
            VlcValue::Int(i64::from(self.crop_left_text_field.int_value)),
        );
        self.vout_variables.insert(
            "crop-right".to_owned(),
            VlcValue::Int(i64::from(self.crop_right_text_field.int_value)),
        );
    }

    /* geometry */

    /// Port of `- (IBAction)enableTransform:(id)sender;`.
    pub fn enable_transform(&mut self, _sender: Option<VideoEffectsActionSender>) {
        let state = self.transform_checkbox.state;
        self.set_video_filter("transform", state);
        self.transform_popup.enabled = state;
    }

    /// Port of `- (IBAction)transformModifierChanged:(id)sender;`.
    pub fn transform_modifier_changed(&mut self, _sender: Option<VideoEffectsActionSender>) {
        let value = self
            .transform_popup
            .selected_item()
            .and_then(|item| item.represented_object.clone())
            .unwrap_or_default();
        self.set_filter_property("transform", "transform-type", VlcValue::String(value));
    }

    /// Port of `- (IBAction)enableZoom:(id)sender;`.
    pub fn enable_zoom(&mut self, _sender: Option<VideoEffectsActionSender>) {
        let state = self.zoom_checkbox.state;
        self.set_video_filter("magnify", state);
    }

    /// Port of `- (IBAction)enablePuzzle:(id)sender;`.
    pub fn enable_puzzle(&mut self, _sender: Option<VideoEffectsActionSender>) {
        let state = self.puzzle_checkbox.state;
        self.set_video_filter("puzzle", state);
        self.puzzle_columns_text_field.enabled = state;
        self.puzzle_columns_stepper.enabled = state;
        self.puzzle_columns_label.enabled = state;
        self.puzzle_rows_text_field.enabled = state;
        self.puzzle_rows_stepper.enabled = state;
        self.puzzle_rows_label.enabled = state;
    }

    /// Port of `- (IBAction)puzzleModifierChanged:(id)sender;`.
    pub fn puzzle_modifier_changed(&mut self, sender: Option<VideoEffectsActionSender>) {
        match sender {
            Some(VideoEffectsActionSender::PuzzleColumnsTextField) => {
                let val = self.puzzle_columns_text_field.int_value;
                self.set_puzzle_columns_value(val);
                self.set_filter_property("puzzle", "puzzle-cols", VlcValue::Int(i64::from(val)));
            }
            Some(VideoEffectsActionSender::PuzzleColumnsStepper) => {
                let val = self.puzzle_columns_stepper.int_value;
                self.set_puzzle_columns_value(val);
                self.set_filter_property("puzzle", "puzzle-cols", VlcValue::Int(i64::from(val)));
            }
            Some(VideoEffectsActionSender::PuzzleRowsStepper) => {
                let val = self.puzzle_rows_stepper.int_value;
                self.set_puzzle_rows_value(val);
                self.set_filter_property("puzzle", "puzzle-rows", VlcValue::Int(i64::from(val)));
            }
            _ => {
                let val = self.puzzle_rows_text_field.int_value;
                self.set_puzzle_rows_value(val);
                self.set_filter_property("puzzle", "puzzle-rows", VlcValue::Int(i64::from(val)));
            }
        }
    }

    /// Port of `- (IBAction)enableClone:(id)sender;`.
    pub fn enable_clone(&mut self, _sender: Option<VideoEffectsActionSender>) {
        let state = self.clone_checkbox.state;
        if state && self.wall_checkbox.state {
            self.wall_checkbox.state = false;
            self.enable_wall(None);
        }

        self.set_video_splitter("clone", state);
        self.clone_number_label.enabled = state;
        self.clone_number_text_field.enabled = state;
        self.clone_number_stepper.enabled = state;
    }

    /// Port of `- (IBAction)cloneModifierChanged:(id)sender;`.
    pub fn clone_modifier_changed(&mut self, _sender: Option<VideoEffectsActionSender>) {
        let val = self.clone_number_text_field.int_value;
        self.set_clone_value(val);
        self.set_filter_property("clone", "clone-count", VlcValue::Int(i64::from(val)));
    }

    /// Port of `- (IBAction)enableWall:(id)sender;`.
    pub fn enable_wall(&mut self, _sender: Option<VideoEffectsActionSender>) {
        let state = self.wall_checkbox.state;
        if state && self.clone_checkbox.state {
            self.clone_checkbox.state = false;
            self.enable_clone(None);
        }

        self.set_video_splitter("wall", state);
        self.wall_number_of_columns_text_field.enabled = state;
        self.wall_number_of_columns_stepper.enabled = state;
        self.wall_number_of_columns_label.enabled = state;
        self.wall_numbers_of_rows_text_field.enabled = state;
        self.wall_numbers_of_rows_stepper.enabled = state;
        self.wall_numbers_of_rows_label.enabled = state;
    }

    /// Port of `- (IBAction)wallModifierChanged:(id)sender;`.
    pub fn wall_modifier_changed(&mut self, sender: Option<VideoEffectsActionSender>) {
        match sender {
            Some(VideoEffectsActionSender::WallColumnsTextField) => {
                let val = self.wall_number_of_columns_text_field.int_value;
                self.set_wall_columns_value(val);
                self.set_filter_property("wall", "wall-cols", VlcValue::Int(i64::from(val)));
            }
            Some(VideoEffectsActionSender::WallColumnsStepper) => {
                let val = self.wall_number_of_columns_stepper.int_value;
                self.set_wall_columns_value(val);
                self.set_filter_property("wall", "wall-cols", VlcValue::Int(i64::from(val)));
            }
            Some(VideoEffectsActionSender::WallRowsStepper) => {
                let val = self.wall_numbers_of_rows_stepper.int_value;
                self.set_wall_rows_value(val);
                self.set_filter_property("wall", "wall-rows", VlcValue::Int(i64::from(val)));
            }
            _ => {
                let val = self.wall_numbers_of_rows_text_field.int_value;
                self.set_wall_rows_value(val);
                self.set_filter_property("wall", "wall-rows", VlcValue::Int(i64::from(val)));
            }
        }
    }

    /* color */

    /// Port of `- (IBAction)enableThreshold:(id)sender;`.
    pub fn enable_threshold(&mut self, _sender: Option<VideoEffectsActionSender>) {
        let state = self.threshold_checkbox.state;
        self.set_video_filter("colorthres", state);
        self.threshold_color_text_field.enabled = state;
        self.threshold_color_label.enabled = state;
        self.threshold_saturation_slider.enabled = state;
        self.threshold_saturation_label.enabled = state;
        self.threshold_similarity_slider.enabled = state;
        self.threshold_similarity_label.enabled = state;
    }

    /// Port of `- (IBAction)thresholdModifierChanged:(id)sender;`.
    pub fn threshold_modifier_changed(&mut self, sender: Option<VideoEffectsActionSender>) {
        match sender {
            Some(VideoEffectsActionSender::ThresholdColorTextField) => {
                let val = self.threshold_color_text_field.int_value;
                self.set_filter_property(
                    "colorthres",
                    "colorthres-color",
                    VlcValue::Int(i64::from(val)),
                );
            }
            Some(VideoEffectsActionSender::ThresholdSaturationSlider) => {
                let val = self.threshold_saturation_slider.int_value;
                self.threshold_saturation_slider.tool_tip = val.to_string();
                self.set_filter_property(
                    "colorthres",
                    "colorthres-saturationthres",
                    VlcValue::Int(i64::from(val)),
                );
            }
            _ => {
                let val = self.threshold_similarity_slider.int_value;
                self.threshold_similarity_slider.tool_tip = val.to_string();
                self.set_filter_property(
                    "colorthres",
                    "colorthres-similaritythres",
                    VlcValue::Int(i64::from(val)),
                );
            }
        }
    }

    /// Port of `- (IBAction)enableSepia:(id)sender;`.
    pub fn enable_sepia(&mut self, _sender: Option<VideoEffectsActionSender>) {
        let state = self.sepia_checkbox.state;
        self.set_video_filter("sepia", state);
        self.sepia_text_field.enabled = state;
        self.sepia_stepper.enabled = state;
        self.sepia_label.enabled = state;
    }

    /// Port of `- (IBAction)sepiaModifierChanged:(id)sender;`.
    pub fn sepia_modifier_changed(&mut self, _sender: Option<VideoEffectsActionSender>) {
        let val = self.sepia_text_field.int_value;
        self.set_sepia_value(val);
        self.set_filter_property("sepia", "sepia-intensity", VlcValue::Int(i64::from(val)));
    }

    /// Port of `- (IBAction)enableGradient:(id)sender;`.
    pub fn enable_gradient(&mut self, _sender: Option<VideoEffectsActionSender>) {
        let state = self.gradient_checkbox.state;
        self.set_video_filter("gradient", state);
        self.gradient_mode_popup.enabled = state;
        self.gradient_mode_label.enabled = state;
        self.gradient_color_checkbox.enabled = state;
        self.gradient_cartoon_checkbox.enabled = state;
    }

    /// Port of `- (IBAction)gradientModifierChanged:(id)sender;`.
    pub fn gradient_modifier_changed(&mut self, sender: Option<VideoEffectsActionSender>) {
        match sender {
            Some(VideoEffectsActionSender::GradientModePopup) => {
                let mode = self
                    .gradient_mode_popup
                    .selected_item()
                    .and_then(|item| item.represented_object.clone())
                    .unwrap_or_default();
                self.set_filter_property("gradient", "gradient-mode", VlcValue::String(mode));
            }
            Some(VideoEffectsActionSender::GradientColorCheckbox) => {
                let val = self.gradient_color_checkbox.state;
                self.set_filter_property("gradient", "gradient-color", VlcValue::Bool(val));
            }
            _ => {
                let val = self.gradient_cartoon_checkbox.state;
                self.set_filter_property("gradient", "gradient-cartoon", VlcValue::Bool(val));
            }
        }
    }

    /// Port of `- (IBAction)enableExtract:(id)sender;`.
    pub fn enable_extract(&mut self, _sender: Option<VideoEffectsActionSender>) {
        let state = self.extract_checkbox.state;
        self.set_video_filter("extract", state);
        self.extract_text_field.enabled = state;
        self.extract_label.enabled = state;
    }

    /// Port of `- (IBAction)extractModifierChanged:(id)sender;`.
    pub fn extract_modifier_changed(&mut self, _sender: Option<VideoEffectsActionSender>) {
        let val = self.extract_text_field.int_value;
        self.set_filter_property(
            "extract",
            "extract-component",
            VlcValue::Int(i64::from(val)),
        );
    }

    /// Port of `- (IBAction)enableInvert:(id)sender;`.
    pub fn enable_invert(&mut self, _sender: Option<VideoEffectsActionSender>) {
        let state = self.invert_checkbox.state;
        self.set_video_filter("invert", state);
    }

    /// Port of `- (IBAction)enablePosterize:(id)sender;`.
    pub fn enable_posterize(&mut self, _sender: Option<VideoEffectsActionSender>) {
        let state = self.posterize_checkbox.state;
        self.set_video_filter("posterize", state);
        self.posterize_text_field.enabled = state;
        self.posterize_stepper.enabled = state;
        self.posterize_label.enabled = state;
    }

    /// Port of `- (IBAction)posterizeModifierChanged:(id)sender;`.
    pub fn posterize_modifier_changed(&mut self, _sender: Option<VideoEffectsActionSender>) {
        let val = self.posterize_text_field.int_value;
        self.set_posterize_value(val);
        self.set_filter_property(
            "posterize",
            "posterize-level",
            VlcValue::Int(i64::from(val)),
        );
    }

    /// Port of `- (IBAction)enableBlur:(id)sender;`.
    pub fn enable_blur(&mut self, _sender: Option<VideoEffectsActionSender>) {
        let state = self.blur_checkbox.state;
        self.set_video_filter("motionblur", state);
        self.blur_slider.enabled = state;
        self.blur_label.enabled = state;
    }

    /// Port of `- (IBAction)blurModifierChanged:(id)sender;`.
    pub fn blur_modifier_changed(&mut self, _sender: Option<VideoEffectsActionSender>) {
        let val = self.blur_slider.int_value;
        self.blur_slider.tool_tip = val.to_string();
        self.set_filter_property("motionblur", "blur-factor", VlcValue::Int(i64::from(val)));
    }

    /// Port of `- (IBAction)enableMotionDetect:(id)sender;`.
    pub fn enable_motion_detect(&mut self, _sender: Option<VideoEffectsActionSender>) {
        let state = self.motiondetect_checkbox.state;
        self.set_video_filter("motiondetect", state);
    }

    /// Port of `- (IBAction)enableWaterEffect:(id)sender;`.
    pub fn enable_water_effect(&mut self, _sender: Option<VideoEffectsActionSender>) {
        let state = self.watereffect_checkbox.state;
        self.set_video_filter("ripple", state);
    }

    /// Port of `- (IBAction)enableWaves:(id)sender;`.
    pub fn enable_waves(&mut self, _sender: Option<VideoEffectsActionSender>) {
        let state = self.waves_checkbox.state;
        self.set_video_filter("wave", state);
    }

    /// Port of `- (IBAction)enablePsychedelic:(id)sender;`.
    pub fn enable_psychedelic(&mut self, _sender: Option<VideoEffectsActionSender>) {
        let state = self.psychedelic_checkbox.state;
        self.set_video_filter("psychedelic", state);
    }

    /* miscellaneous */

    /// Port of `- (IBAction)enableAddText:(id)sender;`.
    pub fn enable_add_text(&mut self, _sender: Option<VideoEffectsActionSender>) {
        let state = self.add_text_checkbox.state;
        self.add_text_position_popup.enabled = state;
        self.add_text_position_label.enabled = state;
        self.add_text_text_label.enabled = state;
        self.add_text_text_text_field.enabled = state;
        self.set_sub_source("marq", state);

        let text = self.add_text_text_text_field.string_value.clone();
        self.set_filter_property("marq", "marq-marquee", VlcValue::String(text));
        let pos = self
            .add_text_position_popup
            .selected_item()
            .map_or(0, |item| item.tag);
        self.set_filter_property("marq", "marq-position", VlcValue::Int(pos));
    }

    /// Port of `- (IBAction)addTextModifierChanged:(id)sender;`.
    pub fn add_text_modifier_changed(&mut self, sender: Option<VideoEffectsActionSender>) {
        if matches!(sender, Some(VideoEffectsActionSender::AddTextTextTextField)) {
            let text = self.add_text_text_text_field.string_value.clone();
            self.set_filter_property("marq", "marq-marquee", VlcValue::String(text));
        } else {
            let pos = self
                .add_text_position_popup
                .selected_item()
                .map_or(0, |item| item.tag);
            self.set_filter_property("marq", "marq-position", VlcValue::Int(pos));
        }
    }

    /// Port of `- (IBAction)enableAddLogo:(id)sender;`.
    pub fn enable_add_logo(&mut self, _sender: Option<VideoEffectsActionSender>) {
        let state = self.add_logo_checkbox.state;
        self.add_logo_position_popup.enabled = state;
        self.add_logo_position_label.enabled = state;
        self.add_logo_logo_text_field.enabled = state;
        self.add_logo_logo_label.enabled = state;
        self.add_logo_transparency_slider.enabled = state;
        self.add_logo_transparency_label.enabled = state;
        self.set_sub_source("logo", state);
    }

    /// Port of `- (IBAction)addLogoModifierChanged:(id)sender;`.
    pub fn add_logo_modifier_changed(&mut self, sender: Option<VideoEffectsActionSender>) {
        match sender {
            Some(VideoEffectsActionSender::AddLogoLogoTextField) => {
                let path = self.add_logo_logo_text_field.string_value.clone();
                self.set_filter_property("logo", "logo-file", VlcValue::String(path));
            }
            Some(VideoEffectsActionSender::AddLogoPositionPopup) => {
                let pos = self
                    .add_logo_position_popup
                    .selected_item()
                    .map_or(0, |item| item.tag);
                self.set_filter_property("logo", "logo-position", VlcValue::Int(pos));
            }
            _ => {
                let val = self.add_logo_transparency_slider.int_value;
                self.add_logo_transparency_slider.tool_tip = val.to_string();
                self.set_filter_property("logo", "logo-opacity", VlcValue::Int(i64::from(val)));
            }
        }
    }

    /// Port of `- (IBAction)enableAnaglyph:(id)sender;`.
    pub fn enable_anaglyph(&mut self, _sender: Option<VideoEffectsActionSender>) {
        let state = self.anaglyph_checkbox.state;
        self.set_video_filter("anaglyph", state);
    }

    fn set_video_filter(&mut self, name: &str, enabled: bool) {
        if enabled {
            self.active_video_filters.insert(name.to_owned());
        } else {
            self.active_video_filters.remove(name);
        }
    }

    fn set_sub_source(&mut self, name: &str, enabled: bool) {
        if enabled {
            self.active_sub_sources.insert(name.to_owned());
        } else {
            self.active_sub_sources.remove(name);
        }
    }

    fn set_video_splitter(&mut self, name: &str, enabled: bool) {
        if enabled {
            self.active_video_splitters.insert(name.to_owned());
        } else {
            self.active_video_splitters.remove(name);
        }
    }

    fn set_filter_property(&mut self, filter: &str, property: &str, value: VlcValue) {
        self.filter_properties
            .insert((filter.to_owned(), property.to_owned()), value);
    }

    fn set_adjust_controls_enabled(&mut self, enabled: bool) {
        self.adjust_brightness_slider.enabled = enabled;
        self.adjust_brightness_label.enabled = enabled;
        self.adjust_contrast_slider.enabled = enabled;
        self.adjust_contrast_label.enabled = enabled;
        self.adjust_gamma_slider.enabled = enabled;
        self.adjust_gamma_label.enabled = enabled;
        self.adjust_hue_slider.enabled = enabled;
        self.adjust_hue_label.enabled = enabled;
        self.adjust_saturation_slider.enabled = enabled;
        self.adjust_saturation_label.enabled = enabled;
        self.adjust_reset_button.enabled = enabled;
    }

    fn sync_enabled_states(&mut self) {
        self.set_adjust_controls_enabled(self.adjust_checkbox.state);
        self.sharpen_slider.enabled = self.sharpen_checkbox.state;
        self.sharpen_label.enabled = self.sharpen_checkbox.state;
        self.banding_slider.enabled = self.banding_checkbox.state;
        self.banding_label.enabled = self.banding_checkbox.state;
        self.grain_slider.enabled = self.grain_checkbox.state;
        self.grain_label.enabled = self.grain_checkbox.state;

        self.transform_popup.enabled = self.transform_checkbox.state;

        let puzzle = self.puzzle_checkbox.state;
        self.puzzle_columns_text_field.enabled = puzzle;
        self.puzzle_columns_stepper.enabled = puzzle;
        self.puzzle_columns_label.enabled = puzzle;
        self.puzzle_rows_text_field.enabled = puzzle;
        self.puzzle_rows_stepper.enabled = puzzle;
        self.puzzle_rows_label.enabled = puzzle;

        let clone = self.clone_checkbox.state;
        self.clone_number_label.enabled = clone;
        self.clone_number_text_field.enabled = clone;
        self.clone_number_stepper.enabled = clone;

        let wall = self.wall_checkbox.state;
        self.wall_number_of_columns_text_field.enabled = wall;
        self.wall_number_of_columns_stepper.enabled = wall;
        self.wall_number_of_columns_label.enabled = wall;
        self.wall_numbers_of_rows_text_field.enabled = wall;
        self.wall_numbers_of_rows_stepper.enabled = wall;
        self.wall_numbers_of_rows_label.enabled = wall;

        let thres = self.threshold_checkbox.state;
        self.threshold_color_text_field.enabled = thres;
        self.threshold_color_label.enabled = thres;
        self.threshold_saturation_slider.enabled = thres;
        self.threshold_saturation_label.enabled = thres;
        self.threshold_similarity_slider.enabled = thres;
        self.threshold_similarity_label.enabled = thres;

        let sepia = self.sepia_checkbox.state;
        self.sepia_text_field.enabled = sepia;
        self.sepia_stepper.enabled = sepia;
        self.sepia_label.enabled = sepia;

        let grad = self.gradient_checkbox.state;
        self.gradient_mode_popup.enabled = grad;
        self.gradient_mode_label.enabled = grad;
        self.gradient_color_checkbox.enabled = grad;
        self.gradient_cartoon_checkbox.enabled = grad;

        let extract = self.extract_checkbox.state;
        self.extract_text_field.enabled = extract;
        self.extract_label.enabled = extract;

        let posterize = self.posterize_checkbox.state;
        self.posterize_text_field.enabled = posterize;
        self.posterize_stepper.enabled = posterize;
        self.posterize_label.enabled = posterize;

        let blur = self.blur_checkbox.state;
        self.blur_slider.enabled = blur;
        self.blur_label.enabled = blur;

        let add_text = self.add_text_checkbox.state;
        self.add_text_position_popup.enabled = add_text;
        self.add_text_position_label.enabled = add_text;
        self.add_text_text_label.enabled = add_text;
        self.add_text_text_text_field.enabled = add_text;

        let add_logo = self.add_logo_checkbox.state;
        self.add_logo_position_popup.enabled = add_logo;
        self.add_logo_position_label.enabled = add_logo;
        self.add_logo_logo_text_field.enabled = add_logo;
        self.add_logo_logo_label.enabled = add_logo;
        self.add_logo_transparency_slider.enabled = add_logo;
        self.add_logo_transparency_label.enabled = add_logo;
    }
}

impl VideoEffectsWindowControllerActions for VLCVideoEffectsWindowController {
    fn toggle_window(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::toggle_window(self, sender);
    }

    fn profile_selector_action(&mut self, sender: Option<VideoEffectsActionSender>) -> VlcResult<()> {
        Self::profile_selector_action(self, sender)
    }

    fn apply_profile_checkbox_changed(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::apply_profile_checkbox_changed(self, sender);
    }

    fn enable_adjust(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::enable_adjust(self, sender);
    }

    fn adjust_slider_changed(&mut self, sender: VideoEffectsActionSender) -> VlcResult<()> {
        Self::adjust_slider_changed(self, sender)
    }

    fn enable_sharpen(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::enable_sharpen(self, sender);
    }

    fn sharpen_slider_changed(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::sharpen_slider_changed(self, sender);
    }

    fn enable_banding(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::enable_banding(self, sender);
    }

    fn banding_slider_changed(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::banding_slider_changed(self, sender);
    }

    fn enable_grain(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::enable_grain(self, sender);
    }

    fn grain_slider_changed(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::grain_slider_changed(self, sender);
    }

    fn crop_object_changed(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::crop_object_changed(self, sender);
    }

    fn enable_transform(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::enable_transform(self, sender);
    }

    fn transform_modifier_changed(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::transform_modifier_changed(self, sender);
    }

    fn enable_zoom(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::enable_zoom(self, sender);
    }

    fn enable_puzzle(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::enable_puzzle(self, sender);
    }

    fn puzzle_modifier_changed(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::puzzle_modifier_changed(self, sender);
    }

    fn enable_clone(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::enable_clone(self, sender);
    }

    fn clone_modifier_changed(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::clone_modifier_changed(self, sender);
    }

    fn enable_wall(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::enable_wall(self, sender);
    }

    fn wall_modifier_changed(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::wall_modifier_changed(self, sender);
    }

    fn enable_threshold(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::enable_threshold(self, sender);
    }

    fn threshold_modifier_changed(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::threshold_modifier_changed(self, sender);
    }

    fn enable_sepia(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::enable_sepia(self, sender);
    }

    fn sepia_modifier_changed(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::sepia_modifier_changed(self, sender);
    }

    fn enable_gradient(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::enable_gradient(self, sender);
    }

    fn gradient_modifier_changed(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::gradient_modifier_changed(self, sender);
    }

    fn enable_extract(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::enable_extract(self, sender);
    }

    fn extract_modifier_changed(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::extract_modifier_changed(self, sender);
    }

    fn enable_invert(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::enable_invert(self, sender);
    }

    fn enable_posterize(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::enable_posterize(self, sender);
    }

    fn posterize_modifier_changed(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::posterize_modifier_changed(self, sender);
    }

    fn enable_blur(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::enable_blur(self, sender);
    }

    fn blur_modifier_changed(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::blur_modifier_changed(self, sender);
    }

    fn enable_motion_detect(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::enable_motion_detect(self, sender);
    }

    fn enable_water_effect(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::enable_water_effect(self, sender);
    }

    fn enable_waves(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::enable_waves(self, sender);
    }

    fn enable_psychedelic(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::enable_psychedelic(self, sender);
    }

    fn enable_add_text(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::enable_add_text(self, sender);
    }

    fn add_text_modifier_changed(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::add_text_modifier_changed(self, sender);
    }

    fn enable_add_logo(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::enable_add_logo(self, sender);
    }

    fn add_logo_modifier_changed(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::add_logo_modifier_changed(self, sender);
    }

    fn enable_anaglyph(&mut self, sender: Option<VideoEffectsActionSender>) {
        Self::enable_anaglyph(self, sender);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_defaults_and_window_toggle() {
        let mut ctrl = VLCVideoEffectsWindowController::new();
        assert!(!ctrl.is_window_visible());
        assert_eq!(ctrl.segment_view.labels.len(), 5);
        assert_eq!(ctrl.puzzle_rows_value(), 4);
        assert_eq!(ctrl.puzzle_columns_value(), 4);
        assert_eq!(ctrl.wall_rows_value(), 3);
        assert_eq!(ctrl.wall_columns_value(), 3);
        assert_eq!(ctrl.clone_value(), 2);
        assert_eq!(ctrl.sepia_value(), 120);
        assert_eq!(ctrl.posterize_value(), 6);

        ctrl.toggle_window(None);
        assert!(ctrl.is_window_visible());
        ctrl.toggle_window(None);
        assert!(!ctrl.is_window_visible());
    }

    #[test]
    fn test_adjust_enable_slider_and_reset() {
        let mut ctrl = VLCVideoEffectsWindowController::new();
        ctrl.adjust_checkbox.state = true;
        ctrl.enable_adjust(None);
        assert!(ctrl.active_video_filters().contains("adjust"));
        assert!(ctrl.adjust_brightness_slider.enabled);
        assert!(ctrl.adjust_reset_button.enabled);

        ctrl.adjust_hue_slider.set_float_value(-45.0);
        ctrl.adjust_slider_changed(VideoEffectsActionSender::AdjustHueSlider)
            .expect("valid hue sender");
        assert_eq!(
            ctrl.filter_property("adjust", "hue"),
            Some(&VlcValue::Float(-45.0))
        );
        assert_eq!(ctrl.adjust_hue_slider.tool_tip, "-45");

        ctrl.enable_adjust(Some(VideoEffectsActionSender::AdjustResetButton));
        assert_eq!(
            ctrl.filter_property("adjust", "hue"),
            Some(&VlcValue::Float(0.0))
        );
        assert_eq!(
            ctrl.filter_property("adjust", "brightness"),
            Some(&VlcValue::Float(1.0))
        );
    }

    #[test]
    fn test_crop_sync_top_bottom_and_left_right() {
        let mut ctrl = VLCVideoEffectsWindowController::new();
        ctrl.crop_sync_top_bottom_checkbox.state = true;
        ctrl.crop_sync_left_right_checkbox.state = true;

        ctrl.crop_bottom_stepper.int_value = 24;
        ctrl.crop_object_changed(Some(VideoEffectsActionSender::CropBottomStepper));
        assert_eq!(ctrl.crop_top_value(), 24);
        assert_eq!(ctrl.crop_bottom_value(), 24);
        assert_eq!(ctrl.vout_variable("crop-top"), Some(&VlcValue::Int(24)));
        assert_eq!(ctrl.vout_variable("crop-bottom"), Some(&VlcValue::Int(24)));

        ctrl.crop_left_text_field.set_int_value(12);
        ctrl.crop_object_changed(Some(VideoEffectsActionSender::CropLeftTextField));
        assert_eq!(ctrl.crop_left_value(), 12);
        assert_eq!(ctrl.crop_right_value(), 12);
        assert_eq!(ctrl.vout_variable("crop-right"), Some(&VlcValue::Int(12)));
    }

    #[test]
    fn test_clone_and_wall_are_mutually_exclusive_splitters() {
        let mut ctrl = VLCVideoEffectsWindowController::new();
        ctrl.clone_checkbox.state = true;
        ctrl.enable_clone(None);
        assert!(ctrl.active_video_splitters().contains("clone"));
        assert!(!ctrl.active_video_splitters().contains("wall"));

        ctrl.wall_checkbox.state = true;
        ctrl.enable_wall(None);
        assert!(!ctrl.clone_checkbox.state);
        assert!(!ctrl.active_video_splitters().contains("clone"));
        assert!(ctrl.active_video_splitters().contains("wall"));
    }

    #[test]
    fn test_color_and_misc_filters_and_trait_dispatch() {
        fn configure(actions: &mut dyn VideoEffectsWindowControllerActions) {
            actions.enable_invert(None);
            actions.enable_add_text(None);
            actions.add_text_modifier_changed(Some(VideoEffectsActionSender::AddTextPositionPopup));
        }

        let mut ctrl = VlcVideoEffectsWindowController::new();
        ctrl.invert_checkbox.state = true;
        ctrl.add_text_checkbox.state = true;
        ctrl.add_text_text_text_field.set_string_value("MediaStrike");
        assert!(ctrl.add_text_position_popup.select_item_with_tag(6));

        configure(&mut ctrl);
        assert!(ctrl.active_video_filters().contains("invert"));
        assert!(ctrl.active_sub_sources().contains("marq"));
        assert_eq!(
            ctrl.filter_property("marq", "marq-marquee"),
            Some(&VlcValue::String("MediaStrike".to_owned()))
        );
        assert_eq!(
            ctrl.filter_property("marq", "marq-position"),
            Some(&VlcValue::Int(6))
        );
    }
}
