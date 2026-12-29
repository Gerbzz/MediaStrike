//! Pure-Rust port of `videolan/vlc` `src/misc/tracer.c` (and its `include/vlc_tracer.h`
//! interface contracts).
//!
//! Upstream source: `src/misc/tracer.c`
//! Copyright (C) 2021 VLC authors and VideoLAN
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::any::Any;
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use crate::prelude::*;

/// Value kind discriminant mirroring `enum vlc_tracer_value`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcTracerValueType {
    /// Signed 64-bit integer (`VLC_TRACER_INT`).
    Int,
    /// Double-precision floating point (`VLC_TRACER_DOUBLE`).
    Double,
    /// UTF-8 string (`VLC_TRACER_STRING`).
    String,
    /// Unsigned 64-bit integer (`VLC_TRACER_UINT`).
    Uint,
}

/// Tagged trace entry value mirroring `vlc_tracer_value_t` + `enum vlc_tracer_value`.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcTracerValue {
    Int(i64),
    Double(f64),
    String(String),
    Uint(u64),
}

impl VlcTracerValue {
    /// Returns the discriminant corresponding to `enum vlc_tracer_value`.
    pub const fn value_type(&self) -> VlcTracerValueType {
        match self {
            Self::Int(_) => VlcTracerValueType::Int,
            Self::Double(_) => VlcTracerValueType::Double,
            Self::String(_) => VlcTracerValueType::String,
            Self::Uint(_) => VlcTracerValueType::Uint,
        }
    }
}

/// Single key/value trace field mirroring `struct vlc_tracer_entry`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcTracerEntry {
    /// Key identifying the trace field (empty key represents `VLC_TRACE_END`).
    pub key: String,
    /// Typed value associated with `key`.
    pub value: VlcTracerValue,
}

impl VlcTracerEntry {
    /// Creates an integer entry (`vlc_tracer_entry_FromInt`).
    pub fn from_int(key: impl Into<String>, value: i64) -> Self {
        Self {
            key: key.into(),
            value: VlcTracerValue::Int(value),
        }
    }

    /// Creates an unsigned integer entry (`vlc_tracer_entry_FromUnsigned`).
    pub fn from_unsigned(key: impl Into<String>, value: u64) -> Self {
        Self {
            key: key.into(),
            value: VlcTracerValue::Uint(value),
        }
    }

    /// Creates a floating-point entry (`vlc_tracer_entry_FromDouble`).
    pub fn from_double(key: impl Into<String>, value: f64) -> Self {
        Self {
            key: key.into(),
            value: VlcTracerValue::Double(value),
        }
    }

    /// Creates a string entry (`vlc_tracer_entry_FromString`).
    pub fn from_string(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            value: VlcTracerValue::String(value.into()),
        }
    }

    /// Creates an integer nanosecond timestamp entry (`VLC_TRACE_TICK_NS`).
    pub fn from_tick_ns(key: impl Into<String>, tick: VlcTick) -> Self {
        Self::from_int(key, ns_from_vlc_tick(tick))
    }

    /// Sentinel entry equivalent to `VLC_TRACE_END`.
    pub fn end() -> Self {
        Self {
            key: String::new(),
            value: VlcTracerValue::String(String::new()),
        }
    }

    /// Returns `true` if this entry is an end-of-trace sentinel (`VLC_TRACE_END`).
    pub fn is_end(&self) -> bool {
        self.key.is_empty()
    }
}

/// Converts a `VlcTick` (microsecond resolution, `CLOCK_FREQ = 1_000_000`) to nanoseconds
/// (`NS_FROM_VLC_TICK`).
pub const fn ns_from_vlc_tick(tick: VlcTick) -> i64 {
    const NS_PER_TICK: i64 = 1_000_000_000 / CLOCK_FREQ;
    tick.saturating_mul(NS_PER_TICK)
}

/// Returns a monotonic timestamp in `VlcTick` units (`>= VLC_TICK_0`), mirroring `vlc_tick_now()`.
pub fn vlc_tick_now() -> VlcTick {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    let start = EPOCH.get_or_init(Instant::now);
    let elapsed_us = start.elapsed().as_micros();
    let clamped = elapsed_us.min(i64::MAX as u128 - VLC_TICK_0 as u128) as i64;
    VLC_TICK_0.saturating_add(clamped)
}

/// Trace record containing key-value entries mirroring `struct vlc_tracer_trace`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcTracerTrace {
    pub entries: Vec<VlcTracerEntry>,
}

