//! Pure-Rust port of `videolan/vlc` `modules/hw/mmal/mmal_cma.c` (and `mmal_cma.h`).
//!
//! Copyright (C) 2018-2020 John Cox `<jc@kynesim.co.uk>` (upstream VLC C implementation).
//! Pure-Rust MediaStrike port preserving LGPL-2.1-or-later provenance.
//!
//! Provides a fixed-size, flight-bounded CMA/VCSM buffer pool (`CmaPoolFixed` / `CmaBufPool`)
//! and reference-counted buffer handles (`CmaBuf`) backed by a safe [`VcsmBackend`] abstraction.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use crate::prelude::{VlcError, VlcResult};

/// Host cache type flag matching `VCSM_CACHE_TYPE_HOST`.
pub const VCSM_CACHE_TYPE_HOST: u32 = 2;

/// Magic flag passed to `vcsm_malloc_cache` (`VCSM_CACHE_TYPE_HOST | 0x80`) to force full
/// ARM-side mapping so cache requests do not cause kernel crashes.
pub const VCSM_FORCE_ARM_MAP_FLAG: u32 = 0x80;

/// Combined cache flags used when allocating CMA/VCSM frame buffers.
pub const VCSM_ALLOC_CACHE_FLAGS: u32 = VCSM_CACHE_TYPE_HOST | VCSM_FORCE_ARM_MAP_FLAG;

/// Allocation name tag passed to VCSM (`"VLC frame"`).
pub const VCSM_ALLOC_LABEL: &str = "VLC frame";

/// Sentinel representing an invalid/closed dmabuf file descriptor (`-1` in C).
pub const INVALID_DMABUF_FD: i32 = -1;

/// Circular index increment modulo `m`, matching `inc_mod` in `mmal_cma.c`.
#[inline]
pub const fn inc_mod(n: usize, m: usize) -> usize {
    if m == 0 || n.saturating_add(1) >= m {
        0
    } else {
        n + 1
    }
}

/// Safe abstraction over Broadcom VideoCore Shared Memory (`user-vcsm`) and dmabuf/mmap
/// operations used by `mmal_cma.c`.
pub trait VcsmBackend: Send + Sync + std::fmt::Debug {
    /// Allocates a VCSM buffer of `size` bytes with the given `cache_type` and `name`,
    /// returning a non-zero VCSM handle on success.
    fn vcsm_malloc_cache(&self, size: usize, cache_type: u32, name: &str) -> VlcResult<u32>;

    /// Resolves a VideoCore handle (`vc_h`) from a VCSM handle (`vcsm_h`).
    fn vcsm_vc_hdl_from_hdl(&self, vcsm_h: u32) -> VlcResult<u32>;

    /// Exports a dmabuf file descriptor for a CMA-backed VCSM handle.
    fn vcsm_export_dmabuf(&self, vcsm_h: u32) -> VlcResult<i32>;

    /// Maps an exported dmabuf file descriptor into ARM-accessible memory.
    fn mmap_dmabuf(&self, fd: i32, size: usize) -> VlcResult<Vec<u8>>;

    /// Unmaps a previously mapped dmabuf region.
    fn munmap_dmabuf(&self, size: usize);

    /// Closes an exported dmabuf file descriptor.
    fn close_fd(&self, fd: i32);

    /// Locks a non-CMA VCSM buffer and returns its ARM-mapped backing memory.
    fn vcsm_lock(&self, vcsm_h: u32, size: usize) -> VlcResult<Vec<u8>>;

    /// Unlocks a previously locked non-CMA VCSM handle.
    fn vcsm_unlock_hdl(&self, vcsm_h: u32);

    /// Frees a VCSM handle allocated via [`Self::vcsm_malloc_cache`].
    fn vcsm_free(&self, vcsm_h: u32);
}

/// Snapshot of allocation and cleanup activity tracked by [`MemoryVcsmBackend`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MemoryVcsmStats {
    pub active_vcsm_handles: usize,
    pub active_dmabuf_fds: usize,
    pub active_mmaps: usize,
    pub active_locks: usize,
    pub total_allocs: u64,
    pub total_frees: u64,
}

#[derive(Debug, Default)]
struct MemoryVcsmTracker {
    vcsm_handles: HashSet<u32>,
    dmabuf_fds: HashSet<i32>,
    locked_handles: HashSet<u32>,
    active_mmaps: usize,
    total_allocs: u64,
    total_frees: u64,
}

