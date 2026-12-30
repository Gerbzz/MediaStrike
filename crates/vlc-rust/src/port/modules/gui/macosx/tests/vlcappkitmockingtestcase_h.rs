//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/tests/VLCAppKitMockingTestCase.h`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/tests/VLCAppKitMockingTestCase.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Models an AppKit-thread test fixture providing isolated in-memory user
//! defaults (`defaults`), a drainable main-thread dispatch queue
//! (`drain_main_queue`), and scoped instance/class method replacement with
//! automatic LIFO restoration on tear-down (`replace_instance_method`,
//! `replace_class_method`).

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::sync::Arc;
use std::thread::{self, ThreadId};

use crate::prelude::*;

/// Isolated in-memory preferences store mirroring `NSUserDefaults`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InMemoryUserDefaults {
    entries: HashMap<String, VlcValue>,
}

impl InMemoryUserDefaults {
    /// Creates an empty in-memory defaults store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or overwrites a typed preference value.
    pub fn set(&mut self, key: impl Into<String>, value: VlcValue) {
        self.entries.insert(key.into(), value);
    }

    /// Retrieves a stored preference value by key.
    pub fn get(&self, key: &str) -> Option<&VlcValue> {
        self.entries.get(key)
    }

    /// Returns a boolean preference, defaulting to `false` if absent or non-bool.
    pub fn bool_for_key(&self, key: &str) -> bool {
        matches!(self.get(key), Some(VlcValue::Bool(true)))
    }

    /// Returns an integer preference, defaulting to `0` if absent or non-int.
    pub fn integer_for_key(&self, key: &str) -> i64 {
        match self.get(key) {
            Some(VlcValue::Int(v)) => *v,
            _ => 0,
        }
    }

    /// Returns a float preference, defaulting to `0.0` if absent or non-float.
    pub fn float_for_key(&self, key: &str) -> f32 {
        match self.get(key) {
            Some(VlcValue::Float(v)) => *v,
            _ => 0.0,
        }
    }

    /// Returns a string preference if present and typed as `VlcValue::String`.
    pub fn string_for_key(&self, key: &str) -> Option<&str> {
        match self.get(key) {
            Some(VlcValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Removes a preference key, returning its previous value if present.
    pub fn remove(&mut self, key: &str) -> Option<VlcValue> {
        self.entries.remove(key)
    }

    /// Clears all stored preferences.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Returns the number of stored preference keys.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` when no preference keys are stored.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns `true` if `key` is present in the store.
    pub fn contains_key(&self, key: &str) -> bool {
        self.entries.contains_key(key)
    }
}

/// Objective-C method dispatch scope (instance vs. class/metaclass).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MethodKind {
    Instance,
    Class,
}

/// Identifies a method on a named Objective-C class.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct MethodKey {
    pub class_name: String,
    pub selector: String,
    pub kind: MethodKind,
}

impl MethodKey {
    /// Constructs a new [`MethodKey`].
    pub fn new(
        class_name: impl Into<String>,
        selector: impl Into<String>,
        kind: MethodKind,
    ) -> Self {
        Self {
            class_name: class_name.into(),
            selector: selector.into(),
            kind,
        }
    }
}

/// Type-erased safe Rust method implementation replacing Objective-C `IMP`/`id` blocks.
pub type MethodImpl = Arc<dyn Fn(&[VlcValue]) -> VlcResult<VlcValue> + Send + Sync>;

struct RestorationEntry {
    key: MethodKey,
    original: MethodImpl,
}

/// AppKit test fixture with isolated in-memory defaults and scoped method mocks.
///
/// Mirrors `@interface VLCAppKitMockingTestCase : XCTestCase` from
/// `modules/gui/macosx/tests/VLCAppKitMockingTestCase.h`.
pub struct VlcAppKitMockingTestCase {
    main_thread_id: ThreadId,
    defaults: InMemoryUserDefaults,
    methods: HashMap<MethodKey, MethodImpl>,
    restorations: Vec<RestorationEntry>,
    main_queue: VecDeque<Box<dyn FnOnce() + Send>>,
    is_set_up: bool,
}

/// Upstream Objective-C symbol alias for [`VlcAppKitMockingTestCase`].
pub type VLCAppKitMockingTestCase = VlcAppKitMockingTestCase;

impl fmt::Debug for VlcAppKitMockingTestCase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcAppKitMockingTestCase")
            .field("main_thread_id", &self.main_thread_id)
            .field("defaults_count", &self.defaults.len())
            .field("registered_methods", &self.methods.len())
            .field("pending_restorations", &self.restorations.len())
            .field("queued_main_tasks", &self.main_queue.len())
            .field("is_set_up", &self.is_set_up)
            .finish()
    }
}

