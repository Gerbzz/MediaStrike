//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/variables.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/util/variables.hpp`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with VLC / MediaStrike LGPL-2.1-or-later & GPL-2.0-or-later)
//!
//! Provides type traits mapping Rust primitive types to VLC variable types
//! (`VlcVarTypeTraits`), a generic observable VLC variable wrapper
//! (`QVlcVariable`), and concrete specializations (`QVlcBool`, `QVlcString`,
//! `QVlcFloat`, `QVlcInteger`) backed by a thread-safe VLC variable object
//! store and queued UI-thread event dispatch.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Bitmask extracting the full variable type and class (`VLC_VAR_TYPE`).
pub const VLC_VAR_TYPE: u32 = 0x00ff;
/// Bitmask extracting the variable type class (`VLC_VAR_CLASS`).
pub const VLC_VAR_CLASS: u32 = 0x00f0;
/// Bitmask extracting additive variable flags (`VLC_VAR_FLAGS`).
pub const VLC_VAR_FLAGS: u32 = 0xff00;

/// Void variable type (`VLC_VAR_VOID`).
pub const VLC_VAR_VOID: u32 = 0x0010;
/// Boolean variable type (`VLC_VAR_BOOL`).
pub const VLC_VAR_BOOL: u32 = 0x0020;
/// 64-bit integer variable type (`VLC_VAR_INTEGER`).
pub const VLC_VAR_INTEGER: u32 = 0x0030;
/// UTF-8 string variable type (`VLC_VAR_STRING`).
pub const VLC_VAR_STRING: u32 = 0x0040;
/// Single-precision float variable type (`VLC_VAR_FLOAT`).
pub const VLC_VAR_FLOAT: u32 = 0x0050;
/// Opaque address variable type (`VLC_VAR_ADDRESS`).
pub const VLC_VAR_ADDRESS: u32 = 0x0070;
/// 2D coordinate pair variable type (`VLC_VAR_COORDS`).
pub const VLC_VAR_COORDS: u32 = 0x00A0;

/// Type traits converting between VLC `VlcValue` (`vlc_value_t`) and native Rust types.
///
/// Mirrors `template<typename T> struct VLCVarTypeTraits`.
pub trait VlcVarTypeTraits: Clone + PartialEq + Default + Send + 'static {
    /// VLC variable class constant (`VLC_VAR_*`).
    const VAR_TYPE: u32;

    /// Extracts a typed value from a `VlcValue`.
    fn from_value(value: &VlcValue) -> VlcResult<Self>;

    /// Converts this value into a `VlcValue`.
    fn to_value(&self) -> VlcValue;

    /// Releases resources associated with a `VlcValue` (no-op in safe Rust).
    fn release_value(_value: VlcValue) {}
}

impl VlcVarTypeTraits for String {
    const VAR_TYPE: u32 = VLC_VAR_STRING;

    fn from_value(value: &VlcValue) -> VlcResult<Self> {
        match value {
            VlcValue::String(s) => Ok(s.clone()),
            _ => Err(VlcError::BadVar),
        }
    }

    fn to_value(&self) -> VlcValue {
        VlcValue::String(self.clone())
    }
}

impl VlcVarTypeTraits for bool {
    const VAR_TYPE: u32 = VLC_VAR_BOOL;

    fn from_value(value: &VlcValue) -> VlcResult<Self> {
        match value {
            VlcValue::Bool(b) => Ok(*b),
            _ => Err(VlcError::BadVar),
        }
    }

    fn to_value(&self) -> VlcValue {
        VlcValue::Bool(*self)
    }
}

impl VlcVarTypeTraits for i64 {
    const VAR_TYPE: u32 = VLC_VAR_INTEGER;

    fn from_value(value: &VlcValue) -> VlcResult<Self> {
        match value {
            VlcValue::Int(i) => Ok(*i),
            _ => Err(VlcError::BadVar),
        }
    }

    fn to_value(&self) -> VlcValue {
        VlcValue::Int(*self)
    }
}

impl VlcVarTypeTraits for f32 {
    const VAR_TYPE: u32 = VLC_VAR_FLOAT;

