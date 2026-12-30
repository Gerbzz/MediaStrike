//! Pure-Rust port of `videolan/vlc` `modules/stream_out/sdi/SDIStream.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/stream_out/sdi/SDIStream.cpp` (and companion declarations in `SDIStream.hpp`)
//! - Copyright (C) 2018 VideoLabs, VideoLAN and VideoLAN Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module implements SDI stream output buffers (`BlockStreamOutputBuffer`,
//! `PictureStreamOutputBuffer`), stream identifiers (`StreamID`), asynchronous
//! decoded video/audio streams (`VideoDecodedStream`, `AudioDecodedStream`), and
//! synchronous raw/reordered/compressed streams (`AbstractRawStream`,
//! `AbstractReorderedStream`, `AudioCompressedStream`, `CaptionsStream`).

use std::collections::VecDeque;
use std::fmt;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Bounded pool capacity for `PictureStreamOutputBuffer` (`vlc_sem_init(&pool_semaphore, 16)`).
pub const PICTURE_POOL_SIZE: usize = 16;

/// Maximum automatic reorder depth expansion in `AbstractReorderedStream`.
pub const MAX_REORDER_DEPTH: usize = 16;

/// SMPTE 337M / AES3 burst header length in bytes.
pub const AES3_HEADER_LEN: usize = 12;

/// SMPTE 337M Pa sync word (big-endian).
pub const AES3_PREAMBLE_PA: u16 = 0xF872;

/// SMPTE 337M Pb sync word (big-endian).
pub const AES3_PREAMBLE_PB: u16 = 0x4E1F;

/// SMPTE 337M A52 (AC-3) data-type burst code.
pub const AES3_BURST_A52: u16 = 0x0001;

/// FourCC for Dolby AC-3 (`VLC_CODEC_A52`).
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");

/// FourCC for CEA-608 closed captions (`VLC_CODEC_CEA608`).
pub const VLC_CODEC_CEA608: VlcFourcc = VlcFourcc::from_bytes(*b"c608");

/// Linear PCM audio FourCCs recognized by `aout_fmt_linear`.
const LINEAR_PCM_FOURCCS: &[(VlcFourcc, u16)] = &[
    (VlcFourcc::from_bytes(*b"u8  "), 8),
    (VlcFourcc::from_bytes(*b"s8  "), 8),
    (VlcFourcc::from_bytes(*b"s16l"), 16),
    (VlcFourcc::from_bytes(*b"s16b"), 16),
    (VlcFourcc::from_bytes(*b"u16l"), 16),
    (VlcFourcc::from_bytes(*b"u16b"), 16),
    (VlcFourcc::from_bytes(*b"s24l"), 24),
    (VlcFourcc::from_bytes(*b"s24b"), 24),
    (VlcFourcc::from_bytes(*b"s32l"), 32),
    (VlcFourcc::from_bytes(*b"s32b"), 32),
    (VlcFourcc::from_bytes(*b"f32l"), 32),
    (VlcFourcc::from_bytes(*b"f32b"), 32),
    (VlcFourcc::from_bytes(*b"f64l"), 64),
    (VlcFourcc::from_bytes(*b"f64b"), 64),
];

/// Global monotonic sequence counter backing `StreamID::i_next_sequence_id`.
static NEXT_SEQUENCE_ID: AtomicU32 = AtomicU32::new(0);

/// Video format parameters (`video_format_t` subset used by SDI streams).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
    pub frame_rate: VlcRational,
}

/// Audio format parameters (`audio_format_t` subset used by SDI streams).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub channels: u32,
    pub physical_channels: u32,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
    pub bitspersample: u16,
}

/// Closed-caption format parameters (`subs.cc` subset).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptionsFormat {
    pub reorder_depth: i32,
}

impl Default for CaptionsFormat {
    fn default() -> Self {
        Self { reorder_depth: -1 }
    }
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub video: VideoFormat,
    pub audio: AudioFormat,
    pub subs_cc: CaptionsFormat,
}

impl EsFormat {
    /// Initializes an `EsFormat` (`es_format_Init`).
    pub fn new(category: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            category,
            codec,
            video: VideoFormat {
                chroma: codec,
                ..VideoFormat::default()
            },
            audio: AudioFormat {
                format: codec,
                ..AudioFormat::default()
            },
            subs_cc: CaptionsFormat::default(),
        }
    }

    /// Resets format fields to an empty default (`es_format_Clean`).
    pub fn clean(&mut self) {
        *self = Self::default();
    }

    /// Compares two formats for pipeline compatibility (`es_format_IsSimilar`).
    pub fn is_similar(&self, other: &Self) -> bool {
        if self.category != other.category {
            return false;
        }
        match self.category {
            EsCategory::Video => {
                self.codec == other.codec
                    && video_format_is_same_chroma(&self.video, &other.video)
                    && self.video.width == other.video.width
                    && self.video.height == other.video.height
            }
            EsCategory::Audio => {
                self.codec == other.codec
                    && self.audio.format == other.audio.format
                    && self.audio.rate == other.audio.rate
                    && self.audio.channels == other.audio.channels
            }
            EsCategory::Spu | EsCategory::Data | EsCategory::Unknown => self.codec == other.codec,
        }
    }
}

/// Checks whether two video formats share the same chroma (`video_format_IsSameChroma`).
pub fn video_format_is_same_chroma(a: &VideoFormat, b: &VideoFormat) -> bool {
    a.chroma == b.chroma
}

/// Checks whether an audio format is linear PCM (`AOUT_FMT_LINEAR`).
pub fn aout_fmt_linear(fmt: &AudioFormat) -> bool {
    LINEAR_PCM_FOURCCS.iter().any(|(cc, _)| *cc == fmt.format)
}

/// Populates `bitspersample`, `frame_length`, and `bytes_per_frame` for linear PCM
/// (`aout_FormatPrepare`).
pub fn aout_format_prepare(fmt: &mut AudioFormat) {
    if let Some((_, bps)) = LINEAR_PCM_FOURCCS.iter().find(|(cc, _)| *cc == fmt.format) {
        fmt.bitspersample = *bps;
        fmt.frame_length = 1;
        if fmt.channels > 0 {
            fmt.bytes_per_frame = (u32::from(*bps) / 8) * fmt.channels;
        }
    }
}

/// Opaque hardware video context handle (`vlc_video_context`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoContext {
    pub device_name: String,
}

/// Opaque decoder device handle (`vlc_decoder_device`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DecoderDevice {
    pub name: String,
}

/// Decoded video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdiPicture {
    pub format: VideoFormat,
    pub date: VlcTick,
    pub data: Vec<u8>,
    pub video_context: Option<VideoContext>,
}

impl SdiPicture {
    /// Allocates a new picture matching `format` (`picture_NewFromFormat`).
    pub fn new_from_format(format: VideoFormat) -> Self {
        Self {
            format,
            date: VLC_TICK_INVALID,
            data: Vec::new(),
            video_context: None,
        }
    }

    /// Returns the picture's attached video context (`picture_GetVideoContext`).
    pub fn video_context(&self) -> Option<&VideoContext> {
        self.video_context.as_ref()
    }
}

/// Drain signaling hook invoked by `AbstractDecodedStream` when decoding fails or drains.
pub trait DrainableBuffer: Send + Sync {
    fn drain(&self);
}

