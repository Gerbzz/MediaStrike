//! Pure-Rust port of `videolan/vlc` `modules/packetizer/packetizer_helper.h`.
//!
//! Upstream provenance:
//! - File: `modules/packetizer/packetizer_helper.h`
//! - Copyright (C) 2009 Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides packetizer state constants, startcode-delimited `BlockBytestream`
//! buffering, and the `Packetizer` helper state machine (`packetizer_Init`,
//! `packetizer_Clean`, `packetizer_Flush`, `packetizer_PacketizeBlock`,
//! `packetizer_Packetize`, and `packetizer_Header`).

use std::collections::VecDeque;

use crate::prelude::*;

/// Frame/block flag indicating stream discontinuity (`BLOCK_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
/// Frame/block flag indicating corrupted payload (`BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;
/// Frame/block flag indicating the end of an access unit (`BLOCK_FLAG_AU_END`).
pub const BLOCK_FLAG_AU_END: u32 = 0x0800;

/// Standard packetizer state machine states (`enum vlc_packetizer_state`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPacketizerState {
    #[default]
    StateNosync = 0,
    StateSync = 1,
    StateHeader = 2,
    StateNextSync = 3,
    StateGetData = 4,
    StateSendData = 5,
    StateCustomFirst = 6,
}

/// C-compatible alias for [`VlcPacketizerState`].
pub type vlc_packetizer_state = VlcPacketizerState;

pub const STATE_NOSYNC: VlcPacketizerState = VlcPacketizerState::StateNosync;
pub const STATE_SYNC: VlcPacketizerState = VlcPacketizerState::StateSync;
pub const STATE_HEADER: VlcPacketizerState = VlcPacketizerState::StateHeader;
pub const STATE_NEXT_SYNC: VlcPacketizerState = VlcPacketizerState::StateNextSync;
pub const STATE_GET_DATA: VlcPacketizerState = VlcPacketizerState::StateGetData;
pub const STATE_SEND_DATA: VlcPacketizerState = VlcPacketizerState::StateSendData;
pub const STATE_CUSTOM_FIRST: VlcPacketizerState = VlcPacketizerState::StateCustomFirst;

/// Fast startcode scanner callback (`block_startcode_helper_t`).
///
/// Given a contiguous slice `haystack`, returns the offset of the first
/// matching startcode inside `haystack`, or `None` if no full startcode exists.
pub type BlockStartcodeHelper = fn(haystack: &[u8]) -> Option<usize>;

/// Custom per-byte startcode matcher callback (`block_startcode_matcher_t`).
pub type BlockStartcodeMatcher = fn(byte: u8, match_index: usize, startcode: &[u8]) -> bool;

/// Packetizer callbacks matching `packetizer_reset_t`, `packetizer_parse_t`,
/// `packetizer_validate_t`, and `packetizer_drain_t`.
pub trait PacketizerCallbacks {
    /// Resets parser state (`pf_reset`). `flush` is `true` on explicit flush,
    /// `false` on discontinuity or corruption.
    fn reset(&mut self, flush: bool);

    /// Parses a startcode-delimited fragment (`pf_parse`).
    /// Sets `*ts_used = true` when the input block's timestamps were consumed.
    fn parse(&mut self, ts_used: &mut bool, block: VlcFrame) -> Option<VlcFrame>;

    /// Validates an output access unit before returning it (`pf_validate`).
    /// Returning `Err(_)` discards the block (equivalent to non-zero return in C).
    fn validate(&mut self, block: &VlcFrame) -> VlcResult<()>;

    /// Optional drain callback (`pf_drain`) invoked when draining with no more
    /// startcode-delimited fragments in the bytestream.
    fn drain(&mut self) -> Option<VlcFrame> {
        None
    }
}

