//! Pure-Rust port of `videolan/vlc` `modules/notify/notify.c`
//! (`LibNotify Notification Plugin`).
//!
//! Upstream provenance:
//! - Source: `modules/notify/notify.c` (~370 LOC)
//! - Copyright (C) 2006-2009 the VideoLAN team (Christophe Mutricy)
//! - License: GPL-2.0-or-later (`VLC_LICENSE_GPL_2_PLUS`)

use std::sync::Mutex;

use crate::prelude::*;

/// Upstream application name passed to `notify_init()`.
pub const APPLICATION_NAME: &str = "VLC media player";

/// Upstream module metadata and option names.
pub const MODULE_SHORTNAME: &str = "Notify";
pub const MODULE_DESCRIPTION: &str = "LibNotify Notification Plugin";
pub const MODULE_CAPABILITY: &str = "interface";
pub const MODULE_SCORE: i32 = 0;

/// Configuration option name and defaults for notification display duration.
pub const CFG_NOTIFY_TIMEOUT: &str = "notify-timeout";
pub const DEFAULT_NOTIFY_TIMEOUT_MS: i64 = 4000;
pub const TIMEOUT_TEXT: &str = "Timeout (ms)";
pub const TIMEOUT_LONGTEXT: &str = "How long the notification will be displayed.";

/// Maximum byte buffer length (`MAX_LENGTH`) for notification markup formatting.
pub const MAX_LENGTH: usize = 256;

/// Target pixel dimension (`72x72`) used when scaling album art or loading theme icons.
pub const NOTIFY_ICON_SIZE: i32 = 72;

/// Summary title passed to `notify_notification_new()`.
pub const NOW_PLAYING_SUMMARY: &str = "Now Playing";

/// Capability string queried via `notify_get_server_caps()`.
pub const CAP_ACTIONS: &str = "actions";

/// Fallback sysdata icon relative path (`icons/hicolor/48x48/<PACKAGE_NAME>.png`).
pub const FALLBACK_ICON_RELPATH: &str = "icons/hicolor/48x48/vlc.png";

/// Notification urgency (`NotifyUrgency`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NotifyUrgency {
    #[default]
    Low,
    Normal,
    Critical,
}

/// Action identifiers registered on notifications when the server supports `"actions"`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum NotifyAction {
    Previous,
    Next,
}

impl NotifyAction {
    /// Wire action identifier passed to `notify_notification_add_action()`.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Previous => "previous",
            Self::Next => "next",
        }
    }

    /// Human-readable button label passed to `notify_notification_add_action()`.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Previous => "Previous",
            Self::Next => "Next",
        }
    }

    /// Parses a wire action identifier back into a [`NotifyAction`].
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "previous" => Some(Self::Previous),
            "next" => Some(Self::Next),
            _ => None,
        }
    }
}

/// Action descriptor attached to a [`NotificationSpec`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NotifyActionSpec {
    pub id: String,
    pub label: String,
}

/// Upstream `item_type_e` classification used to filter non-playable container items.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputItemType {
    #[default]
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Stream,
    Playlist,
    Node,
}

impl InputItemType {
    /// Returns `true` for container/non-track item types ignored by `on_current_media_changed`.
    pub const fn is_ignored_for_notify(self) -> bool {
        matches!(
            self,
            Self::Directory | Self::Playlist | Self::Node | Self::Unknown | Self::Card
        )
    }
}

/// Lightweight snapshot of a VLC `input_item_t` needed by the notification plugin.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct InputItem {
    pub item_type: InputItemType,
    pub title_fb_name: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub art_url: Option<String>,
}

impl InputItem {
    /// Builds an [`InputItem`] from a [`VlcMeta`] map and optional fallback item name.
    pub fn from_meta(
        item_type: InputItemType,
        meta: &VlcMeta,
        fallback_name: Option<&str>,
    ) -> Self {
        let title = meta
            .get("title")
            .filter(|s| !s.is_empty())
            .or(fallback_name.filter(|s| !s.is_empty()))
            .map(ToOwned::to_owned);
        let artist = meta
            .get("artist")
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        let album = meta
            .get("album")
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        let art_url = meta
            .get("artwork_url")
            .or_else(|| meta.get("arturl"))
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);

        Self {
            item_type,
            title_fb_name: title,
            artist,
            album,
            art_url,
        }
    }
}

