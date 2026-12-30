//! Pure-Rust port of `videolan/vlc` `modules/services_discovery/sap.c`.
//!
//! Upstream provenance:
//! - Source: `modules/services_discovery/sap.c` (SAP service discovery module)
//! - Copyright (C) 2004-2005 the VideoLAN team
//! - Copyright (C) 2007 Rémi Denis-Courmont
//! - Authors: Clément Stenac, Rémi Denis-Courmont
//! - License: GPL-2.0-or-later (`VLC_LICENSE_GPL_2_PLUS`)
//!
//! Implements RFC 2974 Session Announcement Protocol (SAP) packet parsing,
//! zlib payload decompression, SDP session metadata/category extraction,
//! adaptive announcement period tracking and implicit timeout expiration,
//! multicast address generation, and optional UDP listener management.

use std::collections::{BTreeMap, HashMap};
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};

use crate::prelude::*;

/// Maximum line length for SAP/SDP text processing (`MAX_LINE_LENGTH`).
pub const MAX_LINE_LENGTH: usize = 256;

/// Standard SAP UDP port (`SAP_PORT`).
pub const SAP_PORT: u16 = 9875;

/// Global-scope IPv4 SAP multicast address (`SAP_V4_GLOBAL_ADDRESS`).
pub const SAP_V4_GLOBAL_ADDRESS: &str = "224.2.127.254";

/// Organization-local IPv4 SAP multicast address (`SAP_V4_ORG_ADDRESS`).
pub const SAP_V4_ORG_ADDRESS: &str = "239.195.255.255";

/// Local (smallest non-link-local scope) IPv4 SAP multicast address (`SAP_V4_LOCAL_ADDRESS`).
pub const SAP_V4_LOCAL_ADDRESS: &str = "239.255.255.255";

/// Link-local IPv4 SAP multicast address (`SAP_V4_LINK_ADDRESS`).
pub const SAP_V4_LINK_ADDRESS: &str = "224.0.0.255";

/// Session add flag (`ADD_SESSION`).
pub const ADD_SESSION: i32 = 1;

/// Maximum SAP UDP datagram buffer size (`MAX_SAP_BUFFER`).
pub const MAX_SAP_BUFFER: usize = 5000;

/// Minimum UDP packet size accepted by the receive loop (`i_read > 6`).
pub const MIN_SAP_PACKET_LEN: usize = 7;

/// Default SAP announcement timeout in seconds (`"sap-timeout"` default `1800`).
pub const DEFAULT_SAP_TIMEOUT_SEC: i64 = 1800;

/// Implicit RFC 2974 maximum poll timeout in milliseconds (1 hour).
pub const MAX_SAP_POLL_TIMEOUT_MS: i32 = 1000 * 60 * 60;

/// Minimum poll wakeup interval in milliseconds (`200`).
pub const MIN_SAP_POLL_TIMEOUT_MS: i32 = 200;

/// Indefinite duration sentinel matching VLC's `INPUT_DURATION_INDEFINITE`.
pub const INPUT_DURATION_INDEFINITE: VlcTick = -1;

/// IPv6 multicast scopes listened to by SAP (`ipv6_scopes`).
pub const SAP_IPV6_SCOPES: &str = "1456789ABCDE";

/// Base IPv6 link-local SAP multicast address before scope substitution.
pub const SAP_V6_LINK_PREFIX: &str = "ff02::2:7ffe";

/// Maximum decompressed SDP payload size (1 MiB) to guard against zip bombs.
const MAX_DECOMPRESSED_SAP_BYTES: usize = 1024 * 1024;

/// SAP module configuration options mirroring `vlc_module_begin()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SapConfig {
    /// Optional explicit multicast address (`"sap-addr"`).
    pub sap_addr: Option<String>,
    /// Delay after which SAP items get deleted if no announcement arrives (`"sap-timeout"`).
    pub sap_timeout_sec: i64,
}

impl Default for SapConfig {
    fn default() -> Self {
        Self {
            sap_addr: None,
            sap_timeout_sec: DEFAULT_SAP_TIMEOUT_SEC,
        }
    }
}

/// Option descriptor entry mirroring VLC module config definitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SapModuleOption {
    pub name: &'static str,
    pub kind: &'static str,
    pub default_value: &'static str,
    pub short_text: &'static str,
    pub long_text: &'static str,
    pub obsolete: bool,
}

/// Module metadata mirroring `vlc_module_begin()` in `sap.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SapModuleDescriptor {
    pub name: &'static str,
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub options: &'static [SapModuleOption],
}

static SAP_MODULE_OPTIONS: &[SapModuleOption] = &[
    SapModuleOption {
        name: "sap-addr",
        kind: "string",
        default_value: "",
        short_text: "SAP multicast address",
        long_text: "The SAP module normally chooses itself the right addresses to listen to. However, you can specify a specific address.",
        obsolete: false,
    },
    SapModuleOption {
        name: "sap-timeout",
        kind: "integer",
        default_value: "1800",
        short_text: "SAP timeout (seconds)",
        long_text: "Delay after which SAP items get deleted if no new announcement is received.",
        obsolete: false,
    },
    SapModuleOption {
        name: "sap-parse",
        kind: "bool",
        default_value: "false",
        short_text: "Try to parse the announce",
        long_text: "Obsolete since 4.0.0.",
        obsolete: true,
    },
    SapModuleOption {
        name: "sap-strict",
        kind: "bool",
        default_value: "false",
        short_text: "SAP strict mode",
        long_text: "Obsolete since 4.0.0.",
        obsolete: true,
    },
];

