//! Pure-Rust port of `videolan/vlc` `modules/video_filter/transform.c`.
//!
//! Video transformation filter (`transform`): rotates or flips video by updating
//! the output `VideoFormat` orientation metadata without altering picture
//! dimensions or copying frame buffers.
//!
//! Provenance: ported from `videolan/vlc` (`modules/video_filter/transform.c`),
//! Copyright (C) 2000-2006 VLC authors and VideoLAN, 2010 Laurent Aimar,
//! 2012 Rémi Denis-Courmont.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`).

use std::collections::HashMap;

use crate::prelude::{VlcError, VlcFourcc, VlcFrame, VlcRational, VlcResult, VlcValue};

/// Configuration option prefix (`#define CFG_PREFIX "transform-"`).
pub const CFG_PREFIX: &str = "transform-";

/// Option name relative to [`CFG_PREFIX`].
pub const OPT_TYPE: &str = "type";

/// Full option key (`"transform-type"`).
pub const CFG_TYPE_KEY: &str = "transform-type";

/// Default transform mode when none or an invalid value is configured.
pub const DEFAULT_TRANSFORM_TYPE: &str = "90";

/// Option UI label (`TYPE_TEXT`).
pub const TYPE_TEXT: &str = "Transform type";

/// VLC module metadata constants (`vlc_module_begin` .. `vlc_module_end`).
pub const MODULE_DESCRIPTION: &str = "Video transformation filter";
pub const MODULE_SHORTNAME: &str = "Transformation";
pub const MODULE_HELP: &str = "Rotate or flip the video";
pub const MODULE_SHORTCUT: &str = "transform";
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_VIDEO_VFILTER";

/// Ordered option value list (`type_list`).
pub const TYPE_LIST: [&str; 7] = [
    "90",
    "180",
    "270",
    "hflip",
    "vflip",
    "transpose",
    "antitranspose",
];

/// Human-readable option descriptions (`type_list_text`).
pub const TYPE_LIST_TEXT: [&str; 7] = [
    "Rotate by 90 degrees",
    "Rotate by 180 degrees",
    "Rotate by 270 degrees",
    "Flip horizontally",
    "Flip vertically",
    "Transpose",
    "Anti-transpose",
];

/// Picture orientation (`video_orientation_t` in `include/vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VideoOrientation {
    /// Top line represents top, left column left (`ORIENT_TOP_LEFT` / `ORIENT_NORMAL`).
    #[default]
    TopLeft = 0,
    /// Flipped horizontally (`ORIENT_TOP_RIGHT` / `ORIENT_HFLIPPED`).
    TopRight = 1,
    /// Flipped vertically (`ORIENT_BOTTOM_LEFT` / `ORIENT_VFLIPPED`).
    BottomLeft = 2,
    /// Rotated 180 degrees (`ORIENT_BOTTOM_RIGHT` / `ORIENT_ROTATED_180`).
    BottomRight = 3,
    /// Transposed (`ORIENT_LEFT_TOP` / `ORIENT_TRANSPOSED`).
    LeftTop = 4,
    /// Rotated 90 degrees anti-clockwise (`ORIENT_LEFT_BOTTOM` / `ORIENT_ROTATED_270`).
    LeftBottom = 5,
    /// Rotated 90 degrees clockwise (`ORIENT_RIGHT_TOP` / `ORIENT_ROTATED_90`).
    RightTop = 6,
    /// Anti-transposed (`ORIENT_RIGHT_BOTTOM` / `ORIENT_ANTI_TRANSPOSED`).
    RightBottom = 7,
}

impl VideoOrientation {
    pub const NORMAL: Self = Self::TopLeft;
    pub const TRANSPOSED: Self = Self::LeftTop;
    pub const ANTI_TRANSPOSED: Self = Self::RightBottom;
    pub const HFLIPPED: Self = Self::TopRight;
    pub const VFLIPPED: Self = Self::BottomLeft;
    pub const ROTATED_180: Self = Self::BottomRight;
    pub const ROTATED_270: Self = Self::LeftBottom;
    pub const ROTATED_90: Self = Self::RightTop;

    /// Returns `true` if the orientation is mirrored (`ORIENT_IS_MIRROR`).
    pub const fn is_mirror(self) -> bool {
        ((self as u8).count_ones() & 1) != 0
    }

    /// Returns `true` if the orientation swaps width and height (`ORIENT_IS_SWAP`).
    pub const fn is_swap(self) -> bool {
        ((self as u8) & 4) != 0
    }

