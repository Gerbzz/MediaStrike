//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/utils/var_list.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/utils/var_list.hpp` (paired semantics from `var_list.cpp` / `var_percent.hpp`)
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! Provides `VarList`, a skinnable observable list variable holding `Elem` entries
//! (`UStringPtr` label, `selected`, and `playing` flags) together with a shared
//! `VarPercent` scroll/position variable initialized to `1.0`.

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;
use std::ops::Deref;
use std::sync::{Arc, Mutex, MutexGuard};

/// Variable type identifier for [`VarList`] (`VarList::m_type = "list"`).
pub const VAR_LIST_TYPE: &str = "list";

/// Variable type identifier for [`VarPercent`] (`VarPercent::m_type = "percent"`).
pub const VAR_PERCENT_TYPE: &str = "percent";

/// Base trait for skins2 variable objects (`Variable`).
pub trait Variable {
    /// Return the variable type identifier (e.g. `"list"`, `"percent"`).
    fn get_type(&self) -> &str;
}

/// Unicode string wrapper mirroring `UString` from `modules/gui/skins2/utils/ustring.hpp`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct UString(String);

impl UString {
    /// Create a new `UString` from UTF-8 text.
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// Borrow the underlying UTF-8 string slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Return the length in Unicode scalar values (matching `UString::length()`).
    pub fn len(&self) -> usize {
        self.0.chars().count()
    }

    /// Return `true` when the string contains no characters.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Deref for UString {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl AsRef<str> for UString {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for UString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<&str> for UString {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}

impl From<String> for UString {
    fn from(value: String) -> Self {
        Self(value)
    }
}

/// Reference-counted pointer to a [`UString`] (`typedef CountedPtr<UString> UStringPtr`).
pub type UStringPtr = Arc<UString>;

/// Convenience constructor for [`UStringPtr`].
pub fn ustring_ptr(text: impl Into<String>) -> UStringPtr {
    Arc::new(UString::new(text))
}

/// Percentage variable (`VarPercent` from `modules/gui/skins2/utils/var_percent.hpp`),
/// clamped to `[0.0, 1.0]`.
#[derive(Debug, Clone, PartialEq)]
pub struct VarPercent {
    value: f32,
    step: f32,
}

impl VarPercent {
    /// Default scroll step (`0.05f` in upstream `VarPercent`).
    pub const DEFAULT_STEP: f32 = 0.05;

    /// Construct a `VarPercent` initialized to `0.0` with step `0.05`.
    pub fn new() -> Self {
        Self {
            value: 0.0,
            step: Self::DEFAULT_STEP,
        }
    }

    /// Get the variable type (`"percent"`).
    pub fn get_type(&self) -> &str {
        VAR_PERCENT_TYPE
    }

    /// Set the internal value, clamping to `[0.0, 1.0]`.
    pub fn set(&mut self, percentage: f32) {
        let clamped = if percentage.is_nan() {
            0.0
        } else {
            percentage.clamp(0.0, 1.0)
        };
        if self.value != clamped {
            self.value = clamped;
        }
    }

    /// Get the current percentage value in `[0.0, 1.0]`.
    pub fn get(&self) -> f32 {
        self.value
    }

    /// Get the preferred scroll step.
    pub fn get_step(&self) -> f32 {
        self.step
    }

    /// Set the preferred scroll step.
    pub fn set_step(&mut self, val: f32) {
        self.step = val;
    }

    /// Increment or decrement the percentage by `num * step`.
    pub fn increment(&mut self, num: i32) {
        self.set(self.value + (num as f32) * self.step);
    }
}

impl Default for VarPercent {
    fn default() -> Self {
        Self::new()
    }
}

impl Variable for VarPercent {
    fn get_type(&self) -> &str {
        self.get_type()
    }
}

/// Shared handle to the position [`VarPercent`] variable (`m_cPosition`).
pub type PositionVarPtr = Arc<Mutex<VarPercent>>;

/// Element stored in a [`VarList`] (`VarList::Elem_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Elem {
    /// Display string associated with the list item (`m_cString`).
    pub c_string: UStringPtr,
    /// Whether the item is currently selected (`m_selected`).
    pub selected: bool,
    /// Whether the item is currently playing (`m_playing`).
    pub playing: bool,
}

