//! Pure-Rust port of `videolan/vlc` `modules/access/mms/mms.c`.
//!
//! Upstream provenance:
//! - File: `modules/access/mms/mms.c` (and protocol constants from `modules/access/mms/mms.h`)
//! - Copyright (C) 2002-2004 VLC authors and VideoLAN
//! - Author: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module implements the top-level MMS access plugin descriptor, configuration
//! options, and scheme/protocol dispatch (`Open` / `Close`) across MMS over TCP/UDP
//! (`MMSTU`) and MMS over HTTP (`MMSH`).

use crate::prelude::*;

/// Short name registered in the VLC module descriptor.
pub const MMS_SHORTNAME: &str = "MMS";
/// Human-readable description registered in the VLC module descriptor.
pub const MMS_DESCRIPTION: &str = "Microsoft Media Server (MMS) input";
/// Capability string registered in the VLC module descriptor.
pub const MMS_CAPABILITY: &str = "access";
/// Capability priority score registered in the VLC module descriptor (`-1`).
pub const MMS_CAPABILITY_SCORE: i32 = -1;

/// Configuration key for TCP/UDP timeout in milliseconds.
pub const MMS_CFG_TIMEOUT: &str = "mms-timeout";
/// Default TCP/UDP timeout in milliseconds (`5000` ms).
pub const MMS_CFG_TIMEOUT_DEFAULT_MS: i64 = 5000;

/// Configuration key for forcing selection of all elementary streams.
pub const MMS_CFG_ALL: &str = "mms-all";
/// Default value for `mms-all` (`false`).
pub const MMS_CFG_ALL_DEFAULT: bool = false;

/// Configuration key for maximum bitrate limit.
pub const MMS_CFG_MAXBITRATE: &str = "mms-maxbitrate";
/// Default value for `mms-maxbitrate` (`0`, i.e. unlimited).
pub const MMS_CFG_MAXBITRATE_DEFAULT: i64 = 0;

/// Obsolete configuration key kept for backwards compatibility (since VLC 3.0.0).
pub const MMS_CFG_OBSOLETE_PROXY: &str = "mmsh-proxy";

/// Short label for `mms-all` (`ALL_TEXT`).
pub const ALL_TEXT: &str = "Force selection of all streams";
/// Long description for `mms-all` (`ALL_LONGTEXT`).
pub const ALL_LONGTEXT: &str = "MMS streams can contain several elementary streams, with different bitrates. You can choose to select all of them.";

/// Short label for `mms-maxbitrate` (`BITRATE_TEXT`).
pub const BITRATE_TEXT: &str = "Maximum bitrate";
/// Long description for `mms-maxbitrate` (`BITRATE_LONGTEXT`).
pub const BITRATE_LONGTEXT: &str = "Select the stream with the maximum bitrate under that limit.";

/// Short label for `mms-timeout` (`TIMEOUT_TEXT`).
pub const TIMEOUT_TEXT: &str = "TCP/UDP timeout (ms)";
/// Long description for `mms-timeout` (`TIMEOUT_LONGTEXT`).
pub const TIMEOUT_LONGTEXT: &str = "Amount of time (in ms) to wait before aborting network reception of data. Note that there will be 10 retries before completely giving up.";

/// Access scheme shortcuts registered by `add_shortcut( "mms", "mmsu", "mmst", "mmsh" )`.
pub const MMS_SHORTCUTS: [&str; 4] = ["mms", "mmsu", "mmst", "mmsh"];

/// Protocol constant for automatic protocol selection (`MMS_PROTO_AUTO`).
pub const MMS_PROTO_AUTO: i32 = 0;
/// Protocol constant for MMS over TCP (`MMS_PROTO_TCP`).
pub const MMS_PROTO_TCP: i32 = 1;
/// Protocol constant for MMS over UDP (`MMS_PROTO_UDP`).
pub const MMS_PROTO_UDP: i32 = 2;
/// Protocol constant for MMS over HTTP (`MMS_PROTO_HTTP`).
pub const MMS_PROTO_HTTP: i32 = 3;

