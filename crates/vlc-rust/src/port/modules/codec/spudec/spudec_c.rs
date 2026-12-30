//! Pure-Rust port of `videolan/vlc` `modules/codec/spudec/spudec.c`.
//!
//! Upstream provenance:
//! - Source: `modules/codec/spudec/spudec.c` (SPU decoder/packetizer thread)
//! - Copyright (C) 2000-2001, 2006 VLC authors and VideoLAN
//! - Authors: Sam Hocevar <sam@zoy.org>, Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// FourCC for DVD SPU subtitles (`VLC_CODEC_SPU`, `'spu '`).
pub const VLC_CODEC_SPU: VlcFourcc = VlcFourcc::from_bytes(*b"spu ");

/// Frame flag indicating corrupted input data (`VLC_FRAME_FLAG_CORRUPTED` / `BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// Option name for disabling DVD subtitle transparency (`"dvdsub-transparency"`).
pub const SPUDEC_OPT_DISABLE_TRANSPARENCY: &str = "dvdsub-transparency";

/// Option short description (`DVDSUBTRANS_DISABLE_TEXT`).
pub const DVDSUBTRANS_DISABLE_TEXT: &str = "Disable DVD subtitle transparency";

/// Option long description (`DVDSUBTRANS_DISABLE_LONGTEXT`).
pub const DVDSUBTRANS_DISABLE_LONGTEXT: &str =
    "Removes all transparency effects used in DVD subtitles.";

/// Module capability and priority constants from `vlc_module_begin()`.
pub const SPUDEC_DECODER_DESCRIPTION: &str = "DVD subtitles decoder";
pub const SPUDEC_DECODER_SHORTNAME: &str = "DVD subtitles";
pub const SPUDEC_DECODER_CAPABILITY: &str = "spu decoder";
pub const SPUDEC_DECODER_PRIORITY: i32 = 75;

pub const SPUDEC_PACKETIZER_DESCRIPTION: &str = "DVD subtitles packetizer";
pub const SPUDEC_PACKETIZER_CAPABILITY: &str = "spu packetizer";
pub const SPUDEC_PACKETIZER_PRIORITY: i32 = 50;

/// Decoder status codes matching `VLCDEC_SUCCESS` / `VLCDEC_ECRITICAL`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SpuDecodeStatus {
    Success,
    Critical,
}

/// Subtitle stream format subset consumed by `spudec.c` (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpuEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    /// Mirrors `fmt_in->subs.b_forced`.
    pub subs_forced: bool,
}

impl Default for SpuEsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Spu,
            codec: VLC_CODEC_SPU,
            subs_forced: false,
        }
    }
}

/// Configuration variables inherited during `OpenCommon` (`var_InheritBool`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SpuDecoderConfig {
    /// Value of `"dvdsub-transparency"` (default `false`).
    pub dvdsub_transparency: bool,
}

/// Internal decoder/packetizer state matching `decoder_sys_t` in `spudec.h`.
#[derive(Debug, Clone, Default)]
pub struct SpuDecoderSys {
    pub b_packetizer: bool,
    pub b_disabletrans: bool,
    pub b_forcedonly: bool,

    pub i_pts: VlcTick,
    pub i_spu_size: u32,
    pub i_rle_size: u32,
    pub i_spu: usize,

    pub p_block: Vec<VlcFrame>,
    pub buffer: Vec<u8>,
}

/// Reassembled SPU packet handed to `ParsePacket` during `Decode`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpuExtractedPacket {
    pub pts: VlcTick,
    pub spu_size: u32,
    pub rle_size: u32,
    pub disable_transparency: bool,
    pub forced_only: bool,
    pub data: Vec<u8>,
}

/// DVD subtitle (SPU) decoder and packetizer instance mirroring `decoder_t` + `decoder_sys_t`.
#[derive(Debug, Clone)]
pub struct SpuDecoder {
    pub fmt_in: SpuEsFormat,
    pub fmt_out: SpuEsFormat,
    pub sys: SpuDecoderSys,
    pub debug_messages: Vec<String>,
}

impl SpuDecoder {
    /// Opens an SPU decoder (`DecoderOpen` -> `OpenCommon(p_this, false)`).
    pub fn decoder_open(fmt_in: SpuEsFormat, config: SpuDecoderConfig) -> VlcResult<Self> {
        Self::open_common(fmt_in, config, false)
    }

    /// Opens an SPU packetizer (`PacketizerOpen` -> `OpenCommon(p_this, true)`).
    pub fn packetizer_open(fmt_in: SpuEsFormat, config: SpuDecoderConfig) -> VlcResult<Self> {
        Self::open_common(fmt_in, config, true)
    }

