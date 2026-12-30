//! Pure-Rust port of `videolan/vlc` `modules/stream_out/sdi/SDIStream.hpp`.
//!
//! Copyright © 2018 VideoLabs, VideoLAN and VideoLAN Authors
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.
//!
//! Also distributable under the terms of the GNU General Public License
//! version 2.0 or later when combined with GPL-licensed components.

use std::collections::VecDeque;
use std::fmt;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::prelude::*;

/// FourCC for AC-3 / A/52 compressed audio (`VLC_CODEC_A52`).
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
/// FourCC for CEA-608 closed captions (`VLC_CODEC_CEA608`).
pub const VLC_CODEC_CEA608: VlcFourcc = VlcFourcc::from_bytes(*b"c608");

/// Default pool capacity for [`PictureStreamOutputBuffer`] (`vlc_sem_init(&pool_semaphore, 16)`).
pub const PICTURE_POOL_CAPACITY: usize = 16;

/// Maximum automatic reorder depth in [`AbstractReorderedStream`].
pub const MAX_REORDER_DEPTH: usize = 16;

/// AES3 / SMPTE S337M Annex B burst header size in bytes for [`AudioCompressedStream`].
pub const AES3_HEADER_SIZE: usize = 12;

/// SMPTE S337M preamble Pa (`0xF872`).
pub const S337M_PREAMBLE_PA: u16 = 0xF872;
/// SMPTE S337M preamble Pb (`0x4E1F`).
pub const S337M_PREAMBLE_PB: u16 = 0x4E1F;
/// SMPTE S337M A52 burst data type code (`0x0001`).
pub const S337M_BURST_A52: u16 = 0x0001;

/// Global sequence generator backing `StreamID::i_next_sequence_id`.
static NEXT_SEQUENCE_ID: AtomicU32 = AtomicU32::new(0);

/// Decoded video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub date: VlcTick,
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub planes: Vec<Vec<u8>>,
    pub progressive: bool,
    pub top_field_first: bool,
    pub nb_fields: u32,
    pub context: Option<VideoContext>,
}

impl Default for Picture {
    fn default() -> Self {
        Self {
            date: VLC_TICK_INVALID,
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            planes: Vec::new(),
            progressive: true,
            top_field_first: true,
            nb_fields: 2,
            context: None,
        }
    }
}

impl Picture {
    /// Creates a new [`Picture`] with the given presentation timestamp and format dimensions.
    pub fn new(date: VlcTick, chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            date,
            chroma,
            width,
            height,
            ..Self::default()
        }
    }

    /// Creates a [`Picture`] matching a [`VideoFormat`].
    pub fn from_format(fmt: &VideoFormat, date: VlcTick) -> Self {
        Self::new(date, fmt.chroma, fmt.width, fmt.height)
    }
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: VlcRational,
    pub sar: VlcRational,
}

impl VideoFormat {
    /// Mirrors `video_format_IsSameChroma`.
    pub fn is_same_chroma(&self, other: &Self) -> bool {
        self.chroma == other.chroma
    }

    /// Mirrors similarity check for video dimensions and chroma.
    pub fn is_similar(&self, other: &Self) -> bool {
        self.chroma == other.chroma
            && self.width == other.width
            && self.height == other.height
            && self.visible_width == other.visible_width
            && self.visible_height == other.visible_height
    }
}

/// Audio format description (`audio_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub channels: u8,
    pub physical_channels: u16,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
}

impl AudioFormat {
    /// Returns true if the audio format represents a linear PCM sample layout (`AOUT_FMT_LINEAR`).
    pub fn is_linear(&self) -> bool {
        matches!(
            &self.format.to_bytes(),
            b"s16l" | b"s16b" | b"s24l" | b"s24b" | b"s32l" | b"s32b" | b"fl32" | b"fl64" | b"u8  "
        )
    }

    /// Mirrors `aout_FormatPrepare` by computing `bytes_per_frame` for linear formats when unset.
    pub fn prepare(&mut self) {
        if self.bytes_per_frame == 0 && self.channels > 0 {
            let sample_bytes: u32 = match &self.format.to_bytes() {
                b"u8  " => 1,
                b"s16l" | b"s16b" => 2,
                b"s24l" | b"s24b" => 3,
                b"s32l" | b"s32b" | b"fl32" => 4,
                b"fl64" => 8,
                _ => 0,
            };
            self.bytes_per_frame = sample_bytes.saturating_mul(u32::from(self.channels));
        }
    }

    /// Checks audio format compatibility.
    pub fn is_similar(&self, other: &Self) -> bool {
        self.format == other.format
            && self.rate == other.rate
            && self.channels == other.channels
            && self.physical_channels == other.physical_channels
    }
}

/// Closed-captions descriptor inside `subs_format_t` (`subs.cc`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SubsCcFormat {
    pub reorder_depth: i32,
}

impl Default for SubsCcFormat {
    fn default() -> Self {
        Self { reorder_depth: -1 }
    }
}

/// Subtitle/caption format description (`subs_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SubsFormat {
    pub cc: SubsCcFormat,
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
    pub bitrate: u32,
    pub video: VideoFormat,
    pub audio: AudioFormat,
    pub subs: SubsFormat,
}

impl EsFormat {
    /// Mirrors `es_format_Init`.
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        let mut fmt = Self {
            cat,
            codec,
            id: -1,
            bitrate: 0,
            video: VideoFormat::default(),
            audio: AudioFormat::default(),
            subs: SubsFormat::default(),
        };
        if cat == EsCategory::Video {
            fmt.video.chroma = codec;
        } else if cat == EsCategory::Audio {
            fmt.audio.format = codec;
        }
        fmt
    }

    /// Mirrors `es_format_IsSimilar`.
    pub fn is_similar(&self, other: &Self) -> bool {
        if self.cat != other.cat || self.codec != other.codec {
            return false;
        }
        match self.cat {
            EsCategory::Video => self.video.is_similar(&other.video),
            EsCategory::Audio => self.audio.is_similar(&other.audio),
            _ => true,
        }
    }
}

/// Closed-caption metadata passed to `VideoDecCallback_queue_cc` (`decoder_cc_desc_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DecoderCcDesc {
    pub channel_bitmap: u32,
    pub reorder_depth: i32,
}

/// Hardware/accelerated video context handle (`vlc_video_context`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoContext {
    pub device_name: String,
}

/// Decoder hardware acceleration device handle (`vlc_decoder_device`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DecoderDevice {
    pub name: String,
}

/// Safe counting semaphore mirroring `vlc_sem_t`.
#[derive(Debug)]
pub struct CountingSemaphore {
    permits: Mutex<usize>,
    cvar: Condvar,
}

impl CountingSemaphore {
    /// Initializes the semaphore with `initial` permits.
    pub fn new(initial: usize) -> Self {
        Self {
            permits: Mutex::new(initial),
            cvar: Condvar::new(),
        }
    }

    /// Blocks until a permit is available, then consumes one (`vlc_sem_wait`).
    pub fn wait(&self) {
        let mut guard = self.permits.lock().expect("semaphore mutex poisoned");
        while *guard == 0 {
            guard = self.cvar.wait(guard).expect("semaphore condvar wait poisoned");
        }
        *guard -= 1;
    }

    /// Attempts to consume a permit without blocking.
    pub fn try_wait(&self) -> bool {
        let mut guard = self.permits.lock().expect("semaphore mutex poisoned");
        if *guard > 0 {
            *guard -= 1;
            true
        } else {
            false
        }
    }