/// Function pointer type for `packetizer_reset_t`.
pub type PacketizerResetFn<T> = fn(&mut T, bool);
/// Function pointer type for `packetizer_parse_t`.
pub type PacketizerParseFn<T> = fn(&mut T, &mut bool, VlcFrame) -> Option<VlcFrame>;
/// Function pointer type for `packetizer_validate_t`.
pub type PacketizerValidateFn<T> = fn(&mut T, &VlcFrame) -> VlcResult<()>;
/// Function pointer type for `packetizer_drain_t`.
pub type PacketizerDrainFn<T> = fn(&mut T) -> Option<VlcFrame>;

/// Adapter implementing [`PacketizerCallbacks`] from C-style function pointers
/// and private state `T`.
pub struct PacketizerFnAdapter<T> {
    pub private: T,
    pub reset_fn: PacketizerResetFn<T>,
    pub parse_fn: PacketizerParseFn<T>,
    pub validate_fn: PacketizerValidateFn<T>,
    pub drain_fn: Option<PacketizerDrainFn<T>>,
}

impl<T> PacketizerFnAdapter<T> {
    /// Creates a new function-pointer callback adapter.
    pub fn new(
        private: T,
        reset_fn: PacketizerResetFn<T>,
        parse_fn: PacketizerParseFn<T>,
        validate_fn: PacketizerValidateFn<T>,
        drain_fn: Option<PacketizerDrainFn<T>>,
    ) -> Self {
        Self {
            private,
            reset_fn,
            parse_fn,
            validate_fn,
            drain_fn,
        }
    }
}

impl<T> PacketizerCallbacks for PacketizerFnAdapter<T> {
    fn reset(&mut self, flush: bool) {
        (self.reset_fn)(&mut self.private, flush);
    }

    fn parse(&mut self, ts_used: &mut bool, block: VlcFrame) -> Option<VlcFrame> {
        (self.parse_fn)(&mut self.private, ts_used, block)
    }

    fn validate(&mut self, block: &VlcFrame) -> VlcResult<()> {
        (self.validate_fn)(&mut self.private, block)
    }

    fn drain(&mut self) -> Option<VlcFrame> {
        self.drain_fn.and_then(|f| f(&mut self.private))
    }
}

/// Safe pure-Rust equivalent of `block_bytestream_t` (`vlc_block_helper.h`).
#[derive(Debug, Clone, Default)]
pub struct BlockBytestream {
    chain: VecDeque<VlcFrame>,
    cur_idx: usize,
    block_offset: usize,
    base_offset: usize,
    total: usize,
}

impl BlockBytestream {
    /// Initializes an empty bytestream (`block_BytestreamInit`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Empties all read and unread blocks (`block_BytestreamEmpty`).
    pub fn empty(&mut self) {
        self.chain.clear();
        self.cur_idx = 0;
        self.block_offset = 0;
        self.base_offset = 0;
        self.total = 0;
    }

    /// Releases all already-read blocks (`block_BytestreamFlush`).
    pub fn flush(&mut self) {
        while self.cur_idx > 0 {
            if let Some(front) = self.chain.pop_front() {
                let len = front.data.len();
                self.total = self.total.saturating_sub(len);
                self.base_offset = self.base_offset.saturating_sub(len);
            }
            self.cur_idx -= 1;
        }

        while let Some(front) = self.chain.front() {
            if front.data.len() != self.block_offset {
                break;
            }
            let len = front.data.len();
            self.chain.pop_front();
            self.total = self.total.saturating_sub(len);
            self.block_offset = 0;
        }
    }

    /// Appends a block to the bytestream (`block_BytestreamPush`).
    pub fn push(&mut self, block: VlcFrame) {
        self.total += block.data.len();
        self.chain.push_back(block);
    }

    /// Returns whether the bytestream chain has no blocks at all.
    pub fn is_empty(&self) -> bool {
        self.chain.is_empty()
    }

    /// Returns the number of unread bytes remaining (`block_BytestreamRemaining`).
    pub fn remaining(&self) -> usize {
        self.total.saturating_sub(self.base_offset + self.block_offset)
    }

