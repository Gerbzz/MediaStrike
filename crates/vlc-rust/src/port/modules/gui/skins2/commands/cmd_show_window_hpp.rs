//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_show_window.hpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/skins2/commands/cmd_show_window.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later licensing)
//!
//! Defines the skins2 window and popup visibility commands:
//! - [`CmdShowWindow`] (`"show window"`)
//! - [`CmdHideWindow`] (`"hide window"`)
//! - [`CmdRaiseAll`] (`"raise all windows"`)
//! - [`CmdShowPopup`] (`"show popup"`)

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Upstream command type string for [`CmdShowWindow`].
pub const CMD_SHOW_WINDOW_TYPE: &str = "show window";
/// Upstream command type string for [`CmdHideWindow`].
pub const CMD_HIDE_WINDOW_TYPE: &str = "hide window";
/// Upstream command type string for [`CmdRaiseAll`].
pub const CMD_RAISE_ALL_TYPE: &str = "raise all windows";
/// Upstream command type string for [`CmdShowPopup`].
pub const CMD_SHOW_POPUP_TYPE: &str = "show popup";

/// Opaque identifier representing a skins2 `intf_thread_t *` interface context.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct SkinIntfId(pub usize);

impl SkinIntfId {
    /// Creates a new interface handle identifier from a raw numeric token.
    pub const fn new(id: usize) -> Self {
        Self(id)
    }

    /// Returns the underlying numeric token.
    pub const fn as_usize(self) -> usize {
        self.0
    }
}

/// Base state for skins2 objects (`SkinObject` from `skin_common.hpp`),
/// storing the optional interface context associated with a command or manager.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SkinObject {
    intf: Option<SkinIntfId>,
}

impl SkinObject {
    /// Constructs a `SkinObject` bound to an optional interface context.
    pub const fn new(intf: Option<SkinIntfId>) -> Self {
        Self { intf }
    }

    /// Returns the associated interface context (`getIntf()`).
    pub const fn get_intf(&self) -> Option<SkinIntfId> {
        self.intf
    }
}

/// Base trait for skins2 commands (`CmdGeneric` from `cmd_generic.hpp`).
pub trait CmdGeneric: Send {
    /// Performs the real job of the command (`virtual void execute() = 0`).
    fn execute(&mut self);

    /// Returns the type name of the command (`virtual std::string getType() const`).
    fn get_type(&self) -> String {
        String::new()
    }

    /// During queue reductions, checks whether this command should be removed
    /// when compared against `other` (`virtual bool checkRemove(CmdGeneric *) const`).
    fn check_remove(&self, _other: &dyn CmdGeneric) -> bool {
        true
    }

    /// Returns the associated interface context (`SkinObject::getIntf()`), if any.
    fn get_intf(&self) -> Option<SkinIntfId> {
        None
    }
}

/// Minimal `TopWindow` contract required by [`WindowManagerOps`].
pub trait TopWindowOps: Send {
    /// Shows the window (`TopWindow::show()`).
    fn show(&mut self);

    /// Hides the window (`TopWindow::hide()`).
    fn hide(&mut self);

    /// Raises the window in the z-order (`TopWindow::raise()`).
    fn raise(&mut self);

    /// Sets window opacity (`0..=255`, `TopWindow::setOpacity(int)`).
    fn set_opacity(&mut self, alpha: u8);

    /// Returns `true` if the window is currently visible.
    fn is_visible(&self) -> bool;

    /// Returns the current window opacity (`0..=255`).
    fn opacity(&self) -> u8;

    /// Returns the number of times the window has been raised.
    fn raise_count(&self) -> u64;
}

/// Raising contract for `WindowManager` (`WindowManager::raiseAll()`).
pub trait WindowManagerRaiseOps: Send {
    /// Raises all registered windows (`WindowManager::raiseAll()`).
    fn raise_all(&mut self);
}

/// Full `WindowManager` contract for showing, hiding, and raising top-level windows.
pub trait WindowManagerOps<W: TopWindowOps + ?Sized>: WindowManagerRaiseOps {
    /// Shows `window` (`WindowManager::show(TopWindow &)`).
    fn show(&mut self, window: &mut W);

    /// Hides `window` (`WindowManager::hide(TopWindow &)`).
    fn hide(&mut self, window: &mut W);
}

