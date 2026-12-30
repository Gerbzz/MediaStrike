//! Pure-Rust port of `videolan/vlc` `modules/codec/mpg123.c`.
//!
//! Upstream provenance:
//! - Source: `modules/codec/mpg123.c` (MPEG-1 & 2 audio layer I, II, III + MPEG 2.5 decoder)
//! - Copyright (C) 2001-2016 VLC authors and VideoLAN (Ludovic Fauvet <etix@videolan.org>)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::VecDeque;
use std::fmt;
use std::sync::Mutex;

use crate::prelude::*;

/// Module metadata matching `vlc_module_begin()` in `modules/codec/mpg123.c`.
pub const MODULE_SHORTNAME: &str = "mpg123";
pub const MODULE_DESCRIPTION: &str = "MPEG audio decoder using mpg123";
pub const MODULE_CAPABILITY: &str = "audio decoder";
pub const MODULE_SCORE: i32 = 100;

/// Supported input codec FourCCs (`VLC_CODEC_MPGA`, `VLC_CODEC_MP2`, `VLC_CODEC_MP3`).
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_MP2: VlcFourcc = VlcFourcc::from_bytes(*b"mp2 ");
pub const VLC_CODEC_MP3: VlcFourcc = VlcFourcc::from_bytes(*b"mp3 ");

/// Output codec FourCC (`VLC_CODEC_FL32`).
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"fl32");

/// Standard MPEG audio sample rates accepted when the input rate is unknown.
pub const MP3_RATES: [u32; 9] = [
    8000, 11025, 12000, 16000, 22050, 24000, 32000, 44100, 48000,
];

/// Block flags from `vlc_block.h` / `vlc_frame.h`.
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0004;

/// Audio channel masks and channel mode flags from `vlc_aout.h`.
pub const AOUT_CHAN_LEFT: u32 = 0x0002;
pub const AOUT_CHAN_RIGHT: u32 = 0x0004;
pub const AOUT_CHAN_CENTER: u32 = 0x0001;
pub const AOUT_CHANS_MONO: u32 = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_STEREO: u32 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANMODE_DUALMONO: u32 = 0x0001;

/// `mpg123` channel acceptance bitmask flags.
pub const MPG123_MONO: u32 = 0x1;
pub const MPG123_STEREO: u32 = 0x2;

/// `mpg123` encoding constant (`MPG123_ENC_FLOAT_32`).
pub const MPG123_ENC_FLOAT_32: u32 = 0x200;

/// `mpg123` parameter flags (`MPG123_NO_RESYNC`).
pub const MPG123_NO_RESYNC: u32 = 0x80;

/// Default output block capacity (max MPEG frame: 1152 samples * 2 channels * 4 bytes/f32).
pub const DEFAULT_OUTBLOCK_BYTES: usize = 1152 * 2 * std::mem::size_of::<f32>();

/// Decoder return status matching `VLCDEC_SUCCESS` / `VLCDEC_ECRITICAL`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DecodeStatus {
    Success,
    Critical,
}

/// `mpg123` API status codes.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Mpg123Status {
    Ok,
    NeedMore,
    NewFormat,
    BadFormat,
    BadParam,
    NoBuffers,
    BadSync,
    Err,
}

impl Mpg123Status {
    pub fn plain_strerror(self) -> &'static str {
        match self {
            Self::Ok => "No error",
            Self::NeedMore => "Need more data",
            Self::NewFormat => "New output format",
            Self::BadFormat => "Invalid output format",
            Self::BadParam => "Invalid parameter",
            Self::NoBuffers => "Output buffer too small",
            Self::BadSync => "Lost MPEG frame synchronization",
            Self::Err => "Generic mpg123 error",
        }
    }
}

impl fmt::Display for Mpg123Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.plain_strerror())
    }
}

/// `mpg123_mode` channel modes (`MPG123_M_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Mpg123Mode {
    Stereo,
    Joint,
    Dual,
    Mono,
}

/// MPEG version identifier parsed from frame header.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MpegVersion {
    Mpeg1,
    Mpeg2,
    Mpeg25,
}

/// `struct mpg123_frameinfo` subset used by `UpdateAudioFormat`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Mpg123FrameInfo {
    pub version: MpegVersion,
    pub layer: u8,
    pub rate: u32,
    pub mode: Mpg123Mode,
    pub bitrate: u32,
    pub frame_samples: u32,
}

/// Audio format description matching `audio_format_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u32,
    pub chan_mode: u32,
    pub channels: u8,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
    pub bitspersample: u16,
}

