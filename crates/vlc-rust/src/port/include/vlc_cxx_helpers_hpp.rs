//! Pure-Rust port of `videolan/vlc` `include/vlc_cxx_helpers.hpp`.
//!
//! Original C++ helpers Copyright (C) 1998-2018 VLC authors and VideoLAN
//! (Hugo Beauzée-Luyssen), licensed under LGPL-2.1-or-later / GPL-2.0-or-later.
//!
//! Provides:
//! - RAII ownership wrappers with custom releasers (`VlcOwnedPtr`, `VlcOwnedArray`,
//!   `wrap_cptr`, `wrap_carray`)
//! - Shared hold/release smart wrapper (`VlcSharedDataPtr`, `VlcDynSharedDataPtr`,
//!   `SharedDataOps`)
//! - Synchronization helpers (`threads::VlcMutex`, `threads::VlcMutexLocker`,
//!   `threads::VlcConditionVariable`, `threads::VlcSemaphore`)
//! - RAII parsed URL wrapper (`VlcUrl`, `InvalidUrlError`)

use std::fmt;
use std::marker::PhantomData;
use std::ops::{Index, IndexMut};

use crate::prelude::VlcError;

// ============================================================================
// Memory management helpers (vlc::wrap_cptr / vlc::wrap_carray)
// ============================================================================

/// Default releaser equivalent to `free()` in C: simply drops the owned value.
pub fn default_drop_releaser<T>(value: T) {
    drop(value);
}

/// RAII wrapper owning an optional resource `T` and releasing it with a custom
/// releaser `R` when dropped or reset.
///
/// Mirrors `std::unique_ptr<T, R>` returned by `vlc::wrap_cptr`.
pub struct VlcOwnedPtr<T, R>
where
    R: FnMut(T),
{
    value: Option<T>,
    releaser: R,
}

impl<T, R> VlcOwnedPtr<T, R>
where
    R: FnMut(T),
{
    /// Wraps an optional value with a custom releaser.
    pub fn new(value: Option<T>, releaser: R) -> Self {
        Self { value, releaser }
    }

    /// Wraps a present value with a custom releaser.
    pub fn wrap(value: T, releaser: R) -> Self {
        Self {
            value: Some(value),
            releaser,
        }
    }

    /// Creates an empty (`None`) wrapper with the given releaser.
    pub fn null(releaser: R) -> Self {
        Self {
            value: None,
            releaser,
        }
    }

    /// Returns `true` if no value is currently held.
    pub fn is_null(&self) -> bool {
        self.value.is_none()
    }

    /// Returns `true` if a value is currently held.
    pub fn is_some(&self) -> bool {
        self.value.is_some()
    }

    /// Borrows the held value, if present.
    pub fn get(&self) -> Option<&T> {
        self.value.as_ref()
    }

    /// Mutably borrows the held value, if present.
    pub fn get_mut(&mut self) -> Option<&mut T> {
        self.value.as_mut()
    }

    /// Releases ownership of the held value to the caller without invoking
    /// the releaser (analogous to `std::unique_ptr::release`).
    pub fn take(&mut self) -> Option<T> {
        self.value.take()
    }

    /// Replaces the held value, releasing any previously held value first.
    pub fn reset(&mut self, new_value: Option<T>) {
        if let Some(old) = self.value.take() {
            (self.releaser)(old);
        }
        self.value = new_value;
    }
}

impl<T, R> Drop for VlcOwnedPtr<T, R>
where
    R: FnMut(T),
{
    fn drop(&mut self) {
        if let Some(val) = self.value.take() {
            (self.releaser)(val);
        }
    }
}

impl<T: fmt::Debug, R: FnMut(T)> fmt::Debug for VlcOwnedPtr<T, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcOwnedPtr")
            .field("value", &self.value)
            .finish()
    }
}

/// RAII wrapper owning an optional array buffer `Vec<T>` and releasing it with
/// a custom releaser `R` when dropped or reset.
///
/// Mirrors `std::unique_ptr<T[], R>` returned by `vlc::wrap_carray`.
pub struct VlcOwnedArray<T, R>
where
    R: FnMut(Vec<T>),
{
    items: Option<Vec<T>>,
    releaser: R,
}

