//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/async_queue.cpp`
//! (and its paired class declaration `modules/gui/skins2/commands/async_queue.hpp`).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/skins2/commands/async_queue.cpp` (~124 LOC)
//! - Copyright (C) 2003 the VideoLAN team (Cyril Deguet, Olivier Teulière)
//! - Upstream license: GPL-2.0-or-later; MediaStrike crate provenance: LGPL-2.1-or-later / GPL-2.0-or-later.
//!
//! Implements the thread-safe asynchronous command queue (`AsyncQueue`) used by the
//! skins2 interface to coalesce, enqueue, and periodically flush `CmdGeneric` commands
//! on a 10 ms repeating timer without holding the queue mutex across command execution.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, Weak};

use crate::prelude::*;

/// Flush timer interval in milliseconds (`m_pTimer->start(10, false)` in upstream).
pub const ASYNC_QUEUE_FLUSH_INTERVAL_MS: i32 = 10;

/// Flush timer interval expressed as a VLC microsecond tick.
pub const ASYNC_QUEUE_FLUSH_INTERVAL_TICK: VlcTick =
    vlc_tick_from_ms(ASYNC_QUEUE_FLUSH_INTERVAL_MS as i64);

/// Upstream timer one-shot flag (`false` = repeating periodic timer).
pub const ASYNC_QUEUE_FLUSH_ONE_SHOT: bool = false;

/// Type identifier for the queue's internal flush callback command
/// (`DEFINE_CALLBACK(AsyncQueue, Flush)` -> `"CmdAsyncQueueFlush"`).
pub const CMD_FLUSH_TYPE: &str = "CmdAsyncQueueFlush";

/// Base trait for skins2 commands (`CmdGeneric` in `cmd_generic.hpp`).
pub trait SkinCommand: Send + Sync {
    /// Executes the command's action.
    fn execute(&self);

    /// Returns the command's type identifier used for queue reduction.
    fn cmd_type(&self) -> &str {
        ""
    }

    /// During queue reductions, checks whether `other` (an already-queued command
    /// of the same type) should be removed before appending `self`.
    fn check_remove(&self, _other: &dyn SkinCommand) -> bool {
        true
    }
}

/// Reference-counted command handle (`CmdGenericPtr` / `CountedPtr<CmdGeneric>`).
pub type CmdGenericPtr = Arc<dyn SkinCommand>;

/// OS-specific periodic/one-shot timer abstraction (`OSTimer` in `os_timer.hpp`).
pub trait OsTimer: Send + Sync {
    /// Starts or restarts the timer with `delay_ms`. If `one_shot` is `true`,
    /// the timer stops after the first callback execution.
    fn start(&self, delay_ms: i32, one_shot: bool);

    /// Stops the timer.
    fn stop(&self);
}

/// Factory interface for creating an `OsTimer` bound to a callback command
/// (`OSFactory::createOSTimer`).
pub trait OsTimerFactory: Send + Sync {
    /// Creates an OS timer that invokes `callback` when it fires.
    fn create_os_timer(&self, callback: CmdGenericPtr) -> Box<dyn OsTimer>;
}

/// Default no-op timer used when no platform OS timer backend is attached.
#[derive(Debug, Default)]
pub struct NoopOsTimer;

impl OsTimer for NoopOsTimer {
    fn start(&self, _delay_ms: i32, _one_shot: bool) {}

    fn stop(&self) {}
}

/// Default timer factory producing `NoopOsTimer` instances.
#[derive(Debug, Default)]
pub struct NoopOsTimerFactory;

impl OsTimerFactory for NoopOsTimerFactory {
    fn create_os_timer(&self, _callback: CmdGenericPtr) -> Box<dyn OsTimer> {
        Box::new(NoopOsTimer)
    }
}

/// Skins2 interface state holder (`intf_thread_t` / `intf_sys_t::p_queue`).
pub struct SkinIntf {
    queue: Mutex<Option<Arc<AsyncQueue>>>,
    timer_factory: Arc<dyn OsTimerFactory>,
}

impl Default for SkinIntf {
    fn default() -> Self {
        Self::new()
    }
}

impl SkinIntf {
    /// Creates a new `SkinIntf` with the default no-op timer factory.
    pub fn new() -> Self {
        Self {
            queue: Mutex::new(None),
            timer_factory: Arc::new(NoopOsTimerFactory),
        }
    }

