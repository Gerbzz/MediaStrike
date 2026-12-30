//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/player/player_controlbar_model.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/player/player_controlbar_model.hpp` (and companion
//!   `player_controlbar_model.cpp` semantics)
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with upstream LGPL-2.1-or-later / GPL-2.0-or-later)

use std::collections::BTreeMap;

use crate::prelude::*;

/// Identifier for the different player controlbar layouts configurable in Qt.
///
/// Mirrors `PlayerControlbarModel::PlayerIdentifier`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(i32)]
pub enum PlayerIdentifier {
    Videoplayer = 0,
    Audioplayer = 1,
    Miniplayer = 2,
}

impl PlayerIdentifier {
    /// All known player identifiers in enum declaration order.
    pub const ALL: [Self; 3] = [Self::Videoplayer, Self::Audioplayer, Self::Miniplayer];

    /// Converts a raw integer discriminant into a `PlayerIdentifier`.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Videoplayer),
            1 => Some(Self::Audioplayer),
            2 => Some(Self::Miniplayer),
            _ => None,
        }
    }

    /// Returns the integer discriminant of this identifier.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Returns the canonical enumerator key name (matching `QMetaEnum::key`).
    pub const fn key_name(self) -> &'static str {
        match self {
            Self::Videoplayer => "Videoplayer",
            Self::Audioplayer => "Audioplayer",
            Self::Miniplayer => "Miniplayer",
        }
    }

    /// Returns the human-readable display name from `PLAYER_IDENTIFIER_DICTIONARY`.
    pub fn display_name(self) -> &'static str {
        PLAYER_IDENTIFIER_DICTIONARY
            .iter()
            .find_map(|&(id, label)| if id == self { Some(label) } else { None })
            .unwrap_or_else(|| self.key_name())
    }
}

impl TryFrom<i32> for PlayerIdentifier {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        Self::from_i32(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown PlayerIdentifier: {value}")))
    }
}

/// Static lookup table mapping `PlayerIdentifier` values to displayable labels.
///
/// Mirrors `PlayerControlbarModel::playerIdentifierDictionary`.
pub const PLAYER_IDENTIFIER_DICTIONARY: [(PlayerIdentifier, &str); 3] = [
    (PlayerIdentifier::Videoplayer, "Video player"),
    (PlayerIdentifier::Audioplayer, "Audio player"),
    (PlayerIdentifier::Miniplayer, "Mini player"),
];

/// Entry returned by [`PlayerControlbarModel::available_player_identifiers`].
///
/// Mirrors each `QVariantMap` item with `"identifier"` and `"name"` properties.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlayerIdentifierEntry {
    pub identifier: PlayerIdentifier,
    pub name: String,
}

impl PlayerIdentifierEntry {
    /// Converts this entry into a [`VlcMeta`] key-value representation.
    pub fn to_vlc_meta(&self) -> VlcMeta {
        let mut meta = VlcMeta::new();
        meta.set("identifier", self.identifier.as_i32().to_string());
        meta.set("name", self.name.clone());
        meta
    }
}

/// Self-contained list model for a single section (left, center, or right) of
/// a player controlbar.
///
/// Mirrors the `ControlListModel` contract used by `PlayerControlbarModel`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ControlListModel {
    controls: Vec<i32>,
}

impl ControlListModel {
    /// Creates an empty `ControlListModel`.
    pub fn new() -> Self {
        Self {
            controls: Vec::new(),
        }
    }

    /// Creates a `ControlListModel` initialized with the given control IDs.
    pub fn with_controls(controls: Vec<i32>) -> Self {
        Self { controls }
    }

    /// Returns the number of controls in this model (`rowCount`).
    pub fn row_count(&self) -> usize {
        self.controls.len()
    }

    /// Returns `true` when there are no controls in this section.
    pub fn is_empty(&self) -> bool {
        self.controls.is_empty()
    }

    /// Returns a cloned list of control IDs (`getControls`).
    pub fn get_controls(&self) -> Vec<i32> {
        self.controls.clone()
    }

    /// Returns an immutable slice of control IDs.
    pub fn as_slice(&self) -> &[i32] {
        &self.controls
    }

    /// Replaces the control IDs in this model (`setControls`).
    pub fn set_controls(&mut self, list: Vec<i32>) {
        self.controls = list;
    }

    /// Inserts a control ID at `index`.
    pub fn insert(&mut self, index: usize, control_id: i32) -> VlcResult<()> {
        if index > self.controls.len() {
            return Err(VlcError::InvalidArg(format!(
                "insert index {index} out of bounds (len {})",
                self.controls.len()
            )));
        }
        self.controls.insert(index, control_id);
        Ok(())
    }

    /// Moves a control from `src` index to `dest` index.
    pub fn move_control(&mut self, src: usize, dest: usize) -> VlcResult<()> {
        if src >= self.controls.len() || dest >= self.controls.len() {
            return Err(VlcError::InvalidArg(format!(
                "move indices ({src} -> {dest}) out of bounds (len {})",
                self.controls.len()
            )));
        }
        if src != dest {
            let item = self.controls.remove(src);
            self.controls.insert(dest, item);
        }
        Ok(())
    }

