//! Pure-Rust port of `videolan/vlc` `modules/access/mms/mms.h` (MMS access plug-in interface).
//!
//! Upstream provenance:
//! - File: `modules/access/mms/mms.h`
//! - Copyright (C) 2001, 2002 VLC authors and VideoLAN
//! - Author: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;

use crate::prelude::*;

/// Automatic MMS transport protocol selection (`MMS_PROTO_AUTO`).
pub const MMS_PROTO_AUTO: i32 = 0;
/// MMS over TCP (`mmst://`, `MMS_PROTO_TCP`).
pub const MMS_PROTO_TCP: i32 = 1;
/// MMS over UDP (`mmsu://`, `MMS_PROTO_UDP`).
pub const MMS_PROTO_UDP: i32 = 2;
/// MMS over HTTP (`mmsh://`, `MMS_PROTO_HTTP`).
pub const MMS_PROTO_HTTP: i32 = 3;

/// Transport protocol variants supported by the VLC MMS access plug-in.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MmsProto {
    /// Automatic selection (defaults to MMSTU/TCP-UDP probing before HTTP fallback).
    #[default]
    Auto = MMS_PROTO_AUTO,
    /// MMS over TCP (`mmst`).
    Tcp = MMS_PROTO_TCP,
    /// MMS over UDP (`mmsu`).
    Udp = MMS_PROTO_UDP,
    /// MMS over HTTP (`mmsh`).
    Http = MMS_PROTO_HTTP,
}

impl MmsProto {
    /// Converts this protocol variant into its C `#define` integer constant.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }

    /// Parses a raw C `MMS_PROTO_*` integer constant into an [`MmsProto`].
    pub fn from_raw(raw: i32) -> VlcResult<Self> {
        match raw {
            MMS_PROTO_AUTO => Ok(Self::Auto),
            MMS_PROTO_TCP => Ok(Self::Tcp),
            MMS_PROTO_UDP => Ok(Self::Udp),
            MMS_PROTO_HTTP => Ok(Self::Http),
            _ => Err(VlcError::InvalidArg(format!("unknown MMS protocol id: {raw}"))),
        }
    }

    /// Resolves an MMS URL scheme (case-insensitive) to its [`MmsProto`].
    pub fn from_scheme(scheme: &str) -> VlcResult<Self> {
        if scheme.eq_ignore_ascii_case("mms") {
            Ok(Self::Auto)
        } else if scheme.eq_ignore_ascii_case("mmst") {
            Ok(Self::Tcp)
        } else if scheme.eq_ignore_ascii_case("mmsu") {
            Ok(Self::Udp)
        } else if scheme.eq_ignore_ascii_case("mmsh") || scheme.eq_ignore_ascii_case("http") {
            Ok(Self::Http)
        } else {
            Err(VlcError::Unsupported(format!("unsupported MMS scheme: {scheme}")))
        }
    }

    /// Returns the canonical URL scheme name for this protocol.
    pub const fn scheme(self) -> &'static str {
        match self {
            Self::Auto => "mms",
            Self::Tcp => "mmst",
            Self::Udp => "mmsu",
            Self::Http => "mmsh",
        }
    }

    /// Returns `true` when this protocol is handled by the MMSTU (`MMSTUOpen`/`MMSTUClose`) backend.
    pub const fn uses_mmstu(self) -> bool {
        matches!(self, Self::Auto | Self::Tcp | Self::Udp)
    }

    /// Returns `true` when this protocol is handled by the MMSH (`MMSHOpen`/`MMSHClose`) backend.
    pub const fn uses_mmsh(self) -> bool {
        matches!(self, Self::Http)
    }
}

impl TryFrom<i32> for MmsProto {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        Self::from_raw(value)
    }
}

impl From<MmsProto> for i32 {
    fn from(proto: MmsProto) -> Self {
        proto.as_raw()
    }
}

impl fmt::Display for MmsProto {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.scheme())
    }
}

/// Identifies which upstream MMS backend (`mmstu` vs `mmsh`) handles a protocol.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MmsDispatchTarget {
    /// `MMSTUOpen` / `MMSTUClose` (`mmst` and `mmsu`).
    Mmstu,
    /// `MMSHOpen` / `MMSHClose` (`mmsh`).
    Mmsh,
}

impl MmsDispatchTarget {
    /// Selects the backend target corresponding to `proto`.
    pub const fn for_proto(proto: MmsProto) -> Self {
        if proto.uses_mmsh() {
            Self::Mmsh
        } else {
            Self::Mmstu
        }
    }
}

