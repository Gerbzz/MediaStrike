//! Pure-Rust port of `videolan/vlc` `modules/notify/osx_notifications.m`
//! (macOS notification plugin).
//!
//! Upstream provenance:
//! - Source: `modules/notify/osx_notifications.m`
//! - Copyright © 2008, 2011, 2012, 2015, 2018, 2019 the VideoLAN team
//! - Authors: Marvin Scholz, Felix Paul Kühne, Rafaël Carré
//! - License: GPL-2.0-or-later (`VLC_MODULE_LICENSE = VLC_LICENSE_GPL_2_PLUS`)
//!
//! Provides macOS-style user notification dispatch on current playlist item
//! changes, retaining only the most recently delivered notification and
//! supporting the `"Skip"` action button to advance the playlist.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::prelude::*;

/// Upstream VLC module descriptor metadata (`vlc_module_begin` .. `vlc_module_end`).
pub const MODULE_SHORTNAME: &str = "OSX-Notifications";
pub const MODULE_DESCRIPTION: &str = "macOS notifications plugin";
pub const MODULE_SHORTCUT_COMPAT: &str = "growl";
pub const MODULE_CAPABILITY: &str = "interface";
pub const MODULE_PRIORITY: i32 = 0;
pub const MODULE_LICENSE: &str = "GPL-2.0-or-later";

/// Localized action button title (`_("Skip")`).
pub const ACTION_BUTTON_TITLE_SKIP: &str = "Skip";

/// Private `NSUserNotification` KVC keys used in upstream (`rdar://23148801`, `rdar://23148733`).
pub const PRIVATE_KEY_IDENTITY_IMAGE: &str = "_identityImage";
pub const PRIVATE_KEY_SHOWS_BUTTONS: &str = "_showsButtons";

/// En-dash separator used between artist and album (`"%@ – %@"`).
pub const ARTIST_ALBUM_SEPARATOR: &str = " \u{2013} ";

static NEXT_NOTIFICATION_ID: AtomicU64 = AtomicU64::new(1);
static NEXT_LISTENER_ID: AtomicU64 = AtomicU64::new(1);

/// Error raised when setting private KVC notification keys (`NSUndefinedKeyException`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum NotificationPropertyError {
    UndefinedKey(String),
}

impl std::fmt::Display for NotificationPropertyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UndefinedKey(key) => {
                write!(f, "VLC macOS notifications plugin failed to set private notification key: {key}")
            }
        }
    }
}

impl std::error::Error for NotificationPropertyError {}

/// Activation reason for a user notification (`NSUserNotificationActivationType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NotificationActivationType {
    #[default]
    None,
    ContentsClicked,
    ActionButtonClicked,
    Replied,
    AdditionalActionClicked,
}

/// Representation of an `NSUserNotification` payload.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct UserNotification {
    pub id: u64,
    pub title: String,
    pub subtitle: Option<String>,
    pub has_action_button: bool,
    pub action_button_title: String,
    pub identity_image_path: Option<String>,
    pub shows_buttons: bool,
    pub activation_type: NotificationActivationType,
    pub delivered_at: VlcTick,
}

impl UserNotification {
    /// Creates a new notification with default action button configuration.
    pub fn new(title: impl Into<String>, subtitle: Option<String>) -> Self {
        Self {
            id: NEXT_NOTIFICATION_ID.fetch_add(1, Ordering::Relaxed),
            title: title.into(),
            subtitle,
            has_action_button: true,
            action_button_title: ACTION_BUTTON_TITLE_SKIP.to_string(),
            identity_image_path: None,
            shows_buttons: false,
            activation_type: NotificationActivationType::None,
            delivered_at: VLC_TICK_INVALID,
        }
    }

    /// Applies a KVC-style private property (`_identityImage`, `_showsButtons`).
    pub fn set_private_value(
        &mut self,
        key: &str,
        value: VlcValue,
    ) -> Result<(), NotificationPropertyError> {
        match key {
            PRIVATE_KEY_IDENTITY_IMAGE => {
                self.identity_image_path = match value {
                    VlcValue::String(path) if !path.is_empty() => Some(path),
                    VlcValue::Void | VlcValue::String(_) => None,
                    _ => return Err(NotificationPropertyError::UndefinedKey(key.to_string())),
                };
                Ok(())
            }
            PRIVATE_KEY_SHOWS_BUTTONS => match value {
                VlcValue::Bool(flag) => {
                    self.shows_buttons = flag;
                    Ok(())
                }
                _ => Err(NotificationPropertyError::UndefinedKey(key.to_string())),
            },
            _ => Err(NotificationPropertyError::UndefinedKey(key.to_string())),
        }
    }
}