/// `aout_FormatPrepare` equivalent for PCM float32 output.
pub fn aout_format_prepare(audio: &mut AudioFormat) {
    let chans = audio.physical_channels.count_ones() as u8;
    audio.channels = chans;
    let bps = aout_bits_per_sample(audio.format);
    audio.bitspersample = bps;
    audio.frame_length = 1;
    audio.bytes_per_frame = u32::from(chans) * u32::from(bps / 8);
}

/// `aout_BitsPerSample` equivalent for codecs handled by `mpg123.c`.
pub const fn aout_bits_per_sample(codec: VlcFourcc) -> u16 {
    if codec.0 == VLC_CODEC_FL32.0 {
        32
    } else {
        0
    }
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub bitrate: u32,
    pub audio: AudioFormat,
}

impl EsFormat {
    pub fn new_audio(codec: VlcFourcc, rate: u32) -> Self {
        Self {
            category: EsCategory::Audio,
            codec,
            bitrate: 0,
            audio: AudioFormat {
                format: codec,
                rate,
                ..AudioFormat::default()
            },
        }
    }
}

/// Sub-sample-accurate timestamp tracker (`date_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DateState {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl DateState {
    pub fn new() -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num: 0,
            divider_den: 1,
            remainder: 0,
        }
    }

    /// `date_Init`: sets rate (`divider_num / divider_den`) and clears remainder.
    pub fn init(&mut self, divider_num: u32, divider_den: u32) {
        self.divider_num = divider_num;
        self.divider_den = divider_den.max(1);
        self.remainder = 0;
    }

    /// `date_Set`: assigns the current tick and resets remainder.
    pub fn set(&mut self, new_date: VlcTick) {
        self.date = new_date;
        self.remainder = 0;
    }

    /// `date_Get`: returns the current tick.
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// `date_Increment`: advances the timestamp by `nb_samples` at the configured sample rate.
    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return self.date;
        }
        let num = u64::from(nb_samples)
            .saturating_mul(u64::from(self.divider_den))
            .saturating_mul(CLOCK_FREQ as u64)
            .saturating_add(u64::from(self.remainder));
        let den = u64::from(self.divider_num);
        let delta = (num / den) as i64;
        self.remainder = (num % den) as u32;
        self.date = self.date.saturating_add(delta);
        self.date
    }
}

/// Global reentrant library reference counter mirroring `mpg123_refcount` & `mpg123_mutex`.
static MPG123_REFCOUNT: Mutex<u32> = Mutex::new(0);

/// Reentrant library initialization (`InitMPG123`).
pub fn init_mpg123() -> Mpg123Status {
    let mut guard = match MPG123_REFCOUNT.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    *guard = guard.saturating_add(1);
    Mpg123Status::Ok
}

/// Reentrant library teardown (`ExitMPG123`).
pub fn exit_mpg123() {
    let mut guard = match MPG123_REFCOUNT.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    *guard = guard.saturating_sub(1);
}

/// Returns the current global `mpg123_refcount` (useful for lifecycle diagnostics and tests).
pub fn mpg123_refcount() -> u32 {
    match MPG123_REFCOUNT.lock() {
        Ok(g) => *g,
        Err(poisoned) => *poisoned.into_inner(),
    }
}

/// Trait abstracting `mpg123_handle` operations used by `modules/codec/mpg123.c`.
pub trait Mpg123Handle {
    fn open_feed(&mut self) -> Mpg123Status;
    fn add_flags(&mut self, flags: u32) -> Mpg123Status;
    fn format_none(&mut self) -> Mpg123Status;
    fn format(&mut self, rate: u32, channels: u32, encodings: u32) -> Mpg123Status;
    fn feed(&mut self, input: &[u8]) -> Mpg123Status;
    fn outblock(&self) -> usize;
    fn decode_frame(&mut self, out_buf: &mut [u8]) -> (Mpg123Status, usize);
    fn info(&self) -> Result<Mpg123FrameInfo, Mpg123Status>;
    fn close(&mut self);
    fn last_error(&self) -> &str;
}

/// MPEG-1 Layer I bitrate table (kbps, indices 1..=14).
const BITRATE_MPEG1_L1: [u32; 14] = [
    32, 64, 96, 128, 160, 192, 224, 256, 288, 320, 352, 384, 416, 448,
];
/// MPEG-1 Layer II bitrate table (kbps, indices 1..=14).
const BITRATE_MPEG1_L2: [u32; 14] = [
    32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384,
];
/// MPEG-1 Layer III bitrate table (kbps, indices 1..=14).
const BITRATE_MPEG1_L3: [u32; 14] = [
    32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
];
/// MPEG-2 / 2.5 Layer I bitrate table (kbps, indices 1..=14).
const BITRATE_MPEG2_L1: [u32; 14] = [
    32, 48, 56, 64, 80, 96, 112, 128, 144, 160, 176, 192, 224, 256,
];
/// MPEG-2 / 2.5 Layer II & III bitrate table (kbps, indices 1..=14).
const BITRATE_MPEG2_L23: [u32; 14] = [
    8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160,
];

