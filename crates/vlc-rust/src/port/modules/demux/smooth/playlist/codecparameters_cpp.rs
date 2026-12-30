//! Pure-Rust port of `videolan/vlc` Smooth Streaming playlist codec parameters.
//!
//! Ported from upstream `modules/demux/smooth/playlist/CodecParameters.cpp`
//! (and companion declarations in `modules/demux/smooth/playlist/CodecParameters.hpp`,
//! `include/vlc_codecs.h`, and `include/vlc_es.h`).
//!
//! Upstream provenance:
//! Copyright (C) 2021 - VideoLabs, VideoLAN and VLC Authors
//! Licensed under GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//! GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::*;

/// Packed byte size of `WAVEFORMATEX` (`sizeof(WAVEFORMATEX)` in `vlc_codecs.h`).
pub const WAVEFORMATEX_SIZE: usize = 18;

// Core VLC FourCC constants referenced by `CodecParameters` and `wf_tag_to_fourcc`.
pub const VLC_CODEC_UNKNOWN: VlcFourcc = VlcFourcc::from_bytes(*b"undf");
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_VC1: VlcFourcc = VlcFourcc::from_bytes(*b"VC-1");
pub const VLC_CODEC_WMAP: VlcFourcc = VlcFourcc::from_bytes(*b"WMAP");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_TTML: VlcFourcc = VlcFourcc::from_bytes(*b"stpp");

// Smooth Streaming manifest FourCC tags.
pub const FOURCC_AVC1: VlcFourcc = VlcFourcc::from_bytes(*b"AVC1");
pub const FOURCC_AVCB: VlcFourcc = VlcFourcc::from_bytes(*b"AVCB");
pub const FOURCC_H264_UPPER: VlcFourcc = VlcFourcc::from_bytes(*b"H264");
pub const FOURCC_WVC1: VlcFourcc = VlcFourcc::from_bytes(*b"WVC1");
pub const FOURCC_TTML_TAG: VlcFourcc = VlcFourcc::from_bytes(*b"TTML");
pub const FOURCC_AACL: VlcFourcc = VlcFourcc::from_bytes(*b"AACL");

