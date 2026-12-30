//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/qt.hpp` (Qt interface header).
//!
//! Copyright (C) 2006-2009 the VideoLAN team
//! Upstream authors: Clément Stenac, Jean-Baptiste Kempf
//!
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (`GPL-2.0-or-later`; compatible with VLC `LGPL-2.1-or-later` / `GPL-2.0-or-later`
//! module provenance).

use std::collections::HashMap;
use std::ops::{Deref, DerefMut};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Minimum required Qt version tuple `(major, minor, patch)` when building with
/// static Qt (`QT_VERSION_CHECK(6, 12, 1)`).
pub const MIN_STATIC_QT_VERSION: (u32, u32, u32) = (6, 12, 1);

/// Packs a `(major, minor, patch)` version triple using Qt's `QT_VERSION_CHECK` encoding.
pub const fn qt_version_check(major: u32, minor: u32, patch: u32) -> u32 {
    ((major & 0xff) << 16) | ((minor & 0xff) << 8) | (patch & 0xff)
}

/// Packed minimum static Qt version (`QT_VERSION_CHECK(6, 12, 1)`).
pub const MIN_STATIC_QT_VERSION_PACKED: u32 = qt_version_check(6, 12, 1);

/// Verifies whether a Qt version meets the static build minimum (`>= 6.12.1`).
pub const fn meets_min_static_qt_version(major: u32, minor: u32, patch: u32) -> bool {
    qt_version_check(major, minor, patch) >= MIN_STATIC_QT_VERSION_PACKED
}

/// Event type offset for Input Manager events (`IMEventTypeOffset`).
pub const IM_EVENT_TYPE_OFFSET: i32 = 0;

/// Event type offset for Message events (`MsgEventTypeOffset`).
pub const MSG_EVENT_TYPE_OFFSET: i32 = 100;

/// Custom Qt event type base offsets defined in `qt.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
pub enum QtEventTypeOffset {
    InputManager = IM_EVENT_TYPE_OFFSET,
    Message = MSG_EVENT_TYPE_OFFSET,
}

impl QtEventTypeOffset {
    /// Returns the numeric offset value.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

/// Notification policy constant: never show notifications.
pub const NOTIFICATION_NEVER: i32 = 0;
/// Notification policy constant: show notifications only when minimized.
pub const NOTIFICATION_MINIMIZED: i32 = 1;
/// Notification policy constant: always show notifications.
pub const NOTIFICATION_ALWAYS: i32 = 2;

/// Desktop notification display policy (`NOTIFICATION_*` enum in `qt.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum NotificationMode {
    #[default]
    Never = NOTIFICATION_NEVER,
    Minimized = NOTIFICATION_MINIMIZED,
    Always = NOTIFICATION_ALWAYS,
}

impl NotificationMode {
    /// Returns the raw integer representation matching upstream VLC config values.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Evaluates whether a notification should be displayed given minimization state.
    pub const fn should_notify(self, is_minimized: bool) -> bool {
        match self {
            Self::Never => false,
            Self::Minimized => is_minimized,
            Self::Always => true,
        }
    }
}

impl TryFrom<i32> for NotificationMode {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        match value {
            NOTIFICATION_NEVER => Ok(Self::Never),
            NOTIFICATION_MINIMIZED => Ok(Self::Minimized),
            NOTIFICATION_ALWAYS => Ok(Self::Always),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown NotificationMode value: {value}"
            ))),
        }
    }
}

/// Day of the year after which the usual VLC cone wears a Father Xmas hat
/// (`QT_XMAS_JOKE_DAY`).
pub const QT_XMAS_JOKE_DAY: u16 = 354;

/// Returns `true` when `day_of_year` falls after [`QT_XMAS_JOKE_DAY`].
pub const fn is_xmas_joke_day(day_of_year: u16) -> bool {
    day_of_year > QT_XMAS_JOKE_DAY
}

/// User directory categories corresponding to `vlc_userdir_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcUserDir {
    Home,
    Config,
    Cache,
    Data,
    Desktop,
    Download,
    Music,
    Pictures,
    Videos,
    Templates,
    PublicShare,
}

/// Minimal pure-Rust representation of `vlc_object_t` metadata embedded in `qt_intf_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcObject {
    pub type_name: String,
    pub object_id: u64,
    pub force: bool,
}

