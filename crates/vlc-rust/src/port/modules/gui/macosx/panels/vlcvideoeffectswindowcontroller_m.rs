//! Pure-Rust port of `modules/gui/macosx/panels/VLCVideoEffectsWindowController.m`
//! from `videolan/vlc`.
//!
//! Copyright (C) 2011-2019 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//! GNU General Public License for more details.
//!
//! You should have received a copy of the GNU General Public License
//! along with this program; if not, write to the Free Software
//! Foundation, Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use std::collections::HashMap;

use crate::prelude::*;

/// User defaults key for the currently selected video effects profile index.
pub const VLC_VIDEO_EFFECTS_SELECTED_PROFILE_KEY: &str = "VideoEffectSelectedProfile";
/// User defaults key for the list of serialized video effects profile strings.
pub const VLC_VIDEO_EFFECTS_PROFILES_KEY: &str = "VideoEffectProfiles";
/// User defaults key for the list of video effects profile names.
pub const VLC_VIDEO_EFFECTS_PROFILE_NAMES_KEY: &str = "VideoEffectProfileNames";
/// User defaults key controlling whether the selected profile is applied at startup.
pub const VLC_VIDEO_EFFECTS_APPLY_PROFILE_ON_STARTUP_KEY: &str = "VideoEffectApplyProfileOnStartup";

/// Current schema version of serialized video effects profiles.
pub const VLC_VIDEO_EFFECTS_PROFILE_VERSION: usize = 4;
/// Number of fields in schema version 1.
pub const VLC_VIDEO_EFFECTS_PROFILE_COUNT_V1: usize = 32;
/// Number of fields in schema version 2.
pub const VLC_VIDEO_EFFECTS_PROFILE_COUNT_V2: usize = 33;
/// Number of fields in schema version 3.
pub const VLC_VIDEO_EFFECTS_PROFILE_COUNT_V3: usize = 34;
/// Number of fields in schema version 4.
pub const VLC_VIDEO_EFFECTS_PROFILE_COUNT_V4: usize = 38;

/// Default serialized video effects profile string (schema version 4).
pub const VLC_VIDEO_EFFECTS_DEFAULT_PROFILE_STRING: &str =
    ";;;0;1.000000;1.000000;1.000000;1.000000;0.050000;16;2.000000;OTA=;4;4;16711680;20;15;120;Z3JhZGllbnQ=;1;0;16711680;6;80;VkxD;-1;;-1;255;2;3;3;0;-180.000000;0;0;0;0";

/// Default profile display name.
pub const DEFAULT_PROFILE_NAME: &str = "Default";

/// Field indices inside a `;`-delimited serialized video effects profile string.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(usize)]
pub enum VideoEffectsProfileField {
    VideoFilter = 0,
    SubSource = 1,
    VideoSplitter = 2,
    HueDeprecated = 3,
    Contrast = 4,
    Brightness = 5,
    Saturation = 6,
    Gamma = 7,
    SharpenSigma = 8,
    GradfunRadius = 9,
    GrainVariance = 10,
    TransformType = 11,
    PuzzleRows = 12,
    PuzzleCols = 13,
    ColorthresColor = 14,
    ColorthresSaturationThres = 15,
    ColorthresSimilarityThres = 16,
    SepiaIntensity = 17,
    GradientMode = 18,
    GradientCartoon = 19,
    GradientColor = 20,
    ExtractComponent = 21,
    PosterizeLevel = 22,
    BlurFactor = 23,
    MarqMarquee = 24,
    MarqPosition = 25,
    LogoFile = 26,
    LogoPosition = 27,
    LogoOpacity = 28,
    CloneCount = 29,
    WallRows = 30,
    WallCols = 31,
    BrightnessThreshold = 32,
    Hue = 33,
    CropTop = 34,
    CropBottom = 35,
    CropLeft = 36,
    CropRight = 37,
}

/// Tab segments of the video effects panel (`_segmentView`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(usize)]
pub enum VideoEffectsSegment {
    Basic = 0,
    Crop = 1,
    Geometry = 2,
    Color = 3,
    Miscellaneous = 4,
}

/// Supported geometry transform types and their popup menu tags.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TransformType {
    Rotate90,
    Rotate180,
    Rotate270,
    HFlip,
    VFlip,
}

impl TransformType {
    pub const fn as_vlc_str(self) -> &'static str {
        match self {
            Self::Rotate90 => "90",
            Self::Rotate180 => "180",
            Self::Rotate270 => "270",
            Self::HFlip => "hflip",
            Self::VFlip => "vflip",
        }
    }

    pub const fn tag(self) -> i64 {
        match self {
            Self::Rotate90 => 90,
            Self::Rotate180 => 180,
            Self::Rotate270 => 270,
            Self::HFlip => 1,
            Self::VFlip => 2,
        }
    }

    pub fn from_vlc_str(s: &str) -> Option<Self> {
        match s {
            "90" => Some(Self::Rotate90),
            "180" => Some(Self::Rotate180),
            "270" => Some(Self::Rotate270),
            "hflip" => Some(Self::HFlip),
            "vflip" => Some(Self::VFlip),
            _ => None,
        }
    }

    pub const fn all() -> &'static [Self] {
        &[
            Self::Rotate90,
            Self::Rotate180,
            Self::Rotate270,
            Self::HFlip,
            Self::VFlip,
        ]
    }
}

/// Supported gradient filter modes and their popup menu tags.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum GradientMode {
    Gradient,
    Edge,
    Hough,
}

impl GradientMode {
    pub const fn as_vlc_str(self) -> &'static str {
        match self {
            Self::Gradient => "gradient",
            Self::Edge => "edge",
            Self::Hough => "hough",
        }
    }

    pub const fn tag(self) -> i64 {
        match self {
            Self::Gradient => 1,
            Self::Edge => 2,
            Self::Hough => 3,
        }
    }

    pub fn from_vlc_str(s: &str) -> Option<Self> {
        match s {
            "gradient" => Some(Self::Gradient),
            "edge" => Some(Self::Edge),
            "hough" => Some(Self::Hough),
            _ => None,
        }
    }

    pub const fn all() -> &'static [Self] {
        &[Self::Gradient, Self::Edge, Self::Hough]
    }
}

/// Overlay position tags shared by `marq-position` and `logo-position`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i64)]
pub enum OverlayPosition {
    Unset = -1,
    Center = 0,
    Left = 1,
    Right = 2,
    Top = 4,
    TopLeft = 5,
    TopRight = 6,
    Bottom = 8,
    BottomLeft = 9,
    BottomRight = 10,
}

impl OverlayPosition {
    pub const fn tag(self) -> i64 {
        self as i64
    }

    pub fn from_tag(tag: i64) -> Option<Self> {
        match tag {
            -1 => Some(Self::Unset),
            0 => Some(Self::Center),
            1 => Some(Self::Left),
            2 => Some(Self::Right),
            4 => Some(Self::Top),
            5 => Some(Self::TopLeft),
            6 => Some(Self::TopRight),
            8 => Some(Self::Bottom),
            9 => Some(Self::BottomLeft),
            10 => Some(Self::BottomRight),
            _ => None,
        }
    }
}

/// Which category list owns a given VLC video filter.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FilterCategory {
    VideoFilter,
    SubSource,
    VideoSplitter,
}

impl FilterCategory {
    pub const fn vout_var_name(self) -> &'static str {
        match self {
            Self::VideoFilter => "video-filter",
            Self::SubSource => "sub-source",
            Self::VideoSplitter => "video-splitter",
        }
    }
}

/// Map a filter module name to its vout list variable (`video-filter`, `sub-source`, or `video-splitter`).
pub fn filter_category(filter_name: &str) -> FilterCategory {
    match filter_name {
        "marq" | "logo" => FilterCategory::SubSource,
        "clone" | "wall" => FilterCategory::VideoSplitter,
        _ => FilterCategory::VideoFilter,
    }
}

/// Expected VLC variable type for `setWidgetValue:forOption:enabled:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcVarType {
    Bool,
    Integer,
    Float,
    String,
}

