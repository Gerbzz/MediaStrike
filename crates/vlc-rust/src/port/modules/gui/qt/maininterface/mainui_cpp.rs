//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/mainui.cpp`
//! (and its companion declarations in `modules/gui/qt/maininterface/mainui.hpp`).
//!
//! # Upstream Provenance
//! - Upstream file: `modules/gui/qt/maininterface/mainui.cpp` (~511 LOC)
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later (VideoLAN VLC Qt interface)
//!
//! # Responsibilities
//! - Coordinates QML type registration across all `VLC.*` QML modules (`VLC.MainInterface`,
//!   `VLC.Dialogs`, `VLC.Menus`, `VLC.Player`, `VLC.PlayerControls`, `VLC.Playlist`,
//!   `VLC.Network`, `VLC.Style`, `VLC.Util`, `VLC.Widgets`, and optional `VLC.MediaLibrary`).
//! - Manages deferred QML type deregistration (`clear_pending_qml_types`) so types remain
//!   valid until a bound QML engine has been destroyed.
//! - Configures the `QT_QUICK_FLICKABLE_WHEEL_DECELERATION` environment default (`"10000"`).
//! - Attaches image providers (`MLCustomCover`, `EffectsImageProvider`,
//!   `SVGColorImageImageProvider`, `VLCAccessImageProvider`) and instantiates the root
//!   `MainInterface.qml` component.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::prelude::*;

/// QML resource URL for the root main interface component.
pub const MAIN_INTERFACE_QML_URL: &str = "qrc:/qt/qml/VLC/MainInterface/MainInterface.qml";

/// Environment variable overriding Qt Quick Flickable wheel deceleration.
pub const ENV_FLICKABLE_WHEEL_DECELERATION: &str = "QT_QUICK_FLICKABLE_WHEEL_DECELERATION";

/// Default deceleration value applied when `QT_QUICK_FLICKABLE_WHEEL_DECELERATION` is unset/empty.
pub const DEFAULT_FLICKABLE_WHEEL_DECELERATION: &str = "10000";

/// VLC variable name controlling whether Kirigami WheelHandler is registered instead of the dummy handler.
pub const VAR_QT_USE_SCROLL_HANDLER: &str = "qt-use-scroll-handler";

/// QML module version major used for all `VLC.*` modules.
pub const QML_VERSION_MAJOR: u32 = 1;

/// QML module version minor used for all `VLC.*` modules.
pub const QML_VERSION_MINOR: u32 = 0;

/// Image provider IDs attached to the QML engine in `MainUi::setup`.
pub const PROVIDER_ID_ML_CUSTOM_COVER: &str = "mlcustomcover";
pub const PROVIDER_ID_EFFECTS: &str = "effects";
pub const PROVIDER_ID_SVG_COLOR_IMAGE: &str = "svgcolor";
pub const PROVIDER_ID_VLC_ACCESS: &str = "vlcaccess";

/// QML module URIs registered by `MainUi`.
pub const URI_VLC_MAIN_INTERFACE: &str = "VLC.MainInterface";
pub const URI_VLC_DIALOGS: &str = "VLC.Dialogs";
pub const URI_VLC_MENUS: &str = "VLC.Menus";
pub const URI_VLC_PLAYER: &str = "VLC.Player";
pub const URI_VLC_PLAYER_CONTROLS: &str = "VLC.PlayerControls";
pub const URI_VLC_PLAYLIST: &str = "VLC.Playlist";
pub const URI_VLC_NETWORK: &str = "VLC.Network";
pub const URI_VLC_STYLE: &str = "VLC.Style";
pub const URI_VLC_UTIL: &str = "VLC.Util";
pub const URI_VLC_WIDGETS: &str = "VLC.Widgets";
pub const URI_VLC_MEDIA_LIBRARY: &str = "VLC.MediaLibrary";

/// Diagnostic severity mirroring `msg_Warn` / `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LogLevel {
    Warning,
    Error,
}

/// Captured diagnostic message emitted by `MainUi`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LogMessage {
    pub level: LogLevel,
    pub message: String,
}

/// Lightweight Qt interface object (`qt_intf_t`) providing VLC variable inheritance and logging.
#[derive(Debug, Clone, Default)]
pub struct QtIntf {
    variables: BTreeMap<String, VlcValue>,
    logs: Vec<LogMessage>,
}

impl QtIntf {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue) {
        self.variables.insert(name.into(), value);
    }

    /// Mirrors `var_InheritBool(p_intf, name)`.
    pub fn var_inherit_bool(&self, name: &str) -> bool {
        match self.variables.get(name) {
            Some(VlcValue::Bool(b)) => *b,
            Some(VlcValue::Int(i)) => *i != 0,
            _ => false,
        }
    }

    pub fn msg_warn(&mut self, message: impl Into<String>) {
        self.logs.push(LogMessage {
            level: LogLevel::Warning,
            message: message.into(),
        });
    }

    pub fn msg_err(&mut self, message: impl Into<String>) {
        self.logs.push(LogMessage {
            level: LogLevel::Error,
            message: message.into(),
        });
    }

    pub fn logs(&self) -> &[LogMessage] {
        &self.logs
    }
}

/// Main context state (`MainCtx`) queried by `MainUI`.
#[derive(Debug, Clone)]
pub struct MainCtx {
    pub has_media_library: bool,
    pub is_win32_ctx: bool,
    pub singleton_ready: bool,
    pub dialogs_ready: bool,
    pub player_controller_ready: bool,
    pub playlist_controller_ready: bool,
    pub media_lib_ready: bool,
}

