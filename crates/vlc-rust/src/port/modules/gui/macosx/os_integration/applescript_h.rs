//! Pure-Rust port of `videolan/vlc` header `modules/gui/macosx/os-integration/applescript.h`
//! (macOS AppleScript support interfaces and `NSApplication(ScriptSupport)` category).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/gui/macosx/os-integration/applescript.h`
//! - Copyright (C) 2002-2019 VLC authors and VideoLAN
//! - Authors: Derk-Jan Hartman <thedj@users.sourceforge.net>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later),
//!   also compatible with LGPL-2.1-or-later in MediaStrike.

#[allow(unused_imports)]
use crate::prelude::*;

/// Supported command names for [`VLGetURLScriptCommand`].
pub const SCRIPT_CMD_GET_URL: &str = "GetURL";
pub const SCRIPT_CMD_OPEN_URL: &str = "OpenURL";

/// Base representation of an AppleScript `NSScriptCommand` invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptCommandDescriptor {
    /// AppleScript command name (`[[self commandDescription] commandName]`).
    pub command_name: String,
    /// Optional direct parameter string (`[self directParameter]`).
    pub direct_parameter: Option<String>,
}

impl ScriptCommandDescriptor {
    /// Creates a new script command descriptor.
    pub fn new(command_name: impl Into<String>, direct_parameter: Option<String>) -> Self {
        Self {
            command_name: command_name.into(),
            direct_parameter,
        }
    }
}

/// Pure-Rust port of `@interface VLGetURLScriptCommand : NSScriptCommand`.
///
/// Handles `"GetURL"` and `"OpenURL"` AppleScript events by extracting the
/// direct MRL parameter for enqueueing into the playback queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VLGetURLScriptCommand {
    pub descriptor: ScriptCommandDescriptor,
}

impl VLGetURLScriptCommand {
    /// Constructs a `VLGetURLScriptCommand` from a command name and optional MRL.
    pub fn new(command_name: impl Into<String>, direct_parameter: Option<String>) -> Self {
        Self {
            descriptor: ScriptCommandDescriptor::new(command_name, direct_parameter),
        }
    }

    /// Convenience constructor for the `"GetURL"` AppleScript command.
    pub fn get_url(mrl: impl Into<String>) -> Self {
        Self::new(SCRIPT_CMD_GET_URL, Some(mrl.into()))
    }

    /// Convenience constructor for the `"OpenURL"` AppleScript command.
    pub fn open_url(mrl: impl Into<String>) -> Self {
        Self::new(SCRIPT_CMD_OPEN_URL, Some(mrl.into()))
    }

    /// Returns the command name (`"GetURL"` or `"OpenURL"`).
    pub fn command_name(&self) -> &str {
        &self.descriptor.command_name
    }

    /// Returns the optional direct parameter MRL string.
    pub fn direct_parameter(&self) -> Option<&str> {
        self.descriptor.direct_parameter.as_deref()
    }

    /// Validates the command and returns the target MRL string if present.
    pub fn extract_mrl(&self) -> VlcResult<&str> {
        let name = self.command_name();
        if name != SCRIPT_CMD_GET_URL && name != SCRIPT_CMD_OPEN_URL {
            return Err(VlcError::Unsupported(format!(
                "unsupported URL script command '{name}'"
            )));
        }

        match self.direct_parameter() {
            Some(mrl) if !mrl.is_empty() => Ok(mrl),
            Some(_) => Err(VlcError::InvalidArg(
                "URL script command direct parameter is empty".to_owned(),
            )),
            None => Err(VlcError::InvalidArg(
                "URL script command missing direct parameter".to_owned(),
            )),
        }
    }
}

/// Step distance encoded by the integer `directParameter` of `"stepForward"`
/// and `"stepBackward"` commands in [`VLControlScriptCommand`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum ScriptStepDistance {
    ExtraShort = 1,
    #[default]
    Short = 2,
    Medium = 3,
    Long = 4,
}

