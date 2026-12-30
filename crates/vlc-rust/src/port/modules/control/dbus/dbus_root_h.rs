//! Pure-Rust port of `videolan/vlc` header `modules/control/dbus/dbus_root.h`
//! (D-Bus control module MPRIS v2.2 — Root object interface).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/control/dbus/dbus_root.h`
//! - Copyright (C) 2006-2008 Rafaël Carré
//! - Copyright (C) 2007-2010 Mirsal Ennaime
//! - Copyright (C) 2009-2010 The VideoLAN team
//! - Authors: Mirsal Ennaime, Rafaël Carré
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   compatible with GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use std::collections::BTreeMap;
use std::fmt;

use crate::prelude::*;

/// D-Bus interface name for the MPRIS v2.2 Root object (`DBUS_MPRIS_ROOT_INTERFACE`).
pub const DBUS_MPRIS_ROOT_INTERFACE: &str = "org.mpris.MediaPlayer2";

/// D-Bus object path for the MPRIS v2.2 Root object (`DBUS_MPRIS_OBJECT_PATH`).
pub const DBUS_MPRIS_OBJECT_PATH: &str = "/org/mpris/MediaPlayer2";

/// Standard D-Bus Properties interface name (`DBUS_INTERFACE_PROPERTIES`).
pub const DBUS_INTERFACE_PROPERTIES: &str = "org.freedesktop.DBus.Properties";

/// Standard VLC numeric success status (`VLC_SUCCESS`).
pub const VLC_SUCCESS: i32 = 0;

/// Standard VLC numeric generic failure status (`VLC_EGENERIC`).
pub const VLC_EGENERIC: i32 = -1;

/// Standard VLC numeric out-of-memory status (`VLC_ENOMEM`).
pub const VLC_ENOMEM: i32 = -12;

/// Default identity string advertised by VLC on `org.mpris.MediaPlayer2.Identity`.
pub const DEFAULT_MPRIS_IDENTITY: &str = "VLC media player";

/// Default desktop entry name advertised by VLC on `org.mpris.MediaPlayer2.DesktopEntry`.
pub const DEFAULT_MPRIS_DESKTOP_ENTRY: &str = "vlc";

/// Default URI schemes supported by the MPRIS Root interface in VLC.
pub const DEFAULT_SUPPORTED_URI_SCHEMES: &[&str] = &[
    "file", "http", "https", "rtsp", "ftp", "mtp", "smb", "mms", "mmsu", "mmst", "mmsh", "unsv",
    "itpc", "icyx", "rtmp", "rtp", "dccp", "dvd", "vcd",
];

/// Default MIME types supported by the MPRIS Root interface in VLC.
pub const DEFAULT_SUPPORTED_MIME_TYPES: &[&str] = &[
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

/// Handler dispatch result mirroring libdbus `DBusHandlerResult`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DBusHandlerResult {
    /// Message was handled and any reply has been queued.
    Handled = 0,
    /// Message did not match this handler or could not be processed by it.
    #[default]
    NotYetHandled = 1,
    /// Handler ran out of memory while constructing a reply or signal.
    NeedMemory = 2,
}

impl TryFrom<i32> for DBusHandlerResult {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Handled),
            1 => Ok(Self::NotYetHandled),
            2 => Ok(Self::NeedMemory),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown DBusHandlerResult value: {value}"
            ))),
        }
    }
}

/// D-Bus message category for incoming calls, replies, and emitted signals.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DBusMessageKind {
    #[default]
    MethodCall,
    MethodReturn,
    Signal,
    Error,
}

/// Typed D-Bus wire value used by MPRIS v2.2 Root properties and signals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DBusValue {
    String(String),
    Bool(bool),
    StringArray(Vec<String>),
    Variant(Box<DBusValue>),
    Dict(BTreeMap<String, DBusValue>),
}