impl Default for MainCtx {
    fn default() -> Self {
        Self {
            has_media_library: true,
            is_win32_ctx: cfg!(windows),
            singleton_ready: true,
            dialogs_ready: true,
            player_controller_ready: true,
            playlist_controller_ready: true,
            media_lib_ready: true,
        }
    }
}

impl MainCtx {
    pub fn new(has_media_library: bool) -> Self {
        Self {
            has_media_library,
            ..Self::default()
        }
    }

    pub fn has_media_library(&self) -> bool {
        self.has_media_library
    }
}

/// Interface window descriptor (`QWindow* interfaceWindow`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InterfaceWindow {
    pub title: String,
    pub width: u32,
    pub height: u32,
}

impl Default for InterfaceWindow {
    fn default() -> Self {
        Self {
            title: "VLC media player".to_string(),
            width: 1280,
            height: 720,
        }
    }
}

/// Compile-time and platform feature flags corresponding to upstream `#ifdef` blocks.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MainUiBuildConfig {
    /// Mirrors `#ifdef _WIN32` (`MainCtxWin32` registration).
    pub win32: bool,
    /// Mirrors `#ifdef UPDATE_CHECK` (`UpdateModel` registration).
    pub update_check: bool,
    /// Mirrors `#ifdef QT_QUICK_PRIVATE` (`ShaderEffectExt` registration).
    pub qt_quick_private: bool,
    /// Mirrors `#ifdef QT_STATIC`.
    pub qt_static: bool,
}

impl Default for MainUiBuildConfig {
    fn default() -> Self {
        Self {
            win32: cfg!(windows),
            update_check: false,
            qt_quick_private: true,
            qt_static: false,
        }
    }
}

/// Foreign QML wrapper metadata matching `namespace vlc` in `mainui.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ForeignQmlGadget {
    pub cpp_type: &'static str,
    pub foreign_type: &'static str,
    pub qml_name: &'static str,
    pub creatable: bool,
    pub uncreatable_reason: Option<&'static str>,
}

pub const FOREIGN_SORT_FILTER_PROXY_MODEL: ForeignQmlGadget = ForeignQmlGadget {
    cpp_type: "vlc::QSortFilterProxyModelForeign",
    foreign_type: "QSortFilterProxyModel",
    qml_name: "QtSortFilterProxyModel",
    creatable: true,
    uncreatable_reason: None,
};

pub const FOREIGN_WINDOW: ForeignQmlGadget = ForeignQmlGadget {
    cpp_type: "vlc::QWindowForeign",
    foreign_type: "QWindow",
    qml_name: "QtWindow",
    creatable: false,
    uncreatable_reason: Some(""),
};

pub const FOREIGN_SCREEN: ForeignQmlGadget = ForeignQmlGadget {
    cpp_type: "vlc::QScreenForeign",
    foreign_type: "QScreen",
    qml_name: "QtScreen",
    creatable: false,
    uncreatable_reason: Some(""),
};

pub const FOREIGN_ABSTRACT_PROXY_MODEL: ForeignQmlGadget = ForeignQmlGadget {
    cpp_type: "vlc::QAbstractProxyModelForeign",
    foreign_type: "QAbstractProxyModel",
    qml_name: "AbstractProxyModel",
    creatable: false,
    uncreatable_reason: Some(""),
};

pub const FOREIGN_MESSAGE_BOX: ForeignQmlGadget = ForeignQmlGadget {
    cpp_type: "vlc::QMessageBoxForeign",
    foreign_type: "QMessageBox",
    qml_name: "QtMessageBox",
    creatable: false,
    uncreatable_reason: Some(
        "QtMessageBox is uncreatable, use `DialogsProvider::messageDialog()` instead.",
    ),
};

/// Image providers registered by `MainUi::setup`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ImageProviderKind {
    MLCustomCover,
    Effects,
    SvgColorImage,
    VlcAccess,
}

impl ImageProviderKind {
    pub const fn provider_id(self) -> &'static str {
        match self {
            Self::MLCustomCover => PROVIDER_ID_ML_CUSTOM_COVER,
            Self::Effects => PROVIDER_ID_EFFECTS,
            Self::SvgColorImage => PROVIDER_ID_SVG_COLOR_IMAGE,
            Self::VlcAccess => PROVIDER_ID_VLC_ACCESS,
        }
    }
}

/// QML compilation mode (`QQmlComponent::CompilationMode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum QmlCompilationMode {
    PreferSynchronous,
    Asynchronous,
}

/// QML component load/instantiation error (`QQmlError`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QmlError {
    pub description: String,
    pub url: String,
    pub line: u32,
}

impl QmlError {
    pub fn new(
        description: impl Into<String>,
        url: impl Into<String>,
        line: u32,
    ) -> Self {
        Self {
            description: description.into(),
            url: url.into(),
            line,
        }
    }
}

/// Lifecycle state of `QmlComponent`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum QmlComponentState {
    Null,
    Ready,
    Loading,
    Error,
}

/// Instantiated QML root object before `qobject_cast<QQuickItem*>`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QmlObject {
    pub type_name: String,
    pub is_quick_item: bool,
    pub object_name: String,
}

/// Cast QML visual root item (`QQuickItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QuickItem {
    pub object_name: String,
    pub type_name: String,
}

/// Representation of `QQmlComponent` loaded for `MainInterface.qml`.
#[derive(Debug, Clone)]
pub struct QmlComponent {
    pub url: String,
    pub mode: QmlCompilationMode,
    pub state: QmlComponentState,
    pub errors: Vec<QmlError>,
    pub create_errors: Vec<QmlError>,
    pub root_object: Option<QmlObject>,
}