impl ScriptStepDistance {
    /// Parses the AppleScript string `directParameter` into a step distance,
    /// defaulting to [`ScriptStepDistance::Short`] for missing or unrecognized values.
    pub fn from_parameter(parameter: Option<&str>) -> Self {
        match parameter.and_then(|s| s.trim().parse::<i32>().ok()) {
            Some(1) => Self::ExtraShort,
            Some(3) => Self::Medium,
            Some(4) => Self::Long,
            _ => Self::Short,
        }
    }
}

/// Parsed control action dispatched by [`VLControlScriptCommand`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ControlScriptAction {
    Play,
    Stop,
    Previous,
    Next,
    Fullscreen,
    Mute,
    VolumeUp,
    VolumeDown,
    MoveMenuFocusUp,
    MoveMenuFocusDown,
    MoveMenuFocusLeft,
    MoveMenuFocusRight,
    MenuFocusActivate,
    MenuActivatePopupMenu,
    MenuActivateDiscRootMenu,
    StepForward(ScriptStepDistance),
    StepBackward(ScriptStepDistance),
    IncrementPlaybackRate,
    DecrementPlaybackRate,
}

/// Pure-Rust port of `@interface VLControlScriptCommand : NSScriptCommand`.
///
/// Dispatches playback, audio, fullscreen, interactive menu navigation,
/// stepping, and rate-control AppleScript commands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VLControlScriptCommand {
    pub descriptor: ScriptCommandDescriptor,
}

impl VLControlScriptCommand {
    /// Constructs a `VLControlScriptCommand` from a command name and optional parameter.
    pub fn new(command_name: impl Into<String>, direct_parameter: Option<String>) -> Self {
        Self {
            descriptor: ScriptCommandDescriptor::new(command_name, direct_parameter),
        }
    }

    /// Returns the command name.
    pub fn command_name(&self) -> &str {
        &self.descriptor.command_name
    }

    /// Returns the optional direct parameter string.
    pub fn direct_parameter(&self) -> Option<&str> {
        self.descriptor.direct_parameter.as_deref()
    }

    /// Resolves the command name and optional parameter into a [`ControlScriptAction`].
    pub fn parse_action(&self) -> VlcResult<ControlScriptAction> {
        let cmd = self.command_name();
        if cmd.is_empty() {
            return Err(VlcError::InvalidArg(
                "empty AppleScript control command".to_owned(),
            ));
        }

        let step = || ScriptStepDistance::from_parameter(self.direct_parameter());

        match cmd {
            "play" => Ok(ControlScriptAction::Play),
            "stop" => Ok(ControlScriptAction::Stop),
            "previous" => Ok(ControlScriptAction::Previous),
            "next" => Ok(ControlScriptAction::Next),
            "fullscreen" => Ok(ControlScriptAction::Fullscreen),
            "mute" => Ok(ControlScriptAction::Mute),
            "volumeUp" => Ok(ControlScriptAction::VolumeUp),
            "volumeDown" => Ok(ControlScriptAction::VolumeDown),
            "moveMenuFocusUp" => Ok(ControlScriptAction::MoveMenuFocusUp),
            "moveMenuFocusDown" => Ok(ControlScriptAction::MoveMenuFocusDown),
            "moveMenuFocusLeft" => Ok(ControlScriptAction::MoveMenuFocusLeft),
            "moveMenuFocusRight" => Ok(ControlScriptAction::MoveMenuFocusRight),
            "menuFocusActivate" => Ok(ControlScriptAction::MenuFocusActivate),
            "menuActivatePopupMenu" => Ok(ControlScriptAction::MenuActivatePopupMenu),
            "menuActivateDiscRootMenu" => Ok(ControlScriptAction::MenuActivateDiscRootMenu),
            "stepForward" => Ok(ControlScriptAction::StepForward(step())),
            "stepBackward" => Ok(ControlScriptAction::StepBackward(step())),
            "incrementPlaybackRate" => Ok(ControlScriptAction::IncrementPlaybackRate),
            "decrementPlaybackRate" => Ok(ControlScriptAction::DecrementPlaybackRate),
            _ => Err(VlcError::Unsupported(format!(
                "Unhandled AppleScript command '{cmd}'"
            ))),
        }
    }
}