    /// Common initialization matching `OpenCommon(vlc_object_t *p_this, bool b_packetizer)`.
    pub fn open_common(
        fmt_in: SpuEsFormat,
        config: SpuDecoderConfig,
        b_packetizer: bool,
    ) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_SPU {
            return Err(VlcError::Generic(format!(
                "unsupported codec {}, expected {}",
                fmt_in.codec, VLC_CODEC_SPU
            )));
        }

        let fmt_out = if b_packetizer {
            let mut out = fmt_in.clone();
            out.codec = VLC_CODEC_SPU;
            out
        } else {
            SpuEsFormat {
                category: EsCategory::Spu,
                codec: VLC_CODEC_SPU,
                subs_forced: false,
            }
        };

        let sys = SpuDecoderSys {
            b_packetizer,
            b_disabletrans: config.dvdsub_transparency,
            b_forcedonly: fmt_in.subs_forced,
            i_pts: VLC_TICK_INVALID,
            i_spu_size: 0,
            i_rle_size: 0,
            i_spu: 0,
            p_block: Vec::new(),
            buffer: Vec::new(),
        };

        Ok(Self {
            fmt_in,
            fmt_out,
            sys,
            debug_messages: Vec::new(),
        })
    }

    /// Releases queued block chain and internal buffer (`Close`).
    pub fn close(&mut self) {
        self.sys.p_block.clear();
        self.sys.buffer.clear();
        self.sys.buffer.shrink_to_fit();
        self.reset_packet_state();
    }

    /// Resets per-SPU accumulation state after decoding, packetizing, or rejecting a header.
    fn reset_packet_state(&mut self) {
        self.sys.i_spu_size = 0;
        self.sys.i_rle_size = 0;
        self.sys.i_spu = 0;
        self.sys.p_block.clear();
    }

    /// Decodes an input SPU block, invoking `parse_packet` when a complete SPU unit is ready.
    ///
    /// Mirrors `Decode(decoder_t *p_dec, block_t *p_block)` in `spudec.c`.
    /// Passing `None` performs no drain and returns `Ok(SpuDecodeStatus::Success)`.
    pub fn decode_with<F>(
        &mut self,
        block: Option<VlcFrame>,
        mut parse_packet: F,
    ) -> VlcResult<SpuDecodeStatus>
    where
        F: FnMut(&SpuDecoderSys),
    {
        let Some(p_block) = block else {
            return Ok(SpuDecodeStatus::Success);
        };

        let Some(spu_blocks) = self.reassemble(p_block) else {
            return Ok(SpuDecodeStatus::Success);
        };

        let block_size = chain_byte_size(&spu_blocks);
        self.sys.buffer.clear();
        if self.sys.buffer.capacity() < block_size {
            self.sys
                .buffer
                .try_reserve(block_size - self.sys.buffer.capacity())
                .map_err(|_| VlcError::NoMem)?;
        }

        let extracted = chain_extract(&spu_blocks, &mut self.sys.buffer);
        self.sys.i_spu = extracted;
        self.sys.i_pts = spu_blocks
            .first()
            .map(|f| f.pts)
            .unwrap_or(VLC_TICK_INVALID);

        parse_packet(&self.sys);

        self.reset_packet_state();
        Ok(SpuDecodeStatus::Success)
    }

    /// Convenience wrapper around `decode_with` that returns the extracted SPU payload
    /// ready for `ParsePacket`.
    pub fn decode(&mut self, block: Option<VlcFrame>) -> VlcResult<Option<SpuExtractedPacket>> {
        let mut out = None;
        self.decode_with(block, |sys| {
            out = Some(SpuExtractedPacket {
                pts: sys.i_pts,
                spu_size: sys.i_spu_size,
                rle_size: sys.i_rle_size,
                disable_transparency: sys.b_disabletrans,
                forced_only: sys.b_forcedonly,
                data: sys.buffer[..sys.i_spu].to_vec(),
            });
        })?;
        Ok(out)
    }

    /// Reassembles and gathers complete SPU packets (`Packetize`).
    ///
    /// Mirrors `Packetize(decoder_t *p_dec, block_t **pp_block)` in `spudec.c`:
    /// takes ownership of `*pp_block` (setting it to `None`), returns `None` when
    /// draining or waiting for more chunks, and returns a gathered `VlcFrame` with
    /// `dts = pts` and `length = VLC_TICK_INVALID` once complete.
    pub fn packetize(&mut self, pp_block: Option<&mut Option<VlcFrame>>) -> Option<VlcFrame> {
        let slot = pp_block?;
        let p_block = slot.take()?;

        let mut spu_blocks = self.reassemble(p_block)?;

        if let Some(first) = spu_blocks.first_mut() {
            first.dts = first.pts;
            first.length = VLC_TICK_INVALID;
        }

        self.reset_packet_state();
        chain_gather(spu_blocks)
    }

    /// Accumulates incoming SPU fragment blocks until a complete SPU packet is assembled.
    ///
    /// Mirrors `Reassemble(decoder_t *p_dec, block_t *p_block)` in `spudec.c`.
    pub fn reassemble(&mut self, p_block: VlcFrame) -> Option<Vec<VlcFrame>> {
        if (p_block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
            return None;
        }

        if self.sys.i_spu_size == 0
            && (p_block.pts == VLC_TICK_INVALID || p_block.data.len() < 4)
        {
            self.debug_messages
                .push("invalid starting packet (size < 4 or pts <=0)".to_string());
            self.debug_messages.push(format!(
                "spu size: {}, i_pts: {} i_buffer: {}",
                self.sys.i_spu_size,
                p_block.pts,
                p_block.data.len()
            ));
            return None;
        }

        let buf_len = p_block.data.len();
        self.sys.p_block.push(p_block);
        self.sys.i_spu += buf_len;

        if self.sys.i_spu_size == 0 {
            // Safe: p_block.data.len() >= 4 was verified above and p_block was just pushed.
            let first = &self.sys.p_block[0].data;
            let spu_size = ((first[0] as u32) << 8) | (first[1] as u32);
            let ctrl_offset = ((first[2] as u32) << 8) | (first[3] as u32);
            // Match C unsigned arithmetic `((b[2] << 8) | b[3]) - 4` so ctrl_offset < 4
            // wraps above spu_size and is rejected identically.
            let rle_size = ctrl_offset.wrapping_sub(4);

            self.sys.i_spu_size = spu_size;
            self.sys.i_rle_size = rle_size;

            if spu_size == 0 || rle_size >= spu_size {
                self.reset_packet_state();
                return None;
            }
        }

        if self.sys.i_spu >= self.sys.i_spu_size as usize {
            if self.sys.i_spu > self.sys.i_spu_size as usize {
                self.debug_messages.push(format!(
                    "SPU packets size={} should be {}",
                    self.sys.i_spu, self.sys.i_spu_size
                ));
            }
            return Some(std::mem::take(&mut self.sys.p_block));
        }

        None
    }
}

