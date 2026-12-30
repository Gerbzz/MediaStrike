//! Pure-Rust port of `videolan/vlc` `modules/access/v4l2/controls.c`.
//!
//! Video4Linux2 device controls enumeration, configuration, and run-time
//! variable binding for VLC's V4L2 access/demux module.
//!
//! Upstream provenance: `modules/access/v4l2/controls.c` (LGPL-2.1-or-later).
//! Copyright (C) 2002-2011 VLC authors and VideoLAN.

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Configuration variable prefix for V4L2 module options (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "v4l2-";

/// V4L2 user control class base (`V4L2_CTRL_CLASS_USER`).
pub const V4L2_CTRL_CLASS_USER: u32 = 0x0098_0000;

/// Base ID for standard V4L2 user-class controls (`V4L2_CID_BASE`).
pub const V4L2_CID_BASE: u32 = V4L2_CTRL_CLASS_USER | 0x0900;

/// Alias for `V4L2_CID_BASE` (`V4L2_CID_USER_BASE`).
pub const V4L2_CID_USER_BASE: u32 = V4L2_CID_BASE;

/// Flag passed in `v4l2_queryctrl.id` to enumerate the next supported control.
pub const V4L2_CTRL_FLAG_NEXT_CTRL: u32 = 0x8000_0000;

/// Extracts the V4L2 control class from a control ID (`V4L2_CTRL_ID2CLASS`).
#[inline]
pub const fn v4l2_ctrl_id2class(id: u32) -> u32 {
    id & 0x0fff_0000
}

// Well-known V4L2 user-class control IDs (`linux/v4l2-controls.h`).
pub const V4L2_CID_BRIGHTNESS: u32 = V4L2_CID_BASE;
pub const V4L2_CID_CONTRAST: u32 = V4L2_CID_BASE + 1;
pub const V4L2_CID_SATURATION: u32 = V4L2_CID_BASE + 2;
pub const V4L2_CID_HUE: u32 = V4L2_CID_BASE + 3;
pub const V4L2_CID_AUDIO_VOLUME: u32 = V4L2_CID_BASE + 5;
pub const V4L2_CID_AUDIO_BALANCE: u32 = V4L2_CID_BASE + 6;
pub const V4L2_CID_AUDIO_BASS: u32 = V4L2_CID_BASE + 7;
pub const V4L2_CID_AUDIO_TREBLE: u32 = V4L2_CID_BASE + 8;
pub const V4L2_CID_AUDIO_MUTE: u32 = V4L2_CID_BASE + 9;
pub const V4L2_CID_AUDIO_LOUDNESS: u32 = V4L2_CID_BASE + 10;
pub const V4L2_CID_AUTO_WHITE_BALANCE: u32 = V4L2_CID_BASE + 12;
pub const V4L2_CID_DO_WHITE_BALANCE: u32 = V4L2_CID_BASE + 13;
pub const V4L2_CID_RED_BALANCE: u32 = V4L2_CID_BASE + 14;
pub const V4L2_CID_BLUE_BALANCE: u32 = V4L2_CID_BASE + 15;
pub const V4L2_CID_GAMMA: u32 = V4L2_CID_BASE + 16;
pub const V4L2_CID_AUTOGAIN: u32 = V4L2_CID_BASE + 18;
pub const V4L2_CID_GAIN: u32 = V4L2_CID_BASE + 19;
pub const V4L2_CID_HFLIP: u32 = V4L2_CID_BASE + 20;
pub const V4L2_CID_VFLIP: u32 = V4L2_CID_BASE + 21;
pub const V4L2_CID_POWER_LINE_FREQUENCY: u32 = V4L2_CID_BASE + 24;
pub const V4L2_CID_HUE_AUTO: u32 = V4L2_CID_BASE + 25;
pub const V4L2_CID_WHITE_BALANCE_TEMPERATURE: u32 = V4L2_CID_BASE + 26;
pub const V4L2_CID_SHARPNESS: u32 = V4L2_CID_BASE + 27;
pub const V4L2_CID_BACKLIGHT_COMPENSATION: u32 = V4L2_CID_BASE + 28;
pub const V4L2_CID_CHROMA_AGC: u32 = V4L2_CID_BASE + 29;
pub const V4L2_CID_COLOR_KILLER: u32 = V4L2_CID_BASE + 30;
pub const V4L2_CID_COLORFX: u32 = V4L2_CID_BASE + 31;
pub const V4L2_CID_AUTOBRIGHTNESS: u32 = V4L2_CID_BASE + 32;
pub const V4L2_CID_BAND_STOP_FILTER: u32 = V4L2_CID_BASE + 33;
pub const V4L2_CID_ROTATE: u32 = V4L2_CID_BASE + 34;
pub const V4L2_CID_BG_COLOR: u32 = V4L2_CID_BASE + 35;
pub const V4L2_CID_CHROMA_GAIN: u32 = V4L2_CID_BASE + 36;
pub const V4L2_CID_ILLUMINATORS_1: u32 = V4L2_CID_BASE + 37;
pub const V4L2_CID_ILLUMINATORS_2: u32 = V4L2_CID_BASE + 38;

// V4L2 control query flags (`V4L2_CTRL_FLAG_*`).
pub const V4L2_CTRL_FLAG_DISABLED: u32 = 0x0001;
pub const V4L2_CTRL_FLAG_GRABBED: u32 = 0x0002;
pub const V4L2_CTRL_FLAG_READ_ONLY: u32 = 0x0004;
pub const V4L2_CTRL_FLAG_UPDATE: u32 = 0x0008;
pub const V4L2_CTRL_FLAG_INACTIVE: u32 = 0x0010;
pub const V4L2_CTRL_FLAG_SLIDER: u32 = 0x0020;
pub const V4L2_CTRL_FLAG_WRITE_ONLY: u32 = 0x0040;
pub const V4L2_CTRL_FLAG_VOLATILE: u32 = 0x0080;

/// Control flags ignored when creating mutable VLC control variables (`CTRL_FLAGS_IGNORE`).
pub const CTRL_FLAGS_IGNORE: u32 =
    V4L2_CTRL_FLAG_DISABLED | V4L2_CTRL_FLAG_READ_ONLY | V4L2_CTRL_FLAG_VOLATILE;

// Raw V4L2 control type constants (`enum v4l2_ctrl_type`).
pub const V4L2_CTRL_TYPE_INTEGER: u32 = 1;
pub const V4L2_CTRL_TYPE_BOOLEAN: u32 = 2;
pub const V4L2_CTRL_TYPE_MENU: u32 = 3;
pub const V4L2_CTRL_TYPE_BUTTON: u32 = 4;
pub const V4L2_CTRL_TYPE_INTEGER64: u32 = 5;
pub const V4L2_CTRL_TYPE_CTRL_CLASS: u32 = 6;
pub const V4L2_CTRL_TYPE_STRING: u32 = 7;
pub const V4L2_CTRL_TYPE_BITMASK: u32 = 8;
pub const V4L2_CTRL_TYPE_INTEGER_MENU: u32 = 9;

// VLC variable type/flag constants used by `var_Create`.
pub const VLC_VAR_VOID: u32 = 0x0010;
pub const VLC_VAR_BOOL: u32 = 0x0020;
pub const VLC_VAR_INTEGER: u32 = 0x0030;
pub const VLC_VAR_STRING: u32 = 0x0040;
pub const VLC_VAR_TYPE_MASK: u32 = 0x00ff;
pub const VLC_VAR_ISCOMMAND: u32 = 0x2000;

/// Mapping between a VLC option/variable name and a V4L2 control ID (`vlc_v4l2_ctrl_name_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcV4l2CtrlName {
    pub name: &'static str,
    pub cid: u32,
}

