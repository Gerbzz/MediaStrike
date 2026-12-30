//! Pure-Rust port of `videolan/vlc` `modules/access/rist.h`
//! (RIST: Reliable Internet Stream Transport helper).
//!
//! Upstream provenance:
//! - File: `modules/access/rist.h`
//! - Copyright (C) 2020, SipRadius LLC
//! - Authors: Sergio Ammirata <sergio@ammirata.net>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// RIST max FIFO count (private `RIST_DATAOUT_QUEUE_BUFFERS` in librist).
pub const RIST_MAX_QUEUE_BUFFERS: usize = 1024;

/// Default configuration prefix used by `modules/access/rist.c`.
pub const RIST_ACCESS_CFG_PREFIX: &str = "rist-";

/// Default configuration prefix used by `modules/access_output/rist.c`.
pub const RIST_SOUT_CFG_PREFIX: &str = "sout-rist-";

// RIST parameter names
pub const RIST_CFG_MAX_PACKET_SIZE: &str = "packet-size";
pub const RIST_CFG_URL2: &str = "peer-url2";
pub const RIST_CFG_URL3: &str = "peer-url3";
pub const RIST_CFG_URL4: &str = "peer-url4";
pub const RIST_CFG_RETRY_INTERVAL: &str = "retry-interval";
pub const RIST_CFG_MAX_RETRIES: &str = "max-retries";
pub const RIST_CFG_LATENCY: &str = "latency";

// librist URL / configuration parameter keys referenced by `modules/access/rist.h`
pub const RIST_URL_PARAM_REORDER_BUFFER: &str = "reorder-buffer";
pub const RIST_URL_PARAM_BANDWIDTH: &str = "bandwidth";
pub const RIST_URL_PARAM_CNAME: &str = "cname";
pub const RIST_URL_PARAM_SECRET: &str = "secret";
pub const RIST_URL_PARAM_AES_TYPE: &str = "aes-type";
pub const RIST_URL_PARAM_SRP_USERNAME: &str = "username";
pub const RIST_URL_PARAM_SRP_PASSWORD: &str = "password";

/// librist peer configuration struct version (`RIST_PEER_CONFIG_VERSION`).
pub const RIST_PEER_CONFIG_VERSION: i32 = 0;

/// librist time-based recovery mode (`RIST_RECOVERY_MODE_TIME`).
pub const RIST_RECOVERY_MODE_TIME: i32 = 1;

/// librist normal congestion control mode (`RIST_CONGESTION_CONTROL_MODE_NORMAL`).
pub const RIST_CONGESTION_CONTROL_MODE_NORMAL: i32 = 1;

/// Default minimum retry count configured in `rist_add_peers` (`min_retries = 6`).
pub const RIST_DEFAULT_MIN_RETRIES: u32 = 6;

/// Log level labels indexed by clamped `rist_log_level` (`rist_log_label[9]`).
pub const RIST_LOG_LABEL: [&str; 9] = [
    "DISABLED", "", "", "ERROR", "WARN", "", "INFO", "DEBUG", "SIMULATE",
];

// RIST parameter descriptions
pub const RIST_URL2_TEXT: &str = "Second peer URL";
pub const RIST_URL3_TEXT: &str = "Third peer URL";
pub const RIST_URL4_TEXT: &str = "Fourth peer URL";
pub const RIST_MAX_BITRATE_TEXT: &str = "Max bitrate in Kbps";
pub const RIST_MAX_BITRATE_LONGTEXT: &str = "Use this value to guarantee that data+retries bitrate never exceeds your pipe size. Default value is 100000 Kbps (100 Mbps)";
pub const RIST_RETRY_INTERVAL_TEXT: &str = "RIST nack minimum retry interval (ms)";
pub const RIST_REORDER_BUFFER_TEXT: &str = "RIST reorder buffer size (ms)";
pub const RIST_MAX_RETRIES_TEXT: &str = "RIST maximum retry count";
pub const BUFFER_TEXT: &str = "RIST retry-buffer queue size (ms)";
pub const BUFFER_LONGTEXT: &str = "This must match the buffer size (latency) configured on the other side. If you are not sure, leave it blank and it will use 1000ms";
pub const RIST_SHARED_SECRET_TEXT: &str = "Shared Secret";
pub const RIST_SHARED_SECRET_LONGTEXT: &str = "This shared secret is a passphare shared between sender and receiver. The AES key is derived from it";
pub const RIST_CNAME_TEXT: &str = "Peer cname";
pub const RIST_CNAME_LONGTEXT: &str = "This name will be sent using the rist RTCP channel and uniquely identifies us";
pub const RIST_PACKET_SIZE_TEXT: &str = "RIST maximum packet size (bytes)";
pub const RIST_SRP_USERNAME_TEXT: &str = "Username used for stream authentication";
pub const RIST_SRP_PASSWORD_TEXT: &str = "Password used for stream authentication";

