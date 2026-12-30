//! Pure-Rust port of `videolan/vlc` `modules/services_discovery/bonjour.m`:
//! mDNS services discovery and renderer discovery module based on Bonjour.
//!
//! Upstream provenance:
//! - Original file: `modules/services_discovery/bonjour.m`
//! - Copyright (C) 2016-2026 VLC authors, VideoLAN and VideoLabs
//! - Authors: Felix Paul Kühne, Marvin Scholz
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use crate::prelude::*;

/// Module shortname matching `set_shortname("Bonjour")`.
pub const BONJOUR_MODULE_SHORTNAME: &str = "Bonjour";
/// Services discovery description matching `set_description("Bonjour Network Discovery")`.
pub const BONJOUR_SD_DESCRIPTION: &str = "Bonjour Network Discovery";
/// Renderer discovery description matching `set_description("Bonjour Renderer Discovery")`.
pub const BONJOUR_RD_DESCRIPTION: &str = "Bonjour Renderer Discovery";
/// Services discovery capability string.
pub const BONJOUR_SD_CAPABILITY: &str = "services_discovery";
/// Renderer discovery capability string.
pub const BONJOUR_RD_CAPABILITY: &str = "renderer_discovery";
/// Services discovery shortcuts.
pub const BONJOUR_SD_SHORTCUTS: &[&str] = &["mdns", "bonjour"];
/// Renderer discovery shortcuts.
pub const BONJOUR_RD_SHORTCUTS: &[&str] = &["mdns_renderer", "bonjour_renderer"];

/// Dictionary key constants matching `VLCBonjour*` `NSString *const` values.
pub const VLC_BONJOUR_PROTOCOL_NAME: &str = "VLCBonjourProtocolName";
pub const VLC_BONJOUR_PROTOCOL_SERVICE_NAME: &str = "VLCBonjourProtocolServiceName";
pub const VLC_BONJOUR_PROTOCOL_MODULES: &str = "VLCBonjourProtocolModules";
pub const VLC_BONJOUR_INPUT_TYPE: &str = "VLCBonjourInputType";
pub const VLC_BONJOUR_IS_RENDERER: &str = "VLCBonjourIsRenderer";
pub const VLC_BONJOUR_RENDERER_FLAGS: &str = "VLCBonjourRendererFlags";
pub const VLC_BONJOUR_RENDERER_DEMUX: &str = "VLCBonjourRendererDemux";

/// Chromecast `ca=` TXT capability bit for video support (`CHROMECAST_FLAG_VIDEO`).
pub const CHROMECAST_FLAG_VIDEO: u32 = 0x01;
/// Chromecast `ca=` TXT capability bit for audio support (`CHROMECAST_FLAG_AUDIO`).
pub const CHROMECAST_FLAG_AUDIO: u32 = 0x04;

/// VLC renderer capability bit for audio (`VLC_RENDERER_CAN_AUDIO`).
pub const VLC_RENDERER_CAN_AUDIO: u32 = 0x01;
/// VLC renderer capability bit for video (`VLC_RENDERER_CAN_VIDEO`).
pub const VLC_RENDERER_CAN_VIDEO: u32 = 0x02;

/// Default mDNS search domain used by `NSNetServiceBrowser`.
pub const BONJOUR_DEFAULT_DOMAIN: &str = "local.";
/// Default service resolution timeout in seconds (`[aNetService resolveWithTimeout:5.]`).
pub const BONJOUR_RESOLVE_TIMEOUT_SECS: f64 = 5.0;

/// Unset input duration sentinel (`INPUT_DURATION_UNSET`).
pub const INPUT_DURATION_UNSET: VlcTick = VLC_TICK_INVALID;

/// VLC services discovery category (`sd_category_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SdCategory {
    Lan,
}

/// VLC module subcategory (`vlc_subcat_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ModuleSubcategory {
    PlaylistSd,
    SoutRenderer,
}

/// Input item type (`enum input_item_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputItemType {
    #[default]
    Directory,
    Stream,
}

/// Input item network flag (`enum input_item_net_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InputItemNetType {
    Net,
    Unset,
}

/// Static module descriptor metadata for the Bonjour services/renderer discovery plugin.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct BonjourModuleDescriptor {
    pub shortname: &'static str,
    pub sd_description: &'static str,
    pub sd_subcategory: ModuleSubcategory,
    pub sd_capability: &'static str,
    pub sd_score: i32,
    pub sd_shortcuts: &'static [&'static str],
    pub sd_probe_name: &'static str,
    pub sd_probe_category: SdCategory,
    pub rd_description: &'static str,
    pub rd_subcategory: ModuleSubcategory,
    pub rd_capability: &'static str,
    pub rd_score: i32,
    pub rd_shortcuts: &'static [&'static str],
    pub rd_probe_name: &'static str,
}

