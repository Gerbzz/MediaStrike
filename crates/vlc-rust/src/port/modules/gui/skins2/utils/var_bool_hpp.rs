//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/utils/var_bool.hpp`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/skins2/utils/var_bool.hpp` (with implementation semantics from `var_bool.cpp`)
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (compatible with `vlc-rust` crate license)
//!
//! Provides the `VarBool` variable abstraction, subject/observer notification support,
//! constant (`VarBoolTrue`, `VarBoolFalse`) and mutable (`VarBoolImpl`) boolean variables,
//! and reactive boolean combinators (`VarBoolAndBool`, `VarBoolOrBool`, `VarNotBool`).

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};

use crate::prelude::*;

/// Type identifier string matching upstream `VarBool::m_type` (`"bool"`).
pub const VAR_BOOL_TYPE: &str = "bool";

static NEXT_OBSERVER_TOKEN: AtomicU64 = AtomicU64::new(1);

/// Opaque registration handle returned when attaching an observer to a `VarBool` subject.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct ObserverToken(u64);

impl ObserverToken {
    /// Returns the numeric identifier for this observer registration.
    pub const fn as_u64(self) -> u64 {
        self.0
    }
}

/// Base interface mirroring `Variable` from `modules/gui/skins2/utils/variable.hpp`.
pub trait Variable: Send + Sync {
    /// Returns the variable type name.
    fn get_type(&self) -> &str;
}

/// Observer interface mirroring `Observer<VarBool>` from `modules/gui/skins2/utils/observer.hpp`.
pub trait VarBoolObserver: Send + Sync {
    /// Called when an observed `VarBool` subject changes or triggers an update.
    fn on_update(&self, subject: &dyn VarBool);
}

/// Convenience wrapper turning any thread-safe closure into a [`VarBoolObserver`].
pub struct FnObserver<F>(pub F)
where
    F: Fn(&dyn VarBool) + Send + Sync;

impl<F> fmt::Debug for FnObserver<F>
where
    F: Fn(&dyn VarBool) + Send + Sync,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("FnObserver").finish()
    }
}

impl<F> VarBoolObserver for FnObserver<F>
where
    F: Fn(&dyn VarBool) + Send + Sync,
{
    fn on_update(&self, subject: &dyn VarBool) {
        (self.0)(subject);
    }
}

enum ObserverTarget {
    Weak(Weak<dyn VarBoolObserver>),
    Strong(Arc<dyn VarBoolObserver>),
}

struct ObserverEntry {
    token: ObserverToken,
    target: ObserverTarget,
}

/// Thread-safe observer registry mirroring `Subject<VarBool>`.
#[derive(Default)]
pub struct VarBoolSubject {
    observers: Mutex<Vec<ObserverEntry>>,
}

impl fmt::Debug for VarBoolSubject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VarBoolSubject")
            .field("observer_count", &self.observer_count())
            .finish()
    }
}

impl VarBoolSubject {
    /// Creates an empty observer registry.
    pub fn new() -> Self {
        Self {
            observers: Mutex::new(Vec::new()),
        }
    }

    /// Registers a weak observer reference, deduplicating identical observer pointers.
    pub fn add_observer(&self, observer: Weak<dyn VarBoolObserver>) -> ObserverToken {
        let obs_addr = Weak::as_ptr(&observer) as *const ();
        let mut guard = self.observers.lock().unwrap_or_else(|e| e.into_inner());
        for entry in guard.iter() {
            if let ObserverTarget::Weak(existing) = &entry.target {
                if (Weak::as_ptr(existing) as *const ()) == obs_addr {
                    return entry.token;
                }
            }
        }
        let token = ObserverToken(NEXT_OBSERVER_TOKEN.fetch_add(1, Ordering::Relaxed));
        guard.push(ObserverEntry {
            token,
            target: ObserverTarget::Weak(observer),
        });
        token
    }

    /// Registers a strong observer reference, deduplicating identical observer pointers.
    pub fn add_strong_observer(&self, observer: Arc<dyn VarBoolObserver>) -> ObserverToken {
        let obs_addr = Arc::as_ptr(&observer) as *const ();
        let mut guard = self.observers.lock().unwrap_or_else(|e| e.into_inner());
        for entry in guard.iter() {
            if let ObserverTarget::Strong(existing) = &entry.target {
                if (Arc::as_ptr(existing) as *const ()) == obs_addr {
                    return entry.token;
                }
            }
        }
        let token = ObserverToken(NEXT_OBSERVER_TOKEN.fetch_add(1, Ordering::Relaxed));
        guard.push(ObserverEntry {
            token,
            target: ObserverTarget::Strong(observer),
        });
        token
    }

