//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/dispatcher.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/demux/mkv/dispatcher.hpp` (~142 LOC)
//! - Copyright (C) 2016 VLC authors, VideoLAN, Videolabs SAS
//! - Authors: Filip Roseen <filip@videolabs.io>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides the Matroska (`mkv`) dynamic switch/dispatcher abstractions:
//! - [`DispatcherLifecycle`] (`on_create` initialization hook)
//! - [`Dispatcher`] (base dispatcher holding an optional default processor callback)
//! - [`DispatcherTag`] and [`DispatchContainer`] (typed tag & container binding)
//! - [`OnceDispatcher`] (thread-safe `OnceLock`-backed singleton initialization calling `on_create`)
//! - [`SwitchDispatcher`] and [`invoke_unwrapped`] (safe dynamic key->handler dispatch and type unwrapping)
//! - `mkv_switch_create!`, `mkv_switch_init!`, and `mkv_switch_case_definition!` macros

use std::collections::HashMap;
use std::fmt;
use std::hash::Hash;
use std::marker::PhantomData;
use std::sync::{Mutex, OnceLock};

use crate::prelude::*;

/// Lifecycle hook mirroring `Dispatcher<Impl, Processor>::on_create()`.
pub trait DispatcherLifecycle {
    /// Invoked once after the dispatcher instance is created.
    fn on_create(&mut self) {}
}

/// Base dispatcher storing an optional default handler callback.
///
/// Mirrors C++ `Dispatcher<Impl, Processor>`:
/// - `_default_handler` initialized to `None` (`NULL` in C++)
/// - `set_default_handler`
/// - `on_create`
pub struct Dispatcher<Impl, Processor> {
    pub default_handler: Option<Processor>,
    _impl: PhantomData<fn() -> Impl>,
}

impl<Impl, Processor> Dispatcher<Impl, Processor> {
    /// Creates a new `Dispatcher` with no default handler (`None`).
    pub fn new() -> Self {
        Self {
            default_handler: None,
            _impl: PhantomData,
        }
    }

    /// Sets the fallback handler callback (`set_default_handler`).
    pub fn set_default_handler(&mut self, callback: Processor) {
        self.default_handler = Some(callback);
    }

    /// Returns a shared reference to the default handler if configured.
    pub fn default_handler(&self) -> Option<&Processor> {
        self.default_handler.as_ref()
    }

    /// Returns a mutable reference to the default handler if configured.
    pub fn default_handler_mut(&mut self) -> Option<&mut Processor> {
        self.default_handler.as_mut()
    }

    /// Removes and returns the default handler if configured.
    pub fn take_default_handler(&mut self) -> Option<Processor> {
        self.default_handler.take()
    }

    /// Returns `true` if a default handler has been configured.
    pub fn has_default_handler(&self) -> bool {
        self.default_handler.is_some()
    }

    /// Empty default post-construction hook (`on_create`).
    pub fn on_create(&mut self) {}
}

impl<Impl, Processor> Default for Dispatcher<Impl, Processor> {
    fn default() -> Self {
        Self::new()
    }
}

impl<Impl, Processor> DispatcherLifecycle for Dispatcher<Impl, Processor> {
    fn on_create(&mut self) {
        Dispatcher::on_create(self);
    }
}

impl<Impl, Processor> fmt::Debug for Dispatcher<Impl, Processor> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Dispatcher")
            .field("has_default_handler", &self.default_handler.is_some())
            .finish()
    }
}

/// Compile-time numeric tag mirroring `template<int> struct DispatcherTag`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DispatcherTag<const TAG: usize>;

/// Typed container associating a tag type `T` with a `DispatcherType` instance.
///
/// Mirrors C++ `template<class T, class DispatcherType> class DispatchContainer`.
pub struct DispatchContainer<T, DispatcherType> {
    pub dispatcher: DispatcherType,
    _tag: PhantomData<fn() -> T>,
}