impl<T, R> VlcOwnedArray<T, R>
where
    R: FnMut(Vec<T>),
{
    /// Wraps an optional array buffer with a custom releaser.
    pub fn new(items: Option<Vec<T>>, releaser: R) -> Self {
        Self { items, releaser }
    }

    /// Wraps a `Vec<T>` with a custom releaser.
    pub fn wrap(items: Vec<T>, releaser: R) -> Self {
        Self {
            items: Some(items),
            releaser,
        }
    }

    /// Returns `true` if no buffer is currently held.
    pub fn is_null(&self) -> bool {
        self.items.is_none()
    }

    /// Returns the number of elements, or `0` if empty/null.
    pub fn len(&self) -> usize {
        self.items.as_ref().map_or(0, Vec::len)
    }

    /// Returns `true` if null or zero-length.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Borrows the underlying slice if present.
    pub fn as_slice(&self) -> Option<&[T]> {
        self.items.as_deref()
    }

    /// Mutably borrows the underlying slice if present.
    pub fn as_mut_slice(&mut self) -> Option<&mut [T]> {
        self.items.as_deref_mut()
    }

    /// Transfers ownership of the buffer out without invoking the releaser.
    pub fn take(&mut self) -> Option<Vec<T>> {
        self.items.take()
    }

    /// Replaces the held buffer, invoking the releaser on any prior buffer.
    pub fn reset(&mut self, new_items: Option<Vec<T>>) {
        if let Some(old) = self.items.take() {
            (self.releaser)(old);
        }
        self.items = new_items;
    }
}

impl<T, R> Index<usize> for VlcOwnedArray<T, R>
where
    R: FnMut(Vec<T>),
{
    type Output = T;

    fn index(&self, index: usize) -> &Self::Output {
        &self.items.as_ref().expect("VlcOwnedArray is null")[index]
    }
}

impl<T, R> IndexMut<usize> for VlcOwnedArray<T, R>
where
    R: FnMut(Vec<T>),
{
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        &mut self.items.as_mut().expect("VlcOwnedArray is null")[index]
    }
}

impl<T, R> Drop for VlcOwnedArray<T, R>
where
    R: FnMut(Vec<T>),
{
    fn drop(&mut self) {
        if let Some(items) = self.items.take() {
            (self.releaser)(items);
        }
    }
}

impl<T: fmt::Debug, R: FnMut(Vec<T>)> fmt::Debug for VlcOwnedArray<T, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcOwnedArray")
            .field("items", &self.items)
            .finish()
    }
}

/// Wraps a value into a [`VlcOwnedPtr`] with a custom releaser.
pub fn wrap_cptr<T, R: FnMut(T)>(value: Option<T>, releaser: R) -> VlcOwnedPtr<T, R> {
    VlcOwnedPtr::new(value, releaser)
}

/// Wraps a value into a [`VlcOwnedPtr`] using [`default_drop_releaser`].
pub fn wrap_cptr_default<T>(value: Option<T>) -> VlcOwnedPtr<T, fn(T)> {
    VlcOwnedPtr::new(value, default_drop_releaser::<T>)
}

/// Wraps an array buffer into a [`VlcOwnedArray`] with a custom releaser.
pub fn wrap_carray<T, R: FnMut(Vec<T>)>(items: Option<Vec<T>>, releaser: R) -> VlcOwnedArray<T, R> {
    VlcOwnedArray::new(items, releaser)
}

/// Wraps an array buffer into a [`VlcOwnedArray`] using [`default_drop_releaser`].
pub fn wrap_carray_default<T>(items: Option<Vec<T>>) -> VlcOwnedArray<T, fn(Vec<T>)> {
    VlcOwnedArray::new(items, default_drop_releaser::<Vec<T>>)
}

// ============================================================================
// Shared ref-counted resource wrapper (vlc::vlc_shared_data_ptr)
// ============================================================================

/// Policy trait supplying `Hold()` and `Release()` operations for [`VlcSharedDataPtr`].
///
/// Mirrors the `HOLD` and `RELEASE` template parameters of `vlc::vlc_shared_data_ptr`.
pub trait SharedDataOps<T> {
    fn hold(resource: &T);
    fn release(resource: &T);
}

/// RAII wrapper for a shared resource managed via explicit `Hold` and `Release`
/// reference-counting hooks.
///
/// Mirrors `vlc::vlc_shared_data_ptr<T, HOLD, RELEASE>`.
pub struct VlcSharedDataPtr<T, O>
where
    T: Clone,
    O: SharedDataOps<T>,
{
    ptr: Option<T>,
    _ops: PhantomData<O>,
}

impl<T, O> Default for VlcSharedDataPtr<T, O>
where
    T: Clone,
    O: SharedDataOps<T>,
{
    fn default() -> Self {
        Self {
            ptr: None,
            _ops: PhantomData,
        }
    }
}

