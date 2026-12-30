//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/vlm/vlm.cpp`
//! (with matching declarations from `modules/gui/qt/dialogs/vlm/vlm.hpp`).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/qt/dialogs/vlm/vlm.cpp` (~837 LOC)
//! - Copyright (C) 2008 the VideoLAN team
//! - Authors: Jean-Baptiste Kempf, Jean-François Massol, Clément Sténac
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per VideoLAN VLC upstream)
//!
//! This module implements the VLM (VideoLAN Manager) dialog state machine,
//! broadcast/schedule widget models, `VlmWrapper` command builder, config
//! save/load escaping, and an in-memory `VlmBackend` command executor so all
//! VLM dialog operations work deterministically in safe pure Rust.

use std::collections::BTreeMap;
use std::fmt;

use crate::prelude::*;

/// Default geometry dimensions used when no saved `"VLM/geometry"` exists.
pub const VLM_DEFAULT_WIDTH: u32 = 700;
pub const VLM_DEFAULT_HEIGHT: u32 = 500;

/// Settings key used by upstream `VLMDialog` for persisting window geometry.
pub const VLM_GEOMETRY_SETTINGS_KEY: &str = "VLM/geometry";

/// Default display format for time fields (`"hh:mm:ss"`).
pub const VLM_TIME_DISPLAY_FORMAT: &str = "hh:mm:ss";

/// Platform display format for date fields (`"dd MM yyyy"` on Windows,
/// `"dd MMMM yyyy"` elsewhere).
#[cfg(windows)]
pub const VLM_DATE_DISPLAY_FORMAT: &str = "dd MM yyyy";
#[cfg(not(windows))]
pub const VLM_DATE_DISPLAY_FORMAT: &str = "dd MMMM yyyy";

/// Icon resource identifiers mirrored from `VLMAWidget` / `VLMBroadcast`.
pub const ICON_OPTIONS: &str = ":/menu/ic_fluent_options.svg";
pub const ICON_CLEAR: &str = ":/menu/clear.svg";
pub const ICON_PLAY: &str = ":/menu/ic_fluent_play_filled.svg";
pub const ICON_PAUSE: &str = ":/menu/ic_pause_filled.svg";
pub const ICON_STOP: &str = ":/menu/ic_fluent_stop.svg";
pub const ICON_REPEAT_ALL: &str = ":/menu/ic_fluent_arrow_repeat_all.svg";
pub const ICON_REPEAT_OFF: &str = ":/menu/repeat_off.svg";

/// Media types selectable in the VLM dialog (`QVLM_Broadcast`, `QVLM_Schedule`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlmMediaType {
    #[default]
    Broadcast = 0,
    Schedule = 1,
}

impl VlmMediaType {
    /// Returns the short prefix shown in `ui.vlmListItem` (`"Bcast"` / `"Sched"`).
    pub const fn short_name(self) -> &'static str {
        match self {
            Self::Broadcast => "Bcast",
            Self::Schedule => "Sched",
        }
    }

    /// Returns the full label shown in `ui.mediaType` (`"Broadcast"` / `"Schedule"`).
    pub const fn label(self) -> &'static str {
        match self {
            Self::Broadcast => "Broadcast",
            Self::Schedule => "Schedule",
        }
    }

    /// Converts from the integer combo-box item data.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Broadcast),
            1 => Some(Self::Schedule),
            _ => None,
        }
    }
}

/// Broadcast playback control actions (`ControlBroadcastPlay`, etc.).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum BroadcastControl {
    Play,
    Pause,
    Stop,
    Seek(u32),
}

/// Calendar date (`yyyy/MM/dd`) for VLM scheduled items.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct VlmDate {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

impl Default for VlmDate {
    fn default() -> Self {
        Self {
            year: 2000,
            month: 1,
            day: 1,
        }
    }
}

impl VlmDate {
    pub const fn new(year: u16, month: u8, day: u8) -> Self {
        Self { year, month, day }
    }

    /// Formats as `"yyyy/MM/dd"` as required by `VLMWrapper::EditSchedule`.
    pub fn format_vlm(self) -> String {
        format!("{:04}/{:02}/{:02}", self.year, self.month, self.day)
    }
}

impl fmt::Display for VlmDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}/{:02}/{:02}", self.year, self.month, self.day)
    }
}

/// Wall-clock time (`hh:mm:ss`) for VLM scheduled items.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct VlmTime {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl VlmTime {
    pub const fn new(hour: u8, minute: u8, second: u8) -> Self {
        Self {
            hour,
            minute,
            second,
        }
    }

    /// Formats as `"hh:mm:ss"` as required by `VLMWrapper::EditSchedule`.
    pub fn format_vlm(self) -> String {
        format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
    }
}

impl fmt::Display for VlmTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
    }
}

/// Combined schedule date and time (`"yyyy/MM/dd-hh:mm:ss"`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct VlmDateTime {
    pub date: VlmDate,
    pub time: VlmTime,
}

impl VlmDateTime {
    pub const fn new(date: VlmDate, time: VlmTime) -> Self {
        Self { date, time }
    }

    /// Formats as `"yyyy/MM/dd-hh:mm:ss"`.
    pub fn format_vlm(self) -> String {
        format!("{}-{}", self.date.format_vlm(), self.time.format_vlm())
    }
}

/// Snapshot of a VLM media entry (`vlm_media_t`), returned by `VlmWrapper::get_medias`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlmMediaDescriptor {
    pub name: String,
    pub media_type: VlmMediaType,
    pub inputs: Vec<String>,
    pub options: Vec<String>,
    pub output: String,
    pub enabled: bool,
    pub broadcast_loop: bool,
    pub mux: String,
    pub date_spec: String,
    pub repeat_number: i32,
    pub repeat_days: i32,
    pub playback_state: BroadcastControl,
}

impl VlmMediaDescriptor {
    pub fn new(name: impl Into<String>, media_type: VlmMediaType) -> Self {
        Self {
            name: name.into(),
            media_type,
            inputs: Vec::new(),
            options: Vec::new(),
            output: String::new(),
            enabled: false,
            broadcast_loop: false,
            mux: String::new(),
            date_spec: String::new(),
            repeat_number: 0,
            repeat_days: 0,
            playback_state: BroadcastControl::Stop,
        }
    }

