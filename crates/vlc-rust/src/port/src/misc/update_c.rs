//! Pure-Rust port of `videolan/vlc` `src/misc/update.c`.
//!
//! VLC update checking, status-file parsing, OpenPGP signature verification
//! orchestration, and binary download management.
//!
//! Upstream provenance:
//! - File: `src/misc/update.c` (and accompanying declarations from
//!   `src/misc/update.h` and `include/vlc_update.h`)
//! - Copyright (C) 2005-2008 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//!   (GPL-2.0-or-later)

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use crate::prelude::*;

/// Production VLC update status URL (`NDEBUG`).
pub const UPDATE_VLC_STATUS_URL: &str = "https://update.videolan.org/vlc/status";

/// Test VLC update status URL (`!NDEBUG`).
pub const UPDATE_VLC_STATUS_TEST_URL: &str = "https://update-test.videolan.org/vlc/status";

/// Maximum accepted status file size (`UINT16_MAX` in upstream `GetUpdateFile`).
pub const MAX_STATUS_FILE_SIZE: usize = u16::MAX as usize;

/// Chunk size used when downloading update payloads (`1 << 10` bytes).
pub const DOWNLOAD_CHUNK_SIZE: usize = 1 << 10;

/// OpenPGP packet types (`src/misc/update.h`).
pub const SIGNATURE_PACKET: u8 = 0x02;
pub const PUBLIC_KEY_PACKET: u8 = 0x06;
pub const USER_ID_PACKET: u8 = 0x0d;

/// OpenPGP signature types (`src/misc/update.h`).
pub const BINARY_SIGNATURE: u8 = 0x00;
pub const TEXT_SIGNATURE: u8 = 0x01;
pub const GENERIC_KEY_SIGNATURE: u8 = 0x10;
pub const PERSONA_KEY_SIGNATURE: u8 = 0x11;
pub const CASUAL_KEY_SIGNATURE: u8 = 0x12;
pub const POSITIVE_KEY_SIGNATURE: u8 = 0x13;

/// OpenPGP signature subpacket types (`src/misc/update.h`).
pub const ISSUER_SUBPACKET: u8 = 0x10;

/// Target platform selector used to construct platform-specific status URLs.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TargetPlatform {
    WinArm64,
    WinX64,
    WinX86,
    Other,
}

impl TargetPlatform {
    /// Detect the compile-time target platform (matching `#ifdef _WIN32` / `_WIN64` / `_M_ARM64`).
    pub const fn current() -> Self {
        #[cfg(all(target_os = "windows", target_arch = "aarch64"))]
        {
            Self::WinArm64
        }
        #[cfg(all(target_os = "windows", target_pointer_width = "64", not(target_arch = "aarch64")))]
        {
            Self::WinX64
        }
        #[cfg(all(target_os = "windows", target_pointer_width = "32"))]
        {
            Self::WinX86
        }
        #[cfg(not(target_os = "windows"))]
        {
            Self::Other
        }
    }

    /// Suffix appended to `UPDATE_VLC_STATUS_URL` in `GetUpdateFile`.
    pub const fn status_url_suffix(self) -> &'static str {
        match self {
            Self::WinArm64 => "-win-arm64",
            Self::WinX64 => "-win-x64",
            Self::WinX86 => "-win-x86",
            Self::Other => "",
        }
    }
}

/// Build the platform-specific status URL from a base status URL.
pub fn status_url_for_platform(base_url: &str, platform: TargetPlatform) -> String {
    let suffix = platform.status_url_suffix();
    if suffix.is_empty() {
        base_url.to_string()
    } else {
        format!("{base_url}{suffix}")
    }
}

/// Describes an available VLC release (`update_release_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct UpdateRelease {
    pub major: i32,
    pub minor: i32,
    pub revision: i32,
    pub extra: i32,
    pub url: Option<String>,
    pub desc: Option<String>,
}

impl UpdateRelease {
    /// Reset all release fields (`EmptyRelease`).
    pub fn empty(&mut self) {
        self.major = 0;
        self.minor = 0;
        self.revision = 0;
        self.extra = 0;
        self.url = None;
        self.desc = None;
    }
}

/// Current installed VLC version tuple (`PACKAGE_VERSION_*`) for upgrade checks.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct PackageVersion {
    pub major: i32,
    pub minor: i32,
    pub revision: i32,
    pub extra: i32,
    pub is_dev: bool,
}

impl PackageVersion {
    pub const fn new(major: i32, minor: i32, revision: i32, extra: i32, is_dev: bool) -> Self {
        Self {
            major,
            minor,
            revision,
            extra,
            is_dev,
        }
    }
}

/// OpenPGP public key packet (`public_key_packet_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct PublicKeyPacket {
    pub version: u8,
    pub timestamp: [u8; 4],
    pub algo: u8,
    pub key_data: Vec<u8>,
}

