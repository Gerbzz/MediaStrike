//! Pure-Rust port of `videolan/vlc` `src/input/vlmshell.c` (VLM shell command
//! parser, state machine, message tree builder, and batch config load/save).
//!
//! Upstream source: `src/input/vlmshell.c` (~1093 LOC)
//! Copyright (C) 2000-2005 VLC authors and VideoLAN
//! Authors: Simon Latapie <garf@videolan.org>
//!          Laurent Aimar <fenrir@videolan.org>
//!          Gildas Bazin <gbazin@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later, matching upstream `videolan/vlc`.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use crate::prelude::*;

/// Quote characters recognized by the VLM shell tokenizer (`quotes` in `vlmshell.c`).
pub const VLM_QUOTES: &str = "\"'";

/// Playback state of a VLM media player instance (mirrors `enum vlc_player_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlmPlayerState {
    #[default]
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

impl VlmPlayerState {
    /// String label emitted by `vlm_ShowMedia`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Playing => "playing",
            Self::Paused => "paused",
            Self::Stopped | Self::Started | Self::Stopping => "stopped",
        }
    }
}

/// Broadcast-specific options for a VLM media item (`vlm_media_t::broadcast`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlmMediaBroadcast {
    pub loop_playback: bool,
}

/// VLM media configuration (`vlm_media_t` in `include/vlc_vlm.h`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlmMedia {
    pub id: i64,
    pub enabled: bool,
    pub name: String,
    pub inputs: Vec<String>,
    pub options: Vec<String>,
    pub output: Option<String>,
    pub broadcast: VlmMediaBroadcast,
}

impl VlmMedia {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: 0,
            enabled: false,
            name: name.into(),
            inputs: Vec::new(),
            options: Vec::new(),
            output: None,
            broadcast: VlmMediaBroadcast::default(),
        }
    }
}

/// Live runtime instance of a VLM media item (`vlm_media_instance_sys_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlmMediaInstance {
    pub name: Option<String>,
    pub index: usize,
    pub state: VlmPlayerState,
    pub position: f64,
    pub time: VlcTick,
    pub length: VlcTick,
    pub rate: f32,
    pub title: isize,
    pub chapter: isize,
    pub can_seek: bool,
}

impl Default for VlmMediaInstance {
    fn default() -> Self {
        Self {
            name: None,
            index: 0,
            state: VlmPlayerState::Stopped,
            position: 0.0,
            time: VLC_TICK_INVALID,
            length: VLC_TICK_INVALID,
            rate: 1.0,
            title: -1,
            chapter: -1,
            can_seek: false,
        }
    }
}

impl VlmMediaInstance {
    pub fn new(name: Option<String>, index: usize) -> Self {
        Self {
            name,
            index,
            ..Self::default()
        }
    }
}

/// Internal VLM media entry containing config and active instances (`vlm_media_sys_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlmMediaSys {
    pub cfg: VlmMedia,
    pub instances: Vec<VlmMediaInstance>,
}

impl VlmMediaSys {
    pub fn new(cfg: VlmMedia) -> Self {
        Self {
            cfg,
            instances: Vec::new(),
        }
    }
}

/// Hierarchical VLM response/status tree (`struct vlm_message_t` in `include/vlc_vlm.h`).
///
/// A parent node holds `(name, None)` on success or `(name, Some(error))` on error.
/// If a node has children, `value` is typically `None` (except e.g. `media: "( N broadcast )"`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlmMessage {
    pub name: String,
    pub value: Option<String>,
    pub children: Vec<VlmMessage>,
}

impl VlmMessage {
    /// Creates a message node with no value (`vlm_MessageSimpleNew`).
    pub fn simple(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: None,
            children: Vec::new(),
        }
    }

    /// Creates a message node with a string value (`vlm_MessageNew`).
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: Some(value.into()),
            children: Vec::new(),
        }
    }

    /// Appends a child node and returns a mutable reference to it (`vlm_MessageAdd`).
    pub fn add(&mut self, child: VlmMessage) -> &mut VlmMessage {
        self.children.push(child);
        let idx = self.children.len() - 1;
        &mut self.children[idx]
    }
}

/// C-compatible alias for [`VlmMessage::simple`].
pub fn vlm_message_simple_new(name: &str) -> VlmMessage {
    VlmMessage::simple(name)
}

/// C-compatible alias for [`VlmMessage::new`].
pub fn vlm_message_new(name: &str, value: &str) -> VlmMessage {
    VlmMessage::new(name, value)
}

/// C-compatible alias for [`VlmMessage::add`].
pub fn vlm_message_add<'a>(
    parent: &'a mut VlmMessage,
    child: VlmMessage,
) -> &'a mut VlmMessage {
    parent.add(child)
}

/// VLM control query codes (`enum vlm_query_e` in `include/vlc_vlm.h`).
#[derive(Debug, Clone, PartialEq)]
pub enum VlmQuery<'a> {
    GetMedias,
    ClearMedias,
    AddMedia(VlmMedia),
    DelMedia(i64),
    ChangeMedia(VlmMedia),
    GetMedia(i64),
    GetMediaId(&'a str),
    GetMediaInstances(i64),
    ClearMediaInstances(i64),
    StartMediaBroadcastInstance {
        id: i64,
        instance_name: Option<&'a str>,
        input_index: usize,
    },
    StopMediaInstance {
        id: i64,
        instance_name: Option<&'a str>,
    },
    PauseMediaInstance {
        id: i64,
        instance_name: Option<&'a str>,
    },
    GetMediaInstanceTime {
        id: i64,
        instance_name: Option<&'a str>,
    },
    SetMediaInstanceTime {
        id: i64,
        instance_name: Option<&'a str>,
        time: VlcTick,
    },
    GetMediaInstancePosition {
        id: i64,
        instance_name: Option<&'a str>,
    },
    SetMediaInstancePosition {
        id: i64,
        instance_name: Option<&'a str>,
        position: f64,
    },
}

