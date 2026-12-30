//! Pure-Rust port of `videolan/vlc` `modules/demux/smooth/playlist/CodecParameters.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/demux/smooth/playlist/CodecParameters.hpp`
//! - Copyright (C) 2021 VideoLabs, VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use crate::prelude::*;

/// Packed byte size of a standard `WAVEFORMATEX` header (`sizeof(WAVEFORMATEX)`).
pub const WAVEFORMATEX_SIZE: usize = 18;

/// Unknown codec FourCC (`VLC_CODEC_UNKNOWN`).
pub const VLC_CODEC_UNKNOWN: VlcFourcc = VlcFourcc::from_bytes(*b"undf");
/// H.264 / AVC video codec (`VLC_CODEC_H264`).
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
/// VC-1 video codec (`VLC_CODEC_VC1`).
pub const VLC_CODEC_VC1: VlcFourcc = VlcFourcc::from_bytes(*b"VC-1");
/// TTML subtitle codec (`VLC_CODEC_TTML`).
pub const VLC_CODEC_TTML: VlcFourcc = VlcFourcc::from_bytes(*b"stpp");

/// MPEG-4 AAC audio codec (`VLC_CODEC_MP4A`).
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
/// MPEG Audio (`VLC_CODEC_MPGA`).
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
/// MPEG Audio Layer 3 (`VLC_CODEC_MP3`).
pub const VLC_CODEC_MP3: VlcFourcc = VlcFourcc::from_bytes(*b"mp3 ");
/// Dolby AC-3 (`VLC_CODEC_A52`).
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
/// DTS Coherent Acoustics (`VLC_CODEC_DTS`).
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
/// Windows Media Audio v1 (`VLC_CODEC_WMA1`).
pub const VLC_CODEC_WMA1: VlcFourcc = VlcFourcc::from_bytes(*b"WMA1");
/// Windows Media Audio v2 (`VLC_CODEC_WMA2`).
pub const VLC_CODEC_WMA2: VlcFourcc = VlcFourcc::from_bytes(*b"WMA2");
/// Windows Media Audio 9 Professional (`VLC_CODEC_WMAP`).
pub const VLC_CODEC_WMAP: VlcFourcc = VlcFourcc::from_bytes(*b"WMAP");
/// Windows Media Audio 9 Lossless (`VLC_CODEC_WMAL`).
pub const VLC_CODEC_WMAL: VlcFourcc = VlcFourcc::from_bytes(*b"WMAL");
/// Windows Media Audio 9 Speech (`VLC_CODEC_WMAS`).
pub const VLC_CODEC_WMAS: VlcFourcc = VlcFourcc::from_bytes(*b"WMAS");
/// Apple Lossless Audio Codec (`VLC_CODEC_ALAC`).
pub const VLC_CODEC_ALAC: VlcFourcc = VlcFourcc::from_bytes(*b"alac");
/// Opus audio codec (`VLC_CODEC_OPUS`).
pub const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
/// Vorbis audio codec (`VLC_CODEC_VORBIS`).
pub const VLC_CODEC_VORBIS: VlcFourcc = VlcFourcc::from_bytes(*b"vorb");
/// FLAC audio codec (`VLC_CODEC_FLAC`).
pub const VLC_CODEC_FLAC: VlcFourcc = VlcFourcc::from_bytes(*b"flac");
/// Speex audio codec (`VLC_CODEC_SPEEX`).
pub const VLC_CODEC_SPEEX: VlcFourcc = VlcFourcc::from_bytes(*b"spx ");
/// AMR Narrowband (`VLC_CODEC_AMR_NB`).
pub const VLC_CODEC_AMR_NB: VlcFourcc = VlcFourcc::from_bytes(*b"samr");
/// AMR Wideband (`VLC_CODEC_AMR_WB`).
pub const VLC_CODEC_AMR_WB: VlcFourcc = VlcFourcc::from_bytes(*b"sawb");
/// A-Law PCM (`VLC_CODEC_ALAW`).
pub const VLC_CODEC_ALAW: VlcFourcc = VlcFourcc::from_bytes(*b"alaw");
/// Mu-Law PCM (`VLC_CODEC_MULAW`).
pub const VLC_CODEC_MULAW: VlcFourcc = VlcFourcc::from_bytes(*b"mlaw");
/// Microsoft ADPCM (`VLC_CODEC_ADPCM_MS`).
pub const VLC_CODEC_ADPCM_MS: VlcFourcc = VlcFourcc::from_bytes([b'm', b's', 0x00, 0x02]);
/// IMA ADPCM WAV (`VLC_CODEC_ADPCM_IMA_WAV`).
pub const VLC_CODEC_ADPCM_IMA_WAV: VlcFourcc = VlcFourcc::from_bytes([b'm', b's', 0x00, 0x11]);
/// Sony ATRAC3 (`VLC_CODEC_ATRAC3`).
pub const VLC_CODEC_ATRAC3: VlcFourcc = VlcFourcc::from_bytes(*b"atrc");
/// Raw audio (`araw`).
pub const VLC_CODEC_ARAW: VlcFourcc = VlcFourcc::from_bytes(*b"araw");
/// IEEE float audio (`aflt`).
pub const VLC_CODEC_AFLT: VlcFourcc = VlcFourcc::from_bytes(*b"aflt");

