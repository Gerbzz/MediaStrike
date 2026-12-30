//! Pure-Rust port of `videolan/vlc` `modules/control/dbus/dbus_root.c`
//! (MPRIS v2.2 Root object — `org.mpris.MediaPlayer2`).
//!
//! Upstream provenance:
//! - File: `modules/control/dbus/dbus_root.c` (with identifiers from `dbus_root.h` / `dbus_common.h`)
//! - Copyright © 2006-2008 Rafaël Carré, 2007-2011 Mirsal Ennaime,
//!   2009-2011 The VideoLAN team, 2013 Alex Merry
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC headers)

use std::collections::BTreeSet;
use std::fmt;

use crate::prelude::*;

/// MPRIS v2.2 Root D-Bus interface name (`DBUS_MPRIS_ROOT_INTERFACE`).
pub const DBUS_MPRIS_ROOT_INTERFACE: &str = "org.mpris.MediaPlayer2";

/// MPRIS v2.2 D-Bus object path (`DBUS_MPRIS_OBJECT_PATH`).
pub const DBUS_MPRIS_OBJECT_PATH: &str = "/org/mpris/MediaPlayer2";

/// Standard D-Bus Properties interface name (`DBUS_INTERFACE_PROPERTIES`).
pub const DBUS_INTERFACE_PROPERTIES: &str = "org.freedesktop.DBus.Properties";

/// Default MPRIS `Identity` string (`_("VLC media player")`).
pub const DEFAULT_IDENTITY: &str = "VLC media player";

/// Default MPRIS `DesktopEntry` string (`PACKAGE`).
pub const DEFAULT_DESKTOP_ENTRY: &str = "vlc";

/// Supported URI schemes exposed via `org.mpris.MediaPlayer2.SupportedUriSchemes`
/// (`ppsz_supported_uri_schemes` in `dbus_root.c`).
pub const SUPPORTED_URI_SCHEMES: [&str; 19] = [
    "file", "http", "https", "rtsp", "ftp", "mtp", "smb", "mms", "mmsu", "mmst", "mmsh", "unsv",
    "itpc", "icyx", "rtmp", "rtp", "dccp", "dvd", "vcd",
];

/// Supported MIME types exposed via `org.mpris.MediaPlayer2.SupportedMimeTypes`
/// (`ppsz_supported_mime_types` in `dbus_root.c`).
pub const SUPPORTED_MIME_TYPES: [&str; 29] = [
    "audio/mpeg",
    "audio/x-mpeg",
    "video/mpeg",
    "video/x-mpeg",
    "video/mpeg-system",
    "video/x-mpeg-system",
    "video/mp4",
    "audio/mp4",
    "video/x-msvideo",
    "video/quicktime",
    "application/ogg",
    "application/x-ogg",
    "video/x-ms-asf",
    "video/x-ms-asf-plugin",
    "application/x-mplayer2",
    "video/x-ms-wmv",
    "video/x-google-vlc-plugin",
    "audio/wav",
    "audio/x-wav",
    "audio/3gpp",
    "video/3gpp",
    "audio/3gpp2",
    "video/3gpp2",
    "video/divx",
    "video/flv",
    "video/x-flv",
    "video/x-matroska",
    "audio/x-matroska",
    "application/xspf+xml",
];

/// D-Bus message dispatch result (`DBusHandlerResult`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DBusHandlerResult {
    Handled,
    NotYetHandled,
    NeedMemory,
}

/// D-Bus typed value subset used by MPRIS Root properties and signals.
#[derive(Debug, Clone, PartialEq)]
pub enum DBusValue {
    Boolean(bool),
    String(String),
    StringArray(Vec<String>),
    Variant(Box<DBusValue>),
    Dict(Vec<(String, DBusValue)>),
}

impl DBusValue {
    /// Returns the D-Bus type signature for this value.
    pub fn signature(&self) -> &'static str {
        match self {
            Self::Boolean(_) => "b",
            Self::String(_) => "s",
            Self::StringArray(_) => "as",
            Self::Variant(_) => "v",
            Self::Dict(_) => "a{sv}",
        }
    }

    /// Unwraps a `Variant` layer if present, otherwise returns `self`.
    pub fn unbox_variant(&self) -> &Self {
        match self {
            Self::Variant(inner) => inner.as_ref(),
            other => other,
        }
    }

    /// Converts a scalar `DBusValue` into `VlcValue` when representable.
    pub fn to_vlc_value(&self) -> VlcResult<VlcValue> {
        match self.unbox_variant() {
            Self::Boolean(b) => Ok(VlcValue::Bool(*b)),
            Self::String(s) => Ok(VlcValue::String(s.clone())),
            _ => Err(VlcError::BadVar),
        }
    }
}