/// OpenPGP signature packet (`signature_packet_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SignaturePacket {
    pub version: u8,
    pub sig_type: u8,
    pub public_key_algo: u8,
    pub digest_algo: u8,
    pub hash_verification: [u8; 2],
    pub issuer_longid: [u8; 8],
    pub hashed_data: Vec<u8>,
    pub unhashed_data: Vec<u8>,
    pub timestamp: u32,
    pub mpi_r: Vec<u8>,
    pub mpi_s: Vec<u8>,
}

/// OpenPGP public key container (`public_key_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct PublicKey {
    pub longid: [u8; 8],
    pub username: Option<String>,
    pub key: PublicKeyPacket,
    pub sig: SignaturePacket,
}

/// Opaque progress dialog identifier (`vlc_dialog_id`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct DialogId(pub u64);

/// Read-only stream abstraction mirroring `stream_t` operations used by `update.c`.
pub trait UpdateStream: Send {
    /// Query stream byte length (`vlc_stream_GetSize`).
    fn size(&mut self) -> VlcResult<u64>;

    /// Read up to `buf.len()` bytes (`vlc_stream_Read`). Returns `0` on EOF.
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;
}

/// Backend services required by `Update` (network streams, OpenPGP crypto, and UI dialogs).
pub trait UpdateBackend: Send + Sync {
    /// Open a stream for `url` (`vlc_stream_NewURL`).
    fn open_stream(&self, url: &str) -> VlcResult<Box<dyn UpdateStream>>;

    /// Download and parse the `.asc` signature associated with `url` (`download_signature`).
    fn download_signature(&self, url: &str) -> VlcResult<SignaturePacket>;

    /// Download a newer public key signed by `signature_issuer` (`download_key`).
    fn download_key(&self, longid: &[u8; 8], signature_issuer: &[u8; 8]) -> VlcResult<PublicKey>;

    /// Return the embedded VideoLAN public key bytes and 8-byte long key ID.
    fn embedded_public_key(&self) -> (&[u8], [u8; 8]);

    /// Parse raw OpenPGP public key bytes (`parse_public_key`).
    fn parse_public_key(
        &self,
        key_data: &[u8],
        sig_issuer: Option<&[u8; 8]>,
    ) -> VlcResult<PublicKey>;

    /// Compute the digest of a public key packet for verification (`hash_from_public_key`).
    fn hash_from_public_key(&self, pkey: &PublicKey) -> VlcResult<Vec<u8>>;

    /// Compute the digest of status-file text for verification (`hash_from_text`).
    fn hash_from_text(&self, text: &str, sig: &SignaturePacket) -> VlcResult<Vec<u8>>;

    /// Compute the digest of a downloaded file for verification (`hash_from_file`).
    fn hash_from_file(&self, file_path: &Path, sig: &SignaturePacket) -> VlcResult<Vec<u8>>;

    /// Verify an OpenPGP signature against `key` and `hash` (`verify_signature`).
    fn verify_signature(
        &self,
        sig: &SignaturePacket,
        key: &PublicKeyPacket,
        hash: &[u8],
    ) -> VlcResult<()>;

    /// Display a fatal wait dialog (`dialog_FatalWait`).
    fn dialog_fatal(&self, _title: &str, _message: &str) {}

    /// Display a progress dialog (`vlc_dialog_display_progress`).
    fn dialog_display_progress(&self, _url: &str, _total_str: &str) -> Option<DialogId> {
        Some(DialogId(1))
    }

    /// Query whether the user cancelled the progress dialog (`vlc_dialog_is_cancelled`).
    fn dialog_is_cancelled(&self, _id: DialogId) -> bool {
        false
    }

    /// Update progress dialog percentage and formatted text (`vlc_dialog_update_progress_text`).
    fn dialog_update_progress(
        &self,
        _id: DialogId,
        _progress: f32,
        _url: &str,
        _downloaded_str: &str,
        _total_str: &str,
    ) {
    }

    /// Release/close the progress dialog (`vlc_dialog_release`).
    fn dialog_release(&self, _id: DialogId) {}

    /// Prompt whether to launch the downloaded installer and handle execution.
    fn prompt_install(&self, _dest_file: &Path) -> bool {
        false
    }

    /// Log diagnostic message (`msg_Dbg` / `msg_Info` / `msg_Warn` / `msg_Err`).
    fn log(&self, _level: LogLevel, _message: &str) {}
}

/// Log severity level matching VLC message macros.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

