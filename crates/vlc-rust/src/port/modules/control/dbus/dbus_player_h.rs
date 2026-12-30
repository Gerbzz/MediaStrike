//! Pure-Rust port of `videolan/vlc` `modules/control/dbus/dbus_player.h`
//! (D-Bus control module, MPRIS v2.2 Player object interface).
//!
//! Provenance:
//! - Upstream file: `modules/control/dbus/dbus_player.h`
//! - Upstream copyright:
//!   - Copyright (C) 2006-2008 Rafaël Carré
//!   - Copyright (C) 2007-2010 Mirsal Ennaime
//!   - Copyright (C) 2009-2010 The VideoLAN team
//! - License: GNU General Public License as published by the Free Software Foundation;
//!   either version 2 of the License, or (at your option) any later version (GPL-2.0-or-later).

use std::collections::BTreeMap;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign};

use crate::prelude::*;

/// MPRIS v2.2 Player D-Bus interface name (`DBUS_MPRIS_PLAYER_INTERFACE`).
pub const DBUS_MPRIS_PLAYER_INTERFACE: &str = "org.mpris.MediaPlayer2.Player";

/// Standard D-Bus Properties interface name used by `handle_player`.
pub const DBUS_INTERFACE_PROPERTIES: &str = "org.freedesktop.DBus.Properties";

/// MPRIS object path (`DBUS_MPRIS_OBJECT_PATH` from `dbus_common.h`).
pub const DBUS_MPRIS_OBJECT_PATH: &str = "/org/mpris/MediaPlayer2";

/// Loop status string when neither track repeat nor playlist loop is active (`LOOP_STATUS_NONE`).
pub const LOOP_STATUS_NONE: &str = "None";

/// Loop status string when repeating the current track (`LOOP_STATUS_TRACK`).
pub const LOOP_STATUS_TRACK: &str = "Track";

/// Loop status string when looping the playlist (`LOOP_STATUS_PLAYLIST`).
pub const LOOP_STATUS_PLAYLIST: &str = "Playlist";

/// Playback status string when playback is stopped (`PLAYBACK_STATUS_STOPPED`).
pub const PLAYBACK_STATUS_STOPPED: &str = "Stopped";

/// Playback status string when playback is active (`PLAYBACK_STATUS_PLAYING`).
pub const PLAYBACK_STATUS_PLAYING: &str = "Playing";

/// Playback status string when playback is paused (`PLAYBACK_STATUS_PAUSED`).
pub const PLAYBACK_STATUS_PAUSED: &str = "Paused";

/// Player capability bitmask: no capabilities (`PLAYER_CAPS_NONE`).
pub const PLAYER_CAPS_NONE: u32 = 0;
/// Player capability bitmask: can advance to next track (`PLAYER_CAN_GO_NEXT`).
pub const PLAYER_CAN_GO_NEXT: u32 = 1 << 0;
/// Player capability bitmask: can return to previous track (`PLAYER_CAN_GO_PREVIOUS`).
pub const PLAYER_CAN_GO_PREVIOUS: u32 = 1 << 1;
/// Player capability bitmask: can pause playback (`PLAYER_CAN_PAUSE`).
pub const PLAYER_CAN_PAUSE: u32 = 1 << 2;
/// Player capability bitmask: can start/resume playback (`PLAYER_CAN_PLAY`).
pub const PLAYER_CAN_PLAY: u32 = 1 << 3;
/// Player capability bitmask: can seek within media (`PLAYER_CAN_SEEK`).
pub const PLAYER_CAN_SEEK: u32 = 1 << 4;
/// Player capability bitmask: can provide track metadata (`PLAYER_CAN_PROVIDE_METADATA`).
pub const PLAYER_CAN_PROVIDE_METADATA: u32 = 1 << 5;
/// Player capability bitmask: can report playback position (`PLAYER_CAN_PROVIDE_POSITION`).
pub const PLAYER_CAN_PROVIDE_POSITION: u32 = 1 << 6;
/// Player capability bitmask: can toggle single-track repeat (`PLAYER_CAN_REPEAT`).
pub const PLAYER_CAN_REPEAT: u32 = 1 << 7;
/// Player capability bitmask: can toggle playlist loop (`PLAYER_CAN_LOOP`).
pub const PLAYER_CAN_LOOP: u32 = 1 << 8;
/// Player capability bitmask: can toggle shuffle (`PLAYER_CAN_SHUFFLE`).
pub const PLAYER_CAN_SHUFFLE: u32 = 1 << 9;
/// Player capability bitmask: can control playback rate (`PLAYER_CAN_CONTROL_RATE`).
pub const PLAYER_CAN_CONTROL_RATE: u32 = 1 << 10;
/// Player capability bitmask: can play backwards (`PLAYER_CAN_PLAY_BACKWARDS`).
pub const PLAYER_CAN_PLAY_BACKWARDS: u32 = 1 << 11;

