//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/utils/var_list.cpp`
//! (with companion interface contracts from `var_list.hpp`, `var_percent.hpp`,
//! `var_percent.cpp`, `variable.hpp`, and `observer.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/utils/var_list.cpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (dual-compatible in MediaStrike with LGPL-2.1-or-later / GPL-2.0-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

use std::ops::{Index, IndexMut};
use std::sync::{Arc, Mutex};

/// Upstream `VarList::m_type` constant (`"list"`).
pub const VAR_LIST_TYPE: &str = "list";

/// Upstream `VarPercent::m_type` constant (`"percent"`).
pub const VAR_PERCENT_TYPE: &str = "percent";

/// Default step increment for [`VarPercent`] (`0.05f` in `var_percent.hpp`).
pub const VAR_PERCENT_DEFAULT_STEP: f32 = 0.05;

/// Shared Unicode string handle mirroring `UStringPtr` (`CountedPtr<UString>`).
pub type UStringPtr = Arc<String>;

/// Base variable contract mirroring `Variable` (`modules/gui/skins2/utils/variable.hpp`).
pub trait Variable {
    /// Returns the static type identifier of this variable (e.g. `"list"`, `"percent"`).
    fn get_type(&self) -> &'static str;
}

/// Observer callback contract mirroring `Observer<VarList>` (`observer.hpp`).
pub trait VarListObserver: Send + Sync {
    /// Invoked whenever the observed [`VarList`] notifies its observers.
    fn on_update(&self, subject: &VarList);
}

/// Observer callback contract mirroring `Observer<VarPercent>` (`observer.hpp`).
pub trait VarPercentObserver: Send + Sync {
    /// Invoked whenever the observed [`VarPercent`] notifies its observers.
    fn on_update(&self, subject: &VarPercent);
}

#[derive(Default)]
struct VarPercentState {
    value: f32,
    step: f32,
    observers: Vec<Arc<dyn VarPercentObserver>>,
}

/// Percentage variable (`0.0..=1.0`) mirroring `VarPercent` (`var_percent.hpp` / `var_percent.cpp`).
pub struct VarPercent {
    state: Mutex<VarPercentState>,
}

impl std::fmt::Debug for VarPercent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (value, step, observer_count) = match self.state.lock() {
            Ok(guard) => (guard.value, guard.step, guard.observers.len()),
            Err(poisoned) => {
                let guard = poisoned.into_inner();
                (guard.value, guard.step, guard.observers.len())
            }
        };
        f.debug_struct("VarPercent")
            .field("value", &value)
            .field("step", &step)
            .field("observer_count", &observer_count)
            .finish()
    }
}

impl Default for VarPercent {
    fn default() -> Self {
        Self::new()
    }
}

impl VarPercent {
    /// Creates a new [`VarPercent`] initialized to `0.0` with step `0.05`.
    pub fn new() -> Self {
        Self {
            state: Mutex::new(VarPercentState {
                value: 0.0,
                step: VAR_PERCENT_DEFAULT_STEP,
                observers: Vec::new(),
            }),
        }
    }

    /// Returns the variable type (`"percent"`).
    pub fn get_type(&self) -> &'static str {
        VAR_PERCENT_TYPE
    }

    /// Clamps `percentage` to `[0.0, 1.0]` and notifies observers if the stored value changed.
    pub fn set(&self, mut percentage: f32) {
        if percentage < 0.0 {
            percentage = 0.0;
        }
        if percentage > 1.0 {
            percentage = 1.0;
        }

        let observers_to_notify = {
            let mut guard = match self.state.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            if guard.value == percentage {
                return;
            }
            guard.value = percentage;
            guard.observers.clone()
        };

        for observer in observers_to_notify {
            observer.on_update(self);
        }
    }

    /// Returns the current percentage value in `[0.0, 1.0]`.
    pub fn get(&self) -> f32 {
        let guard = match self.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.value
    }

    /// Returns the preferred scrolling step.
    pub fn get_step(&self) -> f32 {
        let guard = match self.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.step
    }

    /// Sets the preferred scrolling step.
    pub fn set_step(&self, val: f32) {
        let mut guard = match self.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.step = val;
    }

    /// Increments or decrements the percentage by `num * step`.
    pub fn increment(&self, num: i32) {
        let (val, step) = {
            let guard = match self.state.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            (guard.value, guard.step)
        };
        self.set(val + (num as f32) * step);
    }

    /// Registers an observer. Duplicate registrations of the same `Arc` are ignored.
    pub fn add_observer(&self, observer: Arc<dyn VarPercentObserver>) {
        let mut guard = match self.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        if !guard.observers.iter().any(|existing| Arc::ptr_eq(existing, &observer)) {
            guard.observers.push(observer);
        }
    }

    /// Unregisters an observer if present.
    pub fn del_observer(&self, observer: &Arc<dyn VarPercentObserver>) {
        let mut guard = match self.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.observers.retain(|existing| !Arc::ptr_eq(existing, observer));
    }
}

impl Variable for VarPercent {
    fn get_type(&self) -> &'static str {
        VAR_PERCENT_TYPE
    }
}

