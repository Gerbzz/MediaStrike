//! Pure-Rust port of `videolan/vlc` `modules/demux/rawaud.c` (`Raw audio demuxer`).
//!
//! Original C module:
//! - Upstream path: `modules/demux/rawaud.c`
//! - Copyright (C) 2009 VLC authors and VideoLAN
//! - Authors: Jarmo Torvinen <jarmo.torvinen@jutel.fi>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::io::{Read, Seek, SeekFrom};

use crate::prelude::*;

/// Module descriptor metadata matching `vlc_module_begin()` in `modules/demux/rawaud.c`.
pub const MODULE_SHORTNAME: &str = "Raw Audio";
pub const MODULE_DESCRIPTION: &str = "Raw audio demuxer";
pub const MODULE_CAPABILITY: &str = "demux";
pub const MODULE_SCORE: i32 = 0;
pub const MODULE_SHORTCUT: &str = "rawaud";

/// Option text descriptions matching `modules/demux/rawaud.c`.
pub const SAMPLERATE_TEXT: &str = "Audio samplerate (Hz)";
pub const SAMPLERATE_LONGTEXT: &str = "Audio sample rate in Hertz. Default is 48000 Hz.";
pub const CHANNELS_TEXT: &str = "Audio channels";
pub const CHANNELS_LONGTEXT: &str = "Audio channels in input stream. Default is 2 (stereo).";
pub const FOURCC_TEXT: &str = "FOURCC code of raw input format";
pub const FOURCC_LONGTEXT: &str =
    "FOURCC code of the raw input format. This is a four character string.";
pub const LANG_TEXT: &str = "Forces the audio language";
pub const LANG_LONGTEXT: &str =
    "Forces the audio language for the output mux. Three letter ISO639 code. Default is 'eng'.";

/// Default FourCC matching `#ifdef WORDS_BIGENDIAN` in `modules/demux/rawaud.c`.
#[cfg(target_endian = "big")]
pub const FOURCC_DEFAULT: &str = "s16b";
#[cfg(not(target_endian = "big"))]
pub const FOURCC_DEFAULT: &str = "s16l";

/// Option defaults and valid ranges from `vlc_module_begin()` and `Open()`.
pub const RAWAUD_CHANNELS_DEFAULT: u32 = 2;
pub const RAWAUD_CHANNELS_MIN: u32 = 1;
pub const RAWAUD_CHANNELS_MAX: u32 = 32;
pub const RAWAUD_SAMPLERATE_DEFAULT: u32 = 48_000;
pub const RAWAUD_SAMPLERATE_MIN: u32 = 1;
pub const RAWAUD_SAMPLERATE_MAX: u32 = 384_000;
pub const RAWAUD_LANG_DEFAULT: &str = "eng";
pub const RAWAUD_MAX_BITRATE: u64 = 50_000_000;
pub const DEFAULT_PTS_DELAY: VlcTick = vlc_tick_from_ms(300);

/// FourCC codec constants matching `include/vlc_fourcc.h` and `modules/demux/rawaud.c`.
pub const VLC_CODEC_F64L: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
pub const VLC_CODEC_F64B: VlcFourcc = VlcFourcc::from_bytes(*b"f64b");
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const VLC_CODEC_S32B: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");
pub const VLC_CODEC_S24L: VlcFourcc = VlcFourcc::from_bytes(*b"s24l");
pub const VLC_CODEC_S24B: VlcFourcc = VlcFourcc::from_bytes(*b"s24b");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
pub const VLC_CODEC_S8: VlcFourcc = VlcFourcc::from_bytes(*b"s8  ");
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");

#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64B;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64L;

#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32B;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;

#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16B;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;

#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16I: VlcFourcc = VLC_CODEC_S16L;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_S16I: VlcFourcc = VLC_CODEC_S16B;

#[cfg(target_endian = "big")]
pub const VLC_CODEC_S24N: VlcFourcc = VLC_CODEC_S24B;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_S24N: VlcFourcc = VLC_CODEC_S24L;

#[cfg(target_endian = "big")]
pub const VLC_CODEC_S24I: VlcFourcc = VLC_CODEC_S24L;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_S24I: VlcFourcc = VLC_CODEC_S24B;

