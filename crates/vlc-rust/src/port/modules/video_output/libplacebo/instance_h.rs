//! Pure-Rust port of `videolan/vlc` `modules/video_output/libplacebo/instance.h`.
//!
//! Upstream provenance:
//! - File: `modules/video_output/libplacebo/instance.h`
//! - Copyright (C) 2021 Niklas Haas
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides the libplacebo instance abstraction (`VlcPlacebo`, `VlcPlaceboOperations`,
//! and lifecycle/context functions) tying together a VLC display configuration,
//! `pl_log`, `pl_gpu`, `pl_swapchain`, optional `pl_cache` (`PL_API_VER >= 320`),
//! and backend-specific operations.

use std::any::Any;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::prelude::*;

/// Minimum `PL_API_VER` at which `pl_cache` is supported on `vlc_placebo_t`.
pub const PL_API_VER_CACHE_MIN: u32 = 320;

/// Target `libplacebo` API version modeled by this port (`>= PL_API_VER_CACHE_MIN`).
pub const PL_API_VER: u32 = 342;

/// Default maximum shader / 3DLUT cache size in bytes (20 MiB).
pub const VLC_PL_MAX_CACHE_SIZE: usize = 20 << 20;

static NEXT_OBJECT_ID: AtomicU64 = AtomicU64::new(1);

/// Lightweight pure-Rust representation of `struct vlc_object_t` metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcObjectMeta {
    pub id: u64,
    pub type_name: String,
    pub parent_id: Option<u64>,
}

impl VlcObjectMeta {
    pub fn new(type_name: impl Into<String>, parent_id: Option<u64>) -> Self {
        Self {
            id: NEXT_OBJECT_ID.fetch_add(1, Ordering::Relaxed),
            type_name: type_name.into(),
            parent_id,
        }
    }
}

/// Pure-Rust representation of `vout_display_cfg_t` parameters used when
/// creating a libplacebo instance and swapchain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoutDisplayCfg {
    pub window_id: u64,
    pub display_width: u32,
    pub display_height: u32,
    pub sar: VlcRational,
    pub is_fullscreen: bool,
    pub align_horizontal: i32,
    pub align_vertical: i32,
}

impl Default for VoutDisplayCfg {
    fn default() -> Self {
        Self {
            window_id: 0,
            display_width: 1280,
            display_height: 720,
            sar: VlcRational::new(1, 1),
            is_fullscreen: false,
            align_horizontal: 0,
            align_vertical: 0,
        }
    }
}

/// Severity levels mirroring libplacebo `enum pl_log_level`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub enum PlLogLevel {
    Off = 0,
    Fatal = 1,
    Error = 2,
    Warn = 3,
    #[default]
    Info = 4,
    Debug = 5,
    Trace = 6,
}

/// Pure-Rust representation of `pl_log`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlLog {
    pub level: PlLogLevel,
    pub tag: String,
    pub messages: Vec<(PlLogLevel, String)>,
}

impl Default for PlLog {
    fn default() -> Self {
        Self::new("libplacebo", PlLogLevel::Info)
    }
}

impl PlLog {
    pub fn new(tag: impl Into<String>, level: PlLogLevel) -> Self {
        Self {
            level,
            tag: tag.into(),
            messages: Vec::new(),
        }
    }

    pub fn record(&mut self, level: PlLogLevel, message: impl Into<String>) {
        if level != PlLogLevel::Off && level <= self.level {
            self.messages.push((level, message.into()));
        }
    }
}

/// Hardware limits mirrored from `pl_gpu_limits`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct PlGpuLimits {
    pub max_tex_1d_dim: u32,
    pub max_tex_2d_dim: u32,
    pub max_tex_3d_dim: u32,
    pub threadsafe_timers: bool,
    pub host_cached: bool,
}

impl Default for PlGpuLimits {
    fn default() -> Self {
        Self {
            max_tex_1d_dim: 16384,
            max_tex_2d_dim: 16384,
            max_tex_3d_dim: 2048,
            threadsafe_timers: true,
            host_cached: true,
        }
    }
}

/// Pure-Rust representation of `pl_gpu`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlGpu {
    pub backend_name: String,
    pub limits: PlGpuLimits,
    pub has_compute: bool,
    pub has_cache: bool,
}

impl Default for PlGpu {
    fn default() -> Self {
        Self {
            backend_name: "default".to_string(),
            limits: PlGpuLimits::default(),
            has_compute: true,
            has_cache: false,
        }
    }
}

/// Pure-Rust representation of `pl_swapchain`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlSwapchain {
    pub width: u32,
    pub height: u32,
    pub max_frames_in_flight: u32,
    pub hdr_metadata_supported: bool,
}

