//! Pure-Rust port of `videolan/vlc` `modules/stream_out/record.c` (record stream output module).
//!
//! Upstream provenance:
//! - Source: `modules/stream_out/record.c` (Copyright (C) 2008-2009 VLC authors and VideoLAN,
//!   Author: Laurent Aimar <fenrir@via.ecp.fr>)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::VecDeque;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Option label for `"sout-record-dst-prefix"`.
pub const DST_PREFIX_TEXT: &str = "Destination prefix";
/// Long option description for `"sout-record-dst-prefix"`.
pub const DST_PREFIX_LONGTEXT: &str = "Prefix of the destination file automatically generated";
/// Stream output configuration prefix (`SOUT_CFG_PREFIX`).
pub const SOUT_CFG_PREFIX: &str = "sout-record-";
/// Default destination file prefix when `"sout-record-dst-prefix"` is empty.
pub const DEFAULT_DST_PREFIX: &str = "sout-record-";
/// Module sout option keys (`ppsz_sout_options`).
pub const SOUT_OPTIONS: &[&str] = &["dst-prefix"];

/// Default maximum buffering time before starting output (30 seconds).
pub const DEFAULT_MAX_WAIT: VlcTick = vlc_tick_from_sec(30);
/// Default maximum buffered byte size before starting output (20 MiB).
pub const DEFAULT_MAX_SIZE: usize = 20 * 1024 * 1024;
/// Low-memory maximum buffering time (`OPTIMIZE_MEMORY`, 5 seconds).
pub const OPTIMIZE_MEMORY_MAX_WAIT: VlcTick = vlc_tick_from_sec(5);
/// Low-memory maximum buffered byte size (`OPTIMIZE_MEMORY`, 1 MiB).
pub const OPTIMIZE_MEMORY_MAX_SIZE: usize = 1 * 1024 * 1024;

/// Intra-frame flag (`BLOCK_FLAG_TYPE_I` / `VLC_FRAME_FLAG_TYPE_I`).
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;
/// Predicted frame flag (`BLOCK_FLAG_TYPE_P` / `VLC_FRAME_FLAG_TYPE_P`).
pub const BLOCK_FLAG_TYPE_P: u32 = 0x0004;
/// Bidirectionally predicted frame flag (`BLOCK_FLAG_TYPE_B` / `VLC_FRAME_FLAG_TYPE_B`).
pub const BLOCK_FLAG_TYPE_B: u32 = 0x0008;
/// Inter-frame flag (`BLOCK_FLAG_TYPE_PB` / `VLC_FRAME_FLAG_TYPE_PB`).
pub const BLOCK_FLAG_TYPE_PB: u32 = 0x0010;
/// Frame-type bitmask (`BLOCK_FLAG_TYPE_MASK`).
pub const BLOCK_FLAG_TYPE_MASK: u32 =
    BLOCK_FLAG_TYPE_I | BLOCK_FLAG_TYPE_P | BLOCK_FLAG_TYPE_B | BLOCK_FLAG_TYPE_PB;