    /// Removes the observer associated with `token`, if present.
    pub fn del_observer(&self, token: ObserverToken) {
        let mut guard = self.observers.lock().unwrap_or_else(|e| e.into_inner());
        guard.retain(|entry| entry.token != token);
    }

    /// Notifies all live observers outside the internal lock to allow re-entrant `get()` calls.
    pub fn notify(&self, subject: &dyn VarBool) {
        let active = {
            let mut guard = self.observers.lock().unwrap_or_else(|e| e.into_inner());
            let mut live = Vec::with_capacity(guard.len());
            guard.retain(|entry| match &entry.target {
                ObserverTarget::Weak(weak) => {
                    if let Some(strong) = weak.upgrade() {
                        live.push(strong);
                        true
                    } else {
                        false
                    }
                }
                ObserverTarget::Strong(strong) => {
                    live.push(Arc::clone(strong));
                    true
                }
            });
            live
        };

        for observer in active {
            observer.on_update(subject);
        }
    }

    /// Returns the number of currently live observers after pruning expired weak references.
    pub fn observer_count(&self) -> usize {
        let mut guard = self.observers.lock().unwrap_or_else(|e| e.into_inner());
        guard.retain(|entry| match &entry.target {
            ObserverTarget::Weak(weak) => weak.strong_count() > 0,
            ObserverTarget::Strong(_) => true,
        });
        guard.len()
    }
}

/// Interface for read-only boolean variables (`VarBool`).
pub trait VarBool: Variable {
    /// Returns the current boolean value.
    fn get(&self) -> bool;

    /// Attaches a weak observer to this variable.
    fn add_observer(&self, observer: Weak<dyn VarBoolObserver>) -> ObserverToken;

    /// Attaches a strong observer to this variable.
    fn add_strong_observer(&self, observer: Arc<dyn VarBoolObserver>) -> ObserverToken;

    /// Detaches a previously registered observer by token.
    fn del_observer(&self, token: ObserverToken);

    /// Triggers notification of all attached observers.
    fn notify(&self);

    /// Returns the count of live attached observers.
    fn observer_count(&self) -> usize;
}

struct VarBoolConstInner {
    value: bool,
    subject: VarBoolSubject,
}

impl Variable for VarBoolConstInner {
    fn get_type(&self) -> &str {
        VAR_BOOL_TYPE
    }
}

impl VarBool for VarBoolConstInner {
    fn get(&self) -> bool {
        self.value
    }

    fn add_observer(&self, observer: Weak<dyn VarBoolObserver>) -> ObserverToken {
        self.subject.add_observer(observer)
    }

    fn add_strong_observer(&self, observer: Arc<dyn VarBoolObserver>) -> ObserverToken {
        self.subject.add_strong_observer(observer)
    }

    fn del_observer(&self, token: ObserverToken) {
        self.subject.del_observer(token);
    }

    fn notify(&self) {
        self.subject.notify(self);
    }

    fn observer_count(&self) -> usize {
        self.subject.observer_count()
    }
}

/// Constant `true` boolean variable (`VarBoolTrue`).
#[derive(Clone)]
pub struct VarBoolTrue {
    inner: Arc<VarBoolConstInner>,
}

impl Default for VarBoolTrue {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for VarBoolTrue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VarBoolTrue")
            .field("value", &true)
            .finish()
    }
}

impl VarBoolTrue {
    /// Creates a constant `true` boolean variable.
    pub fn new() -> Self {
        Self {
            inner: Arc::new(VarBoolConstInner {
                value: true,
                subject: VarBoolSubject::new(),
            }),
        }
    }

    /// Returns `"bool"`.
    pub fn get_type(&self) -> &str {
        VAR_BOOL_TYPE
    }

    /// Always returns `true`.
    pub fn get(&self) -> bool {
        true
    }

    /// Attaches a weak observer.
    pub fn add_observer(&self, observer: Weak<dyn VarBoolObserver>) -> ObserverToken {
        self.inner.add_observer(observer)
    }

