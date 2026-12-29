//! Pure-Rust port of `videolan/vlc` `src/posix/specific.c`
//! ("stubs for POSIX OS-specific initialization").
//!
//! Upstream provenance:
//! - Original file: `src/posix/specific.c` (Copyright © 2008 Rémi Denis-Courmont)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later), consistent with
//!   upstream `videolan/vlc`.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Component, Path, PathBuf};

use crate::prelude::*;

/// MPRIS TrackList object path used as the insertion anchor when appending tracks.
pub const MPRIS_APPEND: &str = "/org/mpris/MediaPlayer2/TrackList/Append";

/// MPRIS D-Bus well-known bus name for the primary VLC instance.
pub const MPRIS_BUS_NAME: &str = "org.mpris.MediaPlayer2.vlc";

/// MPRIS root object path.
pub const MPRIS_OBJECT_PATH: &str = "/org/mpris/MediaPlayer2";

/// MPRIS TrackList D-Bus interface name.
pub const MPRIS_TRACKLIST_INTERFACE: &str = "org.mpris.MediaPlayer2.TrackList";

/// MPRIS TrackList method used to enqueue or play an item on a running instance.
pub const MPRIS_ADD_TRACK_METHOD: &str = "AddTrack";

/// Interface string passed to `libvlc_InternalAddIntf` when `"dbus"` is enabled.
pub const DBUS_INTF_NAME: &str = "dbus,none";

/// Log severity mirroring VLC's `msg_Err` / `msg_Warn` / `msg_Dbg` diagnostics.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SystemLogLevel {
    Error,
    Warning,
    Debug,
}

/// Recorded diagnostic emitted during POSIX system initialization/configuration.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SystemLogEntry {
    pub level: SystemLogLevel,
    pub message: String,
}

/// Outcome returned by [`system_configure`] and [`system_configure_dbus`].
///
/// Upstream `system_ConfigureDbus` calls `exit(0)` after forwarding command-line
/// items to a running D-Bus instance. Returning this enum preserves exact
/// control-flow semantics without terminating the host process in library/test code.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SystemConfigureOutcome {
    /// No running instance took over; continue normal LibVLC initialization.
    Continue,
    /// Items were handed off to an already-running instance; exit with status code.
    ExitSingleInstance(i32),
}

/// Payload for an MPRIS `org.mpris.MediaPlayer2.TrackList.AddTrack` D-Bus call.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DbusAddTrackCall {
    pub bus_name: String,
    pub object_path: String,
    pub interface: String,
    pub method: String,
    pub mrl: String,
    pub after_track: String,
    pub play: bool,
}

/// Abstraction over a D-Bus session client for single-instance handoff.
pub trait DbusSessionClient {
    /// Equivalent to `dbus_threads_init_default()`.
    fn threads_init_default(&mut self);

    /// Equivalent to `dbus_bus_get(DBUS_BUS_SESSION, &err)`.
    fn connect_session(&mut self) -> VlcResult<()>;

    /// Equivalent to building `AddTrack`, appending `(mrl, after_track, play)`,
    /// and calling `dbus_connection_send_with_reply_and_block`.
    fn add_track(&mut self, call: &DbusAddTrackCall) -> VlcResult<()>;

    /// Equivalent to `dbus_connection_unref(conn)`.
    fn disconnect(&mut self);
}

/// Minimal `libvlc_int_t` state needed by `src/posix/specific.c`.
#[derive(Debug, Clone, Default)]
pub struct LibVlcInstance {
    vars: HashMap<String, VlcValue>,
    added_interfaces: Vec<String>,
    logs: Vec<SystemLogEntry>,
    base_dir: Option<PathBuf>,
}

impl LibVlcInstance {
    /// Creates an empty LibVLC configuration context.
    pub fn new() -> Self {
        Self::default()
    }

    /// Overrides the working directory used when resolving relative paths to `file://` URIs.
    pub fn with_base_dir(mut self, base_dir: impl Into<PathBuf>) -> Self {
        self.base_dir = Some(base_dir.into());
        self
    }

    /// Sets a LibVLC configuration variable.
    pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    /// Mirrors `var_InheritBool(vlc, name)` (defaults to `false` if unset or non-bool).
    pub fn var_inherit_bool(&self, name: &str) -> bool {
        match self.vars.get(name) {
            Some(VlcValue::Bool(b)) => *b,
            Some(VlcValue::Int(i)) => *i != 0,
            _ => false,
        }
    }