/// Default pure-Rust in-memory [`VcsmBackend`] implementation modeling VCSM/dmabuf/mmap
/// handle lifecycles and allocation accounting.
#[derive(Debug)]
pub struct MemoryVcsmBackend {
    next_vcsm_h: AtomicU32,
    next_fd: AtomicI32,
    tracker: Mutex<MemoryVcsmTracker>,
}

impl Default for MemoryVcsmBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl MemoryVcsmBackend {
    /// Creates a new in-memory VCSM backend.
    pub fn new() -> Self {
        Self {
            next_vcsm_h: AtomicU32::new(1),
            next_fd: AtomicI32::new(100),
            tracker: Mutex::new(MemoryVcsmTracker::default()),
        }
    }

    /// Returns a snapshot of live handles, mappings, and allocation counters.
    pub fn stats(&self) -> MemoryVcsmStats {
        let t = self.tracker.lock().unwrap_or_else(|e| e.into_inner());
        MemoryVcsmStats {
            active_vcsm_handles: t.vcsm_handles.len(),
            active_dmabuf_fds: t.dmabuf_fds.len(),
            active_mmaps: t.active_mmaps,
            active_locks: t.locked_handles.len(),
            total_allocs: t.total_allocs,
            total_frees: t.total_frees,
        }
    }
}

impl VcsmBackend for MemoryVcsmBackend {
    fn vcsm_malloc_cache(&self, size: usize, _cache_type: u32, _name: &str) -> VlcResult<u32> {
        if size == 0 {
            return Err(VlcError::InvalidArg("vcsm_malloc_cache size must be > 0".into()));
        }
        let h = self.next_vcsm_h.fetch_add(1, Ordering::Relaxed);
        let handle = if h == 0 {
            self.next_vcsm_h.fetch_add(1, Ordering::Relaxed)
        } else {
            h
        };
        let mut t = self.tracker.lock().unwrap_or_else(|e| e.into_inner());
        t.vcsm_handles.insert(handle);
        t.total_allocs += 1;
        Ok(handle)
    }

    fn vcsm_vc_hdl_from_hdl(&self, vcsm_h: u32) -> VlcResult<u32> {
        if vcsm_h == 0 {
            return Err(VlcError::InvalidArg("invalid vcsm handle 0".into()));
        }
        let t = self.tracker.lock().unwrap_or_else(|e| e.into_inner());
        if !t.vcsm_handles.contains(&vcsm_h) {
            return Err(VlcError::NotFound(format!("unknown vcsm handle {vcsm_h}")));
        }
        Ok(vcsm_h.wrapping_add(0x1000))
    }

    fn vcsm_export_dmabuf(&self, vcsm_h: u32) -> VlcResult<i32> {
        let mut t = self.tracker.lock().unwrap_or_else(|e| e.into_inner());
        if !t.vcsm_handles.contains(&vcsm_h) {
            return Err(VlcError::NotFound(format!("unknown vcsm handle {vcsm_h}")));
        }
        let fd = self.next_fd.fetch_add(1, Ordering::Relaxed);
        t.dmabuf_fds.insert(fd);
        Ok(fd)
    }

    fn mmap_dmabuf(&self, fd: i32, size: usize) -> VlcResult<Vec<u8>> {
        if fd < 0 {
            return Err(VlcError::InvalidArg("invalid dmabuf fd".into()));
        }
        let mut t = self.tracker.lock().unwrap_or_else(|e| e.into_inner());
        if !t.dmabuf_fds.contains(&fd) {
            return Err(VlcError::NotFound(format!("unknown dmabuf fd {fd}")));
        }
        t.active_mmaps += 1;
        Ok(vec![0u8; size])
    }

    fn munmap_dmabuf(&self, _size: usize) {
        let mut t = self.tracker.lock().unwrap_or_else(|e| e.into_inner());
        t.active_mmaps = t.active_mmaps.saturating_sub(1);
    }

    fn close_fd(&self, fd: i32) {
        if fd >= 0 {
            let mut t = self.tracker.lock().unwrap_or_else(|e| e.into_inner());
            t.dmabuf_fds.remove(&fd);
        }
    }

    fn vcsm_lock(&self, vcsm_h: u32, size: usize) -> VlcResult<Vec<u8>> {
        let mut t = self.tracker.lock().unwrap_or_else(|e| e.into_inner());
        if !t.vcsm_handles.contains(&vcsm_h) {
            return Err(VlcError::NotFound(format!("unknown vcsm handle {vcsm_h}")));
        }
        t.locked_handles.insert(vcsm_h);
        Ok(vec![0u8; size])
    }

