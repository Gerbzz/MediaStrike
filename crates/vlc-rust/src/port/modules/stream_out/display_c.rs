//! Pure-Rust port of `videolan/vlc` `modules/stream_out/display.c`.
//!
//! Upstream provenance:
//! - Source: `modules/stream_out/display.c` (Copyright (C) 2001-2011 VLC authors and VideoLAN,
//!   author Laurent Aimar).
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later), compatible with
//!   GPL-2.0-or-later as distributed in `videolan/vlc`.
//!
//! This module implements the `"display"` stream output (`sout output`, capability priority `50`),
//! which instantiates elementary-stream clocks and local input decoders to render audio, video,
//! and SPU elementary streams directly with an optional display delay.

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Module short name (`N_("Display")`).
pub const MODULE_SHORTNAME: &str = "Display";
/// Module description (`N_("Display stream output")`).
pub const MODULE_DESCRIPTION: &str = "Display stream output";
/// Module capability (`"sout output"`).
pub const MODULE_CAPABILITY: &str = "sout output";
/// Module capability score (`50`).
pub const MODULE_PRIORITY: i32 = 50;
/// Module shortcut (`"display"`).
pub const MODULE_SHORTCUT: &str = "display";

/// Option prefix (`SOUT_CFG_PREFIX`).
pub const SOUT_CFG_PREFIX: &str = "sout-display-";

/// Option names (`ppsz_sout_options`).
pub const SOUT_OPTIONS: [&str; 3] = ["audio", "video", "delay"];

/// Option label for enabling audio (`AUDIO_TEXT`).
pub const AUDIO_TEXT: &str = "Enable audio";
/// Option help text for enabling audio (`AUDIO_LONGTEXT`).
pub const AUDIO_LONGTEXT: &str = "Enable/disable audio rendering.";

/// Option label for enabling video (`VIDEO_TEXT`).
pub const VIDEO_TEXT: &str = "Enable video";
/// Option help text for enabling video (`VIDEO_LONGTEXT`).
pub const VIDEO_LONGTEXT: &str = "Enable/disable video rendering.";

/// Option label for display delay (`DELAY_TEXT`).
pub const DELAY_TEXT: &str = "Delay (ms)";
/// Option help text for display delay (`DELAY_LONGTEXT`).
pub const DELAY_LONGTEXT: &str = "Introduces a delay in the display of the stream.";

/// Default value for `sout-display-audio`.
pub const DEFAULT_AUDIO: bool = true;
/// Default value for `sout-display-video`.
pub const DEFAULT_VIDEO: bool = true;
/// Default value for `sout-display-delay` in milliseconds.
pub const DEFAULT_DELAY_MS: i64 = 100;

/// Control query code matching `SOUT_STREAM_ID_SPU_HIGHLIGHT`.
pub const SOUT_STREAM_ID_SPU_HIGHLIGHT: i32 = 0;
/// Control query code matching `SOUT_STREAM_IS_SYNCHRONOUS`.
pub const SOUT_STREAM_IS_SYNCHRONOUS: i32 = 1;

/// Opaque identifier for a registered elementary stream (`sout_stream_id_sys_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct StreamId(pub u64);

/// Elementary stream format descriptor (`es_format_t` subset needed by `display.c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub meta: VlcMeta,
}

impl EsFormat {
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            meta: VlcMeta::new(),
        }
    }
}

/// Subpicture highlight payload (`vlc_spu_highlight_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SpuHighlight {
    pub x_start: i32,
    pub x_end: i32,
    pub y_start: i32,
    pub y_end: i32,
    pub palette: [u8; 4],
    pub sx: [u8; 4],
}

/// Configuration for the `"display"` stream output (`sout_stream_sys_t` options).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayConfig {
    pub audio: bool,
    pub video: bool,
    pub delay: VlcTick,
}

impl Default for DisplayConfig {
    fn default() -> Self {
        Self {
            audio: DEFAULT_AUDIO,
            video: DEFAULT_VIDEO,
            delay: vlc_tick_from_ms(DEFAULT_DELAY_MS),
        }
    }
}

