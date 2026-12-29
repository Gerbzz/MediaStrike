//! Pure-Rust port of `videolan/vlc` `include/vlc_tracer.h`.
//!
//! Tracing interface for VLC modules to emit structured key-value trace
//! records with high-resolution `VlcTick` timestamps.
//!
//! Upstream provenance: `videolan/vlc` (`include/vlc_tracer.h`),
//! Copyright (C) 2021 VLC authors and VideoLAN,
//! licensed under LGPL-2.1-or-later / GPL-2.0-or-later.

use std::borrow::Cow;
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use crate::prelude::*;

/// Nanoseconds per second for `NS_FROM_VLC_TICK` conversion.
const NS_PER_SEC: i64 = 1_000_000_000;

/// Trace message value type discriminant (`enum vlc_tracer_value`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcTracerValueKind {
    /// Signed 64-bit integer (`VLC_TRACER_INT`).
    Int,
    /// Double-precision floating point (`VLC_TRACER_DOUBLE`).
    Double,
    /// UTF-8 string (`VLC_TRACER_STRING`).
    String,
    /// Unsigned 64-bit integer (`VLC_TRACER_UINT`).
    Uint,
}

/// Trace value payload (`vlc_tracer_value_t` tagged union).
#[derive(Debug, Clone, PartialEq)]
pub enum VlcTracerValue {
    /// Signed 64-bit integer (`integer`).
    Int(i64),
    /// Double-precision floating point (`double_`).
    Double(f64),
    /// String value (`string`).
    String(String),
    /// Unsigned 64-bit integer (`uinteger`).
    Uint(u64),
}

impl VlcTracerValue {
    /// Returns the discriminant kind (`enum vlc_tracer_value`) for this value.
    pub const fn kind(&self) -> VlcTracerValueKind {
        match self {
            Self::Int(_) => VlcTracerValueKind::Int,
            Self::Double(_) => VlcTracerValueKind::Double,
            Self::String(_) => VlcTracerValueKind::String,
            Self::Uint(_) => VlcTracerValueKind::Uint,
        }
    }

    /// Returns the signed integer payload if this value is `Int`.
    pub const fn as_int(&self) -> Option<i64> {
        match self {
            Self::Int(v) => Some(*v),
            _ => None,
        }
    }

    /// Returns the double payload if this value is `Double`.
    pub const fn as_double(&self) -> Option<f64> {
        match self {
            Self::Double(v) => Some(*v),
            _ => None,
        }
    }

    /// Returns the string slice if this value is `String`.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Returns the unsigned integer payload if this value is `Uint`.
    pub const fn as_uint(&self) -> Option<u64> {
        match self {
            Self::Uint(v) => Some(*v),
            _ => None,
        }
    }
}

impl fmt::Display for VlcTracerValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Int(v) => write!(f, "{v}"),
            Self::Double(v) => write!(f, "{v}"),
            Self::String(s) => f.write_str(s),
            Self::Uint(v) => write!(f, "{v}"),
        }
    }
}

impl From<i64> for VlcTracerValue {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}

impl From<u64> for VlcTracerValue {
    fn from(value: u64) -> Self {
        Self::Uint(value)
    }
}

impl From<f64> for VlcTracerValue {
    fn from(value: f64) -> Self {
        Self::Double(value)
    }
}

impl From<&str> for VlcTracerValue {
    fn from(value: &str) -> Self {
        Self::String(value.to_owned())
    }
}

impl From<String> for VlcTracerValue {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<Cow<'_, str>> for VlcTracerValue {
    fn from(value: Cow<'_, str>) -> Self {
        Self::String(value.into_owned())
    }
}

/// Trace key-value entry (`struct vlc_tracer_entry`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcTracerEntry {
    /// Key identifying the value (empty only for a `VLC_TRACE_END` sentinel).
    pub key: String,
    /// Tagged trace value.
    pub value: VlcTracerValue,
}

