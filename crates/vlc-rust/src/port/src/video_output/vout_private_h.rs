//! Pure-Rust port of `videolan/vlc` `src/video_output/vout_private.h`.
//!
//! Internal video output (`vout`) definitions: interlacing state tracking,
//! display wrapper lifecycle (`vout_OpenWrapper` / `vout_CloseWrapper`), and
//! interlacing support initialization/update hooks.
//!
//! # Provenance
//!
//! Ported from upstream `videolan/vlc`: `src/video_output/vout_private.h`
//! (with behavioral contracts aligned to `src/video_output/interlacing.c`
//! and `src/video_output/vout_wrapper.c`).
//!
//! - Copyright (C) 2008-2018 VLC authors and VideoLAN
//! - Copyright (C) 2008 Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#![allow(non_camel_case_types, non_snake_case)]

use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Header guard constant corresponding to `#define LIBVLC_VOUT_PRIVATE_H 1`.
pub const LIBVLC_VOUT_PRIVATE_H: u32 = 1;

/// Hysteresis duration before leaving interlacing mode (30 seconds).
pub const VOUT_INTERLACING_HYSTERESIS_SEC: i64 = 30;
pub const VOUT_INTERLACING_HYSTERESIS: VlcTick =
    vlc_tick_from_sec(VOUT_INTERLACING_HYSTERESIS_SEC);

/// Supported deinterlace filter mode names.
pub const DEINTERLACE_MODES: &[&str] = &[
    "auto",
    "discard",
    "blend",
    "mean",
    "bob",
    "linear",
    "x",
    "yadif",
    "yadif2x",
    "phosphor",
    "ivtc",
];

/// Projection mode of a video format (`video_projection_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ProjectionMode {
    #[default]
    Rectangular,
    Equirectangular,
    CubemapLayoutStandard,
}

/// Minimal self-contained video format descriptor (`video_format_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
    pub frame_rate: VlcRational,
    pub projection_mode: ProjectionMode,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            sar: VlcRational::new(1, 1),
            frame_rate: VlcRational::new(0, 1),
            projection_mode: ProjectionMode::Rectangular,
        }
    }
}

pub type video_format_t = VideoFormat;

/// Minimal self-contained display configuration (`vout_display_cfg_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VoutDisplayCfg {
    pub width: u32,
    pub height: u32,
    pub is_fullscreen: bool,
    pub sar: VlcRational,
}

impl Default for VoutDisplayCfg {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            is_fullscreen: false,
            sar: VlcRational::new(1, 1),
        }
    }
}

pub type vout_display_cfg_t = VoutDisplayCfg;

/// Minimal self-contained hardware/video context (`vlc_video_context`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcVideoContext {
    pub device_type: u32,
    pub name: String,
}

pub type vlc_video_context = VlcVideoContext;

/// Video output display wrapper handle (`vout_display_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VoutDisplay {
    pub module_list: String,
    pub splitter_name: Option<String>,
    pub cfg: VoutDisplayCfg,
    pub fmt: VideoFormat,
    pub video_context: Option<VlcVideoContext>,
    pub is_open: bool,
}

pub type vout_display_t = VoutDisplay;

/// Video output thread state (`vout_thread_t`) carrying VLC object variables
/// manipulated by the private interlacing and display wrapper helpers.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VoutThread {
    pub vars: HashMap<String, VlcValue>,
    pub interlacing_active: bool,
}

impl VoutThread {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    pub fn get_var(&self, name: &str) -> Option<&VlcValue> {
        self.vars.get(name)
    }

    pub fn get_bool(&self, name: &str) -> Option<bool> {
        match self.vars.get(name) {
            Some(VlcValue::Bool(v)) => Some(*v),
            _ => None,
        }
    }

    pub fn get_int(&self, name: &str) -> Option<i64> {
        match self.vars.get(name) {
            Some(VlcValue::Int(v)) => Some(*v),
            _ => None,
        }
    }

    pub fn get_string(&self, name: &str) -> Option<&str> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }
}

pub type vout_thread_t = VoutThread;

/// Interlacing detection and deinterlacer availability state (`struct vout_interlacing_state_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VoutInterlacingState {
    pub is_interlaced: bool,
    pub has_deint: bool,
    pub date: VlcTick,
}

impl Default for VoutInterlacingState {
    fn default() -> Self {
        Self {
            is_interlaced: false,
            has_deint: false,
            date: VLC_TICK_INVALID,
        }
    }
}

pub type vout_interlacing_state_t = VoutInterlacingState;

/// Returns `true` if `mode` is a recognized VLC deinterlacer mode name.
pub fn deinterlace_is_mode_valid(mode: &str) -> bool {
    DEINTERLACE_MODES.contains(&mode)
}

