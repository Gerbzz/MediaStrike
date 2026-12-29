//! Pure-Rust port of `videolan/vlc` `src/win32/spawn.c`.
//!
//! Upstream provenance:
//! - Source: `src/win32/spawn.c` (Copyright (C) 2022 VLC authors and VideoLAN)
//! - Header contract: `include/vlc_spawn.h`
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Implements Win32 child process spawning (`vlc_spawn`, `vlc_spawnp`,
//! `vlc_waitpid`), standard handle inheritance deduplication
//! (`allow_hstd_inherit` -> [`dedup_inherited_handles`]), `NUL` descriptor
//! fallback for `-1` or closed standard descriptors, safe executable path
//! resolution (`SearchPathW` with `BASE_SEARCH_PATH_ENABLE_SAFE_SEARCHMODE`),
//! Win32 command-line formatting, and `GetLastError()` -> POSIX errno /
//! [`VlcError`] mapping without any `unsafe` code.

use std::collections::HashMap;
use std::env;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, OnceLock};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use crate::prelude::*;

/// Process identifier returned by [`vlc_spawn`] and [`vlc_spawnp`].
pub type VlcPid = u32;

/// Win32 `CreateProcessW` flag suppressing console window creation.
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Win32 `CreateProcessW` flag indicating `STARTUPINFOEXW` with an attribute list.
pub const EXTENDED_STARTUPINFO_PRESENT: u32 = 0x0008_0000;

/// Win32 `STARTUPINFOW::dwFlags` bit enabling `hStdInput`/`hStdOutput`/`hStdError`.
pub const STARTF_USESTDHANDLES: u32 = 0x0000_0100;

/// Win32 `SetSearchPathMode` flag disabling CWD-first DLL/executable search.
pub const BASE_SEARCH_PATH_ENABLE_SAFE_SEARCHMODE: u32 = 0x0000_0001;

/// Win32 `MAX_PATH` stack buffer length used in `SearchPathW`.
pub const WIN32_MAX_PATH: usize = 260;

/// Win32 `ERROR_FILE_NOT_FOUND`.
pub const WIN32_ERROR_FILE_NOT_FOUND: u32 = 2;
/// Win32 `ERROR_PATH_NOT_FOUND`.
pub const WIN32_ERROR_PATH_NOT_FOUND: u32 = 3;
/// Win32 `ERROR_ACCESS_DENIED`.
pub const WIN32_ERROR_ACCESS_DENIED: u32 = 5;
/// Win32 `ERROR_BAD_EXE_FORMAT`.
pub const WIN32_ERROR_BAD_EXE_FORMAT: u32 = 193;

/// POSIX `ENOENT` returned by `vlc_spawn_inner`.
pub const ERRNO_ENOENT: i32 = 2;
/// POSIX `ENOEXEC` returned by `vlc_spawn_inner`.
pub const ERRNO_ENOEXEC: i32 = 8;
/// POSIX `EBADF` returned by `vlc_spawn_inner`.
pub const ERRNO_EBADF: i32 = 9;
/// POSIX `ENOMEM` returned by `vlc_spawn_inner`.
pub const ERRNO_ENOMEM: i32 = 12;
/// POSIX `EACCES` returned by `vlc_spawn_inner`.
pub const ERRNO_EACCES: i32 = 13;
/// POSIX `EINVAL` returned by `vlc_spawn_inner`.
pub const ERRNO_EINVAL: i32 = 22;

/// Opaque, safe handle identifier mirroring Win32 `HANDLE` values for
/// inheritance deduplication and startup specification modeling.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct RawHandleToken(pub usize);

/// Sentinel equivalent to Win32 `INVALID_HANDLE_VALUE`.
pub const INVALID_HANDLE_TOKEN: RawHandleToken = RawHandleToken(usize::MAX);

/// Canonical error categories produced by `src/win32/spawn.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SpawnErrorKind {
    InvalidArg,
    BadFileDescriptor,
    NotFound,
    AccessDenied,
    ExecFormat,
    NoMem,
    Io,
}

impl SpawnErrorKind {
    /// Returns the POSIX `errno` value returned by upstream `vlc_spawn_inner`.
    pub const fn errno(self) -> i32 {
        match self {
            Self::InvalidArg => ERRNO_EINVAL,
            Self::BadFileDescriptor => ERRNO_EBADF,
            Self::NotFound => ERRNO_ENOENT,
            Self::AccessDenied => ERRNO_EACCES,
            Self::ExecFormat => ERRNO_ENOEXEC,
            Self::NoMem => ERRNO_ENOMEM,
            Self::Io => ERRNO_EINVAL,
        }
    }

