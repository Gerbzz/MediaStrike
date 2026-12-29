//! Pure-Rust port of `videolan/vlc` `src/video_output/vout_intf.c` (video output interface).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `src/video_output/vout_intf.c`
//! - Copyright (C) 2000-2007 VLC authors and VideoLAN
//! - Author: Gildas Bazin <gbazin@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module implements the VLC video output control interface:
//! - Preset tables for zoom, crop, aspect ratio, window fitting, and 3D stereo output
//! - Crop and display aspect ratio string parsers (`vout_parse_crop`, `vout_parse_display_aspect_ratio`)
//! - Vout object variable creation, choice registration, custom ratio parsing, and callback lifecycle
//! - Snapshot capture, PIP OSD preview construction, and sequential snapshot numbering

use std::collections::{HashMap, HashSet};

use crate::prelude::*;

/// Use the aspect ratio from the source video format (`VLC_DAR_FROM_SOURCE`).
pub const VLC_DAR_FROM_SOURCE: VlcRational = VlcRational::new(0, 0);

/// Use the whole display area to show the video (`VLC_DAR_FILL_DISPLAY`).
pub const VLC_DAR_FILL_DISPLAY: VlcRational = VlcRational::new(1, 0);

/// FourCC for `VLC_CODEC_YUVA` used by snapshot picture-in-picture OSD previews.
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");

/// Invalid SPU channel sentinel (`VOUT_SPU_CHANNEL_INVALID`).
pub const VOUT_SPU_CHANNEL_INVALID: isize = -1;
/// Primary OSD SPU channel (`VOUT_SPU_CHANNEL_OSD`).
pub const VOUT_SPU_CHANNEL_OSD: usize = 0;
/// Horizontal slider OSD channel (`VOUT_SPU_CHANNEL_OSD_HSLIDER`).
pub const VOUT_SPU_CHANNEL_OSD_HSLIDER: usize = 1;
/// Vertical slider OSD channel (`VOUT_SPU_CHANNEL_OSD_VSLIDER`).
pub const VOUT_SPU_CHANNEL_OSD_VSLIDER: usize = 2;
/// Video fade OSD channel (`VOUT_SPU_CHANNEL_VIDEO_FADE`).
pub const VOUT_SPU_CHANNEL_VIDEO_FADE: usize = 3;
/// Number of reserved OSD SPU channels (`VOUT_SPU_CHANNEL_OSD_COUNT`).
pub const VOUT_SPU_CHANNEL_OSD_COUNT: usize = 4;

/// Returns `true` if `dar` denotes `VLC_DAR_FROM_SOURCE`.
pub const fn vlc_dar_is_from_source(dar: VlcRational) -> bool {
    dar.num == VLC_DAR_FROM_SOURCE.num && dar.den == VLC_DAR_FROM_SOURCE.den
}

/// Returns `true` if `dar` denotes `VLC_DAR_FILL_DISPLAY`.
pub const fn vlc_dar_is_fill_display(dar: VlcRational) -> bool {
    dar.num == VLC_DAR_FILL_DISPLAY.num && dar.den == VLC_DAR_FILL_DISPLAY.den
}

/// Variable type and behavior flags matching `VLC_VAR_*`.
pub mod var_flags {
    pub const VOID: u32 = 0x0000;
    pub const BOOL: u32 = 0x0010;
    pub const INTEGER: u32 = 0x0020;
    pub const STRING: u32 = 0x0030;
    pub const FLOAT: u32 = 0x0040;
    pub const ADDRESS: u32 = 0x0070;
    pub const COORDS: u32 = 0x00A0;
    pub const TYPE_MASK: u32 = 0x00FF;
    pub const DOINHERIT: u32 = 0x8000;
    pub const ISCOMMAND: u32 = 0x2000;
}

/// Video automatic scale fitting (`enum vlc_video_fitting`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum VlcVideoFitting {
    /// No automatic scaling (use explicit zoom ratio).
    #[default]
    None = 0,
    /// Fit inside / to smallest dimension.
    Smaller = 1,
    /// Fit outside / to largest dimension.
    Larger = 2,
    /// Fit to width.
    Width = 3,
    /// Fit to height.
    Height = 4,
}

impl VlcVideoFitting {
    /// Converts a raw integer variable value into `VlcVideoFitting`.
    pub const fn from_i64(value: i64) -> Option<Self> {
        match value {
            0 => Some(Self::None),
            1 => Some(Self::Smaller),
            2 => Some(Self::Larger),
            3 => Some(Self::Width),
            4 => Some(Self::Height),
            _ => None,
        }
    }

    pub const fn as_i64(self) -> i64 {
        self as i64
    }
}

/// Stereoscopic 3D output mode (`vlc_stereoscopic_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum VlcStereoscopicMode {
    #[default]
    Auto = 0,
    Stereo = 1,
    LeftOnly = 2,
    RightOnly = 3,
    SideBySide = 4,
}

impl VlcStereoscopicMode {
    pub const fn from_i64(value: i64) -> Option<Self> {
        match value {
            0 => Some(Self::Auto),
            1 => Some(Self::Stereo),
            2 => Some(Self::LeftOnly),
            3 => Some(Self::RightOnly),
            4 => Some(Self::SideBySide),
            _ => None,
        }
    }

    pub const fn as_i64(self) -> i64 {
        self as i64
    }
}

/// Vout or SPU channel order (`enum vlc_vout_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcVoutOrder {
    #[default]
    None = 0,
    Primary = 1,
    Secondary = 2,
}

/// Window stacking state (`enum vlc_window_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcWindowState {
    #[default]
    Normal = 0,
    Above = 1,
    Below = 2,
}

/// Video projection mode (`video_projection_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoProjectionMode {
    #[default]
    Rectangular,
    Equirectangular,
    CubemapLayoutStandard,
    Other(u32),
}

impl VideoProjectionMode {
    pub const RECTANGULAR_ID: i64 = 0;
    pub const EQUIRECTANGULAR_ID: i64 = 1;
    pub const CUBEMAP_LAYOUT_STANDARD_ID: i64 = 0x100;

    pub const fn from_i64(value: i64) -> Option<Self> {
        if value < 0 || value > Self::CUBEMAP_LAYOUT_STANDARD_ID {
            return None;
        }
        Some(match value {
            Self::RECTANGULAR_ID => Self::Rectangular,
            Self::EQUIRECTANGULAR_ID => Self::Equirectangular,
            Self::CUBEMAP_LAYOUT_STANDARD_ID => Self::CubemapLayoutStandard,
            other => Self::Other(other as u32),
        })
    }

    pub const fn as_i64(self) -> i64 {
        match self {
            Self::Rectangular => Self::RECTANGULAR_ID,
            Self::Equirectangular => Self::EQUIRECTANGULAR_ID,
            Self::CubemapLayoutStandard => Self::CUBEMAP_LAYOUT_STANDARD_ID,
            Self::Other(v) => v as i64,
        }
    }

