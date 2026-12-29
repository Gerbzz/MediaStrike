//! Pure-Rust port of `videolan/vlc` `include/vlc_block_helper.h`
//! (Helper functions for data blocks management — `block_bytestream_t` and
//! startcode search helpers).
//!
//! Upstream provenance:
//! - File: `include/vlc_block_helper.h`
//! - Copyright (C) 2003-2017 VLC authors and VideoLAN
//! - Author: Gildas Bazin <gbazin@netcourrier.com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::VecDeque;

use crate::prelude::*;

/// Optimized startcode scanner callback (`block_startcode_helper_t`).
///
/// Given a contiguous slice `&buf[offset..]` inside a single block, returns
/// `Some(rel_index)` pointing to the start of a matching startcode within that
/// slice, or `None` if no full startcode begins in the slice.
pub type BlockStartcodeHelper = fn(&[u8]) -> Option<usize>;

/// Custom per-byte startcode matcher callback (`block_startcode_matcher_t`).
///
/// Called with `(current_byte, match_index, startcode_pattern)` and returns
/// `true` when `current_byte` matches position `match_index`.
pub type BlockStartcodeMatcher = fn(u8, usize, &[u8]) -> bool;

/// C-compatible alias for [`BlockStartcodeHelper`].
#[allow(non_camel_case_types)]
pub type block_startcode_helper_t = BlockStartcodeHelper;

/// C-compatible alias for [`BlockStartcodeMatcher`].
#[allow(non_camel_case_types)]
pub type block_startcode_matcher_t = BlockStartcodeMatcher;

/// Chained packet/frame byte stream (`block_bytestream_t`).
///
/// Manages a FIFO queue of [`VlcFrame`] blocks with non-destructive peeking,
/// advancing reads, partial-block flushing, tail/head popping, and
/// cross-block startcode scanning.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BlockBytestream {
    /// Queued data blocks (`p_chain` .. tail).
    blocks: VecDeque<VlcFrame>,
    /// Index of the current read block (`p_block`) inside `blocks`.
    read_index: usize,
    /// Byte read offset within `blocks[read_index]` (`i_block_offset`).
    block_offset: usize,
    /// Total bytes across fully-read blocks preceding `read_index` (`i_base_offset`).
    base_offset: usize,
    /// Total bytes across all blocks currently held in `blocks` (`i_total`).
    total: usize,
}

/// C-compatible alias for [`BlockBytestream`].
#[allow(non_camel_case_types)]
pub type block_bytestream_t = BlockBytestream;

impl BlockBytestream {
    /// Creates an empty [`BlockBytestream`] (`block_BytestreamInit`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Resets the bytestream to its initial empty state (`block_BytestreamInit`).
    pub fn init(&mut self) {
        self.blocks.clear();
        self.read_index = 0;
        self.block_offset = 0;
        self.base_offset = 0;
        self.total = 0;
    }

    /// Releases all blocks held by the bytestream (`block_BytestreamRelease`).
    pub fn release(&mut self) {
        self.blocks.clear();
        self.read_index = 0;
        self.block_offset = 0;
        self.base_offset = 0;
        self.total = 0;
    }

    /// Flushes all data (both read and unread) from the bytestream
    /// (`block_BytestreamEmpty`).
    pub fn empty(&mut self) {
        self.release();
        self.init();
    }

    /// Flushes all already-read data from the bytestream (`block_BytestreamFlush`).
    pub fn flush(&mut self) {
        while self.read_index > 0 {
            if let Some(block) = self.blocks.pop_front() {
                let len = block.data.len();
                self.total = self.total.saturating_sub(len);
                self.base_offset = self.base_offset.saturating_sub(len);
                self.read_index -= 1;
            } else {
                self.read_index = 0;
                break;
            }
        }

        while let Some(front) = self.blocks.front() {
            if front.data.len() == self.block_offset {
                let len = front.data.len();
                self.blocks.pop_front();
                self.total = self.total.saturating_sub(len);
                self.block_offset = 0;
            } else {
                break;
            }
        }
    }

