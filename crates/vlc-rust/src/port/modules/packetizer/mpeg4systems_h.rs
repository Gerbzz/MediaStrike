//! Pure-Rust port of `videolan/vlc` `modules/packetizer/mpeg4systems.h`:
//! MPEG-4 ISO/IEC 14496-1 Object Type Indications, Stream Types, and
//! ObjectType-to-codec mapping.
//!
//! Upstream provenance:
//! - Source: `modules/packetizer/mpeg4systems.h`
//! - Copyright (C) 2001-2024 VLC authors, VideoLAN and VideoLabs
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later)

use crate::prelude::*;
use std::convert::TryFrom;

// ---------------------------------------------------------------------------
// FourCC codec constants from `include/vlc_fourcc.h`
// ---------------------------------------------------------------------------

pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
pub const VLC_CODEC_VVC: VlcFourcc = VlcFourcc::from_bytes(*b"h266");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_ALS: VlcFourcc = VlcFourcc::from_bytes(*b"als ");
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_JPEG: VlcFourcc = VlcFourcc::from_bytes(*b"jpeg");
pub const VLC_CODEC_PNG: VlcFourcc = VlcFourcc::from_bytes(*b"png ");
pub const VLC_CODEC_MJ2C: VlcFourcc = VlcFourcc::from_bytes(*b"MJ2C");
pub const VLC_CODEC_VC1: VlcFourcc = VlcFourcc::from_bytes(*b"VC-1");
pub const VLC_CODEC_DIRAC: VlcFourcc = VlcFourcc::from_bytes(*b"drac");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
pub const VLC_CODEC_VP9: VlcFourcc = VlcFourcc::from_bytes(*b"VP90");
pub const VLC_CODEC_VORBIS: VlcFourcc = VlcFourcc::from_bytes(*b"vorb");
pub const VLC_CODEC_QCELP: VlcFourcc = VlcFourcc::from_bytes(*b"Qclp");

// ---------------------------------------------------------------------------
// DTS profile constants from `modules/packetizer/dts_header.h`
// ---------------------------------------------------------------------------

pub const PROFILE_DTS_INVALID: i32 = -1;
pub const PROFILE_DTS: i32 = 0;
pub const PROFILE_DTS_HD: i32 = 1;
pub const PROFILE_DTS_EXPRESS: i32 = 2;

// ---------------------------------------------------------------------------
// MPEG-4 ObjectTypeIndication constants (`enum MPEG4_objectTypeIndication`)
// ---------------------------------------------------------------------------

