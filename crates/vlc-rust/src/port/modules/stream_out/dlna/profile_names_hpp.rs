//! Pure-Rust port of `videolan/vlc` `modules/stream_out/dlna/profile_names.hpp`
//! (DLNA media profile names and protocol/flag definitions).
//!
//! Upstream copyright & license provenance:
//! Copyright © 2018 VLC authors and VideoLAN (Authors: Shaleen Jain <shaleen@jain.sh>).
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//! / GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::borrow::Cow;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, Not};

use crate::prelude::*;

/// Sentinel codec value indicating no elementary stream codec (`VLC_CODEC_NONE`).
pub const VLC_CODEC_NONE: VlcFourcc = VlcFourcc(0);

/// Sentinel codec profile value (`CODEC_PROFILE_NONE`).
pub const CODEC_PROFILE_NONE: i32 = 0;

/// Unknown codec FourCC (`VLC_CODEC_UNKNOWN`).
pub const VLC_CODEC_UNKNOWN: VlcFourcc = VlcFourcc::from_bytes(*b"undf");
/// H.264 / AVC video codec FourCC (`VLC_CODEC_H264`).
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
/// HEVC / H.265 video codec FourCC (`VLC_CODEC_HEVC`).
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
/// JPEG image codec FourCC (`VLC_CODEC_JPEG`).
pub const VLC_CODEC_JPEG: VlcFourcc = VlcFourcc::from_bytes(*b"jpeg");
/// MPEG audio layer 1/2/3 FourCC (`VLC_CODEC_MPGA`).
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
/// MPEG-4 AAC audio codec FourCC (`VLC_CODEC_MP4A`).
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
/// ATSC A/52 (AC-3) audio codec FourCC (`VLC_CODEC_A52`).
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
/// Enhanced AC-3 audio codec FourCC (`VLC_CODEC_EAC3`).
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
/// Opus audio codec FourCC (`VLC_CODEC_OPUS`).
pub const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
/// Vorbis audio codec FourCC (`VLC_CODEC_VORBIS`).
pub const VLC_CODEC_VORBIS: VlcFourcc = VlcFourcc::from_bytes(*b"vorb");
/// MPEG-2 video codec FourCC (`VLC_CODEC_MP2V`).
pub const VLC_CODEC_MP2V: VlcFourcc = VlcFourcc::from_bytes(*b"mp2v");
/// MPEG-1/2 Layer II audio codec FourCC (`VLC_CODEC_MP2`).
pub const VLC_CODEC_MP2: VlcFourcc = VlcFourcc::from_bytes(*b"mp2 ");
/// MPEG-1/2 Layer III audio codec FourCC (`VLC_CODEC_MP3`).
pub const VLC_CODEC_MP3: VlcFourcc = VlcFourcc::from_bytes(*b"mp3 ");

/// DLNA transport protocol (`dlna_transport_protocol_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DlnaTransportProtocol {
    #[default]
    Unknown = 0,
    Http = 1,
    Rtp = 2,
    Any = 3,
}

/// `DLNA.ORG_CI`: conversion indicator parameter (`dlna_org_conversion_t`).
///
/// - `None` (`0`): not transcoded
/// - `Transcoded` (`1`): transcoded
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DlnaOrgConversion {
    #[default]
    None = 0,
    Transcoded = 1,
}

/// `DLNA.ORG_OP`: operations parameter (`dlna_org_operation_t`).
///
/// - `"00"` (`0x00`): neither time seek range nor range supported
/// - `"01"` (`0x01`): range supported
/// - `"10"` (`0x10`): time seek range supported
/// - `"11"` (`0x11`): both time seek range and range supported
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DlnaOrgOperation {
    #[default]
    None = 0x00,
    Range = 0x01,
    Timeseek = 0x10,
}

/// `DLNA.ORG_FLAGS`, padded with 24 trailing 0s (`dlna_org_flags_t`).
///
/// Bit layout (upper 12 bits of the 32-bit header word):
/// - `0x80000000` (bit 31): `senderPaced`
/// - `0x40000000` (bit 30): `lsopTimeBasedSeekSupported`
/// - `0x20000000` (bit 29): `lsopByteBasedSeekSupported`
/// - `0x10000000` (bit 28): `playcontainerSupported`
/// - `0x08000000` (bit 27): `s0IncreasingSupported`
/// - `0x04000000` (bit 26): `sNIncreasingSupported`
/// - `0x02000000` (bit 25): `rtspPauseSupported`
/// - `0x01000000` (bit 24): `streamingTransferModeSupported`
/// - `0x00800000` (bit 23): `interactiveTransferModeSupported`
/// - `0x00400000` (bit 22): `backgroundTransferModeSupported`
/// - `0x00200000` (bit 21): `connectionStallingSupported`
/// - `0x00100000` (bit 20): `dlnaVersion15Supported`
///
/// Example: `(1 << 24) | (1 << 22) | (1 << 21) | (1 << 20)` yields
/// `DLNA.ORG_FLAGS=01700000[000000000000000000000000]`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DlnaOrgFlags(pub u32);

