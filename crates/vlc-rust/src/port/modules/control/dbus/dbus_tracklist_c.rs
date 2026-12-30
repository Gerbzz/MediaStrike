//! Pure-Rust port of `videolan/vlc` `modules/control/dbus/dbus_tracklist.c`
//! (and accompanying declarations from `modules/control/dbus/dbus_tracklist.h`
//! and `modules/control/dbus/dbus_common.h`).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/control/dbus/dbus_tracklist.c` (~659 LOC)
//! - Copyright (C) 2006-2011 Rafaël Carré, 2007-2011 Mirsal Ennaime,
//!   2009-2011 The VideoLAN team, 2013 Alex Merry
//! - License: GPL-2.0-or-later (compatible with VLC module licensing:
//!   LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Implements the MPRIS v2.2 `org.mpris.MediaPlayer2.TrackList` D-Bus interface,
//! including tracklist change event builders, method handlers (`AddTrack`,
//! `GetTracksMetadata`, `GoTo`, `RemoveTrack`), `org.freedesktop.DBus.Properties`
//! handlers (`Get`, `GetAll`), and signal emission (`PropertiesChanged`,
//! `TrackAdded`, `TrackRemoved`).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// MPRIS root object path (`DBUS_MPRIS_OBJECT_PATH`).
pub const DBUS_MPRIS_OBJECT_PATH: &str = "/org/mpris/MediaPlayer2";

/// MPRIS v2.2 TrackList interface name (`DBUS_MPRIS_TRACKLIST_INTERFACE`).
pub const DBUS_MPRIS_TRACKLIST_INTERFACE: &str = "org.mpris.MediaPlayer2.TrackList";

/// MPRIS v2.2 TrackList object path (`DBUS_MPRIS_TRACKLIST_PATH`).
pub const DBUS_MPRIS_TRACKLIST_PATH: &str = "/org/mpris/MediaPlayer2/TrackList";

/// Sentinel object path denoting no track (`DBUS_MPRIS_NOTRACK`).
pub const DBUS_MPRIS_NOTRACK: &str = "/org/mpris/MediaPlayer2/TrackList/NoTrack";

/// Sentinel object path denoting append-to-end (`DBUS_MPRIS_APPEND`).
pub const DBUS_MPRIS_APPEND: &str = "/org/mpris/MediaPlayer2/TrackList/Append";

/// Prefix for VLC MPRIS track object paths (`MPRIS_TRACKID_FORMAT` prefix).
pub const MPRIS_TRACKID_PREFIX: &str = "/org/videolan/vlc/playlist/";

/// Standard D-Bus Properties interface (`DBUS_INTERFACE_PROPERTIES`).
pub const DBUS_INTERFACE_PROPERTIES: &str = "org.freedesktop.DBus.Properties";

/// Standard D-Bus UnknownObject error name (`DBUS_ERROR_UNKNOWN_OBJECT`).
pub const DBUS_ERROR_UNKNOWN_OBJECT: &str = "org.freedesktop.DBus.Error.UnknownObject";

/// Standard D-Bus InvalidArgs error name (`DBUS_ERROR_INVALID_ARGS`).
pub const DBUS_ERROR_INVALID_ARGS: &str = "org.freedesktop.DBus.Error.InvalidArgs";

/// Handler dispatch result mirroring `DBusHandlerResult`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DBusHandlerResult {
    /// Message was handled (`DBUS_HANDLER_RESULT_HANDLED`).
    Handled,
    /// Message was not handled by this interface (`DBUS_HANDLER_RESULT_NOT_YET_HANDLED`).
    NotYetHandled,
    /// Allocation or connection send failed (`DBUS_HANDLER_RESULT_NEED_MEMORY`).
    NeedMemory,
}

/// Typed D-Bus value representation sufficient for MPRIS TrackList marshalling.
#[derive(Debug, Clone, PartialEq)]
pub enum DBusValue {
    /// `DBUS_TYPE_STRING` (`"s"`).
    String(String),
    /// `DBUS_TYPE_OBJECT_PATH` (`"o"`).
    ObjectPath(String),
    /// `DBUS_TYPE_BOOLEAN` (`"b"`).
    Boolean(bool),
    /// `DBUS_TYPE_INT64` (`"x"`).
    Int64(i64),
    /// `DBUS_TYPE_ARRAY` with element signature and items.
    Array {
        element_signature: String,
        items: Vec<DBusValue>,
    },
    /// `DBUS_TYPE_VARIANT` wrapping a signature and boxed inner value.
    Variant {
        signature: String,
        value: Box<DBusValue>,
    },
    /// `a{sv}` dictionary of string keys to variant/typed values.
    Dict(Vec<(String, DBusValue)>),
}

impl DBusValue {
    /// Constructs a `DBUS_TYPE_ARRAY` value with element signature and items.
    pub fn array(element_signature: impl Into<String>, items: Vec<DBusValue>) -> Self {
        Self::Array {
            element_signature: element_signature.into(),
            items,
        }
    }

    /// Constructs a `DBUS_TYPE_VARIANT` value.
    pub fn variant(signature: impl Into<String>, value: DBusValue) -> Self {
        Self::Variant {
            signature: signature.into(),
            value: Box::new(value),
        }
    }
}

/// Kind of D-Bus message (`DBusMessage`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DBusMessageKind {
    MethodCall,
    MethodReturn,
    Error,
    Signal,
}

/// Self-contained D-Bus message representation (`DBusMessage`).
#[derive(Debug, Clone, PartialEq)]
pub struct DBusMessage {
    pub kind: DBusMessageKind,
    pub path: String,
    pub interface: String,
    pub member: String,
    pub args: Vec<DBusValue>,
    pub error_name: Option<String>,
    pub error_message: Option<String>,
}

impl DBusMessage {
    /// Creates an incoming D-Bus method call message.
    pub fn new_method_call(
        path: impl Into<String>,
        interface: impl Into<String>,
        method: impl Into<String>,
        args: Vec<DBusValue>,
    ) -> Self {
        Self {
            kind: DBusMessageKind::MethodCall,
            path: path.into(),
            interface: interface.into(),
            member: method.into(),
            args,
            error_name: None,
            error_message: None,
        }
    }

