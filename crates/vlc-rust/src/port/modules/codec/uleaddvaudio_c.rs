//! Pure-Rust port of `videolan/vlc` `modules/codec/uleaddvaudio.c` (Ulead DV audio decoder).
//!
//! Upstream source: `modules/codec/uleaddvaudio.c`
//! Copyright (C) 2012 Laurent Aimar <fenrir@videolan.org>.
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//! GPL-2.0-or-later, preserving upstream VLC provenance.

use crate::prelude::*;

/// Module descriptor metadata mirroring `vlc_module_begin()` in `modules/codec/uleaddvaudio.c`.
pub const MODULE_NAME: &str = "uleaddvaudio";
pub const MODULE_DESCRIPTION: &str = "Ulead DV audio decoder";
pub const MODULE_CAPABILITY: &str = "audio decoder";
pub const CAPABILITY_SCORE: u32 = 50;

/// FourCC for Ulead DV audio NTSC (`VLC_CODEC_ULEAD_DV_AUDIO_NTSC`).
pub const VLC_CODEC_ULEAD_DV_AUDIO_NTSC: VlcFourcc = VlcFourcc::from_bytes([b'm', b's', 0x02, 0x15]);
/// FourCC for Ulead DV audio PAL (`VLC_CODEC_ULEAD_DV_AUDIO_PAL`).
pub const VLC_CODEC_ULEAD_DV_AUDIO_PAL: VlcFourcc = VlcFourcc::from_bytes([b'm', b's', 0x02, 0x16]);

/// FourCC for signed 16-bit little-endian PCM (`VLC_CODEC_S16L`).
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
/// FourCC for signed 16-bit big-endian PCM (`VLC_CODEC_S16B`).
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");

/// Native-endian signed 16-bit PCM (`VLC_CODEC_S16N`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16B;
/// Native-endian signed 16-bit PCM (`VLC_CODEC_S16N`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;

/// Frame flag indicating a stream discontinuity (`BLOCK_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
/// Frame flag indicating corrupted data (`BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// Audio channel bitmask type (`vlc_channel_mask`).
pub type VlcChannelMask = u64;

pub const AOUT_CHAN_FRONT_LEFT: VlcChannelMask = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: VlcChannelMask = 1 << 2;
pub const AOUT_CHAN_LEFT: VlcChannelMask = AOUT_CHAN_FRONT_LEFT;
pub const AOUT_CHAN_RIGHT: VlcChannelMask = AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHANS_FRONT: VlcChannelMask = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_2_0: VlcChannelMask = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_STEREO: VlcChannelMask = AOUT_CHANS_2_0;

/// Ulead DV audio block sizes in bytes.
pub const ULEAD_DV_PAL_BLOCK_SIZE: usize = 8640;
pub const ULEAD_DV_NTSC_BLOCK_SIZE: usize = 7200;

/// Second-channel byte offsets for 16-bit Ulead DV audio blocks.
pub const ULEAD_DV_PAL_CHANNEL_OFFSET: usize = 4320;
pub const ULEAD_DV_NTSC_CHANNEL_OFFSET: usize = 3600;

/// Offset in bytes of the AAUX audio payload passed to `dv_get_audio_sample_count`.
pub const ULEAD_DV_AUDIO_HEADER_OFFSET: usize = 244;

/// Size of the sample de-shuffling table (`decoder_sys_t::shuffle`).
pub const ULEAD_DV_SHUFFLE_SIZE: usize = 2000;

/// Audio elementary stream format descriptor (`audio_format_t` subset).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AudioFormat {
    pub codec: VlcFourcc,
    pub rate: u32,
    pub channels: u8,
    pub bits_per_sample: u32,
    pub physical_channels: VlcChannelMask,
}

impl AudioFormat {
    /// Creates a new [`AudioFormat`] with default channel mask `0`.
    pub const fn new(codec: VlcFourcc, rate: u32, channels: u8, bits_per_sample: u32) -> Self {
        Self {
            codec,
            rate,
            channels,
            bits_per_sample,
            physical_channels: 0,
        }
    }
}