    /// Removes and returns the control ID at `index`.
    pub fn remove(&mut self, index: usize) -> VlcResult<i32> {
        if index >= self.controls.len() {
            return Err(VlcError::InvalidArg(format!(
                "remove index {index} out of bounds (len {})",
                self.controls.len()
            )));
        }
        Ok(self.controls.remove(index))
    }

    /// Clears all controls from this model.
    pub fn clear(&mut self) {
        self.controls.clear();
    }
}

/// Identifies one of the three controlbar regions in [`PlayerControlbarModel`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ControlbarSlot {
    Left,
    Center,
    Right,
}

/// Signals emitted by [`PlayerControlbarModel`] on state or content transitions.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PlayerControlbarSignal {
    DirtyChanged(bool),
    EmptyChanged(bool),
    ControlListChanged,
}

/// Pure-Rust model representing left, center, and right control lists for a
/// VLC Qt player controlbar.
///
/// Mirrors `PlayerControlbarModel` from `player_controlbar_model.hpp`.
#[derive(Debug, Clone)]
pub struct PlayerControlbarModel {
    m_dirty: bool,
    m_empty: bool,
    m_left: ControlListModel,
    m_center: ControlListModel,
    m_right: ControlListModel,
    signals: Vec<PlayerControlbarSignal>,
}

impl Default for PlayerControlbarModel {
    fn default() -> Self {
        Self::new()
    }
}

impl PartialEq for PlayerControlbarModel {
    fn eq(&self, other: &Self) -> bool {
        self.m_left == other.m_left
            && self.m_center == other.m_center
            && self.m_right == other.m_right
    }
}

impl Eq for PlayerControlbarModel {}

impl Drop for PlayerControlbarModel {
    fn drop(&mut self) {
        self.set_dirty(false);
    }
}

impl PlayerControlbarModel {
    /// Constructs a new empty `PlayerControlbarModel` (`dirty = false`, `empty = true`).
    pub fn new() -> Self {
        Self {
            m_dirty: false,
            m_empty: true,
            m_left: ControlListModel::new(),
            m_center: ControlListModel::new(),
            m_right: ControlListModel::new(),
            signals: Vec::new(),
        }
    }

