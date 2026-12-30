//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/os-integration/applescript.m`
//! (with interface declarations from `applescript.h`).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/os-integration/applescript.m`
//! - Copyright (C) 2002-2019 VLC authors and VideoLAN
//! - Authors: Derk-Jan Hartman, Felix Paul Kühne
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`)
//!
//! Provides macOS AppleScript command dispatch (`VLGetURLScriptCommand`,
//! `VLControlScriptCommand`) and application scripting property support
//! (`NSApplication(ScriptSupport)`).

use crate::prelude::*;

/// Title flag indicating the title represents a menu (`VLC_PLAYER_TITLE_MENU`).
pub const VLC_PLAYER_TITLE_MENU: u32 = 0x01;
/// Title flag indicating the title is interactive (`VLC_PLAYER_TITLE_INTERACTIVE`).
pub const VLC_PLAYER_TITLE_INTERACTIVE: u32 = 0x02;

/// Default step durations (in seconds) used by the in-memory player controller.
const JUMP_EXTRA_SHORT_SEC: i64 = 3;
const JUMP_SHORT_SEC: i64 = 10;
const JUMP_MEDIUM_SEC: i64 = 60;
const JUMP_LONG_SEC: i64 = 300;
const VOLUME_STEP: f32 = 0.05;
const PLAYBACK_RATE_STEP: f32 = 0.25;
const MIN_PLAYBACK_RATE: f32 = 0.25;
const MAX_PLAYBACK_RATE: f32 = 16.0;

/// Player playback state (`enum vlc_player_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerState {
    #[default]
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

/// Interactive menu / viewpoint navigation directive (`enum vlc_player_nav`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerNav {
    Activate,
    Up,
    Down,
    Left,
    Right,
    Popup,
    Menu,
}

/// Playlist repeat mode (`enum vlc_playlist_playback_repeat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistPlaybackRepeat {
    #[default]
    None,
    Current,
    All,
}

/// Playlist playback order (`enum vlc_playlist_playback_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistPlaybackOrder {
    #[default]
    Normal,
    Random,
}

/// Title descriptor (`struct vlc_player_title`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcPlayerTitle {
    pub name: String,
    pub length: VlcTick,
    pub flags: u32,
    pub chapter_count: usize,
}

/// Input item metadata passed to the play queue (`VLCOpenInputMetadata`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OpenInputMetadata {
    pub mrl_string: String,
}

impl OpenInputMetadata {
    pub fn new(mrl_string: impl Into<String>) -> Self {
        Self {
            mrl_string: mrl_string.into(),
        }
    }
}

/// Step-jump granularity for `stepForward` and `stepBackward` AppleScript commands.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum StepJumpGranularity {
    ExtraShort,
    #[default]
    Short,
    Medium,
    Long,
}

impl StepJumpGranularity {
    /// Maps an optional AppleScript `directParameter` string using Objective-C
    /// `-[NSString intValue]` semantics (`1` = extra short, `3` = medium,
    /// `4` = long, `2` or any other/missing value = short).
    pub fn from_parameter(parameter: Option<&str>) -> Self {
        match parameter.map(parse_objc_int_value) {
            Some(1) => Self::ExtraShort,
            Some(3) => Self::Medium,
            Some(4) => Self::Long,
            Some(2) | Some(_) | None => Self::Short,
        }
    }
}

/// Parses a string according to Cocoa's `-[NSString intValue]` behavior:
/// skips leading whitespace, reads an optional `+`/`-` sign and base-10 digits,
/// clamping to `i32::MAX` / `i32::MIN` on overflow and returning `0` if no
/// leading integer is present.
pub fn parse_objc_int_value(s: &str) -> i32 {
    let trimmed = s.trim_start();
    if trimmed.is_empty() {
        return 0;
    }

    let mut chars = trimmed.bytes().peekable();
    let negative = match chars.peek().copied() {
        Some(b'-') => {
            chars.next();
            true
        }
        Some(b'+') => {
            chars.next();
            false
        }
        _ => false,
    };

    let mut saw_digit = false;
    let mut acc: i64 = 0;
    for b in chars {
        if !b.is_ascii_digit() {
            break;
        }
        saw_digit = true;
        let digit = i64::from(b - b'0');
        acc = acc.saturating_mul(10).saturating_add(digit);
        if !negative && acc >= i64::from(i32::MAX) {
            return i32::MAX;
        }
        if negative && -acc <= i64::from(i32::MIN) {
            return i32::MIN;
        }
    }

    if !saw_digit {
        return 0;
    }
    if negative {
        (-acc) as i32
    } else {
        acc as i32
    }
}

