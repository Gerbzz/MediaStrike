//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/utils/var_string.hpp`
//! (with `modules/gui/skins2/utils/var_string.cpp` `set` / `m_type` semantics).
//!
//! Upstream provenance:
//! - Copyright (C) 2010 the VideoLAN team
//! - Author: Erwan Tulou
//! - License: GPL-2.0-or-later

use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, Mutex, Weak};

use crate::prelude::*;

/// Upstream `VarString::m_type` constant (`"string"`).
pub const VAR_STRING_TYPE: &str = "string";

/// Base variable interface corresponding to upstream `Variable` (`variable.hpp`).
pub trait SkinVariable {
    /// Get the variable type identifier.
    fn get_type(&self) -> &str;
}

/// Observer interface corresponding to upstream `Observer<VarString>` (`observer.hpp`).
pub trait VarStringObserver {
    /// Called when the observed [`VarString`] changes value or notifies observers.
    fn on_update(&mut self, subject: &VarString);
}

type ObserverEntry = Weak<Mutex<dyn VarStringObserver + Send + Sync>>;

/// String variable corresponding to upstream `VarString` (`var_string.hpp`).
///
/// Stores a UTF-8 string value and notifies registered [`VarStringObserver`]
/// instances whenever [`VarString::set`] changes the value.
#[derive(Clone)]
pub struct VarString {
    value: String,
    observers: BTreeMap<usize, ObserverEntry>,
}

impl VarString {
    /// Variable type identifier (`"string"`).
    pub const TYPE: &'static str = VAR_STRING_TYPE;

    /// Construct a new `VarString` initialized to an empty string.
    pub fn new() -> Self {
        Self {
            value: String::new(),
            observers: BTreeMap::new(),
        }
    }

    /// Construct a new `VarString` with an initial string value.
    pub fn with_value(value: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            observers: BTreeMap::new(),
        }
    }

    /// Get the variable type (`"string"`), matching `VarString::getType()`.
    pub fn get_type(&self) -> &str {
        Self::TYPE
    }

    /// Get the current string value, matching `VarString::get()`.
    pub fn get(&self) -> &str {
        &self.value
    }

    /// Convert the current value into a [`VlcValue::String`].
    pub fn to_vlc_value(&self) -> VlcValue {
        VlcValue::String(self.value.clone())
    }

    /// Set the internal string value, matching `VarString::set()`.
    ///
    /// Observers are notified only if the value actually changed.
    pub fn set(&mut self, value: impl Into<String>) {
        let next = value.into();
        if self.value != next {
            self.value = next;
            self.prune_dead_observers();
            self.notify();
        }
    }

    /// Register an observer (`Subject<VarString>::addObserver`).
    ///
    /// Adding the same observer more than once is a no-op.
    pub fn add_observer(&mut self, observer: Arc<Mutex<dyn VarStringObserver + Send + Sync>>) {
        self.prune_dead_observers();
        let key = Arc::as_ptr(&observer) as *const () as usize;
        self.observers.insert(key, Arc::downgrade(&observer));
    }

    /// Unregister an observer (`Subject<VarString>::delObserver`).
    ///
    /// Removing an observer that is not registered is a no-op.
    pub fn del_observer<O>(&mut self, observer: &Arc<Mutex<O>>)
    where
        O: VarStringObserver + Send + Sync + ?Sized,
    {
        let key = Arc::as_ptr(observer) as *const () as usize;
        self.observers.remove(&key);
    }

    /// Notify all live registered observers (`Subject<VarString>::notify`).
    pub fn notify(&self) {
        let snapshot: Vec<Arc<Mutex<dyn VarStringObserver + Send + Sync>>> =
            self.observers.values().filter_map(Weak::upgrade).collect();
        for observer in snapshot {
            if let Ok(mut guard) = observer.lock() {
                guard.on_update(self);
            }
        }
    }

    /// Return the number of currently live registered observers.
    pub fn observer_count(&self) -> usize {
        self.observers
            .values()
            .filter(|entry| entry.strong_count() > 0)
            .count()
    }

    fn prune_dead_observers(&mut self) {
        self.observers.retain(|_, entry| entry.strong_count() > 0);
    }
}

impl Default for VarString {
    fn default() -> Self {
        Self::new()
    }
}

impl SkinVariable for VarString {
    fn get_type(&self) -> &str {
        Self::TYPE
    }
}

impl fmt::Debug for VarString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VarString")
            .field("type", &Self::TYPE)
            .field("value", &self.value)
            .field("observer_count", &self.observer_count())
            .finish()
    }
}

impl fmt::Display for VarString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.value)
    }
}

impl From<String> for VarString {
    fn from(value: String) -> Self {
        Self::with_value(value)
    }
}

impl From<&str> for VarString {
    fn from(value: &str) -> Self {
        Self::with_value(value)
    }
}

impl From<&VarString> for VlcValue {
    fn from(var: &VarString) -> Self {
        var.to_vlc_value()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct RecordingObserver {
        updates: Vec<String>,
    }

    impl VarStringObserver for RecordingObserver {
        fn on_update(&mut self, subject: &VarString) {
            self.updates.push(subject.get().to_owned());
        }
    }

    #[test]
    fn default_type_and_value() {
        let var = VarString::new();
        assert_eq!(var.get_type(), "string");
        assert_eq!(SkinVariable::get_type(&var), VAR_STRING_TYPE);
        assert_eq!(var.get(), "");
        assert_eq!(var.to_vlc_value(), VlcValue::String(String::new()));
    }

    #[test]
    fn set_notifies_only_on_change() {
        let mut var = VarString::with_value("initial");
        let obs = Arc::new(Mutex::new(RecordingObserver::default()));
        var.add_observer(obs.clone());

        // Setting the same value must not trigger notifications.
        var.set("initial");
        assert_eq!(obs.lock().expect("lock").updates, Vec::<String>::new());

        // Setting a distinct value updates state and notifies once.
        var.set("updated");
        assert_eq!(var.get(), "updated");
        assert_eq!(obs.lock().expect("lock").updates, vec!["updated"]);
    }

    #[test]
    fn duplicate_add_and_remove_observer() {
        let mut var = VarString::new();
        let obs = Arc::new(Mutex::new(RecordingObserver::default()));

        // Adding the same observer twice must not duplicate notifications.
        var.add_observer(obs.clone());
        var.add_observer(obs.clone());
        assert_eq!(var.observer_count(), 1);

        var.set("hello");
        assert_eq!(obs.lock().expect("lock").updates, vec!["hello"]);

        var.del_observer(&obs);
        assert_eq!(var.observer_count(), 0);

        var.set("world");
        assert_eq!(obs.lock().expect("lock").updates, vec!["hello"]);
    }

    #[test]
    fn dropped_observer_is_pruned_cleanly() {
        let mut var = VarString::new();
        {
            let ephemeral = Arc::new(Mutex::new(RecordingObserver::default()));
            var.add_observer(ephemeral.clone());
            assert_eq!(var.observer_count(), 1);
        }
        assert_eq!(var.observer_count(), 0);
        var.set("after-drop");
        assert_eq!(var.get(), "after-drop");
        assert_eq!(var.observer_count(), 0);
    }
}
