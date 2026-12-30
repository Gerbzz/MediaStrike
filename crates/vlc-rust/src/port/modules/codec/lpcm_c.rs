//! Pure-Rust port of `videolan/vlc` `modules/codec/lpcm.c`.
//!
//! Upstream source: `videolan/vlc` — `modules/codec/lpcm.c` (~1265 LOC).
//! Upstream license: GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`).
//!
//! Linear PCM audio decoder, packetizer, and DVD LPCM encoder supporting:
//! - DVD-Video LPCM (`VLC_CODEC_DVD_LPCM` / `lpcm`)
//! - DVD-Audio AOB LPCM (`VLC_CODEC_DVDA_LPCM` / `apcm`)
//! - Blu-ray BD LPCM (`VLC_CODEC_BD_LPCM` / `bpcm`)
//! - WiDi LPCM (`VLC_CODEC_WIDI_LPCM` / `wpcm`)

use crate::prelude::*;

/// FourCC for DVD-Video LPCM (`lpcm`).
pub const VLC_CODEC_DVD_LPCM: VlcFourcc = VlcFourcc::from_bytes(*b"lpcm");
/// FourCC for DVD-Audio LPCM (`apcm`).
pub const VLC_CODEC_DVDA_LPCM: VlcFourcc = VlcFourcc::from_bytes(*b"apcm");
/// FourCC for Blu-ray LPCM (`bpcm`).
pub const VLC_CODEC_BD_LPCM: VlcFourcc = VlcFourcc::from_bytes(*b"bpcm");
/// FourCC for WiDi LPCM (`wpcm`).
pub const VLC_CODEC_WIDI_LPCM: VlcFourcc = VlcFourcc::from_bytes(*b"wpcm");

/// FourCC for unsigned 8-bit PCM (`u8  `).
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
/// FourCC for signed 16-bit little-endian PCM (`s16l`).
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
/// FourCC for signed 16-bit big-endian PCM (`s16b`).
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
/// FourCC for signed 32-bit little-endian PCM (`s32l`).
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
/// FourCC for signed 32-bit big-endian PCM (`s32b`).
pub const VLC_CODEC_S32B: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");
/// FourCC for 32-bit float little-endian PCM (`f32l`).
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
/// FourCC for 32-bit float big-endian PCM (`f32b`).
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
/// FourCC for 64-bit float little-endian PCM (`f64l`).
pub const VLC_CODEC_F64L: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
/// FourCC for 64-bit float big-endian PCM (`f64b`).
pub const VLC_CODEC_F64B: VlcFourcc = VlcFourcc::from_bytes(*b"f64b");

/// Native-endian signed 16-bit PCM FourCC (`VLC_CODEC_S16N`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16B;
/// Native-endian signed 16-bit PCM FourCC (`VLC_CODEC_S16N`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;

/// Native-endian signed 32-bit PCM FourCC (`VLC_CODEC_S32N`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32B;
/// Native-endian signed 32-bit PCM FourCC (`VLC_CODEC_S32N`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32L;

/// Native-endian 32-bit float PCM FourCC (`VLC_CODEC_FL32`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32B;
/// Native-endian 32-bit float PCM FourCC (`VLC_CODEC_FL32`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;

/// Native-endian 64-bit float PCM FourCC (`VLC_CODEC_FL64`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64B;
/// Native-endian 64-bit float PCM FourCC (`VLC_CODEC_FL64`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64L;

/// Frame flag indicating discontinuity (`VLC_FRAME_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
/// Frame flag indicating corruption / data loss (`VLC_FRAME_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// DVD-Video LPCM header length in bytes.
pub const LPCM_VOB_HEADER_LEN: usize = 6;
/// DVD-Audio AOB LPCM header length in bytes.
pub const LPCM_AOB_HEADER_LEN: usize = 11;
/// Blu-ray BD LPCM header length in bytes.
pub const LPCM_BD_HEADER_LEN: usize = 4;
/// WiDi LPCM header length in bytes.
pub const LPCM_WIDI_HEADER_LEN: usize = 4;

/// Maximum number of mapped audio channels (`AOUT_CHAN_MAX`).
pub const AOUT_CHAN_MAX: usize = 15;

/// Audio channel bitmask type (`vlc_channel_mask`).
pub type VlcChannelMask = u16;

pub const AOUT_CHAN_FRONT_CENTER: VlcChannelMask = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: VlcChannelMask = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: VlcChannelMask = 1 << 2;
pub const AOUT_CHAN_FRONT_LEFT_CENTER: VlcChannelMask = 1 << 3;
pub const AOUT_CHAN_REARCENTER: VlcChannelMask = 1 << 4;
pub const AOUT_CHAN_REARLEFT: VlcChannelMask = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: VlcChannelMask = 1 << 6;
pub const AOUT_CHAN_FRONT_RIGHT_CENTER: VlcChannelMask = 1 << 7;
pub const AOUT_CHAN_SIDE_LEFT: VlcChannelMask = 1 << 8;
pub const AOUT_CHAN_SIDE_RIGHT: VlcChannelMask = 1 << 9;
pub const AOUT_CHAN_TOP_CENTER: VlcChannelMask = 1 << 10;
pub const AOUT_CHAN_TOP_FRONT_CENTER: VlcChannelMask = 1 << 11;
pub const AOUT_CHAN_FRONT_LFE_LEFT: VlcChannelMask = 1 << 12;
pub const AOUT_CHAN_TOP_FRONT_LEFT: VlcChannelMask = 1 << 13;
pub const AOUT_CHAN_TOP_FRONT_RIGHT: VlcChannelMask = 1 << 14;

pub const AOUT_CHAN_LEFT: VlcChannelMask = AOUT_CHAN_FRONT_LEFT;
pub const AOUT_CHAN_RIGHT: VlcChannelMask = AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHAN_CENTER: VlcChannelMask = AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHAN_MIDDLELEFT: VlcChannelMask = AOUT_CHAN_SIDE_LEFT;
pub const AOUT_CHAN_MIDDLERIGHT: VlcChannelMask = AOUT_CHAN_SIDE_RIGHT;
pub const AOUT_CHAN_LFE: VlcChannelMask = AOUT_CHAN_FRONT_LFE_LEFT;

pub const AOUT_CHANS_MONO: VlcChannelMask = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_FRONT: VlcChannelMask = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_MIDDLE: VlcChannelMask = AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
pub const AOUT_CHANS_REAR: VlcChannelMask = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_CENTER: VlcChannelMask = AOUT_CHAN_CENTER | AOUT_CHAN_REARCENTER;

pub const AOUT_CHANS_STEREO: VlcChannelMask = AOUT_CHANS_2_0;
pub const AOUT_CHANS_2_0: VlcChannelMask = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_3_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_3_0_BACK: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_4_0_BACK: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_CENTER;
pub const AOUT_CHANS_4_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_5_0: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1: VlcChannelMask = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_6_0: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_7_0: VlcChannelMask = AOUT_CHANS_6_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_7_1: VlcChannelMask = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;