    fn vcsm_unlock_hdl(&self, vcsm_h: u32) {
        let mut t = self.tracker.lock().unwrap_or_else(|e| e.into_inner());
        t.locked_handles.remove(&vcsm_h);
    }

    fn vcsm_free(&self, vcsm_h: u32) {
        if vcsm_h != 0 {
            let mut t = self.tracker.lock().unwrap_or_else(|e| e.into_inner());
            if t.vcsm_handles.remove(&vcsm_h) {
                t.total_frees += 1;
            }
        }
    }
}

#[derive(Debug)]
struct CmaPoolFixedState {
    n_in: usize,
    n_out: usize,
    pool_size: usize,
    flight_size: i32,
    el_size: usize,
    pool: Option<Vec<Option<Arc<CmaBufInner>>>>,
    in_flight: i32,
}

/// Generic fixed-capacity, flight-limited buffer pool (`cma_pool_fixed_t`).
///
/// Reference count is held by the pool owner and by buffers currently checked out.
/// Idle buffers residing inside the pool's ring do not hold a strong reference to
/// the pool, avoiding reference cycles.
#[derive(Debug)]
pub struct CmaPoolFixed {
    ref_count: AtomicI32,
    state: Mutex<CmaPoolFixedState>,
    flight_cond: Condvar,
    is_cma: bool,
    name: Option<String>,
    backend: Arc<dyn VcsmBackend>,
    deleted: AtomicBool,
}

impl CmaPoolFixed {
    fn new(
        pool_size: usize,
        flight_size: i32,
        is_cma: bool,
        name: Option<&str>,
        backend: Arc<dyn VcsmBackend>,
    ) -> Arc<Self> {
        Arc::new(Self {
            ref_count: AtomicI32::new(1),
            state: Mutex::new(CmaPoolFixedState {
                n_in: 0,
                n_out: 0,
                pool_size,
                flight_size,
                el_size: 0,
                pool: None,
                in_flight: -flight_size,
            }),
            flight_cond: Condvar::new(),
            is_cma,
            name: name.map(str::to_owned),
            backend,
            deleted: AtomicBool::new(false),
        })
    }