    /// Creates a `DBusMessage` method return (`dbus_message_new_method_return`).
    pub fn new_method_return(from: &DBusMessage) -> Self {
        Self {
            kind: DBusMessageKind::MethodReturn,
            path: from.path.clone(),
            interface: from.interface.clone(),
            member: from.member.clone(),
            args: Vec::new(),
            error_name: None,
            error_message: None,
        }
    }

    /// Creates a `DBusMessage` error reply (`dbus_message_new_error`).
    pub fn new_error(
        from: &DBusMessage,
        error_name: impl Into<String>,
        error_message: impl Into<String>,
    ) -> Self {
        Self {
            kind: DBusMessageKind::Error,
            path: from.path.clone(),
            interface: from.interface.clone(),
            member: from.member.clone(),
            args: Vec::new(),
            error_name: Some(error_name.into()),
            error_message: Some(error_message.into()),
        }
    }

    /// Creates a `DBusMessage` signal (`dbus_message_new_signal`).
    pub fn new_signal(
        path: impl Into<String>,
        interface: impl Into<String>,
        signal: impl Into<String>,
    ) -> Self {
        Self {
            kind: DBusMessageKind::Signal,
            path: path.into(),
            interface: interface.into(),
            member: signal.into(),
            args: Vec::new(),
            error_name: None,
            error_message: None,
        }
    }

    /// Checks whether this message is a method call matching `interface` and `method`
    /// (`dbus_message_is_method_call`).
    pub fn is_method_call(&self, interface: &str, method: &str) -> bool {
        self.kind == DBusMessageKind::MethodCall
            && self.interface == interface
            && self.member == method
    }
}

/// In-memory D-Bus connection endpoint capturing sent & flushed messages (`DBusConnection`).
#[derive(Debug, Default, Clone)]
pub struct DBusConnection {
    pub sent_messages: Vec<DBusMessage>,
    pub flush_count: usize,
    /// When `true`, simulates allocation/send failure returning `NeedMemory`.
    pub simulate_oom: bool,
}

impl DBusConnection {
    /// Creates a new D-Bus connection sink.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sends a message (`dbus_connection_send`). Returns `false` if `simulate_oom` is set.
    pub fn send(&mut self, msg: DBusMessage) -> bool {
        if self.simulate_oom {
            return false;
        }
        self.sent_messages.push(msg);
        true
    }

    /// Flushes queued outbound messages (`dbus_connection_flush`).
    pub fn flush(&mut self) {
        self.flush_count += 1;
    }

    /// Drains and returns all sent messages in order.
    pub fn take_sent(&mut self) -> Vec<DBusMessage> {
        std::mem::take(&mut self.sent_messages)
    }
}

/// Playlist item representation mirroring `vlc_playlist_item_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistItem {
    pub id: u64,
    pub mrl: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl PlaylistItem {
    /// Creates a new playlist item with the given unique ID and MRL.
    pub fn new(id: u64, mrl: impl Into<String>) -> Self {
        Self {
            id,
            mrl: mrl.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }

    /// Returns the item's track ID (`vlc_playlist_item_GetId`).
    pub fn id(&self) -> u64 {
        self.id
    }
}

/// Thread-safe playlist backing the MPRIS TrackList interface (`vlc_playlist_t`).
#[derive(Debug, Default, Clone)]
pub struct TracklistPlaylist {
    inner: Arc<Mutex<PlaylistState>>,
}

#[derive(Debug, Default)]
struct PlaylistState {
    items: Vec<PlaylistItem>,
    next_id: u64,
    current_index: Option<usize>,
}

impl TracklistPlaylist {
    /// Creates an empty playlist with item IDs starting at `1`.
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(PlaylistState {
                items: Vec::new(),
                next_id: 1,
                current_index: None,
            })),
        }
    }

    /// Number of items in the playlist (`vlc_playlist_Count`).
    pub fn count(&self) -> usize {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.items.len()
    }

    /// Gets a cloned handle to the item at `index` (`vlc_playlist_Get`).
    pub fn get(&self, index: usize) -> Option<PlaylistItem> {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.items.get(index).cloned()
    }

    /// Finds the index of the item matching `track_id` (`vlc_playlist_IndexOfId`).
    pub fn index_of_id(&self, track_id: u64) -> Option<usize> {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.items.iter().position(|item| item.id == track_id)
    }

    /// Inserts an item created from `mrl` at `pos` (`vlc_playlist_InsertOne`), returning its ID.
    /// Positions past `count()` are clamped to the end.
    pub fn insert_one(&self, pos: usize, mrl: impl Into<String>, meta: Option<VlcMeta>) -> u64 {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let id = guard.next_id.max(1);
        guard.next_id = id.saturating_add(1);
        let mut item = PlaylistItem::new(id, mrl);
        if let Some(m) = meta {
            item.meta = m;
        }
        let clamped_pos = pos.min(guard.items.len());
        guard.items.insert(clamped_pos, item);
        if let Some(cur) = guard.current_index {
            if clamped_pos <= cur {
                guard.current_index = Some(cur + 1);
            }
        }
        id
    }

    /// Inserts an existing `PlaylistItem` at `pos` (preserving its ID if non-zero).
    pub fn insert_item(&self, pos: usize, mut item: PlaylistItem) -> u64 {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if item.id == 0 {
            let id = guard.next_id.max(1);
            guard.next_id = id.saturating_add(1);
            item.id = id;
        } else if item.id >= guard.next_id {
            guard.next_id = item.id.saturating_add(1);
        }
        let id = item.id;
        let clamped_pos = pos.min(guard.items.len());
        guard.items.insert(clamped_pos, item);
        if let Some(cur) = guard.current_index {
            if clamped_pos <= cur {
                guard.current_index = Some(cur + 1);
            }
        }
        id
    }

    /// Selects and starts playback at `index` (`vlc_playlist_PlayAt`).
    pub fn play_at(&self, index: usize) -> VlcResult<()> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if index >= guard.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "playlist index {index} out of bounds (len={})",
                guard.items.len()
            )));
        }
        guard.current_index = Some(index);
        Ok(())
    }

    /// Removes the item at `index` (`vlc_playlist_RemoveOne`).
    pub fn remove_one(&self, index: usize) -> VlcResult<PlaylistItem> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if index >= guard.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "playlist index {index} out of bounds (len={})",
                guard.items.len()
            )));
        }
        let removed = guard.items.remove(index);
        guard.current_index = match guard.current_index {
            Some(cur) if cur == index => None,
            Some(cur) if cur > index => Some(cur - 1),
            other => other,
        };
        Ok(removed)
    }

    /// Returns the currently active playback index, if any.
    pub fn current_index(&self) -> Option<usize> {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.current_index
    }

    /// Atomically inserts an item (clamping `pos` to `count` when `append || pos > count`)
    /// and optionally starts playback at that position. Mirrors `AddTrack` critical section.
    pub fn add_track_atomic(
        &self,
        mrl: impl Into<String>,
        requested_pos: usize,
        append: bool,
        play: bool,
    ) -> (usize, u64) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let count = guard.items.len();
        let pos = if append || requested_pos > count {
            count
        } else {
            requested_pos
        };
        let id = guard.next_id.max(1);
        guard.next_id = id.saturating_add(1);
        let item = PlaylistItem::new(id, mrl);
        guard.items.insert(pos, item);
        if let Some(cur) = guard.current_index {
            if pos <= cur {
                guard.current_index = Some(cur + 1);
            }
        }
        if play {
            guard.current_index = Some(pos);
        }
        (pos, id)
    }
}

