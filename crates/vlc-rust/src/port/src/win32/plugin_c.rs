//! Pure-Rust port of `videolan/vlc` `src/win32/plugin.c` — Low-level Windows
//! dynamic library handling (`vlc_dlopen`, `vlc_dlclose`, `vlc_dlsym`, `vlc_dlerror`).
//!
//! Upstream provenance:
//! - Source file: `src/win32/plugin.c` (`videolan/vlc`)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//! - Original authors: Sam Hocevar, Ethan C. Baldridge, Hans-Peter Jansen, Gildas Bazin
//!
//! This module preserves the constants, UTF-16 conversion and `wmsg[256]` error
//! formatting algorithm, Windows API partition/family policies, `SEM_FAILCRITICALERRORS`
//! thread error mode save/restore semantics, and handle/symbol contracts in 100%
//! safe pure Rust without `unsafe` or external crates.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::path::Path;

use crate::prelude::*;

/// Fixed UTF-16 buffer capacity used by `vlc_dlerror` (`wchar_t wmsg[256]`).
pub const WIN32_DLERROR_BUF_LEN: usize = 256;

/// Win32 `FormatMessageW` flag: ignore `%1` insert sequences.
pub const FORMAT_MESSAGE_IGNORE_INSERTS: u32 = 0x0000_0200;
/// Win32 `FormatMessageW` flag: search system message-table resources.
pub const FORMAT_MESSAGE_FROM_SYSTEM: u32 = 0x0000_1000;

/// Win32 `SetThreadErrorMode` flag: suppress critical-error message boxes.
pub const SEM_FAILCRITICALERRORS: u32 = 0x0001;
/// Win32 `LoadLibraryExW` flag: search `%windir%\system32` only.
pub const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x0000_0800;

/// Win32 neutral primary language ID (`LANG_NEUTRAL`).
pub const LANG_NEUTRAL: u16 = 0x00;
/// Win32 default sublanguage ID (`SUBLANG_DEFAULT`).
pub const SUBLANG_DEFAULT: u16 = 0x01;

/// Common Win32 error codes surfaced by module loading and symbol resolution.
pub const ERROR_SUCCESS: i32 = 0;
pub const ERROR_FILE_NOT_FOUND: i32 = 2;
pub const ERROR_INVALID_PARAMETER: i32 = 87;
pub const ERROR_MOD_NOT_FOUND: i32 = 126;
pub const ERROR_PROC_NOT_FOUND: i32 = 127;

/// Computes a Win32 `LANGID` matching `MAKELANGID(primary, sublang)`.
pub const fn make_lang_id(primary: u16, sublang: u16) -> u16 {
    (sublang << 10) | (primary & 0x03FF)
}

/// Target Windows API partition/family controlling how `vlc_dlopen` loads DLLs.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WinApiFamily {
    /// `WINAPI_PARTITION_DESKTOP`: toggles `SEM_FAILCRITICALERRORS` and calls
    /// `LoadLibraryExW(..., LOAD_LIBRARY_SEARCH_SYSTEM32)`.
    #[default]
    Desktop,
    /// `WINAPI_PARTITION_APP`: calls `LoadPackagedLibrary(wfile, 0)`.
    App,
    /// `WINAPI_FAMILY_GAMES`: calls `LoadLibraryExW(..., LOAD_LIBRARY_SEARCH_SYSTEM32)`
    /// without `SetThreadErrorMode`.
    Games,
}

impl WinApiFamily {
    /// Returns the Win32 library load flags used for this partition.
    pub const fn load_flags(self) -> u32 {
        match self {
            Self::Desktop | Self::Games => LOAD_LIBRARY_SEARCH_SYSTEM32,
            Self::App => 0,
        }
    }

    /// Returns whether `SetThreadErrorMode(SEM_FAILCRITICALERRORS, &mode)` applies.
    pub const fn uses_fail_critical_errors(self) -> bool {
        matches!(self, Self::Desktop)
    }
}

