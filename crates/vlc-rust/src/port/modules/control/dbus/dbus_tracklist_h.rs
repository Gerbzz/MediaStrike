//! Pure-Rust port of `videolan/vlc` `modules/control/dbus/dbus_tracklist.h`.
//!
//! Upstream provenance:
//! - Source: `modules/control/dbus/dbus_tracklist.h` (D-Bus control module, MPRIS v2.2 TrackList)
//! - Upstream license: GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//!   copyright © 2006-2010 Rafaël Carré, Mirsal Ennaime, and The VideoLAN team;
//!   crate distribution under `LGPL-2.1-or-later` / `GPL-2.0-or-later`.
//!
//! This module provides the MPRIS v2.2 TrackList D-Bus interface constants,
//! linked change-event structures (`TracklistChangeEvent`, `TracklistAppendEvent`,
//! `TracklistRemoveEvent`), lifecycle/traversal helpers, incoming TrackList D-Bus
//! message dispatch (`handle_tracklist`), and TrackList signal emission
//! (`TrackListPropertiesChangedEmit`).

use std::collections::{BTreeMap, HashMap};

use crate::prelude::*;

/// MPRIS v2.2 TrackList D-Bus interface name (`DBUS_MPRIS_TRACKLIST_INTERFACE`).
pub const DBUS_MPRIS_TRACKLIST_INTERFACE: &str = "org.mpris.MediaPlayer2.TrackList";

/// MPRIS v2.2 TrackList D-Bus object path (`DBUS_MPRIS_TRACKLIST_PATH`).
pub const DBUS_MPRIS_TRACKLIST_PATH: &str = "/org/mpris/MediaPlayer2/TrackList";

/// Sentinel object path representing "no track" (`DBUS_MPRIS_NOTRACK`).
pub const DBUS_MPRIS_NOTRACK: &str = "/org/mpris/MediaPlayer2/TrackList/NoTrack";

/// Sentinel object path indicating insertion at the end of the tracklist (`DBUS_MPRIS_APPEND`).
pub const DBUS_MPRIS_APPEND: &str = "/org/mpris/MediaPlayer2/TrackList/Append";

/// Root MPRIS v2.2 D-Bus object path (`DBUS_MPRIS_OBJECT_PATH` from `dbus_common.h`).
pub const DBUS_MPRIS_OBJECT_PATH: &str = "/org/mpris/MediaPlayer2";

/// Standard D-Bus Properties interface name (`DBUS_INTERFACE_PROPERTIES`).
pub const DBUS_INTERFACE_PROPERTIES: &str = "org.freedesktop.DBus.Properties";

/// Object-path prefix for VLC playlist track identifiers (`MPRIS_TRACKID_FORMAT`).
pub const MPRIS_TRACKID_PREFIX: &str = "/org/videolan/vlc/playlist/";

/// D-Bus error name for unknown object / invalid track ID (`DBUS_ERROR_UNKNOWN_OBJECT`).
pub const DBUS_ERROR_UNKNOWN_OBJECT: &str = "org.freedesktop.DBus.Error.UnknownObject";

/// D-Bus error name for invalid method arguments (`DBUS_ERROR_INVALID_ARGS`).
pub const DBUS_ERROR_INVALID_ARGS: &str = "org.freedesktop.DBus.Error.InvalidArgs";

/// Formats a numeric playlist item ID into an MPRIS TrackId object path.
pub fn format_mpris_track_id(id: u64) -> String {
    format!("{MPRIS_TRACKID_PREFIX}{id}")
}

/// Parses an MPRIS TrackId object path (`/org/videolan/vlc/playlist/<id>`) into its numeric ID.
pub fn parse_mpris_track_id(object_path: &str) -> Option<u64> {
    let suffix = object_path.strip_prefix(MPRIS_TRACKID_PREFIX)?;
    if suffix.is_empty() || !suffix.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    suffix.parse::<u64>().ok()
}

/// Pure-Rust representation of a VLC playlist item (`vlc_playlist_item_t`)
/// carrying the track ID, MRL, metadata, and optional duration used by TrackList.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TracklistPlaylistItem {
    pub id: u64,
    pub mrl: String,
    pub meta: VlcMeta,
    pub duration: VlcTick,
}

impl TracklistPlaylistItem {
    /// Creates a new playlist item with the given unique ID and MRL.
    pub fn new(id: u64, mrl: impl Into<String>) -> Self {
        Self {
            id,
            mrl: mrl.into(),
            meta: VlcMeta::new(),
            duration: VLC_TICK_INVALID,
        }
    }

    /// Returns the numeric track identifier (`vlc_playlist_item_GetId`).
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Returns the media resource locator (MRL) string.
    pub fn mrl(&self) -> &str {
        &self.mrl
    }

