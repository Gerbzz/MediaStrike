//! Pure-Rust port of `videolan/vlc` `modules/hw/nvdec/hw_pool.c` (and `hw_pool.h` API contract).
//!
//! Copyright (C) 2019-2020 VLC authors and VideoLAN
//! Upstream authors: Jai Luthra, Quentin Chateau, Steve Lhomme
//!
//! Licensed under the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version (LGPL-2.1-or-later).

use std::collections::VecDeque;
use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Maximum number of hardware surfaces managed by a single `HwPool`
/// (`void *res[64]` in `struct hw_pool_t`).
pub const HW_POOL_MAX_RESOURCES: usize = 64;

/// Minimal video format descriptor (`video_format_t`) passed to `picture_NewFromResource`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
}

impl VideoFormat {
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            sar: VlcRational::new(1, 1),
        }
    }
}

/// Hardware decoder video context (`vlc_video_context`) with explicit hold/release tracking.
#[derive(Debug)]
pub struct VideoContext {
    pub device_type: VlcFourcc,
    pub label: String,
    holds: AtomicUsize,
}

impl VideoContext {
    /// Creates a new video context with an initial hold count of `1`.
    pub fn new(device_type: VlcFourcc, label: impl Into<String>) -> Arc<Self> {
        Arc::new(Self {
            device_type,
            label: label.into(),
            holds: AtomicUsize::new(1),
        })
    }

    /// Mirrors `vlc_video_context_Hold`.
    pub fn hold(&self) -> usize {
        self.holds.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// Mirrors `vlc_video_context_Release`.
    pub fn release_hold(&self) -> usize {
        let prev = self.holds.fetch_sub(1, Ordering::AcqRel);
        prev.saturating_sub(1)
    }

    /// Current active hold count on this video context.
    pub fn hold_count(&self) -> usize {
        self.holds.load(Ordering::Acquire)
    }
}

/// Owner callbacks (`struct hw_pool_owner` / `hw_pool_owner_t`) for surface lifecycle.
pub trait HwPoolOwner: Sized {
    /// Hardware surface handle type stored in `hw_pool_t::res` (up to [`HW_POOL_MAX_RESOURCES`]).
    type Resource: Clone;
    /// Attached picture context type (`picture_context_t`) created per checked-out picture.
    type Context;

    /// Releases all registered hardware surface handles when the pool's reference count reaches zero.
    fn release_resources(&mut self, buffers: &[Self::Resource]);

    /// Attaches a hardware `picture_context_t` to a checked-out picture for `surface`.
    /// Returning `None` rejects the checkout and returns the picture slot to the pool.
    fn attach_picture(
        &mut self,
        pool: &HwPool<Self>,
        surface: &Self::Resource,
    ) -> Option<Self::Context>;
}

#[derive(Debug)]
struct PicturePoolInner {
    capacity: usize,
    free_slots: VecDeque<usize>,
    in_use: Vec<bool>,
}

#[derive(Debug)]
struct PicturePoolState {
    inner: Mutex<PicturePoolInner>,
    slot_returned: Condvar,
}

impl PicturePoolState {
    fn new(capacity: usize) -> Self {
        let free_slots = (0..capacity).collect();
        let in_use = vec![false; capacity];
        Self {
            inner: Mutex::new(PicturePoolInner {
                capacity,
                free_slots,
                in_use,
            }),
            slot_returned: Condvar::new(),
        }
    }

    fn try_acquire(&self) -> Option<usize> {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let idx = inner.free_slots.pop_front()?;
        inner.in_use[idx] = true;
        Some(idx)
    }

    fn acquire(&self) -> usize {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(idx) = inner.free_slots.pop_front() {
                inner.in_use[idx] = true;
                return idx;
            }
            inner = self
                .slot_returned
                .wait(inner)
                .unwrap_or_else(|e| e.into_inner());
        }
    }

    fn acquire_timeout(&self, timeout: Duration) -> Option<usize> {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(idx) = inner.free_slots.pop_front() {
            inner.in_use[idx] = true;
            return Some(idx);
        }
        if timeout.is_zero() {
            return None;
        }
        let deadline = Instant::now() + timeout;
        loop {
            let now = Instant::now();
            if now >= deadline {
                return None;
            }
            let remaining = deadline - now;
            let (guard, wait_res) = self
                .slot_returned
                .wait_timeout(inner, remaining)
                .unwrap_or_else(|e| e.into_inner());
            inner = guard;
            if let Some(idx) = inner.free_slots.pop_front() {
                inner.in_use[idx] = true;
                return Some(idx);
            }
            if wait_res.timed_out() {
                return None;
            }
        }
    }

