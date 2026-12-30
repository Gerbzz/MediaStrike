//! Pure-Rust port of `videolan/vlc` header `modules/hw/nvdec/hw_pool.h`.
//!
//! Upstream source: `modules/hw/nvdec/hw_pool.h`
//! Copyright (C) 2019-2020 VLC authors and VideoLAN
//! Authors: Jai Luthra, Quentin Chateau, Steve Lhomme
//!
//! License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//! matching upstream `modules/hw/nvdec/hw_pool.h`.
//!
//! Provides a reference-counted hardware picture pool (`HwPool` / `hw_pool_t`)
//! backed by caller-owned hardware surface handles and `HwPoolOwner` callbacks
//! (`release_resources` and `attach_picture`).

use std::collections::VecDeque;
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use crate::prelude::*;

/// Maximum number of hardware surfaces managed by a single `hw_pool_t`
/// (matches upstream `hw_pool.c` `void *res[64]`).
pub const HW_POOL_MAX_PICTURES: usize = 64;

/// Minimal video format descriptor (`video_format_t`) associated with pool pictures.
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
    /// Creates a `VideoFormat` with full visible dimensions and 1:1 SAR.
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

/// Hardware decoder video context (`vlc_video_context`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoContext {
    pub device_id: u64,
    pub name: String,
}

impl VideoContext {
    /// Creates a new `VideoContext` identifier.
    pub fn new(device_id: u64, name: impl Into<String>) -> Self {
        Self {
            device_id,
            name: name.into(),
        }
    }
}

impl Default for VideoContext {
    fn default() -> Self {
        Self {
            device_id: 0,
            name: String::from("nvdec"),
        }
    }
}

/// Hardware picture context attached to an acquired `Picture` (`picture_context_t`).
#[derive(Debug, Clone)]
pub struct PictureContext<B = usize> {
    pub surface: B,
    pub video_context: Option<Arc<VideoContext>>,
}

impl<B> PictureContext<B> {
    /// Creates a new `PictureContext` bound to a hardware surface and optional video context.
    pub fn new(surface: B, video_context: Option<Arc<VideoContext>>) -> Self {
        Self {
            surface,
            video_context,
        }
    }
}

/// Callback type invoked when the last pool reference is released (`release_resources`).
pub type ReleaseResourcesFn<S, B> = Box<dyn FnMut(&mut S, &[B]) + Send>;

/// Callback type invoked when a surface is checked out via `hw_pool_Wait` (`attach_picture`).
pub type AttachPictureFn<S, B> =
    Box<dyn FnMut(&mut S, &HwPool<S, B>, &B) -> Option<PictureContext<B>> + Send>;

/// Owner callbacks and private state (`struct hw_pool_owner` / `hw_pool_owner_t`).
pub struct HwPoolOwner<S = (), B = usize> {
    pub sys: S,
    pub release_resources: ReleaseResourcesFn<S, B>,
    pub attach_picture: AttachPictureFn<S, B>,
}

impl<S, B> HwPoolOwner<S, B> {
    /// Constructs a new `HwPoolOwner` from user state and lifecycle callbacks.
    pub fn new(
        sys: S,
        release_resources: impl FnMut(&mut S, &[B]) + Send + 'static,
        attach_picture: impl FnMut(&mut S, &HwPool<S, B>, &B) -> Option<PictureContext<B>> + Send + 'static,
    ) -> Self {
        Self {
            sys,
            release_resources: Box::new(release_resources),
            attach_picture: Box::new(attach_picture),
        }
    }
}

struct PoolQueueState<B> {
    buffers: Vec<B>,
    free_slots: VecDeque<usize>,
    closed: bool,
}

struct PoolQueue<B> {
    state: Mutex<PoolQueueState<B>>,
    available: Condvar,
}

impl<B> fmt::Debug for PoolQueue<B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut s = f.debug_struct("PoolQueue");
        match self.state.try_lock() {
            Ok(guard) => s
                .field("capacity", &guard.buffers.len())
                .field("available", &guard.free_slots.len())
                .field("closed", &guard.closed)
                .finish(),
            Err(_) => s.field("state", &"<locked>").finish(),
        }
    }
}