/// Parse a C `%i`-formatted integer prefix (decimal, `0x` hex, `0` octal, optional sign).
fn scan_c_int(input: &str) -> Option<(i32, &str)> {
    let s = input.trim_start();
    if s.is_empty() {
        return None;
    }

    let (neg, rest) = if let Some(r) = s.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (false, r)
    } else {
        (false, s)
    };

    let (radix, digits_str) = if let Some(r) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
        if r.bytes().next().is_some_and(|b| b.is_ascii_hexdigit()) {
            (16, r)
        } else {
            // C sscanf `%i` stops after '0' if 'x' is not followed by a hex digit.
            return Some((0, &rest[1..]));
        }
    } else if rest.starts_with('0') {
        (8, rest)
    } else {
        (10, rest)
    };

    let mut end = 0usize;
    for (idx, b) in digits_str.bytes().enumerate() {
        let valid = match radix {
            8 => (b'0'..=b'7').contains(&b),
            10 => b.is_ascii_digit(),
            16 => b.is_ascii_hexdigit(),
            _ => false,
        };
        if !valid {
            break;
        }
        end = idx + 1;
    }

    if end == 0 {
        return None;
    }

    let val = i64::from_str_radix(&digits_str[..end], radix).ok()?;
    let signed = if neg { -val } else { val };
    let clamped = i32::try_from(signed).ok()?;
    Some((clamped, &digits_str[end..]))
}

/// Parse a status file version line matching `sscanf("%i.%i.%i.%i", ...)`.
pub fn parse_version_line(line: &str) -> VlcResult<(i32, i32, i32, i32)> {
    let (major, r1) = scan_c_int(line)
        .ok_or_else(|| VlcError::InvalidArg("update version false formatted".into()))?;
    let r1 = r1
        .strip_prefix('.')
        .ok_or_else(|| VlcError::InvalidArg("update version false formatted".into()))?;
    let (minor, r2) = scan_c_int(r1)
        .ok_or_else(|| VlcError::InvalidArg("update version false formatted".into()))?;
    let r2 = r2
        .strip_prefix('.')
        .ok_or_else(|| VlcError::InvalidArg("update version false formatted".into()))?;
    let (revision, r3) = scan_c_int(r2)
        .ok_or_else(|| VlcError::InvalidArg("update version false formatted".into()))?;

    let extra = if let Some(r4) = r3.strip_prefix('.') {
        scan_c_int(r4).map(|(v, _)| v).unwrap_or(0)
    } else {
        0
    };

    Ok((major, minor, revision, extra))
}

/// Parse a raw VLC update status file buffer into an `UpdateRelease`.
///
/// Format:
/// - Line 1: `X.Y.Z[.E]`
/// - Line 2: Binary download URL
/// - Remaining text: Release description (required, non-empty)
pub fn parse_status_file(data: &[u8]) -> VlcResult<UpdateRelease> {
    if data.len() >= MAX_STATUS_FILE_SIZE {
        return Err(VlcError::InvalidArg("status file too large".into()));
    }

    let text = std::str::from_utf8(data)
        .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 in status file: {e}")))?;

    // First line: version number
    let first_line_len = text.find(['\r', '\n']).unwrap_or(text.len());
    let version_line = &text[..first_line_len];
    let rest = text[first_line_len..].trim_start_matches(['\r', '\n']);

    let (major, minor, revision, extra) = parse_version_line(version_line)?;

    // Second line: URL
    let url_len = rest.find(['\r', '\n']).unwrap_or(rest.len());
    if url_len == 0 {
        return Err(VlcError::InvalidArg(
            "update file is corrupted: URL missing".into(),
        ));
    }
    let url = &rest[..url_len];
    let desc = rest[url_len..].trim_start_matches(['\r', '\n']);

    // Remaining data: description
    if desc.is_empty() {
        return Err(VlcError::InvalidArg(
            "update file is corrupted: description missing".into(),
        ));
    }

    Ok(UpdateRelease {
        major,
        minor,
        revision,
        extra,
        url: Some(url.to_string()),
        desc: Some(desc.to_string()),
    })
}

/// Format a byte count into a human-readable IEC size string (`size_str`).
pub fn size_str(size: u64) -> String {
    if (size >> 30) != 0 {
        format!("{:.1} GiB", (size as f32) / ((1u64 << 30) as f32))
    } else if (size >> 20) != 0 {
        format!("{:.1} MiB", (size as f32) / ((1u64 << 20) as f32))
    } else if (size >> 10) != 0 {
        format!("{:.1} KiB", (size as f32) / ((1u64 << 10) as f32))
    } else {
        format!("{size} B")
    }
}

/// Extract the filename segment after the last `'/'` in a download URL.
pub fn extract_filename_from_url(url: &str) -> VlcResult<&str> {
    let idx = url
        .rfind('/')
        .ok_or_else(|| VlcError::InvalidArg(format!("The URL {url} is badly formatted")))?;
    Ok(&url[idx + 1..])
}

/// Compare candidate `latest` release against `current` version (`update_NeedUpgrade`).
pub fn need_upgrade_for_versions(latest: &UpdateRelease, current: &PackageVersion) -> bool {
    let cur = [
        current.major,
        current.minor,
        current.revision,
        current.extra,
    ];
    let lat = [latest.major, latest.minor, latest.revision, latest.extra];

    for i in 0..lat.len() {
        if lat[i] > cur[i] {
            return true;
        }
        if lat[i] < cur[i] {
            return false;
        }
    }

    current.is_dev
}

struct UpdateState {
    release: UpdateRelease,
    pkey: Option<PublicKey>,
    backend: Arc<dyn UpdateBackend>,
    status_base_url: String,
    platform: TargetPlatform,
}