/// Standard WG4 internal VLC channel order (`pi_vlc_chan_order_wg4`), terminated by `0` in C.
pub const PI_VLC_CHAN_ORDER_WG4: [u32; AOUT_CHAN_MAX] = [
    AOUT_CHAN_LEFT as u32,
    AOUT_CHAN_RIGHT as u32,
    AOUT_CHAN_MIDDLELEFT as u32,
    AOUT_CHAN_MIDDLERIGHT as u32,
    AOUT_CHAN_REARLEFT as u32,
    AOUT_CHAN_REARRIGHT as u32,
    AOUT_CHAN_REARCENTER as u32,
    AOUT_CHAN_FRONT_LEFT_CENTER as u32,
    AOUT_CHAN_FRONT_RIGHT_CENTER as u32,
    AOUT_CHAN_CENTER as u32,
    AOUT_CHAN_LFE as u32,
    AOUT_CHAN_TOP_CENTER as u32,
    AOUT_CHAN_TOP_FRONT_CENTER as u32,
    AOUT_CHAN_TOP_FRONT_LEFT as u32,
    AOUT_CHAN_TOP_FRONT_RIGHT as u32,
];

/// Supported LPCM stream variants (`enum { LPCM_VOB, LPCM_AOB, LPCM_BD, LPCM_WIDI }`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LpcmType {
    Vob,
    Aob,
    Bd,
    Widi,
}

/// DVD-Audio AOB channel group descriptor (`aob_group_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct AobGroup {
    pub channels: u32,
    pub bits: u32,
    pub position: [u32; 6],
}

/// Drift-free Bresenham timestamp accumulator (`date_t` from `vlc_tick.h` / `mtime.c`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct VlcDate {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl VlcDate {
    /// Initializes a `VlcDate` (`date_Init`).
    pub fn init(&mut self, divider_num: u32, divider_den: u32) {
        self.date = VLC_TICK_INVALID;
        self.divider_num = divider_num;
        self.divider_den = divider_den;
        self.remainder = 0;
    }

    /// Sets the exact timestamp and clears the remainder (`date_Set`).
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    /// Returns the current timestamp (`date_Get`).
    pub fn get(&self) -> VlcTick {
        self.date
    }

    /// Advances the timestamp by `nb_samples` using Bresenham error-free accumulation (`date_Increment`).
    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return VLC_TICK_INVALID;
        }
        let dividend = (nb_samples as i64) * CLOCK_FREQ * (self.divider_den as i64);
        let div = self.divider_num as i64;
        let quot = dividend / div;
        let rem = (dividend % div) as u32;

        self.date += quot;
        self.remainder += rem;

        if self.remainder >= self.divider_num {
            self.date += 1;
            self.remainder -= self.divider_num;
        }

        self.date
    }
}

/// Converts a sample count at `samp_rate` Hz to `VlcTick` (`vlc_tick_from_samples`).
pub const fn vlc_tick_from_samples(samples: i64, samp_rate: u32) -> VlcTick {
    if samp_rate == 0 {
        return 0;
    }
    CLOCK_FREQ * samples / (samp_rate as i64)
}

/// Audio stream format description (`audio_format_t` subset used by `lpcm.c`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub codec: VlcFourcc,
    pub rate: u32,
    pub physical_channels: VlcChannelMask,
    pub bitspersample: u32,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
    pub channels: u8,
    pub bitrate: u32,
}

/// Returns bits per sample for linear PCM formats (`aout_BitsPerSample`).
pub fn aout_bits_per_sample(format: VlcFourcc) -> u32 {
    if format == VLC_CODEC_U8 {
        8
    } else if format == VLC_CODEC_S16L || format == VLC_CODEC_S16B {
        16
    } else if format == VLC_CODEC_S32L
        || format == VLC_CODEC_S32B
        || format == VLC_CODEC_F32L
        || format == VLC_CODEC_F32B
    {
        32
    } else if format == VLC_CODEC_F64L || format == VLC_CODEC_F64B {
        64
    } else {
        0
    }
}

/// Populates derived audio format fields (`aout_FormatPrepare`).
pub fn aout_format_prepare(fmt: &mut AudioFormat) {
    let channels = fmt.physical_channels.count_ones();
    if channels > 0 {
        fmt.channels = channels as u8;
    }
    let bps = aout_bits_per_sample(fmt.format);
    fmt.bitspersample = bps;
    if bps > 0 {
        fmt.bytes_per_frame = (bps / 8) * (fmt.channels as u32);
        fmt.frame_length = 1;
    }
}

/// Computes the channel permutation table from `chans_in` to `chans_out` (`aout_CheckChannelReorder`).
///
/// Passing `None` uses `PI_VLC_CHAN_ORDER_WG4`. Returns the number of channels
/// to reorder, or `0` if no reordering is required.
pub fn aout_check_channel_reorder(
    chans_in: Option<&[u32]>,
    chans_out: Option<&[u32]>,
    mask_in_out: u32,
    table: &mut [u8; AOUT_CHAN_MAX],
) -> u8 {
    let in_order = chans_in.unwrap_or(&PI_VLC_CHAN_ORDER_WG4);
    let out_order = chans_out.unwrap_or(&PI_VLC_CHAN_ORDER_WG4);
    let mut channels: usize = 0;

    for &chan in in_order {
        if chan == 0 {
            break;
        }
        if (mask_in_out & chan) == 0 {
            continue;
        }

        let mut index_out: u8 = 0;
        let mut found = false;
        for &out_chan in out_order {
            if out_chan == 0 {
                break;
            }
            if out_chan == chan {
                found = true;
                break;
            }
            if (mask_in_out & out_chan) != 0 {
                index_out += 1;
            }
        }
        if !found {
            return 0;
        }
        if channels >= AOUT_CHAN_MAX {
            break;
        }
        table[channels] = index_out;
        channels += 1;
    }

    for (i, &mapped) in table.iter().take(channels).enumerate() {
        if mapped as usize != i {
            return channels as u8;
        }
    }
    0
}

/// Reorders interleaved audio samples in place (`aout_ChannelReorder`).
pub fn aout_channel_reorder(
    buf: &mut [u8],
    channels: u8,
    chans_table: &[u8],
    fourcc: VlcFourcc,
) {
    if buf.is_empty() || channels == 0 {
        return;
    }
    let ch = channels as usize;
    let sample_size = (aout_bits_per_sample(fourcc) / 8) as usize;
    if sample_size == 0 || sample_size > 8 || ch > AOUT_CHAN_MAX || chans_table.len() < ch {
        return;
    }

    let frame_bytes = sample_size * ch;
    let frames = buf.len() / frame_bytes;
    let mut tmp = [0u8; AOUT_CHAN_MAX * 8];

    for frame_idx in 0..frames {
        let base = frame_idx * frame_bytes;
        let frame = &mut buf[base..base + frame_bytes];
        for j in 0..ch {
            let dst_idx = chans_table[j] as usize;
            if dst_idx < ch {
                let src_off = j * sample_size;
                let dst_off = dst_idx * sample_size;
                tmp[dst_off..dst_off + sample_size]
                    .copy_from_slice(&frame[src_off..src_off + sample_size]);
            }
        }
        frame.copy_from_slice(&tmp[..frame_bytes]);
    }
}

/// Swaps adjacent byte pairs (equivalent to POSIX `swab`) when converting big-endian
/// 16-bit PCM to/from little-endian hosts.
fn swab_copy(src: &[u8], dst: &mut [u8]) {
    let pairs = src.len().min(dst.len()) / 2;
    for i in 0..pairs {
        dst[2 * i] = src[2 * i + 1];
        dst[2 * i + 1] = src[2 * i];
    }
}

/// LPCM decoder and packetizer state (`decoder_sys_t`).
#[derive(Debug, Clone)]
pub struct LpcmDecoder {
    pub packetizer: bool,
    pub end_date: VlcDate,
    pub header_size: usize,
    pub lpcm_type: LpcmType,
    pub chans_to_reorder: u8,
    pub chan_table: [u8; AOUT_CHAN_MAX],
    pub fmt_in_codec: VlcFourcc,
    pub fmt_out: AudioFormat,
}

