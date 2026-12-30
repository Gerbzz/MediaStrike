//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/variables.cpp`
//! (along with its companion template interface in `modules/gui/qt/util/variables.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/util/variables.cpp` (Copyright (C) 2019 VLC authors and VideoLAN)
//! - License: GNU General Public License as published by the Free Software Foundation;
//!   either version 2 of the License, or (at your option) any later version (GPL-2.0-or-later).
//!
//! This module implements the typed VLC variable observers (`QVLCBool`, `QVLCString`,
//! `QVLCFloat`, `QVLCInteger`), the generic `QVLCVariable<T>` observer, `VlcVarTypeTraits`,
//! and a self-contained thread-safe `VlcObjectVarStore` mirroring VLC's `var_*` API.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};

use crate::prelude::*;

/// Variable type constants matching `include/vlc_variables.h` (`VLC_VAR_*`).
pub const VLC_VAR_VOID: u32 = 0x0010;
pub const VLC_VAR_BOOL: u32 = 0x0020;
pub const VLC_VAR_INTEGER: u32 = 0x0030;
pub const VLC_VAR_STRING: u32 = 0x0040;
pub const VLC_VAR_FLOAT: u32 = 0x0050;
pub const VLC_VAR_COORDS: u32 = 0x00A0;
pub const VLC_VAR_CLASS: u32 = 0x00F0;
pub const VLC_VAR_ISCOMMAND: u32 = 0x2000;

static NEXT_OBJECT_ID: AtomicU64 = AtomicU64::new(1);
static NEXT_CALLBACK_ID: AtomicU64 = AtomicU64::new(1);

/// Type traits converting between VLC dynamic `VlcValue`s and concrete Rust types,
/// mirroring `VLCVarTypeTraits<T>` in `modules/gui/qt/util/variables.hpp`.
pub trait VlcVarTypeTraits: Clone + PartialEq + Default + Send + Sync + 'static {
    /// VLC variable class constant (`VLC_VAR_BOOL`, `VLC_VAR_STRING`, etc.).
    const VAR_TYPE: u32;

    /// Extracts a typed Rust value from a `VlcValue`.
    fn from_value(value: &VlcValue) -> VlcResult<Self>;

    /// Wraps this Rust value into a `VlcValue`.
    fn to_value(&self) -> VlcValue;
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

/// Callback invoked when a variable's value changes on a `VlcObjectVarStore`.
/// Arguments: `(object_id, var_name, old_value, new_value)`.
pub type VarCallbackFn = Arc<dyn Fn(u64, &str, &VlcValue, &VlcValue) + Send + Sync>;

#[derive(Clone)]
struct VarCallbackEntry {
    id: u64,
    callback: VarCallbackFn,
}

#[derive(Clone)]
struct VarEntry {
    var_type: u32,
    value: VlcValue,
    usage_count: usize,
    callbacks: Vec<VarCallbackEntry>,
}

/// Self-contained thread-safe VLC object variable store (`vlc_object_t` variable table).
///
/// Mirrors VLC's `var_Create`, `var_Destroy`, `var_Type`, `var_Get`, `var_Set`,
/// `var_AddCallback`, and `var_DelCallback` semantics without global state or unsafe FFI.
pub struct VlcObjectVarStore {
    id: u64,
    vars: Mutex<HashMap<String, VarEntry>>,
}

impl Default for VlcObjectVarStore {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcObjectVarStore {
    /// Creates a new empty variable store with a unique object ID.
    pub fn new() -> Self {
        Self {
            id: NEXT_OBJECT_ID.fetch_add(1, Ordering::Relaxed),
            vars: Mutex::new(HashMap::new()),
        }
    }

    /// Returns the unique object identifier for this variable store.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Creates a variable (or increments its usage reference count if it already exists),
    /// matching `var_Create`.
    pub fn var_create(&self, name: &str, var_type: u32) -> VlcResult<()> {
        let var_class = var_type & VLC_VAR_CLASS;
        let default_val = default_value_for_type(var_class)?;

        let mut vars = self.vars.lock().map_err(|_| VlcError::Generic("mutex poisoned".into()))?;
        if let Some(entry) = vars.get_mut(name) {
            if (entry.var_type & VLC_VAR_CLASS) != var_class {
                return Err(VlcError::BadVar);
            }
            entry.var_type |= var_type & !VLC_VAR_CLASS;
            entry.usage_count = entry.usage_count.saturating_add(1);
        } else {
            vars.insert(
                name.to_owned(),
                VarEntry {
                    var_type,
                    value: default_val,
                    usage_count: 1,
                    callbacks: Vec::new(),
                },
            );
        }
        Ok(())
    }

