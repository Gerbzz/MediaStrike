//! Pure-Rust port of `videolan/vlc` `modules/misc/inhibit/dbus.c`
//! ("D-Bus screen saver inhibition").
//!
//! Upstream provenance:
//! - Original file: `modules/misc/inhibit/dbus.c`
//! - Copyright (C) 2009-2012 Rémi Denis-Courmont
//! - Copyright (C) 2007-2012 Rafaël Carré
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Based on the freedesktop Power Management Specification version 0.2.

use std::collections::{HashSet, VecDeque};

use crate::prelude::*;

/// VLC inhibit flag: no inhibition.
pub const VLC_INHIBIT_NONE: u32 = 0;
/// VLC inhibit flag: processor is in use (do not suspend).
pub const VLC_INHIBIT_SUSPEND: u32 = 0x1;
/// VLC inhibit flag: display is in use (do not blank/lock).
pub const VLC_INHIBIT_DISPLAY: u32 = 0x2;
/// VLC inhibit flag mask for audio playback.
pub const VLC_INHIBIT_AUDIO: u32 = VLC_INHIBIT_SUSPEND;
/// VLC inhibit flag mask for video playback.
pub const VLC_INHIBIT_VIDEO: u32 = VLC_INHIBIT_SUSPEND | VLC_INHIBIT_DISPLAY;

/// GNOME / MATE session manager inhibit bitmask (`idle | suspend = 0xC`).
pub const GNOME_INHIBIT_FLAGS: u32 = 0xC;

/// Default application identifier sent in D-Bus `Inhibit` calls (`PACKAGE`).
pub const DEFAULT_APP_NAME: &str = "vlc";

/// VLC module descriptor metadata.
pub const MODULE_SHORTNAME: &str = "D-Bus screensaver";
pub const MODULE_DESCRIPTION: &str = "D-Bus screen saver inhibition";
pub const MODULE_CAPABILITY: &str = "inhibit";
pub const MODULE_SCORE: i32 = 20;

/// Supported D-Bus screen-saver / power-management inhibition APIs (`enum vlc_inhibit_api`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(usize)]
pub enum VlcInhibitApi {
    /// KDE >= 4 and GNOME >= 3.10 (`org.freedesktop.ScreenSaver`).
    FdoSs = 0,
    /// KDE and GNOME <= 2.26 and Xfce (`org.freedesktop.PowerManagement`).
    FdoPm = 1,
    /// MATE >= 1.0 (`org.mate.SessionManager`).
    Mate = 2,
    /// GNOME 2.26..3.4 (`org.gnome.SessionManager`).
    Gnome = 3,
}

/// Number of supported D-Bus inhibit APIs (`MAX_API = GNOME + 1`).
pub const MAX_API: usize = 4;

/// D-Bus well-known service names indexed by `VlcInhibitApi as usize`.
pub const DBUS_SERVICE: [&str; MAX_API] = [
    "org.freedesktop.ScreenSaver",
    "org.freedesktop.PowerManagement",
    "org.mate.SessionManager",
    "org.gnome.SessionManager",
];

/// D-Bus interface names indexed by `VlcInhibitApi as usize`.
pub const DBUS_INTERFACE: [&str; MAX_API] = [
    "org.freedesktop.ScreenSaver",
    "org.freedesktop.PowerManagement.Inhibit",
    "org.mate.SessionManager",
    "org.gnome.SessionManager",
];

/// D-Bus object paths indexed by `VlcInhibitApi as usize`.
pub const DBUS_PATH: [&str; MAX_API] = [
    "/ScreenSaver",
    "/org/freedesktop/PowerManagement/Inhibit",
    "/org/mate/SessionManager",
    "/org/gnome/SessionManager",
];

/// D-Bus method names for releasing an inhibition cookie indexed by `VlcInhibitApi as usize`.
pub const DBUS_METHOD_UNINHIBIT: [&str; MAX_API] = [
    "UnInhibit",
    "UnInhibit",
    "Uninhibit",
    "Uninhibit",
];

impl VlcInhibitApi {
    /// All supported D-Bus APIs in probe priority order.
    pub const ALL: [Self; MAX_API] = [Self::FdoSs, Self::FdoPm, Self::Mate, Self::Gnome];

