//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/h26x.c` (raw H.264 / HEVC video demuxers).
//!
//! Upstream provenance:
//! - Source: `modules/demux/mpeg/h26x.c` (with inline NAL helpers from
//!   `modules/packetizer/h264_nal.h` and `modules/packetizer/hevc_nal.h`,
//!   and `date_t` timestamp helpers from `include/vlc_tick.h` / `src/misc/mtime.c`)
//! - Copyright (C) 2002-2004, 2014-2015 VLC authors and VideoLAN
//! - Authors: Laurent Aimar, Denis Charmet
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Input read block size (`H26X_PACKET_SIZE`).
pub const H26X_PACKET_SIZE: usize = 2048;
/// Incremental peek expansion chunk (`H26X_PEEK_CHUNK`).
pub const H26X_PEEK_CHUNK: usize = H26X_PACKET_SIZE * 4;
/// Minimum bytes required to inspect a startcode + NAL header (`H26X_MIN_PEEK`).
pub const H26X_MIN_PEEK: usize = 4 + 7 + 10;
/// Maximum bytes scanned while probing for startcodes (`H26X_MAX_PEEK`).
pub const H26X_MAX_PEEK: usize = H26X_PEEK_CHUNK * 8;
/// Maximum number of NAL units inspected during Annex-B probing (`H26X_NAL_COUNT`).
pub const H26X_NAL_COUNT: usize = 8;

/// 4-byte Annex-B startcode prefix (`0x00, 0x00, 0x00, 0x01`).
pub const ANNEXB_STARTCODE: [u8; 4] = [0x00, 0x00, 0x00, 0x01];

/// Codec FourCC for H.264 (`VLC_CODEC_H264`).
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
/// Codec FourCC for HEVC / H.265 (`VLC_CODEC_HEVC`).
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");

/// Frame flags mirrored from `include/vlc_frame.h` / `include/vlc_block.h`.
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;
pub const BLOCK_FLAG_TYPE_P: u32 = 0x0004;
pub const BLOCK_FLAG_TYPE_B: u32 = 0x0008;
pub const BLOCK_FLAG_TYPE_PB: u32 = 0x0010;
pub const BLOCK_FLAG_TYPE_MASK: u32 =
    BLOCK_FLAG_TYPE_I | BLOCK_FLAG_TYPE_P | BLOCK_FLAG_TYPE_B | BLOCK_FLAG_TYPE_PB;

/// Recognized file extensions for raw H.264 elementary streams.
pub const H264_EXTENSIONS: &[&str] = &[".h264", ".264", ".bin", ".bit", ".raw"];
/// Recognized MIME types for raw H.264 elementary streams.
pub const H264_MIME_TYPES: &[&str] = &["video/H264", "video/h264", "video/avc"];

/// Recognized file extensions for raw HEVC elementary streams.
pub const HEVC_EXTENSIONS: &[&str] = &[".h265", ".265", ".hevc", ".bin", ".bit", ".raw"];
/// Recognized MIME types for raw HEVC elementary streams.
pub const HEVC_MIME_TYPES: &[&str] = &["video/h265", "video/hevc", "video/HEVC"];

/// HEVC NAL unit types used by `ProbeHEVC` (from `modules/packetizer/hevc_nal.h`).
pub const HEVC_NAL_BLA_W_LP: u8 = 16;
pub const HEVC_NAL_CRA: u8 = 21;
pub const HEVC_NAL_VPS: u8 = 32;
pub const HEVC_NAL_SPS: u8 = 33;
pub const HEVC_NAL_PPS: u8 = 34;
pub const HEVC_NAL_AUD: u8 = 35;
pub const HEVC_NAL_PREF_SEI: u8 = 39;

/// H.264 NAL unit types used by `ProbeH264` (from `modules/packetizer/h264_nal.h`).
pub const H264_NAL_SLICE_IDR: u8 = 5;
pub const H264_NAL_SEI: u8 = 6;
pub const H264_NAL_SPS: u8 = 7;
pub const H264_NAL_PPS: u8 = 8;
pub const H264_NAL_AU_DELIMITER: u8 = 9;
pub const H264_NAL_SPS_EXT: u8 = 13;
pub const H264_NAL_PREFIX: u8 = 14;
pub const H264_NAL_SUBSET_SPS: u8 = 15;

/// Extracts the 6-bit HEVC NAL unit type (`hevc_getNALType`).
#[inline]
pub const fn hevc_get_nal_type(buf: &[u8]) -> u8 {
    (buf[0] & 0x7E) >> 1
}

