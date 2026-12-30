//! Pure-Rust port of `videolan/vlc` `modules/access_output/rist.c`.
//!
//! Upstream provenance:
//! - File: `modules/access_output/rist.c` (with inline helpers from `modules/access/rist.h`)
//! - Copyright (C) 2020-2021, SipRadius LLC
//! - Authors: Sergio Ammirata <sergio@ammirata.net>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Provides the `"rist"` (`"librist"`, `"tr06"`) stream output access module
//! (`"sout access"`), configuring RIST sender peers, packetizing incoming
//! `VlcFrame` chains up to `i_max_packet_size`, dispatching chunks with virtual
//! GRE source/destination ports, monitoring RTT against the recovery buffer in
//! the statistics callback, and reporting `ACCESS_OUT_CONTROLS_PACE = false`.

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Configuration option prefix (`RIST_CFG_PREFIX`).
pub const RIST_CFG_PREFIX: &str = "sout-rist-";

/// Upstream module descriptor metadata (`vlc_module_begin` / `vlc_module_end`).
pub const MODULE_SHORTNAME: &str = "RIST";
pub const MODULE_DESCRIPTION: &str = "RIST stream output";
pub const MODULE_CAPABILITY: &str = "sout access";
pub const MODULE_SCORE: i32 = 10;
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_SOUT_ACO";
pub const MODULE_SHORTCUTS: &[&str] = &["librist", "rist", "tr06"];

/// Configuration keys from `modules/access/rist.h` and `librist`.
pub const RIST_CFG_MAX_PACKET_SIZE: &str = "packet-size";
pub const RIST_CFG_URL2: &str = "peer-url2";
pub const RIST_CFG_URL3: &str = "peer-url3";
pub const RIST_CFG_URL4: &str = "peer-url4";
pub const RIST_CFG_RETRY_INTERVAL: &str = "retry-interval";
pub const RIST_CFG_MAX_RETRIES: &str = "max-retries";
pub const RIST_CFG_LATENCY: &str = "latency";
pub const RIST_CFG_MULTIPEER_MODE: &str = "multipeer-mode";

pub const RIST_URL_PARAM_VIRT_SRC_PORT: &str = "virt-src-port";
pub const RIST_URL_PARAM_VIRT_DST_PORT: &str = "virt-dst-port";
pub const RIST_URL_PARAM_BANDWIDTH: &str = "bandwidth";
pub const RIST_URL_PARAM_REORDER_BUFFER: &str = "reorder-buffer";
pub const RIST_URL_PARAM_VERBOSE_LEVEL: &str = "verbose-level";
pub const RIST_URL_PARAM_CNAME: &str = "cname";
pub const RIST_URL_PARAM_PROFILE: &str = "profile";
pub const RIST_URL_PARAM_SECRET: &str = "secret";
pub const RIST_URL_PARAM_AES_TYPE: &str = "aes-type";
pub const RIST_URL_PARAM_SRP_USERNAME: &str = "srp_username";
pub const RIST_URL_PARAM_SRP_PASSWORD: &str = "srp_password";

/// Option list parsed by `config_ChainParse` (`ppsz_sout_options`).
pub const SOUT_OPTIONS: &[&str] = &[
    RIST_CFG_MAX_PACKET_SIZE,
    RIST_URL_PARAM_VIRT_SRC_PORT,
    RIST_URL_PARAM_VIRT_DST_PORT,
    RIST_CFG_LATENCY,
    RIST_CFG_MULTIPEER_MODE,
    RIST_CFG_URL2,
    RIST_CFG_URL3,
    RIST_CFG_URL4,
    RIST_URL_PARAM_BANDWIDTH,
    RIST_CFG_RETRY_INTERVAL,
    RIST_URL_PARAM_REORDER_BUFFER,
    RIST_CFG_MAX_RETRIES,
    RIST_URL_PARAM_VERBOSE_LEVEL,
    RIST_URL_PARAM_CNAME,
    RIST_URL_PARAM_PROFILE,
    RIST_URL_PARAM_SECRET,
    RIST_URL_PARAM_AES_TYPE,
    RIST_URL_PARAM_SRP_USERNAME,
    RIST_URL_PARAM_SRP_PASSWORD,
];

/// RIST max FIFO count (`RIST_MAX_QUEUE_BUFFERS` in `rist.h`).
pub const RIST_MAX_QUEUE_BUFFERS: usize = 1024;
/// Library maximum packet size (`RIST_MAX_PACKET_SIZE` in `rist.h`).
pub const RIST_MAX_PACKET_SIZE: usize = 10_000;
/// Maximum log buffer length (`RIST_MAX_LOG_BUFFER` in `rist.h`).
pub const RIST_MAX_LOG_BUFFER: usize = 512;

/// Default target payload size (`RIST_DEFAULT_TARGET_PAYLOAD_SIZE`).
pub const RIST_DEFAULT_TARGET_PAYLOAD_SIZE: usize = 1316;
/// Default multipeer mode (`RIST_DEFAULT_MULTIPEER_MODE`).
pub const RIST_DEFAULT_MULTIPEER_MODE: i32 = 0;
/// Default virtual source port (`RIST_DEFAULT_VIRT_SRC_PORT`).
pub const RIST_DEFAULT_VIRT_SRC_PORT: i32 = 1971;
/// Default virtual destination port (`RIST_DEFAULT_VIRT_DST_PORT`).
pub const RIST_DEFAULT_VIRT_DST_PORT: i32 = 1968;
/// Default maximum recovery bitrate in Kbps (`RIST_DEFAULT_RECOVERY_MAXBITRATE`).
pub const RIST_DEFAULT_RECOVERY_MAXBITRATE: i32 = 100_000;
/// Default minimum retry interval / RTT in ms (`RIST_DEFAULT_RECOVERY_RTT_MIN`).
pub const RIST_DEFAULT_RECOVERY_RTT_MIN: i32 = 50;
/// Default reorder buffer size in ms (`RIST_DEFAULT_RECOVERY_REORDER_BUFFER`).
pub const RIST_DEFAULT_RECOVERY_REORDER_BUFFER: i32 = 25;
/// Default maximum retry count (`RIST_DEFAULT_MAX_RETRIES`).
pub const RIST_DEFAULT_MAX_RETRIES: i32 = 10;
/// Default minimum recovery length / latency in ms (`RIST_DEFAULT_RECOVERY_LENGTH_MIN`).
pub const RIST_DEFAULT_RECOVERY_LENGTH_MIN: i32 = 1000;
/// Default RIST profile (`RIST_DEFAULT_PROFILE` = Main Profile).
pub const RIST_DEFAULT_PROFILE: i32 = 1;
/// Default verbose level (`RIST_DEFAULT_VERBOSE_LEVEL` = Info).
pub const RIST_DEFAULT_VERBOSE_LEVEL: i32 = 6;
/// Default encryption type in `access_output/rist.c` (`add_integer(..., 0, ...)`).
pub const RIST_DEFAULT_AES_TYPE: i32 = 0;
/// Stats callback period in milliseconds passed to `rist_stats_callback_set`.
pub const RIST_STATS_INTERVAL_MS: i32 = 1000;
/// Fixed minimum retries populated in `rist_add_peers` (`.min_retries = 6`).
pub const RIST_PEER_MIN_RETRIES: u32 = 6;
/// Current peer configuration struct version (`RIST_PEER_CONFIG_VERSION`).
pub const RIST_PEER_CONFIG_VERSION: u32 = 0;

