//! Pure-Rust port of `videolan/vlc` `src/test/block_test.c`.
//!
//! Upstream provenance:
//! - File: `src/test/block_test.c` ("Test for block_t stuff")
//! - Copyright (C) 2008 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::prelude::*;

/// Test payload matching `static const char text[]` in `block_test.c` (without trailing NUL).
pub const TEST_TEXT: &str = "This is a test!\nThis file can be deleted safely!\n";

/// Byte slice matching `strlen(text)` in `block_test.c`.
pub const TEST_TEXT_BYTES: &[u8] = TEST_TEXT.as_bytes();

/// NUL-terminated byte slice matching `sizeof(text)` in `block_test.c`.
pub const TEST_TEXT_CSTR: &[u8] = b"This is a test!\nThis file can be deleted safely!\n\0";

static TEMP_FILE_SEQ: AtomicU64 = AtomicU64::new(0);

/// Safe Rust representation of VLC's `block_t` (`vlc_frame_t`) for block allocation,
/// headroom/tailroom reallocation, and file-backed buffer tests.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    frame: VlcFrame,
    writable: bool,
}

impl Block {
    /// Allocates a new writable zero-initialized block of `size` bytes.
    pub fn new(size: usize) -> VlcResult<Self> {
        block_alloc(size)
    }

    /// Wraps an existing [`VlcFrame`] with explicit writability.
    pub fn from_frame(frame: VlcFrame, writable: bool) -> Self {
        Self { frame, writable }
    }

    /// Unwraps into the underlying [`VlcFrame`].
    pub fn into_frame(self) -> VlcFrame {
        self.frame
    }

    /// Returns a shared reference to the underlying [`VlcFrame`].
    pub fn frame(&self) -> &VlcFrame {
        &self.frame
    }

    /// Returns the payload length in bytes (`i_buffer`).
    pub fn len(&self) -> usize {
        self.frame.data.len()
    }

    /// Returns `true` if `i_buffer == 0`.
    pub fn is_empty(&self) -> bool {
        self.frame.data.is_empty()
    }

    /// Returns whether the block's payload buffer is writable.
    pub fn is_writable(&self) -> bool {
        self.writable
    }

    /// Returns an immutable view of `p_buffer[..i_buffer]`.
    pub fn as_slice(&self) -> &[u8] {
        &self.frame.data
    }

    /// Returns a mutable view of `p_buffer[..i_buffer]` if writable.
    pub fn as_mut_slice(&mut self) -> VlcResult<&mut [u8]> {
        if !self.writable {
            return Err(VlcError::InvalidArg(
                "cannot mutably access a read-only block".to_owned(),
            ));
        }
        Ok(&mut self.frame.data)
    }
}

impl From<Block> for VlcFrame {
    fn from(block: Block) -> Self {
        block.frame
    }
}

/// Allocates a zero-initialized writable block (`block_Alloc`).
pub fn block_alloc(size: usize) -> VlcResult<Block> {
    let mut data = Vec::new();
    data.try_reserve_exact(size).map_err(|_| VlcError::NoMem)?;
    data.resize(size, 0);
    Ok(Block {
        frame: VlcFrame::new(data),
        writable: true,
    })
}

