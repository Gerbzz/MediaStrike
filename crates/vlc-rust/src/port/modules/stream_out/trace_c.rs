//! Pure-Rust port of `videolan/vlc` `modules/stream_out/trace.c`.
//!
//! Upstream provenance:
//! - Source file: `modules/stream_out/trace.c` ("Trace frame timestamps and PCRs")
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use crate::prelude::*;

/// Configuration option prefix (`SOUT_CFG_PREFIX`).
pub const SOUT_CFG_PREFIX: &str = "sout-trace-";

/// Configuration option suffix for the trace output name (`sout-trace-name`).
pub const SOUT_CFG_NAME_KEY: &str = "sout-trace-name";

/// Supported stream output chain options (`sout_options`).
pub const SOUT_OPTIONS: &[&str] = &["name"];

/// Trace direction tag for incoming frames passed to `Send`.
pub const TRACE_DIR_IN: &str = "IN";

/// Trace label for PCR events passed to `SetPCR`.
pub const TRACE_LABEL_PCR: &str = "PCR";

/// Trace event name for stream flushes passed to `Flush`.
pub const TRACE_EVENT_FLUSH: &str = "FLUSH";

/// Numeric query identifier matching VLC's `SOUT_STREAM_ID_SPU_HIGHLIGHT` control.
pub const SOUT_STREAM_ID_SPU_HIGHLIGHT: i32 = 2;

/// Module shortname metadata (`set_shortname`).
pub const MODULE_SHORTNAME: &str = "Trace";

/// Module description metadata (`set_description`).
pub const MODULE_DESCRIPTION: &str = "Trace frame timestamps and PCR events";

/// Module capability metadata (`set_capability`).
pub const MODULE_CAPABILITY: &str = "sout filter";

/// Module capability priority (`set_capability(..., 0)`).
pub const MODULE_PRIORITY: i32 = 0;

/// Module shortcut (`add_shortcut`).
pub const MODULE_SHORTCUT: &str = "trace";

/// Module help text (`HELP_TEXT`).
pub const HELP_TEXT: &str = concat!(
    "This filter module traces all frames and timestamps passing through ",
    "it using the VLC tracer.",
    "Here's a stream output chain example:\n",
    "  #autodel:trace:transcode{...}:trace:file{...}\n ",
    "The name of the traced output defaults to the next module's name. A ",
    "custom name can be passed for complex `duplicate` chains or VLM ",
    "scenario where mutliple stages of the chain are traced:\n",
    "  #duplicate{dst=trace{name=dup1}:dummy,dst=trace{name=dup2}:dummy}",
);

/// Module option short text (`NAME_TEXT`).
pub const NAME_TEXT: &str = "Name of the traced output";

/// Module option long text (`NAME_LONGTEXT`).
pub const NAME_LONGTEXT: &str =
    "Give meaning and context to the traced output. Defaults to the next stream name";

/// Minimal elementary stream format descriptor passed to `sout_stream_operations::add` (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
}

impl TraceEsFormat {
    /// Creates a new stream format descriptor.
    pub const fn new(category: EsCategory, codec: VlcFourcc, id: i32) -> Self {
        Self {
            category,
            codec,
            id,
        }
    }
}

/// Per-ES handle allocated by the trace stream (`sout_stream_id_sys_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoutStreamIdSys<Id> {
    pub es_id: String,
    pub next_id: Id,
}

/// Parsed configuration for the `trace` stream output filter.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TraceConfig {
    /// Optional non-empty `sout-trace-name` override.
    pub name: Option<String>,
}

impl TraceConfig {
    /// Creates a configuration from an optional name, treating an empty string as `None`
    /// (`var_GetNonEmptyString` semantics).
    pub fn new(name: Option<&str>) -> Self {
        Self {
            name: name.filter(|s| !s.is_empty()).map(str::to_owned),
        }
    }