impl<T, O> VlcSharedDataPtr<T, O>
where
    T: Clone,
    O: SharedDataOps<T>,
{
    /// Creates an empty (`None`) shared pointer.
    pub fn null() -> Self {
        Self::default()
    }

    /// Wraps a shared resource.
    ///
    /// If `ptr` is `Some` and `hold` is `true`, calls `O::hold` so the caller's
    /// shared ownership is preserved. If `hold` is `false`, transfers existing
    /// ownership into this wrapper without calling `O::hold`.
    pub fn new(ptr: Option<T>, hold: bool) -> Self {
        if hold {
            if let Some(ref p) = ptr {
                O::hold(p);
            }
        }
        Self {
            ptr,
            _ops: PhantomData,
        }
    }

    /// Returns `true` if a resource is held (matches `explicit operator bool()`).
    pub fn is_some(&self) -> bool {
        self.ptr.is_some()
    }

    /// Returns `true` if empty (matches `== nullptr`).
    pub fn is_null(&self) -> bool {
        self.ptr.is_none()
    }

    /// Returns a reference to the underlying resource handle.
    pub fn get(&self) -> Option<&T> {
        self.ptr.as_ref()
    }

    /// Returns a mutable reference to the underlying resource handle.
    pub fn get_mut(&mut self) -> Option<&mut T> {
        self.ptr.as_mut()
    }

    /// Resets the held resource.
    ///
    /// Matches upstream ordering: holds `new_ptr` (when `Some` and `hold == true`)
    /// *before* releasing the previous resource, avoiding premature destruction on
    /// self-reset.
    pub fn reset(&mut self, new_ptr: Option<T>, hold: bool) {
        if hold {
            if let Some(ref np) = new_ptr {
                O::hold(np);
            }
        }
        if let Some(ref old) = self.ptr {
            O::release(old);
        }
        self.ptr = new_ptr;
    }

    /// Moves the resource out of `self` without changing reference counts.
    pub fn take(&mut self) -> Option<T> {
        self.ptr.take()
    }
}

impl<T, O> Clone for VlcSharedDataPtr<T, O>
where
    T: Clone,
    O: SharedDataOps<T>,
{
    fn clone(&self) -> Self {
        Self::new(self.ptr.clone(), true)
    }
}

impl<T, O> Drop for VlcSharedDataPtr<T, O>
where
    T: Clone,
    O: SharedDataOps<T>,
{
    fn drop(&mut self) {
        if let Some(ref p) = self.ptr {
            O::release(p);
        }
    }
}

impl<T, O> PartialEq for VlcSharedDataPtr<T, O>
where
    T: Clone + PartialEq,
    O: SharedDataOps<T>,
{
    fn eq(&self, other: &Self) -> bool {
        self.ptr == other.ptr
    }
}

impl<T, O> Eq for VlcSharedDataPtr<T, O>
where
    T: Clone + Eq,
    O: SharedDataOps<T>,
{
}

impl<T, O> fmt::Debug for VlcSharedDataPtr<T, O>
where
    T: Clone + fmt::Debug,
    O: SharedDataOps<T>,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcSharedDataPtr")
            .field("ptr", &self.ptr)
            .finish()
    }
}

/// Function-pointer variant of [`VlcSharedDataPtr`] that stores `hold` and
/// `release` function pointers directly without requiring a policy marker type.
pub struct VlcDynSharedDataPtr<T: Clone> {
    ptr: Option<T>,
    hold_fn: fn(&T),
    release_fn: fn(&T),
}

impl<T: Clone> VlcDynSharedDataPtr<T> {
    /// Wraps a shared resource with explicit `hold_fn` and `release_fn` hooks.
    pub fn new(ptr: Option<T>, hold: bool, hold_fn: fn(&T), release_fn: fn(&T)) -> Self {
        if hold {
            if let Some(ref p) = ptr {
                hold_fn(p);
            }
        }
        Self {
            ptr,
            hold_fn,
            release_fn,
        }
    }

    pub fn is_null(&self) -> bool {
        self.ptr.is_none()
    }

    pub fn is_some(&self) -> bool {
        self.ptr.is_some()
    }

    pub fn get(&self) -> Option<&T> {
        self.ptr.as_ref()
    }

    pub fn reset(&mut self, new_ptr: Option<T>, hold: bool) {
        if hold {
            if let Some(ref np) = new_ptr {
                (self.hold_fn)(np);
            }
        }
        if let Some(ref old) = self.ptr {
            (self.release_fn)(old);
        }
        self.ptr = new_ptr;
    }
}