pub const MPEG4_OT_FORBIDDEN: u8 = 0x00;
pub const MPEG4_OT_SYSTEMS_14496_1: u8 = 0x01;
pub const MPEG4_OT_SYSTEMS_14496_1_BIFS_V2: u8 = 0x02;
pub const MPEG4_OT_INTERACTION_STREAM: u8 = 0x03;
pub const MPEG4_OT_EXTENDED_BIFS_CONFIGURATION: u8 = 0x04;
pub const MPEG4_OT_AFX: u8 = 0x05;
pub const MPEG4_OT_FONT_DATA_STREAM: u8 = 0x06;
pub const MPEG4_OT_SYNTHESIZED_TEXTURE_STREAM: u8 = 0x07;
pub const MPEG4_OT_STREAMING_TEXT_STREAM: u8 = 0x08;
pub const MPEG4_OT_LASER_STREAM: u8 = 0x09;
pub const MPEG4_OT_SAF_STREAM: u8 = 0x0A;
// 0x0B..=0x1F reserved for ISO
pub const MPEG4_OT_VISUAL_ISO_IEC_14496_2: u8 = 0x20;
pub const MPEG4_OT_VISUAL_ISO_IEC_14496_10_H264: u8 = 0x21;
pub const MPEG4_OT_ISO_IEC_14496_10_H264_PARAMETER_SETS: u8 = 0x22;
pub const MPEG4_OT_VISUAL_ISO_IEC_23008_2_H265: u8 = 0x23;
// 0x24..=0x3F reserved for ISO (note: 0x33 is used for H.266 / VVC)
pub const MPEG4_OT_AUDIO_ISO_IEC_14496_3: u8 = 0x40;
// 0x41..=0x5F reserved for ISO
pub const MPEG4_OT_VISUAL_ISO_IEC_13818_2_SIMPLE_PROFILE: u8 = 0x60;
pub const MPEG4_OT_VISUAL_ISO_IEC_13818_2_MAIN_PROFILE: u8 = 0x61;
pub const MPEG4_OT_VISUAL_ISO_IEC_13818_2_SNR_PROFILE: u8 = 0x62;
pub const MPEG4_OT_VISUAL_ISO_IEC_13818_2_SPATIAL_PROFILE: u8 = 0x63;
pub const MPEG4_OT_VISUAL_ISO_IEC_13818_2_HIGH_PROFILE: u8 = 0x64;
pub const MPEG4_OT_VISUAL_ISO_IEC_13818_2_422_PROFILE: u8 = 0x65;
pub const MPEG4_OT_AUDIO_ISO_IEC_13818_7_MAIN_PROFILE: u8 = 0x66;
pub const MPEG4_OT_AUDIO_ISO_IEC_13818_7_LC_PROFILE: u8 = 0x67;
pub const MPEG4_OT_AUDIO_ISO_IEC_13818_7_SSR_PROFILE: u8 = 0x68;
pub const MPEG4_OT_AUDIO_ISO_IEC_13818_3: u8 = 0x69;
pub const MPEG4_OT_VISUAL_ISO_IEC_11172_2: u8 = 0x6A;
pub const MPEG4_OT_AUDIO_ISO_IEC_11172_3: u8 = 0x6B;
pub const MPEG4_OT_VISUAL_ISO_IEC_10918_1_JPEG: u8 = 0x6C;
pub const MPEG4_OT_PORTABLE_NETWORK_GRAPHICS: u8 = 0x6D;
pub const MPEG4_OT_VISUAL_ISO_IEC_15444_1_JPEG2000: u8 = 0x6E;
// 0x6F..=0x9F reserved for ISO
pub const MPEG4_OT_3GPP2_EVRC_VOICE: u8 = 0xA0;
pub const MPEG4_OT_3GPP2_SMV_VOICE: u8 = 0xA1;
pub const MPEG4_OT_3GPP2_COMPACT_MULTIMEDIA_FORMAT: u8 = 0xA2;
pub const MPEG4_OT_SMPTE_VC1_VIDEO: u8 = 0xA3;
pub const MPEG4_OT_DIRAC_VIDEO_CODER: u8 = 0xA4;
pub const MPEG4_OT_DEPRECATED_AC3: u8 = 0xA5;
pub const MPEG4_OT_DEPRECATED_EAC3: u8 = 0xA6;
pub const MPEG4_OT_DRA_AUDIO: u8 = 0xA7;
pub const MPEG4_OT_ITU_G719_AUDIO: u8 = 0xA8;
pub const MPEG4_OT_DTSHD_CORE_SUBSTREAM: u8 = 0xA9;
pub const MPEG4_OT_DTSHD_CORE_SUBSTREAM_PLUS_EXTENSION: u8 = 0xAA;
pub const MPEG4_OT_DTSHD_EXTENSION_SUBSTREAM_ONLY_XLL: u8 = 0xAB;
pub const MPEG4_OT_DTSHD_EXTENSION_SUBSTREAM_ONLY_LBR: u8 = 0xAC;
pub const MPEG4_OT_OPUS_AUDIO: u8 = 0xAD;
pub const MPEG4_OT_DEPRECATED_AC4: u8 = 0xAE;
pub const MPEG4_OT_AURO_CX_D3_AUDIO: u8 = 0xAF;
pub const MPEG4_OT_REALVIDEO_CODEC_11: u8 = 0xB0;
pub const MPEG4_OT_VP9_VIDEO: u8 = 0xB1;
pub const MPEG4_OT_DTSUHD_PROFILE_2: u8 = 0xB2;
pub const MPEG4_OT_DTSUHD_PROFILE_3_OR_HIGHER: u8 = 0xB3;
// 0xB4..=0xBF reserved for registration, 0xC0..=0xE0 user private
pub const MPEG4_OT_3GPP2_13K_VOICE: u8 = 0xE1;
// 0xE2..=0xFE user private
pub const MPEG4_OT_NO_OBJECT_TYPE_SPECIFIED: u8 = 0xFF;

