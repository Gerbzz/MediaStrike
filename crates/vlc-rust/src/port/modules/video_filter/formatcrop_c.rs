//! Pure-Rust port of `videolan/vlc` `modules/video_filter/formatcrop.c`.
//!
//! Upstream provenance:
//! - Source: `modules/video_filter/formatcrop.c`
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This filter crops input pictures by adjusting the video format offsets and
//! visible dimensions without copying pixel data (contrary to `croppadd`).

use std::collections::HashMap;

use crate::prelude::*;

/// Configuration option prefix (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "formatcrop-";

/// Module shortname.
pub const MODULE_SHORTNAME: &str = "formatcrop";

/// Module human-readable description.
pub const MODULE_DESCRIPTION: &str = "Video cropping filter";

/// Supported filter configuration option names (`filter_options`).
pub const FILTER_OPTIONS: [&str; 4] = ["top", "bottom", "left", "right"];

pub const CROPTOP_TEXT: &str = "Pixels to crop from top";
pub const CROPTOP_LONGTEXT: &str = "Number of pixels to crop from the top of the image.";

pub const CROPBOTTOM_TEXT: &str = "Pixels to crop from bottom";
pub const CROPBOTTOM_LONGTEXT: &str = "Number of pixels to crop from the bottom of the image.";

pub const CROPLEFT_TEXT: &str = "Pixels to crop from left";
pub const CROPLEFT_LONGTEXT: &str = "Number of pixels to crop from the left of the image.";

pub const CROPRIGHT_TEXT: &str = "Pixels to crop from right";
pub const CROPRIGHT_LONGTEXT: &str = "Number of pixels to crop from the right of the image.";

/// Maximum allowed integer value for crop options (`INT_MAX` in upstream `add_integer_with_range`).
pub const CROP_MAX: u32 = i32::MAX as u32;

/// Crop edge indices matching `IDX_TOP`, `IDX_LEFT`, `IDX_BOTTOM`, `IDX_RIGHT`.
pub const IDX_TOP: usize = 0;
pub const IDX_LEFT: usize = 1;
pub const IDX_BOTTOM: usize = 2;
pub const IDX_RIGHT: usize = 3;

/// Video picture orientation (`video_orientation_t` in `vlc_es.h`).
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
    /// Aliases matching upstream `ORIENT_*` definitions.
    pub const NORMAL: Self = Self::TopLeft;
    pub const HFLIPPED: Self = Self::TopRight;
    pub const VFLIPPED: Self = Self::BottomLeft;
    pub const ROTATED_180: Self = Self::BottomRight;
    pub const TRANSPOSED: Self = Self::LeftTop;
    pub const ROTATED_270: Self = Self::LeftBottom;
    pub const ROTATED_90: Self = Self::RightTop;
    pub const ANTI_TRANSPOSED: Self = Self::RightBottom;

    /// Converts an EXIF orientation value (1..=8) to `VideoOrientation`, if valid.
    pub const fn from_exif(exif: u8) -> Option<Self> {
        match exif {
            1 => Some(Self::TopLeft),
            2 => Some(Self::TopRight),
            3 => Some(Self::BottomRight),
            4 => Some(Self::BottomLeft),
            5 => Some(Self::LeftTop),
            6 => Some(Self::RightTop),
            7 => Some(Self::RightBottom),
            8 => Some(Self::LeftBottom),
            _ => None,
        }
    }

    /// Returns whether the orientation swaps horizontal and vertical dimensions (`ORIENT_IS_SWAP`).
    pub const fn is_swap(self) -> bool {
        ((self as u8) & 4) != 0
    }
}

/// Orientation crop-index transform (`struct transform`).
///
/// `idx_bottom` is `idx_top ^ 2`, and `idx_right` is `idx_left ^ 2`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Transform {
    pub idx_top: usize,
    pub idx_left: usize,
}

impl Transform {
    /// Index of the bottom crop edge (`idx_top ^ 2`).
    pub const fn idx_bottom(self) -> usize {
        self.idx_top ^ 2
    }

    /// Index of the right crop edge (`idx_left ^ 2`).
    pub const fn idx_right(self) -> usize {
        self.idx_left ^ 2
    }
}