impl VlcTracerEntry {
    /// Creates a trace entry from a key and typed value.
    pub fn new(key: impl Into<String>, value: impl Into<VlcTracerValue>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
        }
    }

    /// Creates an integer trace entry (`vlc_tracer_entry_FromInt`).
    pub fn from_int(key: impl Into<String>, value: i64) -> Self {
        Self::new(key, VlcTracerValue::Int(value))
    }

    /// Creates an unsigned integer trace entry (`vlc_tracer_entry_FromUnsigned`).
    pub fn from_unsigned(key: impl Into<String>, value: u64) -> Self {
        Self::new(key, VlcTracerValue::Uint(value))
    }

    /// Creates a double-precision trace entry (`vlc_tracer_entry_FromDouble`).
    pub fn from_double(key: impl Into<String>, value: f64) -> Self {
        Self::new(key, VlcTracerValue::Double(value))
    }

    /// Creates a string trace entry (`vlc_tracer_entry_FromString`).
    pub fn from_string(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self::new(key, VlcTracerValue::String(value.into()))
    }

    /// Returns the `VlcTracerValueKind` for this entry.
    pub const fn kind(&self) -> VlcTracerValueKind {
        self.value.kind()
    }

    /// Returns `true` if this entry represents a `VLC_TRACE_END` sentinel.
    pub fn is_end(&self) -> bool {
        self.key.is_empty()
    }
}

/// Trace record containing the key-values from a single trace (`struct vlc_tracer_trace`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcTracerTrace {
    /// Ordered key-value entries in this trace.
    pub entries: Vec<VlcTracerEntry>,
}

impl VlcTracerTrace {
    /// Creates a trace from a vector or slice of entries.
    pub fn new(entries: impl Into<Vec<VlcTracerEntry>>) -> Self {
        Self {
            entries: entries.into(),
        }
    }

    /// Creates a trace from an iterator of entries, stopping at the first
    /// `VLC_TRACE_END` sentinel (`key.is_empty()`) if present.
    pub fn from_terminated(entries: impl IntoIterator<Item = VlcTracerEntry>) -> Self {
        let collected = entries
            .into_iter()
            .take_while(|entry| !entry.is_end())
            .collect();
        Self { entries: collected }
    }

    /// Appends an entry to the trace.
    pub fn push(&mut self, entry: VlcTracerEntry) {
        self.entries.push(entry);
    }

    /// Looks up the first entry matching `key`.
    pub fn get(&self, key: &str) -> Option<&VlcTracerValue> {
        self.entries
            .iter()
            .find(|entry| entry.key == key)
            .map(|entry| &entry.value)
    }

    /// Returns the number of entries in this trace.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if this trace has no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Timestamped trace record stored by in-memory/recording tracers.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcTraceRecord {
    /// Monotonic trace timestamp (`VlcTick`).
    pub ts: VlcTick,
    /// Structured trace entries.
    pub trace: VlcTracerTrace,
}

/// Tracer backend operations (`struct vlc_tracer_operations`).
pub trait VlcTracerOperations: Send + Sync {
    /// Called when emitting a trace record at timestamp `ts`.
    fn trace(&mut self, ts: VlcTick, trace: &VlcTracerTrace);

    /// Called to clean up module-specific resources when the tracer is destroyed.
    fn destroy(&mut self) {}
}

/// Module probe/open callback signature (`vlc_tracer_open_cb`).
pub type VlcTracerOpenCb = fn(name: Option<&str>) -> VlcResult<Box<dyn VlcTracerOperations>>;

struct TracerInner {
    name: Option<String>,
    ops: Option<Box<dyn VlcTracerOperations>>,
}

/// Thread-safe tracer instance (`struct vlc_tracer`).
pub struct VlcTracer {
    inner: Mutex<TracerInner>,
}

impl fmt::Debug for VlcTracer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let guard = self.inner.lock();
        match guard {
            Ok(state) => f
                .debug_struct("VlcTracer")
                .field("name", &state.name)
                .field("active", &state.ops.is_some())
                .finish(),
            Err(_) => f
                .debug_struct("VlcTracer")
                .field("poisoned", &true)
                .finish(),
        }
    }
}

impl VlcTracer {
    /// Wraps a tracer operations implementation in a thread-safe `VlcTracer`.
    pub fn from_operations(name: Option<&str>, ops: Box<dyn VlcTracerOperations>) -> Self {
        Self {
            inner: Mutex::new(TracerInner {
                name: name.map(str::to_owned),
                ops: Some(ops),
            }),
        }
    }

