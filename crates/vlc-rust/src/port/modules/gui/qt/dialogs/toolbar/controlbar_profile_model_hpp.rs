//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/toolbar/controlbar_profile_model.hpp`
//! (and its companion `controlbar_profile_model.cpp` behavior).
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/dialogs/toolbar/controlbar_profile_model.hpp`
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later)

use std::collections::BTreeMap;

use crate::prelude::*;

/// Settings key for the selected controlbar profile index.
pub const SETTINGS_KEY_SELECTED_PROFILE: &str = "SelectedProfile";
/// Settings array name storing serialized controlbar profiles.
pub const SETTINGS_ARRAYNAME_PROFILES: &str = "Profiles";
/// Settings key for a profile's display name.
pub const SETTINGS_KEY_NAME: &str = "Name";
/// Settings key for a profile's serialized model string.
pub const SETTINGS_KEY_MODEL: &str = "Model";

/// Separator between control IDs in serialized configuration strings.
pub const SETTINGS_CONTROL_SEPARATOR: char = ',';
/// Separator between player identifier and alignment lists.
pub const SETTINGS_CONFIGURATION_SEPARATOR: char = '|';
/// Separator between per-player configurations in a serialized profile.
pub const SETTINGS_PROFILE_SEPARATOR: char = '$';

/// Model data roles matching `ControlbarProfileModel::Roles` and `Qt::ItemDataRole`.
pub const DISPLAY_ROLE: i32 = 0;
pub const MODEL_ROLE: i32 = 0x0100;

/// Item flags matching `Qt::ItemFlags` returned by `ControlbarProfileModel::flags`.
pub const NO_ITEM_FLAGS: u32 = 0;
pub const ITEM_IS_EDITABLE: u32 = 1 << 1;
pub const ITEM_NEVER_HAS_CHILDREN: u32 = 1 << 7;

/// Predefined controlbar profile styles (`ControlbarProfileModel::Style`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum Style {
    EmptyStyle = 0,
    DefaultStyle = 1,
    MinimalistStyle = 2,
    OneLinerStyle = 3,
    SimplestStyle = 4,
    ClassicStyle = 5,
}

/// Player layout identifiers (`PlayerControlbarModel::PlayerIdentifier`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
pub enum PlayerIdentifier {
    Videoplayer = 0,
    Audioplayer = 1,
    Miniplayer = 2,
}

impl PlayerIdentifier {
    /// Returns the human-readable name for the player identifier.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Videoplayer => "Videoplayer",
            Self::Audioplayer => "Audioplayer",
            Self::Miniplayer => "Miniplayer",
        }
    }

    /// Converts a raw integer identifier to a `PlayerIdentifier`, if valid.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Videoplayer),
            1 => Some(Self::Audioplayer),
            2 => Some(Self::Miniplayer),
            _ => None,
        }
    }
}

/// Control identifiers (`ControlListModel::ControlType`) referenced by default profiles.
pub mod control_type {
    pub const PLAY_BUTTON: i32 = 0;
    pub const STOP_BUTTON: i32 = 1;
    pub const OPEN_BUTTON: i32 = 2;
    pub const PREVIOUS_BUTTON: i32 = 3;
    pub const NEXT_BUTTON: i32 = 4;
    pub const SLOWER_BUTTON: i32 = 5;
    pub const FASTER_BUTTON: i32 = 6;
    pub const FULLSCREEN_BUTTON: i32 = 7;
    pub const EXTENDED_BUTTON: i32 = 8;
    pub const PLAYLIST_BUTTON: i32 = 9;
    pub const SNAPSHOT_BUTTON: i32 = 10;
    pub const RECORD_BUTTON: i32 = 11;
    pub const ATOB_BUTTON: i32 = 12;
    pub const FRAME_NEXT_BUTTON: i32 = 13;
    pub const SKIP_BACK_BUTTON: i32 = 14;
    pub const SKIP_FW_BUTTON: i32 = 15;
    pub const QUIT_BUTTON: i32 = 16;
    pub const RANDOM_BUTTON: i32 = 17;
    pub const LOOP_BUTTON: i32 = 18;
    pub const INFO_BUTTON: i32 = 19;
    pub const LANG_BUTTON: i32 = 20;
    pub const MENU_BUTTON: i32 = 21;
    pub const BACK_BUTTON: i32 = 22;
    pub const CHAPTER_PREVIOUS_BUTTON: i32 = 23;
    pub const CHAPTER_NEXT_BUTTON: i32 = 24;
    pub const BUTTON_MAX: i32 = 25;
    pub const PLAYER_SWITCH_BUTTON: i32 = 26;
    pub const ARTWORK_INFO: i32 = 27;
    pub const PLAYBACK_SPEED_BUTTON: i32 = 28;
    pub const HIGH_RESOLUTION_TIME_WIDGET: i32 = 29;
    pub const FRAME_PREV_BUTTON: i32 = 30;
    pub const RESERVED_0X1F: i32 = 0x1F;

    pub const SPLITTER: i32 = 0x20;
    pub const VOLUME: i32 = 0x21;
    pub const TELETEXT_BUTTONS: i32 = 0x22;
    pub const ASPECT_RATIO_COMBOBOX: i32 = 0x23;
    pub const DVD_MENUS_BUTTON: i32 = 0x24;
    pub const REVERSE_BUTTON: i32 = 0x25;
    pub const BOOKMARK_BUTTON: i32 = 0x26;
    pub const RENDERER_BUTTON: i32 = 0x27;
    pub const NAVIGATION_BUTTONS: i32 = 0x28;
    pub const PROGRAM_BUTTON: i32 = 0x29;
    pub const NAVIGATION_BOX: i32 = 0x2A;
    pub const VOLUME_LEGACY: i32 = 0x2B;

    pub const WIDGET_SPACER: i32 = 0x40;
    pub const WIDGET_SPACER_EXTEND: i32 = 0x41;
    pub const WIDGET_MAX: i32 = 0x42;
}

/// Metadata entry for `ControlbarProfileModel::availableModels()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AvailableModelInfo {
    pub identifier: PlayerIdentifier,
    pub name: &'static str,
}

