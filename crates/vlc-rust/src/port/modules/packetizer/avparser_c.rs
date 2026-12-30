//! Pure-Rust port of `videolan/vlc` `modules/packetizer/avparser.c` (and `avparser.h`).
//!
//! Upstream provenance:
//! - File: `modules/packetizer/avparser.c`
//! - Copyright (C) 2015 VLC authors and VideoLAN
//! - Author: Denis Charmet <typx@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// FourCC for VP9 video (`VLC_CODEC_VP9 = VLC_FOURCC('V','P','9','0')`).
pub const VLC_CODEC_VP9: VlcFourcc = VlcFourcc::from_bytes(*b"VP90");

/// FourCC for VP9 with alpha elementary stream (`VLC_CODEC_VP9ALPHA_ES`).
pub const VLC_CODEC_VP9ALPHA_ES: VlcFourcc = VlcFourcc::from_bytes(*b"VP9a");

/// Unknown/undefined codec FourCC (`VLC_CODEC_UNKNOWN`).
pub const VLC_CODEC_UNKNOWN: VlcFourcc = VlcFourcc::from_bytes(*b"undf");

/// Block/frame discontinuity flag (`BLOCK_FLAG_DISCONTINUITY` / `VLC_FRAME_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
/// Intra frame flag (`BLOCK_FLAG_TYPE_I` / `VLC_FRAME_FLAG_TYPE_I`).
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;
/// Predicted frame flag (`BLOCK_FLAG_TYPE_P` / `VLC_FRAME_FLAG_TYPE_P`).
pub const BLOCK_FLAG_TYPE_P: u32 = 0x0004;
/// Bi-predicted frame flag (`BLOCK_FLAG_TYPE_B` / `VLC_FRAME_FLAG_TYPE_B`).
pub const BLOCK_FLAG_TYPE_B: u32 = 0x0008;
/// Corrupted frame flag (`BLOCK_FLAG_CORRUPTED` / `VLC_FRAME_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// Sentinel timestamp for libavcodec (`AV_NOPTS_VALUE = INT64_MIN`).
pub const AV_NOPTS_VALUE: i64 = i64::MIN;

/// Module capability priority from `modules/packetizer/avparser.h` (`AVPARSER_MODULE`).
pub const AVPARSER_CAPABILITY: &str = "video packetizer";
pub const AVPARSER_PRIORITY: i32 = 20;
pub const AVPARSER_DESCRIPTION: &str = "avparser packetizer";

/// Converts a VLC tick to an FFmpeg `AV_TIME_BASE` timestamp (`TO_AV_TS`).
///
/// Since `CLOCK_FREQ == AV_TIME_BASE == 1_000_000`, this subtracts `VLC_TICK_0`
/// for valid ticks and maps `VLC_TICK_INVALID` to `AV_NOPTS_VALUE`.
#[inline]
pub const fn to_av_ts(tick: VlcTick) -> i64 {
    if tick == VLC_TICK_INVALID {
        AV_NOPTS_VALUE
    } else {
        tick.saturating_sub(VLC_TICK_0)
    }
}

/// Converts an FFmpeg `AV_TIME_BASE` timestamp back to a VLC tick (`FROM_AV_TS`).
#[inline]
pub const fn from_av_ts(ts: i64) -> VlcTick {
    if ts == AV_NOPTS_VALUE {
        VLC_TICK_INVALID
    } else {
        ts.saturating_add(VLC_TICK_0)
    }
}

/// Picture coding type mirroring `enum AVPictureType` from `libavutil/avutil.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum AvPictureType {
    #[default]
    None = 0,
    I = 1,
    P = 2,
    B = 3,
    S = 4,
    Si = 5,
    Sp = 6,
    Bi = 7,
}

/// Subset of `enum AVCodecID` used by `avparser` and `GetFfmpegCodec`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvCodecId {
    #[default]
    None,
    Vp9,
}