/// Extracts the 6-bit HEVC `nuh_layer_id` (`hevc_getNALLayer`).
#[inline]
pub const fn hevc_get_nal_layer(buf: &[u8]) -> u8 {
    ((buf[0] & 0x01) << 6) | (buf[1] >> 3)
}

/// Extracts the 5-bit H.264 NAL unit type (`h264_getNALType`).
#[inline]
pub const fn h264_get_nal_type(buf: &[u8]) -> u8 {
    buf[0] & 0x1F
}

/// Outcome of probing an individual NAL unit (`ProbeHEVC` / `ProbeH264`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
#[repr(i32)]
pub enum ProbeStatus {
    /// Invalid or out-of-sequence NAL unit (`-1`).
    Reject = -1,
    /// Valid prefix/parameter NAL; continue probing subsequent NALs (`0`).
    NeedMore = 0,
    /// Valid keyframe / IDR reached after required parameter sets (`1`).
    Match = 1,
}

/// Probing state for HEVC Annex-B streams (`hevc_probe_ctx_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct HevcProbeCtx {
    pub b_sps: bool,
    pub b_pps: bool,
    pub b_vps: bool,
}

/// Probing state for H.264 Annex-B streams (`h264_probe_ctx_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct H264ProbeCtx {
    pub b_sps: bool,
    pub b_pps: bool,
}

/// Probes a single HEVC NAL unit (`ProbeHEVC`).
pub fn probe_hevc(peek: &[u8], ctx: &mut HevcProbeCtx) -> ProbeStatus {
    if peek.len() < 2 {
        return ProbeStatus::Reject;
    }

    if (peek[0] & 0x80) != 0 {
        return ProbeStatus::Reject;
    }

    let nal_type = hevc_get_nal_type(peek);
    let layer = hevc_get_nal_layer(peek);

    if nal_type == HEVC_NAL_VPS {
        if layer != 0 || peek.len() < 6 || peek[4] != 0xFF || peek[5] != 0xFF {
            return ProbeStatus::Reject;
        }
        ctx.b_vps = true;
        return ProbeStatus::NeedMore;
    } else if nal_type == HEVC_NAL_SPS {
        if layer != 0 {
            return ProbeStatus::Reject;
        }
        ctx.b_sps = true;
        return ProbeStatus::NeedMore;
    } else if nal_type == HEVC_NAL_PPS {
        if layer != 0 {
            return ProbeStatus::Reject;
        }
        ctx.b_pps = true;
        return ProbeStatus::NeedMore;
    } else if (HEVC_NAL_BLA_W_LP..=HEVC_NAL_CRA).contains(&nal_type) {
        if ctx.b_vps && ctx.b_sps && ctx.b_pps && layer == 0 {
            return ProbeStatus::Match;
        }
    } else if nal_type == HEVC_NAL_AUD {
        if peek.len() < H26X_MIN_PEEK || peek[4] != 0 || peek[5] != 0 {
            return ProbeStatus::Reject;
        }
    } else if nal_type == HEVC_NAL_PREF_SEI {
        if peek.len() < 3 || peek[2] == 0xFF {
            return ProbeStatus::Reject;
        }
    } else {
        return ProbeStatus::Reject;
    }

    ProbeStatus::NeedMore
}

/// Probes a single H.264 NAL unit (`ProbeH264`).
pub fn probe_h264(peek: &[u8], ctx: &mut H264ProbeCtx) -> ProbeStatus {
    if peek.is_empty() {
        return ProbeStatus::Reject;
    }

    let nal_type = h264_get_nal_type(peek);
    let ref_idc = peek[0] & 0x60;

    if (peek[0] & 0x80) != 0 {
        return ProbeStatus::Reject;
    }

    if nal_type == H264_NAL_SPS {
        if ref_idc == 0 || peek.len() < 3 || (peek[2] & 0x03) != 0 {
            return ProbeStatus::Reject;
        }
        ctx.b_sps = true;
    } else if nal_type == H264_NAL_PPS {
        if ref_idc == 0 {
            return ProbeStatus::Reject;
        }
        ctx.b_pps = true;
    } else if nal_type == H264_NAL_SLICE_IDR {
        if ref_idc == 0 || !ctx.b_pps || !ctx.b_sps {
            return ProbeStatus::Reject;
        }
        return ProbeStatus::Match;
    } else if nal_type == H264_NAL_AU_DELIMITER || nal_type == H264_NAL_SEI {
        if ref_idc != 0 {
            return ProbeStatus::Reject;
        }
    } else if nal_type == H264_NAL_SPS_EXT || nal_type == H264_NAL_SUBSET_SPS {
        if ref_idc == 0 || !ctx.b_sps {
            return ProbeStatus::Reject;
        }
    } else if nal_type == H264_NAL_PREFIX {
        if ref_idc == 0 || !ctx.b_pps || !ctx.b_sps {
            return ProbeStatus::Reject;
        }
    } else {
        return ProbeStatus::Reject;
    }

    ProbeStatus::NeedMore
}

