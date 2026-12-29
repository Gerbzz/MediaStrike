//! Pure-Rust port of `videolan/vlc` `src/misc/objects.c` (`vlc_object_t` handling).
//!
//! Upstream provenance: `videolan/vlc` `src/misc/objects.c`
//! Copyright (C) 2004-2008 VLC authors and VideoLAN
//! Copyright (C) 2006-2010 Rémi Denis-Courmont
//! Authors: Samuel Hocevar <sam@zoy.org>
//!
//! Licensed under the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version (`LGPL-2.1-or-later`), or
//! `GPL-2.0-or-later` where applicable.

use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Log priority levels used by `vlc_object_vaLog` / `vlc_object_Log`.
pub const VLC_MSG_INFO: i32 = 0;
pub const VLC_MSG_ERR: i32 = 1;
pub const VLC_MSG_WARN: i32 = 2;
pub const VLC_MSG_DBG: i32 = 3;

/// Structured log event emitted by [`vlc_object_vaLog`] and [`vlc_object_Log`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLogEntry {
    pub prio: i32,
    pub object_type: String,
    pub module: String,
    pub file: String,
    pub line: u32,
    pub func: String,
    pub message: String,
}

/// Callback-backed logger handle attached to a [`VlcObject`] (`struct vlc_logger *`).
#[derive(Clone)]
pub struct VlcLogger {
    sink: Arc<dyn Fn(&VlcLogEntry) + Send + Sync>,
}

impl VlcLogger {
    /// Creates a new logger forwarding entries to `sink`.
    pub fn new<F>(sink: F) -> Self
    where
        F: Fn(&VlcLogEntry) + Send + Sync + 'static,
    {
        Self {
            sink: Arc::new(sink),
        }
    }

    /// Creates a logger that records every emitted [`VlcLogEntry`] into `buffer`.
    pub fn buffered(buffer: Arc<Mutex<Vec<VlcLogEntry>>>) -> Self {
        Self::new(move |entry| {
            let mut guard = buffer.lock().unwrap_or_else(|e| e.into_inner());
            guard.push(entry.clone());
        })
    }

    /// Dispatches a log entry through this logger (`vlc_vaLog`).
    pub fn log(&self, entry: &VlcLogEntry) {
        (self.sink)(entry);
    }
}

impl fmt::Debug for VlcLogger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcLogger").finish_non_exhaustive()
    }
}

/// Tracer handle attached to a root LibVLC instance (`struct vlc_tracer`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcTracer {
    pub name: String,
}

impl VlcTracer {
    /// Creates a named tracer instance.
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }
}

/// Opaque handle representing a resource tied to a [`VlcObject`] (`struct vlc_res`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcObjectResource {
    pub tag: String,
}

/// Private LibVLC internals associated with each [`VlcObject`] (`vlc_object_internals_t`).
#[derive(Debug)]
pub struct VlcObjectInternals {
    /// Parent object, or `None` for a root `libvlc_int_t` instance.
    pub parent: Option<Arc<VlcObject>>,
    /// Human-readable object type name (`typename`), `None` if unspecified.
    pub typename: Option<String>,
    /// Object variables table (`var_root`) guarded by its own lock (`var_lock`).
    pub var_root: Mutex<HashMap<String, VlcValue>>,
    /// Module-scoped resources (`resources`); must be empty before `vlc_object_deinit`.
    pub resources: Mutex<Vec<VlcObjectResource>>,
    /// Optional tracer on the root instance (`libvlc_priv(vlc)->tracer`).
    pub tracer: Mutex<Option<VlcTracer>>,
    /// Tracks whether `vlc_object_deinit` has run on this object.
    deinitialized: AtomicBool,
}

impl Default for VlcObjectInternals {
    fn default() -> Self {
        Self {
            parent: None,
            typename: None,
            var_root: Mutex::new(HashMap::new()),
            resources: Mutex::new(Vec::new()),
            tracer: Mutex::new(None),
            deinitialized: AtomicBool::new(false),
        }
    }
}