/// Option UI descriptions matching `rist.c` / `rist.h`.
pub const SRC_PORT_TEXT: &str = "Virtual Source Port";
pub const SRC_PORT_LONGTEXT: &str =
    "Source port to be used inside the reduced-mode of the main profile";
pub const DST_PORT_TEXT: &str = "Virtual Destination Port";
pub const DST_PORT_LONGTEXT: &str =
    "Destination port to be used inside the reduced-mode of the main profile";
pub const RIST_MULTIPEER_MODE_TEXT: &str = "Multipeer mode";
pub const RIST_MULTIPEER_MODE_LONGTEXT: &str =
    "This allows you to select between duplicate or load balanced modes when sending data to multiple peers (several network paths)";

/// Multipeer mode enumeration values and labels (`multipeer_mode_type` / `multipeer_mode_type_names`).
pub const MULTIPEER_MODE_TYPES: &[i32] = &[0, 5];
pub const MULTIPEER_MODE_TYPE_NAMES: &[&str] = &["Duplicate", "Load balanced"];

/// Profile values and labels (`rist_profile` / `rist_profile_names`).
pub const RIST_PROFILE_VALUES: &[i32] = &[0, 1, 2];
pub const RIST_PROFILE_NAMES: &[&str] = &["Simple Profile", "Main Profile", "Advanced Profile"];

/// Encryption type values and labels (`rist_encryption_type` / `rist_encryption_type_names`).
pub const RIST_ENCRYPTION_TYPES: &[i32] = &[0, 128, 256];
pub const RIST_ENCRYPTION_TYPE_NAMES: &[&str] = &["Disabled", "AES 128 bits", "AES 256 bits"];

/// Log label lookup table (`rist_log_label` in `modules/access/rist.h`).
pub const RIST_LOG_LABELS: [&str; 9] = [
    "DISABLED", "", "", "ERROR", "WARN", "", "INFO", "DEBUG", "SIMULATE",
];

/// Log levels matching `enum rist_log_level`.
pub const RIST_LOG_DISABLE: i32 = -1;
pub const RIST_LOG_ERROR: i32 = 3;
pub const RIST_LOG_WARN: i32 = 4;
pub const RIST_LOG_INFO: i32 = 6;
pub const RIST_LOG_DEBUG: i32 = 7;
pub const RIST_LOG_SIMULATE: i32 = 100;

/// Verbose level values and labels (`verbose_level_type` / `verbose_level_type_names`).
pub const VERBOSE_LEVEL_TYPES: &[i32] = &[
    RIST_LOG_DISABLE,
    RIST_LOG_ERROR,
    RIST_LOG_WARN,
    RIST_LOG_INFO,
    RIST_LOG_DEBUG,
    RIST_LOG_SIMULATE,
];
pub const VERBOSE_LEVEL_TYPE_NAMES: &[&str] = &[
    "Quiet",
    "Errors",
    "Warnings",
    "Info",
    "Debug",
    "Simulate-Loss",
];

/// Static descriptor mirroring the `vlc_module_begin() ... vlc_module_end()` block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub subcategory: &'static str,
    pub shortcuts: &'static [&'static str],
}

/// Module descriptor constant for `access_output/rist`.
pub const MODULE_DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
    shortname: MODULE_SHORTNAME,
    description: MODULE_DESCRIPTION,
    capability: MODULE_CAPABILITY,
    score: MODULE_SCORE,
    subcategory: MODULE_SUBCATEGORY,
    shortcuts: MODULE_SHORTCUTS,
};

/// RIST protocol profile (`enum rist_profile`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum RistProfile {
    Simple = 0,
    #[default]
    Main = 1,
    Advanced = 2,
}

impl RistProfile {
    pub fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Simple),
            1 => Some(Self::Main),
            2 => Some(Self::Advanced),
            _ => None,
        }
    }
}

/// RIST recovery mode (`enum rist_recovery_mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum RistRecoveryMode {
    Disabled = 0,
    Bytes = 1,
    #[default]
    Time = 2,
}

/// RIST congestion control mode (`enum rist_congestion_control_mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum RistCongestionControlMode {
    Off = 0,
    #[default]
    Normal = 1,
    Aggressive = 2,
}

/// VLC log severity mapped by `log_cb` and `cb_stats`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcLogSeverity {
    Error,
    Warn,
    Info,
    Debug,
}

/// Formatted log record captured during module lifecycle and callbacks.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RistLogEntry {
    pub severity: VlcLogSeverity,
    pub message: String,
}

/// RIST logging configuration (`struct rist_logging_settings`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RistLoggingSettings {
    pub log_socket: i32,
    pub log_level: i32,
}

impl Default for RistLoggingSettings {
    fn default() -> Self {
        Self {
            log_socket: -1,
            log_level: RIST_DEFAULT_VERBOSE_LEVEL,
        }
    }
}

