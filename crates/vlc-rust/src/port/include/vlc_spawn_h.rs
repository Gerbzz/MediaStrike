//! Pure-Rust port of `videolan/vlc` [`include/vlc_spawn.h`](https://code.videolan.org/videolan/vlc/-/blob/master/include/vlc_spawn.h).
//!
//! Child process helpers (`vlc_spawn`, `vlc_spawnp`, `vlc_waitpid`).
//!
//! Upstream copyright & license provenance:
//! - Copyright © 2020 Rémi Denis-Courmont
//! - Licensed under the GNU Lesser General Public License as published by the
//!   Free Software Foundation; either version 2.1 of the License, or (at your
//!   option) any later version (LGPL-2.1-or-later).

use std::collections::HashMap;
use std::io::ErrorKind;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, OnceLock};

use crate::prelude::*;

/// Process identifier returned by [`vlc_spawn`] and [`vlc_spawnp`].
pub type VlcPid = u32;

/// C compatibility alias for `pid_t`.
pub type pid_t = VlcPid;

/// Minimum length of the `fdv` array required by [`vlc_spawn`] / [`vlc_spawnp`]
/// (`stdin`, `stdout`, `stderr`, plus the `-1` sentinel terminator).
pub const VLC_SPAWN_MIN_FDV_LEN: usize = 4;

/// Sentinel value terminating the `fdv` descriptor list and representing a
/// null/ignored standard stream.
pub const VLC_SPAWN_FD_NULL: i32 = -1;

/// Exit code returned by [`vlc_waitpid`] when a child process terminates
/// abnormally (e.g. killed by a signal without a clean numeric exit status).
pub const VLC_SPAWN_ABNORMAL_EXIT: i32 = -1;

/// Safe Rust representation for a standard stream (`stdin`, `stdout`, `stderr`)
/// passed to [`vlc_spawn_with_stdio`] or [`vlc_spawnp_with_stdio`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcSpawnFd {
    /// Redirect the stream to the platform null device (`fdv[i] == -1`).
    #[default]
    Null,
    /// Inherit the parent process's corresponding standard stream (`fdv[i] == i`).
    Inherit,
    /// Create a pipe for the child stream.
    Piped,
}

impl VlcSpawnFd {
    fn to_stdio(self) -> Stdio {
        match self {
            Self::Null => Stdio::null(),
            Self::Inherit => Stdio::inherit(),
            Self::Piped => Stdio::piped(),
        }
    }
}

/// Standard stream configuration for [`vlc_spawn_with_stdio`] and
/// [`vlc_spawnp_with_stdio`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcSpawnStdio {
    pub stdin: VlcSpawnFd,
    pub stdout: VlcSpawnFd,
    pub stderr: VlcSpawnFd,
}

impl VlcSpawnStdio {
    /// Redirect all three standard streams to null (`[-1, -1, -1, -1]`).
    pub const fn null_all() -> Self {
        Self {
            stdin: VlcSpawnFd::Null,
            stdout: VlcSpawnFd::Null,
            stderr: VlcSpawnFd::Null,
        }
    }

    /// Inherit all three standard streams from the parent (`[0, 1, 2, -1]`).
    pub const fn inherit_all() -> Self {
        Self {
            stdin: VlcSpawnFd::Inherit,
            stdout: VlcSpawnFd::Inherit,
            stderr: VlcSpawnFd::Inherit,
        }
    }