    /// Converts a [`VideoTransform`] value into its matching [`VideoOrientation`].
    pub const fn from_transform(transform: VideoTransform) -> Self {
        match transform {
            VideoTransform::Identity => Self::TopLeft,
            VideoTransform::HFlip => Self::TopRight,
            VideoTransform::VFlip => Self::BottomLeft,
            VideoTransform::R180 => Self::BottomRight,
            VideoTransform::Transpose => Self::LeftTop,
            VideoTransform::R270 => Self::LeftBottom,
            VideoTransform::R90 => Self::RightTop,
            VideoTransform::AntiTranspose => Self::RightBottom,
        }
    }

    /// Converts this orientation into its numeric EXIF orientation (1..=8).
    pub const fn to_exif(self) -> u8 {
        ((0x7685_3421u32 >> (4 * (self as u32))) & 0x0f) as u8
    }

    /// Converts an EXIF orientation tag (1..=8) into [`VideoOrientation`].
    pub const fn from_exif(exif: u8) -> Option<Self> {
        if exif < 1 || exif > 8 {
            return None;
        }
        let raw = ((0x5764_2310u32 >> (4 * ((exif as u32) - 1))) & 0x07) as u8;
        match raw {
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
}

/// Video transformation operation (`video_transform_t` in `include/vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VideoTransform {
    #[default]
    Identity = 0,
    HFlip = 1,
    VFlip = 2,
    R180 = 3,
    Transpose = 4,
    R270 = 5,
    R90 = 6,
    AntiTranspose = 7,
}

impl VideoTransform {
    /// Converts a [`VideoOrientation`] into its corresponding [`VideoTransform`].
    pub const fn from_orientation(orient: VideoOrientation) -> Self {
        match orient {
            VideoOrientation::TopLeft => Self::Identity,
            VideoOrientation::TopRight => Self::HFlip,
            VideoOrientation::BottomLeft => Self::VFlip,
            VideoOrientation::BottomRight => Self::R180,
            VideoOrientation::LeftTop => Self::Transpose,
            VideoOrientation::LeftBottom => Self::R270,
            VideoOrientation::RightTop => Self::R90,
            VideoOrientation::RightBottom => Self::AntiTranspose,
        }
    }

    /// Returns the inverse transform (`transform_Inverse` in `include/vlc_es.h`).
    pub const fn inverse(self) -> Self {
        match self {
            Self::R90 => Self::R270,
            Self::R270 => Self::R90,
            other => other,
        }
    }

    /// Decomposes a transform into `(angle_deg, hflip)` (`transform_GetBasicOps`).
    pub const fn basic_ops(self) -> (u32, bool) {
        let hflip = VideoOrientation::from_transform(self).is_mirror();
        let angle = match self {
            Self::R90 | Self::Transpose => 90,
            Self::R180 | Self::VFlip => 180,
            Self::R270 | Self::AntiTranspose => 270,
            Self::HFlip | Self::Identity => 0,
        };
        (angle, hflip)
    }

    /// Reconstructs a transform from `(angle_deg, hflip)` (`transform_FromBasicOps`).
    pub const fn from_basic_ops(angle: u32, hflip: bool) -> Self {
        match angle {
            90 => {
                if hflip {
                    Self::Transpose
                } else {
                    Self::R90
                }
            }
            180 => {
                if hflip {
                    Self::VFlip
                } else {
                    Self::R180
                }
            }
            270 => {
                if hflip {
                    Self::AntiTranspose
                } else {
                    Self::R270
                }
            }
            _ => {
                if hflip {
                    Self::HFlip
                } else {
                    Self::Identity
                }
            }
        }
    }

    /// Computes the transform required to go from `src` to `dst`
    /// (`video_format_GetTransform` in `src/misc/es_format.c`).
    pub const fn get_transform(src: VideoOrientation, dst: VideoOrientation) -> Self {
        let (angle1, hflip1) = Self::from_orientation(src).basic_ops();
        let (angle2, hflip2) = Self::from_orientation(dst).inverse().basic_ops();
        let angle = (angle1 + angle2) % 360;
        let hflip = hflip1 ^ hflip2;
        Self::from_basic_ops(angle, hflip)
    }
}

/// Transform lookup entry (`transform_description_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct TransformDescription {
    pub name: &'static str,
    pub operation: VideoTransform,
}

/// Supported transform mode table (`descriptions[]`).
pub const TRANSFORM_DESCRIPTIONS: [TransformDescription; 7] = [
    TransformDescription {
        name: "90",
        operation: VideoTransform::R90,
    },
    TransformDescription {
        name: "180",
        operation: VideoTransform::R180,
    },
    TransformDescription {
        name: "270",
        operation: VideoTransform::R270,
    },
    TransformDescription {
        name: "hflip",
        operation: VideoTransform::HFlip,
    },
    TransformDescription {
        name: "vflip",
        operation: VideoTransform::VFlip,
    },
    TransformDescription {
        name: "transpose",
        operation: VideoTransform::Transpose,
    },
    TransformDescription {
        name: "antitranspose",
        operation: VideoTransform::AntiTranspose,
    },
];