/// Formats a `librist` log message following `log_cb()` in `modules/access/rist.h`.
///
/// Clamps `log_level` to `RIST_LOG_LABELS` bounds (`> 8` -> `8`, `<= 0` -> `0`),
/// trims at most one trailing newline (`(int)strlen(msg) - 1`), and maps `RIST_LOG_INFO`
/// to `VlcLogSeverity::Warn` just like upstream.
pub fn format_rist_log(log_level: i32, msg: &str) -> Option<RistLogEntry> {
    let label_index = if log_level > 8 {
        8
    } else if log_level > 0 {
        log_level as usize
    } else {
        0
    };
    let label = RIST_LOG_LABELS[label_index];
    let trimmed = msg.strip_suffix('\n').unwrap_or(msg);

    let severity = if log_level == RIST_LOG_ERROR {
        VlcLogSeverity::Error
    } else if log_level == RIST_LOG_WARN || log_level == RIST_LOG_INFO {
        VlcLogSeverity::Warn
    } else if log_level > RIST_LOG_DEBUG {
        VlcLogSeverity::Debug
    } else {
        return None;
    };

    Some(RistLogEntry {
        severity,
        message: format!("[RIST-{label}]: {trimmed}"),
    })
}

/// Stream output access control queries (`enum access_out_query_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AccessOutQuery {
    /// `ACCESS_OUT_CONTROLS_PACE` (`bool *`).
    ControlsPace,
    /// Any unsupported query code.
    Unsupported(i32),
}

/// Typed reply returned by [`RistAccessOut::control`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AccessOutControlValue {
    Bool(bool),
}

/// Per-packet write unit (`struct rist_data_block`) passed to `rist_sender_data_write`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RistDataBlock {
    pub virt_src_port: u16,
    pub virt_dst_port: u16,
    pub payload: Vec<u8>,
}

/// Sender peer telemetry (`struct rist_stats_sender_peer`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RistStatsSenderPeer {
    pub cname: String,
    pub peer_id: u32,
    pub bandwidth: usize,
    pub sent: u64,
    pub received: u64,
    pub retransmitted: u64,
    pub quality: f64,
    pub rtt: u32,
}

/// Stats container passed to `cb_stats` (`struct rist_stats`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RistStats {
    pub stats_json: String,
    pub sender_peer: RistStatsSenderPeer,
}

/// Peer configuration built in `rist_add_peers` (`struct rist_peer_config`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RistPeerConfig {
    pub version: u32,
    pub virt_dst_port: u16,
    pub recovery_mode: RistRecoveryMode,
    pub recovery_maxbitrate: u32,
    pub recovery_maxbitrate_return: u32,
    pub recovery_length_min: u32,
    pub recovery_length_max: u32,
    pub recovery_reorder_buffer: u32,
    pub recovery_rtt_min: u32,
    pub recovery_rtt_max: u32,
    pub weight: u32,
    pub congestion_control_mode: RistCongestionControlMode,
    pub min_retries: u32,
    pub max_retries: u32,
    pub key_size: i32,
    pub secret: String,
    pub cname: String,
    pub srp_username: String,
    pub srp_password: String,
    pub address: String,
}

impl Default for RistPeerConfig {
    fn default() -> Self {
        Self {
            version: RIST_PEER_CONFIG_VERSION,
            virt_dst_port: RIST_DEFAULT_VIRT_DST_PORT as u16,
            recovery_mode: RistRecoveryMode::Time,
            recovery_maxbitrate: RIST_DEFAULT_RECOVERY_MAXBITRATE as u32,
            recovery_maxbitrate_return: 0,
            recovery_length_min: RIST_DEFAULT_RECOVERY_LENGTH_MIN as u32,
            recovery_length_max: RIST_DEFAULT_RECOVERY_LENGTH_MIN as u32,
            recovery_reorder_buffer: RIST_DEFAULT_RECOVERY_REORDER_BUFFER as u32,
            recovery_rtt_min: RIST_DEFAULT_RECOVERY_RTT_MIN as u32,
            recovery_rtt_max: (10 * RIST_DEFAULT_RECOVERY_RTT_MIN) as u32,
            weight: RIST_DEFAULT_MULTIPEER_MODE as u32,
            congestion_control_mode: RistCongestionControlMode::Normal,
            min_retries: RIST_PEER_MIN_RETRIES,
            max_retries: RIST_DEFAULT_MAX_RETRIES as u32,
            key_size: RIST_DEFAULT_AES_TYPE,
            secret: String::new(),
            cname: String::new(),
            srp_username: String::new(),
            srp_password: String::new(),
            address: String::new(),
        }
    }
}

/// Parses a RIST URL and applies query parameter overrides onto `peer_config`,
/// mirroring `rist_parse_address2(addr[i], &peer_config)`.
pub fn parse_rist_address(url: &str, peer_config: &mut RistPeerConfig) -> VlcResult<()> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err(VlcError::InvalidArg("empty RIST peer URL".to_owned()));
    }

    let without_scheme = if let Some((scheme, rest)) = trimmed.split_once("://") {
        if !scheme.eq_ignore_ascii_case("rist") {
            return Err(VlcError::Unsupported(format!(
                "unsupported RIST URL scheme: {scheme}"
            )));
        }
        rest
    } else {
        trimmed
    };

    let (endpoint, query_opt) = match without_scheme.split_once('?') {
        Some((ep, q)) => (ep, Some(q)),
        None => (without_scheme, None),
    };

    let host_part = endpoint.strip_prefix('@').unwrap_or(endpoint);
    if host_part.is_empty() {
        return Err(VlcError::InvalidArg(format!(
            "missing host/port in RIST peer URL: {url}"
        )));
    }
    peer_config.address = endpoint.to_owned();

    if let Some(query) = query_opt {
        for pair in query.split('&') {
            if pair.is_empty() {
                continue;
            }
            let (key, val) = pair.split_once('=').unwrap_or((pair, ""));
            match key {
                RIST_URL_PARAM_CNAME => peer_config.cname = val.to_owned(),
                RIST_URL_PARAM_SECRET => peer_config.secret = val.to_owned(),
                RIST_URL_PARAM_SRP_USERNAME => peer_config.srp_username = val.to_owned(),
                RIST_URL_PARAM_SRP_PASSWORD => peer_config.srp_password = val.to_owned(),
                RIST_URL_PARAM_AES_TYPE => {
                    let parsed = val.parse::<i32>().map_err(|_| {
                        VlcError::InvalidArg(format!("invalid aes-type value: {val}"))
                    })?;
                    if !RIST_ENCRYPTION_TYPES.contains(&parsed) {
                        return Err(VlcError::InvalidArg(format!(
                            "unsupported aes-type: {parsed}"
                        )));
                    }
                    peer_config.key_size = parsed;
                }
                RIST_URL_PARAM_BANDWIDTH => {
                    let parsed = val.parse::<u32>().map_err(|_| {
                        VlcError::InvalidArg(format!("invalid bandwidth value: {val}"))
                    })?;
                    peer_config.recovery_maxbitrate = parsed;
                }
                RIST_URL_PARAM_REORDER_BUFFER => {
                    let parsed = val.parse::<u32>().map_err(|_| {
                        VlcError::InvalidArg(format!("invalid reorder-buffer value: {val}"))
                    })?;
                    peer_config.recovery_reorder_buffer = parsed;
                }
                RIST_URL_PARAM_VIRT_DST_PORT => {
                    let parsed = val.parse::<u16>().map_err(|_| {
                        VlcError::InvalidArg(format!("invalid virt-dst-port value: {val}"))
                    })?;
                    peer_config.virt_dst_port = parsed;
                }
                "buffer" => {
                    let parsed = val.parse::<u32>().map_err(|_| {
                        VlcError::InvalidArg(format!("invalid buffer value: {val}"))
                    })?;
                    peer_config.recovery_length_min = parsed;
                    peer_config.recovery_length_max = parsed;
                }
                "weight" => {
                    let parsed = val.parse::<u32>().map_err(|_| {
                        VlcError::InvalidArg(format!("invalid weight value: {val}"))
                    })?;
                    peer_config.weight = parsed;
                }
                _ => {}
            }
        }
    }

    Ok(())
}