// WAVEFORMAT wFormatTag constants from `include/vlc_codecs.h`.
pub const WAVE_FORMAT_UNKNOWN: u16 = 0x0000;
pub const WAVE_FORMAT_PCM: u16 = 0x0001;
pub const WAVE_FORMAT_ADPCM: u16 = 0x0002;
pub const WAVE_FORMAT_IEEE_FLOAT: u16 = 0x0003;
pub const WAVE_FORMAT_ALAW: u16 = 0x0006;
pub const WAVE_FORMAT_MULAW: u16 = 0x0007;
pub const WAVE_FORMAT_DTS: u16 = 0x0008;
pub const WAVE_FORMAT_WMAS: u16 = 0x000a;
pub const WAVE_FORMAT_IMA_ADPCM: u16 = 0x0011;
pub const WAVE_FORMAT_YAMAHA_ADPCM: u16 = 0x0020;
pub const WAVE_FORMAT_TRUESPEECH: u16 = 0x0022;
pub const WAVE_FORMAT_GSM610: u16 = 0x0031;
pub const WAVE_FORMAT_MSNAUDIO: u16 = 0x0032;
pub const WAVE_FORMAT_AMR_NB_2: u16 = 0x0038;
pub const WAVE_FORMAT_MSG723: u16 = 0x0042;
pub const WAVE_FORMAT_SHARP_G726: u16 = 0x0045;
pub const WAVE_FORMAT_MPEG: u16 = 0x0050;
pub const WAVE_FORMAT_MPEGLAYER3: u16 = 0x0055;
pub const WAVE_FORMAT_AMR_NARROWBAND: u16 = 0x0057;
pub const WAVE_FORMAT_AMR_WIDEBAND: u16 = 0x0058;
pub const WAVE_FORMAT_DK4: u16 = 0x0061;
pub const WAVE_FORMAT_DK3: u16 = 0x0062;
pub const WAVE_FORMAT_G726_ADPCM: u16 = 0x0064;
pub const WAVE_FORMAT_VOXWARE_RT29: u16 = 0x0075;
pub const WAVE_FORMAT_AAC: u16 = 0x00ff;
pub const WAVE_FORMAT_VIVOG723: u16 = 0x0111;
pub const WAVE_FORMAT_SIPRO: u16 = 0x0130;
pub const WAVE_FORMAT_WMA1: u16 = 0x0160;
pub const WAVE_FORMAT_WMA2: u16 = 0x0161;
pub const WAVE_FORMAT_WMAP: u16 = 0x0162;
pub const WAVE_FORMAT_WMAL: u16 = 0x0163;
pub const WAVE_FORMAT_CREATIVE_ADPCM: u16 = 0x0200;
pub const WAVE_FORMAT_ULEAD_DV_AUDIO_NTSC: u16 = 0x0215;
pub const WAVE_FORMAT_ULEAD_DV_AUDIO_PAL: u16 = 0x0216;
pub const WAVE_FORMAT_ATRAC3: u16 = 0x0270;
pub const WAVE_FORMAT_SONY_ATRAC3: u16 = 0x0272;
pub const WAVE_FORMAT_IMC: u16 = 0x0401;
pub const WAVE_FORMAT_INDEO_AUDIO: u16 = 0x0402;
pub const WAVE_FORMAT_ON2_AVC: u16 = 0x0500;
pub const WAVE_FORMAT_ON2_AVC_2: u16 = 0x0501;
pub const WAVE_FORMAT_QNAP_ADTS: u16 = 0x0aac;
pub const WAVE_FORMAT_AAC_ADTS: u16 = 0x1600;
pub const WAVE_FORMAT_AAC_2: u16 = 0x1601;
pub const WAVE_FORMAT_AAC_LATM: u16 = 0x1602;
pub const WAVE_FORMAT_HEAAC: u16 = 0x1610;
pub const WAVE_FORMAT_A52: u16 = 0x2000;
pub const WAVE_FORMAT_DTSINC_DTS: u16 = 0x2001;
pub const WAVE_FORMAT_DIVIO_AAC: u16 = 0x4143;
pub const WAVE_FORMAT_VORBIS: u16 = 0x566f;
pub const WAVE_FORMAT_VORB_1: u16 = 0x674f;
pub const WAVE_FORMAT_VORB_2: u16 = 0x6750;
pub const WAVE_FORMAT_VORB_3: u16 = 0x6751;
pub const WAVE_FORMAT_VORB_1PLUS: u16 = 0x676f;
pub const WAVE_FORMAT_VORB_2PLUS: u16 = 0x6770;
pub const WAVE_FORMAT_VORB_3PLUS: u16 = 0x6771;
pub const WAVE_FORMAT_ALAC: u16 = 0x6c61;
pub const WAVE_FORMAT_OPUS: u16 = 0x704f;
pub const WAVE_FORMAT_AVCODEC_AAC: u16 = 0x706d;
pub const WAVE_FORMAT_AMR_NB: u16 = 0x7361;
pub const WAVE_FORMAT_AMR_WB: u16 = 0x7362;
pub const WAVE_FORMAT_GSM_AMR_FIXED: u16 = 0x7a21;
pub const WAVE_FORMAT_GSM_AMR: u16 = 0x7a22;
pub const WAVE_FORMAT_G723_1: u16 = 0xa100;
pub const WAVE_FORMAT_AAC_MS: u16 = 0xa106;
pub const WAVE_FORMAT_SPEEX: u16 = 0xa109;
pub const WAVE_FORMAT_FLAC: u16 = 0xf1ac;

