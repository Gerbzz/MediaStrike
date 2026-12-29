//! Pure-Rust port of `videolan/vlc` `src/video_output/vout_wrapper.c`.
//!
//! Upstream file: `src/video_output/vout_wrapper.c` ("vout display" -> "video output" wrapper)
//! Upstream copyright: Copyright (C) 2009 Laurent Aimar
//! Upstream license: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!                   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Module list passed to `vout_display_new` when a video splitter is active.
pub const SPLITTER_MODULE_LIST: &str = "splitter,none";

/// VLC object variable name used to inherit the video output display module list.
pub const VAR_VOUT: &str = "vout";

/// VLC object variable name controlling Windows desktop wallpaper mode forwarding.
pub const VAR_VIDEO_WALLPAPER: &str = "video-wallpaper";

/// VLC object variable name notified when the display viewpoint moves.
pub const VAR_VIEWPOINT_MOVED: &str = "viewpoint-moved";

/// VLC object variable name indicating whether the projection supports viewpoint changes.
pub const VAR_VIEWPOINT_CHANGEABLE: &str = "viewpoint-changeable";

/// Variable type flag mirroring `VLC_VAR_BOOL`.
pub const VLC_VAR_BOOL: u32 = 0x0010;

/// Variable type flag mirroring `VLC_VAR_STRING`.
pub const VLC_VAR_STRING: u32 = 0x0040;

/// Variable creation flag mirroring `VLC_VAR_DOINHERIT`.
pub const VLC_VAR_DOINHERIT: u32 = 0x8000;

/// Default field of view in degrees (`FIELD_OF_VIEW_DEGREES_DEFAULT`).
pub const FIELD_OF_VIEW_DEGREES_DEFAULT: f32 = 80.0;

static NEXT_DISPLAY_ID: AtomicU64 = AtomicU64::new(1);
static NEXT_CALLBACK_ID: AtomicU64 = AtomicU64::new(1);

/// Video projection geometry (`video_projection_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoProjectionMode {
    #[default]
    Rectangular,
    Equirectangular,
    CubemapLayoutStandard,
}

impl VideoProjectionMode {
    /// Returns `true` if the projection is standard flat rectangular video.
    pub const fn is_rectangular(self) -> bool {
        matches!(self, Self::Rectangular)
    }
}

/// 3D viewpoint orientation and field of view (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

impl Default for VlcViewpoint {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: FIELD_OF_VIEW_DEGREES_DEFAULT,
        }
    }
}

/// Minimal video format descriptor (`video_format_t`) needed by the vout wrapper.
#[derive(Debug, Clone, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub sar: VlcRational,
    pub projection_mode: VideoProjectionMode,
    pub pose: VlcViewpoint,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            sar: VlcRational::default(),
            projection_mode: VideoProjectionMode::Rectangular,
            pose: VlcViewpoint::default(),
        }
    }
}

/// Display configuration (`vout_display_cfg_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VoutDisplayCfg {
    pub display_width: u32,
    pub display_height: u32,
    pub is_fullscreen: bool,
    pub viewpoint: VlcViewpoint,
}

impl Default for VoutDisplayCfg {
    fn default() -> Self {
        Self {
            display_width: 0,
            display_height: 0,
            is_fullscreen: false,
            viewpoint: VlcViewpoint::default(),
        }
    }
}

/// Video hardware decoder context (`vlc_video_context`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcVideoContext {
    pub device_type: String,
    pub private_tag: Option<String>,
}

/// Callback invoked when the display updates its viewpoint.
pub type ViewpointMovedFn = Arc<dyn Fn(&VlcViewpoint) + Send + Sync>;

/// Variable change callback mirroring `vlc_callback_t`.
pub type VarCallbackFn = Arc<dyn Fn(&str, &VlcValue, &VlcValue) -> VlcResult<()> + Send + Sync>;

