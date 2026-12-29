//! Pure-Rust port of `videolan/vlc` `include/vlc_block.h` (Data blocks management).
//!
//! Upstream source: `include/vlc_block.h` (and `vlc_frame.h` / `src/misc/frame.c`
//! definitions aliased by `vlc_block.h`).
//! Copyright (C) 2003 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later), or GPL-2.0-or-later where applicable in downstream builds.
//!
//! `block_t` (`Block`) represents a binary payload blob with optional headroom
//! and tailroom to allow zero-copy prepending/trimming as packets move through
//! access, stream, demux, packetizer, and decoder stages.

use std::collections::VecDeque;
use std::fmt;
use std::fs::{File, OpenOptions};
use std::io::Read;
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex};

use crate::prelude::*;

// ============================================================================
// Block Flags (`BLOCK_FLAG_*` -> `VLC_FRAME_FLAG_*`)
// ============================================================================

/// The content doesn't follow the last block; some blocks in between may have been lost.
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
/// Intra frame.
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;
/// Inter frame with backward reference only.
pub const BLOCK_FLAG_TYPE_P: u32 = 0x0004;
/// Inter frame with backward and forward reference.
pub const BLOCK_FLAG_TYPE_B: u32 = 0x0008;
/// Inter frame when the exact type (P vs B) is unknown.
pub const BLOCK_FLAG_TYPE_PB: u32 = 0x0010;
/// Warn that this block is a header block.
pub const BLOCK_FLAG_HEADER: u32 = 0x0020;
/// This block contains the last part of a sequence.
pub const BLOCK_FLAG_END_OF_SEQUENCE: u32 = 0x0040;
/// This block is scrambled.
pub const BLOCK_FLAG_SCRAMBLED: u32 = 0x0100;
/// This block has to be decoded but must not be displayed.
pub const BLOCK_FLAG_PREROLL: u32 = 0x0200;
/// This block is corrupted and/or there is data loss.
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;
/// This block is the last of its access unit.
pub const BLOCK_FLAG_AU_END: u32 = 0x0800;
/// This block contains an interlaced picture with top field stored first.
pub const BLOCK_FLAG_TOP_FIELD_FIRST: u32 = 0x1000;
/// This block contains an interlaced picture with bottom field stored first.
pub const BLOCK_FLAG_BOTTOM_FIELD_FIRST: u32 = 0x2000;
/// This block contains a single field from an interlaced picture.
pub const BLOCK_FLAG_SINGLE_FIELD: u32 = 0x4000;

/// Mask matching any interlaced field flag.
pub const BLOCK_FLAG_INTERLACED_MASK: u32 =
    BLOCK_FLAG_TOP_FIELD_FIRST | BLOCK_FLAG_BOTTOM_FIELD_FIRST | BLOCK_FLAG_SINGLE_FIELD;

/// Mask matching any frame picture type flag.
pub const BLOCK_FLAG_TYPE_MASK: u32 =
    BLOCK_FLAG_TYPE_I | BLOCK_FLAG_TYPE_P | BLOCK_FLAG_TYPE_B | BLOCK_FLAG_TYPE_PB;

/// Mask reserved for input core private usage.
pub const BLOCK_FLAG_CORE_PRIVATE_MASK: u32 = 0x00ff_0000;
/// Bit shift for input core private flags.
pub const BLOCK_FLAG_CORE_PRIVATE_SHIFT: u32 = 16;

/// Mask reserved for module private usage.
pub const BLOCK_FLAG_PRIVATE_MASK: u32 = 0xff00_0000;
/// Bit shift for module private flags.
pub const BLOCK_FLAG_PRIVATE_SHIFT: u32 = 24;

/// Default alignment requirement mirrored from `VLC_FRAME_ALIGN`.
pub const BLOCK_ALIGN: usize = 32;

/// Default pre-header and post-trailer padding mirrored from `VLC_FRAME_PADDING`.
pub const BLOCK_PADDING: usize = 32;

/// Maximum single block allocation size (`< 256 MiB`, matching `size >> 28` check).
pub const BLOCK_MAX_ALLOC_SIZE: usize = (1usize << 28) - 1;

// ============================================================================
// Callbacks & Block Type (`vlc_block_callbacks`, `block_t`)
// ============================================================================

