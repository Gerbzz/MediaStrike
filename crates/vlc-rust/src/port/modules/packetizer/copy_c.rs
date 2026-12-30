//! Pure-Rust port of `videolan/vlc` `modules/packetizer/copy.c`.
//!
//! Upstream provenance:
//! - File: `modules/packetizer/copy.c`
//! - Copyright (C) 2001, 2002, 2006 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>, Eric Petit <titer@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Upstream module description (`N_("Copy packetizer")`).
pub const MODULE_DESCRIPTION: &str = "Copy packetizer";
/// Primary capability (`set_capability( "video packetizer", 1 )`).
pub const CAPABILITY_VIDEO: &str = "video packetizer";
/// Audio submodule capability (`set_capability( "audio packetizer", 1 )`).
pub const CAPABILITY_AUDIO: &str = "audio packetizer";
/// Subtitle submodule capability (`set_capability( "spu packetizer", 1 )`).
pub const CAPABILITY_SPU: &str = "spu packetizer";
/// Capability priority score across video/audio/spu packetizer slots.
pub const CAPABILITY_PRIORITY: i32 = 1;

/// Frame flag: intra frame (`VLC_FRAME_FLAG_TYPE_I` / `BLOCK_FLAG_TYPE_I`).
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;
/// Frame flag: predicted frame (`VLC_FRAME_FLAG_TYPE_P` / `BLOCK_FLAG_TYPE_P`).
pub const BLOCK_FLAG_TYPE_P: u32 = 0x0004;
/// Frame flag: bi-directional predicted frame (`VLC_FRAME_FLAG_TYPE_B` / `BLOCK_FLAG_TYPE_B`).
pub const BLOCK_FLAG_TYPE_B: u32 = 0x0008;
/// Frame flag: inter frame of unknown type (`VLC_FRAME_FLAG_TYPE_PB` / `BLOCK_FLAG_TYPE_PB`).
pub const BLOCK_FLAG_TYPE_PB: u32 = 0x0010;
/// Frame flag: corrupted / data loss (`VLC_FRAME_FLAG_CORRUPTED` / `BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;
/// Frame flag mask covering picture coding types (`BLOCK_FLAG_TYPE_MASK`).
pub const BLOCK_FLAG_TYPE_MASK: u32 =
    BLOCK_FLAG_TYPE_I | BLOCK_FLAG_TYPE_P | BLOCK_FLAG_TYPE_B | BLOCK_FLAG_TYPE_PB;

/// `VLC_CODEC_WMV3` (`VLC_FOURCC('W','M','V','3')`).
pub const VLC_CODEC_WMV3: VlcFourcc = VlcFourcc::from_bytes(*b"WMV3");
/// `VLC_CODEC_OPUS` (`VLC_FOURCC('O','p','u','s')`).
pub const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");

// Audio PCM/float FourCC constants referenced by `vlc_fourcc_GetCodecAudio`.
pub const VLC_CODEC_S8: VlcFourcc = VlcFourcc::from_bytes(*b"s8  ");
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
pub const VLC_CODEC_S24L: VlcFourcc = VlcFourcc::from_bytes(*b"s24l");
pub const VLC_CODEC_S24B: VlcFourcc = VlcFourcc::from_bytes(*b"s24b");
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const VLC_CODEC_S32B: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
pub const VLC_CODEC_F64L: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
pub const VLC_CODEC_F64B: VlcFourcc = VlcFourcc::from_bytes(*b"f64b");

#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32B;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;

#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64B;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64L;

const FOURCC_AFLT: VlcFourcc = VlcFourcc::from_bytes(*b"aflt");
const FOURCC_ARAW: VlcFourcc = VlcFourcc::from_bytes(*b"araw");
const FOURCC_TWOS: VlcFourcc = VlcFourcc::from_bytes(*b"twos");
const FOURCC_SOWT: VlcFourcc = VlcFourcc::from_bytes(*b"sowt");

/// Audio-specific subset of `es_format_t::audio` needed by `copy.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AudioEsFormat {
    pub bits_per_sample: u32,
}

/// Elementary stream format subset corresponding to `es_format_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub extra: Vec<u8>,
    pub audio: AudioEsFormat,
}

impl EsFormat {
    /// Creates a new elementary stream format for the given category and codec.
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            extra: Vec::new(),
            audio: AudioEsFormat::default(),
        }
    }

    /// Attaches codec extradata (`p_extra` / `i_extra`).
    pub fn with_extra(mut self, extra: Vec<u8>) -> Self {
        self.extra = extra;
        self
    }

    /// Sets `audio.i_bitspersample`.
    pub fn with_audio_bits_per_sample(mut self, bits_per_sample: u32) -> Self {
        self.audio.bits_per_sample = bits_per_sample;
        self
    }
}

