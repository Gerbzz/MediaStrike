//! Pure-Rust port of `videolan/vlc` header `modules/video_output/drm/vlc_drm.h`
//! (DRM video output declarations, buffer/plane/format helpers, and `vlc_drm_ioctl`).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/video_output/drm/vlc_drm.h`
//! - Copyright © 2022 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   also compatible with GPL-2.0-or-later in MediaStrike.

use std::fmt;
use std::io;

use crate::prelude::*;

/// DRM file descriptor type (`int fd`).
pub type DrmFd = i32;

/// DRM pixel format FourCC identifier (`uint_fast32_t`).
pub type DrmFourcc = u32;

/// DRM object identifier for CRTCs, planes, and framebuffers (`uint_fast32_t`).
pub type DrmObjectId = u32;

/// DRM ioctl command identifier (`unsigned long cmd`).
pub type DrmIoctlCmd = u64;

/// 32-bit bitmask of CRTC indices used by the DRM plane API.
pub type DrmCrtcMask = u32;

/// Sentinel DRM format returned by [`vlc_drm_fourcc`] when no matching DRM
/// pixel format exists (`DRM_FORMAT_INVALID`).
pub const DRM_FORMAT_INVALID: DrmFourcc = 0;

/// Sentinel VLC FourCC returned by [`vlc_fourcc_drm`] when no matching VLC
/// pixel format exists (`0`).
pub const VLC_DRM_INVALID_FOURCC: VlcFourcc = VlcFourcc(0);

/// Maximum number of CRTCs representable in a 32-bit DRM CRTC bitmask
/// (valid CRTC indices are `0..32`).
pub const VLC_DRM_MAX_CRTCS: usize = 32;

/// Standard POSIX `errno` values referenced by [`vlc_drm_ioctl`] and DRM
/// plane/buffer helpers.
pub const DRM_ERRNO_EINTR: i32 = 4;
pub const DRM_ERRNO_EAGAIN: i32 = 11;
pub const DRM_ERRNO_ENXIO: i32 = 6;
pub const DRM_ERRNO_EINVAL: i32 = 22;
pub const DRM_ERRNO_ENOBUFS: i32 = 105;

/// Log severity level corresponding to `struct vlc_logger` messages.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DrmLogLevel {
    Error,
    Warning,
    Debug,
    Info,
}

/// Safe logger abstraction matching `struct vlc_logger *`.
pub trait VlcLogger {
    fn log(&mut self, level: DrmLogLevel, msg: &str);
}

/// No-op logger for callers without an active `vlc_logger`.
#[derive(Debug, Default, Copy, Clone)]
pub struct NullVlcLogger;

impl VlcLogger for NullVlcLogger {
    fn log(&mut self, _level: DrmLogLevel, _msg: &str) {}
}

/// Error returned by a DRM `ioctl` invocation, preserving `errno` / `io::ErrorKind`
/// semantics for [`vlc_drm_ioctl`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DrmIoctlError {
    pub kind: io::ErrorKind,
    pub raw_os_error: Option<i32>,
    pub message: String,
}

impl DrmIoctlError {
    /// Creates a [`DrmIoctlError`] from a `std::io::Error`.
    pub fn from_io(err: io::Error) -> Self {
        Self {
            kind: err.kind(),
            raw_os_error: err.raw_os_error(),
            message: err.to_string(),
        }
    }

    /// Creates a [`DrmIoctlError`] with an explicit POSIX errno code.
    pub fn from_errno(errno: i32, message: impl Into<String>) -> Self {
        let kind = match errno {
            DRM_ERRNO_EINTR => io::ErrorKind::Interrupted,
            DRM_ERRNO_EAGAIN => io::ErrorKind::WouldBlock,
            DRM_ERRNO_EINVAL => io::ErrorKind::InvalidInput,
            _ => io::ErrorKind::Other,
        };
        Self {
            kind,
            raw_os_error: Some(errno),
            message: message.into(),
        }
    }