/// Mapping from `VideoOrientation` to physical crop edge indices (`transforms[8]`).
pub const TRANSFORMS: [Transform; 8] = [
    Transform { idx_top: IDX_TOP, idx_left: IDX_LEFT },       // TopLeft
    Transform { idx_top: IDX_TOP, idx_left: IDX_RIGHT },      // TopRight
    Transform { idx_top: IDX_BOTTOM, idx_left: IDX_LEFT },    // BottomLeft
    Transform { idx_top: IDX_BOTTOM, idx_left: IDX_RIGHT },   // BottomRight
    Transform { idx_top: IDX_LEFT, idx_left: IDX_TOP },       // LeftTop
    Transform { idx_top: IDX_LEFT, idx_left: IDX_BOTTOM },    // LeftBottom
    Transform { idx_top: IDX_RIGHT, idx_left: IDX_TOP },      // RightTop
    Transform { idx_top: IDX_RIGHT, idx_left: IDX_BOTTOM },   // RightBottom
];

/// User-configured crop amounts in picture coordinates (`top`, `bottom`, `left`, `right`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct FormatCropConfig {
    pub top: u32,
    pub bottom: u32,
    pub left: u32,
    pub right: u32,
}

impl FormatCropConfig {
    /// Creates a new crop configuration.
    pub const fn new(top: u32, bottom: u32, left: u32, right: u32) -> Self {
        Self { top, bottom, left, right }
    }

    /// Parses crop options from a `HashMap` using either `formatcrop-<name>` or `<name>` keys.
    ///
    /// Integer values are clamped to `[0, CROP_MAX]` matching `add_integer_with_range(..., 0, 0, INT_MAX, ...)`.
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> VlcResult<Self> {
        Ok(Self {
            top: read_crop_var(vars, "top")?,
            bottom: read_crop_var(vars, "bottom")?,
            left: read_crop_var(vars, "left")?,
            right: read_crop_var(vars, "right")?,
        })
    }

    /// Transforms picture-space crop values into physical-space crop values for `orientation`.
    pub const fn to_physical(self, orientation: VideoOrientation) -> PhysicalCrop {
        // In the same order as IDX_ constants values: [top, left, bottom, right].
        let crop = [self.top, self.left, self.bottom, self.right];
        let tx = TRANSFORMS[orientation as usize];
        PhysicalCrop {
            top: crop[tx.idx_top],
            left: crop[tx.idx_left],
            bottom: crop[tx.idx_bottom()],
            right: crop[tx.idx_right()],
        }
    }
}

fn read_crop_var(vars: &HashMap<String, VlcValue>, name: &str) -> VlcResult<u32> {
    let prefixed = format!("{CFG_PREFIX}{name}");
    let val = vars.get(&prefixed).or_else(|| vars.get(name));
    let Some(val) = val else {
        return Ok(0);
    };
    match val {
        VlcValue::Int(v) => Ok((*v).clamp(0, i32::MAX as i64) as u32),
        VlcValue::String(s) => {
            let parsed: i64 = s.trim().parse().map_err(|_| {
                VlcError::BadVar
            })?;
            Ok(parsed.clamp(0, i32::MAX as i64) as u32)
        }
        _ => Err(VlcError::BadVar),
    }
}

/// Crop amounts transformed into physical picture buffer coordinates.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PhysicalCrop {
    pub top: u32,
    pub left: u32,
    pub bottom: u32,
    pub right: u32,
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub orientation: VideoOrientation,
    pub sar: VlcRational,
}

impl VideoFormat {
    /// Constructs a video format where the entire width/height is initially visible.
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            i_width: width,
            i_height: height,
            i_x_offset: 0,
            i_y_offset: 0,
            i_visible_width: width,
            i_visible_height: height,
            orientation: VideoOrientation::TopLeft,
            sar: VlcRational::new(1, 1),
        }
    }
}

/// Video picture (`picture_t`) combining format, frame payload/timestamps, and metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub frame: VlcFrame,
    pub meta: VlcMeta,
}

impl Picture {
    /// Creates a picture with the given `format` and raw frame buffer.
    pub fn new(format: VideoFormat, frame: VlcFrame) -> Self {
        Self {
            format,
            frame,
            meta: VlcMeta::new(),
        }
    }

    /// Creates a picture with empty/default frame data and `VLC_TICK_INVALID` timestamps.
    pub fn from_format(format: VideoFormat) -> Self {
        Self {
            format,
            frame: VlcFrame {
                data: Vec::new(),
                pts: VLC_TICK_INVALID,
                dts: VLC_TICK_INVALID,
                length: 0,
                flags: 0,
                nb_samples: 0,
            },
            meta: VlcMeta::new(),
        }
    }