impl DisplayConfig {
    /// Parses configuration values using `"sout-display-*"` keys or unprefixed `"*"` option names
    /// (mirroring `config_ChainParse` + `var_GetBool`/`var_GetInteger`).
    pub fn from_options(options: &HashMap<String, VlcValue>) -> VlcResult<Self> {
        let mut cfg = Self::default();

        if let Some(val) = lookup_option(options, "audio") {
            cfg.audio = parse_bool_value("audio", val)?;
        }
        if let Some(val) = lookup_option(options, "video") {
            cfg.video = parse_bool_value("video", val)?;
        }
        if let Some(val) = lookup_option(options, "delay") {
            let delay_ms = parse_int_value("delay", val)?;
            cfg.delay = vlc_tick_from_ms(delay_ms);
        }

        Ok(cfg)
    }

    /// Parses key/value string pairs such as `"audio=false"`, `"video=1"`, `"delay=250"`.
    pub fn from_chain_pairs<'a, I>(pairs: I) -> VlcResult<Self>
    where
        I: IntoIterator<Item = (&'a str, &'a str)>,
    {
        let mut map = HashMap::new();
        for (k, v) in pairs {
            let key = k.trim();
            if !SOUT_OPTIONS.contains(&key)
                && !key
                    .strip_prefix(SOUT_CFG_PREFIX)
                    .is_some_and(|rest| SOUT_OPTIONS.contains(&rest))
            {
                return Err(VlcError::NoVar);
            }
            map.insert(key.to_string(), VlcValue::String(v.trim().to_string()));
        }
        Self::from_options(&map)
    }
}

fn lookup_option<'a>(options: &'a HashMap<String, VlcValue>, name: &str) -> Option<&'a VlcValue> {
    let prefixed = format!("{SOUT_CFG_PREFIX}{name}");
    options.get(&prefixed).or_else(|| options.get(name))
}

fn parse_bool_value(name: &str, val: &VlcValue) -> VlcResult<bool> {
    match val {
        VlcValue::Bool(b) => Ok(*b),
        VlcValue::Int(i) => Ok(*i != 0),
        VlcValue::String(s) => match s.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => Ok(true),
            "0" | "false" | "no" | "off" => Ok(false),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid boolean for `{SOUT_CFG_PREFIX}{name}`: {s}"
            ))),
        },
        _ => Err(VlcError::BadVar),
    }
}

fn parse_int_value(name: &str, val: &VlcValue) -> VlcResult<i64> {
    match val {
        VlcValue::Int(i) => Ok(*i),
        VlcValue::Bool(b) => Ok(i64::from(*b)),
        VlcValue::String(s) => s.trim().parse::<i64>().map_err(|_| {
            VlcError::InvalidArg(format!(
                "invalid integer for `{SOUT_CFG_PREFIX}{name}`: {s}"
            ))
        }),
        _ => Err(VlcError::BadVar),
    }
}

/// Control request sent to `DisplaySoutStream::control` (`Control` in `display.c`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoutStreamControl<'a> {
    IdSpuHighlight {
        id: StreamId,
        highlight: &'a SpuHighlight,
    },
    IsSynchronous,
    Custom(i32),
}

/// Control response produced by `DisplaySoutStream::control`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoutControlResult {
    Ack,
    Synchronous(bool),
}

/// Trait abstracting `input_resource_t`, `vlc_sout_clock_bus`, `vlc_clock_t`, and
/// `vlc_input_decoder_t` operations required by `display.c`.
pub trait DisplayBackend {
    type Resource;
    type ClockBus;
    type Clock;
    type Decoder;

    fn create_resource(&mut self) -> VlcResult<Self::Resource>;
    fn release_resource(&mut self, resource: Self::Resource);

    fn create_main_clock(&mut self) -> VlcResult<Self::ClockBus>;
    fn delete_main_clock(&mut self, bus: Self::ClockBus);
    fn set_first_pcr(&mut self, bus: &mut Self::ClockBus, pcr: VlcTick);

    fn create_clock(&mut self, bus: &mut Self::ClockBus, fmt: &EsFormat) -> VlcResult<Self::Clock>;
    fn delete_clock(&mut self, clock: Self::Clock);

