//! Pure-Rust port of `videolan/vlc` `modules/services_discovery/avahi.c`.
//!
//! Upstream provenance:
//! - File: `modules/services_discovery/avahi.c`
//! - Copyright (C) 2005-2009, 2016 VideoLAN and VLC authors
//! - Authors: Jon Lech Johansen, Jean-Baptiste Kempf
//! - License: GPL-2.0-or-later (`VLC_LICENSE_GPL_2_PLUS`)
//!
//! Implements Bonjour / Avahi mDNS services discovery (`avahi` / `mdns`) and
//! renderer discovery (`avahi_renderer` / `mdns_renderer`), including TXT
//! record parsing, IPv4/IPv6 URI formatting, Chromecast capability mapping,
//! browser/resolver/client event callbacks, and lifecycle management.

use std::collections::HashMap;
use std::fmt;
use std::net::{Ipv4Addr, Ipv6Addr};

use crate::prelude::*;

/// Module capability identifiers matching the upstream `vlc_module_begin` descriptor.
pub const MODULE_SHORTNAME: &str = "Avahi";
pub const SD_NAME: &str = "avahi";
pub const SD_DESCRIPTION: &str = "Zeroconf services";
pub const SD_LONGNAME: &str = "Zeroconf network services";
pub const SD_CATEGORY: &str = "SD_CAT_LAN";
pub const SD_SHORTCUTS: &[&str] = &["mdns", "avahi"];

pub const RD_NAME: &str = "avahi_renderer";
pub const RD_DESCRIPTION: &str = "Avahi Renderer Discovery";
pub const RD_LONGNAME: &str = "Avahi Zeroconf renderer Discovery";
pub const RD_SHORTCUTS: &[&str] = &["mdns_renderer", "avahi_renderer"];

/// Input item type flag for network items (`ITEM_NET`).
pub const ITEM_NET: u32 = 4;

/// Renderer capability bitflags (`VLC_RENDERER_CAN_*`).
pub const VLC_RENDERER_CAN_AUDIO: u32 = 0x01;
pub const VLC_RENDERER_CAN_VIDEO: u32 = 0x02;

/// Avahi unspecified interface index (`AVAHI_IF_UNSPEC`).
pub const AVAHI_IF_UNSPEC: AvahiIfIndex = -1;

/// Avahi disconnected client error code (`AVAHI_ERR_DISCONNECTED`).
pub const AVAHI_ERR_DISCONNECTED: i32 = -42;

/// Maximum buffer size for formatted Avahi addresses (`AVAHI_ADDRESS_STR_MAX`).
pub const AVAHI_ADDRESS_STR_MAX: usize = 46;

/// Avahi interface index (`AvahiIfIndex`).
pub type AvahiIfIndex = i32;

/// Avahi lookup result flags (`AvahiLookupResultFlags`).
pub type AvahiLookupResultFlags = u32;

/// Protocol descriptor entry corresponding to `protocols[]` in `avahi.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ProtocolSpec {
    pub protocol: &'static str,
    pub service_name: &'static str,
    pub is_renderer: bool,
}

/// Supported mDNS service types and their mapped VLC protocols/renderer roles.
pub const PROTOCOLS: &[ProtocolSpec] = &[
    ProtocolSpec {
        protocol: "ftp",
        service_name: "_ftp._tcp",
        is_renderer: false,
    },
    ProtocolSpec {
        protocol: "smb",
        service_name: "_smb._tcp",
        is_renderer: false,
    },
    ProtocolSpec {
        protocol: "nfs",
        service_name: "_nfs._tcp",
        is_renderer: false,
    },
    ProtocolSpec {
        protocol: "sftp",
        service_name: "_sftp-ssh._tcp",
        is_renderer: false,
    },
    ProtocolSpec {
        protocol: "webdav",
        service_name: "_webdav._tcp",
        is_renderer: false,
    },
    ProtocolSpec {
        protocol: "webdavs",
        service_name: "_webdavs._tcp",
        is_renderer: false,
    },
    ProtocolSpec {
        protocol: "rtsp",
        service_name: "_rtsp._tcp",
        is_renderer: false,
    },
    ProtocolSpec {
        protocol: "chromecast",
        service_name: "_googlecast._tcp",
        is_renderer: true,
    },
];

/// Avahi network protocol family (`AvahiProtocol`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvahiProtocol {
    #[default]
    Unspec,
    Inet,
    Inet6,
}

