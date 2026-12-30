//! Pure-Rust port of `videolan/vlc` `modules/gui/minimal_macosx/macosx.c`.
//!
//! Upstream source: `modules/gui/minimal_macosx/macosx.c`
//! Copyright (C) 2001-2012 VLC authors and VideoLAN
//! Authors:
//! - Colin Delacroix <colin@zoy.org>
//! - Eugenio Jarosiewicz <ej0@cise.ufl.edu>
//! - Pierre d'Herbemont <pdherbemont # videolan.org>
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later).
//!
//! This module declares the `minimal_macosx` VLC plugin descriptor:
//! - Main `"interface"` module (`score = 50`, subcategory `SUBCAT_INTERFACE_MAIN`,
//!   shortcuts `"minimal_macosx"` and `"miosx"`, callbacks `OpenIntf` / `CloseIntf`).
//! - Independent `"vout window"` submodule (`score = 50`, description
//!   `"Minimal Mac OS X Video Output Provider"`, callback `WindowOpen`), which
//!   can be loaded even when the interface module is not active.

use std::collections::HashMap;

use crate::prelude::*;

/// Subcategory ID for main interface modules (`SUBCAT_INTERFACE_MAIN` in `vlc_plugin.h`).
pub const SUBCAT_INTERFACE_MAIN: u32 = 102;

/// Short name of the main module (`set_shortname("Minimal Macosx")`).
pub const INTF_SHORTNAME: &str = "Minimal Macosx";

/// Module lookup shortcuts (`add_shortcut("minimal_macosx", "miosx")`).
pub const INTF_SHORTCUTS: [&str; 2] = ["minimal_macosx", "miosx"];

/// Human-readable description (`set_description(N_("Minimal Mac OS X interface"))`).
pub const INTF_DESCRIPTION: &str = "Minimal Mac OS X interface";

/// Capability string of the main module (`set_capability("interface", 50)`).
pub const INTF_CAPABILITY: &str = "interface";

/// Capability priority score of the main module (`50`).
pub const INTF_SCORE: i32 = 50;

/// Human-readable description of the video output window submodule.
pub const VOUT_WINDOW_DESCRIPTION: &str = "Minimal Mac OS X Video Output Provider";

/// Capability string of the video output window submodule (`"vout window"`).
pub const VOUT_WINDOW_CAPABILITY: &str = "vout window";

/// Capability priority score of the video output window submodule (`50`).
pub const VOUT_WINDOW_SCORE: i32 = 50;

/// Callback symbol identifier bound in the VLC module descriptor.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ModuleCallback {
    /// `int OpenIntf( vlc_object_t * )`
    OpenIntf,
    /// `void CloseIntf( vlc_object_t * )`
    CloseIntf,
    /// `int WindowOpen( vlc_window_t * )`
    WindowOpen,
}

impl ModuleCallback {
    /// Returns the upstream C symbol name for diagnostics and module inspection.
    pub const fn c_symbol_name(self) -> &'static str {
        match self {
            Self::OpenIntf => "OpenIntf",
            Self::CloseIntf => "CloseIntf",
            Self::WindowOpen => "WindowOpen",
        }
    }
}

/// Submodule entry registered inside `vlc_module_begin() .. vlc_module_end()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SubmoduleDescriptor {
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub open_callback: ModuleCallback,
}

impl SubmoduleDescriptor {
    /// Returns `true` if this submodule provides the requested VLC capability.
    pub fn matches_capability(&self, capability: &str) -> bool {
        self.capability == capability
    }
}

/// Root plugin descriptor corresponding to `vlc_module_begin() .. vlc_module_end()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ModuleDescriptor {
    pub shortname: &'static str,
    pub shortcuts: &'static [&'static str],
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub subcategory: u32,
    pub open_callback: ModuleCallback,
    pub close_callback: ModuleCallback,
    pub submodules: Vec<SubmoduleDescriptor>,
}

impl ModuleDescriptor {
    /// Returns `true` if `name` matches any registered shortcut or the short name.
    pub fn matches_name(&self, name: &str) -> bool {
        self.shortname == name || self.shortcuts.contains(&name)
    }

    /// Returns `true` if the root module provides `capability`.
    pub fn matches_capability(&self, capability: &str) -> bool {
        self.capability == capability
    }