/// Abstract stream output buffer contract (`AbstractStreamOutputBuffer`).
pub trait StreamOutputBuffer<T>: DrainableBuffer {
    fn flush_queued(&self);
    fn enqueue(&self, item: T);
    fn dequeue(&self) -> Option<T>;
    fn is_eos(&self) -> bool;
}

/// Thread-safe FIFO queue backing `AbstractQueueStreamOutputBuffer`.
#[derive(Debug)]
pub struct AbstractQueueStreamOutputBuffer<T> {
    inner: Mutex<QueueState<T>>,
}

#[derive(Debug)]
struct QueueState<T> {
    draining: bool,
    queued: VecDeque<T>,
}

impl<T> Default for AbstractQueueStreamOutputBuffer<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> AbstractQueueStreamOutputBuffer<T> {
    /// Creates an empty queue output buffer (`b_draining = false`).
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(QueueState {
                draining: false,
                queued: VecDeque::new(),
            }),
        }
    }

    /// Pushes an item onto the back of the queue (`Enqueue`).
    pub fn enqueue(&self, item: T) {
        let mut guard = self.inner.lock().expect("queue buffer mutex poisoned");
        guard.queued.push_back(item);
    }

    /// Pops the oldest item from the queue, or returns `None` if empty (`Dequeue`).
    pub fn dequeue(&self) -> Option<T> {
        let mut guard = self.inner.lock().expect("queue buffer mutex poisoned");
        guard.queued.pop_front()
    }

    /// Marks the buffer as draining (`Drain`).
    pub fn drain(&self) {
        let mut guard = self.inner.lock().expect("queue buffer mutex poisoned");
        guard.draining = true;
    }

    /// Returns `true` when draining and the queue is empty (`isEOS`).
    pub fn is_eos(&self) -> bool {
        let guard = self.inner.lock().expect("queue buffer mutex poisoned");
        guard.draining && guard.queued.is_empty()
    }

    /// Drops all queued items (`FlushQueued`).
    pub fn flush_queued(&self) {
        while self.dequeue().is_some() {}
    }

    /// Inspects the front item under the queue mutex without removing it.
    fn with_front<R>(&self, f: impl FnOnce(Option<&T>) -> R) -> R {
        let guard = self.inner.lock().expect("queue buffer mutex poisoned");
        f(guard.queued.front())
    }
}

impl<T: Send> DrainableBuffer for AbstractQueueStreamOutputBuffer<T> {
    fn drain(&self) {
        AbstractQueueStreamOutputBuffer::drain(self);
    }
}

impl<T: Send> StreamOutputBuffer<T> for AbstractQueueStreamOutputBuffer<T> {
    fn flush_queued(&self) {
        AbstractQueueStreamOutputBuffer::flush_queued(self);
    }

    fn enqueue(&self, item: T) {
        AbstractQueueStreamOutputBuffer::enqueue(self, item);
    }

    fn dequeue(&self) -> Option<T> {
        AbstractQueueStreamOutputBuffer::dequeue(self)
    }

    fn is_eos(&self) -> bool {
        AbstractQueueStreamOutputBuffer::is_eos(self)
    }
}

/// Output buffer for raw or decoded `VlcFrame` (`block_t`) packets (`BlockStreamOutputBuffer`).
#[derive(Debug, Default)]
pub struct BlockStreamOutputBuffer {
    queue: AbstractQueueStreamOutputBuffer<VlcFrame>,
}

impl BlockStreamOutputBuffer {
    pub fn new() -> Self {
        Self {
            queue: AbstractQueueStreamOutputBuffer::new(),
        }
    }

    pub fn enqueue(&self, block: VlcFrame) {
        self.queue.enqueue(block);
    }

    pub fn dequeue(&self) -> Option<VlcFrame> {
        self.queue.dequeue()
    }

    pub fn drain(&self) {
        self.queue.drain();
    }

    pub fn is_eos(&self) -> bool {
        self.queue.is_eos()
    }

    pub fn flush_queued(&self) {
        self.queue.flush_queued();
    }
}

impl DrainableBuffer for BlockStreamOutputBuffer {
    fn drain(&self) {
        BlockStreamOutputBuffer::drain(self);
    }
}

impl StreamOutputBuffer<VlcFrame> for BlockStreamOutputBuffer {
    fn flush_queued(&self) {
        BlockStreamOutputBuffer::flush_queued(self);
    }

    fn enqueue(&self, item: VlcFrame) {
        BlockStreamOutputBuffer::enqueue(self, item);
    }

    fn dequeue(&self) -> Option<VlcFrame> {
        BlockStreamOutputBuffer::dequeue(self)
    }

    fn is_eos(&self) -> bool {
        BlockStreamOutputBuffer::is_eos(self)
    }
}

/// Counting semaphore used by `PictureStreamOutputBuffer` (`vlc_sem_t`).
#[derive(Debug)]
struct PoolSemaphore {
    permits: Mutex<usize>,
    cv: Condvar,
}

impl PoolSemaphore {
    fn new(initial: usize) -> Self {
        Self {
            permits: Mutex::new(initial),
            cv: Condvar::new(),
        }
    }

    fn wait(&self) {
        let mut guard = self.permits.lock().expect("pool semaphore mutex poisoned");
        while *guard == 0 {
            guard = self.cv.wait(guard).expect("pool semaphore mutex poisoned");
        }
        *guard -= 1;
    }

    fn try_wait(&self) -> bool {
        let mut guard = self.permits.lock().expect("pool semaphore mutex poisoned");
        if *guard == 0 {
            false
        } else {
            *guard -= 1;
            true
        }
    }

    fn post(&self) {
        let mut guard = self.permits.lock().expect("pool semaphore mutex poisoned");
        *guard += 1;
        self.cv.notify_one();
    }

    fn available(&self) -> usize {
        *self.permits.lock().expect("pool semaphore mutex poisoned")
    }
}

/// Bounded-pool output buffer for decoded `SdiPicture` frames (`PictureStreamOutputBuffer`).
#[derive(Debug)]
pub struct PictureStreamOutputBuffer {
    queue: AbstractQueueStreamOutputBuffer<SdiPicture>,
    pool_semaphore: PoolSemaphore,
}

impl Default for PictureStreamOutputBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl PictureStreamOutputBuffer {
    /// Creates a `PictureStreamOutputBuffer` with a 16-picture semaphore pool.
    pub fn new() -> Self {
        Self {
            queue: AbstractQueueStreamOutputBuffer::new(),
            pool_semaphore: PoolSemaphore::new(PICTURE_POOL_SIZE),
        }
    }

    /// Acquires a pool permit and enqueues `picture` (`Enqueue`).
    pub fn enqueue(&self, picture: SdiPicture) {
        self.pool_semaphore.wait();
        self.queue.enqueue(picture);
    }

    /// Non-blocking variant of `enqueue` returning `Err(picture)` when all 16 permits are in use.
    pub fn try_enqueue(&self, picture: SdiPicture) -> Result<(), SdiPicture> {
        if !self.pool_semaphore.try_wait() {
            return Err(picture);
        }
        self.queue.enqueue(picture);
        Ok(())
    }