// Profile selection
pub const RIST_PROFILE_TEXT: &str = "Rist Profile";
pub const RIST_PROFILE_LONGTEXT: &str = "Select the rist profile to use";
pub const RIST_PROFILE: [i32; 3] = [0, 1, 2];
pub const RIST_PROFILE_NAMES: [&str; 3] =
    ["Simple Profile", "Main Profile", "Advanced Profile"];

// Encryption type
pub const RIST_ENCRYPTION_TYPE_TEXT: &str = "Encryption type";
pub const RIST_DEFAULT_ENCRYPTION_TPE: i32 = 128;
pub const RIST_ENCRYPTION_TYPE: [i32; 3] = [0, 128, 256];
pub const RIST_ENCRYPTION_TYPE_NAMES: [&str; 3] =
    ["Disabled", "AES 128 bits", "AES 256 bits"];

// Timing Mode
pub const RIST_TIMING_MODE_TEXT: &str = "Timing mode";
pub const RIST_TIMING_MODE_TYPE: [i32; 3] = [0, 1, 2];
pub const RIST_TIMING_MODE_NAMES: [&str; 3] =
    ["Use Source Time", "Use Arrival Time", "Use RTC"];

// librist log level constants (`enum rist_log_level`)
pub const RIST_LOG_DISABLE: i32 = -1;
pub const RIST_LOG_ERROR: i32 = 3;
pub const RIST_LOG_WARN: i32 = 4;
pub const RIST_LOG_INFO: i32 = 6;
pub const RIST_LOG_DEBUG: i32 = 7;
pub const RIST_LOG_SIMULATE: i32 = 100;

// Verbose level
pub const RIST_VERBOSE_LEVEL_TEXT: &str = "Verbose level";
pub const RIST_VERBOSE_LEVEL_LONGTEXT: &str =
    "This controls how much log data the library will output over stderr";
pub const VERBOSE_LEVEL_TYPE: [i32; 6] = [
    RIST_LOG_DISABLE,
    RIST_LOG_ERROR,
    RIST_LOG_WARN,
    RIST_LOG_INFO,
    RIST_LOG_DEBUG,
    RIST_LOG_SIMULATE,
];
pub const VERBOSE_LEVEL_TYPE_NAMES: [&str; 6] = [
    "Quiet",
    "Errors",
    "Warnings",
    "Info",
    "Debug",
    "Simulate-Loss",
];

/// Maximum packet size allowed by the RIST module (`RIST_MAX_PACKET_SIZE`).
pub const RIST_MAX_PACKET_SIZE: i32 = 10000;

/// Maximum log buffer size (`RIST_MAX_LOG_BUFFER`).
pub const RIST_MAX_LOG_BUFFER: usize = 512;

/// RIST profile values matching `rist_profile[]` / `rist_profile_names[]`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum RistProfile {
    Simple = 0,
    #[default]
    Main = 1,
    Advanced = 2,
}

impl RistProfile {
    /// Converts a raw integer profile code to [`RistProfile`].
    pub const fn from_raw(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Simple),
            1 => Some(Self::Main),
            2 => Some(Self::Advanced),
            _ => None,
        }
    }

    /// Returns the human-readable description from `rist_profile_names`.
    pub const fn label(self) -> &'static str {
        RIST_PROFILE_NAMES[self as usize]
    }
}

/// RIST AES encryption types matching `rist_encryption_type[]`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum RistEncryptionType {
    Disabled = 0,
    #[default]
    Aes128 = 128,
    Aes256 = 256,
}

impl RistEncryptionType {
    /// Converts an integer key bit-width (`0`, `128`, `256`) to [`RistEncryptionType`].
    pub const fn from_raw(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Disabled),
            128 => Some(Self::Aes128),
            256 => Some(Self::Aes256),
            _ => None,
        }
    }

    /// Returns the human-readable description from `rist_encryption_type_names`.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Disabled => RIST_ENCRYPTION_TYPE_NAMES[0],
            Self::Aes128 => RIST_ENCRYPTION_TYPE_NAMES[1],
            Self::Aes256 => RIST_ENCRYPTION_TYPE_NAMES[2],
        }
    }
}