    /// Parses `sout_options` (`"name"`) from a stream output config chain (`config_ChainParse`).
    ///
    /// Accepts either unprefixed `"name"` (from `#trace{name=...}`) or prefixed
    /// `"sout-trace-name"`. Empty values are ignored per `var_GetNonEmptyString`.
    pub fn from_chain<I, K, V>(pairs: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: AsRef<str>,
        V: AsRef<str>,
    {
        let mut resolved: Option<String> = None;
        for (key, val) in pairs {
            let k = key.as_ref();
            if k == "name" || k == SOUT_CFG_NAME_KEY {
                let v = val.as_ref();
                resolved = if v.is_empty() {
                    None
                } else {
                    Some(v.to_owned())
                };
            }
        }
        Self { name: resolved }
    }
}

/// Control request targeting [`TraceStream::control`].
#[derive(Debug, Clone, PartialEq)]
pub enum SoutStreamControl<'a, Id> {
    /// `SOUT_STREAM_ID_SPU_HIGHLIGHT`: carries the trace stream ID and highlight payload.
    SpuHighlight {
        id: &'a SoutStreamIdSys<Id>,
        highlight: VlcValue,
    },
    /// Any other `sout_stream_t` control query forwarded transparently (`sout_StreamControlVa`).
    Other { query: i32, args: Vec<VlcValue> },
}

/// Control request forwarded to the downstream `p_next` stream module.
#[derive(Debug, Clone, PartialEq)]
pub enum SoutNextControl<'a, Id> {
    /// `SOUT_STREAM_ID_SPU_HIGHLIGHT` unwrapped to `sys_id->next_id`.
    SpuHighlight {
        next_id: &'a Id,
        highlight: VlcValue,
    },
    /// Unmodified control query forwarded to `p_next`.
    Other { query: i32, args: Vec<VlcValue> },
}

/// Tracer sink mirroring `struct vlc_tracer` callbacks used by `modules/stream_out/trace.c`.
pub trait VlcTracer {
    /// Traces an elementary stream frame with both PTS and DTS (`vlc_tracer_TraceStreamDTS`).
    fn trace_stream_dts(
        &mut self,
        stream_name: &str,
        es_id: &str,
        direction: &str,
        pts: VlcTick,
        dts: VlcTick,
    );

    /// Traces an elementary stream frame with PTS only (`vlc_tracer_TraceStreamPTS`).
    fn trace_stream_pts(
        &mut self,
        stream_name: &str,
        es_id: &str,
        direction: &str,
        pts: VlcTick,
    );

    /// Traces a Program Clock Reference timestamp (`vlc_tracer_TracePCR`).
    fn trace_pcr(&mut self, stream_name: &str, label: &str, pcr: VlcTick);

    /// Traces a generic stream event such as `"FLUSH"` (`vlc_tracer_TraceEvent`).
    fn trace_event(&mut self, stream_name: &str, es_id: &str, event: &str);
}

/// Structured trace record emitted by [`RecordingTracer`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TraceRecord {
    StreamDts {
        stream_name: String,
        es_id: String,
        direction: String,
        pts: VlcTick,
        dts: VlcTick,
    },
    StreamPts {
        stream_name: String,
        es_id: String,
        direction: String,
        pts: VlcTick,
    },
    Pcr {
        stream_name: String,
        label: String,
        pcr: VlcTick,
    },
    Event {
        stream_name: String,
        es_id: String,
        event: String,
    },
}

/// Deterministic in-memory [`VlcTracer`] implementation useful for inspection and tests.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecordingTracer {
    pub records: Vec<TraceRecord>,
}

impl RecordingTracer {
    /// Creates an empty recording tracer.
    pub fn new() -> Self {
        Self::default()
    }
}

impl VlcTracer for RecordingTracer {
    fn trace_stream_dts(
        &mut self,
        stream_name: &str,
        es_id: &str,
        direction: &str,
        pts: VlcTick,
        dts: VlcTick,
    ) {
        self.records.push(TraceRecord::StreamDts {
            stream_name: stream_name.to_owned(),
            es_id: es_id.to_owned(),
            direction: direction.to_owned(),
            pts,
            dts,
        });
    }

    fn trace_stream_pts(
        &mut self,
        stream_name: &str,
        es_id: &str,
        direction: &str,
        pts: VlcTick,
    ) {
        self.records.push(TraceRecord::StreamPts {
            stream_name: stream_name.to_owned(),
            es_id: es_id.to_owned(),
            direction: direction.to_owned(),
            pts,
        });
    }

    fn trace_pcr(&mut self, stream_name: &str, label: &str, pcr: VlcTick) {
        self.records.push(TraceRecord::Pcr {
            stream_name: stream_name.to_owned(),
            label: label.to_owned(),
            pcr,
        });
    }

    fn trace_event(&mut self, stream_name: &str, es_id: &str, event: &str) {
        self.records.push(TraceRecord::Event {
            stream_name: stream_name.to_owned(),
            es_id: es_id.to_owned(),
            event: event.to_owned(),
        });
    }
}