    /// Returns a reference to the current read block (`p_block`).
    pub fn current_block(&self) -> Option<&VlcFrame> {
        self.chain.get(self.cur_idx)
    }

    /// Returns the index of the current read block within the internal chain.
    fn cur_idx(&self) -> usize {
        self.cur_idx
    }

    /// Clears PTS and DTS on the block at `idx` (used after `pf_parse` consumes timestamps).
    fn invalidate_block_timestamps(&mut self, idx: usize) {
        if let Some(blk) = self.chain.get_mut(idx) {
            blk.dts = VLC_TICK_INVALID;
            blk.pts = VLC_TICK_INVALID;
        }
    }

    /// Flushes already-read data and pops the tail block (`block_BytestreamPop`).
    pub fn pop(&mut self) -> Option<VlcFrame> {
        self.flush();

        if self.chain.is_empty() {
            return None;
        }

        if self.chain.len() == 1 {
            let mut block = self.chain.pop_front()?;
            if self.block_offset > 0 {
                block.data.drain(..self.block_offset);
            }
            self.cur_idx = 0;
            self.block_offset = 0;
            self.base_offset = 0;
            self.total = 0;
            return Some(block);
        }

        let block = self.chain.pop_back()?;
        self.total = self.total.saturating_sub(block.data.len());
        Some(block)
    }

    /// Copies `dst.len()` bytes out of the bytestream and advances the read cursor
    /// (`block_GetBytes`).
    pub fn get_bytes(&mut self, dst: &mut [u8]) -> VlcResult<()> {
        let len = dst.len();
        self.consume_bytes(Some(dst), len)
    }

    /// Advances the read cursor by `count` bytes without copying (`block_SkipBytes`).
    pub fn skip_bytes(&mut self, count: usize) -> VlcResult<()> {
        self.consume_bytes(None, count)
    }

    fn consume_bytes(&mut self, mut dst: Option<&mut [u8]>, count: usize) -> VlcResult<()> {
        if self.remaining() < count {
            return Err(VlcError::Generic("insufficient bytes in bytestream".into()));
        }

        let mut offset = self.block_offset;
        let mut remaining = count;
        let mut dst_pos = 0usize;
        let mut last_copied = 0usize;
        let mut idx = self.cur_idx;

        while idx < self.chain.len() {
            let buf_len = self.chain[idx].data.len();
            let avail = buf_len.saturating_sub(offset);
            let copy_len = remaining.min(avail);
            remaining -= copy_len;

            if copy_len > 0 {
                if let Some(ref mut out) = dst {
                    out[dst_pos..dst_pos + copy_len]
                        .copy_from_slice(&self.chain[idx].data[offset..offset + copy_len]);
                    dst_pos += copy_len;
                }
            }

            if remaining == 0 {
                last_copied = copy_len;
                break;
            }

            self.base_offset += buf_len;
            offset = 0;
            idx += 1;
        }

        self.cur_idx = idx;
        self.block_offset = offset + last_copied;
        Ok(())
    }

