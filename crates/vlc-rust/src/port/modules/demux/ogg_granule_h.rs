//! Pure-Rust port of `videolan/vlc` `modules/demux/ogg_granule.h`
//! (and its associated granule/timestamp helper definitions from `modules/demux/ogg_granule.c`
//! and `modules/demux/ogg.h`).
//!
//! Copyright (C) 2008 - 2018 VideoLAN Authors and VideoLabs
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

use crate::prelude::*;

/// OggDS syncpoint packet header flag (`PACKET_IS_SYNCPOINT`).
pub const PACKET_IS_SYNCPOINT: u8 = 0x08;

/// Theora spec 7.1: header / non-data packet bit (`THEORA_FTYPE_NOTDATA`).
pub const THEORA_FTYPE_NOTDATA: u8 = 0x80;

/// Theora spec 7.1: inter-frame bit (`THEORA_FTYPE_INTERFRAME`).
pub const THEORA_FTYPE_INTERFRAME: u8 = 0x40;

/// Codec FourCCs handled by the Ogg granule logic (`include/vlc_fourcc.h`).
pub const VLC_CODEC_THEORA: VlcFourcc = VlcFourcc::from_bytes(*b"theo");
pub const VLC_CODEC_DAALA: VlcFourcc = VlcFourcc::from_bytes(*b"daal");
pub const VLC_CODEC_VP8: VlcFourcc = VlcFourcc::from_bytes(*b"VP80");
pub const VLC_CODEC_DIRAC: VlcFourcc = VlcFourcc::from_bytes(*b"drac");
pub const VLC_CODEC_KATE: VlcFourcc = VlcFourcc::from_bytes(*b"kate");
pub const VLC_CODEC_OGGSPOTS: VlcFourcc = VlcFourcc::from_bytes(*b"SPOT");
pub const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
pub const VLC_CODEC_VORBIS: VlcFourcc = VlcFourcc::from_bytes(*b"vorb");
pub const VLC_CODEC_SPEEX: VlcFourcc = VlcFourcc::from_bytes(*b"spx ");
pub const VLC_CODEC_FLAC: VlcFourcc = VlcFourcc::from_bytes(*b"flac");

/// Error-free fractional sample timestamp accumulator (`date_t` from `include/vlc_tick.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct OggDate {
    pub date: VlcTick,
    pub i_divider_num: u32,
    pub i_divider_den: u32,
    pub i_remainder: u32,
}

impl Default for OggDate {
    fn default() -> Self {
        Self {
            date: VLC_TICK_INVALID,
            i_divider_num: 0,
            i_divider_den: 1,
            i_remainder: 0,
        }
    }
}

impl OggDate {
    /// Initializes a new [`OggDate`] with divider `num / den` (`date_Init`).
    pub const fn new(num: u32, den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            i_divider_num: num,
            i_divider_den: den,
            i_remainder: 0,
        }
    }

    /// Sets the exact timestamp and resets the fractional remainder (`date_Set`).
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.i_remainder = 0;
    }

    /// Returns the current timestamp (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Advances the timestamp forward by `nb_samples` using Bresenham remainder tracking
    /// (`date_Increment` in `src/misc/mtime.c`).
    pub fn increment(&mut self, nb_samples: u64) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.i_divider_num == 0 {
            return VLC_TICK_INVALID;
        }

        let num = self.i_divider_num as u128;
        let dividend = (nb_samples as u128)
            .saturating_mul(CLOCK_FREQ as u128)
            .saturating_mul(self.i_divider_den as u128);
        let quot = dividend / num;
        let rem = (dividend % num) as u32;

        self.date = self
            .date
            .saturating_add(i64::try_from(quot).unwrap_or(i64::MAX));
        let mut remainder = (self.i_remainder as u64) + (rem as u64);
        if remainder >= self.i_divider_num as u64 {
            self.date = self.date.saturating_add(1);
            remainder -= self.i_divider_num as u64;
        }
        self.i_remainder = remainder as u32;
        self.date
    }
}

/// Borrowed view of an `ogg_packet` (`<ogg/ogg.h>`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OggPacket<'a> {
    pub packet: &'a [u8],
    pub b_o_s: i64,
    pub e_o_s: i64,
    pub granulepos: i64,
    pub packetno: i64,
}

impl<'a> OggPacket<'a> {
    /// Creates a packet view with the given payload bytes and granule position.
    pub const fn new(packet: &'a [u8], granulepos: i64) -> Self {
        Self {
            packet,
            b_o_s: 0,
            e_o_s: 0,
            granulepos,
            packetno: 0,
        }
    }
}

