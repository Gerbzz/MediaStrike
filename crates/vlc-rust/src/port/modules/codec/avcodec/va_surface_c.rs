//! Pure-Rust port of `videolan/vlc` `modules/codec/avcodec/va_surface.c`
//! (and its companion interface `modules/codec/avcodec/va_surface.h`).
//!
//! Copyright (C) 2009 Geoffroy Couprie
//! Copyright (C) 2009 Laurent Aimar
//! Copyright (C) 2015 Steve Lhomme
//!
//! Upstream license: GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`).
//!
//! Generic libavcodec Video Acceleration surface pool management:
//! manages a fixed-capacity pool (up to [`MAX_SURFACE_COUNT`]) of reference-counted
//! hardware surfaces with semaphore-backed availability tracking and deferred
//! device teardown when surfaces remain in-flight past pool close.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Maximum number of hardware surfaces per VA pool (`MAX_SURFACE_COUNT` in `va_surface.h`).
pub const MAX_SURFACE_COUNT: usize = 64;

/// Log severity emitted by VA pool helpers (mirrors `msg_Dbg` / `msg_Err`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VaLogLevel {
    Debug,
    Error,
}

/// Recorded log message from a [`VlcVa`] instance.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VaLogEntry {
    pub level: VaLogLevel,
    pub message: String,
}

/// Minimal `vlc_va_t` context passed into VA pool creation and decoder setup.
#[derive(Debug, Default)]
pub struct VlcVa {
    logs: Vec<VaLogEntry>,
}

impl VlcVa {
    /// Creates a new VA context.
    pub fn new() -> Self {
        Self::default()
    }

    /// Records a debug message (`msg_Dbg`).
    pub fn msg_dbg(&mut self, msg: impl Into<String>) {
        self.logs.push(VaLogEntry {
            level: VaLogLevel::Debug,
            message: msg.into(),
        });
    }

    /// Records an error message (`msg_Err`).
    pub fn msg_err(&mut self, msg: impl Into<String>) {
        self.logs.push(VaLogEntry {
            level: VaLogLevel::Error,
            message: msg.into(),
        });
    }

    /// Returns all recorded log entries.
    pub fn logs(&self) -> &[VaLogEntry] {
        &self.logs
    }

    /// Clears recorded log entries.
    pub fn clear_logs(&mut self) {
        self.logs.clear();
    }
}

/// Minimal `AVCodecContext` projection required by `va_pool_SetupDecoder`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AvCodecContext {
    pub codec_id: i32,
    pub coded_width: i32,
    pub coded_height: i32,
}

impl AvCodecContext {
    /// Creates a new codec context descriptor.
    pub const fn new(codec_id: i32, coded_width: i32, coded_height: i32) -> Self {
        Self {
            codec_id,
            coded_width,
            coded_height,
        }
    }
}

/// Minimal `video_format_t` projection required by `va_pool_SetupDecoder`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub i_width: u32,
    pub i_height: u32,
    pub i_chroma: VlcFourcc,
    pub frame_rate: VlcRational,
}

impl VideoFormat {
    /// Creates a video format with the given pixel dimensions.
    pub const fn new(width: u32, height: u32) -> Self {
        Self {
            i_width: width,
            i_height: height,
            i_chroma: VlcFourcc(0),
            frame_rate: VlcRational { num: 0, den: 1 },
        }
    }
}

/// Callback interface mirroring `struct va_pool_cfg` from `va_surface.h`.
pub trait VaPoolCallbacks: Send + Sync {
    /// Allocates or opens the underlying hardware acceleration device (`pf_create_device`).
    fn create_device(&self, va: &mut VlcVa) -> VlcResult<()>;

    /// Destroys resources allocated with the surfaces and decoder (`pf_destroy_device`).
    fn destroy_device(&self);

    /// Creates `surface_count` hardware decoder surfaces (`pf_create_decoder_surfaces`).
    fn create_decoder_surfaces(
        &self,
        va: &mut VlcVa,
        codec_id: i32,
        fmt: &VideoFormat,
        surface_count: usize,
    ) -> VlcResult<()>;