/// Elementary stream format descriptor mirroring `es_format_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub level: i32,
    pub profile: i32,
    pub bitrate: u32,
    pub packetized: bool,
    pub extra: Vec<u8>,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self::new(EsCategory::Unknown, VLC_CODEC_UNKNOWN)
    }
}

impl EsFormat {
    /// Initializes an `EsFormat` (`es_format_Init`).
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            original_fourcc: VLC_CODEC_UNKNOWN,
            level: -1,
            profile: -1,
            bitrate: 0,
            packetized: false,
            extra: Vec::new(),
        }
    }

    /// Resets and clears the format (`es_format_Clean` + `es_format_Init`).
    pub fn change(&mut self, cat: EsCategory, codec: VlcFourcc) {
        *self = Self::new(cat, codec);
    }

    /// Checks whether the VP8/VP9 elementary stream contains alpha extradata
    /// (`es_format_HasVpxAlpha` in `include/vlc_es.h`).
    pub const fn has_vpx_alpha(&self) -> bool {
        self.level != -1 && (self.level & 0x1000) == 0x1000
    }
}

/// Alias matching upstream `es_format_HasVpxAlpha`.
#[inline]
pub const fn es_format_has_vpx_alpha(es: &EsFormat) -> bool {
    es.has_vpx_alpha()
}

/// Maps a VLC `EsFormat` to an `AvCodecId` (`GetFfmpegCodec` in `avcodec/fourcc.c`).
pub fn get_ffmpeg_codec(es: &EsFormat) -> Option<(AvCodecId, &'static str)> {
    if es.codec == VLC_CODEC_VP9 && es.has_vpx_alpha() {
        return None;
    }

    match (es.cat, es.codec) {
        (EsCategory::Video, c) if c == VLC_CODEC_VP9 => Some((AvCodecId::Vp9, "vp9")),
        _ => None,
    }
}

/// Minimal `AVCodecContext` state required by `avparser`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AvCodecContext {
    pub codec_id: AvCodecId,
    pub codec_name: &'static str,
}

impl AvCodecContext {
    /// Allocates a codec context for a supported `AvCodecId` (`avcodec_alloc_context3`).
    pub fn alloc(codec_id: AvCodecId, codec_name: &'static str) -> VlcResult<Self> {
        if codec_id == AvCodecId::None {
            return Err(VlcError::Generic("unknown codec id".to_owned()));
        }
        Ok(Self {
            codec_id,
            codec_name,
        })
    }
}

/// Parsed VP9 frame metadata from the uncompressed bitstream header.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct Vp9FrameHeader {
    pict_type: AvPictureType,
    key_frame: i32,
}

/// Pure-Rust `AVCodecParserContext` for splitting frames and extracting picture types.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AvCodecParserContext {
    pub codec_id: AvCodecId,
    pub pict_type: AvPictureType,
    pub key_frame: i32,
    pub pts: i64,
    pub dts: i64,
}

impl AvCodecParserContext {
    /// Initializes a parser context for `codec_id` (`av_parser_init`).
    pub fn init(codec_id: AvCodecId) -> Option<Self> {
        match codec_id {
            AvCodecId::Vp9 => Some(Self {
                codec_id,
                pict_type: AvPictureType::None,
                key_frame: -1,
                pts: AV_NOPTS_VALUE,
                dts: AV_NOPTS_VALUE,
            }),
            AvCodecId::None => None,
        }
    }

    /// Parses one frame out of `indata` (`av_parser_parse2`), returning `(consumed, out_range)`.
    ///
    /// On success, `out_range` is `Some((start, end))` relative to `indata`, and
    /// `self.pict_type` / `self.key_frame` are updated for the emitted frame.
    pub fn parse2(
        &mut self,
        _codec_ctx: &mut AvCodecContext,
        indata: &[u8],
        pts: i64,
        dts: i64,
    ) -> (usize, Option<(usize, usize)>) {
        self.pts = pts;
        self.dts = dts;
        self.pict_type = AvPictureType::None;
        self.key_frame = -1;

        if indata.is_empty() {
            return (0, None);
        }

        match self.codec_id {
            AvCodecId::Vp9 => self.parse_vp9(indata),
            AvCodecId::None => (0, None),
        }
    }

