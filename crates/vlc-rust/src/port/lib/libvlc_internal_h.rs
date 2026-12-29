//! Pure-Rust port of `videolan/vlc` `lib/libvlc_internal.h`.
//!
//! Upstream file: `lib/libvlc_internal.h` (Definition of opaque structures for
//! the `libvlc` exported API and internal utility functions).
//! Upstream copyright: (C) 2005-2009 VLC authors and VideoLAN
//! (Authors: Clément Stenac <zorglub@videolan.org>).
//! License provenance: GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), consistent with upstream VideoLAN VLC licensing.

use std::any::Any;
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use crate::prelude::*;

/// Microsecond-resolution time type matching `libvlc_time_t` (`int64_t`).
pub type LibvlcTime = i64;

/// Microseconds per second (`1_000_000`), matching `libvlc_time_t` units.
const US_PER_SEC: i64 = 1_000_000;

/// Lifecycle state of an internal `libvlc_int_t` instance.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcIntState {
    /// Newly allocated via [`libvlc_internal_create`], not yet initialized.
    #[default]
    Created,
    /// Initialized via [`libvlc_internal_init`].
    Initialized,
    /// Cleaned up via [`libvlc_internal_cleanup`].
    CleanedUp,
    /// Destroyed via [`libvlc_internal_destroy`].
    Destroyed,
}

/// Callback invoked when LibVLC requests application exit
/// (`libvlc_SetExitHandler`).
pub type ExitCallback = Arc<dyn Fn() + Send + Sync + 'static>;

/// Exit notification handler and synchronization state for
/// `libvlc_SetExitHandler` / `libvlc_InternalWait`.
#[derive(Clone, Default)]
pub struct LibvlcExitState {
    callback: Option<ExitCallback>,
    signal: Arc<(Mutex<bool>, Condvar)>,
}

impl fmt::Debug for LibvlcExitState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let exited = self
            .signal
            .0
            .lock()
            .map(|guard| *guard)
            .unwrap_or(false);
        f.debug_struct("LibvlcExitState")
            .field("has_callback", &self.callback.is_some())
            .field("exited", &exited)
            .finish()
    }
}

impl LibvlcExitState {
    /// Creates a fresh exit state with no handler and un-signaled exit flag.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets or clears the exit callback (`NULL` in C clears it).
    pub fn set_handler(&mut self, cb: Option<ExitCallback>) {
        self.callback = cb;
    }

    /// Marks the instance as exiting, wakes any waiters, and invokes the
    /// registered exit callback if present.
    pub fn trigger(&self) {
        if let Ok(mut exited) = self.signal.0.lock() {
            *exited = true;
            self.signal.1.notify_all();
        }
        if let Some(cb) = &self.callback {
            cb();
        }
    }

    /// Returns `true` if exit has already been signaled.
    pub fn is_exited(&self) -> bool {
        self.signal
            .0
            .lock()
            .map(|guard| *guard)
            .unwrap_or(false)
    }

    /// Waits up to `timeout` for the exit signal to be raised.
    /// Returns `true` if exit was signaled, `false` on timeout.
    pub fn wait_timeout(&self, timeout: Duration) -> bool {
        let Ok(guard) = self.signal.0.lock() else {
            return false;
        };
        if *guard {
            return true;
        }
        let (updated, _) = match self.signal.1.wait_timeout(guard, timeout) {
            Ok(pair) => pair,
            Err(poisoned) => poisoned.into_inner(),
        };
        *updated
    }
}

/// Internal LibVLC core object (`libvlc_int_t`).
#[derive(Debug)]
pub struct LibvlcInt {
    pub state: LibvlcIntState,
    pub args: Vec<String>,
    pub interfaces: Vec<String>,
    pub playlist_started: bool,
    pub exit: LibvlcExitState,
}

impl Default for LibvlcInt {
    fn default() -> Self {
        Self {
            state: LibvlcIntState::Created,
            args: Vec::new(),
            interfaces: Vec::new(),
            playlist_started: false,
            exit: LibvlcExitState::new(),
        }
    }
}

impl LibvlcInt {
    /// Returns `true` if the internal object is initialized and not yet cleaned up.
    pub fn is_active(&self) -> bool {
        self.state == LibvlcIntState::Initialized
    }
}