/// ISO/IEC 14496-1 `objectTypeIndication` values (`enum MPEG4_objectTypeIndication`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(u8)]
pub enum Mpeg4ObjectTypeIndication {
    Forbidden = MPEG4_OT_FORBIDDEN,
    Systems14496_1 = MPEG4_OT_SYSTEMS_14496_1,
    Systems14496_1BifsV2 = MPEG4_OT_SYSTEMS_14496_1_BIFS_V2,
    InteractionStream = MPEG4_OT_INTERACTION_STREAM,
    ExtendedBifsConfiguration = MPEG4_OT_EXTENDED_BIFS_CONFIGURATION,
    Afx = MPEG4_OT_AFX,
    FontDataStream = MPEG4_OT_FONT_DATA_STREAM,
    SynthesizedTextureStream = MPEG4_OT_SYNTHESIZED_TEXTURE_STREAM,
    StreamingTextStream = MPEG4_OT_STREAMING_TEXT_STREAM,
    LaserStream = MPEG4_OT_LASER_STREAM,
    SafStream = MPEG4_OT_SAF_STREAM,
    VisualIsoIec14496_2 = MPEG4_OT_VISUAL_ISO_IEC_14496_2,
    VisualIsoIec14496_10H264 = MPEG4_OT_VISUAL_ISO_IEC_14496_10_H264,
    IsoIec14496_10H264ParameterSets = MPEG4_OT_ISO_IEC_14496_10_H264_PARAMETER_SETS,
    VisualIsoIec23008_2H265 = MPEG4_OT_VISUAL_ISO_IEC_23008_2_H265,
    AudioIsoIec14496_3 = MPEG4_OT_AUDIO_ISO_IEC_14496_3,
    VisualIsoIec13818_2SimpleProfile = MPEG4_OT_VISUAL_ISO_IEC_13818_2_SIMPLE_PROFILE,
    VisualIsoIec13818_2MainProfile = MPEG4_OT_VISUAL_ISO_IEC_13818_2_MAIN_PROFILE,
    VisualIsoIec13818_2SnrProfile = MPEG4_OT_VISUAL_ISO_IEC_13818_2_SNR_PROFILE,
    VisualIsoIec13818_2SpatialProfile = MPEG4_OT_VISUAL_ISO_IEC_13818_2_SPATIAL_PROFILE,
    VisualIsoIec13818_2HighProfile = MPEG4_OT_VISUAL_ISO_IEC_13818_2_HIGH_PROFILE,
    VisualIsoIec13818_2_422Profile = MPEG4_OT_VISUAL_ISO_IEC_13818_2_422_PROFILE,
    AudioIsoIec13818_7MainProfile = MPEG4_OT_AUDIO_ISO_IEC_13818_7_MAIN_PROFILE,
    AudioIsoIec13818_7LcProfile = MPEG4_OT_AUDIO_ISO_IEC_13818_7_LC_PROFILE,
    AudioIsoIec13818_7SsrProfile = MPEG4_OT_AUDIO_ISO_IEC_13818_7_SSR_PROFILE,
    AudioIsoIec13818_3 = MPEG4_OT_AUDIO_ISO_IEC_13818_3,
    VisualIsoIec11172_2 = MPEG4_OT_VISUAL_ISO_IEC_11172_2,
    AudioIsoIec11172_3 = MPEG4_OT_AUDIO_ISO_IEC_11172_3,
    VisualIsoIec10918_1Jpeg = MPEG4_OT_VISUAL_ISO_IEC_10918_1_JPEG,
    PortableNetworkGraphics = MPEG4_OT_PORTABLE_NETWORK_GRAPHICS,
    VisualIsoIec15444_1Jpeg2000 = MPEG4_OT_VISUAL_ISO_IEC_15444_1_JPEG2000,
    ThreeGpp2EvrcVoice = MPEG4_OT_3GPP2_EVRC_VOICE,
    ThreeGpp2SmvVoice = MPEG4_OT_3GPP2_SMV_VOICE,
    ThreeGpp2CompactMultimediaFormat = MPEG4_OT_3GPP2_COMPACT_MULTIMEDIA_FORMAT,
    SmpteVc1Video = MPEG4_OT_SMPTE_VC1_VIDEO,
    DiracVideoCoder = MPEG4_OT_DIRAC_VIDEO_CODER,
    DeprecatedAc3 = MPEG4_OT_DEPRECATED_AC3,
    DeprecatedEac3 = MPEG4_OT_DEPRECATED_EAC3,
    DraAudio = MPEG4_OT_DRA_AUDIO,
    ItuG719Audio = MPEG4_OT_ITU_G719_AUDIO,
    DtshdCoreSubstream = MPEG4_OT_DTSHD_CORE_SUBSTREAM,
    DtshdCoreSubstreamPlusExtension = MPEG4_OT_DTSHD_CORE_SUBSTREAM_PLUS_EXTENSION,
    DtshdExtensionSubstreamOnlyXll = MPEG4_OT_DTSHD_EXTENSION_SUBSTREAM_ONLY_XLL,
    DtshdExtensionSubstreamOnlyLbr = MPEG4_OT_DTSHD_EXTENSION_SUBSTREAM_ONLY_LBR,
    OpusAudio = MPEG4_OT_OPUS_AUDIO,
    DeprecatedAc4 = MPEG4_OT_DEPRECATED_AC4,
    AuroCxD3Audio = MPEG4_OT_AURO_CX_D3_AUDIO,
    RealvideoCodec11 = MPEG4_OT_REALVIDEO_CODEC_11,
    Vp9Video = MPEG4_OT_VP9_VIDEO,
    DtsuhdProfile2 = MPEG4_OT_DTSUHD_PROFILE_2,
    DtsuhdProfile3OrHigher = MPEG4_OT_DTSUHD_PROFILE_3_OR_HIGHER,
    ThreeGpp2_13kVoice = MPEG4_OT_3GPP2_13K_VOICE,
    NoObjectTypeSpecified = MPEG4_OT_NO_OBJECT_TYPE_SPECIFIED,
}

