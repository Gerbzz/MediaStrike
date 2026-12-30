//! Pure-Rust port of `videolan/vlc` `modules/access/rist.c` — RIST (Reliable Internet Stream Transport) input module.
//!
//! Upstream provenance:
//! - Source file: `modules/access/rist.c` (and companion config constants from `modules/access/rist.h`)
//! - Copyright (C) 2021, SipRadius LLC (Authors: Sergio Ammirata)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) / GPL-2.0-or-later

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Configuration key prefix for all RIST module variables (`RIST_CFG_PREFIX`).
pub const RIST_CFG_PREFIX: &str = "rist-";

/// NACK format: range-based NACK (`NACK_FMT_RANGE`).
pub const NACK_FMT_RANGE: i32 = 0;
/// NACK format: bitmask-based NACK (`NACK_FMT_BITMASK`).
pub const NACK_FMT_BITMASK: i32 = 1;

/// Supported NACK type integer values (`nack_type_values`).
pub const NACK_TYPE_VALUES: [i32; 2] = [NACK_FMT_RANGE, NACK_FMT_BITMASK];
/// Human-readable NACK type names (`nack_type_names`).
pub const NACK_TYPE_NAMES: [&str; 2] = ["Range", "Bitmask"];

/// Maximum number of queued RIST data blocks drained per read call (`RIST_MAX_QUEUE_BUFFERS`).
pub const RIST_MAX_QUEUE_BUFFERS: usize = 1024;
/// Default recovery buffer latency in milliseconds when `latency` is 0.
pub const RIST_DEFAULT_RECOVERY_BUFFER_MS: i32 = 1000;
/// Default maximum demux/decode jitter passed downstream in milliseconds.
pub const RIST_DEFAULT_MAXIMUM_JITTER_MS: i32 = 5;
/// Default stats callback reporting interval in milliseconds.
pub const RIST_STATS_INTERVAL_MS: i32 = 1000;
/// Default maximum packet size in bytes (`RIST_MAX_PACKET_SIZE`).
pub const RIST_MAX_PACKET_SIZE: usize = 10_000;
/// Default recovery max bitrate in Kbps (`RIST_DEFAULT_RECOVERY_MAXBITRATE`).
pub const RIST_DEFAULT_RECOVERY_MAXBITRATE_KBPS: u32 = 100_000;
/// Default minimum RTT / retry interval in ms (`RIST_DEFAULT_RECOVERY_RTT_MIN`).
pub const RIST_DEFAULT_RECOVERY_RTT_MIN_MS: u32 = 50;
/// Default reorder buffer size in ms (`RIST_DEFAULT_RECOVERY_REORDER_BUFFER`).
pub const RIST_DEFAULT_RECOVERY_REORDER_BUFFER_MS: u32 = 25;
/// Default maximum retry count (`RIST_DEFAULT_MAX_RETRIES`).
pub const RIST_DEFAULT_MAX_RETRIES: u32 = 10;
/// Default virtual destination port (`RIST_DEFAULT_VIRT_DST_PORT`).
pub const RIST_DEFAULT_VIRT_DST_PORT: u16 = 1968;
/// Packet backlog threshold above which a falling-behind debug message is logged.
pub const RIST_BEHIND_WARN_THRESHOLD: i32 = 50;
/// Default `network-caching` delay in milliseconds.
pub const RIST_DEFAULT_NETWORK_CACHING_MS: i64 = 1000;

/// VLC module capability priority (`set_capability("access", 10)`).
pub const RIST_MODULE_CAPABILITY: &str = "access";
pub const RIST_MODULE_SCORE: i32 = 10;
/// VLC module shortcuts (`add_shortcut("librist", "rist", "tr06")`).
pub const RIST_MODULE_SHORTCUTS: [&str; 3] = ["librist", "rist", "tr06"];

/// VLC block flag indicating a stream discontinuity (`BLOCK_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;