/// Typed result produced by [`Vlm::control_internal`].
#[derive(Debug, Clone, PartialEq)]
pub enum VlmQueryResult {
    Unit,
    MediaId(i64),
    Media(VlmMedia),
    Medias(Vec<VlmMedia>),
    Instances(Vec<VlmMediaInstance>),
    Time(VlcTick),
    Position(f64),
}

/// Pure-Rust VLM engine state (`struct vlm_t` in `src/input/vlm_internal.h`).
#[derive(Debug, Clone)]
pub struct Vlm {
    next_id: i64,
    pub media: Vec<VlmMediaSys>,
    pub load_errors: Vec<String>,
}

impl Default for Vlm {
    fn default() -> Self {
        Self::new()
    }
}

impl Vlm {
    /// Creates an empty VLM instance.
    pub fn new() -> Self {
        Self {
            next_id: 1,
            media: Vec::new(),
            load_errors: Vec::new(),
        }
    }

    /// Searches for a media item by exact name (`vlm_MediaSearch`).
    pub fn media_search(&self, name: &str) -> Option<&VlmMediaSys> {
        self.media.iter().find(|m| m.cfg.name == name)
    }

    /// Mutable variant of [`Vlm::media_search`].
    pub fn media_search_mut(&mut self, name: &str) -> Option<&mut VlmMediaSys> {
        self.media.iter_mut().find(|m| m.cfg.name == name)
    }

    fn find_media_by_id(&self, id: i64) -> Option<&VlmMediaSys> {
        self.media.iter().find(|m| m.cfg.id == id)
    }

    fn find_media_by_id_mut(&mut self, id: i64) -> Option<&mut VlmMediaSys> {
        self.media.iter_mut().find(|m| m.cfg.id == id)
    }

    fn find_instance_mut<'a>(
        media: &'a mut VlmMediaSys,
        instance_name: Option<&str>,
    ) -> Option<&'a mut VlmMediaInstance> {
        let target = instance_name.unwrap_or("default");
        media.instances.iter_mut().find(|inst| {
            inst.name.as_deref().unwrap_or("default") == target
        })
    }

    fn find_instance<'a>(
        media: &'a VlmMediaSys,
        instance_name: Option<&str>,
    ) -> Option<&'a VlmMediaInstance> {
        let target = instance_name.unwrap_or("default");
        media.instances.iter().find(|inst| {
            inst.name.as_deref().unwrap_or("default") == target
        })
    }

    /// Executes an internal VLM control query (`vlm_ControlInternal`).
    pub fn control_internal(&mut self, query: VlmQuery<'_>) -> VlcResult<VlmQueryResult> {
        match query {
            VlmQuery::GetMedias => {
                let list = self.media.iter().map(|m| m.cfg.clone()).collect();
                Ok(VlmQueryResult::Medias(list))
            }
            VlmQuery::ClearMedias => {
                self.media.clear();
                Ok(VlmQueryResult::Unit)
            }
            VlmQuery::AddMedia(mut cfg) => {
                if cfg.name.is_empty() || self.media_search(&cfg.name).is_some() {
                    return Err(VlcError::InvalidArg("invalid or duplicate media name".into()));
                }
                let id = self.next_id;
                self.next_id += 1;
                cfg.id = id;
                self.media.push(VlmMediaSys::new(cfg));
                Ok(VlmQueryResult::MediaId(id))
            }
            VlmQuery::DelMedia(id) => {
                let before = self.media.len();
                self.media.retain(|m| m.cfg.id != id);
                if self.media.len() == before {
                    Err(VlcError::NotFound(format!("media id {id}")))
                } else {
                    Ok(VlmQueryResult::Unit)
                }
            }
            VlmQuery::ChangeMedia(cfg) => {
                let media = self
                    .find_media_by_id_mut(cfg.id)
                    .ok_or_else(|| VlcError::NotFound(format!("media id {}", cfg.id)))?;
                media.cfg = cfg;
                Ok(VlmQueryResult::Unit)
            }
            VlmQuery::GetMedia(id) => {
                let media = self
                    .find_media_by_id(id)
                    .ok_or_else(|| VlcError::NotFound(format!("media id {id}")))?;
                Ok(VlmQueryResult::Media(media.cfg.clone()))
            }
            VlmQuery::GetMediaId(name) => {
                let media = self
                    .media_search(name)
                    .ok_or_else(|| VlcError::NotFound(name.to_string()))?;
                Ok(VlmQueryResult::MediaId(media.cfg.id))
            }
            VlmQuery::GetMediaInstances(id) => {
                let media = self
                    .find_media_by_id(id)
                    .ok_or_else(|| VlcError::NotFound(format!("media id {id}")))?;
                Ok(VlmQueryResult::Instances(media.instances.clone()))
            }
            VlmQuery::ClearMediaInstances(id) => {
                let media = self
                    .find_media_by_id_mut(id)
                    .ok_or_else(|| VlcError::NotFound(format!("media id {id}")))?;
                media.instances.clear();
                Ok(VlmQueryResult::Unit)
            }
            VlmQuery::StartMediaBroadcastInstance {
                id,
                instance_name,
                input_index,
            } => {
                let media = self
                    .find_media_by_id_mut(id)
                    .ok_or_else(|| VlcError::NotFound(format!("media id {id}")))?;
                if !media.cfg.enabled {
                    return Err(VlcError::Generic("media disabled".into()));
                }
                if media.cfg.inputs.is_empty() || input_index >= media.cfg.inputs.len() {
                    return Err(VlcError::InvalidArg("input index out of range".into()));
                }
                if let Some(inst) = Self::find_instance_mut(media, instance_name) {
                    inst.index = input_index;
                    inst.state = VlmPlayerState::Playing;
                    inst.can_seek = true;
                } else {
                    let mut inst =
                        VlmMediaInstance::new(instance_name.map(str::to_string), input_index);
                    inst.state = VlmPlayerState::Playing;
                    inst.can_seek = true;
                    media.instances.push(inst);
                }
                Ok(VlmQueryResult::Unit)
            }
            VlmQuery::StopMediaInstance { id, instance_name } => {
                let media = self
                    .find_media_by_id_mut(id)
                    .ok_or_else(|| VlcError::NotFound(format!("media id {id}")))?;
                let target = instance_name.unwrap_or("default");
                let before = media.instances.len();
                media
                    .instances
                    .retain(|inst| inst.name.as_deref().unwrap_or("default") != target);
                if media.instances.len() == before {
                    Err(VlcError::NotFound("instance not found".into()))
                } else {
                    Ok(VlmQueryResult::Unit)
                }
            }
            VlmQuery::PauseMediaInstance { id, instance_name } => {
                let media = self
                    .find_media_by_id_mut(id)
                    .ok_or_else(|| VlcError::NotFound(format!("media id {id}")))?;
                let inst = Self::find_instance_mut(media, instance_name)
                    .ok_or_else(|| VlcError::NotFound("instance not found".into()))?;
                inst.state = match inst.state {
                    VlmPlayerState::Paused => VlmPlayerState::Playing,
                    _ => VlmPlayerState::Paused,
                };
                Ok(VlmQueryResult::Unit)
            }
            VlmQuery::GetMediaInstanceTime { id, instance_name } => {
                let media = self
                    .find_media_by_id(id)
                    .ok_or_else(|| VlcError::NotFound(format!("media id {id}")))?;
                let inst = Self::find_instance(media, instance_name)
                    .ok_or_else(|| VlcError::NotFound("instance not found".into()))?;
                Ok(VlmQueryResult::Time(inst.time))
            }
            VlmQuery::SetMediaInstanceTime {
                id,
                instance_name,
                time,
            } => {
                let media = self
                    .find_media_by_id_mut(id)
                    .ok_or_else(|| VlcError::NotFound(format!("media id {id}")))?;
                let inst = Self::find_instance_mut(media, instance_name)
                    .ok_or_else(|| VlcError::NotFound("instance not found".into()))?;
                inst.time = time.max(0);
                if inst.length > 0 {
                    inst.position = (inst.time as f64 / inst.length as f64).clamp(0.0, 1.0);
                }
                Ok(VlmQueryResult::Unit)
            }
            VlmQuery::GetMediaInstancePosition { id, instance_name } => {
                let media = self
                    .find_media_by_id(id)
                    .ok_or_else(|| VlcError::NotFound(format!("media id {id}")))?;
                let inst = Self::find_instance(media, instance_name)
                    .ok_or_else(|| VlcError::NotFound("instance not found".into()))?;
                Ok(VlmQueryResult::Position(inst.position))
            }
            VlmQuery::SetMediaInstancePosition {
                id,
                instance_name,
                position,
            } => {
                let media = self
                    .find_media_by_id_mut(id)
                    .ok_or_else(|| VlcError::NotFound(format!("media id {id}")))?;
                let inst = Self::find_instance_mut(media, instance_name)
                    .ok_or_else(|| VlcError::NotFound("instance not found".into()))?;
                let clamped = position.clamp(0.0, 1.0);
                inst.position = clamped;
                if inst.length > 0 {
                    inst.time = (clamped * inst.length as f64) as VlcTick;
                }
                Ok(VlmQueryResult::Unit)
            }
        }
    }

    /// Executes a single VLM shell command (`ExecuteCommand` in `vlmshell.c`).
    ///
    /// Returns `Ok(msg)` on `VLC_SUCCESS`, or `Err((VlcError, msg))` on `VLC_EGENERIC`
    /// so callers always receive the constructed [`VlmMessage`] status tree.
    pub fn execute_command(
        &mut self,
        command: &str,
    ) -> Result<VlmMessage, (VlcError, VlmMessage)> {
        execute_command(self, command)
    }
}

