//! Pure-Rust port of `videolan/vlc` `modules/spu/logo.c`.
//!
//! Original C header & provenance:
//! - Source: `modules/spu/logo.c` (`logo.c : logo video plugin for vlc`)
//! - Copyright (C) 2003-2006 VLC authors and VideoLAN
//! - Authors: Gildas Bazin <gbazin@videolan.org>, Simon Latapie <garf@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides both:
//! - A Subpicture Source (`OpenSub` / `FilterSub`) that emits timed `LogoSubpicture`
//!   overlays from a `;`-separated list of `<image>[,<delay in ms>[,<alpha>]]` items.
//! - A Video Filter (`OpenVideo` / `FilterVideo` / `Mouse`) that alpha-blends the
//!   current logo directly onto video frames and supports interactive left-button
//!   mouse dragging of the logo position.

use std::sync::Mutex;

use crate::prelude::*;

/// Module option prefix (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "logo-";

/// Default per-logo display duration in milliseconds.
pub const DEFAULT_DELAY_MS: i32 = 1000;
/// Default loop count (`-1` = continuous, `0` = disabled).
pub const DEFAULT_REPEAT: i32 = -1;
/// Default logo opacity (`0` = transparent .. `255` = opaque).
pub const DEFAULT_OPACITY: i32 = 255;
/// Default relative position (`-1` = absolute x/y).
pub const DEFAULT_POS: i32 = -1;
/// Default X offset.
pub const DEFAULT_POS_X: i32 = -1;
/// Default Y offset.
pub const DEFAULT_POS_Y: i32 = -1;

/// FourCC for 8-bit 4:4:4:4 YUVA planar frames (`VLC_CODEC_YUVA`).
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");

/// Subpicture alignment flags (from `vlc_subpicture.h`).
pub const SUBPICTURE_ALIGN_LEFT: i32 = 0x1;
pub const SUBPICTURE_ALIGN_RIGHT: i32 = 0x2;
pub const SUBPICTURE_ALIGN_TOP: i32 = 0x4;
pub const SUBPICTURE_ALIGN_BOTTOM: i32 = 0x8;
pub const SUBPICTURE_ALIGN_MASK: i32 =
    SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_RIGHT | SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_BOTTOM;

/// Module descriptor text constants (from `logo.c` and `common.h`).
pub const FILE_TEXT: &str = "Logo filenames";
pub const FILE_LONGTEXT: &str = "Full path of the image files to use. Format is \
<image>[,<delay in ms>[,<alpha>]][;<image>[,<delay>[,<alpha>]]][;...]. \
If you only have one file, simply enter its filename.";
pub const REPEAT_TEXT: &str = "Animation loops";
pub const REPEAT_LONGTEXT: &str =
    "Number of loops for the logo animation. -1 = continuous, 0 = disabled";
pub const DELAY_TEXT: &str = "Display time in ms";
pub const DELAY_LONGTEXT: &str = "Individual image display time of 0 - 60000 ms.";
pub const OPACITY_TEXT: &str = "Opacity";
pub const OPACITY_LONGTEXT: &str =
    "Opacity (inverse of transparency), from 0 for fully transparent to 255 for fully opaque.";
pub const POSX_TEXT: &str = "X offset";
pub const POSY_TEXT: &str = "Y offset";
pub const POSX_LONGTEXT: &str =
    "X offset, from top-left, or from relative position. You can move the logo by left-clicking it.";
pub const POSY_LONGTEXT: &str =
    "Y offset, from top-left, or from relative position. You can move the logo by left-clicking it.";
pub const POS_TEXT: &str = "Position";
pub const POS_LONGTEXT: &str = "Set the position on the video \
(-1=absolute, 0=center, 1=left, 2=right, 4=top, 8=bottom; you can \
also use combinations of these values, e.g. 6 = top-right).";
pub const LOGO_HELP: &str = "Use a local picture as logo on the video";

/// Valid position option integer values (`pi_pos_values` from `common.h`).
pub const POS_VALUES: &[i32] = &[
    -1,
    0,
    SUBPICTURE_ALIGN_LEFT,
    SUBPICTURE_ALIGN_RIGHT,
    SUBPICTURE_ALIGN_TOP,
    SUBPICTURE_ALIGN_BOTTOM,
    SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT,
    SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_RIGHT,
    SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_LEFT,
    SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_RIGHT,
];

/// Position option descriptions (`ppsz_pos_descriptions` from `common.h`).
pub const POS_DESCRIPTIONS: &[&str] = &[
    "Absolute",
    "Center",
    "Left",
    "Right",
    "Top",
    "Bottom",
    "Top-Left",
    "Top-Right",
    "Bottom-Left",
    "Bottom-Right",
];

/// Configuration option names parsed by `config_ChainParse` (`ppsz_filter_options`).
pub const FILTER_OPTIONS: &[&str] =
    &["file", "x", "y", "delay", "repeat", "opacity", "position"];

/// Variable callback names registered on the filter (`ppsz_filter_callbacks`).
pub const FILTER_CALLBACKS: &[&str] = &[
    "logo-file",
    "logo-x",
    "logo-y",
    "logo-position",
    "logo-opacity",
    "logo-repeat",
];

/// Mouse buttons (`enum vlc_mouse_button` from `vlc_mouse.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum VlcMouseButton {
    Left = 0,
    Center = 1,
    Right = 2,
    WheelUp = 3,
    WheelDown = 4,
    WheelLeft = 5,
    WheelRight = 6,
}

