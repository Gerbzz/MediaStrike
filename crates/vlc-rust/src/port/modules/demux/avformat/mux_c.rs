//! Pure-Rust port of `videolan/vlc` `modules/demux/avformat/mux.c` (libavformat muxer).
//!
//! Upstream provenance:
//! - Source: `modules/demux/avformat/mux.c` (~575 LOC)
//! - Copyright (C) 2006 VLC authors and VideoLAN
//! - Author: Gildas Bazin <gbazin@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GPL-2.0-or-later when combined in VLC builds.

use std::collections::VecDeque;
use std::io::SeekFrom;

use crate::prelude::*;

/// Configuration option names (`ppsz_mux_options` in `mux.c`).
pub const MUX_OPTIONS: &[&str] = &["mux", "options", "reset-ts"];

/// Configuration prefix passed to `config_ChainParse`.
pub const SOUT_AVFORMAT_CFG_PREFIX: &str = "sout-avformat-";
pub const VAR_MUX: &str = "sout-avformat-mux";
pub const VAR_OPTIONS: &str = "sout-avformat-options";
pub const VAR_RESET_TS: &str = "sout-avformat-reset-ts";

/// Default I/O wrapper buffer size (10 MiB in `mux.c`).
pub const IO_BUFFER_SIZE: usize = 10 * 1024 * 1024;

/// Maximum number of headers supported by Xiph header splitting (`XIPH_MAX_HEADER_COUNT`).
pub const XIPH_MAX_HEADER_COUNT: usize = 256;

/// Default fallback bitrates and frame rate when input metadata omits them.
pub const DEFAULT_AUDIO_BITRATE: u32 = 64_000;
pub const DEFAULT_VIDEO_BITRATE: u32 = 512_000;
pub const DEFAULT_VIDEO_FPS: u32 = 25;
pub const DEFAULT_VIDEO_FPS_BASE: u32 = 1;

/// Maximum denominator passed to `av_reduce` for sample aspect ratio (`1 << 30`).
pub const MAX_SAR_REDUCE: i64 = 1 << 30;

/// VLC `AVFMT_AVOID_NEG_TS_MAKE_ZERO` constant.
pub const AVFMT_AVOID_NEG_TS_MAKE_ZERO: i32 = 2;

/// Output format flag indicating `av_write_frame(oc, NULL)` flushes buffered packets.
pub const AVFMT_ALLOW_FLUSH: u32 = 0x0010_0000;

/// Packet flag marking a keyframe (`AV_PKT_FLAG_KEY`).
pub const AV_PKT_FLAG_KEY: u32 = 0x0001;

/// VLC block/frame flag marking keyframe (`BLOCK_FLAG_TYPE_I`).
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;

/// VLC block/frame flag marking container header bytes (`BLOCK_FLAG_HEADER`).
pub const BLOCK_FLAG_HEADER: u32 = 0x0400;

/// Well-known VLC codec FourCCs referenced in `mux.c`.
pub const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_MP3: VlcFourcc = VlcFourcc::from_bytes(*b"mp3 ");
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_RAWV: VlcFourcc = VlcFourcc::from_bytes(*b"raw ");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_RV24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_SUBT: VlcFourcc = VlcFourcc::from_bytes(*b"subt");

/// VLC time base rational (`VLC_TIME_BASE_Q = { 1, CLOCK_FREQ }`).
pub const VLC_TIME_BASE_Q: AvRational = AvRational {
    num: 1,
    den: CLOCK_FREQ as i32,
};

/// Signed rational matching FFmpeg `AVRational`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct AvRational {
    pub num: i32,
    pub den: i32,
}

impl Default for AvRational {
    fn default() -> Self {
        Self { num: 0, den: 1 }
    }
}

impl AvRational {
    pub const fn new(num: i32, den: i32) -> Self {
        Self { num, den }
    }
}

/// FFmpeg `AVMediaType` subset used by the muxer.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
    Data,
    Subtitle,
    Attachment,
}

/// FFmpeg `AVCodecID` subset used by `mux.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvCodecId {
    #[default]
    None,
    Mp2,
    Mp3,
    Aac,
    Opus,
    H264,
    Hevc,
    RawVideo,
    SubRip,
    Other(u32),
}

/// FFmpeg `AVPixelFormat` subset for raw video chroma mapping.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvPixelFormat {
    #[default]
    None,
    Yuv420p,
    Nv12,
    Rgb24,
    Rgba,
    Other(i32),
}

/// FFmpeg `AVIODataMarkerType` passed to `IOWriteTyped`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AvIoDataMarkerType {
    Header,
    SyncPoint,
    BoundaryPoint,
    Unknown,
    Trailer,
    FlushPoint,
}

/// FFmpeg `AVOutputFormat` descriptor.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AvOutputFormat {
    pub name: String,
    pub mime_type: String,
    pub flags: u32,
    pub codec_tags: Vec<(AvCodecId, u32)>,
}

impl AvOutputFormat {
    pub fn get_tag(&self, codec_id: AvCodecId) -> u32 {
        self.codec_tags
            .iter()
            .find(|(id, _)| *id == codec_id)
            .map(|(_, tag)| *tag)
            .unwrap_or(0)
    }
}

/// FFmpeg `AVCodecParameters` subset populated in `AddStream`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AvCodecParameters {
    pub codec_type: AvMediaType,
    pub codec_id: AvCodecId,
    pub codec_tag: u32,
    pub bit_rate: i64,
    pub channels: u32,
    pub sample_rate: i32,
    pub width: i32,
    pub height: i32,
    pub sample_aspect_ratio: AvRational,
    pub format: AvPixelFormat,
    pub extradata: Vec<u8>,
}

/// FFmpeg `AVStream` subset.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AvStream {
    pub index: usize,
    pub time_base: AvRational,
    pub sample_aspect_ratio: AvRational,
    pub metadata: VlcMeta,
    pub codecpar: AvCodecParameters,
}

/// FFmpeg `AVPacket` subset constructed in `MuxBlock`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AvPacket {
    pub data: Vec<u8>,
    pub stream_index: usize,
    pub flags: u32,
    pub pts: i64,
    pub dts: i64,
}