    fn create_decoder(
        &mut self,
        fmt: &EsFormat,
        es_id: Option<&str>,
        clock: &Self::Clock,
        resource: &mut Self::Resource,
    ) -> VlcResult<Self::Decoder>;
    fn change_delay(&mut self, dec: &mut Self::Decoder, delay: VlcTick);
    fn decode(&mut self, dec: &mut Self::Decoder, frame: VlcFrame, data_cb: bool);
    fn flush_decoder(&mut self, dec: &mut Self::Decoder);
    fn delete_decoder(&mut self, dec: Self::Decoder);
    fn set_spu_highlight(
        &mut self,
        dec: &mut Self::Decoder,
        spu_hl: &SpuHighlight,
    ) -> VlcResult<()>;
}

/// Diagnostic log severity matching `msg_Err` / `msg_Warn`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Error,
}

/// Recorded log message from `DisplaySoutStream`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    pub level: LogLevel,
    pub message: String,
}

struct StreamEntry<C, D> {
    clock: C,
    dec: D,
}

/// Internal state mirroring `sout_stream_sys_t`.
#[derive(Debug)]
struct SoutStreamSys<R, B> {
    audio: bool,
    video: bool,
    delay: VlcTick,
    resource: Option<R>,
    main_clock: Option<B>,
    first_pcr_signaled: bool,
    error: bool,
}

/// Pure-Rust `"display"` stream output instance (`sout_stream_t` + `sout_stream_sys_t`).
pub struct DisplaySoutStream<B: DisplayBackend> {
    backend: B,
    sys: SoutStreamSys<B::Resource, B::ClockBus>,
    next_id: u64,
    streams: HashMap<StreamId, StreamEntry<B::Clock, B::Decoder>>,
    logs: Vec<LogEntry>,
}

impl<B: DisplayBackend + fmt::Debug> fmt::Debug for DisplaySoutStream<B>
where
    B::Resource: fmt::Debug,
    B::ClockBus: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DisplaySoutStream")
            .field("backend", &self.backend)
            .field("audio", &self.sys.audio)
            .field("video", &self.sys.video)
            .field("delay", &self.sys.delay)
            .field("first_pcr_signaled", &self.sys.first_pcr_signaled)
            .field("error", &self.sys.error)
            .field("active_streams", &self.streams.len())
            .finish()
    }
}

impl<B: DisplayBackend> DisplaySoutStream<B> {
    /// Opens a `"display"` stream output module (`Open` in `display.c`).
    pub fn open(mut backend: B, config: DisplayConfig) -> VlcResult<Self> {
        let resource = backend.create_resource()?;
        let main_clock = match backend.create_main_clock() {
            Ok(bus) => bus,
            Err(err) => {
                backend.release_resource(resource);
                return Err(err);
            }
        };

        Ok(Self {
            backend,
            sys: SoutStreamSys {
                audio: config.audio,
                video: config.video,
                delay: config.delay,
                resource: Some(resource),
                main_clock: Some(main_clock),
                first_pcr_signaled: false,
                error: false,
            },
            next_id: 1,
            streams: HashMap::new(),
            logs: Vec::new(),
        })
    }

    /// Opens a `"display"` stream output module from option values (`config_ChainParse`).
    pub fn open_with_options(
        backend: B,
        options: &HashMap<String, VlcValue>,
    ) -> VlcResult<Self> {
        let config = DisplayConfig::from_options(options)?;
        Self::open(backend, config)
    }

    /// Adds an elementary stream to the display output (`Add` in `display.c`).
    ///
    /// Returns `Ok(None)` when the stream category is disabled (`!audio` for audio or `!video`
    /// for video), matching upstream returning `NULL` without logging an error.
    pub fn add(&mut self, fmt: &EsFormat, es_id: Option<&str>) -> VlcResult<Option<StreamId>> {
        if (fmt.cat == EsCategory::Audio && !self.sys.audio)
            || (fmt.cat == EsCategory::Video && !self.sys.video)
        {
            return Ok(None);
        }

        let main_clock = self.sys.main_clock.as_mut().ok_or(VlcError::NoObj)?;
        let resource = self.sys.resource.as_mut().ok_or(VlcError::NoObj)?;

        let clock = self.backend.create_clock(main_clock, fmt)?;
        let mut dec = match self.backend.create_decoder(fmt, es_id, &clock, resource) {
            Ok(dec) => dec,
            Err(err) => {
                self.logs.push(LogEntry {
                    level: LogLevel::Error,
                    message: format!("cannot create decoder for fcc=`{}`", fmt.codec),
                });
                self.backend.delete_clock(clock);
                return Err(err);
            }
        };

        if self.sys.delay != VLC_TICK_INVALID {
            self.backend.change_delay(&mut dec, self.sys.delay);
        }

        let id = StreamId(self.next_id);
        self.next_id += 1;
        self.streams.insert(id, StreamEntry { clock, dec });
        Ok(Some(id))
    }