    /// Appends a single [`VlcFrame`] to the end of the bytestream
    /// (`block_BytestreamPush`).
    pub fn push(&mut self, block: VlcFrame) {
        self.total = self.total.saturating_add(block.data.len());
        self.blocks.push_back(block);
    }

    /// Appends a chain of [`VlcFrame`] blocks to the end of the bytestream.
    pub fn push_chain<I>(&mut self, blocks: I)
    where
        I: IntoIterator<Item = VlcFrame>,
    {
        for block in blocks {
            self.push(block);
        }
    }

    /// Returns the number of unread bytes remaining in the bytestream
    /// (`block_BytestreamRemaining`).
    pub fn remaining(&self) -> usize {
        let consumed = self.base_offset.saturating_add(self.block_offset);
        self.total.saturating_sub(consumed)
    }

    /// Returns the total byte count across all queued blocks (read + unread).
    pub fn total_bytes(&self) -> usize {
        self.total
    }

    /// Returns the current base offset of previous blocks before the read cursor.
    pub fn base_offset(&self) -> usize {
        self.base_offset
    }

    /// Returns the current byte offset within the active read block.
    pub fn block_offset(&self) -> usize {
        self.block_offset
    }

    /// Returns the number of blocks currently retained in the bytestream.
    pub fn block_count(&self) -> usize {
        self.blocks.len()
    }

    /// Returns `true` if no unread bytes remain in the bytestream.
    pub fn is_empty(&self) -> bool {
        self.remaining() == 0
    }

    /// Flushes already-read data and pops a block from the bytestream
    /// (`block_BytestreamPop`).
    ///
    /// Matches upstream VLC semantics:
    /// - Returns `None` if no unread block remains after flushing.
    /// - If only a single block remains, strips the already-read prefix
    ///   (`block_offset` bytes), empties the bytestream, and returns it.
    /// - If two or more blocks remain, pops and returns the **last** block in
    ///   the chain.
    pub fn pop(&mut self) -> Option<VlcFrame> {
        self.flush();

        if self.blocks.is_empty() {
            return None;
        }

        if self.blocks.len() == 1 {
            let mut block = self.blocks.pop_front()?;
            if self.block_offset > 0 {
                let drain_len = self.block_offset.min(block.data.len());
                block.data.drain(..drain_len);
            }
            self.block_offset = 0;
            self.total = 0;
            self.base_offset = 0;
            self.read_index = 0;
            return Some(block);
        }

        let block = self.blocks.pop_back()?;
        self.total = self.total.saturating_sub(block.data.len());
        Some(block)
    }

    /// Checks whether at least `size` unread bytes are available (`block_WaitBytes`).
    pub fn wait_bytes(&self, size: usize) -> VlcResult<()> {
        if self.remaining() >= size {
            Ok(())
        } else {
            Err(VlcError::Generic("insufficient bytes in bytestream".into()))
        }
    }

    /// Copies `dst.len()` unread bytes into `dst` without advancing the read cursor
    /// (`block_PeekBytes`).
    pub fn peek_bytes(&self, dst: &mut [u8]) -> VlcResult<()> {
        let mut size = dst.len();
        if self.remaining() < size {
            return Err(VlcError::Generic("insufficient bytes to peek".into()));
        }
        if size == 0 {
            return Ok(());
        }

        let mut offset = self.block_offset;
        let mut dst_pos = 0;
        for block in self.blocks.iter().skip(self.read_index) {
            let avail = block.data.len().saturating_sub(offset);
            let copy_len = size.min(avail);
            if copy_len > 0 {
                dst[dst_pos..dst_pos + copy_len]
                    .copy_from_slice(&block.data[offset..offset + copy_len]);
                dst_pos += copy_len;
                size -= copy_len;
            }
            offset = 0;
            if size == 0 {
                break;
            }
        }

        Ok(())
    }