    /// Decrements a variable's usage reference count and removes it when zero,
    /// matching `var_Destroy`.
    pub fn var_destroy(&self, name: &str) -> VlcResult<()> {
        let mut vars = self.vars.lock().map_err(|_| VlcError::Generic("mutex poisoned".into()))?;
        let should_remove = match vars.get_mut(name) {
            Some(entry) => {
                entry.usage_count = entry.usage_count.saturating_sub(1);
                entry.usage_count == 0
            }
            None => return Err(VlcError::NoVar),
        };
        if should_remove {
            vars.remove(name);
        }
        Ok(())
    }

    /// Returns the variable type flags (`0` if not found), matching `var_Type`.
    pub fn var_type(&self, name: &str) -> u32 {
        let Ok(vars) = self.vars.lock() else {
            return 0;
        };
        vars.get(name).map_or(0, |entry| entry.var_type)
    }

    /// Reads the current `VlcValue` of `name`, matching `var_Get`.
    pub fn var_get(&self, name: &str) -> VlcResult<VlcValue> {
        let vars = self.vars.lock().map_err(|_| VlcError::Generic("mutex poisoned".into()))?;
        vars.get(name).map(|e| e.value.clone()).ok_or(VlcError::NoVar)
    }

    /// Sets the value of `name` and invokes registered callbacks outside the lock,
    /// matching `var_Set`.
    pub fn var_set(&self, name: &str, new_value: VlcValue) -> VlcResult<()> {
        let (old_value, callbacks) = {
            let mut vars =
                self.vars.lock().map_err(|_| VlcError::Generic("mutex poisoned".into()))?;
            let entry = vars.get_mut(name).ok_or(VlcError::NoVar)?;
            let var_class = entry.var_type & VLC_VAR_CLASS;
            if value_var_class(&new_value) != var_class {
                return Err(VlcError::BadVar);
            }
            let old = std::mem::replace(&mut entry.value, new_value.clone());
            (old, entry.callbacks.clone())
        };

        for cb in callbacks {
            (cb.callback)(self.id, name, &old_value, &new_value);
        }
        Ok(())
    }

    /// Registers a change callback for `name` and returns its callback ID,
    /// matching `var_AddCallback`.
    pub fn var_add_callback(&self, name: &str, callback: VarCallbackFn) -> VlcResult<u64> {
        let mut vars = self.vars.lock().map_err(|_| VlcError::Generic("mutex poisoned".into()))?;
        let entry = vars.get_mut(name).ok_or(VlcError::NoVar)?;
        let id = NEXT_CALLBACK_ID.fetch_add(1, Ordering::Relaxed);
        entry.callbacks.push(VarCallbackEntry { id, callback });
        Ok(id)
    }