    /// Configures `avctx` after the decoder surfaces are created (`pf_setup_avcodec_ctx`).
    fn setup_avcodec_ctx(&self, avctx: &mut AvCodecContext);
}

type CreateDeviceFn = Box<dyn Fn(&mut VlcVa) -> VlcResult<()> + Send + Sync>;
type DestroyDeviceFn = Box<dyn Fn() + Send + Sync>;
type CreateDecoderSurfacesFn =
    Box<dyn Fn(&mut VlcVa, i32, &VideoFormat, usize) -> VlcResult<()> + Send + Sync>;
type SetupAvcodecCtxFn = Box<dyn Fn(&mut AvCodecContext) + Send + Sync>;

/// Closure-based configuration struct mirroring `struct va_pool_cfg`.
pub struct VaPoolCfg {
    pub pf_create_device: CreateDeviceFn,
    pub pf_destroy_device: DestroyDeviceFn,
    pub pf_create_decoder_surfaces: CreateDecoderSurfacesFn,
    pub pf_setup_avcodec_ctx: SetupAvcodecCtxFn,
}

impl VaPoolCfg {
    /// Constructs a new `VaPoolCfg` from the four lifecycle callbacks.
    pub fn new(
        pf_create_device: impl Fn(&mut VlcVa) -> VlcResult<()> + Send + Sync + 'static,
        pf_destroy_device: impl Fn() + Send + Sync + 'static,
        pf_create_decoder_surfaces: impl Fn(&mut VlcVa, i32, &VideoFormat, usize) -> VlcResult<()>
            + Send
            + Sync
            + 'static,
        pf_setup_avcodec_ctx: impl Fn(&mut AvCodecContext) + Send + Sync + 'static,
    ) -> Self {
        Self {
            pf_create_device: Box::new(pf_create_device),
            pf_destroy_device: Box::new(pf_destroy_device),
            pf_create_decoder_surfaces: Box::new(pf_create_decoder_surfaces),
            pf_setup_avcodec_ctx: Box::new(pf_setup_avcodec_ctx),
        }
    }
}

impl VaPoolCallbacks for VaPoolCfg {
    fn create_device(&self, va: &mut VlcVa) -> VlcResult<()> {
        (self.pf_create_device)(va)
    }

    fn destroy_device(&self) {
        (self.pf_destroy_device)()
    }

    fn create_decoder_surfaces(
        &self,
        va: &mut VlcVa,
        codec_id: i32,
        fmt: &VideoFormat,
        surface_count: usize,
    ) -> VlcResult<()> {
        (self.pf_create_decoder_surfaces)(va, codec_id, fmt, surface_count)
    }

    fn setup_avcodec_ctx(&self, avctx: &mut AvCodecContext) {
        (self.pf_setup_avcodec_ctx)(avctx)
    }
}

/// Counting semaphore mirroring `vlc_sem_t`.
#[derive(Debug)]
struct VlcSem {
    count: Mutex<usize>,
    cv: Condvar,
}

impl VlcSem {
    fn new(initial: usize) -> Self {
        Self {
            count: Mutex::new(initial),
            cv: Condvar::new(),
        }
    }

    fn init(&self, value: usize) {
        let mut guard = match self.count.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        *guard = value;
        if value > 0 {
            self.cv.notify_all();
        }
    }