/// Error-free timestamp accumulator (`date_t` from `include/vlc_tick.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcDate {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl VlcDate {
    /// Initializes a `VlcDate` (`date_Init`).
    pub const fn init(divider_num: u32, divider_den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num,
            divider_den,
            remainder: 0,
        }
    }

    /// Changes the rate while preserving fractional remainder (`date_Change`).
    pub fn change(&mut self, divider_num: u32, divider_den: u32) {
        if self.divider_num != 0 {
            self.remainder =
                ((self.remainder as u64 * divider_num as u64) / self.divider_num as u64) as u32;
        }
        self.divider_num = divider_num;
        self.divider_den = divider_den;
    }

    /// Sets the exact timestamp and resets the remainder (`date_Set`).
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    /// Returns the current timestamp (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Advances the timestamp by `nb_samples` using Bresenham remainder tracking (`date_Increment`).
    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return VLC_TICK_INVALID;
        }
        let dividend = (nb_samples as i128) * (CLOCK_FREQ as i128) * (self.divider_den as i128);
        let num = self.divider_num as i128;
        let quot = (dividend / num) as i64;
        let rem = (dividend % num) as u32;

        self.date += quot;
        self.remainder += rem;

        if self.remainder >= self.divider_num {
            self.date += 1;
            self.remainder -= self.divider_num;
        }

        self.date
    }

    /// Rewinds the timestamp by `nb_samples` (`date_Decrement`).
    pub fn decrement(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return VLC_TICK_INVALID;
        }
        let dividend = (nb_samples as i128) * (CLOCK_FREQ as i128) * (self.divider_den as i128);
        let num = self.divider_num as i128;
        let quot = (dividend / num) as i64;
        let rem_adjust = (dividend % num) as u32;

        self.date -= quot;
        if self.remainder < rem_adjust {
            self.date -= 1;
            self.remainder += self.divider_num;
        }
        self.remainder -= rem_adjust;

        self.date
    }
}

/// Video format fields used by `h26x.c` (`video_format_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct VideoFormat {
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub video: VideoFormat,
    pub packetized: bool,
    pub id: i32,
}

impl EsFormat {
    /// Initializes an elementary stream format (`es_format_Init`).
    pub fn init(category: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            category,
            codec,
            video: VideoFormat::default(),
            packetized: false,
            id: -1,
        }
    }
}

/// Opaque elementary stream handle (`es_out_id_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EsOutId(pub u64);

/// Demuxer step status (`VLC_DEMUXER_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
#[repr(i32)]
pub enum DemuxStatus {
    Error = -1,
    Eof = 0,
    Success = 1,
}

/// Demuxer control queries supported by `Control` and `demux_vaControlHelper`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControl {
    SetTime(VlcTick),
    CanSeek,
    CanPause,
    CanControlPace,
    GetPosition,
    SetPosition(f64),
    GetLength,
    GetTime,
    GetPtsDelay,
}

/// Response values returned by `H26xDemuxer::control`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControlResponse {
    Ack,
    Bool(bool),
    Position(f64),
    Tick(VlcTick),
}

/// Abstraction over VLC's `stream_t` input methods used by `h26x.c`.
pub trait DemuxStream {
    /// Peeks up to `size` bytes without advancing the stream cursor (`vlc_stream_Peek`).
    fn peek(&mut self, size: usize) -> &[u8];
    /// Reads up to `size` bytes into a `VlcFrame`, returning `None` on EOF (`vlc_stream_Block`).
    fn read_block(&mut self, size: usize) -> Option<VlcFrame>;
    /// Checks whether the stream path matches `ext` (`demux_IsPathExtension`).
    fn is_path_extension(&self, ext: &str) -> bool;
    /// Checks whether the stream MIME type matches `mime` (`demux_IsContentType`).
    fn is_content_type(&self, mime: &str) -> bool;
    /// Returns total stream size in bytes if known.
    fn size(&self) -> Option<u64>;
    /// Returns current byte offset in the stream.
    fn tell(&self) -> u64;
    /// Seeks to byte offset `pos`.
    fn seek(&mut self, pos: u64) -> VlcResult<()>;
    /// Reports whether the underlying stream supports seeking.
    fn can_seek(&self) -> bool;
}

