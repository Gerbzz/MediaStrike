//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/vlm/vlm.hpp`.
//!
//! Preserves upstream `videolan/vlc` GPL-2.0-or-later / LGPL-2.1-or-later provenance
//! (originally authored by Jean-François Massol and Jean-Baptiste Kempf,
//! Copyright (C) 2006 the VideoLAN team).

use std::fs;

use crate::prelude::*;

/// Header guard constant mirroring `#define QVLC_VLM_DIALOG_H_ 1`.
pub const QVLC_VLM_DIALOG_H_: i32 = 1;

/// Settings persistence key used for saving/restoring VLM dialog geometry.
pub const VLM_GEOMETRY_SETTINGS_KEY: &str = "VLM/geometry";

/// Default VLM dialog width in logical pixels (`resize(QSize(700, 500))`).
pub const VLM_DIALOG_DEFAULT_WIDTH: u32 = 700;

/// Default VLM dialog height in logical pixels (`resize(QSize(700, 500))`).
pub const VLM_DIALOG_DEFAULT_HEIGHT: u32 = 500;

/// Upstream C++ enum constant `QVLM_Broadcast`.
pub const QVLM_BROADCAST: i32 = 0;

/// Upstream C++ enum constant `QVLM_Schedule`.
pub const QVLM_SCHEDULE: i32 = 1;

/// Upstream C++ enum constant `ControlBroadcastPlay`.
pub const CONTROL_BROADCAST_PLAY: i32 = 0;

/// Upstream C++ enum constant `ControlBroadcastPause`.
pub const CONTROL_BROADCAST_PAUSE: i32 = 1;

/// Upstream C++ enum constant `ControlBroadcastStop`.
pub const CONTROL_BROADCAST_STOP: i32 = 2;

/// Upstream C++ enum constant `ControlBroadcastSeek`.
pub const CONTROL_BROADCAST_SEEK: i32 = 3;

/// Media item category matching the anonymous `QVLM_*` enum in `vlm.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlmMediaType {
    #[default]
    Broadcast = QVLM_BROADCAST,
    Schedule = QVLM_SCHEDULE,
}

impl VlmMediaType {
    /// Converts a raw integer discriminant (`QVLM_Broadcast` / `QVLM_Schedule`).
    pub fn from_raw(raw: i32) -> VlcResult<Self> {
        match raw {
            QVLM_BROADCAST => Ok(Self::Broadcast),
            QVLM_SCHEDULE => Ok(Self::Schedule),
            _ => Err(VlcError::InvalidArg(format!("unknown VLM media type: {raw}"))),
        }
    }

    /// Returns the short prefix label used in `ui.vlmListItem` (`"Bcast"` or `"Sched"`).
    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Broadcast => "Bcast",
            Self::Schedule => "Sched",
        }
    }
}

/// Broadcast control action matching `ControlBroadcast*` in `vlm.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum BroadcastControl {
    Play = CONTROL_BROADCAST_PLAY,
    Pause = CONTROL_BROADCAST_PAUSE,
    Stop = CONTROL_BROADCAST_STOP,
    Seek = CONTROL_BROADCAST_SEEK,
}

impl BroadcastControl {
    /// Converts a raw integer discriminant (`ControlBroadcast*`).
    pub fn from_raw(raw: i32) -> VlcResult<Self> {
        match raw {
            CONTROL_BROADCAST_PLAY => Ok(Self::Play),
            CONTROL_BROADCAST_PAUSE => Ok(Self::Pause),
            CONTROL_BROADCAST_STOP => Ok(Self::Stop),
            CONTROL_BROADCAST_SEEK => Ok(Self::Seek),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown broadcast control code: {raw}"
            ))),
        }
    }
}

/// Pure-Rust representation of `QDateTime` values used by [`VLMSchedule`] and [`VLMDialog`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct QDateTime {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl Default for QDateTime {
    fn default() -> Self {
        Self {
            year: 2000,
            month: 1,
            day: 1,
            hour: 0,
            minute: 0,
            second: 0,
        }
    }
}

impl QDateTime {
    /// Constructs a validated `QDateTime`.
    pub fn new(year: i32, month: u8, day: u8, hour: u8, minute: u8, second: u8) -> VlcResult<Self> {
        if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
            return Err(VlcError::InvalidArg(format!(
                "invalid calendar date: {year:04}-{month:02}-{day:02}"
            )));
        }
        if hour > 23 || minute > 59 || second > 59 {
            return Err(VlcError::InvalidArg(format!(
                "invalid time-of-day: {hour:02}:{minute:02}:{second:02}"
            )));
        }
        Ok(Self {
            year,
            month,
            day,
            hour,
            minute,
            second,
        })
    }

    /// Formats the calendar date portion as `"yyyy/MM/dd"`.
    pub fn format_date(&self) -> String {
        format!("{:04}/{:02}/{:02}", self.year, self.month, self.day)
    }

    /// Formats the time-of-day portion as `"hh:mm:ss"`.
    pub fn format_time(&self) -> String {
        format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
    }

    /// Formats combined VLM schedule date string `"yyyy/MM/dd-hh:mm:ss"`.
    pub fn format_vlm_datetime(date: &Self, time: &Self) -> String {
        format!("{}-{}", date.format_date(), time.format_time())
    }

    /// Parses `"yyyy/MM/dd-hh:mm:ss"` into `(date, time)`.
    pub fn parse_vlm_datetime(raw: &str) -> VlcResult<(Self, Self)> {
        let (date_str, time_str) = raw.split_once('-').ok_or_else(|| {
            VlcError::InvalidArg(format!("expected yyyy/MM/dd-hh:mm:ss, got {raw:?}"))
        })?;

        let mut d_parts = date_str.split('/');
        let year = d_parts
            .next()
            .and_then(|s| s.parse::<i32>().ok())
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid year in {raw:?}")))?;
        let month = d_parts
            .next()
            .and_then(|s| s.parse::<u8>().ok())
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid month in {raw:?}")))?;
        let day = d_parts
            .next()
            .and_then(|s| s.parse::<u8>().ok())
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid day in {raw:?}")))?;
        if d_parts.next().is_some() {
            return Err(VlcError::InvalidArg(format!("trailing date field in {raw:?}")));
        }

        let mut t_parts = time_str.split(':');
        let hour = t_parts
            .next()
            .and_then(|s| s.parse::<u8>().ok())
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid hour in {raw:?}")))?;
        let minute = t_parts
            .next()
            .and_then(|s| s.parse::<u8>().ok())
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid minute in {raw:?}")))?;
        let second = t_parts
            .next()
            .and_then(|s| s.parse::<u8>().ok())
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid second in {raw:?}")))?;
        if t_parts.next().is_some() {
            return Err(VlcError::InvalidArg(format!("trailing time field in {raw:?}")));
        }

        let date = Self::new(year, month, day, 0, 0, 0)?;
        let time = Self::new(2000, 1, 1, hour, minute, second)?;
        Ok((date, time))
    }
}

/// Qt interface context handle mirroring `qt_intf_t` parameters passed to `VLMDialog`.
#[derive(Debug, Clone, PartialEq)]
pub struct QtIntf {
    pub opacity: f32,
    pub vlm_enabled: bool,
}

impl Default for QtIntf {
    fn default() -> Self {
        Self {
            opacity: 1.0,
            vlm_enabled: true,
        }
    }
}

/// Base dialog frame mirroring `QVLCFrame` (`widgets/native/qvlcframe.hpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct QVlcFrame {
    pub title: String,
    pub opacity: f32,
    pub width: u32,
    pub height: u32,
    pub visible: bool,
    pub geometry_saved: bool,
}