/// Mouse state (`vlc_mouse_t` from `vlc_mouse.h`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct VlcMouse {
    pub i_x: i32,
    pub i_y: i32,
    pub i_pressed: u32,
    pub b_double_click: bool,
}

impl VlcMouse {
    /// Creates a zeroed mouse state (`vlc_mouse_Init`).
    pub const fn new() -> Self {
        Self {
            i_x: 0,
            i_y: 0,
            i_pressed: 0,
            b_double_click: false,
        }
    }

    /// Marks `button` as pressed (`vlc_mouse_SetPressed`).
    pub fn set_pressed(&mut self, button: VlcMouseButton) {
        self.i_pressed |= 1u32 << (button as u8);
    }

    /// Marks `button` as released (`vlc_mouse_SetReleased`).
    pub fn set_released(&mut self, button: VlcMouseButton) {
        self.i_pressed &= !(1u32 << (button as u8));
    }

    /// Updates cursor coordinates (`vlc_mouse_SetPosition`).
    pub fn set_position(&mut self, x: i32, y: i32) {
        self.i_x = x;
        self.i_y = y;
    }

    /// Returns whether `button` is currently pressed (`vlc_mouse_IsPressed`).
    pub const fn is_pressed(&self, button: VlcMouseButton) -> bool {
        (self.i_pressed & (1u32 << (button as u8))) != 0
    }

    /// Computes delta motion `(dx, dy)` between `old` and `new` (`vlc_mouse_GetMotion`).
    pub const fn get_motion(old: &Self, new: &Self) -> (i32, i32) {
        (new.i_x - old.i_x, new.i_y - old.i_y)
    }

    /// Returns `true` if `button` transitioned from released to pressed (`vlc_mouse_HasPressed`).
    pub const fn has_pressed(old: &Self, new: &Self, button: VlcMouseButton) -> bool {
        let mask = 1u32 << (button as u8);
        (old.i_pressed & mask) == 0 && (new.i_pressed & mask) != 0
    }

    /// Returns `true` if `button` transitioned from pressed to released (`vlc_mouse_HasReleased`).
    pub const fn has_released(old: &Self, new: &Self, button: VlcMouseButton) -> bool {
        let mask = 1u32 << (button as u8);
        (old.i_pressed & mask) != 0 && (new.i_pressed & mask) == 0
    }
}

/// Video format descriptor (`video_format_t` subset needed by `logo.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LogoVideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub sar: VlcRational,
}

impl Default for LogoVideoFormat {
    fn default() -> Self {
        Self {
            chroma: VLC_CODEC_YUVA,
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            x_offset: 0,
            y_offset: 0,
            sar: VlcRational::new(1, 1),
        }
    }
}

impl LogoVideoFormat {
    /// Creates a video format with matching total and visible dimensions.
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            x_offset: 0,
            y_offset: 0,
            sar: VlcRational::new(1, 1),
        }
    }

    /// Mirrors `es_format_IsSimilar` for video streams in `OpenCommon`.
    pub fn is_similar(&self, other: &Self) -> bool {
        self.chroma == other.chroma
            && self.width == other.width
            && self.height == other.height
            && self.visible_width == other.visible_width
            && self.visible_height == other.visible_height
            && self.x_offset == other.x_offset
            && self.y_offset == other.y_offset
    }
}

/// A single image plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LogoPlane {
    pub data: Vec<u8>,
    pub pitch: usize,
    pub lines: usize,
    pub visible_pitch: usize,
    pub visible_lines: usize,
}

impl LogoPlane {
    /// Allocates a zero-initialized plane buffer (`pitch * lines` bytes).
    pub fn new(pitch: usize, lines: usize) -> Self {
        Self {
            data: vec![0u8; pitch.saturating_mul(lines)],
            pitch,
            lines,
            visible_pitch: pitch,
            visible_lines: lines,
        }
    }
}

/// Picture frame (`picture_t`) carrying format, planes, and presentation timestamp.
#[derive(Debug, Clone, PartialEq)]
pub struct LogoPicture {
    pub format: LogoVideoFormat,
    pub planes: Vec<LogoPlane>,
    pub date: VlcTick,
}

impl LogoPicture {
    /// Allocates a 4-plane YUVA picture (`Y`, `U`, `V`, `A`) filled with `0`.
    pub fn new_yuva(width: u32, height: u32) -> Self {
        let w = width as usize;
        let h = height as usize;
        Self {
            format: LogoVideoFormat::new(VLC_CODEC_YUVA, width, height),
            planes: vec![
                LogoPlane::new(w, h),
                LogoPlane::new(w, h),
                LogoPlane::new(w, h),
                LogoPlane::new(w, h),
            ],
            date: VLC_TICK_INVALID,
        }
    }

    /// Allocates a single-plane packed picture (e.g. RGBA) with `bytes_per_pixel`.
    pub fn new_packed(chroma: VlcFourcc, width: u32, height: u32, bytes_per_pixel: usize) -> Self {
        let pitch = (width as usize).saturating_mul(bytes_per_pixel);
        let lines = height as usize;
        Self {
            format: LogoVideoFormat::new(chroma, width, height),
            planes: vec![LogoPlane::new(pitch, lines)],
            date: VLC_TICK_INVALID,
        }
    }
}

