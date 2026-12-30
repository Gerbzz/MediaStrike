//! Pure-Rust port of `videolan/vlc` `modules/codec/avcodec/avcommon_compat.h`.
//!
//! Upstream provenance:
//! - File: `modules/codec/avcodec/avcommon_compat.h`
//! - Copyright (C) 2001-2013 VLC authors and VideoLAN
//! - Authors: Laurent Aimar, Jean-Baptiste Kempf
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides version-encoding, FFmpeg/libav (`libavcodec`, `libavutil`,
//! `libavformat`) version-check predicates, legacy FFmpeg API availability
//! flags (`FF_API_AVIO_WRITE_NONCONST`, `FF_API_V408_CODECID`), and profile
//! macro naming compatibility (`AVPROFILE(prof)` -> `AV_PROFILE_*` vs
//! `FF_PROFILE_*`).

use std::fmt;

/// Major `libavformat` version in which `FF_API_AVIO_WRITE_NONCONST` was removed (FFmpeg 7).
pub const FF_API_AVIO_WRITE_NONCONST_REMOVED_MAJOR: u32 = 61;

/// Major `libavcodec` version in which `FF_API_V408_CODECID` was removed (FFmpeg 9).
pub const FF_API_V408_CODECID_REMOVED_MAJOR: u32 = 63;

/// Minimum `libavcodec` version (`60.26.100`) where `AV_PROFILE_*` replaced `FF_PROFILE_*`.
pub const AV_PROFILE_MIN_VERSION: AvVersion = AvVersion::new(60, 26, 100);

/// Encodes `(major, minor, micro)` into FFmpeg's `AV_VERSION_INT(a, b, c)` integer representation:
/// `((major) << 16) | ((minor) << 8) | (micro)`.
#[inline]
pub const fn av_version_int(major: u32, minor: u32, micro: u32) -> u32 {
    (major << 16) | (minor << 8) | micro
}

/// Decodes an `AV_VERSION_INT`-encoded integer into `(major, minor, micro)`.
#[inline]
pub const fn av_version_from_int(version_int: u32) -> AvVersion {
    AvVersion {
        major: (version_int >> 16) & 0xFFFF,
        minor: (version_int >> 8) & 0xFF,
        micro: version_int & 0xFF,
    }
}

/// Semantic version triple `(major, minor, micro)` for FFmpeg/libav libraries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AvVersion {
    pub major: u32,
    pub minor: u32,
    pub micro: u32,
}

impl AvVersion {
    /// Creates a new [`AvVersion`] from `(major, minor, micro)`.
    #[inline]
    pub const fn new(major: u32, minor: u32, micro: u32) -> Self {
        Self {
            major,
            minor,
            micro,
        }
    }

    /// Decodes an `AV_VERSION_INT`-encoded integer into [`AvVersion`].
    #[inline]
    pub const fn from_int(version_int: u32) -> Self {
        av_version_from_int(version_int)
    }

    /// Encodes this version using FFmpeg's `AV_VERSION_INT(major, minor, micro)`.
    #[inline]
    pub const fn to_int(self) -> u32 {
        av_version_int(self.major, self.minor, self.micro)
    }

    /// Returns `true` if `self.to_int() >= av_version_int(major, minor, micro)`.
    #[inline]
    pub const fn check(self, major: u32, minor: u32, micro: u32) -> bool {
        self.to_int() >= av_version_int(major, minor, micro)
    }
}

impl fmt::Display for AvVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.micro)
    }
}

/// Equivalent of `LIBAVCODEC_VERSION_CHECK(a, b, c)`.
#[inline]
pub const fn libavcodec_version_check(
    current: AvVersion,
    major: u32,
    minor: u32,
    micro: u32,
) -> bool {
    current.check(major, minor, micro)
}

/// Equivalent of `LIBAVUTIL_VERSION_CHECK(a, b, c)`.
#[inline]
pub const fn libavutil_version_check(
    current: AvVersion,
    major: u32,
    minor: u32,
    micro: u32,
) -> bool {
    current.check(major, minor, micro)
}