/// Resolves raw audio FourCC + sample bit depth to a canonical VLC audio codec
/// (mirrors `vlc_fourcc_GetCodecAudio` in `src/misc/fourcc.c`).
pub const fn vlc_fourcc_get_codec_audio(
    fourcc: VlcFourcc,
    bits_per_sample: u32,
) -> Option<VlcFourcc> {
    if fourcc.0 == FOURCC_AFLT.0 {
        return match bits_per_sample {
            25..=32 => Some(VLC_CODEC_FL32),
            57..=64 => Some(VLC_CODEC_FL64),
            _ => None,
        };
    }
    if fourcc.0 == FOURCC_ARAW.0 {
        return match bits_per_sample {
            1..=8 => Some(VLC_CODEC_U8),
            9..=16 => Some(VLC_CODEC_S16L),
            17..=24 => Some(VLC_CODEC_S24L),
            25..=32 => Some(VLC_CODEC_S32L),
            _ => None,
        };
    }
    if fourcc.0 == FOURCC_TWOS.0 {
        return match bits_per_sample {
            1..=8 => Some(VLC_CODEC_S8),
            9..=16 => Some(VLC_CODEC_S16B),
            17..=24 => Some(VLC_CODEC_S24B),
            25..=32 => Some(VLC_CODEC_S32B),
            _ => None,
        };
    }
    if fourcc.0 == FOURCC_SOWT.0 {
        return match bits_per_sample {
            1..=8 => Some(VLC_CODEC_S8),
            9..=16 => Some(VLC_CODEC_S16L),
            17..=24 => Some(VLC_CODEC_S24L),
            25..=32 => Some(VLC_CODEC_S32L),
            _ => None,
        };
    }
    if fourcc.0 == 0 {
        None
    } else {
        Some(fourcc)
    }
}

/// Packetizer dispatch mode selected in `Open`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PacketizeMode {
    /// Standard video/audio path (`Packetize`), buffering one frame to compute length.
    Standard,
    /// Subtitle path (`PacketizeSub`), forwarding each valid block immediately.
    Sub,
}

/// Per-frame parser hook selected in `Open` (`decoder_sys_t::pf_parse`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ParseFnKind {
    None,
    Wmv3,
}

/// Safe pure-Rust MSB-first bit reader matching `bs_t` in `include/vlc_bits.h`.
#[derive(Debug, Clone)]
pub struct BitReader<'a> {
    data: &'a [u8],
    pos_byte: Option<usize>,
    left: u8,
    error: bool,
}

impl<'a> BitReader<'a> {
    /// Initializes a bit reader over `data` (`bs_init`).
    pub fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos_byte: None,
            left: 0,
            error: false,
        }
    }

    fn byte_forward(&mut self, count: usize) -> usize {
        match self.pos_byte {
            None => {
                self.pos_byte = Some(0);
                1
            }
            Some(idx) => {
                if idx >= self.data.len() {
                    return 0;
                }
                let avail = self.data.len() - idx;
                let step = count.min(avail);
                self.pos_byte = Some(idx + step);
                step
            }
        }
    }

    fn refill(&mut self) -> i32 {
        if self.left == 0 {
            if self.byte_forward(1) != 1 {
                return -1;
            }
            if let Some(idx) = self.pos_byte {
                if idx < self.data.len() {
                    self.left = 8;
                }
            }
        }
        if self.left > 0 { 0 } else { 1 }
    }

    /// Returns `true` if the bit stream has reached EOF (`bs_eof`).
    pub fn eof(&mut self) -> bool {
        self.refill() != 0
    }

    /// Returns `true` if a read or skip attempted to advance past EOF (`bs_error`).
    pub fn error(&self) -> bool {
        self.error
    }

    /// Current bit position from the start of the buffer (`bs_pos`).
    pub fn pos(&self) -> usize {
        let byte_pos = match self.pos_byte {
            Some(idx) => {
                if idx < self.data.len() {
                    idx + 1
                } else {
                    idx
                }
            }
            None => 0,
        };
        8 * byte_pos - usize::from(self.left)
    }

    /// Skips `count` bits (`bs_skip`).
    pub fn skip(&mut self, mut count: usize) {
        if count == 0 {
            return;
        }
        if self.refill() != 0 {
            self.error = true;
            return;
        }

        let left = usize::from(self.left);
        if count > left {
            count -= left;
            self.left = 0;
            let bytes = count / 8;
            if bytes > 0 && self.byte_forward(bytes) != bytes {
                self.error = true;
                return;
            }
            let rem = (count % 8) as u8;
            if rem > 0 {
                if self.refill() == 0 {
                    self.left = 8 - rem;
                } else {
                    self.error = true;
                }
            }
        } else {
            self.left -= count as u8;
        }
    }

    /// Reads up to 32 bits MSB-first (`bs_read`).
    pub fn read(&mut self, mut count: u8) -> u32 {
        let mut drop_bits = 0u8;
        let mut result = 0u32;

        if count > 32 {
            drop_bits = count - 32;
            count = 32;
        }

        while count > 0 {
            if self.refill() != 0 {
                self.error = true;
                break;
            }

            let cur_byte = match self.pos_byte.and_then(|i| self.data.get(i)) {
                Some(&b) => b as u32,
                None => {
                    self.error = true;
                    break;
                }
            };

            if self.left > count {
                let mask = (1u32 << count) - 1;
                let shr = self.left - count;
                result |= (cur_byte >> shr) & mask;
                self.left -= count;
                break;
            } else {
                let mask = (1u32 << self.left) - 1;
                let shr = count - self.left;
                if shr >= 32 {
                    result = 0;
                } else {
                    result |= (cur_byte & mask) << shr;
                }
                count -= self.left;
                self.left = 0;
            }
        }

        if drop_bits > 0 {
            self.skip(usize::from(drop_bits));
        }

        result
    }
}

