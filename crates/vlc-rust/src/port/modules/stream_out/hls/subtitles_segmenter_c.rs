//! Pure-Rust port of `videolan/vlc` `modules/stream_out/hls/subtitles_segmenter.c`
//! (with associated configuration definitions from `modules/stream_out/hls/hls.h`).
//!
//! Copyright (C) 2023-2024 VLC authors and VideoLAN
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

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Name registered on the owner `sout_mux_t` (`"hls-sub-segmenter"`).
pub const HLS_SUB_SEGMENTER_NAME: &str = "hls-sub-segmenter";

/// Name of the inner subtitle muxer instantiated per segment (`"webvtt"`).
pub const SPU_MUXER_NAME: &str = "webvtt";

/// WebVTT header payload written for empty subtitle segments (`"WEBVTT\n\n"`).
pub const WEBVTT_HEADER: &[u8] = b"WEBVTT\n\n";

/// Block/frame flag indicating a stream header (`BLOCK_FLAG_HEADER` in `vlc_frame.h`).
pub const BLOCK_FLAG_HEADER: u32 = 1 << 0;

/// Control query identifier for `MUX_CAN_ADD_STREAM_WHILE_MUXING`.
pub const MUX_CAN_ADD_STREAM_WHILE_MUXING: i32 = 0;

/// Playlist format variants from `enum hls_playlist_type` in `hls.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum HlsPlaylistType {
    #[default]
    Ts = 0,
    Mp4 = 1,
    WebVtt = 2,
}

/// String representations matching `HLS_PLAYLIST_TYPE_STRINGS` in `hls.h`.
pub const HLS_PLAYLIST_TYPE_STRINGS: [&str; 3] = ["ts", "fmp4", "webvtt"];

impl HlsPlaylistType {
    /// Parses a playlist type string matching `hls_playlist_type_FromString`.
    pub fn from_hls_str(s: &str) -> VlcResult<Self> {
        match s {
            "ts" => Ok(Self::Ts),
            "fmp4" => Ok(Self::Mp4),
            "webvtt" => Ok(Self::WebVtt),
            _ => Err(VlcError::NotFound(format!("unknown HLS playlist type: {s}"))),
        }
    }

    /// Returns the canonical string representation for this playlist type.
    pub const fn as_hls_str(self) -> &'static str {
        HLS_PLAYLIST_TYPE_STRINGS[self as usize]
    }
}

/// Convert kilobytes to bytes (`BYTES_FROM_KB` in `hls.h`).
pub const fn bytes_from_kb(kb: usize) -> usize {
    kb.saturating_mul(1000)
}

/// Convert bytes to kilobytes (`BYTES_TO_KB` in `hls.h`).
pub const fn bytes_to_kb(bytes: usize) -> usize {
    bytes / 1000
}

/// HLS output configuration (`struct hls_config` in `hls.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HlsConfig {
    pub base_url: Option<String>,
    pub outdir: Option<String>,
    pub max_segments: u32,
    pub pace: bool,
    pub segment_length: VlcTick,
    pub max_segment_length: VlcTick,
    pub max_memory: usize,
    pub preferred_type: HlsPlaylistType,
    pub legacy_codecs: bool,
}

impl Default for HlsConfig {
    fn default() -> Self {
        Self {
            base_url: None,
            outdir: None,
            max_segments: 0,
            pace: false,
            segment_length: vlc_tick_from_sec(4),
            max_segment_length: vlc_tick_from_sec(8),
            max_memory: 0,
            preferred_type: HlsPlaylistType::Ts,
            legacy_codecs: false,
        }
    }
}

impl HlsConfig {
    /// Returns `true` when in-memory segment storage is enabled (`hls_config_IsMemStorageEnabled`).
    pub fn is_mem_storage_enabled(&self) -> bool {
        self.outdir.is_none()
    }
}

