//! Pure-Rust port of `videolan/vlc` `src/os2/plugin.c` — Low-level dynamic library handling.
//!
//! Upstream provenance:
//! - File: `src/os2/plugin.c`
//! - Copyright (C) 2001-2007 VLC authors and VideoLAN
//! - Copyright (C) 2012 KO Myung-Hun
//! - Authors: Sam Hocevar, Ethan C. Baldridge, Hans-Peter Jansen, Gildas Bazin, KO Myung-Hun
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;

use crate::prelude::*;

/// Lazy symbol binding flag (`RTLD_LAZY`).
pub const RTLD_LAZY: i32 = 0x0001;

/// Immediate symbol binding flag (`RTLD_NOW`).
pub const RTLD_NOW: i32 = 0x0002;

/// Leading underscore prepended to C symbol names by the OS/2 `a.out`/EMX ABI.
pub const OS2_SYMBOL_PREFIX: char = '_';

/// Binding mode passed to `vlc_dlopen`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DlOpenMode {
    Lazy,
    Now,
}

impl DlOpenMode {
    /// Converts a boolean `lazy` flag into [`DlOpenMode`].
    pub const fn from_lazy(lazy: bool) -> Self {
        if lazy { Self::Lazy } else { Self::Now }
    }

    /// Converts the mode into its POSIX/OS/2 `dlopen` integer flag.
    pub const fn to_flags(self) -> i32 {
        match self {
            Self::Lazy => RTLD_LAZY,
            Self::Now => RTLD_NOW,
        }
    }
}

/// Converts a UTF-8 path string to a locale-compatible string (`ToLocaleDup`).
///
/// Rejects empty strings and strings containing interior NUL characters.
pub fn to_locale_dup(utf8_path: &str) -> VlcResult<String> {
    if utf8_path.is_empty() {
        return Err(VlcError::InvalidArg("library path must not be empty".to_string()));
    }
    if utf8_path.contains('\0') {
        return Err(VlcError::InvalidArg(
            "library path contains interior NUL byte".to_string(),
        ));
    }
    Ok(utf8_path.to_string())
}

/// Converts a locale-encoded byte slice up to the first NUL byte into UTF-8 (`FromLocaleDup`).
pub fn from_locale_dup(locale_bytes: &[u8]) -> String {
    let end = locale_bytes
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(locale_bytes.len());
    String::from_utf8_lossy(&locale_bytes[..end]).into_owned()
}

/// Prepends the OS/2 leading underscore (`_`) to a C symbol name, matching `vlc_dlsym`.
pub fn os2_mangle_symbol(function_name: &str) -> VlcResult<String> {
    if function_name.contains('\0') {
        return Err(VlcError::InvalidArg(
            "symbol name contains interior NUL byte".to_string(),
        ));
    }
    let mut mangled = String::with_capacity(function_name.len() + 1);
    mangled.push(OS2_SYMBOL_PREFIX);
    mangled.push_str(function_name);
    Ok(mangled)
}

/// Resolved dynamic symbol returned by [`vlc_dlsym`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcDlSymbol {
    /// OS/2 mangled symbol name (with leading `_`).
    pub name: String,
    /// Opaque symbol identifier/address within the module.
    pub address: usize,
}

/// Handle to an opened OS/2 dynamic library module returned by [`vlc_dlopen`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcDlHandle {
    id: u64,
    path: String,
    flags: i32,
    lazy: bool,
    symbols: HashMap<String, usize>,
}

impl VlcDlHandle {
    /// Returns the unique handle identifier.
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Returns the locale-converted library path.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Returns the integer `dlopen` flags (`RTLD_LAZY` or `RTLD_NOW`).
    pub const fn flags(&self) -> i32 {
        self.flags
    }

    /// Returns whether the module was opened with lazy symbol binding.
    pub const fn is_lazy(&self) -> bool {
        self.lazy
    }

    /// Returns the number of exported symbols tracked for this handle.
    pub fn symbol_count(&self) -> usize {
        self.symbols.len()
    }

    /// Looks up a symbol using its already-mangled OS/2 name (e.g. `_vlc_entry`).
    pub fn lookup_mangled(&self, mangled_name: &str) -> Option<usize> {
        self.symbols.get(mangled_name).copied()
    }
}

/// Stateful pure-Rust OS/2 dynamic library loader mirroring `dlopen`/`dlclose`/`dlsym`/`dlerror`.
#[derive(Debug, Default)]
pub struct Os2PluginLoader {
    next_id: u64,
    registered_modules: HashMap<String, HashMap<String, usize>>,
    open_handles: HashMap<u64, VlcDlHandle>,
    last_error: Option<String>,
}