    /// Creates a tracer by invoking an open callback (`vlc_tracer_Create`).
    pub fn create(name: Option<&str>, open_cb: VlcTracerOpenCb) -> VlcResult<Self> {
        let ops = open_cb(name)?;
        Ok(Self::from_operations(name, ops))
    }

    /// Creates a no-op tracer that discards all trace records.
    pub fn noop() -> Self {
        Self::from_operations(Some("noop"), Box::new(NoopTracer))
    }

    /// Returns the configured tracer module name, if any.
    pub fn name(&self) -> Option<String> {
        self.inner
            .lock()
            .ok()
            .and_then(|state| state.name.clone())
    }

    /// Returns `true` if the tracer still holds active backend operations.
    pub fn is_active(&self) -> bool {
        self.inner
            .lock()
            .map(|state| state.ops.is_some())
            .unwrap_or(false)
    }

    /// Emits a trace at an explicit timestamp (`vlc_tracer_TraceWithTs`).
    pub fn trace_with_ts(&self, ts: VlcTick, trace: &VlcTracerTrace) {
        let has_sentinel = trace.entries.iter().any(VlcTracerEntry::is_end);
        let sanitized: Cow<'_, VlcTracerTrace> = if has_sentinel {
            Cow::Owned(VlcTracerTrace::from_terminated(
                trace.entries.iter().cloned(),
            ))
        } else {
            Cow::Borrowed(trace)
        };

        if let Ok(mut state) = self.inner.lock() {
            if let Some(ops) = state.ops.as_deref_mut() {
                ops.trace(ts, &sanitized);
            }
        }
    }

    /// Emits a trace using the current monotonic VLC tick (`vlc_tracer_Trace`).
    pub fn trace(&self, trace: &VlcTracerTrace) {
        self.trace_with_ts(vlc_tick_now(), trace);
    }

    /// Emits a slice of entries at an explicit timestamp.
    pub fn trace_entries_with_ts(&self, ts: VlcTick, entries: &[VlcTracerEntry]) {
        let trace = VlcTracerTrace::from_terminated(entries.iter().cloned());
        self.trace_with_ts(ts, &trace);
    }

    /// Emits a slice of entries at the current monotonic VLC tick.
    pub fn trace_entries(&self, entries: &[VlcTracerEntry]) {
        self.trace_entries_with_ts(vlc_tick_now(), entries);
    }

    /// Emits a stream PTS trace (`vlc_tracer_TraceStreamPTS`).
    pub fn trace_stream_pts(&self, trace_type: &str, id: &str, stream: &str, pts: VlcTick) {
        let trace = VlcTracerTrace::new(vec![
            vlc_trace("type", trace_type),
            vlc_trace("id", id),
            vlc_trace("stream", stream),
            vlc_trace_tick_ns("pts", pts),
        ]);
        self.trace(&trace);
    }

    /// Emits a stream PTS/DTS trace (`vlc_tracer_TraceStreamDTS`).
    pub fn trace_stream_dts(
        &self,
        trace_type: &str,
        id: &str,
        stream: &str,
        pts: VlcTick,
        dts: VlcTick,
    ) {
        let trace = VlcTracerTrace::new(vec![
            vlc_trace("type", trace_type),
            vlc_trace("id", id),
            vlc_trace("stream", stream),
            vlc_trace_tick_ns("pts", pts),
            vlc_trace_tick_ns("dts", dts),
        ]);
        self.trace(&trace);
    }

    /// Emits a named event trace (`vlc_tracer_TraceEvent`).
    pub fn trace_event(&self, trace_type: &str, id: &str, event: &str) {
        let trace = VlcTracerTrace::new(vec![
            vlc_trace("type", trace_type),
            vlc_trace("id", id),
            vlc_trace("event", event),
        ]);
        self.trace(&trace);
    }

    /// Emits a PCR clock trace (`vlc_tracer_TracePCR`).
    pub fn trace_pcr(&self, trace_type: &str, id: &str, pcr: VlcTick) {
        let trace = VlcTracerTrace::new(vec![
            vlc_trace("type", trace_type),
            vlc_trace("id", id),
            vlc_trace_tick_ns("pcr", pcr),
        ]);
        self.trace(&trace);
    }

    /// Destroys the tracer backend resources (`vlc_tracer_Destroy`).
    pub fn destroy(&self) {
        let ops = self
            .inner
            .lock()
            .ok()
            .and_then(|mut state| state.ops.take());
        if let Some(mut ops) = ops {
            ops.destroy();
        }
    }
}