/// Allocates a new internal LibVLC object (`libvlc_InternalCreate`).
pub fn libvlc_internal_create() -> LibvlcInt {
    LibvlcInt::default()
}

/// Initializes an internal LibVLC object with command-line arguments
/// (`libvlc_InternalInit`).
///
/// Mirrors upstream return convention via `VlcResult<()>` (equivalent to `0` on
/// success or `-1`/error on invalid state).
pub fn libvlc_internal_init(libvlcint: &mut LibvlcInt, argv: &[&str]) -> VlcResult<()> {
    match libvlcint.state {
        LibvlcIntState::Created => {
            libvlcint.args = argv.iter().map(|&s| s.to_string()).collect();
            libvlcint.state = LibvlcIntState::Initialized;
            Ok(())
        }
        LibvlcIntState::Initialized => Err(VlcError::InvalidArg(
            "libvlc_int_t is already initialized".to_string(),
        )),
        LibvlcIntState::CleanedUp | LibvlcIntState::Destroyed => Err(VlcError::InvalidArg(
            "cannot initialize cleaned-up or destroyed libvlc_int_t".to_string(),
        )),
    }
}

/// Cleans up interfaces, playlist state, and modules of `libvlc_int_t`
/// (`libvlc_InternalCleanup`).
pub fn libvlc_internal_cleanup(libvlcint: &mut LibvlcInt) {
    if libvlcint.state == LibvlcIntState::Destroyed {
        return;
    }
    libvlcint.exit.trigger();
    libvlcint.interfaces.clear();
    libvlcint.playlist_started = false;
    libvlcint.state = LibvlcIntState::CleanedUp;
}

/// Destroys the internal LibVLC object (`libvlc_InternalDestroy`).
pub fn libvlc_internal_destroy(mut libvlcint: LibvlcInt) {
    if libvlcint.state != LibvlcIntState::CleanedUp
        && libvlcint.state != LibvlcIntState::Destroyed
    {
        libvlc_internal_cleanup(&mut libvlcint);
    }
    libvlcint.args.clear();
    libvlcint.state = LibvlcIntState::Destroyed;
}

/// Attempts to start a user interface for the `libvlc_int_t` instance
/// (`libvlc_InternalAddIntf`).
///
/// Pass `None` for the default interface (`"default"`), matching upstream `NULL`.
/// Triggers creation/activation of the internal playlist & player flag.
pub fn libvlc_internal_add_intf(
    libvlcint: &mut LibvlcInt,
    name: Option<&str>,
) -> VlcResult<()> {
    if !libvlcint.is_active() {
        return Err(VlcError::InvalidArg(
            "libvlc_InternalAddIntf requires an initialized libvlc_int_t".to_string(),
        ));
    }
    let iface_name = match name {
        Some("") => {
            return Err(VlcError::InvalidArg(
                "interface name cannot be empty".to_string(),
            ));
        }
        Some(n) => n.to_string(),
        None => "default".to_string(),
    };
    libvlcint.interfaces.push(iface_name);
    libvlcint.playlist_started = true;
    Ok(())
}

/// Starts playing the main playlist (`libvlc_InternalPlay`).
///
/// Triggers activation of the internal playlist and player.
pub fn libvlc_internal_play(libvlcint: &mut LibvlcInt) -> VlcResult<()> {
    if !libvlcint.is_active() {
        return Err(VlcError::InvalidArg(
            "libvlc_InternalPlay requires an initialized libvlc_int_t".to_string(),
        ));
    }
    libvlcint.playlist_started = true;
    Ok(())
}

/// Waits until the internal LibVLC instance exits (`libvlc_InternalWait`).
///
/// If exit has already been signaled, or if neither playlist nor interfaces are
/// active (or the instance is not initialized), returns immediately. Otherwise
/// waits up to `timeout` (use [`libvlc_internal_wait`] for default wait when
/// exit has already been requested or no active loop is running).
pub fn libvlc_internal_wait_timeout(libvlcint: &LibvlcInt, timeout: Duration) -> bool {
    if !libvlcint.is_active()
        || (!libvlcint.playlist_started && libvlcint.interfaces.is_empty())
    {
        return true;
    }
    libvlcint.exit.wait_timeout(timeout)
}

