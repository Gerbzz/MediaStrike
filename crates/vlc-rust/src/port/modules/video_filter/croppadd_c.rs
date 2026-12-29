//! Pure-Rust port of `videolan/vlc` `modules/video_filter/croppadd.c`.
//!
//! Original C header & provenance:
//! - File: `modules/video_filter/croppadd.c`: Crop/Padd image filter
//! - Copyright (C) 2008 VLC authors and VideoLAN
//! - Authors: Antoine Cellerier `<dionoea @t videolan dot org>`
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;

use crate::prelude::*;

/// Configuration prefix used by VLC options for this filter (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "croppadd-";

/// Module short name (`set_shortname`).
pub const MODULE_SHORTNAME: &str = "Croppadd";

/// Module description (`set_description`).
pub const MODULE_DESCRIPTION: &str = "Video cropping filter";

pub const CROPTOP_TEXT: &str = "Pixels to crop from top";
pub const CROPTOP_LONGTEXT: &str = "Number of pixels to crop from the top of the image.";
pub const CROPBOTTOM_TEXT: &str = "Pixels to crop from bottom";
pub const CROPBOTTOM_LONGTEXT: &str = "Number of pixels to crop from the bottom of the image.";
pub const CROPLEFT_TEXT: &str = "Pixels to crop from left";
pub const CROPLEFT_LONGTEXT: &str = "Number of pixels to crop from the left of the image.";
pub const CROPRIGHT_TEXT: &str = "Pixels to crop from right";
pub const CROPRIGHT_LONGTEXT: &str = "Number of pixels to crop from the right of the image.";

pub const PADDTOP_TEXT: &str = "Pixels to padd to top";
pub const PADDTOP_LONGTEXT: &str = "Number of pixels to padd to the top of the image after cropping.";
pub const PADDBOTTOM_TEXT: &str = "Pixels to padd to bottom";
pub const PADDBOTTOM_LONGTEXT: &str =
    "Number of pixels to padd to the bottom of the image after cropping.";
pub const PADDLEFT_TEXT: &str = "Pixels to padd to left";
pub const PADDLEFT_LONGTEXT: &str = "Number of pixels to padd to the left of the image after cropping.";
pub const PADDRIGHT_TEXT: &str = "Pixels to padd to right";
pub const PADDRIGHT_LONGTEXT: &str =
    "Number of pixels to padd to the right of the image after cropping.";

/// Filter option names (`ppsz_filter_options`).
pub const FILTER_OPTIONS: [&str; 8] = [
    "croptop",
    "cropbottom",
    "cropleft",
    "cropright",
    "paddtop",
    "paddbottom",
    "paddleft",
    "paddright",
];

/// Default padding byte value per plane index (`p_padd_color` in `Filter`).
/// Plane 0 (Y/RGB): 0x00, Plane 1 (U): 0x80, Plane 2 (V): 0x80, Plane 3 (A): 0xff.
pub const PADD_COLOR: [u8; 4] = [0x00, 0x80, 0x80, 0xff];

const IDX_TOP: usize = 0;
const IDX_LEFT: usize = 1;
const IDX_BOTTOM: usize = 2;
const IDX_RIGHT: usize = 3;

/// Video frame orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VideoOrientation {
    #[default]
    TopLeft = 0,
    TopRight = 1,
    BottomLeft = 2,
    BottomRight = 3,
    LeftTop = 4,
    LeftBottom = 5,
    RightTop = 6,
    RightBottom = 7,
}