/// Returns the static VLC module descriptor for `sap.c`.
pub const fn sap_module_descriptor() -> SapModuleDescriptor {
    SapModuleDescriptor {
        name: "sap",
        shortname: "SAP",
        description: "Network streams (SAP)",
        capability: "services_discovery",
        score: 0,
        options: SAP_MODULE_OPTIONS,
    }
}

/// Input item type corresponding to `ITEM_TYPE_NODE` / stream items.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SapItemType {
    Stream,
    Node,
}

/// Discovered input item or category node managed by SAP service discovery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SapInputItem {
    pub id: u64,
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub item_type: SapItemType,
    pub is_local: bool,
    pub category: Option<String>,
    pub meta: VlcMeta,
    pub info: BTreeMap<(String, String), String>,
}

/// Category node in `services_discovery_sys_t::root_cat`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SapCategory {
    pub name: String,
    pub item: SapInputItem,
}

/// Parsed SDP fields used by `CreateAnnounce` (`struct vlc_sdp` subset).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SapSdpInfo {
    pub version: u32,
    pub name: String,
    pub info: Option<String>,
    pub attributes: HashMap<String, Option<String>>,
}

impl SapSdpInfo {
    /// Parses an SDP text payload into the fields consumed by `sap.c`.
    ///
    /// Mirrors `vlc_sdp_parse()` + `vlc_sdp_attr_value()` for `v=`, `s=`, `i=`,
    /// and `a=` lines (`tool`, `cat`, `x-plgroup`, etc.).
    pub fn parse(sdp: &str) -> VlcResult<Self> {
        let mut parsed = Self::default();
        let mut saw_version = false;
        let mut saw_name = false;

        for raw_line in sdp.split('\n') {
            let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
            if line.is_empty() {
                continue;
            }
            let bytes = line.as_bytes();
            if bytes.len() < 2 || bytes[1] != b'=' {
                return Err(VlcError::InvalidArg(format!("malformed SDP line: {line}")));
            }
            let key = bytes[0] as char;
            let value = &line[2..];

            match key {
                'v' => {
                    let v: u32 = value
                        .trim()
                        .parse()
                        .map_err(|_| VlcError::InvalidArg("invalid SDP version".to_owned()))?;
                    if v != 0 {
                        return Err(VlcError::Unsupported(format!(
                            "unsupported SDP version: {v}"
                        )));
                    }
                    parsed.version = v;
                    saw_version = true;
                }
                's' => {
                    if !saw_name {
                        parsed.name = value.to_owned();
                        saw_name = true;
                    }
                }
                'i' => {
                    if parsed.info.is_none() {
                        parsed.info = Some(value.to_owned());
                    }
                }
                'a' => {
                    if let Some((attr_name, attr_val)) = value.split_once(':') {
                        parsed
                            .attributes
                            .entry(attr_name.to_owned())
                            .or_insert_with(|| Some(attr_val.to_owned()));
                    } else {
                        parsed.attributes.entry(value.to_owned()).or_insert(None);
                    }
                }
                _ => {}
            }
        }

        if !saw_version {
            return Err(VlcError::InvalidArg("missing SDP v=0 line".to_owned()));
        }

        Ok(parsed)
    }

    /// Mirrors `vlc_sdp_attr_value(p_sdp, name)`.
    pub fn attr_value(&self, name: &str) -> Option<&str> {
        self.attributes.get(name).and_then(|v| v.as_deref())
    }
}

/// Decoded SAP packet header + SDP payload (`ParseSAP`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedSapPacket {
    pub version: u8,
    pub is_ipv6: bool,
    pub is_delete: bool,
    pub is_encrypted: bool,
    pub is_compressed: bool,
    pub auth_len: u8,
    pub hash: u16,
    pub source: [u32; 4],
    pub sdp_raw: String,
    pub sdp: SapSdpInfo,
}

/// Tracked SAP announcement (`sap_announce_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SapAnnounce {
    pub last_seen: VlcTick,
    pub period: VlcTick,
    pub period_trust: u8,
    pub hash: u16,
    pub source: [u32; 4],
    pub item: SapInputItem,
}

/// Service discovery events emitted as announces and categories change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SapEvent {
    CategoryAdded { name: String, item_id: u64 },
    CategoryRemoved { name: String, item_id: u64 },
    ItemAdded {
        item: SapInputItem,
        category: Option<String>,
    },
    ItemRemoved {
        item_id: u64,
        uri: String,
        name: String,
    },
}

/// Result of processing a single SAP packet via `SapDiscovery::parse_sap`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SapParseOutcome {
    Created { item_id: u64 },
    Refreshed { item_id: u64, period: VlcTick, period_trust: u8 },
    IgnoredDelete { item_id: u64 },
}

/// Result of pruning expired announcements via `SapDiscovery::prune_expired`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SapPruneResult {
    pub removed_count: usize,
    pub next_timeout_ms: Option<i32>,
}

/// Pure-Rust state machine for `services_discovery_sys_t` in `sap.c`.
#[derive(Debug, Clone)]
pub struct SapDiscovery {
    pub description: &'static str,
    pub timeout: VlcTick,
    pub config: SapConfig,
    pub announces: Vec<SapAnnounce>,
    pub categories: BTreeMap<String, SapCategory>,
    pub events: Vec<SapEvent>,
    next_item_id: u64,
}

impl Default for SapDiscovery {
    fn default() -> Self {
        Self::new(SapConfig::default())
    }
}

impl SapDiscovery {
    /// Initializes a new SAP service discovery state (`Open`).
    pub fn new(config: SapConfig) -> Self {
        let timeout_sec = if config.sap_timeout_sec <= 0 {
            DEFAULT_SAP_TIMEOUT_SEC
        } else {
            config.sap_timeout_sec
        };
        Self {
            description: "Network streams (SAP)",
            timeout: vlc_tick_from_sec(timeout_sec),
            config,
            announces: Vec::new(),
            categories: BTreeMap::new(),
            events: Vec::new(),
            next_item_id: 1,
        }
    }