/// Computes total payload byte size across a frame chain (`vlc_frame_ChainProperties`).
fn chain_byte_size(chain: &[VlcFrame]) -> usize {
    chain.iter().map(|f| f.data.len()).sum()
}

/// Extracts all bytes from a frame chain into `dst` (`block_ChainExtract`).
fn chain_extract(chain: &[VlcFrame], dst: &mut Vec<u8>) -> usize {
    dst.clear();
    for frame in chain {
        dst.extend_from_slice(&frame.data);
    }
    dst.len()
}

/// Concatenates a non-empty frame chain into one contiguous frame (`block_ChainGather`).
fn chain_gather(mut chain: Vec<VlcFrame>) -> Option<VlcFrame> {
    if chain.is_empty() {
        return None;
    }
    if chain.len() == 1 {
        return chain.pop();
    }

    let total_size = chain_byte_size(&chain);
    let mut first = chain.remove(0);
    first.data.reserve(total_size.saturating_sub(first.data.len()));
    for rest in chain {
        first.data.extend_from_slice(&rest.data);
    }
    Some(first)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_spu_frame(data: Vec<u8>, pts: VlcTick, flags: u32) -> VlcFrame {
        let mut frame = VlcFrame::new(data);
        frame.pts = pts;
        frame.flags = flags;
        frame
    }

    #[test]
    fn open_rejects_non_spu_and_initializes_decoder_or_packetizer() {
        let bad_fmt = SpuEsFormat {
            category: EsCategory::Spu,
            codec: VlcFourcc::from_bytes(*b"subt"),
            subs_forced: false,
        };
        assert!(SpuDecoder::decoder_open(bad_fmt, SpuDecoderConfig::default()).is_err());

        let fmt = SpuEsFormat {
            category: EsCategory::Spu,
            codec: VLC_CODEC_SPU,
            subs_forced: true,
        };
        let cfg = SpuDecoderConfig {
            dvdsub_transparency: true,
        };

        let dec = SpuDecoder::decoder_open(fmt.clone(), cfg).expect("decoder opens");
        assert!(!dec.sys.b_packetizer);
        assert!(dec.sys.b_disabletrans);
        assert!(dec.sys.b_forcedonly);
        assert_eq!(dec.fmt_out.codec, VLC_CODEC_SPU);

        let pkt = SpuDecoder::packetizer_open(fmt, cfg).expect("packetizer opens");
        assert!(pkt.sys.b_packetizer);
        assert!(pkt.fmt_out.subs_forced);
        assert_eq!(pkt.fmt_out.codec, VLC_CODEC_SPU);
    }

    #[test]
    fn reassemble_and_decode_multi_chunk_spu_packet() {
        let fmt = SpuEsFormat::default();
        let mut dec = SpuDecoder::decoder_open(fmt, SpuDecoderConfig::default()).unwrap();

        // Total SPU size = 10, control offset = 6 => rle_size = 2 (< 10).
        let chunk1 = make_spu_frame(vec![0x00, 0x0A, 0x00, 0x06, 0xAA, 0xBB], 1_500_000, 0);
        let chunk2 = make_spu_frame(vec![0xCC, 0xDD, 0xEE, 0xFF], VLC_TICK_INVALID, 0);

        assert_eq!(dec.decode(None).unwrap(), None);
        assert_eq!(dec.decode(Some(chunk1)).unwrap(), None);

        let pkt = dec
            .decode(Some(chunk2))
            .unwrap()
            .expect("second chunk completes SPU packet");
        assert_eq!(pkt.pts, 1_500_000);
        assert_eq!(pkt.spu_size, 10);
        assert_eq!(pkt.rle_size, 2);
        assert_eq!(
            pkt.data,
            vec![0x00, 0x0A, 0x00, 0x06, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF]
        );

        // State must be reset after Decode.
        assert_eq!(dec.sys.i_spu_size, 0);
        assert_eq!(dec.sys.i_rle_size, 0);
        assert_eq!(dec.sys.i_spu, 0);
        assert!(dec.sys.p_block.is_empty());
    }

    #[test]
    fn packetizer_sets_dts_and_invalid_length_and_gathers_chunks() {
        let fmt = SpuEsFormat::default();
        let mut pkt = SpuDecoder::packetizer_open(fmt, SpuDecoderConfig::default()).unwrap();

        let mut slot1 = Some(make_spu_frame(vec![0x00, 0x08, 0x00, 0x06], 2_000_000, 0));
        assert!(pkt.packetize(Some(&mut slot1)).is_none());
        assert!(slot1.is_none());

        let mut slot2 = Some(make_spu_frame(vec![0x11, 0x22, 0x33, 0x44], 2_100_000, 0));
        let gathered = pkt
            .packetize(Some(&mut slot2))
            .expect("packetizer outputs gathered SPU frame");
        assert!(slot2.is_none());
        assert_eq!(gathered.pts, 2_000_000);
        assert_eq!(gathered.dts, 2_000_000);
        assert_eq!(gathered.length, VLC_TICK_INVALID);
        assert_eq!(
            gathered.data,
            vec![0x00, 0x08, 0x00, 0x06, 0x11, 0x22, 0x33, 0x44]
        );
    }

    #[test]
    fn reassemble_rejects_corrupted_short_invalid_pts_and_bad_headers() {
        let mut dec = SpuDecoder::decoder_open(SpuEsFormat::default(), SpuDecoderConfig::default())
            .unwrap();

        // Corrupted block dropped.
        let corrupted = make_spu_frame(
            vec![0x00, 0x06, 0x00, 0x04, 0x01, 0x02],
            100,
            BLOCK_FLAG_CORRUPTED,
        );
        assert!(dec.reassemble(corrupted).is_none());

        // Starting packet with invalid PTS or < 4 bytes dropped.
        let bad_pts = make_spu_frame(vec![0x00, 0x06, 0x00, 0x04], VLC_TICK_INVALID, 0);
        assert!(dec.reassemble(bad_pts).is_none());
        let too_short = make_spu_frame(vec![0x00, 0x06, 0x00], 100, 0);
        assert!(dec.reassemble(too_short).is_none());

        // Control offset < 4 wraps unsigned in C and is >= spu_size -> rejected & reset.
        let bad_ctrl = make_spu_frame(vec![0x00, 0x08, 0x00, 0x02, 0, 0, 0, 0], 100, 0);
        assert!(dec.reassemble(bad_ctrl).is_none());
        assert_eq!(dec.sys.i_spu_size, 0);
        assert!(dec.sys.p_block.is_empty());

        // Zero SPU size -> rejected & reset.
        let zero_size = make_spu_frame(vec![0x00, 0x00, 0x00, 0x04], 100, 0);
        assert!(dec.reassemble(zero_size).is_none());
        assert_eq!(dec.sys.i_spu_size, 0);
    }
}