/// Well-known V4L2 controls sorted strictly by `cid` for binary search.
///
/// Mirrors `controls[]` in `modules/access/v4l2/controls.c` (with
/// `V4L2_CID_AUTOBRIGHTNESS` and `V4L2_CID_BAND_STOP_FILTER` placed in their
/// true numeric `cid` order so binary search succeeds for every entry).
pub const CONTROLS: &[VlcV4l2CtrlName] = &[
    VlcV4l2CtrlName { name: "brightness", cid: V4L2_CID_BRIGHTNESS },
    VlcV4l2CtrlName { name: "contrast", cid: V4L2_CID_CONTRAST },
    VlcV4l2CtrlName { name: "saturation", cid: V4L2_CID_SATURATION },
    VlcV4l2CtrlName { name: "hue", cid: V4L2_CID_HUE },
    VlcV4l2CtrlName { name: "audio-volume", cid: V4L2_CID_AUDIO_VOLUME },
    VlcV4l2CtrlName { name: "audio-balance", cid: V4L2_CID_AUDIO_BALANCE },
    VlcV4l2CtrlName { name: "audio-bass", cid: V4L2_CID_AUDIO_BASS },
    VlcV4l2CtrlName { name: "audio-treble", cid: V4L2_CID_AUDIO_TREBLE },
    VlcV4l2CtrlName { name: "audio-mute", cid: V4L2_CID_AUDIO_MUTE },
    VlcV4l2CtrlName { name: "audio-loudness", cid: V4L2_CID_AUDIO_LOUDNESS },
    VlcV4l2CtrlName { name: "auto-white-balance", cid: V4L2_CID_AUTO_WHITE_BALANCE },
    VlcV4l2CtrlName { name: "do-white-balance", cid: V4L2_CID_DO_WHITE_BALANCE },
    VlcV4l2CtrlName { name: "red-balance", cid: V4L2_CID_RED_BALANCE },
    VlcV4l2CtrlName { name: "blue-balance", cid: V4L2_CID_BLUE_BALANCE },
    VlcV4l2CtrlName { name: "gamma", cid: V4L2_CID_GAMMA },
    VlcV4l2CtrlName { name: "autogain", cid: V4L2_CID_AUTOGAIN },
    VlcV4l2CtrlName { name: "gain", cid: V4L2_CID_GAIN },
    VlcV4l2CtrlName { name: "hflip", cid: V4L2_CID_HFLIP },
    VlcV4l2CtrlName { name: "vflip", cid: V4L2_CID_VFLIP },
    VlcV4l2CtrlName { name: "power-line-frequency", cid: V4L2_CID_POWER_LINE_FREQUENCY },
    VlcV4l2CtrlName { name: "hue-auto", cid: V4L2_CID_HUE_AUTO },
    VlcV4l2CtrlName { name: "white-balance-temperature", cid: V4L2_CID_WHITE_BALANCE_TEMPERATURE },
    VlcV4l2CtrlName { name: "sharpness", cid: V4L2_CID_SHARPNESS },
    VlcV4l2CtrlName { name: "backlight-compensation", cid: V4L2_CID_BACKLIGHT_COMPENSATION },
    VlcV4l2CtrlName { name: "chroma-gain-auto", cid: V4L2_CID_CHROMA_AGC },
    VlcV4l2CtrlName { name: "color-killer", cid: V4L2_CID_COLOR_KILLER },
    VlcV4l2CtrlName { name: "color-effect", cid: V4L2_CID_COLORFX },
    VlcV4l2CtrlName { name: "brightness-auto", cid: V4L2_CID_AUTOBRIGHTNESS },
    VlcV4l2CtrlName { name: "band-stop-filter", cid: V4L2_CID_BAND_STOP_FILTER },
    VlcV4l2CtrlName { name: "rotate", cid: V4L2_CID_ROTATE },
    VlcV4l2CtrlName { name: "bg-color", cid: V4L2_CID_BG_COLOR },
    VlcV4l2CtrlName { name: "chroma-gain", cid: V4L2_CID_CHROMA_GAIN },
    VlcV4l2CtrlName { name: "illuminators-1", cid: V4L2_CID_ILLUMINATORS_1 },
    VlcV4l2CtrlName { name: "illuminators-2", cid: V4L2_CID_ILLUMINATORS_2 },
];

/// Returns `true` if `cid` falls in the well-known configurable range (`CTRL_CID_KNOWN`).
#[inline]
pub const fn ctrl_cid_known(cid: u32) -> bool {
    cid.wrapping_sub(V4L2_CID_BRIGHTNESS)
        <= (V4L2_CID_BAND_STOP_FILTER - V4L2_CID_BRIGHTNESS)
}

/// Looks up a well-known control name by its V4L2 control ID using binary search.
pub fn lookup_known_control_name(cid: u32) -> Option<&'static str> {
    CONTROLS
        .binary_search_by_key(&cid, |entry| entry.cid)
        .ok()
        .map(|idx| CONTROLS[idx].name)
}

/// Typed representation of V4L2 control types (`enum v4l2_ctrl_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum V4l2CtrlType {
    Integer = 1,
    Boolean = 2,
    Menu = 3,
    Button = 4,
    Integer64 = 5,
    CtrlClass = 6,
    String = 7,
    BitMask = 8,
    IntegerMenu = 9,
}

impl V4l2CtrlType {
    /// Converts a raw `v4l2_queryctrl.type` integer into `V4l2CtrlType`.
    pub const fn from_raw(raw: u32) -> Option<Self> {
        match raw {
            V4L2_CTRL_TYPE_INTEGER => Some(Self::Integer),
            V4L2_CTRL_TYPE_BOOLEAN => Some(Self::Boolean),
            V4L2_CTRL_TYPE_MENU => Some(Self::Menu),
            V4L2_CTRL_TYPE_BUTTON => Some(Self::Button),
            V4L2_CTRL_TYPE_INTEGER64 => Some(Self::Integer64),
            V4L2_CTRL_TYPE_CTRL_CLASS => Some(Self::CtrlClass),
            V4L2_CTRL_TYPE_STRING => Some(Self::String),
            V4L2_CTRL_TYPE_BITMASK => Some(Self::BitMask),
            V4L2_CTRL_TYPE_INTEGER_MENU => Some(Self::IntegerMenu),
            _ => None,
        }
    }

    /// Returns the raw V4L2 numeric type identifier.
    pub const fn as_raw(self) -> u32 {
        self as u32
    }
}