/// Common VLC object header (`struct vlc_object_t`).
#[derive(Debug, Default)]
pub struct VlcObject {
    /// Inherited logger handle (`obj->logger`).
    pub logger: Option<VlcLogger>,
    /// Private object internals (`obj->priv`).
    priv_data: VlcObjectInternals,
    /// Interaction suppression flag inherited from `parent->no_interact`.
    pub no_interact: bool,
    /// Module probe force flag (`obj->force`).
    pub force: bool,
}

impl VlcObject {
    /// Creates an uninitialized [`VlcObject`] suitable for passing to [`vlc_object_init`].
    pub fn new_uninit() -> Self {
        Self::default()
    }

    /// Returns a reference to the object's private internals (`vlc_internals(obj)`).
    pub fn internals(&self) -> &VlcObjectInternals {
        &self.priv_data
    }

    /// Returns `true` if [`vlc_object_deinit`] has already been called on this object.
    pub fn is_deinitialized(&self) -> bool {
        self.priv_data.deinitialized.load(Ordering::Acquire)
    }

    /// Attaches or clears the tracer stored on this object (typically on the root instance).
    pub fn set_tracer(&self, tracer: Option<VlcTracer>) {
        let mut guard = self
            .priv_data
            .tracer
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        *guard = tracer;
    }

    /// Inserts or updates a variable on this object (`var_Set*`).
    pub fn set_var(&self, name: impl Into<String>, value: VlcValue) {
        let mut vars = self
            .priv_data
            .var_root
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        vars.insert(name.into(), value);
    }

    /// Looks up a variable on this object (`var_Get*`).
    pub fn get_var(&self, name: &str) -> Option<VlcValue> {
        let vars = self
            .priv_data
            .var_root
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        vars.get(name).cloned()
    }

    /// Returns the number of live variables currently attached to this object.
    pub fn var_count(&self) -> usize {
        let vars = self
            .priv_data
            .var_root
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        vars.len()
    }

    /// Attaches a tracked resource tag to this object.
    pub fn push_resource(&self, tag: impl Into<String>) {
        let mut resources = self
            .priv_data
            .resources
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        resources.push(VlcObjectResource { tag: tag.into() });
    }

    /// Releases all tracked resource tags on this object.
    pub fn clear_resources(&self) {
        let mut resources = self
            .priv_data
            .resources
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        resources.clear();
    }
}

/// Initializes a [`VlcObject`] with an optional `parent` and `typename` (`vlc_object_init`).
///
/// Mirrors `src/misc/objects.c::vlc_object_init`:
/// - Initializes `priv->parent`, `priv->typename`, `priv->var_root`, `priv->var_lock`,
///   and `priv->resources`.
/// - Resets `obj->force` to `false`.
/// - Inherits `logger` and `no_interact` from `parent` when `Some`, or sets them to
///   `None` / `false` when `None`.
pub fn vlc_object_init(
    obj: &mut VlcObject,
    parent: Option<Arc<VlcObject>>,
    typename: Option<&str>,
) -> VlcResult<()> {
    let (logger, no_interact) = match parent.as_ref() {
        Some(p) => (p.logger.clone(), p.no_interact),
        None => (None, false),
    };

    obj.priv_data = VlcObjectInternals {
        parent,
        typename: typename.map(str::to_owned),
        var_root: Mutex::new(HashMap::new()),
        resources: Mutex::new(Vec::new()),
        tracer: Mutex::new(None),
        deinitialized: AtomicBool::new(false),
    };
    obj.force = false;
    obj.logger = logger;
    obj.no_interact = no_interact;

    Ok(())
}

/// Allocates and initializes a custom-sized VLC object (`vlc_custom_create`).
///
/// Returns [`VlcError::InvalidArg`] if `length < std::mem::size_of::<VlcObject>()`.
pub fn vlc_custom_create(
    parent: Option<Arc<VlcObject>>,
    length: usize,
    typename: Option<&str>,
) -> VlcResult<Arc<VlcObject>> {
    let min_len = std::mem::size_of::<VlcObject>();
    if length < min_len {
        return Err(VlcError::InvalidArg(format!(
            "object length {length} is smaller than VlcObject ({min_len} bytes)"
        )));
    }

    let mut obj = VlcObject::default();
    vlc_object_init(&mut obj, parent, typename)?;
    Ok(Arc::new(obj))
}