/// Typed representation of the MMS transport protocol (`MMS_PROTO_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum MmsProto {
    #[default]
    Auto = MMS_PROTO_AUTO,
    Tcp = MMS_PROTO_TCP,
    Udp = MMS_PROTO_UDP,
    Http = MMS_PROTO_HTTP,
}

impl MmsProto {
    /// Converts a raw `i_proto` integer into `MmsProto`.
    pub const fn from_i32(raw: i32) -> Option<Self> {
        match raw {
            MMS_PROTO_AUTO => Some(Self::Auto),
            MMS_PROTO_TCP => Some(Self::Tcp),
            MMS_PROTO_UDP => Some(Self::Udp),
            MMS_PROTO_HTTP => Some(Self::Http),
            _ => None,
        }
    }

    /// Returns the raw `i_proto` integer constant.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

/// VLC module subcategory (`SUBCAT_INPUT_ACCESS`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MmsSubcategory {
    InputAccess,
}

/// Kind of option declared in the VLC module descriptor.
#[derive(Debug, Clone, PartialEq)]
pub enum MmsOptionKind {
    Integer { default: i64 },
    Bool { default: bool },
    ObsoleteString,
}

/// Metadata for a single module configuration option.
#[derive(Debug, Clone, PartialEq)]
pub struct MmsOptionDescriptor {
    pub name: &'static str,
    pub kind: MmsOptionKind,
    pub short_text: Option<&'static str>,
    pub long_text: Option<&'static str>,
}

/// Full module descriptor mirroring `vlc_module_begin() ... vlc_module_end()`.
#[derive(Debug, Clone, PartialEq)]
pub struct MmsModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub subcategory: MmsSubcategory,
    pub shortcuts: &'static [&'static str],
    pub options: [MmsOptionDescriptor; 4],
}

/// Returns the static module descriptor equivalent to the `vlc_module_begin()` block in `mms.c`.
pub const fn mms_module_descriptor() -> MmsModuleDescriptor {
    MmsModuleDescriptor {
        shortname: MMS_SHORTNAME,
        description: MMS_DESCRIPTION,
        capability: MMS_CAPABILITY,
        score: MMS_CAPABILITY_SCORE,
        subcategory: MmsSubcategory::InputAccess,
        shortcuts: &MMS_SHORTCUTS,
        options: [
            MmsOptionDescriptor {
                name: MMS_CFG_TIMEOUT,
                kind: MmsOptionKind::Integer {
                    default: MMS_CFG_TIMEOUT_DEFAULT_MS,
                },
                short_text: Some(TIMEOUT_TEXT),
                long_text: Some(TIMEOUT_LONGTEXT),
            },
            MmsOptionDescriptor {
                name: MMS_CFG_ALL,
                kind: MmsOptionKind::Bool {
                    default: MMS_CFG_ALL_DEFAULT,
                },
                short_text: Some(ALL_TEXT),
                long_text: Some(ALL_LONGTEXT),
            },
            MmsOptionDescriptor {
                name: MMS_CFG_MAXBITRATE,
                kind: MmsOptionKind::Integer {
                    default: MMS_CFG_MAXBITRATE_DEFAULT,
                },
                short_text: Some(BITRATE_TEXT),
                long_text: Some(BITRATE_LONGTEXT),
            },
            MmsOptionDescriptor {
                name: MMS_CFG_OBSOLETE_PROXY,
                kind: MmsOptionKind::ObsoleteString,
                short_text: None,
                long_text: None,
            },
        ],
    }
}

/// Runtime MMS access configuration variables initialized from module defaults.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MmsConfig {
    pub timeout_ms: i64,
    pub all_streams: bool,
    pub max_bitrate: i64,
}

impl Default for MmsConfig {
    fn default() -> Self {
        Self {
            timeout_ms: MMS_CFG_TIMEOUT_DEFAULT_MS,
            all_streams: MMS_CFG_ALL_DEFAULT,
            max_bitrate: MMS_CFG_MAXBITRATE_DEFAULT,
        }
    }
}

