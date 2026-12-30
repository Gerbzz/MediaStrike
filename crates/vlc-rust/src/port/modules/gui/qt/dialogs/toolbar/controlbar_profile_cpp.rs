//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/toolbar/controlbar_profile.cpp`
//! (and its interface in `modules/gui/qt/dialogs/toolbar/controlbar_profile.hpp`).
//!
//! Copyright (C) 2021 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//! GNU General Public License for more details.

use std::collections::BTreeMap;
use std::fmt;

use crate::prelude::*;

/// Default name assigned to a newly constructed [`ControlbarProfile`].
///
/// Mirrors `QStringLiteral("N/A")` in `controlbar_profile.hpp`.
pub const DEFAULT_PROFILE_NAME: &str = "N/A";

/// Three-region control list data `[left, center, right]` for a single player controlbar.
///
/// Mirrors `std::array<QVector<int>, 3>`.
pub type ControlbarSectionData = [Vec<i32>; 3];

/// Known player identifiers matching `PlayerControlbarModel::PlayerIdentifier`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
pub enum PlayerIdentifier {
    Videoplayer = 0,
    Audioplayer = 1,
    Miniplayer = 2,
}

/// Configuration entry for injecting a model into [`ControlbarProfile`].
///
/// Mirrors `ControlbarProfile::Configuration`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ControlbarConfiguration {
    pub identifier: i32,
    pub data: ControlbarSectionData,
}

impl ControlbarConfiguration {
    /// Creates a new configuration entry for `identifier` and `[left, center, right]` data.
    pub fn new(identifier: i32, data: ControlbarSectionData) -> Self {
        Self { identifier, data }
    }
}

/// Self-contained model for a single player's controlbar (`left`, `center`, `right`).
///
/// Mirrors the `PlayerControlbarModel` contract consumed by `ControlbarProfile`.
#[derive(Debug, Clone, Eq)]
pub struct PlayerControlbarModel {
    left: Vec<i32>,
    center: Vec<i32>,
    right: Vec<i32>,
    dirty: bool,
    empty: bool,
}

impl Default for PlayerControlbarModel {
    fn default() -> Self {
        Self::new()
    }
}

impl PartialEq for PlayerControlbarModel {
    /// Deep comparison matching `PlayerControlbarModel::operator==` (compares control sections).
    fn eq(&self, other: &Self) -> bool {
        self.left == other.left && self.center == other.center && self.right == other.right
    }
}

impl PlayerControlbarModel {
    /// Creates an empty, clean [`PlayerControlbarModel`].
    pub fn new() -> Self {
        Self {
            left: Vec::new(),
            center: Vec::new(),
            right: Vec::new(),
            dirty: false,
            empty: true,
        }
    }

    /// Returns whether this controlbar model has unsaved edits.
    pub fn dirty(&self) -> bool {
        self.dirty
    }

    /// Sets the `dirty` flag. Returns `true` if the flag value changed.
    pub fn set_dirty(&mut self, dirty: bool) -> bool {
        if self.dirty == dirty {
            return false;
        }
        self.dirty = dirty;
        true
    }

    /// Returns whether all three control sections (`left`, `center`, `right`) are empty.
    pub fn empty(&self) -> bool {
        self.empty
    }

    /// Returns a slice of control IDs in the left section.
    pub fn left(&self) -> &[i32] {
        &self.left
    }

    /// Returns a slice of control IDs in the center section.
    pub fn center(&self) -> &[i32] {
        &self.center
    }

    /// Returns a slice of control IDs in the right section.
    pub fn right(&self) -> &[i32] {
        &self.right
    }

    /// Replaces the left section controls and updates `empty`/`dirty` state.
    pub fn set_left(&mut self, controls: Vec<i32>) {
        self.left = controls;
        self.refresh_empty_and_mark_dirty();
    }

    /// Replaces the center section controls and updates `empty`/`dirty` state.
    pub fn set_center(&mut self, controls: Vec<i32>) {
        self.center = controls;
        self.refresh_empty_and_mark_dirty();
    }

    /// Replaces the right section controls and updates `empty`/`dirty` state.
    pub fn set_right(&mut self, controls: Vec<i32>) {
        self.right = controls;
        self.refresh_empty_and_mark_dirty();
    }