/// Lifecycle state of an MMS [`MmsStream`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MmsStreamState {
    #[default]
    Closed,
    Open,
    Failed,
}

/// Pure-Rust representation of the `stream_t` access context passed to `MMSTU*` and `MMSH*`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MmsStream {
    pub url: String,
    pub proto: MmsProto,
    pub active_proto: Option<MmsProto>,
    pub state: MmsStreamState,
    pub meta: VlcMeta,
}

impl MmsStream {
    /// Creates a new closed [`MmsStream`] with an explicit [`MmsProto`].
    pub fn new(url: impl Into<String>, proto: MmsProto) -> Self {
        Self {
            url: url.into(),
            proto,
            active_proto: None,
            state: MmsStreamState::Closed,
            meta: VlcMeta::new(),
        }
    }

    /// Creates a new closed [`MmsStream`] by inferring [`MmsProto`] from the URL scheme.
    pub fn from_url(url: impl AsRef<str>) -> VlcResult<Self> {
        let raw_url = url.as_ref();
        let (scheme, _) = raw_url
            .split_once("://")
            .ok_or_else(|| VlcError::InvalidArg(format!("missing URL scheme in: {raw_url}")))?;
        let proto = MmsProto::from_scheme(scheme)?;
        Ok(Self::new(raw_url, proto))
    }

    /// Returns the active negotiated protocol if open, or the configured protocol otherwise.
    pub fn resolved_proto(&self) -> MmsProto {
        self.active_proto.unwrap_or(self.proto)
    }

    /// Returns `true` if the stream is currently open.
    pub const fn is_open(&self) -> bool {
        matches!(self.state, MmsStreamState::Open)
    }

    /// Opens this stream using the provided [`MmsAccessOps`] entrypoints (`MMSTUOpen` / `MMSHOpen`).
    pub fn open_with(&mut self, ops: &MmsAccessOps) -> VlcResult<()> {
        if self.is_open() {
            return Err(VlcError::InvalidArg("MMS stream is already open".to_owned()));
        }
        match (ops.open)(self) {
            Ok(()) => {
                self.state = MmsStreamState::Open;
                if self.active_proto.is_none() {
                    self.active_proto = Some(self.proto);
                }
                Ok(())
            }
            Err(err) => {
                self.state = MmsStreamState::Failed;
                self.active_proto = None;
                Err(err)
            }
        }
    }

    /// Closes this stream using the provided [`MmsAccessOps`] entrypoints (`MMSTUClose` / `MMSHClose`).
    pub fn close_with(&mut self, ops: &MmsAccessOps) {
        if self.is_open() {
            (ops.close)(self);
        }
        self.state = MmsStreamState::Closed;
        self.active_proto = None;
    }
}

/// Function signature corresponding to `int MMSTUOpen(stream_t *)` and `int MMSHOpen(stream_t *)`.
pub type MmsOpenFn = fn(&mut MmsStream) -> VlcResult<()>;

/// Function signature corresponding to `void MMSTUClose(stream_t *)` and `void MMSHClose(stream_t *)`.
pub type MmsCloseFn = fn(&mut MmsStream);

/// Dispatch table binding an MMS backend's open and close entrypoints.
#[derive(Debug, Copy, Clone)]
pub struct MmsAccessOps {
    pub name: &'static str,
    pub open: MmsOpenFn,
    pub close: MmsCloseFn,
}

impl MmsAccessOps {
    /// Constructs a new [`MmsAccessOps`] descriptor.
    pub const fn new(name: &'static str, open: MmsOpenFn, close: MmsCloseFn) -> Self {
        Self { name, open, close }
    }
}

/// Object-safe trait representing an MMS access backend (`mmstu`/`mmsu` or `mmsh`).
pub trait MmsAccessBackend {
    /// Opens the MMS stream (`MMSTUOpen` / `MMSHOpen`).
    fn open(&mut self, stream: &mut MmsStream) -> VlcResult<()>;

    /// Closes the MMS stream (`MMSTUClose` / `MMSHClose`).
    fn close(&mut self, stream: &mut MmsStream);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok_open(stream: &mut MmsStream) -> VlcResult<()> {
        stream.active_proto = Some(match stream.proto {
            MmsProto::Auto => MmsProto::Tcp,
            other => other,
        });
        stream.meta.set("protocol", stream.resolved_proto().scheme());
        Ok(())
    }