/// Smooth Streaming / ISO BMFF FourCC constants used by `CodecParameters`.
const FOURCC_AVC1: VlcFourcc = VlcFourcc::from_bytes(*b"AVC1");
const FOURCC_AVCB: VlcFourcc = VlcFourcc::from_bytes(*b"AVCB");
const FOURCC_H264_UPPER: VlcFourcc = VlcFourcc::from_bytes(*b"H264");
const FOURCC_WVC1: VlcFourcc = VlcFourcc::from_bytes(*b"WVC1");
const FOURCC_TTML_UPPER: VlcFourcc = VlcFourcc::from_bytes(*b"TTML");

/// Subset of `WAVE_FORMAT_*` tags from `vlc_codecs.h` used by `wf_tag_to_fourcc`.
const WAVE_FORMAT_TAG_TO_FOURCC: &[(u16, VlcFourcc, &str)] = &[
    (0x0001, VLC_CODEC_ARAW, "Raw audio"),
    (0x0002, VLC_CODEC_ADPCM_MS, "ADPCM"),
    (0x0003, VLC_CODEC_AFLT, "IEEE Float audio"),
    (0x0006, VLC_CODEC_ALAW, "A-Law"),
    (0x0007, VLC_CODEC_MULAW, "Mu-Law"),
    (0x0008, VLC_CODEC_DTS, "DTS Coherent Acoustics"),
    (0x000A, VLC_CODEC_WMAS, "Window Media Audio 9 Speech"),
    (0x0011, VLC_CODEC_ADPCM_IMA_WAV, "Ima-ADPCM"),
    (0x0050, VLC_CODEC_MPGA, "Mpeg Audio"),
    (0x0055, VLC_CODEC_MP3, "Mpeg Audio Layer 3"),
    (0x0057, VLC_CODEC_AMR_NB, "AMR NB"),
    (0x0058, VLC_CODEC_AMR_WB, "AMR Wideband"),
    (0x00FF, VLC_CODEC_MP4A, "MPEG-4 Audio"),
    (0x0160, VLC_CODEC_WMA1, "Window Media Audio v1"),
    (0x0161, VLC_CODEC_WMA2, "Window Media Audio v2"),
    (0x0162, VLC_CODEC_WMAP, "Window Media Audio 9 Professional"),
    (0x0163, VLC_CODEC_WMAL, "Window Media Audio 9 Lossless"),
    (0x0270, VLC_CODEC_ATRAC3, "Sony Atrac3"),
    (0x0272, VLC_CODEC_ATRAC3, "Sony Atrac3"),
    (0x0AAC, VLC_CODEC_MP4A, "MPEG-4 ADTS Audio"),
    (0x1600, VLC_CODEC_MP4A, "MPEG-4 ADTS Audio"),
    (0x1601, VLC_CODEC_MP4A, "MPEG-4 Audio"),
    (0x1602, VLC_CODEC_MP4A, "MPEG-4 LATM Audio"),
    (0x1610, VLC_CODEC_MP4A, "MPEG-4 Audio"),
    (0x2000, VLC_CODEC_A52, "DVM AC-3"),
    (0x2001, VLC_CODEC_DTS, "DTS Coherent Acoustics"),
    (0x4143, VLC_CODEC_MP4A, "MPEG-4 Audio (Divio)"),
    (0x566F, VLC_CODEC_VORBIS, "Vorbis Audio"),
    (0x6C61, VLC_CODEC_ALAC, "Apple Lossless"),
    (0x704F, VLC_CODEC_OPUS, "Opus Audio"),
    (0x706D, VLC_CODEC_MP4A, "MPEG-4 Audio"),
    (0x7361, VLC_CODEC_AMR_NB, "AMR NB"),
    (0x7362, VLC_CODEC_AMR_WB, "AMR Wideband"),
    (0xA106, VLC_CODEC_MP4A, "MPEG-4 Audio"),
    (0xA109, VLC_CODEC_SPEEX, "Speex Audio"),
    (0xF1AC, VLC_CODEC_FLAC, "FLAC Audio"),
];