impl DBusValue {
    /// Returns the D-Bus type signature corresponding to this value.
    pub fn signature(&self) -> &'static str {
        match self {
            Self::String(_) => "s",
            Self::Bool(_) => "b",
            Self::StringArray(_) => "as",
            Self::Variant(_) => "v",
            Self::Dict(_) => "a{sv}",
        }
    }

    /// Unwraps a [`DBusValue::Bool`], looking through a single [`DBusValue::Variant`] wrapper.
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(v) => Some(*v),
            Self::Variant(inner) => inner.as_bool(),
            _ => None,
        }
    }

    /// Unwraps a [`DBusValue::String`], looking through a single [`DBusValue::Variant`] wrapper.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            Self::Variant(inner) => inner.as_str(),
            _ => None,
        }
    }

    /// Unwraps a [`DBusValue::StringArray`], looking through a [`DBusValue::Variant`] wrapper.
    pub fn as_string_array(&self) -> Option<&[String]> {
        match self {
            Self::StringArray(items) => Some(items.as_slice()),
            Self::Variant(inner) => inner.as_string_array(),
            _ => None,
        }
    }

    /// Unwraps a [`DBusValue::Dict`].
    pub fn as_dict(&self) -> Option<&BTreeMap<String, DBusValue>> {
        match self {
            Self::Dict(map) => Some(map),
            Self::Variant(inner) => inner.as_dict(),
            _ => None,
        }
    }
}

/// Pure-Rust representation of `DBusMessage` for MPRIS Root dispatch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DBusMessage {
    pub kind: DBusMessageKind,
    pub path: String,
    pub interface: String,
    pub member: String,
    pub serial: u32,
    pub reply_serial: Option<u32>,
    pub args: Vec<DBusValue>,
}

impl DBusMessage {
    /// Creates an incoming D-Bus method call message.
    pub fn new_method_call(
        path: impl Into<String>,
        interface: impl Into<String>,
        member: impl Into<String>,
        args: Vec<DBusValue>,
    ) -> Self {
        Self {
            kind: DBusMessageKind::MethodCall,
            path: path.into(),
            interface: interface.into(),
            member: member.into(),
            serial: 1,
            reply_serial: None,
            args,
        }
    }

    /// Creates a `MethodReturn` reply paired to `request`.
    pub fn new_method_return(request: &Self, args: Vec<DBusValue>) -> Self {
        Self {
            kind: DBusMessageKind::MethodReturn,
            path: request.path.clone(),
            interface: request.interface.clone(),
            member: request.member.clone(),
            serial: request.serial.saturating_add(1),
            reply_serial: Some(request.serial),
            args,
        }
    }

    /// Creates an outgoing D-Bus signal message (`dbus_message_new_signal`).
    pub fn new_signal(
        path: impl Into<String>,
        interface: impl Into<String>,
        member: impl Into<String>,
        args: Vec<DBusValue>,
    ) -> Self {
        Self {
            kind: DBusMessageKind::Signal,
            path: path.into(),
            interface: interface.into(),
            member: member.into(),
            serial: 0,
            reply_serial: None,
            args,
        }
    }

    /// Matches `dbus_message_is_method_call(msg, interface, method)`.
    pub fn is_method_call(&self, interface: &str, method: &str) -> bool {
        self.kind == DBusMessageKind::MethodCall
            && self.interface == interface
            && self.member == method
    }
}

/// Pure-Rust representation of `DBusConnection` collecting sent replies and signals.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DBusConnection {
    pub outbound: Vec<DBusMessage>,
    pub flush_count: u64,
    pub simulate_oom: bool,
}

impl DBusConnection {
    /// Creates an empty D-Bus connection buffer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Queues an outbound D-Bus message (`dbus_connection_send`).
    pub fn send(&mut self, msg: DBusMessage) -> bool {
        if self.simulate_oom {
            return false;
        }
        self.outbound.push(msg);
        true
    }

    /// Flushes queued outbound messages (`dbus_connection_flush`).
    pub fn flush(&mut self) {
        self.flush_count = self.flush_count.saturating_add(1);
    }

    /// Pops all queued outbound messages in FIFO order.
    pub fn drain_outbound(&mut self) -> Vec<DBusMessage> {
        std::mem::take(&mut self.outbound)
    }
}