/// FFmpeg `AVFormatContext` subset owned by `SoutMuxSys`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AvFormatContext {
    pub oformat: AvOutputFormat,
    pub url: Option<String>,
    pub streams: Vec<AvStream>,
    pub metadata: VlcMeta,
    pub avoid_negative_ts: i32,
    pub header_written: bool,
    pub trailer_written: bool,
    pub packets_written: Vec<AvPacket>,
    pub flushes: usize,
}

impl AvFormatContext {
    pub fn new(oformat: AvOutputFormat) -> Self {
        Self {
            oformat,
            url: None,
            streams: Vec::new(),
            metadata: VlcMeta::new(),
            avoid_negative_ts: 0,
            header_written: false,
            trailer_written: false,
            packets_written: Vec::new(),
            flushes: 0,
        }
    }

    pub fn new_stream(&mut self) -> usize {
        let index = self.streams.len();
        self.streams.push(AvStream {
            index,
            ..AvStream::default()
        });
        index
    }
}

/// Audio stream parameters from VLC `es_format_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AudioFormat {
    pub channels: u32,
    pub rate: u32,
}

/// Video stream parameters from VLC `es_format_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub chroma: VlcFourcc,
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub profile: i32,
    pub bitrate: u32,
    pub extra: Vec<u8>,
    pub description: Option<String>,
    pub language: Option<String>,
    pub audio: AudioFormat,
    pub video: VideoFormat,
}

/// Stream output mux input (`sout_input_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct SoutInput {
    pub fmt: EsFormat,
    pub fifo: VecDeque<VlcFrame>,
    pub stream_index: Option<usize>,
}

impl SoutInput {
    pub fn new(fmt: EsFormat) -> Self {
        Self {
            fmt,
            fifo: VecDeque::new(),
            stream_index: None,
        }
    }

    pub fn push_frame(&mut self, frame: VlcFrame) {
        self.fifo.push_back(frame);
    }
}

/// Control queries handled by `Control`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SoutMuxControl {
    CanAddStreamWhileMuxing,
    GetMime,
}

/// Control responses returned by `Control`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SoutMuxControlReply {
    CanAddStream(bool),
    Mime(String),
}

/// Configuration options for opening the avformat muxer.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MuxConfig {
    pub mux_name: Option<String>,
    pub options: Option<String>,
    pub reset_ts: bool,
    pub vlc_version: String,
}

impl Default for MuxConfig {
    fn default() -> Self {
        Self {
            mux_name: None,
            options: None,
            reset_ts: false,
            vlc_version: "4.0.0-dev".to_string(),
        }
    }
}

/// Diagnostic log entry emitted by mux operations.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MuxLog {
    pub level: &'static str,
    pub message: String,
}

/// Access output sink (`sout_access_out_t`).
pub trait SoutAccessOut {
    fn access_name(&self) -> &str;
    fn path(&self) -> &str;
    fn can_seek(&self) -> bool;
    fn write(&mut self, block: VlcFrame) -> VlcResult<usize>;
    fn seek(&mut self, offset: u64) -> VlcResult<i64>;
}

/// In-memory `SoutAccessOut` implementation for pure-Rust pipelines and testing.
#[derive(Debug, Clone, Default)]
pub struct BufferAccessOut {
    pub name: String,
    pub target_path: String,
    pub seekable: bool,
    pub written_blocks: Vec<VlcFrame>,
    pub bytes: Vec<u8>,
    pub cursor: usize,
}

impl BufferAccessOut {
    pub fn new(name: impl Into<String>, path: impl Into<String>, seekable: bool) -> Self {
        Self {
            name: name.into(),
            target_path: path.into(),
            seekable,
            written_blocks: Vec::new(),
            bytes: Vec::new(),
            cursor: 0,
        }
    }
}

impl SoutAccessOut for BufferAccessOut {
    fn access_name(&self) -> &str {
        &self.name
    }

    fn path(&self) -> &str {
        &self.target_path
    }

    fn can_seek(&self) -> bool {
        self.seekable
    }

    fn write(&mut self, block: VlcFrame) -> VlcResult<usize> {
        let len = block.data.len();
        if self.cursor == self.bytes.len() {
            self.bytes.extend_from_slice(&block.data);
        } else {
            let end = self.cursor + len;
            if end > self.bytes.len() {
                self.bytes.resize(end, 0);
            }
            self.bytes[self.cursor..end].copy_from_slice(&block.data);
        }
        self.cursor += len;
        self.written_blocks.push(block);
        Ok(len)
    }

    fn seek(&mut self, offset: u64) -> VlcResult<i64> {
        if !self.seekable {
            return Err(VlcError::Unsupported("access out is not seekable".into()));
        }
        let off = usize::try_from(offset)
            .map_err(|_| VlcError::InvalidArg("seek offset overflow".into()))?;
        if off > self.bytes.len() {
            self.bytes.resize(off, 0);
        }
        self.cursor = off;
        Ok(offset as i64)
    }
}

/// Pure-Rust libavformat mux backend abstraction.
pub trait AvformatBackend {
    fn guess_format(
        &self,
        short_name: Option<&str>,
        filename: Option<&str>,
    ) -> Option<AvOutputFormat>;

    fn get_ffmpeg_codec(&self, fmt: &EsFormat) -> Option<AvCodecId>;

    fn write_header(
        &mut self,
        oc: &mut AvFormatContext,
        options: &[(String, String)],
        io: &mut dyn FnMut(&[u8], AvIoDataMarkerType, i64) -> isize,
    ) -> VlcResult<Vec<String>>;

    fn write_frame(
        &mut self,
        oc: &mut AvFormatContext,
        pkt: Option<&AvPacket>,
        io: &mut dyn FnMut(&[u8], AvIoDataMarkerType, i64) -> isize,
    ) -> VlcResult<()>;

    fn write_trailer(
        &mut self,
        oc: &mut AvFormatContext,
        io: &mut dyn FnMut(&[u8], AvIoDataMarkerType, i64) -> isize,
    ) -> VlcResult<()>;
}

/// Default pure-Rust `AvformatBackend` handling common containers and codecs.
#[derive(Debug, Clone, Default)]
pub struct DefaultAvformatBackend {
    pub fail_header: bool,
    pub fail_trailer: bool,
    pub fail_frame: bool,
}