/// D-Bus control interface private state (`intf_sys_t`).
#[derive(Debug)]
pub struct IntfSys {
    pub playlist: TracklistPlaylist,
    pub conn: DBusConnection,
    pub b_dead: bool,
}

impl IntfSys {
    /// Creates a new `IntfSys` bound to a playlist and D-Bus connection.
    pub fn new(playlist: TracklistPlaylist, conn: DBusConnection) -> Self {
        Self {
            playlist,
            conn,
            b_dead: false,
        }
    }
}

/// Diagnostic log severity emitted by the TrackList D-Bus handlers.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LogLevel {
    Debug,
    Warn,
    Error,
}

/// Diagnostic log entry recorded by `msg_Dbg`, `msg_Warn`, and `msg_Err`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LogEntry {
    pub level: LogLevel,
    pub message: String,
}

/// D-Bus control interface thread context (`intf_thread_t`).
#[derive(Debug)]
pub struct IntfThread {
    pub sys: IntfSys,
    pub logs: Vec<LogEntry>,
}

impl IntfThread {
    /// Creates a new `IntfThread` context.
    pub fn new(playlist: TracklistPlaylist, conn: DBusConnection) -> Self {
        Self {
            sys: IntfSys::new(playlist, conn),
            logs: Vec::new(),
        }
    }

    fn log(&mut self, level: LogLevel, message: impl Into<String>) {
        self.logs.push(LogEntry {
            level,
            message: message.into(),
        });
    }
}

/// Event holding items appended to a tracklist (`tracklist_append_event_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TracklistAppendEvent {
    /// `false` when items are inserted at the start of the tracklist.
    pub has_previous: bool,
    /// Track ID of the preceding item; only valid when `has_previous` is `true`.
    pub after_track: u64,
    /// Appended playlist items (`items[]` in C, held safely).
    pub items: Vec<PlaylistItem>,
    /// Next event in an intrusive/chained batch (`change_ev.next`).
    pub next: Option<Box<TracklistAppendEvent>>,
}

impl TracklistAppendEvent {
    /// Creates an event holding items appended after `after_track`
    /// (`tracklist_append_event_create`).
    pub fn create(after_track: Option<&PlaylistItem>, items: &[PlaylistItem]) -> Self {
        let (has_previous, after_id) = match after_track {
            Some(prev) => (true, prev.id()),
            None => (false, 0),
        };
        Self {
            has_previous,
            after_track: after_id,
            items: items.to_vec(),
            next: None,
        }
    }

    /// Number of items in this append event (`change_ev.count`).
    pub fn count(&self) -> usize {
        self.items.len()
    }

    /// Returns the next chained append event (`tracklist_append_event_next`).
    pub fn next_event(&self) -> Option<&TracklistAppendEvent> {
        self.next.as_deref()
    }
}

/// Creates a `TracklistAppendEvent` (`tracklist_append_event_create`).
pub fn tracklist_append_event_create(
    after_track: Option<&PlaylistItem>,
    items: &[PlaylistItem],
) -> TracklistAppendEvent {
    TracklistAppendEvent::create(after_track, items)
}

/// Releases a `TracklistAppendEvent` (`tracklist_append_event_destroy`).
pub fn tracklist_append_event_destroy(event: Option<Box<TracklistAppendEvent>>) {
    drop(event);
}

/// Gets the next event in a `TracklistAppendEvent` chain (`tracklist_append_event_next`).
pub fn tracklist_append_event_next(
    event: Option<&TracklistAppendEvent>,
) -> Option<&TracklistAppendEvent> {
    event.and_then(|ev| ev.next_event())
}

/// Event holding track IDs removed from a tracklist (`tracklist_remove_event_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TracklistRemoveEvent {
    /// IDs of removed tracks (`removed_tracks[]`).
    pub removed_tracks: Vec<u64>,
    /// Next event in an intrusive/chained batch (`change_ev.next`).
    pub next: Option<Box<TracklistRemoveEvent>>,
}

impl TracklistRemoveEvent {
    /// Creates an event holding IDs of `count` items starting at `first_index`
    /// (`tracklist_remove_event_create`).
    pub fn create(
        playlist: &TracklistPlaylist,
        first_index: usize,
        count: usize,
    ) -> VlcResult<Self> {
        let mut removed_tracks = Vec::with_capacity(count);
        for i in 0..count {
            let idx = first_index
                .checked_add(i)
                .ok_or_else(|| VlcError::InvalidArg("index overflow".to_string()))?;
            let item = playlist.get(idx).ok_or_else(|| {
                VlcError::InvalidArg(format!("playlist index {idx} out of bounds"))
            })?;
            removed_tracks.push(item.id());
        }
        Ok(Self {
            removed_tracks,
            next: None,
        })
    }

    /// Number of removed tracks (`change_ev.count`).
    pub fn count(&self) -> usize {
        self.removed_tracks.len()
    }

    /// Returns the next chained remove event (`tracklist_remove_event_next`).
    pub fn next_event(&self) -> Option<&TracklistRemoveEvent> {
        self.next.as_deref()
    }
}

/// Creates a `TracklistRemoveEvent` (`tracklist_remove_event_create`).
pub fn tracklist_remove_event_create(
    playlist: &TracklistPlaylist,
    first_index: usize,
    count: usize,
) -> VlcResult<TracklistRemoveEvent> {
    TracklistRemoveEvent::create(playlist, first_index, count)
}

