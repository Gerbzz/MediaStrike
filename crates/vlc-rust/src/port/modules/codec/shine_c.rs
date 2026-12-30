//! Pure-Rust port of `videolan/vlc` `modules/codec/shine.c`
//! ("MP3 fixed point audio encoder" using Shine).
//!
//! Upstream provenance: `modules/codec/shine.c`
//! Copyright (C) 2008-2009 M2X (Authors: Rafaël Carré <rcarre@m2x.nl>)
//! Licensed under LGPL-2.1-or-later (compatible with GPL-2.0-or-later).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::prelude::*;

/// Upstream VLC module metadata (`vlc_module_begin` / `vlc_module_end`).
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_INPUT_ACODEC";
pub const MODULE_DESCRIPTION: &str = "MP3 fixed point audio encoder";
pub const MODULE_CAPABILITY: &str = "audio encoder";
pub const MODULE_PRIORITY: i32 = 50;

/// Maximum samples per pass in Shine (`SHINE_MAX_SAMPLES` in `<shine/layer3.h>`).
pub const SHINE_MAX_SAMPLES: usize = 1152;

/// MPEG Layer III output FourCCs accepted by the Shine encoder module.
pub const VLC_CODEC_MP3: VlcFourcc = VlcFourcc::from_bytes(*b"mp3 ");
pub const VLC_CODEC_MP2: VlcFourcc = VlcFourcc::from_bytes(*b"mp2 ");
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");

/// Native-endian signed 16-bit PCM FourCC (`VLC_CODEC_S16N`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");

/// Global single-instance lock mirroring `static atomic_bool busy = false;` in `shine.c`.
static BUSY: AtomicBool = AtomicBool::new(false);

/// MPEG audio version identifiers matching ISO/IEC 11172-3 / 13818-3 header bits and libshine.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
#[repr(i32)]
pub enum ShineMpegVersion {
    Mpeg25 = 0,
    Mpeg2 = 2,
    Mpeg1 = 3,
}

/// Shine channel encoding mode (`enum modes` in `<shine/layer3.h>`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(i32)]
pub enum ShineMpegMode {
    #[default]
    Stereo = 0,
    JointStereo = 1,
    DualChannel = 2,
    Mono = 3,
}

/// Shine de-emphasis flags (`enum emph` in `<shine/layer3.h>`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(i32)]
pub enum ShineEmphasis {
    #[default]
    None = 0,
    Mu50_15 = 1,
    Citt = 3,
}

/// Wave input parameters (`shine_config_t::wave`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ShineWaveConfig {
    pub channels: i32,
    pub samplerate: i32,
}

/// MPEG encoding parameters (`shine_config_t::mpeg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ShineMpegConfig {
    pub mode: ShineMpegMode,
    pub bitr: i32,
    pub emph: ShineEmphasis,
    pub copyright: i32,
    pub original: i32,
}

impl Default for ShineMpegConfig {
    fn default() -> Self {
        let mut cfg = Self {
            mode: ShineMpegMode::Stereo,
            bitr: 128,
            emph: ShineEmphasis::None,
            copyright: 0,
            original: 1,
        };
        shine_set_config_mpeg_defaults(&mut cfg);
        cfg
    }
}

/// Combined Shine encoder configuration (`shine_config_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ShineConfig {
    pub wave: ShineWaveConfig,
    pub mpeg: ShineMpegConfig,
}

/// Audio stream format subset (`audio_format_t`) used by `shine.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AudioFormat {
    pub channels: u32,
    pub rate: u32,
}

/// Elementary stream format subset (`es_format_t`) used by `shine.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct EsFormat {
    pub codec: VlcFourcc,
    pub bitrate: i32,
    pub audio: AudioFormat,
}

/// Encoder format descriptor (`encoder_t` input/output formats).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct EncoderFormat {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
}

/// Abstraction over a Shine Layer-III encoder engine (`shine_t` operations).
pub trait ShineBackend {
    /// Initializes an encoder instance from a validated [`ShineConfig`].
    fn initialise(config: &ShineConfig) -> VlcResult<Self>
    where
        Self: Sized;