impl AvformatBackend for DefaultAvformatBackend {
    fn guess_format(
        &self,
        short_name: Option<&str>,
        filename: Option<&str>,
    ) -> Option<AvOutputFormat> {
        let key = short_name
            .map(|s| s.to_ascii_lowercase())
            .or_else(|| {
                filename
                    .and_then(|p| p.rsplit('.').next())
                    .map(|ext| ext.to_ascii_lowercase())
            })?;

        match key.as_str() {
            "mp4" | "mov" => Some(AvOutputFormat {
                name: "mp4".into(),
                mime_type: "video/mp4".into(),
                flags: AVFMT_ALLOW_FLUSH,
                codec_tags: vec![
                    (AvCodecId::H264, u32::from_le_bytes(*b"avc1")),
                    (AvCodecId::Hevc, u32::from_le_bytes(*b"hvc1")),
                    (AvCodecId::Aac, u32::from_le_bytes(*b"mp4a")),
                    (AvCodecId::Mp3, u32::from_le_bytes(*b".mp3")),
                    (AvCodecId::Opus, u32::from_le_bytes(*b"Opus")),
                ],
            }),
            "matroska" | "mkv" => Some(AvOutputFormat {
                name: "matroska".into(),
                mime_type: "video/x-matroska".into(),
                flags: AVFMT_ALLOW_FLUSH,
                codec_tags: vec![
                    (AvCodecId::H264, 0),
                    (AvCodecId::Hevc, 0),
                    (AvCodecId::Opus, 0),
                    (AvCodecId::Aac, 0),
                    (AvCodecId::Mp3, 0),
                    (AvCodecId::SubRip, 0),
                ],
            }),
            "webm" => Some(AvOutputFormat {
                name: "webm".into(),
                mime_type: "video/webm".into(),
                flags: AVFMT_ALLOW_FLUSH,
                codec_tags: vec![(AvCodecId::Opus, 0)],
            }),
            "mp3" => Some(AvOutputFormat {
                name: "mp3".into(),
                mime_type: "audio/mpeg".into(),
                flags: 0,
                codec_tags: vec![(AvCodecId::Mp3, 0x55)],
            }),
            "mpegts" | "ts" => Some(AvOutputFormat {
                name: "mpegts".into(),
                mime_type: "video/MP2T".into(),
                flags: AVFMT_ALLOW_FLUSH,
                codec_tags: vec![
                    (AvCodecId::H264, 0x1B),
                    (AvCodecId::Mp2, 0x03),
                    (AvCodecId::Mp3, 0x04),
                    (AvCodecId::Aac, 0x0F),
                ],
            }),
            _ => None,
        }
    }

    fn get_ffmpeg_codec(&self, fmt: &EsFormat) -> Option<AvCodecId> {
        if fmt.codec == VLC_CODEC_OPUS {
            Some(AvCodecId::Opus)
        } else if fmt.codec == VLC_CODEC_MPGA {
            Some(AvCodecId::Mp2)
        } else if fmt.codec == VLC_CODEC_MP3 {
            Some(AvCodecId::Mp3)
        } else if fmt.codec == VLC_CODEC_MP4A {
            Some(AvCodecId::Aac)
        } else if fmt.codec == VLC_CODEC_H264 {
            Some(AvCodecId::H264)
        } else if fmt.codec == VLC_CODEC_HEVC {
            Some(AvCodecId::Hevc)
        } else if fmt.codec == VLC_CODEC_RAWV
            || fmt.codec == VLC_CODEC_I420
            || fmt.codec == VLC_CODEC_YV12
            || fmt.codec == VLC_CODEC_NV12
            || fmt.codec == VLC_CODEC_RV24
            || fmt.codec == VLC_CODEC_RGBA
        {
            Some(AvCodecId::RawVideo)
        } else if fmt.codec == VLC_CODEC_SUBT {
            Some(AvCodecId::SubRip)
        } else {
            None
        }
    }

    fn write_header(
        &mut self,
        oc: &mut AvFormatContext,
        options: &[(String, String)],
        io: &mut dyn FnMut(&[u8], AvIoDataMarkerType, i64) -> isize,
    ) -> VlcResult<Vec<String>> {
        if self.fail_header {
            return Err(VlcError::Io("simulated header write failure".into()));
        }

        let mut unknown = Vec::new();
        for (k, _v) in options {
            if !matches!(
                k.as_str(),
                "movflags" | "frag_duration" | "muxrate" | "strict" | "live"
            ) {
                unknown.push(k.clone());
            }
        }

        let hdr = format!("AVFMT:{}:{}", oc.oformat.name, oc.streams.len());
        let written = io(hdr.as_bytes(), AvIoDataMarkerType::Header, 0);
        if written < 0 {
            return Err(VlcError::Io("I/O error writing header".into()));
        }
        oc.header_written = true;
        Ok(unknown)
    }

    fn write_frame(
        &mut self,
        oc: &mut AvFormatContext,
        pkt: Option<&AvPacket>,
        io: &mut dyn FnMut(&[u8], AvIoDataMarkerType, i64) -> isize,
    ) -> VlcResult<()> {
        if self.fail_frame {
            return Err(VlcError::Io("simulated frame write failure".into()));
        }
        let Some(pkt) = pkt else {
            oc.flushes += 1;
            return Ok(());
        };
        let marker = if pkt.flags & AV_PKT_FLAG_KEY != 0 {
            AvIoDataMarkerType::SyncPoint
        } else {
            AvIoDataMarkerType::Unknown
        };
        let written = io(&pkt.data, marker, pkt.dts);
        if written < 0 {
            return Err(VlcError::Io("I/O error writing packet".into()));
        }
        oc.packets_written.push(pkt.clone());
        Ok(())
    }

    fn write_trailer(
        &mut self,
        oc: &mut AvFormatContext,
        io: &mut dyn FnMut(&[u8], AvIoDataMarkerType, i64) -> isize,
    ) -> VlcResult<()> {
        if self.fail_trailer {
            return Err(VlcError::Io("simulated trailer write failure".into()));
        }
        let trl = format!("AVTRL:{}", oc.oformat.name);
        let written = io(trl.as_bytes(), AvIoDataMarkerType::Trailer, 0);
        if written < 0 {
            return Err(VlcError::Io("I/O error writing trailer".into()));
        }
        oc.trailer_written = true;
        Ok(())
    }
}