/// Returns the static module descriptor mirroring `vlc_module_begin() ... vlc_module_end()`.
pub const fn module_descriptor() -> BonjourModuleDescriptor {
    BonjourModuleDescriptor {
        shortname: BONJOUR_MODULE_SHORTNAME,
        sd_description: BONJOUR_SD_DESCRIPTION,
        sd_subcategory: ModuleSubcategory::PlaylistSd,
        sd_capability: BONJOUR_SD_CAPABILITY,
        sd_score: 0,
        sd_shortcuts: BONJOUR_SD_SHORTCUTS,
        sd_probe_name: "Bonjour",
        sd_probe_category: SdCategory::Lan,
        rd_description: BONJOUR_RD_DESCRIPTION,
        rd_subcategory: ModuleSubcategory::SoutRenderer,
        rd_capability: BONJOUR_RD_CAPABILITY,
        rd_score: 0,
        rd_shortcuts: BONJOUR_RD_SHORTCUTS,
        rd_probe_name: "Bonjour_renderer",
    }
}

/// Protocol specification entry mirroring each `NSDictionary` in `VLCSupportedProtocols`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BonjourProtocolSpec {
    pub name: &'static str,
    pub service_name: &'static str,
    pub is_renderer: bool,
    pub input_type: InputItemType,
    pub modules: &'static [&'static str],
    pub renderer_flags: u32,
    pub renderer_demux: Option<&'static str>,
}

/// Returns the canonical table of Bonjour-discovered protocols from `startDiscovery`.
pub fn supported_protocols() -> Vec<BonjourProtocolSpec> {
    vec![
        BonjourProtocolSpec {
            name: "ftp",
            service_name: "_ftp._tcp.",
            is_renderer: false,
            input_type: InputItemType::Directory,
            modules: &["ftp"],
            renderer_flags: 0,
            renderer_demux: None,
        },
        BonjourProtocolSpec {
            name: "smb",
            service_name: "_smb._tcp.",
            is_renderer: false,
            input_type: InputItemType::Directory,
            modules: &["dsm", "smb2"],
            renderer_flags: 0,
            renderer_demux: None,
        },
        BonjourProtocolSpec {
            name: "nfs",
            service_name: "_nfs._tcp.",
            is_renderer: false,
            input_type: InputItemType::Directory,
            modules: &["nfs"],
            renderer_flags: 0,
            renderer_demux: None,
        },
        BonjourProtocolSpec {
            name: "sftp",
            service_name: "_sftp-ssh._tcp.",
            is_renderer: false,
            input_type: InputItemType::Directory,
            modules: &["sftp"],
            renderer_flags: 0,
            renderer_demux: None,
        },
        BonjourProtocolSpec {
            name: "webdav",
            service_name: "_webdav._tcp.",
            is_renderer: false,
            input_type: InputItemType::Directory,
            modules: &["webdav"],
            renderer_flags: 0,
            renderer_demux: None,
        },
        BonjourProtocolSpec {
            name: "webdavs",
            service_name: "_webdavs._tcp.",
            is_renderer: false,
            input_type: InputItemType::Directory,
            modules: &["webdavs"],
            renderer_flags: 0,
            renderer_demux: None,
        },
        BonjourProtocolSpec {
            name: "chromecast",
            service_name: "_googlecast._tcp.",
            is_renderer: true,
            input_type: InputItemType::Directory,
            modules: &[],
            renderer_flags: VLC_RENDERER_CAN_AUDIO,
            renderer_demux: Some("cc_demux"),
        },
        BonjourProtocolSpec {
            name: "ndi",
            service_name: "_ndi._tcp.",
            is_renderer: false,
            input_type: InputItemType::Stream,
            modules: &["noidea"],
            renderer_flags: 0,
            renderer_demux: None,
        },
    ]
}

/// Representation of a socket address payload (`NSData` containing `vlc_sockaddr`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ServiceAddress {
    Socket(SocketAddr),
    RawSockaddr(Vec<u8>),
}

/// Discovered mDNS service (`NSNetService` equivalent).
#[derive(Debug, Clone, PartialEq)]
pub struct NetService {
    pub name: String,
    pub service_type: String,
    pub domain: String,
    pub host_name: Option<String>,
    pub port: u16,
    pub addresses: Vec<ServiceAddress>,
    pub txt_record_data: Vec<u8>,
    pub resolve_timeout_secs: Option<f64>,
}