    /// Searches for `startcode` starting at caller-relative offset `*offset`
    /// (`block_FindStartcodeFromOffset`).
    pub fn find_startcode_from_offset(
        &self,
        offset: &mut usize,
        startcode: &[u8],
        helper: Option<BlockStartcodeHelper>,
        matcher: Option<BlockStartcodeMatcher>,
    ) -> VlcResult<()> {
        if startcode.is_empty() {
            return if *offset <= self.remaining() {
                Ok(())
            } else {
                Err(VlcError::Generic("offset past end of bytestream".into()))
            };
        }

        if self.remaining() <= *offset {
            return Err(VlcError::Generic("not enough data for startcode search".into()));
        }

        let mut skip = *offset + self.block_offset;
        let mut blk_idx = self.cur_idx;
        let mut start_in_blk = 0usize;

        while blk_idx < self.chain.len() {
            let len = self.chain[blk_idx].data.len();
            if skip < len {
                start_in_blk = skip;
                break;
            }
            skip -= len;
            blk_idx += 1;
        }

        if blk_idx >= self.chain.len() {
            return Err(VlcError::Generic("not enough data for startcode search".into()));
        }

        let sc_len = startcode.len();
        let mut abs_pos = *offset;
        let mut match_len = 0usize;
        let mut backup_blk = 0usize;
        let mut backup_byte = 0usize;
        let mut backup_abs = 0usize;

        while blk_idx < self.chain.len() {
            let buf = &self.chain[blk_idx].data;
            let mut i = start_in_blk;

            while i < buf.len() {
                if let Some(helper_fn) = helper {
                    if match_len == 0 && (buf.len() - i) >= sc_len {
                        if let Some(rel) = helper_fn(&buf[i..]) {
                            *offset = abs_pos + rel;
                            return Ok(());
                        }
                        let next_i = buf.len() + 1 - sc_len;
                        if next_i > i {
                            abs_pos += next_i - i;
                            i = next_i;
                            if i >= buf.len() {
                                break;
                            }
                        }
                    }
                }

                let matched = match matcher {
                    Some(m) => m(buf[i], match_len, startcode),
                    None => buf[i] == startcode[match_len],
                };

                if matched {
                    if match_len == 0 {
                        backup_blk = blk_idx;
                        backup_byte = i;
                        backup_abs = abs_pos;
                    }

                    if match_len + 1 == sc_len {
                        *offset = abs_pos - match_len;
                        return Ok(());
                    }

                    match_len += 1;
                    i += 1;
                    abs_pos += 1;
                } else if match_len != 0 {
                    blk_idx = backup_blk;
                    i = backup_byte + 1;
                    abs_pos = backup_abs + 1;
                    match_len = 0;
                    if blk_idx < self.chain.len() && i >= self.chain[blk_idx].data.len() {
                        break;
                    }
                    // Continue in the restored block slice.
                    if blk_idx != backup_blk {
                        break;
                    }
                    // Rebind `buf` by restarting the inner loop when backtracking across blocks.
                    start_in_blk = i;
                    break;
                } else {
                    i += 1;
                    abs_pos += 1;
                }
            }

            if match_len == 0 && i < self.chain[blk_idx].data.len() && start_in_blk == i {
                // Backtracked within the same block; continue scanning that block.
                continue;
            }

            blk_idx += 1;
            start_in_blk = 0;
        }

        *offset = abs_pos.saturating_sub(match_len);
        Err(VlcError::Generic("startcode not found".into()))
    }
}

/// Startcode-driven elementary stream packetizer (`packetizer_t`).
pub struct Packetizer<C: PacketizerCallbacks> {
    pub bytestream: BlockBytestream,
    pub synched: bool,
    pub startcode: Vec<u8>,
    pub startcode_helper: Option<BlockStartcodeHelper>,
    pub au_prepend: Vec<u8>,
    pub au_min_size: usize,
    pub callbacks: C,
}

impl<C: PacketizerCallbacks> Packetizer<C> {
    /// Initializes a new [`Packetizer`] (`packetizer_Init`).
    pub fn init(
        startcode: &[u8],
        startcode_helper: Option<BlockStartcodeHelper>,
        au_prepend: &[u8],
        au_min_size: usize,
        callbacks: C,
    ) -> Self {
        Self {
            bytestream: BlockBytestream::new(),
            synched: false,
            startcode: startcode.to_vec(),
            startcode_helper,
            au_prepend: au_prepend.to_vec(),
            au_min_size,
            callbacks,
        }
    }

    /// Releases buffered bytestream data (`packetizer_Clean`).
    pub fn clean(&mut self) {
        self.bytestream.empty();
    }

    /// Flushes buffered data and resets callback state (`packetizer_Flush`).
    pub fn flush(&mut self) {
        self.synched = false;
        self.bytestream.empty();
        self.callbacks.reset(true);
    }

