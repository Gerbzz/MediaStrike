//! Pure-Rust port of `videolan/vlc` `modules/video_filter/ball.c`
//! ("Augmented reality ball video filter module").
//!
//! Original C copyright (C) 2000-2009 VLC authors and VideoLAN
//! Author: Adrien Maglo <magsoft@videolan.org>
//! Canny edge detection derived from `gradient.c` by Samuel Hocevar and
//! Antoine Cellerier.
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (`LGPL-2.1-or-later`).

use std::sync::Mutex;

use crate::prelude::*;

// ============================================================================
// FourCC constants (from vlc_fourcc.h)
// ============================================================================

/// Planar 4:2:0 YUV (`I420`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
/// Packed 4:2:2 UYVY (`UYVY`).
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
/// Packed 4:2:2 VYUY (`VYUY`).
pub const VLC_CODEC_VYUY: VlcFourcc = VlcFourcc::from_bytes(*b"VYUY");
/// Packed 4:2:2 YUY2 (`YUYV` in VLC).
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
/// Packed 4:2:2 YVYU (`YVYU`).
pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");
/// Packed 24-bit RGB (`RV24`).
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
/// 8-bit grayscale (`GREY`).
pub const VLC_CODEC_GREY: VlcFourcc = VlcFourcc::from_bytes(*b"GREY");

/// Plane index for luma in planar pictures (`Y_PLANE`).
pub const Y_PLANE: usize = 0;

// ============================================================================
// Module descriptor constants
// ============================================================================

pub const FILTER_PREFIX: &str = "ball-";

pub const BALL_COLOR_TEXT: &str = "Ball color";
pub const EDGE_VISIBLE_TEXT: &str = "Set edge visibility";
pub const BALL_SPEED_TEXT: &str = "Ball speed";
pub const BALL_SPEED_LONGTEXT: &str =
    "Set ball speed, the displacement value in number of pixels by frame.";
pub const BALL_SIZE_TEXT: &str = "Ball size";
pub const BALL_SIZE_LONGTEXT: &str =
    "Set ball size giving its radius in number of pixels";
pub const GRAD_THRESH_TEXT: &str = "Gradient threshold";
pub const GRAD_THRESH_LONGTEXT: &str =
    "Set gradient threshold for edge computation.";
pub const BALL_HELP: &str = "Augmented reality ball game";

pub const MODE_LIST: [&str; 4] = ["red", "green", "blue", "white"];
pub const MODE_LIST_TEXT: [&str; 4] = ["Red", "Green", "Blue", "White"];

pub const FILTER_OPTIONS: [&str; 5] = [
    "color",
    "speed",
    "size",
    "gradient-threshold",
    "edge-visible",
];

pub const DEFAULT_BALL_COLOR: BallColor = BallColor::Red;
pub const DEFAULT_BALL_SPEED: i32 = 4;
pub const MIN_BALL_SPEED: i32 = 1;
pub const MAX_BALL_SPEED: i32 = 15;

pub const DEFAULT_BALL_SIZE: i32 = 10;
pub const MIN_BALL_SIZE: i32 = 5;
pub const MAX_BALL_SIZE: i32 = 30;

pub const DEFAULT_GRAD_THRESH: i32 = 40;
pub const MIN_GRAD_THRESH: i32 = 1;
pub const MAX_GRAD_THRESH: i32 = 200;

pub const DEFAULT_EDGE_VISIBLE: bool = true;

pub const INITIAL_BALL_X: i32 = 100;
pub const INITIAL_BALL_Y: i32 = 100;
pub const INITIAL_VECT_X: f32 = 0.0;
pub const INITIAL_VECT_Y: f32 = -1.0;

// ============================================================================
// Color tables & enums
// ============================================================================

/// Selectable ball colors (`enum { RED, GREEN, BLUE, WHITE }`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum BallColor {
    #[default]
    Red = 0,
    Green = 1,
    Blue = 2,
    White = 3,
}

/// Three-channel pixel components for RGB or YUV drawing.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ColorComponents {
    pub comp1: u8,
    pub comp2: u8,
    pub comp3: u8,
}

/// `COLORS_RGB` palette table.
pub const COLORS_RGB: [ColorComponents; 4] = [
    ColorComponents { comp1: 255, comp2: 0, comp3: 0 },     // Red
    ColorComponents { comp1: 0, comp2: 255, comp3: 0 },     // Green
    ColorComponents { comp1: 0, comp2: 0, comp3: 255 },     // Blue
    ColorComponents { comp1: 255, comp2: 255, comp3: 255 }, // White
];