/// Resolved icon source for a desktop notification (`GdkPixbuf *pix`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum NotificationIcon {
    /// Album artwork loaded from a local filesystem path and scaled to `width x height`.
    ArtFileScaled {
        path: String,
        width: i32,
        height: i32,
        preserve_aspect_ratio: bool,
    },
    /// Icon loaded from the active desktop icon theme (e.g. `"vlc"` at size 72).
    ThemeIcon { name: String, size: i32 },
    /// Fallback icon loaded from the VLC system data directory.
    FallbackFile { path: String },
}

/// Icon resolution environment corresponding to the upstream `arturl` / GTK theme / sysdata fallback chain.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct IconLookupConfig {
    /// Whether `gtk_icon_theme_get_default` and `gtk_icon_theme_load_icon` are available.
    pub has_gtk_icon_theme: bool,
    /// Optional VLC system data directory (`VLC_SYSDATA_DIR`) used for fallback icon path resolution.
    pub sysdata_dir: Option<String>,
}

impl Default for IconLookupConfig {
    fn default() -> Self {
        Self {
            has_gtk_icon_theme: true,
            sysdata_dir: None,
        }
    }
}

/// Configuration for the notification plugin (`var_InheritInteger(p_this, "notify-timeout")`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NotifyConfig {
    pub timeout_ms: i64,
    pub icon_lookup: IconLookupConfig,
}

impl Default for NotifyConfig {
    fn default() -> Self {
        Self {
            timeout_ms: DEFAULT_NOTIFY_TIMEOUT_MS,
            icon_lookup: IconLookupConfig::default(),
        }
    }
}

/// Complete notification payload prepared by `Notify()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NotificationSpec {
    pub summary: String,
    pub body: String,
    pub timeout_ms: i64,
    pub urgency: NotifyUrgency,
    pub icon: Option<NotificationIcon>,
    pub actions: Vec<NotifyActionSpec>,
}

/// Opaque handle to a live notification returned by a [`NotificationBackend`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct NotificationHandle(pub u64);

/// Abstraction over `libnotify` (`notify_init`, `notify_get_server_caps`, show/close).
pub trait NotificationBackend {
    fn init(&mut self, app_name: &str) -> VlcResult<()>;
    fn uninit(&mut self);
    fn server_caps(&self) -> Vec<String>;
    fn show(&mut self, spec: &NotificationSpec) -> VlcResult<NotificationHandle>;
    fn close(&mut self, handle: NotificationHandle) -> VlcResult<()>;
}

/// Abstraction over `vlc_playlist_Lock` / `vlc_playlist_Next` / `vlc_playlist_Prev`.
pub trait PlaylistControl {
    fn next(&mut self);
    fn prev(&mut self);
}