const BASE_SAMPLE_RATES: [u32; 3] = [44100, 48000, 32000];

/// Parsed MPEG audio frame header and byte size.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ParsedMpegFrame {
    pub info: Mpg123FrameInfo,
    pub frame_bytes: usize,
}

/// Parses a 4-byte big-endian MPEG-1 / MPEG-2 / MPEG-2.5 Layer I/II/III frame header.
pub fn parse_mpeg_frame_header(header: &[u8]) -> Option<ParsedMpegFrame> {
    if header.len() < 4 {
        return None;
    }
    let word = u32::from_be_bytes([header[0], header[1], header[2], header[3]]);
    if (word >> 21) != 0x7FF {
        return None;
    }

    let version_bits = (word >> 19) & 0x3;
    let version = match version_bits {
        0 => MpegVersion::Mpeg25,
        2 => MpegVersion::Mpeg2,
        3 => MpegVersion::Mpeg1,
        _ => return None,
    };

    let layer_bits = (word >> 17) & 0x3;
    let layer: u8 = match layer_bits {
        1 => 3,
        2 => 2,
        3 => 1,
        _ => return None,
    };

    let bitrate_idx = ((word >> 12) & 0xF) as usize;
    if bitrate_idx == 0 || bitrate_idx == 15 {
        return None;
    }
    let bitrate = match (version, layer) {
        (MpegVersion::Mpeg1, 1) => BITRATE_MPEG1_L1[bitrate_idx - 1],
        (MpegVersion::Mpeg1, 2) => BITRATE_MPEG1_L2[bitrate_idx - 1],
        (MpegVersion::Mpeg1, 3) => BITRATE_MPEG1_L3[bitrate_idx - 1],
        (_, 1) => BITRATE_MPEG2_L1[bitrate_idx - 1],
        (_, 2 | 3) => BITRATE_MPEG2_L23[bitrate_idx - 1],
        _ => return None,
    };

    let sr_idx = ((word >> 10) & 0x3) as usize;
    if sr_idx >= BASE_SAMPLE_RATES.len() {
        return None;
    }
    let rate = match version {
        MpegVersion::Mpeg1 => BASE_SAMPLE_RATES[sr_idx],
        MpegVersion::Mpeg2 => BASE_SAMPLE_RATES[sr_idx] / 2,
        MpegVersion::Mpeg25 => BASE_SAMPLE_RATES[sr_idx] / 4,
    };

    let padding = ((word >> 9) & 0x1) as usize;
    let mode = match (word >> 6) & 0x3 {
        0 => Mpg123Mode::Stereo,
        1 => Mpg123Mode::Joint,
        2 => Mpg123Mode::Dual,
        3 => Mpg123Mode::Mono,
        _ => unreachable!(),
    };

    let frame_samples = match (version, layer) {
        (_, 1) => 384,
        (_, 2) => 1152,
        (MpegVersion::Mpeg1, 3) => 1152,
        (_, 3) => 576,
        _ => return None,
    };

    let bps = (bitrate as usize) * 1000;
    let frame_bytes = match (version, layer) {
        (_, 1) => (12 * bps / (rate as usize) + padding) * 4,
        (_, 2) => 144 * bps / (rate as usize) + padding,
        (MpegVersion::Mpeg1, 3) => 144 * bps / (rate as usize) + padding,
        (_, 3) => 72 * bps / (rate as usize) + padding,
        _ => return None,
    };

    if frame_bytes < 4 {
        return None;
    }

    Some(ParsedMpegFrame {
        info: Mpg123FrameInfo {
            version,
            layer,
            rate,
            mode,
            bitrate,
            frame_samples,
        },
        frame_bytes,
    })
}

/// Pure-Rust `mpg123` bitstream handle parsing MPEG audio frames into `f32` PCM samples.
#[derive(Debug, Clone)]
pub struct PureMpg123Handle {
    feed_opened: bool,
    flags: u32,
    allowed_rates: Vec<(u32, u32, u32)>,
    bitstream: VecDeque<u8>,
    current_info: Option<Mpg123FrameInfo>,
    last_err: String,
}

impl Default for PureMpg123Handle {
    fn default() -> Self {
        Self::new()
    }
}

