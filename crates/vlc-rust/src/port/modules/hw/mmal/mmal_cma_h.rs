//! Pure-Rust port of `videolan/vlc` header `modules/hw/mmal/mmal_cma.h`.
//!
//! Upstream provenance:
//! - File: `modules/hw/mmal/mmal_cma.h` (and companion pool contract in `mmal_cma.c`)
//! - Copyright © 2018-2020 John Cox <jc@kynesim.co.uk>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides a safe, pure-Rust model of the MMAL Contiguous Memory Allocator (CMA)
//! reference-counted buffer (`CmaBuf` / `cma_buf_t`), fixed-size circular buffer pool
//! (`CmaPoolFixed` / `cma_pool_fixed_t`), and CMA buffer pool (`CmaBufPool` / `cma_buf_pool_t`).

use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Default bounded wait used by [`cma_buf_pool_alloc_buf`] when in-flight limit is reached.
const DEFAULT_ALLOC_TIMEOUT: Duration = Duration::from_millis(1);

/// Monotonic generator for non-zero VCSM / VideoCore buffer handles.
static NEXT_HANDLE_ID: AtomicU32 = AtomicU32::new(1);

fn alloc_handle_id() -> u32 {
    loop {
        let id = NEXT_HANDLE_ID.fetch_add(1, Ordering::Relaxed);
        if id != 0 {
            return id;
        }
    }
}

fn inc_mod(n: usize, m: usize) -> usize {
    if m == 0 || n + 1 >= m { 0 } else { n + 1 }
}

/// Backing storage for an allocated CMA/VCSM buffer.
#[derive(Debug)]
struct CmaBufStorage {
    size: usize,
    vcsm_h: u32,
    vc_h: u32,
    fd: Option<i32>,
    data: Vec<u8>,
}

impl CmaBufStorage {
    fn new(size: usize, is_cma: bool) -> Self {
        let vcsm_h = alloc_handle_id();
        let vc_h = alloc_handle_id();
        let fd = if is_cma {
            Some((vcsm_h & 0x7fff_ffff) as i32)
        } else {
            None
        };
        Self {
            size,
            vcsm_h,
            vc_h,
            fd,
            data: vec![0u8; size],
        }
    }
}

#[derive(Debug)]
struct CmaPoolFixedState {
    n_in: usize,
    n_out: usize,
    pool_size: usize,
    flight_size: usize,
    el_size: usize,
    pool: Vec<Option<CmaBufStorage>>,
    in_flight: i64,
    killed: bool,
}

/// Fixed-size circular pool managing recycled [`CmaBufStorage`] entries and flight bounds.
///
/// Mirrors `struct cma_pool_fixed_s` (`cma_pool_fixed_t`).
#[derive(Debug)]
pub struct CmaPoolFixed {
    state: Mutex<CmaPoolFixedState>,
    flight_cond: Condvar,
    is_cma: bool,
    name: Option<String>,
}

/// C-style type alias matching `cma_pool_fixed_t`.
pub type cma_pool_fixed_t = CmaPoolFixed;