/// Downstream stream output module interface (`stream->p_next` / `sout_Stream*`).
pub trait SoutStreamNext {
    /// Opaque stream ID type returned by the downstream module (`next_id`).
    type Id;

    /// Downstream module name (`stream->p_next->psz_name`).
    fn module_name(&self) -> &str;

    /// Adds an elementary stream (`sout_StreamIdAdd`).
    fn add(&mut self, fmt: &TraceEsFormat, es_id: &str) -> VlcResult<Self::Id>;

    /// Removes an elementary stream (`sout_StreamIdDel`).
    fn del(&mut self, id: Self::Id);

    /// Sends a frame downstream (`sout_StreamIdSend`).
    fn send(&mut self, id: &Self::Id, frame: VlcFrame) -> VlcResult<()>;

    /// Propagates PCR downstream (`sout_StreamSetPCR`).
    fn set_pcr(&mut self, pcr: VlcTick);

    /// Dispatches a control query downstream (`sout_StreamControl` / `sout_StreamControlVa`).
    fn control(&mut self, query: SoutNextControl<'_, Self::Id>) -> VlcResult<()>;

    /// Flushes a stream downstream (`sout_StreamFlush`).
    fn flush(&mut self, id: &Self::Id);
}

/// Stream output trace filter (`sout_stream_t` with `p_sys` holding the resolved trace name).
#[derive(Debug, Clone)]
pub struct TraceStream<N, T> {
    name: String,
    next: N,
    tracer: Option<T>,
}

impl<N: SoutStreamNext, T: VlcTracer> TraceStream<N, T> {
    /// Opens the trace filter (`Open`).
    ///
    /// Uses `cfg.name` when non-empty; otherwise defaults to `next.module_name()`.
    pub fn open(next: N, cfg: &TraceConfig, tracer: Option<T>) -> Self {
        let name = match &cfg.name {
            Some(custom) if !custom.is_empty() => custom.clone(),
            _ => next.module_name().to_owned(),
        };
        Self { name, next, tracer }
    }

    /// Opens the trace filter directly from a raw config chain slice.
    pub fn open_with_chain<I, K, V>(next: N, pairs: I, tracer: Option<T>) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: AsRef<str>,
        V: AsRef<str>,
    {
        let cfg = TraceConfig::from_chain(pairs);
        Self::open(next, &cfg, tracer)
    }

    /// Returns the active trace output name (`stream->p_sys`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns a shared reference to the downstream module (`stream->p_next`).
    pub fn next(&self) -> &N {
        &self.next
    }

    /// Returns a mutable reference to the downstream module (`stream->p_next`).
    pub fn next_mut(&mut self) -> &mut N {
        &mut self.next
    }

    /// Returns a shared reference to the attached tracer, if any.
    pub fn tracer(&self) -> Option<&T> {
        self.tracer.as_ref()
    }

    /// Returns a mutable reference to the attached tracer, if any.
    pub fn tracer_mut(&mut self) -> Option<&mut T> {
        self.tracer.as_mut()
    }

    /// Attaches, replaces, or clears the tracer.
    pub fn set_tracer(&mut self, tracer: Option<T>) {
        self.tracer = tracer;
    }

    /// Registers an elementary stream (`Add`).
    pub fn add(&mut self, fmt: &TraceEsFormat, es_id: &str) -> VlcResult<SoutStreamIdSys<N::Id>> {
        let next_id = self.next.add(fmt, es_id)?;
        Ok(SoutStreamIdSys {
            es_id: es_id.to_owned(),
            next_id,
        })
    }

    /// Traces a frame's PTS (and DTS if valid) as `"IN"` and forwards it downstream (`Send`).
    pub fn send(&mut self, id: &SoutStreamIdSys<N::Id>, frame: VlcFrame) -> VlcResult<()> {
        if let Some(tracer) = self.tracer.as_mut() {
            if frame.dts != VLC_TICK_INVALID {
                tracer.trace_stream_dts(&self.name, &id.es_id, TRACE_DIR_IN, frame.pts, frame.dts);
            } else {
                tracer.trace_stream_pts(&self.name, &id.es_id, TRACE_DIR_IN, frame.pts);
            }
        }
        self.next.send(&id.next_id, frame)
    }

