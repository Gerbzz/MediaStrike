//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/tests/qml_test.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/tests/qml_test.hpp` (Copyright (C) 2024 VLC authors and VideoLAN)
//! - License: GPL-2.0-or-later (compatible with upstream LGPL-2.1-or-later / GPL-2.0-or-later project provenance)
//!
//! Defines the Qt Quick Test [`Setup`] hook type and its [`QmlEngine`] facade
//! used to initialize QML engine state before QML test cases execute
//! (`Setup::qmlEngineAvailable(QQmlEngine *engine)`).

#[allow(unused_imports)]
use crate::prelude::*;
use std::collections::BTreeMap;

/// Pure-Rust representation of Qt's `QQmlEngine` passed to
/// [`Setup::qml_engine_available`].
///
/// Tracks QML import paths, root context properties, and registered QML types
/// configured during test-harness engine initialization.
#[derive(Debug, Clone, PartialEq)]
pub struct QmlEngine {
    /// Engine instance identifier.
    pub id: u64,
    /// Ordered QML module import search paths.
    pub import_paths: Vec<String>,
    /// Root context properties exposed to QML test scripts.
    pub context_properties: BTreeMap<String, VlcValue>,
    /// Registered QML type names available to the engine.
    pub registered_types: Vec<String>,
    /// Whether the engine is configured for offscreen/headless test execution.
    pub offscreen: bool,
}

impl Default for QmlEngine {
    fn default() -> Self {
        Self::new(1)
    }
}

impl QmlEngine {
    /// Creates a new [`QmlEngine`] instance with the given numeric identifier.
    pub fn new(id: u64) -> Self {
        Self {
            id,
            import_paths: Vec::new(),
            context_properties: BTreeMap::new(),
            registered_types: Vec::new(),
            offscreen: true,
        }
    }

    /// Appends a QML import path if it is non-empty and not already present.
    pub fn add_import_path(&mut self, path: impl Into<String>) -> VlcResult<()> {
        let path = path.into();
        if path.trim().is_empty() {
            return Err(VlcError::InvalidArg("QML import path must not be empty".to_string()));
        }
        if !self.import_paths.iter().any(|existing| existing == &path) {
            self.import_paths.push(path);
        }
        Ok(())
    }

    /// Sets a named root context property on the QML engine.
    pub fn set_context_property(
        &mut self,
        name: impl Into<String>,
        value: VlcValue,
    ) -> VlcResult<()> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "QML context property name must not be empty".to_string(),
            ));
        }
        self.context_properties.insert(name, value);
        Ok(())
    }

    /// Looks up a named root context property on the QML engine.
    pub fn context_property(&self, name: &str) -> Option<&VlcValue> {
        self.context_properties.get(name)
    }

    /// Registers a QML type name with the engine if not already registered.
    pub fn register_type(&mut self, type_name: impl Into<String>) -> VlcResult<()> {
        let type_name = type_name.into();
        if type_name.trim().is_empty() {
            return Err(VlcError::InvalidArg("QML type name must not be empty".to_string()));
        }
        if !self.registered_types.iter().any(|existing| existing == &type_name) {
            self.registered_types.push(type_name);
        }
        Ok(())
    }
}

/// Callback interface mirroring Qt Quick Test's `qmlEngineAvailable(QQmlEngine *)` slot.
pub trait QmlSetupHook {
    /// Invoked when the QML engine becomes available before QML tests run.
    fn qml_engine_available(&mut self, engine: &mut QmlEngine);
}

/// Pure-Rust port of `class Setup : public QObject` from `modules/gui/qt/tests/qml_test.hpp`.
///
/// Preserves `QObject`-style parent/object-name ownership metadata (`using QObject::QObject;`)
/// and implements the `qmlEngineAvailable(QQmlEngine *engine)` setup slot.
#[derive(Debug, Clone, PartialEq)]
pub struct Setup {
    /// Optional `QObject` parent identifier (`using QObject::QObject;`).
    pub parent_id: Option<u64>,
    /// `QObject::objectName` metadata.
    pub object_name: String,
    /// Import paths staged to apply when `qml_engine_available` runs.
    pub staged_import_paths: Vec<String>,
    /// Root context properties staged to apply when `qml_engine_available` runs.
    pub staged_properties: BTreeMap<String, VlcValue>,
    /// Number of times `qml_engine_available` has been invoked.
    pub engine_available_calls: usize,
    /// Identifier of the most recent [`QmlEngine`] passed to `qml_engine_available`.
    pub last_engine_id: Option<u64>,
}

impl Default for Setup {
    fn default() -> Self {
        Self::new()
    }
}

impl Setup {
    /// Constructs a root `Setup` instance (`Setup(QObject *parent = nullptr)`).
    pub fn new() -> Self {
        Self::with_parent(None)
    }

