//! Pure-Rust port of `videolan/vlc` `modules/access/disc_helper.h`.
//!
//! Upstream provenance:
//! - Source: `modules/access/disc_helper.h` (disc helper functions)
//! - Copyright (C) 2020 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::io::{ErrorKind, Read, Seek, SeekFrom};
use std::path::Path;

use crate::prelude::*;

/// Standard optical disc logical sector size in bytes (2048).
pub const DVD_SECTOR_SIZE: usize = 2048;

/// Minimum number of leading zero bytes required when peeking sector 0 of a DVD image.
pub const DVD_MIN_PEEK_SIZE: usize = 512;

/// Byte offset of the ISO 9660 volume descriptor identifier (`0x8000 + 1`).
pub const ISO9660_VD_OFFSET: u64 = 0x8000 + 1;

/// ISO 9660 Primary Volume Descriptor standard identifier + version (`"CD001\x01"`).
pub const ISO9660_PRIMARY_VD_MAGIC: &[u8; 6] = b"CD001\x01";

/// Logical block address of the UDF Anchor Volume Descriptor Pointer.
pub const UDF_ANCHOR_LBA: u64 = 256;

/// Byte offset of the UDF Anchor Volume Descriptor Pointer (`256 * 2048`).
pub const UDF_ANCHOR_OFFSET: u64 = UDF_ANCHOR_LBA * (DVD_SECTOR_SIZE as u64);

/// Expected little-endian 16-bit tag identifier at the UDF anchor offset.
pub const UDF_ANCHOR_TAG_ID: u16 = 2;

/// Minimum macOS version `(major, minor)` where Catalina disc permission checks apply.
pub const MACOS_CATALINA_VERSION: (u32, u32) = (10, 15);

/// Error dialog title shown when macOS denies read access to an optical disc device.
pub const MACOS_PERMISSION_DIALOG_TITLE: &str = "Problem accessing a system resource";

/// Error dialog message shown when macOS denies read access to an optical disc device.
pub const MACOS_PERMISSION_DIALOG_BODY: &str =
    "Potentially, macOS blocks access to your disc. \
     Please open \"System Preferences\" -> \"Security & Privacy\" \
     and allow VLC to access your external media in \"Files and Folders\" section.";

/// Classification of a filesystem node returned by `stat`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DiscNodeKind {
    /// Block special device (`S_ISBLK`).
    BlockDevice,
    /// Character special device (`S_ISCHR`).
    CharDevice,
    /// Any other filesystem entry (regular file, directory, symlink target, etc.).
    Other,
}

/// Outcome of checking read access (`R_OK`) on a disc device node.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DiscAccessError {
    /// Access failed with `EPERM` / permission denied.
    PermissionDenied,
    /// Access failed for any other reason.
    Other,
}

/// Host abstraction for `disc_probe_macos_permission_with`, mirroring VLC object logging,
/// filesystem `stat`/`access` checks, and dialog presentation.
pub trait DiscPermissionHost {
    /// Returns `true` when running on macOS 10.15 (Catalina) or later.
    fn is_macos_catalina_or_later(&self) -> bool;

    /// Records a debug diagnostic message (`msg_Dbg`).
    fn log_debug(&mut self, msg: &str);

    /// Records an error diagnostic message (`msg_Err`).
    fn log_error(&mut self, msg: &str);

    /// Queries the filesystem node kind (`vlc_stat`). Returns `None` if `stat` fails.
    fn stat_node(&self, path: &Path) -> Option<DiscNodeKind>;

    /// Checks whether the process has read permission on `path` (`access(..., R_OK)`).
    fn check_read_access(&self, path: &Path) -> Result<(), DiscAccessError>;

    /// Displays an error dialog to the user (`vlc_dialog_display_error`).
    fn display_error_dialog(&mut self, title: &str, body: &str);
}

/// Default OS-backed `DiscPermissionHost` using safe Rust `std::fs`.
#[derive(Debug, Default)]
pub struct SystemDiscPermissionHost {
    /// Recorded debug messages.
    pub debug_logs: Vec<String>,
    /// Recorded error messages.
    pub error_logs: Vec<String>,
    /// Recorded `(title, body)` dialog prompts.
    pub dialogs: Vec<(String, String)>,
}

impl SystemDiscPermissionHost {
    /// Creates a new `SystemDiscPermissionHost`.
    pub fn new() -> Self {
        Self::default()
    }
}

impl DiscPermissionHost for SystemDiscPermissionHost {
    fn is_macos_catalina_or_later(&self) -> bool {
        cfg!(target_os = "macos")
    }

