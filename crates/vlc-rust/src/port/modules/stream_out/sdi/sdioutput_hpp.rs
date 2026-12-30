//! Pure-Rust port of `videolan/vlc` `modules/stream_out/sdi/SDIOutput.hpp`.
//!
//! Upstream file: `modules/stream_out/sdi/SDIOutput.hpp` (and companion `SDIOutput.cpp` contract).
//! Copyright (C) 2018 VideoLabs, VideoLAN and VideoLAN Authors.
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later, matching upstream VLC provenance.

use std::collections::VecDeque;
use std::fmt;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::prelude::*;

/// Default vertical ancillary line used for SDI closed captions (`ancillary.captions_line = 15`).
pub const DEFAULT_CAPTIONS_LINE: u32 = 15;

/// Sentinel indicating no MPEG program/group has been bound yet (`program = -1`).
pub const UNSET_PROGRAM: i32 = -1;

static NEXT_SEQUENCE_ID: AtomicU32 = AtomicU32::new(1);

/// Unique identifier for an SDI elementary stream (`sdi_sout::StreamID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct StreamId {
    pub stream_id: i32,
    pub sequence_id: u32,
}

impl StreamId {
    /// Creates a new `StreamId` with an auto-incremented sequence number.
    pub fn new(stream_id: i32) -> Self {
        let sequence_id = NEXT_SEQUENCE_ID.fetch_add(1, Ordering::Relaxed);
        Self {
            stream_id,
            sequence_id,
        }
    }

    /// Creates a `StreamId` with an explicit stream ID and sequence ID.
    pub const fn with_sequence(stream_id: i32, sequence_id: u32) -> Self {
        Self {
            stream_id,
            sequence_id,
        }
    }
}

impl fmt::Display for StreamId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "StreamID({}:{})", self.stream_id, self.sequence_id)
    }
}

/// Video elementary stream descriptor (`video_format_t` subset used by SDI output).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
    pub frame_rate: VlcRational,
    pub bits_per_pixel: u8,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            sar: VlcRational::new(1, 1),
            frame_rate: VlcRational::default(),
            bits_per_pixel: 0,
        }
    }
}

/// Audio elementary stream descriptor (`audio_format_t` subset used by SDI output).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub channels: u8,
    pub bitspersample: u8,
    pub blockalign: u32,
}

/// Elementary stream format (`es_format_t` subset used by `sdi_sout::SDIOutput`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
    pub group: i32,
    pub video: VideoFormat,
    pub audio: AudioFormat,
}

impl EsFormat {
    /// Initializes an elementary stream format for the given category and codec.
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            id: 0,
            group: 0,
            video: VideoFormat::default(),
            audio: AudioFormat::default(),
        }
    }
}

impl Default for EsFormat {
    fn default() -> Self {
        Self::new(EsCategory::Unknown, VlcFourcc::default())
    }
}

/// Decoded video frame held by SDI video buffers (`picture_t` representation).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SdiPicture {
    pub format: VideoFormat,
    pub planes: Vec<Vec<u8>>,
    pub date: VlcTick,
}

impl SdiPicture {
    /// Creates a new `SdiPicture` with the given format and presentation timestamp.
    pub fn new(format: VideoFormat, date: VlcTick) -> Self {
        Self {
            format,
            planes: Vec::new(),
            date,
        }
    }
}

/// Queue-backed output buffer for encoded/caption frames (`sdi_sout::BlockStreamOutputBuffer`).
#[derive(Debug, Clone, Default)]
pub struct BlockStreamOutputBuffer {
    draining: bool,
    queued: VecDeque<VlcFrame>,
}

impl BlockStreamOutputBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn enqueue(&mut self, frame: VlcFrame) {
        self.queued.push_back(frame);
    }

    pub fn dequeue(&mut self) -> Option<VlcFrame> {
        self.queued.pop_front()
    }

    pub fn flush_queued(&mut self) {
        self.queued.clear();
    }

    pub fn drain(&mut self) {
        self.draining = true;
    }

    pub fn is_eos(&self) -> bool {
        self.draining && self.queued.is_empty()
    }

    pub fn len(&self) -> usize {
        self.queued.len()
    }

    pub fn is_empty(&self) -> bool {
        self.queued.is_empty()
    }
}

/// Queue-backed output buffer for decoded video pictures (`sdi_sout::PictureStreamOutputBuffer`).
#[derive(Debug, Clone, Default)]
pub struct PictureStreamOutputBuffer {
    draining: bool,
    queued: VecDeque<SdiPicture>,
}