/// Configuration variable suffixes (combined with [`RIST_CFG_PREFIX`]).
pub const RIST_CFG_MAXIMUM_JITTER: &str = "maximum-jitter";
pub const RIST_CFG_NACK_TYPE: &str = "nack-type";
pub const RIST_CFG_VIRT_DST_PORT: &str = "virt-dst-port";
pub const RIST_CFG_MAX_PACKET_SIZE: &str = "packet-size";
pub const RIST_CFG_URL2: &str = "peer-url2";
pub const RIST_CFG_URL3: &str = "peer-url3";
pub const RIST_CFG_URL4: &str = "peer-url4";
pub const RIST_CFG_BANDWIDTH: &str = "bandwidth";
pub const RIST_CFG_RETRY_INTERVAL: &str = "retry-interval";
pub const RIST_CFG_REORDER_BUFFER: &str = "reorder-buffer";
pub const RIST_CFG_MAX_RETRIES: &str = "max-retries";
pub const RIST_CFG_VERBOSE_LEVEL: &str = "verbose-level";
pub const RIST_CFG_LATENCY: &str = "latency";
pub const RIST_CFG_CNAME: &str = "cname";
pub const RIST_CFG_PROFILE: &str = "profile";
pub const RIST_CFG_SECRET: &str = "secret";
pub const RIST_CFG_AES_TYPE: &str = "aes-type";
pub const RIST_CFG_TIMING_MODE: &str = "timing-mode";
pub const RIST_CFG_SRP_USERNAME: &str = "srp-username";
pub const RIST_CFG_SRP_PASSWORD: &str = "srp-password";

/// RIST protocol profile (`RIST_PROFILE_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum RistProfile {
    Simple = 0,
    #[default]
    Main = 1,
    Advanced = 2,
}

impl RistProfile {
    /// Converts a raw integer option value into a [`RistProfile`].
    pub fn from_raw(value: i32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Simple),
            1 => Ok(Self::Main),
            2 => Ok(Self::Advanced),
            other => Err(VlcError::InvalidArg(format!("unknown RIST profile: {other}"))),
        }
    }
}

/// RIST NACK packet format.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum RistNackType {
    #[default]
    Range = NACK_FMT_RANGE,
    Bitmask = NACK_FMT_BITMASK,
}

impl RistNackType {
    /// Converts a raw integer option value into a [`RistNackType`].
    pub fn from_raw(value: i32) -> VlcResult<Self> {
        match value {
            NACK_FMT_RANGE => Ok(Self::Range),
            NACK_FMT_BITMASK => Ok(Self::Bitmask),
            other => Err(VlcError::InvalidArg(format!("unknown RIST nack type: {other}"))),
        }
    }
}

/// Verbose logging level matching `enum rist_log_level`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
#[repr(i32)]
pub enum RistLogLevel {
    Disable = -1,
    Error = 3,
    Warn = 4,
    #[default]
    Info = 6,
    Debug = 7,
    Simulate = 8,
}

impl RistLogLevel {
    /// Maps a log level to its `rist_log_label` string.
    pub fn label(self) -> &'static str {
        match self {
            Self::Disable => "DISABLED",
            Self::Error => "ERROR",
            Self::Warn => "WARN",
            Self::Info => "INFO",
            Self::Debug => "DEBUG",
            Self::Simulate => "SIMULATE",
        }
    }
}

/// Flags carried by an incoming `rist_data_block`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum RistDataFlags {
    #[default]
    None,
    /// `RIST_DATA_FLAGS_DISCONTINUITY`
    Discontinuity,
    /// `RIST_DATA_FLAGS_FLOW_BUFFER_START`
    FlowBufferStart,
}

/// Receiver flow status reported in `rist_stats_receiver_flow`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum RistFlowStatus {
    #[default]
    Active = 0,
    /// No data for one buffer length.
    NoDataOneBuffer = 1,
    /// No data for 60 seconds (session timeout).
    SessionTimeout = 2,
}

/// Diagnostic log severity generated by the module.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LogSeverity {
    Error,
    Warn,
    Info,
    Debug,
}

/// Captured log message emitted by [`RistAccess`] or [`RistAccess::on_stats`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RistLogEntry {
    pub severity: LogSeverity,
    pub message: String,
}

/// Logging configuration mirroring `struct rist_logging_settings`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RistLoggingSettings {
    pub log_socket: i32,
    pub log_level: RistLogLevel,
}

impl Default for RistLoggingSettings {
    fn default() -> Self {
        Self {
            log_socket: -1,
            log_level: RistLogLevel::Info,
        }
    }
}

/// Decoded RIST data packet mirroring `struct rist_data_block`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RistDataBlock {
    pub payload: Vec<u8>,
    pub flow_id: u32,
    pub virt_dst_port: u16,
    pub flags: RistDataFlags,
}

impl RistDataBlock {
    /// Creates a new normal RIST data block.
    pub fn new(flow_id: u32, virt_dst_port: u16, payload: Vec<u8>) -> Self {
        Self {
            payload,
            flow_id,
            virt_dst_port,
            flags: RistDataFlags::None,
        }
    }
}

