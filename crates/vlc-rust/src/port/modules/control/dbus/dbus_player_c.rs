//! Pure-Rust port of `videolan/vlc` `modules/control/dbus/dbus_player.c`
//! (MPRIS v2.2 `org.mpris.MediaPlayer2.Player` D-Bus object handler).
//!
//! Upstream provenance:
//! - Source: `modules/control/dbus/dbus_player.c` (and declarations from `dbus_player.h` / `dbus_common.h`)
//! - Copyright © 2006-2011 Rafaël Carré, Mirsal Ennaime, The VideoLAN team, Alex Merry
//! - Upstream license: GPL-2.0-or-later (VLC core interfaces LGPL-2.1-or-later)

use std::collections::HashSet;

use crate::prelude::{CLOCK_FREQ, VLC_TICK_INVALID, VlcError, VlcMeta, VlcResult, VlcTick};

/// D-Bus object path exposed by VLC's MPRIS2 control module (`DBUS_MPRIS_OBJECT_PATH`).
pub const DBUS_MPRIS_OBJECT_PATH: &str = "/org/mpris/MediaPlayer2";

/// MPRIS2 Player D-Bus interface name (`DBUS_MPRIS_PLAYER_INTERFACE`).
pub const DBUS_MPRIS_PLAYER_INTERFACE: &str = "org.mpris.MediaPlayer2.Player";

/// Standard D-Bus Properties interface name (`DBUS_INTERFACE_PROPERTIES`).
pub const DBUS_INTERFACE_PROPERTIES: &str = "org.freedesktop.DBus.Properties";

/// Prefix for MPRIS playlist track object paths (`MPRIS_TRACKID_FORMAT`).
pub const MPRIS_TRACKID_PREFIX: &str = "/org/videolan/vlc/playlist/";

/// MPRIS `LoopStatus` string values.
pub const LOOP_STATUS_NONE: &str = "None";
pub const LOOP_STATUS_TRACK: &str = "Track";
pub const LOOP_STATUS_PLAYLIST: &str = "Playlist";

/// MPRIS `PlaybackStatus` string values.
pub const PLAYBACK_STATUS_STOPPED: &str = "Stopped";
pub const PLAYBACK_STATUS_PLAYING: &str = "Playing";
pub const PLAYBACK_STATUS_PAUSED: &str = "Paused";

/// Minimal playback rate (`INPUT_RATE_MIN` from `vlc_input.h`).
pub const INPUT_RATE_MIN: f64 = 0.03125;

/// Maximal playback rate (`INPUT_RATE_MAX` from `vlc_input.h`).
pub const INPUT_RATE_MAX: f64 = 31.25;

/// Player capability flags from `dbus_player.h`.
pub const PLAYER_CAPS_NONE: u32 = 0;
pub const PLAYER_CAN_GO_NEXT: u32 = 1 << 0;
pub const PLAYER_CAN_GO_PREVIOUS: u32 = 1 << 1;
pub const PLAYER_CAN_PAUSE: u32 = 1 << 2;
pub const PLAYER_CAN_PLAY: u32 = 1 << 3;
pub const PLAYER_CAN_SEEK: u32 = 1 << 4;
pub const PLAYER_CAN_PROVIDE_METADATA: u32 = 1 << 5;
pub const PLAYER_CAN_PROVIDE_POSITION: u32 = 1 << 6;
pub const PLAYER_CAN_REPEAT: u32 = 1 << 7;
pub const PLAYER_CAN_LOOP: u32 = 1 << 8;
pub const PLAYER_CAN_SHUFFLE: u32 = 1 << 9;
pub const PLAYER_CAN_CONTROL_RATE: u32 = 1 << 10;
pub const PLAYER_CAN_PLAY_BACKWARDS: u32 = 1 << 11;

/// Playback states from `dbus_common.h`.
pub const PLAYBACK_STATE_INVALID: i32 = -1;
pub const PLAYBACK_STATE_PLAYING: i32 = 0;
pub const PLAYBACK_STATE_PAUSED: i32 = 1;
pub const PLAYBACK_STATE_STOPPED: i32 = 2;

/// Convert a `VlcTick` to microseconds (`US_FROM_VLC_TICK`).
#[inline]
pub const fn us_from_vlc_tick(tick: VlcTick) -> i64 {
    tick / (CLOCK_FREQ / 1_000_000)
}

/// Convert microseconds to a `VlcTick` (`VLC_TICK_FROM_US`).
#[inline]
pub const fn vlc_tick_from_us(us: i64) -> VlcTick {
    us.saturating_mul(CLOCK_FREQ / 1_000_000)
}

/// Format an MPRIS playlist track object path from a 0-based playlist index.
pub fn format_mpris_trackid(index: usize) -> String {
    format!("{MPRIS_TRACKID_PREFIX}{index}")
}

/// Parse an MPRIS playlist track object path (`/org/videolan/vlc/playlist/<id>`).
///
/// Mirrors `sscanf(psz_trackid, MPRIS_TRACKID_FORMAT, &i_id) < 1`.
pub fn parse_mpris_trackid(track_id: &str) -> Option<usize> {
    let rest = track_id.strip_prefix(MPRIS_TRACKID_PREFIX)?;
    if rest.is_empty() || !rest.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let id_u64: u64 = rest.parse().ok()?;
    usize::try_from(id_u64).ok()
}

/// Result of dispatching a D-Bus message (`DBusHandlerResult`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DBusHandlerResult {
    Handled,
    NotYetHandled,
    NeedMemory,
}

/// Typed D-Bus wire value subset used by MPRIS2 Player marshalling/demarshalling.
#[derive(Debug, Clone, PartialEq)]
pub enum DBusValue {
    String(String),
    ObjectPath(String),
    Int64(i64),
    Double(f64),
    Boolean(bool),
    StringArray(Vec<String>),
    Dict(Vec<(String, DBusValue)>),
    Variant(String, Box<DBusValue>),
}

impl DBusValue {
    /// Returns the D-Bus type signature for this value.
    pub fn signature(&self) -> &str {
        match self {
            Self::String(_) => "s",
            Self::ObjectPath(_) => "o",
            Self::Int64(_) => "x",
            Self::Double(_) => "d",
            Self::Boolean(_) => "b",
            Self::StringArray(_) => "as",
            Self::Dict(_) => "a{sv}",
            Self::Variant(_, _) => "v",
        }
    }

