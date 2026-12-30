//! Pure-Rust port of `videolan/vlc` `modules/access/rtp/mpeg4.c`.
//!
//! RTP MPEG-4 Visual and Audio payload parser supporting:
//! - RFC 6416 (`MP4V-ES`, `MP4A-LATM`)
//! - RFC 3640 (`MPEG4-GENERIC` Access Unit headers, auxiliary data, CTS/DTS deltas, RAP flag)
//!
//! # Provenance & License
//! - Upstream source: `videolan/vlc` `modules/access/rtp/mpeg4.c`
//! - Copyright (C) 2024 VideoLabs, VLC authors and VideoLAN
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / compatible with GPL-2.0-or-later distribution.

#![allow(dead_code)]

use crate::prelude::*;

// ============================================================================
// Module Descriptor & Codec Constants
// ============================================================================

pub const MODULE_SHORTNAME: &str = "RTP MPEG-4";
pub const MODULE_DESCRIPTION: &str = "RTP MPEG-4 Visual and Audio payload parser";
pub const MODULE_SHORTCUTS: &[&str] = &[
    "video/MP4V-ES",
    "audio/MP4A-LATM",
    "video/MPEG4-GENERIC",
    "audio/MPEG4-GENERIC",
];

pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_QCELP: VlcFourcc = VlcFourcc::from_bytes(*b"Qclp");
pub const VLC_FOURCC_LATM: VlcFourcc = VlcFourcc::from_bytes(*b"LATM");

/// Frame/block flags matching `vlc_frame.h`.
pub const VLC_FRAME_FLAG_DISCONTINUITY: u32 = 0x0001;
pub const VLC_FRAME_FLAG_TYPE_I: u32 = 0x0002;
pub const VLC_FRAME_FLAG_AU_END: u32 = 0x0800;

// ============================================================================
// MPEG-4 Systems Stream Types (ISO/IEC 14496-1)
// ============================================================================

pub const MPEG4_ST_FORBIDDEN: u8 = 0x00;
pub const MPEG4_ST_OBJECT_DESCRIPTOR_STREAM: u8 = 0x01;
pub const MPEG4_ST_CLOCK_REFERENCE_STREAM: u8 = 0x02;
pub const MPEG4_ST_SCENE_DESCRIPTION_STREAM: u8 = 0x03;
pub const MPEG4_ST_VISUAL_STREAM: u8 = 0x04;
pub const MPEG4_ST_AUDIO_STREAM: u8 = 0x05;
pub const MPEG4_ST_MPEG7_STREAM: u8 = 0x06;
pub const MPEG4_ST_IPMP_STREAM: u8 = 0x07;
pub const MPEG4_ST_OBJECT_CONTENT_INFO_STREAM: u8 = 0x08;
pub const MPEG4_ST_MPEG_J_STREAM: u8 = 0x09;
pub const MPEG4_ST_INTERACTION_STREAM: u8 = 0x0A;
pub const MPEG4_ST_IPMP_TOOL_STREAM: u8 = 0x0B;
pub const MPEG4_ST_FONT_DATA_STREAM: u8 = 0x0C;
pub const MPEG4_ST_STREAMING_TEXT: u8 = 0x0D;

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum Mpeg4StreamType {
    Forbidden = MPEG4_ST_FORBIDDEN,
    ObjectDescriptorStream = MPEG4_ST_OBJECT_DESCRIPTOR_STREAM,
    ClockReferenceStream = MPEG4_ST_CLOCK_REFERENCE_STREAM,
    SceneDescriptionStream = MPEG4_ST_SCENE_DESCRIPTION_STREAM,
    VisualStream = MPEG4_ST_VISUAL_STREAM,
    AudioStream = MPEG4_ST_AUDIO_STREAM,
    Mpeg7Stream = MPEG4_ST_MPEG7_STREAM,
    IpmpStream = MPEG4_ST_IPMP_STREAM,
    ObjectContentInfoStream = MPEG4_ST_OBJECT_CONTENT_INFO_STREAM,
    MpegJStream = MPEG4_ST_MPEG_J_STREAM,
    InteractionStream = MPEG4_ST_INTERACTION_STREAM,
    IpmpToolStream = MPEG4_ST_IPMP_TOOL_STREAM,
    FontDataStream = MPEG4_ST_FONT_DATA_STREAM,
    StreamingText = MPEG4_ST_STREAMING_TEXT,
}

impl TryFrom<u8> for Mpeg4StreamType {
    type Error = VlcError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            MPEG4_ST_FORBIDDEN => Ok(Self::Forbidden),
            MPEG4_ST_OBJECT_DESCRIPTOR_STREAM => Ok(Self::ObjectDescriptorStream),
            MPEG4_ST_CLOCK_REFERENCE_STREAM => Ok(Self::ClockReferenceStream),
            MPEG4_ST_SCENE_DESCRIPTION_STREAM => Ok(Self::SceneDescriptionStream),
            MPEG4_ST_VISUAL_STREAM => Ok(Self::VisualStream),
            MPEG4_ST_AUDIO_STREAM => Ok(Self::AudioStream),
            MPEG4_ST_MPEG7_STREAM => Ok(Self::Mpeg7Stream),
            MPEG4_ST_IPMP_STREAM => Ok(Self::IpmpStream),
            MPEG4_ST_OBJECT_CONTENT_INFO_STREAM => Ok(Self::ObjectContentInfoStream),
            MPEG4_ST_MPEG_J_STREAM => Ok(Self::MpegJStream),
            MPEG4_ST_INTERACTION_STREAM => Ok(Self::InteractionStream),
            MPEG4_ST_IPMP_TOOL_STREAM => Ok(Self::IpmpToolStream),
            MPEG4_ST_FONT_DATA_STREAM => Ok(Self::FontDataStream),
            MPEG4_ST_STREAMING_TEXT => Ok(Self::StreamingText),
            other => Err(VlcError::Unsupported(format!(
                "unsupported MPEG-4 streamType: {other}"
            ))),
        }
    }
}

// ============================================================================
// MPEG-4 Audio Object Types (ISO/IEC 14496-3:2009 1.5.1)
// ============================================================================