/// Pure-Rust replacement for `vlc_dictionary_t` used to pass changed property keys.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcDictionary {
    entries: BTreeMap<String, Option<VlcValue>>,
}

impl VlcDictionary {
    /// Creates an empty dictionary (`vlc_dictionary_init`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or updates a key with an optional [`VlcValue`] (`vlc_dictionary_insert`).
    pub fn insert(&mut self, key: impl Into<String>, value: Option<VlcValue>) {
        self.entries.insert(key.into(), value);
    }

    /// Inserts a key marker without an associated payload.
    pub fn mark(&mut self, key: impl Into<String>) {
        self.entries.insert(key.into(), None);
    }

    /// Returns `true` if `key` exists in the dictionary (`vlc_dictionary_has_key`).
    pub fn has_key(&self, key: &str) -> bool {
        self.entries.contains_key(key)
    }

    /// Removes a key from the dictionary (`vlc_dictionary_remove_value_for_key`).
    pub fn remove(&mut self, key: &str) -> Option<Option<VlcValue>> {
        self.entries.remove(key)
    }

    /// Returns the number of entries in the dictionary (`vlc_dictionary_keys_count`).
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if the dictionary is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Clears all entries (`vlc_dictionary_clear`).
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Iterates over dictionary keys in deterministic order.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }
}

/// Properties exposed by the MPRIS v2.2 Root interface (`org.mpris.MediaPlayer2`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MprisRootProperty {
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

impl MprisRootProperty {
    /// All Root properties in canonical `GetAll` order.
    pub const ALL: &'static [Self] = &[
        Self::Identity,
        Self::DesktopEntry,
        Self::SupportedMimeTypes,
        Self::SupportedUriSchemes,
        Self::HasTrackList,
        Self::CanQuit,
        Self::CanSetFullscreen,
        Self::Fullscreen,
        Self::CanRaise,
    ];

    /// Parses an MPRIS Root property name.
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

    /// Returns the exact D-Bus property name.
    pub const fn as_str(self) -> &'static str {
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

    /// Returns the D-Bus type signature for this property.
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

    /// Returns `true` if the property can be modified via `org.freedesktop.DBus.Properties.Set`.
    pub const fn is_writable(self) -> bool {
        matches!(self, Self::Fullscreen)
    }
}