    /// Deletes an elementary stream downstream and drops its trace handle (`Del`).
    pub fn del(&mut self, id: SoutStreamIdSys<N::Id>) {
        self.next.del(id.next_id);
    }

    /// Traces a `"PCR"` timestamp and forwards it downstream (`SetPCR`).
    pub fn set_pcr(&mut self, pcr: VlcTick) {
        if let Some(tracer) = self.tracer.as_mut() {
            tracer.trace_pcr(&self.name, TRACE_LABEL_PCR, pcr);
        }
        self.next.set_pcr(pcr);
    }

    /// Forwards control queries downstream, translating `SOUT_STREAM_ID_SPU_HIGHLIGHT` IDs (`Control`).
    pub fn control(&mut self, query: SoutStreamControl<'_, N::Id>) -> VlcResult<()> {
        let forwarded = match query {
            SoutStreamControl::SpuHighlight { id, highlight } => SoutNextControl::SpuHighlight {
                next_id: &id.next_id,
                highlight,
            },
            SoutStreamControl::Other { query, args } => SoutNextControl::Other { query, args },
        };
        self.next.control(forwarded)
    }

    /// Traces a `"FLUSH"` event and flushes the downstream stream (`Flush`).
    pub fn flush(&mut self, id: &SoutStreamIdSys<N::Id>) {
        if let Some(tracer) = self.tracer.as_mut() {
            tracer.trace_event(&self.name, &id.es_id, TRACE_EVENT_FLUSH);
        }
        self.next.flush(&id.next_id);
    }