    /// Dequeues the next picture and posts a pool permit if one was returned (`Dequeue`).
    pub fn dequeue(&self) -> Option<SdiPicture> {
        let pic = self.queue.dequeue();
        if pic.is_some() {
            self.pool_semaphore.post();
        }
        pic
    }

    /// Marks the picture buffer as draining (`Drain`).
    pub fn drain(&self) {
        self.queue.drain();
    }

    /// Returns `true` when draining and empty (`isEOS`).
    pub fn is_eos(&self) -> bool {
        self.queue.is_eos()
    }

    /// Releases all queued pictures and restores their pool permits (`FlushQueued`).
    pub fn flush_queued(&self) {
        while self.dequeue().is_some() {}
    }

    /// Returns the timestamp of the next queued picture, or `VLC_TICK_INVALID` (`NextPictureTime`).
    pub fn next_picture_time(&self) -> VlcTick {
        self.queue
            .with_front(|front| front.map_or(VLC_TICK_INVALID, |pic| pic.date))
    }

    /// Returns the currently available pool permits.
    pub fn available_permits(&self) -> usize {
        self.pool_semaphore.available()
    }
}

impl DrainableBuffer for PictureStreamOutputBuffer {
    fn drain(&self) {
        PictureStreamOutputBuffer::drain(self);
    }
}

impl StreamOutputBuffer<SdiPicture> for PictureStreamOutputBuffer {
    fn flush_queued(&self) {
        PictureStreamOutputBuffer::flush_queued(self);
    }

    fn enqueue(&self, item: SdiPicture) {
        PictureStreamOutputBuffer::enqueue(self, item);
    }

    fn dequeue(&self) -> Option<SdiPicture> {
        PictureStreamOutputBuffer::dequeue(self)
    }

    fn is_eos(&self) -> bool {
        PictureStreamOutputBuffer::is_eos(self)
    }
}

/// Unique identifier for an SDI elementary stream (`StreamID`).
#[derive(Debug, Clone)]
pub struct StreamID {
    stream_id: i32,
    sequence_id: u32,
}

impl StreamID {
    /// Creates a `StreamID` with an auto-incrementing sequence number (`StreamID(int)`).
    pub fn new(stream_id: i32) -> Self {
        Self {
            stream_id,
            sequence_id: NEXT_SEQUENCE_ID.fetch_add(1, Ordering::Relaxed),
        }
    }

    /// Creates a `StreamID` with an explicit stream ID and sequence number (`StreamID(int, int)`).
    pub fn with_sequence(stream_id: i32, sequence_id: u32) -> Self {
        Self {
            stream_id,
            sequence_id,
        }
    }

    pub fn stream_id(&self) -> i32 {
        self.stream_id
    }

    pub fn sequence_id(&self) -> u32 {
        self.sequence_id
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

impl PartialEq for StreamID {
    fn eq(&self, other: &Self) -> bool {
        if self.stream_id == -1 || other.stream_id == -1 {
            self.sequence_id == other.sequence_id
        } else {
            self.stream_id == other.stream_id
        }
    }
}

/// Common interface implemented by all SDI stream types (`AbstractStream`).
pub trait SdiStream {
    fn init(&mut self, fmt: &EsFormat) -> bool;
    fn send(&mut self, block: VlcFrame) -> VlcResult<()>;
    fn drain(&mut self);
    fn flush(&mut self);
    fn reached_playback_time(&self, t: VlcTick) -> bool;
    fn is_eos(&self) -> bool;
    fn id(&self) -> &StreamID;
}

/// Helper matching `std::min(dts, pts)` fallback to `std::max(dts, pts)`.
fn effective_block_time(block: &VlcFrame) -> VlcTick {
    let t = block.dts.min(block.pts);
    if t == VLC_TICK_INVALID {
        block.dts.max(block.pts)
    } else {
        t
    }
}

/// Decoder lifecycle status inside `AbstractDecodedStream`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DecoderStatus {
    Decoding,
    Draining,
    Drained,
    Failed,
}

/// Decoder step outcome (`VLCDEC_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DecodeResult {
    Success,
    Critical,
    Reload,
}

/// Callback target exposed to a `DecoderModule` during `decode()`.
pub trait DecoderSink: Send {
    fn on_video_get_device(&mut self) -> Option<DecoderDevice>;
    fn on_video_update_format(
        &mut self,
        fmt: &EsFormat,
        vctx: Option<&VideoContext>,
    ) -> VlcResult<()>;
    fn on_video_queue(&mut self, pic: SdiPicture);
    fn on_video_queue_cc(&mut self, block: VlcFrame);
    fn on_audio_update_format(&mut self, fmt: &mut EsFormat) -> VlcResult<()>;
    fn on_audio_queue(&mut self, block: VlcFrame);
}

/// Pluggable decoder instance (`decoder_t`).
pub trait DecoderModule: Send {
    fn decode(&mut self, block: Option<VlcFrame>, sink: &mut dyn DecoderSink) -> DecodeResult;
}

/// Factory creating `DecoderModule` instances for an `EsFormat` (`decoder_LoadModule`).
pub trait DecoderLoader: Send + Sync {
    fn load(&self, fmt: &EsFormat) -> Option<Box<dyn DecoderModule>>;
}

/// Pluggable video filter chain (`filter_chain_t`).
pub trait VideoFilterChain: Send {
    fn fmt_out(&self) -> &EsFormat;
    fn filter(&mut self, pic: SdiPicture) -> Option<SdiPicture>;
}

/// Factory building a `VideoFilterChain` from source to requested output format.
pub trait VideoFilterFactory: Send + Sync {
    fn create(
        &self,
        src: &EsFormat,
        vctx: Option<&VideoContext>,
        requested_output: &EsFormat,
    ) -> Option<Box<dyn VideoFilterChain>>;
}

/// Default video filter chain replicating `VideoDecodedStream::VideoFilterCreate`.
#[derive(Debug, Clone)]
pub struct DefaultVideoFilterChain {
    fmt_out: EsFormat,
}

impl VideoFilterChain for DefaultVideoFilterChain {
    fn fmt_out(&self) -> &EsFormat {
        &self.fmt_out
    }

    fn filter(&mut self, mut pic: SdiPicture) -> Option<SdiPicture> {
        pic.format = self.fmt_out.video.clone();
        Some(pic)
    }
}

/// Default `VideoFilterFactory` implementing chroma matching and format validation.
#[derive(Debug, Default, Clone, Copy)]
pub struct DefaultVideoFilterFactory;

impl VideoFilterFactory for DefaultVideoFilterFactory {
    fn create(
        &self,
        src: &EsFormat,
        _vctx: Option<&VideoContext>,
        requested_output: &EsFormat,
    ) -> Option<Box<dyn VideoFilterChain>> {
        if video_format_is_same_chroma(&src.video, &requested_output.video) {
            return Some(Box::new(DefaultVideoFilterChain {
                fmt_out: src.clone(),
            }));
        }

        if requested_output.video.chroma == VlcFourcc(0) {
            return None;
        }

        let mut converted = src.clone();
        converted.codec = requested_output.codec;
        converted.video.chroma = requested_output.video.chroma;
        if requested_output.video.width != 0 {
            converted.video.width = requested_output.video.width;
        }
        if requested_output.video.height != 0 {
            converted.video.height = requested_output.video.height;
        }

        if !requested_output.is_similar(&converted) {
            return None;
        }

        Some(Box::new(DefaultVideoFilterChain { fmt_out: converted }))
    }
}