impl<T: Clone> Clone for VlcDynSharedDataPtr<T> {
    fn clone(&self) -> Self {
        Self::new(self.ptr.clone(), true, self.hold_fn, self.release_fn)
    }
}

impl<T: Clone> Drop for VlcDynSharedDataPtr<T> {
    fn drop(&mut self) {
        if let Some(ref p) = self.ptr {
            (self.release_fn)(p);
        }
    }
}

impl<T: Clone + PartialEq> PartialEq for VlcDynSharedDataPtr<T> {
    fn eq(&self, other: &Self) -> bool {
        self.ptr == other.ptr
    }
}

// ============================================================================
// Threading helpers (vlc::threads)
// ============================================================================

/// Safe Rust equivalents of `vlc::threads` (`mutex`, `condition_variable`,
/// `mutex_locker`, `semaphore`).
pub mod threads {
    use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};
    use std::time::{Duration, Instant};

    use crate::prelude::{VLC_TICK_0, VlcError, VlcResult, VlcTick};

    static MONOTONIC_EPOCH: OnceLock<Instant> = OnceLock::new();

    /// Returns a monotonic [`VlcTick`] (microseconds since first clock read,
    /// anchored at [`VLC_TICK_0`]).
    pub fn vlc_tick_now() -> VlcTick {
        let epoch = MONOTONIC_EPOCH.get_or_init(Instant::now);
        let elapsed_us = epoch.elapsed().as_micros();
        let clamped = elapsed_us.min(i64::MAX as u128 - VLC_TICK_0 as u128) as i64;
        VLC_TICK_0 + clamped
    }

    /// Non-recursive mutex matching `vlc::threads::mutex`.
    #[derive(Debug, Default)]
    pub struct VlcMutex {
        inner: Mutex<()>,
    }

    impl VlcMutex {
        pub fn new() -> Self {
            Self {
                inner: Mutex::new(()),
            }
        }

        /// Acquires the mutex and returns a RAII [`VlcMutexLocker`].
        pub fn lock(&self) -> VlcMutexLocker<'_> {
            VlcMutexLocker::new(self)
        }

        /// Attempts to acquire the mutex without blocking.
        pub fn try_lock(&self) -> Option<VlcMutexLocker<'_>> {
            match self.inner.try_lock() {
                Ok(guard) => Some(VlcMutexLocker { guard }),
                Err(std::sync::TryLockError::Poisoned(p)) => Some(VlcMutexLocker {
                    guard: p.into_inner(),
                }),
                Err(std::sync::TryLockError::WouldBlock) => None,
            }
        }
    }

    /// RAII lock guard matching `vlc::threads::mutex_locker`.
    #[derive(Debug)]
    pub struct VlcMutexLocker<'a> {
        guard: MutexGuard<'a, ()>,
    }

    impl<'a> VlcMutexLocker<'a> {
        pub fn new(mutex: &'a VlcMutex) -> Self {
            let guard = mutex.inner.lock().unwrap_or_else(|p| p.into_inner());
            Self { guard }
        }
    }

    /// Condition variable matching `vlc::threads::condition_variable`.
    #[derive(Debug, Default)]
    pub struct VlcConditionVariable {
        cv: Condvar,
    }

    impl VlcConditionVariable {
        pub fn new() -> Self {
            Self { cv: Condvar::new() }
        }

        /// Wakes one waiting thread (`vlc_cond_signal`).
        pub fn signal(&self) {
            self.cv.notify_one();
        }

        /// Wakes all waiting threads (`vlc_cond_broadcast`).
        pub fn broadcast(&self) {
            self.cv.notify_all();
        }

        /// Atomically releases `locker`, sleeps until signaled, and re-acquires it.
        pub fn wait<'a>(&self, locker: VlcMutexLocker<'a>) -> VlcMutexLocker<'a> {
            let guard = self.cv.wait(locker.guard).unwrap_or_else(|p| p.into_inner());
            VlcMutexLocker { guard }
        }

        /// Waits until `predicate` returns `false`.
        pub fn wait_while<'a, F>(
            &self,
            mut locker: VlcMutexLocker<'a>,
            mut predicate: F,
        ) -> VlcMutexLocker<'a>
        where
            F: FnMut() -> bool,
        {
            while predicate() {
                locker = self.wait(locker);
            }
            locker
        }

        /// Waits until `deadline` (an absolute [`VlcTick`] relative to
        /// [`vlc_tick_now`]). Returns `(locker, timed_out)`.
        pub fn timedwait<'a>(
            &self,
            locker: VlcMutexLocker<'a>,
            deadline: VlcTick,
        ) -> (VlcMutexLocker<'a>, bool) {
            let now = vlc_tick_now();
            let remaining = if deadline > now {
                Duration::from_micros((deadline - now) as u64)
            } else {
                Duration::ZERO
            };
            self.timedwait_duration(locker, remaining)
        }

        /// Waits for up to `timeout`. Returns `(locker, timed_out)`.
        pub fn timedwait_duration<'a>(
            &self,
            locker: VlcMutexLocker<'a>,
            timeout: Duration,
        ) -> (VlcMutexLocker<'a>, bool) {
            let (guard, result) = self
                .cv
                .wait_timeout(locker.guard, timeout)
                .unwrap_or_else(|p| p.into_inner());
            (VlcMutexLocker { guard }, result.timed_out())
        }
    }

    #[derive(Debug)]
    struct SemState {
        count: u32,
        interrupted: bool,
    }

    /// Counting semaphore matching `vlc::threads::semaphore`.
    #[derive(Debug)]
    pub struct VlcSemaphore {
        state: Mutex<SemState>,
        cv: Condvar,
    }

    impl Default for VlcSemaphore {
        fn default() -> Self {
            Self::new(0)
        }
    }

    impl VlcSemaphore {
        /// Initializes a semaphore with `count` permits.
        pub fn new(count: u32) -> Self {
            Self {
                state: Mutex::new(SemState {
                    count,
                    interrupted: false,
                }),
                cv: Condvar::new(),
            }
        }

        /// Increments the semaphore count (`vlc_sem_post`).
        /// Returns an error if the counter would overflow `u32::MAX`.
        pub fn post(&self) -> VlcResult<()> {
            let mut guard = self.state.lock().unwrap_or_else(|p| p.into_inner());
            guard.count = guard
                .count
                .checked_add(1)
                .ok_or_else(|| VlcError::Generic("semaphore count overflow".to_string()))?;
            self.cv.notify_one();
            Ok(())
        }

        /// Waits until the semaphore count is non-zero, then decrements it.
        pub fn wait(&self) {
            let mut guard = self.state.lock().unwrap_or_else(|p| p.into_inner());
            while guard.count == 0 {
                guard = self.cv.wait(guard).unwrap_or_else(|p| p.into_inner());
            }
            guard.count -= 1;
        }

        /// Attempts to decrement the semaphore without blocking.
        pub fn try_wait(&self) -> bool {
            let mut guard = self.state.lock().unwrap_or_else(|p| p.into_inner());
            if guard.count > 0 {
                guard.count -= 1;
                true
            } else {
                false
            }
        }

        /// Interruptible wait matching `vlc_sem_wait_i11e`.
        ///
        /// Returns `Ok(())` if a permit was acquired, or `Err` if interrupted
        /// via [`VlcSemaphore::interrupt`].
        pub fn wait_i11e(&self) -> VlcResult<()> {
            let mut guard = self.state.lock().unwrap_or_else(|p| p.into_inner());
            while guard.count == 0 && !guard.interrupted {
                guard = self.cv.wait(guard).unwrap_or_else(|p| p.into_inner());
            }
            if guard.interrupted {
                return Err(VlcError::Generic("semaphore wait interrupted".to_string()));
            }
            guard.count -= 1;
            Ok(())
        }

        /// Marks the semaphore as interrupted and wakes all waiting threads.
        pub fn interrupt(&self) {
            let mut guard = self.state.lock().unwrap_or_else(|p| p.into_inner());
            guard.interrupted = true;
            self.cv.notify_all();
        }

        /// Clears a previous interruption flag.
        pub fn clear_interrupt(&self) {
            let mut guard = self.state.lock().unwrap_or_else(|p| p.into_inner());
            guard.interrupted = false;
        }

        /// Returns the current permit count.
        pub fn count(&self) -> u32 {
            self.state.lock().unwrap_or_else(|p| p.into_inner()).count
        }
    }
}

