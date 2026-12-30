//! Pure-Rust port of `videolan/vlc` `modules/control/dbus/dbus_introspect.h`
//! (D-Bus control module MPRIS v2.2 introspection data and handler).
//!
//! Upstream provenance: `modules/control/dbus/dbus_introspect.h`
//! Copyright © 2006-2011 Rafaël Carré
//! Copyright © 2007-2011 Mirsal Ennaime
//! Copyright © 2009-2011 The VideoLAN team
//! Copyright © 2013      Alex Merry
//! Licensed under the GNU General Public License v2.0 or later
//! (GPL-2.0-or-later) / GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).

use crate::prelude::*;

/// D-Bus object path exposed by the MPRIS v2.2 control module.
pub const DBUS_MPRIS_OBJECT_PATH: &str = "/org/mpris/MediaPlayer2";

/// Standard D-Bus introspection interface name.
pub const DBUS_INTERFACE_INTROSPECTABLE: &str = "org.freedesktop.DBus.Introspectable";

/// Standard D-Bus properties interface name.
pub const DBUS_INTERFACE_PROPERTIES: &str = "org.freedesktop.DBus.Properties";

/// MPRIS v2.2 root MediaPlayer2 interface name.
pub const DBUS_INTERFACE_MPRIS_PLAYER2: &str = "org.mpris.MediaPlayer2";

/// MPRIS v2.2 Player interface name.
pub const DBUS_INTERFACE_MPRIS_PLAYER: &str = "org.mpris.MediaPlayer2.Player";

/// MPRIS v2.2 TrackList interface name.
pub const DBUS_INTERFACE_MPRIS_TRACKLIST: &str = "org.mpris.MediaPlayer2.TrackList";

