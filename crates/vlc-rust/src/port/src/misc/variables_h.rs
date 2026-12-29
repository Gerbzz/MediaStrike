//! Pure-Rust port of `videolan/vlc` `src/misc/variables.h` (object variables typedefs).
//!
//! Upstream provenance:
//! - Original file: `src/misc/variables.h`
//! - Copyright (C) 1999-2012 VLC authors and VideoLAN
//! - Authors: Samuel Hocevar <sam@zoy.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module models VLC's per-object private internals (`vlc_object_internals_t`),
//! the `vlc_internals` / `vlc_externals` accessors, opaque object resource container
//! (`struct vlc_res`), and object-variable management primitives (`var_DestroyAll`,
//! `var_GetAllNames`) in 100% safe pure Rust.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Header include-guard constant matching `#define LIBVLC_VARIABLES_H 1`.
pub const LIBVLC_VARIABLES_H: bool = true;

/// Opaque per-object resource container (`struct vlc_res` forward declaration in `variables.h`).
///
/// Stores resource descriptors/handles associated with a `VlcObject` lifetime.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct VlcRes {
    entries: Vec<String>,
}

impl VlcRes {
    /// Creates an empty object resource container.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a named resource descriptor on this container.
    pub fn push(&mut self, resource: impl Into<String>) {
        self.entries.push(resource.into());
    }

    /// Returns the number of tracked resources.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` when no resources are currently registered.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Releases all registered resource entries.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Returns a slice of registered resource descriptors.
    pub fn entries(&self) -> &[String] {
        &self.entries
    }
}

/// Public LibVLC object handle (`vlc_object_t`) holding private internals (`priv`).
#[derive(Debug, Clone)]
pub struct VlcObject {
    /// Private LibVLC data (`priv` field accessed via [`vlc_internals`]).
    pub priv_data: Arc<VlcObjectInternals>,
}

impl VlcObject {
    /// Allocates a new `VlcObject` with the given human-readable `type_name` and optional `parent`.
    pub fn new(type_name: impl Into<String>, parent: Option<VlcObject>) -> Self {
        Self {
            priv_data: Arc::new(VlcObjectInternals::new(type_name, parent)),
        }
    }

    /// Wraps an existing `Arc<VlcObjectInternals>` handle.
    pub fn with_internals(priv_data: Arc<VlcObjectInternals>) -> Self {
        Self { priv_data }
    }

    /// Returns a reference to this object's private internals (`vlc_internals(o)`).
    pub fn internals(&self) -> &VlcObjectInternals {
        vlc_internals(self)
    }
}

/// Type alias matching `typedef struct vlc_object_internals vlc_object_internals_t;`.
pub type VlcObjectInternalsT = VlcObjectInternals;

/// Private LibVLC data for each object (`struct vlc_object_internals`).
#[derive(Debug)]
pub struct VlcObjectInternals {
    /// Parent object (or `None` for a root object).
    pub parent: Option<VlcObject>,
    /// Object type human-readable name (`typename`).
    pub type_name: String,
    /// Object variables tree (`var_root`) synchronized by `var_lock` (`vlc_mutex_t`).
    pub var_lock: Mutex<BTreeMap<String, VlcValue>>,
    /// Object resources (`struct vlc_res *resources`).
    pub resources: Mutex<Option<VlcRes>>,
}

impl VlcObjectInternals {
    /// Creates a new `VlcObjectInternals` instance with an empty variable store.
    pub fn new(type_name: impl Into<String>, parent: Option<VlcObject>) -> Self {
        Self {
            parent,
            type_name: type_name.into(),
            var_lock: Mutex::new(BTreeMap::new()),
            resources: Mutex::new(None),
        }
    }

    /// Returns the parent object, if any.
    pub fn parent(&self) -> Option<&VlcObject> {
        self.parent.as_ref()
    }

    /// Returns the object type human-readable name.
    pub fn type_name(&self) -> &str {
        &self.type_name
    }

    /// Inserts or updates a variable in `var_root` under `var_lock`.
    ///
    /// Returns the previous value if the variable already existed.
    pub fn set_var(&self, name: impl Into<String>, value: VlcValue) -> VlcResult<Option<VlcValue>> {
        let key = name.into();
        if key.is_empty() {
            return Err(VlcError::InvalidArg("variable name cannot be empty".to_string()));
        }
        let mut root = self
            .var_lock
            .lock()
            .map_err(|_| VlcError::Generic("var_lock poisoned".to_string()))?;
        Ok(root.insert(key, value))
    }

    /// Retrieves a cloned variable value from `var_root` under `var_lock`.
    pub fn get_var(&self, name: &str) -> VlcResult<VlcValue> {
        let root = self
            .var_lock
            .lock()
            .map_err(|_| VlcError::Generic("var_lock poisoned".to_string()))?;
        root.get(name).cloned().ok_or(VlcError::NoVar)
    }

    /// Returns the current number of variables in `var_root`.
    pub fn var_count(&self) -> VlcResult<usize> {
        let root = self
            .var_lock
            .lock()
            .map_err(|_| VlcError::Generic("var_lock poisoned".to_string()))?;
        Ok(root.len())
    }

    /// Attaches or replaces the object's `VlcRes` resource container.
    pub fn set_resources(&self, res: Option<VlcRes>) -> VlcResult<()> {
        let mut guard = self
            .resources
            .lock()
            .map_err(|_| VlcError::Generic("resources lock poisoned".to_string()))?;
        *guard = res;
        Ok(())
    }

