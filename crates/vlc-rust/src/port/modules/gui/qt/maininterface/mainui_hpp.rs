//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/mainui.hpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/qt/maininterface/mainui.hpp`
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later (VideoLAN / VLC authors)
//!
//! Defines [`MainUI`] — the Qt/QML main interface bootstrapper responsible for
//! registering VLC QML types, configuring image providers, loading
//! `MainInterface.qml`, instantiating the root `QQuickItem`, and coordinating
//! deferred QML type cleanup around engine teardown — together with the
//! `vlc` foreign QML gadget wrappers (`QSortFilterProxyModelForeign`,
//! `QWindowForeign`, `QScreenForeign`, `QAbstractProxyModelForeign`,
//! `QMessageBoxForeign`) and forward-declared `VLCVarChoiceModel`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use crate::prelude::*;

/// QML module URI under which `MainUI` exposes VLC interface types.
pub const QML_MODULE_URI: &str = "VLC.MainInterface";
/// Major version of the `VLC.MainInterface` QML module.
pub const QML_MODULE_VERSION_MAJOR: u16 = 1;
/// Minor version of the `VLC.MainInterface` QML module.
pub const QML_MODULE_VERSION_MINOR: u16 = 0;

/// Resource URL for the root QML component loaded by [`MainUI::setup`].
pub const MAIN_INTERFACE_QML_URL: &str = "qrc:/qt/qml/VLC/MainInterface/MainInterface.qml";

/// Environment variable tuned by `MainUI` to restore Qt <6.6 flickable deceleration.
pub const ENV_FLICKABLE_WHEEL_DECELERATION: &str = "QT_QUICK_FLICKABLE_WHEEL_DECELERATION";
/// Default flickable wheel deceleration configured when the environment variable is unset.
pub const DEFAULT_FLICKABLE_WHEEL_DECELERATION: &str = "10000";

/// Image provider IDs attached to the bound [`QmlEngine`] in [`MainUI::setup`].
pub const PROVIDER_ID_ML_CUSTOM_COVER: &str = "mlcustomcover";
pub const PROVIDER_ID_EFFECTS: &str = "effects";
pub const PROVIDER_ID_SVG_COLOR: &str = "svgcolor";
pub const PROVIDER_ID_VLC_ACCESS: &str = "vlcaccess";

/// Forward-declared model mirroring `class VLCVarChoiceModel;` in `mainui.hpp`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VLCVarChoiceModel {
    pub variable_name: String,
    pub choices: Vec<String>,
}

impl VLCVarChoiceModel {
    /// Creates a choice model bound to a VLC variable name.
    pub fn new(variable_name: impl Into<String>) -> Self {
        Self {
            variable_name: variable_name.into(),
            choices: Vec::new(),
        }
    }
}

/// Pure-Rust representation of `qt_intf_t*` passed to [`MainUI`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QtIntfHandle {
    pub id: u64,
    pub name: String,
}

impl QtIntfHandle {
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
        }
    }
}

impl Default for QtIntfHandle {
    fn default() -> Self {
        Self::new(1, "qt")
    }
}

/// Pure-Rust representation of `MainCtx*` passed to [`MainUI`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MainCtxHandle {
    pub id: u64,
    pub has_media_library: bool,
    pub window_title: String,
}

impl MainCtxHandle {
    pub fn new(id: u64, has_media_library: bool) -> Self {
        Self {
            id,
            has_media_library,
            window_title: String::from("VLC media player"),
        }
    }
}

impl Default for MainCtxHandle {
    fn default() -> Self {
        Self::new(1, false)
    }
}

/// Pure-Rust representation of `QWindow*` for the interface window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowHandle {
    pub id: u64,
    pub title: String,
    pub width: u32,
    pub height: u32,
}

impl WindowHandle {
    pub fn new(id: u64, title: impl Into<String>, width: u32, height: u32) -> Self {
        Self {
            id,
            title: title.into(),
            width,
            height,
        }
    }
}

impl Default for WindowHandle {
    fn default() -> Self {
        Self::new(1, "VLC", 1280, 720)
    }
}

/// Pure-Rust representation of `QObject*`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectHandle {
    pub id: u64,
    pub object_name: String,
}

impl ObjectHandle {
    pub fn new(id: u64, object_name: impl Into<String>) -> Self {
        Self {
            id,
            object_name: object_name.into(),
        }
    }
}