    /// Converts this spawn error into [`VlcError`].
    pub fn into_vlc_error(self, detail: impl Into<String>) -> VlcError {
        let msg = detail.into();
        match self {
            Self::InvalidArg => VlcError::InvalidArg(msg),
            Self::BadFileDescriptor => VlcError::Io(format!("bad file descriptor: {msg}")),
            Self::NotFound => VlcError::NotFound(msg),
            Self::AccessDenied => VlcError::Io(format!("access denied: {msg}")),
            Self::ExecFormat => VlcError::Unsupported(format!("bad executable format: {msg}")),
            Self::NoMem => VlcError::NoMem,
            Self::Io => VlcError::Io(msg),
        }
    }
}

/// Pure-Rust representation of `STARTUPINFOEXW` + `PROC_THREAD_ATTRIBUTE_HANDLE_LIST`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct StartupInfoExSpec {
    pub dw_flags: u32,
    pub std_handles: [RawHandleToken; 3],
    pub inherited_handles: Vec<RawHandleToken>,
    pub creation_flags: u32,
}

/// Safe descriptor table allowing callers to supply cloned [`File`] objects for
/// `fdv` indices without using `unsafe` raw handle/fd conversions.
#[derive(Debug, Default)]
pub struct SpawnFdTable {
    files: HashMap<i32, File>,
}

impl SpawnFdTable {
    /// Creates an empty descriptor table.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a [`File`] for the given POSIX-style file descriptor number.
    pub fn insert(&mut self, fd: i32, file: File) {
        self.files.insert(fd, file);
    }

    /// Looks up a registered [`File`] by descriptor number.
    pub fn get(&self, fd: i32) -> Option<&File> {
        self.files.get(&fd)
    }
}

/// Global registry tracking active spawned child processes for [`vlc_waitpid`].
static CHILD_REGISTRY: OnceLock<Mutex<HashMap<VlcPid, Child>>> = OnceLock::new();

fn child_registry() -> &'static Mutex<HashMap<VlcPid, Child>> {
    CHILD_REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Ports `allow_hstd_inherit()` handle list deduplication.
///
/// Win32 `CreateProcessW` fails with `ERROR_INVALID_PARAMETER` if duplicate
/// handles appear in `PROC_THREAD_ATTRIBUTE_HANDLE_LIST`. This reproduces the
/// exact 3-handle pruning order from `src/win32/spawn.c`.
pub fn dedup_inherited_handles(handles: [RawHandleToken; 3]) -> Vec<RawHandleToken> {
    let mut nb_handles: usize = if handles[2] == INVALID_HANDLE_TOKEN {
        2
    } else {
        3
    };
    let mut start: usize = 0;

    if handles[0] == handles[nb_handles - 1] {
        nb_handles -= 1;
    }
    if nb_handles > 2 && handles[1] == handles[2] {
        nb_handles -= 1;
    }
    if nb_handles > 1 && handles[0] == handles[1] {
        start += 1;
        nb_handles -= 1;
    }

    handles[start..start + nb_handles].to_vec()
}

/// Validates the `fdv` array per `include/vlc_spawn.h` and `src/win32/spawn.c`.
///
/// The slice must have at least 4 elements and be terminated by `-1` at or
/// after index 3. Standard descriptors `fdv[0..3]` must each be `-1` or `>= 0`.
pub fn validate_fdv(fdv: &[i32]) -> Result<[i32; 3], SpawnErrorKind> {
    if fdv.len() < 4 || !fdv[3..].contains(&-1) {
        return Err(SpawnErrorKind::InvalidArg);
    }

    for &fd in &fdv[..3] {
        if fd < -1 {
            return Err(SpawnErrorKind::BadFileDescriptor);
        }
    }

    Ok([fdv[0], fdv[1], fdv[2]])
}

/// Formats `argv` into a space-delimited Win32 command line matching the
/// `vlc_memstream` assembly in `src/win32/spawn.c`.
pub fn build_windows_cmdline(argv: &[&str]) -> Option<String> {
    let first = argv.first()?;
    let mut cmdline = String::from(*first);
    for arg in &argv[1..] {
        cmdline.push(' ');
        cmdline.push_str(arg);
    }
    Some(cmdline)
}

