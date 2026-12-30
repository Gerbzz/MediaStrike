//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/singleton.hpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/qt/util/singleton.hpp`
//! - Copyright (C) 2009 VideoLAN (Hugo Beauzée-Luyssen)
//! - Upstream license: GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//!   distributed within MediaStrike's `vlc-rust` crate (`LGPL-2.1-or-later`).
//!
//! Provides thread-safe explicit-lifecycle global singletons (`Singleton<T>`) and
//! QML-exposed singletons with thread-affinity checks and C++/Rust ownership tracking
//! (`QmlSingleton<T, Foreign>`).

use std::collections::HashMap;
use std::marker::PhantomData;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, ThreadId};

use crate::prelude::*;

static NEXT_QML_OBJECT_ID: AtomicU64 = AtomicU64::new(1);

fn lock_unpoisoned<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Thread-safe explicit-lifecycle singleton container mirroring C++ `Singleton<T>`.
///
/// The instance is created explicitly via [`Singleton::create_instance`] (or
/// [`Singleton::create_instance_arc`]), retrieved via [`Singleton::get_instance`],
/// and destroyed via [`Singleton::kill_instance`].
///
/// Note: Like the C++ `Singleton(const Singleton<T>&) = delete`, `Singleton<T>` does not
/// implement `Copy` or `Clone`.
pub struct Singleton<T: ?Sized> {
    inner: Mutex<Option<Arc<T>>>,
}

impl<T: ?Sized> Default for Singleton<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: ?Sized> Singleton<T> {
    /// Creates an empty singleton slot (`m_instance = nullptr`).
    pub const fn new() -> Self {
        Self {
            inner: Mutex::new(None),
        }
    }

    /// Retrieves the active singleton instance, or `None` if it has not been created.
    pub fn get_instance(&self) -> Option<Arc<T>> {
        let guard = lock_unpoisoned(&self.inner);
        guard.as_ref().map(Arc::clone)
    }

    /// Returns `true` if a singleton instance is currently alive.
    pub fn is_instantiated(&self) -> bool {
        let guard = lock_unpoisoned(&self.inner);
        guard.is_some()
    }

    /// Stores an already-allocated `Arc<T>` as the singleton instance.
    ///
    /// Mirrors `assert(!m_instance)` by returning `Err(VlcError::InvalidArg)` if an
    /// instance already exists.
    pub fn create_instance_arc(&self, instance: Arc<T>) -> VlcResult<Arc<T>> {
        let mut guard = lock_unpoisoned(&self.inner);
        if guard.is_some() {
            return Err(VlcError::InvalidArg(
                "Singleton::create_instance called while an instance already exists".into(),
            ));
        }
        *guard = Some(Arc::clone(&instance));
        Ok(instance)
    }

    /// Destroys the singleton slot's reference (`m_instance = nullptr`).
    ///
    /// Returns `true` if an instance existed and was cleared, or `false` if already empty.
    /// The removed `Arc<T>` is dropped outside the mutex lock to avoid re-entrant deadlocks
    /// if `Drop` queries [`Singleton::get_instance`].
    pub fn kill_instance(&self) -> bool {
        let old = {
            let mut guard = lock_unpoisoned(&self.inner);
            guard.take()
        };
        let existed = old.is_some();
        drop(old);
        existed
    }
}

impl<T> Singleton<T> {
    /// Instantiates the singleton with `value`.
    ///
    /// Fails with [`VlcError::InvalidArg`] if an instance already exists.
    pub fn create_instance(&self, value: T) -> VlcResult<Arc<T>> {
        self.create_instance_with(|| value)
    }

