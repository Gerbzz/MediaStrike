//! Pure-Rust port of `videolan/vlc` `modules/codec/avcodec/va_surface.h`
//! (and the accompanying surface-pool lifecycle contract in `va_surface.c`).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` — `modules/codec/avcodec/va_surface.h`
//! - Copyright (C) 2009 Geoffroy Couprie
//! - Copyright (C) 2009 Laurent Aimar
//! - Copyright (C) 2015 Steve Lhomme
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Maximum number of hardware acceleration surfaces managed by a [`VaPool`].
///
/// Mirrors `#define MAX_SURFACE_COUNT (64)` in `modules/codec/avcodec/va_surface.h`.
pub const MAX_SURFACE_COUNT: usize = 64;

/// Self-contained video format descriptor matching the fields of VLC's
/// `video_format_t` inspected by `va_pool_SetupDecoder`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaVideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub frame_rate: VlcRational,
    pub sar: VlcRational,
}

impl Default for VaVideoFormat {
    fn default() -> Self {
        Self {
            i_chroma: VlcFourcc::default(),
            i_width: 0,
            i_height: 0,
            i_x_offset: 0,
            i_y_offset: 0,
            i_visible_width: 0,
            i_visible_height: 0,
            frame_rate: VlcRational::default(),
            sar: VlcRational::new(1, 1),
        }
    }
}

impl VaVideoFormat {
    /// Creates a video format with the specified chroma and pixel dimensions.
    pub fn new(i_chroma: VlcFourcc, i_width: u32, i_height: u32) -> Self {
        Self {
            i_chroma,
            i_width,
            i_height,
            i_visible_width: i_width,
            i_visible_height: i_height,
            ..Self::default()
        }
    }
}

/// Self-contained representation of libavcodec's `AVCodecContext` fields used
/// during hardware-accelerated surface pool setup.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AvCodecContext {
    pub codec_id: i32,
    pub coded_width: u32,
    pub coded_height: u32,
    pub hwaccel_context_id: Option<u64>,
}

impl AvCodecContext {
    /// Creates a new codec context descriptor.
    pub fn new(codec_id: i32, coded_width: u32, coded_height: u32) -> Self {
        Self {
            codec_id,
            coded_width,
            coded_height,
            hwaccel_context_id: None,
        }
    }
}

/// Self-contained representation of VLC's `vlc_va_t` hardware acceleration object.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcVa {
    pub name: String,
    pub sys_tag: Option<u64>,
}

impl VlcVa {
    /// Creates a named `VlcVa` instance.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            sys_tag: None,
        }
    }
}

/// Callback type for `va_pool_cfg::pf_create_device`.
pub type CreateDeviceFn = Arc<dyn Fn(&mut VlcVa) -> VlcResult<()> + Send + Sync>;

/// Callback type for `va_pool_cfg::pf_destroy_device`.
pub type DestroyDeviceFn = Arc<dyn Fn() + Send + Sync>;

/// Callback type for `va_pool_cfg::pf_create_decoder_surfaces`.
pub type CreateDecoderSurfacesFn =
    Arc<dyn Fn(&mut VlcVa, i32, &VaVideoFormat, usize) -> VlcResult<()> + Send + Sync>;

/// Callback type for `va_pool_cfg::pf_setup_avcodec_ctx`.
pub type SetupAvcodecCtxFn = Arc<dyn Fn(&mut AvCodecContext) + Send + Sync>;

/// Configuration callbacks for a [`VaPool`].
///
/// Mirrors `struct va_pool_cfg` in `modules/codec/avcodec/va_surface.h`.
/// Shared opaque context from C's `void *opaque` is captured directly by the
/// callbacks (for example via `Arc`).
#[derive(Clone)]
pub struct VaPoolCfg {
    /// Initialize the underlying hardware device for the VA module.
    pub pf_create_device: CreateDeviceFn,
    /// Destroy resources allocated with the surfaces and the associated decoder.
    pub pf_destroy_device: DestroyDeviceFn,
    /// Create the hardware surfaces and decoder for the given codec and format.
    pub pf_create_decoder_surfaces: CreateDecoderSurfacesFn,
    /// Set the avcodec hardware context after the decoder is created.
    pub pf_setup_avcodec_ctx: SetupAvcodecCtxFn,
}

