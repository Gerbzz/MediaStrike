//! Pure-Rust port of `videolan/vlc` `modules/access/v4l2/lib.c` (`libv4l2` run-time loader).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/access/v4l2/lib.c`
//! - Copyright (C) 2012 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later), consistent with VLC's
//!   upstream module licensing.
//!
//! In upstream VLC, `lib.c` lazily probes `libmediaclient.so` (already loaded via `RTLD_NOLOAD`)
//! and falls back to `libv4l2.so.0` (`libv4l2.so` on OpenBSD) on the first `v4l2_fd_open` call
//! via `pthread_once`, overriding the POSIX fd dispatch table (`close`, `ioctl`, `read`, `mmap`,
//! `munmap`, and `v4l2_fd_open`) for any symbols resolved, and unloading the handle on teardown.

use std::fmt;
use std::ops::BitOr;
use std::sync::{Arc, Once, OnceLock, RwLock};

use crate::prelude::*;

/// Name of the MediaClient preload library probed with `RTLD_NOLOAD`.
pub const V4L2_MEDIACLIENT_LIB: &str = "libmediaclient.so";

/// Default `libv4l2` shared object name on OpenBSD.
#[cfg(target_os = "openbsd")]
pub const V4L2_LIB: &str = "libv4l2.so";

/// Default `libv4l2` shared object name on non-OpenBSD targets.
#[cfg(not(target_os = "openbsd"))]
pub const V4L2_LIB: &str = "libv4l2.so.0";

/// Dynamic-linker open flags mirroring POSIX `RTLD_*` constants used in `lib.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DlOpenFlags(pub u32);

impl DlOpenFlags {
    pub const RTLD_LOCAL: Self = Self(0x0000);
    pub const RTLD_LAZY: Self = Self(0x0001);
    pub const RTLD_NOLOAD: Self = Self(0x0004);

    /// Flags passed when probing `libmediaclient.so`: `RTLD_LAZY | RTLD_LOCAL | RTLD_NOLOAD`.
    pub const MEDIACLIENT: Self =
        Self(Self::RTLD_LAZY.0 | Self::RTLD_LOCAL.0 | Self::RTLD_NOLOAD.0);

    /// Flags passed when loading `V4L2_LIB`: `RTLD_LAZY | RTLD_LOCAL`.
    pub const V4L2_DEFAULT: Self = Self(Self::RTLD_LAZY.0 | Self::RTLD_LOCAL.0);

    /// Returns the raw flag bitmask.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns `true` if all bits in `other` are set in `self`.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

impl BitOr for DlOpenFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

/// Symbols resolved dynamically from `libmediaclient.so` or `libv4l2`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2Symbol {
    FdOpen,
    Close,
    Ioctl,
    Read,
    Mmap,
    Munmap,
}

impl V4l2Symbol {
    /// All symbols resolved by `v4l2_lib_load`.
    pub const ALL: [Self; 6] = [
        Self::FdOpen,
        Self::Close,
        Self::Ioctl,
        Self::Read,
        Self::Mmap,
        Self::Munmap,
    ];

    /// Returns the exact C symbol name passed to `dlsym`.
    pub const fn symbol_name(self) -> &'static str {
        match self {
            Self::FdOpen => "v4l2_fd_open",
            Self::Close => "v4l2_close",
            Self::Ioctl => "v4l2_ioctl",
            Self::Read => "v4l2_read",
            Self::Mmap => "v4l2_mmap",
            Self::Munmap => "v4l2_munmap",
        }
    }
}

/// Safe descriptor representing a memory mapping created by `v4l2_mmap` and released by `v4l2_munmap`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct V4l2Mapping {
    pub addr: usize,
    pub length: usize,
    pub prot: i32,
    pub flags: i32,
    pub fd: i32,
    pub offset: i64,
}

pub type V4l2FdOpenFn = Arc<dyn Fn(i32, i32) -> i32 + Send + Sync>;
pub type V4l2CloseFn = Arc<dyn Fn(i32) -> VlcResult<()> + Send + Sync>;
pub type V4l2IoctlFn = Arc<dyn Fn(i32, u64, &mut [u8]) -> VlcResult<i32> + Send + Sync>;
pub type V4l2ReadFn = Arc<dyn Fn(i32, &mut [u8]) -> VlcResult<usize> + Send + Sync>;
pub type V4l2MmapFn =
    Arc<dyn Fn(usize, usize, i32, i32, i32, i64) -> VlcResult<V4l2Mapping> + Send + Sync>;