/// `OSFactory` contract required by [`CmdShowPopup`].
pub trait OsFactoryOps: Send {
    /// Returns the current cursor coordinates `(x, y)` (`OSFactory::getMousePos(int &, int &)`).
    fn get_mouse_pos(&self) -> (i32, i32);
}

/// `Popup` contract required by [`CmdShowPopup`].
pub trait PopupOps: Send {
    /// Shows the popup menu at screen coordinates `(x_pos, y_pos)` (`Popup::show(int, int)`).
    fn show(&mut self, x_pos: i32, y_pos: i32);

    /// Hides the popup menu (`Popup::hide()`).
    fn hide(&mut self);
}

/// Default pure-Rust model of a skins2 `TopWindow`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SkinTopWindow {
    skin: SkinObject,
    id: usize,
    visible: bool,
    opacity: u8,
    raise_count: u64,
}

impl SkinTopWindow {
    /// Creates a new hidden `SkinTopWindow` with full opacity (`255`).
    pub const fn new(intf: Option<SkinIntfId>, id: usize) -> Self {
        Self {
            skin: SkinObject::new(intf),
            id,
            visible: false,
            opacity: 255,
            raise_count: 0,
        }
    }

    /// Returns the window's numeric identifier.
    pub const fn id(&self) -> usize {
        self.id
    }

    /// Returns the associated interface context.
    pub const fn get_intf(&self) -> Option<SkinIntfId> {
        self.skin.get_intf()
    }
}

impl TopWindowOps for SkinTopWindow {
    fn show(&mut self) {
        self.visible = true;
    }

    fn hide(&mut self) {
        self.visible = false;
    }

    fn raise(&mut self) {
        self.raise_count = self.raise_count.saturating_add(1);
    }

    fn set_opacity(&mut self, alpha: u8) {
        self.opacity = alpha;
    }

    fn is_visible(&self) -> bool {
        self.visible
    }

    fn opacity(&self) -> u8 {
        self.opacity
    }

    fn raise_count(&self) -> u64 {
        self.raise_count
    }
}

/// Default pure-Rust model of `WindowManager` (`modules/gui/skins2/src/window_manager.hpp`).
#[derive(Debug, Default)]
pub struct SkinWindowManager {
    skin: SkinObject,
    windows: Vec<Arc<Mutex<SkinTopWindow>>>,
    opacity_enabled: bool,
    alpha: u8,
    move_alpha: u8,
    opacity_override: u8,
}

impl SkinWindowManager {
    /// Creates a new `SkinWindowManager` with full opacity (`255`) and opacity disabled by default.
    pub fn new(intf: Option<SkinIntfId>) -> Self {
        Self {
            skin: SkinObject::new(intf),
            windows: Vec::new(),
            opacity_enabled: false,
            alpha: 255,
            move_alpha: 255,
            opacity_override: 255,
        }
    }

    /// Returns the associated interface context.
    pub const fn get_intf(&self) -> Option<SkinIntfId> {
        self.skin.get_intf()
    }

    /// Configures user transparency override (`m_opacityEnabled` and `m_opacity`).
    pub fn configure_opacity(&mut self, enabled: bool, opacity_override: u8) {
        self.opacity_enabled = enabled;
        self.opacity_override = opacity_override;
        if opacity_override != 255 {
            self.alpha = opacity_override;
            self.move_alpha = opacity_override;
        }
    }

    /// Sets the static window alpha (`WindowManager::setAlphaValue`), respecting `m_opacity` override.
    pub fn set_alpha_value(&mut self, alpha: u8) {
        self.alpha = if self.opacity_override != 255 {
            self.opacity_override
        } else {
            alpha
        };
    }

    /// Sets the moving window alpha (`WindowManager::setMoveAlphaValue`), respecting `m_opacity` override.
    pub fn set_move_alpha_value(&mut self, move_alpha: u8) {
        self.move_alpha = if self.opacity_override != 255 {
            self.opacity_override
        } else {
            move_alpha
        };
    }

    /// Returns `true` when opacity should be applied (`WindowManager::isOpacityNeeded()`).
    pub const fn is_opacity_needed(&self) -> bool {
        self.opacity_enabled && (self.alpha != 255 || self.move_alpha != 255)
    }