impl fmt::Display for MprisRootProperty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Methods handled by [`handle_root`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MprisRootMethod {
    PropertiesGet,
    PropertiesSet,
    PropertiesGetAll,
    Quit,
    Raise,
}

impl MprisRootMethod {
    /// Classifies an incoming [`DBusMessage`] against the MPRIS Root method table.
    pub fn from_message(msg: &DBusMessage) -> Option<Self> {
        if msg.is_method_call(DBUS_INTERFACE_PROPERTIES, "Get") {
            Some(Self::PropertiesGet)
        } else if msg.is_method_call(DBUS_INTERFACE_PROPERTIES, "Set") {
            Some(Self::PropertiesSet)
        } else if msg.is_method_call(DBUS_INTERFACE_PROPERTIES, "GetAll") {
            Some(Self::PropertiesGetAll)
        } else if msg.is_method_call(DBUS_MPRIS_ROOT_INTERFACE, "Quit") {
            Some(Self::Quit)
        } else if msg.is_method_call(DBUS_MPRIS_ROOT_INTERFACE, "Raise") {
            Some(Self::Raise)
        } else {
            None
        }
    }
}

/// Behavioral contract for the MPRIS v2.2 Root object (`intf_thread_t` / `p_this`).
pub trait MprisRootHandler {
    fn identity(&self) -> &str;
    fn desktop_entry(&self) -> &str;
    fn can_set_fullscreen(&self) -> bool;
    fn fullscreen(&self) -> bool;
    fn set_fullscreen(&mut self, fullscreen: bool);
    fn can_quit(&self) -> bool;
    fn can_raise(&self) -> bool;
    fn has_track_list(&self) -> bool;
    fn supported_mime_types(&self) -> Vec<String>;
    fn supported_uri_schemes(&self) -> Vec<String>;
    fn quit(&mut self);
    fn raise(&mut self);

    /// Reads an MPRIS Root property as a [`DBusValue`].
    fn marshal_property(&self, prop: MprisRootProperty) -> DBusValue {
        match prop {
            MprisRootProperty::Identity => DBusValue::String(self.identity().to_owned()),
            MprisRootProperty::CanSetFullscreen => DBusValue::Bool(self.can_set_fullscreen()),
            MprisRootProperty::Fullscreen => DBusValue::Bool(self.fullscreen()),
            MprisRootProperty::CanQuit => DBusValue::Bool(self.can_quit()),
            MprisRootProperty::CanRaise => DBusValue::Bool(self.can_raise()),
            MprisRootProperty::HasTrackList => DBusValue::Bool(self.has_track_list()),
            MprisRootProperty::DesktopEntry => DBusValue::String(self.desktop_entry().to_owned()),
            MprisRootProperty::SupportedMimeTypes => {
                DBusValue::StringArray(self.supported_mime_types())
            }
            MprisRootProperty::SupportedUriSchemes => {
                DBusValue::StringArray(self.supported_uri_schemes())
            }
        }
    }
}

/// Pure-Rust representation of `intf_thread_t` + `intf_sys_t` state for the MPRIS Root object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntfThread {
    pub identity: String,
    pub desktop_entry: String,
    pub can_set_fullscreen: bool,
    pub fullscreen: bool,
    pub can_quit: bool,
    pub can_raise: bool,
    pub has_track_list: bool,
    pub supported_mime_types: Vec<String>,
    pub supported_uri_schemes: Vec<String>,
    pub quit_requested: bool,
    pub raise_count: u64,
    pub dead: bool,
    pub conn: DBusConnection,
}

impl Default for IntfThread {
    fn default() -> Self {
        Self::new()
    }
}

impl IntfThread {
    /// Creates a new MPRIS Root interface state with VLC defaults.
    pub fn new() -> Self {
        Self {
            identity: DEFAULT_MPRIS_IDENTITY.to_owned(),
            desktop_entry: DEFAULT_MPRIS_DESKTOP_ENTRY.to_owned(),
            can_set_fullscreen: true,
            fullscreen: false,
            can_quit: true,
            can_raise: true,
            has_track_list: true,
            supported_mime_types: DEFAULT_SUPPORTED_MIME_TYPES
                .iter()
                .map(|&s| s.to_owned())
                .collect(),
            supported_uri_schemes: DEFAULT_SUPPORTED_URI_SCHEMES
                .iter()
                .map(|&s| s.to_owned())
                .collect(),
            quit_requested: false,
            raise_count: 0,
            dead: false,
            conn: DBusConnection::new(),
        }
    }
}

impl MprisRootHandler for IntfThread {
    fn identity(&self) -> &str {
        &self.identity
    }

    fn desktop_entry(&self) -> &str {
        &self.desktop_entry
    }

    fn can_set_fullscreen(&self) -> bool {
        self.can_set_fullscreen
    }

    fn fullscreen(&self) -> bool {
        self.fullscreen
    }

    fn set_fullscreen(&mut self, fullscreen: bool) {
        self.fullscreen = fullscreen;
    }

    fn can_quit(&self) -> bool {
        self.can_quit
    }

    fn can_raise(&self) -> bool {
        self.can_raise
    }

    fn has_track_list(&self) -> bool {
        self.has_track_list
    }

    fn supported_mime_types(&self) -> Vec<String> {
        self.supported_mime_types.clone()
    }

    fn supported_uri_schemes(&self) -> Vec<String> {
        self.supported_uri_schemes.clone()
    }

    fn quit(&mut self) {
        self.quit_requested = true;
    }

    fn raise(&mut self) {
        self.raise_count = self.raise_count.saturating_add(1);
    }
}