    fn wait(&self) {
        let mut guard = match self.count.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        while *guard == 0 {
            guard = match self.cv.wait(guard) {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
        }
        *guard -= 1;
    }

    fn try_wait(&self) -> bool {
        let mut guard = match self.count.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        if *guard == 0 {
            return false;
        }
        *guard -= 1;
        true
    }

    fn wait_timeout(&self, timeout: Duration) -> bool {
        let mut guard = match self.count.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        let deadline = Instant::now() + timeout;
        while *guard == 0 {
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            let remaining = deadline.saturating_duration_since(now);
            let (next_guard, result) = match self.cv.wait_timeout(guard, remaining) {
                Ok(res) => res,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard = next_guard;
            if *guard == 0 && result.timed_out() {
                return false;
            }
        }
        *guard -= 1;
        true
    }

    fn post(&self) {
        let mut guard = match self.count.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        *guard += 1;
        self.cv.notify_one();
    }
}

/// Internal per-surface slot (`struct vlc_va_surface_t`).
#[derive(Debug)]
struct SurfaceSlot {
    index: usize,
    /// `0` = uninitialized/released, `1` = exists & unused, `>= 2` = in-flight.
    refcount: AtomicUsize,
}

struct VaPoolInner {
    surface_count: AtomicUsize,
    surface_width: AtomicU32,
    surface_height: AtomicU32,
    surfaces: Vec<SurfaceSlot>,
    callbacks: Box<dyn VaPoolCallbacks>,
    /// `1` ref for the pool creator + `1` ref per surface alive.
    poolrefs: AtomicUsize,
    device_destroyed: AtomicBool,
    available_surfaces: VlcSem,
}

impl std::fmt::Debug for VaPoolInner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VaPoolInner")
            .field("surface_count", &self.surface_count.load(Ordering::Relaxed))
            .field("surface_width", &self.surface_width.load(Ordering::Relaxed))
            .field("surface_height", &self.surface_height.load(Ordering::Relaxed))
            .field("poolrefs", &self.poolrefs.load(Ordering::Relaxed))
            .finish()
    }
}

impl VaPoolInner {
    fn add_pool_ref(&self) {
        self.poolrefs.fetch_add(1, Ordering::Relaxed);
    }

    fn release_pool_ref(&self) {
        if self.poolrefs.fetch_sub(1, Ordering::AcqRel) != 1 {
            return;
        }
        if !self.device_destroyed.swap(true, Ordering::AcqRel) {
            self.callbacks.destroy_device();
        }
    }

    fn release_surface_slot(&self, index: usize) {
        let had_refcount = self.surfaces[index].refcount.fetch_sub(1, Ordering::AcqRel);
        if had_refcount == 2 {
            // The surface is not used anymore; return it to the pool semaphore.
            self.available_surfaces.post();
        } else if had_refcount == 1 {
            // The surface existence reference itself has been released.
            self.release_pool_ref();
        }
    }

    fn get_surface_index(&self, count: usize) -> Option<usize> {
        for i in 0..count {
            let slot = &self.surfaces[i];
            if slot
                .refcount
                .compare_exchange(1, 2, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
            {
                return Some(slot.index);
            }
        }
        None
    }
}

/// Hardware video acceleration surface pool (`va_pool_t`).
#[derive(Debug)]
pub struct VaPool {
    inner: Arc<VaPoolInner>,
    closed: bool,
}

/// Handle to an acquired hardware video acceleration surface (`vlc_va_surface_t`).
///
/// Cloning (or calling [`VlcVaSurface::add_ref`]) increments the surface reference
/// count; dropping (or calling [`VlcVaSurface::release`]) decrements it and returns
/// the surface to the pool when the last in-flight reference is dropped.
#[derive(Debug)]
pub struct VlcVaSurface {
    index: usize,
    pool: Arc<VaPoolInner>,
}

impl Clone for VlcVaSurface {
    fn clone(&self) -> Self {
        self.add_ref()
    }
}

impl Drop for VlcVaSurface {
    fn drop(&mut self) {
        self.pool.release_surface_slot(self.index);
    }
}

impl VlcVaSurface {
    /// Returns the zero-based surface index within its owning [`VaPool`]
    /// (`va_surface_GetIndex`).
    pub fn index(&self) -> usize {
        self.index
    }

    /// Increments the surface reference count and returns a cloned handle
    /// (`va_surface_AddRef`).
    pub fn add_ref(&self) -> Self {
        self.pool.surfaces[self.index]
            .refcount
            .fetch_add(1, Ordering::Relaxed);
        Self {
            index: self.index,
            pool: Arc::clone(&self.pool),
        }
    }