impl LpcmDecoder {
    /// Opens an LPCM decoder (`OpenDecoder` -> `OpenCommon(..., false)`).
    pub fn open_decoder(codec: VlcFourcc, out_bits_hint: u32) -> VlcResult<Self> {
        Self::open_common(codec, false, out_bits_hint)
    }

    /// Opens an LPCM packetizer (`OpenPacketizer` -> `OpenCommon(..., true)`).
    pub fn open_packetizer(codec: VlcFourcc) -> VlcResult<Self> {
        Self::open_common(codec, true, 16)
    }

    /// Shared initialization (`OpenCommon`).
    pub fn open_common(
        codec: VlcFourcc,
        packetizer: bool,
        out_bits_hint: u32,
    ) -> VlcResult<Self> {
        let (lpcm_type, header_size) = if codec == VLC_CODEC_DVD_LPCM {
            (LpcmType::Vob, LPCM_VOB_HEADER_LEN)
        } else if codec == VLC_CODEC_DVDA_LPCM {
            (LpcmType::Aob, LPCM_AOB_HEADER_LEN)
        } else if codec == VLC_CODEC_BD_LPCM {
            (LpcmType::Bd, LPCM_BD_HEADER_LEN)
        } else if codec == VLC_CODEC_WIDI_LPCM {
            (LpcmType::Widi, LPCM_WIDI_HEADER_LEN)
        } else {
            return Err(VlcError::Unsupported(format!("unsupported LPCM codec {codec}")));
        };

        let mut fmt_out = AudioFormat::default();
        if packetizer {
            fmt_out.codec = match lpcm_type {
                LpcmType::Vob => VLC_CODEC_DVD_LPCM,
                LpcmType::Aob => VLC_CODEC_DVDA_LPCM,
                LpcmType::Widi => VLC_CODEC_WIDI_LPCM,
                LpcmType::Bd => VLC_CODEC_BD_LPCM,
            };
        } else {
            match out_bits_hint {
                24 | 20 => {
                    fmt_out.codec = VLC_CODEC_S32N;
                    fmt_out.bitspersample = 32;
                }
                _ => {
                    fmt_out.codec = VLC_CODEC_S16N;
                    fmt_out.bitspersample = 16;
                }
            }
        }

        let mut end_date = VlcDate::default();
        end_date.set(VLC_TICK_INVALID);

        Ok(Self {
            packetizer,
            end_date,
            header_size,
            lpcm_type,
            chans_to_reorder: 0,
            chan_table: [0u8; AOUT_CHAN_MAX],
            fmt_in_codec: codec,
            fmt_out,
        })
    }

    /// Resets timestamp tracking (`Flush`).
    pub fn flush(&mut self) {
        self.end_date.set(VLC_TICK_INVALID);
    }

    /// Packetizes or decodes a complete LPCM PES packet (`Packetize`).
    pub fn packetize(&mut self, block: Option<VlcFrame>) -> Option<VlcFrame> {
        let mut block = block?;

        if (block.flags & (BLOCK_FLAG_CORRUPTED | BLOCK_FLAG_DISCONTINUITY)) != 0 {
            self.flush();
            if (block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
                return None;
            }
        }

        if block.pts != VLC_TICK_INVALID && block.pts != self.end_date.get() {
            self.end_date.set(block.pts);
        }

        if self.end_date.get() == VLC_TICK_INVALID {
            return None;
        }

        if block.data.len() <= self.header_size {
            return None;
        }

        let mut rate: u32 = 0;
        let mut channels: u32 = 0;
        let mut bits: u32 = 0;
        let mut original_channels: VlcChannelMask = 0;
        let mut channels_padding: u32 = 0;
        let mut padding: usize = 0;
        let mut aob_group = [AobGroup::default(); 2];

        let parsed = match self.lpcm_type {
            LpcmType::Vob => vob_header(
                &mut rate,
                &mut channels,
                &mut original_channels,
                &mut bits,
                &block.data,
            ),
            LpcmType::Aob => aob_header(
                &mut rate,
                &mut channels,
                &mut original_channels,
                &mut bits,
                &mut padding,
                &mut aob_group,
                &block.data,
            ),
            LpcmType::Bd => bd_header(
                &mut self.chans_to_reorder,
                &mut self.chan_table,
                &mut rate,
                &mut channels,
                &mut channels_padding,
                &mut original_channels,
                &mut bits,
                &block.data,
            ),
            LpcmType::Widi => widi_header(
                &mut rate,
                &mut channels,
                &mut original_channels,
                &mut bits,
                &block.data,
            ),
        };

        if parsed.is_err() || block.data.len() <= self.header_size + padding {
            return None;
        }

        if self.fmt_out.rate != rate {
            self.end_date.init(rate, 1);
            self.end_date.set(block.pts);
        }
        self.fmt_out.rate = rate;
        self.fmt_out.channels = channels as u8;
        self.fmt_out.physical_channels = original_channels;

        let payload_len = block.data.len() - self.header_size - padding;
        let frame_length: usize = if self.lpcm_type == LpcmType::Aob {
            let denom = ((aob_group[0].bits / 8) * aob_group[0].channels)
                + ((aob_group[1].bits / 8) * aob_group[1].channels);
            if denom == 0 {
                return None;
            }
            payload_len / (denom as usize)
        } else {
            let denom = ((channels + channels_padding) as usize) * (bits as usize);
            if denom == 0 {
                return None;
            }
            (payload_len / (channels + channels_padding) as usize) * 8 / (bits as usize)
        };

        if self.packetizer {
            let pts = self.end_date.get();
            block.pts = pts;
            block.dts = pts;
            block.length = self.end_date.increment(frame_length as u32) - pts;
            Some(block)
        } else {
            if bits == 16 {
                self.fmt_out.format = VLC_CODEC_S16N;
                self.fmt_out.codec = VLC_CODEC_S16N;
                self.fmt_out.bitspersample = 16;
            } else {
                self.fmt_out.format = VLC_CODEC_S32N;
                self.fmt_out.codec = VLC_CODEC_S32N;
                self.fmt_out.bitspersample = 32;
            }
            aout_format_prepare(&mut self.fmt_out);

            let out_bytes = frame_length
                * (self.fmt_out.channels as usize)
                * ((self.fmt_out.bitspersample / 8) as usize);
            let mut aout_buffer = VlcFrame::new(vec![0u8; out_bytes]);
            aout_buffer.nb_samples = frame_length as u32;
            aout_buffer.pts = self.end_date.get();
            aout_buffer.length =
                self.end_date.increment(frame_length as u32) - aout_buffer.pts;

            let payload = &block.data[self.header_size + padding..];
            match self.lpcm_type {
                LpcmType::Widi | LpcmType::Vob => {
                    vob_extract(&mut aout_buffer.data, payload, bits);
                }
                LpcmType::Aob => {
                    aob_extract(&mut aout_buffer.data, payload, bits, &aob_group);
                }
                LpcmType::Bd => {
                    bd_extract(
                        &mut aout_buffer.data,
                        payload,
                        frame_length,
                        channels,
                        channels_padding,
                        bits,
                    );
                }
            }

            if self.chans_to_reorder != 0 {
                aout_channel_reorder(
                    &mut aout_buffer.data,
                    self.chans_to_reorder,
                    &self.chan_table,
                    self.fmt_out.codec,
                );
            }

            Some(aout_buffer)
        }
    }