    pub const fn osd_label(value: i64) -> &'static str {
        match value {
            -1 => "source",
            Self::RECTANGULAR_ID => "rectangular",
            Self::EQUIRECTANGULAR_ID => "equirectangular",
            Self::CUBEMAP_LAYOUT_STANDARD_ID => "cubemap (standard)",
            _ => "unknown",
        }
    }
}

/// Crop mode (`enum vout_crop_mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VoutCropMode {
    #[default]
    None,
    Ratio,
    Window,
    Border,
}

/// Crop specification (`struct vout_crop`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VoutCrop {
    #[default]
    None,
    Ratio(VlcRational),
    Window {
        x: u32,
        y: u32,
        width: u32,
        height: u32,
    },
    Border {
        left: u32,
        right: u32,
        top: u32,
        bottom: u32,
    },
}

impl VoutCrop {
    pub const fn mode(&self) -> VoutCropMode {
        match self {
            Self::None => VoutCropMode::None,
            Self::Ratio(_) => VoutCropMode::Ratio,
            Self::Window { .. } => VoutCropMode::Window,
            Self::Border { .. } => VoutCropMode::Border,
        }
    }

    /// Compares two crop specifications using VLC's `vout_CropEqual` semantics
    /// (rational cross-multiplication for `Ratio`).
    pub const fn vout_crop_equal(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::None, Self::None) => true,
            (Self::Ratio(a), Self::Ratio(b)) => {
                (a.num as u64) * (b.den as u64) == (b.num as u64) * (a.den as u64)
            }
            (
                Self::Window {
                    x: ax,
                    y: ay,
                    width: aw,
                    height: ah,
                },
                Self::Window {
                    x: bx,
                    y: by,
                    width: bw,
                    height: bh,
                },
            ) => *ax == *bx && *ay == *by && *aw == *bw && *ah == *bh,
            (
                Self::Border {
                    left: al,
                    right: ar,
                    top: at,
                    bottom: ab,
                },
                Self::Border {
                    left: bl,
                    right: br,
                    top: bt,
                    bottom: bb,
                },
            ) => *al == *bl && *ar == *br && *at == *bt && *ab == *bb,
            _ => false,
        }
    }
}

/// 360/VR viewpoint (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

/// Snapshot save configuration (`vout_snapshot_save_cfg_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VoutSnapshotSaveCfg {
    pub is_sequential: bool,
    pub sequence: i64,
    pub path: String,
    pub format: Option<String>,
    pub prefix_fmt: Option<String>,
}

/// Lightweight picture dimensions returned by `vout_GetSnapshot` for PIP OSD display.
#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotPicture {
    pub width: u32,
    pub height: u32,
    pub frame: VlcFrame,
}

/// Subpicture payload generated by `VoutSnapshotPip` for `vout_PutSubpicture`.
#[derive(Debug, Clone, PartialEq)]
pub struct VoutSubpicturePip {
    pub chroma: VlcFourcc,
    pub channel: usize,
    pub start: VlcTick,
    pub stop: VlcTick,
    pub ephemer: bool,
    pub fade: bool,
    pub original_picture_width: u32,
    pub original_picture_height: u32,
    pub picture: SnapshotPicture,
}

/// Preset zoom choices (`p_zoom_values`).
pub const ZOOM_VALUES: &[(f64, &str)] = &[
    (0.25, "1:4 Quarter"),
    (0.5, "1:2 Half"),
    (1.0, "1:1 Original"),
    (2.0, "2:1 Double"),
];

/// Preset crop choices (`p_crop_values`).
pub const CROP_VALUES: &[(&str, &str)] = &[
    ("", "Default"),
    ("16:10", "16:10"),
    ("16:9", "16:9"),
    ("4:3", "4:3"),
    ("185:100", "1.85:1"),
    ("221:100", "2.21:1"),
    ("235:100", "2.35:1"),
    ("239:100", "2.39:1"),
    ("5:3", "5:3"),
    ("5:4", "5:4"),
    ("1:1", "1:1"),
];

/// Preset display aspect ratio choices (`p_aspect_ratio_values`).
pub const ASPECT_RATIO_VALUES: &[(&str, &str)] = &[
    ("", "Default"),
    ("16:9", "16:9"),
    ("4:3", "4:3"),
    ("1:1", "1:1"),
    ("16:10", "16:10"),
    ("221:100", "2.21:1"),
    ("235:100", "2.35:1"),
    ("239:100", "2.39:1"),
    ("5:4", "5:4"),
    ("fill", "Fill Window"),
];

/// Preset window fitting choices (`p_fit_values`).
pub const FIT_VALUES: &[(VlcVideoFitting, &str)] = &[
    (VlcVideoFitting::None, "None"),
    (VlcVideoFitting::Smaller, "Inside Window"),
    (VlcVideoFitting::Larger, "Outside Window"),
    (VlcVideoFitting::Width, "Window Width"),
    (VlcVideoFitting::Height, "Window Height"),
];

/// Preset 3D stereo output choices (`p_3D_output_format_values`).
pub const STEREO_3D_OUTPUT_FORMAT_VALUES: &[(VlcStereoscopicMode, &str)] = &[
    (VlcStereoscopicMode::Auto, "Auto"),
    (VlcStereoscopicMode::Stereo, "Stereo"),
    (VlcStereoscopicMode::LeftOnly, "Left Only"),
    (VlcStereoscopicMode::RightOnly, "Right Only"),
    (VlcStereoscopicMode::SideBySide, "Side-by-Side"),
];

/// Computes the greatest common divisor of two integers (`GCD` in `vlc_common.h`).
const fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

/// Parses an unsigned decimal prefix matching C `sscanf("%u")`, rejecting signs or decimals.
fn parse_strict_u32(s: &str) -> Option<u32> {
    let trimmed = s.trim_start();
    if trimmed.is_empty() || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    trimmed.parse::<u32>().ok()
}

