//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCMediaLibraryFolderObserver.m`
//! (and its paired declaration `VLCMediaLibraryFolderObserver.h`).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - Licensed under the GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//!   matching upstream `modules/gui/macosx/library/VLCMediaLibraryFolderObserver.m`
//!   (crate license `LGPL-2.1-or-later` / `GPL-2.0-or-later` compatible).
//!
//! This module models macOS `FSEventStream`-based folder observation for the VLC
//! media library in 100% safe, self-contained Rust:
//! - Notification & `NSUserDefaults` key constants (`VLCMediaLibraryFolderFSEvent`,
//!   `VLCMediaLibraryFolderFSLastEventIdPrefix`)
//! - `FSEventStream` configuration, creation flags, and lifecycle state machine
//!   (`Created` -> `Scheduled` -> `Running` -> `Stopped` -> `Invalidated` -> `Released`)
//! - `fs_event_callback` persisting `eventIds[0]` to defaults and posting
//!   `VLCMediaLibraryFolderFSEvent` notifications for the observed folder URL.

use std::collections::HashMap;

use crate::prelude::*;

/// Notification name posted when an observed media library folder reports FS events.
pub const VLC_MEDIA_LIBRARY_FOLDER_FS_EVENT: &str = "VLCMediaLibraryFolderFSEvent";

/// Key prefix used in user defaults to persist the last processed `FSEventStreamEventId`.
pub const VLC_MEDIA_LIBRARY_FOLDER_FS_LAST_EVENT_ID_PREFIX: &str =
    "VLCMediaLibraryFolderFSLastEventId_";

/// Exact upstream Objective-C symbol alias for [`VLC_MEDIA_LIBRARY_FOLDER_FS_EVENT`].
#[allow(non_upper_case_globals)]
pub const VLCMediaLibraryFolderFSEvent: &str = VLC_MEDIA_LIBRARY_FOLDER_FS_EVENT;

/// Exact upstream Objective-C symbol alias for
/// [`VLC_MEDIA_LIBRARY_FOLDER_FS_LAST_EVENT_ID_PREFIX`].
#[allow(non_upper_case_globals)]
pub const VLCMediaLibraryFolderFSLastEventIdPrefix: &str =
    VLC_MEDIA_LIBRARY_FOLDER_FS_LAST_EVENT_ID_PREFIX;

/// Event identifier type matching CoreServices `FSEventStreamEventId`.
pub type FsEventStreamEventId = u64;

/// Event flags type matching CoreServices `FSEventStreamEventFlags`.
pub type FsEventStreamEventFlags = u32;

/// Stream creation flags type matching CoreServices `FSEventStreamCreateFlags`.
pub type FsEventStreamCreateFlags = u32;

/// Sentinel matching `kFSEventStreamEventIdSinceNow` (`0xFFFFFFFFFFFFFFFFULL`).
pub const FSEVENT_STREAM_EVENT_ID_SINCE_NOW: FsEventStreamEventId = u64::MAX;

/// Flag matching `kFSEventStreamCreateFlagUseCFTypes`.
pub const FSEVENT_STREAM_CREATE_FLAG_USE_CF_TYPES: FsEventStreamCreateFlags = 0x0000_0001;

/// Flag matching `kFSEventStreamCreateFlagIgnoreSelf`.
pub const FSEVENT_STREAM_CREATE_FLAG_IGNORE_SELF: FsEventStreamCreateFlags = 0x0000_0008;

/// Default coalescing latency passed to `FSEventStreamCreate` (`3.0` seconds).
pub const DEFAULT_FS_EVENT_LATENCY_SECS: f64 = 3.0;

/// Default coalescing latency expressed as a VLC microsecond tick (`VlcTick`).
pub const DEFAULT_FS_EVENT_LATENCY_TICK: VlcTick = vlc_tick_from_sec(3);

/// Background dispatch queue label mirroring
/// `dispatch_get_global_queue(DISPATCH_QUEUE_PRIORITY_BACKGROUND, 0)`.
pub const DISPATCH_QUEUE_PRIORITY_BACKGROUND_LABEL: &str =
    "com.apple.root.background-qos";

