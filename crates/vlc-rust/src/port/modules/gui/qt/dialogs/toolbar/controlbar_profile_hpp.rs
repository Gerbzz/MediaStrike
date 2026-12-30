//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/toolbar/controlbar_profile.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/dialogs/toolbar/controlbar_profile.hpp`
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (compatible with upstream VLC licensing)
//!
//! Represents a named controlbar layout profile managing per-player
//! (`PlayerControlbarModel`) button configurations across left, center, and right
//! toolbar regions, tracking dirty state and generating flattened control lists.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use crate::prelude::*;

/// Default profile name matching upstream `QStringLiteral("N/A")`.
pub const DEFAULT_PROFILE_NAME: &str = "N/A";

/// Number of controlbar sections per player model (`left`, `center`, `right`).
pub const CONTROLBAR_SLOT_COUNT: usize = 3;

/// Per-player controlbar configuration array (`std::array<QVector<int>, 3>`).
pub type ControlbarData = [Vec<i32>; CONTROLBAR_SLOT_COUNT];

/// Per-player controlbar model referenced by [`ControlbarProfile`].
///
/// Mirrors the interface of upstream `PlayerControlbarModel` used by
/// `ControlbarProfile`: left/center/right control ID lists, `dirty` state,
/// and `empty` state.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlayerControlbarModel {
    slots: ControlbarData,
    dirty: bool,
}

impl PlayerControlbarModel {
    /// Creates an empty, clean [`PlayerControlbarModel`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` if the model has unsaved modifications.
    pub fn dirty(&self) -> bool {
        self.dirty
    }

    /// Sets the dirty flag and returns `true` if the flag value changed.
    pub fn set_dirty(&mut self, dirty: bool) -> bool {
        if self.dirty == dirty {
            return false;
        }
        self.dirty = dirty;
        true
    }

    /// Returns `true` when all three controlbar slots (left, center, right) are empty.
    pub fn empty(&self) -> bool {
        self.slots.iter().all(Vec::is_empty)
    }

    /// Returns the left control ID list.
    pub fn left(&self) -> &[i32] {
        &self.slots[0]
    }

    /// Returns the center control ID list.
    pub fn center(&self) -> &[i32] {
        &self.slots[1]
    }

    /// Returns the right control ID list.
    pub fn right(&self) -> &[i32] {
        &self.slots[2]
    }

    /// Serializes the three controlbar slots into `[left, center, right]`.
    pub fn serialize_models(&self) -> ControlbarData {
        self.slots.clone()
    }

    /// Loads `[left, center, right]` control IDs into this model.
    ///
    /// Returns `true` if the slot contents changed.
    pub fn load_models(&mut self, data: ControlbarData) -> bool {
        if self.slots == data {
            return false;
        }
        self.slots = data;
        true
    }
}

/// Configuration entry passed to [`ControlbarProfile::inject_model`].
///
/// Mirrors `ControlbarProfile::Configuration`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Configuration {
    pub identifier: i32,
    pub data: ControlbarData,
}

/// Signals emitted by [`ControlbarProfile`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ControlbarProfileEvent {
    /// Emitted when [`ControlbarProfile::dirty`] changes.
    DirtyChanged(bool),
    /// Emitted when [`ControlbarProfile::name`] changes.
    NameChanged(String),
    /// Emitted with the flattened linear control list across all models.
    ControlListChanged(Vec<i32>),
}

/// Named controlbar profile containing ordered per-player controlbar models.
///
/// Mirrors upstream `ControlbarProfile`. Upstream uses `QMap<int, PlayerControlbarModel *>`
/// for ordered storage under small player counts (< 32); [`BTreeMap`] preserves
/// the exact ascending identifier order.
#[derive(Debug, Clone)]
pub struct ControlbarProfile {
    /// Profile display name (`m_name`), initialized to `"N/A"`.
    name: String,
    /// Temporarily suppresses linear control list regeneration during batch injection.
    pause_control_list_generation: bool,
    /// Ordered map of player identifier -> controlbar model (`m_models`).
    models: BTreeMap<i32, PlayerControlbarModel>,
    /// Recorded Qt-equivalent signal notifications.
    events: Vec<ControlbarProfileEvent>,
}

impl Default for ControlbarProfile {
    fn default() -> Self {
        Self::new()
    }
}

impl PartialEq for ControlbarProfile {
    /// Deep comparison of the profile's model map, matching upstream
    /// `ControlbarProfile::operator==`.
    fn eq(&self, other: &Self) -> bool {
        if self.models.len() != other.models.len() {
            return false;
        }
        self.models.iter().all(|(id, model)| {
            other
                .models
                .get(id)
                .is_some_and(|other_model| other_model.slots == model.slots)
        })
    }
}

impl Eq for ControlbarProfile {}

impl ControlbarProfile {
    /// Constructs a new profile with default name `"N/A"` and no models.
    pub fn new() -> Self {
        Self {
            name: DEFAULT_PROFILE_NAME.to_owned(),
            pause_control_list_generation: false,
            models: BTreeMap::new(),
            events: Vec::new(),
        }
    }