// Codec FourCC constants referenced by `p_muxers` in `record.c` (from `include/vlc_fourcc.h`).
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_MP2: VlcFourcc = VlcFourcc::from_bytes(*b"mp2 ");
pub const VLC_CODEC_MP3: VlcFourcc = VlcFourcc::from_bytes(*b"mp3 ");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const VLC_CODEC_MUSEPACK7: VlcFourcc = VlcFourcc::from_bytes(*b"MPC ");
pub const VLC_CODEC_MUSEPACK8: VlcFourcc = VlcFourcc::from_bytes(*b"MPCK");
pub const VLC_CODEC_APE: VlcFourcc = VlcFourcc::from_bytes(*b"APE ");
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S24L: VlcFourcc = VlcFourcc::from_bytes(*b"s24l");
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32B;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;
pub const VLC_CODEC_VORBIS: VlcFourcc = VlcFourcc::from_bytes(*b"vorb");
pub const VLC_CODEC_SPEEX: VlcFourcc = VlcFourcc::from_bytes(*b"spx ");
pub const VLC_CODEC_FLAC: VlcFourcc = VlcFourcc::from_bytes(*b"flac");
pub const VLC_CODEC_SUBT: VlcFourcc = VlcFourcc::from_bytes(*b"subt");
pub const VLC_CODEC_THEORA: VlcFourcc = VlcFourcc::from_bytes(*b"theo");
pub const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
pub const VLC_CODEC_WMA1: VlcFourcc = VlcFourcc::from_bytes(*b"WMA1");
pub const VLC_CODEC_WMA2: VlcFourcc = VlcFourcc::from_bytes(*b"WMA2");
pub const VLC_CODEC_WMAP: VlcFourcc = VlcFourcc::from_bytes(*b"WMAP");
pub const VLC_CODEC_WMAL: VlcFourcc = VlcFourcc::from_bytes(*b"WMAL");
pub const VLC_CODEC_WMAS: VlcFourcc = VlcFourcc::from_bytes(*b"WMAS");
pub const VLC_CODEC_WMV1: VlcFourcc = VlcFourcc::from_bytes(*b"WMV1");
pub const VLC_CODEC_WMV2: VlcFourcc = VlcFourcc::from_bytes(*b"WMV2");
pub const VLC_CODEC_WMV3: VlcFourcc = VlcFourcc::from_bytes(*b"WMV3");
pub const VLC_CODEC_VC1: VlcFourcc = VlcFourcc::from_bytes(*b"VC-1");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
pub const VLC_CODEC_AV1: VlcFourcc = VlcFourcc::from_bytes(*b"av01");
pub const VLC_CODEC_QTXT: VlcFourcc = VlcFourcc::from_bytes(*b"qtxt");
pub const VLC_CODEC_TX3G: VlcFourcc = VlcFourcc::from_bytes(*b"tx3g");
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_CODEC_MP2V: VlcFourcc = VlcFourcc::from_bytes(*b"mp2v");
pub const VLC_CODEC_MP1V: VlcFourcc = VlcFourcc::from_bytes(*b"mp1v");
pub const VLC_CODEC_DVD_LPCM: VlcFourcc = VlcFourcc::from_bytes(*b"lpcm");
pub const VLC_CODEC_SPU: VlcFourcc = VlcFourcc::from_bytes(*b"spu ");
pub const VLC_CODEC_DVBS: VlcFourcc = VlcFourcc::from_bytes(*b"dvbs");
pub const VLC_CODEC_TELETEXT: VlcFourcc = VlcFourcc::from_bytes(*b"telx");
pub const VLC_CODEC_VP8: VlcFourcc = VlcFourcc::from_bytes(*b"VP80");
pub const VLC_CODEC_VP9: VlcFourcc = VlcFourcc::from_bytes(*b"VP90");

/// Native muxer compatibility description (`muxer_properties_t`).
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct MuxerProperties {
    pub muxer: &'static str,
    pub extension: &'static str,
    pub es_max: usize,
    pub codecs: &'static [VlcFourcc],
}