/// Mapping table equivalent to `wave_format_tag_to_fourcc[]` in `include/vlc_codecs.h`.
const WAVE_FORMAT_TAG_TO_FOURCC: &[(u16, VlcFourcc, &str)] = &[
    (WAVE_FORMAT_PCM, VlcFourcc::from_bytes(*b"araw"), "Raw audio"),
    (WAVE_FORMAT_ADPCM, VlcFourcc::from_bytes(*b"ms\x00\x02"), "ADPCM"),
    (WAVE_FORMAT_IEEE_FLOAT, VlcFourcc::from_bytes(*b"aflt"), "IEEE Float audio"),
    (WAVE_FORMAT_ALAW, VlcFourcc::from_bytes(*b"alaw"), "A-Law"),
    (WAVE_FORMAT_MULAW, VlcFourcc::from_bytes(*b"mlaw"), "Mu-Law"),
    (WAVE_FORMAT_IMA_ADPCM, VlcFourcc::from_bytes(*b"ms\x00\x11"), "Ima-ADPCM"),
    (WAVE_FORMAT_CREATIVE_ADPCM, VlcFourcc::from_bytes(*b"ms\x00\xc0"), "Creative ADPCM"),
    (WAVE_FORMAT_YAMAHA_ADPCM, VlcFourcc::from_bytes(*b"ms\x00\x20"), "Yamaha ADPCM"),
    (WAVE_FORMAT_TRUESPEECH, VlcFourcc::from_bytes([0x22, 0x00, 0x00, 0x00]), "Truespeech"),
    (WAVE_FORMAT_GSM610, VlcFourcc::from_bytes(*b"agsm"), "Microsoft WAV GSM"),
    (WAVE_FORMAT_MSNAUDIO, VlcFourcc::from_bytes(*b"agsm"), "Microsoft MSN Audio"),
    (WAVE_FORMAT_SHARP_G726, VlcFourcc::from_bytes(*b"g726"), "G.726 ADPCM"),
    (WAVE_FORMAT_G726_ADPCM, VlcFourcc::from_bytes(*b"g726"), "G.726 ADPCM"),
    (WAVE_FORMAT_G723_1, VlcFourcc::from_bytes(*b"g721"), "G.723.1"),
    (WAVE_FORMAT_MSG723, VlcFourcc::from_bytes(*b"g721"), "Microsoft G.723 [G723.1]"),
    (WAVE_FORMAT_VIVOG723, VlcFourcc::from_bytes(*b"g721"), "Vivo G.723.1"),
    (WAVE_FORMAT_MPEGLAYER3, VlcFourcc::from_bytes(*b"mp3 "), "Mpeg Audio Layer 3"),
    (WAVE_FORMAT_MPEG, VlcFourcc::from_bytes(*b"mpga"), "Mpeg Audio"),
    (WAVE_FORMAT_AMR_NARROWBAND, VlcFourcc::from_bytes(*b"samr"), "AMR NB"),
    (WAVE_FORMAT_AMR_NB, VlcFourcc::from_bytes(*b"samr"), "AMR NB"),
    (WAVE_FORMAT_AMR_NB_2, VlcFourcc::from_bytes(*b"samr"), "AMR NB"),
    (WAVE_FORMAT_AMR_WIDEBAND, VlcFourcc::from_bytes(*b"sawb"), "AMR Wideband"),
    (WAVE_FORMAT_AMR_WB, VlcFourcc::from_bytes(*b"sawb"), "AMR Wideband"),
    (WAVE_FORMAT_SIPRO, VlcFourcc::from_bytes(*b"sipr"), "Sipr Audio"),
    (WAVE_FORMAT_A52, VlcFourcc::from_bytes(*b"a52 "), "DVM AC-3"),
    (WAVE_FORMAT_WMA1, VlcFourcc::from_bytes(*b"WMA1"), "Window Media Audio v1"),
    (WAVE_FORMAT_WMA2, VlcFourcc::from_bytes(*b"WMA2"), "Window Media Audio v2"),
    (WAVE_FORMAT_WMAP, VLC_CODEC_WMAP, "Window Media Audio 9 Professional"),
    (WAVE_FORMAT_WMAL, VlcFourcc::from_bytes(*b"WMAL"), "Window Media Audio 9 Lossless"),
    (WAVE_FORMAT_WMAS, VlcFourcc::from_bytes(*b"WMAS"), "Window Media Audio 9 Speech"),
    (WAVE_FORMAT_ATRAC3, VlcFourcc::from_bytes(*b"atrc"), "Sony Atrac3"),
    (WAVE_FORMAT_SONY_ATRAC3, VlcFourcc::from_bytes(*b"atrc"), "Sony Atrac3"),
    (WAVE_FORMAT_DK3, VlcFourcc::from_bytes(*b"ms\x00\x62"), "Duck DK3"),
    (WAVE_FORMAT_DK4, VlcFourcc::from_bytes(*b"ms\x00\x61"), "Duck DK4"),
    (WAVE_FORMAT_DTSINC_DTS, VlcFourcc::from_bytes(*b"dts "), "DTS Coherent Acoustics"),
    (WAVE_FORMAT_DTS, VlcFourcc::from_bytes(*b"dts "), "DTS Coherent Acoustics"),
    (WAVE_FORMAT_DIVIO_AAC, VLC_CODEC_MP4A, "MPEG-4 Audio (Divio)"),
    (WAVE_FORMAT_AAC, VLC_CODEC_MP4A, "MPEG-4 Audio"),
    (WAVE_FORMAT_QNAP_ADTS, VLC_CODEC_MP4A, "MPEG-4 ADTS Audio"),
    (WAVE_FORMAT_AAC_ADTS, VLC_CODEC_MP4A, "MPEG-4 ADTS Audio"),
    (WAVE_FORMAT_AAC_2, VLC_CODEC_MP4A, "MPEG-4 Audio"),
    (WAVE_FORMAT_AAC_LATM, VLC_CODEC_MP4A, "MPEG-4 LATM Audio"),
    (WAVE_FORMAT_HEAAC, VLC_CODEC_MP4A, "MPEG-4 Audio"),
    (WAVE_FORMAT_ALAC, VlcFourcc::from_bytes(*b"alac"), "Apple Lossless"),
    (WAVE_FORMAT_OPUS, VlcFourcc::from_bytes(*b"Opus"), "Opus Audio"),
    (WAVE_FORMAT_AVCODEC_AAC, VLC_CODEC_MP4A, "MPEG-4 Audio"),
    (WAVE_FORMAT_AAC_MS, VLC_CODEC_MP4A, "MPEG-4 Audio"),
    (WAVE_FORMAT_VORBIS, VlcFourcc::from_bytes(*b"vorb"), "Vorbis Audio"),
    (WAVE_FORMAT_VORB_1, VlcFourcc::from_bytes(*b"vor1"), "Vorbis 1 Audio"),
    (WAVE_FORMAT_VORB_1PLUS, VlcFourcc::from_bytes(*b"vo1+"), "Vorbis 1+ Audio"),
    (WAVE_FORMAT_VORB_2, VlcFourcc::from_bytes(*b"vor2"), "Vorbis 2 Audio"),
    (WAVE_FORMAT_VORB_2PLUS, VlcFourcc::from_bytes(*b"vo2+"), "Vorbis 2+ Audio"),
    (WAVE_FORMAT_VORB_3, VlcFourcc::from_bytes(*b"vor3"), "Vorbis 3 Audio"),
    (WAVE_FORMAT_VORB_3PLUS, VlcFourcc::from_bytes(*b"vo3+"), "Vorbis 3+ Audio"),
    (WAVE_FORMAT_SPEEX, VlcFourcc::from_bytes(*b"spx "), "Speex Audio"),
    (WAVE_FORMAT_FLAC, VlcFourcc::from_bytes(*b"flac"), "FLAC Audio"),
    (WAVE_FORMAT_GSM_AMR_FIXED, VlcFourcc::from_bytes(*b"samr"), "GSM-AMR Audio CBR, no SID"),
    (WAVE_FORMAT_GSM_AMR, VlcFourcc::from_bytes(*b"samr"), "GSM-AMR Audio VBR, SID"),
    (
        WAVE_FORMAT_ULEAD_DV_AUDIO_NTSC,
        VlcFourcc::from_bytes([b'm', b's', 0x02, 0x15]),
        "Ulead DV audio NTSC",
    ),
    (
        WAVE_FORMAT_ULEAD_DV_AUDIO_PAL,
        VlcFourcc::from_bytes([b'm', b's', 0x02, 0x16]),
        "Ulead DV audio PAL",
    ),
    (
        WAVE_FORMAT_IMC,
        VlcFourcc::from_bytes([0x01, 0x04, 0x00, 0x00]),
        "IMC",
    ),
    (
        WAVE_FORMAT_INDEO_AUDIO,
        VlcFourcc::from_bytes([b'm', b's', 0x04, 0x02]),
        "Indeo Audio Coder",
    ),
    (
        WAVE_FORMAT_VOXWARE_RT29,
        VlcFourcc::from_bytes([b'm', b's', 0x00, 0x75]),
        "VoxWare MetaSound",
    ),
    (
        WAVE_FORMAT_ON2_AVC,
        VlcFourcc::from_bytes([b'm', b's', 0x05, 0x00]),
        "On2 Audio for Video Codec (VP7)",
    ),
    (
        WAVE_FORMAT_ON2_AVC_2,
        VlcFourcc::from_bytes([b'm', b's', 0x05, 0x00]),
        "On2 Audio for Video Codec (VP6)",
    ),
];