/// Truncates `s` on a valid UTF-8 boundary so its byte length is at most `max_bytes`.
fn truncate_utf8_bytes(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// Formats `<b>title</b>[\nartist[\n[album]]]` bounded to `MAX_LENGTH - 1` bytes,
/// matching the `snprintf(psz_tmp, MAX_LENGTH, ...)` logic in `notify.c`.
pub fn format_media_markup(title: &str, artist: Option<&str>, album: Option<&str>) -> String {
    let artist = artist.filter(|s| !s.is_empty());
    let album = album.filter(|s| !s.is_empty());

    let raw = match (artist, album) {
        (Some(a), Some(al)) => format!("<b>{title}</b>\n{a}\n[{al}]"),
        (Some(a), None) => format!("<b>{title}</b>\n{a}"),
        (None, _) => format!("<b>{title}</b>"),
    };

    truncate_utf8_bytes(&raw, MAX_LENGTH - 1).to_owned()
}

/// Replaces `'&'` with `"&amp;"` while capping output to `MAX_LENGTH - 1` bytes,
/// matching the `i_notify < (MAX_LENGTH - 5)` loop in `on_current_media_changed`.
pub fn escape_notification_markup(input: &str) -> String {
    let mut out = String::with_capacity(input.len().min(MAX_LENGTH));
    for ch in input.chars() {
        if out.len() >= MAX_LENGTH - 5 {
            break;
        }
        if ch == '&' {
            out.push_str("&amp;");
        } else {
            let needed = ch.len_utf8();
            if out.len() + needed >= MAX_LENGTH {
                break;
            }
            out.push(ch);
        }
    }
    out
}

/// Decodes a `file://` URI into a local filesystem path (`vlc_uri2path` equivalent).
/// Returns `None` for non-`file://` schemes or malformed percent escapes.
pub fn uri_to_path(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file://")?;
    let path_part = if let Some(after_localhost) = rest.strip_prefix("localhost/") {
        format!("/{after_localhost}")
    } else if rest.starts_with('/') {
        rest.to_owned()
    } else {
        return None;
    };

    // Strip query or fragment if present.
    let path_part = path_part
        .split(['?', '#'])
        .next()
        .unwrap_or(&path_part);

    percent_decode_utf8(path_part)
}

fn percent_decode_utf8(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = hex_nibble(bytes[i + 1])?;
            let lo = hex_nibble(bytes[i + 2])?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

const fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Resolves the notification icon following `notify.c` precedence:
/// 1. Local `art_url` decoded via `uri_to_path` scaled to `72x72`.
/// 2. GTK icon theme `"vlc"` at size `72` when theme lookup is available.
/// 3. Fallback `VLC_SYSDATA_DIR/icons/hicolor/48x48/vlc.png`.
pub fn resolve_notification_icon(
    art_url: Option<&str>,
    cfg: &IconLookupConfig,
) -> Option<NotificationIcon> {
    if let Some(local_path) = art_url.and_then(uri_to_path) {
        return Some(NotificationIcon::ArtFileScaled {
            path: local_path,
            width: NOTIFY_ICON_SIZE,
            height: NOTIFY_ICON_SIZE,
            preserve_aspect_ratio: true,
        });
    }

    if cfg.has_gtk_icon_theme {
        return Some(NotificationIcon::ThemeIcon {
            name: "vlc".to_owned(),
            size: NOTIFY_ICON_SIZE,
        });
    }

    cfg.sysdata_dir.as_ref().map(|dir| {
        let trimmed = dir.trim_end_matches(['/', '\\']);
        let path = if trimmed.is_empty() {
            FALLBACK_ICON_RELPATH.to_owned()
        } else {
            format!("{trimmed}/{FALLBACK_ICON_RELPATH}")
        };
        NotificationIcon::FallbackFile { path }
    })
}

/// Internal state protected by `vlc_mutex_t lock` (`intf_sys_t`).
#[derive(Debug)]
struct NotifyState<B: NotificationBackend> {
    backend: B,
    active_notification: Option<NotificationHandle>,
    closed: bool,
}

/// Pure-Rust representation of VLC's `intf_sys_t` for the `notify` interface plugin.
#[derive(Debug)]
pub struct NotifyPlugin<B: NotificationBackend> {
    config: NotifyConfig,
    has_actions: bool,
    state: Mutex<NotifyState<B>>,
}

impl<B: NotificationBackend> NotifyPlugin<B> {
    /// Port of `Open(vlc_object_t *)`.
    ///
    /// Initializes `libnotify`, queries server capabilities for `"actions"`,
    /// and prepares the mutex-protected notification state.
    pub fn open(mut backend: B, config: NotifyConfig) -> VlcResult<Self> {
        if backend.init(APPLICATION_NAME).is_err() {
            return Err(VlcError::Generic(
                "can't find notification daemon".to_owned(),
            ));
        }

        let caps = backend.server_caps();
        let has_actions = caps.iter().any(|cap| cap == CAP_ACTIONS);

        Ok(Self {
            config,
            has_actions,
            state: Mutex::new(NotifyState {
                backend,
                active_notification: None,
                closed: false,
            }),
        })
    }

    /// Returns whether the notification daemon advertised `"actions"` support.
    pub fn has_actions(&self) -> bool {
        self.has_actions
    }

    /// Returns the currently configured timeout in milliseconds.
    pub fn timeout_ms(&self) -> i64 {
        self.config.timeout_ms
    }

    /// Port of `Close(vlc_object_t *)`.
    ///
    /// Closes any currently open notification and calls `notify_uninit()`.
    pub fn close(&self) -> VlcResult<()> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("notify mutex poisoned".to_owned()))?;
        if guard.closed {
            return Ok(());
        }
        if let Some(handle) = guard.active_notification.take() {
            let _ = guard.backend.close(handle);
        }
        guard.backend.uninit();
        guard.closed = true;
        Ok(())
    }

    /// Port of `on_current_media_changed(player, p_input_item, data)`.
    ///
    /// Returns `Ok(true)` if a notification was dispatched, or `Ok(false)` if the item
    /// was `None`, had an ignored container type, or lacked a non-empty title.
    pub fn on_current_media_changed(&self, item: Option<&InputItem>) -> VlcResult<bool> {
        let Some(item) = item else {
            return Ok(false);
        };

        if item.item_type.is_ignored_for_notify() {
            return Ok(false);
        }

        let Some(title) = item.title_fb_name.as_deref().filter(|s| !s.is_empty()) else {
            return Ok(false);
        };

        let raw_markup =
            format_media_markup(title, item.artist.as_deref(), item.album.as_deref());
        let body = escape_notification_markup(&raw_markup);
        let icon = resolve_notification_icon(item.art_url.as_deref(), &self.config.icon_lookup);

        self.notify(body, icon)?;
        Ok(true)
    }

    /// Port of `Notify(p_this, psz_temp, pix, p_intf)`.
    ///
    /// Closes any previous active notification, constructs the `Now Playing` payload
    /// with low urgency, configured timeout, optional icon, and Previous/Next actions
    /// (when supported), then shows and records the new notification handle.
    pub fn notify(&self, body: String, icon: Option<NotificationIcon>) -> VlcResult<NotificationHandle> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("notify mutex poisoned".to_owned()))?;

        if guard.closed {
            return Err(VlcError::Generic("notification plugin is closed".to_owned()));
        }

        if let Some(prev_handle) = guard.active_notification.take() {
            let _ = guard.backend.close(prev_handle);
        }

        let actions = if self.has_actions {
            vec![
                NotifyActionSpec {
                    id: NotifyAction::Previous.id().to_owned(),
                    label: NotifyAction::Previous.label().to_owned(),
                },
                NotifyActionSpec {
                    id: NotifyAction::Next.id().to_owned(),
                    label: NotifyAction::Next.label().to_owned(),
                },
            ]
        } else {
            Vec::new()
        };

        let spec = NotificationSpec {
            summary: NOW_PLAYING_SUMMARY.to_owned(),
            body,
            timeout_ms: self.config.timeout_ms,
            urgency: NotifyUrgency::Low,
            icon,
            actions,
        };

        let handle = guard.backend.show(&spec)?;
        guard.active_notification = Some(handle);
        Ok(handle)
    }

    /// Port of `Prev()` and `Next()` libnotify action callbacks.
    ///
    /// Closes the notification associated with the action and advances or rewinds the playlist.
    pub fn handle_action(
        &self,
        handle: NotificationHandle,
        action: NotifyAction,
        playlist: &mut dyn PlaylistControl,
    ) -> VlcResult<()> {
        {
            let mut guard = self
                .state
                .lock()
                .map_err(|_| VlcError::Generic("notify mutex poisoned".to_owned()))?;
            let _ = guard.backend.close(handle);
            if guard.active_notification == Some(handle) {
                guard.active_notification = None;
            }
        }

        match action {
            NotifyAction::Next => playlist.next(),
            NotifyAction::Previous => playlist.prev(),
        }
        Ok(())
    }

    /// Provides read-only access to the underlying backend under the plugin mutex.
    pub fn inspect_backend<R>(&self, f: impl FnOnce(&B) -> R) -> VlcResult<R> {
        let guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("notify mutex poisoned".to_owned()))?;
        Ok(f(&guard.backend))
    }
}

