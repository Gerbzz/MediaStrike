//! Pure-Rust port of `videolan/vlc` `src/posix/plugin.c` — Low-level dynamic library handling.
//!
//! Upstream provenance:
//! - Original file: `src/posix/plugin.c` (Copyright (C) 2001-2007 VLC authors and VideoLAN)
//! - Authors: Sam Hocevar, Ethan C. Baldridge, Hans-Peter Jansen, Gildas Bazin
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) / GPL-2.0-or-later
//!
//! In pure safe Rust without `unsafe` FFI, dynamic plugin handles and symbol tables are
//! represented through a safe `PluginRegistry` (and global registry convenience functions)
//! preserving the exact POSIX flag selection (`RTLD_LAZY` / `RTLD_NOW` / `DL_LAZY`),
//! Valgrind / AddressSanitizer `dlclose` suppression semantics, and consume-on-read
//! thread-local `vlc_dlerror()` behavior.

use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, OnceLock};

use crate::prelude::*;

/// POSIX `RTLD_LAZY` flag for deferred symbol binding.
pub const RTLD_LAZY: i32 = 0x0001;
/// POSIX `RTLD_NOW` flag for immediate symbol binding.
pub const RTLD_NOW: i32 = 0x0002;
/// BSD fallback `DL_LAZY` flag.
pub const DL_LAZY: i32 = RTLD_LAZY;

/// Compile-time / platform capability matrix mirrored from `vlc_dlopen()` preprocessor branches.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DlFlagSupport {
    /// Platform defines `RTLD_NOW` and `RTLD_LAZY`.
    RtldNow,
    /// Platform lacks `RTLD_NOW` and falls back to `DL_LAZY`.
    DlLazy,
    /// Platform defines neither; passes `0`.
    None,
}

/// Computes `dlopen()` flags using the exact branch logic from `vlc_dlopen()`.
pub const fn resolve_dlopen_flags(lazy: bool, support: DlFlagSupport) -> i32 {
    match support {
        DlFlagSupport::RtldNow => {
            if lazy {
                RTLD_LAZY
            } else {
                RTLD_NOW
            }
        }
        DlFlagSupport::DlLazy => DL_LAZY,
        DlFlagSupport::None => 0,
    }
}

/// Computes default POSIX `dlopen()` flags assuming `RTLD_NOW` is supported.
pub const fn vlc_dlopen_flags(lazy: bool) -> i32 {
    resolve_dlopen_flags(lazy, DlFlagSupport::RtldNow)
}

/// Runtime instrumentation policy affecting `vlc_dlclose()`, mirroring
/// `__SANITIZE_ADDRESS__` and `RUNNING_ON_VALGRIND > 0` in `src/posix/plugin.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum DlClosePolicy {
    /// Standard close: unload the library handle and assert/verify zero error.
    #[default]
    Normal,
    /// Skip `dlclose()` under Valgrind so stack traces remain symbolicated.
    RunningOnValgrind,
    /// Skip `dlclose()` under AddressSanitizer (`__SANITIZE_ADDRESS__`).
    SanitizeAddress,
}

/// Opaque handle to a loaded dynamic plugin library (`void *` returned by `vlc_dlopen`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct DlHandle(u64);

impl DlHandle {
    /// Returns the numeric identifier of this handle (`0` represents null/invalid).
    pub const fn id(self) -> u64 {
        self.0
    }

    /// Returns `true` if this handle is the null/invalid sentinel.
    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

/// A resolved dynamic symbol (`void *` returned by `vlc_dlsym`).
#[derive(Clone)]
pub struct DlSymbol {
    pub name: String,
    pub addr: usize,
    pub payload: Option<Arc<dyn Any + Send + Sync>>,
}

impl DlSymbol {
    /// Creates a symbol entry with a name and synthetic or native address.
    pub fn new(name: impl Into<String>, addr: usize) -> Self {
        Self {
            name: name.into(),
            addr,
            payload: None,
        }
    }

    /// Creates a symbol entry carrying a type-safe shared payload.
    pub fn with_payload<T: Any + Send + Sync>(
        name: impl Into<String>,
        addr: usize,
        value: T,
    ) -> Self {
        Self {
            name: name.into(),
            addr,
            payload: Some(Arc::new(value)),
        }
    }

    /// Attempts to downcast the symbol's typed payload to `T`.
    pub fn downcast_ref<T: Any>(&self) -> Option<&T> {
        self.payload.as_ref()?.downcast_ref::<T>()
    }
}

impl fmt::Debug for DlSymbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DlSymbol")
            .field("name", &self.name)
            .field("addr", &format_args!("0x{:x}", self.addr))
            .field("has_payload", &self.payload.is_some())
            .finish()
    }
}