impl VlcTracerTrace {
    /// Creates a trace record from entries, stopping at any `VLC_TRACE_END` sentinel.
    pub fn new(entries: Vec<VlcTracerEntry>) -> Self {
        let mut collected = Vec::with_capacity(entries.len());
        for entry in entries {
            if entry.is_end() {
                break;
            }
            collected.push(entry);
        }
        Self { entries: collected }
    }
}

/// Callback invoked when a trace event is emitted.
pub type VlcTracerTraceCb = Box<dyn FnMut(&mut dyn Any, VlcTick, &VlcTracerTrace)>;

/// Callback invoked when destroying a tracer module's opaque state.
pub type VlcTracerDestroyCb = Box<dyn FnMut(&mut dyn Any)>;

/// Tracer operations returned by a module probe/open callback (`struct vlc_tracer_operations`).
pub struct VlcTracerOperations {
    /// Required trace emission callback (`ops->trace`).
    pub trace: VlcTracerTraceCb,
    /// Optional resource cleanup callback (`ops->destroy`).
    pub destroy: Option<VlcTracerDestroyCb>,
}

impl VlcTracerOperations {
    /// Constructs a `VlcTracerOperations` with a required trace callback and optional destroy callback.
    pub fn new<F>(trace: F) -> Self
    where
        F: FnMut(&mut dyn Any, VlcTick, &VlcTracerTrace) + 'static,
    {
        Self {
            trace: Box::new(trace),
            destroy: None,
        }
    }

    /// Attaches a `destroy` callback.
    pub fn with_destroy<D>(mut self, destroy: D) -> Self
    where
        D: FnMut(&mut dyn Any) + 'static,
    {
        self.destroy = Some(Box::new(destroy));
        self
    }
}

/// Metadata representing the underlying `vlc_object_t` of a tracer module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcTracerObjectInfo {
    /// Object type name (`"tracer"` in `vlc_custom_create`).
    pub object_type: String,
    /// Optional parent object identifier/name.
    pub parent: Option<String>,
    /// Requested module name (`None` or `"any"` for default probing).
    pub requested_module: Option<String>,
}

/// Module probe/open callback signature (`vlc_tracer_open_cb`).
///
/// Returns `Some((ops, opaque))` on success or `None` if probing fails.
pub type VlcTracerOpenCb =
    Arc<dyn Fn(&VlcTracerObjectInfo) -> Option<(VlcTracerOperations, Box<dyn Any>)> + Send + Sync>;

/// Registered tracer module entry used by `VlcTracerRegistry` (`vlc_module_load`).
#[derive(Clone)]
struct RegisteredTracerModule {
    name: String,
    priority: i32,
    activate: VlcTracerOpenCb,
}

/// Safe registry of tracer module implementations for `vlc_tracer_Create` / `vlc_tracer_load`.
#[derive(Default, Clone)]
pub struct VlcTracerRegistry {
    modules: Vec<RegisteredTracerModule>,
}

impl VlcTracerRegistry {
    /// Creates an empty tracer module registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a named tracer module with a probe priority (higher priority is tried first).
    pub fn register<F>(&mut self, name: impl Into<String>, priority: i32, activate: F)
    where
        F: Fn(&VlcTracerObjectInfo) -> Option<(VlcTracerOperations, Box<dyn Any>)>
            + Send
            + Sync
            + 'static,
    {
        self.modules.push(RegisteredTracerModule {
            name: name.into(),
            priority,
            activate: Arc::new(activate),
        });
    }

    /// Returns registered module names in probe order.
    pub fn module_names(&self) -> Vec<&str> {
        self.ordered_candidates(None)
            .into_iter()
            .map(|m| m.name.as_str())
            .collect()
    }

    fn ordered_candidates(&self, requested: Option<&str>) -> Vec<&RegisteredTracerModule> {
        let mut candidates: Vec<&RegisteredTracerModule> = match requested {
            None | Some("") | Some("any") => self.modules.iter().collect(),
            Some(spec) => {
                let wanted: Vec<&str> = spec
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .collect();
                let mut matched = Vec::new();
                for w in wanted {
                    if w == "any" {
                        for m in &self.modules {
                            if !matched.iter().any(|existing: &&RegisteredTracerModule| {
                                existing.name == m.name
                            }) {
                                matched.push(m);
                            }
                        }
                    } else {
                        for m in self.modules.iter().filter(|m| m.name == w) {
                            matched.push(m);
                        }
                    }
                }
                return matched;
            }
        };

        candidates.sort_by(|a, b| b.priority.cmp(&a.priority));
        candidates
    }
}