/// Converts a Windows `WAVEFORMATEX` `wFormatTag` to `(VlcFourcc, description)`.
///
/// Mirrors `wf_tag_to_fourcc` in `include/vlc_codecs.h`.
pub fn wf_tag_to_fourcc(tag: u16) -> (VlcFourcc, &'static str) {
    if tag != WAVE_FORMAT_UNKNOWN {
        for &(entry_tag, fourcc, name) in WAVE_FORMAT_TAG_TO_FOURCC {
            if entry_tag == tag {
                return (fourcc, name);
            }
        }
    }
    (VLC_CODEC_UNKNOWN, "Unknown")
}

/// Safe pure-Rust representation of `WAVEFORMATEX` from `include/vlc_codecs.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WaveFormatEx {
    pub w_format_tag: u16,
    pub n_channels: u16,
    pub n_samples_per_sec: u32,
    pub n_avg_bytes_per_sec: u32,
    pub n_block_align: u16,
    pub w_bits_per_sample: u16,
    pub cb_size: u16,
}

/// Audio stream description fields from `audio_format_t` (`include/vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AudioFormat {
    pub i_format: VlcFourcc,
    pub i_rate: u32,
    pub i_bitspersample: u32,
    pub i_blockalign: u32,
    pub i_channels: u8,
}