    fn from_value(value: &VlcValue) -> VlcResult<Self> {
        match value {
            VlcValue::Float(f) => Ok(*f),
            _ => Err(VlcError::BadVar),
        }
    }

    fn to_value(&self) -> VlcValue {
        VlcValue::Float(*self)
    }
}

/// Callback invoked when a variable on a `VlcVarObject` is modified.
///
/// Arguments: `(object_id, variable_name, old_value, new_value)`.
pub type VlcVarCallback =
    Arc<dyn Fn(u64, &str, &VlcValue, &VlcValue) -> VlcResult<()> + Send + Sync>;

#[derive(Clone)]
struct VarEntry {
    var_type: u32,
    value: VlcValue,
    ref_count: usize,
    callbacks: Vec<(u64, VlcVarCallback)>,
}

/// Thread-safe VLC object variable table (`vlc_object_t` variable storage).
pub struct VlcVarObject {
    id: u64,
    vars: Mutex<HashMap<String, VarEntry>>,
    next_cb_id: AtomicU64,
}

static NEXT_OBJECT_ID: AtomicU64 = AtomicU64::new(1);

impl Default for VlcVarObject {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcVarObject {
    /// Creates a new empty variable object with a unique object ID.
    pub fn new() -> Self {
        Self {
            id: NEXT_OBJECT_ID.fetch_add(1, Ordering::Relaxed),
            vars: Mutex::new(HashMap::new()),
            next_cb_id: AtomicU64::new(1),
        }
    }

    /// Returns this object's unique identifier.
    pub fn id(&self) -> u64 {
        self.id
    }

    fn default_value_for_type(var_type: u32) -> VlcResult<VlcValue> {
        match var_type & VLC_VAR_CLASS {
            VLC_VAR_VOID => Ok(VlcValue::Void),
            VLC_VAR_BOOL => Ok(VlcValue::Bool(false)),
            VLC_VAR_INTEGER => Ok(VlcValue::Int(0)),
            VLC_VAR_STRING => Ok(VlcValue::String(String::new())),
            VLC_VAR_FLOAT => Ok(VlcValue::Float(0.0)),
            VLC_VAR_COORDS => Ok(VlcValue::Coords { x: 0, y: 0 }),
            _ => Err(VlcError::BadVar),
        }
    }

    fn value_matches_class(var_type: u32, val: &VlcValue) -> bool {
        matches!(
            (var_type & VLC_VAR_CLASS, val),
            (VLC_VAR_VOID, VlcValue::Void)
                | (VLC_VAR_BOOL, VlcValue::Bool(_))
                | (VLC_VAR_INTEGER, VlcValue::Int(_))
                | (VLC_VAR_STRING, VlcValue::String(_))
                | (VLC_VAR_FLOAT, VlcValue::Float(_))
                | (VLC_VAR_COORDS, VlcValue::Coords { .. })
        )
    }

    /// Creates or increments the reference count of a variable (`var_Create`).
    pub fn var_create(&self, name: &str, var_type: u32) -> VlcResult<()> {
        let default_val = Self::default_value_for_type(var_type)?;
        self.var_create_with_value(name, var_type, default_val)
    }

    /// Creates a variable and initializes it to `initial` if newly created.
    pub fn var_create_with_value(
        &self,
        name: &str,
        var_type: u32,
        initial: VlcValue,
    ) -> VlcResult<()> {
        if !Self::value_matches_class(var_type, &initial) {
            return Err(VlcError::BadVar);
        }
        let mut vars = self
            .vars
            .lock()
            .map_err(|_| VlcError::Generic("variable lock poisoned".to_string()))?;
        if let Some(entry) = vars.get_mut(name) {
            if (entry.var_type & VLC_VAR_CLASS) != (var_type & VLC_VAR_CLASS) {
                return Err(VlcError::BadVar);
            }
            entry.var_type |= var_type & VLC_VAR_FLAGS;
            entry.ref_count = entry.ref_count.saturating_add(1);
            return Ok(());
        }
        vars.insert(
            name.to_string(),
            VarEntry {
                var_type,
                value: initial,
                ref_count: 1,
                callbacks: Vec::new(),
            },
        );
        Ok(())
    }