/// Subpicture region (`subpicture_region_t`) produced by `FilterSub`.
#[derive(Debug, Clone, PartialEq)]
pub struct LogoSubpictureRegion {
    pub fmt: LogoVideoFormat,
    pub picture: Option<LogoPicture>,
    pub b_absolute: bool,
    pub b_in_window: bool,
    pub i_x: i32,
    pub i_y: i32,
    pub i_align: i32,
    pub i_alpha: i32,
}

impl LogoSubpictureRegion {
    /// Equivalent to `subpicture_region_ForPicture`.
    pub fn for_picture(pic: &LogoPicture) -> Self {
        Self {
            fmt: pic.format.clone(),
            picture: Some(pic.clone()),
            b_absolute: false,
            b_in_window: false,
            i_x: 0,
            i_y: 0,
            i_align: 0,
            i_alpha: DEFAULT_OPACITY,
        }
    }
}

/// Subpicture output (`subpicture_t`) produced by `FilterSub`.
#[derive(Debug, Clone, PartialEq)]
pub struct LogoSubpicture {
    pub i_start: VlcTick,
    pub i_stop: VlcTick,
    pub b_ephemer: bool,
    pub i_alpha: i32,
    pub regions: Vec<LogoSubpictureRegion>,
}

/// Abstraction over VLC's `image_HandlerCreate` + `image_ReadUrl` for loading logo files.
pub trait LogoImageLoader {
    /// Loads the picture at `path_or_uri` converted to `VLC_CODEC_YUVA`, or `None` on failure.
    fn load_picture(&self, path_or_uri: &str) -> Option<LogoPicture>;
}

/// Function-backed [`LogoImageLoader`] convenience adapter.
pub struct FnImageLoader<F>(pub F);

impl<F> FnImageLoader<F>
where
    F: Fn(&str) -> Option<LogoPicture>,
{
    /// Constructs a [`FnImageLoader`] with higher-ranked `&str` signature inference.
    pub fn new(f: F) -> Self {
        Self(f)
    }
}

impl<F> LogoImageLoader for FnImageLoader<F>
where
    F: Fn(&str) -> Option<LogoPicture>,
{
    fn load_picture(&self, path_or_uri: &str) -> Option<LogoPicture> {
        (self.0)(path_or_uri)
    }
}

/// Default no-op image loader used when no decoder backend is attached.
#[derive(Debug, Default, Copy, Clone)]
pub struct NullImageLoader;

impl LogoImageLoader for NullImageLoader {
    fn load_picture(&self, _path_or_uri: &str) -> Option<LogoPicture> {
        None
    }
}

/// Individual logo item (`logo_t` in `modules/spu/logo.c`).
#[derive(Debug, Clone, PartialEq)]
pub struct LogoEntry {
    /// Parsed filename or URI token for this entry.
    pub filename: String,
    /// Display duration in ms; `-1` means use the list default (`logo-delay`).
    pub i_delay: i32,
    /// Opacity (`0..=255`); `-1` means use the list default (`logo-opacity`).
    pub i_alpha: i32,
    /// Decoded YUVA picture, or `None` if loading failed / skipped.
    pub p_pic: Option<LogoPicture>,
}

/// List of logo images and animation timing state (`logo_list_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct LogoList {
    pub logos: Vec<LogoEntry>,
    pub i_repeat: i32,
    pub i_next_pic: VlcTick,
    pub i_counter: usize,
    pub i_delay: i32,
    pub i_alpha: i32,
}

impl Default for LogoList {
    fn default() -> Self {
        Self {
            logos: Vec::new(),
            i_repeat: DEFAULT_REPEAT,
            i_next_pic: 0,
            i_counter: 0,
            i_delay: DEFAULT_DELAY_MS,
            i_alpha: DEFAULT_OPACITY,
        }
    }
}

impl LogoList {
    /// Parses `<image>[,<delay in ms>[,<alpha>]][;...]` and loads each picture (`LogoListLoad`).
    pub fn load(&mut self, spec: &str, loader: &dyn LogoImageLoader) {
        self.i_counter = 0;
        self.i_next_pic = 0;
        self.logos.clear();

        let entries: Vec<&str> = spec.split(';').collect();
        self.logos.reserve(entries.len());

        for segment in entries {
            let (filename, delay, alpha) = parse_logo_entry_spec(segment);
            let p_pic = if filename.is_empty() {
                None
            } else {
                loader.load_picture(filename)
            };
            self.logos.push(LogoEntry {
                filename: filename.to_string(),
                i_delay: delay,
                i_alpha: alpha,
                p_pic,
            });
        }

        // Initialize so that on the first update it will wrap back to 0.
        if !self.logos.is_empty() {
            self.i_counter = self.logos.len() - 1;
        }
    }

    /// Releases all loaded logo entries (`LogoListUnload`).
    pub fn unload(&mut self) {
        self.logos.clear();
        self.i_counter = 0;
        self.i_next_pic = 0;
    }

    /// Advances to the next logo, schedules `i_next_pic`, and returns it (`LogoListNext`).
    pub fn next(&mut self, date: VlcTick) -> Option<&LogoEntry> {
        if self.logos.is_empty() {
            return None;
        }
        self.i_counter = (self.i_counter + 1) % self.logos.len();
        let delay_ms = {
            let logo = &self.logos[self.i_counter];
            if logo.i_delay != -1 {
                logo.i_delay
            } else {
                self.i_delay
            }
        };
        self.i_next_pic = date.saturating_add(vlc_tick_from_ms(i64::from(delay_ms)));
        self.logos.get(self.i_counter)
    }