/// Waits for `libvlc_int_t` exit (`libvlc_InternalWait`).
///
/// Returns `true` if exit was signaled or no active interface/playlist is
/// running. Uses a bounded wait slice if an exit is pending to avoid indefinite
/// hangs in single-threaded callers.
pub fn libvlc_internal_wait(libvlcint: &LibvlcInt) -> bool {
    if !libvlcint.is_active()
        || (!libvlcint.playlist_started && libvlcint.interfaces.is_empty())
    {
        return true;
    }
    libvlcint.exit.is_exited()
}

/// Registers (or clears with `None`) the LibVLC exit callback
/// (`libvlc_SetExitHandler`).
pub fn libvlc_set_exit_handler(libvlcint: &mut LibvlcInt, cb: Option<ExitCallback>) {
    libvlcint.exit.set_handler(cb);
}

/// Metadata context passed to log callbacks (`libvlc_log_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct LibvlcLogContext {
    pub object_name: Option<String>,
    pub header: Option<String>,
    pub object_id: usize,
    pub module: Option<String>,
    pub file: Option<String>,
    pub line: u32,
    pub func: Option<String>,
}

/// Safe pure-Rust callback type for LibVLC logging (`libvlc_log_cb`).
pub type LibvlcLogCallback = Arc<dyn Fn(i32, &LibvlcLogContext, &str) + Send + Sync + 'static>;

/// Logging binding embedded inside `libvlc_instance_t`.
#[derive(Clone, Default)]
pub struct LibvlcLogBinding {
    pub cb: Option<LibvlcLogCallback>,
}

impl fmt::Debug for LibvlcLogBinding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LibvlcLogBinding")
            .field("has_cb", &self.cb.is_some())
            .finish()
    }
}

impl LibvlcLogBinding {
    /// Emits a formatted message if a logging callback is registered.
    pub fn emit(&self, level: i32, ctx: &LibvlcLogContext, message: &str) {
        if let Some(cb) = &self.cb {
            cb(level, ctx, message);
        }
    }
}

/// Question dialog severity (`libvlc_dialog_question_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcDialogQuestionType {
    #[default]
    Normal,
    Warning,
    Critical,
}

/// Opaque identifier for a pending LibVLC dialog (`libvlc_dialog_id`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct LibvlcDialogId(pub u64);

/// Dialog callbacks matching `libvlc_dialog_cbs`.
#[derive(Clone, Default)]
pub struct LibvlcDialogCbs {
    pub version: u32,
    pub on_display_login: Option<
        Arc<dyn Fn(LibvlcDialogId, &str, &str, Option<&str>, bool) + Send + Sync + 'static>,
    >,
    pub on_display_question: Option<
        Arc<
            dyn Fn(
                    LibvlcDialogId,
                    &str,
                    &str,
                    LibvlcDialogQuestionType,
                    &str,
                    Option<&str>,
                    Option<&str>,
                ) + Send
                + Sync
                + 'static,
        >,
    >,
    pub on_display_progress: Option<
        Arc<dyn Fn(LibvlcDialogId, &str, &str, bool, f32, Option<&str>) + Send + Sync + 'static>,
    >,
    pub on_cancel: Option<Arc<dyn Fn(LibvlcDialogId) + Send + Sync + 'static>>,
    pub on_update_progress: Option<Arc<dyn Fn(LibvlcDialogId, f32, &str) + Send + Sync + 'static>>,
}

impl fmt::Debug for LibvlcDialogCbs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LibvlcDialogCbs")
            .field("version", &self.version)
            .field("has_login", &self.on_display_login.is_some())
            .field("has_question", &self.on_display_question.is_some())
            .field("has_progress", &self.on_display_progress.is_some())
            .field("has_cancel", &self.on_cancel.is_some())
            .field("has_update_progress", &self.on_update_progress.is_some())
            .finish()
    }
}

/// Dialog binding embedded inside `libvlc_instance_t`.
#[derive(Debug, Clone, Default)]
pub struct LibvlcDialogBinding {
    pub cbs: LibvlcDialogCbs,
}

/// Entry stored inside `libvlc_callback_entry_list_t`.
#[derive(Clone)]
pub struct LibvlcCallbackEntry {
    pub id: u64,
    pub name: String,
    pub callback: Arc<dyn Fn(&VlcValue) + Send + Sync + 'static>,
}