/// Returns a monotonic-like microsecond tick from `SystemTime` for standalone calls.
fn current_vlc_tick() -> VlcTick {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let micros = dur.as_micros();
    let clamped = micros.min(i64::MAX as u128) as i64;
    if clamped <= VLC_TICK_INVALID {
        VLC_TICK_0
    } else {
        clamped
    }
}

/// Opens a `vout_display_t` wrapper (`vout_OpenWrapper`).
///
/// Selects `"splitter,none"` when `splitter_name` is provided, otherwise
/// inherits the `"vout"` variable from `vout` (defaulting to `"any"` if unset
/// unless explicitly empty). Updates `"viewpoint-changeable"` on `vout` when
/// the format projection is not rectangular.
pub fn vout_OpenWrapper(
    vout: &mut VoutThread,
    splitter_name: Option<&str>,
    cfg: &VoutDisplayCfg,
    fmt: &VideoFormat,
    vctx: Option<&VlcVideoContext>,
) -> VlcResult<VoutDisplay> {
    let module_list = match splitter_name {
        Some(name) if name.is_empty() => {
            return Err(VlcError::InvalidArg(
                "splitter_name cannot be empty when specified".to_string(),
            ));
        }
        Some(_) => "splitter,none".to_string(),
        None => match vout.get_string("vout") {
            Some("") => {
                return Err(VlcError::NotFound(
                    "vout display module list is empty".to_string(),
                ));
            }
            Some(s) => s.to_string(),
            None => "any".to_string(),
        },
    };

    let viewpoint_changeable = fmt.projection_mode != ProjectionMode::Rectangular;
    vout.set_var("viewpoint-changeable", VlcValue::Bool(viewpoint_changeable));

    Ok(VoutDisplay {
        module_list,
        splitter_name: splitter_name.map(str::to_owned),
        cfg: cfg.clone(),
        fmt: fmt.clone(),
        video_context: vctx.cloned(),
        is_open: true,
    })
}

/// Closes a previously opened `vout_display_t` wrapper (`vout_CloseWrapper`).
pub fn vout_CloseWrapper(vout: &mut VoutThread, vd: &mut VoutDisplay) {
    vout.vars.remove("video-wallpaper");
    vd.is_open = false;
}

/// Initializes interlacing support variables and state (`vout_InitInterlacingSupport`).
pub fn vout_InitInterlacingSupport(
    vout: &mut VoutThread,
    sys: &mut VoutInterlacingState,
) {
    sys.has_deint = false;
    sys.is_interlaced = false;
    sys.date = VLC_TICK_INVALID;

    if !matches!(vout.get_var("deinterlace"), Some(VlcValue::Int(_))) {
        vout.set_var("deinterlace", VlcValue::Int(-1));
    }

    let valid_mode = match vout.get_string("deinterlace-mode") {
        Some(mode) if deinterlace_is_mode_valid(mode) => mode.to_string(),
        _ => "auto".to_string(),
    };
    vout.set_var("deinterlace-mode", VlcValue::String(valid_mode));
    vout.set_var("deinterlace-needed", VlcValue::Bool(false));
    vout.set_var("sout-deinterlace-mode", VlcValue::String(String::new()));
    vout.interlacing_active = false;
}

/// Resets interlacing detection state when the video format/source reinitializes
/// (`vout_ReinitInterlacingSupport`).
pub fn vout_ReinitInterlacingSupport(
    vout: &mut VoutThread,
    sys: &mut VoutInterlacingState,
) {
    sys.is_interlaced = false;
    vout.interlacing_active = false;
    vout.set_var("deinterlace-needed", VlcValue::Bool(false));
}

/// Updates interlacing detection state using an explicit timestamp `now`.
///
/// Mirrors the 30-second hysteresis in `interlacing.c`: switching into
/// interlaced mode happens immediately, whereas switching back to progressive
/// waits until `sys.date + 30s < now`.
pub fn vout_set_interlacing_state_at(
    vout: &mut VoutThread,
    sys: &mut VoutInterlacingState,
    is_interlaced: bool,
    now: VlcTick,
) {
    let interlacing_change = is_interlaced != sys.is_interlaced;
    let is_after_deadline = sys.date.saturating_add(VOUT_INTERLACING_HYSTERESIS) < now;

    if interlacing_change && (is_interlaced || is_after_deadline) {
        vout.set_var("deinterlace-needed", VlcValue::Bool(is_interlaced));
        sys.is_interlaced = is_interlaced;
        vout.interlacing_active = is_interlaced;
    }

    if is_interlaced {
        sys.date = now;
    }
}

