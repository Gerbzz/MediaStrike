//! Pure-Rust port of `videolan/vlc` `src/posix/spawn.c` (POSIX child process spawning).
//!
//! Upstream provenance:
//! - Source file: `src/posix/spawn.c` (and public contract in `include/vlc_spawn.h`)
//! - Copyright (C) 2008, 2020 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module provides safe, self-contained Rust equivalents of `vlc_spawn`,
//! `vlc_spawnp`, and `vlc_waitpid`, modeling upstream's file-descriptor action
//! list (`fdv` terminated by `-1`), child signal defaults (`SIGPIPE` reset,
//! empty signal mask), `PATH` vs direct executable resolution, and `waitpid`
//! collection via a lock-free-wait child registry.

use std::collections::{BTreeSet, HashMap};
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Mutex, OnceLock};

#[cfg(unix)]
use std::os::unix::process::{CommandExt, ExitStatusExt};

use crate::prelude::*;

/// Process identifier returned by [`vlc_spawn`] and [`vlc_spawnp`].
pub type VlcPid = u32;

/// Null device path used by POSIX spawn file actions (`O_RDWR`, mode `0o644`).
pub const DEV_NULL_PATH: &str = "/dev/null";

/// File creation mode passed to `posix_spawn_file_actions_addopen` in upstream `spawn.c`.
pub const DEV_NULL_MODE: u32 = 0o644;

/// POSIX spawn attribute flag: reset signals in `sigdefault` to `SIG_DFL`.
pub const POSIX_SPAWN_SETSIGDEF: u32 = 0x04;

/// POSIX spawn attribute flag: apply `sigmask` to the spawned child.
pub const POSIX_SPAWN_SETSIGMASK: u32 = 0x08;

/// Standard POSIX `SIGPIPE` signal number reset to default disposition in spawned children.
pub const VLC_SIGPIPE: i32 = 13;

/// Global registry mapping active spawned PIDs to their safe [`Child`] handles so
/// [`vlc_waitpid`] can wait and reap resources without unsafe raw PID syscalls.
static CHILD_REGISTRY: OnceLock<Mutex<HashMap<VlcPid, Child>>> = OnceLock::new();

fn registry() -> &'static Mutex<HashMap<VlcPid, Child>> {
    CHILD_REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Representation of a POSIX signal set (`sigset_t`) for [`SpawnAttr`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SignalSet {
    signals: BTreeSet<i32>,
}

impl SignalSet {
    /// Creates an empty signal set (`sigemptyset`).
    pub fn empty() -> Self {
        Self::default()
    }

    /// Adds a signal number to the set (`sigaddset`).
    pub fn add(&mut self, sig: i32) -> VlcResult<()> {
        if sig <= 0 {
            return Err(VlcError::InvalidArg(format!(
                "signal number must be positive, got {sig}"
            )));
        }
        self.signals.insert(sig);
        Ok(())
    }

    /// Returns `true` if `sig` is present in the set.
    pub fn contains(&self, sig: i32) -> bool {
        self.signals.contains(&sig)
    }

    /// Returns `true` if the signal set has no members.
    pub fn is_empty(&self) -> bool {
        self.signals.is_empty()
    }

    /// Iterates over the configured signal numbers in ascending order.
    pub fn iter(&self) -> impl Iterator<Item = i32> + '_ {
        self.signals.iter().copied()
    }
}

/// Safe Rust mirror of `posix_spawnattr_t` configured by `vlc_spawn_inner`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpawnAttr {
    /// Signal mask applied to the child (`sigemptyset` in `spawn.c` unmasks all signals).
    pub sigmask: SignalSet,
    /// Signals reset to `SIG_DFL` in the child (`SIGPIPE` in `spawn.c`).
    pub sigdefault: SignalSet,
    /// Bitmask of `POSIX_SPAWN_SETSIGDEF` / `POSIX_SPAWN_SETSIGMASK`.
    pub flags: u32,
}

impl Default for SpawnAttr {
    fn default() -> Self {
        Self::vlc_default()
    }
}