    /// Releases this surface reference (`va_surface_Release`).
    pub fn release(self) {
        drop(self);
    }

    /// Returns the current atomic reference count of this surface slot.
    pub fn ref_count(&self) -> usize {
        self.pool.surfaces[self.index]
            .refcount
            .load(Ordering::Acquire)
    }
}

impl VaPool {
    /// Creates a new VA surface pool and initializes the hardware device (`va_pool_Create`).
    pub fn create(va: &mut VlcVa, callbacks: impl VaPoolCallbacks + 'static) -> VlcResult<Self> {
        callbacks.create_device(va).map_err(|err| {
            va.msg_err("Failed to create device");
            err
        })?;
        va.msg_dbg("CreateDevice succeed");

        let surfaces = (0..MAX_SURFACE_COUNT)
            .map(|index| SurfaceSlot {
                index,
                refcount: AtomicUsize::new(0),
            })
            .collect();

        let inner = Arc::new(VaPoolInner {
            surface_count: AtomicUsize::new(0),
            surface_width: AtomicU32::new(0),
            surface_height: AtomicU32::new(0),
            surfaces,
            callbacks: Box::new(callbacks),
            poolrefs: AtomicUsize::new(1),
            device_destroyed: AtomicBool::new(false),
            available_surfaces: VlcSem::new(0),
        });

        Ok(Self {
            inner,
            closed: false,
        })
    }

    /// Allocates or reuses `count` decoder surfaces for `fmt` (`va_pool_SetupDecoder`).
    pub fn setup_decoder(
        &self,
        va: &mut VlcVa,
        avctx: &mut AvCodecContext,
        fmt: &VideoFormat,
        count: usize,
    ) -> VlcResult<()> {
        let current_count = self.inner.surface_count.load(Ordering::Acquire);
        let current_w = self.inner.surface_width.load(Ordering::Acquire);
        let current_h = self.inner.surface_height.load(Ordering::Acquire);

        if current_count >= count && current_w == fmt.i_width && current_h == fmt.i_height {
            va.msg_dbg("reusing surface pool");
            self.inner.callbacks.setup_avcodec_ctx(avctx);
            return Ok(());
        }

        va.msg_dbg(format!(
            "va_pool_SetupDecoder id {} {}x{} count: {}",
            avctx.codec_id, avctx.coded_width, avctx.coded_height, count
        ));

        if count > MAX_SURFACE_COUNT {
            va.msg_err(format!(
                "too many surfaces requested {} (max {})",
                count, MAX_SURFACE_COUNT
            ));
            return Err(VlcError::Generic(format!(
                "too many surfaces requested {count} (max {MAX_SURFACE_COUNT})"
            )));
        }

        self.inner
            .callbacks
            .create_decoder_surfaces(va, avctx.codec_id, fmt, count)?;

        // Release any previously initialized idle surface slots before re-populating.
        let prev_count = self.inner.surface_count.swap(0, Ordering::AcqRel);
        for i in 0..prev_count {
            self.inner.release_surface_slot(i);
        }

        for i in 0..count {
            self.inner.surfaces[i].refcount.store(1, Ordering::Release);
            self.inner.add_pool_ref();
        }

        self.inner.surface_width.store(fmt.i_width, Ordering::Release);
        self.inner.surface_height.store(fmt.i_height, Ordering::Release);
        self.inner.available_surfaces.init(count);
        self.inner.surface_count.store(count, Ordering::Release);

        self.inner.callbacks.setup_avcodec_ctx(avctx);
        Ok(())
    }

