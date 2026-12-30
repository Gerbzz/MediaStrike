//! Pure-Rust port of `videolan/vlc`: `modules/gui/qt/player/player_controlbar_model.cpp`.
//!
//! Preserves upstream GPL-2.0-or-later / LGPL-2.1-or-later provenance from the
//! VideoLAN Qt interface (`PlayerControlbarModel` and its three-zone `ControlListModel`
//! composition for left, center, and right player control bar regions).

#![allow(unused_imports)]

use std::collections::HashMap;
use std::fmt;
use std::ops::{Deref, DerefMut};
use std::sync::Arc;

use crate::prelude::*;

/// Identifies a distinct player layout whose control bar configuration is stored
/// and edited independently (`PlayerControlbarModel::PlayerIdentifier`).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PlayerIdentifier {
    Videoplayer = 0,
    Audioplayer = 1,
    Miniplayer = 2,
}

impl PlayerIdentifier {
    /// All known player identifiers in enum declaration order (matching `QMetaEnum`).
    pub const ALL: [Self; 3] = [Self::Videoplayer, Self::Audioplayer, Self::Miniplayer];

    /// Numeric identifier value (`static_cast<int>(identifier)`).
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Converts an integer identifier into a `PlayerIdentifier` if valid.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Videoplayer),
            1 => Some(Self::Audioplayer),
            2 => Some(Self::Miniplayer),
            _ => None,
        }
    }

    /// Enumerator key name (`QMetaEnum::key`).
    pub const fn key(self) -> &'static str {
        match self {
            Self::Videoplayer => "Videoplayer",
            Self::Audioplayer => "Audioplayer",
            Self::Miniplayer => "Miniplayer",
        }
    }

    /// Human-readable name from `PLAYER_IDENTIFIER_DICTIONARY`, falling back to `key()`.
    pub fn display_name(self) -> &'static str {
        PLAYER_IDENTIFIER_DICTIONARY
            .iter()
            .find(|(id, _)| *id == self)
            .map(|(_, name)| *name)
            .unwrap_or_else(|| self.key())
    }
}

impl From<PlayerIdentifier> for i32 {
    fn from(id: PlayerIdentifier) -> Self {
        id as i32
    }
}

impl TryFrom<i32> for PlayerIdentifier {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        Self::from_i32(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("unknown PlayerIdentifier value: {value}"))
        })
    }
}

/// Static translation dictionary mapping each `PlayerIdentifier` to its display label
/// (`PlayerControlbarModel::playerIdentifierDictionary`).
pub const PLAYER_IDENTIFIER_DICTIONARY: [(PlayerIdentifier, &str); 3] = [
    (PlayerIdentifier::Videoplayer, "Video player"),
    (PlayerIdentifier::Audioplayer, "Audio player"),
    (PlayerIdentifier::Miniplayer, "Mini player"),
];

/// Entry returned by [`PlayerControlbarModel::available_player_identifiers`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerIdentifierInfo {
    pub identifier: PlayerIdentifier,
    pub id: i32,
    pub name: String,
}

impl PlayerIdentifierInfo {
    /// Converts this entry into a key-value map matching the QML `QVariantMap`
    /// (`"identifier"` and `"name"`).
    pub fn to_variant_map(&self) -> HashMap<String, VlcValue> {
        let mut map = HashMap::with_capacity(2);
        map.insert("identifier".to_owned(), VlcValue::Int(i64::from(self.id)));
        map.insert("name".to_owned(), VlcValue::String(self.name.clone()));
        map
    }
}

/// Signals emitted by [`PlayerControlbarModel`] on state or content changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlbarSignal {
    DirtyChanged(bool),
    EmptyChanged(bool),
    ControlListChanged,
}

/// List model storing ordered control IDs for a single control bar region
/// (`left`, `center`, or `right`).
#[derive(Debug, Clone, Default)]
pub struct ControlListModel {
    controls: Vec<i32>,
    revision: u64,
}

