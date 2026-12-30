//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/panels/VLCAudioEffectsWindowController.h`.
//!
//! Copyright (C) 2004-2017 VLC authors and VideoLAN
//! Upstream authors: Felix Paul Kühne, Jérôme Decoodt
//! License: GPL-2.0-or-later / LGPL-2.1-or-later (MediaStrike pure-Rust port)
//!
//! This module declares the pure-Rust equivalent of the macOS
//! `VLCAudioEffectsWindowController` interface (`NSWindowController`), its
//! forward-referenced panel controller handles (`VLCPopupPanelController`,
//! `VLCTextfieldPanelController`), every `IBOutlet` control property across the
//! Generic, Equalizer, Compressor, Spatializer, Filter, and Advanced sections,
//! and the `IBAction` / window-toggle contract.

use std::fmt;

use crate::prelude::{VlcError, VlcResult, VlcValue};

/// Number of equalizer frequency bands (`equalizerBand1..10`).
pub const EQUALIZER_BAND_COUNT: usize = 10;

/// Number of compressor parameter sliders/fields/labels (`compressorBand1..7`).
pub const COMPRESSOR_BAND_COUNT: usize = 7;

/// Number of spatializer parameter sliders/fields/labels (`spatializerBand1..5`).
pub const SPATIALIZER_BAND_COUNT: usize = 5;

/// Forward-declared popup panel controller (`@class VLCPopupPanelController`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcPopupPanelController {
    pub title: String,
    pub selected_index: Option<usize>,
    pub visible: bool,
}

/// Forward-declared text-field panel controller (`@class VLCTextfieldPanelController`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcTextfieldPanelController {
    pub title: String,
    pub input_value: String,
    pub visible: bool,
}

/// Pure-Rust representation of AppKit `NSView`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NsView {
    pub identifier: String,
    pub hidden: bool,
    pub tag: isize,
}

impl NsView {
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            hidden: false,
            tag: 0,
        }
    }
}

impl Default for NsView {
    fn default() -> Self {
        Self::new("")
    }
}

/// Pure-Rust representation of AppKit `NSButton` (checkbox or push button).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NsButton {
    pub title: String,
    pub state: bool,
    pub enabled: bool,
    pub tool_tip: String,
    pub accessibility_label: String,
    pub tag: isize,
}

impl NsButton {
    pub fn checkbox(title: impl Into<String>, state: bool) -> Self {
        let title_str = title.into();
        Self {
            accessibility_label: title_str.clone(),
            title: title_str,
            state,
            enabled: true,
            tool_tip: String::new(),
            tag: 0,
        }
    }

    pub fn push_button(title: impl Into<String>) -> Self {
        Self::checkbox(title, false)
    }
}

impl Default for NsButton {
    fn default() -> Self {
        Self::checkbox("", false)
    }
}

/// Pure-Rust representation of AppKit `NSSlider`.
#[derive(Debug, Clone, PartialEq)]
pub struct NsSlider {
    pub float_value: f64,
    pub min_value: f64,
    pub max_value: f64,
    pub enabled: bool,
    pub tag: isize,
}

impl NsSlider {
    pub fn new(float_value: f64, min_value: f64, max_value: f64, tag: isize) -> Self {
        let (lo, hi) = if min_value <= max_value {
            (min_value, max_value)
        } else {
            (max_value, min_value)
        };
        Self {
            float_value: float_value.clamp(lo, hi),
            min_value: lo,
            max_value: hi,
            enabled: true,
            tag,
        }
    }

    /// Sets the slider value clamped to `[min_value, max_value]`, returning an
    /// error for non-finite inputs.
    pub fn set_clamped(&mut self, value: f64) -> VlcResult<f64> {
        if !value.is_finite() {
            return Err(VlcError::InvalidArg("slider value must be finite".into()));
        }
        self.float_value = value.clamp(self.min_value, self.max_value);
        Ok(self.float_value)
    }
}

impl Default for NsSlider {
    fn default() -> Self {
        Self::new(0.0, 0.0, 1.0, 0)
    }
}

/// Pure-Rust representation of AppKit `NSTextField` (label or editable field).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NsTextField {
    pub string_value: String,
    pub enabled: bool,
    pub editable: bool,
    pub tag: isize,
}

impl NsTextField {
    pub fn label(text: impl Into<String>) -> Self {
        Self {
            string_value: text.into(),
            enabled: true,
            editable: false,
            tag: 0,
        }
    }

    pub fn value_field(text: impl Into<String>) -> Self {
        Self {
            string_value: text.into(),
            enabled: true,
            editable: true,
            tag: 0,
        }
    }
}

impl Default for NsTextField {
    fn default() -> Self {
        Self::label("")
    }
}

/// Pure-Rust representation of AppKit `NSPopUpButton`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NsPopUpButton {
    pub items: Vec<String>,
    pub selected_index: usize,
    pub enabled: bool,
    pub tag: isize,
}

impl NsPopUpButton {
    pub fn new(items: Vec<String>, selected_index: usize) -> Self {
        let clamped = if items.is_empty() {
            0
        } else {
            selected_index.min(items.len() - 1)
        };
        Self {
            items,
            selected_index: clamped,
            enabled: true,
            tag: 0,
        }
    }

    pub fn selected_title(&self) -> Option<&str> {
        self.items.get(self.selected_index).map(String::as_str)
    }
}

impl Default for NsPopUpButton {
    fn default() -> Self {
        Self::new(Vec::new(), 0)
    }
}

