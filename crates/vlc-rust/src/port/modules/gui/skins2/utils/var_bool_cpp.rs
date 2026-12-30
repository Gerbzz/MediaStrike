//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/utils/var_bool.cpp`
//! (with companion interface definitions from `modules/gui/skins2/utils/var_bool.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later)

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};

use crate::prelude::{VlcError, VlcResult, VlcValue};

/// Type identifier string matching `VarBool::m_type = "bool"`.
pub const VAR_BOOL_TYPE: &str = "bool";

/// Unique registration identifier for an observer attached to a [`VarBoolSubject`].
pub type ObserverId = u64;

/// Observer interface mirroring `Observer<VarBool>`.
pub trait VarBoolObserver: Send + Sync {
    /// Called when an observed [`VarBool`] subject notifies its observers.
    fn on_update(&self);
}

impl<F> VarBoolObserver for F
where
    F: Fn() + Send + Sync,
{
    fn on_update(&self) {
        self();
    }
}

#[derive(Default)]
struct SubjectInner {
    next_id: ObserverId,
    observers: BTreeMap<ObserverId, Weak<dyn VarBoolObserver>>,
}

/// RAII subscription guard that removes the registered observer when dropped.
pub struct Subscription {
    id: ObserverId,
    _observer: Arc<dyn VarBoolObserver>,
    subject: Weak<Mutex<SubjectInner>>,
}

impl Drop for Subscription {
    fn drop(&mut self) {
        if let Some(inner) = self.subject.upgrade() {
            let mut guard = inner.lock().unwrap_or_else(|e| e.into_inner());
            guard.observers.remove(&self.id);
        }
    }
}

/// Observable subject mirroring `Subject<VarBool>`.
#[derive(Clone, Default)]
pub struct VarBoolSubject {
    inner: Arc<Mutex<SubjectInner>>,
}

impl VarBoolSubject {
    /// Creates an empty subject with no registered observers.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a weak observer reference and returns its [`ObserverId`].
    pub fn add_observer(&self, observer: Weak<dyn VarBoolObserver>) -> ObserverId {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.next_id = guard.next_id.wrapping_add(1);
        let id = guard.next_id;
        guard.observers.insert(id, observer);
        id
    }

    /// Removes a previously registered observer by [`ObserverId`].
    pub fn del_observer(&self, id: ObserverId) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.observers.remove(&id);
    }

    /// Registers an [`Arc<dyn VarBoolObserver>`] and returns an RAII [`Subscription`]
    /// that unregisters it on drop.
    pub fn subscribe(&self, observer: Arc<dyn VarBoolObserver>) -> Subscription {
        let id = self.add_observer(Arc::downgrade(&observer));
        Subscription {
            id,
            _observer: observer,
            subject: Arc::downgrade(&self.inner),
        }
    }

    /// Returns the number of currently live observers.
    pub fn observer_count(&self) -> usize {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.observers.retain(|_, weak| weak.strong_count() > 0);
        guard.observers.len()
    }

    /// Notifies all active observers without holding the internal mutex during callbacks.
    pub fn notify(&self) {
        let active: Vec<Arc<dyn VarBoolObserver>> = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let mut live = Vec::with_capacity(guard.observers.len());
            guard.observers.retain(|_, weak| {
                if let Some(obs) = weak.upgrade() {
                    live.push(obs);
                    true
                } else {
                    false
                }
            });
            live
        };

        for obs in active {
            obs.on_update();
        }
    }
}

/// Interface for read-only observable boolean variables (`VarBool`).
pub trait VarBool: Send + Sync {
    /// Returns the variable type string (`"bool"`).
    fn get_type(&self) -> &str {
        VAR_BOOL_TYPE
    }

    /// Returns the current boolean value.
    fn get(&self) -> bool;

    /// Returns the underlying [`VarBoolSubject`] for observer registration.
    fn subject(&self) -> &VarBoolSubject;

    /// Convenience helper converting the current boolean value into a [`VlcValue`].
    fn to_vlc_value(&self) -> VlcValue {
        VlcValue::Bool(self.get())
    }

