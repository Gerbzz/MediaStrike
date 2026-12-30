//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/compositor_x11_utils.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/maininterface/compositor_x11_utils.hpp`
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! Provides RAII resource wrappers (`X11Resource`, `PixmapPtr`, `PicturePtr`,
//! `WindowPtr`) and XCB/XRender/XFixes/EWMH helper utilities for the X11 Qt
//! compositor.

use std::collections::HashMap;
use std::marker::PhantomData;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Null X11 resource identifier (`XCB_NONE`).
pub const XCB_NONE: u32 = 0;

/// Built-in X11 `ATOM` type atom (`XCB_ATOM_ATOM`).
pub const XCB_ATOM_ATOM: XcbAtom = 4;

/// Built-in X11 `WINDOW` type atom (`XCB_ATOM_WINDOW`).
pub const XCB_ATOM_WINDOW: XcbAtom = 33;

/// XFixes / Shape extension bounding region kind (`XCB_SHAPE_SK_BOUNDING`).
pub const XCB_SHAPE_SK_BOUNDING: u8 = 0;

/// XFixes / Shape extension clip region kind (`XCB_SHAPE_SK_CLIP`).
pub const XCB_SHAPE_SK_CLIP: u8 = 1;

/// XFixes / Shape extension input region kind (`XCB_SHAPE_SK_INPUT`).
pub const XCB_SHAPE_SK_INPUT: u8 = 2;

/// Generic X11 resource identifier (`u32`).
pub type XcbId = u32;

/// XCB pixmap identifier (`xcb_pixmap_t`).
pub type XcbPixmap = u32;

/// XCB Render picture identifier (`xcb_render_picture_t`).
pub type XcbRenderPicture = u32;

/// XCB window identifier (`xcb_window_t`).
pub type XcbWindow = u32;

/// XCB visual identifier (`xcb_visualid_t`).
pub type XcbVisualId = u32;

/// XCB Render picture format identifier (`xcb_render_pictformat_t`).
pub type XcbRenderPictFormat = u32;

/// XCB atom identifier (`xcb_atom_t`).
pub type XcbAtom = u32;

/// XCB XFixes region identifier (`xcb_xfixes_region_t`).
pub type XcbXfixesRegion = u32;

/// XCB rectangle (`xcb_rectangle_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct XcbRectangle {
    pub x: i16,
    pub y: i16,
    pub width: u16,
    pub height: u16,
}

/// Extension metadata returned by `xcb_query_extension_reply`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct XcbExtensionInfo {
    pub present: bool,
    pub first_event: u8,
    pub first_error: u8,
}

impl XcbExtensionInfo {
    /// Creates an extension descriptor.
    pub const fn new(present: bool, first_event: u8, first_error: u8) -> Self {
        Self {
            present,
            first_event,
            first_error,
        }
    }
}

/// Visual-to-Render-format mapping (`xcb_render_pictvisual_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct XcbRenderPictVisual {
    pub visual: XcbVisualId,
    pub format: XcbRenderPictFormat,
}

/// Depth entry containing supported Render visuals (`xcb_render_pictdepth_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct XcbRenderPictDepth {
    pub depth: u8,
    pub visuals: Vec<XcbRenderPictVisual>,
}

/// Screen entry containing supported Render depths (`xcb_render_pictscreen_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct XcbRenderPictScreen {
    pub depths: Vec<XcbRenderPictDepth>,
}

/// Recorded input/bounding/clip shape region attached to an X11 window.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct XcbWindowShapeRegion {
    pub shape_kind: u8,
    pub x_offset: i16,
    pub y_offset: i16,
    pub rectangles: Vec<XcbRectangle>,
}