/// `COLORS_YUV` palette table.
pub const COLORS_YUV: [ColorComponents; 4] = [
    ColorComponents { comp1: 82, comp2: 240, comp3: 90 },   // Red
    ColorComponents { comp1: 145, comp2: 34, comp3: 54 },   // Green
    ColorComponents { comp1: 41, comp2: 146, comp3: 240 },  // Blue
    ColorComponents { comp1: 255, comp2: 128, comp3: 128 }, // White
];

/// Pixel drawing mode determined by the input chroma (`drawingPixelFunction`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DrawingMode {
    Rgb24,
    I420,
    PackedYuv422,
}

/// Packed YUV 4:2:2 byte offsets within a 4-byte macropixel / 2-byte pixel stride.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PackedYuvOffsets {
    pub y_offset: usize,
    pub u_offset: usize,
    pub v_offset: usize,
}

/// Port of `GetPackedYuvOffsets` from `filter_picture.h`.
pub fn get_packed_yuv_offsets(chroma: VlcFourcc) -> VlcResult<PackedYuvOffsets> {
    if chroma == VLC_CODEC_UYVY {
        Ok(PackedYuvOffsets {
            y_offset: 1,
            u_offset: 0,
            v_offset: 2,
        })
    } else if chroma == VLC_CODEC_VYUY {
        Ok(PackedYuvOffsets {
            y_offset: 1,
            u_offset: 2,
            v_offset: 0,
        })
    } else if chroma == VLC_CODEC_YUYV {
        Ok(PackedYuvOffsets {
            y_offset: 0,
            u_offset: 1,
            v_offset: 3,
        })
    } else if chroma == VLC_CODEC_YVYU {
        Ok(PackedYuvOffsets {
            y_offset: 0,
            u_offset: 3,
            v_offset: 1,
        })
    } else {
        Err(VlcError::Unsupported(format!(
            "unsupported packed YUV chroma: {chroma}"
        )))
    }
}

/// Returns true if `chroma` matches `CASE_PACKED_YUV_422` (`UYVY`, `YUYV`, `YVYU`).
pub fn is_packed_yuv_422(chroma: VlcFourcc) -> bool {
    chroma == VLC_CODEC_UYVY || chroma == VLC_CODEC_YUYV || chroma == VLC_CODEC_YVYU
}

// ============================================================================
// Video plane / picture representation
// ============================================================================

/// Single video plane (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoPlane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

impl VideoPlane {
    /// Allocates a zeroed plane with `lines * pitch` bytes.
    pub fn new(lines: usize, pitch: usize, visible_lines: usize, visible_pitch: usize) -> Self {
        Self {
            pixels: vec![0u8; lines.saturating_mul(pitch)],
            lines,
            pitch,
            visible_lines,
            visible_pitch,
        }
    }
}

/// Multi-plane picture buffer (`picture_t`) used by the filter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub chroma: VlcFourcc,
    pub width: usize,
    pub height: usize,
    pub planes: [VideoPlane; 3],
}

impl Picture {
    /// Allocates a picture buffer for the given chroma and dimensions.
    pub fn new(chroma: VlcFourcc, width: usize, height: usize) -> VlcResult<Self> {
        let planes = if chroma == VLC_CODEC_I420 {
            let cw = width.div_ceil(2);
            let ch = height.div_ceil(2);
            [
                VideoPlane::new(height, width, height, width),
                VideoPlane::new(ch, cw, ch, cw),
                VideoPlane::new(ch, cw, ch, cw),
            ]
        } else if is_packed_yuv_422(chroma) || chroma == VLC_CODEC_VYUY {
            // In VLC packed YUV 4:2:2, i_pitch is 2 * width and i_visible_pitch
            // is used by ball.c as the horizontal pixel count (or byte width depending on caller;
            // we match ball.c where i_visible_pitch == width for pixel indexing).
            [
                VideoPlane::new(height, width.saturating_mul(2), height, width),
                VideoPlane::default(),
                VideoPlane::default(),
            ]
        } else if chroma == VLC_CODEC_RGB24 {
            [
                VideoPlane::new(height, width.saturating_mul(3), height, width),
                VideoPlane::default(),
                VideoPlane::default(),
            ]
        } else if chroma == VLC_CODEC_GREY {
            [
                VideoPlane::new(height, width, height, width),
                VideoPlane::default(),
                VideoPlane::default(),
            ]
        } else {
            return Err(VlcError::Unsupported(format!(
                "unsupported picture chroma: {chroma}"
            )));
        };

        Ok(Self {
            chroma,
            width,
            height,
            planes,
        })
    }
}

// ============================================================================
// Filter configuration & state
// ============================================================================

/// Configuration options for the ball video filter (`filter_sys_t` option fields).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BallConfig {
    pub color: BallColor,
    pub speed: i32,
    pub size: i32,
    pub gradient_threshold: i32,
    pub edge_visible: bool,
}