/// Finds the end byte index of a possibly quoted VLM command token (`FindCommandEnd`).
///
/// Returns `None` if an opening quote is unclosed or a double-quoted string ends
/// immediately after a backslash.
pub fn find_command_end(sent: &str) -> Option<usize> {
    let bytes = sent.as_bytes();
    let mut i = 0;
    let mut quote: u8 = 0;

    while i < bytes.len() {
        let c = bytes[i];
        if quote == 0 {
            if c == b'"' || c == b'\'' {
                quote = c;
            } else if c.is_ascii_whitespace() {
                return Some(i);
            } else if c == b'\\' {
                i += 1;
                if i == bytes.len() {
                    return Some(i);
                }
            }
        } else if c == quote {
            quote = 0;
        } else if quote == b'"' && c == b'\\' {
            i += 1;
            if i == bytes.len() {
                return None;
            }
        }
        i += 1;
    }

    if quote != 0 { None } else { Some(i) }
}

/// Unescapes a VLM shell token (`Unescape` in `vlmshell.c`).
///
/// Preserves everything starting at an unquoted `#` verbatim so VLC sout chains
/// such as `#transcode{...}:std{...}` are not stripped of escapes.
pub fn unescape(input: &str) -> VlcResult<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    let mut quote: u8 = 0;
    let mut param = false;

    while i < bytes.len() {
        let mut c = bytes[i];
        i += 1;

        if (c == b'#' && quote == 0) || param {
            param = true;
            out.push(c);
            continue;
        }

        if quote == 0 {
            if c == b'"' || c == b'\'' {
                quote = c;
                continue;
            } else if c == b'\\' {
                if i >= bytes.len() {
                    break;
                }
                c = bytes[i];
                i += 1;
                match c {
                    b'"' | b'\'' | b'\\' => {
                        out.push(c);
                        continue;
                    }
                    _ if c.is_ascii_whitespace() => {
                        out.push(c);
                        continue;
                    }
                    _ => {
                        out.push(b'\\');
                    }
                }
            }
        } else {
            if c == quote {
                quote = 0;
                continue;
            }
            if quote == b'"' && c == b'\\' {
                if i >= bytes.len() {
                    return Err(VlcError::InvalidArg("dangling backslash in quoted token".into()));
                }
                c = bytes[i];
                i += 1;
                if c == b'"' || c == b'\\' {
                    out.push(c);
                    continue;
                }
                out.push(b'\\');
            }
        }

        out.push(c);
    }

    String::from_utf8(out)
        .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 after unescape: {e}")))
}

