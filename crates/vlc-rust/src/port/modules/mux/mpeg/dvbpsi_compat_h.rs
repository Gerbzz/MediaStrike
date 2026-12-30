//! Pure-Rust port of `videolan/vlc` `modules/mux/mpeg/dvbpsi_compat.h`.
//!
//! Upstream provenance:
//! - File: `modules/mux/mpeg/dvbpsi_compat.h`
//! - Copyright (C) 2013 VideoLAN Association
//! - Author: Jean-Paul Saman <jpsaman@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides compatibility log filtering and routing between `libdvbpsi`
//! diagnostic callbacks (`dvbpsi_messages`) and VLC's object logger.

#[allow(unused_imports)]
use crate::prelude::*;

/// Encodes a `libdvbpsi` semantic version into `DVBPSI_VERSION_INT` layout
/// (`(major << 16) + (minor << 8) + bugfix`).
pub const fn dvbpsi_version_int(major: u8, minor: u8, bugfix: u8) -> u32 {
    ((major as u32) << 16) + ((minor as u32) << 8) + (bugfix as u32)
}

/// Maximum `DVBPSI_VERSION_INT` (`1.2.0`, i.e. `(1 << 16) + (2 << 8)`) for which
/// noisy libdvbpsi PMT decoder errors are suppressed.
pub const DVBPSI_PMT_WORKAROUND_MAX_VERSION: u32 = (1 << 16) + (2 << 8);

/// Prefix emitted by `libdvbpsi` PMT decoder messages (25 bytes).
pub const DVBPSI_PMT_DECODER_PREFIX: &str = "libdvbpsi (PMT decoder): ";

/// Sub-prefix for PMT invalid section warnings/errors in older `libdvbpsi` (15 bytes).
pub const DVBPSI_PMT_INVALID_SECTION_PREFIX: &str = "invalid section";

/// Sub-prefix for PMT `program_number` mismatch messages in older `libdvbpsi` (28 bytes).
pub const DVBPSI_PMT_PROGRAM_NUMBER_MISMATCH_PREFIX: &str = "'program_number' don't match";

/// Log levels defined by `libdvbpsi` (`dvbpsi_msg_level_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DvbpsiMsgLevel {
    /// `DVBPSI_MSG_NONE`
    None,
    /// `DVBPSI_MSG_ERROR`
    Error,
    /// `DVBPSI_MSG_WARN`
    Warn,
    /// `DVBPSI_MSG_DEBUG`
    Debug,
}

/// Target VLC log severity (`msg_Err`, `msg_Warn`, `msg_Dbg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcLogLevel {
    /// `msg_Err(obj, "%s", msg)`
    Err,
    /// `msg_Warn(obj, "%s", msg)`
    Warn,
    /// `msg_Dbg(obj, "%s", msg)`
    Dbg,
}

/// Compile/runtime configuration corresponding to `DVBPSI_VERSION_INT` and `DVBPSI_DEBUG`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DvbpsiCompatConfig {
    /// Version integer matching `DVBPSI_VERSION_INT`.
    pub version_int: u32,
    /// Whether `DVBPSI_DEBUG` logging is enabled for `None`/`Debug` messages.
    pub debug_enabled: bool,
}

impl Default for DvbpsiCompatConfig {
    fn default() -> Self {
        Self {
            version_int: DVBPSI_PMT_WORKAROUND_MAX_VERSION,
            debug_enabled: false,
        }
    }
}

impl DvbpsiCompatConfig {
    /// Creates a new compatibility configuration.
    pub const fn new(version_int: u32, debug_enabled: bool) -> Self {
        Self {
            version_int,
            debug_enabled,
        }
    }
}

/// Sink receiving translated VLC object log messages (`msg_Err`/`msg_Warn`/`msg_Dbg`).
pub trait VlcLogSink {
    /// Records a log line for `obj_name` at `level`.
    fn log(&mut self, obj_name: Option<&str>, level: VlcLogLevel, msg: &str);
}

/// A single captured VLC log entry.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct RecordedLogEntry {
    pub obj_name: Option<String>,
    pub level: Option<VlcLogLevel>,
    pub message: String,
}

/// In-memory `VlcLogSink` useful for muxer diagnostics and deterministic tests.
#[derive(Debug, Clone, Default)]
pub struct VecLogSink {
    entries: Vec<RecordedLogEntry>,
}