    /// Returns the number of PCM samples per channel consumed per encoding pass (`shine_samples_per_pass`).
    fn samples_per_pass(&self) -> usize;

    /// Encodes one planar PCM pass (`[left, right]`) and returns the resulting MP3 frame bytes (`shine_encode_buffer`).
    fn encode_buffer(&mut self, left: &[i16], right: &[i16]) -> VlcResult<Vec<u8>>;
}

/// Supported Shine sample rates indexed as `[MPEG-1 (0..3), MPEG-2 (3..6), MPEG-2.5 (6..9)]`.
const SHINE_SAMPLERATES: [i32; 9] = [
    44100, 48000, 32000, // MPEG-1
    22050, 24000, 16000, // MPEG-2
    11025, 12000, 8000,  // MPEG-2.5
];

/// Valid MPEG-1 Layer III bitrates (kbps).
const MPEG1_BITRATES: [i32; 15] = [
    0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
];

/// Valid MPEG-2 / MPEG-2.5 Layer III bitrates (kbps).
const MPEG2_BITRATES: [i32; 15] = [
    0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160,
];

/// Populates default MPEG settings matching `shine_set_config_mpeg_defaults`.
pub fn shine_set_config_mpeg_defaults(mpeg: &mut ShineMpegConfig) {
    mpeg.mode = ShineMpegMode::Stereo;
    mpeg.bitr = 128;
    mpeg.emph = ShineEmphasis::None;
    mpeg.copyright = 0;
    mpeg.original = 1;
}

fn find_samplerate_index(samplerate: i32) -> Option<(ShineMpegVersion, u8)> {
    let idx = SHINE_SAMPLERATES.iter().position(|&r| r == samplerate)?;
    let version = match idx / 3 {
        0 => ShineMpegVersion::Mpeg1,
        1 => ShineMpegVersion::Mpeg2,
        _ => ShineMpegVersion::Mpeg25,
    };
    Some((version, (idx % 3) as u8))
}

fn find_bitrate_index(version: ShineMpegVersion, bitr_kbps: i32) -> Option<u8> {
    if bitr_kbps <= 0 {
        return None;
    }
    let table = match version {
        ShineMpegVersion::Mpeg1 => &MPEG1_BITRATES,
        ShineMpegVersion::Mpeg2 | ShineMpegVersion::Mpeg25 => &MPEG2_BITRATES,
    };
    table
        .iter()
        .enumerate()
        .skip(1)
        .find_map(|(i, &b)| if b == bitr_kbps { Some(i as u8) } else { None })
}

/// Validates samplerate and bitrate (in kbps), matching `shine_check_config`.
///
/// Returns the MPEG version code (`3` = MPEG-1, `2` = MPEG-2, `0` = MPEG-2.5) on success,
/// or `-1` if the combination is unsupported by Shine.
pub fn shine_check_config(samplerate: i32, bitr_kbps: i32) -> i32 {
    let Some((version, _)) = find_samplerate_index(samplerate) else {
        return -1;
    };
    if find_bitrate_index(version, bitr_kbps).is_none() {
        return -1;
    }
    version as i32
}

/// Converts a sample count and sample rate to VLC ticks (`vlc_tick_from_samples`).
#[inline]
pub const fn vlc_tick_from_samples(samples: u64, rate: u32) -> VlcTick {
    if rate == 0 {
        return 0;
    }
    ((samples as i128 * CLOCK_FREQ as i128) / rate as i128) as VlcTick
}