    /// Returns the optional pool name.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Returns the configured pool capacity.
    pub fn pool_size(&self) -> usize {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).pool_size
    }

    /// Returns the configured flight limit.
    pub fn flight_size(&self) -> i32 {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).flight_size
    }

    /// Returns the current pool reference count.
    pub fn ref_count(&self) -> i32 {
        self.ref_count.load(Ordering::Acquire)
    }

    /// Returns the current element size configured in the pool.
    pub fn element_size(&self) -> usize {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).el_size
    }

    /// Returns the internal `in_flight` counter (starts at `-flight_size`).
    pub fn in_flight_count(&self) -> i32 {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).in_flight
    }

    /// Returns whether the pool has finished deletion (`ref_count` dropped to `<= 0`).
    pub fn is_deleted(&self) -> bool {
        self.deleted.load(Ordering::Acquire)
    }

    fn free_pool(pool: Vec<Option<Arc<CmaBufInner>>>) {
        for slot in pool.into_iter().flatten() {
            slot.delete_resources();
        }
    }

    fn delete_pool_now(&self) {
        if !self.deleted.swap(true, Ordering::AcqRel) {
            let deadpool = {
                let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
                st.pool.take()
            };
            if let Some(dp) = deadpool {
                Self::free_pool(dp);
            }
        }
    }

    fn add_ref(&self) {
        self.ref_count.fetch_add(1, Ordering::AcqRel);
    }

    fn unref(&self) {
        if self.ref_count.fetch_sub(1, Ordering::AcqRel) <= 1 {
            self.delete_pool_now();
        }
    }

    fn dec_in_flight(&self) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        st.in_flight -= 1;
        if st.in_flight == 0 {
            self.flight_cond.notify_one();
        }
    }

    fn get(
        self: &Arc<Self>,
        req_el_size: usize,
        inc_flight: bool,
        no_pool: bool,
    ) -> Option<Arc<CmaBufInner>> {
        let mut v: Option<Arc<CmaBufInner>> = None;
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());

        loop {
            if req_el_size != st.el_size {
                let deadpool = st.pool.take();
                st.n_in = 0;
                st.n_out = 0;
                st.el_size = req_el_size;

                if let Some(dp) = deadpool {
                    // Drop mutex before freeing pooled elements in case deallocation is slow.
                    drop(st);
                    Self::free_pool(dp);
                    st = self.state.lock().unwrap_or_else(|e| e.into_inner());
                    continue;
                }
            }

            // Late abort on flush (req_el_size == 0) so the pool can still be killed.
            if req_el_size == 0 {
                return None;
            }

            if !no_pool && st.pool_size > 0 {
                let n_in = st.n_in;
                if let Some(pool_vec) = st.pool.as_mut() {
                    if let Some(item) = pool_vec[n_in].take() {
                        st.n_in = inc_mod(n_in, st.pool_size);
                        v = Some(item);
                        break;
                    }
                }
            }

            if st.in_flight <= 0 {
                break;
            }

            st = self.flight_cond.wait(st).unwrap_or_else(|e| e.into_inner());
        }

        if inc_flight {
            st.in_flight += 1;
        }
        drop(st);

        if v.is_none() && req_el_size != 0 {
            v = CmaBufInner::alloc(self.is_cma, Arc::clone(&self.backend), req_el_size).ok();
        }

        if let Some(ref buf) = v {
            self.add_ref();
            *buf.pool.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::clone(self));
        } else if inc_flight {
            self.dec_in_flight();
        }

        v
    }

    fn put(&self, v: Arc<CmaBufInner>, el_size: usize, was_in_flight: bool) {
        let mut leftover: Option<Arc<CmaBufInner>> = None;

        {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());

            let can_recycle = el_size == st.el_size
                && st.pool_size > 0
                && st
                    .pool
                    .as_ref()
                    .is_none_or(|p| p[st.n_out].is_none());

            if can_recycle {
                if st.pool.is_none() {
                    st.pool = Some(vec![None; st.pool_size]);
                }
                let n_out = st.n_out;
                if let Some(pool_vec) = st.pool.as_mut() {
                    pool_vec[n_out] = Some(v);
                    st.n_out = inc_mod(n_out, st.pool_size);
                }
            } else {
                leftover = Some(v);
            }

            if was_in_flight {
                st.in_flight -= 1;
            }

            self.flight_cond.notify_one();
        }

        if let Some(discard) = leftover {
            discard.delete_resources();
        }

        self.unref();
    }

    fn kill(self: &Arc<Self>) {
        // Flush pooled buffers immediately to reclaim memory ASAP.
        let _ = self.get(0, false, false);
        self.unref();
    }
}

impl Drop for CmaPoolFixed {
    fn drop(&mut self) {
        self.delete_pool_now();
    }
}

#[derive(Debug)]
struct CmaBufInner {
    ref_count: AtomicI32,
    pool: Mutex<Option<Arc<CmaPoolFixed>>>,
    in_flight: AtomicBool,
    is_cma: bool,
    size: usize,
    vcsm_h: AtomicU32,
    vc_h: AtomicU32,
    fd: AtomicI32,
    mmap: Mutex<Option<Vec<u8>>>,
    deleted: AtomicBool,
    backend: Arc<dyn VcsmBackend>,
}

impl CmaBufInner {
    fn alloc(is_cma: bool, backend: Arc<dyn VcsmBackend>, size: usize) -> VlcResult<Arc<Self>> {
        let buf = Arc::new(Self {
            ref_count: AtomicI32::new(0),
            pool: Mutex::new(None),
            in_flight: AtomicBool::new(false),
            is_cma,
            size,
            vcsm_h: AtomicU32::new(0),
            vc_h: AtomicU32::new(0),
            fd: AtomicI32::new(INVALID_DMABUF_FD),
            mmap: Mutex::new(None),
            deleted: AtomicBool::new(false),
            backend,
        });

        let vcsm_h = match buf
            .backend
            .vcsm_malloc_cache(size, VCSM_ALLOC_CACHE_FLAGS, VCSM_ALLOC_LABEL)
        {
            Ok(h) if h != 0 => h,
            Ok(_) => {
                buf.delete_resources();
                return Err(VlcError::NoMem);
            }
            Err(e) => {
                buf.delete_resources();
                return Err(e);
            }
        };
        buf.vcsm_h.store(vcsm_h, Ordering::Release);

        let vc_h = match buf.backend.vcsm_vc_hdl_from_hdl(vcsm_h) {
            Ok(h) if h != 0 => h,
            Ok(_) => {
                buf.delete_resources();
                return Err(VlcError::Generic("vcsm_vc_hdl_from_hdl returned 0".into()));
            }
            Err(e) => {
                buf.delete_resources();
                return Err(e);
            }
        };
        buf.vc_h.store(vc_h, Ordering::Release);

        if is_cma {
            let fd = match buf.backend.vcsm_export_dmabuf(vcsm_h) {
                Ok(fd) if fd != INVALID_DMABUF_FD => fd,
                Ok(_) => {
                    buf.delete_resources();
                    return Err(VlcError::Io("vcsm_export_dmabuf returned -1".into()));
                }
                Err(e) => {
                    buf.delete_resources();
                    return Err(e);
                }
            };
            buf.fd.store(fd, Ordering::Release);

            let mapped = match buf.backend.mmap_dmabuf(fd, size) {
                Ok(mem) => mem,
                Err(e) => {
                    buf.delete_resources();
                    return Err(e);
                }
            };
            *buf.mmap.lock().unwrap_or_else(|e| e.into_inner()) = Some(mapped);
        } else {
            let locked = match buf.backend.vcsm_lock(vcsm_h, size) {
                Ok(mem) => mem,
                Err(e) => {
                    buf.delete_resources();
                    return Err(e);
                }
            };
            *buf.mmap.lock().unwrap_or_else(|e| e.into_inner()) = Some(locked);
        }

        Ok(buf)
    }