    /// Waits up to `timeout` for a permit, returning `true` if acquired.
    pub fn wait_timeout(&self, timeout: Duration) -> bool {
        let mut guard = self.permits.lock().expect("semaphore mutex poisoned");
        if *guard > 0 {
            *guard -= 1;
            return true;
        }
        let (next, _) = self
            .cvar
            .wait_timeout_while(guard, timeout, |c| *c == 0)
            .expect("semaphore condvar wait_timeout poisoned");
        guard = next;
        if *guard > 0 {
            *guard -= 1;
            true
        } else {
            false
        }
    }

    /// Releases one permit and wakes a waiting thread (`vlc_sem_post`).
    pub fn post(&self) {
        let mut guard = self.permits.lock().expect("semaphore mutex poisoned");
        *guard = guard.saturating_add(1);
        self.cvar.notify_one();
    }

    /// Returns the current number of available permits.
    pub fn available(&self) -> usize {
        *self.permits.lock().expect("semaphore mutex poisoned")
    }
}

/// Abstract stream output buffer trait (`sdi_sout::AbstractStreamOutputBuffer`).
pub trait AbstractStreamOutputBuffer<T>: Send + Sync {
    fn flush_queued(&self);
    fn enqueue(&self, item: T);
    fn dequeue(&self) -> Option<T>;
    fn drain(&self);
    fn is_eos(&self) -> bool;
}

#[derive(Debug)]
struct QueueBufferState<T> {
    draining: bool,
    queued: VecDeque<T>,
}

/// Mutex-protected FIFO output buffer (`sdi_sout::AbstractQueueStreamOutputBuffer`).
#[derive(Debug)]
pub struct AbstractQueueStreamOutputBuffer<T> {
    state: Mutex<QueueBufferState<T>>,
}

impl<T> Default for AbstractQueueStreamOutputBuffer<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> AbstractQueueStreamOutputBuffer<T> {
    /// Creates an empty queue output buffer with `b_draining = false`.
    pub fn new() -> Self {
        Self {
            state: Mutex::new(QueueBufferState {
                draining: false,
                queued: VecDeque::new(),
            }),
        }
    }

    /// Enqueues an item at the back of the queue.
    pub fn enqueue(&self, item: T) {
        let mut state = self.state.lock().expect("queue buffer mutex poisoned");
        state.queued.push_back(item);
    }

    /// Dequeues the front item if present.
    pub fn dequeue(&self) -> Option<T> {
        let mut state = self.state.lock().expect("queue buffer mutex poisoned");
        state.queued.pop_front()
    }

    /// Marks the buffer as draining (`b_draining = true`).
    pub fn drain(&self) {
        let mut state = self.state.lock().expect("queue buffer mutex poisoned");
        state.draining = true;
    }

    /// Returns `true` when draining and the queue is empty (`b_draining && queued.empty()`).
    pub fn is_eos(&self) -> bool {
        let state = self.state.lock().expect("queue buffer mutex poisoned");
        state.draining && state.queued.is_empty()
    }

    /// Returns the number of queued items.
    pub fn len(&self) -> usize {
        self.state.lock().expect("queue buffer mutex poisoned").queued.len()
    }

    /// Returns `true` when no items are queued.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Peeks at the front item under the queue lock.
    pub fn with_front<R>(&self, f: impl FnOnce(Option<&T>) -> R) -> R {
        let state = self.state.lock().expect("queue buffer mutex poisoned");
        f(state.queued.front())
    }
}

/// Output buffer for `block_t` / [`VlcFrame`] items (`sdi_sout::BlockStreamOutputBuffer`).
#[derive(Debug, Default)]
pub struct BlockStreamOutputBuffer {
    inner: AbstractQueueStreamOutputBuffer<VlcFrame>,
}

impl BlockStreamOutputBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.inner.len()
    }

    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }
}

impl AbstractStreamOutputBuffer<VlcFrame> for BlockStreamOutputBuffer {
    fn flush_queued(&self) {
        while self.dequeue().is_some() {}
    }

    fn enqueue(&self, item: VlcFrame) {
        self.inner.enqueue(item);
    }

    fn dequeue(&self) -> Option<VlcFrame> {
        self.inner.dequeue()
    }

    fn drain(&self) {
        self.inner.drain();
    }

    fn is_eos(&self) -> bool {
        self.inner.is_eos()
    }
}

/// Output buffer for decoded [`Picture`] frames (`sdi_sout::PictureStreamOutputBuffer`).
///
/// Enforces a bounded pool of [`PICTURE_POOL_CAPACITY`] (16) frames via `pool_semaphore`.
#[derive(Debug)]
pub struct PictureStreamOutputBuffer {
    inner: AbstractQueueStreamOutputBuffer<Picture>,
    pool_semaphore: CountingSemaphore,
}

impl Default for PictureStreamOutputBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl PictureStreamOutputBuffer {
    /// Creates a [`PictureStreamOutputBuffer`] with a 16-slot semaphore.
    pub fn new() -> Self {
        Self {
            inner: AbstractQueueStreamOutputBuffer::new(),
            pool_semaphore: CountingSemaphore::new(PICTURE_POOL_CAPACITY),
        }
    }

    /// Returns the timestamp (`date`) of the next queued picture, or `VLC_TICK_INVALID`.
    pub fn next_picture_time(&self) -> VlcTick {
        self.inner
            .with_front(|front| front.map_or(VLC_TICK_INVALID, |pic| pic.date))
    }

    /// Non-blocking enqueue that returns `false` if all 16 pool slots are currently occupied.
    pub fn try_enqueue(&self, pic: Picture) -> bool {
        if self.pool_semaphore.try_wait() {
            self.inner.enqueue(pic);
            true
        } else {
            false
        }
    }

    /// Returns the remaining available slots in `pool_semaphore`.
    pub fn available_pool_slots(&self) -> usize {
        self.pool_semaphore.available()
    }

    /// Returns the number of queued pictures.
    pub fn len(&self) -> usize {
        self.inner.len()
    }

    /// Returns `true` when no pictures are queued.
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }
}

impl AbstractStreamOutputBuffer<Picture> for PictureStreamOutputBuffer {
    fn flush_queued(&self) {
        while self.dequeue().is_some() {}
    }

    fn enqueue(&self, item: Picture) {
        self.pool_semaphore.wait();
        self.inner.enqueue(item);
    }

    fn dequeue(&self) -> Option<Picture> {
        let pic = self.inner.dequeue();
        if pic.is_some() {
            self.pool_semaphore.post();
        }
        pic
    }

    fn drain(&self) {
        self.inner.drain();
    }

    fn is_eos(&self) -> bool {
        self.inner.is_eos()
    }
}

/// Unique elementary stream identifier (`sdi_sout::StreamID`).
#[derive(Debug, Clone, Copy, Eq)]
pub struct StreamID {
    stream_id: i32,
    sequence_id: u32,
}

impl StreamID {
    /// Creates a [`StreamID`] with `stream_id` and an auto-incremented `sequence_id`.
    pub fn new(stream_id: i32) -> Self {
        Self {
            stream_id,
            sequence_id: NEXT_SEQUENCE_ID.fetch_add(1, Ordering::Relaxed),
        }
    }

    /// Creates a [`StreamID`] with explicit `stream_id` and `sequence_id`.
    pub fn with_sequence(stream_id: i32, sequence_id: u32) -> Self {
        Self {
            stream_id,
            sequence_id,
        }
    }

    /// Returns the elementary stream id (`-1` when unassigned).
    pub fn stream_id(&self) -> i32 {
        self.stream_id
    }

    /// Returns the sequence id.
    pub fn sequence_id(&self) -> u32 {
        self.sequence_id
    }
}

impl PartialEq for StreamID {
    fn eq(&self, other: &Self) -> bool {
        if self.stream_id == -1 || other.stream_id == -1 {
            self.sequence_id == other.sequence_id
        } else {
            self.stream_id == other.stream_id
        }
    }
}