impl Mpeg4ObjectTypeIndication {
    /// Returns the raw `u8` objectTypeIndication value.
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// Converts a raw `u8` into a known `Mpeg4ObjectTypeIndication`, if defined.
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            MPEG4_OT_FORBIDDEN => Some(Self::Forbidden),
            MPEG4_OT_SYSTEMS_14496_1 => Some(Self::Systems14496_1),
            MPEG4_OT_SYSTEMS_14496_1_BIFS_V2 => Some(Self::Systems14496_1BifsV2),
            MPEG4_OT_INTERACTION_STREAM => Some(Self::InteractionStream),
            MPEG4_OT_EXTENDED_BIFS_CONFIGURATION => Some(Self::ExtendedBifsConfiguration),
            MPEG4_OT_AFX => Some(Self::Afx),
            MPEG4_OT_FONT_DATA_STREAM => Some(Self::FontDataStream),
            MPEG4_OT_SYNTHESIZED_TEXTURE_STREAM => Some(Self::SynthesizedTextureStream),
            MPEG4_OT_STREAMING_TEXT_STREAM => Some(Self::StreamingTextStream),
            MPEG4_OT_LASER_STREAM => Some(Self::LaserStream),
            MPEG4_OT_SAF_STREAM => Some(Self::SafStream),
            MPEG4_OT_VISUAL_ISO_IEC_14496_2 => Some(Self::VisualIsoIec14496_2),
            MPEG4_OT_VISUAL_ISO_IEC_14496_10_H264 => Some(Self::VisualIsoIec14496_10H264),
            MPEG4_OT_ISO_IEC_14496_10_H264_PARAMETER_SETS => {
                Some(Self::IsoIec14496_10H264ParameterSets)
            }
            MPEG4_OT_VISUAL_ISO_IEC_23008_2_H265 => Some(Self::VisualIsoIec23008_2H265),
            MPEG4_OT_AUDIO_ISO_IEC_14496_3 => Some(Self::AudioIsoIec14496_3),
            MPEG4_OT_VISUAL_ISO_IEC_13818_2_SIMPLE_PROFILE => {
                Some(Self::VisualIsoIec13818_2SimpleProfile)
            }
            MPEG4_OT_VISUAL_ISO_IEC_13818_2_MAIN_PROFILE => {
                Some(Self::VisualIsoIec13818_2MainProfile)
            }
            MPEG4_OT_VISUAL_ISO_IEC_13818_2_SNR_PROFILE => {
                Some(Self::VisualIsoIec13818_2SnrProfile)
            }
            MPEG4_OT_VISUAL_ISO_IEC_13818_2_SPATIAL_PROFILE => {
                Some(Self::VisualIsoIec13818_2SpatialProfile)
            }
            MPEG4_OT_VISUAL_ISO_IEC_13818_2_HIGH_PROFILE => {
                Some(Self::VisualIsoIec13818_2HighProfile)
            }
            MPEG4_OT_VISUAL_ISO_IEC_13818_2_422_PROFILE => {
                Some(Self::VisualIsoIec13818_2_422Profile)
            }
            MPEG4_OT_AUDIO_ISO_IEC_13818_7_MAIN_PROFILE => {
                Some(Self::AudioIsoIec13818_7MainProfile)
            }
            MPEG4_OT_AUDIO_ISO_IEC_13818_7_LC_PROFILE => {
                Some(Self::AudioIsoIec13818_7LcProfile)
            }
            MPEG4_OT_AUDIO_ISO_IEC_13818_7_SSR_PROFILE => {
                Some(Self::AudioIsoIec13818_7SsrProfile)
            }
            MPEG4_OT_AUDIO_ISO_IEC_13818_3 => Some(Self::AudioIsoIec13818_3),
            MPEG4_OT_VISUAL_ISO_IEC_11172_2 => Some(Self::VisualIsoIec11172_2),
            MPEG4_OT_AUDIO_ISO_IEC_11172_3 => Some(Self::AudioIsoIec11172_3),
            MPEG4_OT_VISUAL_ISO_IEC_10918_1_JPEG => Some(Self::VisualIsoIec10918_1Jpeg),
            MPEG4_OT_PORTABLE_NETWORK_GRAPHICS => Some(Self::PortableNetworkGraphics),
            MPEG4_OT_VISUAL_ISO_IEC_15444_1_JPEG2000 => Some(Self::VisualIsoIec15444_1Jpeg2000),
            MPEG4_OT_3GPP2_EVRC_VOICE => Some(Self::ThreeGpp2EvrcVoice),
            MPEG4_OT_3GPP2_SMV_VOICE => Some(Self::ThreeGpp2SmvVoice),
            MPEG4_OT_3GPP2_COMPACT_MULTIMEDIA_FORMAT => {
                Some(Self::ThreeGpp2CompactMultimediaFormat)
            }
            MPEG4_OT_SMPTE_VC1_VIDEO => Some(Self::SmpteVc1Video),
            MPEG4_OT_DIRAC_VIDEO_CODER => Some(Self::DiracVideoCoder),
            MPEG4_OT_DEPRECATED_AC3 => Some(Self::DeprecatedAc3),
            MPEG4_OT_DEPRECATED_EAC3 => Some(Self::DeprecatedEac3),
            MPEG4_OT_DRA_AUDIO => Some(Self::DraAudio),
            MPEG4_OT_ITU_G719_AUDIO => Some(Self::ItuG719Audio),
            MPEG4_OT_DTSHD_CORE_SUBSTREAM => Some(Self::DtshdCoreSubstream),
            MPEG4_OT_DTSHD_CORE_SUBSTREAM_PLUS_EXTENSION => {
                Some(Self::DtshdCoreSubstreamPlusExtension)
            }
            MPEG4_OT_DTSHD_EXTENSION_SUBSTREAM_ONLY_XLL => {
                Some(Self::DtshdExtensionSubstreamOnlyXll)
            }
            MPEG4_OT_DTSHD_EXTENSION_SUBSTREAM_ONLY_LBR => {
                Some(Self::DtshdExtensionSubstreamOnlyLbr)
            }
            MPEG4_OT_OPUS_AUDIO => Some(Self::OpusAudio),
            MPEG4_OT_DEPRECATED_AC4 => Some(Self::DeprecatedAc4),
            MPEG4_OT_AURO_CX_D3_AUDIO => Some(Self::AuroCxD3Audio),
            MPEG4_OT_REALVIDEO_CODEC_11 => Some(Self::RealvideoCodec11),
            MPEG4_OT_VP9_VIDEO => Some(Self::Vp9Video),
            MPEG4_OT_DTSUHD_PROFILE_2 => Some(Self::DtsuhdProfile2),
            MPEG4_OT_DTSUHD_PROFILE_3_OR_HIGHER => Some(Self::DtsuhdProfile3OrHigher),
            MPEG4_OT_3GPP2_13K_VOICE => Some(Self::ThreeGpp2_13kVoice),
            MPEG4_OT_NO_OBJECT_TYPE_SPECIFIED => Some(Self::NoObjectTypeSpecified),
            _ => None,
        }
    }
}