    fn release_slot(&self, idx: usize) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if idx < inner.capacity && inner.in_use[idx] {
            inner.in_use[idx] = false;
            inner.free_slots.push_back(idx);
            self.slot_returned.notify_one();
        }
    }

    fn available_count(&self) -> usize {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.free_slots.len()
    }
}

/// Checked-out picture (`picture_t`) from an [`HwPool`].
///
/// Mirrors the `hw_pool.h` contract: `p_sys` is always cleared (`has_sys() == false`),
/// and dropping this value returns the underlying slot to the pool.
pub struct HwPicture<C> {
    format: VideoFormat,
    context: Option<C>,
    pool_state: Arc<PicturePoolState>,
    slot_index: usize,
    has_p_sys: bool,
}

impl<C> HwPicture<C> {
    pub fn format(&self) -> &VideoFormat {
        &self.format
    }

    pub fn context(&self) -> Option<&C> {
        self.context.as_ref()
    }

    pub fn context_mut(&mut self) -> Option<&mut C> {
        self.context.as_mut()
    }

    /// Always `false`, preserving the `hw_pool.h` guarantee that `picture.p_sys` is `NULL`.
    pub fn has_sys(&self) -> bool {
        self.has_p_sys
    }

    /// Slot index in `[0, pool_size)` backing this picture.
    pub fn slot_index(&self) -> usize {
        self.slot_index
    }
}

impl<C: fmt::Debug> fmt::Debug for HwPicture<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HwPicture")
            .field("format", &self.format)
            .field("context", &self.context)
            .field("slot_index", &self.slot_index)
            .field("has_p_sys", &self.has_p_sys)
            .finish()
    }
}

impl<C> Drop for HwPicture<C> {
    fn drop(&mut self) {
        self.pool_state.release_slot(self.slot_index);
    }
}

struct HwPoolInner<O: HwPoolOwner> {
    vctx: Arc<VideoContext>,
    owner: Mutex<O>,
    format: VideoFormat,
    res: Vec<O::Resource>,
    picture_pool: Option<Arc<PicturePoolState>>,
}

impl<O: HwPoolOwner> Drop for HwPoolInner<O> {
    fn drop(&mut self) {
        let mut owner = self.owner.lock().unwrap_or_else(|e| e.into_inner());
        owner.release_resources(&self.res);
        drop(owner);
        let _ = self.picture_pool.take();
        self.vctx.release_hold();
    }
}

/// Reference-counted hardware-backed picture pool (`hw_pool_t`).
pub struct HwPool<O: HwPoolOwner> {
    inner: Arc<HwPoolInner<O>>,
}

impl<O: HwPoolOwner> Clone for HwPool<O> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl<O: HwPoolOwner> HwPool<O> {
    /// Creates a new hardware picture pool (`hw_pool_Create`).
    ///
    /// Accepts `1..=HW_POOL_MAX_RESOURCES` surface handles, holds `vctx`, and
    /// initializes the atomic reference count to `1`.
    pub fn create(
        owner: O,
        format: VideoFormat,
        vctx: Arc<VideoContext>,
        buffers: &[O::Resource],
    ) -> VlcResult<Self> {
        if buffers.is_empty() || buffers.len() > HW_POOL_MAX_RESOURCES {
            return Err(VlcError::InvalidArg(format!(
                "hw_pool_Create: pics_count {} out of range 1..={HW_POOL_MAX_RESOURCES}",
                buffers.len()
            )));
        }

        let picture_pool = Arc::new(PicturePoolState::new(buffers.len()));
        vctx.hold();

        Ok(Self {
            inner: Arc::new(HwPoolInner {
                vctx,
                owner: Mutex::new(owner),
                format,
                res: buffers.to_vec(),
                picture_pool: Some(picture_pool),
            }),
        })
    }

    /// Increments the pool reference count and returns a new handle (`hw_pool_AddRef`).
    pub fn add_ref(&self) -> Self {
        self.clone()
    }

    /// Releases this pool handle (`hw_pool_Release`).
    ///
    /// When the last handle is dropped, `HwPoolOwner::release_resources`, picture pool
    /// teardown, and `vlc_video_context_Release` run automatically.
    pub fn release(self) {
        drop(self);
    }