/// Allocates and initializes a generic VLC object (`vlc_object_create`).
///
/// Calls [`vlc_custom_create`] with `typename = Some("generic")`.
pub fn vlc_object_create(
    p_this: Option<Arc<VlcObject>>,
    i_size: usize,
) -> VlcResult<Arc<VlcObject>> {
    vlc_custom_create(p_this, i_size, Some("generic"))
}

/// Returns the object's type name (`vlc_object_typename`).
pub fn vlc_object_typename(obj: &VlcObject) -> Option<&str> {
    obj.internals().typename.as_deref()
}

/// Returns the parent of `obj`, or `None` if `obj` is a root object (`vlc_object_parent`).
pub fn vlc_object_parent(obj: &VlcObject) -> Option<Arc<VlcObject>> {
    obj.internals().parent.clone()
}

/// Walks up the parent chain to return the root LibVLC instance (`vlc_object_instance`).
pub fn vlc_object_instance(obj: &Arc<VlcObject>) -> Arc<VlcObject> {
    let mut cur = Arc::clone(obj);
    while let Some(parent) = vlc_object_parent(&cur) {
        cur = parent;
    }
    cur
}

/// Returns the tracer attached to the root LibVLC instance of `obj` (`vlc_object_get_tracer`).
pub fn vlc_object_get_tracer(obj: &Arc<VlcObject>) -> Option<VlcTracer> {
    let vlc = vlc_object_instance(obj);
    let guard = vlc
        .internals()
        .tracer
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    guard.clone()
}

/// Deinitializes a [`VlcObject`] and destroys all associated variables (`vlc_object_deinit`).
///
/// Panics if any object resources remain unreleased, matching upstream
/// `assert(priv->resources == NULL)`.
pub fn vlc_object_deinit(obj: &VlcObject) {
    let priv_data = obj.internals();
    {
        let resources = priv_data
            .resources
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        assert!(
            resources.is_empty(),
            "vlc_object_deinit called with {} unreleased resource(s)",
            resources.len()
        );
    }

    // Destroy the associated variables (`var_DestroyAll(obj)`).
    {
        let mut vars = priv_data
            .var_root
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        vars.clear();
    }

    priv_data.deinitialized.store(true, Ordering::Release);
}

/// Deinitializes and drops a [`VlcObject`] (`vlc_object_delete`).
pub fn vlc_object_delete(obj: Arc<VlcObject>) {
    vlc_object_deinit(&obj);
    drop(obj);
}

/// Formats and emits a log message for `obj` (`vlc_object_vaLog`).
///
/// If `obj` is `None`, this is a no-op. If the object's typename is `None`,
/// `"generic"` is used.
pub fn vlc_object_vaLog(
    obj: Option<&VlcObject>,
    prio: i32,
    module: &str,
    file: &str,
    line: u32,
    func: &str,
    args: fmt::Arguments<'_>,
) {
    let Some(obj) = obj else {
        return;
    };

    let typename = vlc_object_typename(obj).unwrap_or("generic");

    if let Some(ref logger) = obj.logger {
        let entry = VlcLogEntry {
            prio,
            object_type: typename.to_owned(),
            module: module.to_owned(),
            file: file.to_owned(),
            line,
            func: func.to_owned(),
            message: args.to_string(),
        };
        logger.log(&entry);
    }
}

/// Convenience wrapper for [`vlc_object_vaLog`] (`vlc_object_Log`).
pub fn vlc_object_Log(
    obj: Option<&VlcObject>,
    prio: i32,
    module: &str,
    file: &str,
    line: u32,
    func: &str,
    args: fmt::Arguments<'_>,
) {
    vlc_object_vaLog(obj, prio, module, file, line, func, args);
}