impl From<Mpeg4ObjectTypeIndication> for u8 {
    fn from(val: Mpeg4ObjectTypeIndication) -> Self {
        val.as_u8()
    }
}

impl TryFrom<u8> for Mpeg4ObjectTypeIndication {
    type Error = VlcError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::from_u8(value).ok_or_else(|| {
            VlcError::Unsupported(format!("unknown MPEG-4 objectTypeIndication 0x{value:02x}"))
        })
    }
}

// ---------------------------------------------------------------------------
// MPEG-4 StreamType constants (`enum MPEG4_streamType`)
// ---------------------------------------------------------------------------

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
// 0x20..=0x3F user private

/// ISO/IEC 14496-1 `streamType` values (`enum MPEG4_streamType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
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

impl Mpeg4StreamType {
    /// Returns the raw `u8` streamType value.
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// Converts a raw `u8` into a known `Mpeg4StreamType`, if defined.
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            MPEG4_ST_FORBIDDEN => Some(Self::Forbidden),
            MPEG4_ST_OBJECT_DESCRIPTOR_STREAM => Some(Self::ObjectDescriptorStream),
            MPEG4_ST_CLOCK_REFERENCE_STREAM => Some(Self::ClockReferenceStream),
            MPEG4_ST_SCENE_DESCRIPTION_STREAM => Some(Self::SceneDescriptionStream),
            MPEG4_ST_VISUAL_STREAM => Some(Self::VisualStream),
            MPEG4_ST_AUDIO_STREAM => Some(Self::AudioStream),
            MPEG4_ST_MPEG7_STREAM => Some(Self::Mpeg7Stream),
            MPEG4_ST_IPMP_STREAM => Some(Self::IpmpStream),
            MPEG4_ST_OBJECT_CONTENT_INFO_STREAM => Some(Self::ObjectContentInfoStream),
            MPEG4_ST_MPEG_J_STREAM => Some(Self::MpegJStream),
            MPEG4_ST_INTERACTION_STREAM => Some(Self::InteractionStream),
            MPEG4_ST_IPMP_TOOL_STREAM => Some(Self::IpmpToolStream),
            MPEG4_ST_FONT_DATA_STREAM => Some(Self::FontDataStream),
            MPEG4_ST_STREAMING_TEXT => Some(Self::StreamingText),
            _ => None,
        }
    }
}