/// RIST timing modes matching `rist_timing_mode_type[]`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum RistTimingMode {
    #[default]
    SourceTime = 0,
    ArrivalTime = 1,
    Rtc = 2,
}

impl RistTimingMode {
    /// Converts a raw integer timing mode (`0`, `1`, `2`) to [`RistTimingMode`].
    pub const fn from_raw(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::SourceTime),
            1 => Some(Self::ArrivalTime),
            2 => Some(Self::Rtc),
            _ => None,
        }
    }

    /// Returns the human-readable description from `rist_timing_mode_names`.
    pub const fn label(self) -> &'static str {
        RIST_TIMING_MODE_NAMES[self as usize]
    }
}

/// Pure-Rust representation of `enum rist_log_level`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RistLogLevel {
    Disable,
    Error,
    Warn,
    Info,
    Debug,
    Simulate,
    Other(i32),
}

impl RistLogLevel {
    /// Converts a raw `int` log level into [`RistLogLevel`].
    pub const fn from_raw(value: i32) -> Self {
        match value {
            RIST_LOG_DISABLE => Self::Disable,
            RIST_LOG_ERROR => Self::Error,
            RIST_LOG_WARN => Self::Warn,
            RIST_LOG_INFO => Self::Info,
            RIST_LOG_DEBUG => Self::Debug,
            RIST_LOG_SIMULATE => Self::Simulate,
            other => Self::Other(other),
        }
    }

    /// Returns the raw `int` value matching `enum rist_log_level`.
    pub const fn as_raw(self) -> i32 {
        match self {
            Self::Disable => RIST_LOG_DISABLE,
            Self::Error => RIST_LOG_ERROR,
            Self::Warn => RIST_LOG_WARN,
            Self::Info => RIST_LOG_INFO,
            Self::Debug => RIST_LOG_DEBUG,
            Self::Simulate => RIST_LOG_SIMULATE,
            Self::Other(v) => v,
        }
    }

    /// Computes the `label_index` and string label in `RIST_LOG_LABEL` exactly as `log_cb` does.
    pub const fn label(self) -> &'static str {
        let raw = self.as_raw();
        let idx = if raw > 8 {
            8
        } else if raw > 0 {
            raw as usize
        } else {
            0
        };
        RIST_LOG_LABEL[idx]
    }
}

/// VLC message severity emitted by `msg_Err`, `msg_Warn`, `msg_Info`, and `msg_Dbg`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcLogSeverity {
    Error,
    Warn,
    Info,
    Debug,
}

/// Recorded log message entry from a VLC object context.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLogEntry {
    pub severity: VlcLogSeverity,
    pub message: String,
}

/// Abstraction over `vlc_object_t *` variable inheritance and logging facilities.
pub trait RistObjectContext {
    fn var_inherit_integer(&self, name: &str) -> i32;
    fn var_inherit_string(&self, name: &str) -> Option<String>;
    fn msg_err(&mut self, msg: &str);
    fn msg_warn(&mut self, msg: &str);
    fn msg_info(&mut self, msg: &str);
    fn msg_dbg(&mut self, msg: &str);
}

/// Self-contained in-memory `vlc_object_t` environment for configuring and testing RIST helpers.
#[derive(Debug, Clone, Default)]
pub struct RistObjectEnv {
    pub vars: HashMap<String, VlcValue>,
    pub logs: Vec<VlcLogEntry>,
}

impl RistObjectEnv {
    /// Creates an empty environment with no configured variables or logs.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts an integer variable into the environment.
    pub fn set_int(&mut self, name: impl Into<String>, value: i64) {
        self.vars.insert(name.into(), VlcValue::Int(value));
    }

    /// Inserts a string variable into the environment.
    pub fn set_str(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.vars
            .insert(name.into(), VlcValue::String(value.into()));
    }

    fn push_log(&mut self, severity: VlcLogSeverity, msg: &str) {
        self.logs.push(VlcLogEntry {
            severity,
            message: msg.to_owned(),
        });
    }
}

impl RistObjectContext for RistObjectEnv {
    fn var_inherit_integer(&self, name: &str) -> i32 {
        match self.vars.get(name) {
            Some(VlcValue::Int(v)) => (*v).clamp(i32::MIN as i64, i32::MAX as i64) as i32,
            Some(VlcValue::Bool(b)) => i32::from(*b),
            _ => 0,
        }
    }