impl ControlListModel {
    /// Creates an empty control list model.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a control list model pre-populated with control IDs.
    pub fn from_controls(controls: impl Into<Vec<i32>>) -> Self {
        Self {
            controls: controls.into(),
            revision: 0,
        }
    }

    /// Number of controls (`rowCount`).
    pub fn row_count(&self) -> usize {
        self.controls.len()
    }

    /// Returns a cloned vector of control IDs (`getControls`).
    pub fn get_controls(&self) -> Vec<i32> {
        self.controls.clone()
    }

    /// Borrows the underlying slice of control IDs.
    pub fn as_slice(&self) -> &[i32] {
        &self.controls
    }

    /// Replaces the control list (`setControls`), advancing the change revision.
    pub fn set_controls(&mut self, list: &[i32]) {
        self.controls.clear();
        self.controls.extend_from_slice(list);
        self.revision = self.revision.wrapping_add(1);
    }

    /// Reads the control ID at `index`.
    pub fn data(&self, index: usize) -> Option<i32> {
        self.controls.get(index).copied()
    }

    /// Updates the control ID at `index` (`setData`). Returns `true` if modified.
    pub fn set_data(&mut self, index: usize, control_id: i32) -> bool {
        let Some(slot) = self.controls.get_mut(index) else {
            return false;
        };
        if *slot == control_id {
            return false;
        }
        *slot = control_id;
        self.revision = self.revision.wrapping_add(1);
        true
    }

    /// Inserts `control_id` at `index` (`insert`). Returns `false` if `index > len`.
    pub fn insert(&mut self, index: usize, control_id: i32) -> bool {
        if index > self.controls.len() {
            return false;
        }
        self.controls.insert(index, control_id);
        self.revision = self.revision.wrapping_add(1);
        true
    }

    /// Moves a control from `src` to `dest` (`move`). Returns `false` on invalid
    /// or no-op indices.
    pub fn move_control(&mut self, src: usize, dest: usize) -> bool {
        let len = self.controls.len();
        if src >= len || dest >= len || src == dest {
            return false;
        }
        let item = self.controls.remove(src);
        self.controls.insert(dest, item);
        self.revision = self.revision.wrapping_add(1);
        true
    }

    /// Removes and returns the control ID at `index` (`remove`).
    pub fn remove(&mut self, index: usize) -> Option<i32> {
        if index >= self.controls.len() {
            return None;
        }
        let removed = self.controls.remove(index);
        self.revision = self.revision.wrapping_add(1);
        Some(removed)
    }

    /// Clears all controls (`clear`).
    pub fn clear(&mut self) {
        if !self.controls.is_empty() {
            self.controls.clear();
            self.revision = self.revision.wrapping_add(1);
        }
    }

    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }
}

impl PartialEq for ControlListModel {
    fn eq(&self, other: &Self) -> bool {
        self.controls == other.controls
    }
}

impl Eq for ControlListModel {}

type SignalHandler = Arc<dyn Fn(ControlbarSignal) + Send + Sync>;

/// Model representing the three-zone (`left`, `center`, `right`) layout of a
/// VLC player control bar (`PlayerControlbarModel`).
pub struct PlayerControlbarModel {
    dirty: bool,
    empty: bool,
    left: ControlListModel,
    center: ControlListModel,
    right: ControlListModel,
    signal_history: Vec<ControlbarSignal>,
    signal_handler: Option<SignalHandler>,
}

impl Default for PlayerControlbarModel {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for PlayerControlbarModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PlayerControlbarModel")
            .field("dirty", &self.dirty)
            .field("empty", &self.empty)
            .field("left", &self.left)
            .field("center", &self.center)
            .field("right", &self.right)
            .finish()
    }
}

impl PartialEq for PlayerControlbarModel {
    /// Deep comparison of `left`, `center`, and `right` control lists
    /// (`PlayerControlbarModel::operator==`).
    fn eq(&self, other: &Self) -> bool {
        self.left == other.left && self.center == other.center && self.right == other.right
    }
}

