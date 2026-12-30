//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/extended/extended_panels.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/dialogs/extended/extended_panels.hpp`
//! - Copyright (C) 2006 the VideoLAN team
//! - Authors: Clément Stenac, Antoine Cellerier
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! This module provides pure-Rust state models, parameter representations,
//! filter-string manipulators, slider scaling math, and synchronization
//! controllers corresponding to the Qt extended panels declarations.

use std::collections::BTreeMap;
use std::ops::{Deref, DerefMut};

use crate::prelude::*;

/// Number of equalizer frequency bands (`#define BANDS 10`).
pub const BANDS: usize = 10;

/// Helper to add or remove a colon-separated filter token (`changeVFiltersString`).
fn update_colon_filter_list(filters: &mut Vec<String>, name: &str, add: bool) {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return;
    }
    if add {
        if !filters.iter().any(|existing| existing == trimmed) {
            filters.push(trimmed.to_string());
        }
    } else {
        filters.retain(|existing| existing != trimmed);
    }
}

/// Crop margins tracked by `ExtVideo::cropChange`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CropMargins {
    pub top: i32,
    pub bottom: i32,
    pub left: i32,
    pub right: i32,
}

/// Extended Video Effects panel controller (`ExtVideo`).
#[derive(Debug, Clone, Default)]
pub struct ExtVideo {
    /// Active video filter chain (`video-filter`, colon-separated in VLC).
    pub video_filters: Vec<String>,
    /// Per-module filter options (`module -> option -> value`).
    pub filter_options: BTreeMap<String, BTreeMap<String, VlcValue>>,
    /// Combo-box items keyed by widget/control name.
    pub combo_items: BTreeMap<String, Vec<(String, VlcValue)>>,
    /// Widget values keyed by widget/control name.
    pub widget_values: BTreeMap<String, VlcValue>,
    /// Formatted slider labels keyed by slider name.
    pub slider_labels: BTreeMap<String, String>,
    /// Active crop margins.
    pub crop: CropMargins,
    /// Path to logo overlay image (`logo-file`).
    pub logo_file: String,
    /// Path to erase mask image (`erase-mask`).
    pub erase_file: String,
    /// Pending `configChanged(QString, QVariant)` events.
    pub config_changes: Vec<(String, VlcValue)>,
}

impl ExtVideo {
    /// Creates a new `ExtVideo` panel controller.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the colon-joined `video-filter` string.
    pub fn vfilters_string(&self) -> String {
        self.video_filters.join(":")
    }

    /// Initializes combo box items for a named widget (`initComboBoxItems`).
    pub fn init_combo_box_items(&mut self, widget_name: &str, items: Vec<(String, VlcValue)>) {
        self.combo_items.insert(widget_name.to_string(), items);
    }

    /// Sets the cached value of a named widget (`setWidgetValue`).
    pub fn set_widget_value(&mut self, widget_name: &str, value: VlcValue) {
        self.widget_values.insert(widget_name.to_string(), value);
    }

    /// Formats and stores a slider value label (`setupSliderValueLabel`).
    pub fn setup_slider_value_label(&mut self, slider_name: &str, value: i32) -> String {
        let formatted = value.to_string();
        self.slider_labels
            .insert(slider_name.to_string(), formatted.clone());
        formatted
    }

    /// Resets transient video filter state (`clean`).
    pub fn clean(&mut self) {
        self.crop = CropMargins::default();
        self.widget_values.clear();
        self.slider_labels.clear();
    }