    /// Instantiates the singleton lazily using `factory` while holding the singleton lock.
    ///
    /// Fails with [`VlcError::InvalidArg`] if an instance already exists before `factory`
    /// is invoked.
    pub fn create_instance_with<F>(&self, factory: F) -> VlcResult<Arc<T>>
    where
        F: FnOnce() -> T,
    {
        let mut guard = lock_unpoisoned(&self.inner);
        if guard.is_some() {
            return Err(VlcError::InvalidArg(
                "Singleton::create_instance called while an instance already exists".into(),
            ));
        }
        let instance = Arc::new(factory());
        *guard = Some(Arc::clone(&instance));
        Ok(instance)
    }
}

/// Trait providing static `T::create_instance`, `T::get_instance`, and `T::kill_instance`
/// ergonomics matching `class T : public Singleton<T>`.
pub trait SingletonInstance: Send + Sync + 'static {
    /// Returns the static [`Singleton`] backing this type.
    fn singleton() -> &'static Singleton<Self>;

    /// Retrieves the global instance if created.
    fn get_instance() -> Option<Arc<Self>> {
        Self::singleton().get_instance()
    }

    /// Creates the global instance from `value`.
    fn create_instance(value: Self) -> VlcResult<Arc<Self>>
    where
        Self: Sized,
    {
        Self::singleton().create_instance(value)
    }

    /// Creates the global instance using `factory`.
    fn create_instance_with<F>(factory: F) -> VlcResult<Arc<Self>>
    where
        Self: Sized,
        F: FnOnce() -> Self,
    {
        Self::singleton().create_instance_with(factory)
    }

    /// Destroys the global instance reference.
    fn kill_instance() -> bool {
        Self::singleton().kill_instance()
    }
}

/// Object ownership policy matching `QJSEngine::ObjectOwnership`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ObjectOwnership {
    /// Native C++/Rust ownership (`QJSEngine::CppOwnership`); the QML/JS engine must not delete it.
    CppOwnership,
    /// Engine-managed ownership (`QJSEngine::JavaScriptOwnership`).
    #[default]
    JavaScriptOwnership,
}

/// Lightweight handle representing `QQmlEngine` passed to [`QmlSingleton::create`].
#[derive(Debug, Clone)]
pub struct QmlEngine {
    thread_id: ThreadId,
}

impl Default for QmlEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl QmlEngine {
    /// Creates a `QmlEngine` bound to the calling thread.
    pub fn new() -> Self {
        Self {
            thread_id: thread::current().id(),
        }
    }

    /// Returns the thread affinity of this engine.
    pub fn thread_id(&self) -> ThreadId {
        self.thread_id
    }
}

/// Lightweight handle representing `QJSEngine` with thread affinity and object ownership tracking.
#[derive(Debug, Clone)]
pub struct JsEngine {
    thread_id: ThreadId,
    ownership: HashMap<u64, ObjectOwnership>,
}

impl Default for JsEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl JsEngine {
    /// Creates a `JsEngine` bound to the calling thread.
    pub fn new() -> Self {
        Self {
            thread_id: thread::current().id(),
            ownership: HashMap::new(),
        }
    }

    /// Returns the thread affinity of this engine (`QJSEngine::thread()`).
    pub fn thread_id(&self) -> ThreadId {
        self.thread_id
    }

    /// Assigns ownership for an exposed object (`QJSEngine::setObjectOwnership`).
    pub fn set_object_ownership(&mut self, object_id: u64, ownership: ObjectOwnership) {
        self.ownership.insert(object_id, ownership);
    }

    /// Returns the recorded ownership policy for `object_id`, if registered.
    pub fn object_ownership(&self, object_id: u64) -> Option<ObjectOwnership> {
        self.ownership.get(&object_id).copied()
    }
}

struct QmlSingletonEntry<Foreign: ?Sized> {
    instance: Arc<Foreign>,
    thread_id: ThreadId,
    object_id: u64,
}

