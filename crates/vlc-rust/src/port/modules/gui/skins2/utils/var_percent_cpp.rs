//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/utils/var_percent.cpp`
//! (with class declaration from `modules/gui/skins2/utils/var_percent.hpp`,
//! `modules/gui/skins2/utils/variable.hpp`, and `modules/gui/skins2/utils/observer.hpp`).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later codebase)

use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Variable type identifier (`VarPercent::m_type = "percent"`).
pub const VAR_PERCENT_TYPE: &str = "percent";

/// Default preferred scroll step (`VarPercent::m_step = .05f`).
pub const DEFAULT_VAR_PERCENT_STEP: f32 = 0.05;

/// Observer notified when a [`VarPercent`] value changes.
///
/// Mirrors `Observer<VarPercent>` in `modules/gui/skins2/utils/observer.hpp`.
pub trait VarPercentObserver {
    /// Called when the observed [`VarPercent`] changes its value.
    fn on_update(&mut self, subject: &VarPercent);
}

impl<F> VarPercentObserver for F
where
    F: FnMut(&VarPercent),
{
    fn on_update(&mut self, subject: &VarPercent) {
        self(subject);
    }
}

/// Percentage variable clamped to `[0.0, 1.0]` with observer notifications.
///
/// Mirrors `VarPercent` in `modules/gui/skins2/utils/var_percent.hpp` and
/// `modules/gui/skins2/utils/var_percent.cpp`.
#[derive(Clone)]
pub struct VarPercent {
    value: f32,
    step: f32,
    observers: Vec<Arc<Mutex<dyn VarPercentObserver + Send>>>,
}

impl fmt::Debug for VarPercent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VarPercent")
            .field("type", &VAR_PERCENT_TYPE)
            .field("value", &self.value)
            .field("step", &self.step)
            .field("observer_count", &self.observers.len())
            .finish()
    }
}

impl Default for VarPercent {
    fn default() -> Self {
        Self::new()
    }
}

impl VarPercent {
    /// Creates a new percentage variable initialized to `0.0` with step `0.05`.
    pub fn new() -> Self {
        Self {
            value: 0.0,
            step: DEFAULT_VAR_PERCENT_STEP,
            observers: Vec::new(),
        }
    }

    /// Returns the variable type string (`"percent"`).
    pub const fn get_type(&self) -> &'static str {
        VAR_PERCENT_TYPE
    }

    /// Sets the internal percentage value, clamping to `[0.0, 1.0]`.
    ///
    /// Observers are notified if and only if the clamped value differs from
    /// the current value.
    pub fn set(&mut self, mut percentage: f32) {
        if percentage < 0.0 {
            percentage = 0.0;
        }
        if percentage > 1.0 {
            percentage = 1.0;
        }

        // If the value has changed, notify the observers.
        if self.value != percentage {
            self.value = percentage;
            self.notify();
        }
    }

    /// Returns the current percentage value in `[0.0, 1.0]`.
    pub const fn get(&self) -> f32 {
        self.value
    }

    /// Returns the preferred step used for incrementing/decrementing.
    pub const fn get_step(&self) -> f32 {
        self.step
    }

    /// Sets the preferred step used for incrementing/decrementing.
    pub fn set_step(&mut self, val: f32) {
        self.step = val;
    }

    /// Increments or decrements the percentage by `num * step`, clamping to `[0.0, 1.0]`.
    pub fn increment(&mut self, num: i32) {
        self.set(self.value + (num as f32) * self.step);
    }

    /// Returns the current value wrapped as a [`VlcValue::Float`].
    pub const fn to_vlc_value(&self) -> VlcValue {
        VlcValue::Float(self.value)
    }

    /// Registers an observer. Adding the same observer twice is a no-op.
    pub fn add_observer(&mut self, observer: Arc<Mutex<dyn VarPercentObserver + Send>>) {
        let already_present = self
            .observers
            .iter()
            .any(|existing| Arc::ptr_eq(existing, &observer));
        if !already_present {
            self.observers.push(observer);
        }
    }

    /// Unregisters a previously registered observer. Removing an absent observer is a no-op.
    pub fn del_observer(&mut self, observer: &Arc<Mutex<dyn VarPercentObserver + Send>>) {
        self.observers
            .retain(|existing| !Arc::ptr_eq(existing, observer));
    }

    /// Returns the number of currently registered observers.
    pub fn observer_count(&self) -> usize {
        self.observers.len()
    }

    /// Notifies all registered observers of the current state.
    pub fn notify(&self) {
        let snapshot = self.observers.clone();
        for observer in snapshot {
            if let Ok(mut guard) = observer.lock() {
                guard.on_update(self);
            }
        }
    }
}

impl From<&VarPercent> for VlcValue {
    fn from(var: &VarPercent) -> Self {
        var.to_vlc_value()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_type() {
        let var = VarPercent::new();
        assert_eq!(var.get_type(), "percent");
        assert_eq!(var.get(), 0.0);
        assert_eq!(var.get_step(), 0.05);
        assert_eq!(var.to_vlc_value(), VlcValue::Float(0.0));
    }

    #[test]
    fn set_clamps_to_unit_interval() {
        let mut var = VarPercent::new();

        var.set(-0.5);
        assert_eq!(var.get(), 0.0);

        var.set(0.42);
        assert!((var.get() - 0.42).abs() < 1e-6);

        var.set(1.75);
        assert_eq!(var.get(), 1.0);
    }

    #[test]
    fn increment_and_step_update() {
        let mut var = VarPercent::new();
        var.set_step(0.25);

        var.increment(2);
        assert!((var.get() - 0.5).abs() < 1e-6);

        var.increment(3);
        assert_eq!(var.get(), 1.0);

        var.increment(-5);
        assert_eq!(var.get(), 0.0);
    }

    #[test]
    fn observer_notified_only_on_change_and_deduplicated() {
        let mut var = VarPercent::new();
        let updates: Arc<Mutex<Vec<f32>>> = Arc::new(Mutex::new(Vec::new()));
        let updates_ref = Arc::clone(&updates);

        let observer: Arc<Mutex<dyn VarPercentObserver + Send>> =
            Arc::new(Mutex::new(move |v: &VarPercent| {
                updates_ref.lock().unwrap().push(v.get());
            }));

        // Adding twice should register only once.
        var.add_observer(Arc::clone(&observer));
        var.add_observer(Arc::clone(&observer));
        assert_eq!(var.observer_count(), 1);

        // Initial value is 0.0; setting -1.0 clamps to 0.0, so no notification.
        var.set(-1.0);
        assert!(updates.lock().unwrap().is_empty());

        // Changing value notifies once.
        var.set(0.6);
        // Setting same value does not notify again.
        var.set(0.6);
        // Clamping above 1.0 changes value to 1.0 and notifies once.
        var.set(2.0);

        assert_eq!(*updates.lock().unwrap(), vec![0.6, 1.0]);

        var.del_observer(&observer);
        assert_eq!(var.observer_count(), 0);
        var.set(0.2);
        assert_eq!(*updates.lock().unwrap(), vec![0.6, 1.0]);
    }
}