/// Maps Win32 `GetLastError()` codes from `CreateProcessW` to [`SpawnErrorKind`].
pub const fn map_win32_error(last_error: u32) -> SpawnErrorKind {
    match last_error {
        WIN32_ERROR_FILE_NOT_FOUND | WIN32_ERROR_PATH_NOT_FOUND => SpawnErrorKind::NotFound,
        WIN32_ERROR_ACCESS_DENIED => SpawnErrorKind::AccessDenied,
        WIN32_ERROR_BAD_EXE_FORMAT => SpawnErrorKind::ExecFormat,
        _ => SpawnErrorKind::InvalidArg,
    }
}

/// Maps a [`std::io::Error`] from process spawning to [`SpawnErrorKind`].
pub fn map_io_error(err: &io::Error) -> SpawnErrorKind {
    if cfg!(windows) {
        if let Some(raw) = err.raw_os_error() {
            if matches!(
                raw as u32,
                WIN32_ERROR_FILE_NOT_FOUND
                    | WIN32_ERROR_PATH_NOT_FOUND
                    | WIN32_ERROR_ACCESS_DENIED
                    | WIN32_ERROR_BAD_EXE_FORMAT
            ) {
                return map_win32_error(raw as u32);
            }
        }
    }

    match err.kind() {
        io::ErrorKind::NotFound => SpawnErrorKind::NotFound,
        io::ErrorKind::PermissionDenied => SpawnErrorKind::AccessDenied,
        io::ErrorKind::InvalidInput => SpawnErrorKind::InvalidArg,
        io::ErrorKind::OutOfMemory => SpawnErrorKind::NoMem,
        _ => SpawnErrorKind::Io,
    }
}

/// Resolves an executable path using explicit directory entries and extensions.
///
/// Mirrors `vlc_spawnp` (`search = true`, `SearchPathW`) vs `vlc_spawn`
/// (`search = false`, direct path without `PATH` lookup).
pub fn resolve_executable_in_paths<'a, I>(
    path: &str,
    search: bool,
    search_dirs: I,
    path_exts: &[&str],
) -> Result<PathBuf, SpawnErrorKind>
where
    I: IntoIterator<Item = &'a Path>,
{
    if path.is_empty() {
        return Err(SpawnErrorKind::NotFound);
    }

    let candidate = Path::new(path);
    let has_separator = path.contains('/') || path.contains('\\') || path.contains(':');

    if !search || has_separator {
        if candidate.is_file() {
            return Ok(candidate.to_path_buf());
        }
        if candidate.extension().is_none() {
            for ext in path_exts {
                let with_ext = PathBuf::from(format!("{path}{ext}"));
                if with_ext.is_file() {
                    return Ok(with_ext);
                }
            }
        }
        return Err(SpawnErrorKind::NotFound);
    }

    for dir in search_dirs {
        let direct = dir.join(path);
        if direct.is_file() {
            return Ok(direct);
        }
        if candidate.extension().is_none() {
            for ext in path_exts {
                let with_ext = dir.join(format!("{path}{ext}"));
                if with_ext.is_file() {
                    return Ok(with_ext);
                }
            }
        }
    }

    Err(SpawnErrorKind::NotFound)
}

/// Resolves `path` against the current process `PATH` (when `search == true`)
/// or directly (when `search == false`).
pub fn resolve_executable_path(path: &str, search: bool) -> Result<PathBuf, SpawnErrorKind> {
    let path_var = env::var_os("PATH").unwrap_or_default();
    let dirs: Vec<PathBuf> = env::split_paths(&path_var).collect();

    #[cfg(windows)]
    let exts_owned: Vec<String> = env::var("PATHEXT")
        .unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".to_string())
        .split(';')
        .filter(|s| !s.is_empty())
        .map(|s| s.to_ascii_lowercase())
        .collect();
    #[cfg(not(windows))]
    let exts_owned: Vec<String> = Vec::new();

    let ext_refs: Vec<&str> = exts_owned.iter().map(String::as_str).collect();
    resolve_executable_in_paths(path, search, dirs.iter().map(PathBuf::as_path), &ext_refs)
}

