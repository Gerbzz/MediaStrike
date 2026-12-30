//! Pure-Rust port of `videolan/vlc` `modules/misc/stats.c` (stats plugin for VLC).
//!
//! Upstream source: `modules/misc/stats.c` (~271 LOC)
//! License: GPL-2.0-or-later (compatible with VideoLAN upstream provenance:
//! Copyright (C) 2000-2008 the VideoLAN team;
//! Authors: Samuel Hocevar <sam@zoy.org>, Pierre d'Herbemont <pdherbemont@videolan.org>).
//!
//! The `stats` module provides paired diagnostic/benchmarking components:
//! - Video/Audio/SPU stats decoder (`OpenDecoder` / `DecodeBlock`)
//! - Video/Audio stats encoders (`OpenVideoEncoder` / `EncodeVideo`, `OpenAudioEncoder` / `EncodeAudio`)
//! - Stats demuxer (`OpenDemux` / `Demux` / `DemuxControl` / `CloseDemux`)
//!
//! The encoder stamps each `0x500`-byte (`K_BUFFER_SIZE`) packet with the current
//! monotonic tick; the demuxer and decoder inspect that timestamp to measure
//! end-to-end pipeline latency in milliseconds.

use std::sync::OnceLock;
use std::time::Instant;

use crate::prelude::*;

/// Fixed buffer/packet size used by the VLC stats encoder, demuxer, and decoder (`0x500` = 1280 bytes).
pub const K_BUFFER_SIZE: usize = 0x500;

/// FourCC for I420 planar YUV video output (`VLC_CODEC_I420`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");

/// FourCC for the stats elementary stream (`VLC_FOURCC('s', 't', 'a', 't')`).
pub const STATS_FOURCC: VlcFourcc = VlcFourcc::from_bytes(*b"stat");

/// Default decoder output width in pixels.
pub const STATS_DECODER_WIDTH: u32 = 100;

/// Default decoder output height in pixels.
pub const STATS_DECODER_HEIGHT: u32 = 100;

/// Default demuxer video width in pixels.
pub const STATS_DEMUX_WIDTH: u32 = 720;

/// Default demuxer video height in pixels.
pub const STATS_DEMUX_HEIGHT: u32 = 480;

/// Byte length of an encoded `VlcTick` timestamp payload.
const TICK_BYTES: usize = std::mem::size_of::<VlcTick>();

static MONOTONIC_EPOCH: OnceLock<Instant> = OnceLock::new();

/// Returns the current monotonic VLC tick (`vlc_tick_now()`), guaranteed `>= VLC_TICK_0`.
pub fn vlc_tick_now() -> VlcTick {
    let epoch = MONOTONIC_EPOCH.get_or_init(Instant::now);
    let elapsed_us = epoch.elapsed().as_micros();
    let clamped = elapsed_us.min((i64::MAX - VLC_TICK_0) as u128) as i64;
    VLC_TICK_0 + clamped
}

/// Decodes a native-endian `VlcTick` from the head of a byte slice.
fn read_tick_from_slice(buf: &[u8]) -> Option<VlcTick> {
    let bytes: [u8; TICK_BYTES] = buf.get(..TICK_BYTES)?.try_into().ok()?;
    Some(VlcTick::from_ne_bytes(bytes))
}

/// Encodes a native-endian `VlcTick` into the head of a mutable byte slice.
fn write_tick_to_slice(buf: &mut [u8], tick: VlcTick) -> bool {
    if let Some(dst) = buf.get_mut(..TICK_BYTES) {
        dst.copy_from_slice(&tick.to_ne_bytes());
        true
    } else {
        false
    }
}

/// Video format description matching the fields configured in `stats.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatsVideoFormat {
    pub width: u32,
    pub height: u32,
    pub sar: VlcRational,
}

impl Default for StatsVideoFormat {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            sar: VlcRational::new(1, 1),
        }
    }
}

/// Elementary stream format (`es_format_t`) subset used by `stats.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatsEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub video: StatsVideoFormat,
}

impl StatsEsFormat {
    /// Mirrors `es_format_Init(p_fmt, i_cat, i_codec)`.
    pub fn init(category: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            category,
            codec,
            video: StatsVideoFormat::default(),
        }
    }
}