pub type V4l2MunmapFn = Arc<dyn Fn(&V4l2Mapping) -> VlcResult<()> + Send + Sync>;

/// Resolved callback variant returned by [`V4l2LibraryHandle::dlsym`].
#[derive(Clone)]
pub enum V4l2ResolvedSymbol {
    FdOpen(V4l2FdOpenFn),
    Close(V4l2CloseFn),
    Ioctl(V4l2IoctlFn),
    Read(V4l2ReadFn),
    Mmap(V4l2MmapFn),
    Munmap(V4l2MunmapFn),
}

impl fmt::Debug for V4l2ResolvedSymbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FdOpen(_) => f.write_str("V4l2ResolvedSymbol::FdOpen(<fn>)"),
            Self::Close(_) => f.write_str("V4l2ResolvedSymbol::Close(<fn>)"),
            Self::Ioctl(_) => f.write_str("V4l2ResolvedSymbol::Ioctl(<fn>)"),
            Self::Read(_) => f.write_str("V4l2ResolvedSymbol::Read(<fn>)"),
            Self::Mmap(_) => f.write_str("V4l2ResolvedSymbol::Mmap(<fn>)"),
            Self::Munmap(_) => f.write_str("V4l2ResolvedSymbol::Munmap(<fn>)"),
        }
    }
}

/// Handle to an opened `libmediaclient.so` or `libv4l2` dynamic library instance.
pub trait V4l2LibraryHandle: Send + Sync {
    /// Name or path of the loaded library.
    fn library_name(&self) -> &str;

    /// Looks up one of the `v4l2_*` symbols in this library.
    fn dlsym(&self, symbol: V4l2Symbol) -> Option<V4l2ResolvedSymbol>;

    /// Releases the underlying dynamic library handle (`dlclose`).
    fn dlclose(&mut self) {}
}

/// Abstract dynamic library loader mirroring `dlopen` in `lib.c`.
pub trait V4l2LibraryLoader: Send + Sync {
    /// Attempts to open `path` with the requested `flags`, returning `None` when unavailable.
    fn dlopen(&self, path: &str, flags: DlOpenFlags) -> Option<Box<dyn V4l2LibraryHandle>>;
}

/// Default pure-Rust loader used when no external dynamic linker backend is attached.
#[derive(Debug, Default, Copy, Clone)]
pub struct NullLibraryLoader;

impl V4l2LibraryLoader for NullLibraryLoader {
    fn dlopen(&self, _path: &str, _flags: DlOpenFlags) -> Option<Box<dyn V4l2LibraryHandle>> {
        None
    }
}

/// Default `fd_open` fallback from `lib.c` (`(void) flags; return fd;`).
pub const fn fd_open(fd: i32, _flags: i32) -> i32 {
    fd
}

fn default_close(fd: i32) -> VlcResult<()> {
    if fd < 0 {
        return Err(VlcError::InvalidArg(format!("invalid v4l2 fd: {fd}")));
    }
    Err(VlcError::Unsupported(
        "native v4l2_close requires an OS backend or loaded libv4l2".to_string(),
    ))
}

fn default_ioctl(fd: i32, _request: u64, _arg: &mut [u8]) -> VlcResult<i32> {
    if fd < 0 {
        return Err(VlcError::InvalidArg(format!("invalid v4l2 fd: {fd}")));
    }
    Err(VlcError::Unsupported(
        "native v4l2_ioctl requires an OS backend or loaded libv4l2".to_string(),
    ))
}

fn default_read(fd: i32, _buf: &mut [u8]) -> VlcResult<usize> {
    if fd < 0 {
        return Err(VlcError::InvalidArg(format!("invalid v4l2 fd: {fd}")));
    }
    Err(VlcError::Unsupported(
        "native v4l2_read requires an OS backend or loaded libv4l2".to_string(),
    ))
}