/// Parses a VLC crop specification string (`vout_ParseCrop`).
///
/// Supported formats:
/// - `""` -> `VoutCrop::None`
/// - `"<num>:<den>"` (integers) -> `VoutCrop::Ratio` if both non-zero, else `VoutCrop::None`
/// - `"<w>x<h>+<x>+<y>"` -> `VoutCrop::Window`
/// - `"<l>+<t>+<r>+<b>"` -> `VoutCrop::Border`
/// - `"<fnum>:<fden>"` (floats) -> `VoutCrop::Ratio` reduced via 24-bit fixed-point GCD
pub fn vout_parse_crop(crop_str: &str) -> VlcResult<VoutCrop> {
    if crop_str.is_empty() {
        return Ok(VoutCrop::None);
    }

    if let Some((left, right)) = crop_str.split_once(':') {
        if let (Some(num), Some(den)) = (parse_strict_u32(left), parse_strict_u32(right)) {
            if num != 0 && den != 0 {
                return Ok(VoutCrop::Ratio(VlcRational::new(num, den)));
            }
            return Ok(VoutCrop::None);
        }
    }

    if let Some((w_str, rest)) = crop_str.split_once('x') {
        let mut parts = rest.split('+');
        if let (Some(h_str), Some(x_str), Some(y_str), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        {
            if let (Some(width), Some(height), Some(x), Some(y)) = (
                parse_strict_u32(w_str),
                parse_strict_u32(h_str),
                parse_strict_u32(x_str),
                parse_strict_u32(y_str),
            ) {
                return Ok(VoutCrop::Window {
                    x,
                    y,
                    width,
                    height,
                });
            }
        }
    }

    {
        let mut parts = crop_str.split('+');
        if let (Some(l_str), Some(t_str), Some(r_str), Some(b_str), None) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) {
            if let (Some(left), Some(top), Some(right), Some(bottom)) = (
                parse_strict_u32(l_str),
                parse_strict_u32(t_str),
                parse_strict_u32(r_str),
                parse_strict_u32(b_str),
            ) {
                return Ok(VoutCrop::Border {
                    left,
                    right,
                    top,
                    bottom,
                });
            }
        }
    }

    if let Some((left, right)) = crop_str.split_once(':') {
        if let (Ok(fnum), Ok(fden)) = (left.trim().parse::<f32>(), right.trim().parse::<f32>()) {
            if fnum.is_finite() && fden.is_finite() && fnum > 0.0 && fden > 0.0 {
                let scale = (1u64 << 24) as f64;
                let num_f = (fnum as f64 * scale).round();
                let den_f = (fden as f64 * scale).round();
                if num_f > 0.0
                    && den_f > 0.0
                    && num_f <= u64::MAX as f64
                    && den_f <= u64::MAX as f64
                {
                    let num = num_f as u64;
                    let den = den_f as u64;
                    let gcd = gcd_u64(num, den);
                    if gcd > 0 {
                        if let (Ok(r_num), Ok(r_den)) =
                            (u32::try_from(num / gcd), u32::try_from(den / gcd))
                        {
                            return Ok(VoutCrop::Ratio(VlcRational::new(r_num, r_den)));
                        }
                    }
                }
            }
        }
    }

    Err(VlcError::InvalidArg(format!(
        "Unknown crop format ({crop_str})"
    )))
}

/// Parses a VLC display aspect ratio string (`vout_ParseDisplayAspectRatio`).
///
/// Supported formats:
/// - `""` -> `VLC_DAR_FROM_SOURCE`
/// - `"fill"` -> `VLC_DAR_FILL_DISPLAY`
/// - `"<num>:<den>"` where `(num != 0) == (den != 0)` -> `VlcRational::new(num, den)`
pub fn vout_parse_display_aspect_ratio(ar_str: &str) -> VlcResult<VlcRational> {
    if ar_str.is_empty() {
        return Ok(VLC_DAR_FROM_SOURCE);
    }
    if ar_str == "fill" {
        return Ok(VLC_DAR_FILL_DISPLAY);
    }
    if let Some((left, right)) = ar_str.split_once(':') {
        if let (Some(num), Some(den)) = (parse_strict_u32(left), parse_strict_u32(right)) {
            if (num != 0) == (den != 0) {
                return Ok(VlcRational::new(num, den));
            }
        }
    }
    Err(VlcError::InvalidArg(format!(
        "Invalid display aspect ratio ({ar_str})"
    )))
}

/// Variable choice entry (`VLC_VAR_ADDCHOICE`).
#[derive(Debug, Clone, PartialEq)]
pub struct VoutVarChoice {
    pub value: VlcValue,
    pub label: String,
}

/// Variable entry stored on a `vout_thread_t` object.
#[derive(Debug, Clone, PartialEq)]
pub struct VoutVariable {
    pub flags: u32,
    pub value: VlcValue,
    pub text: Option<String>,
    pub choices: Vec<VoutVarChoice>,
}

impl VoutVariable {
    fn default_for_flags(flags: u32) -> VlcValue {
        match flags & var_flags::TYPE_MASK {
            var_flags::BOOL => VlcValue::Bool(false),
            var_flags::INTEGER => VlcValue::Int(0),
            var_flags::FLOAT => VlcValue::Float(1.0),
            var_flags::STRING => VlcValue::String(String::new()),
            var_flags::COORDS => VlcValue::Coords { x: 0, y: 0 },
            _ => VlcValue::Void,
        }
    }
}

/// All variable names whose callbacks are managed by `vout_IntfInit` / `vout_IntfDeinit`.
pub const INTF_CALLBACK_VARS: &[&str] = &[
    "autoscale",
    "fit",
    "zoom",
    "crop-left",
    "crop-top",
    "crop-right",
    "crop-bottom",
    "crop",
    "aspect-ratio",
    "video-on-top",
    "video-wallpaper",
    "fullscreen",
    "video-snapshot",
    "video-filter",
    "sub-source",
    "sub-filter",
    "sub-margin",
    "viewpoint",
    "override-projection",
    "projection-mode",
    "video-stereo-mode",
];

/// Variable names triggered by `vout_IntfReinit`.
pub const INTF_REINIT_VARS: &[&str] = &[
    "video-on-top",
    "video-wallpaper",
    "video-filter",
    "sub-source",
    "sub-filter",
    "sub-margin",
    "secondary-sub-margin",
    "projection-mode",
    "video-stereo-mode",
];

/// Abstract backend driven by `vout_intf.c` callbacks (`vout_Change*`, `vout_ControlChange*`, OSD, snapshot).
pub trait VoutIntfBackend {
    fn now(&self) -> VlcTick;
    fn log_debug(&mut self, msg: &str);
    fn log_warn(&mut self, msg: &str);
    fn log_err(&mut self, msg: &str);
    fn osd_message(&mut self, channel: usize, msg: &str);
    fn put_subpicture(&mut self, subpic: VoutSubpicturePip);
    fn get_snapshot(
        &mut self,
        format: Option<&str>,
        timeout: VlcTick,
    ) -> VlcResult<(VlcFrame, SnapshotPicture)>;
    fn snapshot_get_directory(&self) -> VlcResult<String>;
    fn snapshot_save_image(
        &mut self,
        image: &VlcFrame,
        cfg: &VoutSnapshotSaveCfg,
    ) -> VlcResult<(String, i64)>;
    fn set_instance_var_string(&mut self, name: &str, value: &str);

    fn change_crop(&mut self, crop: &VoutCrop);
    fn change_display_aspect_ratio(&mut self, dar: VlcRational);
    fn change_display_fitting(&mut self, fit: VlcVideoFitting);
    fn change_zoom(&mut self, num: u32, den: u32);
    fn control_change_stereo(&mut self, mode: VlcStereoscopicMode);
    fn change_window_state(&mut self, state: VlcWindowState);
    fn change_fullscreen(&mut self, id: Option<&str>);
    fn change_windowed(&mut self);
    fn control_change_filters(&mut self, filters: &str);
    fn control_change_sub_sources(&mut self, sources: &str);
    fn control_change_sub_filters(&mut self, filters: &str);
    fn change_spu_channel_margin(&mut self, order: VlcVoutOrder, margin: i32);
    fn change_viewpoint(&mut self, viewpoint: &VlcViewpoint);
    fn toggle_projection(&mut self, enabled: bool);
    fn reset_projection(&mut self);
    fn change_projection(&mut self, projection: VideoProjectionMode);
}

