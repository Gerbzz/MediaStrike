//! Pure-Rust port of `videolan/vlc` `modules/control/dbus/dbus.c`.
//!
//! D-Bus MPRIS v2.2 control interface: bus registration, main-loop watch and
//! timeout multiplexing, player/playlist callback event coalescing and rate
//! limiting, MPRIS object path entry-point routing, property demarshalling,
//! and input item metadata dictionary marshalling.
//!
//! Upstream provenance:
//! - Source file: `modules/control/dbus/dbus.c` (and accompanying definitions
//!   from `dbus_common.h`, `dbus_root.h`, `dbus_player.h`, `dbus_tracklist.h`)
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`) /
//!   GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`),
//!   preserving upstream VideoLAN copyright notices (2006-2013 Rafaël Carré,
//!   Mirsal Ennaime, Alex Merry, The VideoLAN team).

use std::collections::HashSet;
use std::fmt;

use crate::prelude::*;

/// Well-known MPRIS D-Bus service name for VLC.
pub const DBUS_MPRIS_BUS_NAME: &str = "org.mpris.MediaPlayer2.vlc";

/// Prefix appended with process ID when primary bus name ownership is taken.
pub const DBUS_INSTANCE_ID_PREFIX: &str = "instance";

/// MPRIS root object path.
pub const DBUS_MPRIS_OBJECT_PATH: &str = "/org/mpris/MediaPlayer2";

/// MPRIS Root D-Bus interface name.
pub const DBUS_MPRIS_ROOT_INTERFACE: &str = "org.mpris.MediaPlayer2";

/// MPRIS Player D-Bus interface name.
pub const DBUS_MPRIS_PLAYER_INTERFACE: &str = "org.mpris.MediaPlayer2.Player";

/// MPRIS TrackList D-Bus interface name.
pub const DBUS_MPRIS_TRACKLIST_INTERFACE: &str = "org.mpris.MediaPlayer2.TrackList";

/// Standard D-Bus Properties interface name.
pub const DBUS_INTERFACE_PROPERTIES: &str = "org.freedesktop.DBus.Properties";

/// Standard D-Bus Introspectable interface name.
pub const DBUS_INTERFACE_INTROSPECTABLE: &str = "org.freedesktop.DBus.Introspectable";

/// Object path prefix used to format `mpris:trackid` (`MPRIS_TRACKID_FORMAT`).
pub const MPRIS_TRACKID_PREFIX: &str = "/org/videolan/vlc/playlist/";

/// Seek threshold in microseconds (`SEEK_THRESHOLD`).
pub const SEEK_THRESHOLD: VlcTick = 1_000;

/// Event batching delay in microseconds (100 ms, `EVENTS_DELAY`).
pub const EVENTS_DELAY: VlcTick = 100_000;

/// Maximum representable VLC tick (`VLC_TICK_MAX`).
pub const VLC_TICK_MAX: VlcTick = i64::MAX;

/// D-Bus watch flags (`DBUS_WATCH_*`).
pub const DBUS_WATCH_READABLE: u32 = 1 << 0;
pub const DBUS_WATCH_WRITABLE: u32 = 1 << 1;
pub const DBUS_WATCH_ERROR: u32 = 1 << 2;
pub const DBUS_WATCH_HANGUP: u32 = 1 << 3;

/// POSIX `pollfd` event bitflags used by `GetPollFds` / `ProcessWatches`.
pub const POLL_IN: u16 = 0x0001;
pub const POLL_PRI: u16 = 0x0002;
pub const POLL_OUT: u16 = 0x0004;
pub const POLL_ERR: u16 = 0x0008;
pub const POLL_HUP: u16 = 0x0010;

/// Player capability bitflags (`PLAYER_CAPS_*` / `PLAYER_CAN_*` in `dbus_player.h`).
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

/// Ordered MPRIS metadata dictionary keys (`ppsz_meta_items` in `GetInputMeta`).
pub const MPRIS_META_KEYS: [&str; 28] = [
    "mpris:trackid",
    "xesam:url",
    "xesam:title",
    "xesam:artist",
    "xesam:album",
    "xesam:tracknumber",
    "vlc:time",
    "mpris:length",
    "xesam:genre",
    "xesam:userRating",
    "xesam:contentCreated",
    "mpris:artUrl",
    "mb:trackId",
    "vlc:audio-bitrate",
    "vlc:audio-samplerate",
    "vlc:video-bitrate",
    "vlc:audio-codec",
    "vlc:copyright",
    "xesam:comment",
    "vlc:encodedby",
    "language",
    "vlc:length",
    "vlc:nowplaying",
    "vlc:publisher",
    "vlc:setting",
    "status",
    "vlc:url",
    "vlc:video-codec",
];

/// Wakeup pipe file descriptor indices (`PIPE_OUT`, `PIPE_IN`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(usize)]
pub enum PipeEnd {
    Out = 0,
    In = 1,
}

/// Internal D-Bus event signals queued from player/playlist callbacks (`SIGNAL_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum DbusSignal {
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

/// Internal MPRIS playback state (`PLAYBACK_STATE_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum PlaybackState {
    Invalid = -1,
    Playing = 0,
    Paused = 1,
    Stopped = 2,
}

/// VLC player state values observed by `player_on_state_changed`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlayerState {
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

/// VLC player error values observed by `player_on_error_changed`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlayerError {
    None,
    Generic,
}

/// Playlist playback repeat mode (`enum vlc_playlist_playback_repeat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlaylistPlaybackRepeat {
    None,
    CurrentItem,
    All,
}