impl VecLogSink {
    /// Creates an empty log sink.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns all recorded log entries.
    pub fn entries(&self) -> &[RecordedLogEntry] {
        &self.entries
    }

    /// Clears all recorded log entries.
    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

impl VlcLogSink for VecLogSink {
    fn log(&mut self, obj_name: Option<&str>, level: VlcLogLevel, msg: &str) {
        self.entries.push(RecordedLogEntry {
            obj_name: obj_name.map(str::to_owned),
            level: Some(level),
            message: msg.to_owned(),
        });
    }
}

/// Safe representation of `dvbpsi_t` carrying `p_sys` (`vlc_object_t *`) and compat config.
#[derive(Debug, Clone)]
pub struct DvbpsiHandle<S> {
    /// Attached VLC object / log sink (`p_dvbpsi->p_sys`).
    pub p_sys: S,
    /// Optional VLC object label for log attribution.
    pub obj_name: Option<String>,
    /// Compatibility filtering configuration.
    pub config: DvbpsiCompatConfig,
}

impl<S> DvbpsiHandle<S> {
    /// Wraps `p_sys` with default `DvbpsiCompatConfig`.
    pub fn new(p_sys: S) -> Self {
        Self {
            p_sys,
            obj_name: None,
            config: DvbpsiCompatConfig::default(),
        }
    }

    /// Wraps `p_sys` with an explicit object name and compatibility configuration.
    pub fn with_config(p_sys: S, obj_name: Option<String>, config: DvbpsiCompatConfig) -> Self {
        Self {
            p_sys,
            obj_name,
            config,
        }
    }