/// Safe pure-Rust representation of `es_format_t` (`include/vlc_es.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub i_cat: EsCategory,
    pub i_codec: VlcFourcc,
    pub i_original_fourcc: VlcFourcc,
    pub i_id: i32,
    pub i_group: i32,
    pub i_priority: i32,
    pub audio: AudioFormat,
    pub i_bitrate: u32,
    pub i_profile: i32,
    pub i_level: i32,
    pub b_packetized: bool,
    pub extra: Vec<u8>,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self::init(EsCategory::Unknown, VlcFourcc(0))
    }
}

impl EsFormat {
    /// Initializes an `EsFormat` matching `es_format_Init(fmt, i_cat, i_codec)`.
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            i_cat: cat,
            i_codec: codec,
            i_original_fourcc: VlcFourcc(0),
            i_id: -1,
            i_group: -1,
            i_priority: 0,
            audio: AudioFormat {
                i_format: if cat == EsCategory::Audio { codec } else { VlcFourcc(0) },
                ..AudioFormat::default()
            },
            i_bitrate: 0,
            i_profile: -1,
            i_level: -1,
            b_packetized: true,
            extra: Vec::new(),
        }
    }

    /// Re-initializes an existing `EsFormat` in place (`es_format_Init`).
    pub fn reset(&mut self, cat: EsCategory, codec: VlcFourcc) {
        *self = Self::init(cat, codec);
    }
}

/// Decodes an even-length hexadecimal string into bytes, matching `HexDecode` in
/// `CodecParameters.cpp` (`std::strtoul(s.substr(i*2, 2).c_str(), nullptr, 16)`).
pub fn hex_decode(s: &str) -> Vec<u8> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks_exact(2) {
        out.push(parse_hex_pair(pair));
    }
    out
}