/// Table of native codec support (`p_muxers`).
///
/// Ordered from narrow single-stream raw formats to general multi-stream containers.
/// If no entry matches all active elementary streams, [`PROBE_MUXERS`] is probed instead.
pub const MUXERS: &[MuxerProperties] = &[
    MuxerProperties {
        muxer: "raw",
        extension: "mp3",
        es_max: 1,
        codecs: &[VLC_CODEC_MPGA, VLC_CODEC_MP2, VLC_CODEC_MP3],
    },
    MuxerProperties {
        muxer: "raw",
        extension: "a52",
        es_max: 1,
        codecs: &[VLC_CODEC_A52, VLC_CODEC_EAC3],
    },
    MuxerProperties {
        muxer: "raw",
        extension: "dts",
        es_max: 1,
        codecs: &[VLC_CODEC_DTS],
    },
    MuxerProperties {
        muxer: "raw",
        extension: "mpc",
        es_max: 1,
        codecs: &[VLC_CODEC_MUSEPACK7, VLC_CODEC_MUSEPACK8],
    },
    MuxerProperties {
        muxer: "raw",
        extension: "ape",
        es_max: 1,
        codecs: &[VLC_CODEC_APE],
    },
    MuxerProperties {
        muxer: "wav",
        extension: "wav",
        es_max: 1,
        codecs: &[
            VLC_CODEC_U8,
            VLC_CODEC_S16L,
            VLC_CODEC_S24L,
            VLC_CODEC_S32L,
            VLC_CODEC_FL32,
        ],
    },
    MuxerProperties {
        muxer: "ogg",
        extension: "ogg",
        es_max: i32::MAX as usize,
        codecs: &[
            VLC_CODEC_VORBIS,
            VLC_CODEC_SPEEX,
            VLC_CODEC_FLAC,
            VLC_CODEC_SUBT,
            VLC_CODEC_THEORA,
            VLC_CODEC_OPUS,
        ],
    },
    MuxerProperties {
        muxer: "asf",
        extension: "asf",
        es_max: 127,
        codecs: &[
            VLC_CODEC_WMA1,
            VLC_CODEC_WMA2,
            VLC_CODEC_WMAP,
            VLC_CODEC_WMAL,
            VLC_CODEC_WMAS,
            VLC_CODEC_WMV1,
            VLC_CODEC_WMV2,
            VLC_CODEC_WMV3,
            VLC_CODEC_VC1,
        ],
    },
    MuxerProperties {
        muxer: "mp4",
        extension: "mp4",
        es_max: i32::MAX as usize,
        codecs: &[
            VLC_CODEC_MP4A,
            VLC_CODEC_A52,
            VLC_CODEC_EAC3,
            VLC_CODEC_DTS,
            VLC_CODEC_H264,
            VLC_CODEC_MP4V,
            VLC_CODEC_HEVC,
            VLC_CODEC_AV1,
            VLC_CODEC_SUBT,
            VLC_CODEC_QTXT,
            VLC_CODEC_TX3G,
        ],
    },
    MuxerProperties {
        muxer: "ps",
        extension: "mpg",
        es_max: 16,
        codecs: &[
            VLC_CODEC_MPGV,
            VLC_CODEC_MP2V,
            VLC_CODEC_MP1V,
            VLC_CODEC_MPGA,
            VLC_CODEC_DVD_LPCM,
            VLC_CODEC_A52,
            VLC_CODEC_DTS,
            VLC_CODEC_SPU,
        ],
    },
    MuxerProperties {
        muxer: "avi",
        extension: "avi",
        es_max: 100,
        codecs: &[
            VLC_CODEC_A52,
            VLC_CODEC_MPGA,
            VLC_CODEC_WMA1,
            VLC_CODEC_WMA2,
            VLC_CODEC_WMAP,
            VLC_CODEC_WMAL,
            VLC_CODEC_U8,
            VLC_CODEC_S16L,
            VLC_CODEC_S24L,
            VLC_CODEC_MP4V,
        ],
    },
    MuxerProperties {
        muxer: "ts",
        extension: "ts",
        es_max: 8000,
        codecs: &[
            VLC_CODEC_MPGV,
            VLC_CODEC_MP2V,
            VLC_CODEC_MP1V,
            VLC_CODEC_H264,
            VLC_CODEC_HEVC,
            VLC_CODEC_MPGA,
            VLC_CODEC_MP2,
            VLC_CODEC_MP3,
            VLC_CODEC_DVD_LPCM,
            VLC_CODEC_A52,
            VLC_CODEC_EAC3,
            VLC_CODEC_DTS,
            VLC_CODEC_MP4A,
            VLC_CODEC_DVBS,
            VLC_CODEC_TELETEXT,
        ],
    },
    MuxerProperties {
        muxer: "avformat{mux=webm}",
        extension: "webm",
        es_max: 32,
        codecs: &[
            VLC_CODEC_VP8,
            VLC_CODEC_VP9,
            VLC_CODEC_VORBIS,
            VLC_CODEC_OPUS,
        ],
    },
    MuxerProperties {
        muxer: "mkv",
        extension: "mkv",
        es_max: 32,
        codecs: &[
            VLC_CODEC_H264,
            VLC_CODEC_HEVC,
            VLC_CODEC_MP4V,
            VLC_CODEC_A52,
            VLC_CODEC_EAC3,
            VLC_CODEC_DTS,
            VLC_CODEC_MP4A,
            VLC_CODEC_VORBIS,
            VLC_CODEC_FLAC,
        ],
    },
];

/// Fallback muxers probed in order when no entry in [`MUXERS`] matches (`ppsz_muxers`).
pub const PROBE_MUXERS: &[(&str, &str)] = &[
    ("avi", "avi"),
    ("mp4", "mp4"),
    ("ogg", "ogg"),
    ("asf", "asf"),
    ("ts", "ts"),
    ("ps", "mpg"),
    ("mkv", "mkv"),
];

/// Elementary stream format subset inspected by the record sout module (`es_format_t`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
}

impl EsFormat {
    pub const fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self { cat, codec }
    }
}

/// Opaque track handle returned by [`RecordStream::add`].
pub type TrackId = u64;

/// Opaque downstream elementary stream handle returned by [`SoutChainOutput::add_es`].
pub type OutEsId = u64;

/// Downstream stream output chain (`sout_stream_t *p_out`).
pub trait SoutChainOutput {
    /// Adds an elementary stream to the downstream chain (`sout_StreamIdAdd`).
    /// Returns `None` if the muxer rejects this format.
    fn add_es(&mut self, fmt: &EsFormat, es_id: Option<&str>) -> Option<OutEsId>;

    /// Removes a previously added elementary stream (`sout_StreamIdDel`).
    fn del_es(&mut self, out_id: OutEsId);

    /// Sends one or more frames to the downstream elementary stream (`sout_StreamIdSend`).
    fn send_es(&mut self, out_id: OutEsId, frames: Vec<VlcFrame>) -> VlcResult<()>;
}

/// Environment and chain-factory interface required by [`RecordStream`].
pub trait RecordBackend {
    type Output: SoutChainOutput;

    /// Instantiates a downstream sout chain from a chain specification (`sout_StreamChainNew`).
    fn open_chain(&mut self, chain_spec: &str) -> VlcResult<Self::Output>;

    /// Publishes the recorded filename to the nearest ancestor `"record-file"` variable
    /// (`set_record_file_var`).
    fn set_record_file(&mut self, escaped_file: &str);