    /// Decrements a variable's reference count and removes it when zero (`var_Destroy`).
    pub fn var_destroy(&self, name: &str) -> VlcResult<()> {
        let mut vars = self
            .vars
            .lock()
            .map_err(|_| VlcError::Generic("variable lock poisoned".to_string()))?;
        let Some(entry) = vars.get_mut(name) else {
            return Err(VlcError::NoVar);
        };
        if entry.ref_count <= 1 {
            vars.remove(name);
        } else {
            entry.ref_count -= 1;
        }
        Ok(())
    }

    /// Returns the variable type and flags (`var_Type`), or `0` if not found.
    pub fn var_type(&self, name: &str) -> u32 {
        let Ok(vars) = self.vars.lock() else {
            return 0;
        };
        vars.get(name).map_or(0, |e| e.var_type)
    }

    /// Reads the current value of a variable (`var_Get`).
    pub fn var_get(&self, name: &str) -> VlcResult<VlcValue> {
        let vars = self
            .vars
            .lock()
            .map_err(|_| VlcError::Generic("variable lock poisoned".to_string()))?;
        vars.get(name)
            .map(|e| e.value.clone())
            .ok_or(VlcError::NoVar)
    }

    /// Updates a variable's value and fires registered callbacks (`var_Set`).
    pub fn var_set(&self, name: &str, new_val: VlcValue) -> VlcResult<()> {
        let (old_val, callbacks) = {
            let mut vars = self
                .vars
                .lock()
                .map_err(|_| VlcError::Generic("variable lock poisoned".to_string()))?;
            let Some(entry) = vars.get_mut(name) else {
                return Err(VlcError::NoVar);
            };
            if !Self::value_matches_class(entry.var_type, &new_val) {
                return Err(VlcError::BadVar);
            }
            let old = entry.value.clone();
            entry.value = new_val.clone();
            let cbs: Vec<VlcVarCallback> =
                entry.callbacks.iter().map(|(_, cb)| Arc::clone(cb)).collect();
            (old, cbs)
        };

        for cb in callbacks {
            cb(self.id, name, &old_val, &new_val)?;
        }
        Ok(())
    }

    /// Registers a change callback on `name` (`var_AddCallback`), returning its token.
    pub fn var_add_callback(&self, name: &str, cb: VlcVarCallback) -> VlcResult<u64> {
        let mut vars = self
            .vars
            .lock()
            .map_err(|_| VlcError::Generic("variable lock poisoned".to_string()))?;
        let Some(entry) = vars.get_mut(name) else {
            return Err(VlcError::NoVar);
        };
        let cb_id = self.next_cb_id.fetch_add(1, Ordering::Relaxed);
        entry.callbacks.push((cb_id, cb));
        Ok(cb_id)
    }

    /// Removes a previously registered callback (`var_DelCallback`).
    pub fn var_del_callback(&self, name: &str, cb_id: u64) -> VlcResult<()> {
        let mut vars = self
            .vars
            .lock()
            .map_err(|_| VlcError::Generic("variable lock poisoned".to_string()))?;
        let Some(entry) = vars.get_mut(name) else {
            return Err(VlcError::NoVar);
        };
        let before = entry.callbacks.len();
        entry.callbacks.retain(|(id, _)| *id != cb_id);
        if entry.callbacks.len() == before {
            return Err(VlcError::NotFound(format!("callback {cb_id} on {name}")));
        }
        Ok(())
    }
}

/// Safe Rust equivalent of `VLCObjectHolder` from `varcommon_p.hpp`.
#[derive(Clone, Default)]
pub struct VlcObjectHolder {
    object: Option<Arc<VlcVarObject>>,
}

impl VlcObjectHolder {
    /// Creates an empty object holder.
    pub fn new(object: Option<Arc<VlcVarObject>>) -> Self {
        Self { object }
    }