    /// Attaches a strong observer.
    pub fn add_strong_observer(&self, observer: Arc<dyn VarBoolObserver>) -> ObserverToken {
        self.inner.add_strong_observer(observer)
    }

    /// Detaches an observer by token.
    pub fn del_observer(&self, token: ObserverToken) {
        self.inner.del_observer(token);
    }

    /// Notifies attached observers.
    pub fn notify(&self) {
        self.inner.notify();
    }

    /// Returns the number of live observers.
    pub fn observer_count(&self) -> usize {
        self.inner.observer_count()
    }
}

impl Variable for VarBoolTrue {
    fn get_type(&self) -> &str {
        VAR_BOOL_TYPE
    }
}

impl VarBool for VarBoolTrue {
    fn get(&self) -> bool {
        true
    }

    fn add_observer(&self, observer: Weak<dyn VarBoolObserver>) -> ObserverToken {
        self.inner.add_observer(observer)
    }

    fn add_strong_observer(&self, observer: Arc<dyn VarBoolObserver>) -> ObserverToken {
        self.inner.add_strong_observer(observer)
    }

    fn del_observer(&self, token: ObserverToken) {
        self.inner.del_observer(token);
    }

    fn notify(&self) {
        self.inner.notify();
    }

    fn observer_count(&self) -> usize {
        self.inner.observer_count()
    }
}

impl From<VarBoolTrue> for Arc<dyn VarBool> {
    fn from(v: VarBoolTrue) -> Self {
        v.inner
    }
}

/// Constant `false` boolean variable (`VarBoolFalse`).
#[derive(Clone)]
pub struct VarBoolFalse {
    inner: Arc<VarBoolConstInner>,
}

impl Default for VarBoolFalse {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for VarBoolFalse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VarBoolFalse")
            .field("value", &false)
            .finish()
    }
}

impl VarBoolFalse {
    /// Creates a constant `false` boolean variable.
    pub fn new() -> Self {
        Self {
            inner: Arc::new(VarBoolConstInner {
                value: false,
                subject: VarBoolSubject::new(),
            }),
        }
    }

    /// Returns `"bool"`.
    pub fn get_type(&self) -> &str {
        VAR_BOOL_TYPE
    }

    /// Always returns `false`.
    pub fn get(&self) -> bool {
        false
    }

    /// Attaches a weak observer.
    pub fn add_observer(&self, observer: Weak<dyn VarBoolObserver>) -> ObserverToken {
        self.inner.add_observer(observer)
    }

    /// Attaches a strong observer.
    pub fn add_strong_observer(&self, observer: Arc<dyn VarBoolObserver>) -> ObserverToken {
        self.inner.add_strong_observer(observer)
    }

    /// Detaches an observer by token.
    pub fn del_observer(&self, token: ObserverToken) {
        self.inner.del_observer(token);
    }

    /// Notifies attached observers.
    pub fn notify(&self) {
        self.inner.notify();
    }

    /// Returns the number of live observers.
    pub fn observer_count(&self) -> usize {
        self.inner.observer_count()
    }
}

impl Variable for VarBoolFalse {
    fn get_type(&self) -> &str {
        VAR_BOOL_TYPE
    }
}

impl VarBool for VarBoolFalse {
    fn get(&self) -> bool {
        false
    }

    fn add_observer(&self, observer: Weak<dyn VarBoolObserver>) -> ObserverToken {
        self.inner.add_observer(observer)
    }

    fn add_strong_observer(&self, observer: Arc<dyn VarBoolObserver>) -> ObserverToken {
        self.inner.add_strong_observer(observer)
    }

    fn del_observer(&self, token: ObserverToken) {
        self.inner.del_observer(token);
    }

    fn notify(&self) {
        self.inner.notify();
    }

    fn observer_count(&self) -> usize {
        self.inner.observer_count()
    }
}

impl From<VarBoolFalse> for Arc<dyn VarBool> {
    fn from(v: VarBoolFalse) -> Self {
        v.inner
    }
}

struct VarBoolImplInner {
    value: Mutex<bool>,
    subject: VarBoolSubject,
}

impl Variable for VarBoolImplInner {
    fn get_type(&self) -> &str {
        VAR_BOOL_TYPE
    }
}