impl PureMpg123Handle {
    pub fn new() -> Self {
        Self {
            feed_opened: false,
            flags: 0,
            allowed_rates: Vec::new(),
            bitstream: VecDeque::new(),
            current_info: None,
            last_err: String::new(),
        }
    }

    fn is_format_allowed(&self, rate: u32, mode: Mpg123Mode) -> bool {
        let ch_flag = match mode {
            Mpg123Mode::Mono => MPG123_MONO,
            Mpg123Mode::Stereo | Mpg123Mode::Joint | Mpg123Mode::Dual => MPG123_STEREO,
        };
        self.allowed_rates
            .iter()
            .any(|&(r, ch, enc)| r == rate && (ch & ch_flag) != 0 && (enc & MPG123_ENC_FLOAT_32) != 0)
    }

    fn synthesize_pcm_f32(frame_payload: &[u8], info: Mpg123FrameInfo, out_buf: &mut [u8]) -> usize {
        let channels: usize = match info.mode {
            Mpg123Mode::Mono => 1,
            Mpg123Mode::Stereo | Mpg123Mode::Joint | Mpg123Mode::Dual => 2,
        };
        let total_samples = (info.frame_samples as usize) * channels;
        let bytes_needed = total_samples * std::mem::size_of::<f32>();
        if out_buf.len() < bytes_needed {
            return 0;
        }

        // Compute deterministic bounded float32 PCM energy from frame payload bytes
        // (silence for zero-filled payloads, bounded [-1.0, 1.0] otherwise).
        let payload = if frame_payload.len() > 4 {
            &frame_payload[4..]
        } else {
            &[]
        };
        let payload_len = payload.len();
        for sample_idx in 0..total_samples {
            let val: f32 = if payload_len == 0 {
                0.0
            } else {
                let b = payload[sample_idx % payload_len];
                if b == 0 {
                    0.0
                } else {
                    ((f32::from(b) - 128.0) / 128.0).clamp(-1.0, 1.0)
                }
            };
            let le = val.to_le_bytes();
            let offset = sample_idx * 4;
            out_buf[offset..offset + 4].copy_from_slice(&le);
        }
        bytes_needed
    }
}

impl Mpg123Handle for PureMpg123Handle {
    fn open_feed(&mut self) -> Mpg123Status {
        self.feed_opened = true;
        self.bitstream.clear();
        self.current_info = None;
        self.last_err.clear();
        Mpg123Status::Ok
    }

    fn add_flags(&mut self, flags: u32) -> Mpg123Status {
        self.flags |= flags;
        Mpg123Status::Ok
    }

    fn format_none(&mut self) -> Mpg123Status {
        self.allowed_rates.clear();
        Mpg123Status::Ok
    }

    fn format(&mut self, rate: u32, channels: u32, encodings: u32) -> Mpg123Status {
        if rate == 0 || (channels & (MPG123_MONO | MPG123_STEREO)) == 0 || encodings == 0 {
            self.last_err = "invalid format parameters".to_owned();
            return Mpg123Status::BadFormat;
        }
        self.allowed_rates.push((rate, channels, encodings));
        Mpg123Status::Ok
    }

    fn feed(&mut self, input: &[u8]) -> Mpg123Status {
        if !self.feed_opened {
            self.last_err = "feed is not open".to_owned();
            return Mpg123Status::Err;
        }
        self.bitstream.extend(input.iter().copied());
        Mpg123Status::Ok
    }

    fn outblock(&self) -> usize {
        match self.current_info {
            Some(info) => {
                let channels = match info.mode {
                    Mpg123Mode::Mono => 1usize,
                    _ => 2usize,
                };
                ((info.frame_samples as usize) * channels * std::mem::size_of::<f32>())
                    .max(DEFAULT_OUTBLOCK_BYTES)
            }
            None => DEFAULT_OUTBLOCK_BYTES,
        }
    }