    /// Routes a `libdvbpsi` diagnostic message through `dvbpsi_messages`.
    pub fn messages(&mut self, level: DvbpsiMsgLevel, msg: &str)
    where
        S: VlcLogSink,
    {
        dvbpsi_messages(self, level, msg);
    }
}

/// Returns `true` when an error message from `libdvbpsi <= 1.2.0` matches the
/// suppressed PMT decoder diagnostics.
pub fn should_suppress_pmt_error(msg: &str, version_int: u32) -> bool {
    if version_int > DVBPSI_PMT_WORKAROUND_MAX_VERSION {
        return false;
    }

    match msg.strip_prefix(DVBPSI_PMT_DECODER_PREFIX) {
        Some(rest) => {
            rest.starts_with(DVBPSI_PMT_INVALID_SECTION_PREFIX)
                || rest.starts_with(DVBPSI_PMT_PROGRAM_NUMBER_MISMATCH_PREFIX)
        }
        None => false,
    }
}

/// Evaluates whether a `libdvbpsi` message should be emitted and at which VLC log level.
pub fn dvbpsi_filter_message(
    level: DvbpsiMsgLevel,
    msg: &str,
    config: DvbpsiCompatConfig,
) -> Option<VlcLogLevel> {
    match level {
        DvbpsiMsgLevel::Error => {
            if should_suppress_pmt_error(msg, config.version_int) {
                None
            } else {
                Some(VlcLogLevel::Err)
            }
        }
        DvbpsiMsgLevel::Warn => Some(VlcLogLevel::Warn),
        // In upstream dvbpsi_compat.h, DVBPSI_MSG_NONE falls through into DVBPSI_MSG_DEBUG.
        DvbpsiMsgLevel::None | DvbpsiMsgLevel::Debug => {
            if config.debug_enabled {
                Some(VlcLogLevel::Dbg)
            } else {
                None
            }
        }
    }
}

/// Compatibility callback matching `static inline void dvbpsi_messages(...)` in
/// `modules/mux/mpeg/dvbpsi_compat.h`.
pub fn dvbpsi_messages<S: VlcLogSink>(
    dvbpsi: &mut DvbpsiHandle<S>,
    level: DvbpsiMsgLevel,
    msg: &str,
) {
    if let Some(vlc_level) = dvbpsi_filter_message(level, msg, dvbpsi.config) {
        dvbpsi.p_sys.log(dvbpsi.obj_name.as_deref(), vlc_level, msg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version_constants_and_prefix_lengths() {
        assert_eq!(DVBPSI_PMT_WORKAROUND_MAX_VERSION, 0x0001_0200);
        assert_eq!(
            DVBPSI_PMT_WORKAROUND_MAX_VERSION,
            dvbpsi_version_int(1, 2, 0)
        );
        assert_eq!(DVBPSI_PMT_DECODER_PREFIX.len(), 25);
        assert_eq!(DVBPSI_PMT_INVALID_SECTION_PREFIX.len(), 15);
        assert_eq!(DVBPSI_PMT_PROGRAM_NUMBER_MISMATCH_PREFIX.len(), 28);
    }

    #[test]
    fn test_pmt_error_suppression_by_version() {
        let legacy_cfg = DvbpsiCompatConfig::new(dvbpsi_version_int(1, 2, 0), false);
        let newer_cfg = DvbpsiCompatConfig::new(dvbpsi_version_int(1, 3, 0), false);

        let invalid_sec = "libdvbpsi (PMT decoder): invalid section (table_id 0x02)";
        let mismatch = "libdvbpsi (PMT decoder): 'program_number' don't match (1 != 2)";
        let other_pmt = "libdvbpsi (PMT decoder): CRC check failed";
        let short_msg = "short error";

        assert_eq!(
            dvbpsi_filter_message(DvbpsiMsgLevel::Error, invalid_sec, legacy_cfg),
            None
        );
        assert_eq!(
            dvbpsi_filter_message(DvbpsiMsgLevel::Error, mismatch, legacy_cfg),
            None
        );
        assert_eq!(
            dvbpsi_filter_message(DvbpsiMsgLevel::Error, other_pmt, legacy_cfg),
            Some(VlcLogLevel::Err)
        );
        assert_eq!(
            dvbpsi_filter_message(DvbpsiMsgLevel::Error, short_msg, legacy_cfg),
            Some(VlcLogLevel::Err)
        );

        assert_eq!(
            dvbpsi_filter_message(DvbpsiMsgLevel::Error, invalid_sec, newer_cfg),
            Some(VlcLogLevel::Err)
        );
        assert_eq!(
            dvbpsi_filter_message(DvbpsiMsgLevel::Error, mismatch, newer_cfg),
            Some(VlcLogLevel::Err)
        );
    }

    #[test]
    fn test_warn_none_and_debug_routing() {
        let no_dbg = DvbpsiCompatConfig::new(DVBPSI_PMT_WORKAROUND_MAX_VERSION, false);
        let with_dbg = DvbpsiCompatConfig::new(DVBPSI_PMT_WORKAROUND_MAX_VERSION, true);

        assert_eq!(
            dvbpsi_filter_message(DvbpsiMsgLevel::Warn, "warn", no_dbg),
            Some(VlcLogLevel::Warn)
        );
        assert_eq!(
            dvbpsi_filter_message(DvbpsiMsgLevel::None, "none", no_dbg),
            None
        );
        assert_eq!(
            dvbpsi_filter_message(DvbpsiMsgLevel::Debug, "dbg", no_dbg),
            None
        );

        assert_eq!(
            dvbpsi_filter_message(DvbpsiMsgLevel::None, "none", with_dbg),
            Some(VlcLogLevel::Dbg)
        );
        assert_eq!(
            dvbpsi_filter_message(DvbpsiMsgLevel::Debug, "dbg", with_dbg),
            Some(VlcLogLevel::Dbg)
        );
    }

    #[test]
    fn test_dvbpsi_handle_messages_sink() {
        let mut handle = DvbpsiHandle::with_config(
            VecLogSink::new(),
            Some("mux_ts".to_owned()),
            DvbpsiCompatConfig::new(dvbpsi_version_int(1, 1, 2), true),
        );

        handle.messages(
            DvbpsiMsgLevel::Error,
            "libdvbpsi (PMT decoder): invalid section",
        );
        handle.messages(DvbpsiMsgLevel::Warn, "PMT table version wrapped");
        handle.messages(DvbpsiMsgLevel::Debug, "PSI section queued");

        let entries = handle.p_sys.entries();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].obj_name.as_deref(), Some("mux_ts"));
        assert_eq!(entries[0].level, Some(VlcLogLevel::Warn));
        assert_eq!(entries[0].message, "PMT table version wrapped");
        assert_eq!(entries[1].level, Some(VlcLogLevel::Dbg));
        assert_eq!(entries[1].message, "PSI section queued");
    }
}