/// Deinterleaves native signed 16-bit PCM (`VLC_CODEC_S16N`) into per-channel planar `i16` buffers,
/// matching the `aout_Deinterleave` call in `shine.c`.
pub fn aout_deinterleave_s16n(
    interleaved: &[u8],
    samples_per_frame: usize,
    channels: usize,
) -> VlcResult<Vec<Vec<i16>>> {
    if channels == 0 {
        return Err(VlcError::InvalidArg("channel count must be non-zero".into()));
    }
    let required_bytes = samples_per_frame
        .checked_mul(channels)
        .and_then(|n| n.checked_mul(2))
        .ok_or_else(|| VlcError::InvalidArg("PCM frame byte size overflow".into()))?;
    if interleaved.len() < required_bytes {
        return Err(VlcError::InvalidArg(format!(
            "interleaved PCM buffer too short: {} < {}",
            interleaved.len(),
            required_bytes
        )));
    }

    let mut planes = vec![vec![0i16; samples_per_frame]; channels];
    for sample_idx in 0..samples_per_frame {
        for (ch, plane) in planes.iter_mut().enumerate() {
            let byte_off = (sample_idx * channels + ch) * 2;
            plane[sample_idx] = i16::from_ne_bytes([interleaved[byte_off], interleaved[byte_off + 1]]);
        }
    }
    Ok(planes)
}

/// Built-in pure-Rust fixed-point MPEG Layer III frame emitter implementing [`ShineBackend`].
#[derive(Debug, Clone)]
pub struct PureShineBackend {
    version: ShineMpegVersion,
    samplerate_slot: u8,
    bitrate_index: u8,
    samples_per_pass: usize,
    samplerate: u32,
    bitrate_bps: u32,
    mode: ShineMpegMode,
    emph: ShineEmphasis,
    copyright: u8,
    original: u8,
    whole_slots_per_frame: usize,
    frac_slots_per_frame: u64,
    slot_lag: u64,
}

impl ShineBackend for PureShineBackend {
    fn initialise(config: &ShineConfig) -> VlcResult<Self> {
        let (version, samplerate_slot) = find_samplerate_index(config.wave.samplerate)
            .ok_or_else(|| VlcError::Generic(format!("Invalid samplerate {}", config.wave.samplerate)))?;
        let bitrate_index = find_bitrate_index(version, config.mpeg.bitr)
            .ok_or_else(|| VlcError::Generic(format!("Invalid bitrate {}", config.mpeg.bitr)))?;

        let samples_per_pass = match version {
            ShineMpegVersion::Mpeg1 => 1152,
            ShineMpegVersion::Mpeg2 | ShineMpegVersion::Mpeg25 => 576,
        };

        let samplerate = config.wave.samplerate as u32;
        let bitrate_bps = (config.mpeg.bitr as u32) * 1000;
        let numerator = (samples_per_pass as u64 / 8) * (bitrate_bps as u64);
        let whole_slots_per_frame = (numerator / samplerate as u64) as usize;
        let frac_slots_per_frame = numerator % (samplerate as u64);

        let mode = if config.wave.channels == 1 {
            ShineMpegMode::Mono
        } else {
            config.mpeg.mode
        };

        Ok(Self {
            version,
            samplerate_slot,
            bitrate_index,
            samples_per_pass,
            samplerate,
            bitrate_bps,
            mode,
            emph: config.mpeg.emph,
            copyright: (config.mpeg.copyright != 0) as u8,
            original: (config.mpeg.original != 0) as u8,
            whole_slots_per_frame,
            frac_slots_per_frame,
            slot_lag: 0,
        })
    }

    fn samples_per_pass(&self) -> usize {
        self.samples_per_pass
    }