    /// Returns the currently active logo entry (`LogoListCurrent`).
    pub fn current(&self) -> Option<&LogoEntry> {
        self.logos.get(self.i_counter)
    }
}

/// Configuration parameters for `logo.c` (`logo-*`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LogoConfig {
    pub file: String,
    pub x: i32,
    pub y: i32,
    pub delay: i32,
    pub repeat: i32,
    pub opacity: i32,
    pub position: i32,
}

impl Default for LogoConfig {
    fn default() -> Self {
        Self {
            file: String::new(),
            x: DEFAULT_POS_X,
            y: DEFAULT_POS_Y,
            delay: DEFAULT_DELAY_MS,
            repeat: DEFAULT_REPEAT,
            opacity: DEFAULT_OPACITY,
            position: DEFAULT_POS,
        }
    }
}

/// Software alpha blender (`vlc_blender_t` subset used by `FilterVideo`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct LogoBlender {
    dst_width: u32,
    dst_height: u32,
    src_format: LogoVideoFormat,
    configured: bool,
}

impl LogoBlender {
    /// Configures the blender for destination dimensions and source logo format
    /// (`filter_ConfigureBlend`).
    pub fn configure(
        &mut self,
        dst_width: u32,
        dst_height: u32,
        src_fmt: &LogoVideoFormat,
    ) -> VlcResult<()> {
        if dst_width == 0 || dst_height == 0 {
            return Err(VlcError::InvalidArg(
                "destination dimensions must be non-zero".into(),
            ));
        }
        self.dst_width = dst_width;
        self.dst_height = dst_height;
        self.src_format = src_fmt.clone();
        self.configured = true;
        Ok(())
    }

    /// Blends `src` onto `dst` at `(pos_x, pos_y)` with global `alpha` (`0..=255`)
    /// (`filter_Blend`).
    ///
    /// Supports 4-plane YUVA (`VLC_CODEC_YUVA`) and single-plane 4-channel packed
    /// formats (e.g. RGBA/BGRA) with bounds clipping.
    pub fn blend(
        &self,
        dst: &mut LogoPicture,
        pos_x: i32,
        pos_y: i32,
        src: &LogoPicture,
        alpha: i32,
    ) -> VlcResult<()> {
        if !self.configured {
            return Err(VlcError::Generic("blender is not configured".into()));
        }
        let global_alpha = vlc_clip(alpha, 0, 255) as u32;
        if global_alpha == 0 {
            return Ok(());
        }

        let src_w = src.format.visible_width as i32;
        let src_h = src.format.visible_height as i32;
        let dst_w = dst.format.visible_width as i32;
        let dst_h = dst.format.visible_height as i32;

        if src_w <= 0 || src_h <= 0 || dst_w <= 0 || dst_h <= 0 {
            return Ok(());
        }

        let start_x = pos_x.max(0);
        let start_y = pos_y.max(0);
        let end_x = (pos_x.saturating_add(src_w)).min(dst_w);
        let end_y = (pos_y.saturating_add(src_h)).min(dst_h);

        if start_x >= end_x || start_y >= end_y {
            return Ok(());
        }

        if dst.planes.len() >= 3 && src.planes.len() == 4 {
            // Blend 4-plane YUVA logo onto 3+ plane planar YUV/YUVA destination.
            for dy in start_y..end_y {
                let sy = (dy - pos_y) as usize;
                let dy_u = dy as usize;
                for dx in start_x..end_x {
                    let sx = (dx - pos_x) as usize;
                    let dx_u = dx as usize;

                    let src_a_idx = sy * src.planes[3].pitch + sx;
                    let src_a = *src.planes[3].data.get(src_a_idx).unwrap_or(&0) as u32;
                    let eff_a = (src_a * global_alpha + 127) / 255;
                    if eff_a == 0 {
                        continue;
                    }
                    let inv_a = 255 - eff_a;

                    for plane_idx in 0..3 {
                        let s_idx = sy * src.planes[plane_idx].pitch + sx;
                        let d_idx = dy_u * dst.planes[plane_idx].pitch + dx_u;
                        if let (Some(&sv), Some(dv)) = (
                            src.planes[plane_idx].data.get(s_idx),
                            dst.planes[plane_idx].data.get_mut(d_idx),
                        ) {
                            let blended = (u32::from(sv) * eff_a + u32::from(*dv) * inv_a + 127) / 255;
                            *dv = blended as u8;
                        }
                    }
                }
            }
            return Ok(());
        }

        if dst.planes.len() == 1 && src.planes.len() == 1 {
            // Packed 4-byte per pixel blending fallback.
            for dy in start_y..end_y {
                let sy = (dy - pos_y) as usize;
                let dy_u = dy as usize;
                for dx in start_x..end_x {
                    let sx = (dx - pos_x) as usize;
                    let dx_u = dx as usize;
                    let s_base = sy * src.planes[0].pitch + sx * 4;
                    let d_base = dy_u * dst.planes[0].pitch + dx_u * 4;
                    if s_base + 3 >= src.planes[0].data.len()
                        || d_base + 3 >= dst.planes[0].data.len()
                    {
                        continue;
                    }
                    let src_a = src.planes[0].data[s_base + 3] as u32;
                    let eff_a = (src_a * global_alpha + 127) / 255;
                    if eff_a == 0 {
                        continue;
                    }
                    let inv_a = 255 - eff_a;
                    for c in 0..3 {
                        let sv = u32::from(src.planes[0].data[s_base + c]);
                        let dv = u32::from(dst.planes[0].data[d_base + c]);
                        dst.planes[0].data[d_base + c] =
                            ((sv * eff_a + dv * inv_a + 127) / 255) as u8;
                    }
                }
            }
            return Ok(());
        }

        Err(VlcError::Unsupported(
            "unsupported plane layout for logo blending".into(),
        ))
    }
}