    /// Sets a filter option on a video filter module (`setFilterOption`).
    pub fn set_filter_option(
        &mut self,
        module: &str,
        option: &str,
        int_val: Option<i64>,
        float_val: Option<f32>,
        str_val: Option<&str>,
    ) -> VlcResult<()> {
        if module.trim().is_empty() || option.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "module and option names must be non-empty".to_string(),
            ));
        }
        let val = if let Some(s) = str_val {
            VlcValue::String(s.to_string())
        } else if let Some(f) = float_val {
            VlcValue::Float(f)
        } else if let Some(i) = int_val {
            VlcValue::Int(i)
        } else {
            VlcValue::Void
        };

        self.filter_options
            .entry(module.to_string())
            .or_default()
            .insert(option.to_string(), val.clone());
        self.config_changes.push((option.to_string(), val));
        Ok(())
    }

    /// Adds or removes a video filter in the active filter chain (`changeVFiltersString`).
    pub fn change_vfilters_string(&mut self, name: &str, add: bool) {
        update_colon_filter_list(&mut self.video_filters, name, add);
    }

    /// Synchronizes enabled filter checkboxes (`updateFilters`).
    pub fn update_filters(&mut self, enabled_filters: &[(&str, bool)]) {
        for &(name, enabled) in enabled_filters {
            self.change_vfilters_string(name, enabled);
        }
    }

    /// Batch-applies filter option updates (`updateFilterOptions`).
    pub fn update_filter_options(
        &mut self,
        module: &str,
        updates: &[(&str, VlcValue)],
    ) -> VlcResult<()> {
        if module.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "module name must be non-empty".to_string(),
            ));
        }
        let mod_map = self.filter_options.entry(module.to_string()).or_default();
        for (option, value) in updates {
            if option.trim().is_empty() {
                return Err(VlcError::InvalidArg(
                    "option name must be non-empty".to_string(),
                ));
            }
            mod_map.insert((*option).to_string(), value.clone());
            self.config_changes
                .push(((*option).to_string(), value.clone()));
        }
        Ok(())
    }

    /// Updates crop margins and enables/disables the `croppadd` filter (`cropChange`).
    pub fn crop_change(&mut self, top: i32, bottom: i32, left: i32, right: i32) -> VlcResult<()> {
        if top < 0 || bottom < 0 || left < 0 || right < 0 {
            return Err(VlcError::InvalidArg(
                "crop margins must be non-negative".to_string(),
            ));
        }
        self.crop = CropMargins {
            top,
            bottom,
            left,
            right,
        };
        let active = top > 0 || bottom > 0 || left > 0 || right > 0;
        self.change_vfilters_string("croppadd", active);
        self.set_filter_option("croppadd", "croppadd-croptop", Some(i64::from(top)), None, None)?;
        self.set_filter_option(
            "croppadd",
            "croppadd-cropbottom",
            Some(i64::from(bottom)),
            None,
            None,
        )?;
        self.set_filter_option("croppadd", "croppadd-cropleft", Some(i64::from(left)), None, None)?;
        self.set_filter_option(
            "croppadd",
            "croppadd-cropright",
            Some(i64::from(right)),
            None,
            None,
        )?;
        Ok(())
    }

    /// Sets the logo overlay file path (`browseLogo`).
    pub fn browse_logo(&mut self, path: impl Into<String>) -> VlcResult<()> {
        let path = path.into();
        self.logo_file = path.clone();
        self.set_filter_option("logo", "logo-file", None, None, Some(&path))
    }

    /// Sets the erase mask file path (`browseEraseFile`).
    pub fn browse_erase_file(&mut self, path: impl Into<String>) -> VlcResult<()> {
        let path = path.into();
        self.erase_file = path.clone();
        self.set_filter_option("erase", "erase-mask", None, None, Some(&path))
    }

    /// Drains pending `configChanged` events.
    pub fn take_config_changes(&mut self) -> Vec<(String, VlcValue)> {
        std::mem::take(&mut self.config_changes)
    }
}

/// A V4L2 control entry exposed by `ExtV4l2`.
#[derive(Debug, Clone, PartialEq)]
pub struct V4l2Control {
    pub name: String,
    pub min: i32,
    pub max: i32,
    pub step: i32,
    pub default_value: VlcValue,
    pub value: VlcValue,
}

/// Video4Linux2 controls panel (`ExtV4l2`).
#[derive(Debug, Clone, Default)]
pub struct ExtV4l2 {
    pub controls: BTreeMap<String, V4l2Control>,
    pub help_text: String,
    pub visible: bool,
}

impl ExtV4l2 {
    /// Creates a new `ExtV4l2` panel controller.
    pub fn new() -> Self {
        Self {
            controls: BTreeMap::new(),
            help_text: String::new(),
            visible: false,
        }
    }

    /// Handles widget show visibility (`showEvent`) and refreshes controls.
    pub fn show_event(&mut self) {
        self.visible = true;
        self.refresh();
    }

    /// Refreshes V4L2 control state (`Refresh`).
    pub fn refresh(&mut self) {
        if self.controls.is_empty() {
            self.help_text = "No V4L2 controls available".to_string();
        } else {
            self.help_text.clear();
        }
    }

    /// Updates an integer V4L2 control (`ValueChange(int)`).
    pub fn value_change_int(&mut self, control_name: &str, value: i32) -> VlcResult<i32> {
        let ctrl = self
            .controls
            .get_mut(control_name)
            .ok_or_else(|| VlcError::NotFound(control_name.to_string()))?;
        let clamped = value.clamp(ctrl.min, ctrl.max);
        ctrl.value = VlcValue::Int(i64::from(clamped));
        Ok(clamped)
    }