impl Drop for VlcTracer {
    fn drop(&mut self) {
        self.destroy();
    }
}

/// No-op tracer backend discarding all emitted traces.
#[derive(Debug, Default, Copy, Clone)]
pub struct NoopTracer;

impl VlcTracerOperations for NoopTracer {
    fn trace(&mut self, _ts: VlcTick, _trace: &VlcTracerTrace) {}
}

/// In-memory recording tracer backend useful for diagnostics and unit tests.
#[derive(Debug, Clone, Default)]
pub struct InMemoryTracer {
    records: Arc<Mutex<Vec<VlcTraceRecord>>>,
    destroyed: Arc<AtomicBool>,
}

impl InMemoryTracer {
    /// Creates a new in-memory tracer and returns it alongside shared handles
    /// to inspect recorded traces and destruction state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a snapshot of all recorded trace entries so far.
    pub fn snapshot(&self) -> Vec<VlcTraceRecord> {
        self.records
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

    /// Returns `true` if `destroy()` has been called on this backend.
    pub fn is_destroyed(&self) -> bool {
        self.destroyed.load(Ordering::Acquire)
    }

    /// Clears all recorded traces.
    pub fn clear(&self) {
        if let Ok(mut guard) = self.records.lock() {
            guard.clear();
        }
    }
}

impl VlcTracerOperations for InMemoryTracer {
    fn trace(&mut self, ts: VlcTick, trace: &VlcTracerTrace) {
        if let Ok(mut guard) = self.records.lock() {
            guard.push(VlcTraceRecord {
                ts,
                trace: trace.clone(),
            });
        }
    }

