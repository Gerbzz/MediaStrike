//! Pure-Rust port of `videolan/vlc` `lib/video.c`.
//!
//! Upstream source: `lib/video.c` (LibVLC video control API).
//! Copyright (C) 2005-2010 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Default field of view in degrees (`FIELD_OF_VIEW_DEGREES_DEFAULT`).
pub const FIELD_OF_VIEW_DEGREES_DEFAULT: f32 = 80.0;
/// Maximum field of view in degrees (`FIELD_OF_VIEW_DEGREES_MAX`).
pub const FIELD_OF_VIEW_DEGREES_MAX: f32 = 150.0;
/// Minimum field of view in degrees (`FIELD_OF_VIEW_DEGREES_MIN`).
pub const FIELD_OF_VIEW_DEGREES_MIN: f32 = 20.0;

/// Valid deinterlace mode names accepted by `libvlc_video_set_deinterlace`.
pub const VALID_DEINTERLACE_MODES: [&str; 11] = [
    "blend",
    "bob",
    "discard",
    "linear",
    "mean",
    "x",
    "yadif",
    "yadif2x",
    "phosphor",
    "ivtc",
    "auto",
];

/// Converts a `VlcTick` to microseconds (`US_FROM_VLC_TICK`).
pub const fn us_from_vlc_tick(tick: VlcTick) -> i64 {
    tick.saturating_mul(1_000_000) / CLOCK_FREQ
}

/// Converts microseconds to a `VlcTick` (`VLC_TICK_FROM_US`).
pub const fn vlc_tick_from_us(us: i64) -> VlcTick {
    us.saturating_mul(CLOCK_FREQ) / 1_000_000
}

/// Video fitting mode inside the display area (`libvlc_video_fit_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum LibvlcVideoFitMode {
    /// Explicit zoom set by `libvlc_video_set_scale`.
    #[default]
    None = 0,
    /// Fit inside / to smallest display dimension.
    Smaller = 1,
    /// Fit outside / to largest display dimension.
    Larger = 2,
    /// Fit to display width.
    Width = 3,
    /// Fit to display height.
    Height = 4,
}

impl LibvlcVideoFitMode {
    /// Converts a raw integer variable value into `LibvlcVideoFitMode`.
    pub const fn from_i64(v: i64) -> Self {
        match v {
            1 => Self::Smaller,
            2 => Self::Larger,
            3 => Self::Width,
            4 => Self::Height,
            _ => Self::None,
        }
    }

    /// Returns the integer representation for variable storage.
    pub const fn as_i64(self) -> i64 {
        self as i32 as i64
    }
}

/// Video stereo output modes (`libvlc_video_stereo_mode_t`).
///
/// Values match `video_stereo_output_t` (`VIDEO_STEREO_OUTPUT_*`) as asserted
/// in `libvlc_video_get_video_stereo_mode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum LibvlcVideoStereoMode {
    #[default]
    Auto = 0,
    Stereo = 1,
    LeftEye = 2,
    RightEye = 3,
    SideBySide = 4,
}

impl LibvlcVideoStereoMode {
    /// Converts a raw integer variable value into `LibvlcVideoStereoMode`.
    pub const fn from_i64(v: i64) -> Self {
        match v {
            1 => Self::Stereo,
            2 => Self::LeftEye,
            3 => Self::RightEye,
            4 => Self::SideBySide,
            _ => Self::Auto,
        }
    }

    /// Returns the integer representation for variable storage.
    pub const fn as_i64(self) -> i64 {
        self as i32 as i64
    }
}

/// Video projection modes (`libvlc_video_projection_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum LibvlcVideoProjection {
    #[default]
    Rectangular = 0,
    /// 360 spherical projection.
    Equirectangular = 1,
    /// Standard cubemap layout.
    CubemapLayoutStandard = 0x100,
}

impl LibvlcVideoProjection {
    /// Converts a raw integer into `LibvlcVideoProjection`, if valid.
    pub const fn from_i64(v: i64) -> Option<Self> {
        match v {
            0 => Some(Self::Rectangular),
            1 => Some(Self::Equirectangular),
            0x100 => Some(Self::CubemapLayoutStandard),
            _ => None,
        }
    }

    /// Returns the integer representation for variable storage.
    pub const fn as_i64(self) -> i64 {
        self as i32 as i64
    }
}

/// Teletext key actions (`libvlc_teletext_key_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum LibvlcTeletextKey {
    Red = (b'r' as i32) << 16,
    Green = (b'g' as i32) << 16,
    Yellow = (b'y' as i32) << 16,
    Blue = (b'b' as i32) << 16,
    Index = (b'i' as i32) << 16,
}

impl LibvlcTeletextKey {
    /// Returns `true` if `page` matches one of the defined teletext key codes.
    pub const fn is_valid_key(page: i32) -> bool {
        page == Self::Red as i32
            || page == Self::Green as i32
            || page == Self::Yellow as i32
            || page == Self::Blue as i32
            || page == Self::Index as i32
    }
}

/// Marquee options (`libvlc_video_marquee_option_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum LibvlcVideoMarqueeOption {
    Enable = 0,
    Text = 1,
    Color = 2,
    Opacity = 3,
    Position = 4,
    Refresh = 5,
    Size = 6,
    Timeout = 7,
    X = 8,
    Y = 9,
}

/// Logo options (`libvlc_video_logo_option_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum LibvlcVideoLogoOption {
    Enable = 0,
    File = 1,
    X = 2,
    Y = 3,
    Delay = 4,
    Repeat = 5,
    Opacity = 6,
    Position = 7,
}

/// Adjust filter options (`libvlc_video_adjust_option_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum LibvlcVideoAdjustOption {
    Enable = 0,
    Contrast = 1,
    Brightness = 2,
    Hue = 3,
    Saturation = 4,
    Gamma = 5,
}

/// Public 360 viewpoint descriptor (`libvlc_video_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct LibvlcVideoViewpoint {
    pub f_yaw: f32,
    pub f_pitch: f32,
    pub f_roll: f32,
    pub f_field_of_view: f32,
}

/// Internal player viewpoint (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

impl Default for VlcViewpoint {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: FIELD_OF_VIEW_DEGREES_DEFAULT,
        }
    }
}

impl VlcViewpoint {
    /// Sets Euler angles (in degrees) on this viewpoint (`vlc_viewpoint_from_euler`).
    pub fn from_euler(&mut self, yaw: f32, pitch: f32, roll: f32) {
        self.yaw = yaw;
        self.pitch = pitch;
        self.roll = roll;
    }