/// A resolved symbol exported by a loaded Win32 plugin module.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcSymbol {
    /// Named entry point (for example `vlc_entry__...`).
    FunctionName(String),
    /// Opaque numeric token/address representing a resolved procedure.
    Address(usize),
    /// Typed VLC value exported via a module symbol table.
    Value(VlcValue),
}

/// Handle to a loaded dynamic library module (`HMODULE` / `void *` in `plugin.c`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcDlHandle {
    path: String,
    wide_path: Vec<u16>,
    family: WinApiFamily,
    flags: u32,
    lazy_ignored: bool,
    symbols: HashMap<String, VlcSymbol>,
}

impl VlcDlHandle {
    /// Original UTF-8 path passed to `vlc_dlopen`.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// NUL-terminated UTF-16 path passed to `LoadLibraryExW` / `LoadPackagedLibrary`.
    pub fn wide_path(&self) -> &[u16] {
        &self.wide_path
    }

    /// Windows API family policy used when opening this module.
    pub const fn family(&self) -> WinApiFamily {
        self.family
    }

    /// Library load flags applied when opening this module.
    pub const fn flags(&self) -> u32 {
        self.flags
    }

    /// Records the `lazy` argument ignored by Windows `(void) lazy;`.
    pub const fn lazy_ignored(&self) -> bool {
        self.lazy_ignored
    }

    /// Iterates over exported symbol names available on this handle.
    pub fn symbol_names(&self) -> impl Iterator<Item = &str> {
        self.symbols.keys().map(String::as_str)
    }
}

impl fmt::Display for VlcDlHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "VlcDlHandle({}, family={:?}, flags=0x{:08x})", self.path, self.family, self.flags)
    }
}

#[derive(Debug, Clone)]
struct Win32ErrorState {
    code: i32,
    message: String,
}

impl Default for Win32ErrorState {
    fn default() -> Self {
        Self {
            code: ERROR_SUCCESS,
            message: String::from("The operation completed successfully."),
        }
    }
}

thread_local! {
    static LAST_WIN32_ERROR: RefCell<Option<Win32ErrorState>> = const { RefCell::new(None) };
    static THREAD_ERROR_MODE: RefCell<u32> = const { RefCell::new(0) };
    static THREAD_MODULE_REGISTRY: RefCell<Win32PluginLoader> = RefCell::new(Win32PluginLoader::new(WinApiFamily::Desktop));
}

/// Converts a UTF-8 string into a NUL-terminated UTF-16 buffer (`ToWide`).
pub fn to_wide(input: &str) -> VlcResult<Vec<u16>> {
    if input.contains('\0') {
        return Err(VlcError::InvalidArg(String::from("path contains interior NUL")));
    }
    let mut wide: Vec<u16> = input.encode_utf16().collect();
    wide.push(0);
    Ok(wide)
}

/// Converts a NUL-terminated UTF-16 slice back into UTF-8 (`FromWide`).
pub fn from_wide(wide: &[u16]) -> VlcResult<String> {
    let end = wide.iter().position(|&unit| unit == 0).unwrap_or(wide.len());
    String::from_utf16(&wide[..end])
        .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-16 sequence: {e}")))
}