/// Pure-Rust representation of AppKit `NSSegmentedControl`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NsSegmentedControl {
    pub labels: Vec<String>,
    pub selected_segment: usize,
    pub enabled: bool,
}

impl NsSegmentedControl {
    pub fn new(labels: Vec<String>, selected_segment: usize) -> Self {
        let clamped = if labels.is_empty() {
            0
        } else {
            selected_segment.min(labels.len() - 1)
        };
        Self {
            labels,
            selected_segment: clamped,
            enabled: true,
        }
    }
}

impl Default for NsSegmentedControl {
    fn default() -> Self {
        Self::new(
            vec![
                "Equalizer".into(),
                "Compressor".into(),
                "Spatializer".into(),
                "Filter".into(),
            ],
            0,
        )
    }
}

/// Logical tab/segment in `segmentView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AudioEffectsSegment {
    Equalizer = 0,
    Compressor = 1,
    Spatializer = 2,
    Filter = 3,
    Advanced = 4,
}

/// Sender descriptor corresponding to Objective-C `id sender` on `IBAction`s.
#[derive(Debug, Clone, PartialEq)]
pub enum AudioEffectsSender {
    None,
    Tag(isize),
    FloatValue(f64),
    BoolValue(bool),
    Index(usize),
    Title(String),
    Vlc(VlcValue),
}

impl AudioEffectsSender {
    fn as_float(&self) -> Option<f64> {
        match self {
            Self::FloatValue(v) => Some(*v),
            Self::Vlc(VlcValue::Float(v)) => Some(f64::from(*v)),
            Self::Vlc(VlcValue::Int(v)) => Some(*v as f64),
            _ => None,
        }
    }

    fn as_bool(&self) -> Option<bool> {
        match self {
            Self::BoolValue(b) => Some(*b),
            Self::Vlc(VlcValue::Bool(b)) => Some(*b),
            Self::Vlc(VlcValue::Int(v)) => Some(*v != 0),
            _ => None,
        }
    }

    fn as_index(&self) -> Option<usize> {
        match self {
            Self::Index(i) => Some(*i),
            Self::Tag(t) if *t >= 0 => Some(*t as usize),
            Self::Vlc(VlcValue::Int(v)) if *v >= 0 => Some(*v as usize),
            _ => None,
        }
    }
}

impl Default for AudioEffectsSender {
    fn default() -> Self {
        Self::None
    }
}

/// Pure-Rust port of `@interface VLCAudioEffectsWindowController : NSWindowController`.
///
/// Mirrors every `IBOutlet` property and `IBAction` / lifecycle method from
/// `modules/gui/macosx/panels/VLCAudioEffectsWindowController.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcAudioEffectsWindowController {
    /// Whether the window controlled by `NSWindowController` is currently open.
    pub window_visible: bool,
    /// Optional popup panel controller (`@class VLCPopupPanelController`).
    pub popup_panel: Option<VlcPopupPanelController>,
    /// Optional text-field panel controller (`@class VLCTextfieldPanelController`).
    pub textfield_panel: Option<VlcTextfieldPanelController>,

    /* generic */
    pub segment_view: NsSegmentedControl,
    pub profile_popup: NsPopUpButton,
    pub apply_profile_checkbox: NsButton,

    /* Equalizer */
    pub equalizer_view: NsView,
    pub equalizer_enable_checkbox: NsButton,
    pub equalizer_two_pass_checkbox: NsButton,
    pub equalizer_preamp_label: NsTextField,
    pub equalizer_presets_popup: NsPopUpButton,
    pub equalizer_band1_slider: NsSlider,
    pub equalizer_band1_text_field: NsTextField,
    pub equalizer_band2_slider: NsSlider,
    pub equalizer_band2_text_field: NsTextField,
    pub equalizer_band3_slider: NsSlider,
    pub equalizer_band3_text_field: NsTextField,
    pub equalizer_band4_slider: NsSlider,
    pub equalizer_band4_text_field: NsTextField,
    pub equalizer_band5_slider: NsSlider,
    pub equalizer_band5_text_field: NsTextField,
    pub equalizer_band6_slider: NsSlider,
    pub equalizer_band6_text_field: NsTextField,
    pub equalizer_band7_slider: NsSlider,
    pub equalizer_band7_text_field: NsTextField,
    pub equalizer_band8_slider: NsSlider,
    pub equalizer_band8_text_field: NsTextField,
    pub equalizer_band9_slider: NsSlider,
    pub equalizer_band9_text_field: NsTextField,
    pub equalizer_band10_slider: NsSlider,
    pub equalizer_band10_text_field: NsTextField,
    pub equalizer_preamp_slider: NsSlider,

    /* Compressor */
    pub compressor_view: NsView,
    pub compressor_enable_checkbox: NsButton,
    pub compressor_reset_button: NsButton,
    pub compressor_band1_slider: NsSlider,
    pub compressor_band1_text_field: NsTextField,
    pub compressor_band1_label: NsTextField,
    pub compressor_band2_slider: NsSlider,
    pub compressor_band2_text_field: NsTextField,
    pub compressor_band2_label: NsTextField,
    pub compressor_band3_slider: NsSlider,
    pub compressor_band3_text_field: NsTextField,
    pub compressor_band3_label: NsTextField,
    pub compressor_band4_slider: NsSlider,
    pub compressor_band4_text_field: NsTextField,
    pub compressor_band4_label: NsTextField,
    pub compressor_band5_slider: NsSlider,
    pub compressor_band5_text_field: NsTextField,
    pub compressor_band5_label: NsTextField,
    pub compressor_band6_slider: NsSlider,
    pub compressor_band6_text_field: NsTextField,
    pub compressor_band6_label: NsTextField,
    pub compressor_band7_slider: NsSlider,
    pub compressor_band7_text_field: NsTextField,
    pub compressor_band7_label: NsTextField,

    /* Spatializer */
    pub spatializer_view: NsView,
    pub spatializer_enable_checkbox: NsButton,
    pub spatializer_reset_button: NsButton,
    pub spatializer_band1_slider: NsSlider,
    pub spatializer_band1_text_field: NsTextField,
    pub spatializer_band1_label: NsTextField,
    pub spatializer_band2_slider: NsSlider,
    pub spatializer_band2_text_field: NsTextField,
    pub spatializer_band2_label: NsTextField,
    pub spatializer_band3_slider: NsSlider,
    pub spatializer_band3_text_field: NsTextField,
    pub spatializer_band3_label: NsTextField,
    pub spatializer_band4_slider: NsSlider,
    pub spatializer_band4_text_field: NsTextField,
    pub spatializer_band4_label: NsTextField,
    pub spatializer_band5_slider: NsSlider,
    pub spatializer_band5_text_field: NsTextField,
    pub spatializer_band5_label: NsTextField,

    /* Filter */
    pub filter_head_phone_checkbox: NsButton,
    pub filter_norm_level_checkbox: NsButton,
    pub filter_norm_level_slider: NsSlider,
    pub filter_norm_level_label: NsTextField,
    pub filter_karaoke_checkbox: NsButton,
    pub filter_scale_tempo_checkbox: NsButton,
    pub filter_stereo_enhancer_checkbox: NsButton,

    /* Advanced */
    pub advanced_view: NsView,
    pub advanced_enable_pitch_check_box: NsButton,
    pub advanced_enable_stereo_pan_check_box: NsButton,
    pub advanced_reset_button: NsButton,
    pub advanced_pitch_slider: NsSlider,
    pub advanced_pitch_text_field: NsTextField,
    pub advanced_stereo_pan_slider: NsSlider,
    pub advanced_stereo_pan_text_field: NsTextField,
}