impl QmlComponent {
    pub fn ready(url: impl Into<String>, mode: QmlCompilationMode) -> Self {
        Self {
            url: url.into(),
            mode,
            state: QmlComponentState::Ready,
            errors: Vec::new(),
            create_errors: Vec::new(),
            root_object: Some(QmlObject {
                type_name: "MainInterface".to_string(),
                is_quick_item: true,
                object_name: "mainInterfaceRoot".to_string(),
            }),
        }
    }

    pub fn is_loading(&self) -> bool {
        self.state == QmlComponentState::Loading
    }

    pub fn is_error(&self) -> bool {
        self.state == QmlComponentState::Error || !self.errors.is_empty()
    }

    pub fn errors(&self) -> &[QmlError] {
        &self.errors
    }

    /// Mirrors `QQmlComponent::create()`.
    pub fn create(&mut self) -> Option<QmlObject> {
        if !self.create_errors.is_empty() {
            self.errors.extend(self.create_errors.drain(..));
            self.state = QmlComponentState::Error;
            return None;
        }
        if self.is_error() {
            return None;
        }
        self.root_object.clone()
    }
}

/// Behavior override hook for `QQmlComponent` creation during `MainUi::setup`.
#[derive(Debug, Clone, Default)]
pub struct ComponentLoadOutcome {
    pub still_loading: bool,
    pub load_errors: Vec<QmlError>,
    pub create_errors: Vec<QmlError>,
    pub custom_root_object: Option<Option<QmlObject>>,
}

/// Lightweight QML engine (`QQmlEngine`) receiving image providers and component definitions.
#[derive(Debug, Clone, Default)]
pub struct QmlEngine {
    pub id: u64,
    pub image_providers: BTreeMap<String, ImageProviderKind>,
    pub next_component_outcome: Option<ComponentLoadOutcome>,
}

impl QmlEngine {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            image_providers: BTreeMap::new(),
            next_component_outcome: None,
        }
    }

    pub fn add_image_provider(&mut self, id: impl Into<String>, provider: ImageProviderKind) {
        self.image_providers.insert(id.into(), provider);
    }

    pub fn has_image_provider(&self, id: &str) -> bool {
        self.image_providers.contains_key(id)
    }

    fn build_component(&self, url: &str, mode: QmlCompilationMode) -> QmlComponent {
        let mut comp = QmlComponent::ready(url, mode);
        if let Some(outcome) = &self.next_component_outcome {
            if outcome.still_loading {
                comp.state = QmlComponentState::Loading;
            }
            if !outcome.load_errors.is_empty() {
                comp.errors = outcome.load_errors.clone();
                if !outcome.still_loading {
                    comp.state = QmlComponentState::Error;
                }
            }
            if !outcome.create_errors.is_empty() {
                comp.create_errors = outcome.create_errors.clone();
            }
            if let Some(custom_root) = &outcome.custom_root_object {
                comp.root_object = custom_root.clone();
            }
        }
        comp
    }
}

/// Category of QML registration call in `MainUI::registerQMLTypes`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum QmlRegistrationKind {
    TypeAndRevisions,
    AnonymousType,
    NamespaceAndRevisions,
    NamedType,
}

/// Single registered QML type inside a module.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QmlTypeEntry {
    pub cpp_type: String,
    pub qml_name: String,
    pub version_major: u32,
    pub version_minor: u32,
    pub kind: QmlRegistrationKind,
}

/// Registered QML module (`qmlRegisterModule` + `qmlProtectModule`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QmlModuleRegistration {
    pub uri: String,
    pub version_major: u32,
    pub version_minor: u32,
    pub protected: bool,
    pub types: Vec<QmlTypeEntry>,
}

/// Registry holding QML type/module registrations and global flags
/// (`g_qmlTypesAreRegistered`, `g_qmlTypesClearPending`).
#[derive(Debug, Clone, Default)]
pub struct QmlTypeRegistry {
    pub types_are_registered: bool,
    pub clear_pending: bool,
    pub modules: BTreeMap<String, QmlModuleRegistration>,
}