/// Elementary stream descriptor passed to `sout_MuxAddStream` (`es_format_t` subset).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoutStreamFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub language: Option<String>,
}

impl Default for SoutStreamFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Spu,
            codec: VlcFourcc::from_bytes(*b"wvtt"),
            language: None,
        }
    }
}

/// Input stream queue attached to a `sout_mux_t` (`sout_input_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct SoutInput {
    pub fmt: SoutStreamFormat,
    pub fifo: VecDeque<VlcFrame>,
}

impl SoutInput {
    /// Creates a new mux input stream with an empty frame FIFO.
    pub fn new(fmt: SoutStreamFormat) -> Self {
        Self {
            fmt,
            fifo: VecDeque::new(),
        }
    }

    /// Enqueues a subtitle frame onto this input's FIFO.
    pub fn push_frame(&mut self, frame: VlcFrame) {
        self.fifo.push_back(frame);
    }
}

/// Control query passed to `hls_sub_segmenter_Control`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MuxControl {
    CanAddStreamWhileMuxing,
    Other(i32),
}

/// Control query reply from `hls_sub_segmenter_Control`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MuxControlReply {
    Bool(bool),
}

/// Output sink abstraction mirroring `sout_access_out_t`.
pub trait SoutAccessOut {
    /// Writes a block/frame to the access output (`sout_AccessOutWrite`).
    fn write(&mut self, block: VlcFrame) -> VlcResult<usize>;
}

/// Inner subtitle muxer abstraction mirroring `sout_mux_t` for `"webvtt"`.
pub trait SpuMuxer {
    /// Sets `b_waiting_stream` on the inner muxer.
    fn set_waiting_stream(&mut self, waiting: bool);

    /// Returns whether the inner muxer is currently waiting for streams.
    fn is_waiting_stream(&self) -> bool;

    /// Registers an elementary stream (`sout_MuxAddStream`).
    fn add_stream(&mut self, fmt: &SoutStreamFormat) -> VlcResult<usize>;

    /// Removes an elementary stream (`sout_MuxDeleteStream`).
    fn delete_stream(&mut self, stream_id: usize) -> VlcResult<()>;

    /// Sends a subtitle frame to the inner muxer (`sout_MuxSendBuffer`).
    fn send_buffer(&mut self, stream_id: usize, frame: VlcFrame) -> VlcResult<()>;

    /// Writes directly to the muxer's `p_access` (`sout_AccessOutWrite`).
    fn write_access_out(&mut self, block: VlcFrame) -> VlcResult<usize>;
}

/// Factory creating inner `SpuMuxer` instances (`sout_MuxNew`).
pub trait SpuMuxerFactory {
    type Muxer: SpuMuxer;

    /// Instantiates a new muxer for `mux_name` (e.g. `"webvtt"`).
    fn new_muxer(&mut self, mux_name: &str) -> VlcResult<Self::Muxer>;
}

/// In-memory `SoutAccessOut` implementation collecting emitted segment blocks.
#[derive(Debug, Clone, Default)]
pub struct BufferedAccessOut {
    pub blocks: Vec<VlcFrame>,
}

impl BufferedAccessOut {
    pub fn new() -> Self {
        Self::default()
    }
}

impl SoutAccessOut for BufferedAccessOut {
    fn write(&mut self, block: VlcFrame) -> VlcResult<usize> {
        let len = block.data.len();
        self.blocks.push(block);
        Ok(len)
    }
}

/// Default pure-Rust `"webvtt"` muxer instance writing to a shared `SoutAccessOut`.
#[derive(Debug)]
pub struct WebVttMuxer<A: SoutAccessOut> {
    access: Arc<Mutex<A>>,
    waiting_stream: bool,
    next_stream_id: usize,
    active_streams: Vec<(usize, SoutStreamFormat)>,
    segment_index: usize,
}