    /// Returns the first input MRL or an empty string, mirroring `pp_dsc[i]->ppsz_input[0]`.
    pub fn primary_input(&self) -> &str {
        self.inputs.first().map(String::as_str).unwrap_or("")
    }
}

/// Result message produced by `vlm_ExecuteCommand` (`vlm_message_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlmMessage {
    pub name: String,
    pub value: Option<String>,
}

/// Backend interface abstracting `libvlc` `vlm_t` C calls (`vlm_ExecuteCommand`,
/// `vlm_Control(VLM_GET_MEDIAS)`).
pub trait VlmBackend {
    /// Executes a single VLM command line and returns the response message or an error.
    fn execute_command(&mut self, command: &str) -> VlcResult<VlmMessage>;

    /// Queries all registered media descriptors (`VLM_GET_MEDIAS`).
    fn get_medias(&self) -> Vec<VlmMediaDescriptor>;
}

/// Escapes backslashes and double quotes for quoted VLM arguments, matching
/// `ExecuteConfigCommand` in `vlm.cpp`.
pub fn escape_vlm_quoted_arg(arg: &str) -> String {
    let mut out = String::with_capacity(arg.len());
    for ch in arg.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            _ => out.push(ch),
        }
    }
    out
}

/// Parses a quoted/unquoted VLM command line into tokens, unescaping `\\` and `\"`
/// inside double-quoted segments just as the upstream VLM parser does.
pub fn parse_vlm_command_tokens(command: &str) -> VlcResult<Vec<String>> {
    let mut tokens = Vec::new();
    let mut chars = command.chars().peekable();

    while let Some(&ch) = chars.peek() {
        if ch.is_whitespace() {
            chars.next();
            continue;
        }
        if ch == '"' {
            chars.next();
            let mut token = String::new();
            let mut closed = false;
            while let Some(c) = chars.next() {
                if c == '\\' {
                    if let Some(escaped) = chars.next() {
                        token.push(escaped);
                    } else {
                        return Err(VlcError::InvalidArg(
                            "unterminated escape sequence in VLM command".to_string(),
                        ));
                    }
                } else if c == '"' {
                    closed = true;
                    break;
                } else {
                    token.push(c);
                }
            }
            if !closed {
                return Err(VlcError::InvalidArg(
                    "unterminated quoted argument in VLM command".to_string(),
                ));
            }
            tokens.push(token);
        } else {
            let mut token = String::new();
            while let Some(&c) = chars.peek() {
                if c.is_whitespace() {
                    break;
                }
                token.push(c);
                chars.next();
            }
            tokens.push(token);
        }
    }

    Ok(tokens)
}

/// Splits `inputOptions` on `" :"` skipping empty parts and trimming each entry,
/// mirroring `inputOptions.split(" :", Qt::SkipEmptyParts)` and `options[i].trimmed()`.
pub fn split_vlm_input_options(input_options: &str) -> Vec<String> {
    input_options
        .split(" :")
        .filter(|part| !part.is_empty())
        .map(|part| part.trim().to_string())
        .collect()
}

/// Pure-Rust in-memory VLM backend implementing the VLM command set used by `vlm.cpp`.
#[derive(Debug, Default, Clone)]
pub struct InMemoryVlm {
    medias: BTreeMap<String, VlmMediaDescriptor>,
    command_log: Vec<String>,
    saved_configs: BTreeMap<String, Vec<String>>,
}

impl InMemoryVlm {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns all executed command strings in chronological order.
    pub fn command_log(&self) -> &[String] {
        &self.command_log
    }

    /// Retrieves a media descriptor by name.
    pub fn media(&self, name: &str) -> Option<&VlmMediaDescriptor> {
        self.medias.get(name)
    }

    /// Pre-registers serialized VLM config lines under `path` for `load "<path>"`.
    pub fn insert_virtual_config(&mut self, path: impl Into<String>, lines: Vec<String>) {
        self.saved_configs.insert(path.into(), lines);
    }

    /// Returns saved config lines for `path` if written via `save "<path>"`.
    pub fn virtual_config(&self, path: &str) -> Option<&[String]> {
        self.saved_configs.get(path).map(Vec::as_slice)
    }

    fn export_commands(&self) -> Vec<String> {
        let mut lines = Vec::new();
        for media in self.medias.values() {
            let kind = match media.media_type {
                VlmMediaType::Broadcast => "broadcast",
                VlmMediaType::Schedule => "schedule",
            };
            lines.push(format!("new \"{}\" {kind}", escape_vlm_quoted_arg(&media.name)));
            for input in &media.inputs {
                lines.push(format!(
                    "setup \"{}\" input \"{}\"",
                    escape_vlm_quoted_arg(&media.name),
                    escape_vlm_quoted_arg(input)
                ));
            }
            for opt in &media.options {
                lines.push(format!(
                    "setup \"{}\" option \"{}\"",
                    escape_vlm_quoted_arg(&media.name),
                    escape_vlm_quoted_arg(opt)
                ));
            }
            if !media.output.is_empty() {
                lines.push(format!(
                    "setup \"{}\" output \"{}\"",
                    escape_vlm_quoted_arg(&media.name),
                    escape_vlm_quoted_arg(&media.output)
                ));
            }
            if media.enabled {
                lines.push(format!("setup \"{}\" enabled", escape_vlm_quoted_arg(&media.name)));
            }
            if media.broadcast_loop {
                lines.push(format!("setup \"{}\" loop", escape_vlm_quoted_arg(&media.name)));
            }
            if !media.mux.is_empty() {
                lines.push(format!(
                    "setup \"{}\" mux \"{}\"",
                    escape_vlm_quoted_arg(&media.name),
                    escape_vlm_quoted_arg(&media.mux)
                ));
            }
            if !media.date_spec.is_empty() {
                lines.push(format!(
                    "setup \"{}\" date \"{}\"",
                    escape_vlm_quoted_arg(&media.name),
                    escape_vlm_quoted_arg(&media.date_spec)
                ));
            }
            if media.repeat_number > 0 {
                lines.push(format!(
                    "setup \"{}\" repeat \"{}\"",
                    escape_vlm_quoted_arg(&media.name),
                    media.repeat_number
                ));
            }
            if media.repeat_days > 0 {
                lines.push(format!(
                    "setup \"{}\" period \"{}\"",
                    escape_vlm_quoted_arg(&media.name),
                    media.repeat_days
                ));
            }
        }
        lines
    }
}