/// Callback invoked when a custom-allocated [`Block`] is released.
pub type BlockFreeCallback = Arc<dyn Fn(&Block) + Send + Sync>;

/// Custom release callbacks (`struct vlc_block_callbacks`).
#[derive(Clone, Default)]
pub struct BlockCallbacks {
    pub free: Option<BlockFreeCallback>,
}

impl BlockCallbacks {
    /// Creates callbacks with a custom release handler.
    pub fn new<F>(free: F) -> Self
    where
        F: Fn(&Block) + Send + Sync + 'static,
    {
        Self {
            free: Some(Arc::new(free)),
        }
    }
}

impl fmt::Debug for BlockCallbacks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BlockCallbacks")
            .field("has_free", &self.free.is_some())
            .finish()
    }
}

/// Generic binary data block (`block_t` / `vlc_frame_t`).
#[derive(Clone)]
pub struct Block {
    /// Backing storage buffer (`p_start .. p_start + i_size`).
    storage: Vec<u8>,
    /// Start offset of active payload (`p_buffer - p_start`).
    offset: usize,
    /// Active payload length in bytes (`i_buffer`).
    len: usize,
    /// Next block in an intrusive linked chain (`p_next`).
    pub next: Option<Box<Block>>,
    /// Block flags (`i_flags`, bitmask of `BLOCK_FLAG_*`).
    pub flags: u32,
    /// Number of audio samples (`i_nb_samples`).
    pub nb_samples: u32,
    /// Presentation timestamp (`i_pts`).
    pub pts: VlcTick,
    /// Decoding timestamp (`i_dts`).
    pub dts: VlcTick,
    /// Duration of this block (`i_length`).
    pub length: VlcTick,
    /// Optional custom release callbacks (`cbs`).
    pub callbacks: Option<BlockCallbacks>,
}

/// Type alias matching C `block_t`.
pub type BlockT = Block;

impl fmt::Debug for Block {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Block")
            .field("len", &self.len)
            .field("capacity", &self.storage.len())
            .field("offset", &self.offset)
            .field("flags", &format_args!("0x{:08x}", self.flags))
            .field("nb_samples", &self.nb_samples)
            .field("pts", &self.pts)
            .field("dts", &self.dts)
            .field("length", &self.length)
            .field("has_next", &self.next.is_some())
            .finish()
    }
}

impl Default for Block {
    fn default() -> Self {
        Self {
            storage: Vec::new(),
            offset: 0,
            len: 0,
            next: None,
            flags: 0,
            nb_samples: 0,
            pts: VLC_TICK_INVALID,
            dts: VLC_TICK_INVALID,
            length: 0,
            callbacks: None,
        }
    }
}

impl Drop for Block {
    fn drop(&mut self) {
        if let Some(cbs) = self.callbacks.take()
            && let Some(free_fn) = cbs.free
        {
            free_fn(self);
        }
        // Iteratively drop chained tail nodes so long chains cannot overflow the stack.
        let mut next = self.next.take();
        while let Some(mut node) = next {
            next = node.next.take();
        }
    }
}

impl Block {
    /// Returns an immutable slice over the active payload (`p_buffer[..i_buffer]`).
    #[inline]
    pub fn data(&self) -> &[u8] {
        &self.storage[self.offset..self.offset + self.len]
    }

    /// Returns a mutable slice over the active payload (`p_buffer[..i_buffer]`).
    #[inline]
    pub fn data_mut(&mut self) -> &mut [u8] {
        &mut self.storage[self.offset..self.offset + self.len]
    }

    /// Returns the active payload byte length (`i_buffer`).
    #[inline]
    pub fn len(&self) -> usize {
        self.len
    }

    /// Returns `true` if the active payload is empty (`i_buffer == 0`).
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Returns total backing buffer capacity (`i_size`).
    #[inline]
    pub fn capacity(&self) -> usize {
        self.storage.len()
    }

    /// Returns available spare bytes before the active payload (`p_buffer - p_start`).
    #[inline]
    pub fn headroom(&self) -> usize {
        self.offset
    }

    /// Returns available spare bytes after the active payload.
    #[inline]
    pub fn tailroom(&self) -> usize {
        self.storage.len().saturating_sub(self.offset + self.len)
    }