impl fmt::Display for VlcAudioEffectsWindowController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VlcAudioEffectsWindowController(visible={}, eq={}, comp={}, spat={}, norm={}, pitch={}, pan={})",
            self.window_visible,
            self.equalizer_enable_checkbox.state,
            self.compressor_enable_checkbox.state,
            self.spatializer_enable_checkbox.state,
            self.filter_norm_level_checkbox.state,
            self.advanced_enable_pitch_check_box.state,
            self.advanced_enable_stereo_pan_check_box.state,
        )
    }
}

/// Default compressor parameter specifications: `(default, min, max, label, formatted)`.
const COMPRESSOR_BAND_SPECS: [(f64, f64, f64, &str); COMPRESSOR_BAND_COUNT] = [
    (0.0, 0.0, 1.0, "RMS/peak"),
    (25.0, 1.5, 400.0, "Attack"),
    (100.0, 2.0, 800.0, "Release"),
    (-11.0, -30.0, 0.0, "Threshold"),
    (8.0, 1.0, 20.0, "Ratio"),
    (2.5, 1.0, 10.0, "Knee radius"),
    (7.0, 0.0, 24.0, "Makeup gain"),
];

/// Default spatializer parameter specifications: `(default, min, max, label)`.
const SPATIALIZER_BAND_SPECS: [(f64, f64, f64, &str); SPATIALIZER_BAND_COUNT] = [
    (0.85, 0.0, 1.1, "Size"),
    (1.0, 0.0, 10.0, "Width"),
    (0.4, 0.0, 1.0, "Wet"),
    (0.5, 0.0, 1.0, "Dry"),
    (0.5, 0.0, 1.0, "Damp"),
];