    fn parse_vp9(&mut self, indata: &[u8]) -> (usize, Option<(usize, usize)>) {
        // Check for a VP9 superframe index at the end of `indata` (VP9 Spec Annex B).
        if let Some((first_frame_len, is_single_remaining)) = detect_vp9_superframe_first_len(indata) {
            if first_frame_len > 0 && first_frame_len <= indata.len() {
                if let Some(hdr) = parse_vp9_uncompressed_header(&indata[..first_frame_len]) {
                    self.pict_type = hdr.pict_type;
                    self.key_frame = hdr.key_frame;
                }
                let consumed = if is_single_remaining {
                    indata.len()
                } else {
                    first_frame_len
                };
                return (consumed, Some((0, first_frame_len)));
            }
        }

        // Regular single VP9 frame.
        if let Some(hdr) = parse_vp9_uncompressed_header(indata) {
            self.pict_type = hdr.pict_type;
            self.key_frame = hdr.key_frame;
        }
        (indata.len(), Some((0, indata.len())))
    }
}

/// Inspects `buf` for a trailing VP9 superframe index and returns
/// `(first_frame_len, is_last_frame_before_index)`.
fn detect_vp9_superframe_first_len(buf: &[u8]) -> Option<(usize, bool)> {
    let marker = *buf.last()?;
    if (marker & 0xe0) != 0xc0 {
        return None;
    }

    let bytes_per_framesize = (((marker >> 3) & 0x03) as usize) + 1;
    let frames_in_superframe = ((marker & 0x07) as usize) + 1;
    let index_size = 2 + frames_in_superframe * bytes_per_framesize;

    if buf.len() < index_size {
        return None;
    }

    let index_start = buf.len() - index_size;
    if buf[index_start] != marker {
        return None;
    }

    let mut sizes = [0usize; 8];
    let mut total_payload = 0usize;
    for (idx, slot) in sizes[..frames_in_superframe].iter_mut().enumerate() {
        let off = index_start + 1 + idx * bytes_per_framesize;
        let mut sz = 0usize;
        for b_idx in 0..bytes_per_framesize {
            sz |= (buf[off + b_idx] as usize) << (b_idx * 8);
        }
        *slot = sz;
        total_payload = total_payload.checked_add(sz)?;
    }

    // Match either a full superframe (`total_payload == index_start`) or a tail slice
    // remaining after earlier frames were already consumed (`index_start <= total_payload`).
    if total_payload == index_start {
        return Some((sizes[0], frames_in_superframe == 1));
    }

    // When `i_offset` has advanced past earlier frames, `buf` ends with the same
    // superframe index and starts at one of the remaining frame boundaries.
    let mut suffix_sum = 0usize;
    for start_idx in (0..frames_in_superframe).rev() {
        suffix_sum = suffix_sum.checked_add(sizes[start_idx])?;
        if suffix_sum == index_start {
            let is_last = start_idx + 1 == frames_in_superframe;
            return Some((sizes[start_idx], is_last));
        }
    }

    None
}

/// Parses the leading bits of a VP9 uncompressed header to extract `pict_type` and `key_frame`.
fn parse_vp9_uncompressed_header(frame: &[u8]) -> Option<Vp9FrameHeader> {
    let b0 = *frame.first()?;
    let frame_marker = (b0 >> 6) & 0x03;
    if frame_marker != 0x02 {
        return None;
    }

    let profile_low = (b0 >> 5) & 0x01;
    let profile_high = (b0 >> 4) & 0x01;
    let profile = (profile_high << 1) | profile_low;

    let (show_existing_frame, frame_type) = if profile == 3 {
        // Bit 3 is reserved_zero, bit 2 is show_existing_frame, bit 1 is frame_type.
        (((b0 >> 2) & 0x01) != 0, (b0 >> 1) & 0x01)
    } else {
        // Bit 3 is show_existing_frame, bit 2 is frame_type.
        (((b0 >> 3) & 0x01) != 0, (b0 >> 2) & 0x01)
    };

    if show_existing_frame || frame_type != 0 {
        Some(Vp9FrameHeader {
            pict_type: AvPictureType::P,
            key_frame: 0,
        })
    } else {
        Some(Vp9FrameHeader {
            pict_type: AvPictureType::I,
            key_frame: 1,
        })
    }
}