impl VideoOrientation {
    /// Convert a raw numeric orientation value (`0..=7`) into `VideoOrientation`.
    pub const fn from_raw(raw: u8) -> Option<Self> {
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

/// Orientation transform entry (`struct transform`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct Transform {
    idx_top: usize,
    idx_left: usize,
    // idx_bottom is idx_top ^ 2
    // idx_right is idx_left ^ 2
}

const TRANSFORMS: [Transform; 8] = [
    // ORIENT_TOP_LEFT
    Transform {
        idx_top: IDX_TOP,
        idx_left: IDX_LEFT,
    },
    // ORIENT_TOP_RIGHT
    Transform {
        idx_top: IDX_TOP,
        idx_left: IDX_RIGHT,
    },
    // ORIENT_BOTTOM_LEFT
    Transform {
        idx_top: IDX_BOTTOM,
        idx_left: IDX_LEFT,
    },
    // ORIENT_BOTTOM_RIGHT
    Transform {
        idx_top: IDX_BOTTOM,
        idx_left: IDX_RIGHT,
    },
    // ORIENT_LEFT_TOP
    Transform {
        idx_top: IDX_LEFT,
        idx_left: IDX_TOP,
    },
    // ORIENT_LEFT_BOTTOM
    Transform {
        idx_top: IDX_LEFT,
        idx_left: IDX_BOTTOM,
    },
    // ORIENT_RIGHT_TOP
    Transform {
        idx_top: IDX_RIGHT,
        idx_left: IDX_TOP,
    },
    // ORIENT_RIGHT_BOTTOM
    Transform {
        idx_top: IDX_RIGHT,
        idx_left: IDX_BOTTOM,
    },
];

/// Minimal chroma descriptor mirroring `vlc_chroma_description_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaDescription {
    pub fcc: VlcFourcc,
    pub plane_count: usize,
}

/// Look up chroma plane count (`vlc_fourcc_GetChromaDescription`).
pub const fn get_chroma_description(chroma: VlcFourcc) -> Option<ChromaDescription> {
    let bytes = chroma.to_bytes();
    let plane_count = match &bytes {
        // 4-plane YUV+A / planar RGBA
        b"YUVA" | b"I40A" | b"I42A" | b"I44A" | b"GBRA" => 4,
        // 3-plane planar YUV / planar RGB
        b"I420" | b"YV12" | b"J420" | b"I422" | b"J422" | b"I444" | b"J444" | b"I410" | b"I411"
        | b"I440" | b"GBR8" => 3,
        // 2-plane semi-planar YUV
        b"NV12" | b"NV21" | b"NV16" | b"NV61" | b"NV24" | b"NV42" | b"P010" | b"P016" => 2,
        // 1-plane packed YUV / RGB / grayscale
        b"YUY2" | b"UYVY" | b"YVYU" | b"VYUY" | b"RV15" | b"RV16" | b"RV24" | b"RV32"
        | b"RGB2" | b"RGBA" | b"BGRA" | b"ARGB" | b"ABGR" | b"GREY" | b"Y800" => 1,
        // 0-plane opaque / hardware-backed chromas
        b"VDPA" | b"VAOP" | b"DXA9" | b"D311" | b"CVPX" | b"MMAL" | b"ANOP" => 0,
        _ => return None,
    };
    Some(ChromaDescription {
        fcc: chroma,
        plane_count,
    })
}

/// Video format subset used by `croppadd` (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: usize,
    pub height: usize,
    pub visible_width: usize,
    pub visible_height: usize,
    pub orientation: VideoOrientation,
}

impl VideoFormat {
    /// Mirrors `video_format_IsSameChroma`.
    pub fn is_same_chroma(&self, other: &Self) -> bool {
        self.chroma == other.chroma
    }
}

/// Single image plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
    pub pixel_pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

impl Plane {
    /// Allocate a zero-initialized plane with `pitch = visible_pitch` and `lines = visible_lines`.
    pub fn new(visible_lines: usize, visible_pitch: usize, pixel_pitch: usize) -> Self {
        Self {
            pixels: vec![0u8; visible_lines.saturating_mul(visible_pitch)],
            lines: visible_lines,
            pitch: visible_pitch,
            pixel_pitch,
            visible_lines,
            visible_pitch,
        }
    }
}

/// Video picture composed of one or more planes (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
}

/// Raw integer options for `croppadd` (`filter_sys_t` before orientation remapping).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct CropPaddOptions {
    pub croptop: usize,
    pub cropbottom: usize,
    pub cropleft: usize,
    pub cropright: usize,
    pub paddtop: usize,
    pub paddbottom: usize,
    pub paddleft: usize,
    pub paddright: usize,
}