    /// Finds the first submodule providing `capability`, if any.
    pub fn find_submodule_by_capability(&self, capability: &str) -> Option<&SubmoduleDescriptor> {
        self.submodules
            .iter()
            .find(|sub| sub.matches_capability(capability))
    }
}

/// Constructs the static module descriptor defined in `modules/gui/minimal_macosx/macosx.c`.
pub fn minimal_macosx_module_descriptor() -> ModuleDescriptor {
    ModuleDescriptor {
        shortname: INTF_SHORTNAME,
        shortcuts: &INTF_SHORTCUTS,
        description: INTF_DESCRIPTION,
        capability: INTF_CAPABILITY,
        score: INTF_SCORE,
        subcategory: SUBCAT_INTERFACE_MAIN,
        open_callback: ModuleCallback::OpenIntf,
        close_callback: ModuleCallback::CloseIntf,
        submodules: vec![SubmoduleDescriptor {
            description: VOUT_WINDOW_DESCRIPTION,
            capability: VOUT_WINDOW_CAPABILITY,
            score: VOUT_WINDOW_SCORE,
            open_callback: ModuleCallback::WindowOpen,
        }],
    }
}

/// Lifecycle state of the minimal macOS interface (`intf_thread_t` / `vlc_object_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum IntfState {
    #[default]
    Closed,
    Open,
}

/// Safe Rust representation of the interface `vlc_object_t` passed to `OpenIntf` / `CloseIntf`.
#[derive(Debug, Clone, PartialEq)]
pub struct MinimalMacosxObject {
    pub object_name: String,
    pub state: IntfState,
    pub vars: HashMap<String, VlcValue>,
    pub meta: VlcMeta,
    pub open_count: u64,
    pub close_count: u64,
}

impl Default for MinimalMacosxObject {
    fn default() -> Self {
        Self::new("minimal_macosx")
    }
}

impl MinimalMacosxObject {
    /// Creates a closed interface object ready for `open_intf`.
    pub fn new(object_name: impl Into<String>) -> Self {
        Self {
            object_name: object_name.into(),
            state: IntfState::Closed,
            vars: HashMap::new(),
            meta: VlcMeta::new(),
            open_count: 0,
            close_count: 0,
        }
    }

    /// Returns `true` if the interface is currently open.
    pub fn is_open(&self) -> bool {
        self.state == IntfState::Open
    }
}

/// Lifecycle state of a `vlc_window_t` managed by the `vout window` submodule.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowState {
    #[default]
    Closed,
    Open,
}

/// Safe Rust representation of `vlc_window_t` passed to `WindowOpen`.
#[derive(Debug, Clone, PartialEq)]
pub struct MinimalMacosxWindow {
    pub id: u64,
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
    pub state: WindowState,
    pub properties: HashMap<String, VlcValue>,
}

impl MinimalMacosxWindow {
    /// Creates a closed video output window specification.
    pub fn new(id: u64, title: impl Into<String>, width: u32, height: u32) -> Self {
        Self {
            id,
            title: title.into(),
            width,
            height,
            fullscreen: false,
            state: WindowState::Closed,
            properties: HashMap::new(),
        }
    }

    /// Returns `true` if the window is currently open.
    pub fn is_open(&self) -> bool {
        self.state == WindowState::Open
    }

    /// Resizes the window while validating non-zero dimensions.
    pub fn resize(&mut self, width: u32, height: u32) -> VlcResult<()> {
        let coords = checked_window_coords(width, height)?;
        self.width = width;
        self.height = height;
        self.properties.insert("window-size".to_string(), coords);
        Ok(())
    }

    /// Closes the video output window and updates its runtime state.
    pub fn close(&mut self) {
        self.state = WindowState::Closed;
        self.properties
            .insert("window-active".to_string(), VlcValue::Bool(false));
    }
}

fn checked_window_coords(width: u32, height: u32) -> VlcResult<VlcValue> {
    if width == 0 || height == 0 {
        return Err(VlcError::InvalidArg(format!(
            "window dimensions must be non-zero (got {width}x{height})"
        )));
    }
    let x = i32::try_from(width).map_err(|_| {
        VlcError::InvalidArg(format!("window width exceeds i32::MAX: {width}"))
    })?;
    let y = i32::try_from(height).map_err(|_| {
        VlcError::InvalidArg(format!("window height exceeds i32::MAX: {height}"))
    })?;
    Ok(VlcValue::Coords { x, y })
}

