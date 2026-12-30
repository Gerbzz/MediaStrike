//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/tests/VLCAppKitMockingTestCase.m`
//! (and its interface `VLCAppKitMockingTestCase.h`).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/tests/VLCAppKitMockingTestCase.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (and compatible with VLC's LGPL-2.1-or-later / GPL-2.0-or-later licensing)
//!
//! Provides an isolated macOS AppKit-style test fixture with:
//! - Main-thread enforcement (`UI tests must run on the AppKit thread`)
//! - Isolated in-memory user defaults (`TestDefaults` / `VLCMacOSXTestDefaults`)
//! - Scoped instance & class method replacement (`replace_instance_method` /
//!   `replace_class_method`) with guaranteed LIFO restoration on `tear_down`
//! - Non-mutating subclass method overrides (replacing an inherited method on a
//!   subclass never modifies its superclass)
//! - Main-queue draining (`drain_main_queue`) with bounded timeout

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, ThreadId};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Timeout in seconds used by [`VlcAppKitMockingTestCase::drain_main_queue`],
/// matching upstream `[self waitForExpectations:@[drained] timeout:5.]`.
pub const MAIN_QUEUE_DRAIN_TIMEOUT_SECS: u64 = 5;

/// Equivalent main-queue drain timeout expressed in [`VlcTick`] units.
pub const MAIN_QUEUE_DRAIN_TIMEOUT: VlcTick = vlc_tick_from_sec(MAIN_QUEUE_DRAIN_TIMEOUT_SECS as i64);

/// Upstream assertion message when `setUp` is invoked off the AppKit main thread.
pub const ERR_NOT_MAIN_THREAD: &str = "UI tests must run on the AppKit thread";

/// Default Objective-C class name for user preferences.
pub const CLASS_NS_USER_DEFAULTS: &str = "NSUserDefaults";

/// Default Objective-C selector for shared user preferences.
pub const SEL_STANDARD_USER_DEFAULTS: &str = "standardUserDefaults";

/// Default Objective-C class name for the AppKit application singleton.
pub const CLASS_NS_APPLICATION: &str = "NSApplication";

static NEXT_DEFAULTS_ID: AtomicU64 = AtomicU64::new(1);

/// Distinguishes instance methods (`-`) from class methods (`+`), mirroring
/// Objective-C `class_getInstanceMethod(cls, sel)` vs `object_getClass(cls)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MethodScope {
    Instance,
    Class,
}

/// Unique key identifying a method slot on a specific class.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct MethodKey {
    pub class_name: String,
    pub scope: MethodScope,
    pub selector: String,
}

impl MethodKey {
    pub fn new(
        class_name: impl Into<String>,
        scope: MethodScope,
        selector: impl Into<String>,
    ) -> Self {
        Self {
            class_name: class_name.into(),
            scope,
            selector: selector.into(),
        }
    }
}

/// Safe callable representation of an Objective-C `IMP` / block replacement.
pub type MethodImp = Arc<dyn Fn(&[VlcValue]) -> VlcResult<VlcValue> + Send + Sync>;

/// Stored method implementation and type encoding string.
#[derive(Clone)]
pub struct MethodEntry {
    pub imp: MethodImp,
    pub encoding: String,
}

impl std::fmt::Debug for MethodEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MethodEntry")
            .field("encoding", &self.encoding)
            .finish_non_exhaustive()
    }
}

/// Isolated in-memory preferences store mirroring `VLCMacOSXTestDefaults`.
#[derive(Debug, Clone)]
pub struct TestDefaults {
    id: u64,
    values: HashMap<String, VlcValue>,
}

impl Default for TestDefaults {
    fn default() -> Self {
        Self::new()
    }
}

impl TestDefaults {
    /// Creates a fresh, empty in-memory defaults store with a unique instance ID.
    pub fn new() -> Self {
        Self {
            id: NEXT_DEFAULTS_ID.fetch_add(1, Ordering::Relaxed),
            values: HashMap::new(),
        }
    }

    /// Unique identifier for this isolated defaults instance.
    pub const fn id(&self) -> u64 {
        self.id
    }

    pub fn set(&mut self, key: impl Into<String>, value: VlcValue) {
        self.values.insert(key.into(), value);
    }

    pub fn set_bool(&mut self, key: impl Into<String>, value: bool) {
        self.set(key, VlcValue::Bool(value));
    }

    pub fn set_int(&mut self, key: impl Into<String>, value: i64) {
        self.set(key, VlcValue::Int(value));
    }