const ALL_PLAYER_CAPS_MASK: u32 = PLAYER_CAN_GO_NEXT
    | PLAYER_CAN_GO_PREVIOUS
    | PLAYER_CAN_PAUSE
    | PLAYER_CAN_PLAY
    | PLAYER_CAN_SEEK
    | PLAYER_CAN_PROVIDE_METADATA
    | PLAYER_CAN_PROVIDE_POSITION
    | PLAYER_CAN_REPEAT
    | PLAYER_CAN_LOOP
    | PLAYER_CAN_SHUFFLE
    | PLAYER_CAN_CONTROL_RATE
    | PLAYER_CAN_PLAY_BACKWARDS;

/// Bitflag wrapper for MPRIS player capabilities from `dbus_player.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct PlayerCaps(pub u32);

impl PlayerCaps {
    pub const NONE: Self = Self(PLAYER_CAPS_NONE);
    pub const CAN_GO_NEXT: Self = Self(PLAYER_CAN_GO_NEXT);
    pub const CAN_GO_PREVIOUS: Self = Self(PLAYER_CAN_GO_PREVIOUS);
    pub const CAN_PAUSE: Self = Self(PLAYER_CAN_PAUSE);
    pub const CAN_PLAY: Self = Self(PLAYER_CAN_PLAY);
    pub const CAN_SEEK: Self = Self(PLAYER_CAN_SEEK);
    pub const CAN_PROVIDE_METADATA: Self = Self(PLAYER_CAN_PROVIDE_METADATA);
    pub const CAN_PROVIDE_POSITION: Self = Self(PLAYER_CAN_PROVIDE_POSITION);
    pub const CAN_REPEAT: Self = Self(PLAYER_CAN_REPEAT);
    pub const CAN_LOOP: Self = Self(PLAYER_CAN_LOOP);
    pub const CAN_SHUFFLE: Self = Self(PLAYER_CAN_SHUFFLE);
    pub const CAN_CONTROL_RATE: Self = Self(PLAYER_CAN_CONTROL_RATE);
    pub const CAN_PLAY_BACKWARDS: Self = Self(PLAYER_CAN_PLAY_BACKWARDS);

    /// Returns the raw bitmask value.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Constructs `PlayerCaps` masking out unknown capability bits.
    pub const fn from_bits_truncate(bits: u32) -> Self {
        Self(bits & ALL_PLAYER_CAPS_MASK)
    }

    /// Returns `true` if no capability flags are set.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Returns `true` if all flags in `other` are set in `self`.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    /// Sets all flags in `other`.
    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    /// Clears all flags in `other`.
    pub fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }
}

impl BitOr for PlayerCaps {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for PlayerCaps {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for PlayerCaps {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for PlayerCaps {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

/// MPRIS `LoopStatus` enumeration.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LoopStatus {
    #[default]
    None,
    Track,
    Playlist,
}

impl LoopStatus {
    /// Returns the MPRIS wire string for this loop status.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => LOOP_STATUS_NONE,
            Self::Track => LOOP_STATUS_TRACK,
            Self::Playlist => LOOP_STATUS_PLAYLIST,
        }
    }

    /// Parses an MPRIS `LoopStatus` string.
    pub fn parse(value: &str) -> VlcResult<Self> {
        match value {
            LOOP_STATUS_NONE => Ok(Self::None),
            LOOP_STATUS_TRACK => Ok(Self::Track),
            LOOP_STATUS_PLAYLIST => Ok(Self::Playlist),
            other => Err(VlcError::InvalidArg(format!(
                "invalid MPRIS LoopStatus: {other:?}"
            ))),
        }
    }
}

/// MPRIS `PlaybackStatus` enumeration.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaybackStatus {
    #[default]
    Stopped,
    Playing,
    Paused,
}