#[derive(Debug, Clone)]
struct XcbConnectionState {
    connected: bool,
    has_error: bool,
    next_xid: XcbId,
    next_atom: XcbAtom,
    extensions: HashMap<String, XcbExtensionInfo>,
    pict_screens: Vec<XcbRenderPictScreen>,
    atoms: HashMap<String, XcbAtom>,
    selection_owners: HashMap<XcbAtom, XcbWindow>,
    atom_list_properties: HashMap<(XcbWindow, XcbAtom), Vec<XcbAtom>>,
    window_properties: HashMap<(XcbWindow, XcbAtom), XcbWindow>,
    regions: HashMap<XcbXfixesRegion, Vec<XcbRectangle>>,
    window_shapes: HashMap<(XcbWindow, u8), XcbWindowShapeRegion>,
    freed_pixmaps: Vec<XcbPixmap>,
    freed_pictures: Vec<XcbRenderPicture>,
    destroyed_windows: Vec<XcbWindow>,
    destroyed_regions: Vec<XcbXfixesRegion>,
}

impl Default for XcbConnectionState {
    fn default() -> Self {
        Self {
            connected: true,
            has_error: false,
            next_xid: 1,
            next_atom: 100,
            extensions: HashMap::new(),
            pict_screens: Vec::new(),
            atoms: HashMap::new(),
            selection_owners: HashMap::new(),
            atom_list_properties: HashMap::new(),
            window_properties: HashMap::new(),
            regions: HashMap::new(),
            window_shapes: HashMap::new(),
            freed_pixmaps: Vec::new(),
            freed_pictures: Vec::new(),
            destroyed_windows: Vec::new(),
            destroyed_regions: Vec::new(),
        }
    }
}

/// Safe pure-Rust handle to an XCB connection (`xcb_connection_t*`).
#[derive(Debug, Clone)]
pub struct XcbConnection {
    state: Arc<Mutex<XcbConnectionState>>,
}

impl Default for XcbConnection {
    fn default() -> Self {
        Self::new()
    }
}