impl fmt::Display for StreamID {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Stream(")?;
        if self.stream_id > -1 {
            write!(f, "id #{}, ", self.stream_id)?;
        }
        write!(f, "seq {})", self.sequence_id)
    }
}

/// Computes the monotonic block timestamp matching VLC's `std::min(dts, pts)` fallback logic.
fn block_timestamp(block: &VlcFrame) -> VlcTick {
    let mut t = block.dts.min(block.pts);
    if t == VLC_TICK_INVALID {
        t = block.dts.max(block.pts);
    }
    t
}

/// Base interface for SDI elementary streams (`sdi_sout::AbstractStream`).
pub trait AbstractStream {
    fn init(&mut self, fmt: &EsFormat) -> bool;
    fn send(&mut self, block: VlcFrame) -> VlcResult<()>;
    fn drain(&mut self);
    fn flush(&mut self);
    fn reached_playback_time(&self, t: VlcTick) -> bool;
    fn is_eos(&self) -> bool;
    fn get_id(&self) -> &StreamID;
}

/// Decoder lifecycle status inside [`AbstractDecodedStream`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DecodedStreamStatus {
    Decoding,
    Draining,
    Drained,
    Failed,
}

/// Decoder callback return codes matching `VLCDEC_*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DecoderResult {
    Success,
    CriticalError,
    Reload,
}

/// Decode step output produced by a pluggable decoder kernel.
#[derive(Debug, Clone)]
pub enum DecodedOutput {
    Video {
        picture: Picture,
        updated_format: Option<EsFormat>,
        cc_blocks: Vec<VlcFrame>,
    },
    Audio {
        block: VlcFrame,
        updated_format: Option<EsFormat>,
    },
}

/// Pluggable decoder kernel used by [`AbstractDecodedStream`] worker threads.
pub trait StreamDecoderKernel: Send + Sync {
    fn decode(&mut self, input_fmt: &EsFormat, block: Option<&VlcFrame>) -> (DecoderResult, Vec<DecodedOutput>);
}

#[derive(Debug)]
struct DecodedSharedState {
    input_queue: VecDeque<Option<VlcFrame>>,
    thread_end: bool,
    status: DecodedStreamStatus,
    pcr: VlcTick,
    error: bool,
}

impl DecodedSharedState {
    fn new() -> Self {
        Self {
            input_queue: VecDeque::new(),
            thread_end: false,
            status: DecodedStreamStatus::Decoding,
            pcr: VLC_TICK_INVALID,
            error: false,
        }
    }
}

/// Video filter chain state (`filter_chain_t`) used by [`VideoDecodedStream`].
#[derive(Debug, Clone)]
pub struct VideoFilterChain {
    pub src_fmt: EsFormat,
    pub dst_fmt: EsFormat,
    pub video_context: Option<VideoContext>,
    pub converter_appended: bool,
}

impl VideoFilterChain {
    /// Mirrors `VideoDecodedStream::VideoFilterCreate`.
    pub fn create(
        src_fmt: &EsFormat,
        requested_output: &EsFormat,
        video_context: Option<VideoContext>,
    ) -> VlcResult<Self> {
        let needs_converter = !src_fmt.video.is_same_chroma(&requested_output.video);
        if needs_converter
            && (requested_output.video.chroma == VlcFourcc::default()
                || src_fmt.video.width == 0
                || src_fmt.video.height == 0)
        {
            return Err(VlcError::Unsupported(
                "cannot append video converter for invalid format".to_owned(),
            ));
        }

        let mut dst_fmt = requested_output.clone();
        if !needs_converter && dst_fmt.video.chroma == VlcFourcc::default() {
            dst_fmt = src_fmt.clone();
        }

        Ok(Self {
            src_fmt: src_fmt.clone(),
            dst_fmt,
            video_context,
            converter_appended: needs_converter,
        })
    }

    /// Mirrors `filter_chain_VideoFilter`.
    pub fn filter(&self, mut pic: Picture) -> Option<Picture> {
        if self.converter_appended {
            pic.chroma = self.dst_fmt.video.chroma;
            if self.dst_fmt.video.width > 0 {
                pic.width = self.dst_fmt.video.width;
            }
            if self.dst_fmt.video.height > 0 {
                pic.height = self.dst_fmt.video.height;
            }
        }
        Some(pic)
    }
}

/// Audio filter chain state (`aout_filters_t`) used by [`AudioDecodedStream`].
#[derive(Debug, Clone)]
pub struct AudioFilterChain {
    pub src_fmt: AudioFormat,
    pub dst_fmt: AudioFormat,
}

impl AudioFilterChain {
    /// Mirrors `AudioDecodedStream::AudioFiltersCreate`.
    pub fn create(src_fmt: &AudioFormat, requested_output: &AudioFormat) -> VlcResult<Self> {
        if !src_fmt.is_linear() {
            return Err(VlcError::Unsupported("source audio format is not linear".to_owned()));
        }
        Ok(Self {
            src_fmt: src_fmt.clone(),
            dst_fmt: requested_output.clone(),
        })
    }

    /// Mirrors `aout_FiltersPlay` at playback rate `1.0`.
    pub fn play(&self, block: VlcFrame, _rate: f32) -> Option<VlcFrame> {
        Some(block)
    }
}

#[derive(Debug, Clone, Default)]
struct DecoderOwnerState {
    fmt_in: EsFormat,
    last_fmt_update: EsFormat,
    decoder_out: EsFormat,
    dec_dev: Option<DecoderDevice>,
}

/// Base class for asynchronously decoded streams (`sdi_sout::AbstractDecodedStream`).
pub struct AbstractDecodedStream<B: AbstractStreamOutputBuffer<O> + 'static, O: Send + 'static> {
    id: StreamID,
    output_buffer: Arc<B>,
    requested_output: EsFormat,
    shared: Arc<(Mutex<DecodedSharedState>, Condvar)>,
    thread: Option<JoinHandle<()>>,
    initialized: bool,
    _marker: std::marker::PhantomData<O>,
}

