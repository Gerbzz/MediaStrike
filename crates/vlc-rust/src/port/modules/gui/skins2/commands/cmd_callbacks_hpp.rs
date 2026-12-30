//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_callbacks.hpp`.
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2009 the VideoLAN team
//! - Authors: Erwan Tulou, JP Dinger
//! - License: GPL-2.0-or-later (compatible with MediaStrike `vlc-rust` LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! Provides callback-dispatching skins2 commands:
//! - [`CmdCallback`]: invokes a `VlcProc`-style callback method with a captured [`VlcValue`].
//! - [`CmdExecuteBlock`]: schedules a blocking callback onto an async command queue and
//!   synchronizes the caller via a mutex + condition variable until execution completes.

use std::any::Any;
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Canonical type identifier returned by [`CmdExecuteBlock::get_type`].
pub const CMD_EXECUTE_BLOCK_TYPE: &str = "CmdExecuteBlock";

/// Error message emitted upstream when [`CmdExecuteBlock`] is invoked in an invalid state.
pub const UNEXPECTED_COMMAND_CALL_MSG: &str = "unexpected command call";

/// Base trait mirroring skins2 `CmdGeneric` (`modules/gui/skins2/commands/cmd_generic.hpp`).
pub trait CmdGeneric: Send + Sync + 'static {
    /// Executes the command's action.
    fn execute(&self) -> VlcResult<()>;

    /// Returns the command type identifier (used for queue deduplication and diagnostics).
    fn get_type(&self) -> &str;

    /// Determines whether an existing queued command of the same type may be removed
    /// when a newer command is pushed with `remove_prev = true`.
    fn check_remove(&self, _other: &dyn CmdGeneric) -> bool {
        true
    }

    /// Returns `self` as [`Any`] for type-safe downcasting from [`CmdGenericPtr`].
    fn as_any(&self) -> &dyn Any;
}

/// Reference-counted polymorphic command handle mirroring `CmdGenericPtr`.
pub type CmdGenericPtr = Arc<dyn CmdGeneric>;

/// Abstract command queue interface mirroring `AsyncQueue::push` in skins2.
pub trait CommandQueue: Send + Sync {
    /// Pushes `cmd` onto the queue, optionally removing earlier commands of the same type.
    fn push(&self, cmd: CmdGenericPtr, remove_prev: bool) -> VlcResult<()>;
}

/// Thread-safe in-memory command queue mirroring `AsyncQueue` (`push` + `flush`).
#[derive(Default)]
pub struct LocalAsyncQueue {
    commands: Mutex<VecDeque<CmdGenericPtr>>,
}

impl LocalAsyncQueue {
    /// Creates an empty [`LocalAsyncQueue`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of commands currently queued.
    pub fn len(&self) -> usize {
        self.commands.lock().map(|q| q.len()).unwrap_or(0)
    }

    /// Returns `true` if no commands are currently queued.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Drains all queued commands in FIFO order and executes each one.
    pub fn flush(&self) -> VlcResult<usize> {
        let drained: VecDeque<CmdGenericPtr> = {
            let mut queue = self
                .commands
                .lock()
                .map_err(|_| VlcError::Generic("async queue lock poisoned".to_owned()))?;
            std::mem::take(&mut *queue)
        };

        let count = drained.len();
        for cmd in drained {
            cmd.execute()?;
        }
        Ok(count)
    }
}

impl CommandQueue for LocalAsyncQueue {
    fn push(&self, cmd: CmdGenericPtr, remove_prev: bool) -> VlcResult<()> {
        let mut queue = self
            .commands
            .lock()
            .map_err(|_| VlcError::Generic("async queue lock poisoned".to_owned()))?;

        if remove_prev {
            let cmd_type = cmd.get_type().to_owned();
            queue.retain(|existing| {
                !(existing.get_type() == cmd_type && existing.check_remove(cmd.as_ref()))
            });
        }

        queue.push_back(cmd);
        Ok(())
    }
}