/// URL script command variants handled by `VLGetURLScriptCommand`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum GetUrlCommandKind {
    GetUrl,
    OpenUrl,
}

impl GetUrlCommandKind {
    pub fn parse(command_name: &str) -> Option<Self> {
        match command_name {
            "GetURL" => Some(Self::GetUrl),
            "OpenURL" => Some(Self::OpenUrl),
            _ => None,
        }
    }
}

/// Control script commands handled by `VLControlScriptCommand`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ControlCommand {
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
    StepForward(StepJumpGranularity),
    StepBackward(StepJumpGranularity),
    IncrementPlaybackRate,
    DecrementPlaybackRate,
}

impl ControlCommand {
    /// Parses an AppleScript command name and optional direct parameter into a
    /// `ControlCommand`. Returns `Ok(None)` for an empty command name (matching
    /// the upstream early-return on `nil` / empty `commandString`) and
    /// `Err(VlcError::Unsupported(_))` for unknown commands.
    pub fn parse(command_name: &str, direct_parameter: Option<&str>) -> VlcResult<Option<Self>> {
        if command_name.is_empty() {
            return Ok(None);
        }

        let cmd = match command_name {
            "play" => Self::Play,
            "stop" => Self::Stop,
            "previous" => Self::Previous,
            "next" => Self::Next,
            "fullscreen" => Self::Fullscreen,
            "mute" => Self::Mute,
            "volumeUp" => Self::VolumeUp,
            "volumeDown" => Self::VolumeDown,
            "moveMenuFocusUp" => Self::MoveMenuFocusUp,
            "moveMenuFocusDown" => Self::MoveMenuFocusDown,
            "moveMenuFocusLeft" => Self::MoveMenuFocusLeft,
            "moveMenuFocusRight" => Self::MoveMenuFocusRight,
            "menuFocusActivate" => Self::MenuFocusActivate,
            "menuActivatePopupMenu" => Self::MenuActivatePopupMenu,
            "menuActivateDiscRootMenu" => Self::MenuActivateDiscRootMenu,
            "stepForward" => Self::StepForward(StepJumpGranularity::from_parameter(direct_parameter)),
            "stepBackward" => {
                Self::StepBackward(StepJumpGranularity::from_parameter(direct_parameter))
            }
            "incrementPlaybackRate" => Self::IncrementPlaybackRate,
            "decrementPlaybackRate" => Self::DecrementPlaybackRate,
            _ => {
                return Err(VlcError::Unsupported(format!(
                    "Unhandled AppleScript command '{command_name}'"
                )));
            }
        };

        Ok(Some(cmd))
    }
}

/// Player controller interface consumed by AppleScript commands and properties
/// (mirrors `VLCPlayerController`).
pub trait PlayerController {
    fn toggle_play_pause(&mut self);
    fn stop(&mut self);
    fn toggle_fullscreen(&mut self);
    fn fullscreen(&self) -> bool;
    fn set_fullscreen(&mut self, fullscreen: bool);
    fn toggle_mute(&mut self);
    fn mute(&self) -> bool;
    fn volume(&self) -> f32;
    fn set_volume(&mut self, volume: f32);
    fn increment_volume(&mut self);
    fn decrement_volume(&mut self);
    fn navigate_in_interactive_content(&mut self, nav: VlcPlayerNav);
    fn jump_forward_extra_short(&mut self);
    fn jump_forward_short(&mut self);
    fn jump_forward_medium(&mut self);
    fn jump_forward_long(&mut self);
    fn jump_backward_extra_short(&mut self);
    fn jump_backward_short(&mut self);
    fn jump_backward_medium(&mut self);
    fn jump_backward_long(&mut self);
    fn increment_playback_rate(&mut self);
    fn decrement_playback_rate(&mut self);
    fn player_state(&self) -> VlcPlayerState;
    fn audio_delay(&self) -> VlcTick;
    fn set_audio_delay(&mut self, delay: VlcTick);
    fn time(&self) -> VlcTick;
    fn set_time_fast(&mut self, time: VlcTick);
    fn playback_rate(&self) -> f32;
    fn set_playback_rate(&mut self, rate: f32);
    fn duration_of_current_media_item(&self) -> VlcTick;
    fn path_of_current_media_item(&self) -> Option<&str>;
    fn name_of_current_media_item(&self) -> Option<&str>;
    fn selected_title(&self) -> Option<&VlcPlayerTitle>;
    fn recordable(&self) -> bool;
    fn enable_recording(&self) -> bool;
    fn set_enable_recording(&mut self, enabled: bool);
}