/// Parses a WMV3 sequence header (`extra`) and packet header (`frame.data`) to set
/// `BLOCK_FLAG_TYPE_I`, `BLOCK_FLAG_TYPE_P`, or `BLOCK_FLAG_TYPE_B` (`ParseWMV3`).
pub fn parse_wmv3(extra: &[u8], frame: &mut VlcFrame) {
    // Parse sequence header
    let mut s = BitReader::new(extra);
    if s.read(2) == 3 {
        return;
    }
    s.skip(22);
    let range_reduction = usize::from(s.read(1) != 0);
    let has_frames = s.read(3) > 0;
    s.skip(2);
    let frame_interpolation = usize::from(s.read(1) != 0);
    if s.eof() {
        return;
    }

    // Parse frame type
    let mut s = BitReader::new(&frame.data);
    s.skip(frame_interpolation + 2 + range_reduction);

    frame.flags &= !BLOCK_FLAG_TYPE_MASK;
    if s.read(1) != 0 {
        frame.flags |= BLOCK_FLAG_TYPE_P;
    } else if !has_frames || s.read(1) != 0 {
        frame.flags |= BLOCK_FLAG_TYPE_I;
    } else {
        frame.flags |= BLOCK_FLAG_TYPE_B;
    }
}

/// State for the copy packetizer (`decoder_sys_t` + `decoder_t` format/callback binding).
#[derive(Debug, Clone)]
pub struct CopyPacketizer {
    fmt_in: EsFormat,
    fmt_out: EsFormat,
    pending_block: Option<VlcFrame>,
    parse_kind: ParseFnKind,
    mode: PacketizeMode,
}

impl CopyPacketizer {
    /// Probes and opens the copy packetizer (`Open`).
    pub fn open(fmt_in: EsFormat) -> VlcResult<Self> {
        if !matches!(
            fmt_in.cat,
            EsCategory::Audio | EsCategory::Video | EsCategory::Spu
        ) {
            return Err(VlcError::Generic("invalid ES type".to_string()));
        }

        let parse_kind = if fmt_in.codec == VLC_CODEC_WMV3 {
            ParseFnKind::Wmv3
        } else {
            ParseFnKind::None
        };

        let fcc = if fmt_in.cat == EsCategory::Audio {
            vlc_fourcc_get_codec_audio(fmt_in.codec, fmt_in.audio.bits_per_sample)
                .ok_or_else(|| VlcError::Generic("unknown raw audio sample size".to_string()))?
        } else {
            fmt_in.codec
        };

        let mut fmt_out = fmt_in.clone();
        fmt_out.codec = fcc;

        let mode = if fmt_in.cat == EsCategory::Spu {
            PacketizeMode::Sub
        } else {
            PacketizeMode::Standard
        };

        Ok(Self {
            fmt_in,
            fmt_out,
            pending_block: None,
            parse_kind,
            mode,
        })
    }

    /// Returns the input elementary stream format (`fmt_in`).
    pub fn fmt_in(&self) -> &EsFormat {
        &self.fmt_in
    }

    /// Returns the output elementary stream format (`fmt_out`).
    pub fn fmt_out(&self) -> &EsFormat {
        &self.fmt_out
    }