impl Default for VlcAudioEffectsWindowController {
    fn default() -> Self {
        let eq_slider = |tag: isize| NsSlider::new(0.0, -20.0, 20.0, tag);
        let eq_field = || NsTextField::label("0.0 dB");
        let comp_slider = |idx: usize| {
            let (def, min, max, _) = COMPRESSOR_BAND_SPECS[idx];
            NsSlider::new(def, min, max, idx as isize)
        };
        let comp_field = |idx: usize| NsTextField::label(format!("{:.1}", COMPRESSOR_BAND_SPECS[idx].0));
        let comp_label = |idx: usize| NsTextField::label(COMPRESSOR_BAND_SPECS[idx].3);
        let spat_slider = |idx: usize| {
            let (def, min, max, _) = SPATIALIZER_BAND_SPECS[idx];
            NsSlider::new(def, min, max, idx as isize)
        };
        let spat_field = |idx: usize| NsTextField::label(format!("{:.2}", SPATIALIZER_BAND_SPECS[idx].0));
        let spat_label = |idx: usize| NsTextField::label(SPATIALIZER_BAND_SPECS[idx].3);

        Self {
            window_visible: false,
            popup_panel: None,
            textfield_panel: None,

            segment_view: NsSegmentedControl::default(),
            profile_popup: NsPopUpButton::new(vec!["Default".into()], 0),
            apply_profile_checkbox: NsButton::checkbox("Apply profile at next launch", false),

            equalizer_view: NsView::new("equalizerView"),
            equalizer_enable_checkbox: NsButton::checkbox("Enable", false),
            equalizer_two_pass_checkbox: NsButton::checkbox("2 Pass", false),
            equalizer_preamp_label: NsTextField::label("Preamp"),
            equalizer_presets_popup: NsPopUpButton::new(vec!["Flat".into()], 0),
            equalizer_band1_slider: eq_slider(0),
            equalizer_band1_text_field: eq_field(),
            equalizer_band2_slider: eq_slider(1),
            equalizer_band2_text_field: eq_field(),
            equalizer_band3_slider: eq_slider(2),
            equalizer_band3_text_field: eq_field(),
            equalizer_band4_slider: eq_slider(3),
            equalizer_band4_text_field: eq_field(),
            equalizer_band5_slider: eq_slider(4),
            equalizer_band5_text_field: eq_field(),
            equalizer_band6_slider: eq_slider(5),
            equalizer_band6_text_field: eq_field(),
            equalizer_band7_slider: eq_slider(6),
            equalizer_band7_text_field: eq_field(),
            equalizer_band8_slider: eq_slider(7),
            equalizer_band8_text_field: eq_field(),
            equalizer_band9_slider: eq_slider(8),
            equalizer_band9_text_field: eq_field(),
            equalizer_band10_slider: eq_slider(9),
            equalizer_band10_text_field: eq_field(),
            equalizer_preamp_slider: NsSlider::new(12.0, -20.0, 20.0, 10),

            compressor_view: NsView::new("compressorView"),
            compressor_enable_checkbox: NsButton::checkbox("Enable", false),
            compressor_reset_button: NsButton::push_button("Reset"),
            compressor_band1_slider: comp_slider(0),
            compressor_band1_text_field: comp_field(0),
            compressor_band1_label: comp_label(0),
            compressor_band2_slider: comp_slider(1),
            compressor_band2_text_field: comp_field(1),
            compressor_band2_label: comp_label(1),
            compressor_band3_slider: comp_slider(2),
            compressor_band3_text_field: comp_field(2),
            compressor_band3_label: comp_label(2),
            compressor_band4_slider: comp_slider(3),
            compressor_band4_text_field: comp_field(3),
            compressor_band4_label: comp_label(3),
            compressor_band5_slider: comp_slider(4),
            compressor_band5_text_field: comp_field(4),
            compressor_band5_label: comp_label(4),
            compressor_band6_slider: comp_slider(5),
            compressor_band6_text_field: comp_field(5),
            compressor_band6_label: comp_label(5),
            compressor_band7_slider: comp_slider(6),
            compressor_band7_text_field: comp_field(6),
            compressor_band7_label: comp_label(6),

            spatializer_view: NsView::new("spatializerView"),
            spatializer_enable_checkbox: NsButton::checkbox("Enable", false),
            spatializer_reset_button: NsButton::push_button("Reset"),
            spatializer_band1_slider: spat_slider(0),
            spatializer_band1_text_field: spat_field(0),
            spatializer_band1_label: spat_label(0),
            spatializer_band2_slider: spat_slider(1),
            spatializer_band2_text_field: spat_field(1),
            spatializer_band2_label: spat_label(1),
            spatializer_band3_slider: spat_slider(2),
            spatializer_band3_text_field: spat_field(2),
            spatializer_band3_label: spat_label(2),
            spatializer_band4_slider: spat_slider(3),
            spatializer_band4_text_field: spat_field(3),
            spatializer_band4_label: spat_label(3),
            spatializer_band5_slider: spat_slider(4),
            spatializer_band5_text_field: spat_field(4),
            spatializer_band5_label: spat_label(4),

            filter_head_phone_checkbox: NsButton::checkbox("Headphone virtualization", false),
            filter_norm_level_checkbox: NsButton::checkbox("Volume normalization", false),
            filter_norm_level_slider: NsSlider::new(2.0, 0.0, 10.0, 0),
            filter_norm_level_label: NsTextField::label("2.0"),
            filter_karaoke_checkbox: NsButton::checkbox("Karaoke", false),
            filter_scale_tempo_checkbox: NsButton::checkbox("Scale tempo", false),
            filter_stereo_enhancer_checkbox: NsButton::checkbox("Stereo enhancer", false),

            advanced_view: NsView::new("advancedView"),
            advanced_enable_pitch_check_box: NsButton::checkbox("Pitch", false),
            advanced_enable_stereo_pan_check_box: NsButton::checkbox("Stereo pan", false),
            advanced_reset_button: NsButton::push_button("Reset"),
            advanced_pitch_slider: NsSlider::new(0.0, -12.0, 12.0, 0),
            advanced_pitch_text_field: NsTextField::label("0.0"),
            advanced_stereo_pan_slider: NsSlider::new(0.5, 0.0, 1.0, 1),
            advanced_stereo_pan_text_field: NsTextField::label("0.50"),
        }
    }
}

/// Action contract matching every `- (IBAction)` and `- (void)` selector in
/// `VLCAudioEffectsWindowController.h`.
pub trait VlcAudioEffectsWindowControllerActions {
    /* generic */
    fn profile_selector_action(&mut self, sender: &AudioEffectsSender) -> VlcResult<()>;
    fn apply_profile_checkbox_changed(&mut self, sender: &AudioEffectsSender) -> VlcResult<()>;
    fn toggle_window(&mut self, sender: &AudioEffectsSender);

