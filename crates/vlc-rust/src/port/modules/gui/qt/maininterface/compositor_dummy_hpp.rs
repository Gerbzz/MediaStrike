//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/compositor_dummy.hpp`.
//!
//! Copyright (C) 2020 VLC authors and VideoLAN
//!
//! Upstream license: GPL-2.0-or-later (compatible with MediaStrike's
//! LGPL-2.1-or-later / GPL-2.0-or-later VLC provenance).
//!
//! Declares [`CompositorDummy`], the fallback Qt compositor implementation that
//! hosts the QML main interface in a standalone `QQuickView` without video
//! surface embedding (`setup_vout_window` always returns `false`).

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// Callback invoked when a video output window (`vlc_window_t`) is destroyed
/// (`Compositor::VoutDestroyCb`).
pub type VoutDestroyCb = fn(&mut VlcWindow);

/// Callback invoked right before showing the quick window in
/// [`Compositor::make_main_interface`].
pub type AboutToShowQuickWindowCb = Box<dyn FnOnce(&mut QQuickWindow)>;

/// Available Qt compositor backends (`vlc::Compositor::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CompositorType {
    DummyCompositor,
    Win7Compositor,
    DirectCompositionCompositor,
    X11Compositor,
    WaylandCompositor,
    PlatformCompositor,
}

impl fmt::Display for CompositorType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::DummyCompositor => "DummyCompositor",
            Self::Win7Compositor => "Win7Compositor",
            Self::DirectCompositionCompositor => "DirectCompositionCompositor",
            Self::X11Compositor => "X11Compositor",
            Self::WaylandCompositor => "WaylandCompositor",
            Self::PlatformCompositor => "PlatformCompositor",
        };
        f.write_str(name)
    }
}

/// Opaque Qt interface descriptor (`qt_intf_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QtIntf {
    pub id: u64,
    pub parent_id: Option<u64>,
    pub title: String,
    pub has_video_on_top: bool,
}

impl Default for QtIntf {
    fn default() -> Self {
        Self {
            id: 0,
            parent_id: None,
            title: String::from("VLC media player"),
            has_video_on_top: false,
        }
    }
}

impl QtIntf {
    /// Creates a new Qt interface descriptor with the given identifier.
    pub fn new(id: u64) -> Self {
        Self {
            id,
            ..Self::default()
        }
    }
}

/// Main Qt UI context passed to compositor initialization (`MainCtx`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MainCtx {
    pub id: u64,
    pub ui_ready: bool,
    pub root_item_available: bool,
    pub interface_visible: bool,
}

impl Default for MainCtx {
    fn default() -> Self {
        Self {
            id: 1,
            ui_ready: true,
            root_item_available: true,
            interface_visible: true,
        }
    }
}

impl MainCtx {
    /// Creates a default ready [`MainCtx`] instance.
    pub fn new(id: u64) -> Self {
        Self {
            id,
            ..Self::default()
        }
    }
}

/// Opaque VLC video output window handle (`vlc_window_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcWindow {
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub active: bool,
}

impl Default for VlcWindow {
    fn default() -> Self {
        Self {
            id: 0,
            width: 0,
            height: 0,
            active: false,
        }
    }
}

/// Focused QML scene item (`QQuickItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QQuickItem {
    pub object_name: String,
    pub has_focus: bool,
    pub enabled: bool,
}

impl QQuickItem {
    /// Creates a named QML item.
    pub fn new(object_name: impl Into<String>) -> Self {
        Self {
            object_name: object_name.into(),
            has_focus: false,
            enabled: true,
        }
    }
}

/// Base window handle (`QWindow`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QWindow {
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub visible: bool,
    pub created: bool,
}

impl Default for QWindow {
    fn default() -> Self {
        Self {
            title: String::new(),
            width: 800,
            height: 600,
            visible: false,
            created: false,
        }
    }
}

/// Quick window state (`QQuickWindow`) wrapping [`QWindow`] properties.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QQuickWindow {
    pub window: QWindow,
    pub default_alpha_buffer: bool,
}

/// Resize behavior for [`QQuickView`] (`QQuickView::ResizeMode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum QuickViewResizeMode {
    SizeViewToRootObject,
    #[default]
    SizeRootObjectToView,
}