    /// Decodes a single LPCM frame (`DecodeFrame`).
    pub fn decode_frame(&mut self, block: Option<VlcFrame>) -> VlcResult<Option<VlcFrame>> {
        Ok(self.packetize(block))
    }
}

/// DVD LPCM audio encoder (`encoder_sys_t` under `ENABLE_SOUT`).
#[derive(Debug, Clone)]
pub struct LpcmEncoder {
    pub channels: usize,
    pub rate: u32,
    pub frame_samples: usize,
    pub buffer: Vec<u8>,
    pub buffer_used: usize,
    pub frame_num: u32,
    pub out_bitrate: u32,
}

impl LpcmEncoder {
    /// Constructs a DVD LPCM encoder (`OpenEncoder`).
    pub fn open(out_codec: VlcFourcc, in_rate: u32, in_channels: u8) -> VlcResult<Self> {
        if out_codec != VLC_CODEC_DVD_LPCM {
            return Err(VlcError::Unsupported(format!(
                "LPCM encoder supports only DVD LPCM, got {out_codec}"
            )));
        }

        if !matches!(in_rate, 48000 | 96000 | 44100 | 32000) {
            return Err(VlcError::InvalidArg(
                "DVD LPCM supports only sample rates of 48, 96, 44.1 or 32 kHz".to_string(),
            ));
        }

        if in_channels == 0 || in_channels > 8 {
            return Err(VlcError::InvalidArg(
                "DVD LPCM supports between 1 and 8 channels".to_string(),
            ));
        }

        // In DVD LPCM, a frame is always 150 PTS ticks (90 kHz clock).
        let frame_samples = (in_rate as usize) * 150 / 90000;
        let channels = in_channels as usize;
        let buffer = vec![0u8; frame_samples * channels * 16];
        let out_bitrate = (channels as u32)
            * in_rate
            * 16
            * ((frame_samples + LPCM_VOB_HEADER_LEN) as u32)
            / (frame_samples as u32);

        Ok(Self {
            channels,
            rate: in_rate,
            frame_samples,
            buffer,
            buffer_used: 0,
            frame_num: 0,
            out_bitrate,
        })
    }

    /// Encodes zero or more DVD LPCM packets from 16-bit native PCM input (`EncodeFrames`).
    pub fn encode_frames(&mut self, aout_buf: &VlcFrame) -> VlcResult<Vec<VlcFrame>> {
        if aout_buf.data.is_empty() {
            return Ok(Vec::new());
        }

        let nb_samples = aout_buf.nb_samples as usize;
        let total_samples = self.buffer_used + nb_samples;
        let num_frames = total_samples / self.frame_samples;
        let leftover_samples = total_samples % self.frame_samples;
        let frame_size = self.frame_samples * self.channels * 2 + LPCM_VOB_HEADER_LEN;
        let start_offset = -(self.buffer_used as i64);

        let freq_code: u8 = match self.rate {
            48000 => 0,
            96000 => 1,
            44100 => 2,
            32000 => 3,
            _ => {
                return Err(VlcError::InvalidArg(format!(
                    "unexpected sample rate {}",
                    self.rate
                )));
            }
        };

        let mut out_frames = Vec::with_capacity(num_frames);
        let mut bytes_consumed: usize = 0;

        for i in 0..num_frames {
            let mut frame_data = vec![0u8; frame_size];
            frame_data[0] = 1; // one frame in packet
            frame_data[1] = 0;
            frame_data[2] = 0; // no first access unit
            frame_data[3] = ((self.frame_num.wrapping_add(i as u32)) & 0x1f) as u8; // no emphasis, no mute
            frame_data[4] = (freq_code << 4) | ((self.channels - 1) as u8);
            frame_data[5] = 0x80; // neutral dynamic range

            let consume_samples = self.frame_samples - self.buffer_used;
            let kept_bytes = self.buffer_used * self.channels * 2;
            let consume_bytes = consume_samples * self.channels * 2;

            if bytes_consumed + consume_bytes > aout_buf.data.len() {
                return Err(VlcError::InvalidArg(
                    "input PCM buffer smaller than declared nb_samples".to_string(),
                ));
            }

            if cfg!(target_endian = "big") {
                frame_data[6..6 + kept_bytes].copy_from_slice(&self.buffer[..kept_bytes]);
                frame_data[6 + kept_bytes..6 + kept_bytes + consume_bytes]
                    .copy_from_slice(&aout_buf.data[bytes_consumed..bytes_consumed + consume_bytes]);
            } else {
                swab_copy(&self.buffer[..kept_bytes], &mut frame_data[6..6 + kept_bytes]);
                swab_copy(
                    &aout_buf.data[bytes_consumed..bytes_consumed + consume_bytes],
                    &mut frame_data[6 + kept_bytes..6 + kept_bytes + consume_bytes],
                );
            }

            self.frame_num = self.frame_num.wrapping_add(1);
            self.buffer_used = 0;
            bytes_consumed += consume_bytes;

            let this_pts = aout_buf.pts
                + vlc_tick_from_samples(
                    (i as i64) * (self.frame_samples as i64) + start_offset,
                    self.rate,
                );
            let next_pts = aout_buf.pts
                + vlc_tick_from_samples(
                    ((i + 1) as i64) * (self.frame_samples as i64) + start_offset,
                    self.rate,
                );

            let mut block = VlcFrame::new(frame_data);
            block.pts = this_pts;
            block.dts = this_pts;
            block.length = next_pts - this_pts;
            out_frames.push(block);
        }

        let leftover_bytes = leftover_samples * self.channels * 2;
        if leftover_bytes > 0 {
            if bytes_consumed + leftover_bytes > aout_buf.data.len() {
                return Err(VlcError::InvalidArg(
                    "input PCM buffer smaller than declared nb_samples".to_string(),
                ));
            }
            if leftover_bytes > self.buffer.len() {
                self.buffer.resize(leftover_bytes, 0);
            }
            self.buffer[..leftover_bytes]
                .copy_from_slice(&aout_buf.data[bytes_consumed..bytes_consumed + leftover_bytes]);
        }
        self.buffer_used = leftover_samples;

        Ok(out_frames)
    }
}

/// Parses a 6-byte DVD-Video LPCM header (`VobHeader`).
pub fn vob_header(
    rate: &mut u32,
    channels: &mut u32,
    original_channels: &mut VlcChannelMask,
    bits: &mut u32,
    header: &[u8],
) -> VlcResult<()> {
    if header.len() < LPCM_VOB_HEADER_LEN {
        return Err(VlcError::InvalidArg("VOB LPCM header too short".to_string()));
    }
    let h = header[4];

    *rate = match (h >> 4) & 0x3 {
        0 => 48000,
        1 => 96000,
        2 => 44100,
        _ => 32000,
    };

    let ch = ((h & 0x7) + 1) as usize;
    *channels = ch as u32;

    const LPCM_CHANS_MAP: [VlcChannelMask; 9] = [
        0,
        AOUT_CHANS_MONO,
        AOUT_CHANS_2_0,
        AOUT_CHANS_3_0,
        AOUT_CHANS_4_0,
        AOUT_CHANS_5_0,
        AOUT_CHANS_5_1,
        AOUT_CHANS_7_0,
        AOUT_CHANS_7_1,
    ];
    *original_channels = LPCM_CHANS_MAP[ch];

    *bits = match (h >> 6) & 0x3 {
        2 => 24,
        1 => 20,
        _ => 16,
    };

    // Check frame sync (neutral dynamic range byte 0x80).
    if header[5] != 0x80 {
        return Err(VlcError::Generic("invalid VOB LPCM sync byte".to_string()));
    }
    Ok(())
}