impl<T, DispatcherType> DispatchContainer<T, DispatcherType> {
    /// Wraps a dispatcher instance inside a typed container.
    pub const fn new(dispatcher: DispatcherType) -> Self {
        Self {
            dispatcher,
            _tag: PhantomData,
        }
    }

    /// Returns a shared reference to the contained dispatcher.
    pub fn dispatcher(&self) -> &DispatcherType {
        &self.dispatcher
    }

    /// Returns a mutable reference to the contained dispatcher.
    pub fn dispatcher_mut(&mut self) -> &mut DispatcherType {
        &mut self.dispatcher
    }
}

impl<T, DispatcherType: Default> Default for DispatchContainer<T, DispatcherType> {
    fn default() -> Self {
        Self::new(DispatcherType::default())
    }
}

impl<T, DispatcherType: fmt::Debug> fmt::Debug for DispatchContainer<T, DispatcherType> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DispatchContainer")
            .field("dispatcher", &self.dispatcher)
            .finish()
    }
}

/// Thread-safe lazily initialized dispatcher holder mirroring `MKV_SWITCH_INIT()`.
///
/// Ensures `DispatcherLifecycle::on_create()` is invoked exactly once during initialization.
pub struct OnceDispatcher<D> {
    cell: OnceLock<Mutex<D>>,
}

impl<D> OnceDispatcher<D> {
    /// Creates an uninitialized `OnceDispatcher` suitable for `static` items.
    pub const fn new() -> Self {
        Self {
            cell: OnceLock::new(),
        }
    }

    /// Returns `true` if the underlying dispatcher has already been initialized.
    pub fn is_initialized(&self) -> bool {
        self.cell.get().is_some()
    }

    /// Lazily initializes the dispatcher using `init`, calls `on_create()` once,
    /// and returns a reference to its mutex-guarded state.
    pub fn get_or_init<F>(&self, init: F) -> &Mutex<D>
    where
        F: FnOnce() -> D,
        D: DispatcherLifecycle,
    {
        self.cell.get_or_init(|| {
            let mut dispatcher = init();
            dispatcher.on_create();
            Mutex::new(dispatcher)
        })
    }

    /// Lazily initializes a `Default` dispatcher, calls `on_create()` once,
    /// and returns a reference to its mutex-guarded state.
    pub fn get_or_init_default(&self) -> &Mutex<D>
    where
        D: Default + DispatcherLifecycle,
    {
        self.get_or_init(D::default)
    }

    /// Executes a read-only closure against an already-initialized or default-initialized dispatcher.
    pub fn with_dispatcher<R, F>(&self, f: F) -> VlcResult<R>
    where
        D: Default + DispatcherLifecycle,
        F: FnOnce(&D) -> R,
    {
        let guard = self
            .get_or_init_default()
            .lock()
            .map_err(|_| VlcError::Generic("dispatcher mutex poisoned".to_string()))?;
        Ok(f(&guard))
    }

    /// Executes a mutating closure against an already-initialized or default-initialized dispatcher.
    pub fn with_dispatcher_mut<R, F>(&self, f: F) -> VlcResult<R>
    where
        D: Default + DispatcherLifecycle,
        F: FnOnce(&mut D) -> R,
    {
        let mut guard = self
            .get_or_init_default()
            .lock()
            .map_err(|_| VlcError::Generic("dispatcher mutex poisoned".to_string()))?;
        Ok(f(&mut guard))
    }
}

impl<D> Default for OnceDispatcher<D> {
    fn default() -> Self {
        Self::new()
    }
}

impl<D: fmt::Debug> fmt::Debug for OnceDispatcher<D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OnceDispatcher")
            .field("initialized", &self.is_initialized())
            .finish()
    }
}

/// Type alias for a safe switch-case handler function pointer.
pub type CaseHandlerFn<Arg, Payload> = fn(&mut Arg, &mut Payload) -> VlcResult<()>;

/// Boxed thread-safe switch-case processor callback.
pub type BoxedProcessor<Arg, Payload> =
    Box<dyn Fn(&mut Arg, &mut Payload) -> VlcResult<()> + Send + Sync>;