/// Element stored inside [`VarList`], mirroring `VarList::Elem_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VarListElem {
    /// Display string (`m_cString`).
    pub c_string: UStringPtr,
    /// Selection state (`m_selected`).
    pub selected: bool,
    /// Active/playing indicator (`m_playing`).
    pub playing: bool,
}

/// Upstream type alias matching `VarList::Elem_t`.
pub type ElemT = VarListElem;

impl VarListElem {
    /// Creates a new element with explicit selection and playing flags.
    pub fn new(c_string: UStringPtr, selected: bool, playing: bool) -> Self {
        Self {
            c_string,
            selected,
            playing,
        }
    }

    /// Creates an unselected, non-playing element from a string value.
    pub fn from_str(text: impl Into<String>) -> Self {
        Self::new(Arc::new(text.into()), false, false)
    }
}

/// Observable list variable mirroring `VarList` (`modules/gui/skins2/utils/var_list.cpp`).
pub struct VarList {
    list: Vec<VarListElem>,
    position: Arc<VarPercent>,
    observers: Vec<Arc<dyn VarListObserver>>,
}

impl std::fmt::Debug for VarList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VarList")
            .field("list", &self.list)
            .field("position", &self.position)
            .field("observer_count", &self.observers.len())
            .finish()
    }
}

impl Default for VarList {
    fn default() -> Self {
        Self::new()
    }
}

impl VarList {
    /// Constructs a new [`VarList`] with an empty item list and a [`VarPercent`]
    /// position variable initialized to `1.0`.
    pub fn new() -> Self {
        let position = Arc::new(VarPercent::new());
        position.set(1.0);
        Self {
            list: Vec::new(),
            position,
            observers: Vec::new(),
        }
    }

    /// Returns the variable type (`"list"`).
    pub fn get_type(&self) -> &'static str {
        VAR_LIST_TYPE
    }

    /// Appends a string pointer as an unselected, non-playing item and notifies observers.
    pub fn add(&mut self, rc_string: UStringPtr) {
        self.list.push(VarListElem::new(rc_string, false, false));
        self.notify();
    }

    /// Convenience helper to append an owned/borrowed string and notify observers.
    pub fn add_str(&mut self, text: impl Into<String>) {
        self.add(Arc::new(text.into()));
    }

    /// Removes all items whose `selected` flag is `true`, preserving order of remaining
    /// items, and notifies observers.
    pub fn del_selected(&mut self) {
        self.list.retain(|elem| !elem.selected);
        self.notify();
    }

    /// Removes all items from the list.
    ///
    /// Matches upstream `VarList::clear()` by clearing storage without calling `notify()`.
    pub fn clear(&mut self) {
        self.list.clear();
    }

    /// Returns the number of items in the list.
    pub fn size(&self) -> usize {
        self.list.len()
    }

    /// Returns `true` if the list contains no items.
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Returns an iterator over the elements in order.
    pub fn iter(&self) -> std::slice::Iter<'_, VarListElem> {
        self.list.iter()
    }

    /// Returns a mutable iterator over the elements in order.
    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, VarListElem> {
        self.list.iter_mut()
    }

    /// Returns a shared reference to the element at `index`, if in bounds.
    pub fn get(&self, index: usize) -> Option<&VarListElem> {
        self.list.get(index)
    }

    /// Returns a mutable reference to the element at `index`, if in bounds.
    pub fn get_mut(&mut self, index: usize) -> Option<&mut VarListElem> {
        self.list.get_mut(index)
    }

    /// Signed-index lookup faithfully mirroring `VarList::operator[]( int n )`:
    /// - When `n <= 0`, returns the first element (`begin()`), or `None` if empty.
    /// - When `n >= size()`, returns `None` (`end()`).
    pub fn at_signed(&self, n: i32) -> Option<&VarListElem> {
        if n <= 0 {
            self.list.first()
        } else {
            self.list.get(n as usize)
        }
    }

    /// Mutable signed-index lookup faithfully mirroring `VarList::operator[]( int n )`.
    pub fn at_signed_mut(&mut self, n: i32) -> Option<&mut VarListElem> {
        if n <= 0 {
            self.list.first_mut()
        } else {
            self.list.get_mut(n as usize)
        }
    }

    /// Default no-op action hook mirroring `VarList::action( Elem_t *pItem )`.
    pub fn action(&mut self, _item: &mut VarListElem) {}

    /// Returns a reference to the underlying [`VarPercent`] position variable.
    pub fn get_position_var(&self) -> &VarPercent {
        &self.position
    }

    /// Returns a counted pointer (`Arc`) to the position variable.
    pub fn get_position_var_ptr(&self) -> &Arc<VarPercent> {
        &self.position
    }

    /// Registers an observer (`Subject<VarList>::addObserver`).
    /// Duplicate registrations of the same `Arc` are ignored.
    pub fn add_observer(&mut self, observer: Arc<dyn VarListObserver>) {
        if !self.observers.iter().any(|existing| Arc::ptr_eq(existing, &observer)) {
            self.observers.push(observer);
        }
    }

    /// Unregisters an observer (`Subject<VarList>::delObserver`).
    pub fn del_observer(&mut self, observer: &Arc<dyn VarListObserver>) {
        self.observers.retain(|existing| !Arc::ptr_eq(existing, observer));
    }

    /// Notifies all registered observers of a change (`Subject<VarList>::notify`).
    pub fn notify(&self) {
        for observer in &self.observers {
            observer.on_update(self);
        }
    }
}

