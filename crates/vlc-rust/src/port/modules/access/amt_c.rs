//! Pure-Rust port of `videolan/vlc` `modules/access/amt.c`.
//!
//! Automatic Multicast Tunneling Protocol (AMT, RFC 7450) access module.
//! Allows receiving SSM/ASM multicast streams over unicast networks when native
//! multicast is unavailable, supporting both IPv4 (IGMPv3) and IPv6 (MLDv2).
//!
//! # Provenance & License
//! - Upstream source: `videolan/vlc` `modules/access/amt.c`
//! - Copyright (C) 2018 VLC authors and VideoLAN
//! - Copyright (c) Juniper Networks, Inc., 2018. All rights reserved.
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / compatible with GPL-2.0-or-later distribution.

#![allow(dead_code)]

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::prelude::*;

// ============================================================================
// Module Descriptor & Option Metadata
// ============================================================================

pub const BUFFER_TEXT: &str = "Receive buffer";
pub const BUFFER_LONGTEXT: &str = "AMT receive buffer size (bytes)";
pub const TIMEOUT_TEXT: &str = "Native multicast timeout (sec)";
pub const AMT_RELAY_ADDRESS: &str = "AMT relay (IP address or FQDN)";
pub const AMT_RELAY_ADDR_LONG: &str =
    "AMT relay anycast address, or specify the relay you want by address or fully qualified domain name";
pub const AMT_DEFAULT_RELAY: &str = "amt-relay.m2icast.net";
pub const AMT_DEFAULT_TIMEOUT_SEC: i64 = 5;
pub const AMT_DEFAULT_NETWORK_CACHING_MS: i64 = 1000;
pub const AMT_DEFAULT_BIND_PORT: u16 = 1234;

// ============================================================================
// Various Lengths of Msgs or Hdrs
// ============================================================================

/// Length of generated MAC in bytes.
pub const MAC_LEN: usize = 6;
/// Length of nonce in bytes.
pub const NONCE_LEN: usize = 4;

/// Length of msg type in bytes.
pub const MSG_TYPE_LEN: usize = 1;
/// Total length of relay query: 12 byte AMT header + 36 bytes (IGMPv3) or + 76 bytes (MLDv2).
pub const RELAY_QUERY_MSG_LEN: usize = 88;
/// Length of relay advertisement message: 8 bytes + IP address (4 or 16 bytes).
pub const RELAY_ADV_MSG_LEN: usize = 24;
/// Length of encapsulated IGMP query message.
pub const IGMP_QUERY_LEN: usize = 24;
/// Length of IGMPv3 membership report with 1 group record and 1 source.
pub const IGMP_REPORT_LEN: usize = 20;
/// Maximum number of sources read from an MLD Query's address records.
pub const AMT_IPV6_MAX_NUM_SOURCES: usize = 10;
/// MLD address record length assuming no auxiliary data.
pub const MLD_ADDRESS_RECORD_LEN: usize = 36;
/// MLD header length.
pub const MLD_HEADER_LEN: usize = 8;
/// 8-byte fixed MLD header + 36-byte address record (44 bytes).
pub const MLD_REPORT_LEN: usize = MLD_HEADER_LEN + MLD_ADDRESS_RECORD_LEN;
/// Length of AMT header on a packet.
pub const AMT_HDR_LEN: usize = 2;
/// Length of standard IPv4 header.
pub const IP_HDR_LEN: usize = 20;
/// Length of fixed IPv6 header.
pub const IPV6_FIXED_HDR_LEN: usize = 40;
/// IPv6 Hop-by-Hop option length (always present for MLD).
pub const IPV6_HOP_BY_HOP_OPTION_LEN: usize = 8;
/// Length of IPv4 header with Router Alert option for IGMP.
pub const IP_HDR_IGMP_LEN: usize = 24;
/// Length of standard UDP header.
pub const UDP_HDR_LEN: usize = 8;
/// Length of AMT Request message.
pub const AMT_REQUEST_MSG_LEN: usize = 9;
/// Length of AMT Relay Discovery message.
pub const AMT_DISCO_MSG_LEN: usize = 8;

// ============================================================================
// Different AMT Message Types (RFC 7450)
// ============================================================================

pub const AMT_RELAY_DISCO: u8 = 1;
pub const AMT_RELAY_ADV: u8 = 2;
pub const AMT_REQUEST: u8 = 3;
pub const AMT_MEM_QUERY: u8 = 4;
pub const AMT_MEM_UPD: u8 = 5;
pub const AMT_MULT_DATA: u8 = 6;
pub const AMT_TEARDOWN: u8 = 7;

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum AmtMessageType {
    RelayDiscovery = AMT_RELAY_DISCO,
    RelayAdvertisement = AMT_RELAY_ADV,
    Request = AMT_REQUEST,
    MembershipQuery = AMT_MEM_QUERY,
    MembershipUpdate = AMT_MEM_UPD,
    MulticastData = AMT_MULT_DATA,
    Teardown = AMT_TEARDOWN,
}

impl TryFrom<u8> for AmtMessageType {
    type Error = VlcError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            AMT_RELAY_DISCO => Ok(Self::RelayDiscovery),
            AMT_RELAY_ADV => Ok(Self::RelayAdvertisement),
            AMT_REQUEST => Ok(Self::Request),
            AMT_MEM_QUERY => Ok(Self::MembershipQuery),
            AMT_MEM_UPD => Ok(Self::MembershipUpdate),
            AMT_MULT_DATA => Ok(Self::MulticastData),
            AMT_TEARDOWN => Ok(Self::Teardown),
            other => Err(VlcError::InvalidArg(format!("unknown AMT message type: {other}"))),
        }
    }
}

// ============================================================================
// IGMP & MLD Constants
// ============================================================================

pub const AMT_IGMPV3_MEMBERSHIP_QUERY_TYPEID: u8 = 0x11;
pub const AMT_IGMPV3_MEMBERSHIP_REPORT_TYPEID: u8 = 0x22;
pub const AMT_IGMPV1_MEMBERSHIP_REPORT_TYPEID: u8 = 0x12;
pub const AMT_IGMPV2_MEMBERSHIP_REPORT_TYPEID: u8 = 0x16;
pub const AMT_IGMPV2_MEMBERSHIP_LEAVE_TYPEID: u8 = 0x17;

pub const AMT_IGMP_INCLUDE: u8 = 0x01;
pub const AMT_IGMP_EXCLUDE: u8 = 0x02;
pub const AMT_IGMP_INCLUDE_CHANGE: u8 = 0x03;
pub const AMT_IGMP_EXCLUDE_CHANGE: u8 = 0x04;
pub const AMT_IGMP_ALLOW: u8 = 0x05;
pub const AMT_IGMP_BLOCK: u8 = 0x06;

pub const AMT_MLD_MCAST_ADDRESS_RECORD_TYPE_ALLOW_NEW_SOURCES: u8 = 5;
pub const AMT_MLD_MCAST_ADDRESS_RECORD_TYPE_BLOCK_OLD_SOURCES: u8 = 6;
pub const AMT_MLD_REPORT_TYPE: u8 = 143;
pub const AMT_MLD_QUERY_TYPE: u8 = 130;
pub const AMT_MLD_DONE_TYPE: u8 = 132;

pub const MCAST_ALLHOSTS: &str = "224.0.0.22";
pub const MCAST_ALL_MLDV2_CAP_ROUTERS: &str = "FF02::16";
pub const LINK_SCOPE_ALL_NODES_MCAST: &str = "FF02::1";
pub const AMT_PORT: u16 = 2268;

pub const DEFAULT_MTU: usize = 1500 - (IP_HDR_LEN + UDP_HDR_LEN);
pub const DEFAULT_MTU_IPV6: usize = 1500 - (IPV6_FIXED_HDR_LEN + UDP_HDR_LEN);

/// Corrupted block flag mirroring VLC `BLOCK_FLAG_CORRUPTED`.
pub const BLOCK_FLAG_CORRUPTED: u32 = 1 << 10;

const IP_PROTO_UDP: u8 = 17;
const IPV6_NEXT_HDR_FRAGMENT: u8 = 44;
const IPV6_NEXT_HDR_ICMPV6: u8 = 58;
const DEFAULT_QQIC_SEC: u8 = 125;

// ============================================================================
// Wire Header & Protocol Structs
// ============================================================================

/// IPv4 header format (`amt_ip_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AmtIpHeader {
    pub ver_ihl: u8,
    pub tos: u8,
    pub tot_len: u16,
    pub id: u16,
    pub frag_off: u16,
    pub ttl: u8,
    pub protocol: u8,
    pub check: u16,
    pub src_addr: u32,
    pub dest_addr: u32,
}

/// IPv6 Hop-by-Hop Router Alert option (`ipv6_hop_by_hop_option_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Ipv6HopByHopOption {
    /// Next header (58 = ICMPv6).
    pub next_header: u8,
    pub length: u8,
    /// Router Alert option type (5).
    pub ra_type: u8,
    /// Router Alert option length (2).
    pub ra_length: u8,
    /// Router Alert value (0 for MLD).
    pub ra_router_alert: u16,
    /// PadN option type (1 = skip and continue).
    pub po_type: u8,
    /// PadN option length (0).
    pub po_length: u8,
}