impl Default for PlSwapchain {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            max_frames_in_flight: 3,
            hdr_metadata_supported: false,
        }
    }
}

/// Pure-Rust representation of `pl_cache` (`#if PL_API_VER >= 320`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlCache {
    pub max_total_size: usize,
    entries: HashMap<u64, Vec<u8>>,
    total_size: usize,
}

impl Default for PlCache {
    fn default() -> Self {
        Self::new(VLC_PL_MAX_CACHE_SIZE)
    }
}

impl PlCache {
    pub fn new(max_total_size: usize) -> Self {
        Self {
            max_total_size,
            entries: HashMap::new(),
            total_size: 0,
        }
    }

    pub fn total_size(&self) -> usize {
        self.total_size
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Inserts or replaces a cache blob when it fits within `max_total_size`.
    pub fn insert(&mut self, key: u64, data: Vec<u8>) -> bool {
        let new_len = data.len();
        let existing_len = self.entries.get(&key).map_or(0, Vec::len);
        let projected = self.total_size.saturating_sub(existing_len).saturating_add(new_len);
        if projected > self.max_total_size {
            return false;
        }
        self.total_size = projected;
        self.entries.insert(key, data);
        true
    }

    pub fn get(&self, key: u64) -> Option<&[u8]> {
        self.entries.get(&key).map(Vec::as_slice)
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.total_size = 0;
    }
}

/// Opaque backend-private state equivalent to `vlc_placebo_system_t *`.
pub type VlcPlaceboSystem = Box<dyn Any + Send + Sync>;

/// Operations vtable mirroring `struct vlc_placebo_operations`.
///
/// `close` is required; `make_current`, `release_current`, and `resize` are
/// optional (defaulting to no-op / `Ok(())` when a backend does not override them).
pub trait VlcPlaceboOperations: Send + Sync {
    /// Tear down backend resources (`ops->close`).
    fn close(&mut self, ctx: &mut VlcPlaceboContext);

    /// Acquire the GPU/rendering context on the current thread (`ops->make_current`).
    fn make_current(&mut self, _ctx: &mut VlcPlaceboContext) -> VlcResult<()> {
        Ok(())
    }

    /// Release the GPU/rendering context on the current thread (`ops->release_current`).
    fn release_current(&mut self, _ctx: &mut VlcPlaceboContext) {}

    /// Notify the backend that the presentation surface resized (`ops->resize`).
    fn resize(&mut self, ctx: &mut VlcPlaceboContext, width: u32, height: u32) {
        ctx.swapchain.width = width;
        ctx.swapchain.height = height;
    }
}

/// Default in-process backend operations used when `vlc_placebo_create` is
/// invoked without an external GPU plugin backend.
#[derive(Debug, Default)]
pub struct DefaultPlaceboOps {
    pub closed: bool,
    pub current_depth: u32,
}

impl VlcPlaceboOperations for DefaultPlaceboOps {
    fn close(&mut self, ctx: &mut VlcPlaceboContext) {
        self.closed = true;
        self.current_depth = 0;
        ctx.sys = None;
    }

    fn make_current(&mut self, _ctx: &mut VlcPlaceboContext) -> VlcResult<()> {
        self.current_depth = self.current_depth.saturating_add(1);
        Ok(())
    }

    fn release_current(&mut self, _ctx: &mut VlcPlaceboContext) {
        self.current_depth = self.current_depth.saturating_sub(1);
    }

    fn resize(&mut self, ctx: &mut VlcPlaceboContext, width: u32, height: u32) {
        ctx.swapchain.width = width;
        ctx.swapchain.height = height;
    }
}

/// Shared fields of `struct vlc_placebo_t` accessible to backends (`ops`) and callers.
pub struct VlcPlaceboContext {
    pub obj: VlcObjectMeta,
    pub sys: Option<VlcPlaceboSystem>,
    pub log: PlLog,
    pub gpu: PlGpu,
    pub swapchain: PlSwapchain,
    pub cache: Option<PlCache>,
}

/// Safe pure-Rust equivalent of `vlc_placebo_t`.
pub struct VlcPlacebo {
    ctx: VlcPlaceboContext,
    ops: Option<Box<dyn VlcPlaceboOperations>>,
    is_current: bool,
    released: bool,
}

impl VlcPlacebo {
    /// Creates a `VlcPlacebo` instance from a display configuration and optional
    /// backend module name (`vlc_placebo_Create`).
    pub fn create(cfg: &VoutDisplayCfg, name: Option<&str>) -> VlcResult<Self> {
        Self::create_with_ops(cfg, name, Box::new(DefaultPlaceboOps::default()))
    }