impl CmaPoolFixed {
    /// Creates a new fixed-size pool (`cma_pool_fixed_new`).
    pub fn new(
        pool_size: u32,
        flight_size: u32,
        is_cma: bool,
        name: Option<&str>,
    ) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(CmaPoolFixedState {
                n_in: 0,
                n_out: 0,
                pool_size: pool_size as usize,
                flight_size: flight_size as usize,
                el_size: 0,
                pool: Vec::new(),
                in_flight: -(flight_size as i64),
                killed: false,
            }),
            flight_cond: Condvar::new(),
            is_cma,
            name: name.map(str::to_owned),
        })
    }

    /// Pool name, if provided at creation time.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Configured ring-buffer capacity.
    pub fn pool_size(&self) -> usize {
        self.state.lock().map(|s| s.pool_size).unwrap_or(0)
    }

    /// Configured in-flight allowance.
    pub fn flight_size(&self) -> usize {
        self.state.lock().map(|s| s.flight_size).unwrap_or(0)
    }

    /// Returns the number of cached idle buffers currently sitting in the ring buffer.
    pub fn cached_count(&self) -> usize {
        self.state
            .lock()
            .map(|s| s.pool.iter().filter(|slot| slot.is_some()).count())
            .unwrap_or(0)
    }

    /// Returns the current `in_flight` counter (starts at `-flight_size`).
    pub fn in_flight(&self) -> i64 {
        self.state.lock().map(|s| s.in_flight).unwrap_or(0)
    }

    /// Purges all cached buffers and marks the pool as killed (`cma_pool_fixed_kill`).
    pub fn kill(&self) {
        let deadpool = {
            let Ok(mut state) = self.state.lock() else {
                return;
            };
            state.killed = true;
            state.el_size = 0;
            state.n_in = 0;
            state.n_out = 0;
            self.flight_cond.notify_all();
            std::mem::take(&mut state.pool)
        };
        drop(deadpool);
    }

    /// Acquires a [`CmaBufStorage`] of `req_el_size` bytes from the pool or allocates one.
    fn get(
        &self,
        req_el_size: usize,
        inc_flight: bool,
        no_pool: bool,
        timeout: Duration,
    ) -> VlcResult<CmaBufStorage> {
        if req_el_size == 0 {
            let deadpool = {
                let mut state = self
                    .state
                    .lock()
                    .map_err(|_| VlcError::Generic("pool lock poisoned".to_string()))?;
                state.el_size = 0;
                state.n_in = 0;
                state.n_out = 0;
                std::mem::take(&mut state.pool)
            };
            drop(deadpool);
            return Err(VlcError::InvalidArg("buffer size must be non-zero".to_string()));
        }

        let deadline = Instant::now() + timeout;
        let mut state = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("pool lock poisoned".to_string()))?;

        let mut reused: Option<CmaBufStorage> = None;

        loop {
            if state.killed {
                return Err(VlcError::Generic("buffer pool has been deleted".to_string()));
            }

            if req_el_size != state.el_size {
                let deadpool = std::mem::take(&mut state.pool);
                state.n_in = 0;
                state.n_out = 0;
                state.el_size = req_el_size;

                if !deadpool.is_empty() {
                    drop(state);
                    drop(deadpool);
                    state = self
                        .state
                        .lock()
                        .map_err(|_| VlcError::Generic("pool lock poisoned".to_string()))?;
                    continue;
                }
            }

            if !no_pool && state.pool_size > 0 && !state.pool.is_empty() {
                let idx = state.n_in;
                if let Some(buf) = state.pool.get_mut(idx).and_then(Option::take) {
                    state.n_in = inc_mod(idx, state.pool_size);
                    reused = Some(buf);
                    break;
                }
            }

            if state.in_flight <= 0 {
                break;
            }

            let now = Instant::now();
            if now >= deadline {
                return Err(VlcError::Timeout);
            }
            let remaining = deadline - now;
            let (guard, wait_res) = self
                .flight_cond
                .wait_timeout(state, remaining)
                .map_err(|_| VlcError::Generic("pool lock poisoned".to_string()))?;
            state = guard;
            if wait_res.timed_out() && state.in_flight > 0 && !state.killed {
                return Err(VlcError::Timeout);
            }
        }

        if inc_flight {
            state.in_flight += 1;
        }
        drop(state);

        match reused {
            Some(buf) => Ok(buf),
            None => Ok(CmaBufStorage::new(req_el_size, self.is_cma)),
        }
    }

    /// Returns a [`CmaBufStorage`] to the pool (or discards it if mismatched/full/killed).
    fn put(&self, buf: CmaBufStorage, was_in_flight: bool) {
        let mut rejected: Option<CmaBufStorage> = Some(buf);

        if let Ok(mut state) = self.state.lock() {
            if let Some(candidate) = rejected.take() {
                if !state.killed
                    && candidate.size == state.el_size
                    && state.pool_size > 0
                {
                    if state.pool.is_empty() {
                        state.pool = (0..state.pool_size).map(|_| None).collect();
                    }
                    let idx = state.n_out;
                    if let Some(slot) = state.pool.get_mut(idx) {
                        if slot.is_none() {
                            *slot = Some(candidate);
                            state.n_out = inc_mod(idx, state.pool_size);
                        } else {
                            rejected = Some(candidate);
                        }
                    } else {
                        rejected = Some(candidate);
                    }
                } else {
                    rejected = Some(candidate);
                }
            }

            if was_in_flight {
                state.in_flight -= 1;
            }

            self.flight_cond.notify_one();
        }

        drop(rejected);
    }
}