fn c_atoi(s: &str) -> i32 {
    let s = s.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let (neg, rest) = if let Some(r) = s.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (false, r)
    } else {
        (false, s)
    };
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return 0;
    }
    let val = digits.parse::<i64>().unwrap_or(i32::MAX as i64);
    let signed = if neg { -val } else { val };
    signed.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

fn c_sscanf_int(s: &str) -> Option<i32> {
    let s = s.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let (neg, rest) = if let Some(r) = s.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (false, r)
    } else {
        (false, s)
    };
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    let val = digits.parse::<i64>().ok()?;
    let signed = if neg { -val } else { val };
    Some(signed.clamp(i32::MIN as i64, i32::MAX as i64) as i32)
}

fn c_atof(s: &str) -> f64 {
    let s = s.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let bytes = s.as_bytes();
    let mut i = 0;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        i += 1;
    }
    let mut has_digits = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        has_digits = true;
        i += 1;
    }
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            has_digits = true;
            i += 1;
        }
    }
    if !has_digits {
        return 0.0;
    }
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        let exp_start = i;
        i += 1;
        if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
            i += 1;
        }
        let mut exp_digits = false;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            exp_digits = true;
            i += 1;
        }
        if !exp_digits {
            i = exp_start;
        }
    }
    s[..i].parse::<f64>().unwrap_or(0.0)
}

fn execute_syntax_error(cmd: &str) -> (VlcError, VlmMessage) {
    (
        VlcError::InvalidArg(format!("{cmd}: Wrong command syntax")),
        VlmMessage::new(cmd, "Wrong command syntax"),
    )
}

fn execute_is_media(vlm: &mut Vlm, name: &str) -> bool {
    vlm.control_internal(VlmQuery::GetMediaId(name)).is_ok()
}

fn execute_del(vlm: &mut Vlm, name: &str) -> Result<VlmMessage, (VlcError, VlmMessage)> {
    if let Some(id) = vlm.media_search(name).map(|m| m.cfg.id) {
        let _ = vlm.control_internal(VlmQuery::DelMedia(id));
    } else if name == "media" || name == "all" {
        let _ = vlm.control_internal(VlmQuery::ClearMedias);
    } else {
        return Err((
            VlcError::NotFound(format!("{name}: media unknown")),
            VlmMessage::new("del", format!("{name}: media unknown")),
        ));
    }
    Ok(VlmMessage::simple("del"))
}

fn execute_show(vlm: &Vlm, name: Option<&str>) -> VlmMessage {
    match name {
        None => vlm_show(vlm, None, None),
        Some(n) => match vlm.media_search(n) {
            Some(media) => vlm_show(vlm, Some(media), None),
            None => vlm_show(vlm, None, Some(n)),
        },
    }
}

fn execute_help() -> VlmMessage {
    let mut root = VlmMessage::simple("help");

    let commands = root.add(VlmMessage::simple("Commands Syntax:"));
    commands.add(VlmMessage::simple("new (name) broadcast [properties]"));
    commands.add(VlmMessage::simple("setup (name) (properties)"));
    commands.add(VlmMessage::simple("show [(name)|media]"));
    commands.add(VlmMessage::simple("del (name)|all|media"));
    commands.add(VlmMessage::simple("control (name) [instance_name] (command)"));
    commands.add(VlmMessage::simple("save (config_file)"));
    commands.add(VlmMessage::simple("export"));
    commands.add(VlmMessage::simple("load (config_file)"));

    let props = root.add(VlmMessage::simple("Media Proprieties Syntax:"));
    props.add(VlmMessage::simple("input (input_name)"));
    props.add(VlmMessage::simple("inputdel (input_name)|all"));
    props.add(VlmMessage::simple("inputdeln input_number"));
    props.add(VlmMessage::simple("output (output_name)"));
    props.add(VlmMessage::simple("option (option_name)[=value]"));
    props.add(VlmMessage::simple("enabled|disabled"));
    props.add(VlmMessage::simple("loop|unloop"));

    let control = root.add(VlmMessage::simple("Control Commands Syntax:"));
    control.add(VlmMessage::simple("play [input_number]"));
    control.add(VlmMessage::simple("pause"));
    control.add(VlmMessage::simple("stop"));
    control.add(VlmMessage::simple(
        "seek [+-](percentage) | [+-](seconds)s | [+-](milliseconds)ms",
    ));

    root
}

fn is_control_verb(s: &str) -> bool {
    matches!(s, "play" | "stop" | "pause" | "seek")
}

