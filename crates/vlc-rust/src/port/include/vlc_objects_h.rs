//! Pure-Rust port of `videolan/vlc` `include/vlc_objects.h`.
//!
//! Upstream source: `include/vlc_objects.h` (`vlc_object_t` definition and
//! manipulation methods, object tree lifecycle, and `objres` FILO allocations).
//!
//! License: LGPL-2.1-or-later (preserving upstream VLC provenance:
//! Copyright (C) 2002-2008 VLC authors and VideoLAN, Samuel Hocevar).

use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock, Weak};

use crate::prelude::*;

/// Standard VLC object type name for generic objects.
pub const VLC_OBJECT_TYPENAME_DEFAULT: &str = "generic";
/// Standard VLC object type name for the root `libvlc_int_t` instance.
pub const VLC_OBJECT_TYPENAME_LIBVLC: &str = "libvlc";
/// Standard VLC object type name for `audio_output_t` objects.
pub const VLC_OBJECT_TYPENAME_AOUT: &str = "audio output";
/// Standard VLC object type name for `vout_thread_t` objects.
pub const VLC_OBJECT_TYPENAME_VOUT: &str = "video output";
/// Variable key queried by `vlc_object_get_name` (`var_GetString(obj, "module-name")`).
pub const VLC_VAR_MODULE_NAME: &str = "module-name";

static NEXT_OBJ_ID: AtomicU64 = AtomicU64::new(1);
static NEXT_RES_ID: AtomicU64 = AtomicU64::new(1);

/// Opaque logger handle (`struct vlc_logger`).
#[derive(Debug, Default)]
pub struct VlcLogger {
    name: String,
    messages: Mutex<Vec<String>>,
}

impl VlcLogger {
    /// Creates a new logger sink with the given label.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            messages: Mutex::new(Vec::new()),
        }
    }

    /// Returns the logger's configured name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Records a log line in this logger.
    pub fn log(&self, message: impl Into<String>) {
        if let Ok(mut guard) = self.messages.lock() {
            guard.push(message.into());
        }
    }

    /// Returns a snapshot of recorded log lines.
    pub fn messages(&self) -> Vec<String> {
        self.messages
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }
}

/// Opaque tracer handle (`struct vlc_tracer`).
#[derive(Debug, Default)]
pub struct VlcTracer {
    name: String,
    events: Mutex<Vec<String>>,
}

impl VlcTracer {
    /// Creates a new tracer with the given identifier.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            events: Mutex::new(Vec::new()),
        }
    }

    /// Returns the tracer's identifier.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Records a trace event string.
    pub fn trace(&self, event: impl Into<String>) {
        if let Ok(mut guard) = self.events.lock() {
            guard.push(event.into());
        }
    }

    /// Returns a snapshot of recorded trace events.
    pub fn events(&self) -> Vec<String> {
        self.events
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }
}

/// Zero-sized marker type corresponding to `struct vlc_object_marker` used in
/// C11 `_Generic` `VLC_OBJECT(x)` type-safety checks.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct VlcObjectMarker;

/// Unique identifier for an object-tied resource allocation (`objres`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ObjResId(u64);

impl ObjResId {
    fn next() -> Self {
        Self(NEXT_RES_ID.fetch_add(1, Ordering::Relaxed))
    }

    /// Returns the raw numeric identifier.
    pub const fn raw(self) -> u64 {
        self.0
    }
}

enum ObjResPayload {
    Bytes(Arc<Mutex<Option<Vec<u8>>>>),
    Str(Arc<Mutex<Option<String>>>),
    Cleanup(Option<Box<dyn FnOnce() + Send>>),
}

struct ObjResEntry {
    id: ObjResId,
    payload: ObjResPayload,
}

impl ObjResEntry {
    fn release(&mut self) {
        match &mut self.payload {
            ObjResPayload::Bytes(slot) => {
                if let Ok(mut guard) = slot.lock() {
                    *guard = None;
                }
            }
            ObjResPayload::Str(slot) => {
                if let Ok(mut guard) = slot.lock() {
                    *guard = None;
                }
            }
            ObjResPayload::Cleanup(hook) => {
                if let Some(f) = hook.take() {
                    f();
                }
            }
        }
    }
}