/// Mux descriptor state (`sout_mux_sys_t` in `mux.c`).
#[derive(Debug, Clone)]
pub struct SoutMuxSys {
    pub io_buffer_size: usize,
    pub io_buffer: Vec<u8>,
    pub oc: AvFormatContext,
    pub b_write_header: bool,
    pub b_write_keyframe: bool,
    pub b_error: bool,
    pub b_header_done: bool,
    pub can_seek: bool,
    pub vlc_version: String,
    pub mux_options: Option<String>,
}

/// Safe pure-Rust equivalent of `sout_mux_t` + `sout_mux_sys_t` for `avformat`.
pub struct AvformatMux<A: SoutAccessOut, B: AvformatBackend> {
    pub sys: SoutMuxSys,
    pub access: A,
    pub backend: B,
    pub inputs: Vec<SoutInput>,
    pub logs: Vec<MuxLog>,
}

impl<A: SoutAccessOut, B: AvformatBackend> AvformatMux<A, B> {
    /// Port of `avformat_OpenMux`.
    pub fn open_mux(access: A, backend: B, config: MuxConfig) -> VlcResult<Self> {
        let mut logs = Vec::new();
        let dummy = access.access_name() == "dummy";

        let file_oformat = if let Some(ref mux_name) = config.mux_name {
            backend.guess_format(Some(mux_name.as_str()), None)
        } else {
            backend.guess_format(None, Some(access.path()))
        };

        let Some(oformat) = file_oformat else {
            logs.push(MuxLog {
                level: "err",
                message: "unable to find a suitable output format".into(),
            });
            return Err(VlcError::Generic(
                "unable to find a suitable output format".into(),
            ));
        };

        let mut oc = AvFormatContext::new(oformat);
        if dummy {
            oc.url = Some(access.path().to_string());
        }
        if config.reset_ts {
            oc.avoid_negative_ts = AVFMT_AVOID_NEG_TS_MAKE_ZERO;
        }

        let can_seek = access.can_seek();
        let _ = config.vlc_version.len();
        let sys = SoutMuxSys {
            io_buffer_size: IO_BUFFER_SIZE,
            io_buffer: Vec::with_capacity(0),
            oc,
            b_write_header: true,
            b_write_keyframe: false,
            b_error: false,
            b_header_done: false,
            can_seek,
            vlc_version: config.vlc_version,
            mux_options: config.options,
        };

        Ok(Self {
            sys,
            access,
            backend,
            inputs: Vec::new(),
            logs,
        })
    }

    /// Port of `avformat_CloseMux`.
    pub fn close_mux(mut self) -> VlcResult<A> {
        if !self.sys.b_write_header && !self.sys.b_error {
            let b_write_header = self.sys.b_write_header;
            let b_header_done = &mut self.sys.b_header_done;
            let b_write_keyframe = &mut self.sys.b_write_keyframe;
            let access = &mut self.access;
            let mut io_cb = |buf: &[u8], marker: AvIoDataMarkerType, time: i64| -> isize {
                io_write_typed_flags(
                    b_write_header,
                    b_header_done,
                    b_write_keyframe,
                    access,
                    buf,
                    marker,
                    time,
                )
            };
            if let Err(err) = self.backend.write_trailer(&mut self.sys.oc, &mut io_cb) {
                self.logs.push(MuxLog {
                    level: "err",
                    message: format!("could not write trailer: {err}"),
                });
            }
        }
        Ok(self.access)
    }