    fn var_inherit_string(&self, name: &str) -> Option<String> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) => Some(s.clone()),
            _ => None,
        }
    }

    fn msg_err(&mut self, msg: &str) {
        self.push_log(VlcLogSeverity::Error, msg);
    }

    fn msg_warn(&mut self, msg: &str) {
        self.push_log(VlcLogSeverity::Warn, msg);
    }

    fn msg_info(&mut self, msg: &str) {
        self.push_log(VlcLogSeverity::Info, msg);
    }

    fn msg_dbg(&mut self, msg: &str) {
        self.push_log(VlcLogSeverity::Debug, msg);
    }
}

/// Pure-Rust representation of `struct rist_peer_config`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RistPeerConfig {
    pub version: i32,
    pub virt_dst_port: i32,
    pub recovery_mode: i32,
    pub recovery_maxbitrate: u32,
    pub recovery_maxbitrate_return: u32,
    pub recovery_length_min: u32,
    pub recovery_length_max: u32,
    pub recovery_reorder_buffer: u32,
    pub recovery_rtt_min: u32,
    pub recovery_rtt_max: u32,
    pub weight: u32,
    pub congestion_control_mode: i32,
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
            virt_dst_port: 0,
            recovery_mode: RIST_RECOVERY_MODE_TIME,
            recovery_maxbitrate: 0,
            recovery_maxbitrate_return: 0,
            recovery_length_min: 0,
            recovery_length_max: 0,
            recovery_reorder_buffer: 0,
            recovery_rtt_min: 0,
            recovery_rtt_max: 0,
            weight: 0,
            congestion_control_mode: RIST_CONGESTION_CONTROL_MODE_NORMAL,
            min_retries: RIST_DEFAULT_MIN_RETRIES,
            max_retries: 0,
            key_size: 0,
            secret: String::new(),
            cname: String::new(),
            srp_username: String::new(),
            srp_password: String::new(),
            address: String::new(),
        }
    }
}

/// Abstraction over `struct rist_ctx *` peer parsing and registration operations.
pub trait RistContext {
    /// Mirrors `rist_parse_address2(addr, &peer_config)`.
    fn parse_address(&mut self, addr: &str, config: &mut RistPeerConfig) -> VlcResult<()>;

    /// Mirrors `rist_peer_create(ctx, &peer, peer_config)`, returning the created peer ID.
    fn peer_create(&mut self, config: &RistPeerConfig) -> VlcResult<u32>;
}

/// Pure-Rust `RistContext` implementation that parses `rist://` query overrides and
/// stores registered peer configurations.
#[derive(Debug, Clone, Default)]
pub struct SimpleRistContext {
    pub peers: Vec<(u32, RistPeerConfig)>,
    next_peer_id: u32,
}

impl SimpleRistContext {
    /// Creates an empty RIST peer context.
    pub fn new() -> Self {
        Self {
            peers: Vec::new(),
            next_peer_id: 1,
        }
    }
}

impl fmt::Display for RistPeerConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "RistPeerConfig(addr={}, virt_dst_port={}, recovery={}..{}ms, rtt={}..{}ms, key_size={})",
            self.address,
            self.virt_dst_port,
            self.recovery_length_min,
            self.recovery_length_max,
            self.recovery_rtt_min,
            self.recovery_rtt_max,
            self.key_size
        )
    }
}