fn execute_control(
    vlm: &mut Vlm,
    name: &str,
    args: &[String],
) -> Result<VlmMessage, (VlcError, VlmMessage)> {
    if !execute_is_media(vlm, name) {
        return Err((
            VlcError::NotFound(format!("{name}: media unknown")),
            VlmMessage::new("control", format!("{name}: media unknown")),
        ));
    }

    if args.is_empty() {
        return Err(execute_syntax_error("control"));
    }

    let mut index = 0;
    let mut instance_name: Option<&str> = None;
    if !is_control_verb(&args[index]) {
        index = 1;
        instance_name = Some(args[0].as_str());
        if index >= args.len() || !is_control_verb(&args[index]) {
            return Err(execute_syntax_error("control"));
        }
    }

    let control = args[index].as_str();
    let argument = args.get(index + 1).map(|s| s.as_str());

    let (media_id, inputs) = {
        let media = vlm
            .media_search(name)
            .ok_or_else(|| {
                (
                    VlcError::NotFound(format!("{name}: media unknown")),
                    VlmMessage::new("control", format!("{name}: media unknown")),
                )
            })?;
        (media.cfg.id, media.cfg.inputs.clone())
    };

    let res = match control {
        "play" => {
            let mut input_index = 0usize;
            if let Some(arg) = argument {
                let idx_opt = c_sscanf_int(arg)
                    .filter(|&i| i > 0 && ((i - 1) as usize) < inputs.len())
                    .map(|i| (i - 1) as usize);
                if let Some(idx) = idx_opt {
                    input_index = idx;
                } else if let Some(pos) = inputs.iter().position(|inp| inp == arg) {
                    input_index = pos;
                }
            }
            vlm.control_internal(VlmQuery::StartMediaBroadcastInstance {
                id: media_id,
                instance_name,
                input_index,
            })
        }
        "seek" => {
            if let Some(arg) = argument {
                let is_relative = arg.starts_with('+') || arg.starts_with('-');
                if arg.contains("ms") || arg.contains('s') {
                    let mut new_time: VlcTick = if arg.contains("ms") {
                        vlc_tick_from_ms(c_atoi(arg) as i64)
                    } else {
                        vlc_tick_from_sec(c_atoi(arg) as i64)
                    };
                    if is_relative {
                        let cur_time = match vlm.control_internal(VlmQuery::GetMediaInstanceTime {
                            id: media_id,
                            instance_name,
                        }) {
                            Ok(VlmQueryResult::Time(t)) => t,
                            _ => 0,
                        };
                        new_time += cur_time;
                    }
                    if new_time < 0 {
                        new_time = 0;
                    }
                    vlm.control_internal(VlmQuery::SetMediaInstanceTime {
                        id: media_id,
                        instance_name,
                        time: new_time,
                    })
                } else {
                    let mut new_pos = c_atof(arg) / 100.0;
                    if is_relative {
                        let cur_pos =
                            match vlm.control_internal(VlmQuery::GetMediaInstancePosition {
                                id: media_id,
                                instance_name,
                            }) {
                                Ok(VlmQueryResult::Position(p)) => p,
                                _ => 0.0,
                            };
                        new_pos += cur_pos;
                    }
                    new_pos = new_pos.clamp(0.0, 1.0);
                    vlm.control_internal(VlmQuery::SetMediaInstancePosition {
                        id: media_id,
                        instance_name,
                        position: new_pos,
                    })
                }
            } else {
                Err(VlcError::InvalidArg("missing seek argument".into()))
            }
        }
        "stop" => vlm.control_internal(VlmQuery::StopMediaInstance {
            id: media_id,
            instance_name,
        }),
        "pause" => vlm.control_internal(VlmQuery::PauseMediaInstance {
            id: media_id,
            instance_name,
        }),
        _ => Err(VlcError::Generic("unknown control verb".into())),
    };

    if res.is_err() {
        Ok(VlmMessage::new("control", "unknown error"))
    } else {
        Ok(VlmMessage::simple("control"))
    }
}

fn execute_export(vlm: &Vlm) -> VlmMessage {
    let exported = save_config(vlm);
    VlmMessage::new("export", exported)
}

fn execute_save(vlm: &Vlm, path: &str) -> Result<VlmMessage, (VlcError, VlmMessage)> {
    let saved = save_config(vlm);
    match fs::write(Path::new(path), saved) {
        Ok(()) => Ok(VlmMessage::simple("save")),
        Err(e) => Err((
            VlcError::Io(e.to_string()),
            VlmMessage::new("save", "Unable to save to file"),
        )),
    }
}

fn execute_load(vlm: &mut Vlm, path: &str) -> Result<VlmMessage, (VlcError, VlmMessage)> {
    let meta = match fs::metadata(Path::new(path)) {
        Ok(m) => m,
        Err(e) => {
            return Err((
                VlcError::Io(e.to_string()),
                VlmMessage::new("load", "Unable to load from file"),
            ));
        }
    };

    if !meta.is_file() {
        return Err((
            VlcError::Io("not a regular file".into()),
            VlmMessage::new("load", "Read file error"),
        ));
    }

    let contents = match fs::read_to_string(Path::new(path)) {
        Ok(s) => s,
        Err(e) => {
            return Err((
                VlcError::Io(e.to_string()),
                VlmMessage::new("load", "Read file error"),
            ));
        }
    };

    if load_config(vlm, &contents).is_err() {
        return Err((
            VlcError::Generic("Error while loading file".into()),
            VlmMessage::new("load", "Error while loading file"),
        ));
    }

    Ok(VlmMessage::simple("load"))
}