#[cfg(target_endian = "big")]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32B;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32L;

#[cfg(target_endian = "big")]
pub const VLC_CODEC_S32I: VlcFourcc = VLC_CODEC_S32L;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_S32I: VlcFourcc = VLC_CODEC_S32B;

/// Demuxer return codes matching `VLC_DEMUXER_*` in `include/vlc_demux.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
#[repr(i32)]
pub enum DemuxStatus {
    Error = -1,
    Eof = 0,
    Success = 1,
}

/// Resolves a 4-character FourCC string into an audio codec FourCC,
/// matching `vlc_fourcc_GetCodecFromString(AUDIO_ES, psz_fourcc)`.
pub fn vlc_fourcc_get_codec_from_string(category: EsCategory, psz_fourcc: &str) -> Option<VlcFourcc> {
    let bytes = psz_fourcc.as_bytes();
    if bytes.len() != 4 {
        return None;
    }
    let raw = VlcFourcc::from_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    if category != EsCategory::Audio && category != EsCategory::Unknown {
        return Some(raw);
    }

    match bytes {
        b"fl32" => Some(VLC_CODEC_FL32),
        b"fl64" => Some(VLC_CODEC_FL64),
        b"s16n" => Some(VLC_CODEC_S16N),
        b"s16i" => Some(VLC_CODEC_S16I),
        b"s24n" => Some(VLC_CODEC_S24N),
        b"s24i" => Some(VLC_CODEC_S24I),
        b"s32n" => Some(VLC_CODEC_S32N),
        b"s32i" => Some(VLC_CODEC_S32I),
        _ => Some(raw),
    }
}

/// Returns the bits-per-sample for a supported raw audio FourCC codec.
pub fn bits_per_sample_for_codec(codec: VlcFourcc) -> VlcResult<u32> {
    match codec {
        c if c == VLC_CODEC_FL64 => Ok(64),
        c if c == VLC_CODEC_FL32 || c == VLC_CODEC_S32L || c == VLC_CODEC_S32B => Ok(32),
        c if c == VLC_CODEC_S24L || c == VLC_CODEC_S24B => Ok(24),
        c if c == VLC_CODEC_S16L || c == VLC_CODEC_S16B => Ok(16),
        c if c == VLC_CODEC_S8 || c == VLC_CODEC_U8 => Ok(8),
        other => Err(VlcError::Generic(format!("unknown fourcc format {other}"))),
    }
}

/// Audio elementary stream parameters (`audio_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioFormat {
    pub channels: u32,
    pub rate: u32,
    pub bits_per_sample: u32,
}

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
    pub bitrate: u32,
    pub language: String,
    pub audio: AudioFormat,
}

/// Drift-free rational timestamp accumulator (`date_t` in `include/vlc_tick.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcDate {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl VlcDate {
    /// Initializes a `date_t` with rational tick frequency `divider_num / divider_den`.
    pub fn init(divider_num: u32, divider_den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num: divider_num.max(1),
            divider_den: divider_den.max(1),
            remainder: 0,
        }
    }

    /// Sets the current timestamp (`date_Set`).
    pub fn set(&mut self, new_date: VlcTick) {
        self.date = new_date;
        self.remainder = 0;
    }

    /// Returns the current timestamp (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Advances the timestamp by `nb_samples` (`date_Increment`) and returns the new value.
    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID {
            return VLC_TICK_INVALID;
        }
        let num = self.divider_num as u128;
        let den = self.divider_den as u128;
        let total = (nb_samples as u128) * (CLOCK_FREQ as u128) * den + (self.remainder as u128);
        let ticks = (total / num) as i64;
        self.remainder = (total % num) as u32;
        self.date = self.date.saturating_add(ticks);
        self.date
    }
}

/// Configuration options corresponding to `rawaud-*` VLC module variables.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RawAudConfig {
    pub channels: u32,
    pub samplerate: u32,
    pub fourcc: String,
    pub lang: String,
}