/// Looks up a transform description by its option string (`"90"`, `"hflip"`, ...).
pub fn lookup_transform(name: &str) -> Option<&'static TransformDescription> {
    TRANSFORM_DESCRIPTIONS.iter().find(|dsc| dsc.name == name)
}

/// Minimal `video_format_t` representation used by the transform filter.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub sar: VlcRational,
    pub frame_rate: VlcRational,
    pub orientation: VideoOrientation,
}

/// Filter chain configuration matching `config_ChainParse` / `var_InheritString`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FilterConfig {
    pub options: HashMap<String, VlcValue>,
}

impl FilterConfig {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_type(transform_type: impl Into<String>) -> Self {
        let mut cfg = Self::new();
        cfg.set_option(OPT_TYPE, VlcValue::String(transform_type.into()));
        cfg
    }

    pub fn set_option(&mut self, key: impl Into<String>, value: VlcValue) {
        self.options.insert(key.into(), value);
    }

    /// Resolves `"transform-type"` (preferring explicit prefixed key, then `"type"`).
    pub fn inherit_type_string(&self) -> Option<&str> {
        let val = self
            .options
            .get(CFG_TYPE_KEY)
            .or_else(|| self.options.get(OPT_TYPE))?;
        match val {
            VlcValue::String(s) => Some(s.as_str()),
            _ => None,
        }
    }
}

/// Module descriptor mirroring `vlc_module_begin() ... vlc_module_end()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct TransformModuleDescriptor {
    pub description: &'static str,
    pub shortname: &'static str,
    pub help: &'static str,
    pub subcategory: &'static str,
    pub shortcut: &'static str,
    pub option_name: &'static str,
    pub default_value: &'static str,
    pub option_text: &'static str,
    pub type_list: &'static [&'static str; 7],
    pub type_list_text: &'static [&'static str; 7],
    pub safe: bool,
}

/// Returns the static VLC module descriptor for `transform`.
pub const fn module_descriptor() -> TransformModuleDescriptor {
    TransformModuleDescriptor {
        description: MODULE_DESCRIPTION,
        shortname: MODULE_SHORTNAME,
        help: MODULE_HELP,
        subcategory: MODULE_SUBCATEGORY,
        shortcut: MODULE_SHORTCUT,
        option_name: CFG_TYPE_KEY,
        default_value: DEFAULT_TRANSFORM_TYPE,
        option_text: TYPE_TEXT,
        type_list: &TYPE_LIST,
        type_list_text: &TYPE_LIST_TEXT,
        safe: true,
    }
}

/// Instantiated `transform` video filter (`filter_t` after `Open`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TransformFilter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub operation: VideoTransform,
    pub mode_name: &'static str,
    pub warning: Option<String>,
}

impl TransformFilter {
    /// Opens the `transform` video filter (`Open` in `modules/video_filter/transform.c`).
    ///
    /// Rejects opening when `allow_fmt_out_change` is `false` (returns
    /// [`VlcError::InvalidArg`], mirroring `VLC_EINVAL`), selects the transform
    /// mode (falling back to `"90"` with a warning if absent/invalid), copies
    /// `fmt_in` to `fmt_out` **without changing dimensions**, and updates
    /// `fmt_out.orientation`.
    pub fn open(
        fmt_in: VideoFormat,
        allow_fmt_out_change: bool,
        cfg: &FilterConfig,
    ) -> VlcResult<Self> {
        if !allow_fmt_out_change {
            return Err(VlcError::InvalidArg(
                "Format change is not allowed".to_owned(),
            ));
        }

        let requested = cfg.inherit_type_string();
        let (dsc, warning) = match requested.and_then(lookup_transform) {
            Some(found) => (found, None),
            None => {
                let fallback = &TRANSFORM_DESCRIPTIONS[0];
                let warn = format!(
                    "No valid transform mode provided, using '{}'",
                    fallback.name
                );
                (fallback, Some(warn))
            }
        };

        // Change the output orientation. DO NOT change the dimensions.
        let mut fmt_out = fmt_in;
        let inv = dsc.operation.inverse();
        let composed =
            VideoTransform::get_transform(fmt_in.orientation, VideoOrientation::from_transform(inv));
        fmt_out.orientation = VideoOrientation::from_transform(composed);

        Ok(Self {
            fmt_in,
            fmt_out,
            operation: dsc.operation,
            mode_name: dsc.name,
            warning,
        })
    }