    /// Port of `AddStream`.
    pub fn add_stream(&mut self, fmt: EsFormat) -> VlcResult<usize> {
        self.logs.push(MuxLog {
            level: "dbg",
            message: "adding input".into(),
        });

        let Some(mut codec_id) = self.backend.get_ffmpeg_codec(&fmt) else {
            self.logs.push(MuxLog {
                level: "dbg",
                message: format!("couldn't find codec for fourcc '{}'", fmt.codec),
            });
            return Err(VlcError::Generic(format!(
                "couldn't find codec for fourcc '{}'",
                fmt.codec
            )));
        };
        if codec_id == AvCodecId::None {
            return Err(VlcError::Generic(format!(
                "couldn't find codec for fourcc '{}'",
                fmt.codec
            )));
        }

        let mut opus_head: Option<Vec<u8>> = None;
        if fmt.codec == VLC_CODEC_OPUS {
            let packets = xiph_split_headers(&fmt.extra).unwrap_or_default();
            if packets.len() != 2 || packets[0].len() < 19 {
                self.logs.push(MuxLog {
                    level: "err",
                    message: "Invalid Opus header".into(),
                });
                return Err(VlcError::Generic("Invalid Opus header".into()));
            }
            opus_head = Some(packets[0].clone());
        } else if fmt.codec == VLC_CODEC_MPGA && fmt.profile == 3 {
            codec_id = AvCodecId::Mp3;
        }

        match fmt.cat {
            EsCategory::Video | EsCategory::Audio | EsCategory::Spu => {}
            _ => {
                self.logs.push(MuxLog {
                    level: "warn",
                    message: "Unhandled ES category".into(),
                });
                return Err(VlcError::Generic("Unhandled ES category".into()));
            }
        }

        let stream_index = self.sys.oc.new_stream();
        let mut bitrate = fmt.bitrate;

        match fmt.cat {
            EsCategory::Audio => {
                if bitrate == 0 {
                    self.logs.push(MuxLog {
                        level: "warn",
                        message: "Missing audio bitrate, assuming 64k".into(),
                    });
                    bitrate = DEFAULT_AUDIO_BITRATE;
                }
                let stream = &mut self.sys.oc.streams[stream_index];
                stream.codecpar.codec_type = AvMediaType::Audio;
                stream.codecpar.channels = fmt.audio.channels;
                stream.codecpar.sample_rate = fmt.audio.rate as i32;
                stream.time_base = AvRational::new(1, fmt.audio.rate as i32);
            }
            EsCategory::Spu => {
                let stream = &mut self.sys.oc.streams[stream_index];
                stream.codecpar.codec_type = AvMediaType::Subtitle;
                if let Some(ref desc) = fmt.description {
                    if !desc.is_empty() {
                        stream.metadata.set("title", desc.clone());
                    }
                }
                if let Some(ref lang) = fmt.language {
                    if !lang.is_empty() {
                        stream.metadata.set("language", lang.clone());
                    }
                }
            }
            EsCategory::Video => {
                let (frame_rate, frame_rate_base) =
                    if fmt.video.frame_rate == 0 || fmt.video.frame_rate_base == 0 {
                        self.logs.push(MuxLog {
                            level: "warn",
                            message: "Missing frame rate, assuming 25fps".into(),
                        });
                        (DEFAULT_VIDEO_FPS, DEFAULT_VIDEO_FPS_BASE)
                    } else {
                        self.logs.push(MuxLog {
                            level: "dbg",
                            message: format!(
                                "Muxing framerate will be {}/{} = {:.2} fps",
                                fmt.video.frame_rate,
                                fmt.video.frame_rate_base,
                                fmt.video.frame_rate as f64 / fmt.video.frame_rate_base as f64
                            ),
                        });
                        (fmt.video.frame_rate, fmt.video.frame_rate_base)
                    };

                if bitrate == 0 {
                    self.logs.push(MuxLog {
                        level: "warn",
                        message: "Missing video bitrate, assuming 512k".into(),
                    });
                    bitrate = DEFAULT_VIDEO_BITRATE;
                } else {
                    self.logs.push(MuxLog {
                        level: "dbg",
                        message: format!("Muxing video bitrate will be {}", fmt.bitrate),
                    });
                }

                let sar = av_reduce(
                    fmt.video.sar_num as i64,
                    fmt.video.sar_den as i64,
                    MAX_SAR_REDUCE,
                );
                self.logs.push(MuxLog {
                    level: "dbg",
                    message: format!(
                        "Muxing aspect ratio will be {}/{}",
                        fmt.video.sar_num, fmt.video.sar_den
                    ),
                });

                let pix_fmt = if codec_id == AvCodecId::RawVideo {
                    let (avformat, uv_flipped) = find_ffmpeg_chroma(fmt.video.chroma);
                    if avformat == AvPixelFormat::None {
                        self.logs.push(MuxLog {
                            level: "warn",
                            message: format!("can't match format RAW video {}", fmt.video.chroma),
                        });
                    } else if uv_flipped {
                        self.logs.push(MuxLog {
                            level: "warn",
                            message: format!("UV planes need swapping for {}", fmt.video.chroma),
                        });
                    }
                    Some(avformat)
                } else {
                    None
                };

                let stream = &mut self.sys.oc.streams[stream_index];
                stream.codecpar.codec_type = AvMediaType::Video;
                stream.codecpar.width = fmt.video.visible_width as i32;
                stream.codecpar.height = fmt.video.visible_height as i32;
                stream.codecpar.sample_aspect_ratio = sar;
                stream.sample_aspect_ratio = sar;
                stream.time_base = AvRational::new(frame_rate_base as i32, frame_rate as i32);
                if let Some(pf) = pix_fmt {
                    stream.codecpar.format = pf;
                }
            }
            _ => unreachable!("ES category whitelisted above"),
        }

        let mut codec_tag = self.sys.oc.oformat.get_tag(codec_id);
        if codec_tag == 0 && codec_id == AvCodecId::Mp2 {
            codec_id = AvCodecId::Mp3;
            codec_tag = self.sys.oc.oformat.get_tag(codec_id);
        }

        let stream = &mut self.sys.oc.streams[stream_index];
        stream.codecpar.bit_rate = bitrate as i64;
        stream.codecpar.codec_tag = codec_tag;
        stream.codecpar.codec_id = codec_id;

        if !fmt.extra.is_empty() {
            if let Some(head) = opus_head {
                stream.codecpar.extradata = head;
            } else {
                stream.codecpar.extradata = fmt.extra.clone();
            }
        }

        let input_idx = self.inputs.len();
        let mut input = SoutInput::new(fmt);
        input.stream_index = Some(stream_index);
        self.inputs.push(input);
        Ok(input_idx)
    }

    /// Port of `DelStream`.
    pub fn del_stream(&mut self, input_idx: usize) {
        self.logs.push(MuxLog {
            level: "dbg",
            message: "removing input".into(),
        });
        if let Some(input) = self.inputs.get_mut(input_idx) {
            input.stream_index = None;
            input.fifo.clear();
        }
    }

    /// Push a media frame into an input stream's FIFO.
    pub fn push_frame(&mut self, input_idx: usize, frame: VlcFrame) -> VlcResult<()> {
        let input = self
            .inputs
            .get_mut(input_idx)
            .ok_or_else(|| VlcError::InvalidArg("invalid input index".into()))?;
        input.push_frame(frame);
        Ok(())
    }

    /// Port of `Mux`.
    pub fn mux(&mut self) -> VlcResult<()> {
        if self.sys.b_error {
            return Err(VlcError::Generic("muxer in error state".into()));
        }

        if self.sys.b_write_header {
            self.logs.push(MuxLog {
                level: "dbg",
                message: "writing header".into(),
            });

            let parsed_opts = self
                .sys
                .mux_options
                .as_deref()
                .filter(|s| !s.is_empty())
                .map(parse_av_options)
                .unwrap_or_default();

            self.sys
                .oc
                .metadata
                .set("encoding_tool", format!("VLC {}", self.sys.vlc_version));

            let b_write_header = self.sys.b_write_header;
            let b_header_done = &mut self.sys.b_header_done;
            let b_write_keyframe = &mut self.sys.b_write_keyframe;
            let access = &mut self.access;
            let mut io_cb = |buf: &[u8], marker: AvIoDataMarkerType, time: i64| -> isize {
                io_write_typed_flags(
                    b_write_header,
                    b_header_done,
                    b_write_keyframe,
                    access,
                    buf,
                    marker,
                    time,
                )
            };

            let res = self
                .backend
                .write_header(&mut self.sys.oc, &parsed_opts, &mut io_cb);

            match res {
                Ok(unknown) => {
                    for key in unknown {
                        self.logs.push(MuxLog {
                            level: "err",
                            message: format!("Unknown option \"{key}\""),
                        });
                    }
                    self.sys.b_write_header = false;
                }
                Err(err) => {
                    self.logs.push(MuxLog {
                        level: "err",
                        message: format!("could not write header: {err}"),
                    });
                    self.sys.b_write_header = false;
                    self.sys.b_error = true;
                    return Err(err);
                }
            }
        }

        while let Some((input_idx, _dts)) = sout_mux_get_stream(&self.inputs, 1) {
            let _ = self.mux_block(input_idx);
        }

        Ok(())
    }