impl Default for QVlcFrame {
    fn default() -> Self {
        Self {
            title: "VLM configurator".to_string(),
            opacity: 1.0,
            width: VLM_DIALOG_DEFAULT_WIDTH,
            height: VLM_DIALOG_DEFAULT_HEIGHT,
            visible: false,
            geometry_saved: false,
        }
    }
}

impl QVlcFrame {
    /// Toggles visibility of the frame (`QVLCFrame::toggleVisible`).
    pub fn toggle_visible(&mut self) {
        self.visible = !self.visible;
    }

    /// Closes/hides the frame (`QWidget::close`).
    pub fn close(&mut self) {
        self.visible = false;
    }

    /// Resizes the dialog (`QWidget::resize`).
    pub fn resize(&mut self, width: u32, height: u32) {
        self.width = width;
        self.height = height;
    }
}

/// Broadcast playback state tracked by [`VlmCore`] for `VLMWrapper::ControlBroadcast`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlmPlaybackState {
    #[default]
    Stopped,
    Playing,
    Paused,
}

/// Schedule-specific metadata stored on a VLM media entry.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlmScheduleConfig {
    pub date: QDateTime,
    pub time: QDateTime,
    pub repeat_count: i32,
    pub repeat_period_days: i32,
    pub mux: String,
}

impl Default for VlmScheduleConfig {
    fn default() -> Self {
        Self {
            date: QDateTime::default(),
            time: QDateTime::default(),
            repeat_count: 0,
            repeat_period_days: 0,
            mux: String::new(),
        }
    }
}

/// Media category metadata stored in [`VlmMedia`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlmMediaKind {
    Broadcast { b_loop: bool },
    Schedule(VlmScheduleConfig),
}

impl Default for VlmMediaKind {
    fn default() -> Self {
        Self::Broadcast { b_loop: false }
    }
}

/// Pure-Rust representation of `vlm_media_t` (`include/vlc_vlm.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlmMedia {
    pub id: i64,
    pub b_enabled: bool,
    pub name: String,
    pub inputs: Vec<String>,
    pub options: Vec<String>,
    pub output: String,
    pub kind: VlmMediaKind,
    pub playback_state: VlmPlaybackState,
    pub seek_percent: u32,
    pub position_tick: VlcTick,
}

impl VlmMedia {
    /// Returns the media category (`QVLM_Broadcast` or `QVLM_Schedule`).
    pub const fn media_type(&self) -> VlmMediaType {
        match self.kind {
            VlmMediaKind::Broadcast { .. } => VlmMediaType::Broadcast,
            VlmMediaKind::Schedule(_) => VlmMediaType::Schedule,
        }
    }

    /// Returns `true` when this is a looping broadcast.
    pub const fn is_loop(&self) -> bool {
        matches!(self.kind, VlmMediaKind::Broadcast { b_loop: true })
    }
}

/// Escapes backslashes and double quotes for VLM quoted arguments.
pub fn escape_vlm_quoted_arg(raw: &str) -> String {
    let mut escaped = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            other => escaped.push(other),
        }
    }
    escaped
}

/// Tokenizes a single VLM command line, unescaping `\\` and `\"` inside double quotes.
pub fn tokenize_vlm_command(line: &str) -> VlcResult<Vec<String>> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut token_started = false;
    let mut chars = line.chars().peekable();

    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '\\' {
                match chars.next() {
                    Some('\\') => current.push('\\'),
                    Some('"') => current.push('"'),
                    Some(other) => {
                        current.push('\\');
                        current.push(other);
                    }
                    None => {
                        return Err(VlcError::InvalidArg(
                            "dangling escape inside VLM quoted argument".to_string(),
                        ));
                    }
                }
            } else if ch == '"' {
                in_quotes = false;
            } else {
                current.push(ch);
            }
        } else if ch == '"' {
            in_quotes = true;
            token_started = true;
        } else if ch.is_whitespace() {
            if token_started {
                tokens.push(std::mem::take(&mut current));
                token_started = false;
            }
        } else if ch == '#' && !token_started {
            break;
        } else {
            current.push(ch);
            token_started = true;
        }
    }

    if in_quotes {
        return Err(VlcError::InvalidArg(
            "unterminated quoted argument in VLM command".to_string(),
        ));
    }
    if token_started {
        tokens.push(current);
    }

    Ok(tokens)
}

/// Pure-Rust VLM core engine mirroring `vlm_t` used by [`VLMWrapper`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlmCore {
    next_id: i64,
    medias: Vec<VlmMedia>,
    command_history: Vec<String>,
}

impl Default for VlmCore {
    fn default() -> Self {
        Self::new()
    }
}

impl VlmCore {
    /// Creates an empty VLM core instance (`vlm_New`).
    pub fn new() -> Self {
        Self {
            next_id: 1,
            medias: Vec::new(),
            command_history: Vec::new(),
        }
    }

    /// Returns all registered VLM medias (`VLM_GET_MEDIAS`).
    pub fn medias(&self) -> &[VlmMedia] {
        &self.medias
    }

    /// Returns the executed VLM command log (for verification and inspection).
    pub fn command_history(&self) -> &[String] {
        &self.command_history
    }

    /// Finds a media entry by name.
    pub fn find_media(&self, name: &str) -> Option<&VlmMedia> {
        self.medias.iter().find(|m| m.name == name)
    }

    fn find_media_mut(&mut self, name: &str) -> VlcResult<&mut VlmMedia> {
        self.medias
            .iter_mut()
            .find(|m| m.name == name)
            .ok_or_else(|| VlcError::NotFound(format!("VLM media {name:?} not found")))
    }

    /// Executes a single VLM text command (`vlm_ExecuteCommand`).
    pub fn execute_command(&mut self, command: &str) -> VlcResult<()> {
        let tokens = tokenize_vlm_command(command)?;
        if tokens.is_empty() {
            return Ok(());
        }
        self.command_history.push(command.to_string());

        match tokens[0].as_str() {
            "new" => self.exec_new(&tokens[1..]),
            "setup" => self.exec_setup(&tokens[1..]),
            "control" => self.exec_control(&tokens[1..]),
            "del" => self.exec_del(&tokens[1..]),
            "save" => {
                let path = tokens.get(1).ok_or_else(|| {
                    VlcError::InvalidArg("missing filename for VLM save".to_string())
                })?;
                let script = self.export_script();
                fs::write(path, script).map_err(|e| VlcError::Io(e.to_string()))
            }
            "load" => {
                let path = tokens.get(1).ok_or_else(|| {
                    VlcError::InvalidArg("missing filename for VLM load".to_string())
                })?;
                let script = fs::read_to_string(path).map_err(|e| VlcError::Io(e.to_string()))?;
                self.import_script(&script)?;
                Ok(())
            }
            other => Err(VlcError::Unsupported(format!(
                "unsupported VLM command: {other}"
            ))),
        }
    }

    fn exec_new(&mut self, args: &[String]) -> VlcResult<()> {
        if args.len() < 2 {
            return Err(VlcError::InvalidArg(
                "VLM `new` requires <name> <broadcast|schedule>".to_string(),
            ));
        }
        let name = &args[0];
        if name.is_empty() {
            return Err(VlcError::InvalidArg("VLM media name cannot be empty".to_string()));
        }
        if self.medias.iter().any(|m| m.name == *name) {
            return Err(VlcError::InvalidArg(format!(
                "VLM media {name:?} already exists"
            )));
        }

        let kind = match args[1].as_str() {
            "broadcast" => VlmMediaKind::Broadcast { b_loop: false },
            "schedule" => VlmMediaKind::Schedule(VlmScheduleConfig::default()),
            other => {
                return Err(VlcError::InvalidArg(format!(
                    "unknown VLM media kind: {other}"
                )));
            }
        };

        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        self.medias.push(VlmMedia {
            id,
            b_enabled: false,
            name: name.clone(),
            inputs: Vec::new(),
            options: Vec::new(),
            output: String::new(),
            kind,
            playback_state: VlmPlaybackState::Stopped,
            seek_percent: 0,
            position_tick: VLC_TICK_INVALID,
        });
        Ok(())
    }