    fn consume_bytes(&mut self, mut dst: Option<&mut [u8]>, mut size: usize) -> VlcResult<()> {
        if self.remaining() < size {
            return Err(VlcError::Generic("insufficient bytes to read".into()));
        }

        let mut offset = self.block_offset;
        let mut dst_pos = 0;
        let mut idx = self.read_index;

        while idx < self.blocks.len() {
            let block = &self.blocks[idx];
            let avail = block.data.len().saturating_sub(offset);
            let copy_len = size.min(avail);
            size -= copy_len;

            if copy_len > 0 {
                if let Some(ref mut out) = dst {
                    out[dst_pos..dst_pos + copy_len]
                        .copy_from_slice(&block.data[offset..offset + copy_len]);
                    dst_pos += copy_len;
                }
            }

            if size == 0 {
                self.read_index = idx;
                self.block_offset = offset + copy_len;
                return Ok(());
            }

            self.base_offset += block.data.len();
            offset = 0;
            idx += 1;
        }

        self.read_index = idx;
        self.block_offset = offset;
        Ok(())
    }

    /// Reads `dst.len()` bytes into `dst` and advances the read cursor
    /// (`block_GetBytes`).
    pub fn get_bytes(&mut self, dst: &mut [u8]) -> VlcResult<()> {
        let len = dst.len();
        self.consume_bytes(Some(dst), len)
    }

    /// Advances the read cursor by `size` bytes, discarding them (`block_SkipBytes`).
    pub fn skip_bytes(&mut self, size: usize) -> VlcResult<()> {
        self.consume_bytes(None, size)
    }

    /// Advances the read cursor by 1 byte (`block_SkipByte`).
    pub fn skip_byte(&mut self) -> VlcResult<()> {
        self.consume_bytes(None, 1)
    }

    /// Peeks `dst.len()` bytes starting at `peek_offset` bytes past the current
    /// read cursor (`block_PeekOffsetBytes`).
    pub fn peek_offset_bytes(&self, peek_offset: usize, dst: &mut [u8]) -> VlcResult<()> {
        let Some(needed) = peek_offset.checked_add(dst.len()) else {
            return Err(VlcError::InvalidArg("peek offset + length overflow".into()));
        };
        if self.remaining() < needed {
            return Err(VlcError::Generic(
                "insufficient bytes to peek at offset".into(),
            ));
        }
        if dst.is_empty() {
            return Ok(());
        }

        let mut offset = self.block_offset;
        let mut skip = peek_offset;
        let mut idx = self.read_index;

        while idx < self.blocks.len() {
            let avail = self.blocks[idx].data.len().saturating_sub(offset);
            let step = skip.min(avail);
            skip -= step;
            if skip == 0 {
                offset += step;
                break;
            }
            offset = 0;
            idx += 1;
        }

        let mut size = dst.len();
        let mut dst_pos = 0;
        while idx < self.blocks.len() {
            let block = &self.blocks[idx];
            let avail = block.data.len().saturating_sub(offset);
            let copy_len = size.min(avail);
            if copy_len > 0 {
                dst[dst_pos..dst_pos + copy_len]
                    .copy_from_slice(&block.data[offset..offset + copy_len]);
                dst_pos += copy_len;
                size -= copy_len;
            }
            if size == 0 {
                break;
            }
            offset = 0;
            idx += 1;
        }

        Ok(())
    }