/// Abstraction over VLC's `decoder_t` packetizer interface used by `h26x.c`.
pub trait H26xPacketizer {
    fn fmt_out(&self) -> &EsFormat;
    fn fmt_out_mut(&mut self) -> &mut EsFormat;
    /// Packetizes `block_in` (or flushes on `None`), clearing `*block_in` when consumed.
    fn packetize(&mut self, block_in: &mut Option<VlcFrame>) -> Vec<VlcFrame>;
}

/// Abstraction over VLC's `es_out_t` output sink (`es_out_Add`, `es_out_Send`, `es_out_SetPCR`).
pub trait EsOut {
    fn add(&mut self, fmt: &EsFormat) -> Option<EsOutId>;
    fn send(&mut self, es: EsOutId, frame: VlcFrame);
    fn set_pcr(&mut self, pcr: VlcTick);
}

/// Configuration options passed to `open_h264`, `open_hevc`, or `generic_open`.
#[derive(Debug, Clone, Default)]
pub struct H26xOpenConfig {
    /// Forces opening even when extension/MIME or startcode probe fails (`p_demux->obj.force`).
    pub force: bool,
    /// Optional forced frame rate (`h264-fps` / `hevc-fps`), `0.0` for auto.
    pub fps: f32,
}

/// Internal demuxer state (`demux_sys_t`).
#[derive(Debug, Clone)]
pub struct H26xDemuxSys {
    pub es: Option<EsOutId>,
    pub feed_dts: VlcDate,
    pub output_dts: VlcDate,
    pub frame_rate_num: u32,
    pub frame_rate_den: u32,
}

/// Pure-Rust H.264 / HEVC raw elementary stream demuxer (`h26x.c`).
pub struct H26xDemuxer<S, P, O> {
    pub stream: S,
    pub packetizer: P,
    pub out: O,
    pub sys: H26xDemuxSys,
    pub diagnostics: Vec<String>,
}

/// Checks if any extension or MIME type matches via `check` (`check_Property`).
#[inline]
pub fn check_property<S: DemuxStream>(
    stream: &S,
    candidates: &[&str],
    check: fn(&S, &str) -> bool,
) -> bool {
    candidates.iter().any(|&item| check(stream, item))
}

/// Scans an Annex-B byte stream up to `H26X_MAX_PEEK` bytes and `H26X_NAL_COUNT` NAL units,
/// calling `probe_fn` on each discovered NAL payload.
pub fn probe_annexb_stream<S: DemuxStream, C>(
    stream: &mut S,
    ctx: &mut C,
    mut probe_fn: impl FnMut(&[u8], &mut C) -> ProbeStatus,
) -> ProbeStatus {
    let initial = stream.peek(H26X_MIN_PEEK);
    if initial.len() != H26X_MIN_PEEK || initial[..4] != ANNEXB_STARTCODE {
        return ProbeStatus::NeedMore;
    }

    let mut peek_len = H26X_MIN_PEEK;
    let mut peek_target = H26X_MIN_PEEK;
    let mut probe_offset: usize = 4;
    let mut synced = true;
    let mut bitflow: u32 = 0;
    let mut ret = ProbeStatus::NeedMore;

    for _ in 0..H26X_NAL_COUNT {
        while !synced {
            if probe_offset + H26X_MIN_PEEK >= peek_len
                && peek_target + H26X_PEEK_CHUNK <= H26X_MAX_PEEK
            {
                peek_target += H26X_PEEK_CHUNK;
                peek_len = stream.peek(peek_target).len();
            }

            if probe_offset + H26X_MIN_PEEK >= peek_len {
                break;
            }

            let peek = stream.peek(peek_target);
            if probe_offset >= peek.len() {
                break;
            }
            let byte = peek[probe_offset];
            bitflow = (bitflow << 1) | u32::from(byte == 0);
            if byte == 0x01 && (bitflow & 0x06) == 0x06 {
                synced = true;
            }

            probe_offset += 1;
        }

        if synced {
            let peek = stream.peek(peek_target);
            if probe_offset < peek.len() {
                ret = probe_fn(&peek[probe_offset..], ctx);
            }
        }

        if ret != ProbeStatus::NeedMore {
            break;
        }

        probe_offset += 4;
        synced = false;
    }

    ret
}

impl<S: DemuxStream, P: H26xPacketizer, O: EsOut> H26xDemuxer<S, P, O> {
    /// Opens a raw H.264 elementary stream demuxer (`OpenH264`).
    pub fn open_h264(
        stream: S,
        out: O,
        config: &H26xOpenConfig,
        packetizer_factory: impl FnOnce(EsFormat) -> VlcResult<P>,
    ) -> VlcResult<Self> {
        let mut ctx = H264ProbeCtx::default();
        Self::generic_open(
            stream,
            out,
            "h264",
            VLC_CODEC_H264,
            &mut ctx,
            probe_h264,
            H264_EXTENSIONS,
            H264_MIME_TYPES,
            config,
            packetizer_factory,
        )
    }