/// Internal state mirroring `decoder_sys_t` in `modules/packetizer/avparser.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DecoderSys {
    pub parser_ctx: AvCodecParserContext,
    pub codec_ctx: AvCodecContext,
    pub offset: usize,
}

/// Packetizer instance mirroring `decoder_t` + `avparser` callbacks.
#[derive(Debug, Clone)]
pub struct AvParserPacketizer {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub sys: Option<DecoderSys>,
    pub closed_on_flush: bool,
    pub last_error: Option<String>,
}

impl AvParserPacketizer {
    /// Creates a new uninitialized packetizer for the given input format.
    pub fn new(fmt_in: EsFormat) -> Self {
        let fmt_out = EsFormat::new(fmt_in.cat, VLC_CODEC_UNKNOWN);
        Self {
            fmt_in,
            fmt_out,
            sys: None,
            closed_on_flush: false,
            last_error: None,
        }
    }

    /// Probes and opens the packetizer (`avparser_OpenPacketizer`).
    pub fn open(&mut self) -> VlcResult<()> {
        // Restrict to VP9 for now (matching upstream comment).
        if self.fmt_in.codec != VLC_CODEC_VP9 {
            return Err(VlcError::Unsupported("only VP9 is supported by avparser".to_owned()));
        }
        if es_format_has_vpx_alpha(&self.fmt_in) {
            return Err(VlcError::Unsupported("VP9 alpha extradata is not supported".to_owned()));
        }

        let (avcodec_id, codec_name) = get_ffmpeg_codec(&self.fmt_in)
            .ok_or_else(|| VlcError::Generic("no matching ffmpeg codec".to_owned()))?;

        // It is less likely to have a parser than a codec, start by that.
        let parser_ctx = AvCodecParserContext::init(avcodec_id)
            .ok_or_else(|| VlcError::Generic("failed to initialize av_parser".to_owned()))?;

        let codec_ctx = AvCodecContext::alloc(avcodec_id, codec_name)?;

        self.sys = Some(DecoderSys {
            parser_ctx,
            codec_ctx,
            offset: 0,
        });
        self.closed_on_flush = false;
        self.last_error = None;
        self.fmt_out = self.fmt_in.clone();

        Ok(())
    }

    /// Closes the packetizer and releases internal contexts (`avparser_ClosePacketizer`).
    pub fn close(&mut self) {
        self.sys = None;
    }

    /// Flushes the packetizer by closing and reopening (`FlushPacketizer`).
    pub fn flush(&mut self) {
        self.close();
        self.fmt_out.change(self.fmt_in.cat, VLC_CODEC_UNKNOWN);
        if let Err(err) = self.open() {
            self.last_error = Some(format!("failed to flush with error: {err}"));
            self.closed_on_flush = true;
        }
    }