impl Default for VlcAppKitMockingTestCase {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for VlcAppKitMockingTestCase {
    fn drop(&mut self) {
        self.tear_down();
    }
}

impl VlcAppKitMockingTestCase {
    /// Creates a new fixture bound to the current thread as the AppKit main thread.
    pub fn new() -> Self {
        Self {
            main_thread_id: thread::current().id(),
            defaults: InMemoryUserDefaults::new(),
            methods: HashMap::new(),
            restorations: Vec::new(),
            main_queue: VecDeque::new(),
            is_set_up: false,
        }
    }

    fn ensure_main_thread(&self) -> VlcResult<()> {
        if thread::current().id() == self.main_thread_id {
            Ok(())
        } else {
            Err(VlcError::Generic(
                "UI tests must run on the AppKit main thread".to_string(),
            ))
        }
    }

    /// Initializes the fixture with fresh isolated defaults and mocks
    /// `+[NSUserDefaults standardUserDefaults]` for the duration of the test.
    pub fn set_up(&mut self) -> VlcResult<()> {
        self.ensure_main_thread()?;
        if self.is_set_up {
            self.tear_down();
        }
        self.defaults.clear();
        let key = MethodKey::new("NSUserDefaults", "standardUserDefaults", MethodKind::Class);
        self.methods.entry(key).or_insert_with(|| {
            Arc::new(|_| Ok(VlcValue::String("system-standard-defaults".to_string())))
        });
        self.replace_class_method(
            "standardUserDefaults",
            "NSUserDefaults",
            Arc::new(|_| Ok(VlcValue::String("isolated-test-defaults".to_string()))),
        )?;
        self.is_set_up = true;
        Ok(())
    }

    /// Restores all replaced methods in reverse (LIFO) order and clears isolated defaults.
    pub fn tear_down(&mut self) {
        while let Some(entry) = self.restorations.pop() {
            self.methods.insert(entry.key, entry.original);
        }
        self.main_queue.clear();
        self.defaults.clear();
        self.is_set_up = false;
    }

    /// Returns whether the fixture is currently active between `set_up` and `tear_down`.
    pub fn is_set_up(&self) -> bool {
        self.is_set_up
    }

    /// Read-only access to the isolated in-memory defaults (`@property (readonly) NSUserDefaults *defaults`).
    pub fn defaults(&self) -> &InMemoryUserDefaults {
        &self.defaults
    }

    /// Mutable access to the isolated in-memory defaults for test arrangement.
    pub fn defaults_mut(&mut self) -> &mut InMemoryUserDefaults {
        &mut self.defaults
    }

    /// Enqueues work onto the simulated AppKit main dispatch queue.
    pub fn enqueue_main_queue<F>(&mut self, task: F)
    where
        F: FnOnce() + Send + 'static,
    {
        self.main_queue.push_back(Box::new(task));
    }

    /// Drains all pending tasks on the main queue in FIFO order (`- (void)drainMainQueue`).
    ///
    /// Returns the number of executed tasks, or an error if invoked off the main thread.
    pub fn drain_main_queue(&mut self) -> VlcResult<usize> {
        self.ensure_main_thread()?;
        let mut drained = 0usize;
        while let Some(task) = self.main_queue.pop_front() {
            task();
            drained += 1;
        }
        Ok(drained)
    }