/// Lists the children of `obj` into `tab` up to `max` entries (`vlc_list_children`).
///
/// In upstream VLC 4.0 `src/misc/objects.c`, `vlc_children_foreach` is an empty
/// no-op macro (`while (((void)(pos), (void)(priv), 0))`), so this returns `0`
/// and leaves `tab` untouched.
pub fn vlc_list_children(
    obj: &VlcObject,
    tab: &mut Vec<Arc<VlcObject>>,
    max: usize,
) -> usize {
    let _priv_data = obj.internals();
    let _ = (tab, max);
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::size_of;

    #[test]
    fn init_create_inheritance_and_typename() {
        let log_buf = Arc::new(Mutex::new(Vec::new()));
        let mut root = VlcObject::new_uninit();
        vlc_object_init(&mut root, None, Some("libvlc")).expect("root init");
        root.logger = Some(VlcLogger::buffered(Arc::clone(&log_buf)));
        root.no_interact = true;
        root.force = true;
        let root = Arc::new(root);

        let child = vlc_object_create(Some(Arc::clone(&root)), size_of::<VlcObject>())
            .expect("generic child create");
        assert_eq!(vlc_object_typename(&child), Some("generic"));
        assert!(child.no_interact);
        assert!(!child.force);
        assert!(child.logger.is_some());
        assert!(Arc::ptr_eq(
            &vlc_object_parent(&child).expect("child has parent"),
            &root
        ));

        let custom = vlc_custom_create(
            Some(Arc::clone(&child)),
            size_of::<VlcObject>() + 32,
            Some("audio output"),
        )
        .expect("custom child create");
        assert_eq!(vlc_object_typename(&custom), Some("audio output"));
        assert!(Arc::ptr_eq(&vlc_object_instance(&custom), &root));

        assert!(vlc_custom_create(None, 0, Some("bad")).is_err());
    }

    #[test]
    fn tracer_lookup_and_variable_deinit() {
        let root = vlc_custom_create(None, size_of::<VlcObject>(), Some("libvlc"))
            .expect("root create");
        root.set_tracer(Some(VlcTracer::new("json-tracer")));

        let mid = vlc_object_create(Some(Arc::clone(&root)), size_of::<VlcObject>())
            .expect("mid create");
        let leaf = vlc_object_create(Some(Arc::clone(&mid)), size_of::<VlcObject>())
            .expect("leaf create");

        let tracer = vlc_object_get_tracer(&leaf).expect("tracer from root");
        assert_eq!(tracer.name, "json-tracer");

        leaf.set_var("volume", VlcValue::Int(256));
        leaf.set_var("mute", VlcValue::Bool(false));
        assert_eq!(leaf.var_count(), 2);

        vlc_object_deinit(&leaf);
        assert_eq!(leaf.var_count(), 0);
        assert!(leaf.is_deinitialized());

        vlc_object_delete(mid);
        vlc_object_delete(root);
    }

    #[test]
    fn log_defaults_none_typename_and_ignores_none_object() {
        let log_buf = Arc::new(Mutex::new(Vec::new()));
        let mut obj = VlcObject::new_uninit();
        vlc_object_init(&mut obj, None, None).expect("init with None typename");
        obj.logger = Some(VlcLogger::buffered(Arc::clone(&log_buf)));

        vlc_object_Log(
            None,
            VLC_MSG_ERR,
            "core",
            "objects.c",
            151,
            "vlc_object_vaLog",
            format_args!("should be ignored"),
        );
        vlc_object_Log(
            Some(&obj),
            VLC_MSG_DBG,
            "core",
            "objects.c",
            157,
            "vlc_object_vaLog",
            format_args!("hello {}", 42),
        );

        let entries = log_buf.lock().expect("log lock");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].object_type, "generic");
        assert_eq!(entries[0].prio, VLC_MSG_DBG);
        assert_eq!(entries[0].message, "hello 42");
    }

    #[test]
    fn list_children_matches_vlc4_empty_tree() {
        let root = vlc_object_create(None, size_of::<VlcObject>()).expect("root create");
        let _child = vlc_object_create(Some(Arc::clone(&root)), size_of::<VlcObject>())
            .expect("child create");

        let mut tab = Vec::new();
        let count = vlc_list_children(&root, &mut tab, 16);
        assert_eq!(count, 0);
        assert!(tab.is_empty());
    }
}