/// Pure-Rust representation of `QQmlError`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QmlError {
    pub description: String,
    pub url: String,
    pub line: u32,
}

impl QmlError {
    pub fn new(description: impl Into<String>, url: impl Into<String>, line: u32) -> Self {
        Self {
            description: description.into(),
            url: url.into(),
            line,
        }
    }
}

/// Loading status of a [`QmlComponent`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum QmlComponentStatus {
    #[default]
    Null,
    Ready,
    Loading,
    Error,
}

/// Pure-Rust representation of `QQuickItem*` created by [`MainUI::create_root_item`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickItem {
    pub object_name: String,
    pub source_url: String,
    pub visible: bool,
}

impl QuickItem {
    pub fn new(object_name: impl Into<String>, source_url: impl Into<String>) -> Self {
        Self {
            object_name: object_name.into(),
            source_url: source_url.into(),
            visible: true,
        }
    }
}

/// Pure-Rust representation of `QQmlComponent` loaded for `MainInterface.qml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QmlComponent {
    pub url: String,
    pub status: QmlComponentStatus,
    pub errors: Vec<QmlError>,
    pub root_object_name: String,
    pub produces_quick_item: bool,
}

impl QmlComponent {
    /// Creates a ready component bound to `url`.
    pub fn ready(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            status: QmlComponentStatus::Ready,
            errors: Vec::new(),
            root_object_name: String::from("mainInterface"),
            produces_quick_item: true,
        }
    }

    /// Creates a failed component populated with QML errors.
    pub fn with_errors(url: impl Into<String>, errors: Vec<QmlError>) -> Self {
        Self {
            url: url.into(),
            status: QmlComponentStatus::Error,
            errors,
            root_object_name: String::new(),
            produces_quick_item: false,
        }
    }

    pub fn is_loading(&self) -> bool {
        self.status == QmlComponentStatus::Loading
    }

    pub fn is_error(&self) -> bool {
        self.status == QmlComponentStatus::Error || !self.errors.is_empty()
    }

    pub fn is_ready(&self) -> bool {
        self.status == QmlComponentStatus::Ready && self.errors.is_empty()
    }

    /// Instantiates the root [`QuickItem`] if the component is ready and valid.
    pub fn create(&self) -> VlcResult<QuickItem> {
        if self.is_error() {
            let msg = self
                .errors
                .first()
                .map(|e| format!("qml loading {} {}:{}", e.description, e.url, e.line))
                .unwrap_or_else(|| format!("qml loading error for {}", self.url));
            return Err(VlcError::Generic(msg));
        }
        if !self.is_ready() {
            return Err(VlcError::Generic(String::from(
                "unable to create main interface, component is not ready",
            )));
        }
        if !self.produces_quick_item {
            return Err(VlcError::BadVar);
        }
        Ok(QuickItem::new(self.root_object_name.clone(), self.url.clone()))
    }
}

/// Pure-Rust representation of `QJSEngine*`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct JsEngine {
    pub id: u64,
}

/// Lifetime-tracked handle used by [`MainUI`] to detect whether `m_engineBound`
/// is still alive on drop (`QPointer<QQmlEngine>` semantics).
#[derive(Debug, Clone)]
pub struct QmlEngineRef {
    pub id: u64,
    alive: Arc<AtomicBool>,
}

impl QmlEngineRef {
    /// Returns `true` if the referenced [`QmlEngine`] has not been destroyed.
    pub fn is_alive(&self) -> bool {
        self.alive.load(Ordering::Acquire)
    }
}

/// Pure-Rust representation of `QQmlEngine`.
#[derive(Debug)]
pub struct QmlEngine {
    pub id: u64,
    pub image_providers: Vec<String>,
    pub preloaded_errors: Vec<QmlError>,
    pub root_produces_quick_item: bool,
    alive: Arc<AtomicBool>,
}

impl QmlEngine {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            image_providers: Vec::new(),
            preloaded_errors: Vec::new(),
            root_produces_quick_item: true,
            alive: Arc::new(AtomicBool::new(true)),
        }
    }

    /// Registers an image provider identifier on the engine.
    pub fn add_image_provider(&mut self, provider_id: impl Into<String>) {
        let id = provider_id.into();
        if !self.image_providers.contains(&id) {
            self.image_providers.push(id);
        }
    }

    /// Returns a weak/tracked pointer equivalent to `QPointer<QQmlEngine>`.
    pub fn downgrade(&self) -> QmlEngineRef {
        QmlEngineRef {
            id: self.id,
            alive: Arc::clone(&self.alive),
        }
    }
}