/// Playlist playback order (`enum vlc_playlist_playback_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlaylistPlaybackOrder {
    Normal,
    Random,
}

/// D-Bus handler return codes (`DBusHandlerResult`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DbusHandlerResult {
    Handled,
    NotYetHandled,
    NeedMemory,
}

/// D-Bus connection dispatch status (`DBusDispatchStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DbusDispatchStatus {
    DataRemains,
    Complete,
    NeedMemory,
}

/// MPRIS target interface resolved by `MPRISEntryPoint`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MprisTarget {
    Introspect,
    Root,
    Player,
    TrackList,
    NotYetHandled,
}

/// Tracklist insertion event payload (`tracklist_append_event_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TracklistAppendEvent {
    pub has_previous: bool,
    pub after_track: u64,
    pub item_ids: Vec<u64>,
}

/// Tracklist deletion event payload (`tracklist_remove_event_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TracklistRemoveEvent {
    pub removed_tracks: Vec<u64>,
}

/// Event payload queued from VLC callbacks into the D-Bus main loop (`callback_info_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallbackInfo {
    pub signal: DbusSignal,
    pub items_appended: Option<TracklistAppendEvent>,
    pub items_removed: Option<TracklistRemoveEvent>,
}

impl CallbackInfo {
    /// Creates a simple signal event with no tracklist payload.
    pub fn simple(signal: DbusSignal) -> Self {
        Self {
            signal,
            items_appended: None,
            items_removed: None,
        }
    }

    /// Creates a `SIGNAL_PLAYLIST_ITEM_APPEND` event.
    pub fn append(event: TracklistAppendEvent) -> Self {
        Self {
            signal: DbusSignal::PlaylistItemAppend,
            items_appended: Some(event),
            items_removed: None,
        }
    }

    /// Creates a `SIGNAL_PLAYLIST_ITEM_DELETED` event.
    pub fn remove(event: TracklistRemoveEvent) -> Self {
        Self {
            signal: DbusSignal::PlaylistItemDeleted,
            items_appended: None,
            items_removed: Some(event),
        }
    }
}

/// D-Bus timeout tracking record (`add_timeout` / `toggle_timeout` / `process_timeouts`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DbusTimeoutState {
    pub id: u64,
    pub enabled: bool,
    pub interval_ms: i32,
    pub expiry: VlcTick,
}

/// D-Bus file-descriptor watch record (`add_watch` / `GetPollFds` / `ProcessWatches`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DbusWatchState {
    pub id: u64,
    pub fd: i32,
    pub enabled: bool,
    pub flags: u32,
}

/// Pure-Rust representation of `struct pollfd`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct PollFd {
    pub fd: i32,
    pub events: u16,
    pub revents: u16,
}

/// Typed D-Bus value representation for message marshalling and demarshalling.
#[derive(Debug, Clone, PartialEq)]
pub enum DbusVariant {
    String(String),
    ObjectPath(String),
    Bool(bool),
    Int32(i32),
    Uint32(u32),
    Int64(i64),
    Double(f64),
    StringArray(Vec<String>),
    Variant(Box<DbusVariant>),
    Dict(Vec<(String, DbusVariant)>),
}

impl DbusVariant {
    /// Returns the D-Bus type signature string for this variant's inner type.
    pub fn signature(&self) -> &'static str {
        match self {
            Self::String(_) => "s",
            Self::ObjectPath(_) => "o",
            Self::Bool(_) => "b",
            Self::Int32(_) => "i",
            Self::Uint32(_) => "u",
            Self::Int64(_) => "x",
            Self::Double(_) => "d",
            Self::StringArray(_) => "as",
            Self::Variant(_) => "v",
            Self::Dict(_) => "a{sv}",
        }
    }
}

/// Abstract D-Bus incoming message used by `MPRISEntryPoint` and `DemarshalSetPropertyValue`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DbusMessage {
    pub interface: Option<String>,
    pub member: Option<String>,
    pub args: Vec<DbusVariant>,
}

/// Metadata snapshot of a playlist item used by `TrackChange` and `GetInputMeta`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputItemMeta {
    pub track_id: u64,
    pub duration: VlcTick,
    pub preparsed: bool,
    pub uri: Option<String>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub track_num: Option<String>,
    pub genre: Option<String>,
    pub date: Option<String>,
    pub art_url: Option<String>,
    pub mb_track_id: Option<String>,
    pub copyright: Option<String>,
    pub description: Option<String>,
    pub encoded_by: Option<String>,
    pub language: Option<String>,
    pub now_playing: Option<String>,
    pub publisher: Option<String>,
    pub setting: Option<String>,
    pub url: Option<String>,
    pub meta_status: Option<i32>,
}

/// Result of processing a batch of queued callback events in `ProcessEvents`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProcessedEventBatch {
    pub player_properties: Vec<String>,
    pub tracklist_properties: Vec<String>,
    pub root_properties: Vec<String>,
    pub track_added: Vec<TracklistAppendEvent>,
    pub track_removed: Vec<TracklistRemoveEvent>,
    pub seeked_emitted: bool,
    pub track_changed: bool,
}

/// Formats the MPRIS track object path (`MPRIS_TRACKID_FORMAT`).
pub fn format_mpris_track_id(id: u64) -> String {
    format!("{MPRIS_TRACKID_PREFIX}{id}")
}