    /// Clones the picture and copies properties (`picture_Clone` + `picture_CopyProperties`).
    pub fn clone_with_properties(&self) -> Self {
        let mut out = Self {
            format: self.format.clone(),
            frame: self.frame.clone(),
            meta: self.meta.clone(),
        };
        out.copy_properties(self);
        out
    }

    /// Copies picture timing and metadata properties from `src` (`picture_CopyProperties`).
    pub fn copy_properties(&mut self, src: &Self) {
        self.frame.pts = src.frame.pts;
        self.frame.dts = src.frame.dts;
        self.frame.length = src.frame.length;
        self.frame.flags = src.frame.flags;
        self.meta = src.meta.clone();
    }

    /// Returns the presentation timestamp (`pts`).
    pub const fn pts(&self) -> VlcTick {
        self.frame.pts
    }
}

/// Stateful `formatcrop` video filter instance (`filter_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FormatCropFilter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
}

impl FormatCropFilter {
    /// Initializes the filter (`Open(filter_t *filter)`), validating crop bounds against
    /// `fmt_in.i_visible_width` / `fmt_in.i_visible_height` and computing `fmt_out`.
    pub fn open(fmt_in: VideoFormat, cfg: &FormatCropConfig) -> VlcResult<Self> {
        let phys = cfg.to_physical(fmt_in.orientation);

        let vert_crop = (phys.top as u64).saturating_add(phys.bottom as u64);
        if vert_crop >= fmt_in.i_visible_height as u64 {
            return Err(VlcError::Generic(format!(
                "Vertical crop (top={}, bottom={}) greater than the picture height ({})",
                phys.top, phys.bottom, fmt_in.i_visible_height
            )));
        }

        let horiz_crop = (phys.left as u64).saturating_add(phys.right as u64);
        if horiz_crop >= fmt_in.i_visible_width as u64 {
            return Err(VlcError::Generic(format!(
                "Horizontal crop (left={}, right={}) greater than the picture width ({})",
                phys.left, phys.right, fmt_in.i_visible_width
            )));
        }

        let new_x_offset = fmt_in
            .i_x_offset
            .checked_add(phys.left)
            .ok_or_else(|| VlcError::InvalidArg("i_x_offset overflow".to_string()))?;
        let new_y_offset = fmt_in
            .i_y_offset
            .checked_add(phys.top)
            .ok_or_else(|| VlcError::InvalidArg("i_y_offset overflow".to_string()))?;

        let mut fmt_out = fmt_in.clone();
        fmt_out.i_width = fmt_in.i_width;
        fmt_out.i_height = fmt_in.i_height;
        fmt_out.i_x_offset = new_x_offset;
        fmt_out.i_y_offset = new_y_offset;
        fmt_out.i_visible_width = fmt_in.i_visible_width - phys.left - phys.right;
        fmt_out.i_visible_height = fmt_in.i_visible_height - phys.top - phys.bottom;

        Ok(Self { fmt_in, fmt_out })
    }

    /// Applies the format-only crop to a picture (`Filter(filter_t *filter, picture_t *pic)`).
    ///
    /// Consumes the input picture (mirroring `picture_Release(pic)`), clones it with properties,
    /// and updates its format offsets and visible dimensions from `self.fmt_out`.
    pub fn filter(&self, pic: Option<Picture>) -> Option<Picture> {
        let pic = pic?;
        let mut out = pic.clone_with_properties();
        drop(pic);
        self.apply_format(&mut out.format);
        Some(out)
    }

    /// Updates a `VideoFormat` in place with the cropped offsets and visible dimensions.
    pub fn apply_format(&self, fmt: &mut VideoFormat) {
        fmt.i_x_offset = self.fmt_out.i_x_offset;
        fmt.i_y_offset = self.fmt_out.i_y_offset;
        fmt.i_visible_width = self.fmt_out.i_visible_width;
        fmt.i_visible_height = self.fmt_out.i_visible_height;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_orientation_crop_adjusts_offsets_and_visible_dims_without_copy() {
        let mut fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"I420"), 1920, 1080);
        fmt.i_x_offset = 10;
        fmt.i_y_offset = 20;
        fmt.i_visible_width = 1900;
        fmt.i_visible_height = 1040;