impl XcbConnection {
    /// Creates a connected, error-free XCB connection handle.
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(XcbConnectionState::default())),
        }
    }

    fn lock_state(&self) -> std::sync::MutexGuard<'_, XcbConnectionState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Returns `true` when the connection is open and has no fatal XCB error.
    pub fn is_valid(&self) -> bool {
        let state = self.lock_state();
        state.connected && !state.has_error
    }

    /// Validates connection health, returning `VlcError` when disconnected or faulted.
    pub fn validate(&self) -> VlcResult<()> {
        let state = self.lock_state();
        if !state.connected {
            return Err(VlcError::Io(String::from("XCB connection is closed")));
        }
        if state.has_error {
            return Err(VlcError::Io(String::from("XCB connection is in error state")));
        }
        Ok(())
    }

    /// Marks the connection as disconnected (`xcb_disconnect`).
    pub fn disconnect(&self) {
        self.lock_state().connected = false;
    }

    /// Marks the connection as having an XCB transport error (`xcb_connection_has_error`).
    pub fn set_error(&self, has_error: bool) {
        self.lock_state().has_error = has_error;
    }

    /// Allocates the next non-zero X11 resource identifier (`xcb_generate_id`).
    pub fn generate_id(&self) -> XcbId {
        let mut state = self.lock_state();
        if !state.connected || state.has_error {
            return XCB_NONE;
        }
        let id = state.next_xid.max(1);
        state.next_xid = id.wrapping_add(1).max(1);
        id
    }

    /// Registers an X11 extension reply record.
    pub fn register_extension(&self, name: impl Into<String>, info: XcbExtensionInfo) {
        self.lock_state().extensions.insert(name.into(), info);
    }

    /// Adds a Render picture screen hierarchy for `find_visual_format`.
    pub fn add_pict_screen(&self, screen: XcbRenderPictScreen) {
        self.lock_state().pict_screens.push(screen);
    }

    /// Interns an atom, creating a new atom ID if `name` is not yet registered.
    pub fn intern_or_create_atom(&self, name: impl Into<String>) -> XcbAtom {
        let name = name.into();
        let mut state = self.lock_state();
        if !state.connected || state.has_error {
            return XCB_NONE;
        }
        if let Some(&atom) = state.atoms.get(&name) {
            return atom;
        }
        let atom = state.next_atom.max(1);
        state.next_atom = atom.wrapping_add(1).max(1);
        state.atoms.insert(name, atom);
        atom
    }

    /// Explicitly binds `name` to `atom`.
    pub fn set_atom(&self, name: impl Into<String>, atom: XcbAtom) {
        self.lock_state().atoms.insert(name.into(), atom);
    }

    /// Looks up an already-interned atom (`xcb_intern_atom` with `only_if_exists = true`).
    pub fn lookup_atom(&self, name: &str) -> XcbAtom {
        let state = self.lock_state();
        if !state.connected || state.has_error {
            return XCB_NONE;
        }
        state.atoms.get(name).copied().unwrap_or(XCB_NONE)
    }

    /// Sets the selection owner window (`xcb_set_selection_owner`).
    pub fn set_selection_owner(&self, selection: XcbAtom, owner: XcbWindow) {
        self.lock_state().selection_owners.insert(selection, owner);
    }

    /// Queries the selection owner window (`xcb_get_selection_owner`).
    pub fn get_selection_owner(&self, selection: XcbAtom) -> XcbWindow {
        let state = self.lock_state();
        if !state.connected || state.has_error {
            return XCB_NONE;
        }
        state
            .selection_owners
            .get(&selection)
            .copied()
            .unwrap_or(XCB_NONE)
    }

    /// Sets an `ATOM[]` window property (such as `_NET_SUPPORTED`).
    pub fn set_atom_list_property(
        &self,
        window: XcbWindow,
        property: XcbAtom,
        atoms: Vec<XcbAtom>,
    ) {
        self.lock_state()
            .atom_list_properties
            .insert((window, property), atoms);
    }

    /// Reads an `ATOM[]` window property.
    pub fn get_atom_list_property(&self, window: XcbWindow, property: XcbAtom) -> Vec<XcbAtom> {
        let state = self.lock_state();
        if !state.connected || state.has_error {
            return Vec::new();
        }
        state
            .atom_list_properties
            .get(&(window, property))
            .cloned()
            .unwrap_or_default()
    }

    /// Sets a single-window ID property (such as `_NET_SUPPORTING_WM_CHECK`).
    pub fn set_window_property(&self, window: XcbWindow, property: XcbAtom, value: XcbWindow) {
        self.lock_state()
            .window_properties
            .insert((window, property), value);
    }

    /// Reads a single-window ID property (`getWindowProperty`).
    pub fn get_window_property(&self, window: XcbWindow, property: XcbAtom) -> XcbWindow {
        let state = self.lock_state();
        if !state.connected || state.has_error {
            return XCB_NONE;
        }
        state
            .window_properties
            .get(&(window, property))
            .copied()
            .unwrap_or(XCB_NONE)
    }

    /// Releases a pixmap (`xcb_free_pixmap`).
    pub fn free_pixmap(&self, pixmap: XcbPixmap) {
        if pixmap != XCB_NONE {
            self.lock_state().freed_pixmaps.push(pixmap);
        }
    }

    /// Releases a Render picture (`xcb_render_free_picture`).
    pub fn render_free_picture(&self, picture: XcbRenderPicture) {
        if picture != XCB_NONE {
            self.lock_state().freed_pictures.push(picture);
        }
    }

    /// Destroys an X11 window (`xcb_destroy_window`).
    pub fn destroy_window(&self, window: XcbWindow) {
        if window != XCB_NONE {
            self.lock_state().destroyed_windows.push(window);
        }
    }

    /// Creates an XFixes region (`xcb_xfixes_create_region`).
    pub fn xfixes_create_region(&self, region: XcbXfixesRegion, rectangles: &[XcbRectangle]) {
        if region != XCB_NONE {
            self.lock_state()
                .regions
                .insert(region, rectangles.to_vec());
        }
    }

    /// Applies an XFixes region as a window shape (`xcb_xfixes_set_window_shape_region`).
    pub fn xfixes_set_window_shape_region(
        &self,
        dest: XcbWindow,
        dest_kind: u8,
        x_offset: i16,
        y_offset: i16,
        region: XcbXfixesRegion,
    ) {
        if dest == XCB_NONE {
            return;
        }
        let mut state = self.lock_state();
        let rectangles = state.regions.get(&region).cloned().unwrap_or_default();
        state.window_shapes.insert(
            (dest, dest_kind),
            XcbWindowShapeRegion {
                shape_kind: dest_kind,
                x_offset,
                y_offset,
                rectangles,
            },
        );
    }

    /// Destroys an XFixes region (`xcb_xfixes_destroy_region`).
    pub fn xfixes_destroy_region(&self, region: XcbXfixesRegion) {
        if region != XCB_NONE {
            let mut state = self.lock_state();
            state.regions.remove(&region);
            state.destroyed_regions.push(region);
        }
    }

    /// Returns the shape region recorded for `(window, shape_kind)`, if any.
    pub fn window_shape_region(
        &self,
        window: XcbWindow,
        shape_kind: u8,
    ) -> Option<XcbWindowShapeRegion> {
        self.lock_state()
            .window_shapes
            .get(&(window, shape_kind))
            .cloned()
    }

    /// Returns all pixmap XIDs freed through `xcb_free_pixmap`.
    pub fn freed_pixmaps(&self) -> Vec<XcbPixmap> {
        self.lock_state().freed_pixmaps.clone()
    }

    /// Returns all Render picture XIDs freed through `xcb_render_free_picture`.
    pub fn freed_pictures(&self) -> Vec<XcbRenderPicture> {
        self.lock_state().freed_pictures.clone()
    }

    /// Returns all window XIDs destroyed through `xcb_destroy_window`.
    pub fn destroyed_windows(&self) -> Vec<XcbWindow> {
        self.lock_state().destroyed_windows.clone()
    }

    /// Returns all XFixes region XIDs destroyed through `xcb_xfixes_destroy_region`.
    pub fn destroyed_regions(&self) -> Vec<XcbXfixesRegion> {
        self.lock_state().destroyed_regions.clone()
    }
}