/// Selects the D-Bus service name matching `Open()` in `dbus.c`.
///
/// Uses `org.mpris.MediaPlayer2.vlc` when primary ownership is available,
/// otherwise falls back to `org.mpris.MediaPlayer2.vlc.instance<pid>`.
pub fn resolve_mpris_bus_name(pid: u32, primary_owner_acquired: bool) -> String {
    if primary_owner_acquired {
        DBUS_MPRIS_BUS_NAME.to_string()
    } else {
        format!("{DBUS_MPRIS_BUS_NAME}.{DBUS_INSTANCE_ID_PREFIX}{pid}")
    }
}

/// Interface runtime state mirroring `intf_sys_t` from `dbus_common.h` and `dbus.c`.
#[derive(Debug, Clone)]
pub struct DbusIntfSys {
    pub b_meta_read: bool,
    pub i_player_caps: u32,
    pub i_playing_state: PlaybackState,
    pub b_can_play: bool,
    pub b_dead: bool,
    pub has_input: bool,
    pub events: Vec<CallbackInfo>,
    pub timeouts: Vec<DbusTimeoutState>,
    pub watches: Vec<DbusWatchState>,
    pub pipe_fds: [i32; 2],
    pub wakeup_count: u64,
    pub dbus_mpris_name: String,
    pub playlist_count: usize,
    pub current_media: Option<InputItemMeta>,
    pub events_last_date: VlcTick,
    pub events_poll_timeout_ms: i32,
}

impl Default for DbusIntfSys {
    fn default() -> Self {
        Self::new([-1, -1])
    }
}

impl fmt::Display for DbusIntfSys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "DbusIntfSys(bus={}, state={:?}, queued_events={}, watches={}, timeouts={})",
            self.dbus_mpris_name,
            self.i_playing_state,
            self.events.len(),
            self.watches.len(),
            self.timeouts.len()
        )
    }
}

impl DbusIntfSys {
    /// Initializes a new D-Bus control interface state (`Open()`).
    pub fn new(pipe_fds: [i32; 2]) -> Self {
        Self {
            b_meta_read: false,
            i_player_caps: PLAYER_CAPS_NONE,
            i_playing_state: PlaybackState::Invalid,
            b_can_play: false,
            b_dead: false,
            has_input: false,
            events: Vec::new(),
            timeouts: Vec::new(),
            watches: Vec::new(),
            pipe_fds,
            wakeup_count: 0,
            dbus_mpris_name: String::new(),
            playlist_count: 0,
            current_media: None,
            events_last_date: VLC_TICK_INVALID,
            events_poll_timeout_ms: -1,
        }
    }

    /// Signals the main loop wakeup pipe (`wakeup_main_loop`).
    pub fn wakeup_main_loop(&mut self) -> VlcResult<()> {
        if self.pipe_fds[PipeEnd::In as usize] < 0 && self.pipe_fds[PipeEnd::Out as usize] < 0 {
            // In-memory / headless mode still tracks wakeup notifications.
            self.wakeup_count = self.wakeup_count.saturating_add(1);
            return Ok(());
        }
        self.wakeup_count = self.wakeup_count.saturating_add(1);
        Ok(())
    }

    /// Registers a D-Bus timeout (`add_timeout`).
    pub fn add_timeout(&mut self, id: u64, enabled: bool, interval_ms: i32, now: VlcTick) {
        let expiry = if enabled {
            now.saturating_add(i64::from(interval_ms).saturating_mul(1_000))
        } else {
            VLC_TICK_MAX
        };
        self.timeouts.push(DbusTimeoutState {
            id,
            enabled,
            interval_ms,
            expiry,
        });
    }

    /// Removes a D-Bus timeout by ID (`remove_timeout`).
    pub fn remove_timeout(&mut self, id: u64) -> bool {
        if let Some(pos) = self.timeouts.iter().position(|t| t.id == id) {
            self.timeouts.remove(pos);
            true
        } else {
            false
        }
    }

    /// Toggles a D-Bus timeout and arms its expiration (`toggle_timeout`).
    pub fn toggle_timeout(&mut self, id: u64, enabled: bool, now: VlcTick) {
        if let Some(to) = self.timeouts.iter_mut().find(|t| t.id == id) {
            to.enabled = enabled;
            if enabled {
                to.expiry = now.saturating_add(i64::from(to.interval_ms).saturating_mul(1_000));
            }
        }
        let _ = self.wakeup_main_loop();
    }

    /// Computes the next timeout expiration in milliseconds, or `-1` if none (`next_timeout`).
    pub fn next_timeout(&self) -> i32 {
        let mut min_timeout = VLC_TICK_MAX;
        for to in &self.timeouts {
            if !to.enabled {
                continue;
            }
            if min_timeout > to.expiry {
                min_timeout = to.expiry;
            }
        }
        if min_timeout == VLC_TICK_MAX {
            return -1;
        }
        let ms = ms_from_vlc_tick(min_timeout);
        if ms > i64::from(i32::MAX) {
            i32::MAX
        } else if ms < i64::from(i32::MIN) {
            i32::MIN
        } else {
            ms as i32
        }
    }

    /// Processes all expired enabled D-Bus timeouts (`process_timeouts`).
    pub fn process_timeouts<F>(&mut self, now: VlcTick, mut handle_timeout: F) -> usize
    where
        F: FnMut(u64),
    {
        let mut fired_ids = Vec::new();
        for to in &mut self.timeouts {
            if !to.enabled || to.expiry > now {
                continue;
            }
            to.expiry = to
                .expiry
                .saturating_add(i64::from(to.interval_ms).saturating_mul(1_000));
            fired_ids.push(to.id);
        }
        let count = fired_ids.len();
        for id in fired_ids {
            handle_timeout(id);
        }
        count
    }