    /// Port of `MuxBlock`.
    fn mux_block(&mut self, input_idx: usize) -> VlcResult<()> {
        let input = self
            .inputs
            .get_mut(input_idx)
            .ok_or_else(|| VlcError::InvalidArg("invalid input index".into()))?;
        let data = input
            .fifo
            .pop_front()
            .ok_or_else(|| VlcError::Generic("empty input FIFO".into()))?;
        let stream_index = input
            .stream_index
            .ok_or_else(|| VlcError::Generic("removed input stream".into()))?;

        let stream_time_base = self
            .sys
            .oc
            .streams
            .get(stream_index)
            .ok_or_else(|| VlcError::Generic("missing output stream".into()))?
            .time_base;

        let mut pkt = AvPacket {
            data: data.data,
            stream_index,
            flags: 0,
            pts: 0,
            dts: 0,
        };

        if data.flags & BLOCK_FLAG_TYPE_I != 0 {
            if self.sys.oc.oformat.flags & AVFMT_ALLOW_FLUSH != 0 {
                let b_write_header = self.sys.b_write_header;
                let b_header_done = &mut self.sys.b_header_done;
                let b_write_keyframe = &mut self.sys.b_write_keyframe;
                let access = &mut self.access;
                let mut io_cb = |buf: &[u8], marker: AvIoDataMarkerType, time: i64| -> isize {
                    io_write_typed_flags(
                        b_write_header,
                        b_header_done,
                        b_write_keyframe,
                        access,
                        buf,
                        marker,
                        time,
                    )
                };
                let _ = self.backend.write_frame(&mut self.sys.oc, None, &mut io_cb);
            }
            self.sys.b_write_keyframe = true;
            pkt.flags |= AV_PKT_FLAG_KEY;
        }

        if data.pts >= VLC_TICK_0 {
            pkt.pts = av_rescale_q(data.pts - VLC_TICK_0, VLC_TIME_BASE_Q, stream_time_base);
        }
        if data.dts >= VLC_TICK_0 {
            pkt.dts = av_rescale_q(data.dts - VLC_TICK_0, VLC_TIME_BASE_Q, stream_time_base);
        }

        let b_write_header = self.sys.b_write_header;
        let b_header_done = &mut self.sys.b_header_done;
        let b_write_keyframe = &mut self.sys.b_write_keyframe;
        let access = &mut self.access;
        let mut io_cb = |buf: &[u8], marker: AvIoDataMarkerType, time: i64| -> isize {
            io_write_typed_flags(
                b_write_header,
                b_header_done,
                b_write_keyframe,
                access,
                buf,
                marker,
                time,
            )
        };

        if let Err(err) = self
            .backend
            .write_frame(&mut self.sys.oc, Some(&pkt), &mut io_cb)
        {
            self.logs.push(MuxLog {
                level: "err",
                message: format!(
                    "could not write frame (pts: {}, dts: {}) (pkt pts: {}, dts: {}): {}",
                    data.pts, data.dts, pkt.pts, pkt.dts, err
                ),
            });
            return Err(err);
        }

        Ok(())
    }

    /// Port of `Control`.
    pub fn control(&self, query: SoutMuxControl) -> VlcResult<SoutMuxControlReply> {
        match query {
            SoutMuxControl::CanAddStreamWhileMuxing => Ok(SoutMuxControlReply::CanAddStream(false)),
            SoutMuxControl::GetMime => Ok(SoutMuxControlReply::Mime(
                self.sys.oc.oformat.mime_type.clone(),
            )),
        }
    }

    /// Port of `IOWrite`.
    pub fn io_write(&mut self, buf: &[u8]) -> isize {
        io_write_flags(
            self.sys.b_write_header,
            self.sys.b_header_done,
            &mut self.sys.b_write_keyframe,
            &mut self.access,
            buf,
        )
    }

    /// Port of `IOWriteTyped`.
    pub fn io_write_typed(
        &mut self,
        buf: &[u8],
        marker_type: AvIoDataMarkerType,
        time: i64,
    ) -> isize {
        io_write_typed_flags(
            self.sys.b_write_header,
            &mut self.sys.b_header_done,
            &mut self.sys.b_write_keyframe,
            &mut self.access,
            buf,
            marker_type,
            time,
        )
    }

    /// Port of `IOSeek`.
    pub fn io_seek(&mut self, whence: SeekFrom) -> i64 {
        if !self.sys.can_seek {
            return -1;
        }
        match whence {
            SeekFrom::Start(offset) => self.access.seek(offset).unwrap_or(-1),
            SeekFrom::Current(_) | SeekFrom::End(_) => -1,
        }
    }
}

fn io_write_typed_flags<A: SoutAccessOut>(
    b_write_header: bool,
    b_header_done: &mut bool,
    b_write_keyframe: &mut bool,
    access: &mut A,
    buf: &[u8],
    marker_type: AvIoDataMarkerType,
    _time: i64,
) -> isize {
    if !*b_header_done && marker_type != AvIoDataMarkerType::Header {
        *b_header_done = true;
    }
    io_write_flags(b_write_header, *b_header_done, b_write_keyframe, access, buf)
}

fn io_write_flags<A: SoutAccessOut>(
    b_write_header: bool,
    b_header_done: bool,
    b_write_keyframe: &mut bool,
    access: &mut A,
    buf: &[u8],
) -> isize {
    let mut frame = VlcFrame::new(buf.to_vec());
    if b_write_header {
        frame.flags |= BLOCK_FLAG_HEADER;
    }
    if !b_header_done {
        frame.flags |= BLOCK_FLAG_HEADER;
    }
    if *b_write_keyframe {
        frame.flags |= BLOCK_FLAG_TYPE_I;
        *b_write_keyframe = false;
    }
    match access.write(frame) {
        Ok(0) | Err(_) => -1,
        Ok(n) => n as isize,
    }
}