/// QML view surface hosting the root interface item (`QQuickView`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QQuickView {
    pub quick_window: QQuickWindow,
    pub resize_mode: QuickViewResizeMode,
    pub root_item: Option<QQuickItem>,
    pub active_focus: Option<QQuickItem>,
}

impl Default for QQuickView {
    fn default() -> Self {
        Self {
            quick_window: QQuickWindow::default(),
            resize_mode: QuickViewResizeMode::SizeRootObjectToView,
            root_item: None,
            active_focus: None,
        }
    }
}

impl QQuickView {
    /// Creates a new unshown [`QQuickView`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the resize mode (`QQuickView::setResizeMode`).
    pub fn set_resize_mode(&mut self, mode: QuickViewResizeMode) {
        self.resize_mode = mode;
    }

    /// Allocates native window resources (`QWindow::create`).
    pub fn create(&mut self) {
        self.quick_window.window.created = true;
    }

    /// Attaches the root QML item (`QQuickView::setContent`).
    pub fn set_content(&mut self, root_item: QQuickItem) {
        let focus_item = if root_item.has_focus {
            Some(root_item.clone())
        } else {
            None
        };
        self.root_item = Some(root_item);
        if focus_item.is_some() {
            self.active_focus = focus_item;
        }
    }

    /// Controls window visibility (`QWindow::setVisible`).
    pub fn set_visible(&mut self, visible: bool) {
        self.quick_window.window.visible = visible;
    }

    /// Returns the underlying [`QWindow`] reference.
    pub fn as_window(&self) -> &QWindow {
        &self.quick_window.window
    }

    /// Returns the currently active focus item, if any.
    pub fn active_focus_item(&self) -> Option<&QQuickItem> {
        self.active_focus.as_ref()
    }
}

/// Coordinates interface window events between `qt_intf_t`, `MainCtx`, and
/// the QML window (`InterfaceWindowHandler`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InterfaceWindowHandler {
    pub intf_id: u64,
    pub main_ctx_id: u64,
    pub window_title: String,
}

impl InterfaceWindowHandler {
    /// Binds a window handler to the interface, main context, and view window.
    pub fn new(intf: &QtIntf, main_ctx: &MainCtx, window: &QWindow) -> Self {
        Self {
            intf_id: intf.id,
            main_ctx_id: main_ctx.id,
            window_title: window.title.clone(),
        }
    }
}

/// Pure-virtual compositor interface (`vlc::Compositor` in `compositor.hpp`).
pub trait Compositor {
    /// Initializes the compositor backend.
    fn init(&mut self) -> bool;

    /// Builds the main interface window and loads QML content.
    fn make_main_interface(
        &mut self,
        main_ctx: MainCtx,
        about_to_show_quick_window_callback: Option<AboutToShowQuickWindowCb>,
    ) -> bool;

    /// Releases all resources used by the compositor (GUI and video surfaces).
    fn destroy_main_interface(&mut self);

    /// Unloads the UI view from the composition while video may remain active.
    fn unload_gui(&mut self);

    /// Configures a video output window, returning `false` if unsupported.
    fn setup_vout_window(
        &mut self,
        wnd: &mut VlcWindow,
        destroy_cb: Option<VoutDestroyCb>,
    ) -> bool;

    /// Returns the main interface [`QWindow`], if constructed.
    fn interface_main_window(&self) -> Option<&QWindow>;

    /// Returns the concrete [`CompositorType`] identifier.
    fn compositor_type(&self) -> CompositorType;

    /// Returns the currently focused [`QQuickItem`], if any.
    fn active_focus_item(&self) -> Option<&QQuickItem>;
}

/// Fallback Qt compositor (`vlc::CompositorDummy`).
///
/// Renders the Qt/QML interface inside a standalone `QQuickView` without
/// integrating video output surfaces into the scene graph.
#[derive(Debug)]
pub struct CompositorDummy {
    intf: QtIntf,
    intf_window_handler: Option<InterfaceWindowHandler>,
    main_ctx: Option<MainCtx>,
    qml_widget: Option<QQuickView>,
    initialized: bool,
}