impl<B, O> AbstractDecodedStream<B, O>
where
    B: AbstractStreamOutputBuffer<O> + 'static,
    O: Send + 'static,
{
    pub fn new(id: StreamID, output_buffer: Arc<B>) -> Self {
        Self {
            id,
            output_buffer,
            requested_output: EsFormat::default(),
            shared: Arc::new((Mutex::new(DecodedSharedState::new()), Condvar::new())),
            thread: None,
            initialized: false,
            _marker: std::marker::PhantomData,
        }
    }

    /// Sets the target output format (`setOutputFormat`).
    pub fn set_output_format(&mut self, fmt: &EsFormat) {
        self.requested_output = fmt.clone();
    }

    /// Returns a reference to the requested output format.
    pub fn requested_output(&self) -> &EsFormat {
        &self.requested_output
    }

    /// Returns a reference to the stream output buffer.
    pub fn output_buffer(&self) -> &Arc<B> {
        &self.output_buffer
    }

    /// Returns the stream ID.
    pub fn get_id(&self) -> &StreamID {
        &self.id
    }

    /// Returns the current decoder status.
    pub fn status(&self) -> DecodedStreamStatus {
        self.shared.0.lock().expect("decoded state mutex poisoned").status
    }

    /// Returns the latest observed PCR.
    pub fn pcr(&self) -> VlcTick {
        self.shared.0.lock().expect("decoded state mutex poisoned").pcr
    }

    /// Starts the background decoder thread with the supplied dispatch closure.
    fn start_with_handler<F>(&mut self, fmt: &EsFormat, mut handler: F) -> bool
    where
        F: FnMut(Option<VlcFrame>, &EsFormat) -> DecoderResult + Send + 'static,
    {
        if fmt.cat != EsCategory::Video && fmt.cat != EsCategory::Audio {
            return false;
        }
        self.deinit();

        {
            let mut state = self.shared.0.lock().expect("decoded state mutex poisoned");
            state.input_queue.clear();
            state.thread_end = false;
            state.status = DecodedStreamStatus::Decoding;
            state.pcr = VLC_TICK_INVALID;
            state.error = false;
        }

        let shared = Arc::clone(&self.shared);
        let output_buffer = Arc::clone(&self.output_buffer);
        let fmt_in = fmt.clone();

        let join = thread::Builder::new()
            .name("vlc-SDI".to_owned())
            .spawn(move || {
                let (lock, cvar) = &*shared;
                let mut guard = lock.lock().expect("decoded state mutex poisoned");
                loop {
                    while guard.input_queue.is_empty() && !guard.thread_end {
                        guard = cvar.wait(guard).expect("decoded condvar wait poisoned");
                    }
                    if guard.thread_end {
                        break;
                    }

                    let block = guard.input_queue.pop_front().flatten();
                    let is_drain_call = guard.status == DecodedStreamStatus::Draining && block.is_none();
                    let has_error = guard.error;
                    drop(guard);

                    let mut new_error = has_error;
                    if !has_error {
                        match handler(block, &fmt_in) {
                            DecoderResult::Success => {}
                            DecoderResult::CriticalError | DecoderResult::Reload => {
                                new_error = true;
                            }
                        }
                    }

                    guard = lock.lock().expect("decoded state mutex poisoned");
                    if new_error {
                        guard.error = true;
                        guard.status = DecodedStreamStatus::Failed;
                        output_buffer.drain();
                    } else if is_drain_call {
                        guard.status = DecodedStreamStatus::Drained;
                        output_buffer.drain();
                    }
                }
            });

        match join {
            Ok(handle) => {
                self.thread = Some(handle);
                self.initialized = true;
                true
            }
            Err(_) => {
                self.initialized = false;
                false
            }
        }
    }

    /// Stops and joins the background decoder thread (`deinit`).
    pub fn deinit(&mut self) {
        if self.initialized || self.thread.is_some() {
            self.flush();
            {
                let (lock, cvar) = &*self.shared;
                let mut state = lock.lock().expect("decoded state mutex poisoned");
                state.thread_end = true;
                cvar.notify_all();
            }
            if let Some(handle) = self.thread.take() {
                let _ = handle.join();
            }
            self.initialized = false;
        }
    }

    /// Enqueues a frame (or `None` sentinel for drain) onto `inputQueue`.
    pub fn send_option(&mut self, block: Option<VlcFrame>) -> VlcResult<()> {
        if !self.initialized {
            return Err(VlcError::Generic("decoder stream not initialized".to_owned()));
        }
        let (lock, cvar) = &*self.shared;
        let mut state = lock.lock().expect("decoded state mutex poisoned");
        if let Some(ref blk) = block {
            let t = block_timestamp(blk);
            state.pcr = state.pcr.max(t);
        }
        state.input_queue.push_back(block);
        cvar.notify_one();
        Ok(())
    }

    /// Clears queued input blocks (`Flush`).
    pub fn flush(&mut self) {
        let (lock, _) = &*self.shared;
        let mut state = lock.lock().expect("decoded state mutex poisoned");
        state.input_queue.clear();
    }

    /// Signals end-of-stream draining (`Drain`).
    pub fn drain(&mut self) {
        {
            let (lock, _) = &*self.shared;
            let mut state = lock.lock().expect("decoded state mutex poisoned");
            if state.status != DecodedStreamStatus::Failed && state.status != DecodedStreamStatus::Drained {
                state.status = DecodedStreamStatus::Draining;
            }
        }
        let _ = self.send_option(None);
    }

    /// Returns `true` when `t < pcr` (with valid `pcr`) or when drained/failed.
    pub fn reached_playback_time(&self, t: VlcTick) -> bool {
        let state = self.shared.0.lock().expect("decoded state mutex poisoned");
        let reached = (state.pcr != VLC_TICK_INVALID) && t < state.pcr;
        reached
            || state.status == DecodedStreamStatus::Drained
            || state.status == DecodedStreamStatus::Failed
    }

    /// Returns `true` when the decoder has reached `Drained` or `Failed`.
    pub fn is_eos(&self) -> bool {
        let state = self.shared.0.lock().expect("decoded state mutex poisoned");
        matches!(
            state.status,
            DecodedStreamStatus::Failed | DecodedStreamStatus::Drained
        )
    }
}

impl<B, O> Drop for AbstractDecodedStream<B, O>
where
    B: AbstractStreamOutputBuffer<O> + 'static,
    O: Send + 'static,
{
    fn drop(&mut self) {
        self.deinit();
    }
}

/// Decoded video elementary stream (`sdi_sout::VideoDecodedStream`).
pub struct VideoDecodedStream {
    base: AbstractDecodedStream<PictureStreamOutputBuffer, Picture>,
    captions_output_buffer: Option<Arc<dyn AbstractStreamOutputBuffer<VlcFrame>>>,
    owner: Arc<Mutex<VideoOwnerRuntime>>,
    kernel: Option<Box<dyn StreamDecoderKernel>>,
    hw_dec_enabled: bool,
}

#[derive(Debug)]
struct VideoOwnerRuntime {
    owner: DecoderOwnerState,
    filters_chain: Option<VideoFilterChain>,
    requested_output: EsFormat,
    hw_dec_enabled: bool,
}

impl VideoDecodedStream {
    pub fn new(id: StreamID, output_buffer: Arc<PictureStreamOutputBuffer>) -> Self {
        Self {
            base: AbstractDecodedStream::new(id, output_buffer),
            captions_output_buffer: None,
            owner: Arc::new(Mutex::new(VideoOwnerRuntime {
                owner: DecoderOwnerState::default(),
                filters_chain: None,
                requested_output: EsFormat::default(),
                hw_dec_enabled: false,
            })),
            kernel: None,
            hw_dec_enabled: false,
        }
    }

    /// Installs an optional custom decoder kernel (defaults to passthrough frame decoding).
    pub fn set_kernel(&mut self, kernel: Box<dyn StreamDecoderKernel>) {
        self.kernel = Some(kernel);
    }

    /// Enables or disables hardware decoder device creation (`var_InheritBool("hw-dec")`).
    pub fn set_hw_dec_enabled(&mut self, enabled: bool) {
        self.hw_dec_enabled = enabled;
        self.owner
            .lock()
            .expect("video owner mutex poisoned")
            .hw_dec_enabled = enabled;
    }

    /// Mirrors `AbstractDecodedStream::setOutputFormat`.
    pub fn set_output_format(&mut self, fmt: &EsFormat) {
        self.base.set_output_format(fmt);
        self.owner
            .lock()
            .expect("video owner mutex poisoned")
            .requested_output = fmt.clone();
    }

    /// Mirrors `VideoDecodedStream::setCaptionsOutputBuffer`.
    pub fn set_captions_output_buffer(
        &mut self,
        buf: Option<Arc<dyn AbstractStreamOutputBuffer<VlcFrame>>>,
    ) {
        self.captions_output_buffer = buf;
    }

    /// Mirrors `VideoDecCallback_get_device`.
    pub fn get_device(&self) -> Option<DecoderDevice> {
        let mut rt = self.owner.lock().expect("video owner mutex poisoned");
        if !rt.hw_dec_enabled {
            return None;
        }
        if rt.owner.dec_dev.is_none() {
            rt.owner.dec_dev = Some(DecoderDevice {
                name: "sdi-default-device".to_owned(),
            });
        }
        rt.owner.dec_dev.clone()
    }