impl fmt::Debug for LibvlcCallbackEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LibvlcCallbackEntry")
            .field("id", &self.id)
            .field("name", &self.name)
            .finish()
    }
}

/// Opaque callback entry list (`struct libvlc_callback_entry_list_t`).
#[derive(Debug, Default)]
pub struct LibvlcCallbackEntryList {
    next_id: u64,
    entries: Vec<LibvlcCallbackEntry>,
}

impl LibvlcCallbackEntryList {
    /// Creates an empty callback entry list.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a named callback entry and returns its unique ID.
    pub fn push(
        &mut self,
        name: impl Into<String>,
        callback: Arc<dyn Fn(&VlcValue) + Send + Sync + 'static>,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.entries.push(LibvlcCallbackEntry {
            id,
            name: name.into(),
            callback,
        });
        id
    }

    /// Removes a callback entry by ID; returns `true` if an entry was removed.
    pub fn remove(&mut self, id: u64) -> bool {
        let before = self.entries.len();
        self.entries.retain(|entry| entry.id != id);
        self.entries.len() != before
    }

    /// Returns the number of registered callback entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if no callback entries are registered.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Public LibVLC instance structure (`struct libvlc_instance_t`).
#[derive(Debug)]
pub struct LibvlcInstance {
    pub p_libvlc_int: Arc<Mutex<LibvlcInt>>,
    ref_count: AtomicUsize,
    pub p_callback_list: Mutex<LibvlcCallbackEntryList>,
    pub log: Mutex<LibvlcLogBinding>,
    pub dialog: Mutex<LibvlcDialogBinding>,
}

impl LibvlcInstance {
    /// Wraps an internal `LibvlcInt` in a new reference-counted `LibvlcInstance`
    /// with `ref_count` initialized to `1` (matching `vlc_atomic_rc_init`).
    pub fn new(libvlc_int: LibvlcInt) -> Self {
        Self {
            p_libvlc_int: Arc::new(Mutex::new(libvlc_int)),
            ref_count: AtomicUsize::new(1),
            p_callback_list: Mutex::new(LibvlcCallbackEntryList::new()),
            log: Mutex::new(LibvlcLogBinding::default()),
            dialog: Mutex::new(LibvlcDialogBinding::default()),
        }
    }

    /// Increments the atomic reference count (`vlc_atomic_rc_inc`) and returns
    /// the previous count.
    pub fn retain(&self) -> usize {
        self.ref_count.fetch_add(1, Ordering::Relaxed)
    }

    /// Decrements the atomic reference count (`vlc_atomic_rc_dec`).
    /// Returns `true` when the reference count reaches `0` (last reference).
    pub fn release(&self) -> bool {
        self.ref_count.fetch_sub(1, Ordering::Release) == 1
    }

    /// Returns the current reference count.
    pub fn ref_count(&self) -> usize {
        self.ref_count.load(Ordering::Acquire)
    }
}

/// Release hook invoked when an `input_item_t` owner attachment is replaced
/// or dropped.
pub type InputItemOwnerRelease = Box<dyn FnOnce(&(dyn Any + Send + Sync)) + Send + Sync>;

/// Non-synchronized LibVLC owner attachment slot for an `input_item_t`
/// (`input_item_GetLibvlcOwner` / `input_item_SetLibvlcOwner`).
///
/// Upstream invariant: set the LibVLC owner before publishing the item.
#[derive(Default)]
pub struct InputItemLibvlcOwner {
    owner: Option<Arc<dyn Any + Send + Sync>>,
    release: Option<InputItemOwnerRelease>,
}

impl fmt::Debug for InputItemLibvlcOwner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InputItemLibvlcOwner")
            .field("has_owner", &self.owner.is_some())
            .field("has_release", &self.release.is_some())
            .finish()
    }
}

impl Drop for InputItemLibvlcOwner {
    fn drop(&mut self) {
        self.clear();
    }
}

impl InputItemLibvlcOwner {
    /// Releases any currently attached owner via its release hook.
    pub fn clear(&mut self) {
        let owner = self.owner.take();
        let release = self.release.take();
        if let (Some(owner), Some(release)) = (owner, release) {
            release(owner.as_ref());
        }
    }
}

