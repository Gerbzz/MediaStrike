//! Pure-Rust port of `videolan/vlc` `modules/control/dbus/dbus_common.h`.
//!
//! Common types, constants, D-Bus message/property marshalling helpers, and
//! MPRIS playback/signal definitions for the VLC D-Bus control module.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` (`modules/control/dbus/dbus_common.h`)
//! - Copyright (C) 2006-2008 Rafaël Carré
//! - Copyright (C) 2007-2010 Mirsal Ennaime
//! - Copyright (C) 2009-2010 The VideoLAN team
//! - Copyright (C) 2013 Alex Merry
//! - License: GPL-2.0-or-later

#![allow(dead_code)]

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;
use std::sync::Mutex;

/// Object path exposed by VLC's MPRIS2 D-Bus interface (`DBUS_MPRIS_OBJECT_PATH`).
pub const DBUS_MPRIS_OBJECT_PATH: &str = "/org/mpris/MediaPlayer2";

/// Prefix for MPRIS playlist track object paths (`MPRIS_TRACKID_FORMAT`).
pub const MPRIS_TRACKID_PREFIX: &str = "/org/videolan/vlc/playlist/";

/// Formats a playlist item identifier as an MPRIS track object path
/// (`/org/videolan/vlc/playlist/<id>`, matching `MPRIS_TRACKID_FORMAT`).
pub fn format_mpris_trackid(track_id: u64) -> String {
    format!("{MPRIS_TRACKID_PREFIX}{track_id}")
}

/// Parses an MPRIS track object path formatted with [`format_mpris_trackid`].
pub fn parse_mpris_trackid(object_path: &str) -> Option<u64> {
    object_path
        .strip_prefix(MPRIS_TRACKID_PREFIX)?
        .parse::<u64>()
        .ok()
}

/// Result returned by D-Bus method and signal handlers (`DBusHandlerResult`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DbusHandlerResult {
    Handled,
    NotYetHandled,
    NeedMemory,
}

/// Kind of D-Bus message (`DBUS_MESSAGE_TYPE_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DbusMessageKind {
    MethodCall,
    MethodReturn,
    Signal,
    Error,
}

/// Typed D-Bus value corresponding to the basic and container types used by
/// `ADD_STRING`, `ADD_DOUBLE`, `ADD_BOOL`, `ADD_INT32`, `ADD_INT64`, `ADD_BYTE`,
/// `GetInputMeta`, `AddProperty`, and `DemarshalSetPropertyValue`.
#[derive(Debug, Clone, PartialEq)]
pub enum DbusValue {
    String(String),
    Double(f64),
    Boolean(bool),
    Int32(i32),
    Int64(i64),
    Byte(u8),
    ObjectPath(String),
    Variant(Box<DbusValue>),
    Array(Vec<DbusValue>),
    Dict(Vec<(String, DbusValue)>),
}

impl DbusValue {
    /// Returns the D-Bus type signature string for this value.
    pub fn signature(&self) -> &'static str {
        match self {
            Self::String(_) => "s",
            Self::Double(_) => "d",
            Self::Boolean(_) => "b",
            Self::Int32(_) => "i",
            Self::Int64(_) => "x",
            Self::Byte(_) => "y",
            Self::ObjectPath(_) => "o",
            Self::Variant(_) => "v",
            Self::Array(_) => "av",
            Self::Dict(_) => "a{sv}",
        }
    }

    /// Unwraps one layer of `DbusValue::Variant` if present, otherwise returns self.
    pub fn unwrap_variant(&self) -> &DbusValue {
        match self {
            Self::Variant(inner) => inner.as_ref(),
            other => other,
        }
    }
}

/// Append/marshal cursor mirroring `DBusMessageIter` for `OUT_ARGUMENTS`,
/// `DBUS_ADD`, and `ADD_*` helpers.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DbusMessageIter {
    pub values: Vec<DbusValue>,
}

impl DbusMessageIter {
    /// Creates an empty argument iterator.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a raw `DbusValue` (`DBUS_ADD`).
    pub fn append_value(&mut self, value: DbusValue) {
        self.values.push(value);
    }

    /// Appends a UTF-8 string (`ADD_STRING`).
    pub fn add_string(&mut self, value: impl Into<String>) {
        self.values.push(DbusValue::String(value.into()));
    }