/// Default in-memory recording backend for `VoutIntf` state & diagnostics.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordingVoutBackend {
    pub clock_now: VlcTick,
    pub crop: VoutCrop,
    pub dar: VlcRational,
    pub fit: VlcVideoFitting,
    pub zoom: VlcRational,
    pub stereo_mode: VlcStereoscopicMode,
    pub window_state: VlcWindowState,
    pub fullscreen: bool,
    pub fullscreen_id: Option<String>,
    pub video_filters: String,
    pub sub_sources: String,
    pub sub_filters: String,
    pub primary_sub_margin: i32,
    pub secondary_sub_margin: i32,
    pub viewpoint: VlcViewpoint,
    pub projection_enabled: bool,
    pub projection_mode: VideoProjectionMode,
    pub osd_messages: Vec<(usize, String)>,
    pub subpictures: Vec<VoutSubpicturePip>,
    pub logs: Vec<(&'static str, String)>,
    pub instance_vars: HashMap<String, String>,
    pub snapshot_dir: Option<String>,
    pub next_snapshot_frame: Option<(VlcFrame, SnapshotPicture)>,
    pub saved_snapshots: Vec<(String, VoutSnapshotSaveCfg)>,
}

impl Default for RecordingVoutBackend {
    fn default() -> Self {
        Self {
            clock_now: VLC_TICK_0,
            crop: VoutCrop::None,
            dar: VLC_DAR_FROM_SOURCE,
            fit: VlcVideoFitting::Smaller,
            zoom: VlcRational::new(1000, 1000),
            stereo_mode: VlcStereoscopicMode::Auto,
            window_state: VlcWindowState::Normal,
            fullscreen: false,
            fullscreen_id: None,
            video_filters: String::new(),
            sub_sources: String::new(),
            sub_filters: String::new(),
            primary_sub_margin: 0,
            secondary_sub_margin: 0,
            viewpoint: VlcViewpoint::default(),
            projection_enabled: true,
            projection_mode: VideoProjectionMode::Rectangular,
            osd_messages: Vec::new(),
            subpictures: Vec::new(),
            logs: Vec::new(),
            instance_vars: HashMap::new(),
            snapshot_dir: Some("/tmp".to_string()),
            next_snapshot_frame: None,
            saved_snapshots: Vec::new(),
        }
    }
}

impl VoutIntfBackend for RecordingVoutBackend {
    fn now(&self) -> VlcTick {
        self.clock_now
    }

    fn log_debug(&mut self, msg: &str) {
        self.logs.push(("dbg", msg.to_string()));
    }

    fn log_warn(&mut self, msg: &str) {
        self.logs.push(("warn", msg.to_string()));
    }

    fn log_err(&mut self, msg: &str) {
        self.logs.push(("err", msg.to_string()));
    }

    fn osd_message(&mut self, channel: usize, msg: &str) {
        self.osd_messages.push((channel, msg.to_string()));
    }

    fn put_subpicture(&mut self, subpic: VoutSubpicturePip) {
        self.subpictures.push(subpic);
    }

    fn get_snapshot(
        &mut self,
        _format: Option<&str>,
        _timeout: VlcTick,
    ) -> VlcResult<(VlcFrame, SnapshotPicture)> {
        self.next_snapshot_frame
            .clone()
            .ok_or(VlcError::Timeout)
    }

    fn snapshot_get_directory(&self) -> VlcResult<String> {
        self.snapshot_dir
            .clone()
            .ok_or_else(|| VlcError::NotFound("snapshot directory".to_string()))
    }

    fn snapshot_save_image(
        &mut self,
        _image: &VlcFrame,
        cfg: &VoutSnapshotSaveCfg,
    ) -> VlcResult<(String, i64)> {
        let ext = cfg.format.as_deref().unwrap_or("png");
        let seq = cfg.sequence;
        let filename = format!("{}/vlcsnap-{seq:05}.{ext}", cfg.path);
        self.saved_snapshots.push((filename.clone(), cfg.clone()));
        Ok((filename, seq))
    }

    fn set_instance_var_string(&mut self, name: &str, value: &str) {
        self.instance_vars
            .insert(name.to_string(), value.to_string());
    }

    fn change_crop(&mut self, crop: &VoutCrop) {
        self.crop = *crop;
    }

    fn change_display_aspect_ratio(&mut self, dar: VlcRational) {
        self.dar = dar;
    }

    fn change_display_fitting(&mut self, fit: VlcVideoFitting) {
        self.fit = fit;
    }

    fn change_zoom(&mut self, num: u32, den: u32) {
        self.zoom = VlcRational::new(num, den);
    }

    fn control_change_stereo(&mut self, mode: VlcStereoscopicMode) {
        self.stereo_mode = mode;
    }

    fn change_window_state(&mut self, state: VlcWindowState) {
        self.window_state = state;
    }

    fn change_fullscreen(&mut self, id: Option<&str>) {
        self.fullscreen = true;
        self.fullscreen_id = id.map(str::to_string);
    }

    fn change_windowed(&mut self) {
        self.fullscreen = false;
        self.fullscreen_id = None;
    }

    fn control_change_filters(&mut self, filters: &str) {
        self.video_filters = filters.to_string();
    }

    fn control_change_sub_sources(&mut self, sources: &str) {
        self.sub_sources = sources.to_string();
    }

    fn control_change_sub_filters(&mut self, filters: &str) {
        self.sub_filters = filters.to_string();
    }

    fn change_spu_channel_margin(&mut self, order: VlcVoutOrder, margin: i32) {
        match order {
            VlcVoutOrder::Primary => self.primary_sub_margin = margin,
            VlcVoutOrder::Secondary => self.secondary_sub_margin = margin,
            VlcVoutOrder::None => {}
        }
    }

    fn change_viewpoint(&mut self, viewpoint: &VlcViewpoint) {
        self.viewpoint = *viewpoint;
    }

    fn toggle_projection(&mut self, enabled: bool) {
        self.projection_enabled = enabled;
    }

    fn reset_projection(&mut self) {
        self.projection_mode = VideoProjectionMode::Rectangular;
    }

    fn change_projection(&mut self, projection: VideoProjectionMode) {
        self.projection_mode = projection;
    }
}

/// Video output variable & callback controller (`vout_intf.c`).
#[derive(Debug, Clone)]
pub struct VoutInterface<B: VoutIntfBackend = RecordingVoutBackend> {
    vars: HashMap<String, VoutVariable>,
    inherited: HashMap<String, VlcValue>,
    active_callbacks: HashSet<String>,
    pending_viewpoint: Option<VlcViewpoint>,
    pub backend: B,
}

impl Default for VoutInterface<RecordingVoutBackend> {
    fn default() -> Self {
        Self::new(RecordingVoutBackend::default())
    }
}