/// In-memory notification backend suitable for deterministic testing and headless runs.
#[derive(Debug, Default)]
pub struct InMemoryNotificationBackend {
    pub initialized_app: Option<String>,
    pub uninitialized: bool,
    pub fail_init: bool,
    pub capabilities: Vec<String>,
    pub shown: Vec<(NotificationHandle, NotificationSpec)>,
    pub closed: Vec<NotificationHandle>,
    next_id: u64,
}

impl InMemoryNotificationBackend {
    pub fn with_caps(capabilities: Vec<String>) -> Self {
        Self {
            capabilities,
            ..Self::default()
        }
    }
}

impl NotificationBackend for InMemoryNotificationBackend {
    fn init(&mut self, app_name: &str) -> VlcResult<()> {
        if self.fail_init {
            return Err(VlcError::Generic("init failed".to_owned()));
        }
        self.initialized_app = Some(app_name.to_owned());
        self.uninitialized = false;
        Ok(())
    }

    fn uninit(&mut self) {
        self.uninitialized = true;
    }

    fn server_caps(&self) -> Vec<String> {
        self.capabilities.clone()
    }

    fn show(&mut self, spec: &NotificationSpec) -> VlcResult<NotificationHandle> {
        self.next_id += 1;
        let handle = NotificationHandle(self.next_id);
        self.shown.push((handle, spec.clone()));
        Ok(handle)
    }