    /// Registers a baseline instance method implementation on `class_name` for mocking.
    pub fn register_instance_method(
        &mut self,
        class_name: impl Into<String>,
        selector: impl Into<String>,
        implementation: MethodImpl,
    ) {
        self.methods.insert(
            MethodKey::new(class_name, selector, MethodKind::Instance),
            implementation,
        );
    }

    /// Registers a baseline class method implementation on `class_name` for mocking.
    pub fn register_class_method(
        &mut self,
        class_name: impl Into<String>,
        selector: impl Into<String>,
        implementation: MethodImpl,
    ) {
        self.methods.insert(
            MethodKey::new(class_name, selector, MethodKind::Class),
            implementation,
        );
    }

    fn replace_method(
        &mut self,
        selector: impl Into<String>,
        class_name: impl Into<String>,
        kind: MethodKind,
        block: MethodImpl,
    ) -> VlcResult<()> {
        let key = MethodKey::new(class_name, selector, kind);
        let original = self.methods.get(&key).cloned().ok_or_else(|| {
            VlcError::NotFound(format!(
                "missing {:?} method {} on {}",
                key.kind, key.selector, key.class_name
            ))
        })?;
        self.methods.insert(key.clone(), block);
        self.restorations.push(RestorationEntry { key, original });
        Ok(())
    }

    /// Replaces an instance method on `class_name` and schedules restoration on `tear_down`
    /// (`- (void)replaceInstanceMethod:(SEL)selector onClass:(Class)cls withBlock:(id)block`).
    pub fn replace_instance_method(
        &mut self,
        selector: impl Into<String>,
        class_name: impl Into<String>,
        block: MethodImpl,
    ) -> VlcResult<()> {
        self.replace_method(selector, class_name, MethodKind::Instance, block)
    }

    /// Replaces a class method on `class_name` and schedules restoration on `tear_down`
    /// (`- (void)replaceClassMethod:(SEL)selector onClass:(Class)cls withBlock:(id)block`).
    pub fn replace_class_method(
        &mut self,
        selector: impl Into<String>,
        class_name: impl Into<String>,
        block: MethodImpl,
    ) -> VlcResult<()> {
        self.replace_method(selector, class_name, MethodKind::Class, block)
    }

    /// Invokes a registered or mocked instance method.
    pub fn invoke_instance_method(
        &self,
        class_name: &str,
        selector: &str,
        args: &[VlcValue],
    ) -> VlcResult<VlcValue> {
        self.invoke_method(class_name, selector, MethodKind::Instance, args)
    }

    /// Invokes a registered or mocked class method.
    pub fn invoke_class_method(
        &self,
        class_name: &str,
        selector: &str,
        args: &[VlcValue],
    ) -> VlcResult<VlcValue> {
        self.invoke_method(class_name, selector, MethodKind::Class, args)
    }

