//! Pure-Rust port of `videolan/vlc` `modules/services_discovery/microdns.c`.
//!
//! Upstream provenance:
//! - Source: `modules/services_discovery/microdns.c` (Copyright © 2016 VLC authors,
//!   VideoLAN and VideoLabs; Authors: Steve Lhomme, Thomas Guillem)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Implements mDNS (DNS-SD) services discovery (`services_discovery`) and renderer
//! discovery (`renderer_discovery`) state management, protocol matching, resource
//! record (`SRV`/`A`/`AAAA`/`TXT`) parsing, URI construction, Chromecast TXT
//! capability decoding (`fn=`, `ca=`, `md=`, `ic=`), and item timeout eviction.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::prelude::*;

/// Configuration option prefix (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "sd-microdns-";

/// mDNS listen interval (`LISTEN_INTERVAL = 15s`).
pub const LISTEN_INTERVAL: VlcTick = vlc_tick_from_sec(15);

/// Item expiry timeout (`TIMEOUT = 3 * LISTEN_INTERVAL + 5s = 50s`).
pub const TIMEOUT: VlcTick = 3 * LISTEN_INTERVAL + vlc_tick_from_sec(5);

/// Standard mDNS IPv4 multicast address (`MDNS_ADDR_IPV4`).
pub const MDNS_ADDR_IPV4: &str = "224.0.0.251";

/// Standard mDNS UDP port (`MDNS_PORT`).
pub const MDNS_PORT: u16 = 5353;

/// Renderer capability flag: audio support (`VLC_RENDERER_CAN_AUDIO`).
pub const VLC_RENDERER_CAN_AUDIO: u32 = 0x0001;

/// Renderer capability flag: video support (`VLC_RENDERER_CAN_VIDEO`).
pub const VLC_RENDERER_CAN_VIDEO: u32 = 0x0002;

/// Unset input item duration sentinel (`INPUT_DURATION_UNSET`).
pub const INPUT_DURATION_UNSET: VlcTick = VLC_TICK_INVALID;

/// Module short name and descriptions.
pub const MODULE_SHORTNAME: &str = "mDNS";
pub const MODULE_DESCRIPTION_SD: &str = "mDNS Network Discovery";
pub const MODULE_DESCRIPTION_RD: &str = "mDNS Renderer Discovery";

/// Module shortcuts for services discovery and renderer discovery.
pub const SD_SHORTCUTS: &[&str] = &["mdns", "microdns"];
pub const RD_SHORTCUTS: &[&str] = &["mdns_renderer", "microdns_renderer"];

/// Input item classification (`enum input_item_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InputItemType {
    Directory,
    Stream,
}

/// Supported protocol descriptor matching `protocols[]` in `microdns.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ProtocolSpec {
    pub protocol: &'static str,
    pub service_name: &'static str,
    pub item_type: InputItemType,
    pub is_renderer: bool,
    pub renderer_flags: u32,
}

/// Built-in mDNS service protocols handled by VLC (`protocols[]`).
pub const PROTOCOLS: &[ProtocolSpec] = &[
    ProtocolSpec {
        protocol: "ftp",
        service_name: "_ftp._tcp.local",
        item_type: InputItemType::Directory,
        is_renderer: false,
        renderer_flags: 0,
    },
    ProtocolSpec {
        protocol: "smb",
        service_name: "_smb._tcp.local",
        item_type: InputItemType::Directory,
        is_renderer: false,
        renderer_flags: 0,
    },
    ProtocolSpec {
        protocol: "nfs",
        service_name: "_nfs._tcp.local",
        item_type: InputItemType::Directory,
        is_renderer: false,
        renderer_flags: 0,
    },
    ProtocolSpec {
        protocol: "sftp",
        service_name: "_sftp-ssh._tcp.local",
        item_type: InputItemType::Directory,
        is_renderer: false,
        renderer_flags: 0,
    },
    ProtocolSpec {
        protocol: "webdav",
        service_name: "_webdav._tcp.local",
        item_type: InputItemType::Directory,
        is_renderer: false,
        renderer_flags: 0,
    },
    ProtocolSpec {
        protocol: "webdavs",
        service_name: "_webdavs._tcp.local",
        item_type: InputItemType::Directory,
        is_renderer: false,
        renderer_flags: 0,
    },
    ProtocolSpec {
        protocol: "rtsp",
        service_name: "_rtsp._tcp.local",
        item_type: InputItemType::Directory,
        is_renderer: false,
        renderer_flags: 0,
    },
    ProtocolSpec {
        protocol: "chromecast",
        service_name: "_googlecast._tcp.local",
        item_type: InputItemType::Directory,
        is_renderer: true,
        renderer_flags: VLC_RENDERER_CAN_AUDIO,
    },
    ProtocolSpec {
        protocol: "ndi",
        service_name: "_ndi._tcp.local",
        item_type: InputItemType::Stream,
        is_renderer: false,
        renderer_flags: 0,
    },
];

