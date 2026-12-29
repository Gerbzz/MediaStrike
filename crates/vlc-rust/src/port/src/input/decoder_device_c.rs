//! Pure-Rust port of `videolan/vlc` `src/input/decoder_device.c`.
//!
//! Upstream provenance:
//! - Source: `src/input/decoder_device.c` (and declarations in `include/vlc_codec.h`
//!   and `include/vlc_picture.h`)
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Implements hardware decoder device creation, reference-counted lifetime management
//! (`vlc_decoder_device_*`), and video context management (`vlc_video_context_*`).

use std::any::Any;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::prelude::*;

/// Atomic reference counter mirroring VLC's `vlc_atomic_rc_t`.
#[derive(Debug)]
pub struct VlcAtomicRc {
    refs: AtomicUsize,
}

impl Default for VlcAtomicRc {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcAtomicRc {
    /// Initializes a reference counter to `1` (`vlc_atomic_rc_init`).
    pub fn new() -> Self {
        Self {
            refs: AtomicUsize::new(1),
        }
    }

    /// Resets the reference counter to `1` (`vlc_atomic_rc_init`).
    pub fn init(&self) {
        self.refs.store(1, Ordering::Release);
    }

    /// Increments the reference counter (`vlc_atomic_rc_inc`).
    pub fn inc(&self) {
        let prev = self.refs.fetch_add(1, Ordering::Relaxed);
        assert!(prev > 0, "cannot increment an already released vlc_atomic_rc_t");
    }

    /// Decrements the reference counter and returns `true` when it reaches `0`
    /// (`vlc_atomic_rc_dec`).
    pub fn dec(&self) -> bool {
        let prev = self.refs.fetch_sub(1, Ordering::AcqRel);
        assert!(prev > 0, "vlc_atomic_rc_t underflow");
        if prev == 1 {
            std::sync::atomic::fence(Ordering::Acquire);
            true
        } else {
            false
        }
    }

    /// Returns the current reference count.
    pub fn count(&self) -> usize {
        self.refs.load(Ordering::Acquire)
    }
}

/// Hardware decoder device type (`enum vlc_decoder_device_type` from `vlc_codec.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcDecoderDeviceType {
    Vaapi,
    Vdpau,
    Dxva2,
    D3d11va,
    Videotoolbox,
    AWindow,
    Nvdec,
    Mmal,
    Gstdecode,
}

/// Video context private payload type (`enum vlc_video_context_type` from `vlc_picture.h`).
///
/// Discriminants match upstream VLC (`VLC_VIDEO_CONTEXT_VAAPI = 1`, etc.), guaranteeing
/// `private_type != 0` as asserted in `vlc_video_context_Create`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum VlcVideoContextType {
    Vaapi = 1,
    Vdpau = 2,
    Dxva2 = 3,
    D3d11va = 4,
    AWindow = 5,
    Nvdec = 6,
    Cvpx = 7,
    Mmal = 8,
    Gstdecode = 9,
}

impl VlcVideoContextType {
    /// Returns the non-zero discriminant matching C's `enum vlc_video_context_type`.
    pub const fn as_raw(self) -> u32 {
        self as u32
    }
}

/// Window handle metadata passed to decoder device open entry points (`vlc_window_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcWindow {
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub handle_id: u64,
    pub sys_type: Option<String>,
}

impl VlcWindow {
    /// Creates a new window descriptor.
    pub fn new(title: impl Into<String>, width: u32, height: u32, handle_id: u64) -> Self {
        Self {
            title: title.into(),
            width,
            height,
            handle_id,
            sys_type: None,
        }
    }
}

/// Object-scoped resource entry freed by `vlc_objres_clear`.
pub struct VlcObjRes {
    cleanup: Option<Box<dyn FnOnce() + Send + Sync>>,
}

impl VlcObjRes {
    /// Wraps a resource cleanup callback to run when `vlc_objres_clear` executes.
    pub fn new(cleanup: impl FnOnce() + Send + Sync + 'static) -> Self {
        Self {
            cleanup: Some(Box::new(cleanup)),
        }
    }
}

impl Drop for VlcObjRes {
    fn drop(&mut self) {
        if let Some(cleanup) = self.cleanup.take() {
            cleanup();
        }
    }
}