/// Receiver flow statistics mirroring `struct rist_stats_receiver_flow`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RistStatsReceiverFlow {
    pub flow_id: u32,
    pub status: RistFlowStatus,
    pub received: u64,
    pub missing: u32,
    pub reordered: u32,
    pub recovered: u32,
    pub lost: u32,
    pub quality: f64,
    /// Maximum inter-packet spacing (jitter) in microseconds.
    pub max_inter_packet_spacing: u64,
    /// Round-trip time in milliseconds.
    pub rtt: u32,
}

/// Statistics container passed to `cb_stats` (`struct rist_stats`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RistStats {
    pub stats_json: String,
    pub receiver_flow: RistStatsReceiverFlow,
}

/// Module configuration parameters inherited via `var_Inherit*` in `Open()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RistConfig {
    pub url: String,
    pub peer_urls: Vec<String>,
    pub profile: RistProfile,
    pub maximum_jitter_ms: i32,
    pub gre_filter_dst_port: i32,
    pub latency_ms: i32,
    pub verbose_level: RistLogLevel,
    pub nack_type: RistNackType,
    pub network_caching_ms: i64,
    pub max_packet_size: usize,
    pub bandwidth_kbps: u32,
    pub retry_interval_ms: u32,
    pub reorder_buffer_ms: u32,
    pub max_retries: u32,
    pub cname: Option<String>,
    pub secret: Option<String>,
    pub aes_type: u32,
    pub timing_mode: u32,
    pub srp_username: Option<String>,
    pub srp_password: Option<String>,
}

impl Default for RistConfig {
    fn default() -> Self {
        Self {
            url: String::new(),
            peer_urls: Vec::new(),
            profile: RistProfile::Main,
            maximum_jitter_ms: RIST_DEFAULT_MAXIMUM_JITTER_MS,
            gre_filter_dst_port: 0,
            latency_ms: 0,
            verbose_level: RistLogLevel::Info,
            nack_type: RistNackType::Range,
            network_caching_ms: RIST_DEFAULT_NETWORK_CACHING_MS,
            max_packet_size: RIST_MAX_PACKET_SIZE,
            bandwidth_kbps: RIST_DEFAULT_RECOVERY_MAXBITRATE_KBPS,
            retry_interval_ms: RIST_DEFAULT_RECOVERY_RTT_MIN_MS,
            reorder_buffer_ms: RIST_DEFAULT_RECOVERY_REORDER_BUFFER_MS,
            max_retries: RIST_DEFAULT_MAX_RETRIES,
            cname: None,
            secret: None,
            aes_type: 0,
            timing_mode: 0,
            srp_username: None,
            srp_password: None,
        }
    }
}

/// Outcome of a single `rist_receiver_data_read2` poll against the backend.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum RistReadStep {
    /// Received a data block; `queue_depth` mirrors positive `ret` from libRIST.
    Packet {
        block: RistDataBlock,
        queue_depth: i32,
    },
    /// Timed out with no data available (`ret == 0`).
    Timeout,
    /// Unrecoverable transport/library error (`ret < 0`).
    Error(i32),
}

/// Abstract receiver backend mirroring the libRIST C API surface used by `rist.c`.
pub trait RistReceiverBackend {
    /// Configures global logging (`rist_logging_set_global`).
    fn set_global_logging(&mut self, settings: &RistLoggingSettings) -> VlcResult<()>;

    /// Initializes the receiver context (`rist_receiver_create`).
    fn create_receiver(
        &mut self,
        profile: RistProfile,
        settings: &RistLoggingSettings,
    ) -> VlcResult<()>;

    /// Sets the NACK feedback format (`rist_receiver_nack_type_set`).
    fn set_nack_type(&mut self, nack_type: RistNackType) -> VlcResult<()>;

    /// Enables periodic statistics callbacks (`rist_stats_callback_set`).
    fn enable_stats_callback(&mut self, interval_ms: i32) -> VlcResult<()>;

    /// Registers one or more RIST peers (`rist_add_peers`).
    fn add_peers(&mut self, config: &RistConfig, recovery_length_ms: i32) -> VlcResult<()>;

    /// Starts the receiver protocol thread (`rist_start`).
    fn start(&mut self) -> VlcResult<()>;

    /// Reads the next packet or status (`rist_receiver_data_read2`).
    fn read_data(&mut self, timeout_ms: i32) -> RistReadStep;