impl VaPoolCfg {
    /// Constructs a [`VaPoolCfg`] from the four lifecycle callbacks.
    pub fn new(
        pf_create_device: CreateDeviceFn,
        pf_destroy_device: DestroyDeviceFn,
        pf_create_decoder_surfaces: CreateDecoderSurfacesFn,
        pf_setup_avcodec_ctx: SetupAvcodecCtxFn,
    ) -> Self {
        Self {
            pf_create_device,
            pf_destroy_device,
            pf_create_decoder_surfaces,
            pf_setup_avcodec_ctx,
        }
    }
}

impl fmt::Debug for VaPoolCfg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VaPoolCfg").finish_non_exhaustive()
    }
}

struct SurfaceSlot {
    index: usize,
    /// Reference count for this surface slot:
    /// - `0`: unallocated or released by `va_pool_Close`
    /// - `1`: allocated and idle in pool (available to `va_pool_Get`)
    /// - `>= 2`: in-flight (1 for surface existence + N caller references)
    refcount: AtomicUsize,
}

struct PoolState {
    surface_count: usize,
    surface_width: u32,
    surface_height: u32,
    available_permits: usize,
    closed: bool,
}

struct VaPoolInner {
    slots: Vec<SurfaceSlot>,
    state: Mutex<PoolState>,
    available_cv: Condvar,
    cfg: VaPoolCfg,
    /// 1 ref for the pool creator + 1 ref per active surface existence.
    poolrefs: AtomicUsize,
    closed_once: AtomicBool,
    destroyed: AtomicBool,
}

impl fmt::Debug for VaPoolInner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        f.debug_struct("VaPoolInner")
            .field("surface_count", &state.surface_count)
            .field("surface_width", &state.surface_width)
            .field("surface_height", &state.surface_height)
            .field("available_permits", &state.available_permits)
            .field("closed", &state.closed)
            .field("poolrefs", &self.poolrefs.load(Ordering::Relaxed))
            .finish()
    }
}

/// Hardware video acceleration surface pool.
///
/// Mirrors `va_pool_t` in `modules/codec/avcodec/va_surface.h`.
#[derive(Clone, Debug)]
pub struct VaPool {
    inner: Arc<VaPoolInner>,
}

/// Reference to a single surface slot within a [`VaPool`].
///
/// Mirrors `vlc_va_surface_t` in `modules/codec/avcodec/va_surface.h`.
/// Call [`va_surface_add_ref`] / [`va_surface_release`] (or the corresponding
/// methods) to manage the surface's reference count explicitly.
#[derive(Clone, Debug)]
pub struct VlcVaSurface {
    index: usize,
    pool: Arc<VaPoolInner>,
}

impl PartialEq for VlcVaSurface {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index && Arc::ptr_eq(&self.pool, &other.pool)
    }
}

impl Eq for VlcVaSurface {}

fn release_pool_ref(inner: &VaPoolInner) {
    let mut cur = inner.poolrefs.load(Ordering::Acquire);
    loop {
        if cur == 0 {
            return;
        }
        match inner.poolrefs.compare_exchange_weak(
            cur,
            cur - 1,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(1) => {
                if !inner.destroyed.swap(true, Ordering::AcqRel) {
                    (inner.cfg.pf_destroy_device)();
                }
                return;
            }
            Ok(_) => return,
            Err(next) => cur = next,
        }
    }
}

fn decrement_slot_ref(slot: &SurfaceSlot) -> Option<usize> {
    let mut cur = slot.refcount.load(Ordering::Acquire);
    loop {
        if cur == 0 {
            return None;
        }
        match slot.refcount.compare_exchange_weak(
            cur,
            cur - 1,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(prev) => return Some(prev),
            Err(next) => cur = next,
        }
    }
}

impl VaPool {
    /// Creates a VA pool for the given VA module.
    ///
    /// Calls `cfg.pf_create_device`; if it fails, no pool is created and its
    /// error is returned.
    pub fn create(va: &mut VlcVa, cfg: VaPoolCfg) -> VlcResult<Self> {
        (cfg.pf_create_device)(va)?;

        let mut slots = Vec::with_capacity(MAX_SURFACE_COUNT);
        for index in 0..MAX_SURFACE_COUNT {
            slots.push(SurfaceSlot {
                index,
                refcount: AtomicUsize::new(0),
            });
        }

        let inner = Arc::new(VaPoolInner {
            slots,
            state: Mutex::new(PoolState {
                surface_count: 0,
                surface_width: 0,
                surface_height: 0,
                available_permits: 0,
                closed: false,
            }),
            available_cv: Condvar::new(),
            cfg,
            poolrefs: AtomicUsize::new(1),
            closed_once: AtomicBool::new(false),
            destroyed: AtomicBool::new(false),
        });

        Ok(Self { inner })
    }