    /// Returns the active packetize dispatch mode (`Packetize` vs `PacketizeSub`).
    pub fn mode(&self) -> PacketizeMode {
        self.mode
    }

    /// Returns the parser hook selected for this stream.
    pub fn parse_kind(&self) -> ParseFnKind {
        self.parse_kind
    }

    /// Returns the currently buffered frame, if any.
    pub fn pending_frame(&self) -> Option<&VlcFrame> {
        self.pending_block.as_ref()
    }

    /// Drops any buffered frame (`Flush`).
    pub fn flush(&mut self) {
        self.pending_block = None;
    }

    /// Closes the packetizer and releases any buffered frame (`Close`).
    pub fn close(mut self) {
        self.pending_block = None;
    }

    /// Packetizes a single input frame according to the active mode (`Packetize` or `PacketizeSub`).
    pub fn packetize(&mut self, block: Option<VlcFrame>) -> Option<VlcFrame> {
        match self.mode {
            PacketizeMode::Sub => Self::packetize_sub(block),
            PacketizeMode::Standard => self.packetize_standard(block),
        }
    }

    /// Packetizes from a mutable `Option<VlcFrame>` slot matching C `block_t **pp_block`
    /// ownership transfer (`*pp_block = NULL` whenever a non-None block is consumed/released).
    pub fn packetize_slot(
        &mut self,
        pp_block: Option<&mut Option<VlcFrame>>,
    ) -> Option<VlcFrame> {
        let block = pp_block.and_then(|slot| slot.take());
        self.packetize(block)
    }

    fn packetize_standard(&mut self, block: Option<VlcFrame>) -> Option<VlcFrame> {
        let mut block = block?;
        if (block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
            return None;
        }

        if block.dts == VLC_TICK_INVALID {
            block.dts = block.pts;
        }

        if block.dts == VLC_TICK_INVALID {
            return None;
        }

        let mut ret = self.pending_block.take();
        if let Some(ref mut prev) = ret {
            if block.pts > prev.pts && self.fmt_in.codec != VLC_CODEC_OPUS {
                prev.length = block.pts - prev.pts;
            }
        }
        self.pending_block = Some(block);

        if let Some(ref mut prev) = ret {
            if self.parse_kind == ParseFnKind::Wmv3 {
                parse_wmv3(&self.fmt_in.extra, prev);
            }
        }

        ret
    }

    fn packetize_sub(block: Option<VlcFrame>) -> Option<VlcFrame> {
        let mut block = block?;
        if (block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
            return None;
        }

        if block.dts == VLC_TICK_INVALID {
            block.dts = block.pts;
        }

        if block.dts == VLC_TICK_INVALID {
            return None;
        }

        Some(block)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame_with_ts(pts: VlcTick, dts: VlcTick, flags: u32, data: Vec<u8>) -> VlcFrame {
        let mut f = VlcFrame::new(data);
        f.pts = pts;
        f.dts = dts;
        f.flags = flags;
        f
    }

    #[test]
    fn open_validates_category_and_resolves_raw_audio_fourcc() {
        let bad = EsFormat::new(EsCategory::Data, VlcFourcc::from_bytes(*b"data"));
        assert!(CopyPacketizer::open(bad).is_err());

        let unknown_bits = EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"araw"))
            .with_audio_bits_per_sample(0);
        assert!(CopyPacketizer::open(unknown_bits).is_err());