/// Key-value persistence abstraction mirroring `NSUserDefaults.standardUserDefaults`.
pub trait DefaultsStore {
    /// Reads an unsigned 64-bit integer stored for `key`, if present.
    fn get_u64(&self, key: &str) -> Option<u64>;

    /// Stores an unsigned 64-bit integer under `key`.
    fn set_u64(&mut self, key: &str, value: u64);
}

/// Deterministic in-memory implementation of [`DefaultsStore`] for testing and headless use.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct InMemoryDefaultsStore {
    entries: HashMap<String, u64>,
}

impl InMemoryDefaultsStore {
    /// Creates an empty defaults store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Removes a stored key, returning its previous value if present.
    pub fn remove(&mut self, key: &str) -> Option<u64> {
        self.entries.remove(key)
    }

    /// Returns the number of stored entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if no entries are stored.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl DefaultsStore for InMemoryDefaultsStore {
    fn get_u64(&self, key: &str) -> Option<u64> {
        self.entries.get(key).copied()
    }

    fn set_u64(&mut self, key: &str, value: u64) {
        self.entries.insert(key.to_string(), value);
    }
}

/// Notification payload emitted when [`fs_event_callback`] observes filesystem changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FsEventNotification {
    /// Notification name (typically [`VLC_MEDIA_LIBRARY_FOLDER_FS_EVENT`]).
    pub name: String,
    /// Observed folder URL associated with the notification (`observer.url`).
    pub object_url: String,
}

/// Notification dispatch abstraction mirroring `NSNotificationCenter.defaultCenter`.
pub trait NotificationCenter {
    /// Posts a notification with `name` and associated `object_url`.
    fn post_notification(&mut self, name: &str, object_url: &str);
}

/// Deterministic in-memory [`NotificationCenter`] recording posted notifications.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct InMemoryNotificationCenter {
    posted: Vec<FsEventNotification>,
}

impl InMemoryNotificationCenter {
    /// Creates an empty notification center.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns all posted notifications in emission order.
    pub fn posted(&self) -> &[FsEventNotification] {
        &self.posted
    }

    /// Clears all recorded notifications.
    pub fn clear(&mut self) {
        self.posted.clear();
    }
}

impl NotificationCenter for InMemoryNotificationCenter {
    fn post_notification(&mut self, name: &str, object_url: &str) {
        self.posted.push(FsEventNotification {
            name: name.to_string(),
            object_url: object_url.to_string(),
        });
    }
}

/// Lifecycle state of an `FSEventStream` matching CoreServices stream operations.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FsEventStreamState {
    /// Stream created via `FSEventStreamCreate`.
    Created,
    /// Stream bound to a dispatch queue via `FSEventStreamSetDispatchQueue`.
    Scheduled,
    /// Stream actively delivering events via `FSEventStreamStart`.
    Running,
    /// Stream paused via `FSEventStreamStop`.
    Stopped,
    /// Stream invalidated via `FSEventStreamInvalidate`.
    Invalidated,
    /// Stream released via `FSEventStreamRelease`.
    Released,
}

/// Configuration parameters passed to `FSEventStreamCreate`.
#[derive(Debug, Clone, PartialEq)]
pub struct FsEventStreamConfig {
    /// Directory paths passed in `pathsToWatch`.
    pub paths_to_watch: Vec<String>,
    /// Starting event ID (`lastEventId` from defaults or [`FSEVENT_STREAM_EVENT_ID_SINCE_NOW`]).
    pub since_when: FsEventStreamEventId,
    /// Coalescing latency in seconds (`3.0` in upstream).
    pub latency_secs: f64,
    /// Bitmask of `FSEventStreamCreateFlags`.
    pub create_flags: FsEventStreamCreateFlags,
}