    /* Equalizer */
    fn equalizer_band_slider_updated(&mut self, sender: &AudioEffectsSender) -> VlcResult<()>;
    fn equalizer_change_preset(&mut self, sender: &AudioEffectsSender) -> VlcResult<()>;
    fn equalizer_enable(&mut self, sender: &AudioEffectsSender) -> VlcResult<()>;
    fn equalizer_pre_amp_slider_updated(&mut self, sender: &AudioEffectsSender) -> VlcResult<()>;
    fn equalizer_two_pass(&mut self, sender: &AudioEffectsSender) -> VlcResult<()>;

    /* Compressor */
    fn reset_compressor_values(&mut self, sender: &AudioEffectsSender) -> VlcResult<()>;
    fn compressor_enable(&mut self, sender: &AudioEffectsSender) -> VlcResult<()>;
    fn compressor_slider_updated(&mut self, sender: &AudioEffectsSender) -> VlcResult<()>;

    /* Spatializer */
    fn reset_spatializer_values(&mut self, sender: &AudioEffectsSender) -> VlcResult<()>;
    fn spatializer_enable(&mut self, sender: &AudioEffectsSender) -> VlcResult<()>;
    fn spatializer_slider_updated(&mut self, sender: &AudioEffectsSender) -> VlcResult<()>;

    /* Filter */
    fn filter_enable_head_phone_virt(&mut self, sender: &AudioEffectsSender) -> VlcResult<()>;
    fn filter_enable_volume_norm(&mut self, sender: &AudioEffectsSender) -> VlcResult<()>;
    fn filter_volume_norm_slider_updated(&mut self, sender: &AudioEffectsSender) -> VlcResult<()>;
    fn filter_enable_karaoke(&mut self, sender: &AudioEffectsSender) -> VlcResult<()>;
    fn filter_enable_scale_tempo(&mut self, sender: &AudioEffectsSender) -> VlcResult<()>;
    fn filter_enable_stereo_enhancer(&mut self, sender: &AudioEffectsSender) -> VlcResult<()>;

    /* Advanced */
    fn reset_advanced_values(&mut self, sender: &AudioEffectsSender) -> VlcResult<()>;
    fn advanced_pitch_slider_updated(&mut self, sender: &AudioEffectsSender) -> VlcResult<()>;
    fn advanced_stereo_pan_slider_updated(&mut self, sender: &AudioEffectsSender) -> VlcResult<()>;
    fn advanced_enable_pitch_action(&mut self, sender: &AudioEffectsSender) -> VlcResult<()>;
    fn advanced_enable_stereo_pan_action(&mut self, sender: &AudioEffectsSender) -> VlcResult<()>;
}

impl VlcAudioEffectsWindowController {
    /// Creates a new controller initialized with VLC's default outlet ranges and values.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns mutable references to `(slider, text_field)` for equalizer band `index` (`0..10`).
    pub fn equalizer_band_mut(&mut self, index: usize) -> Option<(&mut NsSlider, &mut NsTextField)> {
        match index {
            0 => Some((&mut self.equalizer_band1_slider, &mut self.equalizer_band1_text_field)),
            1 => Some((&mut self.equalizer_band2_slider, &mut self.equalizer_band2_text_field)),
            2 => Some((&mut self.equalizer_band3_slider, &mut self.equalizer_band3_text_field)),
            3 => Some((&mut self.equalizer_band4_slider, &mut self.equalizer_band4_text_field)),
            4 => Some((&mut self.equalizer_band5_slider, &mut self.equalizer_band5_text_field)),
            5 => Some((&mut self.equalizer_band6_slider, &mut self.equalizer_band6_text_field)),
            6 => Some((&mut self.equalizer_band7_slider, &mut self.equalizer_band7_text_field)),
            7 => Some((&mut self.equalizer_band8_slider, &mut self.equalizer_band8_text_field)),
            8 => Some((&mut self.equalizer_band9_slider, &mut self.equalizer_band9_text_field)),
            9 => Some((&mut self.equalizer_band10_slider, &mut self.equalizer_band10_text_field)),
            _ => None,
        }
    }

    /// Returns mutable references to `(slider, text_field, label)` for compressor band `index` (`0..7`).
    pub fn compressor_band_mut(
        &mut self,
        index: usize,
    ) -> Option<(&mut NsSlider, &mut NsTextField, &mut NsTextField)> {
        match index {
            0 => Some((
                &mut self.compressor_band1_slider,
                &mut self.compressor_band1_text_field,
                &mut self.compressor_band1_label,
            )),
            1 => Some((
                &mut self.compressor_band2_slider,
                &mut self.compressor_band2_text_field,
                &mut self.compressor_band2_label,
            )),
            2 => Some((
                &mut self.compressor_band3_slider,
                &mut self.compressor_band3_text_field,
                &mut self.compressor_band3_label,
            )),
            3 => Some((
                &mut self.compressor_band4_slider,
                &mut self.compressor_band4_text_field,
                &mut self.compressor_band4_label,
            )),
            4 => Some((
                &mut self.compressor_band5_slider,
                &mut self.compressor_band5_text_field,
                &mut self.compressor_band5_label,
            )),
            5 => Some((
                &mut self.compressor_band6_slider,
                &mut self.compressor_band6_text_field,
                &mut self.compressor_band6_label,
            )),
            6 => Some((
                &mut self.compressor_band7_slider,
                &mut self.compressor_band7_text_field,
                &mut self.compressor_band7_label,
            )),
            _ => None,
        }
    }

