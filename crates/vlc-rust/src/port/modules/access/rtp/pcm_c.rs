//! Pure-Rust port of `videolan/vlc` `modules/access/rtp/pcm.c`.
//!
//! Upstream file: `modules/access/rtp/pcm.c` (Real-Time Protocol sample-based
//! audio payload parser for RFC 3551, RFC 3190, and RFC 2422).
//!
//! # License
//!
//! Preserves upstream VideoLAN VLC licensing: LGPL-2.1-or-later / GPL-2.0-or-later.
//! Copyright (C) 2021 Rémi Denis-Courmont (upstream C implementation).

use crate::prelude::*;

/// Maximum number of RTP audio channels with a predefined channel layout.
pub const RTP_MAX_CHANS: usize = 6;

/// Frame flag indicating a discontinuity in the stream (`VLC_FRAME_FLAG_DISCONTINUITY`).
pub const VLC_FRAME_FLAG_DISCONTINUITY: u32 = 0x0001;

// Codec FourCC constants from `include/vlc_fourcc.h`.
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_S8: VlcFourcc = VlcFourcc::from_bytes(*b"s8  ");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
pub const VLC_CODEC_U16L: VlcFourcc = VlcFourcc::from_bytes(*b"u16l");
pub const VLC_CODEC_U16B: VlcFourcc = VlcFourcc::from_bytes(*b"u16b");
pub const VLC_CODEC_S20B: VlcFourcc = VlcFourcc::from_bytes(*b"s20b");
pub const VLC_CODEC_S24L: VlcFourcc = VlcFourcc::from_bytes(*b"s24l");
pub const VLC_CODEC_S24B: VlcFourcc = VlcFourcc::from_bytes(*b"s24b");
pub const VLC_CODEC_U24L: VlcFourcc = VlcFourcc::from_bytes(*b"u24l");
pub const VLC_CODEC_U24B: VlcFourcc = VlcFourcc::from_bytes(*b"u24b");
pub const VLC_CODEC_S24L32: VlcFourcc = VlcFourcc::from_bytes(*b"s244");
pub const VLC_CODEC_S24B32: VlcFourcc = VlcFourcc::from_bytes(*b"S244");
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const VLC_CODEC_S32B: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");
pub const VLC_CODEC_U32L: VlcFourcc = VlcFourcc::from_bytes(*b"u32l");
pub const VLC_CODEC_U32B: VlcFourcc = VlcFourcc::from_bytes(*b"u32b");
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
pub const VLC_CODEC_F64L: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
pub const VLC_CODEC_F64B: VlcFourcc = VlcFourcc::from_bytes(*b"f64b");
pub const VLC_CODEC_ALAW: VlcFourcc = VlcFourcc::from_bytes(*b"alaw");
pub const VLC_CODEC_MULAW: VlcFourcc = VlcFourcc::from_bytes(*b"mlaw");
pub const VLC_CODEC_DAT12: VlcFourcc = VlcFourcc::from_bytes(*b"LP12");
pub const VLC_CODEC_ADPCM_G722: VlcFourcc = VlcFourcc::from_bytes(*b"g722");
pub const VLC_CODEC_ADPCM_G726: VlcFourcc = VlcFourcc::from_bytes(*b"g726");
pub const VLC_CODEC_ADPCM_G726_LE: VlcFourcc = VlcFourcc::from_bytes(*b"g72s");

// Audio channel bit definitions from `include/vlc_es.h`.
pub const AOUT_CHAN_FRONT_CENTER: u32 = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: u32 = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: u32 = 1 << 2;
pub const AOUT_CHAN_FRONT_LEFT_CENTER: u32 = 1 << 3;
pub const AOUT_CHAN_REARCENTER: u32 = 1 << 4;
pub const AOUT_CHAN_REARLEFT: u32 = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: u32 = 1 << 6;
pub const AOUT_CHAN_FRONT_RIGHT_CENTER: u32 = 1 << 7;
pub const AOUT_CHAN_SIDE_LEFT: u32 = 1 << 8;
pub const AOUT_CHAN_SIDE_RIGHT: u32 = 1 << 9;
pub const AOUT_CHAN_TOP_CENTER: u32 = 1 << 10;
pub const AOUT_CHAN_TOP_FRONT_CENTER: u32 = 1 << 11;
pub const AOUT_CHAN_FRONT_LFE_LEFT: u32 = 1 << 12;
pub const AOUT_CHAN_TOP_FRONT_LEFT: u32 = 1 << 13;
pub const AOUT_CHAN_TOP_FRONT_RIGHT: u32 = 1 << 14;

