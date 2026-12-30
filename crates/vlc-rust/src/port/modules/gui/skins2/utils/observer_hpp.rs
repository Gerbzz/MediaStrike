//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/utils/observer.hpp`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/skins2/utils/observer.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (per upstream header)
//!
//! Provides the generic Observer pattern primitives (`Subject<S, Arg>` and
//! `Observer<S, Arg>`) used across VLC's skins2 interface utilities.

use std::fmt;
use std::marker::PhantomData;
use std::sync::{Arc, Mutex};

/// Shared, thread-safe handle to a trait-object observer registered with a [`Subject`].
///
/// Replaces raw `Observer<S, ARG>*` pointers in upstream `std::set<Observer<S, ARG>*>`.
pub type ObserverPtr<S, Arg = ()> = Arc<Mutex<dyn Observer<S, Arg> + Send>>;

/// Observer interface in the Observer design pattern.
///
/// Mirrors `template <class S, class ARG = void> class Observer` from
/// `modules/gui/skins2/utils/observer.hpp`.
pub trait Observer<S, Arg = ()> {
    /// Called when an observed [`Subject`] notifies its observers of a change.
    ///
    /// `arg` is `Some(&value)` when notified with an argument, or `None` when
    /// notified without an argument (`notify()` / `notify(NULL)` in C++).
    fn on_update(&mut self, subject: &Subject<S, Arg>, arg: Option<&Arg>);
}

/// Subject (observable) in the Observer design pattern.
///
/// Mirrors `template <class S, class ARG = void> class Subject` from
/// `modules/gui/skins2/utils/observer.hpp`.
///
/// Type parameter `S` acts as the subject identity tag (corresponding to the
/// CRTP-derived subject class in C++), and `Arg` is the optional notification
/// payload type (defaulting to `()`).
pub struct Subject<S, Arg = ()> {
    observers: Mutex<Vec<ObserverPtr<S, Arg>>>,
    _marker: PhantomData<fn() -> (S, Arg)>,
}

impl<S, Arg> Subject<S, Arg> {
    /// Creates a new [`Subject`] with no registered observers.
    pub fn new() -> Self {
        Self {
            observers: Mutex::new(Vec::new()),
            _marker: PhantomData,
        }
    }

    /// Removes all registered observers from this subject.
    ///
    /// Mirrors `Subject::clearObservers()` (kept under `#if 0` upstream).
    pub fn clear_observers(&self) {
        let mut guard = self.observers.lock().unwrap_or_else(|e| e.into_inner());
        guard.clear();
    }

    /// Returns the number of currently registered observers.
    pub fn observer_count(&self) -> usize {
        let guard = self.observers.lock().unwrap_or_else(|e| e.into_inner());
        guard.len()
    }

    /// Returns `true` if `observer` is currently registered with this subject.
    pub fn has_observer(&self, observer: &ObserverPtr<S, Arg>) -> bool {
        let guard = self.observers.lock().unwrap_or_else(|e| e.into_inner());
        guard.iter().any(|existing| Arc::ptr_eq(existing, observer))
    }

    /// Adds an observer to this subject, ignoring `None`.
    ///
    /// Adding the same observer more than once is a no-op (mirrors `std::set`
    /// deduplication in upstream `Subject::addObserver`).
    pub fn add_observer(&self, observer: Option<&ObserverPtr<S, Arg>>) {
        let Some(obs) = observer else {
            return;
        };
        let mut guard = self.observers.lock().unwrap_or_else(|e| e.into_inner());
        if !guard.iter().any(|existing| Arc::ptr_eq(existing, obs)) {
            guard.push(Arc::clone(obs));
        }
    }

    /// Ergonomic helper to register a concrete `Arc<Mutex<O>>` observer directly.
    pub fn add<O>(&self, observer: &Arc<Mutex<O>>)
    where
        O: Observer<S, Arg> + Send + 'static,
    {
        let ptr = Arc::clone(observer) as ObserverPtr<S, Arg>;
        self.add_observer(Some(&ptr));
    }

    /// Removes an observer from this subject, ignoring `None`.
    ///
    /// Removing an observer that is not registered (or removing twice) is a
    /// harmless no-op (mirrors upstream `Subject::delObserver`).
    pub fn del_observer(&self, observer: Option<&ObserverPtr<S, Arg>>) {
        let Some(obs) = observer else {
            return;
        };
        let mut guard = self.observers.lock().unwrap_or_else(|e| e.into_inner());
        guard.retain(|existing| !Arc::ptr_eq(existing, obs));
    }

    /// Ergonomic helper to unregister a concrete `Arc<Mutex<O>>` observer directly.
    pub fn remove<O>(&self, observer: &Arc<Mutex<O>>)
    where
        O: Observer<S, Arg> + Send + 'static,
    {
        let ptr = Arc::clone(observer) as ObserverPtr<S, Arg>;
        self.del_observer(Some(&ptr));
    }