/// Resolved configuration for opening `sout_access_out_t` (`modules/access_output/rist.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RistAccessConfig {
    /// Primary target URL (`p_access->psz_path`).
    pub path: String,
    /// Network variables required by `Open()` (`dst-port`, `src-port`, `dst-addr`, `src-addr`).
    pub dst_port: Option<u16>,
    pub src_port: Option<u16>,
    pub dst_addr: Option<String>,
    pub src_addr: Option<String>,
    /// `sout-rist-*` options.
    pub max_packet_size: i32,
    pub virt_src_port: i32,
    pub virt_dst_port: i32,
    pub latency: i32,
    pub multipeer_mode: i32,
    pub peer_url2: Option<String>,
    pub peer_url3: Option<String>,
    pub peer_url4: Option<String>,
    pub bandwidth: i32,
    pub retry_interval: i32,
    pub reorder_buffer: i32,
    pub max_retries: i32,
    pub verbose_level: i32,
    pub cname: Option<String>,
    pub profile: i32,
    pub secret: String,
    pub aes_type: i32,
    pub srp_username: String,
    pub srp_password: String,
}

impl Default for RistAccessConfig {
    fn default() -> Self {
        Self {
            path: String::new(),
            dst_port: Some(1968),
            src_port: Some(1971),
            dst_addr: Some("127.0.0.1".to_owned()),
            src_addr: Some("0.0.0.0".to_owned()),
            max_packet_size: RIST_DEFAULT_TARGET_PAYLOAD_SIZE as i32,
            virt_src_port: RIST_DEFAULT_VIRT_SRC_PORT,
            virt_dst_port: RIST_DEFAULT_VIRT_DST_PORT,
            latency: RIST_DEFAULT_RECOVERY_LENGTH_MIN,
            multipeer_mode: RIST_DEFAULT_MULTIPEER_MODE,
            peer_url2: None,
            peer_url3: None,
            peer_url4: None,
            bandwidth: RIST_DEFAULT_RECOVERY_MAXBITRATE,
            retry_interval: RIST_DEFAULT_RECOVERY_RTT_MIN,
            reorder_buffer: RIST_DEFAULT_RECOVERY_REORDER_BUFFER,
            max_retries: RIST_DEFAULT_MAX_RETRIES,
            verbose_level: RIST_DEFAULT_VERBOSE_LEVEL,
            cname: None,
            profile: RIST_DEFAULT_PROFILE,
            secret: String::new(),
            aes_type: RIST_DEFAULT_AES_TYPE,
            srp_username: String::new(),
            srp_password: String::new(),
        }
    }
}

impl RistAccessConfig {
    /// Creates a config with upstream defaults targeting `path`.
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            ..Self::default()
        }
    }

    /// Populates options from `sout-rist-*` or bare option keys in `vars`,
    /// mirroring `config_ChainParse(p_access, RIST_CFG_PREFIX, ppsz_sout_options, p_cfg)`.
    pub fn from_vars(path: impl Into<String>, vars: &HashMap<String, VlcValue>) -> Self {
        let mut cfg = Self::new(path);
        if let Some(v) = lookup_int(vars, RIST_CFG_MAX_PACKET_SIZE) {
            cfg.max_packet_size = v;
        }
        if let Some(v) = lookup_int(vars, RIST_URL_PARAM_VIRT_SRC_PORT) {
            cfg.virt_src_port = v;
        }
        if let Some(v) = lookup_int(vars, RIST_URL_PARAM_VIRT_DST_PORT) {
            cfg.virt_dst_port = v;
        }
        if let Some(v) = lookup_int(vars, RIST_CFG_LATENCY) {
            cfg.latency = v;
        }
        if let Some(v) = lookup_int(vars, RIST_CFG_MULTIPEER_MODE) {
            cfg.multipeer_mode = v;
        }
        if let Some(v) = lookup_string(vars, RIST_CFG_URL2) {
            cfg.peer_url2 = Some(v);
        }
        if let Some(v) = lookup_string(vars, RIST_CFG_URL3) {
            cfg.peer_url3 = Some(v);
        }
        if let Some(v) = lookup_string(vars, RIST_CFG_URL4) {
            cfg.peer_url4 = Some(v);
        }
        if let Some(v) = lookup_int(vars, RIST_URL_PARAM_BANDWIDTH) {
            cfg.bandwidth = v;
        }
        if let Some(v) = lookup_int(vars, RIST_CFG_RETRY_INTERVAL) {
            cfg.retry_interval = v;
        }
        if let Some(v) = lookup_int(vars, RIST_URL_PARAM_REORDER_BUFFER) {
            cfg.reorder_buffer = v;
        }
        if let Some(v) = lookup_int(vars, RIST_CFG_MAX_RETRIES) {
            cfg.max_retries = v;
        }
        if let Some(v) = lookup_int(vars, RIST_URL_PARAM_VERBOSE_LEVEL) {
            cfg.verbose_level = v;
        }
        if let Some(v) = lookup_string(vars, RIST_URL_PARAM_CNAME) {
            cfg.cname = Some(v);
        }
        if let Some(v) = lookup_int(vars, RIST_URL_PARAM_PROFILE) {
            cfg.profile = v;
        }
        if let Some(v) = lookup_string(vars, RIST_URL_PARAM_SECRET) {
            cfg.secret = v;
        }
        if let Some(v) = lookup_int(vars, RIST_URL_PARAM_AES_TYPE) {
            cfg.aes_type = v;
        }
        if let Some(v) = lookup_string(vars, RIST_URL_PARAM_SRP_USERNAME) {
            cfg.srp_username = v;
        }
        if let Some(v) = lookup_string(vars, RIST_URL_PARAM_SRP_PASSWORD) {
            cfg.srp_password = v;
        }
        cfg
    }
}