    /// Removes and tears down an elementary stream (`Del` in `display.c`).
    pub fn del(&mut self, id: StreamId) -> VlcResult<()> {
        let mut entry = self.streams.remove(&id).ok_or(VlcError::NotFound(format!(
            "unknown stream id {}",
            id.0
        )))?;
        self.backend.flush_decoder(&mut entry.dec);
        self.backend.delete_decoder(entry.dec);
        self.backend.delete_clock(entry.clock);
        Ok(())
    }

    /// Sends a chain of frames to the decoder for `id` (`Send` in `display.c`).
    ///
    /// Frames sent before `set_pcr` has been signaled are dropped, an error is logged once, and
    /// `Err(VlcError::Generic(_))` (`VLC_EGENERIC`) is returned.
    pub fn send<I>(&mut self, id: Option<StreamId>, frames: I) -> VlcResult<()>
    where
        I: IntoIterator<Item = VlcFrame>,
    {
        if !self.sys.first_pcr_signaled {
            if !self.sys.error {
                self.logs.push(LogEntry {
                    level: LogLevel::Error,
                    message: "Missing first pcr event. Forced to drop early frames.".to_string(),
                });
                self.sys.error = true;
            }
            drop(frames.into_iter());
            return Err(VlcError::Generic(
                "missing first pcr event; dropped early frames".to_string(),
            ));
        }

        let dec = match id {
            Some(stream_id) => Some(
                &mut self
                    .streams
                    .get_mut(&stream_id)
                    .ok_or_else(|| VlcError::NotFound(format!("unknown stream id {}", stream_id.0)))?
                    .dec,
            ),
            None => None,
        };

        if let Some(dec) = dec {
            for frame in frames {
                if !frame.data.is_empty() {
                    self.backend.decode(dec, frame, false);
                }
            }
        } else {
            for _frame in frames {}
        }

        Ok(())
    }

    /// Dispatches a control query (`Control` in `display.c`).
    pub fn control(&mut self, query: SoutStreamControl<'_>) -> VlcResult<SoutControlResult> {
        match query {
            SoutStreamControl::IdSpuHighlight { id, highlight } => {
                let entry = self
                    .streams
                    .get_mut(&id)
                    .ok_or_else(|| VlcError::NotFound(format!("unknown stream id {}", id.0)))?;
                self.backend.set_spu_highlight(&mut entry.dec, highlight)?;
                Ok(SoutControlResult::Ack)
            }
            SoutStreamControl::IsSynchronous => Ok(SoutControlResult::Synchronous(true)),
            SoutStreamControl::Custom(code) => Err(VlcError::Generic(format!(
                "unsupported sout control query: {code}"
            ))),
        }
    }

    /// Signals the stream PCR (`SetPCR` in `display.c`).
    ///
    /// Only the first PCR call forwards to the main clock and unlocks frame delivery; subsequent
    /// calls are ignored.
    pub fn set_pcr(&mut self, pcr: VlcTick) {
        if self.sys.first_pcr_signaled {
            return;
        }
        if let Some(bus) = self.sys.main_clock.as_mut() {
            self.backend.set_first_pcr(bus, pcr);
            self.sys.first_pcr_signaled = true;
        }
    }