/// Releases a `TracklistRemoveEvent` (`tracklist_remove_event_destroy`).
pub fn tracklist_remove_event_destroy(event: Option<Box<TracklistRemoveEvent>>) {
    drop(event);
}

/// Gets the next event in a `TracklistRemoveEvent` chain (`tracklist_remove_event_next`).
pub fn tracklist_remove_event_next(
    event: Option<&TracklistRemoveEvent>,
) -> Option<&TracklistRemoveEvent> {
    event.and_then(|ev| ev.next_event())
}

/// Dictionary of changed TrackList properties/events passed to
/// `tracklist_properties_changed_emit` (mirrors `vlc_dictionary_t *p_changed_properties`).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TracklistChangedProperties {
    /// Whether the `"Tracks"` property key is present (invalidated).
    pub tracks: bool,
    /// Optional chain of `"TrackAdded"` events.
    pub track_added: Option<TracklistAppendEvent>,
    /// Optional chain of `"TrackRemoved"` events.
    pub track_removed: Option<TracklistRemoveEvent>,
    /// Extra dictionary keys if tracked by callers.
    pub extra_keys: HashMap<String, String>,
}

impl TracklistChangedProperties {
    /// Creates an empty changed-properties dictionary.
    pub fn new() -> Self {
        Self::default()
    }

    /// Checks whether a key is set (`vlc_dictionary_has_key`).
    pub fn has_key(&self, key: &str) -> bool {
        match key {
            "Tracks" => self.tracks,
            "TrackAdded" => self.track_added.is_some(),
            "TrackRemoved" => self.track_removed.is_some(),
            other => self.extra_keys.contains_key(other),
        }
    }
}

/// Formats an MPRIS track object path (`MarshalTrack`).
///
/// When `id_valid` is `true`, produces `"/org/videolan/vlc/playlist/<id>"`;
/// otherwise returns [`DBUS_MPRIS_NOTRACK`].
pub fn format_track_id(id_valid: bool, id: u64) -> String {
    if id_valid {
        format!("{MPRIS_TRACKID_PREFIX}{id}")
    } else {
        DBUS_MPRIS_NOTRACK.to_string()
    }
}

/// Parses an MPRIS track object path according to `MPRIS_TRACKID_FORMAT`
/// (`"/org/videolan/vlc/playlist/%" PRIu64`).
pub fn parse_track_id(track_path: &str) -> Option<u64> {
    let rest = track_path.strip_prefix(MPRIS_TRACKID_PREFIX)?;
    if rest.is_empty() || !rest.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    rest.parse::<u64>().ok()
}

/// Builds an MPRIS `a{sv}` metadata dictionary for a `PlaylistItem` (`GetInputMeta`).
pub fn get_input_meta(item: &PlaylistItem) -> DBusValue {
    let mut entries = Vec::new();
    entries.push((
        "mpris:trackid".to_string(),
        DBusValue::ObjectPath(format_track_id(true, item.id())),
    ));
    if !item.mrl.is_empty() {
        entries.push((
            "xesam:url".to_string(),
            DBusValue::String(item.mrl.clone()),
        ));
    }
    if item.duration > VLC_TICK_INVALID {
        entries.push((
            "mpris:length".to_string(),
            DBusValue::Int64(item.duration),
        ));
    }
    if let Some(title) = item.meta.get("title") {
        entries.push((
            "xesam:title".to_string(),
            DBusValue::String(title.to_string()),
        ));
    }
    if let Some(artist) = item.meta.get("artist") {
        entries.push((
            "xesam:artist".to_string(),
            DBusValue::array("s", vec![DBusValue::String(artist.to_string())]),
        ));
    }
    if let Some(album) = item.meta.get("album") {
        entries.push((
            "xesam:album".to_string(),
            DBusValue::String(album.to_string()),
        ));
    }
    DBusValue::Dict(entries)
}

fn send_reply(conn: &mut DBusConnection, msg: DBusMessage) -> DBusHandlerResult {
    if !conn.send(msg) {
        return DBusHandlerResult::NeedMemory;
    }
    conn.flush();
    DBusHandlerResult::Handled
}

fn send_signal(conn: &mut DBusConnection, msg: DBusMessage) -> DBusHandlerResult {
    if !conn.send(msg) {
        return DBusHandlerResult::NeedMemory;
    }
    conn.flush();
    DBusHandlerResult::Handled
}

/// Sends an `Invalid track id` D-Bus error reply (`InvalidTrackId`).
fn invalid_track_id(
    conn: &mut DBusConnection,
    from: &DBusMessage,
    track_id: &str,
    intf: &mut IntfThread,
) -> DBusHandlerResult {
    let msg_text = format!("Invalid track id: {track_id}");
    intf.log(LogLevel::Error, msg_text.clone());
    let reply = DBusMessage::new_error(from, DBUS_ERROR_UNKNOWN_OBJECT, msg_text);
    send_reply(conn, reply)
}

/// Sends an `Invalid arguments` D-Bus error reply (`InvalidArguments`).
fn invalid_arguments(
    conn: &mut DBusConnection,
    from: &DBusMessage,
    intf: &mut IntfThread,
) -> DBusHandlerResult {
    intf.log(LogLevel::Error, "Invalid arguments");
    let reply = DBusMessage::new_error(from, DBUS_ERROR_INVALID_ARGS, "Invalid arguments");
    send_reply(conn, reply)
}

/// Marshals a single track ID as `DBUS_TYPE_OBJECT_PATH` (`MarshalTrack`).
pub fn marshal_track(id_valid: bool, id: u64) -> DBusValue {
    DBusValue::ObjectPath(format_track_id(id_valid, id))
}

/// Marshals the playlist track IDs as an `"ao"` array (`MarshalTracks`).
pub fn marshal_tracks(intf: &IntfThread) -> DBusValue {
    let playlist = &intf.sys.playlist;
    let pl_size = playlist.count();
    let mut tracks = Vec::with_capacity(pl_size);
    for i in 0..pl_size {
        if let Some(item) = playlist.get(i) {
            tracks.push(marshal_track(true, item.id()));
        }
    }
    DBusValue::array("o", tracks)
}