/// Owner callbacks supplied by the vout wrapper to `vout_display_new` (`vout_display_owner_t`).
#[derive(Clone)]
pub struct VoutDisplayOwner {
    pub viewpoint_moved: ViewpointMovedFn,
}

impl VoutDisplayOwner {
    /// Notifies the owning `VoutThread` that the display viewpoint moved.
    pub fn notify_viewpoint_moved(&self, vp: &VlcViewpoint) {
        (self.viewpoint_moved)(vp);
    }
}

#[derive(Clone)]
struct VarEntry {
    flags: u32,
    value: VlcValue,
    callbacks: Vec<RegisteredCallback>,
}

#[derive(Clone)]
struct RegisteredCallback {
    id: u64,
    tag: u64,
    func: VarCallbackFn,
}

#[derive(Default)]
struct VarStore {
    vars: HashMap<String, VarEntry>,
    inherited: HashMap<String, VlcValue>,
}

impl VarStore {
    fn set_inherited_default(&mut self, name: impl Into<String>, value: VlcValue) {
        self.inherited.insert(name.into(), value);
    }

    fn inherit_string(&self, name: &str) -> Option<String> {
        if let Some(entry) = self.vars.get(name) {
            if let VlcValue::String(s) = &entry.value {
                return Some(s.clone());
            }
            return None;
        }
        if let Some(VlcValue::String(s)) = self.inherited.get(name) {
            return Some(s.clone());
        }
        None
    }

    fn create(&mut self, name: &str, flags: u32) {
        let default_val = if (flags & VLC_VAR_DOINHERIT) != 0 {
            self.inherited.get(name).cloned().unwrap_or_else(|| default_value_for_flags(flags))
        } else {
            default_value_for_flags(flags)
        };

        self.vars
            .entry(name.to_string())
            .and_modify(|entry| {
                entry.flags |= flags;
            })
            .or_insert_with(|| VarEntry {
                flags,
                value: default_val,
                callbacks: Vec::new(),
            });
    }

    fn set(&mut self, name: &str, new_val: VlcValue) -> VlcResult<Vec<(VlcValue, VlcValue, VarCallbackFn)>> {
        let entry = self.vars.get_mut(name).ok_or(VlcError::NoVar)?;
        let old_val = entry.value.clone();
        entry.value = new_val.clone();
        let to_call = entry
            .callbacks
            .iter()
            .map(|cb| (old_val.clone(), new_val.clone(), Arc::clone(&cb.func)))
            .collect();
        Ok(to_call)
    }

    fn get(&self, name: &str) -> Option<&VlcValue> {
        self.vars.get(name).map(|e| &e.value)
    }

    fn add_callback(&mut self, name: &str, tag: u64, func: VarCallbackFn) -> VlcResult<u64> {
        let entry = self.vars.get_mut(name).ok_or(VlcError::NoVar)?;
        let id = NEXT_CALLBACK_ID.fetch_add(1, Ordering::Relaxed);
        entry.callbacks.push(RegisteredCallback { id, tag, func });
        Ok(id)
    }

    fn del_callbacks_by_tag(&mut self, name: &str, tag: u64) -> usize {
        let Some(entry) = self.vars.get_mut(name) else {
            return 0;
        };
        let before = entry.callbacks.len();
        entry.callbacks.retain(|cb| cb.tag != tag);
        before - entry.callbacks.len()
    }

    fn del_callback_by_id(&mut self, name: &str, id: u64) -> bool {
        let Some(entry) = self.vars.get_mut(name) else {
            return false;
        };
        let before = entry.callbacks.len();
        entry.callbacks.retain(|cb| cb.id != id);
        entry.callbacks.len() != before
    }

    fn flags(&self, name: &str) -> Option<u32> {
        self.vars.get(name).map(|e| e.flags)
    }
}