    /// Creates a `VlcPlacebo` instance bound to a caller-supplied
    /// `VlcPlaceboOperations` implementation.
    pub fn create_with_ops(
        cfg: &VoutDisplayCfg,
        name: Option<&str>,
        ops: Box<dyn VlcPlaceboOperations>,
    ) -> VlcResult<Self> {
        if name.is_some_and(|module_name| module_name.trim().is_empty()) {
            return Err(VlcError::InvalidArg(
                "libplacebo GPU module name must not be empty".to_string(),
            ));
        }

        let backend_name = name.unwrap_or("auto").to_string();
        let parent_id = (cfg.window_id != 0).then_some(cfg.window_id);
        let obj = VlcObjectMeta::new("libplacebo", parent_id);
        let mut log = PlLog::new("libplacebo", PlLogLevel::Info);
        log.record(
            PlLogLevel::Debug,
            format!(
                "initializing libplacebo instance (backend={backend_name}, {}x{})",
                cfg.display_width, cfg.display_height
            ),
        );

        let cache = (PL_API_VER >= PL_API_VER_CACHE_MIN)
            .then(|| PlCache::new(VLC_PL_MAX_CACHE_SIZE));

        let gpu = PlGpu {
            backend_name,
            limits: PlGpuLimits::default(),
            has_compute: true,
            has_cache: cache.is_some(),
        };

        let swapchain = PlSwapchain {
            width: cfg.display_width,
            height: cfg.display_height,
            ..PlSwapchain::default()
        };

        Ok(Self {
            ctx: VlcPlaceboContext {
                obj,
                sys: None,
                log,
                gpu,
                swapchain,
                cache,
            },
            ops: Some(ops),
            is_current: false,
            released: false,
        })
    }

    /// Returns a shared reference to the underlying libplacebo context.
    pub fn context(&self) -> &VlcPlaceboContext {
        &self.ctx
    }

    /// Returns a mutable reference to the underlying libplacebo context.
    pub fn context_mut(&mut self) -> &mut VlcPlaceboContext {
        &mut self.ctx
    }

    /// Returns whether the graphics context is currently bound on this thread.
    pub fn is_current(&self) -> bool {
        self.is_current
    }

    /// Returns whether `release` has already been executed.
    pub fn is_released(&self) -> bool {
        self.released
    }

    /// Returns the current swapchain `(width, height)`.
    pub fn dimensions(&self) -> (u32, u32) {
        (self.ctx.swapchain.width, self.ctx.swapchain.height)
    }

    /// Acquires the graphics context on the current thread (`vlc_placebo_MakeCurrent`).
    pub fn make_current(&mut self) -> VlcResult<()> {
        if self.released {
            return Err(VlcError::InvalidArg(
                "cannot make_current on a released VlcPlacebo instance".to_string(),
            ));
        }
        if let Some(ops) = self.ops.as_mut() {
            ops.make_current(&mut self.ctx)?;
        }
        self.is_current = true;
        Ok(())
    }

    /// Releases the graphics context on the current thread (`vlc_placebo_ReleaseCurrent`).
    pub fn release_current(&mut self) {
        if self.released {
            return;
        }
        if let Some(ops) = self.ops.as_mut() {
            ops.release_current(&mut self.ctx);
        }
        self.is_current = false;
    }

    /// Notifies the instance and swapchain of a surface resize (`vlc_placebo_Resize`).
    pub fn resize(&mut self, width: u32, height: u32) {
        if self.released {
            return;
        }
        if let Some(ops) = self.ops.as_mut() {
            ops.resize(&mut self.ctx, width, height);
        } else {
            self.ctx.swapchain.width = width;
            self.ctx.swapchain.height = height;
        }
    }

    /// Tears down the instance explicitly (`vlc_placebo_Release`).
    pub fn release(mut self) {
        self.release_inner();
    }