/// Pluggable audio filter chain (`aout_filters_t`).
pub trait AudioFilterChain: Send {
    fn play(&mut self, block: VlcFrame, rate: f32) -> Option<VlcFrame>;
}

/// Factory building an `AudioFilterChain` (`aout_FiltersNew`).
pub trait AudioFilterFactory: Send + Sync {
    fn create(&self, src: &EsFormat, requested_output: &EsFormat) -> Option<Box<dyn AudioFilterChain>>;
}

/// Default passthrough `AudioFilterChain` used when no custom filter factory is supplied.
#[derive(Debug, Default, Clone, Copy)]
pub struct DefaultAudioFilterChain;

impl AudioFilterChain for DefaultAudioFilterChain {
    fn play(&mut self, block: VlcFrame, _rate: f32) -> Option<VlcFrame> {
        Some(block)
    }
}

/// Default `AudioFilterFactory` accepting linear PCM formats.
#[derive(Debug, Default, Clone, Copy)]
pub struct DefaultAudioFilterFactory;

impl AudioFilterFactory for DefaultAudioFilterFactory {
    fn create(
        &self,
        src: &EsFormat,
        _requested_output: &EsFormat,
    ) -> Option<Box<dyn AudioFilterChain>> {
        if aout_fmt_linear(&src.audio) {
            Some(Box::new(DefaultAudioFilterChain))
        } else {
            None
        }
    }
}

struct DecodedInputState {
    input_queue: VecDeque<Option<VlcFrame>>,
    thread_end: bool,
    status: DecoderStatus,
    pcr: VlcTick,
}

struct DecodedShared {
    lock: Mutex<DecodedInputState>,
    wait: Condvar,
}

/// Asynchronous decoder-backed SDI stream (`AbstractDecodedStream`).
pub struct AbstractDecodedStream {
    id: StreamID,
    output_buffer: Arc<dyn DrainableBuffer>,
    requested_output: Arc<Mutex<EsFormat>>,
    shared: Arc<DecodedShared>,
    thread: Option<JoinHandle<()>>,
}

impl AbstractDecodedStream {
    /// Creates an `AbstractDecodedStream` (`status = DECODING`, `pcr = VLC_TICK_INVALID`).
    pub fn new(id: StreamID, output_buffer: Arc<dyn DrainableBuffer>) -> Self {
        Self {
            id,
            output_buffer,
            requested_output: Arc::new(Mutex::new(EsFormat::default())),
            shared: Arc::new(DecodedShared {
                lock: Mutex::new(DecodedInputState {
                    input_queue: VecDeque::new(),
                    thread_end: false,
                    status: DecoderStatus::Decoding,
                    pcr: VLC_TICK_INVALID,
                }),
                wait: Condvar::new(),
            }),
            thread: None,
        }
    }

    pub fn id(&self) -> &StreamID {
        &self.id
    }

    pub fn requested_output_handle(&self) -> Arc<Mutex<EsFormat>> {
        Arc::clone(&self.requested_output)
    }

    /// Updates `requestedoutput` (`setOutputFormat`).
    pub fn set_output_format(&mut self, fmt: &EsFormat) {
        let mut guard = self
            .requested_output
            .lock()
            .expect("requested output mutex poisoned");
        guard.clean();
        *guard = fmt.clone();
    }

    /// Initializes the decoder module and spawns the `"vlc-SDI"` worker thread (`init`).
    pub fn init_with_sink(
        &mut self,
        fmt: &EsFormat,
        sink: Box<dyn DecoderSink>,
        loader: &dyn DecoderLoader,
    ) -> bool {
        if fmt.category != EsCategory::Video && fmt.category != EsCategory::Audio {
            return false;
        }
        if self.thread.is_some() {
            return false;
        }

        let Some(module) = loader.load(fmt) else {
            return false;
        };

        {
            let mut guard = self.shared.lock.lock().expect("input lock poisoned");
            guard.thread_end = false;
            guard.status = DecoderStatus::Decoding;
            guard.pcr = VLC_TICK_INVALID;
        }

        let shared = Arc::clone(&self.shared);
        let output_buffer = Arc::clone(&self.output_buffer);

        let handle = thread::Builder::new()
            .name("vlc-SDI".to_string())
            .spawn(move || {
                Self::decoder_thread(shared, output_buffer, module, sink);
            });

        match handle {
            Ok(h) => {
                self.thread = Some(h);
                true
            }
            Err(_) => false,
        }
    }

    fn decoder_thread(
        shared: Arc<DecodedShared>,
        output_buffer: Arc<dyn DrainableBuffer>,
        mut module: Box<dyn DecoderModule>,
        mut sink: Box<dyn DecoderSink>,
    ) {
        let mut b_error = false;
        let mut guard = shared.lock.lock().expect("input lock poisoned");
        loop {
            while guard.input_queue.is_empty() && !guard.thread_end {
                guard = shared.wait.wait(guard).expect("input lock poisoned");
            }
            if guard.thread_end {
                break;
            }

            let block = guard.input_queue.pop_front().flatten();
            let b_draincall = guard.status == DecoderStatus::Draining && block.is_none();
            drop(guard);

            if !b_error {
                match module.decode(block, sink.as_mut()) {
                    DecodeResult::Success => {}
                    DecodeResult::Critical | DecodeResult::Reload => {
                        b_error = true;
                    }
                }
            }

            guard = shared.lock.lock().expect("input lock poisoned");
            if b_error {
                guard.status = DecoderStatus::Failed;
                output_buffer.drain();
                shared.wait.notify_all();
            } else if b_draincall {
                guard.status = DecoderStatus::Drained;
                output_buffer.drain();
                shared.wait.notify_all();
            }
        }
    }

    /// Shuts down the decoder thread and releases resources (`deinit`).
    pub fn deinit(&mut self) {
        if let Some(handle) = self.thread.take() {
            self.flush();
            {
                let mut guard = self.shared.lock.lock().expect("input lock poisoned");
                guard.thread_end = true;
                self.shared.wait.notify_all();
            }
            let _ = handle.join();
        }
    }

    /// Enqueues a frame (or `None` to trigger drain) onto the decoder thread (`Send`).
    pub fn send_option(&mut self, block: Option<VlcFrame>) -> VlcResult<()> {
        if self.thread.is_none() {
            return Err(VlcError::Generic("decoder thread not initialized".to_string()));
        }
        let mut guard = self.shared.lock.lock().expect("input lock poisoned");
        if let Some(ref blk) = block {
            let t = effective_block_time(blk);
            guard.pcr = guard.pcr.max(t);
        }
        guard.input_queue.push_back(block);
        self.shared.wait.notify_one();
        Ok(())
    }

    /// Clears all pending blocks in the decoder input queue (`Flush`).
    pub fn flush(&mut self) {
        let mut guard = self.shared.lock.lock().expect("input lock poisoned");
        guard.input_queue.clear();
    }