fn default_value_for_flags(flags: u32) -> VlcValue {
    if (flags & VLC_VAR_STRING) != 0 {
        VlcValue::String(String::new())
    } else if (flags & VLC_VAR_BOOL) != 0 {
        VlcValue::Bool(false)
    } else {
        VlcValue::Void
    }
}

/// Safe pure-Rust representation of `vout_display_t`.
pub struct VoutDisplay {
    id: u64,
    module_list: String,
    fmt: VideoFormat,
    cfg: VoutDisplayCfg,
    vctx: Option<VlcVideoContext>,
    owner: VoutDisplayOwner,
    vars: Mutex<VarStore>,
    closed: AtomicBool,
}

impl VoutDisplay {
    /// Creates a new display wrapper target (`vout_display_New`).
    pub fn new(
        module_list: impl Into<String>,
        fmt: VideoFormat,
        vctx: Option<VlcVideoContext>,
        cfg: VoutDisplayCfg,
        owner: VoutDisplayOwner,
    ) -> Self {
        let mut vars = VarStore::default();
        vars.create(VAR_VIDEO_WALLPAPER, VLC_VAR_BOOL);
        Self {
            id: NEXT_DISPLAY_ID.fetch_add(1, Ordering::Relaxed),
            module_list: module_list.into(),
            fmt,
            cfg,
            vctx,
            owner,
            vars: Mutex::new(vars),
            closed: AtomicBool::new(false),
        }
    }

    /// Unique identifier for this display instance (used to match callbacks on close).
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Returns the resolved module list passed at display creation.
    pub fn module_list(&self) -> &str {
        &self.module_list
    }

    /// Returns the display's video format (`vd->fmt`).
    pub fn fmt(&self) -> &VideoFormat {
        &self.fmt
    }

    /// Returns the display configuration (`cfg`).
    pub fn cfg(&self) -> &VoutDisplayCfg {
        &self.cfg
    }

    /// Returns the optional video context (`vctx`).
    pub fn vctx(&self) -> Option<&VlcVideoContext> {
        self.vctx.as_ref()
    }

    /// Returns `true` if `vout_close_wrapper` / `vout_display_delete` has closed this display.
    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }

    /// Triggers the owner's `viewpoint_moved` callback (`owner.viewpoint_moved`).
    pub fn trigger_viewpoint_moved(&self, vp: &VlcViewpoint) {
        self.owner.notify_viewpoint_moved(vp);
    }

    /// Creates a variable on this display object (`var_Create`).
    pub fn var_create(&self, name: &str, flags: u32) {
        if let Ok(mut guard) = self.vars.lock() {
            guard.create(name, flags);
        }
    }

    /// Sets a variable on this display object (`var_Set`).
    pub fn var_set(&self, name: &str, new_val: VlcValue) -> VlcResult<()> {
        let callbacks = {
            let mut guard = self
                .vars
                .lock()
                .map_err(|_| VlcError::Generic("vout display variable lock poisoned".to_string()))?;
            guard.set(name, new_val)?
        };
        for (old_val, val, func) in callbacks {
            func(name, &old_val, &val)?;
        }
        Ok(())
    }

    /// Reads a variable on this display object (`var_Get`).
    pub fn var_get(&self, name: &str) -> Option<VlcValue> {
        self.vars.lock().ok().and_then(|g| g.get(name).cloned())
    }

    /// Marks the display as deleted (`vout_display_Delete`).
    pub fn mark_deleted(&self) {
        self.closed.store(true, Ordering::Release);
    }
}

/// Trait abstracting `vout_display_New` / `vout_display_Delete` for the wrapper.
pub trait VoutDisplayFactory {
    fn create_display(
        &self,
        vout: &VoutThread,
        fmt: &VideoFormat,
        vctx: Option<&VlcVideoContext>,
        cfg: &VoutDisplayCfg,
        modlist: &str,
        owner: VoutDisplayOwner,
    ) -> VlcResult<Arc<VoutDisplay>>;