impl Default for BallConfig {
    fn default() -> Self {
        Self {
            color: DEFAULT_BALL_COLOR,
            speed: DEFAULT_BALL_SPEED,
            size: DEFAULT_BALL_SIZE,
            gradient_threshold: DEFAULT_GRAD_THRESH,
            edge_visible: DEFAULT_EDGE_VISIBLE,
        }
    }
}

/// Port of `getBallColor`: parses `"red"`, `"green"`, `"blue"`, `"white"`.
/// Returns `None` if the color string is invalid.
pub fn parse_ball_color(val: &str) -> Option<BallColor> {
    match val {
        "red" => Some(BallColor::Red),
        "blue" => Some(BallColor::Blue),
        "green" => Some(BallColor::Green),
        "white" => Some(BallColor::White),
        _ => None,
    }
}

/// Port of `getBallColor`: returns `BallColor::Red` if `val` is invalid.
pub fn get_ball_color(val: &str) -> BallColor {
    parse_ball_color(val).unwrap_or(BallColor::Red)
}

/// Internal filter state mirroring `struct filter_sys_t`.
#[derive(Debug, Clone)]
pub struct BallFilterSys {
    pub chroma: VlcFourcc,
    pub ball_color: BallColor,

    /// Ball center X coordinate (`i_ball_x`).
    pub ball_x: i32,
    /// Ball center Y coordinate (`i_ball_y`).
    pub ball_y: i32,
    /// Displacement per frame in pixels (`i_ballSpeed`).
    pub ball_speed: i32,
    /// Ball radius in pixels (`i_ballSize`).
    pub ball_size: i32,
    /// Whether detected Sobel edges are drawn (`b_edgeVisible`).
    pub edge_visible: bool,

    /// Offsets for YUV packed chroma.
    pub y_offset: usize,
    pub u_offset: usize,
    pub v_offset: usize,

    /// Smoothed luminance buffer (`p_smooth`).
    pub smooth: Vec<u32>,
    /// Horizontal Sobel gradient buffer (`p_grad_x`).
    pub grad_x: Vec<i32>,
    /// Vertical Sobel gradient buffer (`p_grad_y`).
    pub grad_y: Vec<i32>,

    /// Gradient threshold (`i_gradThresh`).
    pub grad_thresh: i32,

    /// Motion unit vector (`f_lastVect_x`, `f_lastVect_y`).
    pub last_vect_x: f32,
    pub last_vect_y: f32,

    /// Drawing function dispatch mode (`drawingPixelFunction`).
    pub drawing_mode: DrawingMode,
    /// Color palette (`colorList[4]`).
    pub color_list: [ColorComponents; 4],
}

impl BallFilterSys {
    /// Port of `Create(filter_t *)`: validates chroma and initializes `filter_sys_t`.
    pub fn create(chroma: VlcFourcc, config: BallConfig) -> VlcResult<Self> {
        let (drawing_mode, color_list, offsets) = if chroma == VLC_CODEC_I420 {
            (DrawingMode::I420, COLORS_YUV, PackedYuvOffsets::default())
        } else if is_packed_yuv_422(chroma) {
            let offsets = get_packed_yuv_offsets(chroma)?;
            (DrawingMode::PackedYuv422, COLORS_YUV, offsets)
        } else if chroma == VLC_CODEC_RGB24 {
            (DrawingMode::Rgb24, COLORS_RGB, PackedYuvOffsets::default())
        } else {
            return Err(VlcError::Unsupported(format!(
                "Unsupported input chroma ({chroma})"
            )));
        };

        Ok(Self {
            chroma,
            ball_color: config.color,
            ball_x: INITIAL_BALL_X,
            ball_y: INITIAL_BALL_Y,
            ball_speed: config.speed,
            ball_size: config.size,
            edge_visible: config.edge_visible,
            y_offset: offsets.y_offset,
            u_offset: offsets.u_offset,
            v_offset: offsets.v_offset,
            smooth: Vec::new(),
            grad_x: Vec::new(),
            grad_y: Vec::new(),
            grad_thresh: config.gradient_threshold,
            last_vect_x: INITIAL_VECT_X,
            last_vect_y: INITIAL_VECT_Y,
            drawing_mode,
            color_list,
        })
    }