/// Pure-Rust mirror of `struct v4l2_queryctrl`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct V4l2QueryCtrl {
    pub id: u32,
    pub ctrl_type: u32,
    pub name: String,
    pub minimum: i32,
    pub maximum: i32,
    pub step: i32,
    pub default_value: i32,
    pub flags: u32,
}

impl Default for V4l2QueryCtrl {
    fn default() -> Self {
        Self {
            id: 0,
            ctrl_type: 0,
            name: String::new(),
            minimum: 0,
            maximum: 0,
            step: 1,
            default_value: 0,
            flags: 0,
        }
    }
}

/// Pure-Rust mirror of `struct v4l2_querymenu`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct V4l2QueryMenu {
    pub id: u32,
    pub index: u32,
    pub name: String,
    pub value: i64,
}

/// Pure-Rust mirror of `struct v4l2_control`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Control {
    pub id: u32,
    pub value: i32,
}

/// Value payload for `struct v4l2_ext_control`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum V4l2ExtControlValue {
    Int32(i32),
    Int64(i64),
    String(String),
}

/// Pure-Rust mirror of `struct v4l2_ext_control`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct V4l2ExtControl {
    pub id: u32,
    pub size: u32,
    pub value: V4l2ExtControlValue,
}

/// Pure-Rust mirror of `struct v4l2_ext_controls`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct V4l2ExtControls {
    pub ctrl_class: u32,
    pub error_idx: u32,
    pub controls: Vec<V4l2ExtControl>,
}

/// Registered VLC-V4L2 control descriptor (`struct vlc_v4l2_ctrl` / `vlc_v4l2_ctrl_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcV4l2Ctrl {
    pub fd: i32,
    pub id: u32,
    pub ctrl_type: V4l2CtrlType,
    pub name: String,
    pub default_value: i32,
}

/// Actions mirroring `var_Change` operations used in `controls.c`.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcVarAction {
    SetValue(VlcValue),
    SetMinMax { min: VlcValue, max: VlcValue },
    SetStep(VlcValue),
    AddChoice { value: VlcValue, text: String },
    SetText(String),
}

/// Abstraction over V4L2 device control ioctls (`VIDIOC_QUERYCTRL`, `VIDIOC_G_CTRL`, etc.).
pub trait V4l2ControlDevice {
    fn query_ctrl(&mut self, fd: i32, id: u32) -> VlcResult<V4l2QueryCtrl>;
    fn query_menu(&mut self, fd: i32, id: u32, index: u32) -> VlcResult<V4l2QueryMenu>;
    fn get_ctrl(&mut self, fd: i32, id: u32) -> VlcResult<i32>;
    fn set_ctrl(&mut self, fd: i32, id: u32, value: i32) -> VlcResult<()>;
    fn get_ext_ctrl(
        &mut self,
        fd: i32,
        ctrl_class: u32,
        id: u32,
        max_size: u32,
    ) -> VlcResult<V4l2ExtControlValue>;
    fn set_ext_ctrl(
        &mut self,
        fd: i32,
        ctrl_class: u32,
        id: u32,
        value: V4l2ExtControlValue,
    ) -> VlcResult<()>;
}

/// Abstraction over VLC object variables and logging (`var_*` and `msg_*`).
pub trait VlcCtrlHost {
    fn var_create(&mut self, name: &str, flags: u32) -> VlcResult<()>;
    fn var_destroy(&mut self, name: &str);
    fn var_change(&mut self, name: &str, action: VlcVarAction);
    fn var_set_integer(&mut self, name: &str, value: i64);
    fn var_set_bool(&mut self, name: &str, value: bool);
    fn var_inherit_integer(&self, name: &str) -> i64;
    fn var_inherit_bool(&self, name: &str) -> bool;
    fn var_inherit_string(&self, name: &str) -> Option<String>;
    fn log_dbg(&mut self, msg: &str);
    fn log_warn(&mut self, msg: &str);
    fn log_err(&mut self, msg: &str);
}

/// Variable entry stored inside `MemoryVlcCtrlHost`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcVarEntry {
    pub flags: u32,
    pub value: VlcValue,
    pub min: Option<VlcValue>,
    pub max: Option<VlcValue>,
    pub step: Option<VlcValue>,
    pub text: Option<String>,
    pub choices: Vec<(VlcValue, String)>,
}

impl VlcVarEntry {
    fn new(flags: u32) -> Self {
        let default_val = match flags & VLC_VAR_TYPE_MASK {
            VLC_VAR_BOOL => VlcValue::Bool(false),
            VLC_VAR_INTEGER => VlcValue::Int(0),
            VLC_VAR_STRING => VlcValue::String(String::new()),
            _ => VlcValue::Void,
        };
        Self {
            flags,
            value: default_val,
            min: None,
            max: None,
            step: None,
            text: None,
            choices: Vec::new(),
        }
    }
}

/// In-memory `VlcCtrlHost` implementation for standalone execution and testing.
#[derive(Debug, Default, Clone)]
pub struct MemoryVlcCtrlHost {
    pub vars: HashMap<String, VlcVarEntry>,
    pub inherited_ints: HashMap<String, i64>,
    pub inherited_bools: HashMap<String, bool>,
    pub inherited_strings: HashMap<String, String>,
    pub debug_logs: Vec<String>,
    pub warn_logs: Vec<String>,
    pub error_logs: Vec<String>,
}

impl MemoryVlcCtrlHost {
    pub fn new() -> Self {
        Self::default()
    }
}

impl VlcCtrlHost for MemoryVlcCtrlHost {
    fn var_create(&mut self, name: &str, flags: u32) -> VlcResult<()> {
        self.vars.insert(name.to_string(), VlcVarEntry::new(flags));
        Ok(())
    }

    fn var_destroy(&mut self, name: &str) {
        self.vars.remove(name);
    }

    fn var_change(&mut self, name: &str, action: VlcVarAction) {
        let Some(entry) = self.vars.get_mut(name) else {
            return;
        };
        match action {
            VlcVarAction::SetValue(v) => entry.value = v,
            VlcVarAction::SetMinMax { min, max } => {
                entry.min = Some(min);
                entry.max = Some(max);
            }
            VlcVarAction::SetStep(s) => entry.step = Some(s),
            VlcVarAction::AddChoice { value, text } => entry.choices.push((value, text)),
            VlcVarAction::SetText(t) => entry.text = Some(t),
        }
    }

    fn var_set_integer(&mut self, name: &str, value: i64) {
        if let Some(entry) = self.vars.get_mut(name) {
            entry.value = VlcValue::Int(value);
        }
    }

    fn var_set_bool(&mut self, name: &str, value: bool) {
        if let Some(entry) = self.vars.get_mut(name) {
            entry.value = VlcValue::Bool(value);
        }
    }

    fn var_inherit_integer(&self, name: &str) -> i64 {
        self.inherited_ints.get(name).copied().unwrap_or(-1)
    }

    fn var_inherit_bool(&self, name: &str) -> bool {
        self.inherited_bools.get(name).copied().unwrap_or(false)
    }

    fn var_inherit_string(&self, name: &str) -> Option<String> {
        self.inherited_strings.get(name).cloned()
    }