impl<B> PoolQueue<B> {
    fn new(buffers: Vec<B>) -> Self {
        let count = buffers.len();
        let free_slots = (0..count).collect();
        Self {
            state: Mutex::new(PoolQueueState {
                buffers,
                free_slots,
                closed: false,
            }),
            available: Condvar::new(),
        }
    }

    fn return_slot(&self, slot_idx: usize) {
        if let Ok(mut guard) = self.state.lock() {
            if slot_idx < guard.buffers.len() {
                guard.free_slots.push_back(slot_idx);
                self.available.notify_one();
            }
        }
    }

    fn close(&self) {
        if let Ok(mut guard) = self.state.lock() {
            guard.closed = true;
            self.available.notify_all();
        }
    }
}

#[derive(Debug)]
struct SlotGuard<B> {
    slot_idx: usize,
    queue: Arc<PoolQueue<B>>,
}

impl<B> Drop for SlotGuard<B> {
    fn drop(&mut self) {
        self.queue.return_slot(self.slot_idx);
    }
}

/// Picture checked out from `hw_pool_Wait` (`picture_t`).
///
/// Mirrors the `hw_pool.h` contract: `p_sys` is always `None` (NULL), and dropping
/// or calling `Picture::release` returns the underlying slot to the pool.
#[derive(Debug)]
pub struct Picture<B = usize> {
    pub format: VideoFormat,
    pub context: Option<PictureContext<B>>,
    pub date: VlcTick,
    /// Always `None` (`NULL`) for pictures returned by `hw_pool_Wait`.
    pub p_sys: Option<()>,
    slot_guard: Option<SlotGuard<B>>,
}

impl<B> Picture<B> {
    /// Returns the video format associated with this picture.
    pub fn format(&self) -> &VideoFormat {
        &self.format
    }

    /// Returns the attached hardware `PictureContext`, if any.
    pub fn context(&self) -> Option<&PictureContext<B>> {
        self.context.as_ref()
    }

    /// Explicitly releases the picture back into the pool.
    pub fn release(mut self) {
        self.context.take();
        self.slot_guard.take();
    }
}

struct HwPoolInner<S, B> {
    format: VideoFormat,
    vctx: Arc<VideoContext>,
    owner: Mutex<Option<HwPoolOwner<S, B>>>,
    queue: Arc<PoolQueue<B>>,
    rc: AtomicUsize,
    resources_released: AtomicBool,
}

impl<S, B: Clone> HwPoolInner<S, B> {
    fn finalize_release(&self) {
        if self.resources_released.swap(true, Ordering::AcqRel) {
            return;
        }
        self.queue.close();
        let owner_opt = self.owner.lock().ok().and_then(|mut g| g.take());
        if let Some(mut owner) = owner_opt {
            let buffers_snapshot = self
                .queue
                .state
                .lock()
                .map(|g| g.buffers.clone())
                .unwrap_or_default();
            (owner.release_resources)(&mut owner.sys, &buffers_snapshot);
        }
    }
}

impl<S, B> Drop for HwPoolInner<S, B> {
    fn drop(&mut self) {
        if !self.resources_released.swap(true, Ordering::AcqRel) {
            self.queue.close();
            if let Ok(mut guard) = self.owner.lock() {
                if let Some(mut owner) = guard.take() {
                    if let Ok(q) = self.queue.state.lock() {
                        (owner.release_resources)(&mut owner.sys, &q.buffers);
                    }
                }
            }
        }
    }
}

/// Hardware-backed picture pool (`hw_pool_t`).
pub struct HwPool<S = (), B = usize> {
    inner: Arc<HwPoolInner<S, B>>,
}