impl<B: VoutIntfBackend> VoutInterface<B> {
    /// Creates an empty interface with the given backend.
    pub fn new(backend: B) -> Self {
        Self {
            vars: HashMap::new(),
            inherited: HashMap::new(),
            active_callbacks: HashSet::new(),
            pending_viewpoint: None,
            backend,
        }
    }

    /// Seeds an inherited configuration value (used by `VLC_VAR_DOINHERIT` and `var_Inherit*`).
    pub fn set_inherited(&mut self, name: impl Into<String>, value: VlcValue) {
        self.inherited.insert(name.into(), value);
    }

    /// Creates a variable (`var_Create`), inheriting from `inherited` when `DOINHERIT` is set.
    pub fn var_create(&mut self, name: impl Into<String>, flags: u32) {
        let name = name.into();
        let value = if (flags & var_flags::DOINHERIT) != 0 {
            self.inherited
                .get(&name)
                .cloned()
                .unwrap_or_else(|| VoutVariable::default_for_flags(flags))
        } else {
            VoutVariable::default_for_flags(flags)
        };
        self.vars.insert(
            name,
            VoutVariable {
                flags,
                value,
                text: None,
                choices: Vec::new(),
            },
        );
    }

    /// Sets the display text for a variable (`VLC_VAR_SETTEXT`).
    pub fn var_set_text(&mut self, name: &str, text: impl Into<String>) {
        if let Some(var) = self.vars.get_mut(name) {
            var.text = Some(text.into());
        }
    }

    /// Adds a choice entry to a variable (`VLC_VAR_ADDCHOICE`).
    pub fn var_add_choice(&mut self, name: &str, value: VlcValue, label: impl Into<String>) {
        if let Some(var) = self.vars.get_mut(name) {
            var.choices.push(VoutVarChoice {
                value,
                label: label.into(),
            });
        }
    }

    /// Returns a read-only reference to a variable.
    pub fn var_get(&self, name: &str) -> Option<&VoutVariable> {
        self.vars.get(name)
    }

    /// Returns an integer variable value (`var_GetInteger`).
    pub fn var_get_integer(&self, name: &str) -> VlcResult<i64> {
        match self.vars.get(name).map(|v| &v.value) {
            Some(VlcValue::Int(i)) => Ok(*i),
            Some(_) => Err(VlcError::BadVar),
            None => Err(VlcError::NoVar),
        }
    }

    /// Inherits a boolean option (`var_InheritBool`).
    pub fn var_inherit_bool(&self, name: &str) -> bool {
        if let Some(VlcValue::Bool(b)) = self.inherited.get(name) {
            return *b;
        }
        if let Some(var) = self.vars.get(name) {
            if let VlcValue::Bool(b) = var.value {
                return b;
            }
        }
        false
    }

    /// Inherits an integer option (`var_InheritInteger`).
    pub fn var_inherit_integer(&self, name: &str) -> i64 {
        if let Some(VlcValue::Int(i)) = self.inherited.get(name) {
            return *i;
        }
        if let Some(var) = self.vars.get(name) {
            if let VlcValue::Int(i) = var.value {
                return i;
            }
        }
        0
    }

    /// Inherits a non-empty string option (`var_InheritString` / `var_CreateGetNonEmptyString`).
    pub fn var_inherit_non_empty_string(&self, name: &str) -> Option<String> {
        if let Some(VlcValue::String(s)) = self.inherited.get(name) {
            if !s.is_empty() {
                return Some(s.clone());
            }
        }
        if let Some(var) = self.vars.get(name) {
            if let VlcValue::String(s) = &var.value {
                if !s.is_empty() {
                    return Some(s.clone());
                }
            }
        }
        None
    }

    /// Implements `var_InheritFit`: returns `VlcVideoFitting::Smaller` for `None` or unknown values.
    pub fn var_inherit_fit(&self) -> VlcVideoFitting {
        let v = self.var_inherit_integer("fit");
        match VlcVideoFitting::from_i64(v) {
            Some(
                fit @ (VlcVideoFitting::Smaller
                | VlcVideoFitting::Larger
                | VlcVideoFitting::Width
                | VlcVideoFitting::Height),
            ) => fit,
            _ => VlcVideoFitting::Smaller,
        }
    }

    /// Adds comma-separated custom ratios as string choices (`AddCustomRatios`).
    pub fn add_custom_ratios(&mut self, var_name: &str, list: &str) {
        if list.is_empty() {
            return;
        }
        for item in list.split(',') {
            self.var_add_choice(var_name, VlcValue::String(item.to_string()), item);
        }
    }