/// Playlist playback order corresponding to `shuffledPlayback`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ScriptPlaybackOrder {
    #[default]
    Normal,
    Random,
}

/// Playlist repeat mode corresponding to `repeatOne` and `repeatAll`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ScriptPlaybackRepeat {
    #[default]
    None,
    Current,
    All,
}

/// Pure-Rust trait port of `@interface NSApplication(ScriptSupport)` from
/// `modules/gui/macosx/os-integration/applescript.h`.
///
/// Mirrors every `readonly` and `readwrite` Objective-C property declared on
/// the `NSApplication(ScriptSupport)` category.
pub trait NSApplicationScriptSupport {
    /// `@property (readwrite) BOOL scriptFullscreenMode;`
    fn script_fullscreen_mode(&self) -> bool;
    fn set_script_fullscreen_mode(&mut self, mode: bool);

    /// `@property (readwrite) float audioVolume;`
    fn audio_volume(&self) -> f32;
    fn set_audio_volume(&mut self, volume: f32);

    /// `@property (readwrite) long long audioDesync;` (in milliseconds).
    fn audio_desync(&self) -> i64;
    fn set_audio_desync(&mut self, audio_delay_ms: i64);

    /// `@property (readwrite) int currentTime;` (in seconds).
    fn current_time(&self) -> i32;
    fn set_current_time(&mut self, current_time_sec: i32);

    /// `@property (readwrite) float playbackRate;`
    fn playback_rate(&self) -> f32;
    fn set_playback_rate(&mut self, playback_rate: f32);

    /// `@property (readonly) NSInteger durationOfCurrentItem;` (in seconds).
    fn duration_of_current_item(&self) -> isize;

    /// `@property (readonly) NSString *pathOfCurrentItem;`
    fn path_of_current_item(&self) -> Option<&str>;

    /// `@property (readonly) NSString *nameOfCurrentItem;`
    fn name_of_current_item(&self) -> Option<&str>;

    /// `@property (readonly) BOOL playbackShowsMenu;`
    fn playback_shows_menu(&self) -> bool;

    /// `@property (readonly) BOOL recordable;`
    fn recordable(&self) -> bool;

    /// `@property (readwrite) BOOL recordingEnabled;`
    fn recording_enabled(&self) -> bool;
    fn set_recording_enabled(&mut self, recording_enabled: bool);

    /// `@property (readwrite) BOOL shuffledPlayback;`
    fn shuffled_playback(&self) -> bool;
    fn set_shuffled_playback(&mut self, shuffled_playback: bool);

    /// `@property (readwrite) BOOL repeatOne;`
    fn repeat_one(&self) -> bool;
    fn set_repeat_one(&mut self, repeat_one: bool);

    /// `@property (readwrite) BOOL repeatAll;`
    fn repeat_all(&self) -> bool;
    fn set_repeat_all(&mut self, repeat_all: bool);
}

/// Concrete state container implementing [`NSApplicationScriptSupport`] with
/// `VlcTick`-backed time and audio delay properties.
#[derive(Debug, Clone, PartialEq)]
pub struct ScriptSupportState {
    pub fullscreen_mode: bool,
    pub audio_volume: f32,
    pub audio_delay_tick: VlcTick,
    pub current_time_tick: VlcTick,
    pub playback_rate: f32,
    pub duration_tick: VlcTick,
    pub path_of_current_item: Option<String>,
    pub name_of_current_item: Option<String>,
    pub playback_shows_menu: bool,
    pub recordable: bool,
    pub recording_enabled: bool,
    pub playback_order: ScriptPlaybackOrder,
    pub playback_repeat: ScriptPlaybackRepeat,
}