    fn alloc_item_id(&mut self) -> u64 {
        let id = self.next_item_id;
        self.next_item_id = self.next_item_id.saturating_add(1);
        id
    }

    /// Returns and clears accumulated service discovery events.
    pub fn drain_events(&mut self) -> Vec<SapEvent> {
        std::mem::take(&mut self.events)
    }

    /// Looks up or creates a category node (`AddCategory`).
    pub fn add_category(&mut self, name: &str) -> &SapCategory {
        if !self.categories.contains_key(name) {
            let item_id = self.alloc_item_id();
            let item = SapInputItem {
                id: item_id,
                uri: "vlc://nop".to_owned(),
                name: name.to_owned(),
                duration: INPUT_DURATION_INDEFINITE,
                item_type: SapItemType::Node,
                is_local: true,
                category: None,
                meta: VlcMeta::new(),
                info: BTreeMap::new(),
            };
            let cat = SapCategory {
                name: name.to_owned(),
                item,
            };
            self.categories.insert(name.to_owned(), cat);
            self.events.push(SapEvent::CategoryAdded {
                name: name.to_owned(),
                item_id,
            });
        }
        &self.categories[name]
    }

    /// Removes all categories (`tdestroy(root_cat, DestroyCategory)`).
    pub fn clear_categories(&mut self) {
        let old = std::mem::take(&mut self.categories);
        for (name, cat) in old {
            self.events.push(SapEvent::CategoryRemoved {
                name,
                item_id: cat.item.id,
            });
        }
    }

    /// Parses a raw SAP packet (`ParseSAP`) without mutating discovery state.
    pub fn decode_packet(buf: &[u8]) -> VlcResult<ParsedSapPacket> {
        if buf.len() < 4 {
            return Err(VlcError::InvalidArg("SAP packet shorter than 4 bytes".to_owned()));
        }

        let flags = buf[0];
        let auth_len = buf[1];

        let version = flags >> 5;
        if version != 1 {
            return Err(VlcError::Unsupported(format!(
                "unsupported SAP version: {version}"
            )));
        }

        let is_ipv6 = (flags & 0x10) != 0;
        let is_delete = (flags & 0x04) != 0;
        let is_encrypted = (flags & 0x02) != 0;
        if is_encrypted {
            return Err(VlcError::Unsupported(
                "encrypted SAP packet unsupported".to_owned(),
            ));
        }
        let is_compressed = (flags & 0x01) != 0;

        let hash = u16::from_be_bytes([buf[2], buf[3]]);
        if hash == 0 {
            return Err(VlcError::InvalidArg("SAP packet has zero hash".to_owned()));
        }

        let mut offset = 4usize;
        let mut source = [0u32; 4];
        if is_ipv6 {
            if offset + 16 > buf.len() {
                return Err(VlcError::InvalidArg(
                    "truncated IPv6 source address in SAP header".to_owned(),
                ));
            }
            for slot in &mut source {
                *slot = u32::from_be_bytes([
                    buf[offset],
                    buf[offset + 1],
                    buf[offset + 2],
                    buf[offset + 3],
                ]);
                offset += 4;
            }
        } else {
            if offset + 4 > buf.len() {
                return Err(VlcError::InvalidArg(
                    "truncated IPv4 source address in SAP header".to_owned(),
                ));
            }
            source[3] = u32::from_be_bytes([
                buf[offset],
                buf[offset + 1],
                buf[offset + 2],
                buf[offset + 3],
            ]);
            offset += 4;
        }

        // Skip auth data (matching `buf += auth_len` in `sap.c`).
        offset = offset.saturating_add(auth_len as usize);
        if offset > buf.len() {
            return Err(VlcError::InvalidArg(
                "SAP auth length exceeds packet bounds".to_owned(),
            ));
        }

        let payload_owned: Vec<u8>;
        let payload: &[u8] = if is_compressed {
            payload_owned = decompress_zlib(&buf[offset..])?;
            &payload_owned
        } else {
            &buf[offset..]
        };

        // SAPv1 has implicit "application/sdp" payload type: first line is "v=0".
        let sdp_bytes = if payload.starts_with(b"v=0") {
            payload
        } else {
            let Some(nul_pos) = payload.iter().position(|&b| b == 0) else {
                return Err(VlcError::Unsupported(
                    "missing MIME type terminator in SAP payload".to_owned(),
                ));
            };
            let content_type = std::str::from_utf8(&payload[..nul_pos])
                .map_err(|_| VlcError::InvalidArg("non-UTF-8 SAP content type".to_owned()))?;
            if content_type != "application/sdp" {
                return Err(VlcError::Unsupported(format!(
                    "unsupported content type: {content_type}"
                )));
            }
            let rest = &payload[nul_pos + 1..];
            if rest.is_empty() {
                return Err(VlcError::InvalidArg("empty SDP after content type".to_owned()));
            }
            rest
        };

        // Strip a single optional trailing NUL byte if sent on the wire.
        let sdp_trimmed = sdp_bytes.strip_suffix(&[0]).unwrap_or(sdp_bytes);
        let sdp_raw = std::str::from_utf8(sdp_trimmed)
            .map_err(|_| VlcError::InvalidArg("non-UTF-8 SDP payload".to_owned()))?
            .to_owned();

        let sdp = SapSdpInfo::parse(&sdp_raw)?;

        Ok(ParsedSapPacket {
            version,
            is_ipv6,
            is_delete,
            is_encrypted,
            is_compressed,
            auth_len,
            hash,
            source,
            sdp_raw,
            sdp,
        })
    }