    /// Closes the stream output and releases resources and clocks (`Close` in `display.c`).
    pub fn close(mut self) -> B {
        let ids: Vec<StreamId> = self.streams.keys().copied().collect();
        for id in ids {
            if let Some(mut entry) = self.streams.remove(&id) {
                self.backend.flush_decoder(&mut entry.dec);
                self.backend.delete_decoder(entry.dec);
                self.backend.delete_clock(entry.clock);
            }
        }
        if let Some(resource) = self.sys.resource.take() {
            self.backend.release_resource(resource);
        }
        if let Some(main_clock) = self.sys.main_clock.take() {
            self.backend.delete_main_clock(main_clock);
        }
        self.backend
    }

    /// Returns whether `audio` output is enabled.
    pub fn audio_enabled(&self) -> bool {
        self.sys.audio
    }

    /// Returns whether `video` output is enabled.
    pub fn video_enabled(&self) -> bool {
        self.sys.video
    }

    /// Returns the configured display delay in `VlcTick`.
    pub fn delay(&self) -> VlcTick {
        self.sys.delay
    }

    /// Returns whether the first PCR has been signaled.
    pub fn first_pcr_signaled(&self) -> bool {
        self.sys.first_pcr_signaled
    }

    /// Returns whether the missing-PCR error state has been latched.
    pub fn has_error(&self) -> bool {
        self.sys.error
    }

    /// Returns the number of currently active elementary streams.
    pub fn active_stream_count(&self) -> usize {
        self.streams.len()
    }

    /// Returns recorded diagnostic log entries.
    pub fn logs(&self) -> &[LogEntry] {
        &self.logs
    }

    /// Provides shared access to the underlying backend.
    pub fn backend(&self) -> &B {
        &self.backend
    }
}

/// Deterministic in-memory [`DisplayBackend`] implementation for standalone execution and testing.
#[derive(Debug, Default)]
pub struct RecordingDisplayBackend {
    pub next_clock_id: u64,
    pub next_decoder_id: u64,
    pub fail_codecs: Vec<VlcFourcc>,
    pub resource_created: usize,
    pub resource_released: usize,
    pub main_clock_created: usize,
    pub main_clock_deleted: usize,
    pub first_pcr_events: Vec<VlcTick>,
    pub clocks_created: Vec<(u64, EsFormat)>,
    pub clocks_deleted: Vec<u64>,
    pub decoders_created: Vec<RecordedDecoderInit>,
    pub decoded_frames: Vec<(u64, VlcFrame, bool)>,
    pub flushed_decoders: Vec<u64>,
    pub deleted_decoders: Vec<u64>,
    pub delay_changes: Vec<(u64, VlcTick)>,
    pub spu_highlights: Vec<(u64, SpuHighlight)>,
}

/// Initialization record captured by [`RecordingDisplayBackend`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedDecoderInit {
    pub decoder_id: u64,
    pub clock_id: u64,
    pub fmt: EsFormat,
    pub es_id: Option<String>,
}

#[derive(Debug)]
pub struct RecordingResource;

#[derive(Debug)]
pub struct RecordingClockBus;

#[derive(Debug)]
pub struct RecordingClock {
    pub id: u64,
}

#[derive(Debug)]
pub struct RecordingDecoder {
    pub id: u64,
}

impl DisplayBackend for RecordingDisplayBackend {
    type Resource = RecordingResource;
    type ClockBus = RecordingClockBus;
    type Clock = RecordingClock;
    type Decoder = RecordingDecoder;

    fn create_resource(&mut self) -> VlcResult<Self::Resource> {
        self.resource_created += 1;
        Ok(RecordingResource)
    }

    fn release_resource(&mut self, _resource: Self::Resource) {
        self.resource_released += 1;
    }

    fn create_main_clock(&mut self) -> VlcResult<Self::ClockBus> {
        self.main_clock_created += 1;
        Ok(RecordingClockBus)
    }

    fn delete_main_clock(&mut self, _bus: Self::ClockBus) {
        self.main_clock_deleted += 1;
    }

    fn set_first_pcr(&mut self, _bus: &mut Self::ClockBus, pcr: VlcTick) {
        self.first_pcr_events.push(pcr);
    }

    fn create_clock(&mut self, _bus: &mut Self::ClockBus, fmt: &EsFormat) -> VlcResult<Self::Clock> {
        self.next_clock_id += 1;
        let id = self.next_clock_id;
        self.clocks_created.push((id, fmt.clone()));
        Ok(RecordingClock { id })
    }