impl VlmBackend for InMemoryVlm {
    fn execute_command(&mut self, command: &str) -> VlcResult<VlmMessage> {
        self.command_log.push(command.to_string());
        let tokens = parse_vlm_command_tokens(command)?;
        let Some(verb) = tokens.first().map(String::as_str) else {
            return Ok(VlmMessage::default());
        };

        match verb {
            "new" => {
                if tokens.len() < 3 {
                    return Err(VlcError::InvalidArg("new requires name and type".to_string()));
                }
                let name = &tokens[1];
                if self.medias.contains_key(name) {
                    return Err(VlcError::Generic(format!("{name}: Name already in use")));
                }
                let media_type = match tokens[2].as_str() {
                    "broadcast" => VlmMediaType::Broadcast,
                    "schedule" => VlmMediaType::Schedule,
                    other => {
                        return Err(VlcError::InvalidArg(format!(
                            "unknown VLM media type: {other}"
                        )));
                    }
                };
                self.medias
                    .insert(name.clone(), VlmMediaDescriptor::new(name.clone(), media_type));
                Ok(VlmMessage {
                    name: "new".to_string(),
                    value: None,
                })
            }
            "del" => {
                if tokens.len() < 2 {
                    return Err(VlcError::InvalidArg("del requires name".to_string()));
                }
                self.medias
                    .remove(&tokens[1])
                    .ok_or_else(|| VlcError::NotFound(tokens[1].clone()))?;
                Ok(VlmMessage {
                    name: "del".to_string(),
                    value: None,
                })
            }
            "setup" => {
                if tokens.len() < 3 {
                    return Err(VlcError::InvalidArg(
                        "setup requires name and property".to_string(),
                    ));
                }
                let name = &tokens[1];
                let media = self
                    .medias
                    .get_mut(name)
                    .ok_or_else(|| VlcError::NotFound(format!("{name}: media unknown")))?;

                let mut idx = 2;
                while idx < tokens.len() {
                    match tokens[idx].as_str() {
                        "input" => {
                            let val = tokens.get(idx + 1).ok_or_else(|| {
                                VlcError::InvalidArg("setup input missing argument".to_string())
                            })?;
                            media.inputs.push(val.clone());
                            idx += 2;
                        }
                        "inputdel" => {
                            let val = tokens.get(idx + 1).ok_or_else(|| {
                                VlcError::InvalidArg("setup inputdel missing argument".to_string())
                            })?;
                            if val == "all" {
                                media.inputs.clear();
                            } else {
                                media.inputs.retain(|item| item != val);
                            }
                            idx += 2;
                        }
                        "option" => {
                            let val = tokens.get(idx + 1).ok_or_else(|| {
                                VlcError::InvalidArg("setup option missing argument".to_string())
                            })?;
                            media.options.push(val.clone());
                            idx += 2;
                        }
                        "output" => {
                            let val = tokens.get(idx + 1).ok_or_else(|| {
                                VlcError::InvalidArg("setup output missing argument".to_string())
                            })?;
                            media.output = val.clone();
                            idx += 2;
                        }
                        "enabled" | "enable" => {
                            media.enabled = true;
                            idx += 1;
                        }
                        "disabled" | "disable" => {
                            media.enabled = false;
                            idx += 1;
                        }
                        "loop" => {
                            media.broadcast_loop = true;
                            idx += 1;
                        }
                        "unloop" => {
                            media.broadcast_loop = false;
                            idx += 1;
                        }
                        "mux" => {
                            let val = tokens.get(idx + 1).ok_or_else(|| {
                                VlcError::InvalidArg("setup mux missing argument".to_string())
                            })?;
                            media.mux = val.clone();
                            idx += 2;
                        }
                        "date" => {
                            let val = tokens.get(idx + 1).ok_or_else(|| {
                                VlcError::InvalidArg("setup date missing argument".to_string())
                            })?;
                            media.date_spec = val.clone();
                            idx += 2;
                        }
                        "repeat" => {
                            let val = tokens.get(idx + 1).ok_or_else(|| {
                                VlcError::InvalidArg("setup repeat missing argument".to_string())
                            })?;
                            media.repeat_number = val.parse::<i32>().map_err(|e| {
                                VlcError::InvalidArg(format!("invalid repeat value: {e}"))
                            })?;
                            idx += 2;
                        }
                        "period" => {
                            let val = tokens.get(idx + 1).ok_or_else(|| {
                                VlcError::InvalidArg("setup period missing argument".to_string())
                            })?;
                            media.repeat_days = val.parse::<i32>().map_err(|e| {
                                VlcError::InvalidArg(format!("invalid period value: {e}"))
                            })?;
                            idx += 2;
                        }
                        other => {
                            return Err(VlcError::InvalidArg(format!(
                                "unknown setup property: {other}"
                            )));
                        }
                    }
                }
                Ok(VlmMessage {
                    name: "setup".to_string(),
                    value: None,
                })
            }
            "control" => {
                if tokens.len() < 3 {
                    return Err(VlcError::InvalidArg(
                        "control requires name and action".to_string(),
                    ));
                }
                let name = &tokens[1];
                let media = self
                    .medias
                    .get_mut(name)
                    .ok_or_else(|| VlcError::NotFound(format!("{name}: media unknown")))?;

                media.playback_state = match tokens[2].as_str() {
                    "play" => BroadcastControl::Play,
                    "pause" => BroadcastControl::Pause,
                    "stop" => BroadcastControl::Stop,
                    "seek" => {
                        let pos = tokens
                            .get(3)
                            .ok_or_else(|| {
                                VlcError::InvalidArg("control seek missing position".to_string())
                            })?
                            .parse::<u32>()
                            .map_err(|e| {
                                VlcError::InvalidArg(format!("invalid seek offset: {e}"))
                            })?;
                        BroadcastControl::Seek(pos)
                    }
                    other => {
                        return Err(VlcError::InvalidArg(format!(
                            "unknown control action: {other}"
                        )));
                    }
                };
                Ok(VlmMessage {
                    name: "control".to_string(),
                    value: None,
                })
            }
            "save" => {
                let path = tokens.get(1).ok_or_else(|| {
                    VlcError::InvalidArg("save requires a filename".to_string())
                })?;
                let lines = self.export_commands();
                self.saved_configs.insert(path.clone(), lines);
                Ok(VlmMessage {
                    name: "save".to_string(),
                    value: None,
                })
            }
            "load" => {
                let path = tokens.get(1).ok_or_else(|| {
                    VlcError::InvalidArg("load requires a filename".to_string())
                })?;
                let lines = self.saved_configs.get(path).cloned().ok_or_else(|| {
                    VlcError::Io(format!("Unable to open VLM configuration file: {path}"))
                })?;
                for line in lines {
                    self.execute_command(&line)?;
                }
                Ok(VlmMessage {
                    name: "load".to_string(),
                    value: None,
                })
            }
            other => Err(VlcError::Unsupported(format!(
                "unsupported VLM command: {other}"
            ))),
        }
    }