/// XML data to answer `org.freedesktop.DBus.Introspectable.Introspect` requests.
///
/// Mirrors upstream `psz_introspection_xml` verbatim.
pub const PSZ_INTROSPECTION_XML: &str = concat!(
    "<!DOCTYPE node PUBLIC \"-//freedesktop//DTD D-BUS Object Introspection 1.0//EN\"\n",
    "\"http://www.freedesktop.org/standards/dbus/1.0/introspect.dtd\">\n",
    "<node>\n",
    "  <interface name=\"org.freedesktop.DBus.Introspectable\">\n",
    "    <method name=\"Introspect\">\n",
    "      <arg name=\"data\" direction=\"out\" type=\"s\"/>\n",
    "    </method>\n",
    "  </interface>\n",
    "  <interface name=\"org.freedesktop.DBus.Properties\">\n",
    "    <method name=\"Get\">\n",
    "      <arg direction=\"in\" type=\"s\"/>\n",
    "      <arg direction=\"in\" type=\"s\"/>\n",
    "      <arg direction=\"out\" type=\"v\"/>\n",
    "    </method>\n",
    "    <method name=\"Set\">\n",
    "      <arg direction=\"in\" type=\"s\"/>\n",
    "      <arg direction=\"in\" type=\"s\"/>\n",
    "      <arg direction=\"in\" type=\"v\"/>\n",
    "    </method>\n",
    "    <method name=\"GetAll\">\n",
    "      <arg direction=\"in\" type=\"s\"/>\n",
    "      <arg direction=\"out\" type=\"a{sv}\"/>\n",
    "    </method>\n",
    "    <signal name=\"PropertiesChanged\">\n",
    "      <arg type=\"s\"/>\n",
    "      <arg type=\"a{sv}\"/>\n",
    "      <arg type=\"as\"/>\n",
    "    </signal>\n",
    "  </interface>\n",
    "  <interface name=\"org.mpris.MediaPlayer2\">\n",
    "    <property name=\"CanQuit\" type=\"b\" access=\"read\" />\n",
    "    <property name=\"Fullscreen\" type=\"b\" access=\"readwrite\" />\n",
    "    <property name=\"CanSetFullscreen\" type=\"b\" access=\"read\" />\n",
    "    <property name=\"CanRaise\" type=\"b\" access=\"read\" />\n",
    "    <property name=\"HasTrackList\" type=\"b\" access=\"read\" />\n",
    "    <property name=\"Identity\" type=\"s\" access=\"read\" />\n",
    "    <property name=\"DesktopEntry\" type=\"s\" access=\"read\" />\n",
    "    <property name=\"SupportedUriSchemes\" type=\"as\" access=\"read\" />\n",
    "    <property name=\"SupportedMimeTypes\" type=\"as\" access=\"read\" />\n",
    "    <method name=\"Raise\" />\n",
    "    <method name=\"Quit\" />\n",
    "  </interface>\n",
    "  <interface name=\"org.mpris.MediaPlayer2.Player\">\n",
    "    <property name=\"PlaybackStatus\" type=\"s\" access=\"read\" />\n",
    "    <property name=\"LoopStatus\" type=\"s\" access=\"readwrite\" />\n",
    "    <property name=\"Rate\" type=\"d\" access=\"readwrite\" />\n",
    "    <property name=\"Shuffle\" type=\"b\" access=\"readwrite\" />\n",
    "    <property name=\"Metadata\" type=\"a{sv}\" access=\"read\" />\n",
    "    <property name=\"Volume\" type=\"d\" access=\"readwrite\" />\n",
    "    <property name=\"Position\" type=\"x\" access=\"read\" />\n",
    "    <property name=\"MinimumRate\" type=\"d\" access=\"read\" />\n",
    "    <property name=\"MaximumRate\" type=\"d\" access=\"read\" />\n",
    "    <property name=\"CanGoNext\" type=\"b\" access=\"read\" />\n",
    "    <property name=\"CanGoPrevious\" type=\"b\" access=\"read\" />\n",
    "    <property name=\"CanPlay\" type=\"b\" access=\"read\" />\n",
    "    <property name=\"CanPause\" type=\"b\" access=\"read\" />\n",
    "    <property name=\"CanSeek\" type=\"b\" access=\"read\" />\n",
    "    <property name=\"CanControl\" type=\"b\" access=\"read\" />\n",
    "    <method name=\"Next\" />\n",
    "    <method name=\"Previous\" />\n",
    "    <method name=\"Pause\" />\n",
    "    <method name=\"PlayPause\" />\n",
    "    <method name=\"Stop\" />\n",
    "    <method name=\"Play\" />\n",
    "    <method name=\"Seek\">\n",
    "      <arg type=\"x\" direction=\"in\" />\n",
    "    </method>",
    "    <method name=\"SetPosition\">\n",
    "      <arg type=\"o\" direction=\"in\" />\n",
    "      <arg type=\"x\" direction=\"in\" />\n",
    "    </method>\n",
    "    <method name=\"OpenUri\">\n",
    "      <arg type=\"s\" direction=\"in\" />\n",
    "    </method>\n",
    "    <signal name=\"Seeked\">\n",
    "      <arg type=\"x\" />\n",
    "    </signal>\n",
    "  </interface>\n",
    "  <interface name=\"org.mpris.MediaPlayer2.TrackList\">\n",
    "    <property name=\"Tracks\" type=\"ao\" access=\"read\" />\n",
    "    <property name=\"CanEditTracks\" type=\"b\" access=\"read\" />\n",
    "    <method name=\"GetTracksMetadata\">\n",
    "      <arg type=\"ao\" direction=\"in\" />\n",
    "      <arg type=\"aa{sv}\" direction=\"out\" />\n",
    "    </method>\n",
    "    <method name=\"AddTrack\">\n",
    "      <arg type=\"s\" direction=\"in\" />\n",
    "      <arg type=\"o\" direction=\"in\" />\n",
    "      <arg type=\"b\" direction=\"in\" />\n",
    "    </method>\n",
    "    <method name=\"RemoveTrack\">\n",
    "      <arg type=\"o\" direction=\"in\" />\n",
    "    </method>\n",
    "    <method name=\"GoTo\">\n",
    "      <arg type=\"o\" direction=\"in\" />\n",
    "    </method>\n",
    "    <signal name=\"TrackListReplaced\">\n",
    "      <arg type=\"ao\" />\n",
    "      <arg type=\"o\" />\n",
    "    </signal>\n",
    "    <signal name=\"TrackAdded\">\n",
    "      <arg type=\"a{sv}\" />\n",
    "      <arg type=\"o\" />\n",
    "    </signal>\n",
    "    <signal name=\"TrackRemoved\">\n",
    "      <arg type=\"o\" />\n",
    "    </signal>\n",
    "    <signal name=\"TrackMetadataChanged\">\n",
    "      <arg type=\"o\" />\n",
    "      <arg type=\"a{sv}\" />\n",
    "    </signal>\n",
    "  </interface>\n",
    "</node>\n",
);

