//! Pure-Rust port of `videolan/vlc` `src/text/filesystem.c`.
//!
//! Original C header & provenance:
//!   - File: `src/text/filesystem.c` ("Common file system helpers")
//!   - Copyright (C) 2005-2006 VLC authors and VideoLAN
//!   - Copyright (C) 2005-2008 Remi Denis-Courmont
//!   - License: GNU Lesser General Public License v2.1 or later
//!     (LGPL-2.1-or-later / GPL-2.0-or-later in MediaStrike).
//!
//! Provides safe, pure-Rust equivalents for:
//!   - [`vlc_fopen`] (and [`parse_fopen_mode`] for ISO C `fopen` mode strings)
//!   - [`VlcDir`], [`vlc_opendir`], [`vlc_readdir`], [`vlc_rewinddir`],
//!     [`vlc_closedir`], [`vlc_loaddir`], and [`vlc_scandir`]
//!   - [`vlc_mkstemp`]

use std::cmp::Ordering;
use std::collections::hash_map::RandomState;
use std::fs::{self, File, OpenOptions};
use std::hash::{BuildHasher, Hasher};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;

use crate::prelude::*;

/// Alphabet used by [`vlc_mkstemp`] when substituting `"XXXXXX"`.
///
/// Matches upstream `filesystem.c` verbatim (64 characters, power of two).
pub const MKSTEMP_ALPHABET: &[u8; 64] =
    b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqstruvwxyz_-";

/// Required trailing template suffix for [`vlc_mkstemp`].
pub const MKSTEMP_SUFFIX: &str = "XXXXXX";

/// Byte length of [`MKSTEMP_SUFFIX`].
pub const MKSTEMP_SUFFIX_LEN: usize = MKSTEMP_SUFFIX.len();

/// Maximum number of random filename collision retries in [`vlc_mkstemp`].
pub const MKSTEMP_MAX_ATTEMPTS: usize = 256;

const _: () = assert!(
    (MKSTEMP_ALPHABET.len() & (MKSTEMP_ALPHABET.len() - 1)) == 0,
    "statistical bias: MKSTEMP_ALPHABET length must be a power of two"
);

static MKSTEMP_SEQ: AtomicU64 = AtomicU64::new(1);

/// Read/write access mode parsed from a C `fopen()` mode string.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VlcAccessMode {
    ReadOnly,
    WriteOnly,
    ReadWrite,
}

/// Parsed representation of an ISO C `fopen()` mode string (`r`, `w`, `a`, `x`, `+`, `b`, `t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcFopenFlags {
    pub access: VlcAccessMode,
    pub create: bool,
    pub append: bool,
    pub truncate: bool,
    pub exclusive: bool,
    pub binary: bool,
    pub text: bool,
}

/// Parses an ISO C / VLC `fopen` mode string into [`VlcFopenFlags`].
///
/// Mirrors the character-by-character state machine in upstream `vlc_fopen()`.
pub fn parse_fopen_mode(mode: &str) -> VlcFopenFlags {
    let mut flags = VlcFopenFlags {
        access: VlcAccessMode::ReadOnly,
        create: false,
        append: false,
        truncate: false,
        exclusive: false,
        binary: false,
        text: false,
    };

    for ch in mode.bytes() {
        match ch {
            b'r' => flags.access = VlcAccessMode::ReadOnly,
            b'a' => {
                flags.access = VlcAccessMode::WriteOnly;
                flags.create = true;
                flags.append = true;
            }
            b'w' => {
                flags.access = VlcAccessMode::WriteOnly;
                flags.create = true;
                flags.truncate = true;
            }
            b'x' => flags.exclusive = true,
            b'+' => flags.access = VlcAccessMode::ReadWrite,
            b'b' => {
                flags.text = false;
                flags.binary = true;
            }
            b't' => {
                flags.binary = false;
                flags.text = true;
            }
            _ => {}
        }
    }

    flags
}

