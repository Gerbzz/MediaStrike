//! Pure-Rust port of `videolan/vlc` `src/misc/filter.c` (`filter_t` helpers).
//!
//! Upstream source: `src/misc/filter.c` (~215 LOC), together with the helper
//! definitions from `include/vlc_filter.h` and `include/vlc_video_splitter.h`.
//!
//! License / Provenance:
//! Copyright (C) 2009 Laurent Aimar (and VLC authors / VideoLAN).
//! Ported under the upstream LGPL-2.1-or-later / GPL-2.0-or-later provenance.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// VLC C return code indicating success (`VLC_SUCCESS`).
pub const VLC_SUCCESS: i32 = 0;

/// VLC C return code indicating a generic failure (`VLC_EGENERIC`).
pub const VLC_EGENERIC: i32 = -1;

/// Mask for variable type + flags (`VLC_VAR_TYPE`).
pub const VLC_VAR_TYPE: u32 = 0x00ff;

/// Mask for variable class (`VLC_VAR_CLASS`).
pub const VLC_VAR_CLASS: u32 = 0x00f0;

/// Mask for additive variable flags (`VLC_VAR_FLAGS`).
pub const VLC_VAR_FLAGS: u32 = 0xff00;

/// Void variable type (`VLC_VAR_VOID`).
pub const VLC_VAR_VOID: u32 = 0x0010;

/// Boolean variable type (`VLC_VAR_BOOL`).
pub const VLC_VAR_BOOL: u32 = 0x0020;

/// Integer variable type (`VLC_VAR_INTEGER`).
pub const VLC_VAR_INTEGER: u32 = 0x0030;

/// String variable type (`VLC_VAR_STRING`).
pub const VLC_VAR_STRING: u32 = 0x0040;

/// Float variable type (`VLC_VAR_FLOAT`).
pub const VLC_VAR_FLOAT: u32 = 0x0050;

/// Address variable type (`VLC_VAR_ADDRESS`).
pub const VLC_VAR_ADDRESS: u32 = 0x0070;

/// Coordinate pair variable type (`VLC_VAR_COORDS`).
pub const VLC_VAR_COORDS: u32 = 0x00A0;

/// Variable flag indicating choices exist (`VLC_VAR_HASCHOICE`).
pub const VLC_VAR_HASCHOICE: u32 = 0x0100;

/// Variable flag indicating live command updates without filter restart (`VLC_VAR_ISCOMMAND`).
pub const VLC_VAR_ISCOMMAND: u32 = 0x2000;

/// Variable creation flag to inherit value from parent/config (`VLC_VAR_DOINHERIT`).
pub const VLC_VAR_DOINHERIT: u32 = 0x8000;

static NEXT_OBJECT_ID: AtomicU64 = AtomicU64::new(1);

/// Unique identifier for a registered variable callback.
pub type CallbackId = u64;

/// Thread-safe callback invoked when a VLC object variable changes (`vlc_callback_t`).
pub type VlcCallbackFn =
    Arc<dyn Fn(&str, &VlcValue, &VlcValue) -> VlcResult<()> + Send + Sync>;

/// Registered variable callback handle with an identity for deterministic removal.
#[derive(Clone)]
pub struct VlcCallback {
    pub id: CallbackId,
    pub handler: VlcCallbackFn,
}

impl VlcCallback {
    /// Creates a new callback with an explicit identifier and handler closure.
    pub fn new(
        id: CallbackId,
        handler: impl Fn(&str, &VlcValue, &VlcValue) -> VlcResult<()> + Send + Sync + 'static,
    ) -> Self {
        Self {
            id,
            handler: Arc::new(handler),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum CallbackKey {
    TriggerFilter { filter_id: u64 },
    Custom(CallbackId),
}

#[derive(Clone)]
struct RegisteredCallback {
    key: CallbackKey,
    handler: VlcCallbackFn,
}

#[derive(Clone)]
struct VarSlot {
    var_type: u32,
    value: VlcValue,
    callbacks: Vec<RegisteredCallback>,
}

fn default_value_for_var_type(var_type: u32) -> VlcValue {
    match var_type & VLC_VAR_CLASS {
        VLC_VAR_BOOL => VlcValue::Bool(false),
        VLC_VAR_INTEGER => VlcValue::Int(0),
        VLC_VAR_FLOAT => VlcValue::Float(0.0),
        VLC_VAR_STRING => VlcValue::String(String::new()),
        VLC_VAR_COORDS => VlcValue::Coords { x: 0, y: 0 },
        _ => VlcValue::Void,
    }
}

/// Pure-Rust representation of `vlc_object_t` variable & identity state.
#[derive(Clone)]
pub struct VlcObject {
    id: u64,
    object_type: String,
    vars: Arc<Mutex<BTreeMap<String, VarSlot>>>,
}

impl std::fmt::Debug for VlcObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VlcObject")
            .field("id", &self.id)
            .field("object_type", &self.object_type)
            .finish()
    }
}

impl VlcObject {
    /// Creates a new object instance (`vlc_custom_create` equivalent).
    pub fn new(object_type: impl Into<String>) -> Self {
        Self {
            id: NEXT_OBJECT_ID.fetch_add(1, Ordering::Relaxed),
            object_type: object_type.into(),
            vars: Arc::new(Mutex::new(BTreeMap::new())),
        }
    }