struct DownloadTask {
    aborted: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

/// VLC update manager (`update_t`).
pub struct Update {
    state: Arc<Mutex<UpdateState>>,
    check_thread: Option<JoinHandle<()>>,
    download_task: Option<DownloadTask>,
}

impl Update {
    /// Create a new `Update` instance (`update_New`).
    pub fn new(backend: Arc<dyn UpdateBackend>) -> Self {
        Self::with_config(backend, UPDATE_VLC_STATUS_URL, TargetPlatform::current())
    }

    /// Create a new `Update` instance with explicit status URL and platform target.
    pub fn with_config(
        backend: Arc<dyn UpdateBackend>,
        status_base_url: impl Into<String>,
        platform: TargetPlatform,
    ) -> Self {
        Self {
            state: Arc::new(Mutex::new(UpdateState {
                release: UpdateRelease::default(),
                pkey: None,
                backend,
                status_base_url: status_base_url.into(),
                platform,
            })),
            check_thread: None,
            download_task: None,
        }
    }

    /// Join any running check/download workers (`update_Delete`).
    pub fn delete(mut self) {
        self.shutdown_workers();
    }

    fn shutdown_workers(&mut self) {
        if let Some(handle) = self.check_thread.take() {
            let _ = handle.join();
        }
        if let Some(task) = self.download_task.take() {
            task.aborted.store(true, Ordering::SeqCst);
            let _ = task.thread.join();
        }
    }

    /// Synchronously perform update check (`EmptyRelease` + `GetUpdateFile`).
    pub fn check_sync(&self) -> VlcResult<()> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("update state mutex poisoned".into()))?;
        guard.release.empty();
        get_update_file(&mut guard)
    }

    /// Spawn a background thread to check for updates and invoke `callback` (`update_Check`).
    pub fn check<F>(&mut self, callback: F) -> VlcResult<()>
    where
        F: FnOnce(bool) + Send + 'static,
    {
        if let Some(handle) = self.check_thread.take() {
            let _ = handle.join();
        }

        let state = Arc::clone(&self.state);
        let handle = thread::Builder::new()
            .name("vlc-updater-chk".into())
            .spawn(move || {
                let ok = match state.lock() {
                    Ok(mut guard) => {
                        guard.release.empty();
                        get_update_file(&mut guard).is_ok()
                    }
                    Err(_) => false,
                };
                callback(ok);
            })
            .map_err(|e| VlcError::Io(format!("failed to spawn update check thread: {e}")))?;

        self.check_thread = Some(handle);
        Ok(())
    }

    /// Wait for the active background check thread, if any, to complete.
    pub fn join_check(&mut self) {
        if let Some(handle) = self.check_thread.take() {
            let _ = handle.join();
        }
    }

    /// Determine whether the fetched release is newer than `current` (`update_NeedUpgrade`).
    pub fn need_upgrade(&self, current: &PackageVersion) -> bool {
        let guard = match self.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        need_upgrade_for_versions(&guard.release, current)
    }

    /// Spawn a background thread to download and verify the update binary (`update_Download`).
    pub fn download(&mut self, destdir: Option<&Path>) -> VlcResult<()> {
        if let Some(task) = self.download_task.take() {
            task.aborted.store(true, Ordering::SeqCst);
            let _ = task.thread.join();
        }

        let aborted = Arc::new(AtomicBool::new(false));
        let aborted_worker = Arc::clone(&aborted);
        let state = Arc::clone(&self.state);
        let destdir_owned = destdir.map(Path::to_path_buf);

        let handle = thread::Builder::new()
            .name("vlc-updater-dl".into())
            .spawn(move || {
                let _ = download_real(&state, &aborted_worker, destdir_owned.as_deref());
            })
            .map_err(|e| VlcError::Io(format!("failed to spawn download thread: {e}")))?;

        self.download_task = Some(DownloadTask {
            aborted,
            thread: handle,
        });
        Ok(())
    }

    /// Synchronously download and verify the update binary into `destdir`.
    pub fn download_sync(&self, destdir: Option<&Path>) -> VlcResult<PathBuf> {
        let aborted = AtomicBool::new(false);
        download_real(&self.state, &aborted, destdir)
    }

    /// Wait for the active background download thread, if any, to finish.
    pub fn join_download(&mut self) {
        if let Some(task) = self.download_task.take() {
            let _ = task.thread.join();
        }
    }

    /// Abort and join any active background download thread.
    pub fn abort_download(&mut self) {
        if let Some(task) = self.download_task.take() {
            task.aborted.store(true, Ordering::SeqCst);
            let _ = task.thread.join();
        }
    }

    /// Return a snapshot of the currently stored release metadata (`update_GetRelease`).
    pub fn get_release(&self) -> UpdateRelease {
        match self.state.lock() {
            Ok(g) => g.release.clone(),
            Err(poisoned) => poisoned.into_inner().release.clone(),
        }
    }
}