/// Snapshot of `input_item_t` metadata queried by `currentInputItemChanged:`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct InputItem {
    pub now_playing: Option<String>,
    pub title_fb_name: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub art_url: Option<String>,
}

impl InputItem {
    /// Builds an `InputItem` from VLC `VlcMeta` metadata fields.
    pub fn from_vlc_meta(meta: &VlcMeta) -> Self {
        Self {
            now_playing: meta.get("now_playing").map(ToString::to_string),
            title_fb_name: meta
                .get("title")
                .or_else(|| meta.get("name"))
                .map(ToString::to_string),
            artist: meta.get("artist").map(ToString::to_string),
            album: meta.get("album").map(ToString::to_string),
            art_url: meta
                .get("artwork_url")
                .or_else(|| meta.get("art_url"))
                .map(ToString::to_string),
        }
    }
}

/// Safe Rust equivalent of `CharsToNSString(char * _Nullable cStr)`.
///
/// Decodes an optional NUL-terminated UTF-8 byte slice into a `String`,
/// returning `None` if input is `None` or not valid UTF-8.
pub fn chars_to_string(c_bytes: Option<&[u8]>) -> Option<String> {
    let bytes = c_bytes?;
    let nul_pos = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    std::str::from_utf8(&bytes[..nul_pos])
        .ok()
        .map(ToString::to_string)
}

/// Converts a `file://` URI into a local filesystem path (`vlc_uri2path` equivalent).
///
/// Returns `None` for non-`file://` schemes or malformed percent-encodings.
pub fn uri_to_path(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file://")?;
    let raw_path = if let Some(after_host) = rest.strip_prefix("localhost/") {
        format!("/{after_host}")
    } else if rest.starts_with('/') {
        rest.to_string()
    } else {
        return None;
    };

    percent_decode(&raw_path)
}

fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = hex_val(bytes[i + 1])?;
            let lo = hex_val(bytes[i + 2])?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }

    String::from_utf8(out).ok()
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Abstraction over macOS `NSUserNotificationCenter`.
pub trait NotificationCenter {
    fn deliver_notification(&mut self, notification: UserNotification) -> u64;
    fn remove_delivered_notification(&mut self, notification_id: u64) -> bool;
    fn delivered_count(&self) -> usize;
}

/// Pure-Rust in-memory `NSUserNotificationCenter` implementation.
#[derive(Debug, Default, Clone)]
pub struct DefaultUserNotificationCenter {
    delivered: Vec<UserNotification>,
    next_tick: VlcTick,
}

impl DefaultUserNotificationCenter {
    pub fn new() -> Self {
        Self {
            delivered: Vec::new(),
            next_tick: VLC_TICK_0,
        }
    }

    pub fn delivered_notifications(&self) -> &[UserNotification] {
        &self.delivered
    }
}

impl NotificationCenter for DefaultUserNotificationCenter {
    fn deliver_notification(&mut self, mut notification: UserNotification) -> u64 {
        let id = notification.id;
        notification.delivered_at = self.next_tick;
        self.next_tick = self.next_tick.saturating_add(vlc_tick_from_ms(1));
        self.delivered.push(notification);
        id
    }

    fn remove_delivered_notification(&mut self, notification_id: u64) -> bool {
        let before = self.delivered.len();
        self.delivered.retain(|n| n.id != notification_id);
        self.delivered.len() != before
    }

    fn delivered_count(&self) -> usize {
        self.delivered.len()
    }
}

/// Abstraction over `vlc_playlist_t` and `vlc_player_t` control operations.
pub trait PlaylistControl {
    fn lock_playlist(&mut self);
    fn unlock_playlist(&mut self);
    fn next_item(&mut self) -> VlcResult<()>;
    fn add_player_listener(&mut self) -> VlcResult<u64>;
    fn remove_player_listener(&mut self, listener_id: u64) -> VlcResult<()>;
}