    fn get_medias(&self) -> Vec<VlmMediaDescriptor> {
        self.medias.values().cloned().collect()
    }
}

/// Rust port of `VLMWrapper` (`vlm.cpp` lines 615–828).
#[derive(Debug)]
pub struct VlmWrapper<B: VlmBackend> {
    backend: B,
}

impl<B: VlmBackend> VlmWrapper<B> {
    pub fn new(backend: B) -> Self {
        Self { backend }
    }

    pub fn backend(&self) -> &B {
        &self.backend
    }

    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Mirrors `VLMWrapper::GetMedias`.
    pub fn get_medias(&self) -> Vec<VlmMediaDescriptor> {
        self.backend.get_medias()
    }

    /// Mirrors `VLMWrapper::AddBroadcast`.
    pub fn add_broadcast(
        &mut self,
        name: &str,
        input: &str,
        input_options: &str,
        output: &str,
        enabled: bool,
        looped: bool,
    ) -> VlcResult<()> {
        let cmd = format!("new \"{name}\" broadcast");
        let _ = self.backend.execute_command(&cmd);
        self.edit_broadcast(name, input, input_options, output, enabled, looped)
    }

    /// Mirrors `VLMWrapper::EditBroadcast`.
    pub fn edit_broadcast(
        &mut self,
        name: &str,
        input: &str,
        input_options: &str,
        output: &str,
        enabled: bool,
        looped: bool,
    ) -> VlcResult<()> {
        let _ = self
            .backend
            .execute_command(&format!("setup \"{name}\" inputdel all"));

        if !input.is_empty() {
            let _ = self
                .backend
                .execute_command(&format!("setup \"{name}\" input \"{input}\""));

            for option in split_vlm_input_options(input_options) {
                let _ = self
                    .backend
                    .execute_command(&format!("setup \"{name}\" option \"{option}\""));
            }
        }

        if !output.is_empty() {
            let _ = self
                .backend
                .execute_command(&format!("setup \"{name}\" output \"{output}\""));
        }

        if enabled {
            let _ = self
                .backend
                .execute_command(&format!("setup \"{name}\" enabled"));
        }

        if looped {
            let _ = self
                .backend
                .execute_command(&format!("setup \"{name}\" loop"));
        }

        Ok(())
    }

    /// Mirrors `VLMWrapper::EnableItem`.
    ///
    /// Note: Upstream `vlm.cpp` line 694 had a missing closing quote before
    /// `" enable"` / `" disable"`. We emit well-formed `"setup \"<name>\" enable"`
    /// / `"setup \"<name>\" disable"` so VLM execution succeeds reliably.
    pub fn enable_item(&mut self, name: &str, enable: bool) -> VlcResult<()> {
        let verb = if enable { "enable" } else { "disable" };
        let cmd = format!("setup \"{name}\" {verb}");
        self.backend.execute_command(&cmd).map(|_| ())
    }

    /// Mirrors `VLMWrapper::ControlBroadcast`.
    pub fn control_broadcast(&mut self, name: &str, control: BroadcastControl) -> VlcResult<()> {
        let suffix = match control {
            BroadcastControl::Play => "play".to_string(),
            BroadcastControl::Pause => "pause".to_string(),
            BroadcastControl::Stop => "stop".to_string(),
            BroadcastControl::Seek(pos) => format!("seek {pos}"),
        };
        let cmd = format!("control \"{name}\" {suffix}");
        self.backend.execute_command(&cmd).map(|_| ())
    }

    /// Mirrors `VLMWrapper::AddSchedule`.
    #[allow(clippy::too_many_arguments)]
    pub fn add_schedule(
        &mut self,
        name: &str,
        input: &str,
        input_options: &str,
        output: &str,
        schetime: VlmTime,
        schedate: VlmDate,
        repeat_number: i32,
        repeat_days: i32,
        enabled: bool,
        mux: &str,
    ) -> VlcResult<()> {
        let cmd = format!("new \"{name}\" schedule");
        let _ = self.backend.execute_command(&cmd);
        self.edit_schedule(
            name,
            input,
            input_options,
            output,
            schetime,
            schedate,
            repeat_number,
            repeat_days,
            enabled,
            mux,
        )
    }

    /// Mirrors `VLMWrapper::EditSchedule`.
    #[allow(clippy::too_many_arguments)]
    pub fn edit_schedule(
        &mut self,
        name: &str,
        input: &str,
        input_options: &str,
        output: &str,
        schetime: VlmTime,
        schedate: VlmDate,
        repeat_number: i32,
        repeat_days: i32,
        enabled: bool,
        mux: &str,
    ) -> VlcResult<()> {
        if !input.is_empty() {
            let _ = self
                .backend
                .execute_command(&format!("setup \"{name}\" input \"{input}\""));

            for option in split_vlm_input_options(input_options) {
                let _ = self
                    .backend
                    .execute_command(&format!("setup \"{name}\" option \"{option}\""));
            }
        }

        if !output.is_empty() {
            let _ = self
                .backend
                .execute_command(&format!("setup \"{name}\" output \"{output}\""));
        }

        if enabled {
            let _ = self
                .backend
                .execute_command(&format!("setup \"{name}\" enabled"));
        }

        if !mux.is_empty() {
            let _ = self
                .backend
                .execute_command(&format!("setup \"{name}\" mux \"{mux}\""));
        }

        let date_str = VlmDateTime::new(schedate, schetime).format_vlm();
        let _ = self
            .backend
            .execute_command(&format!("setup \"{name}\" date \"{date_str}\""));

        if repeat_number > 0 {
            let _ = self
                .backend
                .execute_command(&format!("setup \"{name}\" repeat \"{repeat_number}\""));
        }

        if repeat_days > 0 {
            let _ = self
                .backend
                .execute_command(&format!("setup \"{name}\" period \"{repeat_days}\""));
        }

        Ok(())
    }