impl Elem {
    /// Create a new unselected, non-playing list element (`selected = false`, `playing = false`).
    pub fn new(c_string: UStringPtr) -> Self {
        Self {
            c_string,
            selected: false,
            playing: false,
        }
    }

    /// Create a new list element with explicit `selected` and `playing` flags.
    pub fn with_flags(c_string: UStringPtr, selected: bool, playing: bool) -> Self {
        Self {
            c_string,
            selected,
            playing,
        }
    }
}

/// Observer interface for [`VarList`] updates (`Observer<VarList>`).
pub trait VarListObserver {
    /// Called when the observed [`VarList`] notifies its observers.
    fn on_update(&mut self, subject: &VarList);
}

/// Shared observer handle stored by [`VarList`].
pub type VarListObserverHandle = Arc<Mutex<dyn VarListObserver + Send + Sync>>;

/// Skinnable observable list variable (`class VarList`).
pub struct VarList {
    list: Vec<Elem>,
    position: PositionVarPtr,
    observers: Mutex<Vec<VarListObserverHandle>>,
}

impl VarList {
    /// Create an empty `VarList` whose position variable starts at `1.0`.
    pub fn new() -> Self {
        let mut pos = VarPercent::new();
        pos.set(1.0);
        Self {
            list: Vec::new(),
            position: Arc::new(Mutex::new(pos)),
            observers: Mutex::new(Vec::new()),
        }
    }

    /// Get the variable type (`"list"`).
    pub fn get_type(&self) -> &str {
        VAR_LIST_TYPE
    }

    /// Append a string entry to the list and notify observers.
    pub fn add(&mut self, c_string: UStringPtr) {
        self.list.push(Elem::new(c_string));
        self.notify();
    }

    /// Remove all selected elements from the list and notify observers.
    pub fn del_selected(&mut self) {
        self.list.retain(|elem| !elem.selected);
        self.notify();
    }

    /// Remove all elements from the list.
    ///
    /// Matches upstream `VarList::clear()`, which clears `m_list` without firing `notify()`.
    pub fn clear(&mut self) {
        self.list.clear();
    }

    /// Return the number of items in the list (`size()`).
    pub fn size(&self) -> usize {
        self.list.len()
    }

    /// Return the number of items in the list.
    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// Return `true` when the list contains no items.
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Return an iterator over immutable references to the list elements.
    pub fn iter(&self) -> std::slice::Iter<'_, Elem> {
        self.list.iter()
    }

    /// Return an iterator over mutable references to the list elements.
    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, Elem> {
        self.list.iter_mut()
    }

    /// Return a reference to the `n`-th element of the list, or `None` if out of bounds.
    pub fn get(&self, index: usize) -> Option<&Elem> {
        self.list.get(index)
    }

    /// Return a mutable reference to the `n`-th element of the list, or `None` if out of bounds.
    pub fn get_mut(&mut self, index: usize) -> Option<&mut Elem> {
        self.list.get_mut(index)
    }

    /// Execute the action associated with an item (default no-op in base `VarList`).
    pub fn action(&mut self, _item: &mut Elem) {}

    /// Lock and access the position [`VarPercent`] variable (`getPositionVar()`).
    pub fn get_position_var(&self) -> MutexGuard<'_, VarPercent> {
        self.position
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Get the counted pointer handle to the position variable (`getPositionVarPtr()`).
    pub fn get_position_var_ptr(&self) -> &PositionVarPtr {
        &self.position
    }

    /// Register an observer if it is not already registered (`Subject::addObserver`).
    pub fn add_observer(&self, observer: VarListObserverHandle) {
        let mut guard = self
            .observers
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if !guard
            .iter()
            .any(|existing| Arc::ptr_eq(existing, &observer))
        {
            guard.push(observer);
        }
    }

    /// Unregister an observer if present (`Subject::delObserver`).
    pub fn del_observer(&self, observer: &VarListObserverHandle) {
        let mut guard = self
            .observers
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.retain(|existing| !Arc::ptr_eq(existing, observer));
    }

    /// Return the number of currently registered observers.
    pub fn observer_count(&self) -> usize {
        self.observers
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .len()
    }

    /// Notify all registered observers that the list has changed (`Subject::notify`).
    pub fn notify(&self) {
        let snapshot = {
            let guard = self
                .observers
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            guard.clone()
        };
        for observer in snapshot {
            let mut obs = observer
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            obs.on_update(self);
        }
    }
}