impl<S, B> Clone for HwPool<S, B> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl<S, B: Clone> HwPool<S, B> {
    /// Creates a new hardware picture pool (`hw_pool_Create`).
    pub fn create(
        owner: HwPoolOwner<S, B>,
        fmt: &VideoFormat,
        vctx: Arc<VideoContext>,
        buffers: Vec<B>,
    ) -> VlcResult<Self> {
        if buffers.is_empty() || buffers.len() > HW_POOL_MAX_PICTURES {
            return Err(VlcError::InvalidArg(format!(
                "hw_pool_Create: pics_count ({}) must be in 1..={HW_POOL_MAX_PICTURES}",
                buffers.len()
            )));
        }

        Ok(Self {
            inner: Arc::new(HwPoolInner {
                format: fmt.clone(),
                vctx,
                owner: Mutex::new(Some(owner)),
                queue: Arc::new(PoolQueue::new(buffers)),
                rc: AtomicUsize::new(1),
                resources_released: AtomicBool::new(false),
            }),
        })
    }

    /// Increments the pool's atomic reference count (`hw_pool_AddRef`).
    ///
    /// Returns `true` if a live reference was acquired, or `false` if already released.
    pub fn add_ref(&self) -> bool {
        let mut cur = self.inner.rc.load(Ordering::Acquire);
        loop {
            let Some(next) = (cur != 0).then(|| cur.checked_add(1)).flatten() else {
                return false;
            };
            match self.inner.rc.compare_exchange_weak(
                cur,
                next,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => return true,
                Err(actual) => cur = actual,
            }
        }
    }

    /// Decrements the pool's atomic reference count (`hw_pool_Release`).
    ///
    /// When the count reaches zero, invokes `owner.release_resources` and closes the pool.
    pub fn release(&self) {
        let mut cur = self.inner.rc.load(Ordering::Acquire);
        loop {
            let Some(next) = cur.checked_sub(1) else {
                return;
            };
            match self.inner.rc.compare_exchange_weak(
                cur,
                next,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(prev) => {
                    if prev == 1 {
                        self.inner.finalize_release();
                    }
                    return;
                }
                Err(actual) => cur = actual,
            }
        }
    }

    /// Returns the current reference count.
    pub fn ref_count(&self) -> usize {
        self.inner.rc.load(Ordering::Acquire)
    }

    /// Returns the number of total surface buffers managed by this pool.
    pub fn capacity(&self) -> usize {
        self.inner
            .queue
            .state
            .lock()
            .map(|g| g.buffers.len())
            .unwrap_or(0)
    }

    /// Returns the number of currently available (unacquired) surfaces.
    pub fn available_count(&self) -> usize {
        self.inner
            .queue
            .state
            .lock()
            .map(|g| g.free_slots.len())
            .unwrap_or(0)
    }

    /// Returns `true` if the pool has been released/closed.
    pub fn is_closed(&self) -> bool {
        self.inner.resources_released.load(Ordering::Acquire)
    }

    /// Returns the associated `VideoContext`.
    pub fn video_context(&self) -> &Arc<VideoContext> {
        &self.inner.vctx
    }

    /// Returns the configured `VideoFormat`.
    pub fn format(&self) -> &VideoFormat {
        &self.inner.format
    }

    /// Non-blocking attempt to acquire a picture from the pool.
    pub fn try_wait(&self) -> Option<Picture<B>> {
        if self.is_closed() {
            return None;
        }
        let (slot_idx, surface) = {
            let mut guard = self.inner.queue.state.lock().ok()?;
            if guard.closed {
                return None;
            }
            let idx = guard.free_slots.pop_front()?;
            let surf = guard.buffers[idx].clone();
            (idx, surf)
        };
        self.finish_acquire(slot_idx, surface)
    }

    /// Waits up to `timeout` for a picture to become available from the pool.
    pub fn wait_timeout(&self, timeout: Duration) -> Option<Picture<B>> {
        if self.is_closed() {
            return None;
        }
        let (slot_idx, surface) = {
            let guard = self.inner.queue.state.lock().ok()?;
            let (mut guard, wait_res) = self
                .inner
                .queue
                .available
                .wait_timeout_while(guard, timeout, |s| !s.closed && s.free_slots.is_empty())
                .ok()?;
            if wait_res.timed_out() && guard.free_slots.is_empty() {
                return None;
            }
            if guard.closed {
                return None;
            }
            let idx = guard.free_slots.pop_front()?;
            let surf = guard.buffers[idx].clone();
            (idx, surf)
        };
        self.finish_acquire(slot_idx, surface)
    }