fn lookup_int(vars: &HashMap<String, VlcValue>, option: &str) -> Option<i32> {
    let prefixed = format!("{RIST_CFG_PREFIX}{option}");
    let val = vars.get(&prefixed).or_else(|| vars.get(option))?;
    match val {
        VlcValue::Int(i) => i32::try_from(*i).ok(),
        VlcValue::String(s) => s.trim().parse::<i32>().ok(),
        _ => None,
    }
}

fn lookup_string(vars: &HashMap<String, VlcValue>, option: &str) -> Option<String> {
    let prefixed = format!("{RIST_CFG_PREFIX}{option}");
    let val = vars.get(&prefixed).or_else(|| vars.get(option))?;
    match val {
        VlcValue::String(s) => Some(s.clone()),
        VlcValue::Int(i) => Some(i.to_string()),
        _ => None,
    }
}

/// Safe pure-Rust abstraction over `librist` sender context operations.
pub trait RistSenderBackend: Send {
    fn set_global_logging(&mut self, settings: &RistLoggingSettings) -> VlcResult<()>;
    fn sender_create(
        &mut self,
        profile: RistProfile,
        loss_percentage: u32,
        logging: &RistLoggingSettings,
    ) -> VlcResult<()>;
    fn stats_callback_set(&mut self, interval_ms: i32) -> VlcResult<()>;
    fn peer_create(&mut self, config: RistPeerConfig) -> VlcResult<()>;
    fn start(&mut self) -> VlcResult<()>;
    fn data_write(&mut self, block: &RistDataBlock) -> VlcResult<usize>;
    fn destroy(&mut self);
}

/// Deterministic in-memory sender backend for testing and virtual RIST sinks.
#[derive(Debug, Default)]
pub struct MemoryRistSenderBackend {
    pub global_logging: Option<RistLoggingSettings>,
    pub profile: Option<RistProfile>,
    pub loss_percentage: u32,
    pub sender_logging: Option<RistLoggingSettings>,
    pub stats_interval_ms: Option<i32>,
    pub peers: Vec<RistPeerConfig>,
    pub started: bool,
    pub destroyed: bool,
    pub written_blocks: Vec<RistDataBlock>,
    pub fail_on_create: bool,
    pub fail_on_stats: bool,
    pub fail_on_start: bool,
    pub fail_write_after_blocks: Option<usize>,
}

impl MemoryRistSenderBackend {
    pub fn new() -> Self {
        Self::default()
    }
}

impl RistSenderBackend for MemoryRistSenderBackend {
    fn set_global_logging(&mut self, settings: &RistLoggingSettings) -> VlcResult<()> {
        self.global_logging = Some(settings.clone());
        Ok(())
    }

    fn sender_create(
        &mut self,
        profile: RistProfile,
        loss_percentage: u32,
        logging: &RistLoggingSettings,
    ) -> VlcResult<()> {
        if self.fail_on_create {
            return Err(VlcError::Generic("Could not create rist sender context".to_owned()));
        }
        self.profile = Some(profile);
        self.loss_percentage = loss_percentage;
        self.sender_logging = Some(logging.clone());
        self.destroyed = false;
        Ok(())
    }

    fn stats_callback_set(&mut self, interval_ms: i32) -> VlcResult<()> {
        if self.fail_on_stats {
            return Err(VlcError::Generic("Could not enable stats callback".to_owned()));
        }
        self.stats_interval_ms = Some(interval_ms);
        Ok(())
    }

    fn peer_create(&mut self, config: RistPeerConfig) -> VlcResult<()> {
        self.peers.push(config);
        Ok(())
    }

    fn start(&mut self) -> VlcResult<()> {
        if self.fail_on_start {
            return Err(VlcError::Generic("Could not start rist sender".to_owned()));
        }
        self.started = true;
        Ok(())
    }

    fn data_write(&mut self, block: &RistDataBlock) -> VlcResult<usize> {
        if !self.started || self.destroyed {
            return Err(VlcError::Io("rist sender is not running".to_owned()));
        }
        if let Some(limit) = self.fail_write_after_blocks {
            if self.written_blocks.len() >= limit {
                return Err(VlcError::Io(format!(
                    "rist_sender_data_write failed (chunk={})",
                    block.payload.len()
                )));
            }
        }
        let len = block.payload.len();
        self.written_blocks.push(block.clone());
        Ok(len)
    }

    fn destroy(&mut self) {
        self.started = false;
        self.destroyed = true;
    }
}

/// Active RIST stream output instance (`sout_access_out_t` + `sout_access_out_sys_t`).
pub struct RistAccessOut<B: RistSenderBackend = MemoryRistSenderBackend> {
    sender_ctx: Option<B>,
    gre_src_port: u16,
    gre_dst_port: u16,
    recovery_buffer: u32,
    max_packet_size: usize,
    logging_settings: RistLoggingSettings,
    logs: Vec<RistLogEntry>,
}