    /// Returns the metadata map associated with this item.
    pub const fn meta(&self) -> &VlcMeta {
        &self.meta
    }

    /// Returns the item duration as a `VlcTick` (microseconds, or `VLC_TICK_INVALID`).
    pub const fn duration(&self) -> VlcTick {
        self.duration
    }
}

/// Pure-Rust playlist state (`vlc_playlist_t`) backing TrackList operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TracklistPlaylist {
    items: Vec<TracklistPlaylistItem>,
    current_index: Option<usize>,
    next_id: u64,
}

impl Default for TracklistPlaylist {
    fn default() -> Self {
        Self::new()
    }
}

impl TracklistPlaylist {
    /// Creates an empty playlist starting item IDs at `1`.
    pub const fn new() -> Self {
        Self {
            items: Vec::new(),
            current_index: None,
            next_id: 1,
        }
    }

    /// Returns the number of items in the playlist (`vlc_playlist_Count`).
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` if the playlist contains no items.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Returns a slice of all playlist items.
    pub fn items(&self) -> &[TracklistPlaylistItem] {
        &self.items
    }

    /// Returns the item at `index`, if in bounds (`vlc_playlist_Get`).
    pub fn get(&self, index: usize) -> Option<&TracklistPlaylistItem> {
        self.items.get(index)
    }

    /// Finds the index of the item matching `track_id` (`vlc_playlist_IndexOfId`).
    pub fn index_of_id(&self, track_id: u64) -> Option<usize> {
        self.items.iter().position(|item| item.id == track_id)
    }

    /// Returns the currently active playlist index, if any.
    pub const fn current_index(&self) -> Option<usize> {
        self.current_index
    }

    /// Inserts a new item with `mrl` at `index` (clamped to `self.len()`) and returns its assigned ID.
    pub fn insert_one(&mut self, index: usize, mrl: impl Into<String>) -> u64 {
        let pos = index.min(self.items.len());
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        self.items.insert(pos, TracklistPlaylistItem::new(id, mrl));
        if let Some(cur) = self.current_index {
            if pos <= cur {
                self.current_index = Some(cur + 1);
            }
        }
        id
    }

    /// Inserts an existing item at `index` (clamped to `self.len()`), advancing `next_id` if needed.
    pub fn insert_item(&mut self, index: usize, item: TracklistPlaylistItem) {
        let pos = index.min(self.items.len());
        if item.id >= self.next_id {
            self.next_id = item.id.saturating_add(1);
        }
        self.items.insert(pos, item);
        if let Some(cur) = self.current_index {
            if pos <= cur {
                self.current_index = Some(cur + 1);
            }
        }
    }

    /// Removes and returns the item at `index` (`vlc_playlist_RemoveOne`).
    pub fn remove_one(&mut self, index: usize) -> Option<TracklistPlaylistItem> {
        if index >= self.items.len() {
            return None;
        }
        let removed = self.items.remove(index);
        self.current_index = match self.current_index {
            Some(cur) if cur == index => None,
            Some(cur) if cur > index => Some(cur - 1),
            other => other,
        };
        Some(removed)
    }

    /// Sets playback focus to `index` (`vlc_playlist_PlayAt`).
    pub fn play_at(&mut self, index: usize) -> bool {
        if index < self.items.len() {
            self.current_index = Some(index);
            true
        } else {
            false
        }
    }
}

/// Common header for chained tracklist change events (`struct tracklist_change_event`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TracklistChangeEvent<T = ()> {
    pub count: usize,
    pub next: Option<Box<T>>,
}

impl<T> Default for TracklistChangeEvent<T> {
    fn default() -> Self {
        Self {
            count: 0,
            next: None,
        }
    }
}

impl<T> TracklistChangeEvent<T> {
    /// Creates a new change-event header for `count` elements with no successor.
    pub const fn new(count: usize) -> Self {
        Self { count, next: None }
    }
}

/// Event holding items appended to a tracklist (`struct tracklist_append_event` / `tracklist_append_event_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TracklistAppendEvent {
    pub change_ev: TracklistChangeEvent<TracklistAppendEvent>,
    /// `false` when items are inserted at the start of the tracklist.
    pub has_previous: bool,
    /// Track ID preceding the inserted slice; only valid when `has_previous` is `true`.
    pub after_track: u64,
    pub items: Vec<TracklistPlaylistItem>,
}

impl TracklistAppendEvent {
    /// Returns the next append event in the linked list, if present.
    pub fn next(&self) -> Option<&TracklistAppendEvent> {
        self.change_ev.next.as_deref()
    }