/// IPv6 packet with Hop-by-Hop option preceding an MLD message (`amt_ipv6_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AmtIpv6Packet {
    pub version: u8,
    pub traffic_class: u8,
    pub flow_label: u32,
    pub payload_len: u16,
    pub next_header: u8,
    pub hop_limit: u8,
    pub src_addr: Ipv6Addr,
    pub dst_addr: Ipv6Addr,
    pub hop_by_hop_option: Ipv6HopByHopOption,
}

impl Default for AmtIpv6Packet {
    fn default() -> Self {
        Self {
            version: 6,
            traffic_class: 0,
            flow_label: 0,
            payload_len: 0,
            next_header: 0,
            hop_limit: 1,
            src_addr: Ipv6Addr::UNSPECIFIED,
            dst_addr: Ipv6Addr::UNSPECIFIED,
            hop_by_hop_option: Ipv6HopByHopOption::default(),
        }
    }
}

/// IPv4 header format with 4-byte Router Alert options field (`amt_ip_alert_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AmtIpAlertHeader {
    pub ver_ihl: u8,
    pub tos: u8,
    pub tot_len: u16,
    pub id: u16,
    pub frag_off: u16,
    pub ttl: u8,
    pub protocol: u8,
    pub check: u16,
    pub src_addr: u32,
    pub dest_addr: u32,
    pub options: u32,
}

/// IGMPv3 Group Record format (RFC 3376, `amt_igmpv3_groupRecord_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AmtIgmpv3GroupRecord {
    pub record_type: u8,
    pub aux_data_len: u8,
    pub n_src: u16,
    pub ssm: u32,
    pub src_ip: [u32; 1],
}

/// IGMPv3 Membership Report format (RFC 3376, `amt_igmpv3_membership_report_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AmtIgmpv3MembershipReport {
    pub msg_type: u8,
    pub resv: u8,
    pub checksum: u16,
    pub resv2: u16,
    pub n_group_record: u16,
    pub grp: [AmtIgmpv3GroupRecord; 1],
}

/// IGMPv3 Membership Query format (RFC 3376, `amt_igmpv3_membership_query_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AmtIgmpv3MembershipQuery {
    pub msg_type: u8,
    /// In 100ms units, Max Resp Time = `(mant | 0x10) << (exp + 3)`.
    pub max_resp_code: u8,
    pub checksum: u16,
    pub ssm_ip: u32,
    pub s_qrv: u8,
    /// Query interval code in seconds.
    pub qqic: u8,
    pub n_src: u16,
    pub src_ip: Vec<u32>,
}

/// MLDv2 Multicast Address Record format (`amt_ipv6_multicast_address_record_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AmtIpv6MulticastAddressRecord {
    pub record_type: u8,
    /// Length in 32-bit units.
    pub aux_data_len: u8,
    pub num_srcs: u16,
    pub mcast_address: Ipv6Addr,
    pub sources: Vec<Ipv6Addr>,
    pub auxiliary_data: Vec<u32>,
}

impl Default for AmtIpv6MulticastAddressRecord {
    fn default() -> Self {
        Self {
            record_type: 0,
            aux_data_len: 0,
            num_srcs: 0,
            mcast_address: Ipv6Addr::UNSPECIFIED,
            sources: Vec::new(),
            auxiliary_data: Vec::new(),
        }
    }
}

/// MLDv2 Multicast Listener Query message (`amt_mldv2_listener_query_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AmtMldv2ListenerQuery {
    /// 130 for MLD Query.
    pub msg_type: u8,
    pub code: u8,
    pub checksum: u16,
    pub max_resp_code: u16,
    pub mcast_address: Ipv6Addr,
    pub s_flag: bool,
    /// 4-bit Querier's Robustness Variable.
    pub qrv: u8,
    pub qqic: u8,
    pub num_srcs: u16,
    pub srcs: Vec<Ipv6Addr>,
}

impl Default for AmtMldv2ListenerQuery {
    fn default() -> Self {
        Self {
            msg_type: AMT_MLD_QUERY_TYPE,
            code: 0,
            checksum: 0,
            max_resp_code: 0,
            mcast_address: Ipv6Addr::UNSPECIFIED,
            s_flag: false,
            qrv: 0,
            qqic: DEFAULT_QQIC_SEC,
            num_srcs: 0,
            srcs: Vec::new(),
        }
    }
}

/// MLDv2 Multicast Listener Report message (`amt_mldv2_listener_report_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AmtMldv2ListenerReport {
    /// 143 for MLDv2 Report.
    pub msg_type: u8,
    pub code: u8,
    pub checksum: u16,
    pub num_records: u16,
    pub records: [AmtIpv6MulticastAddressRecord; 1],
}

/// MLDv1 Multicast Listener Done message (`amt_mldv1_listener_done_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AmtMldv1ListenerDone {
    /// 132 for MLD Done.
    pub msg_type: u8,
    pub code: u8,
    pub checksum: u16,
    pub max_resp_delay: u16,
    pub mcast_addr: Ipv6Addr,
}

impl Default for AmtMldv1ListenerDone {
    fn default() -> Self {
        Self {
            msg_type: AMT_MLD_DONE_TYPE,
            code: 0,
            checksum: 0,
            max_resp_delay: 0,
            mcast_addr: Ipv6Addr::UNSPECIFIED,
        }
    }
}

/// Encapsulated payload inside an AMT Membership Update message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AmtEncapsulatedUpdate {
    MldReport(AmtMldv2ListenerReport),
    MldDone(AmtMldv1ListenerDone),
    IgmpReport(AmtIgmpv3MembershipReport),
}

/// AMT Membership Update format (RFC 7450, `amt_membership_update_msg_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AmtMembershipUpdateMsg {
    pub ip_head: AmtIpAlertHeader,
    pub encapsulated: AmtEncapsulatedUpdate,
}

/// AMT Relay Membership Query metadata (`relay_mem_query_msg_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RelayMemQueryMsg {
    pub ul_rcved_nonce: u32,
    pub msg_type: u8,
    pub ucha_mac: [u8; MAC_LEN],
}

/// Parsed encapsulated membership query from the AMT relay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelayQuery {
    Igmp(AmtIgmpv3MembershipQuery),
    Mld(AmtMldv2ListenerQuery),
}

impl RelayQuery {
    pub fn qqic_seconds(&self) -> u8 {
        match self {
            Self::Igmp(q) => q.qqic,
            Self::Mld(q) => q.qqic,
        }
    }
}

// ============================================================================
// URL Parsing & Access Configuration
// ============================================================================

/// Configuration options mirroring VLC's `amt-relay`, `amt-native-timeout`, and `network-caching`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AmtConfig {
    pub relay: String,
    /// Native multicast timeout in seconds (`amt-native-timeout`).
    pub native_timeout_sec: i64,
    /// Network caching in milliseconds (`network-caching`).
    pub network_caching_ms: i64,
    /// Anticipated payload MTU (default 1500 in `amt.c`).
    pub mtu: usize,
}

impl Default for AmtConfig {
    fn default() -> Self {
        Self {
            relay: AMT_DEFAULT_RELAY.to_string(),
            native_timeout_sec: AMT_DEFAULT_TIMEOUT_SEC,
            network_caching_ms: AMT_DEFAULT_NETWORK_CACHING_MS,
            mtu: 1500,
        }
    }
}

/// Parsed `amt://[source@]group[:port]` location.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AmtParsedUrl {
    pub mcast_src: Option<String>,
    pub mcast_group: String,
    pub bind_port: u16,
    pub server_port: u16,
}

/// Parses an AMT URL (`amt://[source@]group[:port]` or bare `[source@]group[:port]`).
pub fn parse_amt_url(url: &str) -> VlcResult<AmtParsedUrl> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err(VlcError::InvalidArg("empty AMT URL".to_string()));
    }

    let without_scheme = if let Some(idx) = trimmed.find("://") {
        let scheme = &trimmed[..idx];
        if !scheme.eq_ignore_ascii_case("amt") {
            return Err(VlcError::InvalidArg(format!("unsupported URL scheme: {scheme}")));
        }
        &trimmed[idx + 3..]
    } else {
        trimmed
    };

    // Strip optional path/query suffix
    let authority = without_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .trim();

    if authority.is_empty() {
        return Err(VlcError::InvalidArg(format!("missing multicast address in URL: {url}")));
    }

    let (raw_src, raw_group_port) = match authority.split_once('@') {
        Some((src, grp)) => (Some(src.trim()), grp.trim()),
        None => (None, authority),
    };

    if raw_group_port.is_empty() {
        return Err(VlcError::InvalidArg(format!("missing multicast group in URL: {url}")));
    }

    let (mcast_group, bind_port) = split_host_and_port(raw_group_port, AMT_DEFAULT_BIND_PORT)?;

    let mcast_src = match raw_src {
        Some(src) if !src.is_empty() => {
            let (src_host, _) = split_host_and_port(src, 0)?;
            if src_host == mcast_group {
                None
            } else {
                Some(src_host)
            }
        }
        _ => None,
    };

    Ok(AmtParsedUrl {
        mcast_src,
        mcast_group,
        bind_port,
        server_port: 0,
    })
}