    /// Returns a snapshot of the object's `VlcRes` container, if attached.
    pub fn resources_snapshot(&self) -> VlcResult<Option<VlcRes>> {
        let guard = self
            .resources
            .lock()
            .map_err(|_| VlcError::Generic("resources lock poisoned".to_string()))?;
        Ok(guard.clone())
    }
}

/// Accesses the private internals of a `VlcObject`.
///
/// Mirrors `#define vlc_internals(o) ((o)->priv)`.
pub fn vlc_internals(obj: &VlcObject) -> &VlcObjectInternals {
    &obj.priv_data
}

/// Disallowed conversion from `VlcObjectInternals` back to `VlcObject`.
///
/// Mirrors `#define vlc_externals(priv) (abort(), (void *)(priv))`.
pub fn vlc_externals(_priv_data: &VlcObjectInternals) -> ! {
    panic!("vlc_externals: converting vlc_object_internals back to vlc_object_t is forbidden")
}

/// Checked non-panicking variant of [`vlc_externals`] returning `VlcError::Unsupported`.
pub fn try_vlc_externals(_priv_data: &VlcObjectInternals) -> VlcResult<()> {
    Err(VlcError::Unsupported(
        "vlc_externals: converting internals to external object is forbidden".to_string(),
    ))
}

/// Destroys all variables registered on `obj` (`extern void var_DestroyAll(vlc_object_t *);`).
pub fn var_destroy_all(obj: &VlcObject) {
    let internals = vlc_internals(obj);
    let mut root = match internals.var_lock.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    root.clear();
}

/// Returns a list of all variable names currently present on `obj`
/// (`char **var_GetAllNames(vlc_object_t *);`).
///
/// In upstream C, the returned `char **` array is snapshot-allocated and there is no
/// warranty that the variables remain alive after return. Here each name is returned as
/// an owned `String` in deterministic sorted order.
pub fn var_get_all_names(obj: &VlcObject) -> Vec<String> {
    let internals = vlc_internals(obj);
    let root = match internals.var_lock.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    root.keys().cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_internals_hierarchy_and_metadata() {
        assert!(LIBVLC_VARIABLES_H);

        let root = VlcObject::new("libvlc", None);
        let child = VlcObject::new("playlist", Some(root.clone()));

        let root_priv = vlc_internals(&root);
        let child_priv = vlc_internals(&child);

        assert_eq!(root_priv.type_name(), "libvlc");
        assert!(root_priv.parent().is_none());
        assert_eq!(child_priv.type_name(), "playlist");
        assert_eq!(
            child_priv.parent().map(|p| vlc_internals(p).type_name()),
            Some("libvlc")
        );
        assert!(matches!(
            try_vlc_externals(child_priv),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn test_var_get_all_names_and_destroy_all() {
        let obj = VlcObject::new("vout", None);
        let internals = vlc_internals(&obj);

        assert_eq!(var_get_all_names(&obj), Vec::<String>::new());
        assert_eq!(internals.get_var("missing"), Err(VlcError::NoVar));
        assert!(matches!(
            internals.set_var("", VlcValue::Bool(true)),
            Err(VlcError::InvalidArg(_))
        ));

        internals
            .set_var("fullscreen", VlcValue::Bool(true))
            .expect("insert bool");
        internals
            .set_var("aspect-ratio", VlcValue::String("16:9".to_string()))
            .expect("insert string");
        internals
            .set_var("zoom", VlcValue::Float(1.5))
            .expect("insert float");

        assert_eq!(internals.var_count().expect("count"), 3);
        assert_eq!(
            var_get_all_names(&obj),
            vec![
                "aspect-ratio".to_string(),
                "fullscreen".to_string(),
                "zoom".to_string(),
            ]
        );
        assert_eq!(
            internals.get_var("fullscreen").expect("get bool"),
            VlcValue::Bool(true)
        );

        var_destroy_all(&obj);
        assert_eq!(internals.var_count().expect("count after destroy"), 0);
        assert!(var_get_all_names(&obj).is_empty());
        assert_eq!(internals.get_var("fullscreen"), Err(VlcError::NoVar));
    }

    #[test]
    fn test_vlc_res_lifecycle() {
        let obj = VlcObject::new("decoder", None);
        let internals: &VlcObjectInternalsT = obj.internals();

        let mut res = VlcRes::new();
        assert!(res.is_empty());
        res.push("codec-ctx");
        res.push("frame-pool");
        assert_eq!(res.len(), 2);
        assert_eq!(res.entries(), &["codec-ctx", "frame-pool"]);

        internals.set_resources(Some(res)).expect("attach res");
        let snap = internals
            .resources_snapshot()
            .expect("snapshot")
            .expect("some res");
        assert_eq!(snap.len(), 2);

        let mut cleared = snap;
        cleared.clear();
        assert!(cleared.is_empty());
        internals.set_resources(None).expect("detach res");
        assert!(internals.resources_snapshot().expect("snapshot").is_none());
    }

    #[test]
    #[should_panic(expected = "vlc_externals")]
    fn test_vlc_externals_aborts() {
        let obj = VlcObject::new("input", None);
        vlc_externals(vlc_internals(&obj));
    }
}