    /// Returns a mutable reference to the next append event in the linked list.
    pub fn next_mut(&mut self) -> Option<&mut TracklistAppendEvent> {
        self.change_ev.next.as_deref_mut()
    }

    /// Links `next` as the successor event in the chain.
    pub fn set_next(&mut self, next: Option<TracklistAppendEvent>) {
        self.change_ev.next = next.map(Box::new);
    }
}

impl Drop for TracklistAppendEvent {
    fn drop(&mut self) {
        // Iteratively drain the linked list so deep chains cannot cause recursive drop stack overflow.
        let mut cursor = self.change_ev.next.take();
        while let Some(mut node) = cursor {
            cursor = node.change_ev.next.take();
        }
    }
}

/// Event holding track IDs removed from a tracklist (`struct tracklist_remove_event` / `tracklist_remove_event_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TracklistRemoveEvent {
    pub change_ev: TracklistChangeEvent<TracklistRemoveEvent>,
    pub removed_tracks: Vec<u64>,
}

impl TracklistRemoveEvent {
    /// Returns the next remove event in the linked list, if present.
    pub fn next(&self) -> Option<&TracklistRemoveEvent> {
        self.change_ev.next.as_deref()
    }

    /// Returns a mutable reference to the next remove event in the linked list.
    pub fn next_mut(&mut self) -> Option<&mut TracklistRemoveEvent> {
        self.change_ev.next.as_deref_mut()
    }

    /// Links `next` as the successor event in the chain.
    pub fn set_next(&mut self, next: Option<TracklistRemoveEvent>) {
        self.change_ev.next = next.map(Box::new);
    }
}

impl Drop for TracklistRemoveEvent {
    fn drop(&mut self) {
        let mut cursor = self.change_ev.next.take();
        while let Some(mut node) = cursor {
            cursor = node.change_ev.next.take();
        }
    }
}

/// C-compatible type aliases matching `dbus_tracklist.h`.
#[allow(non_camel_case_types)]
pub type tracklist_change_event<T = ()> = TracklistChangeEvent<T>;
#[allow(non_camel_case_types)]
pub type tracklist_append_event_t = TracklistAppendEvent;
#[allow(non_camel_case_types)]
pub type tracklist_remove_event_t = TracklistRemoveEvent;

/// Creates an event holding the items appended to a tracklist after `after_track`
/// (or at the start of the tracklist when `after_track` is `None`).
pub fn tracklist_append_event_create(
    after_track: Option<&TracklistPlaylistItem>,
    items: &[TracklistPlaylistItem],
) -> TracklistAppendEvent {
    let (has_previous, after_id) = match after_track {
        Some(item) => (true, item.id()),
        None => (false, 0),
    };
    TracklistAppendEvent {
        change_ev: TracklistChangeEvent::new(items.len()),
        has_previous,
        after_track: after_id,
        items: items.to_vec(),
    }
}

/// Creates an event holding the IDs of `count` items starting at `first_index` in `playlist`.
///
/// Assumes `playlist` is locked / quiescent across the call and returns
/// `VlcError::InvalidArg` if `first_index + count` exceeds `playlist.len()`.
pub fn tracklist_remove_event_create(
    playlist: &TracklistPlaylist,
    first_index: usize,
    count: usize,
) -> VlcResult<TracklistRemoveEvent> {
    let end = first_index
        .checked_add(count)
        .filter(|&e| e <= playlist.len())
        .ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "remove range [{first_index}..+{count}] out of bounds for playlist len {}",
                playlist.len()
            ))
        })?;

    let removed_tracks = playlist.items()[first_index..end]
        .iter()
        .map(TracklistPlaylistItem::id)
        .collect();

    Ok(TracklistRemoveEvent {
        change_ev: TracklistChangeEvent::new(count),
        removed_tracks,
    })
}

/// Releases an append event (and any linked successor events).
pub fn tracklist_append_event_destroy(event: Option<TracklistAppendEvent>) {
    drop(event);
}

/// Releases a remove event (and any linked successor events).
pub fn tracklist_remove_event_destroy(event: Option<TracklistRemoveEvent>) {
    drop(event);
}

/// Gets the next append event in the event chain (`tracklist_append_event_next`).
pub fn tracklist_append_event_next(
    event: Option<&TracklistAppendEvent>,
) -> Option<&TracklistAppendEvent> {
    event.and_then(TracklistAppendEvent::next)
}

/// Gets the next remove event in the event chain (`tracklist_remove_event_next`).
pub fn tracklist_remove_event_next(
    event: Option<&TracklistRemoveEvent>,
) -> Option<&TracklistRemoveEvent> {
    event.and_then(TracklistRemoveEvent::next)
}

/// Result returned by D-Bus message handlers (`DBusHandlerResult`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DBusHandlerResult {
    Handled,
    NotYetHandled,
    NeedMemory,
}