    /// Opens a raw HEVC / H.265 elementary stream demuxer (`OpenHEVC`).
    pub fn open_hevc(
        stream: S,
        out: O,
        config: &H26xOpenConfig,
        packetizer_factory: impl FnOnce(EsFormat) -> VlcResult<P>,
    ) -> VlcResult<Self> {
        let mut ctx = HevcProbeCtx::default();
        Self::generic_open(
            stream,
            out,
            "hevc",
            VLC_CODEC_HEVC,
            &mut ctx,
            probe_hevc,
            HEVC_EXTENSIONS,
            HEVC_MIME_TYPES,
            config,
            packetizer_factory,
        )
    }

    /// Shared demuxer initialization and Annex-B probing (`GenericOpen`).
    #[allow(clippy::too_many_arguments)]
    pub fn generic_open<C>(
        mut stream: S,
        out: O,
        module_name: &str,
        codec: VlcFourcc,
        ctx: &mut C,
        probe_fn: fn(&[u8], &mut C) -> ProbeStatus,
        extensions: &[&str],
        mime_types: &[&str],
        config: &H26xOpenConfig,
        packetizer_factory: impl FnOnce(EsFormat) -> VlcResult<P>,
    ) -> VlcResult<Self> {
        if !config.force
            && !check_property(&stream, extensions, S::is_path_extension)
            && !check_property(&stream, mime_types, S::is_content_type)
        {
            return Err(VlcError::Generic(format!(
                "{module_name}: unrecognized extension or content-type"
            )));
        }

        let probe_res = probe_annexb_stream(&mut stream, ctx, probe_fn);
        let mut diagnostics = Vec::new();
        if probe_res != ProbeStatus::Match {
            if !config.force {
                return Err(VlcError::Generic(format!(
                    "{module_name} module discarded (no startcode)"
                )));
            }
            diagnostics.push(format!(
                "this doesn't look like a {module_name} ES stream, continuing anyway"
            ));
        }

        let mut frame_rate_num = 0u32;
        let mut frame_rate_den = 0u32;
        let mut f_fps = config.fps;

        let mut feed_dts = if f_fps != 0.0 {
            if f_fps < 0.001 {
                f_fps = 0.001;
            }
            frame_rate_den = 1000;
            frame_rate_num = (2000.0 * f_fps) as u32;
            VlcDate::init(frame_rate_num, frame_rate_den)
        } else {
            VlcDate::init(25000, 1000)
        };
        feed_dts.set(VLC_TICK_0);
        let output_dts = feed_dts;

        let mut fmt = EsFormat::init(EsCategory::Video, codec);
        if f_fps != 0.0 {
            fmt.video.frame_rate = feed_dts.divider_num;
            fmt.video.frame_rate_base = feed_dts.divider_den;
        }

        let packetizer = packetizer_factory(fmt)?;

        Ok(Self {
            stream,
            packetizer,
            out,
            sys: H26xDemuxSys {
                es: None,
                feed_dts,
                output_dts,
                frame_rate_num,
                frame_rate_den,
            },
            diagnostics,
        })
    }

