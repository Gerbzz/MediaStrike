//! Pure-Rust port of `videolan/vlc` `src/input/input.c` (and core input thread
//! definitions from `src/input/input_internal.h`, `src/input/source.h`, and
//! `include/vlc_input.h`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 1998-2007 VLC authors and VideoLAN
//! Authors: Christophe Massiot <massiot@via.ecp.fr>,
//!          Laurent Aimar <fenrir@via.ecp.fr>
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

use std::cmp::Ordering;
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use crate::prelude::*;

/// Maximum number of queued input control commands (`INPUT_CONTROL_FIFO_SIZE`).
pub const INPUT_CONTROL_FIFO_SIZE: usize = 100;

/// Maximum bound for PTS delay (`INPUT_PTS_DELAY_MAX`, 60 seconds).
pub const INPUT_PTS_DELAY_MAX: VlcTick = vlc_tick_from_sec(60);

/// Default PTS delay (`DEFAULT_PTS_DELAY`, 300 ms).
pub const DEFAULT_PTS_DELAY: VlcTick = vlc_tick_from_ms(300);

/// Idle sleep interval while waiting for decoder FIFOs to drain (`INPUT_IDLE_SLEEP`).
pub const INPUT_IDLE_SLEEP: VlcTick = vlc_tick_from_ms(100);

/// Minimum playback rate (`INPUT_RATE_MIN`).
pub const INPUT_RATE_MIN: f32 = 0.03125;

/// Maximum playback rate (`INPUT_RATE_MAX`).
pub const INPUT_RATE_MAX: f32 = 31.25;

/// Slave source add flags (`SLAVE_ADD_*`).
pub const SLAVE_ADD_NOFLAG: u32 = 0;
pub const SLAVE_ADD_FORCED: u32 = 1 << 0;
pub const SLAVE_ADD_CANFAIL: u32 = 1 << 1;
pub const SLAVE_ADD_SET_TIME: u32 = 1 << 2;

/// Input capability bitflags (`VLC_INPUT_CAPABILITIES_*`).
pub const VLC_INPUT_CAPABILITIES_SEEKABLE: u32 = 1 << 0;
pub const VLC_INPUT_CAPABILITIES_PAUSEABLE: u32 = 1 << 1;
pub const VLC_INPUT_CAPABILITIES_CHANGE_RATE: u32 = 1 << 2;
pub const VLC_INPUT_CAPABILITIES_REWINDABLE: u32 = 1 << 3;

/// Title flags (`INPUT_TITLE_*`).
pub const INPUT_TITLE_MENU: u32 = 0x01;
pub const INPUT_TITLE_INTERACTIVE: u32 = 0x02;
pub const INPUT_TITLE_MAIN: u32 = 0x04;

/// Demuxer step status codes (`VLC_DEMUXER_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxStatus {
    Eof = 0,
    Success = 1,
    GenericError = -1,
    Buffering = -2,
}

/// Input thread mode (`enum input_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum InputType {
    #[default]
    Playback,
    Preparsing,
    Thumbnailing,
}

/// Hardware decoding configuration (`hw_dec`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum HwDecCfg {
    #[default]
    Default,
    Disabled,
    Enabled,
}

/// Input lifecycle state (`input_state_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(i32)]
pub enum InputState {
    #[default]
    Init = 0,
    Opening = 1,
    Playing = 2,
    Pause = 3,
    End = 4,
    Error = 5,
}

/// Slave stream type (`enum slave_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SlaveType {
    Spu,
    Generic,
}

/// Slave auto-detection priority (`enum slave_priority`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd)]
#[repr(i32)]
pub enum SlavePriority {
    MatchNone = 1,
    MatchRight = 2,
    MatchLeft = 3,
    MatchAll = 4,
    User = 5,
}

/// ES output selection mode (`es_out_mode_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum EsOutMode {
    None,
    #[default]
    Auto,
    All,
    Partial,
    End,
}

/// 360-degree spherical viewpoint (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

impl Default for VlcViewpoint {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcViewpoint {
    /// Default viewpoint (`vlc_viewpoint_init`): neutral orientation and 80 deg FOV.
    pub const fn new() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: 80.0,
        }
    }

    /// Clip pitch to `[-90, 90]`, wrap yaw/roll into `[-180, 180]`, and clip FOV to `[20, 160]`.
    pub fn clip(&mut self) {
        self.yaw = wrap_angle_180(self.yaw);
        self.pitch = self.pitch.clamp(-90.0, 90.0);
        self.roll = wrap_angle_180(self.roll);
        self.fov = self.fov.clamp(20.0, 160.0);
    }

    /// Extract `(yaw, pitch, roll)` Euler angles in degrees (`vlc_viewpoint_to_euler`).
    pub fn to_euler(&self) -> (f32, f32, f32) {
        (self.yaw, self.pitch, self.roll)
    }

    /// Set orientation from `(yaw, pitch, roll)` Euler angles in degrees (`vlc_viewpoint_from_euler`).
    pub fn from_euler(&mut self, yaw: f32, pitch: f32, roll: f32) {
        self.yaw = yaw;
        self.pitch = pitch;
        self.roll = roll;
    }
}

fn wrap_angle_180(mut deg: f32) -> f32 {
    if !deg.is_finite() {
        return 0.0;
    }
    deg = deg.rem_euclid(360.0);
    if deg > 180.0 {
        deg - 360.0
    } else {
        deg
    }
}

/// Seek point / chapter (`struct seekpoint_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Seekpoint {
    pub time_offset: VlcTick,
    pub name: Option<String>,
}

impl Default for Seekpoint {
    fn default() -> Self {
        Self {
            time_offset: -1,
            name: None,
        }
    }
}

/// Title descriptor (`struct input_title_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputTitle {
    pub name: Option<String>,
    pub length: VlcTick,
    pub flags: u32,
    pub seekpoints: Vec<Seekpoint>,
}

/// Embedded attachment (`struct input_attachment_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: Option<String>,
    pub data: Vec<u8>,
}

