//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/utils/var_percent.hpp`
//! (and its inline/companion semantics from `var_percent.cpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/utils/var_percent.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;
use std::sync::{Arc, Weak};

/// Variable type identifier for [`VarPercent`] (`VarPercent::m_type`).
pub const VAR_PERCENT_TYPE: &str = "percent";

/// Default scrolling step for [`VarPercent`] (`0.05f`).
pub const DEFAULT_STEP: f32 = 0.05;

/// Base trait corresponding to `Variable` in `modules/gui/skins2/utils/variable.hpp`.
pub trait Variable {
    /// Get the variable type string.
    fn get_type(&self) -> &str;
}

/// Observer interface corresponding to `Observer<VarPercent>` in
/// `modules/gui/skins2/utils/observer.hpp`.
pub trait VarPercentObserver: Send + Sync {
    /// Called when the observed [`VarPercent`] value changes.
    fn on_update(&self, subject: &VarPercent);
}

/// Percentage variable (`[0.0, 1.0]`) with an observable change notification list.
///
/// Mirrors `class VarPercent : public Variable, public Subject<VarPercent>`.
#[derive(Clone)]
pub struct VarPercent {
    /// Percent value (`m_value`), clamped to `[0.0, 1.0]`.
    value: f32,
    /// Preferred step for scrolling/incrementing (`m_step`).
    step: f32,
    /// Registered observers (`Subject<VarPercent>`).
    observers: Vec<Weak<dyn VarPercentObserver>>,
}

impl Default for VarPercent {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for VarPercent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VarPercent")
            .field("type", &VAR_PERCENT_TYPE)
            .field("value", &self.value)
            .field("step", &self.step)
            .field("observer_count", &self.observer_count())
            .finish()
    }
}

impl Variable for VarPercent {
    fn get_type(&self) -> &str {
        VAR_PERCENT_TYPE
    }
}

impl VarPercent {
    /// Construct a new `VarPercent` initialized to `0.0` with step `0.05`.
    pub fn new() -> Self {
        Self {
            value: 0.0,
            step: DEFAULT_STEP,
            observers: Vec::new(),
        }
    }

    /// Get the variable type (`"percent"`).
    pub fn get_type(&self) -> &str {
        VAR_PERCENT_TYPE
    }

    /// Set the internal percentage value, clamped to `[0.0, 1.0]`.
    ///
    /// Notifies registered observers if the value actually changed.
    pub fn set(&mut self, mut percentage: f32) {
        if percentage < 0.0 {
            percentage = 0.0;
        }
        if percentage > 1.0 {
            percentage = 1.0;
        }

        if self.value != percentage {
            self.value = percentage;
            self.notify();
        }
    }

    /// Get the current percentage value in `[0.0, 1.0]`.
    pub fn get(&self) -> f32 {
        self.value
    }

    /// Get the preferred step (for scrolling/incrementing).
    pub fn get_step(&self) -> f32 {
        self.step
    }

    /// Set the preferred step (for scrolling/incrementing).
    pub fn set_step(&mut self, val: f32) {
        self.step = val;
    }

    /// Increment or decrement the variable by `num * step`.
    pub fn increment(&mut self, num: i32) {
        self.set(self.value + (num as f32) * self.step);
    }

    /// Register an observer (`Subject::addObserver`).
    ///
    /// Adding the same observer twice is a no-op, matching upstream `std::set` behavior.
    pub fn add_observer(&mut self, observer: &Arc<dyn VarPercentObserver>) {
        let target = Arc::as_ptr(observer) as *const ();
        self.observers.retain(|w| w.strong_count() > 0);
        let already_present = self
            .observers
            .iter()
            .any(|w| (w.as_ptr() as *const ()) == target);
        if !already_present {
            self.observers.push(Arc::downgrade(observer));
        }
    }

    /// Remove an observer (`Subject::delObserver`).
    ///
    /// Removing an unregistered observer is a no-op.
    pub fn del_observer(&mut self, observer: &Arc<dyn VarPercentObserver>) {
        let target = Arc::as_ptr(observer) as *const ();
        self.observers
            .retain(|w| w.strong_count() > 0 && (w.as_ptr() as *const ()) != target);
    }