#[derive(Debug)]
struct CmaBufSlot {
    pool: Arc<CmaPoolFixed>,
    in_flight: AtomicBool,
    size: usize,
    vcsm_h: u32,
    vc_h: u32,
    fd: Option<i32>,
    storage: Mutex<Option<CmaBufStorage>>,
}

impl Drop for CmaBufSlot {
    fn drop(&mut self) {
        if let Ok(slot) = self.storage.get_mut() {
            if let Some(storage) = slot.take() {
                let was_in_flight = self.in_flight.swap(false, Ordering::AcqRel);
                self.pool.put(storage, was_in_flight);
            }
        }
    }
}

/// Reference-counted CMA/VCSM buffer handle.
///
/// Mirrors `struct cma_buf_s` (`cma_buf_t`). Cloning (or calling [`cma_buf_ref`]) increments
/// the reference count; dropping the final handle returns the backing buffer to its pool.
#[derive(Debug, Clone)]
pub struct CmaBuf {
    slot: Arc<CmaBufSlot>,
}

/// C-style type alias matching `cma_buf_t`.
pub type cma_buf_t = CmaBuf;

/// Safe mapped-address guard granting byte-slice access to a [`CmaBuf`].
#[derive(Debug)]
pub struct CmaBufAddr<'a> {
    guard: MutexGuard<'a, Option<CmaBufStorage>>,
}

impl Deref for CmaBufAddr<'_> {
    type Target = [u8];

    fn deref(&self) -> &Self::Target {
        self.guard
            .as_ref()
            .map(|s| s.data.as_slice())
            .unwrap_or(&[])
    }
}

impl DerefMut for CmaBufAddr<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.guard
            .as_mut()
            .map(|s| s.data.as_mut_slice())
            .unwrap_or(&mut [])
    }
}

impl AsRef<[u8]> for CmaBufAddr<'_> {
    fn as_ref(&self) -> &[u8] {
        self
    }
}

impl AsMut<[u8]> for CmaBufAddr<'_> {
    fn as_mut(&mut self) -> &mut [u8] {
        self
    }
}

impl CmaBuf {
    /// Returns the buffer size in bytes (`cma_buf_size`).
    pub fn size(&self) -> usize {
        self.slot.size
    }

    /// Returns the VideoCore buffer handle (`cma_buf_vc_handle`).
    pub fn vc_handle(&self) -> u32 {
        self.slot.vc_h
    }

    /// Returns the VCSM host handle.
    pub fn vcsm_handle(&self) -> u32 {
        self.slot.vcsm_h
    }

    /// Returns the optional dmabuf descriptor when allocated from a CMA pool.
    pub fn dmabuf_fd(&self) -> Option<i32> {
        self.slot.fd
    }

    /// Returns a safe mutable byte-slice view of the mapped buffer (`cma_buf_addr`).
    pub fn addr(&self) -> Option<CmaBufAddr<'_>> {
        let guard = self.slot.storage.lock().ok()?;
        if guard.is_some() {
            Some(CmaBufAddr { guard })
        } else {
            None
        }
    }

    /// Returns the current strong reference count on this buffer.
    pub fn ref_count(&self) -> usize {
        Arc::strong_count(&self.slot)
    }

    /// Increments the reference count and returns a new handle (`cma_buf_ref`).
    pub fn ref_buf(&self) -> Self {
        self.clone()
    }
}

/// Returns the size in bytes of `cb` (`cma_buf_size`).
pub fn cma_buf_size(cb: &CmaBuf) -> usize {
    cb.size()
}

/// Returns the VideoCore handle of `cb` (`cma_buf_vc_handle`).
pub fn cma_buf_vc_handle(cb: &CmaBuf) -> u32 {
    cb.vc_handle()
}

/// Returns a safe mapped byte-slice guard for `cb` (`cma_buf_addr`).
pub fn cma_buf_addr(cb: &CmaBuf) -> Option<CmaBufAddr<'_>> {
    cb.addr()
}