/// Avahi client connection state (`AvahiClientState`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AvahiClientState {
    Registering,
    Running,
    Collision,
    Failure,
    Connecting,
}

/// Avahi browser event (`AvahiBrowserEvent`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AvahiBrowserEvent {
    New,
    Remove,
    CacheExhausted,
    AllForNow,
    Failure,
}

/// Avahi service resolver event (`AvahiResolverEvent`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AvahiResolverEvent {
    Found,
    Failure,
}

/// Network address resolved by Avahi (`AvahiAddress`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub enum AvahiAddress {
    V4(Ipv4Addr),
    V6(Ipv6Addr),
}

impl fmt::Display for AvahiAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::V4(ip) => write!(f, "{ip}"),
            Self::V6(ip) => write!(f, "{ip}"),
        }
    }
}

impl AvahiAddress {
    /// Formats the address like `avahi_address_snprint`, respecting `AVAHI_ADDRESS_STR_MAX`.
    pub fn snprint(&self) -> Option<String> {
        let s = self.to_string();
        if s.len() < AVAHI_ADDRESS_STR_MAX {
            Some(s)
        } else {
            None
        }
    }
}

/// Entry in an Avahi TXT record string list (`AvahiStringList`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AvahiStringEntry {
    pub key: String,
    pub value: Option<String>,
}

/// Pure-Rust representation of `AvahiStringList`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AvahiStringList {
    entries: Vec<AvahiStringEntry>,
}

impl AvahiStringList {
    pub fn new() -> Self {
        Self::default()
    }

    /// Parses raw `"key=value"` or `"key"` TXT records into an `AvahiStringList`.
    pub fn from_txt_records<I, S>(records: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut entries = Vec::new();
        for rec in records {
            let s = rec.as_ref();
            if let Some((k, v)) = s.split_once('=') {
                entries.push(AvahiStringEntry {
                    key: k.to_string(),
                    value: Some(v.to_string()),
                });
            } else if !s.is_empty() {
                entries.push(AvahiStringEntry {
                    key: s.to_string(),
                    value: None,
                });
            }
        }
        Self { entries }
    }

    pub fn push(&mut self, key: impl Into<String>, value: Option<String>) {
        self.entries.push(AvahiStringEntry {
            key: key.into(),
            value,
        });
    }

    /// Mirrors `avahi_string_list_find` + `avahi_string_list_get_pair`.
    pub fn find_entry(&self, key: &str) -> Option<&AvahiStringEntry> {
        self.entries.iter().find(|entry| entry.key == key)
    }

    /// Mirrors `get_string_list_value(txt, key)` from `avahi.c`.
    pub fn get_value(&self, key: &str) -> Option<&str> {
        self.find_entry(key).and_then(|entry| entry.value.as_deref())
    }

    pub fn entries(&self) -> &[AvahiStringEntry] {
        &self.entries
    }
}

/// Discovered playlist input item (`input_item_t` created via `input_item_NewDirectory`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub item_type: u32,
    pub directory: bool,
}

impl InputItem {
    pub fn new_directory(uri: impl Into<String>, name: impl Into<String>, item_type: u32) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            item_type,
            directory: true,
        }
    }
}

/// Discovered renderer item (`vlc_renderer_item_t` created via `vlc_renderer_item_new`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RendererItem {
    pub protocol: String,
    pub name: String,
    pub uri: String,
    pub extra_uri: Option<String>,
    pub demux: Option<String>,
    pub icon_uri: Option<String>,
    pub flags: u32,
}

/// Tagged item stored in `services_name_to_input_item`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum DiscoveredItem {
    Input(InputItem),
    Renderer(RendererItem),
}

/// Service resolution request issued when `browse_callback` receives `AVAHI_BROWSER_NEW`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ResolveRequest {
    pub interface: AvahiIfIndex,
    pub protocol: AvahiProtocol,
    pub name: String,
    pub service_type: String,
    pub domain: String,
}

/// Diagnostic log severity matching `msg_Err` / `msg_Warn` / `msg_Dbg`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Error,
    Warning,
    Debug,
}

/// Diagnostic log message emitted by callbacks.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DiscoveryLog {
    pub level: LogLevel,
    pub message: String,
}