    /// Destroys the receiver context (`rist_destroy`).
    fn destroy(&mut self);
}

/// Thread-safe in-memory queue backend implementing [`RistReceiverBackend`] for pure-Rust pipelines and testing.
#[derive(Debug, Default)]
pub struct RistQueueBackend {
    pub profile: Option<RistProfile>,
    pub nack_type: Option<RistNackType>,
    pub stats_interval_ms: Option<i32>,
    pub recovery_length_ms: Option<i32>,
    pub peers: Vec<String>,
    pub started: bool,
    pub destroyed: bool,
    pub last_timeout_ms: Option<i32>,
    queue: VecDeque<RistReadStep>,
}

impl RistQueueBackend {
    /// Creates an empty queue backend.
    pub fn new() -> Self {
        Self::default()
    }

    /// Enqueues a single data block with automatic remaining queue depth reporting.
    pub fn push_block(&mut self, block: RistDataBlock) {
        let depth = (self.queue.len() + 1) as i32;
        self.queue.push_back(RistReadStep::Packet {
            block,
            queue_depth: depth,
        });
    }

    /// Enqueues an explicit [`RistReadStep`] (packet with custom depth, timeout, or error).
    pub fn push_step(&mut self, step: RistReadStep) {
        self.queue.push_back(step);
    }
}

impl RistReceiverBackend for RistQueueBackend {
    fn set_global_logging(&mut self, _settings: &RistLoggingSettings) -> VlcResult<()> {
        Ok(())
    }

    fn create_receiver(
        &mut self,
        profile: RistProfile,
        _settings: &RistLoggingSettings,
    ) -> VlcResult<()> {
        self.profile = Some(profile);
        self.destroyed = false;
        Ok(())
    }

    fn set_nack_type(&mut self, nack_type: RistNackType) -> VlcResult<()> {
        self.nack_type = Some(nack_type);
        Ok(())
    }

    fn enable_stats_callback(&mut self, interval_ms: i32) -> VlcResult<()> {
        self.stats_interval_ms = Some(interval_ms);
        Ok(())
    }

    fn add_peers(&mut self, config: &RistConfig, recovery_length_ms: i32) -> VlcResult<()> {
        let mut urls = Vec::new();
        if !config.url.is_empty() {
            urls.push(config.url.clone());
        }
        for u in &config.peer_urls {
            if !u.is_empty() {
                urls.push(u.clone());
            }
        }
        if urls.is_empty() {
            return Err(VlcError::InvalidArg("no valid RIST peer URLs provided".into()));
        }
        self.peers = urls;
        self.recovery_length_ms = Some(recovery_length_ms);
        Ok(())
    }

    fn start(&mut self) -> VlcResult<()> {
        if self.peers.is_empty() {
            return Err(VlcError::Generic("cannot start RIST receiver with no peers".into()));
        }
        self.started = true;
        Ok(())
    }

    fn read_data(&mut self, timeout_ms: i32) -> RistReadStep {
        self.last_timeout_ms = Some(timeout_ms);
        self.queue.pop_front().unwrap_or(RistReadStep::Timeout)
    }

    fn destroy(&mut self) {
        self.started = false;
        self.destroyed = true;
        self.queue.clear();
    }
}

/// Shared mutable synchronization state protected by `p_sys->lock`.
#[derive(Debug, Default)]
struct RistLockState {
    flow_id: u32,
    eof: bool,
}

/// Thread-safe handle allowing an external stats callback thread to report stats into [`RistAccess`].
#[derive(Debug, Clone)]
pub struct RistStatsHandle {
    shared: Arc<Mutex<RistLockState>>,
    cumulative_loss: Arc<AtomicU32>,
    recovery_buffer_ms: i32,
    logs: Arc<Mutex<Vec<RistLogEntry>>>,
}