    /// Registers a window for `raiseAll` management if not already present.
    pub fn register_window(&mut self, window: Arc<Mutex<SkinTopWindow>>) {
        if !self.windows.iter().any(|existing| Arc::ptr_eq(existing, &window)) {
            self.windows.push(window);
        }
    }

    /// Unregisters a previously registered window.
    pub fn unregister_window(&mut self, window: &Arc<Mutex<SkinTopWindow>>) {
        self.windows.retain(|existing| !Arc::ptr_eq(existing, window));
    }

    /// Returns the number of registered windows.
    pub fn window_count(&self) -> usize {
        self.windows.len()
    }
}

impl WindowManagerRaiseOps for SkinWindowManager {
    fn raise_all(&mut self) {
        for window in &self.windows {
            if let Ok(mut guard) = window.lock() {
                guard.raise();
            }
        }
    }
}

impl WindowManagerOps<SkinTopWindow> for SkinWindowManager {
    fn show(&mut self, window: &mut SkinTopWindow) {
        if self.is_opacity_needed() {
            window.set_opacity(self.alpha);
        }
        window.show();
    }

    fn hide(&mut self, window: &mut SkinTopWindow) {
        window.hide();
    }
}

/// Default pure-Rust model of `OSFactory` mouse coordinate state.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SkinOsFactory {
    skin: SkinObject,
    mouse_x: i32,
    mouse_y: i32,
}

impl SkinOsFactory {
    /// Creates an `OSFactory` state object with the given initial pointer coordinates.
    pub const fn new(intf: Option<SkinIntfId>, mouse_x: i32, mouse_y: i32) -> Self {
        Self {
            skin: SkinObject::new(intf),
            mouse_x,
            mouse_y,
        }
    }

    /// Returns the associated interface context.
    pub const fn get_intf(&self) -> Option<SkinIntfId> {
        self.skin.get_intf()
    }

    /// Updates the reported pointer position.
    pub fn set_mouse_pos(&mut self, x: i32, y: i32) {
        self.mouse_x = x;
        self.mouse_y = y;
    }
}

impl OsFactoryOps for SkinOsFactory {
    fn get_mouse_pos(&self) -> (i32, i32) {
        (self.mouse_x, self.mouse_y)
    }
}

/// Default pure-Rust model of `Popup` (`modules/gui/skins2/src/popup.hpp`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SkinPopup {
    skin: SkinObject,
    visible: bool,
    last_pos: Option<(i32, i32)>,
    show_count: u64,
}

impl SkinPopup {
    /// Creates a hidden `SkinPopup` bound to an optional interface context.
    pub const fn new(intf: Option<SkinIntfId>) -> Self {
        Self {
            skin: SkinObject::new(intf),
            visible: false,
            last_pos: None,
            show_count: 0,
        }
    }

    /// Returns the associated interface context.
    pub const fn get_intf(&self) -> Option<SkinIntfId> {
        self.skin.get_intf()
    }

    /// Returns `true` if the popup is currently shown.
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Returns the most recent `(x, y)` position passed to [`PopupOps::show`].
    pub const fn last_pos(&self) -> Option<(i32, i32)> {
        self.last_pos
    }

    /// Returns how many times [`PopupOps::show`] has been invoked.
    pub const fn show_count(&self) -> u64 {
        self.show_count
    }
}

impl PopupOps for SkinPopup {
    fn show(&mut self, x_pos: i32, y_pos: i32) {
        self.visible = true;
        self.last_pos = Some((x_pos, y_pos));
        self.show_count = self.show_count.saturating_add(1);
    }

    fn hide(&mut self) {
        self.visible = false;
    }
}

/// Command to show a window (`class CmdShowWindow` from `cmd_show_window.hpp`).
#[derive(Debug, Clone)]
pub struct CmdShowWindow<M = SkinWindowManager, W = SkinTopWindow> {
    skin: SkinObject,
    win_manager: Arc<Mutex<M>>,
    win: Arc<Mutex<W>>,
}

impl<M, W> CmdShowWindow<M, W> {
    /// Constructs a `CmdShowWindow(intf_thread_t *, WindowManager &, TopWindow &)`.
    pub fn new(
        intf: Option<SkinIntfId>,
        win_manager: Arc<Mutex<M>>,
        win: Arc<Mutex<W>>,
    ) -> Self {
        Self {
            skin: SkinObject::new(intf),
            win_manager,
            win,
        }
    }