    /// Enqueues a drain sentinel and transitions `status` to `Draining` (`Drain`).
    pub fn drain(&mut self) {
        if self.thread.is_none() {
            return;
        }
        let mut guard = self.shared.lock.lock().expect("input lock poisoned");
        if guard.status != DecoderStatus::Failed && guard.status != DecoderStatus::Drained {
            guard.status = DecoderStatus::Draining;
        }
        guard.input_queue.push_back(None);
        self.shared.wait.notify_one();
    }

    /// Returns `true` when the decoder has failed or finished draining (`isEOS`).
    pub fn is_eos(&self) -> bool {
        let guard = self.shared.lock.lock().expect("input lock poisoned");
        matches!(guard.status, DecoderStatus::Failed | DecoderStatus::Drained)
    }

    /// Waits up to `timeout` for the decoder to reach `Drained` or `Failed`.
    pub fn wait_eos_timeout(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        let mut guard = self.shared.lock.lock().expect("input lock poisoned");
        while !matches!(guard.status, DecoderStatus::Failed | DecoderStatus::Drained) {
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            let (next_guard, res) = self
                .shared
                .wait
                .wait_timeout(guard, deadline - now)
                .expect("input lock poisoned");
            guard = next_guard;
            if res.timed_out() {
                return matches!(guard.status, DecoderStatus::Failed | DecoderStatus::Drained);
            }
        }
        true
    }

    /// Returns `true` if `t < pcr` (with valid `pcr`) or the stream is drained/failed (`ReachedPlaybackTime`).
    pub fn reached_playback_time(&self, t: VlcTick) -> bool {
        let guard = self.shared.lock.lock().expect("input lock poisoned");
        let reached = (guard.pcr != VLC_TICK_INVALID) && t < guard.pcr;
        reached || matches!(guard.status, DecoderStatus::Drained | DecoderStatus::Failed)
    }
}

impl Drop for AbstractDecodedStream {
    fn drop(&mut self) {
        self.flush();
        self.deinit();
    }
}

struct VideoDecoderSink {
    requested_output: Arc<Mutex<EsFormat>>,
    output_buffer: Arc<PictureStreamOutputBuffer>,
    captions_output_buffer: Option<Arc<BlockStreamOutputBuffer>>,
    hw_dec: bool,
    dec_dev: Option<DecoderDevice>,
    last_fmt_update: EsFormat,
    decoder_out: EsFormat,
    filters_chain: Option<Box<dyn VideoFilterChain>>,
    filter_factory: Arc<dyn VideoFilterFactory>,
}

impl VideoDecoderSink {
    fn output(&mut self, mut pic: SdiPicture) {
        if !self.decoder_out.is_similar(&self.last_fmt_update) {
            self.decoder_out = self.last_fmt_update.clone();
            self.filters_chain = None;

            let requested = self
                .requested_output
                .lock()
                .expect("requested output mutex poisoned")
                .clone();
            self.filters_chain =
                self.filter_factory
                    .create(&self.decoder_out, pic.video_context(), &requested);
            if self.filters_chain.is_none() {
                return;
            }
        }

        if let Some(ref mut chain) = self.filters_chain {
            match chain.filter(pic) {
                Some(filtered) => pic = filtered,
                None => return,
            }
        }

        self.output_buffer.enqueue(pic);
    }
}

impl DecoderSink for VideoDecoderSink {
    fn on_video_get_device(&mut self) -> Option<DecoderDevice> {
        if !self.hw_dec {
            return None;
        }
        if self.dec_dev.is_none() {
            self.dec_dev = Some(DecoderDevice {
                name: "sdi-hw".to_string(),
            });
        }
        self.dec_dev.clone()
    }

    fn on_video_update_format(
        &mut self,
        fmt: &EsFormat,
        _vctx: Option<&VideoContext>,
    ) -> VlcResult<()> {
        self.last_fmt_update.clean();
        self.last_fmt_update = fmt.clone();
        Ok(())
    }

    fn on_video_queue(&mut self, pic: SdiPicture) {
        self.output(pic);
    }

    fn on_video_queue_cc(&mut self, block: VlcFrame) {
        if let Some(ref cc_buf) = self.captions_output_buffer {
            cc_buf.enqueue(block);
        }
    }

    fn on_audio_update_format(&mut self, _fmt: &mut EsFormat) -> VlcResult<()> {
        Err(VlcError::Generic("unexpected audio format update on video stream".to_string()))
    }

    fn on_audio_queue(&mut self, _block: VlcFrame) {}
}

/// Decoded video SDI stream (`VideoDecodedStream`).
pub struct VideoDecodedStream {
    base: AbstractDecodedStream,
    output_buffer: Arc<PictureStreamOutputBuffer>,
    captions_output_buffer: Option<Arc<BlockStreamOutputBuffer>>,
    hw_dec: bool,
    loader: Arc<dyn DecoderLoader>,
    filter_factory: Arc<dyn VideoFilterFactory>,
}

impl VideoDecodedStream {
    /// Creates a `VideoDecodedStream` with the default video filter factory.
    pub fn new(
        id: StreamID,
        output_buffer: Arc<PictureStreamOutputBuffer>,
        loader: Arc<dyn DecoderLoader>,
    ) -> Self {
        Self {
            base: AbstractDecodedStream::new(id, output_buffer.clone()),
            output_buffer,
            captions_output_buffer: None,
            hw_dec: false,
            loader,
            filter_factory: Arc::new(DefaultVideoFilterFactory),
        }
    }

    pub fn set_hw_dec(&mut self, enabled: bool) {
        self.hw_dec = enabled;
    }

    pub fn set_filter_factory(&mut self, factory: Arc<dyn VideoFilterFactory>) {
        self.filter_factory = factory;
    }

    /// Configures the optional closed-captions output buffer (`setCaptionsOutputBuffer`).
    pub fn set_captions_output_buffer(&mut self, buffer: Option<Arc<BlockStreamOutputBuffer>>) {
        self.captions_output_buffer = buffer;
    }

    /// Sets the requested output format (`setOutputFormat`).
    pub fn set_output_format(&mut self, fmt: &EsFormat) {
        self.base.set_output_format(fmt);
    }

    /// Waits up to `timeout` for the decoder thread to finish draining.
    pub fn wait_eos_timeout(&self, timeout: Duration) -> bool {
        self.base.wait_eos_timeout(timeout)
    }
}