/// Filter operating mode matching `OpenSub` vs `OpenVideo`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogoFilterMode {
    SubSource,
    VideoFilter,
}

#[derive(Debug)]
struct FilterSys {
    p_blend: Option<LogoBlender>,
    list: LogoList,
    i_pos: i32,
    i_pos_x: i32,
    i_pos_y: i32,
    b_spu_update: bool,
    b_mouse_grab: bool,
}

/// Pure-Rust port of the `logo` filter (`filter_t` + `filter_sys_t`).
pub struct LogoFilter {
    mode: LogoFilterMode,
    fmt_in: LogoVideoFormat,
    fmt_out: LogoVideoFormat,
    sys: Mutex<FilterSys>,
}

impl LogoFilter {
    /// Opens the logo plugin as a subpicture source (`OpenSub`).
    pub fn open_sub(config: &LogoConfig, loader: &dyn LogoImageLoader) -> VlcResult<Self> {
        Self::open_common(
            LogoFilterMode::SubSource,
            LogoVideoFormat::default(),
            LogoVideoFormat::default(),
            config,
            loader,
        )
    }

    /// Opens the logo plugin as a video filter (`OpenVideo`).
    pub fn open_video(
        fmt_in: LogoVideoFormat,
        fmt_out: LogoVideoFormat,
        config: &LogoConfig,
        loader: &dyn LogoImageLoader,
    ) -> VlcResult<Self> {
        Self::open_common(LogoFilterMode::VideoFilter, fmt_in, fmt_out, config, loader)
    }

    /// Common initialization (`OpenCommon`).
    fn open_common(
        mode: LogoFilterMode,
        fmt_in: LogoVideoFormat,
        fmt_out: LogoVideoFormat,
        config: &LogoConfig,
        loader: &dyn LogoImageLoader,
    ) -> VlcResult<Self> {
        let b_sub = mode == LogoFilterMode::SubSource;

        if !b_sub && !fmt_in.is_similar(&fmt_out) {
            return Err(VlcError::Generic(
                "Input and output format does not match".into(),
            ));
        }

        let p_blend = if !b_sub {
            Some(LogoBlender::default())
        } else {
            None
        };

        let mut list = LogoList {
            logos: Vec::new(),
            i_repeat: config.repeat,
            i_next_pic: 0,
            i_counter: 0,
            i_delay: config.delay,
            i_alpha: vlc_clip(config.opacity, 0, 255),
        };
        list.load(&config.file, loader);

        // Ignore alignment if a position is given for video filter.
        let i_pos = if !b_sub && config.x >= 0 && config.y >= 0 {
            -1
        } else {
            config.position
        };

        Ok(Self {
            mode,
            fmt_in,
            fmt_out,
            sys: Mutex::new(FilterSys {
                p_blend,
                list,
                i_pos,
                i_pos_x: config.x,
                i_pos_y: config.y,
                b_spu_update: true,
                b_mouse_grab: false,
            }),
        })
    }

    /// Returns the operating mode of this filter instance.
    pub const fn mode(&self) -> LogoFilterMode {
        self.mode
    }

    /// Subpicture source tick handler (`FilterSub`).
    pub fn filter_sub(&self, date: VlcTick) -> Option<LogoSubpicture> {
        let mut sys = self.sys.lock().unwrap_or_else(|e| e.into_inner());

        // Basic test: b_spu_update occurs on a dynamic change,
        // & i_next_pic is the general timer, when to look at updating the logo image.
        if (!sys.b_spu_update && sys.list.i_next_pic > date) || sys.list.i_repeat == 0 {
            return None;
        }

        // Adjust index to the next logo.
        let (pic, logo_alpha) = {
            let logo = sys.list.next(date)?;
            (logo.p_pic.clone(), logo.i_alpha)
        };
        sys.b_spu_update = false;

        let mut spu = LogoSubpicture {
            i_start: date,
            i_stop: VLC_TICK_INVALID,
            b_ephemer: true,
            i_alpha: DEFAULT_OPACITY,
            regions: Vec::new(),
        };

        // Send an empty subpicture to clear the display when needed.
        if sys.list.i_repeat != -1 && sys.list.i_counter == 0 {
            sys.list.i_repeat -= 1;
            if sys.list.i_repeat < 0 {
                return Some(spu);
            }
        }

        let Some(pic_ref) = pic.as_ref() else {
            return Some(spu);
        };
        if logo_alpha == 0 || (logo_alpha == -1 && sys.list.i_alpha == 0) {
            return Some(spu);
        }

        let mut region = LogoSubpictureRegion::for_picture(pic_ref);
        if sys.i_pos < 0 {
            // Set to an absolute xy.
            region.i_align = SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_TOP;
            region.b_absolute = true;
            region.b_in_window = false;
        } else {
            // Set to one of the 9 relative locations.
            region.i_align = sys.i_pos;
            region.b_absolute = false;
            region.b_in_window = false;
        }

        region.i_x = sys.i_pos_x.max(0);
        region.i_y = sys.i_pos_y.max(0);

        spu.regions.push(region);
        spu.i_alpha = if logo_alpha != -1 {
            logo_alpha
        } else {
            sys.list.i_alpha
        };

        Some(spu)
    }