    /// Returns the shared handle to the window manager.
    pub fn win_manager(&self) -> &Arc<Mutex<M>> {
        &self.win_manager
    }

    /// Returns the shared handle to the target window.
    pub fn window(&self) -> &Arc<Mutex<W>> {
        &self.win
    }
}

impl<M, W> CmdShowWindow<M, W>
where
    M: WindowManagerOps<W>,
    W: TopWindowOps,
{
    /// Executes `m_rWinManager.show(m_rWin)` and reports lock errors cleanly.
    pub fn try_execute(&mut self) -> VlcResult<()> {
        let mut mgr = self
            .win_manager
            .lock()
            .map_err(|_| VlcError::Generic("WindowManager mutex poisoned".to_string()))?;
        let mut win = self
            .win
            .lock()
            .map_err(|_| VlcError::Generic("TopWindow mutex poisoned".to_string()))?;
        mgr.show(&mut *win);
        Ok(())
    }
}

impl<M, W> CmdGeneric for CmdShowWindow<M, W>
where
    M: WindowManagerOps<W> + 'static,
    W: TopWindowOps + 'static,
{
    fn execute(&mut self) {
        let _ = self.try_execute();
    }

    fn get_type(&self) -> String {
        CMD_SHOW_WINDOW_TYPE.to_string()
    }

    fn get_intf(&self) -> Option<SkinIntfId> {
        self.skin.get_intf()
    }
}

/// Command to hide a window (`class CmdHideWindow` from `cmd_show_window.hpp`).
#[derive(Debug, Clone)]
pub struct CmdHideWindow<M = SkinWindowManager, W = SkinTopWindow> {
    skin: SkinObject,
    win_manager: Arc<Mutex<M>>,
    win: Arc<Mutex<W>>,
}

impl<M, W> CmdHideWindow<M, W> {
    /// Constructs a `CmdHideWindow(intf_thread_t *, WindowManager &, TopWindow &)`.
    pub fn new(
        intf: Option<SkinIntfId>,
        win_manager: Arc<Mutex<M>>,
        win: Arc<Mutex<W>>,
    ) -> Self {
        Self {
            skin: SkinObject::new(intf),
            win_manager,
            win,
        }
    }

    /// Returns the shared handle to the window manager.
    pub fn win_manager(&self) -> &Arc<Mutex<M>> {
        &self.win_manager
    }

    /// Returns the shared handle to the target window.
    pub fn window(&self) -> &Arc<Mutex<W>> {
        &self.win
    }
}

impl<M, W> CmdHideWindow<M, W>
where
    M: WindowManagerOps<W>,
    W: TopWindowOps,
{
    /// Executes `m_rWinManager.hide(m_rWin)` and reports lock errors cleanly.
    pub fn try_execute(&mut self) -> VlcResult<()> {
        let mut mgr = self
            .win_manager
            .lock()
            .map_err(|_| VlcError::Generic("WindowManager mutex poisoned".to_string()))?;
        let mut win = self
            .win
            .lock()
            .map_err(|_| VlcError::Generic("TopWindow mutex poisoned".to_string()))?;
        mgr.hide(&mut *win);
        Ok(())
    }
}

impl<M, W> CmdGeneric for CmdHideWindow<M, W>
where
    M: WindowManagerOps<W> + 'static,
    W: TopWindowOps + 'static,
{
    fn execute(&mut self) {
        let _ = self.try_execute();
    }

    fn get_type(&self) -> String {
        CMD_HIDE_WINDOW_TYPE.to_string()
    }

    fn get_intf(&self) -> Option<SkinIntfId> {
        self.skin.get_intf()
    }
}

/// Command to raise all windows (`class CmdRaiseAll` from `cmd_show_window.hpp`).
#[derive(Debug, Clone)]
pub struct CmdRaiseAll<M = SkinWindowManager> {
    skin: SkinObject,
    win_manager: Arc<Mutex<M>>,
}

impl<M> CmdRaiseAll<M> {
    /// Constructs a `CmdRaiseAll(intf_thread_t *, WindowManager &)`.
    pub fn new(intf: Option<SkinIntfId>, win_manager: Arc<Mutex<M>>) -> Self {
        Self {
            skin: SkinObject::new(intf),
            win_manager,
        }
    }