#[derive(Debug, Clone)]
struct OpenLibrary {
    path: String,
    flags: i32,
    lazy: bool,
    ref_count: usize,
}

thread_local! {
    static LAST_DL_ERROR: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn set_last_error(msg: impl Into<String>) {
    let msg = msg.into();
    LAST_DL_ERROR.with(|slot| {
        *slot.borrow_mut() = Some(msg);
    });
}

fn clear_last_error() {
    LAST_DL_ERROR.with(|slot| {
        *slot.borrow_mut() = None;
    });
}

/// Safe pure-Rust dynamic library registry implementing the `vlc_dl*` contract.
#[derive(Debug, Default)]
pub struct PluginRegistry {
    registered: HashMap<String, HashMap<String, DlSymbol>>,
    open_handles: HashMap<u64, OpenLibrary>,
    path_to_handle: HashMap<String, u64>,
    next_handle_id: u64,
}

impl PluginRegistry {
    /// Creates an empty plugin registry.
    pub fn new() -> Self {
        Self {
            registered: HashMap::new(),
            open_handles: HashMap::new(),
            path_to_handle: HashMap::new(),
            next_handle_id: 1,
        }
    }

    /// Registers an in-process plugin library at `path` with its exported symbols.
    pub fn register_library(
        &mut self,
        path: impl Into<String>,
        symbols: impl IntoIterator<Item = DlSymbol>,
    ) {
        let map: HashMap<String, DlSymbol> = symbols
            .into_iter()
            .map(|sym| (sym.name.clone(), sym))
            .collect();
        self.registered.insert(path.into(), map);
    }

    /// Unregisters a plugin library definition if it is not currently open.
    pub fn unregister_library(&mut self, path: &str) -> bool {
        if self.path_to_handle.contains_key(path) {
            return false;
        }
        self.registered.remove(path).is_some()
    }

    /// Opens a registered library by `path` with `lazy` binding semantics (`vlc_dlopen`).
    pub fn open(&mut self, path: &str, lazy: bool) -> VlcResult<DlHandle> {
        if path.is_empty() {
            let msg = "cannot open shared object file: empty path".to_string();
            set_last_error(&msg);
            return Err(VlcError::InvalidArg(msg));
        }

        if !self.registered.contains_key(path) {
            let msg = format!("{path}: cannot open shared object file: No such file or directory");
            set_last_error(&msg);
            return Err(VlcError::NotFound(msg));
        }

        clear_last_error();

        if let Some(&existing_id) = self.path_to_handle.get(path) {
            if let Some(entry) = self.open_handles.get_mut(&existing_id) {
                entry.ref_count = entry.ref_count.saturating_add(1);
                return Ok(DlHandle(existing_id));
            }
        }

        if self.next_handle_id == 0 {
            self.next_handle_id = 1;
        }
        let id = self.next_handle_id;
        self.next_handle_id = self.next_handle_id.saturating_add(1);

        let flags = vlc_dlopen_flags(lazy);
        self.open_handles.insert(
            id,
            OpenLibrary {
                path: path.to_string(),
                flags,
                lazy,
                ref_count: 1,
            },
        );
        self.path_to_handle.insert(path.to_string(), id);
        Ok(DlHandle(id))
    }

    /// Closes a library handle using the specified [`DlClosePolicy`] (`vlc_dlclose`).
    pub fn close_with_policy(&mut self, handle: DlHandle, policy: DlClosePolicy) -> VlcResult<i32> {
        if handle.is_null() {
            let msg = "dlclose: invalid null handle".to_string();
            set_last_error(&msg);
            return Err(VlcError::InvalidArg(msg));
        }

        match policy {
            DlClosePolicy::RunningOnValgrind | DlClosePolicy::SanitizeAddress => {
                // Mirror upstream plugin.c: do not unload under Valgrind or ASAN
                // so stack traces remain resolvable.
                Ok(0)
            }
            DlClosePolicy::Normal => {
                let Some(entry) = self.open_handles.get_mut(&handle.0) else {
                    let msg = format!("dlclose: unknown or already closed handle {}", handle.0);
                    set_last_error(&msg);
                    return Err(VlcError::InvalidArg(msg));
                };

                if entry.ref_count > 1 {
                    entry.ref_count -= 1;
                    return Ok(0);
                }

                let removed = self.open_handles.remove(&handle.0);
                if let Some(lib) = removed {
                    self.path_to_handle.remove(&lib.path);
                }
                Ok(0)
            }
        }
    }

    /// Closes a library handle using [`DlClosePolicy::Normal`].
    pub fn close(&mut self, handle: DlHandle) -> VlcResult<i32> {
        self.close_with_policy(handle, DlClosePolicy::Normal)
    }

    /// Resolves a named symbol from an open library handle (`vlc_dlsym`).
    pub fn sym(&self, handle: DlHandle, name: &str) -> VlcResult<DlSymbol> {
        if handle.is_null() || name.is_empty() {
            let msg = "dlsym: invalid handle or empty symbol name".to_string();
            set_last_error(&msg);
            return Err(VlcError::InvalidArg(msg));
        }

        let Some(open) = self.open_handles.get(&handle.0) else {
            let msg = format!("dlsym: invalid handle {} for symbol {name}", handle.0);
            set_last_error(&msg);
            return Err(VlcError::InvalidArg(msg));
        };

        let Some(symbols) = self.registered.get(&open.path) else {
            let msg = format!("dlsym: missing symbol table for {}", open.path);
            set_last_error(&msg);
            return Err(VlcError::NotFound(msg));
        };

        match symbols.get(name) {
            Some(sym) => Ok(sym.clone()),
            None => {
                let msg = format!("{}: undefined symbol: {name}", open.path);
                set_last_error(&msg);
                Err(VlcError::NotFound(msg))
            }
        }
    }

    /// Returns `true` if a library at `path` is currently open.
    pub fn is_loaded(&self, path: &str) -> bool {
        self.path_to_handle.contains_key(path)
    }

    /// Returns the resolved POSIX `dlopen` flags for an open handle, if any.
    pub fn handle_flags(&self, handle: DlHandle) -> Option<i32> {
        self.open_handles.get(&handle.0).map(|entry| entry.flags)
    }

    /// Returns whether an open handle was opened in lazy mode.
    pub fn handle_is_lazy(&self, handle: DlHandle) -> Option<bool> {
        self.open_handles.get(&handle.0).map(|entry| entry.lazy)
    }

    /// Returns the number of distinct currently open library handles.
    pub fn open_count(&self) -> usize {
        self.open_handles.len()
    }
}

fn global_registry() -> &'static Mutex<PluginRegistry> {
    static REGISTRY: OnceLock<Mutex<PluginRegistry>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(PluginRegistry::new()))
}