    fn exec_setup(&mut self, args: &[String]) -> VlcResult<()> {
        if args.len() < 2 {
            return Err(VlcError::InvalidArg(
                "VLM `setup` requires <name> <property> ...".to_string(),
            ));
        }
        let media = self.find_media_mut(&args[0])?;
        match args[1].as_str() {
            "inputdel" => {
                let target = args.get(2).map(String::as_str).unwrap_or("all");
                if target == "all" {
                    media.inputs.clear();
                } else {
                    media.inputs.retain(|i| i != target);
                }
            }
            "input" => {
                let input = args.get(2).ok_or_else(|| {
                    VlcError::InvalidArg("missing input MRL for VLM setup".to_string())
                })?;
                media.inputs.push(input.clone());
            }
            "option" => {
                let opt = args.get(2).ok_or_else(|| {
                    VlcError::InvalidArg("missing option string for VLM setup".to_string())
                })?;
                media.options.push(opt.clone());
            }
            "output" => {
                let output = args.get(2).ok_or_else(|| {
                    VlcError::InvalidArg("missing output string for VLM setup".to_string())
                })?;
                media.output = output.clone();
            }
            "enabled" | "enable" => media.b_enabled = true,
            "disabled" | "disable" => media.b_enabled = false,
            "loop" => {
                if let VlmMediaKind::Broadcast { b_loop } = &mut media.kind {
                    *b_loop = true;
                } else {
                    return Err(VlcError::InvalidArg(
                        "`loop` is only valid for broadcast media".to_string(),
                    ));
                }
            }
            "unloop" => {
                if let VlmMediaKind::Broadcast { b_loop } = &mut media.kind {
                    *b_loop = false;
                } else {
                    return Err(VlcError::InvalidArg(
                        "`unloop` is only valid for broadcast media".to_string(),
                    ));
                }
            }
            "mux" => {
                let mux = args.get(2).ok_or_else(|| {
                    VlcError::InvalidArg("missing mux string for VLM setup".to_string())
                })?;
                if let VlmMediaKind::Schedule(sched) = &mut media.kind {
                    sched.mux = mux.clone();
                } else {
                    return Err(VlcError::InvalidArg(
                        "`mux` is only valid for schedule media".to_string(),
                    ));
                }
            }
            "date" => {
                let raw = args.get(2).ok_or_else(|| {
                    VlcError::InvalidArg("missing date string for VLM setup".to_string())
                })?;
                let (date, time) = QDateTime::parse_vlm_datetime(raw)?;
                if let VlmMediaKind::Schedule(sched) = &mut media.kind {
                    sched.date = date;
                    sched.time = time;
                } else {
                    return Err(VlcError::InvalidArg(
                        "`date` is only valid for schedule media".to_string(),
                    ));
                }
            }
            "repeat" => {
                let raw = args.get(2).ok_or_else(|| {
                    VlcError::InvalidArg("missing repeat count for VLM setup".to_string())
                })?;
                let repeat = raw.parse::<i32>().map_err(|_| {
                    VlcError::InvalidArg(format!("invalid repeat count: {raw:?}"))
                })?;
                if let VlmMediaKind::Schedule(sched) = &mut media.kind {
                    sched.repeat_count = repeat;
                } else {
                    return Err(VlcError::InvalidArg(
                        "`repeat` is only valid for schedule media".to_string(),
                    ));
                }
            }
            "period" => {
                let raw = args.get(2).ok_or_else(|| {
                    VlcError::InvalidArg("missing period days for VLM setup".to_string())
                })?;
                let days = raw.parse::<i32>().map_err(|_| {
                    VlcError::InvalidArg(format!("invalid period days: {raw:?}"))
                })?;
                if let VlmMediaKind::Schedule(sched) = &mut media.kind {
                    sched.repeat_period_days = days;
                } else {
                    return Err(VlcError::InvalidArg(
                        "`period` is only valid for schedule media".to_string(),
                    ));
                }
            }
            other => {
                return Err(VlcError::Unsupported(format!(
                    "unsupported VLM setup property: {other}"
                )));
            }
        }
        Ok(())
    }

    fn exec_control(&mut self, args: &[String]) -> VlcResult<()> {
        if args.len() < 2 {
            return Err(VlcError::InvalidArg(
                "VLM `control` requires <name> <play|pause|stop|seek>".to_string(),
            ));
        }
        let media = self.find_media_mut(&args[0])?;
        match args[1].as_str() {
            "play" => {
                media.playback_state = VlmPlaybackState::Playing;
                if media.position_tick == VLC_TICK_INVALID {
                    media.position_tick = VLC_TICK_0;
                }
            }
            "pause" => {
                media.playback_state = match media.playback_state {
                    VlmPlaybackState::Paused => VlmPlaybackState::Playing,
                    _ => VlmPlaybackState::Paused,
                };
            }
            "stop" => {
                media.playback_state = VlmPlaybackState::Stopped;
                media.seek_percent = 0;
                media.position_tick = VLC_TICK_INVALID;
            }
            "seek" => {
                let pos_str = args.get(2).ok_or_else(|| {
                    VlcError::InvalidArg("missing seek position for VLM control".to_string())
                })?;
                let pos = pos_str.parse::<u32>().map_err(|_| {
                    VlcError::InvalidArg(format!("invalid seek position: {pos_str:?}"))
                })?;
                media.seek_percent = pos;
                media.position_tick = vlc_tick_from_sec(i64::from(pos));
            }
            other => {
                return Err(VlcError::InvalidArg(format!(
                    "unknown VLM control action: {other}"
                )));
            }
        }
        Ok(())
    }

    fn exec_del(&mut self, args: &[String]) -> VlcResult<()> {
        let target = args.first().ok_or_else(|| {
            VlcError::InvalidArg("VLM `del` requires <name|all>".to_string())
        })?;
        if target == "all" {
            self.medias.clear();
            return Ok(());
        }
        let before = self.medias.len();
        self.medias.retain(|m| m.name != *target);
        if self.medias.len() == before {
            return Err(VlcError::NotFound(format!("VLM media {target:?} not found")));
        }
        Ok(())
    }

    /// Serializes all configured VLM items into a `.vlm` configuration script.
    pub fn export_script(&self) -> String {
        let mut out = String::new();
        for media in &self.medias {
            let escaped_name = escape_vlm_quoted_arg(&media.name);
            let kind_str = match media.kind {
                VlmMediaKind::Broadcast { .. } => "broadcast",
                VlmMediaKind::Schedule(_) => "schedule",
            };
            out.push_str(&format!("new \"{escaped_name}\" {kind_str}\n"));

            for input in &media.inputs {
                out.push_str(&format!(
                    "setup \"{escaped_name}\" input \"{}\"\n",
                    escape_vlm_quoted_arg(input)
                ));
            }
            for option in &media.options {
                out.push_str(&format!(
                    "setup \"{escaped_name}\" option \"{}\"\n",
                    escape_vlm_quoted_arg(option)
                ));
            }
            if !media.output.is_empty() {
                out.push_str(&format!(
                    "setup \"{escaped_name}\" output \"{}\"\n",
                    escape_vlm_quoted_arg(&media.output)
                ));
            }
            if media.b_enabled {
                out.push_str(&format!("setup \"{escaped_name}\" enabled\n"));
            }
            match &media.kind {
                VlmMediaKind::Broadcast { b_loop } => {
                    if *b_loop {
                        out.push_str(&format!("setup \"{escaped_name}\" loop\n"));
                    }
                }
                VlmMediaKind::Schedule(sched) => {
                    if !sched.mux.is_empty() {
                        out.push_str(&format!(
                            "setup \"{escaped_name}\" mux \"{}\"\n",
                            escape_vlm_quoted_arg(&sched.mux)
                        ));
                    }
                    out.push_str(&format!(
                        "setup \"{escaped_name}\" date \"{}\"\n",
                        QDateTime::format_vlm_datetime(&sched.date, &sched.time)
                    ));
                    if sched.repeat_count > 0 {
                        out.push_str(&format!(
                            "setup \"{escaped_name}\" repeat \"{}\"\n",
                            sched.repeat_count
                        ));
                    }
                    if sched.repeat_period_days > 0 {
                        out.push_str(&format!(
                            "setup \"{escaped_name}\" period \"{}\"\n",
                            sched.repeat_period_days
                        ));
                    }
                }
            }
        }
        out
    }