    /// Reads one chunk, packetizes NAL units into access units, updates timestamps/PCR, and emits ES frames (`Demux`).
    pub fn demux(&mut self) -> DemuxStatus {
        let mut block_in = self.stream.read_block(H26X_PACKET_SIZE);
        let b_eof = if let Some(ref mut blk) = block_in {
            blk.dts = self.sys.feed_dts.get();
            false
        } else {
            true
        };

        loop {
            let out_blocks = self.packetizer.packetize(&mut block_in);
            if out_blocks.is_empty() {
                break;
            }

            for mut block_out in out_blocks {
                let fmt_video = self.packetizer.fmt_out().video;
                if fmt_video.frame_rate_base != 0
                    && fmt_video.frame_rate_base != self.sys.frame_rate_den
                    && fmt_video.frame_rate != 0
                    && fmt_video.frame_rate_base != self.sys.frame_rate_num
                {
                    self.sys.frame_rate_num = fmt_video.frame_rate;
                    self.sys.frame_rate_den = fmt_video.frame_rate_base;
                    self.sys
                        .feed_dts
                        .change(2 * self.sys.frame_rate_num, self.sys.frame_rate_den);
                    self.sys
                        .output_dts
                        .change(2 * self.sys.frame_rate_num, self.sys.frame_rate_den);
                    self.diagnostics.push(format!(
                        "using {:.2} fps",
                        self.sys.frame_rate_num as f64 / self.sys.frame_rate_den as f64
                    ));
                }

                // Only preserve the pts-dts offset and length from packetizer.
                let dtsdiff = if block_out.pts > block_out.dts {
                    block_out.pts - block_out.dts
                } else {
                    0
                };
                // Always start frame N=1 so we get PCR on N=0.
                let mut dtsdate = self.sys.output_dts;
                let dts = dtsdate.increment(2);

                block_out.dts = dts;
                if block_out.pts != VLC_TICK_INVALID {
                    block_out.pts = dts + dtsdiff;
                }

                if let Some(ref mut blk_in) = block_in {
                    blk_in.dts = self.sys.feed_dts.get();
                    blk_in.pts = VLC_TICK_INVALID;
                }

                if self.sys.es.is_none() {
                    {
                        let fmt_out = self.packetizer.fmt_out_mut();
                        fmt_out.packetized = true;
                        fmt_out.id = 0;
                    }
                    let added = self.out.add(self.packetizer.fmt_out());
                    if added.is_none() {
                        return DemuxStatus::Eof;
                    }
                    self.sys.es = added;
                }

                let is_frame = (block_out.flags & BLOCK_FLAG_TYPE_MASK) != 0;
                let frame_length = block_out.length;

                if self.sys.output_dts.get() == VLC_TICK_0 {
                    self.out.set_pcr(self.sys.output_dts.get());
                }

                if let Some(es_id) = self.sys.es {
                    self.out.send(es_id, block_out);
                }

                let pcr = if b_eof {
                    dts
                } else {
                    self.sys.output_dts.get()
                };

                if is_frame {
                    let nb_fields = if frame_length > 0
                        && self.sys.frame_rate_num > 0
                        && self.sys.frame_rate_den > 0
                    {
                        ((frame_length as f64 * 2.0 * self.sys.frame_rate_num as f64)
                            / (self.sys.frame_rate_den as f64 * CLOCK_FREQ as f64))
                            .round() as u32
                    } else {
                        2
                    };
                    if nb_fields <= 6 {
                        self.sys.output_dts.increment(nb_fields);
                    }
                }

                self.out.set_pcr(pcr);
            }
        }

        if b_eof {
            DemuxStatus::Eof
        } else {
            DemuxStatus::Success
        }
    }

    /// Handles demuxer control queries (`Control`, delegating to `demux_vaControlHelper` behavior).
    pub fn control(&mut self, query: DemuxControl) -> VlcResult<DemuxControlResponse> {
        match query {
            DemuxControl::SetTime(_) => {
                Err(VlcError::Generic("DEMUX_SET_TIME unsupported".to_string()))
            }
            DemuxControl::CanSeek => Ok(DemuxControlResponse::Bool(self.stream.can_seek())),
            DemuxControl::CanPause | DemuxControl::CanControlPace => {
                Ok(DemuxControlResponse::Bool(true))
            }
            DemuxControl::GetPosition => {
                let pos = match self.stream.size() {
                    Some(sz) if sz > 0 => (self.stream.tell() as f64) / (sz as f64),
                    _ => 0.0,
                };
                Ok(DemuxControlResponse::Position(pos))
            }
            DemuxControl::SetPosition(pos) => {
                let sz = self.stream.size().ok_or_else(|| {
                    VlcError::Generic("cannot seek in stream of unknown size".to_string())
                })?;
                let clamped = pos.clamp(0.0, 1.0);
                let target = (clamped * sz as f64) as u64;
                self.stream.seek(target)?;
                Ok(DemuxControlResponse::Ack)
            }
            DemuxControl::GetLength => Ok(DemuxControlResponse::Tick(0)),
            DemuxControl::GetTime => Ok(DemuxControlResponse::Tick(0)),
            DemuxControl::GetPtsDelay => Ok(DemuxControlResponse::Tick(vlc_tick_from_ms(300))),
        }
    }
}

/// In-memory `DemuxStream` implementation useful for tests and buffered elementary streams.
#[derive(Debug, Clone)]
pub struct MemoryDemuxStream {
    data: Vec<u8>,
    pos: usize,
    path: String,
    mime: String,
    seekable: bool,
}

impl MemoryDemuxStream {
    pub fn new(data: Vec<u8>, path: impl Into<String>, mime: impl Into<String>) -> Self {
        Self {
            data,
            pos: 0,
            path: path.into(),
            mime: mime.into(),
            seekable: true,
        }
    }
}

impl DemuxStream for MemoryDemuxStream {
    fn peek(&mut self, size: usize) -> &[u8] {
        let end = self.pos.saturating_add(size).min(self.data.len());
        &self.data[self.pos..end]
    }