    /// Closes the VA pool.
    ///
    /// If there are no in-flight surfaces left, `pf_destroy_device` is called
    /// immediately. If there are in-flight surfaces, the last surface that calls
    /// [`va_surface_release`] triggers `pf_destroy_device`.
    /// Calling `close` multiple times is idempotent.
    pub fn close(&self) {
        if self.inner.closed_once.swap(true, Ordering::AcqRel) {
            return;
        }

        let count = {
            let mut state = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
            let count = state.surface_count;
            state.closed = true;
            state.surface_count = 0;
            state.available_permits = 0;
            self.inner.available_cv.notify_all();
            count
        };

        for i in 0..count {
            if let Some(1) = decrement_slot_ref(&self.inner.slots[i]) {
                release_pool_ref(&self.inner);
            }
        }

        release_pool_ref(&self.inner);
    }

    /// Sets up the VA pool to allocate `count` surfaces for `fmt`.
    ///
    /// Reuses existing surfaces when `surface_count >= count` and dimensions
    /// match, then invokes `pf_setup_avcodec_ctx`. Otherwise calls
    /// `pf_create_decoder_surfaces` and initializes the surface slots.
    pub fn setup_decoder(
        &self,
        va: &mut VlcVa,
        avctx: &mut AvCodecContext,
        fmt: &VaVideoFormat,
        count: usize,
    ) -> VlcResult<()> {
        let old_count = {
            let state = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
            if state.closed {
                return Err(VlcError::InvalidArg("va_pool is closed".into()));
            }
            if state.surface_count > 0
                && state.surface_count >= count
                && state.surface_width == fmt.i_width
                && state.surface_height == fmt.i_height
            {
                drop(state);
                (self.inner.cfg.pf_setup_avcodec_ctx)(avctx);
                return Ok(());
            }
            if count > MAX_SURFACE_COUNT {
                return Err(VlcError::InvalidArg(format!(
                    "too many surfaces requested {count} (max {MAX_SURFACE_COUNT})"
                )));
            }
            for i in 0..state.surface_count {
                if self.inner.slots[i].refcount.load(Ordering::Acquire) > 1 {
                    return Err(VlcError::Generic(
                        "cannot reconfigure va_pool while surfaces are in flight".into(),
                    ));
                }
            }
            state.surface_count
        };

        (self.inner.cfg.pf_create_decoder_surfaces)(va, avctx.codec_id, fmt, count)?;

        {
            let mut state = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
            if state.closed {
                return Err(VlcError::InvalidArg("va_pool closed during setup".into()));
            }

            // Release any previously allocated idle surface slots before re-populating.
            for i in 0..old_count {
                if let Some(1) = decrement_slot_ref(&self.inner.slots[i]) {
                    release_pool_ref(&self.inner);
                }
            }

            state.surface_width = fmt.i_width;
            state.surface_height = fmt.i_height;
            state.surface_count = count;
            state.available_permits = count;

            for i in 0..count {
                self.inner.slots[i].refcount.store(1, Ordering::Release);
                self.inner.poolrefs.fetch_add(1, Ordering::AcqRel);
            }

            self.inner.available_cv.notify_all();
        }

        (self.inner.cfg.pf_setup_avcodec_ctx)(avctx);
        Ok(())
    }

    /// Acquires an available surface, blocking until one is free or the pool is closed.
    ///
    /// Returns `None` if the pool has 0 configured surfaces or is closed.
    pub fn get(&self) -> Option<VlcVaSurface> {
        let mut state = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
        while state.available_permits == 0 {
            if state.closed || state.surface_count == 0 {
                return None;
            }
            state = self
                .inner
                .available_cv
                .wait(state)
                .unwrap_or_else(|e| e.into_inner());
        }
        self.acquire_from_locked_state(&mut state)
    }