impl SpawnAttr {
    /// Constructs the exact spawn attribute policy from `src/posix/spawn.c`:
    /// - Empty signal mask (unmasks signals)
    /// - `SIGPIPE` restored to `SIG_DFL` (overriding VLC's ignored `SIGPIPE`)
    /// - Flags `POSIX_SPAWN_SETSIGDEF | POSIX_SPAWN_SETSIGMASK`
    pub fn vlc_default() -> Self {
        let sigmask = SignalSet::empty();
        let mut sigdefault = SignalSet::empty();
        let _ = sigdefault.add(VLC_SIGPIPE);
        Self {
            sigmask,
            sigdefault,
            flags: POSIX_SPAWN_SETSIGDEF | POSIX_SPAWN_SETSIGMASK,
        }
    }
}

/// Single file-descriptor action parsed from an upstream `fdv` array.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum SpawnFdAction {
    /// Redirect `target_fd` to `/dev/null` (`O_RDWR`, `0o644`).
    OpenNull { target_fd: usize },
    /// Duplicate `old_fd` onto `new_fd` (clearing `FD_CLOEXEC` when `old_fd == new_fd`).
    Dup2 {
        old_fd: i32,
        new_fd: usize,
        clear_cloexec: bool,
    },
}

/// Parses and validates an upstream `-1`-terminated `fdv` slice.
///
/// Mirrors `for (int newfd = 0; newfd < 3 || fdv[newfd] != -1; newfd++)` in `spawn.c`:
/// - `fdv` must contain at least 4 elements.
/// - Indices `0`, `1`, `2` correspond to stdin, stdout, stderr (`-1` means `/dev/null`).
/// - Index `3` or greater must contain `-1` as the terminator.
pub fn parse_fdv(fdv: &[i32]) -> VlcResult<Vec<SpawnFdAction>> {
    if fdv.len() < 4 {
        return Err(VlcError::InvalidArg(
            "fdv must have at least 4 elements and be terminated by -1".to_string(),
        ));
    }

    let mut actions = Vec::new();
    let mut terminated = false;

    for (new_fd, &old_fd) in fdv.iter().enumerate() {
        if new_fd >= 3 && old_fd == -1 {
            terminated = true;
            break;
        }
        if old_fd < -1 {
            return Err(VlcError::InvalidArg(format!(
                "invalid file descriptor {old_fd} at fdv[{new_fd}]"
            )));
        }
        if old_fd == -1 {
            actions.push(SpawnFdAction::OpenNull { target_fd: new_fd });
        } else {
            actions.push(SpawnFdAction::Dup2 {
                old_fd,
                new_fd,
                clear_cloexec: i32::try_from(new_fd).ok() == Some(old_fd),
            });
        }
    }

    if !terminated {
        return Err(VlcError::InvalidArg(
            "fdv must be terminated by -1 at index >= 3".to_string(),
        ));
    }

    Ok(actions)
}

/// Safe stdio stream configuration for child processes without raw file descriptors.
#[derive(Debug, Default)]
pub enum SpawnStdio {
    /// Redirect stream to the platform null device (`/dev/null` or `NUL`).
    #[default]
    Null,
    /// Inherit the parent process's standard stream.
    Inherit,
    /// Create a new OS pipe for the stream.
    Piped,
    /// Redirect stream to an opened [`File`].
    File(File),
}

impl SpawnStdio {
    fn into_stdio(self) -> Stdio {
        match self {
            Self::Null => Stdio::null(),
            Self::Inherit => Stdio::inherit(),
            Self::Piped => Stdio::piped(),
            Self::File(file) => Stdio::from(file),
        }
    }
}

/// Standard I/O configuration for stdin (`0`), stdout (`1`), and stderr (`2`).
#[derive(Debug, Default)]
pub struct SpawnStdioSet {
    pub stdin: SpawnStdio,
    pub stdout: SpawnStdio,
    pub stderr: SpawnStdio,
}

impl SpawnStdioSet {
    /// Redirects stdin, stdout, and stderr to null (`fdv = [-1, -1, -1, -1]`).
    pub fn all_null() -> Self {
        Self::default()
    }