    /// Clamps FOV and wraps Euler angles to `(-360, 360)` (`vlc_viewpoint_clip`).
    pub fn clip(&mut self) {
        self.yaw %= 360.0;
        self.pitch %= 360.0;
        self.roll %= 360.0;
        self.fov = self
            .fov
            .clamp(FIELD_OF_VIEW_DEGREES_MIN, FIELD_OF_VIEW_DEGREES_MAX);
    }
}

/// Relative vs absolute update mode (`enum vlc_player_whence`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerWhence {
    Absolute,
    Relative,
}

/// Category of a filter module inspected by `get_filter_str`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FilterModuleType {
    /// `"video filter"` -> `"video-filter"`
    VideoFilter,
    /// `"sub source"` -> `"sub-source"`
    SubSource,
    /// `"sub filter"` -> `"sub-filter"`
    SubFilter,
    /// Module exists, but provides an unsupported capability for video filter helpers.
    Unknown,
}

impl FilterModuleType {
    /// Returns the VLC object variable name for this filter category.
    pub const fn var_name(self) -> Option<&'static str> {
        match self {
            Self::VideoFilter => Some("video-filter"),
            Self::SubSource => Some("sub-source"),
            Self::SubFilter => Some("sub-filter"),
            Self::Unknown => None,
        }
    }
}

/// Variable kind stored in `OptSpec` (`opt_t::type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum OptVarType {
    /// Special type `0`: enables/disables the filter in its module-chain string.
    Enabler,
    /// `VLC_VAR_INTEGER`
    Integer,
    /// `VLC_VAR_FLOAT`
    Float,
    /// `VLC_VAR_STRING`
    String,
}

/// Option descriptor entry (`opt_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OptSpec {
    pub name: &'static str,
    pub var_type: OptVarType,
}

const MARQ_OPTIONS: [OptSpec; 10] = [
    OptSpec { name: "marq", var_type: OptVarType::Enabler },
    OptSpec { name: "marq-marquee", var_type: OptVarType::String },
    OptSpec { name: "marq-color", var_type: OptVarType::Integer },
    OptSpec { name: "marq-opacity", var_type: OptVarType::Integer },
    OptSpec { name: "marq-position", var_type: OptVarType::Integer },
    OptSpec { name: "marq-refresh", var_type: OptVarType::Integer },
    OptSpec { name: "marq-size", var_type: OptVarType::Integer },
    OptSpec { name: "marq-timeout", var_type: OptVarType::Integer },
    OptSpec { name: "marq-x", var_type: OptVarType::Integer },
    OptSpec { name: "marq-y", var_type: OptVarType::Integer },
];

const LOGO_OPTIONS: [OptSpec; 8] = [
    OptSpec { name: "logo", var_type: OptVarType::Enabler },
    OptSpec { name: "logo-file", var_type: OptVarType::String },
    OptSpec { name: "logo-x", var_type: OptVarType::Integer },
    OptSpec { name: "logo-y", var_type: OptVarType::Integer },
    OptSpec { name: "logo-delay", var_type: OptVarType::Integer },
    OptSpec { name: "logo-repeat", var_type: OptVarType::Integer },
    OptSpec { name: "logo-opacity", var_type: OptVarType::Integer },
    OptSpec { name: "logo-position", var_type: OptVarType::Integer },
];

const ADJUST_OPTIONS: [OptSpec; 6] = [
    OptSpec { name: "adjust", var_type: OptVarType::Enabler },
    OptSpec { name: "contrast", var_type: OptVarType::Float },
    OptSpec { name: "brightness", var_type: OptVarType::Float },
    OptSpec { name: "hue", var_type: OptVarType::Float },
    OptSpec { name: "saturation", var_type: OptVarType::Float },
    OptSpec { name: "gamma", var_type: OptVarType::Float },
];

/// Selected video track dimensions used by `libvlc_video_get_size`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoTrackSize {
    pub width: u32,
    pub height: u32,
}

/// Variable store mirroring VLC's `var_*` object property bag.
#[derive(Debug, Clone, Default)]
pub struct VarStore {
    vars: HashMap<String, VlcValue>,
    triggered_callbacks: Vec<String>,
}

impl VarStore {
    /// Creates an empty variable store.
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_bool(&mut self, name: &str, val: bool) {
        self.vars.insert(name.to_string(), VlcValue::Bool(val));
    }

    pub fn get_bool(&self, name: &str) -> bool {
        match self.vars.get(name) {
            Some(VlcValue::Bool(b)) => *b,
            _ => false,
        }
    }

    pub fn toggle_bool(&mut self, name: &str) -> bool {
        let next = !self.get_bool(name);
        self.set_bool(name, next);
        next
    }

    pub fn set_integer(&mut self, name: &str, val: i64) {
        self.vars.insert(name.to_string(), VlcValue::Int(val));
    }

    pub fn get_integer(&self, name: &str) -> i64 {
        match self.vars.get(name) {
            Some(VlcValue::Int(i)) => *i,
            _ => 0,
        }
    }

    pub fn set_float(&mut self, name: &str, val: f32) {
        self.vars.insert(name.to_string(), VlcValue::Float(val));
    }

    pub fn get_float(&self, name: &str) -> f32 {
        match self.vars.get(name) {
            Some(VlcValue::Float(f)) => *f,
            _ => 0.0,
        }
    }

    pub fn set_string(&mut self, name: &str, val: &str) {
        self.vars
            .insert(name.to_string(), VlcValue::String(val.to_string()));
    }

    pub fn get_string(&self, name: &str) -> Option<String> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) => Some(s.clone()),
            _ => None,
        }
    }

    pub fn get_non_empty_string(&self, name: &str) -> Option<String> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) if !s.is_empty() => Some(s.clone()),
            _ => None,
        }
    }

    pub fn set_coords(&mut self, name: &str, x: i32, y: i32) {
        self.vars
            .insert(name.to_string(), VlcValue::Coords { x, y });
    }

    pub fn get_coords(&self, name: &str) -> (i32, i32) {
        match self.vars.get(name) {
            Some(VlcValue::Coords { x, y }) => (*x, *y),
            _ => (0, 0),
        }
    }

    pub fn set_checked(&mut self, name: &str, expected: OptVarType, val: VlcValue) -> bool {
        let matches = matches!(
            (expected, &val),
            (OptVarType::Integer, VlcValue::Int(_))
                | (OptVarType::Float, VlcValue::Float(_))
                | (OptVarType::String, VlcValue::String(_))
        );
        if matches {
            self.vars.insert(name.to_string(), val);
            true
        } else {
            false
        }
    }

    pub fn trigger_callback(&mut self, name: &str) {
        self.triggered_callbacks.push(name.to_string());
    }

    pub fn triggered_callbacks(&self) -> &[String] {
        &self.triggered_callbacks
    }
}