fn default_mmap(
    _addr_hint: usize,
    length: usize,
    _prot: i32,
    _flags: i32,
    fd: i32,
    _offset: i64,
) -> VlcResult<V4l2Mapping> {
    if fd < 0 {
        return Err(VlcError::InvalidArg(format!("invalid v4l2 fd: {fd}")));
    }
    if length == 0 {
        return Err(VlcError::InvalidArg(
            "v4l2_mmap length must be non-zero".to_string(),
        ));
    }
    Err(VlcError::Unsupported(
        "native v4l2_mmap requires an OS backend or loaded libv4l2".to_string(),
    ))
}

fn default_munmap(mapping: &V4l2Mapping) -> VlcResult<()> {
    if mapping.length == 0 {
        return Err(VlcError::InvalidArg(
            "v4l2_munmap length must be non-zero".to_string(),
        ));
    }
    Err(VlcError::Unsupported(
        "native v4l2_munmap requires an OS backend or loaded libv4l2".to_string(),
    ))
}

/// Dispatch table of `v4l2_*` operations mirroring the global function pointers in `lib.c`.
#[derive(Clone)]
pub struct V4l2Ops {
    pub fd_open: V4l2FdOpenFn,
    pub close: V4l2CloseFn,
    pub ioctl: V4l2IoctlFn,
    pub read: V4l2ReadFn,
    pub mmap: V4l2MmapFn,
    pub munmap: V4l2MunmapFn,
}

impl Default for V4l2Ops {
    fn default() -> Self {
        Self {
            fd_open: Arc::new(|fd, flags| fd_open(fd, flags)),
            close: Arc::new(default_close),
            ioctl: Arc::new(default_ioctl),
            read: Arc::new(default_read),
            mmap: Arc::new(default_mmap),
            munmap: Arc::new(default_munmap),
        }
    }
}

impl fmt::Debug for V4l2Ops {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("V4l2Ops")
            .field("fd_open", &"<fn>")
            .field("close", &"<fn>")
            .field("ioctl", &"<fn>")
            .field("read", &"<fn>")
            .field("mmap", &"<fn>")
            .field("munmap", &"<fn>")
            .finish()
    }
}

struct V4l2RuntimeState {
    handle: Option<Box<dyn V4l2LibraryHandle>>,
    base_ops: V4l2Ops,
    ops: V4l2Ops,
}

/// Thread-safe runtime state managing `libv4l2` lazy loading, symbol dispatch, and teardown.
pub struct V4l2Runtime {
    once: Once,
    loader: Box<dyn V4l2LibraryLoader>,
    state: RwLock<V4l2RuntimeState>,
}

impl V4l2Runtime {
    /// Creates a runtime with the default [`NullLibraryLoader`] and fallback `V4l2Ops`.
    pub fn new() -> Self {
        Self::with_loader(Box::new(NullLibraryLoader))
    }

    /// Creates a runtime backed by a custom [`V4l2LibraryLoader`].
    pub fn with_loader(loader: Box<dyn V4l2LibraryLoader>) -> Self {
        Self::with_loader_and_ops(loader, V4l2Ops::default())
    }

    /// Creates a runtime with explicit fallback [`V4l2Ops`] and [`NullLibraryLoader`].
    pub fn with_ops(ops: V4l2Ops) -> Self {
        Self::with_loader_and_ops(Box::new(NullLibraryLoader), ops)
    }

    /// Creates a runtime with both a custom [`V4l2LibraryLoader`] and fallback [`V4l2Ops`].
    pub fn with_loader_and_ops(loader: Box<dyn V4l2LibraryLoader>, base_ops: V4l2Ops) -> Self {
        Self {
            once: Once::new(),
            loader,
            state: RwLock::new(V4l2RuntimeState {
                handle: None,
                ops: base_ops.clone(),
                base_ops,
            }),
        }
    }

