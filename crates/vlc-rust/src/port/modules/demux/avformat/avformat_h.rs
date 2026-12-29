//! Pure-Rust port of `videolan/vlc` header `modules/demux/avformat/avformat.h`
//! (libavformat muxer/demuxer module entrypoints, log callback, and option text).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/demux/avformat/avformat.h`
//! - Copyright (C) 2001-2008 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   also compatible with GPL-2.0-or-later in MediaStrike.

use std::fmt;

use crate::prelude::*;

/// Short UI label for the avformat muxer selection option (`MUX_TEXT`).
pub const MUX_TEXT: &str = "Avformat mux";

/// Long UI description for the avformat muxer selection option (`MUX_LONGTEXT`).
pub const MUX_LONGTEXT: &str = "Force use of a specific avformat muxer.";

/// Short UI label for the avformat format name option (`FORMAT_TEXT`).
pub const FORMAT_TEXT: &str = "Format name";

/// Long UI description for the avformat format name option (`FORMAT_LONGTEXT`).
pub const FORMAT_LONGTEXT: &str = "Internal libavcodec format name";

/// VLC module configuration key for forcing an avformat demuxer format.
pub const OPT_DEMUX_FORMAT: &str = "avformat-format";

/// VLC module configuration key for demuxer key-value options.
pub const OPT_DEMUX_OPTIONS: &str = "avformat-options";

/// VLC module configuration key for forcing an avformat muxer format.
pub const OPT_MUX_NAME: &str = "sout-avformat-mux";

/// VLC module configuration key for muxer key-value options.
pub const OPT_MUX_OPTIONS: &str = "sout-avformat-options";

/// VLC module configuration key for resetting muxer timestamps to zero.
pub const OPT_MUX_RESET_TS: &str = "sout-avformat-reset-ts";

/// Static descriptor pairing a VLC option key with its short and long UI strings.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AvformatOptionDesc {
    pub key: &'static str,
    pub text: &'static str,
    pub longtext: &'static str,
}

/// Option descriptor for `avformat-format` (`FORMAT_TEXT` / `FORMAT_LONGTEXT`).
pub const DEMUX_FORMAT_OPTION: AvformatOptionDesc = AvformatOptionDesc {
    key: OPT_DEMUX_FORMAT,
    text: FORMAT_TEXT,
    longtext: FORMAT_LONGTEXT,
};

/// Option descriptor for `sout-avformat-mux` (`MUX_TEXT` / `MUX_LONGTEXT`).
pub const MUX_FORMAT_OPTION: AvformatOptionDesc = AvformatOptionDesc {
    key: OPT_MUX_NAME,
    text: MUX_TEXT,
    longtext: MUX_LONGTEXT,
};

/// Standard libavutil / libavcodec log severity levels passed to [`LibavcodecCallback`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(i32)]
pub enum AvLogLevel {
    Quiet = -8,
    Panic = 0,
    Fatal = 8,
    Error = 16,
    Warning = 24,
    Info = 32,
    Verbose = 40,
    Debug = 48,
    Trace = 56,
}

impl AvLogLevel {
    /// Maps a raw FFmpeg/libav `AV_LOG_*` integer level to the nearest [`AvLogLevel`].
    pub const fn from_raw(level: i32) -> Self {
        if level <= -8 {
            Self::Quiet
        } else if level <= 0 {
            Self::Panic
        } else if level <= 8 {
            Self::Fatal
        } else if level <= 16 {
            Self::Error
        } else if level <= 24 {
            Self::Warning
        } else if level <= 32 {
            Self::Info
        } else if level <= 40 {
            Self::Verbose
        } else if level <= 48 {
            Self::Debug
        } else {
            Self::Trace
        }
    }

    /// Returns the canonical raw FFmpeg/libav `AV_LOG_*` integer value.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }

    /// Returns a human-readable severity tag for diagnostic output.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Quiet => "quiet",
            Self::Panic => "panic",
            Self::Fatal => "fatal",
            Self::Error => "error",
            Self::Warning => "warning",
            Self::Info => "info",
            Self::Verbose => "verbose",
            Self::Debug => "debug",
            Self::Trace => "trace",
        }
    }
}

/// Structured log event emitted by [`libavcodec_callback`] / [`LibavcodecCallback`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AvLogMessage {
    pub level: AvLogLevel,
    pub raw_level: i32,
    pub message: String,
}

/// Safe Rust counterpart to the `void *p_opaque` receiver used by `LibavcodecCallback`.
pub trait AvLogCallback {
    fn on_log(&mut self, entry: AvLogMessage);
}

/// In-memory log collector implementing [`AvLogCallback`] with level filtering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BufferedAvLog {
    pub max_level: AvLogLevel,
    entries: Vec<AvLogMessage>,
}