    /// Mirrors `VideoDecCallback_update_format`.
    pub fn update_format(&self, fmt_out: &EsFormat, _vctx: Option<&VideoContext>) -> VlcResult<()> {
        let mut rt = self.owner.lock().expect("video owner mutex poisoned");
        rt.owner.last_fmt_update = fmt_out.clone();
        Ok(())
    }

    /// Mirrors `VideoDecodedStream::Output`.
    pub fn output_picture(&self, pic: Picture) {
        let filtered = {
            let mut rt = self.owner.lock().expect("video owner mutex poisoned");
            if !rt.owner.decoder_out.is_similar(&rt.owner.last_fmt_update) {
                rt.owner.decoder_out = rt.owner.last_fmt_update.clone();
                let new_chain = VideoFilterChain::create(
                    &rt.owner.decoder_out,
                    &rt.requested_output,
                    pic.context.clone(),
                )
                .ok();
                rt.filters_chain = new_chain;
                if rt.filters_chain.is_none() {
                    return;
                }
            }

            if let Some(ref chain) = rt.filters_chain {
                chain.filter(pic)
            } else {
                Some(pic)
            }
        };

        if let Some(p) = filtered {
            self.base.output_buffer().enqueue(p);
        }
    }

    /// Mirrors `VideoDecodedStream::QueueCC`.
    pub fn queue_cc(&self, block: VlcFrame, _desc: Option<&DecoderCcDesc>) {
        if let Some(ref cc_buf) = self.captions_output_buffer {
            cc_buf.enqueue(block);
        }
    }

    /// Returns the active decoder status.
    pub fn status(&self) -> DecodedStreamStatus {
        self.base.status()
    }
}

impl AbstractStream for VideoDecodedStream {
    fn init(&mut self, fmt: &EsFormat) -> bool {
        if fmt.cat != EsCategory::Video {
            return false;
        }
        {
            let mut rt = self.owner.lock().expect("video owner mutex poisoned");
            rt.owner.fmt_in = fmt.clone();
            rt.owner.decoder_out = EsFormat::new(EsCategory::Video, VlcFourcc::default());
            rt.owner.last_fmt_update = fmt.clone();
            if rt.requested_output.cat == EsCategory::Unknown {
                rt.requested_output = fmt.clone();
            }
            rt.filters_chain = None;
        }

        let owner = Arc::clone(&self.owner);
        let out_buf = Arc::clone(self.base.output_buffer());
        let cc_buf = self.captions_output_buffer.clone();
        let mut kernel = self.kernel.take();

        self.base.start_with_handler(fmt, move |maybe_blk, fmt_in| {
            if let Some(ref mut k) = kernel {
                let (res, outputs) = k.decode(fmt_in, maybe_blk.as_ref());
                for item in outputs {
                    if let DecodedOutput::Video {
                        picture,
                        updated_format,
                        cc_blocks,
                    } = item
                    {
                        if let Some(ref upd) = updated_format {
                            owner.lock().expect("video owner mutex poisoned").owner.last_fmt_update =
                                upd.clone();
                        }
                        for cc in cc_blocks {
                            if let Some(ref buf) = cc_buf {
                                buf.enqueue(cc);
                            }
                        }
                        let maybe_pic = {
                            let mut rt = owner.lock().expect("video owner mutex poisoned");
                            if !rt.owner.decoder_out.is_similar(&rt.owner.last_fmt_update) {
                                rt.owner.decoder_out = rt.owner.last_fmt_update.clone();
                                rt.filters_chain = VideoFilterChain::create(
                                    &rt.owner.decoder_out,
                                    &rt.requested_output,
                                    picture.context.clone(),
                                )
                                .ok();
                            }
                            if let Some(ref chain) = rt.filters_chain {
                                chain.filter(picture)
                            } else {
                                None
                            }
                        };
                        if let Some(p) = maybe_pic {
                            out_buf.enqueue(p);
                        }
                    }
                }
                res
            } else if let Some(blk) = maybe_blk {
                let ts = block_timestamp(&blk);
                let mut pic = Picture::from_format(&fmt_in.video, ts);
                pic.chroma = fmt_in.video.chroma;
                if !blk.data.is_empty() {
                    pic.planes.push(blk.data);
                }
                let maybe_pic = {
                    let mut rt = owner.lock().expect("video owner mutex poisoned");
                    if !rt.owner.decoder_out.is_similar(&rt.owner.last_fmt_update) {
                        rt.owner.decoder_out = rt.owner.last_fmt_update.clone();
                        rt.filters_chain = VideoFilterChain::create(
                            &rt.owner.decoder_out,
                            &rt.requested_output,
                            pic.context.clone(),
                        )
                        .ok();
                    }
                    if let Some(ref chain) = rt.filters_chain {
                        chain.filter(pic)
                    } else {
                        None
                    }
                };
                if let Some(p) = maybe_pic {
                    out_buf.enqueue(p);
                }
                DecoderResult::Success
            } else {
                DecoderResult::Success
            }
        })
    }

    fn send(&mut self, block: VlcFrame) -> VlcResult<()> {
        self.base.send_option(Some(block))
    }

    fn drain(&mut self) {
        self.base.drain();
    }

    fn flush(&mut self) {
        self.base.flush();
    }

    fn reached_playback_time(&self, t: VlcTick) -> bool {
        self.base.reached_playback_time(t)
    }

    fn is_eos(&self) -> bool {
        self.base.is_eos()
    }

    fn get_id(&self) -> &StreamID {
        self.base.get_id()
    }
}

/// Decoded audio elementary stream (`sdi_sout::AudioDecodedStream`).
pub struct AudioDecodedStream {
    base: AbstractDecodedStream<BlockStreamOutputBuffer, VlcFrame>,
    owner: Arc<Mutex<AudioOwnerRuntime>>,
    kernel: Option<Box<dyn StreamDecoderKernel>>,
}

#[derive(Debug)]
struct AudioOwnerRuntime {
    owner: DecoderOwnerState,
    filters: Option<AudioFilterChain>,
    requested_output: EsFormat,
}

impl AudioDecodedStream {
    pub fn new(id: StreamID, output_buffer: Arc<BlockStreamOutputBuffer>) -> Self {
        Self {
            base: AbstractDecodedStream::new(id, output_buffer),
            owner: Arc::new(Mutex::new(AudioOwnerRuntime {
                owner: DecoderOwnerState::default(),
                filters: None,
                requested_output: EsFormat::default(),
            })),
            kernel: None,
        }
    }

    /// Installs an optional custom decoder kernel (defaults to linear PCM passthrough).
    pub fn set_kernel(&mut self, kernel: Box<dyn StreamDecoderKernel>) {
        self.kernel = Some(kernel);
    }

    /// Mirrors `AbstractDecodedStream::setOutputFormat`.
    pub fn set_output_format(&mut self, fmt: &EsFormat) {
        self.base.set_output_format(fmt);
        self.owner
            .lock()
            .expect("audio owner mutex poisoned")
            .requested_output = fmt.clone();
    }

    /// Mirrors `AudioDecCallback_update_format`.
    pub fn update_format(&self, fmt_out: &EsFormat) -> VlcResult<()> {
        if !fmt_out.audio.is_linear() {
            return Err(VlcError::Generic("audio output format is not linear".to_owned()));
        }
        let mut prepared = fmt_out.clone();
        prepared.audio.format = prepared.codec;
        prepared.audio.prepare();

        let mut rt = self.owner.lock().expect("audio owner mutex poisoned");
        rt.owner.last_fmt_update = prepared;
        Ok(())
    }