impl Default for QmlEngine {
    fn default() -> Self {
        Self::new(1)
    }
}

impl Drop for QmlEngine {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::Release);
    }
}

/// Tracks global QML type registration and deferred teardown state
/// (`g_qmlTypesAreRegistered` / `g_qmlTypesClearPending` in `mainui.cpp`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QmlTypeRegistryState {
    pub qml_types_registered: bool,
    pub qml_types_clear_pending: bool,
    pub registered_elements: Vec<&'static str>,
}

fn global_qml_registry() -> &'static Mutex<QmlTypeRegistryState> {
    static REGISTRY: OnceLock<Mutex<QmlTypeRegistryState>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(QmlTypeRegistryState::default()))
}

fn with_registry<R>(f: impl FnOnce(&mut QmlTypeRegistryState) -> R) -> R {
    let mut guard = global_qml_registry()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    f(&mut guard)
}

/// Main Qt/QML UI controller mirroring `class MainUI` in
/// `modules/gui/qt/maininterface/mainui.hpp`.
#[derive(Debug)]
pub struct MainUI {
    intf: QtIntfHandle,
    main_ctx: MainCtxHandle,
    interface_window: WindowHandle,
    parent: Option<ObjectHandle>,

    component: Option<QmlComponent>,
    root_item: Option<QuickItem>,
    engine_bound: Option<QmlEngineRef>,
    last_errors: Vec<QmlError>,
    flickable_wheel_deceleration: String,
    uses_global_registry: bool,
}

impl MainUI {
    /// Constructs a new `MainUI`, mirroring
    /// `MainUI::MainUI(qt_intf_t*, MainCtx*, QWindow*, QObject*)`.
    ///
    /// Clears any pending QML type registrations left behind by a previously
    /// destroyed instance and registers the VLC QML types.
    pub fn new(
        intf: QtIntfHandle,
        main_ctx: MainCtxHandle,
        interface_window: WindowHandle,
        parent: Option<ObjectHandle>,
    ) -> VlcResult<Self> {
        let mut ui = Self {
            intf,
            main_ctx,
            interface_window,
            parent,
            component: None,
            root_item: None,
            engine_bound: None,
            last_errors: Vec::new(),
            flickable_wheel_deceleration: String::from(DEFAULT_FLICKABLE_WHEEL_DECELERATION),
            uses_global_registry: true,
        };
        ui.register_qml_types()?;
        Ok(ui)
    }

    /// Binds `engine`, registers VLC image providers, and loads `MainInterface.qml`.
    ///
    /// Mirrors `[[nodiscard]] bool MainUI::setup(QQmlEngine* engine)`.
    #[must_use]
    pub fn setup(&mut self, engine: &mut QmlEngine) -> bool {
        self.engine_bound = Some(engine.downgrade());
        self.last_errors.clear();

        if self.main_ctx.has_media_library {
            engine.add_image_provider(PROVIDER_ID_ML_CUSTOM_COVER);
        }
        engine.add_image_provider(PROVIDER_ID_EFFECTS);
        engine.add_image_provider(PROVIDER_ID_SVG_COLOR);
        engine.add_image_provider(PROVIDER_ID_VLC_ACCESS);

        let comp = if engine.preloaded_errors.is_empty() {
            let mut c = QmlComponent::ready(MAIN_INTERFACE_QML_URL);
            c.produces_quick_item = engine.root_produces_quick_item;
            c
        } else {
            QmlComponent::with_errors(MAIN_INTERFACE_QML_URL, engine.preloaded_errors.clone())
        };

        let ok = !comp.is_error();
        if !ok {
            self.last_errors = comp.errors.clone();
        }
        self.component = Some(comp);
        ok
    }

    /// Returns a reference to the loaded [`QmlComponent`], mirroring `getComponent() const`.
    pub fn get_component(&self) -> Option<&QmlComponent> {
        self.component.as_ref()
    }