    /// Releases underlying VCSM/dmabuf/mmap resources (`cma_pool_delete`).
    fn delete_resources(&self) {
        if self.deleted.swap(true, Ordering::AcqRel) {
            return;
        }
        debug_assert_eq!(self.ref_count.load(Ordering::Acquire), 0);

        let vcsm_h = self.vcsm_h.swap(0, Ordering::AcqRel);
        let mapped = self.mmap.lock().unwrap_or_else(|e| e.into_inner()).take();
        if mapped.is_some() {
            if self.is_cma {
                self.backend.munmap_dmabuf(self.size);
            } else if vcsm_h != 0 {
                self.backend.vcsm_unlock_hdl(vcsm_h);
            }
        }

        let fd = self.fd.swap(INVALID_DMABUF_FD, Ordering::AcqRel);
        if fd != INVALID_DMABUF_FD {
            self.backend.close_fd(fd);
        }

        if vcsm_h != 0 {
            self.backend.vcsm_free(vcsm_h);
        }
    }
}

impl Drop for CmaBufInner {
    fn drop(&mut self) {
        self.delete_resources();
    }
}

/// Reference-counted CMA/VCSM buffer handle (`cma_buf_t`).
///
/// Cloning via [`Clone`] or [`cma_buf_ref`] increments the buffer's atomic reference count.
/// Dropping or passing to [`cma_buf_unref`] decrements the count and returns the buffer to
/// its owning [`CmaBufPool`] once the count drops to zero.
#[derive(Debug)]
pub struct CmaBuf {
    inner: Option<Arc<CmaBufInner>>,
}

impl CmaBuf {
    fn inner(&self) -> &Arc<CmaBufInner> {
        self.inner
            .as_ref()
            .expect("CmaBuf accessed after unref")
    }

    /// Returns the buffer size in bytes (`cma_buf_size`).
    pub fn size(&self) -> usize {
        self.inner().size
    }

    /// Returns the VideoCore handle for zero-copy MMAL buffers (`cma_buf_vc_handle`).
    pub fn vc_handle(&self) -> u32 {
        self.inner().vc_h.load(Ordering::Acquire)
    }

    /// Returns the VCSM handle from the initial allocation.
    pub fn vcsm_handle(&self) -> u32 {
        self.inner().vcsm_h.load(Ordering::Acquire)
    }

    /// Returns the exported dmabuf file descriptor if CMA-backed.
    pub fn dmabuf_fd(&self) -> Option<i32> {
        let fd = self.inner().fd.load(Ordering::Acquire);
        (fd != INVALID_DMABUF_FD).then_some(fd)
    }

    /// Returns the current atomic reference count of this buffer.
    pub fn ref_count(&self) -> i32 {
        self.inner().ref_count.load(Ordering::Acquire)
    }

    /// Returns whether the buffer has a mapped ARM-side address space.
    pub fn is_mapped(&self) -> bool {
        self.inner()
            .mmap
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some()
    }

    /// Reads the ARM-mapped buffer bytes via a closure (`cma_buf_addr` safe view).
    pub fn with_data<R>(&self, f: impl FnOnce(&[u8]) -> R) -> Option<R> {
        let guard = self.inner().mmap.lock().unwrap_or_else(|e| e.into_inner());
        guard.as_deref().map(f)
    }

