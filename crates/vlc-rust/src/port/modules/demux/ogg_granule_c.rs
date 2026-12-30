//! Pure-Rust port of `videolan/vlc` `modules/demux/ogg_granule.c` (Ogg granule functions).
//!
//! Upstream provenance:
//! - Source: `modules/demux/ogg_granule.c` (and `modules/demux/ogg_granule.h`)
//! - Copyright (C) 2008 - 2018 VideoLAN Authors and VideoLabs
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   compatible with GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::*;

/// Theora specification section 7.1 header/non-data packet flag (`THEORA_FTYPE_NOTDATA`).
pub const THEORA_FTYPE_NOTDATA: u8 = 0x80;

/// Theora specification section 7.1 inter-frame flag (`THEORA_FTYPE_INTERFRAME`).
pub const THEORA_FTYPE_INTERFRAME: u8 = 0x40;

/// OggDS packet syncpoint flag (`PACKET_IS_SYNCPOINT` in `ogg.h`).
pub const PACKET_IS_SYNCPOINT: u8 = 0x08;

/// Codec FourCC constants from `include/vlc_fourcc.h`.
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

/// Minimal Ogg packet representation mirroring `ogg_packet` (`<ogg/ogg.h>`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OggPacket {
    pub packet: Vec<u8>,
    pub b_o_s: i64,
    pub e_o_s: i64,
    pub granulepos: i64,
    pub packetno: i64,
}

impl OggPacket {
    /// Creates an `OggPacket` with payload bytes and granule position.
    pub fn new(packet: Vec<u8>, granulepos: i64) -> Self {
        Self {
            packet,
            b_o_s: 0,
            e_o_s: 0,
            granulepos,
            packetno: 0,
        }
    }
}

/// Rational Bresenham timestamp accumulator mirroring VLC `date_t` (`vlc_tick.h`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OggDate {
    pub date: VlcTick,
    pub i_divider_num: u32,
    pub i_divider_den: u32,
    pub remainder: u32,
}

impl OggDate {
    /// Initializes a `date_t` with `VLC_TICK_INVALID` and sample rate `num / den` (`date_Init`).
    pub const fn init(num: u32, den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            i_divider_num: num,
            i_divider_den: den,
            remainder: 0,
        }
    }

    /// Sets the exact timestamp and resets the fractional remainder (`date_Set`).
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    /// Returns the current timestamp (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Advances the timestamp forward by `count` samples using Bresenham error accumulation
    /// (`date_Increment`).
    pub fn increment(&mut self, count: u32) -> VlcTick {
        self.increment_u64(u64::from(count))
    }

    /// Advances the timestamp forward by `count` samples (`i64 >= 0` safe wrapper for `date_Increment`).
    fn increment_u64(&mut self, count: u64) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.i_divider_num == 0 {
            return VLC_TICK_INVALID;
        }
        let num = u128::from(self.i_divider_num);
        let dividend = u128::from(count) * (CLOCK_FREQ as u128) * u128::from(self.i_divider_den);
        let quot = dividend / num;
        let rem = (dividend % num) as u32;

        let quot_i64 = i64::try_from(quot).unwrap_or(i64::MAX);
        self.date = self.date.saturating_add(quot_i64);

        let rem_sum = u64::from(self.remainder) + u64::from(rem);
        if rem_sum >= u64::from(self.i_divider_num) {
            self.date = self.date.saturating_add(1);
            self.remainder = (rem_sum - u64::from(self.i_divider_num)) as u32;
        } else {
            self.remainder = rem_sum as u32;
        }
        self.date
    }
}

/// Elementary stream format subset needed for Ogg granule calculations (`es_format_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OggEsFormat {
    pub i_cat: EsCategory,
    pub i_codec: VlcFourcc,
}

/// Dirac-specific stream metadata (`logical_stream_t::special.dirac`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct DiracStreamInfo {
    pub b_interlaced: bool,
    pub b_old: bool,
}

/// Speex-specific stream metadata (`logical_stream_t::special.speex`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct SpeexStreamInfo {
    pub i_framesize: i32,
    pub i_framesperpacket: i32,
}