/// Safe equivalent of `ClassName__callback` unwrapping `Raw` into `Real` before
/// invoking `handler` with `(&mut Real, &mut Payload)`.
pub fn invoke_unwrapped<Raw, Real, Payload, U, F>(
    raw: Raw,
    payload: &mut Payload,
    unwrap: U,
    handler: F,
) -> VlcResult<()>
where
    U: FnOnce(Raw) -> VlcResult<Real>,
    F: FnOnce(&mut Real, &mut Payload) -> VlcResult<()>,
{
    let mut real = unwrap(raw)?;
    handler(&mut real, payload)
}

/// Dynamic key-based switch dispatcher modeling the C++ `MKV_SWITCH_*` dispatch pattern.
///
/// Associates keys of type `K` with handler closures `(Arg, Payload) -> VlcResult<()>`
/// and falls back to `Dispatcher::default_handler` when no case matches.
pub struct SwitchDispatcher<K, Arg, Payload> {
    base: Dispatcher<Self, BoxedProcessor<Arg, Payload>>,
    cases: HashMap<K, BoxedProcessor<Arg, Payload>>,
    created: bool,
}

impl<K, Arg, Payload> SwitchDispatcher<K, Arg, Payload> {
    /// Creates an empty `SwitchDispatcher` with no default handler.
    pub fn new() -> Self {
        Self {
            base: Dispatcher::new(),
            cases: HashMap::new(),
            created: false,
        }
    }

    /// Returns `true` if `on_create()` has been run on this dispatcher.
    pub fn is_created(&self) -> bool {
        self.created
    }

    /// Returns the number of registered case handlers.
    pub fn len(&self) -> usize {
        self.cases.len()
    }

    /// Returns `true` if no case handlers are registered.
    pub fn is_empty(&self) -> bool {
        self.cases.is_empty()
    }

    /// Returns `true` if a default fallback handler is configured.
    pub fn has_default_handler(&self) -> bool {
        self.base.has_default_handler()
    }

    /// Registers the fallback handler invoked when no key matches.
    pub fn set_default_handler<F>(&mut self, handler: F)
    where
        F: Fn(&mut Arg, &mut Payload) -> VlcResult<()> + Send + Sync + 'static,
    {
        self.base.set_default_handler(Box::new(handler));
    }

    /// Registers a case handler closure for `key`, replacing any prior handler for that key.
    pub fn register<F>(&mut self, key: K, handler: F)
    where
        K: Eq + Hash,
        F: Fn(&mut Arg, &mut Payload) -> VlcResult<()> + Send + Sync + 'static,
    {
        self.cases.insert(key, Box::new(handler));
    }

    /// Registers a static function pointer case handler for `key`.
    pub fn register_fn(&mut self, key: K, handler: CaseHandlerFn<Arg, Payload>)
    where
        K: Eq + Hash,
        Arg: 'static,
        Payload: 'static,
    {
        self.cases.insert(key, Box::new(handler));
    }

    /// Returns `true` if a handler is registered for `key`.
    pub fn contains_key(&self, key: &K) -> bool
    where
        K: Eq + Hash,
    {
        self.cases.contains_key(key)
    }

    /// Removes the handler for `key`, returning `true` if one existed.
    pub fn unregister(&mut self, key: &K) -> bool
    where
        K: Eq + Hash,
    {
        self.cases.remove(key).is_some()
    }

    /// Dispatches `(arg, payload)` to the handler registered for `key`, or to
    /// `default_handler` if present, or returns `VlcError::NotFound`.
    pub fn dispatch(&self, key: &K, arg: &mut Arg, payload: &mut Payload) -> VlcResult<()>
    where
        K: Eq + Hash,
    {
        if let Some(handler) = self.cases.get(key) {
            return handler(arg, payload);
        }
        if let Some(default_handler) = self.base.default_handler() {
            return default_handler(arg, payload);
        }
        Err(VlcError::NotFound(
            "no dispatcher case or default handler registered for key".to_string(),
        ))
    }
}