    /// Returns the well-known D-Bus service name for this API.
    pub const fn service(self) -> &'static str {
        DBUS_SERVICE[self as usize]
    }

    /// Returns the D-Bus interface name for this API.
    pub const fn interface(self) -> &'static str {
        DBUS_INTERFACE[self as usize]
    }

    /// Returns the D-Bus object path for this API.
    pub const fn path(self) -> &'static str {
        DBUS_PATH[self as usize]
    }

    /// Returns the D-Bus `UnInhibit` / `Uninhibit` method name for this API.
    pub const fn uninhibit_method(self) -> &'static str {
        DBUS_METHOD_UNINHIBIT[self as usize]
    }

    /// Returns `true` if `Inhibit` takes `(app, toplevel_xid, reason, flags)` instead of `(app, reason)`.
    pub const fn uses_session_manager_args(self) -> bool {
        matches!(self, Self::Mate | Self::Gnome)
    }
}

/// Typed argument carried inside a D-Bus method call.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum DbusArg {
    String(String),
    Uint32(u32),
}

/// Outbound D-Bus method call message.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DbusMethodCall {
    pub destination: String,
    pub path: String,
    pub interface: String,
    pub method: String,
    pub args: Vec<DbusArg>,
}

/// Handle to an asynchronous D-Bus `Inhibit` reply (`DBusPendingCall`).
pub trait DbusPendingReply {
    /// Blocks for the reply and extracts the `uint32` inhibition cookie, if valid.
    fn block_and_take_cookie(&mut self) -> Option<u32>;

    /// Cancels the pending call without reading its reply.
    fn cancel(&mut self);
}

/// Abstraction over a private D-Bus session bus connection (`DBusConnection`).
pub trait DbusSessionBus {
    /// Returns `true` if `service` currently has an owner on the session bus.
    fn name_has_owner(&mut self, service: &str) -> bool;

    /// Sends a method call and returns a pending reply handle expecting a `uint32` cookie.
    fn send_with_reply(&mut self, msg: DbusMethodCall) -> Option<Box<dyn DbusPendingReply>>;

    /// Sends a one-way method call (used for `UnInhibit`/`Uninhibit`).
    fn send(&mut self, msg: DbusMethodCall) -> bool;

    /// Flushes queued outbound messages on the connection.
    fn flush(&mut self);
}

/// State machine for D-Bus power-management/screensaver inhibition (`vlc_inhibit_sys_t`).
pub struct VlcInhibitDbus<B: DbusSessionBus> {
    conn: B,
    pending: Option<Box<dyn DbusPendingReply>>,
    cookie: u32,
    api: VlcInhibitApi,
    app_name: String,
}

impl<B: DbusSessionBus> VlcInhibitDbus<B> {
    /// Probes the session bus for a supported inhibition service and initializes the inhibitor
    /// (`Open` in `modules/misc/inhibit/dbus.c`).
    pub fn open(conn: B) -> VlcResult<Self> {
        Self::with_app_name(conn, DEFAULT_APP_NAME)
    }

    /// Probes the session bus with a custom application identifier.
    pub fn with_app_name(mut conn: B, app_name: impl Into<String>) -> VlcResult<Self> {
        for api in VlcInhibitApi::ALL {
            if conn.name_has_owner(api.service()) {
                return Ok(Self {
                    conn,
                    pending: None,
                    cookie: 0,
                    api,
                    app_name: app_name.into(),
                });
            }
        }

        Err(VlcError::Generic(
            "no supported D-Bus screensaver/power-management service found".to_owned(),
        ))
    }

