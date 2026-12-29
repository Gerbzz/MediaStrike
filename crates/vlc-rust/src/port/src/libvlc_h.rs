//! Pure-Rust port of `videolan/vlc` `src/libvlc.h`.
//!
//! Internal libvlc generic/misc declarations: OS-specific initialization,
//! thread/trace setup, logging preinit/init, exit handler registration,
//! VLC object lifecycle and LIFO object resource management, private LibVLC
//! instance state (`libvlc_priv_t`), playlist/interface helpers, and option
//! variable parsing.
//!
//! Upstream provenance: `videolan/vlc` `src/libvlc.h`
//! Copyright (C) 1999-2002 VLC authors and VideoLAN
//! Copyright (C) 2006-2007 Rémi Denis-Courmont
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).

use std::any::Any;
use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Upstream VLC changeset identifier (`extern const char psz_vlc_changeset[]`).
pub const PSZ_VLC_CHANGESET: &str = "4.0.0-dev-mediastrike-rust";

/// Typed variable stored on a `VlcObject` (`variable_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcVariable {
    pub name: String,
    pub value: VlcValue,
    pub trusted: bool,
}

/// Source location trace record produced by `vlc_trace` / `vlc_backtrace`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceRecord {
    pub function: String,
    pub file: String,
    pub line: u32,
}

impl fmt::Display for TraceRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({}:{})", self.function, self.file, self.line)
    }
}

/// Internal logger state (`vlc_logger_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcLogger {
    pub preinitialized: bool,
    pub initialized: bool,
    pub entries: Vec<String>,
}

impl VlcLogger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn log(&mut self, msg: impl Into<String>) {
        self.entries.push(msg.into());
    }
}

/// Tracer subsystem state (`vlc_tracer_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcTracer {
    pub enabled: bool,
    pub traces: Vec<TraceRecord>,
}

impl VlcTracer {
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            traces: Vec::new(),
        }
    }

    pub fn record(&mut self, rec: TraceRecord) {
        if self.enabled {
            self.traces.push(rec);
        }
    }
}

/// Type-erased object resource with an optional release callback (`vlc_objres_*`).
pub struct VlcObjRes {
    payload: Option<Box<dyn Any + Send>>,
    release: Option<Box<dyn FnOnce(Box<dyn Any + Send>) + Send>>,
}

impl fmt::Debug for VlcObjRes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcObjRes")
            .field("has_payload", &self.payload.is_some())
            .field("has_release", &self.release.is_some())
            .finish()
    }
}

impl VlcObjRes {
    /// Allocates a new typed object resource (`vlc_objres_new`).
    pub fn new<T: Any + Send + 'static>(
        data: T,
        release: Option<Box<dyn FnOnce(T) + Send>>,
    ) -> Self {
        let wrapped_release = release.map(|cb| {
            let boxed: Box<dyn FnOnce(Box<dyn Any + Send>) + Send> = Box::new(move |any_box| {
                if let Ok(typed) = any_box.downcast::<T>() {
                    cb(*typed);
                }
            });
            boxed
        });
        Self {
            payload: Some(Box::new(data)),
            release: wrapped_release,
        }
    }

    /// Returns a shared reference to the underlying typed resource if it matches `T`.
    pub fn downcast_ref<T: Any + Send + 'static>(&self) -> Option<&T> {
        self.payload.as_deref().and_then(|p| p.downcast_ref::<T>())
    }

    /// Releases the resource immediately using its registered callback.
    pub fn release(mut self) {
        self.release_inner();
    }

    fn release_inner(&mut self) {
        if let Some(payload) = self.payload.take() {
            if let Some(cb) = self.release.take() {
                cb(payload);
            }
        }
    }
}

impl Drop for VlcObjRes {
    fn drop(&mut self) {
        self.release_inner();
    }
}