impl RistStatsHandle {
    /// Processes a stats snapshot identically to `cb_stats()` in `modules/access/rist.c`.
    pub fn on_stats(&self, stats: &RistStats) {
        self.push_log(LogSeverity::Debug, format!("[RIST-STATS]: {}", stats.stats_json));

        let flow = &stats.receiver_flow;
        let cumulative = self
            .cumulative_loss
            .fetch_add(flow.lost, Ordering::Relaxed)
            .wrapping_add(flow.lost);

        self.push_log(
            LogSeverity::Debug,
            format!(
                "[RIST-STATS]: received {}, missing {}, reordered {}, recovered {}, lost {}, Q {:.2}, max jitter (us) {}, rtt {}ms, cumulative loss {}",
                flow.received,
                flow.missing,
                flow.reordered,
                flow.recovered,
                flow.lost,
                flow.quality,
                flow.max_inter_packet_spacing,
                flow.rtt,
                cumulative
            ),
        );

        let recovery_us = i64::from(self.recovery_buffer_ms).saturating_mul(1000);
        if (flow.max_inter_packet_spacing as i64) > recovery_us {
            self.push_log(
                LogSeverity::Error,
                format!(
                    "The IP network jitter exceeded your recovery buffer size, {} > {} us, you should increase the recovery buffer size or fix your source/network jitter",
                    flow.max_inter_packet_spacing, recovery_us
                ),
            );
        }

        if i64::from(flow.rtt) > i64::from(self.recovery_buffer_ms) {
            self.push_log(
                LogSeverity::Error,
                format!(
                    "The RTT between us and the sender is higher than the configured recovery buffer size, {} > {} ms, you should increase the recovery buffer size",
                    flow.rtt, self.recovery_buffer_ms
                ),
            );
        }

        if let Ok(mut guard) = self.shared.lock() {
            // status == 1 is no data for one buffer length;
            // status == 2 is no data for 60 seconds (session timeout).
            if guard.flow_id == flow.flow_id && flow.status == RistFlowStatus::SessionTimeout {
                guard.eof = true;
            }
        }
    }

    /// Returns the cumulative packet loss counter accumulated across stats callbacks.
    pub fn cumulative_loss(&self) -> u32 {
        self.cumulative_loss.load(Ordering::Relaxed)
    }

    fn push_log(&self, severity: LogSeverity, message: String) {
        if let Ok(mut logs) = self.logs.lock() {
            logs.push(RistLogEntry { severity, message });
        }
    }
}

/// Stream control queries handled by `Control()` in `modules/access/rist.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum StreamControlQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetPtsDelay,
}

/// Typed response returned by [`RistAccess::control`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamControlResponse {
    Bool(bool),
    PtsDelay(VlcTick),
}

/// Output produced by [`RistAccess::block_rist`].
#[derive(Debug, Clone, PartialEq)]
pub struct RistBlockResult {
    /// Coalesced payload buffer, or `None` when timed out / empty / EOF.
    pub frame: Option<VlcFrame>,
    /// Set to `true` when the stream has reached unrecoverable EOF or session timeout.
    pub eof: bool,
}

/// RIST stream access instance mirroring `stream_t` + `stream_sys_t`.
#[derive(Debug)]
pub struct RistAccess<B: RistReceiverBackend> {
    backend: B,
    gre_filter_dst_port: i32,
    recovery_buffer_ms: i32,
    maximum_jitter_ms: i32,
    network_caching_ms: i64,
    logging_settings: RistLoggingSettings,
    shared: Arc<Mutex<RistLockState>>,
    cumulative_loss: Arc<AtomicU32>,
    logs: Arc<Mutex<Vec<RistLogEntry>>>,
    closed: bool,
}

impl<B: RistReceiverBackend> RistAccess<B> {
    /// Opens and starts a RIST receiver stream (`Open()` in `modules/access/rist.c`).
    pub fn open(config: RistConfig, mut backend: B) -> VlcResult<Self> {
        let mut gre_filter_dst_port = config.gre_filter_dst_port;
        if gre_filter_dst_port % 2 != 0 {
            return Err(VlcError::Generic(
                "Virtual destination port must be an even number.".into(),
            ));
        }
        if config.profile == RistProfile::Simple {
            gre_filter_dst_port = 0;
        }

        let recovery_length = if config.latency_ms == 0 {
            // Auto-configure the recovery buffer (1 second, libRIST default)
            RIST_DEFAULT_RECOVERY_BUFFER_MS
        } else {
            config.latency_ms
        };

        let global_logging = RistLoggingSettings::default();
        backend
            .set_global_logging(&global_logging)
            .map_err(|e| VlcError::Generic(format!("Could not set logging: {e}")))?;

        let logging_settings = RistLoggingSettings {
            log_socket: -1,
            log_level: config.verbose_level,
        };

        backend
            .create_receiver(config.profile, &logging_settings)
            .map_err(|e| VlcError::Generic(format!("Could not create rist receiver context: {e}")))?;

        if let Err(err) = backend.set_nack_type(config.nack_type) {
            backend.destroy();
            return Err(VlcError::Generic(format!("Could not set nack type: {err}")));
        }

        if let Err(err) = backend.enable_stats_callback(RIST_STATS_INTERVAL_MS) {
            backend.destroy();
            return Err(VlcError::Generic(format!(
                "Could not enable stats callback: {err}"
            )));
        }

        if let Err(err) = backend.add_peers(&config, recovery_length) {
            backend.destroy();
            return Err(VlcError::Generic(format!("Failed to add RIST peers: {err}")));
        }

        if let Err(err) = backend.start() {
            backend.destroy();
            return Err(VlcError::Generic(format!(
                "Could not start rist receiver: {err}"
            )));
        }

        Ok(Self {
            backend,
            gre_filter_dst_port,
            recovery_buffer_ms: recovery_length,
            maximum_jitter_ms: config.maximum_jitter_ms,
            network_caching_ms: config.network_caching_ms,
            logging_settings,
            shared: Arc::new(Mutex::new(RistLockState::default())),
            cumulative_loss: Arc::new(AtomicU32::new(0)),
            logs: Arc::new(Mutex::new(Vec::new())),
            closed: false,
        })
    }