/// Play queue controller interface consumed by AppleScript commands and properties
/// (mirrors `VLCPlayQueueController`).
pub trait PlayQueueController {
    fn add_play_queue_items(&mut self, items: &[OpenInputMetadata]);
    fn play_previous_item(&mut self);
    fn play_next_item(&mut self);
    fn playback_order(&self) -> VlcPlaylistPlaybackOrder;
    fn set_playback_order(&mut self, order: VlcPlaylistPlaybackOrder);
    fn playback_repeat(&self) -> VlcPlaylistPlaybackRepeat;
    fn set_playback_repeat(&mut self, repeat: VlcPlaylistPlaybackRepeat);
}

/// Port of `VLGetURLScriptCommand`.
pub struct VlGetUrlScriptCommand;

impl VlGetUrlScriptCommand {
    /// Executes `-[VLGetURLScriptCommand performDefaultImplementation]`.
    pub fn perform_default_implementation<Q: PlayQueueController>(
        play_queue: &mut Q,
        command_name: Option<&str>,
        direct_parameter: Option<&str>,
    ) {
        let Some(name) = command_name else {
            return;
        };
        if GetUrlCommandKind::parse(name).is_some() {
            if let Some(mrl) = direct_parameter {
                let input_metadata = OpenInputMetadata::new(mrl);
                play_queue.add_play_queue_items(&[input_metadata]);
            }
        }
    }
}

/// Port of `VLControlScriptCommand`.
pub struct VlControlScriptCommand;

impl VlControlScriptCommand {
    /// Executes `-[VLControlScriptCommand performDefaultImplementation]`.
    pub fn perform_default_implementation<P: PlayerController, Q: PlayQueueController>(
        play_queue: &mut Q,
        player: &mut P,
        command_name: Option<&str>,
        direct_parameter: Option<&str>,
    ) -> VlcResult<()> {
        let Some(name) = command_name else {
            return Ok(());
        };
        let Some(cmd) = ControlCommand::parse(name, direct_parameter)? else {
            return Ok(());
        };

        Self::execute(play_queue, player, cmd);
        Ok(())
    }

    /// Dispatches a parsed `ControlCommand` to the play queue and player controllers.
    pub fn execute<P: PlayerController, Q: PlayQueueController>(
        play_queue: &mut Q,
        player: &mut P,
        command: ControlCommand,
    ) {
        match command {
            ControlCommand::Play => player.toggle_play_pause(),
            ControlCommand::Stop => player.stop(),
            ControlCommand::Previous => play_queue.play_previous_item(),
            ControlCommand::Next => play_queue.play_next_item(),
            ControlCommand::Fullscreen => player.toggle_fullscreen(),
            ControlCommand::Mute => player.toggle_mute(),
            ControlCommand::VolumeUp => player.increment_volume(),
            ControlCommand::VolumeDown => player.decrement_volume(),
            ControlCommand::MoveMenuFocusUp => {
                player.navigate_in_interactive_content(VlcPlayerNav::Up);
            }
            ControlCommand::MoveMenuFocusDown => {
                player.navigate_in_interactive_content(VlcPlayerNav::Down);
            }
            ControlCommand::MoveMenuFocusLeft => {
                player.navigate_in_interactive_content(VlcPlayerNav::Left);
            }
            ControlCommand::MoveMenuFocusRight => {
                player.navigate_in_interactive_content(VlcPlayerNav::Right);
            }
            ControlCommand::MenuFocusActivate => {
                player.navigate_in_interactive_content(VlcPlayerNav::Activate);
            }
            ControlCommand::MenuActivatePopupMenu => {
                player.navigate_in_interactive_content(VlcPlayerNav::Popup);
            }
            ControlCommand::MenuActivateDiscRootMenu => {
                player.navigate_in_interactive_content(VlcPlayerNav::Menu);
            }
            ControlCommand::StepForward(StepJumpGranularity::ExtraShort) => {
                player.jump_forward_extra_short();
            }
            ControlCommand::StepForward(StepJumpGranularity::Short) => {
                player.jump_forward_short();
            }
            ControlCommand::StepForward(StepJumpGranularity::Medium) => {
                player.jump_forward_medium();
            }
            ControlCommand::StepForward(StepJumpGranularity::Long) => {
                player.jump_forward_long();
            }
            ControlCommand::StepBackward(StepJumpGranularity::ExtraShort) => {
                player.jump_backward_extra_short();
            }
            ControlCommand::StepBackward(StepJumpGranularity::Short) => {
                player.jump_backward_short();
            }
            ControlCommand::StepBackward(StepJumpGranularity::Medium) => {
                player.jump_backward_medium();
            }
            ControlCommand::StepBackward(StepJumpGranularity::Long) => {
                player.jump_backward_long();
            }
            ControlCommand::IncrementPlaybackRate => player.increment_playback_rate(),
            ControlCommand::DecrementPlaybackRate => player.decrement_playback_rate(),
        }
    }
}