fn parse_hex_pair(pair: &[u8]) -> u8 {
    let mut idx = 0;
    while idx < pair.len() && pair[idx].is_ascii_whitespace() {
        idx += 1;
    }
    let mut acc: u8 = 0;
    while idx < pair.len() {
        let digit = match pair[idx] {
            b'0'..=b'9' => pair[idx] - b'0',
            b'a'..=b'f' => pair[idx] - b'a' + 10,
            b'A'..=b'F' => pair[idx] - b'A' + 10,
            _ => break,
        };
        acc = acc.wrapping_mul(16).wrapping_add(digit);
        idx += 1;
    }
    acc
}

fn get_u16_le(slice: &[u8]) -> u16 {
    u16::from_le_bytes([slice[0], slice[1]])
}

fn get_u32_le(slice: &[u8]) -> u32 {
    u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]])
}

fn fill_extradata(fmt: &mut EsFormat, extradata: &[u8]) {
    if !extradata.is_empty() {
        fmt.extra.clear();
        fmt.extra.extend_from_slice(extradata);
    }
}

/// Smooth Streaming codec parameters parsed from ISM/ISMC manifest attributes
/// (`smooth::playlist::CodecParameters`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CodecParameters {
    pub extradata: Vec<u8>,
    pub formatex: WaveFormatEx,
    pub fourcc: VlcFourcc,
    pub es_type: EsCategory,
}

impl Default for CodecParameters {
    fn default() -> Self {
        Self::new()
    }
}

impl CodecParameters {
    /// Creates zeroed `CodecParameters` with `EsCategory::Unknown` and `fourcc == 0`.
    pub fn new() -> Self {
        Self {
            extradata: Vec::new(),
            formatex: WaveFormatEx::default(),
            fourcc: VlcFourcc(0),
            es_type: EsCategory::Unknown,
        }
    }

    /// Sets `extradata` from a hex-encoded `CodecPrivateData` attribute.
    pub fn set_codec_private_data(&mut self, extra: &str) {
        self.extradata = hex_decode(extra);
        if self.fourcc == VLC_CODEC_WMAP {
            // fromWaveFormatEx(const std::string &extra);
        }
    }

    /// Decodes a hex-encoded `WaveFormatEx` attribute and parses its fields.
    pub fn set_wave_format_ex(&mut self, waveformat: &str) {
        let decoded = hex_decode(waveformat);
        self.from_wave_format_ex(&decoded);
    }

    /// Sets the audio channel count (`formatex.nChannels`).
    pub fn set_channels(&mut self, channels: u16) {
        self.formatex.n_channels = channels;
    }

    /// Sets the audio packet/block alignment size (`formatex.nBlockAlign`).
    pub fn set_packet_size(&mut self, packet_size: u16) {
        self.formatex.n_block_align = packet_size;
    }

    /// Sets the audio sampling rate in Hz (`formatex.nSamplesPerSec`).
    pub fn set_sampling_rate(&mut self, sampling_rate: u32) {
        self.formatex.n_samples_per_sec = sampling_rate;
    }

    /// Sets the audio sample bit depth (`formatex.wBitsPerSample`).
    pub fn set_bits_per_sample(&mut self, bits_per_sample: u16) {
        self.formatex.w_bits_per_sample = bits_per_sample;
    }

    /// Resolves `fourcc` from an audio `AudioTag` (`wFormatTag`).
    pub fn set_audio_tag(&mut self, tag: u16) {
        self.fourcc = wf_tag_to_fourcc(tag).0;
    }

    /// Initializes and populates an [`EsFormat`] from the parsed codec parameters.
    pub fn init_and_fill_es_fmt(&self, fmt: &mut EsFormat) {
        fmt.reset(self.es_type, self.fourcc);
        fmt.i_original_fourcc = fmt.i_codec;
        match fmt.i_cat {
            EsCategory::Video => {
                if fmt.i_codec == FOURCC_AVC1
                    || fmt.i_codec == FOURCC_AVCB
                    || fmt.i_codec == FOURCC_H264_UPPER
                {
                    fmt.i_codec = VLC_CODEC_H264;
                } else if fmt.i_codec == FOURCC_WVC1 {
                    fmt.i_codec = VLC_CODEC_VC1;
                }

                fill_extradata(fmt, &self.extradata);
            }
            EsCategory::Audio => {
                fmt.audio.i_channels = self.formatex.n_channels as u8;
                fmt.audio.i_rate = self.formatex.n_samples_per_sec;
                fmt.audio.i_bitspersample = u32::from(self.formatex.w_bits_per_sample);
                fmt.audio.i_blockalign = u32::from(self.formatex.n_block_align);
                fmt.i_bitrate = self.formatex.n_avg_bytes_per_sec.saturating_mul(8); // FIXME (use bitrate) ?

                fill_extradata(fmt, &self.extradata);
            }
            EsCategory::Spu | EsCategory::Unknown | EsCategory::Data => {}
        }
    }