impl PlaybackStatus {
    /// Returns the MPRIS wire string for this playback status.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Stopped => PLAYBACK_STATUS_STOPPED,
            Self::Playing => PLAYBACK_STATUS_PLAYING,
            Self::Paused => PLAYBACK_STATUS_PAUSED,
        }
    }

    /// Parses an MPRIS `PlaybackStatus` string.
    pub fn parse(value: &str) -> VlcResult<Self> {
        match value {
            PLAYBACK_STATUS_STOPPED => Ok(Self::Stopped),
            PLAYBACK_STATUS_PLAYING => Ok(Self::Playing),
            PLAYBACK_STATUS_PAUSED => Ok(Self::Paused),
            other => Err(VlcError::InvalidArg(format!(
                "invalid MPRIS PlaybackStatus: {other:?}"
            ))),
        }
    }
}

/// Result returned by D-Bus message dispatch (`DBusHandlerResult`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DBusHandlerResult {
    Handled,
    NotYetHandled,
    NeedMemory,
}

/// Lightweight pure-Rust representation of a D-Bus method call or signal message.
#[derive(Debug, Clone, PartialEq)]
pub struct DbusMessage {
    pub path: String,
    pub interface: String,
    pub member: String,
    pub args: Vec<VlcValue>,
}

impl DbusMessage {
    /// Creates a new D-Bus method-call message.
    pub fn method_call(
        interface: impl Into<String>,
        member: impl Into<String>,
        args: Vec<VlcValue>,
    ) -> Self {
        Self {
            path: DBUS_MPRIS_OBJECT_PATH.to_string(),
            interface: interface.into(),
            member: member.into(),
            args,
        }
    }

    /// Creates a new D-Bus signal message.
    pub fn signal(
        path: impl Into<String>,
        interface: impl Into<String>,
        member: impl Into<String>,
        args: Vec<VlcValue>,
    ) -> Self {
        Self {
            path: path.into(),
            interface: interface.into(),
            member: member.into(),
            args,
        }
    }

    /// Matches the message's `(interface, member)` pair (like `dbus_message_is_method_call`).
    pub fn is_method_call(&self, interface: &str, method: &str) -> bool {
        self.interface == interface && self.member == method
    }
}

/// Outgoing reply / signal sink modelling `DBusConnection`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DbusConnection {
    pub emitted_signals: Vec<DbusMessage>,
    pub sent_replies: Vec<Vec<VlcValue>>,
}

impl DbusConnection {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn send_signal(&mut self, msg: DbusMessage) {
        self.emitted_signals.push(msg);
    }

    pub fn send_reply(&mut self, values: Vec<VlcValue>) {
        self.sent_replies.push(values);
    }
}

/// Snapshot of an `input_item_t` passed to `PlayerMetadataChangedEmit` / `TrackChangedEmit`.
#[derive(Debug, Clone, PartialEq)]
pub struct InputItemRef {
    pub track_id: String,
    pub uri: String,
    pub meta: VlcMeta,
    pub duration: VlcTick,
}

impl InputItemRef {
    pub fn new(track_id: impl Into<String>, uri: impl Into<String>) -> Self {
        Self {
            track_id: track_id.into(),
            uri: uri.into(),
            meta: VlcMeta::new(),
            duration: VLC_TICK_INVALID,
        }
    }
}

/// Pure-Rust representation of `intf_thread_t` / `intf_sys_t` player state for MPRIS v2.2.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerIntfState {
    pub dead: bool,
    pub can_play_flag: bool,
    pub has_next: bool,
    pub has_prev: bool,
    pub can_pause: bool,
    pub can_seek: bool,
    pub can_control_rate: bool,
    pub playlist_len: usize,
    pub player_caps: PlayerCaps,
    pub playback_status: PlaybackStatus,
    pub loop_status: LoopStatus,
    pub shuffle: bool,
    pub rate: f64,
    pub min_rate: f64,
    pub max_rate: f64,
    pub volume: f64,
    pub position: VlcTick,
    pub current_item: Option<InputItemRef>,
    pub conn: DbusConnection,
}

impl Default for PlayerIntfState {
    fn default() -> Self {
        Self {
            dead: false,
            can_play_flag: false,
            has_next: false,
            has_prev: false,
            can_pause: false,
            can_seek: false,
            can_control_rate: true,
            playlist_len: 0,
            player_caps: PlayerCaps::NONE,
            playback_status: PlaybackStatus::Stopped,
            loop_status: LoopStatus::None,
            shuffle: false,
            rate: 1.0,
            min_rate: 0.03125,
            max_rate: 64.0,
            volume: 1.0,
            position: VLC_TICK_INVALID,
            current_item: None,
            conn: DbusConnection::new(),
        }
    }
}