pub const AOUT_CHAN_LEFT: u32 = AOUT_CHAN_FRONT_LEFT;
pub const AOUT_CHAN_RIGHT: u32 = AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHAN_CENTER: u32 = AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHAN_MIDDLELEFT: u32 = AOUT_CHAN_SIDE_LEFT;
pub const AOUT_CHAN_MIDDLERIGHT: u32 = AOUT_CHAN_SIDE_RIGHT;
pub const AOUT_CHAN_LFE: u32 = AOUT_CHAN_FRONT_LFE_LEFT;

pub const AOUT_CHANS_MONO: u16 = AOUT_CHAN_CENTER as u16;
pub const AOUT_CHANS_FRONT: u16 = (AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT) as u16;
pub const AOUT_CHANS_REAR: u16 = (AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT) as u16;
pub const AOUT_CHANS_2_0: u16 = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_3_0: u16 = AOUT_CHANS_FRONT | (AOUT_CHAN_CENTER as u16);
pub const AOUT_CHANS_3_1: u16 = AOUT_CHANS_3_0 | (AOUT_CHAN_LFE as u16);
pub const AOUT_CHANS_4_0: u16 = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_5_0: u16 = AOUT_CHANS_4_0 | (AOUT_CHAN_CENTER as u16);
pub const AOUT_CHANS_5_1: u16 = AOUT_CHANS_5_0 | (AOUT_CHAN_LFE as u16);

/// VLC module descriptor metadata matching `vlc_module_begin() ... vlc_module_end()`.
pub const MODULE_SHORTNAME: &str = "RTP PCM";
pub const MODULE_DESCRIPTION: &str = "RTP PCM payload parser";
pub const MODULE_SHORTCUTS: &[&str] = &[
    "audio/L8",
    "audio/L16",
    "audio/L20",
    "audio/L24",
    "audio/DAT12",
    "audio/PCMA",
    "audio/PCMU",
    "audio/G722",
    "audio/G726-16",
    "audio/G726-24",
    "audio/G726-32",
    "audio/G726-40",
    "audio/32kadpcm",
];

/// Default VLC internal channel order (WG4), zero-terminated, from `vlc_aout.h`.
pub const PI_VLC_CHAN_ORDER_WG4: [u32; 16] = [
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_FRONT_LEFT_CENTER,
    AOUT_CHAN_FRONT_RIGHT_CENTER,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LFE,
    AOUT_CHAN_TOP_CENTER,
    AOUT_CHAN_TOP_FRONT_CENTER,
    AOUT_CHAN_TOP_FRONT_LEFT,
    AOUT_CHAN_TOP_FRONT_RIGHT,
    0,
];

/// RTP/AVP channel masks indexed by channel count (`0..=RTP_MAX_CHANS`).
pub const CHANNEL_MASKS: [u16; RTP_MAX_CHANS + 1] = [
    0,
    // RTP/AVP recommends AIFF-C channel order by default (RFC3551 §4.1).
    // For 1-4 channel(s), this works well.
    AOUT_CHANS_MONO,
    AOUT_CHANS_2_0,
    AOUT_CHANS_3_0,
    AOUT_CHANS_3_1,
    // AIFF-C says for 5 channels, and RFC says 3.2. We assume normal 5.0.
    AOUT_CHANS_5_0,
    // Accordingly for 6 channels, we assume normal 5.1 instead of AIFF-C's.
    AOUT_CHANS_5_1,
];

/// RTP AIFF-C channel order (zero-terminated).
pub const CHANNEL_ORDER: [u32; RTP_MAX_CHANS + 1] = [
    AOUT_CHAN_LEFT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_LFE,
    0,
];

/// RTP puts right before center for 3.0, but center before right for 3.1.
pub const CHANNEL_ORDER_3: [u32; RTP_MAX_CHANS] = [
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_CENTER,
    0,
    0,
    0,
];

/// Payload type callback variant (`rtp_pcm_ops`, `rtp_g722_ops`, `rtp_g726_ops`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RtpPcmOpsKind {
    Pcm,
    G722,
    G726,
}

