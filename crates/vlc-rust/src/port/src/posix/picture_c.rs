//! Pure-Rust port of `videolan/vlc` `src/posix/picture.c`.
//!
//! Upstream provenance:
//! - File: `src/posix/picture.c`
//! - Copyright (C) 2018 Rémi Denis-Courmont
//! - License: LGPL-2.1-or-later (compatible with GPL-2.0-or-later)
//!
//! Provides POSIX anonymous shared-memory (`vlc_memfd` + `ftruncate` + `mmap`)
//! picture buffer allocation and deallocation using safe pure-Rust buffers.

use std::sync::atomic::{AtomicI32, Ordering};

use crate::prelude::*;

/// Sentinel representing an invalid POSIX file descriptor (`-1`).
pub const INVALID_FD: i32 = -1;

/// Page protection flag: pages may be read (`PROT_READ`).
pub const PROT_READ: u32 = 0x1;

/// Page protection flag: pages may be written (`PROT_WRITE`).
pub const PROT_WRITE: u32 = 0x2;

/// Mapping flag: share changes (`MAP_SHARED`).
pub const MAP_SHARED: u32 = 0x01;

static NEXT_MEMFD: AtomicI32 = AtomicI32::new(3);

/// Allocates a fresh non-stdio virtual memory file descriptor identifier
/// mirroring `vlc_memfd()`.
fn vlc_memfd() -> i32 {
    NEXT_MEMFD
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |cur| {
            let next = if cur >= i32::MAX - 1 || cur < 3 {
                3
            } else {
                cur + 1
            };
            Some(next)
        })
        .unwrap_or(3)
}

/// Safe pure-Rust representation of a `mmap`-backed anonymous picture buffer
/// allocated by [`picture_Allocate`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureAllocation {
    fd: i32,
    size: usize,
    prot: u32,
    flags: u32,
    data: Vec<u8>,
}

impl PictureAllocation {
    /// Returns the associated file descriptor handle.
    pub fn fd(&self) -> i32 {
        self.fd
    }

    /// Returns the mapped byte length.
    pub fn size(&self) -> usize {
        self.size
    }

    /// Returns the protection bitmask (`PROT_READ | PROT_WRITE`).
    pub fn prot(&self) -> u32 {
        self.prot
    }

    /// Returns the mapping flags (`MAP_SHARED`).
    pub fn flags(&self) -> u32 {
        self.flags
    }

    /// Returns an immutable view of the mapped picture bytes.
    pub fn as_slice(&self) -> &[u8] {
        &self.data
    }

    /// Returns a mutable view of the mapped picture bytes.
    pub fn as_mut_slice(&mut self) -> &mut [u8] {
        &mut self.data
    }

    /// Consumes the allocation and returns its owned byte buffer.
    pub fn into_vec(self) -> Vec<u8> {
        self.data
    }
}

/// Allocates a zero-initialized shared picture buffer of `size` bytes backed
/// by a virtual `vlc_memfd` handle.
///
/// Mirrors the error semantics of `src/posix/picture.c`:
/// - `size == 0` fails with [`VlcError::InvalidArg`] (matching `mmap` `EINVAL`).
/// - Out-of-memory or capacity overflow fails with [`VlcError::NoMem`].
pub fn picture_allocate(size: usize) -> VlcResult<(i32, PictureAllocation)> {
    if size == 0 {
        return Err(VlcError::InvalidArg(
            "picture allocation size must be non-zero".to_string(),
        ));
    }

    let fd = vlc_memfd();
    if fd == INVALID_FD {
        return Err(VlcError::Generic("vlc_memfd failed".to_string()));
    }

    let mut data = Vec::new();
    if data.try_reserve_exact(size).is_err() {
        return Err(VlcError::NoMem);
    }
    data.resize(size, 0);

    let alloc = PictureAllocation {
        fd,
        size,
        prot: PROT_READ | PROT_WRITE,
        flags: MAP_SHARED,
        data,
    };

    Ok((fd, alloc))
}

/// C-compatible wrapper for `void *picture_Allocate(int *restrict fdp, size_t size)`.
///
/// On success, writes the descriptor into `*fdp` and returns `Some(allocation)`.
/// On failure, leaves `*fdp` unmodified and returns `None` (equivalent to `NULL`).
pub fn picture_Allocate(fdp: &mut i32, size: usize) -> Option<PictureAllocation> {
    match picture_allocate(size) {
        Ok((fd, alloc)) => {
            *fdp = fd;
            Some(alloc)
        }
        Err(_) => None,
    }
}

/// Checked deallocation corresponding to `picture_Deallocate(int fd, void *base, size_t size)`.
///
/// Validates that `fd` and `size` match the allocation, releases the mapped
/// backing buffer (`munmap`), and invalidates the descriptor (`vlc_close`).
pub fn picture_deallocate(fd: i32, mut base: PictureAllocation, size: usize) -> VlcResult<()> {
    if fd == INVALID_FD || base.fd != fd {
        return Err(VlcError::InvalidArg(
            "mismatched file descriptor in picture_deallocate".to_string(),
        ));
    }
    if base.size != size {
        return Err(VlcError::InvalidArg(
            "mismatched size in picture_deallocate".to_string(),
        ));
    }

    base.data.clear();
    base.data.shrink_to_fit();
    base.fd = INVALID_FD;
    Ok(())
}

/// C-compatible wrapper for `void picture_Deallocate(int fd, void *base, size_t size)`.
pub fn picture_Deallocate(fd: i32, base: PictureAllocation, size: usize) {
    let _ = picture_deallocate(fd, base, size);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allocate_and_deallocate_zero_filled_buffer() {
        let mut fd = INVALID_FD;
        let mut alloc = picture_Allocate(&mut fd, 4096).expect("allocation should succeed");

        assert!(fd >= 3);
        assert_eq!(alloc.fd(), fd);
        assert_eq!(alloc.size(), 4096);
        assert_eq!(alloc.prot(), PROT_READ | PROT_WRITE);
        assert_eq!(alloc.flags(), MAP_SHARED);
        assert!(alloc.as_slice().iter().all(|&b| b == 0));

        alloc.as_mut_slice()[0] = 0xAA;
        alloc.as_mut_slice()[4095] = 0x55;
        assert_eq!(alloc.as_slice()[0], 0xAA);
        assert_eq!(alloc.as_slice()[4095], 0x55);

        picture_Deallocate(fd, alloc, 4096);
    }

    #[test]
    fn allocate_zero_size_fails_without_modifying_fdp() {
        let mut fd = -42;
        assert!(picture_Allocate(&mut fd, 0).is_none());
        assert_eq!(fd, -42);
    }

    #[test]
    fn allocate_overflow_size_returns_nomem() {
        assert_eq!(picture_allocate(usize::MAX), Err(VlcError::NoMem));
    }

    #[test]
    fn deallocate_validates_fd_and_size() {
        let (fd, alloc) = picture_allocate(64).expect("64-byte allocation should succeed");
        assert!(matches!(
            picture_deallocate(fd + 1, alloc.clone(), 64),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            picture_deallocate(fd, alloc.clone(), 32),
            Err(VlcError::InvalidArg(_))
        ));
        assert_eq!(picture_deallocate(fd, alloc, 64), Ok(()));
    }
}