    /// Updates a boolean V4L2 control (`ValueChange(bool)`).
    pub fn value_change_bool(&mut self, control_name: &str, value: bool) -> VlcResult<bool> {
        let ctrl = self
            .controls
            .get_mut(control_name)
            .ok_or_else(|| VlcError::NotFound(control_name.to_string()))?;
        ctrl.value = VlcValue::Bool(value);
        Ok(value)
    }
}

/// Slider descriptor (`FilterSliderData::slider_data_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct SliderData {
    pub name: String,
    pub descs: String,
    pub units: String,
    pub f_min: f32,
    pub f_max: f32,
    pub f_value: f32,
    pub f_resolution: f32,
    pub f_visual_multiplier: f32,
}

impl Default for SliderData {
    fn default() -> Self {
        Self {
            name: String::new(),
            descs: String::new(),
            units: String::new(),
            f_min: 0.0,
            f_max: 1.0,
            f_value: 0.0,
            f_resolution: 0.1,
            f_visual_multiplier: 1.0,
        }
    }
}

/// Audio/Video filter slider controller (`FilterSliderData`).
#[derive(Debug, Clone)]
pub struct FilterSliderData {
    pub data: SliderData,
    pub slider_pos: i32,
    pub value_label: String,
    pub name_label: String,
    pub current_value: f32,
    pub config: BTreeMap<String, VlcValue>,
    pub config_changes: Vec<(String, VlcValue)>,
}

impl FilterSliderData {
    /// Creates a `FilterSliderData` bound to a `SliderData` descriptor.
    pub fn new(data: SliderData) -> Self {
        let name_label = data.descs.clone();
        let mut instance = Self {
            data,
            slider_pos: 0,
            value_label: String::new(),
            name_label,
            current_value: 0.0,
            config: BTreeMap::new(),
            config_changes: Vec::new(),
        };
        let init = instance.initial_value();
        instance.set_value(init);
        instance
    }

    /// Returns `(min_tick, max_tick)` for the integer slider range.
    pub fn slider_range(&self) -> (i32, i32) {
        let res = if self.data.f_resolution > 0.0 {
            self.data.f_resolution
        } else {
            1.0
        };
        let min_tick = (self.data.f_min / res).round() as i32;
        let max_tick = (self.data.f_max / res).round() as i32;
        if min_tick <= max_tick {
            (min_tick, max_tick)
        } else {
            (max_tick, min_tick)
        }
    }

    /// Returns the initial value (`initialValue`), checking stored config first.
    pub fn initial_value(&self) -> f32 {
        match self.config.get(&self.data.name) {
            Some(VlcValue::Float(v)) => *v,
            _ => self.data.f_value,
        }
    }

    /// Converts an integer slider tick to the scaled float value.
    pub fn tick_to_value(&self, tick: i32) -> f32 {
        let res = if self.data.f_resolution > 0.0 {
            self.data.f_resolution
        } else {
            1.0
        };
        let (lo, hi) = if self.data.f_min <= self.data.f_max {
            (self.data.f_min, self.data.f_max)
        } else {
            (self.data.f_max, self.data.f_min)
        };
        (tick as f32 * res).clamp(lo, hi)
    }

    /// Converts a float value to the nearest integer slider tick.
    pub fn value_to_tick(&self, value: f32) -> i32 {
        let res = if self.data.f_resolution > 0.0 {
            self.data.f_resolution
        } else {
            1.0
        };
        let (lo, hi) = if self.data.f_min <= self.data.f_max {
            (self.data.f_min, self.data.f_max)
        } else {
            (self.data.f_max, self.data.f_min)
        };
        let clamped = value.clamp(lo, hi);
        let (min_t, max_t) = self.slider_range();
        ((clamped / res).round() as i32).clamp(min_t, max_t)
    }

    /// Sets the float value (`setValue`) and refreshes slider position and label text.
    pub fn set_value(&mut self, f: f32) {
        let tick = self.value_to_tick(f);
        self.slider_pos = tick;
        self.current_value = self.tick_to_value(tick);
        self.update_text(tick);
    }

    /// Writes the current value to config and queues `configChanged` (`writeToConfig`).
    pub fn write_to_config(&mut self) {
        if self.data.name.is_empty() {
            return;
        }
        let val = VlcValue::Float(self.current_value);
        self.config.insert(self.data.name.clone(), val.clone());
        self.config_changes.push((self.data.name.clone(), val));
    }