    /// Unregisters a previously registered callback by its ID, matching `var_DelCallback`.
    pub fn var_del_callback(&self, name: &str, callback_id: u64) -> VlcResult<()> {
        let mut vars = self.vars.lock().map_err(|_| VlcError::Generic("mutex poisoned".into()))?;
        let entry = vars.get_mut(name).ok_or(VlcError::NoVar)?;
        let prev_len = entry.callbacks.len();
        entry.callbacks.retain(|c| c.id != callback_id);
        if entry.callbacks.len() == prev_len {
            Err(VlcError::NotFound(format!("callback {callback_id} on {name}")))
        } else {
            Ok(())
        }
    }
}

fn default_value_for_type(var_class: u32) -> VlcResult<VlcValue> {
    match var_class {
        VLC_VAR_VOID => Ok(VlcValue::Void),
        VLC_VAR_BOOL => Ok(VlcValue::Bool(false)),
        VLC_VAR_INTEGER => Ok(VlcValue::Int(0)),
        VLC_VAR_STRING => Ok(VlcValue::String(String::new())),
        VLC_VAR_FLOAT => Ok(VlcValue::Float(0.0)),
        VLC_VAR_COORDS => Ok(VlcValue::Coords { x: 0, y: 0 }),
        _ => Err(VlcError::BadVar),
    }
}

fn value_var_class(value: &VlcValue) -> u32 {
    match value {
        VlcValue::Void => VLC_VAR_VOID,
        VlcValue::Bool(_) => VLC_VAR_BOOL,
        VlcValue::Int(_) => VLC_VAR_INTEGER,
        VlcValue::String(_) => VLC_VAR_STRING,
        VlcValue::Float(_) => VLC_VAR_FLOAT,
        VlcValue::Coords { .. } => VLC_VAR_COORDS,
    }
}

/// Listener callback invoked whenever a `QVLCVariable`'s observed value changes.
pub type ValueChangedListener<T> = Arc<dyn Fn(&T) + Send + Sync>;

struct ListenerEntry<T> {
    id: u64,
    listener: ValueChangedListener<T>,
}

struct QVLCVariableState<T: VlcVarTypeTraits> {
    object: Option<Arc<VlcObjectVarStore>>,
    property: String,
    value: T,
    callback_id: Option<u64>,
    listeners: Vec<ListenerEntry<T>>,
}

/// Generic observer for a typed VLC object variable,
/// mirroring `QVLCVariable<Derived, BaseType>` in `modules/gui/qt/util/variables.hpp`.
pub struct QVLCVariable<T: VlcVarTypeTraits> {
    property: String,
    state: Arc<Mutex<QVLCVariableState<T>>>,
}

impl<T: VlcVarTypeTraits> QVLCVariable<T> {
    /// Creates a new unattached `QVLCVariable` observing `property`.
    pub fn new(property: impl Into<String>) -> Self {
        let property = property.into();
        let state = QVLCVariableState {
            object: None,
            property: property.clone(),
            value: T::default(),
            callback_id: None,
            listeners: Vec::new(),
        };
        Self {
            property,
            state: Arc::new(Mutex::new(state)),
        }
    }

    /// Returns the observed property name.
    pub fn property(&self) -> &str {
        &self.property
    }

    /// Returns `true` if currently attached to a VLC variable object.
    pub fn has_object(&self) -> bool {
        self.state
            .lock()
            .map(|s| s.object.is_some())
            .unwrap_or(false)
    }

    /// Changes the VLC object being observed, mirroring `QVLCVariable::resetObject`.
    ///
    /// Detaches from any previous object, validates that the variable exists on the new
    /// object and matches `T::VAR_TYPE`, reads its initial value (emitting `valueChanged`),
    /// and registers a callback for future updates.
    pub fn reset_object(&self, object: Option<Arc<VlcObjectVarStore>>) -> VlcResult<()> {
        self.clear_object();

        let Some(obj) = object else {
            return Ok(());
        };

        let var_type = obj.var_type(&self.property);
        if var_type == 0 {
            return Err(VlcError::NoVar);
        }
        if (var_type & VLC_VAR_CLASS) != T::VAR_TYPE {
            return Err(VlcError::BadVar);
        }

        let initial_value = match obj.var_get(&self.property) {
            Ok(raw) => Some(T::from_value(&raw)?),
            Err(_) => None,
        };

        obj.var_create(&self.property, T::VAR_TYPE)?;

        let weak_state: Weak<Mutex<QVLCVariableState<T>>> = Arc::downgrade(&self.state);
        let cb: VarCallbackFn = Arc::new(move |object_id, _name, _old_val, new_val| {
            let Some(state_arc) = weak_state.upgrade() else {
                return;
            };
            let Ok(typed_val) = T::from_value(new_val) else {
                return;
            };
            on_value_changed_internal(&state_arc, object_id, typed_val);
        });

        let cb_id = match obj.var_add_callback(&self.property, cb) {
            Ok(id) => id,
            Err(err) => {
                let _ = obj.var_destroy(&self.property);
                return Err(err);
            }
        };

        let (emit_initial, listeners) = {
            let mut state = self
                .state
                .lock()
                .map_err(|_| VlcError::Generic("mutex poisoned".into()))?;
            state.object = Some(Arc::clone(&obj));
            state.callback_id = Some(cb_id);
            if let Some(val) = initial_value {
                state.value = val.clone();
                let listeners = state
                    .listeners
                    .iter()
                    .map(|l| Arc::clone(&l.listener))
                    .collect::<Vec<_>>();
                (Some(val), listeners)
            } else {
                (None, Vec::new())
            }
        };

        if let Some(val) = emit_initial {
            for listener in listeners {
                listener(&val);
            }
        }

        Ok(())
    }