const AOB_GROUP1: [[VlcChannelMask; 6]; 21] = [
    [AOUT_CHAN_CENTER, 0, 0, 0, 0, 0],
    [AOUT_CHAN_LEFT, AOUT_CHAN_RIGHT, 0, 0, 0, 0],
    [AOUT_CHAN_LEFT, AOUT_CHAN_RIGHT, 0, 0, 0, 0],
    [AOUT_CHAN_LEFT, AOUT_CHAN_RIGHT, 0, 0, 0, 0],
    [AOUT_CHAN_LEFT, AOUT_CHAN_RIGHT, 0, 0, 0, 0],
    [AOUT_CHAN_LEFT, AOUT_CHAN_RIGHT, 0, 0, 0, 0],
    [AOUT_CHAN_LEFT, AOUT_CHAN_RIGHT, 0, 0, 0, 0],
    [AOUT_CHAN_LEFT, AOUT_CHAN_RIGHT, 0, 0, 0, 0],
    [AOUT_CHAN_LEFT, AOUT_CHAN_RIGHT, 0, 0, 0, 0],
    [AOUT_CHAN_LEFT, AOUT_CHAN_RIGHT, 0, 0, 0, 0],
    [AOUT_CHAN_LEFT, AOUT_CHAN_RIGHT, 0, 0, 0, 0],
    [AOUT_CHAN_LEFT, AOUT_CHAN_RIGHT, 0, 0, 0, 0],
    [AOUT_CHAN_LEFT, AOUT_CHAN_RIGHT, 0, 0, 0, 0],
    [AOUT_CHAN_LEFT, AOUT_CHAN_RIGHT, AOUT_CHAN_CENTER, 0, 0, 0],
    [AOUT_CHAN_LEFT, AOUT_CHAN_RIGHT, AOUT_CHAN_CENTER, 0, 0, 0],
    [AOUT_CHAN_LEFT, AOUT_CHAN_RIGHT, AOUT_CHAN_CENTER, 0, 0, 0],
    [AOUT_CHAN_LEFT, AOUT_CHAN_RIGHT, AOUT_CHAN_CENTER, 0, 0, 0],
    [AOUT_CHAN_LEFT, AOUT_CHAN_RIGHT, AOUT_CHAN_CENTER, 0, 0, 0],
    [AOUT_CHAN_LEFT, AOUT_CHAN_RIGHT, AOUT_CHAN_REARLEFT, AOUT_CHAN_REARRIGHT, 0, 0],
    [AOUT_CHAN_LEFT, AOUT_CHAN_RIGHT, AOUT_CHAN_REARLEFT, AOUT_CHAN_REARRIGHT, 0, 0],
    [AOUT_CHAN_LEFT, AOUT_CHAN_RIGHT, AOUT_CHAN_REARLEFT, AOUT_CHAN_REARRIGHT, 0, 0],
];

const AOB_GROUP2: [[VlcChannelMask; 6]; 21] = [
    [0; 6],
    [0; 6],
    [AOUT_CHAN_REARCENTER, 0, 0, 0, 0, 0],
    [AOUT_CHAN_REARLEFT, AOUT_CHAN_REARRIGHT, 0, 0, 0, 0],
    [AOUT_CHAN_LFE, 0, 0, 0, 0, 0],
    [AOUT_CHAN_LFE, AOUT_CHAN_REARCENTER, 0, 0, 0, 0],
    [AOUT_CHAN_LFE, AOUT_CHAN_REARLEFT, AOUT_CHAN_REARRIGHT, 0, 0, 0],
    [AOUT_CHAN_CENTER, 0, 0, 0, 0, 0],
    [AOUT_CHAN_CENTER, AOUT_CHAN_REARCENTER, 0, 0, 0, 0],
    [AOUT_CHAN_CENTER, AOUT_CHAN_REARLEFT, AOUT_CHAN_REARRIGHT, 0, 0, 0],
    [AOUT_CHAN_CENTER, AOUT_CHAN_LFE, 0, 0, 0, 0],
    [AOUT_CHAN_CENTER, AOUT_CHAN_LFE, AOUT_CHAN_REARCENTER, 0, 0, 0],
    [AOUT_CHAN_CENTER, AOUT_CHAN_LFE, AOUT_CHAN_REARLEFT, AOUT_CHAN_REARRIGHT, 0, 0],
    [AOUT_CHAN_REARCENTER, 0, 0, 0, 0, 0],
    [AOUT_CHAN_REARLEFT, AOUT_CHAN_REARRIGHT, 0, 0, 0, 0],
    [AOUT_CHAN_LFE, 0, 0, 0, 0, 0],
    [AOUT_CHAN_LFE, AOUT_CHAN_REARCENTER, 0, 0, 0, 0],
    [AOUT_CHAN_LFE, AOUT_CHAN_REARLEFT, AOUT_CHAN_REARRIGHT, 0, 0, 0],
    [AOUT_CHAN_LFE, 0, 0, 0, 0, 0],
    [AOUT_CHAN_CENTER, 0, 0, 0, 0, 0],
    [AOUT_CHAN_CENTER, AOUT_CHAN_LFE, 0, 0, 0, 0],
];

/// Parses an 11-byte DVD-Audio AOB LPCM header (`AobHeader`).
pub fn aob_header(
    rate: &mut u32,
    channels: &mut u32,
    layout: &mut VlcChannelMask,
    bits: &mut u32,
    padding: &mut usize,
    g: &mut [AobGroup; 2],
    header: &[u8],
) -> VlcResult<()> {
    if header.len() < LPCM_AOB_HEADER_LEN {
        return Err(VlcError::InvalidArg("AOB LPCM header too short".to_string()));
    }
    let header_size = u16::from_be_bytes([header[1], header[2]]) as usize;
    if header_size + 3 < LPCM_AOB_HEADER_LEN {
        return Err(VlcError::Generic("invalid AOB header size".to_string()));
    }

    *padding = 3 + header_size - LPCM_AOB_HEADER_LEN;

    let index_size_g1 = (header[6] >> 4) as u32;
    let index_size_g2 = (header[6] & 0x0f) as u32;
    let index_rate_g1 = (header[7] >> 4) as u32;
    let index_rate_g2 = (header[7] & 0x0f) as u32;
    let assignment = header[9] as usize;

    if index_size_g1 > 0x02 || (index_size_g2 != 0x0f && index_size_g2 > 0x02) {
        return Err(VlcError::Generic("invalid AOB sample size index".to_string()));
    }
    if (index_rate_g1 & 0x07) > 0x02
        || (index_rate_g2 != 0x0f && (index_rate_g1 & 0x07) > 0x02)
    {
        return Err(VlcError::Generic("invalid AOB sample rate index".to_string()));
    }
    if assignment > 20 {
        return Err(VlcError::Generic("invalid AOB channel assignment".to_string()));
    }

    g[0].bits = 16 + 4 * index_size_g1;
    g[1].bits = if index_size_g2 != 0x0f {
        16 + 4 * index_size_g2
    } else {
        0
    };

    if g[1].bits != 0 && index_rate_g1 != index_rate_g2 {
        return Err(VlcError::Generic(
            "mismatched AOB group sample rates".to_string(),
        ));
    }

    if g[0].bits != 0 {
        *bits = if g[0].bits > 16 || g[1].bits > 16 {
            32
        } else {
            16
        };
    } else {
        return Err(VlcError::Generic("empty AOB group 0".to_string()));
    }

    *rate = if (index_rate_g1 & 0x08) != 0 {
        44100 << (index_rate_g1 & 0x07)
    } else {
        48000 << (index_rate_g1 & 0x07)
    };

    let mut channels1: u32 = 0;
    let mut layout1: VlcChannelMask = 0;
    for &ch_mask in &AOB_GROUP1[assignment] {
        if ch_mask == 0 {
            break;
        }
        channels1 += 1;
        layout1 |= ch_mask;
    }

    let mut channels2: u32 = 0;
    let mut layout2: VlcChannelMask = 0;
    if index_size_g2 != 0x0f && index_rate_g2 != 0x0f {
        for &ch_mask in &AOB_GROUP2[assignment] {
            if ch_mask == 0 {
                break;
            }
            channels2 += 1;
            layout2 |= ch_mask;
        }
        debug_assert_eq!(layout1 & layout2, 0);
    }

    *channels = channels1 + if g[1].bits != 0 { channels2 } else { 0 };
    *layout = layout1 | if g[1].bits != 0 { layout2 } else { 0 };

    for i in 0..2 {
        let aob = if i == 0 {
            &AOB_GROUP1[assignment]
        } else {
            &AOB_GROUP2[assignment]
        };
        g[i].channels = if i == 0 { channels1 } else { channels2 };

        if g[i].bits == 0 {
            continue;
        }
        for j in 0..(g[i].channels as usize) {
            g[i].position[j] = 0;
            for &wg4_ch in &PI_VLC_CHAN_ORDER_WG4 {
                let channel = wg4_ch as VlcChannelMask;
                if channel == aob[j] {
                    break;
                }
                if (*layout & channel) != 0 {
                    g[i].position[j] += 1;
                }
            }
        }
    }

    Ok(())
}