/// Per-player controlbar alignment configuration (`ControlbarProfile::Configuration`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ProfileConfiguration {
    pub identifier: i32,
    pub data: [Vec<i32>; 3],
}

/// Preset profile template (`ControlbarProfileModel::Profile`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ProfilePreset {
    pub id: Style,
    pub name: &'static str,
    pub model_data: Vec<ProfileConfiguration>,
}

/// Controlbar profile holding per-player control lists (`ControlbarProfile`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ControlbarProfile {
    name: String,
    dirty: bool,
    models: BTreeMap<i32, [Vec<i32>; 3]>,
}

impl Default for ControlbarProfile {
    fn default() -> Self {
        Self {
            name: String::from("N/A"),
            dirty: false,
            models: BTreeMap::new(),
        }
    }
}

impl ControlbarProfile {
    /// Creates a new empty `ControlbarProfile`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the profile name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Sets the profile name and marks the profile dirty if it changed.
    pub fn set_name(&mut self, name: impl Into<String>) {
        let next = name.into();
        if self.name != next {
            self.name = next;
            self.dirty = true;
        }
    }

    /// Returns whether the profile has unsaved modifications.
    pub fn dirty(&self) -> bool {
        self.dirty
    }

    /// Clears the dirty flag.
    pub fn reset_dirty(&mut self) {
        self.dirty = false;
    }

    /// Sets the alignment control lists (`[left, center, right]`) for `identifier`.
    pub fn set_model_data(&mut self, identifier: i32, data: [Vec<i32>; 3]) {
        self.models.insert(identifier, data);
        self.dirty = true;
    }

    /// Returns the alignment control lists (`[left, center, right]`) for `identifier`.
    pub fn get_model_data(&self, identifier: i32) -> [Vec<i32>; 3] {
        self.models
            .get(&identifier)
            .cloned()
            .unwrap_or_else(|| [Vec::new(), Vec::new(), Vec::new()])
    }

    /// Removes the configuration for `identifier`, returning `true` if it existed.
    pub fn delete_model(&mut self, identifier: i32) -> bool {
        let removed = self.models.remove(&identifier).is_some();
        if removed {
            self.dirty = true;
        }
        removed
    }

    /// Returns an ordered map of all player configurations in this profile.
    pub fn models(&self) -> &BTreeMap<i32, [Vec<i32>; 3]> {
        &self.models
    }