/// Marshals the `CanEditTracks` boolean property (`MarshalCanEditTracks`).
pub fn marshal_can_edit_tracks(_intf: &IntfThread) -> DBusValue {
    DBusValue::Boolean(true)
}

/// Handles `org.mpris.MediaPlayer2.TrackList.AddTrack(s: Uri, o: AfterTrack, b: SetAsCurrent)`.
pub fn add_track(
    conn: &mut DBusConnection,
    from: &DBusMessage,
    intf: &mut IntfThread,
) -> DBusHandlerResult {
    let (mrl, after_track, play) = match from.args.as_slice() {
        [
            DBusValue::String(mrl),
            DBusValue::ObjectPath(after_track),
            DBusValue::Boolean(play),
        ] => (mrl.as_str(), after_track.as_str(), *play),
        _ => {
            intf.log(
                LogLevel::Error,
                "D-Bus message reading : invalid arguments for AddTrack",
            );
            return DBusHandlerResult::NotYetHandled;
        }
    };

    let mut append = false;
    let mut pos: usize = 0;

    if after_track == DBUS_MPRIS_APPEND {
        append = true;
    } else if after_track == DBUS_MPRIS_NOTRACK {
        pos = 0;
    } else if let Some(parsed) = parse_track_id(after_track) {
        pos = usize::try_from(parsed).unwrap_or(usize::MAX);
    } else {
        intf.log(
            LogLevel::Warn,
            format!("AfterTrack: Invalid track ID \"{after_track}\", appending instead"),
        );
        append = true;
    }

    intf.sys.playlist.add_track_atomic(mrl, pos, append, play);

    let reply = DBusMessage::new_method_return(from);
    send_reply(conn, reply)
}

/// Handles `org.mpris.MediaPlayer2.TrackList.GetTracksMetadata(ao: TrackIds) -> aa{sv}`.
pub fn get_tracks_metadata(
    conn: &mut DBusConnection,
    from: &DBusMessage,
    intf: &mut IntfThread,
) -> DBusHandlerResult {
    let track_ids = match from.args.first() {
        Some(DBusValue::Array { items, .. }) => items,
        _ => return invalid_arguments(conn, from, intf),
    };

    let mut meta_list = Vec::with_capacity(track_ids.len());
    let mut last_bad_id: Option<&str> = None;
    let mut found_any = false;

    for val in track_ids {
        let track_path = match val {
            DBusValue::ObjectPath(path) => path.as_str(),
            _ => {
                // Upstream `while( DBUS_TYPE_OBJECT_PATH == ... )` stops before non-object-path;
                // if nothing matched yet, `track_index == -1` triggers `InvalidTrackId`.
                if !found_any {
                    last_bad_id = Some("");
                }
                break;
            }
        };

        let Some(track_id) = parse_track_id(track_path) else {
            last_bad_id = Some(track_path);
            break;
        };

        let item_opt = intf
            .sys
            .playlist
            .index_of_id(track_id)
            .and_then(|idx| intf.sys.playlist.get(idx));

        let Some(item) = item_opt else {
            last_bad_id = Some(track_path);
            break;
        };

        found_any = true;
        meta_list.push(get_input_meta(&item));
    }

    if let Some(bad_id) = last_bad_id {
        return invalid_track_id(conn, from, bad_id, intf);
    }
    if !found_any && track_ids.is_empty() {
        // Mirrors upstream C where `track_index` is initialized to `-1` before the loop.
        return invalid_track_id(conn, from, "", intf);
    }

    let mut reply = DBusMessage::new_method_return(from);
    reply.args.push(DBusValue::array("a{sv}", meta_list));
    send_reply(conn, reply)
}

/// Handles `org.mpris.MediaPlayer2.TrackList.GoTo(o: TrackId)`.
pub fn go_to(
    conn: &mut DBusConnection,
    from: &DBusMessage,
    intf: &mut IntfThread,
) -> DBusHandlerResult {
    let track_path = match from.args.as_slice() {
        [DBusValue::ObjectPath(path)] => path.as_str(),
        _ => {
            intf.log(
                LogLevel::Error,
                "D-Bus message reading : invalid arguments for GoTo",
            );
            return DBusHandlerResult::NotYetHandled;
        }
    };

    let Some(track_id) = parse_track_id(track_path) else {
        return invalid_track_id(conn, from, track_path, intf);
    };

    let Some(track_index) = intf.sys.playlist.index_of_id(track_id) else {
        return invalid_track_id(conn, from, track_path, intf);
    };

    if intf.sys.playlist.play_at(track_index).is_err() {
        return invalid_track_id(conn, from, track_path, intf);
    }

    let reply = DBusMessage::new_method_return(from);
    send_reply(conn, reply)
}

/// Handles `org.mpris.MediaPlayer2.TrackList.RemoveTrack(o: TrackId)`.
pub fn remove_track(
    conn: &mut DBusConnection,
    from: &DBusMessage,
    intf: &mut IntfThread,
) -> DBusHandlerResult {
    let track_path = match from.args.as_slice() {
        [DBusValue::ObjectPath(path)] => path.as_str(),
        _ => {
            intf.log(
                LogLevel::Error,
                "D-Bus message reading : invalid arguments for RemoveTrack",
            );
            return DBusHandlerResult::NotYetHandled;
        }
    };

    let Some(track_id) = parse_track_id(track_path) else {
        return invalid_track_id(conn, from, track_path, intf);
    };

    let Some(track_index) = intf.sys.playlist.index_of_id(track_id) else {
        return invalid_track_id(conn, from, track_path, intf);
    };

    if intf.sys.playlist.remove_one(track_index).is_err() {
        return invalid_track_id(conn, from, track_path, intf);
    }

    let reply = DBusMessage::new_method_return(from);
    send_reply(conn, reply)
}