/// SDP payload type description (`struct vlc_sdp_pt`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RtpSdpPt {
    /// RTP payload format name (MIME subtype).
    pub name: String,
    /// RTP clock rate (Hz).
    pub clock_rate: u32,
    /// Number of channels (`0` if unspecified).
    pub channel_count: u8,
    /// Format parameters from the `a=fmtp` line.
    pub parameters: Option<String>,
}

impl RtpSdpPt {
    pub fn new(name: impl Into<String>, clock_rate: u32, channel_count: u8) -> Self {
        Self {
            name: name.into(),
            clock_rate,
            channel_count,
            parameters: None,
        }
    }
}

/// Per-packet RTP header flags (`struct vlc_rtp_pktinfo`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct RtpPktInfo {
    /// Marker (`M`) bit from the RTP header.
    pub m: bool,
}

/// Prepared elementary stream audio format (`es_format_t` / `audio_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct RtpAudioFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub bitrate: u32,
    pub rate: u32,
    pub physical_channels: u16,
    pub channels: u8,
    pub bits_per_sample: u32,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
}

impl RtpAudioFormat {
    /// Mirrors `es_format_Init(&fmt, AUDIO_ES, codec)` + `aout_FormatPrepare(&fmt.audio)`.
    pub fn new_audio(codec: VlcFourcc) -> Self {
        Self {
            category: EsCategory::Audio,
            codec,
            bitrate: 0,
            rate: 0,
            physical_channels: 0,
            channels: 0,
            bits_per_sample: 0,
            bytes_per_frame: 0,
            frame_length: 0,
        }
    }

    /// Mirrors `aout_FormatPrepare(&fmt.audio)` from `src/audio_output/common.c`.
    pub fn prepare(&mut self) {
        let nb_channels = self.physical_channels.count_ones();
        if nb_channels > 0 {
            self.channels = nb_channels as u8;
        }
        self.bits_per_sample = aout_bits_per_sample(self.codec);
        if self.bits_per_sample > 0 {
            self.bytes_per_frame = (self.bits_per_sample / 8) * u32::from(self.channels);
            self.frame_length = 1;
        }
    }
}

/// Sink trait corresponding to `struct vlc_rtp_es`.
pub trait RtpEsSink {
    fn send(&mut self, frame: VlcFrame);
}

/// Mirrors `aout_BitsPerSample` in `src/audio_output/common.c`.
pub const fn aout_bits_per_sample(fourcc: VlcFourcc) -> u32 {
    match fourcc {
        VLC_CODEC_U8 | VLC_CODEC_S8 | VLC_CODEC_ALAW | VLC_CODEC_MULAW => 8,
        VLC_CODEC_U16L | VLC_CODEC_S16L | VLC_CODEC_U16B | VLC_CODEC_S16B => 16,
        VLC_CODEC_U24L | VLC_CODEC_S24L | VLC_CODEC_U24B | VLC_CODEC_S24B => 24,
        VLC_CODEC_S24L32
        | VLC_CODEC_S24B32
        | VLC_CODEC_U32L
        | VLC_CODEC_U32B
        | VLC_CODEC_S32L
        | VLC_CODEC_S32B
        | VLC_CODEC_F32L
        | VLC_CODEC_F32B => 32,
        VLC_CODEC_F64L | VLC_CODEC_F64B => 64,
        _ => 0,
    }
}

/// Computes the channel reordering table from `chans_in` to `chans_out`.
///
/// Mirrors `aout_CheckChannelReorder` in `src/audio_output/common.c`.
/// Returns the number of channels to reorder, or `0` if no reordering is needed
/// or if any input channel is missing from `chans_out`.
pub fn aout_check_channel_reorder(
    chans_in: Option<&[u32]>,
    chans_out: Option<&[u32]>,
    mask_in_out: u32,
    table: &mut [u8],
) -> usize {
    let chans_in = chans_in.unwrap_or(&PI_VLC_CHAN_ORDER_WG4);
    let chans_out = chans_out.unwrap_or(&PI_VLC_CHAN_ORDER_WG4);

    let mut channels = 0usize;
    for &chan in chans_in {
        if chan == 0 {
            break;
        }
        if (mask_in_out & chan) == 0 {
            continue;
        }

        let mut index_out: u8 = 0;
        let mut found = false;
        for &out_chan in chans_out {
            if out_chan == chan {
                found = true;
                break;
            }
            if out_chan == 0 {
                break;
            }
            if (mask_in_out & out_chan) != 0 {
                index_out = index_out.saturating_add(1);
            }
        }

        if !found || channels >= table.len() {
            return 0;
        }

        table[channels] = index_out;
        channels += 1;
    }

    for (i, &mapped) in table.iter().take(channels).enumerate() {
        if usize::from(mapped) != i {
            return channels;
        }
    }

    0
}

