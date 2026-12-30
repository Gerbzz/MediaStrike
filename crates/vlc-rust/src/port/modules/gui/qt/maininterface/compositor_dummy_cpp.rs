//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/compositor_dummy.cpp`
//! (with its interface contract from `compositor_dummy.hpp` and `compositor.hpp`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2020 VLC authors and VideoLAN.
//! Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//! LGPL-2.1-or-later provenance in the `videolan/vlc` MediaStrike port.
//!
//! `CompositorDummy` provides a fallback Qt Quick interface compositor that hosts
//! the QML `MainUI` inside a standalone `QQuickView` without embedding video output
//! surfaces (`setup_vout_window` always returns `false`).

use crate::prelude::*;

/// Discriminator for available Qt video/UI compositors (`vlc::Compositor::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CompositorType {
    DummyCompositor,
    Win7Compositor,
    DirectCompositionCompositor,
    X11Compositor,
    WaylandCompositor,
    PlatformCompositor,
}

/// Resize behavior for a `QuickView` surface (`QQuickView::ResizeMode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum QuickViewResizeMode {
    #[default]
    SizeViewToRootObject,
    SizeRootObjectToView,
}

/// Platform specialization of the interface window handler.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WindowHandlerPlatform {
    Win32,
    Generic,
}

/// Opaque handle representing VLC's `qt_intf_t` interface state.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QtIntf {
    pub module_name: String,
    pub meta: VlcMeta,
}

impl QtIntf {
    pub fn new(module_name: impl Into<String>) -> Self {
        Self {
            module_name: module_name.into(),
            meta: VlcMeta::new(),
        }
    }
}

/// Main Qt interface context (`MainCtx`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MainCtx {
    pub window_title: String,
    pub has_video_embedded: bool,
}

impl MainCtx {
    pub fn new(window_title: impl Into<String>) -> Self {
        Self {
            window_title: window_title.into(),
            has_video_embedded: false,
        }
    }
}

/// Video output window handle (`vlc_window_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcWindow {
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub active: bool,
}

/// Callback invoked when a compositor-owned video output window is destroyed
/// (`vlc::Compositor::VoutDestroyCb`).
pub type VoutDestroyCb = fn(&mut VlcWindow);

/// Minimal representation of a `QQuickItem` node in the QML scene graph.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QuickItem {
    pub object_name: String,
    pub has_active_focus: bool,
}

impl QuickItem {
    pub fn new(object_name: impl Into<String>, has_active_focus: bool) -> Self {
        Self {
            object_name: object_name.into(),
            has_active_focus,
        }
    }
}

/// Minimal representation of a `QQmlEngine` instance.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QmlEngine {
    pub initialized: bool,
    pub import_paths: Vec<String>,
}

impl Default for QmlEngine {
    fn default() -> Self {
        Self {
            initialized: true,
            import_paths: Vec::new(),
        }
    }
}

/// Pure-Rust representation of `QQuickView` / `QWindow`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QuickView {
    default_alpha_buffer: bool,
    resize_mode: QuickViewResizeMode,
    created: bool,
    visible: bool,
    content_url: String,
    engine: QmlEngine,
    root_item: Option<QuickItem>,
}

impl Default for QuickView {
    fn default() -> Self {
        Self::new()
    }
}

impl QuickView {
    /// Creates an uncreated, hidden `QuickView` with default alpha buffer enabled.
    pub fn new() -> Self {
        Self {
            default_alpha_buffer: true,
            resize_mode: QuickViewResizeMode::SizeViewToRootObject,
            created: false,
            visible: false,
            content_url: String::new(),
            engine: QmlEngine::default(),
            root_item: None,
        }
    }

    /// Mirrors `QQuickWindow::setDefaultAlphaBuffer(bool)`.
    pub fn set_default_alpha_buffer(&mut self, enable: bool) {
        self.default_alpha_buffer = enable;
    }

    pub fn default_alpha_buffer(&self) -> bool {
        self.default_alpha_buffer
    }

    /// Mirrors `QQuickView::setResizeMode(...)`.
    pub fn set_resize_mode(&mut self, mode: QuickViewResizeMode) {
        self.resize_mode = mode;
    }

    pub fn resize_mode(&self) -> QuickViewResizeMode {
        self.resize_mode
    }

    /// Mirrors `QWindow::create()`.
    pub fn create(&mut self) {
        self.created = true;
    }

    pub fn is_created(&self) -> bool {
        self.created
    }

    /// Mirrors `QQuickView::engine()`.
    pub fn engine(&self) -> &QmlEngine {
        &self.engine
    }

    pub fn engine_mut(&mut self) -> &mut QmlEngine {
        &mut self.engine
    }

    /// Mirrors `QQuickView::setContent(QUrl(), nullptr, rootItem)`.
    pub fn set_content(&mut self, url: impl Into<String>, root_item: QuickItem) {
        self.content_url = url.into();
        self.root_item = Some(root_item);
    }