impl CropPaddOptions {
    /// Parse options from a `config_ChainParse`-style key-value map (`"croppadd-*"` or unprefixed).
    /// Returns parsed options alongside any odd-value recommendation warnings.
    pub fn from_config_map(cfg: &HashMap<String, VlcValue>) -> VlcResult<(Self, Vec<String>)> {
        let mut opts = Self::default();
        let mut warnings = Vec::new();

        for &name in &FILTER_OPTIONS {
            let prefixed = format!("{CFG_PREFIX}{name}");
            let raw = cfg.get(&prefixed).or_else(|| cfg.get(name));
            let val = match raw {
                Some(VlcValue::Int(v)) => {
                    if *v < 0 || *v > i32::MAX as i64 {
                        return Err(VlcError::InvalidArg(format!(
                            "option '{prefixed}' out of range [0, {}]: {v}",
                            i32::MAX
                        )));
                    }
                    *v as usize
                }
                Some(_) => {
                    return Err(VlcError::BadVar);
                }
                None => 0,
            };

            if (val & 1) != 0 {
                warnings.push(format!("Using even values for `{name}' is recommended"));
            }

            match name {
                "croptop" => opts.croptop = val,
                "cropbottom" => opts.cropbottom = val,
                "cropleft" => opts.cropleft = val,
                "cropright" => opts.cropright = val,
                "paddtop" => opts.paddtop = val,
                "paddbottom" => opts.paddbottom = val,
                "paddleft" => opts.paddleft = val,
                "paddright" => opts.paddright = val,
                _ => {}
            }
        }

        Ok((opts, warnings))
    }

    /// Collect odd-value warnings for programmatically constructed options.
    pub fn odd_value_warnings(&self) -> Vec<String> {
        let entries = [
            ("croptop", self.croptop),
            ("cropbottom", self.cropbottom),
            ("cropleft", self.cropleft),
            ("cropright", self.cropright),
            ("paddtop", self.paddtop),
            ("paddbottom", self.paddbottom),
            ("paddleft", self.paddleft),
            ("paddright", self.paddright),
        ];
        entries
            .into_iter()
            .filter(|&(_, v)| (v & 1) != 0)
            .map(|(name, _)| format!("Using even values for `{name}' is recommended"))
            .collect()
    }
}

/// Orientation-resolved filter state (`filter_sys_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct FilterSys {
    pub croptop: usize,
    pub cropbottom: usize,
    pub cropleft: usize,
    pub cropright: usize,
    pub paddtop: usize,
    pub paddbottom: usize,
    pub paddleft: usize,
    pub paddright: usize,
}

impl FilterSys {
    /// Remap options according to `orientation` using the VLC `transforms[8]` table.
    pub fn from_options(opts: CropPaddOptions, orientation: VideoOrientation) -> Self {
        let tx = TRANSFORMS[orientation as usize];
        let crop = [opts.croptop, opts.cropleft, opts.cropbottom, opts.cropright];
        let padd = [opts.paddtop, opts.paddleft, opts.paddbottom, opts.paddright];

        Self {
            croptop: crop[tx.idx_top],
            cropleft: crop[tx.idx_left],
            cropbottom: crop[tx.idx_top ^ 2],
            cropright: crop[tx.idx_left ^ 2],
            paddtop: padd[tx.idx_top],
            paddleft: padd[tx.idx_left],
            paddbottom: padd[tx.idx_top ^ 2],
            paddright: padd[tx.idx_left ^ 2],
        }
    }
}

/// Opened `croppadd` video filter instance (`filter_t` + `filter_sys_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CropPaddFilter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub sys: FilterSys,
    pub warnings: Vec<String>,
    pub debug_messages: Vec<String>,
}