fn execute_media_property(
    vlm: &mut Vlm,
    id: i64,
    is_new: bool,
    properties: &[String],
) -> Result<VlmMessage, (VlcError, VlmMessage)> {
    let cmd = if is_new { "new" } else { "setup" };

    let mut cfg = match vlm.control_internal(VlmQuery::GetMedia(id)) {
        Ok(VlmQueryResult::Media(m)) => m,
        _ => {
            return Err((
                VlcError::NotFound("unknown media".into()),
                VlmMessage::new(cmd, "unknown media"),
            ));
        }
    };

    let mut i = 0usize;
    while i < properties.len() {
        let option = properties[i].as_str();
        let value = properties.get(i + 1).map(|s| s.as_str());

        let missing = |prop: &str| {
            let msg = format!("missing argument for {prop}");
            (VlcError::InvalidArg(msg.clone()), VlmMessage::new(cmd, msg))
        };

        let step_result: Result<(), (VlcError, VlmMessage)> = match option {
            "enabled" => {
                cfg.enabled = true;
                Ok(())
            }
            "disabled" => {
                cfg.enabled = false;
                Ok(())
            }
            "input" => match value {
                Some(v) => {
                    cfg.inputs.push(v.to_string());
                    i += 1;
                    Ok(())
                }
                None => Err(missing("input")),
            },
            "inputdel" if value == Some("all") => {
                cfg.inputs.clear();
                i += 1;
                Ok(())
            }
            "inputdel" => match value {
                Some(v) => {
                    if let Some(pos) = cfg.inputs.iter().position(|x| x == v) {
                        cfg.inputs.remove(pos);
                    }
                    i += 1;
                    Ok(())
                }
                None => Err(missing("inputdel")),
            },
            "inputdeln" => match value {
                Some(v) => {
                    let idx = c_atoi(v);
                    if idx > 0 && (idx as usize) <= cfg.inputs.len() {
                        cfg.inputs.remove((idx - 1) as usize);
                    }
                    i += 1;
                    Ok(())
                }
                None => Err(missing("inputdeln")),
            },
            "output" => match value {
                Some(v) => {
                    cfg.output = if v.is_empty() {
                        None
                    } else {
                        Some(v.to_string())
                    };
                    i += 1;
                    Ok(())
                }
                None => Err(missing("output")),
            },
            "option" => match value {
                Some(v) => {
                    cfg.options.push(v.to_string());
                    i += 1;
                    Ok(())
                }
                None => Err(missing("option")),
            },
            "loop" => {
                cfg.broadcast.loop_playback = true;
                Ok(())
            }
            "unloop" => {
                cfg.broadcast.loop_playback = false;
                Ok(())
            }
            _ => Err((
                VlcError::InvalidArg(format!("PROP: name={option} unknown")),
                VlmMessage::new(cmd, "Wrong command syntax"),
            )),
        };

        if let Err(err) = step_result {
            if is_new {
                let _ = vlm.control_internal(VlmQuery::DelMedia(cfg.id));
            }
            return Err(err);
        }

        i += 1;
    }

    match vlm.control_internal(VlmQuery::ChangeMedia(cfg)) {
        Ok(_) => Ok(VlmMessage::simple(cmd)),
        Err(e) => Err((e, VlmMessage::simple(cmd))),
    }
}

fn execute_new(
    vlm: &mut Vlm,
    name: &str,
    media_type: &str,
    properties: &[String],
) -> Result<VlmMessage, (VlcError, VlmMessage)> {
    if name == "all" || name == "media" {
        return Err((
            VlcError::InvalidArg("\"all\" and \"media\" are reserved names".into()),
            VlmMessage::new("new", "\"all\" and \"media\" are reserved names"),
        ));
    }
    if execute_is_media(vlm, name) {
        return Err((
            VlcError::InvalidArg(format!("{name}: Name already in use")),
            VlmMessage::new("new", format!("{name}: Name already in use")),
        ));
    }

    if media_type == "broadcast" {
        let cfg = VlmMedia::new(name);
        let id = match vlm.control_internal(VlmQuery::AddMedia(cfg)) {
            Ok(VlmQueryResult::MediaId(id)) => id,
            _ => {
                return Err((
                    VlcError::Generic("could not create media".into()),
                    VlmMessage::new("new", "could not create media"),
                ));
            }
        };
        execute_media_property(vlm, id, true, properties)
    } else {
        Err((
            VlcError::Unsupported(format!("{media_type}: unsupported type")),
            VlmMessage::new("new", format!("{media_type}: unsupported type")),
        ))
    }
}

fn execute_setup(
    vlm: &mut Vlm,
    name: &str,
    properties: &[String],
) -> Result<VlmMessage, (VlcError, VlmMessage)> {
    if execute_is_media(vlm, name) {
        if let Ok(VlmQueryResult::MediaId(id)) = vlm.control_internal(VlmQuery::GetMediaId(name)) {
            return execute_media_property(vlm, id, false, properties);
        }
    }

    Err((
        VlcError::NotFound(format!("{name} unknown")),
        VlmMessage::new("setup", format!("{name} unknown")),
    ))
}

/// Tokenizes and executes a single VLM shell command (`ExecuteCommand` in `vlmshell.c`).
pub fn execute_command(
    vlm: &mut Vlm,
    command: &str,
) -> Result<VlmMessage, (VlcError, VlmMessage)> {
    let mut args: Vec<String> = Vec::new();
    let mut rest = command;

    while !rest.is_empty() {
        let trimmed = rest.trim_start_matches(|c: char| c.is_ascii_whitespace());
        if trimmed.len() != rest.len() {
            rest = trimmed;
            continue;
        }

        // Support for comments
        if args.is_empty() && rest.starts_with('#') {
            return Ok(VlmMessage::simple(""));
        }

        let Some(end) = find_command_end(rest) else {
            return Err((
                VlcError::InvalidArg("Incomplete command".into()),
                VlmMessage::new("Incomplete command", rest),
            ));
        };

        let raw_token = &rest[..end];
        let token = unescape(raw_token).map_err(|e| {
            (
                e,
                VlmMessage::new("Incomplete command", rest),
            )
        })?;
        args.push(token);
        rest = &rest[end..];
    }

    if args.is_empty() {
        return Ok(VlmMessage::simple(""));
    }

    match args[0].as_str() {
        "del" => {
            if args.len() != 2 {
                return Err(execute_syntax_error(&args[0]));
            }
            execute_del(vlm, &args[1])
        }
        "show" => {
            if args.len() > 2 {
                return Err(execute_syntax_error(&args[0]));
            }
            Ok(execute_show(vlm, args.get(1).map(|s| s.as_str())))
        }
        "help" => {
            if args.len() != 1 {
                return Err(execute_syntax_error(&args[0]));
            }
            Ok(execute_help())
        }
        "control" => {
            if args.len() < 3 {
                return Err(execute_syntax_error(&args[0]));
            }
            execute_control(vlm, &args[1], &args[2..])
        }
        "save" => {
            if args.len() != 2 {
                return Err(execute_syntax_error(&args[0]));
            }
            execute_save(vlm, &args[1])
        }
        "export" => {
            if args.len() != 1 {
                return Err(execute_syntax_error(&args[0]));
            }
            Ok(execute_export(vlm))
        }
        "load" => {
            if args.len() != 2 {
                return Err(execute_syntax_error(&args[0]));
            }
            execute_load(vlm, &args[1])
        }
        "new" => {
            if args.len() < 3 {
                return Err(execute_syntax_error(&args[0]));
            }
            execute_new(vlm, &args[1], &args[2], &args[3..])
        }
        "setup" => {
            if args.len() < 2 {
                return Err(execute_syntax_error(&args[0]));
            }
            execute_setup(vlm, &args[1], &args[2..])
        }
        unknown => Err((
            VlcError::Unsupported(format!("{unknown}: Unknown VLM command")),
            VlmMessage::new(unknown, "Unknown VLM command"),
        )),
    }
}