/// Elementary stream descriptor fields required for Ogg granule calculation.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct OggStreamFormat {
    pub i_cat: EsCategory,
    pub i_codec: VlcFourcc,
}

/// Kate-specific stream header metadata.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct KateSpecial {
    pub i_num_headers: i32,
}

/// Dirac-specific stream metadata.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DiracSpecial {
    pub b_interlaced: bool,
    pub b_old: bool,
}

/// Speex-specific stream metadata.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SpeexSpecial {
    pub i_framesize: i32,
    pub i_framesperpacket: i32,
}

/// FLAC-specific stream metadata.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct FlacSpecial {
    pub b_old: bool,
}

/// Codec-specific metadata mirroring `logical_stream_t::special` in `modules/demux/ogg.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct OggStreamSpecial {
    pub kate: KateSpecial,
    pub dirac: DiracSpecial,
    pub speex: SpeexSpecial,
    pub flac: FlacSpecial,
}

/// Logical Ogg bitstream state mirroring the granule-relevant fields of `logical_stream_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct LogicalStream {
    pub fmt: OggStreamFormat,
    pub dts: OggDate,
    pub b_oggds: bool,
    pub i_granule_shift: i32,
    pub i_first_frame_index: i8,
    pub i_pre_skip: usize,
    pub special: OggStreamSpecial,
}

/// Clamps `i_granule_shift` to a valid 64-bit shift amount (`0..=63`).
#[inline]
fn granule_shift(stream: &LogicalStream) -> u32 {
    stream.i_granule_shift.clamp(0, 63) as u32
}

/// Extracts the keyframe granule from `granule` for `stream` (`Ogg_GetKeyframeGranule`).
pub fn ogg_get_keyframe_granule(stream: &LogicalStream, granule: i64) -> i64 {
    if stream.b_oggds {
        return -1;
    }
    match stream.fmt.i_codec {
        VLC_CODEC_THEORA | VLC_CODEC_DAALA => {
            let shift = granule_shift(stream);
            (granule >> shift) << shift
        }
        VLC_CODEC_DIRAC => {
            if stream.special.dirac.b_old {
                (granule >> 30) << 30
            } else {
                (granule >> 31) << 31
            }
        }
        _ => granule,
    }
}

/// Checks whether `packet` represents a codec keyframe in `stream` (`Ogg_IsKeyFrame`).
pub fn ogg_is_key_frame(stream: &LogicalStream, packet: &OggPacket<'_>) -> bool {
    if stream.b_oggds {
        return !packet.packet.is_empty() && (packet.packet[0] & PACKET_IS_SYNCPOINT) != 0;
    }

    match stream.fmt.i_codec {
        VLC_CODEC_THEORA | VLC_CODEC_DAALA => {
            if packet.packet.is_empty() || (packet.packet[0] & THEORA_FTYPE_NOTDATA) != 0 {
                false
            } else {
                (packet.packet[0] & THEORA_FTYPE_INTERFRAME) == 0
            }
        }
        VLC_CODEC_VP8 => ((packet.granulepos >> 3) & 0x07FF_FFFF) == 0,
        VLC_CODEC_DIRAC => {
            if stream.special.dirac.b_old {
                (packet.granulepos & 0x3FFF_FFFF) == 0
            } else {
                (packet.granulepos & 0xFF80_00FF) == 0
            }
        }
        _ => true,
    }
}

/// Returns whether `granule` is valid for `stream` (`Ogg_GranuleIsValid`).
pub fn ogg_granule_is_valid(stream: &LogicalStream, granule: i64) -> bool {
    let min_granule = i64::from(stream.i_first_frame_index) - i64::from(stream.b_oggds);
    granule >= min_granule
}

fn ogg_granule_to_sample_delta(stream: &LogicalStream, granule: i64) -> i64 {
    if stream.fmt.i_codec == VLC_CODEC_DIRAC && !stream.special.dirac.b_old {
        (granule >> 9) & 0x1FFF
    } else {
        -1
    }
}

fn ogg_granule_to_sample(stream: &LogicalStream, granule: i64) -> i64 {
    let shift = granule_shift(stream);
    match stream.fmt.i_codec {
        VLC_CODEC_THEORA => {
            let mut g = granule;
            if stream.i_first_frame_index == 0 && !stream.b_oggds {
                g = g.saturating_add(1);
            }
            let iframe = g >> shift;
            let pframe = g - (iframe << shift);
            iframe + pframe
        }
        VLC_CODEC_DAALA | VLC_CODEC_KATE => {
            let iframe = granule >> shift;
            let pframe = granule - (iframe << shift);
            iframe + pframe
        }
        VLC_CODEC_VP8 | VLC_CODEC_OGGSPOTS => granule >> shift,
        VLC_CODEC_DIRAC => {
            if stream.special.dirac.b_old {
                (granule >> 30) + (granule & 0x3FFF_FFFF)
            } else {
                granule >> 31
            }
        }
        VLC_CODEC_OPUS | VLC_CODEC_VORBIS | VLC_CODEC_SPEEX | VLC_CODEC_FLAC => granule,
        _ => granule,
    }
}