/// In-memory playlist controller for deterministic execution and testing.
#[derive(Debug, Default)]
pub struct InMemoryPlaylistControl {
    pub items: Vec<InputItem>,
    pub current_index: usize,
    pub locked: bool,
    pub active_listeners: Vec<u64>,
    pub next_calls: usize,
}

impl InMemoryPlaylistControl {
    pub fn new(items: Vec<InputItem>) -> Self {
        Self {
            items,
            current_index: 0,
            locked: false,
            active_listeners: Vec::new(),
            next_calls: 0,
        }
    }

    pub fn current_item(&self) -> Option<&InputItem> {
        self.items.get(self.current_index)
    }
}

impl PlaylistControl for InMemoryPlaylistControl {
    fn lock_playlist(&mut self) {
        self.locked = true;
    }

    fn unlock_playlist(&mut self) {
        self.locked = false;
    }

    fn next_item(&mut self) -> VlcResult<()> {
        if !self.locked {
            return Err(VlcError::Generic("playlist must be locked before advancing".to_string()));
        }
        self.next_calls += 1;
        if self.items.is_empty() {
            return Err(VlcError::Eof);
        }
        if self.current_index + 1 < self.items.len() {
            self.current_index += 1;
            Ok(())
        } else {
            Err(VlcError::Eof)
        }
    }

    fn add_player_listener(&mut self) -> VlcResult<u64> {
        let id = NEXT_LISTENER_ID.fetch_add(1, Ordering::Relaxed);
        self.active_listeners.push(id);
        Ok(id)
    }

    fn remove_player_listener(&mut self, listener_id: u64) -> VlcResult<()> {
        let pos = self
            .active_listeners
            .iter()
            .position(|&id| id == listener_id)
            .ok_or(VlcError::NoObj)?;
        self.active_listeners.remove(pos);
        Ok(())
    }
}

/// Port of `@interface VLCNotificationDelegate <NSUserNotificationCenterDelegate>`.
#[derive(Debug)]
pub struct VlcNotificationDelegate<C: NotificationCenter = DefaultUserNotificationCenter> {
    last_notification_id: Option<u64>,
    player_listener_id: Option<u64>,
    center: C,
    log_warnings: Vec<String>,
}

impl<C: NotificationCenter> VlcNotificationDelegate<C> {
    /// Mirrors `-[VLCNotificationDelegate initWithInterfaceThread:]`.
    pub fn init_with_playlist(
        center: C,
        playlist: &mut dyn PlaylistControl,
    ) -> VlcResult<Self> {
        let listener_id = playlist.add_player_listener()?;
        Ok(Self {
            last_notification_id: None,
            player_listener_id: Some(listener_id),
            center,
            log_warnings: Vec::new(),
        })
    }

    /// Returns the registered player listener identifier if active.
    pub fn player_listener_id(&self) -> Option<u64> {
        self.player_listener_id
    }

    /// Returns the ID of the most recently delivered notification retained in Notification Center.
    pub fn last_notification_id(&self) -> Option<u64> {
        self.last_notification_id
    }

    /// Immutable access to the notification center backend.
    pub fn center(&self) -> &C {
        &self.center
    }

    /// Mutable access to the notification center backend.
    pub fn center_mut(&mut self) -> &mut C {
        &mut self.center
    }

    /// Recorded diagnostic warnings (e.g. private key failures).
    pub fn warnings(&self) -> &[String] {
        &self.log_warnings
    }

    /// Mirrors `on_current_media_changed` / `-[VLCNotificationDelegate currentInputItemChanged:]`.
    ///
    /// Resolves title (`now_playing` fallback to `title_fb_name`), builds artist/album
    /// description, resolves `file://` artwork path, and delivers the notification.
    /// Returns `Some(notification_id)` if a notification was delivered, or `None` if skipped.
    pub fn current_input_item_changed(&mut self, input_item: Option<&InputItem>) -> Option<u64> {
        let item = input_item?;

        // Get title, first try now playing.
        let mut title = item.now_playing.as_deref().unwrap_or("");
        // Fallback to item title or name.
        if title.is_empty() {
            title = item.title_fb_name.as_deref().unwrap_or("");
        }
        // If there is still no title, do not notify.
        if title.is_empty() {
            return None;
        }

        let artist = item.artist.as_deref();
        let album = item.album.as_deref();

        // Construct final description string.
        let desc = match (artist, album) {
            (Some(ar), Some(al)) => Some(format!("{ar}{ARTIST_ALBUM_SEPARATOR}{al}")),
            (Some(ar), None) => Some(ar.to_string()),
            (None, _) => None,
        };

        // Get coverart path from art URL.
        let art_path = item.art_url.as_deref().and_then(uri_to_path);

        let id = self.notify_with_title(title, desc.as_deref(), art_path.as_deref());
        Some(id)
    }