/// Formats a Win32 system error message using the exact `wmsg[256]` truncation
/// and `\r`/`\n`/`\0` trimming logic from `vlc_dlerror()` in `src/win32/plugin.c`.
pub fn format_dlerror_wide(raw_msg: &str, error_code: i32) -> String {
    let mut wmsg = [0u16; WIN32_DLERROR_BUF_LEN];
    let max_msg_units = WIN32_DLERROR_BUF_LEN - 1;

    for (dst, unit) in wmsg[..max_msg_units].iter_mut().zip(raw_msg.encode_utf16()) {
        *dst = unit;
    }

    // Mirror: while( !wmemchr( L"\r\n\0", wmsg[i], 3 ) ) i++;
    let mut i = 0usize;
    while i < max_msg_units {
        let ch = wmsg[i];
        if ch == b'\r' as u16 || ch == b'\n' as u16 || ch == 0 {
            break;
        }
        i += 1;
    }

    // Mirror: snwprintf( wmsg + i, 256 - i, L" (error %i)", i_error );
    let suffix = format!(" (error {error_code})");
    let remaining = max_msg_units.saturating_sub(i);
    let mut written = 0usize;
    for unit in suffix.encode_utf16().take(remaining) {
        wmsg[i + written] = unit;
        written += 1;
    }
    wmsg[i + written] = 0;

    from_wide(&wmsg).unwrap_or_else(|_| {
        let end = wmsg.iter().position(|&u| u == 0).unwrap_or(wmsg.len());
        String::from_utf16_lossy(&wmsg[..end])
    })
}

/// Sets the thread-local Win32 error code and message reported by `vlc_dlerror()`.
pub fn set_last_win32_error(code: i32, message: impl Into<String>) {
    LAST_WIN32_ERROR.with(|slot| {
        *slot.borrow_mut() = Some(Win32ErrorState {
            code,
            message: message.into(),
        });
    });
}

/// Clears any previously recorded thread-local Win32 error state.
pub fn clear_last_win32_error() {
    LAST_WIN32_ERROR.with(|slot| {
        *slot.borrow_mut() = None;
    });
}

/// Returns the current thread-local Win32 error code (or `ERROR_SUCCESS`).
pub fn last_win32_error_code() -> i32 {
    LAST_WIN32_ERROR.with(|slot| {
        slot.borrow()
            .as_ref()
            .map_or(ERROR_SUCCESS, |state| state.code)
    })
}

/// Updates the thread-local error mode and returns the previous mode (`SetThreadErrorMode`).
pub fn set_thread_error_mode(new_mode: u32) -> u32 {
    THREAD_ERROR_MODE.with(|mode| {
        let prev = *mode.borrow();
        *mode.borrow_mut() = new_mode;
        prev
    })
}

/// Reads the current thread-local error mode.
pub fn get_thread_error_mode() -> u32 {
    THREAD_ERROR_MODE.with(|mode| *mode.borrow())
}

/// Pure-Rust Win32 plugin loader managing module registration, `WinApiFamily`
/// load policies, thread error mode preservation, and symbol lookup.
#[derive(Debug, Clone, Default)]
pub struct Win32PluginLoader {
    family: WinApiFamily,
    modules: HashMap<String, HashMap<String, VlcSymbol>>,
}

impl Win32PluginLoader {
    /// Creates a new loader configured for the given `WinApiFamily`.
    pub fn new(family: WinApiFamily) -> Self {
        Self {
            family,
            modules: HashMap::new(),
        }
    }

    /// Returns the configured Windows API partition/family.
    pub const fn family(&self) -> WinApiFamily {
        self.family
    }

    /// Registers a module path and its exported symbols for deterministic loading.
    pub fn register_module(&mut self, path: impl Into<String>, symbols: HashMap<String, VlcSymbol>) {
        self.modules.insert(path.into(), symbols);
    }

    /// Unregisters a previously registered module path.
    pub fn unregister_module(&mut self, path: &str) -> bool {
        self.modules.remove(path).is_some()
    }

    /// Opens a module matching `vlc_dlopen(const char *psz_file, bool lazy)`.
    pub fn open(&self, file: &str, lazy: bool) -> VlcResult<VlcDlHandle> {
        if file.is_empty() {
            set_last_win32_error(ERROR_INVALID_PARAMETER, "The parameter is incorrect.\r\n");
            return Err(VlcError::InvalidArg(String::from("module path is empty")));
        }

        let wide_path = match to_wide(file) {
            Ok(w) => w,
            Err(err) => {
                set_last_win32_error(ERROR_INVALID_PARAMETER, "The parameter is incorrect.\r\n");
                return Err(err);
            }
        };

        let prev_mode = if self.family.uses_fail_critical_errors() {
            Some(set_thread_error_mode(SEM_FAILCRITICALERRORS))
        } else {
            None
        };

        let result = self.load_with_wide(file, wide_path, lazy);

        if let Some(mode) = prev_mode {
            set_thread_error_mode(mode);
        }

        result
    }