impl CropPaddFilter {
    /// Open and validate the filter (`OpenFilter`).
    pub fn open(
        fmt_in: VideoFormat,
        mut fmt_out: VideoFormat,
        allow_fmt_out_change: bool,
        options: CropPaddOptions,
    ) -> VlcResult<Self> {
        if !allow_fmt_out_change {
            return Err(VlcError::Generic(
                "Picture format change isn't allowed".to_string(),
            ));
        }

        if !fmt_in.is_same_chroma(&fmt_out) {
            return Err(VlcError::Generic(
                "Input and output chromas don't match".to_string(),
            ));
        }

        let chroma_desc = get_chroma_description(fmt_in.chroma).ok_or_else(|| {
            VlcError::Unsupported(format!("Unsupported input chroma {}", fmt_in.chroma))
        })?;

        if chroma_desc.plane_count == 0 {
            return Err(VlcError::Unsupported(format!(
                "Unsupported input chroma {}",
                chroma_desc.fcc
            )));
        }

        let warnings = options.odd_value_warnings();
        let sys = FilterSys::from_options(options, fmt_in.orientation);

        let cropped_h = fmt_in
            .visible_height
            .checked_sub(sys.croptop)
            .and_then(|h| h.checked_sub(sys.cropbottom))
            .ok_or_else(|| {
                VlcError::InvalidArg(format!(
                    "vertical crop ({} + {}) exceeds visible height ({})",
                    sys.croptop, sys.cropbottom, fmt_in.visible_height
                ))
            })?;

        let cropped_w = fmt_in
            .visible_width
            .checked_sub(sys.cropleft)
            .and_then(|w| w.checked_sub(sys.cropright))
            .ok_or_else(|| {
                VlcError::InvalidArg(format!(
                    "horizontal crop ({} + {}) exceeds visible width ({})",
                    sys.cropleft, sys.cropright, fmt_in.visible_width
                ))
            })?;

        let out_h = cropped_h
            .checked_add(sys.paddtop)
            .and_then(|h| h.checked_add(sys.paddbottom))
            .ok_or_else(|| VlcError::InvalidArg("output height overflow".to_string()))?;

        let out_w = cropped_w
            .checked_add(sys.paddleft)
            .and_then(|w| w.checked_add(sys.paddright))
            .ok_or_else(|| VlcError::InvalidArg("output width overflow".to_string()))?;

        fmt_out.height = out_h;
        fmt_out.visible_height = out_h;
        fmt_out.width = out_w;
        fmt_out.visible_width = out_w;

        let debug_messages = vec![
            format!(
                "Crop: Top: {}, Bottom: {}, Left: {}, Right: {}",
                sys.croptop, sys.cropbottom, sys.cropleft, sys.cropright
            ),
            format!(
                "Padd: Top: {}, Bottom: {}, Left: {}, Right: {}",
                sys.paddtop, sys.paddbottom, sys.paddleft, sys.paddright
            ),
            format!(
                "{}x{} -> {}x{}",
                fmt_in.width, fmt_in.height, fmt_out.width, fmt_out.height
            ),
        ];

        Ok(Self {
            fmt_in,
            fmt_out,
            sys,
            warnings,
            debug_messages,
        })
    }

    /// Open using a `config_ChainParse`-style key-value map (`"croppadd-*"`).
    pub fn open_with_config(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        allow_fmt_out_change: bool,
        cfg: &HashMap<String, VlcValue>,
    ) -> VlcResult<Self> {
        let (options, _) = CropPaddOptions::from_config_map(cfg)?;
        Self::open(fmt_in, fmt_out, allow_fmt_out_change, options)
    }

    /// Allocate a matching output `Picture` for `input` using `self.fmt_out`.
    pub fn allocate_output_picture(&self, input: &Picture) -> VlcResult<Picture> {
        if input.planes.is_empty() {
            return Err(VlcError::InvalidArg("input picture has no planes".to_string()));
        }
        if self.fmt_in.visible_width == 0 || self.fmt_in.visible_height == 0 {
            return Err(VlcError::InvalidArg(
                "input format visible dimensions must be non-zero".to_string(),
            ));
        }

        let mut out_planes = Vec::with_capacity(input.planes.len());
        for plane in &input.planes {
            let out_vis_pitch = (self.fmt_out.visible_width * plane.visible_pitch)
                / self.fmt_in.visible_width;
            let out_vis_lines = (self.fmt_out.visible_height * plane.visible_lines)
                / self.fmt_in.visible_height;
            out_planes.push(Plane::new(out_vis_lines, out_vis_pitch, plane.pixel_pitch));
        }

        Ok(Picture {
            format: self.fmt_out,
            planes: out_planes,
        })
    }

    /// Filter `input` into a newly allocated output picture (`VIDEO_FILTER_WRAPPER(Filter)`).
    pub fn filter(&self, input: &Picture) -> VlcResult<Picture> {
        let mut output = self.allocate_output_picture(input)?;
        self.filter_picture(input, &mut output)?;
        Ok(output)
    }