/// Result of handling an incoming D-Bus message (`DBusHandlerResult`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DBusHandlerResult {
    Handled,
    NotYetHandled,
    NeedMemory,
}

/// Direction of a D-Bus method argument in introspection metadata.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DBusArgDirection {
    In,
    Out,
}

/// Access mode of a D-Bus property in introspection metadata.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DBusPropertyAccess {
    Read,
    Write,
    ReadWrite,
}

/// Static descriptor for a D-Bus method or signal argument.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct DBusArgSpec {
    pub name: Option<&'static str>,
    pub signature: &'static str,
    pub direction: Option<DBusArgDirection>,
}

/// Static descriptor for a D-Bus property.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct DBusPropertySpec {
    pub name: &'static str,
    pub signature: &'static str,
    pub access: DBusPropertyAccess,
}

/// Static descriptor for a D-Bus method.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct DBusMethodSpec {
    pub name: &'static str,
    pub args: &'static [DBusArgSpec],
}

/// Static descriptor for a D-Bus signal.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct DBusSignalSpec {
    pub name: &'static str,
    pub args: &'static [DBusArgSpec],
}

/// Static descriptor for a D-Bus interface declared in [`PSZ_INTROSPECTION_XML`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct DBusInterfaceSpec {
    pub name: &'static str,
    pub properties: &'static [DBusPropertySpec],
    pub methods: &'static [DBusMethodSpec],
    pub signals: &'static [DBusSignalSpec],
}

/// Incoming D-Bus method call envelope passed to D-Bus method handlers.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DBusMessage {
    pub serial: u32,
    pub path: String,
    pub interface: String,
    pub member: String,
}

impl DBusMessage {
    /// Creates a new incoming D-Bus message descriptor.
    pub fn new(
        serial: u32,
        path: impl Into<String>,
        interface: impl Into<String>,
        member: impl Into<String>,
    ) -> Self {
        Self {
            serial,
            path: path.into(),
            interface: interface.into(),
            member: member.into(),
        }
    }
}

/// Outgoing D-Bus method return message populated by `REPLY_INIT` / `ADD_*` / `REPLY_SEND`.
#[derive(Debug, Clone, PartialEq)]
pub struct DBusMethodReturn {
    pub reply_serial: u32,
    pub arguments: Vec<VlcValue>,
}

impl DBusMethodReturn {
    /// Initializes a method return message replying to `from` (`REPLY_INIT`).
    pub fn new_method_return(from: &DBusMessage) -> Self {
        Self {
            reply_serial: from.serial,
            arguments: Vec::new(),
        }
    }

    /// Appends a string argument (`ADD_STRING`).
    pub fn add_string(&mut self, value: &str) {
        self.arguments.push(VlcValue::String(value.to_owned()));
    }
}

/// Minimal pure-Rust D-Bus connection sink capturing sent replies (`dbus_connection_send` / `flush`).
#[derive(Debug, Default, Clone, PartialEq)]
pub struct DBusConnectionSink {
    pub sent_replies: Vec<DBusMethodReturn>,
    pub flushed: bool,
}

impl DBusConnectionSink {
    /// Creates an empty connection sink.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sends a reply message onto the sink without flushing.
    pub fn send(&mut self, reply: DBusMethodReturn) -> VlcResult<()> {
        self.sent_replies.push(reply);
        self.flushed = false;
        Ok(())
    }

    /// Flushes queued replies.
    pub fn flush(&mut self) {
        self.flushed = true;
    }
}

/// Handles an incoming `org.freedesktop.DBus.Introspectable.Introspect` request.
///
/// Mirrors upstream `DBUS_METHOD( handle_introspect )`:
/// builds a method return for `p_from`, appends `PSZ_INTROSPECTION_XML`,
/// sends it on `p_conn`, flushes `p_conn`, and returns `DBusHandlerResult::Handled`.
pub fn handle_introspect(
    p_conn: &mut DBusConnectionSink,
    p_from: &DBusMessage,
) -> DBusHandlerResult {
    let mut reply = DBusMethodReturn::new_method_return(p_from);
    reply.add_string(PSZ_INTROSPECTION_XML);
    if p_conn.send(reply).is_err() {
        return DBusHandlerResult::NeedMemory;
    }
    p_conn.flush();
    DBusHandlerResult::Handled
}