/// Trait abstracting the XCB release function template parameter of `vlc::X11Resource`.
pub trait X11Release {
    /// Releases `xid` on `conn`.
    fn release(conn: &XcbConnection, xid: XcbId);
}

/// Releaser calling `xcb_free_pixmap`.
#[derive(Debug)]
pub struct FreePixmap;

impl X11Release for FreePixmap {
    fn release(conn: &XcbConnection, xid: XcbId) {
        conn.free_pixmap(xid);
    }
}

/// Releaser calling `xcb_render_free_picture`.
#[derive(Debug)]
pub struct RenderFreePicture;

impl X11Release for RenderFreePicture {
    fn release(conn: &XcbConnection, xid: XcbId) {
        conn.render_free_picture(xid);
    }
}

/// Releaser calling `xcb_destroy_window`.
#[derive(Debug)]
pub struct DestroyWindow;

impl X11Release for DestroyWindow {
    fn release(conn: &XcbConnection, xid: XcbId) {
        conn.destroy_window(xid);
    }
}

/// Non-copyable RAII wrapper for an XCB XID resource (`vlc::X11Resource`).
///
/// Mirrors the C++ template semantics:
/// - No default constructor (requires an explicit connection handle).
/// - Move-only (neither `Copy` nor `Clone`).
/// - Automatically invokes `R::release` on drop, `reset`, or reassignment when
///   `conn` is present and `xid != 0`.
#[derive(Debug)]
pub struct X11Resource<R: X11Release> {
    conn: Option<XcbConnection>,
    xid: XcbId,
    _release: PhantomData<R>,
}

impl<R: X11Release> X11Resource<R> {
    /// Constructs a resource wrapper (`X11Resource(xcb_connection_t* conn, T _xid = 0)`).
    pub fn new(conn: Option<XcbConnection>, xid: XcbId) -> Self {
        Self {
            conn,
            xid,
            _release: PhantomData,
        }
    }

    /// Constructs a resource wrapper bound to `conn` with `xid = 0`.
    pub fn from_conn(conn: XcbConnection) -> Self {
        Self::new(Some(conn), XCB_NONE)
    }

    /// Generates and adopts a fresh XID from `conn` (`X11Resource::generateId()`).
    pub fn generate_id(&mut self) {
        let new_id = self
            .conn
            .as_ref()
            .map(XcbConnection::generate_id)
            .unwrap_or(XCB_NONE);
        self.reset(new_id);
    }