fn split_host_and_port(input: &str, default_port: u16) -> VlcResult<(String, u16)> {
    if let Some(rest) = input.strip_prefix('[') {
        let close = rest
            .find(']')
            .ok_or_else(|| VlcError::InvalidArg(format!("unclosed IPv6 bracket in '{input}'")))?;
        let host = &rest[..close];
        if host.is_empty() {
            return Err(VlcError::InvalidArg(format!("empty IPv6 host in '{input}'")));
        }
        let after = &rest[close + 1..];
        if after.is_empty() {
            return Ok((host.to_string(), default_port));
        }
        let port_str = after
            .strip_prefix(':')
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid port suffix in '{input}'")))?;
        let port = port_str
            .parse::<u16>()
            .map_err(|_| VlcError::InvalidArg(format!("invalid port '{port_str}'")))?;
        return Ok((host.to_string(), if port > 0 { port } else { default_port }));
    }

    // Check if there's exactly one colon (host:port); multiple colons means bare IPv6 without brackets.
    let colon_count = input.bytes().filter(|&b| b == b':').count();
    if colon_count == 1 {
        if let Some((host, port_str)) = input.split_once(':') {
            if host.is_empty() {
                return Err(VlcError::InvalidArg(format!("empty host in '{input}'")));
            }
            let port = port_str
                .parse::<u16>()
                .map_err(|_| VlcError::InvalidArg(format!("invalid port '{port_str}'")))?;
            return Ok((host.to_string(), if port > 0 { port } else { default_port }));
        }
    }

    Ok((input.to_string(), default_port))
}

// ============================================================================
// Checksum & Header Builders (matching amt.c)
// ============================================================================

/// Computes the standard 16-bit one's complement Internet checksum over `buffer`.
///
/// Mirrors `get_checksum` in `amt.c` using big-endian 16-bit word accumulation so
/// the resulting checksum bytes are identical regardless of host endianness.
pub fn get_checksum(buffer: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    let mut chunks = buffer.chunks_exact(2);
    for chunk in &mut chunks {
        sum += u32::from(u16::from_be_bytes([chunk[0], chunk[1]]));
    }
    if let Some(&rem) = chunks.remainder().first() {
        sum += u32::from(u16::from_be_bytes([rem, 0]));
    }
    while (sum >> 16) != 0 {
        sum = (sum & 0xffff) + (sum >> 16);
    }
    !(sum as u16)
}

/// Computes the ICMPv6/MLDv2 checksum including the IPv6 pseudo-header to `FF02::16`.
///
/// Mirrors `ipv6_checksum` in `amt.c`.
pub fn ipv6_checksum(buffer: &[u8]) -> u16 {
    let mut pseudo_header = [0u8; 40];
    // Destination address: FF02::16 (All MLDv2-capable routers)
    pseudo_header[16] = 0xFF;
    pseudo_header[17] = 0x02;
    pseudo_header[31] = 0x16;
    let len_bytes = (buffer.len() as u32).to_be_bytes();
    pseudo_header[32..36].copy_from_slice(&len_bytes);
    pseudo_header[39] = IPV6_NEXT_HDR_ICMPV6;

    let mut sum: u32 = 0;
    for chunk in pseudo_header.chunks_exact(2) {
        sum += u32::from(u16::from_be_bytes([chunk[0], chunk[1]]));
    }
    let mut chunks = buffer.chunks_exact(2);
    for chunk in &mut chunks {
        sum += u32::from(u16::from_be_bytes([chunk[0], chunk[1]]));
    }
    if let Some(&rem) = chunks.remainder().first() {
        sum += u32::from(u16::from_be_bytes([rem, 0]));
    }
    while (sum >> 16) != 0 {
        sum = (sum & 0xffff) + (sum >> 16);
    }
    !(sum as u16)
}

/// Builds an MLDv2 Listener Report (`make_mld_report` in `amt.c`).
pub fn make_mld_report(
    leave: bool,
    group: Ipv6Addr,
    src: Ipv6Addr,
) -> AmtMldv2ListenerReport {
    let record_type = if leave {
        AMT_MLD_MCAST_ADDRESS_RECORD_TYPE_BLOCK_OLD_SOURCES
    } else {
        AMT_MLD_MCAST_ADDRESS_RECORD_TYPE_ALLOW_NEW_SOURCES
    };
    AmtMldv2ListenerReport {
        msg_type: AMT_MLD_REPORT_TYPE,
        code: 0,
        checksum: 0,
        num_records: 1,
        records: [AmtIpv6MulticastAddressRecord {
            record_type,
            aux_data_len: 0,
            num_srcs: 1,
            mcast_address: group,
            sources: vec![src],
            auxiliary_data: Vec::new(),
        }],
    }
}

/// Builds an IGMPv3 Membership Report header (`make_report` in `amt.c`).
pub fn make_report() -> AmtIgmpv3MembershipReport {
    AmtIgmpv3MembershipReport {
        msg_type: AMT_IGMPV3_MEMBERSHIP_REPORT_TYPEID,
        resv: 0,
        checksum: 0,
        resv2: 0,
        n_group_record: 1,
        grp: [AmtIgmpv3GroupRecord::default()],
    }
}

/// Builds an IPv4 Router-Alert header for IGMP encapsulation (`make_ip_header` in `amt.c`).
pub fn make_ip_header(dest_addr: Ipv4Addr) -> AmtIpAlertHeader {
    let mut header = AmtIpAlertHeader {
        ver_ihl: 0x46,
        tos: 0xc0,
        tot_len: (IP_HDR_IGMP_LEN + IGMP_REPORT_LEN) as u16,
        id: 0x00,
        frag_off: 0x0000,
        ttl: 0x01,
        protocol: 0x02,
        check: 0,
        src_addr: 0,
        dest_addr: u32::from(dest_addr),
        options: 0x0,
    };
    let raw = serialize_ip_alert_header(&header);
    header.check = get_checksum(&raw);
    header
}

/// Builds an IPv6 packet with Hop-by-Hop Router Alert option (`make_ipv6` in `amt.c`).
pub fn make_ipv6(payload_len: u16, dst: Ipv6Addr) -> AmtIpv6Packet {
    AmtIpv6Packet {
        version: 6,
        traffic_class: 0,
        flow_label: 0,
        payload_len,
        next_header: 0,
        hop_limit: 1,
        src_addr: Ipv6Addr::UNSPECIFIED,
        dst_addr: dst,
        hop_by_hop_option: Ipv6HopByHopOption {
            next_header: IPV6_NEXT_HDR_ICMPV6,
            length: 0,
            ra_type: 5,
            ra_length: 2,
            ra_router_alert: 0,
            po_type: 1,
            po_length: 0,
        },
    }
}

// ============================================================================
// Wire Serialization & Parsing
// ============================================================================

/// Serializes an IPv4 Router-Alert header (24 bytes).
pub fn serialize_ip_alert_header(h: &AmtIpAlertHeader) -> [u8; IP_HDR_IGMP_LEN] {
    let mut buf = [0u8; IP_HDR_IGMP_LEN];
    buf[0] = h.ver_ihl;
    buf[1] = h.tos;
    buf[2..4].copy_from_slice(&h.tot_len.to_be_bytes());
    buf[4..6].copy_from_slice(&h.id.to_be_bytes());
    buf[6..8].copy_from_slice(&h.frag_off.to_be_bytes());
    buf[8] = h.ttl;
    buf[9] = h.protocol;
    buf[10..12].copy_from_slice(&h.check.to_be_bytes());
    buf[12..16].copy_from_slice(&h.src_addr.to_be_bytes());
    buf[16..20].copy_from_slice(&h.dest_addr.to_be_bytes());
    buf[20..24].copy_from_slice(&h.options.to_be_bytes());
    buf
}

/// Serializes an IGMPv3 Membership Report (20 bytes) and populates its checksum.
pub fn serialize_igmp_report(report: &AmtIgmpv3MembershipReport) -> [u8; IGMP_REPORT_LEN] {
    let mut buf = [0u8; IGMP_REPORT_LEN];
    buf[0] = report.msg_type;
    buf[1] = report.resv;
    buf[2..4].copy_from_slice(&0u16.to_be_bytes());
    buf[4..6].copy_from_slice(&report.resv2.to_be_bytes());
    buf[6..8].copy_from_slice(&report.n_group_record.to_be_bytes());

    let grp = &report.grp[0];
    buf[8] = grp.record_type;
    buf[9] = grp.aux_data_len;
    buf[10..12].copy_from_slice(&grp.n_src.to_be_bytes());
    buf[12..16].copy_from_slice(&grp.ssm.to_be_bytes());
    buf[16..20].copy_from_slice(&grp.src_ip[0].to_be_bytes());

    let csum = get_checksum(&buf);
    buf[2..4].copy_from_slice(&csum.to_be_bytes());
    buf
}