    /// Loads `libmediaclient.so` (if already loaded) or `V4L2_LIB`, resolving any exported
    /// `v4l2_*` symbols. Equivalent to `v4l2_lib_load()` in `lib.c`.
    pub fn v4l2_lib_load(&self) {
        {
            let state = self.state.read().unwrap_or_else(|e| e.into_inner());
            if state.handle.is_some() {
                return;
            }
        }

        let handle = self
            .loader
            .dlopen(V4L2_MEDIACLIENT_LIB, DlOpenFlags::MEDIACLIENT)
            .or_else(|| self.loader.dlopen(V4L2_LIB, DlOpenFlags::V4L2_DEFAULT));

        let Some(handle) = handle else {
            return;
        };

        let mut state = self.state.write().unwrap_or_else(|e| e.into_inner());
        if state.handle.is_some() {
            return;
        }

        let mut updated = state.base_ops.clone();
        for sym in V4l2Symbol::ALL {
            match handle.dlsym(sym) {
                Some(V4l2ResolvedSymbol::FdOpen(cb)) if sym == V4l2Symbol::FdOpen => {
                    updated.fd_open = cb;
                }
                Some(V4l2ResolvedSymbol::Close(cb)) if sym == V4l2Symbol::Close => {
                    updated.close = cb;
                }
                Some(V4l2ResolvedSymbol::Ioctl(cb)) if sym == V4l2Symbol::Ioctl => {
                    updated.ioctl = cb;
                }
                Some(V4l2ResolvedSymbol::Read(cb)) if sym == V4l2Symbol::Read => {
                    updated.read = cb;
                }
                Some(V4l2ResolvedSymbol::Mmap(cb)) if sym == V4l2Symbol::Mmap => {
                    updated.mmap = cb;
                }
                Some(V4l2ResolvedSymbol::Munmap(cb)) if sym == V4l2Symbol::Munmap => {
                    updated.munmap = cb;
                }
                _ => {}
            }
        }

        state.ops = updated;
        state.handle = Some(handle);
    }

    /// Unloads the active dynamic library handle (if any) and restores the fallback `base_ops`.
    /// Equivalent to `v4l2_lib_unload()` in `lib.c`.
    pub fn v4l2_lib_unload(&self) {
        let mut state = self.state.write().unwrap_or_else(|e| e.into_inner());
        if let Some(mut handle) = state.handle.take() {
            handle.dlclose();
        }
        state.ops = state.base_ops.clone();
    }

    /// Returns `true` if a library handle is currently loaded.
    pub fn is_loaded(&self) -> bool {
        let state = self.state.read().unwrap_or_else(|e| e.into_inner());
        state.handle.is_some()
    }

    /// Returns the name of the currently loaded library, if any.
    pub fn loaded_library(&self) -> Option<String> {
        let state = self.state.read().unwrap_or_else(|e| e.into_inner());
        state.handle.as_ref().map(|h| h.library_name().to_string())
    }

    /// Initializes the `libv4l2` runtime on first call (`pthread_once` semantics) and dispatches
    /// `v4l2_fd_open(fd, flags)`.
    pub fn v4l2_fd_open(&self, fd: i32, flags: i32) -> i32 {
        self.once.call_once(|| {
            self.v4l2_lib_load();
        });
        let cb = {
            let state = self.state.read().unwrap_or_else(|e| e.into_inner());
            Arc::clone(&state.ops.fd_open)
        };
        cb(fd, flags)
    }

    /// Dispatches `v4l2_close(fd)`.
    pub fn v4l2_close(&self, fd: i32) -> VlcResult<()> {
        let cb = {
            let state = self.state.read().unwrap_or_else(|e| e.into_inner());
            Arc::clone(&state.ops.close)
        };
        cb(fd)
    }

    /// Dispatches `v4l2_ioctl(fd, request, arg)`.
    pub fn v4l2_ioctl(&self, fd: i32, request: u64, arg: &mut [u8]) -> VlcResult<i32> {
        let cb = {
            let state = self.state.read().unwrap_or_else(|e| e.into_inner());
            Arc::clone(&state.ops.ioctl)
        };
        cb(fd, request, arg)
    }

    /// Dispatches `v4l2_read(fd, buf)`.
    pub fn v4l2_read(&self, fd: i32, buf: &mut [u8]) -> VlcResult<usize> {
        let cb = {
            let state = self.state.read().unwrap_or_else(|e| e.into_inner());
            Arc::clone(&state.ops.read)
        };
        cb(fd, buf)
    }

    /// Dispatches `v4l2_mmap(addr_hint, length, prot, flags, fd, offset)`.
    pub fn v4l2_mmap(
        &self,
        addr_hint: usize,
        length: usize,
        prot: i32,
        flags: i32,
        fd: i32,
        offset: i64,
    ) -> VlcResult<V4l2Mapping> {
        let cb = {
            let state = self.state.read().unwrap_or_else(|e| e.into_inner());
            Arc::clone(&state.ops.mmap)
        };
        cb(addr_hint, length, prot, flags, fd, offset)
    }