/// D-Bus message envelope (method call, method return, or signal).
#[derive(Debug, Clone, PartialEq)]
pub struct DBusMessage {
    pub kind: DBusMessageKind,
    pub path: String,
    pub interface: String,
    pub member: String,
    pub args: Vec<DBusValue>,
}

/// Kind of `DBusMessage`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DBusMessageKind {
    MethodCall,
    MethodReturn,
    Signal,
}

impl DBusMessage {
    /// Constructs a method-call message targeting `DBUS_MPRIS_OBJECT_PATH`.
    pub fn new_method_call(
        interface: impl Into<String>,
        member: impl Into<String>,
        args: Vec<DBusValue>,
    ) -> Self {
        Self {
            kind: DBusMessageKind::MethodCall,
            path: DBUS_MPRIS_OBJECT_PATH.to_owned(),
            interface: interface.into(),
            member: member.into(),
            args,
        }
    }

    /// Constructs a method-return message (`dbus_message_new_method_return`).
    pub fn new_method_return(from: &Self, args: Vec<DBusValue>) -> Self {
        Self {
            kind: DBusMessageKind::MethodReturn,
            path: from.path.clone(),
            interface: from.interface.clone(),
            member: from.member.clone(),
            args,
        }
    }

    /// Constructs a signal message (`dbus_message_new_signal`).
    pub fn new_signal(
        path: impl Into<String>,
        interface: impl Into<String>,
        signal: impl Into<String>,
        args: Vec<DBusValue>,
    ) -> Self {
        Self {
            kind: DBusMessageKind::Signal,
            path: path.into(),
            interface: interface.into(),
            member: signal.into(),
            args,
        }
    }

    /// Checks whether this message matches `(interface, method)` (`dbus_message_is_method_call`).
    pub fn is_method_call(&self, interface: &str, method: &str) -> bool {
        self.kind == DBusMessageKind::MethodCall
            && self.interface == interface
            && self.member == method
    }

    fn arg_str(&self, index: usize) -> Option<&str> {
        match self.args.get(index) {
            Some(DBusValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }
}

/// Pure-Rust stand-in for `DBusConnection` capturing sent replies and emitted signals.
#[derive(Debug, Default, Clone)]
pub struct DBusConnection {
    pub sent_messages: Vec<DBusMessage>,
    pub flushed_count: usize,
    pub simulate_oom: bool,
}

impl DBusConnection {
    pub fn new() -> Self {
        Self::default()
    }

    /// Queues a message (`dbus_connection_send`) and flushes (`dbus_connection_flush`).
    pub fn send_and_flush(&mut self, msg: DBusMessage) -> bool {
        if self.simulate_oom {
            return false;
        }
        self.sent_messages.push(msg);
        self.flushed_count += 1;
        true
    }

    /// Returns the most recently sent message, if any.
    pub fn last_sent(&self) -> Option<&DBusMessage> {
        self.sent_messages.last()
    }
}

/// Pure-Rust stand-in for `vlc_dictionary_t` tracking changed property names.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct VlcDictionary {
    keys: BTreeSet<String>,
}

impl VlcDictionary {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, key: impl Into<String>) {
        self.keys.insert(key.into());
    }

    /// Mirrors `vlc_dictionary_has_key`.
    pub fn has_key(&self, key: &str) -> bool {
        self.keys.contains(key)
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }
}

/// Strongly typed MPRIS v2.2 Root property identifier.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RootProperty {
    Identity,
    CanSetFullscreen,
    Fullscreen,
    CanQuit,
    CanRaise,
    HasTrackList,
    DesktopEntry,
    SupportedMimeTypes,
    SupportedUriSchemes,
}