impl PlayerIntfState {
    /// Returns the player's current position in microseconds as required by MPRIS v2.2.
    pub fn position_us(&self) -> i64 {
        if self.position == VLC_TICK_INVALID {
            0
        } else {
            // VlcTick is microsecond-resolution (`CLOCK_FREQ = 1_000_000`).
            ((self.position as i128 * 1_000_000) / CLOCK_FREQ as i128) as i64
        }
    }
}

/// Handles incoming D-Bus messages targeting `org.mpris.MediaPlayer2.Player`
/// or `org.freedesktop.DBus.Properties` (`handle_player` in `dbus_player.h`).
pub fn handle_player(
    conn: &mut DbusConnection,
    from: &DbusMessage,
    intf: &mut PlayerIntfState,
) -> DBusHandlerResult {
    if from.is_method_call(DBUS_INTERFACE_PROPERTIES, "Get") {
        let Some(VlcValue::String(iface)) = from.args.first() else {
            return DBusHandlerResult::NotYetHandled;
        };
        let Some(VlcValue::String(prop)) = from.args.get(1) else {
            return DBusHandlerResult::NotYetHandled;
        };
        if iface != DBUS_MPRIS_PLAYER_INTERFACE {
            return DBusHandlerResult::NotYetHandled;
        }
        return match read_player_property(intf, prop) {
            Some(val) => {
                conn.send_reply(vec![val]);
                DBusHandlerResult::Handled
            }
            None => DBusHandlerResult::NotYetHandled,
        };
    }

    if from.is_method_call(DBUS_INTERFACE_PROPERTIES, "Set") {
        let Some(VlcValue::String(iface)) = from.args.first() else {
            return DBusHandlerResult::NotYetHandled;
        };
        let Some(VlcValue::String(prop)) = from.args.get(1) else {
            return DBusHandlerResult::NotYetHandled;
        };
        let Some(val) = from.args.get(2) else {
            return DBusHandlerResult::NotYetHandled;
        };
        if iface != DBUS_MPRIS_PLAYER_INTERFACE {
            return DBusHandlerResult::NotYetHandled;
        }
        if write_player_property(intf, prop, val).is_ok() {
            conn.send_reply(Vec::new());
            return DBusHandlerResult::Handled;
        }
        return DBusHandlerResult::NotYetHandled;
    }

    if from.is_method_call(DBUS_INTERFACE_PROPERTIES, "GetAll") {
        let Some(VlcValue::String(iface)) = from.args.first() else {
            return DBusHandlerResult::NotYetHandled;
        };
        if iface != DBUS_MPRIS_PLAYER_INTERFACE {
            return DBusHandlerResult::NotYetHandled;
        }
        conn.send_reply(vec![
            VlcValue::String(intf.playback_status.as_str().to_string()),
            VlcValue::String(intf.loop_status.as_str().to_string()),
            VlcValue::Bool(intf.shuffle),
            VlcValue::Float(intf.volume as f32),
            VlcValue::Float(intf.rate as f32),
            VlcValue::Int(intf.position_us()),
            VlcValue::Bool(true),
            VlcValue::Bool(intf.player_caps.contains(PlayerCaps::CAN_PLAY)),
            VlcValue::Bool(intf.player_caps.contains(PlayerCaps::CAN_GO_NEXT)),
            VlcValue::Bool(intf.player_caps.contains(PlayerCaps::CAN_GO_PREVIOUS)),
            VlcValue::Bool(intf.player_caps.contains(PlayerCaps::CAN_PAUSE)),
            VlcValue::Bool(intf.player_caps.contains(PlayerCaps::CAN_SEEK)),
        ]);
        return DBusHandlerResult::Handled;
    }

    if from.is_method_call(DBUS_MPRIS_PLAYER_INTERFACE, "Play") {
        if intf.player_caps.contains(PlayerCaps::CAN_PLAY) || intf.current_item.is_some() {
            intf.playback_status = PlaybackStatus::Playing;
            update_player_caps(intf);
        }
        conn.send_reply(Vec::new());
        return DBusHandlerResult::Handled;
    }

    if from.is_method_call(DBUS_MPRIS_PLAYER_INTERFACE, "Pause") {
        if intf.player_caps.contains(PlayerCaps::CAN_PAUSE)
            && intf.playback_status == PlaybackStatus::Playing
        {
            intf.playback_status = PlaybackStatus::Paused;
            update_player_caps(intf);
        }
        conn.send_reply(Vec::new());
        return DBusHandlerResult::Handled;
    }

    if from.is_method_call(DBUS_MPRIS_PLAYER_INTERFACE, "PlayPause") {
        match intf.playback_status {
            PlaybackStatus::Playing if intf.player_caps.contains(PlayerCaps::CAN_PAUSE) => {
                intf.playback_status = PlaybackStatus::Paused;
            }
            PlaybackStatus::Paused | PlaybackStatus::Stopped
                if intf.player_caps.contains(PlayerCaps::CAN_PLAY)
                    || intf.current_item.is_some() =>
            {
                intf.playback_status = PlaybackStatus::Playing;
            }
            _ => {}
        }
        update_player_caps(intf);
        conn.send_reply(Vec::new());
        return DBusHandlerResult::Handled;
    }

    if from.is_method_call(DBUS_MPRIS_PLAYER_INTERFACE, "Stop") {
        intf.playback_status = PlaybackStatus::Stopped;
        intf.position = VLC_TICK_INVALID;
        update_player_caps(intf);
        conn.send_reply(Vec::new());
        return DBusHandlerResult::Handled;
    }

    if from.is_method_call(DBUS_MPRIS_PLAYER_INTERFACE, "Seek") {
        let Some(VlcValue::Int(offset_us)) = from.args.first() else {
            return DBusHandlerResult::NotYetHandled;
        };
        if intf.player_caps.contains(PlayerCaps::CAN_SEEK) {
            let base = if intf.position == VLC_TICK_INVALID {
                0
            } else {
                intf.position
            };
            intf.position = base.saturating_add(*offset_us).max(0);
        }
        conn.send_reply(Vec::new());
        return DBusHandlerResult::Handled;
    }

    if from.is_method_call(DBUS_MPRIS_PLAYER_INTERFACE, "SetPosition") {
        let Some(VlcValue::String(track_id)) = from.args.first() else {
            return DBusHandlerResult::NotYetHandled;
        };
        let Some(VlcValue::Int(pos_us)) = from.args.get(1) else {
            return DBusHandlerResult::NotYetHandled;
        };
        if *pos_us >= 0
            && intf
                .current_item
                .as_ref()
                .is_some_and(|item| item.track_id == *track_id)
        {
            intf.position = *pos_us;
        }
        conn.send_reply(Vec::new());
        return DBusHandlerResult::Handled;
    }

    if from.is_method_call(DBUS_MPRIS_PLAYER_INTERFACE, "OpenUri") {
        let Some(VlcValue::String(uri)) = from.args.first() else {
            return DBusHandlerResult::NotYetHandled;
        };
        intf.current_item = Some(InputItemRef::new("/org/videolan/vlc/playlist/0", uri.clone()));
        intf.playback_status = PlaybackStatus::Playing;
        intf.position = 0;
        update_player_caps(intf);
        conn.send_reply(Vec::new());
        return DBusHandlerResult::Handled;
    }

    if from.is_method_call(DBUS_MPRIS_PLAYER_INTERFACE, "Next")
        || from.is_method_call(DBUS_MPRIS_PLAYER_INTERFACE, "Previous")
    {
        conn.send_reply(Vec::new());
        return DBusHandlerResult::Handled;
    }

    DBusHandlerResult::NotYetHandled
}