    /// Unwraps one layer of `DBusValue::Variant`, returning `self` for non-variants.
    pub fn unwrap_variant(&self) -> &DBusValue {
        match self {
            Self::Variant(_, inner) => inner.as_ref(),
            other => other,
        }
    }

    /// Looks up a key in a `DBusValue::Dict`.
    pub fn dict_get(&self, key: &str) -> Option<&DBusValue> {
        match self {
            Self::Dict(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self.unwrap_variant() {
            Self::String(s) | Self::ObjectPath(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self.unwrap_variant() {
            Self::Int64(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self.unwrap_variant() {
            Self::Double(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self.unwrap_variant() {
            Self::Boolean(v) => Some(*v),
            _ => None,
        }
    }
}

/// Logical D-Bus message kind (`method_call`, `method_return`, or `signal`).
#[derive(Debug, Clone, PartialEq)]
pub enum DBusMessageKind {
    MethodCall {
        interface: String,
        member: String,
    },
    MethodReturn,
    Signal {
        path: String,
        interface: String,
        member: String,
    },
}

/// Pure-Rust representation of a `DBusMessage`.
#[derive(Debug, Clone, PartialEq)]
pub struct DBusMessage {
    pub kind: DBusMessageKind,
    pub args: Vec<DBusValue>,
}

impl DBusMessage {
    pub fn new_method_call(
        interface: impl Into<String>,
        member: impl Into<String>,
        args: Vec<DBusValue>,
    ) -> Self {
        Self {
            kind: DBusMessageKind::MethodCall {
                interface: interface.into(),
                member: member.into(),
            },
            args,
        }
    }

    pub fn new_method_return(args: Vec<DBusValue>) -> Self {
        Self {
            kind: DBusMessageKind::MethodReturn,
            args,
        }
    }

    pub fn new_signal(
        path: impl Into<String>,
        interface: impl Into<String>,
        member: impl Into<String>,
        args: Vec<DBusValue>,
    ) -> Self {
        Self {
            kind: DBusMessageKind::Signal {
                path: path.into(),
                interface: interface.into(),
                member: member.into(),
            },
            args,
        }
    }

    pub fn is_method_call(&self, interface: &str, member: &str) -> bool {
        matches!(
            &self.kind,
            DBusMessageKind::MethodCall {
                interface: iface,
                member: mem,
            } if iface == interface && mem == member
        )
    }
}

/// Pure-Rust D-Bus connection sink capturing outgoing replies and signals.
#[derive(Debug, Default, Clone)]
pub struct DBusConnection {
    messages: Vec<DBusMessage>,
    flushed_count: usize,
}

impl DBusConnection {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn send(&mut self, msg: DBusMessage) -> bool {
        self.messages.push(msg);
        true
    }

    pub fn flush(&mut self) {
        self.flushed_count = self.messages.len();
    }

    pub fn messages(&self) -> &[DBusMessage] {
        &self.messages
    }

    pub fn flushed_count(&self) -> usize {
        self.flushed_count
    }

    pub fn clear(&mut self) {
        self.messages.clear();
        self.flushed_count = 0;
    }
}

/// VLC player playback state (`enum vlc_player_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlayerState {
    #[default]
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

impl PlayerState {
    /// Converts to the MPRIS2 `PlaybackStatus` string.
    pub const fn to_mpris_status(self) -> &'static str {
        match self {
            Self::Started | Self::Playing => PLAYBACK_STATUS_PLAYING,
            Self::Paused => PLAYBACK_STATUS_PAUSED,
            Self::Stopped | Self::Stopping => PLAYBACK_STATUS_STOPPED,
        }
    }
}

/// VLC playlist playback order (`enum vlc_playlist_playback_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaybackOrder {
    #[default]
    Normal,
    Random,
}

/// VLC playlist repeat mode (`enum vlc_playlist_playback_repeat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaybackRepeat {
    #[default]
    None,
    Current,
    All,
}

impl PlaybackRepeat {
    /// Converts to the MPRIS2 `LoopStatus` string.
    pub const fn to_mpris_loop_status(self) -> &'static str {
        match self {
            Self::All => LOOP_STATUS_PLAYLIST,
            Self::Current => LOOP_STATUS_TRACK,
            Self::None => LOOP_STATUS_NONE,
        }
    }

    /// Parses an MPRIS2 `LoopStatus` string.
    pub fn from_mpris_loop_status(s: &str) -> Option<Self> {
        match s {
            LOOP_STATUS_NONE => Some(Self::None),
            LOOP_STATUS_TRACK => Some(Self::Current),
            LOOP_STATUS_PLAYLIST => Some(Self::All),
            _ => None,
        }
    }
}

/// Playlist entry backing `vlc_playlist_item_t` / `input_item_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistItem {
    pub mrl: String,
    pub meta: VlcMeta,
    pub length: VlcTick,
}

impl PlaylistItem {
    pub fn new(mrl: impl Into<String>) -> Self {
        Self {
            mrl: mrl.into(),
            meta: VlcMeta::new(),
            length: 0,
        }
    }
}

/// Backend interface mirroring the `vlc_playlist_*` / `vlc_player_*` calls in `dbus_player.c`.
pub trait MprisPlayerBackend {
    fn get_time(&self) -> VlcTick;
    fn set_time(&mut self, pos: VlcTick);
    fn jump_time(&mut self, delta: VlcTick);
    fn get_current_index(&self) -> Option<usize>;
    fn get_item(&self, index: usize) -> Option<&PlaylistItem>;
    fn playlist_count(&self) -> usize;
    fn has_next(&self) -> bool;
    fn has_prev(&self) -> bool;
    fn next(&mut self);
    fn prev(&mut self);
    fn stop(&mut self);
    fn pause(&mut self);
    fn is_paused(&self) -> bool;
    fn resume(&mut self);
    fn start(&mut self);
    fn toggle_pause(&mut self);
    fn insert_and_play(&mut self, mrl: &str);
    fn can_pause(&self) -> bool;
    fn can_seek(&self) -> bool;
    fn get_state(&self) -> PlayerState;
    fn get_rate(&self) -> f64;
    fn change_rate(&mut self, rate: f64);
    fn get_volume(&self) -> f64;
    fn set_volume(&mut self, volume: f64);
    fn get_playback_order(&self) -> PlaybackOrder;
    fn set_playback_order(&mut self, order: PlaybackOrder);
    fn get_playback_repeat(&self) -> PlaybackRepeat;
    fn set_playback_repeat(&mut self, repeat: PlaybackRepeat);
}

/// Concrete in-memory playlist/player implementation of `MprisPlayerBackend`.
#[derive(Debug, Clone)]
pub struct MprisPlayerState {
    pub items: Vec<PlaylistItem>,
    pub current_index: Option<usize>,
    pub state: PlayerState,
    pub time: VlcTick,
    pub rate: f64,
    pub volume: f64,
    pub playback_order: PlaybackOrder,
    pub playback_repeat: PlaybackRepeat,
    pub can_pause_flag: bool,
    pub can_seek_flag: bool,
}

impl Default for MprisPlayerState {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            current_index: None,
            state: PlayerState::Stopped,
            time: VLC_TICK_INVALID,
            rate: 1.0,
            volume: 1.0,
            playback_order: PlaybackOrder::Normal,
            playback_repeat: PlaybackRepeat::None,
            can_pause_flag: true,
            can_seek_flag: true,
        }
    }
}

impl MprisPlayerState {
    pub fn new() -> Self {
        Self::default()
    }
}

impl MprisPlayerBackend for MprisPlayerState {
    fn get_time(&self) -> VlcTick {
        self.time
    }