    /// Returns `true` when the error corresponds to `EINTR` or `EAGAIN`, matching
    /// `vlc_drm_ioctl`'s retry condition `(errno == EINTR || errno == EAGAIN)`.
    pub const fn is_retryable(&self) -> bool {
        matches!(
            self.kind,
            io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock
        ) || matches!(
            self.raw_os_error,
            Some(DRM_ERRNO_EINTR) | Some(DRM_ERRNO_EAGAIN)
        )
    }

    /// Converts this error into [`VlcError`].
    pub fn into_vlc_error(self) -> VlcError {
        VlcError::Io(self.to_string())
    }
}

impl fmt::Display for DrmIoctlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.raw_os_error {
            Some(code) => write!(f, "DRM ioctl error (errno {code}): {}", self.message),
            None => write!(f, "DRM ioctl error: {}", self.message),
        }
    }
}

impl std::error::Error for DrmIoctlError {}

impl From<io::Error> for DrmIoctlError {
    fn from(err: io::Error) -> Self {
        Self::from_io(err)
    }
}

impl From<DrmIoctlError> for VlcError {
    fn from(err: DrmIoctlError) -> Self {
        err.into_vlc_error()
    }
}

/// Picture video format descriptor corresponding to `video_format_t` fields
/// required by DRM dumb buffer and plane format negotiation.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DrmVideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub sar: VlcRational,
    pub bits_per_pixel: u32,
}

impl Default for DrmVideoFormat {
    fn default() -> Self {
        Self {
            chroma: VLC_DRM_INVALID_FOURCC,
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            x_offset: 0,
            y_offset: 0,
            sar: VlcRational::default(),
            bits_per_pixel: 0,
        }
    }
}

impl DrmVideoFormat {
    /// Creates a new [`DrmVideoFormat`] with visible dimensions equal to coded dimensions.
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32, bits_per_pixel: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            x_offset: 0,
            y_offset: 0,
            sar: VlcRational::new(1, 1),
            bits_per_pixel,
        }
    }

    /// Validates that dimensions and visible crop rectangle are consistent.
    pub const fn is_valid(&self) -> bool {
        self.width > 0
            && self.height > 0
            && self.x_offset <= self.width
            && self.y_offset <= self.height
            && self.visible_width <= self.width.saturating_sub(self.x_offset)
            && self.visible_height <= self.height.saturating_sub(self.y_offset)
    }
}

/// Plane geometry for a DRM dumb buffer picture (`plane_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DrmPicturePlane {
    pub pitch: u32,
    pub lines: u32,
    pub pixel_pitch: u32,
    pub offset: usize,
    pub visible_pitch: u32,
    pub visible_lines: u32,
}

/// DRM dumb buffer picture representation corresponding to `picture_t`
/// returned by [`vlc_drm_dumb_alloc`] and [`vlc_drm_dumb_alloc_fb`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DrmPicture {
    pub format: DrmVideoFormat,
    pub fd: DrmFd,
    pub handle: u32,
    pub fb_id: u32,
    pub size: usize,
    pub planes: Vec<DrmPicturePlane>,
    pub data: Vec<u8>,
}

impl DrmPicture {
    /// Creates a new [`DrmPicture`] wrapping an allocated DRM dumb buffer.
    pub fn new(
        format: DrmVideoFormat,
        fd: DrmFd,
        handle: u32,
        fb_id: u32,
        planes: Vec<DrmPicturePlane>,
        data: Vec<u8>,
    ) -> Self {
        let size = data.len();
        Self {
            format,
            fd,
            handle,
            fb_id,
            size,
            planes,
            data,
        }
    }
}

/// Backend interface implementing the declarations in `modules/video_output/drm/vlc_drm.h`.
///
/// Implementations live in the sibling DRM module files (`fourcc.c`, `buffers.c`,
/// `planes.c`) or in deterministic test backends.
pub trait VlcDrmBackend {
    /// Converts a VLC pixel format to DRM (`vlc_drm_fourcc`).
    ///
    /// Returns [`DRM_FORMAT_INVALID`] (`0`) if not found.
    fn drm_fourcc(&self, vlc_fourcc: VlcFourcc) -> DrmFourcc;