    fn log_debug(&mut self, msg: &str) {
        self.debug_logs.push(msg.to_owned());
    }

    fn log_error(&mut self, msg: &str) {
        self.error_logs.push(msg.to_owned());
    }

    fn stat_node(&self, path: &Path) -> Option<DiscNodeKind> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::FileTypeExt;
            let meta = std::fs::metadata(path).ok()?;
            let ft = meta.file_type();
            if ft.is_block_device() {
                Some(DiscNodeKind::BlockDevice)
            } else if ft.is_char_device() {
                Some(DiscNodeKind::CharDevice)
            } else {
                Some(DiscNodeKind::Other)
            }
        }
        #[cfg(not(unix))]
        {
            let _ = std::fs::metadata(path).ok()?;
            Some(DiscNodeKind::Other)
        }
    }

    fn check_read_access(&self, path: &Path) -> Result<(), DiscAccessError> {
        match std::fs::OpenOptions::new().read(true).open(path) {
            Ok(_) => Ok(()),
            Err(err) if err.kind() == ErrorKind::PermissionDenied => {
                Err(DiscAccessError::PermissionDenied)
            }
            Err(_) => Err(DiscAccessError::Other),
        }
    }

    fn display_error_dialog(&mut self, title: &str, body: &str) {
        self.dialogs.push((title.to_owned(), body.to_owned()));
    }
}

/// Port of `DiscProbeMacOSPermission(vlc_object_t *p_this, const char *psz_file)`
/// using an explicit [`DiscPermissionHost`].
///
/// On non-macOS (or pre-10.15 macOS) hosts, returns `Ok(())`.
/// If `stat_node` fails or the target is neither a block nor character device, returns `Ok(())`
/// so probing continues safely. If read access fails with permission denied on a block/char
/// device, logs an error, displays the system resource permission dialog, and returns
/// `Err(VlcError::Generic(...))`.
pub fn disc_probe_macos_permission_with<H: DiscPermissionHost + ?Sized>(
    host: &mut H,
    path: &Path,
) -> VlcResult<()> {
    if !host.is_macos_catalina_or_later() {
        return Ok(());
    }

    host.log_debug(&format!(
        "Checking access permission for path {}",
        path.display()
    ));

    let Some(kind) = host.stat_node(path) else {
        // Continue with probing to be on the safe side.
        return Ok(());
    };

    if !matches!(kind, DiscNodeKind::BlockDevice | DiscNodeKind::CharDevice) {
        return Ok(());
    }

    if let Err(DiscAccessError::PermissionDenied) = host.check_read_access(path) {
        host.log_error(&format!(
            "Path {} cannot be opened due to insufficient permissions",
            path.display()
        ));
        host.display_error_dialog(MACOS_PERMISSION_DIALOG_TITLE, MACOS_PERMISSION_DIALOG_BODY);
        return Err(VlcError::Generic(format!(
            "insufficient permissions to access disc path {}",
            path.display()
        )));
    }

    Ok(())
}

/// Convenience wrapper for [`disc_probe_macos_permission_with`] using [`SystemDiscPermissionHost`].
pub fn disc_probe_macos_permission(path: &Path) -> VlcResult<()> {
    let mut host = SystemDiscPermissionHost::new();
    disc_probe_macos_permission_with(&mut host, path)
}

/// Seekable byte-stream abstraction matching the subset of VLC `stream_t` operations used by
/// `DiscProbeDVDStream` (`vlc_stream_Peek`, `vlc_stream_Seek`, `vlc_stream_Read`).
pub trait DiscStream {
    /// Peeks up to `max_len` bytes from the current position without advancing the stream cursor.
    fn peek(&mut self, max_len: usize) -> VlcResult<&[u8]>;

    /// Seeks to an absolute byte offset from the start of the stream.
    fn seek(&mut self, offset: u64) -> VlcResult<()>;

    /// Reads up to `buf.len()` bytes into `buf`, returning the number of bytes read.
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;
}

/// Adapter implementing [`DiscStream`] for any `std::io::Read + std::io::Seek` source.
#[derive(Debug)]
pub struct IoDiscStream<R> {
    inner: R,
    peek_buf: Vec<u8>,
}

impl<R: Read + Seek> IoDiscStream<R> {
    /// Wraps a seekable reader in an [`IoDiscStream`].
    pub fn new(inner: R) -> Self {
        Self {
            inner,
            peek_buf: Vec::new(),
        }
    }

    /// Consumes the wrapper and returns the underlying reader.
    pub fn into_inner(self) -> R {
        self.inner
    }