    fn delete_clock(&mut self, clock: Self::Clock) {
        self.clocks_deleted.push(clock.id);
    }

    fn create_decoder(
        &mut self,
        fmt: &EsFormat,
        es_id: Option<&str>,
        clock: &Self::Clock,
        _resource: &mut Self::Resource,
    ) -> VlcResult<Self::Decoder> {
        if self.fail_codecs.contains(&fmt.codec) {
            return Err(VlcError::Unsupported(format!(
                "decoder creation disabled for {}",
                fmt.codec
            )));
        }
        self.next_decoder_id += 1;
        let id = self.next_decoder_id;
        self.decoders_created.push(RecordedDecoderInit {
            decoder_id: id,
            clock_id: clock.id,
            fmt: fmt.clone(),
            es_id: es_id.map(str::to_string),
        });
        Ok(RecordingDecoder { id })
    }

    fn change_delay(&mut self, dec: &mut Self::Decoder, delay: VlcTick) {
        self.delay_changes.push((dec.id, delay));
    }

    fn decode(&mut self, dec: &mut Self::Decoder, frame: VlcFrame, data_cb: bool) {
        self.decoded_frames.push((dec.id, frame, data_cb));
    }

    fn flush_decoder(&mut self, dec: &mut Self::Decoder) {
        self.flushed_decoders.push(dec.id);
    }

    fn delete_decoder(&mut self, dec: Self::Decoder) {
        self.deleted_decoders.push(dec.id);
    }