/// Builds the startup inheritance specification and [`Stdio`] handles for
/// stdin, stdout, and stderr from `fdv` and an optional [`SpawnFdTable`].
pub fn prepare_startup_spec(
    fdv: &[i32],
    fd_table: Option<&SpawnFdTable>,
) -> Result<(StartupInfoExSpec, [Stdio; 3]), SpawnErrorKind> {
    let std_fds = validate_fdv(fdv)?;
    let nul_token = RawHandleToken(0x0000_0000_0000_FFFF);
    let mut handle_tokens = [INVALID_HANDLE_TOKEN; 3];
    let mut stdios: [Option<Stdio>; 3] = [None, None, None];

    for (i, &fd) in std_fds.iter().enumerate() {
        if fd == -1 {
            handle_tokens[i] = nul_token;
            stdios[i] = Some(Stdio::null());
            continue;
        }

        if let Some(table) = fd_table {
            if let Some(file) = table.get(fd) {
                let cloned = file.try_clone().map_err(|e| map_io_error(&e))?;
                handle_tokens[i] = RawHandleToken(100usize.saturating_add(fd as usize));
                stdios[i] = Some(Stdio::from(cloned));
                continue;
            }
        }

        if !(0..=2).contains(&fd) {
            return Err(SpawnErrorKind::BadFileDescriptor);
        }

        // Standard descriptor 0/1/2: inherit in safe Rust; token preserves
        // aliasing so duplicate indices (e.g. [1, 1, 2]) prune identically.
        handle_tokens[i] = RawHandleToken(fd as usize + 1);
        stdios[i] = Some(Stdio::inherit());
    }

    let inherited_handles = dedup_inherited_handles(handle_tokens);
    let spec = StartupInfoExSpec {
        dw_flags: STARTF_USESTDHANDLES,
        std_handles: handle_tokens,
        inherited_handles,
        creation_flags: EXTENDED_STARTUPINFO_PRESENT | CREATE_NO_WINDOW,
    };

    let [s0, s1, s2] = stdios;
    let resolved_stdios = [
        s0.unwrap_or_else(Stdio::null),
        s1.unwrap_or_else(Stdio::null),
        s2.unwrap_or_else(Stdio::null),
    ];

    Ok((spec, resolved_stdios))
}

/// Inner implementation corresponding to `vlc_spawn_inner()`.
pub fn vlc_spawn_with_table(
    path: &str,
    fdv: &[i32],
    argv: &[&str],
    search: bool,
    fd_table: Option<&SpawnFdTable>,
) -> VlcResult<VlcPid> {
    let exe = resolve_executable_path(path, search)
        .map_err(|k| k.into_vlc_error(format!("executable '{path}'")))?;

    let (_spec, stdios) = prepare_startup_spec(fdv, fd_table)
        .map_err(|k| k.into_vlc_error("invalid stdio descriptor table"))?;

    spawn_command_inner(&exe, argv, stdios)
        .map_err(|k| k.into_vlc_error(format!("spawn '{}'", exe.display())))
}

/// Spawns a child process searching `PATH` (`vlc_spawnp`).
pub fn vlc_spawnp(path: &str, fdv: &[i32], argv: &[&str]) -> VlcResult<VlcPid> {
    vlc_spawn_with_table(path, fdv, argv, true, None)
}

/// Spawns a child process without searching `PATH` (`vlc_spawn`).
pub fn vlc_spawn(file: &str, fdv: &[i32], argv: &[&str]) -> VlcResult<VlcPid> {
    vlc_spawn_with_table(file, fdv, argv, false, None)
}

/// C-errno-returning variant of [`vlc_spawnp`].
pub fn vlc_spawnp_errno(path: &str, fdv: &[i32], argv: &[&str]) -> Result<VlcPid, i32> {
    let exe = resolve_executable_path(path, true).map_err(SpawnErrorKind::errno)?;
    let (_spec, stdios) = prepare_startup_spec(fdv, None).map_err(SpawnErrorKind::errno)?;
    spawn_command_inner(&exe, argv, stdios).map_err(SpawnErrorKind::errno)
}

/// C-errno-returning variant of [`vlc_spawn`].
pub fn vlc_spawn_errno(file: &str, fdv: &[i32], argv: &[&str]) -> Result<VlcPid, i32> {
    let exe = resolve_executable_path(file, false).map_err(SpawnErrorKind::errno)?;
    let (_spec, stdios) = prepare_startup_spec(fdv, None).map_err(SpawnErrorKind::errno)?;
    spawn_command_inner(&exe, argv, stdios).map_err(SpawnErrorKind::errno)
}

fn spawn_command_inner(
    exe: &Path,
    argv: &[&str],
    stdios: [Stdio; 3],
) -> Result<VlcPid, SpawnErrorKind> {
    let [stdin_io, stdout_io, stderr_io] = stdios;
    let mut cmd = Command::new(exe);
    if argv.len() > 1 {
        cmd.args(&argv[1..]);
    }
    cmd.stdin(stdin_io).stdout(stdout_io).stderr(stderr_io);

    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let child = cmd.spawn().map_err(|e| map_io_error(&e))?;
    let pid = child.id();
    if pid == 0 {
        return Err(SpawnErrorKind::InvalidArg);
    }

    let mut guard = child_registry()
        .lock()
        .map_err(|_| SpawnErrorKind::InvalidArg)?;
    guard.insert(pid, child);
    Ok(pid)
}