/// Module-based message trace container mirroring `struct vlc_tracer_module`.
pub struct VlcTracerModule {
    pub obj: VlcTracerObjectInfo,
    pub ops: Option<VlcTracerOperations>,
    pub opaque: Box<dyn Any>,
    pub active_module_name: Option<String>,
}

impl VlcTracerModule {
    fn new(parent: Option<&str>, module_name: Option<&str>) -> Self {
        Self {
            obj: VlcTracerObjectInfo {
                object_type: "tracer".to_string(),
                parent: parent.map(str::to_string),
                requested_module: module_name.map(str::to_string),
            },
            ops: None,
            opaque: Box::new(()),
            active_module_name: None,
        }
    }
}

/// Probing adapter mirroring static `vlc_tracer_load` in `src/misc/tracer.c`.
///
/// Invokes `activate` with the module's object info; on success stores `ops` and `opaque`
/// in `module` and returns `Ok(())` (`VLC_SUCCESS`), otherwise returns `Err(VlcError::Generic(_))`
/// (`VLC_EGENERIC`).
pub fn vlc_tracer_load(
    activate: &VlcTracerOpenCb,
    _forced: bool,
    module: &mut VlcTracerModule,
) -> VlcResult<()> {
    match activate(&module.obj) {
        Some((ops, opaque)) => {
            module.ops = Some(ops);
            module.opaque = opaque;
            Ok(())
        }
        None => Err(VlcError::Generic(
            "tracer module activation returned NULL operations".to_string(),
        )),
    }
}

/// Tracing interface handle mirroring `struct vlc_tracer`.
pub struct VlcTracer {
    module: VlcTracerModule,
    destroyed: bool,
}

impl VlcTracer {
    /// Creates and loads a tracer instance from a `VlcTracerRegistry`,
    /// mirroring `vlc_tracer_Create(parent, module_name)`.
    pub fn create(
        parent: Option<&str>,
        module_name: Option<&str>,
        registry: &VlcTracerRegistry,
    ) -> VlcResult<Self> {
        let mut module = VlcTracerModule::new(parent, module_name);

        for candidate in registry.ordered_candidates(module_name) {
            if vlc_tracer_load(&candidate.activate, false, &mut module).is_ok() {
                module.active_module_name = Some(candidate.name.clone());
                return Ok(Self {
                    module,
                    destroyed: false,
                });
            }
        }

        Err(VlcError::NotFound(format!(
            "no tracer module matched {:?}",
            module_name.unwrap_or("default")
        )))
    }

    /// Creates a tracer directly from pre-built operations and opaque state.
    pub fn from_parts(
        parent: Option<&str>,
        module_name: impl Into<String>,
        ops: VlcTracerOperations,
        opaque: Box<dyn Any>,
    ) -> Self {
        let name = module_name.into();
        let mut module = VlcTracerModule::new(parent, Some(&name));
        module.ops = Some(ops);
        module.opaque = opaque;
        module.active_module_name = Some(name);
        Self {
            module,
            destroyed: false,
        }
    }

    /// Emits a trace with an explicit timestamp, mirroring `vlc_tracer_TraceWithTs`.
    pub fn trace_with_ts(&mut self, ts: VlcTick, trace: &VlcTracerTrace) {
        if self.destroyed {
            return;
        }
        if let Some(ops) = self.module.ops.as_mut() {
            (ops.trace)(self.module.opaque.as_mut(), ts, trace);
        }
    }

    /// Emits a trace stamped with `vlc_tick_now()`, mirroring `vlc_tracer_Trace`.
    pub fn trace(&mut self, trace: &VlcTracerTrace) {
        self.trace_with_ts(vlc_tick_now(), trace);
    }

    /// Returns the loaded module's name, if any.
    pub fn module_name(&self) -> Option<&str> {
        self.module.active_module_name.as_deref()
    }

    /// Returns a reference to the tracer module's object metadata.
    pub fn object_info(&self) -> &VlcTracerObjectInfo {
        &self.module.obj
    }

    /// Downcasts the module's opaque state for inspection.
    pub fn opaque_ref<T: 'static>(&self) -> Option<&T> {
        self.module.opaque.downcast_ref::<T>()
    }

    /// Downcasts the module's opaque state mutably.
    pub fn opaque_mut<T: 'static>(&mut self) -> Option<&mut T> {
        self.module.opaque.downcast_mut::<T>()
    }

    /// Destroys the tracer and runs the module's `destroy` callback if present,
    /// mirroring `vlc_tracer_Destroy`.
    pub fn destroy(mut self) {
        self.destroy_inner();
    }

    fn destroy_inner(&mut self) {
        if self.destroyed {
            return;
        }
        self.destroyed = true;
        if let Some(mut ops) = self.module.ops.take() {
            if let Some(mut destroy_cb) = ops.destroy.take() {
                destroy_cb(self.module.opaque.as_mut());
            }
        }
    }
}