impl Os2PluginLoader {
    /// Creates a new empty OS/2 plugin loader.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a module whose exported symbol names are already OS/2-mangled (e.g. `_foo`).
    pub fn register_module(
        &mut self,
        path: impl Into<String>,
        mangled_symbols: impl IntoIterator<Item = (String, usize)>,
    ) {
        let table: HashMap<String, usize> = mangled_symbols.into_iter().collect();
        self.registered_modules.insert(path.into(), table);
    }

    /// Registers a module using unmangled C symbol names, prepending `_` per OS/2 ABI rules.
    pub fn register_c_module(
        &mut self,
        path: impl Into<String>,
        c_symbols: impl IntoIterator<Item = (String, usize)>,
    ) -> VlcResult<()> {
        let mut table = HashMap::new();
        for (name, addr) in c_symbols {
            let mangled = os2_mangle_symbol(&name)?;
            table.insert(mangled, addr);
        }
        self.registered_modules.insert(path.into(), table);
        Ok(())
    }

    /// Opens a dynamic library (`vlc_dlopen`).
    pub fn vlc_dlopen(&mut self, file: &str, lazy: bool) -> VlcResult<VlcDlHandle> {
        let flags = DlOpenMode::from_lazy(lazy).to_flags();
        let locale_path = match to_locale_dup(file) {
            Ok(p) => p,
            Err(err) => {
                self.last_error = Some(err.to_string());
                return Err(err);
            }
        };

        let symbols = if let Some(table) = self.registered_modules.get(&locale_path) {
            table.clone()
        } else if Path::new(&locale_path).is_file() {
            HashMap::new()
        } else {
            let msg = format!("unable to open dynamic library '{locale_path}'");
            self.last_error = Some(msg.clone());
            return Err(VlcError::NotFound(msg));
        };

        self.next_id = self.next_id.saturating_add(1);
        let handle = VlcDlHandle {
            id: self.next_id,
            path: locale_path,
            flags,
            lazy,
            symbols,
        };
        self.open_handles.insert(handle.id, handle.clone());
        self.last_error = None;
        Ok(handle)
    }

    /// Closes an opened dynamic library handle (`vlc_dlclose`).
    pub fn vlc_dlclose(&mut self, handle: &VlcDlHandle) -> VlcResult<()> {
        if self.open_handles.remove(&handle.id).is_some() {
            self.last_error = None;
            Ok(())
        } else {
            self.last_error = Some(format!("invalid or closed handle {}", handle.id));
            Err(VlcError::NoObj)
        }
    }

    /// Resolves a C symbol from an open dynamic library handle (`vlc_dlsym`).
    ///
    /// Prepends `'_'` to `function` before querying the module's symbol table,
    /// matching `src/os2/plugin.c`.
    pub fn vlc_dlsym(&mut self, handle: &VlcDlHandle, function: &str) -> VlcResult<VlcDlSymbol> {
        let mangled = match os2_mangle_symbol(function) {
            Ok(name) => name,
            Err(err) => {
                self.last_error = Some(err.to_string());
                return Err(err);
            }
        };

        let Some(open_handle) = self.open_handles.get(&handle.id) else {
            self.last_error = Some(format!("invalid or closed handle {}", handle.id));
            return Err(VlcError::NoObj);
        };

        if let Some(address) = open_handle.lookup_mangled(&mangled) {
            self.last_error = None;
            Ok(VlcDlSymbol {
                name: mangled,
                address,
            })
        } else {
            let msg = format!(
                "symbol '{mangled}' not found in '{}'",
                open_handle.path()
            );
            self.last_error = Some(msg.clone());
            Err(VlcError::NotFound(msg))
        }
    }

    /// Returns and clears the most recent dynamic-loader error message (`vlc_dlerror`).
    pub fn vlc_dlerror(&mut self) -> Option<String> {
        self.last_error
            .take()
            .map(|errmsg| from_locale_dup(errmsg.as_bytes()))
    }

    /// Returns the number of currently open handles tracked by this loader.
    pub fn open_handle_count(&self) -> usize {
        self.open_handles.len()
    }
}

thread_local! {
    static OS2_LOADER: RefCell<Os2PluginLoader> = RefCell::new(Os2PluginLoader::new());
}

/// Registers an unmangled C module in the current thread's OS/2 plugin loader.
pub fn register_os2_c_module(
    path: impl Into<String>,
    c_symbols: impl IntoIterator<Item = (String, usize)>,
) -> VlcResult<()> {
    OS2_LOADER.with(|loader| loader.borrow_mut().register_c_module(path, c_symbols))
}

/// Thread-local wrapper for `vlc_dlopen` matching `src/os2/plugin.c`.
pub fn vlc_dlopen(file: &str, lazy: bool) -> VlcResult<VlcDlHandle> {
    OS2_LOADER.with(|loader| loader.borrow_mut().vlc_dlopen(file, lazy))
}

/// Thread-local wrapper for `vlc_dlclose` matching `src/os2/plugin.c`.
pub fn vlc_dlclose(handle: &VlcDlHandle) -> VlcResult<()> {
    OS2_LOADER.with(|loader| loader.borrow_mut().vlc_dlclose(handle))
}