/// Thread-safe global singleton exposed to QML, mirroring `QMLSingleton<T, Foreign = T>`.
///
/// The instance must be created via [`QmlSingleton::create_instance`] before a QML engine
/// calls [`QmlSingleton::create`], must live on the same thread as the `JsEngine`, and is
/// explicitly marked with [`ObjectOwnership::CppOwnership`] so the QML engine never takes
/// ownership or deletes it.
///
/// When `Foreign` differs from `T`, `T` acts as the QML registration wrapper/gadget type
/// exposing a global `Foreign` target instance.
pub struct QmlSingleton<T: ?Sized, Foreign: ?Sized = T> {
    _marker: PhantomData<fn() -> T>,
    inner: Mutex<Option<QmlSingletonEntry<Foreign>>>,
}

impl<T: ?Sized, Foreign: ?Sized> Default for QmlSingleton<T, Foreign> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: ?Sized, Foreign: ?Sized> QmlSingleton<T, Foreign> {
    /// Creates an empty QML singleton slot (`s_instance = nullptr`).
    pub const fn new() -> Self {
        Self {
            _marker: PhantomData,
            inner: Mutex::new(None),
        }
    }

    /// Method invoked by the QML engine to retrieve the singleton (`QMLSingleton::create`).
    ///
    /// Enforces the upstream preconditions:
    /// 1. The instance already exists (`Err(VlcError::NoObj)` otherwise).
    /// 2. `js_engine.thread_id()` matches the instance's affinity thread
    ///    (`Err(VlcError::InvalidArg)` otherwise).
    /// 3. Sets [`ObjectOwnership::CppOwnership`] on `js_engine` for the instance.
    pub fn create(
        &self,
        _qml_engine: &mut QmlEngine,
        js_engine: &mut JsEngine,
    ) -> VlcResult<Arc<Foreign>> {
        let guard = lock_unpoisoned(&self.inner);
        let entry = guard.as_ref().ok_or(VlcError::NoObj)?;

        if js_engine.thread_id() != entry.thread_id {
            return Err(VlcError::InvalidArg(
                "QMLSingleton::create engine thread affinity mismatch".into(),
            ));
        }

        js_engine.set_object_ownership(entry.object_id, ObjectOwnership::CppOwnership);
        Ok(Arc::clone(&entry.instance))
    }

    /// Retrieves the singleton instance from Rust/C++ (`QMLSingleton::getInstance`),
    /// returning `None` if it has not been created.
    pub fn get_instance(&self) -> Option<Arc<Foreign>> {
        let guard = lock_unpoisoned(&self.inner);
        guard.as_ref().map(|entry| Arc::clone(&entry.instance))
    }

    /// Returns the thread affinity of the currently instantiated singleton, if any.
    pub fn instance_thread_id(&self) -> Option<ThreadId> {
        let guard = lock_unpoisoned(&self.inner);
        guard.as_ref().map(|entry| entry.thread_id)
    }

    /// Returns the unique object ID used when registering ownership on [`JsEngine`].
    pub fn instance_object_id(&self) -> Option<u64> {
        let guard = lock_unpoisoned(&self.inner);
        guard.as_ref().map(|entry| entry.object_id)
    }

    /// Stores a pre-allocated `Arc<Foreign>` bound to the current thread.
    ///
    /// Fails with [`VlcError::InvalidArg`] if an instance already exists.
    pub fn create_instance_arc(&self, instance: Arc<Foreign>) -> VlcResult<Arc<Foreign>> {
        let mut guard = lock_unpoisoned(&self.inner);
        if guard.is_some() {
            return Err(VlcError::InvalidArg(
                "QMLSingleton::create_instance called while an instance already exists".into(),
            ));
        }
        let object_id = NEXT_QML_OBJECT_ID.fetch_add(1, Ordering::Relaxed);
        *guard = Some(QmlSingletonEntry {
            instance: Arc::clone(&instance),
            thread_id: thread::current().id(),
            object_id,
        });
        Ok(instance)
    }

    /// Destroys the singleton slot's reference (`s_instance = nullptr`).
    ///
    /// Drops the underlying `Arc<Foreign>` outside the mutex lock.
    pub fn kill_instance(&self) -> bool {
        let old = {
            let mut guard = lock_unpoisoned(&self.inner);
            guard.take()
        };
        let existed = old.is_some();
        drop(old);
        existed
    }
}