    /// Converts a DRM pixel format to VLC (`vlc_fourcc_drm`).
    ///
    /// Returns [`VLC_DRM_INVALID_FOURCC`] (`VlcFourcc(0)`) if not found.
    fn fourcc_drm(&self, drm_fourcc: DrmFourcc) -> VlcFourcc;

    /// Allocates a DRM dumb buffer (`vlc_drm_dumb_alloc`).
    fn dumb_alloc(
        &mut self,
        logger: Option<&mut dyn VlcLogger>,
        fd: DrmFd,
        fmt: &DrmVideoFormat,
    ) -> VlcResult<DrmPicture>;

    /// Allocates a DRM dumb frame buffer (`vlc_drm_dumb_alloc_fb`).
    fn dumb_alloc_fb(
        &mut self,
        logger: Option<&mut dyn VlcLogger>,
        fd: DrmFd,
        fmt: &DrmVideoFormat,
    ) -> VlcResult<DrmPicture>;

    /// Finds the index (`0..32`) of a CRTC (`vlc_drm_get_crtc_index`).
    fn get_crtc_index(&self, fd: DrmFd, crtc_id: DrmObjectId) -> VlcResult<usize>;

    /// Finds the primary plane object ID and format count of a CRTC
    /// (`vlc_drm_get_crtc_primary_plane`).
    ///
    /// Returns `(plane_id, nfmts)` on success, or `None` on error.
    fn get_crtc_primary_plane(&self, fd: DrmFd, crtc_idx: u32) -> Option<(DrmObjectId, usize)>;

    /// Finds the best matching DRM format for a plane (`vlc_drm_find_best_format`).
    ///
    /// Returns [`DRM_FORMAT_INVALID`] (`0`) on failure.
    fn find_best_format(
        &self,
        fd: DrmFd,
        plane_id: DrmObjectId,
        nfmt: usize,
        chroma: VlcFourcc,
    ) -> DrmFourcc;
}

/// Converts a VLC pixel format to DRM (`vlc_drm_fourcc`).
///
/// Returns [`DRM_FORMAT_INVALID`] if not found.
pub fn vlc_drm_fourcc<B: VlcDrmBackend + ?Sized>(backend: &B, vlc_fourcc: VlcFourcc) -> DrmFourcc {
    backend.drm_fourcc(vlc_fourcc)
}

/// Converts a DRM pixel format to VLC (`vlc_fourcc_drm`).
///
/// Returns [`VLC_DRM_INVALID_FOURCC`] (`0`) if not found.
pub fn vlc_fourcc_drm<B: VlcDrmBackend + ?Sized>(backend: &B, drm_fourcc: DrmFourcc) -> VlcFourcc {
    backend.fourcc_drm(drm_fourcc)
}

/// Allocates a DRM dumb buffer (`vlc_drm_dumb_alloc`).
///
/// Returns `None` on error, matching the C `NULL` return contract.
pub fn vlc_drm_dumb_alloc<B: VlcDrmBackend + ?Sized>(
    backend: &mut B,
    logger: Option<&mut dyn VlcLogger>,
    fd: DrmFd,
    fmt: &DrmVideoFormat,
) -> Option<DrmPicture> {
    if fd < 0 || !fmt.is_valid() {
        return None;
    }
    backend.dumb_alloc(logger, fd, fmt).ok()
}

/// Allocates a DRM dumb frame buffer (`vlc_drm_dumb_alloc_fb`).
///
/// Returns `None` on error, matching the C `NULL` return contract.
pub fn vlc_drm_dumb_alloc_fb<B: VlcDrmBackend + ?Sized>(
    backend: &mut B,
    logger: Option<&mut dyn VlcLogger>,
    fd: DrmFd,
    fmt: &DrmVideoFormat,
) -> Option<DrmPicture> {
    if fd < 0 || !fmt.is_valid() {
        return None;
    }
    backend.dumb_alloc_fb(logger, fd, fmt).ok()
}