    /// Returns a reference to the held object, if any.
    pub fn get(&self) -> Option<&Arc<VlcVarObject>> {
        self.object.as_ref()
    }

    /// Replaces the held object.
    pub fn reset(&mut self, object: Option<Arc<VlcVarObject>>) {
        self.object = object;
    }

    /// Releases the held object reference.
    pub fn clear(&mut self) {
        self.object = None;
    }

    /// Returns `true` if an object is currently held.
    pub fn is_valid(&self) -> bool {
        self.object.is_some()
    }
}

/// Listener handle returned when subscribing to `value_changed`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ListenerId(pub u64);

type ValueChangedListener<T> = Box<dyn FnMut(&T) + Send>;

/// Generic Qt-style observer for a typed VLC object variable.
///
/// Mirrors `template<typename Derived, typename BaseType> class QVLCVariable`.
pub struct QVlcVariable<T: VlcVarTypeTraits> {
    object: VlcObjectHolder,
    property: String,
    value: T,
    callback_id: Option<u64>,
    queued_updates: Arc<Mutex<VecDeque<(u64, T)>>>,
    listeners: Vec<(ListenerId, ValueChangedListener<T>)>,
    next_listener_id: u64,
}

impl<T: VlcVarTypeTraits> QVlcVariable<T> {
    /// Creates a new variable observer bound to `property` without immediately attaching
    /// (specializations call `reset_object` during construction).
    pub fn new_unbound(property: impl Into<String>) -> Self {
        Self {
            object: VlcObjectHolder::default(),
            property: property.into(),
            value: T::default(),
            callback_id: None,
            queued_updates: Arc::new(Mutex::new(VecDeque::new())),
            listeners: Vec::new(),
            next_listener_id: 1,
        }
    }

    /// Creates a new variable observer and immediately attaches to `object`.
    pub fn new(object: Option<Arc<VlcVarObject>>, property: impl Into<String>) -> Self {
        let mut var = Self::new_unbound(property);
        let _ = var.reset_object(object);
        var
    }

    /// Returns the observed property name.
    pub fn property_name(&self) -> &str {
        &self.property
    }

    /// Returns `true` if currently bound to a valid VLC object.
    pub fn has_object(&self) -> bool {
        self.object.is_valid()
    }

    /// Changes the observed VLC object (`resetObject`).
    ///
    /// Detaches from any previous object, validates the variable type on the new object,
    /// reads the initial value, emits `value_changed`, increments the variable refcount,
    /// and registers the `value_modified` callback.
    pub fn reset_object(&mut self, object: Option<Arc<VlcVarObject>>) -> VlcResult<()> {
        self.clear_object();
        let Some(obj) = object else {
            return Ok(());
        };

        self.object.reset(Some(Arc::clone(&obj)));
        let var_type = obj.var_type(&self.property);
        if var_type == 0 {
            self.object.clear();
            return Err(VlcError::NoVar);
        }
        if (var_type & VLC_VAR_CLASS) != T::VAR_TYPE {
            self.object.clear();
            return Err(VlcError::BadVar);
        }

        if let Ok(current_val) = obj.var_get(&self.property) {
            if let Ok(typed) = T::from_value(&current_val) {
                self.value = typed;
                self.emit_value_changed();
            }
        }

        obj.var_create(&self.property, T::VAR_TYPE)?;

        let queue = Arc::clone(&self.queued_updates);
        let cb: VlcVarCallback = Arc::new(move |obj_id, _name, _old_val, new_val| {
            let typed = T::from_value(new_val)?;
            let mut q = queue
                .lock()
                .map_err(|_| VlcError::Generic("queued update lock poisoned".to_string()))?;
            q.push_back((obj_id, typed));
            Ok(())
        });

        let cb_id = obj.var_add_callback(&self.property, cb)?;
        self.callback_id = Some(cb_id);
        Ok(())
    }