impl Drop for Update {
    fn drop(&mut self) {
        self.shutdown_workers();
    }
}

fn read_stream_exact(stream: &mut dyn UpdateStream, expected_len: usize) -> VlcResult<Vec<u8>> {
    let mut buf = Vec::with_capacity(expected_len);
    let mut chunk = [0u8; DOWNLOAD_CHUNK_SIZE];
    while buf.len() < expected_len {
        let remaining = expected_len - buf.len();
        let to_read = remaining.min(chunk.len());
        let n = stream.read(&mut chunk[..to_read])?;
        if n == 0 {
            return Err(VlcError::Io("unexpected EOF reading update stream".into()));
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    Ok(buf)
}

/// Fetch, parse, and authenticate the status file (`GetUpdateFile`).
fn get_update_file(state: &mut UpdateState) -> VlcResult<()> {
    let url = status_url_for_platform(&state.status_base_url, state.platform);
    let backend = Arc::clone(&state.backend);

    let mut stream = backend.open_stream(&url).inspect_err(|_| {
        backend.log(
            LogLevel::Error,
            &format!("Failed to open {} for reading", state.status_base_url),
        );
    })?;

    let size_u64 = stream.size().map_err(|_| {
        backend.log(LogLevel::Error, "Status file too large");
        VlcError::InvalidArg("status file size unavailable".into())
    })?;

    if size_u64 >= MAX_STATUS_FILE_SIZE as u64 {
        backend.log(LogLevel::Error, "Status file too large");
        return Err(VlcError::InvalidArg("status file too large".into()));
    }

    let raw = read_stream_exact(stream.as_mut(), size_u64 as usize).inspect_err(|_| {
        backend.log(
            LogLevel::Error,
            &format!("Couldn't download update file {}", state.status_base_url),
        );
    })?;
    drop(stream);

    let release = parse_status_file(&raw)?;
    state.release = release;

    let raw_text = std::str::from_utf8(&raw)
        .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 in status file: {e}")))?;

    let sign = backend
        .download_signature(&state.status_base_url)
        .inspect_err(|_| {
            backend.log(
                LogLevel::Error,
                "Couldn't download signature of status file",
            );
        })?;

    if sign.sig_type != BINARY_SIGNATURE && sign.sig_type != TEXT_SIGNATURE {
        backend.log(LogLevel::Error, "Invalid signature type");
        return Err(VlcError::InvalidArg("invalid signature type".into()));
    }

    let (embedded_bytes, embedded_longid) = backend.embedded_public_key();
    let mut pkey = backend
        .parse_public_key(embedded_bytes, None)
        .inspect_err(|_| {
            backend.log(
                LogLevel::Error,
                "Couldn't parse embedded public key, something went really wrong...",
            );
        })?;
    pkey.longid = embedded_longid;

    if sign.issuer_longid != pkey.longid {
        backend.log(LogLevel::Debug, "Need to download the GPG key");
        let new_pkey = backend
            .download_key(&sign.issuer_longid, &embedded_longid)
            .inspect_err(|_| {
                backend.log(LogLevel::Error, "Couldn't download GPG key");
            })?;

        let key_hash = backend.hash_from_public_key(&new_pkey).inspect_err(|_| {
            backend.log(LogLevel::Error, "Failed to hash signature");
        })?;

        backend
            .verify_signature(&new_pkey.sig, &pkey.key, &key_hash)
            .inspect_err(|_| {
                backend.log(LogLevel::Error, "Key signature invalid !");
            })?;

        backend.log(LogLevel::Info, "Key authenticated");
        pkey = new_pkey;
    }

    state.pkey = Some(pkey.clone());

    let text_hash = backend.hash_from_text(raw_text, &sign).inspect_err(|_| {
        backend.log(LogLevel::Warn, "Can't compute hash for status file");
    })?;

    if text_hash.len() < 2
        || text_hash[0] != sign.hash_verification[0]
        || text_hash[1] != sign.hash_verification[1]
    {
        backend.log(LogLevel::Warn, "Bad hash for status file");
        return Err(VlcError::Generic("bad hash for status file".into()));
    }

    backend
        .verify_signature(&sign, &pkey.key, &text_hash)
        .inspect_err(|_| {
            backend.log(LogLevel::Error, "BAD SIGNATURE for status file");
        })?;

    backend.log(LogLevel::Info, "Status file authenticated");
    Ok(())
}

/// Download and cryptographically verify the update binary (`update_DownloadReal`).
fn download_real(
    state: &Arc<Mutex<UpdateState>>,
    aborted: &AtomicBool,
    destdir: Option<&Path>,
) -> VlcResult<PathBuf> {
    let (url, pkey, backend) = {
        let guard = state
            .lock()
            .map_err(|_| VlcError::Generic("update state mutex poisoned".into()))?;
        let url = guard
            .release
            .url
            .clone()
            .ok_or_else(|| VlcError::InvalidArg("missing release download URL".into()))?;
        (url, guard.pkey.clone(), Arc::clone(&guard.backend))
    };

    backend.log(LogLevel::Debug, &format!("Opening Stream '{url}'"));

    let mut stream = backend.open_stream(&url).inspect_err(|_| {
        backend.log(LogLevel::Error, &format!("Failed to open {url} for reading"));
    })?;

    let total_size = stream.size()?;
    if total_size == 0 {
        return Err(VlcError::InvalidArg("empty update stream".into()));
    }

    let filename = extract_filename_from_url(&url).inspect_err(|_| {
        backend.log(
            LogLevel::Error,
            &format!("The URL {url} is badly formatted"),
        );
    })?;
    if filename.is_empty() {
        return Err(VlcError::InvalidArg(format!(
            "The URL {url} is badly formatted"
        )));
    }

    let dest_path = match destdir {
        Some(dir) => dir.join(filename),
        None => PathBuf::from(filename),
    };
    let dest_display = dest_path.to_string_lossy().into_owned();

    let mut file = match fs::File::create(&dest_path) {
        Ok(f) => f,
        Err(e) => {
            backend.log(
                LogLevel::Error,
                &format!("Failed to open {dest_display} for writing"),
            );
            backend.dialog_fatal(
                "Saving file failed",
                &format!("Failed to open \"{dest_display}\" for writing"),
            );
            return Err(VlcError::Io(format!(
                "failed to open {dest_display} for writing: {e}"
            )));
        }
    };

    backend.log(LogLevel::Debug, &format!("Downloading Stream '{url}'"));
    let total_str = size_str(total_size);
    let dialog_id = match backend.dialog_display_progress(&url, &total_str) {
        Some(id) => id,
        None => {
            drop(file);
            let _ = fs::remove_file(&dest_path);
            return Err(VlcError::Generic("failed to display progress dialog".into()));
        }
    };

    let mut buf = [0u8; DOWNLOAD_CHUNK_SIZE];
    let mut downloaded: u64 = 0;
    let mut write_failed = false;

    while !aborted.load(Ordering::SeqCst) && !backend.dialog_is_cancelled(dialog_id) {
        let n = match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) => {
                drop(file);
                backend.dialog_release(dialog_id);
                let _ = fs::remove_file(&dest_path);
                return Err(e);
            }
        };

        if file.write_all(&buf[..n]).is_err() {
            backend.log(LogLevel::Error, &format!("Failed to write into {dest_display}"));
            write_failed = true;
            break;
        }

        downloaded += n as u64;
        let downloaded_str = size_str(downloaded);
        let progress = (downloaded as f32) / (total_size as f32);
        backend.dialog_update_progress(dialog_id, progress, &url, &downloaded_str, &total_str);
    }

    let _ = file.flush();
    drop(file);
    drop(stream);

    if aborted.load(Ordering::SeqCst) || backend.dialog_is_cancelled(dialog_id) || write_failed {
        backend.dialog_release(dialog_id);
        let _ = fs::remove_file(&dest_path);
        return Err(VlcError::Generic("download aborted or cancelled".into()));
    }

    backend.dialog_release(dialog_id);

    let pkey = match pkey {
        Some(pk) => pk,
        None => {
            let _ = fs::remove_file(&dest_path);
            return Err(VlcError::InvalidArg("missing public key for verification".into()));
        }
    };

    let sign = match backend.download_signature(&url) {
        Ok(s) => s,
        Err(e) => {
            let _ = fs::remove_file(&dest_path);
            backend.dialog_fatal(
                "File could not be verified",
                &format!(
                    "It was not possible to download a cryptographic signature for \
                     the downloaded file \"{dest_display}\". Thus, it was deleted."
                ),
            );
            backend.log(
                LogLevel::Error,
                "Couldn't download signature of downloaded file",
            );
            return Err(e);
        }
    };

    if sign.issuer_longid != pkey.longid {
        let _ = fs::remove_file(&dest_path);
        backend.log(LogLevel::Error, "Invalid signature issuer");
        backend.dialog_fatal(
            "Invalid signature",
            &format!(
                "The cryptographic signature for the downloaded file \"{dest_display}\" was \
                 invalid and could not be used to securely verify it. Thus, the \
                 file was deleted."
            ),
        );
        return Err(VlcError::Generic("invalid signature issuer".into()));
    }

    if sign.sig_type != BINARY_SIGNATURE {
        let _ = fs::remove_file(&dest_path);
        backend.log(LogLevel::Error, "Invalid signature type");
        backend.dialog_fatal(
            "Invalid signature",
            &format!(
                "The cryptographic signature for the downloaded file \"{dest_display}\" was \
                 invalid and could not be used to securely verify it. Thus, the \
                 file was deleted."
            ),
        );
        return Err(VlcError::Generic("invalid signature type".into()));
    }

    let file_hash = match backend.hash_from_file(&dest_path, &sign) {
        Ok(h) => h,
        Err(e) => {
            backend.log(LogLevel::Error, &format!("Unable to hash {dest_display}"));
            let _ = fs::remove_file(&dest_path);
            backend.dialog_fatal(
                "File not verifiable",
                &format!(
                    "It was not possible to securely verify the downloaded file \
                     \"{dest_display}\". Thus, it was deleted."
                ),
            );
            return Err(e);
        }
    };

    if file_hash.len() < 2
        || file_hash[0] != sign.hash_verification[0]
        || file_hash[1] != sign.hash_verification[1]
    {
        let _ = fs::remove_file(&dest_path);
        backend.dialog_fatal(
            "File corrupted",
            &format!("Downloaded file \"{dest_display}\" was corrupted. Thus, it was deleted."),
        );
        backend.log(LogLevel::Error, &format!("Bad hash for {dest_display}"));
        return Err(VlcError::Generic("bad hash for downloaded file".into()));
    }

    if let Err(e) = backend.verify_signature(&sign, &pkey.key, &file_hash) {
        let _ = fs::remove_file(&dest_path);
        backend.dialog_fatal(
            "File corrupted",
            &format!("Downloaded file \"{dest_display}\" was corrupted. Thus, it was deleted."),
        );
        backend.log(
            LogLevel::Error,
            &format!("BAD SIGNATURE for {dest_display}"),
        );
        return Err(e);
    }

    backend.log(LogLevel::Info, &format!("{dest_display} authenticated"));
    let _ = backend.prompt_install(&dest_path);

    Ok(dest_path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::io::Cursor;

    struct MemoryStream {
        cursor: Cursor<Vec<u8>>,
    }

    impl MemoryStream {
        fn new(data: Vec<u8>) -> Self {
            Self {
                cursor: Cursor::new(data),
            }
        }
    }

    impl UpdateStream for MemoryStream {
        fn size(&mut self) -> VlcResult<u64> {
            Ok(self.cursor.get_ref().len() as u64)
        }

        fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
            std::io::Read::read(&mut self.cursor, buf)
                .map_err(|e| VlcError::Io(e.to_string()))
        }
    }

    struct MockBackend {
        streams: Mutex<HashMap<String, Vec<u8>>>,
        status_sig: SignaturePacket,
        binary_sig: SignaturePacket,
        embedded_longid: [u8; 8],
        expected_hash: Vec<u8>,
        fail_verify: bool,
    }

    impl UpdateBackend for MockBackend {
        fn open_stream(&self, url: &str) -> VlcResult<Box<dyn UpdateStream>> {
            let map = self.streams.lock().unwrap();
            let bytes = map
                .get(url)
                .cloned()
                .ok_or_else(|| VlcError::NotFound(url.to_string()))?;
            Ok(Box::new(MemoryStream::new(bytes)))
        }

        fn download_signature(&self, url: &str) -> VlcResult<SignaturePacket> {
            if url.starts_with(UPDATE_VLC_STATUS_URL) || url.starts_with(UPDATE_VLC_STATUS_TEST_URL)
            {
                Ok(self.status_sig.clone())
            } else {
                Ok(self.binary_sig.clone())
            }
        }

        fn download_key(
            &self,
            _longid: &[u8; 8],
            _signature_issuer: &[u8; 8],
        ) -> VlcResult<PublicKey> {
            Err(VlcError::NotFound("no key".into()))
        }

        fn embedded_public_key(&self) -> (&[u8], [u8; 8]) {
            (b"EMBEDDED_KEY", self.embedded_longid)
        }

        fn parse_public_key(
            &self,
            key_data: &[u8],
            _sig_issuer: Option<&[u8; 8]>,
        ) -> VlcResult<PublicKey> {
            Ok(PublicKey {
                longid: self.embedded_longid,
                username: Some("VideoLAN".into()),
                key: PublicKeyPacket {
                    version: 4,
                    timestamp: [0; 4],
                    algo: 1,
                    key_data: key_data.to_vec(),
                },
                sig: SignaturePacket::default(),
            })
        }

        fn hash_from_public_key(&self, _pkey: &PublicKey) -> VlcResult<Vec<u8>> {
            Ok(self.expected_hash.clone())
        }

        fn hash_from_text(&self, _text: &str, _sig: &SignaturePacket) -> VlcResult<Vec<u8>> {
            Ok(self.expected_hash.clone())
        }

        fn hash_from_file(&self, _file_path: &Path, _sig: &SignaturePacket) -> VlcResult<Vec<u8>> {
            Ok(self.expected_hash.clone())
        }

        fn verify_signature(
            &self,
            _sig: &SignaturePacket,
            _key: &PublicKeyPacket,
            _hash: &[u8],
        ) -> VlcResult<()> {
            if self.fail_verify {
                Err(VlcError::Generic("bad signature".into()))
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn parse_status_file_valid_and_invalid() {
        let valid = b"3.0.21.1\r\nhttps://get.videolan.org/vlc/3.0.21/vlc-3.0.21.exe\r\nSecurity & bugfix release.\n";
        let rel = parse_status_file(valid).expect("valid status file");
        assert_eq!(rel.major, 3);
        assert_eq!(rel.minor, 0);
        assert_eq!(rel.revision, 21);
        assert_eq!(rel.extra, 1);
        assert_eq!(
            rel.url.as_deref(),
            Some("https://get.videolan.org/vlc/3.0.21/vlc-3.0.21.exe")
        );
        assert_eq!(rel.desc.as_deref(), Some("Security & bugfix release.\n"));

        let three_parts = b"3.0.20\nhttps://example.com/vlc.tar.xz\nNotes";
        let rel3 = parse_status_file(three_parts).expect("3-part version");
        assert_eq!((rel3.major, rel3.minor, rel3.revision, rel3.extra), (3, 0, 20, 0));

        assert!(parse_status_file(b"3.0\nhttps://a/b\ndesc").is_err());
        assert!(parse_status_file(b"3.0.1\n\ndesc").is_err());
        assert!(parse_status_file(b"3.0.1\nhttps://a/b\n").is_err());
        let oversized = vec![b'a'; MAX_STATUS_FILE_SIZE];
        assert!(parse_status_file(&oversized).is_err());
    }

    #[test]
    fn need_upgrade_version_ordering() {
        let latest = UpdateRelease {
            major: 3,
            minor: 0,
            revision: 21,
            extra: 1,
            ..Default::default()
        };

        assert!(need_upgrade_for_versions(
            &latest,
            &PackageVersion::new(3, 0, 20, 9, false)
        ));
        assert!(need_upgrade_for_versions(
            &latest,
            &PackageVersion::new(3, 0, 21, 0, false)
        ));
        assert!(!need_upgrade_for_versions(
            &latest,
            &PackageVersion::new(3, 0, 21, 1, false)
        ));
        assert!(need_upgrade_for_versions(
            &latest,
            &PackageVersion::new(3, 0, 21, 1, true)
        ));
        assert!(!need_upgrade_for_versions(
            &latest,
            &PackageVersion::new(3, 1, 0, 0, false)
        ));
    }

    #[test]
    fn size_str_and_platform_url_formatting() {
        assert_eq!(size_str(512), "512 B");
        assert_eq!(size_str(2048), "2.0 KiB");
        assert_eq!(size_str(3 * (1 << 20)), "3.0 MiB");
        assert_eq!(size_str(2 * (1 << 30)), "2.0 GiB");

        assert_eq!(
            status_url_for_platform(UPDATE_VLC_STATUS_URL, TargetPlatform::WinArm64),
            "https://update.videolan.org/vlc/status-win-arm64"
        );
        assert_eq!(
            status_url_for_platform(UPDATE_VLC_STATUS_URL, TargetPlatform::WinX64),
            "https://update.videolan.org/vlc/status-win-x64"
        );
        assert_eq!(
            status_url_for_platform(UPDATE_VLC_STATUS_URL, TargetPlatform::Other),
            "https://update.videolan.org/vlc/status"
        );
    }

    #[test]
    fn check_and_download_sync_end_to_end() {
        let longid = [1, 2, 3, 4, 5, 6, 7, 8];
        let payload_url = "https://get.videolan.org/vlc/3.0.21/vlc-test-pkg.bin";
        let status_body = format!("3.0.21\n{payload_url}\nLatest release notes");

        let mut streams = HashMap::new();
        streams.insert(
            status_url_for_platform(UPDATE_VLC_STATUS_URL, TargetPlatform::Other),
            status_body.into_bytes(),
        );
        streams.insert(payload_url.to_string(), vec![0xAB; 2048]);

        let backend = Arc::new(MockBackend {
            streams: Mutex::new(streams),
            status_sig: SignaturePacket {
                sig_type: TEXT_SIGNATURE,
                hash_verification: [0xDE, 0xAD],
                issuer_longid: longid,
                ..Default::default()
            },
            binary_sig: SignaturePacket {
                sig_type: BINARY_SIGNATURE,
                hash_verification: [0xDE, 0xAD],
                issuer_longid: longid,
                ..Default::default()
            },
            embedded_longid: longid,
            expected_hash: vec![0xDE, 0xAD, 0xBE, 0xEF],
            fail_verify: false,
        });

        let update = Update::with_config(backend, UPDATE_VLC_STATUS_URL, TargetPlatform::Other);
        update.check_sync().expect("check_sync succeeds");
        assert!(update.need_upgrade(&PackageVersion::new(3, 0, 20, 0, false)));

        let temp_dir = std::env::temp_dir().join(format!(
            "vlc_update_c_test_{}",
            std::process::id()
        ));
        fs::create_dir_all(&temp_dir).expect("create temp dir");
        let downloaded_path = update
            .download_sync(Some(&temp_dir))
            .expect("download_sync succeeds");
        assert_eq!(fs::read(&downloaded_path).unwrap().len(), 2048);

        let _ = fs::remove_file(&downloaded_path);
        let _ = fs::remove_dir(&temp_dir);
    }
}