/// Slave media entry (`struct input_item_slave`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItemSlave {
    pub slave_type: SlaveType,
    pub priority: SlavePriority,
    pub forced: bool,
    pub uri: String,
}

/// Comparator matching C `SlaveCompare` (descending by priority).
pub fn slave_compare(a: Option<&InputItemSlave>, b: Option<&InputItemSlave>) -> Ordering {
    match (a, b) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(sa), Some(sb)) => sb.priority.cmp(&sa.priority),
    }
}

/// Returns `true` if `uri` is already present in `slaves` (`SlaveExists`).
pub fn slave_exists(slaves: &[InputItemSlave], uri: &str) -> bool {
    slaves.iter().any(|s| s.uri == uri)
}

/// Deduce slave type from URI path extension (`DeduceSlaveType` / `input_item_slave_GetType`).
pub fn deduce_slave_type(uri: &str) -> SlaveType {
    const SPU_EXTS: &[&str] = &[
        "aqt", "ass", "cdg", "dks", "idx", "jss", "mpl2", "mpsub", "pjs", "psb", "rt", "sami",
        "sbv", "scc", "smi", "srt", "ssa", "stl", "sub", "tt", "ttml", "usf", "vtt", "webvtt",
    ];

    let without_query = uri.split(['?', '#']).next().unwrap_or(uri);
    let ext = match without_query.rsplit_once('.') {
        Some((_, e)) if !e.contains('/') && !e.contains('\\') => e,
        _ => return SlaveType::Generic,
    };

    if SPU_EXTS.iter().any(|known| ext.eq_ignore_ascii_case(known)) {
        SlaveType::Spu
    } else {
        SlaveType::Generic
    }
}

/// Parse `#`-separated slave list from `"input-slave"` option (`GetVarSlaves`).
pub fn parse_var_slaves(input_slave_opt: &str) -> Vec<InputItemSlave> {
    let mut out = Vec::new();
    for raw in input_slave_opt.split('#') {
        let trimmed = raw.trim_start_matches(' ');
        if trimmed.is_empty() {
            continue;
        }
        let uri = if trimmed.contains("://") {
            trimmed.to_string()
        } else {
            path_to_file_uri(trimmed)
        };
        let slave_type = deduce_slave_type(&uri);
        out.push(InputItemSlave {
            slave_type,
            priority: SlavePriority::User,
            forced: false,
            uri,
        });
    }
    out
}

/// Convert a filesystem path to a `file://` URI (minimal RFC 3986 encoding).
pub fn path_to_file_uri(path: &str) -> String {
    let normalized = path.replace('\\', "/");
    let mut out = String::from("file://");
    if !normalized.starts_with('/') {
        out.push('/');
    }
    for byte in normalized.bytes() {
        match byte {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'_'
            | b'.'
            | b'~'
            | b'/'
            | b':' => out.push(byte as char),
            _ => {
                out.push('%');
                out.push(hex_upper(byte >> 4));
                out.push(hex_upper(byte & 0x0f));
            }
        }
    }
    out
}

fn hex_upper(n: u8) -> char {
    match n {
        0..=9 => (b'0' + n) as char,
        10..=15 => (b'A' + (n - 10)) as char,
        _ => '0',
    }
}

/// Compute `.idx` candidate path when given a `.sub` subtitle path (`input_SubtitleFile2Uri`).
pub fn subtitle_sub_to_idx_candidate(subtitle_path: &str) -> Option<String> {
    if let Some(stem) = subtitle_path.strip_suffix(".sub") {
        Some(format!("{stem}.idx"))
    } else {
        None
    }
}

/// Parsed components of a Media Resource Locator (`input_SplitMRL`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MrlParts {
    pub access: String,
    pub demux: String,
    pub path: String,
    pub anchor: String,
}

/// Split `<access>[/<demux>]://<path>[#<anchor>]` (`input_SplitMRL`).
///
/// Strips any leading `$` from `access` and `demux` to disable module-name substitution,
/// matching upstream VLC's security invariant.
pub fn split_mrl(mrl: &str) -> MrlParts {
    let mut anchor = String::new();
    let (head, path) = match mrl.split_once(':') {
        Some((before_colon, after_colon)) => {
            let after_slashes = after_colon.strip_prefix("//").unwrap_or(after_colon);
            if let Some((p, a)) = after_slashes.split_once('#') {
                anchor = a.to_string();
                (before_colon, p.to_string())
            } else {
                (before_colon, after_slashes.to_string())
            }
        }
        None => (mrl, String::new()),
    };

    let (raw_access, raw_demux) = match head.split_once('/') {
        Some((a, d)) => (a, d),
        None => (head, ""),
    };

    let access = raw_access.strip_prefix('$').unwrap_or(raw_access).to_string();
    let demux = raw_demux.strip_prefix('$').unwrap_or(raw_demux).to_string();

    MrlParts {
        access,
        demux,
        path,
        anchor,
    }
}

/// Parsed title/chapter range from an MRL section specifier (`MRLSections`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MrlSections {
    pub title_start: i32,
    pub title_end: i32,
    pub chapter_start: i32,
    pub chapter_end: i32,
}

impl Default for MrlSections {
    fn default() -> Self {
        Self {
            title_start: -1,
            title_end: -1,
            chapter_start: -1,
            chapter_end: -1,
        }
    }
}