    /// Returns mutable references to `(slider, text_field, label)` for spatializer band `index` (`0..5`).
    pub fn spatializer_band_mut(
        &mut self,
        index: usize,
    ) -> Option<(&mut NsSlider, &mut NsTextField, &mut NsTextField)> {
        match index {
            0 => Some((
                &mut self.spatializer_band1_slider,
                &mut self.spatializer_band1_text_field,
                &mut self.spatializer_band1_label,
            )),
            1 => Some((
                &mut self.spatializer_band2_slider,
                &mut self.spatializer_band2_text_field,
                &mut self.spatializer_band2_label,
            )),
            2 => Some((
                &mut self.spatializer_band3_slider,
                &mut self.spatializer_band3_text_field,
                &mut self.spatializer_band3_label,
            )),
            3 => Some((
                &mut self.spatializer_band4_slider,
                &mut self.spatializer_band4_text_field,
                &mut self.spatializer_band4_label,
            )),
            4 => Some((
                &mut self.spatializer_band5_slider,
                &mut self.spatializer_band5_text_field,
                &mut self.spatializer_band5_label,
            )),
            _ => None,
        }
    }

    fn sync_equalizer_enabled(&mut self) {
        let enabled = self.equalizer_enable_checkbox.state;
        self.equalizer_two_pass_checkbox.enabled = enabled;
        self.equalizer_presets_popup.enabled = enabled;
        self.equalizer_preamp_slider.enabled = enabled;
        self.equalizer_preamp_label.enabled = enabled;
        for idx in 0..EQUALIZER_BAND_COUNT {
            if let Some((slider, field)) = self.equalizer_band_mut(idx) {
                slider.enabled = enabled;
                field.enabled = enabled;
            }
        }
    }

    fn sync_compressor_enabled(&mut self) {
        let enabled = self.compressor_enable_checkbox.state;
        self.compressor_reset_button.enabled = enabled;
        for idx in 0..COMPRESSOR_BAND_COUNT {
            if let Some((slider, field, label)) = self.compressor_band_mut(idx) {
                slider.enabled = enabled;
                field.enabled = enabled;
                label.enabled = enabled;
            }
        }
    }

    fn sync_spatializer_enabled(&mut self) {
        let enabled = self.spatializer_enable_checkbox.state;
        self.spatializer_reset_button.enabled = enabled;
        for idx in 0..SPATIALIZER_BAND_COUNT {
            if let Some((slider, field, label)) = self.spatializer_band_mut(idx) {
                slider.enabled = enabled;
                field.enabled = enabled;
                label.enabled = enabled;
            }
        }
    }
}

impl VlcAudioEffectsWindowControllerActions for VlcAudioEffectsWindowController {
    fn profile_selector_action(&mut self, sender: &AudioEffectsSender) -> VlcResult<()> {
        if let Some(idx) = sender.as_index() {
            if idx >= self.profile_popup.items.len() {
                return Err(VlcError::InvalidArg(format!(
                    "profile index {idx} out of range"
                )));
            }
            self.profile_popup.selected_index = idx;
        }
        Ok(())
    }

    fn apply_profile_checkbox_changed(&mut self, sender: &AudioEffectsSender) -> VlcResult<()> {
        if let Some(b) = sender.as_bool() {
            self.apply_profile_checkbox.state = b;
        } else {
            self.apply_profile_checkbox.state = !self.apply_profile_checkbox.state;
        }
        Ok(())
    }

    fn toggle_window(&mut self, _sender: &AudioEffectsSender) {
        self.window_visible = !self.window_visible;
    }

    fn equalizer_band_slider_updated(&mut self, sender: &AudioEffectsSender) -> VlcResult<()> {
        let idx = sender.as_index().unwrap_or(0);
        let (slider, field) = self.equalizer_band_mut(idx).ok_or_else(|| {
            VlcError::InvalidArg(format!("invalid equalizer band index {idx}"))
        })?;
        if let Some(val) = sender.as_float() {
            slider.set_clamped(val)?;
        }
        field.string_value = format!("{:.1} dB", slider.float_value);
        Ok(())
    }

    fn equalizer_change_preset(&mut self, sender: &AudioEffectsSender) -> VlcResult<()> {
        if let Some(idx) = sender.as_index() {
            if idx >= self.equalizer_presets_popup.items.len() {
                return Err(VlcError::InvalidArg(format!(
                    "preset index {idx} out of range"
                )));
            }
            self.equalizer_presets_popup.selected_index = idx;
        }
        Ok(())
    }

    fn equalizer_enable(&mut self, sender: &AudioEffectsSender) -> VlcResult<()> {
        self.equalizer_enable_checkbox.state =
            sender.as_bool().unwrap_or(!self.equalizer_enable_checkbox.state);
        self.sync_equalizer_enabled();
        Ok(())
    }

    fn equalizer_pre_amp_slider_updated(&mut self, sender: &AudioEffectsSender) -> VlcResult<()> {
        if let Some(val) = sender.as_float() {
            self.equalizer_preamp_slider.set_clamped(val)?;
        }
        self.equalizer_preamp_label.string_value =
            format!("Preamp ({:.1} dB)", self.equalizer_preamp_slider.float_value);
        Ok(())
    }