    fn delete_display(&self, vd: &VoutDisplay) {
        vd.mark_deleted();
    }
}

/// Default in-memory `VoutDisplayFactory` constructing a `VoutDisplay`.
#[derive(Debug, Default, Copy, Clone)]
pub struct DefaultVoutDisplayFactory;

impl VoutDisplayFactory for DefaultVoutDisplayFactory {
    fn create_display(
        &self,
        _vout: &VoutThread,
        fmt: &VideoFormat,
        vctx: Option<&VlcVideoContext>,
        cfg: &VoutDisplayCfg,
        modlist: &str,
        owner: VoutDisplayOwner,
    ) -> VlcResult<Arc<VoutDisplay>> {
        Ok(Arc::new(VoutDisplay::new(
            modlist,
            fmt.clone(),
            vctx.cloned(),
            cfg.clone(),
            owner,
        )))
    }
}

#[derive(Default)]
struct VoutThreadInner {
    vars: VarStore,
    last_viewpoint_moved: Option<VlcViewpoint>,
    debug_logs: Vec<String>,
}

/// Safe pure-Rust representation of `vout_thread_t`.
#[derive(Clone, Default)]
pub struct VoutThread {
    inner: Arc<Mutex<VoutThreadInner>>,
}

impl VoutThread {
    /// Creates a new `VoutThread` with `"viewpoint-changeable"` pre-registered.
    pub fn new() -> Self {
        let thread = Self::default();
        thread.var_create(VAR_VIEWPOINT_CHANGEABLE, VLC_VAR_BOOL);
        thread.var_create(VAR_VIEWPOINT_MOVED, 0);
        thread
    }

    /// Records an inherited default value (modeling VLC config/parent inheritance).
    pub fn set_inherited_var(&self, name: impl Into<String>, value: VlcValue) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.vars.set_inherited_default(name, value);
        }
    }

    /// Logs a debug message (`msg_Dbg`).
    pub fn msg_dbg(&self, msg: impl Into<String>) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.debug_logs.push(msg.into());
        }
    }

    /// Returns a snapshot of recorded debug log messages.
    pub fn debug_logs(&self) -> Vec<String> {
        self.inner
            .lock()
            .map(|g| g.debug_logs.clone())
            .unwrap_or_default()
    }

    /// Inherits a string variable (`var_InheritString`).
    pub fn var_inherit_string(&self, name: &str) -> Option<String> {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.vars.inherit_string(name))
    }

    /// Creates a variable (`var_Create`).
    pub fn var_create(&self, name: &str, flags: u32) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.vars.create(name, flags);
        }
    }

    /// Sets a variable and invokes registered callbacks (`var_Set`).
    pub fn var_set(&self, name: &str, new_val: VlcValue) -> VlcResult<()> {
        let callbacks = {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("vout thread lock poisoned".to_string()))?;
            guard.vars.set(name, new_val)?
        };
        for (old_val, val, func) in callbacks {
            func(name, &old_val, &val)?;
        }
        Ok(())
    }

    /// Sets a boolean variable (`var_SetBool`).
    pub fn var_set_bool(&self, name: &str, value: bool) -> VlcResult<()> {
        self.var_set(name, VlcValue::Bool(value))
    }

    /// Reads a variable (`var_Get`).
    pub fn var_get(&self, name: &str) -> Option<VlcValue> {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.vars.get(name).cloned())
    }

    /// Reads a boolean variable (`var_GetBool`).
    pub fn var_get_bool(&self, name: &str) -> Option<bool> {
        match self.var_get(name) {
            Some(VlcValue::Bool(b)) => Some(b),
            _ => None,
        }
    }

    /// Registers a variable callback (`var_AddCallback`).
    pub fn var_add_callback(&self, name: &str, tag: u64, func: VarCallbackFn) -> VlcResult<u64> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("vout thread lock poisoned".to_string()))?;
        guard.vars.add_callback(name, tag, func)
    }

    /// Removes variable callbacks associated with `tag` (`var_DelCallback`).
    pub fn var_del_callback(&self, name: &str, tag: u64) -> usize {
        self.inner
            .lock()
            .map(|mut g| g.vars.del_callbacks_by_tag(name, tag))
            .unwrap_or(0)
    }

    /// Removes a specific callback by its registration id.
    pub fn var_del_callback_by_id(&self, name: &str, callback_id: u64) -> bool {
        self.inner
            .lock()
            .map(|mut g| g.vars.del_callback_by_id(name, callback_id))
            .unwrap_or(false)
    }

    /// Returns the creation flags for `name`, if present.
    pub fn var_flags(&self, name: &str) -> Option<u32> {
        self.inner.lock().ok().and_then(|g| g.vars.flags(name))
    }

    /// Records a viewpoint update (`VoutViewpointMoved` -> `var_SetAddress(vout, "viewpoint-moved", vp)`).
    pub fn record_viewpoint_moved(&self, vp: &VlcViewpoint) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.last_viewpoint_moved = Some(*vp);
        }
    }

    /// Returns the most recently reported moved viewpoint, if any.
    pub fn last_viewpoint_moved(&self) -> Option<VlcViewpoint> {
        self.inner.lock().ok().and_then(|g| g.last_viewpoint_moved)
    }
}