impl<T: ?Sized, Foreign> QmlSingleton<T, Foreign> {
    /// Instantiates the QML singleton with `value`, bound to the calling thread.
    ///
    /// Must be called once before the QML engine requests the singleton via
    /// [`QmlSingleton::create`].
    pub fn create_instance(&self, value: Foreign) -> VlcResult<Arc<Foreign>> {
        self.create_instance_with(|| value)
    }

    /// Instantiates the QML singleton lazily using `factory`, bound to the calling thread.
    pub fn create_instance_with<F>(&self, factory: F) -> VlcResult<Arc<Foreign>>
    where
        F: FnOnce() -> Foreign,
    {
        let mut guard = lock_unpoisoned(&self.inner);
        if guard.is_some() {
            return Err(VlcError::InvalidArg(
                "QMLSingleton::create_instance called while an instance already exists".into(),
            ));
        }
        let instance = Arc::new(factory());
        let object_id = NEXT_QML_OBJECT_ID.fetch_add(1, Ordering::Relaxed);
        *guard = Some(QmlSingletonEntry {
            instance: Arc::clone(&instance),
            thread_id: thread::current().id(),
            object_id,
        });
        Ok(instance)
    }
}

/// Trait providing static `T::create`, `T::create_instance`, `T::get_instance`, and
/// `T::kill_instance` ergonomics matching `class T : public QMLSingleton<T, Foreign>`.
pub trait QmlSingletonInstance: Sized + 'static {
    /// Target singleton type (`Foreign = Self` in the non-foreign case).
    type Foreign: Send + Sync + ?Sized + 'static;

    /// Returns the static [`QmlSingleton`] backing this registration.
    fn qml_singleton() -> &'static QmlSingleton<Self, Self::Foreign>;

    /// QML engine callback retrieving the singleton and enforcing thread affinity + `CppOwnership`.
    fn create(qml_engine: &mut QmlEngine, js_engine: &mut JsEngine) -> VlcResult<Arc<Self::Foreign>> {
        Self::qml_singleton().create(qml_engine, js_engine)
    }

    /// Creates the QML singleton instance before the engine starts.
    fn create_instance(value: Self::Foreign) -> VlcResult<Arc<Self::Foreign>>
    where
        Self::Foreign: Sized,
    {
        Self::qml_singleton().create_instance(value)
    }

    /// Creates the QML singleton instance lazily using `factory`.
    fn create_instance_with<F>(factory: F) -> VlcResult<Arc<Self::Foreign>>
    where
        Self::Foreign: Sized,
        F: FnOnce() -> Self::Foreign,
    {
        Self::qml_singleton().create_instance_with(factory)
    }

    /// Retrieves the QML singleton instance if created.
    fn get_instance() -> Option<Arc<Self::Foreign>> {
        Self::qml_singleton().get_instance()
    }

    /// Destroys the QML singleton instance after engine teardown.
    fn kill_instance() -> bool {
        Self::qml_singleton().kill_instance()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    #[derive(Debug, PartialEq, Eq)]
    struct TestService {
        id: u32,
        name: String,
    }

    #[test]
    fn singleton_lifecycle_create_get_duplicate_and_kill() {
        let cell: Singleton<TestService> = Singleton::new();
        assert!(cell.get_instance().is_none());
        assert!(!cell.is_instantiated());
        assert!(!cell.kill_instance());

        let created = cell
            .create_instance(TestService {
                id: 42,
                name: "qt_ctx".into(),
            })
            .expect("first create_instance must succeed");
        assert!(cell.is_instantiated());

        let fetched = cell.get_instance().expect("get_instance should return Some");
        assert!(Arc::ptr_eq(&created, &fetched));
        assert_eq!(fetched.id, 42);

        let dup_err = cell
            .create_instance(TestService {
                id: 99,
                name: "dup".into(),
            })
            .expect_err("duplicate create_instance must fail");
        assert!(matches!(dup_err, VlcError::InvalidArg(_)));

        drop(created);
        drop(fetched);
        assert!(cell.kill_instance());
        assert!(cell.get_instance().is_none());
        assert!(!cell.kill_instance());

        let recreated = cell
            .create_instance(TestService {
                id: 7,
                name: "reborn".into(),
            })
            .expect("re-creation after kill_instance must succeed");
        assert_eq!(recreated.id, 7);
    }

    struct ReentrantDropService {
        dropped: Arc<AtomicBool>,
    }

    impl Drop for ReentrantDropService {
        fn drop(&mut self) {
            // Verify kill_instance drops outside the mutex so querying get_instance does not deadlock.
            assert!(ReentrantDropService::get_instance().is_none());
            self.dropped.store(true, Ordering::SeqCst);
        }
    }

    impl SingletonInstance for ReentrantDropService {
        fn singleton() -> &'static Singleton<Self> {
            static SLOT: Singleton<ReentrantDropService> = Singleton::new();
            &SLOT
        }
    }

    #[test]
    fn singleton_trait_drops_outside_lock_without_deadlock() {
        let dropped = Arc::new(AtomicBool::new(false));
        let inst = ReentrantDropService::create_instance(ReentrantDropService {
            dropped: Arc::clone(&dropped),
        })
        .expect("create_instance must succeed");
        assert!(ReentrantDropService::get_instance().is_some());
        drop(inst);

        assert!(ReentrantDropService::kill_instance());
        assert!(dropped.load(Ordering::SeqCst));
        assert!(ReentrantDropService::get_instance().is_none());
    }

    struct ForeignWrapper;

    #[derive(Debug, PartialEq, Eq)]
    struct ForeignBackend {
        tag: &'static str,
    }

    impl QmlSingletonInstance for ForeignWrapper {
        type Foreign = ForeignBackend;

        fn qml_singleton() -> &'static QmlSingleton<Self, Self::Foreign> {
            static SLOT: QmlSingleton<ForeignWrapper, ForeignBackend> = QmlSingleton::new();
            &SLOT
        }
    }

    #[test]
    fn qml_singleton_create_checks_existence_and_cpp_ownership() {
        let mut qml = QmlEngine::new();
        let mut js = JsEngine::new();

        let missing = ForeignWrapper::create(&mut qml, &mut js)
            .expect_err("create before create_instance must fail");
        assert_eq!(missing, VlcError::NoObj);

        let created = ForeignWrapper::create_instance(ForeignBackend { tag: "main_ctx" })
            .expect("create_instance must succeed");
        let obj_id = ForeignWrapper::qml_singleton()
            .instance_object_id()
            .expect("object id should exist");

        let from_qml = ForeignWrapper::create(&mut qml, &mut js)
            .expect("create on matching thread must succeed");
        assert!(Arc::ptr_eq(&created, &from_qml));
        assert_eq!(js.object_ownership(obj_id), Some(ObjectOwnership::CppOwnership));

        drop(created);
        drop(from_qml);
        assert!(ForeignWrapper::kill_instance());
        assert!(ForeignWrapper::get_instance().is_none());
    }

    #[test]
    fn qml_singleton_enforces_thread_affinity() {
        static QML_SLOT: QmlSingleton<TestService> = QmlSingleton::new();

        let _inst = QML_SLOT
            .create_instance(TestService {
                id: 1,
                name: "ui_thread".into(),
            })
            .expect("create_instance must succeed");

        let handle = thread::spawn(|| {
            let mut qml = QmlEngine::new();
            let mut js = JsEngine::new();
            QML_SLOT.create(&mut qml, &mut js)
        });

        let result = handle.join().expect("worker thread must not panic");
        assert!(matches!(result, Err(VlcError::InvalidArg(_))));

        assert!(QML_SLOT.kill_instance());
    }
}