    /// Sets `fourcc` and infers `es_type` from a 4-character FourCC string.
    pub fn set_fourcc(&mut self, fcc: &str) {
        let bytes = fcc.as_bytes();
        if bytes.len() == 4 {
            self.fourcc = VlcFourcc::from_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            self.es_type = match self.fourcc {
                FOURCC_AVC1 | FOURCC_AVCB | FOURCC_H264_UPPER | FOURCC_WVC1 => EsCategory::Video,
                FOURCC_TTML_TAG => EsCategory::Spu,
                fcc if fcc == FOURCC_AACL || fcc == VLC_CODEC_WMAP => EsCategory::Audio,
                _ => EsCategory::Audio,
            };
        }
    }

    /// Parses raw little-endian `WAVEFORMATEX` bytes (plus optional trailing extradata).
    pub fn from_wave_format_ex(&mut self, data: &[u8]) {
        if data.len() >= WAVEFORMATEX_SIZE {
            self.formatex.w_format_tag = get_u16_le(&data[0..2]);
            self.fourcc = wf_tag_to_fourcc(self.formatex.w_format_tag).0;
            self.formatex.n_channels = get_u16_le(&data[2..4]);
            self.formatex.n_samples_per_sec = get_u32_le(&data[4..8]);
            self.formatex.n_avg_bytes_per_sec = get_u32_le(&data[8..12]);
            self.formatex.n_block_align = get_u16_le(&data[12..14]);
            self.formatex.w_bits_per_sample = get_u16_le(&data[14..16]);
            self.formatex.cb_size = get_u16_le(&data[16..18]);
            if data.len() > WAVEFORMATEX_SIZE {
                let extra_len =
                    (data.len() - WAVEFORMATEX_SIZE).min(usize::from(self.formatex.cb_size));
                self.formatex.cb_size = extra_len as u16;
                if self.formatex.cb_size != 0 {
                    self.extradata =
                        data[WAVEFORMATEX_SIZE..WAVEFORMATEX_SIZE + extra_len].to_vec();
                }
            }
            self.es_type = EsCategory::Audio;
        }
    }