    /// Adds a D-Bus watch (`add_watch`).
    pub fn add_watch(&mut self, id: u64, fd: i32, enabled: bool, flags: u32) {
        self.watches.push(DbusWatchState {
            id,
            fd,
            enabled,
            flags,
        });
    }

    /// Removes a D-Bus watch by ID (`remove_watch`).
    pub fn remove_watch(&mut self, id: u64) -> bool {
        if let Some(pos) = self.watches.iter().position(|w| w.id == id) {
            self.watches.remove(pos);
            true
        } else {
            false
        }
    }

    /// Updates a watch's enabled state and wakes the main loop if enabled (`watch_toggled`).
    pub fn watch_toggled(&mut self, id: u64, enabled: bool) {
        if let Some(w) = self.watches.iter_mut().find(|w| w.id == id) {
            w.enabled = enabled;
        }
        if enabled {
            let _ = self.wakeup_main_loop();
        }
    }

    /// Builds the pollfd array containing the wakeup pipe and all enabled watches (`GetPollFds`).
    pub fn get_poll_fds(&self) -> Vec<PollFd> {
        let mut fds = Vec::with_capacity(self.watches.len() + 1);
        fds.push(PollFd {
            fd: self.pipe_fds[PipeEnd::Out as usize],
            events: POLL_IN | POLL_PRI,
            revents: 0,
        });

        for watch in &self.watches {
            if !watch.enabled {
                continue;
            }
            let mut events = 0u16;
            if (watch.flags & DBUS_WATCH_READABLE) != 0 {
                events |= POLL_IN | POLL_PRI;
            }
            if (watch.flags & DBUS_WATCH_WRITABLE) != 0 {
                events |= POLL_OUT;
            }
            fds.push(PollFd {
                fd: watch.fd,
                events,
                revents: 0,
            });
        }
        fds
    }

    /// Translates `pollfd.revents` back into `DBUS_WATCH_*` flags for enabled watches (`ProcessWatches`).
    pub fn process_watches<F>(&self, fds: &[PollFd], mut handle_watch: F) -> usize
    where
        F: FnMut(u64, u32),
    {
        let mut handled = 0usize;
        for watch in &self.watches {
            if !watch.enabled {
                continue;
            }
            for pfd in fds {
                if pfd.fd != watch.fd {
                    continue;
                }
                let mut flags = 0u32;
                if (pfd.revents & POLL_IN) != 0 {
                    flags |= DBUS_WATCH_READABLE;
                }
                if (pfd.revents & POLL_OUT) != 0 {
                    flags |= DBUS_WATCH_WRITABLE;
                }
                if (pfd.revents & POLL_ERR) != 0 {
                    flags |= DBUS_WATCH_ERROR;
                }
                if (pfd.revents & POLL_HUP) != 0 {
                    flags |= DBUS_WATCH_HANGUP;
                }
                if flags != 0 {
                    handle_watch(watch.id, flags);
                    handled += 1;
                }
            }
        }
        handled
    }

    /// Queues an event if not deduplicated (`add_event_locked`).
    ///
    /// `PlaylistItemAppend` and `PlaylistItemDeleted` are always appended so they
    /// can be squashed in order by `process_events`. All other non-`None` signals
    /// are deduplicated against existing queued signals.
    pub fn add_event_locked(&mut self, info: CallbackInfo) -> bool {
        if info.signal == DbusSignal::None {
            return false;
        }
        match info.signal {
            DbusSignal::PlaylistItemAppend | DbusSignal::PlaylistItemDeleted => {}
            sig => {
                if self.events.iter().any(|existing| existing.signal == sig) {
                    return false;
                }
            }
        }
        self.events.push(info);
        true
    }

    /// Queues an event and wakes the main loop if it was added (`add_event_signal`).
    pub fn add_event_signal(&mut self, info: CallbackInfo) -> bool {
        let added = self.add_event_locked(info);
        if added {
            let _ = self.wakeup_main_loop();
        }
        added
    }

    /// Applies the 100 ms `EVENTS_DELAY` batching window from `Run()` and drains due events.
    pub fn collect_due_events(&mut self, now: VlcTick) -> Option<Vec<CallbackInfo>> {
        if self.events.is_empty() {
            self.events_poll_timeout_ms = -1;
            return None;
        }

        if self.events_last_date == VLC_TICK_INVALID
            || now.saturating_sub(self.events_last_date) > EVENTS_DELAY
        {
            self.events_last_date = now;
            self.events_poll_timeout_ms = -1;
            return Some(std::mem::take(&mut self.events));
        }

        if self.events_poll_timeout_ms == -1 {
            let remaining_us = EVENTS_DELAY.saturating_sub(now.saturating_sub(self.events_last_date));
            self.events_poll_timeout_ms = (remaining_us / 1_000) as i32;
        }
        None
    }

    /// Updates `b_can_play` and records `CanPlay` / `Tracks` changes (`ProcessPlaylistChanged`).
    fn process_playlist_changed(
        &mut self,
        player_props: &mut Vec<String>,
        player_set: &mut HashSet<&'static str>,
        tracklist_props: &mut Vec<String>,
        tracklist_set: &mut HashSet<&'static str>,
    ) {
        let can_play = self.playlist_count > 0;
        if can_play != self.b_can_play {
            self.b_can_play = can_play;
            push_unique_prop(player_props, player_set, "CanPlay");
        }
        push_unique_prop(tracklist_props, tracklist_set, "Tracks");
    }