impl Eq for PlayerControlbarModel {}

impl Drop for PlayerControlbarModel {
    /// Mirrors `PlayerControlbarModel::~PlayerControlbarModel()` by clearing the dirty flag.
    fn drop(&mut self) {
        self.set_dirty(false);
    }
}

impl PlayerControlbarModel {
    /// Creates a new empty `PlayerControlbarModel` with `dirty = false` and `empty = true`.
    pub fn new() -> Self {
        Self {
            dirty: false,
            empty: true,
            left: ControlListModel::new(),
            center: ControlListModel::new(),
            right: ControlListModel::new(),
            signal_history: Vec::new(),
            signal_handler: None,
        }
    }

    /// Returns metadata for all registered `PlayerIdentifier` variants
    /// (`PlayerControlbarModel::availablePlayerIdentifiers`).
    pub fn available_player_identifiers() -> Vec<PlayerIdentifierInfo> {
        PlayerIdentifier::ALL
            .iter()
            .map(|&identifier| PlayerIdentifierInfo {
                identifier,
                id: identifier.as_i32(),
                name: identifier.display_name().to_owned(),
            })
            .collect()
    }

    /// Returns the static player identifier dictionary entries.
    pub const fn player_identifier_dictionary() -> &'static [(PlayerIdentifier, &'static str)] {
        &PLAYER_IDENTIFIER_DICTIONARY
    }

    /// Attaches an observer invoked whenever a signal is emitted.
    pub fn set_signal_handler(&mut self, handler: Option<SignalHandler>) {
        self.signal_handler = handler;
    }

    /// Drains and returns all signals recorded since the last drain.
    pub fn drain_signals(&mut self) -> Vec<ControlbarSignal> {
        std::mem::take(&mut self.signal_history)
    }

    /// Returns `true` if the model has unsaved modifications (`dirty()`).
    pub fn dirty(&self) -> bool {
        self.dirty
    }

    /// Returns `true` if all three control regions are empty (`empty()`).
    pub fn empty(&self) -> bool {
        self.empty
    }

    /// Sets the `dirty` flag and emits [`ControlbarSignal::DirtyChanged`] if changed.
    pub fn set_dirty(&mut self, dirty: bool) {
        if self.dirty == dirty {
            return;
        }
        self.dirty = dirty;
        emit_signal(
            &mut self.signal_history,
            &self.signal_handler,
            ControlbarSignal::DirtyChanged(self.dirty),
        );
    }

    /// Serializes the `[left, center, right]` control ID vectors (`serializeModels`).
    pub fn serialize_models(&self) -> [Vec<i32>; 3] {
        [
            self.left.get_controls(),
            self.center.get_controls(),
            self.right.get_controls(),
        ]
    }

    /// Loads `[left, center, right]` control ID vectors (`loadModels`), propagating
    /// `contentChanged` notifications for each region.
    pub fn load_models(&mut self, array: [Vec<i32>; 3]) {
        let [left, center, right] = array;
        self.left.set_controls(&left);
        self.content_changed();
        self.center.set_controls(&center);
        self.content_changed();
        self.right.set_controls(&right);
        self.content_changed();
    }

    /// Returns a shared reference to the left region model (`left()`).
    pub fn left(&self) -> &ControlListModel {
        &self.left
    }

    /// Returns a shared reference to the center region model (`center()`).
    pub fn center(&self) -> &ControlListModel {
        &self.center
    }

    /// Returns a shared reference to the right region model (`right()`).
    pub fn right(&self) -> &ControlListModel {
        &self.right
    }

    /// Returns a mutable guard for the left region model; any mutation automatically
    /// triggers `contentChanged` when the guard is dropped.
    pub fn left_mut(&mut self) -> ControlListGuard<'_> {
        let other_non_empty = self.center.row_count() > 0 || self.right.row_count() > 0;
        ControlListGuard::new(
            &mut self.left,
            &mut self.dirty,
            &mut self.empty,
            other_non_empty,
            &mut self.signal_history,
            &self.signal_handler,
        )
    }

    /// Returns a mutable guard for the center region model; any mutation automatically
    /// triggers `contentChanged` when the guard is dropped.
    pub fn center_mut(&mut self) -> ControlListGuard<'_> {
        let other_non_empty = self.left.row_count() > 0 || self.right.row_count() > 0;
        ControlListGuard::new(
            &mut self.center,
            &mut self.dirty,
            &mut self.empty,
            other_non_empty,
            &mut self.signal_history,
            &self.signal_handler,
        )
    }

    /// Returns a mutable guard for the right region model; any mutation automatically
    /// triggers `contentChanged` when the guard is dropped.
    pub fn right_mut(&mut self) -> ControlListGuard<'_> {
        let other_non_empty = self.left.row_count() > 0 || self.center.row_count() > 0;
        ControlListGuard::new(
            &mut self.right,
            &mut self.dirty,
            &mut self.empty,
            other_non_empty,
            &mut self.signal_history,
            &self.signal_handler,
        )
    }

    fn content_changed(&mut self) {
        let is_empty = self.left.row_count() == 0
            && self.center.row_count() == 0
            && self.right.row_count() == 0;
        apply_content_changed(
            &mut self.dirty,
            &mut self.empty,
            is_empty,
            &mut self.signal_history,
            &self.signal_handler,
        );
    }
}