fn read_player_property(intf: &PlayerIntfState, prop: &str) -> Option<VlcValue> {
    match prop {
        "PlaybackStatus" => Some(VlcValue::String(
            intf.playback_status.as_str().to_string(),
        )),
        "LoopStatus" => Some(VlcValue::String(intf.loop_status.as_str().to_string())),
        "Shuffle" => Some(VlcValue::Bool(intf.shuffle)),
        "Rate" => Some(VlcValue::Float(intf.rate as f32)),
        "MinimumRate" => Some(VlcValue::Float(intf.min_rate as f32)),
        "MaximumRate" => Some(VlcValue::Float(intf.max_rate as f32)),
        "Volume" => Some(VlcValue::Float(intf.volume as f32)),
        "Position" => Some(VlcValue::Int(intf.position_us())),
        "CanControl" => Some(VlcValue::Bool(true)),
        "CanPlay" => Some(VlcValue::Bool(
            intf.player_caps.contains(PlayerCaps::CAN_PLAY),
        )),
        "CanPause" => Some(VlcValue::Bool(
            intf.player_caps.contains(PlayerCaps::CAN_PAUSE),
        )),
        "CanGoNext" => Some(VlcValue::Bool(
            intf.player_caps.contains(PlayerCaps::CAN_GO_NEXT),
        )),
        "CanGoPrevious" => Some(VlcValue::Bool(
            intf.player_caps.contains(PlayerCaps::CAN_GO_PREVIOUS),
        )),
        "CanSeek" => Some(VlcValue::Bool(
            intf.player_caps.contains(PlayerCaps::CAN_SEEK),
        )),
        _ => None,
    }
}