    /// Creates and caches the root `QQuickItem`, releasing the temporary
    /// `QQmlComponent` afterward (`MainUI::createRootItem()`).
    #[must_use]
    pub fn create_root_item(&mut self) -> VlcResult<&QuickItem> {
        if self.root_item.is_some() {
            return self
                .root_item
                .as_ref()
                .ok_or_else(|| VlcError::Generic(String::from("missing cached root item")));
        }

        let component = self.component.take().ok_or_else(|| {
            VlcError::Generic(String::from(
                "MainUI::create_root_item called before MainUI::setup",
            ))
        })?;

        if component.is_error() {
            self.last_errors = component.errors.clone();
        }

        match component.create() {
            Ok(item) => {
                self.root_item = Some(item);
                self.root_item
                    .as_ref()
                    .ok_or_else(|| VlcError::Generic(String::from("failed to store root item")))
            }
            Err(err) => Err(err),
        }
    }

    /// Clears QML types deferred from a destroyed `MainUI` whose engine has now
    /// been torn down (`MainUI::clearPendingQMLTypes()`).
    pub fn clear_pending_qml_types() {
        with_registry(|reg| {
            if reg.qml_types_clear_pending {
                Self::clear_qml_types_locked(reg);
                reg.qml_types_clear_pending = false;
            }
        });
    }

    /// Returns a snapshot of the global QML type registry state.
    pub fn registry_state() -> QmlTypeRegistryState {
        with_registry(|reg| reg.clone())
    }

    /// Returns the `MainCtx` singleton instance associated with an engine
    /// (`MainUI::getMainCtxInstance(QQmlEngine*, QJSEngine*)`).
    pub fn get_main_ctx_instance(
        main_ctx: &MainCtxHandle,
        _qml_engine: &QmlEngine,
        _js_engine: &JsEngine,
    ) -> ObjectHandle {
        ObjectHandle::new(main_ctx.id, main_ctx.window_title.clone())
    }

    /// Accessor for the bound `qt_intf_t` handle.
    pub fn intf(&self) -> &QtIntfHandle {
        &self.intf
    }

    /// Accessor for the bound `MainCtx` handle.
    pub fn main_ctx(&self) -> &MainCtxHandle {
        &self.main_ctx
    }

    /// Accessor for the interface `QWindow` handle.
    pub fn interface_window(&self) -> &WindowHandle {
        &self.interface_window
    }

    /// Accessor for the optional `QObject` parent handle.
    pub fn parent(&self) -> Option<&ObjectHandle> {
        self.parent.as_ref()
    }

    /// Returns errors captured during the most recent `setup` or `create_root_item`.
    pub fn last_errors(&self) -> &[QmlError] {
        &self.last_errors
    }

    /// Returns the flickable wheel deceleration configured by `MainUI`.
    pub fn flickable_wheel_deceleration(&self) -> &str {
        &self.flickable_wheel_deceleration
    }

    fn register_qml_types(&mut self) -> VlcResult<()> {
        Self::clear_pending_qml_types();
        with_registry(|reg| {
            if reg.qml_types_registered {
                return Err(VlcError::Generic(String::from(
                    "MainUI QML types are already registered",
                )));
            }
            reg.qml_types_registered = true;
            reg.registered_elements = vlc::foreign_qml_elements()
                .iter()
                .map(|d| d.named_element)
                .collect();
            Ok(())
        })
    }

    fn clear_qml_types() {
        with_registry(Self::clear_qml_types_locked);
    }

    fn clear_qml_types_locked(reg: &mut QmlTypeRegistryState) {
        reg.qml_types_registered = false;
        reg.registered_elements.clear();
    }
}

impl Drop for MainUI {
    fn drop(&mut self) {
        if !self.uses_global_registry {
            return;
        }
        let engine_alive = self
            .engine_bound
            .as_ref()
            .is_some_and(QmlEngineRef::is_alive);

        if !engine_alive {
            Self::clear_qml_types();
        } else {
            with_registry(|reg| {
                reg.qml_types_clear_pending = true;
            });
        }
    }
}

/// Mirrors `namespace vlc` in `modules/gui/qt/maininterface/mainui.hpp`
/// containing QML foreign-type gadget registrations.
pub mod vlc {
    use super::{QML_MODULE_URI, QML_MODULE_VERSION_MAJOR, QML_MODULE_VERSION_MINOR};