/// Active video output thread representation (`vout_thread_t`).
#[derive(Debug, Default)]
pub struct VoutThread {
    inner: Mutex<VarStore>,
}

impl VoutThread {
    /// Creates a new `VoutThread` with an empty variable store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Runs a closure with read/write access to this vout's variables.
    pub fn with_vars<R>(&self, f: impl FnOnce(&mut VarStore) -> R) -> R {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut guard)
    }
}

#[derive(Debug)]
struct VlcPlayerInner {
    vouts: Vec<Arc<VoutThread>>,
    selected_video_track: Option<VideoTrackSize>,
    viewpoint: VlcViewpoint,
    subtitle_delay: VlcTick,
    subtitle_text_scale: u32,
    teletext_enabled: bool,
    teletext_page: i32,
    teletext_transparent: bool,
    filter_modules: HashMap<String, FilterModuleType>,
}

impl Default for VlcPlayerInner {
    fn default() -> Self {
        let mut filter_modules = HashMap::new();
        filter_modules.insert("marq".to_string(), FilterModuleType::SubSource);
        filter_modules.insert("logo".to_string(), FilterModuleType::SubSource);
        filter_modules.insert("adjust".to_string(), FilterModuleType::VideoFilter);
        Self {
            vouts: Vec::new(),
            selected_video_track: None,
            viewpoint: VlcViewpoint::default(),
            subtitle_delay: 0,
            subtitle_text_scale: 100,
            teletext_enabled: false,
            teletext_page: 0,
            teletext_transparent: false,
            filter_modules,
        }
    }
}

/// Internal player state backing `libvlc_media_player_t::player`.
#[derive(Debug, Default)]
pub struct VlcPlayer {
    inner: Mutex<VlcPlayerInner>,
}

impl VlcPlayer {
    /// Creates a new `VlcPlayer` with default filter modules registered.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers or replaces a filter module capability entry.
    pub fn register_filter_module(&self, name: &str, kind: FilterModuleType) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.filter_modules.insert(name.to_string(), kind);
    }

    /// Attaches an active video output to the player.
    pub fn add_vout(&self, vout: Arc<VoutThread>) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.vouts.push(vout);
    }

    /// Removes all attached video outputs.
    pub fn clear_vouts(&self) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.vouts.clear();
    }

    /// Sets or clears the currently selected video track dimensions.
    pub fn set_selected_video_track(&self, track: Option<VideoTrackSize>) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.selected_video_track = track;
    }

    /// Holds references to all active vouts (`vlc_player_vout_HoldAll`).
    pub fn vout_hold_all(&self) -> Vec<Arc<VoutThread>> {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.vouts.clone()
    }

    /// Returns the current viewpoint (`vlc_viewpoint_t`).
    pub fn viewpoint(&self) -> VlcViewpoint {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.viewpoint
    }

    /// Updates the player viewpoint (`vlc_player_UpdateViewpoint`).
    pub fn update_viewpoint(&self, update: &VlcViewpoint, whence: VlcPlayerWhence) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        match whence {
            VlcPlayerWhence::Absolute => {
                guard.viewpoint = *update;
            }
            VlcPlayerWhence::Relative => {
                guard.viewpoint.yaw += update.yaw;
                guard.viewpoint.pitch += update.pitch;
                guard.viewpoint.roll += update.roll;
                guard.viewpoint.fov += update.fov;
            }
        }
        guard.viewpoint.clip();
    }

    /// Returns the current subtitle delay (`vlc_player_GetSubtitleDelay`).
    pub fn subtitle_delay(&self) -> VlcTick {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.subtitle_delay
    }

    /// Sets the subtitle delay (`vlc_player_SetSubtitleDelay`).
    pub fn set_subtitle_delay(&self, delay: VlcTick, whence: VlcPlayerWhence) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        match whence {
            VlcPlayerWhence::Absolute => guard.subtitle_delay = delay,
            VlcPlayerWhence::Relative => {
                guard.subtitle_delay = guard.subtitle_delay.saturating_add(delay);
            }
        }
    }

    /// Returns the subtitle text scale percentage (`vlc_player_GetSubtitleTextScale`).
    pub fn subtitle_text_scale(&self) -> u32 {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.subtitle_text_scale
    }

    /// Sets the subtitle text scale percentage (`vlc_player_SetSubtitleTextScale`).
    pub fn set_subtitle_text_scale(&self, scale: u32) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.subtitle_text_scale = scale;
    }

    /// Returns whether teletext is currently enabled.
    pub fn is_teletext_enabled(&self) -> bool {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.teletext_enabled
    }

    /// Returns the currently selected teletext page.
    pub fn teletext_page(&self) -> i32 {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.teletext_page
    }
}

/// LibVLC media player state (`libvlc_media_player_t`).
#[derive(Debug)]
pub struct LibvlcMediaPlayer {
    pub vars: VarStore,
    pub player: VlcPlayer,
    errors: Vec<String>,
}

impl Default for LibvlcMediaPlayer {
    fn default() -> Self {
        Self::new()
    }
}

impl LibvlcMediaPlayer {
    /// Creates a new media player with default variables matching VLC defaults.
    pub fn new() -> Self {
        let mut vars = VarStore::new();
        vars.set_integer("deinterlace", -1);
        vars.set_float("zoom", 1.0);
        vars.set_bool("autoscale", true);
        Self {
            vars,
            player: VlcPlayer::new(),
            errors: Vec::new(),
        }
    }

    /// Returns recorded `libvlc_printerr` / `msg_Err` diagnostics.
    pub fn errors(&self) -> &[String] {
        &self.errors
    }

    fn record_error(&mut self, msg: impl Into<String>) {
        self.errors.push(msg.into());
    }

    fn get_vouts(&self) -> Vec<Arc<VoutThread>> {
        self.player.vout_hold_all()
    }