    /// Attempts to acquire an available surface without blocking.
    pub fn try_get(&self) -> Option<VlcVaSurface> {
        let mut state = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
        if state.closed || state.surface_count == 0 || state.available_permits == 0 {
            return None;
        }
        self.acquire_from_locked_state(&mut state)
    }

    /// Acquires an available surface, waiting up to `timeout`.
    ///
    /// Returns `None` on timeout, if `surface_count == 0`, or if the pool is closed.
    pub fn get_timeout(&self, timeout: Duration) -> Option<VlcVaSurface> {
        let mut state = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
        if state.closed || state.surface_count == 0 {
            return None;
        }

        let deadline = Instant::now() + timeout;
        while state.available_permits == 0 {
            if state.closed || state.surface_count == 0 {
                return None;
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return None;
            }
            let (next_state, wait_res) = self
                .inner
                .available_cv
                .wait_timeout(state, remaining)
                .unwrap_or_else(|e| e.into_inner());
            state = next_state;
            if wait_res.timed_out() && state.available_permits == 0 {
                return None;
            }
        }

        self.acquire_from_locked_state(&mut state)
    }

    fn acquire_from_locked_state(&self, state: &mut PoolState) -> Option<VlcVaSurface> {
        if state.closed || state.surface_count == 0 || state.available_permits == 0 {
            return None;
        }
        for i in 0..state.surface_count {
            if self.inner.slots[i]
                .refcount
                .compare_exchange(1, 2, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
            {
                state.available_permits -= 1;
                return Some(VlcVaSurface {
                    index: self.inner.slots[i].index,
                    pool: Arc::clone(&self.inner),
                });
            }
        }
        None
    }

    /// Returns the number of configured surfaces in the pool.
    pub fn surface_count(&self) -> usize {
        self.inner
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .surface_count
    }

    /// Returns `(width, height)` configured for the pool surfaces.
    pub fn surface_dimensions(&self) -> (u32, u32) {
        let state = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
        (state.surface_width, state.surface_height)
    }

    /// Returns `true` if [`VaPool::close`] has been called.
    pub fn is_closed(&self) -> bool {
        self.inner.closed_once.load(Ordering::Acquire)
    }

    /// Returns the current pool reference count (creator + active surfaces).
    pub fn pool_refs(&self) -> usize {
        self.inner.poolrefs.load(Ordering::Acquire)
    }
}

impl VlcVaSurface {
    /// Returns the index of this surface within its [`VaPool`].
    pub fn index(&self) -> usize {
        self.index
    }

    /// Increments the reference count of this surface.
    pub fn add_ref(&self) {
        self.pool.slots[self.index]
            .refcount
            .fetch_add(1, Ordering::AcqRel);
    }

    /// Decrements the reference count of this surface.
    ///
    /// Returns the surface to the pool when its refcount drops from `2` to `1`,
    /// or releases the pool reference when its refcount drops from `1` to `0`
    /// after [`va_pool_close`].
    pub fn release(&self) {
        let slot = &self.pool.slots[self.index];
        match decrement_slot_ref(slot) {
            Some(2) => {
                let mut state = self.pool.state.lock().unwrap_or_else(|e| e.into_inner());
                if !state.closed {
                    state.available_permits += 1;
                    self.pool.available_cv.notify_one();
                }
            }
            Some(1) => {
                release_pool_ref(&self.pool);
            }
            _ => {}
        }
    }