    /// Metadata describing a `Q_GADGET` / `QML_FOREIGN` / `QML_NAMED_ELEMENT` wrapper.
    #[derive(Debug, Copy, Clone, PartialEq, Eq)]
    pub struct QmlForeignDescriptor {
        pub foreign_type: &'static str,
        pub named_element: &'static str,
        pub creatable: bool,
        pub uncreatable_reason: Option<&'static str>,
        pub uri: &'static str,
        pub version_major: u16,
        pub version_minor: u16,
    }

    /// Trait implemented by all `vlc::*Foreign` QML gadget structs.
    pub trait QmlForeignElement {
        const DESCRIPTOR: QmlForeignDescriptor;
    }

    /// Foreign QML wrapper for `QSortFilterProxyModel` (`QtSortFilterProxyModel`).
    #[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
    pub struct QSortFilterProxyModelForeign;

    impl QmlForeignElement for QSortFilterProxyModelForeign {
        const DESCRIPTOR: QmlForeignDescriptor = QmlForeignDescriptor {
            foreign_type: "QSortFilterProxyModel",
            named_element: "QtSortFilterProxyModel",
            creatable: true,
            uncreatable_reason: None,
            uri: QML_MODULE_URI,
            version_major: QML_MODULE_VERSION_MAJOR,
            version_minor: QML_MODULE_VERSION_MINOR,
        };
    }

    /// Foreign QML wrapper for `QWindow` (`QtWindow`, uncreatable).
    #[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
    pub struct QWindowForeign;

    impl QmlForeignElement for QWindowForeign {
        const DESCRIPTOR: QmlForeignDescriptor = QmlForeignDescriptor {
            foreign_type: "QWindow",
            named_element: "QtWindow",
            creatable: false,
            uncreatable_reason: Some(""),
            uri: QML_MODULE_URI,
            version_major: QML_MODULE_VERSION_MAJOR,
            version_minor: QML_MODULE_VERSION_MINOR,
        };
    }

    /// Foreign QML wrapper for `QScreen` (`QtScreen`, uncreatable).
    #[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
    pub struct QScreenForeign;

    impl QmlForeignElement for QScreenForeign {
        const DESCRIPTOR: QmlForeignDescriptor = QmlForeignDescriptor {
            foreign_type: "QScreen",
            named_element: "QtScreen",
            creatable: false,
            uncreatable_reason: Some(""),
            uri: QML_MODULE_URI,
            version_major: QML_MODULE_VERSION_MAJOR,
            version_minor: QML_MODULE_VERSION_MINOR,
        };
    }

    /// Foreign QML wrapper for `QAbstractProxyModel` (`AbstractProxyModel`, uncreatable).
    ///
    /// Note: `"Qt"` prefix is omitted to align with `AbstractItemModel`.
    #[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
    pub struct QAbstractProxyModelForeign;

    impl QmlForeignElement for QAbstractProxyModelForeign {
        const DESCRIPTOR: QmlForeignDescriptor = QmlForeignDescriptor {
            foreign_type: "QAbstractProxyModel",
            named_element: "AbstractProxyModel",
            creatable: false,
            uncreatable_reason: Some(""),
            uri: QML_MODULE_URI,
            version_major: QML_MODULE_VERSION_MAJOR,
            version_minor: QML_MODULE_VERSION_MINOR,
        };
    }

    /// Foreign QML wrapper for `QMessageBox` (`QtMessageBox`, uncreatable).
    #[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
    pub struct QMessageBoxForeign;

    impl QmlForeignElement for QMessageBoxForeign {
        const DESCRIPTOR: QmlForeignDescriptor = QmlForeignDescriptor {
            foreign_type: "QMessageBox",
            named_element: "QtMessageBox",
            creatable: false,
            uncreatable_reason: Some(
                "QtMessageBox is uncreatable, use `DialogsProvider::messageDialog()` instead.",
            ),
            uri: QML_MODULE_URI,
            version_major: QML_MODULE_VERSION_MAJOR,
            version_minor: QML_MODULE_VERSION_MINOR,
        };
    }