/// Port of `@interface NSApplication(ScriptSupport)` / `@implementation NSApplication(ScriptSupport)`.
pub trait ScriptSupport {
    fn script_fullscreen_mode(&self) -> bool;
    fn set_script_fullscreen_mode(&mut self, mode: bool);
    fn muted(&self) -> bool;
    fn playing(&self) -> bool;
    fn audio_volume(&self) -> f32;
    fn set_audio_volume(&mut self, volume: f32);
    fn audio_desync(&self) -> i64;
    fn set_audio_desync(&mut self, audio_delay_ms: i64);
    fn current_time(&self) -> i32;
    fn set_current_time(&mut self, current_time_sec: i32);
    fn playback_rate(&self) -> f32;
    fn set_playback_rate(&mut self, playback_rate: f32);
    fn duration_of_current_item(&self) -> isize;
    fn path_of_current_item(&self) -> Option<&str>;
    fn name_of_current_item(&self) -> Option<&str>;
    fn playback_shows_menu(&self) -> bool;
    fn recordable(&self) -> bool;
    fn recording_enabled(&self) -> bool;
    fn set_recording_enabled(&mut self, recording_enabled: bool);
    fn shuffled_playback(&self) -> bool;
    fn set_shuffled_playback(&mut self, shuffled_playback: bool);
    fn repeat_one(&self) -> bool;
    fn set_repeat_one(&mut self, repeat_one: bool);
    fn repeat_all(&self) -> bool;
    fn set_repeat_all(&mut self, repeat_all: bool);
}

/// Application-level AppleScript adapter binding a [`PlayerController`] and a
/// [`PlayQueueController`].
#[derive(Debug, Default)]
pub struct ScriptApplication<P, Q> {
    pub player: P,
    pub play_queue: Q,
}

impl<P, Q> ScriptApplication<P, Q> {
    pub fn new(player: P, play_queue: Q) -> Self {
        Self { player, play_queue }
    }
}

impl<P: PlayerController, Q: PlayQueueController> ScriptApplication<P, Q> {
    pub fn perform_get_url_command(
        &mut self,
        command_name: Option<&str>,
        direct_parameter: Option<&str>,
    ) {
        VlGetUrlScriptCommand::perform_default_implementation(
            &mut self.play_queue,
            command_name,
            direct_parameter,
        );
    }

    pub fn perform_control_command(
        &mut self,
        command_name: Option<&str>,
        direct_parameter: Option<&str>,
    ) -> VlcResult<()> {
        VlControlScriptCommand::perform_default_implementation(
            &mut self.play_queue,
            &mut self.player,
            command_name,
            direct_parameter,
        )
    }
}

impl<P: PlayerController, Q: PlayQueueController> ScriptSupport for ScriptApplication<P, Q> {
    fn script_fullscreen_mode(&self) -> bool {
        self.player.fullscreen()
    }

    fn set_script_fullscreen_mode(&mut self, mode: bool) {
        self.player.set_fullscreen(mode);
    }

    fn muted(&self) -> bool {
        self.player.mute()
    }

    fn playing(&self) -> bool {
        matches!(
            self.player.player_state(),
            VlcPlayerState::Started | VlcPlayerState::Playing
        )
    }

    fn audio_volume(&self) -> f32 {
        self.player.volume()
    }

    fn set_audio_volume(&mut self, volume: f32) {
        self.player.set_volume(volume);
    }