    fn ok_close(stream: &mut MmsStream) {
        stream.meta.fields.remove("protocol");
    }

    fn fail_open(_stream: &mut MmsStream) -> VlcResult<()> {
        Err(VlcError::Io("connection refused".to_owned()))
    }

    #[test]
    fn proto_constants_and_roundtrip() {
        assert_eq!(MMS_PROTO_AUTO, 0);
        assert_eq!(MMS_PROTO_TCP, 1);
        assert_eq!(MMS_PROTO_UDP, 2);
        assert_eq!(MMS_PROTO_HTTP, 3);

        for (raw, expected) in [
            (MMS_PROTO_AUTO, MmsProto::Auto),
            (MMS_PROTO_TCP, MmsProto::Tcp),
            (MMS_PROTO_UDP, MmsProto::Udp),
            (MMS_PROTO_HTTP, MmsProto::Http),
        ] {
            let parsed = MmsProto::try_from(raw).expect("valid raw MMS proto");
            assert_eq!(parsed, expected);
            assert_eq!(i32::from(parsed), raw);
        }

        assert!(matches!(MmsProto::from_raw(99), Err(VlcError::InvalidArg(_))));
    }

    #[test]
    fn proto_scheme_resolution_and_dispatch() {
        assert_eq!(MmsProto::from_scheme("mms").unwrap(), MmsProto::Auto);
        assert_eq!(MmsProto::from_scheme("MMST").unwrap(), MmsProto::Tcp);
        assert_eq!(MmsProto::from_scheme("mmsu").unwrap(), MmsProto::Udp);
        assert_eq!(MmsProto::from_scheme("mmsh").unwrap(), MmsProto::Http);
        assert_eq!(MmsProto::from_scheme("http").unwrap(), MmsProto::Http);
        assert!(matches!(
            MmsProto::from_scheme("rtsp"),
            Err(VlcError::Unsupported(_))
        ));

        assert_eq!(MmsDispatchTarget::for_proto(MmsProto::Auto), MmsDispatchTarget::Mmstu);
        assert_eq!(MmsDispatchTarget::for_proto(MmsProto::Tcp), MmsDispatchTarget::Mmstu);
        assert_eq!(MmsDispatchTarget::for_proto(MmsProto::Udp), MmsDispatchTarget::Mmstu);
        assert_eq!(MmsDispatchTarget::for_proto(MmsProto::Http), MmsDispatchTarget::Mmsh);
        assert!(MmsProto::Tcp.uses_mmstu());
        assert!(!MmsProto::Tcp.uses_mmsh());
        assert!(MmsProto::Http.uses_mmsh());
    }

    #[test]
    fn stream_lifecycle_open_and_close() {
        let ops = MmsAccessOps::new("mmstu", ok_open, ok_close);
        let mut stream = MmsStream::from_url("mms://example.com/live").expect("valid URL");
        assert_eq!(stream.proto, MmsProto::Auto);
        assert!(!stream.is_open());

        stream.open_with(&ops).expect("open succeeds");
        assert!(stream.is_open());
        assert_eq!(stream.resolved_proto(), MmsProto::Tcp);
        assert_eq!(stream.meta.get("protocol"), Some("mmst"));

        assert!(matches!(stream.open_with(&ops), Err(VlcError::InvalidArg(_))));

        stream.close_with(&ops);
        assert!(!stream.is_open());
        assert_eq!(stream.state, MmsStreamState::Closed);
        assert_eq!(stream.active_proto, None);
        assert_eq!(stream.meta.get("protocol"), None);

        let fail_ops = MmsAccessOps::new("mmsh", fail_open, ok_close);
        let mut bad_stream = MmsStream::from_url("mmsh://example.com/fail").unwrap();
        assert!(matches!(bad_stream.open_with(&fail_ops), Err(VlcError::Io(_))));
        assert_eq!(bad_stream.state, MmsStreamState::Failed);
    }

    #[test]
    fn display_and_url_validation() {
        assert_eq!(MmsProto::default(), MmsProto::Auto);
        assert_eq!(MmsProto::Auto.to_string(), "mms");
        assert_eq!(MmsProto::Tcp.to_string(), "mmst");
        assert_eq!(MmsProto::Udp.to_string(), "mmsu");
        assert_eq!(MmsProto::Http.to_string(), "mmsh");
        assert!(matches!(MmsStream::from_url("no-scheme"), Err(VlcError::InvalidArg(_))));
    }
}