    /// Returns the unique object identifier.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Returns the object type label (e.g., `"blend"`, `"video splitter"`).
    pub fn object_type(&self) -> &str {
        &self.object_type
    }

    /// Creates a variable on this object (`var_Create`).
    ///
    /// If the variable already exists, its flags are merged in `var_type`.
    pub fn var_create(&self, name: &str, var_type: u32) -> VlcResult<()> {
        let mut guard = self
            .vars
            .lock()
            .map_err(|_| VlcError::Generic("object variable lock poisoned".to_string()))?;
        guard
            .entry(name.to_string())
            .and_modify(|slot| {
                slot.var_type |= var_type & VLC_VAR_FLAGS;
            })
            .or_insert_with(|| VarSlot {
                var_type,
                value: default_value_for_var_type(var_type),
                callbacks: Vec::new(),
            });
        Ok(())
    }

    /// Returns the variable type and flags for `name`, or `0` if absent (`var_Type`).
    pub fn var_type(&self, name: &str) -> u32 {
        let Ok(guard) = self.vars.lock() else {
            return 0;
        };
        guard.get(name).map_or(0, |slot| slot.var_type)
    }

    /// Lists all variable names currently defined on this object (`var_GetAllNames`).
    pub fn var_get_all_names(&self) -> Vec<String> {
        let Ok(guard) = self.vars.lock() else {
            return Vec::new();
        };
        guard.keys().cloned().collect()
    }

    /// Reads the current value of variable `name`.
    pub fn var_get(&self, name: &str) -> VlcResult<VlcValue> {
        let guard = self
            .vars
            .lock()
            .map_err(|_| VlcError::Generic("object variable lock poisoned".to_string()))?;
        guard
            .get(name)
            .map(|slot| slot.value.clone())
            .ok_or(VlcError::NoVar)
    }

    /// Updates variable `name` to `newval` and dispatches registered callbacks (`var_Set`).
    ///
    /// Callbacks are invoked outside the variable table lock to prevent deadlocks
    /// when a proxy callback forwards updates to a target filter object.
    pub fn var_set(&self, name: &str, newval: VlcValue) -> VlcResult<()> {
        let (oldval, callbacks) = {
            let mut guard = self
                .vars
                .lock()
                .map_err(|_| VlcError::Generic("object variable lock poisoned".to_string()))?;
            let slot = guard.get_mut(name).ok_or(VlcError::NoVar)?;
            let old = std::mem::replace(&mut slot.value, newval.clone());
            let cbs: Vec<VlcCallbackFn> =
                slot.callbacks.iter().map(|c| Arc::clone(&c.handler)).collect();
            (old, cbs)
        };

        for cb in callbacks {
            cb(name, &oldval, &newval)?;
        }
        Ok(())
    }

    /// Registers a callback on variable `name` (`var_AddCallback`).
    pub fn var_add_callback(&self, name: &str, cb: VlcCallback) -> VlcResult<()> {
        let mut guard = self
            .vars
            .lock()
            .map_err(|_| VlcError::Generic("object variable lock poisoned".to_string()))?;
        let slot = guard.get_mut(name).ok_or(VlcError::NoVar)?;
        slot.callbacks.push(RegisteredCallback {
            key: CallbackKey::Custom(cb.id),
            handler: cb.handler,
        });
        Ok(())
    }

    /// Removes callbacks matching `cb_id` from variable `name` (`var_DelCallback`).
    pub fn var_del_callback(&self, name: &str, cb_id: CallbackId) -> VlcResult<()> {
        let mut guard = self
            .vars
            .lock()
            .map_err(|_| VlcError::Generic("object variable lock poisoned".to_string()))?;
        let slot = guard.get_mut(name).ok_or(VlcError::NoVar)?;
        let key = CallbackKey::Custom(cb_id);
        if let Some(pos) = slot.callbacks.iter().rposition(|c| c.key == key) {
            slot.callbacks.remove(pos);
        }
        Ok(())
    }

    fn var_add_proxy_trigger(&self, name: &str, filter_obj: VlcObject) -> VlcResult<()> {
        let filter_id = filter_obj.id();
        let mut guard = self
            .vars
            .lock()
            .map_err(|_| VlcError::Generic("object variable lock poisoned".to_string()))?;
        let slot = guard.get_mut(name).ok_or(VlcError::NoVar)?;
        slot.callbacks.push(RegisteredCallback {
            key: CallbackKey::TriggerFilter { filter_id },
            handler: Arc::new(move |var_name, oldval, newval| {
                trigger_filter_callback_obj(&filter_obj, var_name, oldval, newval)
            }),
        });
        Ok(())
    }