    fn audio_desync(&self) -> i64 {
        ms_from_vlc_tick(self.player.audio_delay())
    }

    fn set_audio_desync(&mut self, audio_delay_ms: i64) {
        self.player.set_audio_delay(vlc_tick_from_ms(audio_delay_ms));
    }

    fn current_time(&self) -> i32 {
        sec_from_vlc_tick(self.player.time()) as i32
    }

    fn set_current_time(&mut self, current_time_sec: i32) {
        self.player
            .set_time_fast(vlc_tick_from_sec(i64::from(current_time_sec)));
    }

    fn playback_rate(&self) -> f32 {
        self.player.playback_rate()
    }

    fn set_playback_rate(&mut self, playback_rate: f32) {
        self.player.set_playback_rate(playback_rate);
    }

    fn duration_of_current_item(&self) -> isize {
        sec_from_vlc_tick(self.player.duration_of_current_media_item()) as isize
    }

    fn path_of_current_item(&self) -> Option<&str> {
        self.player.path_of_current_media_item()
    }

    fn name_of_current_item(&self) -> Option<&str> {
        self.player.name_of_current_media_item()
    }

    fn playback_shows_menu(&self) -> bool {
        let Some(current_title) = self.player.selected_title() else {
            return false;
        };
        (current_title.flags & VLC_PLAYER_TITLE_MENU) != 0
    }

    fn recordable(&self) -> bool {
        self.player.recordable()
    }

    fn recording_enabled(&self) -> bool {
        self.player.enable_recording()
    }

    fn set_recording_enabled(&mut self, recording_enabled: bool) {
        self.player.set_enable_recording(recording_enabled);
    }

    fn shuffled_playback(&self) -> bool {
        self.play_queue.playback_order() == VlcPlaylistPlaybackOrder::Random
    }

    fn set_shuffled_playback(&mut self, shuffled_playback: bool) {
        let order = if shuffled_playback {
            VlcPlaylistPlaybackOrder::Random
        } else {
            VlcPlaylistPlaybackOrder::Normal
        };
        self.play_queue.set_playback_order(order);
    }

    fn repeat_one(&self) -> bool {
        self.play_queue.playback_repeat() == VlcPlaylistPlaybackRepeat::Current
    }

    fn set_repeat_one(&mut self, repeat_one: bool) {
        let repeat_mode = if repeat_one {
            VlcPlaylistPlaybackRepeat::Current
        } else {
            VlcPlaylistPlaybackRepeat::None
        };
        self.play_queue.set_playback_repeat(repeat_mode);
    }

    fn repeat_all(&self) -> bool {
        self.play_queue.playback_repeat() == VlcPlaylistPlaybackRepeat::All
    }

    fn set_repeat_all(&mut self, repeat_all: bool) {
        let repeat_mode = if repeat_all {
            VlcPlaylistPlaybackRepeat::All
        } else {
            VlcPlaylistPlaybackRepeat::None
        };
        self.play_queue.set_playback_repeat(repeat_mode);
    }
}

/// Stateful in-memory player controller for standalone macOS AppleScript dispatch.
#[derive(Debug, Clone, PartialEq)]
pub struct InMemoryPlayerController {
    pub state: VlcPlayerState,
    pub fullscreen: bool,
    pub mute: bool,
    pub volume: f32,
    pub audio_delay: VlcTick,
    pub time: VlcTick,
    pub playback_rate: f32,
    pub duration: VlcTick,
    pub path: Option<String>,
    pub name: Option<String>,
    pub selected_title: Option<VlcPlayerTitle>,
    pub recordable: bool,
    pub enable_recording: bool,
    pub last_nav: Option<VlcPlayerNav>,
}

impl Default for InMemoryPlayerController {
    fn default() -> Self {
        Self {
            state: VlcPlayerState::Stopped,
            fullscreen: false,
            mute: false,
            volume: 1.0,
            audio_delay: 0,
            time: 0,
            playback_rate: 1.0,
            duration: 0,
            path: None,
            name: None,
            selected_title: None,
            recordable: false,
            enable_recording: false,
            last_nav: None,
        }
    }
}

impl InMemoryPlayerController {
    fn jump_by(&mut self, delta_sec: i64) {
        let next = self.time.saturating_add(vlc_tick_from_sec(delta_sec));
        self.time = next.max(0);
    }
}