    /// Notify all live observers (`Subject::notify`).
    pub fn notify(&mut self) {
        let mut live = Vec::with_capacity(self.observers.len());
        let mut active_indices = Vec::with_capacity(self.observers.len());

        for w in &self.observers {
            if let Some(obs) = w.upgrade() {
                live.push(obs);
                active_indices.push(w.clone());
            }
        }
        self.observers = active_indices;

        for obs in live {
            obs.on_update(self);
        }
    }

    /// Return the number of currently live registered observers.
    pub fn observer_count(&self) -> usize {
        self.observers
            .iter()
            .filter(|w| w.strong_count() > 0)
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;

    struct CountingObserver {
        calls: AtomicUsize,
        last_value: Mutex<Option<f32>>,
    }

    impl CountingObserver {
        fn new() -> Arc<Self> {
            Arc::new(Self {
                calls: AtomicUsize::new(0),
                last_value: Mutex::new(None),
            })
        }
    }

    impl VarPercentObserver for CountingObserver {
        fn on_update(&self, subject: &VarPercent) {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if let Ok(mut guard) = self.last_value.lock() {
                *guard = Some(subject.get());
            }
        }
    }

    #[test]
    fn defaults_and_type() {
        let var = VarPercent::new();
        assert_eq!(var.get_type(), "percent");
        assert_eq!(Variable::get_type(&var), VAR_PERCENT_TYPE);
        assert_eq!(var.get(), 0.0);
        assert!((var.get_step() - 0.05).abs() < f32::EPSILON);
    }

    #[test]
    fn set_clamps_and_deduplicates_notifications() {
        let mut var = VarPercent::new();
        let obs = CountingObserver::new();
        let obs_trait: Arc<dyn VarPercentObserver> = obs.clone();

        var.add_observer(&obs_trait);
        // Adding same observer twice does not duplicate notifications.
        var.add_observer(&obs_trait);
        assert_eq!(var.observer_count(), 1);

        // Initial value is 0.0; setting negative clamps to 0.0 and does not notify.
        var.set(-0.25);
        assert_eq!(var.get(), 0.0);
        assert_eq!(obs.calls.load(Ordering::SeqCst), 0);

        // Setting valid value notifies once.
        var.set(0.42);
        assert!((var.get() - 0.42).abs() < f32::EPSILON);
        assert_eq!(obs.calls.load(Ordering::SeqCst), 1);
        assert_eq!(*obs.last_value.lock().unwrap(), Some(0.42));

        // Setting identical value does not notify.
        var.set(0.42);
        assert_eq!(obs.calls.load(Ordering::SeqCst), 1);

        // Setting above 1.0 clamps to 1.0 and notifies.
        var.set(1.75);
        assert_eq!(var.get(), 1.0);
        assert_eq!(obs.calls.load(Ordering::SeqCst), 2);
        assert_eq!(*obs.last_value.lock().unwrap(), Some(1.0));
    }

    #[test]
    fn increment_and_step() {
        let mut var = VarPercent::new();
        var.set_step(0.10);
        assert!((var.get_step() - 0.10).abs() < f32::EPSILON);

        var.increment(3);
        assert!((var.get() - 0.30).abs() < 1e-6);

        var.increment(-5);
        assert_eq!(var.get(), 0.0);

        var.increment(12);
        assert_eq!(var.get(), 1.0);
    }

    #[test]
    fn del_observer_and_weak_cleanup() {
        let mut var = VarPercent::new();
        let obs1 = CountingObserver::new();
        let obs1_trait: Arc<dyn VarPercentObserver> = obs1.clone();

        var.add_observer(&obs1_trait);
        {
            let obs2 = CountingObserver::new();
            let obs2_trait: Arc<dyn VarPercentObserver> = obs2.clone();
            var.add_observer(&obs2_trait);
            assert_eq!(var.observer_count(), 2);
            var.set(0.5);
            assert_eq!(obs1.calls.load(Ordering::SeqCst), 1);
            assert_eq!(obs2.calls.load(Ordering::SeqCst), 1);
        }

        // obs2 dropped; notify prunes dead weak ref cleanly.
        var.set(0.75);
        assert_eq!(obs1.calls.load(Ordering::SeqCst), 2);
        assert_eq!(var.observer_count(), 1);

        var.del_observer(&obs1_trait);
        assert_eq!(var.observer_count(), 0);
        var.set(0.9);
        assert_eq!(obs1.calls.load(Ordering::SeqCst), 2);
    }
}