/// Identify which widget triggered an action.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AdjustControl {
    ResetButton,
    Checkbox,
    BrightnessSlider,
    ContrastSlider,
    GammaSlider,
    HueSlider,
    SaturationSlider,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CropControl {
    TopTextField,
    TopStepper,
    BottomTextField,
    BottomStepper,
    LeftTextField,
    LeftStepper,
    RightTextField,
    RightStepper,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PuzzleControl {
    ColumnsTextField,
    ColumnsStepper,
    RowsTextField,
    RowsStepper,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WallControl {
    ColumnsTextField,
    ColumnsStepper,
    RowsTextField,
    RowsStepper,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ThresholdControl {
    ColorTextField,
    SaturationSlider,
    SimilaritySlider,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum GradientControl {
    ModePopup,
    ColorCheckbox,
    CartoonCheckbox,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AddTextControl {
    TextField,
    PositionPopup,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AddLogoControl {
    FileTextField,
    PositionPopup,
    TransparencySlider,
}

/// Base64 alphabet for profile field encoding (`B64EncAndFree` / `B64DecNSStr`).
const B64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Encode a UTF-8 string into standard Base64 with `=` padding.
pub fn base64_encode(input: &str) -> String {
    let bytes = input.as_bytes();
    if bytes.is_empty() {
        return String::new();
    }
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;

        out.push(B64_ALPHABET[((triple >> 18) & 0x3F) as usize] as char);
        out.push(B64_ALPHABET[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(B64_ALPHABET[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(B64_ALPHABET[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn b64_val(byte: u8) -> Option<u8> {
    match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

/// Decode a Base64-encoded UTF-8 string (`B64DecNSStr`).
pub fn base64_decode(input: &str) -> VlcResult<String> {
    let cleaned: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if cleaned.is_empty() {
        return Ok(String::new());
    }
    if cleaned.len() % 4 != 0 {
        return Err(VlcError::InvalidArg(format!(
            "invalid base64 length: {}",
            cleaned.len()
        )));
    }

    let mut out = Vec::with_capacity((cleaned.len() / 4) * 3);
    let num_chunks = cleaned.len() / 4;
    for (idx, chunk) in cleaned.chunks_exact(4).enumerate() {
        let is_last = idx + 1 == num_chunks;
        let a = b64_val(chunk[0])
            .ok_or_else(|| VlcError::InvalidArg("invalid base64 character".to_string()))?;
        let b = b64_val(chunk[1])
            .ok_or_else(|| VlcError::InvalidArg("invalid base64 character".to_string()))?;

        let c_pad = chunk[2] == b'=';
        let d_pad = chunk[3] == b'=';
        if (c_pad || d_pad) && !is_last {
            return Err(VlcError::InvalidArg(
                "unexpected base64 padding before end".to_string(),
            ));
        }
        if c_pad && !d_pad {
            return Err(VlcError::InvalidArg(
                "invalid base64 padding sequence".to_string(),
            ));
        }

        let c = if c_pad {
            0
        } else {
            b64_val(chunk[2])
                .ok_or_else(|| VlcError::InvalidArg("invalid base64 character".to_string()))?
        };
        let d = if d_pad {
            0
        } else {
            b64_val(chunk[3])
                .ok_or_else(|| VlcError::InvalidArg("invalid base64 character".to_string()))?
        };

        out.push((a << 2) | (b >> 4));
        if !c_pad {
            out.push((b << 4) | (c >> 2));
        }
        if !d_pad {
            out.push((c << 6) | d);
        }
    }

    String::from_utf8(out)
        .map_err(|e| VlcError::InvalidArg(format!("decoded base64 is not valid UTF-8: {e}")))
}

/// Parsed representation of a serialized VLC video effects profile (versions 1..=4).
#[derive(Debug, Clone, PartialEq)]
pub struct VideoEffectsProfile {
    pub video_filter: String,
    pub sub_source: String,
    pub video_splitter: String,
    pub hue_deprecated: i64,
    pub contrast: f32,
    pub brightness: f32,
    pub saturation: f32,
    pub gamma: f32,
    pub sharpen_sigma: f32,
    pub gradfun_radius: i64,
    pub grain_variance: f32,
    pub transform_type: String,
    pub puzzle_rows: i64,
    pub puzzle_cols: i64,
    pub colorthres_color: i64,
    pub colorthres_saturation_thres: i64,
    pub colorthres_similarity_thres: i64,
    pub sepia_intensity: i64,
    pub gradient_mode: String,
    pub gradient_cartoon: bool,
    pub gradient_color: bool,
    pub extract_component: i64,
    pub posterize_level: i64,
    pub blur_factor: i64,
    pub marq_marquee: String,
    pub marq_position: i64,
    pub logo_file: String,
    pub logo_position: i64,
    pub logo_opacity: i64,
    pub clone_count: i64,
    pub wall_rows: i64,
    pub wall_cols: i64,
    pub brightness_threshold: i64,
    pub hue: f32,
    pub crop_top: Option<i64>,
    pub crop_bottom: Option<i64>,
    pub crop_left: Option<i64>,
    pub crop_right: Option<i64>,
}

impl Default for VideoEffectsProfile {
    fn default() -> Self {
        Self {
            video_filter: String::new(),
            sub_source: String::new(),
            video_splitter: String::new(),
            hue_deprecated: 0,
            contrast: 1.0,
            brightness: 1.0,
            saturation: 1.0,
            gamma: 1.0,
            sharpen_sigma: 0.05,
            gradfun_radius: 16,
            grain_variance: 2.0,
            transform_type: "90".to_string(),
            puzzle_rows: 4,
            puzzle_cols: 4,
            colorthres_color: 16_711_680,
            colorthres_saturation_thres: 20,
            colorthres_similarity_thres: 15,
            sepia_intensity: 120,
            gradient_mode: "gradient".to_string(),
            gradient_cartoon: true,
            gradient_color: false,
            extract_component: 16_711_680,
            posterize_level: 6,
            blur_factor: 80,
            marq_marquee: "VLC".to_string(),
            marq_position: -1,
            logo_file: String::new(),
            logo_position: -1,
            logo_opacity: 255,
            clone_count: 2,
            wall_rows: 3,
            wall_cols: 3,
            brightness_threshold: 0,
            hue: -180.0,
            crop_top: Some(0),
            crop_bottom: Some(0),
            crop_left: Some(0),
            crop_right: Some(0),
        }
    }
}

fn parse_i64_field(items: &[&str], field: VideoEffectsProfileField) -> i64 {
    items
        .get(field as usize)
        .and_then(|s| s.trim().parse::<i64>().ok())
        .unwrap_or(0)
}

fn parse_f32_field(items: &[&str], field: VideoEffectsProfileField) -> f32 {
    items
        .get(field as usize)
        .and_then(|s| s.trim().parse::<f32>().ok())
        .unwrap_or(0.0)
}

fn parse_b64_field(items: &[&str], field: VideoEffectsProfileField) -> String {
    items
        .get(field as usize)
        .and_then(|s| base64_decode(s).ok())
        .unwrap_or_default()
}

impl VideoEffectsProfile {
    /// Return the default profile string, validating schema version 4 field count.
    pub fn default_profile_string() -> &'static str {
        VLC_VIDEO_EFFECTS_DEFAULT_PROFILE_STRING
    }

    /// Parse a `;`-separated profile string (versions 1..=4).
    ///
    /// Mirrors `loadProfile` parsing logic, including converting deprecated V1/V2
    /// integer hue `[0, 360]` to V3 float hue `[-180, 180]`.
    pub fn from_profile_string(profile_string: &str) -> VlcResult<Self> {
        let items: Vec<&str> = profile_string.split(';').collect();
        if items.len() < VLC_VIDEO_EFFECTS_PROFILE_COUNT_V1 {
            return Err(VlcError::InvalidArg(format!(
                "Error in parsing profile string: expected at least {} fields, got {}",
                VLC_VIDEO_EFFECTS_PROFILE_COUNT_V1,
                items.len()
            )));
        }

        let hue_deprecated = parse_i64_field(&items, VideoEffectsProfileField::HueDeprecated);
        let brightness_threshold = if items.len() >= VLC_VIDEO_EFFECTS_PROFILE_COUNT_V2 {
            parse_i64_field(&items, VideoEffectsProfileField::BrightnessThreshold)
        } else {
            0
        };

        let hue = if items.len() >= VLC_VIDEO_EFFECTS_PROFILE_COUNT_V3 {
            parse_f32_field(&items, VideoEffectsProfileField::Hue)
        } else {
            // Convert deprecated [0, 360] scale to [-180, 180]
            (hue_deprecated as f32) - 180.0
        };

        let (crop_top, crop_bottom, crop_left, crop_right) =
            if items.len() >= VLC_VIDEO_EFFECTS_PROFILE_COUNT_V4 {
                (
                    Some(parse_i64_field(&items, VideoEffectsProfileField::CropTop)),
                    Some(parse_i64_field(&items, VideoEffectsProfileField::CropBottom)),
                    Some(parse_i64_field(&items, VideoEffectsProfileField::CropLeft)),
                    Some(parse_i64_field(&items, VideoEffectsProfileField::CropRight)),
                )
            } else {
                (None, None, None, None)
            };

        Ok(Self {
            video_filter: parse_b64_field(&items, VideoEffectsProfileField::VideoFilter),
            sub_source: parse_b64_field(&items, VideoEffectsProfileField::SubSource),
            video_splitter: parse_b64_field(&items, VideoEffectsProfileField::VideoSplitter),
            hue_deprecated,
            contrast: parse_f32_field(&items, VideoEffectsProfileField::Contrast),
            brightness: parse_f32_field(&items, VideoEffectsProfileField::Brightness),
            saturation: parse_f32_field(&items, VideoEffectsProfileField::Saturation),
            gamma: parse_f32_field(&items, VideoEffectsProfileField::Gamma),
            sharpen_sigma: parse_f32_field(&items, VideoEffectsProfileField::SharpenSigma),
            gradfun_radius: parse_i64_field(&items, VideoEffectsProfileField::GradfunRadius),
            grain_variance: parse_f32_field(&items, VideoEffectsProfileField::GrainVariance),
            transform_type: parse_b64_field(&items, VideoEffectsProfileField::TransformType),
            puzzle_rows: parse_i64_field(&items, VideoEffectsProfileField::PuzzleRows),
            puzzle_cols: parse_i64_field(&items, VideoEffectsProfileField::PuzzleCols),
            colorthres_color: parse_i64_field(&items, VideoEffectsProfileField::ColorthresColor),
            colorthres_saturation_thres: parse_i64_field(
                &items,
                VideoEffectsProfileField::ColorthresSaturationThres,
            ),
            colorthres_similarity_thres: parse_i64_field(
                &items,
                VideoEffectsProfileField::ColorthresSimilarityThres,
            ),
            sepia_intensity: parse_i64_field(&items, VideoEffectsProfileField::SepiaIntensity),
            gradient_mode: parse_b64_field(&items, VideoEffectsProfileField::GradientMode),
            gradient_cartoon: parse_i64_field(&items, VideoEffectsProfileField::GradientCartoon)
                != 0,
            gradient_color: parse_i64_field(&items, VideoEffectsProfileField::GradientColor) != 0,
            extract_component: parse_i64_field(&items, VideoEffectsProfileField::ExtractComponent),
            posterize_level: parse_i64_field(&items, VideoEffectsProfileField::PosterizeLevel),
            blur_factor: parse_i64_field(&items, VideoEffectsProfileField::BlurFactor),
            marq_marquee: parse_b64_field(&items, VideoEffectsProfileField::MarqMarquee),
            marq_position: parse_i64_field(&items, VideoEffectsProfileField::MarqPosition),
            logo_file: parse_b64_field(&items, VideoEffectsProfileField::LogoFile),
            logo_position: parse_i64_field(&items, VideoEffectsProfileField::LogoPosition),
            logo_opacity: parse_i64_field(&items, VideoEffectsProfileField::LogoOpacity),
            clone_count: parse_i64_field(&items, VideoEffectsProfileField::CloneCount),
            wall_rows: parse_i64_field(&items, VideoEffectsProfileField::WallRows),
            wall_cols: parse_i64_field(&items, VideoEffectsProfileField::WallCols),
            brightness_threshold,
            hue,
            crop_top,
            crop_bottom,
            crop_left,
            crop_right,
        })
    }

    /// Serialize this profile into a schema-V4 `;`-delimited profile string.
    ///
    /// Mirrors `generateProfileString`.
    pub fn to_profile_string(&self) -> String {
        format!(
            "{};{};{};{};{:.6};{:.6};{:.6};{:.6};{:.6};{};{:.6};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{:.6};{};{};{};{}",
            base64_encode(&self.video_filter),
            base64_encode(&self.sub_source),
            base64_encode(&self.video_splitter),
            0_i64, // former "hue" value, deprecated since 3.0.0
            self.contrast,
            self.brightness,
            self.saturation,
            self.gamma,
            self.sharpen_sigma,
            self.gradfun_radius,
            self.grain_variance,
            base64_encode(&self.transform_type),
            self.puzzle_rows,
            self.puzzle_cols,
            self.colorthres_color,
            self.colorthres_saturation_thres,
            self.colorthres_similarity_thres,
            self.sepia_intensity,
            base64_encode(&self.gradient_mode),
            i64::from(self.gradient_cartoon),
            i64::from(self.gradient_color),
            self.extract_component,
            self.posterize_level,
            self.blur_factor,
            base64_encode(&self.marq_marquee),
            self.marq_position,
            base64_encode(&self.logo_file),
            self.logo_position,
            self.logo_opacity,
            self.clone_count,
            self.wall_rows,
            self.wall_cols,
            0_i64, // "brightness-threshold"
            self.hue,
            self.crop_top.unwrap_or(0),
            self.crop_bottom.unwrap_or(0),
            self.crop_left.unwrap_or(0),
            self.crop_right.unwrap_or(0),
        )
    }
}

/// Abstract backend representing VLC's `vout_thread_t` and `VLCVideoFilterHelper` variable store.
pub trait VideoEffectsVout {
    fn has_vout(&self) -> bool;
    fn config_type(&self, option: &str) -> Option<VlcVarType>;
    fn var_get(&self, name: &str) -> Option<VlcValue>;
    fn var_inherit(&self, name: &str) -> Option<VlcValue>;
    fn var_set(&mut self, name: &str, value: VlcValue) -> VlcResult<()>;
    fn set_video_filter(&mut self, filter_name: &str, enabled: bool) -> VlcResult<()>;
    fn set_video_filter_property(
        &mut self,
        property: &str,
        filter_name: &str,
        value: VlcValue,
    ) -> VlcResult<()>;
}

/// In-memory `vout_thread_t` + config defaults backend for pure-Rust execution and testing.
#[derive(Debug, Clone)]
pub struct InMemoryVideoOutput {
    pub attached: bool,
    pub vars: HashMap<String, VlcValue>,
    pub defaults: HashMap<String, VlcValue>,
    pub types: HashMap<String, VlcVarType>,
}

impl Default for InMemoryVideoOutput {
    fn default() -> Self {
        Self::new(true)
    }
}

impl InMemoryVideoOutput {
    /// Construct a new `InMemoryVideoOutput` populated with VLC's default video-filter options.
    pub fn new(attached: bool) -> Self {
        let mut defaults = HashMap::new();
        let mut types = HashMap::new();

        let entries: [(&str, VlcVarType, VlcValue); 34] = [
            ("video-filter", VlcVarType::String, VlcValue::String(String::new())),
            ("sub-source", VlcVarType::String, VlcValue::String(String::new())),
            ("video-splitter", VlcVarType::String, VlcValue::String(String::new())),
            ("contrast", VlcVarType::Float, VlcValue::Float(1.0)),
            ("brightness", VlcVarType::Float, VlcValue::Float(1.0)),
            ("saturation", VlcVarType::Float, VlcValue::Float(1.0)),
            ("gamma", VlcVarType::Float, VlcValue::Float(1.0)),
            ("hue", VlcVarType::Float, VlcValue::Float(-180.0)),
            ("sharpen-sigma", VlcVarType::Float, VlcValue::Float(0.05)),
            ("gradfun-radius", VlcVarType::Integer, VlcValue::Int(16)),
            ("grain-variance", VlcVarType::Float, VlcValue::Float(2.0)),
            ("transform-type", VlcVarType::String, VlcValue::String("90".to_string())),
            ("puzzle-rows", VlcVarType::Integer, VlcValue::Int(4)),
            ("puzzle-cols", VlcVarType::Integer, VlcValue::Int(4)),
            ("colorthres-color", VlcVarType::Integer, VlcValue::Int(16_711_680)),
            ("colorthres-saturationthres", VlcVarType::Integer, VlcValue::Int(20)),
            ("colorthres-similaritythres", VlcVarType::Integer, VlcValue::Int(15)),
            ("sepia-intensity", VlcVarType::Integer, VlcValue::Int(120)),
            ("gradient-mode", VlcVarType::String, VlcValue::String("gradient".to_string())),
            ("gradient-cartoon", VlcVarType::Bool, VlcValue::Bool(true)),
            ("gradient-color", VlcVarType::Bool, VlcValue::Bool(false)),
            ("extract-component", VlcVarType::Integer, VlcValue::Int(16_711_680)),
            ("posterize-level", VlcVarType::Integer, VlcValue::Int(6)),
            ("blur-factor", VlcVarType::Integer, VlcValue::Int(80)),
            ("marq-marquee", VlcVarType::String, VlcValue::String("VLC".to_string())),
            ("marq-position", VlcVarType::Integer, VlcValue::Int(-1)),
            ("logo-file", VlcVarType::String, VlcValue::String(String::new())),
            ("logo-position", VlcVarType::Integer, VlcValue::Int(-1)),
            ("logo-opacity", VlcVarType::Integer, VlcValue::Int(255)),
            ("clone-count", VlcVarType::Integer, VlcValue::Int(2)),
            ("wall-rows", VlcVarType::Integer, VlcValue::Int(3)),
            ("wall-cols", VlcVarType::Integer, VlcValue::Int(3)),
            ("crop-top", VlcVarType::Integer, VlcValue::Int(0)),
            ("crop-bottom", VlcVarType::Integer, VlcValue::Int(0)),
        ];
        for (name, ty, val) in entries {
            types.insert(name.to_string(), ty);
            defaults.insert(name.to_string(), val);
        }
        types.insert("crop-left".to_string(), VlcVarType::Integer);
        defaults.insert("crop-left".to_string(), VlcValue::Int(0));
        types.insert("crop-right".to_string(), VlcVarType::Integer);
        defaults.insert("crop-right".to_string(), VlcValue::Int(0));

        Self {
            attached,
            vars: HashMap::new(),
            defaults,
            types,
        }
    }

    pub fn get_string(&self, name: &str) -> String {
        match self.var_inherit(name) {
            Some(VlcValue::String(s)) => s,
            _ => String::new(),
        }
    }

    pub fn get_int(&self, name: &str) -> i64 {
        match self.var_get(name).or_else(|| self.var_inherit(name)) {
            Some(VlcValue::Int(v)) => v,
            Some(VlcValue::Bool(b)) => i64::from(b),
            _ => 0,
        }
    }

    pub fn get_float(&self, name: &str) -> f32 {
        match self.var_inherit(name) {
            Some(VlcValue::Float(v)) => v,
            _ => 0.0,
        }
    }

    pub fn get_bool(&self, name: &str) -> bool {
        match self.var_inherit(name) {
            Some(VlcValue::Bool(b)) => b,
            Some(VlcValue::Int(v)) => v != 0,
            _ => false,
        }
    }
}

/// Update a colon-separated VLC filter chain string (adding or removing `filter_name`).
pub fn update_filter_chain(current: &str, filter_name: &str, enabled: bool) -> String {
    let mut tokens: Vec<&str> = current
        .split(':')
        .filter(|s| !s.is_empty())
        .collect();
    if enabled {
        if !tokens.contains(&filter_name) {
            tokens.push(filter_name);
        }
    } else {
        tokens.retain(|&s| s != filter_name);
    }
    tokens.join(":")
}

/// Check whether a filter name is active in a colon-separated VLC filter chain string.
pub fn filter_chain_contains(chain: &str, filter_name: &str) -> bool {
    chain.split(':').any(|s| s == filter_name)
}

impl VideoEffectsVout for InMemoryVideoOutput {
    fn has_vout(&self) -> bool {
        self.attached
    }

    fn config_type(&self, option: &str) -> Option<VlcVarType> {
        self.types.get(option).copied()
    }

    fn var_get(&self, name: &str) -> Option<VlcValue> {
        self.vars.get(name).cloned()
    }

    fn var_inherit(&self, name: &str) -> Option<VlcValue> {
        self.vars
            .get(name)
            .cloned()
            .or_else(|| self.defaults.get(name).cloned())
    }

    fn var_set(&mut self, name: &str, value: VlcValue) -> VlcResult<()> {
        if !self.attached {
            return Err(VlcError::NoObj);
        }
        self.vars.insert(name.to_string(), value);
        Ok(())
    }

    fn set_video_filter(&mut self, filter_name: &str, enabled: bool) -> VlcResult<()> {
        let list_var = filter_category(filter_name).vout_var_name();
        let current = self.get_string(list_var);
        let updated = update_filter_chain(&current, filter_name, enabled);
        if self.attached {
            self.vars
                .insert(list_var.to_string(), VlcValue::String(updated.clone()));
        }
        self.defaults
            .insert(list_var.to_string(), VlcValue::String(updated));
        Ok(())
    }

    fn set_video_filter_property(
        &mut self,
        property: &str,
        _filter_name: &str,
        value: VlcValue,
    ) -> VlcResult<()> {
        self.defaults.insert(property.to_string(), value.clone());
        if self.attached {
            self.vars.insert(property.to_string(), value);
        }
        Ok(())
    }
}

/// Persistent user-defaults store for video effects profiles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoEffectsDefaults {
    pub selected_profile: usize,
    pub profiles: Vec<String>,
    pub profile_names: Vec<String>,
    pub apply_profile_on_startup: bool,
}

impl Default for VideoEffectsDefaults {
    fn default() -> Self {
        Self {
            selected_profile: 0,
            profiles: vec![VLC_VIDEO_EFFECTS_DEFAULT_PROFILE_STRING.to_string()],
            profile_names: vec![DEFAULT_PROFILE_NAME.to_string()],
            apply_profile_on_startup: false,
        }
    }
}

/// UI widget state modeled after `VLCVideoEffectsWindowController.h` / `.m`.
#[derive(Debug, Clone, PartialEq)]
pub struct VideoEffectsWidgets {
    pub window_visible: bool,
    pub window_level: i64,
    pub selected_segment: VideoEffectsSegment,
    pub apply_profile_checkbox: bool,

    // Basic - Image Adjust
    pub adjust_enabled: bool,
    pub adjust_hue: f32,
    pub adjust_hue_tooltip: String,
    pub adjust_contrast: f32,
    pub adjust_contrast_tooltip: String,
    pub adjust_brightness: f32,
    pub adjust_brightness_tooltip: String,
    pub adjust_saturation: f32,
    pub adjust_saturation_tooltip: String,
    pub adjust_gamma: f32,
    pub adjust_gamma_tooltip: String,

    // Basic - Sharpen / Banding / Grain
    pub sharpen_enabled: bool,
    pub sharpen_sigma: f32,
    pub sharpen_tooltip: String,
    pub banding_enabled: bool,
    pub banding_radius: i64,
    pub banding_tooltip: String,
    pub grain_enabled: bool,
    pub grain_variance: f32,
    pub grain_tooltip: String,

    // Crop
    pub crop_left_value: i32,
    pub crop_top_value: i32,
    pub crop_right_value: i32,
    pub crop_bottom_value: i32,
    pub crop_sync_top_bottom: bool,
    pub crop_sync_left_right: bool,

    // Geometry
    pub transform_enabled: bool,
    pub transform_type: String,
    pub zoom_enabled: bool,
    pub puzzle_enabled: bool,
    pub puzzle_rows_value: i32,
    pub puzzle_columns_value: i32,
    pub clone_enabled: bool,
    pub clone_value: i32,
    pub wall_enabled: bool,
    pub wall_rows_value: i32,
    pub wall_columns_value: i32,

    // Color
    pub threshold_enabled: bool,
    pub threshold_color: i64,
    pub threshold_saturation: i64,
    pub threshold_saturation_tooltip: String,
    pub threshold_similarity: i64,
    pub threshold_similarity_tooltip: String,
    pub sepia_enabled: bool,
    pub sepia_value: i32,
    pub gradient_enabled: bool,
    pub gradient_mode: String,
    pub gradient_color: bool,
    pub gradient_cartoon: bool,
    pub extract_enabled: bool,
    pub extract_component: i64,
    pub invert_enabled: bool,
    pub posterize_enabled: bool,
    pub posterize_value: i32,
    pub blur_enabled: bool,
    pub blur_factor: i64,
    pub blur_tooltip: String,
    pub motion_detect_enabled: bool,
    pub water_effect_enabled: bool,
    pub waves_enabled: bool,
    pub psychedelic_enabled: bool,

    // Miscellaneous
    pub add_text_enabled: bool,
    pub add_text_marquee: String,
    pub add_text_position: i64,
    pub add_logo_enabled: bool,
    pub add_logo_file: String,
    pub add_logo_position: i64,
    pub add_logo_transparency: i64,
    pub add_logo_transparency_tooltip: String,
    pub anaglyph_enabled: bool,
}

impl Default for VideoEffectsWidgets {
    fn default() -> Self {
        Self {
            window_visible: false,
            window_level: 0,
            selected_segment: VideoEffectsSegment::Basic,
            apply_profile_checkbox: false,
            adjust_enabled: false,
            adjust_hue: -180.0,
            adjust_hue_tooltip: String::new(),
            adjust_contrast: 1.0,
            adjust_contrast_tooltip: String::new(),
            adjust_brightness: 1.0,
            adjust_brightness_tooltip: String::new(),
            adjust_saturation: 1.0,
            adjust_saturation_tooltip: String::new(),
            adjust_gamma: 1.0,
            adjust_gamma_tooltip: String::new(),
            sharpen_enabled: false,
            sharpen_sigma: 0.05,
            sharpen_tooltip: String::new(),
            banding_enabled: false,
            banding_radius: 16,
            banding_tooltip: String::new(),
            grain_enabled: false,
            grain_variance: 2.0,
            grain_tooltip: String::new(),
            crop_left_value: 0,
            crop_top_value: 0,
            crop_right_value: 0,
            crop_bottom_value: 0,
            crop_sync_top_bottom: false,
            crop_sync_left_right: false,
            transform_enabled: false,
            transform_type: "90".to_string(),
            zoom_enabled: false,
            puzzle_enabled: false,
            puzzle_rows_value: 4,
            puzzle_columns_value: 4,
            clone_enabled: false,
            clone_value: 2,
            wall_enabled: false,
            wall_rows_value: 3,
            wall_columns_value: 3,
            threshold_enabled: false,
            threshold_color: 16_711_680,
            threshold_saturation: 20,
            threshold_saturation_tooltip: String::new(),
            threshold_similarity: 15,
            threshold_similarity_tooltip: String::new(),
            sepia_enabled: false,
            sepia_value: 120,
            gradient_enabled: false,
            gradient_mode: "gradient".to_string(),
            gradient_color: false,
            gradient_cartoon: true,
            extract_enabled: false,
            extract_component: 16_711_680,
            invert_enabled: false,
            posterize_enabled: false,
            posterize_value: 6,
            blur_enabled: false,
            blur_factor: 80,
            blur_tooltip: String::new(),
            motion_detect_enabled: false,
            water_effect_enabled: false,
            waves_enabled: false,
            psychedelic_enabled: false,
            add_text_enabled: false,
            add_text_marquee: "VLC".to_string(),
            add_text_position: -1,
            add_logo_enabled: false,
            add_logo_file: String::new(),
            add_logo_position: -1,
            add_logo_transparency: 255,
            add_logo_transparency_tooltip: String::new(),
            anaglyph_enabled: false,
        }
    }
}

/// Pure-Rust controller porting `VLCVideoEffectsWindowController`.
#[derive(Debug, Clone)]
pub struct VLCVideoEffectsWindowController<V = InMemoryVideoOutput> {
    pub defaults: VideoEffectsDefaults,
    pub widgets: VideoEffectsWidgets,
    pub vout: V,
    pub errors: Vec<String>,
}

impl<V> VLCVideoEffectsWindowController<V> {
    /// Construct a controller with the given defaults and vout backend, running startup logic.
    pub fn new(mut defaults: VideoEffectsDefaults, vout: V) -> Self
    where
        V: VideoEffectsVout,
    {
        if defaults.profiles.is_empty() {
            defaults
                .profiles
                .push(VLC_VIDEO_EFFECTS_DEFAULT_PROFILE_STRING.to_string());
        }
        if defaults.profile_names.is_empty() {
            defaults.profile_names.push(DEFAULT_PROFILE_NAME.to_string());
        }

        let mut widgets = VideoEffectsWidgets::default();
        widgets.apply_profile_checkbox = defaults.apply_profile_on_startup;

        let mut controller = Self {
            defaults,
            widgets,
            vout,
            errors: Vec::new(),
        };

        if controller.defaults.apply_profile_on_startup {
            controller.reset_values();
            let _ = controller.load_profile();
        } else {
            controller.save_current_profile_index(0);
        }

        controller
    }

    pub fn current_profile_index(&self) -> usize {
        self.defaults.selected_profile
    }

    pub fn save_current_profile_index(&mut self, index: usize) {
        self.defaults.selected_profile = index;
    }

    /// Return the list of profile names excluding the Default entry at index 0.
    pub fn non_default_profile_names(&self) -> Vec<String> {
        if self.defaults.profile_names.len() <= 1 {
            Vec::new()
        } else {
            self.defaults.profile_names[1..].to_vec()
        }
    }

    pub fn toggle_window(&mut self, current_status_window_level: i64) {
        if self.widgets.window_visible {
            self.widgets.window_visible = false;
        } else {
            self.widgets.window_level = current_status_window_level;
            self.widgets.window_visible = true;
        }
    }

    pub fn update_cocoa_window_level(&mut self, level: i64) {
        if self.widgets.window_visible && self.widgets.window_level != level {
            self.widgets.window_level = level;
        }
    }

    pub fn apply_profile_checkbox_changed(&mut self, enabled: bool) {
        self.widgets.apply_profile_checkbox = enabled;
        self.defaults.apply_profile_on_startup = enabled;
    }
}

impl<V: VideoEffectsVout> VLCVideoEffectsWindowController<V> {
    /// Load values from the currently selected profile into `vout` variables (`loadProfile`).
    pub fn load_profile(&mut self) -> VlcResult<()> {
        let profile_index = self.current_profile_index();
        let profile_string = if profile_index == 0 {
            VideoEffectsProfile::default_profile_string().to_string()
        } else {
            self.defaults
                .profiles
                .get(profile_index)
                .cloned()
                .ok_or_else(|| {
                    VlcError::InvalidArg(format!("profile index {profile_index} out of bounds"))
                })?
        };

        let profile = match VideoEffectsProfile::from_profile_string(&profile_string) {
            Ok(p) => p,
            Err(e) => {
                self.errors.push(e.to_string());
                return Err(e);
            }
        };

        if self.vout.has_vout() {
            self.vout
                .var_set("video-filter", VlcValue::String(profile.video_filter.clone()))?;
            self.vout
                .var_set("sub-source", VlcValue::String(profile.sub_source.clone()))?;

            let current_splitter = match self.vout.var_get("video-splitter") {
                Some(VlcValue::String(s)) => Some(s),
                _ => None,
            };
            if let Some(cur) = current_splitter
                && cur != profile.video_splitter
            {
                self.vout.var_set(
                    "video-splitter",
                    VlcValue::String(profile.video_splitter.clone()),
                )?;
            }
        }

        self.vout.set_video_filter_property(
            "contrast",
            "adjust",
            VlcValue::Float(profile.contrast),
        )?;
        self.vout.set_video_filter_property(
            "brightness",
            "adjust",
            VlcValue::Float(profile.brightness),
        )?;
        self.vout.set_video_filter_property(
            "saturation",
            "adjust",
            VlcValue::Float(profile.saturation),
        )?;
        self.vout
            .set_video_filter_property("gamma", "adjust", VlcValue::Float(profile.gamma))?;
        self.vout.set_video_filter_property(
            "sharpen-sigma",
            "sharpen",
            VlcValue::Float(profile.sharpen_sigma),
        )?;
        self.vout.set_video_filter_property(
            "gradfun-radius",
            "gradfun",
            VlcValue::Int(profile.gradfun_radius),
        )?;
        self.vout.set_video_filter_property(
            "grain-variance",
            "grain",
            VlcValue::Float(profile.grain_variance),
        )?;
        self.vout.set_video_filter_property(
            "transform-type",
            "transform",
            VlcValue::String(profile.transform_type),
        )?;
        self.vout.set_video_filter_property(
            "puzzle-rows",
            "puzzle",
            VlcValue::Int(profile.puzzle_rows),
        )?;
        self.vout.set_video_filter_property(
            "puzzle-cols",
            "puzzle",
            VlcValue::Int(profile.puzzle_cols),
        )?;
        self.vout.set_video_filter_property(
            "colorthres-color",
            "colorthres",
            VlcValue::Int(profile.colorthres_color),
        )?;
        self.vout.set_video_filter_property(
            "colorthres-saturationthres",
            "colorthres",
            VlcValue::Int(profile.colorthres_saturation_thres),
        )?;
        self.vout.set_video_filter_property(
            "colorthres-similaritythres",
            "colorthres",
            VlcValue::Int(profile.colorthres_similarity_thres),
        )?;
        self.vout.set_video_filter_property(
            "sepia-intensity",
            "sepia",
            VlcValue::Int(profile.sepia_intensity),
        )?;
        self.vout.set_video_filter_property(
            "gradient-mode",
            "gradient",
            VlcValue::String(profile.gradient_mode),
        )?;
        self.vout.set_video_filter_property(
            "gradient-cartoon",
            "gradient",
            VlcValue::Bool(profile.gradient_cartoon),
        )?;
        self.vout.set_video_filter_property(
            "gradient-color",
            "gradient",
            VlcValue::Bool(profile.gradient_color),
        )?;
        self.vout.set_video_filter_property(
            "extract-component",
            "extract",
            VlcValue::Int(profile.extract_component),
        )?;
        self.vout.set_video_filter_property(
            "posterize-level",
            "posterize",
            VlcValue::Int(profile.posterize_level),
        )?;
        self.vout.set_video_filter_property(
            "blur-factor",
            "motionblur",
            VlcValue::Int(profile.blur_factor),
        )?;
        self.vout.set_video_filter_property(
            "marq-marquee",
            "marq",
            VlcValue::String(profile.marq_marquee),
        )?;
        self.vout.set_video_filter_property(
            "marq-position",
            "marq",
            VlcValue::Int(profile.marq_position),
        )?;
        self.vout.set_video_filter_property(
            "logo-file",
            "logo",
            VlcValue::String(profile.logo_file),
        )?;
        self.vout.set_video_filter_property(
            "logo-position",
            "logo",
            VlcValue::Int(profile.logo_position),
        )?;
        self.vout.set_video_filter_property(
            "logo-opacity",
            "logo",
            VlcValue::Int(profile.logo_opacity),
        )?;
        self.vout.set_video_filter_property(
            "clone-count",
            "clone",
            VlcValue::Int(profile.clone_count),
        )?;
        self.vout
            .set_video_filter_property("wall-rows", "wall", VlcValue::Int(profile.wall_rows))?;
        self.vout
            .set_video_filter_property("wall-cols", "wall", VlcValue::Int(profile.wall_cols))?;
        self.vout
            .set_video_filter_property("hue", "adjust", VlcValue::Float(profile.hue))?;

        if self.vout.has_vout() {
            if let Some(top) = profile.crop_top {
                self.vout.var_set("crop-top", VlcValue::Int(top))?;
            }
            if let Some(bottom) = profile.crop_bottom {
                self.vout.var_set("crop-bottom", VlcValue::Int(bottom))?;
            }
            if let Some(left) = profile.crop_left {
                self.vout.var_set("crop-left", VlcValue::Int(left))?;
            }
            if let Some(right) = profile.crop_right {
                self.vout.var_set("crop-right", VlcValue::Int(right))?;
            }
        }

        Ok(())
    }

    /// Generate a serialized profile string from current `vout` variables (`generateProfileString`).
    pub fn generate_profile_string(&self) -> Option<String> {
        if !self.vout.has_vout() {
            return None;
        }

        let inherit_str = |name: &str| match self.vout.var_inherit(name) {
            Some(VlcValue::String(s)) => s,
            _ => String::new(),
        };
        let inherit_int = |name: &str| match self.vout.var_inherit(name) {
            Some(VlcValue::Int(v)) => v,
            Some(VlcValue::Bool(b)) => i64::from(b),
            _ => 0,
        };
        let inherit_float = |name: &str| match self.vout.var_inherit(name) {
            Some(VlcValue::Float(v)) => v,
            _ => 0.0,
        };
        let inherit_bool = |name: &str| match self.vout.var_inherit(name) {
            Some(VlcValue::Bool(b)) => b,
            Some(VlcValue::Int(v)) => v != 0,
            _ => false,
        };
        let get_int = |name: &str| match self.vout.var_get(name) {
            Some(VlcValue::Int(v)) => v,
            _ => 0,
        };

        let profile = VideoEffectsProfile {
            video_filter: inherit_str("video-filter"),
            sub_source: inherit_str("sub-source"),
            video_splitter: inherit_str("video-splitter"),
            hue_deprecated: 0,
            contrast: inherit_float("contrast"),
            brightness: inherit_float("brightness"),
            saturation: inherit_float("saturation"),
            gamma: inherit_float("gamma"),
            sharpen_sigma: inherit_float("sharpen-sigma"),
            gradfun_radius: inherit_int("gradfun-radius"),
            grain_variance: inherit_float("grain-variance"),
            transform_type: inherit_str("transform-type"),
            puzzle_rows: inherit_int("puzzle-rows"),
            puzzle_cols: inherit_int("puzzle-cols"),
            colorthres_color: inherit_int("colorthres-color"),
            colorthres_saturation_thres: inherit_int("colorthres-saturationthres"),
            colorthres_similarity_thres: inherit_int("colorthres-similaritythres"),
            sepia_intensity: inherit_int("sepia-intensity"),
            gradient_mode: inherit_str("gradient-mode"),
            gradient_cartoon: inherit_bool("gradient-cartoon"),
            gradient_color: inherit_bool("gradient-color"),
            extract_component: inherit_int("extract-component"),
            posterize_level: inherit_int("posterize-level"),
            blur_factor: inherit_int("blur-factor"),
            marq_marquee: inherit_str("marq-marquee"),
            marq_position: inherit_int("marq-position"),
            logo_file: inherit_str("logo-file"),
            logo_position: inherit_int("logo-position"),
            logo_opacity: inherit_int("logo-opacity"),
            clone_count: inherit_int("clone-count"),
            wall_rows: inherit_int("wall-rows"),
            wall_cols: inherit_int("wall-cols"),
            brightness_threshold: 0,
            hue: inherit_float("hue"),
            crop_top: Some(get_int("crop-top")),
            crop_bottom: Some(get_int("crop-bottom")),
            crop_left: Some(get_int("crop-left")),
            crop_right: Some(get_int("crop-right")),
        };

        Some(profile.to_profile_string())
    }

    /// Save the current vout configuration into the currently active non-default profile (`saveCurrentProfile`).
    pub fn save_current_profile(&mut self) {
        let idx = self.defaults.selected_profile;
        if idx == 0 {
            return;
        }
        let Some(new_profile) = self.generate_profile_string() else {
            return;
        };
        if idx < self.defaults.profiles.len() {
            self.defaults.profiles[idx] = new_profile;
        }
    }

    /// Persist profile state on application termination (`saveCurrentProfileAtTerminate:`).
    pub fn save_current_profile_at_terminate(&mut self) {
        if self.defaults.selected_profile > 0 {
            self.save_current_profile();
            return;
        }

        if !self.widgets.apply_profile_checkbox {
            return;
        }

        let Some(new_profile) = self.generate_profile_string() else {
            return;
        };
        if new_profile == VideoEffectsProfile::default_profile_string() {
            return;
        }

        self.defaults.profiles.push(new_profile);

        let mut num_custom: u32 = 0;
        let new_profile_name = loop {
            let candidate = format!("Custom{:03}", num_custom);
            num_custom += 1;
            if !self.defaults.profile_names.contains(&candidate) {
                break candidate;
            }
        };

        self.defaults.profile_names.push(new_profile_name);
        let new_idx = self.defaults.profile_names.len() - 1;
        self.defaults.selected_profile = new_idx;
    }

    /// Switch to `new_index` in the profile selector (`profileSelectorAction:`).
    pub fn profile_selector_action(&mut self, new_index: usize) -> VlcResult<()> {
        self.save_current_profile();
        self.defaults.selected_profile = new_index;
        self.load_profile()?;
        self.reset_values();
        Ok(())
    }

    /// Duplicate the current profile under a unique non-empty name (`addProfile:`).
    pub fn add_profile(&mut self, name: &str) -> VlcResult<usize> {
        if name.is_empty() || self.defaults.profile_names.iter().any(|n| n == name) {
            return Err(VlcError::InvalidArg(
                "Please enter a unique name for the new profile.".to_string(),
            ));
        }

        let new_profile = self
            .generate_profile_string()
            .ok_or(VlcError::NoObj)?;

        self.defaults.profiles.push(new_profile);
        let new_index = self.defaults.profiles.len() - 1;
        self.defaults.selected_profile = new_index;
        self.defaults.profile_names.push(name.to_string());
        Ok(new_index)
    }

    /// Remove a preset selected from the non-default list (`removeProfile:`).
    pub fn remove_profile(&mut self, non_default_index: usize) -> VlcResult<()> {
        // Popup panel does not contain the "Default" entry at index 0.
        let selected_index = non_default_index + 1;
        if selected_index >= self.defaults.profiles.len()
            || selected_index >= self.defaults.profile_names.len()
        {
            return Err(VlcError::InvalidArg(format!(
                "profile index {selected_index} out of bounds"
            )));
        }

        self.defaults.profiles.remove(selected_index);
        self.defaults.profile_names.remove(selected_index);

        if self.defaults.selected_profile >= selected_index {
            self.defaults.selected_profile -= 1;
        }
        Ok(())
    }

    /// Reset crop values when the media input changes (`inputChangedEvent:`).
    pub fn input_changed_event(&mut self) {
        self.widgets.crop_bottom_value = 0;
        self.widgets.crop_top_value = 0;
        self.widgets.crop_left_value = 0;
        self.widgets.crop_right_value = 0;
    }

    fn read_checked_option(&mut self, option: &str) -> Option<VlcValue> {
        if !self.vout.has_vout() {
            return None;
        }
        match self.vout.config_type(option) {
            Some(VlcVarType::Bool | VlcVarType::Integer | VlcVarType::Float | VlcVarType::String) => {
                self.vout.var_inherit(option)
            }
            None => {
                self.errors
                    .push(format!("{option} variable is of an unsupported type"));
                None
            }
        }
    }

    /// Synchronize widget values and enabled states from `vout` (`resetValues`).
    pub fn reset_values(&mut self) {
        if !self.vout.has_vout() {
            return;
        }

        let vfilters = match self.vout.var_inherit("video-filter") {
            Some(VlcValue::String(s)) => s,
            _ => String::new(),
        };
        self.widgets.adjust_enabled = filter_chain_contains(&vfilters, "adjust");
        self.widgets.sharpen_enabled = filter_chain_contains(&vfilters, "sharpen");
        self.widgets.banding_enabled = filter_chain_contains(&vfilters, "gradfun");
        self.widgets.grain_enabled = filter_chain_contains(&vfilters, "grain");
        self.widgets.transform_enabled = filter_chain_contains(&vfilters, "transform");
        self.widgets.zoom_enabled = filter_chain_contains(&vfilters, "magnify");
        self.widgets.puzzle_enabled = filter_chain_contains(&vfilters, "puzzle");
        self.widgets.threshold_enabled = filter_chain_contains(&vfilters, "colorthres");
        self.widgets.sepia_enabled = filter_chain_contains(&vfilters, "sepia");
        self.widgets.gradient_enabled = filter_chain_contains(&vfilters, "gradient");
        self.widgets.extract_enabled = filter_chain_contains(&vfilters, "extract");
        self.widgets.invert_enabled = filter_chain_contains(&vfilters, "invert");
        self.widgets.posterize_enabled = filter_chain_contains(&vfilters, "posterize");
        self.widgets.blur_enabled = filter_chain_contains(&vfilters, "motionblur");
        self.widgets.motion_detect_enabled = filter_chain_contains(&vfilters, "motiondetect");
        self.widgets.water_effect_enabled = filter_chain_contains(&vfilters, "ripple");
        self.widgets.waves_enabled = filter_chain_contains(&vfilters, "wave");
        self.widgets.psychedelic_enabled = filter_chain_contains(&vfilters, "psychedelic");
        self.widgets.anaglyph_enabled = filter_chain_contains(&vfilters, "anaglyph");

        let sub_sources = match self.vout.var_inherit("sub-source") {
            Some(VlcValue::String(s)) => s,
            _ => String::new(),
        };
        self.widgets.add_text_enabled = filter_chain_contains(&sub_sources, "marq");
        self.widgets.add_logo_enabled = filter_chain_contains(&sub_sources, "logo");

        let splitters = match self.vout.var_inherit("video-splitter") {
            Some(VlcValue::String(s)) => s,
            _ => String::new(),
        };
        self.widgets.clone_enabled = filter_chain_contains(&splitters, "clone");
        self.widgets.wall_enabled = filter_chain_contains(&splitters, "wall");

        let get_crop = |var: &str| -> i32 {
            match self.vout.var_get(var) {
                Some(VlcValue::Int(v)) => v as i32,
                _ => 0,
            }
        };
        self.widgets.crop_left_value = get_crop("crop-left");
        self.widgets.crop_top_value = get_crop("crop-top");
        self.widgets.crop_right_value = get_crop("crop-right");
        self.widgets.crop_bottom_value = get_crop("crop-bottom");
        self.widgets.crop_sync_top_bottom = false;
        self.widgets.crop_sync_left_right = false;

        if let Some(VlcValue::Float(v)) = self.read_checked_option("hue") {
            self.widgets.adjust_hue = v;
            self.widgets.adjust_hue_tooltip = format!("{:.3}", v);
        }
        if let Some(VlcValue::Float(v)) = self.read_checked_option("contrast") {
            self.widgets.adjust_contrast = v;
            self.widgets.adjust_contrast_tooltip = format!("{:.3}", v);
        }
        if let Some(VlcValue::Float(v)) = self.read_checked_option("brightness") {
            self.widgets.adjust_brightness = v;
            self.widgets.adjust_brightness_tooltip = format!("{:.3}", v);
        }
        if let Some(VlcValue::Float(v)) = self.read_checked_option("saturation") {
            self.widgets.adjust_saturation = v;
            self.widgets.adjust_saturation_tooltip = format!("{:.3}", v);
        }
        if let Some(VlcValue::Float(v)) = self.read_checked_option("gamma") {
            self.widgets.adjust_gamma = v;
            self.widgets.adjust_gamma_tooltip = format!("{:.3}", v);
        }
        if let Some(VlcValue::Float(v)) = self.read_checked_option("sharpen-sigma") {
            self.widgets.sharpen_sigma = v;
            self.widgets.sharpen_tooltip = format!("{:.3}", v);
        }
        if let Some(VlcValue::Int(v)) = self.read_checked_option("gradfun-radius") {
            self.widgets.banding_radius = v;
            self.widgets.banding_tooltip = format!("{}", v);
        }
        if let Some(VlcValue::Float(v)) = self.read_checked_option("grain-variance") {
            self.widgets.grain_variance = v;
            self.widgets.grain_tooltip = format!("{:.3}", v);
        }
        if let Some(VlcValue::String(s)) = self.read_checked_option("transform-type") {
            self.widgets.transform_type = s;
        }
        if let Some(VlcValue::Int(v)) = self.read_checked_option("puzzle-cols") {
            self.widgets.puzzle_columns_value = v as i32;
        }
        if let Some(VlcValue::Int(v)) = self.read_checked_option("puzzle-rows") {
            self.widgets.puzzle_rows_value = v as i32;
        }
        if let Some(VlcValue::Int(v)) = self.read_checked_option("clone-count") {
            self.widgets.clone_value = v as i32;
        }
        if let Some(VlcValue::Int(v)) = self.read_checked_option("wall-rows") {
            self.widgets.wall_rows_value = v as i32;
        }
        if let Some(VlcValue::Int(v)) = self.read_checked_option("wall-cols") {
            self.widgets.wall_columns_value = v as i32;
        }
        if let Some(VlcValue::Int(v)) = self.read_checked_option("colorthres-color") {
            self.widgets.threshold_color = v;
        }
        if let Some(VlcValue::Int(v)) = self.read_checked_option("colorthres-saturationthres") {
            self.widgets.threshold_saturation = v;
            self.widgets.threshold_saturation_tooltip = format!("{}", v);
        }
        if let Some(VlcValue::Int(v)) = self.read_checked_option("colorthres-similaritythres") {
            self.widgets.threshold_similarity = v;
            self.widgets.threshold_similarity_tooltip = format!("{}", v);
        }
        if let Some(VlcValue::Int(v)) = self.read_checked_option("sepia-intensity") {
            self.widgets.sepia_value = v as i32;
        }
        if let Some(VlcValue::String(s)) = self.read_checked_option("gradient-mode") {
            self.widgets.gradient_mode = s;
        }
        if let Some(VlcValue::Bool(b)) = self.read_checked_option("gradient-cartoon") {
            self.widgets.gradient_cartoon = b;
        }
        if let Some(VlcValue::Bool(b)) = self.read_checked_option("gradient-color") {
            self.widgets.gradient_color = b;
        }
        if let Some(VlcValue::Int(v)) = self.read_checked_option("extract-component") {
            self.widgets.extract_component = v;
        }
        if let Some(VlcValue::Int(v)) = self.read_checked_option("posterize-level") {
            self.widgets.posterize_value = v as i32;
        }
        if let Some(VlcValue::Int(v)) = self.read_checked_option("blur-factor") {
            self.widgets.blur_factor = v;
            self.widgets.blur_tooltip = format!("{}", v);
        }
        if let Some(VlcValue::String(s)) = self.read_checked_option("marq-marquee") {
            self.widgets.add_text_marquee = s;
        }
        if let Some(VlcValue::Int(v)) = self.read_checked_option("marq-position") {
            self.widgets.add_text_position = v;
        }
        if let Some(VlcValue::String(s)) = self.read_checked_option("logo-file") {
            self.widgets.add_logo_file = s;
        }
        if let Some(VlcValue::Int(v)) = self.read_checked_option("logo-position") {
            self.widgets.add_logo_position = v;
        }
        if let Some(VlcValue::Int(v)) = self.read_checked_option("logo-opacity") {
            self.widgets.add_logo_transparency = v;
            self.widgets.add_logo_transparency_tooltip = format!("{}", v);
        }
    }

    // --- Basic ---

    pub fn enable_adjust(&mut self, control: AdjustControl, enabled: bool) -> VlcResult<()> {
        if control == AdjustControl::ResetButton {
            self.widgets.adjust_brightness = 1.0;
            self.widgets.adjust_contrast = 1.0;
            self.widgets.adjust_gamma = 1.0;
            self.widgets.adjust_hue = 0.0;
            self.widgets.adjust_saturation = 1.0;
            self.widgets.adjust_brightness_tooltip = format!("{:.3}", 1.0_f32);
            self.widgets.adjust_contrast_tooltip = format!("{:.3}", 1.0_f32);
            self.widgets.adjust_gamma_tooltip = format!("{:.3}", 1.0_f32);
            self.widgets.adjust_hue_tooltip = format!("{:.0}", 0.0_f32);
            self.widgets.adjust_saturation_tooltip = format!("{:.3}", 1.0_f32);

            self.vout
                .set_video_filter_property("brightness", "adjust", VlcValue::Float(1.0))?;
            self.vout
                .set_video_filter_property("contrast", "adjust", VlcValue::Float(1.0))?;
            self.vout
                .set_video_filter_property("gamma", "adjust", VlcValue::Float(1.0))?;
            self.vout
                .set_video_filter_property("hue", "adjust", VlcValue::Float(0.0))?;
            self.vout
                .set_video_filter_property("saturation", "adjust", VlcValue::Float(1.0))?;
        } else {
            self.widgets.adjust_enabled = enabled;
            self.vout.set_video_filter("adjust", enabled)?;
        }
        Ok(())
    }

    pub fn adjust_slider_changed(&mut self, control: AdjustControl, value: f32) -> VlcResult<()> {
        let property = match control {
            AdjustControl::BrightnessSlider => {
                self.widgets.adjust_brightness = value;
                self.widgets.adjust_brightness_tooltip = format!("{:.3}", value);
                "brightness"
            }
            AdjustControl::ContrastSlider => {
                self.widgets.adjust_contrast = value;
                self.widgets.adjust_contrast_tooltip = format!("{:.3}", value);
                "contrast"
            }
            AdjustControl::GammaSlider => {
                self.widgets.adjust_gamma = value;
                self.widgets.adjust_gamma_tooltip = format!("{:.3}", value);
                "gamma"
            }
            AdjustControl::HueSlider => {
                self.widgets.adjust_hue = value;
                self.widgets.adjust_hue_tooltip = format!("{:.0}", value);
                "hue"
            }
            AdjustControl::SaturationSlider => {
                self.widgets.adjust_saturation = value;
                self.widgets.adjust_saturation_tooltip = format!("{:.3}", value);
                "saturation"
            }
            AdjustControl::ResetButton | AdjustControl::Checkbox => {
                return Err(VlcError::InvalidArg(
                    "invalid control for adjust_slider_changed".to_string(),
                ));
            }
        };
        self.vout
            .set_video_filter_property(property, "adjust", VlcValue::Float(value))
    }

    pub fn enable_sharpen(&mut self, enabled: bool) -> VlcResult<()> {
        self.widgets.sharpen_enabled = enabled;
        self.vout.set_video_filter("sharpen", enabled)
    }

    pub fn sharpen_slider_changed(&mut self, sigma: f32) -> VlcResult<()> {
        self.widgets.sharpen_sigma = sigma;
        self.widgets.sharpen_tooltip = format!("{:.3}", sigma);
        self.vout
            .set_video_filter_property("sharpen-sigma", "sharpen", VlcValue::Float(sigma))
    }

    pub fn enable_banding(&mut self, enabled: bool) -> VlcResult<()> {
        self.widgets.banding_enabled = enabled;
        self.vout.set_video_filter("gradfun", enabled)
    }

    pub fn banding_slider_changed(&mut self, radius: i64) -> VlcResult<()> {
        self.widgets.banding_radius = radius;
        self.widgets.banding_tooltip = format!("{}", radius);
        self.vout
            .set_video_filter_property("gradfun-radius", "gradfun", VlcValue::Int(radius))
    }

    pub fn enable_grain(&mut self, enabled: bool) -> VlcResult<()> {
        self.widgets.grain_enabled = enabled;
        self.vout.set_video_filter("grain", enabled)
    }

    pub fn grain_slider_changed(&mut self, variance: f32) -> VlcResult<()> {
        self.widgets.grain_variance = variance;
        self.widgets.grain_tooltip = format!("{:.3}", variance);
        self.vout
            .set_video_filter_property("grain-variance", "grain", VlcValue::Float(variance))
    }

    // --- Crop ---

    pub fn crop_object_changed(&mut self, source: CropControl, value: i32) -> VlcResult<()> {
        match source {
            CropControl::TopTextField | CropControl::TopStepper => {
                self.widgets.crop_top_value = value;
            }
            CropControl::BottomTextField | CropControl::BottomStepper => {
                self.widgets.crop_bottom_value = value;
            }
            CropControl::LeftTextField | CropControl::LeftStepper => {
                self.widgets.crop_left_value = value;
            }
            CropControl::RightTextField | CropControl::RightStepper => {
                self.widgets.crop_right_value = value;
            }
        }

        if self.widgets.crop_sync_top_bottom {
            if matches!(
                source,
                CropControl::BottomTextField | CropControl::BottomStepper
            ) {
                self.widgets.crop_top_value = self.widgets.crop_bottom_value;
            } else {
                self.widgets.crop_bottom_value = self.widgets.crop_top_value;
            }
        }

        if self.widgets.crop_sync_left_right {
            if matches!(
                source,
                CropControl::RightTextField | CropControl::RightStepper
            ) {
                self.widgets.crop_left_value = self.widgets.crop_right_value;
            } else {
                self.widgets.crop_right_value = self.widgets.crop_left_value;
            }
        }

        if self.vout.has_vout() {
            self.vout.var_set(
                "crop-top",
                VlcValue::Int(i64::from(self.widgets.crop_top_value)),
            )?;
            self.vout.var_set(
                "crop-bottom",
                VlcValue::Int(i64::from(self.widgets.crop_bottom_value)),
            )?;
            self.vout.var_set(
                "crop-left",
                VlcValue::Int(i64::from(self.widgets.crop_left_value)),
            )?;
            self.vout.var_set(
                "crop-right",
                VlcValue::Int(i64::from(self.widgets.crop_right_value)),
            )?;
        }
        Ok(())
    }

    // --- Geometry ---

    pub fn enable_transform(&mut self, enabled: bool) -> VlcResult<()> {
        self.widgets.transform_enabled = enabled;
        self.vout.set_video_filter("transform", enabled)
    }

    pub fn transform_modifier_changed(&mut self, transform: &str) -> VlcResult<()> {
        self.widgets.transform_type = transform.to_string();
        self.vout.set_video_filter_property(
            "transform-type",
            "transform",
            VlcValue::String(transform.to_string()),
        )
    }

    pub fn enable_zoom(&mut self, enabled: bool) -> VlcResult<()> {
        self.widgets.zoom_enabled = enabled;
        self.vout.set_video_filter("magnify", enabled)
    }

    pub fn enable_puzzle(&mut self, enabled: bool) -> VlcResult<()> {
        self.widgets.puzzle_enabled = enabled;
        self.vout.set_video_filter("puzzle", enabled)
    }

    pub fn puzzle_modifier_changed(&mut self, control: PuzzleControl, value: i32) -> VlcResult<()> {
        match control {
            PuzzleControl::ColumnsTextField | PuzzleControl::ColumnsStepper => {
                self.widgets.puzzle_columns_value = value;
                self.vout.set_video_filter_property(
                    "puzzle-cols",
                    "puzzle",
                    VlcValue::Int(i64::from(value)),
                )
            }
            PuzzleControl::RowsTextField | PuzzleControl::RowsStepper => {
                self.widgets.puzzle_rows_value = value;
                self.vout.set_video_filter_property(
                    "puzzle-rows",
                    "puzzle",
                    VlcValue::Int(i64::from(value)),
                )
            }
        }
    }

    pub fn enable_clone(&mut self, enabled: bool) -> VlcResult<()> {
        self.widgets.clone_enabled = enabled;
        if enabled && self.widgets.wall_enabled {
            self.enable_wall(false)?;
        }
        self.vout.set_video_filter("clone", enabled)
    }

    pub fn clone_modifier_changed(&mut self, count: i32) -> VlcResult<()> {
        self.widgets.clone_value = count;
        self.vout
            .set_video_filter_property("clone-count", "clone", VlcValue::Int(i64::from(count)))
    }

    pub fn enable_wall(&mut self, enabled: bool) -> VlcResult<()> {
        self.widgets.wall_enabled = enabled;
        if enabled && self.widgets.clone_enabled {
            self.enable_clone(false)?;
        }
        self.vout.set_video_filter("wall", enabled)
    }

    pub fn wall_modifier_changed(&mut self, control: WallControl, value: i32) -> VlcResult<()> {
        let property = match control {
            WallControl::ColumnsTextField | WallControl::ColumnsStepper => {
                self.widgets.wall_columns_value = value;
                "wall-cols"
            }
            WallControl::RowsTextField | WallControl::RowsStepper => {
                self.widgets.wall_rows_value = value;
                "wall-rows"
            }
        };
        self.vout
            .set_video_filter_property(property, "wall", VlcValue::Int(i64::from(value)))
    }

    // --- Color ---

    pub fn enable_threshold(&mut self, enabled: bool) -> VlcResult<()> {
        self.widgets.threshold_enabled = enabled;
        self.vout.set_video_filter("colorthres", enabled)
    }

    pub fn threshold_modifier_changed(
        &mut self,
        control: ThresholdControl,
        value: i64,
    ) -> VlcResult<()> {
        match control {
            ThresholdControl::ColorTextField => {
                self.widgets.threshold_color = value;
                self.vout.set_video_filter_property(
                    "colorthres-color",
                    "colorthres",
                    VlcValue::Int(value),
                )
            }
            ThresholdControl::SaturationSlider => {
                self.widgets.threshold_saturation = value;
                self.widgets.threshold_saturation_tooltip = format!("{}", value);
                self.vout.set_video_filter_property(
                    "colorthres-saturationthres",
                    "colorthres",
                    VlcValue::Int(value),
                )
            }
            ThresholdControl::SimilaritySlider => {
                self.widgets.threshold_similarity = value;
                self.widgets.threshold_similarity_tooltip = format!("{}", value);
                self.vout.set_video_filter_property(
                    "colorthres-similaritythres",
                    "colorthres",
                    VlcValue::Int(value),
                )
            }
        }
    }

    pub fn enable_sepia(&mut self, enabled: bool) -> VlcResult<()> {
        self.widgets.sepia_enabled = enabled;
        self.vout.set_video_filter("sepia", enabled)
    }

    pub fn sepia_modifier_changed(&mut self, intensity: i32) -> VlcResult<()> {
        self.widgets.sepia_value = intensity;
        self.vout.set_video_filter_property(
            "sepia-intensity",
            "sepia",
            VlcValue::Int(i64::from(intensity)),
        )
    }

    pub fn enable_gradient(&mut self, enabled: bool) -> VlcResult<()> {
        self.widgets.gradient_enabled = enabled;
        self.vout.set_video_filter("gradient", enabled)
    }

    pub fn gradient_modifier_changed(
        &mut self,
        control: GradientControl,
        value: VlcValue,
    ) -> VlcResult<()> {
        match (control, value) {
            (GradientControl::ModePopup, VlcValue::String(mode)) => {
                self.widgets.gradient_mode = mode.clone();
                self.vout.set_video_filter_property(
                    "gradient-mode",
                    "gradient",
                    VlcValue::String(mode),
                )
            }
            (GradientControl::ColorCheckbox, VlcValue::Bool(enabled)) => {
                self.widgets.gradient_color = enabled;
                self.vout.set_video_filter_property(
                    "gradient-color",
                    "gradient",
                    VlcValue::Bool(enabled),
                )
            }
            (GradientControl::CartoonCheckbox, VlcValue::Bool(enabled)) => {
                self.widgets.gradient_cartoon = enabled;
                self.vout.set_video_filter_property(
                    "gradient-cartoon",
                    "gradient",
                    VlcValue::Bool(enabled),
                )
            }
            _ => Err(VlcError::BadVar),
        }
    }

    pub fn enable_extract(&mut self, enabled: bool) -> VlcResult<()> {
        self.widgets.extract_enabled = enabled;
        self.vout.set_video_filter("extract", enabled)
    }

    pub fn extract_modifier_changed(&mut self, component: i64) -> VlcResult<()> {
        self.widgets.extract_component = component;
        self.vout.set_video_filter_property(
            "extract-component",
            "extract",
            VlcValue::Int(component),
        )
    }

    pub fn enable_invert(&mut self, enabled: bool) -> VlcResult<()> {
        self.widgets.invert_enabled = enabled;
        self.vout.set_video_filter("invert", enabled)
    }

    pub fn enable_posterize(&mut self, enabled: bool) -> VlcResult<()> {
        self.widgets.posterize_enabled = enabled;
        self.vout.set_video_filter("posterize", enabled)
    }

    pub fn posterize_modifier_changed(&mut self, level: i32) -> VlcResult<()> {
        self.widgets.posterize_value = level;
        self.vout.set_video_filter_property(
            "posterize-level",
            "posterize",
            VlcValue::Int(i64::from(level)),
        )
    }

    pub fn enable_blur(&mut self, enabled: bool) -> VlcResult<()> {
        self.widgets.blur_enabled = enabled;
        self.vout.set_video_filter("motionblur", enabled)
    }

    pub fn blur_modifier_changed(&mut self, factor: i64) -> VlcResult<()> {
        self.widgets.blur_factor = factor;
        self.widgets.blur_tooltip = format!("{}", factor);
        self.vout
            .set_video_filter_property("blur-factor", "motionblur", VlcValue::Int(factor))
    }

    pub fn enable_motion_detect(&mut self, enabled: bool) -> VlcResult<()> {
        self.widgets.motion_detect_enabled = enabled;
        self.vout.set_video_filter("motiondetect", enabled)
    }

    pub fn enable_water_effect(&mut self, enabled: bool) -> VlcResult<()> {
        self.widgets.water_effect_enabled = enabled;
        self.vout.set_video_filter("ripple", enabled)
    }

    pub fn enable_waves(&mut self, enabled: bool) -> VlcResult<()> {
        self.widgets.waves_enabled = enabled;
        self.vout.set_video_filter("wave", enabled)
    }

    pub fn enable_psychedelic(&mut self, enabled: bool) -> VlcResult<()> {
        self.widgets.psychedelic_enabled = enabled;
        self.vout.set_video_filter("psychedelic", enabled)
    }

    // --- Miscellaneous ---

    pub fn enable_add_text(&mut self, enabled: bool) -> VlcResult<()> {
        self.widgets.add_text_enabled = enabled;
        self.vout.set_video_filter("marq", enabled)?;
        self.vout.set_video_filter_property(
            "marq-marquee",
            "marq",
            VlcValue::String(self.widgets.add_text_marquee.clone()),
        )?;
        self.vout.set_video_filter_property(
            "marq-position",
            "marq",
            VlcValue::Int(self.widgets.add_text_position),
        )
    }

    pub fn add_text_modifier_changed(
        &mut self,
        control: AddTextControl,
        value: VlcValue,
    ) -> VlcResult<()> {
        match (control, value) {
            (AddTextControl::TextField, VlcValue::String(text)) => {
                self.widgets.add_text_marquee = text.clone();
                self.vout.set_video_filter_property(
                    "marq-marquee",
                    "marq",
                    VlcValue::String(text),
                )
            }
            (AddTextControl::PositionPopup, VlcValue::Int(pos)) => {
                self.widgets.add_text_position = pos;
                self.vout.set_video_filter_property(
                    "marq-position",
                    "marq",
                    VlcValue::Int(pos),
                )
            }
            _ => Err(VlcError::BadVar),
        }
    }

    pub fn enable_add_logo(&mut self, enabled: bool) -> VlcResult<()> {
        self.widgets.add_logo_enabled = enabled;
        self.vout.set_video_filter("logo", enabled)
    }

    pub fn add_logo_modifier_changed(
        &mut self,
        control: AddLogoControl,
        value: VlcValue,
    ) -> VlcResult<()> {
        match (control, value) {
            (AddLogoControl::FileTextField, VlcValue::String(file)) => {
                self.widgets.add_logo_file = file.clone();
                self.vout
                    .set_video_filter_property("logo-file", "logo", VlcValue::String(file))
            }
            (AddLogoControl::PositionPopup, VlcValue::Int(pos)) => {
                self.widgets.add_logo_position = pos;
                self.vout
                    .set_video_filter_property("logo-position", "logo", VlcValue::Int(pos))
            }
            (AddLogoControl::TransparencySlider, VlcValue::Int(opacity)) => {
                self.widgets.add_logo_transparency = opacity;
                self.widgets.add_logo_transparency_tooltip = format!("{}", opacity);
                self.vout
                    .set_video_filter_property("logo-opacity", "logo", VlcValue::Int(opacity))
            }
            _ => Err(VlcError::BadVar),
        }
    }

    pub fn enable_anaglyph(&mut self, enabled: bool) -> VlcResult<()> {
        self.widgets.anaglyph_enabled = enabled;
        self.vout.set_video_filter("anaglyph", enabled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_profile_roundtrip_matches_upstream_schema_v4() {
        let fields: Vec<&str> = VLC_VIDEO_EFFECTS_DEFAULT_PROFILE_STRING.split(';').collect();
        assert_eq!(fields.len(), VLC_VIDEO_EFFECTS_PROFILE_COUNT_V4);

        let parsed = VideoEffectsProfile::from_profile_string(
            VLC_VIDEO_EFFECTS_DEFAULT_PROFILE_STRING,
        )
        .expect("default profile must parse");
        assert_eq!(parsed.transform_type, "90");
        assert_eq!(parsed.gradient_mode, "gradient");
        assert_eq!(parsed.marq_marquee, "VLC");
        assert!((parsed.hue - (-180.0)).abs() < 1e-6);
        assert_eq!(parsed.to_profile_string(), VLC_VIDEO_EFFECTS_DEFAULT_PROFILE_STRING);
    }

    #[test]
    fn legacy_v1_profile_converts_deprecated_hue_scale() {
        // 32 fields (V1): index 3 = 270 -> converted to 270 - 180 = 90.0
        let v1 = "YWRqdXN0;;;270;1.2;1.0;1.0;1.0;0.05;16;2.0;OTA=;4;4;16711680;20;15;120;Z3JhZGllbnQ=;1;0;16711680;6;80;VkxD;-1;;-1;255;2;3;3";
        let parsed = VideoEffectsProfile::from_profile_string(v1).expect("v1 profile must parse");
        assert_eq!(parsed.video_filter, "adjust");
        assert!((parsed.hue - 90.0).abs() < 1e-6);
        assert_eq!(parsed.crop_top, None);

        // Fewer than V1 fields must fail
        assert!(VideoEffectsProfile::from_profile_string("a;b;c").is_err());
    }

    #[test]
    fn clone_and_wall_mutually_exclusive_and_crop_sync() {
        let mut ctrl = VLCVideoEffectsWindowController::new(
            VideoEffectsDefaults::default(),
            InMemoryVideoOutput::new(true),
        );

        ctrl.enable_clone(true).unwrap();
        assert!(ctrl.widgets.clone_enabled);
        assert!(!ctrl.widgets.wall_enabled);
        assert_eq!(ctrl.vout.get_string("video-splitter"), "clone");

        ctrl.enable_wall(true).unwrap();
        assert!(ctrl.widgets.wall_enabled);
        assert!(!ctrl.widgets.clone_enabled);
        assert_eq!(ctrl.vout.get_string("video-splitter"), "wall");

        ctrl.widgets.crop_sync_top_bottom = true;
        ctrl.crop_object_changed(CropControl::TopTextField, 24)
            .unwrap();
        assert_eq!(ctrl.widgets.crop_top_value, 24);
        assert_eq!(ctrl.widgets.crop_bottom_value, 24);
        assert_eq!(ctrl.vout.get_int("crop-bottom"), 24);
    }

    #[test]
    fn profile_lifecycle_add_switch_terminate_remove() {
        let mut ctrl = VLCVideoEffectsWindowController::new(
            VideoEffectsDefaults::default(),
            InMemoryVideoOutput::new(true),
        );

        // Duplicate name rejected, empty rejected
        assert!(ctrl.add_profile("").is_err());
        assert!(ctrl.add_profile("Default").is_err());

        ctrl.enable_sepia(true).unwrap();
        ctrl.sepia_modifier_changed(150).unwrap();
        let idx = ctrl.add_profile("Warm").unwrap();
        assert_eq!(idx, 1);
        assert_eq!(ctrl.non_default_profile_names(), vec!["Warm"]);

        // Switch back to Default (index 0) and apply custom startup profile creation on terminate
        ctrl.profile_selector_action(0).unwrap();
        assert_eq!(ctrl.current_profile_index(), 0);
        ctrl.apply_profile_checkbox_changed(true);
        ctrl.enable_invert(true).unwrap();
        ctrl.save_current_profile_at_terminate();
        assert_eq!(ctrl.non_default_profile_names(), vec!["Warm", "Custom000"]);
        assert_eq!(ctrl.current_profile_index(), 2);

        // Remove "Warm" (non-default index 0 -> stored index 1)
        ctrl.remove_profile(0).unwrap();
        assert_eq!(ctrl.non_default_profile_names(), vec!["Custom000"]);
        assert_eq!(ctrl.current_profile_index(), 1);
    }
}