    /// Appends an IEEE-754 double (`ADD_DOUBLE`).
    pub fn add_double(&mut self, value: f64) {
        self.values.push(DbusValue::Double(value));
    }

    /// Appends a boolean (`ADD_BOOL`).
    pub fn add_bool(&mut self, value: bool) {
        self.values.push(DbusValue::Boolean(value));
    }

    /// Appends a signed 32-bit integer (`ADD_INT32`).
    pub fn add_int32(&mut self, value: i32) {
        self.values.push(DbusValue::Int32(value));
    }

    /// Appends a signed 64-bit integer (`ADD_INT64`).
    pub fn add_int64(&mut self, value: i64) {
        self.values.push(DbusValue::Int64(value));
    }

    /// Appends an unsigned byte (`ADD_BYTE`).
    pub fn add_byte(&mut self, value: u8) {
        self.values.push(DbusValue::Byte(value));
    }

    /// Appends a D-Bus object path (`DBUS_TYPE_OBJECT_PATH`).
    pub fn add_object_path(&mut self, path: impl Into<String>) {
        self.values.push(DbusValue::ObjectPath(path.into()));
    }

    /// Appends a `DbusValue::Variant`.
    pub fn add_variant(&mut self, inner: DbusValue) {
        self.values.push(DbusValue::Variant(Box::new(inner)));
    }

    /// Appends or merges an `a{sv}` property entry `(key, value)` into the
    /// trailing dictionary, or creates a new `DbusValue::Dict` if needed.
    pub fn append_dict_entry(&mut self, key: impl Into<String>, value: DbusValue) {
        let key = key.into();
        if let Some(DbusValue::Dict(entries)) = self.values.last_mut() {
            entries.push((key, value));
        } else {
            self.values.push(DbusValue::Dict(vec![(key, value)]));
        }
    }
}

/// Pure-Rust representation of a D-Bus message (`DBusMessage`).
#[derive(Debug, Clone, PartialEq)]
pub struct DbusMessage {
    pub kind: DbusMessageKind,
    pub path: Option<String>,
    pub interface: Option<String>,
    pub member: Option<String>,
    pub serial: u32,
    pub reply_serial: Option<u32>,
    pub args: Vec<DbusValue>,
}

impl DbusMessage {
    /// Constructs a method call message.
    pub fn new_method_call(
        path: impl Into<String>,
        interface: impl Into<String>,
        method: impl Into<String>,
        serial: u32,
    ) -> Self {
        Self {
            kind: DbusMessageKind::MethodCall,
            path: Some(path.into()),
            interface: Some(interface.into()),
            member: Some(method.into()),
            serial,
            reply_serial: None,
            args: Vec::new(),
        }
    }

    /// Constructs a method reply message (`REPLY_INIT` / `dbus_message_new_method_return`).
    pub fn new_method_return(from: &DbusMessage) -> Self {
        Self {
            kind: DbusMessageKind::MethodReturn,
            path: from.path.clone(),
            interface: from.interface.clone(),
            member: from.member.clone(),
            serial: 0,
            reply_serial: Some(from.serial),
            args: Vec::new(),
        }
    }

    /// Constructs a D-Bus signal message (`SIGNAL_INIT` / `dbus_message_new_signal`).
    pub fn new_signal(
        path: impl Into<String>,
        interface: impl Into<String>,
        signal: impl Into<String>,
    ) -> Self {
        Self {
            kind: DbusMessageKind::Signal,
            path: Some(path.into()),
            interface: Some(interface.into()),
            member: Some(signal.into()),
            serial: 0,
            reply_serial: None,
            args: Vec::new(),
        }
    }

    /// Appends all arguments from a [`DbusMessageIter`] (`OUT_ARGUMENTS`).
    pub fn append_iter(&mut self, iter: DbusMessageIter) {
        self.args.extend(iter.values);
    }
}

/// Pure-Rust D-Bus connection buffer (`DBusConnection`), supporting `send` and
/// `flush` semantics for `REPLY_SEND` and `SIGNAL_SEND`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DbusConnection {
    pub connected: bool,
    pub next_serial: u32,
    pub outbox: Vec<DbusMessage>,
    pub flushed: Vec<DbusMessage>,
}