/// Parse C `strtoul(s, &end, 0)` bounded to `0..=i32::MAX` (`MRLSeekPoint`).
fn parse_c_title_or_chapter(s: &str) -> (i32, &str) {
    let bytes = s.as_bytes();
    let mut idx = 0usize;
    while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
        idx += 1;
    }
    let start_digits = idx;
    let (radix, digit_start) = if idx + 1 < bytes.len()
        && bytes[idx] == b'0'
        && (bytes[idx + 1] == b'x' || bytes[idx + 1] == b'X')
    {
        (16u64, idx + 2)
    } else if idx < bytes.len() && bytes[idx] == b'0' {
        (8u64, idx + 1)
    } else {
        (10u64, idx)
    };

    let mut pos = digit_start;
    let mut acc: u64 = 0;
    let mut overflow = false;
    let mut any_digit = digit_start > start_digits && radix == 8;

    while pos < bytes.len() {
        let d = match bytes[pos] {
            b'0'..=b'9' => (bytes[pos] - b'0') as u64,
            b'a'..=b'f' if radix == 16 => (bytes[pos] - b'a' + 10) as u64,
            b'A'..=b'F' if radix == 16 => (bytes[pos] - b'A' + 10) as u64,
            _ => break,
        };
        if d >= radix {
            break;
        }
        any_digit = true;
        if let Some(next) = acc.checked_mul(radix).and_then(|v| v.checked_add(d)) {
            acc = next;
        } else {
            overflow = true;
        }
        pos += 1;
    }

    if !any_digit {
        return (-1, s);
    }
    let val = if overflow || acc > i32::MAX as u64 {
        -1
    } else {
        acc as i32
    };
    (val, &s[pos..])
}

fn mrl_seek_point(mut s: &str) -> (i32, i32, &str) {
    let (title, rest) = parse_c_title_or_chapter(s);
    s = rest;
    let chapter = if let Some(after_colon) = s.strip_prefix(':') {
        let (c, rest2) = parse_c_title_or_chapter(after_colon);
        s = rest2;
        c
    } else {
        -1
    };
    (title, chapter, s)
}

/// Parse `[title_start][:chapter_start][-[title_end][:chapter_end]]` (`MRLSections`).
///
/// On trailing unparsed characters (syntax error), returns all fields as `-1`.
pub fn parse_mrl_sections(spec: &str) -> MrlSections {
    let (title_start, chapter_start, rest) = if !spec.starts_with('-') {
        mrl_seek_point(spec)
    } else {
        (-1, -1, spec)
    };

    let (title_end, chapter_end, rest) = if let Some(after_dash) = rest.strip_prefix('-') {
        mrl_seek_point(after_dash)
    } else {
        (-1, -1, rest)
    };

    if !rest.is_empty() {
        return MrlSections::default();
    }

    MrlSections {
        title_start,
        title_end,
        chapter_start,
        chapter_end,
    }
}

/// Pattern descriptor matching `patterns[]` in `InputGetExtraFiles`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ExtraFilePattern {
    pub access_force: Option<&'static str>,
    pub match_ext: &'static str,
    pub start: u32,
    pub stop: u32,
    pub pad_digits: usize,
    pub prefix: &'static str,
    pub suffix: &'static str,
}

/// Ordered extra-file autodetection patterns from `InputGetExtraFiles`.
pub const EXTRA_FILE_PATTERNS: &[ExtraFilePattern] = &[
    ExtraFilePattern {
        access_force: Some("concat"),
        match_ext: ".001",
        start: 2,
        stop: 999,
        pad_digits: 3,
        prefix: ".",
        suffix: "",
    },
    ExtraFilePattern {
        access_force: None,
        match_ext: ".part1.rar",
        start: 2,
        stop: 9,
        pad_digits: 1,
        prefix: ".part",
        suffix: ".rar",
    },
    ExtraFilePattern {
        access_force: None,
        match_ext: ".part01.rar",
        start: 2,
        stop: 99,
        pad_digits: 2,
        prefix: ".part",
        suffix: ".rar",
    },
    ExtraFilePattern {
        access_force: None,
        match_ext: ".part001.rar",
        start: 2,
        stop: 999,
        pad_digits: 3,
        prefix: ".part",
        suffix: ".rar",
    },
    ExtraFilePattern {
        access_force: None,
        match_ext: ".rar",
        start: 0,
        stop: 99,
        pad_digits: 2,
        prefix: ".r",
        suffix: "",
    },
    ExtraFilePattern {
        access_force: Some("concat"),
        match_ext: ".mts",
        start: 1,
        stop: 999,
        pad_digits: 0,
        prefix: ".mts",
        suffix: "",
    },
];

/// Generate candidate extra-file URIs for `mrl` using a predicate `exists(uri)`.
///
/// Mirrors `InputGetExtraFiles` + `InputGetExtraFilesPattern`:
/// - Only runs if `access` is empty or `"file"`.
/// - Rejects MRLs containing `#` or `?`.
/// - Stops scanning on the first non-existent index.
/// - Returns `(extra_uris, forced_access)`.
pub fn collect_extra_files<F>(
    access: &str,
    mrl: &str,
    mut exists: F,
) -> (Vec<String>, Option<&'static str>)
where
    F: FnMut(&str) -> bool,
{
    if !access.is_empty() && access != "file" {
        return (Vec::new(), None);
    }
    if mrl.contains('#') || mrl.contains('?') {
        return (Vec::new(), None);
    }

    for pat in EXTRA_FILE_PATTERNS {
        if let Some(stem) = mrl.strip_suffix(pat.match_ext) {
            let mut list = Vec::new();
            for i in pat.start..=pat.stop {
                let candidate = if pat.pad_digits > 0 {
                    format!(
                        "{stem}{}{i:0width$}{}",
                        pat.prefix,
                        pat.suffix,
                        width = pat.pad_digits
                    )
                } else {
                    format!("{stem}{}{i}{}", pat.prefix, pat.suffix)
                };
                if !exists(&candidate) {
                    break;
                }
                list.push(candidate);
            }
            let forced = if !list.is_empty() {
                pat.access_force
            } else {
                None
            };
            return (list, forced);
        }
    }

    (Vec::new(), None)
}

/// Control request kind (`enum input_control_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum InputControlType {
    SetState,
    SetRate,
    SetPosition,
    SetTime,
    SetProgram,
    SetTitle,
    SetTitleNext,
    SetTitlePrev,
    SetSeekpoint,
    SetSeekpointNext,
    SetSeekpointPrev,
    SetBookmark,
    ResetPosition,
    NavActivate,
    NavUp,
    NavDown,
    NavLeft,
    NavRight,
    NavPopup,
    NavMenu,
    SetEs,
    SetEsList,
    UnsetEs,
    RestartEs,
    SetEsCatIds,
    SetViewpoint,
    SetInitialViewpoint,
    UpdateViewpoint,
    SetCategoryDelay,
    SetEsDelay,
    AddSlave,
    SetSubsFps,
    SetRecordState,
    SetFrameNext,
    SetFramePrevious,
    NeedDataFrameNext,
    SeekFramePrevious,
    SetRenderer,
    SetVbiPage,
    SetVbiTransparency,
}