impl VarBool for VarBoolImplInner {
    fn get(&self) -> bool {
        *self.value.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn add_observer(&self, observer: Weak<dyn VarBoolObserver>) -> ObserverToken {
        self.subject.add_observer(observer)
    }

    fn add_strong_observer(&self, observer: Arc<dyn VarBoolObserver>) -> ObserverToken {
        self.subject.add_strong_observer(observer)
    }

    fn del_observer(&self, token: ObserverToken) {
        self.subject.del_observer(token);
    }

    fn notify(&self) {
        self.subject.notify(self);
    }

    fn observer_count(&self) -> usize {
        self.subject.observer_count()
    }
}

/// Read/write boolean variable implementation (`VarBoolImpl`).
#[derive(Clone)]
pub struct VarBoolImpl {
    inner: Arc<VarBoolImplInner>,
}

impl Default for VarBoolImpl {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for VarBoolImpl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VarBoolImpl")
            .field("value", &self.get())
            .finish()
    }
}

impl VarBoolImpl {
    /// Creates a mutable boolean variable initialized to `false` (matching upstream).
    pub fn new() -> Self {
        Self::with_value(false)
    }

    /// Creates a mutable boolean variable initialized to `value`.
    pub fn with_value(value: bool) -> Self {
        Self {
            inner: Arc::new(VarBoolImplInner {
                value: Mutex::new(value),
                subject: VarBoolSubject::new(),
            }),
        }
    }

    /// Returns `"bool"`.
    pub fn get_type(&self) -> &str {
        VAR_BOOL_TYPE
    }

    /// Returns the current boolean value.
    pub fn get(&self) -> bool {
        self.inner.get()
    }

    /// Sets the internal boolean value, notifying observers only if the value changed.
    pub fn set(&self, value: bool) {
        let changed = {
            let mut guard = self.inner.value.lock().unwrap_or_else(|e| e.into_inner());
            if *guard != value {
                *guard = value;
                true
            } else {
                false
            }
        };
        if changed {
            self.inner.notify();
        }
    }

    /// Attaches a weak observer.
    pub fn add_observer(&self, observer: Weak<dyn VarBoolObserver>) -> ObserverToken {
        self.inner.add_observer(observer)
    }

    /// Attaches a strong observer.
    pub fn add_strong_observer(&self, observer: Arc<dyn VarBoolObserver>) -> ObserverToken {
        self.inner.add_strong_observer(observer)
    }

    /// Detaches an observer by token.
    pub fn del_observer(&self, token: ObserverToken) {
        self.inner.del_observer(token);
    }

    /// Notifies attached observers.
    pub fn notify(&self) {
        self.inner.notify();
    }

    /// Returns the number of live observers.
    pub fn observer_count(&self) -> usize {
        self.inner.observer_count()
    }
}

impl Variable for VarBoolImpl {
    fn get_type(&self) -> &str {
        VAR_BOOL_TYPE
    }
}

impl VarBool for VarBoolImpl {
    fn get(&self) -> bool {
        self.inner.get()
    }

    fn add_observer(&self, observer: Weak<dyn VarBoolObserver>) -> ObserverToken {
        self.inner.add_observer(observer)
    }

    fn add_strong_observer(&self, observer: Arc<dyn VarBoolObserver>) -> ObserverToken {
        self.inner.add_strong_observer(observer)
    }

    fn del_observer(&self, token: ObserverToken) {
        self.inner.del_observer(token);
    }

    fn notify(&self) {
        self.inner.notify();
    }

    fn observer_count(&self) -> usize {
        self.inner.observer_count()
    }
}

impl From<VarBoolImpl> for Arc<dyn VarBool> {
    fn from(v: VarBoolImpl) -> Self {
        v.inner
    }
}

#[derive(Copy, Clone, Eq, PartialEq)]
enum BinaryBoolOp {
    And,
    Or,
}

impl BinaryBoolOp {
    fn eval(self, a: bool, b: bool) -> bool {
        match self {
            Self::And => a && b,
            Self::Or => a || b,
        }
    }
}

struct VarBoolBinaryInner {
    op: BinaryBoolOp,
    var1: Arc<dyn VarBool>,
    var2: Arc<dyn VarBool>,
    value: Mutex<bool>,
    subject: VarBoolSubject,
    tokens: Mutex<Option<(ObserverToken, ObserverToken)>>,
}

