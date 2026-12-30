//! Pure-Rust port of `videolan/vlc` `modules/video_output/libplacebo/instance.c`.
//!
//! Upstream provenance:
//! - File: `modules/video_output/libplacebo/instance.c` (and companion `instance.h`)
//! - Copyright (C) 2021 Niklas Haas
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides the `libplacebo` GPU/swapchain instance abstraction, module activation
//! adapter (`vlc_placebo_start`), shader/3DLUT cache persistence (`PL_API_VER >= 320`),
//! lifecycle management (`vlc_placebo_create` / `vlc_placebo_release`), and context/resize
//! operations (`vlc_placebo_make_current`, `vlc_placebo_release_current`, `vlc_placebo_Resize`).

use std::any::Any;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::prelude::*;

/// 20 MB is plenty of space to cache all shaders plus several 3DLUTs, while
/// still taking negligible amounts of time to parse on startup (<5ms).
///
/// Mirrors `#define VLC_PL_MAX_CACHE_SIZE (20 << 20)`.
pub const VLC_PL_MAX_CACHE_SIZE: usize = 20 << 20;

/// VLC module capability name for libplacebo GPU providers.
pub const LIBPLACEBO_GPU_CAPABILITY: &str = "libplacebo gpu";

/// File name under the VLC user cache directory used for libplacebo cache persistence.
pub const LIBPLACEBO_CACHE_FILENAME: &str = "libplacebo";

const CACHE_MAGIC: &[u8; 4] = b"PLCA";

/// Minimal display configuration passed to libplacebo GPU providers (`vout_display_cfg_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VoutDisplayCfg {
    /// Identifier or label of the parent `vlc_window_t` object.
    pub window: Option<String>,
    /// Initial display width in pixels.
    pub width: u32,
    /// Initial display height in pixels.
    pub height: u32,
    /// Optional user cache directory (`config_GetUserDir(VLC_CACHE_DIR)`).
    pub cache_dir: Option<PathBuf>,
}

/// libplacebo log severity level.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum PlLogLevel {
    None,
    Fatal,
    Err,
    Warn,
    Info,
    Debug,
    Trace,
}

/// Pure-Rust representation of `pl_log` hooked into the VLC object logger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlLog {
    pub owner: String,
    pub level: PlLogLevel,
    pub entries: Vec<(PlLogLevel, String)>,
}

impl PlLog {
    pub fn new(owner: impl Into<String>, level: PlLogLevel) -> Self {
        Self {
            owner: owner.into(),
            level,
            entries: Vec::new(),
        }
    }

    pub fn record(&mut self, level: PlLogLevel, message: impl Into<String>) {
        if level <= self.level && level != PlLogLevel::None {
            self.entries.push((level, message.into()));
        }
    }
}

/// Creates a libplacebo log object hooked up to the VLC object log context
/// (`vlc_placebo_CreateLog`).
pub fn vlc_placebo_create_log(owner: impl Into<String>) -> PlLog {
    PlLog::new(owner, PlLogLevel::Debug)
}

/// Pure-Rust representation of `pl_cache` (`PL_API_VER >= 320`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlCache {
    pub max_total_size: usize,
    entries: Vec<(u64, Vec<u8>)>,
    total_size: usize,
}

impl PlCache {
    /// Creates a new cache bounded by `max_total_size` bytes (`pl_cache_create`).
    pub fn new(max_total_size: usize) -> Self {
        Self {
            max_total_size,
            entries: Vec::new(),
            total_size: 0,
        }
    }

    /// Returns the total payload size in bytes currently stored in the cache.
    pub fn total_size(&self) -> usize {
        self.total_size
    }