impl RistContext for SimpleRistContext {
    fn parse_address(&mut self, addr: &str, config: &mut RistPeerConfig) -> VlcResult<()> {
        let trimmed = addr.trim();
        if trimmed.is_empty() {
            return Err(VlcError::InvalidArg("empty RIST peer address".to_owned()));
        }

        let (base, query) = match trimmed.split_once('?') {
            Some((b, q)) => (b, Some(q)),
            None => (trimmed, None),
        };

        // Require a host/authority component when a scheme is present, or a non-empty host.
        if let Some((_, rest)) = base.split_once("://") {
            let host_part = rest.split('/').next().unwrap_or("");
            if host_part.is_empty() {
                return Err(VlcError::InvalidArg(format!(
                    "missing host in RIST address '{addr}'"
                )));
            }
        } else if base.is_empty() {
            return Err(VlcError::InvalidArg(format!(
                "invalid RIST address '{addr}'"
            )));
        }

        config.address = base.to_owned();

        if let Some(q) = query {
            for pair in q.split('&').filter(|s| !s.is_empty()) {
                let (key, val) = pair.split_once('=').unwrap_or((pair, ""));
                match key {
                    RIST_URL_PARAM_CNAME => config.cname = val.to_owned(),
                    RIST_URL_PARAM_SECRET => config.secret = val.to_owned(),
                    RIST_URL_PARAM_SRP_USERNAME => config.srp_username = val.to_owned(),
                    RIST_URL_PARAM_SRP_PASSWORD => config.srp_password = val.to_owned(),
                    RIST_URL_PARAM_AES_TYPE => {
                        config.key_size = val.parse::<i32>().map_err(|_| {
                            VlcError::InvalidArg(format!("invalid aes-type '{val}'"))
                        })?;
                    }
                    RIST_URL_PARAM_BANDWIDTH => {
                        config.recovery_maxbitrate = val.parse::<u32>().map_err(|_| {
                            VlcError::InvalidArg(format!("invalid bandwidth '{val}'"))
                        })?;
                    }
                    RIST_URL_PARAM_REORDER_BUFFER => {
                        config.recovery_reorder_buffer = val.parse::<u32>().map_err(|_| {
                            VlcError::InvalidArg(format!("invalid reorder-buffer '{val}'"))
                        })?;
                    }
                    "buffer" | "buffer-min" | "buffer-max" => {
                        let ms = val.parse::<u32>().map_err(|_| {
                            VlcError::InvalidArg(format!("invalid buffer '{val}'"))
                        })?;
                        if key != "buffer-max" {
                            config.recovery_length_min = ms;
                        }
                        if key != "buffer-min" {
                            config.recovery_length_max = ms;
                        }
                    }
                    "rtt-min" => {
                        config.recovery_rtt_min = val.parse::<u32>().map_err(|_| {
                            VlcError::InvalidArg(format!("invalid rtt-min '{val}'"))
                        })?;
                    }
                    "rtt-max" => {
                        config.recovery_rtt_max = val.parse::<u32>().map_err(|_| {
                            VlcError::InvalidArg(format!("invalid rtt-max '{val}'"))
                        })?;
                    }
                    "weight" => {
                        config.weight = val.parse::<u32>().map_err(|_| {
                            VlcError::InvalidArg(format!("invalid weight '{val}'"))
                        })?;
                    }
                    "virt-dst-port" => {
                        config.virt_dst_port = val.parse::<i32>().map_err(|_| {
                            VlcError::InvalidArg(format!("invalid virt-dst-port '{val}'"))
                        })?;
                    }
                    _ => {}
                }
            }
        }

        Ok(())
    }

    fn peer_create(&mut self, config: &RistPeerConfig) -> VlcResult<u32> {
        if config.address.is_empty() {
            return Err(VlcError::InvalidArg(
                "cannot create RIST peer with empty address".to_owned(),
            ));
        }
        let id = self.next_peer_id;
        self.next_peer_id = self.next_peer_id.saturating_add(1);
        self.peers.push((id, config.clone()));
        Ok(id)
    }
}

/// Port of `log_cb(void *arg, enum rist_log_level log_level, const char *msg)`.
///
/// Maps `librist` log levels to VLC logger severities, clamping `label_index` to
/// `0..=8` and trimming the trailing newline/byte just like upstream `(int)strlen(msg) - 1`.
/// Note: upstream maps `RIST_LOG_INFO` to `msg_Warn` because `librist` assigns `INFO`
/// a low priority (Syslog convention) whereas VLC gives `Info` the highest priority.
pub fn log_cb(p_access: &mut impl RistObjectContext, log_level: RistLogLevel, msg: &str) -> i32 {
    let label = log_level.label();

    // Upstream passes `(int)strlen(msg) - 1` to strip librist's trailing '\n'.
    let trimmed = if let Some(stripped) = msg.strip_suffix('\n') {
        stripped
    } else if let Some((idx, _)) = msg.char_indices().next_back() {
        &msg[..idx]
    } else {
        ""
    };

    let formatted = format!("[RIST-{label}]: {trimmed}");
    let raw = log_level.as_raw();

    if raw == RIST_LOG_ERROR {
        p_access.msg_err(&formatted);
    } else if raw == RIST_LOG_WARN {
        p_access.msg_warn(&formatted);
    } else if raw == RIST_LOG_INFO {
        // libRIST follows Syslog log priorities and assigns INFO a low prio, VLC gives Info the highest
        // so make it warn (debug would be too verbose)
        p_access.msg_warn(&formatted);
    } else if raw > RIST_LOG_DEBUG {
        p_access.msg_dbg(&formatted);
    }

    0
}