    /// Waits for a new picture to be available from the pool (`hw_pool_Wait`).
    ///
    /// Returns `None` if the pool is closed/released or if `attach_picture` fails.
    /// `Picture::p_sys` is always `None` (`NULL`).
    pub fn wait(&self) -> Option<Picture<B>> {
        if self.is_closed() {
            return None;
        }
        let (slot_idx, surface) = {
            let guard = self.inner.queue.state.lock().ok()?;
            let mut guard = self
                .inner
                .queue
                .available
                .wait_while(guard, |s| !s.closed && s.free_slots.is_empty())
                .ok()?;
            if guard.closed {
                return None;
            }
            let idx = guard.free_slots.pop_front()?;
            let surf = guard.buffers[idx].clone();
            (idx, surf)
        };
        self.finish_acquire(slot_idx, surface)
    }

    fn finish_acquire(&self, slot_idx: usize, surface: B) -> Option<Picture<B>> {
        let mut owner_guard = self.inner.owner.lock().ok()?;
        let Some(owner) = owner_guard.as_mut() else {
            self.inner.queue.return_slot(slot_idx);
            return None;
        };

        let ctx = (owner.attach_picture)(&mut owner.sys, self, &surface);
        drop(owner_guard);

        match ctx {
            Some(context) => Some(Picture {
                format: self.inner.format.clone(),
                context: Some(context),
                date: VLC_TICK_INVALID,
                p_sys: None,
                slot_guard: Some(SlotGuard {
                    slot_idx,
                    queue: Arc::clone(&self.inner.queue),
                }),
            }),
            None => {
                self.inner.queue.return_slot(slot_idx);
                None
            }
        }
    }
}

/// C-compatible type alias for `HwPool`.
pub type hw_pool_t<S = (), B = usize> = HwPool<S, B>;
/// C-compatible type alias for `HwPoolOwner`.
pub type hw_pool_owner<S = (), B = usize> = HwPoolOwner<S, B>;
/// C-compatible type alias for `HwPoolOwner`.
pub type hw_pool_owner_t<S = (), B = usize> = HwPoolOwner<S, B>;
/// C-compatible type alias for `VideoFormat`.
pub type video_format_t = VideoFormat;
/// C-compatible type alias for `VideoContext`.
pub type vlc_video_context = VideoContext;
/// C-compatible type alias for `PictureContext`.
pub type picture_context_t<B = usize> = PictureContext<B>;
/// C-compatible type alias for `Picture`.
pub type picture_t<B = usize> = Picture<B>;

/// C-style constructor corresponding to `hw_pool_Create`.
pub fn hw_pool_Create<S, B: Clone>(
    owner: HwPoolOwner<S, B>,
    fmt: &VideoFormat,
    vctx: Arc<VideoContext>,
    buffers: Vec<B>,
) -> VlcResult<HwPool<S, B>> {
    HwPool::create(owner, fmt, vctx, buffers)
}

/// C-style refcount increment corresponding to `hw_pool_AddRef`.
pub fn hw_pool_AddRef<S, B: Clone>(pool: &HwPool<S, B>) {
    pool.add_ref();
}

/// C-style refcount decrement corresponding to `hw_pool_Release`.
pub fn hw_pool_Release<S, B: Clone>(pool: &HwPool<S, B>) {
    pool.release();
}