/// Returns the DRM framebuffer identifier associated with a dumb buffer picture
/// (`vlc_drm_dumb_get_fb_id`).
pub const fn vlc_drm_dumb_get_fb_id(pic: &DrmPicture) -> u32 {
    pic.fb_id
}

/// Finds the bitmask index (`0..32`) of a CRTC (`vlc_drm_get_crtc_index`).
///
/// Returns an error if `fd < 0`, the CRTC is not found, or its index exceeds
/// `VLC_DRM_MAX_CRTCS - 1`.
pub fn vlc_drm_get_crtc_index<B: VlcDrmBackend + ?Sized>(
    backend: &B,
    fd: DrmFd,
    crtc_id: DrmObjectId,
) -> VlcResult<usize> {
    if fd < 0 {
        return Err(VlcError::InvalidArg("negative DRM file descriptor".into()));
    }
    let idx = backend.get_crtc_index(fd, crtc_id)?;
    if idx >= VLC_DRM_MAX_CRTCS {
        return Err(VlcError::InvalidArg(format!(
            "CRTC index {idx} exceeds 32-bit bitmask limit"
        )));
    }
    Ok(idx)
}

/// C-compatible wrapper for [`vlc_drm_get_crtc_index`] returning `0..=31` on
/// success or `-1` on error.
pub fn vlc_drm_get_crtc_index_raw<B: VlcDrmBackend + ?Sized>(
    backend: &B,
    fd: DrmFd,
    crtc_id: DrmObjectId,
) -> i32 {
    match vlc_drm_get_crtc_index(backend, fd, crtc_id) {
        Ok(idx) => idx as i32,
        Err(_) => -1,
    }
}

/// Converts a CRTC index (`0..32`) to its 32-bit `possible_crtcs` bitmask.
pub const fn vlc_drm_crtc_mask(idx: usize) -> Option<DrmCrtcMask> {
    if idx < VLC_DRM_MAX_CRTCS {
        Some(1u32 << idx)
    } else {
        None
    }
}

/// Finds the primary plane of a CRTC (`vlc_drm_get_crtc_primary_plane`).
///
/// Returns `(plane_id, nfmts)` on success, or `(0, 0)` on error.
pub fn vlc_drm_get_crtc_primary_plane<B: VlcDrmBackend + ?Sized>(
    backend: &B,
    fd: DrmFd,
    idx: u32,
    nfmts: &mut usize,
) -> DrmObjectId {
    if fd < 0 || (idx as usize) >= VLC_DRM_MAX_CRTCS {
        *nfmts = 0;
        return 0;
    }
    match backend.get_crtc_primary_plane(fd, idx) {
        Some((plane_id, count)) if plane_id != 0 => {
            *nfmts = count;
            plane_id
        }
        _ => {
            *nfmts = 0;
            0
        }
    }
}

/// Finds the best matching DRM format for a plane (`vlc_drm_find_best_format`).
///
/// Returns [`DRM_FORMAT_INVALID`] (`0`) on failure.
pub fn vlc_drm_find_best_format<B: VlcDrmBackend + ?Sized>(
    backend: &B,
    fd: DrmFd,
    plane_id: DrmObjectId,
    nfmt: usize,
    chroma: VlcFourcc,
) -> DrmFourcc {
    if fd < 0 || plane_id == 0 || nfmt == 0 || chroma == VLC_DRM_INVALID_FOURCC {
        return DRM_FORMAT_INVALID;
    }
    backend.find_best_format(fd, plane_id, nfmt, chroma)
}

/// Executes a DRM `ioctl` operation, retrying automatically while the call
/// fails with `EINTR` or `EAGAIN` (`vlc_drm_ioctl`).
pub fn vlc_drm_ioctl<F, R>(fd: DrmFd, cmd: DrmIoctlCmd, mut op: F) -> Result<R, DrmIoctlError>
where
    F: FnMut(DrmFd, DrmIoctlCmd) -> Result<R, DrmIoctlError>,
{
    loop {
        match op(fd, cmd) {
            Ok(val) => return Ok(val),
            Err(err) if err.is_retryable() => continue,
            Err(err) => return Err(err),
        }
    }
}