// ============================================================================
// URL helper (vlc::url / vlc::url::invalid)
// ============================================================================

/// Error returned when [`VlcUrl::parse`] fails, mirroring `vlc::url::invalid`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InvalidUrlError {
    pub url: String,
    pub reason: String,
}

impl InvalidUrlError {
    pub fn new(url: impl Into<String>, reason: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            reason: reason.into(),
        }
    }
}

impl fmt::Display for InvalidUrlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Invalid url: {} ({})", self.url, self.reason)
    }
}

impl std::error::Error for InvalidUrlError {}

impl From<InvalidUrlError> for VlcError {
    fn from(err: InvalidUrlError) -> Self {
        VlcError::InvalidArg(err.to_string())
    }
}

/// Decomposed URL structure mirroring `vlc_url_t` wrapped by `vlc::url`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcUrl {
    pub protocol: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub host: Option<String>,
    pub port: u32,
    pub path: Option<String>,
    pub option: Option<String>,
    pub fragment: Option<String>,
}

impl VlcUrl {
    /// Creates an empty [`VlcUrl`], mirroring `vlc::url::url()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Parses a URI or IRI string into components, returning [`InvalidUrlError`]
    /// on malformed input (mirroring `vlc::url::url(const char*)` / `vlc_UrlParse`).
    pub fn parse(input: &str) -> Result<Self, InvalidUrlError> {
        let mut out = Self::new();
        let uri_buf = iri_to_uri(input);
        let mut cur: &str = &uri_buf;

        // 1. URI scheme (RFC 3986 §3.1: ALPHA *( ALPHA / DIGIT / "+" / "-" / "." ))
        let mut scheme_end = 0usize;
        for (idx, b) in cur.bytes().enumerate() {
            if is_uri_alnum(b) || matches!(b, b'+' | b'-' | b'.') {
                scheme_end = idx + 1;
            } else {
                break;
            }
        }
        if scheme_end > 0 && cur.as_bytes().get(scheme_end) == Some(&b':') {
            out.protocol = Some(cur[..scheme_end].to_string());
            cur = &cur[scheme_end + 1..];
        }

        // 2. Fragment (#...)
        if let Some(hash_pos) = cur.find('#') {
            let frag = &cur[hash_pos + 1..];
            if validate_uri_component(frag, b"/?") {
                out.fragment = Some(frag.to_string());
            }
            cur = &cur[..hash_pos];
        }

        // 3. Query parameters (?...)
        if let Some(q_pos) = cur.find('?') {
            let query = &cur[q_pos + 1..];
            if !validate_uri_component(query, b":@/?") {
                return Err(InvalidUrlError::new(input, "invalid query component"));
            }
            out.option = Some(query.to_string());
            cur = &cur[..q_pos];
        }

        // 4. Authority (//...) vs path-only
        if let Some(rest) = cur.strip_prefix("//") {
            let (authority, path_part) = match rest.find('/') {
                Some(slash_pos) => (&rest[..slash_pos], Some(&rest[slash_pos..])),
                None => (rest, None),
            };

            // Userinfo (user[:pass]@)
            let host_port = match authority.rfind('@') {
                Some(at_pos) => {
                    let userinfo = &authority[..at_pos];
                    let after_at = &authority[at_pos + 1..];
                    match userinfo.find(':') {
                        Some(colon_pos) => {
                            let raw_user = &userinfo[..colon_pos];
                            let raw_pass = &userinfo[colon_pos + 1..];
                            out.username = Some(
                                uri_decode(raw_user)
                                    .ok_or_else(|| InvalidUrlError::new(input, "invalid username encoding"))?,
                            );
                            out.password = Some(
                                uri_decode(raw_pass)
                                    .ok_or_else(|| InvalidUrlError::new(input, "invalid password encoding"))?,
                            );
                        }
                        None => {
                            out.username = Some(
                                uri_decode(userinfo)
                                    .ok_or_else(|| InvalidUrlError::new(input, "invalid username encoding"))?,
                            );
                        }
                    }
                    after_at
                }
                None => authority,
            };

            // Host and optional port
            let (host_str, port_str) = if host_port.starts_with('[') {
                let close_pos = host_port
                    .rfind(']')
                    .ok_or_else(|| InvalidUrlError::new(input, "unterminated IPv6 literal"))?;
                let inner_host = &host_port[1..close_pos];
                let trailing = &host_port[close_pos + 1..];
                let port_part = if trailing.is_empty() {
                    None
                } else if let Some(p) = trailing.strip_prefix(':') {
                    Some(p)
                } else {
                    return Err(InvalidUrlError::new(input, "unexpected characters after IPv6 host"));
                };
                (inner_host.to_string(), port_part)
            } else {
                match host_port.find(':') {
                    Some(colon_pos) => {
                        let raw_host = &host_port[..colon_pos];
                        let decoded = uri_decode(raw_host)
                            .ok_or_else(|| InvalidUrlError::new(input, "invalid host encoding"))?;
                        (decoded, Some(&host_port[colon_pos + 1..]))
                    }
                    None => {
                        let decoded = uri_decode(host_port)
                            .ok_or_else(|| InvalidUrlError::new(input, "invalid host encoding"))?;
                        (decoded, None)
                    }
                }
            };

            if !validate_uri_component(&host_str, b":") {
                return Err(InvalidUrlError::new(input, "invalid host characters"));
            }
            out.host = Some(host_str);

            if let Some(p_str) = port_str {
                if !p_str.is_empty() {
                    if !p_str.bytes().all(|b| b.is_ascii_digit()) {
                        return Err(InvalidUrlError::new(input, "invalid port"));
                    }
                    let port = p_str
                        .parse::<u32>()
                        .map_err(|_| InvalidUrlError::new(input, "port out of range"))?;
                    out.port = port;
                }
            }

            if let Some(p) = path_part {
                if !validate_uri_component(p, b"/@:[]") {
                    return Err(InvalidUrlError::new(input, "invalid path characters"));
                }
                out.path = Some(p.to_string());
            }
        } else {
            if !validate_uri_component(cur, b"/@:[]") {
                return Err(InvalidUrlError::new(input, "invalid path characters"));
            }
            out.path = Some(cur.to_string());
        }

        Ok(out)
    }