impl MmsConfig {
    /// Returns the timeout converted to a `VlcTick` duration.
    pub const fn timeout_tick(&self) -> VlcTick {
        vlc_tick_from_ms(self.timeout_ms)
    }

    /// Reads one of the module's configuration variables as a `VlcValue`.
    pub fn get_var(&self, name: &str) -> VlcResult<VlcValue> {
        match name {
            MMS_CFG_TIMEOUT => Ok(VlcValue::Int(self.timeout_ms)),
            MMS_CFG_ALL => Ok(VlcValue::Bool(self.all_streams)),
            MMS_CFG_MAXBITRATE => Ok(VlcValue::Int(self.max_bitrate)),
            MMS_CFG_OBSOLETE_PROXY => Err(VlcError::NoVar),
            _ => Err(VlcError::NoVar),
        }
    }

    /// Updates one of the module's configuration variables from a `VlcValue`.
    pub fn set_var(&mut self, name: &str, value: VlcValue) -> VlcResult<()> {
        match (name, value) {
            (MMS_CFG_TIMEOUT, VlcValue::Int(v)) => {
                self.timeout_ms = v;
                Ok(())
            }
            (MMS_CFG_ALL, VlcValue::Bool(v)) => {
                self.all_streams = v;
                Ok(())
            }
            (MMS_CFG_MAXBITRATE, VlcValue::Int(v)) => {
                self.max_bitrate = v;
                Ok(())
            }
            (MMS_CFG_TIMEOUT | MMS_CFG_ALL | MMS_CFG_MAXBITRATE, _) => Err(VlcError::BadVar),
            _ => Err(VlcError::NoVar),
        }
    }
}

/// Private state prefix (`access_sys_t` in `mms.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AccessSys {
    pub i_proto: i32,
}

impl AccessSys {
    /// Creates an `AccessSys` from a typed `MmsProto`.
    pub const fn new(proto: MmsProto) -> Self {
        Self {
            i_proto: proto.as_i32(),
        }
    }

    /// Creates an `AccessSys` from a raw `i_proto` value.
    pub const fn from_raw(i_proto: i32) -> Self {
        Self { i_proto }
    }

    /// Returns the typed `MmsProto` if `i_proto` is a known protocol constant.
    pub const fn proto(&self) -> Option<MmsProto> {
        MmsProto::from_i32(self.i_proto)
    }
}

/// Stream/access object state passed to `open` and `close` (`stream_t` subset used by `mms.c`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MmsStream {
    pub psz_name: String,
    pub p_sys: Option<AccessSys>,
    pub config: MmsConfig,
}

impl MmsStream {
    /// Constructs a new `MmsStream` with the given access scheme/name (`psz_name`).
    pub fn new(psz_name: impl Into<String>) -> Self {
        Self {
            psz_name: psz_name.into(),
            p_sys: None,
            config: MmsConfig::default(),
        }
    }
}

/// Protocol selection route derived from `p_access->psz_name`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MmsSchemeRoute {
    /// Explicit `mmsu` or `mmst`: call `MMSTUOpen` only.
    TuOnly,
    /// Explicit `mmsh`: call `MMSHOpen` only.
    HttpOnly,
    /// Generic `mms` (or unrecognized name): try `MMSTUOpen`, then fall back to `MMSHOpen`.
    AutoTryTuThenHttp,
}

/// Determines the open route from `psz_name`, matching the `strncmp(..., 4)` checks in `mms.c`.
pub fn select_mms_route(psz_name: &str) -> MmsSchemeRoute {
    if psz_name.starts_with("mmsu") || psz_name.starts_with("mmst") {
        MmsSchemeRoute::TuOnly
    } else if psz_name.starts_with("mmsh") {
        MmsSchemeRoute::HttpOnly
    } else {
        MmsSchemeRoute::AutoTryTuThenHttp
    }
}