    fn var_del_proxy_trigger(&self, name: &str, filter_id: u64) -> VlcResult<()> {
        let mut guard = self
            .vars
            .lock()
            .map_err(|_| VlcError::Generic("object variable lock poisoned".to_string()))?;
        let slot = guard.get_mut(name).ok_or(VlcError::NoVar)?;
        let key = CallbackKey::TriggerFilter { filter_id };
        if let Some(pos) = slot.callbacks.iter().rposition(|c| c.key == key) {
            slot.callbacks.remove(pos);
        }
        Ok(())
    }
}

/// Configuration option type registry modeling `config_GetType(name)`.
#[derive(Debug, Clone, Default)]
pub struct ConfigRegistry {
    types: BTreeMap<String, u32>,
}

impl ConfigRegistry {
    /// Creates an empty configuration registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a configuration option name with its VLC variable type (`VLC_VAR_*`).
    pub fn register(&mut self, name: impl Into<String>, var_type: u32) {
        self.types.insert(name.into(), var_type);
    }

    /// Returns the configuration type for `name`, or `0` if unregistered (`config_GetType`).
    pub fn config_get_type(&self, name: &str) -> u32 {
        self.types.get(name).copied().unwrap_or(0)
    }
}

/// Mirrors `TriggerFilterCallback` from `src/misc/filter.c`.
///
/// Forwards a proxied variable update (`newval`) to `filter.obj`.
pub fn trigger_filter_callback(
    filter: &Filter,
    var_name: &str,
    oldval: &VlcValue,
    newval: &VlcValue,
) -> VlcResult<()> {
    trigger_filter_callback_obj(&filter.obj, var_name, oldval, newval)
}

fn trigger_filter_callback_obj(
    filter_obj: &VlcObject,
    var_name: &str,
    _oldval: &VlcValue,
    newval: &VlcValue,
) -> VlcResult<()> {
    filter_obj.var_set(var_name, newval.clone())
}

/// Mirrors `filter_AddProxyCallbacks` from `src/misc/filter.c`.
///
/// Maps all config-backed variables from `filter` onto `obj` (creating them with
/// `VLC_VAR_DOINHERIT | VLC_VAR_ISCOMMAND` if not yet present) and attaches either
/// `TriggerFilterCallback` (for `VLC_VAR_ISCOMMAND` variables) or `restart_cb`
/// (for non-command variables).
pub fn filter_add_proxy_callbacks(
    obj: &VlcObject,
    filter: &Filter,
    config: &ConfigRegistry,
    restart_cb: &VlcCallback,
) {
    let names = filter.obj.var_get_all_names();
    for name in names {
        let var_type = filter.obj.var_type(&name);
        if config.config_get_type(&name) == 0 {
            continue;
        }

        // Create a mapping variable of the filter value if it does not exist.
        // These variables shouldn't be removed on proxy removal as they allow
        // keeping track of the filter state between filter chain resets.
        let not_mapped = obj.var_type(&name) == 0;
        if not_mapped {
            let _ = obj.var_create(&name, var_type | VLC_VAR_DOINHERIT | VLC_VAR_ISCOMMAND);
        }

        if (var_type & VLC_VAR_ISCOMMAND) != 0 {
            let _ = obj.var_add_proxy_trigger(&name, filter.obj.clone());
        } else {
            let _ = obj.var_add_callback(&name, restart_cb.clone());
        }
    }
}

/// Mirrors `filter_DelProxyCallbacks` from `src/misc/filter.c`.
///
/// Unbinds proxy callbacks previously attached by [`filter_add_proxy_callbacks`]
/// without removing the mapped variables on `obj`.
pub fn filter_del_proxy_callbacks(obj: &VlcObject, filter: &Filter, restart_cb_id: CallbackId) {
    let names = filter.obj.var_get_all_names();
    for name in names {
        if (obj.var_type(&name) & VLC_VAR_ISCOMMAND) == 0 {
            continue;
        }
        let filter_var_type = filter.obj.var_type(&name);

        if (filter_var_type & VLC_VAR_ISCOMMAND) != 0 {
            let _ = obj.var_del_proxy_trigger(&name, filter.obj.id());
        } else if filter_var_type != 0 {
            let _ = obj.var_del_callback(&name, restart_cb_id);
        }
    }
}

/// Pure-Rust representation of `video_format_t`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
    pub i_frame_rate: u32,
    pub i_frame_rate_base: u32,
    pub palette: Option<Vec<u32>>,
}

impl VideoFormat {
    /// Initializes a `VideoFormat` with `i_chroma` (`video_format_Init`).
    pub fn init(chroma: VlcFourcc) -> Self {
        Self {
            i_chroma: chroma,
            ..Self::default()
        }
    }

    /// Deep-copies `src` including any palette (`video_format_Copy`).
    pub fn copy_from(&mut self, src: &VideoFormat) {
        *self = src.clone();
    }

    /// Releases palette storage and zeroes all fields (`video_format_Clean`).
    pub fn clean(&mut self) {
        *self = Self::default();
    }

    /// Returns `true` if `self` and `other` share the same chroma FourCC.
    pub fn is_same_chroma(&self, other: &VideoFormat) -> bool {
        self.i_chroma == other.i_chroma
    }
}