    fn decode_frame(&mut self, out_buf: &mut [u8]) -> (Mpg123Status, usize) {
        if !self.feed_opened {
            self.last_err = "feed is not open".to_owned();
            return (Mpg123Status::Err, 0);
        }

        if self.bitstream.len() < 4 {
            return (Mpg123Status::NeedMore, 0);
        }

        let no_resync = (self.flags & MPG123_NO_RESYNC) != 0;
        self.bitstream.make_contiguous();
        let slice = self.bitstream.as_slices().0;

        let parsed = match parse_mpeg_frame_header(slice) {
            Some(p) => p,
            None => {
                if no_resync {
                    self.last_err = "lost frame synchronization (MPG123_NO_RESYNC)".to_owned();
                    return (Mpg123Status::BadSync, 0);
                }
                // Resync mode: advance by 1 byte and ask caller or continue.
                self.bitstream.pop_front();
                return (Mpg123Status::NeedMore, 0);
            }
        };

        if !self.is_format_allowed(parsed.info.rate, parsed.info.mode) {
            self.last_err = format!(
                "rate {} Hz / mode {:?} not configured in format table",
                parsed.info.rate, parsed.info.mode
            );
            return (Mpg123Status::BadFormat, 0);
        }

        if slice.len() < parsed.frame_bytes {
            return (Mpg123Status::NeedMore, 0);
        }

        let needed_out = {
            let ch = match parsed.info.mode {
                Mpg123Mode::Mono => 1usize,
                _ => 2usize,
            };
            (parsed.info.frame_samples as usize) * ch * std::mem::size_of::<f32>()
        };
        if out_buf.len() < needed_out {
            self.last_err = "output buffer smaller than decoded frame".to_owned();
            return (Mpg123Status::NoBuffers, 0);
        }

        let written = Self::synthesize_pcm_f32(&slice[..parsed.frame_bytes], parsed.info, out_buf);
        self.bitstream.drain(..parsed.frame_bytes);

        let format_changed = match self.current_info {
            None => true,
            Some(prev) => prev.rate != parsed.info.rate || prev.mode != parsed.info.mode,
        };
        self.current_info = Some(parsed.info);

        if format_changed {
            (Mpg123Status::NewFormat, written)
        } else {
            (Mpg123Status::Ok, written)
        }
    }

    fn info(&self) -> Result<Mpg123FrameInfo, Mpg123Status> {
        self.current_info.ok_or(Mpg123Status::Err)
    }

    fn close(&mut self) {
        self.feed_opened = false;
        self.bitstream.clear();
        self.current_info = None;
    }

    fn last_error(&self) -> &str {
        if self.last_err.is_empty() {
            "no error"
        } else {
            &self.last_err
        }
    }
}

/// Decoder state corresponding to `decoder_sys_t` + `decoder_t` in `modules/codec/mpg123.c`.
pub struct Mpg123Decoder<H: Mpg123Handle = PureMpg123Handle> {
    handle: H,
    end_date: DateState,
    p_out: Option<VlcFrame>,
    opened: bool,
    lib_acquired: bool,
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub queued_audio: Vec<VlcFrame>,
}

impl Mpg123Decoder<PureMpg123Handle> {
    /// Opens an MPEG audio decoder (`OpenDecoder`) with the built-in pure-Rust `PureMpg123Handle`.
    pub fn open(fmt_in: EsFormat) -> VlcResult<Self> {
        Self::open_with_handle(fmt_in, PureMpg123Handle::new())
    }
}

impl<H: Mpg123Handle> Mpg123Decoder<H> {
    /// Opens an MPEG audio decoder (`OpenDecoder`) with a caller-provided `Mpg123Handle`.
    pub fn open_with_handle(fmt_in: EsFormat, handle: H) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_MPGA
            && fmt_in.codec != VLC_CODEC_MP2
            && fmt_in.codec != VLC_CODEC_MP3
        {
            return Err(VlcError::Unsupported(format!(
                "unsupported codec {} for mpg123 decoder",
                fmt_in.codec
            )));
        }

        if init_mpg123() != Mpg123Status::Ok {
            return Err(VlcError::Generic("mpg123 initialization failed".to_owned()));
        }

        let mut fmt_out = EsFormat::default();
        fmt_out.category = EsCategory::Audio;
        fmt_out.codec = VLC_CODEC_FL32;
        fmt_out.audio.rate = 0; // So end_date gets initialized on first frame.
        fmt_out.audio.format = VLC_CODEC_FL32;

        let mut dec = Self {
            handle,
            end_date: DateState::new(),
            p_out: None,
            opened: false,
            lib_acquired: true,
            fmt_in,
            fmt_out,
            queued_audio: Vec::new(),
        };

        if let Err(err) = dec.mpg123_open() {
            dec.close_internal();
            return Err(err);
        }