impl NetService {
    /// Creates an unresolved `NetService` entry with basic mDNS identity fields.
    pub fn new(
        name: impl Into<String>,
        service_type: impl Into<String>,
        domain: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            service_type: service_type.into(),
            domain: domain.into(),
            host_name: None,
            port: 0,
            addresses: Vec::new(),
            txt_record_data: Vec::new(),
            resolve_timeout_secs: None,
        }
    }

    /// Unique key identifying a service instance (`name`, `service_type`, `domain`).
    pub fn identity_key(&self) -> (&str, &str, &str) {
        (&self.name, &self.service_type, &self.domain)
    }
}

/// Active browser handle (`NSNetServiceBrowser` equivalent).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NetServiceBrowser {
    pub service_type: String,
    pub domain: String,
    pub active: bool,
    pub delegate_attached: bool,
}

impl NetServiceBrowser {
    /// Starts browsing for `service_type` in `domain` with delegate attached.
    pub fn search_for_services(service_type: impl Into<String>, domain: impl Into<String>) -> Self {
        Self {
            service_type: service_type.into(),
            domain: domain.into(),
            active: true,
            delegate_attached: true,
        }
    }

    /// Stops browsing and clears the delegate (preserving macOS 10.12 OpenRadar 28943305 workaround).
    pub fn stop(&mut self) {
        self.active = false;
        self.delegate_attached = false;
    }
}

/// Discovered VLC input item (`input_item_t` equivalent).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcInputItem {
    pub uri: String,
    pub name: String,
    pub item_type: InputItemType,
    pub duration: VlcTick,
    pub net_type: InputItemNetType,
}

/// Discovered VLC renderer item (`vlc_renderer_item_t` equivalent).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcRendererItem {
    pub renderer_type: String,
    pub name: String,
    pub uri: String,
    pub extra_uri: Option<String>,
    pub demux: String,
    pub icon_uri: String,
    pub flags: u32,
}

/// Unified handle stored in `_inputItemsForNetServices`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum DiscoveredItem {
    Input(VlcInputItem),
    Renderer(VlcRendererItem),
}

/// Log severity level matching `msg_Info`, `msg_Dbg`, and `msg_Warn`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DiscoveryLogLevel {
    Info,
    Debug,
    Warn,
}

/// Structured log entry emitted by discovery lifecycle methods.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DiscoveryLogEntry {
    pub level: DiscoveryLogLevel,
    pub message: String,
}

/// Formats a `SocketAddr` into an IP literal string (without port).
pub fn ip_address_as_string_from_socket_addr(addr: &SocketAddr) -> String {
    match addr.ip() {
        IpAddr::V4(v4) => v4.to_string(),
        IpAddr::V6(v6) => v6.to_string(),
    }
}

/// Formats a `ServiceAddress` into an IP literal string (`ipAddressAsStringForData` equivalent).
pub fn ip_address_as_string_for_address(addr: &ServiceAddress) -> VlcResult<Option<String>> {
    match addr {
        ServiceAddress::Socket(sock) => Ok(Some(ip_address_as_string_from_socket_addr(sock))),
        ServiceAddress::RawSockaddr(bytes) => ip_address_as_string_for_data(bytes),
    }
}

/// Converts raw `sockaddr` bytes (`vlc_sockaddr` `NSData`) to an IPv4 or IPv6 string.
///
/// Supports both BSD/macOS (`sa_len`, `sa_family`) and POSIX/Linux/Windows (`u16` `sa_family`)
/// `sockaddr_in` / `sockaddr_in6` layouts without `unsafe`.
pub fn ip_address_as_string_for_data(data: &[u8]) -> VlcResult<Option<String>> {
    if data.is_empty() {
        return Ok(None);
    }
    if data.len() < 4 {
        return Err(VlcError::InvalidArg("sockaddr buffer too short".to_string()));
    }

    const AF_INET: u16 = 2;
    const AF_INET6_LINUX: u16 = 10;
    const AF_INET6_WINDOWS: u16 = 23;
    const AF_INET6_DARWIN: u8 = 30;

    // Detect BSD/Darwin sockaddr layout (`sa_len` in byte 0, `sa_family` in byte 1)
    // vs POSIX/Linux/Windows (`u16` `sa_family` in bytes 0..2).
    let is_bsd_inet = data[0] == 16 && data[1] == AF_INET as u8;
    let is_bsd_inet6 = data[0] == 28 && data[1] == AF_INET6_DARWIN;
    let le_family = u16::from_le_bytes([data[0], data[1]]);

    if is_bsd_inet || le_family == AF_INET {
        if data.len() < 8 {
            return Err(VlcError::InvalidArg("sockaddr_in buffer too short".to_string()));
        }
        let ip = Ipv4Addr::new(data[4], data[5], data[6], data[7]);
        return Ok(Some(ip.to_string()));
    }

    if is_bsd_inet6 || le_family == AF_INET6_LINUX || le_family == AF_INET6_WINDOWS {
        if data.len() < 24 {
            return Err(VlcError::InvalidArg("sockaddr_in6 buffer too short".to_string()));
        }
        let mut octets = [0u8; 16];
        octets.copy_from_slice(&data[8..24]);
        let ip = Ipv6Addr::from(octets);
        return Ok(Some(ip.to_string()));
    }

    Err(VlcError::Unsupported(format!(
        "unsupported sockaddr family (header bytes: {:02x} {:02x})",
        data[0], data[1]
    )))
}