    /// Returns the number of cached objects.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if no entries are cached.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Looks up a cached entry by key.
    pub fn get(&self, key: u64) -> Option<&[u8]> {
        self.entries
            .iter()
            .rev()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.as_slice())
    }

    /// Inserts or replaces an entry while keeping `total_size <= max_total_size`.
    /// Returns `false` if the single entry exceeds `max_total_size`.
    pub fn insert(&mut self, key: u64, data: Vec<u8>) -> bool {
        if data.len() > self.max_total_size {
            return false;
        }

        if let Some(pos) = self.entries.iter().position(|(k, _)| *k == key) {
            let (_, old) = self.entries.remove(pos);
            self.total_size = self.total_size.saturating_sub(old.len());
        }

        while self.total_size.saturating_add(data.len()) > self.max_total_size {
            if self.entries.is_empty() {
                break;
            }
            let (_, evicted) = self.entries.remove(0);
            self.total_size = self.total_size.saturating_sub(evicted.len());
        }

        self.total_size += data.len();
        self.entries.push((key, data));
        true
    }

    /// Loads serialized cache entries from a readable stream (`pl_cache_load_file`).
    /// Corrupt or oversized files are ignored cleanly without failing startup.
    pub fn load_from_reader<R: Read>(&mut self, reader: &mut R) -> VlcResult<usize> {
        let mut magic = [0u8; 4];
        if let Err(err) = reader.read_exact(&mut magic) {
            if err.kind() == std::io::ErrorKind::UnexpectedEof {
                return Ok(0);
            }
            return Err(VlcError::Io(err.to_string()));
        }
        if &magic != CACHE_MAGIC {
            return Err(VlcError::InvalidArg("invalid libplacebo cache magic".into()));
        }

        let mut count_buf = [0u8; 4];
        reader
            .read_exact(&mut count_buf)
            .map_err(|e| VlcError::Io(e.to_string()))?;
        let count = u32::from_le_bytes(count_buf) as usize;

        let mut loaded = 0usize;
        for _ in 0..count {
            let mut key_buf = [0u8; 8];
            let mut len_buf = [0u8; 4];
            if reader.read_exact(&mut key_buf).is_err() || reader.read_exact(&mut len_buf).is_err() {
                break;
            }
            let key = u64::from_le_bytes(key_buf);
            let len = u32::from_le_bytes(len_buf) as usize;
            if len > self.max_total_size {
                break;
            }
            let mut payload = vec![0u8; len];
            if reader.read_exact(&mut payload).is_err() {
                break;
            }
            if self.insert(key, payload) {
                loaded += 1;
            }
        }

        Ok(loaded)
    }

    /// Persists cache entries to a writable stream (`pl_cache_save_file`).
    pub fn save_to_writer<W: Write>(&self, writer: &mut W) -> VlcResult<()> {
        writer
            .write_all(CACHE_MAGIC)
            .map_err(|e| VlcError::Io(e.to_string()))?;
        let count = u32::try_from(self.entries.len())
            .map_err(|_| VlcError::InvalidArg("cache entry count exceeds u32".into()))?;
        writer
            .write_all(&count.to_le_bytes())
            .map_err(|e| VlcError::Io(e.to_string()))?;

        for (key, payload) in &self.entries {
            let len = u32::try_from(payload.len())
                .map_err(|_| VlcError::InvalidArg("cache entry size exceeds u32".into()))?;
            writer
                .write_all(&key.to_le_bytes())
                .map_err(|e| VlcError::Io(e.to_string()))?;
            writer
                .write_all(&len.to_le_bytes())
                .map_err(|e| VlcError::Io(e.to_string()))?;
            writer
                .write_all(payload)
                .map_err(|e| VlcError::Io(e.to_string()))?;
        }
        writer.flush().map_err(|e| VlcError::Io(e.to_string()))
    }
}

/// Pure-Rust representation of `pl_gpu`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlGpu {
    pub backend: String,
    pub cache_attached: bool,
}

impl PlGpu {
    pub fn new(backend: impl Into<String>) -> Self {
        Self {
            backend: backend.into(),
            cache_attached: false,
        }
    }

    /// Associates a cache object with this GPU (`pl_gpu_set_cache`).
    pub fn set_cache(&mut self, attached: bool) {
        self.cache_attached = attached;
    }
}

/// Pure-Rust representation of `pl_swapchain`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlSwapchain {
    pub width: u32,
    pub height: u32,
    pub is_current: bool,
}

impl PlSwapchain {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            is_current: false,
        }
    }
}

/// Shared libplacebo context fields exposed to backend operations (`vlc_placebo_t` payload).
pub struct VlcPlaceboContext {
    pub parent: Option<String>,
    pub sys: Option<Box<dyn Any + Send + Sync>>,
    pub log: Option<PlLog>,
    pub gpu: Option<PlGpu>,
    pub swapchain: Option<PlSwapchain>,
    pub cache: Option<PlCache>,
}

/// Operations implemented by a `libplacebo gpu` provider (`struct vlc_placebo_operations`).
pub trait VlcPlaceboOps {
    /// Closes and cleans up provider resources (`ops->close`).
    fn close(&mut self, ctx: &mut VlcPlaceboContext);

    /// Acquires the rendering context on the current thread (`ops->make_current`, optional).
    fn make_current(&mut self, _ctx: &mut VlcPlaceboContext) -> VlcResult<()> {
        Ok(())
    }

    /// Releases the rendering context on the current thread (`ops->release_current`, optional).
    fn release_current(&mut self, _ctx: &mut VlcPlaceboContext) {}