impl<A: SoutAccessOut> WebVttMuxer<A> {
    /// Creates a new WebVTT muxer instance attached to `access`.
    pub fn new(access: Arc<Mutex<A>>, segment_index: usize) -> Self {
        Self {
            access,
            waiting_stream: true,
            next_stream_id: 1,
            active_streams: Vec::new(),
            segment_index,
        }
    }

    /// Returns the 0-based segment index associated with this muxer instance.
    pub fn segment_index(&self) -> usize {
        self.segment_index
    }
}

impl<A: SoutAccessOut> SpuMuxer for WebVttMuxer<A> {
    fn set_waiting_stream(&mut self, waiting: bool) {
        self.waiting_stream = waiting;
    }

    fn is_waiting_stream(&self) -> bool {
        self.waiting_stream
    }

    fn add_stream(&mut self, fmt: &SoutStreamFormat) -> VlcResult<usize> {
        let id = self.next_stream_id;
        self.next_stream_id = self.next_stream_id.saturating_add(1);
        self.active_streams.push((id, fmt.clone()));
        Ok(id)
    }

    fn delete_stream(&mut self, stream_id: usize) -> VlcResult<()> {
        let pos = self
            .active_streams
            .iter()
            .position(|(id, _)| *id == stream_id)
            .ok_or_else(|| VlcError::NotFound(format!("stream {stream_id} not found")))?;
        self.active_streams.remove(pos);
        Ok(())
    }

    fn send_buffer(&mut self, stream_id: usize, frame: VlcFrame) -> VlcResult<()> {
        if !self.active_streams.iter().any(|(id, _)| *id == stream_id) {
            return Err(VlcError::NotFound(format!("stream {stream_id} not found")));
        }
        let mut guard = self
            .access
            .lock()
            .map_err(|_| VlcError::Generic("access output lock poisoned".to_string()))?;
        guard.write(frame)?;
        Ok(())
    }

    fn write_access_out(&mut self, block: VlcFrame) -> VlcResult<usize> {
        let mut guard = self
            .access
            .lock()
            .map_err(|_| VlcError::Generic("access output lock poisoned".to_string()))?;
        guard.write(block)
    }
}

/// Factory producing `WebVttMuxer` instances for `"webvtt"`.
#[derive(Debug)]
pub struct WebVttMuxerFactory<A: SoutAccessOut> {
    access: Arc<Mutex<A>>,
    created_count: usize,
}

impl<A: SoutAccessOut> WebVttMuxerFactory<A> {
    pub fn new(access: Arc<Mutex<A>>) -> Self {
        Self {
            access,
            created_count: 0,
        }
    }

    pub fn created_count(&self) -> usize {
        self.created_count
    }

    pub fn access(&self) -> &Arc<Mutex<A>> {
        &self.access
    }
}

impl<A: SoutAccessOut> SpuMuxerFactory for WebVttMuxerFactory<A> {
    type Muxer = WebVttMuxer<A>;

    fn new_muxer(&mut self, mux_name: &str) -> VlcResult<Self::Muxer> {
        if mux_name != SPU_MUXER_NAME {
            return Err(VlcError::Unsupported(format!(
                "unsupported subtitle muxer: {mux_name}"
            )));
        }
        let idx = self.created_count;
        self.created_count = self.created_count.saturating_add(1);
        Ok(WebVttMuxer::new(Arc::clone(&self.access), idx))
    }
}

/// Meta-muxer creating fixed-duration HLS subtitle segments (`struct hls_sub_segmenter`).
///
/// Handles subtitle frame splitting across segment boundaries, ephemeral SPU
/// duration inference and cutting, re-creation of the underlying `"webvtt"`
/// muxer per segment, and emission of empty `"WEBVTT\n\n"` segments when no
/// subtitle frames arrive within a segment window.
pub struct HlsSubSegmenter<F: SpuMuxerFactory> {
    pub mux_name: &'static str,
    pub add_stream_any_time: bool,
    pub waiting_stream: bool,
    pub add_stream_start: VlcTick,
    pub inputs: Vec<SoutInput>,