    /// Mirrors `-[VLCNotificationDelegate notifyWithTitle:description:imagePath:]`.
    pub fn notify_with_title(
        &mut self,
        title_text: &str,
        description_text: Option<&str>,
        image_path: Option<&str>,
    ) -> u64 {
        let mut notification =
            UserNotification::new(title_text, description_text.map(ToString::to_string));

        if let Some(path) = image_path {
            if let Err(err) = notification
                .set_private_value(PRIVATE_KEY_IDENTITY_IMAGE, VlcValue::String(path.to_string()))
            {
                self.log_warnings.push(err.to_string());
            }
        }
        if let Err(err) =
            notification.set_private_value(PRIVATE_KEY_SHOWS_BUTTONS, VlcValue::Bool(true))
        {
            self.log_warnings.push(err.to_string());
        }

        let id = notification.id;
        self.center.deliver_notification(notification);
        self.did_deliver_notification(id);
        id
    }

    /// Mirrors `-[VLCNotificationDelegate userNotificationCenter:didDeliverNotification:]`.
    ///
    /// Keeps only the most recent notification in Notification Center.
    pub fn did_deliver_notification(&mut self, notification_id: u64) {
        if let Some(prev_id) = self.last_notification_id.take() {
            if prev_id != notification_id {
                self.center.remove_delivered_notification(prev_id);
            }
        }
        self.last_notification_id = Some(notification_id);
    }

    /// Mirrors `-[VLCNotificationDelegate userNotificationCenter:didActivateNotification:]`.
    ///
    /// Advances the playlist if the user clicked the `"Skip"` action button.
    pub fn did_activate_notification(
        &self,
        notification: &UserNotification,
        playlist: &mut dyn PlaylistControl,
    ) -> VlcResult<()> {
        if notification.activation_type == NotificationActivationType::ActionButtonClicked {
            playlist.lock_playlist();
            let res = playlist.next_item();
            playlist.unlock_playlist();
            res
        } else {
            Ok(())
        }
    }

    /// Mirrors `-[VLCNotificationDelegate dealloc]` cleanup.
    pub fn close(&mut self, playlist: Option<&mut dyn PlaylistControl>) {
        if let Some(prev_id) = self.last_notification_id.take() {
            self.center.remove_delivered_notification(prev_id);
        }
        if let (Some(listener_id), Some(pl)) = (self.player_listener_id.take(), playlist) {
            let _ = pl.remove_player_listener(listener_id);
        }
    }
}

/// Port of `struct intf_sys_t` and `Open` / `Close` lifecycle.
#[derive(Debug)]
pub struct OsxNotificationsIntf<C: NotificationCenter = DefaultUserNotificationCenter> {
    pub delegate: VlcNotificationDelegate<C>,
}

impl<C: NotificationCenter> OsxNotificationsIntf<C> {
    /// Mirrors `Open(vlc_object_t *p_this)`.
    pub fn open(center: C, playlist: &mut dyn PlaylistControl) -> VlcResult<Self> {
        let delegate = VlcNotificationDelegate::init_with_playlist(center, playlist)?;
        Ok(Self { delegate })
    }