impl Drop for VlcTracer {
    fn drop(&mut self) {
        self.destroy_inner();
    }
}

/// Free-function wrapper mirroring `vlc_tracer_Create`.
#[allow(non_snake_case)]
pub fn vlc_tracer_Create(
    parent: Option<&str>,
    module_name: Option<&str>,
    registry: &VlcTracerRegistry,
) -> VlcResult<VlcTracer> {
    VlcTracer::create(parent, module_name, registry)
}

/// Free-function wrapper mirroring `vlc_tracer_Destroy`.
#[allow(non_snake_case)]
pub fn vlc_tracer_Destroy(tracer: VlcTracer) {
    tracer.destroy();
}

/// Free-function wrapper mirroring `vlc_tracer_TraceWithTs`.
#[allow(non_snake_case)]
pub fn vlc_tracer_TraceWithTs(tracer: &mut VlcTracer, ts: VlcTick, trace: &VlcTracerTrace) {
    tracer.trace_with_ts(ts, trace);
}

/// Free-function wrapper mirroring `vlc_tracer_Trace`.
#[allow(non_snake_case)]
pub fn vlc_tracer_Trace(tracer: &mut VlcTracer, trace: &VlcTracerTrace) {
    tracer.trace(trace);
}

/// Helper mirroring `vlc_tracer_TraceStreamPTS`.
#[allow(non_snake_case)]
pub fn vlc_tracer_TraceStreamPTS(
    tracer: &mut VlcTracer,
    trace_type: &str,
    id: &str,
    stream: &str,
    pts: VlcTick,
) {
    let trace = VlcTracerTrace::new(vec![
        VlcTracerEntry::from_string("type", trace_type),
        VlcTracerEntry::from_string("id", id),
        VlcTracerEntry::from_string("stream", stream),
        VlcTracerEntry::from_tick_ns("pts", pts),
        VlcTracerEntry::end(),
    ]);
    tracer.trace(&trace);
}

/// Helper mirroring `vlc_tracer_TraceStreamDTS`.
#[allow(non_snake_case)]
pub fn vlc_tracer_TraceStreamDTS(
    tracer: &mut VlcTracer,
    trace_type: &str,
    id: &str,
    stream: &str,
    pts: VlcTick,
    dts: VlcTick,
) {
    let trace = VlcTracerTrace::new(vec![
        VlcTracerEntry::from_string("type", trace_type),
        VlcTracerEntry::from_string("id", id),
        VlcTracerEntry::from_string("stream", stream),
        VlcTracerEntry::from_tick_ns("pts", pts),
        VlcTracerEntry::from_tick_ns("dts", dts),
        VlcTracerEntry::end(),
    ]);
    tracer.trace(&trace);
}

/// Helper mirroring `vlc_tracer_TraceEvent`.
#[allow(non_snake_case)]
pub fn vlc_tracer_TraceEvent(tracer: &mut VlcTracer, trace_type: &str, id: &str, event: &str) {
    let trace = VlcTracerTrace::new(vec![
        VlcTracerEntry::from_string("type", trace_type),
        VlcTracerEntry::from_string("id", id),
        VlcTracerEntry::from_string("event", event),
        VlcTracerEntry::end(),
    ]);
    tracer.trace(&trace);
}