    /// Returns a thread-safe stats callback handle mirroring `cb_stats`.
    pub fn stats_handle(&self) -> RistStatsHandle {
        RistStatsHandle {
            shared: Arc::clone(&self.shared),
            cumulative_loss: Arc::clone(&self.cumulative_loss),
            recovery_buffer_ms: self.recovery_buffer_ms,
            logs: Arc::clone(&self.logs),
        }
    }

    /// Invokes `cb_stats` directly with a stats payload.
    pub fn on_stats(&self, stats: &RistStats) {
        self.stats_handle().on_stats(stats);
    }

    /// Handles stream control queries (`Control()` in `modules/access/rist.c`).
    pub fn control(&self, query: StreamControlQuery) -> VlcResult<StreamControlResponse> {
        match query {
            StreamControlQuery::CanSeek
            | StreamControlQuery::CanFastSeek
            | StreamControlQuery::CanPause
            | StreamControlQuery::CanControlPace => Ok(StreamControlResponse::Bool(false)),
            StreamControlQuery::GetPtsDelay => Ok(StreamControlResponse::PtsDelay(
                vlc_tick_from_ms(self.network_caching_ms),
            )),
        }
    }

    /// Reads and coalesces queued RIST packets into a single [`VlcFrame`] (`BlockRIST()`).
    pub fn block_rist(&mut self) -> RistBlockResult {
        let mut read_timeout_ms = self.maximum_jitter_ms;

        // Propagate session timeout EOF set by the stats callback.
        if let Ok(guard) = self.shared.lock() {
            if guard.eof {
                drop(guard);
                self.push_log(
                    LogSeverity::Error,
                    "RIST session timed out, ending stream".into(),
                );
                return RistBlockResult {
                    frame: None,
                    eof: true,
                };
            }
        }

        let mut items: Vec<RistDataBlock> = Vec::new();
        let mut total_size: usize = 0;
        let mut frame_flags: u32 = 0;
        let mut last_ret: i32 = 0;

        loop {
            match self.backend.read_data(read_timeout_ms) {
                RistReadStep::Packet { block, queue_depth } => {
                    last_ret = queue_depth;
                    if self.gre_filter_dst_port > 0
                        && i32::from(block.virt_dst_port) != self.gre_filter_dst_port
                    {
                        continue;
                    }
                    read_timeout_ms = 0;

                    total_size = total_size.saturating_add(block.payload.len());
                    let block_flow_id = block.flow_id;
                    let block_flags = block.flags;
                    items.push(block);

                    let mut flow_or_flag_break = false;
                    let mut new_flow_detected = false;
                    if let Ok(mut guard) = self.shared.lock() {
                        if guard.flow_id != block_flow_id
                            || block_flags == RistDataFlags::Discontinuity
                            || block_flags == RistDataFlags::FlowBufferStart
                        {
                            if guard.flow_id != block_flow_id {
                                guard.flow_id = block_flow_id;
                                new_flow_detected = true;
                            }
                            frame_flags = BLOCK_FLAG_DISCONTINUITY;
                            flow_or_flag_break = true;
                        }
                    }
                    if new_flow_detected {
                        self.push_log(
                            LogSeverity::Info,
                            format!("New flow detected with id {block_flow_id}"),
                        );
                    }
                    if flow_or_flag_break {
                        break;
                    }

                    if items.len() >= RIST_MAX_QUEUE_BUFFERS {
                        break;
                    }
                }
                RistReadStep::Timeout => {
                    last_ret = 0;
                    break;
                }
                RistReadStep::Error(err_code) => {
                    last_ret = err_code;
                    break;
                }
            }
        }

        if last_ret > RIST_BEHIND_WARN_THRESHOLD {
            self.push_log(
                LogSeverity::Debug,
                format!("Falling behind reading rist buffer by {last_ret} packets"),
            );
        }

        if last_ret < 0 {
            self.push_log(
                LogSeverity::Error,
                format!(
                    "Unrecoverable error {last_ret} while reading from rist, ending stream"
                ),
            );
            return RistBlockResult {
                frame: None,
                eof: true,
            };
        }

        if total_size == 0 {
            return RistBlockResult {
                frame: None,
                eof: false,
            };
        }

        let mut merged = Vec::with_capacity(total_size);
        for item in items {
            merged.extend_from_slice(&item.payload);
        }

        let mut frame = VlcFrame::new(merged);
        frame.flags = frame_flags;

        RistBlockResult {
            frame: Some(frame),
            eof: false,
        }
    }