/// Reorders interleaved PCM audio samples according to `map`.
///
/// Mirrors `rtp_pcm_reorder` in `modules/access/rtp/pcm.c`.
pub fn rtp_pcm_reorder(
    out: &mut [u8],
    input: &[u8],
    frames: usize,
    sample_size: usize,
    channels: usize,
    map: &[u8],
) -> VlcResult<()> {
    if sample_size == 0 || sample_size > 3 {
        return Err(VlcError::InvalidArg(format!(
            "invalid sample_size {sample_size} for rtp_pcm_reorder (expected 1..=3)"
        )));
    }
    if channels == 0 || map.len() < channels {
        return Err(VlcError::InvalidArg(
            "invalid channel count or channel map length".to_string(),
        ));
    }

    let frame_size = sample_size
        .checked_mul(channels)
        .ok_or_else(|| VlcError::InvalidArg("frame_size overflow".to_string()))?;
    let total_bytes = frames
        .checked_mul(frame_size)
        .ok_or_else(|| VlcError::InvalidArg("buffer size overflow".to_string()))?;

    if out.len() < total_bytes || input.len() < total_bytes {
        return Err(VlcError::InvalidArg(
            "input or output buffer smaller than frame data".to_string(),
        ));
    }

    for (j, &dst_ch) in map.iter().take(channels).enumerate() {
        if usize::from(dst_ch) >= channels {
            return Err(VlcError::InvalidArg(format!(
                "channel map entry {dst_ch} out of range for {channels} channels (at index {j})"
            )));
        }
    }

    for i in 0..frames {
        let frame_base = i * frame_size;
        for (j, &dst_ch) in map.iter().take(channels).enumerate() {
            let src_off = frame_base + j * sample_size;
            let dst_off = frame_base + usize::from(dst_ch) * sample_size;
            out[dst_off..dst_off + sample_size]
                .copy_from_slice(&input[src_off..src_off + sample_size]);
        }
    }

    Ok(())
}

/// Private state for an RTP PCM payload type (`struct rtp_pcm`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RtpPcm {
    pub fourcc: VlcFourcc,
    pub channel_mask: u16,
    pub sample_bits: u8,
    pub channel_count: u8,
    pub channel_reorder: bool,
    pub channel_map: [u8; RTP_MAX_CHANS],
    pub ops: RtpPcmOpsKind,
    /// Non-fatal diagnostic warnings emitted during `open` (e.g., >6 channels).
    pub warnings: Vec<String>,
}

/// Parses `"G726-<kbps>"` or `"g726-<kbps>"` matching `sscanf(desc->name, "G726-%u", &bits)`.
fn parse_g726_kbps(name: &str) -> Option<u32> {
    let rest = name
        .strip_prefix("G726-")
        .or_else(|| name.strip_prefix("g726-"))?;
    let trimmed = rest.trim_start();
    let digits_len = trimmed
        .bytes()
        .take_while(|b| b.is_ascii_digit())
        .count();
    if digits_len == 0 {
        return None;
    }
    trimmed[..digits_len].parse::<u32>().ok()
}