impl RootProperty {
    /// Parses a property name string into a `RootProperty`.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "Identity" => Some(Self::Identity),
            "CanSetFullscreen" => Some(Self::CanSetFullscreen),
            "Fullscreen" => Some(Self::Fullscreen),
            "CanQuit" => Some(Self::CanQuit),
            "CanRaise" => Some(Self::CanRaise),
            "HasTrackList" => Some(Self::HasTrackList),
            "DesktopEntry" => Some(Self::DesktopEntry),
            "SupportedMimeTypes" => Some(Self::SupportedMimeTypes),
            "SupportedUriSchemes" => Some(Self::SupportedUriSchemes),
            _ => None,
        }
    }

    /// Returns the canonical MPRIS property name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Identity => "Identity",
            Self::CanSetFullscreen => "CanSetFullscreen",
            Self::Fullscreen => "Fullscreen",
            Self::CanQuit => "CanQuit",
            Self::CanRaise => "CanRaise",
            Self::HasTrackList => "HasTrackList",
            Self::DesktopEntry => "DesktopEntry",
            Self::SupportedMimeTypes => "SupportedMimeTypes",
            Self::SupportedUriSchemes => "SupportedUriSchemes",
        }
    }

    /// Returns the D-Bus type signature for the property.
    pub const fn signature(self) -> &'static str {
        match self {
            Self::Identity | Self::DesktopEntry => "s",
            Self::CanSetFullscreen
            | Self::Fullscreen
            | Self::CanQuit
            | Self::CanRaise
            | Self::HasTrackList => "b",
            Self::SupportedMimeTypes | Self::SupportedUriSchemes => "as",
        }
    }
}

impl fmt::Display for RootProperty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Property order used by `GetAllProperties` in `dbus_root.c`.
const ALL_ROOT_PROPERTIES: [RootProperty; 9] = [
    RootProperty::Identity,
    RootProperty::DesktopEntry,
    RootProperty::SupportedMimeTypes,
    RootProperty::SupportedUriSchemes,
    RootProperty::HasTrackList,
    RootProperty::CanQuit,
    RootProperty::CanSetFullscreen,
    RootProperty::Fullscreen,
    RootProperty::CanRaise,
];

/// State of the VLC D-Bus control interface (`intf_thread_t` / `intf_sys_t` + player state).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootInterface {
    pub identity: String,
    pub desktop_entry: String,
    pub fullscreen: bool,
    pub dead: bool,
    pub quit_requested: bool,
    pub raise_count: u64,
    pub last_triggered_callback: Option<String>,
    pub last_error: Option<String>,
}

impl Default for RootInterface {
    fn default() -> Self {
        Self {
            identity: DEFAULT_IDENTITY.to_owned(),
            desktop_entry: DEFAULT_DESKTOP_ENTRY.to_owned(),
            fullscreen: false,
            dead: false,
            quit_requested: false,
            raise_count: 0,
            last_triggered_callback: None,
            last_error: None,
        }
    }
}

impl RootInterface {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `vlc_player_vout_IsFullscreen`.
    pub fn is_fullscreen(&self) -> bool {
        self.fullscreen
    }

    /// Mirrors `vlc_player_vout_SetFullscreen`.
    pub fn set_fullscreen(&mut self, fullscreen: bool) {
        self.fullscreen = fullscreen;
    }

    /// Mirrors `libvlc_Quit`.
    pub fn quit(&mut self) {
        self.quit_requested = true;
    }

    /// Mirrors `var_TriggerCallback(..., "intf-show")`.
    pub fn raise(&mut self) {
        self.raise_count = self.raise_count.saturating_add(1);
        self.last_triggered_callback = Some("intf-show".to_owned());
    }
}

/// Marshals the `Identity` property (`MarshalIdentity`).
pub fn marshal_identity(intf: &RootInterface) -> VlcResult<DBusValue> {
    Ok(DBusValue::String(intf.identity.clone()))
}

/// Marshals the `CanSetFullscreen` property (`MarshalCanSetFullscreen`).
pub fn marshal_can_set_fullscreen(_intf: &RootInterface) -> VlcResult<DBusValue> {
    Ok(DBusValue::Boolean(true))
}

/// Marshals the `Fullscreen` property (`MarshalFullscreen`).
pub fn marshal_fullscreen(intf: &RootInterface) -> VlcResult<DBusValue> {
    Ok(DBusValue::Boolean(intf.is_fullscreen()))
}

