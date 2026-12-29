//! Pure-Rust port of `videolan/vlc` upstream `include/vlc/libvlc_video.h`.
//!
//! LibVLC video-related enumerations for orientation, spherical/cubemap
//! projection, and stereoscopic multiview layouts.
//!
//! # Upstream Provenance
//! - File: `include/vlc/libvlc_video.h`
//! - Copyright (C) 1998-2010 VLC authors and VideoLAN
//! - Copyright (C) 2023 Videolabs
//! - Authors: Filippo Carone, Pierre d'Herbemont, Alexandre Janniaux
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;

use crate::prelude::*;

/// Picture orientation (`libvlc_video_orient_t`).
///
/// Describes the geometric orientation of decoded video planes relative to
/// display coordinates, matching EXIF / VLC `video_orientation_t` semantics.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum LibvlcVideoOrient {
    /// Normal. Top line represents top, left column left.
    #[default]
    TopLeft = 0,
    /// Flipped horizontally.
    TopRight = 1,
    /// Flipped vertically.
    BottomLeft = 2,
    /// Rotated 180 degrees.
    BottomRight = 3,
    /// Transposed.
    LeftTop = 4,
    /// Rotated 90 degrees clockwise (or 270 anti-clockwise).
    LeftBottom = 5,
    /// Rotated 90 degrees anti-clockwise.
    RightTop = 6,
    /// Anti-transposed.
    RightBottom = 7,
}

impl LibvlcVideoOrient {
    /// All orientation variants in discriminant order.
    pub const ALL: [Self; 8] = [
        Self::TopLeft,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomRight,
        Self::LeftTop,
        Self::LeftBottom,
        Self::RightTop,
        Self::RightBottom,
    ];

    /// Returns the raw C enum discriminant.
    pub const fn as_raw(self) -> u32 {
        self as u32
    }

    /// Converts a raw C enum discriminant into `LibvlcVideoOrient`, if valid.
    pub const fn from_raw(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::TopLeft),
            1 => Some(Self::TopRight),
            2 => Some(Self::BottomLeft),
            3 => Some(Self::BottomRight),
            4 => Some(Self::LeftTop),
            5 => Some(Self::LeftBottom),
            6 => Some(Self::RightTop),
            7 => Some(Self::RightBottom),
            _ => None,
        }
    }

    /// Parses a raw C enum discriminant into `LibvlcVideoOrient`, returning `VlcError::InvalidArg` on unknown values.
    pub fn from_code(value: u32) -> VlcResult<Self> {
        Self::from_raw(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("invalid libvlc_video_orient_t value: {value}"))
        })
    }

    /// Returns `true` if this orientation swaps horizontal and vertical axes (90/270 degree rotation or transpose).
    pub const fn swaps_dimensions(self) -> bool {
        matches!(
            self,
            Self::LeftTop | Self::LeftBottom | Self::RightTop | Self::RightBottom
        )
    }

    /// Returns `true` if this orientation includes a mirror flip (odd parity reflection).
    pub const fn is_mirrored(self) -> bool {
        matches!(
            self,
            Self::TopRight | Self::BottomLeft | Self::LeftTop | Self::RightBottom
        )
    }
}

impl TryFrom<u32> for LibvlcVideoOrient {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        Self::from_code(value)
    }
}

impl From<LibvlcVideoOrient> for u32 {
    fn from(value: LibvlcVideoOrient) -> Self {
        value.as_raw()
    }
}

impl fmt::Display for LibvlcVideoOrient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::TopLeft => "top-left",
            Self::TopRight => "top-right",
            Self::BottomLeft => "bottom-left",
            Self::BottomRight => "bottom-right",
            Self::LeftTop => "left-top",
            Self::LeftBottom => "left-bottom",
            Self::RightTop => "right-top",
            Self::RightBottom => "right-bottom",
        };
        f.write_str(name)
    }
}

/// Video projection mode (`libvlc_video_projection_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum LibvlcVideoProjection {
    /// Standard planar rectangular projection.
    #[default]
    Rectangular = 0,
    /// 360-degree spherical equirectangular projection.
    Equirectangular = 1,
    /// Standard cubemap layout (`0x100`).
    CubemapLayoutStandard = 0x100,
}