const PI_8CHANNELS_IN: [u32; 9] = [
    AOUT_CHAN_LEFT as u32,
    AOUT_CHAN_RIGHT as u32,
    AOUT_CHAN_CENTER as u32,
    AOUT_CHAN_MIDDLELEFT as u32,
    AOUT_CHAN_REARLEFT as u32,
    AOUT_CHAN_REARRIGHT as u32,
    AOUT_CHAN_MIDDLERIGHT as u32,
    AOUT_CHAN_LFE as u32,
    0,
];

const PI_7CHANNELS_IN: [u32; 8] = [
    AOUT_CHAN_LEFT as u32,
    AOUT_CHAN_RIGHT as u32,
    AOUT_CHAN_CENTER as u32,
    AOUT_CHAN_MIDDLELEFT as u32,
    AOUT_CHAN_REARLEFT as u32,
    AOUT_CHAN_REARRIGHT as u32,
    AOUT_CHAN_MIDDLERIGHT as u32,
    0,
];

const PI_6CHANNELS_IN: [u32; 7] = [
    AOUT_CHAN_LEFT as u32,
    AOUT_CHAN_RIGHT as u32,
    AOUT_CHAN_CENTER as u32,
    AOUT_CHAN_REARLEFT as u32,
    AOUT_CHAN_REARRIGHT as u32,
    AOUT_CHAN_LFE as u32,
    0,
];

const PI_5CHANNELS_IN: [u32; 6] = [
    AOUT_CHAN_LEFT as u32,
    AOUT_CHAN_RIGHT as u32,
    AOUT_CHAN_CENTER as u32,
    AOUT_CHAN_MIDDLELEFT as u32,
    AOUT_CHAN_MIDDLERIGHT as u32,
    0,
];

const PI_4CHANNELS_IN: [u32; 5] = [
    AOUT_CHAN_LEFT as u32,
    AOUT_CHAN_RIGHT as u32,
    AOUT_CHAN_REARLEFT as u32,
    AOUT_CHAN_REARRIGHT as u32,
    0,
];

const PI_3CHANNELS_IN: [u32; 4] = [
    AOUT_CHAN_LEFT as u32,
    AOUT_CHAN_RIGHT as u32,
    AOUT_CHAN_CENTER as u32,
    0,
];

/// Parses a 4-byte Blu-ray LPCM header (`BdHeader`).
#[allow(clippy::too_many_arguments)]
pub fn bd_header(
    chans_to_reorder: &mut u8,
    chan_table: &mut [u8; AOUT_CHAN_MAX],
    rate: &mut u32,
    channels: &mut u32,
    channels_padding: &mut u32,
    original_channels: &mut VlcChannelMask,
    bits: &mut u32,
    header: &[u8],
) -> VlcResult<()> {
    if header.len() < LPCM_BD_HEADER_LEN {
        return Err(VlcError::InvalidArg("BD LPCM header too short".to_string()));
    }
    let h = u32::from_be_bytes([header[0], header[1], header[2], header[3]]);

    const BD_CHANS_MAP: [VlcChannelMask; 12] = [
        0,                  // unused
        AOUT_CHANS_MONO,    // 1
        0,                  // unsupported
        AOUT_CHANS_2_0,     // 3
        AOUT_CHANS_3_0,     // 4
        AOUT_CHANS_3_0_BACK,// 5
        AOUT_CHANS_4_0_BACK,// 6
        AOUT_CHANS_4_0,     // 7
        AOUT_CHANS_5_0,     // 8
        AOUT_CHANS_5_1,     // 9
        AOUT_CHANS_7_0,     // 10
        AOUT_CHANS_7_1,     // 11
    ];

    let h_channels = ((h & 0xf000) >> 12) as usize;
    let channels_in: Option<&[u32]> = match h_channels {
        1 | 3 | 5 | 6 => None,
        4 => Some(&PI_3CHANNELS_IN),
        7 => Some(&PI_4CHANNELS_IN),
        8 => Some(&PI_5CHANNELS_IN),
        9 => Some(&PI_6CHANNELS_IN),
        10 => Some(&PI_7CHANNELS_IN),
        11 => Some(&PI_8CHANNELS_IN),
        _ => return Err(VlcError::Generic("unsupported BD channel layout".to_string())),
    };

    *original_channels = BD_CHANS_MAP[h_channels];
    *channels = original_channels.count_ones();
    *channels_padding = *channels & 1;

    *bits = match (h >> 6) & 0x03 {
        1 => 16,
        2 | 3 => 24, // 20-bit samples are stored in 24-bit containers
        _ => return Err(VlcError::Generic("unsupported BD bit depth".to_string())),
    };

    *rate = match (h >> 8) & 0x0f {
        1 => 48000,
        4 => 96000,
        5 => 192000,
        _ => return Err(VlcError::Generic("unsupported BD sample rate".to_string())),
    };

    if let Some(ch_in) = channels_in {
        *chans_to_reorder = aout_check_channel_reorder(
            Some(ch_in),
            None,
            *original_channels as u32,
            chan_table,
        );
    }

    Ok(())
}

/// Parses a 4-byte WiDi LPCM header (`WidiHeader`).
pub fn widi_header(
    rate: &mut u32,
    channels: &mut u32,
    original_channels: &mut VlcChannelMask,
    bits: &mut u32,
    header: &[u8],
) -> VlcResult<()> {
    if header.len() < LPCM_WIDI_HEADER_LEN {
        return Err(VlcError::InvalidArg("WiDi LPCM header too short".to_string()));
    }
    if header[0] != 0xa0 || header[1] != 0x06 {
        return Err(VlcError::Generic("invalid WiDi LPCM magic".to_string()));
    }

    *rate = match (header[3] & 0x38) >> 3 {
        0x01 => 44100,
        0x02 => 48000,
        _ => return Err(VlcError::Generic("unsupported WiDi sample rate".to_string())),
    };

    if (header[3] >> 6) != 0 {
        return Err(VlcError::Generic("unsupported WiDi word length".to_string()));
    }
    *bits = 16;

    *channels = ((header[3] & 0x7) + 1) as u32;
    if *channels != 2 {
        return Err(VlcError::Generic("WiDi LPCM supports stereo only".to_string()));
    }

    *original_channels = AOUT_CHANS_STEREO;
    Ok(())
}