    /// Updates screensaver / power-management inhibition according to `flags`
    /// (`Inhibit` in `modules/misc/inhibit/dbus.c`).
    pub fn inhibit(&mut self, flags: u32) {
        // Receive reply from previous request, possibly hours later.
        // The pending reply cannot simply be cancelled, otherwise the cookie would be
        // lost and inhibition would remain active until disconnection from the bus.
        if let Some(mut pending) = self.pending.take() {
            self.cookie = pending.block_and_take_cookie().unwrap_or(0);
        }

        // Preserve exact C check: `if (!sys->cookie == !flags) return;`
        let has_cookie = self.cookie != 0;
        let want_inhibit = flags != 0;
        if has_cookie == want_inhibit {
            return;
        }

        let method = if want_inhibit {
            "Inhibit"
        } else {
            self.api.uninhibit_method()
        };

        let args = if want_inhibit {
            let reason = if (flags & VLC_INHIBIT_VIDEO) != 0 {
                "Playing video"
            } else {
                "Playing audio"
            };
            debug_assert_eq!(self.cookie, 0);

            if self.api.uses_session_manager_args() {
                let xid: u32 = 0;
                let gflags: u32 = GNOME_INHIBIT_FLAGS;
                vec![
                    DbusArg::String(self.app_name.clone()),
                    DbusArg::Uint32(xid),
                    DbusArg::String(reason.to_owned()),
                    DbusArg::Uint32(gflags),
                ]
            } else {
                vec![
                    DbusArg::String(self.app_name.clone()),
                    DbusArg::String(reason.to_owned()),
                ]
            }
        } else {
            debug_assert_ne!(self.cookie, 0);
            vec![DbusArg::Uint32(self.cookie)]
        };

        let msg = DbusMethodCall {
            destination: self.api.service().to_owned(),
            path: self.api.path().to_owned(),
            interface: self.api.interface().to_owned(),
            method: method.to_owned(),
            args,
        };

        if want_inhibit {
            self.pending = self.conn.send_with_reply(msg);
        } else if self.conn.send(msg) {
            self.cookie = 0;
        }

        self.conn.flush();
    }

    /// Cancels any outstanding pending reply and closes the inhibitor (`Close`).
    pub fn close(mut self) {
        if let Some(mut pending) = self.pending.take() {
            pending.cancel();
        }
    }

    /// Returns the active D-Bus API selected during `open`.
    pub const fn api(&self) -> VlcInhibitApi {
        self.api
    }

    /// Returns the currently held inhibition cookie (`0` when not inhibited).
    pub const fn cookie(&self) -> u32 {
        self.cookie
    }

    /// Returns `true` if an `Inhibit` reply is still pending.
    pub fn has_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// Returns a shared reference to the underlying session bus.
    pub const fn bus(&self) -> &B {
        &self.conn
    }

    /// Returns a mutable reference to the underlying session bus.
    pub fn bus_mut(&mut self) -> &mut B {
        &mut self.conn
    }
}

impl<B: DbusSessionBus> Drop for VlcInhibitDbus<B> {
    fn drop(&mut self) {
        if let Some(mut pending) = self.pending.take() {
            pending.cancel();
        }
    }
}

/// Deterministic in-memory D-Bus session bus implementation for testing and offline simulation.
#[derive(Debug, Default)]
pub struct InMemoryDbusBus {
    pub owned_services: HashSet<String>,
    pub sent_messages: Vec<DbusMethodCall>,
    pub reply_cookies: VecDeque<Option<u32>>,
    pub send_succeeds: bool,
    pub flush_count: usize,
    pub cancelled_count: usize,
}

impl InMemoryDbusBus {
    /// Creates an empty in-memory bus where `send` succeeds by default.
    pub fn new() -> Self {
        Self {
            owned_services: HashSet::new(),
            sent_messages: Vec::new(),
            reply_cookies: VecDeque::new(),
            send_succeeds: true,
            flush_count: 0,
            cancelled_count: 0,
        }
    }

    /// Registers a well-known service name as owned on this bus.
    pub fn add_service(&mut self, service: &str) {
        self.owned_services.insert(service.to_owned());
    }

    /// Queues a reply cookie (`Some(cookie)` or `None` for invalid/missing reply) for the next
    /// `send_with_reply` call.
    pub fn push_reply_cookie(&mut self, cookie: Option<u32>) {
        self.reply_cookies.push_back(cookie);
    }
}

struct InMemoryPendingReply {
    cookie: Option<u32>,
    cancelled: std::rc::Rc<std::cell::Cell<usize>>,
}

impl DbusPendingReply for InMemoryPendingReply {
    fn block_and_take_cookie(&mut self) -> Option<u32> {
        self.cookie.take()
    }

    fn cancel(&mut self) {
        self.cancelled.set(self.cancelled.get() + 1);
    }
}