impl PlayerController for InMemoryPlayerController {
    fn toggle_play_pause(&mut self) {
        self.state = match self.state {
            VlcPlayerState::Started | VlcPlayerState::Playing => VlcPlayerState::Paused,
            VlcPlayerState::Stopped | VlcPlayerState::Paused | VlcPlayerState::Stopping => {
                VlcPlayerState::Playing
            }
        };
    }

    fn stop(&mut self) {
        self.state = VlcPlayerState::Stopped;
        self.time = 0;
    }

    fn toggle_fullscreen(&mut self) {
        self.fullscreen = !self.fullscreen;
    }

    fn fullscreen(&self) -> bool {
        self.fullscreen
    }

    fn set_fullscreen(&mut self, fullscreen: bool) {
        self.fullscreen = fullscreen;
    }

    fn toggle_mute(&mut self) {
        self.mute = !self.mute;
    }

    fn mute(&self) -> bool {
        self.mute
    }

    fn volume(&self) -> f32 {
        self.volume
    }

    fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 2.0);
    }

    fn increment_volume(&mut self) {
        self.set_volume(self.volume + VOLUME_STEP);
    }

    fn decrement_volume(&mut self) {
        self.set_volume(self.volume - VOLUME_STEP);
    }

    fn navigate_in_interactive_content(&mut self, nav: VlcPlayerNav) {
        self.last_nav = Some(nav);
    }

    fn jump_forward_extra_short(&mut self) {
        self.jump_by(JUMP_EXTRA_SHORT_SEC);
    }

    fn jump_forward_short(&mut self) {
        self.jump_by(JUMP_SHORT_SEC);
    }

    fn jump_forward_medium(&mut self) {
        self.jump_by(JUMP_MEDIUM_SEC);
    }

    fn jump_forward_long(&mut self) {
        self.jump_by(JUMP_LONG_SEC);
    }

    fn jump_backward_extra_short(&mut self) {
        self.jump_by(-JUMP_EXTRA_SHORT_SEC);
    }

    fn jump_backward_short(&mut self) {
        self.jump_by(-JUMP_SHORT_SEC);
    }

    fn jump_backward_medium(&mut self) {
        self.jump_by(-JUMP_MEDIUM_SEC);
    }

    fn jump_backward_long(&mut self) {
        self.jump_by(-JUMP_LONG_SEC);
    }

    fn increment_playback_rate(&mut self) {
        self.set_playback_rate(self.playback_rate + PLAYBACK_RATE_STEP);
    }

    fn decrement_playback_rate(&mut self) {
        self.set_playback_rate(self.playback_rate - PLAYBACK_RATE_STEP);
    }

    fn player_state(&self) -> VlcPlayerState {
        self.state
    }

    fn audio_delay(&self) -> VlcTick {
        self.audio_delay
    }

    fn set_audio_delay(&mut self, delay: VlcTick) {
        self.audio_delay = delay;
    }

    fn time(&self) -> VlcTick {
        self.time
    }

    fn set_time_fast(&mut self, time: VlcTick) {
        self.time = time.max(0);
    }

    fn playback_rate(&self) -> f32 {
        self.playback_rate
    }

    fn set_playback_rate(&mut self, rate: f32) {
        self.playback_rate = rate.clamp(MIN_PLAYBACK_RATE, MAX_PLAYBACK_RATE);
    }

    fn duration_of_current_media_item(&self) -> VlcTick {
        self.duration
    }

    fn path_of_current_media_item(&self) -> Option<&str> {
        self.path.as_deref()
    }

    fn name_of_current_media_item(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn selected_title(&self) -> Option<&VlcPlayerTitle> {
        self.selected_title.as_ref()
    }

    fn recordable(&self) -> bool {
        self.recordable
    }

    fn enable_recording(&self) -> bool {
        self.enable_recording
    }

    fn set_enable_recording(&mut self, enabled: bool) {
        self.enable_recording = enabled;
    }
}

/// Stateful in-memory play queue controller for standalone macOS AppleScript dispatch.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InMemoryPlayQueueController {
    pub items: Vec<OpenInputMetadata>,
    pub current_index: Option<usize>,
    pub playback_order: VlcPlaylistPlaybackOrder,
    pub playback_repeat: VlcPlaylistPlaybackRepeat,
}

impl PlayQueueController for InMemoryPlayQueueController {
    fn add_play_queue_items(&mut self, items: &[OpenInputMetadata]) {
        let was_empty = self.items.is_empty();
        self.items.extend(items.iter().cloned());
        if was_empty && !self.items.is_empty() {
            self.current_index = Some(0);
        }
    }