    /// Closes the trace filter, releasing `p_sys` and returning the downstream module and tracer (`Close`).
    pub fn close(self) -> (N, Option<T>) {
        (self.next, self.tracer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockNext {
        module: &'static str,
        next_counter: usize,
        fail_add: bool,
        added: Vec<String>,
        deleted: Vec<usize>,
        sent: Vec<(usize, VlcTick, VlcTick)>,
        pcrs: Vec<VlcTick>,
        flushed: Vec<usize>,
        spu_highlights: Vec<(usize, VlcValue)>,
        other_controls: Vec<(i32, Vec<VlcValue>)>,
    }

    impl MockNext {
        fn new(module: &'static str) -> Self {
            Self {
                module,
                ..Self::default()
            }
        }
    }

    impl SoutStreamNext for MockNext {
        type Id = usize;

        fn module_name(&self) -> &str {
            self.module
        }

        fn add(&mut self, _fmt: &TraceEsFormat, es_id: &str) -> VlcResult<Self::Id> {
            if self.fail_add {
                return Err(VlcError::Generic("downstream add failed".into()));
            }
            self.next_counter += 1;
            self.added.push(es_id.to_owned());
            Ok(self.next_counter)
        }

        fn del(&mut self, id: Self::Id) {
            self.deleted.push(id);
        }

        fn send(&mut self, id: &Self::Id, frame: VlcFrame) -> VlcResult<()> {
            self.sent.push((*id, frame.pts, frame.dts));
            Ok(())
        }

        fn set_pcr(&mut self, pcr: VlcTick) {
            self.pcrs.push(pcr);
        }

        fn control(&mut self, query: SoutNextControl<'_, Self::Id>) -> VlcResult<()> {
            match query {
                SoutNextControl::SpuHighlight { next_id, highlight } => {
                    self.spu_highlights.push((*next_id, highlight));
                }
                SoutNextControl::Other { query, args } => {
                    self.other_controls.push((query, args));
                }
            }
            Ok(())
        }

        fn flush(&mut self, id: &Self::Id) {
            self.flushed.push(*id);
        }
    }

    #[test]
    fn open_resolves_name_and_empty_falls_back_to_next() {
        assert_eq!(SOUT_CFG_PREFIX, "sout-trace-");
        assert_eq!(SOUT_OPTIONS, &["name"]);
        assert_eq!(MODULE_CAPABILITY, "sout filter");
        assert_eq!(MODULE_SHORTCUT, "trace");

        let custom = TraceStream::open_with_chain(
            MockNext::new("dummy"),
            [("name", "dup1")],
            Some(RecordingTracer::new()),
        );
        assert_eq!(custom.name(), "dup1");

        let empty_override = TraceStream::open_with_chain(
            MockNext::new("file"),
            [("sout-trace-name", "")],
            Some(RecordingTracer::new()),
        );
        assert_eq!(empty_override.name(), "file");

        let default_name =
            TraceStream::open(MockNext::new("transcode"), &TraceConfig::default(), None::<RecordingTracer>);
        assert_eq!(default_name.name(), "transcode");
    }

    #[test]
    fn add_and_send_trace_dts_or_pts_and_propagate_errors() {
        let mut failing_next = MockNext::new("dummy");
        failing_next.fail_add = true;
        let mut failing_stream = TraceStream::open(
            failing_next,
            &TraceConfig::default(),
            Some(RecordingTracer::new()),
        );
        let fmt = TraceEsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"), 1);
        assert!(failing_stream.add(&fmt, "video/0").is_err());

        let mut stream = TraceStream::open(
            MockNext::new("dummy"),
            &TraceConfig::new(Some("stage1")),
            Some(RecordingTracer::new()),
        );
        let id = stream.add(&fmt, "video/0").expect("add should succeed");
        assert_eq!(id.es_id, "video/0");
        assert_eq!(id.next_id, 1);

        let mut frame_with_dts = VlcFrame::new(vec![1, 2, 3]);
        frame_with_dts.pts = vlc_tick_from_ms(40);
        frame_with_dts.dts = vlc_tick_from_ms(20);
        stream.send(&id, frame_with_dts).unwrap();

        let mut frame_pts_only = VlcFrame::new(vec![4, 5]);
        frame_pts_only.pts = vlc_tick_from_ms(80);
        frame_pts_only.dts = VLC_TICK_INVALID;
        stream.send(&id, frame_pts_only).unwrap();

        let records = &stream.tracer().unwrap().records;
        assert_eq!(
            records,
            &[
                TraceRecord::StreamDts {
                    stream_name: "stage1".into(),
                    es_id: "video/0".into(),
                    direction: "IN".into(),
                    pts: vlc_tick_from_ms(40),
                    dts: vlc_tick_from_ms(20),
                },
                TraceRecord::StreamPts {
                    stream_name: "stage1".into(),
                    es_id: "video/0".into(),
                    direction: "IN".into(),
                    pts: vlc_tick_from_ms(80),
                },
            ]
        );
        assert_eq!(
            stream.next().sent,
            vec![
                (1, vlc_tick_from_ms(40), vlc_tick_from_ms(20)),
                (1, vlc_tick_from_ms(80), VLC_TICK_INVALID),
            ]
        );
    }

    #[test]
    fn pcr_flush_and_del_emit_traces_and_forward_downstream() {
        let mut stream = TraceStream::open(
            MockNext::new("ts"),
            &TraceConfig::default(),
            Some(RecordingTracer::new()),
        );
        let fmt = TraceEsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"), 2);
        let id = stream.add(&fmt, "audio/1").unwrap();

        let pcr = vlc_tick_from_sec(2);
        stream.set_pcr(pcr);
        stream.flush(&id);
        stream.del(id);

        let (next, tracer) = stream.close();
        assert_eq!(next.pcrs, vec![pcr]);
        assert_eq!(next.flushed, vec![1]);
        assert_eq!(next.deleted, vec![1]);
        assert_eq!(
            tracer.unwrap().records,
            vec![
                TraceRecord::Pcr {
                    stream_name: "ts".into(),
                    label: "PCR".into(),
                    pcr,
                },
                TraceRecord::Event {
                    stream_name: "ts".into(),
                    es_id: "audio/1".into(),
                    event: "FLUSH".into(),
                },
            ]
        );
    }

    #[test]
    fn control_unwraps_spu_highlight_id_and_forwards_other_queries() {
        let mut stream = TraceStream::open(
            MockNext::new("display"),
            &TraceConfig::default(),
            None::<RecordingTracer>,
        );
        let fmt = TraceEsFormat::new(EsCategory::Spu, VlcFourcc::from_bytes(*b"spu "), 3);
        let id = stream.add(&fmt, "spu/0").unwrap();

        stream
            .control(SoutStreamControl::SpuHighlight {
                id: &id,
                highlight: VlcValue::Coords { x: 10, y: 20 },
            })
            .unwrap();
        stream
            .control(SoutStreamControl::Other {
                query: 99,
                args: vec![VlcValue::Bool(true)],
            })
            .unwrap();

        assert_eq!(
            stream.next().spu_highlights,
            vec![(1, VlcValue::Coords { x: 10, y: 20 })]
        );
        assert_eq!(
            stream.next().other_controls,
            vec![(99, vec![VlcValue::Bool(true)])]
        );
    }
}