/// Lightweight VLC object state (`vlc_object_t`) supporting variables and `objres`.
#[derive(Default)]
pub struct VlcObject {
    pub object_type: String,
    vars: HashMap<String, VlcValue>,
    objres: Vec<VlcObjRes>,
}

impl std::fmt::Debug for VlcObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VlcObject")
            .field("object_type", &self.object_type)
            .field("vars", &self.vars)
            .field("objres_count", &self.objres.len())
            .finish()
    }
}

impl VlcObject {
    /// Creates a named object (`vlc_custom_create`).
    pub fn new(object_type: impl Into<String>) -> Self {
        Self {
            object_type: object_type.into(),
            vars: HashMap::new(),
            objres: Vec::new(),
        }
    }

    /// Sets a typed VLC variable on this object.
    pub fn set_var(&mut self, name: impl Into<String>, val: VlcValue) {
        self.vars.insert(name.into(), val);
    }

    /// Inherits a string variable (`var_InheritString`).
    pub fn inherit_string(&self, name: &str) -> Option<String> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) if !s.is_empty() => Some(s.clone()),
            _ => None,
        }
    }

    /// Registers an object-scoped resource (`vlc_objres_add`).
    pub fn objres_add(&mut self, res: VlcObjRes) {
        self.objres.push(res);
    }

    /// Clears and releases all object-scoped resources in LIFO order (`vlc_objres_clear`).
    pub fn objres_clear(&mut self) {
        while let Some(res) = self.objres.pop() {
            drop(res);
        }
    }

    /// Returns the number of currently registered object-scoped resources.
    pub fn objres_len(&self) -> usize {
        self.objres.len()
    }
}

/// Callback invoked when releasing the last reference to a `VlcDecoderDevice`.
pub type DecoderDeviceCloseFn = Arc<dyn Fn(&mut VlcDecoderDeviceData) + Send + Sync>;

/// Operations table for a decoder device (`struct vlc_decoder_device_operations`).
#[derive(Clone, Default)]
pub struct VlcDecoderDeviceOperations {
    pub close: Option<DecoderDeviceCloseFn>,
}

impl std::fmt::Debug for VlcDecoderDeviceOperations {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VlcDecoderDeviceOperations")
            .field("has_close", &self.close.is_some())
            .finish()
    }
}

impl VlcDecoderDeviceOperations {
    /// Creates an operations table with no close callback.
    pub fn empty() -> Self {
        Self { close: None }
    }

    /// Creates an operations table with the given `close` callback.
    pub fn with_close(close: impl Fn(&mut VlcDecoderDeviceData) + Send + Sync + 'static) -> Self {
        Self {
            close: Some(Arc::new(close)),
        }
    }
}

/// Mutable state of a `vlc_decoder_device`.
pub struct VlcDecoderDeviceData {
    pub obj: VlcObject,
    pub ops: Option<VlcDecoderDeviceOperations>,
    pub sys: Option<Box<dyn Any + Send + Sync>>,
    pub device_type: Option<VlcDecoderDeviceType>,
    pub opaque: Option<Box<dyn Any + Send + Sync>>,
    pub module_name: String,
}

impl std::fmt::Debug for VlcDecoderDeviceData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VlcDecoderDeviceData")
            .field("obj", &self.obj)
            .field("ops", &self.ops)
            .field("device_type", &self.device_type)
            .field("has_sys", &self.sys.is_some())
            .field("has_opaque", &self.opaque.is_some())
            .field("module_name", &self.module_name)
            .finish()
    }
}

impl VlcDecoderDeviceData {
    fn new(parent: &VlcObject) -> Self {
        let mut obj = VlcObject::new("decoder device");
        for (k, v) in &parent.vars {
            obj.vars.insert(k.clone(), v.clone());
        }
        Self {
            obj,
            ops: None,
            sys: None,
            device_type: None,
            opaque: None,
            module_name: String::new(),
        }
    }
}

/// Module open callback (`vlc_decoder_device_Open`).
pub type DecoderDeviceOpenFn =
    Arc<dyn Fn(&mut VlcDecoderDeviceData, Option<&VlcWindow>) -> VlcResult<()> + Send + Sync>;