    /// Detaches from the currently observed object, unregistering its callback and
    /// releasing its variable usage count, mirroring `QVLCVariable::clearObject`.
    pub fn clear_object(&self) {
        let (prev_obj, prev_cb, prop) = {
            let Ok(mut state) = self.state.lock() else {
                return;
            };
            let obj = state.object.take();
            let cb = state.callback_id.take();
            (obj, cb, state.property.clone())
        };

        if let Some(obj) = prev_obj {
            if let Some(cb_id) = prev_cb {
                let _ = obj.var_del_callback(&prop, cb_id);
            }
            let _ = obj.var_destroy(&prop);
        }
    }

    /// Returns the cached value if an object is attached, or `T::default()` otherwise,
    /// mirroring `QVLCVariable::getValue`.
    pub fn get_value(&self) -> T {
        let Ok(state) = self.state.lock() else {
            return T::default();
        };
        if state.object.is_none() {
            T::default()
        } else {
            state.value.clone()
        }
    }

    /// Sets the variable on the attached object, mirroring `QVLCVariable::setValueInternal`.
    pub fn set_value_internal(&self, value: T) -> VlcResult<()> {
        let obj = {
            let state = self
                .state
                .lock()
                .map_err(|_| VlcError::Generic("mutex poisoned".into()))?;
            match &state.object {
                Some(obj) => Arc::clone(obj),
                None => return Ok(()),
            }
        };

        let vlc_val = value.to_value();
        obj.var_set(&self.property, vlc_val)
    }

    /// Connects a listener to the `valueChanged` signal and returns a listener ID.
    pub fn connect_value_changed<F>(&self, listener: F) -> u64
    where
        F: Fn(&T) + Send + Sync + 'static,
    {
        let id = NEXT_CALLBACK_ID.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut state) = self.state.lock() {
            state.listeners.push(ListenerEntry {
                id,
                listener: Arc::new(listener),
            });
        }
        id
    }

    /// Disconnects a previously registered `valueChanged` listener by ID.
    pub fn disconnect_value_changed(&self, listener_id: u64) {
        if let Ok(mut state) = self.state.lock() {
            state.listeners.retain(|entry| entry.id != listener_id);
        }
    }
}

impl<T: VlcVarTypeTraits> Drop for QVLCVariable<T> {
    fn drop(&mut self) {
        self.clear_object();
    }
}

fn on_value_changed_internal<T: VlcVarTypeTraits>(
    state_arc: &Arc<Mutex<QVLCVariableState<T>>>,
    object_id: u64,
    value: T,
) {
    let listeners = {
        let Ok(mut state) = state_arc.lock() else {
            return;
        };
        let Some(current_obj) = &state.object else {
            return;
        };
        if current_obj.id() != object_id {
            return;
        }
        if state.value == value {
            return;
        }
        state.value = value.clone();
        state
            .listeners
            .iter()
            .map(|l| Arc::clone(&l.listener))
            .collect::<Vec<_>>()
    };

    for listener in listeners {
        listener(&value);
    }
}

/// Boolean VLC variable observer (`QVLCBool` in `modules/gui/qt/util/variables.cpp`).
pub struct QVLCBool {
    inner: QVLCVariable<bool>,
}

impl QVLCBool {
    /// Constructs a `QVLCBool` bound to `object` and `property`, matching the C++ constructor.
    /// If `object` does not contain `property` or has an incompatible type, the observer
    /// remains detached (call [`QVLCBool::try_new`] to inspect errors).
    pub fn new(object: Option<Arc<VlcObjectVarStore>>, property: impl Into<String>) -> Self {
        let inner = QVLCVariable::new(property);
        let _ = inner.reset_object(object);
        Self { inner }
    }

    /// Fallible constructor returning any `reset_object` validation error.
    pub fn try_new(
        object: Option<Arc<VlcObjectVarStore>>,
        property: impl Into<String>,
    ) -> VlcResult<Self> {
        let inner = QVLCVariable::new(property);
        inner.reset_object(object)?;
        Ok(Self { inner })
    }

    /// Sets the boolean variable value (`QVLCBool::setValue` in `variables.cpp`).
    pub fn set_value(&self, value: bool) {
        let _ = self.inner.set_value_internal(value);
    }

    /// Fallible variant of [`QVLCBool::set_value`].
    pub fn try_set_value(&self, value: bool) -> VlcResult<()> {
        self.inner.set_value_internal(value)
    }