pub const MPEG4_AOT_NULL: u8 = 0;
pub const MPEG4_AOT_AAC_MAIN: u8 = 1;
pub const MPEG4_AOT_AAC_LC: u8 = 2;
pub const MPEG4_AOT_AAC_SSR: u8 = 3;
pub const MPEG4_AOT_AAC_LTP: u8 = 4;
pub const MPEG4_AOT_AAC_SBR: u8 = 5;
pub const MPEG4_AOT_AAC_SC: u8 = 6;
pub const MPEG4_AOT_TWINVQ: u8 = 7;
pub const MPEG4_AOT_CELP: u8 = 8;
pub const MPEG4_AOT_HVXC: u8 = 9;
pub const MPEG4_AOT_RESERVED10: u8 = 10;
pub const MPEG4_AOT_RESERVED11: u8 = 11;
pub const MPEG4_AOT_TTSI: u8 = 12;
pub const MPEG4_AOT_MAIN_SYNTHETIC: u8 = 13;
pub const MPEG4_AOT_WAVETABLES: u8 = 14;
pub const MPEG4_AOT_GENERAL_MIDI: u8 = 15;
pub const MPEG4_AOT_ALGORITHMIC: u8 = 16;
pub const MPEG4_AOT_ER_AAC_LC: u8 = 17;
pub const MPEG4_AOT_RESERVED18: u8 = 18;
pub const MPEG4_AOT_ER_AAC_LTP: u8 = 19;
pub const MPEG4_AOT_ER_AAC_SC: u8 = 20;
pub const MPEG4_AOT_ER_TWINVQ: u8 = 21;
pub const MPEG4_AOT_ER_BSAC: u8 = 22;
pub const MPEG4_AOT_ER_AAC_LD: u8 = 23;
pub const MPEG4_AOT_ER_CELP: u8 = 24;
pub const MPEG4_AOT_ER_HXVC: u8 = 25;
pub const MPEG4_AOT_ER_HILN: u8 = 26;
pub const MPEG4_AOT_ER_PARAMETRIC: u8 = 27;
pub const MPEG4_AOT_SSC: u8 = 28;
pub const MPEG4_AOT_AAC_PS: u8 = 29;
pub const MPEG4_AOT_MPEG_SURROUND: u8 = 30;
pub const MPEG4_AOT_ESCAPE: u8 = 31;
pub const MPEG4_AOT_LAYER1: u8 = 32;
pub const MPEG4_AOT_LAYER2: u8 = 33;
pub const MPEG4_AOT_LAYER3: u8 = 34;
pub const MPEG4_AOT_DST: u8 = 35;
pub const MPEG4_AOT_ALS: u8 = 36;
pub const MPEG4_AOT_SLS: u8 = 37;
pub const MPEG4_AOT_SLS_NON_CORE: u8 = 38;
pub const MPEG4_AOT_ER_AAC_ELD: u8 = 39;
pub const MPEG4_AOT_SMR_SIMPLE: u8 = 40;
pub const MPEG4_AOT_SMR_MAIN: u8 = 41;

/// Maps an MPEG-4 Audio Object Type (`MPEG4_AOT_*`) to its VLC codec FourCC.
pub const fn audio_object_type_to_codec(object_type: u8) -> VlcFourcc {
    match object_type {
        MPEG4_AOT_AAC_MAIN
        | MPEG4_AOT_AAC_LC
        | MPEG4_AOT_AAC_SSR
        | MPEG4_AOT_AAC_LTP
        | MPEG4_AOT_AAC_SBR
        | MPEG4_AOT_AAC_SC
        | MPEG4_AOT_SSC
        | MPEG4_AOT_AAC_PS
        | MPEG4_AOT_ER_AAC_LC
        | MPEG4_AOT_ER_AAC_LTP
        | MPEG4_AOT_ER_AAC_SC
        | MPEG4_AOT_ER_BSAC
        | MPEG4_AOT_ER_AAC_LD
        | MPEG4_AOT_ER_AAC_ELD => VLC_CODEC_MP4A,
        MPEG4_AOT_CELP | MPEG4_AOT_ER_CELP => VLC_CODEC_QCELP,
        _ => VlcFourcc(0),
    }
}

// ============================================================================
// Sample Conversion Helper (`vlc_tick_from_samples`)
// ============================================================================

/// Converts sample count at `samp_rate` Hz to `VlcTick`.
pub const fn vlc_tick_from_samples(samples: i64, samp_rate: u32) -> VlcTick {
    if samp_rate == 0 {
        0
    } else {
        ((CLOCK_FREQ as i128 * samples as i128) / samp_rate as i128) as VlcTick
    }
}

// ============================================================================
// Bitstream Reader (Safe Rust Port of `vlc_bits.h` `bs_t`)
// ============================================================================

#[derive(Debug, Clone)]
pub struct BsReader<'a> {
    data: &'a [u8],
    pos_idx: Option<usize>,
    left: u8,
    error: bool,
}

impl<'a> BsReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos_idx: None,
            left: 0,
            error: false,
        }
    }

    fn bytes_forward(&mut self, count: usize) -> usize {
        let Some(idx) = self.pos_idx else {
            self.pos_idx = Some(0);
            return 1;
        };
        if idx >= self.data.len() {
            return 0;
        }
        let step = (self.data.len() - idx).min(count);
        self.pos_idx = Some(idx + step);
        step
    }

    fn bytes_pos(&self) -> usize {
        match self.pos_idx {
            Some(idx) if idx < self.data.len() => idx + 1,
            Some(idx) => idx,
            None => 0,
        }
    }

    fn refill(&mut self) -> i32 {
        if self.left == 0 {
            if self.bytes_forward(1) != 1 {
                return -1;
            }
            if let Some(idx) = self.pos_idx {
                if idx < self.data.len() {
                    self.left = 8;
                }
            }
        }
        if self.left > 0 { 0 } else { 1 }
    }

    pub fn error(&self) -> bool {
        self.error
    }

    pub fn eof(&mut self) -> bool {
        self.refill() != 0
    }

    pub fn pos(&self) -> usize {
        8 * self.bytes_pos() - self.left as usize
    }

    pub fn align(&mut self) {
        if self.left % 8 != 0 {
            self.left = 0;
        }
    }

    pub fn skip(&mut self, mut count: usize) {
        if count == 0 {
            return;
        }
        if self.refill() != 0 {
            self.error = true;
            return;
        }
        if count > self.left as usize {
            count -= self.left as usize;
            self.left = 0;
            let bytes = count / 8;
            if bytes > 0 && self.bytes_forward(bytes) != bytes {
                self.error = true;
                return;
            }
            let rem = count % 8;
            if rem > 0 {
                if self.refill() == 0 {
                    self.left = 8 - rem as u8;
                } else {
                    self.error = true;
                }
            }
        } else {
            self.left -= count as u8;
        }
    }

    pub fn read1(&mut self) -> u32 {
        if self.refill() != 0 {
            self.error = true;
            return 0;
        }
        self.left -= 1;
        let idx = self.pos_idx.unwrap_or(0);
        ((self.data[idx] >> self.left) & 0x01) as u32
    }

    pub fn read(&mut self, mut count: u8) -> u32 {
        let mut drop_bits: u8 = 0;
        let mut result: u32 = 0;

        if count > 32 {
            drop_bits = count - 32;
            count = 32;
        }

        while count > 0 {
            if self.refill() != 0 {
                self.error = true;
                break;
            }
            let idx = self.pos_idx.unwrap_or(0);
            if self.left > count {
                let mask = (1u32 << count) - 1;
                let shr = self.left - count;
                result |= ((self.data[idx] >> shr) as u32) & mask;
                self.left -= count;
                break;
            } else {
                let mask = (1u32 << self.left) - 1;
                let shr = count - self.left;
                if shr >= 32 {
                    result = 0;
                } else {
                    result |= ((self.data[idx] as u32) & mask) << shr;
                }
                count -= self.left;
                self.left = 0;
            }
        }

        if drop_bits > 0 {
            self.skip(drop_bits as usize);
        }

        result
    }
}

