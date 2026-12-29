//! Pure-Rust port of `videolan/vlc` `include/vlc/libvlc_version.h`.
//!
//! Upstream provenance:
//! - File: `include/vlc/libvlc_version.h`
//! - Copyright (C) 2010 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module defines compile-time LibVLC version and ABI version constants
//! as well as safe helpers for packing, unpacking, and checking LibVLC ABI
//! compatibility.

use std::fmt;

#[allow(unused_imports)]
use crate::prelude::*;

/// LibVLC major version number (`LIBVLC_VERSION_MAJOR`).
pub const LIBVLC_VERSION_MAJOR: u32 = 4;

/// LibVLC minor version number (`LIBVLC_VERSION_MINOR`).
pub const LIBVLC_VERSION_MINOR: u32 = 0;

/// LibVLC revision number (`LIBVLC_VERSION_REVISION`).
pub const LIBVLC_VERSION_REVISION: u32 = 0;

/// LibVLC extra version number (`LIBVLC_VERSION_EXTRA`).
pub const LIBVLC_VERSION_EXTRA: u32 = 0;

/// Packs LibVLC version components into a single 32-bit integer (`LIBVLC_VERSION`).
#[inline]
pub const fn libvlc_version(maj: u32, min: u32, rev: u32, extra: u32) -> u32 {
    ((maj & 0xFF) << 24) | ((min & 0xFF) << 16) | ((rev & 0xFF) << 8) | (extra & 0xFF)
}

/// LibVLC full version as a single integer for comparison (`LIBVLC_VERSION_INT`).
pub const LIBVLC_VERSION_INT: u32 = libvlc_version(
    LIBVLC_VERSION_MAJOR,
    LIBVLC_VERSION_MINOR,
    LIBVLC_VERSION_REVISION,
    LIBVLC_VERSION_EXTRA,
);

/// LibVLC ABI major version number, updated when incompatible changes are added.
pub const LIBVLC_ABI_VERSION_MAJOR: u32 = 12;

/// LibVLC ABI minor version number, updated when compatible changes are added.
pub const LIBVLC_ABI_VERSION_MINOR: u32 = 0;

/// LibVLC ABI micro version number, updated with new releases.
pub const LIBVLC_ABI_VERSION_MICRO: u32 = 0;

/// Mask extracting the VLC major version from `LIBVLC_ABI_VERSION_INT`.
pub const LIBVLC_ABI_VLC_MAJOR_MASK: u32 = 0xFF00_0000;

/// Mask extracting the LibVLC major ABI version from `LIBVLC_ABI_VERSION_INT`.
pub const LIBVLC_ABI_MAJOR_MASK: u32 = 0x00FF_0000;

/// Mask extracting the LibVLC minor ABI version from `LIBVLC_ABI_VERSION_INT`.
pub const LIBVLC_ABI_MINOR_MASK: u32 = 0x0000_FF00;

/// Mask extracting the LibVLC ABI micro/revision version from `LIBVLC_ABI_VERSION_INT`.
pub const LIBVLC_ABI_MICRO_MASK: u32 = 0x0000_00FF;

/// LibVLC full ABI version combining the major VLC version and the `.so` version
/// (`LIBVLC_ABI_VERSION_INT`):
/// - `0xFF000000` gives the VLC major version
/// - `0x00FF0000` gives the LibVLC major ABI version
/// - `0x0000FF00` gives the LibVLC minor ABI version
/// - `0x000000FF` gives the LibVLC ABI revision
pub const LIBVLC_ABI_VERSION_INT: u32 = libvlc_version(
    LIBVLC_VERSION_MAJOR,
    LIBVLC_ABI_VERSION_MAJOR,
    LIBVLC_ABI_VERSION_MINOR,
    LIBVLC_ABI_VERSION_MICRO,
);

/// Structured representation of a packed LibVLC semantic version.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct LibVlcVersion {
    pub major: u8,
    pub minor: u8,
    pub revision: u8,
    pub extra: u8,
}

impl LibVlcVersion {
    /// Creates a new [`LibVlcVersion`] from its four 8-bit components.
    pub const fn new(major: u8, minor: u8, revision: u8, extra: u8) -> Self {
        Self {
            major,
            minor,
            revision,
            extra,
        }
    }

    /// Returns the build-time LibVLC version defined by this header.
    pub const fn current() -> Self {
        Self::from_int(LIBVLC_VERSION_INT)
    }

    /// Packs this version into the 32-bit `LIBVLC_VERSION` representation.
    pub const fn to_int(self) -> u32 {
        libvlc_version(
            self.major as u32,
            self.minor as u32,
            self.revision as u32,
            self.extra as u32,
        )
    }

    /// Unpacks a 32-bit `LIBVLC_VERSION` integer into its four components.
    pub const fn from_int(encoded: u32) -> Self {
        Self {
            major: ((encoded >> 24) & 0xFF) as u8,
            minor: ((encoded >> 16) & 0xFF) as u8,
            revision: ((encoded >> 8) & 0xFF) as u8,
            extra: (encoded & 0xFF) as u8,
        }
    }
}

impl Default for LibVlcVersion {
    fn default() -> Self {
        Self::current()
    }
}

impl fmt::Display for LibVlcVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.extra == 0 {
            write!(f, "{}.{}.{}", self.major, self.minor, self.revision)
        } else {
            write!(
                f,
                "{}.{}.{}.{}",
                self.major, self.minor, self.revision, self.extra
            )
        }
    }
}

/// Structured representation of a packed LibVLC ABI version (`LIBVLC_ABI_VERSION_INT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct LibVlcAbiVersion {
    pub vlc_major: u8,
    pub abi_major: u8,
    pub abi_minor: u8,
    pub abi_micro: u8,
}