/// Reallocates `block` with `prebody` headroom adjustment and `body` bytes starting
/// from the original `p_buffer` (`block_Realloc`).
///
/// Matches VLC `block_Realloc(p_block, i_prebody, i_body)`:
/// - Resulting buffer length is `prebody + body` (checked for underflow/overflow).
/// - If `prebody >= 0`, `prebody` zero bytes are prepended before the preserved prefix of `body` bytes.
/// - If `prebody < 0`, `-prebody` bytes are trimmed from the front of the existing payload.
pub fn block_realloc(block: Block, prebody: isize, body: usize) -> VlcResult<Block> {
    let mut frame = block.frame;
    let old = &frame.data;

    let mut new_data = Vec::new();
    if prebody >= 0 {
        let pre = prebody as usize;
        let new_len = pre.checked_add(body).ok_or(VlcError::NoMem)?;
        new_data.try_reserve_exact(new_len).map_err(|_| VlcError::NoMem)?;
        new_data.resize(new_len, 0);

        let copy_len = old.len().min(body);
        new_data[pre..pre + copy_len].copy_from_slice(&old[..copy_len]);
    } else {
        let trim = prebody.unsigned_abs();
        let new_len = body.checked_sub(trim).ok_or_else(|| {
            VlcError::InvalidArg("block_realloc produced negative buffer size".to_owned())
        })?;
        new_data.try_reserve_exact(new_len).map_err(|_| VlcError::NoMem)?;
        new_data.resize(new_len, 0);

        if trim < old.len() {
            let copy_len = (old.len() - trim).min(new_len);
            new_data[..copy_len].copy_from_slice(&old[trim..trim + copy_len]);
        }
    }

    frame.data = new_data;
    Ok(Block {
        frame,
        writable: true,
    })
}

/// Loads an open file's full contents from offset 0 into a [`Block`] (`block_File`).
///
/// The `write` parameter controls whether the returned block allows in-memory mutation
/// (mirroring `block_File(fd, write)` in VLC).
pub fn block_file(file: &mut File, write: bool) -> VlcResult<Block> {
    file.seek(SeekFrom::Start(0))
        .map_err(|e| VlcError::Io(e.to_string()))?;
    let mut data = Vec::new();
    file.read_to_end(&mut data)
        .map_err(|e| VlcError::Io(e.to_string()))?;
    Ok(Block {
        frame: VlcFrame::new(data),
        writable: write,
    })
}

/// Releases a block (`block_Release`).
pub fn block_release(block: Block) {
    drop(block);
}

struct TempFileCleanup<'a>(&'a Path);

impl Drop for TempFileCleanup<'_> {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.0);
    }
}

fn unique_test_file_path() -> PathBuf {
    let seq = TEMP_FILE_SEQ.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("vlc_block_test_{}_{}.txt", std::process::id(), seq))
}

/// Ports `test_block_File(bool write)` against an explicit path.
pub fn test_block_file_at(path: &Path, write: bool) -> VlcResult<()> {
    let cleanup = TempFileCleanup(path);

    let mut stream = OpenOptions::new()
        .create(true)
        .truncate(true)
        .read(true)
        .write(true)
        .open(path)
        .map_err(|e| VlcError::Io(e.to_string()))?;

    stream
        .write_all(TEST_TEXT_BYTES)
        .map_err(|e| VlcError::Io(e.to_string()))?;
    stream.flush().map_err(|e| VlcError::Io(e.to_string()))?;

    let mut block = block_file(&mut stream, write)?;
    drop(stream);

    if block.len() != TEST_TEXT_BYTES.len() {
        return Err(VlcError::Generic(format!(
            "block length mismatch: expected {}, got {}",
            TEST_TEXT_BYTES.len(),
            block.len()
        )));
    }
    if block.as_slice() != TEST_TEXT_BYTES {
        return Err(VlcError::Generic(
            "block contents did not match written text".to_owned(),
        ));
    }

    if write {
        block.as_mut_slice()?.fill(b'A');
    }
    block_release(block);

    std::mem::forget(cleanup);
    fs::remove_file(path).map_err(|e| VlcError::Io(e.to_string()))?;
    Ok(())
}

/// Ports `test_block_File(bool write)` using an isolated temporary file.
pub fn test_block_file(write: bool) -> VlcResult<()> {
    let path = unique_test_file_path();
    test_block_file_at(&path, write)
}