    /// Detaches callbacks, destroys the held variable reference, and clears the object (`clearObject`).
    pub fn clear_object(&mut self) {
        if let Some(obj) = self.object.get().cloned() {
            if let Some(cb_id) = self.callback_id.take() {
                let _ = obj.var_del_callback(&self.property, cb_id);
            }
            let _ = obj.var_destroy(&self.property);
            self.object.clear();
        }
        if let Ok(mut q) = self.queued_updates.lock() {
            q.clear();
        }
    }

    /// Returns the cached value, or `T::default()` when no object is bound (`getValue`).
    pub fn get_value(&self) -> T {
        if !self.object.is_valid() {
            return T::default();
        }
        self.value.clone()
    }

    /// Writes a new value to the bound VLC object (`setValueInternal`).
    pub fn set_value_internal(&self, value: T) -> VlcResult<()> {
        let Some(obj) = self.object.get() else {
            return Ok(());
        };
        let vlc_value = value.to_value();
        let res = obj.var_set(&self.property, vlc_value.clone());
        T::release_value(vlc_value);
        res
    }

    /// Handles a queued variable update on the UI thread (`onValueChangedInternal`).
    pub fn on_value_changed_internal(&mut self, object_id: u64, value: T) {
        let Some(obj) = self.object.get() else {
            return;
        };
        if obj.id() != object_id {
            return;
        }
        if self.value != value {
            self.value = value;
            self.emit_value_changed();
        }
    }

    /// Processes all pending queued variable-change notifications (`Qt::QueuedConnection`).
    ///
    /// Returns the number of queued updates dispatched.
    pub fn process_events(&mut self) -> usize {
        let drained: Vec<(u64, T)> = {
            let Ok(mut q) = self.queued_updates.lock() else {
                return 0;
            };
            q.drain(..).collect()
        };
        let count = drained.len();
        for (obj_id, val) in drained {
            self.on_value_changed_internal(obj_id, val);
        }
        count
    }

    /// Registers a listener for the `valueChanged` signal.
    pub fn connect_value_changed<F>(&mut self, listener: F) -> ListenerId
    where
        F: FnMut(&T) + Send + 'static,
    {
        let id = ListenerId(self.next_listener_id);
        self.next_listener_id = self.next_listener_id.saturating_add(1);
        self.listeners.push((id, Box::new(listener)));
        id
    }

    /// Removes a previously registered `valueChanged` listener.
    pub fn disconnect_value_changed(&mut self, id: ListenerId) -> bool {
        let before = self.listeners.len();
        self.listeners.retain(|(lid, _)| *lid != id);
        self.listeners.len() != before
    }

    fn emit_value_changed(&mut self) {
        let val = &self.value;
        for (_, cb) in &mut self.listeners {
            cb(val);
        }
    }
}

impl<T: VlcVarTypeTraits> Drop for QVlcVariable<T> {
    fn drop(&mut self) {
        self.clear_object();
    }
}

/// Specialization of `QVlcVariable` for `bool` (`QVLCBool`).
pub struct QVlcBool {
    inner: QVlcVariable<bool>,
}

impl QVlcBool {
    /// Constructs a boolean variable observer bound to `property` on `object`.
    pub fn new(object: Option<Arc<VlcVarObject>>, property: impl Into<String>) -> Self {
        Self {
            inner: QVlcVariable::new(object, property),
        }
    }

    /// Reads the current boolean value (`getValue`).
    pub fn get_value(&self) -> bool {
        self.inner.get_value()
    }

    /// Sets the boolean value on the bound VLC object (`setValue`).
    pub fn set_value(&mut self, value: bool) -> VlcResult<()> {
        self.inner.set_value_internal(value)?;
        self.inner.process_events();
        Ok(())
    }

    /// Rebinds to a new VLC object (`resetObject`).
    pub fn reset_object(&mut self, object: Option<Arc<VlcVarObject>>) -> VlcResult<()> {
        self.inner.reset_object(object)
    }

    /// Detaches from the current VLC object (`clearObject`).
    pub fn clear_object(&mut self) {
        self.inner.clear_object();
    }

    /// Processes any queued external changes from the VLC variable thread.
    pub fn process_events(&mut self) -> usize {
        self.inner.process_events()
    }