    fn get_vout(&mut self, num: usize) -> Option<Arc<VoutThread>> {
        let vouts = self.get_vouts();
        if let Some(vout) = vouts.get(num) {
            Some(Arc::clone(vout))
        } else {
            self.record_error("Video output not active");
            None
        }
    }

    fn find_sub_source_by_name(&mut self, name: &str) -> bool {
        let Some(vout) = self.get_vout(0) else {
            return false;
        };
        let sources = vout.with_vars(|v| v.get_string("sub-source"));
        match sources {
            Some(s) => s.contains(name),
            None => {
                self.record_error(format!("{name} not enabled"));
                false
            }
        }
    }

    fn get_filter_str(
        &mut self,
        name: &str,
        add: bool,
    ) -> VlcResult<(&'static str, String)> {
        let kind = {
            let guard = self.player.inner.lock().unwrap_or_else(|e| e.into_inner());
            guard.filter_modules.get(name).copied()
        };
        let Some(kind) = kind else {
            let msg = format!("Unable to find filter module \"{name}\".");
            self.record_error(msg.clone());
            return Err(VlcError::Generic(msg));
        };
        let Some(filter_type) = kind.var_name() else {
            let msg = "Unknown video filter type.".to_string();
            self.record_error(msg.clone());
            return Err(VlcError::Generic(msg));
        };

        let current = self.vars.get_string(filter_type).unwrap_or_default();
        if add {
            if current.contains(name) {
                return Err(VlcError::Generic(format!(
                    "filter \"{name}\" already present"
                )));
            }
            let next = if current.is_empty() {
                name.to_string()
            } else {
                format!("{current}:{name}")
            };
            Ok((filter_type, next))
        } else if let Some(idx) = current.find(name) {
            let after = idx + name.len();
            let skip_colon = usize::from(current.as_bytes().get(after) == Some(&b':'));
            let mut next = String::with_capacity(current.len());
            next.push_str(&current[..idx]);
            next.push_str(&current[after + skip_colon..]);
            if next.ends_with(':') {
                next.pop();
            }
            Ok((filter_type, next))
        } else {
            Err(VlcError::Generic(format!(
                "filter \"{name}\" not present"
            )))
        }
    }

    fn set_value(
        &mut self,
        name: &str,
        opt: Option<&OptSpec>,
        expected_type: OptVarType,
        val: VlcValue,
        b_sub_source: bool,
    ) {
        let Some(opt) = opt else {
            return;
        };

        let (opt_name, var_type, new_val) = match opt.var_type {
            OptVarType::Enabler => {
                let enable = match val {
                    VlcValue::Int(i) => i != 0,
                    _ => {
                        self.record_error(format!("Invalid argument to {name}"));
                        return;
                    }
                };
                match self.get_filter_str(opt.name, enable) {
                    Ok((filter_type, filter_str)) => {
                        (filter_type, OptVarType::String, VlcValue::String(filter_str))
                    }
                    Err(_) => return,
                }
            }
            OptVarType::Integer | OptVarType::Float | OptVarType::String => {
                if expected_type != opt.var_type {
                    self.record_error(format!("Invalid argument to {name}"));
                    return;
                }
                (opt.name, opt.var_type, val)
            }
        };

        self.vars.set_checked(opt_name, var_type, new_val.clone());

        let vouts = self.get_vouts();
        for vout in vouts {
            vout.with_vars(|v| {
                v.set_checked(opt_name, var_type, new_val.clone());
                if b_sub_source {
                    v.trigger_callback("sub-source");
                }
            });
        }
    }

    fn get_int(&mut self, name: &str, opt: Option<&OptSpec>) -> i32 {
        let Some(opt) = opt else {
            return 0;
        };
        match opt.var_type {
            OptVarType::Enabler => i32::from(self.find_sub_source_by_name(name)),
            OptVarType::Integer => self.vars.get_integer(opt.name) as i32,
            OptVarType::Float => self.vars.get_float(opt.name).round() as i32,
            OptVarType::String => {
                self.record_error(format!("Invalid argument to {name} in get int"));
                0
            }
        }
    }

    fn get_float(&mut self, name: &str, opt: Option<&OptSpec>) -> f32 {
        let Some(opt) = opt else {
            return 0.0;
        };
        if opt.var_type != OptVarType::Float {
            self.record_error(format!("Invalid argument to {name} in get float"));
            return 0.0;
        }
        self.vars.get_float(opt.name)
    }

    fn marq_option_bynumber(&mut self, option: u32) -> Option<&'static OptSpec> {
        let opt = MARQ_OPTIONS.get(option as usize);
        if opt.is_none() {
            self.record_error("Unknown marquee option");
        }
        opt
    }

    fn logo_option_bynumber(&mut self, option: u32) -> Option<&'static OptSpec> {
        let opt = LOGO_OPTIONS.get(option as usize);
        if opt.is_none() {
            self.record_error("Unknown logo option");
        }
        opt
    }

    fn adjust_option_bynumber(&mut self, option: u32) -> Option<&'static OptSpec> {
        let opt = ADJUST_OPTIONS.get(option as usize);
        if opt.is_none() {
            self.record_error("Unknown adjust option");
        }
        opt
    }
}

/// Enable or disable fullscreen (`libvlc_set_fullscreen`).
pub fn libvlc_set_fullscreen(p_mi: &mut LibvlcMediaPlayer, b_fullscreen: bool) {
    p_mi.vars.set_bool("fullscreen", b_fullscreen);
    for vout in p_mi.get_vouts() {
        vout.with_vars(|v| v.set_bool("fullscreen", b_fullscreen));
    }
}

/// Get current fullscreen status (`libvlc_get_fullscreen`).
pub fn libvlc_get_fullscreen(p_mi: &LibvlcMediaPlayer) -> bool {
    p_mi.vars.get_bool("fullscreen")
}

/// Toggle fullscreen status on video outputs (`libvlc_toggle_fullscreen`).
pub fn libvlc_toggle_fullscreen(p_mi: &mut LibvlcMediaPlayer) {
    let b_fullscreen = p_mi.vars.toggle_bool("fullscreen");
    for vout in p_mi.get_vouts() {
        vout.with_vars(|v| v.set_bool("fullscreen", b_fullscreen));
    }
}

/// Enable or disable key press event handling (`libvlc_video_set_key_input`).
pub fn libvlc_video_set_key_input(p_mi: &mut LibvlcMediaPlayer, on: u32) {
    p_mi.vars.set_bool("keyboard-events", on != 0);
}