/// Ports `test_block(void)` from `src/test/block_test.c`.
pub fn test_block() -> VlcResult<()> {
    let mut block = block_alloc(TEST_TEXT_CSTR.len())?;
    block.as_mut_slice()?.copy_from_slice(TEST_TEXT_CSTR);

    block = block_realloc(block, 0, TEST_TEXT_CSTR.len())?;
    if block.len() != TEST_TEXT_CSTR.len() || block.as_slice() != TEST_TEXT_CSTR {
        return Err(VlcError::Generic(
            "block_realloc(0, sizeof(text)) failed".to_owned(),
        ));
    }

    block = block_realloc(block, 200, TEST_TEXT_CSTR.len() + 200)?;
    if block.len() != 200 + TEST_TEXT_CSTR.len() + 200
        || &block.as_slice()[200..200 + TEST_TEXT_CSTR.len()] != TEST_TEXT_CSTR
    {
        return Err(VlcError::Generic(
            "block_realloc(200, sizeof(text) + 200) failed".to_owned(),
        ));
    }

    block = block_realloc(block, -200, TEST_TEXT_CSTR.len() + 200)?;
    if block.len() != TEST_TEXT_CSTR.len() || block.as_slice() != TEST_TEXT_CSTR {
        return Err(VlcError::Generic(
            "block_realloc(-200, sizeof(text) + 200) failed".to_owned(),
        ));
    }

    block_release(block);
    Ok(())
}

/// Ports `main(void)` from `src/test/block_test.c`.
pub fn run_block_tests() -> VlcResult<()> {
    test_block_file(false)?;
    test_block_file(true)?;
    test_block()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_upstream_main_sequence() {
        run_block_tests().expect("upstream block_test.c sequence should pass");
    }

    #[test]
    fn test_readonly_file_block_rejects_mutation() {
        let path = unique_test_file_path();
        let _cleanup = TempFileCleanup(&path);

        {
            let mut f = OpenOptions::new()
                .create(true)
                .truncate(true)
                .read(true)
                .write(true)
                .open(&path)
                .expect("create temp test file");
            f.write_all(TEST_TEXT_BYTES).expect("write test payload");
            f.flush().expect("flush test payload");

            let mut block = block_file(&mut f, false).expect("read block_file");
            assert!(!block.is_writable());
            assert_eq!(block.as_slice(), TEST_TEXT_BYTES);
            assert!(matches!(block.as_mut_slice(), Err(VlcError::InvalidArg(_))));
            block_release(block);
        }
    }

    #[test]
    fn test_realloc_preserves_metadata_and_handles_trim_underflow() {
        let mut block = block_alloc(8).expect("alloc 8 bytes");
        block.frame.pts = vlc_tick_from_ms(1250);
        block.frame.dts = vlc_tick_from_ms(1200);
        block.frame.length = vlc_tick_from_ms(20);
        block.frame.flags = 0x04;
        block.frame.nb_samples = 960;
        block
            .as_mut_slice()
            .expect("writable")
            .copy_from_slice(b"ABCDEFGH");

        let grown = block_realloc(block, 4, 6).expect("prepend 4 bytes and keep 6");
        assert_eq!(grown.len(), 10);
        assert_eq!(&grown.as_slice()[..4], &[0, 0, 0, 0]);
        assert_eq!(&grown.as_slice()[4..], b"ABCDEF");
        assert_eq!(grown.frame().pts, vlc_tick_from_ms(1250));
        assert_eq!(grown.frame().dts, vlc_tick_from_ms(1200));
        assert_eq!(grown.frame().length, vlc_tick_from_ms(20));
        assert_eq!(grown.frame().flags, 0x04);
        assert_eq!(grown.frame().nb_samples, 960);

        let trimmed = block_realloc(grown, -6, 9).expect("trim 6 bytes, leaving 3");
        assert_eq!(trimmed.as_slice(), b"CDE");

        let err = block_realloc(trimmed, -10, 4).expect_err("underflow must fail");
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn test_alloc_overflow_returns_nomem() {
        let res = block_alloc(usize::MAX);
        assert!(matches!(res, Err(VlcError::NoMem)));
    }
}