impl FsEventStreamConfig {
    /// Validates that watch paths are non-empty and latency is finite and non-negative.
    pub fn validate(&self) -> VlcResult<()> {
        if self.paths_to_watch.is_empty() || self.paths_to_watch.iter().any(|p| p.is_empty()) {
            return Err(VlcError::InvalidArg(
                "paths_to_watch must contain at least one non-empty path".to_string(),
            ));
        }
        if !self.latency_secs.is_finite() || self.latency_secs < 0.0 {
            return Err(VlcError::InvalidArg(
                "latency_secs must be finite and non-negative".to_string(),
            ));
        }
        Ok(())
    }
}

/// A single filesystem event entry delivered to [`fs_event_callback`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FsEventRecord {
    /// Path reported for this event.
    pub path: String,
    /// Flags reported in `eventFlags[i]`.
    pub flags: FsEventStreamEventFlags,
    /// Event identifier reported in `eventIds[i]`.
    pub event_id: FsEventStreamEventId,
}

/// Safe pure-Rust model of a macOS `FSEventStreamRef`.
#[derive(Debug, Clone, PartialEq)]
pub struct FsEventStream {
    /// Stream creation configuration.
    pub config: FsEventStreamConfig,
    /// Current lifecycle state.
    pub state: FsEventStreamState,
    /// Dispatch queue label configured via `set_dispatch_queue`.
    pub dispatch_queue_label: Option<String>,
    /// Number of times `start` has transitioned the stream into [`FsEventStreamState::Running`].
    pub start_count: u64,
}

impl FsEventStream {
    /// Models `FSEventStreamCreate`.
    pub fn new(config: FsEventStreamConfig) -> VlcResult<Self> {
        config.validate()?;
        Ok(Self {
            config,
            state: FsEventStreamState::Created,
            dispatch_queue_label: None,
            start_count: 0,
        })
    }

    /// Models `FSEventStreamSetDispatchQueue`.
    pub fn set_dispatch_queue(&mut self, queue_label: impl Into<String>) -> VlcResult<()> {
        let label = queue_label.into();
        if label.is_empty() {
            return Err(VlcError::InvalidArg(
                "dispatch queue label must not be empty".to_string(),
            ));
        }
        match self.state {
            FsEventStreamState::Created | FsEventStreamState::Scheduled => {
                self.dispatch_queue_label = Some(label);
                self.state = FsEventStreamState::Scheduled;
                Ok(())
            }
            other => Err(VlcError::Generic(format!(
                "cannot set dispatch queue while stream is in state {other:?}"
            ))),
        }
    }

    /// Models `FSEventStreamStart`.
    pub fn start(&mut self) -> VlcResult<()> {
        match self.state {
            FsEventStreamState::Scheduled | FsEventStreamState::Stopped => {
                if self.dispatch_queue_label.is_none() {
                    return Err(VlcError::Generic(
                        "FSEventStream cannot start without a dispatch queue".to_string(),
                    ));
                }
                self.state = FsEventStreamState::Running;
                self.start_count = self.start_count.saturating_add(1);
                Ok(())
            }
            FsEventStreamState::Running => Ok(()),
            other => Err(VlcError::Generic(format!(
                "FSEventStream failed to start from state {other:?}"
            ))),
        }
    }

    /// Models `FSEventStreamStop`.
    pub fn stop(&mut self) -> VlcResult<()> {
        match self.state {
            FsEventStreamState::Running => {
                self.state = FsEventStreamState::Stopped;
                Ok(())
            }
            FsEventStreamState::Created
            | FsEventStreamState::Scheduled
            | FsEventStreamState::Stopped
            | FsEventStreamState::Invalidated => Ok(()),
            FsEventStreamState::Released => Err(VlcError::Generic(
                "cannot stop an already released FSEventStream".to_string(),
            )),
        }
    }

    /// Models `FSEventStreamInvalidate`.
    pub fn invalidate(&mut self) -> VlcResult<()> {
        match self.state {
            FsEventStreamState::Running => {
                self.state = FsEventStreamState::Invalidated;
                self.dispatch_queue_label = None;
                Ok(())
            }
            FsEventStreamState::Created
            | FsEventStreamState::Scheduled
            | FsEventStreamState::Stopped
            | FsEventStreamState::Invalidated => {
                self.state = FsEventStreamState::Invalidated;
                self.dispatch_queue_label = None;
                Ok(())
            }
            FsEventStreamState::Released => Err(VlcError::Generic(
                "cannot invalidate an already released FSEventStream".to_string(),
            )),
        }
    }