impl CompositorDummy {
    /// Constructs a [`CompositorDummy`] for the given [`QtIntf`]
    /// (`CompositorDummy(qt_intf_t *p_intf, QObject* parent = nullptr)`).
    pub fn new(intf: QtIntf) -> Self {
        Self {
            intf,
            intf_window_handler: None,
            main_ctx: None,
            qml_widget: None,
            initialized: false,
        }
    }

    /// Constructs a [`CompositorDummy`] with an explicit parent object id.
    pub fn with_parent(mut intf: QtIntf, parent_id: Option<u64>) -> Self {
        intf.parent_id = parent_id;
        Self::new(intf)
    }

    /// Initializes the dummy compositor (`CompositorDummy::init`).
    pub fn init(&mut self) -> bool {
        self.initialized = true;
        true
    }

    /// Instantiates the `QQuickView`, window handler, and root QML UI
    /// (`CompositorDummy::makeMainInterface`).
    pub fn make_main_interface(
        &mut self,
        main_ctx: MainCtx,
        about_to_show_quick_window_callback: Option<AboutToShowQuickWindowCb>,
    ) -> bool {
        let ui_ready = main_ctx.ui_ready;
        let root_item_available = main_ctx.root_item_available;
        self.main_ctx = Some(main_ctx);

        let mut view = QQuickView::new();
        view.quick_window.default_alpha_buffer = false;
        view.quick_window.window.title = self.intf.title.clone();
        view.set_resize_mode(QuickViewResizeMode::SizeRootObjectToView);
        view.create();

        if let Some(ref ctx) = self.main_ctx {
            self.intf_window_handler = Some(InterfaceWindowHandler::new(
                &self.intf,
                ctx,
                view.as_window(),
            ));
        }

        if !ui_ready || !root_item_available {
            self.qml_widget = Some(view);
            return false;
        }

        let mut root_item = QQuickItem::new("MainInterfaceRoot");
        root_item.has_focus = true;
        view.set_content(root_item);

        if let Some(cb) = about_to_show_quick_window_callback {
            cb(&mut view.quick_window);
        }

        view.set_visible(true);
        self.qml_widget = Some(view);
        true
    }

    /// Releases all resources used by the compositor
    /// (`CompositorDummy::destroyMainInterface`).
    pub fn destroy_main_interface(&mut self) {
        self.unload_gui();
        self.main_ctx = None;
        self.initialized = false;
    }

    /// Unloads the GUI view and its window handler (`CompositorDummy::unloadGUI`).
    pub fn unload_gui(&mut self) {
        self.intf_window_handler = None;
        self.qml_widget = None;
    }

    /// Dummy compositor does not handle video window integration; always
    /// returns `false` (`CompositorDummy::setupVoutWindow`).
    pub fn setup_vout_window(
        &mut self,
        _wnd: &mut VlcWindow,
        _destroy_cb: Option<VoutDestroyCb>,
    ) -> bool {
        false
    }

    /// Returns the main interface window (`CompositorDummy::interfaceMainWindow`).
    pub fn interface_main_window(&self) -> Option<&QWindow> {
        self.qml_widget.as_ref().map(QQuickView::as_window)
    }

    /// Returns [`CompositorType::DummyCompositor`] (`CompositorDummy::type`).
    pub fn compositor_type(&self) -> CompositorType {
        CompositorType::DummyCompositor
    }

    /// Returns the active focus item of the underlying `QQuickView`
    /// (`CompositorDummy::activeFocusItem`).
    pub fn active_focus_item(&self) -> Option<&QQuickItem> {
        self.qml_widget
            .as_ref()
            .and_then(QQuickView::active_focus_item)
    }

    /// Returns the associated [`QtIntf`] descriptor (`m_intf`).
    pub fn intf(&self) -> &QtIntf {
        &self.intf
    }

    /// Returns the active [`MainCtx`], if bound (`m_mainCtx`).
    pub fn main_ctx(&self) -> Option<&MainCtx> {
        self.main_ctx.as_ref()
    }

    /// Returns the [`InterfaceWindowHandler`], if created (`m_intfWindowHandler`).
    pub fn intf_window_handler(&self) -> Option<&InterfaceWindowHandler> {
        self.intf_window_handler.as_ref()
    }

    /// Returns the [`QQuickView`] widget, if created (`m_qmlWidget`).
    pub fn qml_widget(&self) -> Option<&QQuickView> {
        self.qml_widget.as_ref()
    }