    /// Replaces the owned XID, releasing the previous one if non-zero (`X11Resource::reset(T)`).
    pub fn reset(&mut self, newval: XcbId) {
        if self.xid != XCB_NONE {
            if let Some(ref conn) = self.conn {
                R::release(conn, self.xid);
            }
        }
        self.xid = newval;
    }

    /// Resets the owned XID to `0` (`X11Resource::reset()`).
    pub fn clear(&mut self) {
        self.reset(XCB_NONE);
    }

    /// Assigns a new XID value, releasing any previous one (`operator=(T value)`).
    pub fn assign(&mut self, value: XcbId) {
        self.reset(value);
    }

    /// Move-assigns ownership from `other` into `self` (`operator=(X11Resource&& other)`).
    pub fn take_from(&mut self, other: &mut Self) {
        if std::ptr::eq(self, other) {
            return;
        }
        let moved_xid = other.xid;
        other.xid = XCB_NONE;
        self.reset(moved_xid);
    }

    /// Detaches and returns the raw XID without releasing it on `Drop`.
    pub fn release_ownership(&mut self) -> XcbId {
        let id = self.xid;
        self.xid = XCB_NONE;
        id
    }

    /// Returns `true` when the wrapped XID is non-zero (`operator bool()`).
    pub const fn is_valid(&self) -> bool {
        self.xid != XCB_NONE
    }

    /// Returns the raw XID (`X11Resource::get()`).
    pub const fn get(&self) -> XcbId {
        self.xid
    }

    /// Returns the associated connection handle, if any.
    pub fn connection(&self) -> Option<&XcbConnection> {
        self.conn.as_ref()
    }
}

impl<R: X11Release> Drop for X11Resource<R> {
    fn drop(&mut self) {
        if self.conn.is_none() {
            return;
        }
        if self.xid != XCB_NONE {
            if let Some(ref conn) = self.conn {
                R::release(conn, self.xid);
            }
            self.xid = XCB_NONE;
        }
    }
}

/// RAII wrapper for `xcb_pixmap_t` (`vlc::PixmapPtr`).
pub type PixmapPtr = X11Resource<FreePixmap>;

/// RAII wrapper for `xcb_render_picture_t` (`vlc::PicturePtr`).
pub type PicturePtr = X11Resource<RenderFreePicture>;

/// RAII wrapper for `xcb_window_t` (`vlc::WindowPtr`).
pub type WindowPtr = X11Resource<DestroyWindow>;

/// Queries whether an X11 extension named `name` is present (`vlc::queryExtension`).
///
/// When present and the respective output references are provided, writes
/// `first_event` and `first_error`.
pub fn query_extension(
    conn: &XcbConnection,
    name: &str,
    first_event_out: Option<&mut u8>,
    first_error_out: Option<&mut u8>,
) -> bool {
    let state = conn.lock_state();
    if !state.connected || state.has_error {
        return false;
    }
    let Some(ext) = state.extensions.get(name) else {
        return false;
    };
    if !ext.present {
        return false;
    }
    if let Some(out) = first_event_out {
        *out = ext.first_event;
    }
    if let Some(out) = first_error_out {
        *out = ext.first_error;
    }
    true
}

/// Finds the XRender `pictformat` and bit `depth` matching `visual` (`vlc::findVisualFormat`).
pub fn find_visual_format(
    conn: &XcbConnection,
    visual: XcbVisualId,
    fmt_out: Option<&mut XcbRenderPictFormat>,
    depth_out: Option<&mut u8>,
) -> bool {
    let state = conn.lock_state();
    if !state.connected || state.has_error {
        return false;
    }
    for screen in &state.pict_screens {
        for depth in &screen.depths {
            for pict_visual in &depth.visuals {
                if pict_visual.visual == visual {
                    if let Some(out) = fmt_out {
                        *out = pict_visual.format;
                    }
                    if let Some(out) = depth_out {
                        *out = depth.depth;
                    }
                    return true;
                }
            }
        }
    }
    false
}

/// Looks up an already-interned X11 atom (`vlc::getInternAtom`).
///
/// Uses `only_if_exists = true` semantics and returns `0` (`XCB_NONE`) when the
/// atom does not exist or the connection is invalid.
pub fn get_intern_atom(conn: &XcbConnection, atom_name: &str) -> XcbAtom {
    conn.lookup_atom(atom_name)
}