/// Parses DNS-SD TXT record wire data (`[len][key=value]...`) into key-value byte slices,
/// matching `[NSNetService dictionaryFromTXTRecordData:]`.
pub fn parse_txt_record_data(data: &[u8]) -> VlcResult<HashMap<String, Vec<u8>>> {
    let mut map = HashMap::new();
    let mut offset = 0;

    while offset < data.len() {
        let entry_len = data[offset] as usize;
        offset += 1;

        if entry_len == 0 {
            continue;
        }
        if offset + entry_len > data.len() {
            return Err(VlcError::InvalidArg(
                "truncated DNS-SD TXT record entry".to_string(),
            ));
        }

        let entry = &data[offset..offset + entry_len];
        offset += entry_len;

        if let Some(eq_pos) = entry.iter().position(|&b| b == b'=') {
            let key = String::from_utf8(entry[..eq_pos].to_vec())
                .map_err(|_| VlcError::InvalidArg("non-UTF-8 TXT record key".to_string()))?;
            let value = entry[eq_pos + 1..].to_vec();
            map.insert(key, value);
        } else {
            let key = String::from_utf8(entry.to_vec())
                .map_err(|_| VlcError::InvalidArg("non-UTF-8 TXT record key".to_string()))?;
            map.insert(key, Vec::new());
        }
    }

    Ok(map)
}

/// Builds a service URI matching `NSURLComponents` (`scheme`, `host`, `port`).
pub fn build_service_uri(scheme: &str, host: Option<&str>, port: u16) -> String {
    let mut uri = format!("{scheme}://");
    if let Some(h) = host {
        if !h.is_empty() {
            if h.contains(':') && !h.starts_with('[') {
                uri.push('[');
                uri.push_str(h);
                uri.push(']');
            } else {
                uri.push_str(h);
            }
        }
    }
    if port > 0 {
        uri.push(':');
        uri.push_str(&port.to_string());
    }
    uri
}

/// Discovery controller mirroring `VLCNetServiceDiscoveryController`.
#[derive(Debug, Clone)]
pub struct VlcNetServiceDiscoveryController {
    is_renderer_discovery: bool,
    available_modules: HashSet<String>,
    service_browsers: Vec<NetServiceBrowser>,
    raw_net_services: Vec<NetService>,
    resolved_net_services: Vec<NetService>,
    input_items_for_net_services: Vec<DiscoveredItem>,
    active_protocols: Vec<BonjourProtocolSpec>,
    active_input_items: Vec<VlcInputItem>,
    active_renderer_items: Vec<VlcRendererItem>,
    logs: Vec<DiscoveryLogEntry>,
}

impl VlcNetServiceDiscoveryController {
    /// Mirrors `initWithRendererDiscoveryObject:`.
    pub fn new_renderer_discovery() -> Self {
        Self {
            is_renderer_discovery: true,
            available_modules: HashSet::new(),
            service_browsers: Vec::new(),
            raw_net_services: Vec::new(),
            resolved_net_services: Vec::new(),
            input_items_for_net_services: Vec::new(),
            active_protocols: Vec::new(),
            active_input_items: Vec::new(),
            active_renderer_items: Vec::new(),
            logs: Vec::new(),
        }
    }