    /// Returns whether [`Self::init`] has been called.
    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Returns whether the GUI view is currently loaded.
    pub fn has_gui(&self) -> bool {
        self.qml_widget.is_some() && self.intf_window_handler.is_some()
    }
}

impl Compositor for CompositorDummy {
    fn init(&mut self) -> bool {
        Self::init(self)
    }

    fn make_main_interface(
        &mut self,
        main_ctx: MainCtx,
        about_to_show_quick_window_callback: Option<AboutToShowQuickWindowCb>,
    ) -> bool {
        Self::make_main_interface(self, main_ctx, about_to_show_quick_window_callback)
    }

    fn destroy_main_interface(&mut self) {
        Self::destroy_main_interface(self);
    }

    fn unload_gui(&mut self) {
        Self::unload_gui(self);
    }

    fn setup_vout_window(
        &mut self,
        wnd: &mut VlcWindow,
        destroy_cb: Option<VoutDestroyCb>,
    ) -> bool {
        Self::setup_vout_window(self, wnd, destroy_cb)
    }

    fn interface_main_window(&self) -> Option<&QWindow> {
        Self::interface_main_window(self)
    }

    fn compositor_type(&self) -> CompositorType {
        Self::compositor_type(self)
    }

    fn active_focus_item(&self) -> Option<&QQuickItem> {
        Self::active_focus_item(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_destroy_cb(_wnd: &mut VlcWindow) {}

    #[test]
    fn init_and_type_match_upstream_dummy_compositor() {
        let mut compositor = CompositorDummy::with_parent(QtIntf::new(42), Some(7));
        assert!(!compositor.is_initialized());
        assert_eq!(compositor.intf().parent_id, Some(7));
        assert_eq!(compositor.compositor_type(), CompositorType::DummyCompositor);
        assert!(compositor.init());
        assert!(compositor.is_initialized());
        assert!(compositor.interface_main_window().is_none());
        assert!(compositor.active_focus_item().is_none());
    }

    #[test]
    fn make_main_interface_invokes_callback_and_shows_window() {
        let mut compositor = CompositorDummy::new(QtIntf::new(10));
        assert!(compositor.init());

        let cb: AboutToShowQuickWindowCb = Box::new(|qw| {
            qw.window.width = 1280;
            qw.window.height = 720;
        });

        let ok = compositor.make_main_interface(MainCtx::new(99), Some(cb));
        assert!(ok);
        assert!(compositor.has_gui());

        let win = compositor
            .interface_main_window()
            .expect("main window must exist");
        assert!(win.created);
        assert!(win.visible);
        assert_eq!(win.width, 1280);
        assert_eq!(win.height, 720);

        let focus = compositor
            .active_focus_item()
            .expect("root focus item must be set");
        assert_eq!(focus.object_name, "MainInterfaceRoot");
        assert!(focus.has_focus);
    }

    #[test]
    fn setup_vout_window_always_declines_and_unload_clears_gui() {
        let mut compositor = CompositorDummy::new(QtIntf::new(3));
        assert!(compositor.make_main_interface(MainCtx::new(5), None));

        let mut wnd = VlcWindow {
            id: 1,
            width: 640,
            height: 480,
            active: false,
        };
        assert!(!compositor.setup_vout_window(&mut wnd, Some(dummy_destroy_cb)));
        assert!(!wnd.active);

        compositor.unload_gui();
        assert!(!compositor.has_gui());
        assert!(compositor.interface_main_window().is_none());
        assert!(compositor.intf_window_handler().is_none());
        assert!(compositor.main_ctx().is_some());

        compositor.destroy_main_interface();
        assert!(compositor.main_ctx().is_none());
        assert!(!compositor.is_initialized());
    }

    #[test]
    fn make_main_interface_fails_cleanly_when_ui_not_ready() {
        let mut compositor = CompositorDummy::new(QtIntf::new(11));
        let mut ctx = MainCtx::new(12);
        ctx.ui_ready = false;

        assert!(!compositor.make_main_interface(ctx, None));
        let win = compositor
            .interface_main_window()
            .expect("QQuickView is created before UI setup check");
        assert!(win.created);
        assert!(!win.visible);
        assert!(compositor.active_focus_item().is_none());
    }
}