/// Registers a plugin library in the process-wide registry for `vlc_dlopen()`.
pub fn vlc_register_library(
    path: impl Into<String>,
    symbols: impl IntoIterator<Item = DlSymbol>,
) -> VlcResult<()> {
    let mut guard = global_registry()
        .lock()
        .map_err(|_| VlcError::Generic("plugin registry mutex poisoned".into()))?;
    guard.register_library(path, symbols);
    Ok(())
}

/// Opens a dynamic library using the process-wide registry (`vlc_dlopen`).
pub fn vlc_dlopen(path: &str, lazy: bool) -> VlcResult<DlHandle> {
    let mut guard = global_registry()
        .lock()
        .map_err(|_| VlcError::Generic("plugin registry mutex poisoned".into()))?;
    guard.open(path, lazy)
}

/// Unloads a dynamic library handle (`vlc_dlclose`).
pub fn vlc_dlclose(handle: DlHandle) -> VlcResult<i32> {
    vlc_dlclose_with_policy(handle, DlClosePolicy::Normal)
}

/// Unloads a dynamic library handle under an explicit [`DlClosePolicy`].
pub fn vlc_dlclose_with_policy(handle: DlHandle, policy: DlClosePolicy) -> VlcResult<i32> {
    let mut guard = global_registry()
        .lock()
        .map_err(|_| VlcError::Generic("plugin registry mutex poisoned".into()))?;
    guard.close_with_policy(handle, policy)
}

/// Resolves a named symbol from an open dynamic library handle (`vlc_dlsym`).
pub fn vlc_dlsym(handle: DlHandle, name: &str) -> VlcResult<DlSymbol> {
    let guard = global_registry()
        .lock()
        .map_err(|_| VlcError::Generic("plugin registry mutex poisoned".into()))?;
    guard.sym(handle, name)
}