    /// Serializes `[left, center, right]` control IDs.
    ///
    /// Mirrors `PlayerControlbarModel::serializeModels()`.
    pub fn serialize_models(&self) -> ControlbarSectionData {
        [self.left.clone(), self.center.clone(), self.right.clone()]
    }

    /// Loads `[left, center, right]` control IDs into this model.
    ///
    /// Mirrors `PlayerControlbarModel::loadModels()`. Marks the model dirty and updates `empty`.
    /// Returns `true` if `dirty` transitioned from `false` to `true`.
    pub fn load_models(&mut self, data: &[Vec<i32>; 3]) -> bool {
        self.left.clone_from(&data[0]);
        self.center.clone_from(&data[1]);
        self.right.clone_from(&data[2]);
        self.refresh_empty_and_mark_dirty()
    }

    fn refresh_empty_and_mark_dirty(&mut self) -> bool {
        self.empty = self.left.is_empty() && self.center.is_empty() && self.right.is_empty();
        self.set_dirty(true)
    }
}

/// Toolbar controlbar profile owning per-player [`PlayerControlbarModel`] instances.
///
/// Mirrors `ControlbarProfile` from `modules/gui/qt/dialogs/toolbar/controlbar_profile.cpp`.
pub struct ControlbarProfile {
    /// Count of models in `models` whose `dirty` flag is `true`.
    dirty_count: usize,
    name: String,
    pause_control_list_generation: bool,
    /// Ordered map mirroring `QMap<int, PlayerControlbarModel *>`.
    models: BTreeMap<i32, PlayerControlbarModel>,
    dirty_changed_listeners: Vec<Box<dyn FnMut(bool)>>,
    name_changed_listeners: Vec<Box<dyn FnMut(&str)>>,
    control_list_changed_listeners: Vec<Box<dyn FnMut(&[i32])>>,
}

impl Default for ControlbarProfile {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for ControlbarProfile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ControlbarProfile")
            .field("name", &self.name)
            .field("dirty", &self.dirty())
            .field("dirty_count", &self.dirty_count)
            .field(
                "pause_control_list_generation",
                &self.pause_control_list_generation,
            )
            .field("models", &self.models)
            .field(
                "control_list_changed_listeners",
                &self.control_list_changed_listeners.len(),
            )
            .finish()
    }
}

impl PartialEq for ControlbarProfile {
    /// Deep comparison matching `ControlbarProfile::operator==`:
    /// compares the map of models and each model's serialized controls.
    fn eq(&self, other: &Self) -> bool {
        if self.models.len() != other.models.len() {
            return false;
        }
        self.models
            .iter()
            .all(|(id, model)| other.models.get(id) == Some(model))
    }
}

impl Eq for ControlbarProfile {}

impl ControlbarProfile {
    /// Creates a new profile with default name `"N/A"` and no models.
    pub fn new() -> Self {
        Self {
            dirty_count: 0,
            name: DEFAULT_PROFILE_NAME.to_owned(),
            pause_control_list_generation: false,
            models: BTreeMap::new(),
            dirty_changed_listeners: Vec::new(),
            name_changed_listeners: Vec::new(),
            control_list_changed_listeners: Vec::new(),
        }
    }

    /// Creates and registers a new [`PlayerControlbarModel`] for `identifier`.
    ///
    /// Returns `None` if `identifier` already exists (duplicate identifiers are disallowed),
    /// matching `ControlbarProfile::newModel(int)`.
    pub fn new_model(&mut self, identifier: i32) -> Option<&PlayerControlbarModel> {
        if self.models.contains_key(&identifier) {
            return None;
        }
        self.models.insert(identifier, PlayerControlbarModel::new());
        self.models.get(&identifier)
    }