impl InputControlType {
    /// Returns `true` if the control represents a seek / navigation request (`ControlIsSeekRequest`).
    pub const fn is_seek_request(self) -> bool {
        matches!(
            self,
            Self::SetPosition
                | Self::SetTime
                | Self::SetTitle
                | Self::SetTitleNext
                | Self::SetTitlePrev
                | Self::SetSeekpoint
                | Self::SetSeekpointNext
                | Self::SetSeekpointPrev
                | Self::NavActivate
                | Self::NavUp
                | Self::NavDown
                | Self::NavLeft
                | Self::NavRight
                | Self::NavPopup
                | Self::NavMenu
        )
    }

    /// Returns `true` if the control should be processed before opening access/demux (`ControlTypeIsEarly`).
    pub const fn is_early(self) -> bool {
        matches!(
            self,
            Self::SetProgram | Self::SetCategoryDelay | Self::SetEsCatIds
        )
    }

    /// Returns `true` if consecutive identical control types coalesce in the FIFO (`ControlGetReducedIndexLocked`).
    pub const fn is_coalescing(self) -> bool {
        matches!(
            self,
            Self::SetState
                | Self::SetRate
                | Self::SetPosition
                | Self::SetTime
                | Self::SetProgram
                | Self::SetTitle
                | Self::SetSeekpoint
                | Self::SetViewpoint
        )
    }
}

/// Control payload (`input_control_param_t`).
#[derive(Debug, Clone, PartialEq)]
pub enum InputControlParam {
    None,
    Value(VlcValue),
    Viewpoint(VlcViewpoint),
    EsId(String),
    EsList {
        category: EsCategory,
        ids: Vec<String>,
    },
    Time {
        fast_seek: bool,
        val: VlcTick,
    },
    Position {
        fast_seek: bool,
        val: f64,
    },
    CatDelay {
        category: EsCategory,
        delay: VlcTick,
    },
    CatIds {
        category: EsCategory,
        str_ids: Option<String>,
    },
    EsDelay {
        id: String,
        delay: VlcTick,
    },
    VbiPage {
        id: String,
        page: u32,
    },
    VbiTransparency {
        id: String,
        enabled: bool,
    },
    RecordState {
        enabled: bool,
        dir_path: Option<String>,
    },
    FramePreviousSeek {
        pts: VlcTick,
        frame_rate: u32,
        frame_rate_base: u32,
        steps: i32,
        failed: bool,
    },
    Slave(InputItemSlave),
    Renderer(Option<String>),
}

/// Queued control entry (`input_control_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct InputControl {
    pub kind: InputControlType,
    pub param: InputControlParam,
}

/// Thread-safe bounded control queue mirroring `lock_control` / `wait_control` / `control[]`.
#[derive(Debug)]
struct ControlQueueState {
    items: VecDeque<InputControl>,
    stopped: bool,
}

#[derive(Debug)]
pub struct ControlQueue {
    inner: Mutex<ControlQueueState>,
    cond: Condvar,
}