impl Default for BufferedAvLog {
    fn default() -> Self {
        Self::new(AvLogLevel::Info)
    }
}

impl BufferedAvLog {
    /// Creates a new log buffer retaining messages up to and including `max_level`.
    pub fn new(max_level: AvLogLevel) -> Self {
        Self {
            max_level,
            entries: Vec::new(),
        }
    }

    /// Returns all captured log entries in emission order.
    pub fn entries(&self) -> &[AvLogMessage] {
        &self.entries
    }

    /// Clears all captured log entries.
    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

impl AvLogCallback for BufferedAvLog {
    fn on_log(&mut self, entry: AvLogMessage) {
        if self.max_level != AvLogLevel::Quiet && entry.raw_level <= self.max_level.as_raw() {
            self.entries.push(entry);
        }
    }
}

/// Formats and forwards a libavcodec/libavformat log message to `opaque`
/// (`LibavcodecCallback`).
pub fn libavcodec_callback(
    opaque: Option<&mut dyn AvLogCallback>,
    level: i32,
    args: fmt::Arguments<'_>,
) {
    if let Some(sink) = opaque {
        let formatted = fmt::format(args);
        let trimmed = formatted.trim_end_matches(['\r', '\n']).to_string();
        sink.on_log(AvLogMessage {
            level: AvLogLevel::from_raw(level),
            raw_level: level,
            message: trimmed,
        });
    }
}

/// C-name entrypoint matching `void LibavcodecCallback(void *p_opaque, int i_level, const char *psz_format, va_list va)`.
#[allow(non_snake_case)]
pub fn LibavcodecCallback(
    opaque: Option<&mut dyn AvLogCallback>,
    level: i32,
    message: &str,
) {
    libavcodec_callback(opaque, level, format_args!("{message}"));
}

/// Configuration and object context passed to [`avformat_open_demux`] and
/// [`avformat_open_mux`] (replacing `vlc_object_t *`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AvformatObjectContext {
    pub object_name: String,
    pub format_name: Option<String>,
    pub mux_name: Option<String>,
    pub options: Vec<(String, String)>,
    pub reset_ts: bool,
    pub access_protocol: Option<String>,
    pub target_path: Option<String>,
}

impl AvformatObjectContext {
    /// Creates a demuxer object context with an optional forced format name.
    pub fn for_demux(
        object_name: impl Into<String>,
        format_name: Option<impl Into<String>>,
    ) -> Self {
        Self {
            object_name: object_name.into(),
            format_name: format_name
                .map(Into::into)
                .filter(|s| !s.trim().is_empty()),
            ..Self::default()
        }
    }

    /// Creates a muxer object context with an optional forced muxer name and target path.
    pub fn for_mux(
        object_name: impl Into<String>,
        mux_name: Option<impl Into<String>>,
        target_path: Option<impl Into<String>>,
    ) -> Self {
        Self {
            object_name: object_name.into(),
            mux_name: mux_name.map(Into::into).filter(|s| !s.trim().is_empty()),
            target_path: target_path
                .map(Into::into)
                .filter(|s| !s.trim().is_empty()),
            ..Self::default()
        }
    }

    /// Parses comma-separated `key=value` pairs (matching `avformat-options` /
    /// `sout-avformat-options` syntax) and appends valid entries.
    pub fn parse_options_str(&mut self, raw: &str) -> VlcResult<()> {
        for token in raw.split(',') {
            let trimmed = token.trim();
            if trimmed.is_empty() {
                continue;
            }
            let Some((k, v)) = trimmed.split_once('=') else {
                return Err(VlcError::InvalidArg(format!(
                    "expected key=value option, got {trimmed:?}"
                )));
            };
            let key = k.trim();
            if key.is_empty() {
                return Err(VlcError::InvalidArg(
                    "avformat option key must not be empty".to_string(),
                ));
            }
            self.options.push((key.to_string(), v.trim().to_string()));
        }
        Ok(())
    }
}

/// Lifecycle state of an avformat demuxer/muxer session.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvformatModuleState {
    #[default]
    Closed,
    DemuxOpen,
    MuxOpen,
}

/// Contract for a demuxer backend wired through `avformat_OpenDemux` / `avformat_CloseDemux`.
pub trait AvformatDemuxBackend {
    fn open_demux(&mut self, ctx: &AvformatObjectContext) -> VlcResult<()>;
    fn close_demux(&mut self);
}

/// Contract for a muxer backend wired through `avformat_OpenMux` / `avformat_CloseMux`.
pub trait AvformatMuxBackend {
    fn open_mux(&mut self, ctx: &AvformatObjectContext) -> VlcResult<()>;
    fn close_mux(&mut self);
}