/// Bresenham sample-rate timestamp interpolator (`date_t` from `vlc_tick.h` / `misc/mtime.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Date {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl Date {
    /// Initializes a `Date` (`date_Init`).
    pub const fn init(divider_num: u32, divider_den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num,
            divider_den,
            remainder: 0,
        }
    }

    /// Sets the current timestamp and resets the fractional remainder (`date_Set`).
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    /// Returns the current timestamp (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Advances the timestamp by `nb_samples` using Bresenham remainder accumulation (`date_Increment`).
    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return VLC_TICK_INVALID;
        }

        let dividend = (nb_samples as i128) * (CLOCK_FREQ as i128) * (self.divider_den as i128);
        let div = self.divider_num as i128;
        let quot = (dividend / div) as i64;
        let rem = (dividend % div) as u64;

        self.date += quot;
        let rem_sum = (self.remainder as u64) + rem;
        if rem_sum >= self.divider_num as u64 {
            self.date += 1;
            self.remainder = (rem_sum - self.divider_num as u64) as u32;
        } else {
            self.remainder = rem_sum as u32;
        }

        self.date
    }
}

/// Converts a 12-bit non-linear DV audio sample into a 16-bit linear PCM sample (`dv_audio_12to16`
/// from `modules/demux/rawdv.h`).
pub const fn dv_audio_12to16(mut sample: u16) -> u16 {
    sample = if sample < 0x800 { sample } else { sample | 0xf000 };
    let shift = (sample & 0x0f00) >> 8;

    if shift < 0x2 || shift > 0xd {
        sample
    } else if shift < 0x8 {
        let s = shift - 1;
        sample.wrapping_sub(256 * s).wrapping_shl(s as u32)
    } else {
        let s = 0xe - shift;
        sample
            .wrapping_add((256 * s).wrapping_add(1))
            .wrapping_shl(s as u32)
            .wrapping_sub(1)
    }
}

/// Extracts the per-frame DV audio sample count (`dv_get_audio_sample_count` from `modules/demux/rawdv.h`).
pub fn dv_get_audio_sample_count(buffer: &[u8], is_pal: bool) -> VlcResult<usize> {
    if buffer.len() < 4 {
        return Err(VlcError::InvalidArg(
            "DV audio header slice requires at least 4 bytes".into(),
        ));
    }
    let samples = usize::from(buffer[0] & 0x3f);
    let base = match (buffer[3] >> 3) & 0x07 {
        0 => {
            if is_pal {
                1896
            } else {
                1580
            }
        }
        1 => {
            if is_pal {
                1742
            } else {
                1452
            }
        }
        _ => {
            if is_pal {
                1264
            } else {
                1053
            }
        }
    };
    Ok(samples + base)
}

/// Ulead DV audio decoder state (`decoder_sys_t` + `decoder_t::fmt_out`).
#[derive(Debug, Clone)]
pub struct UleadDvAudioDecoder {
    end_date: Date,
    is_pal: bool,
    is_12bit: bool,
    shuffle: [u16; ULEAD_DV_SHUFFLE_SIZE],
    fmt_out: AudioFormat,
}

impl UleadDvAudioDecoder {
    /// Opens and initializes a Ulead DV audio decoder (`Open` in `modules/codec/uleaddvaudio.c`).
    pub fn open(fmt_in: &AudioFormat) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_ULEAD_DV_AUDIO_NTSC
            && fmt_in.codec != VLC_CODEC_ULEAD_DV_AUDIO_PAL
        {
            return Err(VlcError::Unsupported(format!(
                "unsupported codec for uleaddvaudio: {}",
                fmt_in.codec
            )));
        }
        if fmt_in.bits_per_sample != 12 && fmt_in.bits_per_sample != 16 {
            return Err(VlcError::Unsupported(format!(
                "unsupported bits per sample: {}",
                fmt_in.bits_per_sample
            )));
        }
        if fmt_in.channels != 2 {
            return Err(VlcError::Unsupported(format!(
                "unsupported channel count: {}",
                fmt_in.channels
            )));
        }
        if fmt_in.rate == 0 {
            return Err(VlcError::InvalidArg("sample rate must be > 0".into()));
        }