impl Default for ScriptSupportState {
    fn default() -> Self {
        Self {
            fullscreen_mode: false,
            audio_volume: 1.0,
            audio_delay_tick: VLC_TICK_INVALID,
            current_time_tick: VLC_TICK_INVALID,
            playback_rate: 1.0,
            duration_tick: VLC_TICK_INVALID,
            path_of_current_item: None,
            name_of_current_item: None,
            playback_shows_menu: false,
            recordable: false,
            recording_enabled: false,
            playback_order: ScriptPlaybackOrder::Normal,
            playback_repeat: ScriptPlaybackRepeat::None,
        }
    }
}

impl NSApplicationScriptSupport for ScriptSupportState {
    fn script_fullscreen_mode(&self) -> bool {
        self.fullscreen_mode
    }

    fn set_script_fullscreen_mode(&mut self, mode: bool) {
        self.fullscreen_mode = mode;
    }

    fn audio_volume(&self) -> f32 {
        self.audio_volume
    }

    fn set_audio_volume(&mut self, volume: f32) {
        self.audio_volume = volume;
    }

    fn audio_desync(&self) -> i64 {
        ms_from_vlc_tick(self.audio_delay_tick)
    }

    fn set_audio_desync(&mut self, audio_delay_ms: i64) {
        self.audio_delay_tick = vlc_tick_from_ms(audio_delay_ms);
    }

    fn current_time(&self) -> i32 {
        let secs = sec_from_vlc_tick(self.current_time_tick);
        secs.clamp(i32::MIN as i64, i32::MAX as i64) as i32
    }

    fn set_current_time(&mut self, current_time_sec: i32) {
        self.current_time_tick = vlc_tick_from_sec(i64::from(current_time_sec));
    }

    fn playback_rate(&self) -> f32 {
        self.playback_rate
    }

    fn set_playback_rate(&mut self, playback_rate: f32) {
        self.playback_rate = playback_rate;
    }

    fn duration_of_current_item(&self) -> isize {
        let secs = sec_from_vlc_tick(self.duration_tick);
        secs.clamp(isize::MIN as i64, isize::MAX as i64) as isize
    }

    fn path_of_current_item(&self) -> Option<&str> {
        self.path_of_current_item.as_deref()
    }

    fn name_of_current_item(&self) -> Option<&str> {
        self.name_of_current_item.as_deref()
    }

    fn playback_shows_menu(&self) -> bool {
        self.playback_shows_menu
    }

    fn recordable(&self) -> bool {
        self.recordable
    }

    fn recording_enabled(&self) -> bool {
        self.recording_enabled
    }

    fn set_recording_enabled(&mut self, recording_enabled: bool) {
        self.recording_enabled = recording_enabled;
    }

    fn shuffled_playback(&self) -> bool {
        self.playback_order == ScriptPlaybackOrder::Random
    }

    fn set_shuffled_playback(&mut self, shuffled_playback: bool) {
        self.playback_order = if shuffled_playback {
            ScriptPlaybackOrder::Random
        } else {
            ScriptPlaybackOrder::Normal
        };
    }

    fn repeat_one(&self) -> bool {
        self.playback_repeat == ScriptPlaybackRepeat::Current
    }

    fn set_repeat_one(&mut self, repeat_one: bool) {
        self.playback_repeat = if repeat_one {
            ScriptPlaybackRepeat::Current
        } else {
            ScriptPlaybackRepeat::None
        };
    }

    fn repeat_all(&self) -> bool {
        self.playback_repeat == ScriptPlaybackRepeat::All
    }