/// Extracts DVD-Video / WiDi LPCM payload into native PCM (`VobExtract`).
pub fn vob_extract(out_buf: &mut [u8], payload: &[u8], bits: u32) {
    if bits == 24 {
        let mut src = payload;
        let mut dst_off = 0usize;
        while src.len() >= 12 && dst_off + 16 <= out_buf.len() {
            let s0 = ((src[0] as u32) << 24) | ((src[1] as u32) << 16) | ((src[8] as u32) << 8);
            let s1 = ((src[2] as u32) << 24) | ((src[3] as u32) << 16) | ((src[9] as u32) << 8);
            let s2 = ((src[4] as u32) << 24) | ((src[5] as u32) << 16) | ((src[10] as u32) << 8);
            let s3 = ((src[6] as u32) << 24) | ((src[7] as u32) << 16) | ((src[11] as u32) << 8);

            out_buf[dst_off..dst_off + 4].copy_from_slice(&s0.to_ne_bytes());
            out_buf[dst_off + 4..dst_off + 8].copy_from_slice(&s1.to_ne_bytes());
            out_buf[dst_off + 8..dst_off + 12].copy_from_slice(&s2.to_ne_bytes());
            out_buf[dst_off + 12..dst_off + 16].copy_from_slice(&s3.to_ne_bytes());

            src = &src[12..];
            dst_off += 16;
        }
    } else if bits == 20 {
        let mut src = payload;
        let mut dst_off = 0usize;
        while src.len() >= 10 && dst_off + 16 <= out_buf.len() {
            let s0 = ((src[0] as u32) << 24)
                | ((src[1] as u32) << 16)
                | (((src[8] & 0xF0) as u32) << 8);
            let s1 = ((src[2] as u32) << 24)
                | ((src[3] as u32) << 16)
                | (((src[8] & 0x0F) as u32) << 12);
            let s2 = ((src[4] as u32) << 24)
                | ((src[5] as u32) << 16)
                | (((src[9] & 0xF0) as u32) << 8);
            let s3 = ((src[6] as u32) << 24)
                | ((src[7] as u32) << 16)
                | (((src[9] & 0x0F) as u32) << 12);

            out_buf[dst_off..dst_off + 4].copy_from_slice(&s0.to_ne_bytes());
            out_buf[dst_off + 4..dst_off + 8].copy_from_slice(&s1.to_ne_bytes());
            out_buf[dst_off + 8..dst_off + 12].copy_from_slice(&s2.to_ne_bytes());
            out_buf[dst_off + 12..dst_off + 16].copy_from_slice(&s3.to_ne_bytes());

            src = &src[10..];
            dst_off += 16;
        }
    } else {
        debug_assert_eq!(bits, 16);
        let n = out_buf.len().min(payload.len());
        if cfg!(target_endian = "big") {
            out_buf[..n].copy_from_slice(&payload[..n]);
        } else {
            swab_copy(&payload[..n], &mut out_buf[..n]);
        }
    }
}

/// Extracts DVD-Audio AOB LPCM payload into native PCM (`AobExtract`).
pub fn aob_extract(out_buf: &mut [u8], payload: &[u8], aout_bits: u32, group: &[AobGroup; 2]) {
    let total_channels =
        group[0].channels + if group[1].bits != 0 { group[1].channels } else { 0 };

    let mut src = payload;
    let mut out_off = 0usize;

    while !src.is_empty() {
        let mut aout_written = 0usize;

        for i in 0..2 {
            let g = &group[1 - i];
            let group_size = (2 * g.channels * g.bits / 8) as usize;

            if src.len() < group_size {
                src = &[];
                break;
            }
            if g.bits == 0 {
                continue;
            }

            let ch = g.channels as usize;
            for n in 0..2usize {
                for j in 0..ch {
                    let i_src = n * ch + j;
                    let i_dst = n * (total_channels as usize) + (g.position[j] as usize);

                    if g.bits == 24 {
                        debug_assert_eq!(aout_bits, 32);
                        let word = ((src[2 * i_src] as u32) << 24)
                            | ((src[2 * i_src + 1] as u32) << 16)
                            | ((src[4 * ch + i_src] as u32) << 8);
                        let dst_pos = out_off + 4 * i_dst;
                        if dst_pos + 4 <= out_buf.len() {
                            out_buf[dst_pos..dst_pos + 4].copy_from_slice(&word.to_le_bytes());
                        }
                        aout_written += 4;
                    } else if g.bits == 20 {
                        debug_assert_eq!(aout_bits, 32);
                        let shift = if n == 0 { 0 } else { 4 };
                        let word = ((src[2 * i_src] as u32) << 24)
                            | ((src[2 * i_src + 1] as u32) << 16)
                            | ((((src[4 * ch + i_src] << shift) & 0xf0) as u32) << 8);
                        let dst_pos = out_off + 4 * i_dst;
                        if dst_pos + 4 <= out_buf.len() {
                            out_buf[dst_pos..dst_pos + 4].copy_from_slice(&word.to_le_bytes());
                        }
                        aout_written += 4;
                    } else {
                        debug_assert_eq!(g.bits, 16);
                        debug_assert!(aout_bits == 16 || aout_bits == 32);
                        if aout_bits == 16 {
                            let dst_pos = out_off + 2 * i_dst;
                            if dst_pos + 2 <= out_buf.len() {
                                if cfg!(target_endian = "big") {
                                    out_buf[dst_pos] = src[2 * i_src];
                                    out_buf[dst_pos + 1] = src[2 * i_src + 1];
                                } else {
                                    out_buf[dst_pos + 1] = src[2 * i_src];
                                    out_buf[dst_pos] = src[2 * i_src + 1];
                                }
                            }
                            aout_written += 2;
                        } else {
                            let word = ((src[2 * i_src] as u32) << 24)
                                | ((src[2 * i_src + 1] as u32) << 16);
                            let dst_pos = out_off + 4 * i_dst;
                            if dst_pos + 4 <= out_buf.len() {
                                out_buf[dst_pos..dst_pos + 4].copy_from_slice(&word.to_le_bytes());
                            }
                            aout_written += 4;
                        }
                    }
                }
            }

            src = &src[group_size..];
        }

        if aout_written == 0 && src.is_empty() {
            break;
        }
        out_off += aout_written;
        if aout_written == 0 {
            break;
        }
    }
}