    fn set_time(&mut self, pos: VlcTick) {
        self.time = if pos < 0 { 0 } else { pos };
    }

    fn jump_time(&mut self, delta: VlcTick) {
        let base = if self.time == VLC_TICK_INVALID {
            0
        } else {
            self.time
        };
        let next = base.saturating_add(delta);
        self.time = if next < 0 { 0 } else { next };
    }

    fn get_current_index(&self) -> Option<usize> {
        self.current_index.filter(|&idx| idx < self.items.len())
    }

    fn get_item(&self, index: usize) -> Option<&PlaylistItem> {
        self.items.get(index)
    }

    fn playlist_count(&self) -> usize {
        self.items.len()
    }

    fn has_next(&self) -> bool {
        let Some(idx) = self.get_current_index() else {
            return !self.items.is_empty();
        };
        match self.playback_repeat {
            PlaybackRepeat::All => !self.items.is_empty(),
            PlaybackRepeat::Current | PlaybackRepeat::None => idx + 1 < self.items.len(),
        }
    }

    fn has_prev(&self) -> bool {
        let Some(idx) = self.get_current_index() else {
            return false;
        };
        match self.playback_repeat {
            PlaybackRepeat::All => !self.items.is_empty(),
            PlaybackRepeat::Current | PlaybackRepeat::None => idx > 0,
        }
    }

    fn next(&mut self) {
        if self.items.is_empty() {
            return;
        }
        let next_idx = match self.get_current_index() {
            Some(idx) if idx + 1 < self.items.len() => Some(idx + 1),
            Some(_) if self.playback_repeat == PlaybackRepeat::All => Some(0),
            None => Some(0),
            Some(_) => None,
        };
        if let Some(idx) = next_idx {
            self.current_index = Some(idx);
            self.time = 0;
            self.state = PlayerState::Playing;
        }
    }

    fn prev(&mut self) {
        if self.items.is_empty() {
            return;
        }
        let prev_idx = match self.get_current_index() {
            Some(idx) if idx > 0 => Some(idx - 1),
            Some(_) if self.playback_repeat == PlaybackRepeat::All => Some(self.items.len() - 1),
            _ => None,
        };
        if let Some(idx) = prev_idx {
            self.current_index = Some(idx);
            self.time = 0;
            self.state = PlayerState::Playing;
        }
    }

    fn stop(&mut self) {
        self.state = PlayerState::Stopped;
        self.time = VLC_TICK_INVALID;
    }

    fn pause(&mut self) {
        if matches!(self.state, PlayerState::Playing | PlayerState::Started) && self.can_pause_flag
        {
            self.state = PlayerState::Paused;
        }
    }

    fn is_paused(&self) -> bool {
        self.state == PlayerState::Paused
    }

    fn resume(&mut self) {
        if self.state == PlayerState::Paused {
            self.state = PlayerState::Playing;
        }
    }

    fn start(&mut self) {
        if !self.items.is_empty() {
            if self.get_current_index().is_none() {
                self.current_index = Some(0);
            }
            if self.time == VLC_TICK_INVALID {
                self.time = 0;
            }
            self.state = PlayerState::Playing;
        }
    }

    fn toggle_pause(&mut self) {
        match self.state {
            PlayerState::Paused => self.resume(),
            PlayerState::Playing | PlayerState::Started => self.pause(),
            PlayerState::Stopped | PlayerState::Stopping => self.start(),
        }
    }

    fn insert_and_play(&mut self, mrl: &str) {
        let count = self.items.len();
        self.items.push(PlaylistItem::new(mrl));
        self.current_index = Some(count);
        self.time = 0;
        self.state = PlayerState::Playing;
    }

    fn can_pause(&self) -> bool {
        self.can_pause_flag
    }

    fn can_seek(&self) -> bool {
        self.can_seek_flag
    }

    fn get_state(&self) -> PlayerState {
        self.state
    }

    fn get_rate(&self) -> f64 {
        self.rate
    }

    fn change_rate(&mut self, rate: f64) {
        if rate.is_finite() {
            self.rate = rate.clamp(INPUT_RATE_MIN, INPUT_RATE_MAX);
        }
    }

    fn get_volume(&self) -> f64 {
        self.volume
    }

    fn set_volume(&mut self, volume: f64) {
        self.volume = if volume.is_nan() || volume < 0.0 {
            0.0
        } else {
            volume
        };
    }

    fn get_playback_order(&self) -> PlaybackOrder {
        self.playback_order
    }

    fn set_playback_order(&mut self, order: PlaybackOrder) {
        self.playback_order = order;
    }

    fn get_playback_repeat(&self) -> PlaybackRepeat {
        self.playback_repeat
    }