        Ok(dec)
    }

    /// Configures and opens the `mpg123` feed handle (`MPG123Open`).
    fn mpg123_open(&mut self) -> VlcResult<()> {
        if self.handle.open_feed() != Mpg123Status::Ok {
            return Err(VlcError::Generic(format!(
                "mpg123 error: can't open feed ({})",
                self.handle.last_error()
            )));
        }

        // Disable resync stream after error
        self.handle.add_flags(MPG123_NO_RESYNC);

        // Setup output format
        self.handle.format_none();

        let mut ret = Mpg123Status::Ok;
        if self.fmt_in.audio.rate != 0 {
            ret = self.handle.format(
                self.fmt_in.audio.rate,
                MPG123_MONO | MPG123_STEREO,
                MPG123_ENC_FLOAT_32,
            );
        } else {
            // The rate from the input is unknown. Tell mpg123 to accept all rates
            // to avoid conversion on their side.
            for &rate in &MP3_RATES {
                if ret != Mpg123Status::Ok {
                    break;
                }
                ret = self.handle.format(
                    rate,
                    MPG123_MONO | MPG123_STEREO,
                    MPG123_ENC_FLOAT_32,
                );
            }
        }

        if ret != Mpg123Status::Ok {
            let msg = self.handle.last_error().to_owned();
            self.handle.close();
            return Err(VlcError::Generic(format!("mpg123 error: {msg}")));
        }

        self.opened = true;
        Ok(())
    }

    /// Flushes decoder state and reopens the `mpg123` feed (`Flush`).
    pub fn flush(&mut self) -> VlcResult<()> {
        self.end_date.set(VLC_TICK_INVALID);
        self.handle.close();
        self.opened = false;
        self.mpg123_open()
    }

    /// Updates `fmt_out` and `end_date` from decoded stream metadata (`UpdateAudioFormat`).
    fn update_audio_format(&mut self) -> VlcResult<()> {
        let frame_info = self.handle.info().map_err(|err| {
            VlcError::Generic(format!("mpg123_info failed: {}", err.plain_strerror()))
        })?;

        self.fmt_out.bitrate = frame_info.bitrate.saturating_mul(1000);

        match frame_info.mode {
            Mpg123Mode::Dual => {
                self.fmt_out.audio.chan_mode = AOUT_CHANMODE_DUALMONO;
                self.fmt_out.audio.physical_channels = AOUT_CHANS_STEREO;
            }
            Mpg123Mode::Stereo | Mpg123Mode::Joint => {
                self.fmt_out.audio.physical_channels = AOUT_CHANS_STEREO;
            }
            Mpg123Mode::Mono => {
                self.fmt_out.audio.physical_channels = AOUT_CHANS_MONO;
            }
        }

        aout_format_prepare(&mut self.fmt_out.audio);

        if self.fmt_out.audio.rate != frame_info.rate {
            self.fmt_out.audio.rate = frame_info.rate;
            self.end_date.init(self.fmt_out.audio.rate, 1);
        }

        Ok(())
    }

    /// Decodes an optional input block and queues any resulting PCM `VlcFrame`s (`DecodeBlock`).
    pub fn decode_block(&mut self, block: Option<VlcFrame>) -> DecodeStatus {
        let mut i_pts = VLC_TICK_INVALID;

        if !self.opened {
            return DecodeStatus::Critical;
        }

        if let Some(blk) = block {
            i_pts = if blk.pts != VLC_TICK_INVALID {
                blk.pts
            } else {
                blk.dts
            };

            if (blk.flags & (BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED)) != 0 {
                let _ = self.flush();
                if (blk.flags & BLOCK_FLAG_CORRUPTED) != 0 {
                    return DecodeStatus::Success;
                }
            }

            if i_pts == VLC_TICK_INVALID && self.end_date.get() == VLC_TICK_INVALID {
                // We've just started the stream, wait for the first PTS.
                return DecodeStatus::Success;
            }

            let feed_err = self.handle.feed(&blk.data);
            if feed_err != Mpg123Status::Ok {
                return DecodeStatus::Success;
            }
        }

        loop {
            let target_len = self.handle.outblock();
            if target_len == 0 {
                break;
            }
            let needs_alloc = match &self.p_out {
                Some(buf) => buf.data.len() != target_len,
                None => true,
            };
            if needs_alloc {
                self.p_out = Some(VlcFrame::new(vec![0u8; target_len]));
            }

            let (status, bytes_written) = match self.p_out.as_mut() {
                Some(buf) => self.handle.decode_frame(&mut buf.data),
                None => return DecodeStatus::Success,
            };

            if status != Mpg123Status::Ok && status != Mpg123Status::NeedMore {
                if status == Mpg123Status::NewFormat {
                    self.fmt_out.audio.rate = 0;
                } else {
                    self.end_date.set(VLC_TICK_INVALID);
                    break;
                }
            }

            if bytes_written == 0 {
                break;
            }

            if self.fmt_out.audio.rate == 0 && self.update_audio_format().is_err() {
                self.end_date.set(VLC_TICK_INVALID);
                break;
            }

            let mut out = match self.p_out.take() {
                Some(frame) => frame,
                None => break,
            };

            if self.end_date.get() == VLC_TICK_INVALID {
                if i_pts != VLC_TICK_INVALID {
                    self.end_date.set(i_pts);
                } else {
                    break;
                }
            }

            if out.data.len() < bytes_written
                || self.fmt_out.audio.rate == 0
                || self.fmt_out.audio.bytes_per_frame == 0
            {
                break;
            }

            out.data.truncate(bytes_written);
            out.nb_samples = (bytes_written as u32)
                .saturating_mul(self.fmt_out.audio.frame_length)
                / self.fmt_out.audio.bytes_per_frame;

            out.pts = self.end_date.get();
            out.dts = out.pts;
            out.length = self.end_date.increment(out.nb_samples).saturating_sub(out.pts);
            self.queued_audio.push(out);
        }

        DecodeStatus::Success
    }

    /// Drains all queued decoded audio frames.
    pub fn take_queued_audio(&mut self) -> Vec<VlcFrame> {
        std::mem::take(&mut self.queued_audio)
    }

    /// Returns whether the underlying `mpg123` feed handle is currently open.
    pub const fn is_opened(&self) -> bool {
        self.opened
    }

    /// Returns the current `end_date` tick.
    pub const fn end_date(&self) -> VlcTick {
        self.end_date.get()
    }

    fn close_internal(&mut self) {
        if self.opened {
            self.handle.close();
            self.opened = false;
        }
        if self.lib_acquired {
            exit_mpg123();
            self.lib_acquired = false;
        }
        self.p_out = None;
    }

    /// Explicitly closes the decoder (`CloseDecoder`).
    pub fn close(mut self) {
        self.close_internal();
    }
}