    /// Searches for `startcode` in the bytestream starting at `*offset` bytes
    /// from the current read cursor (`block_FindStartcodeFromOffset`).
    ///
    /// On success, updates `*offset` to the byte offset (relative to the current
    /// read cursor) where the startcode begins and returns `Ok(())`.
    /// On failure, updates `*offset` to the resume offset just before any trailing
    /// partial match (when enough bytes exist to reach the end of the search) and
    /// returns `Err(...)`.
    pub fn find_startcode_from_offset(
        &self,
        offset: &mut usize,
        startcode: &[u8],
        startcode_helper: Option<BlockStartcodeHelper>,
        startcode_matcher: Option<BlockStartcodeMatcher>,
    ) -> VlcResult<()> {
        let startcode_len = startcode.len();
        if startcode_len == 0 {
            return Err(VlcError::InvalidArg("empty startcode".into()));
        }

        let initial_caller_offset = *offset;
        let Some(mut size) = initial_caller_offset.checked_add(self.block_offset) else {
            return Err(VlcError::InvalidArg("startcode offset overflow".into()));
        };

        let mut blk_idx = self.read_index;
        let mut found_start = false;
        while blk_idx < self.blocks.len() {
            let len = self.blocks[blk_idx].data.len();
            if size < len {
                found_start = true;
                break;
            }
            size -= len;
            blk_idx += 1;
        }

        if !found_start {
            return Err(VlcError::Generic(
                "startcode search offset beyond available data".into(),
            ));
        }

        // Caller-relative offset of the start of `blocks[blk_idx]`.
        let mut block_start_caller_offset: i128 = initial_caller_offset as i128 - size as i128;
        let mut i_match: usize = 0;
        let mut blk_idx_backup: usize = 0;
        let mut i_offset_backup: usize = 0;
        let mut block_start_backup: i128 = 0;

        while blk_idx < self.blocks.len() {
            let mut buf = &self.blocks[blk_idx].data;
            let mut i_offset = size;

            while i_offset < buf.len() {
                if let Some(helper) = startcode_helper {
                    if i_match == 0 && (buf.len() - i_offset + 1) > startcode_len {
                        if let Some(rel_pos) = helper(&buf[i_offset..]) {
                            *offset = (block_start_caller_offset
                                + i_offset as i128
                                + rel_pos as i128) as usize;
                            return Ok(());
                        }
                        // Parse remaining boundary bytes with the byte-by-byte loop.
                        if startcode_len == 1 {
                            break;
                        }
                        i_offset = buf.len() + 1 - startcode_len;
                    }
                }

                let matched = if let Some(matcher) = startcode_matcher {
                    matcher(buf[i_offset], i_match, startcode)
                } else {
                    buf[i_offset] == startcode[i_match]
                };

                if matched {
                    if i_match == 0 {
                        blk_idx_backup = blk_idx;
                        i_offset_backup = i_offset;
                        block_start_backup = block_start_caller_offset;
                    }

                    if i_match + 1 == startcode_len {
                        *offset = (block_start_caller_offset
                            + i_offset as i128
                            - i_match as i128) as usize;
                        return Ok(());
                    }

                    i_match += 1;
                } else if i_match != 0 {
                    // False positive: rewind back to the candidate start position.
                    blk_idx = blk_idx_backup;
                    buf = &self.blocks[blk_idx].data;
                    i_offset = i_offset_backup;
                    block_start_caller_offset = block_start_backup;
                    i_match = 0;
                }

                i_offset += 1;
            }

            size = 0;
            block_start_caller_offset += buf.len() as i128;
            blk_idx += 1;
        }

        *offset = (block_start_caller_offset - i_match as i128).max(0) as usize;
        Err(VlcError::Generic("startcode not found".into()))
    }
}

/// Initializes a [`BlockBytestream`] (`block_BytestreamInit`).
#[allow(non_snake_case)]
pub fn block_BytestreamInit(bytestream: &mut BlockBytestream) {
    bytestream.init();
}

/// Releases a [`BlockBytestream`] (`block_BytestreamRelease`).
#[allow(non_snake_case)]
pub fn block_BytestreamRelease(bytestream: &mut BlockBytestream) {
    bytestream.release();
}

/// Flushes all data (read and unread) from a [`BlockBytestream`] (`block_BytestreamEmpty`).
#[allow(non_snake_case)]
pub fn block_BytestreamEmpty(bytestream: &mut BlockBytestream) {
    bytestream.empty();
}

/// Flushes all already-read data from a [`BlockBytestream`] (`block_BytestreamFlush`).
#[allow(non_snake_case)]
pub fn block_BytestreamFlush(bytestream: &mut BlockBytestream) {
    bytestream.flush();
}

/// Pushes a [`VlcFrame`] onto a [`BlockBytestream`] (`block_BytestreamPush`).
#[allow(non_snake_case)]
pub fn block_BytestreamPush(bytestream: &mut BlockBytestream, block: VlcFrame) {
    bytestream.push(block);
}

/// Returns unread bytes remaining in a [`BlockBytestream`] (`block_BytestreamRemaining`).
#[allow(non_snake_case)]
pub fn block_BytestreamRemaining(bytestream: &BlockBytestream) -> usize {
    bytestream.remaining()
}

/// Flushes read data and pops a block from a [`BlockBytestream`] (`block_BytestreamPop`).
#[allow(non_snake_case)]
pub fn block_BytestreamPop(bytestream: &mut BlockBytestream) -> Option<VlcFrame> {
    bytestream.pop()
}