/// Maps a Windows WAVE format tag (`wFormatTag`) to its VLC FourCC and description.
pub fn wf_tag_to_fourcc(tag: u16) -> (VlcFourcc, &'static str) {
    for &(entry_tag, fcc, name) in WAVE_FORMAT_TAG_TO_FOURCC {
        if entry_tag == tag {
            return (fcc, name);
        }
    }
    (VLC_CODEC_UNKNOWN, "Unknown")
}

/// Mirror of `WAVEFORMATEX` from `include/vlc_codecs.h`.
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

impl WaveFormatEx {
    /// Decodes a little-endian `WAVEFORMATEX` header if `data.len() >= WAVEFORMATEX_SIZE`.
    pub fn from_le_bytes(data: &[u8]) -> Option<Self> {
        if data.len() < WAVEFORMATEX_SIZE {
            return None;
        }
        Some(Self {
            w_format_tag: u16::from_le_bytes([data[0], data[1]]),
            n_channels: u16::from_le_bytes([data[2], data[3]]),
            n_samples_per_sec: u32::from_le_bytes([data[4], data[5], data[6], data[7]]),
            n_avg_bytes_per_sec: u32::from_le_bytes([data[8], data[9], data[10], data[11]]),
            n_block_align: u16::from_le_bytes([data[12], data[13]]),
            w_bits_per_sample: u16::from_le_bytes([data[14], data[15]]),
            cb_size: u16::from_le_bytes([data[16], data[17]]),
        })
    }
}

/// Audio stream parameters subset of `audio_format_t` populated by [`CodecParameters::init_and_fill_es_fmt`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AudioFormat {
    pub i_channels: u16,
    pub i_rate: u32,
    pub i_bitspersample: u16,
    pub i_blockalign: u16,
}

/// Elementary stream descriptor (`es_format_t`) populated by [`CodecParameters::init_and_fill_es_fmt`].
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct EsFormat {
    pub i_cat: EsCategory,
    pub i_codec: VlcFourcc,
    pub i_original_fourcc: VlcFourcc,
    pub i_bitrate: u32,
    pub audio: AudioFormat,
    pub extra: Vec<u8>,
}

impl EsFormat {
    /// Initializes an `EsFormat` with category `cat` and codec `codec` (`es_format_Init`).
    pub fn init(&mut self, cat: EsCategory, codec: VlcFourcc) {
        *self = Self {
            i_cat: cat,
            i_codec: codec,
            ..Self::default()
        };
    }
}

/// Port of `smooth::playlist::CodecParameters` from `modules/demux/smooth/playlist/CodecParameters.hpp`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CodecParameters {
    pub extradata: Vec<u8>,
    pub formatex: WaveFormatEx,
    pub fourcc: VlcFourcc,
    pub es_type: EsCategory,
}