    /// Returns the shared handle to the window manager.
    pub fn win_manager(&self) -> &Arc<Mutex<M>> {
        &self.win_manager
    }
}

impl<M: WindowManagerRaiseOps> CmdRaiseAll<M> {
    /// Executes `m_rWinManager.raiseAll()` and reports lock errors cleanly.
    pub fn try_execute(&mut self) -> VlcResult<()> {
        let mut mgr = self
            .win_manager
            .lock()
            .map_err(|_| VlcError::Generic("WindowManager mutex poisoned".to_string()))?;
        mgr.raise_all();
        Ok(())
    }
}

impl<M: WindowManagerRaiseOps + 'static> CmdGeneric for CmdRaiseAll<M> {
    fn execute(&mut self) {
        let _ = self.try_execute();
    }

    fn get_type(&self) -> String {
        CMD_RAISE_ALL_TYPE.to_string()
    }

    fn get_intf(&self) -> Option<SkinIntfId> {
        self.skin.get_intf()
    }
}

/// Command to show a popup menu (`class CmdShowPopup` from `cmd_show_window.hpp`).
#[derive(Debug, Clone)]
pub struct CmdShowPopup<F = SkinOsFactory, P = SkinPopup> {
    skin: SkinObject,
    os_factory: Option<Arc<Mutex<F>>>,
    popup: Arc<Mutex<P>>,
}

impl<F, P> CmdShowPopup<F, P> {
    /// Constructs a `CmdShowPopup(intf_thread_t *, Popup &)` bound to an `OSFactory` instance.
    pub fn new(
        intf: Option<SkinIntfId>,
        os_factory: Arc<Mutex<F>>,
        popup: Arc<Mutex<P>>,
    ) -> Self {
        Self {
            skin: SkinObject::new(intf),
            os_factory: Some(os_factory),
            popup,
        }
    }

    /// Constructs a `CmdShowPopup` where the `OSFactory` instance may be absent (`None`).
    pub fn with_optional_factory(
        intf: Option<SkinIntfId>,
        os_factory: Option<Arc<Mutex<F>>>,
        popup: Arc<Mutex<P>>,
    ) -> Self {
        Self {
            skin: SkinObject::new(intf),
            os_factory,
            popup,
        }
    }

    /// Returns the optional `OSFactory` handle.
    pub fn os_factory(&self) -> Option<&Arc<Mutex<F>>> {
        self.os_factory.as_ref()
    }

    /// Returns the shared handle to the popup menu.
    pub fn popup(&self) -> &Arc<Mutex<P>> {
        &self.popup
    }
}

impl<F, P> CmdShowPopup<F, P>
where
    F: OsFactoryOps,
    P: PopupOps,
{
    /// Queries mouse coordinates from `OSFactory` and shows the popup at `(x, y)`.
    pub fn try_execute(&mut self) -> VlcResult<()> {
        let factory = self.os_factory.as_ref().ok_or(VlcError::NoObj)?;
        let (x, y) = {
            let guard = factory
                .lock()
                .map_err(|_| VlcError::Generic("OSFactory mutex poisoned".to_string()))?;
            guard.get_mouse_pos()
        };
        let mut popup = self
            .popup
            .lock()
            .map_err(|_| VlcError::Generic("Popup mutex poisoned".to_string()))?;
        popup.show(x, y);
        Ok(())
    }
}