    /// Generates a temporary file path for muxer probing (`tempnam(NULL, "vlc")`).
    fn temp_file(&mut self, prefix: &str) -> Option<String>;

    /// Deletes a temporary probe file (`vlc_unlink`).
    fn unlink_file(&mut self, path: &str);

    /// Returns the current monotonic tick (`vlc_tick_now`).
    fn now(&self) -> VlcTick {
        monotonic_tick_now()
    }
}

/// Configuration for [`RecordStream::open`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RecordConfig {
    pub dst_prefix: String,
    pub max_wait: VlcTick,
    pub max_size: usize,
}

impl Default for RecordConfig {
    fn default() -> Self {
        Self {
            dst_prefix: DEFAULT_DST_PREFIX.to_owned(),
            max_wait: DEFAULT_MAX_WAIT,
            max_size: DEFAULT_MAX_SIZE,
        }
    }
}

impl RecordConfig {
    /// Applies the upstream `OPTIMIZE_MEMORY` thresholds (5 s / 1 MiB).
    pub fn optimize_memory(mut self) -> Self {
        self.max_wait = OPTIMIZE_MEMORY_MAX_WAIT;
        self.max_size = OPTIMIZE_MEMORY_MAX_SIZE;
        self
    }
}

/// Per-elementary-stream state (`sout_stream_id_sys_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct RecordStreamId {
    pub handle: TrackId,
    pub fmt: EsFormat,
    pub es_id: Option<String>,
    pub queue: VecDeque<VlcFrame>,
    pub out_id: Option<OutEsId>,
    pub wait_key: bool,
    pub wait_start: bool,
}

/// Record stream output state machine (`sout_stream_sys_t`).
#[derive(Debug)]
pub struct RecordStream<B: RecordBackend> {
    prefix: String,
    out: Option<B::Output>,
    date_start: VlcTick,
    size: usize,
    max_wait: VlcTick,
    max_size: usize,
    drop: bool,
    tracks: Vec<RecordStreamId>,
    dts_start: VlcTick,
    next_handle: TrackId,
    backend: B,
}

/// Returns a non-invalid wall/monotonic tick (`>= VLC_TICK_0`).
pub fn monotonic_tick_now() -> VlcTick {
    let us = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_micros() as i64)
        .unwrap_or(0);
    us.max(VLC_TICK_0)
}

/// Escapes `'`, `"`, and `\` with a leading backslash (`config_StringEscape`).
pub fn config_string_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if ch == '\'' || ch == '"' || ch == '\\' {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// Returns the frame's DTS if valid, otherwise its PTS (`BlockTick`).
pub fn block_tick(frame: Option<&VlcFrame>) -> VlcTick {
    match frame {
        None => VLC_TICK_INVALID,
        Some(f) if f.dts != VLC_TICK_INVALID => f.dts,
        Some(f) => f.pts,
    }
}

/// Formats `(escaped_file, chain_spec)` as built in `OutputNew`.
pub fn format_output_chain(muxer: &str, prefix: &str, extension: Option<&str>) -> (String, String) {
    let raw_file = match extension {
        Some(ext) => format!("{prefix}.{ext}"),
        None => prefix.to_owned(),
    };
    let escaped_file = config_string_escape(&raw_file);
    let chain_spec = format!(
        "std{{access=file{{no-append,no-format,no-overwrite}},mux={muxer},dst='{escaped_file}'}}"
    );
    (escaped_file, chain_spec)
}

/// Selects the first native muxer from [`MUXERS`] supporting all supplied stream formats
/// within `es_max`.
pub fn select_native_muxer(formats: &[&EsFormat]) -> Option<&'static MuxerProperties> {
    MUXERS.iter().find(|mux| {
        formats.len() <= mux.es_max
            && formats
                .iter()
                .all(|fmt| mux.codecs.contains(&fmt.codec))
    })
}

impl<B: RecordBackend> RecordStream<B> {
    /// Opens a record stream output instance (`Open`).
    pub fn open(config: RecordConfig, backend: B) -> VlcResult<Self> {
        let prefix = if config.dst_prefix.is_empty() {
            DEFAULT_DST_PREFIX.to_owned()
        } else {
            config.dst_prefix
        };

        Ok(Self {
            prefix,
            out: None,
            date_start: VLC_TICK_INVALID,
            size: 0,
            max_wait: config.max_wait,
            max_size: config.max_size,
            drop: false,
            tracks: Vec::new(),
            dts_start: 0,
            next_handle: 1,
            backend,
        })
    }

    /// Closes the record stream output and deletes any active downstream chain (`Close`).
    pub fn close(mut self) -> B {
        if let Some(mut out) = self.out.take() {
            for track in &mut self.tracks {
                if let Some(out_id) = track.out_id.take() {
                    out.del_es(out_id);
                }
            }
        }
        self.tracks.clear();
        self.backend
    }