    pub fn content_url(&self) -> &str {
        &self.content_url
    }

    pub fn root_item(&self) -> Option<&QuickItem> {
        self.root_item.as_ref()
    }

    /// Mirrors `QWindow::setVisible(bool)`.
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Mirrors `QQuickWindow::activeFocusItem()`.
    pub fn active_focus_item(&self) -> Option<&QuickItem> {
        self.root_item
            .as_ref()
            .filter(|item| item.has_active_focus)
    }
}

/// Pure-Rust representation of `InterfaceWindowHandler` / `InterfaceWindowHandlerWin32`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InterfaceWindowHandler {
    pub platform: WindowHandlerPlatform,
    pub intf_module: String,
    pub window_title: String,
}

impl InterfaceWindowHandler {
    pub fn new(intf: &QtIntf, main_ctx: &MainCtx) -> Self {
        let platform = if cfg!(target_os = "windows") {
            WindowHandlerPlatform::Win32
        } else {
            WindowHandlerPlatform::Generic
        };
        Self {
            platform,
            intf_module: intf.module_name.clone(),
            window_title: main_ctx.window_title.clone(),
        }
    }
}

/// Pure-Rust representation of `MainUI` setup and root item creation.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MainUi {
    pub allow_setup: bool,
    pub root_item_name: Option<String>,
    pub root_has_focus: bool,
    is_setup: bool,
}

impl Default for MainUi {
    fn default() -> Self {
        Self {
            allow_setup: true,
            root_item_name: Some("MainInterfaceRoot".to_string()),
            root_has_focus: true,
            is_setup: false,
        }
    }
}

impl MainUi {
    /// Mirrors `MainUI::setup(QQmlEngine *)`.
    pub fn setup(&mut self, engine: &QmlEngine) -> bool {
        if !self.allow_setup || !engine.initialized {
            return false;
        }
        self.is_setup = true;
        true
    }

    /// Mirrors `MainUI::createRootItem()`.
    pub fn create_root_item(&self) -> Option<QuickItem> {
        if !self.is_setup {
            return None;
        }
        self.root_item_name
            .as_ref()
            .map(|name| QuickItem::new(name.clone(), self.root_has_focus))
    }
}

/// Abstract compositor interface (`vlc::Compositor`).
pub trait Compositor {
    fn init(&mut self) -> bool;

    fn make_main_interface(
        &mut self,
        main_ctx: MainCtx,
        about_to_show: Option<&mut dyn FnMut(&mut QuickView)>,
    ) -> bool;

    fn destroy_main_interface(&mut self);

    fn unload_gui(&mut self);

    fn setup_vout_window(
        &mut self,
        wnd: &mut VlcWindow,
        destroy_cb: Option<VoutDestroyCb>,
    ) -> bool;

    fn interface_main_window(&self) -> Option<&QuickView>;

    fn compositor_type(&self) -> CompositorType;

    fn active_focus_item(&self) -> Option<&QuickItem>;
}

/// Fallback Qt Quick compositor (`vlc::CompositorDummy`) that renders the QML UI
/// in a standalone `QuickView` and declines video output window integration.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CompositorDummy {
    intf: QtIntf,
    intf_window_handler: Option<InterfaceWindowHandler>,
    main_ctx: Option<MainCtx>,
    qml_widget: Option<QuickView>,
    ui_template: MainUi,
}

impl CompositorDummy {
    /// Constructs a new `CompositorDummy` bound to `p_intf`.
    pub fn new(intf: QtIntf) -> Self {
        Self {
            intf,
            intf_window_handler: None,
            main_ctx: None,
            qml_widget: None,
            ui_template: MainUi::default(),
        }
    }

    /// Configures the `MainUi` template used during `make_main_interface`.
    pub fn with_ui_template(mut self, ui_template: MainUi) -> Self {
        self.ui_template = ui_template;
        self
    }

    /// Returns the bound `QtIntf`.
    pub fn intf(&self) -> &QtIntf {
        &self.intf
    }

    /// Returns the active `MainCtx`, if `make_main_interface` has been called.
    pub fn main_ctx(&self) -> Option<&MainCtx> {
        self.main_ctx.as_ref()
    }

    /// Returns the active `InterfaceWindowHandler`, if GUI is currently loaded.
    pub fn window_handler(&self) -> Option<&InterfaceWindowHandler> {
        self.intf_window_handler.as_ref()
    }

    /// Checked wrapper over `make_main_interface` returning a `VlcResult<()>`.
    pub fn try_make_main_interface(
        &mut self,
        main_ctx: MainCtx,
        about_to_show: Option<&mut dyn FnMut(&mut QuickView)>,
    ) -> VlcResult<()> {
        if self.make_main_interface(main_ctx, about_to_show) {
            Ok(())
        } else {
            Err(VlcError::Generic(
                "CompositorDummy failed to initialize MainUI".to_string(),
            ))
        }
    }
}