    /// Video filter frame handler (`FilterVideo`).
    pub fn filter_video(&self, src: LogoPicture) -> VlcResult<LogoPicture> {
        let mut dst = src.clone();
        let mut sys = self.sys.lock().unwrap_or_else(|e| e.into_inner());

        let (pic, logo_alpha) = {
            let entry = if sys.list.i_next_pic < src.date {
                sys.list.next(src.date)
            } else {
                sys.list.current()
            };
            match entry {
                Some(logo) => (logo.p_pic.clone(), logo.i_alpha),
                None => return Ok(dst),
            }
        };

        if let Some(ref p_pic) = pic {
            let dst_w = self.fmt_out.visible_width as i32;
            let dst_h = self.fmt_out.visible_height as i32;
            let logo_w = p_pic.format.visible_width as i32;
            let logo_h = p_pic.format.visible_height as i32;

            if sys.i_pos >= 0 {
                if (sys.i_pos & SUBPICTURE_ALIGN_TOP) != 0 {
                    sys.i_pos_y = 0;
                } else if (sys.i_pos & SUBPICTURE_ALIGN_BOTTOM) != 0 {
                    sys.i_pos_y = dst_h - logo_h;
                } else {
                    sys.i_pos_y = (dst_h - logo_h) / 2;
                }

                if (sys.i_pos & SUBPICTURE_ALIGN_LEFT) != 0 {
                    sys.i_pos_x = 0;
                } else if (sys.i_pos & SUBPICTURE_ALIGN_RIGHT) != 0 {
                    sys.i_pos_x = dst_w - logo_w;
                } else {
                    sys.i_pos_x = (dst_w - logo_w) / 2;
                }
            }

            if sys.i_pos_x < 0 || sys.i_pos_y < 0 {
                sys.i_pos_x = sys.i_pos_x.max(0);
                sys.i_pos_y = sys.i_pos_y.max(0);
            }

            let i_alpha = if logo_alpha != -1 {
                logo_alpha
            } else {
                sys.list.i_alpha
            };
            let pos_x = sys.i_pos_x;
            let pos_y = sys.i_pos_y;

            if let Some(ref mut blender) = sys.p_blend {
                blender.configure(dst_w.max(0) as u32, dst_h.max(0) as u32, &p_pic.format)?;
                blender.blend(&mut dst, pos_x, pos_y, p_pic, i_alpha)?;
            }
        }

        Ok(dst)
    }

    /// Mouse event handler allowing interactive logo dragging (`Mouse`).
    ///
    /// Returns `Err(VlcError::Generic(_))` (mirroring `VLC_EGENERIC`) when the pointer
    /// is over or dragging the logo so upstream video output consumes the event, and
    /// `Ok(())` (`VLC_SUCCESS`) otherwise.
    pub fn mouse(&self, new_mouse: &VlcMouse, old_mouse: &VlcMouse) -> VlcResult<()> {
        let mut sys = self.sys.lock().unwrap_or_else(|e| e.into_inner());
        let pic = sys
            .list
            .current()
            .and_then(|logo| logo.p_pic.as_ref())
            .cloned();

        if let Some(ref p_pic) = pic {
            let logo_w = p_pic.format.visible_width as i32;
            let logo_h = p_pic.format.visible_height as i32;

            let b_over = new_mouse.i_x >= sys.i_pos_x
                && new_mouse.i_x < sys.i_pos_x + logo_w
                && new_mouse.i_y >= sys.i_pos_y
                && new_mouse.i_y < sys.i_pos_y + logo_h;

            if b_over && VlcMouse::has_pressed(old_mouse, new_mouse, VlcMouseButton::Left) {
                sys.b_mouse_grab = true;
            } else if VlcMouse::has_released(old_mouse, new_mouse, VlcMouseButton::Left) {
                sys.b_mouse_grab = false;
            }

            if sys.b_mouse_grab {
                let (dx, dy) = VlcMouse::get_motion(old_mouse, new_mouse);
                let max_x = (self.fmt_in.width as i32) - logo_w;
                let max_y = (self.fmt_in.height as i32) - logo_h;
                sys.i_pos_x = vlc_clip(sys.i_pos_x + dx, 0, max_x);
                sys.i_pos_y = vlc_clip(sys.i_pos_y + dy, 0, max_y);
            }

            if sys.b_mouse_grab || b_over {
                return Err(VlcError::Generic("mouse event consumed by logo".into()));
            }
        }

        Ok(())
    }