/// Helper mirroring `vlc_tracer_TracePCR`.
#[allow(non_snake_case)]
pub fn vlc_tracer_TracePCR(tracer: &mut VlcTracer, trace_type: &str, id: &str, pcr: VlcTick) {
    let trace = VlcTracerTrace::new(vec![
        VlcTracerEntry::from_string("type", trace_type),
        VlcTracerEntry::from_string("id", id),
        VlcTracerEntry::from_tick_ns("pcr", pcr),
        VlcTracerEntry::end(),
    ]);
    tracer.trace(&trace);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[derive(Default)]
    struct RecordedState {
        records: Vec<(VlcTick, VlcTracerTrace)>,
        destroy_hits: Arc<AtomicUsize>,
    }

    fn make_recording_registry(destroy_counter: Arc<AtomicUsize>) -> VlcTracerRegistry {
        let mut reg = VlcTracerRegistry::new();
        reg.register("failing", 100, |_info| None);
        reg.register("memory", 50, move |_info| {
            let counter = Arc::clone(&destroy_counter);
            let ops = VlcTracerOperations::new(|opaque, ts, trace| {
                let state = opaque
                    .downcast_mut::<RecordedState>()
                    .expect("opaque must be RecordedState");
                state.records.push((ts, trace.clone()));
            })
            .with_destroy(move |opaque| {
                let state = opaque
                    .downcast_mut::<RecordedState>()
                    .expect("opaque must be RecordedState");
                state.destroy_hits.fetch_add(1, Ordering::SeqCst);
            });
            let state = RecordedState {
                records: Vec::new(),
                destroy_hits: counter,
            };
            Some((ops, Box::new(state)))
        });
        reg
    }

    #[test]
    fn create_trace_and_destroy_lifecycle() {
        let destroy_counter = Arc::new(AtomicUsize::new(0));
        let registry = make_recording_registry(Arc::clone(&destroy_counter));

        // Default probing skips higher-priority failing module and activates "memory".
        let mut tracer = vlc_tracer_Create(Some("libvlc"), None, &registry)
            .expect("memory tracer module should load");
        assert_eq!(tracer.module_name(), Some("memory"));
        assert_eq!(tracer.object_info().object_type, "tracer");
        assert_eq!(tracer.object_info().parent.as_deref(), Some("libvlc"));

        let trace = VlcTracerTrace::new(vec![
            VlcTracerEntry::from_string("type", "RENDER"),
            VlcTracerEntry::from_int("frames", 42),
            VlcTracerEntry::from_unsigned("bytes", 1024),
            VlcTracerEntry::from_double("fps", 59.94),
            VlcTracerEntry::end(),
            VlcTracerEntry::from_int("ignored_after_end", 99),
        ]);
        vlc_tracer_TraceWithTs(&mut tracer, vlc_tick_from_ms(250), &trace);

        let state = tracer
            .opaque_ref::<RecordedState>()
            .expect("recorded state present");
        assert_eq!(state.records.len(), 1);
        assert_eq!(state.records[0].0, 250_000);
        assert_eq!(state.records[0].1.entries.len(), 4);
        assert_eq!(
            state.records[0].1.entries[3].value.value_type(),
            VlcTracerValueType::Double
        );

        vlc_tracer_Destroy(tracer);
        assert_eq!(destroy_counter.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn missing_or_failing_module_returns_not_found() {
        let destroy_counter = Arc::new(AtomicUsize::new(0));
        let registry = make_recording_registry(destroy_counter);

        let err = vlc_tracer_Create(None, Some("nonexistent"), &registry)
            .err()
            .expect("unknown module must fail");
        assert!(matches!(err, VlcError::NotFound(_)));

        let err_fail = vlc_tracer_Create(None, Some("failing"), &registry)
            .err()
            .expect("failing probe must return error");
        assert!(matches!(err_fail, VlcError::NotFound(_)));
    }

    #[test]
    fn helper_trace_functions_emit_expected_fields() {
        let destroy_counter = Arc::new(AtomicUsize::new(0));
        let registry = make_recording_registry(destroy_counter);
        let mut tracer = vlc_tracer_Create(None, Some("memory"), &registry).unwrap();

        vlc_tracer_TraceStreamPTS(&mut tracer, "STREAM", "dec0", "video/0", vlc_tick_from_sec(2));
        vlc_tracer_TraceStreamDTS(
            &mut tracer,
            "STREAM",
            "dec0",
            "video/0",
            vlc_tick_from_ms(2040),
            vlc_tick_from_ms(2000),
        );
        vlc_tracer_TraceEvent(&mut tracer, "DEMUX", "demux0", "START");
        vlc_tracer_TracePCR(&mut tracer, "CLOCK", "main", vlc_tick_from_sec(1));

        let state = tracer.opaque_ref::<RecordedState>().unwrap();
        assert_eq!(state.records.len(), 4);
        assert!(state.records.iter().all(|(ts, _)| *ts >= VLC_TICK_0));

        // Verify nanosecond conversion on PTS (2s -> 2_000_000_000 ns)
        assert_eq!(
            state.records[0].1.entries[3],
            VlcTracerEntry::from_int("pts", 2_000_000_000)
        );
        // Verify DTS on second trace
        assert_eq!(
            state.records[1].1.entries[4],
            VlcTracerEntry::from_int("dts", 2_000_000_000)
        );
        // Verify event field
        assert_eq!(
            state.records[2].1.entries[2],
            VlcTracerEntry::from_string("event", "START")
        );
        // Verify PCR field
        assert_eq!(
            state.records[3].1.entries[2],
            VlcTracerEntry::from_int("pcr", 1_000_000_000)
        );
    }
}