    /// Models `FSEventStreamRelease`.
    pub fn release(&mut self) -> VlcResult<()> {
        match self.state {
            FsEventStreamState::Released => Ok(()),
            _ => {
                let _ = self.stop();
                let _ = self.invalidate();
                self.state = FsEventStreamState::Released;
                Ok(())
            }
        }
    }
}

/// Extracts the filesystem path from an `NSURL`-like string (`url.path`).
///
/// Supports `file://` and `file://localhost` URLs with percent-encoding as well as
/// direct filesystem paths.
pub fn extract_url_path(url: &str) -> VlcResult<String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err(VlcError::InvalidArg("URL must not be empty".to_string()));
    }

    let raw_path = if let Some(rest) = trimmed.strip_prefix("file://localhost") {
        rest
    } else if let Some(rest) = trimmed.strip_prefix("file://") {
        rest
    } else if trimmed.contains("://") {
        return Err(VlcError::Unsupported(format!(
            "non-file URL scheme is not supported for folder observation: {trimmed}"
        )));
    } else {
        trimmed
    };

    if raw_path.is_empty() {
        return Err(VlcError::InvalidArg(
            "URL did not contain a filesystem path".to_string(),
        ));
    }

    percent_decode_utf8(raw_path)
}

fn percent_decode_utf8(input: &str) -> VlcResult<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(VlcError::InvalidArg(format!(
                    "truncated percent-encoding in URL path: {input}"
                )));
            }
            let hi = hex_nibble(bytes[i + 1]).ok_or_else(|| {
                VlcError::InvalidArg(format!("invalid hex digit in URL path: {input}"))
            })?;
            let lo = hex_nibble(bytes[i + 2]).ok_or_else(|| {
                VlcError::InvalidArg(format!("invalid hex digit in URL path: {input}"))
            })?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out)
        .map_err(|_| VlcError::InvalidArg(format!("URL path is not valid UTF-8: {input}")))
}

const fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Formats the `NSUserDefaults` key (`VLCMediaLibraryFolderFSLastEventId_<path>`).
pub fn make_defaults_key(url_path: &str) -> String {
    format!("{VLC_MEDIA_LIBRARY_FOLDER_FS_LAST_EVENT_ID_PREFIX}{url_path}")
}

/// Pure-Rust port of `VLCMediaLibraryFolderObserver`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryFolderObserver {
    url: String,
    url_path: String,
    paths_to_watch: Vec<String>,
    defaults_key: String,
    last_event_id: FsEventStreamEventId,
    stream: FsEventStream,
}

/// Exact upstream Objective-C class name alias for [`VlcMediaLibraryFolderObserver`].
#[allow(non_camel_case_types)]
pub type VLCMediaLibraryFolderObserver = VlcMediaLibraryFolderObserver;

impl VlcMediaLibraryFolderObserver {
    /// Mirrors `- (instancetype)initWithURL:(NSURL *)url`.
    ///
    /// Resolves `url.path`, computes `defaults_key`, restores any previously saved
    /// `lastEventId` from `defaults` (defaulting to [`FSEVENT_STREAM_EVENT_ID_SINCE_NOW`]),
    /// creates an `FSEventStream` with `UseCFTypes | IgnoreSelf` and `3.0`s latency,
    /// binds it to the background dispatch queue, and starts the stream.
    pub fn init_with_url(
        url: impl Into<String>,
        defaults: &dyn DefaultsStore,
    ) -> VlcResult<Self> {
        let url = url.into();
        let url_path = extract_url_path(&url)?;
        let paths_to_watch = vec![url_path.clone()];
        let defaults_key = make_defaults_key(&url_path);

        let last_event_id = defaults
            .get_u64(&defaults_key)
            .unwrap_or(FSEVENT_STREAM_EVENT_ID_SINCE_NOW);

        let create_flags =
            FSEVENT_STREAM_CREATE_FLAG_USE_CF_TYPES | FSEVENT_STREAM_CREATE_FLAG_IGNORE_SELF;

        let config = FsEventStreamConfig {
            paths_to_watch: paths_to_watch.clone(),
            since_when: last_event_id,
            latency_secs: DEFAULT_FS_EVENT_LATENCY_SECS,
            create_flags,
        };

        let mut stream = FsEventStream::new(config)?;
        stream.set_dispatch_queue(DISPATCH_QUEUE_PRIORITY_BACKGROUND_LABEL)?;
        stream.start()?;

        Ok(Self {
            url,
            url_path,
            paths_to_watch,
            defaults_key,
            last_event_id,
            stream,
        })
    }