    /// Discards `count` leading bytes from the payload without reallocating.
    pub fn skip(&mut self, count: usize) -> VlcResult<()> {
        if count > self.len {
            return Err(VlcError::InvalidArg(format!(
                "cannot skip {count} bytes from block of length {}",
                self.len
            )));
        }
        self.offset += count;
        self.len -= count;
        Ok(())
    }

    /// Shrinks the active payload to `new_len` bytes without reallocating.
    pub fn truncate(&mut self, new_len: usize) -> VlcResult<()> {
        if new_len > self.len {
            return Err(VlcError::InvalidArg(format!(
                "cannot truncate block of length {} to {new_len}",
                self.len
            )));
        }
        self.len = new_len;
        Ok(())
    }

    /// Converts this block's active payload and properties into a [`VlcFrame`].
    pub fn to_vlc_frame(&self) -> VlcFrame {
        let mut frame = VlcFrame::new(self.data().to_vec());
        frame.pts = self.pts;
        frame.dts = self.dts;
        frame.length = self.length;
        frame.flags = self.flags;
        frame.nb_samples = self.nb_samples;
        frame
    }

    /// Wraps a [`VlcFrame`] into a [`Block`].
    pub fn from_vlc_frame(frame: VlcFrame) -> Self {
        let len = frame.data.len();
        Self {
            storage: frame.data,
            offset: 0,
            len,
            next: None,
            flags: frame.flags,
            nb_samples: frame.nb_samples,
            pts: frame.pts,
            dts: frame.dts,
            length: frame.length,
            callbacks: None,
        }
    }
}

impl From<VlcFrame> for Block {
    fn from(frame: VlcFrame) -> Self {
        Self::from_vlc_frame(frame)
    }
}

impl From<Block> for VlcFrame {
    fn from(block: Block) -> Self {
        block.to_vlc_frame()
    }
}

// ============================================================================
// Block Lifecycle Functions (`block_Init` .. `block_FilePath`, `block_Cleanup`)
// ============================================================================

/// Initializes a custom block in place (`block_Init` -> `vlc_frame_Init`).
pub fn block_init<'a>(
    block: &'a mut Block,
    cbs: Option<BlockCallbacks>,
    buf: Vec<u8>,
) -> &'a mut Block {
    let len = buf.len();
    block.storage = buf;
    block.offset = 0;
    block.len = len;
    block.next = None;
    block.flags = 0;
    block.nb_samples = 0;
    block.pts = VLC_TICK_INVALID;
    block.dts = VLC_TICK_INVALID;
    block.length = 0;
    block.callbacks = cbs;
    block
}

/// Creates a custom block wrapping an existing buffer and callbacks (`block_New`).
pub fn block_new(cbs: Option<BlockCallbacks>, buf: Vec<u8>) -> Block {
    let mut block = Block::default();
    block_init(&mut block, cbs, buf);
    block
}

/// Allocates a new block with `size` payload bytes and pre/post padding (`block_Alloc`).
pub fn block_alloc(size: usize) -> VlcResult<Block> {
    if size > BLOCK_MAX_ALLOC_SIZE {
        return Err(VlcError::InvalidArg(format!(
            "block allocation size {size} exceeds max {}",
            BLOCK_MAX_ALLOC_SIZE
        )));
    }
    let total = (2 * BLOCK_PADDING)
        .checked_add(size)
        .ok_or(VlcError::NoMem)?;
    Ok(Block {
        storage: vec![0u8; total],
        offset: BLOCK_PADDING,
        len: size,
        next: None,
        flags: 0,
        nb_samples: 0,
        pts: VLC_TICK_INVALID,
        dts: VLC_TICK_INVALID,
        length: 0,
        callbacks: None,
    })
}