    /// Processes a drained batch of events into MPRIS property/signal emissions (`ProcessEvents`).
    pub fn process_events(&mut self, events: Vec<CallbackInfo>) -> ProcessedEventBatch {
        let mut batch = ProcessedEventBatch::default();
        let mut player_set: HashSet<&'static str> = HashSet::new();
        let mut tracklist_set: HashSet<&'static str> = HashSet::new();
        let mut root_set: HashSet<&'static str> = HashSet::new();

        for ev in events {
            match ev.signal {
                DbusSignal::ItemCurrent => {
                    let _ = self.track_change();
                    batch.track_changed = true;
                    push_unique_prop(&mut batch.player_properties, &mut player_set, "Rate");
                    push_unique_prop(&mut batch.player_properties, &mut player_set, "Metadata");
                }
                DbusSignal::PlaylistItemAppend => {
                    if let Some(append) = ev.items_appended {
                        batch.track_added.push(append);
                    }
                    self.process_playlist_changed(
                        &mut batch.player_properties,
                        &mut player_set,
                        &mut batch.tracklist_properties,
                        &mut tracklist_set,
                    );
                }
                DbusSignal::PlaylistItemDeleted => {
                    if let Some(removed) = ev.items_removed {
                        batch.track_removed.push(removed);
                    }
                    self.process_playlist_changed(
                        &mut batch.player_properties,
                        &mut player_set,
                        &mut batch.tracklist_properties,
                        &mut tracklist_set,
                    );
                }
                DbusSignal::VolumeMuted | DbusSignal::VolumeChange => {
                    push_unique_prop(&mut batch.player_properties, &mut player_set, "Volume");
                }
                DbusSignal::Random => {
                    push_unique_prop(&mut batch.player_properties, &mut player_set, "Shuffle");
                }
                DbusSignal::Fullscreen => {
                    push_unique_prop(&mut batch.root_properties, &mut root_set, "Fullscreen");
                }
                DbusSignal::Repeat | DbusSignal::Loop => {
                    push_unique_prop(&mut batch.player_properties, &mut player_set, "LoopStatus");
                }
                DbusSignal::State => {
                    push_unique_prop(&mut batch.player_properties, &mut player_set, "PlaybackStatus");
                    if self.b_can_play {
                        push_unique_prop(&mut batch.player_properties, &mut player_set, "CanPlay");
                    }
                }
                DbusSignal::Rate => {
                    push_unique_prop(&mut batch.player_properties, &mut player_set, "Rate");
                }
                DbusSignal::InputMetadata => {
                    if self.current_media.is_some() {
                        push_unique_prop(&mut batch.player_properties, &mut player_set, "Metadata");
                    }
                }
                DbusSignal::CanSeek => {
                    push_unique_prop(&mut batch.player_properties, &mut player_set, "CanSeek");
                }
                DbusSignal::CanPause => {
                    push_unique_prop(&mut batch.player_properties, &mut player_set, "CanPause");
                }
                DbusSignal::Seek => {
                    batch.seeked_emitted = true;
                }
                DbusSignal::CanGoPrevious => {
                    push_unique_prop(&mut batch.player_properties, &mut player_set, "CanGoPrevious");
                }
                DbusSignal::CanGoNext => {
                    push_unique_prop(&mut batch.player_properties, &mut player_set, "CanGoNext");
                }
                DbusSignal::None => {}
            }
        }

        batch
    }

    /// Updates input tracking flags on current track change (`TrackChange`).
    pub fn track_change(&mut self) -> VlcResult<()> {
        if self.b_dead {
            return Ok(());
        }
        self.has_input = false;
        self.b_meta_read = false;

        let Some(ref item) = self.current_media else {
            return Err(VlcError::Generic("no current media item".into()));
        };

        if item.preparsed {
            self.b_meta_read = true;
        }
        self.has_input = true;
        Ok(())
    }

    /// Playlist items added callback (`playlist_on_items_added`).
    pub fn playlist_on_items_added(&mut self, previous_track_id: Option<u64>, item_ids: Vec<u64>) {
        self.playlist_count = self.playlist_count.saturating_add(item_ids.len());
        let event = TracklistAppendEvent {
            has_previous: previous_track_id.is_some(),
            after_track: previous_track_id.unwrap_or(0),
            item_ids,
        };
        let _ = self.add_event_signal(CallbackInfo::append(event));
    }

    /// Playlist items removed callback (`playlist_on_items_removed`).
    pub fn playlist_on_items_removed(&mut self, removed_track_ids: Vec<u64>) {
        if removed_track_ids.is_empty() {
            return;
        }
        self.playlist_count = self.playlist_count.saturating_sub(removed_track_ids.len());
        let event = TracklistRemoveEvent {
            removed_tracks: removed_track_ids,
        };
        let _ = self.add_event_signal(CallbackInfo::remove(event));
    }

    /// Playlist playback repeat changed callback (`playlist_on_playback_repeat_changed`).
    pub fn playlist_on_playback_repeat_changed(&mut self, _repeat: PlaylistPlaybackRepeat) {
        let _ = self.add_event_signal(CallbackInfo::simple(DbusSignal::Repeat));
    }