    /// Mirrors `AudioDecodedStream::Output`.
    pub fn output_block(&self, mut block: VlcFrame) {
        let processed = {
            let mut rt = self.owner.lock().expect("audio owner mutex poisoned");
            if !rt.owner.decoder_out.is_similar(&rt.owner.last_fmt_update) {
                rt.owner.decoder_out = rt.owner.last_fmt_update.clone();
                rt.filters = AudioFilterChain::create(
                    &rt.owner.decoder_out.audio,
                    &rt.requested_output.audio,
                )
                .ok();
                if rt.filters.is_none() {
                    return;
                }
            }

            if let Some(ref chain) = rt.filters {
                match chain.play(block, 1.0) {
                    Some(b) => block = b,
                    None => return,
                }
            }

            let bpf = rt.owner.decoder_out.audio.bytes_per_frame;
            if block.nb_samples == 0 && bpf > 0 {
                block.nb_samples = (block.data.len() as u32) / bpf;
            }
            block
        };

        self.base.output_buffer().enqueue(processed);
    }

    /// Returns the active decoder status.
    pub fn status(&self) -> DecodedStreamStatus {
        self.base.status()
    }
}

impl AbstractStream for AudioDecodedStream {
    fn init(&mut self, fmt: &EsFormat) -> bool {
        if fmt.cat != EsCategory::Audio {
            return false;
        }
        {
            let mut rt = self.owner.lock().expect("audio owner mutex poisoned");
            rt.owner.fmt_in = fmt.clone();
            let mut initial_update = fmt.clone();
            initial_update.audio.format = initial_update.codec;
            initial_update.audio.prepare();
            rt.owner.decoder_out = EsFormat::new(EsCategory::Audio, VlcFourcc::default());
            rt.owner.last_fmt_update = initial_update;
            if rt.requested_output.cat == EsCategory::Unknown {
                rt.requested_output = fmt.clone();
            }
            rt.filters = None;
        }

        let owner = Arc::clone(&self.owner);
        let out_buf = Arc::clone(self.base.output_buffer());
        let mut kernel = self.kernel.take();

        self.base.start_with_handler(fmt, move |maybe_blk, fmt_in| {
            if let Some(ref mut k) = kernel {
                let (res, outputs) = k.decode(fmt_in, maybe_blk.as_ref());
                for item in outputs {
                    if let DecodedOutput::Audio {
                        mut block,
                        updated_format,
                    } = item
                    {
                        let maybe_out = {
                            let mut rt = owner.lock().expect("audio owner mutex poisoned");
                            if let Some(mut upd) = updated_format {
                                if !upd.audio.is_linear() {
                                    return DecoderResult::CriticalError;
                                }
                                upd.audio.format = upd.codec;
                                upd.audio.prepare();
                                rt.owner.last_fmt_update = upd;
                            }
                            if !rt.owner.decoder_out.is_similar(&rt.owner.last_fmt_update) {
                                rt.owner.decoder_out = rt.owner.last_fmt_update.clone();
                                rt.filters = AudioFilterChain::create(
                                    &rt.owner.decoder_out.audio,
                                    &rt.requested_output.audio,
                                )
                                .ok();
                            }
                            if let Some(ref chain) = rt.filters {
                                if let Some(b) = chain.play(block, 1.0) {
                                    block = b;
                                    let bpf = rt.owner.decoder_out.audio.bytes_per_frame;
                                    if block.nb_samples == 0 && bpf > 0 {
                                        block.nb_samples = (block.data.len() as u32) / bpf;
                                    }
                                    Some(block)
                                } else {
                                    None
                                }
                            } else {
                                None
                            }
                        };
                        if let Some(b) = maybe_out {
                            out_buf.enqueue(b);
                        }
                    }
                }
                res
            } else if let Some(blk) = maybe_blk {
                let maybe_out = {
                    let mut rt = owner.lock().expect("audio owner mutex poisoned");
                    if !rt.owner.decoder_out.is_similar(&rt.owner.last_fmt_update) {
                        rt.owner.decoder_out = rt.owner.last_fmt_update.clone();
                        rt.filters = AudioFilterChain::create(
                            &rt.owner.decoder_out.audio,
                            &rt.requested_output.audio,
                        )
                        .ok();
                    }
                    if let Some(ref chain) = rt.filters {
                        if let Some(mut b) = chain.play(blk, 1.0) {
                            let bpf = rt.owner.decoder_out.audio.bytes_per_frame;
                            if b.nb_samples == 0 && bpf > 0 {
                                b.nb_samples = (b.data.len() as u32) / bpf;
                            }
                            Some(b)
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                };
                if let Some(b) = maybe_out {
                    out_buf.enqueue(b);
                }
                DecoderResult::Success
            } else {
                DecoderResult::Success
            }
        })
    }

    fn send(&mut self, block: VlcFrame) -> VlcResult<()> {
        self.base.send_option(Some(block))
    }

    fn drain(&mut self) {
        self.base.drain();
    }

    fn flush(&mut self) {
        self.base.flush();
    }

    fn reached_playback_time(&self, t: VlcTick) -> bool {
        self.base.reached_playback_time(t)
    }

    fn is_eos(&self) -> bool {
        self.base.is_eos()
    }

    fn get_id(&self) -> &StreamID {
        self.base.get_id()
    }
}

#[derive(Debug)]
struct RawStreamState {
    pcr: VlcTick,
    draining: bool,
}

/// Pass-through / raw SDI stream (`sdi_sout::AbstractRawStream`).
pub struct AbstractRawStream {
    id: StreamID,
    output_buffer: Arc<dyn AbstractStreamOutputBuffer<VlcFrame>>,
    state: Mutex<RawStreamState>,
}

impl AbstractRawStream {
    pub fn new(id: StreamID, output_buffer: Arc<dyn AbstractStreamOutputBuffer<VlcFrame>>) -> Self {
        Self {
            id,
            output_buffer,
            state: Mutex::new(RawStreamState {
                pcr: VLC_TICK_INVALID,
                draining: false,
            }),
        }
    }

    /// Flushes all queued frames from the underlying output buffer (`FlushQueued`).
    pub fn flush_queued(&self) {
        self.output_buffer.flush_queued();
    }

    /// Sends a raw block to the output buffer and advances `pcr`.
    pub fn send_raw(&self, block: VlcFrame) -> VlcResult<()> {
        let t = block_timestamp(&block);
        if !block.data.is_empty() {
            self.output_buffer.enqueue(block);
        }
        let mut state = self.state.lock().expect("raw stream mutex poisoned");
        state.pcr = state.pcr.max(t);
        Ok(())
    }

    /// Marks the raw stream as draining (`Drain`).
    pub fn drain_raw(&self) {
        let mut state = self.state.lock().expect("raw stream mutex poisoned");
        state.draining = true;
    }

    /// Returns the latest observed PCR.
    pub fn pcr(&self) -> VlcTick {
        self.state.lock().expect("raw stream mutex poisoned").pcr
    }

    /// Returns `true` if `t < pcr` (when `pcr` is valid) or if draining.
    pub fn reached_playback_time_raw(&self, t: VlcTick) -> bool {
        let state = self.state.lock().expect("raw stream mutex poisoned");
        let reached = (state.pcr != VLC_TICK_INVALID) && t < state.pcr;
        reached || state.draining
    }

    /// Returns `true` once `drain` has been called.
    pub fn is_eos_raw(&self) -> bool {
        self.state.lock().expect("raw stream mutex poisoned").draining
    }

    pub fn id(&self) -> &StreamID {
        &self.id
    }
}

impl Drop for AbstractRawStream {
    fn drop(&mut self) {
        self.flush_queued();
    }
}

/// Reordering raw SDI stream (`sdi_sout::AbstractReorderedStream`).
pub struct AbstractReorderedStream {
    raw: AbstractRawStream,
    reorder: Vec<VlcFrame>,
    reorder_depth: usize,
    do_reorder: bool,
}

impl AbstractReorderedStream {
    pub fn new(id: StreamID, output_buffer: Arc<dyn AbstractStreamOutputBuffer<VlcFrame>>) -> Self {
        Self {
            raw: AbstractRawStream::new(id, output_buffer),
            reorder: Vec::new(),
            reorder_depth: 0,
            do_reorder: false,
        }
    }

    /// Enables PTS-based reordering with the given initial depth (`setReorder`).
    pub fn set_reorder(&mut self, depth: usize) {
        self.reorder_depth = depth;
        self.do_reorder = true;
    }

    /// Returns the active reorder depth.
    pub fn reorder_depth(&self) -> usize {
        self.reorder_depth
    }

    /// Returns whether reordering is enabled.
    pub fn is_reorder_enabled(&self) -> bool {
        self.do_reorder
    }

    /// Sends a frame, buffering and sorting by PTS when reordering is enabled.
    pub fn send_reordered(&mut self, mut block: VlcFrame) -> VlcResult<()> {
        if self.do_reorder {
            let mut insert_idx = self.reorder.len();
            if block.pts != VLC_TICK_INVALID {
                for (idx, existing) in self.reorder.iter().enumerate() {
                    if existing.pts == VLC_TICK_INVALID {
                        continue;
                    }
                    if block.pts < existing.pts {
                        if idx == 0
                            && self.reorder_depth < MAX_REORDER_DEPTH
                            && self.reorder.len() > self.reorder_depth
                        {
                            self.reorder_depth += 1;
                        }
                        insert_idx = idx;
                        break;
                    }
                }
            }

            self.reorder.insert(insert_idx, block);
            if self.reorder.len() <= self.reorder_depth + 1 {
                return Ok(());
            }
            block = self.reorder.remove(0);
        }

        self.raw.send_raw(block)
    }

    /// Drains all buffered reordered frames into the output buffer and marks EOS.
    pub fn drain_reordered(&mut self) {
        for block in self.reorder.drain(..) {
            let _ = self.raw.send_raw(block);
        }
        self.raw.drain_raw();
    }

    /// Flushes buffered reordered frames and queued output frames.
    pub fn flush_reordered(&mut self) {
        for block in self.reorder.drain(..) {
            let _ = self.raw.send_raw(block);
        }
        self.raw.flush_queued();
    }

    pub fn reached_playback_time_reordered(&self, t: VlcTick) -> bool {
        self.raw.reached_playback_time_raw(t)
    }

    pub fn is_eos_reordered(&self) -> bool {
        self.raw.is_eos_raw()
    }

    pub fn id(&self) -> &StreamID {
        self.raw.id()
    }
}

/// Compressed AC-3 / A/52 audio stream encapsulated in SMPTE S337M AES3 bursts (`sdi_sout::AudioCompressedStream`).
pub struct AudioCompressedStream {
    raw: AbstractRawStream,
}

impl AudioCompressedStream {
    pub fn new(id: StreamID, output_buffer: Arc<dyn AbstractStreamOutputBuffer<VlcFrame>>) -> Self {
        Self {
            raw: AbstractRawStream::new(id, output_buffer),
        }
    }
}

impl AbstractStream for AudioCompressedStream {
    fn init(&mut self, fmt: &EsFormat) -> bool {
        fmt.codec == VLC_CODEC_A52
    }

    fn send(&mut self, mut block: VlcFrame) -> VlcResult<()> {
        let payload_len = block.data.len();
        let payload_u16 = u16::try_from(payload_len).map_err(|_| {
            VlcError::InvalidArg("compressed audio payload exceeds S337M 16-bit length".to_owned())
        })?;
        let pad = payload_len & 1;

        let mut framed = Vec::with_capacity(AES3_HEADER_SIZE + payload_len + pad);
        framed.extend_from_slice(&0x0000_u16.to_be_bytes()); // Extra 0000
        framed.extend_from_slice(&0x0000_u16.to_be_bytes()); // S337 Annex B
        framed.extend_from_slice(&S337M_PREAMBLE_PA.to_be_bytes());
        framed.extend_from_slice(&S337M_PREAMBLE_PB.to_be_bytes());
        framed.extend_from_slice(&S337M_BURST_A52.to_be_bytes());
        framed.extend_from_slice(&payload_u16.to_be_bytes());
        framed.extend_from_slice(&block.data);
        if pad != 0 {
            framed.push(0x00);
        }

        block.data = framed;
        self.raw.send_raw(block)
    }

    fn drain(&mut self) {
        self.raw.drain_raw();
    }

    fn flush(&mut self) {
        self.raw.flush_queued();
    }

    fn reached_playback_time(&self, t: VlcTick) -> bool {
        self.raw.reached_playback_time_raw(t)
    }

    fn is_eos(&self) -> bool {
        self.raw.is_eos_raw()
    }

    fn get_id(&self) -> &StreamID {
        self.raw.id()
    }
}

/// CEA-608 closed captions stream with optional PTS reordering (`sdi_sout::CaptionsStream`).
pub struct CaptionsStream {
    reordered: AbstractReorderedStream,
}

impl CaptionsStream {
    pub fn new(id: StreamID, output_buffer: Arc<dyn AbstractStreamOutputBuffer<VlcFrame>>) -> Self {
        Self {
            reordered: AbstractReorderedStream::new(id, output_buffer),
        }
    }

    /// Returns the configured reorder depth.
    pub fn reorder_depth(&self) -> usize {
        self.reordered.reorder_depth()
    }
}

impl AbstractStream for CaptionsStream {
    fn init(&mut self, fmt: &EsFormat) -> bool {
        if fmt.subs.cc.reorder_depth >= 0 {
            self.reordered.set_reorder(fmt.subs.cc.reorder_depth as usize);
        }
        fmt.codec == VLC_CODEC_CEA608
    }

    fn send(&mut self, block: VlcFrame) -> VlcResult<()> {
        self.reordered.send_reordered(block)
    }

    fn drain(&mut self) {
        self.reordered.drain_reordered();
    }

    fn flush(&mut self) {
        self.reordered.flush_reordered();
    }

    fn reached_playback_time(&self, t: VlcTick) -> bool {
        self.reordered.reached_playback_time_reordered(t)
    }

    fn is_eos(&self) -> bool {
        self.reordered.is_eos_reordered()
    }

    fn get_id(&self) -> &StreamID {
        self.reordered.id()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_id_equality_and_formatting() {
        let a = StreamID::with_sequence(7, 10);
        let b = StreamID::with_sequence(7, 99);
        assert_eq!(a, b);
        assert_eq!(a.to_string(), "Stream(id #7, seq 10)");

        let unnumbered_1 = StreamID::with_sequence(-1, 42);
        let unnumbered_2 = StreamID::with_sequence(7, 42);
        let unnumbered_3 = StreamID::with_sequence(-1, 43);
        assert_eq!(unnumbered_1, unnumbered_2);
        assert_ne!(unnumbered_1, unnumbered_3);
        assert_eq!(unnumbered_1.to_string(), "Stream(seq 42)");

        let auto_1 = StreamID::new(1);
        let auto_2 = StreamID::new(2);
        assert!(auto_2.sequence_id() > auto_1.sequence_id());
    }

    #[test]
    fn output_buffers_enqueue_dequeue_drain_and_pool() {
        let block_buf = BlockStreamOutputBuffer::new();
        assert!(!block_buf.is_eos());
        block_buf.enqueue(VlcFrame::new(vec![1, 2, 3]));
        assert_eq!(block_buf.len(), 1);
        block_buf.drain();
        assert!(!block_buf.is_eos());
        assert_eq!(block_buf.dequeue().expect("frame").data, vec![1, 2, 3]);
        assert!(block_buf.is_eos());

        let pic_buf = PictureStreamOutputBuffer::new();
        assert_eq!(pic_buf.next_picture_time(), VLC_TICK_INVALID);
        assert_eq!(pic_buf.available_pool_slots(), PICTURE_POOL_CAPACITY);

        for i in 0..PICTURE_POOL_CAPACITY {
            let pic = Picture::new(
                VLC_TICK_0 + (i as VlcTick) * 1000,
                VlcFourcc::from_bytes(*b"UYVY"),
                1920,
                1080,
            );
            assert!(pic_buf.try_enqueue(pic));
        }
        assert_eq!(pic_buf.available_pool_slots(), 0);
        assert!(!pic_buf.try_enqueue(Picture::default()));
        assert_eq!(pic_buf.next_picture_time(), VLC_TICK_0);

        pic_buf.flush_queued();
        assert_eq!(pic_buf.available_pool_slots(), PICTURE_POOL_CAPACITY);
        assert_eq!(pic_buf.next_picture_time(), VLC_TICK_INVALID);
    }

    #[test]
    fn audio_compressed_stream_aes3_framing() {
        let buf = Arc::new(BlockStreamOutputBuffer::new());
        let mut stream = AudioCompressedStream::new(
            StreamID::with_sequence(3, 1),
            Arc::clone(&buf) as Arc<dyn AbstractStreamOutputBuffer<VlcFrame>>,
        );

        assert!(!stream.init(&EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"))));
        assert!(stream.init(&EsFormat::new(EsCategory::Audio, VLC_CODEC_A52)));

        let mut frame = VlcFrame::new(vec![0x0B, 0x77, 0xAA]);
        frame.pts = vlc_tick_from_ms(100);
        frame.dts = vlc_tick_from_ms(100);
        stream.send(frame).expect("send a52 frame");

        assert!(stream.reached_playback_time(vlc_tick_from_ms(50)));
        assert!(!stream.reached_playback_time(vlc_tick_from_ms(150)));
        assert!(!stream.is_eos());

        let out = buf.dequeue().expect("aes3 frame");
        // 12-byte header + 3-byte payload + 1-byte odd padding = 16 bytes
        assert_eq!(out.data.len(), 16);
        assert_eq!(
            &out.data[..AES3_HEADER_SIZE],
            &[0x00, 0x00, 0x00, 0x00, 0xF8, 0x72, 0x4E, 0x1F, 0x00, 0x01, 0x00, 0x03]
        );
        assert_eq!(&out.data[AES3_HEADER_SIZE..], &[0x0B, 0x77, 0xAA, 0x00]);

        stream.drain();
        assert!(stream.is_eos());
        assert!(stream.reached_playback_time(vlc_tick_from_ms(999)));
    }

    #[test]
    fn captions_stream_reordering_and_drain() {
        let buf = Arc::new(BlockStreamOutputBuffer::new());
        let mut captions = CaptionsStream::new(
            StreamID::with_sequence(4, 2),
            Arc::clone(&buf) as Arc<dyn AbstractStreamOutputBuffer<VlcFrame>>,
        );

        let mut fmt = EsFormat::new(EsCategory::Spu, VLC_CODEC_CEA608);
        fmt.subs.cc.reorder_depth = 2;
        assert!(captions.init(&fmt));
        assert_eq!(captions.reorder_depth(), 2);

        for pts in [30_i64, 10, 40, 20] {
            let mut f = VlcFrame::new(vec![pts as u8]);
            f.pts = pts;
            captions.send(f).expect("send caption");
        }

        // With depth=2 (window 3), sending 4 frames emits the lowest one (10).
        let first = buf.dequeue().expect("first reordered frame");
        assert_eq!(first.pts, 10);

        captions.drain();
        assert!(captions.is_eos());

        let rest: Vec<VlcTick> = std::iter::from_fn(|| buf.dequeue().map(|f| f.pts)).collect();
        assert_eq!(rest, vec![20, 30, 40]);
    }

    #[test]
    fn captions_stream_auto_expands_reorder_depth() {
        let buf = Arc::new(BlockStreamOutputBuffer::new());
        let mut captions = CaptionsStream::new(
            StreamID::with_sequence(5, 3),
            Arc::clone(&buf) as Arc<dyn AbstractStreamOutputBuffer<VlcFrame>>,
        );

        let mut fmt = EsFormat::new(EsCategory::Spu, VLC_CODEC_CEA608);
        fmt.subs.cc.reorder_depth = 0;
        assert!(captions.init(&fmt));
        assert_eq!(captions.reorder_depth(), 0);

        for pts in [30_i64, 20, 10, 40] {
            let mut f = VlcFrame::new(vec![pts as u8]);
            f.pts = pts;
            captions.send(f).expect("send caption");
        }
        assert_eq!(captions.reorder_depth(), 2);

        let first = buf.dequeue().expect("first auto-expanded frame");
        assert_eq!(first.pts, 10);

        captions.drain();
        let rest: Vec<VlcTick> = std::iter::from_fn(|| buf.dequeue().map(|f| f.pts)).collect();
        assert_eq!(rest, vec![20, 30, 40]);
    }

    #[test]
    fn decoded_stream_lifecycle_video_and_audio() {
        let pic_buf = Arc::new(PictureStreamOutputBuffer::new());
        let cc_buf = Arc::new(BlockStreamOutputBuffer::new());
        let mut video = VideoDecodedStream::new(StreamID::with_sequence(1, 0), Arc::clone(&pic_buf));
        video.set_captions_output_buffer(Some(cc_buf));

        let mut vfmt = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"I420"));
        vfmt.video.width = 1280;
        vfmt.video.height = 720;
        let mut out_vfmt = vfmt.clone();
        out_vfmt.codec = VlcFourcc::from_bytes(*b"UYVY");
        out_vfmt.video.chroma = VlcFourcc::from_bytes(*b"UYVY");
        video.set_output_format(&out_vfmt);

        assert!(video.init(&vfmt));
        let mut vframe = VlcFrame::new(vec![1, 2, 3, 4]);
        vframe.pts = vlc_tick_from_ms(40);
        video.send(vframe).expect("send video");
        video.drain();

        // Wait briefly for the worker thread to finish draining.
        for _ in 0..4000 {
            if video.is_eos() {
                break;
            }
            thread::sleep(Duration::from_micros(250));
        }
        assert!(video.is_eos());
        assert_eq!(video.status(), DecodedStreamStatus::Drained);
        let pic = pic_buf.dequeue().expect("decoded picture");
        assert_eq!(pic.chroma, VlcFourcc::from_bytes(*b"UYVY"));
        assert_eq!(pic.date, vlc_tick_from_ms(40));

        let aud_buf = Arc::new(BlockStreamOutputBuffer::new());
        let mut audio = AudioDecodedStream::new(StreamID::with_sequence(2, 1), Arc::clone(&aud_buf));
        let mut afmt = EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"s16l"));
        afmt.audio.channels = 2;
        afmt.audio.rate = 48_000;
        audio.set_output_format(&afmt);
        assert!(audio.init(&afmt));

        let mut aframe = VlcFrame::new(vec![0; 16]);
        aframe.pts = vlc_tick_from_ms(20);
        audio.send(aframe).expect("send audio");
        audio.drain();
        for _ in 0..4000 {
            if audio.is_eos() {
                break;
            }
            thread::sleep(Duration::from_micros(250));
        }
        assert!(audio.is_eos());
        let out_a = aud_buf.dequeue().expect("decoded audio");
        // 16 bytes / (2 channels * 2 bytes/sample) = 4 samples
        assert_eq!(out_a.nb_samples, 4);
    }
}