impl Default for VlcObject {
    fn default() -> Self {
        Self {
            type_name: "qt".to_string(),
            object_id: 0,
            force: false,
        }
    }
}

/// Opaque forward-declared `intf_dialog_args_t` payload.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct IntfDialogArgs {
    pub dialog_id: i32,
    pub modal: bool,
    pub title: Option<String>,
    pub args: Vec<String>,
    pub extra: VlcMeta,
}

/// Opaque forward-declared `intf_thread_t` descriptor.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IntfThread {
    pub module_name: String,
    pub active: bool,
}

/// Opaque forward-declared `vlc_playlist_t` handle.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcPlaylist {
    pub id: u64,
}

/// Opaque forward-declared `vlc_player_t` handle.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcPlayer {
    pub id: u64,
}

/// Opaque forward-declared `MainCtx` interface context.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MainCtx {
    pub initialized: bool,
}

/// Opaque forward-declared `vlc::playlist::PlaylistController`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlaylistController {
    pub attached: bool,
}

/// Opaque forward-declared `PlayerController`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlayerController {
    pub attached: bool,
}

/// Opaque forward-declared `vlc::Compositor`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Compositor {
    pub name: String,
}

/// Safe pure-Rust `QSettings` store (`qt_intf_t::mainSettings`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct QtSettings {
    entries: HashMap<String, VlcValue>,
}

impl QtSettings {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_value(&mut self, key: impl Into<String>, value: VlcValue) {
        self.entries.insert(key.into(), value);
    }

    pub fn value(&self, key: &str) -> Option<&VlcValue> {
        self.entries.get(key)
    }

    pub fn remove(&mut self, key: &str) -> Option<VlcValue> {
        self.entries.remove(key)
    }