    /// Mutably accesses the ARM-mapped buffer bytes via a closure (`cma_buf_addr` safe view).
    pub fn with_data_mut<R>(&self, f: impl FnOnce(&mut [u8]) -> R) -> Option<R> {
        let mut guard = self.inner().mmap.lock().unwrap_or_else(|e| e.into_inner());
        guard.as_deref_mut().map(f)
    }

    /// Increments the buffer reference count and returns a new handle (`cma_buf_ref`).
    pub fn add_ref(&self) -> Self {
        let inner = self.inner();
        inner.ref_count.fetch_add(1, Ordering::AcqRel);
        Self {
            inner: Some(Arc::clone(inner)),
        }
    }

    /// Releases this handle (`cma_buf_unref`), returning the buffer to its pool when the
    /// last reference drops.
    pub fn unref(mut self) {
        self.release_inner();
    }

    fn release_inner(&mut self) {
        if let Some(inner) = self.inner.take() {
            if inner.ref_count.fetch_sub(1, Ordering::AcqRel) <= 1 {
                let was_in_flight = inner.in_flight.swap(false, Ordering::AcqRel);
                let pool = inner.pool.lock().unwrap_or_else(|e| e.into_inner()).take();
                let size = inner.size;
                if let Some(pool) = pool {
                    pool.put(inner, size, was_in_flight);
                } else {
                    inner.delete_resources();
                }
            }
        }
    }
}

impl Clone for CmaBuf {
    fn clone(&self) -> Self {
        self.add_ref()
    }
}

impl Drop for CmaBuf {
    fn drop(&mut self) {
        self.release_inner();
    }
}

/// CMA/VCSM buffer pool (`cma_buf_pool_t`).
#[derive(Debug)]
pub struct CmaBufPool {
    pool: Option<Arc<CmaPoolFixed>>,
    is_cma: bool,
}

impl CmaBufPool {
    /// Creates a new [`CmaBufPool`] using the default [`MemoryVcsmBackend`] (`cma_buf_pool_new`).
    pub fn new(
        pool_size: u32,
        flight_size: u32,
        is_cma: bool,
        name: Option<&str>,
    ) -> VlcResult<Self> {
        Self::new_with_backend(
            pool_size,
            flight_size,
            is_cma,
            name,
            Arc::new(MemoryVcsmBackend::new()),
        )
    }

    /// Creates a new [`CmaBufPool`] using an explicit [`VcsmBackend`].
    pub fn new_with_backend(
        pool_size: u32,
        flight_size: u32,
        is_cma: bool,
        name: Option<&str>,
        backend: Arc<dyn VcsmBackend>,
    ) -> VlcResult<Self> {
        let flight_i32 = i32::try_from(flight_size).map_err(|_| {
            VlcError::InvalidArg("flight_size exceeds i32::MAX".into())
        })?;
        let pool = CmaPoolFixed::new(pool_size as usize, flight_i32, is_cma, name, backend);
        Ok(Self {
            pool: Some(pool),
            is_cma,
        })
    }

    /// Allocates or retrieves a pooled buffer of `size` bytes (`cma_buf_pool_alloc_buf`).
    pub fn alloc_buf(&self, size: usize) -> Option<CmaBuf> {
        let pool = self.pool.as_ref()?;
        let inner = pool.get(size, true, false)?;
        inner.in_flight.store(true, Ordering::Release);
        inner.ref_count.fetch_add(1, Ordering::AcqRel);
        Some(CmaBuf { inner: Some(inner) })
    }

    /// Returns whether this pool allocates CMA dmabuf-mapped buffers (`true`) or locked VCSM
    /// buffers (`false`).
    pub fn is_cma(&self) -> bool {
        self.is_cma
    }

    /// Returns a reference to the underlying [`CmaPoolFixed`], if still open.
    pub fn fixed_pool(&self) -> Option<&Arc<CmaPoolFixed>> {
        self.pool.as_ref()
    }

    /// Shuts down and deletes the pool (`cma_buf_pool_delete`).
    pub fn delete(mut self) {
        if let Some(pool) = self.pool.take() {
            pool.kill();
        }
    }
}

impl Drop for CmaBufPool {
    fn drop(&mut self) {
        if let Some(pool) = self.pool.take() {
            pool.kill();
        }
    }
}