// ============================================================================
// MPEG-4 AudioSpecificConfig Parser (`mpeg4audio.h`)
// ============================================================================

pub const MPEG4_SAMPLE_RATES: [u32; 16] = [
    96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050, 16000, 12000, 11025, 8000, 7350, 0,
    0, 0,
];

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct Mpeg4Asc {
    pub object_type: u8,
    pub samplerate: u32,
    pub channel_configuration: u8,
    pub sbr: i8,
    pub ps: i8,
    pub extension_object_type: u8,
    pub extension_samplerate: u32,
    pub extension_channel_configuration: u8,
    pub frame_length: u32,
}

fn mpeg4_read_audio_object_type(s: &mut BsReader<'_>) -> u8 {
    let mut t = s.read(5);
    if t == 31 {
        t = 32 + s.read(6);
    }
    t as u8
}

fn mpeg4_read_audio_samplerate(s: &mut BsReader<'_>) -> u32 {
    let idx = s.read(4) as usize;
    if idx != 0x0f {
        MPEG4_SAMPLE_RATES[idx]
    } else {
        s.read(24)
    }
}

fn mpeg4_read_ga_program_config_element(s: &mut BsReader<'_>) -> i32 {
    let tag = s.read(4);
    if tag != 0x05 {
        return -1;
    }
    s.skip(2 + 4);
    let num_front = s.read(4) as usize;
    let num_side = s.read(4) as usize;
    let num_back = s.read(4) as usize;
    let num_lfe = s.read(2) as usize;
    let num_assoc_data = s.read(3) as usize;
    let num_valid_cc = s.read(4) as usize;

    if s.read1() != 0 {
        s.skip(4);
    }
    if s.read1() != 0 {
        s.skip(4);
    }
    if s.read1() != 0 {
        s.skip(2 + 1);
    }

    s.skip(num_front * (1 + 4));
    s.skip(num_side * (1 + 4));
    s.skip(num_back * (1 + 4));
    s.skip(num_lfe * 4);
    s.skip(num_assoc_data * 4);
    s.skip(num_valid_cc * 5);
    s.align();
    let comment = s.read(8) as usize;
    s.skip(comment * 8);
    0
}

fn mpeg4_read_ga_specific_config(cfg: &mut Mpeg4Asc, s: &mut BsReader<'_>) {
    cfg.frame_length = if s.read1() != 0 { 960 } else { 1024 };
    if cfg.object_type == MPEG4_AOT_ER_AAC_LD {
        cfg.frame_length >>= 1;
    } else if cfg.object_type == MPEG4_AOT_AAC_SSR {
        cfg.frame_length = 256;
    }

    if s.read1() != 0 {
        s.skip(14);
    }

    let extension_flag = s.read1();
    if cfg.channel_configuration == 0 {
        mpeg4_read_ga_program_config_element(s);
    }
    if cfg.object_type == MPEG4_AOT_AAC_SC || cfg.object_type == MPEG4_AOT_ER_AAC_SC {
        s.skip(3);
    }

    if extension_flag != 0 {
        if cfg.object_type == MPEG4_AOT_ER_BSAC {
            s.skip(5 + 11);
        }
        if cfg.object_type == MPEG4_AOT_ER_AAC_LC
            || cfg.object_type == MPEG4_AOT_ER_AAC_LTP
            || cfg.object_type == MPEG4_AOT_ER_AAC_SC
            || cfg.object_type == MPEG4_AOT_ER_AAC_LD
        {
            s.skip(1 + 1 + 1);
        }
        let _ = s.read1();
    }
}

fn mpeg4_read_eld_specific_config(cfg: &mut Mpeg4Asc, s: &mut BsReader<'_>) {
    cfg.frame_length = if s.read1() != 0 { 480 } else { 512 };
    s.skip(3);
    if s.read1() != 0 {
        s.skip(2);
        let num_sbr_header = match cfg.channel_configuration {
            1 | 2 => 1,
            3 => 2,
            4..=6 => 3,
            7 => 4,
            _ => 0,
        };
        for _ in 0..num_sbr_header {
            s.skip(14);
            let header_extra_1 = s.read1() != 0;
            let header_extra_2 = s.read1() != 0;
            if header_extra_1 {
                s.skip(5);
            }
            if header_extra_2 {
                s.skip(6);
            }
        }
    }

    loop {
        if s.eof() {
            break;
        }
        let eld_ext_type = s.read(4);
        if eld_ext_type == 0x0 || s.error() {
            break;
        }
        let mut eld_ext_len = s.read(4);
        let mut eld_ext_len_add = 0;
        if eld_ext_len == 15 {
            eld_ext_len_add = s.read(8);
            eld_ext_len += eld_ext_len_add;
        }
        if eld_ext_len_add == 255 {
            eld_ext_len += s.read(16);
        }
        for _ in 0..eld_ext_len {
            s.skip(8);
        }
    }
}