impl<F, P> CmdGeneric for CmdShowPopup<F, P>
where
    F: OsFactoryOps + 'static,
    P: PopupOps + 'static,
{
    fn execute(&mut self) {
        let _ = self.try_execute();
    }

    fn get_type(&self) -> String {
        CMD_SHOW_POPUP_TYPE.to_string()
    }

    fn get_intf(&self) -> Option<SkinIntfId> {
        self.skin.get_intf()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_type_strings_match_upstream() {
        let intf = Some(SkinIntfId::new(7));
        let mgr = Arc::new(Mutex::new(SkinWindowManager::new(intf)));
        let win = Arc::new(Mutex::new(SkinTopWindow::new(intf, 1)));
        let factory = Arc::new(Mutex::new(SkinOsFactory::new(intf, 0, 0)));
        let popup = Arc::new(Mutex::new(SkinPopup::new(intf)));

        let show_cmd = CmdShowWindow::new(intf, Arc::clone(&mgr), Arc::clone(&win));
        let hide_cmd = CmdHideWindow::new(intf, Arc::clone(&mgr), Arc::clone(&win));
        let raise_cmd = CmdRaiseAll::new(intf, Arc::clone(&mgr));
        let popup_cmd = CmdShowPopup::new(intf, factory, popup);

        assert_eq!(show_cmd.get_type(), "show window");
        assert_eq!(hide_cmd.get_type(), "hide window");
        assert_eq!(raise_cmd.get_type(), "raise all windows");
        assert_eq!(popup_cmd.get_type(), "show popup");

        assert_eq!(show_cmd.get_intf(), intf);
        assert_eq!(hide_cmd.get_intf(), intf);
        assert_eq!(raise_cmd.get_intf(), intf);
        assert_eq!(popup_cmd.get_intf(), intf);
    }

    #[test]
    fn show_and_hide_window_toggle_visibility_and_apply_opacity() {
        let intf = Some(SkinIntfId::new(1));
        let mgr = Arc::new(Mutex::new(SkinWindowManager::new(intf)));
        {
            let mut guard = mgr.lock().unwrap();
            guard.configure_opacity(true, 255);
            guard.set_alpha_value(192);
        }
        let win = Arc::new(Mutex::new(SkinTopWindow::new(intf, 10)));

        let mut show_cmd = CmdShowWindow::new(intf, Arc::clone(&mgr), Arc::clone(&win));
        show_cmd.execute();
        {
            let w = win.lock().unwrap();
            assert!(w.is_visible());
            assert_eq!(w.opacity(), 192);
        }

        let mut hide_cmd = CmdHideWindow::new(intf, Arc::clone(&mgr), Arc::clone(&win));
        hide_cmd.execute();
        assert!(!win.lock().unwrap().is_visible());
    }

    #[test]
    fn raise_all_raises_every_registered_window_once() {
        let intf = Some(SkinIntfId::new(2));
        let mgr = Arc::new(Mutex::new(SkinWindowManager::new(intf)));
        let win_a = Arc::new(Mutex::new(SkinTopWindow::new(intf, 1)));
        let win_b = Arc::new(Mutex::new(SkinTopWindow::new(intf, 2)));

        {
            let mut guard = mgr.lock().unwrap();
            guard.register_window(Arc::clone(&win_a));
            guard.register_window(Arc::clone(&win_a)); // duplicate ignored
            guard.register_window(Arc::clone(&win_b));
            assert_eq!(guard.window_count(), 2);
        }

        let mut raise_cmd = CmdRaiseAll::new(intf, Arc::clone(&mgr));
        raise_cmd.execute();
        raise_cmd.execute();

        assert_eq!(win_a.lock().unwrap().raise_count(), 2);
        assert_eq!(win_b.lock().unwrap().raise_count(), 2);
    }

    #[test]
    fn show_popup_uses_mouse_coordinates_and_handles_missing_factory() {
        let intf = Some(SkinIntfId::new(3));
        let factory = Arc::new(Mutex::new(SkinOsFactory::new(intf, 320, 240)));
        let popup = Arc::new(Mutex::new(SkinPopup::new(intf)));

        let mut popup_cmd = CmdShowPopup::new(intf, Arc::clone(&factory), Arc::clone(&popup));
        popup_cmd.try_execute().unwrap();
        {
            let p = popup.lock().unwrap();
            assert!(p.is_visible());
            assert_eq!(p.last_pos(), Some((320, 240)));
            assert_eq!(p.show_count(), 1);
        }

        factory.lock().unwrap().set_mouse_pos(640, 480);
        popup_cmd.execute();
        assert_eq!(popup.lock().unwrap().last_pos(), Some((640, 480)));
        assert_eq!(popup.lock().unwrap().show_count(), 2);

        let mut missing_factory_cmd: CmdShowPopup<SkinOsFactory, SkinPopup> =
            CmdShowPopup::with_optional_factory(intf, None, Arc::clone(&popup));
        assert_eq!(missing_factory_cmd.try_execute(), Err(VlcError::NoObj));
    }
}