impl LibvlcVideoProjection {
    /// All projection variants in discriminant order.
    pub const ALL: [Self; 3] = [
        Self::Rectangular,
        Self::Equirectangular,
        Self::CubemapLayoutStandard,
    ];

    /// Returns the raw C enum discriminant.
    pub const fn as_raw(self) -> u32 {
        self as u32
    }

    /// Converts a raw C enum discriminant into `LibvlcVideoProjection`, if valid.
    pub const fn from_raw(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::Rectangular),
            1 => Some(Self::Equirectangular),
            0x100 => Some(Self::CubemapLayoutStandard),
            _ => None,
        }
    }

    /// Parses a raw C enum discriminant into `LibvlcVideoProjection`, returning `VlcError::InvalidArg` on unknown values.
    pub fn from_code(value: u32) -> VlcResult<Self> {
        Self::from_raw(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("invalid libvlc_video_projection_t value: {value}"))
        })
    }

    /// Returns `true` if the projection represents a 360-degree / spherical or cubemap scene.
    pub const fn is_spherical(self) -> bool {
        !matches!(self, Self::Rectangular)
    }
}

impl TryFrom<u32> for LibvlcVideoProjection {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        Self::from_code(value)
    }
}

impl From<LibvlcVideoProjection> for u32 {
    fn from(value: LibvlcVideoProjection) -> Self {
        value.as_raw()
    }
}

impl fmt::Display for LibvlcVideoProjection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Rectangular => "rectangular",
            Self::Equirectangular => "equirectangular",
            Self::CubemapLayoutStandard => "cubemap-layout-standard",
        };
        f.write_str(name)
    }
}

/// Stereoscopic multiview packing mode (`libvlc_video_multiview_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum LibvlcVideoMultiview {
    /// No stereoscopy: 2D picture.
    #[default]
    TwoD = 0,
    /// Side-by-side stereo packing.
    StereoSbs = 1,
    /// Top-bottom stereo packing.
    StereoTb = 2,
    /// Row-sequential stereo packing.
    StereoRow = 3,
    /// Column-sequential stereo packing.
    StereoCol = 4,
    /// Frame-sequential stereo packing.
    StereoFrame = 5,
    /// Checkerboard pattern stereo packing.
    StereoCheckerboard = 6,
}

impl LibvlcVideoMultiview {
    /// All multiview variants in discriminant order.
    pub const ALL: [Self; 7] = [
        Self::TwoD,
        Self::StereoSbs,
        Self::StereoTb,
        Self::StereoRow,
        Self::StereoCol,
        Self::StereoFrame,
        Self::StereoCheckerboard,
    ];

    /// Returns the raw C enum discriminant.
    pub const fn as_raw(self) -> u32 {
        self as u32
    }

    /// Converts a raw C enum discriminant into `LibvlcVideoMultiview`, if valid.
    pub const fn from_raw(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::TwoD),
            1 => Some(Self::StereoSbs),
            2 => Some(Self::StereoTb),
            3 => Some(Self::StereoRow),
            4 => Some(Self::StereoCol),
            5 => Some(Self::StereoFrame),
            6 => Some(Self::StereoCheckerboard),
            _ => None,
        }
    }

    /// Parses a raw C enum discriminant into `LibvlcVideoMultiview`, returning `VlcError::InvalidArg` on unknown values.
    pub fn from_code(value: u32) -> VlcResult<Self> {
        Self::from_raw(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("invalid libvlc_video_multiview_t value: {value}"))
        })
    }

    /// Returns `true` if this multiview mode carries stereoscopic (two-eye) imagery.
    pub const fn is_stereoscopic(self) -> bool {
        !matches!(self, Self::TwoD)
    }
}

impl TryFrom<u32> for LibvlcVideoMultiview {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        Self::from_code(value)
    }
}

impl From<LibvlcVideoMultiview> for u32 {
    fn from(value: LibvlcVideoMultiview) -> Self {
        value.as_raw()
    }
}

impl fmt::Display for LibvlcVideoMultiview {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::TwoD => "2d",
            Self::StereoSbs => "stereo-sbs",
            Self::StereoTb => "stereo-tb",
            Self::StereoRow => "stereo-row",
            Self::StereoCol => "stereo-col",
            Self::StereoFrame => "stereo-frame",
            Self::StereoCheckerboard => "stereo-checkerboard",
        };
        f.write_str(name)
    }
}