    /// Mirrors `var_GetString(vlc, name)`.
    pub fn var_get_string(&self, name: &str) -> Option<&str> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Mirrors `libvlc_InternalAddIntf(vlc, name)`.
    pub fn internal_add_intf(&mut self, name: &str) {
        self.added_interfaces.push(name.to_string());
    }

    /// Returns the interfaces registered via `libvlc_InternalAddIntf`.
    pub fn added_interfaces(&self) -> &[String] {
        &self.added_interfaces
    }

    /// Returns all diagnostic messages recorded during configuration.
    pub fn logs(&self) -> &[SystemLogEntry] {
        &self.logs
    }

    fn log(&mut self, level: SystemLogLevel, message: impl Into<String>) {
        self.logs.push(SystemLogEntry {
            level,
            message: message.into(),
        });
    }

    fn msg_err(&mut self, message: impl Into<String>) {
        self.log(SystemLogLevel::Error, message);
    }

    fn msg_warn(&mut self, message: impl Into<String>) {
        self.log(SystemLogLevel::Warning, message);
    }

    fn msg_dbg(&mut self, message: impl Into<String>) {
        self.log(SystemLogLevel::Debug, message);
    }
}

/// Pure-Rust equivalent of `void system_Init(void)` from `src/posix/specific.c`.
///
/// Upstream POSIX initialization is an intentional no-op stub.
pub fn system_init() {}

/// Converts a filesystem path to a `file://` URI, mirroring `vlc_path2uri(path, NULL)`.
///
/// - Rejects empty paths and embedded NUL bytes.
/// - Preserves inputs that already contain `"://"`.
/// - Resolves relative paths against `base_dir` (or `std::env::current_dir()` if `None`).
pub fn path_to_file_uri(path: &str, base_dir: Option<&Path>) -> VlcResult<String> {
    if path.is_empty() || path.contains('\0') {
        return Err(VlcError::InvalidArg(
            "path must be non-empty and free of NUL bytes".to_string(),
        ));
    }

    if path.contains("://") {
        return Ok(path.to_string());
    }

    let resolved: PathBuf = if path.starts_with('/') || Path::new(path).is_absolute() {
        PathBuf::from(path)
    } else {
        let cwd = match base_dir {
            Some(dir) => dir.to_path_buf(),
            None => std::env::current_dir()
                .map_err(|err| VlcError::Io(format!("failed to read current_dir: {err}")))?,
        };
        cwd.join(path)
    };

    let normalized = normalize_path(&resolved);
    let mut uri = String::from("file://");
    let raw = normalized.to_string_lossy().replace('\\', "/");

    if !raw.starts_with('/') {
        uri.push('/');
    }
    percent_encode_uri_path(&raw, &mut uri);
    Ok(uri)
}