    /// Port of `ballCallback`: updates a runtime filter variable.
    pub fn ball_callback(&mut self, var_name: &str, new_val: &VlcValue) -> VlcResult<()> {
        match var_name {
            "ball-color" => {
                if let VlcValue::String(s) = new_val {
                    self.ball_color = get_ball_color(s);
                    Ok(())
                } else {
                    Err(VlcError::BadVar)
                }
            }
            "ball-size" => {
                if let VlcValue::Int(v) = new_val {
                    self.ball_size = *v as i32;
                    Ok(())
                } else {
                    Err(VlcError::BadVar)
                }
            }
            "ball-speed" => {
                if let VlcValue::Int(v) = new_val {
                    self.ball_speed = *v as i32;
                    Ok(())
                } else {
                    Err(VlcError::BadVar)
                }
            }
            "ball-edge-visible" => {
                if let VlcValue::Bool(v) = new_val {
                    self.edge_visible = *v;
                    Ok(())
                } else {
                    Err(VlcError::BadVar)
                }
            }
            "ball-gradient-threshold" => {
                if let VlcValue::Int(v) = new_val {
                    self.grad_thresh = *v as i32;
                    Ok(())
                } else {
                    Err(VlcError::BadVar)
                }
            }
            _ => Err(VlcError::NoVar),
        }
    }

    /// Draws a single pixel according to `drawing_mode`.
    fn draw_pixel(
        &self,
        outpic: &mut Picture,
        c1: u8,
        c2: u8,
        c3: u8,
        x: i32,
        y: i32,
        skip: bool,
    ) {
        if x < 0 || y < 0 {
            return;
        }
        let xu = x as usize;
        let yu = y as usize;
        match self.drawing_mode {
            DrawingMode::Rgb24 => draw_pixel_rgb24(outpic, c1, c2, c3, xu, yu),
            DrawingMode::I420 => draw_pixel_i420(outpic, c1, c2, c3, xu, yu, skip),
            DrawingMode::PackedYuv422 => {
                draw_pixel_packed(
                    outpic,
                    c1,
                    c2,
                    c3,
                    xu,
                    yu,
                    skip,
                    self.y_offset,
                    self.u_offset,
                    self.v_offset,
                );
            }
        }
    }

    /// Port of `drawBall`: renders the filled disk of radius `ball_size` centered at `(ball_x, ball_y)`.
    pub fn draw_ball(&self, outpic: &mut Picture) {
        let x = self.ball_x;
        let y = self.ball_y;
        let size = self.ball_size;

        let width = outpic.planes[0].visible_pitch as i32;
        let height = outpic.planes[0].visible_lines as i32;
        let color = self.color_list[self.ball_color as usize];

        for j in (y - size)..=(y + size) {
            let mut skip = (x - size).rem_euclid(2) != 0;
            for i in (x - size)..=(x + size) {
                let dx = i - x;
                let dy = j - y;
                if dx * dx + dy * dy <= size * size
                    && i >= 0
                    && i < width
                    && j >= 0
                    && j < height
                {
                    self.draw_pixel(
                        outpic,
                        color.comp1,
                        color.comp2,
                        color.comp3,
                        i,
                        j,
                        skip,
                    );
                }
                skip = !skip;
            }
        }
    }