/// Callback function pointer type executed by [`CmdCallback`] against a `VlcProc`-like target.
pub type ProcCallbackFn<P> = fn(&P, VlcValue);

/// Resolver function mirroring `VlcProc::instance(intf_thread_t *)`.
pub type ProcResolverFn<I, P> = Arc<dyn Fn(&I) -> Option<Arc<P>> + Send + Sync>;

/// Command that invokes a `VlcProc` callback method with a stored [`VlcValue`].
///
/// Mirrors upstream `CmdCallback` in `modules/gui/skins2/commands/cmd_callbacks.hpp`.
pub struct CmdCallback<I, P>
where
    I: Send + Sync + 'static,
    P: Send + Sync + 'static,
{
    intf: Arc<I>,
    new_val: VlcValue,
    label: String,
    resolve_proc: ProcResolverFn<I, P>,
    pf_execute: Option<ProcCallbackFn<P>>,
}

impl<I, P> CmdCallback<I, P>
where
    I: Send + Sync + 'static,
    P: Send + Sync + 'static,
{
    /// Creates a new [`CmdCallback`] using a custom `VlcProc` resolver.
    pub fn new(
        intf: Arc<I>,
        new_val: VlcValue,
        pf_execute: Option<ProcCallbackFn<P>>,
        label: impl Into<String>,
        resolve_proc: ProcResolverFn<I, P>,
    ) -> Self {
        Self {
            intf,
            new_val,
            label: label.into(),
            resolve_proc,
            pf_execute,
        }
    }

    /// Returns a reference to the interface context (`getIntf()`).
    pub fn intf(&self) -> &Arc<I> {
        &self.intf
    }

    /// Returns the captured [`VlcValue`] passed to the callback upon execution.
    pub fn new_val(&self) -> &VlcValue {
        &self.new_val
    }
}

impl<P> CmdCallback<(), P>
where
    P: Send + Sync + 'static,
{
    /// Convenience constructor when the `VlcProc` target instance is already available.
    pub fn from_instance(
        proc_instance: Option<Arc<P>>,
        new_val: VlcValue,
        pf_execute: Option<ProcCallbackFn<P>>,
        label: impl Into<String>,
    ) -> Self {
        let resolver: ProcResolverFn<(), P> = Arc::new(move |_| proc_instance.clone());
        Self::new(Arc::new(()), new_val, pf_execute, label, resolver)
    }
}