    /// Waits for and acquires an available surface from the pool (`va_pool_Get`).
    ///
    /// Returns `None` if the pool has zero configured surfaces.
    pub fn get(&self) -> Option<VlcVaSurface> {
        let count = self.inner.surface_count.load(Ordering::Acquire);
        if count == 0 {
            return None;
        }

        self.inner.available_surfaces.wait();
        let active_count = self.inner.surface_count.load(Ordering::Acquire);
        let index = self.inner.get_surface_index(active_count)?;
        Some(VlcVaSurface {
            index,
            pool: Arc::clone(&self.inner),
        })
    }

    /// Attempts to acquire an available surface without blocking.
    pub fn try_get(&self) -> Option<VlcVaSurface> {
        let count = self.inner.surface_count.load(Ordering::Acquire);
        if count == 0 || !self.inner.available_surfaces.try_wait() {
            return None;
        }

        let active_count = self.inner.surface_count.load(Ordering::Acquire);
        match self.inner.get_surface_index(active_count) {
            Some(index) => Some(VlcVaSurface {
                index,
                pool: Arc::clone(&self.inner),
            }),
            None => {
                self.inner.available_surfaces.post();
                None
            }
        }
    }

    /// Waits up to `timeout` to acquire an available surface from the pool.
    pub fn get_timeout(&self, timeout: Duration) -> Option<VlcVaSurface> {
        let count = self.inner.surface_count.load(Ordering::Acquire);
        if count == 0 || !self.inner.available_surfaces.wait_timeout(timeout) {
            return None;
        }

        let active_count = self.inner.surface_count.load(Ordering::Acquire);
        match self.inner.get_surface_index(active_count) {
            Some(index) => Some(VlcVaSurface {
                index,
                pool: Arc::clone(&self.inner),
            }),
            None => {
                self.inner.available_surfaces.post();
                None
            }
        }
    }

    /// Returns the currently configured surface count.
    pub fn surface_count(&self) -> usize {
        self.inner.surface_count.load(Ordering::Acquire)
    }

    /// Returns the currently configured `(width, height)` of pool surfaces.
    pub fn surface_dimensions(&self) -> (u32, u32) {
        (
            self.inner.surface_width.load(Ordering::Acquire),
            self.inner.surface_height.load(Ordering::Acquire),
        )
    }

    /// Returns the current pool reference count (1 for pool + 1 per live surface).
    pub fn pool_refs(&self) -> usize {
        self.inner.poolrefs.load(Ordering::Acquire)
    }

    fn close_internal(&self) {
        let count = self.inner.surface_count.swap(0, Ordering::AcqRel);
        for i in 0..count {
            self.inner.release_surface_slot(i);
        }
        self.inner.release_pool_ref();
    }