    /// Mirrors `initWithServicesDiscoveryObject:`.
    pub fn new_services_discovery<I, S>(available_modules: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            is_renderer_discovery: false,
            available_modules: available_modules.into_iter().map(Into::into).collect(),
            service_browsers: Vec::new(),
            raw_net_services: Vec::new(),
            resolved_net_services: Vec::new(),
            input_items_for_net_services: Vec::new(),
            active_protocols: Vec::new(),
            active_input_items: Vec::new(),
            active_renderer_items: Vec::new(),
            logs: Vec::new(),
        }
    }

    /// Returns whether this controller runs in renderer discovery mode (`isRendererDiscovery`).
    pub fn is_renderer_discovery(&self) -> bool {
        self.is_renderer_discovery
    }

    /// Returns all active `NetServiceBrowser` instances.
    pub fn service_browsers(&self) -> &[NetServiceBrowser] {
        &self.service_browsers
    }

    /// Returns protocols actively being discovered.
    pub fn active_protocols(&self) -> &[BonjourProtocolSpec] {
        &self.active_protocols
    }

    /// Returns unresolved services currently awaiting resolution.
    pub fn raw_net_services(&self) -> &[NetService] {
        &self.raw_net_services
    }

    /// Returns successfully resolved services.
    pub fn resolved_net_services(&self) -> &[NetService] {
        &self.resolved_net_services
    }

    /// Returns currently registered input items (`services_discovery_AddItem` state).
    pub fn active_input_items(&self) -> &[VlcInputItem] {
        &self.active_input_items
    }

    /// Returns currently registered renderer items (`vlc_rd_add_item` state).
    pub fn active_renderer_items(&self) -> &[VlcRendererItem] {
        &self.active_renderer_items
    }

    /// Returns accumulated diagnostic log messages.
    pub fn logs(&self) -> &[DiscoveryLogEntry] {
        &self.logs
    }

    fn log(&mut self, level: DiscoveryLogLevel, message: impl Into<String>) {
        self.logs.push(DiscoveryLogEntry {
            level,
            message: message.into(),
        });
    }

    fn module_exists(&self, name: &str) -> bool {
        self.available_modules.contains(name)
    }

    /// Mirrors `- (void)startDiscovery`.
    pub fn start_discovery(&mut self) {
        self.raw_net_services.clear();
        self.resolved_net_services.clear();
        self.input_items_for_net_services.clear();

        let mut discoverers = Vec::new();
        let mut protocols = Vec::new();

        self.log(DiscoveryLogLevel::Info, "starting discovery");

        for protocol in supported_protocols() {
            if !self.is_renderer_discovery {
                let can_handle = protocol.modules.iter().any(|name| self.module_exists(name));
                if !can_handle {
                    self.log(
                        DiscoveryLogLevel::Debug,
                        format!("no module to handle {}, skipping", protocol.name),
                    );
                    continue;
                }
            }

            if protocol.is_renderer != self.is_renderer_discovery {
                self.log(
                    DiscoveryLogLevel::Debug,
                    format!(
                        "{} does not match current discovery mode, skipping",
                        protocol.name
                    ),
                );
                continue;
            }

            self.log(
                DiscoveryLogLevel::Debug,
                format!("starting discovery for type {}", protocol.service_name),
            );
            let browser =
                NetServiceBrowser::search_for_services(protocol.service_name, BONJOUR_DEFAULT_DOMAIN);
            discoverers.push(browser);
            protocols.push(protocol);
        }

        self.service_browsers = discoverers;
        self.active_protocols = protocols;
    }

    fn remove_discovered_item(&mut self, item: DiscoveredItem) {
        match item {
            DiscoveredItem::Renderer(renderer) => self.remove_raw_renderer_item(&renderer),
            DiscoveredItem::Input(input) => self.remove_raw_input_item(&input),
        }
    }

    /// Mirrors `- (void)stopDiscovery`.
    pub fn stop_discovery(&mut self) {
        for browser in &mut self.service_browsers {
            browser.stop();
        }

        let pending_items: Vec<DiscoveredItem> =
            self.input_items_for_net_services.drain(..).collect();
        for item in pending_items {
            self.remove_discovered_item(item);
        }

        self.resolved_net_services.clear();
        self.log(DiscoveryLogLevel::Info, "stopped discovery");
    }

    /// Mirrors `netServiceBrowser:didFindService:moreComing:`.
    pub fn did_find_service(&mut self, mut service: NetService, _more_coming: bool) {
        self.log(
            DiscoveryLogLevel::Debug,
            format!(
                "service found: {} ({}), resolving",
                service.name, service.service_type
            ),
        );
        service.resolve_timeout_secs = Some(BONJOUR_RESOLVE_TIMEOUT_SECS);
        self.raw_net_services.push(service);
    }

    /// Mirrors `netServiceBrowser:didRemoveService:moreComing:`.
    pub fn did_remove_service(&mut self, service: &NetService, _more_coming: bool) {
        self.log(
            DiscoveryLogLevel::Debug,
            format!(
                "service disappeared: {} ({}), removing",
                service.name, service.service_type
            ),
        );

        let key = service.identity_key();
        self.raw_net_services
            .retain(|candidate| candidate.identity_key() != key);

        if let Some(index) = self
            .resolved_net_services
            .iter()
            .position(|candidate| candidate.identity_key() == key)
        {
            self.resolved_net_services.remove(index);
            let removed = self.input_items_for_net_services.remove(index);
            self.remove_discovered_item(removed);
        }
    }

    /// Mirrors `netServiceDidResolveAddress:`.
    pub fn did_resolve_address(&mut self, service: NetService) -> VlcResult<()> {
        self.log(
            DiscoveryLogLevel::Debug,
            format!("service resolved: {}", service.name),
        );

        let key = service.identity_key();
        let already_resolved = self
            .resolved_net_services
            .iter()
            .any(|existing| existing.identity_key() == key);

        if !already_resolved {
            let mut matched_protocol: Option<&str> = None;
            let mut input_type = InputItemType::Directory;

            for protocol_def in &self.active_protocols {
                if service.service_type == protocol_def.service_name {
                    matched_protocol = Some(protocol_def.name);
                    input_type = protocol_def.input_type;
                }
            }

            if let Some(protocol) = matched_protocol {
                if self.is_renderer_discovery {
                    self.add_resolved_renderer_item(service.clone(), protocol)?;
                } else {
                    self.add_resolved_input_item(service.clone(), protocol, input_type)?;
                }
            } else {
                return Err(VlcError::NotFound(format!(
                    "no active protocol definition for service type {}",
                    service.service_type
                )));
            }
        }

        self.raw_net_services
            .retain(|candidate| candidate.identity_key() != key);
        Ok(())
    }

    /// Mirrors `netService:didNotResolve:`.
    pub fn did_not_resolve(&mut self, service: &NetService, error_code: i32) {
        self.log(
            DiscoveryLogLevel::Warn,
            format!(
                "service resolution failed: {} (code {}), removing",
                service.name, error_code
            ),
        );
        let key = service.identity_key();
        self.raw_net_services
            .retain(|candidate| candidate.identity_key() != key);
    }

    /// Mirrors `- (void)addResolvedRendererItem:withProtocol:`.
    fn add_resolved_renderer_item(
        &mut self,
        net_service: NetService,
        protocol: &str,
    ) -> VlcResult<()> {
        let uri = build_service_uri(protocol, net_service.host_name.as_deref(), net_service.port);
        let txt_dict = parse_txt_record_data(&net_service.txt_record_data)?;
        let mut display_name = net_service.name.clone();
        let mut renderer_flags: u32 = 0;

        if net_service.service_type == "_googlecast._tcp." {
            if let Some(flags_data) = txt_dict.get("ca") {
                let flags_string = String::from_utf8_lossy(flags_data);
                let flags = flags_string.trim().parse::<u32>().unwrap_or(0);

                if (flags & CHROMECAST_FLAG_VIDEO) != 0 {
                    renderer_flags |= VLC_RENDERER_CAN_VIDEO;
                }
                if (flags & CHROMECAST_FLAG_AUDIO) != 0 {
                    renderer_flags |= VLC_RENDERER_CAN_AUDIO;
                }
            }

            if let (Some(model_data), Some(name_data)) = (txt_dict.get("md"), txt_dict.get("fn")) {
                let model = String::from_utf8_lossy(model_data);
                let name = String::from_utf8_lossy(name_data);
                display_name = format!("{name} ({model})");
            }
        }

        let extra_uri = if (renderer_flags & VLC_RENDERER_CAN_VIDEO) != 0 {
            None
        } else {
            Some("no-video".to_string())
        };

        let renderer_item = VlcRendererItem {
            renderer_type: "chromecast".to_string(),
            name: display_name,
            uri,
            extra_uri,
            demux: "cc_demux".to_string(),
            icon_uri: String::new(),
            flags: renderer_flags,
        };

        self.active_renderer_items.push(renderer_item.clone());
        self.input_items_for_net_services
            .push(DiscoveredItem::Renderer(renderer_item));
        self.resolved_net_services.push(net_service);
        Ok(())
    }

    /// Mirrors `- (void)removeRawRendererItem:`.
    fn remove_raw_renderer_item(&mut self, item: &VlcRendererItem) {
        if let Some(pos) = self.active_renderer_items.iter().position(|x| x == item) {
            self.active_renderer_items.remove(pos);
        }
    }

    /// Mirrors `- (void)addResolvedInputItem:withProtocol:inputType:`.
    fn add_resolved_input_item(
        &mut self,
        net_service: NetService,
        protocol: &str,
        input_type: InputItemType,
    ) -> VlcResult<()> {
        let mut host = net_service.host_name.clone();

        if protocol == "smb" {
            if let Some(first_addr) = net_service.addresses.first() {
                host = ip_address_as_string_for_address(first_addr)?;
            }
        }

        let uri = build_service_uri(protocol, host.as_deref(), net_service.port);

        let input_item = match input_type {
            InputItemType::Stream => VlcInputItem {
                uri,
                name: net_service.name.clone(),
                item_type: InputItemType::Stream,
                duration: INPUT_DURATION_UNSET,
                net_type: InputItemNetType::Unset,
            },
            InputItemType::Directory => VlcInputItem {
                uri,
                name: net_service.name.clone(),
                item_type: InputItemType::Directory,
                duration: INPUT_DURATION_UNSET,
                net_type: InputItemNetType::Net,
            },
        };

        self.active_input_items.push(input_item.clone());
        self.input_items_for_net_services
            .push(DiscoveredItem::Input(input_item));
        self.resolved_net_services.push(net_service);
        Ok(())
    }

    /// Mirrors `- (void)removeRawInputItem:`.
    fn remove_raw_input_item(&mut self, item: &VlcInputItem) {
        if let Some(pos) = self.active_input_items.iter().position(|x| x == item) {
            self.active_input_items.remove(pos);
        }
    }
}