    /// Crop and pad `input` into `output` (`Filter`).
    pub fn filter_picture(&self, input: &Picture, output: &mut Picture) -> VlcResult<()> {
        if input.planes.is_empty() {
            return Err(VlcError::InvalidArg("input picture has no planes".to_string()));
        }
        if input.planes.len() != output.planes.len() {
            return Err(VlcError::InvalidArg(format!(
                "plane count mismatch: input {} vs output {}",
                input.planes.len(),
                output.planes.len()
            )));
        }

        let p0_in_vis_pitch = input.planes[0].visible_pitch;
        let p0_in_vis_lines = input.planes[0].visible_lines;
        let p0_out_vis_pitch = output.planes[0].visible_pitch;
        let p0_out_vis_lines = output.planes[0].visible_lines;

        if p0_in_vis_pitch == 0
            || p0_in_vis_lines == 0
            || p0_out_vis_pitch == 0
            || p0_out_vis_lines == 0
        {
            return Err(VlcError::InvalidArg(
                "plane 0 visible pitch and visible lines must be non-zero".to_string(),
            ));
        }

        let cropped_vis_w = self
            .fmt_in
            .visible_width
            .checked_sub(self.sys.cropleft)
            .and_then(|w| w.checked_sub(self.sys.cropright))
            .ok_or_else(|| VlcError::InvalidArg("horizontal crop exceeds width".to_string()))?;
        let cropped_vis_h = self
            .fmt_in
            .visible_height
            .checked_sub(self.sys.croptop)
            .and_then(|h| h.checked_sub(self.sys.cropbottom))
            .ok_or_else(|| VlcError::InvalidArg("vertical crop exceeds height".to_string()))?;

        for (i_plane, (plane, out_plane)) in
            input.planes.iter().zip(output.planes.iter_mut()).enumerate()
        {
            let pixel_pitch = plane.pixel_pitch;
            let padd_color = if i_plane > 3 {
                PADD_COLOR[0]
            } else {
                PADD_COLOR[i_plane]
            };

            let width = (cropped_vis_w * plane.visible_pitch) / p0_in_vis_pitch;
            let height = (cropped_vis_h * plane.visible_lines) / p0_in_vis_lines;
            let xcrop = (self.sys.cropleft * plane.visible_pitch) / p0_in_vis_pitch;
            let ycrop = (self.sys.croptop * plane.visible_lines) / p0_in_vis_lines;

            let outwidth =
                (self.fmt_out.visible_width * out_plane.visible_pitch) / p0_out_vis_pitch;
            let outheight =
                (self.fmt_out.visible_height * out_plane.visible_lines) / p0_out_vis_lines;
            let xpadd = (self.sys.paddleft * out_plane.visible_pitch) / p0_out_vis_pitch;
            let ypadd = (self.sys.paddtop * out_plane.visible_lines) / p0_out_vis_lines;

            let right_padd_pixels = outwidth
                .checked_sub(xpadd)
                .and_then(|w| w.checked_sub(width))
                .ok_or_else(|| {
                    VlcError::InvalidArg(format!(
                        "plane {i_plane}: output width {outwidth} smaller than xpadd {xpadd} + width {width}"
                    ))
                })?;
            let bottom_padd_lines = outheight
                .checked_sub(ypadd)
                .and_then(|h| h.checked_sub(height))
                .ok_or_else(|| {
                    VlcError::InvalidArg(format!(
                        "plane {i_plane}: output height {outheight} smaller than ypadd {ypadd} + height {height}"
                    ))
                })?;

            // Validate input buffer bounds before writing
            let needed_in = (ycrop + height)
                .checked_mul(plane.pitch)
                .ok_or_else(|| VlcError::InvalidArg("input plane size overflow".to_string()))?;
            if height > 0 && (xcrop + width) * pixel_pitch > plane.pitch {
                return Err(VlcError::InvalidArg(format!(
                    "plane {i_plane}: horizontal crop+copy exceeds input pitch"
                )));
            }
            if plane.pixels.len() < needed_in {
                return Err(VlcError::InvalidArg(format!(
                    "plane {i_plane}: input buffer too small ({} < {needed_in})",
                    plane.pixels.len()
                )));
            }

            // Validate output buffer bounds before writing
            let needed_out = outheight
                .checked_mul(out_plane.pitch)
                .ok_or_else(|| VlcError::InvalidArg("output plane size overflow".to_string()))?;
            if height > 0 && (xpadd + width + right_padd_pixels) * pixel_pitch > out_plane.pitch {
                return Err(VlcError::InvalidArg(format!(
                    "plane {i_plane}: output line exceeds output pitch"
                )));
            }
            if out_plane.pixels.len() < needed_out {
                return Err(VlcError::InvalidArg(format!(
                    "plane {i_plane}: output buffer too small ({} < {needed_out})",
                    out_plane.pixels.len()
                )));
            }

            // Padd on the top
            let top_bytes = ypadd * out_plane.pitch;
            out_plane.pixels[..top_bytes].fill(padd_color);

            let left_padd_bytes = xpadd * pixel_pitch;
            let copy_bytes = width * pixel_pitch;
            let right_padd_bytes = right_padd_pixels * pixel_pitch;
            let xcrop_bytes = xcrop * pixel_pitch;

            for line_idx in 0..height {
                let in_row = (ycrop + line_idx) * plane.pitch;
                let out_row = (ypadd + line_idx) * out_plane.pitch;

                // Padd on the left
                out_plane.pixels[out_row..out_row + left_padd_bytes].fill(padd_color);

                // Copy the image and crop on the left & right
                let src_start = in_row + xcrop_bytes;
                let dst_start = out_row + left_padd_bytes;
                out_plane.pixels[dst_start..dst_start + copy_bytes]
                    .copy_from_slice(&plane.pixels[src_start..src_start + copy_bytes]);

                // Padd on the right
                let right_start = dst_start + copy_bytes;
                out_plane.pixels[right_start..right_start + right_padd_bytes].fill(padd_color);
            }

            // Padd on the bottom
            let bottom_start = (ypadd + height) * out_plane.pitch;
            let bottom_bytes = bottom_padd_lines * out_plane.pitch;
            out_plane.pixels[bottom_start..bottom_start + bottom_bytes].fill(padd_color);
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn i420_fourcc() -> VlcFourcc {
        VlcFourcc::from_bytes(*b"I420")
    }

    fn rv32_fourcc() -> VlcFourcc {
        VlcFourcc::from_bytes(*b"RV32")
    }

    #[test]
    fn test_crop_and_pad_i420_planes() {
        let fmt_in = VideoFormat {
            chroma: i420_fourcc(),
            width: 4,
            height: 4,
            visible_width: 4,
            visible_height: 4,
            orientation: VideoOrientation::TopLeft,
        };
        let opts = CropPaddOptions {
            croptop: 2,
            cropbottom: 0,
            cropleft: 2,
            cropright: 0,
            paddtop: 2,
            paddbottom: 0,
            paddleft: 2,
            paddright: 0,
        };

        let filter = CropPaddFilter::open(fmt_in, fmt_in, true, opts).expect("open filter");
        assert_eq!(filter.fmt_out.width, 4);
        assert_eq!(filter.fmt_out.height, 4);
        assert!(filter.warnings.is_empty());

        let y_plane = Plane {
            pixels: vec![
                1, 2, 3, 4, //
                5, 6, 7, 8, //
                9, 10, 11, 12, //
                13, 14, 15, 16,
            ],
            lines: 4,
            pitch: 4,
            pixel_pitch: 1,
            visible_lines: 4,
            visible_pitch: 4,
        };
        let u_plane = Plane {
            pixels: vec![10, 20, 30, 40],
            lines: 2,
            pitch: 2,
            pixel_pitch: 1,
            visible_lines: 2,
            visible_pitch: 2,
        };
        let v_plane = Plane {
            pixels: vec![50, 60, 70, 80],
            lines: 2,
            pitch: 2,
            pixel_pitch: 1,
            visible_lines: 2,
            visible_pitch: 2,
        };

        let input = Picture {
            format: fmt_in,
            planes: vec![y_plane, u_plane, v_plane],
        };
        let output = filter.filter(&input).expect("filter i420");

        assert_eq!(
            output.planes[0].pixels,
            vec![
                0x00, 0x00, 0x00, 0x00, //
                0x00, 0x00, 0x00, 0x00, //
                0x00, 0x00, 11, 12, //
                0x00, 0x00, 15, 16,
            ]
        );
        assert_eq!(output.planes[1].pixels, vec![0x80, 0x80, 0x80, 40]);
        assert_eq!(output.planes[2].pixels, vec![0x80, 0x80, 0x80, 80]);
    }

    #[test]
    fn test_orientation_transforms() {
        let opts = CropPaddOptions {
            croptop: 10,
            cropleft: 20,
            cropbottom: 30,
            cropright: 40,
            paddtop: 2,
            paddleft: 4,
            paddbottom: 6,
            paddright: 8,
        };

        let br = FilterSys::from_options(opts, VideoOrientation::BottomRight);
        assert_eq!(
            br,
            FilterSys {
                croptop: 30,
                cropleft: 40,
                cropbottom: 10,
                cropright: 20,
                paddtop: 6,
                paddleft: 8,
                paddbottom: 2,
                paddright: 4,
            }
        );

        let lb = FilterSys::from_options(opts, VideoOrientation::LeftBottom);
        assert_eq!(
            lb,
            FilterSys {
                croptop: 20,
                cropleft: 30,
                cropbottom: 40,
                cropright: 10,
                paddtop: 4,
                paddleft: 6,
                paddbottom: 8,
                paddright: 2,
            }
        );
    }

    #[test]
    fn test_open_filter_validation_and_odd_warnings() {
        let fmt_in = VideoFormat {
            chroma: i420_fourcc(),
            width: 16,
            height: 16,
            visible_width: 16,
            visible_height: 16,
            orientation: VideoOrientation::TopLeft,
        };

        // Format change disallowed
        assert!(CropPaddFilter::open(fmt_in, fmt_in, false, CropPaddOptions::default()).is_err());

        // Chroma mismatch
        let fmt_other = VideoFormat {
            chroma: rv32_fourcc(),
            ..fmt_in
        };
        assert!(
            CropPaddFilter::open(fmt_in, fmt_other, true, CropPaddOptions::default()).is_err()
        );

        // 0-plane opaque chroma
        let fmt_opaque = VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"VDPA"),
            ..fmt_in
        };
        assert!(
            CropPaddFilter::open(fmt_opaque, fmt_opaque, true, CropPaddOptions::default()).is_err()
        );

        // Odd values produce warnings
        let mut cfg = HashMap::new();
        cfg.insert("croppadd-croptop".to_string(), VlcValue::Int(3));
        cfg.insert("croppadd-paddright".to_string(), VlcValue::Int(5));
        let filter = CropPaddFilter::open_with_config(fmt_in, fmt_in, true, &cfg)
            .expect("open with config");
        assert_eq!(filter.warnings.len(), 2);
        assert_eq!(filter.fmt_out.height, 13);
        assert_eq!(filter.fmt_out.width, 21);
    }