/// Returns and clears the most recent thread-local dynamic loader error (`vlc_dlerror`).
pub fn vlc_dlerror() -> Option<String> {
    LAST_DL_ERROR.with(|slot| slot.borrow_mut().take())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dlopen_flag_resolution_matches_upstream_branches() {
        assert_eq!(resolve_dlopen_flags(true, DlFlagSupport::RtldNow), RTLD_LAZY);
        assert_eq!(resolve_dlopen_flags(false, DlFlagSupport::RtldNow), RTLD_NOW);
        assert_eq!(resolve_dlopen_flags(true, DlFlagSupport::DlLazy), DL_LAZY);
        assert_eq!(resolve_dlopen_flags(false, DlFlagSupport::DlLazy), DL_LAZY);
        assert_eq!(resolve_dlopen_flags(true, DlFlagSupport::None), 0);
        assert_eq!(resolve_dlopen_flags(false, DlFlagSupport::None), 0);
        assert_eq!(vlc_dlopen_flags(true), RTLD_LAZY);
        assert_eq!(vlc_dlopen_flags(false), RTLD_NOW);
    }

    #[test]
    fn registry_open_sym_refcount_and_close_lifecycle() {
        let mut reg = PluginRegistry::new();
        reg.register_library(
            "/usr/lib/vlc/plugins/libdummy_plugin.so",
            [
                DlSymbol::new("vlc_entry__3_0_0f", 0x1000),
                DlSymbol::with_payload("vlc_entry_copyright", 0x1040, "VideoLAN"),
            ],
        );

        let h1 = reg
            .open("/usr/lib/vlc/plugins/libdummy_plugin.so", true)
            .expect("first open");
        let h2 = reg
            .open("/usr/lib/vlc/plugins/libdummy_plugin.so", false)
            .expect("second open increments refcount");
        assert_eq!(h1, h2);
        assert!(!h1.is_null());
        assert_eq!(reg.handle_flags(h1), Some(RTLD_LAZY));
        assert_eq!(reg.handle_is_lazy(h1), Some(true));
        assert!(reg.is_loaded("/usr/lib/vlc/plugins/libdummy_plugin.so"));

        let sym = reg
            .sym(h1, "vlc_entry_copyright")
            .expect("symbol lookup");
        assert_eq!(sym.addr, 0x1040);
        assert_eq!(sym.downcast_ref::<&'static str>(), Some(&"VideoLAN"));

        assert_eq!(reg.close(h1), Ok(0));
        assert!(reg.is_loaded("/usr/lib/vlc/plugins/libdummy_plugin.so"));
        assert_eq!(reg.close(h2), Ok(0));
        assert!(!reg.is_loaded("/usr/lib/vlc/plugins/libdummy_plugin.so"));
        assert!(reg.close(h1).is_err());
    }

    #[test]
    fn dlclose_skips_unload_under_valgrind_and_asan() {
        let mut reg = PluginRegistry::new();
        reg.register_library(
            "/usr/lib/vlc/plugins/libtrace_plugin.so",
            [DlSymbol::new("vlc_entry", 0x2000)],
        );
        let h = reg
            .open("/usr/lib/vlc/plugins/libtrace_plugin.so", false)
            .expect("open");

        assert_eq!(
            reg.close_with_policy(h, DlClosePolicy::RunningOnValgrind),
            Ok(0)
        );
        assert!(reg.is_loaded("/usr/lib/vlc/plugins/libtrace_plugin.so"));

        assert_eq!(
            reg.close_with_policy(h, DlClosePolicy::SanitizeAddress),
            Ok(0)
        );
        assert!(reg.is_loaded("/usr/lib/vlc/plugins/libtrace_plugin.so"));

        assert_eq!(reg.close_with_policy(h, DlClosePolicy::Normal), Ok(0));
        assert!(!reg.is_loaded("/usr/lib/vlc/plugins/libtrace_plugin.so"));
    }

    #[test]
    fn dlerror_clears_on_read_and_global_api_works() {
        let _ = vlc_dlerror();
        assert_eq!(vlc_dlerror(), None);

        let err = vlc_dlopen("/nonexistent/libmissing_plugin.so", true);
        assert!(matches!(err, Err(VlcError::NotFound(_))));
        let msg = vlc_dlerror().expect("error recorded after failed dlopen");
        assert!(msg.contains("libmissing_plugin.so"));
        assert_eq!(vlc_dlerror(), None);

        let path = "/virtual/test_posix_plugin_c.so";
        vlc_register_library(path, [DlSymbol::new("vlc_entry__test", 0xdead_beef)]).unwrap();
        let handle = vlc_dlopen(path, false).unwrap();
        assert_eq!(vlc_dlerror(), None);
        assert_eq!(
            vlc_dlsym(handle, "vlc_entry__test").unwrap().addr,
            0xdead_beef
        );
        assert!(matches!(
            vlc_dlsym(handle, "missing_symbol"),
            Err(VlcError::NotFound(_))
        ));
        assert!(vlc_dlerror().unwrap().contains("missing_symbol"));
        assert_eq!(vlc_dlclose(handle), Ok(0));
    }
}