    /// Injects a slice of configurations into the profile.
    pub fn inject_model(&mut self, model_data: &[ProfileConfiguration]) {
        for cfg in model_data {
            self.set_model_data(cfg.identifier, cfg.data.clone());
        }
    }

    /// Generates the flattened linear list of control IDs across all player models.
    pub fn linear_control_list(&self) -> Vec<i32> {
        let mut out = Vec::new();
        for alignments in self.models.values() {
            for section in alignments {
                out.extend_from_slice(section);
            }
        }
        out
    }
}

/// Serialized entry stored in `ProfileSettingsStore` (mirrors `QSettings` array item).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SerializedProfileEntry {
    pub name: String,
    pub model: String,
}

/// In-memory persistence store mirroring the `QSettings` group used by `ControlbarProfileModel`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ProfileSettingsStore {
    pub selected_profile: Option<i32>,
    pub profiles: Vec<SerializedProfileEntry>,
}

/// Value returned by `ControlbarProfileModel::data`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ProfileData {
    Display(String),
    Model(ControlbarProfile),
}

/// List model managing controlbar profiles (`ControlbarProfileModel`).
#[derive(Debug, Clone)]
pub struct ControlbarProfileModel {
    profiles: Vec<ControlbarProfile>,
    selected_profile: i32,
    settings: ProfileSettingsStore,
}

impl Default for ControlbarProfileModel {
    fn default() -> Self {
        Self::new(ProfileSettingsStore::default())
    }
}

impl ControlbarProfileModel {
    /// Constructs a `ControlbarProfileModel` backed by `settings`, loading saved profiles
    /// or falling back to built-in default presets when `settings` is empty/invalid.
    pub fn new(settings: ProfileSettingsStore) -> Self {
        let mut model = Self {
            profiles: Vec::new(),
            selected_profile: -1,
            settings,
        };
        if !model.reload() {
            model.insert_defaults();
        }
        model
    }

    /// Returns the number of profiles (`rowCount`).
    pub fn row_count(&self) -> usize {
        self.profiles.len()
    }

    /// Queries profile data for `row` and `role` (`DISPLAY_ROLE` or `MODEL_ROLE`).
    pub fn data(&self, row: usize, role: i32) -> Option<ProfileData> {
        let profile = self.profiles.get(row)?;
        match role {
            DISPLAY_ROLE => Some(ProfileData::Display(profile.name().to_owned())),
            MODEL_ROLE => Some(ProfileData::Model(profile.clone())),
            _ => None,
        }
    }

    /// Returns the role name mapping (`roleNames`).
    pub fn role_names() -> Vec<(i32, &'static str)> {
        vec![(DISPLAY_ROLE, "name"), (MODEL_ROLE, "model")]
    }

    /// Updates a profile at `row` for `role` (`setData`).
    pub fn set_data(&mut self, row: usize, value: ProfileData, role: i32) -> bool {
        if self.data(row, role).as_ref() == Some(&value) {
            return false;
        }
        let Some(profile) = self.profiles.get_mut(row) else {
            return false;
        };
        match (role, value) {
            (DISPLAY_ROLE, ProfileData::Display(name)) => {
                profile.set_name(name);
                true
            }
            (MODEL_ROLE, ProfileData::Model(replacement)) => {
                *profile = replacement;
                true
            }
            _ => false,
        }
    }

    /// Returns item flags for `row` (`flags`).
    pub fn flags(&self, row: Option<usize>) -> u32 {
        match row {
            Some(idx) if idx < self.profiles.len() => ITEM_IS_EDITABLE | ITEM_NEVER_HAS_CHILDREN,
            _ => NO_ITEM_FLAGS,
        }
    }

    /// Inserts `count` empty profiles starting at `row` (`insertRows`).
    pub fn insert_rows(&mut self, row: usize, count: usize) -> bool {
        if row > self.profiles.len() {
            return false;
        }
        for _ in 0..count {
            let mut profile = Self::generate_profile_from_style(Style::EmptyStyle)
                .unwrap_or_else(ControlbarProfile::new);
            profile.set_name(format!("Profile {}", self.profiles.len()));
            profile.reset_dirty();
            self.profiles.insert(row, profile);
            if self.selected_profile >= 0 && (row as i32) <= self.selected_profile {
                self.selected_profile += 1;
            }
        }
        true
    }