    fn set_playback_repeat(&mut self, repeat: PlaybackRepeat) {
        self.playback_repeat = repeat;
    }
}

/// D-Bus interface module context (`intf_thread_t` / `intf_sys_t` fields used by `dbus_player.c`).
#[derive(Debug)]
pub struct DbusPlayerContext<B: MprisPlayerBackend = MprisPlayerState> {
    pub backend: B,
    pub conn: DBusConnection,
    pub dead: bool,
    pub player_caps: u32,
    pub playing_state: i32,
}

impl<B: MprisPlayerBackend> DbusPlayerContext<B> {
    pub fn new(backend: B) -> Self {
        Self {
            backend,
            conn: DBusConnection::new(),
            dead: false,
            player_caps: PLAYER_CAPS_NONE,
            playing_state: PLAYBACK_STATE_INVALID,
        }
    }
}

impl Default for DbusPlayerContext<MprisPlayerState> {
    fn default() -> Self {
        Self::new(MprisPlayerState::new())
    }
}

/// All 15 readable MPRIS2 Player property names and their D-Bus signatures.
pub const MPRIS_PLAYER_PROPERTIES: [(&str, &str); 15] = [
    ("Metadata", "a{sv}"),
    ("Position", "x"),
    ("PlaybackStatus", "s"),
    ("LoopStatus", "s"),
    ("Shuffle", "b"),
    ("Volume", "d"),
    ("Rate", "d"),
    ("MinimumRate", "d"),
    ("MaximumRate", "d"),
    ("CanControl", "b"),
    ("CanPlay", "b"),
    ("CanGoNext", "b"),
    ("CanGoPrevious", "b"),
    ("CanPause", "b"),
    ("CanSeek", "b"),
];

/// All 11 properties permitted in `PropertiesChanged` signals from `dbus_player.c`.
pub const MPRIS_CHANGED_PROPERTIES: [(&str, &str); 11] = [
    ("Metadata", "a{sv}"),
    ("PlaybackStatus", "s"),
    ("LoopStatus", "s"),
    ("Rate", "d"),
    ("Shuffle", "b"),
    ("Volume", "d"),
    ("CanSeek", "b"),
    ("CanPlay", "b"),
    ("CanPause", "b"),
    ("CanGoPrevious", "b"),
    ("CanGoNext", "b"),
];

/// Builds the MPRIS2 metadata dictionary (`a{sv}`) for a playlist item (`GetInputMeta`).
pub fn build_input_meta(index: usize, item: &PlaylistItem) -> DBusValue {
    let mut entries = Vec::new();
    entries.push((
        "mpris:trackid".to_string(),
        DBusValue::Variant(
            "o".to_string(),
            Box::new(DBusValue::ObjectPath(format_mpris_trackid(index))),
        ),
    ));
    if item.length > 0 {
        entries.push((
            "mpris:length".to_string(),
            DBusValue::Variant(
                "x".to_string(),
                Box::new(DBusValue::Int64(us_from_vlc_tick(item.length))),
            ),
        ));
    }
    if !item.mrl.is_empty() {
        entries.push((
            "xesam:url".to_string(),
            DBusValue::Variant(
                "s".to_string(),
                Box::new(DBusValue::String(item.mrl.clone())),
            ),
        ));
    }
    if let Some(title) = item.meta.get("title") {
        entries.push((
            "xesam:title".to_string(),
            DBusValue::Variant(
                "s".to_string(),
                Box::new(DBusValue::String(title.to_string())),
            ),
        ));
    }
    if let Some(artist) = item.meta.get("artist") {
        entries.push((
            "xesam:artist".to_string(),
            DBusValue::Variant(
                "as".to_string(),
                Box::new(DBusValue::StringArray(vec![artist.to_string()])),
            ),
        ));
    }
    if let Some(album) = item.meta.get("album") {
        entries.push((
            "xesam:album".to_string(),
            DBusValue::Variant(
                "s".to_string(),
                Box::new(DBusValue::String(album.to_string())),
            ),
        ));
    }
    if let Some(genre) = item.meta.get("genre") {
        entries.push((
            "xesam:genre".to_string(),
            DBusValue::Variant(
                "as".to_string(),
                Box::new(DBusValue::StringArray(vec![genre.to_string()])),
            ),
        ));
    }
    if let Some(art_url) = item.meta.get("artwork_url") {
        entries.push((
            "mpris:artUrl".to_string(),
            DBusValue::Variant(
                "s".to_string(),
                Box::new(DBusValue::String(art_url.to_string())),
            ),
        ));
    }
    if let Some(track_num) = item.meta.get("track_number") {
        if let Ok(n) = track_num.parse::<i64>() {
            entries.push((
                "xesam:trackNumber".to_string(),
                DBusValue::Variant("x".to_string(), Box::new(DBusValue::Int64(n))),
            ));
        }
    }
    DBusValue::Dict(entries)
}

fn marshal_position<B: MprisPlayerBackend>(backend: &B) -> DBusValue {
    let raw = backend.get_time();
    let pos_us = if raw == VLC_TICK_INVALID {
        0
    } else {
        us_from_vlc_tick(raw)
    };
    DBusValue::Int64(pos_us)
}

fn marshal_volume<B: MprisPlayerBackend>(backend: &B) -> DBusValue {
    let mut vol = backend.get_volume();
    if vol.is_nan() || vol < 0.0 {
        vol = 0.0;
    }
    DBusValue::Double(vol)
}

fn marshal_can_go_next<B: MprisPlayerBackend>(backend: &B) -> DBusValue {
    DBusValue::Boolean(backend.has_next())
}

fn marshal_can_go_previous<B: MprisPlayerBackend>(backend: &B) -> DBusValue {
    DBusValue::Boolean(backend.has_prev())
}

fn marshal_can_play<B: MprisPlayerBackend>(backend: &B) -> DBusValue {
    DBusValue::Boolean(backend.playlist_count() != 0)
}

fn marshal_can_pause<B: MprisPlayerBackend>(backend: &B) -> DBusValue {
    DBusValue::Boolean(backend.can_pause())
}

fn marshal_can_control() -> DBusValue {
    DBusValue::Boolean(true)
}

fn marshal_can_seek<B: MprisPlayerBackend>(backend: &B) -> DBusValue {
    DBusValue::Boolean(backend.can_seek())
}

fn marshal_shuffle<B: MprisPlayerBackend>(backend: &B) -> DBusValue {
    DBusValue::Boolean(backend.get_playback_order() == PlaybackOrder::Random)
}

fn marshal_playback_status<B: MprisPlayerBackend>(backend: &B) -> DBusValue {
    DBusValue::String(backend.get_state().to_mpris_status().to_string())
}

fn marshal_rate<B: MprisPlayerBackend>(backend: &B) -> DBusValue {
    DBusValue::Double(backend.get_rate())
}

fn marshal_minimum_rate() -> DBusValue {
    DBusValue::Double(INPUT_RATE_MIN)
}

fn marshal_maximum_rate() -> DBusValue {
    DBusValue::Double(INPUT_RATE_MAX)
}

fn marshal_loop_status<B: MprisPlayerBackend>(backend: &B) -> DBusValue {
    DBusValue::String(
        backend
            .get_playback_repeat()
            .to_mpris_loop_status()
            .to_string(),
    )
}

fn marshal_metadata<B: MprisPlayerBackend>(backend: &B) -> DBusValue {
    if let Some(id) = backend.get_current_index() {
        if let Some(item) = backend.get_item(id) {
            return build_input_meta(id, item);
        }
    }
    DBusValue::Dict(Vec::new())
}

/// Marshals any named MPRIS2 Player property into `(signature, DBusValue)`.
pub fn marshal_player_property<B: MprisPlayerBackend>(
    backend: &B,
    property_name: &str,
) -> Option<(&'static str, DBusValue)> {
    match property_name {
        "Metadata" => Some(("a{sv}", marshal_metadata(backend))),
        "Position" => Some(("x", marshal_position(backend))),
        "PlaybackStatus" => Some(("s", marshal_playback_status(backend))),
        "LoopStatus" => Some(("s", marshal_loop_status(backend))),
        "Shuffle" => Some(("b", marshal_shuffle(backend))),
        "Volume" => Some(("d", marshal_volume(backend))),
        "Rate" => Some(("d", marshal_rate(backend))),
        "MinimumRate" => Some(("d", marshal_minimum_rate())),
        "MaximumRate" => Some(("d", marshal_maximum_rate())),
        "CanControl" => Some(("b", marshal_can_control())),
        "CanPlay" => Some(("b", marshal_can_play(backend))),
        "CanGoNext" => Some(("b", marshal_can_go_next(backend))),
        "CanGoPrevious" => Some(("b", marshal_can_go_previous(backend))),
        "CanPause" => Some(("b", marshal_can_pause(backend))),
        "CanSeek" => Some(("b", marshal_can_seek(backend))),
        _ => None,
    }
}

fn send_reply(conn: &mut DBusConnection, args: Vec<DBusValue>) -> DBusHandlerResult {
    let msg = DBusMessage::new_method_return(args);
    if !conn.send(msg) {
        return DBusHandlerResult::NeedMemory;
    }
    conn.flush();
    DBusHandlerResult::Handled
}

fn set_position<B: MprisPlayerBackend>(
    ctx: &mut DbusPlayerContext<B>,
    from: &DBusMessage,
) -> DBusHandlerResult {
    let (Some(track_id), Some(pos_us)) = (
        from.args.first().and_then(|v| match v {
            DBusValue::ObjectPath(s) => Some(s.as_str()),
            _ => None,
        }),
        from.args.get(1).and_then(DBusValue::as_i64),
    ) else {
        return DBusHandlerResult::NotYetHandled;
    };

    let Some(id) = parse_mpris_trackid(track_id) else {
        return DBusHandlerResult::NotYetHandled;
    };

    if ctx.backend.get_current_index() == Some(id) {
        ctx.backend.set_time(vlc_tick_from_us(pos_us));
    }

    send_reply(&mut ctx.conn, Vec::new())
}

fn seek<B: MprisPlayerBackend>(
    ctx: &mut DbusPlayerContext<B>,
    from: &DBusMessage,
) -> DBusHandlerResult {
    let Some(step_us) = from.args.first().and_then(DBusValue::as_i64) else {
        return DBusHandlerResult::NotYetHandled;
    };

    ctx.backend.jump_time(vlc_tick_from_us(step_us));
    send_reply(&mut ctx.conn, Vec::new())
}

fn volume_set<B: MprisPlayerBackend>(
    ctx: &mut DbusPlayerContext<B>,
    value: &DBusValue,
) -> DBusHandlerResult {
    let Some(vol) = value.as_f64() else {
        return DBusHandlerResult::NotYetHandled;
    };
    let clamped = if vol.is_nan() || vol < 0.0 { 0.0 } else { vol };
    ctx.backend.set_volume(clamped);
    send_reply(&mut ctx.conn, Vec::new())
}

fn next_track<B: MprisPlayerBackend>(ctx: &mut DbusPlayerContext<B>) -> DBusHandlerResult {
    ctx.backend.next();
    send_reply(&mut ctx.conn, Vec::new())
}

fn prev_track<B: MprisPlayerBackend>(ctx: &mut DbusPlayerContext<B>) -> DBusHandlerResult {
    ctx.backend.prev();
    send_reply(&mut ctx.conn, Vec::new())
}

fn stop_playback<B: MprisPlayerBackend>(ctx: &mut DbusPlayerContext<B>) -> DBusHandlerResult {
    ctx.backend.stop();
    send_reply(&mut ctx.conn, Vec::new())
}

fn play<B: MprisPlayerBackend>(ctx: &mut DbusPlayerContext<B>) -> DBusHandlerResult {
    if ctx.backend.is_paused() {
        ctx.backend.resume();
    } else {
        ctx.backend.start();
    }
    send_reply(&mut ctx.conn, Vec::new())
}

fn pause<B: MprisPlayerBackend>(ctx: &mut DbusPlayerContext<B>) -> DBusHandlerResult {
    ctx.backend.pause();
    send_reply(&mut ctx.conn, Vec::new())
}

fn play_pause<B: MprisPlayerBackend>(ctx: &mut DbusPlayerContext<B>) -> DBusHandlerResult {
    ctx.backend.toggle_pause();
    send_reply(&mut ctx.conn, Vec::new())
}

fn open_uri<B: MprisPlayerBackend>(
    ctx: &mut DbusPlayerContext<B>,
    from: &DBusMessage,
) -> DBusHandlerResult {
    let Some(mrl) = from.args.first().and_then(|v| match v {
        DBusValue::String(s) => Some(s.as_str()),
        _ => None,
    }) else {
        return DBusHandlerResult::NotYetHandled;
    };

    ctx.backend.insert_and_play(mrl);
    send_reply(&mut ctx.conn, Vec::new())
}

fn shuffle_set<B: MprisPlayerBackend>(
    ctx: &mut DbusPlayerContext<B>,
    value: &DBusValue,
) -> DBusHandlerResult {
    let Some(shuffle) = value.as_bool() else {
        return DBusHandlerResult::NotYetHandled;
    };
    let order = if shuffle {
        PlaybackOrder::Random
    } else {
        PlaybackOrder::Normal
    };
    ctx.backend.set_playback_order(order);
    send_reply(&mut ctx.conn, Vec::new())
}

fn rate_set<B: MprisPlayerBackend>(
    ctx: &mut DbusPlayerContext<B>,
    value: &DBusValue,
) -> DBusHandlerResult {
    let Some(rate) = value.as_f64() else {
        return DBusHandlerResult::NotYetHandled;
    };
    ctx.backend.change_rate(rate);
    send_reply(&mut ctx.conn, Vec::new())
}

fn loop_status_set<B: MprisPlayerBackend>(
    ctx: &mut DbusPlayerContext<B>,
    value: &DBusValue,
) -> DBusHandlerResult {
    let Some(loop_status) = value.as_str() else {
        return DBusHandlerResult::NotYetHandled;
    };
    let Some(repeat_mode) = PlaybackRepeat::from_mpris_loop_status(loop_status) else {
        return DBusHandlerResult::NotYetHandled;
    };
    ctx.backend.set_playback_repeat(repeat_mode);
    send_reply(&mut ctx.conn, Vec::new())
}

fn get_property<B: MprisPlayerBackend>(
    ctx: &mut DbusPlayerContext<B>,
    from: &DBusMessage,
) -> DBusHandlerResult {
    let (Some(interface_name), Some(property_name)) = (
        from.args.first().and_then(DBusValue::as_str),
        from.args.get(1).and_then(DBusValue::as_str),
    ) else {
        return DBusHandlerResult::NotYetHandled;
    };

    if interface_name != DBUS_MPRIS_PLAYER_INTERFACE {
        return DBusHandlerResult::NotYetHandled;
    }

    let Some((signature, value)) = marshal_player_property(&ctx.backend, property_name) else {
        return DBusHandlerResult::NotYetHandled;
    };

    send_reply(
        &mut ctx.conn,
        vec![DBusValue::Variant(signature.to_string(), Box::new(value))],
    )
}

fn set_property<B: MprisPlayerBackend>(
    ctx: &mut DbusPlayerContext<B>,
    from: &DBusMessage,
) -> DBusHandlerResult {
    let (Some(_interface_name), Some(property_name), Some(value)) = (
        from.args.first().and_then(DBusValue::as_str),
        from.args.get(1).and_then(DBusValue::as_str),
        from.args.get(2),
    ) else {
        return DBusHandlerResult::NotYetHandled;
    };

    match property_name {
        "LoopStatus" => loop_status_set(ctx, value),
        "Shuffle" => shuffle_set(ctx, value),
        "Volume" => volume_set(ctx, value),
        "Rate" => rate_set(ctx, value),
        _ => DBusHandlerResult::NotYetHandled,
    }
}

fn get_all_properties<B: MprisPlayerBackend>(
    ctx: &mut DbusPlayerContext<B>,
    from: &DBusMessage,
) -> DBusHandlerResult {
    if from.args.first().and_then(DBusValue::as_str).is_none() {
        return DBusHandlerResult::NotYetHandled;
    }

    let mut dict = Vec::with_capacity(MPRIS_PLAYER_PROPERTIES.len());
    for &(prop, sig) in &MPRIS_PLAYER_PROPERTIES {
        if let Some((_, val)) = marshal_player_property(&ctx.backend, prop) {
            dict.push((
                prop.to_string(),
                DBusValue::Variant(sig.to_string(), Box::new(val)),
            ));
        }
    }

    send_reply(&mut ctx.conn, vec![DBusValue::Dict(dict)])
}

/// Dispatches incoming D-Bus method calls for `org.mpris.MediaPlayer2.Player`
/// and `org.freedesktop.DBus.Properties` (`handle_player` in `dbus_player.c`).
pub fn handle_player<B: MprisPlayerBackend>(
    ctx: &mut DbusPlayerContext<B>,
    from: &DBusMessage,
) -> DBusHandlerResult {
    if from.is_method_call(DBUS_INTERFACE_PROPERTIES, "Get") {
        get_property(ctx, from)
    } else if from.is_method_call(DBUS_INTERFACE_PROPERTIES, "Set") {
        set_property(ctx, from)
    } else if from.is_method_call(DBUS_INTERFACE_PROPERTIES, "GetAll") {
        get_all_properties(ctx, from)
    } else if from.is_method_call(DBUS_MPRIS_PLAYER_INTERFACE, "Previous") {
        prev_track(ctx)
    } else if from.is_method_call(DBUS_MPRIS_PLAYER_INTERFACE, "Next") {
        next_track(ctx)
    } else if from.is_method_call(DBUS_MPRIS_PLAYER_INTERFACE, "Stop") {
        stop_playback(ctx)
    } else if from.is_method_call(DBUS_MPRIS_PLAYER_INTERFACE, "Seek") {
        seek(ctx, from)
    } else if from.is_method_call(DBUS_MPRIS_PLAYER_INTERFACE, "Play") {
        play(ctx)
    } else if from.is_method_call(DBUS_MPRIS_PLAYER_INTERFACE, "Pause") {
        pause(ctx)
    } else if from.is_method_call(DBUS_MPRIS_PLAYER_INTERFACE, "PlayPause") {
        play_pause(ctx)
    } else if from.is_method_call(DBUS_MPRIS_PLAYER_INTERFACE, "OpenUri") {
        open_uri(ctx, from)
    } else if from.is_method_call(DBUS_MPRIS_PLAYER_INTERFACE, "SetPosition") {
        set_position(ctx, from)
    } else {
        DBusHandlerResult::NotYetHandled
    }
}

fn seeked_signal<B: MprisPlayerBackend>(ctx: &mut DbusPlayerContext<B>) -> DBusHandlerResult {
    let raw_pos = ctx.backend.get_time();
    let pos_us = if raw_pos == VLC_TICK_INVALID {
        0
    } else {
        us_from_vlc_tick(raw_pos)
    };

    let msg = DBusMessage::new_signal(
        DBUS_MPRIS_OBJECT_PATH,
        DBUS_MPRIS_PLAYER_INTERFACE,
        "Seeked",
        vec![DBusValue::Int64(pos_us)],
    );
    if !ctx.conn.send(msg) {
        return DBusHandlerResult::NeedMemory;
    }
    ctx.conn.flush();
    DBusHandlerResult::Handled
}

/// Emits the MPRIS2 `Seeked` signal unless the interface is marked dead (`SeekedEmit`).
pub fn seeked_emit<B: MprisPlayerBackend>(ctx: &mut DbusPlayerContext<B>) -> VlcResult<()> {
    if ctx.dead {
        return Ok(());
    }
    match seeked_signal(ctx) {
        DBusHandlerResult::Handled => Ok(()),
        DBusHandlerResult::NeedMemory => Err(VlcError::NoMem),
        DBusHandlerResult::NotYetHandled => {
            Err(VlcError::Generic("Seeked signal rejected".to_string()))
        }
    }
}

fn properties_changed_signal<B: MprisPlayerBackend>(
    ctx: &mut DbusPlayerContext<B>,
    changed_properties: &HashSet<String>,
) -> DBusHandlerResult {
    let mut changed_dict = Vec::with_capacity(changed_properties.len());
    for prop in changed_properties {
        let Some(&(name, sig)) = MPRIS_CHANGED_PROPERTIES.iter().find(|&&(n, _)| n == prop) else {
            return DBusHandlerResult::NotYetHandled;
        };
        let Some((_, value)) = marshal_player_property(&ctx.backend, name) else {
            return DBusHandlerResult::NotYetHandled;
        };
        changed_dict.push((
            name.to_string(),
            DBusValue::Variant(sig.to_string(), Box::new(value)),
        ));
    }

    let msg = DBusMessage::new_signal(
        DBUS_MPRIS_OBJECT_PATH,
        DBUS_INTERFACE_PROPERTIES,
        "PropertiesChanged",
        vec![
            DBusValue::String(DBUS_MPRIS_PLAYER_INTERFACE.to_string()),
            DBusValue::Dict(changed_dict),
            DBusValue::StringArray(Vec::new()),
        ],
    );
    if !ctx.conn.send(msg) {
        return DBusHandlerResult::NeedMemory;
    }
    ctx.conn.flush();
    DBusHandlerResult::Handled
}

/// Emits `org.freedesktop.DBus.Properties.PropertiesChanged` unless marked dead
/// (`PlayerPropertiesChangedEmit`).
pub fn player_properties_changed_emit<B: MprisPlayerBackend>(
    ctx: &mut DbusPlayerContext<B>,
    changed_properties: &HashSet<String>,
) -> VlcResult<()> {
    if ctx.dead {
        return Ok(());
    }
    match properties_changed_signal(ctx, changed_properties) {
        DBusHandlerResult::Handled => Ok(()),
        DBusHandlerResult::NeedMemory => Err(VlcError::NoMem),
        DBusHandlerResult::NotYetHandled => Err(VlcError::InvalidArg(
            "unsupported player property in PropertiesChanged".to_string(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_trackid_parsing_and_rate_bounds() {
        assert_eq!(format_mpris_trackid(42), "/org/videolan/vlc/playlist/42");
        assert_eq!(parse_mpris_trackid("/org/videolan/vlc/playlist/0"), Some(0));
        assert_eq!(
            parse_mpris_trackid("/org/videolan/vlc/playlist/123"),
            Some(123)
        );
        assert_eq!(parse_mpris_trackid("/org/videolan/vlc/playlist/"), None);
        assert_eq!(parse_mpris_trackid("/org/videolan/vlc/playlist/12a"), None);
        assert_eq!(parse_mpris_trackid("/wrong/prefix/1"), None);

        assert!((INPUT_RATE_MIN - 0.03125).abs() < f64::EPSILON);
        assert!((INPUT_RATE_MAX - 31.25).abs() < f64::EPSILON);
        assert_eq!(us_from_vlc_tick(vlc_tick_from_us(1_500_000)), 1_500_000);
    }

    #[test]
    fn test_playback_controls_open_uri_and_set_position() {
        let mut ctx = DbusPlayerContext::default();

        // OpenUri inserts item at index 0 and starts playing.
        let open_msg = DBusMessage::new_method_call(
            DBUS_MPRIS_PLAYER_INTERFACE,
            "OpenUri",
            vec![DBusValue::String("file:///media/song.flac".to_string())],
        );
        assert_eq!(handle_player(&mut ctx, &open_msg), DBusHandlerResult::Handled);
        assert_eq!(ctx.backend.playlist_count(), 1);
        assert_eq!(ctx.backend.get_current_index(), Some(0));
        assert_eq!(ctx.backend.get_state(), PlayerState::Playing);

        // SetPosition with matching track ID seeks; mismatched track ID leaves time unchanged.
        let set_pos_match = DBusMessage::new_method_call(
            DBUS_MPRIS_PLAYER_INTERFACE,
            "SetPosition",
            vec![
                DBusValue::ObjectPath(format_mpris_trackid(0)),
                DBusValue::Int64(2_500_000),
            ],
        );
        assert_eq!(
            handle_player(&mut ctx, &set_pos_match),
            DBusHandlerResult::Handled
        );
        assert_eq!(ctx.backend.get_time(), vlc_tick_from_us(2_500_000));

        let set_pos_mismatch = DBusMessage::new_method_call(
            DBUS_MPRIS_PLAYER_INTERFACE,
            "SetPosition",
            vec![
                DBusValue::ObjectPath(format_mpris_trackid(9)),
                DBusValue::Int64(9_000_000),
            ],
        );
        assert_eq!(
            handle_player(&mut ctx, &set_pos_mismatch),
            DBusHandlerResult::Handled
        );
        assert_eq!(ctx.backend.get_time(), vlc_tick_from_us(2_500_000));

        // Seek relative +500ms and PlayPause toggle.
        let seek_msg = DBusMessage::new_method_call(
            DBUS_MPRIS_PLAYER_INTERFACE,
            "Seek",
            vec![DBusValue::Int64(500_000)],
        );
        assert_eq!(handle_player(&mut ctx, &seek_msg), DBusHandlerResult::Handled);
        assert_eq!(ctx.backend.get_time(), vlc_tick_from_us(3_000_000));

        let toggle_msg =
            DBusMessage::new_method_call(DBUS_MPRIS_PLAYER_INTERFACE, "PlayPause", vec![]);
        assert_eq!(
            handle_player(&mut ctx, &toggle_msg),
            DBusHandlerResult::Handled
        );
        assert_eq!(ctx.backend.get_state(), PlayerState::Paused);
    }

    #[test]
    fn test_properties_get_set_and_get_all() {
        let mut ctx = DbusPlayerContext::default();
        let mut item = PlaylistItem::new("https://example.org/track.opus");
        item.length = vlc_tick_from_us(120_000_000);
        item.meta.set("title", "Example Track");
        item.meta.set("artist", "VLC Band");
        ctx.backend.items.push(item);
        ctx.backend.current_index = Some(0);
        ctx.backend.state = PlayerState::Playing;

        // Set LoopStatus, Shuffle, Volume (negative clamped to 0), Rate.
        let set_loop = DBusMessage::new_method_call(
            DBUS_INTERFACE_PROPERTIES,
            "Set",
            vec![
                DBusValue::String(DBUS_MPRIS_PLAYER_INTERFACE.to_string()),
                DBusValue::String("LoopStatus".to_string()),
                DBusValue::Variant(
                    "s".to_string(),
                    Box::new(DBusValue::String(LOOP_STATUS_PLAYLIST.to_string())),
                ),
            ],
        );
        assert_eq!(handle_player(&mut ctx, &set_loop), DBusHandlerResult::Handled);
        assert_eq!(ctx.backend.get_playback_repeat(), PlaybackRepeat::All);

        let set_vol = DBusMessage::new_method_call(
            DBUS_INTERFACE_PROPERTIES,
            "Set",
            vec![
                DBusValue::String(DBUS_MPRIS_PLAYER_INTERFACE.to_string()),
                DBusValue::String("Volume".to_string()),
                DBusValue::Variant("d".to_string(), Box::new(DBusValue::Double(-0.5))),
            ],
        );
        assert_eq!(handle_player(&mut ctx, &set_vol), DBusHandlerResult::Handled);
        assert_eq!(ctx.backend.get_volume(), 0.0);

        let set_shuffle = DBusMessage::new_method_call(
            DBUS_INTERFACE_PROPERTIES,
            "Set",
            vec![
                DBusValue::String(DBUS_MPRIS_PLAYER_INTERFACE.to_string()),
                DBusValue::String("Shuffle".to_string()),
                DBusValue::Variant("b".to_string(), Box::new(DBusValue::Boolean(true))),
            ],
        );
        assert_eq!(
            handle_player(&mut ctx, &set_shuffle),
            DBusHandlerResult::Handled
        );
        assert_eq!(ctx.backend.get_playback_order(), PlaybackOrder::Random);

        let set_rate = DBusMessage::new_method_call(
            DBUS_INTERFACE_PROPERTIES,
            "Set",
            vec![
                DBusValue::String(DBUS_MPRIS_PLAYER_INTERFACE.to_string()),
                DBusValue::String("Rate".to_string()),
                DBusValue::Variant("d".to_string(), Box::new(DBusValue::Double(2.0))),
            ],
        );
        assert_eq!(handle_player(&mut ctx, &set_rate), DBusHandlerResult::Handled);
        assert_eq!(ctx.backend.get_rate(), 2.0);

        let get_rate = DBusMessage::new_method_call(
            DBUS_INTERFACE_PROPERTIES,
            "Get",
            vec![
                DBusValue::String(DBUS_MPRIS_PLAYER_INTERFACE.to_string()),
                DBusValue::String("Rate".to_string()),
            ],
        );
        assert_eq!(handle_player(&mut ctx, &get_rate), DBusHandlerResult::Handled);
        assert_eq!(
            ctx.conn
                .messages()
                .last()
                .and_then(|m| m.args.first())
                .and_then(DBusValue::as_f64),
            Some(2.0)
        );

        // GetAll returns all 15 MPRIS2 Player properties.
        ctx.conn.clear();
        let get_all = DBusMessage::new_method_call(
            DBUS_INTERFACE_PROPERTIES,
            "GetAll",
            vec![DBusValue::String(DBUS_MPRIS_PLAYER_INTERFACE.to_string())],
        );
        assert_eq!(handle_player(&mut ctx, &get_all), DBusHandlerResult::Handled);
        let reply = ctx.conn.messages().last().expect("GetAll reply");
        let dict = &reply.args[0];
        assert_eq!(dict.dict_get("PlaybackStatus").and_then(DBusValue::as_str), Some("Playing"));
        assert_eq!(dict.dict_get("LoopStatus").and_then(DBusValue::as_str), Some("Playlist"));
        assert_eq!(dict.dict_get("Shuffle").and_then(DBusValue::as_bool), Some(true));
        assert_eq!(dict.dict_get("Volume").and_then(DBusValue::as_f64), Some(0.0));
        assert_eq!(dict.dict_get("Position").and_then(DBusValue::as_i64), Some(0));
        let meta = dict
            .dict_get("Metadata")
            .expect("Metadata")
            .unwrap_variant();
        assert_eq!(
            meta.dict_get("xesam:title").and_then(DBusValue::as_str),
            Some("Example Track")
        );
    }

    #[test]
    fn test_signals_and_dead_guard() {
        let mut ctx = DbusPlayerContext::default();
        ctx.backend.time = vlc_tick_from_us(42_000);
        seeked_emit(&mut ctx).expect("SeekedEmit succeeds");
        assert_eq!(ctx.conn.messages().len(), 1);
        assert_eq!(
            ctx.conn.messages()[0].kind,
            DBusMessageKind::Signal {
                path: DBUS_MPRIS_OBJECT_PATH.to_string(),
                interface: DBUS_MPRIS_PLAYER_INTERFACE.to_string(),
                member: "Seeked".to_string(),
            }
        );
        assert_eq!(ctx.conn.messages()[0].args, vec![DBusValue::Int64(42_000)]);

        let mut changed = HashSet::new();
        changed.insert("PlaybackStatus".to_string());
        changed.insert("Volume".to_string());
        player_properties_changed_emit(&mut ctx, &changed).expect("PropertiesChangedEmit");
        assert_eq!(ctx.conn.messages().len(), 2);

        // Unsupported changed property returns InvalidArg.
        let mut invalid = HashSet::new();
        invalid.insert("Position".to_string());
        assert!(player_properties_changed_emit(&mut ctx, &invalid).is_err());

        // When dead == true, emits become no-ops.
        ctx.conn.clear();
        ctx.dead = true;
        seeked_emit(&mut ctx).expect("dead SeekedEmit no-op");
        player_properties_changed_emit(&mut ctx, &changed).expect("dead PropertiesChangedEmit");
        assert!(ctx.conn.messages().is_empty());
    }
}