    /// Connects a listener to `valueChanged`.
    pub fn connect_value_changed<F>(&mut self, listener: F) -> ListenerId
    where
        F: FnMut(&bool) + Send + 'static,
    {
        self.inner.connect_value_changed(listener)
    }

    /// Disconnects a `valueChanged` listener.
    pub fn disconnect_value_changed(&mut self, id: ListenerId) -> bool {
        self.inner.disconnect_value_changed(id)
    }

    /// Returns `true` if bound to an active object.
    pub fn has_object(&self) -> bool {
        self.inner.has_object()
    }
}

/// Specialization of `QVlcVariable` for `String` (`QVLCString`).
pub struct QVlcString {
    inner: QVlcVariable<String>,
}

impl QVlcString {
    /// Constructs a string variable observer bound to `property` on `object`.
    pub fn new(object: Option<Arc<VlcVarObject>>, property: impl Into<String>) -> Self {
        Self {
            inner: QVlcVariable::new(object, property),
        }
    }

    /// Reads the current string value (`getValue`).
    pub fn get_value(&self) -> String {
        self.inner.get_value()
    }

    /// Sets the string value on the bound VLC object (`setValue`).
    pub fn set_value(&mut self, value: impl Into<String>) -> VlcResult<()> {
        self.inner.set_value_internal(value.into())?;
        self.inner.process_events();
        Ok(())
    }

    /// Rebinds to a new VLC object (`resetObject`).
    pub fn reset_object(&mut self, object: Option<Arc<VlcVarObject>>) -> VlcResult<()> {
        self.inner.reset_object(object)
    }

    /// Detaches from the current VLC object (`clearObject`).
    pub fn clear_object(&mut self) {
        self.inner.clear_object();
    }

    /// Processes any queued external changes from the VLC variable thread.
    pub fn process_events(&mut self) -> usize {
        self.inner.process_events()
    }

    /// Connects a listener to `valueChanged`.
    pub fn connect_value_changed<F>(&mut self, listener: F) -> ListenerId
    where
        F: FnMut(&String) + Send + 'static,
    {
        self.inner.connect_value_changed(listener)
    }

    /// Disconnects a `valueChanged` listener.
    pub fn disconnect_value_changed(&mut self, id: ListenerId) -> bool {
        self.inner.disconnect_value_changed(id)
    }

    /// Returns `true` if bound to an active object.
    pub fn has_object(&self) -> bool {
        self.inner.has_object()
    }
}

/// Specialization of `QVlcVariable` for `f32` (`QVLCFloat`).
pub struct QVlcFloat {
    inner: QVlcVariable<f32>,
}

impl QVlcFloat {
    /// Constructs a float variable observer bound to `property` on `object`.
    pub fn new(object: Option<Arc<VlcVarObject>>, property: impl Into<String>) -> Self {
        Self {
            inner: QVlcVariable::new(object, property),
        }
    }

    /// Reads the current float value (`getValue`).
    pub fn get_value(&self) -> f32 {
        self.inner.get_value()
    }

    /// Sets the float value on the bound VLC object (`setValue`).
    pub fn set_value(&mut self, value: f32) -> VlcResult<()> {
        self.inner.set_value_internal(value)?;
        self.inner.process_events();
        Ok(())
    }

    /// Rebinds to a new VLC object (`resetObject`).
    pub fn reset_object(&mut self, object: Option<Arc<VlcVarObject>>) -> VlcResult<()> {
        self.inner.reset_object(object)
    }

    /// Detaches from the current VLC object (`clearObject`).
    pub fn clear_object(&mut self) {
        self.inner.clear_object();
    }

    /// Processes any queued external changes from the VLC variable thread.
    pub fn process_events(&mut self) -> usize {
        self.inner.process_events()
    }

    /// Connects a listener to `valueChanged`.
    pub fn connect_value_changed<F>(&mut self, listener: F) -> ListenerId
    where
        F: FnMut(&f32) + Send + 'static,
    {
        self.inner.connect_value_changed(listener)
    }