    pub fn set_float(&mut self, key: impl Into<String>, value: f32) {
        self.set(key, VlcValue::Float(value));
    }

    pub fn set_string(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.set(key, VlcValue::String(value.into()));
    }

    pub fn get(&self, key: &str) -> Option<&VlcValue> {
        self.values.get(key)
    }

    pub fn bool_for_key(&self, key: &str) -> bool {
        match self.values.get(key) {
            Some(VlcValue::Bool(b)) => *b,
            Some(VlcValue::Int(i)) => *i != 0,
            _ => false,
        }
    }

    pub fn int_for_key(&self, key: &str) -> i64 {
        match self.values.get(key) {
            Some(VlcValue::Int(i)) => *i,
            Some(VlcValue::Bool(b)) => i64::from(*b),
            _ => 0,
        }
    }

    pub fn float_for_key(&self, key: &str) -> f32 {
        match self.values.get(key) {
            Some(VlcValue::Float(v)) => *v,
            Some(VlcValue::Int(i)) => *i as f32,
            _ => 0.0,
        }
    }

    pub fn string_for_key(&self, key: &str) -> Option<&str> {
        match self.values.get(key) {
            Some(VlcValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn remove(&mut self, key: &str) -> Option<VlcValue> {
        self.values.remove(key)
    }

    pub fn clear(&mut self) {
        self.values.clear();
    }

    pub fn len(&self) -> usize {
        self.values.len()
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
}

/// Safe, deterministic model of the Objective-C runtime class/method table.
///
/// Supports class inheritance and per-class method replacement (`class_replaceMethod`)
/// so overriding an inherited method on a subclass never mutates its superclass.
#[derive(Debug, Default)]
pub struct MethodRegistry {
    superclasses: HashMap<String, Option<String>>,
    methods: HashMap<MethodKey, MethodEntry>,
}

impl MethodRegistry {
    /// Creates an empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a registry pre-populated with standard AppKit/Foundation entries
    /// required by `VLCAppKitMockingTestCase::set_up`.
    pub fn with_appkit_defaults() -> Self {
        let mut reg = Self::new();
        reg.register_class("NSObject", None);
        reg.register_class(CLASS_NS_USER_DEFAULTS, Some("NSObject"));
        reg.register_class(CLASS_NS_APPLICATION, Some("NSObject"));

        reg.register_method(
            CLASS_NS_USER_DEFAULTS,
            MethodScope::Class,
            SEL_STANDARD_USER_DEFAULTS,
            "@@:",
            Arc::new(|_| Ok(VlcValue::Int(0))),
        );
        reg.register_method(
            CLASS_NS_APPLICATION,
            MethodScope::Class,
            "sharedApplication",
            "@@:",
            Arc::new(|_| Ok(VlcValue::Bool(true))),
        );
        reg
    }

    /// Registers a class and its optional superclass.
    pub fn register_class(&mut self, class_name: impl Into<String>, superclass: Option<&str>) {
        self.superclasses
            .insert(class_name.into(), superclass.map(str::to_string));
    }

    /// Registers (or overwrites) a method directly on `class_name`.
    pub fn register_method(
        &mut self,
        class_name: impl Into<String>,
        scope: MethodScope,
        selector: impl Into<String>,
        encoding: impl Into<String>,
        imp: MethodImp,
    ) {
        let class_name = class_name.into();
        self.superclasses.entry(class_name.clone()).or_insert(None);
        let key = MethodKey::new(class_name, scope, selector);
        self.methods.insert(
            key,
            MethodEntry {
                imp,
                encoding: encoding.into(),
            },
        );
    }

    /// Looks up a method on `class_name`, walking the superclass chain if not
    /// directly defined on `class_name`.
    pub fn lookup_method(
        &self,
        class_name: &str,
        scope: MethodScope,
        selector: &str,
    ) -> Option<&MethodEntry> {
        let mut current = Some(class_name);
        let mut visited = 0usize;
        let limit = self.superclasses.len().saturating_add(1);

        while let Some(cls) = current {
            if visited > limit {
                break;
            }
            visited += 1;
            let key = MethodKey::new(cls, scope, selector);
            if let Some(entry) = self.methods.get(&key) {
                return Some(entry);
            }
            current = self
                .superclasses
                .get(cls)
                .and_then(|parent| parent.as_deref());
        }
        None
    }

    /// Invokes a resolved method on `class_name`.
    pub fn invoke(
        &self,
        class_name: &str,
        scope: MethodScope,
        selector: &str,
        args: &[VlcValue],
    ) -> VlcResult<VlcValue> {
        let entry = self
            .lookup_method(class_name, scope, selector)
            .ok_or_else(|| {
                VlcError::NotFound(format!("Missing method {selector} on {class_name}"))
            })?;
        (entry.imp)(args)
    }

    /// Replaces `selector` directly on `class_name` (leaving any superclass
    /// intact) and returns `(previous_direct_entry, resolved_encoding)`.
    ///
    /// Fails with [`VlcError::NotFound`] if neither `class_name` nor any
    /// superclass defines `selector`.
    fn replace_direct(
        &mut self,
        class_name: &str,
        scope: MethodScope,
        selector: &str,
        replacement: MethodImp,
    ) -> VlcResult<Option<MethodEntry>> {
        let resolved_encoding = self
            .lookup_method(class_name, scope, selector)
            .map(|entry| entry.encoding.clone())
            .ok_or_else(|| {
                VlcError::NotFound(format!("Missing method {selector} on {class_name}"))
            })?;

        let key = MethodKey::new(class_name, scope, selector);
        let previous_own = self.methods.insert(
            key,
            MethodEntry {
                imp: replacement,
                encoding: resolved_encoding,
            },
        );
        Ok(previous_own)
    }

    /// Restores a class's direct method slot to its previous state (removing an
    /// added subclass override if `previous_own` is `None`).
    fn restore_direct(
        &mut self,
        class_name: &str,
        scope: MethodScope,
        selector: &str,
        previous_own: Option<MethodEntry>,
    ) {
        let key = MethodKey::new(class_name, scope, selector);
        match previous_own {
            Some(entry) => {
                self.methods.insert(key, entry);
            }
            None => {
                self.methods.remove(&key);
            }
        }
    }
}

/// Deterministic in-memory model of `dispatch_get_main_queue()`.
#[derive(Default)]
pub struct MainQueue {
    tasks: Mutex<VecDeque<Box<dyn FnOnce() + Send>>>,
}

impl std::fmt::Debug for MainQueue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let pending = self.tasks.lock().map(|q| q.len()).unwrap_or(0);
        f.debug_struct("MainQueue")
            .field("pending", &pending)
            .finish()
    }
}

impl MainQueue {
    pub fn new() -> Self {
        Self::default()
    }

    /// Enqueues a task onto the main queue (`dispatch_async(dispatch_get_main_queue(), ...)`).
    pub fn dispatch_async<F>(&self, task: F) -> VlcResult<()>
    where
        F: FnOnce() + Send + 'static,
    {
        let mut guard = self
            .tasks
            .lock()
            .map_err(|_| VlcError::Generic("main queue lock poisoned".into()))?;
        guard.push_back(Box::new(task));
        Ok(())
    }

    /// Returns the number of currently queued tasks.
    pub fn pending_count(&self) -> usize {
        self.tasks.lock().map(|q| q.len()).unwrap_or(0)
    }

    /// Drains all currently pending tasks and fulfills a final barrier task,
    /// enforcing `timeout`. Returns the number of user tasks executed (excluding
    /// the internal drain barrier).
    pub fn drain_with_timeout(&self, timeout: Duration) -> VlcResult<usize> {
        let drained = Arc::new(AtomicBool::new(false));
        let drained_flag = Arc::clone(&drained);
        self.dispatch_async(move || {
            drained_flag.store(true, Ordering::Release);
        })?;

        let deadline = Instant::now() + timeout;
        let mut executed = 0usize;

        while !drained.load(Ordering::Acquire) {
            if Instant::now() > deadline {
                return Err(VlcError::Timeout);
            }
            let next_task = {
                let mut guard = self
                    .tasks
                    .lock()
                    .map_err(|_| VlcError::Generic("main queue lock poisoned".into()))?;
                guard.pop_front()
            };
            match next_task {
                Some(task) => {
                    task();
                    if !drained.load(Ordering::Acquire) {
                        executed += 1;
                    }
                }
                None => break,
            }
        }

        if !drained.load(Ordering::Acquire) {
            return Err(VlcError::Timeout);
        }

        Ok(executed)
    }
}

type Restoration = Box<dyn FnOnce(&mut MethodRegistry) + Send>;

/// AppKit test fixture with isolated in-memory defaults and scoped method mocks,
/// porting `VLCAppKitMockingTestCase`.
pub struct VlcAppKitMockingTestCase {
    continue_after_failure: bool,
    app_initialized: bool,
    is_set_up: bool,
    expected_main_thread: ThreadId,
    defaults: Option<Arc<Mutex<TestDefaults>>>,
    runtime: Arc<Mutex<MethodRegistry>>,
    main_queue: Arc<MainQueue>,
    restorations: Vec<Restoration>,
}

impl Default for VlcAppKitMockingTestCase {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcAppKitMockingTestCase {
    /// Creates a new fixture bound to the calling thread as the AppKit main thread,
    /// using a fresh [`MethodRegistry::with_appkit_defaults`] runtime.
    pub fn new() -> Self {
        Self::with_runtime(Arc::new(Mutex::new(MethodRegistry::with_appkit_defaults())))
    }

    /// Creates a new fixture sharing the provided [`MethodRegistry`] runtime and
    /// bound to the calling thread as the AppKit main thread.
    pub fn with_runtime(runtime: Arc<Mutex<MethodRegistry>>) -> Self {
        Self {
            continue_after_failure: true,
            app_initialized: false,
            is_set_up: false,
            expected_main_thread: thread::current().id(),
            defaults: None,
            runtime,
            main_queue: Arc::new(MainQueue::new()),
            restorations: Vec::new(),
        }
    }

    /// Overrides which thread is considered the AppKit main thread (useful for
    /// deterministic testing of off-main-thread `set_up` rejection).
    pub fn set_expected_main_thread(&mut self, thread_id: ThreadId) {
        self.expected_main_thread = thread_id;
    }

    pub fn continue_after_failure(&self) -> bool {
        self.continue_after_failure
    }

    pub fn is_app_initialized(&self) -> bool {
        self.app_initialized
    }

    pub fn is_set_up(&self) -> bool {
        self.is_set_up
    }

    /// Returns a handle to the isolated [`TestDefaults`] for this test case.
    pub fn defaults(&self) -> VlcResult<Arc<Mutex<TestDefaults>>> {
        self.defaults
            .clone()
            .ok_or_else(|| VlcError::NoObj)
    }

    /// Returns a handle to the fixture's [`MethodRegistry`].
    pub fn runtime(&self) -> Arc<Mutex<MethodRegistry>> {
        Arc::clone(&self.runtime)
    }

    /// Returns a handle to the fixture's [`MainQueue`].
    pub fn main_queue(&self) -> Arc<MainQueue> {
        Arc::clone(&self.main_queue)
    }

    /// Mirrors `-[VLCAppKitMockingTestCase setUp]`.
    ///
    /// - Sets `continue_after_failure = false`
    /// - Verifies execution on the AppKit main thread
    /// - Initializes shared application state (`[NSApplication sharedApplication]`)
    /// - Allocates isolated [`TestDefaults`]
    /// - Replaces `+[NSUserDefaults standardUserDefaults]` to return the
    ///   isolated defaults identifier (`VlcValue::Int(defaults_id as i64)`)
    pub fn set_up(&mut self) -> VlcResult<()> {
        self.continue_after_failure = false;

        if thread::current().id() != self.expected_main_thread {
            return Err(VlcError::InvalidArg(ERR_NOT_MAIN_THREAD.to_string()));
        }

        // [NSApplication sharedApplication]
        let _ = self.invoke_class_method(CLASS_NS_APPLICATION, "sharedApplication", &[]);
        self.app_initialized = true;
        self.restorations.clear();

        let defaults = Arc::new(Mutex::new(TestDefaults::new()));
        let defaults_id = defaults
            .lock()
            .map_err(|_| VlcError::Generic("defaults lock poisoned".into()))?
            .id();
        self.defaults = Some(defaults);

        self.replace_class_method(
            CLASS_NS_USER_DEFAULTS,
            SEL_STANDARD_USER_DEFAULTS,
            Arc::new(move |_| Ok(VlcValue::Int(defaults_id as i64))),
        )?;

        self.is_set_up = true;
        Ok(())
    }

    /// Mirrors `-[VLCAppKitMockingTestCase tearDown]`.
    ///
    /// Executes all recorded method restorations in reverse (LIFO) order, clears
    /// the restoration stack, and releases `defaults`.
    pub fn tear_down(&mut self) {
        if let Ok(mut reg) = self.runtime.lock() {
            while let Some(restore) = self.restorations.pop() {
                restore(&mut reg);
            }
        } else {
            self.restorations.clear();
        }
        self.defaults = None;
        self.is_set_up = false;
    }

    /// Mirrors `-[VLCAppKitMockingTestCase drainMainQueue]`.
    ///
    /// Enqueues a completion expectation onto the main queue and drains pending
    /// updates within [`MAIN_QUEUE_DRAIN_TIMEOUT_SECS`].
    pub fn drain_main_queue(&self) -> VlcResult<usize> {
        self.main_queue
            .drain_with_timeout(Duration::from_secs(MAIN_QUEUE_DRAIN_TIMEOUT_SECS))
    }

    /// Mirrors `-[VLCAppKitMockingTestCase replaceInstanceMethod:onClass:withBlock:]`.
    ///
    /// Replaces `selector` directly on `class_name` even if inherited from a
    /// superclass, and pushes a restoration closure that restores the prior state
    /// during [`tear_down`](Self::tear_down).
    pub fn replace_instance_method(
        &mut self,
        class_name: &str,
        selector: &str,
        replacement: MethodImp,
    ) -> VlcResult<()> {
        self.replace_method(class_name, MethodScope::Instance, selector, replacement)
    }

    /// Mirrors `-[VLCAppKitMockingTestCase replaceClassMethod:onClass:withBlock:]`.
    pub fn replace_class_method(
        &mut self,
        class_name: &str,
        selector: &str,
        replacement: MethodImp,
    ) -> VlcResult<()> {
        self.replace_method(class_name, MethodScope::Class, selector, replacement)
    }

    fn replace_method(
        &mut self,
        class_name: &str,
        scope: MethodScope,
        selector: &str,
        replacement: MethodImp,
    ) -> VlcResult<()> {
        let previous_own = {
            let mut reg = self
                .runtime
                .lock()
                .map_err(|_| VlcError::Generic("runtime lock poisoned".into()))?;
            reg.replace_direct(class_name, scope, selector, replacement)?
        };

        let cls = class_name.to_string();
        let sel = selector.to_string();
        self.restorations.push(Box::new(move |reg| {
            reg.restore_direct(&cls, scope, &sel, previous_own);
        }));

        Ok(())
    }

    /// Invokes an instance method through the fixture's runtime registry.
    pub fn invoke_instance_method(
        &self,
        class_name: &str,
        selector: &str,
        args: &[VlcValue],
    ) -> VlcResult<VlcValue> {
        let reg = self
            .runtime
            .lock()
            .map_err(|_| VlcError::Generic("runtime lock poisoned".into()))?;
        reg.invoke(class_name, MethodScope::Instance, selector, args)
    }

    /// Invokes a class method through the fixture's runtime registry.
    pub fn invoke_class_method(
        &self,
        class_name: &str,
        selector: &str,
        args: &[VlcValue],
    ) -> VlcResult<VlcValue> {
        let reg = self
            .runtime
            .lock()
            .map_err(|_| VlcError::Generic("runtime lock poisoned".into()))?;
        reg.invoke(class_name, MethodScope::Class, selector, args)
    }
}

impl Drop for VlcAppKitMockingTestCase {
    fn drop(&mut self) {
        if !self.restorations.is_empty() || self.defaults.is_some() {
            self.tear_down();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn setup_initializes_isolated_defaults_and_teardown_restores() {
        let mut tc = VlcAppKitMockingTestCase::new();
        assert!(tc.continue_after_failure());

        tc.set_up().expect("set_up on main thread must succeed");
        assert!(!tc.continue_after_failure());
        assert!(tc.is_app_initialized());
        assert!(tc.is_set_up());

        let defaults = tc.defaults().expect("defaults available after set_up");
        let defaults_id = defaults.lock().unwrap().id();

        let mocked = tc
            .invoke_class_method(CLASS_NS_USER_DEFAULTS, SEL_STANDARD_USER_DEFAULTS, &[])
            .expect("standardUserDefaults should be mocked");
        assert_eq!(mocked, VlcValue::Int(defaults_id as i64));

        let runtime = tc.runtime();
        tc.tear_down();
        assert!(!tc.is_set_up());
        assert!(tc.defaults().is_err());

        let restored = runtime
            .lock()
            .unwrap()
            .invoke(
                CLASS_NS_USER_DEFAULTS,
                MethodScope::Class,
                SEL_STANDARD_USER_DEFAULTS,
                &[],
            )
            .expect("original standardUserDefaults restored");
        assert_eq!(restored, VlcValue::Int(0));
    }

    #[test]
    fn setup_fails_when_not_on_main_thread() {
        let mut tc = VlcAppKitMockingTestCase::new();
        let other_thread = thread::spawn(|| thread::current().id())
            .join()
            .expect("spawned thread completes");
        tc.set_expected_main_thread(other_thread);

        let err = tc.set_up().expect_err("off-main-thread set_up must fail");
        assert_eq!(err, VlcError::InvalidArg(ERR_NOT_MAIN_THREAD.to_string()));
        assert!(!tc.is_set_up());
    }

    #[test]
    fn replace_instance_method_preserves_superclass_and_restores_lifo() {
        let mut reg = MethodRegistry::with_appkit_defaults();
        reg.register_class("NSView", Some("NSObject"));
        reg.register_class("VLCTestView", Some("NSView"));
        reg.register_method(
            "NSView",
            MethodScope::Instance,
            "tag",
            "q@:",
            Arc::new(|_| Ok(VlcValue::Int(10))),
        );

        let runtime = Arc::new(Mutex::new(reg));
        let mut tc = VlcAppKitMockingTestCase::with_runtime(Arc::clone(&runtime));
        tc.set_up().unwrap();

        // Missing method must report NotFound.
        let missing = tc.replace_instance_method(
            "VLCTestView",
            "nonExistentSelector",
            Arc::new(|_| Ok(VlcValue::Void)),
        );
        assert!(matches!(missing, Err(VlcError::NotFound(_))));

        // Replace inherited method twice on subclass; superclass stays untouched.
        tc.replace_instance_method(
            "VLCTestView",
            "tag",
            Arc::new(|_| Ok(VlcValue::Int(20))),
        )
        .unwrap();
        tc.replace_instance_method(
            "VLCTestView",
            "tag",
            Arc::new(|_| Ok(VlcValue::Int(30))),
        )
        .unwrap();

        assert_eq!(
            tc.invoke_instance_method("VLCTestView", "tag", &[]).unwrap(),
            VlcValue::Int(30)
        );
        assert_eq!(
            tc.invoke_instance_method("NSView", "tag", &[]).unwrap(),
            VlcValue::Int(10)
        );

        // Tear down restores in LIFO order back to inherited NSView implementation.
        tc.tear_down();
        assert_eq!(
            runtime
                .lock()
                .unwrap()
                .invoke("VLCTestView", MethodScope::Instance, "tag", &[])
                .unwrap(),
            VlcValue::Int(10)
        );
    }

    #[test]
    fn drain_main_queue_executes_pending_tasks_in_order() {
        assert_eq!(MAIN_QUEUE_DRAIN_TIMEOUT, 5_000_000);

        let mut tc = VlcAppKitMockingTestCase::new();
        tc.set_up().unwrap();

        let log = Arc::new(Mutex::new(Vec::new()));
        let counter = Arc::new(AtomicUsize::new(0));
        for i in 0..4 {
            let log_c = Arc::clone(&log);
            let counter_c = Arc::clone(&counter);
            tc.main_queue()
                .dispatch_async(move || {
                    log_c.lock().unwrap().push(i);
                    counter_c.fetch_add(1, Ordering::SeqCst);
                })
                .unwrap();
        }

        let executed = tc.drain_main_queue().expect("drain should finish quickly");
        assert_eq!(executed, 4);
        assert_eq!(counter.load(Ordering::SeqCst), 4);
        assert_eq!(*log.lock().unwrap(), vec![0, 1, 2, 3]);
        assert_eq!(tc.main_queue().pending_count(), 0);
    }

    #[test]
    fn test_defaults_typed_accessors_and_reset() {
        let mut defaults = TestDefaults::new();
        assert!(defaults.is_empty());

        defaults.set_bool("darkMode", true);
        defaults.set_int("volume", 75);
        defaults.set_float("playbackRate", 1.5);
        defaults.set_string("lastPath", "/tmp/movie.mkv");

        assert_eq!(defaults.len(), 4);
        assert!(defaults.bool_for_key("darkMode"));
        assert_eq!(defaults.int_for_key("volume"), 75);
        assert!((defaults.float_for_key("playbackRate") - 1.5).abs() < f32::EPSILON);
        assert_eq!(defaults.string_for_key("lastPath"), Some("/tmp/movie.mkv"));

        defaults.remove("volume");
        assert_eq!(defaults.int_for_key("volume"), 0);

        defaults.clear();
        assert!(defaults.is_empty());
    }
}