    /// Port of `FilterBall`: copies input planes, computes Gaussian smoothing + Sobel gradients,
    /// optionally draws white edges, detects collisions & updates ball trajectory, and draws the ball.
    pub fn filter_ball(&mut self, inpic: &Picture, outpic: &mut Picture) -> VlcResult<()> {
        if inpic.chroma != self.chroma || outpic.chroma != self.chroma {
            return Err(VlcError::InvalidArg(
                "input/output picture chroma mismatch".to_string(),
            ));
        }

        let converted_owned: Option<Picture> =
            if self.chroma == VLC_CODEC_RGB24 || is_packed_yuv_422(self.chroma) {
                Some(convert_to_grey(inpic, self.y_offset)?)
            } else {
                None
            };
        let converted = converted_owned.as_ref().unwrap_or(inpic);

        let num_cols = converted.planes[0].visible_pitch;
        let num_lines = converted.planes[0].visible_lines;
        let buf_len = num_lines.saturating_mul(num_cols);

        if self.smooth.len() != buf_len {
            self.smooth.resize(buf_len, 0);
        }
        if self.grad_x.len() != buf_len {
            self.grad_x.resize(buf_len, 0);
        }
        if self.grad_y.len() != buf_len {
            self.grad_y.resize(buf_len, 0);
        }

        if buf_len == 0 {
            return Ok(());
        }

        for plane_idx in 0..3 {
            let copy_len = outpic.planes[plane_idx]
                .lines
                .saturating_mul(outpic.planes[plane_idx].pitch)
                .min(outpic.planes[plane_idx].pixels.len())
                .min(inpic.planes[plane_idx].pixels.len());
            outpic.planes[plane_idx].pixels[..copy_len]
                .copy_from_slice(&inpic.planes[plane_idx].pixels[..copy_len]);
        }

        gaussian_convolution(converted, &mut self.smooth);

        // Compute the picture Sobel gradient:
        // | -1  0  1 |     |  1  2  1 |
        // | -2  0  2 | and |  0  0  0 |
        // | -1  0  1 |     | -1 -2 -1 |
        if num_lines >= 3 && num_cols >= 3 {
            let smooth = &self.smooth;
            let s = |r: usize, c: usize| -> i32 { smooth[r * num_cols + c] as i32 };
            for line in 1..(num_lines - 1) {
                for col in 1..(num_cols - 1) {
                    let idx = line * num_cols + col;
                    self.grad_x[idx] = (s(line - 1, col - 1) - s(line + 1, col - 1))
                        + ((s(line - 1, col) - s(line + 1, col)) << 1)
                        + (s(line - 1, col + 1) - s(line + 1, col + 1));
                    self.grad_y[idx] = (s(line - 1, col - 1) - s(line - 1, col + 1))
                        + ((s(line, col - 1) - s(line, col + 1)) << 1)
                        + (s(line + 1, col - 1) - s(line + 1, col + 1));
                }
            }
        }

        if self.edge_visible && num_lines >= 3 && num_cols >= 3 {
            let white = self.color_list[BallColor::White as usize];
            for line in 1..(num_lines - 1) {
                for col in 1..(num_cols - 1) {
                    let idx = line * num_cols + col;
                    if self.grad_x[idx].abs() + self.grad_y[idx].abs() > self.grad_thresh {
                        self.draw_pixel(
                            outpic,
                            white.comp1,
                            white.comp2,
                            white.comp3,
                            col as i32,
                            line as i32,
                            false,
                        );
                    }
                }
            }
        }

        let num_cols_i = num_cols as i32;
        let num_lines_i = num_lines as i32;

        let mut x = self.ball_x;
        let mut y = self.ball_y;
        let mut f_cont_vect_x = 0.0_f32;
        let mut f_cont_vect_y = 0.0_f32;
        let mut nb_collisions: i32 = 0;
        let mut bounce = false;

        // Test collisions for each pixel step the ball will cover in its motion.
        'motion_loop: for motion in 0..=self.ball_speed {
            if bounce {
                break;
            }
            x = (self.ball_x as f32 + self.last_vect_x * (motion as f32)).round() as i32;
            y = (self.ball_y as f32 + self.last_vect_y * (motion as f32)).round() as i32;

            for i in (x - self.ball_size)..=(x + self.ball_size) {
                for j in (y - self.ball_size)..=(y + self.ball_size) {
                    let dx = i - x;
                    let dy = j - y;
                    if dx * dx + dy * dy == self.ball_size * self.ball_size
                        && j <= num_lines_i - 1
                        && x <= num_cols_i - 1
                        && j >= 0
                        && i >= 0
                    {
                        // Test picture limit collisions first.
                        if i <= 2 {
                            f_cont_vect_x = (x - i) as f32;
                            f_cont_vect_y = 0.0;
                            x += 1;
                            bounce = true;
                            nb_collisions = 1;
                            break 'motion_loop;
                        }
                        if j <= 2 {
                            f_cont_vect_x = 0.0;
                            f_cont_vect_y = (y - j) as f32;
                            y += 1;
                            bounce = true;
                            nb_collisions = 1;
                            break 'motion_loop;
                        }
                        if j >= num_lines_i - 3 {
                            f_cont_vect_x = 0.0;
                            f_cont_vect_y = (y - j) as f32;
                            y -= 1;
                            bounce = true;
                            nb_collisions = 1;
                            break 'motion_loop;
                        }
                        if i >= num_cols_i - 3 {
                            f_cont_vect_x = (x - i) as f32;
                            f_cont_vect_y = 0.0;
                            x -= 1;
                            bounce = true;
                            nb_collisions = 1;
                            break 'motion_loop;
                        }
                        // Test collisions with detected edges.
                        if i < num_cols_i && j < num_lines_i {
                            let idx = (j as usize) * num_cols + (i as usize);
                            if self.grad_x[idx].abs() + self.grad_y[idx].abs() > self.grad_thresh
                            {
                                f_cont_vect_x += (x - i) as f32;
                                f_cont_vect_y += (y - j) as f32;
                                nb_collisions += 1;
                                bounce = true;
                            }
                        }
                    }
                }
            }
        }