/// Parses an ISO/IEC 14496-3 `AudioSpecificConfig()` bitstream.
pub fn mpeg4_read_audio_specific_config(
    s: &mut BsReader<'_>,
    with_ext: bool,
) -> VlcResult<Mpeg4Asc> {
    let mut cfg = Mpeg4Asc {
        object_type: mpeg4_read_audio_object_type(s),
        samplerate: mpeg4_read_audio_samplerate(s),
        channel_configuration: s.read(4) as u8,
        sbr: -1,
        ps: -1,
        extension_object_type: MPEG4_AOT_NULL,
        extension_samplerate: 0,
        extension_channel_configuration: 0,
        frame_length: 0,
    };

    if cfg.object_type == MPEG4_AOT_AAC_SBR || cfg.object_type == MPEG4_AOT_AAC_PS {
        cfg.sbr = 1;
        if cfg.object_type == MPEG4_AOT_AAC_PS {
            cfg.ps = 1;
        }
        cfg.extension_object_type = MPEG4_AOT_AAC_SBR;
        cfg.extension_samplerate = mpeg4_read_audio_samplerate(s);
        cfg.object_type = mpeg4_read_audio_object_type(s);
        if cfg.object_type == MPEG4_AOT_ER_BSAC {
            cfg.extension_channel_configuration = s.read(4) as u8;
        }
    }

    match cfg.object_type {
        MPEG4_AOT_AAC_MAIN
        | MPEG4_AOT_AAC_LC
        | MPEG4_AOT_AAC_SSR
        | MPEG4_AOT_AAC_LTP
        | MPEG4_AOT_AAC_SC
        | MPEG4_AOT_TWINVQ
        | MPEG4_AOT_ER_AAC_LC
        | MPEG4_AOT_ER_AAC_LTP
        | MPEG4_AOT_ER_AAC_SC
        | MPEG4_AOT_ER_TWINVQ
        | MPEG4_AOT_ER_BSAC
        | MPEG4_AOT_ER_AAC_LD => mpeg4_read_ga_specific_config(&mut cfg, s),
        MPEG4_AOT_CELP
        | MPEG4_AOT_HVXC
        | MPEG4_AOT_TTSI
        | MPEG4_AOT_MAIN_SYNTHETIC
        | MPEG4_AOT_WAVETABLES
        | MPEG4_AOT_GENERAL_MIDI
        | MPEG4_AOT_ALGORITHMIC
        | MPEG4_AOT_ER_CELP
        | MPEG4_AOT_ER_HXVC
        | MPEG4_AOT_ER_HILN
        | MPEG4_AOT_ER_PARAMETRIC
        | MPEG4_AOT_SSC
        | MPEG4_AOT_LAYER1
        | MPEG4_AOT_LAYER2
        | MPEG4_AOT_LAYER3
        | MPEG4_AOT_DST
        | MPEG4_AOT_ALS
        | MPEG4_AOT_SLS
        | MPEG4_AOT_SLS_NON_CORE
        | MPEG4_AOT_ER_AAC_ELD => mpeg4_read_eld_specific_config(&mut cfg, s),
        _ => return Err(VlcError::Generic("unsupported AudioObjectType".to_string())),
    }

    match cfg.object_type {
        MPEG4_AOT_ER_AAC_LC
        | MPEG4_AOT_ER_AAC_LTP
        | MPEG4_AOT_ER_AAC_SC
        | MPEG4_AOT_ER_TWINVQ
        | MPEG4_AOT_ER_BSAC
        | MPEG4_AOT_ER_AAC_LD
        | MPEG4_AOT_ER_CELP
        | MPEG4_AOT_ER_HXVC
        | MPEG4_AOT_ER_HILN
        | MPEG4_AOT_ER_PARAMETRIC
        | MPEG4_AOT_ER_AAC_ELD => {
            let ep_config = s.read(2);
            if ep_config == 3 {
                let _ = s.read1();
            }
        }
        _ => {}
    }

    if with_ext
        && cfg.extension_object_type != MPEG4_AOT_AAC_SBR
        && !s.eof()
        && s.read(11) == 0x2b7
    {
        cfg.extension_object_type = mpeg4_read_audio_object_type(s);
        if cfg.extension_object_type == MPEG4_AOT_AAC_SBR {
            cfg.sbr = s.read1() as i8;
            if cfg.sbr == 1 {
                cfg.extension_samplerate = mpeg4_read_audio_samplerate(s);
                if s.read(11) == 0x548 {
                    cfg.ps = s.read1() as i8;
                }
            }
        } else if cfg.extension_object_type == MPEG4_AOT_ER_BSAC {
            cfg.sbr = s.read1() as i8;
            if cfg.sbr != 0 {
                cfg.extension_samplerate = mpeg4_read_audio_samplerate(s);
            }
            cfg.extension_channel_configuration = s.read(4) as u8;
        }
    }

    if s.error() {
        Err(VlcError::Generic("bitstream error parsing AudioSpecificConfig".to_string()))
    } else {
        Ok(cfg)
    }
}

// ============================================================================
// SDP FMTP Helpers (`fmtp.h`)
// ============================================================================

/// SDP payload type mapping (`struct vlc_sdp_pt` in `rtp.h`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcSdpPt {
    pub name: String,
    pub clock_rate: u32,
    pub channel_count: u8,
    pub parameters: String,
}

/// RTP packet info (`struct vlc_rtp_pktinfo` in `rtp.h`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct VlcRtpPktInfo {
    /// M bit from the RTP header.
    pub m: bool,
}

/// Extracts parameter `name` from `desc.parameters` (`a=fmtp`).
pub fn vlc_sdp_fmtp_get_str<'a>(desc: &'a VlcSdpPt, name: &str) -> Option<&'a str> {
    let mut p = desc.parameters.as_str();
    let namelen = name.len();

    while !p.is_empty() {
        p = p.trim_start_matches(' ');
        if p.len() > namelen
            && p.is_char_boundary(namelen)
            && p[..namelen].eq_ignore_ascii_case(name)
            && p.as_bytes()[namelen] == b'='
        {
            let val_start = &p[namelen + 1..];
            let val_len = val_start.find(';').unwrap_or(val_start.len());
            return Some(&val_start[..val_len]);
        }
        match p.find(';') {
            Some(idx) => p = &p[idx + 1..],
            None => break,
        }
    }
    None
}

pub fn vlc_sdp_fmtp_get_u64(desc: &VlcSdpPt, name: &str) -> VlcResult<u64> {
    let val = vlc_sdp_fmtp_get_str(desc, name)
        .ok_or_else(|| VlcError::NotFound(format!("missing fmtp parameter {name}")))?;
    if val.is_empty() {
        return Err(VlcError::InvalidArg(format!("empty fmtp parameter {name}")));
    }
    val.trim()
        .parse::<u64>()
        .map_err(|_| VlcError::InvalidArg(format!("invalid integer for {name}: {val}")))
}

pub fn vlc_sdp_fmtp_get_u16(desc: &VlcSdpPt, name: &str) -> VlcResult<u16> {
    let v = vlc_sdp_fmtp_get_u64(desc, name)?;
    u16::try_from(v).map_err(|_| VlcError::InvalidArg(format!("{name} out of u16 range: {v}")))
}

pub fn vlc_sdp_fmtp_get_u8(desc: &VlcSdpPt, name: &str) -> VlcResult<u8> {
    let v = vlc_sdp_fmtp_get_u64(desc, name)?;
    u8::try_from(v).map_err(|_| VlcError::InvalidArg(format!("{name} out of u8 range: {v}")))
}

// ============================================================================
// ES Format, Packetizer, ES Sink & DTS Generator (`h26x.h` / `live555_dtsgen.h`)
// ============================================================================

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub packetized: bool,
    pub audio_rate: u32,
}

impl EsFormat {
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            original_fourcc: VlcFourcc(0),
            packetized: true,
            audio_rate: 0,
        }
    }
}

pub trait VlcRtpEs {
    fn send(&mut self, block: VlcFrame);
}

pub trait Packetizer {
    fn fmt_out(&self) -> &EsFormat;
    fn packetize(&mut self, block: Option<VlcFrame>) -> Vec<VlcFrame>;
}