impl Default for VarList {
    fn default() -> Self {
        Self::new()
    }
}

impl Variable for VarList {
    fn get_type(&self) -> &str {
        self.get_type()
    }
}

impl<'a> IntoIterator for &'a VarList {
    type Item = &'a Elem;
    type IntoIter = std::slice::Iter<'a, Elem>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a> IntoIterator for &'a mut VarList {
    type Item = &'a mut Elem;
    type IntoIter = std::slice::IterMut<'a, Elem>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

impl fmt::Debug for VarList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VarList")
            .field("type", &VAR_LIST_TYPE)
            .field("list", &self.list)
            .field("position", &self.get_position_var().get())
            .field("observer_count", &self.observer_count())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct CountingObserver {
        notifications: usize,
        last_size: usize,
    }

    impl VarListObserver for CountingObserver {
        fn on_update(&mut self, subject: &VarList) {
            self.notifications += 1;
            self.last_size = subject.size();
        }
    }

    #[test]
    fn test_var_list_defaults_and_type() {
        let list = VarList::new();
        assert_eq!(list.get_type(), "list");
        assert_eq!(Variable::get_type(&list), VAR_LIST_TYPE);
        assert_eq!(list.size(), 0);
        assert!(list.is_empty());

        let pos = list.get_position_var();
        assert_eq!(pos.get_type(), "percent");
        assert_eq!(pos.get(), 1.0);
        assert!(Arc::ptr_eq(list.get_position_var_ptr(), list.get_position_var_ptr()));
    }

    #[test]
    fn test_add_get_iterate_and_clear() {
        let mut list = VarList::new();
        list.add(ustring_ptr("Track 1"));
        list.add(ustring_ptr("Track 2"));

        assert_eq!(list.size(), 2);
        assert_eq!(list.get(0).unwrap().c_string.as_str(), "Track 1");
        assert!(!list.get(0).unwrap().selected);
        assert!(!list.get(0).unwrap().playing);
        assert_eq!(list.get(1).unwrap().c_string.as_str(), "Track 2");
        assert!(list.get(2).is_none());

        let collected: Vec<&str> = list.iter().map(|e| e.c_string.as_str()).collect();
        assert_eq!(collected, vec!["Track 1", "Track 2"]);

        list.clear();
        assert_eq!(list.size(), 0);
        assert!(list.is_empty());
    }

    #[test]
    fn test_del_selected_and_observer_lifecycle() {
        let mut list = VarList::new();
        let obs = Arc::new(Mutex::new(CountingObserver::default()));
        let handle: VarListObserverHandle = obs.clone();

        list.add_observer(handle.clone());
        list.add_observer(handle.clone());
        assert_eq!(list.observer_count(), 1);

        list.add(ustring_ptr("A"));
        list.add(ustring_ptr("B"));
        list.add(ustring_ptr("C"));

        assert_eq!(obs.lock().unwrap().notifications, 3);
        assert_eq!(obs.lock().unwrap().last_size, 3);

        list.get_mut(0).unwrap().selected = true;
        list.get_mut(2).unwrap().selected = true;
        list.del_selected();

        assert_eq!(list.size(), 1);
        assert_eq!(list.get(0).unwrap().c_string.as_str(), "B");
        assert_eq!(obs.lock().unwrap().notifications, 4);
        assert_eq!(obs.lock().unwrap().last_size, 1);

        list.del_observer(&handle);
        assert_eq!(list.observer_count(), 0);
        list.add(ustring_ptr("D"));
        assert_eq!(obs.lock().unwrap().notifications, 4);
    }

    #[test]
    fn test_position_var_clamping_and_increment() {
        let list = VarList::new();
        let mut pos = list.get_position_var();

        pos.set(-0.5);
        assert_eq!(pos.get(), 0.0);

        pos.set(1.75);
        assert_eq!(pos.get(), 1.0);

        pos.set(f32::NAN);
        assert_eq!(pos.get(), 0.0);

        pos.increment(2);
        assert!((pos.get() - 0.10).abs() < 1e-6);

        pos.increment(-3);
        assert_eq!(pos.get(), 0.0);
    }
}