    /// Slot called when slider position changes (`onValueChanged`).
    pub fn on_value_changed(&mut self, i: i32) {
        let (min_t, max_t) = self.slider_range();
        let clamped_tick = i.clamp(min_t, max_t);
        self.slider_pos = clamped_tick;
        self.current_value = self.tick_to_value(clamped_tick);
        self.update_text(clamped_tick);
        self.write_to_config();
    }

    /// Formats the display text for a given slider tick (`updateText`).
    pub fn update_text(&mut self, i: i32) {
        let val = self.tick_to_value(i) * self.data.f_visual_multiplier;
        if self.data.units.is_empty() {
            self.value_label = format!("{val:.1}");
        } else {
            self.value_label = format!("{val:.1} {}", self.data.units);
        }
    }

    /// Resets the slider to its default value (`eventFilter` double-click behavior).
    pub fn reset_to_default(&mut self) {
        let default_val = self.data.f_value;
        self.set_value(default_val);
        self.write_to_config();
    }
}

/// Base controller for audio filter slider panels (`AudioFilterControlWidget`).
#[derive(Debug, Clone)]
pub struct AudioFilterControlWidget {
    pub controls: Vec<SliderData>,
    pub slider_datas: Vec<FilterSliderData>,
    pub name: String,
    pub i_smallfont: i32,
    pub enabled: bool,
    pub config_changes: Vec<(String, VlcValue)>,
}

impl AudioFilterControlWidget {
    /// Creates a new audio filter control widget for module `name`.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            controls: Vec::new(),
            slider_datas: Vec::new(),
            name: name.into(),
            i_smallfont: 0,
            enabled: false,
            config_changes: Vec::new(),
        }
    }

    /// Builds `FilterSliderData` instances from `controls` (`build`).
    pub fn build(&mut self) {
        self.slider_datas.clear();
        for ctrl in &self.controls {
            self.slider_datas.push(FilterSliderData::new(ctrl.clone()));
        }
    }

    /// Collects `configChanged` events from a child `FilterSliderData` (`connectConfigChanged`).
    pub fn connect_config_changed(&mut self, slider: &mut FilterSliderData) {
        self.config_changes.append(&mut slider.config_changes);
    }

    /// Enables or disables this audio filter (`enable`).
    pub fn enable(&mut self, enabled: bool) {
        self.enabled = enabled;
        self.config_changes
            .push((format!("audio-filter:{}", self.name), VlcValue::Bool(enabled)));
    }
}

/// Per-band slider controller for the 10-band equalizer (`EqualizerSliderData`).
#[derive(Debug, Clone)]
pub struct EqualizerSliderData {
    pub base: FilterSliderData,
    pub index: usize,
    pub bands_config: String,
}

impl EqualizerSliderData {
    /// Creates a new `EqualizerSliderData` for band `index`.
    pub fn new(data: SliderData, index: usize, bands_config: impl Into<String>) -> VlcResult<Self> {
        if index >= BANDS {
            return Err(VlcError::InvalidArg(format!(
                "equalizer band index {index} out of range (0..{BANDS})"
            )));
        }
        let bands_config = bands_config.into();
        let mut instance = Self {
            base: FilterSliderData::new(data),
            index,
            bands_config,
        };
        let init = instance.initial_value();
        instance.base.set_value(init);
        Ok(instance)
    }

    /// Parses space-separated band gains from `bands_config` (`getBandsFromAout`).
    pub fn get_bands_from_aout(&self) -> Vec<String> {
        let mut parts: Vec<String> = self
            .bands_config
            .split_whitespace()
            .take(BANDS)
            .map(|s| s.to_string())
            .collect();
        while parts.len() < BANDS {
            parts.push("0.0".to_string());
        }
        parts
    }

    /// Returns the initial gain value for this band (`initialValue`).
    pub fn initial_value(&self) -> f32 {
        let bands = self.get_bands_from_aout();
        bands
            .get(self.index)
            .and_then(|s| s.parse::<f32>().ok())
            .unwrap_or(self.base.data.f_value)
    }

    /// Writes this band's gain back into `bands_config` (`writeToConfig`).
    pub fn write_to_config(&mut self) {
        let mut bands = self.get_bands_from_aout();
        if self.index < bands.len() {
            bands[self.index] = format!("{:.1}", self.base.current_value);
        }
        self.bands_config = bands.join(" ");
        self.base.config_changes.push((
            "equalizer-bands".to_string(),
            VlcValue::String(self.bands_config.clone()),
        ));
    }