impl<I, P> CmdGeneric for CmdCallback<I, P>
where
    I: Send + Sync + 'static,
    P: Send + Sync + 'static,
{
    fn execute(&self) -> VlcResult<()> {
        let Some(func) = self.pf_execute else {
            return Ok(());
        };
        let Some(proc_instance) = (self.resolve_proc)(&self.intf) else {
            return Err(VlcError::NoObj);
        };
        func(&proc_instance, self.new_val.clone());
        Ok(())
    }

    fn get_type(&self) -> &str {
        &self.label
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Callback function pointer type executed by [`CmdExecuteBlock`].
pub type ExecuteBlockFn<I, O> = fn(&I, &O);

#[derive(Debug, Default)]
struct ExecuteBlockState {
    executing: bool,
}

/// Synchronous-barrier command that schedules work on an [`CommandQueue`] and blocks
/// the caller until the command finishes executing on the queue consumer thread.
///
/// Mirrors upstream `CmdExecuteBlock` in `modules/gui/skins2/commands/cmd_callbacks.hpp`.
pub struct CmdExecuteBlock<I, O>
where
    I: Send + Sync + 'static,
    O: Send + Sync + 'static,
{
    intf: Arc<I>,
    obj: Option<Arc<O>>,
    pf_func: Option<ExecuteBlockFn<I, O>>,
    state: Mutex<ExecuteBlockState>,
    wait: Condvar,
}

impl<I, O> CmdExecuteBlock<I, O>
where
    I: Send + Sync + 'static,
    O: Send + Sync + 'static,
{
    /// Creates a new [`CmdExecuteBlock`] with an interface handle, target object, and function.
    pub fn new(
        intf: Arc<I>,
        obj: Option<Arc<O>>,
        pf_func: Option<ExecuteBlockFn<I, O>>,
    ) -> Self {
        Self {
            intf,
            obj,
            pf_func,
            state: Mutex::new(ExecuteBlockState { executing: false }),
            wait: Condvar::new(),
        }
    }

    /// Returns a reference to the interface context (`getIntf()`).
    pub fn intf(&self) -> &Arc<I> {
        &self.intf
    }

    /// Returns whether this command is currently queued/executing.
    pub fn is_executing(&self) -> bool {
        self.state.lock().map(|s| s.executing).unwrap_or(false)
    }

    /// Enqueues `cmd` onto `queue` with `remove_prev = false` and blocks until
    /// [`CmdGeneric::execute`] completes.
    pub fn execute_wait(cmd: &Arc<Self>, queue: &dyn CommandQueue) -> VlcResult<()> {
        let generic: CmdGenericPtr = Arc::clone(cmd) as CmdGenericPtr;
        cmd.execute_wait_inner(generic, queue, None)
    }

    /// Enqueues `cmd` (expected to be a [`CmdExecuteBlock<I, O>`]) onto `queue` and blocks
    /// until execution completes. Mirrors `CmdExecuteBlock::executeWait(const CmdGenericPtr&)`.
    pub fn execute_wait_dyn(cmd: &CmdGenericPtr, queue: &dyn CommandQueue) -> VlcResult<()> {
        let concrete = cmd
            .as_any()
            .downcast_ref::<Self>()
            .ok_or_else(|| VlcError::InvalidArg("command is not a CmdExecuteBlock".to_owned()))?;
        concrete.execute_wait_inner(Arc::clone(cmd), queue, None)
    }

    /// Enqueues `cmd` onto `queue` and waits up to `timeout` for execution to complete.
    pub fn execute_wait_timeout(
        cmd: &Arc<Self>,
        queue: &dyn CommandQueue,
        timeout: Duration,
    ) -> VlcResult<()> {
        let generic: CmdGenericPtr = Arc::clone(cmd) as CmdGenericPtr;
        cmd.execute_wait_inner(generic, queue, Some(timeout))
    }

    fn execute_wait_inner(
        &self,
        generic_cmd: CmdGenericPtr,
        queue: &dyn CommandQueue,
        timeout: Option<Duration>,
    ) -> VlcResult<()> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("execute block lock poisoned".to_owned()))?;

        if self.obj.is_none() || self.pf_func.is_none() || state.executing {
            return Err(VlcError::Generic(UNEXPECTED_COMMAND_CALL_MSG.to_owned()));
        }

        queue.push(generic_cmd, false)?;
        state.executing = true;

        match timeout {
            None => {
                let _guard = self
                    .wait
                    .wait_while(state, |s| s.executing)
                    .map_err(|_| VlcError::Generic("execute block lock poisoned".to_owned()))?;
                Ok(())
            }
            Some(dur) => {
                let deadline = Instant::now() + dur;
                while state.executing {
                    let now = Instant::now();
                    if now >= deadline {
                        return Err(VlcError::Timeout);
                    }
                    let (next_state, wait_res) = self
                        .wait
                        .wait_timeout_while(state, deadline - now, |s| s.executing)
                        .map_err(|_| VlcError::Generic("execute block lock poisoned".to_owned()))?;
                    state = next_state;
                    if state.executing && wait_res.timed_out() {
                        return Err(VlcError::Timeout);
                    }
                }
                Ok(())
            }
        }
    }
}