    fn close(&mut self, handle: NotificationHandle) -> VlcResult<()> {
        self.closed.push(handle);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct TestPlaylist {
        events: Vec<&'static str>,
    }

    impl PlaylistControl for TestPlaylist {
        fn next(&mut self) {
            self.events.push("next");
        }

        fn prev(&mut self) {
            self.events.push("prev");
        }
    }

    #[test]
    fn markup_formatting_and_ampersand_escaping() {
        let formatted = format_media_markup("Rock & Roll", Some("Artist & Co"), Some("Live & Loud"));
        assert_eq!(formatted, "<b>Rock & Roll</b>\nArtist & Co\n[Live & Loud]");

        let escaped = escape_notification_markup(&formatted);
        assert_eq!(
            escaped,
            "<b>Rock &amp; Roll</b>\nArtist &amp; Co\n[Live &amp; Loud]"
        );

        // Verify MAX_LENGTH bound on long strings filled with '&'.
        let amps = "&".repeat(100);
        let bounded = escape_notification_markup(&amps);
        assert!(bounded.len() < MAX_LENGTH);
        assert!(bounded.ends_with("&amp;"));
    }

    #[test]
    fn uri_to_path_and_icon_precedence() {
        assert_eq!(
            uri_to_path("file:///home/user/My%20Music/cover.jpg"),
            Some("/home/user/My Music/cover.jpg".to_owned())
        );
        assert_eq!(uri_to_path("https://example.com/art.png"), None);

        let cfg = IconLookupConfig {
            has_gtk_icon_theme: false,
            sysdata_dir: Some("/usr/share/vlc".to_owned()),
        };
        assert_eq!(
            resolve_notification_icon(Some("file:///tmp/art.png"), &cfg),
            Some(NotificationIcon::ArtFileScaled {
                path: "/tmp/art.png".to_owned(),
                width: 72,
                height: 72,
                preserve_aspect_ratio: true,
            })
        );
        assert_eq!(
            resolve_notification_icon(None, &cfg),
            Some(NotificationIcon::FallbackFile {
                path: "/usr/share/vlc/icons/hicolor/48x48/vlc.png".to_owned(),
            })
        );
    }

    #[test]
    fn open_filters_ignored_items_replaces_notification_and_closes() {
        let backend = InMemoryNotificationBackend::with_caps(vec![CAP_ACTIONS.to_owned()]);
        let plugin = NotifyPlugin::open(backend, NotifyConfig::default()).expect("open succeeds");
        assert!(plugin.has_actions());

        // Ignored container types and empty titles do not emit notifications.
        let dir_item = InputItem {
            item_type: InputItemType::Directory,
            title_fb_name: Some("Folder".to_owned()),
            ..Default::default()
        };
        assert!(!plugin.on_current_media_changed(Some(&dir_item)).unwrap());

        let track1 = InputItem {
            item_type: InputItemType::File,
            title_fb_name: Some("Track 1".to_owned()),
            artist: Some("Band".to_owned()),
            ..Default::default()
        };
        let track2 = InputItem {
            item_type: InputItemType::Stream,
            title_fb_name: Some("Track 2".to_owned()),
            ..Default::default()
        };

        assert!(plugin.on_current_media_changed(Some(&track1)).unwrap());
        assert!(plugin.on_current_media_changed(Some(&track2)).unwrap());

        let mut playlist = TestPlaylist::default();
        plugin
            .handle_action(NotificationHandle(2), NotifyAction::Next, &mut playlist)
            .unwrap();
        plugin
            .handle_action(NotificationHandle(1), NotifyAction::Previous, &mut playlist)
            .unwrap();
        assert_eq!(playlist.events, vec!["next", "prev"]);

        plugin.close().unwrap();

        plugin
            .inspect_backend(|b| {
                assert_eq!(b.initialized_app.as_deref(), Some(APPLICATION_NAME));
                assert!(b.uninitialized);
                assert_eq!(b.shown.len(), 2);
                assert_eq!(b.shown[0].1.summary, NOW_PLAYING_SUMMARY);
                assert_eq!(b.shown[0].1.timeout_ms, DEFAULT_NOTIFY_TIMEOUT_MS);
                assert_eq!(b.shown[0].1.urgency, NotifyUrgency::Low);
                assert_eq!(b.shown[0].1.actions.len(), 2);
                assert_eq!(b.closed, vec![NotificationHandle(1), NotificationHandle(2), NotificationHandle(1)]);
            })
            .unwrap();
    }

    #[test]
    fn open_fails_when_daemon_unavailable() {
        let mut backend = InMemoryNotificationBackend::default();
        backend.fail_init = true;
        let err = NotifyPlugin::open(backend, NotifyConfig::default()).unwrap_err();
        assert_eq!(
            err,
            VlcError::Generic("can't find notification daemon".to_owned())
        );
    }
}