impl CodecParameters {
    /// Constructs default zero-initialized `CodecParameters` (`fourcc = 0`, `es_type = Unknown`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the FourCC from a 4-byte ASCII code and infers `es_type` (`setFourCC`).
    pub fn set_fourcc(&mut self, fcc: &str) {
        let b = fcc.as_bytes();
        if b.len() == 4 {
            let code = VlcFourcc::from_bytes([b[0], b[1], b[2], b[3]]);
            self.fourcc = code;
            self.es_type = match code {
                FOURCC_AVC1 | FOURCC_AVCB | FOURCC_H264_UPPER | FOURCC_WVC1 => EsCategory::Video,
                FOURCC_TTML_UPPER => EsCategory::Spu,
                _ => EsCategory::Audio,
            };
        }
    }

    /// Parses a hex-encoded `WAVEFORMATEX` payload (`setWaveFormatEx`).
    pub fn set_wave_format_ex(&mut self, waveformat: &str) {
        let decoded = hex_decode(waveformat);
        self.from_wave_format_ex(&decoded);
    }

    /// Parses hex-encoded codec private data into `extradata` (`setCodecPrivateData`).
    pub fn set_codec_private_data(&mut self, extra: &str) {
        self.extradata = hex_decode(extra);
    }

    /// Sets the audio channel count (`setChannels`).
    pub fn set_channels(&mut self, channels: u16) {
        self.formatex.n_channels = channels;
    }

    /// Sets the audio packet size / block alignment (`setPacketSize`).
    pub fn set_packet_size(&mut self, packet_size: u16) {
        self.formatex.n_block_align = packet_size;
    }

    /// Sets the audio sampling rate in Hz (`setSamplingRate`).
    pub fn set_sampling_rate(&mut self, sampling_rate: u32) {
        self.formatex.n_samples_per_sec = sampling_rate;
    }

    /// Sets the audio bits per sample (`setBitsPerSample`).
    pub fn set_bits_per_sample(&mut self, bits_per_sample: u16) {
        self.formatex.w_bits_per_sample = bits_per_sample;
    }

    /// Resolves `fourcc` from a WAVE audio tag (`setAudioTag`).
    pub fn set_audio_tag(&mut self, tag: u16) {
        self.fourcc = wf_tag_to_fourcc(tag).0;
    }

    /// Initializes and fills an [`EsFormat`] from these codec parameters (`initAndFillEsFmt`).
    pub fn init_and_fill_es_fmt(&self, fmt: &mut EsFormat) {
        fmt.init(self.es_type, self.fourcc);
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
                fmt.audio.i_channels = self.formatex.n_channels;
                fmt.audio.i_rate = self.formatex.n_samples_per_sec;
                fmt.audio.i_bitspersample = self.formatex.w_bits_per_sample;
                fmt.audio.i_blockalign = self.formatex.n_block_align;
                fmt.i_bitrate = self.formatex.n_avg_bytes_per_sec.saturating_mul(8);
                fill_extradata(fmt, &self.extradata);
            }
            EsCategory::Spu | EsCategory::Unknown | EsCategory::Data => {}
        }
    }

    /// Populates `formatex`, `fourcc`, optional `extradata`, and `es_type = Audio` from raw `WAVEFORMATEX` bytes.
    fn from_wave_format_ex(&mut self, data: &[u8]) {
        if let Some(mut wf) = WaveFormatEx::from_le_bytes(data) {
            self.fourcc = wf_tag_to_fourcc(wf.w_format_tag).0;
            if data.len() > WAVEFORMATEX_SIZE {
                let trailing = data.len() - WAVEFORMATEX_SIZE;
                let cb_len = trailing.min(wf.cb_size as usize);
                wf.cb_size = cb_len as u16;
                if cb_len > 0 {
                    self.extradata = data[WAVEFORMATEX_SIZE..WAVEFORMATEX_SIZE + cb_len].to_vec();
                }
            }
            self.formatex = wf;
            self.es_type = EsCategory::Audio;
        }
    }

    /// Marks the stream category as video from a `VIDEOINFOHEADER` buffer (`fromVideoInfoHeader`).
    #[allow(dead_code)]
    fn from_video_info_header(&mut self, _data: &[u8]) {
        self.es_type = EsCategory::Video;
    }
}

fn fill_extradata(fmt: &mut EsFormat, extradata: &[u8]) {
    if !extradata.is_empty() {
        fmt.extra = extradata.to_vec();
    }
}