impl DlnaOrgFlags {
    pub const NONE: Self = Self(0);
    pub const SENDER_PACED: Self = Self(1 << 31);
    pub const TIME_BASED_SEEK: Self = Self(1 << 30);
    pub const BYTE_BASED_SEEK: Self = Self(1 << 29);
    pub const PLAY_CONTAINER: Self = Self(1 << 28);
    pub const S0_INCREASE: Self = Self(1 << 27);
    pub const SN_INCREASE: Self = Self(1 << 26);
    pub const RTSP_PAUSE: Self = Self(1 << 25);
    pub const STREAMING_TRANSFER_MODE: Self = Self(1 << 24);
    pub const INTERACTIVE_TRANSFERT_MODE: Self = Self(1 << 23);
    pub const BACKGROUND_TRANSFERT_MODE: Self = Self(1 << 22);
    pub const CONNECTION_STALL: Self = Self(1 << 21);
    pub const DLNA_V15: Self = Self(1 << 20);

    /// Returns the raw 32-bit flag value.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns `true` if all bits in `other` are set in `self`.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

impl BitOr for DlnaOrgFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for DlnaOrgFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for DlnaOrgFlags {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for DlnaOrgFlags {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

impl Not for DlnaOrgFlags {
    type Output = Self;

    fn not(self) -> Self::Output {
        Self(!self.0)
    }
}

pub const DLNA_ORG_FLAG_SENDER_PACED: DlnaOrgFlags = DlnaOrgFlags::SENDER_PACED;
pub const DLNA_ORG_FLAG_TIME_BASED_SEEK: DlnaOrgFlags = DlnaOrgFlags::TIME_BASED_SEEK;
pub const DLNA_ORG_FLAG_BYTE_BASED_SEEK: DlnaOrgFlags = DlnaOrgFlags::BYTE_BASED_SEEK;
pub const DLNA_ORG_FLAG_PLAY_CONTAINER: DlnaOrgFlags = DlnaOrgFlags::PLAY_CONTAINER;
pub const DLNA_ORG_FLAG_S0_INCREASE: DlnaOrgFlags = DlnaOrgFlags::S0_INCREASE;
pub const DLNA_ORG_FLAG_SN_INCREASE: DlnaOrgFlags = DlnaOrgFlags::SN_INCREASE;
pub const DLNA_ORG_FLAG_RTSP_PAUSE: DlnaOrgFlags = DlnaOrgFlags::RTSP_PAUSE;
pub const DLNA_ORG_FLAG_STREAMING_TRANSFER_MODE: DlnaOrgFlags =
    DlnaOrgFlags::STREAMING_TRANSFER_MODE;
pub const DLNA_ORG_FLAG_INTERACTIVE_TRANSFERT_MODE: DlnaOrgFlags =
    DlnaOrgFlags::INTERACTIVE_TRANSFERT_MODE;
pub const DLNA_ORG_FLAG_BACKGROUND_TRANSFERT_MODE: DlnaOrgFlags =
    DlnaOrgFlags::BACKGROUND_TRANSFERT_MODE;
pub const DLNA_ORG_FLAG_CONNECTION_STALL: DlnaOrgFlags = DlnaOrgFlags::CONNECTION_STALL;
pub const DLNA_ORG_FLAG_DLNA_V15: DlnaOrgFlags = DlnaOrgFlags::DLNA_V15;

/// DLNA media class (`dlna_media_class_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DlnaMediaClass {
    #[default]
    Unknown = 0,
    Image = 1,
    Audio = 2,
    Av = 3,
    Collection = 4,
}

/// DLNA profile (`dlna_profile_t`).
///
/// Specifies the DLNA profile a file or stream is compatible with.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct DlnaProfile {
    pub name: Cow<'static, str>,
    pub mux: Cow<'static, str>,
    pub mime: Cow<'static, str>,
    pub media: DlnaMediaClass,
    pub video_codec: VlcFourcc,
    pub audio_codec: VlcFourcc,
}

impl Default for DlnaProfile {
    fn default() -> Self {
        Self {
            name: Cow::Borrowed(""),
            mux: Cow::Borrowed(""),
            mime: Cow::Borrowed(""),
            media: DlnaMediaClass::Unknown,
            video_codec: VLC_CODEC_UNKNOWN,
            audio_codec: VLC_CODEC_UNKNOWN,
        }
    }
}

impl DlnaProfile {
    /// Creates an audio/video (`DlnaMediaClass::Av`) DLNA profile, matching the
    /// 5-argument `dlna_profile_t` C++ constructor.
    pub fn new(
        profile: impl Into<Cow<'static, str>>,
        mux: impl Into<Cow<'static, str>>,
        mime: impl Into<Cow<'static, str>>,
        video: VlcFourcc,
        audio: VlcFourcc,
    ) -> Self {
        Self {
            name: profile.into(),
            mux: mux.into(),
            mime: mime.into(),
            media: DlnaMediaClass::Av,
            video_codec: video,
            audio_codec: audio,
        }
    }