    /// Parses and executes a multi-line `.vlm` configuration script, returning executed command count.
    pub fn import_script(&mut self, script: &str) -> VlcResult<usize> {
        let mut count = 0usize;
        for raw_line in script.lines() {
            let trimmed = raw_line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            self.execute_command(trimmed)?;
            count += 1;
        }
        Ok(count)
    }
}

/// Pure-Rust representation of `class VLMWrapper` from `modules/gui/qt/dialogs/vlm/vlm.hpp`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VLMWrapper {
    p_vlm: VlmCore,
}

impl VLMWrapper {
    /// Constructs a `VLMWrapper` wrapping `vlm_t *` (`VLMWrapper::VLMWrapper`).
    pub fn new(p_vlm: VlmCore) -> Self {
        Self { p_vlm }
    }

    /// Returns a reference to the underlying [`VlmCore`].
    pub const fn core(&self) -> &VlmCore {
        &self.p_vlm
    }

    /// Returns a mutable reference to the underlying [`VlmCore`].
    pub fn core_mut(&mut self) -> &mut VlmCore {
        &mut self.p_vlm
    }

    /// Returns all medias and their count (`VLMWrapper::GetMedias`).
    pub fn get_medias(&self) -> &[VlmMedia] {
        self.p_vlm.medias()
    }

    /// Adds a broadcast entry (`VLMWrapper::AddBroadcast`).
    pub fn add_broadcast(
        &mut self,
        name: &str,
        input: &str,
        input_options: &str,
        output: &str,
        b_enabled: bool,
        b_loop: bool,
    ) -> VlcResult<()> {
        let cmd = format!("new \"{}\" broadcast", escape_vlm_quoted_arg(name));
        self.p_vlm.execute_command(&cmd)?;
        self.edit_broadcast(name, input, input_options, output, b_enabled, b_loop)
    }

    /// Edits an existing broadcast entry (`VLMWrapper::EditBroadcast`).
    pub fn edit_broadcast(
        &mut self,
        name: &str,
        input: &str,
        input_options: &str,
        output: &str,
        b_enabled: bool,
        b_loop: bool,
    ) -> VlcResult<()> {
        let esc_name = escape_vlm_quoted_arg(name);
        self.p_vlm
            .execute_command(&format!("setup \"{esc_name}\" inputdel all"))?;

        if !input.is_empty() {
            self.p_vlm.execute_command(&format!(
                "setup \"{esc_name}\" input \"{}\"",
                escape_vlm_quoted_arg(input)
            ))?;
            for opt in input_options.split(" :").filter(|s| !s.is_empty()) {
                let trimmed = opt.trim();
                if !trimmed.is_empty() {
                    self.p_vlm.execute_command(&format!(
                        "setup \"{esc_name}\" option \"{}\"",
                        escape_vlm_quoted_arg(trimmed)
                    ))?;
                }
            }
        }

        if !output.is_empty() {
            self.p_vlm.execute_command(&format!(
                "setup \"{esc_name}\" output \"{}\"",
                escape_vlm_quoted_arg(output)
            ))?;
        }
        self.p_vlm.execute_command(&format!(
            "setup \"{esc_name}\" {}",
            if b_enabled { "enabled" } else { "disabled" }
        ))?;
        self.p_vlm.execute_command(&format!(
            "setup \"{esc_name}\" {}",
            if b_loop { "loop" } else { "unloop" }
        ))
    }

    /// Adds a schedule entry (`VLMWrapper::AddSchedule`).
    #[allow(clippy::too_many_arguments)]
    pub fn add_schedule(
        &mut self,
        name: &str,
        input: &str,
        input_options: &str,
        output: &str,
        schetime: QDateTime,
        schedate: QDateTime,
        scherepeatnumber: i32,
        repeat_days: i32,
        b_enabled: bool,
        mux: &str,
    ) -> VlcResult<()> {
        let cmd = format!("new \"{}\" schedule", escape_vlm_quoted_arg(name));
        self.p_vlm.execute_command(&cmd)?;
        self.edit_schedule(
            name,
            input,
            input_options,
            output,
            schetime,
            schedate,
            scherepeatnumber,
            repeat_days,
            b_enabled,
            mux,
        )
    }

    /// Edits an existing schedule entry (`VLMWrapper::EditSchedule`).
    #[allow(clippy::too_many_arguments)]
    pub fn edit_schedule(
        &mut self,
        name: &str,
        input: &str,
        input_options: &str,
        output: &str,
        schetime: QDateTime,
        schedate: QDateTime,
        scherepeatnumber: i32,
        repeat_days: i32,
        b_enabled: bool,
        mux: &str,
    ) -> VlcResult<()> {
        let esc_name = escape_vlm_quoted_arg(name);
        self.p_vlm
            .execute_command(&format!("setup \"{esc_name}\" inputdel all"))?;

        if !input.is_empty() {
            self.p_vlm.execute_command(&format!(
                "setup \"{esc_name}\" input \"{}\"",
                escape_vlm_quoted_arg(input)
            ))?;
            for opt in input_options.split(" :").filter(|s| !s.is_empty()) {
                let trimmed = opt.trim();
                if !trimmed.is_empty() {
                    self.p_vlm.execute_command(&format!(
                        "setup \"{esc_name}\" option \"{}\"",
                        escape_vlm_quoted_arg(trimmed)
                    ))?;
                }
            }
        }

        if !output.is_empty() {
            self.p_vlm.execute_command(&format!(
                "setup \"{esc_name}\" output \"{}\"",
                escape_vlm_quoted_arg(output)
            ))?;
        }

        self.p_vlm.execute_command(&format!(
            "setup \"{esc_name}\" {}",
            if b_enabled { "enabled" } else { "disabled" }
        ))?;

        if !mux.is_empty() {
            self.p_vlm.execute_command(&format!(
                "setup \"{esc_name}\" mux \"{}\"",
                escape_vlm_quoted_arg(mux)
            ))?;
        }

        self.p_vlm.execute_command(&format!(
            "setup \"{esc_name}\" date \"{}\"",
            QDateTime::format_vlm_datetime(&schedate, &schetime)
        ))?;

        if scherepeatnumber > 0 {
            self.p_vlm.execute_command(&format!(
                "setup \"{esc_name}\" repeat \"{scherepeatnumber}\""
            ))?;
        }

        if repeat_days > 0 {
            self.p_vlm.execute_command(&format!(
                "setup \"{esc_name}\" period \"{repeat_days}\""
            ))?;
        }

        Ok(())
    }

    /// Sends a playback control command (`VLMWrapper::ControlBroadcast`).
    pub fn control_broadcast(
        &mut self,
        name: &str,
        status: BroadcastControl,
        seek: u32,
    ) -> VlcResult<()> {
        let esc_name = escape_vlm_quoted_arg(name);
        let cmd = match status {
            BroadcastControl::Play => format!("control \"{esc_name}\" play"),
            BroadcastControl::Pause => format!("control \"{esc_name}\" pause"),
            BroadcastControl::Stop => format!("control \"{esc_name}\" stop"),
            BroadcastControl::Seek => format!("control \"{esc_name}\" seek {seek}"),
        };
        self.p_vlm.execute_command(&cmd)
    }