impl Default for RawAudConfig {
    fn default() -> Self {
        Self {
            channels: RAWAUD_CHANNELS_DEFAULT,
            samplerate: RAWAUD_SAMPLERATE_DEFAULT,
            fourcc: FOURCC_DEFAULT.to_string(),
            lang: RAWAUD_LANG_DEFAULT.to_string(),
        }
    }
}

/// Internal state matching `demux_sys_t` in `modules/demux/rawaud.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DemuxSys {
    pub es_id: usize,
    pub fmt: EsFormat,
    pub frame_size: usize,
    pub frame_samples: u32,
    pub seek_step: usize,
    pub pts: VlcDate,
}

/// Emitted elementary stream packet and PCR from `Demux()`.
#[derive(Debug, Clone, PartialEq)]
pub struct RawAudPacket {
    pub es_id: usize,
    pub pcr: VlcTick,
    pub frame: VlcFrame,
}

/// Control queries handled via `demux_vaControlHelper` in `Control()`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxQuery {
    CanSeek,
    CanPause,
    CanControlPace,
    GetPtsDelay,
    GetPosition,
    SetPosition(f64),
    GetLength,
    GetTime,
    SetTime(VlcTick),
}

/// Result of a `Control()` query.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControlResponse {
    Bool(bool),
    Tick(VlcTick),
    Position(f64),
    Ack,
}

/// Raw audio demuxer (`modules/demux/rawaud.c`).
pub struct RawAudDemuxer<R> {
    stream: R,
    stream_size: Option<u64>,
    can_seek: bool,
    sys: DemuxSys,
}

impl<R: Read + Seek> RawAudDemuxer<R> {
    /// Opens and initializes the raw audio demuxer (`Open` in `modules/demux/rawaud.c`).
    pub fn open(mut stream: R, config: RawAudConfig) -> VlcResult<Self> {
        let stream_size = stream_byte_len(&mut stream);
        Self::open_with_caps(stream, stream_size, true, config)
    }

    /// Opens the raw audio demuxer with explicit stream size and seekability flags.
    pub fn open_with_caps(
        stream: R,
        stream_size: Option<u64>,
        can_seek: bool,
        config: RawAudConfig,
    ) -> VlcResult<Self> {
        let codec = vlc_fourcc_get_codec_from_string(EsCategory::Audio, &config.fourcc)
            .ok_or_else(|| {
                VlcError::Generic("rawaud-fourcc must be a 4 character string".to_string())
            })?;

        let bits_per_sample = bits_per_sample_for_codec(codec)?;

        if !(RAWAUD_CHANNELS_MIN..=RAWAUD_CHANNELS_MAX).contains(&config.channels) {
            return Err(VlcError::InvalidArg(format!(
                "rawaud-channels {} out of range ({}..={})",
                config.channels, RAWAUD_CHANNELS_MIN, RAWAUD_CHANNELS_MAX
            )));
        }
        if !(RAWAUD_SAMPLERATE_MIN..=RAWAUD_SAMPLERATE_MAX).contains(&config.samplerate) {
            return Err(VlcError::InvalidArg(format!(
                "rawaud-samplerate {} out of range ({}..={})",
                config.samplerate, RAWAUD_SAMPLERATE_MIN, RAWAUD_SAMPLERATE_MAX
            )));
        }

        let bitrate_u64 = (config.samplerate as u64)
            .saturating_mul(config.channels as u64)
            .saturating_mul(bits_per_sample as u64);
        if bitrate_u64 > RAWAUD_MAX_BITRATE {
            return Err(VlcError::Generic("invalid bitrate".to_string()));
        }
        let bitrate = bitrate_u64 as u32;

        let fmt = EsFormat {
            category: EsCategory::Audio,
            codec,
            id: 0,
            bitrate,
            language: config.lang,
            audio: AudioFormat {
                channels: config.channels,
                rate: config.samplerate,
                bits_per_sample,
            },
        };

        let mut pts = VlcDate::init(fmt.audio.rate, 1);
        pts.set(VLC_TICK_0);

        // Calculate 50ms frame size/time (`__MAX(i_rate / 20, 1)`).
        let frame_samples = (fmt.audio.rate / 20).max(1);
        let seek_step = (fmt.audio.channels as usize)
            * ((fmt.audio.bits_per_sample as usize + 7) / 8);
        let frame_size = (frame_samples as usize) * seek_step;

        Ok(Self {
            stream,
            stream_size,
            can_seek,
            sys: DemuxSys {
                es_id: 0,
                fmt,
                frame_size,
                frame_samples,
                seek_step,
                pts,
            },
        })
    }