    fn set_repeat_all(&mut self, repeat_all: bool) {
        self.playback_repeat = if repeat_all {
            ScriptPlaybackRepeat::All
        } else {
            ScriptPlaybackRepeat::None
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_url_command_validates_supported_names_and_mrl() {
        let get_cmd = VLGetURLScriptCommand::get_url("https://example.org/stream.mp4");
        assert_eq!(get_cmd.extract_mrl().unwrap(), "https://example.org/stream.mp4");

        let open_cmd = VLGetURLScriptCommand::open_url("file:///tmp/video.mkv");
        assert_eq!(open_cmd.extract_mrl().unwrap(), "file:///tmp/video.mkv");

        let empty_param = VLGetURLScriptCommand::new(SCRIPT_CMD_GET_URL, Some(String::new()));
        assert!(matches!(empty_param.extract_mrl(), Err(VlcError::InvalidArg(_))));

        let bad_cmd = VLGetURLScriptCommand::new("CloseURL", Some("file:///a.mp4".to_owned()));
        assert!(matches!(bad_cmd.extract_mrl(), Err(VlcError::Unsupported(_))));
    }

    #[test]
    fn control_command_parses_actions_and_step_distances() {
        assert_eq!(
            VLControlScriptCommand::new("play", None).parse_action().unwrap(),
            ControlScriptAction::Play
        );
        assert_eq!(
            VLControlScriptCommand::new("menuActivateDiscRootMenu", None)
                .parse_action()
                .unwrap(),
            ControlScriptAction::MenuActivateDiscRootMenu
        );
        assert_eq!(
            VLControlScriptCommand::new("stepForward", Some("1".to_owned()))
                .parse_action()
                .unwrap(),
            ControlScriptAction::StepForward(ScriptStepDistance::ExtraShort)
        );
        assert_eq!(
            VLControlScriptCommand::new("stepBackward", Some("4".to_owned()))
                .parse_action()
                .unwrap(),
            ControlScriptAction::StepBackward(ScriptStepDistance::Long)
        );
        assert_eq!(
            VLControlScriptCommand::new("stepBackward", None)
                .parse_action()
                .unwrap(),
            ControlScriptAction::StepBackward(ScriptStepDistance::Short)
        );
        assert!(matches!(
            VLControlScriptCommand::new("unknownCmd", None).parse_action(),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn script_support_conversions_and_playback_modes() {
        let mut app = ScriptSupportState {
            duration_tick: vlc_tick_from_sec(185),
            path_of_current_item: Some("/media/clip.mov".to_owned()),
            name_of_current_item: Some("clip.mov".to_owned()),
            playback_shows_menu: true,
            recordable: true,
            ..ScriptSupportState::default()
        };

        app.set_script_fullscreen_mode(true);
        app.set_audio_volume(0.75);
        app.set_audio_desync(-250);
        app.set_current_time(42);
        app.set_playback_rate(1.5);
        app.set_recording_enabled(true);
        app.set_shuffled_playback(true);
        app.set_repeat_one(true);

        assert!(app.script_fullscreen_mode());
        assert!((app.audio_volume() - 0.75).abs() < f32::EPSILON);
        assert_eq!(app.audio_desync(), -250);
        assert_eq!(app.audio_delay_tick, vlc_tick_from_ms(-250));
        assert_eq!(app.current_time(), 42);
        assert_eq!(app.current_time_tick, vlc_tick_from_sec(42));
        assert!((app.playback_rate() - 1.5).abs() < f32::EPSILON);
        assert_eq!(app.duration_of_current_item(), 185);
        assert_eq!(app.path_of_current_item(), Some("/media/clip.mov"));
        assert_eq!(app.name_of_current_item(), Some("clip.mov"));
        assert!(app.playback_shows_menu());
        assert!(app.recordable());
        assert!(app.recording_enabled());
        assert!(app.shuffled_playback());
        assert!(app.repeat_one());
        assert!(!app.repeat_all());

        app.set_repeat_all(true);
        assert!(!app.repeat_one());
        assert!(app.repeat_all());

        app.set_repeat_all(false);
        assert!(!app.repeat_one());
        assert!(!app.repeat_all());
    }
}