fn write_player_property(
    intf: &mut PlayerIntfState,
    prop: &str,
    value: &VlcValue,
) -> VlcResult<()> {
    match (prop, value) {
        ("LoopStatus", VlcValue::String(s)) => {
            intf.loop_status = LoopStatus::parse(s)?;
            Ok(())
        }
        ("Shuffle", VlcValue::Bool(b)) => {
            intf.shuffle = *b;
            Ok(())
        }
        ("Rate", VlcValue::Float(r)) => {
            let rate = f64::from(*r);
            if rate >= intf.min_rate && rate <= intf.max_rate && rate > 0.0 {
                intf.rate = rate;
                Ok(())
            } else {
                Err(VlcError::InvalidArg("Rate out of bounds".into()))
            }
        }
        ("Volume", VlcValue::Float(v)) => {
            intf.volume = f64::from(*v).max(0.0);
            Ok(())
        }
        _ => Err(VlcError::Unsupported(format!(
            "property {prop} is read-only or invalid type"
        ))),
    }
}

/// Emits a `PropertiesChanged` signal containing `PlaybackStatus`
/// (`PlayerStatusChangedEmit` in `dbus_player.h`).
pub fn player_status_changed_emit(intf: &mut PlayerIntfState) -> VlcResult<()> {
    let mut changed = BTreeMap::new();
    changed.insert(
        "PlaybackStatus".to_string(),
        VlcValue::String(intf.playback_status.as_str().to_string()),
    );
    player_properties_changed_emit(intf, &changed)
}

/// Emits a `PropertiesChanged` signal for player capabilities
/// (`PlayerCapsChangedEmit` in `dbus_player.h`).
pub fn player_caps_changed_emit(intf: &mut PlayerIntfState) -> VlcResult<()> {
    let mut changed = BTreeMap::new();
    changed.insert(
        "CanPlay".to_string(),
        VlcValue::Bool(intf.player_caps.contains(PlayerCaps::CAN_PLAY)),
    );
    changed.insert(
        "CanPause".to_string(),
        VlcValue::Bool(intf.player_caps.contains(PlayerCaps::CAN_PAUSE)),
    );
    changed.insert(
        "CanGoNext".to_string(),
        VlcValue::Bool(intf.player_caps.contains(PlayerCaps::CAN_GO_NEXT)),
    );
    changed.insert(
        "CanGoPrevious".to_string(),
        VlcValue::Bool(intf.player_caps.contains(PlayerCaps::CAN_GO_PREVIOUS)),
    );
    changed.insert(
        "CanSeek".to_string(),
        VlcValue::Bool(intf.player_caps.contains(PlayerCaps::CAN_SEEK)),
    );
    player_properties_changed_emit(intf, &changed)
}

/// Emits a `PropertiesChanged` signal for `Metadata`
/// (`PlayerMetadataChangedEmit` in `dbus_player.h`).
pub fn player_metadata_changed_emit(
    intf: &mut PlayerIntfState,
    item: Option<&InputItemRef>,
) -> VlcResult<()> {
    if intf.dead {
        return Ok(());
    }
    let track_id = item
        .map(|i| i.track_id.clone())
        .or_else(|| intf.current_item.as_ref().map(|i| i.track_id.clone()))
        .unwrap_or_default();
    let mut changed = BTreeMap::new();
    changed.insert("Metadata".to_string(), VlcValue::String(track_id));
    player_properties_changed_emit(intf, &changed)
}

/// Emits track change metadata updates (`TrackChangedEmit` in `dbus_player.h`).
pub fn track_changed_emit(
    intf: &mut PlayerIntfState,
    item: Option<&InputItemRef>,
) -> VlcResult<()> {
    player_metadata_changed_emit(intf, item)
}