    fn play_previous_item(&mut self) {
        if self.items.is_empty() {
            self.current_index = None;
            return;
        }
        self.current_index = Some(match self.current_index {
            Some(0) | None => match self.playback_repeat {
                VlcPlaylistPlaybackRepeat::All => self.items.len() - 1,
                VlcPlaylistPlaybackRepeat::None | VlcPlaylistPlaybackRepeat::Current => 0,
            },
            Some(idx) => idx - 1,
        });
    }

    fn play_next_item(&mut self) {
        if self.items.is_empty() {
            self.current_index = None;
            return;
        }
        let last = self.items.len() - 1;
        self.current_index = Some(match self.current_index {
            None => 0,
            Some(idx) if idx >= last => match self.playback_repeat {
                VlcPlaylistPlaybackRepeat::All => 0,
                VlcPlaylistPlaybackRepeat::None | VlcPlaylistPlaybackRepeat::Current => last,
            },
            Some(idx) => idx + 1,
        });
    }

    fn playback_order(&self) -> VlcPlaylistPlaybackOrder {
        self.playback_order
    }

    fn set_playback_order(&mut self, order: VlcPlaylistPlaybackOrder) {
        self.playback_order = order;
    }

    fn playback_repeat(&self) -> VlcPlaylistPlaybackRepeat {
        self.playback_repeat
    }