    /// Creates a new `SkinIntf` backed by a custom `OsTimerFactory`.
    pub fn with_timer_factory(timer_factory: Arc<dyn OsTimerFactory>) -> Self {
        Self {
            queue: Mutex::new(None),
            timer_factory,
        }
    }

    /// Returns `true` if an `AsyncQueue` singleton is currently attached.
    pub fn has_queue(&self) -> bool {
        match self.queue.lock() {
            Ok(guard) => guard.is_some(),
            Err(poisoned) => poisoned.into_inner().is_some(),
        }
    }
}

/// Callback command that flushes the parent `AsyncQueue` (`AsyncQueue::CmdFlush`).
pub struct CmdFlush {
    parent: Weak<AsyncQueue>,
}

impl CmdFlush {
    /// Constructs a `CmdFlush` referencing `parent` weakly to avoid reference cycles.
    pub fn new(parent: Weak<AsyncQueue>) -> Self {
        Self { parent }
    }
}

impl SkinCommand for CmdFlush {
    fn execute(&self) {
        if let Some(queue) = self.parent.upgrade() {
            queue.flush();
        }
    }

    fn cmd_type(&self) -> &str {
        CMD_FLUSH_TYPE
    }
}

/// Asynchronous FIFO command queue with type-based coalescing and periodic flushing.
pub struct AsyncQueue {
    cmd_list: Mutex<VecDeque<CmdGenericPtr>>,
    timer: Mutex<Option<Box<dyn OsTimer>>>,
}

impl AsyncQueue {
    /// Constructs an `AsyncQueue` using `NoopOsTimerFactory`.
    pub fn new() -> Arc<Self> {
        Self::new_with_factory(&NoopOsTimerFactory)
    }

    /// Constructs an `AsyncQueue`, creates its flush timer via `factory`,
    /// and starts the 10 ms repeating timer (`AsyncQueue::AsyncQueue`).
    pub fn new_with_factory(factory: &dyn OsTimerFactory) -> Arc<Self> {
        let queue = Arc::new_cyclic(|weak_self| {
            let cmd_flush: CmdGenericPtr = Arc::new(CmdFlush::new(weak_self.clone()));
            let timer = factory.create_os_timer(cmd_flush);
            timer.start(ASYNC_QUEUE_FLUSH_INTERVAL_MS, ASYNC_QUEUE_FLUSH_ONE_SHOT);
            Self {
                cmd_list: Mutex::new(VecDeque::new()),
                timer: Mutex::new(Some(timer)),
            }
        });
        queue
    }

    /// Returns the singleton `AsyncQueue` for `intf`, creating it on first call
    /// (`AsyncQueue::instance`).
    pub fn instance(intf: &SkinIntf) -> VlcResult<Arc<Self>> {
        let mut guard = match intf.queue.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        if let Some(existing) = guard.as_ref() {
            return Ok(Arc::clone(existing));
        }
        let created = Self::new_with_factory(intf.timer_factory.as_ref());
        *guard = Some(Arc::clone(&created));
        Ok(created)
    }

    /// Destroys the singleton `AsyncQueue` attached to `intf` (`AsyncQueue::destroy`).
    pub fn destroy(intf: &SkinIntf) {
        let removed = {
            let mut guard = match intf.queue.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard.take()
        };
        if let Some(queue) = removed {
            if let Ok(mut timer_guard) = queue.timer.lock() {
                if let Some(timer) = timer_guard.as_ref() {
                    timer.stop();
                }
                *timer_guard = None;
            }
        }
    }

    /// Enqueues `command`. When `remove_prev` is `true`, any queued commands with
    /// matching `cmd_type()` for which `command.check_remove(existing)` returns `true`
    /// are removed before appending `command` (`AsyncQueue::push`).
    pub fn push(&self, command: CmdGenericPtr, remove_prev: bool) {
        let mut list = match self.cmd_list.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        if remove_prev {
            Self::remove_locked(&mut list, command.cmd_type(), &command);
        }
        list.push_back(command);
    }

    /// Convenience wrapper matching the C++ default parameter `removePrev = true`.
    pub fn push_dedup(&self, command: CmdGenericPtr) {
        self.push(command, true);
    }

    /// Removes all queued commands whose `cmd_type()` equals `cmd_type` and for which
    /// `command.check_remove(existing)` returns `true` (`AsyncQueue::remove`).
    pub fn remove(&self, cmd_type: &str, command: &CmdGenericPtr) {
        let mut list = match self.cmd_list.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        Self::remove_locked(&mut list, cmd_type, command);
    }