impl<I, O> CmdGeneric for CmdExecuteBlock<I, O>
where
    I: Send + Sync + 'static,
    O: Send + Sync + 'static,
{
    fn execute(&self) -> VlcResult<()> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("execute block lock poisoned".to_owned()))?;

        let (Some(obj), Some(func)) = (&self.obj, self.pf_func) else {
            return Err(VlcError::Generic(UNEXPECTED_COMMAND_CALL_MSG.to_owned()));
        };

        if !state.executing {
            return Err(VlcError::Generic(UNEXPECTED_COMMAND_CALL_MSG.to_owned()));
        }

        func(&self.intf, obj);
        state.executing = false;
        self.wait.notify_one();
        Ok(())
    }

    fn get_type(&self) -> &str {
        CMD_EXECUTE_BLOCK_TYPE
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};

    struct MockProc {
        calls: AtomicUsize,
        last_int: AtomicI64,
    }

    impl MockProc {
        fn new() -> Self {
            Self {
                calls: AtomicUsize::new(0),
                last_int: AtomicI64::new(0),
            }
        }

        fn on_value_changed(&self, val: VlcValue) {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if let VlcValue::Int(v) = val {
                self.last_int.store(v, Ordering::SeqCst);
            }
        }
    }

    struct SignalingQueue {
        inner: LocalAsyncQueue,
        ready: Mutex<bool>,
        cv: Condvar,
    }

    impl SignalingQueue {
        fn new() -> Self {
            Self {
                inner: LocalAsyncQueue::new(),
                ready: Mutex::new(false),
                cv: Condvar::new(),
            }
        }

        fn wait_and_flush(&self, timeout: Duration) -> VlcResult<usize> {
            let guard = self.ready.lock().expect("ready mutex poisoned");
            let (mut guard, res) = self
                .cv
                .wait_timeout_while(guard, timeout, |r| !*r)
                .expect("ready mutex poisoned");
            if !*guard && res.timed_out() {
                return Err(VlcError::Timeout);
            }
            *guard = false;
            drop(guard);
            self.inner.flush()
        }
    }

    impl CommandQueue for SignalingQueue {
        fn push(&self, cmd: CmdGenericPtr, remove_prev: bool) -> VlcResult<()> {
            self.inner.push(cmd, remove_prev)?;
            let mut ready = self.ready.lock().expect("ready mutex poisoned");
            *ready = true;
            self.cv.notify_one();
            Ok(())
        }
    }

    #[test]
    fn cmd_callback_executes_and_handles_null_guards() {
        let proc_inst = Arc::new(MockProc::new());
        let cmd = CmdCallback::from_instance(
            Some(Arc::clone(&proc_inst)),
            VlcValue::Int(42),
            Some(MockProc::on_value_changed),
            "CmdOnVolumeChanged",
        );

        assert_eq!(cmd.get_type(), "CmdOnVolumeChanged");
        assert_eq!(cmd.new_val(), &VlcValue::Int(42));
        cmd.execute().expect("valid callback should succeed");
        assert_eq!(proc_inst.calls.load(Ordering::SeqCst), 1);
        assert_eq!(proc_inst.last_int.load(Ordering::SeqCst), 42);

        // Null function pointer is an intentional no-op upstream.
        let noop_cmd = CmdCallback::from_instance(
            Some(Arc::clone(&proc_inst)),
            VlcValue::Int(99),
            None,
            "CmdNoop",
        );
        noop_cmd.execute().expect("null callback should be a no-op");
        assert_eq!(proc_inst.calls.load(Ordering::SeqCst), 1);

        // Missing VlcProc instance returns VlcError::NoObj.
        let missing_proc = CmdCallback::<(), MockProc>::from_instance(
            None,
            VlcValue::Bool(true),
            Some(MockProc::on_value_changed),
            "CmdMissingProc",
        );
        assert_eq!(missing_proc.execute(), Err(VlcError::NoObj));
    }

    #[test]
    fn cmd_execute_block_rejects_invalid_states() {
        let intf = Arc::new(7u32);
        let obj = Arc::new(AtomicBool::new(false));
        let queue = LocalAsyncQueue::new();

        fn noop_block(_intf: &u32, _obj: &AtomicBool) {}

        // Calling execute() directly without execute_wait() fails.
        let cmd = Arc::new(CmdExecuteBlock::new(
            Arc::clone(&intf),
            Some(Arc::clone(&obj)),
            Some(noop_block),
        ));
        assert_eq!(cmd.get_type(), CMD_EXECUTE_BLOCK_TYPE);
        assert!(!cmd.is_executing());
        assert_eq!(
            cmd.execute(),
            Err(VlcError::Generic(UNEXPECTED_COMMAND_CALL_MSG.to_owned()))
        );

        // Missing object or missing function fails execute_wait().
        let no_obj: Arc<CmdExecuteBlock<u32, AtomicBool>> =
            Arc::new(CmdExecuteBlock::new(Arc::clone(&intf), None, Some(noop_block)));
        assert_eq!(
            CmdExecuteBlock::execute_wait_timeout(&no_obj, &queue, Duration::from_millis(50)),
            Err(VlcError::Generic(UNEXPECTED_COMMAND_CALL_MSG.to_owned()))
        );

        let no_fn = Arc::new(CmdExecuteBlock::new(intf, Some(obj), None));
        assert_eq!(
            CmdExecuteBlock::execute_wait_timeout(&no_fn, &queue, Duration::from_millis(50)),
            Err(VlcError::Generic(UNEXPECTED_COMMAND_CALL_MSG.to_owned()))
        );
    }

    #[test]
    fn cmd_execute_block_wait_synchronizes_with_queue_consumer() {
        fn record_call(intf: &u32, obj: &AtomicI64) {
            obj.store(i64::from(*intf) * 10, Ordering::SeqCst);
        }

        let intf = Arc::new(21u32);
        let obj = Arc::new(AtomicI64::new(0));
        let queue = Arc::new(SignalingQueue::new());
        let cmd = Arc::new(CmdExecuteBlock::new(
            intf,
            Some(Arc::clone(&obj)),
            Some(record_call),
        ));

        let queue_worker = Arc::clone(&queue);
        let handle = std::thread::spawn(move || queue_worker.wait_and_flush(Duration::from_millis(500)));

        CmdExecuteBlock::execute_wait_timeout(&cmd, queue.as_ref(), Duration::from_millis(500))
            .expect("execute_wait_timeout should complete when consumer flushes");

        let flushed = handle
            .join()
            .expect("consumer thread panicked")
            .expect("consumer flush failed");
        assert_eq!(flushed, 1);
        assert_eq!(obj.load(Ordering::SeqCst), 210);
        assert!(!cmd.is_executing());
    }

    #[test]
    fn execute_wait_dyn_validates_type_and_queue_deduplicates_when_requested() {
        let queue = LocalAsyncQueue::new();
        let proc_inst = Arc::new(MockProc::new());

        let cb1: CmdGenericPtr = Arc::new(CmdCallback::from_instance(
            Some(Arc::clone(&proc_inst)),
            VlcValue::Int(1),
            Some(MockProc::on_value_changed),
            "SameType",
        ));
        let cb2: CmdGenericPtr = Arc::new(CmdCallback::from_instance(
            Some(Arc::clone(&proc_inst)),
            VlcValue::Int(2),
            Some(MockProc::on_value_changed),
            "SameType",
        ));

        // Wrong concrete command type passed to execute_wait_dyn returns InvalidArg.
        let err = CmdExecuteBlock::<u32, u32>::execute_wait_dyn(&cb1, &queue);
        assert!(matches!(err, Err(VlcError::InvalidArg(_))));

        // remove_prev = true replaces earlier command of the same type.
        queue.push(cb1, true).expect("push cb1");
        queue.push(cb2, true).expect("push cb2");
        assert_eq!(queue.len(), 1);
        assert_eq!(queue.flush().expect("flush"), 1);
        assert_eq!(proc_inst.calls.load(Ordering::SeqCst), 1);
        assert_eq!(proc_inst.last_int.load(Ordering::SeqCst), 2);
    }
}