    pub fn contains(&self, key: &str) -> bool {
        self.entries.contains_key(key)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Counting semaphore mirroring `vlc_sem_t` for `qt_intf_t::wait_quit`.
#[derive(Debug, Default)]
pub struct QuitSemaphore {
    count: Mutex<u32>,
    cv: Condvar,
}

impl QuitSemaphore {
    pub fn new(initial: u32) -> Self {
        Self {
            count: Mutex::new(initial),
            cv: Condvar::new(),
        }
    }

    /// Increments the semaphore and wakes one waiter (`vlc_sem_post`).
    pub fn post(&self) {
        if let Ok(mut guard) = self.count.lock() {
            *guard = guard.saturating_add(1);
            self.cv.notify_one();
        }
    }

    /// Attempts to decrement the semaphore without blocking.
    pub fn try_wait(&self) -> bool {
        if let Ok(mut guard) = self.count.lock() {
            if *guard > 0 {
                *guard -= 1;
                return true;
            }
        }
        false
    }

    /// Waits up to `timeout` for a permit, returning `true` if acquired.
    pub fn wait_timeout(&self, timeout: Duration) -> bool {
        let Ok(mut guard) = self.count.lock() else {
            return false;
        };
        let deadline = Instant::now() + timeout;
        while *guard == 0 {
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            let remaining = deadline.saturating_duration_since(now);
            match self.cv.wait_timeout(guard, remaining) {
                Ok((new_guard, result)) => {
                    guard = new_guard;
                    if result.timed_out() && *guard == 0 {
                        return false;
                    }
                }
                Err(_) => return false,
            }
        }
        *guard -= 1;
        true
    }
}

/// Callback signature corresponding to `qt_intf_t::pf_show_dialog`.
pub type ShowDialogCallback =
    Box<dyn FnMut(Option<&mut IntfThread>, i32, i32, Option<&mut IntfDialogArgs>) + Send>;

/// Module internal state mirroring `struct qt_intf_t` in `modules/gui/qt/qt.hpp`.
pub struct QtIntf {
    pub obj: VlcObject,
    /// Pointer/handle to the actual `intf_thread_t` module.
    pub intf: Option<IntfThread>,
    /// Dialog provider callback (`pf_show_dialog`).
    pub pf_show_dialog: Option<ShowDialogCallback>,
    /// Thread identifier representing `vlc_thread_t thread`.
    pub thread_id: Option<u64>,
    /// Semaphore used to signal/await interface shutdown (`wait_quit`).
    pub wait_quit: Arc<QuitSemaphore>,
    /// Main interface context (`None` when running in DialogProvider mode).
    pub p_mi: Option<Box<MainCtx>>,
    /// Qt state settings isolated from main VLC configuration (`mainSettings`).
    pub main_settings: QtSettings,
    /// Tracks whether a preferences reset is pending (`preferencesResetPending`).
    pub preferences_reset_pending: bool,
    /// `true` for DialogProvider/Skins mode, `false` for full Qt interface mode.
    pub b_is_dialog_provider: bool,
    /// Attached playlist handle (`p_playlist`).
    pub p_playlist: Option<VlcPlaylist>,
    /// Attached player handle (`p_player`).
    pub p_player: Option<VlcPlayer>,
    /// Attached main playlist controller (`p_mainPlaylistController`).
    pub p_main_playlist_controller: Option<PlaylistController>,
    /// Attached main player controller (`p_mainPlayerController`).
    pub p_main_player_controller: Option<PlayerController>,
    /// Owned compositor (`std::unique_ptr<vlc::Compositor> p_compositor`).
    pub p_compositor: Option<Box<Compositor>>,
    /// Reference counter (`refCount`).
    pub ref_count: i32,
    /// Shutdown flag (`isShuttingDown`).
    pub is_shutting_down: bool,
}

impl Default for QtIntf {
    fn default() -> Self {
        Self {
            obj: VlcObject::default(),
            intf: None,
            pf_show_dialog: None,
            thread_id: None,
            wait_quit: Arc::new(QuitSemaphore::new(0)),
            p_mi: None,
            main_settings: QtSettings::new(),
            preferences_reset_pending: false,
            b_is_dialog_provider: false,
            p_playlist: None,
            p_player: None,
            p_main_playlist_controller: None,
            p_main_player_controller: None,
            p_compositor: None,
            ref_count: 1,
            is_shutting_down: false,
        }
    }
}

impl QtIntf {
    /// Creates a new `QtIntf` instance with default settings and `ref_count = 1`.
    pub fn new(is_dialog_provider: bool) -> Self {
        Self {
            b_is_dialog_provider: is_dialog_provider,
            ..Self::default()
        }
    }

    /// Equivalent to `#define getSettings() p_intf->mainSettings`.
    pub fn get_settings(&self) -> &QtSettings {
        &self.main_settings
    }

    /// Mutable access to `main_settings`.
    pub fn get_settings_mut(&mut self) -> &mut QtSettings {
        &mut self.main_settings
    }

    /// Invokes `pf_show_dialog` if configured.
    pub fn show_dialog(
        &mut self,
        dialog_id: i32,
        arg: i32,
        dialog_args: Option<&mut IntfDialogArgs>,
    ) -> VlcResult<()> {
        let Some(callback) = self.pf_show_dialog.as_mut() else {
            return Err(VlcError::Unsupported(
                "pf_show_dialog callback is not registered".to_string(),
            ));
        };
        callback(self.intf.as_mut(), dialog_id, arg, dialog_args);
        Ok(())
    }

    /// Increments `ref_count` and returns the updated count.
    pub fn add_ref(&mut self) -> i32 {
        self.ref_count = self.ref_count.saturating_add(1);
        self.ref_count
    }

    /// Decrements `ref_count` (clamped at zero) and returns the updated count.
    pub fn release_ref(&mut self) -> i32 {
        if self.ref_count > 0 {
            self.ref_count -= 1;
        }
        self.ref_count
    }

    /// Marks the interface as shutting down and posts to `wait_quit`.
    pub fn signal_quit(&mut self) {
        self.is_shutting_down = true;
        self.wait_quit.post();
    }
}

/// Safe RAII lock guard mirroring `template <typename T, LOCK, UNLOCK> class vlc_locker`.
///
/// Acquires the lock on construction and guarantees unlocking on drop.
pub struct VlcLocker<'a, T, U>
where
    U: FnMut(&mut T),
{
    target: &'a mut T,
    unlock: Option<U>,
}

impl<'a, T, U> VlcLocker<'a, T, U>
where
    U: FnMut(&mut T),
{
    /// Locks `target` immediately with `lock` and stores `unlock` to run on `Drop`.
    pub fn new<L>(target: &'a mut T, lock: L, unlock: U) -> Self
    where
        L: FnOnce(&mut T),
    {
        lock(target);
        Self {
            target,
            unlock: Some(unlock),
        }
    }
}

impl<'a, T> VlcLocker<'a, T, fn(&mut T)> {
    /// Convenience constructor matching `vlc_locker<T, LOCK, UNLOCK>` function pointers.
    pub fn from_fns(target: &'a mut T, lock: fn(&mut T), unlock: fn(&mut T)) -> Self {
        Self::new(target, lock, unlock)
    }
}

impl<T, U> Deref for VlcLocker<'_, T, U>
where
    U: FnMut(&mut T),
{
    type Target = T;

    fn deref(&self) -> &Self::Target {
        self.target
    }
}

impl<T, U> DerefMut for VlcLocker<'_, T, U>
where
    U: FnMut(&mut T),
{
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.target
    }
}

impl<T, U> Drop for VlcLocker<'_, T, U>
where
    U: FnMut(&mut T),
{
    fn drop(&mut self) {
        if let Some(mut unlock) = self.unlock.take() {
            unlock(self.target);
        }
    }
}

/// Equivalent to `#define qfu( i ) QString::fromUtf8( i )`.
pub fn qfu(input: &str) -> String {
    input.to_owned()
}

/// Decodes raw UTF-8 bytes into a `String`, replacing invalid sequences cleanly.
pub fn qfu_bytes(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Equivalent to `#define qfue( i ) QString::fromUtf8( i ).replace( "&", "&&" )`
/// used for Qt actions and button labels so literal `&` characters are not treated
/// as mnemonic accelerators.
pub fn qfue(input: &str) -> String {
    input.replace('&', "&&")
}

/// Equivalent to `#define qtu( i ) ((i).toUtf8().constData())`.
pub fn qtu(input: &str) -> &[u8] {
    input.as_bytes()
}

/// Equivalent to `#define qfut(...) QObject::tr(...)` / `#define qtr(...) qfut(...)`.
/// Returns the untranslated source text when no external translator catalog is bound.
pub fn qfut(source_text: &str, _disambiguation: Option<&str>, _n: Option<i32>) -> String {
    source_text.to_owned()
}

/// Alias for [`qfut`] matching `#define qtr( ... ) qfut( __VA_ARGS__ )`.
pub fn qtr(source_text: &str) -> String {
    qfut(source_text, None, None)
}

/// Equivalent to `static inline QString QVLCUserDir( vlc_userdir_t type )` using
/// an explicit directory resolver (mirroring `config_GetUserDir`).
///
/// Returns an empty string if `resolver` yields `None`.
pub fn qvlc_user_dir<F>(dir_type: VlcUserDir, resolver: F) -> String
where
    F: FnOnce(VlcUserDir) -> Option<String>,
{
    resolver(dir_type).map(|dir| qfu(&dir)).unwrap_or_default()
}

/// Resolves a `VlcUserDir` from standard process environment variables.
pub fn qvlc_user_dir_from_env(dir_type: VlcUserDir) -> String {
    qvlc_user_dir(dir_type, |kind| {
        let home = std::env::var("HOME")
            .ok()
            .filter(|v| !v.is_empty())
            .or_else(|| std::env::var("USERPROFILE").ok().filter(|v| !v.is_empty()));

        match kind {
            VlcUserDir::Home => home,
            VlcUserDir::Config => std::env::var("XDG_CONFIG_HOME")
                .ok()
                .filter(|v| !v.is_empty())
                .or_else(|| std::env::var("APPDATA").ok().filter(|v| !v.is_empty()))
                .or_else(|| home.map(|h| format!("{h}/.config"))),
            VlcUserDir::Cache => std::env::var("XDG_CACHE_HOME")
                .ok()
                .filter(|v| !v.is_empty())
                .or_else(|| std::env::var("LOCALAPPDATA").ok().filter(|v| !v.is_empty()))
                .or_else(|| home.map(|h| format!("{h}/.cache"))),
            VlcUserDir::Data => std::env::var("XDG_DATA_HOME")
                .ok()
                .filter(|v| !v.is_empty())
                .or_else(|| std::env::var("LOCALAPPDATA").ok().filter(|v| !v.is_empty()))
                .or_else(|| home.map(|h| format!("{h}/.local/share"))),
            VlcUserDir::Desktop => home.map(|h| format!("{h}/Desktop")),
            VlcUserDir::Download => home.map(|h| format!("{h}/Downloads")),
            VlcUserDir::Music => home.map(|h| format!("{h}/Music")),
            VlcUserDir::Pictures => home.map(|h| format!("{h}/Pictures")),
            VlcUserDir::Videos => home.map(|h| format!("{h}/Videos")),
            VlcUserDir::Templates => home.map(|h| format!("{h}/Templates")),
            VlcUserDir::PublicShare => home.map(|h| format!("{h}/Public")),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_version_checks_match_upstream() {
        assert_eq!(QtEventTypeOffset::InputManager.as_i32(), 0);
        assert_eq!(QtEventTypeOffset::Message.as_i32(), 100);
        assert_eq!(NotificationMode::Never.as_i32(), 0);
        assert_eq!(NotificationMode::Minimized.as_i32(), 1);
        assert_eq!(NotificationMode::Always.as_i32(), 2);

        assert!(!NotificationMode::Never.should_notify(true));
        assert!(NotificationMode::Minimized.should_notify(true));
        assert!(!NotificationMode::Minimized.should_notify(false));
        assert!(NotificationMode::Always.should_notify(false));
        assert!(NotificationMode::try_from(99).is_err());

        assert!(meets_min_static_qt_version(6, 12, 1));
        assert!(meets_min_static_qt_version(6, 13, 0));
        assert!(!meets_min_static_qt_version(6, 12, 0));

        assert!(!is_xmas_joke_day(QT_XMAS_JOKE_DAY));
        assert!(is_xmas_joke_day(QT_XMAS_JOKE_DAY + 1));
    }

    #[test]
    fn string_and_user_dir_helpers_behave_faithfully() {
        assert_eq!(qfu("VLC Media Player"), "VLC Media Player");
        assert_eq!(qfue("Save & Exit & Continue"), "Save && Exit && Continue");
        assert_eq!(qtu("abc"), b"abc");
        assert_eq!(qtr("Play"), "Play");

        let resolved = qvlc_user_dir(VlcUserDir::Config, |dir| match dir {
            VlcUserDir::Config => Some("/home/vlc/.config".to_string()),
            _ => None,
        });
        assert_eq!(resolved, "/home/vlc/.config");

        let missing = qvlc_user_dir(VlcUserDir::Cache, |_| None);
        assert_eq!(missing, "");
    }

    #[test]
    fn vlc_locker_runs_lock_and_unlock_on_scope_exit() {
        #[derive(Default)]
        struct Guarded {
            locked: bool,
            lock_count: u32,
            unlock_count: u32,
            value: i32,
        }

        fn lock_fn(state: &mut Guarded) {
            state.locked = true;
            state.lock_count += 1;
        }

        fn unlock_fn(state: &mut Guarded) {
            state.locked = false;
            state.unlock_count += 1;
        }

        let mut state = Guarded::default();
        {
            let mut guard = VlcLocker::from_fns(&mut state, lock_fn, unlock_fn);
            assert!(guard.locked);
            guard.value = 42;
        }
        assert!(!state.locked);
        assert_eq!(state.lock_count, 1);
        assert_eq!(state.unlock_count, 1);
        assert_eq!(state.value, 42);
    }

    #[test]
    fn qt_intf_lifecycle_settings_and_dialog_dispatch() {
        let mut intf = QtIntf::new(true);
        assert!(intf.b_is_dialog_provider);
        assert!(!intf.preferences_reset_pending);
        assert_eq!(intf.ref_count, 1);
        assert_eq!(intf.add_ref(), 2);
        assert_eq!(intf.release_ref(), 1);

        intf.get_settings_mut()
            .set_value("geometry/width", VlcValue::Int(1280));
        assert_eq!(
            intf.get_settings().value("geometry/width"),
            Some(&VlcValue::Int(1280))
        );

        assert!(intf.show_dialog(1, 0, None).is_err());

        let called = Arc::new(Mutex::new((0i32, 0i32)));
        let called_clone = Arc::clone(&called);
        intf.pf_show_dialog = Some(Box::new(move |_thread, id, arg, _args| {
            if let Ok(mut g) = called_clone.lock() {
                *g = (id, arg);
            }
        }));
        assert!(intf.show_dialog(7, 3, None).is_ok());
        assert_eq!(*called.lock().expect("mutex poisoned"), (7, 3));

        intf.signal_quit();
        assert!(intf.is_shutting_down);
        assert!(intf.wait_quit.wait_timeout(Duration::from_millis(1)));
        assert!(!intf.wait_quit.wait_timeout(Duration::from_millis(1)));
    }
}