    factory: F,
    config: HlsConfig,
    spu_muxer: Option<F::Muxer>,
    spu_muxer_input: Option<usize>,
    segment_empty: bool,
    last_segment: VlcTick,
    last_stream_update: VlcTick,
}

impl<F: SpuMuxerFactory> HlsSubSegmenter<F> {
    /// Creates a new `HlsSubSegmenter` (`CreateSubtitleSegmenter`).
    pub fn new(factory: F, config: HlsConfig) -> Self {
        Self {
            mux_name: HLS_SUB_SEGMENTER_NAME,
            add_stream_any_time: false,
            waiting_stream: true,
            add_stream_start: VLC_TICK_INVALID,
            inputs: Vec::new(),
            factory,
            config,
            spu_muxer: None,
            spu_muxer_input: None,
            segment_empty: true,
            last_segment: VLC_TICK_0,
            last_stream_update: VLC_TICK_INVALID,
        }
    }

    pub fn config(&self) -> &HlsConfig {
        &self.config
    }

    pub fn factory(&self) -> &F {
        &self.factory
    }

    pub fn factory_mut(&mut self) -> &mut F {
        &mut self.factory
    }

    pub fn is_segment_empty(&self) -> bool {
        self.segment_empty
    }

    pub fn last_segment(&self) -> VlcTick {
        self.last_segment
    }

    pub fn last_stream_update(&self) -> VlcTick {
        self.last_stream_update
    }

    pub fn spu_muxer(&self) -> Option<&F::Muxer> {
        self.spu_muxer.as_ref()
    }

    /// Resets the inner `"webvtt"` muxer (`hls_sub_segmenter_ResetMuxer`).
    fn reset_muxer(&mut self, owner_fmt: &SoutStreamFormat) -> VlcResult<()> {
        if let (Some(muxer), Some(stream_id)) =
            (self.spu_muxer.as_mut(), self.spu_muxer_input.take())
        {
            muxer.delete_stream(stream_id)?;
        }
        self.spu_muxer = None;
        self.segment_empty = true;

        let mut muxer = self
            .factory
            .new_muxer(SPU_MUXER_NAME)
            .map_err(|e| VlcError::Generic(format!("failed to create {SPU_MUXER_NAME} muxer: {e}")))?;

        let stream_id = muxer.add_stream(owner_fmt)?;
        // Disable mux caching.
        muxer.set_waiting_stream(false);

        self.spu_muxer_input = Some(stream_id);
        self.spu_muxer = Some(muxer);
        Ok(())
    }

    /// Closes the current segment and resets the inner muxer (`hls_sub_segmenter_EndSegment`).
    fn end_segment(&mut self, owner_fmt: &SoutStreamFormat) -> VlcResult<()> {
        self.last_segment += self.config.segment_length;
        self.reset_muxer(owner_fmt)
    }

    /// Emits an empty WebVTT segment (`"WEBVTT\n\n"`) with `BLOCK_FLAG_HEADER`
    /// and advances the segment boundary (`hls_sub_segmenter_EndEmptySegment`).
    fn end_empty_segment(
        &mut self,
        owner_fmt: &SoutStreamFormat,
        len: VlcTick,
    ) -> VlcResult<()> {
        let muxer = self
            .spu_muxer
            .as_mut()
            .ok_or_else(|| VlcError::Generic("no active spu muxer".to_string()))?;

        let mut empty_segment = VlcFrame::new(WEBVTT_HEADER.to_vec());
        empty_segment.flags |= BLOCK_FLAG_HEADER;
        empty_segment.length = len;

        muxer
            .write_access_out(empty_segment)
            .map_err(|e| VlcError::Generic(format!("failed to write empty WebVTT segment: {e}")))?;

        self.end_segment(owner_fmt)
    }