    /// Registers a weak observer on this variable's subject.
    fn add_observer(&self, observer: Weak<dyn VarBoolObserver>) -> ObserverId {
        self.subject().add_observer(observer)
    }

    /// Unregisters an observer from this variable's subject.
    fn del_observer(&self, id: ObserverId) {
        self.subject().del_observer(id);
    }

    /// Registers an [`Arc<dyn VarBoolObserver>`] with automatic unregistration on drop.
    fn subscribe(&self, observer: Arc<dyn VarBoolObserver>) -> Subscription {
        self.subject().subscribe(observer)
    }
}

impl<T: VarBool + ?Sized> VarBool for Arc<T> {
    fn get_type(&self) -> &str {
        (**self).get_type()
    }

    fn get(&self) -> bool {
        (**self).get()
    }

    fn subject(&self) -> &VarBoolSubject {
        (**self).subject()
    }
}

/// Constant `true` boolean variable (`VarBoolTrue`).
#[derive(Default)]
pub struct VarBoolTrue {
    subject: VarBoolSubject,
}

impl VarBoolTrue {
    /// Creates a constant `true` boolean variable.
    pub fn new() -> Self {
        Self::default()
    }
}

impl VarBool for VarBoolTrue {
    fn get(&self) -> bool {
        true
    }

    fn subject(&self) -> &VarBoolSubject {
        &self.subject
    }
}

/// Constant `false` boolean variable (`VarBoolFalse`).
#[derive(Default)]
pub struct VarBoolFalse {
    subject: VarBoolSubject,
}

impl VarBoolFalse {
    /// Creates a constant `false` boolean variable.
    pub fn new() -> Self {
        Self::default()
    }
}

impl VarBool for VarBoolFalse {
    fn get(&self) -> bool {
        false
    }

    fn subject(&self) -> &VarBoolSubject {
        &self.subject
    }
}

/// Read/write boolean variable implementation (`VarBoolImpl`).
///
/// Initialized to `false` and notifies observers only when `set` changes its value.
pub struct VarBoolImpl {
    value: AtomicBool,
    subject: VarBoolSubject,
}

impl Default for VarBoolImpl {
    fn default() -> Self {
        Self::new()
    }
}

impl VarBoolImpl {
    /// Creates a new `VarBoolImpl` initialized to `false`.
    pub fn new() -> Self {
        Self {
            value: AtomicBool::new(false),
            subject: VarBoolSubject::new(),
        }
    }

    /// Sets the internal boolean value, notifying observers only if it changed.
    pub fn set(&self, value: bool) {
        let prev = self.value.swap(value, Ordering::SeqCst);
        if prev != value {
            self.subject.notify();
        }
    }

    /// Sets the internal boolean value from a [`VlcValue`].
    pub fn set_vlc_value(&self, value: &VlcValue) -> VlcResult<()> {
        match value {
            VlcValue::Bool(b) => {
                self.set(*b);
                Ok(())
            }
            _ => Err(VlcError::BadVar),
        }
    }
}

impl VarBool for VarBoolImpl {
    fn get(&self) -> bool {
        self.value.load(Ordering::SeqCst)
    }

    fn subject(&self) -> &VarBoolSubject {
        &self.subject
    }
}

#[derive(Copy, Clone)]
enum BinaryBoolOp {
    And,
    Or,
}

impl BinaryBoolOp {
    fn eval(self, lhs: bool, rhs: bool) -> bool {
        match self {
            Self::And => lhs && rhs,
            Self::Or => lhs || rhs,
        }
    }
}

struct BinaryBoolState {
    op: BinaryBoolOp,
    var1: Arc<dyn VarBool>,
    var2: Arc<dyn VarBool>,
    value: Mutex<bool>,
    subject: VarBoolSubject,
}

impl BinaryBoolState {
    fn new(op: BinaryBoolOp, var1: Arc<dyn VarBool>, var2: Arc<dyn VarBool>) -> Arc<Self> {
        let initial = op.eval(var1.get(), var2.get());
        Arc::new(Self {
            op,
            var1,
            var2,
            value: Mutex::new(initial),
            subject: VarBoolSubject::new(),
        })
    }