impl fmt::Debug for ObjResEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = match &self.payload {
            ObjResPayload::Bytes(_) => "Bytes",
            ObjResPayload::Str(_) => "Str",
            ObjResPayload::Cleanup(_) => "Cleanup",
        };
        f.debug_struct("ObjResEntry")
            .field("id", &self.id)
            .field("kind", &kind)
            .finish()
    }
}

/// Safe handle to byte memory allocated with `vlc_obj_malloc` or `vlc_obj_calloc`.
///
/// The backing buffer is automatically released in FILO order when the owning
/// `VlcObject` is deleted, or earlier if passed to `vlc_obj_free`.
#[derive(Debug, Clone)]
pub struct ObjResBytes {
    id: ObjResId,
    data: Arc<Mutex<Option<Vec<u8>>>>,
}

impl ObjResBytes {
    /// Returns the resource identifier for `vlc_obj_free`.
    pub const fn id(&self) -> ObjResId {
        self.id
    }

    /// Returns `true` if the resource is still live (not yet freed).
    pub fn is_alive(&self) -> bool {
        self.data
            .lock()
            .map(|guard| guard.is_some())
            .unwrap_or(false)
    }

    /// Executes `f` with an immutable slice of the allocated bytes if still live.
    pub fn with_bytes<R>(&self, f: impl FnOnce(&[u8]) -> R) -> Option<R> {
        let guard = self.data.lock().ok()?;
        guard.as_deref().map(f)
    }

    /// Executes `f` with a mutable slice of the allocated bytes if still live.
    pub fn with_bytes_mut<R>(&self, f: impl FnOnce(&mut [u8]) -> R) -> Option<R> {
        let mut guard = self.data.lock().ok()?;
        guard.as_deref_mut().map(f)
    }
}

impl From<&ObjResBytes> for ObjResId {
    fn from(value: &ObjResBytes) -> Self {
        value.id
    }
}

impl From<ObjResBytes> for ObjResId {
    fn from(value: ObjResBytes) -> Self {
        value.id
    }
}

/// Safe handle to a duplicated string allocated with `vlc_obj_strdup`.
///
/// The backing string is automatically released in FILO order when the owning
/// `VlcObject` is deleted, or earlier if passed to `vlc_obj_free`.
#[derive(Debug, Clone)]
pub struct ObjResString {
    id: ObjResId,
    text: Arc<Mutex<Option<String>>>,
}

impl ObjResString {
    /// Returns the resource identifier for `vlc_obj_free`.
    pub const fn id(&self) -> ObjResId {
        self.id
    }

    /// Returns `true` if the string allocation is still live.
    pub fn is_alive(&self) -> bool {
        self.text
            .lock()
            .map(|guard| guard.is_some())
            .unwrap_or(false)
    }

    /// Clones the underlying string if still live.
    pub fn to_string_if_alive(&self) -> Option<String> {
        let guard = self.text.lock().ok()?;
        guard.clone()
    }
}

impl From<&ObjResString> for ObjResId {
    fn from(value: &ObjResString) -> Self {
        value.id
    }
}

impl From<ObjResString> for ObjResId {
    fn from(value: ObjResString) -> Self {
        value.id
    }
}

/// Private core state maintained for each VLC object (`struct vlc_object_internals`).
#[derive(Debug)]
pub struct VlcObjectInternals {
    id: u64,
    typename: String,
    parent: Option<VlcObject>,
    children: Vec<Weak<VlcObjectInner>>,
    tracer: Option<Arc<VlcTracer>>,
    variables: HashMap<String, VlcValue>,
    resources: Vec<ObjResEntry>,
    deleted: bool,
}

impl VlcObjectInternals {
    fn new(typename: impl Into<String>, parent: Option<VlcObject>) -> Self {
        Self {
            id: NEXT_OBJ_ID.fetch_add(1, Ordering::Relaxed),
            typename: typename.into(),
            parent,
            children: Vec::new(),
            tracer: None,
            variables: HashMap::new(),
            resources: Vec::new(),
            deleted: false,
        }
    }
}

/// Shared inner representation of `struct vlc_object_t`.
#[derive(Debug)]
struct VlcObjectInner {
    logger: RwLock<Option<Arc<VlcLogger>>>,
    no_interact: AtomicBool,
    force: AtomicBool,
    hold_count: AtomicUsize,
    internals: Mutex<VlcObjectInternals>,
}