    fn read_block(&mut self, size: usize) -> Option<VlcFrame> {
        if self.pos >= self.data.len() || size == 0 {
            return None;
        }
        let end = self.pos.saturating_add(size).min(self.data.len());
        let chunk = self.data[self.pos..end].to_vec();
        self.pos = end;
        Some(VlcFrame::new(chunk))
    }

    fn is_path_extension(&self, ext: &str) -> bool {
        self.path.to_ascii_lowercase().ends_with(&ext.to_ascii_lowercase())
    }

    fn is_content_type(&self, mime: &str) -> bool {
        self.mime.eq_ignore_ascii_case(mime)
    }

    fn size(&self) -> Option<u64> {
        Some(self.data.len() as u64)
    }

    fn tell(&self) -> u64 {
        self.pos as u64
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        if !self.seekable {
            return Err(VlcError::Unsupported("stream is not seekable".to_string()));
        }
        let target = (pos as usize).min(self.data.len());
        self.pos = target;
        Ok(())
    }

    fn can_seek(&self) -> bool {
        self.seekable
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct DummyPacketizer {
        fmt: EsFormat,
        emitted: bool,
    }

    impl H26xPacketizer for DummyPacketizer {
        fn fmt_out(&self) -> &EsFormat {
            &self.fmt
        }

        fn fmt_out_mut(&mut self) -> &mut EsFormat {
            &mut self.fmt
        }

        fn packetize(&mut self, block_in: &mut Option<VlcFrame>) -> Vec<VlcFrame> {
            let Some(blk) = block_in.take() else {
                return Vec::new();
            };
            if self.emitted {
                return Vec::new();
            }
            self.emitted = true;
            self.fmt.video.frame_rate = 30000;
            self.fmt.video.frame_rate_base = 1001;
            let mut out = VlcFrame::new(blk.data);
            out.dts = blk.dts;
            out.pts = if blk.dts != VLC_TICK_INVALID {
                blk.dts + vlc_tick_from_ms(33)
            } else {
                VLC_TICK_INVALID
            };
            out.flags = BLOCK_FLAG_TYPE_I;
            vec![out]
        }
    }

    #[derive(Default)]
    struct RecordingEsOut {
        formats: Vec<EsFormat>,
        frames: Vec<VlcFrame>,
        pcrs: Vec<VlcTick>,
    }

    impl EsOut for RecordingEsOut {
        fn add(&mut self, fmt: &EsFormat) -> Option<EsOutId> {
            self.formats.push(fmt.clone());
            Some(EsOutId(0))
        }

        fn send(&mut self, _es: EsOutId, frame: VlcFrame) {
            self.frames.push(frame);
        }

        fn set_pcr(&mut self, pcr: VlcTick) {
            self.pcrs.push(pcr);
        }
    }

    fn build_h264_annexb_stream() -> Vec<u8> {
        let mut buf = Vec::new();
        // NAL 1: SPS (nal_type = 7, ref_idc != 0 -> 0x67, reserved bits at [2] & 0x03 == 0)
        buf.extend_from_slice(&ANNEXB_STARTCODE);
        buf.extend_from_slice(&[0x67, 0x64, 0x00, 0x1F, 0xAC]);
        // NAL 2: PPS (nal_type = 8, ref_idc != 0 -> 0x68)
        buf.extend_from_slice(&ANNEXB_STARTCODE);
        buf.extend_from_slice(&[0x68, 0xEB, 0xE3, 0xCB]);
        // NAL 3: IDR slice (nal_type = 5, ref_idc != 0 -> 0x65)
        buf.extend_from_slice(&ANNEXB_STARTCODE);
        buf.extend_from_slice(&[0x65, 0x88, 0x84, 0x21]);
        // Pad past H26X_MIN_PEEK
        buf.resize(64, 0xAA);
        buf
    }

    fn build_hevc_annexb_stream() -> Vec<u8> {
        let mut buf = Vec::new();
        // NAL 1: VPS (type=32 -> 0x40, layer=0 -> 0x01, bytes[4..6] = 0xFF, 0xFF)
        buf.extend_from_slice(&ANNEXB_STARTCODE);
        buf.extend_from_slice(&[0x40, 0x01, 0x0C, 0x01, 0xFF, 0xFF, 0x01]);
        // NAL 2: SPS (type=33 -> 0x42, layer=0 -> 0x01)
        buf.extend_from_slice(&ANNEXB_STARTCODE);
        buf.extend_from_slice(&[0x42, 0x01, 0x01, 0x01]);
        // NAL 3: PPS (type=34 -> 0x44, layer=0 -> 0x01)
        buf.extend_from_slice(&ANNEXB_STARTCODE);
        buf.extend_from_slice(&[0x44, 0x01, 0xC1, 0x72]);
        // NAL 4: IDR_N_LP (type=20 -> 0x28, layer=0 -> 0x01)
        buf.extend_from_slice(&ANNEXB_STARTCODE);
        buf.extend_from_slice(&[0x28, 0x01, 0xAF, 0x09]);
        buf.resize(80, 0x55);
        buf
    }

    #[test]
    fn test_probe_h264_and_hevc_nals() {
        let mut h264_ctx = H264ProbeCtx::default();
        assert_eq!(
            probe_h264(&[0x65, 0x88], &mut h264_ctx),
            ProbeStatus::Reject
        );
        assert_eq!(
            probe_h264(&[0x67, 0x64, 0x00], &mut h264_ctx),
            ProbeStatus::NeedMore
        );
        assert_eq!(probe_h264(&[0x68, 0xEB], &mut h264_ctx), ProbeStatus::NeedMore);
        assert_eq!(probe_h264(&[0x65, 0x88], &mut h264_ctx), ProbeStatus::Match);

        let mut hevc_ctx = HevcProbeCtx::default();
        assert_eq!(
            probe_hevc(&[0x40, 0x01, 0x0C, 0x01, 0xFF, 0xFF], &mut hevc_ctx),
            ProbeStatus::NeedMore
        );
        assert_eq!(
            probe_hevc(&[0x42, 0x01], &mut hevc_ctx),
            ProbeStatus::NeedMore
        );
        assert_eq!(
            probe_hevc(&[0x44, 0x01], &mut hevc_ctx),
            ProbeStatus::NeedMore
        );
        assert_eq!(probe_hevc(&[0x28, 0x01], &mut hevc_ctx), ProbeStatus::Match);
    }

    #[test]
    fn test_open_demux_and_control_h264_and_hevc() {
        let h264_stream = MemoryDemuxStream::new(build_h264_annexb_stream(), "clip.h264", "");
        let mut h264_demux = H26xDemuxer::open_h264(
            h264_stream,
            RecordingEsOut::default(),
            &H26xOpenConfig::default(),
            |fmt| {
                assert_eq!(fmt.codec, VLC_CODEC_H264);
                Ok(DummyPacketizer {
                    fmt,
                    emitted: false,
                })
            },
        )
        .expect("H264 stream should open");

        assert_eq!(h264_demux.demux(), DemuxStatus::Success);
        assert_eq!(h264_demux.out.formats.len(), 1);
        assert!(h264_demux.out.formats[0].packetized);
        assert_eq!(h264_demux.out.frames.len(), 1);
        assert_eq!(h264_demux.out.pcrs[0], VLC_TICK_0);
        assert!(h264_demux.control(DemuxControl::SetTime(0)).is_err());
        assert_eq!(
            h264_demux.control(DemuxControl::CanSeek).unwrap(),
            DemuxControlResponse::Bool(true)
        );
        assert_eq!(h264_demux.demux(), DemuxStatus::Eof);

        let hevc_stream =
            MemoryDemuxStream::new(build_hevc_annexb_stream(), "video.bin", "video/hevc");
        let hevc_demux = H26xDemuxer::open_hevc(
            hevc_stream,
            RecordingEsOut::default(),
            &H26xOpenConfig::default(),
            |fmt| {
                assert_eq!(fmt.codec, VLC_CODEC_HEVC);
                Ok(DummyPacketizer {
                    fmt,
                    emitted: false,
                })
            },
        )
        .expect("HEVC stream should open");
        assert_eq!(hevc_demux.sys.output_dts.get(), VLC_TICK_0);
    }

    #[test]
    fn test_date_bresenham_and_discarded_probe() {
        let mut d = VlcDate::init(50000, 1000);
        d.set(VLC_TICK_0);
        assert_eq!(d.increment(2), VLC_TICK_0 + 40_000);
        assert_eq!(d.decrement(2), VLC_TICK_0);

        // Unrecognized extension without force must be rejected.
        let bad_stream = MemoryDemuxStream::new(vec![0u8; 64], "clip.mp4", "video/mp4");
        let err = H26xDemuxer::open_h264(
            bad_stream,
            RecordingEsOut::default(),
            &H26xOpenConfig::default(),
            |fmt| {
                Ok(DummyPacketizer {
                    fmt,
                    emitted: false,
                })
            },
        )
        .err()
        .expect("non-h264 file should be rejected");
        assert!(matches!(err, VlcError::Generic(_)));
    }
}