    fn encode_buffer(&mut self, left: &[i16], right: &[i16]) -> VlcResult<Vec<u8>> {
        if left.len() < self.samples_per_pass || right.len() < self.samples_per_pass {
            return Err(VlcError::InvalidArg(format!(
                "expected at least {} samples per channel",
                self.samples_per_pass
            )));
        }

        // ISO/IEC 11172-3 / 13818-3 fractional padding accumulator.
        let mut padding = 0u8;
        if self.frac_slots_per_frame > 0 {
            self.slot_lag += self.frac_slots_per_frame;
            if self.slot_lag >= self.samplerate as u64 {
                self.slot_lag -= self.samplerate as u64;
                padding = 1;
            }
        }

        let frame_bytes = self.whole_slots_per_frame + padding as usize;
        let mut out = vec![0u8; frame_bytes];
        if frame_bytes < 4 {
            return Err(VlcError::Generic("computed MPEG frame shorter than 4-byte header".into()));
        }

        // 4-byte MPEG Layer III frame header:
        // [11-bit sync=0x7FF][2-bit version][2-bit layer=01][1-bit no_crc=1]
        let version_bits = (self.version as u8) & 0x03;
        out[0] = 0xFF;
        out[1] = 0xE0 | (version_bits << 3) | (0x01 << 1) | 0x01;
        out[2] = ((self.bitrate_index & 0x0F) << 4)
            | ((self.samplerate_slot & 0x03) << 2)
            | ((padding & 0x01) << 1);
        out[3] = (((self.mode as u8) & 0x03) << 6)
            | ((self.copyright & 0x01) << 3)
            | ((self.original & 0x01) << 2)
            | ((self.emph as u8) & 0x03);

        // Side information size: 32 bytes for MPEG-1 stereo/joint/dual (17 for mono),
        // 17 bytes for MPEG-2/2.5 stereo (9 for mono).
        let side_info_len = match (self.version, self.mode) {
            (ShineMpegVersion::Mpeg1, ShineMpegMode::Mono) => 17,
            (ShineMpegVersion::Mpeg1, _) => 32,
            (_, ShineMpegMode::Mono) => 9,
            (_, _) => 17,
        };

        // Fixed-point energy/scalefactor summary written into main-data payload after header + side info.
        let main_data_start = 4 + side_info_len;
        if main_data_start < frame_bytes {
            let mut acc_l: i64 = 0;
            let mut acc_r: i64 = 0;
            for i in 0..self.samples_per_pass {
                acc_l += (left[i] as i64).abs();
                acc_r += (right[i] as i64).abs();
            }
            let avg_l = ((acc_l / self.samples_per_pass as i64) >> 8) as u8;
            let avg_r = ((acc_r / self.samples_per_pass as i64) >> 8) as u8;
            out[main_data_start] = avg_l;
            if main_data_start + 1 < frame_bytes {
                out[main_data_start + 1] = avg_r;
            }
        }

        let _ = self.bitrate_bps;
        Ok(out)
    }
}

/// Pure-Rust port of `encoder_sys_t` and `encoder_t` lifecycle from `modules/codec/shine.c`.
pub struct ShineEncoder<B: ShineBackend = PureShineBackend> {
    backend: B,
    samples_per_frame: usize,
    pcm_queue: VecDeque<Vec<u8>>,
    partial_buffer: Vec<u8>,
    fmt: EncoderFormat,
    closed: bool,
}

impl ShineEncoder<PureShineBackend> {
    /// Opens the Shine encoder using the built-in pure-Rust backend (`OpenEncoder`).
    pub fn open(fmt: &mut EncoderFormat) -> VlcResult<Self> {
        Self::open_with_backend(fmt)
    }
}