impl Drop for VlcObjectInner {
    fn drop(&mut self) {
        if let Ok(internals) = self.internals.get_mut() {
            // Release remaining object resources in strict FILO (first-in, last-out) order.
            while let Some(mut entry) = internals.resources.pop() {
                entry.release();
            }
            internals.deleted = true;
        }
    }
}

/// Common VLC object handle (`struct vlc_object_t`).
///
/// Mirrors the public properties (`logger`, `no_interact`, `force`) and
/// core-maintained private internals (`VlcObjectInternals`) of `vlc_object_t`.
#[derive(Debug, Clone)]
pub struct VlcObject {
    inner: Arc<VlcObjectInner>,
}

impl VlcObject {
    /// Creates a detached root `VlcObject` with the given type name.
    pub fn new_root(typename: impl Into<String>) -> Self {
        let inner = Arc::new(VlcObjectInner {
            logger: RwLock::new(None),
            no_interact: AtomicBool::new(false),
            force: AtomicBool::new(false),
            hold_count: AtomicUsize::new(1),
            internals: Mutex::new(VlcObjectInternals::new(typename, None)),
        });
        Self { inner }
    }

    /// Returns the internal numeric object ID.
    pub fn id(&self) -> u64 {
        self.inner
            .internals
            .lock()
            .map(|g| g.id)
            .unwrap_or(0)
    }

    /// Returns the object's `no_interact` flag.
    pub fn no_interact(&self) -> bool {
        self.inner.no_interact.load(Ordering::Acquire)
    }

    /// Sets the object's `no_interact` flag.
    pub fn set_no_interact(&self, value: bool) {
        self.inner.no_interact.store(value, Ordering::Release);
    }

    /// Returns the module probe `force` flag.
    pub fn force(&self) -> bool {
        self.inner.force.load(Ordering::Acquire)
    }

    /// Sets the module probe `force` flag.
    pub fn set_force(&self, value: bool) {
        self.inner.force.store(value, Ordering::Release);
    }

    /// Returns the logger attached to this object, if any.
    pub fn logger(&self) -> Option<Arc<VlcLogger>> {
        self.inner
            .logger
            .read()
            .ok()
            .and_then(|g| g.clone())
    }

    /// Attaches or clears the logger for this object.
    pub fn set_logger(&self, logger: Option<Arc<VlcLogger>>) {
        if let Ok(mut guard) = self.inner.logger.write() {
            *guard = logger;
        }
    }

    /// Attaches or clears a `VlcTracer` on this object.
    pub fn set_tracer(&self, tracer: Option<Arc<VlcTracer>>) {
        if let Ok(mut guard) = self.inner.internals.lock() {
            guard.tracer = tracer;
        }
    }

    /// Sets a typed object variable on this object.
    pub fn set_var(&self, name: impl Into<String>, value: VlcValue) {
        if let Ok(mut guard) = self.inner.internals.lock() {
            guard.variables.insert(name.into(), value);
        }
    }

    /// Reads a typed object variable from this object.
    pub fn get_var(&self, name: &str) -> Option<VlcValue> {
        self.inner
            .internals
            .lock()
            .ok()
            .and_then(|guard| guard.variables.get(name).cloned())
    }

    /// Sets the bound `"module-name"` variable on this object.
    pub fn set_module_name(&self, module_name: impl Into<String>) {
        self.set_var(VLC_VAR_MODULE_NAME, VlcValue::String(module_name.into()));
    }

    /// Returns the current compatibility hold count (`vout_Hold`/`aout_Hold`).
    pub fn hold_count(&self) -> usize {
        self.inner.hold_count.load(Ordering::Acquire)
    }

    /// Returns `true` if `vlc_object_delete` has been called on this object.
    pub fn is_deleted(&self) -> bool {
        self.inner
            .internals
            .lock()
            .map(|g| g.deleted)
            .unwrap_or(true)
    }

    /// Returns `true` if two `VlcObject` handles refer to the same underlying object.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

/// Type-safe cast trait mirroring the `VLC_OBJECT(x)` macro / template.
///
/// Any compound VLC type containing an embedded `VlcObject` implements this
/// trait so generic functions can operate uniformly on `&impl AsVlcObject`.
pub trait AsVlcObject {
    /// Returns a reference to the embedded `VlcObject`.
    fn as_vlc_object(&self) -> &VlcObject;

