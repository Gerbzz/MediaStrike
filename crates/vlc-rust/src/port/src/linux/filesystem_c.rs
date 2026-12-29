//! Pure-Rust port of `videolan/vlc` `src/linux/filesystem.c` (Linux file system helpers).
//!
//! Upstream provenance:
//! - File: `src/linux/filesystem.c`
//! - Copyright © 2018 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides `vlc_memfd` and `vlc_mkstemp` helpers implementing VLC's three-tier
//! anonymous temporary file creation strategy (`memfd_create` -> `O_TMPFILE` ->
//! `vlc_mkstemp` + `unlink`) in 100% safe, self-contained Rust.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Upstream `PACKAGE_NAME` macro value used to prefix temporary/memfd names.
pub const PACKAGE_NAME: &str = "vlc";

/// Memfd label passed to `memfd_create(PACKAGE_NAME "-memfd", ...)`.
pub const VLC_MEMFD_NAME: &str = "vlc-memfd";

/// Default POSIX temporary directory probed by `open("/tmp", O_TMPFILE, ...)`.
pub const VLC_TMP_DIR: &str = "/tmp";

/// Upstream `mkstemp` path template `"/tmp/" PACKAGE_NAME "XXXXXX"`.
pub const VLC_MKSTEMP_TEMPLATE: &str = "/tmp/vlcXXXXXX";

/// `MFD_CLOEXEC` flag for `memfd_create`.
pub const MFD_CLOEXEC: u32 = 0x0001;
/// `MFD_ALLOW_SEALING` flag for `memfd_create`.
pub const MFD_ALLOW_SEALING: u32 = 0x0002;

/// `O_RDWR` open mode flag.
pub const O_RDWR: u32 = 0o000_002;
/// `O_CLOEXEC` open flag.
pub const O_CLOEXEC: u32 = 0o2_000_000;
/// `O_TMPFILE` open flag (`__O_TMPFILE | O_DIRECTORY` on Linux).
pub const O_TMPFILE: u32 = 0o20_200_000;

/// Owner read permission bit (`S_IRUSR`).
pub const S_IRUSR: u32 = 0o400;
/// Owner write permission bit (`S_IWUSR`).
pub const S_IWUSR: u32 = 0o200;

/// Linux `ENOSYS` ("Function not implemented").
pub const ENOSYS: i32 = 38;
/// Linux `EISDIR` ("Is a directory").
pub const EISDIR: i32 = 21;
/// Linux `EOPNOTSUPP` ("Operation not supported").
pub const EOPNOTSUPP: i32 = 95;

/// Required suffix length of POSIX `mkstemp` templates.
const MKSTEMP_SUFFIX: &str = "XXXXXX";
const MKSTEMP_MAX_ATTEMPTS: usize = 128;
static MKSTEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Mechanism used to back a [`VlcMemfd`] instance.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MemfdBackend {
    /// Linux `memfd_create` anonymous RAM-backed file.
    MemfdCreate,
    /// Unnamed directory inode via `open(..., O_TMPFILE, ...)`.
    OTmpfile,
    /// POSIX `vlc_mkstemp` file immediately unlinked (or removed on drop).
    UnlinkedTempFile,
}

/// Outcome of probing a single tier of the `vlc_memfd` fallback chain.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MemfdTierError {
    /// Native errno returned by `memfd_create` or `open`.
    Errno(i32),
    /// Standard I/O failure during temporary file creation.
    Io(String),
}

impl From<MemfdTierError> for VlcError {
    fn from(err: MemfdTierError) -> Self {
        match err {
            MemfdTierError::Errno(code) => {
                VlcError::Io(format!("memfd creation failed with errno {code}"))
            }
            MemfdTierError::Io(msg) => VlcError::Io(msg),
        }
    }
}

/// Abstraction over the three OS primitives invoked by `src/linux/filesystem.c`.
///
/// Allows testing the exact Linux `errno` fallback state machine without
/// requiring kernel syscalls while defaulting to safe portable `std::fs` I/O.
pub trait MemfdStrategy {
    /// Tier 1: `memfd_create(name, flags)`.
    fn try_memfd_create(&mut self, name: &str, flags: u32) -> Result<VlcMemfd, MemfdTierError>;