    fn remove_locked(
        list: &mut VecDeque<CmdGenericPtr>,
        cmd_type: &str,
        command: &CmdGenericPtr,
    ) {
        list.retain(|existing| {
            !(existing.cmd_type() == cmd_type && command.check_remove(existing.as_ref()))
        });
    }

    /// Flushes the queue in FIFO order, executing each popped command outside the
    /// queue lock so commands (or concurrent threads) can safely push or remove
    /// commands during execution without deadlocking (`AsyncQueue::flush`).
    pub fn flush(&self) {
        loop {
            let next_cmd = {
                let mut list = match self.cmd_list.lock() {
                    Ok(g) => g,
                    Err(poisoned) => poisoned.into_inner(),
                };
                list.pop_front()
            };
            match next_cmd {
                Some(cmd) => cmd.execute(),
                None => break,
            }
        }
    }

    /// Returns the number of commands currently buffered in the queue.
    pub fn len(&self) -> usize {
        match self.cmd_list.lock() {
            Ok(g) => g.len(),
            Err(poisoned) => poisoned.into_inner().len(),
        }
    }

    /// Returns `true` if the command queue currently has no pending commands.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Drop for AsyncQueue {
    fn drop(&mut self) {
        if let Ok(mut timer_guard) = self.timer.lock() {
            if let Some(timer) = timer_guard.as_ref() {
                timer.stop();
            }
            *timer_guard = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    struct TestCommand {
        kind: &'static str,
        id: usize,
        allow_remove: bool,
        log: Arc<Mutex<Vec<usize>>>,
    }

    impl SkinCommand for TestCommand {
        fn execute(&self) {
            self.log.lock().unwrap().push(self.id);
        }

        fn cmd_type(&self) -> &str {
            self.kind
        }

        fn check_remove(&self, _other: &dyn SkinCommand) -> bool {
            self.allow_remove
        }
    }

    struct ReentrantCommand {
        queue: Arc<AsyncQueue>,
        follow_up: CmdGenericPtr,
        log: Arc<Mutex<Vec<usize>>>,
        id: usize,
    }

    impl SkinCommand for ReentrantCommand {
        fn execute(&self) {
            self.log.lock().unwrap().push(self.id);
            self.queue.push(Arc::clone(&self.follow_up), true);
        }

        fn cmd_type(&self) -> &str {
            "reentrant"
        }
    }

    struct MockTimerState {
        started_count: AtomicUsize,
        stopped_count: AtomicUsize,
        last_delay_ms: Mutex<Option<(i32, bool)>>,
        callback: Mutex<Option<CmdGenericPtr>>,
    }

    struct MockTimer {
        state: Arc<MockTimerState>,
    }

    impl OsTimer for MockTimer {
        fn start(&self, delay_ms: i32, one_shot: bool) {
            self.state.started_count.fetch_add(1, Ordering::SeqCst);
            *self.state.last_delay_ms.lock().unwrap() = Some((delay_ms, one_shot));
        }

        fn stop(&self) {
            self.state.stopped_count.fetch_add(1, Ordering::SeqCst);
        }
    }

    struct MockTimerFactory {
        state: Arc<MockTimerState>,
    }

    impl OsTimerFactory for MockTimerFactory {
        fn create_os_timer(&self, callback: CmdGenericPtr) -> Box<dyn OsTimer> {
            *self.state.callback.lock().unwrap() = Some(callback);
            Box::new(MockTimer {
                state: Arc::clone(&self.state),
            })
        }
    }

    #[test]
    fn push_dedup_and_check_remove_preserve_expected_order() {
        let queue = AsyncQueue::new();
        let log = Arc::new(Mutex::new(Vec::new()));

        let a1: CmdGenericPtr = Arc::new(TestCommand {
            kind: "alpha",
            id: 1,
            allow_remove: true,
            log: Arc::clone(&log),
        });
        let b1: CmdGenericPtr = Arc::new(TestCommand {
            kind: "beta",
            id: 2,
            allow_remove: true,
            log: Arc::clone(&log),
        });
        let a2: CmdGenericPtr = Arc::new(TestCommand {
            kind: "alpha",
            id: 3,
            allow_remove: true,
            log: Arc::clone(&log),
        });
        let a3_keep_prev: CmdGenericPtr = Arc::new(TestCommand {
            kind: "alpha",
            id: 4,
            allow_remove: false,
            log: Arc::clone(&log),
        });

        queue.push(a1, true);
        queue.push(b1, true);
        // Removes `a1` (same type "alpha", check_remove == true), keeps `b1`.
        queue.push(a2, true);
        // `check_remove` returns false, so `a2` is preserved too.
        queue.push(a3_keep_prev, true);

        assert_eq!(queue.len(), 3);
        queue.flush();
        assert!(queue.is_empty());
        assert_eq!(*log.lock().unwrap(), vec![2, 3, 4]);
    }

    #[test]
    fn flush_unlocks_mutex_before_execute_allowing_reentrant_push() {
        let queue = AsyncQueue::new();
        let log = Arc::new(Mutex::new(Vec::new()));

        let follow_up: CmdGenericPtr = Arc::new(TestCommand {
            kind: "follow",
            id: 20,
            allow_remove: true,
            log: Arc::clone(&log),
        });
        let first: CmdGenericPtr = Arc::new(ReentrantCommand {
            queue: Arc::clone(&queue),
            follow_up,
            log: Arc::clone(&log),
            id: 10,
        });

        queue.push(first, false);
        queue.flush();

        assert!(queue.is_empty());
        assert_eq!(*log.lock().unwrap(), vec![10, 20]);
    }

    #[test]
    fn instance_starts_10ms_repeating_timer_and_cmd_flush_drains_queue() {
        let state = Arc::new(MockTimerState {
            started_count: AtomicUsize::new(0),
            stopped_count: AtomicUsize::new(0),
            last_delay_ms: Mutex::new(None),
            callback: Mutex::new(None),
        });
        let factory = Arc::new(MockTimerFactory {
            state: Arc::clone(&state),
        });
        let intf = SkinIntf::with_timer_factory(factory);

        let q1 = AsyncQueue::instance(&intf).expect("instance creation should succeed");
        let q2 = AsyncQueue::instance(&intf).expect("singleton instance should be reused");
        assert!(Arc::ptr_eq(&q1, &q2));
        assert!(intf.has_queue());
        assert_eq!(state.started_count.load(Ordering::SeqCst), 1);
        assert_eq!(
            *state.last_delay_ms.lock().unwrap(),
            Some((ASYNC_QUEUE_FLUSH_INTERVAL_MS, ASYNC_QUEUE_FLUSH_ONE_SHOT))
        );
        assert_eq!(ASYNC_QUEUE_FLUSH_INTERVAL_TICK, 10_000);

        let executed = Arc::new(AtomicBool::new(false));
        struct FlagCmd(Arc<AtomicBool>);
        impl SkinCommand for FlagCmd {
            fn execute(&self) {
                self.0.store(true, Ordering::SeqCst);
            }
            fn cmd_type(&self) -> &str {
                "flag"
            }
        }
        q1.push(Arc::new(FlagCmd(Arc::clone(&executed))), true);

        let cb = state
            .callback
            .lock()
            .unwrap()
            .as_ref()
            .expect("timer callback registered")
            .clone();
        assert_eq!(cb.cmd_type(), CMD_FLUSH_TYPE);
        cb.execute();
        assert!(executed.load(Ordering::SeqCst));
        assert!(q1.is_empty());

        drop(q1);
        drop(q2);
        AsyncQueue::destroy(&intf);
        assert!(!intf.has_queue());
        assert_eq!(state.stopped_count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn explicit_remove_filters_only_matching_type() {
        let queue = AsyncQueue::new();
        let log = Arc::new(Mutex::new(Vec::new()));

        let k1: CmdGenericPtr = Arc::new(TestCommand {
            kind: "seek",
            id: 1,
            allow_remove: true,
            log: Arc::clone(&log),
        });
        let k2: CmdGenericPtr = Arc::new(TestCommand {
            kind: "volume",
            id: 2,
            allow_remove: true,
            log: Arc::clone(&log),
        });
        let probe: CmdGenericPtr = Arc::new(TestCommand {
            kind: "seek",
            id: 99,
            allow_remove: true,
            log: Arc::clone(&log),
        });

        queue.push(k1, false);
        queue.push(k2, false);
        queue.remove("seek", &probe);
        assert_eq!(queue.len(), 1);

        queue.flush();
        assert_eq!(*log.lock().unwrap(), vec![2]);
    }
}