/// Reallocates, prepends, or trims a block in place when spare capacity permits
/// (`block_TryRealloc` -> `vlc_frame_TryRealloc`).
///
/// - `pre > 0`: prepends `pre` zeroed bytes before the current payload.
/// - `pre < 0`: discards `-pre` leading bytes from the current payload.
/// - `body`: desired size of the remaining body (after applying `pre` if negative).
///
/// On failure, `block` remains unmodified.
pub fn block_try_realloc(block: &mut Block, mut pre: isize, mut body: usize) -> VlcResult<()> {
    // Corner case: empty block requested.
    if pre <= 0 && body <= pre.unsigned_abs() {
        pre = 0;
        body = 0;
    }

    let mut new_offset = block.offset;
    let mut new_len = block.len;

    // First, shrink payload: pull start forward if pre < 0.
    if pre < 0 {
        let discard = pre.unsigned_abs();
        if new_len >= discard {
            new_offset += discard;
            new_len -= discard;
        } else {
            new_len = 0;
        }
        body -= discard;
        pre = 0;
    }

    // Trim payload end.
    if new_len > body {
        new_len = body;
    }

    let pre_usize = usize::try_from(pre).map_err(|_| VlcError::NoMem)?;
    let requested = pre_usize.checked_add(body).ok_or(VlcError::NoMem)?;
    if requested > BLOCK_MAX_ALLOC_SIZE {
        return Err(VlcError::InvalidArg(format!(
            "block reallocation size {requested} exceeds max {}",
            BLOCK_MAX_ALLOC_SIZE
        )));
    }

    // Corner case: nothing to preserve.
    if new_len == 0 {
        if requested <= block.storage.len() {
            let extra = block.storage.len() - requested;
            block.offset = extra / 2;
            block.len = requested;
            block.storage[block.offset..block.offset + block.len].fill(0);
            return Ok(());
        }

        let mut rea = block_alloc(requested)?;
        block_copy_properties(&mut rea, block);
        rea.next = block.next.take();
        *block = rea;
        return Ok(());
    }

    // Second, allocate a fresh buffer if headroom or tailroom is insufficient.
    if new_offset < pre_usize || (block.storage.len() - new_offset) < body {
        let mut rea = block_alloc(requested)?;
        let copy_len = new_len;
        if copy_len > 0 {
            let dst_start = rea.offset + pre_usize;
            rea.storage[dst_start..dst_start + copy_len]
                .copy_from_slice(&block.storage[new_offset..new_offset + copy_len]);
        }
        block_copy_properties(&mut rea, block);
        rea.next = block.next.take();
        *block = rea;
        return Ok(());
    }

    // Third, expand payload in place using existing headroom/tailroom.
    block.offset = new_offset;
    block.len = new_len;
    if pre_usize > 0 {
        block.offset -= pre_usize;
        block.storage[block.offset..block.offset + pre_usize].fill(0);
        block.len += pre_usize;
        body += pre_usize;
    }

    if body > block.len {
        block.storage[block.offset + block.len..block.offset + body].fill(0);
    }
    block.len = body;
    Ok(())
}

/// Reallocates a block by value, releasing it if reallocation fails (`block_Realloc`).
pub fn block_realloc(mut block: Block, pre: isize, body: usize) -> VlcResult<Block> {
    block_try_realloc(&mut block, pre, body)?;
    Ok(block)
}

/// Releases a single block (`block_Release`).
pub fn block_release(block: Block) {
    drop(block);
}

/// Copies timing, flag, and sample-count metadata from `src` to `dst` (`block_CopyProperties`).
pub fn block_copy_properties(dst: &mut Block, src: &Block) {
    dst.flags = src.flags;
    dst.nb_samples = src.nb_samples;
    dst.dts = src.dts;
    dst.pts = src.pts;
    dst.length = src.length;
}

/// Creates a writable duplicate of `src` (`block_Duplicate`).
pub fn block_duplicate(src: &Block) -> VlcResult<Block> {
    let mut dup = block_alloc(src.len())?;
    dup.data_mut().copy_from_slice(src.data());
    block_copy_properties(&mut dup, src);
    Ok(dup)
}

/// Wraps an existing heap buffer in a [`Block`] (`block_heap_Alloc`).
pub fn block_heap_alloc(buf: Vec<u8>) -> Block {
    block_new(None, buf)
}

/// Wraps a memory-mapped buffer representation in a [`Block`] (`block_mmap_Alloc`).
pub fn block_mmap_alloc(buf: Vec<u8>) -> Block {
    block_new(None, buf)
}