    /// Creates a DLNA profile with an explicit `DlnaMediaClass`, matching the
    /// 6-argument `dlna_profile_t` C++ constructor.
    pub fn with_media(
        profile: impl Into<Cow<'static, str>>,
        mux: impl Into<Cow<'static, str>>,
        mime: impl Into<Cow<'static, str>>,
        media: DlnaMediaClass,
        video: VlcFourcc,
        audio: VlcFourcc,
    ) -> Self {
        Self {
            name: profile.into(),
            mux: mux.into(),
            mime: mime.into(),
            media,
            video_codec: video,
            audio_codec: audio,
        }
    }

    /// Const constructor for static profile tables.
    pub const fn from_static(
        name: &'static str,
        mux: &'static str,
        mime: &'static str,
        media: DlnaMediaClass,
        video_codec: VlcFourcc,
        audio_codec: VlcFourcc,
    ) -> Self {
        Self {
            name: Cow::Borrowed(name),
            mux: Cow::Borrowed(mux),
            mime: Cow::Borrowed(mime),
            media,
            video_codec,
            audio_codec,
        }
    }
}

const fn av_profile(
    name: &'static str,
    mux: &'static str,
    mime: &'static str,
    video_codec: VlcFourcc,
    audio_codec: VlcFourcc,
) -> DlnaProfile {
    DlnaProfile::from_static(name, mux, mime, DlnaMediaClass::Av, video_codec, audio_codec)
}

/// Default audio DLNA profile (`default_audio_profile`).
pub const DEFAULT_AUDIO_PROFILE: DlnaProfile = DlnaProfile::from_static(
    "AAC_ISO_320",
    "mp4stream",
    "audio/mp4",
    DlnaMediaClass::Audio,
    VLC_CODEC_NONE,
    VLC_CODEC_MP4A,
);

/// AVC Main Profile SD video with MPEG-4 AAC audio, encapsulated in MP4 (`default_video_profile`).
pub const DEFAULT_VIDEO_PROFILE: DlnaProfile = av_profile(
    "AVC_MP4_MP_SD",
    "mp4stream",
    "video/mp4",
    VLC_CODEC_H264,
    VLC_CODEC_MP4A,
);

/// Default image DLNA profile (`default_image_profile`).
pub const DEFAULT_IMAGE_PROFILE: DlnaProfile = DlnaProfile::from_static(
    "JPEG_MED",
    "jpg",
    "image/jpeg",
    DlnaMediaClass::Image,
    VLC_CODEC_JPEG,
    VLC_CODEC_NONE,
);

/// Ordered table of supported DLNA profiles (`dlna_profile_list`).
pub const DLNA_PROFILE_LIST: &[DlnaProfile] = &[
    DEFAULT_AUDIO_PROFILE,
    DEFAULT_VIDEO_PROFILE,
    // ------ Audio Profiles ------ //
    DlnaProfile::from_static(
        "*",
        "ogg",
        "application/ogg",
        DlnaMediaClass::Audio,
        VLC_CODEC_NONE,
        VLC_CODEC_VORBIS,
    ),
    DlnaProfile::from_static(
        "*",
        "ogg",
        "application/ogg",
        DlnaMediaClass::Audio,
        VLC_CODEC_NONE,
        VLC_CODEC_OPUS,
    ),
    DlnaProfile::from_static(
        "*",
        "ogg",
        "audio/x-vorbis",
        DlnaMediaClass::Audio,
        VLC_CODEC_NONE,
        VLC_CODEC_VORBIS,
    ),
    DlnaProfile::from_static(
        "*",
        "ogg",
        "audio/x-vorbis+ogg",
        DlnaMediaClass::Audio,
        VLC_CODEC_NONE,
        VLC_CODEC_VORBIS,
    ),
    DlnaProfile::from_static(
        "*",
        "ogg",
        "audio/ogg",
        DlnaMediaClass::Audio,
        VLC_CODEC_NONE,
        VLC_CODEC_OPUS,
    ),
    DlnaProfile::from_static(
        "*",
        "ogg",
        "audio/ogg",
        DlnaMediaClass::Audio,
        VLC_CODEC_NONE,
        VLC_CODEC_VORBIS,
    ),
    DlnaProfile::from_static(
        "AAC_ISO",
        "mp4stream",
        "audio/mp4",
        DlnaMediaClass::Audio,
        VLC_CODEC_NONE,
        VLC_CODEC_MP4A,
    ),
    DlnaProfile::from_static(
        "MP3",
        "ts",
        "audio/mpeg",
        DlnaMediaClass::Audio,
        VLC_CODEC_NONE,
        VLC_CODEC_MP3,
    ),
    DlnaProfile::from_static(
        "MP3",
        "ts",
        "audio/mpeg",
        DlnaMediaClass::Audio,
        VLC_CODEC_NONE,
        VLC_CODEC_MPGA,
    ),
    DlnaProfile::from_static(
        "MP3X",
        "ts",
        "audio/mpeg",
        DlnaMediaClass::Audio,
        VLC_CODEC_NONE,
        VLC_CODEC_MPGA,
    ),
    DlnaProfile::from_static(
        "MP3X",
        "ts",
        "audio/mpeg",
        DlnaMediaClass::Audio,
        VLC_CODEC_NONE,
        VLC_CODEC_MP3,
    ),
    // ------ Video Profiles ------ //
    /// MPEG-2 HD/SD video wrapped in MPEG-2 transport stream as constrained by
    /// SCTE-43 standards, with AC-3 audio, without a timestamp field.
    av_profile(
        "MPEG_TS_NA_ISO",
        "ts",
        "video/mpeg",
        VLC_CODEC_MP2V,
        VLC_CODEC_A52,
    ),
    /// North America region profile for MPEG-2 HD 3D frame-compatible video
    /// with AC-3 audio, utilizing a DLNA Transport Packet without a Timestamp field.
    av_profile(
        "MPEG_TS_NA_3DFC_ISO",
        "ts",
        "video/mpeg",
        VLC_CODEC_MP2V,
        VLC_CODEC_A52,
    ),
    /// MPEG-2 Video, wrapped in MPEG-2 transport stream, Main Profile,
    /// Standard Definition, with AC-3 audio, without a timestamp field.
    av_profile(
        "MPEG_TS_SD_EU_AC3_ISO",
        "ts",
        "video/mpeg",
        VLC_CODEC_MP2V,
        VLC_CODEC_A52,
    ),
    /// MPEG-2 Video, wrapped in MPEG-2 transport stream, Main Profile,
    /// Standard Definition, with AC-3 audio, with a valid non-zero timestamp field.
    av_profile(
        "MPEG_TS_SD_EU_AC3_T",
        "ts",
        "video/mpeg",
        VLC_CODEC_MP2V,
        VLC_CODEC_A52,
    ),
    /// MPEG-2 Main Profile at Main, High-1440 and High Level with MPEG-2 AAC
    /// encapsulated in MPEG-2 TS with valid timestamp.
    av_profile(
        "MPEG_TS_JP_T",
        "ts",
        "video/vnd.dlna.mpeg-tts",
        VLC_CODEC_MP2V,
        VLC_CODEC_MP4A,
    ),
    /// MPEG-2 Video, encapsulated in MPEG-2 transport stream, Main Profile
    /// at Main Level, with MPEG-1 L2 audio, with a valid non-zero timestamp field.
    av_profile(
        "MPEG_TS_SD_JP_MPEG1_L2_T",
        "ts",
        "video/mpeg",
        VLC_CODEC_MP2V,
        VLC_CODEC_MP2,
    ),
    /// AVC video wrapped in MPEG-2 transport stream, as constrained by SCTE
    /// standards, with AC-3 audio, with a valid non-zero timestamp field.
    av_profile(
        "AVC_TS_NA_T",
        "ts",
        "video/vnd.dlna.mpeg-tts",
        VLC_CODEC_H264,
        VLC_CODEC_A52,
    ),
    /// AVC video wrapped in MPEG-2 transport stream, as constrained by SCTE
    /// standards, with Enhanced AC-3 audio, with a valid non-zero timestamp field.
    av_profile(
        "AVC_TS_NA_T",
        "ts",
        "video/vnd.dlna.mpeg-tts",
        VLC_CODEC_H264,
        VLC_CODEC_EAC3,
    ),
    /// AVC video wrapped in MPEG-2 transport stream, as constrained by SCTE
    /// standards, with MPEG-4 HE-AAC v2 audio, with a valid non-zero timestamp field.
    av_profile(
        "AVC_TS_NA_T",
        "ts",
        "video/vnd.dlna.mpeg-tts",
        VLC_CODEC_H264,
        VLC_CODEC_MP4A,
    ),
    /// AVC video wrapped in MPEG-2 transport stream, as constrained by SCTE
    /// standards, with MPEG-1 Layer II audio, with a valid non-zero timestamp field.
    av_profile(
        "AVC_TS_NA_T",
        "ts",
        "video/vnd.dlna.mpeg-tts",
        VLC_CODEC_H264,
        VLC_CODEC_MP2,
    ),
    /// AVC video wrapped in MPEG-2 transport stream, as constrained by SCTE
    /// standards, with AC-3 audio, without a timestamp field.
    av_profile(
        "AVC_TS_NA_ISO",
        "ts",
        "video/mpeg",
        VLC_CODEC_H264,
        VLC_CODEC_A52,
    ),
    /// AVC video wrapped in MPEG-2 transport stream, as constrained by SCTE
    /// standards, with Enhanced AC-3 audio, without a timestamp field.
    av_profile(
        "AVC_TS_NA_ISO",
        "ts",
        "video/mpeg",
        VLC_CODEC_H264,
        VLC_CODEC_EAC3,
    ),
    /// AVC video wrapped in MPEG-2 transport stream, as constrained by SCTE
    /// standards, with MPEG-4 HE-AAC v2 audio, without a timestamp field.
    av_profile(
        "AVC_TS_NA_ISO",
        "ts",
        "video/mpeg",
        VLC_CODEC_H264,
        VLC_CODEC_MP4A,
    ),
    /// AVC video wrapped in MPEG-2 transport stream, as constrained by SCTE
    /// standards, with MPEG-1 Layer II audio, without a timestamp field.
    av_profile(
        "AVC_TS_NA_ISO",
        "ts",
        "video/mpeg",
        VLC_CODEC_H264,
        VLC_CODEC_MP2,
    ),
    /// AVC high profile, HD 3D frame-compatible video wrapped in MPEG-2
    /// transport stream with AC-3 audio, without a Timestamp field.
    av_profile(
        "AVC_TS_NA_3DFC_ISO",
        "ts",
        "video/mpeg",
        VLC_CODEC_H264,
        VLC_CODEC_A52,
    ),
    /// AVC high profile, HD 3D frame-compatible video wrapped in MPEG-2
    /// transport stream with Enhanced AC-3 audio, without a Timestamp field.
    av_profile(
        "AVC_TS_NA_3DFC_ISO",
        "ts",
        "video/mpeg",
        VLC_CODEC_H264,
        VLC_CODEC_EAC3,
    ),
    /// AVC high profile, HD 3D frame-compatible video wrapped in MPEG-2
    /// transport stream with HE AAC audio, without a Timestamp field.
    av_profile(
        "AVC_TS_NA_3DFC_ISO",
        "ts",
        "video/mpeg",
        VLC_CODEC_H264,
        VLC_CODEC_MP4A,
    ),
    /// AVC video wrapped in MPEG-2 TS transport stream as constrained by DVB
    /// standards, with AC-3 audio.
    av_profile(
        "AVC_TS_EU_ISO",
        "ts",
        "video/mpeg",
        VLC_CODEC_H264,
        VLC_CODEC_A52,
    ),
    /// AVC video wrapped in MPEG-2 TS transport stream as constrained by DVB
    /// standards, with Enhanced AC-3 audio.
    av_profile(
        "AVC_TS_EU_ISO",
        "ts",
        "video/mpeg",
        VLC_CODEC_H264,
        VLC_CODEC_EAC3,
    ),
    /// Duplicate DVB Enhanced AC-3 entry preserved from upstream `dlna_profile_list`.
    av_profile(
        "AVC_TS_EU_ISO",
        "ts",
        "video/mpeg",
        VLC_CODEC_H264,
        VLC_CODEC_EAC3,
    ),
    /// European region profile for HD/SD resolution: AVC SVC wrapped in
    /// MPEG-2 Transport Stream with AC-3 audio, with valid non-zero timestamp.
    av_profile(
        "AVC_TS_SHP_HD_EU_AC3_T",
        "ts",
        "video/vnd.dlna.mpeg-tts",
        VLC_CODEC_H264,
        VLC_CODEC_A52,
    ),
    /// European region profile for HD/SD resolution: AVC SVC wrapped in
    /// MPEG-2 Transport Stream with MPEG-4 HE-AAC v2 Level 4 audio, with valid non-zero timestamp.
    av_profile(
        "AVC_TS_SHP_HD_EU_HEAACv2_L4_T",
        "ts",
        "video/vnd.dlna.mpeg-tts",
        VLC_CODEC_H264,
        VLC_CODEC_MP4A,
    ),
    /// AVC HD/SD video with AC-3 audio including dual-mono channel mode, wrapped
    /// in MPEG-2 TS with valid timestamp for 24 Hz system.
    av_profile(
        "AVC_TS_HD_24_AC3_X_T",
        "ts",
        "video/mpeg",
        VLC_CODEC_H264,
        VLC_CODEC_A52,
    ),
    /// AVC HD/SD video with AC-3 audio including dual-mono channel mode, wrapped
    /// in MPEG-2 TS with valid timestamp for 50 Hz system.
    av_profile(
        "AVC_TS_HD_50_AC3_X_T",
        "ts",
        "video/mpeg",
        VLC_CODEC_H264,
        VLC_CODEC_A52,
    ),
    /// AVC HD/SD video with AC-3 audio including dual-mono channel mode,
    /// wrapped in MPEG-2 TS with valid timestamp for 60 Hz system.
    av_profile(
        "AVC_TS_HD_60_AC3_X_T",
        "ts",
        "video/mpeg",
        VLC_CODEC_H264,
        VLC_CODEC_A52,
    ),
    /// AVC wrapped in MPEG-2 transport stream, Main/High profile, with
    /// MPEG-2 AAC audio, with a valid non-zero timestamp field.
    av_profile(
        "AVC_TS_JP_AAC_T",
        "ts",
        "video/mpeg",
        VLC_CODEC_H264,
        VLC_CODEC_MP4A,
    ),
    /// AVC video with MPEG-4 HE-AAC v2 audio, encapsulated in MP4.
    av_profile(
        "AVC_MP4_EU",
        "mp4stream",
        "video/mp4",
        VLC_CODEC_H264,
        VLC_CODEC_MP4A,
    ),
    /// AVC video with AC-3 audio, encapsulated in MP4.
    av_profile(
        "AVC_MP4_EU",
        "mp4stream",
        "video/mp4",
        VLC_CODEC_H264,
        VLC_CODEC_A52,
    ),
    /// AVC wrapped in MP4 baseline profile CIF15 with AAC LC audio.
    av_profile(
        "AVC_MP4_BL_CIF15_AAC_520",
        "mp4stream",
        "video/mp4",
        VLC_CODEC_H264,
        VLC_CODEC_MP4A,
    ),
    /// AVC wrapped in MP4 baseline profile CIF30 with AAC LC audio.
    av_profile(
        "AVC_MP4_BL_CIF30_AAC_940",
        "mp4stream",
        "video/mp4",
        VLC_CODEC_H264,
        VLC_CODEC_MP4A,
    ),
    /// AVC Main Profile video with Enhanced AC-3 audio, encapsulated in MP4.
    av_profile(
        "AVC_MP4_MP_SD_EAC3",
        "mp4stream",
        "video/mp4",
        VLC_CODEC_H264,
        VLC_CODEC_EAC3,
    ),
    /// AVC High Profile HD video with MPEG-4 AAC audio, encapsulated in MP4.
    av_profile(
        "AVC_MP4_MP_SD",
        "mp4stream",
        "video/mp4",
        VLC_CODEC_H264,
        VLC_CODEC_MP4A,
    ),
    /// AVC High Profile video with Enhanced AC-3 audio, encapsulated in MP4.
    av_profile(
        "AVC_MP4_HP_HD_EAC3",
        "mp4stream",
        "video/mp4",
        VLC_CODEC_H264,
        VLC_CODEC_EAC3,
    ),
    /// AVC high profile video with HE AAC v2 stereo or HE AAC 7.1-channel audio,
    /// encapsulated in an MP4 file.
    av_profile(
        "AVC_MP4_HD_HEAACv2_L6",
        "mp4stream",
        "video/mp4",
        VLC_CODEC_H264,
        VLC_CODEC_MP4A,
    ),
    /// AVC Main Profile video with MPEG-4 AAC audio, encapsulated in MKV.
    av_profile(
        "AVC_MKV_MP_HD_AAC_MULT5",
        "avformat{mux=matroska,options={live=1}}",
        "video/x-matroska",
        VLC_CODEC_H264,
        VLC_CODEC_MP4A,
    ),
    /// AVC Main Profile video with MPEG-4 HE-AAC audio, encapsulated in MKV.
    av_profile(
        "AVC_MKV_MP_HD_HEAAC_L4",
        "avformat{mux=matroska,options={live=1}}",
        "video/x-matroska",
        VLC_CODEC_H264,
        VLC_CODEC_MP4A,
    ),
    /// AVC Main Profile video with MPEG-1 L3 audio, encapsulated in MKV.
    av_profile(
        "AVC_MKV_MP_HD_MPEG1_L3",
        "avformat{mux=matroska,options={live=1}}",
        "video/x-matroska",
        VLC_CODEC_H264,
        VLC_CODEC_MPGA,
    ),
    /// AVC Main Profile video with MP3 audio, encapsulated in MKV.
    av_profile(
        "AVC_MKV_MP_HD_MPEG1_L3",
        "avformat{mux=matroska,options={live=1}}",
        "video/x-matroska",
        VLC_CODEC_H264,
        VLC_CODEC_MP3,
    ),
    /// AVC High Profile video with MPEG-1 L3 audio, encapsulated in MKV.
    av_profile(
        "AVC_MKV_HP_HD_MPEG1_L3",
        "avformat{mux=matroska,options={live=1}}",
        "video/x-matroska",
        VLC_CODEC_H264,
        VLC_CODEC_MPGA,
    ),
    /// AVC High Profile video with MP3 audio, encapsulated in MKV.
    av_profile(
        "AVC_MKV_HP_HD_MPEG1_L3",
        "avformat{mux=matroska,options={live=1}}",
        "video/x-matroska",
        VLC_CODEC_H264,
        VLC_CODEC_MP3,
    ),
    /// AVC High Profile video with MPEG-4 AAC audio, encapsulated in MKV.
    av_profile(
        "AVC_MKV_HP_HD_AAC_MULT5",
        "avformat{mux=matroska,options={live=1}}",
        "video/x-matroska",
        VLC_CODEC_H264,
        VLC_CODEC_MP4A,
    ),
    /// AVC High Profile video with MPEG-4 HE-AAC audio, encapsulated in MKV.
    av_profile(
        "AVC_MKV_HP_HD_HEAAC_L4",
        "avformat{mux=matroska,options={live=1}}",
        "video/x-matroska",
        VLC_CODEC_H264,
        VLC_CODEC_MP4A,
    ),
    /// AVC SD video wrapped in MPEG-2 transport stream, as constrained by SCTE
    /// standards, with AAC audio and optional enhanced audio, without a timestamp field.
    av_profile(
        "DASH_AVC_TS_SD_ISO",
        "ts",
        "video/mp2t",
        VLC_CODEC_H264,
        VLC_CODEC_MP4A,
    ),
    /// AVC HD video wrapped in MPEG-2 transport stream, as constrained by SCTE
    /// standards, with AAC audio and optional enhanced audio, without a timestamp field.
    av_profile(
        "DASH_AVC_TS_HD_ISO",
        "ts",
        "video/mp2t",
        VLC_CODEC_H264,
        VLC_CODEC_MP4A,
    ),
    /// AVC Main Profile SD video with AAC audio and optional enhanced audio,
    /// encapsulated in MP4 conforming to DECE CFF SD profile requirements.
    av_profile(
        "DASH_AVC_MP4_SD",
        "mp4stream",
        "video/mp4",
        VLC_CODEC_H264,
        VLC_CODEC_MP4A,
    ),
    /// AVC Main Profile HD video with AAC audio and optional enhanced audio,
    /// encapsulated in MP4 conforming to DECE CFF HD profile requirements.
    av_profile(
        "DASH_AVC_MP4_HD",
        "mp4stream",
        "video/mp4",
        VLC_CODEC_H264,
        VLC_CODEC_MP4A,
    ),
    /// AVC Main Profile video with HE AACv2 L4 audio, encapsulated in MP4.
    av_profile(
        "DASH_AVC_MP4_SD_HEAACv2_L4",
        "mp4stream",
        "video/mp4",
        VLC_CODEC_H264,
        VLC_CODEC_MP4A,
    ),
    /// AVC High Profile video with HE AACv2 L4 audio, encapsulated in MP4.
    av_profile(
        "DASH_AVC_MP4_HD_HEAACv2_L4",
        "mp4stream",
        "video/mp4",
        VLC_CODEC_H264,
        VLC_CODEC_MP4A,
    ),
    /// AVC high profile video with HE AAC v2 stereo or HE AAC 7.1-channel audio,
    /// encapsulated in an MP4 file suitable for MPEG DASH conformant adaptive delivery.
    av_profile(
        "DASH_AVC_MP4_HD_HEAACv2_L6",
        "mp4stream",
        "video/mp4",
        VLC_CODEC_H264,
        VLC_CODEC_MP4A,
    ),
    /// HEVC High Profile HD and UHD video with AC-3, Enhanced AC-3, HE-AACv2
    /// or MPEG-1 LII audio, encapsulated in MP4.
    av_profile(
        "DASH_HEVC_MP4_UHD_NA",
        "mp4stream",
        "video/mp4",
        VLC_CODEC_HEVC,
        VLC_CODEC_MP2,
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn org_flags_bit_layout_and_or() {
        let flags = DlnaOrgFlags::STREAMING_TRANSFER_MODE
            | DlnaOrgFlags::BACKGROUND_TRANSFERT_MODE
            | DlnaOrgFlags::CONNECTION_STALL
            | DlnaOrgFlags::DLNA_V15;
        assert_eq!(flags.bits(), 0x0170_0000);
        assert!(flags.contains(DLNA_ORG_FLAG_STREAMING_TRANSFER_MODE));
        assert!(flags.contains(DLNA_ORG_FLAG_DLNA_V15));
        assert!(!flags.contains(DLNA_ORG_FLAG_SENDER_PACED));
        assert_eq!(DLNA_ORG_FLAG_SENDER_PACED.bits(), 0x8000_0000);
    }

    #[test]
    fn default_profiles_and_constructors() {
        assert_eq!(DEFAULT_AUDIO_PROFILE.name.as_ref(), "AAC_ISO_320");
        assert_eq!(DEFAULT_AUDIO_PROFILE.media, DlnaMediaClass::Audio);
        assert_eq!(DEFAULT_AUDIO_PROFILE.video_codec, VLC_CODEC_NONE);
        assert_eq!(DEFAULT_AUDIO_PROFILE.audio_codec, VLC_CODEC_MP4A);

        assert_eq!(DEFAULT_VIDEO_PROFILE.name.as_ref(), "AVC_MP4_MP_SD");
        assert_eq!(DEFAULT_VIDEO_PROFILE.media, DlnaMediaClass::Av);
        assert_eq!(DEFAULT_VIDEO_PROFILE.video_codec, VLC_CODEC_H264);
        assert_eq!(DEFAULT_VIDEO_PROFILE.audio_codec, VLC_CODEC_MP4A);

        assert_eq!(DEFAULT_IMAGE_PROFILE.name.as_ref(), "JPEG_MED");
        assert_eq!(DEFAULT_IMAGE_PROFILE.media, DlnaMediaClass::Image);
        assert_eq!(DEFAULT_IMAGE_PROFILE.video_codec, VLC_CODEC_JPEG);
        assert_eq!(DEFAULT_IMAGE_PROFILE.audio_codec, VLC_CODEC_NONE);

        let def = DlnaProfile::default();
        assert_eq!(def.video_codec, VLC_CODEC_UNKNOWN);
        assert_eq!(def.audio_codec, VLC_CODEC_UNKNOWN);

        let custom = DlnaProfile::new("CUSTOM", "ts", "video/mpeg", VLC_CODEC_H264, VLC_CODEC_A52);
        assert_eq!(custom.media, DlnaMediaClass::Av);
    }

    #[test]
    fn profile_list_completeness_and_endpoints() {
        assert_eq!(DLNA_PROFILE_LIST.len(), 63);
        assert_eq!(DLNA_PROFILE_LIST[0], DEFAULT_AUDIO_PROFILE);
        assert_eq!(DLNA_PROFILE_LIST[1], DEFAULT_VIDEO_PROFILE);

        let first_ogg = &DLNA_PROFILE_LIST[2];
        assert_eq!(first_ogg.name.as_ref(), "*");
        assert_eq!(first_ogg.mux.as_ref(), "ogg");
        assert_eq!(first_ogg.mime.as_ref(), "application/ogg");
        assert_eq!(first_ogg.audio_codec, VLC_CODEC_VORBIS);

        let last = DLNA_PROFILE_LIST.last().expect("non-empty profile list");
        assert_eq!(last.name.as_ref(), "DASH_HEVC_MP4_UHD_NA");
        assert_eq!(last.video_codec, VLC_CODEC_HEVC);
        assert_eq!(last.audio_codec, VLC_CODEC_MP2);
    }

    #[test]
    fn enums_match_upstream_discriminants() {
        assert_eq!(DlnaTransportProtocol::Unknown as u32, 0);
        assert_eq!(DlnaTransportProtocol::Http as u32, 1);
        assert_eq!(DlnaTransportProtocol::Rtp as u32, 2);
        assert_eq!(DlnaTransportProtocol::Any as u32, 3);

        assert_eq!(DlnaOrgConversion::None as u32, 0);
        assert_eq!(DlnaOrgConversion::Transcoded as u32, 1);

        assert_eq!(DlnaOrgOperation::None as u8, 0x00);
        assert_eq!(DlnaOrgOperation::Range as u8, 0x01);
        assert_eq!(DlnaOrgOperation::Timeseek as u8, 0x10);
        assert_eq!(
            (DlnaOrgOperation::Range as u8) | (DlnaOrgOperation::Timeseek as u8),
            0x11
        );
    }
}