/// Typed D-Bus argument value used for method parameters, replies, and signals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DBusArg {
    String(String),
    ObjectPath(String),
    Bool(bool),
    Int64(i64),
    Array(Vec<DBusArg>),
    Dict(BTreeMap<String, DBusArg>),
}

impl DBusArg {
    fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) | Self::ObjectPath(s) => Some(s.as_str()),
            _ => None,
        }
    }

    fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }
}

/// Incoming D-Bus method-call message (`DBusMessage`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DBusMessage {
    pub interface: String,
    pub member: String,
    pub path: String,
    pub args: Vec<DBusArg>,
}

impl DBusMessage {
    /// Creates a new D-Bus method-call message.
    pub fn new(
        interface: impl Into<String>,
        member: impl Into<String>,
        args: Vec<DBusArg>,
    ) -> Self {
        Self {
            interface: interface.into(),
            member: member.into(),
            path: DBUS_MPRIS_OBJECT_PATH.to_string(),
            args,
        }
    }

    /// Checks whether this message targets `interface` and `member` (`dbus_message_is_method_call`).
    pub fn is_method_call(&self, interface: &str, member: &str) -> bool {
        self.interface == interface && self.member == member
    }
}

/// Outgoing D-Bus reply emitted by a handler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DBusReply {
    MethodReturn(Vec<DBusArg>),
    Error { name: String, message: String },
}

/// Outgoing D-Bus signal emitted by `TrackListPropertiesChangedEmit`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DBusSignal {
    pub path: String,
    pub interface: String,
    pub name: String,
    pub args: Vec<DBusArg>,
}

/// Pure-Rust D-Bus connection sink recording replies and signals (`DBusConnection`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DBusConnection {
    pub replies: Vec<DBusReply>,
    pub signals: Vec<DBusSignal>,
}

impl DBusConnection {
    /// Creates an empty D-Bus connection recorder.
    pub fn new() -> Self {
        Self::default()
    }

    fn send_reply(&mut self, args: Vec<DBusArg>) -> DBusHandlerResult {
        self.replies.push(DBusReply::MethodReturn(args));
        DBusHandlerResult::Handled
    }

    fn send_error(&mut self, name: &str, message: impl Into<String>) -> DBusHandlerResult {
        self.replies.push(DBusReply::Error {
            name: name.to_string(),
            message: message.into(),
        });
        DBusHandlerResult::Handled
    }

    fn send_signal(
        &mut self,
        path: &str,
        interface: &str,
        name: &str,
        args: Vec<DBusArg>,
    ) {
        self.signals.push(DBusSignal {
            path: path.to_string(),
            interface: interface.to_string(),
            name: name.to_string(),
            args,
        });
    }
}

/// Changed-properties container mirroring the `vlc_dictionary_t` passed to
/// `TrackListPropertiesChangedEmit`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TracklistChangedProperties {
    pub tracks_invalidated: bool,
    pub added_tracks: Option<TracklistAppendEvent>,
    pub removed_tracks: Option<TracklistRemoveEvent>,
    pub extra: HashMap<String, VlcValue>,
}

impl TracklistChangedProperties {
    /// Creates an empty changed-properties set.
    pub fn new() -> Self {
        Self::default()
    }
}

/// Interface context (`intf_thread_t` / `intf_sys_t` slice) passed to TrackList handlers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TracklistContext {
    pub playlist: TracklistPlaylist,
    pub dead: bool,
}

impl TracklistContext {
    /// Creates a new active TrackList context with an empty playlist.
    pub const fn new() -> Self {
        Self {
            playlist: TracklistPlaylist::new(),
            dead: false,
        }
    }
}

fn build_track_metadata(item: &TracklistPlaylistItem) -> DBusArg {
    let mut dict = BTreeMap::new();
    dict.insert(
        "mpris:trackid".to_string(),
        DBusArg::ObjectPath(format_mpris_track_id(item.id)),
    );
    dict.insert(
        "xesam:url".to_string(),
        DBusArg::String(item.mrl.clone()),
    );
    if item.duration != VLC_TICK_INVALID {
        dict.insert("mpris:length".to_string(), DBusArg::Int64(item.duration));
    }
    for (k, v) in &item.meta.fields {
        dict.insert(k.clone(), DBusArg::String(v.clone()));
    }
    DBusArg::Dict(dict)
}

fn marshal_tracks(playlist: &TracklistPlaylist) -> DBusArg {
    let paths = playlist
        .items()
        .iter()
        .map(|item| DBusArg::ObjectPath(format_mpris_track_id(item.id)))
        .collect();
    DBusArg::Array(paths)
}