    #[test]
    fn test_packed_rgb_pixel_pitch_4() {
        let fmt_in = VideoFormat {
            chroma: rv32_fourcc(),
            width: 3,
            height: 2,
            visible_width: 3,
            visible_height: 2,
            orientation: VideoOrientation::TopLeft,
        };
        let opts = CropPaddOptions {
            cropleft: 1,
            cropright: 1,
            paddleft: 1,
            paddright: 1,
            ..CropPaddOptions::default()
        };
        let filter = CropPaddFilter::open(fmt_in, fmt_in, true, opts).expect("open rv32");
        assert_eq!(filter.fmt_out.width, 3);
        assert_eq!(filter.fmt_out.height, 2);

        let plane = Plane {
            pixels: vec![
                1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, // row 0 (3 pixels * 4 bytes)
                13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, // row 1
            ],
            lines: 2,
            pitch: 12,
            pixel_pitch: 4,
            visible_lines: 2,
            visible_pitch: 12,
        };
        let input = Picture {
            format: fmt_in,
            planes: vec![plane],
        };
        let output = filter.filter(&input).expect("filter rv32");
        assert_eq!(
            output.planes[0].pixels,
            vec![
                0, 0, 0, 0, 5, 6, 7, 8, 0, 0, 0, 0, //
                0, 0, 0, 0, 17, 18, 19, 20, 0, 0, 0, 0,
            ]
        );
    }
}