impl DbusConnection {
    /// Creates a new active in-memory D-Bus connection endpoint.
    pub fn new() -> Self {
        Self {
            connected: true,
            next_serial: 1,
            outbox: Vec::new(),
            flushed: Vec::new(),
        }
    }

    /// Queues a message for transmission (`dbus_connection_send`).
    pub fn send(&mut self, mut msg: DbusMessage) -> VlcResult<u32> {
        if !self.connected {
            return Err(VlcError::Io("D-Bus connection is closed".to_string()));
        }
        let serial = self.next_serial;
        self.next_serial = self.next_serial.saturating_add(1).max(1);
        if msg.serial == 0 {
            msg.serial = serial;
        }
        self.outbox.push(msg);
        Ok(serial)
    }

    /// Flushes queued outbound messages (`dbus_connection_flush`).
    pub fn flush(&mut self) {
        self.flushed.append(&mut self.outbox);
    }

    /// Drains all flushed messages for inspection or transport dispatch.
    pub fn drain_flushed(&mut self) -> Vec<DbusMessage> {
        std::mem::take(&mut self.flushed)
    }
}

/// Builds and dispatches a method reply using the `REPLY_INIT` / `OUT_ARGUMENTS` /
/// `REPLY_SEND` sequence from `dbus_common.h`.
pub fn send_reply<F>(
    conn: &mut DbusConnection,
    from: &DbusMessage,
    build_args: F,
) -> DbusHandlerResult
where
    F: FnOnce(&mut DbusMessageIter),
{
    let mut reply = DbusMessage::new_method_return(from);
    let mut iter = DbusMessageIter::new();
    build_args(&mut iter);
    reply.append_iter(iter);
    if conn.send(reply).is_err() {
        return DbusHandlerResult::NeedMemory;
    }
    conn.flush();
    DbusHandlerResult::Handled
}

/// Builds and dispatches a D-Bus signal using the `SIGNAL_INIT` / `OUT_ARGUMENTS` /
/// `SIGNAL_SEND` sequence from `dbus_common.h`.
pub fn send_signal<F>(
    conn: &mut DbusConnection,
    interface: &str,
    path: &str,
    signal: &str,
    build_args: F,
) -> DbusHandlerResult
where
    F: FnOnce(&mut DbusMessageIter),
{
    let mut msg = DbusMessage::new_signal(path, interface, signal);
    let mut iter = DbusMessageIter::new();
    build_args(&mut iter);
    msg.append_iter(iter);
    if conn.send(msg).is_err() {
        return DbusHandlerResult::NeedMemory;
    }
    conn.flush();
    DbusHandlerResult::Handled
}

/// D-Bus internal signal identifiers emitted by the VLC control interface.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DbusSignal {
    #[default]
    None = 0,
    ItemCurrent = 1,
    PlaylistItemAppend = 2,
    PlaylistItemDeleted = 3,
    InputMetadata = 4,
    Random = 5,
    Repeat = 6,
    Loop = 7,
    State = 8,
    Rate = 9,
    Seek = 10,
    CanSeek = 11,
    CanPause = 12,
    CanGoPrevious = 13,
    CanGoNext = 14,
    VolumeChange = 15,
    VolumeMuted = 16,
    Fullscreen = 17,
}

impl DbusSignal {
    /// Returns the raw C enum discriminant (`SIGNAL_*`).
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Converts a raw C `SIGNAL_*` discriminant into [`DbusSignal`].
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::None),
            1 => Some(Self::ItemCurrent),
            2 => Some(Self::PlaylistItemAppend),
            3 => Some(Self::PlaylistItemDeleted),
            4 => Some(Self::InputMetadata),
            5 => Some(Self::Random),
            6 => Some(Self::Repeat),
            7 => Some(Self::Loop),
            8 => Some(Self::State),
            9 => Some(Self::Rate),
            10 => Some(Self::Seek),
            11 => Some(Self::CanSeek),
            12 => Some(Self::CanPause),
            13 => Some(Self::CanGoPrevious),
            14 => Some(Self::CanGoNext),
            15 => Some(Self::VolumeChange),
            16 => Some(Self::VolumeMuted),
            17 => Some(Self::Fullscreen),
            _ => None,
        }
    }
}