/// Releases one reference to `cb`, returning it to its pool on the final drop (`cma_buf_unref`).
pub fn cma_buf_unref(cb: impl Into<Option<CmaBuf>>) {
    drop(cb.into());
}

/// Increments the reference count of `cb` and returns the new handle (`cma_buf_ref`).
pub fn cma_buf_ref(cb: &CmaBuf) -> CmaBuf {
    cb.ref_buf()
}

/// CMA buffer pool wrapping a [`CmaPoolFixed`] instance.
///
/// Mirrors `struct cma_buf_pool_s` (`cma_buf_pool_t`).
#[derive(Debug)]
pub struct CmaBufPool {
    pool: Arc<CmaPoolFixed>,
    is_cma: bool,
}

/// C-style type alias matching `cma_buf_pool_t`.
pub type cma_buf_pool_t = CmaBufPool;

impl Drop for CmaBufPool {
    fn drop(&mut self) {
        self.pool.kill();
    }
}

impl CmaBufPool {
    /// Creates a new CMA buffer pool (`cma_buf_pool_new`).
    pub fn new(
        pool_size: u32,
        flight_size: u32,
        is_cma: bool,
        name: Option<&str>,
    ) -> VlcResult<Self> {
        Ok(Self {
            pool: CmaPoolFixed::new(pool_size, flight_size, is_cma, name),
            is_cma,
        })
    }

    /// Whether this pool models dmabuf-backed CMA allocations (`true`) or VCSM lock mappings.
    pub fn is_cma(&self) -> bool {
        self.is_cma
    }

    /// Returns the pool name, if any.
    pub fn name(&self) -> Option<&str> {
        self.pool.name()
    }

    /// Returns the underlying fixed pool reference.
    pub fn fixed_pool(&self) -> &Arc<CmaPoolFixed> {
        &self.pool
    }

    /// Allocates or recycles a buffer of `size` bytes, failing immediately if flight limit is full.
    pub fn try_alloc_buf(&self, size: usize) -> VlcResult<CmaBuf> {
        self.alloc_buf_timeout(size, Duration::ZERO)
    }

    /// Allocates or recycles a buffer of `size` bytes, waiting at most `timeout` for in-flight space.
    pub fn alloc_buf_timeout(&self, size: usize, timeout: Duration) -> VlcResult<CmaBuf> {
        let storage = self.pool.get(size, true, false, timeout)?;
        let slot = Arc::new(CmaBufSlot {
            pool: Arc::clone(&self.pool),
            in_flight: AtomicBool::new(true),
            size: storage.size,
            vcsm_h: storage.vcsm_h,
            vc_h: storage.vc_h,
            fd: storage.fd,
            storage: Mutex::new(Some(storage)),
        });
        Ok(CmaBuf { slot })
    }

    /// Allocates or recycles a buffer of `size` bytes using the default bounded wait.
    pub fn alloc_buf(&self, size: usize) -> VlcResult<CmaBuf> {
        self.alloc_buf_timeout(size, DEFAULT_ALLOC_TIMEOUT)
    }
}

/// Allocates or recycles a buffer of `size` bytes from `p` (`cma_buf_pool_alloc_buf`).
pub fn cma_buf_pool_alloc_buf(p: &CmaBufPool, size: usize) -> Option<CmaBuf> {
    p.alloc_buf(size).ok()
}

/// Deletes and flushes a CMA buffer pool (`cma_buf_pool_delete`).
pub fn cma_buf_pool_delete(p: impl Into<Option<CmaBufPool>>) {
    drop(p.into());
}