    /// Marks the stream as video (placeholder matching upstream `fromVideoInfoHeader`).
    pub fn from_video_info_header(&mut self, _data: &[u8]) {
        // VIDEOINFOHEADER
        self.es_type = EsCategory::Video;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_state_and_set_fourcc_categories() {
        let mut params = CodecParameters::new();
        assert_eq!(params.es_type, EsCategory::Unknown);
        assert_eq!(params.fourcc, VlcFourcc(0));
        assert!(params.extradata.is_empty());

        params.set_fourcc("AVC1");
        assert_eq!(params.fourcc, FOURCC_AVC1);
        assert_eq!(params.es_type, EsCategory::Video);

        params.set_fourcc("TTML");
        assert_eq!(params.fourcc, FOURCC_TTML_TAG);
        assert_eq!(params.es_type, EsCategory::Spu);

        params.set_fourcc("AACL");
        assert_eq!(params.fourcc, FOURCC_AACL);
        assert_eq!(params.es_type, EsCategory::Audio);

        // Non-4-byte strings are ignored without altering existing state.
        params.set_fourcc("TOO_LONG");
        assert_eq!(params.fourcc, FOURCC_AACL);
        assert_eq!(params.es_type, EsCategory::Audio);
    }

    #[test]
    fn init_and_fill_es_fmt_video_remapping_and_extradata() {
        let mut params = CodecParameters::new();
        params.set_fourcc("AVCB");
        params.set_codec_private_data("000000016764001f");

        let mut fmt = EsFormat::default();
        params.init_and_fill_es_fmt(&mut fmt);
        assert_eq!(fmt.i_cat, EsCategory::Video);
        assert_eq!(fmt.i_original_fourcc, FOURCC_AVCB);
        assert_eq!(fmt.i_codec, VLC_CODEC_H264);
        assert_eq!(fmt.extra, vec![0x00, 0x00, 0x00, 0x01, 0x67, 0x64, 0x00, 0x1f]);

        params.set_fourcc("WVC1");
        params.init_and_fill_es_fmt(&mut fmt);
        assert_eq!(fmt.i_original_fourcc, FOURCC_WVC1);
        assert_eq!(fmt.i_codec, VLC_CODEC_VC1);
    }

    #[test]
    fn wave_format_ex_hex_parse_and_audio_es_fmt() {
        // wFormatTag=0x0162 (WMAP), nChannels=2, nSamplesPerSec=48000,
        // nAvgBytesPerSec=16000, nBlockAlign=2048, wBitsPerSample=16, cbSize=4,
        // followed by 4 extradata bytes (deadbeef) + 1 trailing ignored byte (99).
        let hex = "6201020080bb0000803e0000000810000400deadbeef99";
        let mut params = CodecParameters::new();
        params.set_wave_format_ex(hex);

        assert_eq!(params.es_type, EsCategory::Audio);
        assert_eq!(params.fourcc, VLC_CODEC_WMAP);
        assert_eq!(params.formatex.w_format_tag, WAVE_FORMAT_WMAP);
        assert_eq!(params.formatex.n_channels, 2);
        assert_eq!(params.formatex.n_samples_per_sec, 48_000);
        assert_eq!(params.formatex.n_avg_bytes_per_sec, 16_000);
        assert_eq!(params.formatex.n_block_align, 2048);
        assert_eq!(params.formatex.w_bits_per_sample, 16);
        assert_eq!(params.formatex.cb_size, 4);
        assert_eq!(params.extradata, vec![0xde, 0xad, 0xbe, 0xef]);

        let mut fmt = EsFormat::default();
        params.init_and_fill_es_fmt(&mut fmt);
        assert_eq!(fmt.i_cat, EsCategory::Audio);
        assert_eq!(fmt.i_codec, VLC_CODEC_WMAP);
        assert_eq!(fmt.audio.i_channels, 2);
        assert_eq!(fmt.audio.i_rate, 48_000);
        assert_eq!(fmt.audio.i_bitspersample, 16);
        assert_eq!(fmt.audio.i_blockalign, 2048);
        assert_eq!(fmt.i_bitrate, 128_000);
        assert_eq!(fmt.extra, vec![0xde, 0xad, 0xbe, 0xef]);
    }

    #[test]
    fn setters_audio_tag_and_edge_cases() {
        let mut params = CodecParameters::new();
        params.set_audio_tag(WAVE_FORMAT_MPEGLAYER3);
        assert_eq!(params.fourcc, VlcFourcc::from_bytes(*b"mp3 "));

        params.set_channels(6);
        params.set_packet_size(768);
        params.set_sampling_rate(44_100);
        params.set_bits_per_sample(24);
        assert_eq!(params.formatex.n_channels, 6);
        assert_eq!(params.formatex.n_block_align, 768);
        assert_eq!(params.formatex.n_samples_per_sec, 44_100);
        assert_eq!(params.formatex.w_bits_per_sample, 24);

        // Short WaveFormatEx (< 18 bytes) leaves es_type unchanged.
        params.from_wave_format_ex(&[0x01, 0x00, 0x02]);
        assert_eq!(params.es_type, EsCategory::Unknown);

        params.from_video_info_header(&[]);
        assert_eq!(params.es_type, EsCategory::Video);

        // Odd-length and non-hex characters do not panic.
        assert_eq!(hex_decode("0affz"), vec![0x0a, 0xff]);
        assert_eq!(hex_decode("1gzz"), vec![0x01, 0x00]);
    }
}