/// `std::io::Result` variant of [`vlc_drm_ioctl`] retrying on
/// [`io::ErrorKind::Interrupted`] (`EINTR`) and [`io::ErrorKind::WouldBlock`] (`EAGAIN`).
pub fn vlc_drm_ioctl_io<F, R>(fd: DrmFd, cmd: DrmIoctlCmd, mut op: F) -> io::Result<R>
where
    F: FnMut(DrmFd, DrmIoctlCmd) -> io::Result<R>,
{
    loop {
        match op(fd, cmd) {
            Ok(val) => return Ok(val),
            Err(err)
                if matches!(
                    err.kind(),
                    io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock
                ) =>
            {
                continue;
            }
            Err(err) => return Err(err),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockDrmBackend {
        mappings: Vec<(DrmFourcc, VlcFourcc)>,
        crtcs: Vec<DrmObjectId>,
        primary_plane: Option<(DrmObjectId, usize)>,
        next_fb_id: u32,
    }

    impl MockDrmBackend {
        fn new() -> Self {
            Self {
                mappings: vec![
                    (0x3432_5258, VlcFourcc::from_bytes(*b"RV32")),
                    (0x3231_5559, VlcFourcc::from_bytes(*b"I420")),
                ],
                crtcs: vec![31, 42, 55],
                primary_plane: Some((77, 2)),
                next_fb_id: 100,
            }
        }
    }

    impl VlcDrmBackend for MockDrmBackend {
        fn drm_fourcc(&self, vlc_fourcc: VlcFourcc) -> DrmFourcc {
            self.mappings
                .iter()
                .find(|(_, v)| *v == vlc_fourcc)
                .map(|(d, _)| *d)
                .unwrap_or(DRM_FORMAT_INVALID)
        }

        fn fourcc_drm(&self, drm_fourcc: DrmFourcc) -> VlcFourcc {
            self.mappings
                .iter()
                .find(|(d, _)| *d == drm_fourcc)
                .map(|(_, v)| *v)
                .unwrap_or(VLC_DRM_INVALID_FOURCC)
        }

        fn dumb_alloc(
            &mut self,
            _logger: Option<&mut dyn VlcLogger>,
            fd: DrmFd,
            fmt: &DrmVideoFormat,
        ) -> VlcResult<DrmPicture> {
            let stride = fmt.width * (fmt.bits_per_pixel.max(8) / 8);
            let total = (stride * fmt.height) as usize;
            let plane = DrmPicturePlane {
                pitch: stride,
                lines: fmt.height,
                pixel_pitch: fmt.bits_per_pixel.max(8) / 8,
                offset: 0,
                visible_pitch: fmt.visible_width * (fmt.bits_per_pixel.max(8) / 8),
                visible_lines: fmt.visible_height,
            };
            Ok(DrmPicture::new(
                fmt.clone(),
                fd,
                1,
                0,
                vec![plane],
                vec![0u8; total],
            ))
        }

        fn dumb_alloc_fb(
            &mut self,
            logger: Option<&mut dyn VlcLogger>,
            fd: DrmFd,
            fmt: &DrmVideoFormat,
        ) -> VlcResult<DrmPicture> {
            let mut pic = self.dumb_alloc(logger, fd, fmt)?;
            self.next_fb_id += 1;
            pic.fb_id = self.next_fb_id;
            Ok(pic)
        }

        fn get_crtc_index(&self, _fd: DrmFd, crtc_id: DrmObjectId) -> VlcResult<usize> {
            self.crtcs
                .iter()
                .position(|&id| id == crtc_id)
                .ok_or_else(|| VlcError::NotFound(format!("CRTC {crtc_id} not found")))
        }

        fn get_crtc_primary_plane(&self, _fd: DrmFd, crtc_idx: u32) -> Option<(DrmObjectId, usize)> {
            if (crtc_idx as usize) < self.crtcs.len() {
                self.primary_plane
            } else {
                None
            }
        }

        fn find_best_format(
            &self,
            _fd: DrmFd,
            _plane_id: DrmObjectId,
            _nfmt: usize,
            chroma: VlcFourcc,
        ) -> DrmFourcc {
            self.drm_fourcc(chroma)
        }
    }

    #[test]
    fn ioctl_retries_eintr_and_eagain_then_succeeds() {
        let mut attempts = 0usize;
        let result = vlc_drm_ioctl(3, 0xC020_64B2, |_fd, _cmd| {
            attempts += 1;
            match attempts {
                1 => Err(DrmIoctlError::from_errno(DRM_ERRNO_EINTR, "interrupted")),
                2 => Err(DrmIoctlError::from_errno(DRM_ERRNO_EAGAIN, "try again")),
                _ => Ok(42u32),
            }
        });
        assert_eq!(result, Ok(42));
        assert_eq!(attempts, 3);
    }

    #[test]
    fn ioctl_stops_on_non_retryable_error() {
        let mut attempts = 0usize;
        let err = vlc_drm_ioctl_io::<_, ()>(3, 0x1234, |_fd, _cmd| {
            attempts += 1;
            if attempts == 1 {
                Err(io::Error::new(io::ErrorKind::Interrupted, "eintr"))
            } else {
                Err(io::Error::new(io::ErrorKind::InvalidInput, "einval"))
            }
        })
        .unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
        assert_eq!(attempts, 2);
    }

    #[test]
    fn fourcc_and_dumb_buffer_fb_id_round_trip() {
        let mut backend = MockDrmBackend::new();
        let rv32 = VlcFourcc::from_bytes(*b"RV32");
        let drm_fmt = vlc_drm_fourcc(&backend, rv32);
        assert_eq!(drm_fmt, 0x3432_5258);
        assert_eq!(vlc_fourcc_drm(&backend, drm_fmt), rv32);
        assert_eq!(
            vlc_drm_fourcc(&backend, VlcFourcc::from_bytes(*b"NOPE")),
            DRM_FORMAT_INVALID
        );

        let fmt = DrmVideoFormat::new(rv32, 16, 8, 32);
        assert!(fmt.is_valid());
        let mut logger = NullVlcLogger;
        let pic = vlc_drm_dumb_alloc(&mut backend, Some(&mut logger), 5, &fmt).unwrap();
        assert_eq!(vlc_drm_dumb_get_fb_id(&pic), 0);
        assert_eq!(pic.size, 16 * 8 * 4);

        let fb_pic = vlc_drm_dumb_alloc_fb(&mut backend, None, 5, &fmt).unwrap();
        assert_eq!(vlc_drm_dumb_get_fb_id(&fb_pic), 101);
        assert!(vlc_drm_dumb_alloc(&mut backend, None, -1, &fmt).is_none());
    }

    #[test]
    fn crtc_index_primary_plane_and_best_format() {
        let backend = MockDrmBackend::new();
        assert_eq!(vlc_drm_get_crtc_index(&backend, 4, 42), Ok(1));
        assert_eq!(vlc_drm_get_crtc_index_raw(&backend, 4, 42), 1);
        assert_eq!(vlc_drm_get_crtc_index_raw(&backend, 4, 999), -1);
        assert_eq!(vlc_drm_crtc_mask(1), Some(0b10));
        assert_eq!(vlc_drm_crtc_mask(VLC_DRM_MAX_CRTCS), None);

        let mut nfmts = 0;
        let plane_id = vlc_drm_get_crtc_primary_plane(&backend, 4, 1, &mut nfmts);
        assert_eq!(plane_id, 77);
        assert_eq!(nfmts, 2);

        let best = vlc_drm_find_best_format(
            &backend,
            4,
            plane_id,
            nfmts,
            VlcFourcc::from_bytes(*b"I420"),
        );
        assert_eq!(best, 0x3231_5559);
        assert_eq!(
            vlc_drm_find_best_format(&backend, 4, 0, nfmts, VlcFourcc::from_bytes(*b"I420")),
            DRM_FORMAT_INVALID
        );
    }
}