    /// Updates band value from slider tick (`onValueChanged`).
    pub fn on_value_changed(&mut self, i: i32) {
        let (min_t, max_t) = self.base.slider_range();
        let clamped = i.clamp(min_t, max_t);
        self.base.slider_pos = clamped;
        self.base.current_value = self.base.tick_to_value(clamped);
        self.base.update_text(clamped);
        self.write_to_config();
    }

    /// Resets this equalizer band to its default gain (`eventFilter`).
    pub fn reset_to_default(&mut self) {
        let default_val = self.base.data.f_value;
        self.base.set_value(default_val);
        self.write_to_config();
    }
}

/// 10-band equalizer preset descriptor matching VLC equalizer presets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EqualizerPreset {
    pub name: &'static str,
    pub preamp: f32,
    pub bands: [f32; BANDS],
}

/// Built-in VLC equalizer presets (`Flat`, `Classical`, `Club`, `Dance`, `Full Bass`, `Rock`).
pub const EQUALIZER_PRESETS: &[EqualizerPreset] = &[
    EqualizerPreset {
        name: "flat",
        preamp: 12.0,
        bands: [0.0; BANDS],
    },
    EqualizerPreset {
        name: "classical",
        preamp: 12.0,
        bands: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -7.2, -7.2, -7.2, -9.6],
    },
    EqualizerPreset {
        name: "club",
        preamp: 6.0,
        bands: [0.0, 0.0, 8.0, 5.6, 5.6, 5.6, 3.2, 0.0, 0.0, 0.0],
    },
    EqualizerPreset {
        name: "dance",
        preamp: 5.0,
        bands: [9.6, 7.2, 2.4, 0.0, 0.0, -5.6, -7.2, -7.2, 0.0, 0.0],
    },
    EqualizerPreset {
        name: "fullbass",
        preamp: 5.0,
        bands: [-8.0, 9.6, 9.6, 5.6, 1.6, -4.0, -8.0, -10.4, -11.2, -11.2],
    },
    EqualizerPreset {
        name: "rock",
        preamp: 5.0,
        bands: [8.0, 4.8, -5.6, -8.0, -3.2, 4.0, 8.8, 11.2, 11.2, 11.2],
    },
];

/// Equalizer panel (`Equalizer`).
#[derive(Debug, Clone)]
pub struct Equalizer {
    pub widget: AudioFilterControlWidget,
    pub preamp: FilterSliderData,
    pub preamp_values: SliderData,
    pub band_sliders: Vec<EqualizerSliderData>,
    pub two_pass: bool,
    pub current_preset: String,
}

impl Default for Equalizer {
    fn default() -> Self {
        Self::new()
    }
}

impl Equalizer {
    /// Standard ISO 10-band center frequencies (Hz) used by VLC's equalizer.
    pub const BAND_LABELS: [&'static str; BANDS] = [
        "60 Hz", "170 Hz", "310 Hz", "600 Hz", "1 kHz", "3 kHz", "6 kHz", "12 kHz", "14 kHz",
        "16 kHz",
    ];

    /// Creates a new `Equalizer` panel controller.
    pub fn new() -> Self {
        let preamp_values = SliderData {
            name: "equalizer-preamp".to_string(),
            descs: "Preamp".to_string(),
            units: "dB".to_string(),
            f_min: -20.0,
            f_max: 20.0,
            f_value: 12.0,
            f_resolution: 0.1,
            f_visual_multiplier: 1.0,
        };
        let preamp = FilterSliderData::new(preamp_values.clone());
        let mut widget = AudioFilterControlWidget::new("equalizer");
        for label in Self::BAND_LABELS {
            widget.controls.push(SliderData {
                name: "equalizer-bands".to_string(),
                descs: label.to_string(),
                units: "dB".to_string(),
                f_min: -20.0,
                f_max: 20.0,
                f_value: 0.0,
                f_resolution: 0.1,
                f_visual_multiplier: 1.0,
            });
        }
        let mut eq = Self {
            widget,
            preamp,
            preamp_values,
            band_sliders: Vec::with_capacity(BANDS),
            two_pass: false,
            current_preset: "flat".to_string(),
        };
        eq.build();
        eq
    }

    /// Builds the 10-band `EqualizerSliderData` sliders (`build`).
    pub fn build(&mut self) {
        self.widget.build();
        self.band_sliders.clear();
        let initial_bands = vec!["0.0"; BANDS].join(" ");
        for (idx, ctrl) in self.widget.controls.iter().enumerate() {
            if idx >= BANDS {
                break;
            }
            if let Ok(band) = EqualizerSliderData::new(ctrl.clone(), idx, initial_bands.clone()) {
                self.band_sliders.push(band);
            }
        }
    }