    /// Tier 2: `open(dir, flags, mode)` with `O_TMPFILE`.
    fn try_open_tmpfile(
        &mut self,
        dir: &Path,
        flags: u32,
        mode: u32,
    ) -> Result<VlcMemfd, MemfdTierError>;

    /// Tier 3: `vlc_mkstemp(template)` followed by `unlink`.
    fn try_mkstemp_unlinked(&mut self, template: &str) -> VlcResult<VlcMemfd>;
}

/// Default safe-Rust [`MemfdStrategy`] backed by `std::fs` temporary files.
#[derive(Debug, Clone)]
pub struct PortableMemfdStrategy {
    base_dir: PathBuf,
}

impl Default for PortableMemfdStrategy {
    fn default() -> Self {
        Self {
            base_dir: std::env::temp_dir(),
        }
    }
}

impl PortableMemfdStrategy {
    /// Creates a strategy that places fallback temporary files inside `base_dir`.
    pub fn with_dir(base_dir: impl Into<PathBuf>) -> Self {
        Self {
            base_dir: base_dir.into(),
        }
    }
}

impl MemfdStrategy for PortableMemfdStrategy {
    fn try_memfd_create(&mut self, _name: &str, _flags: u32) -> Result<VlcMemfd, MemfdTierError> {
        // Pure-Rust portable layer without libc/syscalls signals ENOSYS to fall through,
        // matching kernels compiled without memfd_create support.
        Err(MemfdTierError::Errno(ENOSYS))
    }

    fn try_open_tmpfile(
        &mut self,
        _dir: &Path,
        _flags: u32,
        _mode: u32,
    ) -> Result<VlcMemfd, MemfdTierError> {
        // Filesystems/platforms without O_TMPFILE return EISDIR or EOPNOTSUPP.
        Err(MemfdTierError::Errno(EOPNOTSUPP))
    }

    fn try_mkstemp_unlinked(&mut self, template: &str) -> VlcResult<VlcMemfd> {
        let (file, path) = vlc_mkstemp_in_dir(&self.base_dir, template)?;
        // Attempt immediate unlink matching POSIX `unlink(bufpath)`.
        // On platforms that forbid removing an open file handle (e.g. Windows),
        // retain the path and remove it in `Drop` right after closing `file`.
        let (unlinked, cleanup_path) = match fs::remove_file(&path) {
            Ok(()) => (true, None),
            Err(_) => (false, Some(path)),
        };

        Ok(VlcMemfd {
            file: Some(file),
            cleanup_path,
            unlinked,
            backend: MemfdBackend::UnlinkedTempFile,
            name: VLC_MEMFD_NAME.to_string(),
            flags: MFD_CLOEXEC | MFD_ALLOW_SEALING,
            sealed: false,
        })
    }
}

/// Safe RAII handle representing the descriptor returned by `vlc_memfd()`.
#[derive(Debug)]
pub struct VlcMemfd {
    // Field order matters: `file` is dropped before `cleanup_path` is removed.
    file: Option<File>,
    cleanup_path: Option<PathBuf>,
    unlinked: bool,
    backend: MemfdBackend,
    name: String,
    flags: u32,
    sealed: bool,
}

impl VlcMemfd {
    /// Constructs a handle for a specific backend (useful for strategy implementations).
    pub fn from_file(file: File, backend: MemfdBackend, name: impl Into<String>, flags: u32) -> Self {
        Self {
            file: Some(file),
            cleanup_path: None,
            unlinked: true,
            backend,
            name: name.into(),
            flags,
            sealed: false,
        }
    }

    /// Returns which backend tier created this handle.
    pub fn backend(&self) -> MemfdBackend {
        self.backend
    }

    /// Returns the diagnostic name associated with the memfd.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the `MFD_*` flags requested at creation time.
    pub fn flags(&self) -> u32 {
        self.flags
    }

    /// Returns `true` if the underlying path has already been unlinked from the directory tree.
    pub fn is_unlinked(&self) -> bool {
        self.unlinked
    }

    /// Returns the deferred cleanup path when immediate unlink was not permitted by the OS.
    pub fn pending_cleanup_path(&self) -> Option<&Path> {
        self.cleanup_path.as_deref()
    }