/// Wraps a shared-memory buffer representation in a [`Block`] (`block_shm_Alloc`).
pub fn block_shm_alloc(buf: Vec<u8>) -> Block {
    block_new(None, buf)
}

/// Loads the contents of an open [`File`] into a [`Block`] (`block_File`).
pub fn block_file(file: &mut File, _write: bool) -> VlcResult<Block> {
    let mut buf = Vec::new();
    file.read_to_end(&mut buf)
        .map_err(|e| VlcError::Io(e.to_string()))?;
    if buf.len() > BLOCK_MAX_ALLOC_SIZE {
        return Err(VlcError::InvalidArg(format!(
            "file size {} exceeds max block size {}",
            buf.len(),
            BLOCK_MAX_ALLOC_SIZE
        )));
    }
    Ok(block_heap_alloc(buf))
}

/// Loads a file from `path` into a [`Block`] (`block_FilePath`).
pub fn block_file_path(path: impl AsRef<Path>, write: bool) -> VlcResult<Block> {
    let mut file = OpenOptions::new()
        .read(true)
        .open(path.as_ref())
        .map_err(|e| VlcError::Io(e.to_string()))?;
    block_file(&mut file, write)
}

/// Cleanup helper releasing an optional block (`block_Cleanup`).
pub fn block_cleanup(block: Option<Block>) {
    drop(block);
}

/// RAII cleanup guard mirroring `block_cleanup_push`.
#[derive(Debug, Default)]
pub struct BlockCleanupGuard {
    block: Option<Block>,
}

impl BlockCleanupGuard {
    /// Pushes a block onto the cleanup guard.
    pub fn new(block: Block) -> Self {
        Self { block: Some(block) }
    }

    /// Disarms the guard and returns the wrapped block.
    pub fn take(&mut self) -> Option<Block> {
        self.block.take()
    }
}

impl Drop for BlockCleanupGuard {
    fn drop(&mut self) {
        block_cleanup(self.block.take());
    }
}

/// Creates a [`BlockCleanupGuard`] (`block_cleanup_push`).
pub fn block_cleanup_push(block: Block) -> BlockCleanupGuard {
    BlockCleanupGuard::new(block)
}

// ============================================================================
// Block Chain Functions (`block_Chain*`)
// ============================================================================

/// Summary properties of a block chain (`block_ChainProperties`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct BlockChainProperties {
    pub count: usize,
    pub size: usize,
    pub length: VlcTick,
}

/// Appends `block` (which may itself be a chain) to the tail of `list`
/// (`block_ChainAppend`).
pub fn block_chain_append(list: &mut Option<Box<Block>>, block: Option<Box<Block>>) {
    if block.is_none() {
        return;
    }
    let mut cur = list;
    while cur.is_some() {
        cur = &mut cur.as_mut().unwrap().next;
    }
    *cur = block;
}

/// Appends `block` to the chain tail pointer and returns the updated tail slot
/// (`block_ChainLastAppend`).
pub fn block_chain_last_append<'a>(
    last: &'a mut Option<Box<Block>>,
    block: Option<Box<Block>>,
) -> &'a mut Option<Box<Block>> {
    *last = block;
    let mut cur = last;
    while cur.is_some() {
        cur = &mut cur.as_mut().unwrap().next;
    }
    cur
}

/// Releases an entire block chain (`block_ChainRelease`).
pub fn block_chain_release(mut list: Option<Box<Block>>) {
    while let Some(mut node) = list {
        list = node.next.take();
        drop(node);
    }
}

/// Extracts up to `dst.len()` bytes from a chain into `dst`, returning the
/// number of bytes actually copied (`block_ChainExtract`).
pub fn block_chain_extract(mut list: Option<&Block>, dst: &mut [u8]) -> usize {
    let mut total = 0usize;
    let mut remaining = dst.len();
    while let Some(node) = list {
        if remaining == 0 {
            break;
        }
        let copy_len = remaining.min(node.len());
        dst[total..total + copy_len].copy_from_slice(&node.data()[..copy_len]);
        total += copy_len;
        remaining -= copy_len;
        list = node.next.as_deref();
    }
    total
}