/// Minimal planar picture representation (`picture_t`) used by the stats decoder/encoder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatsPicture {
    pub format: StatsEsFormat,
    pub date: VlcTick,
    /// Plane buffers; plane 0 holds the Y/luma pixels where `stats.c` embeds the `VlcTick`.
    pub planes: Vec<Vec<u8>>,
}

impl StatsPicture {
    /// Allocates an I420 picture matching `fmt_out` (`100x100` by default).
    pub fn new_i420(width: u32, height: u32, sar: VlcRational) -> Self {
        let y_len = (width as usize).saturating_mul(height as usize);
        let uv_w = (width as usize).div_ceil(2);
        let uv_h = (height as usize).div_ceil(2);
        let uv_len = uv_w.saturating_mul(uv_h);
        let mut format = StatsEsFormat::init(EsCategory::Video, VLC_CODEC_I420);
        format.video = StatsVideoFormat { width, height, sar };
        Self {
            format,
            date: VLC_TICK_INVALID,
            planes: vec![vec![0u8; y_len], vec![0u8; uv_len], vec![0u8; uv_len]],
        }
    }

    /// Reads back the `VlcTick` embedded at the start of plane 0 (`p_pic->p->p_pixels`).
    pub fn embedded_tick(&self) -> Option<VlcTick> {
        let plane0 = self.planes.first()?;
        read_tick_from_slice(plane0)
    }
}

/// High-precision rational timestamp accumulator mirroring VLC's `date_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatsDate {
    date: VlcTick,
    divider_num: u32,
    divider_den: u32,
    remainder: u64,
}

impl StatsDate {
    /// Mirrors `date_Init(p_date, i_divider_n, i_divider_d)`.
    pub fn new(divider_num: u32, divider_den: u32) -> VlcResult<Self> {
        if divider_num == 0 || divider_den == 0 {
            return Err(VlcError::InvalidArg(
                "date divider numerator and denominator must be non-zero".into(),
            ));
        }
        Ok(Self {
            date: VLC_TICK_INVALID,
            divider_num,
            divider_den,
            remainder: 0,
        })
    }

    /// Mirrors `date_Set(p_date, i_new_date)`.
    pub fn set(&mut self, new_date: VlcTick) {
        self.date = new_date;
        self.remainder = 0;
    }

    /// Returns the current timestamp (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Mirrors `date_Increment(p_date, i_nb_samples)` and returns the updated timestamp.
    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        let num = self.divider_num as i128;
        let den = self.divider_den as i128;
        let dividend = (nb_samples as i128) * (CLOCK_FREQ as i128) * den + (self.remainder as i128);
        let delta = dividend / num;
        self.remainder = (dividend % num) as u64;
        self.date = self.date.saturating_add(delta as VlcTick);
        self.date
    }
}

/// Diagnostic trace entry produced in place of `msg_Dbg`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatsLogEntry {
    pub message: String,
    pub tick: Option<VlcTick>,
    pub offset_ms: Option<i64>,
}

/// Stats decoder (`OpenDecoder` / `DecodeBlock`).
///
/// Registered in upstream `stats.c` for `"video decoder"`, `"audio decoder"`,
/// and `"spu decoder"` capabilities with shortcut `"stats"`.
#[derive(Debug, Clone)]
pub struct StatsDecoder {
    pub fmt_out: StatsEsFormat,
    pub capability: EsCategory,
    pub logs: Vec<StatsLogEntry>,
    pub packets_decoded: u64,
    pub stats_packets: u64,
    pub non_stats_packets: u64,
}

impl StatsDecoder {
    /// Mirrors `OpenDecoder`.
    pub fn open(capability: EsCategory) -> Self {
        let mut fmt_out = StatsEsFormat::init(EsCategory::Video, VLC_CODEC_I420);
        fmt_out.video = StatsVideoFormat {
            width: STATS_DECODER_WIDTH,
            height: STATS_DECODER_HEIGHT,
            sar: VlcRational::new(1, 1),
        };
        Self {
            fmt_out,
            capability,
            logs: vec![StatsLogEntry {
                message: "opening stats decoder".into(),
                tick: None,
                offset_ms: None,
            }],
            packets_decoded: 0,
            stats_packets: 0,
            non_stats_packets: 0,
        }
    }