/// Checks whether two video formats have the same chroma (`video_format_IsSameChroma`).
pub fn video_format_is_same_chroma(f1: &VideoFormat, f2: &VideoFormat) -> bool {
    f1.i_chroma == f2.i_chroma
}

/// Pure-Rust representation of `es_format_t`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub i_cat: EsCategory,
    pub i_codec: VlcFourcc,
    pub i_original_fourcc: VlcFourcc,
    pub i_id: i32,
    pub i_group: i32,
    pub i_priority: i32,
    pub video: VideoFormat,
    pub i_bitrate: u32,
    pub i_profile: i32,
    pub i_level: i32,
    pub b_packetized: bool,
}

impl EsFormat {
    /// Initializes an `EsFormat` for category `cat` and codec `codec` (`es_format_Init`).
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            i_cat: cat,
            i_codec: codec,
            i_id: -1,
            i_group: -1,
            i_priority: 0,
            video: VideoFormat::init(codec),
            ..Self::default()
        }
    }
}

/// Pure-Rust representation of `picture_t` with RGBA/planar pixel storage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Vec<u8>>,
    pub pts: VlcTick,
}

impl Picture {
    /// Allocates a zero-filled packed 4-bytes-per-pixel picture matching `format`.
    pub fn new_from_format(format: &VideoFormat) -> Self {
        let byte_len = (format.i_width as usize)
            .saturating_mul(format.i_height as usize)
            .saturating_mul(4);
        Self {
            format: format.clone(),
            planes: vec![vec![0u8; byte_len]],
            pts: VLC_TICK_INVALID,
        }
    }
}

/// Loaded module descriptor (`module_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleInfo {
    pub name: String,
    pub capability: String,
}

/// Video blend callback (`vlc_filter_operations::blend_video`).
pub type BlendVideoFn =
    Arc<dyn Fn(&mut Filter, &mut Picture, &Picture, i32, i32, i32) + Send + Sync>;

/// Filter lifecycle / processing callbacks (`struct vlc_filter_operations`).
#[derive(Clone, Default)]
pub struct FilterOperations {
    pub blend_video: Option<BlendVideoFn>,
    pub flush: Option<Arc<dyn Fn(&mut Filter) + Send + Sync>>,
    pub close: Option<Arc<dyn Fn(&mut Filter) + Send + Sync>>,
}

/// Pluggable loader mimicking `vlc_filter_LoadModule`.
pub type FilterModuleLoader =
    Arc<dyn Fn(&mut Filter, &str, Option<&str>, bool) -> Option<ModuleInfo> + Send + Sync>;

/// Pure-Rust representation of `filter_t` (and `vlc_blender_t`).
pub struct Filter {
    pub obj: VlcObject,
    pub p_module: Option<ModuleInfo>,
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub b_allow_fmt_out_change: bool,
    pub psz_name: Option<String>,
    pub ops: Option<FilterOperations>,
    module_loader: FilterModuleLoader,
}

/// Type alias matching `typedef filter_t vlc_blender_t;` in `include/vlc_filter.h`.
pub type VlcBlender = Filter;

impl Filter {
    /// Overrides the module loader used by `vlc_filter_load_module`.
    pub fn set_module_loader(&mut self, loader: FilterModuleLoader) {
        self.module_loader = loader;
    }
}

/// Default built-in `"video blending"` module loader supporting packed 4-byte-per-pixel
/// alpha compositing.
pub fn default_blend_module_loader() -> FilterModuleLoader {
    Arc::new(|filter, cap, name, _strict| {
        if cap != "video blending" {
            return None;
        }
        filter.ops = Some(FilterOperations {
            blend_video: Some(Arc::new(|_f, dst, src, dst_x, dst_y, alpha| {
                blend_rgba_planes(dst, src, dst_x, dst_y, alpha);
            })),
            flush: None,
            close: None,
        });
        Some(ModuleInfo {
            name: name.unwrap_or("blend").to_string(),
            capability: cap.to_string(),
        })
    })
}

fn blend_rgba_planes(
    dst: &mut Picture,
    src: &Picture,
    dst_x: i32,
    dst_y: i32,
    alpha: i32,
) {
    let (Some(dst_buf), Some(src_buf)) = (dst.planes.first_mut(), src.planes.first()) else {
        return;
    };
    let dst_w = dst.format.i_width as i64;
    let dst_h = dst.format.i_height as i64;
    let src_w = src.format.i_visible_width.max(src.format.i_width) as i64;
    let src_h = src.format.i_visible_height.max(src.format.i_height) as i64;
    let src_stride_px = src.format.i_width.max(src.format.i_visible_width) as i64;
    if dst_w <= 0 || dst_h <= 0 || src_w <= 0 || src_h <= 0 || src_stride_px <= 0 {
        return;
    }

    let global_alpha = alpha.clamp(0, 255) as u32;
    for sy in 0..src_h {
        let dy = dst_y as i64 + sy;
        if dy < 0 || dy >= dst_h {
            continue;
        }
        for sx in 0..src_w {
            let dx = dst_x as i64 + sx;
            if dx < 0 || dx >= dst_w {
                continue;
            }
            let src_idx = ((sy * src_stride_px + sx) * 4) as usize;
            let dst_idx = ((dy * dst_w + dx) * 4) as usize;
            if src_idx + 3 >= src_buf.len() || dst_idx + 3 >= dst_buf.len() {
                continue;
            }
            let eff_a = (src_buf[src_idx + 3] as u32 * global_alpha + 127) / 255;
            let inv_a = 255 - eff_a;
            for c in 0..3 {
                let s = src_buf[src_idx + c] as u32;
                let d = dst_buf[dst_idx + c] as u32;
                dst_buf[dst_idx + c] = ((s * eff_a + d * inv_a + 127) / 255) as u8;
            }
            let da = dst_buf[dst_idx + 3] as u32;
            dst_buf[dst_idx + 3] = (eff_a + (da * inv_a + 127) / 255).min(255) as u8;
        }
    }
}