    /// Disconnects a `valueChanged` listener.
    pub fn disconnect_value_changed(&mut self, id: ListenerId) -> bool {
        self.inner.disconnect_value_changed(id)
    }

    /// Returns `true` if bound to an active object.
    pub fn has_object(&self) -> bool {
        self.inner.has_object()
    }
}

/// Specialization of `QVlcVariable` for `i64` (`QVLCInteger`).
pub struct QVlcInteger {
    inner: QVlcVariable<i64>,
}

impl QVlcInteger {
    /// Constructs an integer variable observer bound to `property` on `object`.
    pub fn new(object: Option<Arc<VlcVarObject>>, property: impl Into<String>) -> Self {
        Self {
            inner: QVlcVariable::new(object, property),
        }
    }

    /// Reads the current integer value (`getValue`).
    pub fn get_value(&self) -> i64 {
        self.inner.get_value()
    }

    /// Sets the integer value on the bound VLC object (`setValue`).
    pub fn set_value(&mut self, value: i64) -> VlcResult<()> {
        self.inner.set_value_internal(value)?;
        self.inner.process_events();
        Ok(())
    }

    /// Rebinds to a new VLC object (`resetObject`).
    pub fn reset_object(&mut self, object: Option<Arc<VlcVarObject>>) -> VlcResult<()> {
        self.inner.reset_object(object)
    }

    /// Detaches from the current VLC object (`clearObject`).
    pub fn clear_object(&mut self) {
        self.inner.clear_object();
    }

    /// Processes any queued external changes from the VLC variable thread.
    pub fn process_events(&mut self) -> usize {
        self.inner.process_events()
    }

    /// Connects a listener to `valueChanged`.
    pub fn connect_value_changed<F>(&mut self, listener: F) -> ListenerId
    where
        F: FnMut(&i64) + Send + 'static,
    {
        self.inner.connect_value_changed(listener)
    }

    /// Disconnects a `valueChanged` listener.
    pub fn disconnect_value_changed(&mut self, id: ListenerId) -> bool {
        self.inner.disconnect_value_changed(id)
    }

    /// Returns `true` if bound to an active object.
    pub fn has_object(&self) -> bool {
        self.inner.has_object()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicI64};

    #[test]
    fn type_traits_roundtrip_all_supported_types() {
        assert_eq!(<String as VlcVarTypeTraits>::VAR_TYPE, VLC_VAR_STRING);
        assert_eq!(<bool as VlcVarTypeTraits>::VAR_TYPE, VLC_VAR_BOOL);
        assert_eq!(<i64 as VlcVarTypeTraits>::VAR_TYPE, VLC_VAR_INTEGER);
        assert_eq!(<f32 as VlcVarTypeTraits>::VAR_TYPE, VLC_VAR_FLOAT);

        let s = String::from("vlc-qt");
        let sv = s.to_value();
        assert_eq!(String::from_value(&sv).unwrap(), "vlc-qt");
        assert!(bool::from_value(&sv).is_err());

        let bv = true.to_value();
        assert!(bool::from_value(&bv).unwrap());

        let iv = (-42_i64).to_value();
        assert_eq!(i64::from_value(&iv).unwrap(), -42);

        let fv = 1.25_f32.to_value();
        assert_eq!(f32::from_value(&fv).unwrap(), 1.25_f32);
    }