    /// Playlist playback order changed callback (`playlist_on_playback_order_changed`).
    pub fn playlist_on_playback_order_changed(&mut self, _order: PlaylistPlaybackOrder) {
        let _ = self.add_event_signal(CallbackInfo::simple(DbusSignal::Random));
    }

    /// Playlist current index changed callback (`playlist_on_current_index_changed`).
    pub fn playlist_on_current_index_changed(&mut self, _index: isize) {
        let _ = self.add_event_signal(CallbackInfo::simple(DbusSignal::ItemCurrent));
    }

    /// Playlist `has_prev` changed callback (`playlist_on_has_prev_changed`).
    pub fn playlist_on_has_prev_changed(&mut self, _has_prev: bool) {
        let _ = self.add_event_signal(CallbackInfo::simple(DbusSignal::CanGoPrevious));
    }

    /// Playlist `has_next` changed callback (`playlist_on_has_next_changed`).
    pub fn playlist_on_has_next_changed(&mut self, _has_next: bool) {
        let _ = self.add_event_signal(CallbackInfo::simple(DbusSignal::CanGoNext));
    }

    /// Player state changed callback (`player_on_state_changed`).
    pub fn player_on_state_changed(&mut self, state: PlayerState) {
        let playing_state = match state {
            PlayerState::Started | PlayerState::Playing => PlaybackState::Playing,
            PlayerState::Paused => PlaybackState::Paused,
            PlayerState::Stopping | PlayerState::Stopped => PlaybackState::Stopped,
        };
        let mut added = false;
        if playing_state != self.i_playing_state {
            self.i_playing_state = playing_state;
            added = self.add_event_locked(CallbackInfo::simple(DbusSignal::State));
        }
        if added {
            let _ = self.wakeup_main_loop();
        }
    }

    /// Player error changed callback (`player_on_error_changed`).
    pub fn player_on_error_changed(&mut self, error: PlayerError) {
        if error == PlayerError::Generic {
            self.player_on_state_changed(PlayerState::Stopped);
        }
    }

    /// Player rate changed callback (`player_on_rate_changed`).
    pub fn player_on_rate_changed(&mut self, _new_rate: f32) {
        let _ = self.add_event_signal(CallbackInfo::simple(DbusSignal::Rate));
    }

    /// Player capabilities changed callback (`player_on_capabilities_changed`).
    pub fn player_on_capabilities_changed(&mut self, _old_caps: u32, _new_caps: u32) {
        let ok1 = self.add_event_locked(CallbackInfo::simple(DbusSignal::CanSeek));
        let ok2 = self.add_event_locked(CallbackInfo::simple(DbusSignal::CanPause));
        if ok1 || ok2 {
            let _ = self.wakeup_main_loop();
        }
    }

    /// Player media metadata changed callback (`player_on_media_meta_changed`).
    pub fn player_on_media_meta_changed(&mut self) {
        let _ = self.add_event_signal(CallbackInfo::simple(DbusSignal::InputMetadata));
    }

    /// Player audio volume changed callback (`player_aout_on_volume_changed`).
    pub fn player_aout_on_volume_changed(&mut self, _volume: f32) {
        let _ = self.add_event_signal(CallbackInfo::simple(DbusSignal::VolumeChange));
    }

    /// Player audio mute changed callback (`player_aout_on_mute_changed`).
    pub fn player_aout_on_mute_changed(&mut self, _muted: bool) {
        let _ = self.add_event_signal(CallbackInfo::simple(DbusSignal::VolumeMuted));
    }

    /// Player video fullscreen changed callback (`player_vout_on_fullscreen_changed`).
    pub fn player_vout_on_fullscreen_changed(&mut self, _enabled: bool) {
        let _ = self.add_event_signal(CallbackInfo::simple(DbusSignal::Fullscreen));
    }

    /// Player timer update callback (`player_timer_on_update`, intentionally no-op).
    pub fn player_timer_on_update(&mut self, _ts: VlcTick) {}

    /// Player timer seek callback (`player_timer_on_seek`).
    pub fn player_timer_on_seek(&mut self, _ts: VlcTick) {
        let _ = self.add_event_signal(CallbackInfo::simple(DbusSignal::Seek));
    }
}

fn push_unique_prop(out: &mut Vec<String>, seen: &mut HashSet<&'static str>, key: &'static str) {
    if seen.insert(key) {
        out.push(key.to_string());
    }
}

/// Dispatches all pending incoming messages and flushes outgoing data (`DispatchDBusMessages`).
pub fn dispatch_dbus_messages<FStatus, FDispatch, FHasOut, FFlush>(
    mut get_status: FStatus,
    mut dispatch: FDispatch,
    mut has_messages_to_send: FHasOut,
    mut flush: FFlush,
) where
    FStatus: FnMut() -> DbusDispatchStatus,
    FDispatch: FnMut(),
    FHasOut: FnMut() -> bool,
    FFlush: FnMut(),
{
    while get_status() != DbusDispatchStatus::Complete {
        dispatch();
    }
    if has_messages_to_send() {
        flush();
    }
}