/// Registered `"decoder device"` module descriptor.
#[derive(Clone)]
pub struct VlcDecoderDeviceModule {
    pub name: String,
    pub priority: i32,
    pub open: DecoderDeviceOpenFn,
}

impl std::fmt::Debug for VlcDecoderDeviceModule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VlcDecoderDeviceModule")
            .field("name", &self.name)
            .field("priority", &self.priority)
            .finish()
    }
}

/// Registry of `"decoder device"` capability modules used by `vlc_decoder_device_create`.
#[derive(Default, Debug, Clone)]
pub struct VlcDecoderDeviceRegistry {
    modules: Vec<VlcDecoderDeviceModule>,
}

impl VlcDecoderDeviceRegistry {
    /// Creates an empty module registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a `"decoder device"` module with a priority (higher probed first).
    pub fn register(
        &mut self,
        name: impl Into<String>,
        priority: i32,
        open: impl Fn(&mut VlcDecoderDeviceData, Option<&VlcWindow>) -> VlcResult<()>
            + Send
            + Sync
            + 'static,
    ) {
        self.modules.push(VlcDecoderDeviceModule {
            name: name.into(),
            priority,
            open: Arc::new(open),
        });
        self.modules.sort_by(|a, b| b.priority.cmp(&a.priority));
    }

    /// Returns registered modules ordered by priority descending.
    pub fn modules(&self) -> &[VlcDecoderDeviceModule] {
        &self.modules
    }
}

/// Internal `vlc_decoder_device_priv` holding the device data and atomic refcount.
struct VlcDecoderDevicePriv {
    device: Mutex<VlcDecoderDeviceData>,
    rc: VlcAtomicRc,
}

impl VlcDecoderDevicePriv {
    fn finalize(&self) {
        let mut data = self.device.lock().unwrap_or_else(|e| e.into_inner());
        let close_cb = data.ops.as_ref().and_then(|ops| ops.close.clone());
        if let Some(close) = close_cb {
            close(&mut data);
        }
        data.obj.objres_clear();
    }
}

/// Reference-counted handle to a hardware decoder device (`vlc_decoder_device`).
pub struct VlcDecoderDevice {
    inner: Arc<VlcDecoderDevicePriv>,
}

impl std::fmt::Debug for VlcDecoderDevice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let data = self.inner.device.lock().unwrap_or_else(|e| e.into_inner());
        f.debug_struct("VlcDecoderDevice")
            .field("rc", &self.inner.rc.count())
            .field("device_type", &data.device_type)
            .field("module_name", &data.module_name)
            .finish()
    }
}

impl Clone for VlcDecoderDevice {
    fn clone(&self) -> Self {
        self.inner.rc.inc();
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl Drop for VlcDecoderDevice {
    fn drop(&mut self) {
        if self.inner.rc.dec() {
            self.inner.finalize();
        }
    }
}

impl VlcDecoderDevice {
    /// Inspects the underlying decoder device state under lock.
    pub fn with_data<R>(&self, f: impl FnOnce(&VlcDecoderDeviceData) -> R) -> R {
        let guard = self.inner.device.lock().unwrap_or_else(|e| e.into_inner());
        f(&guard)
    }

    /// Mutably accesses the underlying decoder device state under lock.
    pub fn with_data_mut<R>(&self, f: impl FnOnce(&mut VlcDecoderDeviceData) -> R) -> R {
        let mut guard = self.inner.device.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut guard)
    }

    /// Returns the current atomic reference count.
    pub fn ref_count(&self) -> usize {
        self.inner.rc.count()
    }

    /// Returns the configured decoder device type, if set by the module.
    pub fn device_type(&self) -> Option<VlcDecoderDeviceType> {
        self.with_data(|d| d.device_type)
    }
}

/// Invokes a single decoder device module open callback (`decoder_device_Open` in C).
///
/// If `open` returns an error, clears `device.obj` resources before returning the error.
pub fn decoder_device_open(
    open: &DecoderDeviceOpenFn,
    device: &mut VlcDecoderDeviceData,
    window: Option<&VlcWindow>,
) -> VlcResult<()> {
    let res = open(device, window);
    if res.is_err() {
        device.obj.objres_clear();
    }
    res
}

/// Creates a decoder device by probing `"decoder device"` modules matching `"dec-dev"`
/// (`vlc_decoder_device_Create`).
///
/// Mirrors C behavior:
/// - Reads `"dec-dev"` from `parent` via `var_InheritString`.
/// - Probes matching modules in priority order with `forced = true`.
/// - On open failure, clears `objres` and tries the next candidate.
/// - Requires the winning module to initialize `device.ops`.
/// - Initializes `vlc_atomic_rc_t` to `1`.
pub fn vlc_decoder_device_create(
    parent: &VlcObject,
    window: Option<&VlcWindow>,
    registry: &VlcDecoderDeviceRegistry,
) -> VlcResult<VlcDecoderDevice> {
    let name_pref = parent.inherit_string("dec-dev");
    let filter = name_pref
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("any"));