impl QmlTypeRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    fn ensure_module_mut(&mut self, uri: &str, version_major: u32) -> &mut QmlModuleRegistration {
        self.modules
            .entry(uri.to_string())
            .or_insert_with(|| QmlModuleRegistration {
                uri: uri.to_string(),
                version_major,
                version_minor: QML_VERSION_MINOR,
                protected: false,
                types: Vec::new(),
            })
    }

    pub fn register_type_and_revisions(&mut self, cpp_type: &str, uri: &str, version_major: u32) {
        let module = self.ensure_module_mut(uri, version_major);
        module.types.push(QmlTypeEntry {
            cpp_type: cpp_type.to_string(),
            qml_name: cpp_type.to_string(),
            version_major,
            version_minor: QML_VERSION_MINOR,
            kind: QmlRegistrationKind::TypeAndRevisions,
        });
    }

    pub fn register_anonymous_type(&mut self, cpp_type: &str, uri: &str, version_major: u32) {
        let module = self.ensure_module_mut(uri, version_major);
        module.types.push(QmlTypeEntry {
            cpp_type: cpp_type.to_string(),
            qml_name: String::new(),
            version_major,
            version_minor: QML_VERSION_MINOR,
            kind: QmlRegistrationKind::AnonymousType,
        });
    }

    pub fn register_namespace_and_revisions(
        &mut self,
        cpp_type: &str,
        uri: &str,
        version_major: u32,
    ) {
        let module = self.ensure_module_mut(uri, version_major);
        module.types.push(QmlTypeEntry {
            cpp_type: cpp_type.to_string(),
            qml_name: cpp_type.to_string(),
            version_major,
            version_minor: QML_VERSION_MINOR,
            kind: QmlRegistrationKind::NamespaceAndRevisions,
        });
    }

    pub fn register_named_type(
        &mut self,
        cpp_type: &str,
        uri: &str,
        version_major: u32,
        version_minor: u32,
        qml_name: &str,
    ) {
        let module = self.ensure_module_mut(uri, version_major);
        module.types.push(QmlTypeEntry {
            cpp_type: cpp_type.to_string(),
            qml_name: qml_name.to_string(),
            version_major,
            version_minor,
            kind: QmlRegistrationKind::NamedType,
        });
    }

    pub fn register_module(&mut self, uri: &str, version_major: u32, version_minor: u32) {
        let module = self.ensure_module_mut(uri, version_major);
        module.version_major = version_major;
        module.version_minor = version_minor;
    }

    pub fn protect_module(&mut self, uri: &str, version_major: u32) {
        let module = self.ensure_module_mut(uri, version_major);
        module.protected = true;
    }

    /// Mirrors `qmlClearTypeRegistrations()` + resetting global flags.
    pub fn clear_qml_types(&mut self) {
        self.modules.clear();
        self.types_are_registered = false;
        self.clear_pending = false;
    }

    /// Mirrors `MainUI::clearPendingQMLTypes()`.
    pub fn clear_pending_qml_types(&mut self) {
        if self.clear_pending {
            self.clear_qml_types();
        }
    }
}

static GLOBAL_QML_REGISTRY: OnceLock<Arc<Mutex<QmlTypeRegistry>>> = OnceLock::new();

pub fn global_qml_registry() -> Arc<Mutex<QmlTypeRegistry>> {
    GLOBAL_QML_REGISTRY
        .get_or_init(|| Arc::new(Mutex::new(QmlTypeRegistry::new())))
        .clone()
}

/// Pure-Rust equivalent of C++ `MainUI`.
pub struct MainUi {
    intf: QtIntf,
    main_ctx: MainCtx,
    interface_window: InterfaceWindow,
    config: MainUiBuildConfig,
    component: Option<QmlComponent>,
    root_item: Option<QuickItem>,
    engine_bound: Option<u64>,
    env_overrides: BTreeMap<String, String>,
    registry: Arc<Mutex<QmlTypeRegistry>>,
    owns_registration: bool,
}

impl MainUi {
    /// Mirrors `MainUI::MainUI(qt_intf_t *p_intf, MainCtx *mainCtx, QWindow* interfaceWindow, QObject *parent)`.
    pub fn try_new(
        intf: QtIntf,
        main_ctx: MainCtx,
        interface_window: InterfaceWindow,
    ) -> VlcResult<Self> {
        Self::try_with_config_and_registry(
            intf,
            main_ctx,
            interface_window,
            MainUiBuildConfig::default(),
            global_qml_registry(),
        )
    }

    /// Fallible constructor allowing explicit build flags and a custom `QmlTypeRegistry`.
    pub fn try_with_config_and_registry(
        intf: QtIntf,
        main_ctx: MainCtx,
        interface_window: InterfaceWindow,
        config: MainUiBuildConfig,
        registry: Arc<Mutex<QmlTypeRegistry>>,
    ) -> VlcResult<Self> {
        let mut ui = Self {
            intf,
            main_ctx,
            interface_window,
            config,
            component: None,
            root_item: None,
            engine_bound: None,
            env_overrides: BTreeMap::new(),
            registry,
            owns_registration: false,
        };

        ui.register_qml_types()?;

        // Mirror `if (qEnvironmentVariableIsEmpty("QT_QUICK_FLICKABLE_WHEEL_DECELERATION"))`
        // without calling unsafe `std::env::set_var` in Rust 2024 edition.
        let is_empty = match std::env::var(ENV_FLICKABLE_WHEEL_DECELERATION) {
            Ok(v) => v.is_empty(),
            Err(_) => true,
        };
        if is_empty {
            ui.env_overrides.insert(
                ENV_FLICKABLE_WHEEL_DECELERATION.to_string(),
                DEFAULT_FLICKABLE_WHEEL_DECELERATION.to_string(),
            );
        }

        Ok(ui)
    }

    pub fn intf(&self) -> &QtIntf {
        &self.intf
    }

    pub fn intf_mut(&mut self) -> &mut QtIntf {
        &mut self.intf
    }

    pub fn main_ctx(&self) -> &MainCtx {
        &self.main_ctx
    }

    pub fn interface_window(&self) -> &InterfaceWindow {
        &self.interface_window
    }

    pub fn component(&self) -> Option<&QmlComponent> {
        self.component.as_ref()
    }

    pub fn engine_bound_id(&self) -> Option<u64> {
        self.engine_bound
    }

    pub fn env_override(&self, key: &str) -> Option<&str> {
        self.env_overrides.get(key).map(|s| s.as_str())
    }