/// Playback states reported over D-Bus (`PLAYBACK_STATE_*`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaybackState {
    #[default]
    Invalid = -1,
    Playing = 0,
    Paused = 1,
    Stopped = 2,
}

impl PlaybackState {
    /// Returns the raw C enum discriminant (`PLAYBACK_STATE_*`).
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Converts a raw integer into [`PlaybackState`], mapping unknown values to `Invalid`.
    pub const fn from_i32(value: i32) -> Self {
        match value {
            0 => Self::Playing,
            1 => Self::Paused,
            2 => Self::Stopped,
            _ => Self::Invalid,
        }
    }

    /// Returns the MPRIS2 `PlaybackStatus` string for valid states.
    pub const fn as_mpris_str(self) -> Option<&'static str> {
        match self {
            Self::Playing => Some("Playing"),
            Self::Paused => Some("Paused"),
            Self::Stopped => Some("Stopped"),
            Self::Invalid => None,
        }
    }
}

impl From<i32> for PlaybackState {
    fn from(value: i32) -> Self {
        Self::from_i32(value)
    }
}

impl fmt::Display for PlaybackState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.as_mpris_str() {
            Some(s) => f.write_str(s),
            None => f.write_str("Invalid"),
        }
    }
}

/// Registered listener handle placeholder (`vlc_*_listener_id` / `vlc_player_timer_id`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ListenerId(pub u64);

/// Queued D-Bus mainloop event entry (`events` array in `intf_sys_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DbusEvent {
    pub signal: DbusSignal,
    pub item_index: Option<usize>,
}

/// Registered D-Bus timeout descriptor (`timeouts` array in `intf_sys_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DbusTimeout {
    pub id: u64,
    pub interval_ms: u32,
    pub enabled: bool,
}

/// Registered D-Bus fd watch descriptor (`watches` array in `intf_sys_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DbusWatch {
    pub id: u64,
    pub fd: i32,
    pub readable: bool,
    pub writable: bool,
    pub enabled: bool,
}

/// Private state of the D-Bus control interface (`struct intf_sys_t`).
#[derive(Debug)]
pub struct IntfSys {
    pub playlist_id: Option<u64>,
    pub playlist_listener: Option<ListenerId>,
    pub player_listener: Option<ListenerId>,
    pub player_aout_listener: Option<ListenerId>,
    pub player_vout_listener: Option<ListenerId>,
    pub player_timer: Option<ListenerId>,

    pub conn: Option<DbusConnection>,
    pub meta_read: bool,
    pub player_caps: i32,
    pub playing_state: PlaybackState,
    pub can_play: bool,
    pub dead: bool,
    pub events: Vec<DbusEvent>,
    pub timeouts: Vec<DbusTimeout>,
    pub watches: Vec<DbusWatch>,
    pub pipe_fds: [i32; 2],
    pub lock: Mutex<()>,
    pub thread_id: Option<u64>,
    pub has_input: bool,
}

impl Default for IntfSys {
    fn default() -> Self {
        Self {
            playlist_id: None,
            playlist_listener: None,
            player_listener: None,
            player_aout_listener: None,
            player_vout_listener: None,
            player_timer: None,
            conn: None,
            meta_read: false,
            player_caps: 0,
            playing_state: PlaybackState::Invalid,
            can_play: false,
            dead: false,
            events: Vec::new(),
            timeouts: Vec::new(),
            watches: Vec::new(),
            pipe_fds: [-1, -1],
            lock: Mutex::new(()),
            thread_id: None,
            has_input: false,
        }
    }
}

/// Interface thread context (`intf_thread_t`, `INTF` / `PL` macros).
#[derive(Debug, Default)]
pub struct IntfThread {
    pub name: String,
    pub sys: IntfSys,
}

impl IntfThread {
    /// Creates a new `IntfThread` with default `IntfSys` state.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            sys: IntfSys::default(),
        }
    }

    /// Returns the associated playlist handle (`PL` macro).
    pub fn playlist_id(&self) -> Option<u64> {
        self.sys.playlist_id
    }
}

/// Playlist item descriptor passed to [`get_input_meta`] (`vlc_playlist_item_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct PlaylistItemInfo {
    pub track_id: u64,
    pub uri: Option<String>,
    pub length: VlcTick,
    pub meta: VlcMeta,
}