/// Thread-local wrapper for `vlc_dlsym` matching `src/os2/plugin.c`.
pub fn vlc_dlsym(handle: &VlcDlHandle, function: &str) -> VlcResult<VlcDlSymbol> {
    OS2_LOADER.with(|loader| loader.borrow_mut().vlc_dlsym(handle, function))
}

/// Thread-local wrapper for `vlc_dlerror` matching `src/os2/plugin.c`.
pub fn vlc_dlerror() -> Option<String> {
    OS2_LOADER.with(|loader| loader.borrow_mut().vlc_dlerror())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dlopen_flags_and_locale_conversion() {
        assert_eq!(DlOpenMode::from_lazy(true), DlOpenMode::Lazy);
        assert_eq!(DlOpenMode::from_lazy(false), DlOpenMode::Now);
        assert_eq!(DlOpenMode::Lazy.to_flags(), RTLD_LAZY);
        assert_eq!(DlOpenMode::Now.to_flags(), RTLD_NOW);

        assert_eq!(
            to_locale_dup("modules/codec.dll").unwrap(),
            "modules/codec.dll"
        );
        assert!(matches!(to_locale_dup(""), Err(VlcError::InvalidArg(_))));
        assert!(matches!(
            to_locale_dup("bad\0path.dll"),
            Err(VlcError::InvalidArg(_))
        ));

        assert_eq!(from_locale_dup(b"dlopen failed\0extra"), "dlopen failed");
        assert_eq!(from_locale_dup(&[0xff, b'e', b'r', b'r']), "\u{fffd}err");
    }

    #[test]
    fn test_os2_symbol_mangling() {
        assert_eq!(os2_mangle_symbol("vlc_entry").unwrap(), "_vlc_entry");
        assert_eq!(os2_mangle_symbol("").unwrap(), "_");
        assert!(matches!(
            os2_mangle_symbol("bad\0sym"),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn test_loader_dlopen_dlsym_dlclose_roundtrip() {
        let mut loader = Os2PluginLoader::new();
        loader
            .register_c_module(
                "os2/libdummy_plugin.dll",
                [("vlc_entry__3_0_0".to_string(), 0x1000)],
            )
            .unwrap();

        let lazy_handle = loader.vlc_dlopen("os2/libdummy_plugin.dll", true).unwrap();
        assert_eq!(lazy_handle.flags(), RTLD_LAZY);
        assert!(lazy_handle.is_lazy());
        assert_eq!(lazy_handle.symbol_count(), 1);
        assert_eq!(loader.open_handle_count(), 1);

        let sym = loader.vlc_dlsym(&lazy_handle, "vlc_entry__3_0_0").unwrap();
        assert_eq!(sym.name, "_vlc_entry__3_0_0");
        assert_eq!(sym.address, 0x1000);
        assert_eq!(loader.vlc_dlerror(), None);

        let missing = loader.vlc_dlsym(&lazy_handle, "missing_symbol");
        assert!(matches!(missing, Err(VlcError::NotFound(_))));
        let err_msg = loader.vlc_dlerror().expect("dlerror should be set");
        assert!(err_msg.contains("_missing_symbol"));
        assert_eq!(loader.vlc_dlerror(), None);

        loader.vlc_dlclose(&lazy_handle).unwrap();
        assert_eq!(loader.open_handle_count(), 0);

        assert!(matches!(
            loader.vlc_dlsym(&lazy_handle, "vlc_entry__3_0_0"),
            Err(VlcError::NoObj)
        ));
        assert!(matches!(loader.vlc_dlclose(&lazy_handle), Err(VlcError::NoObj)));
    }

    #[test]
    fn test_thread_local_api_and_dlerror_clear_on_read() {
        let missing = vlc_dlopen("does_not_exist.dll", false);
        assert!(matches!(missing, Err(VlcError::NotFound(_))));
        let err = vlc_dlerror().expect("expected error message");
        assert!(err.contains("does_not_exist.dll"));
        assert_eq!(vlc_dlerror(), None);

        register_os2_c_module(
            "os2/libtest_plugin.dll",
            [("vlc_entry_license__3_0_0".to_string(), 0x2000)],
        )
        .unwrap();

        let handle = vlc_dlopen("os2/libtest_plugin.dll", false).unwrap();
        assert_eq!(handle.flags(), RTLD_NOW);
        assert!(!handle.is_lazy());
        assert_eq!(handle.path(), "os2/libtest_plugin.dll");

        let sym = vlc_dlsym(&handle, "vlc_entry_license__3_0_0").unwrap();
        assert_eq!(sym.name, "_vlc_entry_license__3_0_0");
        assert_eq!(sym.address, 0x2000);

        vlc_dlclose(&handle).unwrap();
        assert_eq!(vlc_dlerror(), None);
    }
}