/// Makes `window` transparent to mouse input events using an empty XFixes input
/// region (`vlc::setTransparentForMouseEvent`).
pub fn set_transparent_for_mouse_event(conn: &XcbConnection, window: XcbWindow) {
    if !conn.is_valid() || window == XCB_NONE {
        return;
    }
    let region = conn.generate_id();
    if region == XCB_NONE {
        return;
    }
    conn.xfixes_create_region(region, &[]);
    conn.xfixes_set_window_shape_region(window, XCB_SHAPE_SK_INPUT, 0, 0, region);
    conn.xfixes_destroy_region(region);
}

/// Checks whether a compositing manager owns `_NET_WM_CM_S<screen>` (`vlc::wmScreenHasCompositor`).
pub fn wm_screen_has_compositor(conn: &XcbConnection, screen: i32) -> bool {
    let prop_name = format!("_NET_WM_CM_S{screen}");
    let atom = get_intern_atom(conn, &prop_name);
    if atom == XCB_NONE {
        return false;
    }
    conn.get_selection_owner(atom) != XCB_NONE
}

fn support_wm_check(conn: &XcbConnection, root_window: XcbWindow) -> bool {
    if root_window == XCB_NONE {
        return false;
    }
    let atom = get_intern_atom(conn, "_NET_SUPPORTING_WM_CHECK");
    if atom == XCB_NONE {
        return false;
    }
    let wm_window = conn.get_window_property(root_window, atom);
    if wm_window == XCB_NONE {
        return false;
    }
    let wm_window_prop = conn.get_window_property(wm_window, atom);
    wm_window == wm_window_prop
}

fn get_net_supported_list(conn: &XcbConnection, root_window: XcbWindow) -> Vec<XcbAtom> {
    let net_supported_atom = get_intern_atom(conn, "_NET_SUPPORTED");
    if net_supported_atom == XCB_NONE {
        return Vec::new();
    }
    conn.get_atom_list_property(root_window, net_supported_atom)
}