/// Checks if at least `data_len` unread bytes are present (`block_WaitBytes`).
#[allow(non_snake_case)]
pub fn block_WaitBytes(bytestream: &BlockBytestream, data_len: usize) -> VlcResult<()> {
    bytestream.wait_bytes(data_len)
}

/// Peeks `data.len()` unread bytes (`block_PeekBytes`).
#[allow(non_snake_case)]
pub fn block_PeekBytes(bytestream: &BlockBytestream, data: &mut [u8]) -> VlcResult<()> {
    bytestream.peek_bytes(data)
}

/// Reads `data.len()` bytes and advances the cursor (`block_GetBytes`).
#[allow(non_snake_case)]
pub fn block_GetBytes(bytestream: &mut BlockBytestream, data: &mut [u8]) -> VlcResult<()> {
    bytestream.get_bytes(data)
}

/// Skips `data_len` bytes (`block_SkipBytes`).
#[allow(non_snake_case)]
pub fn block_SkipBytes(bytestream: &mut BlockBytestream, data_len: usize) -> VlcResult<()> {
    bytestream.skip_bytes(data_len)
}

/// Skips 1 byte (`block_SkipByte`).
#[allow(non_snake_case)]
pub fn block_SkipByte(bytestream: &mut BlockBytestream) -> VlcResult<()> {
    bytestream.skip_byte()
}

/// Peeks bytes at `peek_offset` bytes past the read cursor (`block_PeekOffsetBytes`).
#[allow(non_snake_case)]
pub fn block_PeekOffsetBytes(
    bytestream: &BlockBytestream,
    peek_offset: usize,
    data: &mut [u8],
) -> VlcResult<()> {
    bytestream.peek_offset_bytes(peek_offset, data)
}