impl PictureStreamOutputBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn enqueue(&mut self, pic: SdiPicture) {
        self.queued.push_back(pic);
    }

    pub fn dequeue(&mut self) -> Option<SdiPicture> {
        self.queued.pop_front()
    }

    pub fn next_picture_time(&self) -> VlcTick {
        self.queued
            .front()
            .map(|p| p.date)
            .unwrap_or(VLC_TICK_INVALID)
    }

    pub fn flush_queued(&mut self) {
        self.queued.clear();
    }

    pub fn drain(&mut self) {
        self.draining = true;
    }

    pub fn is_eos(&self) -> bool {
        self.draining && self.queued.is_empty()
    }

    pub fn len(&self) -> usize {
        self.queued.len()
    }

    pub fn is_empty(&self) -> bool {
        self.queued.is_empty()
    }
}

/// Kind of concrete SDI stream constructed by `SDIOutput::createStream`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SdiStreamKind {
    VideoDecoded,
    AudioDecoded,
    AudioCompressed,
    Captions,
}

/// Interface mirroring `sdi_sout::AbstractStream`.
pub trait SdiStream {
    fn id(&self) -> StreamId;
    fn kind(&self) -> SdiStreamKind;
    fn init(&mut self, fmt: &EsFormat) -> bool;
    fn send(&mut self, frame: VlcFrame) -> VlcResult<()>;
    fn drain(&mut self);
    fn flush(&mut self);
    fn reached_playback_time(&self, t: VlcTick) -> bool;
    fn is_eos(&self) -> bool;
    fn set_output_format(&mut self, fmt: &EsFormat);
    fn output_format(&self) -> Option<&EsFormat>;
}

/// Self-contained stateful implementation of an SDI elementary stream.
#[derive(Debug, Clone)]
pub struct ManagedSdiStream {
    id: StreamId,
    kind: SdiStreamKind,
    input_format: Option<EsFormat>,
    output_format: Option<EsFormat>,
    pcr: VlcTick,
    draining: bool,
    queued: VecDeque<VlcFrame>,
}

impl ManagedSdiStream {
    pub fn new(id: StreamId, kind: SdiStreamKind) -> Self {
        Self {
            id,
            kind,
            input_format: None,
            output_format: None,
            pcr: VLC_TICK_INVALID,
            draining: false,
            queued: VecDeque::new(),
        }
    }

    /// Pops the next queued frame from this stream.
    pub fn pop_frame(&mut self) -> Option<VlcFrame> {
        self.queued.pop_front()
    }

    /// Returns the number of queued frames in this stream.
    pub fn queued_len(&self) -> usize {
        self.queued.len()
    }

    /// Returns the input format negotiated during `init`.
    pub fn input_format(&self) -> Option<&EsFormat> {
        self.input_format.as_ref()
    }
}

impl SdiStream for ManagedSdiStream {
    fn id(&self) -> StreamId {
        self.id
    }

    fn kind(&self) -> SdiStreamKind {
        self.kind
    }

    fn init(&mut self, fmt: &EsFormat) -> bool {
        let valid = match self.kind {
            SdiStreamKind::VideoDecoded => fmt.cat == EsCategory::Video,
            SdiStreamKind::AudioDecoded | SdiStreamKind::AudioCompressed => {
                fmt.cat == EsCategory::Audio
            }
            SdiStreamKind::Captions => fmt.cat == EsCategory::Spu,
        };
        if valid {
            self.input_format = Some(fmt.clone());
            self.draining = false;
        }
        valid
    }

    fn send(&mut self, frame: VlcFrame) -> VlcResult<()> {
        let ts = if frame.pts != VLC_TICK_INVALID {
            frame.pts
        } else {
            frame.dts
        };
        if ts != VLC_TICK_INVALID && (self.pcr == VLC_TICK_INVALID || ts > self.pcr) {
            self.pcr = ts;
        }
        self.draining = false;
        self.queued.push_back(frame);
        Ok(())
    }

    fn drain(&mut self) {
        self.draining = true;
    }

    fn flush(&mut self) {
        self.queued.clear();
        self.pcr = VLC_TICK_INVALID;
        self.draining = false;
    }

    fn reached_playback_time(&self, t: VlcTick) -> bool {
        if self.draining {
            return true;
        }
        if t == VLC_TICK_INVALID || self.pcr == VLC_TICK_INVALID {
            return false;
        }
        self.pcr >= t
    }