    /// Creates all vout object variables and populates preset choices (`vout_CreateVars`).
    pub fn vout_create_vars(&mut self) {
        self.var_create("snapshot-num", var_flags::INTEGER);
        let _ = self.var_set_no_trigger("snapshot-num", VlcValue::Int(1));

        self.var_create("width", var_flags::INTEGER | var_flags::DOINHERIT);
        self.var_create("height", var_flags::INTEGER | var_flags::DOINHERIT);
        self.var_create("align", var_flags::INTEGER | var_flags::DOINHERIT);
        self.var_create(
            "mouse-hide-timeout",
            var_flags::INTEGER | var_flags::DOINHERIT,
        );

        self.var_create(
            "autoscale",
            var_flags::BOOL | var_flags::DOINHERIT | var_flags::ISCOMMAND,
        );

        self.var_create(
            "zoom",
            var_flags::FLOAT | var_flags::ISCOMMAND | var_flags::DOINHERIT,
        );
        self.var_set_text("zoom", "Zoom");
        for &(value, label) in ZOOM_VALUES {
            self.var_add_choice("zoom", VlcValue::Float(value as f32), label);
        }

        self.var_create(
            "video-stereo-mode",
            var_flags::INTEGER | var_flags::DOINHERIT,
        );
        self.var_set_text("video-stereo-mode", "video-stereo-output");
        for &(mode, label) in STEREO_3D_OUTPUT_FORMAT_VALUES {
            self.var_add_choice("video-stereo-mode", VlcValue::Int(mode.as_i64()), label);
        }

        self.var_create("crop-left", var_flags::INTEGER | var_flags::ISCOMMAND);
        self.var_create("crop-top", var_flags::INTEGER | var_flags::ISCOMMAND);
        self.var_create("crop-right", var_flags::INTEGER | var_flags::ISCOMMAND);
        self.var_create("crop-bottom", var_flags::INTEGER | var_flags::ISCOMMAND);

        self.var_create(
            "crop",
            var_flags::STRING | var_flags::ISCOMMAND | var_flags::DOINHERIT,
        );
        self.var_set_text("crop", "Crop");
        for &(value, label) in CROP_VALUES {
            self.var_add_choice("crop", VlcValue::String(value.to_string()), label);
        }
        if let Some(custom_crop) = self.var_inherit_non_empty_string("custom-crop-ratios") {
            self.var_create("custom-crop-ratios", var_flags::STRING | var_flags::DOINHERIT);
            self.add_custom_ratios("crop", &custom_crop);
        }

        self.var_create("monitor-par", var_flags::STRING | var_flags::DOINHERIT);

        self.var_create(
            "aspect-ratio",
            var_flags::STRING | var_flags::ISCOMMAND | var_flags::DOINHERIT,
        );
        self.var_set_text("aspect-ratio", "Aspect ratio");
        for &(value, label) in ASPECT_RATIO_VALUES {
            self.var_add_choice("aspect-ratio", VlcValue::String(value.to_string()), label);
        }
        if let Some(custom_ar) = self.var_inherit_non_empty_string("custom-aspect-ratios") {
            self.var_create(
                "custom-aspect-ratios",
                var_flags::STRING | var_flags::DOINHERIT,
            );
            self.add_custom_ratios("aspect-ratio", &custom_ar);
        }

        self.var_create(
            "fit",
            var_flags::INTEGER | var_flags::ISCOMMAND | var_flags::DOINHERIT,
        );
        self.var_set_text("fit", "Fit Mode");
        for &(fit, label) in FIT_VALUES {
            self.var_add_choice("fit", VlcValue::Int(fit.as_i64()), label);
        }

        self.var_create(
            "video-on-top",
            var_flags::BOOL | var_flags::DOINHERIT | var_flags::ISCOMMAND,
        );
        self.var_set_text("video-on-top", "Always on top");

        self.var_create("video-wallpaper", var_flags::BOOL | var_flags::DOINHERIT);
        self.var_create("video-deco", var_flags::BOOL | var_flags::DOINHERIT);

        self.var_create(
            "fullscreen",
            var_flags::BOOL | var_flags::DOINHERIT | var_flags::ISCOMMAND,
        );
        self.var_set_text("fullscreen", "Fullscreen");

        self.var_create("video-snapshot", var_flags::VOID | var_flags::ISCOMMAND);
        self.var_set_text("video-snapshot", "Snapshot");

        self.var_create(
            "video-filter",
            var_flags::STRING | var_flags::DOINHERIT | var_flags::ISCOMMAND,
        );
        self.var_create(
            "sub-source",
            var_flags::STRING | var_flags::DOINHERIT | var_flags::ISCOMMAND,
        );
        self.var_create(
            "sub-filter",
            var_flags::STRING | var_flags::DOINHERIT | var_flags::ISCOMMAND,
        );
        self.var_create(
            "sub-margin",
            var_flags::INTEGER | var_flags::DOINHERIT | var_flags::ISCOMMAND,
        );
        self.var_create(
            "secondary-sub-margin",
            var_flags::INTEGER | var_flags::DOINHERIT | var_flags::ISCOMMAND,
        );
        self.active_callbacks
            .insert("secondary-sub-margin".to_string());

        self.var_create("mouse-button-down", var_flags::INTEGER);
        self.var_create("mouse-moved", var_flags::COORDS);

        self.var_create("viewpoint-moved", var_flags::ADDRESS);
        self.var_create("viewpoint", var_flags::ADDRESS);
        self.var_create("viewpoint-changeable", var_flags::BOOL);

        self.var_create(
            "spu-fill",
            var_flags::INTEGER | var_flags::DOINHERIT | var_flags::ISCOMMAND,
        );

        self.var_create("override-projection", var_flags::BOOL);
        let _ = self.var_set_no_trigger("override-projection", VlcValue::Bool(false));

        self.var_create("projection-mode", var_flags::INTEGER | var_flags::DOINHERIT);
    }

    /// Registers vout interface callbacks (`vout_IntfInit`).
    pub fn vout_intf_init(&mut self) {
        for &name in INTF_CALLBACK_VARS {
            self.active_callbacks.insert(name.to_string());
        }
    }

    /// Re-triggers persistent state callbacks (`vout_IntfReinit`).
    pub fn vout_intf_reinit(&mut self) -> VlcResult<()> {
        for &name in INTF_REINIT_VARS {
            self.var_trigger_callback(name)?;
        }
        Ok(())
    }

    /// Unregisters all vout interface callbacks (`vout_IntfDeinit`).
    pub fn vout_intf_deinit(&mut self) {
        self.active_callbacks.remove("secondary-sub-margin");
        for &name in INTF_CALLBACK_VARS {
            self.active_callbacks.remove(name);
        }
    }

    /// Returns `true` if the named callback is currently registered.
    pub fn has_callback(&self, name: &str) -> bool {
        self.active_callbacks.contains(name)
    }

    fn var_set_no_trigger(&mut self, name: &str, value: VlcValue) -> VlcResult<VlcValue> {
        let var = self.vars.get_mut(name).ok_or(VlcError::NoVar)?;
        let prev = var.value.clone();
        var.value = value;
        Ok(prev)
    }

    /// Updates a variable and dispatches its registered callback (`var_SetChecked`).
    pub fn var_set(&mut self, name: &str, value: VlcValue) -> VlcResult<()> {
        let prev = self.var_set_no_trigger(name, value.clone())?;
        if self.active_callbacks.contains(name) {
            self.dispatch_callback(name, &prev, &value)?;
        }
        Ok(())
    }

    /// Updates the pending viewpoint and dispatches the `"viewpoint"` callback if registered.
    pub fn set_viewpoint(&mut self, viewpoint: VlcViewpoint) -> VlcResult<()> {
        self.pending_viewpoint = Some(viewpoint);
        if self.active_callbacks.contains("viewpoint") {
            self.dispatch_callback("viewpoint", &VlcValue::Void, &VlcValue::Void)?;
        }
        Ok(())
    }

    /// Triggers a callback with `oldval == newval` (`var_TriggerCallback`).
    pub fn var_trigger_callback(&mut self, name: &str) -> VlcResult<()> {
        let cur = self
            .vars
            .get(name)
            .ok_or(VlcError::NoVar)?
            .value
            .clone();
        if self.active_callbacks.contains(name) {
            self.dispatch_callback(name, &cur, &cur)?;
        }
        Ok(())
    }