impl SdiStream for VideoDecodedStream {
    fn init(&mut self, fmt: &EsFormat) -> bool {
        if fmt.category != EsCategory::Video {
            return false;
        }
        let sink = Box::new(VideoDecoderSink {
            requested_output: self.base.requested_output_handle(),
            output_buffer: Arc::clone(&self.output_buffer),
            captions_output_buffer: self.captions_output_buffer.clone(),
            hw_dec: self.hw_dec,
            dec_dev: None,
            last_fmt_update: EsFormat::new(fmt.category, VlcFourcc(0)),
            decoder_out: EsFormat::new(fmt.category, VlcFourcc(0)),
            filters_chain: None,
            filter_factory: Arc::clone(&self.filter_factory),
        });
        let loader = Arc::clone(&self.loader);
        self.base.init_with_sink(fmt, sink, loader.as_ref())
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

    fn id(&self) -> &StreamID {
        self.base.id()
    }
}

struct AudioDecoderSink {
    requested_output: Arc<Mutex<EsFormat>>,
    output_buffer: Arc<BlockStreamOutputBuffer>,
    last_fmt_update: EsFormat,
    decoder_out: EsFormat,
    filters: Option<Box<dyn AudioFilterChain>>,
    filter_factory: Arc<dyn AudioFilterFactory>,
}

impl AudioDecoderSink {
    fn output(&mut self, mut block: VlcFrame) {
        if !self.decoder_out.is_similar(&self.last_fmt_update) {
            self.decoder_out = self.last_fmt_update.clone();
            self.filters = None;

            let requested = self
                .requested_output
                .lock()
                .expect("requested output mutex poisoned")
                .clone();
            self.filters = self.filter_factory.create(&self.decoder_out, &requested);
            if self.filters.is_none() {
                return;
            }
        }

        if let Some(ref mut filters) = self.filters {
            match filters.play(block, 1.0) {
                Some(filtered) => block = filtered,
                None => return,
            }
        }

        if block.nb_samples == 0 && self.decoder_out.audio.bytes_per_frame > 0 {
            block.nb_samples =
                (block.data.len() / self.decoder_out.audio.bytes_per_frame as usize) as u32;
        }

        self.output_buffer.enqueue(block);
    }
}

impl DecoderSink for AudioDecoderSink {
    fn on_video_get_device(&mut self) -> Option<DecoderDevice> {
        None
    }

    fn on_video_update_format(
        &mut self,
        _fmt: &EsFormat,
        _vctx: Option<&VideoContext>,
    ) -> VlcResult<()> {
        Err(VlcError::Generic("unexpected video format update on audio stream".to_string()))
    }

    fn on_video_queue(&mut self, _pic: SdiPicture) {}

    fn on_video_queue_cc(&mut self, _block: VlcFrame) {}

    fn on_audio_update_format(&mut self, fmt: &mut EsFormat) -> VlcResult<()> {
        if !aout_fmt_linear(&fmt.audio) {
            return Err(VlcError::Generic("non-linear audio format".to_string()));
        }

        fmt.audio.format = fmt.codec;
        aout_format_prepare(&mut fmt.audio);

        self.last_fmt_update.clean();
        self.last_fmt_update = fmt.clone();
        self.last_fmt_update.audio.format = self.last_fmt_update.codec;

        Ok(())
    }

    fn on_audio_queue(&mut self, block: VlcFrame) {
        self.output(block);
    }
}

/// Decoded audio SDI stream (`AudioDecodedStream`).
pub struct AudioDecodedStream {
    base: AbstractDecodedStream,
    output_buffer: Arc<BlockStreamOutputBuffer>,
    loader: Arc<dyn DecoderLoader>,
    filter_factory: Arc<dyn AudioFilterFactory>,
}

impl AudioDecodedStream {
    /// Creates an `AudioDecodedStream` with the default audio filter factory.
    pub fn new(
        id: StreamID,
        output_buffer: Arc<BlockStreamOutputBuffer>,
        loader: Arc<dyn DecoderLoader>,
    ) -> Self {
        Self {
            base: AbstractDecodedStream::new(id, output_buffer.clone()),
            output_buffer,
            loader,
            filter_factory: Arc::new(DefaultAudioFilterFactory),
        }
    }

    pub fn set_filter_factory(&mut self, factory: Arc<dyn AudioFilterFactory>) {
        self.filter_factory = factory;
    }

    /// Sets the requested output format (`setOutputFormat`).
    pub fn set_output_format(&mut self, fmt: &EsFormat) {
        self.base.set_output_format(fmt);
    }

    /// Waits up to `timeout` for the decoder thread to finish draining.
    pub fn wait_eos_timeout(&self, timeout: Duration) -> bool {
        self.base.wait_eos_timeout(timeout)
    }
}

impl SdiStream for AudioDecodedStream {
    fn init(&mut self, fmt: &EsFormat) -> bool {
        if fmt.category != EsCategory::Audio {
            return false;
        }
        let sink = Box::new(AudioDecoderSink {
            requested_output: self.base.requested_output_handle(),
            output_buffer: Arc::clone(&self.output_buffer),
            last_fmt_update: EsFormat::new(fmt.category, VlcFourcc(0)),
            decoder_out: EsFormat::new(fmt.category, VlcFourcc(0)),
            filters: None,
            filter_factory: Arc::clone(&self.filter_factory),
        });
        let loader = Arc::clone(&self.loader);
        self.base.init_with_sink(fmt, sink, loader.as_ref())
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

    fn id(&self) -> &StreamID {
        self.base.id()
    }
}

struct RawStreamState {
    pcr: VlcTick,
    draining: bool,
}

/// Synchronous pass-through stream base (`AbstractRawStream`).
pub struct AbstractRawStream {
    id: StreamID,
    output_buffer: Arc<BlockStreamOutputBuffer>,
    state: Mutex<RawStreamState>,
}

impl AbstractRawStream {
    pub fn new(id: StreamID, output_buffer: Arc<BlockStreamOutputBuffer>) -> Self {
        Self {
            id,
            output_buffer,
            state: Mutex::new(RawStreamState {
                pcr: VLC_TICK_INVALID,
                draining: false,
            }),
        }
    }

    pub fn flush_queued(&self) {
        self.output_buffer.flush_queued();
    }

    pub fn id(&self) -> &StreamID {
        &self.id
    }

    pub fn send(&mut self, block: VlcFrame) -> VlcResult<()> {
        let t = effective_block_time(&block);
        if !block.data.is_empty() {
            self.output_buffer.enqueue(block);
        }
        let mut guard = self.state.lock().expect("raw stream mutex poisoned");
        guard.pcr = guard.pcr.max(t);
        Ok(())
    }

    pub fn flush(&mut self) {
        self.flush_queued();
    }

    pub fn drain(&mut self) {
        let mut guard = self.state.lock().expect("raw stream mutex poisoned");
        guard.draining = true;
    }

    pub fn reached_playback_time(&self, t: VlcTick) -> bool {
        let guard = self.state.lock().expect("raw stream mutex poisoned");
        let reached = (guard.pcr != VLC_TICK_INVALID) && t < guard.pcr;
        reached || guard.draining
    }

    pub fn is_eos(&self) -> bool {
        let guard = self.state.lock().expect("raw stream mutex poisoned");
        guard.draining
    }
}

impl Drop for AbstractRawStream {
    fn drop(&mut self) {
        self.flush_queued();
    }
}

/// PTS-reordering raw stream (`AbstractReorderedStream`).
pub struct AbstractReorderedStream {
    raw: AbstractRawStream,
    reorder: VecDeque<VlcFrame>,
    reorder_depth: usize,
    do_reorder: bool,
}

impl AbstractReorderedStream {
    pub fn new(id: StreamID, output_buffer: Arc<BlockStreamOutputBuffer>) -> Self {
        Self {
            raw: AbstractRawStream::new(id, output_buffer),
            reorder: VecDeque::new(),
            reorder_depth: 0,
            do_reorder: false,
        }
    }

    pub fn set_reorder(&mut self, depth: usize) {
        self.reorder_depth = depth;
        self.do_reorder = true;
    }

    pub fn reorder_depth(&self) -> usize {
        self.reorder_depth
    }