    fn read_full_or_eof(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let mut total = 0;
        while total < buf.len() {
            match self.inner.read(&mut buf[total..]) {
                Ok(0) => break,
                Ok(n) => total += n,
                Err(err) if err.kind() == ErrorKind::Interrupted => continue,
                Err(err) => return Err(VlcError::Io(err.to_string())),
            }
        }
        Ok(total)
    }
}

impl<R: Read + Seek> DiscStream for IoDiscStream<R> {
    fn peek(&mut self, max_len: usize) -> VlcResult<&[u8]> {
        let start_pos = self
            .inner
            .stream_position()
            .map_err(|e| VlcError::Io(e.to_string()))?;

        self.peek_buf.resize(max_len, 0);

        let mut total = 0;
        while total < max_len {
            match self.inner.read(&mut self.peek_buf[total..max_len]) {
                Ok(0) => break,
                Ok(n) => total += n,
                Err(err) if err.kind() == ErrorKind::Interrupted => continue,
                Err(err) => {
                    let _ = self.inner.seek(SeekFrom::Start(start_pos));
                    return Err(VlcError::Io(err.to_string()));
                }
            }
        }

        self.inner
            .seek(SeekFrom::Start(start_pos))
            .map_err(|e| VlcError::Io(e.to_string()))?;

        Ok(&self.peek_buf[..total])
    }

    fn seek(&mut self, offset: u64) -> VlcResult<()> {
        self.inner
            .seek(SeekFrom::Start(offset))
            .map(|_| ())
            .map_err(|e| VlcError::Io(e.to_string()))
    }

    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        self.read_full_or_eof(buf)
    }
}

/// Port of `DiscProbeDVDStream(stream_t *s)`.
///
/// Performs a lightweight heuristic probe of a seekable DVD image stream to avoid
/// unnecessarily opening `libdvdread` or `libdvdnav`:
/// 1. Peeks up to 2048 bytes at the current position (requiring at least 512 bytes)
///    and verifies that every peeked byte is `0x00`.
/// 2. Seeks to offset `0x8000 + 1` and verifies the 6-byte ISO 9660 volume descriptor
///    signature `"CD001\x01"`.
/// 3. Seeks to LBA 256 (`256 * 2048`) and verifies that the 2-byte little-endian UDF
///    anchor tag identifier equals `2`.
pub fn disc_probe_dvd_stream<S: DiscStream + ?Sized>(stream: &mut S) -> VlcResult<()> {
    // First sector should be filled with zeros.
    let peeked = stream
        .peek(DVD_SECTOR_SIZE)
        .map_err(|_| VlcError::Generic("failed to peek initial DVD sector".to_owned()))?;
    if peeked.len() < DVD_MIN_PEEK_SIZE || peeked.iter().any(|&b| b != 0) {
        return Err(VlcError::Generic(
            "DVD probe failed: first sector is too short or non-zero".to_owned(),
        ));
    }

    // ISO 9660 volume descriptor.
    let mut iso_dsc = [0u8; 6];
    if stream.seek(ISO9660_VD_OFFSET).is_err()
        || stream.read(&mut iso_dsc).unwrap_or(0) < iso_dsc.len()
        || &iso_dsc != ISO9660_PRIMARY_VD_MAGIC
    {
        return Err(VlcError::Generic(
            "DVD probe failed: missing ISO 9660 volume descriptor".to_owned(),
        ));
    }

    // Try to find the anchor (2 bytes at LBA 256, 2048 bytes per block).
    let mut anchor = [0u8; 2];
    if stream.seek(UDF_ANCHOR_OFFSET).is_ok()
        && stream.read(&mut anchor).unwrap_or(0) == anchor.len()
        && u16::from_le_bytes(anchor) == UDF_ANCHOR_TAG_ID
    {
        Ok(())
    } else {
        Err(VlcError::Generic(
            "DVD probe failed: missing UDF anchor descriptor".to_owned(),
        ))
    }
}