    /// Forwards an SPU frame to the inner `"webvtt"` muxer (`hls_sub_segmenter_MuxSend`).
    fn mux_send(&mut self, spu: VlcFrame) -> VlcResult<()> {
        self.segment_empty = false;
        let muxer = self
            .spu_muxer
            .as_mut()
            .ok_or_else(|| VlcError::Generic("no active spu muxer".to_string()))?;
        let stream_id = self
            .spu_muxer_input
            .ok_or_else(|| VlcError::Generic("no active spu muxer stream".to_string()))?;
        muxer.send_buffer(stream_id, spu)
    }

    /// Adds an input stream and initializes the inner muxer (`hls_sub_segmenter_Add`).
    pub fn add_stream(&mut self, input: SoutInput) -> VlcResult<()> {
        let fmt = input.fmt.clone();
        self.inputs.push(input);
        self.reset_muxer(&fmt)
    }

    /// Removes an input stream, draining any trailing ephemeral SPU or empty segment
    /// (`hls_sub_segmenter_Del`).
    pub fn del_stream(&mut self, index: usize) -> VlcResult<()> {
        if index >= self.inputs.len() {
            return Err(VlcError::InvalidArg(format!(
                "input index {index} out of bounds"
            )));
        }
        let mut input = self.inputs.remove(index);
        let mut drain_result = Ok(());

        if self.last_segment != self.last_stream_update {
            let seglen = self.last_stream_update - self.last_segment;

            if let Some(mut ephemeral) = input.fifo.pop_front() {
                // Drain the last ephemeral SPU.
                assert_eq!(ephemeral.length, VLC_TICK_INVALID);
                ephemeral.length = seglen;
                drain_result = self.mux_send(ephemeral);
            } else if self.segment_empty {
                // Drain an empty last segment.
                drain_result = self.end_empty_segment(&input.fmt, seglen);
            }
        }

        if let (Some(muxer), Some(stream_id)) =
            (self.spu_muxer.as_mut(), self.spu_muxer_input.take())
        {
            let del_res = muxer.delete_stream(stream_id);
            if drain_result.is_ok() {
                drain_result = del_res;
            }
        }
        self.spu_muxer = None;

        drain_result
    }

    /// Splits a `length` slice off an ephemeral SPU frame and advances its PTS
    /// (`hls_sub_segmenter_CutEphemeral`).
    pub fn cut_ephemeral(ephemeral: &mut VlcFrame, length: VlcTick) -> VlcFrame {
        let mut cut = ephemeral.clone();
        cut.length = length;
        ephemeral.pts += cut.length;
        cut
    }

    /// Notifies the segmenter of PCR / stream time progress (`hls_sub_segmenter_SignalStreamUpdate`).
    ///
    /// Should be called at frequent PCR intervals. Creates empty segments when no data
    /// is sent to the muxer for a duration greater than or equal to `segment_length`,
    /// or slices queued ephemeral SPUs at segment boundaries.
    pub fn signal_stream_update(&mut self, stream_time: VlcTick) -> VlcResult<()> {
        if self.inputs.is_empty() {
            return Ok(());
        }

        self.last_stream_update = stream_time;
        if stream_time - self.last_segment < self.config.segment_length {
            return Ok(());
        }

        let owner_fmt = self.inputs[0].fmt.clone();
        let cut_frame = if let Some(ephemeral) = self.inputs[0].fifo.front_mut() {
            // The segmenter should only keep ephemeral SPUs in queue.
            assert_eq!(ephemeral.length, VLC_TICK_INVALID);

            let eph_len = (self.last_segment + self.config.segment_length) - ephemeral.pts;
            Some(Self::cut_ephemeral(ephemeral, eph_len))
        } else {
            None
        };

        if let Some(cut) = cut_frame {
            self.mux_send(cut)?;
        }

        if !self.segment_empty {
            return self.end_segment(&owner_fmt);
        }

        self.end_empty_segment(&owner_fmt, self.config.segment_length)
    }