    /// Parses a SAP packet and updates announcements/categories (`ParseSAP` + `CreateAnnounce`).
    pub fn parse_sap(&mut self, buf: &[u8], now: VlcTick) -> VlcResult<SapParseOutcome> {
        let pkt = Self::decode_packet(buf)?;

        if let Some(existing) = self
            .announces
            .iter_mut()
            .find(|a| a.hash == pkt.hash && a.source == pkt.source)
        {
            /*
             * We don't support delete announcements as they can easily
             * be used to hijack an announcement by a third party.
             * Instead we implement implicit announcement removal.
             */
            if pkt.is_delete {
                return Ok(SapParseOutcome::IgnoredDelete {
                    item_id: existing.item.id,
                });
            }

            if existing.period_trust <= 5 {
                existing.period_trust += 1;
            }
            let trust = existing.period_trust as i64;
            let delta = now.saturating_sub(existing.last_seen);
            existing.period = (existing.period.saturating_mul(trust - 1).saturating_add(delta)) / trust;
            existing.last_seen = now;

            return Ok(SapParseOutcome::Refreshed {
                item_id: existing.item.id,
                period: existing.period,
                period_trust: existing.period_trust,
            });
        }

        let item_id = self.create_announce(&pkt, now);
        Ok(SapParseOutcome::Created { item_id })
    }

    fn create_announce(&mut self, pkt: &ParsedSapPacket, now: VlcTick) -> u64 {
        let uri = format!("sdp://{}", pkt.sdp_raw);
        let mut meta = VlcMeta::new();
        if let Some(info) = &pkt.sdp.info {
            meta.set("Description", info.as_str());
        }

        let mut info_map = BTreeMap::new();
        if let Some(tool) = pkt.sdp.attr_value("tool") {
            info_map.insert(("Session".to_owned(), "Tool".to_owned()), tool.to_owned());
        }

        let category = if let Some(cat) = pkt.sdp.attr_value("cat") {
            // a=cat provides a dot-separated hierarchy; replace dots with '|'.
            Some(cat.replace('.', "|"))
        } else {
            // Backward compatibility with VLC 0.7.3-2.0.0 senders.
            pkt.sdp.attr_value("x-plgroup").map(str::to_owned)
        };

        if let Some(ref cat_name) = category {
            self.add_category(cat_name);
        }

        let item_id = self.alloc_item_id();
        let item = SapInputItem {
            id: item_id,
            uri,
            name: pkt.sdp.name.clone(),
            duration: INPUT_DURATION_INDEFINITE,
            item_type: SapItemType::Stream,
            is_local: false,
            category: category.clone(),
            meta,
            info: info_map,
        };

        self.events.push(SapEvent::ItemAdded {
            item: item.clone(),
            category,
        });

        self.announces.push(SapAnnounce {
            last_seen: now,
            period: 0,
            period_trust: 0,
            hash: pkt.hash,
            source: pkt.source,
            item,
        });

        item_id
    }

    /// Removes an announcement by index (`RemoveAnnounce`).
    pub fn remove_announce_at(&mut self, index: usize) -> Option<SapAnnounce> {
        if index >= self.announces.len() {
            return None;
        }
        let removed = self.announces.remove(index);
        self.events.push(SapEvent::ItemRemoved {
            item_id: removed.item.id,
            uri: removed.item.uri.clone(),
            name: removed.item.name.clone(),
        });
        Some(removed)
    }

    /// Removes all announcements and categories (`Close`).
    pub fn close(&mut self) {
        while !self.announces.is_empty() {
            let idx = self.announces.len() - 1;
            self.remove_announce_at(idx);
        }
        self.clear_categories();
    }

    /// Prunes expired announcements and computes the next poll timeout (`Run` loop).
    pub fn prune_expired(&mut self, now: VlcTick) -> SapPruneResult {
        let mut timeout_ms: i64 = MAX_SAP_POLL_TIMEOUT_MS as i64;
        let mut removed_count = 0usize;
        let mut idx = 0usize;

        while idx < self.announces.len() {
            let (last_seen, period, period_trust) = {
                let a = &self.announces[idx];
                (a.last_seen, a.period, a.period_trust)
            };
            let last_period = now.saturating_sub(last_seen);

            let expired = (period_trust > 5 && last_period > 10_i64.saturating_mul(period))
                || last_period > self.timeout;

            if expired {
                self.remove_announce_at(idx);
                removed_count += 1;
            } else {
                if period_trust > 5 {
                    let rem_period_ms =
                        ms_from_vlc_tick(10_i64.saturating_mul(period).saturating_sub(last_period));
                    timeout_ms = timeout_ms.min(rem_period_ms);
                }
                let rem_timeout_ms = ms_from_vlc_tick(self.timeout.saturating_sub(last_period));
                timeout_ms = timeout_ms.min(rem_timeout_ms);
                idx += 1;
            }
        }

        let next_timeout_ms = if self.announces.is_empty() {
            None
        } else {
            let clamped = timeout_ms.max(MIN_SAP_POLL_TIMEOUT_MS as i64);
            Some(clamped.min(i32::MAX as i64) as i32)
        };

        SapPruneResult {
            removed_count,
            next_timeout_ms,
        }
    }
}

/// Returns the standard IPv4 SAP multicast addresses in `sap.c` order.
pub const fn sap_v4_multicast_addresses() -> [&'static str; 4] {
    [
        SAP_V4_GLOBAL_ADDRESS,
        SAP_V4_ORG_ADDRESS,
        SAP_V4_LOCAL_ADDRESS,
        SAP_V4_LINK_ADDRESS,
    ]
}