    /// Returns a zero-sized `VlcObjectMarker` validating embedded object layout.
    fn object_marker(&self) -> VlcObjectMarker {
        VlcObjectMarker
    }
}

impl AsVlcObject for VlcObject {
    fn as_vlc_object(&self) -> &VlcObject {
        self
    }
}

/// Type-safe `VlcObject` cast function mirroring `VLC_OBJECT(x)`.
pub fn vlc_object_cast<T: AsVlcObject + ?Sized>(obj: &T) -> &VlcObject {
    obj.as_vlc_object()
}

/// Root LibVLC instance object (`struct libvlc_int_t`).
#[derive(Debug, Clone)]
pub struct LibVlcInt {
    pub obj: VlcObject,
}

impl LibVlcInt {
    /// Creates a new root `libvlc_int_t` object.
    pub fn new() -> Self {
        Self {
            obj: VlcObject::new_root(VLC_OBJECT_TYPENAME_LIBVLC),
        }
    }
}

impl Default for LibVlcInt {
    fn default() -> Self {
        Self::new()
    }
}

impl AsVlcObject for LibVlcInt {
    fn as_vlc_object(&self) -> &VlcObject {
        &self.obj
    }
}

/// Backward-compatibility handle for `vout_thread_t` (`"video output"`).
#[derive(Debug, Clone)]
pub struct VoutThread {
    pub obj: VlcObject,
}

impl VoutThread {
    /// Creates a new `"video output"` child object under `parent`.
    pub fn create(parent: Option<&impl AsVlcObject>) -> VlcResult<Self> {
        let obj = vlc_object_create(parent, VLC_OBJECT_TYPENAME_VOUT)?;
        Ok(Self { obj })
    }
}

impl AsVlcObject for VoutThread {
    fn as_vlc_object(&self) -> &VlcObject {
        &self.obj
    }
}

/// Backward-compatibility handle for `audio_output_t` (`"audio output"`).
#[derive(Debug, Clone)]
pub struct AudioOutput {
    pub obj: VlcObject,
}

impl AudioOutput {
    /// Creates a new `"audio output"` child object under `parent`.
    pub fn create(parent: Option<&impl AsVlcObject>) -> VlcResult<Self> {
        let obj = vlc_object_create(parent, VLC_OBJECT_TYPENAME_AOUT)?;
        Ok(Self { obj })
    }
}

impl AsVlcObject for AudioOutput {
    fn as_vlc_object(&self) -> &VlcObject {
        &self.obj
    }
}

/// Allocates and initializes a VLC object (`vlc_object_create`).
///
/// If `parent` is `Some`, the created object inherits the parent's logger (if
/// present) and is registered as a child of `parent`. Returns `Err(VlcError::NoObj)`
/// if `parent` has already been deleted.
pub fn vlc_object_create<P: AsVlcObject + ?Sized>(
    parent: Option<&P>,
    typename: &str,
) -> VlcResult<VlcObject> {
    let parent_obj = parent.map(|p| p.as_vlc_object().clone());
    let inherited_logger = parent_obj.as_ref().and_then(|p| p.logger());

    if let Some(ref p) = parent_obj {
        if p.is_deleted() {
            return Err(VlcError::NoObj);
        }
    }

    let resolved_name = if typename.is_empty() {
        VLC_OBJECT_TYPENAME_DEFAULT
    } else {
        typename
    };

    let child = VlcObject {
        inner: Arc::new(VlcObjectInner {
            logger: RwLock::new(inherited_logger),
            no_interact: AtomicBool::new(false),
            force: AtomicBool::new(false),
            hold_count: AtomicUsize::new(1),
            internals: Mutex::new(VlcObjectInternals::new(resolved_name, parent_obj.clone())),
        }),
    };

    if let Some(p) = parent_obj {
        let mut guard = p
            .inner
            .internals
            .lock()
            .map_err(|_| VlcError::Generic("parent internals lock poisoned".into()))?;
        if guard.deleted {
            return Err(VlcError::NoObj);
        }
        guard.children.push(Arc::downgrade(&child.inner));
    }

    Ok(child)
}

/// Drops the strong reference / deletes an object (`vlc_object_delete`).
///
/// Releases all object-tied resources (`objres`) in FILO (first-in, last-out)
/// order, marks the object as deleted, and detaches it from its parent's
/// child list.
pub fn vlc_object_delete<T: AsVlcObject + ?Sized>(obj: &T) {
    let vlc_obj = obj.as_vlc_object();
    let (mut resources, parent) = {
        let Ok(mut guard) = vlc_obj.inner.internals.lock() else {
            return;
        };
        guard.deleted = true;
        let resources = std::mem::take(&mut guard.resources);
        let parent = guard.parent.clone();
        (resources, parent)
    };

    // Free resources in first-in, last-out order outside the object lock.
    while let Some(mut entry) = resources.pop() {
        entry.release();
    }

    if let Some(p) = parent {
        if let Ok(mut p_guard) = p.inner.internals.lock() {
            p_guard.children.retain(|weak| {
                weak.upgrade()
                    .is_some_and(|arc| !Arc::ptr_eq(&arc, &vlc_obj.inner) && !is_inner_deleted(&arc))
            });
        }
    }
}

fn is_inner_deleted(inner: &VlcObjectInner) -> bool {
    inner
        .internals
        .lock()
        .map(|g| g.deleted)
        .unwrap_or(true)
}

/// Lists active child objects of `obj` (`vlc_list_children`).
pub fn vlc_list_children<T: AsVlcObject + ?Sized>(obj: &T) -> Vec<VlcObject> {
    let vlc_obj = obj.as_vlc_object();
    let Ok(mut guard) = vlc_obj.inner.internals.lock() else {
        return Vec::new();
    };

    let mut live = Vec::with_capacity(guard.children.len());
    guard.children.retain(|weak| {
        if let Some(arc) = weak.upgrade() {
            if !is_inner_deleted(&arc) {
                live.push(VlcObject { inner: arc });
                true
            } else {
                false
            }
        } else {
            false
        }
    });
    live
}

/// Populates `out` with up to `max` active children of `obj` and returns the
/// total number of active children, matching C `vlc_list_children(obj, tab, max)`.
pub fn vlc_list_children_into<T: AsVlcObject + ?Sized>(
    obj: &T,
    out: &mut Vec<VlcObject>,
    max: usize,
) -> usize {
    let children = vlc_list_children(obj);
    let total = children.len();
    out.extend(children.into_iter().take(max));
    total
}

/// Returns the object type name (`vlc_object_typename`).
pub fn vlc_object_typename<T: AsVlcObject + ?Sized>(obj: &T) -> String {
    obj.as_vlc_object()
        .inner
        .internals
        .lock()
        .map(|g| g.typename.clone())
        .unwrap_or_else(|_| VLC_OBJECT_TYPENAME_DEFAULT.to_string())
}

/// Gets the parent of an object (`vlc_object_parent`), or `None` if root.
pub fn vlc_object_parent<T: AsVlcObject + ?Sized>(obj: &T) -> Option<VlcObject> {
    obj.as_vlc_object()
        .inner
        .internals
        .lock()
        .ok()
        .and_then(|g| g.parent.clone())
}

/// Returns the logger of `obj` (`vlc_object_logger`).
pub fn vlc_object_logger<T: AsVlcObject + ?Sized>(obj: &T) -> Option<Arc<VlcLogger>> {
    obj.as_vlc_object().logger()
}

/// Gets the tracer of a VLC instance from an object (`vlc_object_get_tracer`).
///
/// Walks upward from `obj` through its parents until a tracer is found or
/// the root `libvlc_int_t` instance is reached.
pub fn vlc_object_get_tracer<T: AsVlcObject + ?Sized>(obj: &T) -> Option<Arc<VlcTracer>> {
    let mut current = Some(obj.as_vlc_object().clone());
    while let Some(cur) = current {
        let (tracer, parent) = match cur.inner.internals.lock() {
            Ok(g) => (g.tracer.clone(), g.parent.clone()),
            Err(_) => return None,
        };
        if tracer.is_some() {
            return tracer;
        }
        current = parent;
    }
    None
}

/// Tries to get the name of the module bound to `obj` (`vlc_object_get_name`).
pub fn vlc_object_get_name<T: AsVlcObject + ?Sized>(obj: &T) -> Option<String> {
    match obj.as_vlc_object().get_var(VLC_VAR_MODULE_NAME) {
        Some(VlcValue::String(name)) => Some(name),
        _ => None,
    }
}

/// Searches `obj` and its subtree for an object bound to module `name`
/// (`vlc_object_find_name`).
pub fn vlc_object_find_name<T: AsVlcObject + ?Sized>(obj: &T, name: &str) -> Option<VlcObject> {
    let root = obj.as_vlc_object();
    if vlc_object_get_name(root).as_deref() == Some(name) {
        return Some(root.clone());
    }
    for child in vlc_list_children(root) {
        if let Some(found) = vlc_object_find_name(&child, name) {
            return Some(found);
        }
    }
    None
}

/// Walks up the parent chain to return the root `LibVlcInt` instance
/// (`vlc_object_instance`).
pub fn vlc_object_instance<T: AsVlcObject + ?Sized>(obj: &T) -> LibVlcInt {
    let mut parent = obj.as_vlc_object().clone();
    while let Some(next_parent) = vlc_object_parent(&parent) {
        parent = next_parent;
    }
    LibVlcInt { obj: parent }
}

/// Increments the hold reference count of a `VoutThread` (`vout_Hold`).
pub fn vout_hold(vout: &VoutThread) -> VoutThread {
    vout.obj.inner.hold_count.fetch_add(1, Ordering::AcqRel);
    vout.clone()
}

/// Decrements the hold reference count of a `VoutThread` (`vout_Release`).
pub fn vout_release(vout: &VoutThread) {
    release_hold_count(&vout.obj);
}

/// Increments the hold reference count of an `AudioOutput` (`aout_Hold`).
pub fn aout_hold(aout: &AudioOutput) -> AudioOutput {
    aout.obj.inner.hold_count.fetch_add(1, Ordering::AcqRel);
    aout.clone()
}

/// Decrements the hold reference count of an `AudioOutput` (`aout_Release`).
pub fn aout_release(aout: &AudioOutput) {
    release_hold_count(&aout.obj);
}

fn release_hold_count(obj: &VlcObject) {
    let _ = obj
        .inner
        .hold_count
        .fetch_update(Ordering::AcqRel, Ordering::Acquire, |c| {
            Some(c.saturating_sub(1))
        });
}

/// Deprecated backward-compatibility hold (`vlc_object_hold`).
///
/// Dispatches to `aout_hold` when `vlc_object_typename(o) == "audio output"`
/// and `vout_hold` when `vlc_object_typename(o) == "video output"`.
pub fn vlc_object_hold<T: AsVlcObject + ?Sized>(obj: &T) -> VlcObject {
    let vlc_obj = obj.as_vlc_object();
    let tn = vlc_object_typename(vlc_obj);
    if tn == VLC_OBJECT_TYPENAME_AOUT || tn == VLC_OBJECT_TYPENAME_VOUT {
        vlc_obj.inner.hold_count.fetch_add(1, Ordering::AcqRel);
    }
    vlc_obj.clone()
}

/// Backward-compatibility release (`vlc_object_release`).
///
/// Dispatches to `aout_release` when `vlc_object_typename(o) == "audio output"`
/// and `vout_release` when `vlc_object_typename(o) == "video output"`.
pub fn vlc_object_release<T: AsVlcObject + ?Sized>(obj: &T) {
    let vlc_obj = obj.as_vlc_object();
    let tn = vlc_object_typename(vlc_obj);
    if tn == VLC_OBJECT_TYPENAME_AOUT || tn == VLC_OBJECT_TYPENAME_VOUT {
        release_hold_count(vlc_obj);
    }
}

/// Allocates memory tied to `obj` (`vlc_obj_malloc`).
///
/// The allocation is automatically freed in FILO order when `obj` is deleted,
/// or earlier via `vlc_obj_free`.
pub fn vlc_obj_malloc<T: AsVlcObject + ?Sized>(obj: &T, size: usize) -> VlcResult<ObjResBytes> {
    alloc_obj_bytes(obj.as_vlc_object(), size)
}

/// Allocates a zero-initialized table tied to `obj` (`vlc_obj_calloc`).
///
/// Checks `nmemb * size` for arithmetic overflow, returning `Err(VlcError::NoMem)`
/// if it overflows `usize`.
pub fn vlc_obj_calloc<T: AsVlcObject + ?Sized>(
    obj: &T,
    nmemb: usize,
    size: usize,
) -> VlcResult<ObjResBytes> {
    let total = nmemb.checked_mul(size).ok_or(VlcError::NoMem)?;
    alloc_obj_bytes(obj.as_vlc_object(), total)
}

fn alloc_obj_bytes(obj: &VlcObject, total: usize) -> VlcResult<ObjResBytes> {
    let mut buf = Vec::new();
    buf.try_reserve_exact(total).map_err(|_| VlcError::NoMem)?;
    buf.resize(total, 0);

    let id = ObjResId::next();
    let shared = Arc::new(Mutex::new(Some(buf)));
    let entry = ObjResEntry {
        id,
        payload: ObjResPayload::Bytes(Arc::clone(&shared)),
    };

    register_obj_resource(obj, entry)?;
    Ok(ObjResBytes { id, data: shared })
}

/// Duplicates a string tied to `obj` (`vlc_obj_strdup`).
pub fn vlc_obj_strdup<T: AsVlcObject + ?Sized>(obj: &T, s: &str) -> VlcResult<ObjResString> {
    let id = ObjResId::next();
    let shared = Arc::new(Mutex::new(Some(s.to_owned())));
    let entry = ObjResEntry {
        id,
        payload: ObjResPayload::Str(Arc::clone(&shared)),
    };

    register_obj_resource(obj.as_vlc_object(), entry)?;
    Ok(ObjResString { id, text: shared })
}

/// Registers a custom cleanup closure tied to `obj` in its FILO `objres` stack.
pub fn vlc_obj_add_cleanup<T: AsVlcObject + ?Sized>(
    obj: &T,
    cleanup: impl FnOnce() + Send + 'static,
) -> VlcResult<ObjResId> {
    let id = ObjResId::next();
    let entry = ObjResEntry {
        id,
        payload: ObjResPayload::Cleanup(Some(Box::new(cleanup))),
    };
    register_obj_resource(obj.as_vlc_object(), entry)?;
    Ok(id)
}

fn register_obj_resource(obj: &VlcObject, mut entry: ObjResEntry) -> VlcResult<()> {
    let mut guard = obj
        .inner
        .internals
        .lock()
        .map_err(|_| VlcError::Generic("object internals lock poisoned".into()))?;
    if guard.deleted {
        drop(guard);
        entry.release();
        return Err(VlcError::NoObj);
    }
    guard.resources.push(entry);
    Ok(())
}

/// Manually frees a resource previously allocated on `obj` (`vlc_obj_free`).
///
/// Returns `true` if the resource was found and freed, or `false` if it was
/// already freed or belonged to a different object.
pub fn vlc_obj_free<T: AsVlcObject + ?Sized>(obj: &T, res_id: impl Into<ObjResId>) -> bool {
    let target = res_id.into();
    let vlc_obj = obj.as_vlc_object();
    let removed = {
        let Ok(mut guard) = vlc_obj.inner.internals.lock() else {
            return false;
        };
        guard
            .resources
            .iter()
            .rposition(|entry| entry.id == target)
            .map(|idx| guard.resources.remove(idx))
    };

    if let Some(mut entry) = removed {
        entry.release();
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_object_tree_instance_logger_and_tracer() {
        let root = LibVlcInt::new();
        let logger = Arc::new(VlcLogger::new("main-log"));
        let tracer = Arc::new(VlcTracer::new("main-trace"));
        root.obj.set_logger(Some(Arc::clone(&logger)));
        root.obj.set_tracer(Some(Arc::clone(&tracer)));

        let child = vlc_object_create(Some(&root), "input").expect("child creation");
        let grandchild = vlc_object_create(Some(&child), "demux").expect("grandchild creation");

        assert_eq!(vlc_object_typename(&root), VLC_OBJECT_TYPENAME_LIBVLC);
        assert_eq!(vlc_object_typename(&child), "input");
        assert_eq!(vlc_object_typename(&grandchild), "demux");

        assert!(vlc_object_parent(&root).is_none());
        assert!(vlc_object_parent(&grandchild).unwrap().ptr_eq(&child));
        assert!(vlc_object_instance(&grandchild).obj.ptr_eq(&root.obj));

        assert_eq!(
            vlc_object_logger(&grandchild).unwrap().name(),
            "main-log"
        );
        assert_eq!(
            vlc_object_get_tracer(&grandchild).unwrap().name(),
            "main-trace"
        );

        let child2 = vlc_object_create(Some(&root), "playlist").expect("child2 creation");
        let mut subset = Vec::new();
        let total = vlc_list_children_into(&root, &mut subset, 1);
        assert_eq!(total, 2);
        assert_eq!(subset.len(), 1);

        vlc_object_delete(&child2);
        let remaining = vlc_list_children(&root);
        assert_eq!(remaining.len(), 1);
        assert!(remaining[0].ptr_eq(&child));
    }

    #[test]
    fn test_objres_filo_release_and_manual_free() {
        let root = LibVlcInt::new();
        let obj = vlc_object_create(Some(&root), "filter").expect("create filter");

        let order = Arc::new(Mutex::new(Vec::<u32>::new()));
        let make_hook = |n: u32, log: Arc<Mutex<Vec<u32>>>| {
            move || {
                log.lock().unwrap().push(n);
            }
        };

        let _h1 = vlc_obj_add_cleanup(&obj, make_hook(1, Arc::clone(&order))).unwrap();
        let buf = vlc_obj_malloc(&obj, 16).unwrap();
        let table = vlc_obj_calloc(&obj, 4, 8).unwrap();
        let h2 = vlc_obj_add_cleanup(&obj, make_hook(2, Arc::clone(&order))).unwrap();
        let s = vlc_obj_strdup(&obj, "vlc-rust").unwrap();
        let _h3 = vlc_obj_add_cleanup(&obj, make_hook(3, Arc::clone(&order))).unwrap();

        assert_eq!(
            table.with_bytes(|b| (b.len(), b.iter().all(|&x| x == 0))),
            Some((32, true))
        );
        assert_eq!(s.to_string_if_alive().as_deref(), Some("vlc-rust"));

        // Overflow check in vlc_obj_calloc
        assert_eq!(
            vlc_obj_calloc(&obj, usize::MAX, 2).unwrap_err(),
            VlcError::NoMem
        );

        // Manual free releases #2 immediately and removes it from FILO teardown
        assert!(vlc_obj_free(&obj, h2));
        assert!(!vlc_obj_free(&obj, h2));
        assert_eq!(*order.lock().unwrap(), vec![2]);

        // Deleting object releases remaining resources in FILO order: 3 then 1
        vlc_object_delete(&obj);
        assert_eq!(*order.lock().unwrap(), vec![2, 3, 1]);
        assert!(!buf.is_alive());
        assert!(!table.is_alive());
        assert!(!s.is_alive());

        // Creating or allocating on a deleted object fails cleanly
        assert_eq!(
            vlc_object_create(Some(&obj), "sub").unwrap_err(),
            VlcError::NoObj
        );
        assert_eq!(vlc_obj_malloc(&obj, 4).unwrap_err(), VlcError::NoObj);
    }

    #[test]
    fn test_hold_release_and_find_name() {
        let root = LibVlcInt::new();
        let aout = AudioOutput::create(Some(&root)).unwrap();
        let vout = VoutThread::create(Some(&root)).unwrap();
        let generic = vlc_object_create(Some(&root), "demux").unwrap();

        aout.obj.set_module_name("pulse");
        vout.obj.set_module_name("gl");

        assert_eq!(vlc_object_get_name(&aout).as_deref(), Some("pulse"));
        assert!(vlc_object_find_name(&root, "gl").unwrap().ptr_eq(&vout.obj));
        assert!(vlc_object_find_name(&root, "missing").is_none());

        assert_eq!(aout.obj.hold_count(), 1);
        let held_aout = vlc_object_hold(&aout);
        assert_eq!(held_aout.hold_count(), 2);
        let _held_aout2 = aout_hold(&aout);
        assert_eq!(aout.obj.hold_count(), 3);
        vlc_object_release(&aout);
        aout_release(&aout);
        assert_eq!(aout.obj.hold_count(), 1);

        let _held_vout = vout_hold(&vout);
        assert_eq!(vout.obj.hold_count(), 2);
        vlc_object_release(&vout);
        assert_eq!(vout.obj.hold_count(), 1);

        // Generic objects ignore hold/release counts
        let _ = vlc_object_hold(&generic);
        assert_eq!(generic.hold_count(), 1);
        vlc_object_release(&generic);
        assert_eq!(generic.hold_count(), 1);
    }

    #[test]
    fn test_vlc_object_cast_and_flags() {
        let root = LibVlcInt::new();
        let as_obj = vlc_object_cast(&root);
        as_obj.set_no_interact(true);
        as_obj.set_force(true);

        let cloned = as_obj.clone();
        assert!(cloned.no_interact());
        assert!(cloned.force());
        assert_eq!(as_obj.object_marker(), VlcObjectMarker);
    }
}