    /// Removes `count` profiles starting at `row` (`removeRows`).
    /// If all profiles are removed, default presets are re-inserted automatically.
    pub fn remove_rows(&mut self, row: usize, count: usize) -> bool {
        if count == 0 {
            return false;
        }
        let Some(end) = row.checked_add(count) else {
            return false;
        };
        if end > self.profiles.len() {
            return false;
        }

        self.profiles.drain(row..end);

        if self.profiles.is_empty() {
            self.selected_profile = -1;
            self.insert_defaults();
            return true;
        }

        if self.selected_profile >= 0 {
            let sel = self.selected_profile as usize;
            if sel >= row && sel < end {
                let fallback = if row > 0 { row - 1 } else { 0 };
                self.selected_profile = -1;
                self.set_selected_profile(fallback as i32);
            } else if sel >= end {
                self.selected_profile -= count as i32;
            }
        }

        true
    }

    /// Returns the currently selected profile index (`-1` if none selected).
    pub fn selected_profile(&self) -> i32 {
        self.selected_profile
    }

    /// Returns a reference to the currently selected profile (`currentModel`).
    pub fn current_model(&self) -> Option<&ControlbarProfile> {
        self.get_profile(self.selected_profile)
    }

    /// Returns a mutable reference to the currently selected profile.
    pub fn current_model_mut(&mut self) -> Option<&mut ControlbarProfile> {
        self.get_profile_mut(self.selected_profile)
    }

    /// Clones `profile` with a generated unique name and appends it to the model.
    /// Returns the index of the newly inserted clone.
    pub fn clone_profile(&mut self, profile: &ControlbarProfile) -> Option<usize> {
        let idx = self.new_profile_named(profile.name())?;
        let new_profile = &mut self.profiles[idx];
        for (&identifier, data) in profile.models() {
            new_profile.set_model_data(identifier, data.clone());
            new_profile.reset_dirty();
        }
        Some(idx)
    }

    /// Clones the currently selected profile, optionally assigning `new_profile_name`
    /// (uniquified if non-empty and different from the current profile's name).
    pub fn clone_selected_profile(&mut self, new_profile_name: &str) -> Option<usize> {
        let current = self.current_model()?.clone();
        let new_idx = self.clone_profile(&current)?;
        if !new_profile_name.is_empty() && new_profile_name != current.name() {
            let unique = self.generate_unique_name(new_profile_name);
            self.profiles[new_idx].set_name(unique);
        }
        Some(new_idx)
    }

    /// Returns a reference to the profile at `index`, or `None` if out of bounds.
    pub fn get_profile(&self, index: i32) -> Option<&ControlbarProfile> {
        if index < 0 {
            return None;
        }
        self.profiles.get(index as usize)
    }

    /// Returns a mutable reference to the profile at `index`, or `None` if out of bounds.
    pub fn get_profile_mut(&mut self, index: i32) -> Option<&mut ControlbarProfile> {
        if index < 0 {
            return None;
        }
        self.profiles.get_mut(index as usize)
    }

    /// Creates a new empty profile with a unique name based on `name`.
    pub fn new_profile_named(&mut self, name: &str) -> Option<usize> {
        if name.is_empty() {
            return None;
        }
        let unique = self.generate_unique_name(name);
        let idx = self.new_profile();
        self.profiles[idx].set_name(unique);
        Some(idx)
    }

    /// Creates and appends a new empty profile (`Style::EmptyStyle`).
    pub fn new_profile(&mut self) -> usize {
        let profile = Self::generate_profile_from_style(Style::EmptyStyle)
            .unwrap_or_else(ControlbarProfile::new);
        let idx = self.profiles.len();
        self.profiles.push(profile);
        idx
    }

    /// Deletes the currently selected profile and updates selection.
    /// If all profiles are deleted, restores default presets.
    pub fn delete_selected_profile(&mut self) -> bool {
        if self.selected_profile < 0 {
            return false;
        }
        let selected = self.selected_profile as usize;
        if selected >= self.profiles.len() {
            return false;
        }

        self.selected_profile = -1;
        self.profiles.remove(selected);

        if self.profiles.is_empty() {
            self.insert_defaults();
            return true;
        }

        if selected > 0 && self.get_profile((selected - 1) as i32).is_some() {
            self.set_selected_profile((selected - 1) as i32);
        } else {
            self.set_selected_profile(selected as i32);
        }
        true
    }