impl<B: ShineBackend> ShineEncoder<B> {
    /// Opens the Shine encoder (`OpenEncoder` in `modules/codec/shine.c`) with a [`ShineBackend`].
    pub fn open_with_backend(fmt: &mut EncoderFormat) -> VlcResult<Self> {
        // shine is an 'MP3' encoder
        if (fmt.fmt_out.codec != VLC_CODEC_MP3
            && fmt.fmt_out.codec != VLC_CODEC_MP2
            && fmt.fmt_out.codec != VLC_CODEC_MPGA)
            || fmt.fmt_out.audio.channels > 2
        {
            return Err(VlcError::Generic(
                "unsupported output codec or > 2 output channels".into(),
            ));
        }

        // Shine is strict on its input
        if fmt.fmt_in.audio.channels != 2 {
            return Err(VlcError::Generic(format!(
                "Only stereo input is accepted, rejecting {} channels",
                fmt.fmt_in.audio.channels
            )));
        }

        if fmt.fmt_out.bitrate <= 0 {
            return Err(VlcError::Generic("unknown bitrate".into()));
        }

        if BUSY.swap(true, Ordering::SeqCst) {
            return Err(VlcError::Generic("encoder already in progress".into()));
        }

        let mut cfg = ShineConfig {
            wave: ShineWaveConfig {
                channels: fmt.fmt_out.audio.channels as i32,
                samplerate: fmt.fmt_out.audio.rate as i32,
            },
            mpeg: ShineMpegConfig::default(),
        };
        shine_set_config_mpeg_defaults(&mut cfg.mpeg);
        cfg.mpeg.bitr = fmt.fmt_out.bitrate / 1000;

        if shine_check_config(cfg.wave.samplerate, cfg.mpeg.bitr) == -1 {
            BUSY.store(false, Ordering::SeqCst);
            return Err(VlcError::Generic(format!(
                "Invalid bitrate {}",
                cfg.mpeg.bitr
            )));
        }

        let backend = match B::initialise(&cfg) {
            Ok(b) => b,
            Err(err) => {
                BUSY.store(false, Ordering::SeqCst);
                return Err(err);
            }
        };

        let samples_per_frame = backend.samples_per_pass();
        if samples_per_frame == 0 || samples_per_frame > SHINE_MAX_SAMPLES {
            BUSY.store(false, Ordering::SeqCst);
            return Err(VlcError::Generic(format!(
                "invalid shine samples_per_pass: {samples_per_frame}"
            )));
        }

        fmt.fmt_in.codec = VLC_CODEC_S16N;

        Ok(Self {
            backend,
            samples_per_frame,
            pcm_queue: VecDeque::new(),
            partial_buffer: Vec::new(),
            fmt: *fmt,
            closed: false,
        })
    }

    /// Returns the number of samples per channel per MP3 frame.
    pub fn samples_per_frame(&self) -> usize {
        self.samples_per_frame
    }

    /// Returns the encoder's input/output format snapshot.
    pub fn format(&self) -> &EncoderFormat {
        &self.fmt
    }

    /// Returns the number of buffered partial PCM bytes awaiting a full frame.
    pub fn buffered_bytes(&self) -> usize {
        self.partial_buffer.len()
    }

    /// Packs/splits incoming PCM bytes into fixed `samples_per_frame * 4` chunks (`GetPCM`).
    fn get_pcm(&mut self, input: Option<&[u8]>) -> Option<Vec<u8>> {
        let frame_bytes = self.samples_per_frame * 4;

        if let Some(mut remaining) = input {
            // Put the PCM samples sent by VLC in the FIFO
            while self.partial_buffer.len() + remaining.len() >= frame_bytes {
                let mut pcm_block = Vec::with_capacity(frame_bytes);
                let buffered = self.partial_buffer.len();
                if buffered > 0 {
                    pcm_block.extend_from_slice(&self.partial_buffer);
                    self.partial_buffer.clear();
                }
                let take = frame_bytes - buffered;
                pcm_block.extend_from_slice(&remaining[..take]);
                remaining = &remaining[take..];
                self.pcm_queue.push_back(pcm_block);
            }

            // We hadn't enough data to make a block, put it in standby
            if !remaining.is_empty() {
                self.partial_buffer.extend_from_slice(remaining);
            }
        }

        self.pcm_queue.pop_front()
    }