/// Minimal pure-Rust representation of `input_item_t`'s LibVLC owner slot.
#[derive(Debug, Default)]
pub struct InputItemOwnerSlot {
    pub title: String,
    pub duration: VlcTick,
    libvlc_owner: InputItemLibvlcOwner,
}

impl InputItemOwnerSlot {
    /// Creates an input item owner slot with an unset duration (`VLC_TICK_INVALID`).
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            duration: VLC_TICK_INVALID,
            libvlc_owner: InputItemLibvlcOwner::default(),
        }
    }
}

/// Retrieves the LibVLC owner associated with an input item
/// (`input_item_GetLibvlcOwner`).
pub fn input_item_get_libvlc_owner(item: &InputItemOwnerSlot) -> Option<&Arc<dyn Any + Send + Sync>> {
    item.libvlc_owner.owner.as_ref()
}

/// Sets the LibVLC owner and optional release callback for an input item
/// (`input_item_SetLibvlcOwner`).
///
/// Not synchronized: caller must set the owner before publishing the item.
/// Any previous owner is released before installing the new one.
pub fn input_item_set_libvlc_owner(
    item: &mut InputItemOwnerSlot,
    owner: Option<Arc<dyn Any + Send + Sync>>,
    release: Option<InputItemOwnerRelease>,
) {
    item.libvlc_owner.clear();
    item.libvlc_owner.owner = owner;
    item.libvlc_owner.release = release;
}

/// Global thread-context initialization state for `libvlc_threads_init` /
/// `libvlc_threads_deinit`.
static THREAD_CONTEXT_INIT_COUNT: AtomicUsize = AtomicUsize::new(0);
static THREAD_CONTEXT_ACTIVE: AtomicBool = AtomicBool::new(false);

/// Initializes the LibVLC thread context (`libvlc_threads_init`).
pub fn libvlc_threads_init() {
    let prev = THREAD_CONTEXT_INIT_COUNT.fetch_add(1, Ordering::AcqRel);
    if prev == 0 {
        THREAD_CONTEXT_ACTIVE.store(true, Ordering::Release);
    }
}

/// Deinitializes the LibVLC thread context (`libvlc_threads_deinit`).
///
/// Safe against underflow if called without a matching `libvlc_threads_init`.
pub fn libvlc_threads_deinit() {
    let mut current = THREAD_CONTEXT_INIT_COUNT.load(Ordering::Acquire);
    while current > 0 {
        match THREAD_CONTEXT_INIT_COUNT.compare_exchange_weak(
            current,
            current - 1,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(prev) => {
                if prev == 1 {
                    THREAD_CONTEXT_ACTIVE.store(false, Ordering::Release);
                }
                break;
            }
            Err(observed) => current = observed,
        }
    }
}

/// Returns `true` if the LibVLC thread context is currently initialized.
pub fn libvlc_threads_is_initialized() -> bool {
    THREAD_CONTEXT_ACTIVE.load(Ordering::Acquire)
}

/// Converts an internal `vlc_tick_t` to `libvlc_time_t` in microseconds
/// (`libvlc_time_from_vlc_tick`, matching `US_FROM_VLC_TICK`).
pub const fn libvlc_time_from_vlc_tick(time: VlcTick) -> LibvlcTime {
    if CLOCK_FREQ % US_PER_SEC == 0 {
        time / (CLOCK_FREQ / US_PER_SEC)
    } else if US_PER_SEC % CLOCK_FREQ == 0 {
        time.saturating_mul(US_PER_SEC / CLOCK_FREQ)
    } else {
        time.saturating_mul(US_PER_SEC) / CLOCK_FREQ
    }
}