    /// Returns the effective GRE virtual destination port filter.
    pub fn gre_filter_dst_port(&self) -> i32 {
        self.gre_filter_dst_port
    }

    /// Returns the configured recovery buffer length in milliseconds.
    pub fn recovery_buffer_ms(&self) -> i32 {
        self.recovery_buffer_ms
    }

    /// Returns the current active flow ID.
    pub fn flow_id(&self) -> u32 {
        self.shared.lock().map(|g| g.flow_id).unwrap_or(0)
    }

    /// Returns cumulative packet loss observed via stats callbacks.
    pub fn cumulative_loss(&self) -> u32 {
        self.cumulative_loss.load(Ordering::Relaxed)
    }

    /// Returns the active logging settings.
    pub fn logging_settings(&self) -> &RistLoggingSettings {
        &self.logging_settings
    }

    /// Drains all recorded diagnostic log entries.
    pub fn take_logs(&self) -> Vec<RistLogEntry> {
        self.logs
            .lock()
            .map(|mut g| std::mem::take(&mut *g))
            .unwrap_or_default()
    }

    /// Provides immutable access to the underlying receiver backend.
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Provides mutable access to the underlying receiver backend.
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Explicitly closes the RIST receiver (`Close()` in `modules/access/rist.c`).
    pub fn close(mut self) {
        self.destroy_once();
    }

    /// Closes the RIST receiver in place without consuming `self`.
    pub fn close_in_place(&mut self) {
        self.destroy_once();
    }

    fn destroy_once(&mut self) {
        if !self.closed {
            self.backend.destroy();
            self.closed = true;
        }
    }

    fn push_log(&self, severity: LogSeverity, message: String) {
        if let Ok(mut logs) = self.logs.lock() {
            logs.push(RistLogEntry { severity, message });
        }
    }
}

impl<B: RistReceiverBackend> Drop for RistAccess<B> {
    fn drop(&mut self) {
        self.destroy_once();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_config(url: &str) -> RistConfig {
        RistConfig {
            url: url.to_string(),
            ..RistConfig::default()
        }
    }

    #[test]
    fn open_validates_even_virt_dst_port_and_simple_profile_override() {
        let odd_cfg = RistConfig {
            url: "rist://127.0.0.1:2000".into(),
            gre_filter_dst_port: 2001,
            ..RistConfig::default()
        };
        let err = RistAccess::open(odd_cfg, RistQueueBackend::new()).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));