/// DNS resource record type (`RR_*` from libmicrodns).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RrType {
    Ptr,
    Srv,
    Txt,
    A,
    Aaaa,
}

/// Payload carried by an `RrEntry`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum RrEntryData {
    Srv { port: u16 },
    A { addr_str: String },
    Aaaa { addr_str: String },
    Txt(Vec<String>),
    Ptr { domain: String },
}

/// Parsed DNS resource record (`struct rr_entry`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RrEntry {
    pub name: String,
    pub entry_type: RrType,
    pub data: RrEntryData,
}

/// Discovered playlist/input item (`input_item_t` projection).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub item_type: InputItemType,
    pub duration: VlcTick,
    pub is_net: bool,
}

/// Discovered renderer item (`vlc_renderer_item_t` projection).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RendererItem {
    pub type_name: String,
    pub name: String,
    pub uri: String,
    pub extra_uri: Option<String>,
    pub demux_filter: Option<String>,
    pub icon_uri: Option<String>,
    pub flags: u32,
}

/// Tracked item in `discovery_sys::items` (`struct item`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DiscoveredItem {
    pub uri: String,
    pub input_item: Option<InputItem>,
    pub renderer_item: Option<RendererItem>,
    pub last_seen: VlcTick,
}

/// Intermediate service record built by `parse_entries` (`struct srv`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SrvRecord {
    pub protocol: &'static str,
    pub device_name: String,
    pub port: u16,
    pub item_type: InputItemType,
    pub is_renderer: bool,
    pub renderer_model: Option<String>,
    pub renderer_icon: Option<String>,
    pub renderer_flags: u32,
}

/// Output of `parse_entries`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ParsedEntries {
    pub srvs: Vec<SrvRecord>,
    pub ip: String,
    pub is_ipv6: bool,
}

/// Discovery lifecycle events emitted by `DiscoverySys`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum DiscoveryEvent {
    AddInput(InputItem),
    RemoveInput { uri: String },
    AddRenderer(RendererItem),
    RemoveRenderer { uri: String },
    Error(String),
}

/// Format an mDNS status error message mirroring `print_error` / `mdns_strerror`.
pub fn format_mdns_error(what: &str, status: i32) -> String {
    let reason = match status {
        0 => "success".to_string(),
        -1 => "invalid argument".to_string(),
        -2 => "socket error".to_string(),
        -3 => "memory allocation failed".to_string(),
        -4 => "packet parse error".to_string(),
        _ => format!("unknown: {status}"),
    };
    format!("mDNS {what} error: {reason}")
}

/// Reverse string suffix comparison (`strrcmp` in `microdns.c`).
///
/// Returns `0` when `s1` ends with `s2`, `1` when `s2` is longer than `s1`,
/// or a non-zero difference otherwise.
pub fn strrcmp(s1: &str, s2: &str) -> i32 {
    let b1 = s1.as_bytes();
    let b2 = s2.as_bytes();
    if b2.len() > b1.len() {
        return 1;
    }
    let start = b1.len() - b2.len();
    for (&c1, &c2) in b1[start..].iter().zip(b2.iter()) {
        if c1 != c2 {
            return (c1 as i32) - (c2 as i32);
        }
    }
    0
}