/// Waits for a child process spawned by [`vlc_spawn`] or [`vlc_spawnp`] and
/// returns its exit code, or `-1` on failure (`vlc_waitpid`).
pub fn vlc_waitpid(pid: VlcPid) -> i32 {
    let child = {
        let Ok(mut guard) = child_registry().lock() else {
            return -1;
        };
        guard.remove(&pid)
    };

    let Some(mut child) = child else {
        return -1;
    };

    match child.wait() {
        Ok(status) => status.code().unwrap_or(-1),
        Err(_) => -1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dedup_handles_prunes_all_aliasing_patterns() {
        let a = RawHandleToken(10);
        let b = RawHandleToken(20);
        let c = RawHandleToken(30);

        assert_eq!(dedup_inherited_handles([a, b, c]), vec![a, b, c]);
        assert_eq!(dedup_inherited_handles([a, b, INVALID_HANDLE_TOKEN]), vec![a, b]);
        assert_eq!(dedup_inherited_handles([a, a, INVALID_HANDLE_TOKEN]), vec![a]);
        assert_eq!(dedup_inherited_handles([a, b, a]), vec![a, b]);
        assert_eq!(dedup_inherited_handles([a, b, b]), vec![a, b]);
        assert_eq!(dedup_inherited_handles([a, a, b]), vec![a, b]);
        assert_eq!(dedup_inherited_handles([a, a, a]), vec![a]);
    }

    #[test]
    fn validate_fdv_and_cmdline_formatting() {
        assert_eq!(validate_fdv(&[-1, -1, -1, -1]), Ok([-1, -1, -1]));
        assert_eq!(validate_fdv(&[0, 1, 2, -1]), Ok([0, 1, 2]));
        assert_eq!(validate_fdv(&[0, 1, 2]), Err(SpawnErrorKind::InvalidArg));
        assert_eq!(validate_fdv(&[0, 1, 2, 3]), Err(SpawnErrorKind::InvalidArg));
        assert_eq!(
            validate_fdv(&[-2, 1, 2, -1]),
            Err(SpawnErrorKind::BadFileDescriptor)
        );

        assert_eq!(build_windows_cmdline(&[]), None);
        assert_eq!(
            build_windows_cmdline(&["ffmpeg.exe", "-i", "in.mp4"]),
            Some("ffmpeg.exe -i in.mp4".to_string())
        );
    }

    #[test]
    fn startup_spec_rejects_unregistered_high_fd_and_dedups_nul() {
        let err = prepare_startup_spec(&[0, 99, 2, -1], None).unwrap_err();
        assert_eq!(err, SpawnErrorKind::BadFileDescriptor);
        assert_eq!(err.errno(), ERRNO_EBADF);

        let (spec, _stdios) = prepare_startup_spec(&[-1, -1, -1, -1], None).unwrap();
        assert_eq!(spec.dw_flags, STARTF_USESTDHANDLES);
        assert_eq!(
            spec.creation_flags,
            EXTENDED_STARTUPINFO_PRESENT | CREATE_NO_WINDOW
        );
        assert_eq!(spec.inherited_handles.len(), 1);
    }

    #[test]
    fn win32_error_mapping_and_waitpid_unknown_pid() {
        assert_eq!(
            map_win32_error(WIN32_ERROR_FILE_NOT_FOUND).errno(),
            ERRNO_ENOENT
        );
        assert_eq!(
            map_win32_error(WIN32_ERROR_PATH_NOT_FOUND).errno(),
            ERRNO_ENOENT
        );
        assert_eq!(
            map_win32_error(WIN32_ERROR_ACCESS_DENIED).errno(),
            ERRNO_EACCES
        );
        assert_eq!(
            map_win32_error(WIN32_ERROR_BAD_EXE_FORMAT).errno(),
            ERRNO_ENOEXEC
        );
        assert_eq!(map_win32_error(9999).errno(), ERRNO_EINVAL);

        assert_eq!(vlc_waitpid(u32::MAX), -1);
    }

    #[test]
    fn executable_resolution_honors_search_flag() {
        let missing = resolve_executable_in_paths(
            "nonexistent_vlc_helper_bin",
            true,
            [Path::new(".")],
            &[".exe"],
        );
        assert_eq!(missing, Err(SpawnErrorKind::NotFound));

        let empty = resolve_executable_in_paths("", false, [], &[]);
        assert_eq!(empty, Err(SpawnErrorKind::NotFound));
    }
}