impl VarBoolBinaryInner {
    fn new(
        op: BinaryBoolOp,
        var1: Arc<dyn VarBool>,
        var2: Arc<dyn VarBool>,
    ) -> Arc<Self> {
        let initial = op.eval(var1.get(), var2.get());
        let inner = Arc::new(Self {
            op,
            var1: Arc::clone(&var1),
            var2: Arc::clone(&var2),
            value: Mutex::new(initial),
            subject: VarBoolSubject::new(),
            tokens: Mutex::new(None),
        });
        let obs: Arc<dyn VarBoolObserver> = inner.clone();
        let weak = Arc::downgrade(&obs);
        let t1 = var1.add_observer(Weak::clone(&weak));
        let t2 = var2.add_observer(weak);
        *inner.tokens.lock().unwrap_or_else(|e| e.into_inner()) = Some((t1, t2));
        inner
    }
}

impl Variable for VarBoolBinaryInner {
    fn get_type(&self) -> &str {
        VAR_BOOL_TYPE
    }
}

impl VarBool for VarBoolBinaryInner {
    fn get(&self) -> bool {
        *self.value.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn add_observer(&self, observer: Weak<dyn VarBoolObserver>) -> ObserverToken {
        self.subject.add_observer(observer)
    }

    fn add_strong_observer(&self, observer: Arc<dyn VarBoolObserver>) -> ObserverToken {
        self.subject.add_strong_observer(observer)
    }

    fn del_observer(&self, token: ObserverToken) {
        self.subject.del_observer(token);
    }

    fn notify(&self) {
        self.subject.notify(self);
    }

    fn observer_count(&self) -> usize {
        self.subject.observer_count()
    }
}

impl VarBoolObserver for VarBoolBinaryInner {
    fn on_update(&self, _subject: &dyn VarBool) {
        let next = self.op.eval(self.var1.get(), self.var2.get());
        let changed = {
            let mut guard = self.value.lock().unwrap_or_else(|e| e.into_inner());
            if *guard != next {
                *guard = next;
                true
            } else {
                false
            }
        };
        if changed {
            self.subject.notify(self);
        }
    }
}

impl Drop for VarBoolBinaryInner {
    fn drop(&mut self) {
        if let Ok(Some((t1, t2))) = self.tokens.get_mut() {
            self.var1.del_observer(*t1);
            self.var2.del_observer(*t2);
        }
    }
}

/// Conjunction of two boolean variables (`VarBoolAndBool`, logical AND).
#[derive(Clone)]
pub struct VarBoolAndBool {
    inner: Arc<VarBoolBinaryInner>,
}

impl fmt::Debug for VarBoolAndBool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VarBoolAndBool")
            .field("value", &self.get())
            .finish()
    }
}

impl VarBoolAndBool {
    /// Creates a reactive conjunction (`var1 && var2`) and observes both inputs.
    pub fn new(var1: impl Into<Arc<dyn VarBool>>, var2: impl Into<Arc<dyn VarBool>>) -> Self {
        Self {
            inner: VarBoolBinaryInner::new(BinaryBoolOp::And, var1.into(), var2.into()),
        }
    }

    /// Returns `"bool"`.
    pub fn get_type(&self) -> &str {
        VAR_BOOL_TYPE
    }

    /// Returns the cached conjunction value (`var1.get() && var2.get()`).
    pub fn get(&self) -> bool {
        self.inner.get()
    }

    /// Attaches a weak observer.
    pub fn add_observer(&self, observer: Weak<dyn VarBoolObserver>) -> ObserverToken {
        self.inner.add_observer(observer)
    }

    /// Attaches a strong observer.
    pub fn add_strong_observer(&self, observer: Arc<dyn VarBoolObserver>) -> ObserverToken {
        self.inner.add_strong_observer(observer)
    }

    /// Detaches an observer by token.
    pub fn del_observer(&self, token: ObserverToken) {
        self.inner.del_observer(token);
    }

    /// Notifies attached observers.
    pub fn notify(&self) {
        self.inner.notify();
    }

    /// Returns the number of live observers.
    pub fn observer_count(&self) -> usize {
        self.inner.observer_count()
    }
}

impl Variable for VarBoolAndBool {
    fn get_type(&self) -> &str {
        VAR_BOOL_TYPE
    }
}

impl VarBool for VarBoolAndBool {
    fn get(&self) -> bool {
        self.inner.get()
    }

    fn add_observer(&self, observer: Weak<dyn VarBoolObserver>) -> ObserverToken {
        self.inner.add_observer(observer)
    }

    fn add_strong_observer(&self, observer: Arc<dyn VarBoolObserver>) -> ObserverToken {
        self.inner.add_strong_observer(observer)
    }