/// Core VLC object metadata and resource stack (`vlc_object_t`).
#[derive(Debug)]
pub struct VlcObject {
    pub type_name: &'static str,
    pub parent_type: Option<&'static str>,
    pub initialized: bool,
    pub extra_size: usize,
    pub variables: HashMap<String, VlcVariable>,
    resources: Vec<VlcObjRes>,
}

impl Default for VlcObject {
    fn default() -> Self {
        Self {
            type_name: "",
            parent_type: None,
            initialized: false,
            extra_size: 0,
            variables: HashMap::new(),
            resources: Vec::new(),
        }
    }
}

impl VlcObject {
    pub fn new(type_name: &'static str) -> Self {
        Self {
            type_name,
            parent_type: None,
            initialized: !type_name.is_empty(),
            extra_size: 0,
            variables: HashMap::new(),
            resources: Vec::new(),
        }
    }

    pub fn resource_count(&self) -> usize {
        self.resources.len()
    }
}

/// Exit callback type for `VlcExit`.
pub type ExitHandler = Box<dyn FnOnce() + Send>;

#[derive(Default)]
struct ExitState {
    handler: Option<ExitHandler>,
    triggered: bool,
}

/// LibVLC exit event handling (`vlc_exit_t`).
pub struct VlcExit {
    lock: Mutex<ExitState>,
}

impl Default for VlcExit {
    fn default() -> Self {
        Self {
            lock: Mutex::new(ExitState::default()),
        }
    }
}

impl fmt::Debug for VlcExit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        f.debug_struct("VlcExit")
            .field("has_handler", &guard.handler.is_some())
            .field("triggered", &guard.triggered)
            .finish()
    }
}

impl VlcExit {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_handler(&self, handler: ExitHandler) {
        let mut guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        guard.handler = Some(handler);
        guard.triggered = false;
    }

    pub fn has_handler(&self) -> bool {
        let guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        guard.handler.is_some()
    }

    pub fn is_triggered(&self) -> bool {
        let guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        guard.triggered
    }

    /// Triggers the registered exit handler (if any) outside the lock.
    pub fn trigger(&self) -> bool {
        let handler = {
            let mut guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
            guard.triggered = true;
            guard.handler.take()
        };
        if let Some(cb) = handler {
            cb();
            true
        } else {
            false
        }
    }
}

/// Public LibVLC instance handle (`libvlc_int_t`).
#[derive(Debug)]
pub struct LibvlcInt {
    pub obj: VlcObject,
    pub args: Vec<String>,
    pub system_configured: bool,
    pub threads_configured: bool,
    pub logger: VlcLogger,
}

impl Default for LibvlcInt {
    fn default() -> Self {
        Self {
            obj: VlcObject::new("libvlc"),
            args: Vec::new(),
            system_configured: false,
            threads_configured: false,
            logger: VlcLogger::new(),
        }
    }
}

/// VLM singleton handle (`vlm_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlmInstance {
    pub active_medias: usize,
}

/// Dialog provider singleton (`vlc_dialog_provider`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcDialogProvider {
    pub active: bool,
}

/// Memory keystore singleton (`vlc_keystore`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcKeystore {
    pub entries: HashMap<String, String>,
}

/// Hotkeys actions handler (`vlc_actions_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcActions {
    pub bindings: HashMap<String, String>,
}

/// Interface thread descriptor (`intf_thread_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntfThread {
    pub module_name: String,
    pub active: bool,
}

/// Playlist entry inserted via `intf_insert_item`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistItem {
    pub mrl: String,
    pub options: Vec<String>,
    pub flags: u32,
}

/// Main playlist singleton (`vlc_playlist_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcPlaylist {
    pub items: Vec<PlaylistItem>,
}

/// Media source provider singleton (`vlc_media_source_provider_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMediaSourceProvider {
    pub sources: Vec<String>,
}

/// Media library singleton (`struct vlc_medialibrary_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMediaLibrary {
    pub initialized: bool,
}