/// Enable or disable mouse click event handling (`libvlc_video_set_mouse_input`).
pub fn libvlc_video_set_mouse_input(p_mi: &mut LibvlcMediaPlayer, on: u32) {
    p_mi.vars.set_bool("mouse-events", on != 0);
}

/// Take a snapshot of the specified video window (`libvlc_video_take_snapshot`).
pub fn libvlc_video_take_snapshot(
    p_mi: &mut LibvlcMediaPlayer,
    num: u32,
    filepath: &str,
    width: u32,
    height: u32,
) -> VlcResult<()> {
    let Some(vout) = p_mi.get_vout(num as usize) else {
        return Err(VlcError::NoObj);
    };
    vout.with_vars(|v| {
        v.set_integer("snapshot-width", i64::from(width));
        v.set_integer("snapshot-height", i64::from(height));
        v.set_string("snapshot-path", filepath);
        v.set_string("snapshot-format", "png");
        v.trigger_callback("video-snapshot");
    });
    Ok(())
}

/// Get the pixel dimensions of the selected video track (`libvlc_video_get_size`).
pub fn libvlc_video_get_size(
    p_mi: &LibvlcMediaPlayer,
    _ignored: u32,
) -> VlcResult<(u32, u32)> {
    let guard = p_mi.player.inner.lock().unwrap_or_else(|e| e.into_inner());
    match guard.selected_video_track {
        Some(track) => Ok((track.width, track.height)),
        None => Err(VlcError::NotFound("no selected video track".to_string())),
    }
}

/// Get the mouse pointer coordinates over a video (`libvlc_video_get_cursor`).
pub fn libvlc_video_get_cursor(
    mp: &mut LibvlcMediaPlayer,
    num: u32,
) -> VlcResult<(i32, i32)> {
    let Some(vout) = mp.get_vout(num as usize) else {
        return Err(VlcError::NoObj);
    };
    Ok(vout.with_vars(|v| v.get_coords("mouse-moved")))
}

/// Return the number of active video outputs (`libvlc_media_player_has_vout`).
pub fn libvlc_media_player_has_vout(p_mi: &LibvlcMediaPlayer) -> u32 {
    p_mi.get_vouts().len() as u32
}

/// Get the current video scaling factor, or `0.0` if autoscale is active (`libvlc_video_get_scale`).
pub fn libvlc_video_get_scale(mp: &LibvlcMediaPlayer) -> f32 {
    let mut scale = mp.vars.get_float("zoom");
    if mp.vars.get_bool("autoscale") {
        scale = 0.0;
    }
    scale
}

/// Set the video scaling factor (`libvlc_video_set_scale`).
pub fn libvlc_video_set_scale(p_mp: &mut LibvlcMediaPlayer, scale: f32) {
    if scale.is_finite() && scale != 0.0 {
        p_mp.vars.set_float("zoom", scale);
    }
    p_mp.vars.set_bool("autoscale", scale == 0.0);

    for vout in p_mp.get_vouts() {
        vout.with_vars(|v| {
            if scale.is_finite() && scale != 0.0 {
                v.set_float("zoom", scale);
            }
            v.set_bool("autoscale", scale == 0.0);
        });
    }
}

/// Get current video aspect ratio, or `None` if unspecified (`libvlc_video_get_aspect_ratio`).
pub fn libvlc_video_get_aspect_ratio(p_mi: &LibvlcMediaPlayer) -> Option<String> {
    p_mi.vars.get_non_empty_string("aspect-ratio")
}

/// Set new video aspect ratio (`libvlc_video_set_aspect_ratio`).
pub fn libvlc_video_set_aspect_ratio(p_mi: &mut LibvlcMediaPlayer, aspect: Option<&str>) {
    let aspect = aspect.unwrap_or("");
    p_mi.vars.set_string("aspect-ratio", aspect);
    for vout in p_mi.get_vouts() {
        vout.with_vars(|v| v.set_string("aspect-ratio", aspect));
    }
}

/// Get current video display fit mode (`libvlc_video_get_display_fit`).
pub fn libvlc_video_get_display_fit(p_mi: &LibvlcMediaPlayer) -> LibvlcVideoFitMode {
    LibvlcVideoFitMode::from_i64(p_mi.vars.get_integer("fit"))
}

/// Set new video display fit mode (`libvlc_video_set_display_fit`).
pub fn libvlc_video_set_display_fit(
    p_mi: &mut LibvlcMediaPlayer,
    fit: LibvlcVideoFitMode,
) {
    let fit_val = fit.as_i64();
    p_mi.vars.set_integer("fit", fit_val);
    for vout in p_mi.get_vouts() {
        vout.with_vars(|v| v.set_integer("fit", fit_val));
    }
}

/// Create a zero-initialized video viewpoint (`libvlc_video_new_viewpoint`).
pub fn libvlc_video_new_viewpoint() -> LibvlcVideoViewpoint {
    LibvlcVideoViewpoint::default()
}

/// Update the video viewpoint information (`libvlc_video_update_viewpoint`).
pub fn libvlc_video_update_viewpoint(
    p_mi: &LibvlcMediaPlayer,
    viewpoint: &LibvlcVideoViewpoint,
    b_absolute: bool,
) -> VlcResult<()> {
    let mut update = VlcViewpoint {
        fov: viewpoint.f_field_of_view,
        ..VlcViewpoint::default()
    };
    update.from_euler(viewpoint.f_yaw, viewpoint.f_pitch, viewpoint.f_roll);
    let whence = if b_absolute {
        VlcPlayerWhence::Absolute
    } else {
        VlcPlayerWhence::Relative
    };
    p_mi.player.update_viewpoint(&update, whence);
    Ok(())
}

/// Get current video stereo mode (`libvlc_video_get_video_stereo_mode`).
pub fn libvlc_video_get_video_stereo_mode(
    p_mi: &LibvlcMediaPlayer,
) -> LibvlcVideoStereoMode {
    LibvlcVideoStereoMode::from_i64(p_mi.vars.get_integer("video-stereo-mode"))
}

/// Set new video stereo mode (`libvlc_video_set_video_stereo_mode`).
pub fn libvlc_video_set_video_stereo_mode(
    p_mi: &mut LibvlcMediaPlayer,
    mode: LibvlcVideoStereoMode,
) {
    let mode_val = mode.as_i64();
    p_mi.vars.set_integer("video-stereo-mode", mode_val);
    for vout in p_mi.get_vouts() {
        vout.with_vars(|v| v.set_integer("video-stereo-mode", mode_val));
    }
}

