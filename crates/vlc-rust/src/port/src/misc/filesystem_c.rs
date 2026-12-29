//! Pure-Rust port of `videolan/vlc` `src/misc/filesystem.c`.
//!
//! Upstream provenance:
//! - Source: `src/misc/filesystem.c`
//! - License: `LGPL-2.1-or-later`
//! - Copyright © 2024 VLC authors, VideoLAN and Videolabs
//!   (Author: Gabriel Lafond Thenaille)

use std::fs::DirBuilder;
use std::io::{self, ErrorKind};
use std::path::{Component, MAIN_SEPARATOR, MAIN_SEPARATOR_STR, Path, PathBuf};

use crate::prelude::*;

/// Platform directory separator character (`DIR_SEP_CHAR` from `vlc_common.h`).
pub const DIR_SEP_CHAR: char = MAIN_SEPARATOR;

/// Platform directory separator string (`DIR_SEP` from `vlc_common.h`).
pub const DIR_SEP: &str = MAIN_SEPARATOR_STR;

/// POSIX file mode type (`mode_t`) used by `vlc_mkdir` and `vlc_mkdir_parent`.
pub type VlcMode = u32;

/// Maps a standard I/O error into a `VlcError` while preserving diagnostic context.
fn io_err_to_vlc(err: io::Error, path: &Path) -> VlcError {
    let msg = format!("{}: {err}", path.display());
    match err.kind() {
        ErrorKind::NotFound => VlcError::NotFound(msg),
        ErrorKind::InvalidInput => VlcError::InvalidArg(msg),
        _ => VlcError::Io(msg),
    }
}

/// Low-level `vlc_mkdir` wrapper preserving `std::io::ErrorKind` for parent-creation logic.
fn vlc_mkdir_io(dirname: &Path, mode: VlcMode) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(mode);
    }
    #[cfg(not(unix))]
    let _ = mode;

    builder.create(dirname)
}

/// Creates `path` if it does not already exist, ignoring `ErrorKind::AlreadyExists`.
fn vlc_mkdir_or_exists(path: &Path, mode: VlcMode) -> VlcResult<()> {
    match vlc_mkdir_io(path, mode) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == ErrorKind::AlreadyExists => Ok(()),
        Err(err) => Err(io_err_to_vlc(err, path)),
    }
}

/// Creates a single directory (`vlc_mkdir` from `vlc_fs.h`).
///
/// On Unix targets, `mode` sets the directory permission bits (subject to umask).
/// On non-Unix targets, `mode` is ignored.
pub fn vlc_mkdir(dirname: impl AsRef<Path>, mode: VlcMode) -> VlcResult<()> {
    let path = dirname.as_ref();
    if path.as_os_str().is_empty() {
        return Err(VlcError::InvalidArg("directory path must not be empty".to_owned()));
    }
    vlc_mkdir_io(path, mode).map_err(|err| io_err_to_vlc(err, path))
}

/// Creates all directories in the given path if missing (`vlc_mkdir_parent` from `src/misc/filesystem.c`).
///
/// Succeeds if `dirname` already exists (`ErrorKind::AlreadyExists`, mirroring `errno == EEXIST`).
/// If the initial creation fails with `ErrorKind::NotFound` (`ENOENT`), iterates through each
/// path component from left to right and creates missing intermediate directories before creating
/// the target directory.
pub fn vlc_mkdir_parent(dirname: impl AsRef<Path>, mode: VlcMode) -> VlcResult<()> {
    let path = dirname.as_ref();
    if path.as_os_str().is_empty() {
        return Err(VlcError::InvalidArg("directory path must not be empty".to_owned()));
    }

    match vlc_mkdir_io(path, mode) {
        Ok(()) => return Ok(()),
        Err(err) if err.kind() == ErrorKind::AlreadyExists => return Ok(()),
        Err(err) if err.kind() == ErrorKind::NotFound => {}
        Err(err) => return Err(io_err_to_vlc(err, path)),
    }

    let mut acc = PathBuf::new();
    let mut created_any_normal = false;

    for comp in path.components() {
        acc.push(comp);
        if matches!(comp, Component::Normal(_)) {
            created_any_normal = true;
            vlc_mkdir_or_exists(&acc, mode)?;
        }
    }

    if !created_any_normal {
        vlc_mkdir_or_exists(&acc, mode)?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempRoot(PathBuf);

    impl TempRoot {
        fn new(tag: &str) -> Self {
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "vlc_rust_fs_{tag}_{}_{}",
                std::process::id(),
                n
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("create test root");
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempRoot {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn creates_nested_missing_parents_and_is_idempotent() {
        let root = TempRoot::new("nested");
        let target = root.path().join("alpha").join("beta").join("gamma");
        assert!(!target.exists());

        vlc_mkdir_parent(&target, 0o755).expect("create nested dirs");
        assert!(target.is_dir());

        // Calling again on an existing directory succeeds (EEXIST -> Ok).
        vlc_mkdir_parent(&target, 0o755).expect("idempotent on existing dir");
        assert!(target.is_dir());
    }

    #[test]
    fn rejects_empty_path() {
        let err = vlc_mkdir_parent("", 0o755).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let err_single = vlc_mkdir("", 0o755).unwrap_err();
        assert!(matches!(err_single, VlcError::InvalidArg(_)));
    }

    #[test]
    fn fails_when_intermediate_component_is_regular_file() {
        let root = TempRoot::new("file_parent");
        let file_path = root.path().join("not_a_dir");
        fs::write(&file_path, b"vlc").expect("create regular file");

        let child = file_path.join("child");
        let res = vlc_mkdir_parent(&child, 0o755);
        assert!(res.is_err());
        assert!(!child.exists());
    }

    #[test]
    fn separator_constants_match_std_platform() {
        assert_eq!(DIR_SEP_CHAR, MAIN_SEPARATOR);
        assert_eq!(DIR_SEP, MAIN_SEPARATOR_STR);
        assert_eq!(DIR_SEP.len(), 1);
    }
}