/// Stateful pure-Rust avformat module descriptor implementing both
/// [`AvformatDemuxBackend`] and [`AvformatMuxBackend`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AvformatModule {
    state: AvformatModuleState,
    active_format: Option<String>,
    options: Vec<(String, String)>,
    reset_ts: bool,
    last_pcr: VlcTick,
}

impl AvformatModule {
    /// Creates a new closed [`AvformatModule`].
    pub fn new() -> Self {
        Self {
            state: AvformatModuleState::Closed,
            active_format: None,
            options: Vec::new(),
            reset_ts: false,
            last_pcr: VLC_TICK_INVALID,
        }
    }

    /// Returns the current lifecycle state.
    pub const fn state(&self) -> AvformatModuleState {
        self.state
    }

    /// Returns the active forced format or muxer name, if configured.
    pub fn active_format(&self) -> Option<&str> {
        self.active_format.as_deref()
    }

    /// Returns the parsed module options attached during `open_demux` / `open_mux`.
    pub fn options(&self) -> &[(String, String)] {
        &self.options
    }

    /// Returns whether timestamp reset (`sout-avformat-reset-ts`) is active.
    pub const fn reset_ts(&self) -> bool {
        self.reset_ts
    }

    /// Returns the last recorded PCR tick (or [`VLC_TICK_INVALID`] when closed/unset).
    pub const fn last_pcr(&self) -> VlcTick {
        self.last_pcr
    }

    fn reset(&mut self) {
        self.state = AvformatModuleState::Closed;
        self.active_format = None;
        self.options.clear();
        self.reset_ts = false;
        self.last_pcr = VLC_TICK_INVALID;
    }
}

impl AvformatDemuxBackend for AvformatModule {
    fn open_demux(&mut self, ctx: &AvformatObjectContext) -> VlcResult<()> {
        if self.state != AvformatModuleState::Closed {
            return Err(VlcError::Generic(
                "avformat module is already open".to_string(),
            ));
        }
        self.state = AvformatModuleState::DemuxOpen;
        self.active_format = ctx.format_name.clone();
        self.options = ctx.options.clone();
        self.reset_ts = false;
        self.last_pcr = VLC_TICK_INVALID;
        Ok(())
    }

    fn close_demux(&mut self) {
        if self.state == AvformatModuleState::DemuxOpen {
            self.reset();
        }
    }
}

impl AvformatMuxBackend for AvformatModule {
    fn open_mux(&mut self, ctx: &AvformatObjectContext) -> VlcResult<()> {
        if self.state != AvformatModuleState::Closed {
            return Err(VlcError::Generic(
                "avformat module is already open".to_string(),
            ));
        }
        let is_dummy = ctx
            .access_protocol
            .as_deref()
            .is_some_and(|proto| proto == "dummy");
        if !is_dummy && ctx.mux_name.is_none() && ctx.target_path.is_none() {
            return Err(VlcError::NotFound(
                "no avformat muxer name or target path provided".to_string(),
            ));
        }
        self.state = AvformatModuleState::MuxOpen;
        self.active_format = ctx.mux_name.clone();
        self.options = ctx.options.clone();
        self.reset_ts = ctx.reset_ts;
        self.last_pcr = VLC_TICK_INVALID;
        Ok(())
    }

    fn close_mux(&mut self) {
        if self.state == AvformatModuleState::MuxOpen {
            self.reset();
        }
    }
}

/// Opens the avformat demuxer module (`avformat_OpenDemux`).
pub fn avformat_open_demux<B: AvformatDemuxBackend>(
    backend: &mut B,
    ctx: &AvformatObjectContext,
) -> VlcResult<()> {
    backend.open_demux(ctx)
}

/// Closes the avformat demuxer module (`avformat_CloseDemux`).
pub fn avformat_close_demux<B: AvformatDemuxBackend>(backend: &mut B) {
    backend.close_demux();
}

/// Opens the avformat muxer module (`avformat_OpenMux`).
pub fn avformat_open_mux<B: AvformatMuxBackend>(
    backend: &mut B,
    ctx: &AvformatObjectContext,
) -> VlcResult<()> {
    backend.open_mux(ctx)
}

/// Closes the avformat muxer module (`avformat_CloseMux`).
pub fn avformat_close_mux<B: AvformatMuxBackend>(backend: &mut B) {
    backend.close_mux();
}

/// C-name entrypoint matching `int avformat_OpenDemux(vlc_object_t *)`.
#[allow(non_snake_case)]
pub fn avformat_OpenDemux<B: AvformatDemuxBackend>(
    backend: &mut B,
    ctx: &AvformatObjectContext,
) -> VlcResult<()> {
    avformat_open_demux(backend, ctx)
}