    pub fn id(&self) -> &StreamID {
        self.raw.id()
    }

    pub fn send(&mut self, mut block: VlcFrame) -> VlcResult<()> {
        if self.do_reorder {
            let mut insert_idx = self.reorder.len();
            for (idx, item) in self.reorder.iter().enumerate() {
                if item.pts == VLC_TICK_INVALID {
                    continue;
                }
                if block.pts < item.pts {
                    if idx == 0
                        && self.reorder_depth < MAX_REORDER_DEPTH
                        && self.reorder.len() < self.reorder_depth
                    {
                        self.reorder_depth += 1;
                    }
                    insert_idx = idx;
                    break;
                }
            }

            self.reorder.insert(insert_idx, block);
            if self.reorder.len() <= self.reorder_depth + 1 {
                return Ok(());
            }

            block = self
                .reorder
                .pop_front()
                .expect("reorder queue non-empty after len check");
        }

        self.raw.send(block)
    }

    pub fn drain(&mut self) {
        while let Some(front) = self.reorder.pop_front() {
            let _ = self.raw.send(front);
        }
        self.raw.drain();
    }

    pub fn flush(&mut self) {
        self.drain();
        self.raw.flush_queued();
    }

    pub fn reached_playback_time(&self, t: VlcTick) -> bool {
        self.raw.reached_playback_time(t)
    }

    pub fn is_eos(&self) -> bool {
        self.raw.is_eos()
    }
}

/// Compressed audio SDI stream encapsulating A52/AC-3 frames into SMPTE 337M AES3 bursts
/// (`AudioCompressedStream`).
pub struct AudioCompressedStream {
    raw: AbstractRawStream,
}

impl AudioCompressedStream {
    pub fn new(id: StreamID, output_buffer: Arc<BlockStreamOutputBuffer>) -> Self {
        Self {
            raw: AbstractRawStream::new(id, output_buffer),
        }
    }
}

impl SdiStream for AudioCompressedStream {
    fn init(&mut self, fmt: &EsFormat) -> bool {
        fmt.codec == VLC_CODEC_A52
    }

    fn send(&mut self, mut block: VlcFrame) -> VlcResult<()> {
        let i_payload = block.data.len();
        let i_pad = i_payload & 1;

        let mut framed = Vec::with_capacity(AES3_HEADER_LEN + i_payload + i_pad);
        framed.extend_from_slice(&0x0000u16.to_be_bytes());
        framed.extend_from_slice(&0x0000u16.to_be_bytes());
        framed.extend_from_slice(&AES3_PREAMBLE_PA.to_be_bytes());
        framed.extend_from_slice(&AES3_PREAMBLE_PB.to_be_bytes());
        framed.extend_from_slice(&AES3_BURST_A52.to_be_bytes());
        framed.extend_from_slice(&(i_payload as u16).to_be_bytes());
        framed.extend_from_slice(&block.data);
        if i_pad != 0 {
            framed.push(0x00);
        }

        block.data = framed;
        self.raw.send(block)
    }

    fn drain(&mut self) {
        self.raw.drain();
    }

    fn flush(&mut self) {
        self.raw.flush();
    }

    fn reached_playback_time(&self, t: VlcTick) -> bool {
        self.raw.reached_playback_time(t)
    }

    fn is_eos(&self) -> bool {
        self.raw.is_eos()
    }

    fn id(&self) -> &StreamID {
        self.raw.id()
    }
}

/// CEA-608 closed-captions SDI stream (`CaptionsStream`).
pub struct CaptionsStream {
    reordered: AbstractReorderedStream,
}

impl CaptionsStream {
    pub fn new(id: StreamID, output_buffer: Arc<BlockStreamOutputBuffer>) -> Self {
        Self {
            reordered: AbstractReorderedStream::new(id, output_buffer),
        }
    }

    pub fn reorder_depth(&self) -> usize {
        self.reordered.reorder_depth()
    }
}

impl SdiStream for CaptionsStream {
    fn init(&mut self, fmt: &EsFormat) -> bool {
        if fmt.subs_cc.reorder_depth >= 0 {
            self.reordered
                .set_reorder(fmt.subs_cc.reorder_depth as usize);
        }
        fmt.codec == VLC_CODEC_CEA608
    }

    fn send(&mut self, block: VlcFrame) -> VlcResult<()> {
        self.reordered.send(block)
    }

    fn drain(&mut self) {
        self.reordered.drain();
    }

    fn flush(&mut self) {
        self.reordered.flush();
    }

    fn reached_playback_time(&self, t: VlcTick) -> bool {
        self.reordered.reached_playback_time(t)
    }

    fn is_eos(&self) -> bool {
        self.reordered.is_eos()
    }