    /// Adds a new elementary stream to be recorded (`Add`).
    pub fn add(&mut self, fmt: EsFormat, es_id: Option<String>) -> TrackId {
        let handle = self.next_handle;
        self.next_handle += 1;

        self.tracks.push(RecordStreamId {
            handle,
            fmt,
            es_id,
            queue: VecDeque::new(),
            out_id: None,
            wait_key: true,
            wait_start: true,
        });

        handle
    }

    /// Removes an elementary stream, starting output first if not yet started (`Del`).
    pub fn del(&mut self, handle: TrackId) -> VlcResult<()> {
        if self.out.is_none() {
            self.output_start();
        }

        let Some(idx) = self.tracks.iter().position(|t| t.handle == handle) else {
            return Err(VlcError::NotFound(format!(
                "unknown record track handle {handle}"
            )));
        };

        let mut track = self.tracks.remove(idx);
        track.queue.clear();

        if let (Some(out_id), Some(out)) = (track.out_id.take(), self.out.as_mut()) {
            out.del_es(out_id);
        }

        if self.tracks.is_empty() && self.out.is_none() {
            self.drop = false;
        }

        Ok(())
    }

    /// Sends frames for a track using the backend clock (`Send`).
    pub fn send(&mut self, handle: TrackId, frames: Vec<VlcFrame>) -> VlcResult<()> {
        let now = self.backend.now();
        self.send_at(handle, frames, now)
    }

    /// Sends a single frame for a track using the backend clock.
    pub fn send_frame(&mut self, handle: TrackId, frame: VlcFrame) -> VlcResult<()> {
        self.send(handle, vec![frame])
    }

    /// Sends a single frame for a track at an explicit timestamp `now`.
    pub fn send_frame_at(
        &mut self,
        handle: TrackId,
        frame: VlcFrame,
        now: VlcTick,
    ) -> VlcResult<()> {
        self.send_at(handle, vec![frame], now)
    }

    /// Sends frames for a track at an explicit timestamp `now` (`Send`).
    pub fn send_at(
        &mut self,
        handle: TrackId,
        frames: Vec<VlcFrame>,
        now: VlcTick,
    ) -> VlcResult<()> {
        let Some(idx) = self.tracks.iter().position(|t| t.handle == handle) else {
            return Err(VlcError::NotFound(format!(
                "unknown record track handle {handle}"
            )));
        };

        if self.date_start == VLC_TICK_INVALID {
            self.date_start = now;
        }

        if self.out.is_none()
            && (now.saturating_sub(self.date_start) > self.max_wait || self.size > self.max_size)
        {
            self.output_start();
        }

        self.output_send(idx, frames);
        Ok(())
    }

    /// Forces recording output startup if not already started.
    pub fn flush_start(&mut self) {
        if self.out.is_none() {
            self.output_start();
        }
    }

    pub fn prefix(&self) -> &str {
        &self.prefix
    }

    pub fn is_started(&self) -> bool {
        self.out.is_some()
    }

    pub fn is_dropping(&self) -> bool {
        self.drop
    }

    pub fn buffered_bytes(&self) -> usize {
        self.size
    }

    pub fn dts_start(&self) -> VlcTick {
        self.dts_start
    }

    pub fn track_count(&self) -> usize {
        self.tracks.len()
    }

    pub fn backend(&self) -> &B {
        &self.backend
    }

    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Creates a downstream chain and registers all active tracks (`OutputNew`).
    fn output_new(
        &mut self,
        muxer: &str,
        prefix: &str,
        extension: Option<&str>,
    ) -> VlcResult<usize> {
        let (escaped_file, chain_spec) = format_output_chain(muxer, prefix, extension);
        let mut out = self.backend.open_chain(&chain_spec)?;

        let mut count = 0usize;
        for track in &mut self.tracks {
            track.out_id = out.add_es(&track.fmt, track.es_id.as_deref());
            if track.out_id.is_some() {
                count += 1;
            }
        }

        self.out = Some(out);
        if extension.is_some() {
            self.backend.set_record_file(&escaped_file);
        }

        Ok(count)
    }