/// Computes block count, total byte size, and cumulative duration of a chain
/// (`block_ChainProperties`).
pub fn block_chain_properties(mut list: Option<&Block>) -> BlockChainProperties {
    let mut props = BlockChainProperties::default();
    while let Some(node) = list {
        props.size = props.size.saturating_add(node.len());
        props.length = props.length.saturating_add(node.length);
        props.count += 1;
        list = node.next.as_deref();
    }
    props
}

/// Gathers a chain into a single contiguous [`Block`], releasing the original
/// chain on success (`block_ChainGather`).
///
/// If the chain already has a single block (`list.next.is_none()`), returns it
/// directly without allocating.
pub fn block_chain_gather(list: Box<Block>) -> VlcResult<Box<Block>> {
    if list.next.is_none() {
        return Ok(list);
    }

    let props = block_chain_properties(Some(&list));
    let mut gathered = block_alloc(props.size)?;
    let _copied = block_chain_extract(Some(&list), gathered.data_mut());
    gathered.flags = list.flags;
    gathered.pts = list.pts;
    gathered.dts = list.dts;
    gathered.length = props.length;

    block_chain_release(Some(list));
    Ok(Box::new(gathered))
}

// ============================================================================
// Thread-Safe Block FIFO (`block_Fifo*` -> `vlc_fifo_*`)
// ============================================================================

#[derive(Debug, Default)]
struct FifoState {
    queue: VecDeque<Block>,
    total_bytes: usize,
    closed: bool,
}

/// Thread-safe FIFO queue of [`Block`] items (`block_Fifo*` / `vlc_fifo_t`).
#[derive(Debug, Default)]
pub struct BlockFifo {
    state: Mutex<FifoState>,
    not_empty: Condvar,
}

impl BlockFifo {
    /// Creates an empty [`BlockFifo`] (`block_FifoNew`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Queues a single block or linked chain of blocks at the back of the FIFO
    /// (`block_FifoPut`).
    pub fn put(&self, mut chain: Option<Box<Block>>) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let mut added = false;
        while let Some(mut node) = chain {
            chain = node.next.take();
            guard.total_bytes = guard.total_bytes.saturating_add(node.len());
            guard.queue.push_back(*node);
            added = true;
        }
        if added {
            self.not_empty.notify_one();
        }
    }

    /// Queues a single block directly onto the FIFO.
    pub fn push(&self, mut block: Block) {
        let tail = block.next.take();
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.total_bytes = guard.total_bytes.saturating_add(block.len());
        guard.queue.push_back(block);
        let mut cur = tail;
        while let Some(mut node) = cur {
            cur = node.next.take();
            guard.total_bytes = guard.total_bytes.saturating_add(node.len());
            guard.queue.push_back(*node);
        }
        self.not_empty.notify_one();
    }

    /// Dequeues the first block, blocking until one is available or the FIFO is
    /// closed (`block_FifoGet`).
    pub fn get(&self) -> VlcResult<Block> {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        while guard.queue.is_empty() {
            if guard.closed {
                return Err(VlcError::Eof);
            }
            guard = self
                .not_empty
                .wait(guard)
                .unwrap_or_else(|e| e.into_inner());
        }
        let block = guard.queue.pop_front().ok_or(VlcError::Eof)?;
        guard.total_bytes = guard.total_bytes.saturating_sub(block.len());
        Ok(block)
    }

    /// Attempts to dequeue the first block without blocking.
    pub fn try_get(&self) -> Option<Block> {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let block = guard.queue.pop_front()?;
        guard.total_bytes = guard.total_bytes.saturating_sub(block.len());
        Some(block)
    }

    /// Peeks a clone of the first queued block without removing it (`block_FifoShow`).
    pub fn show(&self) -> Option<Block> {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.queue.front().cloned()
    }

    /// Returns the total byte count of all queued blocks (`block_FifoSize`).
    pub fn size(&self) -> usize {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.total_bytes
    }

    /// Returns the number of blocks currently queued (`block_FifoCount`).
    pub fn count(&self) -> usize {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.queue.len()
    }

    /// Clears and releases all queued blocks (`block_FifoEmpty`).
    pub fn empty(&self) {
        let drained: VecDeque<Block> = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.total_bytes = 0;
            std::mem::take(&mut guard.queue)
        };
        drop(drained);
    }

    /// Returns `true` if no blocks are queued.
    pub fn is_empty(&self) -> bool {
        self.count() == 0
    }

    /// Marks the FIFO closed and wakes any threads waiting in [`BlockFifo::get`].
    pub fn close(&self) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.closed = true;
        self.not_empty.notify_all();
    }
}