    fn id(&self) -> &StreamID {
        self.reordered.id()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stream_id_equality_and_formatting() {
        let anon_a = StreamID::with_sequence(-1, 42);
        let anon_b = StreamID::with_sequence(-1, 42);
        let anon_c = StreamID::with_sequence(-1, 43);
        assert_eq!(anon_a, anon_b);
        assert_ne!(anon_a, anon_c);
        assert_eq!(anon_a.to_string(), "Stream(seq 42)");

        let id_a = StreamID::with_sequence(5, 10);
        let id_b = StreamID::with_sequence(5, 99);
        let id_c = StreamID::with_sequence(6, 10);
        assert_eq!(id_a, id_b);
        assert_ne!(id_a, id_c);
        assert_eq!(id_a.to_string(), "Stream(id #5, seq 10)");

        let seq1 = StreamID::new(1);
        let seq2 = StreamID::new(2);
        assert!(seq2.sequence_id() > seq1.sequence_id());
    }

    #[test]
    fn test_output_buffers_and_picture_pool_permits() {
        let block_buf = BlockStreamOutputBuffer::new();
        assert!(!block_buf.is_eos());
        block_buf.enqueue(VlcFrame::new(vec![1, 2, 3]));
        block_buf.drain();
        assert!(!block_buf.is_eos());
        assert_eq!(block_buf.dequeue().map(|f| f.data), Some(vec![1, 2, 3]));
        assert!(block_buf.is_eos());

        let pic_buf = PictureStreamOutputBuffer::new();
        assert_eq!(pic_buf.next_picture_time(), VLC_TICK_INVALID);
        assert_eq!(pic_buf.available_permits(), PICTURE_POOL_SIZE);

        let mut pic = SdiPicture::new_from_format(VideoFormat::default());
        pic.date = vlc_tick_from_ms(40);
        assert!(pic_buf.try_enqueue(pic).is_ok());
        assert_eq!(pic_buf.available_permits(), PICTURE_POOL_SIZE - 1);
        assert_eq!(pic_buf.next_picture_time(), vlc_tick_from_ms(40));

        pic_buf.flush_queued();
        assert_eq!(pic_buf.available_permits(), PICTURE_POOL_SIZE);
        assert_eq!(pic_buf.next_picture_time(), VLC_TICK_INVALID);
    }

    #[test]
    fn test_audio_compressed_stream_aes3_framing() {
        let out = Arc::new(BlockStreamOutputBuffer::new());
        let mut stream = AudioCompressedStream::new(StreamID::with_sequence(1, 0), Arc::clone(&out));

        let mut bad_fmt = EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"));
        assert!(!stream.init(&bad_fmt));
        bad_fmt.codec = VLC_CODEC_A52;
        assert!(stream.init(&bad_fmt));

        let mut frame = VlcFrame::new(vec![0x11, 0x22, 0x33, 0x44, 0x55]);
        frame.pts = vlc_tick_from_ms(100);
        stream.send(frame).expect("send A52 frame");

        assert!(stream.reached_playback_time(vlc_tick_from_ms(50)));
        assert!(!stream.reached_playback_time(vlc_tick_from_ms(120)));

        let queued = out.dequeue().expect("AES3 packet queued");
        assert_eq!(queued.data.len(), AES3_HEADER_LEN + 5 + 1);
        assert_eq!(
            &queued.data[..AES3_HEADER_LEN],
            &[
                0x00, 0x00, 0x00, 0x00, 0xF8, 0x72, 0x4E, 0x1F, 0x00, 0x01, 0x00, 0x05,
            ]
        );
        assert_eq!(&queued.data[AES3_HEADER_LEN..], &[0x11, 0x22, 0x33, 0x44, 0x55, 0x00]);
    }

    #[test]
    fn test_captions_stream_reordering() {
        let out = Arc::new(BlockStreamOutputBuffer::new());
        let mut cc = CaptionsStream::new(StreamID::with_sequence(2, 0), Arc::clone(&out));

        let mut fmt = EsFormat::new(EsCategory::Spu, VLC_CODEC_CEA608);
        fmt.subs_cc.reorder_depth = 2;
        assert!(cc.init(&fmt));
        assert_eq!(cc.reorder_depth(), 2);

        for (pts_ms, byte) in [(30, 3u8), (10, 1u8), (20, 2u8), (40, 4u8)] {
            let mut f = VlcFrame::new(vec![byte]);
            f.pts = vlc_tick_from_ms(pts_ms);
            cc.send(f).expect("send caption");
        }
        cc.drain();
        assert!(cc.is_eos());

        let mut bytes = Vec::new();
        while let Some(f) = out.dequeue() {
            bytes.push(f.data[0]);
        }
        assert_eq!(bytes, vec![1, 2, 3, 4]);
    }

    struct MockDecoder {
        category: EsCategory,
        codec: VlcFourcc,
        formatted: bool,
    }

    impl DecoderModule for MockDecoder {
        fn decode(&mut self, block: Option<VlcFrame>, sink: &mut dyn DecoderSink) -> DecodeResult {
            let Some(blk) = block else {
                return DecodeResult::Success;
            };
            match self.category {
                EsCategory::Video => {
                    if !self.formatted {
                        let mut fmt = EsFormat::new(EsCategory::Video, self.codec);
                        fmt.video.width = 1920;
                        fmt.video.height = 1080;
                        if sink.on_video_update_format(&fmt, None).is_err() {
                            return DecodeResult::Critical;
                        }
                        self.formatted = true;
                    }
                    let mut pic = SdiPicture::new_from_format(VideoFormat {
                        chroma: self.codec,
                        width: 1920,
                        height: 1080,
                        ..VideoFormat::default()
                    });
                    pic.date = blk.pts;
                    sink.on_video_queue(pic);
                    sink.on_video_queue_cc(VlcFrame::new(vec![0x80, 0x80]));
                    DecodeResult::Success
                }
                EsCategory::Audio => {
                    if !self.formatted {
                        let mut fmt = EsFormat::new(EsCategory::Audio, self.codec);
                        fmt.audio.rate = 48_000;
                        fmt.audio.channels = 2;
                        if sink.on_audio_update_format(&mut fmt).is_err() {
                            return DecodeResult::Critical;
                        }
                        self.formatted = true;
                    }
                    sink.on_audio_queue(blk);
                    DecodeResult::Success
                }
                _ => DecodeResult::Critical,
            }
        }
    }

    struct MockDecoderLoader;

    impl DecoderLoader for MockDecoderLoader {
        fn load(&self, fmt: &EsFormat) -> Option<Box<dyn DecoderModule>> {
            Some(Box::new(MockDecoder {
                category: fmt.category,
                codec: fmt.codec,
                formatted: false,
            }))
        }
    }

    #[test]
    fn test_video_and_audio_decoded_streams() {
        let loader: Arc<dyn DecoderLoader> = Arc::new(MockDecoderLoader);
        let uyvy = VlcFourcc::from_bytes(*b"UYVY");
        let s16l = VlcFourcc::from_bytes(*b"s16l");

        // Video decoded stream + captions side-channel
        let pic_out = Arc::new(PictureStreamOutputBuffer::new());
        let cc_out = Arc::new(BlockStreamOutputBuffer::new());
        let mut video = VideoDecodedStream::new(
            StreamID::with_sequence(10, 0),
            Arc::clone(&pic_out),
            Arc::clone(&loader),
        );
        video.set_captions_output_buffer(Some(Arc::clone(&cc_out)));

        let mut req_v = EsFormat::new(EsCategory::Video, uyvy);
        req_v.video.width = 1920;
        req_v.video.height = 1080;
        video.set_output_format(&req_v);

        let spu_fmt = EsFormat::new(EsCategory::Spu, VLC_CODEC_CEA608);
        assert!(!video.init(&spu_fmt));

        let mut src_v = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        src_v.video.width = 1920;
        src_v.video.height = 1080;
        assert!(video.init(&src_v));

        let mut vframe = VlcFrame::new(vec![1, 2, 3, 4]);
        vframe.pts = vlc_tick_from_ms(33);
        video.send(vframe).expect("send video");
        video.drain();
        assert!(video.wait_eos_timeout(Duration::from_millis(500)));
        assert!(video.is_eos());
        assert!(pic_out.is_eos() || pic_out.next_picture_time() == vlc_tick_from_ms(33));

        let pic = pic_out.dequeue().expect("decoded picture");
        assert_eq!(pic.format.chroma, uyvy);
        assert_eq!(pic.date, vlc_tick_from_ms(33));
        assert!(pic_out.is_eos());
        assert_eq!(cc_out.dequeue().map(|c| c.data), Some(vec![0x80, 0x80]));

        // Audio decoded stream + nb_samples calculation
        let aud_out = Arc::new(BlockStreamOutputBuffer::new());
        let mut audio = AudioDecodedStream::new(
            StreamID::with_sequence(11, 0),
            Arc::clone(&aud_out),
            Arc::clone(&loader),
        );
        let mut req_a = EsFormat::new(EsCategory::Audio, s16l);
        req_a.audio.rate = 48_000;
        req_a.audio.channels = 2;
        audio.set_output_format(&req_a);

        assert!(audio.init(&req_a));
        let mut aframe = VlcFrame::new(vec![0u8; 16]);
        aframe.pts = vlc_tick_from_ms(20);
        audio.send(aframe).expect("send audio");
        audio.drain();
        assert!(audio.wait_eos_timeout(Duration::from_millis(500)));
        assert!(audio.is_eos());

        let decoded_aud = aud_out.dequeue().expect("decoded audio");
        // 16 bytes / (2 channels * 2 bytes per s16l sample) = 4 samples
        assert_eq!(decoded_aud.nb_samples, 4);
        assert!(aud_out.is_eos());
    }
}