/// Creates a new CMA buffer pool (`cma_buf_pool_new`).
pub fn cma_buf_pool_new(
    pool_size: u32,
    flight_size: u32,
    is_cma: bool,
    name: Option<&str>,
) -> Option<CmaBufPool> {
    CmaBufPool::new(pool_size, flight_size, is_cma, name).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pool_creation_and_metadata() {
        let pool = cma_buf_pool_new(4, 2, true, Some("mmal-test")).expect("pool created");
        assert!(pool.is_cma());
        assert_eq!(pool.name(), Some("mmal-test"));
        assert_eq!(pool.fixed_pool().pool_size(), 4);
        assert_eq!(pool.fixed_pool().flight_size(), 2);
        assert_eq!(pool.fixed_pool().in_flight(), -2);
        cma_buf_pool_delete(pool);
    }

    #[test]
    fn alloc_buf_properties_and_data_access() {
        let pool = cma_buf_pool_new(2, 2, true, None).expect("pool");
        assert!(cma_buf_pool_alloc_buf(&pool, 0).is_none());

        let buf = cma_buf_pool_alloc_buf(&pool, 64).expect("alloc 64 bytes");
        assert_eq!(cma_buf_size(&buf), 64);
        assert_ne!(cma_buf_vc_handle(&buf), 0);
        assert!(buf.dmabuf_fd().is_some());

        {
            let mut mapped = cma_buf_addr(&buf).expect("mapped slice");
            assert_eq!(mapped.len(), 64);
            assert!(mapped.iter().all(|&b| b == 0));
            mapped[0] = 0xAA;
            mapped[63] = 0x55;
        }

        let mapped = cma_buf_addr(&buf).expect("mapped slice");
        assert_eq!(mapped[0], 0xAA);
        assert_eq!(mapped[63], 0x55);
    }

    #[test]
    fn ref_counting_and_recycling() {
        let pool = cma_buf_pool_new(4, 2, false, Some("recycle")).expect("pool");
        let buf1 = cma_buf_pool_alloc_buf(&pool, 128).expect("buf1");
        let vc_h1 = cma_buf_vc_handle(&buf1);
        assert_eq!(buf1.ref_count(), 1);
        assert!(buf1.dmabuf_fd().is_none());

        let buf1_alias = cma_buf_ref(&buf1);
        assert_eq!(buf1.ref_count(), 2);

        cma_buf_unref(buf1);
        assert_eq!(pool.fixed_pool().cached_count(), 0);
        assert_eq!(buf1_alias.ref_count(), 1);

        cma_buf_unref(buf1_alias);
        assert_eq!(pool.fixed_pool().cached_count(), 1);
        assert_eq!(pool.fixed_pool().in_flight(), -2);

        let recycled = cma_buf_pool_alloc_buf(&pool, 128).expect("recycled");
        assert_eq!(cma_buf_vc_handle(&recycled), vc_h1);
        assert_eq!(pool.fixed_pool().cached_count(), 0);
    }

    #[test]
    fn size_change_purges_old_buffers() {
        let pool = cma_buf_pool_new(4, 2, true, Some("resize")).expect("pool");
        let buf_small = cma_buf_pool_alloc_buf(&pool, 32).expect("small");
        let small_h = cma_buf_vc_handle(&buf_small);
        cma_buf_unref(buf_small);
        assert_eq!(pool.fixed_pool().cached_count(), 1);

        let buf_large = cma_buf_pool_alloc_buf(&pool, 256).expect("large");
        assert_eq!(cma_buf_size(&buf_large), 256);
        assert_ne!(cma_buf_vc_handle(&buf_large), small_h);
        assert_eq!(pool.fixed_pool().cached_count(), 0);
    }

    #[test]
    fn flight_limit_and_cleanup_after_pool_delete() {
        let pool = cma_buf_pool_new(4, 1, true, Some("flight")).expect("pool");
        // With flight_size = 1, in_flight starts at -1, allowing 2 concurrent in-flight buffers
        // before in_flight > 0 blocks further allocations (matching upstream mmal_cma.c).
        let b1 = pool.try_alloc_buf(16).expect("b1");
        let b2 = pool.try_alloc_buf(16).expect("b2");
        assert_eq!(pool.try_alloc_buf(16).unwrap_err(), VlcError::Timeout);

        cma_buf_unref(b1);
        let b3 = pool.try_alloc_buf(16).expect("b3 after unref");

        // Deleting the pool while buffers are still held must not panic when those buffers drop later.
        let fixed = Arc::clone(pool.fixed_pool());
        cma_buf_pool_delete(pool);
        cma_buf_unref(b2);
        cma_buf_unref(b3);
        assert_eq!(fixed.cached_count(), 0);
        assert_eq!(fixed.in_flight(), -1);
    }
}