/// Callback handler mirroring `VoutViewpointMoved(void *sys, const vlc_viewpoint_t *vp)`.
pub fn vout_viewpoint_moved(vout: &VoutThread, vp: &VlcViewpoint) {
    vout.record_viewpoint_moved(vp);
}

/// Callback handler mirroring `_WIN32` `Forward(vlc_object_t *, char const *, vlc_value_t, vlc_value_t, void *)`.
pub fn forward_var(
    vd: &VoutDisplay,
    var: &str,
    _old_val: &VlcValue,
    new_val: &VlcValue,
) -> VlcResult<()> {
    vd.var_set(var, new_val.clone())
}

/// Controls platform-specific wrapper behavior (defaults to `cfg!(windows)` for `_WIN32` parity).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct WrapperOptions {
    pub enable_win32_wallpaper_forward: bool,
}

impl Default for WrapperOptions {
    fn default() -> Self {
        Self {
            enable_win32_wallpaper_forward: cfg!(windows),
        }
    }
}

/// Opens a `VoutDisplay` wrapped for `VoutThread` (`vout_OpenWrapper`).
///
/// Uses `WrapperOptions::default()`, which enables `"video-wallpaper"` forwarding on Windows
/// (`#[cfg(windows)]` / `_WIN32`).
pub fn vout_open_wrapper(
    vout: &VoutThread,
    splitter_name: Option<&str>,
    cfg: &VoutDisplayCfg,
    fmt: &VideoFormat,
    vctx: Option<&VlcVideoContext>,
    factory: &dyn VoutDisplayFactory,
) -> VlcResult<Arc<VoutDisplay>> {
    vout_open_wrapper_with_options(
        vout,
        splitter_name,
        cfg,
        fmt,
        vctx,
        factory,
        WrapperOptions::default(),
    )
}