/// Rust counterpart of `int OpenIntf( vlc_object_t * )`.
///
/// Activates the minimal macOS interface state on `obj` and records module
/// metadata and active state variables.
pub fn open_intf(obj: &mut MinimalMacosxObject) -> VlcResult<()> {
    if obj.object_name.trim().is_empty() {
        return Err(VlcError::InvalidArg(
            "interface object_name must not be empty".to_string(),
        ));
    }
    if obj.state == IntfState::Open {
        return Err(VlcError::Generic(
            "minimal_macosx interface is already open".to_string(),
        ));
    }

    obj.state = IntfState::Open;
    obj.open_count = obj.open_count.saturating_add(1);
    obj.meta.set("module", INTF_SHORTCUTS[0]);
    obj.meta.set("description", INTF_DESCRIPTION);
    obj.vars
        .insert("intf-active".to_string(), VlcValue::Bool(true));
    obj.vars.insert(
        "intf-shortname".to_string(),
        VlcValue::String(INTF_SHORTNAME.to_string()),
    );
    Ok(())
}

/// Rust counterpart of `void CloseIntf( vlc_object_t * )`.
///
/// Deactivates the minimal macOS interface if open; safe and idempotent when
/// already closed.
pub fn close_intf(obj: &mut MinimalMacosxObject) {
    if obj.state == IntfState::Open {
        obj.state = IntfState::Closed;
        obj.close_count = obj.close_count.saturating_add(1);
    }
    obj.vars
        .insert("intf-active".to_string(), VlcValue::Bool(false));
}

/// Rust counterpart of `int WindowOpen( vlc_window_t * )`.
///
/// Validates and opens a minimal macOS video output provider window. As noted
/// in the upstream descriptor, this submodule can be opened independently of
/// whether `open_intf` has been called.
pub fn window_open(wnd: &mut MinimalMacosxWindow) -> VlcResult<()> {
    if wnd.state == WindowState::Open {
        return Err(VlcError::Generic(format!(
            "vout window {} is already open",
            wnd.id
        )));
    }
    let coords = checked_window_coords(wnd.width, wnd.height)?;

    wnd.state = WindowState::Open;
    wnd.properties
        .insert("window-active".to_string(), VlcValue::Bool(true));
    wnd.properties.insert("window-size".to_string(), coords);
    wnd.properties.insert(
        "vout-window-provider".to_string(),
        VlcValue::String(VOUT_WINDOW_DESCRIPTION.to_string()),
    );
    Ok(())
}

/// High-level plugin host tying the `minimal_macosx` descriptor to active
/// interface and independent `vout window` instances.
#[derive(Debug, Clone)]
pub struct MinimalMacosxPlugin {
    descriptor: ModuleDescriptor,
    intf: MinimalMacosxObject,
    windows: HashMap<u64, MinimalMacosxWindow>,
}

impl Default for MinimalMacosxPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl MinimalMacosxPlugin {
    /// Creates a new `minimal_macosx` plugin instance with closed state.
    pub fn new() -> Self {
        Self {
            descriptor: minimal_macosx_module_descriptor(),
            intf: MinimalMacosxObject::default(),
            windows: HashMap::new(),
        }
    }

    /// Returns the static module descriptor.
    pub fn descriptor(&self) -> &ModuleDescriptor {
        &self.descriptor
    }

    /// Returns the current interface object state.
    pub fn intf(&self) -> &MinimalMacosxObject {
        &self.intf
    }

    /// Opens the main `"interface"` module via [`open_intf`].
    pub fn activate_interface(&mut self) -> VlcResult<()> {
        open_intf(&mut self.intf)
    }

    /// Closes the main `"interface"` module via [`close_intf`].
    pub fn deactivate_interface(&mut self) {
        close_intf(&mut self.intf);
    }