/// Builds the list of IPv6 SAP multicast addresses from link-local interface names/indices
/// and the standard IPv6 scopes (`SAP_IPV6_SCOPES`).
pub fn sap_v6_multicast_addresses(link_local_interfaces: &[&str]) -> Vec<String> {
    let mut addrs = Vec::with_capacity(link_local_interfaces.len() + SAP_IPV6_SCOPES.len());
    for iface in link_local_interfaces {
        if !iface.is_empty() {
            addrs.push(format!("{SAP_V6_LINK_PREFIX}%{iface}"));
        }
    }
    for scope in SAP_IPV6_SCOPES.chars() {
        addrs.push(format!("ff0{scope}::2:7ffe"));
    }
    addrs
}

/// Lightweight non-blocking UDP socket wrapper for receiving SAP packets.
#[derive(Debug)]
pub struct SapUdpReceiver {
    pub sockets: Vec<UdpSocket>,
}

impl SapUdpReceiver {
    /// Binds a non-blocking UDP socket for an IPv4 multicast address on `SAP_PORT`.
    pub fn bind_v4_multicast(multicast_addr: Ipv4Addr, port: u16) -> VlcResult<UdpSocket> {
        let bind_addr = SocketAddr::from((Ipv4Addr::UNSPECIFIED, port));
        let socket = UdpSocket::bind(bind_addr).map_err(|e| VlcError::Io(e.to_string()))?;
        socket
            .join_multicast_v4(&multicast_addr, &Ipv4Addr::UNSPECIFIED)
            .map_err(|e| VlcError::Io(e.to_string()))?;
        socket
            .set_nonblocking(true)
            .map_err(|e| VlcError::Io(e.to_string()))?;
        Ok(socket)
    }

    /// Binds a non-blocking UDP socket for an IPv6 multicast address on `SAP_PORT`.
    pub fn bind_v6_multicast(
        multicast_addr: Ipv6Addr,
        interface_index: u32,
        port: u16,
    ) -> VlcResult<UdpSocket> {
        let bind_addr = SocketAddr::from((Ipv6Addr::UNSPECIFIED, port));
        let socket = UdpSocket::bind(bind_addr).map_err(|e| VlcError::Io(e.to_string()))?;
        socket
            .join_multicast_v6(&multicast_addr, interface_index)
            .map_err(|e| VlcError::Io(e.to_string()))?;
        socket
            .set_nonblocking(true)
            .map_err(|e| VlcError::Io(e.to_string()))?;
        Ok(socket)
    }

    /// Drains any queued UDP datagrams without blocking and feeds them into `discovery`.
    pub fn poll_nonblocking(
        &self,
        discovery: &mut SapDiscovery,
        now: VlcTick,
    ) -> usize {
        let mut buf = [0u8; MAX_SAP_BUFFER];
        let mut processed = 0usize;
        for socket in &self.sockets {
            while let Ok(n) = socket.recv(&mut buf) {
                if n >= MIN_SAP_PACKET_LEN && discovery.parse_sap(&buf[..n], now).is_ok() {
                    processed += 1;
                }
            }
        }
        processed
    }
}

// ---------------------------------------------------------------------------
// Pure-Rust RFC 1950 (zlib) + RFC 1951 (DEFLATE) decoder for `Decompress()`
// ---------------------------------------------------------------------------

const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];

const LENGTH_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];

const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];

const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

const CODE_LEN_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

struct BitReader<'a> {
    data: &'a [u8],
    byte_pos: usize,
    bit_buf: u64,
    bit_cnt: u8,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_pos: 0,
            bit_buf: 0,
            bit_cnt: 0,
        }
    }

    fn ensure_bits(&mut self, n: u8) -> VlcResult<()> {
        while self.bit_cnt < n {
            if self.byte_pos >= self.data.len() {
                return Err(VlcError::InvalidArg(
                    "unexpected end of compressed SAP stream".to_owned(),
                ));
            }
            self.bit_buf |= (self.data[self.byte_pos] as u64) << self.bit_cnt;
            self.byte_pos += 1;
            self.bit_cnt += 8;
        }
        Ok(())
    }

    fn read_bits(&mut self, n: u8) -> VlcResult<u32> {
        if n == 0 {
            return Ok(0);
        }
        self.ensure_bits(n)?;
        let mask = (1u64 << n) - 1;
        let val = (self.bit_buf & mask) as u32;
        self.bit_buf >>= n;
        self.bit_cnt -= n;
        Ok(val)
    }

    fn align_to_byte(&mut self) {
        let discard = self.bit_cnt & 7;
        self.bit_buf >>= discard;
        self.bit_cnt -= discard;
        let unread_bytes = (self.bit_cnt / 8) as usize;
        self.byte_pos -= unread_bytes;
        self.bit_buf = 0;
        self.bit_cnt = 0;
    }

    fn read_aligned_bytes(&mut self, count: usize) -> VlcResult<&'a [u8]> {
        self.align_to_byte();
        if self.byte_pos + count > self.data.len() {
            return Err(VlcError::InvalidArg(
                "truncated stored block or trailer in zlib stream".to_owned(),
            ));
        }
        let slice = &self.data[self.byte_pos..self.byte_pos + count];
        self.byte_pos += count;
        Ok(slice)
    }
}