    /// Returns the current boolean value (or `false` if detached).
    pub fn get_value(&self) -> bool {
        self.inner.get_value()
    }

    /// Rebinds to a new VLC object variable store.
    pub fn reset_object(&self, object: Option<Arc<VlcObjectVarStore>>) -> VlcResult<()> {
        self.inner.reset_object(object)
    }

    /// Detaches from the current VLC object variable store.
    pub fn clear_object(&self) {
        self.inner.clear_object();
    }

    /// Returns the observed property name.
    pub fn property(&self) -> &str {
        self.inner.property()
    }

    /// Returns `true` if attached to an object.
    pub fn has_object(&self) -> bool {
        self.inner.has_object()
    }

    /// Subscribes to `valueChanged` notifications.
    pub fn connect_value_changed<F>(&self, listener: F) -> u64
    where
        F: Fn(&bool) + Send + Sync + 'static,
    {
        self.inner.connect_value_changed(listener)
    }

    /// Unsubscribes a `valueChanged` listener.
    pub fn disconnect_value_changed(&self, listener_id: u64) {
        self.inner.disconnect_value_changed(listener_id);
    }
}

/// String VLC variable observer (`QVLCString` in `modules/gui/qt/util/variables.cpp`).
pub struct QVLCString {
    inner: QVLCVariable<String>,
}

impl QVLCString {
    /// Constructs a `QVLCString` bound to `object` and `property`, matching the C++ constructor.
    pub fn new(object: Option<Arc<VlcObjectVarStore>>, property: impl Into<String>) -> Self {
        let inner = QVLCVariable::new(property);
        let _ = inner.reset_object(object);
        Self { inner }
    }

    /// Fallible constructor returning any `reset_object` validation error.
    pub fn try_new(
        object: Option<Arc<VlcObjectVarStore>>,
        property: impl Into<String>,
    ) -> VlcResult<Self> {
        let inner = QVLCVariable::new(property);
        inner.reset_object(object)?;
        Ok(Self { inner })
    }

    /// Sets the string variable value (`QVLCString::setValue` in `variables.cpp`).
    pub fn set_value(&self, value: impl Into<String>) {
        let _ = self.inner.set_value_internal(value.into());
    }

    /// Fallible variant of [`QVLCString::set_value`].
    pub fn try_set_value(&self, value: impl Into<String>) -> VlcResult<()> {
        self.inner.set_value_internal(value.into())
    }

    /// Returns the current string value (or empty string if detached).
    pub fn get_value(&self) -> String {
        self.inner.get_value()
    }

    /// Rebinds to a new VLC object variable store.
    pub fn reset_object(&self, object: Option<Arc<VlcObjectVarStore>>) -> VlcResult<()> {
        self.inner.reset_object(object)
    }

    /// Detaches from the current VLC object variable store.
    pub fn clear_object(&self) {
        self.inner.clear_object();
    }

    /// Returns the observed property name.
    pub fn property(&self) -> &str {
        self.inner.property()
    }

    /// Returns `true` if attached to an object.
    pub fn has_object(&self) -> bool {
        self.inner.has_object()
    }

    /// Subscribes to `valueChanged` notifications.
    pub fn connect_value_changed<F>(&self, listener: F) -> u64
    where
        F: Fn(&String) + Send + Sync + 'static,
    {
        self.inner.connect_value_changed(listener)
    }

    /// Unsubscribes a `valueChanged` listener.
    pub fn disconnect_value_changed(&self, listener_id: u64) {
        self.inner.disconnect_value_changed(listener_id);
    }
}

/// Float VLC variable observer (`QVLCFloat` in `modules/gui/qt/util/variables.cpp`).
pub struct QVLCFloat {
    inner: QVLCVariable<f32>,
}

impl QVLCFloat {
    /// Constructs a `QVLCFloat` bound to `object` and `property`, matching the C++ constructor.
    pub fn new(object: Option<Arc<VlcObjectVarStore>>, property: impl Into<String>) -> Self {
        let inner = QVLCVariable::new(property);
        let _ = inner.reset_object(object);
        Self { inner }
    }

    /// Fallible constructor returning any `reset_object` validation error.
    pub fn try_new(
        object: Option<Arc<VlcObjectVarStore>>,
        property: impl Into<String>,
    ) -> VlcResult<Self> {
        let inner = QVLCVariable::new(property);
        inner.reset_object(object)?;
        Ok(Self { inner })
    }