    fn log_dbg(&mut self, msg: &str) {
        self.debug_logs.push(msg.to_string());
    }

    fn log_warn(&mut self, msg: &str) {
        self.warn_logs.push(msg.to_string());
    }

    fn log_err(&mut self, msg: &str) {
        self.error_logs.push(msg.to_string());
    }
}

/// Derives the VLC object variable name for a V4L2 control query (`ControlCreate` naming logic).
///
/// Uses the well-known name table when `query.id` matches; otherwise normalizes
/// `query.name` by mapping `' '` and `','` to `'_'` and ASCII characters to
/// lowercase, capped at 31 bytes to match the C `char name[32]` buffer.
pub fn derive_control_name(query: &V4l2QueryCtrl) -> String {
    if let Some(known) = lookup_known_control_name(query.id) {
        return known.to_string();
    }

    let mut out = String::with_capacity(query.name.len().min(31));
    for &b in query.name.as_bytes().iter().take(31) {
        if b == 0 {
            break;
        }
        let mapped = match b {
            b' ' | b',' => b'_',
            c if c < 128 => c.to_ascii_lowercase(),
            c => c,
        };
        out.push(mapped as char);
    }
    out
}

/// Creates a `VlcV4l2Ctrl` descriptor from a `V4l2QueryCtrl` (`ControlCreate`).
pub fn control_create(fd: i32, query: &V4l2QueryCtrl) -> Option<VlcV4l2Ctrl> {
    let ctrl_type = V4l2CtrlType::from_raw(query.ctrl_type)?;
    Some(VlcV4l2Ctrl {
        fd,
        id: query.id,
        ctrl_type,
        name: derive_control_name(query),
        default_value: query.default_value,
    })
}

/// Sets a 32-bit V4L2 control value via `VIDIOC_S_CTRL` (`ControlSet`).
pub fn control_set<D: V4l2ControlDevice + ?Sized>(
    dev: &mut D,
    c: &VlcV4l2Ctrl,
    value: i32,
) -> VlcResult<()> {
    dev.set_ctrl(c.fd, c.id, value)
}

/// Sets a 64-bit V4L2 extended control value via `VIDIOC_S_EXT_CTRLS` (`ControlSet64`).
pub fn control_set_64<D: V4l2ControlDevice + ?Sized>(
    dev: &mut D,
    c: &VlcV4l2Ctrl,
    value: i64,
) -> VlcResult<()> {
    dev.set_ext_ctrl(
        c.fd,
        v4l2_ctrl_id2class(c.id),
        c.id,
        V4l2ExtControlValue::Int64(value),
    )
}

/// Sets a string V4L2 extended control value via `VIDIOC_S_EXT_CTRLS` (`ControlSetStr`).
pub fn control_set_str<D: V4l2ControlDevice + ?Sized>(
    dev: &mut D,
    c: &VlcV4l2Ctrl,
    value: &str,
) -> VlcResult<()> {
    dev.set_ext_ctrl(
        c.fd,
        v4l2_ctrl_id2class(c.id),
        c.id,
        V4l2ExtControlValue::String(value.to_string()),
    )
}

/// Handles a VLC variable update callback for a control (`ControlSetCallback`).
pub fn control_set_callback<H: VlcCtrlHost + ?Sized, D: V4l2ControlDevice + ?Sized>(
    obj: &mut H,
    dev: &mut D,
    var: &str,
    cur: &VlcValue,
    ctrl: &VlcV4l2Ctrl,
) -> VlcResult<()> {
    let res = match ctrl.ctrl_type {
        V4l2CtrlType::Integer
        | V4l2CtrlType::Menu
        | V4l2CtrlType::BitMask
        | V4l2CtrlType::IntegerMenu => match cur {
            VlcValue::Int(v) => control_set(dev, ctrl, *v as i32),
            _ => Err(VlcError::BadVar),
        },
        V4l2CtrlType::Boolean => match cur {
            VlcValue::Bool(b) => control_set(dev, ctrl, i32::from(*b)),
            VlcValue::Int(v) => control_set(dev, ctrl, i32::from(*v != 0)),
            _ => Err(VlcError::BadVar),
        },
        V4l2CtrlType::Button => control_set(dev, ctrl, 0),
        V4l2CtrlType::Integer64 => match cur {
            VlcValue::Int(v) => control_set_64(dev, ctrl, *v),
            _ => Err(VlcError::BadVar),
        },
        V4l2CtrlType::String => match cur {
            VlcValue::String(s) => control_set_str(dev, ctrl, s),
            _ => Err(VlcError::BadVar),
        },
        V4l2CtrlType::CtrlClass => {
            return Err(VlcError::Unsupported(format!(
                "control class {var} cannot be set"
            )));
        }
    };

    if let Err(err) = res {
        obj.log_err(&format!("cannot set control {var}: {err}"));
        return Err(VlcError::Generic(format!("cannot set control {var}: {err}")));
    }
    Ok(())
}

/// Resets all integer, menu, and boolean controls to their driver-reported defaults (`ControlsReset`).
pub fn controls_reset<H: VlcCtrlHost + ?Sized>(obj: &mut H, list: &[VlcV4l2Ctrl]) {
    for item in list {
        match item.ctrl_type {
            V4l2CtrlType::Integer | V4l2CtrlType::Menu | V4l2CtrlType::IntegerMenu => {
                obj.var_set_integer(&item.name, i64::from(item.default_value));
            }
            V4l2CtrlType::Boolean => {
                obj.var_set_bool(&item.name, item.default_value != 0);
            }
            _ => {}
        }
    }
}

/// Resets all controls and synchronizes them to the device (`ControlsResetCallback` + device apply).
pub fn controls_reset_callback<H: VlcCtrlHost + ?Sized>(
    obj: &mut H,
    _var: &str,
    list: &[VlcV4l2Ctrl],
) -> VlcResult<()> {
    controls_reset(obj, list);
    Ok(())
}

/// Parses a C `strtol(..., 0)` / `strtoll(..., 0)` style integer (decimal, `0x` hex, `0` octal).
fn parse_c_signed_auto(input: &str) -> Result<i64, ()> {
    let s = input.trim_start();
    if s.is_empty() {
        return Err(());
    }
    let (neg, rest) = if let Some(r) = s.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (false, r)
    } else {
        (false, s)
    };
    if rest.is_empty() {
        return Err(());
    }

    let (radix, digits) = if let Some(r) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X"))
    {
        (16, r)
    } else if let Some(r) = rest.strip_prefix('0') {
        if r.is_empty() {
            return Ok(0);
        }
        (8, r)
    } else {
        (10, rest)
    };

    if digits.is_empty() {
        return Err(());
    }

    let mag = u64::from_str_radix(digits, radix).map_err(|_| ())?;
    if neg {
        if mag == (i64::MAX as u64) + 1 {
            Ok(i64::MIN)
        } else if mag <= i64::MAX as u64 {
            Ok(-(mag as i64))
        } else {
            Err(())
        }
    } else if mag <= i64::MAX as u64 {
        Ok(mag as i64)
    } else {
        Err(())
    }
}