    /// Mirrors `Close(vlc_object_t *p_this)`.
    pub fn close(&mut self, playlist: Option<&mut dyn PlaylistControl>) {
        self.delegate.close(playlist);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_fallback_and_description_formatting() {
        let mut playlist = InMemoryPlaylistControl::default();
        let mut intf =
            OsxNotificationsIntf::open(DefaultUserNotificationCenter::new(), &mut playlist)
                .expect("open must succeed");

        // Empty now_playing falls back to title_fb_name, artist + album uses en-dash.
        let item = InputItem {
            now_playing: Some(String::new()),
            title_fb_name: Some("Track One".to_string()),
            artist: Some("Artist".to_string()),
            album: Some("Album".to_string()),
            art_url: Some("file:///Users/test/Cover%20Art.png".to_string()),
        };

        let id = intf
            .delegate
            .current_input_item_changed(Some(&item))
            .expect("notification should be delivered");

        let delivered = intf.delegate.center().delivered_notifications();
        assert_eq!(delivered.len(), 1);
        assert_eq!(delivered[0].id, id);
        assert_eq!(delivered[0].title, "Track One");
        assert_eq!(delivered[0].subtitle.as_deref(), Some("Artist \u{2013} Album"));
        assert_eq!(
            delivered[0].identity_image_path.as_deref(),
            Some("/Users/test/Cover Art.png")
        );
        assert!(delivered[0].shows_buttons);
        assert!(delivered[0].has_action_button);
        assert_eq!(delivered[0].action_button_title, "Skip");

        intf.close(Some(&mut playlist));
        assert!(playlist.active_listeners.is_empty());
        assert_eq!(intf.delegate.center().delivered_count(), 0);
    }

    #[test]
    fn skips_empty_title_and_none_item() {
        let mut playlist = InMemoryPlaylistControl::default();
        let mut delegate = VlcNotificationDelegate::init_with_playlist(
            DefaultUserNotificationCenter::new(),
            &mut playlist,
        )
        .unwrap();

        assert_eq!(delegate.current_input_item_changed(None), None);
        let empty = InputItem::default();
        assert_eq!(delegate.current_input_item_changed(Some(&empty)), None);
        assert_eq!(delegate.center().delivered_count(), 0);

        delegate.close(Some(&mut playlist));
    }

    #[test]
    fn replaces_previous_notification_and_handles_skip_action() {
        let items = vec![
            InputItem {
                now_playing: Some("First Song".to_string()),
                artist: Some("Band".to_string()),
                ..Default::default()
            },
            InputItem {
                now_playing: Some("Second Song".to_string()),
                ..Default::default()
            },
        ];
        let mut playlist = InMemoryPlaylistControl::new(items);
        let mut delegate = VlcNotificationDelegate::init_with_playlist(
            DefaultUserNotificationCenter::new(),
            &mut playlist,
        )
        .unwrap();

        let first_id = delegate
            .current_input_item_changed(playlist.current_item().cloned().as_ref())
            .unwrap();
        assert_eq!(delegate.last_notification_id(), Some(first_id));
        assert_eq!(delegate.center().delivered_count(), 1);

        // Activate Skip button on notification -> locks, advances playlist, unlocks.
        let mut activated = delegate.center().delivered_notifications()[0].clone();
        activated.activation_type = NotificationActivationType::ActionButtonClicked;
        delegate
            .did_activate_notification(&activated, &mut playlist)
            .expect("skip should advance playlist");
        assert!(!playlist.locked);
        assert_eq!(playlist.current_index, 1);
        assert_eq!(playlist.next_calls, 1);

        // Deliver second notification -> removes first from Notification Center.
        let second_id = delegate
            .current_input_item_changed(playlist.current_item().cloned().as_ref())
            .unwrap();
        assert_ne!(first_id, second_id);
        assert_eq!(delegate.center().delivered_count(), 1);
        assert_eq!(delegate.center().delivered_notifications()[0].id, second_id);

        delegate.close(Some(&mut playlist));
        assert_eq!(delegate.center().delivered_count(), 0);
    }

    #[test]
    fn chars_to_string_and_uri_to_path_edge_cases() {
        assert_eq!(chars_to_string(None), None);
        assert_eq!(chars_to_string(Some(b"hello\0ignored")), Some("hello".to_string()));
        assert_eq!(chars_to_string(Some(&[0xff, 0xfe])), None);

        assert_eq!(
            uri_to_path("file://localhost/tmp/art%20cover.jpg").as_deref(),
            Some("/tmp/art cover.jpg")
        );
        assert_eq!(uri_to_path("https://example.com/art.jpg"), None);
        assert_eq!(uri_to_path("file:///bad%ZZ"), None);
    }
}