/// C-name entrypoint matching `void avformat_CloseDemux(vlc_object_t *)`.
#[allow(non_snake_case)]
pub fn avformat_CloseDemux<B: AvformatDemuxBackend>(backend: &mut B) {
    avformat_close_demux(backend);
}

/// C-name entrypoint matching `int avformat_OpenMux(vlc_object_t *)`.
#[allow(non_snake_case)]
pub fn avformat_OpenMux<B: AvformatMuxBackend>(
    backend: &mut B,
    ctx: &AvformatObjectContext,
) -> VlcResult<()> {
    avformat_open_mux(backend, ctx)
}

/// C-name entrypoint matching `void avformat_CloseMux(vlc_object_t *)`.
#[allow(non_snake_case)]
pub fn avformat_CloseMux<B: AvformatMuxBackend>(backend: &mut B) {
    avformat_close_mux(backend);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn option_text_constants_match_upstream() {
        assert_eq!(MUX_TEXT, "Avformat mux");
        assert_eq!(MUX_LONGTEXT, "Force use of a specific avformat muxer.");
        assert_eq!(FORMAT_TEXT, "Format name");
        assert_eq!(FORMAT_LONGTEXT, "Internal libavcodec format name");
        assert_eq!(DEMUX_FORMAT_OPTION.key, "avformat-format");
        assert_eq!(MUX_FORMAT_OPTION.key, "sout-avformat-mux");
    }

    #[test]
    fn libavcodec_callback_filters_and_trims_newlines() {
        let mut sink = BufferedAvLog::new(AvLogLevel::Warning);
        libavcodec_callback(
            Some(&mut sink),
            AvLogLevel::Error.as_raw(),
            format_args!("bad header {}\n", 42),
        );
        LibavcodecCallback(Some(&mut sink), AvLogLevel::Debug.as_raw(), "ignored debug\r\n");
        libavcodec_callback(None, AvLogLevel::Panic.as_raw(), format_args!("no sink"));

        assert_eq!(sink.entries().len(), 1);
        assert_eq!(sink.entries()[0].level, AvLogLevel::Error);
        assert_eq!(sink.entries()[0].message, "bad header 42");
    }

    #[test]
    fn demux_and_mux_lifecycle_transitions() {
        let mut module = AvformatModule::new();
        assert_eq!(module.state(), AvformatModuleState::Closed);

        let mut demux_ctx = AvformatObjectContext::for_demux("avformat-demux", Some("matroska"));
        demux_ctx.parse_options_str("probesize=5000000, analyzeduration=1000000").unwrap();
        avformat_OpenDemux(&mut module, &demux_ctx).unwrap();
        assert_eq!(module.state(), AvformatModuleState::DemuxOpen);
        assert_eq!(module.active_format(), Some("matroska"));
        assert_eq!(module.options().len(), 2);

        // Closing mux while in DemuxOpen is a no-op; closing demux resets to Closed.
        avformat_CloseMux(&mut module);
        assert_eq!(module.state(), AvformatModuleState::DemuxOpen);
        avformat_CloseDemux(&mut module);
        assert_eq!(module.state(), AvformatModuleState::Closed);
        assert!(module.options().is_empty());

        let mut mux_ctx = AvformatObjectContext::for_mux(
            "avformat-mux",
            Some("mp4"),
            Some("output.mp4"),
        );
        mux_ctx.reset_ts = true;
        avformat_OpenMux(&mut module, &mux_ctx).unwrap();
        assert_eq!(module.state(), AvformatModuleState::MuxOpen);
        assert_eq!(module.active_format(), Some("mp4"));
        assert!(module.reset_ts());

        // Re-opening while already open must fail cleanly.
        assert!(avformat_OpenDemux(&mut module, &demux_ctx).is_err());

        avformat_CloseMux(&mut module);
        assert_eq!(module.state(), AvformatModuleState::Closed);
    }

    #[test]
    fn mux_requires_muxer_or_path_unless_dummy() {
        let mut module = AvformatModule::new();
        let empty_ctx = AvformatObjectContext::for_mux("mux", None::<&str>, None::<&str>);
        assert!(matches!(
            avformat_open_mux(&mut module, &empty_ctx),
            Err(VlcError::NotFound(_))
        ));

        let mut dummy_ctx = empty_ctx;
        dummy_ctx.access_protocol = Some("dummy".to_string());
        assert!(avformat_open_mux(&mut module, &dummy_ctx).is_ok());
        avformat_close_mux(&mut module);
        assert_eq!(module.state(), AvformatModuleState::Closed);
    }
}