        let is_pal = fmt_in.codec == VLC_CODEC_ULEAD_DV_AUDIO_PAL;
        let is_12bit = fmt_in.bits_per_sample == 12;
        let end_date = Date::init(fmt_in.rate, 1);

        let mut shuffle = [0u16; ULEAD_DV_SHUFFLE_SIZE];
        let a = if is_pal { 18 } else { 15 };
        let b = 3 * a;
        let step = if is_12bit { 3 } else { 2 };
        for (i, slot) in shuffle.iter_mut().enumerate() {
            let offset = 80 * ((21 * (i % 3) + 9 * (i / 3) + ((i / a) % 3)) % b)
                + step * (i / b)
                + 8;
            *slot = offset as u16;
        }

        let mut fmt_out = AudioFormat::new(VLC_CODEC_S16N, fmt_in.rate, 2, 16);
        fmt_out.physical_channels = AOUT_CHANS_STEREO;

        Ok(Self {
            end_date,
            is_pal,
            is_12bit,
            shuffle,
            fmt_out,
        })
    }

    /// Returns the configured output audio format (`fmt_out`).
    pub const fn fmt_out(&self) -> &AudioFormat {
        &self.fmt_out
    }

    /// Returns `true` when decoding PAL DV audio (`8640`-byte blocks), `false` for NTSC (`7200`).
    pub const fn is_pal(&self) -> bool {
        self.is_pal
    }

    /// Returns `true` when decoding 12-bit non-linear DV audio, `false` for 16-bit linear.
    pub const fn is_12bit(&self) -> bool {
        self.is_12bit
    }

    /// Returns the expected input DV audio block size in bytes.
    pub const fn block_size(&self) -> usize {
        if self.is_pal {
            ULEAD_DV_PAL_BLOCK_SIZE
        } else {
            ULEAD_DV_NTSC_BLOCK_SIZE
        }
    }

    /// Returns the computed de-shuffling offset table (`shuffle[2000]`).
    pub const fn shuffle_table(&self) -> &[u16; ULEAD_DV_SHUFFLE_SIZE] {
        &self.shuffle
    }

    /// Returns the current end-date timestamp (`date_Get(&sys->end_date)`).
    pub const fn end_date(&self) -> VlcTick {
        self.end_date.get()
    }

    /// Flushes decoder timestamp state (`Flush`).
    pub fn flush(&mut self) {
        self.end_date.set(VLC_TICK_INVALID);
    }

    /// Decodes a single Ulead DV audio block from `block`, consuming `block_size()` bytes
    /// (`DecodeBlock` in `modules/codec/uleaddvaudio.c`).
    pub fn decode_block(&mut self, block: &mut VlcFrame) -> VlcResult<Option<VlcFrame>> {
        if block.flags & (BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED) != 0 {
            self.flush();
            if block.flags & BLOCK_FLAG_CORRUPTED != 0 {
                return Ok(None);
            }
        }

        if block.pts != VLC_TICK_INVALID && block.pts != self.end_date.get() {
            self.end_date.set(block.pts);
        }
        block.pts = VLC_TICK_INVALID;

        if self.end_date.get() == VLC_TICK_INVALID {
            // We've just started the stream, wait for the first PTS.
            return Ok(None);
        }

        let block_size = self.block_size();
        if block.data.len() < block_size {
            return Ok(None);
        }

        let output = {
            let src = &block.data[..block_size];
            let sample_count =
                dv_get_audio_sample_count(&src[ULEAD_DV_AUDIO_HEADER_OFFSET..], self.is_pal)?;
            if sample_count > self.shuffle.len() {
                return Err(VlcError::Generic(format!(
                    "decoded sample count {sample_count} exceeds shuffle table capacity {}",
                    self.shuffle.len()
                )));
            }

            let pts = self.end_date.get();
            let length = self.end_date.increment(sample_count as u32) - pts;

            let mut pcm = Vec::with_capacity(sample_count * 4);
            let right_channel_offset = if self.is_pal {
                ULEAD_DV_PAL_CHANNEL_OFFSET
            } else {
                ULEAD_DV_NTSC_CHANNEL_OFFSET
            };

            for &shuffle_off in &self.shuffle[..sample_count] {
                let idx = usize::from(shuffle_off);
                if self.is_12bit {
                    let v = src.get(idx..idx + 3).ok_or_else(|| {
                        VlcError::Generic("12-bit DV sample offset out of bounds".into())
                    })?;
                    let l_raw = (u16::from(v[0]) << 4) | u16::from((v[2] >> 4) & 0x0f);
                    let r_raw = (u16::from(v[1]) << 4) | u16::from(v[2] & 0x0f);
                    let left = dv_audio_12to16(l_raw) as i16;
                    let right = dv_audio_12to16(r_raw) as i16;
                    pcm.extend_from_slice(&left.to_ne_bytes());
                    pcm.extend_from_slice(&right.to_ne_bytes());
                } else {
                    let l_bytes = src.get(idx..idx + 2).ok_or_else(|| {
                        VlcError::Generic("16-bit DV left sample offset out of bounds".into())
                    })?;
                    let r_idx = idx + right_channel_offset;
                    let r_bytes = src.get(r_idx..r_idx + 2).ok_or_else(|| {
                        VlcError::Generic("16-bit DV right sample offset out of bounds".into())
                    })?;
                    let left = i16::from_be_bytes([l_bytes[0], l_bytes[1]]);
                    let right = i16::from_be_bytes([r_bytes[0], r_bytes[1]]);
                    pcm.extend_from_slice(&left.to_ne_bytes());
                    pcm.extend_from_slice(&right.to_ne_bytes());
                }
            }

            let mut out = VlcFrame::new(pcm);
            out.pts = pts;
            out.length = length;
            out.nb_samples = sample_count as u32;
            out
        };

        block.data.drain(..block_size);
        Ok(Some(output))
    }

    /// Decodes an input frame (or drains on `None`), returning all produced output frames
    /// (`DecodeAudio` in `modules/codec/uleaddvaudio.c`).
    pub fn decode_audio(&mut self, block: Option<VlcFrame>) -> VlcResult<Vec<VlcFrame>> {
        let Some(mut frame) = block else {
            // No drain.
            return Ok(Vec::new());
        };

        let mut outputs = Vec::new();
        while let Some(out) = self.decode_block(&mut frame)? {
            outputs.push(out);
        }
        Ok(outputs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_validates_format_and_initializes_output() {
        let pal_12 = AudioFormat::new(VLC_CODEC_ULEAD_DV_AUDIO_PAL, 48_000, 2, 12);
        let dec = UleadDvAudioDecoder::open(&pal_12).expect("valid PAL 12-bit format");
        assert!(dec.is_pal());
        assert!(dec.is_12bit());
        assert_eq!(dec.block_size(), ULEAD_DV_PAL_BLOCK_SIZE);
        assert_eq!(dec.fmt_out().codec, VLC_CODEC_S16N);
        assert_eq!(dec.fmt_out().rate, 48_000);
        assert_eq!(dec.fmt_out().channels, 2);
        assert_eq!(dec.fmt_out().bits_per_sample, 16);
        assert_eq!(dec.fmt_out().physical_channels, AOUT_CHANS_STEREO);
        assert_eq!(dec.shuffle_table()[0], 8);

        let ntsc_16 = AudioFormat::new(VLC_CODEC_ULEAD_DV_AUDIO_NTSC, 48_000, 2, 16);
        let dec_ntsc = UleadDvAudioDecoder::open(&ntsc_16).expect("valid NTSC 16-bit format");
        assert!(!dec_ntsc.is_pal());
        assert!(!dec_ntsc.is_12bit());
        assert_eq!(dec_ntsc.block_size(), ULEAD_DV_NTSC_BLOCK_SIZE);

        let bad_codec = AudioFormat::new(VLC_CODEC_S16N, 48_000, 2, 16);
        assert!(UleadDvAudioDecoder::open(&bad_codec).is_err());

        let bad_bps = AudioFormat::new(VLC_CODEC_ULEAD_DV_AUDIO_PAL, 48_000, 2, 8);
        assert!(UleadDvAudioDecoder::open(&bad_bps).is_err());

        let bad_ch = AudioFormat::new(VLC_CODEC_ULEAD_DV_AUDIO_PAL, 48_000, 1, 16);
        assert!(UleadDvAudioDecoder::open(&bad_ch).is_err());

        let bad_rate = AudioFormat::new(VLC_CODEC_ULEAD_DV_AUDIO_PAL, 0, 2, 16);
        assert!(UleadDvAudioDecoder::open(&bad_rate).is_err());
    }

    #[test]
    fn dv_audio_12to16_decodes_positive_and_negative_ranges() {
        assert_eq!(dv_audio_12to16(0x000), 0x0000);
        assert_eq!(dv_audio_12to16(0x1ff), 0x01ff);
        assert_eq!(dv_audio_12to16(0x200), 0x0200);
        assert_eq!(dv_audio_12to16(0x7ff), 0x7fc0);
        assert_eq!(dv_audio_12to16(0x800) as i16, -32705);
        assert_eq!(dv_audio_12to16(0xdff) as i16, -513);
        assert_eq!(dv_audio_12to16(0xfff) as i16, -1);
    }

    #[test]
    fn dv_get_audio_sample_count_matches_rawdv_table() {
        assert!(dv_get_audio_sample_count(&[0, 0, 0], false).is_err());

        assert_eq!(
            dv_get_audio_sample_count(&[0x45, 0, 0, 0x00], false).unwrap(),
            1580 + 5
        );
        assert_eq!(
            dv_get_audio_sample_count(&[0x05, 0, 0, 0x00], true).unwrap(),
            1896 + 5
        );
        assert_eq!(
            dv_get_audio_sample_count(&[0x02, 0, 0, 0x08], false).unwrap(),
            1452 + 2
        );
        assert_eq!(
            dv_get_audio_sample_count(&[0x02, 0, 0, 0x08], true).unwrap(),
            1742 + 2
        );
        assert_eq!(
            dv_get_audio_sample_count(&[0x01, 0, 0, 0x10], false).unwrap(),
            1053 + 1
        );
        assert_eq!(
            dv_get_audio_sample_count(&[0x01, 0, 0, 0x10], true).unwrap(),
            1264 + 1
        );
    }

    #[test]
    fn decode_waits_for_pts_handles_flags_and_advances_timestamps() {
        let fmt = AudioFormat::new(VLC_CODEC_ULEAD_DV_AUDIO_NTSC, 48_000, 2, 16);
        let mut dec = UleadDvAudioDecoder::open(&fmt).unwrap();

        // Drain returns empty without error.
        assert!(dec.decode_audio(None).unwrap().is_empty());

        // Block without PTS is dropped while awaiting first PTS.
        let mut no_pts = VlcFrame::new(vec![0u8; ULEAD_DV_NTSC_BLOCK_SIZE]);
        assert!(dec.decode_block(&mut no_pts).unwrap().is_none());
        assert_eq!(dec.end_date(), VLC_TICK_INVALID);

        // Valid PTS sets end_date and decodes stereo 16-bit big-endian samples.
        let mut raw = vec![0u8; ULEAD_DV_NTSC_BLOCK_SIZE];
        raw[ULEAD_DV_AUDIO_HEADER_OFFSET] = 20; // 1580 + 20 = 1600 samples at 48 kHz -> 33_333.333 us
        raw[ULEAD_DV_AUDIO_HEADER_OFFSET + 3] = 0x00;
        let off0 = usize::from(dec.shuffle_table()[0]);
        raw[off0..off0 + 2].copy_from_slice(&0x1234i16.to_be_bytes());
        raw[off0 + ULEAD_DV_NTSC_CHANNEL_OFFSET..off0 + ULEAD_DV_NTSC_CHANNEL_OFFSET + 2]
            .copy_from_slice(&(-0x2345i16).to_be_bytes());

        let mut frame = VlcFrame::new(raw);
        frame.pts = VLC_TICK_0 + 100_000;
        let out = dec.decode_block(&mut frame).unwrap().expect("decoded frame");
        assert_eq!(out.pts, VLC_TICK_0 + 100_000);
        assert_eq!(out.nb_samples, 1600);
        assert_eq!(out.length, 33_333);
        assert_eq!(out.data.len(), 1600 * 4);
        assert_eq!(&out.data[0..2], &0x1234i16.to_ne_bytes());
        assert_eq!(&out.data[2..4], &(-0x2345i16).to_ne_bytes());
        assert_eq!(frame.pts, VLC_TICK_INVALID);
        assert!(frame.data.is_empty());

        // Corrupted block flushes end_date and returns None.
        let mut corrupt = VlcFrame::new(vec![0u8; ULEAD_DV_NTSC_BLOCK_SIZE]);
        corrupt.pts = VLC_TICK_0 + 200_000;
        corrupt.flags = BLOCK_FLAG_CORRUPTED;
        assert!(dec.decode_block(&mut corrupt).unwrap().is_none());
        assert_eq!(dec.end_date(), VLC_TICK_INVALID);

        // Discontinuity flushes prior date, then accepts new PTS on the same block.
        let mut disc = VlcFrame::new(vec![0u8; ULEAD_DV_NTSC_BLOCK_SIZE]);
        disc.pts = VLC_TICK_0 + 500_000;
        disc.flags = BLOCK_FLAG_DISCONTINUITY;
        let out_disc = dec.decode_block(&mut disc).unwrap().expect("resynced frame");
        assert_eq!(out_disc.pts, VLC_TICK_0 + 500_000);
    }

    #[test]
    fn decode_audio_processes_12bit_pal_multi_block_frame() {
        let fmt = AudioFormat::new(VLC_CODEC_ULEAD_DV_AUDIO_PAL, 48_000, 2, 12);
        let mut dec = UleadDvAudioDecoder::open(&fmt).unwrap();

        let mut two_blocks = vec![0u8; ULEAD_DV_PAL_BLOCK_SIZE * 2];
        // Configure both PAL blocks to 1920 samples (1896 + 24) at 48 kHz = 40_000 us each.
        for blk in 0..2 {
            let base = blk * ULEAD_DV_PAL_BLOCK_SIZE;
            two_blocks[base + ULEAD_DV_AUDIO_HEADER_OFFSET] = 24;
            two_blocks[base + ULEAD_DV_AUDIO_HEADER_OFFSET + 3] = 0x00;

            let off0 = base + usize::from(dec.shuffle_table()[0]);
            // Encode left = 0x200 (decodes to 512), right = 0xfff (decodes to -1).
            two_blocks[off0] = 0x20;
            two_blocks[off0 + 1] = 0xff;
            two_blocks[off0 + 2] = 0x0f;
        }

        let mut frame = VlcFrame::new(two_blocks);
        frame.pts = VLC_TICK_0 + 1_000;
        let outputs = dec.decode_audio(Some(frame)).unwrap();
        assert_eq!(outputs.len(), 2);

        assert_eq!(outputs[0].pts, VLC_TICK_0 + 1_000);
        assert_eq!(outputs[0].length, 40_000);
        assert_eq!(outputs[0].nb_samples, 1920);
        assert_eq!(&outputs[0].data[0..2], &512i16.to_ne_bytes());
        assert_eq!(&outputs[0].data[2..4], &(-1i16).to_ne_bytes());

        assert_eq!(outputs[1].pts, VLC_TICK_0 + 41_000);
        assert_eq!(outputs[1].length, 40_000);
        assert_eq!(outputs[1].nb_samples, 1920);
        assert_eq!(&outputs[1].data[0..2], &512i16.to_ne_bytes());
        assert_eq!(&outputs[1].data[2..4], &(-1i16).to_ne_bytes());
    }
}