    /// Sets the float variable value (`QVLCFloat::setValue` in `variables.cpp`).
    pub fn set_value(&self, value: f32) {
        let _ = self.inner.set_value_internal(value);
    }

    /// Fallible variant of [`QVLCFloat::set_value`].
    pub fn try_set_value(&self, value: f32) -> VlcResult<()> {
        self.inner.set_value_internal(value)
    }

    /// Returns the current float value (or `0.0` if detached).
    pub fn get_value(&self) -> f32 {
        self.inner.get_value()
    }

    /// Rebinds to a new VLC object variable store.
    pub fn reset_object(&self, object: Option<Arc<VlcObjectVarStore>>) -> VlcResult<()> {
        self.inner.reset_object(object)
    }

    /// Detaches from the current VLC object variable store.
    pub fn clear_object(&self) {
        self.inner.clear_object();
    }

    /// Returns the observed property name.
    pub fn property(&self) -> &str {
        self.inner.property()
    }

    /// Returns `true` if attached to an object.
    pub fn has_object(&self) -> bool {
        self.inner.has_object()
    }

    /// Subscribes to `valueChanged` notifications.
    pub fn connect_value_changed<F>(&self, listener: F) -> u64
    where
        F: Fn(&f32) + Send + Sync + 'static,
    {
        self.inner.connect_value_changed(listener)
    }

    /// Unsubscribes a `valueChanged` listener.
    pub fn disconnect_value_changed(&self, listener_id: u64) {
        self.inner.disconnect_value_changed(listener_id);
    }
}

/// 64-bit integer VLC variable observer (`QVLCInteger` in `modules/gui/qt/util/variables.cpp`).
pub struct QVLCInteger {
    inner: QVLCVariable<i64>,
}

impl QVLCInteger {
    /// Constructs a `QVLCInteger` bound to `object` and `property`, matching the C++ constructor.
    pub fn new(object: Option<Arc<VlcObjectVarStore>>, property: impl Into<String>) -> Self {
        let inner = QVLCVariable::new(property);
        let _ = inner.reset_object(object);
        Self { inner }
    }

    /// Fallible constructor returning any `reset_object` validation error.
    pub fn try_new(
        object: Option<Arc<VlcObjectVarStore>>,
        property: impl Into<String>,
    ) -> VlcResult<Self> {
        let inner = QVLCVariable::new(property);
        inner.reset_object(object)?;
        Ok(Self { inner })
    }

    /// Sets the integer variable value (`QVLCInteger::setValue` in `variables.cpp`).
    pub fn set_value(&self, value: i64) {
        let _ = self.inner.set_value_internal(value);
    }

    /// Fallible variant of [`QVLCInteger::set_value`].
    pub fn try_set_value(&self, value: i64) -> VlcResult<()> {
        self.inner.set_value_internal(value)
    }

    /// Returns the current integer value (or `0` if detached).
    pub fn get_value(&self) -> i64 {
        self.inner.get_value()
    }

    /// Rebinds to a new VLC object variable store.
    pub fn reset_object(&self, object: Option<Arc<VlcObjectVarStore>>) -> VlcResult<()> {
        self.inner.reset_object(object)
    }

    /// Detaches from the current VLC object variable store.
    pub fn clear_object(&self) {
        self.inner.clear_object();
    }

    /// Returns the observed property name.
    pub fn property(&self) -> &str {
        self.inner.property()
    }

    /// Returns `true` if attached to an object.
    pub fn has_object(&self) -> bool {
        self.inner.has_object()
    }

    /// Subscribes to `valueChanged` notifications.
    pub fn connect_value_changed<F>(&self, listener: F) -> u64
    where
        F: Fn(&i64) + Send + Sync + 'static,
    {
        self.inner.connect_value_changed(listener)
    }