    /// Selects or probes the muxer, opens output, computes `dts_start`, and drains buffered
    /// frames in DTS order (`OutputStart`).
    fn output_start(&mut self) {
        if self.drop {
            return;
        }

        // From now on drop packets that cannot be handled.
        self.drop = true;

        let formats: Vec<&EsFormat> = self.tracks.iter().map(|t| &t.fmt).collect();
        let (muxer, extension) = if let Some(native) = select_native_muxer(&formats) {
            (native.muxer, native.extension)
        } else {
            let mut best_idx = 0usize;
            let mut best_es = 0usize;

            for (i, &(probe_muxer, _)) in PROBE_MUXERS.iter().enumerate() {
                let Some(tmp_file) = self.backend.temp_file("vlc") else {
                    continue;
                };

                let probe_res = self.output_new(probe_muxer, &tmp_file, None);
                let Ok(es_count) = probe_res else {
                    self.backend.unlink_file(&tmp_file);
                    continue;
                };

                if let Some(mut out) = self.out.take() {
                    for track in &mut self.tracks {
                        if let Some(out_id) = track.out_id.take() {
                            out.del_es(out_id);
                        }
                    }
                }
                self.backend.unlink_file(&tmp_file);

                if es_count > best_es {
                    best_es = es_count;
                    best_idx = i;

                    if best_es >= self.tracks.len() {
                        break;
                    }
                }
            }

            PROBE_MUXERS[best_idx]
        };

        let prefix = self.prefix.clone();
        if self.output_new(muxer, &prefix, Some(extension)).is_err() {
            return;
        }

        // Compute highest timestamp of first I-frame over all accepted streams.
        self.dts_start = 0;
        let mut highest_head_dts: VlcTick = 0;

        for track in &self.tracks {
            if track.out_id.is_none() || track.queue.is_empty() {
                continue;
            }

            let mut dts = block_tick(track.queue.front());
            if dts > highest_head_dts
                && (track.fmt.cat == EsCategory::Audio || track.fmt.cat == EsCategory::Video)
            {
                highest_head_dts = dts;
            }

            for frame in &track.queue {
                if (frame.flags & BLOCK_FLAG_TYPE_I) != 0 {
                    dts = block_tick(Some(frame));
                    break;
                }
            }

            if dts > self.dts_start {
                self.dts_start = dts;
            }
        }

        if self.dts_start == 0 {
            self.dts_start = highest_head_dts;
        }

        // Dequeue buffered frames across all streams in DTS order.
        loop {
            let mut cand_idx: Option<usize> = None;
            let mut cand_dts: VlcTick = VLC_TICK_INVALID;

            for (i, track) in self.tracks.iter().enumerate() {
                if track.out_id.is_none() || track.queue.is_empty() {
                    continue;
                }

                let mut id_dts = VLC_TICK_INVALID;
                for frame in &track.queue {
                    id_dts = block_tick(Some(frame));
                    if id_dts != VLC_TICK_INVALID {
                        break;
                    }
                }

                if id_dts == VLC_TICK_INVALID {
                    cand_idx = Some(i);
                    break;
                }

                if cand_idx.is_none() || cand_dts > id_dts {
                    cand_idx = Some(i);
                    cand_dts = id_dts;
                }
            }

            let Some(idx) = cand_idx else {
                break;
            };

            let Some(frame) = self.tracks[idx].queue.pop_front() else {
                break;
            };

            if block_tick(Some(&frame)) >= self.dts_start {
                self.output_send(idx, vec![frame]);
            }
        }
    }

    /// Sends or buffers incoming frames for a track (`OutputSend`).
    fn output_send(&mut self, track_idx: usize, frames: Vec<VlcFrame>) {
        if frames.is_empty() {
            return;
        }

        if let Some(out_id) = self.tracks[track_idx].out_id {
            let head_flags = frames[0].flags;
            let head_dts = frames[0].dts;
            let track = &mut self.tracks[track_idx];

            // Wait until the first key frame (if needed) and to be beyond dts_start
            // (for streams without key frame types).
            if track.wait_key {
                if (head_flags & BLOCK_FLAG_TYPE_I) != 0 {
                    track.wait_key = false;
                    track.wait_start = false;
                }
                if (head_flags & BLOCK_FLAG_TYPE_MASK) == 0 {
                    track.wait_key = false;
                }
            }

            if track.wait_start && head_dts >= self.dts_start {
                track.wait_start = false;
            }

            if !track.wait_key && !track.wait_start {
                if let Some(out) = self.out.as_mut() {
                    let _ = out.send_es(out_id, frames);
                }
            }
        } else if !self.drop {
            let added_bytes: usize = frames.iter().map(|f| f.data.len()).sum();
            self.size += added_bytes;
            self.tracks[track_idx].queue.extend(frames);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Debug, Default)]
    struct MockOutput {
        accepted_codecs: Vec<VlcFourcc>,
        next_es_id: OutEsId,
        active_es: Vec<OutEsId>,
        sent: Vec<(OutEsId, Vec<VlcFrame>)>,
    }

    impl SoutChainOutput for MockOutput {
        fn add_es(&mut self, fmt: &EsFormat, _es_id: Option<&str>) -> Option<OutEsId> {
            if !self.accepted_codecs.is_empty() && !self.accepted_codecs.contains(&fmt.codec) {
                return None;
            }
            self.next_es_id += 1;
            let id = self.next_es_id;
            self.active_es.push(id);
            Some(id)
        }

        fn del_es(&mut self, out_id: OutEsId) {
            self.active_es.retain(|&id| id != out_id);
        }