/// Codec-specific metadata for an Ogg logical stream (`logical_stream_t::special`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OggStreamSpecial {
    pub dirac: DiracStreamInfo,
    pub speex: SpeexStreamInfo,
}

/// Ogg logical bitstream metadata subset used by granule functions (`logical_stream_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct LogicalStream {
    pub fmt: OggEsFormat,
    pub dts: OggDate,
    pub b_oggds: bool,
    pub i_granule_shift: i32,
    pub i_first_frame_index: i8,
    pub special: OggStreamSpecial,
}

/// Checks if the current packet matches a codec keyframe (`Ogg_IsKeyFrame`).
pub fn ogg_is_key_frame(stream: &LogicalStream, packet: &OggPacket) -> bool {
    if stream.b_oggds {
        return packet
            .packet
            .first()
            .is_some_and(|&b| (b & PACKET_IS_SYNCPOINT) != 0);
    }

    match stream.fmt.i_codec {
        VLC_CODEC_THEORA | VLC_CODEC_DAALA => match packet.packet.first() {
            None => false,
            Some(&b) if (b & THEORA_FTYPE_NOTDATA) != 0 => false,
            Some(&b) => (b & THEORA_FTYPE_INTERFRAME) == 0,
        },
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

/// Extracts the keyframe granule position from a packet granule (`Ogg_GetKeyframeGranule`).
pub fn ogg_get_keyframe_granule(stream: &LogicalStream, granule: i64) -> i64 {
    if stream.b_oggds {
        // We have no way to know.
        return -1;
    }

    match stream.fmt.i_codec {
        VLC_CODEC_THEORA | VLC_CODEC_DAALA => {
            if !(0..64).contains(&stream.i_granule_shift) {
                return -1;
            }
            let shift = stream.i_granule_shift as u32;
            (granule >> shift) << shift
        }
        VLC_CODEC_DIRAC => {
            if stream.special.dirac.b_old {
                (granule >> 30) << 30
            } else {
                (granule >> 31) << 31
            }
        }
        // No change, that's keyframe.
        _ => granule,
    }
}

/// Returns the Dirac PTS-to-DTS sample delta, or `-1` when unavailable (`Ogg_GranuleToSampleDelta`).
fn ogg_granule_to_sample_delta(stream: &LogicalStream, granule: i64) -> i64 {
    if stream.fmt.i_codec == VLC_CODEC_DIRAC && !stream.special.dirac.b_old {
        (granule >> 9) & 0x1fff
    } else {
        -1
    }
}

/// Converts a stream-specific granule position into a linear sample/frame index
/// (`Ogg_GranuleToSample`).
fn ogg_granule_to_sample(stream: &LogicalStream, mut granule: i64) -> i64 {
    match stream.fmt.i_codec {
        VLC_CODEC_THEORA | VLC_CODEC_DAALA | VLC_CODEC_KATE => {
            if stream.fmt.i_codec == VLC_CODEC_THEORA
                && stream.i_first_frame_index == 0
                && !stream.b_oggds
            {
                granule = granule.wrapping_add(1);
            }
            if !(0..64).contains(&stream.i_granule_shift) {
                return -1;
            }
            let shift = stream.i_granule_shift as u32;
            let iframe = granule >> shift;
            let pframe = granule - (iframe << shift);
            iframe + pframe
        }
        VLC_CODEC_VP8 | VLC_CODEC_OGGSPOTS => {
            if !(0..64).contains(&stream.i_granule_shift) {
                return -1;
            }
            granule >> (stream.i_granule_shift as u32)
        }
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

/// Shifts a packet sample index between packet end and packet start (`Ogg_ShiftPacketSample`).
fn ogg_shift_packet_sample(stream: &LogicalStream, mut sample: i64, start: bool) -> i64 {
    // Granule always points to end time of packet, except with OggDS where it is reversed.
    let end_to_start_offset: i64 = if stream.b_oggds {
        if start { 0 } else { 1 }
    } else if start {
        -1
    } else {
        0
    };

    if stream.fmt.i_cat == EsCategory::Video {
        if stream.fmt.i_codec == VLC_CODEC_DIRAC {
            // Dirac granule points to start.
            let step = if stream.special.dirac.b_interlaced { 1 } else { 2 };
            sample += step * (end_to_start_offset + 1);
        } else {
            sample += end_to_start_offset;
        }
    } else if stream.fmt.i_cat == EsCategory::Audio {
        if stream.fmt.i_codec == VLC_CODEC_SPEEX {
            sample += end_to_start_offset
                * i64::from(stream.special.speex.i_framesize)
                * i64::from(stream.special.speex.i_framesperpacket);
        } else if end_to_start_offset != 0 {
            // Variable-duration audio packets cannot derive start from end (or vice versa).
            return -1;
        }
    }

    sample
}

/// Converts a sample/frame index to a VLC timestamp (`Ogg_SampleToTime`).
pub fn ogg_sample_to_time(stream: &LogicalStream, sample: i64, start: bool) -> VlcTick {
    let shifted = ogg_shift_packet_sample(stream, sample, start);
    if shifted < 0 {
        return VLC_TICK_INVALID;
    }

    let mut d = stream.dts;
    if d.i_divider_num == 0 {
        return VLC_TICK_INVALID;
    }
    d.set(VLC_TICK_0);
    d.increment_u64(shifted as u64)
}

/// Checks whether a granule value is valid for the stream (`Ogg_GranuleIsValid`).
pub fn ogg_granule_is_valid(stream: &LogicalStream, granule: i64) -> bool {
    // First frame in OGM is 0 (0[header] 0[frame] -1 2 3 -1 5 ...).
    let min_granule = i64::from(stream.i_first_frame_index) - i64::from(stream.b_oggds);
    !(granule < min_granule)
}

/// Converts a granule position into a VLC timestamp (`Ogg_GranuleToTime`).
pub fn ogg_granule_to_time(
    stream: &LogicalStream,
    granule: i64,
    start: bool,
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
    ogg_sample_to_time(stream, sample, start)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_theora_stream(first_frame_index: i8, granule_shift: i32) -> LogicalStream {
        LogicalStream {
            fmt: OggEsFormat {
                i_cat: EsCategory::Video,
                i_codec: VLC_CODEC_THEORA,
            },
            dts: OggDate::init(30, 1),
            b_oggds: false,
            i_granule_shift: granule_shift,
            i_first_frame_index: first_frame_index,
            special: OggStreamSpecial::default(),
        }
    }

    #[test]
    fn keyframe_detection_across_codecs() {
        let mut stream = make_theora_stream(1, 6);
        assert!(ogg_is_key_frame(&stream, &OggPacket::new(vec![0x00], 64)));
        assert!(!ogg_is_key_frame(
            &stream,
            &OggPacket::new(vec![THEORA_FTYPE_INTERFRAME], 65)
        ));
        assert!(!ogg_is_key_frame(
            &stream,
            &OggPacket::new(vec![THEORA_FTYPE_NOTDATA], 0)
        ));
        assert!(!ogg_is_key_frame(&stream, &OggPacket::new(vec![], 0)));

        // VP8: bits 3..29 encode inter-frame distance from keyframe.
        stream.fmt.i_codec = VLC_CODEC_VP8;
        assert!(ogg_is_key_frame(&stream, &OggPacket::new(vec![], 1 << 30)));
        assert!(!ogg_is_key_frame(&stream, &OggPacket::new(vec![], 1 << 3)));

        // OggDS syncpoint bit.
        stream.b_oggds = true;
        assert!(ogg_is_key_frame(
            &stream,
            &OggPacket::new(vec![PACKET_IS_SYNCPOINT], 0)
        ));
        assert!(!ogg_is_key_frame(&stream, &OggPacket::new(vec![0x00], 0)));
    }

    #[test]
    fn keyframe_granule_masking() {
        let theora = make_theora_stream(1, 6);
        let granule = (10_i64 << 6) | 7;
        assert_eq!(ogg_get_keyframe_granule(&theora, granule), 10_i64 << 6);

        let mut dirac = LogicalStream {
            fmt: OggEsFormat {
                i_cat: EsCategory::Video,
                i_codec: VLC_CODEC_DIRAC,
            },
            ..LogicalStream::default()
        };
        let d_granule = (5_i64 << 31) | (3_i64 << 9);
        assert_eq!(ogg_get_keyframe_granule(&dirac, d_granule), 5_i64 << 31);

        dirac.special.dirac.b_old = true;
        let d_old = (5_i64 << 30) | 12;
        assert_eq!(ogg_get_keyframe_granule(&dirac, d_old), 5_i64 << 30);

        dirac.b_oggds = true;
        assert_eq!(ogg_get_keyframe_granule(&dirac, d_old), -1);
    }

    #[test]
    fn granule_validity_and_theora_to_time() {
        // Theora with i_first_frame_index == 0 bumps granule by +1 and accepts granule 0.
        let theora0 = make_theora_stream(0, 6);
        assert!(!ogg_granule_is_valid(&theora0, -1));
        assert!(ogg_granule_is_valid(&theora0, 0));

        // Granule 0 -> sample 1; start=true shifts by -1 -> sample 0 -> VLC_TICK_0.
        assert_eq!(ogg_granule_to_time(&theora0, 0, true, false), VLC_TICK_0);
        // start=false -> sample 1 at 30fps -> VLC_TICK_0 + 33333 us.
        assert_eq!(
            ogg_granule_to_time(&theora0, 0, false, false),
            VLC_TICK_0 + 33_333
        );
        assert_eq!(
            ogg_granule_to_time(&theora0, -1, true, false),
            VLC_TICK_INVALID
        );

        // OggDS allows granule = i_first_frame_index - 1.
        let mut oggds = make_theora_stream(1, 0);
        oggds.b_oggds = true;
        assert!(ogg_granule_is_valid(&oggds, 0));
        assert!(!ogg_granule_is_valid(&oggds, -1));
    }

    #[test]
    fn audio_speex_and_dirac_pts_delta() {
        let speex = LogicalStream {
            fmt: OggEsFormat {
                i_cat: EsCategory::Audio,
                i_codec: VLC_CODEC_SPEEX,
            },
            dts: OggDate::init(16_000, 1),
            i_first_frame_index: 1,
            special: OggStreamSpecial {
                speex: SpeexStreamInfo {
                    i_framesize: 320,
                    i_framesperpacket: 2,
                },
                ..OggStreamSpecial::default()
            },
            ..LogicalStream::default()
        };
        // End sample 640 with start=true shifts back by 320*2 = 640 -> sample 0 -> VLC_TICK_0.
        assert_eq!(ogg_granule_to_time(&speex, 640, true, false), VLC_TICK_0);
        // End sample 640 at 16 kHz = 40_000 us.
        assert_eq!(
            ogg_granule_to_time(&speex, 640, false, false),
            VLC_TICK_0 + 40_000
        );

        // Vorbis cannot infer start from end.
        let vorbis = LogicalStream {
            fmt: OggEsFormat {
                i_cat: EsCategory::Audio,
                i_codec: VLC_CODEC_VORBIS,
            },
            dts: OggDate::init(48_000, 1),
            i_first_frame_index: 1,
            ..LogicalStream::default()
        };
        assert_eq!(
            ogg_granule_to_time(&vorbis, 48_000, true, false),
            VLC_TICK_INVALID
        );
        assert_eq!(
            ogg_granule_to_time(&vorbis, 48_000, false, false),
            VLC_TICK_0 + CLOCK_FREQ
        );

        // Dirac new granule: sample = 10, delta = 2 -> PTS sample = 12.
        let dirac = LogicalStream {
            fmt: OggEsFormat {
                i_cat: EsCategory::Video,
                i_codec: VLC_CODEC_DIRAC,
            },
            dts: OggDate::init(50, 1),
            i_first_frame_index: 0,
            ..LogicalStream::default()
        };
        let granule = (10_i64 << 31) | (2_i64 << 9);
        assert_eq!(
            ogg_granule_to_time(&dirac, granule, true, true),
            VLC_TICK_0 + 12 * 20_000
        );
        assert_eq!(
            ogg_granule_to_time(&dirac, granule, false, true),
            VLC_TICK_0 + 14 * 20_000
        );
    }
}