impl Compositor for CompositorDummy {
    fn init(&mut self) -> bool {
        true
    }

    fn make_main_interface(
        &mut self,
        main_ctx: MainCtx,
        about_to_show: Option<&mut dyn FnMut(&mut QuickView)>,
    ) -> bool {
        self.main_ctx = Some(main_ctx);

        let mut view = QuickView::new();
        view.set_default_alpha_buffer(false);
        view.set_resize_mode(QuickViewResizeMode::SizeRootObjectToView);
        view.create();

        if let Some(ctx) = self.main_ctx.as_ref() {
            self.intf_window_handler = Some(InterfaceWindowHandler::new(&self.intf, ctx));
        }

        let mut ui = self.ui_template.clone();
        if !ui.setup(view.engine()) {
            self.qml_widget = Some(view);
            return false;
        }

        let Some(root_item) = ui.create_root_item() else {
            self.qml_widget = Some(view);
            return false;
        };

        view.set_content("", root_item);

        if let Some(callback) = about_to_show {
            callback(&mut view);
        }

        view.set_visible(true);
        self.qml_widget = Some(view);
        true
    }

    fn destroy_main_interface(&mut self) {
        self.unload_gui();
    }

    fn unload_gui(&mut self) {
        self.intf_window_handler = None;
        self.qml_widget = None;
    }

    fn setup_vout_window(
        &mut self,
        _wnd: &mut VlcWindow,
        _destroy_cb: Option<VoutDestroyCb>,
    ) -> bool {
        // Dummy compositor doesn't handle window integration.
        false
    }

    fn interface_main_window(&self) -> Option<&QuickView> {
        self.qml_widget.as_ref()
    }

    fn compositor_type(&self) -> CompositorType {
        CompositorType::DummyCompositor
    }

    fn active_focus_item(&self) -> Option<&QuickItem> {
        self.qml_widget
            .as_ref()
            .and_then(QuickView::active_focus_item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_type_and_vout_rejection() {
        let mut comp = CompositorDummy::new(QtIntf::new("qt"));
        assert!(comp.init());
        assert_eq!(comp.compositor_type(), CompositorType::DummyCompositor);

        let mut wnd = VlcWindow {
            id: 42,
            width: 1280,
            height: 720,
            active: true,
        };
        assert!(!comp.setup_vout_window(&mut wnd, None));
        assert!(comp.interface_main_window().is_none());
        assert!(comp.active_focus_item().is_none());
    }

    #[test]
    fn make_main_interface_lifecycle_and_callback_order() {
        let mut comp = CompositorDummy::new(QtIntf::new("qt"));
        let mut callback_saw_hidden_created_view = false;

        let ok = comp.make_main_interface(
            MainCtx::new("VLC media player"),
            Some(&mut |view: &mut QuickView| {
                callback_saw_hidden_created_view =
                    view.is_created() && !view.is_visible() && !view.default_alpha_buffer();
            }),
        );
        assert!(ok);
        assert!(callback_saw_hidden_created_view);

        let view = comp
            .interface_main_window()
            .expect("main window should exist");
        assert!(view.is_visible());
        assert_eq!(view.resize_mode(), QuickViewResizeMode::SizeRootObjectToView);
        assert!(!view.default_alpha_buffer());
        assert_eq!(
            comp.active_focus_item().map(|i| i.object_name.as_str()),
            Some("MainInterfaceRoot")
        );
        assert!(comp.window_handler().is_some());

        comp.destroy_main_interface();
        assert!(comp.interface_main_window().is_none());
        assert!(comp.window_handler().is_none());
        assert!(comp.active_focus_item().is_none());
    }

    #[test]
    fn make_main_interface_fails_when_ui_setup_or_root_item_fails() {
        let failing_setup_ui = MainUi {
            allow_setup: false,
            ..MainUi::default()
        };
        let mut comp_setup_fail =
            CompositorDummy::new(QtIntf::new("qt")).with_ui_template(failing_setup_ui);
        assert!(comp_setup_fail
            .try_make_main_interface(MainCtx::new("VLC"), None)
            .is_err());
        assert!(comp_setup_fail
            .interface_main_window()
            .is_some_and(|v| !v.is_visible()));

        let missing_root_ui = MainUi {
            allow_setup: true,
            root_item_name: None,
            ..MainUi::default()
        };
        let mut comp_root_fail =
            CompositorDummy::new(QtIntf::new("qt")).with_ui_template(missing_root_ui);
        assert!(!comp_root_fail.make_main_interface(MainCtx::new("VLC"), None));
        assert!(comp_root_fail
            .interface_main_window()
            .is_some_and(|v| !v.is_visible()));
    }
}