/// C-compatible alias for `LibvlcVideoOrient` (`libvlc_video_orient_t`).
#[allow(non_camel_case_types)]
pub type libvlc_video_orient_t = LibvlcVideoOrient;

/// C-compatible alias for `LibvlcVideoProjection` (`libvlc_video_projection_t`).
#[allow(non_camel_case_types)]
pub type libvlc_video_projection_t = LibvlcVideoProjection;

/// C-compatible alias for `LibvlcVideoMultiview` (`libvlc_video_multiview_t`).
#[allow(non_camel_case_types)]
pub type libvlc_video_multiview_t = LibvlcVideoMultiview;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orient_discriminants_and_properties() {
        assert_eq!(LibvlcVideoOrient::default(), LibvlcVideoOrient::TopLeft);
        for (idx, &orient) in LibvlcVideoOrient::ALL.iter().enumerate() {
            let raw = idx as u32;
            assert_eq!(orient.as_raw(), raw);
            assert_eq!(LibvlcVideoOrient::from_raw(raw), Some(orient));
            assert_eq!(LibvlcVideoOrient::try_from(raw), Ok(orient));
            assert_eq!(u32::from(orient), raw);
        }
        assert!(matches!(
            LibvlcVideoOrient::from_code(8),
            Err(VlcError::InvalidArg(_))
        ));

        assert!(!LibvlcVideoOrient::TopLeft.swaps_dimensions());
        assert!(!LibvlcVideoOrient::BottomRight.swaps_dimensions());
        assert!(LibvlcVideoOrient::LeftTop.swaps_dimensions());
        assert!(LibvlcVideoOrient::LeftBottom.swaps_dimensions());
        assert!(LibvlcVideoOrient::RightTop.swaps_dimensions());
        assert!(LibvlcVideoOrient::RightBottom.swaps_dimensions());

        assert!(!LibvlcVideoOrient::TopLeft.is_mirrored());
        assert!(LibvlcVideoOrient::TopRight.is_mirrored());
        assert!(LibvlcVideoOrient::BottomLeft.is_mirrored());
        assert!(!LibvlcVideoOrient::BottomRight.is_mirrored());
    }

    #[test]
    fn projection_discriminants_including_cubemap_offset() {
        assert_eq!(
            LibvlcVideoProjection::default(),
            LibvlcVideoProjection::Rectangular
        );
        assert_eq!(LibvlcVideoProjection::Rectangular.as_raw(), 0);
        assert_eq!(LibvlcVideoProjection::Equirectangular.as_raw(), 1);
        assert_eq!(LibvlcVideoProjection::CubemapLayoutStandard.as_raw(), 0x100);

        for &proj in &LibvlcVideoProjection::ALL {
            assert_eq!(LibvlcVideoProjection::try_from(proj.as_raw()), Ok(proj));
        }
        assert_eq!(LibvlcVideoProjection::from_raw(2), None);
        assert!(matches!(
            LibvlcVideoProjection::from_code(0x101),
            Err(VlcError::InvalidArg(_))
        ));

        assert!(!LibvlcVideoProjection::Rectangular.is_spherical());
        assert!(LibvlcVideoProjection::Equirectangular.is_spherical());
        assert!(LibvlcVideoProjection::CubemapLayoutStandard.is_spherical());
    }

    #[test]
    fn multiview_discriminants_and_stereoscopy() {
        assert_eq!(
            LibvlcVideoMultiview::default(),
            LibvlcVideoMultiview::TwoD
        );
        for (idx, &mv) in LibvlcVideoMultiview::ALL.iter().enumerate() {
            let raw = idx as u32;
            assert_eq!(mv.as_raw(), raw);
            assert_eq!(LibvlcVideoMultiview::from_raw(raw), Some(mv));
            assert_eq!(LibvlcVideoMultiview::try_from(raw), Ok(mv));
            assert_eq!(mv.is_stereoscopic(), idx != 0);
        }
        assert!(matches!(
            LibvlcVideoMultiview::from_code(7),
            Err(VlcError::InvalidArg(_))
        ));
        assert_eq!(
            LibvlcVideoMultiview::StereoCheckerboard.to_string(),
            "stereo-checkerboard"
        );
    }
}