impl From<Mpeg4StreamType> for u8 {
    fn from(val: Mpeg4StreamType) -> Self {
        val.as_u8()
    }
}

impl TryFrom<u8> for Mpeg4StreamType {
    type Error = VlcError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::from_u8(value).ok_or_else(|| {
            VlcError::Unsupported(format!("unknown MPEG-4 streamType 0x{value:02x}"))
        })
    }
}

// ---------------------------------------------------------------------------
// Codec mapping (`MPEG4_get_codec_by_ObjectType`)
// ---------------------------------------------------------------------------

/// Result of resolving an MPEG-4 `objectTypeIndication` (plus optional
/// DecoderSpecificInfo bytes) to a VLC codec FourCC and optional profile.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Mpeg4CodecInfo {
    pub codec: VlcFourcc,
    pub profile: Option<i32>,
}

/// Resolves an MPEG-4 `objectTypeIndication` (`oti`) and optional
/// DecoderSpecificInfo (`dsi`) to a VLC codec FourCC and optional profile,
/// matching `MPEG4_get_codec_by_ObjectType` in `modules/packetizer/mpeg4systems.h`.
pub const fn mpeg4_get_codec_by_object_type(oti: u8, dsi: &[u8]) -> Option<Mpeg4CodecInfo> {
    let mut profile: Option<i32> = None;
    let codec = match oti {
        MPEG4_OT_VISUAL_ISO_IEC_14496_2 => VLC_CODEC_MP4V,
        MPEG4_OT_VISUAL_ISO_IEC_14496_10_H264 => VLC_CODEC_H264,
        MPEG4_OT_VISUAL_ISO_IEC_23008_2_H265 => VLC_CODEC_HEVC,
        0x33 => VLC_CODEC_VVC, // H.266
        MPEG4_OT_AUDIO_ISO_IEC_14496_3 | 0x41 => {
            if dsi.len() >= 2 && dsi[0] == 0xF8 && (dsi[1] & 0xE0) == 0x80 {
                VLC_CODEC_ALS
            } else {
                VLC_CODEC_MP4A
            }
        }
        // MPEG-2 video
        MPEG4_OT_VISUAL_ISO_IEC_13818_2_SIMPLE_PROFILE
        | MPEG4_OT_VISUAL_ISO_IEC_13818_2_MAIN_PROFILE
        | MPEG4_OT_VISUAL_ISO_IEC_13818_2_SNR_PROFILE
        | MPEG4_OT_VISUAL_ISO_IEC_13818_2_SPATIAL_PROFILE
        | MPEG4_OT_VISUAL_ISO_IEC_13818_2_HIGH_PROFILE
        | MPEG4_OT_VISUAL_ISO_IEC_13818_2_422_PROFILE => VLC_CODEC_MPGV,
        // MPEG-2 AAC
        MPEG4_OT_AUDIO_ISO_IEC_13818_7_MAIN_PROFILE
        | MPEG4_OT_AUDIO_ISO_IEC_13818_7_LC_PROFILE
        | MPEG4_OT_AUDIO_ISO_IEC_13818_7_SSR_PROFILE => VLC_CODEC_MP4A,
        // True MPEG-2 audio
        MPEG4_OT_AUDIO_ISO_IEC_13818_3 => VLC_CODEC_MPGA,
        // MPEG-1 video
        MPEG4_OT_VISUAL_ISO_IEC_11172_2 => VLC_CODEC_MPGV,
        // MPEG-1 audio
        MPEG4_OT_AUDIO_ISO_IEC_11172_3 => VLC_CODEC_MPGA,
        MPEG4_OT_VISUAL_ISO_IEC_10918_1_JPEG => VLC_CODEC_JPEG,
        MPEG4_OT_PORTABLE_NETWORK_GRAPHICS => VLC_CODEC_PNG,
        MPEG4_OT_VISUAL_ISO_IEC_15444_1_JPEG2000 => VLC_CODEC_MJ2C,
        MPEG4_OT_SMPTE_VC1_VIDEO => VLC_CODEC_VC1,
        MPEG4_OT_DIRAC_VIDEO_CODER => VLC_CODEC_DIRAC,
        MPEG4_OT_DEPRECATED_AC3 => VLC_CODEC_A52,
        MPEG4_OT_DEPRECATED_EAC3 => VLC_CODEC_EAC3,
        MPEG4_OT_DTSHD_CORE_SUBSTREAM => VLC_CODEC_DTS,
        MPEG4_OT_DTSHD_CORE_SUBSTREAM_PLUS_EXTENSION
        | MPEG4_OT_DTSHD_EXTENSION_SUBSTREAM_ONLY_XLL => {
            profile = Some(PROFILE_DTS_HD);
            VLC_CODEC_DTS
        }
        MPEG4_OT_DTSHD_EXTENSION_SUBSTREAM_ONLY_LBR => {
            profile = Some(PROFILE_DTS_EXPRESS);
            VLC_CODEC_DTS
        }
        MPEG4_OT_OPUS_AUDIO => VLC_CODEC_OPUS,
        MPEG4_OT_VP9_VIDEO => VLC_CODEC_VP9,
        0xDD => VLC_CODEC_VORBIS,
        MPEG4_OT_3GPP2_13K_VOICE => VLC_CODEC_QCELP,
        _ => return None,
    };
    Some(Mpeg4CodecInfo { codec, profile })
}