    /// Dispatches `v4l2_munmap(mapping)`.
    pub fn v4l2_munmap(&self, mapping: &V4l2Mapping) -> VlcResult<()> {
        let cb = {
            let state = self.state.read().unwrap_or_else(|e| e.into_inner());
            Arc::clone(&state.ops.munmap)
        };
        cb(mapping)
    }
}

impl Default for V4l2Runtime {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for V4l2Runtime {
    fn drop(&mut self) {
        self.v4l2_lib_unload();
    }
}

impl fmt::Debug for V4l2Runtime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("V4l2Runtime")
            .field("loaded_library", &self.loaded_library())
            .finish()
    }
}

static GLOBAL_RUNTIME: OnceLock<V4l2Runtime> = OnceLock::new();

fn global_runtime() -> &'static V4l2Runtime {
    GLOBAL_RUNTIME.get_or_init(V4l2Runtime::new)
}

/// Global `v4l2_fd_open` entry point matching `lib.c`.
pub fn v4l2_fd_open(fd: i32, flags: i32) -> i32 {
    global_runtime().v4l2_fd_open(fd, flags)
}

/// Global `v4l2_close` entry point matching `lib.c`.
pub fn v4l2_close(fd: i32) -> VlcResult<()> {
    global_runtime().v4l2_close(fd)
}

/// Global `v4l2_ioctl` entry point matching `lib.c`.
pub fn v4l2_ioctl(fd: i32, request: u64, arg: &mut [u8]) -> VlcResult<i32> {
    global_runtime().v4l2_ioctl(fd, request, arg)
}

/// Global `v4l2_read` entry point matching `lib.c`.
pub fn v4l2_read(fd: i32, buf: &mut [u8]) -> VlcResult<usize> {
    global_runtime().v4l2_read(fd, buf)
}

/// Global `v4l2_mmap` entry point matching `lib.c`.
pub fn v4l2_mmap(
    addr_hint: usize,
    length: usize,
    prot: i32,
    flags: i32,
    fd: i32,
    offset: i64,
) -> VlcResult<V4l2Mapping> {
    global_runtime().v4l2_mmap(addr_hint, length, prot, flags, fd, offset)
}

/// Global `v4l2_munmap` entry point matching `lib.c`.
pub fn v4l2_munmap(mapping: &V4l2Mapping) -> VlcResult<()> {
    global_runtime().v4l2_munmap(mapping)
}