/// Loads a filter module onto `filter` (`vlc_filter_LoadModule`).
pub fn vlc_filter_load_module(
    filter: &mut Filter,
    cap: &str,
    name: Option<&str>,
    strict: bool,
) -> Option<ModuleInfo> {
    let loader = Arc::clone(&filter.module_loader);
    (loader)(filter, cap, name, strict)
}

/// Unloads the filter's active module and invokes `ops.close` if present (`vlc_filter_UnloadModule`).
pub fn vlc_filter_unload_module(filter: &mut Filter) {
    if filter.p_module.is_some() {
        if let Some(close_cb) = filter.ops.as_ref().and_then(|ops| ops.close.clone()) {
            close_cb(filter);
        }
        filter.p_module = None;
        filter.ops = None;
    }
}

/// Unloads and deletes a filter (`vlc_filter_Delete`).
pub fn vlc_filter_delete(mut filter: Filter) {
    vlc_filter_unload_module(&mut filter);
}

/// Mirrors `filter_NewBlend` from `src/misc/filter.c`.
///
/// Creates a `VlcBlender` initialized with `VIDEO_ES` formats and destination chroma
/// `dst_chroma.i_chroma`. Module loading is deferred until [`filter_configure_blend`].
pub fn filter_new_blend(
    _parent: Option<&VlcObject>,
    dst_chroma: &VideoFormat,
) -> VlcResult<VlcBlender> {
    filter_new_blend_with_loader(dst_chroma, default_blend_module_loader())
}

/// Creates a `VlcBlender` with an explicit module loader (useful for custom modules or tests).
pub fn filter_new_blend_with_loader(
    dst_chroma: &VideoFormat,
    loader: FilterModuleLoader,
) -> VlcResult<VlcBlender> {
    let fmt_in = EsFormat::init(EsCategory::Video, VlcFourcc(0));
    let mut fmt_out = EsFormat::init(EsCategory::Video, VlcFourcc(0));
    fmt_out.i_codec = dst_chroma.i_chroma;
    fmt_out.video.i_chroma = dst_chroma.i_chroma;

    Ok(Filter {
        obj: VlcObject::new("blend"),
        p_module: None,
        fmt_in,
        fmt_out,
        b_allow_fmt_out_change: false,
        psz_name: None,
        ops: None,
        module_loader: loader,
    })
}

/// Mirrors `filter_ConfigureBlend` from `src/misc/filter.c`.
///
/// Reloads the blend module if already loaded and `src` chroma changed, updates
/// `fmt_in` and `fmt_out` dimensions, and loads the `"video blending"` module if needed.
pub fn filter_configure_blend(
    blend: &mut VlcBlender,
    dst_width: i32,
    dst_height: i32,
    src: &VideoFormat,
) -> VlcResult<()> {
    let w = u32::try_from(dst_width)
        .map_err(|_| VlcError::InvalidArg("negative dst_width".to_string()))?;
    let h = u32::try_from(dst_height)
        .map_err(|_| VlcError::InvalidArg("negative dst_height".to_string()))?;

    if blend.p_module.is_some() && !video_format_is_same_chroma(&blend.fmt_in.video, src) {
        // The chroma is not the same, we need to reload the blend module.
        vlc_filter_unload_module(blend);
        blend.p_module = None;
    }

    blend.fmt_in.i_codec = src.i_chroma;
    blend.fmt_in.video = src.clone();

    blend.fmt_out.video.i_width = w;
    blend.fmt_out.video.i_visible_width = w;
    blend.fmt_out.video.i_height = h;
    blend.fmt_out.video.i_visible_height = h;

    if blend.p_module.is_none() {
        blend.p_module = vlc_filter_load_module(blend, "video blending", None, false);
    }
    if blend.p_module.is_none() {
        return Err(VlcError::Generic(
            "unable to load video blending module".to_string(),
        ));
    }
    if blend
        .ops
        .as_ref()
        .and_then(|ops| ops.blend_video.as_ref())
        .is_none()
    {
        return Err(VlcError::Generic(
            "loaded blend module did not provide blend_video operation".to_string(),
        ));
    }
    Ok(())
}