/// Convenience wrapper for [`disc_probe_dvd_stream`] over any `Read + Seek` source.
pub fn disc_probe_dvd_reader<R: Read + Seek>(reader: R) -> VlcResult<()> {
    let mut stream = IoDiscStream::new(reader);
    disc_probe_dvd_stream(&mut stream)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn make_valid_dvd_image() -> Vec<u8> {
        let mut buf = vec![0u8; UDF_ANCHOR_OFFSET as usize + 2];
        let iso_start = ISO9660_VD_OFFSET as usize;
        buf[iso_start..iso_start + 6].copy_from_slice(ISO9660_PRIMARY_VD_MAGIC);
        let anchor_start = UDF_ANCHOR_OFFSET as usize;
        buf[anchor_start..anchor_start + 2].copy_from_slice(&UDF_ANCHOR_TAG_ID.to_le_bytes());
        buf
    }

    #[derive(Default)]
    struct MockHost {
        catalina: bool,
        stat_result: Option<DiscNodeKind>,
        access_result: Option<DiscAccessError>,
        debug_logs: Vec<String>,
        error_logs: Vec<String>,
        dialogs: Vec<(String, String)>,
    }

    impl DiscPermissionHost for MockHost {
        fn is_macos_catalina_or_later(&self) -> bool {
            self.catalina
        }

        fn log_debug(&mut self, msg: &str) {
            self.debug_logs.push(msg.to_owned());
        }

        fn log_error(&mut self, msg: &str) {
            self.error_logs.push(msg.to_owned());
        }

        fn stat_node(&self, _path: &Path) -> Option<DiscNodeKind> {
            self.stat_result
        }

        fn check_read_access(&self, _path: &Path) -> Result<(), DiscAccessError> {
            match self.access_result {
                Some(err) => Err(err),
                None => Ok(()),
            }
        }

        fn display_error_dialog(&mut self, title: &str, body: &str) {
            self.dialogs.push((title.to_owned(), body.to_owned()));
        }
    }

    #[test]
    fn dvd_probe_accepts_valid_iso9660_udf_image() {
        let img = make_valid_dvd_image();
        assert!(disc_probe_dvd_reader(Cursor::new(&img)).is_ok());
    }

    #[test]
    fn dvd_probe_rejects_short_or_nonzero_first_sector() {
        let short = vec![0u8; DVD_MIN_PEEK_SIZE - 1];
        assert!(disc_probe_dvd_reader(Cursor::new(&short)).is_err());

        let mut nonzero = make_valid_dvd_image();
        nonzero[511] = 0xAA;
        assert!(disc_probe_dvd_reader(Cursor::new(&nonzero)).is_err());

        let mut nonzero_tail = make_valid_dvd_image();
        nonzero_tail[DVD_SECTOR_SIZE - 1] = 0x01;
        assert!(disc_probe_dvd_reader(Cursor::new(&nonzero_tail)).is_err());
    }

    #[test]
    fn dvd_probe_rejects_bad_iso_magic_or_bad_udf_anchor() {
        let mut bad_iso = make_valid_dvd_image();
        bad_iso[ISO9660_VD_OFFSET as usize] = b'X';
        assert!(disc_probe_dvd_reader(Cursor::new(&bad_iso)).is_err());

        let mut bad_anchor = make_valid_dvd_image();
        let a = UDF_ANCHOR_OFFSET as usize;
        bad_anchor[a..a + 2].copy_from_slice(&3u16.to_le_bytes());
        assert!(disc_probe_dvd_reader(Cursor::new(&bad_anchor)).is_err());

        let truncated_before_anchor = &make_valid_dvd_image()[..UDF_ANCHOR_OFFSET as usize + 1];
        assert!(disc_probe_dvd_reader(Cursor::new(truncated_before_anchor)).is_err());
    }

    #[test]
    fn macos_permission_probe_checks_device_and_eperm() {
        let path = Path::new("/dev/rdisk2");

        // Pre-Catalina / non-macOS always succeeds without prompting.
        let mut non_catalina = MockHost {
            catalina: false,
            stat_result: Some(DiscNodeKind::BlockDevice),
            access_result: Some(DiscAccessError::PermissionDenied),
            ..Default::default()
        };
        assert!(disc_probe_macos_permission_with(&mut non_catalina, path).is_ok());
        assert!(non_catalina.dialogs.is_empty());

        // Non-device node succeeds even when read access is denied.
        let mut regular_file = MockHost {
            catalina: true,
            stat_result: Some(DiscNodeKind::Other),
            access_result: Some(DiscAccessError::PermissionDenied),
            ..Default::default()
        };
        assert!(disc_probe_macos_permission_with(&mut regular_file, path).is_ok());
        assert!(regular_file.dialogs.is_empty());

        // Character/block device with EPERM displays the error dialog and returns Generic error.
        let mut blocked_device = MockHost {
            catalina: true,
            stat_result: Some(DiscNodeKind::CharDevice),
            access_result: Some(DiscAccessError::PermissionDenied),
            ..Default::default()
        };
        let err = disc_probe_macos_permission_with(&mut blocked_device, path).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert_eq!(blocked_device.error_logs.len(), 1);
        assert_eq!(
            blocked_device.dialogs,
            vec![(
                MACOS_PERMISSION_DIALOG_TITLE.to_owned(),
                MACOS_PERMISSION_DIALOG_BODY.to_owned(),
            )]
        );
    }
}