/// Parses a C `strtoul(..., 0)` style unsigned integer (decimal, `0x` hex, `0` octal).
fn parse_c_unsigned_auto(input: &str) -> Result<u64, ()> {
    let s = input.trim_start();
    if s.is_empty() {
        return Err(());
    }
    let (neg, rest) = if let Some(r) = s.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (false, r)
    } else {
        (false, s)
    };
    if rest.is_empty() {
        return Err(());
    }

    let (radix, digits) = if let Some(r) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X"))
    {
        (16, r)
    } else if let Some(r) = rest.strip_prefix('0') {
        if r.is_empty() {
            return Ok(0);
        }
        (8, r)
    } else {
        (10, rest)
    };

    if digits.is_empty() {
        return Err(());
    }

    let val = u64::from_str_radix(digits, radix).map_err(|_| ())?;
    if neg {
        Ok(val.wrapping_neg())
    } else {
        Ok(val)
    }
}

/// Parses and applies control assignments from `v4l2-set-ctrls` (`ControlsSetFromString`).
///
/// Format matches VLC's `"{name1=val1,name2=val2}"` (braces optional), supporting
/// decimal, `0x`-hex, and `0`-octal numbers for integer/boolean/menu/bitmask controls.
pub fn controls_set_from_string<H: VlcCtrlHost + ?Sized, D: V4l2ControlDevice + ?Sized>(
    obj: &mut H,
    dev: &mut D,
    list: &[VlcV4l2Ctrl],
) {
    let Some(buf) = obj.var_inherit_string(&format!("{CFG_PREFIX}set-ctrls")) else {
        return;
    };

    let mut p = buf.as_str();
    if let Some(stripped) = p.strip_prefix('{') {
        p = stripped;
    }
    if let Some(end_brace) = p.find('}') {
        p = &p[..end_brace];
    }

    while !p.is_empty() {
        p = p.trim_start_matches(|c| c == ',' || c == ' ');
        if p.is_empty() {
            break;
        }

        let pair = match p.find(',') {
            Some(idx) => {
                let head = &p[..idx];
                p = &p[idx + 1..];
                head
            }
            None => {
                let head = p;
                p = "";
                head
            }
        };

        let Some((name, value)) = pair.split_once('=') else {
            obj.log_err(&format!("syntax error in \"{pair}\": missing '='"));
            continue;
        };

        let mut matched = false;
        for c in list {
            if !name.eq_ignore_ascii_case(&c.name) {
                continue;
            }
            matched = true;
            match c.ctrl_type {
                V4l2CtrlType::Integer
                | V4l2CtrlType::Boolean
                | V4l2CtrlType::Menu
                | V4l2CtrlType::IntegerMenu => match parse_c_signed_auto(value) {
                    Ok(val) => {
                        let _ = control_set(dev, c, val as i32);
                    }
                    Err(()) => {
                        obj.log_err(&format!("syntax error in \"{value}\":  not an integer"));
                    }
                },
                V4l2CtrlType::Integer64 => match parse_c_signed_auto(value) {
                    Ok(val) => {
                        let _ = control_set_64(dev, c, val);
                    }
                    Err(()) => {
                        obj.log_err(&format!("syntax error in \"{value}\":  not an integer"));
                    }
                },
                V4l2CtrlType::String => {
                    let _ = control_set_str(dev, c, value);
                }
                V4l2CtrlType::BitMask => match parse_c_unsigned_auto(value) {
                    Ok(val) => {
                        let _ = control_set(dev, c, (val as u32) as i32);
                    }
                    Err(()) => {
                        obj.log_err(&format!("syntax error in \"{value}\":  not an integer"));
                    }
                },
                V4l2CtrlType::Button | V4l2CtrlType::CtrlClass => {
                    obj.log_err(&format!("setting \"{name}\" not supported"));
                }
            }
            break;
        }

        if !matched {
            obj.log_err(&format!("control \"{name}\" not available"));
        }
    }
}

fn control_add_integer<H: VlcCtrlHost + ?Sized, D: V4l2ControlDevice + ?Sized>(
    obj: &mut H,
    dev: &mut D,
    fd: i32,
    query: &V4l2QueryCtrl,
) -> Option<VlcV4l2Ctrl> {
    obj.log_dbg(&format!(" integer  {} ({:08X})", query.name, query.id));
    if (query.flags & CTRL_FLAGS_IGNORE) != 0 {
        return None;
    }

    let c = control_create(fd, query)?;
    if obj
        .var_create(&c.name, VLC_VAR_INTEGER | VLC_VAR_ISCOMMAND)
        .is_err()
    {
        return None;
    }

    if let Ok(cur) = dev.get_ctrl(fd, query.id) {
        obj.log_dbg(&format!(
            "  current: {:3}, default: {:3}",
            cur, query.default_value
        ));
        obj.var_change(&c.name, VlcVarAction::SetValue(VlcValue::Int(i64::from(cur))));
    }
    obj.var_change(
        &c.name,
        VlcVarAction::SetMinMax {
            min: VlcValue::Int(i64::from(query.minimum)),
            max: VlcValue::Int(i64::from(query.maximum)),
        },
    );
    if query.step != 1 {
        obj.var_change(
            &c.name,
            VlcVarAction::SetStep(VlcValue::Int(i64::from(query.step))),
        );
    }
    Some(c)
}

fn control_add_boolean<H: VlcCtrlHost + ?Sized, D: V4l2ControlDevice + ?Sized>(
    obj: &mut H,
    dev: &mut D,
    fd: i32,
    query: &V4l2QueryCtrl,
) -> Option<VlcV4l2Ctrl> {
    obj.log_dbg(&format!(" boolean  {} ({:08X})", query.name, query.id));
    if (query.flags & CTRL_FLAGS_IGNORE) != 0 {
        return None;
    }

    let c = control_create(fd, query)?;
    if obj
        .var_create(&c.name, VLC_VAR_BOOL | VLC_VAR_ISCOMMAND)
        .is_err()
    {
        return None;
    }

    if let Ok(cur) = dev.get_ctrl(fd, query.id) {
        obj.log_dbg(&format!(
            "  current: {}, default: {}",
            if cur != 0 { " true" } else { "false" },
            if query.default_value != 0 {
                " true"
            } else {
                "false"
            }
        ));
        obj.var_change(&c.name, VlcVarAction::SetValue(VlcValue::Bool(cur != 0)));
    }
    Some(c)
}