        let pcm = EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"araw"))
            .with_audio_bits_per_sample(16);
        let pkt = CopyPacketizer::open(pcm).expect("araw 16-bit should open");
        assert_eq!(pkt.fmt_out().codec, VLC_CODEC_S16L);
        assert_eq!(pkt.mode(), PacketizeMode::Standard);

        let spu = EsFormat::new(EsCategory::Spu, VlcFourcc::from_bytes(*b"subt"));
        let pkt_spu = CopyPacketizer::open(spu).expect("spu should open");
        assert_eq!(pkt_spu.mode(), PacketizeMode::Sub);
    }

    #[test]
    fn packetize_delays_one_frame_computes_length_and_respects_opus() {
        let fmt_video = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        let mut pkt = CopyPacketizer::open(fmt_video).unwrap();

        // First frame is buffered; returns None, and DTS falls back to PTS.
        assert!(pkt.packetize(Some(frame_with_ts(100, VLC_TICK_INVALID, 0, vec![1]))).is_none());
        // Corrupted or invalid-TS frames are dropped without displacing buffered frame.
        assert!(pkt.packetize(Some(frame_with_ts(200, 200, BLOCK_FLAG_CORRUPTED, vec![2]))).is_none());
        assert!(pkt.packetize(Some(frame_with_ts(VLC_TICK_INVALID, VLC_TICK_INVALID, 0, vec![3]))).is_none());

        let out = pkt
            .packetize(Some(frame_with_ts(250, 240, 0, vec![4])))
            .expect("second valid frame should emit first frame");
        assert_eq!(out.data, vec![1]);
        assert_eq!(out.dts, 100);
        assert_eq!(out.length, 150);

        pkt.flush();
        assert!(pkt.pending_frame().is_none());

        // Opus does not overwrite i_length from PTS delta.
        let fmt_opus = EsFormat::new(EsCategory::Audio, VLC_CODEC_OPUS);
        let mut opus_pkt = CopyPacketizer::open(fmt_opus).unwrap();
        assert!(opus_pkt.packetize(Some(frame_with_ts(100, 100, 0, vec![9]))).is_none());
        let out_opus = opus_pkt
            .packetize(Some(frame_with_ts(500, 500, 0, vec![10])))
            .unwrap();
        assert_eq!(out_opus.length, 0);
    }

    #[test]
    fn packetize_sub_forwards_immediately_without_buffering() {
        let fmt_spu = EsFormat::new(EsCategory::Spu, VlcFourcc::from_bytes(*b"subt"));
        let mut pkt = CopyPacketizer::open(fmt_spu).unwrap();

        assert!(pkt.packetize(None).is_none());
        assert!(pkt.packetize(Some(frame_with_ts(VLC_TICK_INVALID, VLC_TICK_INVALID, 0, vec![1]))).is_none());
        assert!(pkt.packetize(Some(frame_with_ts(50, 50, BLOCK_FLAG_CORRUPTED, vec![2]))).is_none());

        let mut slot = Some(frame_with_ts(300, VLC_TICK_INVALID, 0, vec![7, 8]));
        let out = pkt.packetize_slot(Some(&mut slot)).expect("SPU emits immediately");
        assert!(slot.is_none());
        assert_eq!(out.dts, 300);
        assert_eq!(out.data, vec![7, 8]);
    }

    #[test]
    fn parse_wmv3_extracts_i_p_b_frame_types() {
        // Sequence header (4 bytes):
        // top 2 bits != 3 (0), 22 skipped, range_reduction=0 (bit 7),
        // has_frames=1 (3 bits 6..4 = 0b001), 2 skipped (bits 3..2),
        // frame_interpolation=0 (bit 1).
        // Byte 3 bits: 0_001_00_0_0 = 0x10
        let extra = vec![0x00, 0x00, 0x00, 0x10];
        let fmt = EsFormat::new(EsCategory::Video, VLC_CODEC_WMV3).with_extra(extra);
        let mut pkt = CopyPacketizer::open(fmt).unwrap();

        // With frame_interpolation=0, range_reduction=0 -> skip 2 bits:
        // Bit 2 (0x20) == 1 => P frame
        // Bit 2 == 0, Bit 3 (0x10) == 1 => I frame
        // Bit 2 == 0, Bit 3 == 0 => B frame
        assert!(pkt.packetize(Some(frame_with_ts(10, 10, BLOCK_FLAG_TYPE_B, vec![0x20]))).is_none());
        let p_frame = pkt.packetize(Some(frame_with_ts(20, 20, 0, vec![0x10]))).unwrap();
        assert_eq!(p_frame.flags & BLOCK_FLAG_TYPE_MASK, BLOCK_FLAG_TYPE_P);

        let i_frame = pkt.packetize(Some(frame_with_ts(30, 30, 0, vec![0x00]))).unwrap();
        assert_eq!(i_frame.flags & BLOCK_FLAG_TYPE_MASK, BLOCK_FLAG_TYPE_I);

        let b_frame = pkt.packetize(Some(frame_with_ts(40, 40, 0, vec![0x00]))).unwrap();
        assert_eq!(b_frame.flags & BLOCK_FLAG_TYPE_MASK, BLOCK_FLAG_TYPE_B);

        // Sequence header starting with top 2 bits == 3 (0xC0) or <4 bytes leaves flags untouched.
        let mut untouched = frame_with_ts(50, 50, BLOCK_FLAG_TYPE_PB, vec![0x20]);
        parse_wmv3(&[0xC0, 0x00, 0x00, 0x08], &mut untouched);
        assert_eq!(untouched.flags & BLOCK_FLAG_TYPE_MASK, BLOCK_FLAG_TYPE_PB);
        parse_wmv3(&[0x00, 0x00, 0x00], &mut untouched);
        assert_eq!(untouched.flags & BLOCK_FLAG_TYPE_MASK, BLOCK_FLAG_TYPE_PB);
    }
}