    /// Returns all five foreign QML descriptors declared in `namespace vlc`.
    pub const fn foreign_qml_elements() -> [QmlForeignDescriptor; 5] {
        [
            QSortFilterProxyModelForeign::DESCRIPTOR,
            QWindowForeign::DESCRIPTOR,
            QScreenForeign::DESCRIPTOR,
            QAbstractProxyModelForeign::DESCRIPTOR,
            QMessageBoxForeign::DESCRIPTOR,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_serial_lock() -> &'static Mutex<()> {
        static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        LOCK.get_or_init(|| Mutex::new(()))
    }

    fn reset_registry_for_test() {
        with_registry(|reg| {
            reg.qml_types_registered = false;
            reg.qml_types_clear_pending = false;
            reg.registered_elements.clear();
        });
    }

    #[test]
    fn foreign_qml_descriptors_match_upstream_metadata() {
        let elements = vlc::foreign_qml_elements();
        assert_eq!(elements.len(), 5);

        assert_eq!(elements[0].named_element, "QtSortFilterProxyModel");
        assert!(elements[0].creatable);
        assert_eq!(elements[0].uncreatable_reason, None);

        assert_eq!(elements[1].named_element, "QtWindow");
        assert!(!elements[1].creatable);

        assert_eq!(elements[2].named_element, "QtScreen");
        assert!(!elements[2].creatable);

        assert_eq!(elements[3].named_element, "AbstractProxyModel");
        assert!(!elements[3].creatable);

        assert_eq!(elements[4].named_element, "QtMessageBox");
        assert!(!elements[4].creatable);
        assert_eq!(
            elements[4].uncreatable_reason,
            Some("QtMessageBox is uncreatable, use `DialogsProvider::messageDialog()` instead.")
        );
    }

    #[test]
    fn setup_and_create_root_item_lifecycle() {
        let _guard = test_serial_lock().lock().unwrap();
        reset_registry_for_test();

        let mut engine = QmlEngine::new(42);
        let mut ui = MainUI::new(
            QtIntfHandle::default(),
            MainCtxHandle::new(1, true),
            WindowHandle::default(),
            None,
        )
        .expect("MainUI::new should register QML types");

        assert!(MainUI::registry_state().qml_types_registered);
        assert!(ui.setup(&mut engine));
        assert!(ui.get_component().is_some());
        assert_eq!(
            engine.image_providers,
            vec![
                PROVIDER_ID_ML_CUSTOM_COVER,
                PROVIDER_ID_EFFECTS,
                PROVIDER_ID_SVG_COLOR,
                PROVIDER_ID_VLC_ACCESS,
            ]
        );

        let root = ui
            .create_root_item()
            .expect("create_root_item should succeed");
        assert_eq!(root.source_url, MAIN_INTERFACE_QML_URL);
        assert!(ui.get_component().is_none());

        let cached_root = ui
            .create_root_item()
            .expect("subsequent create_root_item should return cached item");
        assert_eq!(cached_root.object_name, "mainInterface");
    }

    #[test]
    fn deferred_qml_type_cleanup_respects_engine_lifetime() {
        let _guard = test_serial_lock().lock().unwrap();
        reset_registry_for_test();

        let mut engine = QmlEngine::new(99);
        let mut ui = MainUI::new(
            QtIntfHandle::default(),
            MainCtxHandle::default(),
            WindowHandle::default(),
            None,
        )
        .expect("MainUI::new should succeed");
        assert!(ui.setup(&mut engine));

        // Dropping MainUI while engine is still alive defers clearing QML types.
        drop(ui);
        let state = MainUI::registry_state();
        assert!(state.qml_types_registered);
        assert!(state.qml_types_clear_pending);

        // Once the engine is destroyed, clear_pending_qml_types clears the registration.
        drop(engine);
        MainUI::clear_pending_qml_types();
        let state_after = MainUI::registry_state();
        assert!(!state_after.qml_types_registered);
        assert!(!state_after.qml_types_clear_pending);
    }

    #[test]
    fn setup_reports_qml_errors_and_clears_component_on_failure() {
        let _guard = test_serial_lock().lock().unwrap();
        reset_registry_for_test();

        let mut engine = QmlEngine::new(7);
        engine.preloaded_errors.push(QmlError::new(
            "module \"VLC\" not installed",
            MAIN_INTERFACE_QML_URL,
            12,
        ));

        let mut ui = MainUI::new(
            QtIntfHandle::default(),
            MainCtxHandle::default(),
            WindowHandle::default(),
            None,
        )
        .expect("MainUI::new should succeed");

        assert!(!ui.setup(&mut engine));
        assert_eq!(ui.last_errors().len(), 1);
        assert!(ui.create_root_item().is_err());
        assert!(ui.get_component().is_none());
    }
}