    let mut last_err: Option<VlcError> = None;

    for module in registry.modules() {
        if let Some(target) = filter {
            let matches = target
                .split(',')
                .map(str::trim)
                .any(|item| item.eq_ignore_ascii_case(&module.name));
            if !matches {
                continue;
            }
        }

        let mut data = VlcDecoderDeviceData::new(parent);
        match decoder_device_open(&module.open, &mut data, window) {
            Ok(()) => {
                assert!(
                    data.ops.is_some(),
                    "decoder device module '{}' succeeded without setting ops",
                    module.name
                );
                data.module_name = module.name.clone();
                return Ok(VlcDecoderDevice {
                    inner: Arc::new(VlcDecoderDevicePriv {
                        device: Mutex::new(data),
                        rc: VlcAtomicRc::new(),
                    }),
                });
            }
            Err(err) => {
                data.obj.objres_clear();
                last_err = Some(err);
            }
        }
    }

    Err(last_err.unwrap_or_else(|| {
        VlcError::NotFound(match filter {
            Some(f) => format!("no decoder device module matched '{f}'"),
            None => "no decoder device module available".to_string(),
        })
    }))
}

/// Increments the decoder device reference count and returns a held handle
/// (`vlc_decoder_device_Hold`).
pub fn vlc_decoder_device_hold(device: &VlcDecoderDevice) -> VlcDecoderDevice {
    device.clone()
}

/// Releases a decoder device reference (`vlc_decoder_device_Release`).
///
/// When the last reference is dropped, invokes `ops.close` (if set) and clears `objres`.
pub fn vlc_decoder_device_release(device: VlcDecoderDevice) {
    drop(device);
}

/* video context */

/// Callback invoked when releasing the last reference to a `VlcVideoContext`
/// (`vlc_video_context_operations::destroy`).
pub type VideoContextDestroyFn = Arc<dyn Fn(&mut [u8]) + Send + Sync>;

/// Operations table for a video context (`struct vlc_video_context_operations`).
#[derive(Clone, Default)]
pub struct VlcVideoContextOperations {
    pub destroy: Option<VideoContextDestroyFn>,
}

impl std::fmt::Debug for VlcVideoContextOperations {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VlcVideoContextOperations")
            .field("has_destroy", &self.destroy.is_some())
            .finish()
    }
}

impl VlcVideoContextOperations {
    /// Creates an operations table with no destroy callback.
    pub fn empty() -> Self {
        Self { destroy: None }
    }

    /// Creates an operations table with the given `destroy` callback.
    pub fn with_destroy(destroy: impl Fn(&mut [u8]) + Send + Sync + 'static) -> Self {
        Self {
            destroy: Some(Arc::new(destroy)),
        }
    }
}

struct VlcVideoContextInner {
    rc: VlcAtomicRc,
    device: Mutex<Option<VlcDecoderDevice>>,
    ops: Option<VlcVideoContextOperations>,
    private_type: VlcVideoContextType,
    private_size: usize,
    private_data: Mutex<Vec<u8>>,
}