/// Out-parameter wrapper mirroring C `MPEG4_get_codec_by_ObjectType`.
/// Leaves `profile` untouched when the object type does not specify one.
pub fn mpeg4_get_codec_by_object_type_into(
    oti: u8,
    dsi: &[u8],
    codec: &mut VlcFourcc,
    profile: &mut i32,
) -> bool {
    match mpeg4_get_codec_by_object_type(oti, dsi) {
        Some(info) => {
            *codec = info.codec;
            if let Some(p) = info.profile {
                *profile = p;
            }
            true
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_video_and_image_object_types() {
        assert_eq!(
            mpeg4_get_codec_by_object_type(MPEG4_OT_VISUAL_ISO_IEC_14496_2, &[]),
            Some(Mpeg4CodecInfo { codec: VLC_CODEC_MP4V, profile: None })
        );
        assert_eq!(
            mpeg4_get_codec_by_object_type(MPEG4_OT_VISUAL_ISO_IEC_14496_10_H264, &[]),
            Some(Mpeg4CodecInfo { codec: VLC_CODEC_H264, profile: None })
        );
        assert_eq!(
            mpeg4_get_codec_by_object_type(MPEG4_OT_VISUAL_ISO_IEC_23008_2_H265, &[]),
            Some(Mpeg4CodecInfo { codec: VLC_CODEC_HEVC, profile: None })
        );
        assert_eq!(
            mpeg4_get_codec_by_object_type(0x33, &[]),
            Some(Mpeg4CodecInfo { codec: VLC_CODEC_VVC, profile: None })
        );
        assert_eq!(
            mpeg4_get_codec_by_object_type(MPEG4_OT_VISUAL_ISO_IEC_15444_1_JPEG2000, &[]),
            Some(Mpeg4CodecInfo { codec: VLC_CODEC_MJ2C, profile: None })
        );
        assert_eq!(
            mpeg4_get_codec_by_object_type(MPEG4_OT_VP9_VIDEO, &[]),
            Some(Mpeg4CodecInfo { codec: VLC_CODEC_VP9, profile: None })
        );
    }

    #[test]
    fn maps_aac_vs_als_via_dsi() {
        // Without ALS AudioSpecificConfig prefix -> MP4A
        assert_eq!(
            mpeg4_get_codec_by_object_type(MPEG4_OT_AUDIO_ISO_IEC_14496_3, &[]),
            Some(Mpeg4CodecInfo { codec: VLC_CODEC_MP4A, profile: None })
        );
        assert_eq!(
            mpeg4_get_codec_by_object_type(0x41, &[0x11, 0x90]),
            Some(Mpeg4CodecInfo { codec: VLC_CODEC_MP4A, profile: None })
        );
        // With ALS AudioSpecificConfig (AOT=31 escape => 0xF8, 0x80..0x9F) -> ALS
        assert_eq!(
            mpeg4_get_codec_by_object_type(MPEG4_OT_AUDIO_ISO_IEC_14496_3, &[0xF8, 0x80]),
            Some(Mpeg4CodecInfo { codec: VLC_CODEC_ALS, profile: None })
        );
        assert_eq!(
            mpeg4_get_codec_by_object_type(0x41, &[0xF8, 0x9F, 0x00]),
            Some(Mpeg4CodecInfo { codec: VLC_CODEC_ALS, profile: None })
        );
    }

    #[test]
    fn maps_dts_profiles_and_preserves_caller_profile_otherwise() {
        let mut codec = VlcFourcc::default();
        let mut profile = 42;

        // Core substream does not overwrite caller profile
        assert!(mpeg4_get_codec_by_object_type_into(
            MPEG4_OT_DTSHD_CORE_SUBSTREAM,
            &[],
            &mut codec,
            &mut profile,
        ));
        assert_eq!(codec, VLC_CODEC_DTS);
        assert_eq!(profile, 42);

        // XLL sets PROFILE_DTS_HD
        assert!(mpeg4_get_codec_by_object_type_into(
            MPEG4_OT_DTSHD_EXTENSION_SUBSTREAM_ONLY_XLL,
            &[],
            &mut codec,
            &mut profile,
        ));
        assert_eq!(codec, VLC_CODEC_DTS);
        assert_eq!(profile, PROFILE_DTS_HD);

        // LBR sets PROFILE_DTS_EXPRESS
        assert!(mpeg4_get_codec_by_object_type_into(
            MPEG4_OT_DTSHD_EXTENSION_SUBSTREAM_ONLY_LBR,
            &[],
            &mut codec,
            &mut profile,
        ));
        assert_eq!(codec, VLC_CODEC_DTS);
        assert_eq!(profile, PROFILE_DTS_EXPRESS);

        // Unknown / unmapped OTI returns false without touching outputs
        assert!(!mpeg4_get_codec_by_object_type_into(
            MPEG4_OT_FORBIDDEN,
            &[],
            &mut codec,
            &mut profile,
        ));
        assert_eq!(codec, VLC_CODEC_DTS);
        assert_eq!(profile, PROFILE_DTS_EXPRESS);
    }

    #[test]
    fn enum_round_trips_and_unknowns() {
        assert_eq!(
            Mpeg4ObjectTypeIndication::try_from(MPEG4_OT_OPUS_AUDIO),
            Ok(Mpeg4ObjectTypeIndication::OpusAudio)
        );
        assert_eq!(u8::from(Mpeg4ObjectTypeIndication::OpusAudio), 0xAD);
        assert!(Mpeg4ObjectTypeIndication::try_from(0x33).is_err());

        assert_eq!(
            Mpeg4StreamType::try_from(MPEG4_ST_AUDIO_STREAM),
            Ok(Mpeg4StreamType::AudioStream)
        );
        assert_eq!(u8::from(Mpeg4StreamType::AudioStream), 0x05);
        assert!(Mpeg4StreamType::try_from(0x20).is_err());
    }
}