    fn is_eos(&self) -> bool {
        self.draining && self.queued.is_empty()
    }

    fn set_output_format(&mut self, fmt: &EsFormat) {
        self.output_format = Some(fmt.clone());
    }

    fn output_format(&self) -> Option<&EsFormat> {
        self.output_format.as_ref()
    }
}

/// Video configuration and no-signal state (`SDIOutput::video` anonymous struct).
#[derive(Debug, Clone)]
pub struct SdiVideoConfig {
    pub configured_fmt: EsFormat,
    pub tenbits: bool,
    pub nosignal_delay: i32,
    pub pic_nosignal: Option<SdiPicture>,
}

impl Default for SdiVideoConfig {
    fn default() -> Self {
        Self {
            configured_fmt: EsFormat::new(EsCategory::Video, VlcFourcc::default()),
            tenbits: false,
            nosignal_delay: 0,
            pic_nosignal: None,
        }
    }
}

/// Audio configuration state (`SDIOutput::audio` anonymous struct).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SdiAudioConfig {
    pub i_channels: u8,
    pub b_configured: bool,
}

/// Vertical ancillary (VANC) line and AFD configuration (`SDIOutput::ancillary` anonymous struct).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SdiAncillaryConfig {
    pub afd: u8,
    pub ar: u8,
    pub afd_line: u32,
    pub captions_line: u32,
}

impl Default for SdiAncillaryConfig {
    fn default() -> Self {
        Self {
            afd: 0,
            ar: 0,
            afd_line: 0,
            captions_line: DEFAULT_CAPTIONS_LINE,
        }
    }
}

/// Inherited stream-out options used to initialize `SDIOutput`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SdiOutputOptions {
    pub tenbits: bool,
    pub nosignal_delay: i32,
    pub channels: u8,
    pub afd: u8,
    pub ar: u8,
    pub afd_line: u32,
    pub captions_line: u32,
    pub audio_config: Option<String>,
}

impl Default for SdiOutputOptions {
    fn default() -> Self {
        Self {
            tenbits: false,
            nosignal_delay: 0,
            channels: 2,
            afd: 0,
            ar: 0,
            afd_line: 0,
            captions_line: DEFAULT_CAPTIONS_LINE,
            audio_config: None,
        }
    }
}

/// Type-safe representation of `sout_stream_query_e` queries passed to `SDIOutput::Control`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SdiControlQuery {
    WantsSubstreams,
    IsSynchronous,
    Other(i32),
}

/// Response returned by `SDIOutput::Control`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SdiControlReply {
    Bool(bool),
}

/// State container corresponding to all protected members of `sdi_sout::SDIOutput`.
pub struct SdiOutputState {
    pub video_stream: Option<Box<dyn SdiStream>>,
    pub audio_streams: Vec<Box<dyn SdiStream>>,
    pub captions_stream: Option<Box<dyn SdiStream>>,
    pub video_buffer: PictureStreamOutputBuffer,
    pub captions_buffer: BlockStreamOutputBuffer,
    pub audio_multiplex_channels: u8,
    pub audio_multiplex_config: Option<String>,
    pub program: i32,
    pub video: SdiVideoConfig,
    pub audio: SdiAudioConfig,
    pub ancillary: SdiAncillaryConfig,
}

impl SdiOutputState {
    /// Constructs `SdiOutputState` matching `SDIOutput::SDIOutput(sout_stream_t *)`.
    pub fn new(options: SdiOutputOptions) -> Self {
        Self {
            video_stream: None,
            audio_streams: Vec::new(),
            captions_stream: None,
            video_buffer: PictureStreamOutputBuffer::new(),
            captions_buffer: BlockStreamOutputBuffer::new(),
            audio_multiplex_channels: options.channels,
            audio_multiplex_config: options.audio_config,
            program: UNSET_PROGRAM,
            video: SdiVideoConfig {
                configured_fmt: EsFormat::new(EsCategory::Video, VlcFourcc::default()),
                tenbits: options.tenbits,
                nosignal_delay: options.nosignal_delay,
                pic_nosignal: None,
            },
            audio: SdiAudioConfig {
                i_channels: options.channels,
                b_configured: false,
            },
            ancillary: SdiAncillaryConfig {
                afd: options.afd,
                ar: options.ar,
                afd_line: options.afd_line,
                captions_line: options.captions_line,
            },
        }
    }