impl RtpPcm {
    /// Opens and configures an RTP PCM payload parser (`rtp_pcm_open`).
    pub fn open(desc: &RtpSdpPt) -> VlcResult<Self> {
        let (fourcc, bits, ops) = if desc.name.eq_ignore_ascii_case("L8") {
            (VLC_CODEC_U8, 8u8, RtpPcmOpsKind::Pcm)
        } else if desc.name.eq_ignore_ascii_case("L16") {
            (VLC_CODEC_S16B, 16u8, RtpPcmOpsKind::Pcm)
        } else if desc.name.eq_ignore_ascii_case("L20") {
            (VLC_CODEC_S20B, 20u8, RtpPcmOpsKind::Pcm)
        } else if desc.name.eq_ignore_ascii_case("L24") {
            (VLC_CODEC_S24B, 24u8, RtpPcmOpsKind::Pcm)
        } else if desc.name.eq_ignore_ascii_case("PCMA") {
            (VLC_CODEC_ALAW, 8u8, RtpPcmOpsKind::Pcm)
        } else if desc.name.eq_ignore_ascii_case("PCMU") {
            (VLC_CODEC_MULAW, 8u8, RtpPcmOpsKind::Pcm)
        } else if desc.name.eq_ignore_ascii_case("G722") {
            (VLC_CODEC_ADPCM_G722, 8u8, RtpPcmOpsKind::G722)
        } else if let Some(kbps) = parse_g726_kbps(&desc.name) {
            // Upstream `pcm.c` performs `bits /= 8` right before validating
            // `bits < 16 || bits % 8 || bits > 40`, which was intended to
            // validate the kbps rate (16, 24, 32, 40 kbps) from RFC 3551 §4.5.4.
            if kbps < 16 || (kbps % 8) != 0 || kbps > 40 {
                return Err(VlcError::Unsupported(format!(
                    "unsupported G726 bit rate in payload name: {}",
                    desc.name
                )));
            }
            (
                VLC_CODEC_ADPCM_G726_LE,
                (kbps / 8) as u8,
                RtpPcmOpsKind::G726,
            )
        } else if desc.name.eq_ignore_ascii_case("DAT12") {
            (VLC_CODEC_DAT12, 12u8, RtpPcmOpsKind::Pcm)
        } else if desc.name.eq_ignore_ascii_case("32kadpcm") {
            (VLC_CODEC_ADPCM_G726, 4u8, RtpPcmOpsKind::G726)
        } else {
            return Err(VlcError::Unsupported(format!(
                "unsupported RTP PCM payload format: {}",
                desc.name
            )));
        };

        let channel_count = if desc.channel_count != 0 {
            desc.channel_count
        } else {
            1
        };

        let mut channel_reorder = false;
        let mut channel_map = [0u8; RTP_MAX_CHANS];
        let mut warnings = Vec::new();

        let channel_mask = if usize::from(channel_count) < CHANNEL_MASKS.len() {
            let mask = CHANNEL_MASKS[usize::from(channel_count)];
            debug_assert_eq!(mask.count_ones(), u32::from(channel_count));

            // Octet-unaligned formats cannot readily be reordered, especially in
            // foreign endianness. The decoder will take care of that.
            if (bits % 8) == 0 {
                let order: &[u32] = if desc.channel_count == 3 {
                    &CHANNEL_ORDER_3
                } else {
                    &CHANNEL_ORDER
                };
                if aout_check_channel_reorder(Some(order), None, u32::from(mask), &mut channel_map)
                    != 0
                {
                    channel_reorder = true;
                }
            }
            mask
        } else {
            warnings.push(format!("unknown {}-channels layout", desc.channel_count));
            0
        };

        Ok(Self {
            fourcc,
            channel_mask,
            sample_bits: bits,
            channel_count,
            channel_reorder,
            channel_map,
            ops,
            warnings,
        })
    }

    /// Initializes the elementary stream format for the given RTP clock rate.
    ///
    /// Mirrors `rtp_pcm_init`, `rtp_g722_init`, and `rtp_g726_init`.
    pub fn init_format(&self, pt_frequency: u32) -> RtpAudioFormat {
        match self.ops {
            RtpPcmOpsKind::Pcm => {
                let mut fmt = RtpAudioFormat::new_audio(self.fourcc);
                fmt.rate = pt_frequency;
                fmt.physical_channels = self.channel_mask;
                fmt.channels = self.channel_count;
                fmt.prepare();
                fmt
            }
            RtpPcmOpsKind::G722 => {
                let mut fmt = RtpAudioFormat::new_audio(VLC_CODEC_ADPCM_G722);
                // For historical reasons, the RTP clock rate is 8000 Hz
                // but the sampling rate really is 16000 Hz.
                fmt.rate = 16_000;
                fmt.physical_channels = self.channel_mask;
                fmt.channels = self.channel_count;
                fmt.prepare();
                fmt
            }
            RtpPcmOpsKind::G726 => {
                let mut fmt = RtpAudioFormat::new_audio(self.fourcc);
                fmt.rate = 8_000;
                fmt.physical_channels = self.channel_mask;
                fmt.channels = self.channel_count;
                // By VLC convention, the decoder knows the bit depth from the bit rate.
                fmt.bitrate = u32::from(self.sample_bits) * u32::from(self.channel_count) * 8_000;
                fmt.prepare();
                fmt
            }
        }
    }