impl<B: RistSenderBackend> fmt::Debug for RistAccessOut<B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RistAccessOut")
            .field("has_sender_ctx", &self.sender_ctx.is_some())
            .field("gre_src_port", &self.gre_src_port)
            .field("gre_dst_port", &self.gre_dst_port)
            .field("recovery_buffer", &self.recovery_buffer)
            .field("max_packet_size", &self.max_packet_size)
            .field("logging_settings", &self.logging_settings)
            .field("logs_len", &self.logs.len())
            .finish()
    }
}

impl<B: RistSenderBackend> RistAccessOut<B> {
    /// Opens a RIST stream output (`Open()` in `modules/access_output/rist.c`).
    pub fn open(config: RistAccessConfig, mut backend: B) -> VlcResult<Self> {
        // Mirror `var_Create` checks for required network information.
        if config.dst_port.is_none()
            || config.src_port.is_none()
            || config.dst_addr.as_deref().unwrap_or("").is_empty()
            || config.src_addr.as_deref().unwrap_or("").is_empty()
        {
            return Err(VlcError::Generic(
                "Valid network information is required.".to_owned(),
            ));
        }

        if config.virt_dst_port < 0 || config.virt_dst_port > u16::MAX as i32 {
            return Err(VlcError::InvalidArg(format!(
                "Virtual destination port out of range: {}",
                config.virt_dst_port
            )));
        }
        if config.virt_dst_port % 2 != 0 {
            return Err(VlcError::Generic(
                "Virtual destination port must be an even number.".to_owned(),
            ));
        }
        if config.virt_src_port < 0 || config.virt_src_port > u16::MAX as i32 {
            return Err(VlcError::InvalidArg(format!(
                "Virtual source port out of range: {}",
                config.virt_src_port
            )));
        }

        let mut logs = Vec::new();
        let max_packet_size = resolve_max_packet_size(config.max_packet_size, &mut logs)?;
        let profile = RistProfile::from_i32(config.profile).ok_or_else(|| {
            VlcError::InvalidArg(format!("Invalid RIST profile: {}", config.profile))
        })?;

        let global_logging = RistLoggingSettings {
            log_socket: -1,
            log_level: RIST_LOG_DISABLE,
        };
        backend
            .set_global_logging(&global_logging)
            .map_err(|_| VlcError::Generic("Could not set logging".to_owned()))?;

        let logging_settings = RistLoggingSettings {
            log_socket: -1,
            log_level: config.verbose_level,
        };

        backend
            .sender_create(profile, 0, &logging_settings)
            .map_err(|_| VlcError::Generic("Could not create rist sender context".to_owned()))?;

        if let Err(err) = backend.stats_callback_set(RIST_STATS_INTERVAL_MS) {
            backend.destroy();
            return Err(err);
        }

        let gre_dst_port = config.virt_dst_port as u16;
        let peer_virt_dst_port = gre_dst_port.saturating_add(1);
        let recovery_length = clamp_non_negative(config.latency, "recovery length", &mut logs);

        if !add_peers(&config, &mut backend, peer_virt_dst_port, recovery_length, &mut logs) {
            backend.destroy();
            return Err(VlcError::Generic(
                "Could not add any valid RIST sender peers".to_owned(),
            ));
        }

        if let Err(err) = backend.start() {
            backend.destroy();
            return Err(err);
        }

        Ok(Self {
            sender_ctx: Some(backend),
            gre_src_port: config.virt_src_port as u16,
            gre_dst_port,
            recovery_buffer: recovery_length as u32,
            max_packet_size,
            logging_settings,
            logs,
        })
    }

    /// Writes a chain of [`VlcFrame`] blocks (`Write()` in `modules/access_output/rist.c`),
    /// splitting each block into chunks of at most `max_packet_size` bytes.
    ///
    /// Consumes the entire chain on both success and failure (`block_Release` / `block_ChainRelease`).
    pub fn write(&mut self, blocks: Vec<VlcFrame>) -> VlcResult<usize> {
        let sender = self
            .sender_ctx
            .as_mut()
            .ok_or_else(|| VlcError::Io("rist sender context is closed".to_owned()))?;

        let mut total_len: usize = 0;
        for block in blocks {
            for chunk in block.data.chunks(self.max_packet_size) {
                let rist_buffer = RistDataBlock {
                    virt_src_port: self.gre_src_port,
                    virt_dst_port: self.gre_dst_port,
                    payload: chunk.to_vec(),
                };
                match sender.data_write(&rist_buffer) {
                    Ok(written) => {
                        total_len = total_len.saturating_add(written);
                    }
                    Err(err) => {
                        self.logs.push(RistLogEntry {
                            severity: VlcLogSeverity::Warn,
                            message: format!(
                                "rist_sender_data_write failed (chunk={})",
                                chunk.len()
                            ),
                        });
                        return Err(err);
                    }
                }
            }
        }
        Ok(total_len)
    }

    /// Handles `cb_stats()` telemetry callbacks from `librist`.
    pub fn on_stats(&mut self, stats: &RistStats) {
        self.logs.push(RistLogEntry {
            severity: VlcLogSeverity::Debug,
            message: format!("[RIST-STATS]: {}", stats.stats_json),
        });
        let peer = &stats.sender_peer;
        self.logs.push(RistLogEntry {
            severity: VlcLogSeverity::Debug,
            message: format!(
                "[RIST-STATS]: name {}, id {}, bitrate {}, sent {}, received {}, retransmitted {}, Q {:.2}, rtt {}ms",
                peer.cname,
                peer.peer_id,
                peer.bandwidth,
                peer.sent,
                peer.received,
                peer.retransmitted,
                peer.quality,
                peer.rtt,
            ),
        });
        if peer.rtt > self.recovery_buffer {
            self.logs.push(RistLogEntry {
                severity: VlcLogSeverity::Error,
                message: format!(
                    "The RTT between us and the receiver is higher than the configured recovery buffer size, {} > {} ms, you should increase the recovery buffer size",
                    peer.rtt, self.recovery_buffer
                ),
            });
        }
    }

    /// Handles control queries (`Control()` in `modules/access_output/rist.c`).
    pub fn control(&self, query: AccessOutQuery) -> VlcResult<AccessOutControlValue> {
        match query {
            AccessOutQuery::ControlsPace => Ok(AccessOutControlValue::Bool(false)),
            AccessOutQuery::Unsupported(code) => Err(VlcError::Generic(format!(
                "unsupported access_out control query: {code}"
            ))),
        }
    }