    fn set_spu_highlight(
        &mut self,
        dec: &mut Self::Decoder,
        spu_hl: &SpuHighlight,
    ) -> VlcResult<()> {
        self.spu_highlights.push((dec.id, *spu_hl));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_defaults_and_prefixed_parsing() {
        let def = DisplayConfig::default();
        assert!(def.audio);
        assert!(def.video);
        assert_eq!(def.delay, vlc_tick_from_ms(100));

        let mut opts = HashMap::new();
        opts.insert("sout-display-audio".to_string(), VlcValue::Bool(false));
        opts.insert("video".to_string(), VlcValue::Bool(true));
        opts.insert("sout-display-delay".to_string(), VlcValue::Int(250));
        let parsed = DisplayConfig::from_options(&opts).expect("valid options");
        assert!(!parsed.audio);
        assert!(parsed.video);
        assert_eq!(parsed.delay, vlc_tick_from_ms(250));

        let chain = DisplayConfig::from_chain_pairs([("audio", "0"), ("delay", "0")])
            .expect("chain options");
        assert!(!chain.audio);
        assert!(chain.video);
        assert_eq!(chain.delay, VLC_TICK_INVALID);
    }

    #[test]
    fn add_filters_disabled_categories_and_cleans_up_on_decoder_failure() {
        let bad_fcc = VlcFourcc::from_bytes(*b"BAD!");
        let mut backend = RecordingDisplayBackend::default();
        backend.fail_codecs.push(bad_fcc);

        let cfg = DisplayConfig {
            audio: false,
            video: true,
            delay: vlc_tick_from_ms(150),
        };
        let mut sout = DisplaySoutStream::open(backend, cfg).expect("open");

        let audio_fmt = EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"));
        assert_eq!(sout.add(&audio_fmt, Some("a1")).expect("filtered"), None);
        assert_eq!(sout.active_stream_count(), 0);

        let bad_video_fmt = EsFormat::new(EsCategory::Video, bad_fcc);
        assert!(sout.add(&bad_video_fmt, Some("v1")).is_err());
        assert_eq!(sout.backend().clocks_created.len(), 1);
        assert_eq!(sout.backend().clocks_deleted, vec![1]);
        assert!(sout
            .logs()
            .iter()
            .any(|l| l.message == "cannot create decoder for fcc=`BAD!`"));

        let spu_fmt = EsFormat::new(EsCategory::Spu, VlcFourcc::from_bytes(*b"spu "));
        let spu_id = sout
            .add(&spu_fmt, Some("s1"))
            .expect("spu add")
            .expect("spu enabled");
        assert_eq!(sout.backend().delay_changes, vec![(1, vlc_tick_from_ms(150))]);

        sout.del(spu_id).expect("del");
        assert_eq!(sout.backend().flushed_decoders, vec![1]);
        assert_eq!(sout.backend().deleted_decoders, vec![1]);
        assert_eq!(sout.backend().clocks_deleted, vec![1, 2]);

        let backend = sout.close();
        assert_eq!(backend.resource_created, 1);
        assert_eq!(backend.resource_released, 1);
        assert_eq!(backend.main_clock_created, 1);
        assert_eq!(backend.main_clock_deleted, 1);
    }

    #[test]
    fn pcr_gating_drops_early_frames_once_and_ignores_subsequent_pcrs() {
        let mut sout = DisplaySoutStream::open(
            RecordingDisplayBackend::default(),
            DisplayConfig {
                audio: true,
                video: true,
                delay: VLC_TICK_INVALID,
            },
        )
        .expect("open");

        let video_fmt = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        let vid = sout
            .add(&video_fmt, Some("v0"))
            .expect("add")
            .expect("id");
        // Zero delay == VLC_TICK_INVALID: change_delay must not be invoked.
        assert!(sout.backend().delay_changes.is_empty());

        // Sending before SetPCR drops frames, logs once, and returns Generic error.
        let err1 = sout
            .send(Some(vid), vec![VlcFrame::new(vec![1, 2, 3])])
            .unwrap_err();
        assert!(matches!(err1, VlcError::Generic(_)));
        assert!(sout.has_error());
        assert_eq!(sout.logs().len(), 1);

        // Second pre-PCR send does not duplicate the error log.
        let err2 = sout
            .send(Some(vid), vec![VlcFrame::new(vec![4, 5])])
            .unwrap_err();
        assert!(matches!(err2, VlcError::Generic(_)));
        assert_eq!(sout.logs().len(), 1);
        assert!(sout.backend().decoded_frames.is_empty());

        // Signal first PCR, then signal a second PCR which must be ignored.
        sout.set_pcr(VLC_TICK_0 + 500);
        sout.set_pcr(VLC_TICK_0 + 1_500);
        assert!(sout.first_pcr_signaled());
        assert_eq!(sout.backend().first_pcr_events, vec![VLC_TICK_0 + 500]);

        // Empty frames are skipped; non-empty frames are decoded with data_cb = false.
        sout.send(
            Some(vid),
            vec![VlcFrame::new(Vec::new()), VlcFrame::new(vec![0xAA, 0xBB])],
        )
        .expect("send after pcr");
        sout.send(None, vec![VlcFrame::new(vec![0xCC])])
            .expect("send with null id");

        assert_eq!(sout.backend().decoded_frames.len(), 1);
        assert_eq!(sout.backend().decoded_frames[0].1.data, vec![0xAA, 0xBB]);
        assert!(!sout.backend().decoded_frames[0].2);
    }

    #[test]
    fn control_handles_synchronous_spu_highlight_and_unknown_queries() {
        let mut sout =
            DisplaySoutStream::open(RecordingDisplayBackend::default(), DisplayConfig::default())
                .expect("open");

        assert_eq!(
            sout.control(SoutStreamControl::IsSynchronous)
                .expect("sync query"),
            SoutControlResult::Synchronous(true)
        );
        assert!(matches!(
            sout.control(SoutStreamControl::Custom(999)),
            Err(VlcError::Generic(_))
        ));

        let spu_fmt = EsFormat::new(EsCategory::Spu, VlcFourcc::from_bytes(*b"spu "));
        let spu_id = sout.add(&spu_fmt, None).expect("add").expect("spu id");
        let hl = SpuHighlight {
            x_start: 10,
            x_end: 200,
            y_start: 20,
            y_end: 80,
            palette: [1, 2, 3, 4],
            sx: [15, 15, 15, 0],
        };
        assert_eq!(
            sout.control(SoutStreamControl::IdSpuHighlight {
                id: spu_id,
                highlight: &hl,
            })
            .expect("highlight"),
            SoutControlResult::Ack
        );
        assert_eq!(sout.backend().spu_highlights, vec![(1, hl)]);
    }
}