    /// Constructs a new profile with the specified initial name.
    pub fn with_name(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::new()
        }
    }

    /// Creates a new [`PlayerControlbarModel`] for `identifier`.
    ///
    /// Returns `None` if `identifier` already exists (duplicate identifiers are
    /// disallowed, matching upstream `ControlbarProfile::newModel`).
    pub fn new_model(&mut self, identifier: i32) -> Option<&mut PlayerControlbarModel> {
        match self.models.entry(identifier) {
            Entry::Occupied(_) => None,
            Entry::Vacant(slot) => Some(slot.insert(PlayerControlbarModel::new())),
        }
    }

    /// Fallible variant of [`Self::new_model`] returning [`VlcResult`].
    pub fn try_new_model(&mut self, identifier: i32) -> VlcResult<&mut PlayerControlbarModel> {
        self.new_model(identifier).ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "controlbar model identifier {identifier} already exists"
            ))
        })
    }

    /// Returns a reference to the model registered under `identifier`, if any.
    pub fn get_model(&self, identifier: i32) -> Option<&PlayerControlbarModel> {
        self.models.get(&identifier)
    }

    /// Returns a mutable reference to the model registered under `identifier`, if any.
    pub fn get_model_mut(&mut self, identifier: i32) -> Option<&mut PlayerControlbarModel> {
        self.models.get_mut(&identifier)
    }

    fn emit_dirty_if_changed(&mut self, was_profile_dirty: bool) {
        let now_dirty = self.dirty();
        if now_dirty != was_profile_dirty {
            self.events
                .push(ControlbarProfileEvent::DirtyChanged(now_dirty));
        }
    }

    /// Sets the `[left, center, right]` control lists for `identifier`, creating the
    /// model if absent, and marks that model dirty.
    pub fn set_model_data(&mut self, identifier: i32, data: ControlbarData) {
        let was_profile_dirty = self.dirty();

        let (content_changed, became_dirty) = {
            let model = self
                .models
                .entry(identifier)
                .or_insert_with(PlayerControlbarModel::new);
            let content_changed = model.load_models(data);
            let became_dirty = model.set_dirty(true);
            (content_changed, became_dirty)
        };

        if became_dirty {
            self.emit_dirty_if_changed(was_profile_dirty);
        }

        if content_changed && !self.pause_control_list_generation {
            let _ = self.generate_linear_control_list();
        }
    }

    /// Returns the `[left, center, right]` control lists for `identifier`, or empty
    /// arrays if `identifier` is not present.
    pub fn get_model_data(&self, identifier: i32) -> ControlbarData {
        self.get_model(identifier)
            .map(PlayerControlbarModel::serialize_models)
            .unwrap_or_default()
    }

    /// Removes the model registered under `identifier`.
    ///
    /// Returns `true` if a model was removed.
    pub fn delete_model(&mut self, identifier: i32) -> bool {
        let was_profile_dirty = self.dirty();
        let Some(removed) = self.models.remove(&identifier) else {
            return false;
        };

        if removed.dirty() {
            self.emit_dirty_if_changed(was_profile_dirty);
        }

        if !self.pause_control_list_generation {
            let _ = self.generate_linear_control_list();
        }
        true
    }

    /// Returns `true` if any contained model is dirty (`m_dirty > 0`).
    pub fn dirty(&self) -> bool {
        self.models.values().any(PlayerControlbarModel::dirty)
    }

    /// Returns the count of dirty models in this profile (`m_dirty`).
    pub fn dirty_count(&self) -> usize {
        self.models.values().filter(|m| m.dirty()).count()
    }

    /// Updates the dirty flag of a specific model and emits `DirtyChanged` if the
    /// overall profile dirty state changes.
    pub fn set_model_dirty(&mut self, identifier: i32, dirty: bool) -> bool {
        let was_profile_dirty = self.dirty();
        let Some(model) = self.models.get_mut(&identifier) else {
            return false;
        };
        if !model.set_dirty(dirty) {
            return false;
        }
        self.emit_dirty_if_changed(was_profile_dirty);
        true
    }

    /// Returns the profile name (`m_name`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Clears the dirty flag on all contained models.
    pub fn reset_dirty(&mut self) {
        if !self.dirty() {
            return;
        }

        for model in self.models.values_mut() {
            model.set_dirty(false);
        }
        self.events
            .push(ControlbarProfileEvent::DirtyChanged(false));
    }

    /// Sets the profile name and emits [`ControlbarProfileEvent::NameChanged`] if changed.
    pub fn set_name(&mut self, name: impl Into<String>) {
        let next = name.into();
        if next == self.name {
            return;
        }
        self.name = next.clone();
        self.events.push(ControlbarProfileEvent::NameChanged(next));
    }

    /// Batch-loads a slice of [`Configuration`] entries while pausing intermediate
    /// linear control list generation, then generates the linear list once.
    pub fn inject_model(&mut self, model_data: &[Configuration]) {
        self.pause_control_list_generation = true;

        for cfg in model_data {
            self.set_model_data(cfg.identifier, cfg.data.clone());
        }

        self.pause_control_list_generation = false;
        let _ = self.generate_linear_control_list();
    }

    /// Computes the flattened control ID list across all models in ascending
    /// identifier order (`left + center + right` for each model).
    pub fn linear_control_list(&self) -> Vec<i32> {
        let mut linear_controls = Vec::new();
        for model in self.models.values() {
            let [left, center, right] = model.serialize_models();
            linear_controls.extend(left);
            linear_controls.extend(center);
            linear_controls.extend(right);
        }
        linear_controls
    }

    /// Generates the linear control list and emits
    /// [`ControlbarProfileEvent::ControlListChanged`] unless paused.
    pub fn generate_linear_control_list(&mut self) -> Option<Vec<i32>> {
        if self.pause_control_list_generation {
            return None;
        }
        let linear_controls = self.linear_control_list();
        self.events.push(ControlbarProfileEvent::ControlListChanged(
            linear_controls.clone(),
        ));
        Some(linear_controls)
    }

    /// Returns the number of registered player controlbar models.
    pub fn model_count(&self) -> usize {
        self.models.len()
    }

    /// Returns an immutable reference to the ordered map of models.
    pub fn models(&self) -> &BTreeMap<i32, PlayerControlbarModel> {
        &self.models
    }

    /// Returns all recorded signal events without draining them.
    pub fn events(&self) -> &[ControlbarProfileEvent] {
        &self.events
    }

    /// Drains and returns all recorded signal events.
    pub fn take_events(&mut self) -> Vec<ControlbarProfileEvent> {
        std::mem::take(&mut self.events)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_state_and_name_change_signals() {
        let mut profile = ControlbarProfile::new();
        assert_eq!(profile.name(), DEFAULT_PROFILE_NAME);
        assert!(!profile.dirty());
        assert_eq!(profile.model_count(), 0);
        assert!(profile.get_model(0).is_none());

        profile.set_name("N/A");
        assert!(profile.take_events().is_empty());

        profile.set_name("Custom Profile");
        assert_eq!(profile.name(), "Custom Profile");
        assert_eq!(
            profile.take_events(),
            vec![ControlbarProfileEvent::NameChanged(
                "Custom Profile".to_owned()
            )]
        );
    }

    #[test]
    fn new_model_rejects_duplicates_and_tracks_dirty_lifecycle() {
        let mut profile = ControlbarProfile::new();
        assert!(profile.new_model(1).is_some());
        assert!(profile.new_model(1).is_none());
        assert!(matches!(profile.try_new_model(1), Err(VlcError::InvalidArg(_))));

        profile.set_model_data(1, [vec![10, 11], vec![20], vec![30, 31]]);
        assert!(profile.dirty());
        assert_eq!(profile.dirty_count(), 1);
        assert_eq!(
            profile.get_model_data(1),
            [vec![10, 11], vec![20], vec![30, 31]]
        );
        assert_eq!(profile.get_model_data(99), [vec![], vec![], vec![]]);

        let events = profile.take_events();
        assert_eq!(
            events,
            vec![
                ControlbarProfileEvent::DirtyChanged(true),
                ControlbarProfileEvent::ControlListChanged(vec![10, 11, 20, 30, 31]),
            ]
        );

        profile.reset_dirty();
        assert!(!profile.dirty());
        assert_eq!(profile.dirty_count(), 0);
        assert_eq!(
            profile.take_events(),
            vec![ControlbarProfileEvent::DirtyChanged(false)]
        );

        // Second reset when already clean is a no-op.
        profile.reset_dirty();
        assert!(profile.take_events().is_empty());
    }

    #[test]
    fn inject_model_pauses_intermediate_generation_and_preserves_order() {
        let mut profile = ControlbarProfile::new();
        let configs = vec![
            Configuration {
                identifier: 2,
                data: [vec![100], vec![101], vec![]],
            },
            Configuration {
                identifier: 0,
                data: [vec![1, 2], vec![3], vec![4]],
            },
        ];

        profile.inject_model(&configs);

        assert!(profile.dirty());
        assert_eq!(profile.dirty_count(), 2);
        // BTreeMap orders identifier 0 before identifier 2, matching QMap.
        assert_eq!(
            profile.take_events(),
            vec![
                ControlbarProfileEvent::DirtyChanged(true),
                ControlbarProfileEvent::ControlListChanged(vec![1, 2, 3, 4, 100, 101]),
            ]
        );

        assert!(profile.delete_model(0));
        assert!(!profile.delete_model(0));
        assert!(profile.dirty());
        assert_eq!(profile.dirty_count(), 1);
        assert_eq!(profile.linear_control_list(), vec![100, 101]);
    }

    #[test]
    fn deep_equality_compares_models_like_upstream() {
        let mut a = ControlbarProfile::with_name("Profile A");
        let mut b = ControlbarProfile::with_name("Profile B");

        a.set_model_data(0, [vec![1], vec![2], vec![3]]);
        b.set_model_data(0, [vec![1], vec![2], vec![3]]);
        assert_eq!(a, b);

        b.set_model_data(0, [vec![1], vec![9], vec![3]]);
        assert_ne!(a, b);
    }
}