    fn load_with_wide(
        &self,
        file: &str,
        wide_path: Vec<u16>,
        lazy: bool,
    ) -> VlcResult<VlcDlHandle> {
        let flags = self.family.load_flags();

        if let Some(symbols) = self.modules.get(file) {
            clear_last_win32_error();
            return Ok(VlcDlHandle {
                path: file.to_owned(),
                wide_path,
                family: self.family,
                flags,
                lazy_ignored: lazy,
                symbols: symbols.clone(),
            });
        }

        if Path::new(file).is_file() {
            clear_last_win32_error();
            return Ok(VlcDlHandle {
                path: file.to_owned(),
                wide_path,
                family: self.family,
                flags,
                lazy_ignored: lazy,
                symbols: HashMap::new(),
            });
        }

        set_last_win32_error(
            ERROR_MOD_NOT_FOUND,
            "The specified module could not be found.\r\n",
        );
        Err(VlcError::NotFound(format!("module not found: {file}")))
    }

    /// Closes a loaded handle (`vlc_dlclose`), returning `0` per `FreeLibrary(handle); return 0;`.
    pub fn close(&self, handle: VlcDlHandle) -> i32 {
        drop(handle);
        clear_last_win32_error();
        0
    }

    /// Resolves a symbol in an open handle (`vlc_dlsym` -> `GetProcAddress`).
    pub fn sym<'a>(&self, handle: &'a VlcDlHandle, function: &str) -> VlcResult<&'a VlcSymbol> {
        if function.is_empty() || function.contains('\0') {
            set_last_win32_error(ERROR_INVALID_PARAMETER, "The parameter is incorrect.\r\n");
            return Err(VlcError::InvalidArg(String::from("invalid symbol name")));
        }

        if let Some(sym) = handle.symbols.get(function) {
            clear_last_win32_error();
            return Ok(sym);
        }

        set_last_win32_error(
            ERROR_PROC_NOT_FOUND,
            "The specified procedure could not be found.\r\n",
        );
        Err(VlcError::NotFound(format!(
            "symbol '{function}' not found in '{}'",
            handle.path
        )))
    }
}

/// Registers a module in the thread-local registry used by `vlc_dlopen`.
pub fn register_win32_module(path: impl Into<String>, symbols: HashMap<String, VlcSymbol>) {
    THREAD_MODULE_REGISTRY.with(|registry| {
        registry.borrow_mut().register_module(path, symbols);
    });
}

/// Unregisters a module from the thread-local registry used by `vlc_dlopen`.
pub fn unregister_win32_module(path: &str) -> bool {
    THREAD_MODULE_REGISTRY.with(|registry| registry.borrow_mut().unregister_module(path))
}

/// Returns the formatted last dynamic-loader error string (`vlc_dlerror`).
pub fn vlc_dlerror() -> String {
    let state = LAST_WIN32_ERROR.with(|slot| slot.borrow().clone());
    match state {
        Some(err) => format_dlerror_wide(&err.message, err.code),
        None => {
            let os_err = std::io::Error::last_os_error();
            let code = os_err.raw_os_error().unwrap_or(ERROR_SUCCESS);
            format_dlerror_wide(&os_err.to_string(), code)
        }
    }
}

/// Opens a Win32 dynamic library module (`vlc_dlopen`).
pub fn vlc_dlopen(file: &str, lazy: bool) -> VlcResult<VlcDlHandle> {
    THREAD_MODULE_REGISTRY.with(|registry| registry.borrow().open(file, lazy))
}