/// Build a service URI (`create_uri` in `microdns.c`).
pub fn create_uri(protocol: &str, ip: &str, is_ipv6: bool, port: u16) -> String {
    if is_ipv6 {
        format!("{protocol}://[{ip}]:{port}")
    } else {
        format!("{protocol}://{ip}:{port}")
    }
}

/// Parse mDNS resource records into service records and host IP (`parse_entries`).
pub fn parse_entries(entries: &[RrEntry], is_renderer: bool) -> VlcResult<ParsedEntries> {
    let nb_srv_candidates = entries
        .iter()
        .filter(|e| e.entry_type == RrType::Srv)
        .count();
    if nb_srv_candidates == 0 {
        return Err(VlcError::Generic("no SRV entries found".to_string()));
    }

    let mut srvs: Vec<SrvRecord> = Vec::with_capacity(nb_srv_candidates);
    let mut active_srv_idx: Option<usize> = None;
    let mut ip: Option<String> = None;
    let mut is_ipv6 = false;

    for entry in entries {
        match (&entry.entry_type, &entry.data) {
            (RrType::Srv, RrEntryData::Srv { port }) => {
                for proto in PROTOCOLS {
                    if strrcmp(&entry.name, proto.service_name) == 0
                        && proto.is_renderer == is_renderer
                    {
                        let suffix_with_dot = proto.service_name.len() + 1;
                        let device_len = entry.name.len().saturating_sub(suffix_with_dot);
                        let device_name = entry
                            .name
                            .get(..device_len)
                            .unwrap_or("")
                            .to_string();
                        srvs.push(SrvRecord {
                            protocol: proto.protocol,
                            device_name,
                            port: *port,
                            item_type: proto.item_type,
                            is_renderer: proto.is_renderer,
                            renderer_model: None,
                            renderer_icon: None,
                            renderer_flags: proto.renderer_flags,
                        });
                        active_srv_idx = Some(srvs.len() - 1);
                        break;
                    }
                }
            }
            (RrType::A, RrEntryData::A { addr_str }) => {
                if ip.is_none() {
                    ip = Some(addr_str.clone());
                }
            }
            (RrType::Aaaa, RrEntryData::Aaaa { addr_str }) => {
                if ip.is_none() {
                    ip = Some(addr_str.clone());
                    is_ipv6 = true;
                }
            }
            (RrType::Txt, RrEntryData::Txt(txts)) => {
                if let Some(idx) = active_srv_idx {
                    let srv = &mut srvs[idx];
                    if srv.protocol == "chromecast" {
                        for txt in txts {
                            if let Some(val) = txt.strip_prefix("fn=") {
                                srv.device_name = val.to_string();
                            } else if let Some(val) = txt.strip_prefix("ca=") {
                                let ca = parse_c_atoi(val);
                                // 0x01 indicates video support; 0x04 indicates audio support.
                                if (ca & 0x01) != 0 {
                                    srv.renderer_flags |= VLC_RENDERER_CAN_VIDEO;
                                }
                                if (ca & 0x04) != 0 {
                                    srv.renderer_flags |= VLC_RENDERER_CAN_AUDIO;
                                }
                            } else if let Some(val) = txt.strip_prefix("md=") {
                                srv.renderer_model = Some(val.to_string());
                            } else if let Some(val) = txt.strip_prefix("ic=") {
                                srv.renderer_icon = Some(val.to_string());
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }

    let Some(resolved_ip) = ip else {
        return Err(VlcError::Generic("missing A/AAAA address record".to_string()));
    };
    if srvs.is_empty() {
        return Err(VlcError::Generic("no matching SRV entries".to_string()));
    }

    Ok(ParsedEntries {
        srvs,
        ip: resolved_ip,
        is_ipv6,
    })
}

/// Mimics C `atoi` leading-whitespace and optional-sign integer parsing for `ca=`.
fn parse_c_atoi(s: &str) -> i32 {
    let trimmed = s.trim_start();
    let mut chars = trimmed.chars().peekable();
    let neg = match chars.peek().copied() {
        Some('-') => {
            chars.next();
            true
        }
        Some('+') => {
            chars.next();
            false
        }
        _ => false,
    };
    let mut acc: i32 = 0;
    for ch in chars {
        if let Some(d) = ch.to_digit(10) {
            acc = acc.saturating_mul(10).saturating_add(d as i32);
        } else {
            break;
        }
    }
    if neg { acc.saturating_neg() } else { acc }
}

/// Core mDNS discovery state (`struct discovery_sys` in `microdns.c`).
#[derive(Debug)]
pub struct DiscoverySys {
    pub stop: Arc<AtomicBool>,
    pub is_renderer: bool,
    pub description: Option<&'static str>,
    pub service_names: Vec<&'static str>,
    pub items: Vec<DiscoveredItem>,
    pub events: Vec<DiscoveryEvent>,
    pub listen_interval_sec: i64,
}

impl DiscoverySys {
    /// Open services discovery instance (`OpenSD` + `OpenCommon(_, _, false)`).
    pub fn open_sd() -> VlcResult<Self> {
        let mut sys = Self::open_common(false)?;
        sys.description = Some(MODULE_DESCRIPTION_SD);
        Ok(sys)
    }

    /// Open renderer discovery instance (`OpenRD` + `OpenCommon(_, _, true)`).
    pub fn open_rd() -> VlcResult<Self> {
        let mut sys = Self::open_common(true)?;
        sys.description = Some(MODULE_DESCRIPTION_RD);
        Ok(sys)
    }

    /// Common open initialization (`OpenCommon` in `microdns.c`).
    pub fn open_common(is_renderer: bool) -> VlcResult<Self> {
        let service_names: Vec<&'static str> = PROTOCOLS
            .iter()
            .filter(|p| p.is_renderer == is_renderer)
            .map(|p| p.service_name)
            .collect();

        if service_names.is_empty() {
            return Err(VlcError::Generic("no services found".to_string()));
        }

        Ok(Self {
            stop: Arc::new(AtomicBool::new(false)),
            is_renderer,
            description: None,
            service_names,
            items: Vec::new(),
            events: Vec::new(),
            listen_interval_sec: sec_from_vlc_tick(LISTEN_INTERVAL),
        })
    }

    /// Drain recorded discovery events.
    pub fn take_events(&mut self) -> Vec<DiscoveryEvent> {
        std::mem::take(&mut self.events)
    }

    /// Check whether `uri` already exists; if so, refresh `last_seen` (`items_exists`).
    pub fn items_exists(&mut self, uri: &str, now: VlcTick) -> bool {
        for item in &mut self.items {
            if item.uri == uri {
                item.last_seen = now;
                return true;
            }
        }
        false
    }

    /// Add a newly discovered input item (`items_add_input`).
    pub fn items_add_input(
        &mut self,
        uri: String,
        name: &str,
        item_type: InputItemType,
        now: VlcTick,
    ) -> VlcResult<()> {
        let (duration, is_net) = match item_type {
            InputItemType::Stream => (INPUT_DURATION_UNSET, false),
            InputItemType::Directory => (INPUT_DURATION_UNSET, true),
        };
        let input_item = InputItem {
            uri: uri.clone(),
            name: name.to_string(),
            item_type,
            duration,
            is_net,
        };
        self.items.push(DiscoveredItem {
            uri,
            input_item: Some(input_item.clone()),
            renderer_item: None,
            last_seen: now,
        });
        self.events.push(DiscoveryEvent::AddInput(input_item));
        Ok(())
    }

    /// Add a newly discovered renderer item (`items_add_renderer`).
    pub fn items_add_renderer(
        &mut self,
        name: &str,
        uri: String,
        demux_filter: Option<&str>,
        icon_uri: Option<&str>,
        flags: u32,
        now: VlcTick,
    ) -> VlcResult<()> {
        let extra_uri = if (flags & VLC_RENDERER_CAN_VIDEO) != 0 {
            None
        } else {
            Some("no-video".to_string())
        };
        let renderer_item = RendererItem {
            type_name: "chromecast".to_string(),
            name: name.to_string(),
            uri: uri.clone(),
            extra_uri,
            demux_filter: demux_filter.map(str::to_string),
            icon_uri: icon_uri.map(str::to_string),
            flags,
        };
        self.items.push(DiscoveredItem {
            uri,
            input_item: None,
            renderer_item: Some(renderer_item.clone()),
            last_seen: now,
        });
        self.events.push(DiscoveryEvent::AddRenderer(renderer_item));
        Ok(())
    }

    /// Evict items not seen within `TIMEOUT` (`items_timeout`).
    pub fn items_timeout(&mut self, now: VlcTick) {
        let mut i = 0;
        while i < self.items.len() {
            if now - self.items[i].last_seen > TIMEOUT {
                let removed = self.items.remove(i);
                if removed.input_item.is_some() {
                    self.events
                        .push(DiscoveryEvent::RemoveInput { uri: removed.uri });
                } else {
                    self.events
                        .push(DiscoveryEvent::RemoveRenderer { uri: removed.uri });
                }
            } else {
                i += 1;
            }
        }
    }

    /// Remove all tracked items (`items_clear`).
    pub fn items_clear(&mut self) {
        self.items.clear();
    }

    /// Handle new mDNS entries for services discovery (`new_entries_sd_cb`).
    pub fn new_entries_sd_cb(&mut self, status: i32, entries: &[RrEntry], now: VlcTick) {
        if status < 0 {
            self.events
                .push(DiscoveryEvent::Error(format_mdns_error("entry callback", status)));
            return;
        }
        let Ok(parsed) = parse_entries(entries, false) else {
            return;
        };
        for srv in parsed.srvs {
            let uri = create_uri(srv.protocol, &parsed.ip, parsed.is_ipv6, srv.port);
            if self.items_exists(&uri, now) {
                continue;
            }
            let _ = self.items_add_input(uri, &srv.device_name, srv.item_type, now);
        }
    }

    /// Handle new mDNS entries for renderer discovery (`new_entries_rd_cb`).
    pub fn new_entries_rd_cb(&mut self, status: i32, entries: &[RrEntry], now: VlcTick) {
        if status < 0 {
            self.events
                .push(DiscoveryEvent::Error(format_mdns_error("entry callback", status)));
            return;
        }
        let Ok(parsed) = parse_entries(entries, true) else {
            return;
        };
        for mut srv in parsed.srvs {
            let uri = create_uri(srv.protocol, &parsed.ip, parsed.is_ipv6, srv.port);
            if self.items_exists(&uri, now) {
                continue;
            }
            let icon_uri = srv
                .renderer_icon
                .as_deref()
                .map(|ic| format!("http://{}:8008{ic}", parsed.ip));
            if let Some(model) = srv.renderer_model.take() {
                srv.device_name = format!("{} ({model})", srv.device_name);
            }
            let demux_filter = if srv.protocol == "chromecast" {
                Some("cc_demux")
            } else {
                None
            };
            let _ = self.items_add_renderer(
                &srv.device_name,
                uri,
                demux_filter,
                icon_uri.as_deref(),
                srv.renderer_flags,
                now,
            );
        }
    }

    /// Poll stop signal and run timeout eviction when continuing (`stop_sd_cb` / `stop_rd_cb`).
    pub fn stop_cb(&mut self, now: VlcTick) -> bool {
        if self.stop.load(Ordering::SeqCst) {
            true
        } else {
            self.items_timeout(now);
            false
        }
    }

    /// Request shutdown and clear cached items (`CleanCommon` / `CloseSD` / `CloseRD`).
    pub fn close(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.items_clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_strrcmp() {
        assert_eq!(LISTEN_INTERVAL, vlc_tick_from_sec(15));
        assert_eq!(TIMEOUT, vlc_tick_from_sec(50));
        assert_eq!(MDNS_PORT, 5353);
        assert_eq!(strrcmp("Living Room._smb._tcp.local", "_smb._tcp.local"), 0);
        assert_ne!(strrcmp("Living Room._ftp._tcp.local", "_smb._tcp.local"), 0);
        assert_eq!(strrcmp("short", "_smb._tcp.local"), 1);
    }

    #[test]
    fn create_uri_ipv4_and_ipv6() {
        assert_eq!(
            create_uri("smb", "192.168.1.42", false, 445),
            "smb://192.168.1.42:445"
        );
        assert_eq!(
            create_uri("rtsp", "fe80::1", true, 554),
            "rtsp://[fe80::1]:554"
        );
    }

    #[test]
    fn parse_entries_sd_and_rd_chromecast() {
        let sd_entries = vec![
            RrEntry {
                name: "NAS._smb._tcp.local".to_string(),
                entry_type: RrType::Srv,
                data: RrEntryData::Srv { port: 445 },
            },
            RrEntry {
                name: "nas.local".to_string(),
                entry_type: RrType::A,
                data: RrEntryData::A {
                    addr_str: "10.0.0.10".to_string(),
                },
            },
        ];
        let parsed_sd = parse_entries(&sd_entries, false).expect("SD entries should parse");
        assert_eq!(parsed_sd.ip, "10.0.0.10");
        assert!(!parsed_sd.is_ipv6);
        assert_eq!(parsed_sd.srvs.len(), 1);
        assert_eq!(parsed_sd.srvs[0].protocol, "smb");
        assert_eq!(parsed_sd.srvs[0].device_name, "NAS");
        assert_eq!(parsed_sd.srvs[0].port, 445);

        let rd_entries = vec![
            RrEntry {
                name: "Chromecast-1234._googlecast._tcp.local".to_string(),
                entry_type: RrType::Srv,
                data: RrEntryData::Srv { port: 8009 },
            },
            RrEntry {
                name: "Chromecast-1234._googlecast._tcp.local".to_string(),
                entry_type: RrType::Txt,
                data: RrEntryData::Txt(vec![
                    "fn=Living Room TV".to_string(),
                    "ca=5".to_string(),
                    "md=Chromecast Ultra".to_string(),
                    "ic=/setup/icon.png".to_string(),
                ]),
            },
            RrEntry {
                name: "chromecast.local".to_string(),
                entry_type: RrType::Aaaa,
                data: RrEntryData::Aaaa {
                    addr_str: "fe80::42".to_string(),
                },
            },
        ];
        let mut sys = DiscoverySys::open_rd().expect("RD open should succeed");
        sys.new_entries_rd_cb(0, &rd_entries, VLC_TICK_0);
        assert_eq!(sys.items.len(), 1);
        let renderer = sys.items[0].renderer_item.as_ref().expect("renderer item");
        assert_eq!(renderer.name, "Living Room TV (Chromecast Ultra)");
        assert_eq!(renderer.uri, "chromecast://[fe80::42]:8009");
        assert_eq!(renderer.demux_filter.as_deref(), Some("cc_demux"));
        assert_eq!(
            renderer.icon_uri.as_deref(),
            Some("http://fe80::42:8008/setup/icon.png")
        );
        assert_eq!(renderer.extra_uri, None);
        assert_eq!(
            renderer.flags,
            VLC_RENDERER_CAN_AUDIO | VLC_RENDERER_CAN_VIDEO
        );
    }

    #[test]
    fn discovery_timeout_and_stop_lifecycle() {
        let mut sys = DiscoverySys::open_sd().expect("SD open should succeed");
        assert_eq!(sys.service_names.len(), 8);

        let entries = vec![
            RrEntry {
                name: "Cam._ndi._tcp.local".to_string(),
                entry_type: RrType::Srv,
                data: RrEntryData::Srv { port: 5961 },
            },
            RrEntry {
                name: "cam.local".to_string(),
                entry_type: RrType::A,
                data: RrEntryData::A {
                    addr_str: "192.168.10.5".to_string(),
                },
            },
        ];
        let t0 = vlc_tick_from_sec(100);
        sys.new_entries_sd_cb(0, &entries, t0);
        assert_eq!(sys.items.len(), 1);
        assert_eq!(
            sys.items[0].input_item.as_ref().unwrap().item_type,
            InputItemType::Stream
        );

        // Before TIMEOUT: item remains.
        assert!(!sys.stop_cb(t0 + TIMEOUT));
        assert_eq!(sys.items.len(), 1);

        // Strictly past TIMEOUT: item is evicted.
        assert!(!sys.stop_cb(t0 + TIMEOUT + 1));
        assert!(sys.items.is_empty());

        sys.close();
        assert!(sys.stop_cb(t0 + TIMEOUT + 2));
    }
}