    fn release_inner(&mut self) {
        if self.released {
            return;
        }
        if let Some(mut ops) = self.ops.take() {
            ops.close(&mut self.ctx);
        }
        if let Some(cache) = self.ctx.cache.as_mut() {
            cache.clear();
        }
        self.ctx.gpu.has_cache = false;
        self.ctx.log.messages.clear();
        self.is_current = false;
        self.released = true;
    }
}

impl Drop for VlcPlacebo {
    fn drop(&mut self) {
        self.release_inner();
    }
}

/// C-API equivalent of `vlc_placebo_Create(const vout_display_cfg_t *, const char *)`.
pub fn vlc_placebo_create(cfg: &VoutDisplayCfg, name: Option<&str>) -> VlcResult<VlcPlacebo> {
    VlcPlacebo::create(cfg, name)
}

/// C-API equivalent of `vlc_placebo_Release(vlc_placebo_t *)`.
pub fn vlc_placebo_release(pl: VlcPlacebo) {
    pl.release();
}

/// C-API equivalent of `vlc_placebo_MakeCurrent(vlc_placebo_t *)`.
pub fn vlc_placebo_make_current(pl: &mut VlcPlacebo) -> VlcResult<()> {
    pl.make_current()
}

/// C-API equivalent of `vlc_placebo_ReleaseCurrent(vlc_placebo_t *)`.
pub fn vlc_placebo_release_current(pl: &mut VlcPlacebo) {
    pl.release_current();
}

/// C-API equivalent of `vlc_placebo_Resize(vlc_placebo_t *, unsigned width, unsigned height)`.
pub fn vlc_placebo_resize(pl: &mut VlcPlacebo, width: u32, height: u32) {
    pl.resize(width, height);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct RecordingOps {
        events: Arc<Mutex<Vec<String>>>,
        fail_make_current: bool,
    }

    impl VlcPlaceboOperations for RecordingOps {
        fn close(&mut self, ctx: &mut VlcPlaceboContext) {
            self.events.lock().unwrap().push("close".to_string());
            ctx.sys = None;
        }

        fn make_current(&mut self, _ctx: &mut VlcPlaceboContext) -> VlcResult<()> {
            self.events.lock().unwrap().push("make_current".to_string());
            if self.fail_make_current {
                Err(VlcError::Generic("context bind failed".to_string()))
            } else {
                Ok(())
            }
        }

        fn release_current(&mut self, _ctx: &mut VlcPlaceboContext) {
            self.events.lock().unwrap().push("release_current".to_string());
        }

        fn resize(&mut self, ctx: &mut VlcPlaceboContext, width: u32, height: u32) {
            self.events
                .lock()
                .unwrap()
                .push(format!("resize:{width}x{height}"));
            ctx.swapchain.width = width;
            ctx.swapchain.height = height;
        }
    }

    #[test]
    fn create_and_lifecycle_transitions() {
        let cfg = VoutDisplayCfg {
            window_id: 42,
            display_width: 1920,
            display_height: 1080,
            ..VoutDisplayCfg::default()
        };
        let events = Arc::new(Mutex::new(Vec::new()));
        let ops = Box::new(RecordingOps {
            events: Arc::clone(&events),
            fail_make_current: false,
        });

        let mut pl = VlcPlacebo::create_with_ops(&cfg, Some("gl"), ops).unwrap();
        assert_eq!(pl.dimensions(), (1920, 1080));
        assert_eq!(pl.context().gpu.backend_name, "gl");
        assert!(pl.context().gpu.has_cache);
        assert!(pl.context().cache.is_some());
        assert!(!pl.is_current());

        vlc_placebo_make_current(&mut pl).unwrap();
        assert!(pl.is_current());
        vlc_placebo_resize(&mut pl, 2560, 1440);
        assert_eq!(pl.dimensions(), (2560, 1440));
        vlc_placebo_release_current(&mut pl);
        assert!(!pl.is_current());

        vlc_placebo_release(pl);
        let recorded = events.lock().unwrap().clone();
        assert_eq!(
            recorded,
            vec![
                "make_current",
                "resize:2560x1440",
                "release_current",
                "close"
            ]
        );
    }

    #[test]
    fn create_rejects_blank_module_name_and_propagates_make_current_error() {
        let cfg = VoutDisplayCfg::default();
        let err = vlc_placebo_create(&cfg, Some("   ")).err().unwrap();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let ops = Box::new(RecordingOps {
            events: Arc::new(Mutex::new(Vec::new())),
            fail_make_current: true,
        });
        let mut pl = VlcPlacebo::create_with_ops(&cfg, None, ops).unwrap();
        assert!(vlc_placebo_make_current(&mut pl).is_err());
        assert!(!pl.is_current());
    }

    #[test]
    fn cache_enforces_max_total_size() {
        let mut cache = PlCache::new(8);
        assert!(cache.is_empty());
        assert!(cache.insert(1, vec![1, 2, 3, 4]));
        assert_eq!(cache.total_size(), 4);
        assert_eq!(cache.get(1), Some(&[1, 2, 3, 4][..]));

        // Exceeding max_total_size is rejected without corrupting existing entries.
        assert!(!cache.insert(2, vec![5, 6, 7, 8, 9]));
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.total_size(), 4);

        // Replacing an existing key accounts for its previous size.
        assert!(cache.insert(1, vec![9; 8]));
        assert_eq!(cache.total_size(), 8);
        cache.clear();
        assert!(cache.is_empty());
        assert_eq!(cache.total_size(), 0);
    }
}