/// Opens a [`File`] using a UTF-8 path and an ISO C `fopen()` mode string.
///
/// Mirrors `FILE *vlc_fopen(const char *filename, const char *mode)`.
pub fn vlc_fopen(filename: impl AsRef<Path>, mode: &str) -> VlcResult<File> {
    let flags = parse_fopen_mode(mode);
    let mut opts = OpenOptions::new();

    match flags.access {
        VlcAccessMode::ReadOnly => {
            opts.read(true);
        }
        VlcAccessMode::WriteOnly => {
            opts.write(true);
        }
        VlcAccessMode::ReadWrite => {
            opts.read(true);
            opts.write(true);
        }
    }

    if flags.append {
        opts.append(true);
    }

    if flags.create && flags.exclusive {
        opts.create_new(true);
    } else {
        if flags.create {
            opts.create(true);
        }
        if flags.truncate && !flags.append {
            opts.truncate(true);
        }
    }

    opts.open(filename.as_ref())
        .map_err(|e| VlcError::Io(e.to_string()))
}

/// Open directory stream handle mirroring `vlc_DIR`.
///
/// Note: directory entry names are collected via [`std::fs::read_dir`], which
/// yields UTF-8 (lossy if non-UTF-8) filenames and omits `.` and `..`.
#[derive(Debug, Clone)]
pub struct VlcDir {
    path: Option<PathBuf>,
    entries: Vec<String>,
    cursor: usize,
}

impl VlcDir {
    /// Creates an in-memory [`VlcDir`] from a pre-populated list of entry names.
    pub fn from_entries(entries: Vec<String>) -> Self {
        Self {
            path: None,
            entries,
            cursor: 0,
        }
    }