/// C-style blocking acquire corresponding to `hw_pool_Wait`.
///
/// The returned picture's `p_sys` is always `None`.
pub fn hw_pool_Wait<S, B: Clone>(pool: &HwPool<S, B>) -> Option<Picture<B>> {
    pool.wait()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct DummyOwnerState {
        attached_surfaces: Vec<u64>,
        released_surfaces: Vec<u64>,
        fail_attach: bool,
    }

    fn make_test_pool(
        surfaces: Vec<u64>,
        fail_attach: bool,
    ) -> VlcResult<HwPool<DummyOwnerState, u64>> {
        let fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"NV12"), 1920, 1080);
        let vctx = Arc::new(VideoContext::new(7, "cuda-nvdec"));
        let owner = HwPoolOwner::new(
            DummyOwnerState {
                fail_attach,
                ..Default::default()
            },
            |sys, bufs| {
                sys.released_surfaces.extend_from_slice(bufs);
            },
            |sys, pool, &surface| {
                if sys.fail_attach {
                    return None;
                }
                sys.attached_surfaces.push(surface);
                Some(PictureContext::new(surface, Some(Arc::clone(pool.video_context()))))
            },
        );
        hw_pool_Create(owner, &fmt, vctx, surfaces)
    }

    #[test]
    fn create_rejects_empty_and_oversized_buffers() {
        let empty = make_test_pool(Vec::new(), false);
        assert!(matches!(empty, Err(VlcError::InvalidArg(_))));

        let too_many: Vec<u64> = (0..=(HW_POOL_MAX_PICTURES as u64)).collect();
        let oversized = make_test_pool(too_many, false);
        assert!(matches!(oversized, Err(VlcError::InvalidArg(_))));
    }

    #[test]
    fn wait_attaches_context_keeps_p_sys_null_and_recycles_on_drop() {
        let pool = make_test_pool(vec![101, 102], false).expect("valid pool");
        assert_eq!(pool.capacity(), 2);
        assert_eq!(pool.available_count(), 2);

        let pic1 = hw_pool_Wait(&pool).expect("first pic");
        assert!(format!("{pic1:?}").contains("PoolQueue"));
        assert!(pic1.p_sys.is_none());
        assert_eq!(pic1.format().width, 1920);
        assert_eq!(pic1.context().map(|c| c.surface), Some(101));
        assert_eq!(pool.available_count(), 1);

        let pic2 = hw_pool_Wait(&pool).expect("second pic");
        assert!(pic2.p_sys.is_none());
        assert_eq!(pic2.context().map(|c| c.surface), Some(102));
        assert_eq!(pool.available_count(), 0);

        // Exhausted pool returns None immediately on try_wait and short wait_timeout.
        assert!(pool.try_wait().is_none());
        assert!(pool.wait_timeout(Duration::from_millis(1)).is_none());

        // Dropping pic1 returns slot 101 to the pool.
        pic1.release();
        assert_eq!(pool.available_count(), 1);
        let pic3 = hw_pool_Wait(&pool).expect("reclaimed pic");
        assert_eq!(pic3.context().map(|c| c.surface), Some(101));
    }

    #[test]
    fn attach_failure_returns_slot_to_pool() {
        let pool = make_test_pool(vec![55], true).expect("valid pool");
        assert!(hw_pool_Wait(&pool).is_none());
        assert_eq!(pool.available_count(), 1);
    }

    #[test]
    fn add_ref_and_release_lifecycle() {
        let released_log = Arc::new(Mutex::new(Vec::<u64>::new()));
        let released_log_cb = Arc::clone(&released_log);
        let fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"P010"), 3840, 2160);
        let vctx = Arc::new(VideoContext::default());
        let owner = HwPoolOwner::new(
            (),
            move |_, bufs| {
                if let Ok(mut log) = released_log_cb.lock() {
                    log.extend_from_slice(bufs);
                }
            },
            |_, pool, &surface| {
                hw_pool_AddRef(pool);
                Some(PictureContext::new(surface, Some(Arc::clone(pool.video_context()))))
            },
        );
        let pool = hw_pool_Create(owner, &fmt, vctx, vec![11, 22]).expect("pool");
        assert_eq!(pool.ref_count(), 1);

        let pic = hw_pool_Wait(&pool).expect("pic");
        assert_eq!(pool.ref_count(), 2);

        // First release drops refcount from 2 -> 1 without closing the pool.
        hw_pool_Release(&pool);
        assert_eq!(pool.ref_count(), 1);
        assert!(!pool.is_closed());
        assert!(released_log.lock().unwrap().is_empty());

        // Second release drops refcount from 1 -> 0 and triggers release_resources.
        pic.release();
        hw_pool_Release(&pool);
        assert_eq!(pool.ref_count(), 0);
        assert!(pool.is_closed());
        assert!(!pool.add_ref());
        assert!(hw_pool_Wait(&pool).is_none());
        assert_eq!(*released_log.lock().unwrap(), vec![11, 22]);
    }
}