/// Serializes an IPv6 packet with Hop-by-Hop option (`serialize_ipv6_pkt` in `amt.c`).
///
/// Returns bytes written (`48`) or `0` if `buf` is smaller than `IPV6_FIXED_HDR_LEN + IPV6_HOP_BY_HOP_OPTION_LEN`.
pub fn serialize_ipv6_pkt(ip: &AmtIpv6Packet, buf: &mut [u8]) -> usize {
    if buf.len() < IPV6_HOP_BY_HOP_OPTION_LEN + IPV6_FIXED_HDR_LEN {
        return 0;
    }

    let mut i = 0;
    buf[i] = (ip.version << 4) | (ip.traffic_class >> 4);
    i += 1;
    buf[i] = (ip.traffic_class & 0x0F) | (((ip.flow_label >> 16) & 0x0F) as u8);
    i += 1;
    buf[i] = ((ip.flow_label >> 8) & 0xFF) as u8;
    i += 1;
    buf[i] = (ip.flow_label & 0xFF) as u8;
    i += 1;

    buf[i..i + 2].copy_from_slice(&ip.payload_len.to_be_bytes());
    i += 2;
    buf[i] = ip.next_header;
    i += 1;
    buf[i] = ip.hop_limit;
    i += 1;

    buf[i..i + 16].copy_from_slice(&ip.src_addr.octets());
    i += 16;
    buf[i..i + 16].copy_from_slice(&ip.dst_addr.octets());
    i += 16;

    buf[i] = ip.hop_by_hop_option.next_header;
    i += 1;
    buf[i] = ip.hop_by_hop_option.length;
    i += 1;
    buf[i] = ip.hop_by_hop_option.ra_type;
    i += 1;
    buf[i] = ip.hop_by_hop_option.ra_length;
    i += 1;
    buf[i..i + 2].copy_from_slice(&ip.hop_by_hop_option.ra_router_alert.to_be_bytes());
    i += 2;
    buf[i] = ip.hop_by_hop_option.po_type;
    i += 1;
    buf[i] = ip.hop_by_hop_option.po_length;
    i += 1;

    i
}

/// Serializes an MLDv2 Listener Report and inserts the ICMPv6 checksum (`serialize_mld_report` in `amt.c`).
///
/// Returns bytes written (`44`) or `0` if `buf` is smaller than `MLD_REPORT_LEN`.
pub fn serialize_mld_report(report: &AmtMldv2ListenerReport, buf: &mut [u8]) -> usize {
    if buf.len() < MLD_REPORT_LEN {
        return 0;
    }

    let mut i = 0;
    buf[i] = report.msg_type;
    i += 1;
    buf[i] = report.code;
    i += 1;
    buf[i] = 0;
    i += 1;
    buf[i] = 0;
    i += 1;
    buf[i] = 0;
    i += 1;
    buf[i] = 0;
    i += 1;
    buf[i..i + 2].copy_from_slice(&report.num_records.to_be_bytes());
    i += 2;

    let rec = &report.records[0];
    buf[i] = rec.record_type;
    i += 1;
    buf[i] = rec.aux_data_len;
    i += 1;
    buf[i..i + 2].copy_from_slice(&rec.num_srcs.to_be_bytes());
    i += 2;
    buf[i..i + 16].copy_from_slice(&rec.mcast_address.octets());
    i += 16;
    let src_octets = rec.sources.first().copied().unwrap_or(Ipv6Addr::UNSPECIFIED).octets();
    buf[i..i + 16].copy_from_slice(&src_octets);
    i += 16;

    let checksum = ipv6_checksum(&buf[..MLD_REPORT_LEN]);
    buf[2..4].copy_from_slice(&checksum.to_be_bytes());

    i
}

/// Builds an AMT Relay Discovery message (`AMT_DISCO_MSG_LEN = 8` bytes).
pub fn build_relay_discovery_msg(nonce: u32) -> [u8; AMT_DISCO_MSG_LEN] {
    let mut buf = [0u8; AMT_DISCO_MSG_LEN];
    buf[0] = AMT_RELAY_DISCO;
    buf[4..8].copy_from_slice(&nonce.to_be_bytes());
    buf
}

/// Builds an AMT Request message (`AMT_REQUEST_MSG_LEN = 9` bytes).
pub fn build_relay_request_msg(nonce: u32, is_ipv6: bool) -> [u8; AMT_REQUEST_MSG_LEN] {
    let mut buf = [0u8; AMT_REQUEST_MSG_LEN];
    buf[0] = AMT_REQUEST;
    buf[1] = u8::from(is_ipv6);
    buf[4..8].copy_from_slice(&nonce.to_be_bytes());
    buf
}

/// Parses an AMT Relay Advertisement message (`amt_rcv_relay_adv` in `amt.c`).
pub fn parse_relay_adv_msg(pkt: &[u8], expected_nonce: u32, is_ipv6: bool) -> VlcResult<IpAddr> {
    let needed = if is_ipv6 { 8 + 16 } else { 8 + 4 };
    if pkt.len() < needed {
        return Err(VlcError::InvalidArg(format!(
            "AMT relay advertisement too short: {} bytes (expected at least {needed})",
            pkt.len()
        )));
    }
    if pkt[0] != AMT_RELAY_ADV {
        return Err(VlcError::InvalidArg(format!(
            "received message type {} is not AMT relay advertisement",
            pkt[0]
        )));
    }
    let rcv_nonce = u32::from_be_bytes([pkt[4], pkt[5], pkt[6], pkt[7]]);
    if rcv_nonce != expected_nonce {
        return Err(VlcError::InvalidArg(format!(
            "discovery nonces differ: expected 0x{expected_nonce:08x}, received 0x{rcv_nonce:08x}"
        )));
    }

    if is_ipv6 {
        let mut octets = [0u8; 16];
        octets.copy_from_slice(&pkt[8..24]);
        Ok(IpAddr::V6(Ipv6Addr::from(octets)))
    } else {
        Ok(IpAddr::V4(Ipv4Addr::new(pkt[8], pkt[9], pkt[10], pkt[11])))
    }
}

/// Parses an AMT Relay Membership Query message (`amt_rcv_relay_mem_query` in `amt.c`).
pub fn parse_relay_mem_query_msg(
    pkt: &[u8],
    expected_nonce: u32,
    is_ipv6: bool,
) -> VlcResult<(RelayMemQueryMsg, RelayQuery)> {
    if (!is_ipv6 && pkt.len() != RELAY_QUERY_MSG_LEN - 40)
        || (is_ipv6 && pkt.len() < RELAY_QUERY_MSG_LEN)
    {
        return Err(VlcError::InvalidArg(format!(
            "length of relay query message invalid: {} bytes",
            pkt.len()
        )));
    }

    let msg_type = pkt[0];
    let mut ucha_mac = [0u8; MAC_LEN];
    ucha_mac.copy_from_slice(&pkt[AMT_HDR_LEN..AMT_HDR_LEN + MAC_LEN]);
    let nonce_off = AMT_HDR_LEN + MAC_LEN;
    let ul_rcved_nonce = u32::from_be_bytes([
        pkt[nonce_off],
        pkt[nonce_off + 1],
        pkt[nonce_off + 2],
        pkt[nonce_off + 3],
    ]);

    if ul_rcved_nonce != expected_nonce {
        return Err(VlcError::InvalidArg(format!(
            "nonces differ: received 0x{ul_rcved_nonce:08x}, expected 0x{expected_nonce:08x}"
        )));
    }

    let header_meta = RelayMemQueryMsg {
        ul_rcved_nonce,
        msg_type,
        ucha_mac,
    };

    if !is_ipv6 {
        let shift = AMT_HDR_LEN + MAC_LEN + NONCE_LEN + IP_HDR_IGMP_LEN;
        let query = AmtIgmpv3MembershipQuery {
            msg_type: pkt[shift],
            max_resp_code: pkt[shift + 1],
            checksum: u16::from_be_bytes([pkt[shift + 2], pkt[shift + 3]]),
            ssm_ip: u32::from_be_bytes([
                pkt[shift + 4],
                pkt[shift + 5],
                pkt[shift + 6],
                pkt[shift + 7],
            ]),
            s_qrv: pkt[shift + 8],
            qqic: if pkt[shift + 9] == 0 {
                DEFAULT_QQIC_SEC
            } else {
                pkt[shift + 9]
            },
            n_src: u16::from_be_bytes([pkt[shift + 10], pkt[shift + 11]]),
            src_ip: Vec::new(),
        };
        Ok((header_meta, RelayQuery::Igmp(query)))
    } else {
        let mut offset =
            AMT_HDR_LEN + MAC_LEN + NONCE_LEN + IPV6_FIXED_HDR_LEN + IPV6_HOP_BY_HOP_OPTION_LEN;
        let mld_type = pkt[offset];
        offset += 1;
        let code = pkt[offset];
        offset += 1;
        let checksum = u16::from_be_bytes([pkt[offset], pkt[offset + 1]]);
        offset += 2;
        let max_resp_code = u16::from_be_bytes([pkt[offset], pkt[offset + 1]]);
        offset += 4; // +2 for max_resp_code, +2 for reserved

        let mut addr_octets = [0u8; 16];
        addr_octets.copy_from_slice(&pkt[offset..offset + 16]);
        let mcast_address = Ipv6Addr::from(addr_octets);
        offset += 16;

        let qrv = pkt[offset] & 0x07;
        let s_flag = (pkt[offset] & (1 << 3)) != 0;
        offset += 1;

        let qqic_raw = pkt[offset];
        offset += 1;
        let qqic = if qqic_raw == 0 { DEFAULT_QQIC_SEC } else { qqic_raw };

        let num_srcs = u16::from_be_bytes([pkt[offset], pkt[offset + 1]]);
        offset += 2;

        if usize::from(num_srcs) > AMT_IPV6_MAX_NUM_SOURCES {
            return Err(VlcError::InvalidArg(format!(
                "too many source addresses in MLD query ({num_srcs} > {AMT_IPV6_MAX_NUM_SOURCES})"
            )));
        }

        let needed_end = offset + usize::from(num_srcs) * 16;
        if pkt.len() < needed_end {
            return Err(VlcError::InvalidArg(format!(
                "MLD query truncated for {num_srcs} sources"
            )));
        }

        let mut srcs = Vec::with_capacity(usize::from(num_srcs));
        for _ in 0..num_srcs {
            let mut src_octets = [0u8; 16];
            src_octets.copy_from_slice(&pkt[offset..offset + 16]);
            srcs.push(Ipv6Addr::from(src_octets));
            offset += 16;
        }

        Ok((
            header_meta,
            RelayQuery::Mld(AmtMldv2ListenerQuery {
                msg_type: mld_type,
                code,
                checksum,
                max_resp_code,
                mcast_address,
                s_flag,
                qrv,
                qqic,
                num_srcs,
                srcs,
            }),
        ))
    }
}