/// Handles `org.freedesktop.DBus.Properties.Get(s: interface_name, s: property_name)`.
pub fn get_property(
    conn: &mut DBusConnection,
    from: &DBusMessage,
    intf: &mut IntfThread,
) -> DBusHandlerResult {
    let (interface_name, property_name) = match from.args.as_slice() {
        [DBusValue::String(iface), DBusValue::String(prop)] => (iface.as_str(), prop.as_str()),
        _ => {
            intf.log(
                LogLevel::Error,
                "D-Bus message reading : invalid arguments for Get",
            );
            return DBusHandlerResult::NotYetHandled;
        }
    };

    intf.log(LogLevel::Debug, format!("Getting property {property_name}"));

    if interface_name != DBUS_MPRIS_TRACKLIST_INTERFACE {
        return DBusHandlerResult::NotYetHandled;
    }

    let variant = match property_name {
        "Tracks" => DBusValue::variant("ao", marshal_tracks(intf)),
        "CanEditTracks" => DBusValue::variant("b", marshal_can_edit_tracks(intf)),
        _ => return DBusHandlerResult::NotYetHandled,
    };

    let mut reply = DBusMessage::new_method_return(from);
    reply.args.push(variant);
    send_reply(conn, reply)
}

/// Handles `org.freedesktop.DBus.Properties.GetAll(s: interface_name)`.
pub fn get_all_properties(
    conn: &mut DBusConnection,
    from: &DBusMessage,
    intf: &mut IntfThread,
) -> DBusHandlerResult {
    match from.args.as_slice() {
        [DBusValue::String(_interface_name)] => {}
        _ => {
            intf.log(
                LogLevel::Error,
                "D-Bus message reading : invalid arguments for GetAll",
            );
            return DBusHandlerResult::NotYetHandled;
        }
    }

    let dict = DBusValue::Dict(vec![
        (
            "Tracks".to_string(),
            DBusValue::variant("ao", marshal_tracks(intf)),
        ),
        (
            "CanEditTracks".to_string(),
            DBusValue::variant("b", marshal_can_edit_tracks(intf)),
        ),
    ]);

    let mut reply = DBusMessage::new_method_return(from);
    reply.args.push(dict);
    send_reply(conn, reply)
}

/// Dispatches incoming D-Bus method calls for `org.mpris.MediaPlayer2.TrackList`
/// and `org.freedesktop.DBus.Properties` (`handle_tracklist`).
pub fn handle_tracklist(
    conn: &mut DBusConnection,
    from: &DBusMessage,
    intf: &mut IntfThread,
) -> DBusHandlerResult {
    if from.is_method_call(DBUS_INTERFACE_PROPERTIES, "Get") {
        return get_property(conn, from, intf);
    }
    if from.is_method_call(DBUS_INTERFACE_PROPERTIES, "GetAll") {
        return get_all_properties(conn, from, intf);
    }
    if from.is_method_call(DBUS_MPRIS_TRACKLIST_INTERFACE, "GoTo") {
        return go_to(conn, from, intf);
    }
    if from.is_method_call(DBUS_MPRIS_TRACKLIST_INTERFACE, "AddTrack") {
        return add_track(conn, from, intf);
    }
    if from.is_method_call(DBUS_MPRIS_TRACKLIST_INTERFACE, "RemoveTrack") {
        return remove_track(conn, from, intf);
    }
    if from.is_method_call(DBUS_MPRIS_TRACKLIST_INTERFACE, "GetTracksMetadata") {
        return get_tracks_metadata(conn, from, intf);
    }

    DBusHandlerResult::NotYetHandled
}

/// Synthesizes and sends `org.freedesktop.DBus.Properties.PropertiesChanged`
/// (`PropertiesChangedSignal`).
fn properties_changed_signal(
    intf: &mut IntfThread,
    changed_properties: &TracklistChangedProperties,
) -> DBusHandlerResult {
    let mut signal = DBusMessage::new_signal(
        DBUS_MPRIS_OBJECT_PATH,
        DBUS_INTERFACE_PROPERTIES,
        "PropertiesChanged",
    );

    let mut invalidated = Vec::new();
    if changed_properties.has_key("Tracks") {
        invalidated.push(DBusValue::String("Tracks".to_string()));
    }

    signal
        .args
        .push(DBusValue::String(DBUS_MPRIS_TRACKLIST_INTERFACE.to_string()));
    signal.args.push(DBusValue::Dict(Vec::new()));
    signal.args.push(DBusValue::array("s", invalidated));

    send_signal(&mut intf.sys.conn, signal)
}

/// Synthesizes and sends `org.mpris.MediaPlayer2.TrackList.TrackAdded`
/// (`TrackAddedSignal`).
fn track_added_signal(
    intf: &mut IntfThread,
    has_previous: bool,
    previous_item_id: u64,
    item: &PlaylistItem,
) -> DBusHandlerResult {
    let mut signal = DBusMessage::new_signal(
        DBUS_MPRIS_OBJECT_PATH,
        DBUS_MPRIS_TRACKLIST_INTERFACE,
        "TrackAdded",
    );

    signal.args.push(get_input_meta(item));
    signal
        .args
        .push(marshal_track(has_previous, previous_item_id));

    send_signal(&mut intf.sys.conn, signal)
}

/// Synthesizes and sends `org.mpris.MediaPlayer2.TrackList.TrackRemoved`
/// (`TrackRemovedSignal`).
fn track_removed_signal(intf: &mut IntfThread, id: u64) -> DBusHandlerResult {
    let mut signal = DBusMessage::new_signal(
        DBUS_MPRIS_OBJECT_PATH,
        DBUS_MPRIS_TRACKLIST_INTERFACE,
        "TrackRemoved",
    );

    signal.args.push(marshal_track(true, id));

    send_signal(&mut intf.sys.conn, signal)
}