/// Port of `sout_MuxGetStream`: select active input with earliest front-frame DTS.
pub fn sout_mux_get_stream(inputs: &[SoutInput], min_blocks: usize) -> Option<(usize, VlcTick)> {
    let mut best: Option<(usize, VlcTick)> = None;
    for (idx, input) in inputs.iter().enumerate() {
        if input.stream_index.is_none() || input.fifo.len() < min_blocks {
            continue;
        }
        if let Some(front) = input.fifo.front() {
            let dts = front.dts;
            match best {
                None => best = Some((idx, dts)),
                Some((_, best_dts)) if dts < best_dts => best = Some((idx, dts)),
                _ => {}
            }
        }
    }
    best
}

/// Port of `xiph_SplitHeaders` from `modules/demux/xiph.h` for Opus extradata parsing.
pub fn xiph_split_headers(extra: &[u8]) -> VlcResult<Vec<Vec<u8>>> {
    if extra.is_empty() {
        return Err(VlcError::Generic("empty xiph extradata".into()));
    }
    let count = (extra[0] as usize) + 1;
    if count > XIPH_MAX_HEADER_COUNT || 1 + extra[0] as usize > extra.len() {
        return Err(VlcError::Generic("invalid xiph header count".into()));
    }

    let mut pos = 1usize;
    let mut sizes = Vec::with_capacity(count);
    let mut total_payload_minus_last = 0usize;

    for _ in 0..(count - 1) {
        let mut sz = 0usize;
        loop {
            if pos >= extra.len() {
                return Err(VlcError::Generic("truncated xiph header sizes".into()));
            }
            let b = extra[pos];
            pos += 1;
            sz = sz
                .checked_add(b as usize)
                .ok_or_else(|| VlcError::Generic("xiph size overflow".into()))?;
            if b != 255 {
                break;
            }
        }
        total_payload_minus_last = total_payload_minus_last
            .checked_add(sz)
            .ok_or_else(|| VlcError::Generic("xiph total size overflow".into()))?;
        sizes.push(sz);
    }

    if pos + total_payload_minus_last > extra.len() {
        return Err(VlcError::Generic("truncated xiph payload".into()));
    }

    let mut packets = Vec::with_capacity(count);
    for sz in sizes {
        packets.push(extra[pos..pos + sz].to_vec());
        pos += sz;
    }
    packets.push(extra[pos..].to_vec());
    Ok(packets)
}

/// Map VLC video chroma FourCC to FFmpeg pixel format (`FindFfmpegChroma`).
pub fn find_ffmpeg_chroma(chroma: VlcFourcc) -> (AvPixelFormat, bool) {
    if chroma == VLC_CODEC_I420 {
        (AvPixelFormat::Yuv420p, false)
    } else if chroma == VLC_CODEC_YV12 {
        (AvPixelFormat::Yuv420p, true)
    } else if chroma == VLC_CODEC_NV12 {
        (AvPixelFormat::Nv12, false)
    } else if chroma == VLC_CODEC_RV24 {
        (AvPixelFormat::Rgb24, false)
    } else if chroma == VLC_CODEC_RGBA {
        (AvPixelFormat::Rgba, false)
    } else {
        (AvPixelFormat::None, false)
    }
}

/// Parse `"key=val,key2=val2"` option strings (`vlc_av_get_options`).
pub fn parse_av_options(opts: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for pair in opts.split(',') {
        let trimmed = pair.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            let k = k.trim();
            let v = v.trim();
            if !k.is_empty() {
                out.push((k.to_string(), v.to_string()));
            }
        }
    }
    out
}

/// Greatest common divisor for positive integers.
const fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

/// Exact rational reduction matching FFmpeg `av_reduce`.
pub fn av_reduce(num: i64, den: i64, max: i64) -> AvRational {
    if den == 0 {
        return AvRational::new(if num == 0 { 0 } else if num > 0 { 1 } else { -1 }, 0);
    }
    if num == 0 {
        return AvRational::new(0, 1);
    }

    let sign = if (num < 0) ^ (den < 0) { -1i64 } else { 1i64 };
    let mut a0: (u128, u128) = (0, 1);
    let mut a1: (u128, u128) = (1, 0);

    let mut u = num.unsigned_abs();
    let mut v = den.unsigned_abs();
    let g = gcd_u64(u, v);
    u /= g;
    v /= g;

    let max_u = max.max(1) as u128;
    if (u as u128) <= max_u && (v as u128) <= max_u {
        return AvRational::new((u as i64 * sign) as i32, v as i32);
    }

    let mut nu = u as u128;
    let mut de = v as u128;
    while de != 0 {
        let q = nu / de;
        let r = nu % de;
        let next = (q * a1.0 + a0.0, q * a1.1 + a0.1);
        if next.0 > max_u || next.1 > max_u {
            break;
        }
        a0 = a1;
        a1 = next;
        nu = de;
        de = r;
    }

    if a1.1 == 0 {
        AvRational::new(0, 1)
    } else {
        AvRational::new(((a1.0 as i64) * sign) as i32, a1.1 as i32)
    }
}