fn send_reply(
    conn: &mut DBusConnection,
    from: &DBusMessage,
    args: Vec<DBusValue>,
) -> DBusHandlerResult {
    let reply = DBusMessage::new_method_return(from, args);
    if !conn.send(reply) {
        return DBusHandlerResult::NeedMemory;
    }
    conn.flush();
    DBusHandlerResult::Handled
}

fn handle_get_property(
    conn: &mut DBusConnection,
    from: &DBusMessage,
    this: &dyn MprisRootHandler,
) -> DBusHandlerResult {
    let Some(interface_name) = from.args.first().and_then(DBusValue::as_str) else {
        return DBusHandlerResult::NotYetHandled;
    };
    let Some(property_name) = from.args.get(1).and_then(DBusValue::as_str) else {
        return DBusHandlerResult::NotYetHandled;
    };

    if interface_name != DBUS_MPRIS_ROOT_INTERFACE {
        return DBusHandlerResult::NotYetHandled;
    }

    let Some(prop) = MprisRootProperty::from_name(property_name) else {
        return DBusHandlerResult::NotYetHandled;
    };

    let variant = DBusValue::Variant(Box::new(this.marshal_property(prop)));
    send_reply(conn, from, vec![variant])
}

fn handle_set_property(
    conn: &mut DBusConnection,
    from: &DBusMessage,
    this: &mut dyn MprisRootHandler,
) -> DBusHandlerResult {
    let Some(interface_name) = from.args.first().and_then(DBusValue::as_str) else {
        return DBusHandlerResult::NotYetHandled;
    };
    let Some(property_name) = from.args.get(1).and_then(DBusValue::as_str) else {
        return DBusHandlerResult::NotYetHandled;
    };

    if interface_name != DBUS_MPRIS_ROOT_INTERFACE {
        return DBusHandlerResult::NotYetHandled;
    }

    let Some(prop) = MprisRootProperty::from_name(property_name) else {
        return DBusHandlerResult::NotYetHandled;
    };

    if !prop.is_writable() {
        return DBusHandlerResult::NotYetHandled;
    }

    let Some(fullscreen) = from.args.get(2).and_then(DBusValue::as_bool) else {
        return DBusHandlerResult::NotYetHandled;
    };

    this.set_fullscreen(fullscreen);
    send_reply(conn, from, Vec::new())
}

fn handle_get_all_properties(
    conn: &mut DBusConnection,
    from: &DBusMessage,
    this: &dyn MprisRootHandler,
) -> DBusHandlerResult {
    let Some(interface_name) = from.args.first().and_then(DBusValue::as_str) else {
        return DBusHandlerResult::NotYetHandled;
    };

    if !interface_name.is_empty() && interface_name != DBUS_MPRIS_ROOT_INTERFACE {
        return DBusHandlerResult::NotYetHandled;
    }

    let mut dict = BTreeMap::new();
    for &prop in MprisRootProperty::ALL {
        dict.insert(
            prop.as_str().to_owned(),
            DBusValue::Variant(Box::new(this.marshal_property(prop))),
        );
    }

    send_reply(conn, from, vec![DBusValue::Dict(dict)])
}

/// Handles incoming D-Bus messages targeting the MPRIS v2.2 Root object (`handle_root`).
pub fn handle_root(
    conn: &mut DBusConnection,
    from: &DBusMessage,
    this: &mut dyn MprisRootHandler,
) -> DBusHandlerResult {
    match MprisRootMethod::from_message(from) {
        Some(MprisRootMethod::PropertiesGet) => handle_get_property(conn, from, this),
        Some(MprisRootMethod::PropertiesSet) => handle_set_property(conn, from, this),
        Some(MprisRootMethod::PropertiesGetAll) => handle_get_all_properties(conn, from, this),
        Some(MprisRootMethod::Quit) => {
            this.quit();
            send_reply(conn, from, Vec::new())
        }
        Some(MprisRootMethod::Raise) => {
            this.raise();
            send_reply(conn, from, Vec::new())
        }
        None => DBusHandlerResult::NotYetHandled,
    }
}