/// Mirrors `filter_Blend` from `src/misc/filter.c`.
///
/// Blends `src` onto `dst` at `(dst_x, dst_y)` with opacity `alpha` (`0..=255`).
pub fn filter_blend(
    blend: &mut VlcBlender,
    dst: &mut Picture,
    dst_x: i32,
    dst_y: i32,
    src: &Picture,
    alpha: i32,
) -> VlcResult<()> {
    if blend.p_module.is_none() {
        return Err(VlcError::Generic("blend module not loaded".to_string()));
    }
    let blend_fn = blend
        .ops
        .as_ref()
        .and_then(|ops| ops.blend_video.clone())
        .ok_or_else(|| VlcError::Generic("missing blend_video operation".to_string()))?;

    (blend_fn)(blend, dst, src, dst_x, dst_y, alpha);
    Ok(())
}

/// Mirrors `filter_DeleteBlend` from `src/misc/filter.c`.
pub fn filter_delete_blend(blend: VlcBlender) {
    vlc_filter_delete(blend);
}

/// Output stream descriptor for a video splitter (`video_splitter_output_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoSplitterOutput {
    pub fmt: VideoFormat,
    pub psz_module: Option<String>,
}

/// Filter callback for a video splitter (`pf_filter`).
pub type VideoSplitterFilterFn =
    Arc<dyn Fn(&mut VideoSplitter, &mut [Option<Picture>], &Picture) -> VlcResult<()> + Send + Sync>;

/// Close callback for a video splitter module.
pub type VideoSplitterCloseFn = Arc<dyn Fn(&mut VideoSplitter) + Send + Sync>;

/// Pluggable loader mimicking `module_need(..., "video splitter", name, true)`.
pub type SplitterModuleLoader =
    Arc<dyn Fn(&mut VideoSplitter, &str, Option<&str>, bool) -> Option<ModuleInfo> + Send + Sync>;

/// Pure-Rust representation of `video_splitter_t`.
pub struct VideoSplitter {
    pub obj: VlcObject,
    pub p_module: Option<ModuleInfo>,
    pub fmt: VideoFormat,
    pub outputs: Vec<VideoSplitterOutput>,
    pub pf_filter: Option<VideoSplitterFilterFn>,
    pub pf_close: Option<VideoSplitterCloseFn>,
}

/// Mirrors `video_splitter_New` from `src/misc/filter.c`.
///
/// Allocates a `VideoSplitter`, copies `fmt`, and probes `"video splitter"` modules
/// via `loader`. On module load failure, cleans up via [`video_splitter_delete`] and
/// returns `Err(VlcError::NotFound(...))`.
pub fn video_splitter_new(
    _parent: Option<&VlcObject>,
    name: Option<&str>,
    fmt: &VideoFormat,
    loader: &SplitterModuleLoader,
) -> VlcResult<VideoSplitter> {
    let mut splitter = VideoSplitter {
        obj: VlcObject::new("video splitter"),
        p_module: None,
        fmt: VideoFormat::default(),
        outputs: Vec::new(),
        pf_filter: None,
        pf_close: None,
    };
    splitter.fmt.copy_from(fmt);

    splitter.p_module = (loader)(&mut splitter, "video splitter", name, true);
    if splitter.p_module.is_none() {
        video_splitter_delete(splitter);
        return Err(VlcError::NotFound(format!(
            "video splitter module {:?}",
            name.unwrap_or("")
        )));
    }
    Ok(splitter)
}

/// Mirrors `video_splitter_Delete` from `src/misc/filter.c`.
pub fn video_splitter_delete(mut splitter: VideoSplitter) {
    if splitter.p_module.is_some() {
        if let Some(close_cb) = splitter.pf_close.clone() {
            close_cb(&mut splitter);
        }
        splitter.p_module = None;
    }
    splitter.fmt.clean();
}

/// Allocates output pictures for every configured splitter output (`video_splitter_NewPicture`).
pub fn video_splitter_new_picture(splitter: &VideoSplitter) -> VlcResult<Vec<Picture>> {
    Ok(splitter
        .outputs
        .iter()
        .map(|out| Picture::new_from_format(&out.fmt))
        .collect())
}