    fn destroy(&mut self) {
        self.destroyed.store(true, Ordering::Release);
    }
}

/// Returns a monotonic `VlcTick` timestamp (`>= VLC_TICK_0`) for tracing (`vlc_tick_now()`).
pub fn vlc_tick_now() -> VlcTick {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    let start = EPOCH.get_or_init(Instant::now);
    let micros = i64::try_from(start.elapsed().as_micros()).unwrap_or(i64::MAX);
    VLC_TICK_0.saturating_add(micros)
}

/// Converts a `VlcTick` to nanoseconds (`NS_FROM_VLC_TICK`).
pub const fn ns_from_vlc_tick(tick: VlcTick) -> i64 {
    tick.saturating_mul(NS_PER_SEC / CLOCK_FREQ)
}

/// Creates a tracer object using the supplied open callback (`vlc_tracer_Create`).
pub fn vlc_tracer_create(name: Option<&str>, open_cb: VlcTracerOpenCb) -> VlcResult<VlcTracer> {
    VlcTracer::create(name, open_cb)
}

/// Destroys a tracer object (`vlc_tracer_Destroy`).
pub fn vlc_tracer_destroy(tracer: &VlcTracer) {
    tracer.destroy();
}

/// Emits traces with an explicit timestamp (`vlc_tracer_TraceWithTs`).
pub fn vlc_tracer_trace_with_ts(tracer: &VlcTracer, ts: VlcTick, trace: &VlcTracerTrace) {
    tracer.trace_with_ts(ts, trace);
}

/// Emits traces using the current monotonic timestamp (`vlc_tracer_Trace`).
pub fn vlc_tracer_trace(tracer: &VlcTracer, trace: &VlcTracerTrace) {
    tracer.trace(trace);
}

/// Creates an integer trace entry (`vlc_tracer_entry_FromInt`).
pub fn vlc_tracer_entry_from_int(key: impl Into<String>, value: i64) -> VlcTracerEntry {
    VlcTracerEntry::from_int(key, value)
}

/// Creates an unsigned integer trace entry (`vlc_tracer_entry_FromUnsigned`).
pub fn vlc_tracer_entry_from_unsigned(key: impl Into<String>, value: u64) -> VlcTracerEntry {
    VlcTracerEntry::from_unsigned(key, value)
}

/// Creates a double-precision trace entry (`vlc_tracer_entry_FromDouble`).
pub fn vlc_tracer_entry_from_double(key: impl Into<String>, value: f64) -> VlcTracerEntry {
    VlcTracerEntry::from_double(key, value)
}

/// Creates a string trace entry (`vlc_tracer_entry_FromString`).
pub fn vlc_tracer_entry_from_string(
    key: impl Into<String>,
    value: impl Into<String>,
) -> VlcTracerEntry {
    VlcTracerEntry::from_string(key, value)
}

/// Creates a typed trace entry (`VLC_TRACE`).
pub fn vlc_trace(key: impl Into<String>, value: impl Into<VlcTracerValue>) -> VlcTracerEntry {
    VlcTracerEntry::new(key, value)
}

/// Creates an integer trace entry storing `tick` converted to nanoseconds (`VLC_TRACE_TICK_NS`).
pub fn vlc_trace_tick_ns(key: impl Into<String>, tick: VlcTick) -> VlcTracerEntry {
    vlc_trace(key, ns_from_vlc_tick(tick))
}

/// Creates a `VLC_TRACE_END` sentinel entry (`vlc_tracer_entry_FromString(NULL, NULL)`).
pub fn vlc_trace_end() -> VlcTracerEntry {
    VlcTracerEntry::from_string("", "")
}

/// Emits a stream PTS trace (`vlc_tracer_TraceStreamPTS`).
pub fn vlc_tracer_trace_stream_pts(
    tracer: &VlcTracer,
    trace_type: &str,
    id: &str,
    stream: &str,
    pts: VlcTick,
) {
    tracer.trace_stream_pts(trace_type, id, stream, pts);
}

/// Emits a stream PTS/DTS trace (`vlc_tracer_TraceStreamDTS`).
pub fn vlc_tracer_trace_stream_dts(
    tracer: &VlcTracer,
    trace_type: &str,
    id: &str,
    stream: &str,
    pts: VlcTick,
    dts: VlcTick,
) {
    tracer.trace_stream_dts(trace_type, id, stream, pts, dts);
}

/// Emits a trace event (`vlc_tracer_TraceEvent`).
pub fn vlc_tracer_trace_event(tracer: &VlcTracer, trace_type: &str, id: &str, event: &str) {
    tracer.trace_event(trace_type, id, event);
}

/// Emits a PCR clock trace (`vlc_tracer_TracePCR`).
pub fn vlc_tracer_trace_pcr(tracer: &VlcTracer, trace_type: &str, id: &str, pcr: VlcTick) {
    tracer.trace_pcr(trace_type, id, pcr);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tracer_value_types_and_entries() {
        let e_int = vlc_tracer_entry_from_int("pts", -42);
        assert_eq!(e_int.kind(), VlcTracerValueKind::Int);
        assert_eq!(e_int.value.as_int(), Some(-42));
        assert_eq!(e_int.value.to_string(), "-42");

        let e_uint = vlc_tracer_entry_from_unsigned("count", 99);
        assert_eq!(e_uint.kind(), VlcTracerValueKind::Uint);
        assert_eq!(e_uint.value.as_uint(), Some(99));

        let e_double = vlc_tracer_entry_from_double("rate", 1.25);
        assert_eq!(e_double.kind(), VlcTracerValueKind::Double);
        assert_eq!(e_double.value.as_double(), Some(1.25));

        let e_str = vlc_tracer_entry_from_string("event", "start");
        assert_eq!(e_str.kind(), VlcTracerValueKind::String);
        assert_eq!(e_str.value.as_str(), Some("start"));

        let e_tick = vlc_trace_tick_ns("pcr", vlc_tick_from_ms(2));
        assert_eq!(e_tick.kind(), VlcTracerValueKind::Int);
        assert_eq!(e_tick.value.as_int(), Some(2_000_000));
        assert_eq!(ns_from_vlc_tick(VLC_TICK_INVALID), 0);
        assert_eq!(ns_from_vlc_tick(-5), -5_000);
    }

    #[test]
    fn test_terminated_entries_and_lookup() {
        let trace = VlcTracerTrace::from_terminated([
            vlc_trace("type", "decoder"),
            vlc_trace("id", "dec0"),
            vlc_trace("frames", 12_u64),
            vlc_trace_end(),
            vlc_trace("ignored", "after_end"),
        ]);

        assert_eq!(trace.len(), 3);
        assert!(!trace.is_empty());
        assert_eq!(trace.get("type"), Some(&VlcTracerValue::String("decoder".into())));
        assert_eq!(trace.get("frames"), Some(&VlcTracerValue::Uint(12)));
        assert_eq!(trace.get("ignored"), None);
    }

    #[test]
    fn test_tracer_lifecycle_and_recording() {
        let backend = InMemoryTracer::new();
        let observer = backend.clone();
        let tracer = VlcTracer::from_operations(Some("memory"), Box::new(backend));

        assert_eq!(tracer.name().as_deref(), Some("memory"));
        assert!(tracer.is_active());
        assert!(!observer.is_destroyed());

        let explicit_ts = vlc_tick_from_sec(3);
        let trace = VlcTracerTrace::new(vec![
            vlc_trace("type", "input"),
            vlc_trace("id", "in0"),
            vlc_trace_end(),
        ]);
        vlc_tracer_trace_with_ts(&tracer, explicit_ts, &trace);
        vlc_tracer_trace(&tracer, &VlcTracerTrace::new(vec![vlc_trace("k", 7_i64)]));

        let records = observer.snapshot();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].ts, explicit_ts);
        assert_eq!(records[0].trace.len(), 2);
        assert!(records[1].ts >= VLC_TICK_0);
        assert_eq!(records[1].trace.get("k"), Some(&VlcTracerValue::Int(7)));