        fn send_es(&mut self, out_id: OutEsId, frames: Vec<VlcFrame>) -> VlcResult<()> {
            self.sent.push((out_id, frames));
            Ok(())
        }
    }

    #[derive(Debug, Default)]
    struct MockBackend {
        opened_chains: Vec<String>,
        muxer_accepts: HashMap<String, Vec<VlcFourcc>>,
        fail_muxers: Vec<String>,
        recorded_files: Vec<String>,
        temp_counter: usize,
        unlinked_files: Vec<String>,
    }

    impl RecordBackend for MockBackend {
        type Output = MockOutput;

        fn open_chain(&mut self, chain_spec: &str) -> VlcResult<Self::Output> {
            self.opened_chains.push(chain_spec.to_owned());

            for m in &self.fail_muxers {
                if chain_spec.contains(&format!("mux={m},")) {
                    return Err(VlcError::Generic(format!("muxer {m} failed")));
                }
            }

            let mut accepted = Vec::new();
            for (muxer, codecs) in &self.muxer_accepts {
                if chain_spec.contains(&format!("mux={muxer},")) {
                    accepted = codecs.clone();
                    break;
                }
            }

            Ok(MockOutput {
                accepted_codecs: accepted,
                ..Default::default()
            })
        }

        fn set_record_file(&mut self, escaped_file: &str) {
            self.recorded_files.push(escaped_file.to_owned());
        }

        fn temp_file(&mut self, prefix: &str) -> Option<String> {
            self.temp_counter += 1;
            Some(format!("/tmp/{prefix}_{}", self.temp_counter))
        }

        fn unlink_file(&mut self, path: &str) {
            self.unlinked_files.push(path.to_owned());
        }
    }

    fn make_frame(dts: VlcTick, flags: u32, payload: &[u8]) -> VlcFrame {
        let mut f = VlcFrame::new(payload.to_vec());
        f.dts = dts;
        f.pts = dts;
        f.flags = flags;
        f
    }