    fn dispatch_callback(
        &mut self,
        name: &str,
        prev: &VlcValue,
        cur: &VlcValue,
    ) -> VlcResult<()> {
        match name {
            "crop" => {
                let s = as_str(cur)?;
                match vout_parse_crop(s) {
                    Ok(crop) => self.backend.change_crop(&crop),
                    Err(_) => self.backend.log_err(&format!("Unknown crop format ({s})")),
                }
                Ok(())
            }
            "crop-left" | "crop-top" | "crop-right" | "crop-bottom" => {
                let left = self.var_get_integer("crop-left")? as u64;
                let top = self.var_get_integer("crop-top")? as u64;
                let right = self.var_get_integer("crop-right")? as u64;
                let bottom = self.var_get_integer("crop-bottom")? as u64;
                let buf = format!("{left}+{top}+{right}+{bottom}");
                self.var_set("crop", VlcValue::String(buf))
            }
            "aspect-ratio" => {
                let s = as_str(cur)?;
                if let Ok(ar) = vout_parse_display_aspect_ratio(s) {
                    self.backend.change_display_aspect_ratio(ar);
                }
                Ok(())
            }
            "autoscale" => {
                let enabled = as_bool(cur)?;
                let fit = if enabled {
                    self.var_inherit_fit()
                } else {
                    VlcVideoFitting::None
                };
                self.backend.change_display_fitting(fit);
                Ok(())
            }
            "fit" => {
                let raw = as_int(cur)?;
                let fit = VlcVideoFitting::from_i64(raw)
                    .ok_or_else(|| VlcError::InvalidArg(format!("Invalid fit value: {raw}")))?;
                self.backend.change_display_fitting(fit);
                Ok(())
            }
            "override-projection" => {
                let disabled = as_bool(cur)?;
                self.backend.osd_message(
                    VOUT_SPU_CHANNEL_OSD,
                    &format!("Projection: {}", if disabled { "disabled" } else { "enabled" }),
                );
                self.backend.toggle_projection(!disabled);
                Ok(())
            }
            "projection-mode" => {
                let cur_i = as_int(cur)?;
                let prev_i = as_int(prev).unwrap_or(cur_i);
                if cur_i != prev_i {
                    let label = VideoProjectionMode::osd_label(cur_i);
                    self.backend
                        .osd_message(VOUT_SPU_CHANNEL_OSD, &format!("Projection: {label}"));
                }
                if cur_i == -1 {
                    self.backend.reset_projection();
                    return Ok(());
                }
                let mode = VideoProjectionMode::from_i64(cur_i).ok_or_else(|| {
                    VlcError::Generic(format!("Invalid projection mode {cur_i}"))
                })?;
                self.backend.change_projection(mode);
                Ok(())
            }
            "zoom" => {
                let factor = as_float(cur)?;
                let num = if factor.is_finite() && factor >= 0.0 {
                    (1000.0_f64 * factor as f64) as u32
                } else {
                    0
                };
                self.backend.change_zoom(num, 1000);
                Ok(())
            }
            "video-stereo-mode" => {
                let raw = as_int(cur)?;
                let mode = VlcStereoscopicMode::from_i64(raw).ok_or_else(|| {
                    VlcError::InvalidArg(format!("Invalid stereo mode: {raw}"))
                })?;
                self.backend.control_change_stereo(mode);
                Ok(())
            }
            "video-on-top" => {
                let above = as_bool(cur)?;
                let state = if above {
                    VlcWindowState::Above
                } else {
                    VlcWindowState::Normal
                };
                self.backend.change_window_state(state);
                Ok(())
            }
            "video-wallpaper" => {
                let wallpaper = as_bool(cur)?;
                if wallpaper {
                    self.backend.change_window_state(VlcWindowState::Below);
                    self.backend.change_fullscreen(None);
                } else {
                    let _ = self.var_trigger_callback("fullscreen");
                    let _ = self.var_trigger_callback("video-on-top");
                }
                Ok(())
            }
            "fullscreen" => {
                if as_bool(cur)? {
                    self.backend.change_fullscreen(None);
                } else {
                    self.backend.change_windowed();
                }
                Ok(())
            }
            "video-snapshot" => {
                self.vout_save_snapshot();
                Ok(())
            }
            "video-filter" => {
                self.backend.control_change_filters(as_str(cur)?);
                Ok(())
            }
            "sub-source" => {
                self.backend.control_change_sub_sources(as_str(cur)?);
                Ok(())
            }
            "sub-filter" => {
                self.backend.control_change_sub_filters(as_str(cur)?);
                Ok(())
            }
            "sub-margin" => {
                let margin = as_int(cur)? as i32;
                self.backend
                    .change_spu_channel_margin(VlcVoutOrder::Primary, margin);
                Ok(())
            }
            "secondary-sub-margin" => {
                let margin = as_int(cur)? as i32;
                self.backend
                    .change_spu_channel_margin(VlcVoutOrder::Secondary, margin);
                Ok(())
            }
            "viewpoint" => {
                if let Some(vp) = self.pending_viewpoint {
                    self.backend.change_viewpoint(&vp);
                }
                Ok(())
            }
            _ => Err(VlcError::NoVar),
        }
    }

    /// Injects a snapshot PIP subpicture into the vout (`VoutSnapshotPip`).
    pub fn vout_snapshot_pip(&mut self, pic: SnapshotPicture) -> VlcResult<()> {
        let start = self.backend.now();
        let stop = start + vlc_tick_from_sec(4);
        let subpic = VoutSubpicturePip {
            chroma: VLC_CODEC_YUVA,
            channel: 0,
            start,
            stop,
            ephemer: true,
            fade: true,
            original_picture_width: pic.width.saturating_mul(4),
            original_picture_height: pic.height.saturating_mul(4),
            picture: pic,
        };
        self.backend.put_subpicture(subpic);
        Ok(())
    }

    /// Displays the snapshot filename OSD and optional PIP preview (`VoutOsdSnapshot`).
    pub fn vout_osd_snapshot(&mut self, pic: SnapshotPicture, filename: &str) {
        self.backend
            .log_debug(&format!("snapshot taken ({filename})"));
        self.backend.osd_message(VOUT_SPU_CHANNEL_OSD, filename);

        if self.var_inherit_bool("snapshot-preview")
            && self.vout_snapshot_pip(pic).is_err()
        {
            self.backend.log_warn("Failed to display snapshot");
        }
    }

    /// Captures and saves a snapshot (`VoutSaveSnapshot`).
    pub fn vout_save_snapshot(&mut self) {
        let format = self.var_inherit_non_empty_string("snapshot-format");
        let prefix_fmt = self.var_inherit_non_empty_string("snapshot-prefix");

        let Ok((image, picture)) = self
            .backend
            .get_snapshot(format.as_deref(), vlc_tick_from_ms(500))
        else {
            return;
        };

        let path = match self.var_inherit_non_empty_string("snapshot-path") {
            Some(p) => p,
            None => match self.backend.snapshot_get_directory() {
                Ok(dir) => dir,
                Err(_) => {
                    self.backend.log_err("no path specified for snapshots");
                    return;
                }
            },
        };

        let cfg = VoutSnapshotSaveCfg {
            is_sequential: self.var_inherit_bool("snapshot-sequential"),
            sequence: self.var_get_integer("snapshot-num").unwrap_or(1),
            path,
            format,
            prefix_fmt,
        };

        let Ok((filename, sequence)) = self.backend.snapshot_save_image(&image, &cfg) else {
            return;
        };

        if cfg.is_sequential {
            let _ = self.var_set("snapshot-num", VlcValue::Int(sequence + 1));
        }

        self.vout_osd_snapshot(picture, &filename);
        self.backend
            .set_instance_var_string("snapshot-file", &filename);
    }
}

fn as_bool(v: &VlcValue) -> VlcResult<bool> {
    match v {
        VlcValue::Bool(b) => Ok(*b),
        _ => Err(VlcError::BadVar),
    }
}