/// RAII guard for mutating a [`ControlListModel`] owned by [`PlayerControlbarModel`].
/// If the list revision changes, `contentChanged` is propagated on drop.
pub struct ControlListGuard<'a> {
    model: &'a mut ControlListModel,
    initial_revision: u64,
    dirty: &'a mut bool,
    empty: &'a mut bool,
    other_non_empty: bool,
    signal_history: &'a mut Vec<ControlbarSignal>,
    signal_handler: &'a Option<SignalHandler>,
}

impl<'a> ControlListGuard<'a> {
    fn new(
        model: &'a mut ControlListModel,
        dirty: &'a mut bool,
        empty: &'a mut bool,
        other_non_empty: bool,
        signal_history: &'a mut Vec<ControlbarSignal>,
        signal_handler: &'a Option<SignalHandler>,
    ) -> Self {
        let initial_revision = model.revision();
        Self {
            model,
            initial_revision,
            dirty,
            empty,
            other_non_empty,
            signal_history,
            signal_handler,
        }
    }
}

impl Deref for ControlListGuard<'_> {
    type Target = ControlListModel;

    fn deref(&self) -> &Self::Target {
        self.model
    }
}

impl DerefMut for ControlListGuard<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.model
    }
}

impl Drop for ControlListGuard<'_> {
    fn drop(&mut self) {
        if self.model.revision() != self.initial_revision {
            let is_empty = !self.other_non_empty && self.model.row_count() == 0;
            apply_content_changed(
                self.dirty,
                self.empty,
                is_empty,
                self.signal_history,
                self.signal_handler,
            );
        }
    }
}

fn emit_signal(
    history: &mut Vec<ControlbarSignal>,
    handler: &Option<SignalHandler>,
    signal: ControlbarSignal,
) {
    history.push(signal);
    if let Some(cb) = handler {
        cb(signal);
    }
}