    fn set_playback_repeat(&mut self, repeat: VlcPlaylistPlaybackRepeat) {
        self.playback_repeat = repeat;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new_app() -> ScriptApplication<InMemoryPlayerController, InMemoryPlayQueueController> {
        ScriptApplication::new(
            InMemoryPlayerController::default(),
            InMemoryPlayQueueController::default(),
        )
    }

    #[test]
    fn get_and_open_url_commands_enqueue_mrl() {
        let mut app = new_app();
        app.perform_get_url_command(Some("GetURL"), Some("file:///tmp/movie.mkv"));
        app.perform_get_url_command(Some("OpenURL"), Some("https://example.org/stream.m3u8"));
        app.perform_get_url_command(Some("OpenURL"), None);
        app.perform_get_url_command(Some("OtherCommand"), Some("file:///ignored.mp4"));

        assert_eq!(app.play_queue.items.len(), 2);
        assert_eq!(app.play_queue.items[0].mrl_string, "file:///tmp/movie.mkv");
        assert_eq!(
            app.play_queue.items[1].mrl_string,
            "https://example.org/stream.m3u8"
        );
        assert_eq!(app.play_queue.current_index, Some(0));
    }

    #[test]
    fn control_commands_dispatch_playback_nav_and_steps() {
        let mut app = new_app();
        app.play_queue.add_play_queue_items(&[
            OpenInputMetadata::new("one.mp4"),
            OpenInputMetadata::new("two.mp4"),
        ]);

        assert!(app.perform_control_command(None, None).is_ok());
        assert!(app.perform_control_command(Some(""), None).is_ok());

        app.perform_control_command(Some("play"), None).unwrap();
        assert!(app.playing());

        app.perform_control_command(Some("next"), None).unwrap();
        assert_eq!(app.play_queue.current_index, Some(1));
        app.perform_control_command(Some("previous"), None).unwrap();
        assert_eq!(app.play_queue.current_index, Some(0));

        app.perform_control_command(Some("fullscreen"), None).unwrap();
        assert!(app.script_fullscreen_mode());
        app.perform_control_command(Some("mute"), None).unwrap();
        assert!(app.muted());

        app.perform_control_command(Some("volumeDown"), None).unwrap();
        assert!((app.audio_volume() - 0.95).abs() < 1e-6);
        app.perform_control_command(Some("volumeUp"), None).unwrap();
        assert!((app.audio_volume() - 1.0).abs() < 1e-6);

        app.perform_control_command(Some("moveMenuFocusUp"), None).unwrap();
        assert_eq!(app.player.last_nav, Some(VlcPlayerNav::Up));
        app.perform_control_command(Some("menuActivatePopupMenu"), None)
            .unwrap();
        assert_eq!(app.player.last_nav, Some(VlcPlayerNav::Popup));
        app.perform_control_command(Some("menuActivateDiscRootMenu"), None)
            .unwrap();
        assert_eq!(app.player.last_nav, Some(VlcPlayerNav::Menu));

        app.perform_control_command(Some("stepForward"), Some("3"))
            .unwrap();
        assert_eq!(app.current_time(), 60);
        app.perform_control_command(Some("stepForward"), Some("1"))
            .unwrap();
        assert_eq!(app.current_time(), 63);
        app.perform_control_command(Some("stepBackward"), None)
            .unwrap();
        assert_eq!(app.current_time(), 53);
        app.perform_control_command(Some("stepForward"), Some("4"))
            .unwrap();
        assert_eq!(app.current_time(), 353);
        app.perform_control_command(Some("stepBackward"), Some("invalid"))
            .unwrap();
        assert_eq!(app.current_time(), 343);

        app.perform_control_command(Some("incrementPlaybackRate"), None)
            .unwrap();
        assert!((app.playback_rate() - 1.25).abs() < 1e-6);
        app.perform_control_command(Some("decrementPlaybackRate"), None)
            .unwrap();
        assert!((app.playback_rate() - 1.0).abs() < 1e-6);

        app.perform_control_command(Some("stop"), None).unwrap();
        assert!(!app.playing());
        assert_eq!(app.current_time(), 0);

        let err = app
            .perform_control_command(Some("nonExistentCommand"), None)
            .unwrap_err();
        assert_eq!(
            err,
            VlcError::Unsupported("Unhandled AppleScript command 'nonExistentCommand'".into())
        );
    }

    #[test]
    fn script_support_properties_and_tick_conversions() {
        let mut app = new_app();

        app.player.state = VlcPlayerState::Started;
        assert!(app.playing());
        app.player.state = VlcPlayerState::Paused;
        assert!(!app.playing());

        app.set_audio_desync(-250);
        assert_eq!(app.player.audio_delay(), vlc_tick_from_ms(-250));
        assert_eq!(app.audio_desync(), -250);

        app.set_current_time(42);
        assert_eq!(app.player.time(), vlc_tick_from_sec(42));
        assert_eq!(app.current_time(), 42);

        app.player.duration = vlc_tick_from_sec(125);
        assert_eq!(app.duration_of_current_item(), 125);

        app.player.path = Some("/Users/test/video.mp4".into());
        app.player.name = Some("video.mp4".into());
        assert_eq!(app.path_of_current_item(), Some("/Users/test/video.mp4"));
        assert_eq!(app.name_of_current_item(), Some("video.mp4"));

        assert!(!app.playback_shows_menu());
        app.player.selected_title = Some(VlcPlayerTitle {
            name: "Main Movie".into(),
            length: vlc_tick_from_sec(600),
            flags: VLC_PLAYER_TITLE_INTERACTIVE,
            chapter_count: 10,
        });
        assert!(!app.playback_shows_menu());
        app.player.selected_title = Some(VlcPlayerTitle {
            name: "Root Menu".into(),
            length: vlc_tick_from_sec(10),
            flags: VLC_PLAYER_TITLE_MENU | VLC_PLAYER_TITLE_INTERACTIVE,
            chapter_count: 0,
        });
        assert!(app.playback_shows_menu());

        app.player.recordable = true;
        assert!(app.recordable());
        app.set_recording_enabled(true);
        assert!(app.recording_enabled());

        app.set_shuffled_playback(true);
        assert!(app.shuffled_playback());
        app.set_shuffled_playback(false);
        assert!(!app.shuffled_playback());

        app.set_repeat_one(true);
        assert!(app.repeat_one());
        assert!(!app.repeat_all());
        app.set_repeat_one(false);
        assert!(!app.repeat_one());

        app.set_repeat_all(true);
        assert!(app.repeat_all());
        app.set_repeat_all(false);
        assert!(!app.repeat_all());
    }

    #[test]
    fn parse_objc_int_value_handles_whitespace_signs_and_overflow() {
        assert_eq!(parse_objc_int_value(""), 0);
        assert_eq!(parse_objc_int_value("   "), 0);
        assert_eq!(parse_objc_int_value("abc"), 0);
        assert_eq!(parse_objc_int_value("  +3abc"), 3);
        assert_eq!(parse_objc_int_value("  -42"), -42);
        assert_eq!(parse_objc_int_value("99999999999999"), i32::MAX);
        assert_eq!(parse_objc_int_value("-99999999999999"), i32::MIN);
    }
}