    /// Returns the observed URL string (`observer.url`).
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Returns the resolved filesystem path (`url.path` / `_urlPathRef`).
    pub fn url_path(&self) -> &str {
        &self.url_path
    }

    /// Returns the watched paths (`_pathsToWatch`).
    pub fn paths_to_watch(&self) -> &[String] {
        &self.paths_to_watch
    }

    /// Returns the `NSUserDefaults` key (`_defaultsKey`).
    pub fn defaults_key(&self) -> &str {
        &self.defaults_key
    }

    /// Returns the most recent `FSEventStreamEventId` configured or observed.
    pub fn last_event_id(&self) -> FsEventStreamEventId {
        self.last_event_id
    }

    /// Returns a read-only view of the underlying [`FsEventStream`].
    pub fn stream(&self) -> &FsEventStream {
        &self.stream
    }

    /// Handles a batch of filesystem events, matching `fsEventCallback`.
    ///
    /// When `events` is empty (`numEvents == 0`), returns `None` without touching
    /// `defaults` or `notifications`. Otherwise persists `events[0].event_id` under
    /// `defaults_key` and posts [`VLC_MEDIA_LIBRARY_FOLDER_FS_EVENT`] with `self.url`.
    pub fn handle_fs_events(
        &mut self,
        events: &[FsEventRecord],
        defaults: &mut dyn DefaultsStore,
        notifications: &mut dyn NotificationCenter,
    ) -> Option<FsEventStreamEventId> {
        let first = events.first()?;
        let event_id = first.event_id;
        self.last_event_id = event_id;
        defaults.set_u64(&self.defaults_key, event_id);
        notifications.post_notification(VLC_MEDIA_LIBRARY_FOLDER_FS_EVENT, &self.url);
        Some(event_id)
    }

    /// Explicitly stops, invalidates, and releases the stream, mirroring `- (void)dealloc`.
    pub fn shutdown(&mut self) -> VlcResult<()> {
        self.stream.stop()?;
        self.stream.invalidate()?;
        self.stream.release()?;
        Ok(())
    }
}

impl Drop for VlcMediaLibraryFolderObserver {
    fn drop(&mut self) {
        if self.stream.state != FsEventStreamState::Released {
            let _ = self.shutdown();
        }
    }
}