    /// Runtime parameter update callback (`LogoCallback`).
    pub fn callback(
        &self,
        var_name: &str,
        new_val: &VlcValue,
        loader: &dyn LogoImageLoader,
    ) -> VlcResult<()> {
        let mut sys = self.sys.lock().unwrap_or_else(|e| e.into_inner());

        match var_name {
            "logo-file" => {
                let VlcValue::String(s) = new_val else {
                    return Err(VlcError::BadVar);
                };
                sys.list.unload();
                sys.list.load(s, loader);
            }
            "logo-x" => {
                let VlcValue::Int(v) = new_val else {
                    return Err(VlcError::BadVar);
                };
                sys.i_pos_x = *v as i32;
            }
            "logo-y" => {
                let VlcValue::Int(v) = new_val else {
                    return Err(VlcError::BadVar);
                };
                sys.i_pos_y = *v as i32;
            }
            "logo-position" => {
                let VlcValue::Int(v) = new_val else {
                    return Err(VlcError::BadVar);
                };
                sys.i_pos = *v as i32;
            }
            "logo-opacity" => {
                let VlcValue::Int(v) = new_val else {
                    return Err(VlcError::BadVar);
                };
                sys.list.i_alpha = vlc_clip(*v as i32, 0, 255);
            }
            "logo-repeat" => {
                let VlcValue::Int(v) = new_val else {
                    return Err(VlcError::BadVar);
                };
                sys.list.i_repeat = *v as i32;
            }
            _ => return Err(VlcError::NoVar),
        }

        sys.b_spu_update = true;
        Ok(())
    }

    /// Releases resources held by the filter (`Close`).
    pub fn close(&self) {
        let mut sys = self.sys.lock().unwrap_or_else(|e| e.into_inner());
        sys.p_blend = None;
        sys.list.unload();
    }

    /// Snapshot of current `(pos, pos_x, pos_y, mouse_grab, spu_update)` for inspection/tests.
    pub fn state_snapshot(&self) -> (i32, i32, i32, bool, bool) {
        let sys = self.sys.lock().unwrap_or_else(|e| e.into_inner());
        (
            sys.i_pos,
            sys.i_pos_x,
            sys.i_pos_y,
            sys.b_mouse_grab,
            sys.b_spu_update,
        )
    }

    /// Snapshot of current `(counter, repeat, next_pic, alpha, delay)` for inspection/tests.
    pub fn list_snapshot(&self) -> (usize, i32, VlcTick, i32, i32) {
        let sys = self.sys.lock().unwrap_or_else(|e| e.into_inner());
        (
            sys.list.i_counter,
            sys.list.i_repeat,
            sys.list.i_next_pic,
            sys.list.i_alpha,
            sys.list.i_delay,
        )
    }
}

/// Parses `<image>[,<delay>[,<alpha>]]` matching `LogoListLoad`'s pointer arithmetic.
fn parse_logo_entry_spec(segment: &str) -> (&str, i32, i32) {
    let mut i_delay = -1;
    let mut i_alpha = -1;

    let Some(comma1) = segment.find(',') else {
        return (segment, i_delay, i_alpha);
    };

    let filename = &segment[..comma1];
    let rest = &segment[comma1 + 1..];

    if let Some(comma2) = rest.find(',') {
        let delay_str = &rest[..comma2];
        if !delay_str.is_empty() {
            i_delay = c_atoi(delay_str);
        }
        let alpha_str = &rest[comma2 + 1..];
        if !alpha_str.is_empty() {
            i_alpha = c_atoi(alpha_str);
        }
    } else if !rest.is_empty() {
        i_delay = c_atoi(rest);
    }

    (filename, i_delay, i_alpha)
}

/// C-compatible `atoi` prefix integer parser (never panics on non-numeric suffixes).
fn c_atoi(s: &str) -> i32 {
    let trimmed = s.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let (neg, digits) = if let Some(r) = trimmed.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = trimmed.strip_prefix('+') {
        (false, r)
    } else {
        (false, trimmed)
    };

    let mut acc: i32 = 0;
    for b in digits.bytes() {
        if !b.is_ascii_digit() {
            break;
        }
        let d = i32::from(b - b'0');
        acc = if neg {
            acc.saturating_mul(10).saturating_sub(d)
        } else {
            acc.saturating_mul(10).saturating_add(d)
        };
    }
    acc
}