    /// Enables or disables a media item (`VLMWrapper::EnableItem`).
    pub fn enable_item(&mut self, name: &str, b_enable: bool) -> VlcResult<()> {
        let esc_name = escape_vlm_quoted_arg(name);
        let verb = if b_enable { "enable" } else { "disable" };
        self.p_vlm
            .execute_command(&format!("setup \"{esc_name}\" {verb}"))
    }

    /// Executes `save "<escaped>"` (`VLMWrapper::SaveConfig`).
    pub fn save_config(&mut self, filename: &str, error: &mut String) -> bool {
        self.execute_config_command("save", filename, error)
    }

    /// Executes `load "<escaped>"` (`VLMWrapper::LoadConfig`).
    pub fn load_config(&mut self, filename: &str, error: &mut String) -> bool {
        self.execute_config_command("load", filename, error)
    }

    fn execute_config_command(
        &mut self,
        action: &str,
        filename: &str,
        error: &mut String,
    ) -> bool {
        let escaped = escape_vlm_quoted_arg(filename);
        let command = format!("{action} \"{escaped}\"");
        match self.p_vlm.execute_command(&command) {
            Ok(()) => {
                error.clear();
                true
            }
            Err(err) => {
                *error = err.to_string();
                false
            }
        }
    }
}

/// Abstract base state mirroring `class VLMAWidget : public QGroupBox` (`vlm.hpp`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VLMAWidget {
    pub name_label: String,
    pub name: String,
    pub input: String,
    pub input_options: String,
    pub output: String,
    pub b_enabled: bool,
    pub media_type: VlmMediaType,
    pub checked: bool,
}

impl VLMAWidget {
    /// Constructs base widget state (`VLMAWidget::VLMAWidget`).
    pub fn new(
        name: impl Into<String>,
        input: impl Into<String>,
        input_options: impl Into<String>,
        output: impl Into<String>,
        b_enabled: bool,
        media_type: VlmMediaType,
    ) -> Self {
        let name = name.into();
        Self {
            name_label: name.clone(),
            name,
            input: input.into(),
            input_options: input_options.into(),
            output: output.into(),
            b_enabled,
            media_type,
            checked: b_enabled,
        }
    }

    /// Updates enabled state and forwards to `VLMWrapper::EnableItem` (`VLMAWidget::toggleEnabled`).
    pub fn toggle_enabled(&mut self, vlm: &mut VLMWrapper, b_enable: bool) -> VlcResult<()> {
        self.b_enabled = b_enable;
        self.checked = b_enable;
        vlm.enable_item(&self.name, b_enable)
    }
}

/// Pure-Rust representation of `class VLMBroadcast : public VLMAWidget` (`vlm.hpp`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VLMBroadcast {
    pub base: VLMAWidget,
    pub b_looped: bool,
    pub b_playing: bool,
    pub play_button_icon: String,
    pub loop_button_icon: String,
}

impl VLMBroadcast {
    /// Constructs a `VLMBroadcast` widget and synchronizes loop icon state.
    pub fn new(
        name: impl Into<String>,
        input: impl Into<String>,
        input_options: impl Into<String>,
        output: impl Into<String>,
        b_enabled: bool,
        b_loop: bool,
    ) -> Self {
        let mut base = VLMAWidget::new(
            name,
            input,
            input_options,
            output,
            b_enabled,
            VlmMediaType::Broadcast,
        );
        base.name_label = format!("Broadcast: {}", base.name);
        let loop_button_icon = Self::icon_for_loop(b_loop).to_string();
        Self {
            base,
            b_looped: b_loop,
            b_playing: true,
            play_button_icon: ":/menu/ic_fluent_play_filled.svg".to_string(),
            loop_button_icon,
        }
    }

    const fn icon_for_loop(b_looped: bool) -> &'static str {
        if b_looped {
            ":/menu/ic_fluent_arrow_repeat_all.svg"
        } else {
            ":/menu/repeat_off.svg"
        }
    }

    /// Pushes updated fields to [`VLMWrapper`] and refreshes button icons (`VLMBroadcast::update`).
    pub fn update(&mut self, vlm: &mut VLMWrapper) -> VlcResult<()> {
        vlm.edit_broadcast(
            &self.base.name,
            &self.base.input,
            &self.base.input_options,
            &self.base.output,
            self.base.b_enabled,
            self.b_looped,
        )?;
        self.loop_button_icon = Self::icon_for_loop(self.b_looped).to_string();
        Ok(())
    }

    /// Stops playback (`VLMBroadcast::stop`).
    pub fn stop(&mut self, vlm: &mut VLMWrapper) -> VlcResult<()> {
        vlm.control_broadcast(&self.base.name, BroadcastControl::Stop, 0)?;
        self.b_playing = false;
        self.play_button_icon = ":/menu/ic_fluent_play_filled.svg".to_string();
        Ok(())
    }

    /// Toggles between play and pause (`VLMBroadcast::togglePlayPause`).
    pub fn toggle_play_pause(&mut self, vlm: &mut VLMWrapper) -> VlcResult<()> {
        if self.b_playing {
            vlm.control_broadcast(&self.base.name, BroadcastControl::Pause, 0)?;
            self.play_button_icon = ":/menu/ic_pause_filled.svg".to_string();
        } else {
            vlm.control_broadcast(&self.base.name, BroadcastControl::Play, 0)?;
            self.play_button_icon = ":/menu/ic_fluent_play_filled.svg".to_string();
        }
        self.b_playing = !self.b_playing;
        Ok(())
    }

    /// Toggles broadcast looping and applies the change (`VLMBroadcast::toggleLoop`).
    pub fn toggle_loop(&mut self, vlm: &mut VLMWrapper) -> VlcResult<()> {
        self.b_looped = !self.b_looped;
        self.update(vlm)
    }
}

/// Pure-Rust representation of `class VLMSchedule : public VLMAWidget` (`vlm.hpp`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VLMSchedule {
    pub base: VLMAWidget,
    pub schetime: QDateTime,
    pub schedate: QDateTime,
    pub r_number: i32,
    pub r_days: i32,
}

impl VLMSchedule {
    /// Constructs a `VLMSchedule` widget (`VLMSchedule::VLMSchedule`).
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        name: impl Into<String>,
        input: impl Into<String>,
        input_options: impl Into<String>,
        output: impl Into<String>,
        schetime: QDateTime,
        schedate: QDateTime,
        repeat_number: i32,
        repeat_days: i32,
        enabled: bool,
    ) -> Self {
        let mut base = VLMAWidget::new(
            name,
            input,
            input_options,
            output,
            enabled,
            VlmMediaType::Schedule,
        );
        base.name_label = format!("Schedule: {}", base.name);
        Self {
            base,
            schetime,
            schedate,
            r_number: repeat_number,
            r_days: repeat_days,
        }
    }

    /// Pushes updated schedule properties to [`VLMWrapper`] (`VLMSchedule::update`).
    pub fn update(&mut self, vlm: &mut VLMWrapper) -> VlcResult<()> {
        vlm.edit_schedule(
            &self.base.name,
            &self.base.input,
            &self.base.input_options,
            &self.base.output,
            self.schetime,
            self.schedate,
            self.r_number,
            self.r_days,
            self.base.b_enabled,
            "",
        )
    }
}

/// Polymorphic widget slot entry stored in `VLMDialog::vlmItems` (`QList<VLMAWidget *>`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlmItemWidget {
    Broadcast(VLMBroadcast),
    Schedule(VLMSchedule),
}