    /// Closes the VA pool (`va_pool_Close`).
    ///
    /// Releases the pool's existence reference on every surface and drops the
    /// creator's reference. If surfaces remain in-flight, `destroy_device` runs
    /// when the last in-flight [`VlcVaSurface`] is released.
    pub fn close(mut self) {
        self.closed = true;
        self.close_internal();
    }
}

impl Drop for VaPool {
    fn drop(&mut self) {
        if !self.closed {
            self.close_internal();
        }
    }
}

/// C-parity helper for `va_pool_Create`.
pub fn va_pool_create(va: &mut VlcVa, cbs: VaPoolCfg) -> Option<VaPool> {
    VaPool::create(va, cbs).ok()
}

/// C-parity helper for `va_pool_SetupDecoder`.
pub fn va_pool_setup_decoder(
    va: &mut VlcVa,
    va_pool: &VaPool,
    avctx: &mut AvCodecContext,
    fmt: &VideoFormat,
    count: usize,
) -> VlcResult<()> {
    va_pool.setup_decoder(va, avctx, fmt, count)
}

/// C-parity helper for `va_pool_Get`.
pub fn va_pool_get(va_pool: &VaPool) -> Option<VlcVaSurface> {
    va_pool.get()
}

/// C-parity helper for `va_surface_AddRef`.
pub fn va_surface_add_ref(surface: &VlcVaSurface) -> VlcVaSurface {
    surface.add_ref()
}

/// C-parity helper for `va_surface_Release`.
pub fn va_surface_release(surface: VlcVaSurface) {
    surface.release();
}

/// C-parity helper for `va_surface_GetIndex`.
pub fn va_surface_get_index(surface: &VlcVaSurface) -> usize {
    surface.index()
}

/// C-parity helper for `va_pool_Close`.
pub fn va_pool_close(va_pool: VaPool) {
    va_pool.close();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct TestCounters {
        create_device_calls: AtomicUsize,
        destroy_device_calls: AtomicUsize,
        create_surfaces_calls: AtomicUsize,
        setup_ctx_calls: AtomicUsize,
    }

    fn make_cfg(
        counters: Arc<TestCounters>,
        fail_create_device: bool,
        fail_create_surfaces: bool,
    ) -> VaPoolCfg {
        let c1 = Arc::clone(&counters);
        let c2 = Arc::clone(&counters);
        let c3 = Arc::clone(&counters);
        let c4 = counters;
        VaPoolCfg::new(
            move |_va| {
                c1.create_device_calls.fetch_add(1, Ordering::Relaxed);
                if fail_create_device {
                    Err(VlcError::Generic("device init failed".to_string()))
                } else {
                    Ok(())
                }
            },
            move || {
                c2.destroy_device_calls.fetch_add(1, Ordering::Relaxed);
            },
            move |_va, _codec_id, _fmt, _count| {
                c3.create_surfaces_calls.fetch_add(1, Ordering::Relaxed);
                if fail_create_surfaces {
                    Err(VlcError::Generic("surface alloc failed".to_string()))
                } else {
                    Ok(())
                }
            },
            move |avctx| {
                c4.setup_ctx_calls.fetch_add(1, Ordering::Relaxed);
                avctx.codec_id += 100;
            },
        )
    }

    #[test]
    fn test_create_device_failure_and_success() {
        let counters = Arc::new(TestCounters::default());
        let mut va = VlcVa::new();

        assert!(va_pool_create(&mut va, make_cfg(Arc::clone(&counters), true, false)).is_none());
        assert_eq!(counters.create_device_calls.load(Ordering::Relaxed), 1);
        assert_eq!(counters.destroy_device_calls.load(Ordering::Relaxed), 0);
        assert_eq!(
            va.logs().last(),
            Some(&VaLogEntry {
                level: VaLogLevel::Error,
                message: "Failed to create device".to_string(),
            })
        );

        let pool = va_pool_create(&mut va, make_cfg(Arc::clone(&counters), false, false))
            .expect("device creation should succeed");
        assert_eq!(pool.pool_refs(), 1);
        assert_eq!(pool.surface_count(), 0);
        va_pool_close(pool);
        assert_eq!(counters.destroy_device_calls.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn test_setup_decoder_limits_and_reuse() {
        let counters = Arc::new(TestCounters::default());
        let mut va = VlcVa::new();
        let pool = va_pool_create(&mut va, make_cfg(Arc::clone(&counters), false, false)).unwrap();
        let mut avctx = AvCodecContext::new(27, 1920, 1080);
        let fmt = VideoFormat::new(1920, 1080);

        let err = va_pool_setup_decoder(&mut va, &pool, &mut avctx, &fmt, MAX_SURFACE_COUNT + 1)
            .unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert_eq!(counters.create_surfaces_calls.load(Ordering::Relaxed), 0);

        va_pool_setup_decoder(&mut va, &pool, &mut avctx, &fmt, 4).unwrap();
        assert_eq!(pool.surface_count(), 4);
        assert_eq!(pool.surface_dimensions(), (1920, 1080));
        assert_eq!(pool.pool_refs(), 5);
        assert_eq!(counters.create_surfaces_calls.load(Ordering::Relaxed), 1);
        assert_eq!(counters.setup_ctx_calls.load(Ordering::Relaxed), 1);
        assert_eq!(avctx.codec_id, 127);

        // Smaller or equal count with same dimensions reuses the surface pool.
        va_pool_setup_decoder(&mut va, &pool, &mut avctx, &fmt, 3).unwrap();
        assert_eq!(counters.create_surfaces_calls.load(Ordering::Relaxed), 1);
        assert_eq!(counters.setup_ctx_calls.load(Ordering::Relaxed), 2);
        assert_eq!(
            va.logs().last().map(|e| e.message.as_str()),
            Some("reusing surface pool")
        );

        va_pool_close(pool);
        assert_eq!(counters.destroy_device_calls.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn test_get_add_ref_release_and_exhaustion() {
        let counters = Arc::new(TestCounters::default());
        let mut va = VlcVa::new();
        let pool = va_pool_create(&mut va, make_cfg(Arc::clone(&counters), false, false)).unwrap();

        // Empty pool returns None immediately.
        assert!(va_pool_get(&pool).is_none());

        let mut avctx = AvCodecContext::new(1, 640, 480);
        let fmt = VideoFormat::new(640, 480);
        va_pool_setup_decoder(&mut va, &pool, &mut avctx, &fmt, 2).unwrap();

        let s0 = va_pool_get(&pool).expect("first surface");
        let s1 = va_pool_get(&pool).expect("second surface");
        assert_eq!(va_surface_get_index(&s0), 0);
        assert_eq!(va_surface_get_index(&s1), 1);
        assert_eq!(s0.ref_count(), 2);
        assert!(pool.try_get().is_none());

        let s0_clone = va_surface_add_ref(&s0);
        assert_eq!(s0.ref_count(), 3);

        // Releasing one clone keeps s0 in-flight (refcount 2) and pool still empty.
        va_surface_release(s0_clone);
        assert_eq!(s0.ref_count(), 2);
        assert!(pool.try_get().is_none());

        // Releasing the last in-flight reference returns index 0 to the pool.
        va_surface_release(s0);
        let s0_again = pool.try_get().expect("surface 0 should be available");
        assert_eq!(va_surface_get_index(&s0_again), 0);

        va_surface_release(s0_again);
        va_surface_release(s1);
        va_pool_close(pool);
        assert_eq!(counters.destroy_device_calls.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn test_close_with_inflight_surface_defers_destroy() {
        let counters = Arc::new(TestCounters::default());
        let mut va = VlcVa::new();
        let pool = va_pool_create(&mut va, make_cfg(Arc::clone(&counters), false, false)).unwrap();
        let mut avctx = AvCodecContext::new(2, 1280, 720);
        let fmt = VideoFormat::new(1280, 720);
        va_pool_setup_decoder(&mut va, &pool, &mut avctx, &fmt, 2).unwrap();

        let inflight = va_pool_get(&pool).unwrap();
        va_pool_close(pool);

        // Device must stay alive until the last in-flight surface is released.
        assert_eq!(counters.destroy_device_calls.load(Ordering::Relaxed), 0);

        va_surface_release(inflight);
        assert_eq!(counters.destroy_device_calls.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn test_semaphore_wakeup_with_bounded_timeout() {
        let counters = Arc::new(TestCounters::default());
        let mut va = VlcVa::new();
        let pool = va_pool_create(&mut va, make_cfg(Arc::clone(&counters), false, false)).unwrap();
        let mut avctx = AvCodecContext::new(3, 320, 240);
        let fmt = VideoFormat::new(320, 240);
        va_pool_setup_decoder(&mut va, &pool, &mut avctx, &fmt, 1).unwrap();

        let s = va_pool_get(&pool).unwrap();
        assert!(pool.get_timeout(Duration::from_millis(1)).is_none());

        let handle = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1));
            va_surface_release(s);
        });

        let reacquired = pool
            .get_timeout(Duration::from_millis(200))
            .expect("should wake when surface is released");
        assert_eq!(va_surface_get_index(&reacquired), 0);
        handle.join().expect("worker thread panicked");

        va_surface_release(reacquired);
        va_pool_close(pool);
        assert_eq!(counters.destroy_device_calls.load(Ordering::Relaxed), 1);
    }
}