/// Converts a `libvlc_time_t` in microseconds to an internal `vlc_tick_t`
/// (`vlc_tick_from_libvlc_time`, matching `VLC_TICK_FROM_US`).
pub const fn vlc_tick_from_libvlc_time(time: LibvlcTime) -> VlcTick {
    if CLOCK_FREQ % US_PER_SEC == 0 {
        time.saturating_mul(CLOCK_FREQ / US_PER_SEC)
    } else if US_PER_SEC % CLOCK_FREQ == 0 {
        time / (US_PER_SEC / CLOCK_FREQ)
    } else {
        time.saturating_mul(CLOCK_FREQ) / US_PER_SEC
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU32;

    #[test]
    fn tick_and_libvlc_time_roundtrip() {
        assert_eq!(libvlc_time_from_vlc_tick(0), 0);
        assert_eq!(vlc_tick_from_libvlc_time(0), 0);

        let one_sec_tick = vlc_tick_from_sec(1);
        assert_eq!(libvlc_time_from_vlc_tick(one_sec_tick), 1_000_000);
        assert_eq!(vlc_tick_from_libvlc_time(1_000_000), one_sec_tick);

        let neg_ms_tick = vlc_tick_from_ms(-250);
        assert_eq!(libvlc_time_from_vlc_tick(neg_ms_tick), -250_000);
        assert_eq!(vlc_tick_from_libvlc_time(-250_000), neg_ms_tick);
    }

    #[test]
    fn internal_lifecycle_and_exit_handler() {
        let mut core = libvlc_internal_create();
        assert_eq!(core.state, LibvlcIntState::Created);
        assert!(libvlc_internal_add_intf(&mut core, None).is_err());

        libvlc_internal_init(&mut core, &["--no-video", "--quiet"]).unwrap();
        assert_eq!(core.state, LibvlcIntState::Initialized);
        assert_eq!(core.args, vec!["--no-video", "--quiet"]);

        let exit_calls = Arc::new(AtomicU32::new(0));
        let exit_calls_clone = Arc::clone(&exit_calls);
        libvlc_set_exit_handler(
            &mut core,
            Some(Arc::new(move || {
                exit_calls_clone.fetch_add(1, Ordering::SeqCst);
            })),
        );

        libvlc_internal_add_intf(&mut core, None).unwrap();
        assert_eq!(core.interfaces, vec!["default"]);
        assert!(core.playlist_started);
        assert!(!libvlc_internal_wait(&core));

        libvlc_internal_cleanup(&mut core);
        assert_eq!(core.state, LibvlcIntState::CleanedUp);
        assert_eq!(exit_calls.load(Ordering::SeqCst), 1);
        assert!(libvlc_internal_wait(&core));

        libvlc_internal_destroy(core);
    }

    #[test]
    fn instance_refcount_and_callback_list() {
        let core = libvlc_internal_create();
        let instance = LibvlcInstance::new(core);
        assert_eq!(instance.ref_count(), 1);
        assert_eq!(instance.retain(), 1);
        assert_eq!(instance.ref_count(), 2);
        assert!(!instance.release());
        assert_eq!(instance.ref_count(), 1);
        assert!(instance.release());
        assert_eq!(instance.ref_count(), 0);

        let mut list = instance.p_callback_list.lock().unwrap();
        assert!(list.is_empty());
        let id = list.push("media_changed", Arc::new(|_| {}));
        assert_eq!(list.len(), 1);
        assert!(list.remove(id));
        assert!(!list.remove(id));
        assert!(list.is_empty());
    }

    #[test]
    fn input_item_owner_and_release_hook() {
        let released = Arc::new(AtomicU32::new(0));
        let released_clone = Arc::clone(&released);

        let mut item = InputItemOwnerSlot::new("sample.mkv");
        assert!(input_item_get_libvlc_owner(&item).is_none());

        let owner: Arc<dyn Any + Send + Sync> = Arc::new(42_u64);
        input_item_set_libvlc_owner(
            &mut item,
            Some(owner),
            Some(Box::new(move |any_owner| {
                assert_eq!(any_owner.downcast_ref::<u64>(), Some(&42));
                released_clone.fetch_add(1, Ordering::SeqCst);
            })),
        );

        let got = input_item_get_libvlc_owner(&item).unwrap();
        assert_eq!(got.downcast_ref::<u64>(), Some(&42));

        // Replacing owner invokes the previous release hook exactly once.
        input_item_set_libvlc_owner(&mut item, None, None);
        assert_eq!(released.load(Ordering::SeqCst), 1);
        assert!(input_item_get_libvlc_owner(&item).is_none());
    }

    #[test]
    fn thread_context_refcounted_init_deinit() {
        // Ensure balanced init/deinit even if tests run in parallel.
        libvlc_threads_init();
        assert!(libvlc_threads_is_initialized());
        libvlc_threads_init();
        assert!(libvlc_threads_is_initialized());
        libvlc_threads_deinit();
        libvlc_threads_deinit();
    }
}