        let i_motion = if bounce {
            // Compute normal vector.
            if nb_collisions > 0 {
                f_cont_vect_x /= nb_collisions as f32;
                f_cont_vect_y /= nb_collisions as f32;
            }
            normalize_vector(&mut f_cont_vect_x, &mut f_cont_vect_y);

            // Compute the reflected motion vector after the bounce.
            let cosinus =
                self.last_vect_x * f_cont_vect_x + self.last_vect_y * f_cont_vect_y;
            let mut f_new_vect_x = self.last_vect_x - 2.0 * cosinus * f_cont_vect_x;
            let mut f_new_vect_y = self.last_vect_y - 2.0 * cosinus * f_cont_vect_y;
            normalize_vector(&mut f_new_vect_x, &mut f_new_vect_y);

            self.last_vect_x = f_new_vect_x;
            self.last_vect_y = f_new_vect_y;

            self.ball_x = x;
            self.ball_y = y;

            // Test if next pixel step is outside the frame limits.
            // If so, freeze the ball until an edge/limit frees it.
            let next_x = (x as f32 + self.last_vect_x).round() as i32;
            let next_y = (y as f32 + self.last_vect_y).round() as i32;
            if next_x - self.ball_size < 2
                || next_x + self.ball_size > num_cols_i - 3
                || next_y - self.ball_size < 2
                || next_y + self.ball_size > num_lines_i - 3
            {
                self.last_vect_x = 0.0;
                self.last_vect_y = 0.0;
                self.ball_speed
            } else {
                // After a bounce, the first ball motion is always one pixel.
                self.ball_speed - 1
            }
        } else {
            0
        };

        // Compute next ball position.
        self.ball_x = (self.ball_x as f32
            + self.last_vect_x * ((self.ball_speed - i_motion) as f32))
            .round() as i32;
        self.ball_y = (self.ball_y as f32
            + self.last_vect_y * ((self.ball_speed - i_motion) as f32))
            .round() as i32;

        // Draw the ball.
        self.draw_ball(outpic);

        Ok(())
    }
}

/// Thread-safe `BallFilter` wrapper with `Mutex` synchronization matching `vlc_mutex_t lock`.
#[derive(Debug)]
pub struct BallFilter {
    sys: Mutex<BallFilterSys>,
}

impl BallFilter {
    /// Creates a new locked `BallFilter`.
    pub fn new(chroma: VlcFourcc, config: BallConfig) -> VlcResult<Self> {
        Ok(Self {
            sys: Mutex::new(BallFilterSys::create(chroma, config)?),
        })
    }

    /// Port of `Filter`: locks state and runs `FilterBall`.
    pub fn filter(&self, inpic: &Picture, outpic: &mut Picture) -> VlcResult<()> {
        let mut guard = self
            .sys
            .lock()
            .map_err(|_| VlcError::Generic("ball filter mutex poisoned".to_string()))?;
        guard.filter_ball(inpic, outpic)
    }

    /// Port of `ballCallback`: locks state and updates a runtime option.
    pub fn set_variable(&self, var_name: &str, new_val: &VlcValue) -> VlcResult<()> {
        let mut guard = self
            .sys
            .lock()
            .map_err(|_| VlcError::Generic("ball filter mutex poisoned".to_string()))?;
        guard.ball_callback(var_name, new_val)
    }

    /// Inspects a snapshot of the current ball position `(x, y)` and velocity `(vx, vy)`.
    pub fn ball_state(&self) -> VlcResult<(i32, i32, f32, f32)> {
        let guard = self
            .sys
            .lock()
            .map_err(|_| VlcError::Generic("ball filter mutex poisoned".to_string()))?;
        Ok((
            guard.ball_x,
            guard.ball_y,
            guard.last_vect_x,
            guard.last_vect_y,
        ))
    }
}

// ============================================================================
// Pure helper functions
// ============================================================================

/// Port of `NormalizeVector`: scales `(vect_x, vect_y)` to unit length if non-zero.
pub fn normalize_vector(vect_x: &mut f32, vect_y: &mut f32) {
    let norm = (*vect_x * *vect_x + *vect_y * *vect_y).sqrt();
    if (*vect_x != 0.0 || *vect_y != 0.0) && norm != 0.0 {
        *vect_x /= norm;
        *vect_y /= norm;
    }
}

/// Port of `GaussianConvolution` (5x5 approximation, sigma ~ 1.4).
pub fn gaussian_convolution(inpic: &Picture, smooth: &mut [u32]) {
    let plane = &inpic.planes[Y_PLANE];
    let inpix = &plane.pixels;
    let src_pitch = plane.pitch;
    let src_visible = plane.visible_pitch;
    let num_lines = plane.visible_lines;

    if num_lines < 5 || src_visible < 5 {
        return;
    }

    for y in 2..(num_lines - 2) {
        for x in 2..(src_visible - 2) {
            let p = |row: usize, col: usize| -> u32 {
                inpix
                    .get(row * src_pitch + col)
                    .copied()
                    .unwrap_or(0) as u32
            };

            let val = p(y - 2, x - 2)
                + ((p(y - 2, x - 1) + p(y - 2, x) + p(y - 2, x + 1)) << 1)
                + p(y - 2, x + 2)
                + ((p(y - 1, x - 2)
                    + (p(y - 1, x - 1) << 1)
                    + (p(y - 1, x) * 3)
                    + (p(y - 1, x + 1) << 1)
                    + p(y - 1, x + 2)
                    + p(y, x - 2)
                    + (p(y, x - 1) * 3)
                    + (p(y, x) << 2)
                    + (p(y, x + 1) * 3)
                    + p(y, x + 2)
                    + p(y + 1, x - 2)
                    + (p(y + 1, x - 1) << 1)
                    + (p(y + 1, x) * 3)
                    + (p(y + 1, x + 1) << 1)
                    + p(y + 1, x + 2))
                    << 1)
                + p(y + 2, x - 2)
                + ((p(y + 2, x - 1) + p(y + 2, x) + p(y + 2, x + 1)) << 1)
                + p(y + 2, x + 2);

            if let Some(slot) = smooth.get_mut(y * src_visible + x) {
                *slot = val >> 6;
            }
        }
    }
}