/// Free-function callback mirroring `void fsEventCallback(...)`.
pub fn fs_event_callback(
    observer: &mut VlcMediaLibraryFolderObserver,
    events: &[FsEventRecord],
    defaults: &mut dyn DefaultsStore,
    notifications: &mut dyn NotificationCenter,
) -> Option<FsEventStreamEventId> {
    observer.handle_fs_events(events, defaults, notifications)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_defaults_key_match_upstream() {
        assert_eq!(VLCMediaLibraryFolderFSEvent, "VLCMediaLibraryFolderFSEvent");
        assert_eq!(
            VLCMediaLibraryFolderFSLastEventIdPrefix,
            "VLCMediaLibraryFolderFSLastEventId_"
        );
        assert_eq!(DEFAULT_FS_EVENT_LATENCY_TICK, 3 * CLOCK_FREQ);
        assert_eq!(
            make_defaults_key("/Users/vlc/Music"),
            "VLCMediaLibraryFolderFSLastEventId_/Users/vlc/Music"
        );
    }

    #[test]
    fn init_with_url_uses_since_now_then_persisted_event_id() {
        let mut defaults = InMemoryDefaultsStore::new();
        let url = "file:///Users/vlc/My%20Videos";

        let observer = VlcMediaLibraryFolderObserver::init_with_url(url, &defaults)
            .expect("observer initialization should succeed");

        assert_eq!(observer.url(), url);
        assert_eq!(observer.url_path(), "/Users/vlc/My Videos");
        assert_eq!(observer.paths_to_watch(), &["/Users/vlc/My Videos"]);
        assert_eq!(
            observer.defaults_key(),
            "VLCMediaLibraryFolderFSLastEventId_/Users/vlc/My Videos"
        );
        assert_eq!(observer.last_event_id(), FSEVENT_STREAM_EVENT_ID_SINCE_NOW);
        assert_eq!(observer.stream().state, FsEventStreamState::Running);
        assert_eq!(
            observer.stream().config.create_flags,
            FSEVENT_STREAM_CREATE_FLAG_USE_CF_TYPES | FSEVENT_STREAM_CREATE_FLAG_IGNORE_SELF
        );
        assert_eq!(observer.stream().config.latency_secs, 3.0);

        defaults.set_u64(observer.defaults_key(), 42_007);
        let restored = VlcMediaLibraryFolderObserver::init_with_url(url, &defaults)
            .expect("observer re-init should load saved event id");
        assert_eq!(restored.last_event_id(), 42_007);
        assert_eq!(restored.stream().config.since_when, 42_007);
    }

    #[test]
    fn fs_event_callback_ignores_empty_batch_and_persists_first_event_id() {
        let mut defaults = InMemoryDefaultsStore::new();
        let mut notifications = InMemoryNotificationCenter::new();
        let url = "/Volumes/Media/Library";

        let mut observer = VlcMediaLibraryFolderObserver::init_with_url(url, &defaults)
            .expect("observer initialization should succeed");

        // numEvents == 0 must be a no-op
        assert_eq!(
            fs_event_callback(&mut observer, &[], &mut defaults, &mut notifications),
            None
        );
        assert!(defaults.is_empty());
        assert!(notifications.posted().is_empty());

        let batch = vec![
            FsEventRecord {
                path: "/Volumes/Media/Library/track1.flac".to_string(),
                flags: 0x0100,
                event_id: 9001,
            },
            FsEventRecord {
                path: "/Volumes/Media/Library/track2.flac".to_string(),
                flags: 0x0100,
                event_id: 9002,
            },
        ];

        let recorded = fs_event_callback(&mut observer, &batch, &mut defaults, &mut notifications);
        assert_eq!(recorded, Some(9001));
        assert_eq!(observer.last_event_id(), 9001);
        assert_eq!(defaults.get_u64(observer.defaults_key()), Some(9001));
        assert_eq!(
            notifications.posted(),
            &[FsEventNotification {
                name: VLC_MEDIA_LIBRARY_FOLDER_FS_EVENT.to_string(),
                object_url: url.to_string(),
            }]
        );
    }

    #[test]
    fn stream_lifecycle_and_url_validation() {
        let defaults = InMemoryDefaultsStore::new();

        assert!(matches!(
            VlcMediaLibraryFolderObserver::init_with_url("", &defaults),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            VlcMediaLibraryFolderObserver::init_with_url("https://example.com/media", &defaults),
            Err(VlcError::Unsupported(_))
        ));

        let mut observer =
            VlcMediaLibraryFolderObserver::init_with_url("file://localhost/tmp/vlc_lib", &defaults)
                .expect("localhost file URL should parse");
        assert_eq!(observer.url_path(), "/tmp/vlc_lib");
        assert_eq!(observer.stream().state, FsEventStreamState::Running);

        observer.shutdown().expect("shutdown should release stream");
        assert_eq!(observer.stream().state, FsEventStreamState::Released);
    }
}