/// Extracts Blu-ray BD LPCM payload into native PCM (`BdExtract`).
pub fn bd_extract(
    out_buf: &mut [u8],
    payload: &[u8],
    mut frame_length: usize,
    channels: u32,
    channels_padding: u32,
    bits: u32,
) {
    let ch = channels as usize;
    let src_inc = ((channels + channels_padding) as usize) * (bits as usize) / 8;

    if bits != 16 || channels_padding > 0 {
        let dst_inc = (if bits == 16 { 2 } else { 4 }) * ch;
        let mut src_off = 0usize;
        let mut dst_off = 0usize;

        while frame_length > 0
            && src_off + src_inc <= payload.len()
            && dst_off + dst_inc <= out_buf.len()
        {
            let src = &payload[src_off..src_off + src_inc];
            let dst = &mut out_buf[dst_off..dst_off + dst_inc];

            if cfg!(target_endian = "big") {
                let copy_len = ch * (bits as usize) / 8;
                dst[..copy_len].copy_from_slice(&src[..copy_len]);
            } else if bits == 16 {
                swab_copy(&src[..ch * 2], &mut dst[..ch * 2]);
            } else {
                for i in 0..ch {
                    dst[i * 4] = 0;
                    dst[1 + i * 4] = src[2 + i * 3];
                    dst[2 + i * 4] = src[1 + i * 3];
                    dst[3 + i * 4] = src[i * 3];
                }
            }

            src_off += src_inc;
            dst_off += dst_inc;
            frame_length -= 1;
        }
    } else {
        let n = out_buf.len().min(payload.len());
        if cfg!(target_endian = "big") {
            out_buf[..n].copy_from_slice(&payload[..n]);
        } else {
            swab_copy(&payload[..n], &mut out_buf[..n]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vob_header_and_24bit_decode() {
        // 48 kHz (0), 2 channels (1), 24-bit (2) => byte4 = (2<<6) | (0<<4) | 1 = 0x81, byte5 = 0x80
        let mut pkt = vec![1, 0, 0, 0, 0x81, 0x80];
        // 12-byte 24-bit VOB block -> 4 samples (2 stereo frames)
        pkt.extend_from_slice(&[
            0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC, 0xDE, 0xF0, 0x11, 0x22, 0x33, 0x44,
        ]);

        let mut frame = VlcFrame::new(pkt);
        frame.pts = VLC_TICK_0 + 1000;

        let mut dec = LpcmDecoder::open_decoder(VLC_CODEC_DVD_LPCM, 24).unwrap();
        let out = dec.decode_frame(Some(frame)).unwrap().unwrap();

        assert_eq!(dec.fmt_out.rate, 48000);
        assert_eq!(dec.fmt_out.channels, 2);
        assert_eq!(dec.fmt_out.bitspersample, 32);
        assert_eq!(out.nb_samples, 2);
        assert_eq!(out.data.len(), 16);

        let s0 = i32::from_ne_bytes(out.data[0..4].try_into().unwrap());
        let s1 = i32::from_ne_bytes(out.data[4..8].try_into().unwrap());
        let s2 = i32::from_ne_bytes(out.data[8..12].try_into().unwrap());
        let s3 = i32::from_ne_bytes(out.data[12..16].try_into().unwrap());
        assert_eq!(s0, 0x12341100u32 as i32);
        assert_eq!(s1, 0x56782200u32 as i32);
        assert_eq!(s2, 0x9ABC3300u32 as i32);
        assert_eq!(s3, 0xDEF04400u32 as i32);
    }

    #[test]
    fn bd_header_reorder_and_24bit_extract() {
        // 5.1 (h_channels=9), 48 kHz (1), 24-bit (3) => 0x0000_91C0
        let mut header = [0x00, 0x00, 0x91, 0xC0].to_vec();
        // 1 frame of 6 channels * 3 bytes = 18 bytes
        for ch in 0..6u8 {
            header.extend_from_slice(&[ch * 3 + 1, ch * 3 + 2, ch * 3 + 3]);
        }
        let mut frame = VlcFrame::new(header);
        frame.pts = VLC_TICK_0;

        let mut dec = LpcmDecoder::open_decoder(VLC_CODEC_BD_LPCM, 24).unwrap();
        let out = dec.decode_frame(Some(frame)).unwrap().unwrap();

        assert_eq!(dec.fmt_out.rate, 48000);
        assert_eq!(dec.fmt_out.channels, 6);
        assert_eq!(dec.fmt_out.physical_channels, AOUT_CHANS_5_1);
        // BD 5.1 order is L, R, C, Ls, Rs, LFE -> WG4 order is L, R, Ls, Rs, C, LFE
        assert_eq!(dec.chans_to_reorder, 6);
        assert_eq!(out.data.len(), 24);
    }

    #[test]
    fn aob_and_widi_headers() {
        let mut rate = 0;
        let mut channels = 0;
        let mut layout = 0;
        let mut bits = 0;
        let mut padding = 0;
        let mut groups = [AobGroup::default(); 2];

        // AOB header: header_size = 8 (padding = 0), g1 24-bit (2), g2 unused (0xf),
        // g1 96kHz (1), g2 unused (0xf), assignment = 1 (stereo)
        let aob = [0x00, 0x00, 0x08, 0x00, 0x00, 0x10, 0x2f, 0x1f, 0x00, 0x01, 0x00];
        aob_header(
            &mut rate,
            &mut channels,
            &mut layout,
            &mut bits,
            &mut padding,
            &mut groups,
            &aob,
        )
        .unwrap();
        assert_eq!(rate, 96000);
        assert_eq!(channels, 2);
        assert_eq!(layout, AOUT_CHANS_2_0);
        assert_eq!(bits, 32);
        assert_eq!(padding, 0);
        assert_eq!(groups[0].bits, 24);
        assert_eq!(groups[1].bits, 0);

        let widi = [0xa0, 0x06, 0x00, 0b00_010_001]; // 48 kHz, 16-bit, stereo
        widi_header(&mut rate, &mut channels, &mut layout, &mut bits, &widi).unwrap();
        assert_eq!(rate, 48000);
        assert_eq!(channels, 2);
        assert_eq!(bits, 16);
        assert_eq!(layout, AOUT_CHANS_STEREO);
    }

    #[test]
    fn dvd_lpcm_encoder_roundtrip_packetizer() {
        let mut enc = LpcmEncoder::open(VLC_CODEC_DVD_LPCM, 48000, 2).unwrap();
        assert_eq!(enc.frame_samples, 80); // 48000 * 150 / 90000

        // Feed 100 samples (one full 80-sample frame + 20 leftover samples).
        let mut pcm = Vec::with_capacity(100 * 4);
        for i in 0..100i16 {
            pcm.extend_from_slice(&i.to_ne_bytes());
            pcm.extend_from_slice(&(-i).to_ne_bytes());
        }
        let mut in_frame = VlcFrame::new(pcm);
        in_frame.pts = VLC_TICK_0 + 5000;
        in_frame.nb_samples = 100;

        let encoded = enc.encode_frames(&in_frame).unwrap();
        assert_eq!(encoded.len(), 1);
        assert_eq!(enc.buffer_used, 20);
        assert_eq!(encoded[0].data.len(), 80 * 2 * 2 + LPCM_VOB_HEADER_LEN);
        assert_eq!(encoded[0].data[5], 0x80);

        let mut dec = LpcmDecoder::open_decoder(VLC_CODEC_DVD_LPCM, 16).unwrap();
        let decoded = dec.decode_frame(Some(encoded.into_iter().next().unwrap())).unwrap().unwrap();
        assert_eq!(decoded.nb_samples, 80);
        assert_eq!(decoded.data.len(), 80 * 4);
        let first_l = i16::from_ne_bytes(decoded.data[0..2].try_into().unwrap());
        let first_r = i16::from_ne_bytes(decoded.data[2..4].try_into().unwrap());
        let last_l = i16::from_ne_bytes(decoded.data[79 * 4..79 * 4 + 2].try_into().unwrap());
        assert_eq!((first_l, first_r, last_l), (0, 0, 79));
    }
}