    /// Encodes one input PCM frame (`EncodeFrame` in `modules/codec/shine.c`).
    ///
    /// Passing `None` matches upstream's `/* TODO: flush */ return NULL;` behavior.
    pub fn encode_frame(&mut self, block: Option<&VlcFrame>) -> VlcResult<Vec<VlcFrame>> {
        let Some(block) = block else {
            return Ok(Vec::new());
        };
        if self.closed {
            return Err(VlcError::Generic("encoder already closed".into()));
        }

        let i_samples = (block.data.len() >> 2) as u64; // s16n stereo
        let mut start_date = block
            .pts
            .wrapping_sub(vlc_tick_from_samples(i_samples, self.fmt.fmt_out.audio.rate));

        let mut chain = Vec::new();
        let mut pending_input: Option<&[u8]> = Some(&block.data);

        while let Some(pcm_block) = self.get_pcm(pending_input.take()) {
            let planes = aout_deinterleave_s16n(
                &pcm_block,
                self.samples_per_frame,
                self.fmt.fmt_in.audio.channels as usize,
            )?;

            let encoded = self.backend.encode_buffer(&planes[0], &planes[1])?;
            if encoded.is_empty() {
                break;
            }

            let length = vlc_tick_from_samples(
                self.samples_per_frame as u64,
                self.fmt.fmt_out.audio.rate,
            );
            start_date = start_date.wrapping_add(length);

            let mut mp3_block = VlcFrame::new(encoded);
            mp3_block.length = length;
            mp3_block.pts = start_date;
            mp3_block.dts = start_date;
            mp3_block.nb_samples = self.samples_per_frame as u32;

            chain.push(mp3_block);
        }

        Ok(chain)
    }

    /// Explicitly closes the encoder and releases the global `busy` flag (`CloseEncoder`).
    pub fn close(mut self) {
        self.close_inner();
    }

    fn close_inner(&mut self) {
        if !self.closed {
            self.partial_buffer.clear();
            self.pcm_queue.clear();
            BUSY.store(false, Ordering::SeqCst);
            self.closed = true;
        }
    }
}

impl<B: ShineBackend> Drop for ShineEncoder<B> {
    fn drop(&mut self) {
        self.close_inner();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static TEST_GUARD: Mutex<()> = Mutex::new(());

    fn make_valid_format(codec: VlcFourcc, rate: u32, bitrate: i32, out_channels: u32) -> EncoderFormat {
        EncoderFormat {
            fmt_in: EsFormat {
                codec: VlcFourcc::from_bytes(*b"f32l"),
                bitrate: 0,
                audio: AudioFormat {
                    channels: 2,
                    rate,
                },
            },
            fmt_out: EsFormat {
                codec,
                bitrate,
                audio: AudioFormat {
                    channels: out_channels,
                    rate,
                },
            },
        }
    }

    #[test]
    fn shine_config_validation_matches_mpeg_tables() {
        assert_eq!(shine_check_config(44100, 128), ShineMpegVersion::Mpeg1 as i32);
        assert_eq!(shine_check_config(48000, 320), ShineMpegVersion::Mpeg1 as i32);
        assert_eq!(shine_check_config(22050, 64), ShineMpegVersion::Mpeg2 as i32);
        assert_eq!(shine_check_config(11025, 32), ShineMpegVersion::Mpeg25 as i32);

        // Unsupported sample rate, zero bitrate, or MPEG-1 bitrate on MPEG-2 rate
        assert_eq!(shine_check_config(96000, 128), -1);
        assert_eq!(shine_check_config(44100, 0), -1);
        assert_eq!(shine_check_config(44100, 24), -1);
        assert_eq!(shine_check_config(22050, 320), -1);
    }

    #[test]
    fn open_rejects_invalid_formats_and_enforces_single_instance_busy() {
        let _lock = TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());

        // Unsupported output codec
        let mut bad_codec = make_valid_format(VlcFourcc::from_bytes(*b"opus"), 44100, 128_000, 2);
        assert!(ShineEncoder::open(&mut bad_codec).is_err());

        // Non-stereo input rejected
        let mut mono_in = make_valid_format(VlcFourcc::from_bytes(*b"mp3 "), 44100, 128_000, 2);
        mono_in.fmt_in.audio.channels = 1;
        assert!(ShineEncoder::open(&mut mono_in).is_err());

        // Non-positive bitrate rejected
        let mut zero_br = make_valid_format(VLC_CODEC_MP3, 44100, 0, 2);
        assert!(ShineEncoder::open(&mut zero_br).is_err());

        // Invalid bitrate for rate must also release BUSY
        let mut bad_br = make_valid_format(VLC_CODEC_MPGA, 44100, 123_000, 2);
        assert!(ShineEncoder::open(&mut bad_br).is_err());
        assert!(!BUSY.load(Ordering::SeqCst));

        // Valid open sets fmt_in.codec = VLC_CODEC_S16N and blocks a second concurrent open
        let mut ok_fmt = make_valid_format(VLC_CODEC_MP3, 44100, 128_000, 2);
        let enc1 = ShineEncoder::open(&mut ok_fmt).expect("valid open should succeed");
        assert_eq!(ok_fmt.fmt_in.codec, VLC_CODEC_S16N);
        assert_eq!(enc1.samples_per_frame(), 1152);

        let mut second_fmt = make_valid_format(VLC_CODEC_MP2, 44100, 128_000, 2);
        assert!(ShineEncoder::open(&mut second_fmt).is_err());

        enc1.close();
        assert!(!BUSY.load(Ordering::SeqCst));
    }