impl Default for ControlQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl ControlQueue {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(ControlQueueState {
                items: VecDeque::with_capacity(INPUT_CONTROL_FIFO_SIZE),
                stopped: false,
            }),
            cond: Condvar::new(),
        }
    }

    /// Push a control into the bounded FIFO, coalescing where allowed (`input_ControlPush`).
    pub fn push(&self, mut control: InputControl) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("control lock poisoned".into()))?;
        if guard.stopped {
            return Err(VlcError::Generic("input control stopped".into()));
        }

        if let Some(prev) = guard.items.back_mut() {
            if prev.kind == control.kind {
                if control.kind.is_coalescing() {
                    *prev = control;
                    self.cond.notify_one();
                    return Ok(());
                }
                if control.kind == InputControlType::UpdateViewpoint {
                    if let (
                        InputControlParam::Viewpoint(prev_vp),
                        InputControlParam::Viewpoint(new_vp),
                    ) = (&prev.param, &mut control.param)
                    {
                        let (yaw1, pitch1, roll1) = prev_vp.to_euler();
                        let (yaw2, pitch2, roll2) = new_vp.to_euler();
                        new_vp.from_euler(yaw1 + yaw2, pitch1 + pitch2, roll1 + roll2);
                        new_vp.fov += prev_vp.fov;
                        *prev = control;
                        self.cond.notify_one();
                        return Ok(());
                    }
                }
            }
        }

        if guard.items.len() >= INPUT_CONTROL_FIFO_SIZE {
            return Err(VlcError::Generic("input control fifo overflow".into()));
        }

        guard.items.push_back(control);
        self.cond.notify_one();
        Ok(())
    }

    /// Discard all queued controls and mark the input stopped (`input_Stop`).
    pub fn stop(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.items.clear();
            guard.stopped = true;
            self.cond.notify_all();
        }
    }

    pub fn is_stopped(&self) -> bool {
        self.inner.lock().map(|g| g.stopped).unwrap_or(true)
    }

    /// Pop the next early control (`ControlPopEarly`).
    pub fn pop_early(&self) -> Option<InputControl> {
        let mut guard = self.inner.lock().ok()?;
        let pos = guard.items.iter().position(|c| c.kind.is_early())?;
        guard.items.remove(pos)
    }

    /// Try to pop the head control without blocking or with an optional timeout (`ControlPop`).
    pub fn pop(
        &self,
        timeout: Option<Duration>,
        postpone_seek: bool,
    ) -> Result<InputControl, VlcError> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("control lock poisoned".into()))?;

        loop {
            if guard.stopped {
                return Err(VlcError::Generic("stopped".into()));
            }
            let blocked_by_seek = guard
                .items
                .front()
                .map(|c| postpone_seek && c.kind.is_seek_request())
                .unwrap_or(true);
            if !blocked_by_seek {
                if let Some(ctrl) = guard.items.pop_front() {
                    return Ok(ctrl);
                }
            }

            match timeout {
                Some(dur) if dur.is_zero() => return Err(VlcError::Timeout),
                Some(dur) => {
                    let (new_guard, wait_res) = self
                        .cond
                        .wait_timeout(guard, dur)
                        .map_err(|_| VlcError::Generic("condvar wait failed".into()))?;
                    guard = new_guard;
                    if wait_res.timed_out() {
                        if guard.stopped {
                            return Err(VlcError::Generic("stopped".into()));
                        }
                        let still_blocked = guard
                            .items
                            .front()
                            .map(|c| postpone_seek && c.kind.is_seek_request())
                            .unwrap_or(true);
                        if !still_blocked {
                            if let Some(ctrl) = guard.items.pop_front() {
                                return Ok(ctrl);
                            }
                        }
                        return Err(VlcError::Timeout);
                    }
                }
                None => {
                    guard = self
                        .cond
                        .wait(guard)
                        .map_err(|_| VlcError::Generic("condvar wait failed".into()))?;
                }
            }
        }
    }

    pub fn len(&self) -> usize {
        self.inner.lock().map(|g| g.items.len()).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Input event emitted to listeners (`struct vlc_input_event`).
#[derive(Debug, Clone, PartialEq)]
pub enum InputEvent {
    State {
        value: InputState,
        date: VlcTick,
    },
    Dead,
    Eof,
    Rate(f32),
    Capabilities(u32),
    Times {
        position: f64,
        time: VlcTick,
        normal_time: VlcTick,
        length: VlcTick,
        live: bool,
    },
    TitleNewList {
        titles: Vec<InputTitle>,
    },
    TitleSelected {
        selected_idx: usize,
    },
    Seekpoint {
        title: usize,
        seekpoint: usize,
    },
    Record(bool),
    Signal {
        quality: f64,
        strength: f64,
    },
    Cache(f32),
    SubsFps(f32),
    Attachments(Vec<InputAttachment>),
    NavFailed(InputControlType),
    FrameNextStatus(i32),
    FramePreviousStatus(i32),
}

/// Per-source descriptor (`input_source_t` in `src/input/source.h`).
#[derive(Debug, Clone, PartialEq)]
pub struct InputSource {
    pub str_id: Option<String>,
    pub auto_id: i32,
    pub autoselected: bool,
    pub title_demux: bool,
    pub titles: Vec<InputTitle>,
    pub title_offset: i32,
    pub seekpoint_offset: i32,
    pub title_start: i32,
    pub title_end: i32,
    pub seekpoint_start: i32,
    pub seekpoint_end: i32,
    pub can_pause: bool,
    pub can_seek: bool,
    pub can_pace_control: bool,
    pub can_rate_control: bool,
    pub can_stream_record: bool,
    pub rescale_ts: bool,
    pub fps: f64,
    pub slave_sub: bool,
    pub sub_rate: f32,
    pub pts_delay: VlcTick,
    pub normal_time: VlcTick,
    pub reported_normal_time: VlcTick,
    pub eof: bool,
}

impl InputSource {
    /// Allocate a new `InputSource` (`InputSourceNew`), computing the MD5 hex `str_id`
    /// when `mrl` is `Some`.
    pub fn new(mrl: Option<&str>) -> Self {
        Self {
            str_id: mrl.map(md5_hex),
            auto_id: 0,
            autoselected: false,
            title_demux: false,
            titles: Vec::new(),
            title_offset: 0,
            seekpoint_offset: 0,
            title_start: -1,
            title_end: -1,
            seekpoint_start: -1,
            seekpoint_end: -1,
            can_pause: false,
            can_seek: false,
            can_pace_control: false,
            can_rate_control: false,
            can_stream_record: false,
            rescale_ts: false,
            fps: 0.0,
            slave_sub: false,
            sub_rate: 0.0,
            pts_delay: 0,
            normal_time: VLC_TICK_0,
            reported_normal_time: VLC_TICK_INVALID,
            eof: false,
        }
    }

    /// Compute the capability bitmask (`InitProperties`).
    pub const fn capabilities(&self) -> u32 {
        let mut caps = 0u32;
        if self.can_seek {
            caps |= VLC_INPUT_CAPABILITIES_SEEKABLE;
        }
        if self.can_pause || !self.can_pace_control {
            caps |= VLC_INPUT_CAPABILITIES_PAUSEABLE;
        }
        if !self.can_pace_control || self.can_rate_control {
            caps |= VLC_INPUT_CAPABILITIES_CHANGE_RATE;
        }
        if !self.rescale_ts && !self.can_pace_control && self.can_rate_control {
            caps |= VLC_INPUT_CAPABILITIES_REWINDABLE;
        }
        caps
    }

    /// Check title/seekpoint end bounds (`UpdateTitleSeekpoint`).
    pub fn check_title_seekpoint_end(&self, title: i32, seekpoint: i32) -> DemuxStatus {
        let title_end = self.title_end - self.title_offset;
        let seekpoint_end = self.seekpoint_end - self.seekpoint_offset;

        if title_end >= 0 && seekpoint_end >= 0 {
            if title > title_end || (title == title_end && seekpoint > seekpoint_end) {
                return DemuxStatus::Eof;
            }
        } else if seekpoint_end >= 0 {
            if seekpoint > seekpoint_end {
                return DemuxStatus::Eof;
            }
        } else if title_end >= 0 && title > title_end {
            return DemuxStatus::Eof;
        }
        DemuxStatus::Success
    }
}

/// Configuration for creating an `InputThread` (`struct vlc_input_thread_cfg`).
#[derive(Debug, Clone)]
pub struct InputThreadConfig {
    pub input_type: InputType,
    pub hw_dec: HwDecCfg,
    pub renderer: Option<String>,
    pub preparse_subitems: bool,
    pub interact: bool,
    pub cr_average: i64,
    pub start_time_sec: f64,
    pub stop_time_sec: f64,
    pub run_time_sec: f64,
    pub low_delay: bool,
    pub jitter_max: VlcTick,
}

impl Default for InputThreadConfig {
    fn default() -> Self {
        Self {
            input_type: InputType::Playback,
            hw_dec: HwDecCfg::Default,
            renderer: None,
            preparse_subitems: false,
            interact: true,
            cr_average: 40,
            start_time_sec: 0.0,
            stop_time_sec: 0.0,
            run_time_sec: 0.0,
            low_delay: false,
            jitter_max: 0,
        }
    }
}

/// State for previous-frame stepping (`prev_frame` in `input_thread_private_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PrevFrameState {
    pub last_pts: VlcTick,
    pub enabled: bool,
    pub end: bool,
}