    /// Unsubscribes a `valueChanged` listener.
    pub fn disconnect_value_changed(&self, listener_id: u64) {
        self.inner.disconnect_value_changed(listener_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_traits_round_trip_and_mismatch() {
        assert_eq!(bool::VAR_TYPE, VLC_VAR_BOOL);
        assert_eq!(String::VAR_TYPE, VLC_VAR_STRING);
        assert_eq!(f32::VAR_TYPE, VLC_VAR_FLOAT);
        assert_eq!(i64::VAR_TYPE, VLC_VAR_INTEGER);

        assert_eq!(bool::from_value(&true.to_value()), Ok(true));
        assert_eq!(
            String::from_value(&String::from("vlc").to_value()),
            Ok(String::from("vlc"))
        );
        assert_eq!(f32::from_value(&1.5_f32.to_value()), Ok(1.5_f32));
        assert_eq!(i64::from_value(&(-42_i64).to_value()), Ok(-42_i64));

        assert_eq!(bool::from_value(&VlcValue::Int(1)), Err(VlcError::BadVar));
        assert_eq!(i64::from_value(&VlcValue::Bool(true)), Err(VlcError::BadVar));
    }

    #[test]
    fn specialized_set_and_get_propagate_through_object() {
        let store = Arc::new(VlcObjectVarStore::new());
        store.var_create("mute", VLC_VAR_BOOL).unwrap();
        store.var_create("aspect-ratio", VLC_VAR_STRING).unwrap();
        store.var_create("rate", VLC_VAR_FLOAT | VLC_VAR_ISCOMMAND).unwrap();
        store.var_create("chapter", VLC_VAR_INTEGER).unwrap();

        let q_bool = QVLCBool::try_new(Some(Arc::clone(&store)), "mute").unwrap();
        let q_str = QVLCString::try_new(Some(Arc::clone(&store)), "aspect-ratio").unwrap();
        let q_float = QVLCFloat::try_new(Some(Arc::clone(&store)), "rate").unwrap();
        let q_int = QVLCInteger::try_new(Some(Arc::clone(&store)), "chapter").unwrap();

        q_bool.set_value(true);
        q_str.set_value("16:9");
        q_float.set_value(1.25);
        q_int.set_value(7);

        assert!(q_bool.get_value());
        assert_eq!(q_str.get_value(), "16:9");
        assert!((q_float.get_value() - 1.25).abs() < f32::EPSILON);
        assert_eq!(q_int.get_value(), 7);

        assert_eq!(store.var_get("mute"), Ok(VlcValue::Bool(true)));
        assert_eq!(
            store.var_get("aspect-ratio"),
            Ok(VlcValue::String("16:9".to_owned()))
        );
        assert_eq!(store.var_get("rate"), Ok(VlcValue::Float(1.25)));
        assert_eq!(store.var_get("chapter"), Ok(VlcValue::Int(7)));
    }

    #[test]
    fn value_changed_listeners_deduplicate_and_detach_cleanly() {
        let store = Arc::new(VlcObjectVarStore::new());
        store.var_create("zoom", VLC_VAR_FLOAT).unwrap();
        store.var_set("zoom", VlcValue::Float(1.0)).unwrap();

        let q_float = QVLCFloat::try_new(Some(Arc::clone(&store)), "zoom").unwrap();
        let events = Arc::new(Mutex::new(Vec::<f32>::new()));
        let events_clone = Arc::clone(&events);
        let lid = q_float.connect_value_changed(move |v| {
            events_clone.lock().unwrap().push(*v);
        });

        // Setting the same value does not re-emit; changing it emits once.
        q_float.set_value(1.0);
        q_float.set_value(2.0);
        q_float.set_value(2.0);
        assert_eq!(*events.lock().unwrap(), vec![2.0]);

        // Clearing detaches and returns default value without dangling callbacks.
        q_float.disconnect_value_changed(lid);
        q_float.clear_object();
        assert!(!q_float.has_object());
        assert_eq!(q_float.get_value(), 0.0);

        // Store still holds the variable since store's initial var_create ref remains.
        assert_eq!(store.var_get("zoom"), Ok(VlcValue::Float(2.0)));
    }

    #[test]
    fn missing_or_mismatched_variable_leaves_observer_detached() {
        let store = Arc::new(VlcObjectVarStore::new());
        store.var_create("count", VLC_VAR_INTEGER).unwrap();

        assert_eq!(
            QVLCBool::try_new(Some(Arc::clone(&store)), "missing").err(),
            Some(VlcError::NoVar)
        );
        assert_eq!(
            QVLCBool::try_new(Some(Arc::clone(&store)), "count").err(),
            Some(VlcError::BadVar)
        );

        let fallback = QVLCBool::new(Some(store), "missing");
        assert!(!fallback.has_object());
        assert!(!fallback.get_value());
        fallback.set_value(true);
        assert!(!fallback.get_value());
    }
}
