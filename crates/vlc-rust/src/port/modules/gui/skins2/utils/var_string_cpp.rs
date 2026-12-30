//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/utils/var_string.cpp`
//! (and its paired class contract from `var_string.hpp` / `variable.hpp` / `observer.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/utils/var_string.cpp`
//! - Copyright (C) 2010 the VideoLAN team
//! - Author: Erwan Tulou
//! - License: GPL-2.0-or-later

use std::collections::BTreeMap;
use std::fmt;

use crate::prelude::*;

/// Variable type identifier matching `VarString::m_type = "string"`.
pub const VAR_STRING_TYPE: &str = "string";

/// Opaque handle identifying a registered observer on a [`VarString`].
pub type ObserverId = u64;

/// Base trait mirroring `Variable` (`modules/gui/skins2/utils/variable.hpp`).
pub trait Variable {
    /// Returns the variable's runtime type name (e.g. `"string"`).
    fn get_type(&self) -> &'static str;
}

/// Observer interface mirroring `Observer<VarString, void>` (`observer.hpp`).
pub trait VarStringObserver: Send {
    /// Called when the observed [`VarString`] changes value or notifies observers.
    fn on_update(&mut self, value: &str);
}

struct FnObserver<F>(F);

impl<F> VarStringObserver for FnObserver<F>
where
    F: FnMut(&str) + Send,
{
    fn on_update(&mut self, value: &str) {
        (self.0)(value);
    }
}

/// Observable string variable (`VarString` in `modules/gui/skins2/utils/var_string.cpp`).
///
/// Stores a `String` value and notifies registered observers whenever [`VarString::set`]
/// changes the value (`m_value != str`).
pub struct VarString {
    value: String,
    next_observer_id: ObserverId,
    observers: BTreeMap<ObserverId, Box<dyn VarStringObserver>>,
}

impl VarString {
    /// Creates an empty [`VarString`] with no observers.
    pub fn new() -> Self {
        Self {
            value: String::new(),
            next_observer_id: 1,
            observers: BTreeMap::new(),
        }
    }

    /// Creates a [`VarString`] initialized to `value`.
    pub fn with_value(value: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            next_observer_id: 1,
            observers: BTreeMap::new(),
        }
    }

    /// Returns the variable type (`"string"`), matching `VarString::getType()`.
    pub fn get_type(&self) -> &'static str {
        VAR_STRING_TYPE
    }

    /// Returns the current string value as a slice, matching `VarString::get()`.
    pub fn get(&self) -> &str {
        &self.value
    }

    /// Returns the current string value as a [`VlcValue::String`].
    pub fn as_vlc_value(&self) -> VlcValue {
        VlcValue::String(self.value.clone())
    }

    /// Sets the internal string value and notifies observers only if it changed.
    ///
    /// Mirrors `VarString::set(const std::string &str)`:
    /// if `m_value != str`, updates `m_value` and invokes `notify()`.
    /// Returns `true` if the value changed and observers were notified.
    pub fn set(&mut self, str_val: impl AsRef<str>) -> bool {
        let next = str_val.as_ref();
        if self.value != next {
            self.value.clear();
            self.value.push_str(next);
            self.notify();
            true
        } else {
            false
        }
    }

    /// Registers a boxed [`VarStringObserver`] and returns its [`ObserverId`].
    pub fn add_observer(&mut self, observer: Box<dyn VarStringObserver>) -> ObserverId {
        let id = self.next_observer_id;
        self.next_observer_id = self.next_observer_id.wrapping_add(1).max(1);
        self.observers.insert(id, observer);
        id
    }

    /// Registers a closure observer and returns its [`ObserverId`].
    pub fn add_callback<F>(&mut self, callback: F) -> ObserverId
    where
        F: FnMut(&str) + Send + 'static,
    {
        self.add_observer(Box::new(FnObserver(callback)))
    }

    /// Removes an observer by [`ObserverId`].
    ///
    /// Removing a non-existent or already-removed observer is harmless and returns `false`,
    /// matching `Subject::delObserver`.
    pub fn del_observer(&mut self, id: ObserverId) -> bool {
        self.observers.remove(&id).is_some()
    }

    /// Returns the number of currently registered observers.
    pub fn observer_count(&self) -> usize {
        self.observers.len()
    }

    /// Notifies all registered observers with the current value (`Subject::notify(NULL)`).
    pub fn notify(&mut self) {
        let value = self.value.as_str();
        for observer in self.observers.values_mut() {
            observer.on_update(value);
        }
    }
}

impl Default for VarString {
    fn default() -> Self {
        Self::new()
    }
}

impl Variable for VarString {
    fn get_type(&self) -> &'static str {
        VAR_STRING_TYPE
    }
}

impl From<&str> for VarString {
    fn from(value: &str) -> Self {
        Self::with_value(value)
    }
}

impl From<String> for VarString {
    fn from(value: String) -> Self {
        Self::with_value(value)
    }
}

impl fmt::Debug for VarString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VarString")
            .field("type", &VAR_STRING_TYPE)
            .field("value", &self.value)
            .field("observer_count", &self.observers.len())
            .finish()
    }
}

impl fmt::Display for VarString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn type_constant_and_default_value() {
        let var = VarString::new();
        assert_eq!(VAR_STRING_TYPE, "string");
        assert_eq!(var.get_type(), "string");
        assert_eq!(Variable::get_type(&var), "string");
        assert_eq!(var.get(), "");
        assert_eq!(var.as_vlc_value(), VlcValue::String(String::new()));
    }

    #[test]
    fn set_notifies_only_when_value_changes() {
        let mut var = VarString::with_value("initial");
        let events: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let events_clone = Arc::clone(&events);

        let _id = var.add_callback(move |val| {
            events_clone.lock().unwrap().push(val.to_string());
        });

        // Setting the exact same value must not notify observers.
        assert!(!var.set("initial"));
        assert!(events.lock().unwrap().is_empty());

        // Setting a new value updates state and notifies observers.
        assert!(var.set("playing"));
        assert_eq!(var.get(), "playing");
        assert_eq!(*events.lock().unwrap(), vec!["playing".to_string()]);

        // Repeating the new value does not notify again.
        assert!(!var.set("playing"));
        assert_eq!(events.lock().unwrap().len(), 1);
    }

    #[test]
    fn observer_add_and_idempotent_remove() {
        let mut var = VarString::default();
        let count_a = Arc::new(Mutex::new(0usize));
        let count_b = Arc::new(Mutex::new(0usize));

        let ca = Arc::clone(&count_a);
        let cb = Arc::clone(&count_b);

        let id_a = var.add_callback(move |_| *ca.lock().unwrap() += 1);
        let id_b = var.add_callback(move |_| *cb.lock().unwrap() += 1);
        assert_eq!(var.observer_count(), 2);

        assert!(var.set("track 1"));
        assert_eq!(*count_a.lock().unwrap(), 1);
        assert_eq!(*count_b.lock().unwrap(), 1);

        // Removing id_a twice is harmless.
        assert!(var.del_observer(id_a));
        assert!(!var.del_observer(id_a));
        assert_eq!(var.observer_count(), 1);

        assert!(var.set("track 2"));
        assert_eq!(*count_a.lock().unwrap(), 1);
        assert_eq!(*count_b.lock().unwrap(), 2);

        assert!(var.del_observer(id_b));
        assert_eq!(var.observer_count(), 0);
    }
}