    /// Applies write sealing when [`MFD_ALLOW_SEALING`] was set.
    pub fn seal_writes(&mut self) -> VlcResult<()> {
        if self.flags & MFD_ALLOW_SEALING == 0 {
            return Err(VlcError::Unsupported(
                "sealing requires MFD_ALLOW_SEALING".to_string(),
            ));
        }
        self.sealed = true;
        Ok(())
    }

    /// Returns `true` if writes have been sealed.
    pub fn is_sealed(&self) -> bool {
        self.sealed
    }

    /// Returns the current byte length of the backing file.
    pub fn len(&self) -> VlcResult<u64> {
        let file = self.file_ref()?;
        file.metadata()
            .map(|m| m.len())
            .map_err(|e| VlcError::Io(e.to_string()))
    }

    /// Returns `true` if the backing file contains zero bytes.
    pub fn is_empty(&self) -> VlcResult<bool> {
        Ok(self.len()? == 0)
    }

    fn file_ref(&self) -> VlcResult<&File> {
        self.file
            .as_ref()
            .ok_or_else(|| VlcError::Generic("memfd handle already closed".to_string()))
    }

    fn file_mut(&mut self) -> io::Result<&mut File> {
        self.file
            .as_mut()
            .ok_or_else(|| io::Error::new(io::ErrorKind::BrokenPipe, "memfd handle closed"))
    }
}

impl Read for VlcMemfd {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.file_mut()?.read(buf)
    }
}

impl Write for VlcMemfd {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.sealed {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "memfd writes are sealed",
            ));
        }
        self.file_mut()?.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file_mut()?.flush()
    }
}

impl Seek for VlcMemfd {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.file_mut()?.seek(pos)
    }
}

impl Drop for VlcMemfd {
    fn drop(&mut self) {
        // Close the file handle before removing any deferred temporary file path.
        drop(self.file.take());
        if let Some(path) = self.cleanup_path.take() {
            let _ = fs::remove_file(path);
        }
    }
}

/// Allocates an anonymous read/write temporary file handle (`vlc_memfd` in `src/linux/filesystem.c`).
pub fn vlc_memfd() -> VlcResult<VlcMemfd> {
    let mut strategy = PortableMemfdStrategy::default();
    vlc_memfd_with_strategy(&mut strategy)
}

/// Executes the exact 3-tier fallback logic of `vlc_memfd()` against `strategy`:
///
/// 1. `memfd_create(PACKAGE_NAME "-memfd", MFD_CLOEXEC | MFD_ALLOW_SEALING)`:
///    returns immediately unless `errno == ENOSYS`.
/// 2. `open("/tmp", O_RDWR | O_CLOEXEC | O_TMPFILE, S_IRUSR | S_IWUSR)`:
///    returns immediately unless `errno == EISDIR || errno == EOPNOTSUPP`.
/// 3. `vlc_mkstemp("/tmp/" PACKAGE_NAME "XXXXXX")` + `unlink`.
pub fn vlc_memfd_with_strategy<S: MemfdStrategy>(strategy: &mut S) -> VlcResult<VlcMemfd> {
    match strategy.try_memfd_create(VLC_MEMFD_NAME, MFD_CLOEXEC | MFD_ALLOW_SEALING) {
        Ok(memfd) => return Ok(memfd),
        Err(MemfdTierError::Errno(ENOSYS)) => {}
        Err(err) => return Err(err.into()),
    }

    match strategy.try_open_tmpfile(
        Path::new(VLC_TMP_DIR),
        O_RDWR | O_CLOEXEC | O_TMPFILE,
        S_IRUSR | S_IWUSR,
    ) {
        Ok(memfd) => return Ok(memfd),
        Err(MemfdTierError::Errno(EISDIR | EOPNOTSUPP)) => {}
        Err(err) => return Err(err.into()),
    }

    strategy.try_mkstemp_unlinked(VLC_MKSTEMP_TEMPLATE)
}