/// Get the current subtitle delay in microseconds (`libvlc_video_get_spu_delay`).
pub fn libvlc_video_get_spu_delay(p_mi: &LibvlcMediaPlayer) -> i64 {
    us_from_vlc_tick(p_mi.player.subtitle_delay())
}

/// Set the subtitle delay in microseconds (`libvlc_video_set_spu_delay`).
pub fn libvlc_video_set_spu_delay(p_mi: &LibvlcMediaPlayer, delay_us: i64) -> VlcResult<()> {
    p_mi.player
        .set_subtitle_delay(vlc_tick_from_us(delay_us), VlcPlayerWhence::Absolute);
    Ok(())
}

/// Get the current subtitle text scale (`libvlc_video_get_spu_text_scale`).
pub fn libvlc_video_get_spu_text_scale(p_mi: &LibvlcMediaPlayer) -> f32 {
    p_mi.player.subtitle_text_scale() as f32 / 100.0
}

/// Set the subtitle text scale (`libvlc_video_set_spu_text_scale`).
pub fn libvlc_video_set_spu_text_scale(p_mi: &LibvlcMediaPlayer, scale: f32) {
    let scaled = (scale * 100.0).round();
    let pct = if scaled.is_finite() && scaled >= 0.0 {
        scaled.min(u32::MAX as f32) as u32
    } else {
        0
    };
    p_mi.player.set_subtitle_text_scale(pct);
}

fn libvlc_video_set_crop(mp: &mut LibvlcMediaPlayer, geometry: &str) {
    mp.vars.set_string("crop", geometry);
    for vout in mp.get_vouts() {
        vout.with_vars(|v| v.set_string("crop", geometry));
    }
}

/// Set or unset the video crop ratio (`libvlc_video_set_crop_ratio`).
pub fn libvlc_video_set_crop_ratio(mp: &mut LibvlcMediaPlayer, num: u32, den: u32) {
    if den == 0 {
        libvlc_video_set_crop(mp, "");
    } else {
        let geometry = format!("{num}:{den}");
        libvlc_video_set_crop(mp, &geometry);
    }
}

/// Set the video crop window (`libvlc_video_set_crop_window`).
pub fn libvlc_video_set_crop_window(
    mp: &mut LibvlcMediaPlayer,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
) {
    assert!(width != 0 && height != 0, "crop window dimensions must be non-zero");
    let geometry = format!("{width}x{height}+{x}+{y}");
    libvlc_video_set_crop(mp, &geometry);
}

/// Set the video crop borders (`libvlc_video_set_crop_border`).
pub fn libvlc_video_set_crop_border(
    mp: &mut LibvlcMediaPlayer,
    left: u32,
    right: u32,
    top: u32,
    bottom: u32,
) {
    let geometry = format!("{left}+{top}+{right}+{bottom}");
    libvlc_video_set_crop(mp, &geometry);
}

/// Get current teletext page requested (`libvlc_video_get_teletext`).
pub fn libvlc_video_get_teletext(p_mi: &LibvlcMediaPlayer) -> i32 {
    p_mi.vars.get_integer("vbi-page") as i32
}

/// Set new teletext page or teletext key action (`libvlc_video_set_teletext`).
pub fn libvlc_video_set_teletext(p_mi: &mut LibvlcMediaPlayer, page: i32) {
    let mut err: Option<&'static str> = None;
    {
        let mut guard = p_mi.player.inner.lock().unwrap_or_else(|e| e.into_inner());
        if page == 0 {
            guard.teletext_enabled = false;
        } else if page > 0 {
            if page >= 1000 && !LibvlcTeletextKey::is_valid_key(page) {
                err = Some("Invalid key action");
            } else {
                guard.teletext_enabled = true;
                guard.teletext_page = page;
            }
        } else {
            err = Some("Invalid page number");
        }
    }
    if let Some(msg) = err {
        p_mi.record_error(msg);
    } else if page >= 0 {
        p_mi.vars.set_integer("vbi-page", i64::from(page));
    }
}

/// Set teletext background transparency (`libvlc_video_set_teletext_transparency`).
pub fn libvlc_video_set_teletext_transparency(
    p_mi: &LibvlcMediaPlayer,
    transparent: bool,
) {
    let mut guard = p_mi.player.inner.lock().unwrap_or_else(|e| e.into_inner());
    guard.teletext_transparent = transparent;
}

/// Get teletext background transparency (`libvlc_video_get_teletext_transparency`).
pub fn libvlc_video_get_teletext_transparency(p_mi: &LibvlcMediaPlayer) -> bool {
    let guard = p_mi.player.inner.lock().unwrap_or_else(|e| e.into_inner());
    guard.teletext_transparent
}

/// Enable, disable, or set auto deinterlace filter (`libvlc_video_set_deinterlace`).
pub fn libvlc_video_set_deinterlace(
    p_mi: &mut LibvlcMediaPlayer,
    mut deinterlace: i32,
    mode: Option<&str>,
) -> VlcResult<()> {
    if deinterlace != 0 && deinterlace != 1 {
        deinterlace = -1;
    }

    if let Some(m) = mode
        && !VALID_DEINTERLACE_MODES.contains(&m)
    {
        return Err(VlcError::InvalidArg(format!(
            "unrecognized deinterlace mode: {m}"
        )));
    }

    if let Some(m) = mode
        && deinterlace != 0
    {
        p_mi.vars.set_string("deinterlace-mode", m);
    }
    p_mi.vars.set_integer("deinterlace", i64::from(deinterlace));

    for vout in p_mi.get_vouts() {
        vout.with_vars(|v| {
            if let Some(m) = mode
                && deinterlace != 0
            {
                v.set_string("deinterlace-mode", m);
            }
            v.set_integer("deinterlace", i64::from(deinterlace));
        });
    }

    Ok(())
}

/// Get deinterlacing tristate (`-1` auto, `0` disabled, `1` enabled) and mode (`libvlc_video_get_deinterlace`).
pub fn libvlc_video_get_deinterlace(mp: &LibvlcMediaPlayer) -> (i32, Option<String>) {
    let tristate = mp.vars.get_integer("deinterlace") as i32;
    let mode = if tristate != 0 {
        mp.vars.get_string("deinterlace-mode")
    } else {
        None
    };
    (tristate, mode)
}