/// Emits the MPRIS `Seeked` signal carrying the current position in microseconds
/// (`SeekedEmit` in `dbus_player.h`).
pub fn seeked_emit(intf: &mut PlayerIntfState) -> VlcResult<()> {
    if intf.dead {
        return Ok(());
    }
    let pos_us = intf.position_us();
    intf.conn.send_signal(DbusMessage::signal(
        DBUS_MPRIS_OBJECT_PATH,
        DBUS_MPRIS_PLAYER_INTERFACE,
        "Seeked",
        vec![VlcValue::Int(pos_us)],
    ));
    Ok(())
}

/// Emits `org.freedesktop.DBus.Properties.PropertiesChanged` for the specified
/// MPRIS Player properties (`PlayerPropertiesChangedEmit` in `dbus_player.h`).
pub fn player_properties_changed_emit(
    intf: &mut PlayerIntfState,
    changed_properties: &BTreeMap<String, VlcValue>,
) -> VlcResult<()> {
    if intf.dead {
        return Ok(());
    }

    let mut args = vec![VlcValue::String(DBUS_MPRIS_PLAYER_INTERFACE.to_string())];
    for (key, val) in changed_properties {
        if !is_emittable_player_property(key) {
            return Err(VlcError::InvalidArg(format!(
                "unsupported MPRIS Player property for PropertiesChanged: {key}"
            )));
        }
        args.push(VlcValue::String(key.clone()));
        args.push(val.clone());
    }

    intf.conn.send_signal(DbusMessage::signal(
        DBUS_MPRIS_OBJECT_PATH,
        DBUS_INTERFACE_PROPERTIES,
        "PropertiesChanged",
        args,
    ));
    Ok(())
}

fn is_emittable_player_property(name: &str) -> bool {
    matches!(
        name,
        "Metadata"
            | "PlaybackStatus"
            | "LoopStatus"
            | "Rate"
            | "Shuffle"
            | "Volume"
            | "CanSeek"
            | "CanPlay"
            | "CanPause"
            | "CanGoPrevious"
            | "CanGoNext"
    )
}