impl VlmItemWidget {
    /// Returns a shared reference to the [`VLMAWidget`] base.
    pub const fn base(&self) -> &VLMAWidget {
        match self {
            Self::Broadcast(b) => &b.base,
            Self::Schedule(s) => &s.base,
        }
    }

    /// Returns a mutable reference to the [`VLMAWidget`] base.
    pub fn base_mut(&mut self) -> &mut VLMAWidget {
        match self {
            Self::Broadcast(b) => &mut b.base,
            Self::Schedule(s) => &mut s.base,
        }
    }

    /// Dispatches `virtual void update() = 0`.
    pub fn update(&mut self, vlm: &mut VLMWrapper) -> VlcResult<()> {
        match self {
            Self::Broadcast(b) => b.update(vlm),
            Self::Schedule(s) => s.update(vlm),
        }
    }
}

/// Auto-generated UI widget state mirroring `Ui::Vlm` (`ui_vlm.h` / `vlm.ui`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct UiVlm {
    pub media_type: VlmMediaType,
    pub name_ledit: String,
    pub name_read_only: bool,
    pub enable_check: bool,
    pub input_ledit: String,
    pub output_ledit: String,
    pub loop_bcast: bool,
    pub loop_bcast_visible: bool,
    pub sched_box_visible: bool,
    pub add_button_visible: bool,
    pub save_button_visible: bool,
    pub vlm_list_item: Vec<String>,
    pub current_row: Option<usize>,
}

impl Default for UiVlm {
    fn default() -> Self {
        Self {
            media_type: VlmMediaType::Broadcast,
            name_ledit: String::new(),
            name_read_only: false,
            enable_check: true,
            input_ledit: String::new(),
            output_ledit: String::new(),
            loop_bcast: false,
            loop_bcast_visible: true,
            sched_box_visible: false,
            add_button_visible: true,
            save_button_visible: false,
            vlm_list_item: Vec::new(),
            current_row: None,
        }
    }
}

/// Pure-Rust representation of `class VLMDialog : public QVLCFrame` (`vlm.hpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct VLMDialog {
    frame: QVlcFrame,
    intf: QtIntf,
    vlm: Option<VLMWrapper>,
    ui: UiVlm,
    input_options: String,
    vlm_items: Vec<VlmItemWidget>,
    current_index: i32,
    time: QDateTime,
    date: QDateTime,
    repeat_time: QDateTime,
    scherepeatnumber: i32,
    repeat_days: i32,
    last_warning: Option<(String, String)>,
}

impl VLMDialog {
    /// Constructs a new `VLMDialog` (`VLMDialog::VLMDialog(qt_intf_t *)`).
    pub fn new(intf: QtIntf) -> Self {
        let mut frame = QVlcFrame::default();
        frame.opacity = intf.opacity.clamp(0.0, 1.0);
        frame.resize(VLM_DIALOG_DEFAULT_WIDTH, VLM_DIALOG_DEFAULT_HEIGHT);

        let vlm = if intf.vlm_enabled {
            Some(VLMWrapper::new(VlmCore::new()))
        } else {
            None
        };

        let mut dialog = Self {
            frame,
            intf,
            vlm,
            ui: UiVlm::default(),
            input_options: String::new(),
            vlm_items: Vec::new(),
            current_index: -1,
            time: QDateTime::default(),
            date: QDateTime::default(),
            repeat_time: QDateTime::default(),
            scherepeatnumber: 0,
            repeat_days: 0,
            last_warning: None,
        };
        dialog.show_schedule_widget(VlmMediaType::Broadcast);
        dialog
    }

    /// Refreshes the item list from `VLMWrapper` and toggles dialog visibility
    /// (`VLMDialog::toggleVisible`).
    pub fn toggle_visible(&mut self) {
        self.medias_populator();
        self.frame.toggle_visible();
    }

    /// Returns `true` if the dialog is currently visible.
    pub const fn is_visible(&self) -> bool {
        self.frame.visible
    }

    /// Returns `true` when `name` is unique among `vlmItems` (`VLMDialog::isNameGenuine`).
    pub fn is_name_genuine(&self, name: &str) -> bool {
        !self.vlm_items.iter().any(|item| item.base().name == name)
    }

    /// Repopulates `vlmItems` and `ui.vlmListItem` from `VLMWrapper::GetMedias`
    /// (`VLMDialog::mediasPopulator`).
    pub fn medias_populator(&mut self) {
        self.ui.vlm_list_item.clear();
        self.vlm_items.clear();
        self.clear_widgets();

        let medias: Vec<VlmMedia> = match &self.vlm {
            Some(vlm) => vlm.get_medias().to_vec(),
            None => return,
        };

        for media in medias {
            let item_count = self.vlm_items.len();
            let input_text = media.inputs.first().cloned().unwrap_or_default();
            let output_text = media.output.clone();

            let (type_short_name, widget) = match &media.kind {
                VlmMediaKind::Broadcast { b_loop } => (
                    VlmMediaType::Broadcast.short_label(),
                    VlmItemWidget::Broadcast(VLMBroadcast::new(
                        media.name.clone(),
                        input_text,
                        self.input_options.clone(),
                        output_text,
                        media.b_enabled,
                        *b_loop,
                    )),
                ),
                VlmMediaKind::Schedule(sched) => (
                    VlmMediaType::Schedule.short_label(),
                    VlmItemWidget::Schedule(VLMSchedule::new(
                        media.name.clone(),
                        input_text,
                        self.input_options.clone(),
                        output_text,
                        sched.time,
                        sched.date,
                        sched.repeat_count,
                        sched.repeat_period_days,
                        media.b_enabled,
                    )),
                ),
            };

            self.ui
                .vlm_list_item
                .push(format!("{type_short_name} : {}", media.name));
            if item_count > 0 {
                self.ui.current_row = Some(item_count - 1);
            }
            self.vlm_items.push(widget);
        }
    }

    /// Records a configuration warning message (`VLMDialog::showConfigWarning`).
    pub fn show_config_warning(&mut self, text: &str, error: &str) {
        self.last_warning = Some((text.to_string(), error.to_string()));
    }

    /// Removes the VLM widget at `index` (`VLMDialog::removeVLMItem`).
    pub fn remove_vlm_item(&mut self, index: usize) -> VlcResult<()> {
        if index >= self.vlm_items.len() {
            return Err(VlcError::NotFound(format!(
                "VLM item index {index} out of range"
            )));
        }
        let removed = self.vlm_items.remove(index);
        self.ui.vlm_list_item.remove(index);
        if self.ui.current_row == Some(index) || self.ui.current_row.is_some_and(|r| r >= self.vlm_items.len()) {
            self.ui.current_row = None;
        }
        if let Some(vlm) = &mut self.vlm {
            let escaped = escape_vlm_quoted_arg(&removed.base().name);
            let _ = vlm.core_mut().execute_command(&format!("del \"{escaped}\""));
        }
        self.current_index = -1;
        Ok(())
    }

    /// Loads an existing item into the editor fields (`VLMDialog::startModifyVLMItem`).
    pub fn start_modify_vlm_item(&mut self, index: usize) -> VlcResult<()> {
        let item = self.vlm_items.get(index).ok_or_else(|| {
            VlcError::NotFound(format!("VLM item index {index} out of range"))
        })?;

        self.current_index = index as i32;
        self.ui.current_row = Some(index);

        let base = item.base();
        self.ui.name_ledit = base.name.clone();
        self.ui.input_ledit = base.input.clone();
        self.ui.output_ledit = base.output.clone();
        self.ui.enable_check = base.b_enabled;
        let media_type = base.media_type;

        match item {
            VlmItemWidget::Broadcast(bcast) => {
                self.ui.loop_bcast = bcast.b_looped;
            }
            VlmItemWidget::Schedule(sched) => {
                self.time = sched.schetime;
                self.date = sched.schedate;
                self.scherepeatnumber = sched.r_number;
                self.repeat_days = sched.r_days;
            }
        }

        self.show_schedule_widget(media_type);

        self.ui.name_read_only = true;
        self.ui.add_button_visible = false;
        self.ui.save_button_visible = true;
        Ok(())
    }