fn handle_get_property(
    conn: &mut DBusConnection,
    msg: &DBusMessage,
    ctx: &TracklistContext,
) -> DBusHandlerResult {
    let Some(iface) = msg.args.first().and_then(DBusArg::as_str) else {
        return DBusHandlerResult::NotYetHandled;
    };
    let Some(prop) = msg.args.get(1).and_then(DBusArg::as_str) else {
        return DBusHandlerResult::NotYetHandled;
    };
    if iface != DBUS_MPRIS_TRACKLIST_INTERFACE {
        return DBusHandlerResult::NotYetHandled;
    }

    match prop {
        "Tracks" => conn.send_reply(vec![marshal_tracks(&ctx.playlist)]),
        "CanEditTracks" => conn.send_reply(vec![DBusArg::Bool(true)]),
        _ => DBusHandlerResult::NotYetHandled,
    }
}

fn handle_get_all_properties(
    conn: &mut DBusConnection,
    msg: &DBusMessage,
    ctx: &TracklistContext,
) -> DBusHandlerResult {
    let Some(iface) = msg.args.first().and_then(DBusArg::as_str) else {
        return DBusHandlerResult::NotYetHandled;
    };
    if !iface.is_empty() && iface != DBUS_MPRIS_TRACKLIST_INTERFACE {
        return DBusHandlerResult::NotYetHandled;
    }

    let mut dict = BTreeMap::new();
    dict.insert("Tracks".to_string(), marshal_tracks(&ctx.playlist));
    dict.insert("CanEditTracks".to_string(), DBusArg::Bool(true));
    conn.send_reply(vec![DBusArg::Dict(dict)])
}

fn handle_go_to(
    conn: &mut DBusConnection,
    msg: &DBusMessage,
    ctx: &mut TracklistContext,
) -> DBusHandlerResult {
    let Some(track_id_str) = msg.args.first().and_then(DBusArg::as_str) else {
        return DBusHandlerResult::NotYetHandled;
    };
    let Some(track_id) = parse_mpris_track_id(track_id_str) else {
        return conn.send_error(
            DBUS_ERROR_UNKNOWN_OBJECT,
            format!("Invalid track id: {track_id_str}"),
        );
    };

    match ctx.playlist.index_of_id(track_id) {
        Some(idx) => {
            ctx.playlist.play_at(idx);
            conn.send_reply(Vec::new())
        }
        None => conn.send_error(
            DBUS_ERROR_UNKNOWN_OBJECT,
            format!("Invalid track id: {track_id_str}"),
        ),
    }
}

fn handle_add_track(
    conn: &mut DBusConnection,
    msg: &DBusMessage,
    ctx: &mut TracklistContext,
) -> DBusHandlerResult {
    let Some(mrl) = msg.args.first().and_then(DBusArg::as_str) else {
        return DBusHandlerResult::NotYetHandled;
    };
    let Some(after_track) = msg.args.get(1).and_then(DBusArg::as_str) else {
        return DBusHandlerResult::NotYetHandled;
    };
    let Some(set_as_current) = msg.args.get(2).and_then(DBusArg::as_bool) else {
        return DBusHandlerResult::NotYetHandled;
    };

    let count = ctx.playlist.len();
    let pos = if after_track == DBUS_MPRIS_APPEND {
        count
    } else if after_track == DBUS_MPRIS_NOTRACK {
        0
    } else if let Some(parsed) = parse_mpris_track_id(after_track) {
        usize::try_from(parsed).unwrap_or(count).min(count)
    } else {
        count
    };

    ctx.playlist.insert_one(pos, mrl);
    if set_as_current {
        ctx.playlist.play_at(pos);
    }
    conn.send_reply(Vec::new())
}

fn handle_remove_track(
    conn: &mut DBusConnection,
    msg: &DBusMessage,
    ctx: &mut TracklistContext,
) -> DBusHandlerResult {
    let Some(track_id_str) = msg.args.first().and_then(DBusArg::as_str) else {
        return DBusHandlerResult::NotYetHandled;
    };
    let Some(track_id) = parse_mpris_track_id(track_id_str) else {
        return conn.send_error(
            DBUS_ERROR_UNKNOWN_OBJECT,
            format!("Invalid track id: {track_id_str}"),
        );
    };

    match ctx.playlist.index_of_id(track_id) {
        Some(idx) => {
            ctx.playlist.remove_one(idx);
            conn.send_reply(Vec::new())
        }
        None => conn.send_error(
            DBUS_ERROR_UNKNOWN_OBJECT,
            format!("Invalid track id: {track_id_str}"),
        ),
    }
}