struct HuffmanTable {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl HuffmanTable {
    fn from_lengths(lengths: &[u8]) -> VlcResult<Self> {
        let mut counts = [0u16; 16];
        for &len in lengths {
            if len > 15 {
                return Err(VlcError::InvalidArg("Huffman code length > 15".to_owned()));
            }
            counts[len as usize] += 1;
        }

        if counts[0] as usize == lengths.len() {
            return Ok(Self {
                counts,
                symbols: Vec::new(),
            });
        }

        let mut left = 1i32;
        for &count in &counts[1..] {
            left <<= 1;
            left -= count as i32;
            if left < 0 {
                return Err(VlcError::InvalidArg(
                    "oversubscribed Huffman code lengths".to_owned(),
                ));
            }
        }

        let mut offsets = [0u16; 16];
        for len in 1..15 {
            offsets[len + 1] = offsets[len] + counts[len];
        }

        let total_assigned: usize = counts[1..].iter().map(|&c| c as usize).sum();
        let mut symbols = vec![0u16; total_assigned];
        for (sym, &len) in lengths.iter().enumerate() {
            if len != 0 {
                let idx = offsets[len as usize] as usize;
                symbols[idx] = sym as u16;
                offsets[len as usize] += 1;
            }
        }

        Ok(Self { counts, symbols })
    }