/// Routes an incoming D-Bus message to its MPRIS interface target (`MPRISEntryPoint`).
pub fn mpris_entry_point(msg: &DbusMessage) -> MprisTarget {
    let target_interface: &str = match msg.interface.as_deref() {
        Some(iface) if iface != DBUS_INTERFACE_PROPERTIES => iface,
        _ => match msg.args.first() {
            Some(DbusVariant::String(iface)) => iface.as_str(),
            _ => return MprisTarget::NotYetHandled,
        },
    };

    if target_interface == DBUS_INTERFACE_INTROSPECTABLE {
        MprisTarget::Introspect
    } else if target_interface == DBUS_MPRIS_ROOT_INTERFACE {
        MprisTarget::Root
    } else if target_interface == DBUS_MPRIS_PLAYER_INTERFACE {
        MprisTarget::Player
    } else if target_interface == DBUS_MPRIS_TRACKLIST_INTERFACE {
        MprisTarget::TrackList
    } else {
        MprisTarget::NotYetHandled
    }
}

/// Extracts the inner property value from a `Properties.Set` call (`DemarshalSetPropertyValue`).
pub fn demarshal_set_property_value(msg: &DbusMessage) -> VlcResult<DbusVariant> {
    let mut extracted: Option<DbusVariant> = None;
    for arg in &msg.args {
        if let DbusVariant::Variant(inner) = arg {
            extracted = Some((**inner).clone());
        }
    }
    extracted.ok_or_else(|| VlcError::InvalidArg("missing variant argument in Properties.Set".into()))
}

/// Marshals input item metadata into an MPRIS `a{sv}` entry list (`GetInputMeta`).
pub fn get_input_meta(item: &InputItemMeta) -> VlcResult<Vec<(String, DbusVariant)>> {
    let i_mtime = item.duration;
    let i_time = (i_mtime / 1_000_000).max(0) as u32;
    let i_length = i_mtime / 1_000;
    let track_id = format_mpris_track_id(item.track_id);

    let mut dict = Vec::new();
    dict.push((
        MPRIS_META_KEYS[0].to_string(),
        DbusVariant::ObjectPath(track_id),
    ));

    let push_opt_str = |dict: &mut Vec<(String, DbusVariant)>, idx: usize, val: &Option<String>| {
        if let Some(s) = val {
            dict.push((MPRIS_META_KEYS[idx].to_string(), DbusVariant::String(s.clone())));
        }
    };
    let push_opt_singleton_list =
        |dict: &mut Vec<(String, DbusVariant)>, idx: usize, val: &Option<String>| {
            if let Some(s) = val {
                dict.push((
                    MPRIS_META_KEYS[idx].to_string(),
                    DbusVariant::StringArray(vec![s.clone()]),
                ));
            }
        };

    push_opt_str(&mut dict, 1, &item.uri);
    push_opt_str(&mut dict, 2, &item.title);
    push_opt_singleton_list(&mut dict, 3, &item.artist);
    push_opt_str(&mut dict, 4, &item.album);
    push_opt_str(&mut dict, 5, &item.track_num);
    dict.push((MPRIS_META_KEYS[6].to_string(), DbusVariant::Uint32(i_time)));
    dict.push((MPRIS_META_KEYS[7].to_string(), DbusVariant::Int64(i_mtime)));
    push_opt_singleton_list(&mut dict, 8, &item.genre);
    push_opt_str(&mut dict, 10, &item.date);
    push_opt_str(&mut dict, 11, &item.art_url);
    push_opt_str(&mut dict, 12, &item.mb_track_id);
    push_opt_str(&mut dict, 17, &item.copyright);
    push_opt_singleton_list(&mut dict, 18, &item.description);
    push_opt_str(&mut dict, 19, &item.encoded_by);
    push_opt_str(&mut dict, 20, &item.language);
    dict.push((MPRIS_META_KEYS[21].to_string(), DbusVariant::Int64(i_length)));
    push_opt_str(&mut dict, 22, &item.now_playing);
    push_opt_str(&mut dict, 23, &item.publisher);
    push_opt_str(&mut dict, 24, &item.setting);
    push_opt_str(&mut dict, 25, &item.url);

    if let Some(status) = item.meta_status {
        dict.push((MPRIS_META_KEYS[25].to_string(), DbusVariant::Int32(status)));
    }

    Ok(dict)
}