/// Singleton objects protected by `libvlc_priv_t::lock`.
#[derive(Debug, Default)]
pub struct LibvlcSingletons {
    pub p_vlm: Option<VlmInstance>,
    pub p_dialog_provider: Option<VlcDialogProvider>,
    pub p_memory_keystore: Option<VlcKeystore>,
    pub interfaces: Vec<IntfThread>,
    pub main_playlist: Option<Arc<Mutex<VlcPlaylist>>>,
    pub media_source_provider: Option<VlcMediaSourceProvider>,
    pub actions: Option<VlcActions>,
    pub p_media_library: Option<VlcMediaLibrary>,
    pub tracer: Option<VlcTracer>,
}

/// Private LibVLC instance data (`libvlc_priv_t`).
#[derive(Debug)]
pub struct LibvlcPriv {
    pub public_data: LibvlcInt,
    pub lock: Mutex<LibvlcSingletons>,
    pub exit: VlcExit,
}

impl Default for LibvlcPriv {
    fn default() -> Self {
        Self::new()
    }
}

impl LibvlcPriv {
    pub fn new() -> Self {
        Self {
            public_data: LibvlcInt::default(),
            lock: Mutex::new(LibvlcSingletons::default()),
            exit: VlcExit::new(),
        }
    }

    pub fn public(&self) -> &LibvlcInt {
        &self.public_data
    }

    pub fn public_mut(&mut self) -> &mut LibvlcInt {
        &mut self.public_data
    }
}

/// Safe counterpart of `libvlc_priv(libvlc_int_t *libvlc)`.
pub fn libvlc_priv(instance: &LibvlcPriv) -> &LibvlcPriv {
    instance
}

/// Mutable counterpart of `libvlc_priv(libvlc_int_t *libvlc)`.
pub fn libvlc_priv_mut(instance: &mut LibvlcPriv) -> &mut LibvlcPriv {
    instance
}

/// OS-specific early initialization (`system_Init`).
pub fn system_init() -> bool {
    true
}

/// OS-specific argument configuration (`system_Configure`).
pub fn system_configure(libvlc: &mut LibvlcInt, args: &[&str]) -> VlcResult<()> {
    libvlc.args = args.iter().map(|s| (*s).to_string()).collect();
    libvlc.system_configured = true;
    Ok(())
}

/// OS-specific teardown (`system_End`, used on Windows / OS/2).
pub fn system_end() {}

/// Formats a CPU & object diagnostic summary (`vlc_CPU_dump`).
pub fn vlc_cpu_dump(obj: &VlcObject) -> String {
    format!(
        "object={} arch={} os={} ptr_bits={} endian={}",
        if obj.type_name.is_empty() {
            "<unnamed>"
        } else {
            obj.type_name
        },
        std::env::consts::ARCH,
        std::env::consts::OS,
        usize::BITS,
        if cfg!(target_endian = "little") {
            "little"
        } else {
            "big"
        }
    )
}

/// Threads subsystem setup (`vlc_threads_setup`).
pub fn vlc_threads_setup(libvlc: &mut LibvlcInt) {
    libvlc.threads_configured = true;
}

/// Records a trace location (`vlc_trace`).
pub fn vlc_trace(func: &str, file: &str, line: u32) -> TraceRecord {
    TraceRecord {
        function: func.to_string(),
        file: file.to_string(),
        line,
    }
}

/// Captures a trace record at the call site (`vlc_backtrace`).
#[allow(unused_macros)]
macro_rules! vlc_backtrace {
    () => {
        vlc_trace(module_path!(), file!(), line!())
    };
}

/// Preinitializes logging on `LibvlcInt` (`vlc_LogPreinit`).
pub fn vlc_log_preinit(libvlc: &mut LibvlcInt) -> VlcResult<()> {
    libvlc.logger.preinitialized = true;
    Ok(())
}

/// Completes logging initialization on `LibvlcInt` (`vlc_LogInit`).
pub fn vlc_log_init(libvlc: &mut LibvlcInt) {
    libvlc.logger.preinitialized = true;
    libvlc.logger.initialized = true;
}