fn normalize_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !matches!(
                    out.components().next_back(),
                    Some(Component::RootDir | Component::Prefix(_)) | None
                ) {
                    out.pop();
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn percent_encode_uri_path(path: &str, out: &mut String) {
    for &byte in path.as_bytes() {
        let keep = byte.is_ascii_alphanumeric()
            || matches!(byte, b'-' | b'.' | b'_' | b'~' | b'/' | b':');
        if keep {
            out.push(byte as char);
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
}

/// Pure-Rust port of `system_ConfigureDbus(libvlc_int_t *vlc, int argc, const char *const argv[])`.
///
/// Passing `dbus = None` corresponds to building without `HAVE_DBUS` (a no-op
/// returning [`SystemConfigureOutcome::Continue`]). Passing `Some(client)`
/// executes the full single-instance MPRIS D-Bus discovery and track handoff.
pub fn system_configure_dbus(
    vlc: &mut LibVlcInstance,
    args: &[&str],
    dbus: Option<&mut dyn DbusSessionClient>,
) -> SystemConfigureOutcome {
    let Some(client) = dbus else {
        return SystemConfigureOutcome::Continue;
    };

    client.threads_init_default();

    if vlc.var_inherit_bool("dbus") {
        vlc.internal_add_intf(DBUS_INTF_NAME);
    }

    let one_instance = vlc.var_inherit_bool("one-instance");
    let one_from_file = vlc.var_inherit_bool("one-instance-when-started-from-file")
        && vlc.var_inherit_bool("started-from-file");
    if !one_instance && !one_from_file {
        return SystemConfigureOutcome::Continue;
    }

    for &arg in args {
        if arg.starts_with(':') {
            vlc.msg_err(format!(
                "item option {arg} incompatible with single instance"
            ));
            return SystemConfigureOutcome::Continue;
        }
    }

    if let Some(name) = vlc.var_get_string("dbus-mpris-name") {
        if name == MPRIS_BUS_NAME {
            vlc.msg_dbg("no running VLC instance - continuing normally...");
            return SystemConfigureOutcome::Continue;
        }
    }

    if let Err(err) = client.connect_session() {
        vlc.msg_err(format!("D-Bus session bus connection failure: {err}"));
        return SystemConfigureOutcome::Continue;
    }

    vlc.msg_warn("running VLC instance - exiting...");

    let play = !vlc.var_inherit_bool("playlist-enqueue");
    let base_dir = vlc.base_dir.clone();

    for &arg in args {
        let mrl = if arg.contains("://") {
            arg.to_string()
        } else {
            match path_to_file_uri(arg, base_dir.as_deref()) {
                Ok(uri) => uri,
                Err(_) => continue,
            }
        };

        vlc.msg_dbg(format!("adding track {mrl} to running instance"));

        let call = DbusAddTrackCall {
            bus_name: MPRIS_BUS_NAME.to_string(),
            object_path: MPRIS_OBJECT_PATH.to_string(),
            interface: MPRIS_TRACKLIST_INTERFACE.to_string(),
            method: MPRIS_ADD_TRACK_METHOD.to_string(),
            mrl,
            after_track: MPRIS_APPEND.to_string(),
            play,
        };

        if let Err(err) = client.add_track(&call) {
            vlc.msg_err(format!("D-Bus error: {err}"));
            continue;
        }
    }

    client.disconnect();
    SystemConfigureOutcome::ExitSingleInstance(0)
}

/// Pure-Rust port of `void system_Configure(libvlc_int_t *libvlc, int argc, const char *const argv[])`.
pub fn system_configure(
    libvlc: &mut LibVlcInstance,
    args: &[&str],
    dbus: Option<&mut dyn DbusSessionClient>,
) -> SystemConfigureOutcome {
    system_configure_dbus(libvlc, args, dbus)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockDbusClient {
        threads_initialized: bool,
        connected: bool,
        disconnected: bool,
        connect_error: Option<VlcError>,
        fail_on_mrl: Option<String>,
        calls: Vec<DbusAddTrackCall>,
    }

    impl DbusSessionClient for MockDbusClient {
        fn threads_init_default(&mut self) {
            self.threads_initialized = true;
        }

        fn connect_session(&mut self) -> VlcResult<()> {
            if let Some(err) = self.connect_error.clone() {
                return Err(err);
            }
            self.connected = true;
            Ok(())
        }

        fn add_track(&mut self, call: &DbusAddTrackCall) -> VlcResult<()> {
            if self.fail_on_mrl.as_deref() == Some(call.mrl.as_str()) {
                return Err(VlcError::Generic("NameHasNoOwner".to_string()));
            }
            self.calls.push(call.clone());
            Ok(())
        }

        fn disconnect(&mut self) {
            self.disconnected = true;
            self.connected = false;
        }
    }

    #[test]
    fn system_init_and_no_dbus_are_noops() {
        system_init();
        let mut vlc = LibVlcInstance::new();
        vlc.set_var("one-instance", VlcValue::Bool(true));

        let outcome = system_configure(&mut vlc, &["video.mp4"], None);
        assert_eq!(outcome, SystemConfigureOutcome::Continue);
        assert!(vlc.added_interfaces().is_empty());
        assert!(vlc.logs().is_empty());
    }

    #[test]
    fn forwards_tracks_and_resolves_paths_when_single_instance_active() {
        let mut vlc = LibVlcInstance::new().with_base_dir("/media/videos");
        vlc.set_var("dbus", VlcValue::Bool(true));
        vlc.set_var("one-instance", VlcValue::Bool(true));
        vlc.set_var("playlist-enqueue", VlcValue::Bool(true));

        let mut dbus = MockDbusClient::default();
        let outcome = system_configure(
            &mut vlc,
            &["clip 1.mp4", "https://example.org/stream.m3u8"],
            Some(&mut dbus),
        );

        assert_eq!(outcome, SystemConfigureOutcome::ExitSingleInstance(0));
        assert!(dbus.threads_initialized);
        assert!(dbus.disconnected);
        assert_eq!(vlc.added_interfaces(), &[DBUS_INTF_NAME.to_string()][..]);
        assert_eq!(dbus.calls.len(), 2);

        assert_eq!(dbus.calls[0].bus_name, MPRIS_BUS_NAME);
        assert_eq!(dbus.calls[0].object_path, MPRIS_OBJECT_PATH);
        assert_eq!(dbus.calls[0].interface, MPRIS_TRACKLIST_INTERFACE);
        assert_eq!(dbus.calls[0].method, MPRIS_ADD_TRACK_METHOD);
        assert_eq!(dbus.calls[0].after_track, MPRIS_APPEND);
        assert_eq!(dbus.calls[0].mrl, "file:///media/videos/clip%201.mp4");
        assert!(!dbus.calls[0].play);

        assert_eq!(dbus.calls[1].mrl, "https://example.org/stream.m3u8");
        assert!(!dbus.calls[1].play);
    }

    #[test]
    fn rejects_colon_item_options_and_recognizes_self_singleton() {
        let mut vlc = LibVlcInstance::new();
        vlc.set_var("one-instance-when-started-from-file", VlcValue::Bool(true));
        vlc.set_var("started-from-file", VlcValue::Bool(true));

        let mut dbus = MockDbusClient::default();
        let outcome = system_configure(&mut vlc, &[":sout=#dummy", "movie.mkv"], Some(&mut dbus));
        assert_eq!(outcome, SystemConfigureOutcome::Continue);
        assert!(dbus.calls.is_empty());
        assert_eq!(vlc.logs()[0].level, SystemLogLevel::Error);
        assert!(vlc.logs()[0].message.contains(":sout=#dummy"));

        let mut vlc2 = LibVlcInstance::new();
        vlc2.set_var("one-instance", VlcValue::Bool(true));
        vlc2.set_var("dbus-mpris-name", VlcValue::String(MPRIS_BUS_NAME.to_string()));
        let mut dbus2 = MockDbusClient::default();
        let outcome2 = system_configure(&mut vlc2, &["movie.mkv"], Some(&mut dbus2));
        assert_eq!(outcome2, SystemConfigureOutcome::Continue);
        assert!(dbus2.calls.is_empty());
        assert_eq!(vlc2.logs()[0].level, SystemLogLevel::Debug);
    }

    #[test]
    fn handles_dbus_connection_and_send_errors_gracefully() {
        let mut vlc = LibVlcInstance::new();
        vlc.set_var("one-instance", VlcValue::Bool(true));
        let mut failing_dbus = MockDbusClient {
            connect_error: Some(VlcError::Io("no session bus".to_string())),
            ..Default::default()
        };

        let outcome = system_configure(&mut vlc, &["/tmp/a.mp4"], Some(&mut failing_dbus));
        assert_eq!(outcome, SystemConfigureOutcome::Continue);
        assert!(vlc.logs().iter().any(|l| {
            l.level == SystemLogLevel::Error
                && l.message.contains("D-Bus session bus connection failure")
        }));

        let mut vlc2 = LibVlcInstance::new();
        vlc2.set_var("one-instance", VlcValue::Bool(true));
        let mut partial_dbus = MockDbusClient {
            fail_on_mrl: Some("file:///tmp/bad.mp4".to_string()),
            ..Default::default()
        };
        let outcome2 = system_configure(
            &mut vlc2,
            &["/tmp/bad.mp4", "/tmp/good.mp4"],
            Some(&mut partial_dbus),
        );
        assert_eq!(outcome2, SystemConfigureOutcome::ExitSingleInstance(0));
        assert_eq!(partial_dbus.calls.len(), 1);
        assert_eq!(partial_dbus.calls[0].mrl, "file:///tmp/good.mp4");
        assert!(vlc2.logs().iter().any(|l| {
            l.level == SystemLogLevel::Error && l.message.contains("D-Bus error")
        }));
    }
}