/// Backend interface providing the `MMSTU*` and `MMSH*` entry points declared in `mms.h`.
pub trait MmsTransportBackend {
    /// Opens an MMS over TCP/UDP stream (`MMSTUOpen`).
    fn mmstu_open(&mut self, access: &mut MmsStream) -> VlcResult<()>;
    /// Closes an MMS over TCP/UDP stream (`MMSTUClose`).
    fn mmstu_close(&mut self, access: &mut MmsStream);
    /// Opens an MMS over HTTP stream (`MMSHOpen`).
    fn mmsh_open(&mut self, access: &mut MmsStream) -> VlcResult<()>;
    /// Closes an MMS over HTTP stream (`MMSHClose`).
    fn mmsh_close(&mut self, access: &mut MmsStream);
}

/// Opens the MMS access stream, dispatching to `MMSTUOpen` and/or `MMSHOpen` per `Open()` in `mms.c`.
pub fn open<B: MmsTransportBackend + ?Sized>(
    access: &mut MmsStream,
    backend: &mut B,
) -> VlcResult<()> {
    match select_mms_route(&access.psz_name) {
        MmsSchemeRoute::TuOnly => backend.mmstu_open(access),
        MmsSchemeRoute::HttpOnly => backend.mmsh_open(access),
        MmsSchemeRoute::AutoTryTuThenHttp => {
            if backend.mmstu_open(access).is_err() {
                backend.mmsh_open(access)
            } else {
                Ok(())
            }
        }
    }
}