/// Get an integer marquee option value (`libvlc_video_get_marquee_int`).
pub fn libvlc_video_get_marquee_int(p_mi: &mut LibvlcMediaPlayer, option: u32) -> i32 {
    let opt = p_mi.marq_option_bynumber(option);
    p_mi.get_int("marq", opt)
}

/// Enable, disable, or set an integer marquee option (`libvlc_video_set_marquee_int`).
pub fn libvlc_video_set_marquee_int(
    p_mi: &mut LibvlcMediaPlayer,
    option: u32,
    value: i32,
) {
    let opt = p_mi.marq_option_bynumber(option);
    p_mi.set_value(
        "marq",
        opt,
        OptVarType::Integer,
        VlcValue::Int(i64::from(value)),
        true,
    );
}

/// Set a marquee string option (`libvlc_video_set_marquee_string`).
pub fn libvlc_video_set_marquee_string(
    p_mi: &mut LibvlcMediaPlayer,
    option: u32,
    value: &str,
) {
    let opt = p_mi.marq_option_bynumber(option);
    p_mi.set_value(
        "marq",
        opt,
        OptVarType::String,
        VlcValue::String(value.to_string()),
        true,
    );
}

/// Set a logo string option (`libvlc_video_set_logo_string`).
pub fn libvlc_video_set_logo_string(
    p_mi: &mut LibvlcMediaPlayer,
    option: u32,
    value: &str,
) {
    let opt = p_mi.logo_option_bynumber(option);
    p_mi.set_value(
        "logo",
        opt,
        OptVarType::String,
        VlcValue::String(value.to_string()),
        true,
    );
}

/// Set a logo integer option (`libvlc_video_set_logo_int`).
pub fn libvlc_video_set_logo_int(p_mi: &mut LibvlcMediaPlayer, option: u32, value: i32) {
    let opt = p_mi.logo_option_bynumber(option);
    p_mi.set_value(
        "logo",
        opt,
        OptVarType::Integer,
        VlcValue::Int(i64::from(value)),
        true,
    );
}

/// Get a logo integer option (`libvlc_video_get_logo_int`).
pub fn libvlc_video_get_logo_int(p_mi: &mut LibvlcMediaPlayer, option: u32) -> i32 {
    let opt = p_mi.logo_option_bynumber(option);
    p_mi.get_int("logo", opt)
}

/// Set an adjust integer option (`libvlc_video_set_adjust_int`).
pub fn libvlc_video_set_adjust_int(
    p_mi: &mut LibvlcMediaPlayer,
    option: u32,
    value: i32,
) {
    let opt = p_mi.adjust_option_bynumber(option);
    p_mi.set_value(
        "adjust",
        opt,
        OptVarType::Integer,
        VlcValue::Int(i64::from(value)),
        false,
    );
}

/// Get an adjust integer option (`libvlc_video_get_adjust_int`).
pub fn libvlc_video_get_adjust_int(p_mi: &mut LibvlcMediaPlayer, option: u32) -> i32 {
    let opt = p_mi.adjust_option_bynumber(option);
    p_mi.get_int("adjust", opt)
}

/// Set an adjust float option (`libvlc_video_set_adjust_float`).
pub fn libvlc_video_set_adjust_float(
    p_mi: &mut LibvlcMediaPlayer,
    option: u32,
    value: f32,
) {
    let opt = p_mi.adjust_option_bynumber(option);
    p_mi.set_value(
        "adjust",
        opt,
        OptVarType::Float,
        VlcValue::Float(value),
        false,
    );
}

/// Get an adjust float option (`libvlc_video_get_adjust_float`).
pub fn libvlc_video_get_adjust_float(p_mi: &mut LibvlcMediaPlayer, option: u32) -> f32 {
    let opt = p_mi.adjust_option_bynumber(option);
    p_mi.get_float("adjust", opt)
}

/// Unset projection mode on the media player and active vouts (`libvlc_video_unset_projection_mode`).
pub fn libvlc_video_unset_projection_mode(player: &mut LibvlcMediaPlayer) {
    player.vars.set_integer("projection-mode", -1);
    for vout in player.get_vouts() {
        vout.with_vars(|v| v.set_integer("projection-mode", -1));
    }
}