    /// Decodes a single RTP payload frame (`rtp_pcm_decode`).
    pub fn decode_frame(&self, mut frame: VlcFrame, info: &RtpPktInfo) -> VlcResult<VlcFrame> {
        let frame_bits = usize::from(self.channel_count) * usize::from(self.sample_bits);
        if frame_bits == 0 {
            return Err(VlcError::InvalidArg(
                "frame_bits must be non-zero".to_string(),
            ));
        }

        let total_bits = (frame.data.len() as u128) * 8;
        let frames = (total_bits / (frame_bits as u128)) as usize;
        let valid_bytes = (((frames as u128) * (frame_bits as u128) + 7) / 8) as usize;
        frame.data.truncate(valid_bytes);
        frame.dts = VLC_TICK_INVALID;

        if info.m {
            frame.flags |= VLC_FRAME_FLAG_DISCONTINUITY;
        }

        if self.channel_reorder {
            if (self.sample_bits % 8) != 0 {
                return Err(VlcError::InvalidArg(
                    "channel reorder requires octet-aligned sample_bits".to_string(),
                ));
            }
            let sample_size = usize::from(self.sample_bits / 8);
            let mut reordered_data = vec![0u8; frame.data.len()];
            rtp_pcm_reorder(
                &mut reordered_data,
                &frame.data,
                frames,
                sample_size,
                usize::from(self.channel_count),
                &self.channel_map[..usize::from(self.channel_count)],
            )?;
            frame.data = reordered_data;
        }

        Ok(frame)
    }

    /// Decodes a single RTP payload frame and forwards it to `sink`.
    pub fn decode(&self, frame: VlcFrame, info: &RtpPktInfo, sink: &mut dyn RtpEsSink) -> VlcResult<()> {
        let decoded = self.decode_frame(frame, info)?;
        sink.send(decoded);
        Ok(())
    }
}

/// Bound RTP payload type instance (`struct vlc_rtp_pt` with `rtp_pcm` private state).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RtpPcmPt {
    pub frequency: u32,
    pub number: u8,
    pub channel_count: u8,
    pub sys: RtpPcm,
}

impl RtpPcmPt {
    /// Instantiates an RTP PCM payload type from an SDP payload type mapping.
    pub fn open(desc: &RtpSdpPt, number: u8) -> VlcResult<Self> {
        let sys = RtpPcm::open(desc)?;
        Ok(Self {
            frequency: desc.clock_rate,
            number,
            channel_count: desc.channel_count,
            sys,
        })
    }

    /// Initializes an ES format for a source using this payload type (`init`).
    pub fn init(&self) -> RtpAudioFormat {
        self.sys.init_format(self.frequency)
    }