fn control_add_menu<H: VlcCtrlHost + ?Sized, D: V4l2ControlDevice + ?Sized>(
    obj: &mut H,
    dev: &mut D,
    fd: i32,
    query: &V4l2QueryCtrl,
) -> Option<VlcV4l2Ctrl> {
    obj.log_dbg(&format!(" menu     {} ({:08X})", query.name, query.id));
    if (query.flags & CTRL_FLAGS_IGNORE) != 0 {
        return None;
    }

    let c = control_create(fd, query)?;
    if obj
        .var_create(&c.name, VLC_VAR_INTEGER | VLC_VAR_ISCOMMAND)
        .is_err()
    {
        return None;
    }

    if let Ok(cur) = dev.get_ctrl(fd, query.id) {
        obj.log_dbg(&format!(
            "  current: {}, default: {}",
            cur, query.default_value
        ));
        obj.var_change(&c.name, VlcVarAction::SetValue(VlcValue::Int(i64::from(cur))));
    }
    obj.var_change(
        &c.name,
        VlcVarAction::SetMinMax {
            min: VlcValue::Int(i64::from(query.minimum)),
            max: VlcValue::Int(i64::from(query.maximum)),
        },
    );

    if query.minimum >= 0 && query.maximum >= query.minimum {
        for idx in (query.minimum as u32)..=(query.maximum as u32) {
            let Ok(menu) = dev.query_menu(fd, query.id, idx) else {
                continue;
            };
            obj.log_dbg(&format!("  choice {}) {}", menu.index, menu.name));
            obj.var_change(
                &c.name,
                VlcVarAction::AddChoice {
                    value: VlcValue::Int(i64::from(menu.index)),
                    text: menu.name,
                },
            );
        }
    }
    Some(c)
}

fn control_add_button<H: VlcCtrlHost + ?Sized>(
    obj: &mut H,
    fd: i32,
    query: &V4l2QueryCtrl,
) -> Option<VlcV4l2Ctrl> {
    obj.log_dbg(&format!(" button   {} ({:08X})", query.name, query.id));
    if (query.flags & CTRL_FLAGS_IGNORE) != 0 {
        return None;
    }

    let c = control_create(fd, query)?;
    if obj
        .var_create(&c.name, VLC_VAR_VOID | VLC_VAR_ISCOMMAND)
        .is_err()
    {
        return None;
    }
    Some(c)
}

fn control_add_integer64<H: VlcCtrlHost + ?Sized, D: V4l2ControlDevice + ?Sized>(
    obj: &mut H,
    dev: &mut D,
    fd: i32,
    query: &V4l2QueryCtrl,
) -> Option<VlcV4l2Ctrl> {
    obj.log_dbg(&format!(" 64-bits  {} ({:08X})", query.name, query.id));
    if (query.flags & CTRL_FLAGS_IGNORE) != 0 {
        return None;
    }

    let c = control_create(fd, query)?;
    if obj
        .var_create(&c.name, VLC_VAR_INTEGER | VLC_VAR_ISCOMMAND)
        .is_err()
    {
        return None;
    }

    if let Ok(V4l2ExtControlValue::Int64(v)) =
        dev.get_ext_ctrl(c.fd, v4l2_ctrl_id2class(c.id), c.id, 0)
    {
        obj.log_dbg(&format!("  current: {v}"));
        obj.var_change(&c.name, VlcVarAction::SetValue(VlcValue::Int(v)));
    }
    Some(c)
}

fn control_add_class<H: VlcCtrlHost + ?Sized>(
    obj: &mut H,
    _fd: i32,
    query: &V4l2QueryCtrl,
) -> Option<VlcV4l2Ctrl> {
    obj.log_dbg(&format!("control class {}:", query.name));
    None
}

fn control_add_string<H: VlcCtrlHost + ?Sized, D: V4l2ControlDevice + ?Sized>(
    obj: &mut H,
    dev: &mut D,
    fd: i32,
    query: &V4l2QueryCtrl,
) -> Option<VlcV4l2Ctrl> {
    obj.log_dbg(&format!(" string   {} ({:08X})", query.name, query.id));
    if (query.flags & CTRL_FLAGS_IGNORE) != 0 || query.maximum < 0 || query.maximum > 65535 {
        return None;
    }

    let c = control_create(fd, query)?;
    if obj
        .var_create(&c.name, VLC_VAR_STRING | VLC_VAR_ISCOMMAND)
        .is_err()
    {
        return None;
    }

    let buf_size = (query.maximum as u32) + 1;
    if let Ok(V4l2ExtControlValue::String(s)) =
        dev.get_ext_ctrl(c.fd, v4l2_ctrl_id2class(c.id), c.id, buf_size)
    {
        obj.log_dbg(&format!("  current: \"{s}\""));
        obj.var_change(&c.name, VlcVarAction::SetValue(VlcValue::String(s)));
    }
    Some(c)
}

fn control_add_bitmask<H: VlcCtrlHost + ?Sized, D: V4l2ControlDevice + ?Sized>(
    obj: &mut H,
    dev: &mut D,
    fd: i32,
    query: &V4l2QueryCtrl,
) -> Option<VlcV4l2Ctrl> {
    obj.log_dbg(&format!(" bit mask {} ({:08X})", query.name, query.id));
    if (query.flags & CTRL_FLAGS_IGNORE) != 0 {
        return None;
    }

    let c = control_create(fd, query)?;
    if obj
        .var_create(&c.name, VLC_VAR_INTEGER | VLC_VAR_ISCOMMAND)
        .is_err()
    {
        return None;
    }

    if let Ok(cur) = dev.get_ctrl(fd, query.id) {
        obj.log_dbg(&format!(
            "  current: 0x{:08X}, default: 0x{:08X}",
            cur as u32, query.default_value as u32
        ));
        obj.var_change(&c.name, VlcVarAction::SetValue(VlcValue::Int(i64::from(cur))));
    }
    obj.var_change(
        &c.name,
        VlcVarAction::SetMinMax {
            min: VlcValue::Int(0),
            max: VlcValue::Int(i64::from(query.maximum as u32)),
        },
    );
    Some(c)
}

fn control_add_int_menu<H: VlcCtrlHost + ?Sized, D: V4l2ControlDevice + ?Sized>(
    obj: &mut H,
    dev: &mut D,
    fd: i32,
    query: &V4l2QueryCtrl,
) -> Option<VlcV4l2Ctrl> {
    obj.log_dbg(&format!(" int menu {} ({:08X})", query.name, query.id));
    if (query.flags & CTRL_FLAGS_IGNORE) != 0 {
        return None;
    }

    let c = control_create(fd, query)?;
    if obj
        .var_create(&c.name, VLC_VAR_INTEGER | VLC_VAR_ISCOMMAND)
        .is_err()
    {
        return None;
    }

    if let Ok(cur) = dev.get_ctrl(fd, query.id) {
        obj.log_dbg(&format!(
            "  current: {}, default: {}",
            cur, query.default_value
        ));
        obj.var_change(&c.name, VlcVarAction::SetValue(VlcValue::Int(i64::from(cur))));
    }
    obj.var_change(
        &c.name,
        VlcVarAction::SetMinMax {
            min: VlcValue::Int(i64::from(query.minimum)),
            max: VlcValue::Int(i64::from(query.maximum)),
        },
    );

    if query.minimum >= 0 && query.maximum >= query.minimum {
        for idx in (query.minimum as u32)..=(query.maximum as u32) {
            let Ok(menu) = dev.query_menu(fd, query.id, idx) else {
                continue;
            };
            obj.log_dbg(&format!("  choice {}) {}", menu.index, menu.value));
            obj.var_change(
                &c.name,
                VlcVarAction::AddChoice {
                    value: VlcValue::Int(i64::from(menu.index)),
                    text: menu.value.to_string(),
                },
            );
        }
    }
    Some(c)
}