/// C-API compatible wrapper for `cma_buf_size`.
pub fn cma_buf_size(cb: &CmaBuf) -> usize {
    cb.size()
}

/// C-API compatible wrapper for `cma_buf_vc_handle`.
pub fn cma_buf_vc_handle(cb: &CmaBuf) -> u32 {
    cb.vc_handle()
}

/// C-API compatible wrapper for `cma_buf_addr` (returns `true` if mapped and copies/reads via
/// [`CmaBuf::with_data`]).
pub fn cma_buf_addr_mapped(cb: &CmaBuf) -> bool {
    cb.is_mapped()
}

/// C-API compatible wrapper for `cma_buf_ref`.
pub fn cma_buf_ref(cb: Option<&CmaBuf>) -> Option<CmaBuf> {
    cb.map(CmaBuf::add_ref)
}

/// C-API compatible wrapper for `cma_buf_unref`.
pub fn cma_buf_unref(cb: Option<CmaBuf>) {
    if let Some(buf) = cb {
        buf.unref();
    }
}

/// C-API compatible wrapper for `cma_buf_pool_new`.
pub fn cma_buf_pool_new(
    pool_size: u32,
    flight_size: u32,
    is_cma: bool,
    name: Option<&str>,
) -> VlcResult<CmaBufPool> {
    CmaBufPool::new(pool_size, flight_size, is_cma, name)
}

/// C-API compatible wrapper for `cma_buf_pool_delete`.
pub fn cma_buf_pool_delete(cbp: Option<CmaBufPool>) {
    if let Some(pool) = cbp {
        pool.delete();
    }
}