    /// Mirrors `DecodeBlock(p_dec, p_block)` using the system monotonic clock.
    pub fn decode_block(&mut self, block: Option<VlcFrame>) -> VlcResult<Option<StatsPicture>> {
        self.decode_block_at(block, vlc_tick_now())
    }

    /// Deterministic variant of `DecodeBlock` taking an explicit current `now` tick.
    pub fn decode_block_at(
        &mut self,
        block: Option<VlcFrame>,
        now: VlcTick,
    ) -> VlcResult<Option<StatsPicture>> {
        let Some(block) = block else {
            // No drain (`if (p_block == NULL) return VLCDEC_SUCCESS;`).
            return Ok(None);
        };

        let mut pic = StatsPicture::new_i420(
            self.fmt_out.video.width,
            self.fmt_out.video.height,
            self.fmt_out.video.sar,
        );

        let tick = if block.data.len() == K_BUFFER_SIZE {
            let parsed = read_tick_from_slice(&block.data).ok_or_else(|| {
                VlcError::Generic("stats packet smaller than tick size".into())
            })?;
            let tick_ms = ms_from_vlc_tick(parsed);
            let offset_ms = ms_from_vlc_tick(now.saturating_sub(parsed));
            self.logs.push(StatsLogEntry {
                message: format!("got {tick_ms} ms"),
                tick: Some(parsed),
                offset_ms: None,
            });
            self.logs.push(StatsLogEntry {
                message: format!("got {offset_ms} ms offset"),
                tick: Some(parsed),
                offset_ms: Some(offset_ms),
            });
            self.stats_packets += 1;
            parsed
        } else {
            self.logs.push(StatsLogEntry {
                message: "got a packet not from stats demuxer".into(),
                tick: Some(now),
                offset_ms: None,
            });
            self.non_stats_packets += 1;
            now
        };

        if let Some(y_plane) = pic.planes.first_mut() {
            if !write_tick_to_slice(y_plane, tick) {
                return Err(VlcError::Generic(
                    "output picture plane too small for tick".into(),
                ));
            }
        }

        pic.date = if block.pts != VLC_TICK_INVALID {
            block.pts
        } else {
            block.dts
        };

        self.packets_decoded += 1;
        Ok(Some(pic))
    }
}

/// Video/audio encoder kind matching `OpenVideoEncoder` and `OpenAudioEncoder`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatsEncoderKind {
    Video,
    Audio,
}

/// Stats encoder (`OpenVideoEncoder` / `OpenAudioEncoder` / `EncodeVideo` / `EncodeAudio`).
#[derive(Debug, Clone)]
pub struct StatsEncoder {
    pub kind: StatsEncoderKind,
    pub logs: Vec<StatsLogEntry>,
    pub frames_encoded: u64,
}

impl StatsEncoder {
    /// Mirrors `OpenVideoEncoder`.
    pub fn open_video() -> Self {
        Self {
            kind: StatsEncoderKind::Video,
            logs: vec![StatsLogEntry {
                message: "opening stats encoder".into(),
                tick: None,
                offset_ms: None,
            }],
            frames_encoded: 0,
        }
    }

    /// Mirrors `OpenAudioEncoder`.
    pub fn open_audio() -> Self {
        Self {
            kind: StatsEncoderKind::Audio,
            logs: vec![StatsLogEntry {
                message: "opening stats encoder".into(),
                tick: None,
                offset_ms: None,
            }],
            frames_encoded: 0,
        }
    }

    /// Mirrors `EncodeVideo(p_enc, p_pict)` using the system monotonic clock.
    pub fn encode_video(&mut self, picture: &StatsPicture) -> VlcResult<Option<VlcFrame>> {
        self.encode_video_at(picture, vlc_tick_now())
    }