    /// Opens a `"vout window"` submodule instance via [`window_open`],
    /// independent of whether the interface module is active.
    pub fn open_vout_window(
        &mut self,
        id: u64,
        title: impl Into<String>,
        width: u32,
        height: u32,
    ) -> VlcResult<&MinimalMacosxWindow> {
        if self.windows.contains_key(&id) {
            return Err(VlcError::Generic(format!(
                "vout window {id} is already registered"
            )));
        }
        let mut wnd = MinimalMacosxWindow::new(id, title, width, height);
        window_open(&mut wnd)?;
        self.windows.insert(id, wnd);
        self.windows
            .get(&id)
            .ok_or_else(|| VlcError::NotFound(format!("window {id}")))
    }

    /// Closes and removes a registered `"vout window"` instance.
    pub fn close_vout_window(&mut self, id: u64) -> VlcResult<MinimalMacosxWindow> {
        let mut wnd = self
            .windows
            .remove(&id)
            .ok_or_else(|| VlcError::NotFound(format!("vout window {id}")))?;
        wnd.close();
        Ok(wnd)
    }

    /// Returns an immutable reference to a registered window by ID.
    pub fn window(&self, id: u64) -> Option<&MinimalMacosxWindow> {
        self.windows.get(&id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptor_matches_upstream_macosx_c() {
        let desc = minimal_macosx_module_descriptor();
        assert_eq!(desc.shortname, "Minimal Macosx");
        assert_eq!(desc.shortcuts, &["minimal_macosx", "miosx"]);
        assert_eq!(desc.description, "Minimal Mac OS X interface");
        assert_eq!(desc.capability, "interface");
        assert_eq!(desc.score, 50);
        assert_eq!(desc.subcategory, SUBCAT_INTERFACE_MAIN);
        assert_eq!(desc.open_callback.c_symbol_name(), "OpenIntf");
        assert_eq!(desc.close_callback.c_symbol_name(), "CloseIntf");
        assert!(desc.matches_name("minimal_macosx"));
        assert!(desc.matches_name("miosx"));
        assert!(!desc.matches_name("macosx"));

        assert_eq!(desc.submodules.len(), 1);
        let vout = desc
            .find_submodule_by_capability("vout window")
            .expect("vout window submodule must exist");
        assert_eq!(vout.description, "Minimal Mac OS X Video Output Provider");
        assert_eq!(vout.score, 50);
        assert_eq!(vout.open_callback.c_symbol_name(), "WindowOpen");
    }

    #[test]
    fn open_and_close_intf_lifecycle() {
        let mut obj = MinimalMacosxObject::default();
        assert!(!obj.is_open());

        open_intf(&mut obj).expect("first OpenIntf should succeed");
        assert!(obj.is_open());
        assert_eq!(obj.open_count, 1);
        assert_eq!(obj.vars.get("intf-active"), Some(&VlcValue::Bool(true)));
        assert_eq!(obj.meta.get("module"), Some("minimal_macosx"));

        // Re-opening an already open interface must fail cleanly.
        assert!(open_intf(&mut obj).is_err());

        close_intf(&mut obj);
        assert!(!obj.is_open());
        assert_eq!(obj.close_count, 1);
        assert_eq!(obj.vars.get("intf-active"), Some(&VlcValue::Bool(false)));

        // Closing an already closed interface is idempotent.
        close_intf(&mut obj);
        assert_eq!(obj.close_count, 1);
    }

    #[test]
    fn window_open_works_without_active_interface_and_validates_dims() {
        let mut plugin = MinimalMacosxPlugin::new();
        assert!(!plugin.intf().is_open());

        // Zero-dimension window must be rejected.
        let invalid = plugin.open_vout_window(1, "Empty", 0, 720);
        assert!(matches!(invalid, Err(VlcError::InvalidArg(_))));

        // Valid window opens even when the interface module is closed.
        let wnd = plugin
            .open_vout_window(42, "VLC Video", 1280, 720)
            .expect("vout window should open without active interface");
        assert!(wnd.is_open());
        assert_eq!(
            wnd.properties.get("window-size"),
            Some(&VlcValue::Coords { x: 1280, y: 720 })
        );

        let closed = plugin
            .close_vout_window(42)
            .expect("registered window should close");
        assert!(!closed.is_open());
        assert!(plugin.window(42).is_none());
    }
}