/// Marshals the `CanQuit` property (`MarshalCanQuit`).
pub fn marshal_can_quit(_intf: &RootInterface) -> VlcResult<DBusValue> {
    Ok(DBusValue::Boolean(true))
}

/// Marshals the `CanRaise` property (`MarshalCanRaise`).
pub fn marshal_can_raise(_intf: &RootInterface) -> VlcResult<DBusValue> {
    Ok(DBusValue::Boolean(true))
}

/// Marshals the `HasTrackList` property (`MarshalHasTrackList`).
pub fn marshal_has_track_list(_intf: &RootInterface) -> VlcResult<DBusValue> {
    Ok(DBusValue::Boolean(true))
}

/// Marshals the `DesktopEntry` property (`MarshalDesktopEntry`).
pub fn marshal_desktop_entry(intf: &RootInterface) -> VlcResult<DBusValue> {
    Ok(DBusValue::String(intf.desktop_entry.clone()))
}

/// Marshals the `SupportedMimeTypes` property (`MarshalSupportedMimeTypes`).
pub fn marshal_supported_mime_types(_intf: &RootInterface) -> VlcResult<DBusValue> {
    Ok(DBusValue::StringArray(
        SUPPORTED_MIME_TYPES.iter().map(|&s| s.to_owned()).collect(),
    ))
}

/// Marshals the `SupportedUriSchemes` property (`MarshalSupportedUriSchemes`).
pub fn marshal_supported_uri_schemes(_intf: &RootInterface) -> VlcResult<DBusValue> {
    Ok(DBusValue::StringArray(
        SUPPORTED_URI_SCHEMES.iter().map(|&s| s.to_owned()).collect(),
    ))
}

/// Marshals any `RootProperty` via its dedicated marshaller.
pub fn marshal_property(intf: &RootInterface, prop: RootProperty) -> VlcResult<DBusValue> {
    match prop {
        RootProperty::Identity => marshal_identity(intf),
        RootProperty::CanSetFullscreen => marshal_can_set_fullscreen(intf),
        RootProperty::Fullscreen => marshal_fullscreen(intf),
        RootProperty::CanQuit => marshal_can_quit(intf),
        RootProperty::CanRaise => marshal_can_raise(intf),
        RootProperty::HasTrackList => marshal_has_track_list(intf),
        RootProperty::DesktopEntry => marshal_desktop_entry(intf),
        RootProperty::SupportedMimeTypes => marshal_supported_mime_types(intf),
        RootProperty::SupportedUriSchemes => marshal_supported_uri_schemes(intf),
    }
}

/// Demarshals a boolean `org.freedesktop.DBus.Properties.Set` value argument
/// (`DemarshalSetPropertyValue`).
///
/// Accepts the 3rd argument (`args[2]`) either boxed as `DBusValue::Variant(Boolean(b))`
/// or directly as `DBusValue::Boolean(b)`.
pub fn demarshal_set_bool_property(from: &DBusMessage) -> VlcResult<bool> {
    let val = from
        .args
        .get(2)
        .ok_or_else(|| VlcError::InvalidArg("missing property value argument".to_owned()))?;
    match val.unbox_variant() {
        DBusValue::Boolean(b) => Ok(*b),
        other => Err(VlcError::InvalidArg(format!(
            "expected boolean property value, got signature '{}'",
            other.signature()
        ))),
    }
}

fn send_reply(
    conn: &mut DBusConnection,
    from: &DBusMessage,
    args: Vec<DBusValue>,
) -> DBusHandlerResult {
    let reply = DBusMessage::new_method_return(from, args);
    if !conn.send_and_flush(reply) {
        return DBusHandlerResult::NeedMemory;
    }
    DBusHandlerResult::Handled
}

/// Handles `org.mpris.MediaPlayer2.Fullscreen` property assignment (`FullscreenSet`).
pub fn fullscreen_set(
    conn: &mut DBusConnection,
    from: &DBusMessage,
    intf: &mut RootInterface,
) -> DBusHandlerResult {
    let Ok(fullscreen) = demarshal_set_bool_property(from) else {
        return DBusHandlerResult::NotYetHandled;
    };
    intf.set_fullscreen(fullscreen);
    send_reply(conn, from, Vec::new())
}