    #[test]
    fn test_config_string_escape_and_chain_format() {
        assert_eq!(config_string_escape("plain_file"), "plain_file");
        assert_eq!(
            config_string_escape(r#"rec'1"a\b"#),
            r#"rec\'1\"a\\b"#
        );

        let (escaped, spec) = format_output_chain("mp4", "my'rec", Some("mp4"));
        assert_eq!(escaped, r"my\'rec.mp4");
        assert_eq!(
            spec,
            r"std{access=file{no-append,no-format,no-overwrite},mux=mp4,dst='my\'rec.mp4'}"
        );

        let (probe_escaped, probe_spec) = format_output_chain("mkv", "/tmp/vlc_1", None);
        assert_eq!(probe_escaped, "/tmp/vlc_1");
        assert_eq!(
            probe_spec,
            "std{access=file{no-append,no-format,no-overwrite},mux=mkv,dst='/tmp/vlc_1'}"
        );
    }

    #[test]
    fn test_select_native_muxer_and_limits() {
        let mp3 = EsFormat::new(EsCategory::Audio, VLC_CODEC_MP3);
        let s16l = EsFormat::new(EsCategory::Audio, VLC_CODEC_S16L);
        let h264 = EsFormat::new(EsCategory::Video, VLC_CODEC_H264);
        let mp4a = EsFormat::new(EsCategory::Audio, VLC_CODEC_MP4A);
        let vorbis = EsFormat::new(EsCategory::Audio, VLC_CODEC_VORBIS);
        let vp8 = EsFormat::new(EsCategory::Video, VLC_CODEC_VP8);
        let opus = EsFormat::new(EsCategory::Audio, VLC_CODEC_OPUS);

        assert_eq!(select_native_muxer(&[&mp3]).unwrap().extension, "mp3");
        assert_eq!(select_native_muxer(&[&s16l]).unwrap().extension, "wav");
        assert_eq!(select_native_muxer(&[&h264, &mp4a]).unwrap().extension, "mp4");
        assert_eq!(select_native_muxer(&[&vp8, &opus]).unwrap().extension, "webm");
        assert_eq!(select_native_muxer(&[&h264, &vorbis]).unwrap().extension, "mkv");

        // Two MP3 streams exceed `raw`'s `es_max = 1`, so `ts` is selected.
        assert_eq!(select_native_muxer(&[&mp3, &mp3]).unwrap().extension, "ts");

        // No native table entry supports VP8 + MP4A together.
        assert!(select_native_muxer(&[&vp8, &mp4a]).is_none());
    }

    #[test]
    fn test_probe_fallback_selects_best_muxer() {
        let mut backend = MockBackend::default();
        backend.fail_muxers.push("avi".to_owned());
        backend.muxer_accepts.insert("mp4".to_owned(), vec![VLC_CODEC_MP4A]);
        backend
            .muxer_accepts
            .insert("mkv".to_owned(), vec![VLC_CODEC_VP8, VLC_CODEC_MP4A]);

        // Set non-matching codecs so `ogg`/`asf`/`ps` accept 0 ES and `ts` accepts 1 ES.
        backend.muxer_accepts.insert("ogg".to_owned(), vec![VLC_CODEC_VORBIS]);
        backend.muxer_accepts.insert("asf".to_owned(), vec![VLC_CODEC_VC1]);
        backend.muxer_accepts.insert("ts".to_owned(), vec![VLC_CODEC_MP4A]);
        backend.muxer_accepts.insert("ps".to_owned(), vec![VLC_CODEC_MPGV]);

        let cfg = RecordConfig {
            dst_prefix: "/rec/clip".to_owned(),
            max_wait: vlc_tick_from_sec(1),
            max_size: 1024,
        };
        let mut stream = RecordStream::open(cfg, backend).unwrap();
        let v = stream.add(EsFormat::new(EsCategory::Video, VLC_CODEC_VP8), None);
        let a = stream.add(EsFormat::new(EsCategory::Audio, VLC_CODEC_MP4A), None);

        stream
            .send_frame_at(v, make_frame(100, BLOCK_FLAG_TYPE_I, &[1, 2]), 100)
            .unwrap();
        stream
            .send_frame_at(a, make_frame(100, 0, &[3, 4]), 2_000_000)
            .unwrap();

        assert!(stream.is_started());
        let backend = stream.close();
        assert_eq!(backend.recorded_files, vec!["/rec/clip.mkv"]);
        assert_eq!(backend.unlinked_files.len(), PROBE_MUXERS.len());
    }

    #[test]
    fn test_dts_ordering_keyframe_gating_and_prestart_trim() {
        let cfg = RecordConfig {
            dst_prefix: String::new(),
            max_wait: 1_000,
            max_size: 1024,
        };
        let mut stream = RecordStream::open(cfg, MockBackend::default()).unwrap();
        assert_eq!(stream.prefix(), DEFAULT_DST_PREFIX);

        let v = stream.add(EsFormat::new(EsCategory::Video, VLC_CODEC_H264), None);
        let a = stream.add(EsFormat::new(EsCategory::Audio, VLC_CODEC_MP4A), None);

        // Buffer video: P@100, I@300, P@400
        stream
            .send_frame_at(v, make_frame(100, BLOCK_FLAG_TYPE_P, b"vp1"), 10)
            .unwrap();
        stream
            .send_frame_at(v, make_frame(300, BLOCK_FLAG_TYPE_I, b"vi3"), 20)
            .unwrap();
        stream
            .send_frame_at(v, make_frame(400, BLOCK_FLAG_TYPE_P, b"vp4"), 30)
            .unwrap();

        // Buffer audio: frames at 50, 150, 250, 320 (no type flags).
        stream.send_frame_at(a, make_frame(50, 0, b"a0"), 40).unwrap();
        stream.send_frame_at(a, make_frame(150, 0, b"a1"), 50).unwrap();
        stream.send_frame_at(a, make_frame(250, 0, b"a2"), 60).unwrap();
        stream.send_frame_at(a, make_frame(320, 0, b"am"), 70).unwrap();

        assert!(!stream.is_started());

        // Trigger output_start by exceeding max_wait (now = 10 + 1001 = 1011).
        stream
            .send_frame_at(a, make_frame(350, 0, b"a3"), 1011)
            .unwrap();

        assert!(stream.is_started());
        assert_eq!(stream.dts_start(), 300);

        let out = stream.out.as_ref().unwrap();
        let payloads: Vec<&[u8]> = out
            .sent
            .iter()
            .flat_map(|(_, fs)| fs.iter().map(|f| f.data.as_slice()))
            .collect();
        // Buffered frames < 300 dropped; remaining drained in DTS order: vi3 (300), am (320),
        // vp4 (400), then incoming a3 (350) sent right after output_start.
        assert_eq!(payloads, vec![b"vi3".as_slice(), b"am", b"vp4", b"a3"]);
    }

    #[test]
    fn test_del_starts_output_and_resets_drop_on_empty_failure() {
        let mut backend = MockBackend::default();
        backend.fail_muxers.push("raw".to_owned());

        let mut stream = RecordStream::open(RecordConfig::default().optimize_memory(), backend)
            .unwrap();
        let t = stream.add(EsFormat::new(EsCategory::Audio, VLC_CODEC_MP3), None);

        stream
            .send_frame_at(t, make_frame(100, 0, b"mp3frame"), 100)
            .unwrap();
        assert!(!stream.is_started());
        assert!(!stream.is_dropping());

        // Removing the last track attempts output_start, fails to open `raw` mp3,
        // and resets `drop` back to `false` when track list becomes empty.
        stream.del(t).unwrap();
        assert!(!stream.is_started());
        assert!(!stream.is_dropping());
        assert_eq!(stream.track_count(), 0);
    }
}