/// Recomputes `intf.player_caps` from current player and playlist state
/// (`UpdatePlayerCaps` in `dbus_player.h`).
pub fn update_player_caps(intf: &mut PlayerIntfState) {
    let mut caps = PlayerCaps::NONE;

    if intf.can_play_flag || intf.playlist_len > 0 || intf.current_item.is_some() {
        caps.insert(PlayerCaps::CAN_PLAY);
    }
    if intf.can_pause && intf.current_item.is_some() {
        caps.insert(PlayerCaps::CAN_PAUSE);
    }
    if intf.can_seek && intf.current_item.is_some() {
        caps.insert(PlayerCaps::CAN_SEEK);
    }
    if intf.has_next {
        caps.insert(PlayerCaps::CAN_GO_NEXT);
    }
    if intf.has_prev {
        caps.insert(PlayerCaps::CAN_GO_PREVIOUS);
    }
    if intf.current_item.is_some() {
        caps.insert(PlayerCaps::CAN_PROVIDE_METADATA);
        caps.insert(PlayerCaps::CAN_PROVIDE_POSITION);
    }
    if intf.playlist_len > 0 {
        caps.insert(PlayerCaps::CAN_REPEAT);
        caps.insert(PlayerCaps::CAN_LOOP);
        caps.insert(PlayerCaps::CAN_SHUFFLE);
    }
    if intf.can_control_rate {
        caps.insert(PlayerCaps::CAN_CONTROL_RATE);
    }

    intf.player_caps = caps;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_capability_bitflags_match_upstream() {
        assert_eq!(
            DBUS_MPRIS_PLAYER_INTERFACE,
            "org.mpris.MediaPlayer2.Player"
        );
        assert_eq!(LOOP_STATUS_NONE, "None");
        assert_eq!(LOOP_STATUS_TRACK, "Track");
        assert_eq!(LOOP_STATUS_PLAYLIST, "Playlist");
        assert_eq!(PLAYBACK_STATUS_STOPPED, "Stopped");
        assert_eq!(PLAYBACK_STATUS_PLAYING, "Playing");
        assert_eq!(PLAYBACK_STATUS_PAUSED, "Paused");

        assert_eq!(PLAYER_CAPS_NONE, 0);
        assert_eq!(PLAYER_CAN_GO_NEXT, 1);
        assert_eq!(PLAYER_CAN_PLAY_BACKWARDS, 1 << 11);

        let caps = PlayerCaps::CAN_PLAY | PlayerCaps::CAN_SEEK | PlayerCaps::CAN_PAUSE;
        assert!(caps.contains(PlayerCaps::CAN_PLAY));
        assert!(caps.contains(PlayerCaps::CAN_SEEK));
        assert!(!caps.contains(PlayerCaps::CAN_SHUFFLE));
    }

    #[test]
    fn status_parsing_and_update_player_caps() {
        assert_eq!(LoopStatus::parse("Playlist"), Ok(LoopStatus::Playlist));
        assert!(LoopStatus::parse("Invalid").is_err());
        assert_eq!(
            PlaybackStatus::parse("Playing"),
            Ok(PlaybackStatus::Playing)
        );
        assert!(PlaybackStatus::parse("Buffering").is_err());

        let mut state = PlayerIntfState {
            can_pause: true,
            can_seek: true,
            has_next: true,
            playlist_len: 3,
            current_item: Some(InputItemRef::new(
                "/org/videolan/vlc/playlist/1",
                "file:///media/song.flac",
            )),
            ..Default::default()
        };
        update_player_caps(&mut state);

        assert!(state.player_caps.contains(PlayerCaps::CAN_PLAY));
        assert!(state.player_caps.contains(PlayerCaps::CAN_PAUSE));
        assert!(state.player_caps.contains(PlayerCaps::CAN_SEEK));
        assert!(state.player_caps.contains(PlayerCaps::CAN_GO_NEXT));
        assert!(!state.player_caps.contains(PlayerCaps::CAN_GO_PREVIOUS));
        assert!(state.player_caps.contains(PlayerCaps::CAN_SHUFFLE));
    }

    #[test]
    fn handle_player_properties_and_playback_methods() {
        let mut conn = DbusConnection::new();
        let mut state = PlayerIntfState {
            can_pause: true,
            can_seek: true,
            playlist_len: 1,
            current_item: Some(InputItemRef::new(
                "/org/videolan/vlc/playlist/0",
                "file:///media/clip.mkv",
            )),
            ..Default::default()
        };
        update_player_caps(&mut state);

        let play_msg = DbusMessage::method_call(DBUS_MPRIS_PLAYER_INTERFACE, "Play", vec![]);
        assert_eq!(
            handle_player(&mut conn, &play_msg, &mut state),
            DBusHandlerResult::Handled
        );
        assert_eq!(state.playback_status, PlaybackStatus::Playing);

        let seek_msg = DbusMessage::method_call(
            DBUS_MPRIS_PLAYER_INTERFACE,
            "Seek",
            vec![VlcValue::Int(2_500_000)],
        );
        assert_eq!(
            handle_player(&mut conn, &seek_msg, &mut state),
            DBusHandlerResult::Handled
        );
        assert_eq!(state.position_us(), 2_500_000);

        let get_msg = DbusMessage::method_call(
            DBUS_INTERFACE_PROPERTIES,
            "Get",
            vec![
                VlcValue::String(DBUS_MPRIS_PLAYER_INTERFACE.to_string()),
                VlcValue::String("PlaybackStatus".to_string()),
            ],
        );
        assert_eq!(
            handle_player(&mut conn, &get_msg, &mut state),
            DBusHandlerResult::Handled
        );
        assert_eq!(
            conn.sent_replies.last(),
            Some(&vec![VlcValue::String("Playing".to_string())])
        );
    }

    #[test]
    fn emit_signals_respect_dead_flag_and_validate_properties() {
        let mut state = PlayerIntfState {
            position: 42_000,
            playback_status: PlaybackStatus::Paused,
            ..Default::default()
        };

        assert_eq!(seeked_emit(&mut state), Ok(()));
        assert_eq!(state.conn.emitted_signals.len(), 1);
        assert_eq!(state.conn.emitted_signals[0].member, "Seeked");
        assert_eq!(
            state.conn.emitted_signals[0].args,
            vec![VlcValue::Int(42_000)]
        );

        assert_eq!(player_status_changed_emit(&mut state), Ok(()));
        assert_eq!(state.conn.emitted_signals.len(), 2);

        let mut bad_props = BTreeMap::new();
        bad_props.insert("UnknownProp".to_string(), VlcValue::Bool(true));
        assert!(player_properties_changed_emit(&mut state, &bad_props).is_err());

        state.dead = true;
        assert_eq!(seeked_emit(&mut state), Ok(()));
        assert_eq!(state.conn.emitted_signals.len(), 2);
    }
}