    /// Applies a core equalizer preset by index (`setCorePreset`).
    pub fn set_core_preset(&mut self, preset_index: usize) -> VlcResult<()> {
        let preset = EQUALIZER_PRESETS
            .get(preset_index)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown preset index {preset_index}")))?;
        self.current_preset = preset.name.to_string();
        self.preamp.set_value(preset.preamp);
        self.preamp.write_to_config();
        self.widget.connect_config_changed(&mut self.preamp);

        let bands_str = preset
            .bands
            .iter()
            .map(|g| format!("{g:.1}"))
            .collect::<Vec<_>>()
            .join(" ");
        for (idx, band) in self.band_sliders.iter_mut().enumerate() {
            band.bands_config = bands_str.clone();
            band.base.set_value(preset.bands[idx]);
        }
        self.widget.config_changes.push((
            "equalizer-preset".to_string(),
            VlcValue::String(preset.name.to_string()),
        ));
        self.widget.config_changes.push((
            "equalizer-bands".to_string(),
            VlcValue::String(bands_str),
        ));
        Ok(())
    }

    /// Enables or disables 2-pass equalizer mode (`enable2Pass`).
    pub fn enable_2_pass(&mut self, enable: bool) {
        self.two_pass = enable;
        self.widget
            .config_changes
            .push(("equalizer-2pass".to_string(), VlcValue::Bool(enable)));
    }
}