fn hex_decode(s: &str) -> Vec<u8> {
    s.as_bytes()
        .chunks_exact(2)
        .map(|pair| {
            std::str::from_utf8(pair)
                .ok()
                .and_then(|hex| u8::from_str_radix(hex, 16).ok())
                .unwrap_or(0)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_fourcc_classifies_streams_and_normalizes_video_codec() {
        let mut params = CodecParameters::new();
        params.set_fourcc("AVC1");
        params.set_codec_private_data("0164001f");
        assert_eq!(params.es_type, EsCategory::Video);
        assert_eq!(params.fourcc, FOURCC_AVC1);
        assert_eq!(params.extradata, vec![0x01, 0x64, 0x00, 0x1f]);

        let mut fmt = EsFormat::default();
        params.init_and_fill_es_fmt(&mut fmt);
        assert_eq!(fmt.i_cat, EsCategory::Video);
        assert_eq!(fmt.i_original_fourcc, FOURCC_AVC1);
        assert_eq!(fmt.i_codec, VLC_CODEC_H264);
        assert_eq!(fmt.extra, vec![0x01, 0x64, 0x00, 0x1f]);

        params.set_fourcc("TTML");
        assert_eq!(params.es_type, EsCategory::Spu);
    }

    #[test]
    fn set_wave_format_ex_parses_fields_and_cb_size_extradata() {
        // wFormatTag=0x00FF (AAC), nChannels=2, nSamplesPerSec=48000 (0x0000BB80),
        // nAvgBytesPerSec=16000 (0x00003E80), nBlockAlign=4, wBitsPerSample=16,
        // cbSize=2, extradata=[0x11, 0x90]
        let hex = "FF00020080BB0000803E00000400100002001190";
        let mut params = CodecParameters::new();
        params.set_wave_format_ex(hex);

        assert_eq!(params.es_type, EsCategory::Audio);
        assert_eq!(params.fourcc, VLC_CODEC_MP4A);
        assert_eq!(params.formatex.n_channels, 2);
        assert_eq!(params.formatex.n_samples_per_sec, 48_000);
        assert_eq!(params.formatex.n_avg_bytes_per_sec, 16_000);
        assert_eq!(params.formatex.n_block_align, 4);
        assert_eq!(params.formatex.w_bits_per_sample, 16);
        assert_eq!(params.formatex.cb_size, 2);
        assert_eq!(params.extradata, vec![0x11, 0x90]);

        let mut fmt = EsFormat::default();
        params.init_and_fill_es_fmt(&mut fmt);
        assert_eq!(fmt.i_cat, EsCategory::Audio);
        assert_eq!(fmt.audio.i_channels, 2);
        assert_eq!(fmt.audio.i_rate, 48_000);
        assert_eq!(fmt.audio.i_bitspersample, 16);
        assert_eq!(fmt.audio.i_blockalign, 4);
        assert_eq!(fmt.i_bitrate, 128_000);
        assert_eq!(fmt.extra, vec![0x11, 0x90]);
    }

    #[test]
    fn audio_setters_and_short_inputs_are_safe() {
        let mut params = CodecParameters::new();
        params.set_fourcc("TOO_LONG");
        assert_eq!(params.fourcc, VlcFourcc(0));
        assert_eq!(params.es_type, EsCategory::Unknown);

        params.set_wave_format_ex("FF00");
        assert_eq!(params.es_type, EsCategory::Unknown);

        params.set_fourcc("AACL");
        params.set_audio_tag(0x0162);
        params.set_channels(6);
        params.set_packet_size(1536);
        params.set_sampling_rate(44_100);
        params.set_bits_per_sample(24);

        assert_eq!(params.fourcc, VLC_CODEC_WMAP);
        assert_eq!(params.es_type, EsCategory::Audio);
        assert_eq!(params.formatex.n_channels, 6);
        assert_eq!(params.formatex.n_block_align, 1536);
        assert_eq!(params.formatex.n_samples_per_sec, 44_100);
        assert_eq!(params.formatex.w_bits_per_sample, 24);
    }
}