fn ogg_shift_packet_sample(stream: &LogicalStream, mut sample: i64, packet_start: bool) -> i64 {
    let end_to_start_offset: i64 = if stream.b_oggds {
        if packet_start { 0 } else { 1 }
    } else if packet_start {
        -1
    } else {
        0
    };

    match stream.fmt.i_cat {
        EsCategory::Video => {
            if stream.fmt.i_codec == VLC_CODEC_DIRAC {
                let factor = if stream.special.dirac.b_interlaced { 1 } else { 2 };
                sample += factor * (end_to_start_offset + 1);
            } else {
                sample += end_to_start_offset;
            }
        }
        EsCategory::Audio => {
            if stream.fmt.i_codec == VLC_CODEC_SPEEX {
                sample += end_to_start_offset
                    * i64::from(stream.special.speex.i_framesize)
                    * i64::from(stream.special.speex.i_framesperpacket);
            } else if end_to_start_offset != 0 {
                return -1;
            }
        }
        _ => {}
    }

    sample
}

/// Converts a sample index to a `VlcTick` timestamp (`Ogg_SampleToTime`).
pub fn ogg_sample_to_time(stream: &LogicalStream, sample: i64, packet_start: bool) -> VlcTick {
    let shifted = ogg_shift_packet_sample(stream, sample, packet_start);
    if shifted < 0 {
        return VLC_TICK_INVALID;
    }

    let mut d = stream.dts;
    if d.i_divider_num == 0 {
        return VLC_TICK_INVALID;
    }
    d.set(VLC_TICK_0);
    d.increment(shifted as u64)
}

/// Converts an Ogg granule position to a `VlcTick` timestamp (`Ogg_GranuleToTime`).
pub fn ogg_granule_to_time(
    stream: &LogicalStream,
    granule: i64,
    packet_start: bool,
    pts: bool,
) -> VlcTick {
    if !ogg_granule_is_valid(stream, granule) {
        return VLC_TICK_INVALID;
    }

    let mut sample = ogg_granule_to_sample(stream, granule);
    if pts {
        let delta = ogg_granule_to_sample_delta(stream, granule);
        if delta != -1 {
            sample += delta;
        }
    }
    ogg_sample_to_time(stream, sample, packet_start)
}

/// C-ABI-named alias for [`ogg_get_keyframe_granule`].
#[allow(non_snake_case)]
#[inline]
pub fn Ogg_GetKeyframeGranule(stream: &LogicalStream, granule: i64) -> i64 {
    ogg_get_keyframe_granule(stream, granule)
}

/// C-ABI-named alias for [`ogg_is_key_frame`].
#[allow(non_snake_case)]
#[inline]
pub fn Ogg_IsKeyFrame(stream: &LogicalStream, packet: &OggPacket<'_>) -> bool {
    ogg_is_key_frame(stream, packet)
}

/// C-ABI-named alias for [`ogg_granule_to_time`].
#[allow(non_snake_case)]
#[inline]
pub fn Ogg_GranuleToTime(
    stream: &LogicalStream,
    granule: i64,
    packet_start: bool,
    pts: bool,
) -> VlcTick {
    ogg_granule_to_time(stream, granule, packet_start, pts)
}

/// C-ABI-named alias for [`ogg_sample_to_time`].
#[allow(non_snake_case)]
#[inline]
pub fn Ogg_SampleToTime(stream: &LogicalStream, sample: i64, packet_start: bool) -> VlcTick {
    ogg_sample_to_time(stream, sample, packet_start)
}