    /// Deterministic variant of `EncodeVideo` taking an explicit current `now` tick.
    pub fn encode_video_at(
        &mut self,
        picture: &StatsPicture,
        now: VlcTick,
    ) -> VlcResult<Option<VlcFrame>> {
        if self.kind != StatsEncoderKind::Video {
            return Err(VlcError::Unsupported(
                "encode_video called on audio stats encoder".into(),
            ));
        }

        let mut data = vec![0u8; K_BUFFER_SIZE];
        write_tick_to_slice(&mut data, now);

        let mut frame = VlcFrame::new(data);
        frame.length = K_BUFFER_SIZE as VlcTick;
        frame.dts = picture.date;

        self.logs.push(StatsLogEntry {
            message: format!("putting {}ms", ms_from_vlc_tick(now)),
            tick: Some(now),
            offset_ms: None,
        });
        self.frames_encoded += 1;

        Ok(Some(frame))
    }

    /// Mirrors `EncodeAudio(p_enc, p_abuff)` (always returns `None` / `NULL`).
    pub fn encode_audio(&mut self, _audio_block: Option<&VlcFrame>) -> Option<VlcFrame> {
        None
    }
}

/// Demuxer step status codes (`VLC_DEMUXER_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum DemuxStatus {
    Generic = -1,
    Eof = 0,
    Success = 1,
}

/// Demuxer control queries supported via `demux_vaControlHelper` in `DemuxControl`.
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetPosition,
    SetPosition(f64),
    GetLength,
    GetTime,
    SetTime(VlcTick),
    GetPtsDelay,
}

/// Demuxer control query response.
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxControlReply {
    Bool(bool),
    Position(f64),
    Tick(VlcTick),
    Ack,
}

/// Abstract byte stream source mirroring `stream_t` (`vlc_stream_Block`).
pub trait StatsStream {
    /// Reads up to `size` bytes as a `VlcFrame`, returning `None` at EOF.
    fn read_block(&mut self, size: usize) -> VlcResult<Option<VlcFrame>>;
    /// Current byte offset in the stream.
    fn tell(&self) -> u64;
    /// Total byte length if known.
    fn size(&self) -> Option<u64>;
    /// Whether seeking is supported.
    fn can_seek(&self) -> bool;
    /// Seeks to an absolute byte offset.
    fn seek(&mut self, pos: u64) -> VlcResult<()>;
}

/// In-memory `StatsStream` backed by a `Vec<u8>`.
#[derive(Debug, Clone, Default)]
pub struct MemoryStatsStream {
    data: Vec<u8>,
    offset: usize,
    seekable: bool,
}

impl MemoryStatsStream {
    /// Creates a seekable in-memory stream over `data`.
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            data,
            offset: 0,
            seekable: true,
        }
    }

    /// Configures whether the stream reports seekability.
    pub fn with_seekable(mut self, seekable: bool) -> Self {
        self.seekable = seekable;
        self
    }
}

impl StatsStream for MemoryStatsStream {
    fn read_block(&mut self, size: usize) -> VlcResult<Option<VlcFrame>> {
        if self.offset >= self.data.len() || size == 0 {
            return Ok(None);
        }
        let end = self.offset.saturating_add(size).min(self.data.len());
        let slice = self.data[self.offset..end].to_vec();
        self.offset = end;
        Ok(Some(VlcFrame::new(slice)))
    }

    fn tell(&self) -> u64 {
        self.offset as u64
    }

    fn size(&self) -> Option<u64> {
        Some(self.data.len() as u64)
    }

    fn can_seek(&self) -> bool {
        self.seekable
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        if !self.seekable {
            return Err(VlcError::Unsupported("stream is not seekable".into()));
        }
        let target = usize::try_from(pos)
            .map_err(|_| VlcError::InvalidArg("seek position overflows usize".into()))?;
        if target > self.data.len() {
            return Err(VlcError::InvalidArg("seek past end of stream".into()));
        }
        self.offset = target;
        Ok(())
    }
}

/// Private state (`demux_sys_t`) of the stats demuxer.
#[derive(Debug, Clone)]
pub struct StatsDemuxSys {
    pub fmt: StatsEsFormat,
    pub es_id: u64,
    pub pts: StatsDate,
}

/// Stats demuxer (`OpenDemux` / `Demux` / `DemuxControl` / `CloseDemux`).
#[derive(Debug, Clone)]
pub struct StatsDemuxer {
    pub name: String,
    pub sys: StatsDemuxSys,
    pub sent_frames: Vec<VlcFrame>,
    pub logs: Vec<StatsLogEntry>,
    pub closed: bool,
}