    /// Parse a C-style `fdv` descriptor array according to `vlc_spawn.h` rules:
    /// - `fdv` must have at least 4 elements and be terminated by `-1` (at index `>= 3`).
    /// - `fdv[0]` is stdin (`-1` for null, `0` for inherit).
    /// - `fdv[1]` is stdout (`-1` for null, `1` for inherit).
    /// - `fdv[2]` is stderr (`-1` for null, `2` for inherit).
    /// - Additional descriptors before the `-1` terminator are ignored, matching
    ///   portable `vlc_spawn.h` behavior.
    pub fn from_fdv(fdv: &[i32]) -> VlcResult<Self> {
        if fdv.len() < VLC_SPAWN_MIN_FDV_LEN {
            return Err(VlcError::InvalidArg(format!(
                "fdv must have at least {VLC_SPAWN_MIN_FDV_LEN} elements, got {}",
                fdv.len()
            )));
        }
        if !fdv[3..].contains(&VLC_SPAWN_FD_NULL) {
            return Err(VlcError::InvalidArg(
                "fdv must be terminated by -1 at index >= 3".to_string(),
            ));
        }

        let stdin = parse_std_fd(fdv[0], 0, "stdin")?;
        let stdout = parse_std_fd(fdv[1], 1, "stdout")?;
        let stderr = parse_std_fd(fdv[2], 2, "stderr")?;

        Ok(Self {
            stdin,
            stdout,
            stderr,
        })
    }
}

fn parse_std_fd(fd: i32, expected_inherit_fd: i32, name: &str) -> VlcResult<VlcSpawnFd> {
    if fd == VLC_SPAWN_FD_NULL {
        Ok(VlcSpawnFd::Null)
    } else if fd == expected_inherit_fd {
        Ok(VlcSpawnFd::Inherit)
    } else if fd < VLC_SPAWN_FD_NULL {
        Err(VlcError::InvalidArg(format!(
            "invalid negative {name} descriptor: {fd}"
        )))
    } else {
        Err(VlcError::Unsupported(format!(
            "custom {name} descriptor {fd} cannot be duplicated in safe pure Rust; use -1 or {expected_inherit_fd}"
        )))
    }
}

static CHILD_REGISTRY: OnceLock<Mutex<HashMap<VlcPid, Child>>> = OnceLock::new();

fn child_registry() -> &'static Mutex<HashMap<VlcPid, Child>> {
    CHILD_REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

fn spawn_inner(program: &str, stdio: VlcSpawnStdio, argv: &[&str]) -> VlcResult<VlcPid> {
    if argv.is_empty() {
        return Err(VlcError::InvalidArg(
            "argv must contain at least argv[0]".to_string(),
        ));
    }

    let mut cmd = Command::new(program);
    cmd.args(&argv[1..])
        .stdin(stdio.stdin.to_stdio())
        .stdout(stdio.stdout.to_stdio())
        .stderr(stdio.stderr.to_stdio());

    let child = cmd.spawn().map_err(|err| match err.kind() {
        ErrorKind::NotFound => VlcError::NotFound(format!("executable not found: {program}")),
        ErrorKind::InvalidInput => VlcError::InvalidArg(format!("invalid spawn input: {err}")),
        _ => VlcError::Io(format!("failed to spawn {program}: {err}")),
    })?;

    let pid = child.id();
    let mut guard = child_registry()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.insert(pid, child);
    Ok(pid)
}

/// Spawn a child process by absolute file path (does not search `PATH`).
///
/// Mirrors `vlc_spawn(pid_t *pid, const char *file, const int *fdv, const char *const *argv)`.
/// `file` must be an absolute path; `fdv` must have at least 4 elements and be
/// terminated by `-1`; `argv` must include at least `argv[0]`.
pub fn vlc_spawn(file: &str, fdv: &[i32], argv: &[&str]) -> VlcResult<VlcPid> {
    let stdio = VlcSpawnStdio::from_fdv(fdv)?;
    vlc_spawn_with_stdio(file, stdio, argv)
}

/// Spawn a child process searching `PATH` when `path` is a bare command name.
///
/// Mirrors `vlc_spawnp(pid_t *pid, const char *path, const int *fdv, const char *const *argv)`.
/// `fdv` must have at least 4 elements and be terminated by `-1`; `argv` must
/// include at least `argv[0]`.
pub fn vlc_spawnp(path: &str, fdv: &[i32], argv: &[&str]) -> VlcResult<VlcPid> {
    let stdio = VlcSpawnStdio::from_fdv(fdv)?;
    vlc_spawnp_with_stdio(path, stdio, argv)
}