    /// Extracts and parses the next fragment between two startcodes (`packetizer_PacketizeBlock`).
    pub fn packetize_block(
        &mut self,
        mut pp_block: Option<&mut Option<VlcFrame>>,
    ) -> Option<VlcFrame> {
        let has_input = pp_block
            .as_ref()
            .and_then(|opt| opt.as_ref())
            .is_some();

        if !has_input && self.bytestream.current_block().is_none() {
            return None;
        }

        let is_discont_or_corrupt = pp_block
            .as_ref()
            .and_then(|opt| opt.as_ref())
            .is_some_and(|b| (b.flags & (BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED)) != 0);

        if is_discont_or_corrupt {
            if let Some(drained) = self.packetize_block(None) {
                return Some(drained);
            }

            self.synched = false;
            self.bytestream.empty();
            self.callbacks.reset(false);
        }

        let is_draining = pp_block.is_none();

        if let Some(slot) = pp_block.as_deref_mut() {
            if let Some(block) = slot.take() {
                self.bytestream.push(block);
            }
        }

        loop {
            if !self.synched {
                let mut block_startcode_offset = 0usize;
                if self
                    .bytestream
                    .find_startcode_from_offset(
                        &mut block_startcode_offset,
                        &self.startcode,
                        self.startcode_helper,
                        None,
                    )
                    .is_err()
                {
                    return None;
                }

                self.synched = true;

                if block_startcode_offset > 0 {
                    let _ = self.bytestream.skip_bytes(block_startcode_offset);
                    self.bytestream.flush();
                }
            }

            let mut block_size = self.startcode.len();
            if self
                .bytestream
                .find_startcode_from_offset(
                    &mut block_size,
                    &self.startcode,
                    self.startcode_helper,
                    None,
                )
                .is_err()
            {
                if !is_draining || self.bytestream.is_empty() {
                    return None;
                }

                block_size = self.bytestream.remaining();
                if block_size == 0 {
                    return None;
                }

                let cur_au_end = self
                    .bytestream
                    .current_block()
                    .is_some_and(|b| (b.flags & BLOCK_FLAG_AU_END) != 0);
                if block_size <= self.startcode.len() && !cur_au_end {
                    let _ = self.bytestream.skip_bytes(block_size);
                    return None;
                }
            }

            self.bytestream.flush();
            self.synched = false;

            if block_size + self.au_prepend.len() < self.au_min_size {
                let _ = self.bytestream.skip_bytes(block_size);
                return None;
            }

            let head_idx = self.bytestream.cur_idx();
            let (head_pts, head_dts, head_au_end) = {
                let head = self.bytestream.current_block()?;
                (
                    head.pts,
                    head.dts,
                    (head.flags & BLOCK_FLAG_AU_END) != 0 && head.data.len() == block_size,
                )
            };

            let prepend_len = self.au_prepend.len();
            let mut data = vec![0u8; prepend_len + block_size];
            if prepend_len > 0 {
                data[..prepend_len].copy_from_slice(&self.au_prepend);
            }

            if self.bytestream.get_bytes(&mut data[prepend_len..]).is_err() {
                return None;
            }

            let mut pic = VlcFrame::new(data);
            pic.pts = head_pts;
            pic.dts = head_dts;
            if head_au_end {
                pic.flags |= BLOCK_FLAG_AU_END;
            }

            let mut used_ts = false;
            let parsed = self.callbacks.parse(&mut used_ts, pic);
            if used_ts {
                self.bytestream.invalidate_block_timestamps(head_idx);
            }

            let Some(pic) = parsed else {
                continue;
            };

            if self.callbacks.validate(&pic).is_err() {
                continue;
            }

            if let Some(slot) = pp_block {
                *slot = self.bytestream.pop();
            }

            return Some(pic);
        }
    }