    /// Processes a single subtitle frame, splitting it if it spans segment boundaries
    /// (`hls_sub_segmenter_ProcessSingleFrame`).
    fn process_single_frame(
        &mut self,
        owner_fmt: &SoutStreamFormat,
        mut spu: VlcFrame,
    ) -> VlcResult<()> {
        let seglen = self.config.segment_length;
        if spu.pts >= self.last_segment + seglen {
            self.end_segment(owner_fmt)?;
        }

        // If the subtitle overlaps between segments, we have to split it.
        while spu.pts + spu.length > self.last_segment + seglen {
            let mut capped_spu = spu.clone();

            // Extra time not fitting in the current segment.
            let extra_time =
                (spu.pts - VLC_TICK_0 + spu.length) - self.last_segment - seglen;

            // Shorten the copy length so it fits the current segment.
            capped_spu.length -= extra_time;

            if spu.dts != VLC_TICK_INVALID {
                spu.dts += capped_spu.length;
            }
            spu.pts += capped_spu.length;
            spu.length = extra_time;

            self.mux_send(capped_spu)?;
            self.end_segment(owner_fmt)?;
        }

        self.mux_send(spu)
    }

    /// Drains and muxes queued subtitle frames (`hls_sub_segmenter_Process`).
    pub fn process(&mut self) -> VlcResult<()> {
        if self.inputs.is_empty() {
            return Ok(());
        }

        let owner_fmt = self.inputs[0].fmt.clone();
        let mut chain: VecDeque<VlcFrame> = self.inputs[0].fifo.drain(..).collect();

        while let Some(mut frame) = chain.pop_front() {
            if frame.length == VLC_TICK_INVALID {
                // Ephemeral SPUs length depends on the next SPUs timestamps.
                if let Some(next_frame) = chain.front() {
                    frame.length = next_frame.pts - frame.pts;
                } else {
                    self.inputs[0].fifo.push_back(frame);
                    break;
                }
            }

            self.process_single_frame(&owner_fmt, frame)?;
        }

        Ok(())
    }

    /// Handles muxer control queries (`hls_sub_segmenter_Control`).
    pub fn control(&self, query: MuxControl) -> VlcResult<MuxControlReply> {
        match query {
            MuxControl::CanAddStreamWhileMuxing => Ok(MuxControlReply::Bool(false)),
            MuxControl::Other(q) => Err(VlcError::Unsupported(format!(
                "unsupported mux control query: {q}"
            ))),
        }
    }
}

/// Creates a subtitle segmenter (`CreateSubtitleSegmenter`).
pub fn create_subtitle_segmenter<F: SpuMuxerFactory>(
    factory: F,
    config: HlsConfig,
) -> HlsSubSegmenter<F> {
    HlsSubSegmenter::new(factory, config)
}