/// Wrapper around `InMemoryDbusBus` that also tracks cancelled pending calls via shared counter.
#[derive(Debug, Default)]
pub struct TrackedInMemoryDbusBus {
    pub inner: InMemoryDbusBus,
    cancelled: std::rc::Rc<std::cell::Cell<usize>>,
}

impl TrackedInMemoryDbusBus {
    pub fn new() -> Self {
        Self {
            inner: InMemoryDbusBus::new(),
            cancelled: std::rc::Rc::new(std::cell::Cell::new(0)),
        }
    }

    pub fn add_service(&mut self, service: &str) {
        self.inner.add_service(service);
    }

    pub fn push_reply_cookie(&mut self, cookie: Option<u32>) {
        self.inner.push_reply_cookie(cookie);
    }

    pub fn cancelled_count(&self) -> usize {
        self.cancelled.get()
    }
}

impl DbusSessionBus for TrackedInMemoryDbusBus {
    fn name_has_owner(&mut self, service: &str) -> bool {
        self.inner.owned_services.contains(service)
    }

    fn send_with_reply(&mut self, msg: DbusMethodCall) -> Option<Box<dyn DbusPendingReply>> {
        self.inner.sent_messages.push(msg);
        if !self.inner.send_succeeds {
            return None;
        }
        let cookie = self.inner.reply_cookies.pop_front().flatten();
        Some(Box::new(InMemoryPendingReply {
            cookie,
            cancelled: std::rc::Rc::clone(&self.cancelled),
        }))
    }

    fn send(&mut self, msg: DbusMethodCall) -> bool {
        self.inner.sent_messages.push(msg);
        self.inner.send_succeeds
    }