/// Searches for `startcode` starting from `*offset` (`block_FindStartcodeFromOffset`).
#[allow(non_snake_case)]
pub fn block_FindStartcodeFromOffset(
    bytestream: &BlockBytestream,
    offset: &mut usize,
    startcode: &[u8],
    startcode_helper: Option<BlockStartcodeHelper>,
    startcode_matcher: Option<BlockStartcodeMatcher>,
) -> VlcResult<()> {
    bytestream.find_startcode_from_offset(offset, startcode, startcode_helper, startcode_matcher)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_peek_get_skip_and_flush_across_blocks() {
        let mut bs = BlockBytestream::new();
        block_BytestreamInit(&mut bs);
        assert_eq!(block_BytestreamRemaining(&bs), 0);
        assert!(bs.wait_bytes(1).is_err());

        block_BytestreamPush(&mut bs, VlcFrame::new(vec![1, 2, 3]));
        block_BytestreamPush(&mut bs, VlcFrame::new(vec![4, 5, 6, 7]));
        assert_eq!(bs.remaining(), 7);
        assert!(bs.wait_bytes(7).is_ok());
        assert!(bs.wait_bytes(8).is_err());

        let mut peek_buf = [0u8; 5];
        block_PeekBytes(&bs, &mut peek_buf).unwrap();
        assert_eq!(peek_buf, [1, 2, 3, 4, 5]);
        assert_eq!(bs.remaining(), 7);

        block_SkipByte(&mut bs).unwrap();
        block_SkipBytes(&mut bs, 2).unwrap();
        assert_eq!(bs.remaining(), 4);

        let mut out = [0u8; 2];
        block_GetBytes(&mut bs, &mut out).unwrap();
        assert_eq!(out, [4, 5]);
        assert_eq!(bs.remaining(), 2);

        block_BytestreamFlush(&mut bs);
        assert_eq!(bs.block_count(), 1);
        assert_eq!(bs.base_offset(), 0);
        assert_eq!(bs.block_offset(), 2);
        assert_eq!(bs.remaining(), 2);

        block_BytestreamEmpty(&mut bs);
        assert_eq!(bs.remaining(), 0);
        assert_eq!(bs.block_count(), 0);
    }

    #[test]
    fn peek_offset_bytes_crosses_block_boundaries() {
        let mut bs = BlockBytestream::new();
        bs.push(VlcFrame::new(vec![10, 11, 12]));
        bs.push(VlcFrame::new(vec![13, 14]));
        bs.push(VlcFrame::new(vec![15, 16, 17]));
        bs.skip_byte().unwrap();

        let mut buf = [0u8; 4];
        block_PeekOffsetBytes(&bs, 2, &mut buf).unwrap();
        assert_eq!(buf, [13, 14, 15, 16]);
        assert_eq!(bs.remaining(), 7);

        assert!(block_PeekOffsetBytes(&bs, 4, &mut buf).is_err());
    }

    #[test]
    fn pop_handles_empty_single_trimmed_and_multi_block_tail() {
        let mut bs = BlockBytestream::new();
        assert!(block_BytestreamPop(&mut bs).is_none());

        bs.push(VlcFrame::new(vec![1, 2, 3, 4]));
        bs.push(VlcFrame::new(vec![5, 6, 7]));
        bs.skip_bytes(2).unwrap();

        // Two blocks remain -> pops the tail block.
        let tail = block_BytestreamPop(&mut bs).unwrap();
        assert_eq!(tail.data, vec![5, 6, 7]);
        assert_eq!(bs.remaining(), 2);

        // One block remains with block_offset == 2 -> trims prefix and returns it.
        let head = block_BytestreamPop(&mut bs).unwrap();
        assert_eq!(head.data, vec![3, 4]);
        assert_eq!(bs.remaining(), 0);
        assert!(bs.pop().is_none());
    }

    #[test]
    fn find_startcode_cross_block_with_false_positive_backtrack() {
        let mut bs = BlockBytestream::new();
        bs.push(VlcFrame::new(vec![0x99, 0x00, 0x00]));
        bs.push(VlcFrame::new(vec![0x00, 0x01, 0x65]));
        // Advance past the leading 0x99 so block_offset == 1.
        bs.skip_byte().unwrap();

        // Bytes from read cursor: [0x00, 0x00 | 0x00, 0x01, 0x65].
        // Candidate at offset 0 fails on 3rd byte (0x00 != 0x01); backtracks to offset 1.
        let mut offset = 0;
        block_FindStartcodeFromOffset(&bs, &mut offset, &[0x00, 0x00, 0x01], None, None).unwrap();
        assert_eq!(offset, 1);

        // Missing startcode reports resume offset accounting for trailing partial match.
        let mut bs2 = BlockBytestream::new();
        bs2.push(VlcFrame::new(vec![0x11, 0x22, 0x00, 0x00]));
        let mut miss_offset = 1;
        assert!(
            bs2.find_startcode_from_offset(&mut miss_offset, &[0x00, 0x00, 0x01], None, None)
                .is_err()
        );
        assert_eq!(miss_offset, 2);
    }

    #[test]
    fn find_startcode_with_helper_and_custom_matcher() {
        fn annexb_helper(slice: &[u8]) -> Option<usize> {
            slice.windows(3).position(|w| w == [0x00, 0x00, 0x01])
        }

        fn masked_matcher(byte: u8, idx: usize, pat: &[u8]) -> bool {
            if idx == 2 {
                (byte & 0xF0) == (pat[2] & 0xF0)
            } else {
                byte == pat[idx]
            }
        }

        let mut bs = BlockBytestream::new();
        bs.push(VlcFrame::new(vec![0xAA, 0xBB, 0x00, 0x00, 0x01, 0xCC]));

        let mut offset = 0;
        bs.find_startcode_from_offset(&mut offset, &[0x00, 0x00, 0x01], Some(annexb_helper), None)
            .unwrap();
        assert_eq!(offset, 2);

        let mut bs_masked = BlockBytestream::new();
        bs_masked.push(VlcFrame::new(vec![0xFF, 0x00, 0x00]));
        bs_masked.push(VlcFrame::new(vec![0x0A, 0x10]));
        let mut masked_offset = 0;
        bs_masked
            .find_startcode_from_offset(
                &mut masked_offset,
                &[0x00, 0x00, 0x00],
                None,
                Some(masked_matcher),
            )
            .unwrap();
        assert_eq!(masked_offset, 1);
    }
}