fn apply_content_changed(
    dirty: &mut bool,
    empty: &mut bool,
    new_empty: bool,
    history: &mut Vec<ControlbarSignal>,
    handler: &Option<SignalHandler>,
) {
    if !*dirty {
        *dirty = true;
        emit_signal(history, handler, ControlbarSignal::DirtyChanged(true));
    }

    if new_empty != *empty {
        *empty = new_empty;
        emit_signal(history, handler, ControlbarSignal::EmptyChanged(new_empty));
    }

    emit_signal(history, handler, ControlbarSignal::ControlListChanged);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn available_player_identifiers_matches_dictionary() {
        let list = PlayerControlbarModel::available_player_identifiers();
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].identifier, PlayerIdentifier::Videoplayer);
        assert_eq!(list[0].id, 0);
        assert_eq!(list[0].name, "Video player");
        assert_eq!(list[1].identifier, PlayerIdentifier::Audioplayer);
        assert_eq!(list[1].id, 1);
        assert_eq!(list[1].name, "Audio player");
        assert_eq!(list[2].identifier, PlayerIdentifier::Miniplayer);
        assert_eq!(list[2].id, 2);
        assert_eq!(list[2].name, "Mini player");

        let map = list[0].to_variant_map();
        assert_eq!(map.get("identifier"), Some(&VlcValue::Int(0)));
        assert_eq!(
            map.get("name"),
            Some(&VlcValue::String("Video player".to_owned()))
        );
        assert_eq!(
            PlayerIdentifier::try_from(2),
            Ok(PlayerIdentifier::Miniplayer)
        );
        assert!(PlayerIdentifier::try_from(99).is_err());
    }

    #[test]
    fn initial_state_dirty_toggle_and_drop_clears_dirty() {
        let recorded: Arc<Mutex<Vec<ControlbarSignal>>> = Arc::new(Mutex::new(Vec::new()));
        let recorded_clone = Arc::clone(&recorded);

        {
            let mut model = PlayerControlbarModel::new();
            assert!(!model.dirty());
            assert!(model.empty());

            model.set_signal_handler(Some(Arc::new(move |sig| {
                if let Ok(mut guard) = recorded_clone.lock() {
                    guard.push(sig);
                }
            })));

            model.set_dirty(true);
            model.set_dirty(true); // idempotent: should not re-emit
            assert!(model.dirty());
        }

        let signals = recorded.lock().expect("mutex should not be poisoned");
        assert_eq!(
            *signals,
            vec![
                ControlbarSignal::DirtyChanged(true),
                ControlbarSignal::DirtyChanged(false),
            ]
        );
    }

    #[test]
    fn load_and_serialize_models_updates_empty_and_dirty() {
        let mut model = PlayerControlbarModel::new();
        model.load_models([vec![0, 1], vec![2], vec![3, 4]]);

        assert!(model.dirty());
        assert!(!model.empty());
        assert_eq!(model.serialize_models(), [vec![0, 1], vec![2], vec![3, 4]]);

        let signals = model.drain_signals();
        assert_eq!(
            signals,
            vec![
                ControlbarSignal::DirtyChanged(true),
                ControlbarSignal::EmptyChanged(false),
                ControlbarSignal::ControlListChanged,
                ControlbarSignal::ControlListChanged,
                ControlbarSignal::ControlListChanged,
            ]
        );
    }

    #[test]
    fn control_list_mutations_track_empty_transitions() {
        let mut model = PlayerControlbarModel::new();
        assert!(model.left_mut().insert(0, 10));
        assert!(model.left_mut().insert(1, 20));
        assert!(model.left_mut().move_control(0, 1));
        assert_eq!(model.left().get_controls(), vec![20, 10]);
        assert!(!model.empty());
        assert!(model.dirty());

        let _ = model.drain_signals();
        model.left_mut().clear();
        assert!(model.empty());

        let signals = model.drain_signals();
        assert_eq!(
            signals,
            vec![
                ControlbarSignal::EmptyChanged(true),
                ControlbarSignal::ControlListChanged,
            ]
        );
    }

    #[test]
    fn equality_compares_controls_only() {
        let mut a = PlayerControlbarModel::new();
        let mut b = PlayerControlbarModel::new();

        a.load_models([vec![1, 2], vec![3], vec![4]]);
        b.load_models([vec![1, 2], vec![3], vec![4]]);
        b.set_dirty(false);

        assert!(a.dirty());
        assert!(!b.dirty());
        assert_eq!(a, b);

        assert!(b.center_mut().set_data(0, 99));
        assert_ne!(a, b);
    }
}