/// Updates interlacing detection state using the current clock tick
/// (`vout_SetInterlacingState`).
pub fn vout_SetInterlacingState(
    vout: &mut VoutThread,
    sys: &mut VoutInterlacingState,
    is_interlaced: bool,
) {
    let now = current_vlc_tick();
    vout_set_interlacing_state_at(vout, sys, is_interlaced, now);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interlacing_init_and_reinit_reset_state_and_vars() {
        let mut vout = VoutThread::new();
        vout.set_var("deinterlace-mode", VlcValue::String("yadif".to_string()));

        let mut state = VoutInterlacingState {
            is_interlaced: true,
            has_deint: true,
            date: vlc_tick_from_sec(42),
        };

        vout_InitInterlacingSupport(&mut vout, &mut state);
        assert!(!state.is_interlaced);
        assert!(!state.has_deint);
        assert_eq!(state.date, VLC_TICK_INVALID);
        assert_eq!(vout.get_bool("deinterlace-needed"), Some(false));
        assert_eq!(vout.get_string("deinterlace-mode"), Some("yadif"));
        assert_eq!(vout.get_int("deinterlace"), Some(-1));

        state.is_interlaced = true;
        vout.set_var("deinterlace-needed", VlcValue::Bool(true));
        vout_ReinitInterlacingSupport(&mut vout, &mut state);
        assert!(!state.is_interlaced);
        assert_eq!(vout.get_bool("deinterlace-needed"), Some(false));
    }

    #[test]
    fn interlacing_state_enforces_30s_hysteresis() {
        let mut vout = VoutThread::new();
        let mut state = VoutInterlacingState::default();
        vout_InitInterlacingSupport(&mut vout, &mut state);

        let t0 = vlc_tick_from_sec(100);
        vout_set_interlacing_state_at(&mut vout, &mut state, true, t0);
        assert!(state.is_interlaced);
        assert_eq!(state.date, t0);
        assert_eq!(vout.get_bool("deinterlace-needed"), Some(true));

        // At +20s (< 30s hysteresis), progressive frame must not disable interlacing.
        let t1 = t0 + vlc_tick_from_sec(20);
        vout_set_interlacing_state_at(&mut vout, &mut state, false, t1);
        assert!(state.is_interlaced);
        assert_eq!(vout.get_bool("deinterlace-needed"), Some(true));

        // At exactly +30s, `date + 30s < now` is still false (strict `<`).
        let t2 = t0 + VOUT_INTERLACING_HYSTERESIS;
        vout_set_interlacing_state_at(&mut vout, &mut state, false, t2);
        assert!(state.is_interlaced);

        // Past +30s, progressive mode engages.
        let t3 = t0 + VOUT_INTERLACING_HYSTERESIS + 1;
        vout_set_interlacing_state_at(&mut vout, &mut state, false, t3);
        assert!(!state.is_interlaced);
        assert_eq!(vout.get_bool("deinterlace-needed"), Some(false));
    }

    #[test]
    fn open_and_close_wrapper_selects_modules_and_viewpoint() {
        let mut vout = VoutThread::new();
        vout.set_var("vout", VlcValue::String("gl,none".to_string()));
        vout.set_var("video-wallpaper", VlcValue::Bool(true));

        let cfg = VoutDisplayCfg {
            width: 1920,
            height: 1080,
            is_fullscreen: false,
            sar: VlcRational::new(1, 1),
        };
        let mut fmt = VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"I420"),
            width: 1920,
            height: 1080,
            projection_mode: ProjectionMode::Equirectangular,
            ..VideoFormat::default()
        };

        let mut vd = vout_OpenWrapper(&mut vout, None, &cfg, &fmt, None)
            .expect("wrapper should open with inherited vout module");
        assert!(vd.is_open);
        assert_eq!(vd.module_list, "gl,none");
        assert_eq!(vout.get_bool("viewpoint-changeable"), Some(true));

        vout_CloseWrapper(&mut vout, &mut vd);
        assert!(!vd.is_open);
        assert!(vout.get_var("video-wallpaper").is_none());

        fmt.projection_mode = ProjectionMode::Rectangular;
        let vd_split = vout_OpenWrapper(&mut vout, Some("wall"), &cfg, &fmt, None)
            .expect("splitter wrapper should open");
        assert_eq!(vd_split.module_list, "splitter,none");
        assert_eq!(vd_split.splitter_name.as_deref(), Some("wall"));
        assert_eq!(vout.get_bool("viewpoint-changeable"), Some(false));
    }

    #[test]
    fn open_wrapper_rejects_empty_module_or_splitter() {
        let mut vout = VoutThread::new();
        vout.set_var("vout", VlcValue::String(String::new()));
        let cfg = VoutDisplayCfg::default();
        let fmt = VideoFormat::default();

        assert!(matches!(
            vout_OpenWrapper(&mut vout, None, &cfg, &fmt, None),
            Err(VlcError::NotFound(_))
        ));
        assert!(matches!(
            vout_OpenWrapper(&mut vout, Some(""), &cfg, &fmt, None),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