/// Opens a `VoutDisplay` wrapped for `VoutThread` with explicit `WrapperOptions`.
pub fn vout_open_wrapper_with_options(
    vout: &VoutThread,
    splitter_name: Option<&str>,
    cfg: &VoutDisplayCfg,
    fmt: &VideoFormat,
    vctx: Option<&VlcVideoContext>,
    factory: &dyn VoutDisplayFactory,
    options: WrapperOptions,
) -> VlcResult<Arc<VoutDisplay>> {
    let vout_for_owner = vout.clone();
    let owner = VoutDisplayOwner {
        viewpoint_moved: Arc::new(move |vp| vout_viewpoint_moved(&vout_for_owner, vp)),
    };

    vout.msg_dbg("Opening vout display wrapper");

    let modlist: String = match splitter_name {
        None => vout.var_inherit_string(VAR_VOUT).ok_or(VlcError::NoVar)?,
        Some(_) => SPLITTER_MODULE_LIST.to_string(),
    };

    let vd = factory.create_display(vout, fmt, vctx, cfg, &modlist, owner)?;

    if options.enable_win32_wallpaper_forward {
        vout.var_create(VAR_VIDEO_WALLPAPER, VLC_VAR_BOOL | VLC_VAR_DOINHERIT);
        let vd_weak = Arc::downgrade(&vd);
        let tag = vd.id();
        vout.var_add_callback(
            VAR_VIDEO_WALLPAPER,
            tag,
            Arc::new(move |var, old_val, new_val| {
                if let Some(display) = vd_weak.upgrade() {
                    forward_var(&display, var, old_val, new_val)
                } else {
                    Ok(())
                }
            }),
        )?;
    }

    vout.var_set_bool(
        VAR_VIEWPOINT_CHANGEABLE,
        !vd.fmt().projection_mode.is_rectangular(),
    )?;

    Ok(vd)
}

/// Closes a wrapped `VoutDisplay` (`vout_CloseWrapper`).
pub fn vout_close_wrapper(
    vout: &VoutThread,
    vd: &VoutDisplay,
    factory: &dyn VoutDisplayFactory,
) {
    vout_close_wrapper_with_options(vout, vd, factory, WrapperOptions::default());
}