    /// Returns the current atomic reference count of this surface slot.
    pub fn ref_count(&self) -> usize {
        self.pool.slots[self.index]
            .refcount
            .load(Ordering::Acquire)
    }
}

/// Creates a VA pool for the given VA module (`va_pool_Create`).
pub fn va_pool_create(va: &mut VlcVa, cfg: VaPoolCfg) -> VlcResult<VaPool> {
    VaPool::create(va, cfg)
}

/// Closes a VA pool (`va_pool_Close`).
pub fn va_pool_close(pool: &VaPool) {
    pool.close();
}

/// Sets up a VA pool to allocate surfaces for the given format (`va_pool_SetupDecoder`).
pub fn va_pool_setup_decoder(
    va: &mut VlcVa,
    pool: &VaPool,
    avctx: &mut AvCodecContext,
    fmt: &VaVideoFormat,
    count: usize,
) -> VlcResult<()> {
    pool.setup_decoder(va, avctx, fmt, count)
}

/// Gets a reference to an available surface (`va_pool_Get`).
pub fn va_pool_get(pool: &VaPool) -> Option<VlcVaSurface> {
    pool.get()
}

/// Gets a reference to an available surface with a bounded timeout.
pub fn va_pool_get_timeout(pool: &VaPool, timeout: Duration) -> Option<VlcVaSurface> {
    pool.get_timeout(timeout)
}

/// Attempts to get an available surface without waiting.
pub fn va_pool_try_get(pool: &VaPool) -> Option<VlcVaSurface> {
    pool.try_get()
}

/// Returns the index of the surface in its pool (`va_surface_GetIndex`).
pub fn va_surface_get_index(surface: &VlcVaSurface) -> usize {
    surface.index()
}

/// Increments the reference count of the surface (`va_surface_AddRef`).
pub fn va_surface_add_ref(surface: &VlcVaSurface) {
    surface.add_ref();
}

/// Removes a reference to the surface (`va_surface_Release`).
pub fn va_surface_release(surface: &VlcVaSurface) {
    surface.release();
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestCallbacksState {
        created_devices: usize,
        destroyed_devices: usize,
        created_surfaces: Vec<(i32, u32, u32, usize)>,
        setup_calls: usize,
        fail_create_device: bool,
    }

    fn make_cfg(state: Arc<Mutex<TestCallbacksState>>) -> VaPoolCfg {
        let s1 = Arc::clone(&state);
        let s2 = Arc::clone(&state);
        let s3 = Arc::clone(&state);
        let s4 = Arc::clone(&state);
        VaPoolCfg::new(
            Arc::new(move |_va| {
                let mut st = s1.lock().unwrap();
                if st.fail_create_device {
                    return Err(VlcError::Generic("device creation failed".into()));
                }
                st.created_devices += 1;
                Ok(())
            }),
            Arc::new(move || {
                s2.lock().unwrap().destroyed_devices += 1;
            }),
            Arc::new(move |_va, codec_id, fmt, count| {
                s3.lock()
                    .unwrap()
                    .created_surfaces
                    .push((codec_id, fmt.i_width, fmt.i_height, count));
                Ok(())
            }),
            Arc::new(move |avctx| {
                s4.lock().unwrap().setup_calls += 1;
                avctx.hwaccel_context_id = Some(42);
            }),
        )
    }

    #[test]
    fn create_failure_propagates_without_pool() {
        let state = Arc::new(Mutex::new(TestCallbacksState {
            created_devices: 0,
            destroyed_devices: 0,
            created_surfaces: Vec::new(),
            setup_calls: 0,
            fail_create_device: true,
        }));
        let mut va = VlcVa::new("test-va");
        let res = va_pool_create(&mut va, make_cfg(Arc::clone(&state)));
        assert!(res.is_err());
        let st = state.lock().unwrap();
        assert_eq!(st.created_devices, 0);
        assert_eq!(st.destroyed_devices, 0);
    }

    #[test]
    fn setup_decoder_reuses_pool_and_rejects_excess_surfaces() {
        let state = Arc::new(Mutex::new(TestCallbacksState {
            created_devices: 0,
            destroyed_devices: 0,
            created_surfaces: Vec::new(),
            setup_calls: 0,
            fail_create_device: false,
        }));
        let mut va = VlcVa::new("dxva2");
        let pool = va_pool_create(&mut va, make_cfg(Arc::clone(&state))).unwrap();
        let mut avctx = AvCodecContext::new(27, 1920, 1080);
        let fmt = VaVideoFormat::new(VlcFourcc::from_bytes(*b"NV12"), 1920, 1080);

        // Exceeding MAX_SURFACE_COUNT (64) must fail.
        assert!(va_pool_setup_decoder(&mut va, &pool, &mut avctx, &fmt, MAX_SURFACE_COUNT + 1).is_err());
        assert_eq!(pool.surface_count(), 0);

        // Valid setup allocates 4 surfaces and sets up avctx.
        va_pool_setup_decoder(&mut va, &pool, &mut avctx, &fmt, 4).unwrap();
        assert_eq!(pool.surface_count(), 4);
        assert_eq!(pool.surface_dimensions(), (1920, 1080));
        assert_eq!(avctx.hwaccel_context_id, Some(42));
        assert_eq!(pool.pool_refs(), 5); // 1 creator + 4 surfaces

        // Smaller count with same dimensions reuses pool without reallocating surfaces.
        va_pool_setup_decoder(&mut va, &pool, &mut avctx, &fmt, 2).unwrap();
        assert_eq!(pool.surface_count(), 4);
        {
            let st = state.lock().unwrap();
            assert_eq!(st.created_surfaces.len(), 1);
            assert_eq!(st.setup_calls, 2);
        }

        va_pool_close(&pool);
        assert_eq!(state.lock().unwrap().destroyed_devices, 1);
    }

    #[test]
    fn get_addref_release_and_timeout_exhaustion() {
        let state = Arc::new(Mutex::new(TestCallbacksState {
            created_devices: 0,
            destroyed_devices: 0,
            created_surfaces: Vec::new(),
            setup_calls: 0,
            fail_create_device: false,
        }));
        let mut va = VlcVa::new("vaapi");
        let pool = va_pool_create(&mut va, make_cfg(Arc::clone(&state))).unwrap();
        let mut avctx = AvCodecContext::new(27, 1280, 720);
        let fmt = VaVideoFormat::new(VlcFourcc::from_bytes(*b"I420"), 1280, 720);

        // Empty pool returns None immediately.
        assert!(va_pool_get(&pool).is_none());

        va_pool_setup_decoder(&mut va, &pool, &mut avctx, &fmt, 2).unwrap();
        let s0 = va_pool_get(&pool).expect("surface 0");
        let s1 = va_pool_get(&pool).expect("surface 1");
        assert_eq!(va_surface_get_index(&s0), 0);
        assert_eq!(va_surface_get_index(&s1), 1);
        assert_eq!(s0.ref_count(), 2);

        // Pool exhausted: try_get and short timeout return None.
        assert!(va_pool_try_get(&pool).is_none());
        assert!(va_pool_get_timeout(&pool, Duration::from_millis(1)).is_none());

        // AddRef keeps surface busy across first release.
        va_surface_add_ref(&s0);
        assert_eq!(s0.ref_count(), 3);
        va_surface_release(&s0);
        assert_eq!(s0.ref_count(), 2);
        assert!(va_pool_try_get(&pool).is_none());

        // Second release returns slot 0 to the pool.
        va_surface_release(&s0);
        assert_eq!(s0.ref_count(), 1);
        let s0_reused = va_pool_try_get(&pool).expect("reused surface 0");
        assert_eq!(va_surface_get_index(&s0_reused), 0);

        va_surface_release(&s0_reused);
        va_surface_release(&s1);
        va_pool_close(&pool);
        assert_eq!(state.lock().unwrap().destroyed_devices, 1);
    }

    #[test]
    fn close_defers_destroy_until_last_inflight_surface_releases() {
        let state = Arc::new(Mutex::new(TestCallbacksState {
            created_devices: 0,
            destroyed_devices: 0,
            created_surfaces: Vec::new(),
            setup_calls: 0,
            fail_create_device: false,
        }));
        let mut va = VlcVa::new("d3d11va");
        let pool = va_pool_create(&mut va, make_cfg(Arc::clone(&state))).unwrap();
        let mut avctx = AvCodecContext::new(173, 3840, 2160);
        let fmt = VaVideoFormat::new(VlcFourcc::from_bytes(*b"P010"), 3840, 2160);
        va_pool_setup_decoder(&mut va, &pool, &mut avctx, &fmt, 2).unwrap();

        let inflight = va_pool_get(&pool).expect("inflight surface");
        va_pool_close(&pool);
        assert!(pool.is_closed());
        // Surface 1 was idle and released, creator ref was released, 1 inflight surface remains.
        assert_eq!(pool.pool_refs(), 1);
        assert_eq!(state.lock().unwrap().destroyed_devices, 0);

        // Idempotent close does not prematurely destroy.
        va_pool_close(&pool);
        assert_eq!(state.lock().unwrap().destroyed_devices, 0);

        // Releasing the last in-flight surface triggers pf_destroy_device.
        va_surface_release(&inflight);
        assert_eq!(pool.pool_refs(), 0);
        assert_eq!(state.lock().unwrap().destroyed_devices, 1);
    }
}