/// Global `v4l2_lib_unload` destructor hook matching `lib.c`.
pub fn v4l2_lib_unload() {
    if let Some(rt) = GLOBAL_RUNTIME.get() {
        rt.v4l2_lib_unload();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct MockHandle {
        name: String,
        fd_open_offset: Option<i32>,
        provide_close: bool,
        closed_counter: Arc<AtomicUsize>,
    }

    impl V4l2LibraryHandle for MockHandle {
        fn library_name(&self) -> &str {
            &self.name
        }

        fn dlsym(&self, symbol: V4l2Symbol) -> Option<V4l2ResolvedSymbol> {
            match symbol {
                V4l2Symbol::FdOpen => self.fd_open_offset.map(|offset| {
                    V4l2ResolvedSymbol::FdOpen(Arc::new(move |fd, _flags| fd + offset))
                }),
                V4l2Symbol::Close if self.provide_close => {
                    Some(V4l2ResolvedSymbol::Close(Arc::new(|fd| {
                        if fd >= 0 {
                            Ok(())
                        } else {
                            Err(VlcError::InvalidArg("bad fd".to_string()))
                        }
                    })))
                }
                _ => None,
            }
        }

        fn dlclose(&mut self) {
            self.closed_counter.fetch_add(1, Ordering::SeqCst);
        }
    }

    struct MockLoader {
        calls: Arc<Mutex<Vec<(String, DlOpenFlags)>>>,
        mediaclient_available: bool,
        v4l2_available: bool,
        closed_counter: Arc<AtomicUsize>,
    }

    impl V4l2LibraryLoader for MockLoader {
        fn dlopen(&self, path: &str, flags: DlOpenFlags) -> Option<Box<dyn V4l2LibraryHandle>> {
            self.calls
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push((path.to_string(), flags));

            if path == V4L2_MEDIACLIENT_LIB && self.mediaclient_available {
                return Some(Box::new(MockHandle {
                    name: path.to_string(),
                    fd_open_offset: Some(100),
                    provide_close: false,
                    closed_counter: Arc::clone(&self.closed_counter),
                }));
            }
            if path == V4L2_LIB && self.v4l2_available {
                return Some(Box::new(MockHandle {
                    name: path.to_string(),
                    fd_open_offset: Some(1000),
                    provide_close: true,
                    closed_counter: Arc::clone(&self.closed_counter),
                }));
            }
            None
        }
    }

    #[test]
    fn fallback_fd_open_and_default_validation() {
        let rt = V4l2Runtime::new();
        assert_eq!(rt.v4l2_fd_open(42, 0x1234), 42);
        assert!(!rt.is_loaded());
        assert_eq!(rt.loaded_library(), None);

        assert!(matches!(rt.v4l2_close(-1), Err(VlcError::InvalidArg(_))));
        assert!(matches!(rt.v4l2_close(42), Err(VlcError::Unsupported(_))));
        assert!(matches!(
            rt.v4l2_mmap(0, 0, 0, 0, 42, 0),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn mediaclient_preload_takes_precedence_with_noload() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let closed_counter = Arc::new(AtomicUsize::new(0));
        let loader = MockLoader {
            calls: Arc::clone(&calls),
            mediaclient_available: true,
            v4l2_available: true,
            closed_counter: Arc::clone(&closed_counter),
        };
        let rt = V4l2Runtime::with_loader(Box::new(loader));

        assert_eq!(rt.v4l2_fd_open(7, 0), 107);
        assert_eq!(rt.v4l2_fd_open(8, 0), 108);
        assert_eq!(rt.loaded_library().as_deref(), Some(V4L2_MEDIACLIENT_LIB));

        // pthread_once ensures dlopen is only invoked once for the first v4l2_fd_open.
        let recorded = calls.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(
            *recorded,
            vec![(V4L2_MEDIACLIENT_LIB.to_string(), DlOpenFlags::MEDIACLIENT)]
        );
        drop(recorded);

        // Unresolved symbols keep their base_ops fallbacks.
        assert!(matches!(rt.v4l2_close(7), Err(VlcError::Unsupported(_))));

        rt.v4l2_lib_unload();
        assert!(!rt.is_loaded());
        assert_eq!(closed_counter.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn falls_back_to_v4l2_lib_and_restores_ops_on_unload() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let closed_counter = Arc::new(AtomicUsize::new(0));
        let loader = MockLoader {
            calls: Arc::clone(&calls),
            mediaclient_available: false,
            v4l2_available: true,
            closed_counter: Arc::clone(&closed_counter),
        };
        let rt = V4l2Runtime::with_loader(Box::new(loader));

        assert_eq!(rt.v4l2_fd_open(5, 0), 1005);
        assert_eq!(rt.loaded_library().as_deref(), Some(V4L2_LIB));
        assert_eq!(rt.v4l2_close(5), Ok(()));

        let recorded = calls.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(
            *recorded,
            vec![
                (V4L2_MEDIACLIENT_LIB.to_string(), DlOpenFlags::MEDIACLIENT),
                (V4L2_LIB.to_string(), DlOpenFlags::V4L2_DEFAULT),
            ]
        );
        drop(recorded);

        drop(rt);
        assert_eq!(closed_counter.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn symbol_names_and_global_fd_open_match_upstream() {
        assert_eq!(V4l2Symbol::FdOpen.symbol_name(), "v4l2_fd_open");
        assert_eq!(V4l2Symbol::Close.symbol_name(), "v4l2_close");
        assert_eq!(V4l2Symbol::Ioctl.symbol_name(), "v4l2_ioctl");
        assert_eq!(V4l2Symbol::Read.symbol_name(), "v4l2_read");
        assert_eq!(V4l2Symbol::Mmap.symbol_name(), "v4l2_mmap");
        assert_eq!(V4l2Symbol::Munmap.symbol_name(), "v4l2_munmap");
        assert_eq!(v4l2_fd_open(19, 0), 19);
        assert_eq!(fd_open(19, 99), 19);
    }
}