    /// Returns a read-only reference to the internal `DemuxSys` state.
    pub const fn sys(&self) -> &DemuxSys {
        &self.sys
    }

    /// Reads and demuxes one raw audio frame (`Demux` in `modules/demux/rawaud.c`).
    ///
    /// Returns `Ok(None)` on EOF (`VLC_DEMUXER_EOF`), or `Ok(Some(packet))` on success
    /// (`VLC_DEMUXER_SUCCESS`).
    pub fn demux_step(&mut self) -> VlcResult<Option<RawAudPacket>> {
        let data = read_stream_block(&mut self.stream, self.sys.frame_size)?;
        if data.is_empty() {
            return Ok(None);
        }

        let current_pts = self.sys.pts.get();
        let actual_samples = (data.len() / self.sys.seek_step) as u32;
        let next_pts = self.sys.pts.increment(self.sys.frame_samples);

        let mut frame = VlcFrame::new(data);
        frame.pts = current_pts;
        frame.dts = current_pts;
        frame.length = next_pts.saturating_sub(current_pts);
        frame.nb_samples = actual_samples;

        Ok(Some(RawAudPacket {
            es_id: self.sys.es_id,
            pcr: current_pts,
            frame,
        }))
    }

    /// Drains the entire stream into demuxed packets until EOF.
    pub fn demux_all(&mut self) -> VlcResult<Vec<RawAudPacket>> {
        let mut packets = Vec::new();
        while let Some(pkt) = self.demux_step()? {
            packets.push(pkt);
        }
        Ok(packets)
    }

    /// Handles demuxer control queries (`Control` via `demux_vaControlHelper` in `modules/demux/rawaud.c`).
    pub fn control(&mut self, query: DemuxQuery) -> VlcResult<DemuxControlResponse> {
        demux_va_control_helper(
            &mut self.stream,
            self.stream_size,
            self.can_seek,
            0,
            None,
            self.sys.fmt.bitrate,
            self.sys.seek_step,
            query,
        )
    }

    /// Releases the demuxer (`Close` in `modules/demux/rawaud.c`) and returns the inner stream.
    pub fn close(self) -> R {
        self.stream
    }
}

/// Emulates `vlc_stream_Block(s, i_size)`: reads up to `size` bytes, returning a
/// shorter buffer only on EOF (or an empty buffer if already at EOF).
fn read_stream_block<R: Read>(stream: &mut R, size: usize) -> VlcResult<Vec<u8>> {
    let mut buf = vec![0u8; size];
    let mut total = 0usize;
    while total < size {
        match stream.read(&mut buf[total..]) {
            Ok(0) => break,
            Ok(n) => total += n,
            Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(VlcError::Io(err.to_string())),
        }
    }
    buf.truncate(total);
    Ok(buf)
}

fn stream_byte_len<S: Seek>(stream: &mut S) -> Option<u64> {
    let cur = stream.stream_position().ok()?;
    let end = stream.seek(SeekFrom::End(0)).ok()?;
    let _ = stream.seek(SeekFrom::Start(cur)).ok()?;
    Some(end)
}