    /// Closes and destroys the sender context (`Close()` in `modules/access_output/rist.c`).
    pub fn close(&mut self) {
        if let Some(mut sender) = self.sender_ctx.take() {
            sender.destroy();
        }
    }

    /// Returns `true` if `Close()` has been called.
    pub fn is_closed(&self) -> bool {
        self.sender_ctx.is_none()
    }

    pub fn gre_src_port(&self) -> u16 {
        self.gre_src_port
    }

    pub fn gre_dst_port(&self) -> u16 {
        self.gre_dst_port
    }

    pub fn recovery_buffer_ms(&self) -> u32 {
        self.recovery_buffer
    }

    pub fn max_packet_size(&self) -> usize {
        self.max_packet_size
    }

    pub fn logging_settings(&self) -> &RistLoggingSettings {
        &self.logging_settings
    }

    pub fn logs(&self) -> &[RistLogEntry] {
        &self.logs
    }

    pub fn backend(&self) -> Option<&B> {
        self.sender_ctx.as_ref()
    }
}

impl<B: RistSenderBackend> Drop for RistAccessOut<B> {
    fn drop(&mut self) {
        self.close();
    }
}

/// Resolves and clamps `packet-size` (`rist_get_max_packet_size` in `modules/access/rist.h`).
pub fn resolve_max_packet_size(
    configured: i32,
    logs: &mut Vec<RistLogEntry>,
) -> VlcResult<usize> {
    if configured <= 0 {
        return Err(VlcError::InvalidArg(format!(
            "RIST max packet size must be positive: {configured}"
        )));
    }
    let size = configured as usize;
    if size > RIST_MAX_PACKET_SIZE {
        logs.push(RistLogEntry {
            severity: VlcLogSeverity::Error,
            message: format!(
                "The maximum packet size configured is bigger than what the library allows {size} > {RIST_MAX_PACKET_SIZE}, using {RIST_MAX_PACKET_SIZE} instead"
            ),
        });
        return Ok(RIST_MAX_PACKET_SIZE);
    }
    Ok(size)
}

fn clamp_non_negative(value: i32, name: &str, logs: &mut Vec<RistLogEntry>) -> i32 {
    if value < 0 {
        logs.push(RistLogEntry {
            severity: VlcLogSeverity::Warn,
            message: format!("ignoring negative {name} {value}"),
        });
        0
    } else {
        value
    }
}