/// Emits `org.freedesktop.DBus.Properties.PropertiesChanged` for changed Root properties
/// (`RootPropertiesChangedEmit`).
pub fn root_properties_changed_emit(
    intf: &mut IntfThread,
    changed_properties: &VlcDictionary,
) -> VlcResult<i32> {
    if intf.dead {
        return Ok(VLC_SUCCESS);
    }

    let mut changed = BTreeMap::new();
    if changed_properties.has_key(MprisRootProperty::Fullscreen.as_str()) {
        changed.insert(
            MprisRootProperty::Fullscreen.as_str().to_owned(),
            DBusValue::Variant(Box::new(intf.marshal_property(MprisRootProperty::Fullscreen))),
        );
    }

    let signal = DBusMessage::new_signal(
        DBUS_MPRIS_OBJECT_PATH,
        DBUS_INTERFACE_PROPERTIES,
        "PropertiesChanged",
        vec![
            DBusValue::String(DBUS_MPRIS_ROOT_INTERFACE.to_owned()),
            DBusValue::Dict(changed),
            DBusValue::StringArray(Vec::new()),
        ],
    );

    if !intf.conn.send(signal) {
        return Err(VlcError::NoMem);
    }
    intf.conn.flush();
    Ok(VLC_SUCCESS)
}