/// Safe Rust variant of [`vlc_spawn`] using [`VlcSpawnStdio`].
pub fn vlc_spawn_with_stdio(
    file: &str,
    stdio: VlcSpawnStdio,
    argv: &[&str],
) -> VlcResult<VlcPid> {
    if file.is_empty() || !Path::new(file).is_absolute() {
        return Err(VlcError::InvalidArg(format!(
            "vlc_spawn requires an absolute executable path, got {file:?}"
        )));
    }
    spawn_inner(file, stdio, argv)
}

/// Safe Rust variant of [`vlc_spawnp`] using [`VlcSpawnStdio`].
pub fn vlc_spawnp_with_stdio(
    path: &str,
    stdio: VlcSpawnStdio,
    argv: &[&str],
) -> VlcResult<VlcPid> {
    if path.is_empty() {
        return Err(VlcError::InvalidArg(
            "vlc_spawnp requires a non-empty executable path".to_string(),
        ));
    }
    spawn_inner(path, stdio, argv)
}

/// Wait for a child process previously created by [`vlc_spawn`] or [`vlc_spawnp`]
/// and release its tracked system resources.
///
/// Returns the numeric exit code on normal termination, or
/// [`VLC_SPAWN_ABNORMAL_EXIT`] if the process terminated without an exit code
/// (for example due to an unhandled signal on Unix).
pub fn vlc_waitpid(pid: VlcPid) -> VlcResult<i32> {
    let mut child = {
        let mut guard = child_registry()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.remove(&pid).ok_or(VlcError::NoObj)?
    };

    let status = child
        .wait()
        .map_err(|err| VlcError::Io(format!("waitpid({pid}) failed: {err}")))?;
    Ok(status.code().unwrap_or(VLC_SPAWN_ABNORMAL_EXIT))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fdv_validation_and_stdio_mapping() {
        assert_eq!(
            VlcSpawnStdio::from_fdv(&[-1, -1, -1, -1]).unwrap(),
            VlcSpawnStdio::null_all()
        );
        assert_eq!(
            VlcSpawnStdio::from_fdv(&[0, 1, 2, -1]).unwrap(),
            VlcSpawnStdio::inherit_all()
        );
        assert_eq!(
            VlcSpawnStdio::from_fdv(&[0, 1, 2, 9, -1]).unwrap(),
            VlcSpawnStdio::inherit_all()
        );
        assert!(matches!(
            VlcSpawnStdio::from_fdv(&[-1, -1, -1]),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            VlcSpawnStdio::from_fdv(&[0, 1, 2, 3]),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            VlcSpawnStdio::from_fdv(&[42, 1, 2, -1]),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn spawn_requires_absolute_path_and_nonempty_argv() {
        assert!(matches!(
            vlc_spawn("relative_prog", &[-1, -1, -1, -1], &["relative_prog"]),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            vlc_spawnp("", &[-1, -1, -1, -1], &["x"]),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            vlc_spawnp("cmd", &[-1, -1, -1, -1], &[]),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn spawnp_missing_executable_and_waitpid_unknown_pid() {
        assert!(matches!(
            vlc_spawnp(
                "__vlc_missing_exec_test_9911__",
                &[-1, -1, -1, -1],
                &["__vlc_missing_exec_test_9911__"]
            ),
            Err(VlcError::NotFound(_))
        ));
        assert_eq!(vlc_waitpid(u32::MAX), Err(VlcError::NoObj));
    }

    #[test]
    fn spawnp_and_waitpid_collects_exit_code() {
        #[cfg(windows)]
        let pid = vlc_spawnp("cmd", &[-1, -1, -1, -1], &["cmd", "/C", "exit", "7"]).unwrap();
        #[cfg(not(windows))]
        let pid = vlc_spawnp("sh", &[-1, -1, -1, -1], &["sh", "-c", "exit 7"]).unwrap();

        assert_eq!(vlc_waitpid(pid).unwrap(), 7);
        assert_eq!(vlc_waitpid(pid), Err(VlcError::NoObj));
    }
}