    fn decode(&self, reader: &mut BitReader<'_>) -> VlcResult<u16> {
        if self.symbols.is_empty() {
            return Err(VlcError::InvalidArg(
                "attempt to decode from empty Huffman table".to_owned(),
            ));
        }

        let mut code: i32 = 0;
        let mut first: i32 = 0;
        let mut index: i32 = 0;

        for &count_u16 in &self.counts[1..] {
            code |= reader.read_bits(1)? as i32;
            let count = count_u16 as i32;
            if code - count < first {
                let sym_idx = (index + (code - first)) as usize;
                return Ok(self.symbols[sym_idx]);
            }
            index += count;
            first += count;
            first <<= 1;
            code <<= 1;
        }

        Err(VlcError::InvalidArg("invalid Huffman symbol".to_owned()))
    }
}

fn build_fixed_tables() -> VlcResult<(HuffmanTable, HuffmanTable)> {
    let mut lit_lengths = [0u8; 288];
    lit_lengths[0..=143].fill(8);
    lit_lengths[144..=255].fill(9);
    lit_lengths[256..=279].fill(7);
    lit_lengths[280..=287].fill(8);

    let dist_lengths = [5u8; 32];
    Ok((
        HuffmanTable::from_lengths(&lit_lengths)?,
        HuffmanTable::from_lengths(&dist_lengths)?,
    ))
}

fn read_dynamic_tables(reader: &mut BitReader<'_>) -> VlcResult<(HuffmanTable, HuffmanTable)> {
    let hlit = reader.read_bits(5)? as usize + 257;
    let hdist = reader.read_bits(5)? as usize + 1;
    let hclen = reader.read_bits(4)? as usize + 4;

    if hlit > 286 || hdist > 30 {
        return Err(VlcError::InvalidArg(
            "invalid dynamic Huffman header counts".to_owned(),
        ));
    }

    let mut cl_lengths = [0u8; 19];
    for i in 0..hclen {
        cl_lengths[CODE_LEN_ORDER[i]] = reader.read_bits(3)? as u8;
    }
    let cl_table = HuffmanTable::from_lengths(&cl_lengths)?;

    let total = hlit + hdist;
    let mut lengths = Vec::with_capacity(total);
    while lengths.len() < total {
        let sym = cl_table.decode(reader)?;
        match sym {
            0..=15 => lengths.push(sym as u8),
            16 => {
                let prev = *lengths.last().ok_or_else(|| {
                    VlcError::InvalidArg("repeat code 16 with no previous length".to_owned())
                })?;
                let repeat = reader.read_bits(2)? as usize + 3;
                if lengths.len() + repeat > total {
                    return Err(VlcError::InvalidArg(
                        "code length repeat overflows table".to_owned(),
                    ));
                }
                lengths.resize(lengths.len() + repeat, prev);
            }
            17 => {
                let repeat = reader.read_bits(3)? as usize + 3;
                if lengths.len() + repeat > total {
                    return Err(VlcError::InvalidArg(
                        "zero repeat 17 overflows table".to_owned(),
                    ));
                }
                lengths.resize(lengths.len() + repeat, 0);
            }
            18 => {
                let repeat = reader.read_bits(7)? as usize + 11;
                if lengths.len() + repeat > total {
                    return Err(VlcError::InvalidArg(
                        "zero repeat 18 overflows table".to_owned(),
                    ));
                }
                lengths.resize(lengths.len() + repeat, 0);
            }
            _ => {
                return Err(VlcError::InvalidArg(
                    "invalid code length Huffman symbol".to_owned(),
                ));
            }
        }
    }

    if lengths[256] == 0 {
        return Err(VlcError::InvalidArg(
            "dynamic Huffman table missing end-of-block symbol".to_owned(),
        ));
    }

    let lit_table = HuffmanTable::from_lengths(&lengths[..hlit])?;
    let dist_table = HuffmanTable::from_lengths(&lengths[hlit..])?;
    Ok((lit_table, dist_table))
}

fn adler32(data: &[u8]) -> u32 {
    const MOD_ADLER: u32 = 65521;
    let mut s1: u32 = 1;
    let mut s2: u32 = 0;
    for &b in data {
        s1 = (s1 + b as u32) % MOD_ADLER;
        s2 = (s2 + s1) % MOD_ADLER;
    }
    (s2 << 16) | s1
}

/// Decompresses an RFC 1950 zlib stream (`Decompress` in `sap.c`).
pub fn decompress_zlib(src: &[u8]) -> VlcResult<Vec<u8>> {
    if src.len() < 6 {
        return Err(VlcError::InvalidArg("zlib stream too short".to_owned()));
    }

    let cmf = src[0];
    let flg = src[1];
    if (cmf & 0x0F) != 8 || (cmf >> 4) > 7 {
        return Err(VlcError::InvalidArg("invalid zlib compression method".to_owned()));
    }
    if ((cmf as u16) * 256 + (flg as u16)) % 31 != 0 {
        return Err(VlcError::InvalidArg("invalid zlib header checksum".to_owned()));
    }
    if (flg & 0x20) != 0 {
        return Err(VlcError::Unsupported(
            "zlib preset dictionary unsupported".to_owned(),
        ));
    }

    let mut reader = BitReader::new(&src[2..]);
    let mut out = Vec::new();

    loop {
        let bfinal = reader.read_bits(1)?;
        let btype = reader.read_bits(2)?;

        match btype {
            0 => {
                let hdr = reader.read_aligned_bytes(4)?;
                let len = u16::from_le_bytes([hdr[0], hdr[1]]);
                let nlen = u16::from_le_bytes([hdr[2], hdr[3]]);
                if len != !nlen {
                    return Err(VlcError::InvalidArg(
                        "zlib stored block length mismatch".to_owned(),
                    ));
                }
                let block = reader.read_aligned_bytes(len as usize)?;
                if out.len() + block.len() > MAX_DECOMPRESSED_SAP_BYTES {
                    return Err(VlcError::InvalidArg(
                        "decompressed SAP payload exceeds maximum size".to_owned(),
                    ));
                }
                out.extend_from_slice(block);
            }
            1 | 2 => {
                let (lit_table, dist_table) = if btype == 1 {
                    build_fixed_tables()?
                } else {
                    read_dynamic_tables(&mut reader)?
                };

                loop {
                    let sym = lit_table.decode(&mut reader)?;
                    if sym < 256 {
                        if out.len() >= MAX_DECOMPRESSED_SAP_BYTES {
                            return Err(VlcError::InvalidArg(
                                "decompressed SAP payload exceeds maximum size".to_owned(),
                            ));
                        }
                        out.push(sym as u8);
                    } else if sym == 256 {
                        break;
                    } else {
                        let len_idx = (sym - 257) as usize;
                        if len_idx >= LENGTH_BASE.len() {
                            return Err(VlcError::InvalidArg(
                                "invalid DEFLATE length symbol".to_owned(),
                            ));
                        }
                        let extra_len = reader.read_bits(LENGTH_EXTRA[len_idx])? as usize;
                        let length = LENGTH_BASE[len_idx] as usize + extra_len;

                        let dist_sym = dist_table.decode(&mut reader)? as usize;
                        if dist_sym >= DIST_BASE.len() {
                            return Err(VlcError::InvalidArg(
                                "invalid DEFLATE distance symbol".to_owned(),
                            ));
                        }
                        let extra_dist = reader.read_bits(DIST_EXTRA[dist_sym])? as usize;
                        let distance = DIST_BASE[dist_sym] as usize + extra_dist;

                        if distance == 0 || distance > out.len() {
                            return Err(VlcError::InvalidArg(
                                "DEFLATE back-reference before start of output".to_owned(),
                            ));
                        }
                        if out.len() + length > MAX_DECOMPRESSED_SAP_BYTES {
                            return Err(VlcError::InvalidArg(
                                "decompressed SAP payload exceeds maximum size".to_owned(),
                            ));
                        }
                        for _ in 0..length {
                            let b = out[out.len() - distance];
                            out.push(b);
                        }
                    }
                }
            }
            _ => {
                return Err(VlcError::InvalidArg("invalid DEFLATE block type 3".to_owned()));
            }
        }

        if bfinal != 0 {
            break;
        }
    }

    let trailer = reader.read_aligned_bytes(4)?;
    let expected_adler = u32::from_be_bytes([trailer[0], trailer[1], trailer[2], trailer[3]]);
    if adler32(&out) != expected_adler {
        return Err(VlcError::InvalidArg(
            "zlib Adler-32 checksum mismatch".to_owned(),
        ));
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_sap_v4_packet(
        flags: u8,
        auth_len: u8,
        hash: u16,
        src_ipv4: [u8; 4],
        payload: &[u8],
    ) -> Vec<u8> {
        let mut pkt = Vec::new();
        pkt.push(flags);
        pkt.push(auth_len);
        pkt.extend_from_slice(&hash.to_be_bytes());
        pkt.extend_from_slice(&src_ipv4);
        pkt.resize(pkt.len() + auth_len as usize, 0xAA);
        pkt.extend_from_slice(payload);
        pkt
    }

    fn wrap_zlib_stored(payload: &[u8]) -> Vec<u8> {
        assert!(payload.len() <= u16::MAX as usize);
        let mut z = vec![0x78, 0x9C]; // CMF=8, CINFO=7, FCHECK valid
        z.push(0x01); // BFINAL=1, BTYPE=00 (stored)
        let len = payload.len() as u16;
        let nlen = !len;
        z.extend_from_slice(&len.to_le_bytes());
        z.extend_from_slice(&nlen.to_le_bytes());
        z.extend_from_slice(payload);
        z.extend_from_slice(&adler32(payload).to_be_bytes());
        z
    }

    #[test]
    fn parse_uncompressed_sap_with_mime_and_category() {
        let mut sd = SapDiscovery::default();
        let sdp = concat!(
            "application/sdp\0",
            "v=0\r\n",
            "o=- 1 1 IN IP4 192.0.2.10\r\n",
            "s=Live News Stream\r\n",
            "i=HD Multicast Feed\r\n",
            "a=tool:VLC 4.0\r\n",
            "a=cat:News.World\r\n"
        );
        // SAPv1, IPv4, uncompressed: flags = 0x20
        let pkt = build_sap_v4_packet(0x20, 0, 0x1234, [192, 0, 2, 10], sdp.as_bytes());
        let outcome = sd.parse_sap(&pkt, vlc_tick_from_sec(100)).unwrap();

        assert!(matches!(outcome, SapParseOutcome::Created { .. }));
        assert_eq!(sd.announces.len(), 1);
        assert_eq!(sd.categories.len(), 1);
        assert!(sd.categories.contains_key("News|World"));

        let item = &sd.announces[0].item;
        assert_eq!(item.name, "Live News Stream");
        assert_eq!(item.category.as_deref(), Some("News|World"));
        assert_eq!(item.meta.get("Description"), Some("HD Multicast Feed"));
        assert_eq!(
            item.info.get(&("Session".to_owned(), "Tool".to_owned())).map(String::as_str),
            Some("VLC 4.0")
        );
    }

    #[test]
    fn parse_compressed_sap_v6_implicit_sdp_and_reject_encrypted_or_zero_hash() {
        let mut sd = SapDiscovery::default();
        let sdp = b"v=0\r\ns=Compressed IPv6 Feed\r\na=x-plgroup:Radio\r\n";
        let compressed = wrap_zlib_stored(sdp);

        // SAPv1 (0x20) | IPv6 (0x10) | compressed (0x01) = 0x31
        let mut pkt = vec![0x31, 0x00];
        pkt.extend_from_slice(&0xBEEFu16.to_be_bytes());
        pkt.extend_from_slice(&[0xfe, 0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
        pkt.extend_from_slice(&compressed);

        let res = sd.parse_sap(&pkt, vlc_tick_from_sec(10)).unwrap();
        assert!(matches!(res, SapParseOutcome::Created { .. }));
        assert_eq!(sd.announces[0].item.name, "Compressed IPv6 Feed");
        assert_eq!(sd.announces[0].item.category.as_deref(), Some("Radio"));

        // Encrypted packet must fail
        let enc_pkt = build_sap_v4_packet(0x22, 0, 0x1111, [10, 0, 0, 1], b"v=0\r\ns=X\r\n");
        assert!(sd.parse_sap(&enc_pkt, vlc_tick_from_sec(10)).is_err());

        // Zero hash must fail
        let zero_hash = build_sap_v4_packet(0x20, 0, 0x0000, [10, 0, 0, 1], b"v=0\r\ns=X\r\n");
        assert!(sd.parse_sap(&zero_hash, vlc_tick_from_sec(10)).is_err());
    }

    #[test]
    fn adaptive_period_tracking_delete_ignore_and_expiration() {
        let mut sd = SapDiscovery::new(SapConfig {
            sap_addr: None,
            sap_timeout_sec: 1800,
        });
        let pkt = build_sap_v4_packet(
            0x20,
            0,
            0x4242,
            [10, 1, 2, 3],
            b"v=0\r\ns=Telemetry\r\n",
        );

        let t0 = vlc_tick_from_sec(1000);
        assert!(matches!(
            sd.parse_sap(&pkt, t0).unwrap(),
            SapParseOutcome::Created { .. }
        ));

        // Delete flag is intentionally ignored to prevent hijacking.
        let del_pkt = build_sap_v4_packet(
            0x24,
            0,
            0x4242,
            [10, 1, 2, 3],
            b"v=0\r\ns=Telemetry\r\n",
        );
        assert!(matches!(
            sd.parse_sap(&del_pkt, t0 + vlc_tick_from_sec(1)).unwrap(),
            SapParseOutcome::IgnoredDelete { .. }
        ));
        assert_eq!(sd.announces.len(), 1);

        // Refresh 6 times every 5s so period_trust reaches 6 and period converges to 5s.
        for i in 1..=6 {
            let outcome = sd
                .parse_sap(&pkt, t0 + vlc_tick_from_sec(5 * i))
                .unwrap();
            assert!(matches!(
                outcome,
                SapParseOutcome::Refreshed { period, period_trust, .. }
                if period == vlc_tick_from_sec(5) && period_trust == i as u8
            ));
        }

        // At t = t0 + 30 + 20s (< 10 * 5s = 50s), item stays alive; timeout clamps >= 200ms.
        let prune_alive = sd.prune_expired(t0 + vlc_tick_from_sec(50));
        assert_eq!(prune_alive.removed_count, 0);
        assert_eq!(prune_alive.next_timeout_ms, Some(30_000));

        // At t = t0 + 30 + 51s (> 10 * 5s), item expires early due to trusted period.
        let prune_dead = sd.prune_expired(t0 + vlc_tick_from_sec(81));
        assert_eq!(prune_dead.removed_count, 1);
        assert_eq!(prune_dead.next_timeout_ms, None);
        assert!(sd.announces.is_empty());
    }

    #[test]
    fn multicast_addresses_and_module_descriptor() {
        assert_eq!(
            sap_v4_multicast_addresses(),
            [
                "224.2.127.254",
                "239.195.255.255",
                "239.255.255.255",
                "224.0.0.255",
            ]
        );
        let v6 = sap_v6_multicast_addresses(&["eth0", "wlan0"]);
        assert_eq!(v6[0], "ff02::2:7ffe%eth0");
        assert_eq!(v6[1], "ff02::2:7ffe%wlan0");
        assert_eq!(v6.len(), 2 + SAP_IPV6_SCOPES.len());
        assert!(v6.contains(&"ff0E::2:7ffe".to_owned()));

        let desc = sap_module_descriptor();
        assert_eq!(desc.name, "sap");
        assert_eq!(desc.capability, "services_discovery");
        assert_eq!(desc.options.len(), 4);
    }
}