impl VlcVideoContextInner {
    fn finalize(&self) {
        let dev = self
            .device
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        if let Some(d) = dev {
            vlc_decoder_device_release(d);
        }
        if let Some(ref ops) = self.ops {
            if let Some(ref destroy) = ops.destroy {
                let mut priv_data = self.private_data.lock().unwrap_or_else(|e| e.into_inner());
                destroy(&mut priv_data);
            }
        }
    }
}

/// Reference-counted hardware video context (`struct vlc_video_context`).
pub struct VlcVideoContext {
    inner: Arc<VlcVideoContextInner>,
}

impl std::fmt::Debug for VlcVideoContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VlcVideoContext")
            .field("rc", &self.inner.rc.count())
            .field("private_type", &self.inner.private_type)
            .field("private_size", &self.inner.private_size)
            .field(
                "has_device",
                &self
                    .inner
                    .device
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .is_some(),
            )
            .finish()
    }
}

impl Clone for VlcVideoContext {
    fn clone(&self) -> Self {
        self.inner.rc.inc();
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl Drop for VlcVideoContext {
    fn drop(&mut self) {
        if self.inner.rc.dec() {
            self.inner.finalize();
        }
    }
}

impl VlcVideoContext {
    /// Returns the private context type (`vlc_video_context_GetType`).
    pub fn get_type(&self) -> VlcVideoContextType {
        self.inner.private_type
    }

    /// Returns the allocated private buffer size in bytes.
    pub fn private_size(&self) -> usize {
        self.inner.private_size
    }

    /// Returns the current atomic reference count.
    pub fn ref_count(&self) -> usize {
        self.inner.rc.count()
    }

    /// Returns locked access to the private byte buffer if `ty` matches
    /// (`vlc_video_context_GetPrivate`).
    pub fn get_private(&self, ty: VlcVideoContextType) -> Option<MutexGuard<'_, Vec<u8>>> {
        if self.inner.private_type == ty {
            Some(self.inner.private_data.lock().unwrap_or_else(|e| e.into_inner()))
        } else {
            None
        }
    }

    /// Runs a read-only closure on the private byte slice if `ty` matches.
    pub fn with_private<R>(
        &self,
        ty: VlcVideoContextType,
        f: impl FnOnce(&[u8]) -> R,
    ) -> Option<R> {
        let guard = self.get_private(ty)?;
        Some(f(&guard))
    }

    /// Runs a mutable closure on the private byte slice if `ty` matches.
    pub fn with_private_mut<R>(
        &self,
        ty: VlcVideoContextType,
        f: impl FnOnce(&mut [u8]) -> R,
    ) -> Option<R> {
        let mut guard = self.get_private(ty)?;
        Some(f(&mut guard))
    }
}

/// Creates a new `VlcVideoContext` (`vlc_video_context_Create`).
///
/// If `device` is provided, increments its reference count via `vlc_decoder_device_hold`.
pub fn vlc_video_context_create(
    device: Option<&VlcDecoderDevice>,
    private_type: VlcVideoContextType,
    private_size: usize,
    ops: Option<VlcVideoContextOperations>,
) -> VlcResult<VlcVideoContext> {
    assert!(private_type.as_raw() != 0, "private_type must be non-zero");

    let mut private_data = Vec::new();
    if private_data.try_reserve_exact(private_size).is_err() {
        return Err(VlcError::NoMem);
    }
    private_data.resize(private_size, 0);

    let held_device = device.map(vlc_decoder_device_hold);

    Ok(VlcVideoContext {
        inner: Arc::new(VlcVideoContextInner {
            rc: VlcAtomicRc::new(),
            device: Mutex::new(held_device),
            ops,
            private_type,
            private_size,
            private_data: Mutex::new(private_data),
        }),
    })
}

/// Returns mutable locked access to the private context buffer when `ty` matches
/// (`vlc_video_context_GetPrivate`).
pub fn vlc_video_context_get_private(
    vctx: &VlcVideoContext,
    ty: VlcVideoContextType,
) -> Option<MutexGuard<'_, Vec<u8>>> {
    vctx.get_private(ty)
}

/// Returns the private type stored in `vctx` (`vlc_video_context_GetType`).
pub fn vlc_video_context_get_type(vctx: &VlcVideoContext) -> VlcVideoContextType {
    vctx.get_type()
}