/// Handles `org.mpris.MediaPlayer2.Quit` (`Quit`).
pub fn quit(
    conn: &mut DBusConnection,
    from: &DBusMessage,
    intf: &mut RootInterface,
) -> DBusHandlerResult {
    intf.quit();
    send_reply(conn, from, Vec::new())
}

/// Handles `org.mpris.MediaPlayer2.Raise` (`Raise`).
pub fn raise(
    conn: &mut DBusConnection,
    from: &DBusMessage,
    intf: &mut RootInterface,
) -> DBusHandlerResult {
    intf.raise();
    send_reply(conn, from, Vec::new())
}

/// Handles `org.freedesktop.DBus.Properties.Get` (`GetProperty`).
pub fn get_property(
    conn: &mut DBusConnection,
    from: &DBusMessage,
    intf: &mut RootInterface,
) -> DBusHandlerResult {
    let (Some(interface_name), Some(property_name)) = (from.arg_str(0), from.arg_str(1)) else {
        intf.last_error = Some("D-Bus message reading: expected (s, s) arguments".to_owned());
        return DBusHandlerResult::NotYetHandled;
    };

    if interface_name != DBUS_MPRIS_ROOT_INTERFACE {
        return DBusHandlerResult::NotYetHandled;
    }

    let Some(prop) = RootProperty::from_name(property_name) else {
        return DBusHandlerResult::NotYetHandled;
    };

    let Ok(val) = marshal_property(intf, prop) else {
        return DBusHandlerResult::NeedMemory;
    };

    debug_assert_eq!(val.signature(), prop.signature());
    send_reply(conn, from, vec![DBusValue::Variant(Box::new(val))])
}

/// Handles `org.freedesktop.DBus.Properties.Set` (`SetProperty`).
pub fn set_property(
    conn: &mut DBusConnection,
    from: &DBusMessage,
    intf: &mut RootInterface,
) -> DBusHandlerResult {
    let (Some(interface_name), Some(property_name)) = (from.arg_str(0), from.arg_str(1)) else {
        intf.last_error = Some("D-Bus message reading: expected (s, s, v) arguments".to_owned());
        return DBusHandlerResult::NotYetHandled;
    };

    // Match upstream C (`SetProperty` extracts interface & property names, then dispatches
    // writable properties; reject non-root interface if specified).
    if interface_name != DBUS_MPRIS_ROOT_INTERFACE {
        return DBusHandlerResult::NotYetHandled;
    }

    match RootProperty::from_name(property_name) {
        Some(RootProperty::Fullscreen) => fullscreen_set(conn, from, intf),
        _ => DBusHandlerResult::NotYetHandled,
    }
}

/// Handles `org.freedesktop.DBus.Properties.GetAll` (`GetAllProperties`).
pub fn get_all_properties(
    conn: &mut DBusConnection,
    from: &DBusMessage,
    intf: &mut RootInterface,
) -> DBusHandlerResult {
    let Some(interface_name) = from.arg_str(0) else {
        intf.last_error = Some("D-Bus message reading: expected (s) argument".to_owned());
        return DBusHandlerResult::NotYetHandled;
    };

    if interface_name != DBUS_MPRIS_ROOT_INTERFACE {
        return DBusHandlerResult::NotYetHandled;
    }

    let mut entries = Vec::with_capacity(ALL_ROOT_PROPERTIES.len());
    for prop in ALL_ROOT_PROPERTIES {
        let Ok(val) = marshal_property(intf, prop) else {
            return DBusHandlerResult::NeedMemory;
        };
        debug_assert_eq!(val.signature(), prop.signature());
        entries.push((prop.name().to_owned(), DBusValue::Variant(Box::new(val))));
    }

    send_reply(conn, from, vec![DBusValue::Dict(entries)])
}