    /// Packetizes input or drains remaining buffered units (`packetizer_Packetize`).
    pub fn packetize(
        &mut self,
        mut pp_block: Option<&mut Option<VlcFrame>>,
    ) -> Option<VlcFrame> {
        let is_draining = pp_block.is_none();
        if let Some(out) = self.packetize_block(pp_block.as_deref_mut()) {
            return Some(out);
        }

        if is_draining {
            if let Some(out) = self.callbacks.drain() {
                if self.callbacks.validate(&out).is_ok() {
                    return Some(out);
                }
            }
        }
        None
    }

    /// Feeds codec extra/header bytes through the packetizer (`packetizer_Header`).
    pub fn header(&mut self, header: &[u8]) {
        let mut init = Some(VlcFrame::new(header.to_vec()));
        while self.packetize(Some(&mut init)).is_some() {}
        while self.packetize(None).is_some() {}
        self.synched = false;
        self.bytestream.empty();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestCallbacks {
        resets: Vec<bool>,
        parsed: Vec<Vec<u8>>,
        drain_payload: Option<Vec<u8>>,
        reject_byte: Option<u8>,
        consume_ts: bool,
    }

    impl TestCallbacks {
        fn new() -> Self {
            Self {
                resets: Vec::new(),
                parsed: Vec::new(),
                drain_payload: None,
                reject_byte: None,
                consume_ts: true,
            }
        }
    }

    impl PacketizerCallbacks for TestCallbacks {
        fn reset(&mut self, flush: bool) {
            self.resets.push(flush);
        }

        fn parse(&mut self, ts_used: &mut bool, block: VlcFrame) -> Option<VlcFrame> {
            *ts_used = self.consume_ts;
            self.parsed.push(block.data.clone());
            Some(block)
        }

        fn validate(&mut self, block: &VlcFrame) -> VlcResult<()> {
            if let Some(bad) = self.reject_byte {
                if block.data.last().copied() == Some(bad) {
                    return Err(VlcError::Generic("rejected by test".into()));
                }
            }
            Ok(())
        }

        fn drain(&mut self) -> Option<VlcFrame> {
            self.drain_payload.take().map(VlcFrame::new)
        }
    }

    fn annexb_helper(haystack: &[u8]) -> Option<usize> {
        haystack
            .windows(3)
            .position(|w| w == [0x00, 0x00, 0x01])
    }

    #[test]
    fn state_enum_and_flags_match_upstream() {
        assert_eq!(STATE_NOSYNC as u32, 0);
        assert_eq!(STATE_SYNC as u32, 1);
        assert_eq!(STATE_HEADER as u32, 2);
        assert_eq!(STATE_NEXT_SYNC as u32, 3);
        assert_eq!(STATE_GET_DATA as u32, 4);
        assert_eq!(STATE_SEND_DATA as u32, 5);
        assert_eq!(STATE_CUSTOM_FIRST as u32, 6);

        assert_eq!(BLOCK_FLAG_DISCONTINUITY, 0x0001);
        assert_eq!(BLOCK_FLAG_CORRUPTED, 0x0400);
        assert_eq!(BLOCK_FLAG_AU_END, 0x0800);
    }

    #[test]
    fn packetize_splits_startcodes_prepends_au_and_drains() {
        let mut pack = Packetizer::init(
            &[0x00, 0x00, 0x01],
            Some(annexb_helper),
            &[0x00],
            4,
            TestCallbacks::new(),
        );

        // Leading junk + first NAL + start of split second startcode.
        let mut f1 = VlcFrame::new(vec![0xFF, 0xFE, 0x00, 0x00, 0x01, 0x65, 0x11, 0x00]);
        f1.pts = 1000;
        f1.dts = 900;
        let mut slot1 = Some(f1);
        assert!(pack.packetize(Some(&mut slot1)).is_none());
        assert!(slot1.is_none());

        // Remainder of split second startcode + payload.
        let mut f2 = VlcFrame::new(vec![0x00, 0x01, 0x41, 0x22, 0x33]);
        f2.pts = 2000;
        f2.dts = 1900;
        let mut slot2 = Some(f2);
        let out1 = pack.packetize(Some(&mut slot2)).expect("first AU should emit");
        assert_eq!(out1.data, vec![0x00, 0x00, 0x00, 0x01, 0x65, 0x11]);
        assert_eq!(out1.pts, 1000);
        assert_eq!(out1.dts, 900);

        // Remainder returned in slot2 can be fed again, then drained.
        while let Some(extra) = pack.packetize(Some(&mut slot2)) {
            let _ = extra;
        }
        let out2 = pack.packetize(None).expect("second AU should drain");
        assert_eq!(out2.data, vec![0x00, 0x00, 0x00, 0x01, 0x41, 0x22, 0x33]);
        assert!(pack.packetize(None).is_none());
    }

    #[test]
    fn packetize_discards_short_au_and_rejected_validation() {
        let mut cb = TestCallbacks::new();
        cb.reject_byte = Some(0xEE);
        let mut pack = Packetizer::init(&[0x00, 0x00, 0x01], None, &[], 5, cb);

        // First fragment has len 4 (< min_size 5) -> discarded.
        // Second fragment ends with 0xEE -> rejected by validate().
        // Third fragment is valid.
        let mut slot = Some(VlcFrame::new(vec![
            0x00, 0x00, 0x01, 0x01, // len 4 (< 5)
            0x00, 0x00, 0x01, 0x02, 0xEE, // rejected
            0x00, 0x00, 0x01, 0x03, 0xAA, // valid
        ]));

        // First call skips the too-short fragment and returns None.
        assert!(pack.packetize(Some(&mut slot)).is_none());
        // Drain skips rejected fragment (0xEE) and emits valid one (0xAA).
        let out = pack.packetize(None).expect("valid trailing AU should emit");
        assert_eq!(out.data, vec![0x00, 0x00, 0x01, 0x03, 0xAA]);
    }

    #[test]
    fn discontinuity_drains_buffered_data_before_reset_and_flush_clears() {
        let mut pack = Packetizer::init(
            &[0x00, 0x00, 0x01],
            None,
            &[],
            4,
            TestCallbacks::new(),
        );

        let mut f1 = Some(VlcFrame::new(vec![0x00, 0x00, 0x01, 0x10, 0x11]));
        assert!(pack.packetize(Some(&mut f1)).is_none());

        let mut discont = VlcFrame::new(vec![0x00, 0x00, 0x01, 0x20, 0x21]);
        discont.flags = BLOCK_FLAG_DISCONTINUITY;
        let mut slot = Some(discont);

        // First call drains buffered f1 without consuming `discont`.
        let drained = pack.packetize(Some(&mut slot)).expect("must drain prior AU");
        assert_eq!(drained.data, vec![0x00, 0x00, 0x01, 0x10, 0x11]);
        assert!(slot.is_some());

        // Second call drains empty -> resets(false) -> pushes `discont`.
        assert!(pack.packetize(Some(&mut slot)).is_none());
        assert_eq!(pack.callbacks.resets, vec![false]);

        pack.flush();
        assert_eq!(pack.callbacks.resets, vec![false, true]);
        assert!(pack.bytestream.is_empty());
        assert!(!pack.synched);
    }

    #[test]
    fn header_feeds_sequence_headers_and_clears_bytestream() {
        let mut pack = Packetizer::init(
            &[0x00, 0x00, 0x01],
            None,
            &[],
            4,
            TestCallbacks::new(),
        );

        pack.header(&[0x00, 0x00, 0x01, 0x67, 0x42, 0x00, 0x00, 0x01, 0x68, 0xCE]);
        assert_eq!(
            pack.callbacks.parsed,
            vec![
                vec![0x00, 0x00, 0x01, 0x67, 0x42],
                vec![0x00, 0x00, 0x01, 0x68, 0xCE],
            ]
        );
        assert!(!pack.synched);
        assert!(pack.bytestream.is_empty());
    }
}