    fn equalizer_two_pass(&mut self, sender: &AudioEffectsSender) -> VlcResult<()> {
        self.equalizer_two_pass_checkbox.state =
            sender.as_bool().unwrap_or(!self.equalizer_two_pass_checkbox.state);
        Ok(())
    }

    fn reset_compressor_values(&mut self, _sender: &AudioEffectsSender) -> VlcResult<()> {
        for (idx, &(def, _, _, _)) in COMPRESSOR_BAND_SPECS.iter().enumerate() {
            if let Some((slider, field, _)) = self.compressor_band_mut(idx) {
                slider.set_clamped(def)?;
                field.string_value = format!("{:.1}", slider.float_value);
            }
        }
        Ok(())
    }

    fn compressor_enable(&mut self, sender: &AudioEffectsSender) -> VlcResult<()> {
        self.compressor_enable_checkbox.state =
            sender.as_bool().unwrap_or(!self.compressor_enable_checkbox.state);
        self.sync_compressor_enabled();
        Ok(())
    }

    fn compressor_slider_updated(&mut self, sender: &AudioEffectsSender) -> VlcResult<()> {
        let idx = sender.as_index().unwrap_or(0);
        let (slider, field, _) = self.compressor_band_mut(idx).ok_or_else(|| {
            VlcError::InvalidArg(format!("invalid compressor band index {idx}"))
        })?;
        if let Some(val) = sender.as_float() {
            slider.set_clamped(val)?;
        }
        field.string_value = format!("{:.1}", slider.float_value);
        Ok(())
    }

    fn reset_spatializer_values(&mut self, _sender: &AudioEffectsSender) -> VlcResult<()> {
        for (idx, &(def, _, _, _)) in SPATIALIZER_BAND_SPECS.iter().enumerate() {
            if let Some((slider, field, _)) = self.spatializer_band_mut(idx) {
                slider.set_clamped(def)?;
                field.string_value = format!("{:.2}", slider.float_value);
            }
        }
        Ok(())
    }

    fn spatializer_enable(&mut self, sender: &AudioEffectsSender) -> VlcResult<()> {
        self.spatializer_enable_checkbox.state =
            sender.as_bool().unwrap_or(!self.spatializer_enable_checkbox.state);
        self.sync_spatializer_enabled();
        Ok(())
    }

    fn spatializer_slider_updated(&mut self, sender: &AudioEffectsSender) -> VlcResult<()> {
        let idx = sender.as_index().unwrap_or(0);
        let (slider, field, _) = self.spatializer_band_mut(idx).ok_or_else(|| {
            VlcError::InvalidArg(format!("invalid spatializer band index {idx}"))
        })?;
        if let Some(val) = sender.as_float() {
            slider.set_clamped(val)?;
        }
        field.string_value = format!("{:.2}", slider.float_value);
        Ok(())
    }

    fn filter_enable_head_phone_virt(&mut self, sender: &AudioEffectsSender) -> VlcResult<()> {
        self.filter_head_phone_checkbox.state =
            sender.as_bool().unwrap_or(!self.filter_head_phone_checkbox.state);
        Ok(())
    }

    fn filter_enable_volume_norm(&mut self, sender: &AudioEffectsSender) -> VlcResult<()> {
        let enabled = sender
            .as_bool()
            .unwrap_or(!self.filter_norm_level_checkbox.state);
        self.filter_norm_level_checkbox.state = enabled;
        self.filter_norm_level_slider.enabled = enabled;
        self.filter_norm_level_label.enabled = enabled;
        Ok(())
    }

    fn filter_volume_norm_slider_updated(&mut self, sender: &AudioEffectsSender) -> VlcResult<()> {
        if let Some(val) = sender.as_float() {
            self.filter_norm_level_slider.set_clamped(val)?;
        }
        self.filter_norm_level_label.string_value =
            format!("{:.1}", self.filter_norm_level_slider.float_value);
        Ok(())
    }

    fn filter_enable_karaoke(&mut self, sender: &AudioEffectsSender) -> VlcResult<()> {
        self.filter_karaoke_checkbox.state =
            sender.as_bool().unwrap_or(!self.filter_karaoke_checkbox.state);
        Ok(())
    }

    fn filter_enable_scale_tempo(&mut self, sender: &AudioEffectsSender) -> VlcResult<()> {
        self.filter_scale_tempo_checkbox.state =
            sender.as_bool().unwrap_or(!self.filter_scale_tempo_checkbox.state);
        Ok(())
    }

    fn filter_enable_stereo_enhancer(&mut self, sender: &AudioEffectsSender) -> VlcResult<()> {
        self.filter_stereo_enhancer_checkbox.state = sender
            .as_bool()
            .unwrap_or(!self.filter_stereo_enhancer_checkbox.state);
        Ok(())
    }

    fn reset_advanced_values(&mut self, _sender: &AudioEffectsSender) -> VlcResult<()> {
        self.advanced_pitch_slider.set_clamped(0.0)?;
        self.advanced_pitch_text_field.string_value = "0.0".into();
        self.advanced_stereo_pan_slider.set_clamped(0.5)?;
        self.advanced_stereo_pan_text_field.string_value = "0.50".into();
        Ok(())
    }

    fn advanced_pitch_slider_updated(&mut self, sender: &AudioEffectsSender) -> VlcResult<()> {
        if let Some(val) = sender.as_float() {
            self.advanced_pitch_slider.set_clamped(val)?;
        }
        self.advanced_pitch_text_field.string_value =
            format!("{:.1}", self.advanced_pitch_slider.float_value);
        Ok(())
    }