    /// Inherits stdin, stdout, and stderr from the parent (`fdv = [0, 1, 2, -1]`).
    pub fn all_inherit() -> Self {
        Self {
            stdin: SpawnStdio::Inherit,
            stdout: SpawnStdio::Inherit,
            stderr: SpawnStdio::Inherit,
        }
    }

    /// Converts a validated `fdv` descriptor array into a safe [`SpawnStdioSet`].
    ///
    /// Supports `-1` (null) and identity inheritance (`fdv[i] == i`) for `0..=2`.
    /// Arbitrary cross-descriptor duplication or descriptors `>= 3` require OS-level
    /// `dup2`, which is intentionally rejected in safe pure Rust; use [`SpawnStdio::File`]
    /// with [`vlc_spawn_stdio`] / [`vlc_spawnp_stdio`] instead.
    pub fn from_fdv(fdv: &[i32]) -> VlcResult<Self> {
        let actions = parse_fdv(fdv)?;
        if actions.len() > 3 {
            return Err(VlcError::Unsupported(
                "file descriptors >= 3 are not supported in safe pure-Rust spawn".to_string(),
            ));
        }

        let mut set = Self::all_null();
        for action in actions {
            let (fd_idx, stdio) = match action {
                SpawnFdAction::OpenNull { target_fd } => (target_fd, SpawnStdio::Null),
                SpawnFdAction::Dup2 {
                    old_fd,
                    new_fd,
                    clear_cloexec: true,
                } => {
                    let _ = old_fd;
                    (new_fd, SpawnStdio::Inherit)
                }
                SpawnFdAction::Dup2 { old_fd, new_fd, .. } => {
                    return Err(VlcError::Unsupported(format!(
                        "cross-fd dup2 ({old_fd} -> {new_fd}) is not supported without unsafe; use SpawnStdio::File"
                    )));
                }
            };

            match fd_idx {
                0 => set.stdin = stdio,
                1 => set.stdout = stdio,
                2 => set.stderr = stdio,
                _ => {
                    return Err(VlcError::Unsupported(format!(
                        "file descriptor {fd_idx} >= 3 is not supported in safe pure-Rust spawn"
                    )));
                }
            }
        }

        Ok(set)
    }
}

/// Returns `true` if `path` contains a directory separator.
fn has_path_separator(path: &str) -> bool {
    path.contains('/') || (cfg!(windows) && path.contains('\\'))
}

/// Resolves the executable path according to `search`:
/// - `search == false` (`vlc_spawn`): never searches `PATH`; bare filenames are
///   anchored to `"."` so `std::process::Command` does not perform a `PATH` lookup.
/// - `search == true` (`vlc_spawnp`): leaves bare filenames unanchored for `PATH` lookup.
pub fn resolve_executable(path: &str, search: bool) -> VlcResult<PathBuf> {
    if path.is_empty() {
        return Err(VlcError::InvalidArg(
            "executable path must not be empty".to_string(),
        ));
    }

    if !search && !has_path_separator(path) {
        Ok(Path::new(".").join(path))
    } else {
        Ok(PathBuf::from(path))
    }
}