/// Closes the MMS access stream, dispatching based on `p_sys->i_proto` per `Close()` in `mms.c`.
pub fn close<B: MmsTransportBackend + ?Sized>(access: &mut MmsStream, backend: &mut B) {
    let Some(i_proto) = access.p_sys.as_ref().map(|sys| sys.i_proto) else {
        return;
    };

    if i_proto == MMS_PROTO_TCP || i_proto == MMS_PROTO_UDP {
        backend.mmstu_close(access);
    } else if i_proto == MMS_PROTO_HTTP {
        backend.mmsh_close(access);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockBackend {
        calls: Vec<&'static str>,
        fail_tu: bool,
        fail_http: bool,
    }

    impl MmsTransportBackend for MockBackend {
        fn mmstu_open(&mut self, access: &mut MmsStream) -> VlcResult<()> {
            self.calls.push("mmstu_open");
            if self.fail_tu {
                Err(VlcError::Generic("mmstu failed".into()))
            } else {
                access.p_sys = Some(AccessSys::new(MmsProto::Tcp));
                Ok(())
            }
        }

        fn mmstu_close(&mut self, access: &mut MmsStream) {
            self.calls.push("mmstu_close");
            access.p_sys = None;
        }

        fn mmsh_open(&mut self, access: &mut MmsStream) -> VlcResult<()> {
            self.calls.push("mmsh_open");
            if self.fail_http {
                Err(VlcError::Generic("mmsh failed".into()))
            } else {
                access.p_sys = Some(AccessSys::new(MmsProto::Http));
                Ok(())
            }
        }

        fn mmsh_close(&mut self, access: &mut MmsStream) {
            self.calls.push("mmsh_close");
            access.p_sys = None;
        }
    }

    #[test]
    fn module_descriptor_and_config_defaults() {
        let desc = mms_module_descriptor();
        assert_eq!(desc.shortname, "MMS");
        assert_eq!(desc.capability, "access");
        assert_eq!(desc.score, -1);
        assert_eq!(desc.shortcuts, &["mms", "mmsu", "mmst", "mmsh"]);
        assert_eq!(desc.options.len(), 4);
        assert_eq!(desc.options[3].name, "mmsh-proxy");
        assert_eq!(desc.options[3].kind, MmsOptionKind::ObsoleteString);

        let mut cfg = MmsConfig::default();
        assert_eq!(cfg.timeout_ms, 5000);
        assert_eq!(cfg.timeout_tick(), vlc_tick_from_ms(5000));
        assert!(!cfg.all_streams);
        assert_eq!(cfg.max_bitrate, 0);

        assert_eq!(cfg.get_var("mms-timeout"), Ok(VlcValue::Int(5000)));
        assert_eq!(cfg.get_var("mms-all"), Ok(VlcValue::Bool(false)));
        assert_eq!(cfg.get_var("mmsh-proxy"), Err(VlcError::NoVar));

        assert_eq!(cfg.set_var("mms-all", VlcValue::Bool(true)), Ok(()));
        assert_eq!(cfg.set_var("mms-maxbitrate", VlcValue::Int(128_000)), Ok(()));
        assert_eq!(cfg.set_var("mms-timeout", VlcValue::Bool(false)), Err(VlcError::BadVar));
        assert!(cfg.all_streams);
        assert_eq!(cfg.max_bitrate, 128_000);
    }

    #[test]
    fn open_explicit_schemes_do_not_fallback() {
        let mut backend = MockBackend {
            fail_tu: true,
            ..Default::default()
        };

        let mut mmsu = MmsStream::new("mmsu");
        assert!(open(&mut mmsu, &mut backend).is_err());
        assert_eq!(backend.calls, vec!["mmstu_open"]);

        backend.calls.clear();
        let mut mmst = MmsStream::new("mmst://host/stream");
        assert!(open(&mut mmst, &mut backend).is_err());
        assert_eq!(backend.calls, vec!["mmstu_open"]);

        backend.calls.clear();
        let mut mmsh = MmsStream::new("mmsh");
        assert!(open(&mut mmsh, &mut backend).is_ok());
        assert_eq!(backend.calls, vec!["mmsh_open"]);
        assert_eq!(
            mmsh.p_sys.and_then(|s| s.proto()),
            Some(MmsProto::Http)
        );
    }

    #[test]
    fn open_auto_scheme_falls_back_to_mmsh_on_failure() {
        let mut ok_backend = MockBackend::default();
        let mut stream_ok = MmsStream::new("mms");
        assert!(open(&mut stream_ok, &mut ok_backend).is_ok());
        assert_eq!(ok_backend.calls, vec!["mmstu_open"]);
        assert_eq!(
            stream_ok.p_sys.and_then(|s| s.proto()),
            Some(MmsProto::Tcp)
        );

        let mut fallback_backend = MockBackend {
            fail_tu: true,
            ..Default::default()
        };
        let mut stream_fb = MmsStream::new("mms");
        assert!(open(&mut stream_fb, &mut fallback_backend).is_ok());
        assert_eq!(fallback_backend.calls, vec!["mmstu_open", "mmsh_open"]);
        assert_eq!(
            stream_fb.p_sys.and_then(|s| s.proto()),
            Some(MmsProto::Http)
        );
    }

    #[test]
    fn close_dispatches_by_protocol() {
        let mut backend = MockBackend::default();

        let mut tcp_stream = MmsStream::new("mms");
        tcp_stream.p_sys = Some(AccessSys::from_raw(MMS_PROTO_TCP));
        close(&mut tcp_stream, &mut backend);

        let mut udp_stream = MmsStream::new("mmsu");
        udp_stream.p_sys = Some(AccessSys::from_raw(MMS_PROTO_UDP));
        close(&mut udp_stream, &mut backend);

        let mut http_stream = MmsStream::new("mmsh");
        http_stream.p_sys = Some(AccessSys::from_raw(MMS_PROTO_HTTP));
        close(&mut http_stream, &mut backend);

        let mut auto_stream = MmsStream::new("mms");
        auto_stream.p_sys = Some(AccessSys::from_raw(MMS_PROTO_AUTO));
        close(&mut auto_stream, &mut backend);

        let mut empty_stream = MmsStream::new("mms");
        close(&mut empty_stream, &mut backend);

        assert_eq!(
            backend.calls,
            vec!["mmstu_close", "mmstu_close", "mmsh_close"]
        );
    }
}