/// Builds a detailed `VlmMessage` tree for a single media (`vlm_ShowMedia`).
pub fn vlm_show_media(media: &VlmMediaSys) -> VlmMessage {
    let cfg = &media.cfg;
    let mut msg = VlmMessage::simple(&cfg.name);

    msg.add(VlmMessage::new("type", "broadcast"));
    msg.add(VlmMessage::new(
        "enabled",
        if cfg.enabled { "yes" } else { "no" },
    ));
    msg.add(VlmMessage::new(
        "loop",
        if cfg.broadcast.loop_playback {
            "yes"
        } else {
            "no"
        },
    ));

    let inputs_node = msg.add(VlmMessage::simple("inputs"));
    for (i, input) in cfg.inputs.iter().enumerate() {
        inputs_node.add(VlmMessage::new((i + 1).to_string(), input));
    }

    msg.add(VlmMessage::new(
        "output",
        cfg.output.as_deref().unwrap_or(""),
    ));

    let options_node = msg.add(VlmMessage::simple("options"));
    for opt in &cfg.options {
        options_node.add(VlmMessage::simple(opt));
    }

    let instances_node = msg.add(VlmMessage::simple("instances"));
    for instance in &media.instances {
        let inst_node = instances_node.add(VlmMessage::simple("instance"));
        inst_node.add(VlmMessage::new(
            "name",
            instance.name.as_deref().unwrap_or("default"),
        ));
        inst_node.add(VlmMessage::new("state", instance.state.as_str()));
        inst_node.add(VlmMessage::new(
            "position",
            format!("{:.6}", instance.position),
        ));
        inst_node.add(VlmMessage::new("time", instance.time.to_string()));
        inst_node.add(VlmMessage::new("length", instance.length.to_string()));
        inst_node.add(VlmMessage::new("rate", format!("{:.6}", instance.rate)));
        inst_node.add(VlmMessage::new("title", instance.title.to_string()));
        inst_node.add(VlmMessage::new("chapter", instance.chapter.to_string()));
        inst_node.add(VlmMessage::new(
            "can-seek",
            if instance.can_seek { "1" } else { "0" },
        ));
        inst_node.add(VlmMessage::new(
            "playlistindex",
            (instance.index + 1).to_string(),
        ));
    }

    msg
}

/// Builds a `show` response tree (`vlm_Show` in `vlmshell.c`).
pub fn vlm_show(vlm: &Vlm, media: Option<&VlmMediaSys>, filter: Option<&str>) -> VlmMessage {
    if let Some(m) = media {
        let mut msg = VlmMessage::simple("show");
        msg.add(vlm_show_media(m));
        return msg;
    }

    if filter == Some("media") {
        let mut msg = VlmMessage::simple("show");
        let child = msg.add(VlmMessage::new(
            "media",
            format!("( {} broadcast )", vlm.media.len()),
        ));
        for m in &vlm.media {
            child.add(vlm_show_media(m));
        }
        return msg;
    }

    if filter.is_none() && media.is_none() {
        return vlm_show(vlm, None, Some("media"));
    }

    VlmMessage::simple("show")
}

/// Executes a multi-line VLM configuration script (`Load` in `vlmshell.c`).
pub fn load_config(vlm: &mut Vlm, script: &str) -> VlcResult<()> {
    let bytes = script.as_bytes();
    let mut pos = 0usize;
    let mut line_no = 1usize;

    while pos < bytes.len() {
        let mut end = pos;
        while end < bytes.len() && bytes[end] != b'\n' && bytes[end] != b'\r' {
            end += 1;
        }
        let line = &script[pos..end];

        if end < bytes.len() && (bytes[end] == b'\r' || bytes[end] == b'\n') {
            end += 1;
            if end < bytes.len() && bytes[end] == b'\n' {
                end += 1;
            }
        }

        if !line.is_empty() {
            if let Err((err, msg)) = execute_command(vlm, line) {
                if let Some(val) = msg.value {
                    vlm.load_errors.push(format!(
                        "Load error on line {line_no}: {}: {val}",
                        msg.name
                    ));
                }
                return Err(err);
            }
        }

        pos = end;
        line_no += 1;
    }

    Ok(())
}