    /// Resizes the swapchain (`ops->resize`, optional).
    fn resize(&mut self, _ctx: &mut VlcPlaceboContext, _width: u32, _height: u32) {}
}

/// Shared struct for a libplacebo context, GPU, and swapchain (`vlc_placebo_t`).
pub struct VlcPlacebo {
    pub ctx: VlcPlaceboContext,
    pub ops: Option<Box<dyn VlcPlaceboOps>>,
    pub module_name: Option<String>,
    cache_dir: Option<PathBuf>,
    released: bool,
}

impl VlcPlacebo {
    /// Creates a libplacebo context and swapchain tied to a window (`vlc_placebo_Create`).
    ///
    /// - `cfg`: vout display configuration used as the swapchain source.
    /// - `name`: optional module name for the `"libplacebo gpu"` provider (`None` for auto).
    /// - `activate`: provider activation callback invoked via [`vlc_placebo_start`].
    pub fn create<F>(cfg: &VoutDisplayCfg, name: Option<&str>, activate: F) -> VlcResult<Self>
    where
        F: FnOnce(&mut VlcPlacebo, &VoutDisplayCfg) -> VlcResult<()>,
    {
        vlc_placebo_create(cfg, name, activate)
    }

    /// Releases the libplacebo instance, saves its cache, and destroys log/cache state
    /// (`vlc_placebo_Release`).
    pub fn release(mut self) {
        self.release_inner();
    }

    /// Acquires the libplacebo context on the current thread (`vlc_placebo_MakeCurrent`).
    pub fn make_current(&mut self) -> VlcResult<()> {
        vlc_placebo_make_current(self)
    }

    /// Releases the libplacebo context from the current thread (`vlc_placebo_ReleaseCurrent`).
    pub fn release_current(&mut self) {
        vlc_placebo_release_current(self);
    }

    /// Resizes the libplacebo swapchain (`vlc_placebo_Resize`).
    pub fn resize(&mut self, width: u32, height: u32) {
        vlc_placebo_resize(self, width, height);
    }

    fn release_inner(&mut self) {
        if self.released {
            return;
        }
        self.released = true;

        if let Some(mut ops) = self.ops.take() {
            ops.close(&mut self.ctx);
        }

        if let Some(cache) = self.ctx.cache.take() {
            if let Some(mut file) = vlc_placebo_open_cache(self.cache_dir.as_deref(), true) {
                let _ = cache.save_to_writer(&mut file);
            }
        }

        self.ctx.log = None;
        self.ctx.gpu = None;
        self.ctx.swapchain = None;
        self.ctx.sys = None;
    }
}

impl Drop for VlcPlacebo {
    fn drop(&mut self) {
        self.release_inner();
    }
}

/// Module activation trampoline matching C `vlc_placebo_start`.
pub fn vlc_placebo_start<F>(
    activate: F,
    forced: bool,
    pl: &mut VlcPlacebo,
    cfg: &VoutDisplayCfg,
) -> VlcResult<()>
where
    F: FnOnce(&mut VlcPlacebo, &VoutDisplayCfg) -> VlcResult<()>,
{
    let _ = forced;
    activate(pl, cfg)
}

/// Computes the cache file path `<cachedir>/libplacebo` (`vlc_placebo_OpenCache` path logic).
pub fn vlc_placebo_cache_path(cache_dir: &Path) -> PathBuf {
    cache_dir.join(LIBPLACEBO_CACHE_FILENAME)
}

/// Opens the libplacebo cache file in read (`write = false`) or write (`write = true`) mode
/// (`vlc_placebo_OpenCache`).
pub fn vlc_placebo_open_cache(cache_dir: Option<&Path>, write: bool) -> Option<File> {
    let dir = cache_dir?;
    let path = vlc_placebo_cache_path(dir);
    if write {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        File::create(path).ok()
    } else {
        File::open(path).ok()
    }
}