/// Initializes a `VlcExit` instance (`vlc_ExitInit`).
pub fn vlc_exit_init(exit: &mut VlcExit) {
    let mut guard = exit.lock.lock().unwrap_or_else(|e| e.into_inner());
    guard.handler = None;
    guard.triggered = false;
}

/// Initializes a VLC object (`vlc_object_init`).
///
/// Mirrors the C contract: `type_name` must be a non-empty `'static` string
/// literal so it remains valid across object teardown and log queues.
pub fn vlc_object_init(
    obj: &mut VlcObject,
    parent: Option<&VlcObject>,
    type_name: &'static str,
) -> VlcResult<()> {
    if type_name.is_empty() {
        return Err(VlcError::InvalidArg(
            "object type_name must not be empty".to_string(),
        ));
    }
    obj.type_name = type_name;
    obj.parent_type = parent.map(|p| p.type_name);
    obj.initialized = true;
    Ok(())
}

/// Deinitializes a VLC object and releases all attached resources in reverse order
/// (`vlc_object_deinit`).
pub fn vlc_object_deinit(obj: &mut VlcObject) {
    vlc_objres_clear(obj);
    obj.variables.clear();
    obj.initialized = false;
}

/// Creates and initializes a custom VLC object (`vlc_custom_create`).
pub fn vlc_custom_create(
    parent: Option<&VlcObject>,
    extra_size: usize,
    type_name: &'static str,
) -> VlcResult<VlcObject> {
    let mut obj = VlcObject {
        extra_size,
        ..VlcObject::default()
    };
    vlc_object_init(&mut obj, parent, type_name)?;
    Ok(obj)
}

/// Allocates an object resource with a release callback (`vlc_objres_new`).
pub fn vlc_objres_new<T: Any + Send + 'static>(
    data: T,
    release: Option<Box<dyn FnOnce(T) + Send>>,
) -> VlcObjRes {
    VlcObjRes::new(data, release)
}

/// Pushes an object resource onto the object's LIFO resource stack (`vlc_objres_push`).
pub fn vlc_objres_push(obj: &mut VlcObject, res: VlcObjRes) {
    obj.resources.push(res);
}

/// Releases all resources of an object in reverse (LIFO) order (`vlc_objres_clear`).
pub fn vlc_objres_clear(obj: &mut VlcObject) {
    while let Some(res) = obj.resources.pop() {
        res.release();
    }
}

/// Explicitly removes and releases the first matching object resource (`vlc_objres_remove`).
pub fn vlc_objres_remove<F>(obj: &mut VlcObject, mut matcher: F) -> bool
where
    F: FnMut(&VlcObjRes) -> bool,
{
    if let Some(idx) = obj.resources.iter().rposition(|r| matcher(r)) {
        let res = obj.resources.remove(idx);
        res.release();
        true
    } else {
        false
    }
}

/// Inserts a playlist item via the LibVLC instance (`intf_InsertItem`).
pub fn intf_insert_item(
    libvlc: &mut LibvlcPriv,
    mrl: &str,
    options: &[&str],
    flags: u32,
) -> VlcResult<usize> {
    if mrl.trim().is_empty() {
        return Err(VlcError::InvalidArg("MRL must not be empty".to_string()));
    }
    let playlist_arc = {
        let mut singletons = libvlc.lock.lock().unwrap_or_else(|e| e.into_inner());
        singletons
            .main_playlist
            .get_or_insert_with(|| Arc::new(Mutex::new(VlcPlaylist::default())))
            .clone()
    };
    let mut playlist = playlist_arc.lock().unwrap_or_else(|e| e.into_inner());
    let index = playlist.items.len();
    playlist.items.push(PlaylistItem {
        mrl: mrl.to_string(),
        options: options.iter().map(|s| (*s).to_string()).collect(),
        flags,
    });
    Ok(index)
}

/// Destroys all interfaces attached to the LibVLC instance (`intf_DestroyAll`).
pub fn intf_destroy_all(libvlc: &mut LibvlcPriv) {
    let mut singletons = libvlc.lock.lock().unwrap_or_else(|e| e.into_inner());
    for intf in &mut singletons.interfaces {
        intf.active = false;
    }
    singletons.interfaces.clear();
}