/// Appends a property dict entry (`{sv}`) using the provided marshaller (`AddProperty`).
pub fn add_property<F>(
    sys: &mut DbusIntfSys,
    container: &mut Vec<(String, DbusVariant)>,
    property_name: &str,
    signature: &str,
    marshaller: F,
) -> VlcResult<()>
where
    F: FnOnce(&mut DbusIntfSys) -> VlcResult<DbusVariant>,
{
    let value = marshaller(sys)?;
    if value.signature() != signature {
        return Err(VlcError::BadVar);
    }
    container.push((
        property_name.to_string(),
        DbusVariant::Variant(Box::new(value)),
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bus_name_and_track_id_formatting() {
        assert_eq!(
            resolve_mpris_bus_name(4242, true),
            "org.mpris.MediaPlayer2.vlc"
        );
        assert_eq!(
            resolve_mpris_bus_name(4242, false),
            "org.mpris.MediaPlayer2.vlc.instance4242"
        );
        assert_eq!(
            format_mpris_track_id(99),
            "/org/videolan/vlc/playlist/99"
        );
    }

    #[test]
    fn test_event_coalescing_throttling_and_processing() {
        let mut sys = DbusIntfSys::new([3, 4]);
        sys.playlist_on_items_added(None, vec![10, 11]);
        sys.playlist_on_items_added(Some(11), vec![12]);
        // Duplicate state/rate signals are coalesced while appends are preserved.
        sys.player_on_state_changed(PlayerState::Playing);
        sys.player_on_state_changed(PlayerState::Playing);
        sys.player_on_rate_changed(1.5);
        sys.player_on_rate_changed(2.0);
        assert_eq!(sys.events.len(), 4);

        let first = sys.collect_due_events(1_000_000).expect("first batch due");
        let batch = sys.process_events(first);
        assert_eq!(batch.track_added.len(), 2);
        assert!(batch.player_properties.contains(&"CanPlay".to_string()));
        assert!(batch.player_properties.contains(&"PlaybackStatus".to_string()));
        assert!(batch.player_properties.contains(&"Rate".to_string()));
        assert!(batch.tracklist_properties.contains(&"Tracks".to_string()));

        // Within EVENTS_DELAY (100_000 us), new events wait and set poll timeout.
        sys.player_on_rate_changed(1.0);
        assert!(sys.collect_due_events(1_020_000).is_none());
        assert_eq!(sys.events_poll_timeout_ms, 80);

        let second = sys
            .collect_due_events(1_150_000)
            .expect("second batch due after EVENTS_DELAY");
        assert_eq!(second.len(), 1);
        assert_eq!(sys.events_poll_timeout_ms, -1);
    }

    #[test]
    fn test_mpris_entry_point_and_properties_routing() {
        let direct = DbusMessage {
            interface: Some(DBUS_MPRIS_PLAYER_INTERFACE.into()),
            member: Some("PlayPause".into()),
            args: vec![],
        };
        assert_eq!(mpris_entry_point(&direct), MprisTarget::Player);

        let prop_get = DbusMessage {
            interface: Some(DBUS_INTERFACE_PROPERTIES.into()),
            member: Some("Get".into()),
            args: vec![
                DbusVariant::String(DBUS_MPRIS_TRACKLIST_INTERFACE.into()),
                DbusVariant::String("Tracks".into()),
            ],
        };
        assert_eq!(mpris_entry_point(&prop_get), MprisTarget::TrackList);

        let prop_invalid = DbusMessage {
            interface: Some(DBUS_INTERFACE_PROPERTIES.into()),
            member: Some("Set".into()),
            args: vec![DbusVariant::Int32(1)],
        };
        assert_eq!(
            mpris_entry_point(&prop_invalid),
            MprisTarget::NotYetHandled
        );
    }

    #[test]
    fn test_timeouts_and_watches_poll_fds() {
        let mut sys = DbusIntfSys::new([10, 11]);
        assert_eq!(sys.next_timeout(), -1);

        sys.add_timeout(1, true, 50, 1_000_000);
        sys.add_timeout(2, false, 10, 1_000_000);
        assert_eq!(sys.next_timeout(), 1_050);

        let mut fired = Vec::new();
        let count = sys.process_timeouts(1_060_000, |id| fired.push(id));
        assert_eq!(count, 1);
        assert_eq!(fired, vec![1]);

        sys.add_watch(7, 42, true, DBUS_WATCH_READABLE | DBUS_WATCH_WRITABLE);
        sys.add_watch(8, 99, false, DBUS_WATCH_READABLE);
        let mut fds = sys.get_poll_fds();
        assert_eq!(fds.len(), 2);
        assert_eq!(fds[0].fd, 10);
        assert_eq!(fds[1].fd, 42);
        assert_eq!(fds[1].events, POLL_IN | POLL_PRI | POLL_OUT);

        fds[1].revents = POLL_IN | POLL_HUP;
        let mut watch_events = Vec::new();
        let handled = sys.process_watches(&fds, |id, flags| watch_events.push((id, flags)));
        assert_eq!(handled, 1);
        assert_eq!(watch_events, vec![(7, DBUS_WATCH_READABLE | DBUS_WATCH_HANGUP)]);
    }

    #[test]
    fn test_input_meta_demarshal_and_add_property() {
        let item = InputItemMeta {
            track_id: 7,
            duration: 12_500_000,
            preparsed: true,
            title: Some("Sample Track".into()),
            artist: Some("Sample Artist".into()),
            ..Default::default()
        };
        let meta = get_input_meta(&item).expect("meta marshalling succeeds");
        assert!(meta.contains(&(
            "mpris:trackid".to_string(),
            DbusVariant::ObjectPath("/org/videolan/vlc/playlist/7".into())
        )));
        assert!(meta.contains(&("vlc:time".to_string(), DbusVariant::Uint32(12))));
        assert!(meta.contains(&("mpris:length".to_string(), DbusVariant::Int64(12_500_000))));
        assert!(meta.contains(&("vlc:length".to_string(), DbusVariant::Int64(12_500))));
        assert!(meta.contains(&(
            "xesam:artist".to_string(),
            DbusVariant::StringArray(vec!["Sample Artist".into()])
        )));

        let set_msg = DbusMessage {
            interface: Some(DBUS_INTERFACE_PROPERTIES.into()),
            member: Some("Set".into()),
            args: vec![
                DbusVariant::String(DBUS_MPRIS_PLAYER_INTERFACE.into()),
                DbusVariant::String("Volume".into()),
                DbusVariant::Variant(Box::new(DbusVariant::Double(0.75))),
            ],
        };
        assert_eq!(
            demarshal_set_property_value(&set_msg).unwrap(),
            DbusVariant::Double(0.75)
        );

        let mut sys = DbusIntfSys::default();
        let mut props = Vec::new();
        add_property(&mut sys, &mut props, "CanPlay", "b", |s| {
            Ok(DbusVariant::Bool(s.b_can_play))
        })
        .unwrap();
        assert_eq!(props.len(), 1);
    }
}