    /// Returns the dictionary mapping [`PlayerIdentifier`] values to display strings.
    pub fn player_identifier_dictionary() -> BTreeMap<PlayerIdentifier, &'static str> {
        PLAYER_IDENTIFIER_DICTIONARY.iter().copied().collect()
    }

    /// Lists all available player identifiers with their displayable names.
    ///
    /// Mirrors `PlayerControlbarModel::availablePlayerIdentifiers()`.
    pub fn available_player_identifiers() -> Vec<PlayerIdentifierEntry> {
        let dict = Self::player_identifier_dictionary();
        PlayerIdentifier::ALL
            .iter()
            .map(|&identifier| {
                let name = dict
                    .get(&identifier)
                    .copied()
                    .unwrap_or_else(|| identifier.key_name())
                    .to_owned();
                PlayerIdentifierEntry { identifier, name }
            })
            .collect()
    }

    /// Returns `true` if the model has unsaved modifications.
    pub fn dirty(&self) -> bool {
        self.m_dirty
    }

    /// Returns `true` if all three controlbar regions (`left`, `center`, `right`) are empty.
    pub fn empty(&self) -> bool {
        self.m_empty
    }

    /// Sets the `dirty` flag, emitting [`PlayerControlbarSignal::DirtyChanged`] if changed.
    pub fn set_dirty(&mut self, dirty: bool) {
        if self.m_dirty == dirty {
            return;
        }
        self.m_dirty = dirty;
        self.signals.push(PlayerControlbarSignal::DirtyChanged(dirty));
    }

    /// Serializes the `left`, `center`, and `right` control lists into a 3-element array.
    pub fn serialize_models(&self) -> [Vec<i32>; 3] {
        [
            self.m_left.get_controls(),
            self.m_center.get_controls(),
            self.m_right.get_controls(),
        ]
    }

    /// Loads `left`, `center`, and `right` control lists from a 3-element array.
    pub fn load_models(&mut self, array: &[Vec<i32>; 3]) {
        let changed = self.m_left.as_slice() != array[0].as_slice()
            || self.m_center.as_slice() != array[1].as_slice()
            || self.m_right.as_slice() != array[2].as_slice();

        self.m_left.set_controls(array[0].clone());
        self.m_center.set_controls(array[1].clone());
        self.m_right.set_controls(array[2].clone());

        if changed {
            self.content_changed();
        }
    }

    /// Returns a reference to the left [`ControlListModel`].
    pub fn left(&self) -> &ControlListModel {
        &self.m_left
    }

    /// Returns a reference to the center [`ControlListModel`].
    pub fn center(&self) -> &ControlListModel {
        &self.m_center
    }

    /// Returns a reference to the right [`ControlListModel`].
    pub fn right(&self) -> &ControlListModel {
        &self.m_right
    }

    /// Returns a reference to the requested controlbar region.
    pub fn slot(&self, slot: ControlbarSlot) -> &ControlListModel {
        match slot {
            ControlbarSlot::Left => &self.m_left,
            ControlbarSlot::Center => &self.m_center,
            ControlbarSlot::Right => &self.m_right,
        }
    }

    /// Mutates one of the three controlbar regions and automatically updates `dirty`,
    /// `empty`, and emitted signals if its controls changed.
    pub fn mutate_slot<F, R>(&mut self, slot: ControlbarSlot, f: F) -> R
    where
        F: FnOnce(&mut ControlListModel) -> R,
    {
        let target = match slot {
            ControlbarSlot::Left => &mut self.m_left,
            ControlbarSlot::Center => &mut self.m_center,
            ControlbarSlot::Right => &mut self.m_right,
        };
        let before = target.get_controls();
        let result = f(target);
        let changed = target.as_slice() != before.as_slice();
        if changed {
            self.content_changed();
        }
        result
    }

    /// Returns the accumulated signals emitted by this model without draining them.
    pub fn signals(&self) -> &[PlayerControlbarSignal] {
        &self.signals
    }

    /// Drains and returns all accumulated signals emitted by this model.
    pub fn take_signals(&mut self) -> Vec<PlayerControlbarSignal> {
        std::mem::take(&mut self.signals)
    }

    /// Recomputes `dirty` and `empty` state after any control list modification.
    fn content_changed(&mut self) {
        self.set_dirty(true);

        let empty = self.m_left.row_count() == 0
            && self.m_center.row_count() == 0
            && self.m_right.row_count() == 0;

        if empty != self.m_empty {
            self.m_empty = empty;
            self.signals.push(PlayerControlbarSignal::EmptyChanged(empty));
        }

        self.signals.push(PlayerControlbarSignal::ControlListChanged);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_identifiers_and_dictionary_match_upstream() {
        let entries = PlayerControlbarModel::available_player_identifiers();
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].identifier, PlayerIdentifier::Videoplayer);
        assert_eq!(entries[0].name, "Video player");
        assert_eq!(entries[1].identifier, PlayerIdentifier::Audioplayer);
        assert_eq!(entries[1].name, "Audio player");
        assert_eq!(entries[2].identifier, PlayerIdentifier::Miniplayer);
        assert_eq!(entries[2].name, "Mini player");

        assert_eq!(PlayerIdentifier::try_from(0), Ok(PlayerIdentifier::Videoplayer));
        assert_eq!(PlayerIdentifier::try_from(2), Ok(PlayerIdentifier::Miniplayer));
        assert!(PlayerIdentifier::try_from(99).is_err());

        let meta = entries[0].to_vlc_meta();
        assert_eq!(meta.get("identifier"), Some("0"));
        assert_eq!(meta.get("name"), Some("Video player"));
    }

    #[test]
    fn serialize_load_and_dirty_empty_transitions() {
        let mut model = PlayerControlbarModel::new();
        assert!(!model.dirty());
        assert!(model.empty());

        let layout = [vec![0, 1], vec![0x20], vec![7, 8, 9]];
        model.load_models(&layout);

        assert!(model.dirty());
        assert!(!model.empty());
        assert_eq!(model.serialize_models(), layout);
        assert_eq!(
            model.take_signals(),
            vec![
                PlayerControlbarSignal::DirtyChanged(true),
                PlayerControlbarSignal::EmptyChanged(false),
                PlayerControlbarSignal::ControlListChanged,
            ]
        );

        model.set_dirty(false);
        assert!(!model.dirty());
        assert_eq!(
            model.take_signals(),
            vec![PlayerControlbarSignal::DirtyChanged(false)]
        );

        // Clearing all three regions transitions empty back to true.
        model.load_models(&[Vec::new(), Vec::new(), Vec::new()]);
        assert!(model.dirty());
        assert!(model.empty());
    }

    #[test]
    fn slot_mutation_and_deep_equality() {
        let mut a = PlayerControlbarModel::new();
        let mut b = PlayerControlbarModel::new();

        a.mutate_slot(ControlbarSlot::Left, |left| {
            left.insert(0, 10).unwrap();
            left.insert(1, 20).unwrap();
            left.move_control(0, 1).unwrap();
        });
        assert_eq!(a.left().as_slice(), &[20, 10]);
        assert!(a.dirty());
        assert!(!a.empty());

        // Deep equality compares left/center/right contents regardless of dirty flags.
        b.load_models(&[vec![20, 10], vec![], vec![]]);
        b.set_dirty(false);
        assert_eq!(a, b);

        // Out-of-bounds mutation returns error and leaves model unchanged.
        let before_signals = b.signals().len();
        assert!(b.mutate_slot(ControlbarSlot::Right, |r| r.remove(0)).is_err());
        assert_eq!(b.signals().len(), before_signals);
    }
}