    /// Resets all URL fields, mirroring `vlc_UrlClean`.
    pub fn clear(&mut self) {
        *self = Self::new();
    }

    /// Moves the URL out and leaves `self` cleared (mirroring C++ move semantics).
    pub fn take(&mut self) -> Self {
        std::mem::take(self)
    }

    /// Composes the parsed URL components back into a URI string.
    pub fn compose(&self) -> String {
        let mut s = String::new();
        if let Some(ref proto) = self.protocol {
            s.push_str(proto);
            s.push(':');
        }
        if let Some(ref host) = self.host {
            s.push_str("//");
            if let Some(ref user) = self.username {
                s.push_str(user);
                if let Some(ref pass) = self.password {
                    s.push(':');
                    s.push_str(pass);
                }
                s.push('@');
            }
            if host.contains(':') {
                s.push('[');
                s.push_str(host);
                s.push(']');
            } else {
                s.push_str(host);
            }
            if self.port != 0 {
                s.push(':');
                s.push_str(&self.port.to_string());
            }
        }
        if let Some(ref path) = self.path {
            s.push_str(path);
        }
        if let Some(ref opt) = self.option {
            s.push('?');
            s.push_str(opt);
        }
        if let Some(ref frag) = self.fragment {
            s.push('#');
            s.push_str(frag);
        }
        s
    }
}