    /// Returns the number of buffered directory entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if the directory contains no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

fn read_dir_entries(path: &Path) -> VlcResult<Vec<String>> {
    let iter = fs::read_dir(path).map_err(|e| VlcError::Io(e.to_string()))?;
    let mut entries = Vec::new();
    for item in iter {
        let entry = item.map_err(|e| VlcError::Io(e.to_string()))?;
        entries.push(entry.file_name().to_string_lossy().into_owned());
    }
    Ok(entries)
}

/// Opens a directory handle (`vlc_opendir`).
pub fn vlc_opendir(dirname: impl AsRef<Path>) -> VlcResult<VlcDir> {
    let path = dirname.as_ref().to_path_buf();
    let entries = read_dir_entries(&path)?;
    Ok(VlcDir {
        path: Some(path),
        entries,
        cursor: 0,
    })
}

/// Reads the next entry name from an open [`VlcDir`] (`vlc_readdir`).
pub fn vlc_readdir(dir: &mut VlcDir) -> Option<&str> {
    let entry = dir.entries.get(dir.cursor)?;
    dir.cursor += 1;
    Some(entry.as_str())
}

/// Rewinds an open [`VlcDir`] back to the beginning (`vlc_rewinddir`).
pub fn vlc_rewinddir(dir: &mut VlcDir) {
    if let Some(path) = dir.path.as_deref() {
        if let Ok(fresh) = read_dir_entries(path) {
            dir.entries = fresh;
        }
    }
    dir.cursor = 0;
}

/// Closes a [`VlcDir`] handle (`vlc_closedir`).
pub fn vlc_closedir(dir: VlcDir) {
    drop(dir);
}

/// Loads, filters, and optionally sorts entries from an open [`VlcDir`].
///
/// Mirrors `vlc_loaddir(dir, namelist, select, compar)`.
pub fn vlc_loaddir(
    dir: &mut VlcDir,
    select: Option<&dyn Fn(&str) -> bool>,
    compar: Option<&dyn Fn(&str, &str) -> Ordering>,
) -> VlcResult<Vec<String>> {
    vlc_rewinddir(dir);

    let mut list = Vec::new();
    while let Some(entry) = vlc_readdir(dir) {
        let keep = match select {
            Some(pred) => pred(entry),
            None => true,
        };
        if keep {
            list.push(entry.to_owned());
        }
    }

    if let Some(cmp) = compar {
        if !list.is_empty() {
            list.sort_by(|a, b| cmp(a.as_str(), b.as_str()));
        }
    }

    Ok(list)
}

/// Selects and optionally sorts file entries from a directory path.
///
/// Mirrors `vlc_scandir(dirname, namelist, select, compar)`.
pub fn vlc_scandir(
    dirname: impl AsRef<Path>,
    select: Option<&dyn Fn(&str) -> bool>,
    compar: Option<&dyn Fn(&str, &str) -> Ordering>,
) -> VlcResult<Vec<String>> {
    let mut dir = vlc_opendir(dirname)?;
    let result = vlc_loaddir(&mut dir, select, compar);
    vlc_closedir(dir);
    result
}

fn next_rand_bytes(buf: &mut [u8; MKSTEMP_SUFFIX_LEN]) {
    let seq = MKSTEMP_SEQ.fetch_add(1, AtomicOrdering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let pid = u64::from(std::process::id());
    let hasher_seed = RandomState::new().build_hasher().finish();

    let mut x = hasher_seed
        ^ nanos.wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ pid.wrapping_shl(32)
        ^ seq.wrapping_mul(0xBF58_476D_1CE4_E5B9);

    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;

    buf.copy_from_slice(&x.to_le_bytes()[..MKSTEMP_SUFFIX_LEN]);
}

/// Creates a unique temporary file from a template ending in `"XXXXXX"`.
///
/// Mutates `template` in place with the generated 6-character suffix and opens
/// the file exclusively for reading and writing (`O_CREAT | O_EXCL | O_RDWR`,
/// mode `0600` on Unix).
///
/// Mirrors `int vlc_mkstemp(char *template)`.
pub fn vlc_mkstemp(template: &mut String) -> VlcResult<File> {
    if !template.ends_with(MKSTEMP_SUFFIX) {
        return Err(VlcError::InvalidArg(
            "vlc_mkstemp template must end with \"XXXXXX\"".to_string(),
        ));
    }

    let prefix_len = template.len() - MKSTEMP_SUFFIX_LEN;
    let nbytes = MKSTEMP_ALPHABET.len();

    for _ in 0..MKSTEMP_MAX_ATTEMPTS {
        let mut rand_bytes = [0u8; MKSTEMP_SUFFIX_LEN];
        next_rand_bytes(&mut rand_bytes);

        template.truncate(prefix_len);
        for &b in &rand_bytes {
            let ch = MKSTEMP_ALPHABET[usize::from(b) % nbytes] as char;
            template.push(ch);
        }

        let mut opts = OpenOptions::new();
        opts.read(true).write(true).create_new(true);
        #[cfg(unix)]
        opts.mode(0o600);

        match opts.open(Path::new(template.as_str())) {
            Ok(file) => return Ok(file),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(VlcError::Io(e.to_string())),
        }
    }

    Err(VlcError::Io(format!(
        "failed to create unique temporary file after {MKSTEMP_MAX_ATTEMPTS} attempts"
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    fn unique_test_dir(tag: &str) -> PathBuf {
        let seq = MKSTEMP_SEQ.fetch_add(1, AtomicOrdering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "mediastrike_vlc_fs_{tag}_{}_{}",
            std::process::id(),
            seq
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create test directory");
        dir
    }

    #[test]
    fn test_parse_fopen_mode() {
        let r = parse_fopen_mode("rb");
        assert_eq!(r.access, VlcAccessMode::ReadOnly);
        assert!(!r.create && !r.append && !r.truncate && !r.exclusive);
        assert!(r.binary && !r.text);

        let r_plus = parse_fopen_mode("r+t");
        assert_eq!(r_plus.access, VlcAccessMode::ReadWrite);
        assert!(!r_plus.create && !r_plus.binary && r_plus.text);

        let wx = parse_fopen_mode("w+x");
        assert_eq!(wx.access, VlcAccessMode::ReadWrite);
        assert!(wx.create && wx.truncate && wx.exclusive && !wx.append);

        let a = parse_fopen_mode("a");
        assert_eq!(a.access, VlcAccessMode::WriteOnly);
        assert!(a.create && a.append && !a.truncate);

        let empty = parse_fopen_mode("");
        assert_eq!(empty.access, VlcAccessMode::ReadOnly);
        assert!(!empty.create && !empty.binary && !empty.text);
    }

    #[test]
    fn test_vlc_fopen_write_excl_append_read() {
        let dir = unique_test_dir("fopen");
        let file_path = dir.join("sample.txt");

        {
            let mut f = vlc_fopen(&file_path, "wx").expect("create new file");
            f.write_all(b"hello").expect("write initial bytes");
        }

        // Exclusive open on an existing file must fail.
        assert!(matches!(vlc_fopen(&file_path, "wx"), Err(VlcError::Io(_))));

        {
            let mut f = vlc_fopen(&file_path, "ab").expect("append bytes");
            f.write_all(b" vlc").expect("write appended bytes");
        }

        {
            let mut f = vlc_fopen(&file_path, "rb").expect("read back");
            let mut contents = String::new();
            f.read_to_string(&mut contents).expect("read string");
            assert_eq!(contents, "hello vlc");
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_vlc_loaddir_and_scandir() {
        let dir = unique_test_dir("scandir");
        for name in ["beta.txt", "alpha.txt", "gamma.log"] {
            File::create(dir.join(name)).expect("create entry");
        }

        let mut handle = vlc_opendir(&dir).expect("opendir");
        assert_eq!(handle.len(), 3);
        assert!(vlc_readdir(&mut handle).is_some());

        // Filter only .txt files and sort in reverse order.
        let txt_filter = |name: &str| name.ends_with(".txt");
        let rev_cmp = |a: &str, b: &str| b.cmp(a);
        let filtered =
            vlc_loaddir(&mut handle, Some(&txt_filter), Some(&rev_cmp)).expect("loaddir");
        assert_eq!(filtered, vec!["beta.txt", "alpha.txt"]);
        vlc_closedir(handle);

        let asc_cmp = |a: &str, b: &str| a.cmp(b);
        let all = vlc_scandir(&dir, None, Some(&asc_cmp)).expect("scandir");
        assert_eq!(all, vec!["alpha.txt", "beta.txt", "gamma.log"]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_vlc_mkstemp_validation_and_creation() {
        assert_eq!(MKSTEMP_ALPHABET.len(), 64);

        for invalid in ["", "short", "prefix_XXXXX", "prefix_XXXXXX_extra"] {
            let mut bad = invalid.to_string();
            assert!(matches!(vlc_mkstemp(&mut bad), Err(VlcError::InvalidArg(_))));
        }

        let dir = unique_test_dir("mkstemp");
        let prefix = dir.join("tmp_");

        let mut tmpl1 = format!("{}XXXXXX", prefix.display());
        let mut f1 = vlc_mkstemp(&mut tmpl1).expect("mkstemp #1");
        f1.write_all(b"ok").expect("write temp file");
        drop(f1);

        let mut tmpl2 = format!("{}XXXXXX", prefix.display());
        let f2 = vlc_mkstemp(&mut tmpl2).expect("mkstemp #2");
        drop(f2);

        assert_ne!(tmpl1, tmpl2);
        assert!(!tmpl1.ends_with("XXXXXX"));
        assert!(Path::new(&tmpl1).exists());
        assert!(Path::new(&tmpl2).exists());

        for tmpl in [&tmpl1, &tmpl2] {
            let suffix = &tmpl[tmpl.len() - MKSTEMP_SUFFIX_LEN..];
            assert!(suffix.bytes().all(|b| MKSTEMP_ALPHABET.contains(&b)));
        }

        let _ = fs::remove_dir_all(&dir);
    }
}