impl Variable for VarList {
    fn get_type(&self) -> &'static str {
        VAR_LIST_TYPE
    }
}

impl Index<usize> for VarList {
    type Output = VarListElem;

    fn index(&self, index: usize) -> &Self::Output {
        &self.list[index]
    }
}

impl IndexMut<usize> for VarList {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        &mut self.list[index]
    }
}

impl<'a> IntoIterator for &'a VarList {
    type Item = &'a VarListElem;
    type IntoIter = std::slice::Iter<'a, VarListElem>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a> IntoIterator for &'a mut VarList {
    type Item = &'a mut VarListElem;
    type IntoIter = std::slice::IterMut<'a, VarListElem>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct CountingListObserver {
        hits: AtomicUsize,
        last_len: AtomicUsize,
    }

    impl CountingListObserver {
        fn new() -> Self {
            Self {
                hits: AtomicUsize::new(0),
                last_len: AtomicUsize::new(0),
            }
        }

        fn hits(&self) -> usize {
            self.hits.load(Ordering::SeqCst)
        }

        fn last_len(&self) -> usize {
            self.last_len.load(Ordering::SeqCst)
        }
    }

    impl VarListObserver for CountingListObserver {
        fn on_update(&self, subject: &VarList) {
            self.hits.fetch_add(1, Ordering::SeqCst);
            self.last_len.store(subject.size(), Ordering::SeqCst);
        }
    }

    #[test]
    fn test_init_type_and_default_position() {
        let list = VarList::new();
        assert_eq!(list.get_type(), "list");
        assert_eq!(Variable::get_type(&list), VAR_LIST_TYPE);
        assert!(list.is_empty());
        assert_eq!(list.size(), 0);
        assert_eq!(list.get_position_var().get_type(), VAR_PERCENT_TYPE);
        assert!((list.get_position_var().get() - 1.0).abs() < f32::EPSILON);

        let pos = list.get_position_var_ptr();
        pos.set(-0.25);
        assert_eq!(pos.get(), 0.0);
        pos.set(2.5);
        assert_eq!(pos.get(), 1.0);
        pos.increment(-2);
        assert!((pos.get() - 0.90).abs() < 1e-6);
    }

    #[test]
    fn test_add_signed_indexing_and_observer_dedup() {
        let mut list = VarList::new();
        assert!(list.at_signed(0).is_none());
        assert!(list.at_signed(-1).is_none());

        let obs = Arc::new(CountingListObserver::new());
        let obs_trait: Arc<dyn VarListObserver> = obs.clone();
        list.add_observer(obs_trait.clone());
        list.add_observer(obs_trait.clone());

        list.add_str("track-0");
        list.add_str("track-1");
        list.add(Arc::new("track-2".to_string()));

        assert_eq!(obs.hits(), 3);
        assert_eq!(obs.last_len(), 3);
        assert_eq!(list.size(), 3);

        assert_eq!(list.at_signed(-5).map(|e| e.c_string.as_str()), Some("track-0"));
        assert_eq!(list.at_signed(0).map(|e| e.c_string.as_str()), Some("track-0"));
        assert_eq!(list.at_signed(1).map(|e| e.c_string.as_str()), Some("track-1"));
        assert_eq!(list.at_signed(2).map(|e| e.c_string.as_str()), Some("track-2"));
        assert!(list.at_signed(3).is_none());

        list.del_observer(&obs_trait);
        list.add_str("track-3");
        assert_eq!(obs.hits(), 3);
    }

    #[test]
    fn test_del_selected_removes_selected_and_notifies() {
        let mut list = VarList::new();
        list.add_str("alpha");
        list.add_str("beta");
        list.add_str("gamma");
        list.add_str("delta");

        list[1].selected = true;
        list[3].selected = true;
        list[2].playing = true;

        let obs = Arc::new(CountingListObserver::new());
        list.add_observer(obs.clone());

        list.del_selected();
        assert_eq!(obs.hits(), 1);
        assert_eq!(obs.last_len(), 2);
        assert_eq!(list[0].c_string.as_str(), "alpha");
        assert_eq!(list[1].c_string.as_str(), "gamma");
        assert!(list[1].playing);

        // Calling del_selected with no selected items still notifies per upstream behavior.
        list.del_selected();
        assert_eq!(obs.hits(), 2);
        assert_eq!(list.size(), 2);
    }

    #[test]
    fn test_clear_empties_without_notifying() {
        let mut list = VarList::new();
        list.add_str("one");
        list.add_str("two");

        let obs = Arc::new(CountingListObserver::new());
        list.add_observer(obs.clone());

        list.clear();
        assert!(list.is_empty());
        assert_eq!(list.size(), 0);
        assert_eq!(obs.hits(), 0);
    }
}