impl StatsDemuxer {
    /// Mirrors `OpenDemux`: requires a non-empty explicit demuxer name (`*p_demux->psz_name != '\0'`).
    pub fn open(name: &str) -> VlcResult<Self> {
        if name.is_empty() {
            return Err(VlcError::Generic(
                "stats demuxer only opens when explicitly selected".into(),
            ));
        }

        let mut pts = StatsDate::new(1, 1)?;
        pts.set(VLC_TICK_0);

        let mut fmt = StatsEsFormat::init(EsCategory::Video, STATS_FOURCC);
        fmt.video = StatsVideoFormat {
            width: STATS_DEMUX_WIDTH,
            height: STATS_DEMUX_HEIGHT,
            sar: VlcRational::new(1, 1),
        };

        Ok(Self {
            name: name.to_string(),
            sys: StatsDemuxSys {
                fmt,
                es_id: 1,
                pts,
            },
            sent_frames: Vec::new(),
            logs: vec![StatsLogEntry {
                message: "Init Stat demux".into(),
                tick: None,
                offset_ms: None,
            }],
            closed: false,
        })
    }

    /// Mirrors `Demux(p_demux)` using the system monotonic clock.
    pub fn demux<S: StatsStream>(&mut self, stream: &mut S) -> VlcResult<DemuxStatus> {
        self.demux_at(stream, vlc_tick_now())
    }

    /// Deterministic variant of `Demux` taking an explicit current `now` tick.
    pub fn demux_at<S: StatsStream>(
        &mut self,
        stream: &mut S,
        now: VlcTick,
    ) -> VlcResult<DemuxStatus> {
        if self.closed {
            return Err(VlcError::Generic("demuxer is closed".into()));
        }

        let Some(mut block) = stream.read_block(K_BUFFER_SIZE)? else {
            // Upstream `stats.c` explicitly returns `1` (`VLC_DEMUXER_SUCCESS`) when `!p_block`.
            return Ok(DemuxStatus::Success);
        };

        let pts = self.sys.pts.increment(K_BUFFER_SIZE as u32);
        block.dts = pts;
        block.pts = pts;

        if let Some(tick) = read_tick_from_slice(&block.data) {
            let offset_ms = ms_from_vlc_tick(now.saturating_sub(tick));
            self.logs.push(StatsLogEntry {
                message: format!("demux got {offset_ms} ms offset"),
                tick: Some(tick),
                offset_ms: Some(offset_ms),
            });
        }

        self.sent_frames.push(block);
        Ok(DemuxStatus::Success)
    }

    /// Mirrors `DemuxControl(p_demux, i_query, args)` delegating to `demux_vaControlHelper`
    /// with `(i_start = 0, i_int = 0, i_end = 0, i_bitrate = 1)`.
    pub fn control<S: StatsStream>(
        &self,
        stream: &mut S,
        query: DemuxQuery,
    ) -> VlcResult<DemuxControlReply> {
        match query {
            DemuxQuery::CanSeek => Ok(DemuxControlReply::Bool(stream.can_seek())),
            DemuxQuery::CanFastSeek => Ok(DemuxControlReply::Bool(false)),
            DemuxQuery::CanPause => Ok(DemuxControlReply::Bool(true)),
            DemuxQuery::CanControlPace => Ok(DemuxControlReply::Bool(true)),
            DemuxQuery::GetPosition => {
                let pos = match stream.size() {
                    Some(len) if len > 0 => (stream.tell() as f64) / (len as f64),
                    _ => 0.0,
                };
                Ok(DemuxControlReply::Position(pos.clamp(0.0, 1.0)))
            }
            DemuxQuery::SetPosition(pos) => {
                if !stream.can_seek() {
                    return Err(VlcError::Unsupported("stream is not seekable".into()));
                }
                let len = stream
                    .size()
                    .ok_or_else(|| VlcError::Unsupported("stream length unknown".into()))?;
                let clamped = pos.clamp(0.0, 1.0);
                let target = ((len as f64) * clamped).round() as u64;
                stream.seek(target.min(len))?;
                Ok(DemuxControlReply::Ack)
            }
            // With i_bitrate = 1 in `demux_vaControlHelper(..., 0, 0, 0, 1, ...)`:
            // length/time map to bytes * CLOCK_FREQ / (1 / 8) or 0 when unmapped.
            // Upstream uses i_bitrate = 1 byte-unit placeholder; return 0 ticks when unknown.
            DemuxQuery::GetLength => {
                let len = stream.size().unwrap_or(0);
                let ticks = (len as i64).saturating_mul(8).saturating_mul(CLOCK_FREQ);
                Ok(DemuxControlReply::Tick(ticks))
            }
            DemuxQuery::GetTime => {
                let pos = stream.tell();
                let ticks = (pos as i64).saturating_mul(8).saturating_mul(CLOCK_FREQ);
                Ok(DemuxControlReply::Tick(ticks))
            }
            DemuxQuery::SetTime(time) => {
                if !stream.can_seek() || time < 0 {
                    return Err(VlcError::Unsupported("cannot seek to requested time".into()));
                }
                let target = (time / (8 * CLOCK_FREQ)) as u64;
                let len = stream.size().unwrap_or(target);
                stream.seek(target.min(len))?;
                Ok(DemuxControlReply::Ack)
            }
            DemuxQuery::GetPtsDelay => Ok(DemuxControlReply::Tick(vlc_tick_from_ms(300))),
        }
    }