    /// Packetizes a frame (`Packetize` / `PacketizeClosed`).
    ///
    /// Returns `Some(frame)` for each output frame produced. When a multi-frame
    /// input block yields a sub-slice, `*block` remains `Some(...)` so the caller
    /// can invoke `packetize` repeatedly until `*block` is consumed (`None`).
    pub fn packetize(&mut self, block: &mut Option<VlcFrame>) -> Option<VlcFrame> {
        if self.closed_on_flush {
            return packetize_closed(block);
        }

        let sys = self.sys.as_mut()?;
        let input = block.as_ref()?;

        if (input.flags & BLOCK_FLAG_CORRUPTED) != 0 {
            *block = None;
            return None;
        }

        let in_len = input.data.len().saturating_sub(sys.offset);
        if in_len == 0 {
            sys.offset = 0;
            *block = None;
            return None;
        }

        let indata = &input.data[sys.offset..];
        let (consumed, out_range) = sys.parser_ctx.parse2(
            &mut sys.codec_ctx,
            indata,
            to_av_ts(input.pts),
            to_av_ts(input.dts),
        );
        let base_offset = sys.offset;
        sys.offset = sys.offset.saturating_add(consumed);

        let (rel_start, rel_end) = match out_range {
            Some((s, e)) if e > s && e <= indata.len() => (s, e),
            _ => {
                sys.offset = 0;
                *block = None;
                return None;
            }
        };

        let out_len = rel_end - rel_start;
        let total_len = input.data.len();

        let mut ret = if out_len < total_len {
            let abs_start = base_offset + rel_start;
            let abs_end = base_offset + rel_end;
            let blk = block.as_mut()?;
            let mut sub = VlcFrame::new(blk.data[abs_start..abs_end].to_vec());
            sub.flags = blk.flags;
            if (blk.flags & BLOCK_FLAG_DISCONTINUITY) != 0 {
                blk.flags &= !BLOCK_FLAG_DISCONTINUITY;
            }
            sub.pts = blk.pts;
            sub.dts = blk.dts;
            blk.pts = VLC_TICK_INVALID;
            blk.dts = VLC_TICK_INVALID;
            sub
        } else {
            // Pass the input block as-is.
            sys.offset = 0;
            block.take()?
        };

        if self.fmt_in.cat == EsCategory::Video {
            match sys.parser_ctx.pict_type {
                AvPictureType::I => ret.flags |= BLOCK_FLAG_TYPE_I,
                AvPictureType::P => ret.flags |= BLOCK_FLAG_TYPE_P,
                AvPictureType::B => ret.flags |= BLOCK_FLAG_TYPE_B,
                _ => {}
            }
        }

        if sys.parser_ctx.key_frame == 1 {
            ret.flags |= BLOCK_FLAG_TYPE_I;
        }

        Some(ret)
    }
}