    #[test]
    fn specializations_observe_and_update_variables() {
        let obj = Arc::new(VlcVarObject::new());
        obj.var_create_with_value("mute", VLC_VAR_BOOL, VlcValue::Bool(true))
            .unwrap();
        obj.var_create_with_value("volume", VLC_VAR_INTEGER, VlcValue::Int(100))
            .unwrap();
        obj.var_create_with_value("rate", VLC_VAR_FLOAT, VlcValue::Float(1.0))
            .unwrap();
        obj.var_create_with_value(
            "aspect-ratio",
            VLC_VAR_STRING,
            VlcValue::String("16:9".to_string()),
        )
        .unwrap();

        let mut q_mute = QVlcBool::new(Some(Arc::clone(&obj)), "mute");
        let mut q_vol = QVlcInteger::new(Some(Arc::clone(&obj)), "volume");
        let mut q_rate = QVlcFloat::new(Some(Arc::clone(&obj)), "rate");
        let mut q_ar = QVlcString::new(Some(Arc::clone(&obj)), "aspect-ratio");

        assert!(q_mute.get_value());
        assert_eq!(q_vol.get_value(), 100);
        assert_eq!(q_rate.get_value(), 1.0);
        assert_eq!(q_ar.get_value(), "16:9");

        let mute_seen = Arc::new(AtomicBool::new(true));
        let mute_seen_cb = Arc::clone(&mute_seen);
        q_mute.connect_value_changed(move |v| {
            mute_seen_cb.store(*v, Ordering::SeqCst);
        });

        let vol_seen = Arc::new(AtomicI64::new(0));
        let vol_seen_cb = Arc::clone(&vol_seen);
        q_vol.connect_value_changed(move |v| {
            vol_seen_cb.store(*v, Ordering::SeqCst);
        });

        q_mute.set_value(false).unwrap();
        assert!(!q_mute.get_value());
        assert!(!mute_seen.load(Ordering::SeqCst));

        // External var_set queues update until process_events runs on UI thread.
        obj.var_set("volume", VlcValue::Int(256)).unwrap();
        assert_eq!(q_vol.get_value(), 100);
        assert_eq!(q_vol.process_events(), 1);
        assert_eq!(q_vol.get_value(), 256);
        assert_eq!(vol_seen.load(Ordering::SeqCst), 256);

        q_rate.set_value(1.5).unwrap();
        assert_eq!(q_rate.get_value(), 1.5);

        q_ar.set_value("4:3").unwrap();
        assert_eq!(q_ar.get_value(), "4:3");
    }

    #[test]
    fn missing_or_mismatched_variable_clears_object_and_returns_default() {
        let obj = Arc::new(VlcVarObject::new());
        obj.var_create_with_value("flag", VLC_VAR_BOOL, VlcValue::Bool(true))
            .unwrap();

        let missing = QVlcInteger::new(Some(Arc::clone(&obj)), "does-not-exist");
        assert!(!missing.has_object());
        assert_eq!(missing.get_value(), 0);

        let mut wrong_type = QVlcString::new(None, "flag");
        let err = wrong_type.reset_object(Some(Arc::clone(&obj))).unwrap_err();
        assert_eq!(err, VlcError::BadVar);
        assert!(!wrong_type.has_object());
        assert_eq!(wrong_type.get_value(), "");
    }

    #[test]
    fn rebinding_and_dropping_cleans_up_callbacks_and_refcounts() {
        let obj1 = Arc::new(VlcVarObject::new());
        let obj2 = Arc::new(VlcVarObject::new());
        obj1.var_create_with_value("speed", VLC_VAR_FLOAT, VlcValue::Float(1.0))
            .unwrap();
        obj2.var_create_with_value("speed", VLC_VAR_FLOAT, VlcValue::Float(2.0))
            .unwrap();

        {
            let mut obs = QVlcFloat::new(Some(Arc::clone(&obj1)), "speed");
            assert_eq!(obs.get_value(), 1.0);

            obs.reset_object(Some(Arc::clone(&obj2))).unwrap();
            assert_eq!(obs.get_value(), 2.0);

            // Updates on obj1 must no longer affect obs after rebinding to obj2.
            obj1.var_set("speed", VlcValue::Float(9.0)).unwrap();
            assert_eq!(obs.process_events(), 0);
            assert_eq!(obs.get_value(), 2.0);
        }

        // After drop, obs released its variable refcount; original owner refcount remains intact.
        assert_eq!(obj1.var_get("speed").unwrap(), VlcValue::Float(9.0));
        assert_eq!(obj2.var_get("speed").unwrap(), VlcValue::Float(2.0));
        obj1.var_destroy("speed").unwrap();
        obj2.var_destroy("speed").unwrap();
        assert_eq!(obj1.var_type("speed"), 0);
        assert_eq!(obj2.var_type("speed"), 0);
    }
}