    /// Releases queued buffers and stream instances (`SDIOutput::~SDIOutput`).
    pub fn cleanup(&mut self) {
        self.video_buffer.flush_queued();
        self.captions_buffer.flush_queued();
        self.audio_streams.clear();
        self.captions_stream = None;
        self.video_stream = None;
        self.video.pic_nosignal = None;
        self.video.configured_fmt = EsFormat::new(EsCategory::Video, VlcFourcc::default());
    }

    /// Creates and initializes a stream for `id` and `fmt` (`SDIOutput::createStream`).
    pub fn create_stream(
        &self,
        id: StreamId,
        fmt: &EsFormat,
        decoded: bool,
    ) -> Option<Box<dyn SdiStream>> {
        let kind = if decoded {
            match fmt.cat {
                EsCategory::Video => Some(SdiStreamKind::VideoDecoded),
                EsCategory::Audio => Some(SdiStreamKind::AudioDecoded),
                _ => None,
            }
        } else {
            match fmt.cat {
                EsCategory::Audio => Some(SdiStreamKind::AudioCompressed),
                EsCategory::Spu => Some(SdiStreamKind::Captions),
                _ => None,
            }
        }?;

        let mut stream = ManagedSdiStream::new(id, kind);
        if stream.init(fmt) {
            Some(Box::new(stream))
        } else {
            None
        }
    }

    /// Checks whether all active streams (with mandatory video) have reached playback time `t`
    /// (`SDIOutput::ReachedPlaybackTime`).
    pub fn reached_playback_time(&self, t: VlcTick) -> bool {
        if let Some(captions) = &self.captions_stream {
            if !captions.reached_playback_time(t) {
                return false;
            }
        }

        for audio in &self.audio_streams {
            if !audio.reached_playback_time(t) {
                return false;
            }
        }

        match &self.video_stream {
            Some(video) => video.reached_playback_time(t),
            None => false,
        }
    }

    /// Handles stream-out control queries (`SDIOutput::Control`).
    pub fn control(&self, query: SdiControlQuery) -> VlcResult<SdiControlReply> {
        match query {
            SdiControlQuery::WantsSubstreams | SdiControlQuery::IsSynchronous => {
                Ok(SdiControlReply::Bool(true))
            }
            SdiControlQuery::Other(code) => Err(VlcError::Generic(format!(
                "unsupported SDI sout control query: {code}"
            ))),
        }
    }

    /// Finds a mutable stream reference by its `StreamId`.
    pub fn find_stream_mut(&mut self, id: StreamId) -> Option<&mut dyn SdiStream> {
        if let Some(video) = self.video_stream.as_mut() {
            if video.id() == id {
                return Some(video.as_mut());
            }
        }
        if let Some(captions) = self.captions_stream.as_mut() {
            if captions.id() == id {
                return Some(captions.as_mut());
            }
        }
        for audio in &mut self.audio_streams {
            if audio.id() == id {
                return Some(audio.as_mut());
            }
        }
        None
    }
}

/// Abstract hardware/backend hooks corresponding to the pure virtual methods of `sdi_sout::SDIOutput`.
pub trait SdiOutputBackend {
    fn open(&mut self, state: &mut SdiOutputState) -> VlcResult<()>;
    fn process(&mut self, state: &mut SdiOutputState) -> VlcResult<()>;
    fn configure_video(&mut self, state: &mut SdiOutputState, fmt: &VideoFormat) -> VlcResult<()>;
    fn configure_audio(&mut self, state: &mut SdiOutputState, fmt: &AudioFormat) -> VlcResult<()>;

    /// Optional override for whether an audio stream should be decoded or passed compressed.
    fn decode_audio(&self, _id: StreamId, _fmt: &EsFormat) -> bool {
        true
    }
}

/// Complete `sdi_sout::SDIOutput` controller pairing `SdiOutputState` with a concrete `SdiOutputBackend`.
pub struct SdiOutput<B: SdiOutputBackend> {
    pub state: SdiOutputState,
    pub backend: B,
}

impl<B: SdiOutputBackend> SdiOutput<B> {
    /// Creates a new `SdiOutput` with the supplied options and backend.
    pub fn new(options: SdiOutputOptions, backend: B) -> Self {
        Self {
            state: SdiOutputState::new(options),
            backend,
        }
    }

    /// Opens the SDI output backend (`SDIOutput::Open`).
    pub fn open(&mut self) -> VlcResult<()> {
        self.backend.open(&mut self.state)
    }