    /// Constructs a `Setup` instance attached to an optional `QObject` parent ID.
    pub fn with_parent(parent_id: Option<u64>) -> Self {
        Self {
            parent_id,
            object_name: "Setup".to_string(),
            staged_import_paths: Vec::new(),
            staged_properties: BTreeMap::new(),
            engine_available_calls: 0,
            last_engine_id: None,
        }
    }

    /// Assigns the `QObject::objectName` for this setup instance.
    pub fn with_object_name(mut self, name: impl Into<String>) -> Self {
        self.object_name = name.into();
        self
    }

    /// Stages an import path to be applied when [`Setup::qml_engine_available`] runs.
    pub fn stage_import_path(&mut self, path: impl Into<String>) {
        let path = path.into();
        if !path.trim().is_empty() && !self.staged_import_paths.iter().any(|p| p == &path) {
            self.staged_import_paths.push(path);
        }
    }

    /// Stages a context property to be applied when [`Setup::qml_engine_available`] runs.
    pub fn stage_context_property(&mut self, name: impl Into<String>, value: VlcValue) {
        let name = name.into();
        if !name.trim().is_empty() {
            self.staged_properties.insert(name, value);
        }
    }

    /// Returns `true` once [`Setup::qml_engine_available`] has been called at least once.
    pub const fn is_initialized(&self) -> bool {
        self.engine_available_calls > 0
    }

    /// Slot counterpart of `void Setup::qmlEngineAvailable(QQmlEngine *engine)`.
    ///
    /// Records engine availability and applies any staged import paths and context
    /// properties onto `engine`.
    pub fn qml_engine_available(&mut self, engine: &mut QmlEngine) {
        self.engine_available_calls = self.engine_available_calls.saturating_add(1);
        self.last_engine_id = Some(engine.id);

        for path in &self.staged_import_paths {
            let _ = engine.add_import_path(path.clone());
        }
        for (key, value) in &self.staged_properties {
            let _ = engine.set_context_property(key.clone(), value.clone());
        }
    }
}

impl QmlSetupHook for Setup {
    fn qml_engine_available(&mut self, engine: &mut QmlEngine) {
        Setup::qml_engine_available(self, engine);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_default_and_parent_construction() {
        let root = Setup::new();
        assert_eq!(root.parent_id, None);
        assert_eq!(root.object_name, "Setup");
        assert!(!root.is_initialized());
        assert_eq!(root.engine_available_calls, 0);
        assert_eq!(root.last_engine_id, None);

        let child = Setup::with_parent(Some(42)).with_object_name("QmlTestSetup");
        assert_eq!(child.parent_id, Some(42));
        assert_eq!(child.object_name, "QmlTestSetup");
        assert!(!child.is_initialized());
    }

    #[test]
    fn qml_engine_available_records_availability_and_applies_staged_config() {
        let mut setup = Setup::default();
        setup.stage_import_path("qrc:/qt/qml");
        setup.stage_import_path("qrc:/qt/qml");
        setup.stage_context_property("isOffscreen", VlcValue::Bool(true));
        setup.stage_context_property("tickBase", VlcValue::Int(VLC_TICK_0));

        let mut engine = QmlEngine::new(7);
        setup.qml_engine_available(&mut engine);

        assert!(setup.is_initialized());
        assert_eq!(setup.engine_available_calls, 1);
        assert_eq!(setup.last_engine_id, Some(7));
        assert_eq!(engine.import_paths, vec!["qrc:/qt/qml".to_string()]);
        assert_eq!(engine.context_property("isOffscreen"), Some(&VlcValue::Bool(true)));
        assert_eq!(engine.context_property("tickBase"), Some(&VlcValue::Int(VLC_TICK_0)));
    }

    #[test]
    fn qml_engine_rejects_empty_names_and_deduplicates_entries() {
        let mut engine = QmlEngine::default();
        assert!(matches!(engine.add_import_path("   "), Err(VlcError::InvalidArg(_))));
        assert!(matches!(
            engine.set_context_property("", VlcValue::Void),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(engine.register_type(""), Err(VlcError::InvalidArg(_))));

        assert!(engine.register_type("VLC.MainInterface").is_ok());
        assert!(engine.register_type("VLC.MainInterface").is_ok());
        assert_eq!(engine.registered_types.len(), 1);
    }

    #[test]
    fn qml_setup_hook_trait_dispatches_to_setup() {
        fn invoke_hook(hook: &mut dyn QmlSetupHook, engine: &mut QmlEngine) {
            hook.qml_engine_available(engine);
        }

        let mut setup = Setup::new();
        let mut engine = QmlEngine::new(99);
        invoke_hook(&mut setup, &mut engine);

        assert_eq!(setup.engine_available_calls, 1);
        assert_eq!(setup.last_engine_id, Some(99));
    }
}