/// Checks whether the EWMH window manager on `root_window` supports `atom` (`vlc::wmNetSupport`).
pub fn wm_net_support(conn: &XcbConnection, root_window: XcbWindow, atom: XcbAtom) -> bool {
    if !support_wm_check(conn, root_window) {
        return false;
    }
    let net_supported = get_net_supported_list(conn, root_window);
    net_supported.contains(&atom)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn x11_resource_raii_lifecycle() {
        let conn = XcbConnection::new();
        assert!(conn.validate().is_ok());

        {
            let mut pixmap = PixmapPtr::from_conn(conn.clone());
            assert!(!pixmap.is_valid());
            pixmap.generate_id();
            let first_id = pixmap.get();
            assert_ne!(first_id, XCB_NONE);
            assert!(pixmap.is_valid());

            pixmap.assign(42);
            assert_eq!(pixmap.get(), 42);
            assert_eq!(conn.freed_pixmaps(), vec![first_id]);

            let mut moved_target = PixmapPtr::from_conn(conn.clone());
            moved_target.take_from(&mut pixmap);
            assert!(!pixmap.is_valid());
            assert_eq!(moved_target.get(), 42);
        }
        assert_eq!(conn.freed_pixmaps().len(), 2);
        assert_eq!(conn.freed_pixmaps()[1], 42);

        {
            let mut pic = PicturePtr::new(Some(conn.clone()), 77);
            let mut win = WindowPtr::new(Some(conn.clone()), 88);
            assert_eq!(win.release_ownership(), 88);
            pic.clear();
            assert!(!pic.is_valid());
        }
        assert_eq!(conn.freed_pictures(), vec![77]);
        assert!(conn.destroyed_windows().is_empty());

        let null_conn_win = WindowPtr::new(None, 99);
        drop(null_conn_win);
        assert!(conn.destroyed_windows().is_empty());
    }

    #[test]
    fn query_extension_and_find_visual_format() {
        let conn = XcbConnection::new();
        conn.register_extension("DAMAGE", XcbExtensionInfo::new(true, 91, 147));
        conn.register_extension("DISABLED", XcbExtensionInfo::new(false, 10, 20));

        let mut first_event = 0u8;
        let mut first_error = 0u8;
        assert!(query_extension(
            &conn,
            "DAMAGE",
            Some(&mut first_event),
            Some(&mut first_error)
        ));
        assert_eq!(first_event, 91);
        assert_eq!(first_error, 147);
        assert!(!query_extension(&conn, "DISABLED", None, None));
        assert!(!query_extension(&conn, "MISSING", None, None));

        conn.add_pict_screen(XcbRenderPictScreen {
            depths: vec![
                XcbRenderPictDepth {
                    depth: 24,
                    visuals: vec![XcbRenderPictVisual {
                        visual: 0x21,
                        format: 0x101,
                    }],
                },
                XcbRenderPictDepth {
                    depth: 32,
                    visuals: vec![XcbRenderPictVisual {
                        visual: 0x42,
                        format: 0x202,
                    }],
                },
            ],
        });

        let mut fmt = 0u32;
        let mut depth = 0u8;
        assert!(find_visual_format(
            &conn,
            0x42,
            Some(&mut fmt),
            Some(&mut depth)
        ));
        assert_eq!(fmt, 0x202);
        assert_eq!(depth, 32);
        assert!(!find_visual_format(&conn, 0x999, None, None));
    }

    #[test]
    fn intern_atom_and_transparent_mouse_region() {
        let conn = XcbConnection::new();
        assert_eq!(get_intern_atom(&conn, "_NET_SUPPORTED"), XCB_NONE);

        let atom = conn.intern_or_create_atom("_NET_SUPPORTED");
        assert_ne!(atom, XCB_NONE);
        assert_eq!(get_intern_atom(&conn, "_NET_SUPPORTED"), atom);

        let win: XcbWindow = 0x0040_0001;
        set_transparent_for_mouse_event(&conn, win);

        let shape = conn
            .window_shape_region(win, XCB_SHAPE_SK_INPUT)
            .expect("input shape region should be applied");
        assert_eq!(shape.shape_kind, XCB_SHAPE_SK_INPUT);
        assert_eq!(shape.x_offset, 0);
        assert_eq!(shape.y_offset, 0);
        assert!(shape.rectangles.is_empty());
        assert_eq!(conn.destroyed_regions().len(), 1);
    }

    #[test]
    fn wm_compositor_and_ewmh_net_support() {
        let conn = XcbConnection::new();
        assert!(!wm_screen_has_compositor(&conn, 0));

        let cm_atom = conn.intern_or_create_atom("_NET_WM_CM_S0");
        conn.set_selection_owner(cm_atom, 0x0010_0005);
        assert!(wm_screen_has_compositor(&conn, 0));
        assert!(!wm_screen_has_compositor(&conn, 1));

        let root: XcbWindow = 0x0000_0100;
        let wm_win: XcbWindow = 0x0000_0200;
        let wm_check_atom = conn.intern_or_create_atom("_NET_SUPPORTING_WM_CHECK");
        let net_supported_atom = conn.intern_or_create_atom("_NET_SUPPORTED");
        let target_atom = conn.intern_or_create_atom("_NET_WM_STATE_ABOVE");
        let other_atom = conn.intern_or_create_atom("_NET_WM_STATE_FULLSCREEN");

        conn.set_atom_list_property(root, net_supported_atom, vec![target_atom]);

        // Missing WM check property -> false.
        assert!(!wm_net_support(&conn, root, target_atom));

        // Mismatched WM check property -> false.
        conn.set_window_property(root, wm_check_atom, wm_win);
        conn.set_window_property(wm_win, wm_check_atom, wm_win + 1);
        assert!(!wm_net_support(&conn, root, target_atom));

        // Matching circular WM check property -> true for supported atoms only.
        conn.set_window_property(wm_win, wm_check_atom, wm_win);
        assert!(wm_net_support(&conn, root, target_atom));
        assert!(!wm_net_support(&conn, root, other_atom));
        assert!(!wm_net_support(&conn, XCB_NONE, target_atom));
    }
}