/// Creates a new thread-safe [`BlockFifo`] (`block_FifoNew`).
pub fn block_fifo_new() -> BlockFifo {
    BlockFifo::new()
}

/// Releases a [`BlockFifo`] and any queued blocks (`block_FifoRelease`).
pub fn block_fifo_release(fifo: BlockFifo) {
    fifo.empty();
    drop(fifo);
}

/// Queues a block or chain onto `fifo` (`block_FifoPut`).
pub fn block_fifo_put(fifo: &BlockFifo, block: Option<Box<Block>>) {
    fifo.put(block);
}

/// Dequeues the next block from `fifo`, waiting if empty (`block_FifoGet`).
pub fn block_fifo_get(fifo: &BlockFifo) -> VlcResult<Block> {
    fifo.get()
}

/// Peeks the first block in `fifo` without dequeuing (`block_FifoShow`).
pub fn block_fifo_show(fifo: &BlockFifo) -> Option<Block> {
    fifo.show()
}

/// Returns total queued bytes in `fifo` (`block_FifoSize`).
pub fn block_fifo_size(fifo: &BlockFifo) -> usize {
    fifo.size()
}

/// Returns total queued block count in `fifo` (`block_FifoCount`).
pub fn block_fifo_count(fifo: &BlockFifo) -> usize {
    fifo.count()
}