/// Serializes the current VLM configuration as a batch command script (`Save` in `vlmshell.c`).
pub fn save_config(vlm: &Vlm) -> String {
    let mut out = String::from(
        "\n# VLC media player VLM command batch\n# https://www.videolan.org/vlc/\n\n",
    );

    for media in &vlm.media {
        let cfg = &media.cfg;
        let _ = write!(
            out,
            "new {} broadcast {}abled",
            cfg.name,
            if cfg.enabled { "en" } else { "dis" }
        );
        if cfg.broadcast.loop_playback {
            out.push_str(" loop");
        }
        out.push('\n');

        for input in &cfg.inputs {
            let _ = writeln!(out, "setup {} input \"{}\"", cfg.name, input);
        }
        if let Some(output) = &cfg.output {
            let _ = writeln!(out, "setup {} output {}", cfg.name, output);
        }
        for option in &cfg.options {
            let _ = writeln!(out, "setup {} option {}", cfg.name, option);
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenizer_and_unescape_quotes_and_sout_hash() {
        let line = r#"new chan1 broadcast input "file:///my \"movie\".mp4" output #transcode{vcodec=h264}:std{access=http} enabled"#;
        let mut rest = line;
        let mut tokens = Vec::new();
        while !rest.is_empty() {
            let trimmed = rest.trim_start_matches(|c: char| c.is_ascii_whitespace());
            if trimmed.len() != rest.len() {
                rest = trimmed;
                continue;
            }
            let end = find_command_end(rest).expect("valid token end");
            tokens.push(unescape(&rest[..end]).expect("valid unescape"));
            rest = &rest[end..];
        }
        assert_eq!(
            tokens,
            vec![
                "new",
                "chan1",
                "broadcast",
                "input",
                "file:///my \"movie\".mp4",
                "output",
                "#transcode{vcodec=h264}:std{access=http}",
                "enabled",
            ]
        );
        assert_eq!(find_command_end("\"unclosed"), None);
    }

    #[test]
    fn new_setup_show_and_del_lifecycle() {
        let mut vlm = Vlm::new();

        // Reserved names rejected
        assert!(vlm.execute_command("new all broadcast").is_err());
        assert!(vlm.execute_command("new media broadcast").is_err());

        // Create and configure broadcast media
        let msg = vlm
            .execute_command("new stream1 broadcast enabled loop input movie.ts option sout-keep")
            .expect("new stream1 succeeds");
        assert_eq!(msg.name, "new");

        vlm.execute_command("setup stream1 input trailer.ts output #std{mux=ts}")
            .expect("setup succeeds");

        let show = vlm.execute_command("show stream1").expect("show succeeds");
        assert_eq!(show.name, "show");
        let m = &show.children[0];
        assert_eq!(m.name, "stream1");
        assert_eq!(m.children[1], VlmMessage::new("enabled", "yes"));
        assert_eq!(m.children[2], VlmMessage::new("loop", "yes"));
        assert_eq!(m.children[3].children.len(), 2);

        // inputdeln removes 1-based input index
        vlm.execute_command("setup stream1 inputdeln 1")
            .expect("inputdeln succeeds");
        assert_eq!(vlm.media_search("stream1").unwrap().cfg.inputs, vec!["trailer.ts"]);

        // del removes media
        vlm.execute_command("del stream1").expect("del succeeds");
        assert!(vlm.media_search("stream1").is_none());
    }

    #[test]
    fn control_play_seek_pause_and_stop() {
        let mut vlm = Vlm::new();
        vlm.execute_command("new ch1 broadcast enabled input a.mp4 input b.mp4")
            .expect("new succeeds");

        // Start 2nd input by 1-based index on custom instance "inst1"
        vlm.execute_command("control ch1 inst1 play 2")
            .expect("play succeeds");
        {
            let media = vlm.media_search_mut("ch1").unwrap();
            assert_eq!(media.instances.len(), 1);
            assert_eq!(media.instances[0].index, 1);
            assert_eq!(media.instances[0].state, VlmPlayerState::Playing);
            media.instances[0].length = vlc_tick_from_sec(100);
        }

        // Absolute seek in seconds, then relative seek in milliseconds
        vlm.execute_command("control ch1 inst1 seek 10s")
            .expect("seek 10s succeeds");
        assert_eq!(
            vlm.media_search("ch1").unwrap().instances[0].time,
            vlc_tick_from_sec(10)
        );

        vlm.execute_command("control ch1 inst1 seek +500ms")
            .expect("seek +500ms succeeds");
        assert_eq!(
            vlm.media_search("ch1").unwrap().instances[0].time,
            vlc_tick_from_sec(10) + vlc_tick_from_ms(500)
        );

        // Percentage seek clamped to 1.0
        vlm.execute_command("control ch1 inst1 seek 150")
            .expect("seek percent succeeds");
        assert_eq!(vlm.media_search("ch1").unwrap().instances[0].position, 1.0);

        // Pause toggles to Paused; Stop removes instance
        vlm.execute_command("control ch1 inst1 pause")
            .expect("pause succeeds");
        assert_eq!(
            vlm.media_search("ch1").unwrap().instances[0].state,
            VlmPlayerState::Paused
        );

        vlm.execute_command("control ch1 inst1 stop")
            .expect("stop succeeds");
        assert!(vlm.media_search("ch1").unwrap().instances.is_empty());
    }

    #[test]
    fn export_and_load_roundtrip() {
        let mut vlm = Vlm::new();
        vlm.execute_command("new live broadcast enabled loop input rtp://@:5004 output #std{access=udp}")
            .expect("new succeeds");

        let exported = vlm.execute_command("export").expect("export succeeds");
        let script = exported.value.expect("export payload");

        let mut restored = Vlm::new();
        load_config(&mut restored, &script).expect("load_config succeeds");
        let m = restored.media_search("live").expect("restored media");
        assert!(m.cfg.enabled);
        assert!(m.cfg.broadcast.loop_playback);
        assert_eq!(m.cfg.inputs, vec!["rtp://@:5004"]);
        assert_eq!(m.cfg.output.as_deref(), Some("#std{access=udp}"));
    }

    #[test]
    fn new_rolls_back_on_invalid_property_and_help_works() {
        let mut vlm = Vlm::new();
        assert!(vlm.execute_command("new bad broadcast bogus_prop").is_err());
        assert!(vlm.media_search("bad").is_none());

        let help = vlm.execute_command("help").expect("help succeeds");
        assert_eq!(help.name, "help");
        assert_eq!(help.children.len(), 3);
    }
}