    /// Advances SDI output processing (`SDIOutput::Process`).
    pub fn process(&mut self) -> VlcResult<()> {
        self.backend.process(&mut self.state)
    }

    /// Adds an elementary stream to the SDI output (`SDIOutput::Add`).
    pub fn add(&mut self, fmt: &EsFormat) -> Option<StreamId> {
        let id = StreamId::new(fmt.id);

        if self.state.program >= 0 && fmt.group != self.state.program {
            return None;
        }

        let mut added: Option<StreamId> = None;

        if fmt.cat == EsCategory::Video && self.state.video_stream.is_none() {
            if self
                .backend
                .configure_video(&mut self.state, &fmt.video)
                .is_ok()
            {
                if let Some(mut stream) = self.state.create_stream(id, fmt, true) {
                    stream.set_output_format(&self.state.video.configured_fmt);
                    added = Some(stream.id());
                    self.state.video_stream = Some(stream);
                }
            }
        } else if fmt.cat == EsCategory::Audio && self.state.audio.i_channels > 0 {
            let configured = self.state.audio.b_configured
                || self
                    .backend
                    .configure_audio(&mut self.state, &fmt.audio)
                    .is_ok();
            if configured {
                let decode = self.backend.decode_audio(id, fmt);
                if let Some(stream) = self.state.create_stream(id, fmt, decode) {
                    added = Some(stream.id());
                    self.state.audio_streams.push(stream);
                }
            }
        } else if fmt.cat == EsCategory::Spu && self.state.captions_stream.is_none() {
            if let Some(stream) = self.state.create_stream(id, fmt, false) {
                added = Some(stream.id());
                self.state.captions_stream = Some(stream);
            }
        }

        if self.state.program == UNSET_PROGRAM && added.is_some() {
            self.state.program = fmt.group;
        }

        added
    }

    /// Sends a media frame to the specified stream and invokes `process` (`SDIOutput::Send`).
    pub fn send(&mut self, id: StreamId, frame: VlcFrame) -> VlcResult<()> {
        let res = match self.state.find_stream_mut(id) {
            Some(stream) => stream.send(frame),
            None => return Err(VlcError::NotFound(format!("{id}"))),
        };
        self.backend.process(&mut self.state)?;
        res
    }

    /// Drains the specified stream and invokes `process` (`SDIOutput::Del`).
    pub fn del(&mut self, id: StreamId) -> VlcResult<()> {
        if let Some(stream) = self.state.find_stream_mut(id) {
            stream.drain();
        }
        self.backend.process(&mut self.state)
    }

    /// Handles stream-out control queries (`SDIOutput::Control`).
    pub fn control(&self, query: SdiControlQuery) -> VlcResult<SdiControlReply> {
        self.state.control(query)
    }

    /// Checks whether all streams have reached playback time `t` (`SDIOutput::ReachedPlaybackTime`).
    pub fn reached_playback_time(&self, t: VlcTick) -> bool {
        self.state.reached_playback_time(t)
    }
}