/// Convenience helper creating a subtitle segmenter backed by a `BufferedAccessOut`.
pub fn create_buffered_subtitle_segmenter(
    config: HlsConfig,
) -> (
    HlsSubSegmenter<WebVttMuxerFactory<BufferedAccessOut>>,
    Arc<Mutex<BufferedAccessOut>>,
) {
    let access = Arc::new(Mutex::new(BufferedAccessOut::new()));
    let factory = WebVttMuxerFactory::new(Arc::clone(&access));
    let segmenter = create_subtitle_segmenter(factory, config);
    (segmenter, access)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_and_playlist_helpers_match_upstream() {
        assert_eq!(HlsPlaylistType::from_hls_str("ts"), Ok(HlsPlaylistType::Ts));
        assert_eq!(HlsPlaylistType::from_hls_str("fmp4"), Ok(HlsPlaylistType::Mp4));
        assert_eq!(
            HlsPlaylistType::from_hls_str("webvtt"),
            Ok(HlsPlaylistType::WebVtt)
        );
        assert!(HlsPlaylistType::from_hls_str("invalid").is_err());

        assert_eq!(bytes_from_kb(4), 4000);
        assert_eq!(bytes_to_kb(4500), 4);

        let mut cfg = HlsConfig::default();
        assert!(cfg.is_mem_storage_enabled());
        cfg.outdir = Some("/tmp/hls".to_string());
        assert!(!cfg.is_mem_storage_enabled());
    }

    #[test]
    fn empty_segments_and_control_query() {
        let cfg = HlsConfig {
            segment_length: vlc_tick_from_sec(4),
            ..Default::default()
        };
        let (mut seg, access) = create_buffered_subtitle_segmenter(cfg);

        assert_eq!(seg.mux_name, HLS_SUB_SEGMENTER_NAME);
        assert!(!seg.add_stream_any_time);
        assert!(seg.waiting_stream);
        assert_eq!(
            seg.control(MuxControl::CanAddStreamWhileMuxing),
            Ok(MuxControlReply::Bool(false))
        );
        assert!(matches!(
            seg.control(MuxControl::Other(99)),
            Err(VlcError::Unsupported(_))
        ));

        seg.add_stream(SoutInput::new(SoutStreamFormat::default()))
            .unwrap();
        assert!(!seg.spu_muxer().unwrap().is_waiting_stream());

        // Below segment length: no empty segment emitted yet.
        seg.signal_stream_update(VLC_TICK_0 + vlc_tick_from_sec(3))
            .unwrap();
        assert!(access.lock().unwrap().blocks.is_empty());

        // Reaching segment_length emits WEBVTT header block and advances segment.
        seg.signal_stream_update(VLC_TICK_0 + vlc_tick_from_sec(4))
            .unwrap();
        {
            let guard = access.lock().unwrap();
            assert_eq!(guard.blocks.len(), 1);
            assert_eq!(guard.blocks[0].data, WEBVTT_HEADER);
            assert_ne!(guard.blocks[0].flags & BLOCK_FLAG_HEADER, 0);
            assert_eq!(guard.blocks[0].length, vlc_tick_from_sec(4));
        }
        assert_eq!(seg.last_segment(), VLC_TICK_0 + vlc_tick_from_sec(4));
        assert_eq!(seg.factory().created_count(), 2);
    }

    #[test]
    fn frame_splitting_across_segment_boundary() {
        let cfg = HlsConfig {
            segment_length: vlc_tick_from_sec(4),
            ..Default::default()
        };
        let (mut seg, access) = create_buffered_subtitle_segmenter(cfg);
        seg.add_stream(SoutInput::new(SoutStreamFormat::default()))
            .unwrap();

        let mut spu = VlcFrame::new(b"cue-spanning".to_vec());
        spu.pts = VLC_TICK_0 + vlc_tick_from_sec(2);
        spu.dts = VLC_TICK_0 + vlc_tick_from_sec(2);
        spu.length = vlc_tick_from_sec(5); // ends at 7s -> splits at 4s boundary into 2s + 3s

        seg.inputs[0].push_frame(spu);
        seg.process().unwrap();

        let guard = access.lock().unwrap();
        assert_eq!(guard.blocks.len(), 2);
        assert_eq!(guard.blocks[0].pts, VLC_TICK_0 + vlc_tick_from_sec(2));
        // Upstream formula: extra_time = (pts - VLC_TICK_0 + length) - last_segment - seglen
        assert_eq!(guard.blocks[0].length, vlc_tick_from_sec(2) + VLC_TICK_0);
        assert_eq!(guard.blocks[1].pts, VLC_TICK_0 * 2 + vlc_tick_from_sec(4));
        assert_eq!(guard.blocks[1].dts, VLC_TICK_0 * 2 + vlc_tick_from_sec(4));
        assert_eq!(guard.blocks[1].length, vlc_tick_from_sec(3) - VLC_TICK_0);
        assert_eq!(
            guard.blocks[0].length + guard.blocks[1].length,
            vlc_tick_from_sec(5)
        );
        assert_eq!(seg.last_segment(), VLC_TICK_0 + vlc_tick_from_sec(4));
        assert!(!seg.is_segment_empty());
    }

    #[test]
    fn ephemeral_duration_inferred_from_next_frame() {
        let cfg = HlsConfig {
            segment_length: vlc_tick_from_sec(4),
            ..Default::default()
        };
        let (mut seg, access) = create_buffered_subtitle_segmenter(cfg);
        seg.add_stream(SoutInput::new(SoutStreamFormat::default()))
            .unwrap();

        let mut eph1 = VlcFrame::new(b"first".to_vec());
        eph1.pts = VLC_TICK_0;
        eph1.length = VLC_TICK_INVALID;

        let mut cue2 = VlcFrame::new(b"second".to_vec());
        cue2.pts = VLC_TICK_0 + vlc_tick_from_sec(1);
        cue2.length = vlc_tick_from_sec(2);

        seg.inputs[0].push_frame(eph1);
        seg.inputs[0].push_frame(cue2);
        seg.process().unwrap();

        assert!(seg.inputs[0].fifo.is_empty());
        let guard = access.lock().unwrap();
        assert_eq!(guard.blocks.len(), 2);
        assert_eq!(guard.blocks[0].data, b"first");
        assert_eq!(guard.blocks[0].length, vlc_tick_from_sec(1));
        assert_eq!(guard.blocks[1].data, b"second");
        assert_eq!(guard.blocks[1].length, vlc_tick_from_sec(2));
    }

    #[test]
    fn ephemeral_spu_cutting_and_del_drain() {
        let cfg = HlsConfig {
            segment_length: vlc_tick_from_sec(4),
            ..Default::default()
        };
        let (mut seg, access) = create_buffered_subtitle_segmenter(cfg);
        seg.add_stream(SoutInput::new(SoutStreamFormat::default()))
            .unwrap();

        let mut eph = VlcFrame::new(b"ephemeral".to_vec());
        eph.pts = VLC_TICK_0;
        eph.length = VLC_TICK_INVALID;

        seg.inputs[0].push_frame(eph);
        seg.process().unwrap();

        // Remains queued in FIFO because length is VLC_TICK_INVALID with no successor.
        assert_eq!(seg.inputs[0].fifo.len(), 1);
        assert!(access.lock().unwrap().blocks.is_empty());

        // Advancing PCR to 4s cuts a 4s piece and shifts remaining ephemeral PTS to 4s.
        seg.signal_stream_update(VLC_TICK_0 + vlc_tick_from_sec(4))
            .unwrap();
        assert_eq!(seg.inputs[0].fifo.len(), 1);
        assert_eq!(
            seg.inputs[0].fifo.front().unwrap().pts,
            VLC_TICK_0 + vlc_tick_from_sec(4)
        );
        assert_eq!(
            seg.inputs[0].fifo.front().unwrap().length,
            VLC_TICK_INVALID
        );

        // Stream update at 6s followed by del_stream drains the remaining 2s ephemeral SPU.
        seg.signal_stream_update(VLC_TICK_0 + vlc_tick_from_sec(6))
            .unwrap();
        seg.del_stream(0).unwrap();

        let guard = access.lock().unwrap();
        assert_eq!(guard.blocks.len(), 2);
        assert_eq!(guard.blocks[0].pts, VLC_TICK_0);
        assert_eq!(guard.blocks[0].length, vlc_tick_from_sec(4));
        assert_eq!(guard.blocks[1].pts, VLC_TICK_0 + vlc_tick_from_sec(4));
        assert_eq!(guard.blocks[1].length, vlc_tick_from_sec(2));
        assert!(seg.spu_muxer().is_none());
    }
}