/// Main D-Bus message dispatcher for `/org/mpris/MediaPlayer2` (`handle_root`).
pub fn handle_root(
    conn: &mut DBusConnection,
    from: &DBusMessage,
    intf: &mut RootInterface,
) -> DBusHandlerResult {
    if from.is_method_call(DBUS_INTERFACE_PROPERTIES, "Get") {
        get_property(conn, from, intf)
    } else if from.is_method_call(DBUS_INTERFACE_PROPERTIES, "Set") {
        set_property(conn, from, intf)
    } else if from.is_method_call(DBUS_INTERFACE_PROPERTIES, "GetAll") {
        get_all_properties(conn, from, intf)
    } else if from.is_method_call(DBUS_MPRIS_ROOT_INTERFACE, "Quit") {
        quit(conn, from, intf)
    } else if from.is_method_call(DBUS_MPRIS_ROOT_INTERFACE, "Raise") {
        raise(conn, from, intf)
    } else {
        DBusHandlerResult::NotYetHandled
    }
}

/// Synthesizes and sends `org.freedesktop.DBus.Properties.PropertiesChanged`
/// (`PropertiesChangedSignal`).
fn properties_changed_signal(
    conn: &mut DBusConnection,
    intf: &RootInterface,
    changed_properties: &VlcDictionary,
) -> DBusHandlerResult {
    let mut changed = Vec::new();
    if changed_properties.has_key("Fullscreen") {
        let Ok(val) = marshal_fullscreen(intf) else {
            return DBusHandlerResult::NeedMemory;
        };
        changed.push((
            RootProperty::Fullscreen.name().to_owned(),
            DBusValue::Variant(Box::new(val)),
        ));
    }

    let invalidated = Vec::new();
    let signal = DBusMessage::new_signal(
        DBUS_MPRIS_OBJECT_PATH,
        DBUS_INTERFACE_PROPERTIES,
        "PropertiesChanged",
        vec![
            DBusValue::String(DBUS_MPRIS_ROOT_INTERFACE.to_owned()),
            DBusValue::Dict(changed),
            DBusValue::StringArray(invalidated),
        ],
    );

    if !conn.send_and_flush(signal) {
        return DBusHandlerResult::NeedMemory;
    }
    DBusHandlerResult::Handled
}