    fn get(&self) -> bool {
        *self.value.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl VarBoolObserver for BinaryBoolState {
    fn on_update(&self) {
        let changed = {
            let mut guard = self.value.lock().unwrap_or_else(|e| e.into_inner());
            let next = self.op.eval(self.var1.get(), self.var2.get());
            if *guard != next {
                *guard = next;
                true
            } else {
                false
            }
        };
        if changed {
            self.subject.notify();
        }
    }
}

/// Conjunction (`var1 && var2`) of two boolean variables (`VarBoolAndBool`).
pub struct VarBoolAndBool {
    state: Arc<BinaryBoolState>,
    _sub1: Subscription,
    _sub2: Subscription,
}

impl VarBoolAndBool {
    /// Creates a new conjunction variable observing `var1` and `var2`.
    pub fn new(var1: Arc<dyn VarBool>, var2: Arc<dyn VarBool>) -> Self {
        let state = BinaryBoolState::new(BinaryBoolOp::And, Arc::clone(&var1), Arc::clone(&var2));
        let observer: Arc<dyn VarBoolObserver> = state.clone();
        let sub1 = var1.subscribe(observer.clone());
        let sub2 = var2.subscribe(observer);
        Self {
            state,
            _sub1: sub1,
            _sub2: sub2,
        }
    }
}

impl VarBool for VarBoolAndBool {
    fn get(&self) -> bool {
        self.state.get()
    }

    fn subject(&self) -> &VarBoolSubject {
        &self.state.subject
    }
}

/// Disjunction (`var1 || var2`) of two boolean variables (`VarBoolOrBool`).
pub struct VarBoolOrBool {
    state: Arc<BinaryBoolState>,
    _sub1: Subscription,
    _sub2: Subscription,
}

impl VarBoolOrBool {
    /// Creates a new disjunction variable observing `var1` and `var2`.
    pub fn new(var1: Arc<dyn VarBool>, var2: Arc<dyn VarBool>) -> Self {
        let state = BinaryBoolState::new(BinaryBoolOp::Or, Arc::clone(&var1), Arc::clone(&var2));
        let observer: Arc<dyn VarBoolObserver> = state.clone();
        let sub1 = var1.subscribe(observer.clone());
        let sub2 = var2.subscribe(observer);
        Self {
            state,
            _sub1: sub1,
            _sub2: sub2,
        }
    }
}

impl VarBool for VarBoolOrBool {
    fn get(&self) -> bool {
        self.state.get()
    }

    fn subject(&self) -> &VarBoolSubject {
        &self.state.subject
    }
}

struct NotBoolState {
    var: Arc<dyn VarBool>,
    subject: VarBoolSubject,
}

impl VarBoolObserver for NotBoolState {
    fn on_update(&self) {
        self.subject.notify();
    }
}

/// Logical negation (`!var`) of a boolean variable (`VarNotBool`).
pub struct VarNotBool {
    state: Arc<NotBoolState>,
    _sub: Subscription,
}

impl VarNotBool {
    /// Creates a new negation variable observing `var`.
    pub fn new(var: Arc<dyn VarBool>) -> Self {
        let state = Arc::new(NotBoolState {
            var: Arc::clone(&var),
            subject: VarBoolSubject::new(),
        });
        let observer: Arc<dyn VarBoolObserver> = state.clone();
        let sub = var.subscribe(observer);
        Self { state, _sub: sub }
    }
}

impl VarBool for VarNotBool {
    fn get(&self) -> bool {
        !self.state.var.get()
    }

    fn subject(&self) -> &VarBoolSubject {
        &self.state.subject
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn constants_and_impl_notify_only_on_change() {
        let t = VarBoolTrue::new();
        let f = VarBoolFalse::new();
        assert_eq!(t.get_type(), "bool");
        assert!(t.get());
        assert!(!f.get());

        let v = VarBoolImpl::new();
        assert_eq!(v.get_type(), VAR_BOOL_TYPE);
        assert!(!v.get());

        let hits = Arc::new(AtomicUsize::new(0));
        let hits_clone = hits.clone();
        let _sub = v.subscribe(Arc::new(move || {
            hits_clone.fetch_add(1, Ordering::SeqCst);
        }));

        v.set(false);
        assert_eq!(hits.load(Ordering::SeqCst), 0);

        v.set(true);
        assert!(v.get());
        assert_eq!(hits.load(Ordering::SeqCst), 1);

        v.set(true);
        assert_eq!(hits.load(Ordering::SeqCst), 1);

        assert_eq!(v.to_vlc_value(), VlcValue::Bool(true));
        assert_eq!(v.set_vlc_value(&VlcValue::Int(1)), Err(VlcError::BadVar));
    }

    #[test]
    fn and_or_truth_tables_and_redundant_update_suppression() {
        let a = Arc::new(VarBoolImpl::new());
        let b = Arc::new(VarBoolImpl::new());

        let and_var = VarBoolAndBool::new(a.clone(), b.clone());
        let or_var = VarBoolOrBool::new(a.clone(), b.clone());

        let and_hits = Arc::new(AtomicUsize::new(0));
        let or_hits = Arc::new(AtomicUsize::new(0));

        let and_hits_c = and_hits.clone();
        let _and_sub = and_var.subscribe(Arc::new(move || {
            and_hits_c.fetch_add(1, Ordering::SeqCst);
        }));
        let or_hits_c = or_hits.clone();
        let _or_sub = or_var.subscribe(Arc::new(move || {
            or_hits_c.fetch_add(1, Ordering::SeqCst);
        }));

        assert!(!and_var.get());
        assert!(!or_var.get());

        // (false, false) -> (true, false): OR changes, AND stays false.
        a.set(true);
        assert!(!and_var.get());
        assert!(or_var.get());
        assert_eq!(and_hits.load(Ordering::SeqCst), 0);
        assert_eq!(or_hits.load(Ordering::SeqCst), 1);

        // (true, false) -> (true, true): AND becomes true, OR stays true.
        b.set(true);
        assert!(and_var.get());
        assert!(or_var.get());
        assert_eq!(and_hits.load(Ordering::SeqCst), 1);
        assert_eq!(or_hits.load(Ordering::SeqCst), 1);

        // (true, true) -> (false, true): AND becomes false, OR stays true.
        a.set(false);
        assert!(!and_var.get());
        assert!(or_var.get());
        assert_eq!(and_hits.load(Ordering::SeqCst), 2);
        assert_eq!(or_hits.load(Ordering::SeqCst), 1);

        // (false, true) -> (false, false): AND stays false, OR becomes false.
        b.set(false);
        assert!(!and_var.get());
        assert!(!or_var.get());
        assert_eq!(and_hits.load(Ordering::SeqCst), 2);
        assert_eq!(or_hits.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn not_bool_and_drop_unsubscribes_cleanly() {
        let a = Arc::new(VarBoolImpl::new());
        let not_a = Arc::new(VarNotBool::new(a.clone()));
        assert!(not_a.get());
        assert_eq!(a.subject().observer_count(), 1);

        let hits = Arc::new(AtomicUsize::new(0));
        let hits_c = hits.clone();
        let _sub = not_a.subscribe(Arc::new(move || {
            hits_c.fetch_add(1, Ordering::SeqCst);
        }));

        a.set(true);
        assert!(!not_a.get());
        assert_eq!(hits.load(Ordering::SeqCst), 1);

        // Composite expression: !(a && b)
        let b = Arc::new(VarBoolImpl::new());
        let and_ab = Arc::new(VarBoolAndBool::new(a.clone(), b.clone()));
        let nand_ab = VarNotBool::new(and_ab.clone());
        assert!(nand_ab.get());

        b.set(true);
        assert!(!nand_ab.get());

        drop(nand_ab);
        assert_eq!(and_ab.subject().observer_count(), 0);

        drop(_sub);
        drop(not_a);
        drop(and_ab);
        assert_eq!(a.subject().observer_count(), 0);
        assert_eq!(b.subject().observer_count(), 0);
    }
}