    fn flush(&mut self) {
        self.inner.flush_count += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_metadata_tables_match_upstream() {
        assert_eq!(MAX_API, 4);
        assert_eq!(VlcInhibitApi::FdoSs.service(), "org.freedesktop.ScreenSaver");
        assert_eq!(VlcInhibitApi::FdoSs.path(), "/ScreenSaver");
        assert_eq!(VlcInhibitApi::FdoSs.uninhibit_method(), "UnInhibit");
        assert!(!VlcInhibitApi::FdoSs.uses_session_manager_args());

        assert_eq!(VlcInhibitApi::FdoPm.service(), "org.freedesktop.PowerManagement");
        assert_eq!(
            VlcInhibitApi::FdoPm.interface(),
            "org.freedesktop.PowerManagement.Inhibit"
        );
        assert_eq!(
            VlcInhibitApi::FdoPm.path(),
            "/org/freedesktop/PowerManagement/Inhibit"
        );
        assert_eq!(VlcInhibitApi::FdoPm.uninhibit_method(), "UnInhibit");

        assert_eq!(VlcInhibitApi::Mate.service(), "org.mate.SessionManager");
        assert_eq!(VlcInhibitApi::Mate.uninhibit_method(), "Uninhibit");
        assert!(VlcInhibitApi::Mate.uses_session_manager_args());

        assert_eq!(VlcInhibitApi::Gnome.service(), "org.gnome.SessionManager");
        assert_eq!(VlcInhibitApi::Gnome.uninhibit_method(), "Uninhibit");
        assert!(VlcInhibitApi::Gnome.uses_session_manager_args());
    }

    #[test]
    fn open_probes_in_priority_order_and_fails_when_missing() {
        let empty_bus = TrackedInMemoryDbusBus::new();
        assert!(matches!(VlcInhibitDbus::open(empty_bus), Err(VlcError::Generic(_))));

        let mut bus = TrackedInMemoryDbusBus::new();
        bus.add_service(DBUS_SERVICE[VlcInhibitApi::Gnome as usize]);
        bus.add_service(DBUS_SERVICE[VlcInhibitApi::FdoPm as usize]);

        let ih = VlcInhibitDbus::open(bus).expect("should select highest-priority owned API");
        assert_eq!(ih.api(), VlcInhibitApi::FdoPm);
        assert_eq!(ih.cookie(), 0);
        assert!(!ih.has_pending());
    }

    #[test]
    fn fdo_inhibit_and_uninhibit_state_machine() {
        let mut bus = TrackedInMemoryDbusBus::new();
        bus.add_service(DBUS_SERVICE[VlcInhibitApi::FdoSs as usize]);
        bus.push_reply_cookie(Some(42));

        let mut ih = VlcInhibitDbus::open(bus).unwrap();

        // Uninhibit when not inhibited is a no-op.
        ih.inhibit(VLC_INHIBIT_NONE);
        assert!(ih.bus().inner.sent_messages.is_empty());

        // Inhibit video sends 2-arg FDO Inhibit call and stores pending reply.
        ih.inhibit(VLC_INHIBIT_VIDEO);
        assert!(ih.has_pending());
        assert_eq!(ih.cookie(), 0);
        assert_eq!(ih.bus().inner.sent_messages.len(), 1);
        assert_eq!(
            ih.bus().inner.sent_messages[0],
            DbusMethodCall {
                destination: "org.freedesktop.ScreenSaver".to_owned(),
                path: "/ScreenSaver".to_owned(),
                interface: "org.freedesktop.ScreenSaver".to_owned(),
                method: "Inhibit".to_owned(),
                args: vec![
                    DbusArg::String("vlc".to_owned()),
                    DbusArg::String("Playing video".to_owned()),
                ],
            }
        );

        // Changing non-zero flags collects cookie (42) and returns early (matching upstream FIXME).
        ih.inhibit(VLC_INHIBIT_AUDIO);
        assert!(!ih.has_pending());
        assert_eq!(ih.cookie(), 42);
        assert_eq!(ih.bus().inner.sent_messages.len(), 1);

        // Uninhibit sends UnInhibit(42) and resets cookie to 0.
        ih.inhibit(VLC_INHIBIT_NONE);
        assert_eq!(ih.cookie(), 0);
        assert_eq!(ih.bus().inner.sent_messages.len(), 2);
        assert_eq!(
            ih.bus().inner.sent_messages[1],
            DbusMethodCall {
                destination: "org.freedesktop.ScreenSaver".to_owned(),
                path: "/ScreenSaver".to_owned(),
                interface: "org.freedesktop.ScreenSaver".to_owned(),
                method: "UnInhibit".to_owned(),
                args: vec![DbusArg::Uint32(42)],
            }
        );
        assert_eq!(ih.bus().inner.flush_count, 2);
    }

    #[test]
    fn gnome_session_args_and_pending_cancel_on_close() {
        let mut bus = TrackedInMemoryDbusBus::new();
        bus.add_service(DBUS_SERVICE[VlcInhibitApi::Gnome as usize]);
        // Simulate reply that fails to parse or returns no cookie first, then a second pending call.
        bus.push_reply_cookie(None);
        bus.push_reply_cookie(Some(99));

        let mut ih = VlcInhibitDbus::open(bus).unwrap();
        ih.inhibit(VLC_INHIBIT_SUSPEND);
        assert!(ih.has_pending());

        // Pending reply yields None -> cookie remains 0, so calling inhibit(VIDEO) still sends a
        // fresh Inhibit request. Wait: VLC_INHIBIT_SUSPEND has bit 0x1 set, which overlaps
        // VLC_INHIBIT_VIDEO (0x3). Verify the exact reason and 4-arg GNOME payload.
        ih.inhibit(VLC_INHIBIT_NONE);
        assert_eq!(ih.cookie(), 0);
        assert!(!ih.has_pending());

        // Re-inhibit with audio-only mask if non-video: note VLC_INHIBIT_AUDIO == VLC_INHIBIT_SUSPEND
        // overlaps VLC_INHIBIT_VIDEO (0x3), matching `(flags & VLC_INHIBIT_VIDEO) != 0` in C.
        // Using flag bit 0x4 exercises the "Playing audio" fallback branch.
        ih.inhibit(0x4);
        assert!(ih.has_pending());
        assert_eq!(ih.bus().inner.sent_messages.len(), 2);
        assert_eq!(
            ih.bus().inner.sent_messages[1].args,
            vec![
                DbusArg::String("vlc".to_owned()),
                DbusArg::Uint32(0),
                DbusArg::String("Playing audio".to_owned()),
                DbusArg::Uint32(GNOME_INHIBIT_FLAGS),
            ]
        );

        let cancelled_counter = std::rc::Rc::clone(&ih.bus().cancelled);
        assert_eq!(cancelled_counter.get(), 0);
        ih.close();
        assert_eq!(cancelled_counter.get(), 1);
    }
}