        let cfg = FormatCropConfig::new(40, 60, 100, 200);
        let filter = FormatCropFilter::open(fmt.clone(), &cfg).expect("valid crop");

        assert_eq!(filter.fmt_out.i_width, 1920);
        assert_eq!(filter.fmt_out.i_height, 1080);
        assert_eq!(filter.fmt_out.i_x_offset, 110);
        assert_eq!(filter.fmt_out.i_y_offset, 60);
        assert_eq!(filter.fmt_out.i_visible_width, 1600);
        assert_eq!(filter.fmt_out.i_visible_height, 940);

        let mut frame = VlcFrame::new(vec![0xAA; 16]);
        frame.pts = vlc_tick_from_ms(250);
        let mut pic = Picture::new(fmt, frame);
        pic.meta.set("title", "test");

        let out = filter.filter(Some(pic)).expect("output picture");
        assert_eq!(out.format.i_x_offset, 110);
        assert_eq!(out.format.i_y_offset, 60);
        assert_eq!(out.format.i_visible_width, 1600);
        assert_eq!(out.format.i_visible_height, 940);
        assert_eq!(out.pts(), vlc_tick_from_ms(250));
        assert_eq!(out.meta.get("title"), Some("test"));
        assert_eq!(out.frame.data, vec![0xAA; 16]);
        assert!(filter.filter(None).is_none());
    }

    #[test]
    fn orientation_transforms_map_picture_crop_to_physical_crop() {
        let cfg = FormatCropConfig::new(10, 20, 30, 40);

        // 180 deg rotation swaps top<->bottom and left<->right
        let r180 = cfg.to_physical(VideoOrientation::ROTATED_180);
        assert_eq!(r180, PhysicalCrop { top: 20, left: 40, bottom: 10, right: 30 });

        // 90 deg clockwise: idx_top = RIGHT (40), idx_left = TOP (10),
        // idx_bottom = LEFT (30), idx_right = BOTTOM (20)
        let r90 = cfg.to_physical(VideoOrientation::ROTATED_90);
        assert_eq!(r90, PhysicalCrop { top: 40, left: 10, bottom: 30, right: 20 });

        // 270 deg (LeftBottom): idx_top = LEFT (30), idx_left = BOTTOM (20),
        // idx_bottom = RIGHT (40), idx_right = TOP (10)
        let mut fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"NV12"), 100, 200);
        fmt.orientation = VideoOrientation::ROTATED_270;
        let filter = FormatCropFilter::open(fmt, &cfg).expect("valid rotated crop");
        assert_eq!(filter.fmt_out.i_x_offset, 20);
        assert_eq!(filter.fmt_out.i_y_offset, 30);
        assert_eq!(filter.fmt_out.i_visible_width, 100 - 20 - 10);
        assert_eq!(filter.fmt_out.i_visible_height, 200 - 30 - 40);
    }

    #[test]
    fn rejects_excessive_vertical_or_horizontal_crop_including_u32_overflow() {
        let fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"I420"), 640, 480);

        // Exact boundary (crop_top + crop_bottom == i_visible_height) must fail (>=).
        let exact_vert = FormatCropConfig::new(240, 240, 0, 0);
        assert!(matches!(FormatCropFilter::open(fmt.clone(), &exact_vert), Err(VlcError::Generic(_))));

        // u32 wrap-around must not bypass the check.
        let wrap_horiz = FormatCropConfig::new(0, 0, u32::MAX, 1);
        assert!(matches!(FormatCropFilter::open(fmt, &wrap_horiz), Err(VlcError::Generic(_))));
    }

    #[test]
    fn parses_vars_with_prefix_and_clamps_range() {
        let mut vars = HashMap::new();
        vars.insert("formatcrop-top".to_string(), VlcValue::Int(12));
        vars.insert("formatcrop-bottom".to_string(), VlcValue::Int(-5));
        vars.insert("left".to_string(), VlcValue::Int(i64::from(i32::MAX) + 99));
        vars.insert("formatcrop-right".to_string(), VlcValue::String("8".to_string()));

        let cfg = FormatCropConfig::from_vars(&vars).expect("valid vars");
        assert_eq!(cfg, FormatCropConfig::new(12, 0, CROP_MAX, 8));
    }
}