impl<K, Arg, Payload> Default for SwitchDispatcher<K, Arg, Payload> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K, Arg, Payload> DispatcherLifecycle for SwitchDispatcher<K, Arg, Payload> {
    fn on_create(&mut self) {
        self.created = true;
    }
}

impl<K, Arg, Payload> fmt::Debug for SwitchDispatcher<K, Arg, Payload> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SwitchDispatcher")
            .field("cases", &self.cases.len())
            .field("has_default_handler", &self.base.has_default_handler())
            .field("created", &self.created)
            .finish()
    }
}

/// Trait implemented by switch group marker types generated by `mkv_switch_create!`.
pub trait SwitchGroup {
    type Dispatch: Default + DispatcherLifecycle + 'static;
    type Payload;

    /// Returns the static thread-safe `OnceDispatcher` singleton for this switch group.
    fn container() -> &'static OnceDispatcher<Self::Dispatch>;
}

/// Declares a switch group marker struct and binds its `DispatchType` and `PayloadType`,
/// mirroring `MKV_SWITCH_CREATE(DispatchType_, GroupName_, PayloadType_)`.
#[allow(unused_macros)]
macro_rules! mkv_switch_create {
    ($dispatch_ty:ty, $group_name:ident, $payload_ty:ty) => {
        pub struct $group_name;

        impl SwitchGroup for $group_name {
            type Dispatch = $dispatch_ty;
            type Payload = $payload_ty;

            fn container() -> &'static OnceDispatcher<Self::Dispatch> {
                static CONTAINER: OnceDispatcher<$dispatch_ty> = OnceDispatcher::new();
                &CONTAINER
            }
        }
    };
}

/// Implements `group::dispatcher()` returning a mutex-guarded reference to the
/// once-initialized dispatcher, mirroring `MKV_SWITCH_INIT()`.
#[allow(unused_macros)]
macro_rules! mkv_switch_init {
    ($group_name:ident) => {
        impl $group_name {
            pub fn dispatcher() -> &'static std::sync::Mutex<<Self as SwitchGroup>::Dispatch> {
                <Self as SwitchGroup>::container().get_or_init_default()
            }
        }
    };
}