/// C-API compatible wrapper for `cma_buf_pool_alloc_buf`.
pub fn cma_buf_pool_alloc_buf(cbp: &CmaBufPool, size: usize) -> Option<CmaBuf> {
    cbp.alloc_buf(size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inc_mod_wraps_correctly() {
        assert_eq!(inc_mod(0, 4), 1);
        assert_eq!(inc_mod(2, 4), 3);
        assert_eq!(inc_mod(3, 4), 0);
        assert_eq!(inc_mod(5, 4), 0);
        assert_eq!(inc_mod(0, 1), 0);
        assert_eq!(inc_mod(0, 0), 0);
    }

    #[test]
    fn pool_alloc_reuse_resize_and_refcounting() {
        let backend = Arc::new(MemoryVcsmBackend::new());
        let pool = CmaBufPool::new_with_backend(2, 4, true, Some("test_cma"), Arc::clone(&backend) as Arc<dyn VcsmBackend>)
            .expect("pool creation should succeed");

        let buf1 = cma_buf_pool_alloc_buf(&pool, 1024).expect("alloc buf1");
        assert_eq!(cma_buf_size(&buf1), 1024);
        assert_ne!(cma_buf_vc_handle(&buf1), 0);
        assert!(buf1.dmabuf_fd().is_some());
        assert!(cma_buf_addr_mapped(&buf1));
        assert_eq!(buf1.ref_count(), 1);

        let buf1_clone = cma_buf_ref(Some(&buf1)).expect("ref buf1");
        assert_eq!(buf1.ref_count(), 2);
        buf1_clone.with_data_mut(|d| d[0] = 0xAB);
        assert_eq!(buf1.with_data(|d| d[0]), Some(0xAB));

        // Unreffing one copy leaves the buffer checked out.
        cma_buf_unref(Some(buf1_clone));
        assert_eq!(buf1.ref_count(), 1);
        let vc_h_1 = cma_buf_vc_handle(&buf1);

        // Unreffing last copy returns it to the pool (does not free VCSM handle yet).
        cma_buf_unref(Some(buf1));
        let stats_pooled = backend.stats();
        assert_eq!(stats_pooled.active_vcsm_handles, 1);
        assert_eq!(stats_pooled.total_allocs, 1);
        assert_eq!(stats_pooled.total_frees, 0);

        // Requesting same size reuses the pooled buffer.
        let buf_reused = cma_buf_pool_alloc_buf(&pool, 1024).expect("reuse buf");
        assert_eq!(cma_buf_vc_handle(&buf_reused), vc_h_1);
        assert_eq!(backend.stats().total_allocs, 1);
        cma_buf_unref(Some(buf_reused));

        // Requesting a different element size purges the old pool and allocates fresh.
        let buf_resized = cma_buf_pool_alloc_buf(&pool, 2048).expect("resized buf");
        assert_eq!(cma_buf_size(&buf_resized), 2048);
        assert_ne!(cma_buf_vc_handle(&buf_resized), vc_h_1);
        assert_eq!(backend.stats().total_frees, 1);
        assert_eq!(backend.stats().active_vcsm_handles, 1);

        cma_buf_unref(Some(buf_resized));
        cma_buf_pool_delete(Some(pool));
        let final_stats = backend.stats();
        assert_eq!(final_stats.active_vcsm_handles, 0);
        assert_eq!(final_stats.active_dmabuf_fds, 0);
        assert_eq!(final_stats.active_mmaps, 0);
    }

    #[test]
    fn non_cma_pool_uses_lock_unlock_and_defers_pool_death_until_last_unref() {
        let backend = Arc::new(MemoryVcsmBackend::new());
        let pool = CmaBufPool::new_with_backend(2, 2, false, Some("vcsm_lock"), Arc::clone(&backend) as Arc<dyn VcsmBackend>)
            .expect("pool creation should succeed");
        let fixed = Arc::clone(pool.fixed_pool().expect("fixed pool"));

        let buf = cma_buf_pool_alloc_buf(&pool, 512).expect("alloc non-cma buf");
        assert!(buf.dmabuf_fd().is_none());
        assert!(buf.is_mapped());
        assert_eq!(backend.stats().active_locks, 1);
        assert_eq!(backend.stats().active_dmabuf_fds, 0);

        // Deleting pool while a buffer is still checked out keeps fixed pool alive until unref.
        cma_buf_pool_delete(Some(pool));
        assert!(!fixed.is_deleted());
        assert_eq!(fixed.ref_count(), 1);
        assert_eq!(backend.stats().active_vcsm_handles, 1);

        cma_buf_unref(Some(buf));
        assert!(fixed.is_deleted());
        assert_eq!(backend.stats().active_locks, 0);
        assert_eq!(backend.stats().active_vcsm_handles, 0);
    }

    #[derive(Debug)]
    struct FailingMmapBackend {
        inner: MemoryVcsmBackend,
    }

    impl VcsmBackend for FailingMmapBackend {
        fn vcsm_malloc_cache(&self, size: usize, cache_type: u32, name: &str) -> VlcResult<u32> {
            self.inner.vcsm_malloc_cache(size, cache_type, name)
        }
        fn vcsm_vc_hdl_from_hdl(&self, vcsm_h: u32) -> VlcResult<u32> {
            self.inner.vcsm_vc_hdl_from_hdl(vcsm_h)
        }
        fn vcsm_export_dmabuf(&self, vcsm_h: u32) -> VlcResult<i32> {
            self.inner.vcsm_export_dmabuf(vcsm_h)
        }
        fn mmap_dmabuf(&self, _fd: i32, _size: usize) -> VlcResult<Vec<u8>> {
            Err(VlcError::Io("simulated mmap failure".into()))
        }
        fn munmap_dmabuf(&self, size: usize) {
            self.inner.munmap_dmabuf(size);
        }
        fn close_fd(&self, fd: i32) {
            self.inner.close_fd(fd);
        }
        fn vcsm_lock(&self, vcsm_h: u32, size: usize) -> VlcResult<Vec<u8>> {
            self.inner.vcsm_lock(vcsm_h, size)
        }
        fn vcsm_unlock_hdl(&self, vcsm_h: u32) {
            self.inner.vcsm_unlock_hdl(vcsm_h);
        }
        fn vcsm_free(&self, vcsm_h: u32) {
            self.inner.vcsm_free(vcsm_h);
        }
    }

    #[test]
    fn alloc_failure_rolls_back_flight_count_and_resources() {
        let failing = Arc::new(FailingMmapBackend {
            inner: MemoryVcsmBackend::new(),
        });
        let pool = CmaBufPool::new_with_backend(2, 3, true, None, Arc::clone(&failing) as Arc<dyn VcsmBackend>)
            .expect("pool creation should succeed");
        let fixed = Arc::clone(pool.fixed_pool().expect("fixed pool"));

        assert_eq!(fixed.in_flight_count(), -3);
        assert!(cma_buf_pool_alloc_buf(&pool, 256).is_none());
        // Flight count rolled back and partially acquired fd/vcsm handle freed.
        assert_eq!(fixed.in_flight_count(), -3);
        assert_eq!(fixed.ref_count(), 1);
        assert_eq!(failing.inner.stats().active_dmabuf_fds, 0);
        assert_eq!(failing.inner.stats().active_vcsm_handles, 0);
    }
}