/// Converts an `RGB24` or packed YUV 4:2:2 picture into an 8-bit `VLC_CODEC_GREY` picture.
fn convert_to_grey(inpic: &Picture, y_offset: usize) -> VlcResult<Picture> {
    let width = inpic.planes[0].visible_pitch;
    let height = inpic.planes[0].visible_lines;
    let mut grey = Picture::new(VLC_CODEC_GREY, width, height)?;
    let src_pitch = inpic.planes[0].pitch;
    let dst_pitch = grey.planes[0].pitch;

    if inpic.chroma == VLC_CODEC_RGB24 {
        for y in 0..height {
            for x in 0..width {
                let s = y * src_pitch + x * 3;
                if s + 2 < inpic.planes[0].pixels.len() {
                    let r = inpic.planes[0].pixels[s] as i32;
                    let g = inpic.planes[0].pixels[s + 1] as i32;
                    let b = inpic.planes[0].pixels[s + 2] as i32;
                    let luma = (((66 * r + 129 * g + 25 * b + 128) >> 8) + 16).clamp(0, 255) as u8;
                    grey.planes[0].pixels[y * dst_pitch + x] = luma;
                }
            }
        }
    } else if is_packed_yuv_422(inpic.chroma) {
        for y in 0..height {
            for x in 0..width {
                let s = y * src_pitch + x * 2 + y_offset;
                if let Some(&luma) = inpic.planes[0].pixels.get(s) {
                    grey.planes[0].pixels[y * dst_pitch + x] = luma;
                }
            }
        }
    } else {
        return Err(VlcError::Unsupported(format!(
            "cannot convert chroma {} to GREY",
            inpic.chroma
        )));
    }

    Ok(grey)
}

/// Port of `drawPixelRGB24`.
fn draw_pixel_rgb24(outpic: &mut Picture, r: u8, g: u8, b: u8, x: usize, y: usize) {
    let plane = &mut outpic.planes[0];
    let offset = plane.pitch.saturating_mul(x).saturating_add(3 * y);
    if offset + 2 < plane.pixels.len() {
        plane.pixels[offset] = b;
        plane.pixels[offset + 1] = g;
        plane.pixels[offset + 2] = r;
    }
}

/// Port of `drawPixelI420`.
fn draw_pixel_i420(
    outpic: &mut Picture,
    y_val: u8,
    u_val: u8,
    v_val: u8,
    x: usize,
    y: usize,
    skip: bool,
) {
    let y_idx = outpic.planes[0].pitch.saturating_mul(y).saturating_add(x);
    if let Some(p) = outpic.planes[0].pixels.get_mut(y_idx) {
        *p = y_val;
    }
    if !skip {
        let u_idx = outpic.planes[2]
            .pitch
            .saturating_mul(y / 2)
            .saturating_add(x / 2);
        if let Some(p) = outpic.planes[2].pixels.get_mut(u_idx) {
            *p = u_val;
        }
        let v_idx = outpic.planes[1]
            .pitch
            .saturating_mul(y / 2)
            .saturating_add(x / 2);
        if let Some(p) = outpic.planes[1].pixels.get_mut(v_idx) {
            *p = v_val;
        }
    }
}

/// Port of `drawPixelPacked`.
#[allow(clippy::too_many_arguments)]
fn draw_pixel_packed(
    outpic: &mut Picture,
    y_val: u8,
    u_val: u8,
    v_val: u8,
    x: usize,
    y: usize,
    skip: bool,
    y_offset: usize,
    u_offset: usize,
    v_offset: usize,
) {
    let plane = &mut outpic.planes[0];
    let base = plane.pitch.saturating_mul(y).saturating_add(x * 2);
    if let Some(p) = plane.pixels.get_mut(base + y_offset) {
        *p = y_val;
    }
    if !skip {
        if let Some(p) = plane.pixels.get_mut(base + u_offset) {
            *p = u_val;
        }
        if let Some(p) = plane.pixels.get_mut(base + v_offset) {
            *p = v_val;
        }
    }
}