    /// Mirrors static `ExecuteConfigCommand(vlm, action, filename, error)`.
    pub fn execute_config_command(&mut self, action: &str, filename: &str) -> Result<(), String> {
        let escaped = escape_vlm_quoted_arg(filename);
        let command = format!("{action} \"{escaped}\"");
        match self.backend.execute_command(&command) {
            Ok(_) => Ok(()),
            Err(err) => Err(err.to_string()),
        }
    }

    /// Mirrors `VLMWrapper::SaveConfig`.
    pub fn save_config(&mut self, filename: &str) -> Result<(), String> {
        self.execute_config_command("save", filename)
    }

    /// Mirrors `VLMWrapper::LoadConfig`.
    pub fn load_config(&mut self, filename: &str) -> Result<(), String> {
        self.execute_config_command("load", filename)
    }
}

/// Base fields shared by `VLMAWidget` subclasses (`VLMBroadcast`, `VLMSchedule`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlmWidgetCommon {
    pub name: String,
    pub name_label: String,
    pub input: String,
    pub input_options: String,
    pub output: String,
    pub enabled: bool,
    pub checked: bool,
    pub media_type: VlmMediaType,
}

impl VlmWidgetCommon {
    pub fn new(
        name: impl Into<String>,
        input: impl Into<String>,
        input_options: impl Into<String>,
        output: impl Into<String>,
        enabled: bool,
        media_type: VlmMediaType,
    ) -> Self {
        let name = name.into();
        let name_label = match media_type {
            VlmMediaType::Broadcast => format!("Broadcast: {name}"),
            VlmMediaType::Schedule => format!("Schedule: {name}"),
        };
        Self {
            name,
            name_label,
            input: input.into(),
            input_options: input_options.into(),
            output: output.into(),
            enabled,
            checked: enabled,
            media_type,
        }
    }
}

/// State model for `VLMBroadcast`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlmBroadcastWidget {
    pub common: VlmWidgetCommon,
    pub looped: bool,
    pub playing: bool,
    pub play_icon: &'static str,
    pub loop_icon: &'static str,
}

impl VlmBroadcastWidget {
    pub fn new<B: VlmBackend>(
        vlm: &mut VlmWrapper<B>,
        name: impl Into<String>,
        input: impl Into<String>,
        input_options: impl Into<String>,
        output: impl Into<String>,
        enabled: bool,
        looped: bool,
    ) -> Self {
        let common = VlmWidgetCommon::new(
            name,
            input,
            input_options,
            output,
            enabled,
            VlmMediaType::Broadcast,
        );
        let mut widget = Self {
            common,
            looped,
            playing: true,
            play_icon: ICON_PLAY,
            loop_icon: if looped {
                ICON_REPEAT_ALL
            } else {
                ICON_REPEAT_OFF
            },
        };
        let _ = widget.update(vlm);
        widget
    }

    /// Mirrors `VLMBroadcast::update()`.
    pub fn update<B: VlmBackend>(&mut self, vlm: &mut VlmWrapper<B>) -> VlcResult<()> {
        vlm.edit_broadcast(
            &self.common.name,
            &self.common.input,
            &self.common.input_options,
            &self.common.output,
            self.common.enabled,
            self.looped,
        )?;
        self.loop_icon = if self.looped {
            ICON_REPEAT_ALL
        } else {
            ICON_REPEAT_OFF
        };
        Ok(())
    }

    /// Mirrors `VLMBroadcast::togglePlayPause()`.
    pub fn toggle_play_pause<B: VlmBackend>(&mut self, vlm: &mut VlmWrapper<B>) -> VlcResult<()> {
        if self.playing {
            vlm.control_broadcast(&self.common.name, BroadcastControl::Pause)?;
            self.play_icon = ICON_PAUSE;
        } else {
            vlm.control_broadcast(&self.common.name, BroadcastControl::Play)?;
            self.play_icon = ICON_PLAY;
        }
        self.playing = !self.playing;
        Ok(())
    }

    /// Mirrors `VLMBroadcast::toggleLoop()`.
    ///
    /// Note: Upstream `vlm.cpp` line 575 accidentally toggled `b_enabled` instead
    /// of `b_looped` inside `toggleLoop()`. Here we toggle `looped` and invoke
    /// `update()` so the repeat icon and VLM loop state stay consistent.
    pub fn toggle_loop<B: VlmBackend>(&mut self, vlm: &mut VlmWrapper<B>) -> VlcResult<()> {
        self.looped = !self.looped;
        self.update(vlm)
    }

    /// Mirrors `VLMBroadcast::stop()`.
    pub fn stop<B: VlmBackend>(&mut self, vlm: &mut VlmWrapper<B>) -> VlcResult<()> {
        vlm.control_broadcast(&self.common.name, BroadcastControl::Stop)?;
        self.play_icon = ICON_PLAY;
        self.playing = false;
        Ok(())
    }
}

/// State model for `VLMSchedule`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlmScheduleWidget {
    pub common: VlmWidgetCommon,
    pub schetime: VlmTime,
    pub schedate: VlmDate,
    pub repeat_number: i32,
    pub repeat_days: i32,
}

impl VlmScheduleWidget {
    #[allow(clippy::too_many_arguments)]
    pub fn new<B: VlmBackend>(
        vlm: &mut VlmWrapper<B>,
        name: impl Into<String>,
        input: impl Into<String>,
        input_options: impl Into<String>,
        output: impl Into<String>,
        schetime: VlmTime,
        schedate: VlmDate,
        repeat_number: i32,
        repeat_days: i32,
        enabled: bool,
    ) -> Self {
        let common = VlmWidgetCommon::new(
            name,
            input,
            input_options,
            output,
            enabled,
            VlmMediaType::Schedule,
        );
        let mut widget = Self {
            common,
            schetime,
            schedate,
            repeat_number,
            repeat_days,
        };
        let _ = widget.update(vlm);
        widget
    }

    /// Mirrors `VLMSchedule::update()`.
    pub fn update<B: VlmBackend>(&mut self, vlm: &mut VlmWrapper<B>) -> VlcResult<()> {
        vlm.edit_schedule(
            &self.common.name,
            &self.common.input,
            &self.common.input_options,
            &self.common.output,
            self.schetime,
            self.schedate,
            self.repeat_number,
            self.repeat_days,
            self.common.enabled,
            "",
        )
    }
}