    /// Processes a video frame (`Filter` in `modules/video_filter/transform.c`).
    ///
    /// Returns the input frame unmodified; orientation metadata on `fmt_out`
    /// handles the actual rotation/flip downstream.
    pub fn filter_video(&self, src: VlcFrame) -> VlcFrame {
        src
    }

    /// Generic zero-copy pass-through helper mirroring `picture_t *Filter(filter_t *, picture_t *)`.
    pub fn filter<P>(&self, src: P) -> P {
        src
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_format(orientation: VideoOrientation) -> VideoFormat {
        VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"I420"),
            width: 1920,
            height: 1080,
            visible_width: 1920,
            visible_height: 1080,
            x_offset: 0,
            y_offset: 0,
            sar: VlcRational::new(1, 1),
            frame_rate: VlcRational::new(30, 1),
            orientation,
        }
    }

    #[test]
    fn descriptions_and_module_descriptor_match_upstream() {
        assert_eq!(TRANSFORM_DESCRIPTIONS.len(), TYPE_LIST.len());
        assert_eq!(TYPE_LIST.len(), TYPE_LIST_TEXT.len());
        for (i, dsc) in TRANSFORM_DESCRIPTIONS.iter().enumerate() {
            assert_eq!(dsc.name, TYPE_LIST[i]);
            assert_eq!(lookup_transform(dsc.name), Some(dsc));
        }
        assert_eq!(lookup_transform("invalid"), None);

        let desc = module_descriptor();
        assert_eq!(desc.shortcut, "transform");
        assert_eq!(desc.option_name, "transform-type");
        assert_eq!(desc.default_value, "90");
        assert!(desc.safe);
    }

    #[test]
    fn open_rejects_disallowed_format_change() {
        let fmt = sample_format(VideoOrientation::NORMAL);
        let cfg = FilterConfig::with_type("90");
        let err = TransformFilter::open(fmt, false, &cfg).unwrap_err();
        assert_eq!(
            err,
            VlcError::InvalidArg("Format change is not allowed".to_owned())
        );
    }

    #[test]
    fn open_falls_back_to_90_and_preserves_dimensions() {
        let fmt = sample_format(VideoOrientation::TopLeft);
        let cfg = FilterConfig::with_type("bogus");
        let filter = TransformFilter::open(fmt, true, &cfg).unwrap();

        assert_eq!(filter.mode_name, "90");
        assert_eq!(filter.operation, VideoTransform::R90);
        assert_eq!(
            filter.warning.as_deref(),
            Some("No valid transform mode provided, using '90'")
        );
        assert_eq!(filter.fmt_out.width, 1920);
        assert_eq!(filter.fmt_out.height, 1080);
        assert_eq!(filter.fmt_out.visible_width, 1920);
        assert_eq!(filter.fmt_out.visible_height, 1080);
        assert_eq!(filter.fmt_out.orientation, VideoOrientation::RightTop);
    }

    #[test]
    fn open_computes_expected_output_orientations() {
        let cases = [
            ("90", VideoOrientation::TopLeft, VideoOrientation::RightTop),
            ("180", VideoOrientation::TopLeft, VideoOrientation::BottomRight),
            ("270", VideoOrientation::TopLeft, VideoOrientation::LeftBottom),
            ("hflip", VideoOrientation::TopLeft, VideoOrientation::TopRight),
            ("vflip", VideoOrientation::TopLeft, VideoOrientation::BottomLeft),
            ("transpose", VideoOrientation::TopLeft, VideoOrientation::LeftTop),
            (
                "antitranspose",
                VideoOrientation::TopLeft,
                VideoOrientation::RightBottom,
            ),
            ("90", VideoOrientation::RightTop, VideoOrientation::BottomRight),
            ("270", VideoOrientation::RightTop, VideoOrientation::TopLeft),
        ];

        for (mode, src_orient, expected_orient) in cases {
            let fmt = sample_format(src_orient);
            let cfg = FilterConfig::with_type(mode);
            let filter = TransformFilter::open(fmt, true, &cfg).unwrap();
            assert_eq!(filter.warning, None, "unexpected warning for {mode}");
            assert_eq!(
                filter.fmt_out.orientation, expected_orient,
                "mode={mode}, src={src_orient:?}"
            );
        }
    }

    #[test]
    fn filter_video_is_passthrough() {
        let fmt = sample_format(VideoOrientation::TopLeft);
        let cfg = FilterConfig::with_type("180");
        let filter = TransformFilter::open(fmt, true, &cfg).unwrap();

        let mut frame = VlcFrame::new(vec![1, 2, 3, 4]);
        frame.pts = 42;
        let out = filter.filter_video(frame.clone());
        assert_eq!(out, frame);
    }
}