fn as_int(v: &VlcValue) -> VlcResult<i64> {
    match v {
        VlcValue::Int(i) => Ok(*i),
        _ => Err(VlcError::BadVar),
    }
}

fn as_float(v: &VlcValue) -> VlcResult<f32> {
    match v {
        VlcValue::Float(f) => Ok(*f),
        _ => Err(VlcError::BadVar),
    }
}

fn as_str(v: &VlcValue) -> VlcResult<&str> {
    match v {
        VlcValue::String(s) => Ok(s.as_str()),
        _ => Err(VlcError::BadVar),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_crop_all_formats() {
        assert_eq!(vout_parse_crop(""), Ok(VoutCrop::None));
        assert_eq!(vout_parse_crop("0:0"), Ok(VoutCrop::None));
        assert_eq!(vout_parse_crop("16:0"), Ok(VoutCrop::None));
        assert_eq!(
            vout_parse_crop("16:9"),
            Ok(VoutCrop::Ratio(VlcRational::new(16, 9)))
        );
        assert_eq!(
            vout_parse_crop("640x480+10+20"),
            Ok(VoutCrop::Window {
                x: 10,
                y: 20,
                width: 640,
                height: 480,
            })
        );
        assert_eq!(
            vout_parse_crop("12+24+36+48"),
            Ok(VoutCrop::Border {
                left: 12,
                right: 36,
                top: 24,
                bottom: 48,
            })
        );
        // Float ratio via 24-bit fixed-point GCD reduction (2.5:1 == 5:2)
        assert_eq!(
            vout_parse_crop("2.5:1"),
            Ok(VoutCrop::Ratio(VlcRational::new(5, 2)))
        );
        assert!(vout_parse_crop("invalid").is_err());

        // Cross-multiplied ratio equality
        let a = VoutCrop::Ratio(VlcRational::new(16, 9));
        let b = VoutCrop::Ratio(VlcRational::new(32, 18));
        assert!(a.vout_crop_equal(&b));
    }

    #[test]
    fn parse_display_aspect_ratio_variants() {
        assert_eq!(
            vout_parse_display_aspect_ratio(""),
            Ok(VLC_DAR_FROM_SOURCE)
        );
        assert!(vlc_dar_is_from_source(
            vout_parse_display_aspect_ratio("").unwrap()
        ));
        assert_eq!(
            vout_parse_display_aspect_ratio("fill"),
            Ok(VLC_DAR_FILL_DISPLAY)
        );
        assert!(vlc_dar_is_fill_display(
            vout_parse_display_aspect_ratio("fill").unwrap()
        ));
        assert_eq!(
            vout_parse_display_aspect_ratio("239:100"),
            Ok(VlcRational::new(239, 100))
        );
        assert_eq!(
            vout_parse_display_aspect_ratio("0:0"),
            Ok(VlcRational::new(0, 0))
        );
        assert!(vout_parse_display_aspect_ratio("16:0").is_err());
        assert!(vout_parse_display_aspect_ratio("0:9").is_err());
        assert!(vout_parse_display_aspect_ratio("bad").is_err());
    }

    #[test]
    fn vars_inherit_fit_and_callbacks() {
        let mut intf = VoutInterface::default();
        intf.set_inherited("fit", VlcValue::Int(VlcVideoFitting::None.as_i64()));
        intf.set_inherited(
            "custom-crop-ratios",
            VlcValue::String("2:1,3:2".to_string()),
        );
        intf.vout_create_vars();
        intf.vout_intf_init();

        // VLC_VIDEO_FIT_NONE falls back to Smaller in var_InheritFit
        assert_eq!(intf.var_inherit_fit(), VlcVideoFitting::Smaller);
        intf.var_set("autoscale", VlcValue::Bool(true)).unwrap();
        assert_eq!(intf.backend.fit, VlcVideoFitting::Smaller);
        intf.var_set("autoscale", VlcValue::Bool(false)).unwrap();
        assert_eq!(intf.backend.fit, VlcVideoFitting::None);

        // Custom crop ratios appended after built-in crop choices
        let crop_choices = &intf.var_get("crop").unwrap().choices;
        assert_eq!(crop_choices.len(), CROP_VALUES.len() + 2);
        assert_eq!(crop_choices.last().unwrap().label, "3:2");

        // Crop border callbacks compose "l+t+r+b" into "crop"
        intf.var_set("crop-left", VlcValue::Int(10)).unwrap();
        intf.var_set("crop-top", VlcValue::Int(20)).unwrap();
        intf.var_set("crop-right", VlcValue::Int(30)).unwrap();
        intf.var_set("crop-bottom", VlcValue::Int(40)).unwrap();
        assert_eq!(
            intf.backend.crop,
            VoutCrop::Border {
                left: 10,
                top: 20,
                right: 30,
                bottom: 40,
            }
        );

        // Projection callbacks + OSD + invalid projection error
        intf.var_set(
            "projection-mode",
            VlcValue::Int(VideoProjectionMode::EQUIRECTANGULAR_ID),
        )
        .unwrap();
        assert_eq!(
            intf.backend.projection_mode,
            VideoProjectionMode::Equirectangular
        );
        assert!(intf.var_set("projection-mode", VlcValue::Int(999)).is_err());

        // Deinit removes callbacks
        intf.vout_intf_deinit();
        assert!(!intf.has_callback("crop"));
        assert!(!intf.has_callback("secondary-sub-margin"));
    }

    #[test]
    fn snapshot_save_osd_and_pip() {
        let mut intf = VoutInterface::default();
        intf.set_inherited("snapshot-sequential", VlcValue::Bool(true));
        intf.set_inherited("snapshot-preview", VlcValue::Bool(true));
        intf.backend.clock_now = vlc_tick_from_sec(10);
        intf.backend.next_snapshot_frame = Some((
            VlcFrame::new(vec![1, 2, 3, 4]),
            SnapshotPicture {
                width: 320,
                height: 180,
                frame: VlcFrame::new(vec![0; 16]),
            },
        ));
        intf.vout_create_vars();
        intf.vout_intf_init();

        intf.var_set("video-snapshot", VlcValue::Void).unwrap();

        assert_eq!(intf.var_get_integer("snapshot-num"), Ok(2));
        assert_eq!(intf.backend.saved_snapshots.len(), 1);
        assert_eq!(
            intf.backend.instance_vars.get("snapshot-file").map(String::as_str),
            Some("/tmp/vlcsnap-00001.png")
        );
        assert_eq!(intf.backend.subpictures.len(), 1);
        let pip = &intf.backend.subpictures[0];
        assert_eq!(pip.chroma, VLC_CODEC_YUVA);
        assert_eq!(pip.start, vlc_tick_from_sec(10));
        assert_eq!(pip.stop, vlc_tick_from_sec(14));
        assert_eq!(pip.original_picture_width, 320 * 4);
        assert_eq!(pip.original_picture_height, 180 * 4);
        assert!(pip.ephemer && pip.fade);
    }
}