    /// Decodes an RTP packet payload and sends it to `sink` (`decode`).
    pub fn decode(
        &self,
        frame: VlcFrame,
        info: &RtpPktInfo,
        sink: &mut dyn RtpEsSink,
    ) -> VlcResult<()> {
        self.sys.decode(frame, info, sink)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct VecSink {
        frames: Vec<VlcFrame>,
    }

    impl RtpEsSink for VecSink {
        fn send(&mut self, frame: VlcFrame) {
            self.frames.push(frame);
        }
    }

    #[test]
    fn test_channel_masks_and_reorder_tables() {
        assert_eq!(CHANNEL_MASKS.len(), RTP_MAX_CHANS + 1);
        assert_eq!(CHANNEL_ORDER.len(), RTP_MAX_CHANS + 1);

        for (ch, &mask) in CHANNEL_MASKS.iter().enumerate() {
            assert_eq!(mask.count_ones() as usize, ch);
        }

        // 3.0 uses CHANNEL_ORDER_3 (L, R, C), which matches WG4 -> no reorder.
        let mut map = [0u8; RTP_MAX_CHANS];
        assert_eq!(
            aout_check_channel_reorder(
                Some(&CHANNEL_ORDER_3),
                None,
                u32::from(AOUT_CHANS_3_0),
                &mut map
            ),
            0
        );

        // 3.1 uses CHANNEL_ORDER (L, RL, C, R, RR, LFE) -> L, C, R, LFE -> WG4 [0, 2, 1, 3].
        let count_3_1 = aout_check_channel_reorder(
            Some(&CHANNEL_ORDER),
            None,
            u32::from(AOUT_CHANS_3_1),
            &mut map,
        );
        assert_eq!(count_3_1, 4);
        assert_eq!(&map[..4], &[0, 2, 1, 3]);

        // 5.1 uses CHANNEL_ORDER -> WG4 [0, 2, 4, 1, 3, 5].
        let count_5_1 = aout_check_channel_reorder(
            Some(&CHANNEL_ORDER),
            None,
            u32::from(AOUT_CHANS_5_1),
            &mut map,
        );
        assert_eq!(count_5_1, 6);
        assert_eq!(&map[..6], &[0, 2, 4, 1, 3, 5]);
    }

    #[test]
    fn test_open_supported_formats_and_init() {
        let l16 = RtpPcmPt::open(&RtpSdpPt::new("l16", 44_100, 2), 96).unwrap();
        assert_eq!(l16.sys.fourcc, VLC_CODEC_S16B);
        assert_eq!(l16.sys.sample_bits, 16);
        assert!(!l16.sys.channel_reorder);
        let l16_fmt = l16.init();
        assert_eq!(l16_fmt.category, EsCategory::Audio);
        assert_eq!(l16_fmt.rate, 44_100);
        assert_eq!(l16_fmt.channels, 2);
        assert_eq!(l16_fmt.bits_per_sample, 16);
        assert_eq!(l16_fmt.bytes_per_frame, 4);
        assert_eq!(l16_fmt.frame_length, 1);

        // G722 RTP clock rate is 8000 Hz while audio sampling rate is 16000 Hz.
        let g722 = RtpPcmPt::open(&RtpSdpPt::new("G722", 8_000, 0), 9).unwrap();
        assert_eq!(g722.sys.channel_count, 1);
        let g722_fmt = g722.init();
        assert_eq!(g722_fmt.codec, VLC_CODEC_ADPCM_G722);
        assert_eq!(g722_fmt.rate, 16_000);
        assert_eq!(g722_fmt.channels, 1);

        // G726-32 -> 4-bit samples, 8000 Hz, 32000 bps per channel.
        let g726 = RtpPcmPt::open(&RtpSdpPt::new("g726-32", 8_000, 2), 97).unwrap();
        assert_eq!(g726.sys.fourcc, VLC_CODEC_ADPCM_G726_LE);
        assert_eq!(g726.sys.sample_bits, 4);
        let g726_fmt = g726.init();
        assert_eq!(g726_fmt.rate, 8_000);
        assert_eq!(g726_fmt.bitrate, 64_000);

        // 32kadpcm -> 4-bit G726.
        let adpcm = RtpPcmPt::open(&RtpSdpPt::new("32KADPCM", 8_000, 1), 98).unwrap();
        assert_eq!(adpcm.sys.fourcc, VLC_CODEC_ADPCM_G726);
        assert_eq!(adpcm.init().bitrate, 32_000);

        // Unknown >6 channels emits warning and sets mask = 0.
        let ch8 = RtpPcmPt::open(&RtpSdpPt::new("L8", 48_000, 8), 99).unwrap();
        assert_eq!(ch8.sys.channel_mask, 0);
        assert!(!ch8.sys.channel_reorder);
        assert_eq!(ch8.sys.warnings.len(), 1);

        // Unsupported formats.
        assert!(matches!(
            RtpPcmPt::open(&RtpSdpPt::new("G726-48", 8_000, 1), 100),
            Err(VlcError::Unsupported(_))
        ));
        assert!(matches!(
            RtpPcmPt::open(&RtpSdpPt::new("DVI4", 8_000, 1), 101),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn test_decode_truncation_dts_and_discontinuity() {
        // L16 stereo = 32 bits (4 bytes) per frame: 10 bytes truncates to 8 bytes (2 frames).
        let pt = RtpPcmPt::open(&RtpSdpPt::new("L16", 48_000, 2), 96).unwrap();
        let mut frame = VlcFrame::new(vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
        frame.pts = 123_456;
        frame.dts = 123_400;
        let mut sink = VecSink { frames: Vec::new() };
        pt.decode(frame, &RtpPktInfo { m: true }, &mut sink).unwrap();

        assert_eq!(sink.frames.len(), 1);
        let out = &sink.frames[0];
        assert_eq!(out.data, vec![1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(out.pts, 123_456);
        assert_eq!(out.dts, VLC_TICK_INVALID);
        assert_ne!(out.flags & VLC_FRAME_FLAG_DISCONTINUITY, 0);

        // DAT12 mono = 12 bits per frame: 2 bytes -> 1 frame (12 bits -> ((12+7)/8) = 2 bytes);
        // 3 bytes -> 2 frames (24 bits -> 3 bytes); 4 bytes -> 2 frames (24 bits -> 3 bytes).
        let dat12 = RtpPcmPt::open(&RtpSdpPt::new("DAT12", 48_000, 1), 102).unwrap();
        assert!(!dat12.sys.channel_reorder);
        let f_dat = dat12
            .sys
            .decode_frame(VlcFrame::new(vec![0xAA, 0xBB, 0xCC, 0xDD]), &RtpPktInfo { m: false })
            .unwrap();
        assert_eq!(f_dat.data, vec![0xAA, 0xBB, 0xCC]);
        assert_eq!(f_dat.flags & VLC_FRAME_FLAG_DISCONTINUITY, 0);
    }

    #[test]
    fn test_decode_channel_reorder_3_1_and_5_1() {
        // 3.1 L16: RTP order is L(0), C(1), R(2), LFE(3) -> WG4 is L(0), R(1), C(2), LFE(3).
        let pt_3_1 = RtpPcmPt::open(&RtpSdpPt::new("L16", 48_000, 4), 103).unwrap();
        assert!(pt_3_1.sys.channel_reorder);
        assert_eq!(&pt_3_1.sys.channel_map[..4], &[0, 2, 1, 3]);

        // Two 16-bit 4-channel frames:
        // Frame 0: [L=0x0001, C=0x0002, R=0x0003, LFE=0x0004]
        // Frame 1: [L=0x0011, C=0x0012, R=0x0013, LFE=0x0014]
        let mut frame = VlcFrame::new(vec![
            0x00, 0x01, 0x00, 0x02, 0x00, 0x03, 0x00, 0x04, //
            0x00, 0x11, 0x00, 0x12, 0x00, 0x13, 0x00, 0x14,
        ]);
        frame.pts = 999;
        frame.length = 42;
        frame.nb_samples = 2;

        let out = pt_3_1
            .sys
            .decode_frame(frame, &RtpPktInfo { m: false })
            .unwrap();
        assert_eq!(
            out.data,
            vec![
                0x00, 0x01, 0x00, 0x03, 0x00, 0x02, 0x00, 0x04, //
                0x00, 0x11, 0x00, 0x13, 0x00, 0x12, 0x00, 0x14,
            ]
        );
        assert_eq!(out.pts, 999);
        assert_eq!(out.dts, VLC_TICK_INVALID);
        assert_eq!(out.length, 42);
        assert_eq!(out.nb_samples, 2);

        // 5.1 L24: 3-byte samples, RTP [L, RL, C, R, RR, LFE] -> WG4 [L, R, RL, RR, C, LFE]
        // channel_map = [0, 2, 4, 1, 3, 5].
        let pt_5_1 = RtpPcmPt::open(&RtpSdpPt::new("L24", 48_000, 6), 104).unwrap();
        assert!(pt_5_1.sys.channel_reorder);
        let input_5_1 = VlcFrame::new(vec![
            1, 1, 1, // ch0 L -> out 0
            2, 2, 2, // ch1 RL -> out 2
            3, 3, 3, // ch2 C -> out 4
            4, 4, 4, // ch3 R -> out 1
            5, 5, 5, // ch4 RR -> out 3
            6, 6, 6, // ch5 LFE -> out 5
        ]);
        let out_5_1 = pt_5_1
            .sys
            .decode_frame(input_5_1, &RtpPktInfo { m: true })
            .unwrap();
        assert_eq!(
            out_5_1.data,
            vec![
                1, 1, 1, // out 0: L
                4, 4, 4, // out 1: R
                2, 2, 2, // out 2: RL
                5, 5, 5, // out 3: RR
                3, 3, 3, // out 4: C
                6, 6, 6, // out 5: LFE
            ]
        );
        assert_ne!(out_5_1.flags & VLC_FRAME_FLAG_DISCONTINUITY, 0);
    }
}