    /// Generates an owned `ControlbarProfile` from one of the built-in `Style` presets.
    pub fn generate_profile_from_style(style: Style) -> Option<ControlbarProfile> {
        for preset in Self::default_presets() {
            if preset.id == style {
                let mut profile = ControlbarProfile::new();
                profile.inject_model(&preset.model_data);
                profile.set_name(preset.name);
                profile.reset_dirty();
                return Some(profile);
            }
        }
        None
    }

    /// Inserts an existing `ControlbarProfile` and optionally selects it.
    pub fn insert_profile(&mut self, profile: ControlbarProfile, select: bool) -> usize {
        let idx = self.profiles.len();
        self.profiles.push(profile);
        if select {
            self.set_selected_profile(idx as i32);
        }
        idx
    }

    /// Returns the list of available player identifiers (`availableModels`).
    pub fn available_models() -> Vec<AvailableModelInfo> {
        [
            PlayerIdentifier::Videoplayer,
            PlayerIdentifier::Audioplayer,
            PlayerIdentifier::Miniplayer,
        ]
        .into_iter()
        .map(|identifier| AvailableModelInfo {
            identifier,
            name: identifier.label(),
        })
        .collect()
    }

    /// Serializes all profiles and the selected profile index into the internal settings store.
    pub fn save(&mut self, clear_dirty: bool) -> &ProfileSettingsStore {
        self.settings.selected_profile = Some(self.selected_profile);
        self.settings.profiles.clear();

        for profile in &mut self.profiles {
            let encoded = Self::serialize_profile(profile);
            if clear_dirty {
                profile.reset_dirty();
            }
            self.settings.profiles.push(SerializedProfileEntry {
                name: profile.name().to_owned(),
                model: encoded,
            });
        }

        &self.settings
    }

    /// Reloads profiles from the internal settings store.
    /// Returns `false` if no valid profiles exist in settings (leaving existing state untouched).
    pub fn reload(&mut self) -> bool {
        if self.settings.profiles.is_empty() {
            return false;
        }

        let mut loaded = Vec::with_capacity(self.settings.profiles.len());
        for entry in &self.settings.profiles {
            if entry.model.is_empty() {
                continue;
            }
            if let Ok(profile) = Self::deserialize_profile(&entry.name, &entry.model) {
                loaded.push(profile);
            }
        }

        if loaded.is_empty() {
            return false;
        }

        self.selected_profile = -1;
        self.profiles = loaded;

        let idx = self.settings.selected_profile.unwrap_or(0);
        if !self.set_selected_profile(idx) {
            self.set_selected_profile(0);
        }

        true
    }

    /// Updates the selected profile index (`setSelectedProfile`).
    pub fn set_selected_profile(&mut self, selected_profile: i32) -> bool {
        if self.selected_profile == selected_profile {
            return false;
        }
        if self.get_profile(selected_profile).is_none() {
            return false;
        }
        self.selected_profile = selected_profile;
        true
    }

    /// Finds the index of the first profile matching `profile` by equality (`findModel`).
    pub fn find_model(&self, profile: &ControlbarProfile) -> Option<usize> {
        self.profiles.iter().position(|candidate| candidate == profile)
    }

    /// Returns the flattened linear control list of the currently selected profile.
    pub fn selected_profile_control_list(&self) -> Vec<i32> {
        self.current_model()
            .map(ControlbarProfile::linear_control_list)
            .unwrap_or_default()
    }

    /// Returns a reference to the backing settings store.
    pub fn settings(&self) -> &ProfileSettingsStore {
        &self.settings
    }

    /// Replaces the backing settings store without automatically reloading.
    pub fn set_settings(&mut self, settings: ProfileSettingsStore) {
        self.settings = settings;
    }