/// Increments the video context reference count and returns a held handle
/// (`vlc_video_context_Hold`).
pub fn vlc_video_context_hold(vctx: &VlcVideoContext) -> VlcVideoContext {
    vctx.clone()
}

/// Releases a video context reference (`vlc_video_context_Release`).
///
/// When the last reference is dropped, releases the held decoder device (if any) and
/// invokes `ops.destroy` on the private buffer.
pub fn vlc_video_context_release(vctx: VlcVideoContext) {
    drop(vctx);
}

/// Holds and returns the associated `VlcDecoderDevice` (`vlc_video_context_HoldDevice`).
pub fn vlc_video_context_hold_device(vctx: &VlcVideoContext) -> Option<VlcDecoderDevice> {
    let guard = vctx.inner.device.lock().unwrap_or_else(|e| e.into_inner());
    guard.as_ref().map(vlc_decoder_device_hold)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn test_decoder_device_create_fallback_and_objres_cleanup() {
        let mut parent = VlcObject::new("vout");
        parent.set_var("dec-dev", VlcValue::String("any".to_string()));

        let failed_objres_freed = Arc::new(AtomicBool::new(false));
        let failed_flag = Arc::clone(&failed_objres_freed);

        let mut registry = VlcDecoderDeviceRegistry::new();
        registry.register("failing-vaapi", 100, move |dev, _win| {
            let flag = Arc::clone(&failed_flag);
            dev.obj.objres_add(VlcObjRes::new(move || {
                flag.store(true, Ordering::SeqCst);
            }));
            Err(VlcError::Unsupported("no VAAPI display".into()))
        });
        registry.register("d3d11va", 50, |dev, win| {
            assert!(win.is_some());
            dev.device_type = Some(VlcDecoderDeviceType::D3d11va);
            dev.ops = Some(VlcDecoderDeviceOperations::empty());
            Ok(())
        });

        let win = VlcWindow::new("main", 1920, 1080, 42);
        let dev = vlc_decoder_device_create(&parent, Some(&win), &registry)
            .expect("fallback module should succeed");

        assert!(
            failed_objres_freed.load(Ordering::SeqCst),
            "failing module objres must be cleared"
        );
        assert_eq!(dev.device_type(), Some(VlcDecoderDeviceType::D3d11va));
        dev.with_data(|d| assert_eq!(d.module_name, "d3d11va"));
        assert_eq!(dev.ref_count(), 1);
    }

    #[test]
    fn test_decoder_device_name_filter_and_close_on_last_release() {
        let mut parent = VlcObject::new("vout");
        parent.set_var("dec-dev", VlcValue::String("nvdec".to_string()));

        let closed = Arc::new(AtomicUsize::new(0));
        let closed_ref = Arc::clone(&closed);
        let objres_cleaned = Arc::new(AtomicUsize::new(0));
        let objres_ref = Arc::clone(&objres_cleaned);

        let mut registry = VlcDecoderDeviceRegistry::new();
        registry.register("vaapi", 200, |dev, _| {
            dev.device_type = Some(VlcDecoderDeviceType::Vaapi);
            dev.ops = Some(VlcDecoderDeviceOperations::empty());
            Ok(())
        });
        registry.register("nvdec", 10, move |dev, _| {
            let c = Arc::clone(&closed_ref);
            let o = Arc::clone(&objres_ref);
            dev.device_type = Some(VlcDecoderDeviceType::Nvdec);
            dev.obj.objres_add(VlcObjRes::new(move || {
                o.fetch_add(1, Ordering::SeqCst);
            }));
            dev.ops = Some(VlcDecoderDeviceOperations::with_close(move |_| {
                c.fetch_add(1, Ordering::SeqCst);
            }));
            Ok(())
        });

        let dev = vlc_decoder_device_create(&parent, None, &registry)
            .expect("named module should be selected despite lower priority");
        assert_eq!(dev.device_type(), Some(VlcDecoderDeviceType::Nvdec));

        let held = vlc_decoder_device_hold(&dev);
        assert_eq!(dev.ref_count(), 2);

        vlc_decoder_device_release(held);
        assert_eq!(dev.ref_count(), 1);
        assert_eq!(closed.load(Ordering::SeqCst), 0);
        assert_eq!(objres_cleaned.load(Ordering::SeqCst), 0);

        vlc_decoder_device_release(dev);
        assert_eq!(closed.load(Ordering::SeqCst), 1);
        assert_eq!(objres_cleaned.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn test_video_context_type_and_private_access() {
        let vctx = vlc_video_context_create(
            None,
            VlcVideoContextType::D3d11va,
            16,
            Some(VlcVideoContextOperations::empty()),
        )
        .expect("video context creation should succeed");

        assert_eq!(vlc_video_context_get_type(&vctx), VlcVideoContextType::D3d11va);
        assert_eq!(vctx.private_size(), 16);
        assert_eq!(VlcVideoContextType::Vaapi.as_raw(), 1);
        assert_eq!(VlcVideoContextType::Gstdecode.as_raw(), 9);

        {
            let mut priv_buf =
                vlc_video_context_get_private(&vctx, VlcVideoContextType::D3d11va)
                    .expect("matching type returns private buffer");
            priv_buf[0] = 0xAB;
            priv_buf[15] = 0xCD;
        }

        assert!(
            vlc_video_context_get_private(&vctx, VlcVideoContextType::Vaapi).is_none(),
            "mismatched type must return None"
        );
        assert_eq!(
            vctx.with_private(VlcVideoContextType::D3d11va, |b| (b[0], b[15])),
            Some((0xAB, 0xCD))
        );
        assert!(vlc_video_context_hold_device(&vctx).is_none());
    }

    #[test]
    fn test_video_context_holds_and_releases_device_before_destroy() {
        let parent = VlcObject::new("vout");
        let events = Arc::new(Mutex::new(Vec::<&'static str>::new()));
        let ev_close = Arc::clone(&events);
        let ev_destroy = Arc::clone(&events);

        let mut registry = VlcDecoderDeviceRegistry::new();
        registry.register("dxva2", 10, move |dev, _| {
            let ev = Arc::clone(&ev_close);
            dev.device_type = Some(VlcDecoderDeviceType::Dxva2);
            dev.ops = Some(VlcDecoderDeviceOperations::with_close(move |_| {
                ev.lock().unwrap().push("device_close");
            }));
            Ok(())
        });

        let dev = vlc_decoder_device_create(&parent, None, &registry).unwrap();
        let vctx = vlc_video_context_create(
            Some(&dev),
            VlcVideoContextType::Dxva2,
            4,
            Some(VlcVideoContextOperations::with_destroy(move |buf| {
                assert_eq!(buf, &[1, 2, 3, 4]);
                ev_destroy.lock().unwrap().push("vctx_destroy");
            })),
        )
        .unwrap();

        vctx.with_private_mut(VlcVideoContextType::Dxva2, |b| {
            b.copy_from_slice(&[1, 2, 3, 4]);
        });

        assert_eq!(dev.ref_count(), 2);
        let held_from_vctx = vlc_video_context_hold_device(&vctx).expect("device must be present");
        assert_eq!(dev.ref_count(), 3);

        let vctx2 = vlc_video_context_hold(&vctx);
        assert_eq!(vctx.ref_count(), 2);

        vlc_decoder_device_release(dev);
        vlc_decoder_device_release(held_from_vctx);
        // Only vctx still holds the device.
        assert!(events.lock().unwrap().is_empty());

        vlc_video_context_release(vctx);
        assert_eq!(vctx2.ref_count(), 1);
        assert!(events.lock().unwrap().is_empty());

        vlc_video_context_release(vctx2);
        // On final vctx release: device_release runs first (closing device), then vctx destroy.
        assert_eq!(*events.lock().unwrap(), vec!["device_close", "vctx_destroy"]);
    }

    #[test]
    fn test_atomic_rc_transitions() {
        let rc = VlcAtomicRc::new();
        assert_eq!(rc.count(), 1);
        rc.inc();
        rc.inc();
        assert_eq!(rc.count(), 3);
        assert!(!rc.dec());
        assert!(!rc.dec());
        assert!(rc.dec());
        assert_eq!(rc.count(), 0);
        rc.init();
        assert_eq!(rc.count(), 1);
    }
}