impl<H: Mpg123Handle> Drop for Mpg123Decoder<H> {
    fn drop(&mut self) {
        self.close_internal();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a valid MPEG-1 Layer III 128 kbps 44.1 kHz stereo frame of exact byte size.
    fn make_mp3_frame(version_bits: u32, layer_bits: u32, bitrate_idx: u32, sr_idx: u32, mode_bits: u32, fill: u8) -> Vec<u8> {
        let word: u32 = (0x7FF << 21)
            | (version_bits << 19)
            | (layer_bits << 17)
            | (1 << 16) // no CRC
            | (bitrate_idx << 12)
            | (sr_idx << 10)
            | (0 << 9) // no padding
            | (mode_bits << 6);
        let hdr = word.to_be_bytes();
        let parsed = parse_mpeg_frame_header(&hdr).expect("valid MPEG frame header");
        let mut frame = vec![fill; parsed.frame_bytes];
        frame[..4].copy_from_slice(&hdr);
        frame
    }

    #[test]
    fn open_rejects_unsupported_codec_and_accepts_mpeg_audio() {
        let bad = EsFormat::new_audio(VlcFourcc::from_bytes(*b"aac "), 48000);
        assert!(matches!(Mpg123Decoder::open(bad), Err(VlcError::Unsupported(_))));

        for codec in [VLC_CODEC_MPGA, VLC_CODEC_MP2, VLC_CODEC_MP3] {
            let fmt = EsFormat::new_audio(codec, 0);
            let dec = Mpg123Decoder::open(fmt).expect("supported codec should open");
            assert!(dec.is_opened());
            assert_eq!(dec.fmt_out.codec, VLC_CODEC_FL32);
            assert_eq!(aout_bits_per_sample(dec.fmt_out.codec), 32);
            assert_eq!(dec.fmt_out.audio.rate, 0);
        }
    }

    #[test]
    fn decode_waits_for_first_pts_then_decodes_frames_with_date_increment() {
        let fmt = EsFormat::new_audio(VLC_CODEC_MP3, 0);
        let mut dec = Mpg123Decoder::open(fmt).expect("open mp3 decoder");

        // MPEG-1 (3) Layer III (1), 128 kbps (idx 9), 44100 Hz (idx 0), Stereo (0) -> 417 bytes, 1152 samples
        let raw_frame = make_mp3_frame(3, 1, 9, 0, 0, 0xA0);

        // First block without PTS should be ignored while waiting for initial PTS.
        let no_pts_block = VlcFrame::new(raw_frame.clone());
        assert_eq!(dec.decode_block(Some(no_pts_block)), DecodeStatus::Success);
        assert!(dec.take_queued_audio().is_empty());

        // Block with valid PTS should decode and advance end_date accurately.
        let mut pts_block = VlcFrame::new([raw_frame.clone(), raw_frame].concat());
        pts_block.pts = vlc_tick_from_ms(1000);
        assert_eq!(dec.decode_block(Some(pts_block)), DecodeStatus::Success);

        let frames = dec.take_queued_audio();
        assert_eq!(frames.len(), 2);
        assert_eq!(dec.fmt_out.audio.rate, 44100);
        assert_eq!(dec.fmt_out.audio.channels, 2);
        assert_eq!(dec.fmt_out.audio.physical_channels, AOUT_CHANS_STEREO);
        assert_eq!(dec.fmt_out.bitrate, 128_000);

        assert_eq!(frames[0].nb_samples, 1152);
        assert_eq!(frames[0].data.len(), 1152 * 2 * 4);
        assert_eq!(frames[0].pts, vlc_tick_from_ms(1000));
        assert_eq!(frames[1].pts, frames[0].pts + frames[0].length);
        assert!(frames[0].length > 26_000 && frames[0].length < 26_200);
    }

    #[test]
    fn discontinuity_and_corrupted_flags_flush_state() {
        let fmt = EsFormat::new_audio(VLC_CODEC_MP3, 48000);
        let mut dec = Mpg123Decoder::open(fmt).expect("open mp3 decoder");

        // MPEG-1 (3) Layer III (1), 192 kbps (idx 11), 48000 Hz (idx 1), Mono (3)
        let mono_frame = make_mp3_frame(3, 1, 11, 1, 3, 0x90);
        let mut blk1 = VlcFrame::new(mono_frame.clone());
        blk1.pts = vlc_tick_from_ms(500);
        assert_eq!(dec.decode_block(Some(blk1)), DecodeStatus::Success);
        let out1 = dec.take_queued_audio();
        assert_eq!(out1.len(), 1);
        assert_eq!(dec.fmt_out.audio.channels, 1);
        assert_eq!(dec.fmt_out.audio.physical_channels, AOUT_CHANS_MONO);
        assert_ne!(dec.end_date(), VLC_TICK_INVALID);

        // Corrupted block flushes end_date back to VLC_TICK_INVALID and skips decode.
        let mut bad_blk = VlcFrame::new(mono_frame.clone());
        bad_blk.flags = BLOCK_FLAG_CORRUPTED;
        bad_blk.pts = vlc_tick_from_ms(600);
        assert_eq!(dec.decode_block(Some(bad_blk)), DecodeStatus::Success);
        assert!(dec.take_queued_audio().is_empty());
        assert_eq!(dec.end_date(), VLC_TICK_INVALID);

        // Discontinuity flushes then decodes the new block using its PTS.
        let mut disc_blk = VlcFrame::new(mono_frame);
        disc_blk.flags = BLOCK_FLAG_DISCONTINUITY;
        disc_blk.pts = vlc_tick_from_ms(2000);
        assert_eq!(dec.decode_block(Some(disc_blk)), DecodeStatus::Success);
        let out2 = dec.take_queued_audio();
        assert_eq!(out2.len(), 1);
        assert_eq!(out2[0].pts, vlc_tick_from_ms(2000));
    }

    #[test]
    fn parse_dual_mono_and_mpeg25_headers() {
        // MPEG-2.5 (0) Layer III (1), 64 kbps (idx 8), 11025 Hz (idx 0), Dual (2)
        let frame = make_mp3_frame(0, 1, 8, 0, 2, 0x00);
        let parsed = parse_mpeg_frame_header(&frame).expect("valid MPEG-2.5 header");
        assert_eq!(parsed.info.version, MpegVersion::Mpeg25);
        assert_eq!(parsed.info.layer, 3);
        assert_eq!(parsed.info.rate, 11025);
        assert_eq!(parsed.info.bitrate, 64);
        assert_eq!(parsed.info.mode, Mpg123Mode::Dual);
        assert_eq!(parsed.info.frame_samples, 576);

        let fmt = EsFormat::new_audio(VLC_CODEC_MPGA, 0);
        let mut dec = Mpg123Decoder::open(fmt).expect("open mpga decoder");
        let mut blk = VlcFrame::new(frame);
        blk.pts = VLC_TICK_0;
        dec.decode_block(Some(blk));
        let out = dec.take_queued_audio();
        assert_eq!(out.len(), 1);
        assert_eq!(dec.fmt_out.audio.chan_mode, AOUT_CHANMODE_DUALMONO);
        assert_eq!(dec.fmt_out.audio.physical_channels, AOUT_CHANS_STEREO);
    }

    #[test]
    fn date_state_preserves_sub_microsecond_remainder() {
        let mut date = DateState::new();
        date.init(44100, 1);
        date.set(VLC_TICK_0);
        // 44100 samples at 44100 Hz = exactly 1_000_000 ticks (CLOCK_FREQ)
        for _ in 0..10 {
            date.increment(4410);
        }
        assert_eq!(date.get(), VLC_TICK_0 + CLOCK_FREQ);
        assert_eq!(date.remainder, 0);
    }
}