/// Emits TrackList `PropertiesChanged`, `TrackAdded`, and `TrackRemoved` signals
/// (`TrackListPropertiesChangedEmit`).
pub fn tracklist_properties_changed_emit(
    intf: &mut IntfThread,
    changed_properties: &TracklistChangedProperties,
) -> VlcResult<()> {
    if intf.sys.b_dead {
        return Ok(());
    }

    let _ = properties_changed_signal(intf, changed_properties);

    if changed_properties.has_key("TrackAdded") {
        let mut current = changed_properties.track_added.as_ref();
        while let Some(added_tracks) = current {
            let mut has_previous = added_tracks.has_previous;
            let mut previous_id = added_tracks.after_track;
            for item in &added_tracks.items {
                let _ = track_added_signal(intf, has_previous, previous_id, item);
                has_previous = true;
                previous_id = item.id();
            }
            current = tracklist_append_event_next(Some(added_tracks));
        }
    }

    if changed_properties.has_key("TrackRemoved") {
        let mut current = changed_properties.track_removed.as_ref();
        while let Some(removed_tracks) = current {
            for &id in &removed_tracks.removed_tracks {
                let _ = track_removed_signal(intf, id);
            }
            current = tracklist_remove_event_next(Some(removed_tracks));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_intf() -> (IntfThread, DBusConnection) {
        let pl = TracklistPlaylist::new();
        let intf = IntfThread::new(pl, DBusConnection::new());
        let caller_conn = DBusConnection::new();
        (intf, caller_conn)
    }

    #[test]
    fn test_track_id_marshal_and_parse() {
        assert_eq!(
            marshal_track(true, 42),
            DBusValue::ObjectPath("/org/videolan/vlc/playlist/42".to_string())
        );
        assert_eq!(
            marshal_track(false, 99),
            DBusValue::ObjectPath(DBUS_MPRIS_NOTRACK.to_string())
        );

        assert_eq!(parse_track_id("/org/videolan/vlc/playlist/0"), Some(0));
        assert_eq!(parse_track_id("/org/videolan/vlc/playlist/12345"), Some(12345));
        assert_eq!(parse_track_id(DBUS_MPRIS_NOTRACK), None);
        assert_eq!(parse_track_id(DBUS_MPRIS_APPEND), None);
        assert_eq!(parse_track_id("/org/videolan/vlc/playlist/"), None);
        assert_eq!(parse_track_id("/org/videolan/vlc/playlist/+7"), None);
        assert_eq!(parse_track_id("/org/videolan/vlc/playlist/7abc"), None);
    }

    #[test]
    fn test_add_track_append_notrack_and_fallback() {
        let (mut intf, mut conn) = make_intf();

        // Append first track.
        let msg1 = DBusMessage::new_method_call(
            DBUS_MPRIS_OBJECT_PATH,
            DBUS_MPRIS_TRACKLIST_INTERFACE,
            "AddTrack",
            vec![
                DBusValue::String("file:///a.mp3".to_string()),
                DBusValue::ObjectPath(DBUS_MPRIS_APPEND.to_string()),
                DBusValue::Boolean(false),
            ],
        );
        assert_eq!(
            handle_tracklist(&mut conn, &msg1, &mut intf),
            DBusHandlerResult::Handled
        );

        // Insert at start via NoTrack and play it.
        let msg2 = DBusMessage::new_method_call(
            DBUS_MPRIS_OBJECT_PATH,
            DBUS_MPRIS_TRACKLIST_INTERFACE,
            "AddTrack",
            vec![
                DBusValue::String("file:///b.mp3".to_string()),
                DBusValue::ObjectPath(DBUS_MPRIS_NOTRACK.to_string()),
                DBusValue::Boolean(true),
            ],
        );
        assert_eq!(
            handle_tracklist(&mut conn, &msg2, &mut intf),
            DBusHandlerResult::Handled
        );

        // Invalid AfterTrack warns and appends at end.
        let msg3 = DBusMessage::new_method_call(
            DBUS_MPRIS_OBJECT_PATH,
            DBUS_MPRIS_TRACKLIST_INTERFACE,
            "AddTrack",
            vec![
                DBusValue::String("file:///c.mp3".to_string()),
                DBusValue::ObjectPath("/invalid/path".to_string()),
                DBusValue::Boolean(false),
            ],
        );
        assert_eq!(
            handle_tracklist(&mut conn, &msg3, &mut intf),
            DBusHandlerResult::Handled
        );

        assert_eq!(intf.sys.playlist.count(), 3);
        assert_eq!(intf.sys.playlist.get(0).unwrap().mrl, "file:///b.mp3");
        assert_eq!(intf.sys.playlist.get(1).unwrap().mrl, "file:///a.mp3");
        assert_eq!(intf.sys.playlist.get(2).unwrap().mrl, "file:///c.mp3");
        assert_eq!(intf.sys.playlist.current_index(), Some(0));
        assert!(intf.logs.iter().any(|l| l.level == LogLevel::Warn));
        assert_eq!(conn.take_sent().len(), 3);
    }

    #[test]
    fn test_goto_remove_and_get_tracks_metadata() {
        let (mut intf, mut conn) = make_intf();
        let mut meta = VlcMeta::new();
        meta.set("title", "Test Song");
        meta.set("artist", "Test Artist");
        let id1 = intf.sys.playlist.insert_one(0, "file:///one.flac", Some(meta));
        let id2 = intf.sys.playlist.insert_one(1, "file:///two.flac", None);

        // GoTo valid track.
        let goto_msg = DBusMessage::new_method_call(
            DBUS_MPRIS_OBJECT_PATH,
            DBUS_MPRIS_TRACKLIST_INTERFACE,
            "GoTo",
            vec![DBusValue::ObjectPath(format_track_id(true, id2))],
        );
        assert_eq!(
            handle_tracklist(&mut conn, &goto_msg, &mut intf),
            DBusHandlerResult::Handled
        );
        assert_eq!(intf.sys.playlist.current_index(), Some(1));

        // GetTracksMetadata for both tracks.
        let meta_msg = DBusMessage::new_method_call(
            DBUS_MPRIS_OBJECT_PATH,
            DBUS_MPRIS_TRACKLIST_INTERFACE,
            "GetTracksMetadata",
            vec![DBusValue::array(
                "o",
                vec![
                    DBusValue::ObjectPath(format_track_id(true, id1)),
                    DBusValue::ObjectPath(format_track_id(true, id2)),
                ],
            )],
        );
        assert_eq!(
            handle_tracklist(&mut conn, &meta_msg, &mut intf),
            DBusHandlerResult::Handled
        );

        // Invalid argument type to GetTracksMetadata -> DBUS_ERROR_INVALID_ARGS.
        let bad_args_msg = DBusMessage::new_method_call(
            DBUS_MPRIS_OBJECT_PATH,
            DBUS_MPRIS_TRACKLIST_INTERFACE,
            "GetTracksMetadata",
            vec![DBusValue::String("not-an-array".to_string())],
        );
        assert_eq!(
            handle_tracklist(&mut conn, &bad_args_msg, &mut intf),
            DBusHandlerResult::Handled
        );

        // Remove first track, then attempt to RemoveTrack again -> DBUS_ERROR_UNKNOWN_OBJECT.
        let rm_msg = DBusMessage::new_method_call(
            DBUS_MPRIS_OBJECT_PATH,
            DBUS_MPRIS_TRACKLIST_INTERFACE,
            "RemoveTrack",
            vec![DBusValue::ObjectPath(format_track_id(true, id1))],
        );
        assert_eq!(
            handle_tracklist(&mut conn, &rm_msg, &mut intf),
            DBusHandlerResult::Handled
        );
        assert_eq!(intf.sys.playlist.count(), 1);
        assert_eq!(
            handle_tracklist(&mut conn, &rm_msg, &mut intf),
            DBusHandlerResult::Handled
        );

        let sent = conn.take_sent();
        assert_eq!(sent.len(), 5);
        assert_eq!(sent[0].kind, DBusMessageKind::MethodReturn);
        assert_eq!(sent[1].kind, DBusMessageKind::MethodReturn);
        assert_eq!(sent[2].kind, DBusMessageKind::Error);
        assert_eq!(sent[2].error_name.as_deref(), Some(DBUS_ERROR_INVALID_ARGS));
        assert_eq!(sent[3].kind, DBusMessageKind::MethodReturn);
        assert_eq!(sent[4].kind, DBusMessageKind::Error);
        assert_eq!(
            sent[4].error_name.as_deref(),
            Some(DBUS_ERROR_UNKNOWN_OBJECT)
        );
    }

    #[test]
    fn test_properties_get_and_get_all() {
        let (mut intf, mut conn) = make_intf();
        let id = intf.sys.playlist.insert_one(0, "file:///track.ogg", None);

        let get_tracks = DBusMessage::new_method_call(
            DBUS_MPRIS_OBJECT_PATH,
            DBUS_INTERFACE_PROPERTIES,
            "Get",
            vec![
                DBusValue::String(DBUS_MPRIS_TRACKLIST_INTERFACE.to_string()),
                DBusValue::String("Tracks".to_string()),
            ],
        );
        assert_eq!(
            handle_tracklist(&mut conn, &get_tracks, &mut intf),
            DBusHandlerResult::Handled
        );

        let get_can_edit = DBusMessage::new_method_call(
            DBUS_MPRIS_OBJECT_PATH,
            DBUS_INTERFACE_PROPERTIES,
            "Get",
            vec![
                DBusValue::String(DBUS_MPRIS_TRACKLIST_INTERFACE.to_string()),
                DBusValue::String("CanEditTracks".to_string()),
            ],
        );
        assert_eq!(
            handle_tracklist(&mut conn, &get_can_edit, &mut intf),
            DBusHandlerResult::Handled
        );

        let get_unknown = DBusMessage::new_method_call(
            DBUS_MPRIS_OBJECT_PATH,
            DBUS_INTERFACE_PROPERTIES,
            "Get",
            vec![
                DBusValue::String(DBUS_MPRIS_TRACKLIST_INTERFACE.to_string()),
                DBusValue::String("UnknownProp".to_string()),
            ],
        );
        assert_eq!(
            handle_tracklist(&mut conn, &get_unknown, &mut intf),
            DBusHandlerResult::NotYetHandled
        );

        let get_all = DBusMessage::new_method_call(
            DBUS_MPRIS_OBJECT_PATH,
            DBUS_INTERFACE_PROPERTIES,
            "GetAll",
            vec![DBusValue::String(DBUS_MPRIS_TRACKLIST_INTERFACE.to_string())],
        );
        assert_eq!(
            handle_tracklist(&mut conn, &get_all, &mut intf),
            DBusHandlerResult::Handled
        );

        let sent = conn.take_sent();
        assert_eq!(sent.len(), 3);
        assert_eq!(
            sent[0].args,
            vec![DBusValue::variant(
                "ao",
                DBusValue::array("o", vec![DBusValue::ObjectPath(format_track_id(true, id))])
            )]
        );
        assert_eq!(
            sent[1].args,
            vec![DBusValue::variant("b", DBusValue::Boolean(true))]
        );
        assert!(matches!(&sent[2].args[0], DBusValue::Dict(entries) if entries.len() == 2));
    }

    #[test]
    fn test_events_and_properties_changed_emit() {
        let (mut intf, _) = make_intf();
        let item1 = PlaylistItem::new(10, "file:///10.wav");
        let item2 = PlaylistItem::new(11, "file:///11.wav");
        let item3 = PlaylistItem::new(12, "file:///12.wav");

        intf.sys.playlist.insert_item(0, item1.clone());
        intf.sys.playlist.insert_item(1, item2.clone());
        intf.sys.playlist.insert_item(2, item3.clone());

        let append_ev = tracklist_append_event_create(None, &[item1, item2]);
        assert_eq!(append_ev.count(), 2);

        let remove_ev = tracklist_remove_event_create(&intf.sys.playlist, 1, 2).unwrap();
        assert_eq!(remove_ev.removed_tracks, vec![11, 12]);

        let mut changed = TracklistChangedProperties::new();
        changed.tracks = true;
        changed.track_added = Some(append_ev);
        changed.track_removed = Some(remove_ev);

        tracklist_properties_changed_emit(&mut intf, &changed).unwrap();
        let signals = intf.sys.conn.take_sent();
        // 1 PropertiesChanged + 2 TrackAdded + 2 TrackRemoved
        assert_eq!(signals.len(), 5);
        assert_eq!(signals[0].member, "PropertiesChanged");
        assert_eq!(
            signals[0].args[2],
            DBusValue::array("s", vec![DBusValue::String("Tracks".to_string())])
        );
        assert_eq!(signals[1].member, "TrackAdded");
        assert_eq!(
            signals[1].args[1],
            DBusValue::ObjectPath(DBUS_MPRIS_NOTRACK.to_string())
        );
        assert_eq!(signals[2].member, "TrackAdded");
        assert_eq!(
            signals[2].args[1],
            DBusValue::ObjectPath(format_track_id(true, 10))
        );
        assert_eq!(signals[3].member, "TrackRemoved");
        assert_eq!(
            signals[3].args[0],
            DBusValue::ObjectPath(format_track_id(true, 11))
        );
        assert_eq!(signals[4].member, "TrackRemoved");
        assert_eq!(
            signals[4].args[0],
            DBusValue::ObjectPath(format_track_id(true, 12))
        );

        // Dead interface suppresses signal emission.
        intf.sys.b_dead = true;
        tracklist_properties_changed_emit(&mut intf, &changed).unwrap();
        assert!(intf.sys.conn.take_sent().is_empty());
    }
}