/// C-ABI-named alias for [`ogg_granule_is_valid`].
#[allow(non_snake_case)]
#[inline]
pub fn Ogg_GranuleIsValid(stream: &LogicalStream, granule: i64) -> bool {
    ogg_granule_is_valid(stream, granule)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theora_stream() -> LogicalStream {
        LogicalStream {
            fmt: OggStreamFormat {
                i_cat: EsCategory::Video,
                i_codec: VLC_CODEC_THEORA,
            },
            dts: OggDate::new(25, 1),
            b_oggds: false,
            i_granule_shift: 6,
            i_first_frame_index: 1,
            ..LogicalStream::default()
        }
    }

    #[test]
    fn keyframe_detection_across_codecs() {
        let theora = theora_stream();
        assert!(Ogg_IsKeyFrame(&theora, &OggPacket::new(&[0x00], 0)));
        assert!(!Ogg_IsKeyFrame(&theora, &OggPacket::new(&[THEORA_FTYPE_INTERFRAME], 0)));
        assert!(!Ogg_IsKeyFrame(&theora, &OggPacket::new(&[THEORA_FTYPE_NOTDATA], 0)));
        assert!(!Ogg_IsKeyFrame(&theora, &OggPacket::new(&[], 0)));

        let vp8 = LogicalStream {
            fmt: OggStreamFormat {
                i_cat: EsCategory::Video,
                i_codec: VLC_CODEC_VP8,
            },
            ..LogicalStream::default()
        };
        assert!(Ogg_IsKeyFrame(&vp8, &OggPacket::new(&[0x00], 1 << 30)));
        assert!(!Ogg_IsKeyFrame(&vp8, &OggPacket::new(&[0x00], 1 << 3)));

        let oggds = LogicalStream {
            b_oggds: true,
            ..LogicalStream::default()
        };
        assert!(Ogg_IsKeyFrame(&oggds, &OggPacket::new(&[PACKET_IS_SYNCPOINT], 0)));
        assert!(!Ogg_IsKeyFrame(&oggds, &OggPacket::new(&[0x00], 0)));
    }

    #[test]
    fn keyframe_granule_and_validity() {
        let theora = theora_stream();
        let granule = (10_i64 << 6) | 3;
        assert_eq!(Ogg_GetKeyframeGranule(&theora, granule), 10_i64 << 6);
        assert!(Ogg_GranuleIsValid(&theora, 1));
        assert!(!Ogg_GranuleIsValid(&theora, 0));

        let oggds = LogicalStream {
            b_oggds: true,
            i_first_frame_index: 0,
            ..LogicalStream::default()
        };
        assert_eq!(Ogg_GetKeyframeGranule(&oggds, 42), -1);
        assert!(Ogg_GranuleIsValid(&oggds, -1));
        assert!(!Ogg_GranuleIsValid(&oggds, -2));
    }

    #[test]
    fn granule_and_sample_to_time_conversions() {
        let theora = theora_stream();
        // Frame 25 at 25 fps: granule = (20 << 6) | 5 => sample 25.
        // With packet_start = true, shifted sample = 24 => 960_000 us + VLC_TICK_0.
        let granule = (20_i64 << 6) | 5;
        assert_eq!(
            Ogg_GranuleToTime(&theora, granule, true, false),
            VLC_TICK_0 + 960_000
        );
        assert_eq!(
            Ogg_GranuleToTime(&theora, granule, false, false),
            VLC_TICK_0 + 1_000_000
        );
        assert_eq!(Ogg_GranuleToTime(&theora, 0, false, false), VLC_TICK_INVALID);
    }

    #[test]
    fn speex_and_dirac_special_cases() {
        let speex = LogicalStream {
            fmt: OggStreamFormat {
                i_cat: EsCategory::Audio,
                i_codec: VLC_CODEC_SPEEX,
            },
            dts: OggDate::new(16_000, 1),
            i_first_frame_index: 0,
            special: OggStreamSpecial {
                speex: SpeexSpecial {
                    i_framesize: 320,
                    i_framesperpacket: 2,
                },
                ..OggStreamSpecial::default()
            },
            ..LogicalStream::default()
        };
        // 16_000 samples at 16 kHz = 1 s; start of 640-sample packet = 15_360 samples = 960_000 us.
        assert_eq!(
            Ogg_GranuleToTime(&speex, 16_000, true, false),
            VLC_TICK_0 + 960_000
        );

        let dirac = LogicalStream {
            fmt: OggStreamFormat {
                i_cat: EsCategory::Video,
                i_codec: VLC_CODEC_DIRAC,
            },
            dts: OggDate::new(50, 1),
            i_first_frame_index: 0,
            ..LogicalStream::default()
        };
        // Dirac non-old: dts_sample = granule >> 31, pts_delta = (granule >> 9) & 0x1fff.
        let dirac_granule = (10_i64 << 31) | (3_i64 << 9);
        assert_eq!(Ogg_GetKeyframeGranule(&dirac, dirac_granule), 10_i64 << 31);
        assert_eq!(
            Ogg_GranuleToTime(&dirac, dirac_granule, true, true),
            VLC_TICK_0 + 260_000
        );
    }
}