/// Polymorphic container corresponding to `VLMAWidget *` entries in `VLMDialog::vlmItems`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlmWidget {
    Broadcast(VlmBroadcastWidget),
    Schedule(VlmScheduleWidget),
}

impl VlmWidget {
    pub fn common(&self) -> &VlmWidgetCommon {
        match self {
            Self::Broadcast(b) => &b.common,
            Self::Schedule(s) => &s.common,
        }
    }

    pub fn common_mut(&mut self) -> &mut VlmWidgetCommon {
        match self {
            Self::Broadcast(b) => &mut b.common,
            Self::Schedule(s) => &mut s.common,
        }
    }

    pub fn update<B: VlmBackend>(&mut self, vlm: &mut VlmWrapper<B>) -> VlcResult<()> {
        match self {
            Self::Broadcast(b) => b.update(vlm),
            Self::Schedule(s) => s.update(vlm),
        }
    }

    /// Mirrors `VLMAWidget::toggleEnabled(bool)`.
    pub fn toggle_enabled<B: VlmBackend>(
        &mut self,
        vlm: &mut VlmWrapper<B>,
        enable: bool,
    ) -> VlcResult<()> {
        let common = self.common_mut();
        common.enabled = enable;
        common.checked = enable;
        vlm.enable_item(&common.name, enable)
    }
}

/// Warning payload captured by `VLMDialog::showConfigWarning`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlmConfigWarning {
    pub title: String,
    pub text: String,
    pub informative_text: String,
}

/// Pure-Rust state machine porting `VLMDialog` (`vlm.cpp` lines 51–448, 830–834).
#[derive(Debug)]
pub struct VlmDialog<B: VlmBackend> {
    pub vlm: Option<VlmWrapper<B>>,
    pub input_options: String,
    pub vlm_items: Vec<VlmWidget>,
    pub list_items: Vec<String>,
    pub current_row: Option<usize>,
    pub current_index: Option<usize>,

    // Form fields corresponding to Ui::Vlm widgets
    pub name_text: String,
    pub input_text: String,
    pub output_text: String,
    pub media_type: VlmMediaType,
    pub enable_checked: bool,
    pub loop_bcast_checked: bool,
    pub sche_time: VlmTime,
    pub sche_date: VlmDate,
    pub repeat_time: VlmTime,
    pub sche_repeat_number: i32,
    pub repeat_days: i32,

    // Widget visibility & read-only state
    pub name_read_only: bool,
    pub save_button_visible: bool,
    pub add_button_visible: bool,
    pub sched_box_visible: bool,
    pub loop_bcast_visible: bool,
    pub visible: bool,
    pub window_size: (u32, u32),
    pub last_warning: Option<VlmConfigWarning>,
}

impl<B: VlmBackend> VlmDialog<B> {
    /// Mirrors `VLMDialog::VLMDialog`.
    pub fn new(backend: Option<B>) -> Self {
        let vlm = backend.map(VlmWrapper::new);
        let mut dialog = Self {
            vlm,
            input_options: String::new(),
            vlm_items: Vec::new(),
            list_items: Vec::new(),
            current_row: None,
            current_index: None,
            name_text: String::new(),
            input_text: String::new(),
            output_text: String::new(),
            media_type: VlmMediaType::Broadcast,
            enable_checked: true,
            loop_bcast_checked: false,
            sche_time: VlmTime::default(),
            sche_date: VlmDate::default(),
            repeat_time: VlmTime::default(),
            sche_repeat_number: 0,
            repeat_days: 0,
            name_read_only: false,
            save_button_visible: false,
            add_button_visible: true,
            sched_box_visible: false,
            loop_bcast_visible: true,
            visible: false,
            window_size: (VLM_DEFAULT_WIDTH, VLM_DEFAULT_HEIGHT),
            last_warning: None,
        };
        dialog.show_schedule_widget(VlmMediaType::Broadcast);
        dialog
    }

    /// Mirrors `VLMDialog::showScheduleWidget(int)`.
    pub fn show_schedule_widget(&mut self, media_type: VlmMediaType) {
        self.media_type = media_type;
        self.sched_box_visible = media_type == VlmMediaType::Schedule;
        self.loop_bcast_visible = media_type == VlmMediaType::Broadcast;
    }

    /// Mirrors `VLMDialog::selectVLMItem(int)`.
    pub fn select_vlm_item(&mut self, index: Option<usize>) {
        if let Some(i) = index {
            if i < self.vlm_items.len() {
                self.current_row = Some(i);
            }
        }
    }

    /// Mirrors `VLMDialog::isNameGenuine(const QString&)`.
    pub fn is_name_genuine(&self, name: &str) -> bool {
        !self.vlm_items.iter().any(|item| item.common().name == name)
    }

    /// Mirrors `VLMDialog::addVLMItem()`.
    pub fn add_vlm_item(&mut self) -> VlcResult<()> {
        let name = self.name_text.clone();
        if name.is_empty() || !self.is_name_genuine(&name) {
            return Err(VlcError::InvalidArg(
                "VLM Name is empty or already exists".to_string(),
            ));
        }

        let vlm = self
            .vlm
            .as_mut()
            .ok_or(VlcError::NoObj)?;

        let input_text = self.input_text.clone();
        let input_options = self.input_options.clone();
        let output_text = self.output_text.replace(":sout=", "");
        let enabled = self.enable_checked;
        let looped = self.loop_bcast_checked;
        let sche_time = self.sche_time;
        let sche_date = self.sche_date;
        let repeat_num = self.sche_repeat_number;
        let repeat_days = self.repeat_days;

        let widget = match self.media_type {
            VlmMediaType::Broadcast => {
                let w = VlmBroadcastWidget::new(
                    vlm,
                    name.clone(),
                    input_text.clone(),
                    input_options.clone(),
                    output_text.clone(),
                    enabled,
                    looped,
                );
                vlm.add_broadcast(
                    &name,
                    &input_text,
                    &input_options,
                    &output_text,
                    enabled,
                    looped,
                )?;
                VlmWidget::Broadcast(w)
            }
            VlmMediaType::Schedule => {
                let w = VlmScheduleWidget::new(
                    vlm,
                    name.clone(),
                    input_text.clone(),
                    input_options.clone(),
                    output_text.clone(),
                    sche_time,
                    sche_date,
                    repeat_num,
                    repeat_days,
                    enabled,
                );
                vlm.add_schedule(
                    &name,
                    &input_text,
                    &input_options,
                    &output_text,
                    sche_time,
                    sche_date,
                    repeat_num,
                    repeat_days,
                    enabled,
                    "",
                )?;
                VlmWidget::Schedule(w)
            }
        };

        let previous_count = self.vlm_items.len();
        self.list_items
            .push(format!("{} : {}", self.media_type.short_name(), name));
        self.current_row = previous_count.checked_sub(1);
        self.vlm_items.push(widget);
        self.clear_widgets();
        Ok(())
    }