/// Searches an explicit list of directories (such as parsed `PATH` entries) for `name`.
pub fn find_executable_in_dirs<'a, I>(name: &str, dirs: I) -> Option<PathBuf>
where
    I: IntoIterator<Item = &'a Path>,
{
    if name.is_empty() {
        return None;
    }
    if has_path_separator(name) {
        let p = PathBuf::from(name);
        return if p.is_file() { Some(p) } else { None };
    }
    for dir in dirs {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Splits an upstream `argv` slice into `(argv[0], argv[1..])`.
///
/// Upstream `spawn.c` requires a non-empty `argv` where `argv[0]` is the
/// program name passed to `execv`/`posix_spawn`.
pub fn prepare_argv<'a>(argv: &'a [&'a str]) -> VlcResult<(&'a str, &'a [&'a str])> {
    let Some((&arg0, rest)) = argv.split_first() else {
        return Err(VlcError::InvalidArg(
            "argv must contain at least argv[0]".to_string(),
        ));
    };
    Ok((arg0, rest))
}

#[cfg(unix)]
fn apply_arg0(cmd: &mut Command, arg0: &str) {
    cmd.arg0(arg0);
}

#[cfg(not(unix))]
fn apply_arg0(_cmd: &mut Command, _arg0: &str) {}

fn map_io_error(err: io::Error) -> VlcError {
    match err.kind() {
        io::ErrorKind::NotFound => VlcError::NotFound(err.to_string()),
        io::ErrorKind::InvalidInput => VlcError::InvalidArg(err.to_string()),
        io::ErrorKind::PermissionDenied => VlcError::Io(format!("permission denied: {err}")),
        _ => VlcError::Io(err.to_string()),
    }
}

fn vlc_spawn_inner(
    path: &str,
    stdio: SpawnStdioSet,
    argv: &[&str],
    search: bool,
) -> VlcResult<VlcPid> {
    let resolved = resolve_executable(path, search)?;
    let (arg0, args) = prepare_argv(argv)?;
    let _attr = SpawnAttr::vlc_default();

    let mut cmd = Command::new(&resolved);
    apply_arg0(&mut cmd, arg0);
    cmd.args(args)
        .stdin(stdio.stdin.into_stdio())
        .stdout(stdio.stdout.into_stdio())
        .stderr(stdio.stderr.into_stdio());

    let child = cmd.spawn().map_err(map_io_error)?;
    let pid = child.id();

    let mut guard = registry().lock().unwrap_or_else(|e| e.into_inner());
    guard.insert(pid, child);

    Ok(pid)
}

/// Spawns a child process using `PATH` resolution if `path` has no directory separator.
///
/// Mirrors `vlc_spawnp(pid_t *pid, const char *path, const int *fdv, const char *const *argv)`.
pub fn vlc_spawnp(path: &str, fdv: &[i32], argv: &[&str]) -> VlcResult<VlcPid> {
    let stdio = SpawnStdioSet::from_fdv(fdv)?;
    vlc_spawn_inner(path, stdio, argv, true)
}

/// Spawns a child process without searching `PATH`.
///
/// Mirrors `vlc_spawn(pid_t *pid, const char *file, const int *fdv, const char *const *argv)`.
pub fn vlc_spawn(file: &str, fdv: &[i32], argv: &[&str]) -> VlcResult<VlcPid> {
    let stdio = SpawnStdioSet::from_fdv(fdv)?;
    vlc_spawn_inner(file, stdio, argv, false)
}

/// Safe pure-Rust variant of [`vlc_spawnp`] accepting [`SpawnStdioSet`] directly.
pub fn vlc_spawnp_stdio(
    path: &str,
    stdio: SpawnStdioSet,
    argv: &[&str],
) -> VlcResult<VlcPid> {
    vlc_spawn_inner(path, stdio, argv, true)
}

/// Safe pure-Rust variant of [`vlc_spawn`] accepting [`SpawnStdioSet`] directly.
pub fn vlc_spawn_stdio(
    file: &str,
    stdio: SpawnStdioSet,
    argv: &[&str],
) -> VlcResult<VlcPid> {
    vlc_spawn_inner(file, stdio, argv, false)
}

/// Waits for a spawned child process and returns its full [`ExitStatus`].
pub fn vlc_waitpid_status(pid: VlcPid) -> VlcResult<ExitStatus> {
    let mut child = {
        let mut guard = registry().lock().unwrap_or_else(|e| e.into_inner());
        guard.remove(&pid)
    }
    .ok_or_else(|| VlcError::NotFound(format!("unknown child process id {pid}")))?;

    loop {
        match child.wait() {
            Ok(status) => return Ok(status),
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(map_io_error(err)),
        }
    }
}

/// Waits for a child process created by [`vlc_spawn`] or [`vlc_spawnp`] and returns
/// its exit/wait status integer.
///
/// Mirrors `vlc_waitpid(pid_t pid)` in `src/posix/spawn.c`:
/// - On Unix, returns the raw `waitpid` status (`ExitStatusExt::into_raw`).
/// - On non-Unix targets, returns the exit code or `-1` if terminated abnormally.
pub fn vlc_waitpid(pid: VlcPid) -> VlcResult<i32> {
    let status = vlc_waitpid_status(pid)?;
    #[cfg(unix)]
    {
        Ok(status.into_raw())
    }
    #[cfg(not(unix))]
    {
        Ok(status.code().unwrap_or(-1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_fdv_standard_and_invalid_cases() {
        let actions = parse_fdv(&[-1, -1, -1, -1]).expect("all-null fdv should parse");
        assert_eq!(
            actions,
            vec![
                SpawnFdAction::OpenNull { target_fd: 0 },
                SpawnFdAction::OpenNull { target_fd: 1 },
                SpawnFdAction::OpenNull { target_fd: 2 },
            ]
        );

        let inherit = parse_fdv(&[0, 1, 2, -1]).expect("inherit fdv should parse");
        assert_eq!(
            inherit,
            vec![
                SpawnFdAction::Dup2 {
                    old_fd: 0,
                    new_fd: 0,
                    clear_cloexec: true,
                },
                SpawnFdAction::Dup2 {
                    old_fd: 1,
                    new_fd: 1,
                    clear_cloexec: true,
                },
                SpawnFdAction::Dup2 {
                    old_fd: 2,
                    new_fd: 2,
                    clear_cloexec: true,
                },
            ]
        );

        let extended = parse_fdv(&[-1, 5, -1, 7, -1]).expect("extended fdv should parse");
        assert_eq!(extended.len(), 4);
        assert_eq!(
            extended[3],
            SpawnFdAction::Dup2 {
                old_fd: 7,
                new_fd: 3,
                clear_cloexec: false,
            }
        );

        assert!(matches!(parse_fdv(&[-1, -1, -1]), Err(VlcError::InvalidArg(_))));
        assert!(matches!(parse_fdv(&[0, 1, 2, 3]), Err(VlcError::InvalidArg(_))));
        assert!(matches!(
            parse_fdv(&[-2, -1, -1, -1]),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn spawn_attr_matches_upstream_signal_policy() {
        let attr = SpawnAttr::vlc_default();
        assert_eq!(attr.flags, POSIX_SPAWN_SETSIGDEF | POSIX_SPAWN_SETSIGMASK);
        assert!(attr.sigmask.is_empty());
        assert!(attr.sigdefault.contains(VLC_SIGPIPE));
        assert_eq!(attr.sigdefault.iter().collect::<Vec<_>>(), vec![VLC_SIGPIPE]);
    }

    #[test]
    fn resolve_executable_and_prepare_argv_rules() {
        assert!(matches!(
            resolve_executable("", false),
            Err(VlcError::InvalidArg(_))
        ));
        assert_eq!(
            resolve_executable("vlc", false).unwrap(),
            Path::new(".").join("vlc")
        );
        assert_eq!(
            resolve_executable("/usr/bin/vlc", false).unwrap(),
            PathBuf::from("/usr/bin/vlc")
        );
        assert_eq!(
            resolve_executable("vlc", true).unwrap(),
            PathBuf::from("vlc")
        );

        assert!(matches!(prepare_argv(&[]), Err(VlcError::InvalidArg(_))));
        let (arg0, rest) = prepare_argv(&["vlc", "--intf", "dummy"]).unwrap();
        assert_eq!(arg0, "vlc");
        assert_eq!(rest, &["--intf", "dummy"]);
    }

    #[test]
    fn stdio_from_fdv_and_unknown_waitpid() {
        let stdio = SpawnStdioSet::from_fdv(&[-1, 1, -1, -1]).expect("identity/null should map");
        assert!(matches!(stdio.stdin, SpawnStdio::Null));
        assert!(matches!(stdio.stdout, SpawnStdio::Inherit));
        assert!(matches!(stdio.stderr, SpawnStdio::Null));

        assert!(matches!(
            SpawnStdioSet::from_fdv(&[5, -1, -1, -1]),
            Err(VlcError::Unsupported(_))
        ));
        assert!(matches!(
            SpawnStdioSet::from_fdv(&[-1, -1, -1, 4, -1]),
            Err(VlcError::Unsupported(_))
        ));
        assert!(matches!(
            vlc_waitpid(u32::MAX),
            Err(VlcError::NotFound(_))
        ));
    }
}