// ============================================================================
// Unit tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_parsing_and_packed_offsets() {
        assert_eq!(parse_ball_color("red"), Some(BallColor::Red));
        assert_eq!(parse_ball_color("green"), Some(BallColor::Green));
        assert_eq!(parse_ball_color("blue"), Some(BallColor::Blue));
        assert_eq!(parse_ball_color("white"), Some(BallColor::White));
        assert_eq!(parse_ball_color("purple"), None);
        assert_eq!(get_ball_color("invalid"), BallColor::Red);

        let uyvy = get_packed_yuv_offsets(VLC_CODEC_UYVY).unwrap();
        assert_eq!(
            uyvy,
            PackedYuvOffsets {
                y_offset: 1,
                u_offset: 0,
                v_offset: 2,
            }
        );
        let yuyv = get_packed_yuv_offsets(VLC_CODEC_YUYV).unwrap();
        assert_eq!(
            yuyv,
            PackedYuvOffsets {
                y_offset: 0,
                u_offset: 1,
                v_offset: 3,
            }
        );
        assert!(get_packed_yuv_offsets(VLC_CODEC_I420).is_err());
    }

    #[test]
    fn normalize_vector_and_gaussian_convolution() {
        let mut vx = 3.0_f32;
        let mut vy = 4.0_f32;
        normalize_vector(&mut vx, &mut vy);
        assert!((vx - 0.6).abs() < 1e-6);
        assert!((vy - 0.8).abs() < 1e-6);

        let mut zx = 0.0_f32;
        let mut zy = 0.0_f32;
        normalize_vector(&mut zx, &mut zy);
        assert_eq!((zx, zy), (0.0, 0.0));

        // Constant luminance 64 across 7x7 frame: weights sum to 76 -> (64 * 76) >> 6 == 76.
        let mut pic = Picture::new(VLC_CODEC_GREY, 7, 7).unwrap();
        pic.planes[0].pixels.fill(64);
        let mut smooth = vec![0u32; 7 * 7];
        gaussian_convolution(&pic, &mut smooth);
        assert_eq!(smooth[3 * 7 + 3], 76);
        assert_eq!(smooth[0], 0);
    }

    #[test]
    fn ball_moves_and_bounces_off_top_boundary() {
        let cfg = BallConfig {
            color: BallColor::Blue,
            speed: 4,
            size: 6,
            gradient_threshold: 40,
            edge_visible: false,
        };
        let filter = BallFilter::new(VLC_CODEC_I420, cfg).unwrap();

        let inpic = Picture::new(VLC_CODEC_I420, 128, 128).unwrap();
        let mut outpic = Picture::new(VLC_CODEC_I420, 128, 128).unwrap();

        // Initial position is (100, 100), initial vector is (0, -1).
        filter.filter(&inpic, &mut outpic).unwrap();
        let (x, y, vx, vy) = filter.ball_state().unwrap();
        assert_eq!((x, y), (100, 96));
        assert_eq!((vx, vy), (0.0, -1.0));

        // Move ball close to top border (y=10, radius=6 -> edge at y-6=4, after 2px step y=8 -> j=2).
        filter
            .set_variable("ball-speed", &VlcValue::Int(4))
            .unwrap();
        {
            let mut sys = filter.sys.lock().unwrap();
            sys.ball_y = 10;
        }
        filter.filter(&inpic, &mut outpic).unwrap();
        let (_x2, y2, _vx2, vy2) = filter.ball_state().unwrap();
        // Should have bounced downward (vy > 0).
        assert!(vy2 > 0.0, "expected downward bounce, got vy={vy2}, y={y2}");
    }

    #[test]
    fn runtime_callbacks_update_parameters() {
        let mut sys = BallFilterSys::create(VLC_CODEC_UYVY, BallConfig::default()).unwrap();
        sys.ball_callback("ball-color", &VlcValue::String("white".to_string()))
            .unwrap();
        sys.ball_callback("ball-size", &VlcValue::Int(14)).unwrap();
        sys.ball_callback("ball-speed", &VlcValue::Int(8)).unwrap();
        sys.ball_callback("ball-edge-visible", &VlcValue::Bool(false))
            .unwrap();
        sys.ball_callback("ball-gradient-threshold", &VlcValue::Int(95))
            .unwrap();

        assert_eq!(sys.ball_color, BallColor::White);
        assert_eq!(sys.ball_size, 14);
        assert_eq!(sys.ball_speed, 8);
        assert!(!sys.edge_visible);
        assert_eq!(sys.grad_thresh, 95);
        assert!(sys.ball_callback("ball-unknown", &VlcValue::Void).is_err());
        assert!(BallFilterSys::create(VLC_CODEC_GREY, BallConfig::default()).is_err());
    }
}