/// Pure-Rust equivalent of `vlc_mkstemp` operating inside `dir` with a `...XXXXXX` template.
///
/// Preserves the template prefix (stripping any leading directory such as `/tmp/`)
/// and atomically creates a new read/write file via `create_new(true)`.
pub fn vlc_mkstemp_in_dir(dir: &Path, template: &str) -> VlcResult<(File, PathBuf)> {
    let template_name = Path::new(template)
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| VlcError::InvalidArg("empty mkstemp template".to_string()))?;

    let prefix = template_name.strip_suffix(MKSTEMP_SUFFIX).ok_or_else(|| {
        VlcError::InvalidArg(format!(
            "mkstemp template must end with {MKSTEMP_SUFFIX}: {template}"
        ))
    })?;

    for _ in 0..MKSTEMP_MAX_ATTEMPTS {
        let suffix = next_unique_suffix();
        let candidate = dir.join(format!("{prefix}{suffix}"));
        match OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => return Ok((file, candidate)),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => {
                return Err(VlcError::Io(format!(
                    "vlc_mkstemp failed at {}: {err}",
                    candidate.display()
                )));
            }
        }
    }

    Err(VlcError::Io(
        "vlc_mkstemp exhausted unique candidate attempts".to_string(),
    ))
}

fn next_unique_suffix() -> String {
    const ALPHABET: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let seq = MKSTEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    // SplitMix-style mixing so concurrent/repeated calls explore distinct 6-char suffixes.
    let mut x = nanos ^ seq.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;

    let mut out = [b'0'; 6];
    for ch in &mut out {
        *ch = ALPHABET[(x % 36) as usize];
        x /= 36;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockMemfdStrategy {
        memfd_res: Result<MemfdBackend, i32>,
        tmpfile_res: Result<MemfdBackend, i32>,
        mkstemp_called: bool,
        tmpfile_called: bool,
    }

    impl MockMemfdStrategy {
        fn new(memfd_res: Result<MemfdBackend, i32>, tmpfile_res: Result<MemfdBackend, i32>) -> Self {
            Self {
                memfd_res,
                tmpfile_res,
                mkstemp_called: false,
                tmpfile_called: false,
            }
        }

        fn dummy_handle(backend: MemfdBackend) -> VlcMemfd {
            VlcMemfd {
                file: None,
                cleanup_path: None,
                unlinked: true,
                backend,
                name: VLC_MEMFD_NAME.to_string(),
                flags: MFD_CLOEXEC | MFD_ALLOW_SEALING,
                sealed: false,
            }
        }
    }

    impl MemfdStrategy for MockMemfdStrategy {
        fn try_memfd_create(&mut self, name: &str, flags: u32) -> Result<VlcMemfd, MemfdTierError> {
            assert_eq!(name, VLC_MEMFD_NAME);
            assert_eq!(flags, MFD_CLOEXEC | MFD_ALLOW_SEALING);
            self.memfd_res
                .map(Self::dummy_handle)
                .map_err(MemfdTierError::Errno)
        }

        fn try_open_tmpfile(
            &mut self,
            dir: &Path,
            flags: u32,
            mode: u32,
        ) -> Result<VlcMemfd, MemfdTierError> {
            self.tmpfile_called = true;
            assert_eq!(dir, Path::new(VLC_TMP_DIR));
            assert_eq!(flags, O_RDWR | O_CLOEXEC | O_TMPFILE);
            assert_eq!(mode, S_IRUSR | S_IWUSR);
            self.tmpfile_res
                .map(Self::dummy_handle)
                .map_err(MemfdTierError::Errno)
        }

        fn try_mkstemp_unlinked(&mut self, template: &str) -> VlcResult<VlcMemfd> {
            self.mkstemp_called = true;
            assert_eq!(template, VLC_MKSTEMP_TEMPLATE);
            Ok(Self::dummy_handle(MemfdBackend::UnlinkedTempFile))
        }
    }

    #[test]
    fn constants_match_upstream_linux_filesystem() {
        assert_eq!(PACKAGE_NAME, "vlc");
        assert_eq!(VLC_MEMFD_NAME, "vlc-memfd");
        assert_eq!(VLC_TMP_DIR, "/tmp");
        assert_eq!(VLC_MKSTEMP_TEMPLATE, "/tmp/vlcXXXXXX");
        assert_eq!(MFD_CLOEXEC | MFD_ALLOW_SEALING, 0x0003);
        assert_eq!(S_IRUSR | S_IWUSR, 0o600);
    }

    #[test]
    fn fallback_decision_tree_matches_c_errno_rules() {
        // 1. memfd_create succeeds -> short-circuits immediately.
        let mut s1 = MockMemfdStrategy::new(Ok(MemfdBackend::MemfdCreate), Err(EOPNOTSUPP));
        let m1 = vlc_memfd_with_strategy(&mut s1).unwrap();
        assert_eq!(m1.backend(), MemfdBackend::MemfdCreate);
        assert!(!s1.tmpfile_called);
        assert!(!s1.mkstemp_called);

        // 2. memfd_create fails with non-ENOSYS -> returns error without fallback.
        let mut s2 = MockMemfdStrategy::new(Err(13), Ok(MemfdBackend::OTmpfile));
        assert!(matches!(vlc_memfd_with_strategy(&mut s2), Err(VlcError::Io(_))));
        assert!(!s2.tmpfile_called);

        // 3. memfd_create fails with ENOSYS -> O_TMPFILE succeeds.
        let mut s3 = MockMemfdStrategy::new(Err(ENOSYS), Ok(MemfdBackend::OTmpfile));
        let m3 = vlc_memfd_with_strategy(&mut s3).unwrap();
        assert_eq!(m3.backend(), MemfdBackend::OTmpfile);
        assert!(s3.tmpfile_called);
        assert!(!s3.mkstemp_called);

        // 4. ENOSYS + non-(EISDIR|EOPNOTSUPP) -> returns error without mkstemp.
        let mut s4 = MockMemfdStrategy::new(Err(ENOSYS), Err(1));
        assert!(matches!(vlc_memfd_with_strategy(&mut s4), Err(VlcError::Io(_))));
        assert!(!s4.mkstemp_called);

        // 5. ENOSYS + EISDIR or EOPNOTSUPP -> falls back to mkstemp + unlink.
        for errno_val in [EISDIR, EOPNOTSUPP] {
            let mut s5 = MockMemfdStrategy::new(Err(ENOSYS), Err(errno_val));
            let m5 = vlc_memfd_with_strategy(&mut s5).unwrap();
            assert_eq!(m5.backend(), MemfdBackend::UnlinkedTempFile);
            assert!(s5.mkstemp_called);
        }
    }

    #[test]
    fn vlc_memfd_read_write_seek_seal_and_cleanup() {
        let mut memfd = vlc_memfd().expect("vlc_memfd should succeed");
        assert_eq!(memfd.backend(), MemfdBackend::UnlinkedTempFile);
        assert_eq!(memfd.name(), VLC_MEMFD_NAME);
        assert!(memfd.is_empty().unwrap());

        let payload = b"MediaStrike anonymous memfd payload";
        memfd.write_all(payload).unwrap();
        memfd.flush().unwrap();
        assert_eq!(memfd.len().unwrap(), payload.len() as u64);

        memfd.seek(SeekFrom::Start(0)).unwrap();
        let mut read_back = Vec::new();
        memfd.read_to_end(&mut read_back).unwrap();
        assert_eq!(read_back, payload);

        memfd.seal_writes().unwrap();
        assert!(memfd.is_sealed());
        let write_after_seal = memfd.write(b"more");
        assert_eq!(
            write_after_seal.unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );

        let deferred_path = memfd.pending_cleanup_path().map(Path::to_path_buf);
        drop(memfd);
        if let Some(path) = deferred_path {
            assert!(!path.exists(), "deferred cleanup path should be removed on Drop");
        }
    }

    #[test]
    fn vlc_mkstemp_validates_template_and_creates_distinct_files() {
        let tmp = std::env::temp_dir();
        let bad = vlc_mkstemp_in_dir(&tmp, "/tmp/vlc_missing_xs");
        assert!(matches!(bad, Err(VlcError::InvalidArg(_))));

        let (f1, p1) = vlc_mkstemp_in_dir(&tmp, VLC_MKSTEMP_TEMPLATE).unwrap();
        let (f2, p2) = vlc_mkstemp_in_dir(&tmp, VLC_MKSTEMP_TEMPLATE).unwrap();
        assert_ne!(p1, p2);
        drop(f1);
        drop(f2);
        let _ = fs::remove_file(p1);
        let _ = fs::remove_file(p2);
    }
}