    fn invoke_method(
        &self,
        class_name: &str,
        selector: &str,
        kind: MethodKind,
        args: &[VlcValue],
    ) -> VlcResult<VlcValue> {
        let key = MethodKey::new(class_name, selector, kind);
        let implementation = self.methods.get(&key).ok_or_else(|| {
            VlcError::NotFound(format!(
                "missing {:?} method {} on {}",
                key.kind, key.selector, key.class_name
            ))
        })?;
        implementation(args)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn isolated_defaults_and_teardown_reset() {
        let mut fixture = VLCAppKitMockingTestCase::new();
        fixture.set_up().expect("set_up on main thread");
        assert!(fixture.is_set_up());

        let std_defaults = fixture
            .invoke_class_method("NSUserDefaults", "standardUserDefaults", &[])
            .expect("standardUserDefaults mocked");
        assert_eq!(
            std_defaults,
            VlcValue::String("isolated-test-defaults".to_string())
        );

        fixture
            .defaults_mut()
            .set("VLCResumePlayback", VlcValue::Bool(true));
        fixture
            .defaults_mut()
            .set("VLCAudioVolume", VlcValue::Int(75));
        assert!(fixture.defaults().bool_for_key("VLCResumePlayback"));
        assert_eq!(fixture.defaults().integer_for_key("VLCAudioVolume"), 75);

        fixture.tear_down();
        assert!(!fixture.is_set_up());
        assert!(fixture.defaults().is_empty());

        let restored_defaults = fixture
            .invoke_class_method("NSUserDefaults", "standardUserDefaults", &[])
            .expect("standardUserDefaults restored");
        assert_eq!(
            restored_defaults,
            VlcValue::String("system-standard-defaults".to_string())
        );
    }

    #[test]
    fn replace_and_restore_methods_in_lifo_order() {
        let mut fixture = VlcAppKitMockingTestCase::new();
        fixture.register_instance_method(
            "NSWindow",
            "title",
            Arc::new(|_| Ok(VlcValue::String("original-title".to_string()))),
        );
        fixture.register_class_method(
            "NSApplication",
            "sharedApplication",
            Arc::new(|_| Ok(VlcValue::Int(1))),
        );

        fixture
            .replace_instance_method(
                "title",
                "NSWindow",
                Arc::new(|_| Ok(VlcValue::String("mock-1".to_string()))),
            )
            .expect("first instance replacement");
        fixture
            .replace_instance_method(
                "title",
                "NSWindow",
                Arc::new(|_| Ok(VlcValue::String("mock-2".to_string()))),
            )
            .expect("second instance replacement");
        fixture
            .replace_class_method(
                "sharedApplication",
                "NSApplication",
                Arc::new(|_| Ok(VlcValue::Int(99))),
            )
            .expect("class replacement");

        assert_eq!(
            fixture
                .invoke_instance_method("NSWindow", "title", &[])
                .unwrap(),
            VlcValue::String("mock-2".to_string())
        );
        assert_eq!(
            fixture
                .invoke_class_method("NSApplication", "sharedApplication", &[])
                .unwrap(),
            VlcValue::Int(99)
        );

        fixture.tear_down();

        assert_eq!(
            fixture
                .invoke_instance_method("NSWindow", "title", &[])
                .unwrap(),
            VlcValue::String("original-title".to_string())
        );
        assert_eq!(
            fixture
                .invoke_class_method("NSApplication", "sharedApplication", &[])
                .unwrap(),
            VlcValue::Int(1)
        );
    }

    #[test]
    fn replace_missing_method_returns_not_found() {
        let mut fixture = VlcAppKitMockingTestCase::new();
        let inst_err = fixture
            .replace_instance_method("missingSelector:", "NSView", Arc::new(|_| Ok(VlcValue::Void)))
            .unwrap_err();
        assert!(matches!(inst_err, VlcError::NotFound(_)));

        let cls_err = fixture
            .replace_class_method("missingClassSel", "NSView", Arc::new(|_| Ok(VlcValue::Void)))
            .unwrap_err();
        assert!(matches!(cls_err, VlcError::NotFound(_)));
    }

    #[test]
    fn drain_main_queue_runs_fifo() {
        let mut fixture = VlcAppKitMockingTestCase::new();
        let log = Arc::new(Mutex::new(Vec::new()));

        for step in [1_i32, 2, 3] {
            let log_clone = Arc::clone(&log);
            fixture.enqueue_main_queue(move || {
                log_clone.lock().unwrap().push(step);
            });
        }

        let count = fixture.drain_main_queue().expect("drain on main thread");
        assert_eq!(count, 3);
        assert_eq!(*log.lock().unwrap(), vec![1, 2, 3]);
        assert_eq!(fixture.drain_main_queue().unwrap(), 0);
    }
}