/// Pure-Rust port of `demux_vaControlHelper` used by `Control()` in `modules/demux/rawaud.c`.
#[allow(clippy::too_many_arguments)]
pub fn demux_va_control_helper<S: Seek>(
    stream: &mut S,
    stream_size: Option<u64>,
    can_seek: bool,
    i_start: u64,
    i_end: Option<u64>,
    i_bitrate: u32,
    i_align: usize,
    query: DemuxQuery,
) -> VlcResult<DemuxControlResponse> {
    let effective_end = i_end.or(stream_size);

    match query {
        DemuxQuery::CanSeek => Ok(DemuxControlResponse::Bool(can_seek)),
        DemuxQuery::CanPause => Ok(DemuxControlResponse::Bool(can_seek)),
        DemuxQuery::CanControlPace => Ok(DemuxControlResponse::Bool(can_seek)),
        DemuxQuery::GetPtsDelay => Ok(DemuxControlResponse::Tick(DEFAULT_PTS_DELAY)),
        DemuxQuery::GetPosition => {
            let Some(end) = effective_end else {
                return Ok(DemuxControlResponse::Position(0.0));
            };
            if end <= i_start {
                return Ok(DemuxControlResponse::Position(0.0));
            }
            let pos = stream
                .stream_position()
                .map_err(|e| VlcError::Io(e.to_string()))?;
            let clamped = pos.saturating_sub(i_start).min(end - i_start);
            Ok(DemuxControlResponse::Position(
                clamped as f64 / (end - i_start) as f64,
            ))
        }
        DemuxQuery::SetPosition(f) => {
            if !can_seek {
                return Err(VlcError::Unsupported("stream is not seekable".to_string()));
            }
            let Some(end) = effective_end else {
                return Err(VlcError::Generic("unknown stream length".to_string()));
            };
            if end <= i_start {
                return Err(VlcError::Generic("empty stream range".to_string()));
            }
            let ratio = f.clamp(0.0, 1.0);
            let span = end - i_start;
            let mut offset = ((span as f64) * ratio) as u64;
            let align = (i_align.max(1)) as u64;
            offset = (offset / align) * align;
            let target = i_start.saturating_add(offset).min(end);
            stream
                .seek(SeekFrom::Start(target))
                .map_err(|e| VlcError::Io(e.to_string()))?;
            Ok(DemuxControlResponse::Ack)
        }
        DemuxQuery::GetLength => {
            let Some(end) = effective_end else {
                return Ok(DemuxControlResponse::Tick(0));
            };
            if i_bitrate == 0 || end <= i_start {
                return Ok(DemuxControlResponse::Tick(0));
            }
            let bytes = end - i_start;
            let length_ticks = ((bytes as u128) * 8 * (CLOCK_FREQ as u128)) / (i_bitrate as u128);
            Ok(DemuxControlResponse::Tick(length_ticks as VlcTick))
        }
        DemuxQuery::GetTime => {
            if i_bitrate == 0 {
                return Ok(DemuxControlResponse::Tick(0));
            }
            let pos = stream
                .stream_position()
                .map_err(|e| VlcError::Io(e.to_string()))?;
            let bytes = pos.saturating_sub(i_start);
            let time_ticks = ((bytes as u128) * 8 * (CLOCK_FREQ as u128)) / (i_bitrate as u128);
            Ok(DemuxControlResponse::Tick(time_ticks as VlcTick))
        }
        DemuxQuery::SetTime(time) => {
            if !can_seek {
                return Err(VlcError::Unsupported("stream is not seekable".to_string()));
            }
            if i_bitrate == 0 || time < 0 {
                return Err(VlcError::InvalidArg("invalid seek time or bitrate".to_string()));
            }
            let mut offset = (((time as u128) * (i_bitrate as u128)) / (8 * (CLOCK_FREQ as u128))) as u64;
            let align = (i_align.max(1)) as u64;
            offset = (offset / align) * align;
            let mut target = i_start.saturating_add(offset);
            if let Some(end) = effective_end {
                target = target.min(end);
            }
            stream
                .seek(SeekFrom::Start(target))
                .map_err(|e| VlcError::Io(e.to_string()))?;
            Ok(DemuxControlResponse::Ack)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn test_fourcc_resolution_and_bits_per_sample() {
        assert_eq!(
            bits_per_sample_for_codec(
                vlc_fourcc_get_codec_from_string(EsCategory::Audio, "fl64").unwrap()
            )
            .unwrap(),
            64
        );
        assert_eq!(
            bits_per_sample_for_codec(
                vlc_fourcc_get_codec_from_string(EsCategory::Audio, "fl32").unwrap()
            )
            .unwrap(),
            32
        );
        assert_eq!(
            bits_per_sample_for_codec(
                vlc_fourcc_get_codec_from_string(EsCategory::Audio, "s24l").unwrap()
            )
            .unwrap(),
            24
        );
        assert_eq!(
            bits_per_sample_for_codec(
                vlc_fourcc_get_codec_from_string(EsCategory::Audio, "s16b").unwrap()
            )
            .unwrap(),
            16
        );
        assert_eq!(
            bits_per_sample_for_codec(
                vlc_fourcc_get_codec_from_string(EsCategory::Audio, "u8  ").unwrap()
            )
            .unwrap(),
            8
        );
        assert!(vlc_fourcc_get_codec_from_string(EsCategory::Audio, "s16").is_none());
        assert!(bits_per_sample_for_codec(VlcFourcc::from_bytes(*b"mp4a")).is_err());
    }

    #[test]
    fn test_open_frame_geometry_and_bitrate_validation() {
        let cursor = Cursor::new(Vec::<u8>::new());
        let demux = RawAudDemuxer::open(cursor, RawAudConfig::default()).unwrap();
        let sys = demux.sys();
        assert_eq!(sys.fmt.audio.channels, 2);
        assert_eq!(sys.fmt.audio.rate, 48_000);
        assert_eq!(sys.fmt.audio.bits_per_sample, 16);
        assert_eq!(sys.fmt.bitrate, 1_536_000);
        assert_eq!(sys.frame_samples, 2_400);
        assert_eq!(sys.seek_step, 4);
        assert_eq!(sys.frame_size, 9_600);

        // 384000 * 32 * 64 > 50_000_000 -> rejected as invalid bitrate
        let bad_cfg = RawAudConfig {
            channels: 32,
            samplerate: 384_000,
            fourcc: "fl64".to_string(),
            lang: "eng".to_string(),
        };
        assert!(RawAudDemuxer::open(Cursor::new(Vec::<u8>::new()), bad_cfg).is_err());
    }

    #[test]
    fn test_demux_50ms_frames_and_pts_progression() {
        // 100 ms + partial 12 ms of 48kHz stereo s16l (9600 + 9600 + 2304 bytes)
        let data = vec![0xAAu8; 9_600 * 2 + 2_304];
        let mut demux = RawAudDemuxer::open(Cursor::new(data), RawAudConfig::default()).unwrap();

        let packets = demux.demux_all().unwrap();
        assert_eq!(packets.len(), 3);

        assert_eq!(packets[0].frame.data.len(), 9_600);
        assert_eq!(packets[0].frame.pts, VLC_TICK_0);
        assert_eq!(packets[0].frame.dts, VLC_TICK_0);
        assert_eq!(packets[0].frame.length, vlc_tick_from_ms(50));
        assert_eq!(packets[0].frame.nb_samples, 2_400);

        assert_eq!(packets[1].frame.data.len(), 9_600);
        assert_eq!(packets[1].frame.pts, VLC_TICK_0 + vlc_tick_from_ms(50));

        assert_eq!(packets[2].frame.data.len(), 2_304);
        assert_eq!(packets[2].frame.pts, VLC_TICK_0 + vlc_tick_from_ms(100));
        assert_eq!(packets[2].frame.nb_samples, 576);

        assert!(demux.demux_step().unwrap().is_none());
    }

    #[test]
    fn test_control_length_and_aligned_seek() {
        // Exactly 1 second of 48kHz stereo s16l = 192,000 bytes
        let data = vec![0u8; 192_000];
        let mut demux = RawAudDemuxer::open(Cursor::new(data), RawAudConfig::default()).unwrap();

        assert_eq!(
            demux.control(DemuxQuery::GetLength).unwrap(),
            DemuxControlResponse::Tick(CLOCK_FREQ)
        );
        assert_eq!(
            demux.control(DemuxQuery::SetPosition(0.5)).unwrap(),
            DemuxControlResponse::Ack
        );
        assert_eq!(
            demux.control(DemuxQuery::GetTime).unwrap(),
            DemuxControlResponse::Tick(vlc_tick_from_ms(500))
        );
        assert_eq!(
            demux.control(DemuxQuery::SetTime(vlc_tick_from_ms(250))).unwrap(),
            DemuxControlResponse::Ack
        );
        assert_eq!(
            demux.control(DemuxQuery::GetPosition).unwrap(),
            DemuxControlResponse::Position(0.25)
        );
    }
}