/// Services discovery private state (`services_discovery_sys_t`).
#[derive(Debug, Clone)]
pub struct ServicesDiscoverySys {
    pub description: &'static str,
    pub discovery_controller: VlcNetServiceDiscoveryController,
}

/// Renderer discovery private state (`struct vlc_renderer_discovery_sys`).
#[derive(Debug, Clone)]
pub struct VlcRendererDiscoverySys {
    pub discovery_controller: VlcNetServiceDiscoveryController,
}

/// Opens the Bonjour services discovery module (`OpenSD`).
pub fn open_sd<I, S>(available_modules: I) -> VlcResult<ServicesDiscoverySys>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let mut discovery_controller =
        VlcNetServiceDiscoveryController::new_services_discovery(available_modules);
    discovery_controller.start_discovery();
    Ok(ServicesDiscoverySys {
        description: BONJOUR_SD_DESCRIPTION,
        discovery_controller,
    })
}

/// Closes the Bonjour services discovery module (`CloseSD`).
pub fn close_sd(mut sys: ServicesDiscoverySys) {
    sys.discovery_controller.stop_discovery();
}

/// Opens the Bonjour renderer discovery module (`OpenRD`).
pub fn open_rd() -> VlcResult<VlcRendererDiscoverySys> {
    let mut discovery_controller = VlcNetServiceDiscoveryController::new_renderer_discovery();
    discovery_controller.start_discovery();
    Ok(VlcRendererDiscoverySys {
        discovery_controller,
    })
}