/// Packetizer stub active after a failed flush (`PacketizeClosed`).
pub fn packetize_closed(block: &mut Option<VlcFrame>) -> Option<VlcFrame> {
    *block = None;
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_rejects_non_vp9_and_vpx_alpha() {
        let h264_fmt = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        let mut pkt = AvParserPacketizer::new(h264_fmt);
        assert!(matches!(pkt.open(), Err(VlcError::Unsupported(_))));

        let mut vp9_alpha = EsFormat::new(EsCategory::Video, VLC_CODEC_VP9);
        vp9_alpha.level = 0x1000;
        let mut pkt_alpha = AvParserPacketizer::new(vp9_alpha);
        assert!(matches!(pkt_alpha.open(), Err(VlcError::Unsupported(_))));

        let vp9_fmt = EsFormat::new(EsCategory::Video, VLC_CODEC_VP9);
        let mut pkt_ok = AvParserPacketizer::new(vp9_fmt);
        assert!(pkt_ok.open().is_ok());
        assert_eq!(pkt_ok.fmt_out.codec, VLC_CODEC_VP9);
    }

    #[test]
    fn packetize_single_vp9_keyframe_and_corrupted_drop() {
        let fmt = EsFormat::new(EsCategory::Video, VLC_CODEC_VP9);
        let mut pkt = AvParserPacketizer::new(fmt);
        pkt.open().expect("VP9 packetizer should open");

        // VP9 profile 0 keyframe (frame_marker=2, profile=0, show_existing=0, frame_type=0 -> 0x80)
        let mut kf = VlcFrame::new(vec![0x80, 0x11, 0x22, 0x33]);
        kf.pts = VLC_TICK_0 + 1000;
        kf.dts = VLC_TICK_0 + 1000;
        let mut opt = Some(kf);

        let out = pkt.packetize(&mut opt).expect("should emit keyframe");
        assert!(opt.is_none());
        assert_ne!(out.flags & BLOCK_FLAG_TYPE_I, 0);
        assert_eq!(out.pts, VLC_TICK_0 + 1000);

        // Corrupted frame must be dropped and block cleared
        let mut bad = VlcFrame::new(vec![0x84, 0x00]);
        bad.flags = BLOCK_FLAG_CORRUPTED;
        let mut opt_bad = Some(bad);
        assert!(pkt.packetize(&mut opt_bad).is_none());
        assert!(opt_bad.is_none());
    }

    #[test]
    fn packetize_vp9_superframe_splits_frames_and_timestamps() {
        let fmt = EsFormat::new(EsCategory::Video, VLC_CODEC_VP9);
        let mut pkt = AvParserPacketizer::new(fmt);
        pkt.open().expect("VP9 packetizer should open");

        // 2-frame VP9 superframe:
        // Frame 0 (4 bytes): keyframe (0x80)
        // Frame 1 (5 bytes): inter frame (0x84)
        // Index (4 bytes): marker=0xc1 (1-byte sizes, 2 frames), size0=4, size1=5, marker=0xc1
        let data = vec![
            0x80, 0x01, 0x02, 0x03, // frame 0
            0x84, 0x10, 0x20, 0x30, 0x40, // frame 1
            0xc1, 4, 5, 0xc1, // superframe index
        ];
        let mut frame = VlcFrame::new(data);
        frame.flags = BLOCK_FLAG_DISCONTINUITY;
        frame.pts = VLC_TICK_0 + 5_000;
        frame.dts = VLC_TICK_0 + 4_000;

        let mut input = Some(frame);

        let f0 = pkt.packetize(&mut input).expect("frame 0");
        assert_eq!(f0.data, vec![0x80, 0x01, 0x02, 0x03]);
        assert_ne!(f0.flags & BLOCK_FLAG_TYPE_I, 0);
        assert_ne!(f0.flags & BLOCK_FLAG_DISCONTINUITY, 0);
        assert_eq!(f0.pts, VLC_TICK_0 + 5_000);
        assert_eq!(f0.dts, VLC_TICK_0 + 4_000);
        assert!(input.is_some());

        let f1 = pkt.packetize(&mut input).expect("frame 1");
        assert_eq!(f1.data, vec![0x84, 0x10, 0x20, 0x30, 0x40]);
        assert_ne!(f1.flags & BLOCK_FLAG_TYPE_P, 0);
        assert_eq!(f1.flags & BLOCK_FLAG_DISCONTINUITY, 0);
        assert_eq!(f1.pts, VLC_TICK_INVALID);
        assert_eq!(f1.dts, VLC_TICK_INVALID);

        // Next call drains the superframe index offset and releases the input block.
        assert!(pkt.packetize(&mut input).is_none());
        assert!(input.is_none());
    }

    #[test]
    fn flush_reopens_and_transitions_to_closed_on_failure() {
        let fmt = EsFormat::new(EsCategory::Video, VLC_CODEC_VP9);
        let mut pkt = AvParserPacketizer::new(fmt);
        pkt.open().expect("open");
        pkt.flush();
        assert!(!pkt.closed_on_flush);
        assert!(pkt.sys.is_some());

        // Simulate format becoming unsupported prior to flush -> PacketizeClosed
        pkt.fmt_in.codec = VLC_CODEC_UNKNOWN;
        pkt.flush();
        assert!(pkt.closed_on_flush);
        assert!(pkt.sys.is_none());

        let mut blk = Some(VlcFrame::new(vec![0x80, 0x01]));
        assert!(pkt.packetize(&mut blk).is_none());
        assert!(blk.is_none());
    }

    #[test]
    fn av_timestamp_conversion_round_trip() {
        assert_eq!(to_av_ts(VLC_TICK_INVALID), AV_NOPTS_VALUE);
        assert_eq!(from_av_ts(AV_NOPTS_VALUE), VLC_TICK_INVALID);

        let tick = VLC_TICK_0 + 42_000;
        assert_eq!(from_av_ts(to_av_ts(tick)), tick);
    }
}