    /// Current reference count on the pool.
    pub fn ref_count(&self) -> usize {
        Arc::strong_count(&self.inner)
    }

    /// Total number of surface slots managed by this pool.
    pub fn pool_size(&self) -> usize {
        self.inner.res.len()
    }

    /// Number of picture slots currently idle and ready for checkout.
    pub fn available_count(&self) -> usize {
        self.inner
            .picture_pool
            .as_ref()
            .map_or(0, |p| p.available_count())
    }

    /// Associated hardware video context.
    pub fn video_context(&self) -> &Arc<VideoContext> {
        &self.inner.vctx
    }

    /// Associated video format.
    pub fn format(&self) -> &VideoFormat {
        &self.inner.format
    }

    /// Inspects the owner under lock (useful for diagnostics and tests).
    pub fn with_owner<R>(&self, f: impl FnOnce(&O) -> R) -> R {
        let owner = self.inner.owner.lock().unwrap_or_else(|e| e.into_inner());
        f(&owner)
    }

    fn checkout_slot(
        &self,
        pool_state: Arc<PicturePoolState>,
        slot_index: usize,
    ) -> VlcResult<HwPicture<O::Context>> {
        let mut pic = HwPicture {
            format: self.inner.format.clone(),
            context: None,
            pool_state,
            slot_index,
            has_p_sys: false,
        };

        let ctx = {
            let mut owner = self.inner.owner.lock().unwrap_or_else(|e| e.into_inner());
            owner.attach_picture(self, &self.inner.res[slot_index])
        };

        match ctx {
            Some(c) => {
                pic.context = Some(c);
                Ok(pic)
            }
            None => Err(VlcError::Generic(
                "hw_pool_Wait: owner.attach_picture failed".to_string(),
            )),
        }
    }

    /// Waits for an available picture from the pool and attaches its context (`hw_pool_Wait`).
    pub fn wait(&self) -> VlcResult<HwPicture<O::Context>> {
        let pool_state = self
            .inner
            .picture_pool
            .as_ref()
            .map(Arc::clone)
            .ok_or_else(|| VlcError::Generic("hw_pool_Wait: pool released".to_string()))?;
        let slot_index = pool_state.acquire();
        self.checkout_slot(pool_state, slot_index)
    }

    /// Non-blocking variant of [`HwPool::wait`].
    pub fn try_wait(&self) -> VlcResult<Option<HwPicture<O::Context>>> {
        let Some(pool_state) = self.inner.picture_pool.as_ref().map(Arc::clone) else {
            return Ok(None);
        };
        let Some(slot_index) = pool_state.try_acquire() else {
            return Ok(None);
        };
        self.checkout_slot(pool_state, slot_index).map(Some)
    }