    /// Notifies all currently registered observers with an optional argument.
    ///
    /// Mirrors `Subject::notify(ARG *arg)`. Snapshots the observer list before
    /// invoking [`Observer::on_update`] so observers may safely call
    /// [`Subject::add_observer`] or [`Subject::del_observer`] during callbacks
    /// without deadlocking or invalidating iteration.
    pub fn notify(&self, arg: Option<&Arg>) {
        let snapshot = {
            let guard = self.observers.lock().unwrap_or_else(|e| e.into_inner());
            guard.clone()
        };
        for observer in snapshot {
            let mut guard = observer.lock().unwrap_or_else(|e| e.into_inner());
            guard.on_update(self, arg);
        }
    }

    /// Notifies all registered observers with a concrete argument reference.
    pub fn notify_with(&self, arg: &Arg) {
        self.notify(Some(arg));
    }

    /// Notifies all registered observers without any argument (`None`).
    ///
    /// Mirrors the zero-argument overload `Subject::notify()`.
    pub fn notify_empty(&self) {
        self.notify(None);
    }
}

impl<S, Arg> Default for Subject<S, Arg> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S, Arg> fmt::Debug for Subject<S, Arg> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Subject")
            .field("observer_count", &self.observer_count())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct DummySubject;

    #[derive(Default)]
    struct RecordingObserver {
        received: Vec<Option<i32>>,
    }

    impl Observer<DummySubject, i32> for RecordingObserver {
        fn on_update(&mut self, _subject: &Subject<DummySubject, i32>, arg: Option<&i32>) {
            self.received.push(arg.copied());
        }
    }

    #[derive(Default)]
    struct VoidArgObserver {
        calls: usize,
        saw_none: bool,
    }

    impl Observer<DummySubject> for VoidArgObserver {
        fn on_update(&mut self, _subject: &Subject<DummySubject>, arg: Option<&()>) {
            self.calls += 1;
            self.saw_none = arg.is_none();
        }
    }

    struct SelfRemovingObserver {
        calls: usize,
        handle: Option<ObserverPtr<DummySubject, i32>>,
    }

    impl Observer<DummySubject, i32> for SelfRemovingObserver {
        fn on_update(&mut self, subject: &Subject<DummySubject, i32>, _arg: Option<&i32>) {
            self.calls += 1;
            subject.del_observer(self.handle.as_ref());
            self.handle = None;
        }
    }

    #[test]
    fn add_and_notify_with_argument() {
        let subject = Subject::<DummySubject, i32>::new();
        let obs = Arc::new(Mutex::new(RecordingObserver::default()));
        subject.add(&obs);

        subject.notify_with(&42);
        subject.notify(Some(&99));
        subject.notify_empty();

        let guard = obs.lock().unwrap();
        assert_eq!(guard.received, vec![Some(42), Some(99), None]);
    }

    #[test]
    fn default_void_arg_notify_empty() {
        let subject = Subject::<DummySubject>::default();
        let obs = Arc::new(Mutex::new(VoidArgObserver::default()));
        subject.add(&obs);

        subject.notify_empty();
        subject.notify(None);

        let guard = obs.lock().unwrap();
        assert_eq!(guard.calls, 2);
        assert!(guard.saw_none);
    }

    #[test]
    fn duplicate_add_and_none_ignored() {
        let subject = Subject::<DummySubject, i32>::new();
        subject.add_observer(None);
        assert_eq!(subject.observer_count(), 0);

        let obs = Arc::new(Mutex::new(RecordingObserver::default()));
        let ptr = Arc::clone(&obs) as ObserverPtr<DummySubject, i32>;
        subject.add_observer(Some(&ptr));
        subject.add_observer(Some(&ptr));
        subject.add(&obs);

        assert_eq!(subject.observer_count(), 1);
        assert!(subject.has_observer(&ptr));

        subject.notify_with(&7);
        assert_eq!(obs.lock().unwrap().received, vec![Some(7)]);
    }

    #[test]
    fn del_observer_idempotent_and_clear() {
        let subject = Subject::<DummySubject, i32>::new();
        let obs1 = Arc::new(Mutex::new(RecordingObserver::default()));
        let obs2 = Arc::new(Mutex::new(RecordingObserver::default()));

        subject.add(&obs1);
        subject.add(&obs2);
        assert_eq!(subject.observer_count(), 2);

        subject.del_observer(None);
        subject.remove(&obs1);
        subject.remove(&obs1);
        assert_eq!(subject.observer_count(), 1);

        subject.notify_with(&10);
        assert!(obs1.lock().unwrap().received.is_empty());
        assert_eq!(obs2.lock().unwrap().received, vec![Some(10)]);

        subject.clear_observers();
        assert_eq!(subject.observer_count(), 0);
        subject.notify_with(&20);
        assert_eq!(obs2.lock().unwrap().received, vec![Some(10)]);
    }

    #[test]
    fn reentrant_del_observer_in_callback_is_safe() {
        let subject = Subject::<DummySubject, i32>::new();
        let obs = Arc::new(Mutex::new(SelfRemovingObserver {
            calls: 0,
            handle: None,
        }));
        let ptr = Arc::clone(&obs) as ObserverPtr<DummySubject, i32>;
        obs.lock().unwrap().handle = Some(Arc::clone(&ptr));

        subject.add_observer(Some(&ptr));
        subject.notify_with(&1);
        assert_eq!(subject.observer_count(), 0);

        subject.notify_with(&2);
        assert_eq!(obs.lock().unwrap().calls, 1);
    }
}