/// Events emitted to the host `services_discovery_t` / `vlc_renderer_discovery_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum DiscoveryEvent {
    AddInput(InputItem),
    RemoveInput(InputItem),
    AddRenderer(RendererItem),
    RemoveRenderer(RendererItem),
    ResolveRequested(ResolveRequest),
    PollQuit,
}

/// Avahi client state/error handle (`AvahiClient`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AvahiClient {
    pub errno: i32,
    pub connected: bool,
    pub browsers: Vec<String>,
}

impl Default for AvahiClient {
    fn default() -> Self {
        Self {
            errno: 0,
            connected: true,
            browsers: Vec::new(),
        }
    }
}

/// Avahi threaded poll state (`AvahiThreadedPoll`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AvahiThreadedPoll {
    pub running: bool,
    pub quit_requested: bool,
}

/// Module instance state mirroring `discovery_sys_t` in `avahi.c`.
#[derive(Debug, Clone)]
pub struct DiscoverySys {
    pub poll: Option<AvahiThreadedPoll>,
    pub client: Option<AvahiClient>,
    pub services_name_to_input_item: HashMap<String, DiscoveredItem>,
    pub description: Option<String>,
    pub renderer: bool,
    pub pending_resolves: Vec<ResolveRequest>,
    pub events: Vec<DiscoveryEvent>,
    pub logs: Vec<DiscoveryLog>,
}

impl DiscoverySys {
    fn new(renderer: bool, description: Option<&str>) -> Self {
        Self {
            poll: None,
            client: None,
            services_name_to_input_item: HashMap::new(),
            description: description.map(ToOwned::to_owned),
            renderer,
            pending_resolves: Vec::new(),
            events: Vec::new(),
            logs: Vec::new(),
        }
    }

    fn log(&mut self, level: LogLevel, message: impl Into<String>) {
        self.logs.push(DiscoveryLog {
            level,
            message: message.into(),
        });
    }
}

/// Looks up a service type (e.g. `"_smb._tcp"`) in `PROTOCOLS`.
pub fn find_protocol(service_type: &str) -> Option<&'static ProtocolSpec> {
    PROTOCOLS
        .iter()
        .find(|spec| spec.service_name == service_type)
}

/// Mirrors `get_string_list_value(AvahiStringList* txt, const char* key)`.
pub fn get_string_list_value<'a>(txt: &'a AvahiStringList, key: &str) -> Option<&'a str> {
    txt.get_value(key)
}