/// Dispatches `src` through the splitter's `pf_filter` (`video_splitter_Filter`).
pub fn video_splitter_filter(
    splitter: &mut VideoSplitter,
    dst: &mut [Option<Picture>],
    src: &Picture,
) -> VlcResult<()> {
    let filter_fn = splitter
        .pf_filter
        .clone()
        .ok_or_else(|| VlcError::Generic("video splitter has no pf_filter".to_string()))?;
    (filter_fn)(splitter, dst, src)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn proxy_callbacks_command_and_restart_lifecycle() {
        let obj = VlcObject::new("vout");
        let filter = Filter {
            obj: VlcObject::new("adjust"),
            p_module: None,
            fmt_in: EsFormat::init(EsCategory::Video, VlcFourcc(0)),
            fmt_out: EsFormat::init(EsCategory::Video, VlcFourcc(0)),
            b_allow_fmt_out_change: false,
            psz_name: None,
            ops: None,
            module_loader: default_blend_module_loader(),
        };

        filter
            .obj
            .var_create("contrast", VLC_VAR_FLOAT | VLC_VAR_ISCOMMAND)
            .unwrap();
        filter
            .obj
            .var_create("mode", VLC_VAR_INTEGER)
            .unwrap();
        filter
            .obj
            .var_create("ephemeral", VLC_VAR_BOOL | VLC_VAR_ISCOMMAND)
            .unwrap();

        let mut config = ConfigRegistry::new();
        config.register("contrast", VLC_VAR_FLOAT);
        config.register("mode", VLC_VAR_INTEGER);
        // "ephemeral" intentionally omitted from config -> must be skipped.

        let restarts = Arc::new(AtomicUsize::new(0));
        let restarts_clone = Arc::clone(&restarts);
        let restart_cb = VlcCallback::new(42, move |_name, _old, _new| {
            restarts_clone.fetch_add(1, Ordering::SeqCst);
            Ok(())
        });

        filter_add_proxy_callbacks(&obj, &filter, &config, &restart_cb);

        assert_eq!(obj.var_type("ephemeral"), 0);
        assert_ne!(obj.var_type("contrast") & VLC_VAR_ISCOMMAND, 0);
        assert_ne!(obj.var_type("mode") & VLC_VAR_DOINHERIT, 0);

        obj.var_set("contrast", VlcValue::Float(1.5)).unwrap();
        assert_eq!(filter.obj.var_get("contrast").unwrap(), VlcValue::Float(1.5));
        assert_eq!(restarts.load(Ordering::SeqCst), 0);

        obj.var_set("mode", VlcValue::Int(2)).unwrap();
        assert_eq!(restarts.load(Ordering::SeqCst), 1);

        filter_del_proxy_callbacks(&obj, &filter, restart_cb.id);

        // Mapped variables remain on `obj` to preserve state across chain resets,
        // while callbacks no longer forward or trigger restarts.
        obj.var_set("contrast", VlcValue::Float(2.0)).unwrap();
        obj.var_set("mode", VlcValue::Int(3)).unwrap();
        assert_eq!(filter.obj.var_get("contrast").unwrap(), VlcValue::Float(1.5));
        assert_eq!(restarts.load(Ordering::SeqCst), 1);
        assert_eq!(obj.var_get("contrast").unwrap(), VlcValue::Float(2.0));
    }

    #[test]
    fn blend_new_configure_and_reload_on_chroma_change() {
        let rgba = VlcFourcc::from_bytes(*b"RGBA");
        let yuva = VlcFourcc::from_bytes(*b"YUVA");
        let bgra = VlcFourcc::from_bytes(*b"BGRA");

        let loads = Arc::new(AtomicUsize::new(0));
        let closes = Arc::new(AtomicUsize::new(0));
        let loads_c = Arc::clone(&loads);
        let closes_c = Arc::clone(&closes);

        let loader: FilterModuleLoader = Arc::new(move |f, cap, _name, _strict| {
            loads_c.fetch_add(1, Ordering::SeqCst);
            let closes_inner = Arc::clone(&closes_c);
            f.ops = Some(FilterOperations {
                blend_video: Some(Arc::new(|_, _, _, _, _, _| {})),
                flush: None,
                close: Some(Arc::new(move |_| {
                    closes_inner.fetch_add(1, Ordering::SeqCst);
                })),
            });
            Some(ModuleInfo {
                name: "test-blend".to_string(),
                capability: cap.to_string(),
            })
        });

        let dst_fmt = VideoFormat::init(rgba);
        let mut blend = filter_new_blend_with_loader(&dst_fmt, loader).unwrap();
        assert!(blend.p_module.is_none());
        assert_eq!(blend.fmt_out.i_codec, rgba);
        assert_eq!(blend.fmt_out.video.i_chroma, rgba);

        let mut src_fmt = VideoFormat::init(yuva);
        src_fmt.i_width = 16;
        src_fmt.i_height = 16;
        filter_configure_blend(&mut blend, 64, 48, &src_fmt).unwrap();
        assert_eq!(loads.load(Ordering::SeqCst), 1);
        assert_eq!(closes.load(Ordering::SeqCst), 0);
        assert_eq!(blend.fmt_out.video.i_visible_width, 64);
        assert_eq!(blend.fmt_out.video.i_visible_height, 48);

        // Same chroma must reuse the loaded module.
        filter_configure_blend(&mut blend, 128, 72, &src_fmt).unwrap();
        assert_eq!(loads.load(Ordering::SeqCst), 1);
        assert_eq!(closes.load(Ordering::SeqCst), 0);

        // Changed chroma must unload and reload the blend module.
        let src_bgra = VideoFormat::init(bgra);
        filter_configure_blend(&mut blend, 128, 72, &src_bgra).unwrap();
        assert_eq!(closes.load(Ordering::SeqCst), 1);
        assert_eq!(loads.load(Ordering::SeqCst), 2);

        filter_delete_blend(blend);
        assert_eq!(closes.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn blend_configure_failure_and_unloaded_blend_error() {
        let rgba = VlcFourcc::from_bytes(*b"RGBA");
        let failing_loader: FilterModuleLoader = Arc::new(|_, _, _, _| None);
        let dst_fmt = VideoFormat::init(rgba);
        let mut blend = filter_new_blend_with_loader(&dst_fmt, failing_loader).unwrap();

        let mut src_fmt = VideoFormat::init(rgba);
        src_fmt.i_width = 4;
        src_fmt.i_height = 4;
        let mut dst_pic = Picture::new_from_format(&src_fmt);
        let src_pic = Picture::new_from_format(&src_fmt);

        assert!(filter_blend(&mut blend, &mut dst_pic, 0, 0, &src_pic, 255).is_err());
        assert!(filter_configure_blend(&mut blend, 4, 4, &src_fmt).is_err());
        assert!(blend.p_module.is_none());
    }

    #[test]
    fn blend_pixels_alpha_compositing() {
        let rgba = VlcFourcc::from_bytes(*b"RGBA");
        let mut dst_fmt = VideoFormat::init(rgba);
        dst_fmt.i_width = 2;
        dst_fmt.i_height = 2;
        let mut src_fmt = VideoFormat::init(rgba);
        src_fmt.i_width = 2;
        src_fmt.i_height = 2;
        src_fmt.i_visible_width = 2;
        src_fmt.i_visible_height = 2;

        let mut blend = filter_new_blend(None, &dst_fmt).unwrap();
        filter_configure_blend(&mut blend, 2, 2, &src_fmt).unwrap();

        let mut dst_pic = Picture::new_from_format(&dst_fmt);
        // Fill dst with opaque blue [0, 0, 200, 255].
        for px in dst_pic.planes[0].chunks_exact_mut(4) {
            px.copy_from_slice(&[0, 0, 200, 255]);
        }

        let mut src_pic = Picture::new_from_format(&src_fmt);
        // Fill src with opaque red [200, 0, 0, 255].
        for px in src_pic.planes[0].chunks_exact_mut(4) {
            px.copy_from_slice(&[200, 0, 0, 255]);
        }

        // Offset (1, 1) clips 3 of 4 pixels; alpha = 128 blends roughly 50/50 on pixel (1, 1).
        filter_blend(&mut blend, &mut dst_pic, 1, 1, &src_pic, 128).unwrap();
        assert_eq!(&dst_pic.planes[0][0..4], &[0, 0, 200, 255]);
        let blended = &dst_pic.planes[0][12..16];
        assert!((99..=101).contains(&blended[0]));
        assert_eq!(blended[1], 0);
        assert!((99..=101).contains(&blended[2]));
        assert_eq!(blended[3], 255);

        filter_delete_blend(blend);
    }

    #[test]
    fn video_splitter_new_filter_and_delete() {
        let mut fmt = VideoFormat::init(VlcFourcc::from_bytes(*b"I420"));
        fmt.i_width = 4;
        fmt.i_height = 2;

        let failing_loader: SplitterModuleLoader = Arc::new(|_, _, _, _| None);
        assert!(video_splitter_new(None, Some("missing"), &fmt, &failing_loader).is_err());

        let closed = Arc::new(AtomicUsize::new(0));
        let closed_c = Arc::clone(&closed);
        let ok_loader: SplitterModuleLoader = Arc::new(move |sp, cap, name, _strict| {
            let mut left = sp.fmt.clone();
            left.i_width /= 2;
            let mut right = sp.fmt.clone();
            right.i_width /= 2;
            sp.outputs = vec![
                VideoSplitterOutput {
                    fmt: left,
                    psz_module: None,
                },
                VideoSplitterOutput {
                    fmt: right,
                    psz_module: None,
                },
            ];
            sp.pf_filter = Some(Arc::new(|sp_ref, dst, src| {
                for (idx, out) in sp_ref.outputs.iter().enumerate() {
                    let mut pic = Picture::new_from_format(&out.fmt);
                    pic.pts = src.pts;
                    dst[idx] = Some(pic);
                }
                Ok(())
            }));
            let c = Arc::clone(&closed_c);
            sp.pf_close = Some(Arc::new(move |_| {
                c.fetch_add(1, Ordering::SeqCst);
            }));
            Some(ModuleInfo {
                name: name.unwrap_or("wall").to_string(),
                capability: cap.to_string(),
            })
        });

        let mut splitter = video_splitter_new(None, Some("wall"), &fmt, &ok_loader).unwrap();
        let prealloc = video_splitter_new_picture(&splitter).unwrap();
        assert_eq!(prealloc.len(), 2);
        assert_eq!(prealloc[0].format.i_width, 2);

        let mut src = Picture::new_from_format(&fmt);
        src.pts = vlc_tick_from_ms(40);
        let mut dst = vec![None, None];
        video_splitter_filter(&mut splitter, &mut dst, &src).unwrap();
        assert_eq!(dst[0].as_ref().unwrap().pts, vlc_tick_from_ms(40));
        assert_eq!(dst[1].as_ref().unwrap().format.i_width, 2);

        video_splitter_delete(splitter);
        assert_eq!(closed.load(Ordering::SeqCst), 1);
    }
}