        vlc_tracer_destroy(&tracer);
        assert!(!tracer.is_active());
        assert!(observer.is_destroyed());

        // Subsequent traces after destroy are safely ignored.
        vlc_tracer_trace_event(&tracer, "input", "in0", "late");
        assert_eq!(observer.snapshot().len(), 2);
    }

    #[test]
    fn test_tracer_helper_functions() {
        let backend = InMemoryTracer::new();
        let observer = backend.clone();
        let tracer = VlcTracer::from_operations(None, Box::new(backend));

        let pts = vlc_tick_from_ms(10);
        let dts = vlc_tick_from_ms(8);
        let pcr = vlc_tick_from_ms(5);

        vlc_tracer_trace_stream_pts(&tracer, "demux", "d1", "video/0", pts);
        vlc_tracer_trace_stream_dts(&tracer, "decoder", "v1", "video/0", pts, dts);
        vlc_tracer_trace_event(&tracer, "vout", "vo1", "rendered");
        vlc_tracer_trace_pcr(&tracer, "clock", "clk0", pcr);

        let records = observer.snapshot();
        assert_eq!(records.len(), 4);

        assert_eq!(records[0].trace.get("stream").and_then(VlcTracerValue::as_str), Some("video/0"));
        assert_eq!(records[0].trace.get("pts").and_then(VlcTracerValue::as_int), Some(10_000_000));

        assert_eq!(records[1].trace.get("pts").and_then(VlcTracerValue::as_int), Some(10_000_000));
        assert_eq!(records[1].trace.get("dts").and_then(VlcTracerValue::as_int), Some(8_000_000));

        assert_eq!(records[2].trace.get("event").and_then(VlcTracerValue::as_str), Some("rendered"));
        assert_eq!(records[3].trace.get("pcr").and_then(VlcTracerValue::as_int), Some(5_000_000));
    }

    #[test]
    fn test_create_callback_and_noop() {
        fn open_fail(name: Option<&str>) -> VlcResult<Box<dyn VlcTracerOperations>> {
            Err(VlcError::NotFound(name.unwrap_or("default").to_owned()))
        }

        let err = vlc_tracer_create(Some("missing"), open_fail).unwrap_err();
        assert_eq!(err, VlcError::NotFound("missing".to_owned()));

        fn open_noop(_name: Option<&str>) -> VlcResult<Box<dyn VlcTracerOperations>> {
            Ok(Box::new(NoopTracer))
        }

        let tracer = vlc_tracer_create(Some("noop"), open_noop).expect("noop open should succeed");
        assert!(tracer.is_active());
        vlc_tracer_trace_event(&tracer, "test", "0", "ok");
        vlc_tracer_destroy(&tracer);
        assert!(!tracer.is_active());
    }
}