macro_rules! define_audio_filter_panel {
    ($name:ident, $module:literal, $doc:literal) => {
        #[doc = $doc]
        #[derive(Debug, Clone)]
        pub struct $name {
            pub widget: AudioFilterControlWidget,
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl $name {
            pub fn new() -> Self {
                let mut widget = AudioFilterControlWidget::new($module);
                widget.build();
                Self { widget }
            }
        }

        impl Deref for $name {
            type Target = AudioFilterControlWidget;

            fn deref(&self) -> &Self::Target {
                &self.widget
            }
        }

        impl DerefMut for $name {
            fn deref_mut(&mut self) -> &mut Self::Target {
                &mut self.widget
            }
        }
    };
}

define_audio_filter_panel!(Compressor, "compressor", "Dynamic range compressor panel (`Compressor`).");
define_audio_filter_panel!(Expander, "expander", "Dynamic range expander panel (`Expander`).");
define_audio_filter_panel!(Limiter, "limiter", "Audio limiter panel (`Limiter`).");
define_audio_filter_panel!(Spatializer, "spatializer", "Spatializer audio filter panel (`Spatializer`).");
define_audio_filter_panel!(StereoWidener, "stereo_widen", "Stereo widener audio filter panel (`StereoWidener`).");
define_audio_filter_panel!(Karaoke, "karaoke", "Karaoke vocal-removal audio filter panel (`Karaoke`).");
define_audio_filter_panel!(PitchShifter, "scaletempo_pitch", "Pitch shifter audio filter panel (`PitchShifter`).");
define_audio_filter_panel!(StereoPanner, "stereopan", "Stereo panner audio filter panel (`StereoPanner`).");

/// Synchronization spin widget (`SyncWidget`).
#[derive(Debug, Clone)]
pub struct SyncWidget {
    pub value: f64,
    pub spin_label: String,
    pub emitted_values: Vec<f64>,
}

impl Default for SyncWidget {
    fn default() -> Self {
        Self::new()
    }
}

impl SyncWidget {
    /// Creates a new `SyncWidget` initialized to `0.0 s`.
    pub fn new() -> Self {
        Self {
            value: 0.0,
            spin_label: " s".to_string(),
            emitted_values: Vec::new(),
        }
    }

    /// Sets the spinbox value programmatically without emitting `valueChanged` (`setValue`).
    pub fn set_value(&mut self, d: f64) {
        self.value = d;
    }

    /// Handles a user spinbox change and emits `valueChanged` (`valueChangedHandler`).
    pub fn value_changed_handler(&mut self, d: f64) {
        self.value = d;
        self.emitted_values.push(d);
    }
}

/// Track synchronization controls panel (`SyncControls`).
#[derive(Debug, Clone)]
pub struct SyncControls {
    pub av_spin: SyncWidget,
    pub subs_spin: SyncWidget,
    pub secondary_subs_spin: SyncWidget,
    pub sub_speed_spin: f64,
    pub sub_duration_spin: f64,
    pub m_subs_delay_cfg_factor: f32,
    pub b_user_action: bool,
    pub audio_delay: VlcTick,
    pub spu_delay: VlcTick,
    pub secondary_spu_delay: VlcTick,
    pub sub_fps: f64,
    pub sub_filters: Vec<String>,
    pub subsdelay_factor: f64,
}

impl Default for SyncControls {
    fn default() -> Self {
        Self::new()
    }
}

impl SyncControls {
    /// Creates a new `SyncControls` panel controller.
    pub fn new() -> Self {
        Self {
            av_spin: SyncWidget::new(),
            subs_spin: SyncWidget::new(),
            secondary_subs_spin: SyncWidget::new(),
            sub_speed_spin: 1.0,
            sub_duration_spin: 0.0,
            m_subs_delay_cfg_factor: 1.0,
            b_user_action: true,
            audio_delay: 0,
            spu_delay: 0,
            secondary_spu_delay: 0,
            sub_fps: 1.0,
            sub_filters: Vec::new(),
            subsdelay_factor: 1.0,
        }
    }

    /// Resets synchronization spins and delays (`clean`).
    pub fn clean(&mut self) {
        self.b_user_action = false;
        self.av_spin.set_value(0.0);
        self.subs_spin.set_value(0.0);
        self.secondary_subs_spin.set_value(0.0);
        self.sub_speed_spin = 1.0;
        self.audio_delay = 0;
        self.spu_delay = 0;
        self.secondary_spu_delay = 0;
        self.subsdelay_clean();
        self.b_user_action = true;
    }

    /// Initializes subtitle duration control from configured `subsdelay` factor (`initSubsDuration`).
    pub fn init_subs_duration(&mut self) {
        self.m_subs_delay_cfg_factor = self.subsdelay_factor as f32;
        self.sub_duration_spin = f64::from(self.m_subs_delay_cfg_factor);
    }

    /// Cleans up `subsdelay` filter state (`subsdelayClean`).
    pub fn subsdelay_clean(&mut self) {
        self.b_user_action = false;
        self.sub_duration_spin = 0.0;
        self.subsdelay_factor = 0.0;
        self.change_vfilters_string("subsdelay", false);
        self.b_user_action = true;
    }

    /// Sets the `subsdelay-factor` and enables/disables `subsdelay` (`subsdelaySetFactor`).
    pub fn subsdelay_set_factor(&mut self, factor: f64) {
        self.subsdelay_factor = factor.max(0.0);
        self.m_subs_delay_cfg_factor = self.subsdelay_factor as f32;
        self.change_vfilters_string("subsdelay", self.subsdelay_factor > 0.0);
    }

    /// Adds or removes a subtitle/video filter in `sub_filters` (`changeVFiltersString`).
    pub fn change_vfilters_string(&mut self, name: &str, add: bool) {
        update_colon_filter_list(&mut self.sub_filters, name, add);
    }

    /// Refreshes spin widgets from active player delays (`update`).
    pub fn update(&mut self) {
        self.b_user_action = false;
        self.av_spin
            .set_value(self.audio_delay as f64 / CLOCK_FREQ as f64);
        self.subs_spin
            .set_value(self.spu_delay as f64 / CLOCK_FREQ as f64);
        self.secondary_subs_spin
            .set_value(self.secondary_spu_delay as f64 / CLOCK_FREQ as f64);
        self.sub_speed_spin = self.sub_fps;
        self.b_user_action = true;
    }

    /// Advances/delays audio track synchronization by `delay_sec` (`advanceAudio`).
    pub fn advance_audio(&mut self, delay_sec: f64) {
        if !self.b_user_action {
            return;
        }
        self.av_spin.set_value(delay_sec);
        self.audio_delay = (delay_sec * CLOCK_FREQ as f64).round() as VlcTick;
    }

    /// Advances/delays primary subtitle track synchronization by `delay_sec` (`advanceSubs`).
    pub fn advance_subs(&mut self, delay_sec: f64) {
        if !self.b_user_action {
            return;
        }
        self.subs_spin.set_value(delay_sec);
        self.spu_delay = (delay_sec * CLOCK_FREQ as f64).round() as VlcTick;
    }

    /// Advances/delays secondary subtitle track synchronization by `delay_sec` (`advanceSecondarySubs`).
    pub fn advance_secondary_subs(&mut self, delay_sec: f64) {
        if !self.b_user_action {
            return;
        }
        self.secondary_subs_spin.set_value(delay_sec);
        self.secondary_spu_delay = (delay_sec * CLOCK_FREQ as f64).round() as VlcTick;
    }

    /// Adjusts subtitle speed (`adjustSubsSpeed`).
    pub fn adjust_subs_speed(&mut self, fps: f64) -> VlcResult<()> {
        if !self.b_user_action {
            return Ok(());
        }
        if !fps.is_finite() || fps <= 0.0 {
            return Err(VlcError::InvalidArg(
                "subtitle speed must be finite and positive".to_string(),
            ));
        }
        self.sub_speed_spin = fps;
        self.sub_fps = fps;
        Ok(())
    }

    /// Adjusts subtitle duration factor (`adjustSubsDuration`).
    pub fn adjust_subs_duration(&mut self, duration: f64) {
        if !self.b_user_action {
            return;
        }
        self.sub_duration_spin = duration.max(0.0);
        self.subsdelay_set_factor(self.sub_duration_spin);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slider_scaling_and_reset() {
        let desc = SliderData {
            name: "contrast".to_string(),
            descs: "Contrast".to_string(),
            units: "%".to_string(),
            f_min: 0.0,
            f_max: 2.0,
            f_value: 1.0,
            f_resolution: 0.1,
            f_visual_multiplier: 100.0,
        };
        let mut slider = FilterSliderData::new(desc);
        assert_eq!(slider.slider_range(), (0, 20));
        assert_eq!(slider.slider_pos, 10);
        assert_eq!(slider.value_label, "100.0 %");

        slider.on_value_changed(15);
        assert!((slider.current_value - 1.5).abs() < 1e-5);
        assert_eq!(slider.value_label, "150.0 %");
        assert_eq!(
            slider.config.get("contrast"),
            Some(&VlcValue::Float(slider.current_value))
        );

        slider.reset_to_default();
        assert_eq!(slider.slider_pos, 10);
    }

    #[test]
    fn equalizer_band_parsing_and_presets() {
        assert_eq!(BANDS, 10);
        let mut eq = Equalizer::new();
        assert_eq!(eq.band_sliders.len(), BANDS);

        eq.band_sliders[2].on_value_changed(55);
        let parsed = eq.band_sliders[2].get_bands_from_aout();
        assert_eq!(parsed.len(), BANDS);
        assert_eq!(parsed[2], "5.5");

        eq.set_core_preset(5).expect("rock preset exists");
        assert_eq!(eq.current_preset, "rock");
        assert!((eq.preamp.current_value - 5.0).abs() < 1e-5);
        assert!((eq.band_sliders[0].base.current_value - 8.0).abs() < 1e-5);

        eq.enable_2_pass(true);
        assert!(eq.two_pass);
    }

    #[test]
    fn ext_video_filters_and_crop() {
        let mut video = ExtVideo::new();
        video.change_vfilters_string("adjust", true);
        video.change_vfilters_string("adjust", true);
        video.change_vfilters_string("sharpen", true);
        assert_eq!(video.vfilters_string(), "adjust:sharpen");

        video.crop_change(12, 0, 4, 8).expect("valid crop");
        assert_eq!(video.vfilters_string(), "adjust:sharpen:croppadd");
        assert_eq!(
            video
                .filter_options
                .get("croppadd")
                .and_then(|m| m.get("croppadd-croptop")),
            Some(&VlcValue::Int(12))
        );

        video.crop_change(0, 0, 0, 0).expect("clear crop");
        assert_eq!(video.vfilters_string(), "adjust:sharpen");
    }

    #[test]
    fn sync_controls_delays_and_subsdelay() {
        let mut sync = SyncControls::new();
        sync.advance_audio(1.25);
        sync.advance_subs(-0.5);
        sync.advance_secondary_subs(0.25);
        assert_eq!(sync.audio_delay, vlc_tick_from_ms(1250));
        assert_eq!(sync.spu_delay, vlc_tick_from_ms(-500));
        assert_eq!(sync.secondary_spu_delay, vlc_tick_from_ms(250));

        sync.adjust_subs_speed(2.0).expect("valid fps");
        assert!((sync.sub_fps - 2.0).abs() < 1e-9);
        assert!(sync.adjust_subs_speed(0.0).is_err());

        sync.adjust_subs_duration(1.5);
        assert_eq!(sync.sub_filters, vec!["subsdelay".to_string()]);
        sync.clean();
        assert_eq!(sync.audio_delay, 0);
        assert!(sync.sub_filters.is_empty());
    }
}