/// Builds an AMT Membership Update message (`amt_send_mem_update` in `amt.c`).
pub fn build_mem_update_msg(
    mac: [u8; MAC_LEN],
    nonce: u32,
    mcast_group: IpAddr,
    mcast_src: Option<IpAddr>,
    leave: bool,
) -> VlcResult<Vec<u8>> {
    let amt_hdr_len = MAC_LEN + NONCE_LEN + AMT_HDR_LEN;
    let ipv6_hdr_len = IPV6_HOP_BY_HOP_OPTION_LEN + IPV6_FIXED_HDR_LEN;

    match mcast_group {
        IpAddr::V4(group_v4) => {
            let total_len = amt_hdr_len + IP_HDR_IGMP_LEN + IGMP_REPORT_LEN;
            let mut buf = vec![0u8; total_len];
            buf[0] = AMT_MEM_UPD;
            buf[2..8].copy_from_slice(&mac);
            buf[8..12].copy_from_slice(&nonce.to_be_bytes());

            let all_hosts: Ipv4Addr = MCAST_ALLHOSTS
                .parse()
                .map_err(|_| VlcError::Generic("invalid MCAST_ALLHOSTS".to_string()))?;
            let ip_head = make_ip_header(all_hosts);
            buf[12..12 + IP_HDR_IGMP_LEN].copy_from_slice(&serialize_ip_alert_header(&ip_head));

            let src_u32 = match mcast_src {
                Some(IpAddr::V4(src_v4)) if !src_v4.is_unspecified() => Some(u32::from(src_v4)),
                _ => None,
            };

            let mut report = make_report();
            report.grp[0] = match src_u32 {
                Some(src_addr) => AmtIgmpv3GroupRecord {
                    record_type: if leave { AMT_IGMP_BLOCK } else { AMT_IGMP_INCLUDE },
                    aux_data_len: 0,
                    n_src: 1,
                    ssm: u32::from(group_v4),
                    src_ip: [src_addr],
                },
                None => AmtIgmpv3GroupRecord {
                    record_type: if leave {
                        AMT_IGMP_INCLUDE_CHANGE
                    } else {
                        AMT_IGMP_EXCLUDE_CHANGE
                    },
                    aux_data_len: 0,
                    n_src: 0,
                    ssm: u32::from(group_v4),
                    src_ip: [0],
                },
            };

            let igmp_bytes = serialize_igmp_report(&report);
            buf[12 + IP_HDR_IGMP_LEN..total_len].copy_from_slice(&igmp_bytes);
            Ok(buf)
        }
        IpAddr::V6(group_v6) => {
            let total_len = amt_hdr_len + ipv6_hdr_len + MLD_REPORT_LEN;
            let mut buf = vec![0u8; total_len];
            buf[0] = AMT_MEM_UPD;
            buf[2..8].copy_from_slice(&mac);
            buf[8..12].copy_from_slice(&nonce.to_be_bytes());

            let all_mld_routers: Ipv6Addr = MCAST_ALL_MLDV2_CAP_ROUTERS
                .parse()
                .map_err(|_| VlcError::Generic("invalid MCAST_ALL_MLDV2_CAP_ROUTERS".to_string()))?;
            let ip6 = make_ipv6(
                (IPV6_HOP_BY_HOP_OPTION_LEN + MLD_REPORT_LEN) as u16,
                all_mld_routers,
            );
            let src_v6 = match mcast_src {
                Some(IpAddr::V6(s)) => s,
                _ => Ipv6Addr::UNSPECIFIED,
            };
            let report = make_mld_report(leave, group_v6, src_v6);

            let written_ip6 = serialize_ipv6_pkt(&ip6, &mut buf[amt_hdr_len..amt_hdr_len + ipv6_hdr_len]);
            if written_ip6 == 0 {
                return Err(VlcError::Generic("could not serialize IPv6 packet".to_string()));
            }
            let written_mld = serialize_mld_report(
                &report,
                &mut buf[amt_hdr_len + written_ip6..amt_hdr_len + written_ip6 + MLD_REPORT_LEN],
            );
            if written_mld == 0 {
                return Err(VlcError::Generic("could not serialize MLD report".to_string()));
            }
            Ok(buf)
        }
    }
}

/// Decapsulates an `AMT_MULT_DATA` packet into its inner UDP payload (`BlockAMT` in `amt.c`).
pub fn extract_amt_multicast_payload(
    pkt: &[u8],
    is_ipv6_group: bool,
    fragment_id: &mut Option<u32>,
) -> VlcResult<VlcFrame> {
    let tunnel = UDP_HDR_LEN
        + AMT_HDR_LEN
        + if is_ipv6_group {
            IPV6_FIXED_HDR_LEN
        } else {
            IP_HDR_LEN
        };

    let len = pkt.len();
    if len < tunnel || pkt[0] != AMT_MULT_DATA {
        return Err(VlcError::InvalidArg(format!(
            "invalid AMT multicast data packet (len={len}, tunnel={tunnel}, type=0x{:02x})",
            pkt.first().copied().unwrap_or(0)
        )));
    }

    let ip_ver = pkt[AMT_HDR_LEN] >> 4;
    let mut payload_len: usize;
    let mut is_fragmented = false;

    if ip_ver == 4 {
        let tot_len = usize::from(u16::from_be_bytes([pkt[AMT_HDR_LEN + 2], pkt[AMT_HDR_LEN + 3]]));
        let ihl = 4 * usize::from(pkt[AMT_HDR_LEN] & 0x0F);
        if tot_len < ihl {
            return Err(VlcError::InvalidArg(
                "IPv4 total length smaller than IHL".to_string(),
            ));
        }
        payload_len = tot_len - ihl;
    } else if ip_ver == 6 {
        payload_len = usize::from(u16::from_be_bytes([pkt[AMT_HDR_LEN + 4], pkt[AMT_HDR_LEN + 5]]));
        let mut next_hdr = pkt[AMT_HDR_LEN + 6];
        is_fragmented = next_hdr == IPV6_NEXT_HDR_FRAGMENT;

        if is_fragmented {
            if len < tunnel + 8 {
                return Err(VlcError::InvalidArg(format!(
                    "IPv6 fragmented AMT packet too short: {len} < {}",
                    tunnel + 8
                )));
            }
            let frag_off = AMT_HDR_LEN + IPV6_FIXED_HDR_LEN;
            let frag_id = u32::from_be_bytes([
                pkt[frag_off + 4],
                pkt[frag_off + 5],
                pkt[frag_off + 6],
                pkt[frag_off + 7],
            ]);

            if fragment_id.is_none() {
                // First fragment: IPv6 header payload_len covers all fragments; compute this fragment's payload.
                payload_len = len - (tunnel + 8);
                *fragment_id = Some(frag_id);
                next_hdr = pkt[frag_off];
                if next_hdr != IP_PROTO_UDP {
                    return Err(VlcError::InvalidArg(format!(
                        "unexpected next header in IPv6 fragment header: {next_hdr}"
                    )));
                }
            } else {
                if payload_len < 8 {
                    return Err(VlcError::InvalidArg(format!(
                        "fragmented IPv6 payload_len {payload_len} < 8"
                    )));
                }
                payload_len -= 8;
            }

            // Clear fragment tracking when More Fragments (MF) bit is 0.
            if (pkt[frag_off + 3] & 1) == 0 {
                *fragment_id = None;
            }
        }
    } else {
        return Err(VlcError::InvalidArg(format!(
            "unexpected IP version in tunneled AMT data: {ip_ver}"
        )));
    }

    if !is_fragmented {
        if payload_len < UDP_HDR_LEN {
            return Err(VlcError::InvalidArg(
                "non-fragmented payload smaller than UDP header".to_string(),
            ));
        }
        payload_len -= UDP_HDR_LEN;
    }

    if payload_len == 0 || payload_len > len {
        return Err(VlcError::InvalidArg(format!(
            "unrealistic AMT payload length {payload_len} for packet of {len} bytes"
        )));
    }

    let shift = len - payload_len;
    if shift < tunnel && !is_fragmented {
        return Err(VlcError::InvalidArg(format!(
            "unrealistic IP payload length: {len} received, {payload_len} payload, tunnel={tunnel}"
        )));
    }

    Ok(VlcFrame::new(pkt[shift..len].to_vec()))
}