    /// Returns the effective `QT_QUICK_FLICKABLE_WHEEL_DECELERATION` value.
    pub fn flickable_wheel_deceleration(&self) -> String {
        if let Some(val) = self.env_overrides.get(ENV_FLICKABLE_WHEEL_DECELERATION) {
            return val.clone();
        }
        std::env::var(ENV_FLICKABLE_WHEEL_DECELERATION)
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| DEFAULT_FLICKABLE_WHEEL_DECELERATION.to_string())
    }

    pub fn registry(&self) -> &Arc<Mutex<QmlTypeRegistry>> {
        &self.registry
    }

    /// Mirrors `MainUI::setup(QQmlEngine* engine)`.
    pub fn setup(&mut self, engine: &mut QmlEngine) -> bool {
        self.engine_bound = Some(engine.id);

        if self.main_ctx.has_media_library() {
            engine.add_image_provider(PROVIDER_ID_ML_CUSTOM_COVER, ImageProviderKind::MLCustomCover);
        }

        engine.add_image_provider(PROVIDER_ID_EFFECTS, ImageProviderKind::Effects);
        engine.add_image_provider(PROVIDER_ID_SVG_COLOR_IMAGE, ImageProviderKind::SvgColorImage);
        engine.add_image_provider(PROVIDER_ID_VLC_ACCESS, ImageProviderKind::VlcAccess);

        let comp =
            engine.build_component(MAIN_INTERFACE_QML_URL, QmlCompilationMode::PreferSynchronous);

        if comp.is_loading() {
            self.intf.msg_warn("component is still loading");
        }

        if comp.is_error() {
            for error in comp.errors() {
                self.intf.msg_err(format!(
                    "qml loading {} {}:{}",
                    error.description, error.url, error.line
                ));
            }
            if self.config.qt_static {
                self.intf
                    .msg_err("Missing qml modules from qt contribs.");
            } else {
                self.intf
                    .msg_err("Install missing modules using your packaging tool");
            }
            self.component = Some(comp);
            return false;
        }

        self.component = Some(comp);
        true
    }

    /// Mirrors `MainUI::createRootItem()`.
    pub fn create_root_item(&mut self) -> VlcResult<QuickItem> {
        if let Some(root) = &self.root_item {
            return Ok(root.clone());
        }

        let mut comp = self.component.take().ok_or_else(|| {
            VlcError::InvalidArg("create_root_item called before setup()".to_string())
        })?;

        let root_object = comp.create();

        if comp.is_error() {
            for error in comp.errors() {
                self.intf.msg_err(format!(
                    "qml loading {} {}:{}",
                    error.description, error.url, error.line
                ));
            }
            return Err(VlcError::Generic("QML component creation failed".to_string()));
        }

        let Some(root_obj) = root_object else {
            self.intf
                .msg_err("unable to create main interface, no root item");
            return Err(VlcError::NoObj);
        };

        if !root_obj.is_quick_item {
            self.intf.msg_err("unexpected type of qml root item");
            return Err(VlcError::BadVar);
        }

        let item = QuickItem {
            object_name: root_obj.object_name,
            type_name: root_obj.type_name,
        };
        self.root_item = Some(item.clone());
        Ok(item)
    }

    /// Mirrors `MainUI::clearPendingQMLTypes()` on the global registry.
    pub fn clear_pending_qml_types() {
        let registry = global_qml_registry();
        if let Ok(mut reg) = registry.lock() {
            reg.clear_pending_qml_types();
        }
    }

    /// Mirrors `MainUI::registerQMLTypes()`.
    fn register_qml_types(&mut self) -> VlcResult<()> {
        let mut reg = self
            .registry
            .lock()
            .map_err(|_| VlcError::Generic("QML registry lock poisoned".to_string()))?;

        // Types of a previous instance whose engine is now destroyed
        reg.clear_pending_qml_types();
        if reg.types_are_registered {
            return Err(VlcError::InvalidArg(
                "QML types are already registered".to_string(),
            ));
        }

        // Pre-validate required context readiness so partial registrations are never left behind.
        if !self.main_ctx.singleton_ready {
            return Err(VlcError::NoObj);
        }
        if self.config.win32 && !self.main_ctx.is_win32_ctx {
            return Err(VlcError::BadVar);
        }
        if !self.main_ctx.dialogs_ready
            || !self.main_ctx.player_controller_ready
            || !self.main_ctx.playlist_controller_ready
            || (self.main_ctx.has_media_library() && !self.main_ctx.media_lib_ready)
        {
            return Err(VlcError::NoObj);
        }

        // 1. VLC.MainInterface
        {
            let uri = URI_VLC_MAIN_INTERFACE;
            if !self.main_ctx.singleton_ready {
                return Err(VlcError::NoObj);
            }
            reg.register_type_and_revisions("MainCtx", uri, QML_VERSION_MAJOR);
            if self.config.win32 {
                if !self.main_ctx.is_win32_ctx {
                    return Err(VlcError::BadVar);
                }
                reg.register_anonymous_type("MainCtxWin32", uri, QML_VERSION_MAJOR);
            }
            for ty in [
                "SearchCtx",
                "SortCtx",
                "SidePanelCtx",
                "UINotifier",
                "NavigationHistory",
                "VideoSurface",
                "BaseModel",
                "VLCVarChoiceModel",
                "CSDButton",
                "CSDButtonModel",
                "CSDMenu",
                "NavigationAttached",
                "AboutModel",
            ] {
                reg.register_type_and_revisions(ty, uri, QML_VERSION_MAJOR);
            }
            if self.config.update_check {
                reg.register_type_and_revisions("UpdateModel", uri, QML_VERSION_MAJOR);
            }
            reg.register_type_and_revisions("NavigationModel", uri, QML_VERSION_MAJOR);
            reg.register_type_and_revisions("NavigationBarContextMenu", uri, QML_VERSION_MAJOR);

            // Foreign types
            for foreign in [
                FOREIGN_ABSTRACT_PROXY_MODEL,
                FOREIGN_WINDOW,
                FOREIGN_SCREEN,
                FOREIGN_SORT_FILTER_PROXY_MODEL,
                FOREIGN_MESSAGE_BOX,
            ] {
                reg.register_type_and_revisions(foreign.cpp_type, uri, QML_VERSION_MAJOR);
            }

            reg.register_module(uri, QML_VERSION_MAJOR, QML_VERSION_MINOR);
            reg.protect_module(uri, QML_VERSION_MAJOR);
        }

        // 2. VLC.Dialogs
        {
            let uri = URI_VLC_DIALOGS;
            if !self.main_ctx.dialogs_ready {
                return Err(VlcError::NoObj);
            }
            for ty in [
                "VLCDialog",
                "VLCDialogModel",
                "DialogId",
                "DialogsProvider",
                "DialogErrorModel",
            ] {
                reg.register_type_and_revisions(ty, uri, QML_VERSION_MAJOR);
            }
            reg.register_module(uri, QML_VERSION_MAJOR, QML_VERSION_MINOR);
            reg.protect_module(uri, QML_VERSION_MAJOR);
        }

        // 3. VLC.Menus
        {
            let uri = URI_VLC_MENUS;
            for ty in [
                "StringListMenu",
                "SortMenu",
                "SortMenuVideo",
                "SortMenuAlbums",
                "QmlGlobalMenu",
                "QmlMenuBar",
            ] {
                reg.register_type_and_revisions(ty, uri, QML_VERSION_MAJOR);
            }
            reg.register_module(uri, QML_VERSION_MAJOR, QML_VERSION_MINOR);
            reg.protect_module(uri, QML_VERSION_MAJOR);
        }

        // 4. VLC.Player
        {
            let uri = URI_VLC_PLAYER;
            if !self.main_ctx.player_controller_ready {
                return Err(VlcError::NoObj);
            }
            for ty in [
                "TrackListModel",
                "TitleListModel",
                "ChapterListModel",
                "ProgramListModel",
                "PlayerController",
                "MainPlayerController",
                "TimedText",
                "PlayerHighResolutionTimeUpdater",
            ] {
                reg.register_type_and_revisions(ty, uri, QML_VERSION_MAJOR);
            }
            reg.register_namespace_and_revisions(
                "VLCTickForeign::staticMetaObject",
                uri,
                QML_VERSION_MAJOR,
            );
            for ty in [
                "VLCDuration",
                "VLCTime",
                "QmlBookmarkMenu",
                "QmlProgramMenu",
                "QmlRendererMenu",
                "QmlSubtitleMenu",
                "QmlAudioMenu",
                "QmlAudioContextMenu",
            ] {
                reg.register_type_and_revisions(ty, uri, QML_VERSION_MAJOR);
            }
            reg.register_module(uri, QML_VERSION_MAJOR, QML_VERSION_MINOR);
            reg.protect_module(uri, QML_VERSION_MAJOR);
        }

        // 5. VLC.PlayerControls
        {
            let uri = URI_VLC_PLAYER_CONTROLS;
            for ty in [
                "ControlbarProfileModel",
                "ControlbarProfile",
                "PlayerControlbarModel",
                "ControlListModel",
                "ControlListFilter",
            ] {
                reg.register_type_and_revisions(ty, uri, QML_VERSION_MAJOR);
            }
            reg.register_module(uri, QML_VERSION_MAJOR, QML_VERSION_MINOR);
            reg.protect_module(uri, QML_VERSION_MAJOR);
        }

        // 6. VLC.Playlist
        {
            let uri = URI_VLC_PLAYLIST;
            if !self.main_ctx.playlist_controller_ready {
                return Err(VlcError::NoObj);
            }
            for ty in [
                "PlaylistItem",
                "PlaylistListModel",
                "PlaylistContextMenu",
                "PlaylistController",
                "MainPlaylistController",
            ] {
                reg.register_type_and_revisions(ty, uri, QML_VERSION_MAJOR);
            }
            reg.register_module(uri, QML_VERSION_MAJOR, QML_VERSION_MINOR);
            reg.protect_module(uri, QML_VERSION_MAJOR);
        }

        // 7. VLC.Network
        {
            let uri = URI_VLC_NETWORK;
            for ty in [
                "NetworkMediaModel",
                "NetworkDeviceModel",
                "NetworkSourcesModel",
                "AddonsModel",
                "StandardPathModel",
                "MLFoldersBaseModel",
                "MLFoldersModel",
                "MLBannedFoldersModel",
                "NetworkMediaContextMenu",
                "NetworkDeviceContextMenu",
            ] {
                reg.register_type_and_revisions(ty, uri, QML_VERSION_MAJOR);
            }
            reg.register_module(uri, QML_VERSION_MAJOR, QML_VERSION_MINOR);
            reg.protect_module(uri, QML_VERSION_MAJOR);
        }

        // 8. VLC.Style
        {
            let uri = URI_VLC_STYLE;
            for ty in [
                "ColorSchemeModel",
                "Theme",
                "ColorProperty",
                "SystemPalette",
                "VLCIcons",
            ] {
                reg.register_type_and_revisions(ty, uri, QML_VERSION_MAJOR);
            }
            reg.register_module(uri, QML_VERSION_MAJOR, QML_VERSION_MINOR);
            reg.protect_module(uri, QML_VERSION_MAJOR);
        }

        // 9. VLC.Util
        {
            let uri = URI_VLC_UTIL;
            for ty in [
                "QmlKeyHelper",
                "Effects",
                "SVGColorImageBuilder",
                "SVGColorImage",
                "VLCAccessImage",
                "DelayEstimator",
                "WheelToVLCConverter",
                "ImageLuminanceExtractor",
                "ItemKeyEventFilter",
                "FlickableScrollHandler",
            ] {
                reg.register_type_and_revisions(ty, uri, QML_VERSION_MAJOR);
            }

            if self.intf.var_inherit_bool(VAR_QT_USE_SCROLL_HANDLER) {
                reg.register_type_and_revisions("Kirigami::WheelHandler", uri, QML_VERSION_MAJOR);
            } else {
                reg.register_named_type(
                    "DummyFlickableScrollHandler",
                    uri,
                    QML_VERSION_MAJOR,
                    QML_VERSION_MINOR,
                    "FlickableScrollHandler",
                );
            }

            for ty in [
                "ListSelectionModel",
                "TextureProviderObserver",
                "TextureProviderIndirection",
                "SGManipulator",
                "AccessibleCompatAttached",
            ] {
                reg.register_type_and_revisions(ty, uri, QML_VERSION_MAJOR);
            }
            reg.register_module(uri, QML_VERSION_MAJOR, QML_VERSION_MINOR);
            reg.protect_module(uri, QML_VERSION_MAJOR);
        }

        // 10. VLC.Widgets
        {
            let uri = URI_VLC_WIDGETS;
            for ty in [
                "CSDThemeImage",
                "ViewBlockingRectangle",
                "RoundedCornerMask",
                "FadingEdgeMask",
                "PointingToolTipAttached",
            ] {
                reg.register_type_and_revisions(ty, uri, QML_VERSION_MAJOR);
            }
            if self.config.qt_quick_private {
                reg.register_type_and_revisions("ShaderEffectExt", uri, QML_VERSION_MAJOR);
            }
            reg.register_module(uri, QML_VERSION_MAJOR, QML_VERSION_MINOR);
            reg.protect_module(uri, QML_VERSION_MAJOR);
        }

        // 11. VLC.MediaLibrary (conditional on MainCtx::hasMediaLibrary())
        if self.main_ctx.has_media_library() {
            let uri = URI_VLC_MEDIA_LIBRARY;
            if !self.main_ctx.media_lib_ready {
                return Err(VlcError::NoObj);
            }
            for ty in [
                "MediaLib",
                "MLItemId",
                "MLBaseModel",
                "MLAlbumModel",
                "MLArtistModel",
                "MLAudioModel",
                "MLGenreModel",
                "MLUrlModel",
                "MLMediaModel",
                "MLVideoModel",
                "MLRecentVideoModel",
                "MLVideoGroupsModel",
                "MLVideoFoldersModel",
                "MLPlaylistListModel",
                "MLPlaylistModel",
                "MLBookmarkModel",
                "MLRecentMediaModel",
                "PlaylistListContextMenu",
                "PlaylistMediaContextMenu",
            ] {
                reg.register_type_and_revisions(ty, uri, QML_VERSION_MAJOR);
            }
            reg.register_module(uri, QML_VERSION_MAJOR, QML_VERSION_MINOR);
            reg.protect_module(uri, QML_VERSION_MAJOR);
        }

        reg.types_are_registered = true;
        self.owns_registration = true;
        Ok(())
    }
}