/// Builds and registers up to 4 RIST peers (`rist_add_peers` in `modules/access/rist.h`).
fn add_peers<B: RistSenderBackend>(
    config: &RistAccessConfig,
    backend: &mut B,
    virt_dst_port: u16,
    recovery_length: i32,
    logs: &mut Vec<RistLogEntry>,
) -> bool {
    let reorder_buffer = clamp_non_negative(config.reorder_buffer, "reorder buffer", logs);
    let mut retry_interval = clamp_non_negative(config.retry_interval, "retry interval", logs);
    if retry_interval > i32::MAX / 10 {
        retry_interval = i32::MAX / 10;
    }
    let max_retries = clamp_non_negative(config.max_retries, "max retries", logs);
    let max_bitrate = clamp_non_negative(config.bandwidth, "max bitrate", logs);
    let multipeer_mode = clamp_non_negative(config.multipeer_mode, "multipeer mode", logs);

    logs.push(RistLogEntry {
        severity: VlcLogSeverity::Info,
        message: format!("Setting retry buffer to {recovery_length} ms"),
    });

    let addrs = [
        (!config.path.is_empty()).then_some(config.path.as_str()),
        config.peer_url2.as_deref(),
        config.peer_url3.as_deref(),
        config.peer_url4.as_deref(),
    ];

    let mut peer_alive = false;
    for (idx, addr_opt) in addrs.iter().enumerate() {
        let Some(addr) = addr_opt else {
            continue;
        };
        if addr.is_empty() {
            continue;
        }

        let mut peer_config = RistPeerConfig {
            version: RIST_PEER_CONFIG_VERSION,
            virt_dst_port,
            recovery_mode: RistRecoveryMode::Time,
            recovery_maxbitrate: max_bitrate as u32,
            recovery_maxbitrate_return: 0,
            recovery_length_min: recovery_length as u32,
            recovery_length_max: recovery_length as u32,
            recovery_reorder_buffer: reorder_buffer as u32,
            recovery_rtt_min: retry_interval as u32,
            recovery_rtt_max: (10 * retry_interval) as u32,
            weight: multipeer_mode as u32,
            congestion_control_mode: RistCongestionControlMode::Normal,
            min_retries: RIST_PEER_MIN_RETRIES,
            max_retries: max_retries as u32,
            key_size: config.aes_type,
            secret: config.secret.clone(),
            cname: config.cname.clone().unwrap_or_default(),
            srp_username: config.srp_username.clone(),
            srp_password: config.srp_password.clone(),
            address: String::new(),
        };

        if parse_rist_address(addr, &mut peer_config).is_err() {
            logs.push(RistLogEntry {
                severity: VlcLogSeverity::Error,
                message: format!("Could not parse peer options for sender #{}", idx + 1),
            });
            continue;
        }

        if backend.peer_create(peer_config).is_err() {
            logs.push(RistLogEntry {
                severity: VlcLogSeverity::Error,
                message: format!("Could not init rist sender #{} at {addr}", idx + 1),
            });
            continue;
        }
        peer_alive = true;
    }

    peer_alive
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_descriptor_and_options_match_upstream() {
        assert_eq!(MODULE_DESCRIPTOR.shortname, "RIST");
        assert_eq!(MODULE_DESCRIPTOR.description, "RIST stream output");
        assert_eq!(MODULE_DESCRIPTOR.capability, "sout access");
        assert_eq!(MODULE_DESCRIPTOR.score, 10);
        assert_eq!(MODULE_DESCRIPTOR.subcategory, "SUBCAT_SOUT_ACO");
        assert_eq!(MODULE_DESCRIPTOR.shortcuts, &["librist", "rist", "tr06"]);
        assert_eq!(SOUT_OPTIONS.len(), 19);
        assert_eq!(RIST_CFG_PREFIX, "sout-rist-");
        assert_eq!(RIST_DEFAULT_TARGET_PAYLOAD_SIZE, 1316);
        assert_eq!(RIST_MAX_PACKET_SIZE, 10_000);
    }

    #[test]
    fn open_validates_even_dst_port_and_network_vars() {
        let mut odd_port = RistAccessConfig::new("rist://192.0.2.1:5000");
        odd_port.virt_dst_port = 1969;
        let err = RistAccessOut::open(odd_port, MemoryRistSenderBackend::new())
            .expect_err("odd virtual destination port must fail");
        assert!(matches!(err, VlcError::Generic(_)));

        let mut missing_net = RistAccessConfig::new("rist://192.0.2.1:5000");
        missing_net.dst_addr = None;
        let err = RistAccessOut::open(missing_net, MemoryRistSenderBackend::new())
            .expect_err("missing dst-addr must fail");
        assert!(matches!(err, VlcError::Generic(_)));
    }

    #[test]
    fn open_write_chunks_blocks_and_controls_pace_false() {
        let mut vars = HashMap::new();
        vars.insert("sout-rist-packet-size".to_owned(), VlcValue::Int(20_000));
        vars.insert("sout-rist-virt-src-port".to_owned(), VlcValue::Int(2000));
        vars.insert("sout-rist-virt-dst-port".to_owned(), VlcValue::Int(3000));
        vars.insert("sout-rist-latency".to_owned(), VlcValue::Int(500));
        vars.insert(
            "sout-rist-peer-url2".to_owned(),
            VlcValue::String("rist://192.0.2.2:5002?cname=backup&aes-type=128&secret=s3cr3t".to_owned()),
        );

        let cfg = RistAccessConfig::from_vars("rist://192.0.2.1:5000", &vars);
        let mut out =
            RistAccessOut::open(cfg, MemoryRistSenderBackend::new()).expect("open should succeed");

        assert_eq!(out.max_packet_size(), RIST_MAX_PACKET_SIZE);
        assert_eq!(out.gre_src_port(), 2000);
        assert_eq!(out.gre_dst_port(), 3000);
        assert_eq!(out.recovery_buffer_ms(), 500);
        assert_eq!(
            out.control(AccessOutQuery::ControlsPace).unwrap(),
            AccessOutControlValue::Bool(false)
        );
        assert!(out.control(AccessOutQuery::Unsupported(99)).is_err());

        let backend = out.backend().unwrap();
        assert_eq!(backend.peers.len(), 2);
        assert_eq!(backend.peers[0].virt_dst_port, 3001);
        assert_eq!(backend.peers[1].cname, "backup");
        assert_eq!(backend.peers[1].key_size, 128);
        assert_eq!(backend.peers[1].secret, "s3cr3t");

        let chain = vec![
            VlcFrame::new(vec![0xAB; 15_000]),
            VlcFrame::new(Vec::new()),
            VlcFrame::new(vec![0xCD; 500]),
        ];
        let written = out.write(chain).expect("write should succeed");
        assert_eq!(written, 15_500);

        let blocks = &out.backend().unwrap().written_blocks;
        assert_eq!(blocks.len(), 3);
        assert_eq!(blocks[0].payload.len(), 10_000);
        assert_eq!(blocks[1].payload.len(), 5_000);
        assert_eq!(blocks[2].payload.len(), 500);
        assert_eq!(blocks[0].virt_src_port, 2000);
        assert_eq!(blocks[0].virt_dst_port, 3000);

        out.close();
        assert!(out.is_closed());
    }

    #[test]
    fn cb_stats_logs_error_when_rtt_exceeds_recovery_buffer_and_formats_logs() {
        let mut cfg = RistAccessConfig::new("rist://192.0.2.1:5000");
        cfg.latency = 200;
        let mut out =
            RistAccessOut::open(cfg, MemoryRistSenderBackend::new()).expect("open should succeed");

        out.on_stats(&RistStats {
            stats_json: "{\"rtt\":350}".to_owned(),
            sender_peer: RistStatsSenderPeer {
                cname: "cam-main".to_owned(),
                peer_id: 7,
                bandwidth: 4_000_000,
                sent: 1000,
                received: 990,
                retransmitted: 10,
                quality: 99.0,
                rtt: 350,
            },
        });

        assert!(
            out.logs()
                .iter()
                .any(|e| e.severity == VlcLogSeverity::Error && e.message.contains("350 > 200 ms"))
        );

        let entry = format_rist_log(RIST_LOG_INFO, "connected peer\n").unwrap();
        assert_eq!(entry.severity, VlcLogSeverity::Warn);
        assert_eq!(entry.message, "[RIST-INFO]: connected peer");
        assert!(format_rist_log(RIST_LOG_DISABLE, "ignored").is_none());
    }

    #[test]
    fn write_failure_stops_and_logs_warn_and_negative_params_clamp() {
        let mut cfg = RistAccessConfig::new("rist://192.0.2.1:5000");
        cfg.max_packet_size = 4;
        cfg.latency = -10;
        cfg.reorder_buffer = -5;
        cfg.retry_interval = i32::MAX;
        cfg.max_retries = -1;
        cfg.bandwidth = -100;
        cfg.multipeer_mode = -2;

        let mut backend = MemoryRistSenderBackend::new();
        backend.fail_write_after_blocks = Some(1);

        let mut out = RistAccessOut::open(cfg, backend).expect("open should clamp negatives");
        assert_eq!(out.recovery_buffer_ms(), 0);
        let peer = &out.backend().unwrap().peers[0];
        assert_eq!(peer.recovery_reorder_buffer, 0);
        assert_eq!(peer.recovery_rtt_min, (i32::MAX / 10) as u32);
        assert_eq!(peer.recovery_rtt_max, ((i32::MAX / 10) as u32) * 10);
        assert_eq!(peer.max_retries, 0);
        assert_eq!(peer.recovery_maxbitrate, 0);
        assert_eq!(peer.weight, 0);

        let err = out
            .write(vec![VlcFrame::new(vec![1, 2, 3, 4, 5, 6, 7, 8])])
            .expect_err("second chunk should fail");
        assert!(matches!(err, VlcError::Io(_)));
        assert_eq!(out.backend().unwrap().written_blocks.len(), 1);
        assert!(out.logs().iter().any(|e| {
            e.severity == VlcLogSeverity::Warn
                && e.message.contains("rist_sender_data_write failed")
        }));
    }
}