    /// Fallible variant of [`Self::new_model`] returning [`VlcResult`].
    pub fn try_new_model(&mut self, identifier: i32) -> VlcResult<&PlayerControlbarModel> {
        self.new_model(identifier).ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "controlbar model identifier {identifier} already exists"
            ))
        })
    }

    /// Returns a reference to the model registered under `identifier`, if any.
    ///
    /// Mirrors `ControlbarProfile::getModel(int) const`.
    pub fn get_model(&self, identifier: i32) -> Option<&PlayerControlbarModel> {
        self.models.get(&identifier)
    }

    /// Loads `[left, center, right]` data into the model for `identifier`, creating the model
    /// first if needed, and marks it dirty.
    ///
    /// Mirrors `ControlbarProfile::setModelData(int, const std::array<QVector<int>, 3> &)`.
    pub fn set_model_data(&mut self, identifier: i32, data: &[Vec<i32>; 3]) {
        if !self.models.contains_key(&identifier) && self.new_model(identifier).is_none() {
            return;
        }

        let was_dirty = self
            .models
            .get(&identifier)
            .is_some_and(PlayerControlbarModel::dirty);

        if let Some(model) = self.models.get_mut(&identifier) {
            model.load_models(data);
            model.set_dirty(true);
        }

        if !was_dirty {
            self.dirty_count += 1;
            self.emit_dirty_changed();
        }

        self.generate_linear_control_list();
    }

    /// Returns serialized `[left, center, right]` data for `identifier`, or empty vectors if absent.
    ///
    /// Mirrors `ControlbarProfile::getModelData(int) const`.
    pub fn get_model_data(&self, identifier: i32) -> ControlbarSectionData {
        match self.get_model(identifier) {
            Some(model) => model.serialize_models(),
            None => [Vec::new(), Vec::new(), Vec::new()],
        }
    }

    /// Deletes the model registered under `identifier`, if present.
    ///
    /// If the removed model was dirty, decrements `dirty_count` and notifies `dirtyChanged`,
    /// matching `~PlayerControlbarModel()` clearing dirty on `deleteLater()`.
    /// Returns `true` if a model was removed.
    pub fn delete_model(&mut self, identifier: i32) -> bool {
        if let Some(removed) = self.models.remove(&identifier) {
            if removed.dirty() {
                self.dirty_count = self.dirty_count.saturating_sub(1);
                self.emit_dirty_changed();
            }
            true
        } else {
            false
        }
    }

    /// Sets the profile name and emits `nameChanged` if it changed.
    ///
    /// Mirrors `ControlbarProfile::setName(const QString &)`.
    pub fn set_name(&mut self, name: impl Into<String>) {
        let name = name.into();
        if name == self.name {
            return;
        }
        self.name = name;
        for listener in &mut self.name_changed_listeners {
            listener(&self.name);
        }
    }

    /// Returns `true` if any owned model is dirty (`m_dirty > 0`).
    ///
    /// Mirrors `ControlbarProfile::dirty() const`.
    pub fn dirty(&self) -> bool {
        self.dirty_count > 0
    }

    /// Returns the number of currently dirty models in this profile.
    pub fn dirty_count(&self) -> usize {
        self.dirty_count
    }

    /// Returns the profile's display name.
    ///
    /// Mirrors `ControlbarProfile::name() const`.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the number of models currently owned by this profile.
    pub fn model_count(&self) -> usize {
        self.models.len()
    }

    /// Returns the sorted identifiers of all models in this profile.
    pub fn model_identifiers(&self) -> Vec<i32> {
        self.models.keys().copied().collect()
    }

    /// Sets the dirty state of a specific model and updates profile `dirty_count` & listeners.
    pub fn set_model_dirty(&mut self, identifier: i32, dirty: bool) -> bool {
        let changed = match self.models.get_mut(&identifier) {
            Some(model) => model.set_dirty(dirty),
            None => return false,
        };

        if changed {
            if dirty {
                self.dirty_count += 1;
            } else {
                self.dirty_count = self.dirty_count.saturating_sub(1);
            }
            self.emit_dirty_changed();
        }
        true
    }

    /// Runs a mutating closure against the model for `identifier`, keeping `dirty_count`,
    /// `dirtyChanged`, and `controlListChanged` synchronized with model mutations.
    pub fn with_model_mut<F, R>(&mut self, identifier: i32, f: F) -> Option<R>
    where
        F: FnOnce(&mut PlayerControlbarModel) -> R,
    {
        let (result, dirty_delta, controls_changed) = {
            let model = self.models.get_mut(&identifier)?;
            let prev_dirty = model.dirty();
            let prev_controls = model.serialize_models();
            let result = f(model);
            let controls_changed = model.serialize_models() != prev_controls;
            if controls_changed {
                model.set_dirty(true);
            }
            let new_dirty = model.dirty();
            let dirty_delta: i8 = match (prev_dirty, new_dirty) {
                (false, true) => 1,
                (true, false) => -1,
                _ => 0,
            };
            (result, dirty_delta, controls_changed)
        };

        if dirty_delta > 0 {
            self.dirty_count += 1;
            self.emit_dirty_changed();
        } else if dirty_delta < 0 {
            self.dirty_count = self.dirty_count.saturating_sub(1);
            self.emit_dirty_changed();
        }

        if controls_changed {
            self.generate_linear_control_list();
        }

        Some(result)
    }

    /// Bulk-injects model configurations while pausing intermediate linear control list generation,
    /// then generates the linear control list once at the end.
    ///
    /// Mirrors `ControlbarProfile::injectModel(const QVector<Configuration> &)`.
    pub fn inject_model(&mut self, model_data: &[ControlbarConfiguration]) {
        self.pause_control_list_generation = true;

        for cfg in model_data {
            self.set_model_data(cfg.identifier, &cfg.data);
        }

        self.pause_control_list_generation = false;

        self.generate_linear_control_list();
    }

    /// Computes the concatenated linear list of control IDs across all models in ascending
    /// identifier order (`left + center + right` per model).
    pub fn linear_control_list(&self) -> Vec<i32> {
        let mut linear_controls = Vec::new();
        for model in self.models.values() {
            let [left, center, right] = model.serialize_models();
            linear_controls.extend_from_slice(&left);
            linear_controls.extend_from_slice(&center);
            linear_controls.extend_from_slice(&right);
        }
        linear_controls
    }

    /// Emits `controlListChanged` with the concatenated control IDs if generation is not paused
    /// and at least one listener is connected.
    ///
    /// Mirrors `ControlbarProfile::generateLinearControlList()`.
    pub fn generate_linear_control_list(&mut self) {
        if self.pause_control_list_generation {
            return;
        }

        // Don't bother if there is no receiver (connection):
        if self.control_list_changed_listeners.is_empty() {
            return;
        }

        let linear_controls = self.linear_control_list();
        for listener in &mut self.control_list_changed_listeners {
            listener(&linear_controls);
        }
    }

    /// Clears the dirty state on all owned models and emits `dirtyChanged(false)` if previously dirty.
    ///
    /// Mirrors `ControlbarProfile::resetDirty()`.
    pub fn reset_dirty(&mut self) {
        if !self.dirty() {
            return;
        }

        for model in self.models.values_mut() {
            if model.set_dirty(false) {
                self.dirty_count = self.dirty_count.saturating_sub(1);
                let is_dirty = self.dirty_count > 0;
                for listener in &mut self.dirty_changed_listeners {
                    listener(is_dirty);
                }
            }
        }

        self.emit_dirty_changed();
    }

    /// Registers a listener for the `dirtyChanged(bool)` signal.
    pub fn connect_dirty_changed(&mut self, listener: impl FnMut(bool) + 'static) {
        self.dirty_changed_listeners.push(Box::new(listener));
    }

    /// Registers a listener for the `nameChanged(QString)` signal.
    pub fn connect_name_changed(&mut self, listener: impl FnMut(&str) + 'static) {
        self.name_changed_listeners.push(Box::new(listener));
    }

    /// Registers a listener for the `controlListChanged(QVector<int>)` signal.
    pub fn connect_control_list_changed(&mut self, listener: impl FnMut(&[i32]) + 'static) {
        self.control_list_changed_listeners
            .push(Box::new(listener));
    }

    fn emit_dirty_changed(&mut self) {
        let is_dirty = self.dirty();
        for listener in &mut self.dirty_changed_listeners {
            listener(is_dirty);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn test_profile_defaults_and_name_change_signal() {
        let mut profile = ControlbarProfile::new();
        assert_eq!(profile.name(), DEFAULT_PROFILE_NAME);
        assert!(!profile.dirty());
        assert_eq!(profile.dirty_count(), 0);
        assert_eq!(profile.model_count(), 0);

        let observed_names: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
        let observed_clone = Rc::clone(&observed_names);
        profile.connect_name_changed(move |name| {
            observed_clone.borrow_mut().push(name.to_owned());
        });

        profile.set_name("N/A");
        assert!(observed_names.borrow().is_empty());

        profile.set_name("Minimalist");
        profile.set_name("Minimalist");
        assert_eq!(profile.name(), "Minimalist");
        assert_eq!(*observed_names.borrow(), vec!["Minimalist".to_owned()]);
    }

    #[test]
    fn test_model_lifecycle_dirty_tracking_and_reset() {
        let mut profile = ControlbarProfile::new();
        let dirty_events: Rc<RefCell<Vec<bool>>> = Rc::new(RefCell::new(Vec::new()));
        let dirty_clone = Rc::clone(&dirty_events);
        profile.connect_dirty_changed(move |dirty| {
            dirty_clone.borrow_mut().push(dirty);
        });

        assert!(profile.new_model(PlayerIdentifier::Videoplayer as i32).is_some());
        assert!(profile.new_model(PlayerIdentifier::Videoplayer as i32).is_none());
        assert!(profile
            .try_new_model(PlayerIdentifier::Videoplayer as i32)
            .is_err());

        profile.set_model_data(
            PlayerIdentifier::Videoplayer as i32,
            &[vec![0, 1], vec![2], vec![3, 4]],
        );
        profile.set_model_data(
            PlayerIdentifier::Audioplayer as i32,
            &[vec![5], vec![], vec![6]],
        );

        assert!(profile.dirty());
        assert_eq!(profile.dirty_count(), 2);
        assert_eq!(
            profile.get_model_data(PlayerIdentifier::Videoplayer as i32),
            [vec![0, 1], vec![2], vec![3, 4]]
        );
        assert_eq!(
            profile.get_model_data(999),
            [Vec::new(), Vec::new(), Vec::new()]
        );

        // Deleting one dirty model leaves the other dirty model active.
        assert!(profile.delete_model(PlayerIdentifier::Audioplayer as i32));
        assert!(!profile.delete_model(PlayerIdentifier::Audioplayer as i32));
        assert!(profile.dirty());
        assert_eq!(profile.dirty_count(), 1);

        profile.reset_dirty();
        assert!(!profile.dirty());
        assert_eq!(profile.dirty_count(), 0);
        // No-op when already clean.
        let count_before = dirty_events.borrow().len();
        profile.reset_dirty();
        assert_eq!(dirty_events.borrow().len(), count_before);
        assert_eq!(dirty_events.borrow().last().copied(), Some(false));
    }

    #[test]
    fn test_inject_model_batches_linear_control_list() {
        let mut profile = ControlbarProfile::new();
        let emissions: Rc<RefCell<Vec<Vec<i32>>>> = Rc::new(RefCell::new(Vec::new()));
        let emissions_clone = Rc::clone(&emissions);
        profile.connect_control_list_changed(move |list| {
            emissions_clone.borrow_mut().push(list.to_vec());
        });

        let configs = vec![
            ControlbarConfiguration::new(2, [vec![20], vec![21], vec![22]]),
            ControlbarConfiguration::new(0, [vec![1, 2], vec![3], vec![4, 5]]),
        ];
        profile.inject_model(&configs);

        // Paused during injection, so exactly one linear control list emission occurs at the end,
        // ordered by ascending identifier (0 before 2) because BTreeMap mirrors QMap ordering.
        assert_eq!(emissions.borrow().len(), 1);
        assert_eq!(
            emissions.borrow()[0],
            vec![1, 2, 3, 4, 5, 20, 21, 22]
        );
        assert_eq!(profile.model_identifiers(), vec![0, 2]);
    }

    #[test]
    fn test_deep_equality_and_with_model_mut() {
        let mut a = ControlbarProfile::new();
        let mut b = ControlbarProfile::new();
        a.set_name("Profile A");
        b.set_name("Profile B");

        a.set_model_data(0, &[vec![10], vec![11], vec![12]]);
        b.set_model_data(0, &[vec![10], vec![11], vec![12]]);
        b.reset_dirty();

        // Operator== compares models deeply, independent of name and dirty state.
        assert_eq!(a, b);

        b.with_model_mut(0, |model| {
            model.set_right(vec![12, 13]);
        });
        assert!(b.dirty());
        assert_ne!(a, b);
    }
}