/// Port of `rist_get_max_packet_size(vlc_object_t *p_this)`.
///
/// Reads `<cfg_prefix>packet-size` and clamps values above [`RIST_MAX_PACKET_SIZE`].
pub fn rist_get_max_packet_size(p_this: &mut impl RistObjectContext, cfg_prefix: &str) -> i32 {
    let key = format!("{cfg_prefix}{RIST_CFG_MAX_PACKET_SIZE}");
    let mut i_max_packet_size = p_this.var_inherit_integer(&key);
    if i_max_packet_size > RIST_MAX_PACKET_SIZE {
        p_this.msg_err(&format!(
            "The maximum packet size configured is bigger than what the library allows {i_max_packet_size} > {RIST_MAX_PACKET_SIZE}, using {RIST_MAX_PACKET_SIZE} instead"
        ));
        i_max_packet_size = RIST_MAX_PACKET_SIZE;
    }
    i_max_packet_size
}

/// Port of `rist_add_peers(vlc_object_t *p_this, struct rist_ctx *ctx, char *psz_url, int i_multipeer_mode, int virt_dst_port, int i_recovery_length)`.
///
/// Reads inherited RIST parameters for `cfg_prefix` (e.g. `"rist-"` or `"sout-rist-"`),
/// clamps negative values with warnings, builds up to 4 peer configurations (`psz_url`,
/// `peer-url2`, `peer-url3`, `peer-url4`), parses URL overrides, and registers each peer
/// with `ctx`. Returns `true` if at least one peer was created.
pub fn rist_add_peers(
    p_this: &mut impl RistObjectContext,
    ctx: &mut impl RistContext,
    cfg_prefix: &str,
    psz_url: Option<&str>,
    mut i_multipeer_mode: i32,
    virt_dst_port: i32,
    mut i_recovery_length: i32,
) -> bool {
    let mut i_rist_reorder_buffer =
        p_this.var_inherit_integer(&format!("{cfg_prefix}{RIST_URL_PARAM_REORDER_BUFFER}"));
    let mut i_rist_retry_interval =
        p_this.var_inherit_integer(&format!("{cfg_prefix}{RIST_CFG_RETRY_INTERVAL}"));
    let mut i_rist_max_retries =
        p_this.var_inherit_integer(&format!("{cfg_prefix}{RIST_CFG_MAX_RETRIES}"));
    let mut i_rist_max_bitrate =
        p_this.var_inherit_integer(&format!("{cfg_prefix}{RIST_URL_PARAM_BANDWIDTH}"));

    if i_recovery_length < 0 {
        p_this.msg_warn(&format!(
            "ignoring negative recovery length {i_recovery_length}"
        ));
        i_recovery_length = 0;
    }
    if i_rist_reorder_buffer < 0 {
        p_this.msg_warn(&format!(
            "ignoring negative reorder buffer {i_rist_reorder_buffer}"
        ));
        i_rist_reorder_buffer = 0;
    }
    if i_rist_retry_interval < 0 {
        p_this.msg_warn(&format!(
            "ignoring negative retry interval {i_rist_retry_interval}"
        ));
        i_rist_retry_interval = 0;
    } else if i_rist_retry_interval > i32::MAX / 10 {
        i_rist_retry_interval = i32::MAX / 10;
    }
    if i_rist_max_retries < 0 {
        p_this.msg_warn(&format!(
            "ignoring negative max retries {i_rist_max_retries}"
        ));
        i_rist_max_retries = 0;
    }
    if i_rist_max_bitrate < 0 {
        p_this.msg_warn(&format!(
            "ignoring negative max bitrate {i_rist_max_bitrate}"
        ));
        i_rist_max_bitrate = 0;
    }
    if i_multipeer_mode < 0 {
        p_this.msg_warn(&format!(
            "ignoring negative multipeer mode {i_multipeer_mode}"
        ));
        i_multipeer_mode = 0;
    }

    let psz_stream_name = p_this.var_inherit_string(&format!("{cfg_prefix}{RIST_URL_PARAM_CNAME}"));
    let psz_shared_secret =
        p_this.var_inherit_string(&format!("{cfg_prefix}{RIST_URL_PARAM_SECRET}"));
    let i_key_size =
        p_this.var_inherit_integer(&format!("{cfg_prefix}{RIST_URL_PARAM_AES_TYPE}"));
    let psz_srp_username =
        p_this.var_inherit_string(&format!("{cfg_prefix}{RIST_URL_PARAM_SRP_USERNAME}"));
    let psz_srp_password =
        p_this.var_inherit_string(&format!("{cfg_prefix}{RIST_URL_PARAM_SRP_PASSWORD}"));

    let recovery_mode = RIST_RECOVERY_MODE_TIME;

    p_this.msg_info(&format!("Setting retry buffer to {i_recovery_length} ms"));

    let addr: [Option<String>; 4] = [
        psz_url.map(str::to_owned),
        p_this.var_inherit_string(&format!("{cfg_prefix}{RIST_CFG_URL2}")),
        p_this.var_inherit_string(&format!("{cfg_prefix}{RIST_CFG_URL3}")),
        p_this.var_inherit_string(&format!("{cfg_prefix}{RIST_CFG_URL4}")),
    ];

    let mut b_peer_alive = false;
    for (i, maybe_addr) in addr.into_iter().enumerate() {
        let Some(peer_url) = maybe_addr else {
            continue;
        };
        if peer_url.is_empty() {
            continue;
        }

        let mut app_peer_config = RistPeerConfig {
            version: RIST_PEER_CONFIG_VERSION,
            virt_dst_port,
            recovery_mode,
            recovery_maxbitrate: i_rist_max_bitrate as u32,
            recovery_maxbitrate_return: 0,
            recovery_length_min: i_recovery_length as u32,
            recovery_length_max: i_recovery_length as u32,
            recovery_reorder_buffer: i_rist_reorder_buffer as u32,
            recovery_rtt_min: i_rist_retry_interval as u32,
            recovery_rtt_max: (10 * i_rist_retry_interval) as u32,
            weight: i_multipeer_mode as u32,
            congestion_control_mode: RIST_CONGESTION_CONTROL_MODE_NORMAL,
            min_retries: RIST_DEFAULT_MIN_RETRIES,
            max_retries: i_rist_max_retries as u32,
            key_size: i_key_size,
            secret: String::new(),
            cname: String::new(),
            srp_username: String::new(),
            srp_password: String::new(),
            address: String::new(),
        };

        if let Some(secret) = psz_shared_secret.as_deref().filter(|s| !s.is_empty()) {
            app_peer_config.secret = secret.to_owned();
        }

        if let Some(cname) = psz_stream_name.as_deref().filter(|s| !s.is_empty()) {
            app_peer_config.cname = cname.to_owned();
        }

        if let Some(srp_user) = psz_srp_username.as_deref().filter(|s| !s.is_empty()) {
            app_peer_config.srp_username = srp_user.to_owned();
        }

        if let Some(srp_pass) = psz_srp_password.as_deref().filter(|s| !s.is_empty()) {
            app_peer_config.srp_password = srp_pass.to_owned();
        }

        // URL overrides
        if ctx.parse_address(&peer_url, &mut app_peer_config).is_err() {
            p_this.msg_err(&format!(
                "Could not parse peer options for sender #{}",
                i + 1
            ));
            continue;
        }

        if ctx.peer_create(&app_peer_config).is_err() {
            p_this.msg_err(&format!(
                "Could not init rist sender #{} at {peer_url}",
                i + 1
            ));
            continue;
        }

        b_peer_alive = true;
    }

    b_peer_alive
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_enum_mappings_match_upstream() {
        assert_eq!(RIST_MAX_QUEUE_BUFFERS, 1024);
        assert_eq!(RIST_MAX_PACKET_SIZE, 10000);
        assert_eq!(RIST_MAX_LOG_BUFFER, 512);
        assert_eq!(RIST_DEFAULT_ENCRYPTION_TPE, 128);
        assert_eq!(RIST_LOG_LABEL.len(), 9);
        assert_eq!(RIST_LOG_LABEL[0], "DISABLED");
        assert_eq!(RIST_LOG_LABEL[3], "ERROR");
        assert_eq!(RIST_LOG_LABEL[4], "WARN");
        assert_eq!(RIST_LOG_LABEL[6], "INFO");
        assert_eq!(RIST_LOG_LABEL[7], "DEBUG");
        assert_eq!(RIST_LOG_LABEL[8], "SIMULATE");

        assert_eq!(RistProfile::from_raw(0), Some(RistProfile::Simple));
        assert_eq!(RistProfile::Main.label(), "Main Profile");
        assert_eq!(
            RistEncryptionType::from_raw(256),
            Some(RistEncryptionType::Aes256)
        );
        assert_eq!(RistEncryptionType::Aes128.label(), "AES 128 bits");
        assert_eq!(RistTimingMode::from_raw(2), Some(RistTimingMode::Rtc));
        assert_eq!(RistTimingMode::ArrivalTime.label(), "Use Arrival Time");
    }

    #[test]
    fn log_cb_routes_severities_and_strips_trailing_newline() {
        let mut env = RistObjectEnv::new();

        assert_eq!(log_cb(&mut env, RistLogLevel::Error, "socket error\n"), 0);
        assert_eq!(log_cb(&mut env, RistLogLevel::Warn, "jitter high\n"), 0);
        assert_eq!(log_cb(&mut env, RistLogLevel::Info, "peer connected\n"), 0);
        assert_eq!(log_cb(&mut env, RistLogLevel::Simulate, "drop pkt\n"), 0);
        // RIST_LOG_DEBUG (7) is not > RIST_LOG_DEBUG, matching upstream `else if (log_level > RIST_LOG_DEBUG)`.
        assert_eq!(log_cb(&mut env, RistLogLevel::Debug, "ignored\n"), 0);

        assert_eq!(
            env.logs,
            vec![
                VlcLogEntry {
                    severity: VlcLogSeverity::Error,
                    message: "[RIST-ERROR]: socket error".to_owned(),
                },
                VlcLogEntry {
                    severity: VlcLogSeverity::Warn,
                    message: "[RIST-WARN]: jitter high".to_owned(),
                },
                VlcLogEntry {
                    severity: VlcLogSeverity::Warn,
                    message: "[RIST-INFO]: peer connected".to_owned(),
                },
                VlcLogEntry {
                    severity: VlcLogSeverity::Debug,
                    message: "[RIST-SIMULATE]: drop pkt".to_owned(),
                },
            ]
        );
    }

    #[test]
    fn get_max_packet_size_clamps_above_limit() {
        let mut env = RistObjectEnv::new();
        env.set_int("rist-packet-size", 1316);
        assert_eq!(rist_get_max_packet_size(&mut env, RIST_ACCESS_CFG_PREFIX), 1316);
        assert!(env.logs.is_empty());

        env.set_int("rist-packet-size", 15000);
        assert_eq!(
            rist_get_max_packet_size(&mut env, RIST_ACCESS_CFG_PREFIX),
            RIST_MAX_PACKET_SIZE
        );
        assert_eq!(env.logs.len(), 1);
        assert_eq!(env.logs[0].severity, VlcLogSeverity::Error);
    }

    #[test]
    fn add_peers_clamps_negatives_and_applies_url_overrides() {
        let mut env = RistObjectEnv::new();
        env.set_int("rist-reorder-buffer", -10);
        env.set_int("rist-retry-interval", i64::from(i32::MAX));
        env.set_int("rist-max-retries", 12);
        env.set_int("rist-bandwidth", 50_000);
        env.set_str("rist-cname", "vlc-main");
        env.set_str("rist-secret", "topsecret");
        env.set_int("rist-aes-type", 128);
        env.set_str("rist-username", "alice");
        env.set_str("rist-password", "pw");
        env.set_str("rist-peer-url2", "rist://10.0.0.2:1971?cname=backup&aes-type=256");
        env.set_str("rist-peer-url3", "");
        env.set_str("rist-peer-url4", "rist://");

        let mut ctx = SimpleRistContext::new();
        let ok = rist_add_peers(
            &mut env,
            &mut ctx,
            RIST_ACCESS_CFG_PREFIX,
            Some("rist://10.0.0.1:1971"),
            -2,
            1970,
            -50,
        );

        assert!(ok);
        assert_eq!(ctx.peers.len(), 2);

        let (id1, p1) = &ctx.peers[0];
        assert_eq!(*id1, 1);
        assert_eq!(p1.address, "rist://10.0.0.1:1971");
        assert_eq!(p1.virt_dst_port, 1970);
        assert_eq!(p1.recovery_length_min, 0);
        assert_eq!(p1.recovery_length_max, 0);
        assert_eq!(p1.recovery_reorder_buffer, 0);
        assert_eq!(p1.recovery_rtt_min, (i32::MAX / 10) as u32);
        assert_eq!(p1.recovery_rtt_max, (10 * (i32::MAX / 10)) as u32);
        assert_eq!(p1.weight, 0);
        assert_eq!(p1.min_retries, 6);
        assert_eq!(p1.max_retries, 12);
        assert_eq!(p1.recovery_maxbitrate, 50_000);
        assert_eq!(p1.key_size, 128);
        assert_eq!(p1.cname, "vlc-main");
        assert_eq!(p1.secret, "topsecret");
        assert_eq!(p1.srp_username, "alice");
        assert_eq!(p1.srp_password, "pw");

        let (id2, p2) = &ctx.peers[1];
        assert_eq!(*id2, 2);
        assert_eq!(p2.address, "rist://10.0.0.2:1971");
        assert_eq!(p2.cname, "backup");
        assert_eq!(p2.key_size, 256);

        // peer-url4 ("rist://") failed parse_address and emitted an error log.
        assert!(env.logs.iter().any(|l| {
            l.severity == VlcLogSeverity::Error
                && l.message.contains("Could not parse peer options for sender #4")
        }));
    }
}