impl LibVlcAbiVersion {
    /// Creates a new [`LibVlcAbiVersion`].
    pub const fn new(vlc_major: u8, abi_major: u8, abi_minor: u8, abi_micro: u8) -> Self {
        Self {
            vlc_major,
            abi_major,
            abi_minor,
            abi_micro,
        }
    }

    /// Returns the build-time LibVLC ABI version defined by this header.
    pub const fn current() -> Self {
        Self::from_int(LIBVLC_ABI_VERSION_INT)
    }

    /// Packs this ABI version into the 32-bit `LIBVLC_ABI_VERSION_INT` format.
    pub const fn to_int(self) -> u32 {
        libvlc_version(
            self.vlc_major as u32,
            self.abi_major as u32,
            self.abi_minor as u32,
            self.abi_micro as u32,
        )
    }

    /// Unpacks a 32-bit `LIBVLC_ABI_VERSION_INT` value using the documented bit masks.
    pub const fn from_int(encoded: u32) -> Self {
        Self {
            vlc_major: ((encoded & LIBVLC_ABI_VLC_MAJOR_MASK) >> 24) as u8,
            abi_major: ((encoded & LIBVLC_ABI_MAJOR_MASK) >> 16) as u8,
            abi_minor: ((encoded & LIBVLC_ABI_MINOR_MASK) >> 8) as u8,
            abi_micro: (encoded & LIBVLC_ABI_MICRO_MASK) as u8,
        }
    }

    /// Returns `true` if `self` (runtime ABI) is backward-compatible with `compiled_with`.
    ///
    /// Per `libvlc_version.h`: LibVLC is considered compatible when the VLC major
    /// and LibVLC ABI major versions match and the runtime minor ABI version is
    /// equal to or higher than the compiled minor ABI version.
    pub const fn is_compatible_with(self, compiled_with: Self) -> bool {
        self.vlc_major == compiled_with.vlc_major
            && self.abi_major == compiled_with.abi_major
            && self.abi_minor >= compiled_with.abi_minor
    }
}

impl Default for LibVlcAbiVersion {
    fn default() -> Self {
        Self::current()
    }
}

impl fmt::Display for LibVlcAbiVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "vlc{}-abi {}.{}.{}",
            self.vlc_major, self.abi_major, self.abi_minor, self.abi_micro
        )
    }
}

/// Checks ABI compatibility directly from packed `LIBVLC_ABI_VERSION_INT` integers.
#[inline]
pub const fn libvlc_abi_is_compatible(runtime_abi: u32, compiled_abi: u32) -> bool {
    LibVlcAbiVersion::from_int(runtime_abi)
        .is_compatible_with(LibVlcAbiVersion::from_int(compiled_abi))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_header_constants_and_packed_integers() {
        assert_eq!(LIBVLC_VERSION_MAJOR, 4);
        assert_eq!(LIBVLC_VERSION_MINOR, 0);
        assert_eq!(LIBVLC_VERSION_REVISION, 0);
        assert_eq!(LIBVLC_VERSION_EXTRA, 0);
        assert_eq!(LIBVLC_VERSION_INT, 0x0400_0000);

        assert_eq!(LIBVLC_ABI_VERSION_MAJOR, 12);
        assert_eq!(LIBVLC_ABI_VERSION_MINOR, 0);
        assert_eq!(LIBVLC_ABI_VERSION_MICRO, 0);
        assert_eq!(LIBVLC_ABI_VERSION_INT, 0x040C_0000);
    }

    #[test]
    fn test_version_pack_unpack_and_display() {
        let v = LibVlcVersion::new(3, 0, 21, 1);
        let packed = v.to_int();
        assert_eq!(packed, libvlc_version(3, 0, 21, 1));
        assert_eq!(packed, 0x0300_1501);
        assert_eq!(LibVlcVersion::from_int(packed), v);
        assert_eq!(v.to_string(), "3.0.21.1");
        assert_eq!(LibVlcVersion::current().to_string(), "4.0.0");
    }

    #[test]
    fn test_abi_masks_and_roundtrip() {
        let abi = LibVlcAbiVersion::new(4, 12, 3, 7);
        let encoded = abi.to_int();
        assert_eq!(encoded & LIBVLC_ABI_VLC_MAJOR_MASK, 0x0400_0000);
        assert_eq!(encoded & LIBVLC_ABI_MAJOR_MASK, 0x000C_0000);
        assert_eq!(encoded & LIBVLC_ABI_MINOR_MASK, 0x0000_0300);
        assert_eq!(encoded & LIBVLC_ABI_MICRO_MASK, 0x0000_0007);
        assert_eq!(LibVlcAbiVersion::from_int(encoded), abi);
        assert_eq!(LibVlcAbiVersion::current(), LibVlcAbiVersion::new(4, 12, 0, 0));
    }

    #[test]
    fn test_abi_compatibility_rules() {
        let compiled = libvlc_version(4, 12, 2, 0);

        // Same minor and newer minor/micro are compatible.
        assert!(libvlc_abi_is_compatible(libvlc_version(4, 12, 2, 0), compiled));
        assert!(libvlc_abi_is_compatible(libvlc_version(4, 12, 2, 5), compiled));
        assert!(libvlc_abi_is_compatible(libvlc_version(4, 12, 3, 0), compiled));

        // Older minor is incompatible.
        assert!(!libvlc_abi_is_compatible(libvlc_version(4, 12, 1, 9), compiled));

        // Different ABI major or VLC major is incompatible.
        assert!(!libvlc_abi_is_compatible(libvlc_version(4, 13, 2, 0), compiled));
        assert!(!libvlc_abi_is_compatible(libvlc_version(5, 12, 2, 0), compiled));
    }
}