/// C-ABI-named wrapper matching `RootPropertiesChangedEmit(intf_thread_t *, vlc_dictionary_t *)`.
#[allow(non_snake_case)]
pub fn RootPropertiesChangedEmit(
    intf: &mut IntfThread,
    changed_properties: &VlcDictionary,
) -> i32 {
    match root_properties_changed_emit(intf, changed_properties) {
        Ok(code) => code,
        Err(VlcError::NoMem) => VLC_ENOMEM,
        Err(_) => VLC_EGENERIC,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mpris_root_constants_and_property_metadata() {
        assert_eq!(DBUS_MPRIS_ROOT_INTERFACE, "org.mpris.MediaPlayer2");
        assert_eq!(DBUS_MPRIS_OBJECT_PATH, "/org/mpris/MediaPlayer2");
        assert_eq!(
            MprisRootProperty::from_name("Fullscreen"),
            Some(MprisRootProperty::Fullscreen)
        );
        assert_eq!(MprisRootProperty::Fullscreen.signature(), "b");
        assert!(MprisRootProperty::Fullscreen.is_writable());
        assert!(!MprisRootProperty::Identity.is_writable());
        assert_eq!(MprisRootProperty::SupportedMimeTypes.signature(), "as");
        assert_eq!(MprisRootProperty::from_name("NonExistent"), None);
    }

    #[test]
    fn handle_root_properties_get_set_and_get_all() {
        let mut conn = DBusConnection::new();
        let mut intf = IntfThread::new();

        let get_identity = DBusMessage::new_method_call(
            DBUS_MPRIS_OBJECT_PATH,
            DBUS_INTERFACE_PROPERTIES,
            "Get",
            vec![
                DBusValue::String(DBUS_MPRIS_ROOT_INTERFACE.to_owned()),
                DBusValue::String("Identity".to_owned()),
            ],
        );
        assert_eq!(
            handle_root(&mut conn, &get_identity, &mut intf),
            DBusHandlerResult::Handled
        );
        let reply = conn.drain_outbound().pop().expect("Get reply expected");
        assert_eq!(reply.kind, DBusMessageKind::MethodReturn);
        assert_eq!(reply.args[0].as_str(), Some(DEFAULT_MPRIS_IDENTITY));

        let set_fullscreen = DBusMessage::new_method_call(
            DBUS_MPRIS_OBJECT_PATH,
            DBUS_INTERFACE_PROPERTIES,
            "Set",
            vec![
                DBusValue::String(DBUS_MPRIS_ROOT_INTERFACE.to_owned()),
                DBusValue::String("Fullscreen".to_owned()),
                DBusValue::Variant(Box::new(DBusValue::Bool(true))),
            ],
        );
        assert_eq!(
            handle_root(&mut conn, &set_fullscreen, &mut intf),
            DBusHandlerResult::Handled
        );
        assert!(intf.fullscreen);

        let set_readonly = DBusMessage::new_method_call(
            DBUS_MPRIS_OBJECT_PATH,
            DBUS_INTERFACE_PROPERTIES,
            "Set",
            vec![
                DBusValue::String(DBUS_MPRIS_ROOT_INTERFACE.to_owned()),
                DBusValue::String("Identity".to_owned()),
                DBusValue::Variant(Box::new(DBusValue::String("Other".to_owned()))),
            ],
        );
        assert_eq!(
            handle_root(&mut conn, &set_readonly, &mut intf),
            DBusHandlerResult::NotYetHandled
        );

        conn.drain_outbound();
        let get_all = DBusMessage::new_method_call(
            DBUS_MPRIS_OBJECT_PATH,
            DBUS_INTERFACE_PROPERTIES,
            "GetAll",
            vec![DBusValue::String(DBUS_MPRIS_ROOT_INTERFACE.to_owned())],
        );
        assert_eq!(
            handle_root(&mut conn, &get_all, &mut intf),
            DBusHandlerResult::Handled
        );
        let all_reply = conn.drain_outbound().pop().expect("GetAll reply expected");
        let dict = all_reply.args[0].as_dict().expect("dict expected");
        assert_eq!(dict.len(), MprisRootProperty::ALL.len());
        assert_eq!(dict.get("Fullscreen").and_then(DBusValue::as_bool), Some(true));
    }

    #[test]
    fn handle_root_quit_raise_and_unhandled() {
        let mut conn = DBusConnection::new();
        let mut intf = IntfThread::new();

        let raise_msg = DBusMessage::new_method_call(
            DBUS_MPRIS_OBJECT_PATH,
            DBUS_MPRIS_ROOT_INTERFACE,
            "Raise",
            Vec::new(),
        );
        assert_eq!(
            handle_root(&mut conn, &raise_msg, &mut intf),
            DBusHandlerResult::Handled
        );
        assert_eq!(intf.raise_count, 1);

        let quit_msg = DBusMessage::new_method_call(
            DBUS_MPRIS_OBJECT_PATH,
            DBUS_MPRIS_ROOT_INTERFACE,
            "Quit",
            Vec::new(),
        );
        assert_eq!(
            handle_root(&mut conn, &quit_msg, &mut intf),
            DBusHandlerResult::Handled
        );
        assert!(intf.quit_requested);

        let unknown_msg = DBusMessage::new_method_call(
            DBUS_MPRIS_OBJECT_PATH,
            DBUS_MPRIS_ROOT_INTERFACE,
            "UnknownMethod",
            Vec::new(),
        );
        assert_eq!(
            handle_root(&mut conn, &unknown_msg, &mut intf),
            DBusHandlerResult::NotYetHandled
        );
    }

    #[test]
    fn root_properties_changed_emit_and_dead_guard() {
        let mut intf = IntfThread::new();
        intf.fullscreen = true;

        let mut changed = VlcDictionary::new();
        changed.mark("Fullscreen");

        assert_eq!(RootPropertiesChangedEmit(&mut intf, &changed), VLC_SUCCESS);
        let signals = intf.conn.drain_outbound();
        assert_eq!(signals.len(), 1);
        assert_eq!(signals[0].kind, DBusMessageKind::Signal);
        assert_eq!(signals[0].interface, DBUS_INTERFACE_PROPERTIES);
        assert_eq!(signals[0].member, "PropertiesChanged");
        assert_eq!(signals[0].args[0].as_str(), Some(DBUS_MPRIS_ROOT_INTERFACE));
        let dict = signals[0].args[1].as_dict().expect("changed dict expected");
        assert_eq!(dict.get("Fullscreen").and_then(DBusValue::as_bool), Some(true));
        assert_eq!(
            signals[0].args[2].as_string_array(),
            Some([].as_slice())
        );

        intf.dead = true;
        assert_eq!(RootPropertiesChangedEmit(&mut intf, &changed), VLC_SUCCESS);
        assert!(intf.conn.outbound.is_empty());
    }
}