/// Rescale `a * bq / cq` using 128-bit arithmetic (`av_rescale_q`).
pub fn av_rescale_q(a: i64, bq: AvRational, cq: AvRational) -> i64 {
    let b = (bq.num as i128) * (cq.den as i128);
    let c = (bq.den as i128) * (cq.num as i128);
    if c == 0 {
        return 0;
    }
    let num = (a as i128) * b;
    let sign = if (num < 0) ^ (c < 0) { -1i128 } else { 1i128 };
    let abs_num = num.abs();
    let abs_c = c.abs();
    let rounded = (abs_num + (abs_c / 2)) / abs_c;
    (rounded * sign).clamp(i64::MIN as i128, i64::MAX as i128) as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_opus_xiph_extradata() -> Vec<u8> {
        // 2 packets -> header count byte = 1, size[0] = 19, then 19-byte OpusHead + 4-byte OpusTags.
        let mut extra = vec![1u8, 19u8];
        extra.extend_from_slice(b"OpusHead\x01\x02\x38\x01\x80\xbb\x00\x00\x00\x00\x00");
        extra.extend_from_slice(b"Tags");
        assert_eq!(extra.len(), 2 + 19 + 4);
        extra
    }

    #[test]
    fn xiph_split_and_math_helpers() {
        let opus_extra = make_opus_xiph_extradata();
        let packets = xiph_split_headers(&opus_extra).expect("valid xiph opus extradata");
        assert_eq!(packets.len(), 2);
        assert_eq!(packets[0].len(), 19);
        assert_eq!(&packets[0][0..8], b"OpusHead");
        assert_eq!(&packets[1], b"Tags");

        let sar = av_reduce(1920, 1080, MAX_SAR_REDUCE);
        assert_eq!(sar, AvRational::new(16, 9));
        assert_eq!(av_reduce(3000, 1001, 1000), AvRational::new(998, 333));

        let tb_25fps = AvRational::new(1, 25);
        // 2 seconds in VLC ticks -> 50 frames at 1/25s timebase.
        assert_eq!(av_rescale_q(2 * CLOCK_FREQ, VLC_TIME_BASE_Q, tb_25fps), 50);
    }

    #[test]
    fn open_add_streams_mux_and_close_round_trip() {
        let access = BufferAccessOut::new("file", "out.mp4", true);
        let cfg = MuxConfig {
            mux_name: None,
            options: Some("movflags=faststart,unknown_opt=1".into()),
            reset_ts: true,
            vlc_version: "4.0.0-test".into(),
        };
        let mut mux = AvformatMux::open_mux(access, DefaultAvformatBackend::default(), cfg)
            .expect("open_mux should succeed");

        assert_eq!(mux.sys.oc.avoid_negative_ts, AVFMT_AVOID_NEG_TS_MAKE_ZERO);
        assert_eq!(
            mux.control(SoutMuxControl::CanAddStreamWhileMuxing)
                .unwrap(),
            SoutMuxControlReply::CanAddStream(false)
        );
        assert_eq!(
            mux.control(SoutMuxControl::GetMime).unwrap(),
            SoutMuxControlReply::Mime("video/mp4".into())
        );

        let v_fmt = EsFormat {
            cat: EsCategory::Video,
            codec: VLC_CODEC_H264,
            bitrate: 0,
            video: VideoFormat {
                frame_rate: 30,
                frame_rate_base: 1,
                visible_width: 1280,
                visible_height: 720,
                sar_num: 1,
                sar_den: 1,
                ..VideoFormat::default()
            },
            ..EsFormat::default()
        };
        let v_idx = mux.add_stream(v_fmt).expect("video stream added");
        assert_eq!(mux.sys.oc.streams[0].codecpar.bit_rate, DEFAULT_VIDEO_BITRATE as i64);

        let o_fmt = EsFormat {
            cat: EsCategory::Audio,
            codec: VLC_CODEC_OPUS,
            bitrate: 128_000,
            extra: make_opus_xiph_extradata(),
            audio: AudioFormat {
                channels: 2,
                rate: 48_000,
            },
            ..EsFormat::default()
        };
        let o_idx = mux.add_stream(o_fmt).expect("opus stream added");
        assert_eq!(mux.sys.oc.streams[1].codecpar.extradata.len(), 19);

        let mut keyframe = VlcFrame::new(vec![0x00, 0x00, 0x00, 0x01, 0x65]);
        keyframe.flags = BLOCK_FLAG_TYPE_I;
        keyframe.pts = VLC_TICK_0 + vlc_tick_from_ms(100);
        keyframe.dts = VLC_TICK_0 + vlc_tick_from_ms(100);
        mux.push_frame(v_idx, keyframe).unwrap();

        let mut audio = VlcFrame::new(vec![0xAA, 0xBB, 0xCC]);
        audio.pts = VLC_TICK_0 + vlc_tick_from_ms(20);
        audio.dts = VLC_TICK_0 + vlc_tick_from_ms(20);
        mux.push_frame(o_idx, audio).unwrap();

        mux.mux().expect("mux succeeds");
        assert!(!mux.sys.b_write_header);
        assert!(mux.sys.b_header_done);
        assert_eq!(mux.sys.oc.packets_written.len(), 2);
        assert_eq!(mux.sys.oc.flushes, 1);
        // Audio has earlier DTS (20ms vs 100ms), so it is muxed first.
        assert_eq!(mux.sys.oc.packets_written[0].stream_index, 1);
        assert_eq!(mux.sys.oc.packets_written[1].stream_index, 0);
        assert_eq!(mux.sys.oc.packets_written[1].flags & AV_PKT_FLAG_KEY, AV_PKT_FLAG_KEY);

        assert_eq!(mux.io_seek(SeekFrom::Current(4)), -1);
        assert_eq!(mux.io_seek(SeekFrom::Start(0)), 0);

        let access = mux.close_mux().expect("close_mux succeeds");
        assert!(access.written_blocks.len() >= 4);
        assert_ne!(access.written_blocks[0].flags & BLOCK_FLAG_HEADER, 0);
    }

    #[test]
    fn error_handling_invalid_format_opus_and_header_failure() {
        let bad_access = BufferAccessOut::new("file", "out.unknown_ext", false);
        let err = AvformatMux::open_mux(
            bad_access,
            DefaultAvformatBackend::default(),
            MuxConfig::default(),
        );
        assert!(err.is_err());

        let access = BufferAccessOut::new("dummy", "out.mp4", false);
        let mut mux = AvformatMux::open_mux(
            access,
            DefaultAvformatBackend {
                fail_header: true,
                ..DefaultAvformatBackend::default()
            },
            MuxConfig::default(),
        )
        .unwrap();
        assert_eq!(mux.sys.oc.url.as_deref(), Some("out.mp4"));

        let bad_opus = EsFormat {
            cat: EsCategory::Audio,
            codec: VLC_CODEC_OPUS,
            extra: vec![0x00, 0x01, 0x02],
            ..EsFormat::default()
        };
        assert!(mux.add_stream(bad_opus).is_err());

        let bad_cat = EsFormat {
            cat: EsCategory::Data,
            codec: VLC_CODEC_H264,
            ..EsFormat::default()
        };
        assert!(mux.add_stream(bad_cat).is_err());

        assert!(mux.mux().is_err());
        assert!(mux.sys.b_error);
        // Subsequent mux calls fail immediately while b_error is set.
        assert!(mux.mux().is_err());
    }
}