    /// Adds a new broadcast or schedule item from current UI inputs (`VLMDialog::addVLMItem`).
    pub fn add_vlm_item(&mut self) -> VlcResult<usize> {
        if self.vlm.is_none() {
            return Err(VlcError::NoObj);
        }
        let name = self.ui.name_ledit.clone();
        if name.is_empty() || !self.is_name_genuine(&name) {
            return Err(VlcError::InvalidArg(
                "VLM name is empty or already exists".to_string(),
            ));
        }

        let item_count = self.vlm_items.len();
        let input_text = self.ui.input_ledit.clone();
        let output_text = self.ui.output_ledit.replace(":sout=", "");
        let b_checked = self.ui.enable_check;
        let b_looped = self.ui.loop_bcast;
        let schetime = self.time;
        let schedate = self.date;
        let repeat_num = self.scherepeatnumber;
        let repeat_days = self.repeat_days;
        let input_options = self.input_options.clone();
        let media_type = self.ui.media_type;
        let vlm = self.vlm.as_mut().ok_or(VlcError::NoObj)?;

        let (type_short_name, widget) = match media_type {
            VlmMediaType::Broadcast => {
                vlm.add_broadcast(
                    &name,
                    &input_text,
                    &input_options,
                    &output_text,
                    b_checked,
                    b_looped,
                )?;
                (
                    VlmMediaType::Broadcast.short_label(),
                    VlmItemWidget::Broadcast(VLMBroadcast::new(
                        name.clone(),
                        input_text,
                        input_options,
                        output_text,
                        b_checked,
                        b_looped,
                    )),
                )
            }
            VlmMediaType::Schedule => {
                vlm.add_schedule(
                    &name,
                    &input_text,
                    &input_options,
                    &output_text,
                    schetime,
                    schedate,
                    repeat_num,
                    repeat_days,
                    b_checked,
                    "",
                )?;
                (
                    VlmMediaType::Schedule.short_label(),
                    VlmItemWidget::Schedule(VLMSchedule::new(
                        name.clone(),
                        input_text,
                        input_options,
                        output_text,
                        schetime,
                        schedate,
                        repeat_num,
                        repeat_days,
                        b_checked,
                    )),
                )
            }
        };

        self.ui
            .vlm_list_item
            .push(format!("{type_short_name} : {name}"));
        if item_count > 0 {
            self.ui.current_row = Some(item_count - 1);
        }
        self.vlm_items.push(widget);
        self.clear_widgets();
        Ok(item_count)
    }

    /// Resets editor widgets to default creation state (`VLMDialog::clearWidgets`).
    pub fn clear_widgets(&mut self) {
        self.ui.name_ledit.clear();
        self.ui.input_ledit.clear();
        self.input_options.clear();
        self.ui.output_ledit.clear();
        self.time = QDateTime::default();
        self.date = QDateTime::default();
        self.repeat_time = QDateTime::default();
        self.scherepeatnumber = 0;
        self.repeat_days = 0;
        self.ui.enable_check = true;
        self.ui.name_read_only = false;
        self.ui.loop_bcast = false;
        self.ui.save_button_visible = false;
        self.ui.add_button_visible = true;
    }

    /// Persists edits made to `current_index` back into `VLMWrapper` (`VLMDialog::saveModifications`).
    pub fn save_modifications(&mut self) -> VlcResult<()> {
        let idx = usize::try_from(self.current_index).map_err(|_| {
            VlcError::InvalidArg("no VLM item selected for modification".to_string())
        })?;
        let vlm = self.vlm.as_mut().ok_or(VlcError::NoObj)?;
        let item = self.vlm_items.get_mut(idx).ok_or_else(|| {
            VlcError::NotFound(format!("VLM item index {idx} out of range"))
        })?;

        let new_input = self.ui.input_ledit.clone();
        let new_output = self.ui.output_ledit.replace(":sout=", "");
        let new_enabled = self.ui.enable_check;

        {
            let base = item.base_mut();
            base.input = new_input;
            base.output = new_output;
            base.checked = new_enabled;
            base.b_enabled = new_enabled;
        }

        match item {
            VlmItemWidget::Broadcast(bcast) => {
                bcast.b_looped = self.ui.loop_bcast;
            }
            VlmItemWidget::Schedule(sched) => {
                sched.schetime = self.time;
                sched.schedate = self.date;
                sched.r_number = self.scherepeatnumber;
                sched.r_days = self.repeat_days;
            }
        }

        item.update(vlm)?;
        self.clear_widgets();
        self.current_index = -1;
        Ok(())
    }

    /// Toggles visibility between schedule controls and broadcast loop checkbox
    /// (`VLMDialog::showScheduleWidget`).
    pub fn show_schedule_widget(&mut self, media_type: VlmMediaType) {
        self.ui.media_type = media_type;
        self.ui.sched_box_visible = media_type == VlmMediaType::Schedule;
        self.ui.loop_bcast_visible = media_type == VlmMediaType::Broadcast;
    }

    /// Selects a VLM item row in the list (`VLMDialog::selectVLMItem`).
    pub fn select_vlm_item(&mut self, index: i32) {
        if index >= 0 && (index as usize) < self.vlm_items.len() {
            self.ui.current_row = Some(index as usize);
        }
    }

    /// Applies selected input MRL and options (`VLMDialog::selectInput`).
    pub fn select_input(&mut self, mrl: impl Into<String>, options: impl Into<String>) {
        self.ui.input_ledit = mrl.into();
        self.input_options = options.into();
    }

    /// Applies selected stream-output chain (`VLMDialog::selectOutput`).
    pub fn select_output(&mut self, chain: &str) {
        let head = chain.split_once(' ').map_or(chain, |(first, _)| first);
        self.ui.output_ledit = head.to_string();
    }

    /// Exports VLM configuration to `filename` (`VLMDialog::exportVLMConf`).
    pub fn export_vlm_conf(&mut self, filename: &str) -> bool {
        if filename.is_empty() {
            return false;
        }
        let mut error = String::new();
        let ok = match self.vlm.as_mut() {
            Some(vlm) => vlm.save_config(filename, &mut error),
            None => {
                error = "VLM object is unavailable".to_string();
                false
            }
        };
        if !ok {
            let msg = format!("Could not save the VLM configuration to {filename}.");
            self.show_config_warning(&msg, &error);
        }
        ok
    }

    /// Imports VLM configuration from `filename` and repopulates items
    /// (`VLMDialog::importVLMConf`).
    pub fn import_vlm_conf(&mut self, filename: &str) -> bool {
        if filename.is_empty() {
            return false;
        }
        let mut error = String::new();
        let ok = match self.vlm.as_mut() {
            Some(vlm) => vlm.load_config(filename, &mut error),
            None => {
                error = "VLM object is unavailable".to_string();
                false
            }
        };
        if ok {
            self.medias_populator();
            true
        } else {
            let msg = format!("Could not load the VLM configuration from {filename}.");
            self.show_config_warning(&msg, &error);
            false
        }
    }

    /// Returns a reference to the underlying [`QVlcFrame`].
    pub const fn frame(&self) -> &QVlcFrame {
        &self.frame
    }

    /// Returns a reference to the attached [`QtIntf`].
    pub const fn intf(&self) -> &QtIntf {
        &self.intf
    }

    /// Returns a reference to the owned [`VLMWrapper`], if initialized.
    pub const fn vlm(&self) -> Option<&VLMWrapper> {
        self.vlm.as_ref()
    }