    fn advanced_stereo_pan_slider_updated(&mut self, sender: &AudioEffectsSender) -> VlcResult<()> {
        if let Some(val) = sender.as_float() {
            self.advanced_stereo_pan_slider.set_clamped(val)?;
        }
        self.advanced_stereo_pan_text_field.string_value =
            format!("{:.2}", self.advanced_stereo_pan_slider.float_value);
        Ok(())
    }

    fn advanced_enable_pitch_action(&mut self, sender: &AudioEffectsSender) -> VlcResult<()> {
        let enabled = sender
            .as_bool()
            .unwrap_or(!self.advanced_enable_pitch_check_box.state);
        self.advanced_enable_pitch_check_box.state = enabled;
        self.advanced_pitch_slider.enabled = enabled;
        self.advanced_pitch_text_field.enabled = enabled;
        Ok(())
    }

    fn advanced_enable_stereo_pan_action(&mut self, sender: &AudioEffectsSender) -> VlcResult<()> {
        let enabled = sender
            .as_bool()
            .unwrap_or(!self.advanced_enable_stereo_pan_check_box.state);
        self.advanced_enable_stereo_pan_check_box.state = enabled;
        self.advanced_stereo_pan_slider.enabled = enabled;
        self.advanced_stereo_pan_text_field.enabled = enabled;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_outlet_ranges_and_initial_values() {
        let ctrl = VlcAudioEffectsWindowController::new();
        assert!(!ctrl.window_visible);
        assert_eq!(ctrl.equalizer_band1_slider.min_value, -20.0);
        assert_eq!(ctrl.equalizer_band10_slider.max_value, 20.0);
        assert_eq!(ctrl.equalizer_preamp_slider.float_value, 12.0);
        assert_eq!(ctrl.compressor_band4_slider.float_value, -11.0);
        assert_eq!(ctrl.spatializer_band1_slider.float_value, 0.85);
        assert_eq!(ctrl.filter_norm_level_slider.float_value, 2.0);
        assert_eq!(ctrl.advanced_pitch_slider.float_value, 0.0);
        assert_eq!(ctrl.advanced_stereo_pan_slider.float_value, 0.5);
    }

    #[test]
    fn test_equalizer_band_and_preamp_actions() {
        let mut ctrl = VlcAudioEffectsWindowController::new();
        ctrl.equalizer_enable(&AudioEffectsSender::BoolValue(true))
            .unwrap();
        assert!(ctrl.equalizer_enable_checkbox.state);
        assert!(ctrl.equalizer_band5_slider.enabled);

        ctrl.equalizer_band5_slider.set_clamped(6.5).unwrap();
        ctrl.equalizer_band_slider_updated(&AudioEffectsSender::Tag(4))
            .unwrap();
        assert_eq!(ctrl.equalizer_band5_text_field.string_value, "6.5 dB");

        ctrl.equalizer_pre_amp_slider_updated(&AudioEffectsSender::FloatValue(25.0))
            .unwrap();
        assert_eq!(ctrl.equalizer_preamp_slider.float_value, 20.0);
        assert_eq!(ctrl.equalizer_preamp_label.string_value, "Preamp (20.0 dB)");
    }

    #[test]
    fn test_compressor_spatializer_and_advanced_resets() {
        let mut ctrl = VlcAudioEffectsWindowController::new();
        ctrl.compressor_band2_slider.set_clamped(150.0).unwrap();
        ctrl.spatializer_band3_slider.set_clamped(0.95).unwrap();
        ctrl.advanced_pitch_slider_updated(&AudioEffectsSender::FloatValue(5.0))
            .unwrap();
        ctrl.advanced_stereo_pan_slider_updated(&AudioEffectsSender::FloatValue(0.2))
            .unwrap();

        ctrl.reset_compressor_values(&AudioEffectsSender::None).unwrap();
        ctrl.reset_spatializer_values(&AudioEffectsSender::None).unwrap();
        ctrl.reset_advanced_values(&AudioEffectsSender::None).unwrap();

        assert_eq!(ctrl.compressor_band2_slider.float_value, 25.0);
        assert_eq!(ctrl.spatializer_band3_slider.float_value, 0.4);
        assert_eq!(ctrl.advanced_pitch_slider.float_value, 0.0);
        assert_eq!(ctrl.advanced_stereo_pan_slider.float_value, 0.5);
    }

    #[test]
    fn test_window_toggle_filter_actions_and_validation() {
        let mut ctrl = VlcAudioEffectsWindowController::new();
        ctrl.toggle_window(&AudioEffectsSender::None);
        assert!(ctrl.window_visible);
        ctrl.toggle_window(&AudioEffectsSender::None);
        assert!(!ctrl.window_visible);

        ctrl.filter_enable_volume_norm(&AudioEffectsSender::BoolValue(true))
            .unwrap();
        ctrl.filter_volume_norm_slider_updated(&AudioEffectsSender::FloatValue(4.2))
            .unwrap();
        assert_eq!(ctrl.filter_norm_level_label.string_value, "4.2");

        let err = ctrl.equalizer_band_slider_updated(&AudioEffectsSender::Tag(99));
        assert!(matches!(err, Err(VlcError::InvalidArg(_))));
        let nan_err = ctrl.advanced_pitch_slider.set_clamped(f64::NAN);
        assert!(matches!(nan_err, Err(VlcError::InvalidArg(_))));
    }
}