pub trait VlcRtpPtOwner {
    fn create_packetizer(&mut self, fmt: &EsFormat) -> Option<Box<dyn Packetizer>>;
    fn request_es(&mut self, fmt: &EsFormat) -> Box<dyn VlcRtpEs>;
}

/// Simple pass-through packetizer for standalone use and testing.
#[derive(Debug, Clone)]
pub struct PassthroughPacketizer {
    pub fmt_out: EsFormat,
}

impl PassthroughPacketizer {
    pub fn new(fmt_out: EsFormat) -> Self {
        Self { fmt_out }
    }
}

impl Packetizer for PassthroughPacketizer {
    fn fmt_out(&self) -> &EsFormat {
        &self.fmt_out
    }

    fn packetize(&mut self, block: Option<VlcFrame>) -> Vec<VlcFrame> {
        block.into_iter().collect()
    }
}

/// In-memory ES sink collecting emitted frames.
#[derive(Debug, Default)]
pub struct VecRtpEs {
    pub frames: Vec<VlcFrame>,
}

impl VlcRtpEs for VecRtpEs {
    fn send(&mut self, block: VlcFrame) {
        self.frames.push(block);
    }
}

pub const DTSGEN_REORDER_MAX: usize = 4;
pub const DTSGEN_HISTORY_COUNT: usize = DTSGEN_REORDER_MAX + 2;

#[derive(Debug, Clone)]
pub struct DtsGen {
    pub history: [VlcTick; DTSGEN_HISTORY_COUNT],
    pub ordered_dts: [VlcTick; DTSGEN_HISTORY_COUNT],
    pub starting_dts: VlcTick,
    pub starting_diff: VlcTick,
    pub reorder_depth: usize,
    pub count: usize,
}

impl Default for DtsGen {
    fn default() -> Self {
        Self {
            history: [VLC_TICK_INVALID; DTSGEN_HISTORY_COUNT],
            ordered_dts: [VLC_TICK_INVALID; DTSGEN_HISTORY_COUNT],
            starting_dts: VLC_TICK_INVALID,
            starting_diff: 0,
            reorder_depth: 0,
            count: 0,
        }
    }
}

impl DtsGen {
    pub fn init(&mut self) {
        self.count = 0;
        self.reorder_depth = 0;
    }

    pub fn resync(&mut self) {
        self.count = 0;
        self.reorder_depth = 0;
    }

    pub fn add_next_pts(&mut self, pts: VlcTick) {
        if self.count > 0 && self.count < DTSGEN_HISTORY_COUNT {
            let start = if self.count > (1 + self.reorder_depth) {
                self.count - (1 + self.reorder_depth)
            } else {
                0
            };
            if start < self.count {
                if self.history[start] > pts && self.reorder_depth < DTSGEN_REORDER_MAX {
                    self.reorder_depth += 1;
                }
            }
        }

        if self.count == DTSGEN_HISTORY_COUNT {
            self.ordered_dts[0] = pts;
            self.history.copy_within(1..self.count, 0);
        } else {
            self.history[self.count] = pts;
            self.ordered_dts[self.count] = pts;
            self.count += 1;
        }

        self.ordered_dts[..self.count].sort_unstable();
    }

    pub fn get_dts(&mut self) -> VlcTick {
        let mut dts = VLC_TICK_INVALID;

        if self.count > DTSGEN_REORDER_MAX {
            dts = self.ordered_dts[self.count - self.reorder_depth - 1];
        } else if self.count == 1 {
            dts = (self.history[0] - vlc_tick_from_ms(150)).max(VLC_TICK_0);
            self.starting_dts = dts;
            self.starting_diff = self.history[0] - dts;
        } else if self.count > 1 {
            let diff = (self.ordered_dts[self.count - 1] - self.ordered_dts[0])
                .min(self.starting_diff);
            self.starting_dts += diff / DTSGEN_REORDER_MAX as i64;
            dts = self.starting_dts;
        }

        dts
    }
}

/// Per-source state (`struct rtp_h26x_sys` in `h26x.h`).
pub struct RtpH26xSys {
    pub flags: u32,
    pub pts: VlcTick,
    pub packets: Vec<VlcFrame>,
    pub xps: Option<VlcFrame>,
    pub es: Box<dyn VlcRtpEs>,
    pub packetizer: Box<dyn Packetizer>,
    pub dtsgen: DtsGen,
}

impl RtpH26xSys {
    pub fn new(es: Box<dyn VlcRtpEs>, packetizer: Box<dyn Packetizer>) -> Self {
        let mut dtsgen = DtsGen::default();
        dtsgen.init();
        Self {
            flags: 0,
            pts: VLC_TICK_INVALID,
            packets: Vec::new(),
            xps: None,
            es,
            packetizer,
            dtsgen,
        }
    }

    pub fn clear(&mut self) {
        self.packets.clear();
        self.xps = None;
    }
}

/// Corresponds to `h26x_output()` in `h26x.h`.
pub fn h26x_output(
    sys: &mut RtpH26xSys,
    mut block: VlcFrame,
    pts: VlcTick,
    _pcr: bool,
    au_end: bool,
) {
    if let Some(xps) = sys.xps.take() {
        h26x_output(sys, xps, pts, _pcr, false);
    }

    if (block.flags & VLC_FRAME_FLAG_DISCONTINUITY) != 0 {
        sys.dtsgen.resync();
    }

    block.pts = pts;
    block.dts = VLC_TICK_INVALID;
    if au_end {
        block.flags |= VLC_FRAME_FLAG_AU_END;
    }

    let passes = if au_end { 2 } else { 1 };
    let mut pending = Some(block);
    for _ in 0..passes {
        let produced = sys.packetizer.packetize(pending.take());
        for mut out in produced {
            sys.dtsgen.add_next_pts(out.pts);
            out.dts = sys.dtsgen.get_dts();
            sys.es.send(out);
        }
    }
}

// ============================================================================
// RTP MPEG-4 Payload Parser (`modules/access/rtp/mpeg4.c`)
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum RtpMpeg4Mode {
    Video,
    Audio,
}

/// Payload type opaque configuration (`struct mpeg4_pt_opaque`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mpeg4PtOpaque {
    // RFC 3640
    pub stream_type: u8,
    pub size_length: u8,
    pub index_length: u8,
    pub index_delta_length: u8,
    pub constant_size: u8,
    pub cts_delta_length: u8,
    pub dts_delta_length: u8,
    pub random_access_indication: u8,
    pub auxiliary_data_size_length: u8,
    // RFC 6416
    pub object_id: u8,
    pub config: Option<VlcFrame>,
}

/// Instantiated RTP MPEG-4 payload type (`struct vlc_rtp_pt` + `mpeg4_pt_opaque`).
#[derive(Debug, Clone, PartialEq)]
pub struct RtpMpeg4Pt {
    pub mode: RtpMpeg4Mode,
    pub frequency: u32,
    pub number: u8,
    pub channel_count: u8,
    pub opaque: Mpeg4PtOpaque,
}