/// Returns the static MPRIS v2.2 introspection XML document.
pub const fn introspection_xml() -> &'static str {
    PSZ_INTROSPECTION_XML
}

/// Validates and looks up one of the five interfaces declared in [`PSZ_INTROSPECTION_XML`].
pub fn find_interface(name: &str) -> VlcResult<&'static DBusInterfaceSpec> {
    INTROSPECTION_INTERFACES
        .iter()
        .find(|iface| iface.name == name)
        .ok_or_else(|| VlcError::NotFound(format!("unknown D-Bus interface: {name}")))
}

/// All interfaces declared by [`PSZ_INTROSPECTION_XML`] in declaration order.
pub const INTROSPECTION_INTERFACES: &[DBusInterfaceSpec] = &[
    DBusInterfaceSpec {
        name: DBUS_INTERFACE_INTROSPECTABLE,
        properties: &[],
        methods: &[DBusMethodSpec {
            name: "Introspect",
            args: &[DBusArgSpec {
                name: Some("data"),
                signature: "s",
                direction: Some(DBusArgDirection::Out),
            }],
        }],
        signals: &[],
    },
    DBusInterfaceSpec {
        name: DBUS_INTERFACE_PROPERTIES,
        properties: &[],
        methods: &[
            DBusMethodSpec {
                name: "Get",
                args: &[
                    DBusArgSpec {
                        name: None,
                        signature: "s",
                        direction: Some(DBusArgDirection::In),
                    },
                    DBusArgSpec {
                        name: None,
                        signature: "s",
                        direction: Some(DBusArgDirection::In),
                    },
                    DBusArgSpec {
                        name: None,
                        signature: "v",
                        direction: Some(DBusArgDirection::Out),
                    },
                ],
            },
            DBusMethodSpec {
                name: "Set",
                args: &[
                    DBusArgSpec {
                        name: None,
                        signature: "s",
                        direction: Some(DBusArgDirection::In),
                    },
                    DBusArgSpec {
                        name: None,
                        signature: "s",
                        direction: Some(DBusArgDirection::In),
                    },
                    DBusArgSpec {
                        name: None,
                        signature: "v",
                        direction: Some(DBusArgDirection::In),
                    },
                ],
            },
            DBusMethodSpec {
                name: "GetAll",
                args: &[
                    DBusArgSpec {
                        name: None,
                        signature: "s",
                        direction: Some(DBusArgDirection::In),
                    },
                    DBusArgSpec {
                        name: None,
                        signature: "a{sv}",
                        direction: Some(DBusArgDirection::Out),
                    },
                ],
            },
        ],
        signals: &[DBusSignalSpec {
            name: "PropertiesChanged",
            args: &[
                DBusArgSpec {
                    name: None,
                    signature: "s",
                    direction: None,
                },
                DBusArgSpec {
                    name: None,
                    signature: "a{sv}",
                    direction: None,
                },
                DBusArgSpec {
                    name: None,
                    signature: "as",
                    direction: None,
                },
            ],
        }],
    },
    DBusInterfaceSpec {
        name: DBUS_INTERFACE_MPRIS_PLAYER2,
        properties: &[
            DBusPropertySpec {
                name: "CanQuit",
                signature: "b",
                access: DBusPropertyAccess::Read,
            },
            DBusPropertySpec {
                name: "Fullscreen",
                signature: "b",
                access: DBusPropertyAccess::ReadWrite,
            },
            DBusPropertySpec {
                name: "CanSetFullscreen",
                signature: "b",
                access: DBusPropertyAccess::Read,
            },
            DBusPropertySpec {
                name: "CanRaise",
                signature: "b",
                access: DBusPropertyAccess::Read,
            },
            DBusPropertySpec {
                name: "HasTrackList",
                signature: "b",
                access: DBusPropertyAccess::Read,
            },
            DBusPropertySpec {
                name: "Identity",
                signature: "s",
                access: DBusPropertyAccess::Read,
            },
            DBusPropertySpec {
                name: "DesktopEntry",
                signature: "s",
                access: DBusPropertyAccess::Read,
            },
            DBusPropertySpec {
                name: "SupportedUriSchemes",
                signature: "as",
                access: DBusPropertyAccess::Read,
            },
            DBusPropertySpec {
                name: "SupportedMimeTypes",
                signature: "as",
                access: DBusPropertyAccess::Read,
            },
        ],
        methods: &[
            DBusMethodSpec {
                name: "Raise",
                args: &[],
            },
            DBusMethodSpec {
                name: "Quit",
                args: &[],
            },
        ],
        signals: &[],
    },
    DBusInterfaceSpec {
        name: DBUS_INTERFACE_MPRIS_PLAYER,
        properties: &[
            DBusPropertySpec {
                name: "PlaybackStatus",
                signature: "s",
                access: DBusPropertyAccess::Read,
            },
            DBusPropertySpec {
                name: "LoopStatus",
                signature: "s",
                access: DBusPropertyAccess::ReadWrite,
            },
            DBusPropertySpec {
                name: "Rate",
                signature: "d",
                access: DBusPropertyAccess::ReadWrite,
            },
            DBusPropertySpec {
                name: "Shuffle",
                signature: "b",
                access: DBusPropertyAccess::ReadWrite,
            },
            DBusPropertySpec {
                name: "Metadata",
                signature: "a{sv}",
                access: DBusPropertyAccess::Read,
            },
            DBusPropertySpec {
                name: "Volume",
                signature: "d",
                access: DBusPropertyAccess::ReadWrite,
            },
            DBusPropertySpec {
                name: "Position",
                signature: "x",
                access: DBusPropertyAccess::Read,
            },
            DBusPropertySpec {
                name: "MinimumRate",
                signature: "d",
                access: DBusPropertyAccess::Read,
            },
            DBusPropertySpec {
                name: "MaximumRate",
                signature: "d",
                access: DBusPropertyAccess::Read,
            },
            DBusPropertySpec {
                name: "CanGoNext",
                signature: "b",
                access: DBusPropertyAccess::Read,
            },
            DBusPropertySpec {
                name: "CanGoPrevious",
                signature: "b",
                access: DBusPropertyAccess::Read,
            },
            DBusPropertySpec {
                name: "CanPlay",
                signature: "b",
                access: DBusPropertyAccess::Read,
            },
            DBusPropertySpec {
                name: "CanPause",
                signature: "b",
                access: DBusPropertyAccess::Read,
            },
            DBusPropertySpec {
                name: "CanSeek",
                signature: "b",
                access: DBusPropertyAccess::Read,
            },
            DBusPropertySpec {
                name: "CanControl",
                signature: "b",
                access: DBusPropertyAccess::Read,
            },
        ],
        methods: &[
            DBusMethodSpec {
                name: "Next",
                args: &[],
            },
            DBusMethodSpec {
                name: "Previous",
                args: &[],
            },
            DBusMethodSpec {
                name: "Pause",
                args: &[],
            },
            DBusMethodSpec {
                name: "PlayPause",
                args: &[],
            },
            DBusMethodSpec {
                name: "Stop",
                args: &[],
            },
            DBusMethodSpec {
                name: "Play",
                args: &[],
            },
            DBusMethodSpec {
                name: "Seek",
                args: &[DBusArgSpec {
                    name: None,
                    signature: "x",
                    direction: Some(DBusArgDirection::In),
                }],
            },
            DBusMethodSpec {
                name: "SetPosition",
                args: &[
                    DBusArgSpec {
                        name: None,
                        signature: "o",
                        direction: Some(DBusArgDirection::In),
                    },
                    DBusArgSpec {
                        name: None,
                        signature: "x",
                        direction: Some(DBusArgDirection::In),
                    },
                ],
            },
            DBusMethodSpec {
                name: "OpenUri",
                args: &[DBusArgSpec {
                    name: None,
                    signature: "s",
                    direction: Some(DBusArgDirection::In),
                }],
            },
        ],
        signals: &[DBusSignalSpec {
            name: "Seeked",
            args: &[DBusArgSpec {
                name: None,
                signature: "x",
                direction: None,
            }],
        }],
    },
    DBusInterfaceSpec {
        name: DBUS_INTERFACE_MPRIS_TRACKLIST,
        properties: &[
            DBusPropertySpec {
                name: "Tracks",
                signature: "ao",
                access: DBusPropertyAccess::Read,
            },
            DBusPropertySpec {
                name: "CanEditTracks",
                signature: "b",
                access: DBusPropertyAccess::Read,
            },
        ],
        methods: &[
            DBusMethodSpec {
                name: "GetTracksMetadata",
                args: &[
                    DBusArgSpec {
                        name: None,
                        signature: "ao",
                        direction: Some(DBusArgDirection::In),
                    },
                    DBusArgSpec {
                        name: None,
                        signature: "aa{sv}",
                        direction: Some(DBusArgDirection::Out),
                    },
                ],
            },
            DBusMethodSpec {
                name: "AddTrack",
                args: &[
                    DBusArgSpec {
                        name: None,
                        signature: "s",
                        direction: Some(DBusArgDirection::In),
                    },
                    DBusArgSpec {
                        name: None,
                        signature: "o",
                        direction: Some(DBusArgDirection::In),
                    },
                    DBusArgSpec {
                        name: None,
                        signature: "b",
                        direction: Some(DBusArgDirection::In),
                    },
                ],
            },
            DBusMethodSpec {
                name: "RemoveTrack",
                args: &[DBusArgSpec {
                    name: None,
                    signature: "o",
                    direction: Some(DBusArgDirection::In),
                }],
            },
            DBusMethodSpec {
                name: "GoTo",
                args: &[DBusArgSpec {
                    name: None,
                    signature: "o",
                    direction: Some(DBusArgDirection::In),
                }],
            },
        ],
        signals: &[
            DBusSignalSpec {
                name: "TrackListReplaced",
                args: &[
                    DBusArgSpec {
                        name: None,
                        signature: "ao",
                        direction: None,
                    },
                    DBusArgSpec {
                        name: None,
                        signature: "o",
                        direction: None,
                    },
                ],
            },
            DBusSignalSpec {
                name: "TrackAdded",
                args: &[
                    DBusArgSpec {
                        name: None,
                        signature: "a{sv}",
                        direction: None,
                    },
                    DBusArgSpec {
                        name: None,
                        signature: "o",
                        direction: None,
                    },
                ],
            },
            DBusSignalSpec {
                name: "TrackRemoved",
                args: &[DBusArgSpec {
                    name: None,
                    signature: "o",
                    direction: None,
                }],
            },
            DBusSignalSpec {
                name: "TrackMetadataChanged",
                args: &[
                    DBusArgSpec {
                        name: None,
                        signature: "o",
                        direction: None,
                    },
                    DBusArgSpec {
                        name: None,
                        signature: "a{sv}",
                        direction: None,
                    },
                ],
            },
        ],
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn introspection_xml_contains_doctype_and_all_interfaces() {
        let xml = introspection_xml();
        assert!(xml.starts_with("<!DOCTYPE node PUBLIC \"-//freedesktop//DTD D-BUS Object Introspection 1.0//EN\"\n"));
        assert!(xml.ends_with("</node>\n"));
        for iface in INTROSPECTION_INTERFACES {
            let needle = format!("<interface name=\"{}\">", iface.name);
            assert!(xml.contains(&needle), "missing interface {needle}");
        }
    }

    #[test]
    fn handle_introspect_sends_and_flushes_xml_reply() {
        let mut conn = DBusConnectionSink::new();
        let req = DBusMessage::new(
            42,
            DBUS_MPRIS_OBJECT_PATH,
            DBUS_INTERFACE_INTROSPECTABLE,
            "Introspect",
        );

        let res = handle_introspect(&mut conn, &req);
        assert_eq!(res, DBusHandlerResult::Handled);
        assert!(conn.flushed);
        assert_eq!(conn.sent_replies.len(), 1);
        assert_eq!(conn.sent_replies[0].reply_serial, 42);
        assert_eq!(
            conn.sent_replies[0].arguments,
            vec![VlcValue::String(PSZ_INTROSPECTION_XML.to_owned())]
        );
    }

    #[test]
    fn interface_specs_match_mpris_v2_2_counts_and_lookup() {
        assert_eq!(INTROSPECTION_INTERFACES.len(), 5);

        let player = find_interface(DBUS_INTERFACE_MPRIS_PLAYER).expect("player interface");
        assert_eq!(player.properties.len(), 15);
        assert_eq!(player.methods.len(), 9);
        assert_eq!(player.signals.len(), 1);

        let tracklist = find_interface(DBUS_INTERFACE_MPRIS_TRACKLIST).expect("tracklist interface");
        assert_eq!(tracklist.properties.len(), 2);
        assert_eq!(tracklist.methods.len(), 4);
        assert_eq!(tracklist.signals.len(), 4);

        let err = find_interface("org.example.Missing").unwrap_err();
        assert!(matches!(err, VlcError::NotFound(_)));
    }
}