/// Creates a libplacebo context and swapchain tied to a window (`vlc_placebo_Create`).
pub fn vlc_placebo_create<F>(
    cfg: &VoutDisplayCfg,
    name: Option<&str>,
    activate: F,
) -> VlcResult<VlcPlacebo>
where
    F: FnOnce(&mut VlcPlacebo, &VoutDisplayCfg) -> VlcResult<()>,
{
    let parent_label = cfg
        .window
        .clone()
        .unwrap_or_else(|| LIBPLACEBO_GPU_CAPABILITY.to_string());

    let log = vlc_placebo_create_log(parent_label);
    let mut pl = VlcPlacebo {
        ctx: VlcPlaceboContext {
            parent: cfg.window.clone(),
            sys: None,
            log: Some(log),
            gpu: None,
            swapchain: None,
            cache: None,
        },
        ops: None,
        module_name: name.map(str::to_string),
        cache_dir: cfg.cache_dir.clone(),
        released: false,
    };

    if let Err(err) = vlc_placebo_start(activate, false, &mut pl, cfg) {
        pl.ctx.log = None;
        pl.released = true;
        return Err(err);
    }

    let Some(gpu) = pl.ctx.gpu.as_mut() else {
        if let Some(mut ops) = pl.ops.take() {
            ops.close(&mut pl.ctx);
        }
        pl.ctx.log = None;
        pl.released = true;
        return Err(VlcError::Generic(
            "libplacebo gpu module succeeded without initializing gpu".into(),
        ));
    };

    let mut cache = PlCache::new(VLC_PL_MAX_CACHE_SIZE);
    gpu.set_cache(true);
    if let Some(mut file) = vlc_placebo_open_cache(cfg.cache_dir.as_deref(), false) {
        let _ = cache.load_from_reader(&mut file);
    }
    pl.ctx.cache = Some(cache);

    Ok(pl)
}

/// Releases a libplacebo instance (`vlc_placebo_Release`).
pub fn vlc_placebo_release(pl: VlcPlacebo) {
    pl.release();
}

/// Acquires the rendering context on the current thread (`vlc_placebo_MakeCurrent`).
pub fn vlc_placebo_make_current(pl: &mut VlcPlacebo) -> VlcResult<()> {
    if let Some(ops) = pl.ops.as_mut() {
        return ops.make_current(&mut pl.ctx);
    }
    Ok(())
}

/// Releases the rendering context from the current thread (`vlc_placebo_ReleaseCurrent`).
pub fn vlc_placebo_release_current(pl: &mut VlcPlacebo) {
    if let Some(ops) = pl.ops.as_mut() {
        ops.release_current(&mut pl.ctx);
    }
}