fn control_add_unknown<H: VlcCtrlHost + ?Sized>(
    obj: &mut H,
    _fd: i32,
    query: &V4l2QueryCtrl,
) -> Option<VlcV4l2Ctrl> {
    obj.log_dbg(&format!(" unknown {} ({:08X})", query.name, query.id));
    obj.log_warn(&format!("  unknown control type {}", query.ctrl_type));
    None
}

/// Lists all user-class V4L2 controls, applies configured values, and creates
/// VLC object variables to enable run-time control updates (`ControlsInit`).
///
/// The returned `Vec<VlcV4l2Ctrl>` preserves the C linked-list prepended order
/// (`c->next = list; list = c`).
pub fn controls_init<H: VlcCtrlHost + ?Sized, D: V4l2ControlDevice + ?Sized>(
    obj: &mut H,
    dev: &mut D,
    fd: i32,
) -> Vec<VlcV4l2Ctrl> {
    let _ = obj.var_create("controls", VLC_VAR_INTEGER);

    let mut list: Vec<VlcV4l2Ctrl> = Vec::new();
    let mut query_id = V4L2_CTRL_FLAG_NEXT_CTRL;
    let mut prev_id: Option<u32> = None;

    while let Ok(query) = dev.query_ctrl(fd, query_id) {
        let base_id = query.id & !V4L2_CTRL_FLAG_NEXT_CTRL;
        if let Some(prev) = prev_id {
            if base_id <= prev {
                break;
            }
        }
        prev_id = Some(base_id);

        let created = match V4l2CtrlType::from_raw(query.ctrl_type) {
            Some(V4l2CtrlType::Integer) => control_add_integer(obj, dev, fd, &query),
            Some(V4l2CtrlType::Boolean) => control_add_boolean(obj, dev, fd, &query),
            Some(V4l2CtrlType::Menu) => control_add_menu(obj, dev, fd, &query),
            Some(V4l2CtrlType::Button) => control_add_button(obj, fd, &query),
            Some(V4l2CtrlType::Integer64) => control_add_integer64(obj, dev, fd, &query),
            Some(V4l2CtrlType::CtrlClass) => control_add_class(obj, fd, &query),
            Some(V4l2CtrlType::String) => control_add_string(obj, dev, fd, &query),
            Some(V4l2CtrlType::BitMask) => control_add_bitmask(obj, dev, fd, &query),
            Some(V4l2CtrlType::IntegerMenu) => control_add_int_menu(obj, dev, fd, &query),
            None => control_add_unknown(obj, fd, &query),
        };

        if let Some(c) = created {
            obj.var_change(&c.name, VlcVarAction::SetText(query.name.clone()));
            obj.var_change(
                "controls",
                VlcVarAction::AddChoice {
                    value: VlcValue::Int(i64::from(query.id)),
                    text: c.name.clone(),
                },
            );
            list.insert(0, c);
        }

        query_id = query.id | V4L2_CTRL_FLAG_NEXT_CTRL;
    }

    // Set well-known controls from VLC configuration.
    for ctrl in &list {
        if !ctrl_cid_known(ctrl.id) {
            continue;
        }
        let varname = format!("{CFG_PREFIX}{}", ctrl.name);
        let val = obj.var_inherit_integer(&varname);
        if val == -1 {
            continue;
        }
        let _ = control_set(dev, ctrl, val as i32);
    }

    // Set any control from the VLC configuration control string.
    controls_set_from_string(obj, dev, &list);

    // Add a control to reset all controls to their default values.
    let _ = obj.var_create("reset", VLC_VAR_VOID | VLC_VAR_ISCOMMAND);
    obj.var_change("reset", VlcVarAction::SetText("Reset defaults".to_string()));
    obj.var_change(
        "controls",
        VlcVarAction::AddChoice {
            value: VlcValue::Int(-1),
            text: "reset".to_string(),
        },
    );

    if obj.var_inherit_bool(&format!("{CFG_PREFIX}controls-reset")) {
        controls_reset(obj, &list);
    }

    list
}

/// Tears down all V4L2 control variables created by [`controls_init`] (`ControlsDeinit`).
pub fn controls_deinit<H: VlcCtrlHost + ?Sized>(obj: &mut H, list: Vec<VlcV4l2Ctrl>) {
    obj.var_destroy("reset");
    for ctrl in list {
        obj.var_destroy(&ctrl.name);
    }
    obj.var_destroy("controls");
}