/// Converts a single ASCII hex digit to its nibble value (`0..=15`), returning `0` otherwise.
pub const fn hex_to_dec(c: u8) -> u8 {
    match c {
        b'0'..=b'9' => c - b'0',
        b'A'..=b'F' => c - b'A' + 10,
        b'a'..=b'f' => c - b'a' + 10,
        _ => 0,
    }
}

/// Decodes a hex-encoded `config=` string into a `VlcFrame` (`mpeg4_decode_config`).
pub fn mpeg4_decode_config(psz: &str) -> Option<VlcFrame> {
    let bytes = psz.as_bytes();
    let len = bytes.len() & !1usize;
    if len == 0 {
        return None;
    }
    let mut out = Vec::with_capacity(len / 2);
    for i in (0..len).step_by(2) {
        let v = (hex_to_dec(bytes[i]) << 4) | hex_to_dec(bytes[i + 1]);
        out.push(v);
    }
    Some(VlcFrame::new(out))
}

fn parse_strtod_u8(s: &str) -> u8 {
    let trimmed = s.trim_start();
    let mut end = 0;
    let bytes = trimmed.as_bytes();
    if end < bytes.len() && (bytes[end] == b'+' || bytes[end] == b'-') {
        end += 1;
    }
    let mut seen_digit = false;
    let mut seen_dot = false;
    while end < bytes.len() {
        let b = bytes[end];
        if b.is_ascii_digit() {
            seen_digit = true;
            end += 1;
        } else if b == b'.' && !seen_dot {
            seen_dot = true;
            end += 1;
        } else {
            break;
        }
    }
    if !seen_digit {
        return 0;
    }
    trimmed[..end]
        .parse::<f64>()
        .ok()
        .map(|v| {
            if !v.is_finite() || v < 0.0 {
                0
            } else if v >= 255.0 {
                255
            } else {
                v as u8
            }
        })
        .unwrap_or(0)
}

/// Opens and configures an RTP MPEG-4 payload parser from an SDP payload type (`rtp_mpeg4_open`).
pub fn rtp_mpeg4_open(desc: &VlcSdpPt) -> VlcResult<RtpMpeg4Pt> {
    let mut tmp_opaque = Mpeg4PtOpaque::default();
    let mode: RtpMpeg4Mode;

    // IETF RFC 6416
    if desc.name.eq_ignore_ascii_case("MP4V-ES") {
        mode = RtpMpeg4Mode::Video;
    } else if desc.name.eq_ignore_ascii_case("MP4A-LATM") {
        mode = RtpMpeg4Mode::Audio;
    } else if desc.name.eq_ignore_ascii_case("MPEG4-GENERIC") {
        // IETF RFC 3640
        if let Some(sprop) = vlc_sdp_fmtp_get_str(desc, "streamType").filter(|s| !s.is_empty()) {
            tmp_opaque.stream_type = parse_strtod_u8(sprop);
            if tmp_opaque.stream_type == MPEG4_ST_VISUAL_STREAM {
                mode = RtpMpeg4Mode::Video;
            } else if tmp_opaque.stream_type == MPEG4_ST_AUDIO_STREAM {
                mode = RtpMpeg4Mode::Audio;
            } else {
                return Err(VlcError::Unsupported(format!(
                    "unsupported MPEG4-GENERIC streamType {}",
                    tmp_opaque.stream_type
                )));
            }
        } else {
            // FFmpeg does not set the streamType accordingly
            mode = RtpMpeg4Mode::Audio;
        }

        // Get variables for our AU header
        if let Ok(v) = vlc_sdp_fmtp_get_u8(desc, "sizeLength") {
            tmp_opaque.size_length = v;
        }
        if tmp_opaque.size_length != 0 {
            if let Ok(v) = vlc_sdp_fmtp_get_u8(desc, "indexLength") {
                tmp_opaque.index_length = v;
            }
            if let Ok(v) = vlc_sdp_fmtp_get_u8(desc, "indexDeltaLength") {
                tmp_opaque.index_delta_length = v;
            }
        } else if let Ok(v) = vlc_sdp_fmtp_get_u8(desc, "constantSize") {
            tmp_opaque.constant_size = v;
        }

        if let Ok(v) = vlc_sdp_fmtp_get_u8(desc, "CTSDeltaLength") {
            tmp_opaque.cts_delta_length = v;
        }
        if let Ok(v) = vlc_sdp_fmtp_get_u8(desc, "DTSDeltaLength") {
            tmp_opaque.dts_delta_length = v;
        }
        if let Ok(v) = vlc_sdp_fmtp_get_u8(desc, "randomAccessIndication") {
            tmp_opaque.random_access_indication = v;
        }
        if let Ok(v) = vlc_sdp_fmtp_get_u8(desc, "auxiliaryDataSizeLength") {
            tmp_opaque.auxiliary_data_size_length = v;
        }
    } else {
        return Err(VlcError::Unsupported(format!(
            "unsupported RTP MPEG-4 payload format: {}",
            desc.name
        )));
    }

    if let Ok(v) = vlc_sdp_fmtp_get_u8(desc, "object") {
        tmp_opaque.object_id = v;
    }

    if let Some(sprop) = vlc_sdp_fmtp_get_str(desc, "config").filter(|s| !s.is_empty()) {
        tmp_opaque.config = mpeg4_decode_config(sprop);
    }

    Ok(RtpMpeg4Pt {
        mode,
        frequency: desc.clock_rate,
        number: 0,
        channel_count: desc.channel_count,
        opaque: tmp_opaque,
    })
}

/// Common per-source initialization (`rtp_mpeg4_init`).
pub fn rtp_mpeg4_init(
    pt: &RtpMpeg4Pt,
    fmt: &EsFormat,
    owner: &mut dyn VlcRtpPtOwner,
) -> Option<RtpH26xSys> {
    let es_cat = fmt.cat;
    let packetizer = owner.create_packetizer(fmt)?;
    let es = owner.request_es(packetizer.fmt_out());
    let mut sys = RtpH26xSys::new(es, packetizer);

    if es_cat == EsCategory::Video {
        if let Some(config) = &pt.opaque.config {
            sys.xps = Some(config.clone());
        }
    }

    Some(sys)
}

/// Initializes an MPEG-4 Video source (`rtp_mpeg4v_init`).
pub fn rtp_mpeg4v_init(pt: &RtpMpeg4Pt, owner: &mut dyn VlcRtpPtOwner) -> Option<RtpH26xSys> {
    let mut fmt = EsFormat::init(EsCategory::Video, VLC_CODEC_MP4V);
    fmt.packetized = false;
    rtp_mpeg4_init(pt, &fmt, owner)
}