/// Empties all blocks from `fifo` (`block_FifoEmpty`).
pub fn block_fifo_empty(fifo: &BlockFifo) {
    fifo.empty();
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn block_flag_constants_and_masks() {
        assert_eq!(BLOCK_FLAG_DISCONTINUITY, 0x0001);
        assert_eq!(
            BLOCK_FLAG_TYPE_MASK,
            BLOCK_FLAG_TYPE_I | BLOCK_FLAG_TYPE_P | BLOCK_FLAG_TYPE_B | BLOCK_FLAG_TYPE_PB
        );
        assert_eq!(
            BLOCK_FLAG_INTERLACED_MASK,
            BLOCK_FLAG_TOP_FIELD_FIRST | BLOCK_FLAG_BOTTOM_FIELD_FIRST | BLOCK_FLAG_SINGLE_FIELD
        );
        assert_eq!(BLOCK_FLAG_CORE_PRIVATE_MASK >> BLOCK_FLAG_CORE_PRIVATE_SHIFT, 0xff);
        assert_eq!(BLOCK_FLAG_PRIVATE_MASK >> BLOCK_FLAG_PRIVATE_SHIFT, 0xff);
    }

    #[test]
    fn alloc_realloc_and_duplicate() {
        let mut blk = block_alloc(8).unwrap();
        assert_eq!(blk.len(), 8);
        assert!(blk.headroom() >= BLOCK_PADDING);
        assert!(blk.tailroom() >= BLOCK_PADDING);
        blk.data_mut().copy_from_slice(b"12345678");
        blk.flags = BLOCK_FLAG_TYPE_I | BLOCK_FLAG_HEADER;
        blk.pts = vlc_tick_from_ms(120);
        blk.dts = vlc_tick_from_ms(100);
        blk.length = vlc_tick_from_ms(40);
        blk.nb_samples = 1024;

        // Prepend 4 bytes using spare headroom (no new allocation needed).
        let cap_before = blk.capacity();
        block_try_realloc(&mut blk, 4, 8).unwrap();
        assert_eq!(blk.capacity(), cap_before);
        assert_eq!(blk.data(), b"\0\0\0\012345678");

        // Discard 6 leading bytes and shrink body to 8.
        block_try_realloc(&mut blk, -6, 8).unwrap();
        assert_eq!(blk.data(), b"34");

        // Duplicate preserves payload and metadata.
        let dup = block_duplicate(&blk).unwrap();
        assert_eq!(dup.data(), b"34");
        assert_eq!(dup.flags, blk.flags);
        assert_eq!(dup.pts, blk.pts);
        assert_eq!(dup.dts, blk.dts);
        assert_eq!(dup.length, blk.length);
        assert_eq!(dup.nb_samples, blk.nb_samples);

        // Exceeding 256 MiB limit must fail cleanly.
        assert!(block_alloc(BLOCK_MAX_ALLOC_SIZE + 1).is_err());
    }

    #[test]
    fn block_chain_operations_and_gather() {
        let mut b1 = block_heap_alloc(b"Hello, ".to_vec());
        b1.flags = BLOCK_FLAG_TYPE_I;
        b1.pts = VLC_TICK_0 + 100;
        b1.dts = VLC_TICK_0 + 50;
        b1.length = 10;

        let mut b2 = block_heap_alloc(b"VLC ".to_vec());
        b2.length = 20;

        let mut b3 = block_heap_alloc(b"Rust!".to_vec());
        b3.length = 30;

        let mut chain: Option<Box<Block>> = None;
        let tail = block_chain_last_append(&mut chain, Some(Box::new(b1)));
        let tail = block_chain_last_append(tail, Some(Box::new(b2)));
        let _ = block_chain_last_append(tail, Some(Box::new(b3)));

        let props = block_chain_properties(chain.as_deref());
        assert_eq!(props.count, 3);
        assert_eq!(props.size, 16);
        assert_eq!(props.length, 60);

        let mut out = [0u8; 10];
        let copied = block_chain_extract(chain.as_deref(), &mut out);
        assert_eq!(copied, 10);
        assert_eq!(&out, b"Hello, VLC");

        let gathered = block_chain_gather(chain.unwrap()).unwrap();
        assert_eq!(gathered.data(), b"Hello, VLC Rust!");
        assert_eq!(gathered.flags, BLOCK_FLAG_TYPE_I);
        assert_eq!(gathered.pts, VLC_TICK_0 + 100);
        assert_eq!(gathered.length, 60);
        assert!(gathered.next.is_none());
    }

    #[test]
    fn block_fifo_put_show_get_and_empty() {
        let fifo = block_fifo_new();
        assert_eq!(block_fifo_count(&fifo), 0);
        assert_eq!(block_fifo_size(&fifo), 0);
        assert!(block_fifo_show(&fifo).is_none());

        let mut chain: Option<Box<Block>> = None;
        block_chain_append(&mut chain, Some(Box::new(block_heap_alloc(b"abc".to_vec()))));
        block_chain_append(&mut chain, Some(Box::new(block_heap_alloc(b"defgh".to_vec()))));
        block_fifo_put(&fifo, chain);

        assert_eq!(block_fifo_count(&fifo), 2);
        assert_eq!(block_fifo_size(&fifo), 8);
        assert_eq!(block_fifo_show(&fifo).unwrap().data(), b"abc");

        let first = block_fifo_get(&fifo).unwrap();
        assert_eq!(first.data(), b"abc");
        assert_eq!(block_fifo_count(&fifo), 1);
        assert_eq!(block_fifo_size(&fifo), 5);

        block_fifo_empty(&fifo);
        assert!(fifo.is_empty());
        assert_eq!(block_fifo_size(&fifo), 0);

        fifo.close();
        assert_eq!(block_fifo_get(&fifo).unwrap_err(), VlcError::Eof);
        block_fifo_release(fifo);
    }

    #[test]
    fn custom_callbacks_and_frame_conversion() {
        let released = Arc::new(AtomicUsize::new(0));
        let released_clone = Arc::clone(&released);
        let cbs = BlockCallbacks::new(move |blk| {
            released_clone.fetch_add(blk.len(), Ordering::SeqCst);
        });

        let mut blk = block_new(Some(cbs), vec![1, 2, 3, 4]);
        blk.pts = VLC_TICK_0 + 500;
        let frame: VlcFrame = blk.to_vlc_frame();
        assert_eq!(frame.data, vec![1, 2, 3, 4]);
        assert_eq!(frame.pts, VLC_TICK_0 + 500);

        {
            let _guard = block_cleanup_push(blk);
            assert_eq!(released.load(Ordering::SeqCst), 0);
        }
        assert_eq!(released.load(Ordering::SeqCst), 4);
    }
}