/// Safe equivalent of VLC's `VLC_CLIP(v, min, max)`.
const fn vlc_clip(v: i32, min: i32, max: i32) -> i32 {
    if max < min {
        min
    } else if v < min {
        min
    } else if v > max {
        max
    } else {
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_solid_yuva(w: u32, h: u32, y: u8, u: u8, v: u8, a: u8) -> LogoPicture {
        let mut pic = LogoPicture::new_yuva(w, h);
        pic.planes[0].data.fill(y);
        pic.planes[1].data.fill(u);
        pic.planes[2].data.fill(v);
        pic.planes[3].data.fill(a);
        pic
    }

    #[test]
    fn test_logo_list_parse_and_cycle() {
        let loader = FnImageLoader(|name: &str| match name {
            "a.png" => Some(make_solid_yuva(4, 4, 200, 128, 128, 255)),
            "b.png" => Some(make_solid_yuva(4, 4, 100, 128, 128, 128)),
            _ => None,
        });

        let mut list = LogoList {
            i_delay: 1000,
            i_alpha: 200,
            ..Default::default()
        };
        list.load("a.png,500,180;b.png,,90;c.png", &loader);

        assert_eq!(list.logos.len(), 3);
        assert_eq!(list.logos[0].filename, "a.png");
        assert_eq!(list.logos[0].i_delay, 500);
        assert_eq!(list.logos[0].i_alpha, 180);
        assert!(list.logos[0].p_pic.is_some());

        assert_eq!(list.logos[1].filename, "b.png");
        assert_eq!(list.logos[1].i_delay, -1);
        assert_eq!(list.logos[1].i_alpha, 90);
        assert!(list.logos[1].p_pic.is_some());

        assert_eq!(list.logos[2].filename, "c.png");
        assert_eq!(list.logos[2].i_delay, -1);
        assert_eq!(list.logos[2].i_alpha, -1);
        assert!(list.logos[2].p_pic.is_none());

        // First call wraps counter from len - 1 -> 0.
        let first = list.next(10_000).unwrap();
        assert_eq!(first.filename, "a.png");
        assert_eq!(list.i_next_pic, 10_000 + vlc_tick_from_ms(500));

        // Second uses default delay (1000ms).
        let second = list.next(510_000).unwrap();
        assert_eq!(second.filename, "b.png");
        assert_eq!(list.i_next_pic, 510_000 + vlc_tick_from_ms(1000));
    }

    #[test]
    fn test_filter_sub_timing_and_repeat_exhaustion() {
        let loader = FnImageLoader(|name: &str| match name {
            "one.png" => Some(make_solid_yuva(8, 8, 255, 128, 128, 255)),
            "two.png" => Some(make_solid_yuva(8, 8, 128, 128, 128, 255)),
            _ => None,
        });

        let cfg = LogoConfig {
            file: "one.png,100;two.png,200".into(),
            repeat: 1,
            opacity: 220,
            position: SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_RIGHT,
            x: 12,
            y: 24,
            ..Default::default()
        };

        let filter = LogoFilter::open_sub(&cfg, &loader).unwrap();

        // t=1000: b_spu_update=true -> emits "one.png", decrements repeat 1 -> 0.
        let spu1 = filter.filter_sub(1_000).expect("first SPU should emit");
        assert_eq!(spu1.regions.len(), 1);
        assert_eq!(spu1.i_alpha, 220);
        assert!(!spu1.regions[0].b_absolute);
        assert_eq!(spu1.regions[0].i_x, 12);
        assert_eq!(spu1.regions[0].i_y, 24);
        assert_eq!(
            spu1.regions[0].i_align,
            SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_RIGHT
        );

        // Because repeat hit 0 after the first counter==0 wrap, further FilterSub calls return None.
        assert!(filter.filter_sub(2_000_000).is_none());

        // Dynamic callback re-enables repeat and triggers immediate SPU update.
        filter
            .callback("logo-repeat", &VlcValue::Int(2), &loader)
            .unwrap();
        filter
            .callback("logo-opacity", &VlcValue::Int(300), &loader)
            .unwrap();

        let spu2 = filter.filter_sub(2_000_000).expect("callback update emits");
        assert_eq!(spu2.regions.len(), 1);
        assert_eq!(spu2.i_alpha, 255);
    }

    #[test]
    fn test_filter_video_blend_and_mouse_drag() {
        let loader = FnImageLoader(|_: &str| Some(make_solid_yuva(10, 10, 200, 100, 150, 255)));

        let fmt = LogoVideoFormat::new(VLC_CODEC_YUVA, 100, 80);
        let cfg = LogoConfig {
            file: "badge.png".into(),
            position: SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_RIGHT,
            opacity: 255,
            ..Default::default()
        };

        let filter = LogoFilter::open_video(fmt.clone(), fmt, &cfg, &loader).unwrap();
        let mut frame = make_solid_yuva(100, 80, 0, 128, 128, 255);
        frame.date = 1_000;

        let out = filter.filter_video(frame).unwrap();
        // Bottom-right on 100x80 for 10x10 logo -> (90, 70).
        let (_, px, py, _, _) = filter.state_snapshot();
        assert_eq!((px, py), (90, 70));
        assert_eq!(out.planes[0].data[70 * 100 + 90], 200);
        assert_eq!(out.planes[0].data[0], 0);

        // Press inside logo at (95, 75), drag by (-20, -10), then release.
        let mut m0 = VlcMouse::new();
        m0.set_position(95, 75);
        let mut m1 = m0;
        m1.set_pressed(VlcMouseButton::Left);
        assert!(filter.mouse(&m1, &m0).is_err());

        let mut m2 = m1;
        m2.set_position(75, 65);
        assert!(filter.mouse(&m2, &m1).is_err());

        let mut m3 = m2;
        m3.set_released(VlcMouseButton::Left);
        // Still over the moved logo at (70, 60)..(80, 70), so event is consumed.
        assert!(filter.mouse(&m3, &m2).is_err());

        let ( _, nx, ny, grabbed, _ ) = filter.state_snapshot();
        assert_eq!((nx, ny), (70, 60));
        assert!(!grabbed);

        // Moving away outside the logo passes mouse event through (Ok).
        let mut m4 = m3;
        m4.set_position(5, 5);
        assert!(filter.mouse(&m4, &m3).is_ok());
    }

    #[test]
    fn test_open_video_rejects_mismatched_formats() {
        let fmt_in = LogoVideoFormat::new(VLC_CODEC_YUVA, 64, 64);
        let fmt_out = LogoVideoFormat::new(VLC_CODEC_YUVA, 128, 64);
        let err = LogoFilter::open_video(fmt_in, fmt_out, &LogoConfig::default(), &NullImageLoader);
        assert!(matches!(err, Err(VlcError::Generic(_))));
    }
}