/// Initializes an MPEG-4 Audio source (`rtp_mpeg4a_init`).
pub fn rtp_mpeg4a_init(pt: &RtpMpeg4Pt, owner: &mut dyn VlcRtpPtOwner) -> Option<RtpH26xSys> {
    let opaque = &pt.opaque;
    let mut fmt = EsFormat::init(EsCategory::Audio, VlcFourcc(0));
    fmt.packetized = false;

    if opaque.size_length == 0 && opaque.constant_size == 0 {
        // RFC 6416 is MP4A-LATM
        fmt.codec = audio_object_type_to_codec(opaque.object_id);
        fmt.original_fourcc = VLC_FOURCC_LATM;
    } else {
        // RFC 3640 MPEG4-GENERIC
        if let Some(config) = &opaque.config {
            let mut bs = BsReader::new(&config.data);
            if let Ok(cfg) = mpeg4_read_audio_specific_config(&mut bs, false) {
                fmt.codec = audio_object_type_to_codec(cfg.object_type);
                fmt.audio_rate = cfg.samplerate;
            } else {
                fmt.codec = VLC_CODEC_MP4A;
            }
        } else {
            fmt.codec = VLC_CODEC_MP4A;
        }
    }

    rtp_mpeg4_init(pt, &fmt, owner)
}

impl RtpMpeg4Pt {
    /// Initializes a per-source decoder instance according to `self.mode`.
    pub fn init(&self, owner: &mut dyn VlcRtpPtOwner) -> Option<RtpH26xSys> {
        match self.mode {
            RtpMpeg4Mode::Video => rtp_mpeg4v_init(self, owner),
            RtpMpeg4Mode::Audio => rtp_mpeg4a_init(self, owner),
        }
    }

    /// Destroys per-source state (`rtp_mpeg4_destroy`).
    pub fn destroy(&self, mut sys: Option<RtpH26xSys>) {
        if let Some(ref mut s) = sys {
            s.clear();
        }
    }

    /// Releases payload type configuration (`rtp_mpeg4_release`).
    pub fn release(mut self) {
        self.opaque.config = None;
    }

    /// Decodes an incoming RTP payload block (`rtp_mpeg4_decode`).
    pub fn decode(
        &self,
        sys: &mut RtpH26xSys,
        block: VlcFrame,
        info: &VlcRtpPktInfo,
    ) {
        rtp_mpeg4_decode(self, sys, block, info);
    }
}