fn handle_get_tracks_metadata(
    conn: &mut DBusConnection,
    msg: &DBusMessage,
    ctx: &TracklistContext,
) -> DBusHandlerResult {
    let Some(DBusArg::Array(track_ids)) = msg.args.first() else {
        return conn.send_error(DBUS_ERROR_INVALID_ARGS, "Invalid arguments");
    };

    let mut metadata_list = Vec::with_capacity(track_ids.len());
    for entry in track_ids {
        let Some(track_id_str) = entry.as_str() else {
            return conn.send_error(DBUS_ERROR_INVALID_ARGS, "Invalid arguments");
        };
        let Some(track_id) = parse_mpris_track_id(track_id_str) else {
            return conn.send_error(
                DBUS_ERROR_UNKNOWN_OBJECT,
                format!("Invalid track id: {track_id_str}"),
            );
        };
        let Some(idx) = ctx.playlist.index_of_id(track_id) else {
            return conn.send_error(
                DBUS_ERROR_UNKNOWN_OBJECT,
                format!("Invalid track id: {track_id_str}"),
            );
        };
        if let Some(item) = ctx.playlist.get(idx) {
            metadata_list.push(build_track_metadata(item));
        }
    }

    conn.send_reply(vec![DBusArg::Array(metadata_list)])
}

/// Dispatches incoming D-Bus messages targeting the MPRIS v2.2 TrackList interface
/// (`handle_tracklist`).
pub fn handle_tracklist(
    conn: &mut DBusConnection,
    msg: &DBusMessage,
    ctx: &mut TracklistContext,
) -> DBusHandlerResult {
    if msg.is_method_call(DBUS_INTERFACE_PROPERTIES, "Get") {
        return handle_get_property(conn, msg, ctx);
    }
    if msg.is_method_call(DBUS_INTERFACE_PROPERTIES, "GetAll") {
        return handle_get_all_properties(conn, msg, ctx);
    }
    if msg.is_method_call(DBUS_MPRIS_TRACKLIST_INTERFACE, "GoTo") {
        return handle_go_to(conn, msg, ctx);
    }
    if msg.is_method_call(DBUS_MPRIS_TRACKLIST_INTERFACE, "AddTrack") {
        return handle_add_track(conn, msg, ctx);
    }
    if msg.is_method_call(DBUS_MPRIS_TRACKLIST_INTERFACE, "RemoveTrack") {
        return handle_remove_track(conn, msg, ctx);
    }
    if msg.is_method_call(DBUS_MPRIS_TRACKLIST_INTERFACE, "GetTracksMetadata") {
        return handle_get_tracks_metadata(conn, msg, ctx);
    }
    DBusHandlerResult::NotYetHandled
}

/// Emits TrackList `PropertiesChanged`, `TrackAdded`, and `TrackRemoved` D-Bus signals
/// for the supplied change set (`TrackListPropertiesChangedEmit`).
pub fn tracklist_properties_changed_emit(
    conn: &mut DBusConnection,
    ctx: &TracklistContext,
    changed: &TracklistChangedProperties,
) -> VlcResult<()> {
    if ctx.dead {
        return Ok(());
    }

    let mut invalidated = Vec::new();
    if changed.tracks_invalidated {
        invalidated.push(DBusArg::String("Tracks".to_string()));
    }
    conn.send_signal(
        DBUS_MPRIS_OBJECT_PATH,
        DBUS_INTERFACE_PROPERTIES,
        "PropertiesChanged",
        vec![
            DBusArg::String(DBUS_MPRIS_TRACKLIST_INTERFACE.to_string()),
            DBusArg::Dict(BTreeMap::new()),
            DBusArg::Array(invalidated),
        ],
    );

    let mut added_cursor = changed.added_tracks.as_ref();
    while let Some(added) = added_cursor {
        let mut has_previous = added.has_previous;
        let mut previous_id = added.after_track;
        for item in &added.items {
            let after_path = if has_previous {
                format_mpris_track_id(previous_id)
            } else {
                DBUS_MPRIS_NOTRACK.to_string()
            };
            conn.send_signal(
                DBUS_MPRIS_OBJECT_PATH,
                DBUS_MPRIS_TRACKLIST_INTERFACE,
                "TrackAdded",
                vec![build_track_metadata(item), DBusArg::ObjectPath(after_path)],
            );
            has_previous = true;
            previous_id = item.id();
        }
        added_cursor = tracklist_append_event_next(Some(added));
    }

    let mut removed_cursor = changed.removed_tracks.as_ref();
    while let Some(removed) = removed_cursor {
        for &track_id in &removed.removed_tracks {
            conn.send_signal(
                DBUS_MPRIS_OBJECT_PATH,
                DBUS_MPRIS_TRACKLIST_INTERFACE,
                "TrackRemoved",
                vec![DBusArg::ObjectPath(format_mpris_track_id(track_id))],
            );
        }
        removed_cursor = tracklist_remove_event_next(Some(removed));
    }

    Ok(())
}