/// Returns the main playlist handle from the LibVLC instance (`libvlc_GetMainPlaylist`).
pub fn libvlc_get_main_playlist(libvlc: &LibvlcPriv) -> Option<Arc<Mutex<VlcPlaylist>>> {
    let singletons = libvlc.lock.lock().unwrap_or_else(|e| e.into_inner());
    singletons.main_playlist.clone()
}

/// Parses an option string (`:key=value`, `--key=value`, `:no-key`, `key`) and
/// stores the resulting variable on `obj` (`var_OptionParse`).
pub fn var_option_parse(
    obj: &mut VlcObject,
    option: &str,
    trusted: bool,
) -> VlcResult<VlcVariable> {
    let trimmed = option.trim();
    let stripped = trimmed
        .strip_prefix("--")
        .or_else(|| trimmed.strip_prefix(':'))
        .unwrap_or(trimmed);

    if stripped.is_empty() {
        return Err(VlcError::InvalidArg("empty option string".to_string()));
    }

    let (name, value) = if let Some((raw_key, raw_val)) = stripped.split_once('=') {
        let key = raw_key.trim();
        if key.is_empty() {
            return Err(VlcError::InvalidArg(format!(
                "missing option key in {option:?}"
            )));
        }
        (key.to_string(), parse_option_value(raw_val.trim()))
    } else if let Some(negated) = stripped.strip_prefix("no-") {
        if negated.is_empty() {
            return Err(VlcError::InvalidArg(format!(
                "missing negated option key in {option:?}"
            )));
        }
        (negated.to_string(), VlcValue::Bool(false))
    } else {
        (stripped.to_string(), VlcValue::Bool(true))
    };

    let var = VlcVariable {
        name: name.clone(),
        value,
        trusted,
    };
    obj.variables.insert(name, var.clone());
    Ok(var)
}