impl fmt::Display for V4l2CtrlType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Integer => "integer",
            Self::Boolean => "boolean",
            Self::Menu => "menu",
            Self::Button => "button",
            Self::Integer64 => "64-bits",
            Self::CtrlClass => "control class",
            Self::String => "string",
            Self::BitMask => "bit mask",
            Self::IntegerMenu => "int menu",
        };
        f.write_str(label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    struct MockV4l2Device {
        ctrls: BTreeMap<u32, V4l2QueryCtrl>,
        menus: HashMap<(u32, u32), V4l2QueryMenu>,
        values: HashMap<u32, i32>,
        ext_values: HashMap<u32, V4l2ExtControlValue>,
    }

    impl MockV4l2Device {
        fn new() -> Self {
            Self {
                ctrls: BTreeMap::new(),
                menus: HashMap::new(),
                values: HashMap::new(),
                ext_values: HashMap::new(),
            }
        }
    }

    impl V4l2ControlDevice for MockV4l2Device {
        fn query_ctrl(&mut self, _fd: i32, id: u32) -> VlcResult<V4l2QueryCtrl> {
            if (id & V4L2_CTRL_FLAG_NEXT_CTRL) != 0 {
                let target = id & !V4L2_CTRL_FLAG_NEXT_CTRL;
                let found = if target == 0 {
                    self.ctrls.values().next()
                } else {
                    self.ctrls.range((target + 1)..).next().map(|(_, v)| v)
                };
                found
                    .cloned()
                    .ok_or_else(|| VlcError::NotFound("no more controls".into()))
            } else {
                self.ctrls
                    .get(&id)
                    .cloned()
                    .ok_or_else(|| VlcError::NotFound("control not found".into()))
            }
        }

        fn query_menu(&mut self, _fd: i32, id: u32, index: u32) -> VlcResult<V4l2QueryMenu> {
            self.menus
                .get(&(id, index))
                .cloned()
                .ok_or_else(|| VlcError::NotFound("menu item not found".into()))
        }

        fn get_ctrl(&mut self, _fd: i32, id: u32) -> VlcResult<i32> {
            self.values
                .get(&id)
                .copied()
                .ok_or_else(|| VlcError::NotFound("ctrl value missing".into()))
        }

        fn set_ctrl(&mut self, _fd: i32, id: u32, value: i32) -> VlcResult<()> {
            self.values.insert(id, value);
            Ok(())
        }

        fn get_ext_ctrl(
            &mut self,
            _fd: i32,
            _ctrl_class: u32,
            id: u32,
            _max_size: u32,
        ) -> VlcResult<V4l2ExtControlValue> {
            self.ext_values
                .get(&id)
                .cloned()
                .ok_or_else(|| VlcError::NotFound("ext ctrl missing".into()))
        }

        fn set_ext_ctrl(
            &mut self,
            _fd: i32,
            _ctrl_class: u32,
            id: u32,
            value: V4l2ExtControlValue,
        ) -> VlcResult<()> {
            self.ext_values.insert(id, value);
            Ok(())
        }
    }

    #[test]
    fn known_table_sorted_and_lookup_works() {
        for pair in CONTROLS.windows(2) {
            assert!(
                pair[0].cid < pair[1].cid,
                "CONTROLS must be strictly sorted: {} ({:#x}) vs {} ({:#x})",
                pair[0].name,
                pair[0].cid,
                pair[1].name,
                pair[1].cid
            );
        }
        assert_eq!(lookup_known_control_name(V4L2_CID_BRIGHTNESS), Some("brightness"));
        assert_eq!(
            lookup_known_control_name(V4L2_CID_AUTOBRIGHTNESS),
            Some("brightness-auto")
        );
        assert_eq!(
            lookup_known_control_name(V4L2_CID_BAND_STOP_FILTER),
            Some("band-stop-filter")
        );
        assert!(ctrl_cid_known(V4L2_CID_BRIGHTNESS));
        assert!(ctrl_cid_known(V4L2_CID_BAND_STOP_FILTER));
        assert!(!ctrl_cid_known(V4L2_CID_ROTATE));
    }

    #[test]
    fn derive_control_name_fallback_normalizes() {
        let custom = V4l2QueryCtrl {
            id: V4L2_CID_BASE + 0x1000,
            ctrl_type: V4L2_CTRL_TYPE_INTEGER,
            name: "Exposure, Auto Priority".to_string(),
            ..Default::default()
        };
        assert_eq!(derive_control_name(&custom), "exposure__auto_priority");
    }

    #[test]
    fn init_set_from_string_reset_and_deinit() {
        let mut dev = MockV4l2Device::new();
        dev.ctrls.insert(
            V4L2_CID_BRIGHTNESS,
            V4l2QueryCtrl {
                id: V4L2_CID_BRIGHTNESS,
                ctrl_type: V4L2_CTRL_TYPE_INTEGER,
                name: "Brightness".to_string(),
                minimum: 0,
                maximum: 255,
                step: 1,
                default_value: 128,
                flags: 0,
            },
        );
        dev.values.insert(V4L2_CID_BRIGHTNESS, 100);

        dev.ctrls.insert(
            V4L2_CID_HFLIP,
            V4l2QueryCtrl {
                id: V4L2_CID_HFLIP,
                ctrl_type: V4L2_CTRL_TYPE_BOOLEAN,
                name: "Horizontal Flip".to_string(),
                minimum: 0,
                maximum: 1,
                step: 1,
                default_value: 0,
                flags: 0,
            },
        );
        dev.values.insert(V4L2_CID_HFLIP, 1);

        let mask_id = V4L2_CID_BASE + 0x1234;
        dev.ctrls.insert(
            mask_id,
            V4l2QueryCtrl {
                id: mask_id,
                ctrl_type: V4L2_CTRL_TYPE_BITMASK,
                name: "LED Mask".to_string(),
                minimum: 0,
                maximum: 0x0f,
                step: 1,
                default_value: 0,
                flags: 0,
            },
        );
        dev.values.insert(mask_id, 0x01);

        let mut host = MemoryVlcCtrlHost::new();
        host.inherited_strings.insert(
            "v4l2-set-ctrls".to_string(),
            "{brightness=200, led_mask=0x0a, badentry}".to_string(),
        );

        let ctrls = controls_init(&mut host, &mut dev, 3);
        assert_eq!(ctrls.len(), 3);
        assert_eq!(dev.values.get(&V4L2_CID_BRIGHTNESS), Some(&200));
        assert_eq!(dev.values.get(&mask_id), Some(&0x0a));
        assert!(host.error_logs.iter().any(|e| e.contains("missing '='")));

        // Verify callback updates device state and reset restores default variable values.
        let bright_ctrl = ctrls.iter().find(|c| c.id == V4L2_CID_BRIGHTNESS).unwrap();
        control_set_callback(&mut host, &mut dev, "brightness", &VlcValue::Int(150), bright_ctrl)
            .unwrap();
        assert_eq!(dev.values.get(&V4L2_CID_BRIGHTNESS), Some(&150));

        controls_reset(&mut host, &ctrls);
        assert_eq!(host.vars["brightness"].value, VlcValue::Int(128));
        assert_eq!(host.vars["hflip"].value, VlcValue::Bool(false));

        controls_deinit(&mut host, ctrls);
        assert!(host.vars.is_empty());
    }

    #[test]
    fn menu_and_int_menu_populate_choices() {
        let mut dev = MockV4l2Device::new();
        dev.ctrls.insert(
            V4L2_CID_POWER_LINE_FREQUENCY,
            V4l2QueryCtrl {
                id: V4L2_CID_POWER_LINE_FREQUENCY,
                ctrl_type: V4L2_CTRL_TYPE_MENU,
                name: "Power Line Frequency".to_string(),
                minimum: 0,
                maximum: 2,
                step: 1,
                default_value: 1,
                flags: 0,
            },
        );
        dev.values.insert(V4L2_CID_POWER_LINE_FREQUENCY, 1);
        dev.menus.insert(
            (V4L2_CID_POWER_LINE_FREQUENCY, 0),
            V4l2QueryMenu {
                id: V4L2_CID_POWER_LINE_FREQUENCY,
                index: 0,
                name: "Disabled".to_string(),
                value: 0,
            },
        );
        dev.menus.insert(
            (V4L2_CID_POWER_LINE_FREQUENCY, 2),
            V4l2QueryMenu {
                id: V4L2_CID_POWER_LINE_FREQUENCY,
                index: 2,
                name: "60 Hz".to_string(),
                value: 0,
            },
        );

        let int_menu_id = V4L2_CID_BASE + 0x2000;
        dev.ctrls.insert(
            int_menu_id,
            V4l2QueryCtrl {
                id: int_menu_id,
                ctrl_type: V4L2_CTRL_TYPE_INTEGER_MENU,
                name: "Link Freq".to_string(),
                minimum: 0,
                maximum: 1,
                step: 1,
                default_value: 0,
                flags: 0,
            },
        );
        dev.values.insert(int_menu_id, 0);
        dev.menus.insert(
            (int_menu_id, 0),
            V4l2QueryMenu {
                id: int_menu_id,
                index: 0,
                name: String::new(),
                value: 400_000_000,
            },
        );

        let mut host = MemoryVlcCtrlHost::new();
        let ctrls = controls_init(&mut host, &mut dev, 5);
        assert_eq!(ctrls.len(), 2);
        assert_eq!(
            host.vars["power-line-frequency"].choices,
            vec![
                (VlcValue::Int(0), "Disabled".to_string()),
                (VlcValue::Int(2), "60 Hz".to_string()),
            ]
        );
        assert_eq!(
            host.vars["link_freq"].choices,
            vec![(VlcValue::Int(0), "400000000".to_string())]
        );
    }
}