/// Resizes the swapchain (`vlc_placebo_Resize`).
pub fn vlc_placebo_resize(pl: &mut VlcPlacebo, width: u32, height: u32) {
    if let Some(ops) = pl.ops.as_mut() {
        ops.resize(&mut pl.ctx, width, height);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    struct MockPlaceboOps {
        closed: Arc<AtomicBool>,
        has_make_current: bool,
    }

    impl VlcPlaceboOps for MockPlaceboOps {
        fn close(&mut self, ctx: &mut VlcPlaceboContext) {
            self.closed.store(true, Ordering::SeqCst);
            ctx.swapchain = None;
        }

        fn make_current(&mut self, ctx: &mut VlcPlaceboContext) -> VlcResult<()> {
            if !self.has_make_current {
                return Ok(());
            }
            if let Some(sc) = ctx.swapchain.as_mut() {
                sc.is_current = true;
            }
            Ok(())
        }

        fn release_current(&mut self, ctx: &mut VlcPlaceboContext) {
            if let Some(sc) = ctx.swapchain.as_mut() {
                sc.is_current = false;
            }
        }

        fn resize(&mut self, ctx: &mut VlcPlaceboContext, width: u32, height: u32) {
            if let Some(sc) = ctx.swapchain.as_mut() {
                sc.width = width;
                sc.height = height;
            }
        }
    }

    struct DefaultOps {
        closed: Arc<AtomicBool>,
    }

    impl VlcPlaceboOps for DefaultOps {
        fn close(&mut self, _ctx: &mut VlcPlaceboContext) {
            self.closed.store(true, Ordering::SeqCst);
        }
    }

    #[test]
    fn constants_and_cache_eviction() {
        assert_eq!(VLC_PL_MAX_CACHE_SIZE, 20 * 1024 * 1024);

        let mut cache = PlCache::new(10);
        assert!(cache.insert(1, vec![1, 2, 3, 4]));
        assert!(cache.insert(2, vec![5, 6, 7, 8]));
        assert_eq!(cache.total_size(), 8);

        // Inserting 5 bytes evicts key 1 to stay within 10 bytes.
        assert!(cache.insert(3, vec![9, 10, 11, 12, 13]));
        assert_eq!(cache.total_size(), 9);
        assert_eq!(cache.get(1), None);
        assert_eq!(cache.get(2), Some(&[5, 6, 7, 8][..]));
        assert_eq!(cache.get(3), Some(&[9, 10, 11, 12, 13][..]));

        // Oversized single entry is rejected.
        assert!(!cache.insert(4, vec![0; 11]));
    }

    #[test]
    fn create_resize_make_current_and_release_lifecycle() {
        let closed = Arc::new(AtomicBool::new(false));
        let closed_ref = Arc::clone(&closed);
        let cfg = VoutDisplayCfg {
            window: Some("test-window".into()),
            width: 1280,
            height: 720,
            cache_dir: None,
        };

        let mut pl = vlc_placebo_create(&cfg, Some("vk"), move |pl, cfg| {
            pl.ctx.gpu = Some(PlGpu::new("vulkan"));
            pl.ctx.swapchain = Some(PlSwapchain::new(cfg.width, cfg.height));
            pl.ops = Some(Box::new(MockPlaceboOps {
                closed: closed_ref,
                has_make_current: true,
            }));
            Ok(())
        })
        .expect("create should succeed");

        assert!(pl.ctx.gpu.as_ref().is_some_and(|g| g.cache_attached));
        assert_eq!(
            pl.ctx.cache.as_ref().map(|c| c.max_total_size),
            Some(VLC_PL_MAX_CACHE_SIZE)
        );

        assert!(vlc_placebo_make_current(&mut pl).is_ok());
        assert!(pl.ctx.swapchain.as_ref().is_some_and(|s| s.is_current));

        vlc_placebo_resize(&mut pl, 1920, 1080);
        let sc = pl.ctx.swapchain.as_ref().unwrap();
        assert_eq!((sc.width, sc.height), (1920, 1080));

        vlc_placebo_release_current(&mut pl);
        assert!(pl.ctx.swapchain.as_ref().is_some_and(|s| !s.is_current));

        vlc_placebo_release(pl);
        assert!(closed.load(Ordering::SeqCst));
    }

    #[test]
    fn default_ops_make_current_returns_ok_and_activation_failure_cleans_up() {
        let cfg = VoutDisplayCfg::default();
        let err = vlc_placebo_create(&cfg, None, |_pl, _cfg| {
            Err(VlcError::NotFound("no gpu backend".into()))
        })
        .err()
        .expect("activation error should propagate");
        assert_eq!(err, VlcError::NotFound("no gpu backend".into()));

        let closed = Arc::new(AtomicBool::new(false));
        let closed_ref = Arc::clone(&closed);
        let mut pl = vlc_placebo_create(&cfg, None, move |pl, _cfg| {
            pl.ctx.gpu = Some(PlGpu::new("gl"));
            pl.ops = Some(Box::new(DefaultOps { closed: closed_ref }));
            Ok(())
        })
        .expect("default ops create should succeed");

        assert!(vlc_placebo_make_current(&mut pl).is_ok());
        vlc_placebo_release_current(&mut pl);
        vlc_placebo_resize(&mut pl, 640, 480);
        vlc_placebo_release(pl);
        assert!(closed.load(Ordering::SeqCst));
    }

    #[test]
    fn cache_persists_across_release_and_create() {
        let unique = format!(
            "vlc_pl_test_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        );
        let dir = std::env::temp_dir().join(unique);
        let cfg = VoutDisplayCfg {
            window: Some("win".into()),
            width: 800,
            height: 600,
            cache_dir: Some(dir.clone()),
        };

        let closed1 = Arc::new(AtomicBool::new(false));
        let mut pl1 = vlc_placebo_create(&cfg, Some("vk"), move |pl, cfg| {
            pl.ctx.gpu = Some(PlGpu::new("vulkan"));
            pl.ctx.swapchain = Some(PlSwapchain::new(cfg.width, cfg.height));
            pl.ops = Some(Box::new(DefaultOps { closed: closed1 }));
            Ok(())
        })
        .unwrap();

        assert!(pl1
            .ctx
            .cache
            .as_mut()
            .unwrap()
            .insert(0xDEAD_BEEF, vec![10, 20, 30]));
        vlc_placebo_release(pl1);

        let cache_file = vlc_placebo_cache_path(&dir);
        assert!(cache_file.exists());

        let closed2 = Arc::new(AtomicBool::new(false));
        let pl2 = vlc_placebo_create(&cfg, Some("vk"), move |pl, cfg| {
            pl.ctx.gpu = Some(PlGpu::new("vulkan"));
            pl.ctx.swapchain = Some(PlSwapchain::new(cfg.width, cfg.height));
            pl.ops = Some(Box::new(DefaultOps { closed: closed2 }));
            Ok(())
        })
        .unwrap();

        assert_eq!(
            pl2.ctx.cache.as_ref().and_then(|c| c.get(0xDEAD_BEEF)),
            Some(&[10, 20, 30][..])
        );
        vlc_placebo_release(pl2);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