/// Set projection mode on the media player and active vouts (`libvlc_video_set_projection_mode`).
pub fn libvlc_video_set_projection_mode(
    player: &mut LibvlcMediaPlayer,
    projection_mode: LibvlcVideoProjection,
) {
    let mode_val = projection_mode.as_i64();
    player.vars.set_integer("projection-mode", mode_val);
    for vout in player.get_vouts() {
        vout.with_vars(|v| v.set_integer("projection-mode", mode_val));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fullscreen_scale_aspect_and_projection_propagate_to_vouts() {
        let mut mp = LibvlcMediaPlayer::new();
        let vout = Arc::new(VoutThread::new());
        mp.player.add_vout(Arc::clone(&vout));

        assert_eq!(libvlc_media_player_has_vout(&mp), 1);
        libvlc_set_fullscreen(&mut mp, true);
        assert!(libvlc_get_fullscreen(&mp));
        assert!(vout.with_vars(|v| v.get_bool("fullscreen")));

        libvlc_toggle_fullscreen(&mut mp);
        assert!(!libvlc_get_fullscreen(&mp));
        assert!(!vout.with_vars(|v| v.get_bool("fullscreen")));

        libvlc_video_set_scale(&mut mp, 2.5);
        assert_eq!(libvlc_video_get_scale(&mp), 2.5);
        libvlc_video_set_scale(&mut mp, 0.0);
        assert_eq!(libvlc_video_get_scale(&mp), 0.0);
        assert!(vout.with_vars(|v| v.get_bool("autoscale")));

        libvlc_video_set_aspect_ratio(&mut mp, Some("16:9"));
        assert_eq!(libvlc_video_get_aspect_ratio(&mp).as_deref(), Some("16:9"));
        libvlc_video_set_aspect_ratio(&mut mp, None);
        assert_eq!(libvlc_video_get_aspect_ratio(&mp), None);

        libvlc_video_set_display_fit(&mut mp, LibvlcVideoFitMode::Width);
        assert_eq!(libvlc_video_get_display_fit(&mp), LibvlcVideoFitMode::Width);

        libvlc_video_set_video_stereo_mode(&mut mp, LibvlcVideoStereoMode::SideBySide);
        assert_eq!(
            libvlc_video_get_video_stereo_mode(&mp),
            LibvlcVideoStereoMode::SideBySide
        );

        libvlc_video_set_projection_mode(&mut mp, LibvlcVideoProjection::Equirectangular);
        assert_eq!(vout.with_vars(|v| v.get_integer("projection-mode")), 1);
        libvlc_video_unset_projection_mode(&mut mp);
        assert_eq!(vout.with_vars(|v| v.get_integer("projection-mode")), -1);
    }

    #[test]
    fn crop_and_deinterlace_formatting_and_validation() {
        let mut mp = LibvlcMediaPlayer::new();

        libvlc_video_set_crop_ratio(&mut mp, 16, 9);
        assert_eq!(mp.vars.get_string("crop").as_deref(), Some("16:9"));
        libvlc_video_set_crop_ratio(&mut mp, 16, 0);
        assert_eq!(mp.vars.get_string("crop").as_deref(), Some(""));

        libvlc_video_set_crop_window(&mut mp, 10, 20, 640, 480);
        assert_eq!(mp.vars.get_string("crop").as_deref(), Some("640x480+10+20"));

        libvlc_video_set_crop_border(&mut mp, 1, 2, 3, 4);
        assert_eq!(mp.vars.get_string("crop").as_deref(), Some("1+3+2+4"));

        assert!(libvlc_video_set_deinterlace(&mut mp, 1, Some("yadif2x")).is_ok());
        assert_eq!(
            libvlc_video_get_deinterlace(&mp),
            (1, Some("yadif2x".to_string()))
        );

        assert!(libvlc_video_set_deinterlace(&mut mp, 1, Some("invalid-mode")).is_err());
        assert!(libvlc_video_set_deinterlace(&mut mp, 0, None).is_ok());
        assert_eq!(libvlc_video_get_deinterlace(&mp), (0, None));
    }

    #[test]
    fn teletext_viewpoint_and_spu_controls() {
        let mut mp = LibvlcMediaPlayer::new();

        libvlc_video_set_teletext(&mut mp, 100);
        assert!(mp.player.is_teletext_enabled());
        assert_eq!(libvlc_video_get_teletext(&mp), 100);

        libvlc_video_set_teletext(&mut mp, LibvlcTeletextKey::Red as i32);
        assert_eq!(mp.player.teletext_page(), LibvlcTeletextKey::Red as i32);

        libvlc_video_set_teletext(&mut mp, 1000);
        assert_eq!(mp.errors().last().map(String::as_str), Some("Invalid key action"));

        libvlc_video_set_teletext(&mut mp, -5);
        assert_eq!(mp.errors().last().map(String::as_str), Some("Invalid page number"));

        libvlc_video_set_teletext(&mut mp, 0);
        assert!(!mp.player.is_teletext_enabled());

        libvlc_video_set_teletext_transparency(&mp, true);
        assert!(libvlc_video_get_teletext_transparency(&mp));

        let mut vp = libvlc_video_new_viewpoint();
        vp.f_yaw = 45.0;
        vp.f_pitch = -15.0;
        vp.f_field_of_view = 90.0;
        libvlc_video_update_viewpoint(&mp, &vp, true).unwrap();
        libvlc_video_update_viewpoint(&mp, &vp, false).unwrap();
        let current_vp = mp.player.viewpoint();
        assert_eq!(current_vp.yaw, 90.0);
        assert_eq!(current_vp.pitch, -30.0);
        assert_eq!(current_vp.fov, FIELD_OF_VIEW_DEGREES_MAX);

        libvlc_video_set_spu_delay(&mp, 250_000).unwrap();
        assert_eq!(libvlc_video_get_spu_delay(&mp), 250_000);
        libvlc_video_set_spu_text_scale(&mp, 1.5);
        assert_eq!(libvlc_video_get_spu_text_scale(&mp), 1.5);
    }

    #[test]
    fn marquee_logo_adjust_filters_and_snapshot_work() {
        let mut mp = LibvlcMediaPlayer::new();
        let vout = Arc::new(VoutThread::new());
        vout.with_vars(|v| v.set_coords("mouse-moved", 120, 240));
        mp.player.add_vout(Arc::clone(&vout));
        mp.player
            .set_selected_video_track(Some(VideoTrackSize { width: 1920, height: 1080 }));

        assert_eq!(libvlc_video_get_size(&mp, 0).unwrap(), (1920, 1080));
        assert_eq!(libvlc_video_get_cursor(&mut mp, 0).unwrap(), (120, 240));

        libvlc_video_set_marquee_int(&mut mp, LibvlcVideoMarqueeOption::Enable as u32, 1);
        libvlc_video_set_marquee_string(&mut mp, LibvlcVideoMarqueeOption::Text as u32, "Hello");
        assert_eq!(
            libvlc_video_get_marquee_int(&mut mp, LibvlcVideoMarqueeOption::Enable as u32),
            1
        );

        libvlc_video_set_logo_int(&mut mp, LibvlcVideoLogoOption::Enable as u32, 1);
        assert_eq!(
            vout.with_vars(|v| v.get_string("sub-source")).as_deref(),
            Some("marq:logo")
        );
        libvlc_video_set_marquee_int(&mut mp, LibvlcVideoMarqueeOption::Enable as u32, 0);
        assert_eq!(
            vout.with_vars(|v| v.get_string("sub-source")).as_deref(),
            Some("logo")
        );

        libvlc_video_set_adjust_int(&mut mp, LibvlcVideoAdjustOption::Enable as u32, 1);
        libvlc_video_set_adjust_float(&mut mp, LibvlcVideoAdjustOption::Contrast as u32, 1.75);
        assert_eq!(
            libvlc_video_get_adjust_float(&mut mp, LibvlcVideoAdjustOption::Contrast as u32),
            1.75
        );
        assert_eq!(
            libvlc_video_get_adjust_int(&mut mp, LibvlcVideoAdjustOption::Contrast as u32),
            2
        );

        libvlc_video_take_snapshot(&mut mp, 0, "/tmp/snap.png", 1280, 720).unwrap();
        vout.with_vars(|v| {
            assert_eq!(v.get_integer("snapshot-width"), 1280);
            assert_eq!(v.get_integer("snapshot-height"), 720);
            assert_eq!(v.get_string("snapshot-path").as_deref(), Some("/tmp/snap.png"));
            assert_eq!(v.get_string("snapshot-format").as_deref(), Some("png"));
            assert!(v.triggered_callbacks().iter().any(|c| c == "video-snapshot"));
        });
    }
}