/// Generates a typed callback adapter and handler function mirroring
/// `MKV_SWITCH_CASE_DEFINITION(...)`.
#[allow(unused_macros)]
macro_rules! mkv_switch_case_definition {
    ($case_name:ident, $real_ty:ty, $raw_ty:ty, $var_name:ident, $payload_ty:ty, $payload_name:ident, $unwrap_fn:expr, $body:block) => {
        pub fn $case_name(raw: $raw_ty, $payload_name: &mut $payload_ty) -> VlcResult<()> {
            fn handler($var_name: &mut $real_ty, $payload_name: &mut $payload_ty) -> VlcResult<()>
                $body
            invoke_unwrapped(raw, $payload_name, $unwrap_fn, handler)
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[derive(Default)]
    struct CountingDispatcher {
        create_calls: usize,
        inner: Dispatcher<Self, fn(&mut i32)>,
    }

    impl DispatcherLifecycle for CountingDispatcher {
        fn on_create(&mut self) {
            self.create_calls += 1;
        }
    }

    #[test]
    fn dispatcher_default_handler_lifecycle() {
        let mut d: Dispatcher<(), fn(i32) -> i32> = Dispatcher::new();
        assert!(!d.has_default_handler());
        assert!(d.default_handler().is_none());

        fn double(v: i32) -> i32 {
            v * 2
        }
        d.set_default_handler(double);
        assert!(d.has_default_handler());
        assert_eq!(d.default_handler().unwrap()(21), 42);
        assert!(d.take_default_handler().is_some());
        assert!(!d.has_default_handler());
    }

    #[test]
    fn once_dispatcher_calls_on_create_exactly_once() {
        static INIT_INVOCATIONS: AtomicUsize = AtomicUsize::new(0);
        static ONCE: OnceDispatcher<CountingDispatcher> = OnceDispatcher::new();

        assert!(!ONCE.is_initialized());
        for _ in 0..4 {
            let guard = ONCE
                .get_or_init(|| {
                    INIT_INVOCATIONS.fetch_add(1, Ordering::SeqCst);
                    CountingDispatcher::default()
                })
                .lock()
                .expect("mutex not poisoned");
            assert_eq!(guard.create_calls, 1);
            assert!(!guard.inner.has_default_handler());
        }
        assert!(ONCE.is_initialized());
        assert_eq!(INIT_INVOCATIONS.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn switch_dispatcher_routes_cases_and_fallback() {
        let mut sw: SwitchDispatcher<u32, i32, Vec<u32>> = SwitchDispatcher::new();
        sw.register(0x1A45_DFA3, |arg, payload| {
            payload.push(*arg as u32);
            *arg += 10;
            Ok(())
        });
        sw.set_default_handler(|arg, payload| {
            payload.push(0);
            *arg -= 1;
            Ok(())
        });

        let mut arg = 5;
        let mut payload = Vec::new();
        assert!(sw.dispatch(&0x1A45_DFA3, &mut arg, &mut payload).is_ok());
        assert!(sw.dispatch(&0xDEAD_BEEF, &mut arg, &mut payload).is_ok());
        assert_eq!(arg, 14);
        assert_eq!(payload, vec![5, 0]);

        let empty: SwitchDispatcher<u32, i32, Vec<u32>> = SwitchDispatcher::new();
        let err = empty.dispatch(&1, &mut arg, &mut payload).unwrap_err();
        assert!(matches!(err, VlcError::NotFound(_)));
    }

    #[test]
    fn macros_and_unwrap_adapter_work_end_to_end() {
        type DemoDispatch = SwitchDispatcher<u8, i32, String>;
        mkv_switch_create!(DemoDispatch, DemoGroup, String);
        mkv_switch_init!(DemoGroup);
        mkv_switch_case_definition!(
            handle_u16_as_i32,
            i32,
            Option<u16>,
            val,
            String,
            out,
            |opt: Option<u16>| opt
                .map(|x| x as i32)
                .ok_or_else(|| VlcError::InvalidArg("missing value".to_string())),
            {
                *val += 1;
                out.push_str(&val.to_string());
                Ok(())
            }
        );

        {
            let mut guard = DemoGroup::dispatcher().lock().expect("mutex not poisoned");
            assert!(guard.is_created());
            guard.register(1, |arg, payload| {
                payload.push_str(&format!("case:{arg}"));
                Ok(())
            });
        }

        let mut msg = String::new();
        handle_u16_as_i32(Some(41), &mut msg).unwrap();
        assert_eq!(msg, "42");
        assert!(matches!(
            handle_u16_as_i32(None, &mut msg),
            Err(VlcError::InvalidArg(_))
        ));

        let mut arg = 7;
        let guard = DemoGroup::dispatcher().lock().expect("mutex not poisoned");
        guard.dispatch(&1, &mut arg, &mut msg).unwrap();
        assert_eq!(msg, "42case:7");
    }

    #[test]
    fn register_fn_and_container_helpers_work() {
        fn add_three(arg: &mut i32, payload: &mut Vec<i32>) -> VlcResult<()> {
            *arg += 3;
            payload.push(*arg);
            Ok(())
        }

        let mut container: DispatchContainer<DispatcherTag<1>, SwitchDispatcher<u8, i32, Vec<i32>>> =
            DispatchContainer::default();
        assert!(container.dispatcher().is_empty());

        container.dispatcher_mut().register_fn(7, add_three);
        assert_eq!(container.dispatcher().len(), 1);
        assert!(container.dispatcher().contains_key(&7));

        let mut arg = 10;
        let mut out = Vec::new();
        container
            .dispatcher()
            .dispatch(&7, &mut arg, &mut out)
            .unwrap();
        assert_eq!(arg, 13);
        assert_eq!(out, vec![13]);

        assert!(container.dispatcher_mut().unregister(&7));
        assert!(!container.dispatcher().contains_key(&7));
        assert!(container.dispatcher().is_empty());
    }
}