/// Closes the Bonjour renderer discovery module (`CloseRD`).
pub fn close_rd(mut sys: VlcRendererDiscoverySys) {
    sys.discovery_controller.stop_discovery();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{SocketAddrV4, SocketAddrV6};

    fn encode_txt(entries: &[&[u8]]) -> Vec<u8> {
        let mut out = Vec::new();
        for entry in entries {
            out.push(entry.len() as u8);
            out.extend_from_slice(entry);
        }
        out
    }

    #[test]
    fn test_protocol_catalog_and_sd_module_filtering() {
        let protocols = supported_protocols();
        assert_eq!(protocols.len(), 8);
        assert_eq!(module_descriptor().shortname, "Bonjour");

        let mut sd = open_sd(["dsm", "ftp"]).expect("open_sd should succeed");
        let active_names: Vec<&str> = sd
            .discovery_controller
            .active_protocols()
            .iter()
            .map(|p| p.name)
            .collect();
        assert_eq!(active_names, vec!["ftp", "smb"]);
        assert_eq!(sd.discovery_controller.service_browsers().len(), 2);
        assert!(sd.discovery_controller.service_browsers()[0].active);

        let mut smb = NetService::new("NAS Share", "_smb._tcp.", "local.");
        smb.host_name = Some("nas.local.".to_string());
        smb.port = 445;
        smb.addresses = vec![ServiceAddress::Socket(SocketAddr::V4(SocketAddrV4::new(
            Ipv4Addr::new(192, 168, 1, 50),
            445,
        )))];

        sd.discovery_controller.did_find_service(smb.clone(), false);
        assert_eq!(sd.discovery_controller.raw_net_services().len(), 1);

        sd.discovery_controller
            .did_resolve_address(smb.clone())
            .expect("resolve should succeed");
        assert!(sd.discovery_controller.raw_net_services().is_empty());
        assert_eq!(sd.discovery_controller.active_input_items().len(), 1);
        assert_eq!(
            sd.discovery_controller.active_input_items()[0].uri,
            "smb://192.168.1.50:445"
        );
        assert_eq!(
            sd.discovery_controller.active_input_items()[0].item_type,
            InputItemType::Directory
        );

        sd.discovery_controller.did_remove_service(&smb, false);
        assert!(sd.discovery_controller.active_input_items().is_empty());
        close_sd(sd);
    }

    #[test]
    fn test_chromecast_renderer_txt_and_flags() {
        let mut rd = open_rd().expect("open_rd should succeed");
        assert_eq!(rd.discovery_controller.active_protocols().len(), 1);
        assert_eq!(
            rd.discovery_controller.active_protocols()[0].name,
            "chromecast"
        );

        let mut cc_audio = NetService::new("Chromecast-Audio-1", "_googlecast._tcp.", "local.");
        cc_audio.host_name = Some("192.168.1.88".to_string());
        cc_audio.port = 8009;
        cc_audio.txt_record_data = encode_txt(&[
            b"md=Chromecast Audio",
            b"fn=Kitchen Speaker",
            b"ca=4",
        ]);

        rd.discovery_controller.did_find_service(cc_audio.clone(), false);
        rd.discovery_controller
            .did_resolve_address(cc_audio)
            .expect("chromecast resolve should succeed");

        let items = rd.discovery_controller.active_renderer_items();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "Kitchen Speaker (Chromecast Audio)");
        assert_eq!(items[0].uri, "chromecast://192.168.1.88:8009");
        assert_eq!(items[0].flags, VLC_RENDERER_CAN_AUDIO);
        assert_eq!(items[0].extra_uri.as_deref(), Some("no-video"));

        close_rd(rd);
    }

    #[test]
    fn test_sockaddr_data_formatting_ipv4_and_ipv6() {
        assert_eq!(ip_address_as_string_for_data(&[]).unwrap(), None);

        // Darwin sockaddr_in: sa_len=16, sa_family=AF_INET(2), port, 10.0.0.42
        let mut darwin_v4 = [0u8; 16];
        darwin_v4[0] = 16;
        darwin_v4[1] = 2;
        darwin_v4[4..8].copy_from_slice(&[10, 0, 0, 42]);
        assert_eq!(
            ip_address_as_string_for_data(&darwin_v4).unwrap(),
            Some("10.0.0.42".to_string())
        );

        // Darwin sockaddr_in6: sa_len=28, sa_family=AF_INET6(30), ::1
        let mut darwin_v6 = [0u8; 28];
        darwin_v6[0] = 28;
        darwin_v6[1] = 30;
        darwin_v6[8..24].copy_from_slice(&Ipv6Addr::LOCALHOST.octets());
        assert_eq!(
            ip_address_as_string_for_data(&darwin_v6).unwrap(),
            Some("::1".to_string())
        );

        let sock_v6 = ServiceAddress::Socket(SocketAddr::V6(SocketAddrV6::new(
            Ipv6Addr::LOCALHOST,
            8080,
            0,
            0,
        )));
        assert_eq!(
            ip_address_as_string_for_address(&sock_v6).unwrap(),
            Some("::1".to_string())
        );
    }

    #[test]
    fn test_ndi_stream_type_and_failed_resolution_cleanup() {
        let mut sd = open_sd(["noidea"]).expect("open_sd should succeed");
        let mut ndi = NetService::new("STUDIO-CAM1", "_ndi._tcp.", "local.");
        ndi.host_name = Some("fe80::1".to_string());
        ndi.port = 5961;

        sd.discovery_controller.did_find_service(ndi.clone(), true);
        sd.discovery_controller
            .did_resolve_address(ndi)
            .expect("ndi resolve should succeed");

        let items = sd.discovery_controller.active_input_items();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].item_type, InputItemType::Stream);
        assert_eq!(items[0].uri, "ndi://[fe80::1]:5961");

        let failed = NetService::new("Broken-NDI", "_ndi._tcp.", "local.");
        sd.discovery_controller.did_find_service(failed.clone(), false);
        assert_eq!(sd.discovery_controller.raw_net_services().len(), 1);
        sd.discovery_controller.did_not_resolve(&failed, -72000);
        assert!(sd.discovery_controller.raw_net_services().is_empty());

        close_sd(sd);
    }
}