    fn del_observer(&self, token: ObserverToken) {
        self.inner.del_observer(token);
    }

    fn notify(&self) {
        self.inner.notify();
    }

    fn observer_count(&self) -> usize {
        self.inner.observer_count()
    }
}

impl From<VarBoolAndBool> for Arc<dyn VarBool> {
    fn from(v: VarBoolAndBool) -> Self {
        v.inner
    }
}

/// Disjunction of two boolean variables (`VarBoolOrBool`, logical OR).
#[derive(Clone)]
pub struct VarBoolOrBool {
    inner: Arc<VarBoolBinaryInner>,
}

impl fmt::Debug for VarBoolOrBool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VarBoolOrBool")
            .field("value", &self.get())
            .finish()
    }
}

impl VarBoolOrBool {
    /// Creates a reactive disjunction (`var1 || var2`) and observes both inputs.
    pub fn new(var1: impl Into<Arc<dyn VarBool>>, var2: impl Into<Arc<dyn VarBool>>) -> Self {
        Self {
            inner: VarBoolBinaryInner::new(BinaryBoolOp::Or, var1.into(), var2.into()),
        }
    }

    /// Returns `"bool"`.
    pub fn get_type(&self) -> &str {
        VAR_BOOL_TYPE
    }

    /// Returns the cached disjunction value (`var1.get() || var2.get()`).
    pub fn get(&self) -> bool {
        self.inner.get()
    }

    /// Attaches a weak observer.
    pub fn add_observer(&self, observer: Weak<dyn VarBoolObserver>) -> ObserverToken {
        self.inner.add_observer(observer)
    }

    /// Attaches a strong observer.
    pub fn add_strong_observer(&self, observer: Arc<dyn VarBoolObserver>) -> ObserverToken {
        self.inner.add_strong_observer(observer)
    }

    /// Detaches an observer by token.
    pub fn del_observer(&self, token: ObserverToken) {
        self.inner.del_observer(token);
    }

    /// Notifies attached observers.
    pub fn notify(&self) {
        self.inner.notify();
    }

    /// Returns the number of live observers.
    pub fn observer_count(&self) -> usize {
        self.inner.observer_count()
    }
}

impl Variable for VarBoolOrBool {
    fn get_type(&self) -> &str {
        VAR_BOOL_TYPE
    }
}

impl VarBool for VarBoolOrBool {
    fn get(&self) -> bool {
        self.inner.get()
    }

    fn add_observer(&self, observer: Weak<dyn VarBoolObserver>) -> ObserverToken {
        self.inner.add_observer(observer)
    }

    fn add_strong_observer(&self, observer: Arc<dyn VarBoolObserver>) -> ObserverToken {
        self.inner.add_strong_observer(observer)
    }

    fn del_observer(&self, token: ObserverToken) {
        self.inner.del_observer(token);
    }

    fn notify(&self) {
        self.inner.notify();
    }

    fn observer_count(&self) -> usize {
        self.inner.observer_count()
    }
}

impl From<VarBoolOrBool> for Arc<dyn VarBool> {
    fn from(v: VarBoolOrBool) -> Self {
        v.inner
    }
}

struct VarNotBoolInner {
    var: Arc<dyn VarBool>,
    subject: VarBoolSubject,
    token: Mutex<Option<ObserverToken>>,
}

impl Variable for VarNotBoolInner {
    fn get_type(&self) -> &str {
        VAR_BOOL_TYPE
    }
}

impl VarBool for VarNotBoolInner {
    fn get(&self) -> bool {
        !self.var.get()
    }

    fn add_observer(&self, observer: Weak<dyn VarBoolObserver>) -> ObserverToken {
        self.subject.add_observer(observer)
    }

    fn add_strong_observer(&self, observer: Arc<dyn VarBoolObserver>) -> ObserverToken {
        self.subject.add_strong_observer(observer)
    }

    fn del_observer(&self, token: ObserverToken) {
        self.subject.del_observer(token);
    }

    fn notify(&self) {
        self.subject.notify(self);
    }

    fn observer_count(&self) -> usize {
        self.subject.observer_count()
    }
}

impl VarBoolObserver for VarNotBoolInner {
    fn on_update(&self, _subject: &dyn VarBool) {
        self.subject.notify(self);
    }
}