fn is_uri_alnum(b: u8) -> bool {
    b.is_ascii_alphanumeric()
}

fn is_uri_safe(b: u8) -> bool {
    is_uri_alnum(b) || matches!(b, b'-' | b'.' | b'_' | b'~')
}

fn is_uri_subdelim(b: u8) -> bool {
    matches!(
        b,
        b'!' | b'$' | b'&' | b'\'' | b'(' | b')' | b'*' | b'+' | b',' | b';' | b'='
    )
}

fn iri_to_uri(iri: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(iri.len());
    for b in iri.bytes() {
        if b < 128 {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0f) as usize] as char);
        }
    }
    out
}

fn validate_uri_component(s: &str, extras: &[u8]) -> bool {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if is_uri_safe(b) || is_uri_subdelim(b) || extras.contains(&b) {
            i += 1;
            continue;
        }
        if b == b'%'
            && i + 2 < bytes.len()
            && bytes[i + 1].is_ascii_hexdigit()
            && bytes[i + 2].is_ascii_hexdigit()
        {
            i += 3;
            continue;
        }
        return false;
    }
    true
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn uri_decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = hex_val(bytes[i + 1])?;
            let lo = hex_val(bytes[i + 2])?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    #[test]
    fn test_wrap_cptr_and_carray_raii() {
        let released = Rc::new(RefCell::new(Vec::new()));
        let r1 = Rc::clone(&released);
        {
            let mut p = wrap_cptr(Some(42), move |v| r1.borrow_mut().push(v));
            assert_eq!(p.get(), Some(&42));
            p.reset(Some(99));
            assert_eq!(released.borrow().as_slice(), &[42]);
        }
        assert_eq!(released.borrow().as_slice(), &[42, 99]);

        let arr_released = Rc::new(RefCell::new(0usize));
        let r2 = Rc::clone(&arr_released);
        {
            let mut arr = wrap_carray(Some(vec![10, 20, 30]), move |v| {
                *r2.borrow_mut() += v.len();
            });
            assert_eq!(arr[1], 20);
            arr[1] = 25;
            assert_eq!(arr.as_slice(), Some(&[10, 25, 30][..]));
        }
        assert_eq!(*arr_released.borrow(), 3);
    }

    #[test]
    fn test_shared_data_ptr_hold_release_ordering() {
        #[derive(Clone, Debug)]
        struct Handle {
            id: u32,
            refs: Arc<AtomicUsize>,
        }

        impl PartialEq for Handle {
            fn eq(&self, other: &Self) -> bool {
                self.id == other.id && Arc::ptr_eq(&self.refs, &other.refs)
            }
        }

        impl Eq for Handle {}

        struct Policy;
        impl SharedDataOps<Handle> for Policy {
            fn hold(r: &Handle) {
                r.refs.fetch_add(1, Ordering::SeqCst);
            }
            fn release(r: &Handle) {
                r.refs.fetch_sub(1, Ordering::SeqCst);
            }
        }

        let refs = Arc::new(AtomicUsize::new(1));
        let h = Handle {
            id: 7,
            refs: Arc::clone(&refs),
        };

        // Transfer ownership (hold = false) -> count stays 1
        let mut p1: VlcSharedDataPtr<Handle, Policy> = VlcSharedDataPtr::new(Some(h.clone()), false);
        assert_eq!(p1.get().map(|x| x.id), Some(7));
        assert_eq!(refs.load(Ordering::SeqCst), 1);

        // Clone increments refcount -> 2
        let p2 = p1.clone();
        assert_eq!(p1, p2);
        assert_eq!(refs.load(Ordering::SeqCst), 2);

        // Self-reset with hold=true holds before releasing, so refcount never drops to 0
        p1.reset(Some(h), true);
        assert_eq!(refs.load(Ordering::SeqCst), 2);

        drop(p2);
        assert_eq!(refs.load(Ordering::SeqCst), 1);
        drop(p1);
        assert_eq!(refs.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn test_threads_mutex_condvar_and_semaphore() {
        use threads::{VlcConditionVariable, VlcMutex, VlcSemaphore, vlc_tick_now};

        let mtx = Arc::new(VlcMutex::new());
        let cv = Arc::new(VlcConditionVariable::new());
        let ready = Arc::new(std::sync::atomic::AtomicBool::new(false));

        let mtx2 = Arc::clone(&mtx);
        let cv2 = Arc::clone(&cv);
        let ready2 = Arc::clone(&ready);
        let handle = std::thread::spawn(move || {
            let _lock = mtx2.lock();
            ready2.store(true, Ordering::SeqCst);
            cv2.signal();
        });

        let mut guard = mtx.lock();
        guard = cv.wait_while(guard, || !ready.load(Ordering::SeqCst));
        assert!(ready.load(Ordering::SeqCst));
        let (_guard, timed_out) = cv.timedwait_duration(guard, Duration::from_millis(1));
        assert!(timed_out);
        let _ = vlc_tick_now();
        handle.join().expect("thread join");

        let sem = VlcSemaphore::new(1);
        assert!(sem.try_wait());
        assert!(!sem.try_wait());
        sem.post().expect("post succeeds");
        sem.wait();
        assert_eq!(sem.count(), 0);

        sem.interrupt();
        assert!(sem.wait_i11e().is_err());
        sem.clear_interrupt();
        sem.post().expect("post succeeds");
        assert!(sem.wait_i11e().is_ok());
    }

    #[test]
    fn test_vlc_url_parse_and_compose() {
        let parsed = VlcUrl::parse("https://alice:s3cr%40t@example.com:8443/live/stream.m3u8?token=abc#frag")
            .expect("valid URL");
        assert_eq!(parsed.protocol.as_deref(), Some("https"));
        assert_eq!(parsed.username.as_deref(), Some("alice"));
        assert_eq!(parsed.password.as_deref(), Some("s3cr@t"));
        assert_eq!(parsed.host.as_deref(), Some("example.com"));
        assert_eq!(parsed.port, 8443);
        assert_eq!(parsed.path.as_deref(), Some("/live/stream.m3u8"));
        assert_eq!(parsed.option.as_deref(), Some("token=abc"));
        assert_eq!(parsed.fragment.as_deref(), Some("frag"));

        let ipv6 = VlcUrl::parse("rtsp://[2001:db8::1]:554/media").expect("valid IPv6 URL");
        assert_eq!(ipv6.host.as_deref(), Some("2001:db8::1"));
        assert_eq!(ipv6.port, 554);
        assert_eq!(ipv6.compose(), "rtsp://[2001:db8::1]:554/media");

        let err = VlcUrl::parse("http://example.com:notaport/video").unwrap_err();
        assert!(err.to_string().contains("Invalid url:"));
    }
}