/// Decodes an RTP MPEG-4 payload block (`rtp_mpeg4_decode`).
pub fn rtp_mpeg4_decode(
    pt: &RtpMpeg4Pt,
    sys: &mut RtpH26xSys,
    mut block: VlcFrame,
    info: &VlcRtpPktInfo,
) {
    let opaque = &pt.opaque;

    if opaque.size_length != 0 && block.data.len() > 2 {
        let mut au_index: Option<u32> = None;

        let mut au_headers_length = u16::from_be_bytes([block.data[0], block.data[1]]);
        let mut data_section_offset = 2usize.saturating_add((au_headers_length as usize + 7) / 8);
        if data_section_offset + 2 >= block.data.len() {
            return;
        }

        // AUX header parsing
        if opaque.auxiliary_data_size_length != 0 {
            let auxheader_data = &block.data[data_section_offset..];
            let auxheader_data_size = auxheader_data.len();
            let mut bs = BsReader::new(auxheader_data);
            let aux_size = bs.read(opaque.auxiliary_data_size_length) as usize;
            data_section_offset = data_section_offset
                .saturating_add((auxheader_data_size.saturating_add(aux_size) + 7) / 8);
            if data_section_offset >= block.data.len() {
                return;
            }
        }

        let mut data_section = &block.data[data_section_offset..];

        // AU header parsing
        let mut bs = BsReader::new(&block.data[2..]);

        while au_headers_length >= 8 {
            let pos = bs.pos();
            let au_size = if opaque.constant_size != 0 {
                opaque.constant_size as usize
            } else {
                bs.read(opaque.size_length) as usize
            };

            if opaque.index_length != 0 {
                if au_index.is_none() {
                    au_index = Some(bs.read(opaque.index_length));
                } else {
                    let _au_delta_index = bs.read(opaque.index_delta_length);
                }
            }

            let mut cts_delta: u32 = 0;
            let mut dts_delta: u32 = 0;
            let mut rap_flag: u32 = 0;

            if opaque.cts_delta_length != 0 && bs.read(1) != 0 {
                cts_delta = bs.read(opaque.cts_delta_length);
            }
            if opaque.dts_delta_length != 0 && bs.read(1) != 0 {
                dts_delta = bs.read(opaque.dts_delta_length);
            }
            if opaque.random_access_indication != 0 {
                rap_flag = bs.read(1);
            }

            if data_section.len() < au_size {
                return;
            }

            let au = VlcFrame::new(data_section[..au_size].to_vec());
            if cts_delta != 0 {
                block.pts = block
                    .pts
                    .saturating_add(vlc_tick_from_samples(cts_delta as i64, pt.frequency));
            }
            if dts_delta != 0 {
                block.dts = block
                    .pts
                    .saturating_sub(vlc_tick_from_samples(dts_delta as i64, pt.frequency));
            }
            if rap_flag != 0 {
                block.flags |= VLC_FRAME_FLAG_TYPE_I;
            }
            h26x_output(sys, au, block.pts, true, info.m);

            data_section = &data_section[au_size..];

            if bs.eof() || bs.error() {
                break;
            }
            let consumed = bs.pos().saturating_sub(pos);
            if consumed > au_headers_length as usize {
                break;
            }
            au_headers_length -= consumed as u16;
        }
    } else {
        let pts = block.pts;
        h26x_output(sys, block, pts, true, info.m);
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Clone, Default)]
    struct TestOwner {
        last_fmt: Option<EsFormat>,
        frames: Rc<RefCell<Vec<VlcFrame>>>,
    }

    struct SharedSink(Rc<RefCell<Vec<VlcFrame>>>);

    impl VlcRtpEs for SharedSink {
        fn send(&mut self, block: VlcFrame) {
            self.0.borrow_mut().push(block);
        }
    }

    impl VlcRtpPtOwner for TestOwner {
        fn create_packetizer(&mut self, fmt: &EsFormat) -> Option<Box<dyn Packetizer>> {
            self.last_fmt = Some(fmt.clone());
            Some(Box::new(PassthroughPacketizer::new(fmt.clone())))
        }

        fn request_es(&mut self, fmt: &EsFormat) -> Box<dyn VlcRtpEs> {
            self.last_fmt = Some(fmt.clone());
            Box::new(SharedSink(Rc::clone(&self.frames)))
        }
    }

    #[test]
    fn open_mpeg4_generic_audio_and_decode_aus() {
        let desc = VlcSdpPt {
            name: "MPEG4-GENERIC".to_string(),
            clock_rate: 48000,
            channel_count: 2,
            parameters: "streamtype=5;profile-level-id=1;mode=AAC-hbr;sizelength=13;indexlength=3;indexdeltalength=3;config=1190".to_string(),
        };
        let pt = rtp_mpeg4_open(&desc).expect("open MPEG4-GENERIC audio");
        assert_eq!(pt.mode, RtpMpeg4Mode::Audio);
        assert_eq!(pt.opaque.stream_type, MPEG4_ST_AUDIO_STREAM);
        assert_eq!(pt.opaque.size_length, 13);
        assert_eq!(pt.opaque.index_length, 3);
        assert_eq!(pt.opaque.index_delta_length, 3);
        assert_eq!(
            pt.opaque.config.as_ref().map(|c| c.data.as_slice()),
            Some(&[0x11, 0x90][..])
        );

        let mut owner = TestOwner::default();
        let mut sys = pt.init(&mut owner).expect("init audio source");
        let fmt = owner.last_fmt.expect("requested ES format");
        assert_eq!(fmt.cat, EsCategory::Audio);
        assert_eq!(fmt.codec, VLC_CODEC_MP4A);
        assert_eq!(fmt.audio_rate, 48000);
        assert!(!fmt.packetized);

        // Two AUs: lengths 3 and 2.
        // AU-headers-length = 32 bits (0x0020)
        // Header 1 (16 bits): size=3 (0b0_0000_0000_0011), idx=0 (0b000) -> 0x0018
        // Header 2 (16 bits): size=2 (0b0_0000_0000_0010), delta=1 (0b001) -> 0x0011
        let payload = vec![0x00, 0x20, 0x00, 0x18, 0x00, 0x11, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE];
        let mut pkt = VlcFrame::new(payload);
        pkt.pts = vlc_tick_from_sec(1);
        pt.decode(&mut sys, pkt, &VlcRtpPktInfo { m: true });

        let out = owner.frames.borrow();
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].data, vec![0xAA, 0xBB, 0xCC]);
        assert_eq!(out[1].data, vec![0xDD, 0xEE]);
        assert_ne!(out[0].flags & VLC_FRAME_FLAG_AU_END, 0);
        assert_eq!(out[0].pts, vlc_tick_from_sec(1));
    }

    #[test]
    fn open_mp4v_es_and_mp4a_latm_modes() {
        let video_desc = VlcSdpPt {
            name: "mp4v-es".to_string(),
            clock_rate: 90000,
            channel_count: 0,
            parameters: "profile-level-id=3;config=000001b001000001b58913000001000000012000c48d8800f50a041e1463000001b24c61766335382e35342e313030".to_string(),
        };
        let v_pt = rtp_mpeg4_open(&video_desc).expect("open MP4V-ES");
        assert_eq!(v_pt.mode, RtpMpeg4Mode::Video);
        let mut v_owner = TestOwner::default();
        let mut v_sys = v_pt.init(&mut v_owner).expect("init video");
        assert!(v_sys.xps.is_some());

        // Sending a video frame flushes `xps` first, then the video frame.
        let mut frame = VlcFrame::new(vec![0x00, 0x00, 0x01, 0xB6, 0x10]);
        frame.pts = vlc_tick_from_ms(500);
        v_pt.decode(&mut v_sys, frame, &VlcRtpPktInfo { m: true });
        assert!(v_sys.xps.is_none());
        let v_out = v_owner.frames.borrow();
        assert_eq!(v_out.len(), 2);
        assert_eq!(v_out[0].flags & VLC_FRAME_FLAG_AU_END, 0);
        assert_ne!(v_out[1].flags & VLC_FRAME_FLAG_AU_END, 0);

        let latm_desc = VlcSdpPt {
            name: "MP4A-LATM".to_string(),
            clock_rate: 44100,
            channel_count: 2,
            parameters: "cpresent=0;object=2".to_string(),
        };
        let a_pt = rtp_mpeg4_open(&latm_desc).expect("open MP4A-LATM");
        assert_eq!(a_pt.mode, RtpMpeg4Mode::Audio);
        let mut a_owner = TestOwner::default();
        let _a_sys = a_pt.init(&mut a_owner).expect("init LATM");
        let a_fmt = a_owner.last_fmt.expect("LATM ES format");
        assert_eq!(a_fmt.codec, VLC_CODEC_MP4A);
        assert_eq!(a_fmt.original_fourcc, VLC_FOURCC_LATM);
    }

    #[test]
    fn hex_config_and_aot_mapping_edge_cases() {
        assert_eq!(audio_object_type_to_codec(MPEG4_AOT_AAC_LC), VLC_CODEC_MP4A);
        assert_eq!(audio_object_type_to_codec(MPEG4_AOT_CELP), VLC_CODEC_QCELP);
        assert_eq!(audio_object_type_to_codec(MPEG4_AOT_NULL), VlcFourcc(0));

        // Odd length truncates trailing nibble like `len &= ~1U` in C.
        assert!(mpeg4_decode_config("").is_none());
        assert!(mpeg4_decode_config("A").is_none());
        let cfg = mpeg4_decode_config("12aF9").expect("decoded config");
        assert_eq!(cfg.data, vec![0x12, 0xAF]);

        // Unsupported payload name and unsupported streamType.
        let bad_pt = VlcSdpPt {
            name: "H264".to_string(),
            clock_rate: 90000,
            channel_count: 0,
            parameters: String::new(),
        };
        assert!(matches!(rtp_mpeg4_open(&bad_pt), Err(VlcError::Unsupported(_))));

        let bad_st = VlcSdpPt {
            name: "MPEG4-GENERIC".to_string(),
            clock_rate: 90000,
            channel_count: 0,
            parameters: "streamType=3".to_string(),
        };
        assert!(matches!(rtp_mpeg4_open(&bad_st), Err(VlcError::Unsupported(_))));
    }

    #[test]
    fn drop_truncated_rfc3640_packet_safely() {
        let desc = VlcSdpPt {
            name: "MPEG4-GENERIC".to_string(),
            clock_rate: 48000,
            channel_count: 1,
            parameters: "streamType=5;sizeLength=13;indexLength=3".to_string(),
        };
        let pt = rtp_mpeg4_open(&desc).unwrap();
        let mut owner = TestOwner::default();
        let mut sys = pt.init(&mut owner).unwrap();

        // Declares auHeadersLength=16 bits (2 bytes), data_section_offset=4,
        // so data_section_offset + 2 >= len (6 >= 5) -> dropped cleanly without panic.
        let pkt = VlcFrame::new(vec![0x00, 0x10, 0x00, 0x08, 0xFF]);
        pt.decode(&mut sys, pkt, &VlcRtpPktInfo { m: true });
        assert!(owner.frames.borrow().is_empty());
    }
}