/// Equivalent of `LIBAVFORMAT_VERSION_CHECK(a, b, c)` when `libavformat` is available.
#[inline]
pub const fn libavformat_version_check(
    current: Option<AvVersion>,
    major: u32,
    minor: u32,
    micro: u32,
) -> bool {
    match current {
        Some(ver) => ver.check(major, minor, micro),
        None => false,
    }
}

/// Equivalent of `FF_API_AVIO_WRITE_NONCONST` (`LIBAVFORMAT_VERSION_MAJOR < 61`, removed in FFmpeg 7).
#[inline]
pub const fn ff_api_avio_write_nonconst(libavformat_major: u32) -> bool {
    libavformat_major < FF_API_AVIO_WRITE_NONCONST_REMOVED_MAJOR
}

/// Equivalent of `FF_API_V408_CODECID` (`LIBAVCODEC_VERSION_MAJOR < 63`, removed in FFmpeg 9).
#[inline]
pub const fn ff_api_v408_codecid(libavcodec_major: u32) -> bool {
    libavcodec_major < FF_API_V408_CODECID_REMOVED_MAJOR
}

/// Profile symbol prefix selected by the upstream `AVPROFILE(prof)` macro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AvProfilePrefix {
    /// `AV_PROFILE_<prof>` for `libavcodec >= 60.26.100`.
    AvProfile,
    /// `FF_PROFILE_<prof>` for `libavcodec < 60.26.100`.
    FfProfile,
}

impl AvProfilePrefix {
    /// Returns the C preprocessor prefix (`"AV_PROFILE_"` or `"FF_PROFILE_"`).
    #[inline]
    pub const fn prefix_str(self) -> &'static str {
        match self {
            Self::AvProfile => "AV_PROFILE_",
            Self::FfProfile => "FF_PROFILE_",
        }
    }

    /// Formats the full C symbol name for `prof` (e.g. `"AV_PROFILE_H264_HIGH"`).
    pub fn format_symbol(self, prof: &str) -> String {
        format!("{}{}", self.prefix_str(), prof)
    }
}

/// Selects the profile prefix according to `LIBAVCODEC_VERSION_CHECK(60, 26, 100)`.
#[inline]
pub const fn avprofile_prefix(libavcodec_version: AvVersion) -> AvProfilePrefix {
    if libavcodec_version_check(
        libavcodec_version,
        AV_PROFILE_MIN_VERSION.major,
        AV_PROFILE_MIN_VERSION.minor,
        AV_PROFILE_MIN_VERSION.micro,
    ) {
        AvProfilePrefix::AvProfile
    } else {
        AvProfilePrefix::FfProfile
    }
}

/// Equivalent of `AVPROFILE(prof)` returning the resolved symbol identifier.
pub fn avprofile(libavcodec_version: AvVersion, prof: &str) -> String {
    avprofile_prefix(libavcodec_version).format_symbol(prof)
}

/// Bundle of detected FFmpeg/libav library versions for compatibility checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AvCompatVersions {
    pub libavcodec: AvVersion,
    pub libavutil: AvVersion,
    pub libavformat: Option<AvVersion>,
}

impl AvCompatVersions {
    /// Creates a new [`AvCompatVersions`] descriptor.
    #[inline]
    pub const fn new(
        libavcodec: AvVersion,
        libavutil: AvVersion,
        libavformat: Option<AvVersion>,
    ) -> Self {
        Self {
            libavcodec,
            libavutil,
            libavformat,
        }
    }

    /// Evaluates `LIBAVCODEC_VERSION_CHECK(major, minor, micro)`.
    #[inline]
    pub const fn libavcodec_check(&self, major: u32, minor: u32, micro: u32) -> bool {
        libavcodec_version_check(self.libavcodec, major, minor, micro)
    }