    /// Serializes a single `ControlbarProfile` into VLC's `$id|left|center|right` format.
    pub fn serialize_profile(profile: &ControlbarProfile) -> String {
        fn join_controls(list: &[i32]) -> String {
            let mut out = String::new();
            for (idx, item) in list.iter().enumerate() {
                if idx > 0 {
                    out.push(SETTINGS_CONTROL_SEPARATOR);
                }
                out.push_str(&item.to_string());
            }
            out
        }

        let mut val = String::new();
        for (&identifier, alignments) in profile.models() {
            val.push(SETTINGS_PROFILE_SEPARATOR);
            val.push_str(&identifier.to_string());
            val.push(SETTINGS_CONFIGURATION_SEPARATOR);
            val.push_str(&join_controls(&alignments[0]));
            val.push(SETTINGS_CONFIGURATION_SEPARATOR);
            val.push_str(&join_controls(&alignments[1]));
            val.push(SETTINGS_CONFIGURATION_SEPARATOR);
            val.push_str(&join_controls(&alignments[2]));
        }
        val
    }

    /// Deserializes a profile from VLC's `$id|left|center|right` format.
    pub fn deserialize_profile(name: &str, encoded: &str) -> VlcResult<ControlbarProfile> {
        if encoded.is_empty() {
            return Err(VlcError::InvalidArg(String::from(
                "empty serialized profile model",
            )));
        }

        let mut profile = ControlbarProfile::new();
        profile.set_name(name);

        let mut parsed_any = false;
        for segment in encoded.split(SETTINGS_PROFILE_SEPARATOR) {
            if segment.is_empty() {
                continue;
            }
            let alignments: Vec<&str> = segment.split(SETTINGS_CONFIGURATION_SEPARATOR).collect();
            if alignments.len() != 4 {
                continue;
            }
            let Ok(identifier) = alignments[0].parse::<i32>() else {
                continue;
            };
            if identifier < 0 {
                continue;
            }

            let split_controls = |raw: &str| -> Vec<i32> {
                if raw.is_empty() {
                    return Vec::new();
                }
                raw.split(SETTINGS_CONTROL_SEPARATOR)
                    .filter_map(|token| token.parse::<i32>().ok())
                    .collect()
            };

            let data = [
                split_controls(alignments[1]),
                split_controls(alignments[2]),
                split_controls(alignments[3]),
            ];
            profile.set_model_data(identifier, data);
            parsed_any = true;
        }

        if !parsed_any {
            return Err(VlcError::InvalidArg(String::from(
                "no valid controlbar configurations in serialized profile",
            )));
        }

        profile.reset_dirty();
        Ok(profile)
    }

    /// Generates a unique profile name using VLC's `"<name> (<n>)"` disambiguation rule.
    pub fn generate_unique_name(&self, name: &str) -> String {
        let same_name_count = |candidate: &str| -> usize {
            self.profiles
                .iter()
                .filter(|p| p.name() == candidate)
                .count()
        };

        let mut count = same_name_count(name);
        if count > 0 {
            let mut target_name = format!("{name} ({count})");
            while same_name_count(&target_name) >= 1 {
                count += 1;
                target_name = format!("{name} ({count})");
            }
            target_name
        } else {
            name.to_owned()
        }
    }

    /// Inserts all non-empty built-in default presets and selects index `0`.
    pub fn insert_defaults(&mut self) {
        for preset in Self::default_presets() {
            if preset.id == Style::EmptyStyle {
                continue;
            }
            if let Some(idx) = self.new_profile_named(preset.name) {
                self.profiles[idx].inject_model(&preset.model_data);
                self.profiles[idx].reset_dirty();
            }
        }
        self.set_selected_profile(0);
    }