// ============================================================================
// Stream Control Interface
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum StreamControl {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetPtsDelay,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamControlResult {
    Bool(bool),
    PtsDelay(VlcTick),
}

// ============================================================================
// AMT Access State Machine & UDP Tunneling
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AmtTunnelState {
    NativeMulticast,
    AmtTunneled,
    Closed,
}

/// Pure-Rust representation of `access_sys_t` + `stream_t` for AMT access.
pub struct AmtAccess {
    pub config: AmtConfig,
    pub parsed_url: AmtParsedUrl,
    pub mcast_group_addr: SocketAddr,
    pub mcast_src_addr: Option<SocketAddr>,
    pub relay_disco_addr: Option<SocketAddr>,
    pub relay_mem_query_msg: RelayMemQueryMsg,
    pub relay_query: Option<RelayQuery>,
    pub mtu: usize,
    pub glob_ul_nonce: u32,
    pub try_amt: bool,
    pub state: AmtTunnelState,
    fragment_id: Option<u32>,
    native_socket: Option<UdpSocket>,
    amt_socket: Option<UdpSocket>,
    query_socket: Option<UdpSocket>,
    next_update_at: Option<Instant>,
}

impl AmtAccess {
    /// Opens an AMT access stream (`Open` in `amt.c`).
    pub fn open(url: &str, config: AmtConfig, preparsing: bool) -> VlcResult<Self> {
        if preparsing {
            return Err(VlcError::Generic(
                "AMT access does not support preparsing".to_string(),
            ));
        }

        let parsed_url = parse_amt_url(url)?;
        let mcast_group_addr =
            resolve_first_addr(&parsed_url.mcast_group, AMT_PORT, None)?;

        let want_v6 = mcast_group_addr.is_ipv6();
        let mcast_src_addr = match &parsed_url.mcast_src {
            Some(src) => Some(resolve_first_addr(src, AMT_PORT, Some(want_v6))?),
            None => None,
        };

        let bind_ip: IpAddr = if want_v6 {
            IpAddr::V6(Ipv6Addr::UNSPECIFIED)
        } else {
            IpAddr::V4(Ipv4Addr::UNSPECIFIED)
        };
        let bind_addr = SocketAddr::new(bind_ip, parsed_url.bind_port);
        let native_socket = UdpSocket::bind(bind_addr)
            .map_err(|e| VlcError::Io(format!("failed to bind native UDP socket {bind_addr}: {e}")))?;

        let timeout_dur = if config.native_timeout_sec > 0 {
            Some(Duration::from_secs(config.native_timeout_sec as u64))
        } else {
            None
        };
        native_socket
            .set_read_timeout(timeout_dur)
            .map_err(|e| VlcError::Io(format!("failed to set socket timeout: {e}")))?;

        // Join native multicast group where supported by the OS socket.
        match (mcast_group_addr.ip(), mcast_src_addr.map(|s| s.ip())) {
            (IpAddr::V4(grp), _) => {
                let _ = native_socket.join_multicast_v4(&grp, &Ipv4Addr::UNSPECIFIED);
            }
            (IpAddr::V6(grp), _) => {
                let _ = native_socket.join_multicast_v6(&grp, 0);
            }
        }

        let mtu = config.mtu;
        Ok(Self {
            config,
            parsed_url,
            mcast_group_addr,
            mcast_src_addr,
            relay_disco_addr: None,
            relay_mem_query_msg: RelayMemQueryMsg::default(),
            relay_query: None,
            mtu,
            glob_ul_nonce: 0,
            try_amt: false,
            state: AmtTunnelState::NativeMulticast,
            fragment_id: None,
            native_socket: Some(native_socket),
            amt_socket: None,
            query_socket: None,
            next_update_at: None,
        })
    }

    /// Handles VLC stream control queries (`Control` in `amt.c`).
    pub fn control(&self, query: StreamControl) -> VlcResult<StreamControlResult> {
        match query {
            StreamControl::CanSeek
            | StreamControl::CanFastSeek
            | StreamControl::CanPause
            | StreamControl::CanControlPace => Ok(StreamControlResult::Bool(false)),
            StreamControl::GetPtsDelay => {
                Ok(StreamControlResult::PtsDelay(vlc_tick_from_ms(
                    self.config.network_caching_ms,
                )))
            }
        }
    }

    /// Reads the next multicast packet, falling back to an AMT tunnel on native timeout (`BlockAMT` in `amt.c`).
    ///
    /// Returns `Ok(None)` on EOF (when tunneled AMT receives time out).
    pub fn block_amt(&mut self) -> VlcResult<Option<VlcFrame>> {
        if self.state == AmtTunnelState::Closed {
            return Ok(None);
        }

        self.maybe_send_periodic_update()?;

        let is_v6 = self.mcast_group_addr.is_ipv6();
        let tunnel = UDP_HDR_LEN
            + AMT_HDR_LEN
            + if is_v6 {
                IPV6_FIXED_HDR_LEN
            } else {
                IP_HDR_LEN
            };
        let mut buf = vec![0u8; self.mtu + tunnel];

        if !self.try_amt {
            let sock = self
                .native_socket
                .as_ref()
                .ok_or_else(|| VlcError::Io("native multicast socket not open".to_string()))?;

            match sock.recv_from(&mut buf) {
                Ok((len, _src)) => {
                    if len == 0 {
                        return Err(VlcError::Io("native recv_from returned 0 bytes".to_string()));
                    }
                    buf.truncate(len);
                    return Ok(Some(VlcFrame::new(buf)));
                }
                Err(e)
                    if e.kind() == io::ErrorKind::TimedOut
                        || e.kind() == io::ErrorKind::WouldBlock =>
                {
                    self.open_amt_tunnel()?;
                }
                Err(e) => {
                    return Err(VlcError::Io(format!("native multicast recv error: {e}")));
                }
            }
        }

        let amt_sock = self
            .amt_socket
            .as_ref()
            .ok_or_else(|| VlcError::Io("AMT socket not open".to_string()))?;

        match amt_sock.recv(&mut buf) {
            Ok(len) => {
                buf.truncate(len);
                let frame =
                    extract_amt_multicast_payload(&buf, is_v6, &mut self.fragment_id)?;
                Ok(Some(frame))
            }
            Err(e)
                if e.kind() == io::ErrorKind::TimedOut
                    || e.kind() == io::ErrorKind::WouldBlock =>
            {
                Ok(None)
            }
            Err(e) => Err(VlcError::Io(format!("AMT recv error: {e}"))),
        }
    }

    /// Performs the 3-way AMT handshake with the configured relay (`open_amt_tunnel` in `amt.c`).
    pub fn open_amt_tunnel(&mut self) -> VlcResult<()> {
        self.try_amt = true;
        let relay_addrs: Vec<SocketAddr> = (self.config.relay.as_str(), AMT_PORT)
            .to_socket_addrs()
            .map_err(|e| {
                VlcError::NotFound(format!("could not find relay {}: {e}", self.config.relay))
            })?
            .collect();

        if relay_addrs.is_empty() {
            return Err(VlcError::NotFound(format!(
                "no addresses resolved for relay {}",
                self.config.relay
            )));
        }

        let timeout_dur = if self.config.native_timeout_sec > 0 {
            Some(Duration::from_secs(self.config.native_timeout_sec as u64))
        } else {
            None
        };

        for relay_addr in relay_addrs {
            self.relay_disco_addr = Some(relay_addr);
            if self.amt_sockets_init(relay_addr, timeout_dur).is_err() {
                continue;
            }

            if self.amt_send_relay_discovery_msg(relay_addr).is_err() {
                continue;
            }

            if !self.amt_rcv_relay_adv()? {
                continue;
            }

            if self.amt_send_relay_request().is_err() {
                continue;
            }

            if !self.amt_rcv_relay_mem_query()? {
                continue;
            }

            self.amt_send_mem_update(false)?;

            // Confirm first UDP packet can be pulled from the relay
            let is_v6 = self.mcast_group_addr.is_ipv6();
            let tunnel = UDP_HDR_LEN
                + AMT_HDR_LEN
                + if is_v6 {
                    IPV6_FIXED_HDR_LEN
                } else {
                    IP_HDR_LEN
                };
            let mut probe = vec![0u8; self.mtu + tunnel];
            let Some(amt_sock) = self.amt_socket.as_ref() else {
                continue;
            };
            match amt_sock.recv(&mut probe) {
                Ok(len) if len >= tunnel && probe[0] == AMT_MULT_DATA => {
                    self.state = AmtTunnelState::AmtTunneled;
                    self.schedule_next_update();
                    return Ok(());
                }
                _ => continue,
            }
        }

        self.next_update_at = None;
        Err(VlcError::Timeout)
    }

    /// Sends an IGMP/MLD Membership Update (`amt_send_mem_update` in `amt.c`).
    pub fn amt_send_mem_update(&self, leave: bool) -> VlcResult<()> {
        let amt_sock = self
            .amt_socket
            .as_ref()
            .ok_or_else(|| VlcError::Io("AMT socket not initialized".to_string()))?;

        let msg = build_mem_update_msg(
            self.relay_mem_query_msg.ucha_mac,
            self.glob_ul_nonce,
            self.mcast_group_addr.ip(),
            self.mcast_src_addr.map(|s| s.ip()),
            leave,
        )?;

        amt_sock
            .send(&msg)
            .map_err(|e| VlcError::Io(format!("failed to send AMT membership update: {e}")))?;
        Ok(())
    }

    /// Closes the AMT access and sends a leave update if tunneled (`Close` in `amt.c`).
    pub fn close(&mut self) -> VlcResult<()> {
        self.next_update_at = None;
        if self.try_amt && self.amt_socket.is_some() {
            let _ = self.amt_send_mem_update(true);
        }
        self.amt_socket = None;
        self.query_socket = None;
        self.native_socket = None;
        self.state = AmtTunnelState::Closed;
        Ok(())
    }

    fn amt_sockets_init(
        &mut self,
        relay_addr: SocketAddr,
        timeout: Option<Duration>,
    ) -> VlcResult<()> {
        let bind_ip: IpAddr = if relay_addr.is_ipv6() {
            IpAddr::V6(Ipv6Addr::UNSPECIFIED)
        } else {
            IpAddr::V4(Ipv4Addr::UNSPECIFIED)
        };
        let bind_any = SocketAddr::new(bind_ip, 0);

        let amt_sock = UdpSocket::bind(bind_any)
            .map_err(|e| VlcError::Io(format!("failed to bind AMT UDP socket: {e}")))?;
        amt_sock
            .set_read_timeout(timeout)
            .map_err(|e| VlcError::Io(format!("failed to set AMT socket timeout: {e}")))?;

        let query_sock = UdpSocket::bind(bind_any)
            .map_err(|e| VlcError::Io(format!("failed to bind AMT query socket: {e}")))?;

        self.amt_socket = Some(amt_sock);
        self.query_socket = Some(query_sock);
        Ok(())
    }

    fn amt_send_relay_discovery_msg(&mut self, relay_addr: SocketAddr) -> VlcResult<()> {
        self.glob_ul_nonce = generate_nonce();
        let msg = build_relay_discovery_msg(self.glob_ul_nonce);
        let amt_sock = self
            .amt_socket
            .as_ref()
            .ok_or_else(|| VlcError::Io("AMT socket not initialized".to_string()))?;
        amt_sock
            .send_to(&msg, relay_addr)
            .map_err(|e| VlcError::Io(format!("sendto relay discovery failed: {e}")))?;
        Ok(())
    }

    fn amt_rcv_relay_adv(&self) -> VlcResult<bool> {
        let amt_sock = self
            .amt_socket
            .as_ref()
            .ok_or_else(|| VlcError::Io("AMT socket not initialized".to_string()))?;
        let mut pkt = [0u8; RELAY_ADV_MSG_LEN];
        let (len, _) = match amt_sock.recv_from(&mut pkt) {
            Ok(res) => res,
            Err(e)
                if e.kind() == io::ErrorKind::TimedOut
                    || e.kind() == io::ErrorKind::WouldBlock =>
            {
                return Ok(false);
            }
            Err(e) => return Err(VlcError::Io(format!("recv relay adv failed: {e}"))),
        };

        let is_v6 = self
            .relay_disco_addr
            .is_some_and(|addr| addr.is_ipv6());
        let relay_ip = match parse_relay_adv_msg(&pkt[..len], self.glob_ul_nonce, is_v6) {
            Ok(ip) => ip,
            Err(_) => return Ok(false),
        };

        let connect_addr = SocketAddr::new(relay_ip, AMT_PORT);
        amt_sock
            .connect(connect_addr)
            .map_err(|e| VlcError::Io(format!("error connecting AMT UDP socket: {e}")))?;
        Ok(true)
    }

    fn amt_send_relay_request(&self) -> VlcResult<()> {
        let amt_sock = self
            .amt_socket
            .as_ref()
            .ok_or_else(|| VlcError::Io("AMT socket not initialized".to_string()))?;
        let msg = build_relay_request_msg(self.glob_ul_nonce, self.mcast_group_addr.is_ipv6());
        amt_sock
            .send(&msg)
            .map_err(|e| VlcError::Io(format!("error sending relay request: {e}")))?;
        Ok(())
    }

    fn amt_rcv_relay_mem_query(&mut self) -> VlcResult<bool> {
        let amt_sock = self
            .amt_socket
            .as_ref()
            .ok_or_else(|| VlcError::Io("AMT socket not initialized".to_string()))?;
        let mut pkt = vec![0u8; RELAY_QUERY_MSG_LEN + AMT_IPV6_MAX_NUM_SOURCES * 16];
        let len = match amt_sock.recv(&mut pkt) {
            Ok(n) => n,
            Err(e)
                if e.kind() == io::ErrorKind::TimedOut
                    || e.kind() == io::ErrorKind::WouldBlock =>
            {
                return Ok(false);
            }
            Err(e) => return Err(VlcError::Io(format!("recv relay query failed: {e}"))),
        };

        let is_v6 = self.mcast_group_addr.is_ipv6();
        match parse_relay_mem_query_msg(&pkt[..len], self.glob_ul_nonce, is_v6) {
            Ok((msg, query)) => {
                self.relay_mem_query_msg = msg;
                self.relay_query = Some(query);
                Ok(true)
            }
            Err(_) => Ok(false),
        }
    }

    fn schedule_next_update(&mut self) {
        if let Some(query) = &self.relay_query {
            let secs = u64::from(query.qqic_seconds());
            self.next_update_at = Some(Instant::now() + Duration::from_secs(secs));
        }
    }

    fn maybe_send_periodic_update(&mut self) -> VlcResult<()> {
        if let Some(due) = self.next_update_at {
            if Instant::now() >= due {
                self.amt_send_mem_update(false)?;
                self.schedule_next_update();
            }
        }
        Ok(())
    }
}

impl Drop for AmtAccess {
    fn drop(&mut self) {
        if self.state != AmtTunnelState::Closed {
            let _ = self.close();
        }
    }
}

fn resolve_first_addr(host: &str, port: u16, prefer_ipv6: Option<bool>) -> VlcResult<SocketAddr> {
    let addrs: Vec<SocketAddr> = (host, port)
        .to_socket_addrs()
        .map_err(|e| VlcError::NotFound(format!("could not resolve '{host}': {e}")))?
        .collect();

    if let Some(want_v6) = prefer_ipv6 {
        if let Some(found) = addrs.iter().copied().find(|a| a.is_ipv6() == want_v6) {
            return Ok(found);
        }
    }

    addrs
        .into_iter()
        .next()
        .ok_or_else(|| VlcError::NotFound(format!("no addresses returned for '{host}'")))
}

fn generate_nonce() -> u32 {
    let mut hasher = RandomState::new().build_hasher();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    hasher.write_u128(nanos);
    (hasher.finish() as u32) ^ ((hasher.finish() >> 32) as u32)
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_amt_url_ssm_asm_and_ipv6() {
        let asm_v4 = parse_amt_url("amt://233.252.0.1:5000").unwrap();
        assert_eq!(asm_v4.mcast_src, None);
        assert_eq!(asm_v4.mcast_group, "233.252.0.1");
        assert_eq!(asm_v4.bind_port, 5000);

        let ssm_v4 = parse_amt_url("amt://198.51.100.2@232.0.0.10").unwrap();
        assert_eq!(ssm_v4.mcast_src.as_deref(), Some("198.51.100.2"));
        assert_eq!(ssm_v4.mcast_group, "232.0.0.10");
        assert_eq!(ssm_v4.bind_port, AMT_DEFAULT_BIND_PORT);

        let ssm_v6 = parse_amt_url("amt://[2001:db8::1]@[ff3e::1234]:4321").unwrap();
        assert_eq!(ssm_v6.mcast_src.as_deref(), Some("2001:db8::1"));
        assert_eq!(ssm_v6.mcast_group, "ff3e::1234");
        assert_eq!(ssm_v6.bind_port, 4321);

        assert!(parse_amt_url("http://233.252.0.1").is_err());
    }

    #[test]
    fn test_checksum_and_ipv4_igmp_membership_update() {
        let mac = [0x01, 0x02, 0x03, 0x04, 0x05, 0x06];
        let nonce = 0x1234_5678;
        let group = IpAddr::V4(Ipv4Addr::new(232, 1, 2, 3));
        let src = Some(IpAddr::V4(Ipv4Addr::new(192, 0, 2, 10)));

        let pkt = build_mem_update_msg(mac, nonce, group, src, false).unwrap();
        assert_eq!(pkt.len(), MAC_LEN + NONCE_LEN + AMT_HDR_LEN + IP_HDR_IGMP_LEN + IGMP_REPORT_LEN);
        assert_eq!(pkt[0], AMT_MEM_UPD);
        assert_eq!(&pkt[2..8], &mac);
        assert_eq!(&pkt[8..12], &nonce.to_be_bytes());

        // Verify IPv4 header checksum and IGMPv3 report checksum both fold to 0
        let ip_hdr = &pkt[12..12 + IP_HDR_IGMP_LEN];
        assert_eq!(get_checksum(ip_hdr), 0);

        let igmp = &pkt[12 + IP_HDR_IGMP_LEN..];
        assert_eq!(igmp[0], AMT_IGMPV3_MEMBERSHIP_REPORT_TYPEID);
        assert_eq!(igmp[8], AMT_IGMP_INCLUDE);
        assert_eq!(get_checksum(igmp), 0);
    }

    #[test]
    fn test_ipv6_mld_membership_update_and_relay_handshake_codecs() {
        let nonce = 0xDEAD_BEEF;
        let disco = build_relay_discovery_msg(nonce);
        assert_eq!(disco[0], AMT_RELAY_DISCO);
        assert_eq!(&disco[4..8], &nonce.to_be_bytes());

        let req = build_relay_request_msg(nonce, true);
        assert_eq!(req[0], AMT_REQUEST);
        assert_eq!(req[1], 1);
        assert_eq!(&req[4..8], &nonce.to_be_bytes());

        let mut adv = [0u8; RELAY_ADV_MSG_LEN];
        adv[0] = AMT_RELAY_ADV;
        adv[4..8].copy_from_slice(&nonce.to_be_bytes());
        adv[8..12].copy_from_slice(&[198, 51, 100, 42]);
        assert_eq!(
            parse_relay_adv_msg(&adv, nonce, false).unwrap(),
            IpAddr::V4(Ipv4Addr::new(198, 51, 100, 42))
        );

        let mac = [0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF];
        let group_v6 = IpAddr::V6("ff3e::8000:1".parse().unwrap());
        let src_v6 = Some(IpAddr::V6("2001:db8::5".parse().unwrap()));
        let mld_upd = build_mem_update_msg(mac, nonce, group_v6, src_v6, true).unwrap();
        assert_eq!(
            mld_upd.len(),
            AMT_HDR_LEN + MAC_LEN + NONCE_LEN + IPV6_FIXED_HDR_LEN + IPV6_HOP_BY_HOP_OPTION_LEN + MLD_REPORT_LEN
        );
        let mld_offset = AMT_HDR_LEN + MAC_LEN + NONCE_LEN + IPV6_FIXED_HDR_LEN + IPV6_HOP_BY_HOP_OPTION_LEN;
        assert_eq!(mld_upd[mld_offset], AMT_MLD_REPORT_TYPE);
        assert_eq!(mld_upd[mld_offset + 8], AMT_MLD_MCAST_ADDRESS_RECORD_TYPE_BLOCK_OLD_SOURCES);
        assert_eq!(ipv6_checksum(&mld_upd[mld_offset..]), 0);
    }

    #[test]
    fn test_relay_mem_query_parsing_v4_and_v6() {
        let nonce: u32 = 0xCAFE_BABE;
        let mac = [0x10, 0x20, 0x30, 0x40, 0x50, 0x60];

        // IPv4 query packet (RELAY_QUERY_MSG_LEN - 40 = 48 bytes)
        let mut q4 = vec![0u8; RELAY_QUERY_MSG_LEN - 40];
        q4[0] = AMT_MEM_QUERY;
        q4[2..8].copy_from_slice(&mac);
        q4[8..12].copy_from_slice(&nonce.to_be_bytes());
        let igmp_off = AMT_HDR_LEN + MAC_LEN + NONCE_LEN + IP_HDR_IGMP_LEN;
        q4[igmp_off] = AMT_IGMPV3_MEMBERSHIP_QUERY_TYPEID;
        q4[igmp_off + 9] = 0; // should default to 125s

        let (meta4, parsed4) = parse_relay_mem_query_msg(&q4, nonce, false).unwrap();
        assert_eq!(meta4.ucha_mac, mac);
        assert_eq!(parsed4.qqic_seconds(), 125);

        // IPv6 query packet with 1 source (88 + 16 = 104 bytes)
        let mut q6 = vec![0u8; RELAY_QUERY_MSG_LEN + 16];
        q6[0] = AMT_MEM_QUERY;
        q6[2..8].copy_from_slice(&mac);
        q6[8..12].copy_from_slice(&nonce.to_be_bytes());
        let mld_off = AMT_HDR_LEN + MAC_LEN + NONCE_LEN + IPV6_FIXED_HDR_LEN + IPV6_HOP_BY_HOP_OPTION_LEN;
        q6[mld_off] = AMT_MLD_QUERY_TYPE;
        q6[mld_off + 24] = 0x0A; // s_flag=1, qrv=2
        q6[mld_off + 25] = 60;   // qqic=60
        q6[mld_off + 26..mld_off + 28].copy_from_slice(&1u16.to_be_bytes());
        let src_ip: Ipv6Addr = "2001:db8::99".parse().unwrap();
        q6[mld_off + 28..mld_off + 44].copy_from_slice(&src_ip.octets());

        let (_, parsed6) = parse_relay_mem_query_msg(&q6, nonce, true).unwrap();
        match parsed6 {
            RelayQuery::Mld(mld) => {
                assert!(mld.s_flag);
                assert_eq!(mld.qrv, 2);
                assert_eq!(mld.qqic, 60);
                assert_eq!(mld.srcs, vec![src_ip]);
            }
            RelayQuery::Igmp(_) => panic!("expected MLD query"),
        }
    }

    #[test]
    fn test_extract_amt_multicast_payload_ipv4_and_fragmented_ipv6() {
        let mut frag_id = None;
        let payload = b"TS_PAYLOAD_DATA";
        let udp_plus_payload = (UDP_HDR_LEN + payload.len()) as u16;
        let ip_tot_len = (IP_HDR_LEN as u16) + udp_plus_payload;

        let mut pkt4 = vec![0u8; AMT_HDR_LEN + IP_HDR_LEN + UDP_HDR_LEN + payload.len()];
        pkt4[0] = AMT_MULT_DATA;
        pkt4[AMT_HDR_LEN] = 0x45; // IPv4, IHL=5 (20 bytes)
        pkt4[AMT_HDR_LEN + 2..AMT_HDR_LEN + 4].copy_from_slice(&ip_tot_len.to_be_bytes());
        let pay_off = AMT_HDR_LEN + IP_HDR_LEN + UDP_HDR_LEN;
        pkt4[pay_off..].copy_from_slice(payload);

        let frame = extract_amt_multicast_payload(&pkt4, false, &mut frag_id).unwrap();
        assert_eq!(frame.data, payload);
        assert_eq!(frag_id, None);

        // Fragmented IPv6: fragment 1 (MF=1) then fragment 2 (MF=0)
        let mut frag1 = vec![0u8; AMT_HDR_LEN + IPV6_FIXED_HDR_LEN + 8 + UDP_HDR_LEN + 4];
        frag1[0] = AMT_MULT_DATA;
        frag1[AMT_HDR_LEN] = 0x60;
        frag1[AMT_HDR_LEN + 6] = IPV6_NEXT_HDR_FRAGMENT;
        let fh1 = AMT_HDR_LEN + IPV6_FIXED_HDR_LEN;
        frag1[fh1] = IP_PROTO_UDP;
        frag1[fh1 + 3] = 0x01; // MF=1
        frag1[fh1 + 4..fh1 + 8].copy_from_slice(&0x1122_3344u32.to_be_bytes());
        frag1[fh1 + 8 + UDP_HDR_LEN..].copy_from_slice(b"ABCD");

        let f1 = extract_amt_multicast_payload(&frag1, true, &mut frag_id).unwrap();
        assert_eq!(f1.data, b"ABCD");
        assert_eq!(frag_id, Some(0x1122_3344));

        let mut frag2 = vec![0u8; AMT_HDR_LEN + IPV6_FIXED_HDR_LEN + 8 + 8];
        frag2[0] = AMT_MULT_DATA;
        frag2[AMT_HDR_LEN] = 0x60;
        frag2[AMT_HDR_LEN + 4..AMT_HDR_LEN + 6].copy_from_slice(&16u16.to_be_bytes()); // 8 frag hdr + 8 data
        frag2[AMT_HDR_LEN + 6] = IPV6_NEXT_HDR_FRAGMENT;
        let fh2 = AMT_HDR_LEN + IPV6_FIXED_HDR_LEN;
        frag2[fh2] = IP_PROTO_UDP;
        frag2[fh2 + 3] = 0x00; // MF=0
        frag2[fh2 + 4..fh2 + 8].copy_from_slice(&0x1122_3344u32.to_be_bytes());
        frag2[fh2 + 8..].copy_from_slice(b"EFGH1234");

        let f2 = extract_amt_multicast_payload(&frag2, true, &mut frag_id).unwrap();
        assert_eq!(f2.data, b"EFGH1234");
        assert_eq!(frag_id, None);
    }
}