        let simple_cfg = RistConfig {
            url: "rist://127.0.0.1:2000".into(),
            profile: RistProfile::Simple,
            gre_filter_dst_port: 2002,
            latency_ms: 0,
            ..RistConfig::default()
        };
        let access = RistAccess::open(simple_cfg, RistQueueBackend::new()).unwrap();
        assert_eq!(access.gre_filter_dst_port(), 0);
        assert_eq!(access.recovery_buffer_ms(), RIST_DEFAULT_RECOVERY_BUFFER_MS);
        assert_eq!(
            access.backend().recovery_length_ms,
            Some(RIST_DEFAULT_RECOVERY_BUFFER_MS)
        );
        assert!(access.backend().started);
    }

    #[test]
    fn control_queries_and_pts_delay() {
        let cfg = RistConfig {
            url: "rist://127.0.0.1:2000".into(),
            network_caching_ms: 250,
            ..RistConfig::default()
        };
        let access = RistAccess::open(cfg, RistQueueBackend::new()).unwrap();
        assert_eq!(
            access.control(StreamControlQuery::CanSeek).unwrap(),
            StreamControlResponse::Bool(false)
        );
        assert_eq!(
            access.control(StreamControlQuery::CanFastSeek).unwrap(),
            StreamControlResponse::Bool(false)
        );
        assert_eq!(
            access.control(StreamControlQuery::CanPause).unwrap(),
            StreamControlResponse::Bool(false)
        );
        assert_eq!(
            access.control(StreamControlQuery::CanControlPace).unwrap(),
            StreamControlResponse::Bool(false)
        );
        assert_eq!(
            access.control(StreamControlQuery::GetPtsDelay).unwrap(),
            StreamControlResponse::PtsDelay(vlc_tick_from_ms(250))
        );
    }

    #[test]
    fn block_rist_filters_ports_coalesces_packets_and_flags_new_flow() {
        let cfg = RistConfig {
            url: "rist://127.0.0.1:2000".into(),
            gre_filter_dst_port: 4000,
            maximum_jitter_ms: 5,
            ..RistConfig::default()
        };
        let mut backend = RistQueueBackend::new();
        // Dropped due to virt_dst_port filter
        backend.push_block(RistDataBlock::new(10, 4002, b"wrong-port".to_vec()));
        // Flow 10 starts -> breaks immediately with BLOCK_FLAG_DISCONTINUITY
        backend.push_block(RistDataBlock::new(10, 4000, b"first".to_vec()));
        // Subsequent packets on flow 10 coalesce into a single frame
        backend.push_block(RistDataBlock::new(10, 4000, b"hello ".to_vec()));
        backend.push_block(RistDataBlock::new(10, 4000, b"rist".to_vec()));

        let mut access = RistAccess::open(cfg, backend).unwrap();

        let first = access.block_rist();
        assert!(!first.eof);
        let f1 = first.frame.expect("first flow packet");
        assert_eq!(f1.data, b"first");
        assert_eq!(f1.flags, BLOCK_FLAG_DISCONTINUITY);
        assert_eq!(access.flow_id(), 10);

        let second = access.block_rist();
        assert!(!second.eof);
        let f2 = second.frame.expect("coalesced packets");
        assert_eq!(f2.data, b"hello rist");
        assert_eq!(f2.flags, 0);
    }

    #[test]
    fn stats_callback_tracks_loss_warnings_and_session_timeout_eof() {
        let cfg = RistConfig {
            url: "rist://127.0.0.1:2000".into(),
            latency_ms: 100,
            ..RistConfig::default()
        };
        let mut backend = RistQueueBackend::new();
        backend.push_block(RistDataBlock::new(42, 0, b"pkt".to_vec()));
        let mut access = RistAccess::open(cfg, backend).unwrap();

        // Establish flow_id = 42
        let res = access.block_rist();
        assert!(res.frame.is_some());
        assert_eq!(access.flow_id(), 42);

        let stats = RistStats {
            stats_json: "{\"flow\":42}".into(),
            receiver_flow: RistStatsReceiverFlow {
                flow_id: 42,
                status: RistFlowStatus::SessionTimeout,
                received: 100,
                missing: 3,
                reordered: 1,
                recovered: 2,
                lost: 4,
                quality: 96.0,
                max_inter_packet_spacing: 250_000, // > 100ms * 1000 us
                rtt: 150,                          // > 100ms
            },
        };
        access.on_stats(&stats);

        assert_eq!(access.cumulative_loss(), 4);
        let logs = access.take_logs();
        assert!(logs.iter().any(|l| l.severity == LogSeverity::Error && l.message.contains("jitter exceeded")));
        assert!(logs.iter().any(|l| l.severity == LogSeverity::Error && l.message.contains("RTT between us")));

        let after_timeout = access.block_rist();
        assert!(after_timeout.eof);
        assert!(after_timeout.frame.is_none());
    }

    #[test]
    fn block_rist_handles_unrecoverable_backend_error_and_close() {
        let mut backend = RistQueueBackend::new();
        backend.push_step(RistReadStep::Error(-5));
        let mut access = RistAccess::open(test_config("rist://127.0.0.1:2000"), backend).unwrap();

        let res = access.block_rist();
        assert!(res.eof);
        assert!(res.frame.is_none());

        access.close_in_place();
        assert!(access.backend().destroyed);
    }
}