impl<B: SdiOutputBackend> Drop for SdiOutput<B> {
    fn drop(&mut self) {
        self.state.cleanup();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockBackend {
        opened: bool,
        process_calls: usize,
        video_configured: bool,
        audio_configured: bool,
    }

    impl SdiOutputBackend for MockBackend {
        fn open(&mut self, _state: &mut SdiOutputState) -> VlcResult<()> {
            self.opened = true;
            Ok(())
        }

        fn process(&mut self, _state: &mut SdiOutputState) -> VlcResult<()> {
            self.process_calls += 1;
            Ok(())
        }

        fn configure_video(
            &mut self,
            state: &mut SdiOutputState,
            fmt: &VideoFormat,
        ) -> VlcResult<()> {
            self.video_configured = true;
            state.video.configured_fmt = EsFormat {
                cat: EsCategory::Video,
                codec: VlcFourcc::from_bytes(*b"UYVY"),
                id: 0,
                group: 0,
                video: fmt.clone(),
                audio: AudioFormat::default(),
            };
            Ok(())
        }

        fn configure_audio(
            &mut self,
            state: &mut SdiOutputState,
            _fmt: &AudioFormat,
        ) -> VlcResult<()> {
            self.audio_configured = true;
            state.audio.b_configured = true;
            Ok(())
        }
    }

    #[test]
    fn default_state_matches_upstream_constructor() {
        let state = SdiOutputState::new(SdiOutputOptions {
            tenbits: true,
            nosignal_delay: 5,
            channels: 8,
            afd: 9,
            ar: 1,
            afd_line: 11,
            captions_line: DEFAULT_CAPTIONS_LINE,
            audio_config: Some("1,2".to_string()),
        });

        assert_eq!(state.program, UNSET_PROGRAM);
        assert_eq!(state.ancillary.captions_line, 15);
        assert_eq!(state.ancillary.afd, 9);
        assert_eq!(state.ancillary.ar, 1);
        assert_eq!(state.ancillary.afd_line, 11);
        assert!(state.video.tenbits);
        assert_eq!(state.video.nosignal_delay, 5);
        assert_eq!(state.audio.i_channels, 8);
        assert!(!state.audio.b_configured);
        assert!(state.video_stream.is_none());
        assert!(state.captions_stream.is_none());
        assert!(state.audio_streams.is_empty());
    }

    #[test]
    fn control_handles_synchronous_and_substreams_queries() {
        let state = SdiOutputState::new(SdiOutputOptions::default());
        assert_eq!(
            state.control(SdiControlQuery::WantsSubstreams),
            Ok(SdiControlReply::Bool(true))
        );
        assert_eq!(
            state.control(SdiControlQuery::IsSynchronous),
            Ok(SdiControlReply::Bool(true))
        );
        assert!(matches!(
            state.control(SdiControlQuery::Other(99)),
            Err(VlcError::Generic(_))
        ));
    }

    #[test]
    fn add_send_del_and_program_filtering() {
        let mut sdi = SdiOutput::new(SdiOutputOptions::default(), MockBackend::default());
        assert!(sdi.open().is_ok());
        assert!(sdi.backend.opened);

        let mut vfmt = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        vfmt.id = 10;
        vfmt.group = 100;
        vfmt.video.width = 1920;
        vfmt.video.height = 1080;

        let vid = sdi.add(&vfmt).expect("video stream should be added");
        assert_eq!(sdi.state.program, 100);
        assert!(sdi.backend.video_configured);

        let mut other_prog_audio = EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"s16l"));
        other_prog_audio.id = 11;
        other_prog_audio.group = 200;
        assert!(sdi.add(&other_prog_audio).is_none());

        let mut afmt = EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"s16l"));
        afmt.id = 12;
        afmt.group = 100;
        let aid = sdi.add(&afmt).expect("audio stream in same group should be added");
        assert!(sdi.backend.audio_configured);

        let mut frame = VlcFrame::new(vec![1, 2, 3, 4]);
        frame.pts = VLC_TICK_0 + vlc_tick_from_ms(40);
        assert!(sdi.send(vid, frame).is_ok());
        assert_eq!(sdi.backend.process_calls, 1);

        assert!(!sdi.reached_playback_time(VLC_TICK_0 + vlc_tick_from_ms(20)));

        let mut aframe = VlcFrame::new(vec![0; 16]);
        aframe.pts = VLC_TICK_0 + vlc_tick_from_ms(25);
        assert!(sdi.send(aid, aframe).is_ok());
        assert!(sdi.reached_playback_time(VLC_TICK_0 + vlc_tick_from_ms(20)));
        assert!(!sdi.reached_playback_time(VLC_TICK_0 + vlc_tick_from_ms(30)));

        assert!(sdi.del(aid).is_ok());
        assert_eq!(sdi.backend.process_calls, 3);
    }

    #[test]
    fn buffers_and_cleanup_reset_queued_state() {
        let mut sdi = SdiOutput::new(SdiOutputOptions::default(), MockBackend::default());
        let pic = SdiPicture::new(VideoFormat::default(), VLC_TICK_0 + vlc_tick_from_sec(1));
        sdi.state.video_buffer.enqueue(pic);
        assert_eq!(
            sdi.state.video_buffer.next_picture_time(),
            VLC_TICK_0 + vlc_tick_from_sec(1)
        );

        let frame = VlcFrame::new(vec![0xAA, 0xBB]);
        sdi.state.captions_buffer.enqueue(frame);
        assert_eq!(sdi.state.captions_buffer.len(), 1);

        sdi.state.cleanup();
        assert!(sdi.state.video_buffer.is_empty());
        assert!(sdi.state.captions_buffer.is_empty());
        assert_eq!(sdi.state.video_buffer.next_picture_time(), VLC_TICK_INVALID);

        sdi.state.captions_buffer.drain();
        assert!(sdi.state.captions_buffer.is_eos());
    }
}