impl Drop for VarNotBoolInner {
    fn drop(&mut self) {
        if let Ok(Some(token)) = self.token.get_mut() {
            self.var.del_observer(*token);
        }
    }
}

/// Negation of a boolean variable (`VarNotBool`, logical NOT).
#[derive(Clone)]
pub struct VarNotBool {
    inner: Arc<VarNotBoolInner>,
}

impl fmt::Debug for VarNotBool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VarNotBool")
            .field("value", &self.get())
            .finish()
    }
}

impl VarNotBool {
    /// Creates a reactive negation (`!var`) and observes `var`.
    pub fn new(var: impl Into<Arc<dyn VarBool>>) -> Self {
        let var = var.into();
        let inner = Arc::new(VarNotBoolInner {
            var: Arc::clone(&var),
            subject: VarBoolSubject::new(),
            token: Mutex::new(None),
        });
        let obs: Arc<dyn VarBoolObserver> = inner.clone();
        let weak = Arc::downgrade(&obs);
        let token = var.add_observer(weak);
        *inner.token.lock().unwrap_or_else(|e| e.into_inner()) = Some(token);
        Self { inner }
    }

    /// Returns `"bool"`.
    pub fn get_type(&self) -> &str {
        VAR_BOOL_TYPE
    }

    /// Returns the negated boolean value (`!var.get()`).
    pub fn get(&self) -> bool {
        self.inner.get()
    }

    /// Attaches a weak observer.
    pub fn add_observer(&self, observer: Weak<dyn VarBoolObserver>) -> ObserverToken {
        self.inner.add_observer(observer)
    }

    /// Attaches a strong observer.
    pub fn add_strong_observer(&self, observer: Arc<dyn VarBoolObserver>) -> ObserverToken {
        self.inner.add_strong_observer(observer)
    }

    /// Detaches an observer by token.
    pub fn del_observer(&self, token: ObserverToken) {
        self.inner.del_observer(token);
    }

    /// Notifies attached observers.
    pub fn notify(&self) {
        self.inner.notify();
    }

    /// Returns the number of live observers.
    pub fn observer_count(&self) -> usize {
        self.inner.observer_count()
    }
}

impl Variable for VarNotBool {
    fn get_type(&self) -> &str {
        VAR_BOOL_TYPE
    }
}

impl VarBool for VarNotBool {
    fn get(&self) -> bool {
        self.inner.get()
    }

    fn add_observer(&self, observer: Weak<dyn VarBoolObserver>) -> ObserverToken {
        self.inner.add_observer(observer)
    }

    fn add_strong_observer(&self, observer: Arc<dyn VarBoolObserver>) -> ObserverToken {
        self.inner.add_strong_observer(observer)
    }

    fn del_observer(&self, token: ObserverToken) {
        self.inner.del_observer(token);
    }

    fn notify(&self) {
        self.inner.notify();
    }

    fn observer_count(&self) -> usize {
        self.inner.observer_count()
    }
}