impl Default for PrevFrameState {
    fn default() -> Self {
        Self {
            last_pts: VLC_TICK_INVALID,
            enabled: false,
            end: false,
        }
    }
}

/// Pure-Rust representation of `input_thread_t` / `input_thread_private_t`.
#[derive(Debug)]
pub struct InputThread {
    pub uri: String,
    pub input_type: InputType,
    pub hw_dec: bool,
    pub preparse_subitems: bool,
    pub state: InputState,
    pub is_running: bool,
    pub recording: bool,
    pub pause_after_buffering: bool,
    pub rate: f32,
    pub start_time: VlcTick,
    pub stop_time: VlcTick,
    pub low_delay: bool,
    pub jitter_max: VlcTick,
    pub out_pace_control: bool,
    pub has_sout: bool,
    pub renderer: Option<String>,
    pub viewpoint: VlcViewpoint,
    pub viewpoint_changed: bool,
    pub title_offset: i32,
    pub seekpoint_offset: i32,
    pub attachments: Vec<InputAttachment>,
    pub master: InputSource,
    pub slaves: Vec<InputSource>,
    pub slave_subs_rate: f32,
    pub prev_frame: PrevFrameState,
    pub next_frame_need_data: bool,
    pub controls: Arc<ControlQueue>,
    pub events: Vec<InputEvent>,
    pub meta: VlcMeta,
}

impl InputThread {
    /// Construct a new `InputThread` (`input_Create`).
    pub fn create(uri: impl Into<String>, cfg: &InputThreadConfig) -> Self {
        let hw_dec = match cfg.hw_dec {
            HwDecCfg::Default | HwDecCfg::Enabled => true,
            HwDecCfg::Disabled => false,
        };
        let mut thread = Self {
            uri: uri.into(),
            input_type: cfg.input_type,
            hw_dec,
            preparse_subitems: cfg.preparse_subitems,
            state: InputState::Init,
            is_running: false,
            recording: false,
            pause_after_buffering: false,
            rate: 1.0,
            start_time: 0,
            stop_time: 0,
            low_delay: cfg.low_delay,
            jitter_max: cfg.jitter_max,
            out_pace_control: cfg.input_type == InputType::Thumbnailing,
            has_sout: false,
            renderer: if cfg.input_type == InputType::Playback {
                cfg.renderer.clone()
            } else {
                None
            },
            viewpoint: VlcViewpoint::new(),
            viewpoint_changed: false,
            title_offset: 0,
            seekpoint_offset: 0,
            attachments: Vec::new(),
            master: InputSource::new(None),
            slaves: Vec::new(),
            slave_subs_rate: 0.0,
            prev_frame: PrevFrameState::default(),
            next_frame_need_data: false,
            controls: Arc::new(ControlQueue::new()),
            events: Vec::new(),
            meta: VlcMeta::new(),
        };
        thread.set_stop_start(cfg.start_time_sec, cfg.stop_time_sec, cfg.run_time_sec);
        thread
    }

    /// Compute and validate `start_time` / `stop_time` from options (`SetStopStart`).
    pub fn set_stop_start(&mut self, start_sec: f64, stop_sec: f64, run_sec: f64) {
        self.start_time = (CLOCK_FREQ as f64 * start_sec).round() as VlcTick;
        self.stop_time = (CLOCK_FREQ as f64 * stop_sec).round() as VlcTick;

        if self.stop_time <= 0 {
            let run = (CLOCK_FREQ as f64 * run_sec).round() as VlcTick;
            if run < 0 {
                self.stop_time = 0;
            } else {
                self.stop_time = self.start_time.saturating_add(run);
            }
        }

        if self.stop_time > 0 && self.stop_time <= self.start_time {
            self.stop_time = 0;
        }
    }

    /// Compute effective item duration (`input_GetItemDuration`).
    pub fn item_duration(&self, duration: VlcTick) -> VlcTick {
        if self.stop_time == 0 {
            duration - self.start_time
        } else {
            self.stop_time - self.start_time
        }
    }

    /// Transition input state and emit capability/state events (`input_ChangeState`).
    pub fn change_state(&mut self, new_state: InputState, state_date: VlcTick) {
        if self.state == new_state {
            return;
        }
        self.state = new_state;
        if new_state == InputState::End || new_state == InputState::Error {
            self.events.push(InputEvent::Capabilities(0));
        }
        self.events.push(InputEvent::State {
            value: new_state,
            date: state_date,
        });
    }

    /// Compute effective PTS delay and `cr_average` across master and slaves (`UpdatePtsDelay`).
    pub fn compute_pts_delay_and_cr_average(&self, base_cr_average: i64) -> (VlcTick, i64) {
        let mut pts_delay = self.master.pts_delay;
        for slave in &self.slaves {
            pts_delay = pts_delay.max(slave.pts_delay);
        }
        if pts_delay < 0 {
            pts_delay = 0;
        }
        let cr_average = if DEFAULT_PTS_DELAY > 0 {
            base_cr_average.saturating_mul(pts_delay) / DEFAULT_PTS_DELAY
        } else {
            0
        };
        (pts_delay, cr_average)
    }

    /// Compute subtitle playback rate ratio (`RequestSubRate`).
    pub fn request_sub_rate(&mut self, slave_fps: f32) {
        let fps = self.master.fps as f32;
        if fps > 1.0 && slave_fps > 1.0 {
            self.slave_subs_rate = fps / slave_fps;
        } else if self.slave_subs_rate != 0.0 {
            self.slave_subs_rate = 1.0;
        }
    }