/// Parses an integer prefix with C `atoi` semantics (leading whitespace, optional sign, base-10 digits).
fn c_atoi(s: &str) -> i32 {
    let trimmed = s.trim_start();
    let mut chars = trimmed.chars().peekable();
    let mut sign: i64 = 1;
    if let Some(&ch) = chars.peek() {
        if ch == '-' {
            sign = -1;
            chars.next();
        } else if ch == '+' {
            chars.next();
        }
    }

    let mut acc: i64 = 0;
    for ch in chars {
        if let Some(d) = ch.to_digit(10) {
            acc = acc.saturating_mul(10).saturating_add(i64::from(d));
        } else {
            break;
        }
    }
    (sign * acc).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

/// Mirrors `add_renderer()` in `modules/services_discovery/avahi.c`.
pub fn add_renderer(
    protocol: &str,
    name: &str,
    addr: &str,
    port: u16,
    txt: &AvahiStringList,
    sys: &mut DiscoverySys,
) -> VlcResult<()> {
    let mut friendly_name: Option<String> = None;
    let mut icon_uri: Option<String> = None;
    let mut uri: Option<String> = None;
    let mut model: Option<String> = None;
    let mut demux: Option<String> = None;
    let mut extra_uri: Option<String> = None;
    let mut renderer_flags: u32 = 0;

    if protocol == "chromecast" {
        if let Some(ca_entry) = txt.find_entry("ca")
            && let Some(val) = ca_entry.value.as_deref()
        {
            let ca = c_atoi(val);
            if (ca & 0x01) != 0 {
                renderer_flags |= VLC_RENDERER_CAN_VIDEO;
            }
            if (ca & 0x04) != 0 {
                renderer_flags |= VLC_RENDERER_CAN_AUDIO;
            }
        }

        friendly_name = get_string_list_value(txt, "fn").map(ToOwned::to_owned);

        if let Some(icon_raw) = get_string_list_value(txt, "ic") {
            icon_uri = Some(format!("http://{addr}:8008{icon_raw}"));
        }

        model = get_string_list_value(txt, "md").map(ToOwned::to_owned);
        uri = Some(format!("{protocol}://{addr}:{port}"));

        extra_uri = if (renderer_flags & VLC_RENDERER_CAN_VIDEO) != 0 {
            None
        } else {
            Some("no-video".to_string())
        };
        demux = Some("cc_demux".to_string());
    }

    if let (Some(fn_str), Some(md_str)) = (&friendly_name, &model) {
        friendly_name = Some(format!("{fn_str} ({md_str})"));
    }

    let final_uri = uri.ok_or_else(|| {
        VlcError::InvalidArg(format!("unsupported renderer protocol '{protocol}'"))
    })?;

    let item = RendererItem {
        protocol: protocol.to_string(),
        name: friendly_name.unwrap_or_else(|| name.to_string()),
        uri: final_uri,
        extra_uri,
        demux,
        icon_uri,
        flags: renderer_flags,
    };

    sys.services_name_to_input_item
        .insert(name.to_string(), DiscoveredItem::Renderer(item.clone()));
    sys.events.push(DiscoveryEvent::AddRenderer(item));

    Ok(())
}

/// Mirrors `client_callback()` in `modules/services_discovery/avahi.c`.
pub fn client_callback(client: &AvahiClient, state: AvahiClientState, sys: &mut DiscoverySys) {
    if state == AvahiClientState::Failure && client.errno == AVAHI_ERR_DISCONNECTED {
        sys.log(LogLevel::Error, "avahi client disconnected");
        if let Some(poll) = sys.poll.as_mut() {
            poll.quit_requested = true;
            poll.running = false;
        }
        sys.events.push(DiscoveryEvent::PollQuit);
    }
}

/// Mirrors `resolve_callback()` in `modules/services_discovery/avahi.c`.
#[allow(clippy::too_many_arguments)]
pub fn resolve_callback(
    interface: AvahiIfIndex,
    protocol: AvahiProtocol,
    event: AvahiResolverEvent,
    name: &str,
    service_type: &str,
    domain: &str,
    host_name: Option<&str>,
    address: Option<&AvahiAddress>,
    port: u16,
    txt: Option<&AvahiStringList>,
    flags: AvahiLookupResultFlags,
    sys: &mut DiscoverySys,
) {
    let _ = (interface, host_name, flags);

    match event {
        AvahiResolverEvent::Failure => {
            sys.log(
                LogLevel::Warning,
                format!(
                    "failed to resolve service '{name}' of type '{service_type}' in domain '{domain}'"
                ),
            );
        }
        AvahiResolverEvent::Found => {
            sys.log(
                LogLevel::Debug,
                format!("service '{name}' of type '{service_type}' in domain '{domain}' port {port}"),
            );

            let Some(addr_str) = address.and_then(AvahiAddress::snprint) else {
                return;
            };

            let bracketed_v6 = if protocol == AvahiProtocol::Inet6 {
                Some(format!("[{addr_str}]"))
            } else {
                None
            };
            let addr_v4v6 = bracketed_v6.as_deref().unwrap_or(&addr_str);

            let Some(spec) = find_protocol(service_type) else {
                return;
            };

            if let Some(txt_list) = txt
                && spec.is_renderer
            {
                let _ = add_renderer(spec.protocol, name, addr_v4v6, port, txt_list, sys);
                return;
            }

            let path_entry = txt.and_then(|list| list.find_entry("path"));
            let uri = if let Some(entry) = path_entry {
                entry
                    .value
                    .as_deref()
                    .map(|path| format!("{}://{addr_v4v6}:{port}{path}", spec.protocol))
            } else {
                Some(format!("{}://{addr_v4v6}:{port}", spec.protocol))
            };

            if let Some(uri_str) = uri {
                let item = InputItem::new_directory(uri_str, name, ITEM_NET);
                sys.services_name_to_input_item
                    .insert(name.to_string(), DiscoveredItem::Input(item.clone()));
                sys.events.push(DiscoveryEvent::AddInput(item));
            }
        }
    }
}

/// Mirrors `browse_callback()` in `modules/services_discovery/avahi.c`.
#[allow(clippy::too_many_arguments)]
pub fn browse_callback(
    interface: AvahiIfIndex,
    protocol: AvahiProtocol,
    event: AvahiBrowserEvent,
    name: Option<&str>,
    service_type: &str,
    domain: &str,
    flags: AvahiLookupResultFlags,
    sys: &mut DiscoverySys,
) {
    let _ = flags;

    match event {
        AvahiBrowserEvent::New => {
            let Some(service_name) = name else {
                return;
            };
            let client_ok = sys.client.as_ref().is_some_and(|c| c.connected);
            if !client_ok {
                let errno = sys.client.as_ref().map_or(AVAHI_ERR_DISCONNECTED, |c| c.errno);
                sys.log(
                    LogLevel::Error,
                    format!("failed to resolve service '{service_name}': error {errno}"),
                );
                return;
            }

            let req = ResolveRequest {
                interface,
                protocol,
                name: service_name.to_string(),
                service_type: service_type.to_string(),
                domain: domain.to_string(),
            };
            sys.pending_resolves.push(req.clone());
            sys.events.push(DiscoveryEvent::ResolveRequested(req));
        }
        AvahiBrowserEvent::Remove => {
            let Some(service_name) = name else {
                return;
            };
            if service_name.is_empty() {
                return;
            }
            match sys.services_name_to_input_item.remove(service_name) {
                None => {
                    sys.log(
                        LogLevel::Error,
                        format!("failed to find service '{service_name}' in playlist"),
                    );
                }
                Some(DiscoveredItem::Renderer(item)) => {
                    sys.events.push(DiscoveryEvent::RemoveRenderer(item));
                }
                Some(DiscoveredItem::Input(item)) => {
                    sys.events.push(DiscoveryEvent::RemoveInput(item));
                }
            }
        }
        AvahiBrowserEvent::CacheExhausted
        | AvahiBrowserEvent::AllForNow
        | AvahiBrowserEvent::Failure => {}
    }
}

/// Mirrors `OpenCommon()` in `modules/services_discovery/avahi.c`.
fn open_common(sys: &mut DiscoverySys) -> VlcResult<()> {
    sys.services_name_to_input_item.clear();
    sys.poll = Some(AvahiThreadedPoll::default());

    let mut client = AvahiClient::default();
    for spec in PROTOCOLS {
        if spec.is_renderer != sys.renderer {
            continue;
        }
        client.browsers.push(spec.service_name.to_string());
    }
    sys.client = Some(client);

    if let Some(poll) = sys.poll.as_mut() {
        poll.running = true;
    }

    Ok(())
}

/// Mirrors `OpenSD()` in `modules/services_discovery/avahi.c`.
pub fn open_sd() -> VlcResult<DiscoverySys> {
    let mut sys = DiscoverySys::new(false, Some(SD_LONGNAME));
    if let Err(err) = open_common(&mut sys) {
        sys.services_name_to_input_item.clear();
        return Err(err);
    }
    Ok(sys)
}

/// Mirrors `OpenRD()` in `modules/services_discovery/avahi.c`.
pub fn open_rd() -> VlcResult<DiscoverySys> {
    let mut sys = DiscoverySys::new(true, None);
    if let Err(err) = open_common(&mut sys) {
        sys.services_name_to_input_item.clear();
        return Err(err);
    }
    Ok(sys)
}

/// Mirrors `CloseCommon()` in `modules/services_discovery/avahi.c`.
fn close_common(sys: &mut DiscoverySys) {
    if let Some(poll) = sys.poll.as_mut() {
        poll.running = false;
    }
    sys.client = None;
    sys.poll = None;
}

/// Mirrors `CloseSD()` in `modules/services_discovery/avahi.c`.
pub fn close_sd(mut sys: DiscoverySys) {
    close_common(&mut sys);
    sys.services_name_to_input_item.clear();
}

/// Mirrors `CloseRD()` in `modules/services_discovery/avahi.c`.
pub fn close_rd(mut sys: DiscoverySys) {
    close_common(&mut sys);
    sys.services_name_to_input_item.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_sd_and_rd_register_expected_browsers() {
        let sd = open_sd().expect("open_sd should succeed");
        assert!(!sd.renderer);
        assert_eq!(sd.description.as_deref(), Some(SD_LONGNAME));
        assert!(sd.poll.as_ref().is_some_and(|p| p.running));
        let sd_browsers = &sd.client.as_ref().expect("client exists").browsers;
        assert_eq!(
            sd_browsers,
            &[
                "_ftp._tcp",
                "_smb._tcp",
                "_nfs._tcp",
                "_sftp-ssh._tcp",
                "_webdav._tcp",
                "_webdavs._tcp",
                "_rtsp._tcp",
            ]
        );
        close_sd(sd);

        let rd = open_rd().expect("open_rd should succeed");
        assert!(rd.renderer);
        let rd_browsers = &rd.client.as_ref().expect("client exists").browsers;
        assert_eq!(rd_browsers, &["_googlecast._tcp"]);
        close_rd(rd);
    }

    #[test]
    fn resolve_service_with_ipv6_and_path_txt_builds_directory_item() {
        let mut sys = open_sd().expect("open_sd should succeed");
        let addr = AvahiAddress::V6("fe80::1".parse().expect("valid ipv6"));
        let txt = AvahiStringList::from_txt_records(["path=/media/movies"]);

        resolve_callback(
            AVAHI_IF_UNSPEC,
            AvahiProtocol::Inet6,
            AvahiResolverEvent::Found,
            "NAS Media",
            "_webdav._tcp",
            "local",
            Some("nas.local"),
            Some(&addr),
            8080,
            Some(&txt),
            0,
            &mut sys,
        );

        let item = match sys.services_name_to_input_item.get("NAS Media") {
            Some(DiscoveredItem::Input(item)) => item,
            other => panic!("expected input item, got {other:?}"),
        };
        assert_eq!(item.uri, "webdav://[fe80::1]:8080/media/movies");
        assert_eq!(item.item_type, ITEM_NET);
        assert!(item.directory);

        browse_callback(
            AVAHI_IF_UNSPEC,
            AvahiProtocol::Inet6,
            AvahiBrowserEvent::Remove,
            Some("NAS Media"),
            "_webdav._tcp",
            "local",
            0,
            &mut sys,
        );
        assert!(!sys.services_name_to_input_item.contains_key("NAS Media"));
        assert!(matches!(
            sys.events.last(),
            Some(DiscoveryEvent::RemoveInput(removed)) if removed.name == "NAS Media"
        ));
    }

    #[test]
    fn resolve_chromecast_parses_capabilities_friendly_name_model_and_icon() {
        let mut sys = open_rd().expect("open_rd should succeed");
        let addr = AvahiAddress::V4(Ipv4Addr::new(192, 168, 1, 50));
        let txt = AvahiStringList::from_txt_records([
            "ca=4",
            "fn=Kitchen Speaker",
            "md=Google Home Mini",
            "ic=/setup/icon.png",
        ]);

        resolve_callback(
            AVAHI_IF_UNSPEC,
            AvahiProtocol::Inet,
            AvahiResolverEvent::Found,
            "Google-Home-Mini-1234",
            "_googlecast._tcp",
            "local",
            Some("cast.local"),
            Some(&addr),
            8009,
            Some(&txt),
            0,
            &mut sys,
        );

        let renderer = match sys.services_name_to_input_item.get("Google-Home-Mini-1234") {
            Some(DiscoveredItem::Renderer(item)) => item,
            other => panic!("expected renderer item, got {other:?}"),
        };
        assert_eq!(renderer.protocol, "chromecast");
        assert_eq!(renderer.name, "Kitchen Speaker (Google Home Mini)");
        assert_eq!(renderer.uri, "chromecast://192.168.1.50:8009");
        assert_eq!(
            renderer.icon_uri.as_deref(),
            Some("http://192.168.1.50:8008/setup/icon.png")
        );
        assert_eq!(renderer.demux.as_deref(), Some("cc_demux"));
        assert_eq!(renderer.extra_uri.as_deref(), Some("no-video"));
        assert_eq!(renderer.flags, VLC_RENDERER_CAN_AUDIO);
    }

    #[test]
    fn client_disconnect_requests_poll_quit() {
        let mut sys = open_sd().expect("open_sd should succeed");
        let disconnected = AvahiClient {
            errno: AVAHI_ERR_DISCONNECTED,
            connected: false,
            browsers: Vec::new(),
        };

        client_callback(&disconnected, AvahiClientState::Failure, &mut sys);
        let poll = sys.poll.as_ref().expect("poll exists");
        assert!(poll.quit_requested);
        assert!(!poll.running);
        assert!(sys.events.contains(&DiscoveryEvent::PollQuit));
    }
}