impl From<VarNotBool> for Arc<dyn VarBool> {
    fn from(v: VarNotBool) -> Self {
        v.inner
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn constants_and_type_metadata() {
        let t = VarBoolTrue::new();
        let f = VarBoolFalse::new();
        let imp = VarBoolImpl::new();
        let imp_true = VarBoolImpl::with_value(true);

        assert_eq!(VAR_BOOL_TYPE, "bool");
        assert_eq!(t.get_type(), "bool");
        assert_eq!(f.get_type(), "bool");
        assert_eq!(imp.get_type(), "bool");
        assert!(t.get());
        assert!(!f.get());
        assert!(!imp.get());
        assert!(imp_true.get());

        let _ = VlcError::NoVar;
    }

    #[test]
    fn var_bool_impl_set_notifies_only_on_change() {
        let v = VarBoolImpl::new();
        let calls = Arc::new(AtomicUsize::new(0));
        let last_seen = Arc::new(Mutex::new(false));

        let calls_c = Arc::clone(&calls);
        let last_c = Arc::clone(&last_seen);
        let token = v.add_strong_observer(Arc::new(FnObserver(move |subj| {
            calls_c.fetch_add(1, Ordering::SeqCst);
            *last_c.lock().unwrap_or_else(|e| e.into_inner()) = subj.get();
        })));

        v.set(false);
        assert_eq!(calls.load(Ordering::SeqCst), 0);

        v.set(true);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert!(*last_seen.lock().unwrap_or_else(|e| e.into_inner()));

        v.set(true);
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        v.set(false);
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert!(!*last_seen.lock().unwrap_or_else(|e| e.into_inner()));

        v.del_observer(token);
        v.set(true);
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn composite_and_or_not_truth_tables_and_propagation() {
        let a = VarBoolImpl::new();
        let b = VarBoolImpl::new();
        let and_v = VarBoolAndBool::new(a.clone(), b.clone());
        let or_v = VarBoolOrBool::new(a.clone(), b.clone());
        let not_a = VarNotBool::new(a.clone());

        let and_count = Arc::new(AtomicUsize::new(0));
        let or_count = Arc::new(AtomicUsize::new(0));
        let not_count = Arc::new(AtomicUsize::new(0));

        let c1 = Arc::clone(&and_count);
        and_v.add_strong_observer(Arc::new(FnObserver(move |_| {
            c1.fetch_add(1, Ordering::SeqCst);
        })));
        let c2 = Arc::clone(&or_count);
        or_v.add_strong_observer(Arc::new(FnObserver(move |_| {
            c2.fetch_add(1, Ordering::SeqCst);
        })));
        let c3 = Arc::clone(&not_count);
        not_a.add_strong_observer(Arc::new(FnObserver(move |_| {
            c3.fetch_add(1, Ordering::SeqCst);
        })));

        // (false, false)
        assert!(!and_v.get());
        assert!(!or_v.get());
        assert!(not_a.get());

        // (true, false): OR becomes true, NOT(a) becomes false, AND stays false
        a.set(true);
        assert!(!and_v.get());
        assert!(or_v.get());
        assert!(!not_a.get());
        assert_eq!(and_count.load(Ordering::SeqCst), 0);
        assert_eq!(or_count.load(Ordering::SeqCst), 1);
        assert_eq!(not_count.load(Ordering::SeqCst), 1);

        // (true, true): AND becomes true, OR stays true (no notification)
        b.set(true);
        assert!(and_v.get());
        assert!(or_v.get());
        assert_eq!(and_count.load(Ordering::SeqCst), 1);
        assert_eq!(or_count.load(Ordering::SeqCst), 1);

        // (false, true): AND becomes false, OR stays true, NOT(a) becomes true
        a.set(false);
        assert!(!and_v.get());
        assert!(or_v.get());
        assert!(not_a.get());
        assert_eq!(and_count.load(Ordering::SeqCst), 2);
        assert_eq!(or_count.load(Ordering::SeqCst), 1);
        assert_eq!(not_count.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn observer_dedup_and_drop_unregisters() {
        let a = VarBoolImpl::new();
        let b = VarBoolImpl::new();

        let hits = Arc::new(AtomicUsize::new(0));
        let hits_c = Arc::clone(&hits);
        let obs: Arc<dyn VarBoolObserver> = Arc::new(FnObserver(move |_| {
            hits_c.fetch_add(1, Ordering::SeqCst);
        }));

        let t1 = a.add_observer(Arc::downgrade(&obs));
        let t2 = a.add_observer(Arc::downgrade(&obs));
        assert_eq!(t1, t2);
        assert_eq!(a.observer_count(), 1);

        a.set(true);
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        a.del_observer(t1);
        assert_eq!(a.observer_count(), 0);

        {
            let and_v = VarBoolAndBool::new(a.clone(), b.clone());
            let or_v = VarBoolOrBool::new(a.clone(), b.clone());
            let not_v = VarNotBool::new(a.clone());
            assert_eq!(a.observer_count(), 3);
            assert_eq!(b.observer_count(), 2);
            assert!(!and_v.get());
            assert!(or_v.get());
            assert!(!not_v.get());
        }

        assert_eq!(a.observer_count(), 0);
        assert_eq!(b.observer_count(), 0);
    }

    #[test]
    fn nested_boolean_expression_tree() {
        let a = VarBoolImpl::with_value(true);
        let b = VarBoolImpl::with_value(true);
        let c = VarBoolImpl::with_value(false);

        let expr = VarBoolOrBool::new(
            VarNotBool::new(VarBoolAndBool::new(a.clone(), b.clone())),
            c.clone(),
        );
        assert!(!expr.get());

        b.set(false);
        assert!(expr.get());

        b.set(true);
        assert!(!expr.get());

        c.set(true);
        assert!(expr.get());
    }
}