    /// Map a user normalized position `[0.0, 1.0]` onto `[start_time, stop_time]` (`ControlSetPosition`).
    pub fn map_normalized_position(&self, pos: f64, total_length: VlcTick) -> f64 {
        if total_length <= 0 {
            return pos;
        }
        let len = total_length as f64;
        let start = self.start_time as f64;
        if self.stop_time != 0 {
            (start + pos * (self.stop_time as f64 - start)) / len
        } else {
            (start + pos * (len - start)) / len
        }
    }

    /// Clamp, validate, and apply playback rate (`INPUT_CONTROL_SET_RATE`).
    ///
    /// Returns `(new_rate, changed)`.
    pub fn apply_rate(&mut self, requested: f32) -> (f32, bool) {
        let mut rate = requested.abs();
        let sign = if requested < 0.0 { -1.0 } else { 1.0 };

        if rate > INPUT_RATE_MAX {
            rate = INPUT_RATE_MAX;
        } else if rate < INPUT_RATE_MIN {
            rate = INPUT_RATE_MIN;
        }

        if sign < 0.0 {
            if self.master.rescale_ts {
                rate = self.rate;
            } else {
                rate *= sign;
            }
        }

        if rate != 1.0
            && ((!self.master.can_rate_control && !self.master.rescale_ts)
                || (self.has_sout && !self.out_pace_control))
        {
            rate = 1.0;
        }

        let changed = rate != self.rate;
        if changed {
            self.rate = rate;
            self.events.push(InputEvent::Rate(rate));
        }
        (rate, changed)
    }

    /// Apply viewpoint update (`INPUT_CONTROL_*_VIEWPOINT`).
    pub fn apply_viewpoint(&mut self, kind: InputControlType, vp: VlcViewpoint) -> VlcResult<()> {
        match kind {
            InputControlType::SetInitialViewpoint => {
                if !self.viewpoint_changed {
                    self.viewpoint = vp;
                }
            }
            InputControlType::SetViewpoint => {
                self.viewpoint_changed = true;
                self.viewpoint = vp;
            }
            InputControlType::UpdateViewpoint => {
                self.viewpoint_changed = true;
                let (yaw1, pitch1, roll1) = self.viewpoint.to_euler();
                let (yaw2, pitch2, roll2) = vp.to_euler();
                let clamped_pitch = (pitch1 + pitch2).clamp(-85.0, 85.0);
                self.viewpoint
                    .from_euler(yaw1 + yaw2, clamped_pitch, roll1 + roll2);
                self.viewpoint.fov += vp.fov;
            }
            _ => return Err(VlcError::InvalidArg("not a viewpoint control".into())),
        }
        self.viewpoint.clip();
        Ok(())
    }

    /// Compute target PTS and buffering duration for `SeekFramePrevious`.
    ///
    /// Returns `Ok((target_pts, buffering_duration))` or `Err(status_errno)` if the
    /// seek loop hit the start of the stream (`EAGAIN`) or repeated the same PTS (`EINVAL`).
    pub fn compute_prev_frame_seek(
        &mut self,
        pts: VlcTick,
        frame_rate: u32,
        frame_rate_base: u32,
        steps: i32,
        failed: bool,
    ) -> Result<(VlcTick, VlcTick), i32> {
        let fps = if frame_rate == 0 || frame_rate_base == 0 {
            30.0_f64
        } else {
            (frame_rate as f64 / frame_rate_base as f64).ceil().max(1.0)
        };
        let frame_duration = (CLOCK_FREQ as f64 / fps) as VlcTick;
        let steps_duration = frame_duration.saturating_mul(steps as i64);

        let mut target = pts - self.master.normal_time - steps_duration;
        if target < VLC_TICK_0 {
            target = VLC_TICK_0;
        }

        if target == self.prev_frame.last_pts && failed {
            self.prev_frame.end = target == VLC_TICK_0;
            // POSIX EAGAIN = -11, EINVAL = -22 (signaled as negative errno in VLC)
            return Err(if self.prev_frame.end { -11 } else { -22 });
        }

        self.prev_frame.last_pts = target;
        let buffering_duration = steps_duration + frame_duration.saturating_mul(5);
        Ok((target, buffering_duration))
    }

    /// Reset previous-frame stepping state (`ResetFramePrevious`).
    pub fn reset_frame_previous(&mut self) {
        self.prev_frame.enabled = false;
        self.prev_frame.end = false;
    }

    /// Append attachments and emit `InputEvent::Attachments` (`AppendAttachment`).
    pub fn append_attachments(&mut self, new_attachments: Vec<InputAttachment>) {
        if new_attachments.is_empty() {
            return;
        }
        self.attachments.extend(new_attachments.iter().cloned());
        self.events.push(InputEvent::Attachments(new_attachments));
    }

    /// Find an attachment by name (`input_GetAttachment`).
    pub fn get_attachment(&self, name: &str) -> Option<&InputAttachment> {
        self.attachments.iter().find(|a| a.name == name)
    }

    /// Determine ES out mode and program ID list from `"programs"` and `"sout-all"` (`InitPrograms`).
    pub fn resolve_programs(&self, programs_opt: Option<&str>, sout_all: bool) -> (EsOutMode, Vec<i32>) {
        if self.has_sout && self.renderer.is_none() {
            if let Some(prgms) = programs_opt {
                if !prgms.is_empty() {
                    let ids: Vec<i32> = prgms
                        .split(',')
                        .filter(|s| !s.is_empty())
                        .map(|s| s.trim().parse::<i32>().unwrap_or(0))
                        .collect();
                    if !ids.is_empty() {
                        return (EsOutMode::Partial, ids);
                    }
                }
            }
            if sout_all {
                return (EsOutMode::All, Vec::new());
            }
        }
        (EsOutMode::Auto, Vec::new())
    }