    /// Mirrors `VLMDialog::showConfigWarning`.
    pub fn show_config_warning(&mut self, text: impl Into<String>, error: impl Into<String>) {
        self.last_warning = Some(VlmConfigWarning {
            title: "VLM Configuration".to_string(),
            text: text.into(),
            informative_text: error.into(),
        });
    }

    /// Mirrors `VLMDialog::exportVLMConf()`.
    pub fn export_vlm_conf(&mut self, filename: &str) -> bool {
        if filename.is_empty() {
            return false;
        }
        let Some(vlm) = self.vlm.as_mut() else {
            return false;
        };
        match vlm.save_config(filename) {
            Ok(()) => true,
            Err(err) => {
                self.show_config_warning(
                    format!("Could not save the VLM configuration to {filename}."),
                    err,
                );
                false
            }
        }
    }

    /// Mirrors `VLMDialog::mediasPopulator()`.
    pub fn medias_populator(&mut self) {
        self.list_items.clear();
        self.vlm_items.clear();
        self.clear_widgets();

        let medias = match self.vlm.as_ref() {
            Some(vlm) => vlm.get_medias(),
            None => return,
        };

        let input_options = self.input_options.clone();
        if let Some(vlm) = self.vlm.as_mut() {
            for desc in medias {
                let vlm_item_count = self.vlm_items.len();
                let media_name = desc.name.clone();
                let input_text = desc.primary_input().to_string();
                let output_text = desc.output.clone();
                let widget = VlmWidget::Broadcast(VlmBroadcastWidget::new(
                    vlm,
                    media_name.clone(),
                    input_text,
                    input_options.clone(),
                    output_text,
                    desc.enabled,
                    desc.broadcast_loop,
                ));
                self.list_items
                    .push(format!("{} : {}", VlmMediaType::Broadcast.short_name(), media_name));
                self.current_row = vlm_item_count.checked_sub(1);
                self.vlm_items.push(widget);
            }
        }
    }

    /// Mirrors `VLMDialog::importVLMConf()`.
    pub fn import_vlm_conf(&mut self, filename: &str) -> bool {
        if filename.is_empty() {
            return false;
        }
        let result = match self.vlm.as_mut() {
            Some(vlm) => vlm.load_config(filename),
            None => return false,
        };
        match result {
            Ok(()) => {
                self.medias_populator();
                true
            }
            Err(err) => {
                self.show_config_warning(
                    format!("Could not load the VLM configuration from {filename}."),
                    err,
                );
                false
            }
        }
    }

    /// Mirrors `VLMDialog::clearWidgets()`.
    pub fn clear_widgets(&mut self) {
        self.name_text.clear();
        self.input_text.clear();
        self.input_options.clear();
        self.output_text.clear();
        self.enable_checked = true;
        self.name_read_only = false;
        self.loop_bcast_checked = false;
        self.save_button_visible = false;
        self.add_button_visible = true;
    }

    /// Mirrors `VLMDialog::selectInput()` output handling from `OpenDialog`.
    pub fn apply_selected_input(&mut self, mrl: impl Into<String>, options: impl Into<String>) {
        self.input_text = mrl.into();
        self.input_options = options.into();
    }

    /// Mirrors `VLMDialog::selectOutput()` chain truncation (`chain.left(chain.indexOf(" "))`).
    pub fn apply_selected_output(&mut self, chain: &str) {
        let prefix = match chain.find(' ') {
            Some(idx) => &chain[..idx],
            None => chain,
        };
        self.output_text = prefix.to_string();
    }

    /// Mirrors `VLMDialog::removeVLMItem(VLMAWidget *)`.
    pub fn remove_vlm_item(&mut self, index: usize) -> bool {
        if index >= self.vlm_items.len() {
            return false;
        }
        self.list_items.remove(index);
        self.vlm_items.remove(index);
        if self.current_index == Some(index) {
            self.current_index = None;
        } else if let Some(cur) = self.current_index {
            if cur > index {
                self.current_index = Some(cur - 1);
            }
        }
        true
    }

    /// Mirrors `VLMDialog::startModifyVLMItem(VLMAWidget *)`.
    pub fn start_modify_vlm_item(&mut self, index: usize) -> bool {
        if index >= self.vlm_items.len() {
            return false;
        }
        self.current_index = Some(index);
        self.current_row = Some(index);

        let item = &self.vlm_items[index];
        let common = item.common();
        self.name_text = common.name.clone();
        self.input_text = common.input.clone();
        self.output_text = common.output.clone();
        self.enable_checked = common.enabled;

        match item {
            VlmWidget::Broadcast(b) => {
                self.loop_bcast_checked = b.looped;
            }
            VlmWidget::Schedule(s) => {
                self.sche_time = s.schetime;
                self.sche_date = s.schedate;
            }
        }

        self.name_read_only = true;
        self.add_button_visible = false;
        self.save_button_visible = true;
        true
    }

    /// Mirrors `VLMDialog::saveModifications()`.
    pub fn save_modifications(&mut self) -> VlcResult<()> {
        let Some(index) = self.current_index else {
            self.clear_widgets();
            return Ok(());
        };
        let Some(vlm) = self.vlm.as_mut() else {
            return Err(VlcError::NoObj);
        };
        if let Some(item) = self.vlm_items.get_mut(index) {
            let input_text = self.input_text.clone();
            let output_text = self.output_text.replace(":sout=", "");
            let checked = self.enable_checked;
            {
                let common = item.common_mut();
                common.input = input_text;
                common.output = output_text;
                common.checked = checked;
                common.enabled = checked;
            }
            match item {
                VlmWidget::Broadcast(b) => {
                    b.looped = self.loop_bcast_checked;
                }
                VlmWidget::Schedule(s) => {
                    s.schetime = self.sche_time;
                    s.schedate = self.sche_date;
                    s.repeat_number = self.sche_repeat_number;
                    s.repeat_days = self.repeat_days;
                }
            }
            item.update(vlm)?;
        }
        self.clear_widgets();
        Ok(())
    }