impl PlaylistItemInfo {
    /// Creates a minimal playlist item with the given track identifier.
    pub fn new(track_id: u64) -> Self {
        Self {
            track_id,
            uri: None,
            length: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Extracts the property value from an `org.freedesktop.DBus.Properties.Set`
/// message (`DemarshalSetPropertyValue`).
///
/// Supports either a full `Set(interface, property, variant)` call (3 arguments)
/// or a direct `Variant` / basic argument (1 argument).
pub fn demarshal_set_property_value(msg: &DbusMessage) -> VlcResult<DbusValue> {
    let raw_arg = match msg.args.as_slice() {
        [DbusValue::String(_iface), DbusValue::String(_prop), val] => val,
        [val] => val,
        [] => {
            return Err(VlcError::InvalidArg(
                "Properties.Set message contains no arguments".to_string(),
            ));
        }
        _ => {
            return Err(VlcError::InvalidArg(
                "expected (interface, property, value) or single value argument".to_string(),
            ));
        }
    };

    Ok(raw_arg.unwrap_variant().clone())
}

/// Marshals a playlist item's metadata into an MPRIS2 `a{sv}` dictionary
/// appended to `args` (`GetInputMeta`).
pub fn get_input_meta(item: &PlaylistItemInfo, args: &mut DbusMessageIter) -> VlcResult<()> {
    let mut entries = Vec::new();
    entries.push((
        "mpris:trackid".to_string(),
        DbusValue::ObjectPath(format_mpris_trackid(item.track_id)),
    ));

    if item.length != VLC_TICK_INVALID && item.length > 0 {
        entries.push(("mpris:length".to_string(), DbusValue::Int64(item.length)));
    }

    if let Some(uri) = item.uri.as_deref().filter(|s| !s.is_empty()) {
        entries.push(("xesam:url".to_string(), DbusValue::String(uri.to_string())));
    }

    let meta_mappings = [
        ("title", "xesam:title"),
        ("album", "xesam:album"),
        ("genre", "xesam:genre"),
        ("artwork_url", "mpris:artUrl"),
        ("description", "xesam:comment"),
        ("date", "xesam:contentCreated"),
    ];
    for (src_key, mpris_key) in meta_mappings {
        if let Some(val) = item.meta.get(src_key).filter(|s| !s.is_empty()) {
            if mpris_key == "xesam:genre" {
                entries.push((
                    mpris_key.to_string(),
                    DbusValue::Array(vec![DbusValue::String(val.to_string())]),
                ));
            } else {
                entries.push((mpris_key.to_string(), DbusValue::String(val.to_string())));
            }
        }
    }

    if let Some(artist) = item.meta.get("artist").filter(|s| !s.is_empty()) {
        entries.push((
            "xesam:artist".to_string(),
            DbusValue::Array(vec![DbusValue::String(artist.to_string())]),
        ));
    }

    if let Some(track_num) = item
        .meta
        .get("track_number")
        .and_then(|s| s.parse::<i32>().ok())
    {
        entries.push(("xesam:trackNumber".to_string(), DbusValue::Int32(track_num)));
    }

    args.append_value(DbusValue::Dict(entries));
    Ok(())
}

/// Marshals a named property entry `(property_name, variant)` into `container`
/// by invoking `marshaller` (`AddProperty`).
pub fn add_property<F>(
    intf: &mut IntfThread,
    container: &mut DbusMessageIter,
    property_name: &str,
    signature: &str,
    marshaller: F,
) -> VlcResult<()>
where
    F: FnOnce(&mut IntfThread, &mut DbusMessageIter) -> VlcResult<()>,
{
    if property_name.is_empty() {
        return Err(VlcError::InvalidArg(
            "property name must not be empty".to_string(),
        ));
    }
    if signature.is_empty() {
        return Err(VlcError::InvalidArg(
            "D-Bus signature must not be empty".to_string(),
        ));
    }

    let mut prop_iter = DbusMessageIter::new();
    marshaller(intf, &mut prop_iter)?;

    let value = match prop_iter.values.len() {
        1 => prop_iter.values.pop().ok_or(VlcError::NoMem)?,
        _ => {
            return Err(VlcError::InvalidArg(format!(
                "property '{property_name}' marshaller must emit exactly 1 value"
            )));
        }
    };

    container.append_dict_entry(property_name, DbusValue::Variant(Box::new(value)));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trackid_and_enums_roundtrip() {
        let path = format_mpris_trackid(42);
        assert_eq!(path, "/org/videolan/vlc/playlist/42");
        assert_eq!(parse_mpris_trackid(&path), Some(42));
        assert_eq!(parse_mpris_trackid("/org/mpris/MediaPlayer2"), None);

        assert_eq!(PlaybackState::from_i32(0), PlaybackState::Playing);
        assert_eq!(PlaybackState::Playing.as_mpris_str(), Some("Playing"));
        assert_eq!(PlaybackState::from_i32(99), PlaybackState::Invalid);
        assert_eq!(PlaybackState::Invalid.as_i32(), -1);

        assert_eq!(DbusSignal::from_i32(0), Some(DbusSignal::None));
        assert_eq!(DbusSignal::from_i32(17), Some(DbusSignal::Fullscreen));
        assert_eq!(DbusSignal::Fullscreen.as_i32(), 17);
        assert_eq!(DbusSignal::from_i32(18), None);
    }

    #[test]
    fn demarshal_set_property_and_add_property() {
        let mut msg = DbusMessage::new_method_call(
            DBUS_MPRIS_OBJECT_PATH,
            "org.freedesktop.DBus.Properties",
            "Set",
            7,
        );
        msg.args = vec![
            DbusValue::String("org.mpris.MediaPlayer2.Player".to_string()),
            DbusValue::String("Volume".to_string()),
            DbusValue::Variant(Box::new(DbusValue::Double(0.75))),
        ];

        let val = demarshal_set_property_value(&msg).expect("should unwrap variant");
        assert_eq!(val, DbusValue::Double(0.75));

        let mut intf = IntfThread::new("dbus");
        intf.sys.can_play = true;
        let mut container = DbusMessageIter::new();
        add_property(&mut intf, &mut container, "CanPlay", "b", |ctx, iter| {
            iter.add_bool(ctx.sys.can_play);
            Ok(())
        })
        .expect("AddProperty should succeed");

        assert_eq!(
            container.values,
            vec![DbusValue::Dict(vec![(
                "CanPlay".to_string(),
                DbusValue::Variant(Box::new(DbusValue::Boolean(true)))
            )])]
        );
    }

    #[test]
    fn get_input_meta_and_reply_send() {
        let mut item = PlaylistItemInfo::new(101);
        item.uri = Some("file:///music/track.flac".to_string());
        item.length = vlc_tick_from_sec(185);
        item.meta.set("title", "Signal Path");
        item.meta.set("artist", "VLC Band");
        item.meta.set("track_number", "3");

        let mut iter = DbusMessageIter::new();
        get_input_meta(&item, &mut iter).expect("GetInputMeta should succeed");

        let dict = match &iter.values[0] {
            DbusValue::Dict(entries) => entries,
            other => panic!("expected dict, got {other:?}"),
        };
        assert!(dict.contains(&(
            "mpris:trackid".to_string(),
            DbusValue::ObjectPath("/org/videolan/vlc/playlist/101".to_string())
        )));
        assert!(dict.contains(&("mpris:length".to_string(), DbusValue::Int64(185_000_000))));
        assert!(dict.contains(&(
            "xesam:title".to_string(),
            DbusValue::String("Signal Path".to_string())
        )));
        assert!(dict.contains(&("xesam:trackNumber".to_string(), DbusValue::Int32(3))));

        let mut conn = DbusConnection::new();
        let req = DbusMessage::new_method_call(
            DBUS_MPRIS_OBJECT_PATH,
            "org.mpris.MediaPlayer2.Player",
            "PlayPause",
            12,
        );
        let res = send_reply(&mut conn, &req, |out| {
            out.add_string("ok");
        });
        assert_eq!(res, DbusHandlerResult::Handled);
        let flushed = conn.drain_flushed();
        assert_eq!(flushed.len(), 1);
        assert_eq!(flushed[0].reply_serial, Some(12));
        assert_eq!(flushed[0].args, vec![DbusValue::String("ok".to_string())]);
    }
}