/// Upstream-named alias for `tracklist_properties_changed_emit`.
#[allow(non_snake_case)]
pub fn TrackListPropertiesChangedEmit(
    conn: &mut DBusConnection,
    ctx: &TracklistContext,
    changed: &TracklistChangedProperties,
) -> VlcResult<()> {
    tracklist_properties_changed_emit(conn, ctx, changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_track_id_roundtrip() {
        assert_eq!(
            DBUS_MPRIS_TRACKLIST_INTERFACE,
            "org.mpris.MediaPlayer2.TrackList"
        );
        assert_eq!(
            DBUS_MPRIS_TRACKLIST_PATH,
            "/org/mpris/MediaPlayer2/TrackList"
        );
        assert_eq!(
            DBUS_MPRIS_NOTRACK,
            "/org/mpris/MediaPlayer2/TrackList/NoTrack"
        );
        assert_eq!(
            DBUS_MPRIS_APPEND,
            "/org/mpris/MediaPlayer2/TrackList/Append"
        );

        let path = format_mpris_track_id(42);
        assert_eq!(path, "/org/videolan/vlc/playlist/42");
        assert_eq!(parse_mpris_track_id(&path), Some(42));
        assert_eq!(parse_mpris_track_id(DBUS_MPRIS_NOTRACK), None);
        assert_eq!(parse_mpris_track_id("/org/videolan/vlc/playlist/"), None);
        assert_eq!(parse_mpris_track_id("/org/videolan/vlc/playlist/abc"), None);
    }

    #[test]
    fn append_and_remove_event_chains() {
        let anchor = TracklistPlaylistItem::new(10, "file:///anchor.flac");
        let item1 = TracklistPlaylistItem::new(11, "file:///one.flac");
        let item2 = TracklistPlaylistItem::new(12, "file:///two.flac");
        let item3 = TracklistPlaylistItem::new(13, "file:///three.flac");

        let mut head = tracklist_append_event_create(Some(&anchor), &[item1.clone(), item2.clone()]);
        let tail = tracklist_append_event_create(None, std::slice::from_ref(&item3));
        head.set_next(Some(tail));

        assert!(head.has_previous);
        assert_eq!(head.after_track, 10);
        assert_eq!(head.change_ev.count, 2);
        let next = tracklist_append_event_next(Some(&head)).expect("tail append event");
        assert!(!next.has_previous);
        assert_eq!(next.after_track, 0);
        assert_eq!(next.items, vec![item3]);
        assert!(tracklist_append_event_next(Some(next)).is_none());
        tracklist_append_event_destroy(Some(head));

        let mut playlist = TracklistPlaylist::new();
        playlist.insert_item(0, anchor);
        playlist.insert_item(1, item1);
        playlist.insert_item(2, item2);

        let rem = tracklist_remove_event_create(&playlist, 1, 2).expect("valid remove range");
        assert_eq!(rem.change_ev.count, 2);
        assert_eq!(rem.removed_tracks, vec![11, 12]);
        assert!(tracklist_remove_event_next(Some(&rem)).is_none());
        tracklist_remove_event_destroy(Some(rem));

        let err = tracklist_remove_event_create(&playlist, 2, 5).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn handle_tracklist_methods_and_properties() {
        let mut conn = DBusConnection::new();
        let mut ctx = TracklistContext::new();

        // AddTrack at end, then at start, then play second.
        let add1 = DBusMessage::new(
            DBUS_MPRIS_TRACKLIST_INTERFACE,
            "AddTrack",
            vec![
                DBusArg::String("file:///a.mp3".to_string()),
                DBusArg::ObjectPath(DBUS_MPRIS_APPEND.to_string()),
                DBusArg::Bool(false),
            ],
        );
        assert_eq!(handle_tracklist(&mut conn, &add1, &mut ctx), DBusHandlerResult::Handled);

        let add2 = DBusMessage::new(
            DBUS_MPRIS_TRACKLIST_INTERFACE,
            "AddTrack",
            vec![
                DBusArg::String("file:///b.mp3".to_string()),
                DBusArg::ObjectPath(DBUS_MPRIS_NOTRACK.to_string()),
                DBusArg::Bool(true),
            ],
        );
        assert_eq!(handle_tracklist(&mut conn, &add2, &mut ctx), DBusHandlerResult::Handled);
        assert_eq!(ctx.playlist.len(), 2);
        assert_eq!(ctx.playlist.current_index(), Some(0));
        assert_eq!(ctx.playlist.get(0).unwrap().mrl(), "file:///b.mp3");

        let first_id = ctx.playlist.get(0).unwrap().id();
        let second_id = ctx.playlist.get(1).unwrap().id();

        // GoTo second track
        let goto = DBusMessage::new(
            DBUS_MPRIS_TRACKLIST_INTERFACE,
            "GoTo",
            vec![DBusArg::ObjectPath(format_mpris_track_id(second_id))],
        );
        assert_eq!(handle_tracklist(&mut conn, &goto, &mut ctx), DBusHandlerResult::Handled);
        assert_eq!(ctx.playlist.current_index(), Some(1));

        // Properties.Get CanEditTracks
        let get_prop = DBusMessage::new(
            DBUS_INTERFACE_PROPERTIES,
            "Get",
            vec![
                DBusArg::String(DBUS_MPRIS_TRACKLIST_INTERFACE.to_string()),
                DBusArg::String("CanEditTracks".to_string()),
            ],
        );
        assert_eq!(
            handle_tracklist(&mut conn, &get_prop, &mut ctx),
            DBusHandlerResult::Handled
        );
        assert_eq!(
            conn.replies.last(),
            Some(&DBusReply::MethodReturn(vec![DBusArg::Bool(true)]))
        );

        // GetTracksMetadata for both tracks
        let get_meta = DBusMessage::new(
            DBUS_MPRIS_TRACKLIST_INTERFACE,
            "GetTracksMetadata",
            vec![DBusArg::Array(vec![
                DBusArg::ObjectPath(format_mpris_track_id(first_id)),
                DBusArg::ObjectPath(format_mpris_track_id(second_id)),
            ])],
        );
        assert_eq!(
            handle_tracklist(&mut conn, &get_meta, &mut ctx),
            DBusHandlerResult::Handled
        );
        assert!(matches!(conn.replies.last(), Some(DBusReply::MethodReturn(_))));

        // RemoveTrack unknown id yields UnknownObject error, valid id removes track
        let rem_bad = DBusMessage::new(
            DBUS_MPRIS_TRACKLIST_INTERFACE,
            "RemoveTrack",
            vec![DBusArg::ObjectPath(format_mpris_track_id(9999))],
        );
        assert_eq!(
            handle_tracklist(&mut conn, &rem_bad, &mut ctx),
            DBusHandlerResult::Handled
        );
        assert!(matches!(
            conn.replies.last(),
            Some(DBusReply::Error { name, .. }) if name == DBUS_ERROR_UNKNOWN_OBJECT
        ));

        let rem_ok = DBusMessage::new(
            DBUS_MPRIS_TRACKLIST_INTERFACE,
            "RemoveTrack",
            vec![DBusArg::ObjectPath(format_mpris_track_id(first_id))],
        );
        assert_eq!(
            handle_tracklist(&mut conn, &rem_ok, &mut ctx),
            DBusHandlerResult::Handled
        );
        assert_eq!(ctx.playlist.len(), 1);
        assert_eq!(ctx.playlist.current_index(), Some(0));
    }

    #[test]
    fn properties_changed_emit_generates_signals() {
        let mut conn = DBusConnection::new();
        let ctx = TracklistContext::new();

        let anchor = TracklistPlaylistItem::new(5, "file:///anchor.ogg");
        let added_a = TracklistPlaylistItem::new(6, "file:///a.ogg");
        let mut added_b = TracklistPlaylistItem::new(7, "file:///b.ogg");
        added_b.duration = vlc_tick_from_sec(12);

        let mut changed = TracklistChangedProperties::new();
        changed.tracks_invalidated = true;
        changed.added_tracks = Some(tracklist_append_event_create(
            Some(&anchor),
            &[added_a, added_b],
        ));
        changed.removed_tracks = Some(TracklistRemoveEvent {
            change_ev: TracklistChangeEvent::new(1),
            removed_tracks: vec![4],
        });

        TrackListPropertiesChangedEmit(&mut conn, &ctx, &changed).expect("emit succeeds");
        assert_eq!(conn.signals.len(), 4);
        assert_eq!(conn.signals[0].name, "PropertiesChanged");
        assert_eq!(conn.signals[1].name, "TrackAdded");
        assert_eq!(
            conn.signals[1].args.get(1),
            Some(&DBusArg::ObjectPath(format_mpris_track_id(5)))
        );
        assert_eq!(conn.signals[2].name, "TrackAdded");
        assert_eq!(
            conn.signals[2].args.get(1),
            Some(&DBusArg::ObjectPath(format_mpris_track_id(6)))
        );
        assert_eq!(conn.signals[3].name, "TrackRemoved");
        assert_eq!(
            conn.signals[3].args.first(),
            Some(&DBusArg::ObjectPath(format_mpris_track_id(4)))
        );
    }
}