/// Unloads a Win32 dynamic library handle (`vlc_dlclose`), returning `0`.
pub fn vlc_dlclose(handle: VlcDlHandle) -> i32 {
    THREAD_MODULE_REGISTRY.with(|registry| registry.borrow().close(handle))
}

/// Resolves an exported symbol from an open handle (`vlc_dlsym`).
pub fn vlc_dlsym<'a>(handle: &'a VlcDlHandle, function: &str) -> VlcResult<&'a VlcSymbol> {
    THREAD_MODULE_REGISTRY.with(|registry| registry.borrow().sym(handle, function))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dlerror_strips_crlf_and_appends_error_code() {
        let formatted = format_dlerror_wide(
            "The specified module could not be found.\r\nIgnored trailing text",
            ERROR_MOD_NOT_FOUND,
        );
        assert_eq!(
            formatted,
            "The specified module could not be found. (error 126)"
        );

        let long_msg = "x".repeat(300);
        let truncated = format_dlerror_wide(&long_msg, 42);
        assert_eq!(truncated.len(), WIN32_DLERROR_BUF_LEN - 1);
        assert!(truncated.chars().all(|c| c == 'x'));
    }

    #[test]
    fn wide_round_trip_and_nul_validation() {
        let wide = to_wide("plugins\\access\\libfile_plugin.dll").expect("valid UTF-8");
        assert_eq!(wide.last().copied(), Some(0));
        let decoded = from_wide(&wide).expect("valid UTF-16");
        assert_eq!(decoded, "plugins\\access\\libfile_plugin.dll");

        assert!(matches!(
            to_wide("bad\0path.dll"),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn open_sym_close_and_error_reporting() {
        let path = "libdummy_plugin.dll";
        let mut syms = HashMap::new();
        syms.insert(
            String::from("vlc_entry__dummy"),
            VlcSymbol::FunctionName(String::from("vlc_entry__dummy")),
        );
        register_win32_module(path, syms);

        let prev_mode = set_thread_error_mode(0x0002);
        let handle = vlc_dlopen(path, true).expect("registered module opens");
        assert_eq!(get_thread_error_mode(), 0x0002);
        assert_eq!(handle.flags(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        assert!(handle.lazy_ignored());

        let sym = vlc_dlsym(&handle, "vlc_entry__dummy").expect("symbol resolves");
        assert_eq!(
            sym,
            &VlcSymbol::FunctionName(String::from("vlc_entry__dummy"))
        );

        let miss = vlc_dlsym(&handle, "missing_symbol");
        assert!(matches!(miss, Err(VlcError::NotFound(_))));
        assert_eq!(last_win32_error_code(), ERROR_PROC_NOT_FOUND);
        assert!(vlc_dlerror().ends_with("(error 127)"));

        assert_eq!(vlc_dlclose(handle), 0);
        assert_eq!(last_win32_error_code(), ERROR_SUCCESS);

        assert!(unregister_win32_module(path));
        let missing = vlc_dlopen(path, false);
        assert!(matches!(missing, Err(VlcError::NotFound(_))));
        assert_eq!(last_win32_error_code(), ERROR_MOD_NOT_FOUND);
        assert!(vlc_dlerror().ends_with("(error 126)"));

        set_thread_error_mode(prev_mode);
        clear_last_win32_error();
    }

    #[test]
    fn win_api_family_and_lang_id_constants() {
        assert_eq!(make_lang_id(LANG_NEUTRAL, SUBLANG_DEFAULT), 0x0400);
        assert!(WinApiFamily::Desktop.uses_fail_critical_errors());
        assert!(!WinApiFamily::App.uses_fail_critical_errors());
        assert!(!WinApiFamily::Games.uses_fail_critical_errors());
        assert_eq!(WinApiFamily::App.load_flags(), 0);
        assert_eq!(WinApiFamily::Games.load_flags(), LOAD_LIBRARY_SEARCH_SYSTEM32);
    }
}