    /// Mirrors `VLMDialog::toggleVisible()`.
    pub fn toggle_visible(&mut self) {
        self.medias_populator();
        self.visible = !self.visible;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_path_escaping_and_roundtrip_import_export() {
        let mut dialog = VlmDialog::new(Some(InMemoryVlm::new()));
        dialog.name_text = "cam1".to_string();
        dialog.input_text = "rtsp://example/stream".to_string();
        dialog.input_options = " :network-caching=300 :rtsp-tcp".to_string();
        dialog.output_text = ":sout=#std{access=http,mux=ts,dst=:8080}".to_string();
        dialog.loop_bcast_checked = true;
        dialog.add_vlm_item().expect("broadcast should be added");

        assert_eq!(dialog.vlm_items.len(), 1);
        assert_eq!(dialog.list_items, vec!["Bcast : cam1".to_string()]);
        assert!(!dialog.is_name_genuine("cam1"));

        let filename = r#"C:\VLM\"prod"\config.vlm"#;
        assert_eq!(
            escape_vlm_quoted_arg(filename),
            r#"C:\\VLM\\\"prod\"\\config.vlm"#
        );
        assert!(dialog.export_vlm_conf(filename));

        // Reset dialog with a fresh backend seeded with the exported config.
        let exported = dialog
            .vlm
            .as_ref()
            .unwrap()
            .backend()
            .virtual_config(filename)
            .unwrap()
            .to_vec();
        let mut backend2 = InMemoryVlm::new();
        backend2.insert_virtual_config(filename, exported);

        let mut dialog2 = VlmDialog::new(Some(backend2));
        assert!(dialog2.import_vlm_conf(filename));
        assert_eq!(dialog2.vlm_items.len(), 1);
        let item = dialog2.vlm_items[0].common();
        assert_eq!(item.name, "cam1");
        assert_eq!(item.input, "rtsp://example/stream");
        assert_eq!(item.output, "#std{access=http,mux=ts,dst=:8080}");
        assert!(item.enabled);
    }

    #[test]
    fn schedule_creation_modification_and_command_formatting() {
        let mut dialog = VlmDialog::new(Some(InMemoryVlm::new()));
        dialog.show_schedule_widget(VlmMediaType::Schedule);
        assert!(dialog.sched_box_visible);
        assert!(!dialog.loop_bcast_visible);

        dialog.name_text = "nightly".to_string();
        dialog.input_text = "file:///media/promo.mp4".to_string();
        dialog.sche_date = VlmDate::new(2026, 12, 30);
        dialog.sche_time = VlmTime::new(23, 45, 0);
        dialog.sche_repeat_number = 5;
        dialog.repeat_days = 2;
        dialog.add_vlm_item().expect("schedule should be added");

        assert_eq!(dialog.list_items, vec!["Sched : nightly".to_string()]);
        assert!(dialog.start_modify_vlm_item(0));
        assert!(dialog.name_read_only);
        assert!(!dialog.add_button_visible);
        assert!(dialog.save_button_visible);

        dialog.sche_repeat_number = 10;
        dialog.save_modifications().expect("modifications should save");
        assert!(!dialog.name_read_only);
        assert!(dialog.add_button_visible);

        let desc = dialog
            .vlm
            .as_ref()
            .unwrap()
            .backend()
            .media("nightly")
            .unwrap();
        assert_eq!(desc.media_type, VlmMediaType::Schedule);
        assert_eq!(desc.date_spec, "2026/12/30-23:45:00");
        assert_eq!(desc.repeat_number, 10);
        assert_eq!(desc.repeat_days, 2);
    }

    #[test]
    fn broadcast_controls_and_output_selection_edge_cases() {
        let mut dialog = VlmDialog::new(Some(InMemoryVlm::new()));
        dialog.apply_selected_input("udp://@:1234", " :udp-caching=200 :clock-jitter=0");
        dialog.apply_selected_output("#transcode{vcodec=h264} :sout-keep");
        assert_eq!(dialog.output_text, "#transcode{vcodec=h264}");

        dialog.apply_selected_output("#std{access=file,dst=out.ts}");
        assert_eq!(dialog.output_text, "#std{access=file,dst=out.ts}");

        dialog.name_text = "live".to_string();
        dialog.add_vlm_item().unwrap();

        let vlm = dialog.vlm.as_mut().unwrap();
        if let VlmWidget::Broadcast(ref mut b) = dialog.vlm_items[0] {
            b.toggle_play_pause(vlm).unwrap();
            assert!(!b.playing);
            assert_eq!(b.play_icon, ICON_PAUSE);

            b.toggle_play_pause(vlm).unwrap();
            assert!(b.playing);
            assert_eq!(b.play_icon, ICON_PLAY);

            b.toggle_loop(vlm).unwrap();
            assert!(b.looped);
            assert_eq!(b.loop_icon, ICON_REPEAT_ALL);

            b.stop(vlm).unwrap();
            assert!(!b.playing);
            assert_eq!(b.play_icon, ICON_PLAY);
        } else {
            panic!("expected broadcast widget");
        }

        assert!(dialog.remove_vlm_item(0));
        assert!(dialog.vlm_items.is_empty());
        assert!(dialog.list_items.is_empty());
    }

    #[test]
    fn duplicate_or_empty_name_and_missing_config_error_handling() {
        let mut dialog = VlmDialog::new(Some(InMemoryVlm::new()));
        assert!(dialog.add_vlm_item().is_err());

        dialog.name_text = "dup".to_string();
        dialog.add_vlm_item().unwrap();
        dialog.name_text = "dup".to_string();
        assert!(dialog.add_vlm_item().is_err());

        assert!(!dialog.import_vlm_conf("/nonexistent/path.vlm"));
        let warning = dialog.last_warning.as_ref().expect("warning should be set");
        assert_eq!(warning.title, "VLM Configuration");
        assert!(warning.text.contains("/nonexistent/path.vlm"));
    }
}