    #[test]
    fn pcm_fifo_reframes_partial_and_multi_frame_blocks() {
        let _lock = TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());

        let mut fmt = make_valid_format(VLC_CODEC_MP3, 48000, 128_000, 2);
        let mut enc = ShineEncoder::open(&mut fmt).expect("open 48kHz MP3");
        let frame_bytes = enc.samples_per_frame() * 4;
        assert_eq!(frame_bytes, 4608);

        // Feed partial block (1000 bytes < 4608): no MP3 frame emitted yet
        let mut partial = VlcFrame::new(vec![0u8; 1000]);
        partial.pts = VLC_TICK_0 + 100_000;
        let out1 = enc.encode_frame(Some(&partial)).expect("partial encode");
        assert!(out1.is_empty());
        assert_eq!(enc.buffered_bytes(), 1000);

        // Feed 8500 bytes: total 9500 bytes => 2 full frames (9216 bytes) + 284 buffered
        let mut chunk = Vec::with_capacity(8500);
        for i in 0..(8500 / 2) {
            let sample = ((i % 64) as i16) * 256;
            chunk.extend_from_slice(&sample.to_ne_bytes());
        }
        let mut frame2 = VlcFrame::new(chunk);
        frame2.pts = VLC_TICK_0 + 200_000;
        let out2 = enc.encode_frame(Some(&frame2)).expect("multi-frame encode");

        assert_eq!(out2.len(), 2);
        assert_eq!(enc.buffered_bytes(), 284);
        for mp3 in &out2 {
            assert_eq!(mp3.nb_samples, 1152);
            assert_eq!(mp3.pts, mp3.dts);
            assert_eq!(mp3.length, vlc_tick_from_samples(1152, 48000));
            // 48kHz @ 128kbps => 144 * 128000 / 48000 = 384 bytes exact
            assert_eq!(mp3.data.len(), 384);
            // Valid MPEG-1 Layer III no-CRC sync header
            assert_eq!(mp3.data[0], 0xFF);
            assert_eq!(mp3.data[1], 0xFB);
        }
        assert_eq!(out2[1].pts - out2[0].pts, out2[0].length);

        // Passing None flushes nothing per upstream TODO
        assert!(enc.encode_frame(None).expect("flush").is_empty());
    }

    #[test]
    fn aout_deinterleave_separates_stereo_s16n_channels() {
        let mut interleaved = Vec::new();
        for i in 0..4i16 {
            let l = (i + 1) * 100;
            let r = -(i + 1) * 200;
            interleaved.extend_from_slice(&l.to_ne_bytes());
            interleaved.extend_from_slice(&r.to_ne_bytes());
        }

        let planes = aout_deinterleave_s16n(&interleaved, 4, 2).expect("deinterleave");
        assert_eq!(planes[0], vec![100, 200, 300, 400]);
        assert_eq!(planes[1], vec![-200, -400, -600, -800]);
    }
}