    /// Returns a mutable reference to the owned [`VLMWrapper`], if initialized.
    pub fn vlm_mut(&mut self) -> Option<&mut VLMWrapper> {
        self.vlm.as_mut()
    }

    /// Returns a reference to the UI widget state (`Ui::Vlm`).
    pub const fn ui(&self) -> &UiVlm {
        &self.ui
    }

    /// Returns a mutable reference to the UI widget state (`Ui::Vlm`).
    pub fn ui_mut(&mut self) -> &mut UiVlm {
        &mut self.ui
    }

    /// Returns all active `VLMAWidget` items.
    pub fn items(&self) -> &[VlmItemWidget] {
        &self.vlm_items
    }

    /// Returns mutable access to all active `VLMAWidget` items.
    pub fn items_mut(&mut self) -> &mut [VlmItemWidget] {
        &mut self.vlm_items
    }

    /// Sets schedule date/time/repeat fields for creating or editing a schedule item.
    pub fn set_schedule_fields(
        &mut self,
        time: QDateTime,
        date: QDateTime,
        repeat_time: QDateTime,
        repeat_number: i32,
        repeat_days: i32,
    ) {
        self.time = time;
        self.date = date;
        self.repeat_time = repeat_time;
        self.scherepeatnumber = repeat_number;
        self.repeat_days = repeat_days;
    }

    /// Returns the most recent configuration warning `(text, error)`, if any.
    pub fn last_warning(&self) -> Option<(&str, &str)> {
        self.last_warning
            .as_ref()
            .map(|(text, err)| (text.as_str(), err.as_str()))
    }
}

impl Drop for VLMDialog {
    fn drop(&mut self) {
        self.frame.geometry_saved = true;
        self.frame.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_enum_discriminants_match_upstream_header() {
        assert_eq!(QVLC_VLM_DIALOG_H_, 1);
        assert_eq!(VlmMediaType::Broadcast as i32, QVLM_BROADCAST);
        assert_eq!(VlmMediaType::Schedule as i32, QVLM_SCHEDULE);
        assert_eq!(VlmMediaType::from_raw(0), Ok(VlmMediaType::Broadcast));
        assert_eq!(VlmMediaType::from_raw(1), Ok(VlmMediaType::Schedule));
        assert!(VlmMediaType::from_raw(99).is_err());

        assert_eq!(BroadcastControl::Play as i32, CONTROL_BROADCAST_PLAY);
        assert_eq!(BroadcastControl::Pause as i32, CONTROL_BROADCAST_PAUSE);
        assert_eq!(BroadcastControl::Stop as i32, CONTROL_BROADCAST_STOP);
        assert_eq!(BroadcastControl::Seek as i32, CONTROL_BROADCAST_SEEK);
        assert_eq!(BroadcastControl::from_raw(3), Ok(BroadcastControl::Seek));
        assert!(BroadcastControl::from_raw(-1).is_err());
    }

    #[test]
    fn wrapper_broadcast_and_schedule_commands_roundtrip() {
        let mut wrapper = VLMWrapper::new(VlmCore::new());
        wrapper
            .add_broadcast(
                "cam1",
                "rtsp://example.com/stream",
                " :rtsp-tcp :network-caching=300",
                "#rtp{dst=239.0.0.1}",
                true,
                true,
            )
            .expect("add broadcast");
        wrapper
            .control_broadcast("cam1", BroadcastControl::Play, 0)
            .expect("play broadcast");
        wrapper
            .control_broadcast("cam1", BroadcastControl::Seek, 45)
            .expect("seek broadcast");

        let date = QDateTime::new(2026, 12, 30, 0, 0, 0).expect("valid date");
        let time = QDateTime::new(2000, 1, 1, 14, 30, 15).expect("valid time");
        wrapper
            .add_schedule(
                "nightly",
                "file:///media/clip.ts",
                "",
                "#standard{access=file}",
                time,
                date,
                3,
                1,
                true,
                "ts",
            )
            .expect("add schedule");

        assert_eq!(wrapper.get_medias().len(), 2);
        let cam1 = wrapper.core().find_media("cam1").expect("cam1 exists");
        assert!(cam1.b_enabled);
        assert!(cam1.is_loop());
        assert_eq!(cam1.options, vec!["rtsp-tcp", "network-caching=300"]);
        assert_eq!(cam1.playback_state, VlmPlaybackState::Playing);
        assert_eq!(cam1.seek_percent, 45);
        assert_eq!(cam1.position_tick, vlc_tick_from_sec(45));

        let script = wrapper.core().export_script();
        let mut reloaded = VlmCore::new();
        let executed = reloaded.import_script(&script).expect("reimport script");
        assert!(executed >= 6);
        assert_eq!(reloaded.medias().len(), 2);
        let nightly = reloaded.find_media("nightly").expect("nightly exists");
        assert_eq!(nightly.media_type(), VlmMediaType::Schedule);
    }

    #[test]
    fn dialog_add_modify_and_remove_workflow_updates_items_and_vlm() {
        let mut dialog = VLMDialog::new(QtIntf::default());
        assert_eq!(dialog.frame().width, VLM_DIALOG_DEFAULT_WIDTH);
        assert_eq!(dialog.frame().height, VLM_DIALOG_DEFAULT_HEIGHT);
        assert!(dialog.ui().loop_bcast_visible);
        assert!(!dialog.ui().sched_box_visible);

        dialog.ui_mut().name_ledit = "live".to_string();
        dialog.select_input("udp://@:1234", ":network-caching=150");
        dialog.select_output(":sout=#std{access=http} --sout-keep");
        dialog.ui_mut().loop_bcast = true;
        let idx = dialog.add_vlm_item().expect("add broadcast item");
        assert_eq!(idx, 0);
        assert!(!dialog.is_name_genuine("live"));
        assert_eq!(dialog.ui().vlm_list_item, vec!["Bcast : live"]);

        dialog.start_modify_vlm_item(0).expect("start modify");
        assert!(dialog.ui().name_read_only);
        assert!(dialog.ui().save_button_visible);
        assert!(!dialog.ui().add_button_visible);

        dialog.ui_mut().loop_bcast = false;
        dialog.ui_mut().enable_check = false;
        dialog.save_modifications().expect("save modifications");
        assert!(!dialog.ui().name_read_only);
        assert!(dialog.ui().add_button_visible);
        assert!(!dialog.items()[0].base().b_enabled);

        dialog.remove_vlm_item(0).expect("remove item");
        assert!(dialog.items().is_empty());
        assert_eq!(dialog.vlm().unwrap().get_medias().len(), 0);
    }

    #[test]
    fn broadcast_widget_controls_and_config_warning_error_paths() {
        let mut dialog = VLMDialog::new(QtIntf::default());
        dialog.ui_mut().name_ledit = "b1".to_string();
        dialog.select_input("screen://", "");
        dialog.add_vlm_item().expect("add b1");

        {
            let VLMDialog { vlm, vlm_items, .. } = &mut dialog;
            let vlm = vlm.as_mut().expect("vlm");
            let VlmItemWidget::Broadcast(bcast) = &mut vlm_items[0] else {
                panic!("expected broadcast");
            };
            bcast.toggle_play_pause(vlm).expect("pause");
            assert!(!bcast.b_playing);
            bcast.toggle_loop(vlm).expect("toggle loop");
            assert!(bcast.b_looped);
            bcast.stop(vlm).expect("stop");
            assert!(!bcast.b_playing);
        }

        assert!(!dialog.import_vlm_conf(""));
        let missing_loaded = dialog.import_vlm_conf("C:/nonexistent/path/missing_vlm_conf_12345.vlm");
        assert!(!missing_loaded);
        assert!(dialog.last_warning().is_some());
    }
}