/// Emits `PropertiesChanged` for the MPRIS Root interface when the interface is alive
/// (`RootPropertiesChangedEmit`).
pub fn root_properties_changed_emit(
    conn: &mut DBusConnection,
    intf: &RootInterface,
    changed_properties: &VlcDictionary,
) -> VlcResult<()> {
    if intf.dead {
        return Ok(());
    }

    match properties_changed_signal(conn, intf, changed_properties) {
        DBusHandlerResult::Handled | DBusHandlerResult::NotYetHandled => Ok(()),
        DBusHandlerResult::NeedMemory => Err(VlcError::NoMem),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_all_properties_returns_expected_mpris_root_metadata() {
        let mut conn = DBusConnection::new();
        let mut intf = RootInterface::new();
        let msg = DBusMessage::new_method_call(
            DBUS_INTERFACE_PROPERTIES,
            "GetAll",
            vec![DBusValue::String(DBUS_MPRIS_ROOT_INTERFACE.to_owned())],
        );

        let res = handle_root(&mut conn, &msg, &mut intf);
        assert_eq!(res, DBusHandlerResult::Handled);
        assert_eq!(conn.sent_messages.len(), 1);

        let reply = conn.last_sent().unwrap();
        assert_eq!(reply.kind, DBusMessageKind::MethodReturn);
        let Some(DBusValue::Dict(entries)) = reply.args.first() else {
            panic!("expected Dict reply");
        };
        assert_eq!(entries.len(), 9);
        assert_eq!(entries[0].0, "Identity");
        assert_eq!(
            entries[0].1.unbox_variant(),
            &DBusValue::String(DEFAULT_IDENTITY.to_owned())
        );
        assert_eq!(entries[1].0, "DesktopEntry");
        assert_eq!(
            entries[1].1.unbox_variant(),
            &DBusValue::String(DEFAULT_DESKTOP_ENTRY.to_owned())
        );
        assert_eq!(entries[2].0, "SupportedMimeTypes");
        assert_eq!(
            entries[2].1.unbox_variant(),
            &DBusValue::StringArray(
                SUPPORTED_MIME_TYPES.iter().map(|&s| s.to_owned()).collect()
            )
        );
        assert_eq!(entries[3].0, "SupportedUriSchemes");
        assert_eq!(
            entries[3].1.unbox_variant(),
            &DBusValue::StringArray(
                SUPPORTED_URI_SCHEMES.iter().map(|&s| s.to_owned()).collect()
            )
        );
        assert_eq!(entries[7].0, "Fullscreen");
        assert_eq!(entries[7].1.unbox_variant(), &DBusValue::Boolean(false));
    }

    #[test]
    fn set_and_get_fullscreen_property_roundtrip() {
        let mut conn = DBusConnection::new();
        let mut intf = RootInterface::new();

        let set_msg = DBusMessage::new_method_call(
            DBUS_INTERFACE_PROPERTIES,
            "Set",
            vec![
                DBusValue::String(DBUS_MPRIS_ROOT_INTERFACE.to_owned()),
                DBusValue::String("Fullscreen".to_owned()),
                DBusValue::Variant(Box::new(DBusValue::Boolean(true))),
            ],
        );
        assert_eq!(
            handle_root(&mut conn, &set_msg, &mut intf),
            DBusHandlerResult::Handled
        );
        assert!(intf.is_fullscreen());

        let get_msg = DBusMessage::new_method_call(
            DBUS_INTERFACE_PROPERTIES,
            "Get",
            vec![
                DBusValue::String(DBUS_MPRIS_ROOT_INTERFACE.to_owned()),
                DBusValue::String("Fullscreen".to_owned()),
            ],
        );
        assert_eq!(
            handle_root(&mut conn, &get_msg, &mut intf),
            DBusHandlerResult::Handled
        );
        let reply = conn.last_sent().unwrap();
        assert_eq!(
            reply.args,
            vec![DBusValue::Variant(Box::new(DBusValue::Boolean(true)))]
        );
    }

    #[test]
    fn quit_raise_and_unknown_methods_dispatch_correctly() {
        let mut conn = DBusConnection::new();
        let mut intf = RootInterface::new();

        let raise_msg = DBusMessage::new_method_call(DBUS_MPRIS_ROOT_INTERFACE, "Raise", vec![]);
        assert_eq!(
            handle_root(&mut conn, &raise_msg, &mut intf),
            DBusHandlerResult::Handled
        );
        assert_eq!(intf.raise_count, 1);
        assert_eq!(intf.last_triggered_callback.as_deref(), Some("intf-show"));

        let quit_msg = DBusMessage::new_method_call(DBUS_MPRIS_ROOT_INTERFACE, "Quit", vec![]);
        assert_eq!(
            handle_root(&mut conn, &quit_msg, &mut intf),
            DBusHandlerResult::Handled
        );
        assert!(intf.quit_requested);

        let unknown_msg =
            DBusMessage::new_method_call(DBUS_MPRIS_ROOT_INTERFACE, "DoesNotExist", vec![]);
        assert_eq!(
            handle_root(&mut conn, &unknown_msg, &mut intf),
            DBusHandlerResult::NotYetHandled
        );
    }

    #[test]
    fn properties_changed_emit_respects_dead_flag_and_emits_fullscreen() {
        let mut conn = DBusConnection::new();
        let mut intf = RootInterface::new();
        intf.set_fullscreen(true);

        let mut changed = VlcDictionary::new();
        changed.insert("Fullscreen");

        intf.dead = true;
        assert_eq!(
            root_properties_changed_emit(&mut conn, &intf, &changed),
            Ok(())
        );
        assert!(conn.sent_messages.is_empty());

        intf.dead = false;
        assert_eq!(
            root_properties_changed_emit(&mut conn, &intf, &changed),
            Ok(())
        );
        assert_eq!(conn.sent_messages.len(), 1);

        let sig = conn.last_sent().unwrap();
        assert_eq!(sig.kind, DBusMessageKind::Signal);
        assert_eq!(sig.path, DBUS_MPRIS_OBJECT_PATH);
        assert_eq!(sig.interface, DBUS_INTERFACE_PROPERTIES);
        assert_eq!(sig.member, "PropertiesChanged");
        assert_eq!(
            sig.args,
            vec![
                DBusValue::String(DBUS_MPRIS_ROOT_INTERFACE.to_owned()),
                DBusValue::Dict(vec![(
                    "Fullscreen".to_owned(),
                    DBusValue::Variant(Box::new(DBusValue::Boolean(true))),
                )]),
                DBusValue::StringArray(Vec::new()),
            ]
        );
    }
}