impl Drop for MainUi {
    /// Mirrors `MainUI::~MainUI()`.
    fn drop(&mut self) {
        if !self.owns_registration {
            return;
        }
        if let Ok(mut reg) = self.registry.lock() {
            if self.engine_bound.is_none() {
                reg.clear_qml_types();
            } else {
                reg.clear_pending = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registers_all_modules_and_conditional_scroll_and_medialib() {
        let reg = Arc::new(Mutex::new(QmlTypeRegistry::new()));
        let mut intf = QtIntf::new();
        intf.set_var(VAR_QT_USE_SCROLL_HANDLER, VlcValue::Bool(true));

        let main_ctx = MainCtx {
            has_media_library: true,
            is_win32_ctx: false,
            ..MainCtx::default()
        };
        let cfg = MainUiBuildConfig {
            win32: false,
            update_check: true,
            qt_quick_private: true,
            qt_static: false,
        };

        let ui = MainUi::try_with_config_and_registry(
            intf,
            main_ctx,
            InterfaceWindow::default(),
            cfg,
            reg.clone(),
        )
        .expect("MainUi should initialize");

        assert_eq!(ui.flickable_wheel_deceleration(), "10000");

        {
            let guard = reg.lock().unwrap();
            assert!(guard.types_are_registered);
            assert!(!guard.clear_pending);
            assert_eq!(guard.modules.len(), 11);
            assert!(guard.modules.values().all(|m| m.protected));

            let util = guard.modules.get(URI_VLC_UTIL).unwrap();
            assert!(util
                .types
                .iter()
                .any(|t| t.cpp_type == "Kirigami::WheelHandler"));
            assert!(!util
                .types
                .iter()
                .any(|t| t.cpp_type == "DummyFlickableScrollHandler"));

            let mi = guard.modules.get(URI_VLC_MAIN_INTERFACE).unwrap();
            assert!(mi.types.iter().any(|t| t.cpp_type == "UpdateModel"));
        }

        drop(ui);
        let guard = reg.lock().unwrap();
        assert!(!guard.types_are_registered);
        assert!(guard.modules.is_empty());
    }

    #[test]
    fn deferred_clear_when_engine_bound_and_no_medialib() {
        let reg = Arc::new(Mutex::new(QmlTypeRegistry::new()));
        let intf = QtIntf::new();
        let main_ctx = MainCtx {
            has_media_library: false,
            is_win32_ctx: true,
            ..MainCtx::default()
        };
        let cfg = MainUiBuildConfig {
            win32: true,
            update_check: false,
            qt_quick_private: false,
            qt_static: false,
        };

        let mut ui = MainUi::try_with_config_and_registry(
            intf,
            main_ctx,
            InterfaceWindow::default(),
            cfg,
            reg.clone(),
        )
        .expect("MainUi should initialize without medialibrary");

        {
            let guard = reg.lock().unwrap();
            assert_eq!(guard.modules.len(), 10);
            assert!(!guard.modules.contains_key(URI_VLC_MEDIA_LIBRARY));
            let util = guard.modules.get(URI_VLC_UTIL).unwrap();
            assert!(util.types.iter().any(|t| {
                t.cpp_type == "DummyFlickableScrollHandler"
                    && t.qml_name == "FlickableScrollHandler"
            }));
        }

        let mut engine = QmlEngine::new(42);
        assert!(ui.setup(&mut engine));
        assert!(!engine.has_image_provider(PROVIDER_ID_ML_CUSTOM_COVER));
        assert!(engine.has_image_provider(PROVIDER_ID_EFFECTS));
        assert!(engine.has_image_provider(PROVIDER_ID_SVG_COLOR_IMAGE));
        assert!(engine.has_image_provider(PROVIDER_ID_VLC_ACCESS));

        let root = ui.create_root_item().expect("root item created");
        assert_eq!(root.object_name, "mainInterfaceRoot");
        // Calling create_root_item again returns the cached item even after component was consumed.
        let root_again = ui.create_root_item().expect("cached root item returned");
        assert_eq!(root, root_again);

        drop(ui);
        // Since an engine was bound, types remain registered with clear_pending = true.
        {
            let mut guard = reg.lock().unwrap();
            assert!(guard.types_are_registered);
            assert!(guard.clear_pending);
            guard.clear_pending_qml_types();
            assert!(!guard.types_are_registered);
            assert!(!guard.clear_pending);
        }
    }

    #[test]
    fn setup_and_create_root_item_error_paths() {
        let reg = Arc::new(Mutex::new(QmlTypeRegistry::new()));
        let mut ui = MainUi::try_with_config_and_registry(
            QtIntf::new(),
            MainCtx::new(true),
            InterfaceWindow::default(),
            MainUiBuildConfig {
                win32: false,
                update_check: false,
                qt_quick_private: true,
                qt_static: false,
            },
            reg,
        )
        .unwrap();

        let mut bad_load_engine = QmlEngine::new(1);
        bad_load_engine.next_component_outcome = Some(ComponentLoadOutcome {
            still_loading: true,
            load_errors: vec![QmlError::new("module missing", MAIN_INTERFACE_QML_URL, 12)],
            create_errors: Vec::new(),
            custom_root_object: None,
        });
        assert!(!ui.setup(&mut bad_load_engine));
        assert!(ui
            .intf()
            .logs()
            .iter()
            .any(|l| l.level == LogLevel::Warning && l.message.contains("still loading")));
        assert!(ui
            .intf()
            .logs()
            .iter()
            .any(|l| l.level == LogLevel::Error && l.message.contains("module missing")));

        let mut non_item_engine = QmlEngine::new(2);
        non_item_engine.next_component_outcome = Some(ComponentLoadOutcome {
            still_loading: false,
            load_errors: Vec::new(),
            create_errors: Vec::new(),
            custom_root_object: Some(Some(QmlObject {
                type_name: "QtObject".to_string(),
                is_quick_item: false,
                object_name: "plainObj".to_string(),
            })),
        });
        assert!(ui.setup(&mut non_item_engine));
        let err = ui.create_root_item().unwrap_err();
        assert_eq!(err, VlcError::BadVar);
        assert!(ui.component().is_none());
    }

    #[test]
    fn duplicate_registration_rejected_and_global_clear_pending_works() {
        let reg = Arc::new(Mutex::new(QmlTypeRegistry::new()));
        let _first = MainUi::try_with_config_and_registry(
            QtIntf::new(),
            MainCtx::new(false),
            InterfaceWindow::default(),
            MainUiBuildConfig {
                win32: false,
                ..MainUiBuildConfig::default()
            },
            reg.clone(),
        )
        .unwrap();

        let second = MainUi::try_with_config_and_registry(
            QtIntf::new(),
            MainCtx::new(false),
            InterfaceWindow::default(),
            MainUiBuildConfig {
                win32: false,
                ..MainUiBuildConfig::default()
            },
            reg.clone(),
        );
        assert!(matches!(second, Err(VlcError::InvalidArg(_))));
        assert!(reg.lock().unwrap().types_are_registered);

        // Exercise global registry pending-clear path.
        let global_reg = global_qml_registry();
        {
            let mut global = global_reg.lock().unwrap();
            global.clear_qml_types();
        }
        let mut global_ui = MainUi::try_new(
            QtIntf::new(),
            MainCtx::new(false),
            InterfaceWindow::default(),
        )
        .unwrap();
        let mut engine = QmlEngine::new(99);
        assert!(global_ui.setup(&mut engine));
        drop(global_ui);
        assert!(global_reg.lock().unwrap().clear_pending);
        MainUi::clear_pending_qml_types();
        assert!(!global_reg.lock().unwrap().clear_pending);
        assert!(!global_reg.lock().unwrap().types_are_registered);
    }
}