    /// Evaluates `LIBAVUTIL_VERSION_CHECK(major, minor, micro)`.
    #[inline]
    pub const fn libavutil_check(&self, major: u32, minor: u32, micro: u32) -> bool {
        libavutil_version_check(self.libavutil, major, minor, micro)
    }

    /// Evaluates `LIBAVFORMAT_VERSION_CHECK(major, minor, micro)`.
    #[inline]
    pub const fn libavformat_check(&self, major: u32, minor: u32, micro: u32) -> bool {
        libavformat_version_check(self.libavformat, major, minor, micro)
    }

    /// Evaluates `FF_API_AVIO_WRITE_NONCONST` if `libavformat` is present.
    #[inline]
    pub const fn ff_api_avio_write_nonconst(&self) -> Option<bool> {
        match self.libavformat {
            Some(ver) => Some(ff_api_avio_write_nonconst(ver.major)),
            None => None,
        }
    }

    /// Evaluates `FF_API_V408_CODECID`.
    #[inline]
    pub const fn ff_api_v408_codecid(&self) -> bool {
        ff_api_v408_codecid(self.libavcodec.major)
    }

    /// Returns the [`AvProfilePrefix`] selected by `self.libavcodec`.
    #[inline]
    pub const fn avprofile_prefix(&self) -> AvProfilePrefix {
        avprofile_prefix(self.libavcodec)
    }

    /// Evaluates `AVPROFILE(prof)` for `self.libavcodec`.
    pub fn avprofile(&self, prof: &str) -> String {
        avprofile(self.libavcodec, prof)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_int_roundtrip_and_checks() {
        let v = AvVersion::new(60, 26, 100);
        assert_eq!(v.to_int(), (60 << 16) | (26 << 8) | 100);
        assert_eq!(AvVersion::from_int(v.to_int()), v);
        assert!(libavcodec_version_check(v, 60, 26, 100));
        assert!(libavcodec_version_check(v, 60, 26, 99));
        assert!(!libavcodec_version_check(v, 60, 26, 101));
        assert!(!libavcodec_version_check(v, 61, 0, 0));

        assert!(libavutil_version_check(AvVersion::new(58, 29, 100), 58, 0, 0));
        assert!(!libavformat_version_check(None, 60, 0, 0));
        assert!(libavformat_version_check(
            Some(AvVersion::new(61, 1, 100)),
            61,
            1,
            100
        ));
    }

    #[test]
    fn ff_api_deprecation_gates() {
        assert!(ff_api_avio_write_nonconst(60));
        assert!(!ff_api_avio_write_nonconst(61));
        assert!(!ff_api_avio_write_nonconst(62));

        assert!(ff_api_v408_codecid(62));
        assert!(!ff_api_v408_codecid(63));
        assert!(!ff_api_v408_codecid(64));
    }

    #[test]
    fn avprofile_macro_prefix_selection() {
        assert_eq!(
            avprofile_prefix(AvVersion::new(60, 25, 100)),
            AvProfilePrefix::FfProfile
        );
        assert_eq!(
            avprofile(AvVersion::new(60, 25, 100), "H264_HIGH"),
            "FF_PROFILE_H264_HIGH"
        );
        assert_eq!(
            avprofile_prefix(AvVersion::new(60, 26, 100)),
            AvProfilePrefix::AvProfile
        );
        assert_eq!(
            avprofile(AvVersion::new(61, 0, 0), "AAC_MAIN"),
            "AV_PROFILE_AAC_MAIN"
        );

        let bundle = AvCompatVersions::new(
            AvVersion::new(61, 19, 100),
            AvVersion::new(59, 39, 100),
            Some(AvVersion::new(61, 7, 100)),
        );
        assert_eq!(bundle.ff_api_avio_write_nonconst(), Some(false));
        assert!(bundle.ff_api_v408_codecid());
        assert!(bundle.libavformat_check(61, 7, 100));
        assert_eq!(bundle.avprofile("HEVC_MAIN"), "AV_PROFILE_HEVC_MAIN");
    }
}