    /// Bounded-wait variant of [`HwPool::wait`].
    pub fn wait_timeout(&self, timeout: Duration) -> VlcResult<Option<HwPicture<O::Context>>> {
        let Some(pool_state) = self.inner.picture_pool.as_ref().map(Arc::clone) else {
            return Ok(None);
        };
        let Some(slot_index) = pool_state.acquire_timeout(timeout) else {
            return Ok(None);
        };
        self.checkout_slot(pool_state, slot_index).map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    #[derive(Clone)]
    struct TestState {
        released: Arc<Mutex<Vec<u64>>>,
        fail_next_attach: Arc<AtomicBool>,
    }

    impl TestState {
        fn new() -> Self {
            Self {
                released: Arc::new(Mutex::new(Vec::new())),
                fail_next_attach: Arc::new(AtomicBool::new(false)),
            }
        }
    }

    struct TestContext {
        surface_id: u64,
        _pool: HwPool<TestState>,
    }

    impl HwPoolOwner for TestState {
        type Resource = u64;
        type Context = TestContext;

        fn release_resources(&mut self, buffers: &[Self::Resource]) {
            self.released.lock().unwrap().extend_from_slice(buffers);
        }

        fn attach_picture(
            &mut self,
            pool: &HwPool<Self>,
            surface: &Self::Resource,
        ) -> Option<Self::Context> {
            if self.fail_next_attach.swap(false, Ordering::AcqRel) {
                return None;
            }
            Some(TestContext {
                surface_id: *surface,
                _pool: pool.add_ref(),
            })
        }
    }

    fn test_fmt_and_ctx() -> (VideoFormat, Arc<VideoContext>) {
        let fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"NV12"), 1920, 1080);
        let vctx = VideoContext::new(VlcFourcc::from_bytes(*b"NVDC"), "nvdec-test");
        (fmt, vctx)
    }

    #[test]
    fn create_validates_bounds_and_holds_vctx() {
        let (fmt, vctx) = test_fmt_and_ctx();
        assert_eq!(vctx.hold_count(), 1);

        let empty: [u64; 0] = [];
        assert!(matches!(
            HwPool::create(TestState::new(), fmt.clone(), Arc::clone(&vctx), &empty),
            Err(VlcError::InvalidArg(_))
        ));

        let too_many = vec![1u64; HW_POOL_MAX_RESOURCES + 1];
        assert!(matches!(
            HwPool::create(TestState::new(), fmt.clone(), Arc::clone(&vctx), &too_many),
            Err(VlcError::InvalidArg(_))
        ));

        let state = TestState::new();
        let released = Arc::clone(&state.released);
        let pool = HwPool::create(state, fmt, Arc::clone(&vctx), &[10, 20, 30]).unwrap();
        assert_eq!(pool.pool_size(), 3);
        assert_eq!(pool.available_count(), 3);
        assert_eq!(pool.ref_count(), 1);
        assert_eq!(vctx.hold_count(), 2);

        pool.release();
        assert_eq!(vctx.hold_count(), 1);
        assert_eq!(*released.lock().unwrap(), vec![10, 20, 30]);
    }

    #[test]
    fn add_ref_and_release_refcount_lifecycle() {
        let (fmt, vctx) = test_fmt_and_ctx();
        let state = TestState::new();
        let released = Arc::clone(&state.released);

        let pool = HwPool::create(state, fmt, Arc::clone(&vctx), &[7, 8]).unwrap();
        let pool_ref2 = pool.add_ref();
        assert_eq!(pool.ref_count(), 2);

        pool.release();
        assert!(released.lock().unwrap().is_empty());
        assert_eq!(pool_ref2.ref_count(), 1);
        assert_eq!(vctx.hold_count(), 2);

        pool_ref2.release();
        assert_eq!(*released.lock().unwrap(), vec![7, 8]);
        assert_eq!(vctx.hold_count(), 1);
    }

    #[test]
    fn wait_checkout_clears_p_sys_and_recycles_on_drop() {
        let (fmt, vctx) = test_fmt_and_ctx();
        let state = TestState::new();
        let released = Arc::clone(&state.released);

        let pool = HwPool::create(state, fmt, vctx, &[101, 202]).unwrap();

        let p1 = pool.try_wait().unwrap().expect("slot 0 available");
        let p2 = pool.wait().unwrap();
        assert!(!p1.has_sys());
        assert!(!p2.has_sys());
        assert_eq!(p1.context().unwrap().surface_id, 101);
        assert_eq!(p2.context().unwrap().surface_id, 202);
        assert_eq!(pool.available_count(), 0);

        // Pool is exhausted while both pictures are checked out.
        assert!(pool.try_wait().unwrap().is_none());
        assert!(pool.wait_timeout(Duration::from_millis(1)).unwrap().is_none());

        // Dropping the caller's pool handle keeps resources alive while pictures hold refs.
        pool.release();
        assert!(released.lock().unwrap().is_empty());

        // Drop p1; p2's context still holds a pool ref, so we can check out slot 0 again via p2's pool handle.
        drop(p1);
        let p3 = p2
            .context()
            .unwrap()
            ._pool
            .wait_timeout(Duration::from_millis(1))
            .unwrap()
            .expect("slot 0 recycled");
        assert_eq!(p3.context().unwrap().surface_id, 101);

        drop(p2);
        assert!(released.lock().unwrap().is_empty());
        drop(p3);
        assert_eq!(*released.lock().unwrap(), vec![101, 202]);
    }

    #[test]
    fn attach_picture_failure_returns_slot_to_pool() {
        let (fmt, vctx) = test_fmt_and_ctx();
        let state = TestState::new();
        state.fail_next_attach.store(true, Ordering::Release);

        let pool = HwPool::create(state, fmt, vctx, &[42]).unwrap();
        assert!(pool.wait().is_err());
        assert_eq!(pool.available_count(), 1);

        let pic = pool.try_wait().unwrap().expect("slot recovered after error");
        assert_eq!(pic.context().unwrap().surface_id, 42);
    }
}