/// Closes a wrapped `VoutDisplay` with explicit `WrapperOptions`.
pub fn vout_close_wrapper_with_options(
    vout: &VoutThread,
    vd: &VoutDisplay,
    factory: &dyn VoutDisplayFactory,
    options: WrapperOptions,
) {
    if options.enable_win32_wallpaper_forward {
        vout.var_del_callback(VAR_VIDEO_WALLPAPER, vd.id());
    }
    factory.delete_display(vd);
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FailingDisplayFactory;

    impl VoutDisplayFactory for FailingDisplayFactory {
        fn create_display(
            &self,
            _vout: &VoutThread,
            _fmt: &VideoFormat,
            _vctx: Option<&VlcVideoContext>,
            _cfg: &VoutDisplayCfg,
            _modlist: &str,
            _owner: VoutDisplayOwner,
        ) -> VlcResult<Arc<VoutDisplay>> {
            Err(VlcError::NotFound("no matching display plugin".to_string()))
        }
    }

    #[test]
    fn open_requires_vout_var_without_splitter_and_uses_splitter_list_when_present() {
        let vout = VoutThread::new();
        let cfg = VoutDisplayCfg::default();
        let fmt = VideoFormat::default();
        let factory = DefaultVoutDisplayFactory;

        let err = match vout_open_wrapper(&vout, None, &cfg, &fmt, None, &factory) {
            Ok(_) => panic!("expected missing vout variable error"),
            Err(e) => e,
        };
        assert_eq!(err, VlcError::NoVar);

        let vd_splitter = vout_open_wrapper(&vout, Some("panoramix"), &cfg, &fmt, None, &factory)
            .expect("splitter modlist should not require vout var");
        assert_eq!(vd_splitter.module_list(), SPLITTER_MODULE_LIST);
        assert_eq!(vout.var_get_bool(VAR_VIEWPOINT_CHANGEABLE), Some(false));
        vout_close_wrapper(&vout, &vd_splitter, &factory);
        assert!(vd_splitter.is_closed());

        vout.set_inherited_var(VAR_VOUT, VlcValue::String("direct3d11,none".to_string()));
        let mut sphere_fmt = VideoFormat::default();
        sphere_fmt.projection_mode = VideoProjectionMode::Equirectangular;
        let vd_inherited = vout_open_wrapper(&vout, None, &cfg, &sphere_fmt, None, &factory)
            .expect("inherited vout var should open display");
        assert_eq!(vd_inherited.module_list(), "direct3d11,none");
        assert_eq!(vout.var_get_bool(VAR_VIEWPOINT_CHANGEABLE), Some(true));
        assert!(vout.debug_logs().iter().any(|m| m == "Opening vout display wrapper"));
        vout_close_wrapper(&vout, &vd_inherited, &factory);
    }

    #[test]
    fn viewpoint_moved_owner_callback_updates_vout() {
        let vout = VoutThread::new();
        vout.set_inherited_var(VAR_VOUT, VlcValue::String("gl".to_string()));
        let cfg = VoutDisplayCfg::default();
        let fmt = VideoFormat {
            projection_mode: VideoProjectionMode::CubemapLayoutStandard,
            ..VideoFormat::default()
        };
        let factory = DefaultVoutDisplayFactory;

        let vd = vout_open_wrapper(&vout, None, &cfg, &fmt, None, &factory)
            .expect("display should open");
        assert_eq!(vout.var_get_bool(VAR_VIEWPOINT_CHANGEABLE), Some(true));
        assert_eq!(vout.last_viewpoint_moved(), None);

        let moved = VlcViewpoint {
            yaw: 45.0,
            pitch: -12.5,
            roll: 0.0,
            fov: 90.0,
        };
        vd.trigger_viewpoint_moved(&moved);
        assert_eq!(vout.last_viewpoint_moved(), Some(moved));

        vout_close_wrapper(&vout, &vd, &factory);
    }

    #[test]
    fn wallpaper_forwarding_and_cleanup_on_close() {
        let vout = VoutThread::new();
        vout.set_inherited_var(VAR_VOUT, VlcValue::String("direct3d11".to_string()));
        vout.set_inherited_var(VAR_VIDEO_WALLPAPER, VlcValue::Bool(false));

        let cfg = VoutDisplayCfg::default();
        let fmt = VideoFormat::default();
        let factory = DefaultVoutDisplayFactory;
        let opts = WrapperOptions {
            enable_win32_wallpaper_forward: true,
        };

        let vd = vout_open_wrapper_with_options(&vout, None, &cfg, &fmt, None, &factory, opts)
            .expect("display should open");

        vout.var_set_bool(VAR_VIDEO_WALLPAPER, true)
            .expect("forwarding video-wallpaper=true should succeed");
        assert_eq!(vd.var_get(VAR_VIDEO_WALLPAPER), Some(VlcValue::Bool(true)));

        vout_close_wrapper_with_options(&vout, &vd, &factory, opts);
        assert!(vd.is_closed());

        vout.var_set_bool(VAR_VIDEO_WALLPAPER, false)
            .expect("updating vout variable after close should succeed");
        assert_eq!(vd.var_get(VAR_VIDEO_WALLPAPER), Some(VlcValue::Bool(true)));
    }

    #[test]
    fn display_creation_failure_skips_variable_setup() {
        let vout = VoutThread::new();
        vout.set_inherited_var(VAR_VOUT, VlcValue::String("nonexistent".to_string()));
        let cfg = VoutDisplayCfg::default();
        let fmt = VideoFormat {
            projection_mode: VideoProjectionMode::Equirectangular,
            ..VideoFormat::default()
        };
        let opts = WrapperOptions {
            enable_win32_wallpaper_forward: true,
        };

        let err = match vout_open_wrapper_with_options(
            &vout,
            None,
            &cfg,
            &fmt,
            None,
            &FailingDisplayFactory,
            opts,
        ) {
            Ok(_) => panic!("expected display creation failure"),
            Err(e) => e,
        };
        assert!(matches!(err, VlcError::NotFound(_)));
        assert_eq!(vout.var_get(VAR_VIDEO_WALLPAPER), None);
        assert_eq!(vout.var_get_bool(VAR_VIEWPOINT_CHANGEABLE), Some(false));
    }
}