fn parse_option_value(raw: &str) -> VlcValue {
    let unquoted = if (raw.starts_with('"') && raw.ends_with('"') && raw.len() >= 2)
        || (raw.starts_with('\'') && raw.ends_with('\'') && raw.len() >= 2)
    {
        return VlcValue::String(raw[1..raw.len() - 1].to_string());
    } else {
        raw
    };

    if unquoted.eq_ignore_ascii_case("true") {
        VlcValue::Bool(true)
    } else if unquoted.eq_ignore_ascii_case("false") {
        VlcValue::Bool(false)
    } else if let Ok(i) = unquoted.parse::<i64>() {
        VlcValue::Int(i)
    } else if let Ok(f) = unquoted.parse::<f32>() {
        VlcValue::Float(f)
    } else {
        VlcValue::String(unquoted.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn test_object_lifecycle_and_lifo_objres() {
        let root = vlc_custom_create(None, 0, "libvlc").expect("root object");
        let mut child = vlc_custom_create(Some(&root), 64, "decoder").expect("child object");
        assert!(child.initialized);
        assert_eq!(child.parent_type, Some("libvlc"));
        assert_eq!(child.extra_size, 64);

        let order = Arc::new(Mutex::new(Vec::new()));
        let order_a = Arc::clone(&order);
        let order_b = Arc::clone(&order);
        let order_c = Arc::clone(&order);

        vlc_objres_push(
            &mut child,
            vlc_objres_new(1u32, Some(Box::new(move |v| order_a.lock().unwrap().push(v)))),
        );
        vlc_objres_push(
            &mut child,
            vlc_objres_new(2u32, Some(Box::new(move |v| order_b.lock().unwrap().push(v)))),
        );
        vlc_objres_push(
            &mut child,
            vlc_objres_new(3u32, Some(Box::new(move |v| order_c.lock().unwrap().push(v)))),
        );

        let removed = vlc_objres_remove(&mut child, |res| res.downcast_ref::<u32>() == Some(&2));
        assert!(removed);
        assert_eq!(child.resource_count(), 2);

        vlc_object_deinit(&mut child);
        assert!(!child.initialized);
        assert_eq!(child.resource_count(), 0);
        // 2 removed explicitly first, then 3 then 1 released in LIFO order.
        assert_eq!(*order.lock().unwrap(), vec![2, 3, 1]);
    }

    #[test]
    fn test_exit_handler_and_init_reset() {
        let mut exit = VlcExit::new();
        let fired = Arc::new(AtomicBool::new(false));
        let fired_clone = Arc::clone(&fired);

        exit.set_handler(Box::new(move || {
            fired_clone.store(true, Ordering::SeqCst);
        }));
        assert!(exit.has_handler());

        vlc_exit_init(&mut exit);
        assert!(!exit.has_handler());
        assert!(!exit.trigger());
        assert!(!fired.load(Ordering::SeqCst));

        let fired_clone2 = Arc::clone(&fired);
        exit.set_handler(Box::new(move || {
            fired_clone2.store(true, Ordering::SeqCst);
        }));
        assert!(exit.trigger());
        assert!(exit.is_triggered());
        assert!(fired.load(Ordering::SeqCst));
    }

    #[test]
    fn test_libvlc_priv_playlist_and_interfaces() {
        let mut priv_inst = LibvlcPriv::new();
        assert!(system_init());
        system_configure(libvlc_priv_mut(&mut priv_inst).public_mut(), &["--verbose=2"]).unwrap();
        vlc_threads_setup(priv_inst.public_mut());
        vlc_log_preinit(priv_inst.public_mut()).unwrap();
        vlc_log_init(priv_inst.public_mut());

        assert!(priv_inst.public().system_configured);
        assert!(priv_inst.public().threads_configured);
        assert!(priv_inst.public().logger.initialized);
        assert!(libvlc_get_main_playlist(&priv_inst).is_none());

        let idx = intf_insert_item(&mut priv_inst, "file:///sample.mkv", &[":no-audio"], 1).unwrap();
        assert_eq!(idx, 0);
        let playlist = libvlc_get_main_playlist(&priv_inst).expect("playlist created");
        assert_eq!(playlist.lock().unwrap().items.len(), 1);

        {
            let mut singletons = priv_inst.lock.lock().unwrap();
            singletons.interfaces.push(IntfThread {
                module_name: "qt".to_string(),
                active: true,
            });
        }
        intf_destroy_all(&mut priv_inst);
        assert!(priv_inst.lock.lock().unwrap().interfaces.is_empty());
    }

    #[test]
    fn test_var_option_parse_variants() {
        let mut obj = VlcObject::new("input");

        let v1 = var_option_parse(&mut obj, ":no-video", true).unwrap();
        assert_eq!(v1.name, "video");
        assert_eq!(v1.value, VlcValue::Bool(false));

        let v2 = var_option_parse(&mut obj, "--network-caching=1500", false).unwrap();
        assert_eq!(v2.name, "network-caching");
        assert_eq!(v2.value, VlcValue::Int(1500));
        assert!(!v2.trusted);

        let v3 = var_option_parse(&mut obj, ":sub-file=\"subs.srt\"", true).unwrap();
        assert_eq!(v3.name, "sub-file");
        assert_eq!(v3.value, VlcValue::String("subs.srt".to_string()));

        assert!(var_option_parse(&mut obj, "   ", true).is_err());
        assert_eq!(obj.variables.len(), 3);
    }

    #[test]
    fn test_cpu_dump_and_trace() {
        let obj = VlcObject::new("libvlc");
        let dump = vlc_cpu_dump(&obj);
        assert!(dump.contains("object=libvlc"));
        let tr = vlc_trace("test_fn", "libvlc_h.rs", 42);
        assert_eq!(tr.to_string(), "test_fn (libvlc_h.rs:42)");
        let bt = vlc_backtrace!();
        assert!(bt.line > 0);
        assert!(!bt.file.is_empty());
    }
}