    /// Convenience wrappers matching `input_SetTime` / `input_SetPosition` / `input_Stop`.
    pub fn push_time(&self, time: VlcTick, fast_seek: bool) -> VlcResult<()> {
        self.controls.push(InputControl {
            kind: InputControlType::SetTime,
            param: InputControlParam::Time {
                fast_seek,
                val: time,
            },
        })
    }

    pub fn push_position(&self, position: f64, fast_seek: bool) -> VlcResult<()> {
        self.controls.push(InputControl {
            kind: InputControlType::SetPosition,
            param: InputControlParam::Position {
                fast_seek,
                val: position,
            },
        })
    }

    pub fn stop(&self) {
        self.controls.stop();
    }

    pub fn is_stopped(&self) -> bool {
        self.controls.is_stopped()
    }

    pub fn can_pace_control(&self) -> bool {
        self.master.can_pace_control
    }
}

/// Pure-Rust RFC 1321 MD5 hex digest for `InputSource::new(Some(mrl))`.
fn md5_hex(input: &str) -> String {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];

    let bytes = input.as_bytes();
    let bit_len = (bytes.len() as u64).wrapping_mul(8);
    let mut msg = bytes.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());

    let mut a0: u32 = 0x67452301;
    let mut b0: u32 = 0xefcdab89;
    let mut c0: u32 = 0x98badcfe;
    let mut d0: u32 = 0x10325476;

    for chunk in msg.chunks_exact(64) {
        let mut m = [0u32; 16];
        for (i, w) in m.iter_mut().enumerate() {
            *w = u32::from_le_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }

        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let temp = a
                .wrapping_add(f)
                .wrapping_add(K[i])
                .wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(temp.rotate_left(S[i]));
        }

        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut hex = String::with_capacity(32);
    for word in [a0, b0, c0, d0] {
        for byte in word.to_le_bytes() {
            hex.push(hex_lower(byte >> 4));
            hex.push(hex_lower(byte & 0x0f));
        }
    }
    hex
}

fn hex_lower(n: u8) -> char {
    match n {
        0..=9 => (b'0' + n) as char,
        10..=15 => (b'a' + (n - 10)) as char,
        _ => '0',
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_split_mrl_and_sections() {
        let parts = split_mrl("file/$avformat://media/movie.mkv#1:2-3:4");
        assert_eq!(parts.access, "file");
        assert_eq!(parts.demux, "avformat");
        assert_eq!(parts.path, "media/movie.mkv");
        assert_eq!(parts.anchor, "1:2-3:4");

        let sec = parse_mrl_sections(&parts.anchor);
        assert_eq!(
            sec,
            MrlSections {
                title_start: 1,
                title_end: 3,
                chapter_start: 2,
                chapter_end: 4,
            }
        );

        let open_end = parse_mrl_sections("2-");
        assert_eq!(
            open_end,
            MrlSections {
                title_start: 2,
                title_end: -1,
                chapter_start: -1,
                chapter_end: -1,
            }
        );

        let invalid = parse_mrl_sections("1:2bad");
        assert_eq!(invalid, MrlSections::default());
    }

    #[test]
    fn test_control_queue_coalescing_and_early_pop() {
        let q = ControlQueue::new();
        q.push(InputControl {
            kind: InputControlType::SetPosition,
            param: InputControlParam::Position {
                fast_seek: false,
                val: 0.25,
            },
        })
        .unwrap();
        q.push(InputControl {
            kind: InputControlType::SetPosition,
            param: InputControlParam::Position {
                fast_seek: true,
                val: 0.75,
            },
        })
        .unwrap();
        // Coalesced consecutive SetPosition into one item.
        assert_eq!(q.len(), 1);

        q.push(InputControl {
            kind: InputControlType::SetProgram,
            param: InputControlParam::Value(VlcValue::Int(42)),
        })
        .unwrap();

        let early = q.pop_early().expect("expected early SetProgram");
        assert_eq!(early.kind, InputControlType::SetProgram);

        // Postpone seek should defer SetPosition with immediate timeout.
        assert_eq!(
            q.pop(Some(Duration::ZERO), true),
            Err(VlcError::Timeout)
        );
        let seek = q.pop(Some(Duration::ZERO), false).unwrap();
        assert_eq!(
            seek.param,
            InputControlParam::Position {
                fast_seek: true,
                val: 0.75,
            }
        );
    }

    #[test]
    fn test_collect_extra_files_and_slave_deduce() {
        let existing = [
            "file:///tmp/clip.002",
            "file:///tmp/clip.003",
            "file:///tmp/clip.005",
        ];
        let (extras, forced) = collect_extra_files("file", "file:///tmp/clip.001", |u| {
            existing.contains(&u)
        });
        assert_eq!(extras, vec!["file:///tmp/clip.002", "file:///tmp/clip.003"]);
        assert_eq!(forced, Some("concat"));

        assert_eq!(deduce_slave_type("file:///subs/movie.srt"), SlaveType::Spu);
        assert_eq!(
            deduce_slave_type("file:///audio/track.flac"),
            SlaveType::Generic
        );
        assert_eq!(
            subtitle_sub_to_idx_candidate("/subs/movie.sub"),
            Some("/subs/movie.idx".to_string())
        );
    }

    #[test]
    fn test_rate_duration_and_md5_source_id() {
        let cfg = InputThreadConfig {
            start_time_sec: 10.0,
            stop_time_sec: 0.0,
            run_time_sec: 25.0,
            ..Default::default()
        };
        let mut input = InputThread::create("file:///video.mp4", &cfg);
        input.master.can_rate_control = true;
        input.master.rescale_ts = true;

        assert_eq!(input.start_time, vlc_tick_from_sec(10));
        assert_eq!(input.stop_time, vlc_tick_from_sec(35));
        assert_eq!(input.item_duration(vlc_tick_from_sec(100)), vlc_tick_from_sec(25));

        let (rate, changed) = input.apply_rate(100.0);
        assert!(changed);
        assert_eq!(rate, INPUT_RATE_MAX);

        let src = InputSource::new(Some("abc"));
        assert_eq!(src.str_id.as_deref(), Some("900150983cd24fb0d6963f7d28e17f72"));
    }
}