    /// Returns the built-in default profile presets (`ControlbarProfileModel::m_defaults`).
    pub fn default_presets() -> Vec<ProfilePreset> {
        use control_type::*;

        let vp = PlayerIdentifier::Videoplayer as i32;
        let ap = PlayerIdentifier::Audioplayer as i32;
        let mp = PlayerIdentifier::Miniplayer as i32;

        let cfg = |identifier: i32, left: Vec<i32>, center: Vec<i32>, right: Vec<i32>| {
            ProfileConfiguration {
                identifier,
                data: [left, center, right],
            }
        };

        let minimalist_main = vec![
            PLAY_BUTTON,
            WIDGET_SPACER,
            PREVIOUS_BUTTON,
            STOP_BUTTON,
            NEXT_BUTTON,
            WIDGET_SPACER,
            RECORD_BUTTON,
            WIDGET_SPACER,
            NAVIGATION_BUTTONS,
            WIDGET_SPACER,
            PLAYLIST_BUTTON,
        ];

        let oneliner_main = vec![
            PLAY_BUTTON,
            WIDGET_SPACER,
            PREVIOUS_BUTTON,
            STOP_BUTTON,
            NEXT_BUTTON,
            WIDGET_SPACER,
            FULLSCREEN_BUTTON,
            PLAYLIST_BUTTON,
            EXTENDED_BUTTON,
            WIDGET_SPACER,
            RECORD_BUTTON,
            SNAPSHOT_BUTTON,
            ATOB_BUTTON,
            FRAME_NEXT_BUTTON,
        ];

        let classic_main = vec![
            PLAY_BUTTON,
            WIDGET_SPACER,
            PREVIOUS_BUTTON,
            STOP_BUTTON,
            NEXT_BUTTON,
            WIDGET_SPACER,
            FULLSCREEN_BUTTON,
            EXTENDED_BUTTON,
            WIDGET_SPACER,
            PLAYLIST_BUTTON,
            LOOP_BUTTON,
            RANDOM_BUTTON,
        ];

        vec![
            ProfilePreset {
                id: Style::EmptyStyle,
                name: "Empty Style",
                model_data: vec![
                    cfg(vp, vec![], vec![], vec![]),
                    cfg(ap, vec![], vec![], vec![]),
                    cfg(mp, vec![], vec![], vec![]),
                ],
            },
            ProfilePreset {
                id: Style::DefaultStyle,
                name: "Default Style",
                model_data: vec![
                    cfg(
                        vp,
                        vec![LANG_BUTTON, BOOKMARK_BUTTON, EXTENDED_BUTTON, NAVIGATION_BUTTONS],
                        vec![
                            SKIP_BACK_BUTTON,
                            PREVIOUS_BUTTON,
                            PLAY_BUTTON,
                            NEXT_BUTTON,
                            SKIP_FW_BUTTON,
                        ],
                        vec![VOLUME, RENDERER_BUTTON, FULLSCREEN_BUTTON],
                    ),
                    cfg(
                        ap,
                        vec![LANG_BUTTON, BOOKMARK_BUTTON, EXTENDED_BUTTON],
                        vec![
                            RANDOM_BUTTON,
                            PREVIOUS_BUTTON,
                            PLAY_BUTTON,
                            NEXT_BUTTON,
                            LOOP_BUTTON,
                        ],
                        vec![VOLUME, RENDERER_BUTTON, FULLSCREEN_BUTTON],
                    ),
                    cfg(
                        mp,
                        vec![ARTWORK_INFO],
                        vec![
                            RANDOM_BUTTON,
                            PREVIOUS_BUTTON,
                            PLAY_BUTTON,
                            NEXT_BUTTON,
                            LOOP_BUTTON,
                        ],
                        vec![VOLUME, PLAYER_SWITCH_BUTTON],
                    ),
                ],
            },
            ProfilePreset {
                id: Style::MinimalistStyle,
                name: "Minimalist Style",
                model_data: vec![
                    cfg(vp, minimalist_main.clone(), vec![], vec![VOLUME]),
                    cfg(ap, minimalist_main, vec![], vec![VOLUME]),
                    cfg(
                        mp,
                        vec![ARTWORK_INFO],
                        vec![PREVIOUS_BUTTON, PLAY_BUTTON, STOP_BUTTON, NEXT_BUTTON],
                        vec![],
                    ),
                ],
            },
            ProfilePreset {
                id: Style::OneLinerStyle,
                name: "One-liner Style",
                model_data: vec![
                    cfg(vp, oneliner_main.clone(), vec![], vec![VOLUME]),
                    cfg(ap, oneliner_main, vec![], vec![VOLUME]),
                    cfg(
                        mp,
                        vec![ARTWORK_INFO],
                        vec![
                            RANDOM_BUTTON,
                            PREVIOUS_BUTTON,
                            PLAY_BUTTON,
                            STOP_BUTTON,
                            NEXT_BUTTON,
                            LOOP_BUTTON,
                        ],
                        vec![],
                    ),
                ],
            },
            ProfilePreset {
                id: Style::SimplestStyle,
                name: "Simplest Style",
                model_data: vec![
                    cfg(
                        vp,
                        vec![VOLUME],
                        vec![PLAY_BUTTON, NEXT_BUTTON, STOP_BUTTON],
                        vec![FULLSCREEN_BUTTON],
                    ),
                    cfg(
                        ap,
                        vec![VOLUME],
                        vec![PLAY_BUTTON, NEXT_BUTTON, STOP_BUTTON],
                        vec![FULLSCREEN_BUTTON],
                    ),
                    cfg(
                        mp,
                        vec![ARTWORK_INFO],
                        vec![PREVIOUS_BUTTON, PLAY_BUTTON, NEXT_BUTTON],
                        vec![],
                    ),
                ],
            },
            ProfilePreset {
                id: Style::ClassicStyle,
                name: "Classic Style",
                model_data: vec![
                    cfg(vp, classic_main.clone(), vec![], vec![VOLUME_LEGACY]),
                    cfg(ap, classic_main.clone(), vec![], vec![VOLUME_LEGACY]),
                    cfg(mp, vec![ARTWORK_INFO], classic_main, vec![VOLUME_LEGACY]),
                ],
            },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_loaded_and_empty_style_excluded() {
        let model = ControlbarProfileModel::default();
        // 6 presets minus EmptyStyle = 5 default profiles
        assert_eq!(model.row_count(), 5);
        assert_eq!(model.selected_profile(), 0);
        assert_eq!(
            model.current_model().map(ControlbarProfile::name),
            Some("Default Style")
        );
        assert!(!model.current_model().unwrap().dirty());
        assert_eq!(ControlbarProfileModel::available_models().len(), 3);
    }

    #[test]
    fn unique_name_disambiguation_matches_vlc() {
        let mut model = ControlbarProfileModel::default();
        let idx1 = model.new_profile_named("Custom").unwrap();
        assert_eq!(model.get_profile(idx1 as i32).unwrap().name(), "Custom");

        let idx2 = model.new_profile_named("Custom").unwrap();
        assert_eq!(model.get_profile(idx2 as i32).unwrap().name(), "Custom (1)");

        let idx3 = model.new_profile_named("Custom").unwrap();
        assert_eq!(model.get_profile(idx3 as i32).unwrap().name(), "Custom (2)");

        // Requesting an already-numbered name appends another suffix rather than renumbering
        let idx4 = model.new_profile_named("Custom (1)").unwrap();
        assert_eq!(
            model.get_profile(idx4 as i32).unwrap().name(),
            "Custom (1) (1)"
        );
        assert!(model.new_profile_named("").is_none());
    }

    #[test]
    fn save_and_reload_roundtrip_preserves_selection_and_layouts() {
        let mut model = ControlbarProfileModel::default();
        let cloned_idx = model.clone_selected_profile("Studio Layout").unwrap();
        assert!(model.set_selected_profile(cloned_idx as i32));
        assert!(model.current_model().unwrap().dirty());

        let settings = model.save(true).clone();
        assert!(!model.current_model().unwrap().dirty());
        assert_eq!(settings.selected_profile, Some(cloned_idx as i32));

        let reloaded = ControlbarProfileModel::new(settings);
        assert_eq!(reloaded.row_count(), model.row_count());
        assert_eq!(reloaded.selected_profile(), cloned_idx as i32);
        assert_eq!(
            reloaded.current_model().unwrap().name(),
            "Studio Layout"
        );
        assert_eq!(
            reloaded.selected_profile_control_list(),
            model.selected_profile_control_list()
        );
    }

    #[test]
    fn delete_all_profiles_restores_defaults_and_flags() {
        let mut model = ControlbarProfileModel::default();
        assert_eq!(
            model.flags(Some(0)),
            ITEM_IS_EDITABLE | ITEM_NEVER_HAS_CHILDREN
        );
        assert_eq!(model.flags(None), NO_ITEM_FLAGS);

        let count = model.row_count();
        assert!(model.remove_rows(0, count));
        // Deleting all rows triggers insert_defaults()
        assert_eq!(model.row_count(), 5);
        assert_eq!(model.selected_profile(), 0);
        assert!(model.find_model(model.current_model().unwrap()) == Some(0));
    }
}