    /// Mirrors `CloseDemux`.
    pub fn close(&mut self) {
        if !self.closed {
            self.logs.push(StatsLogEntry {
                message: "Closing Stat demux".into(),
                tick: None,
                offset_ms: None,
            });
            self.closed = true;
        }
    }
}

/// Static submodule metadata matching the `vlc_module_begin() ... vlc_module_end()` block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatsSubmoduleInfo {
    pub section: Option<&'static str>,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub shortcut: &'static str,
}

/// Module short name (`set_shortname(N_("Stats"))`).
pub const STATS_MODULE_SHORTNAME: &str = "Stats";

/// All 6 submodules registered in `modules/misc/stats.c`.
pub const STATS_SUBMODULES: [StatsSubmoduleInfo; 6] = [
    StatsSubmoduleInfo {
        section: None,
        description: "Stats encoder function",
        capability: "video encoder",
        score: 0,
        shortcut: "stats",
    },
    StatsSubmoduleInfo {
        section: None,
        description: "Stats encoder function",
        capability: "audio encoder",
        score: 0,
        shortcut: "stats",
    },
    StatsSubmoduleInfo {
        section: Some("Stats decoder"),
        description: "Stats decoder function",
        capability: "video decoder",
        score: 0,
        shortcut: "stats",
    },
    StatsSubmoduleInfo {
        section: Some("Stats decoder"),
        description: "Stats decoder function",
        capability: "audio decoder",
        score: 0,
        shortcut: "stats",
    },
    StatsSubmoduleInfo {
        section: Some("Stats decoder"),
        description: "Stats decoder function",
        capability: "spu decoder",
        score: 0,
        shortcut: "stats",
    },
    StatsSubmoduleInfo {
        section: Some("Stats demux"),
        description: "Stats demux function",
        capability: "demux",
        score: 0,
        shortcut: "stats",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_demux_decode_roundtrip_preserves_tick_and_offset() {
        let mut encoder = StatsEncoder::open_video();
        let mut src_pic = StatsPicture::new_i420(100, 100, VlcRational::new(1, 1));
        src_pic.date = VLC_TICK_0 + vlc_tick_from_ms(42);

        let t_encode = VLC_TICK_0 + vlc_tick_from_ms(1000);
        let encoded = encoder
            .encode_video_at(&src_pic, t_encode)
            .expect("encode_video_at succeeds")
            .expect("video encoder emits a block");
        assert_eq!(encoded.data.len(), K_BUFFER_SIZE);
        assert_eq!(encoded.length, K_BUFFER_SIZE as VlcTick);
        assert_eq!(encoded.dts, src_pic.date);

        let mut stream = MemoryStatsStream::new(encoded.data);
        let mut demuxer = StatsDemuxer::open("stats").expect("named stats demuxer opens");
        assert_eq!(demuxer.sys.fmt.category, EsCategory::Video);
        assert_eq!(demuxer.sys.fmt.codec, STATS_FOURCC);
        assert_eq!(demuxer.sys.fmt.video.width, 720);
        assert_eq!(demuxer.sys.fmt.video.height, 480);

        let t_demux = t_encode + vlc_tick_from_ms(15);
        let status = demuxer.demux_at(&mut stream, t_demux).expect("demux succeeds");
        assert_eq!(status, DemuxStatus::Success);
        assert_eq!(demuxer.sent_frames.len(), 1);
        assert_eq!(
            demuxer.logs.last().and_then(|l| l.offset_ms),
            Some(15)
        );

        let demuxed_frame = demuxer.sent_frames.pop().unwrap();
        let expected_pts = VLC_TICK_0 + (K_BUFFER_SIZE as VlcTick) * CLOCK_FREQ;
        assert_eq!(demuxed_frame.pts, expected_pts);
        assert_eq!(demuxed_frame.dts, expected_pts);

        let mut decoder = StatsDecoder::open(EsCategory::Video);
        assert_eq!(decoder.fmt_out.codec, VLC_CODEC_I420);
        assert_eq!(decoder.fmt_out.video.width, 100);
        assert_eq!(decoder.fmt_out.video.height, 100);

        let t_decode = t_encode + vlc_tick_from_ms(27);
        let out_pic = decoder
            .decode_block_at(Some(demuxed_frame), t_decode)
            .expect("decode succeeds")
            .expect("picture produced");
        assert_eq!(out_pic.embedded_tick(), Some(t_encode));
        assert_eq!(out_pic.date, expected_pts);
        assert_eq!(decoder.stats_packets, 1);
        assert_eq!(decoder.non_stats_packets, 0);
        assert_eq!(
            decoder.logs.last().and_then(|l| l.offset_ms),
            Some(27)
        );
    }

    #[test]
    fn decoder_handles_drain_and_non_stats_packets() {
        let mut decoder = StatsDecoder::open(EsCategory::Spu);
        assert_eq!(
            decoder.decode_block_at(None, VLC_TICK_0 + 500).unwrap(),
            None
        );

        let mut foreign = VlcFrame::new(vec![0xAA; 16]);
        foreign.dts = VLC_TICK_0 + vlc_tick_from_ms(9);
        let now = VLC_TICK_0 + vlc_tick_from_ms(50);

        let pic = decoder
            .decode_block_at(Some(foreign), now)
            .unwrap()
            .expect("picture emitted for non-stats packet");
        assert_eq!(pic.embedded_tick(), Some(now));
        assert_eq!(pic.date, VLC_TICK_0 + vlc_tick_from_ms(9));
        assert_eq!(decoder.non_stats_packets, 1);
        assert_eq!(decoder.stats_packets, 0);
    }

    #[test]
    fn audio_encoder_returns_none_and_empty_demux_name_fails() {
        let mut audio_enc = StatsEncoder::open_audio();
        let block = VlcFrame::new(vec![1, 2, 3, 4]);
        assert_eq!(audio_enc.encode_audio(Some(&block)), None);
        assert!(StatsDemuxer::open("").is_err());
    }

    #[test]
    fn demux_eof_returns_success_and_control_tracks_position() {
        let mut stream = MemoryStatsStream::new(vec![0u8; K_BUFFER_SIZE * 2]);
        let mut demuxer = StatsDemuxer::open("stats").unwrap();

        assert_eq!(demuxer.demux_at(&mut stream, VLC_TICK_0).unwrap(), DemuxStatus::Success);
        assert_eq!(
            demuxer.control(&mut stream, DemuxQuery::GetPosition).unwrap(),
            DemuxControlReply::Position(0.5)
        );
        assert_eq!(demuxer.demux_at(&mut stream, VLC_TICK_0).unwrap(), DemuxStatus::Success);
        // EOF still returns DemuxStatus::Success (1) per upstream `if (!p_block) return 1;`
        assert_eq!(demuxer.demux_at(&mut stream, VLC_TICK_0).unwrap(), DemuxStatus::Success);
        assert_eq!(demuxer.sent_frames.len(), 2);

        demuxer.close();
        assert!(demuxer.closed);
        assert_eq!(STATS_SUBMODULES.len(), 6);
    }
}
