//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/qt/maininterface/compositor_x11_renderclient.hpp`
//! (and its paired lifecycle semantics from `compositor_x11_renderclient.cpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/maininterface/compositor_x11_renderclient.hpp`
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//!   alongside `videolan/vlc` library components (`LGPL-2.1-or-later`).
//!
//! Models `vlc::CompositorX11RenderClient`, which manages an X11 redirected
//! client window, its backing XComposite named-window pixmap (`PixmapPtr`),
//! and its XRender `Picture` (`PicturePtr`) in pure safe Rust.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// XCB window identifier (`xcb_window_t`).
pub type XcbWindow = u32;
/// XCB drawable identifier (`xcb_drawable_t`).
pub type XcbDrawable = u32;
/// XCB pixmap identifier (`xcb_pixmap_t`).
pub type XcbPixmap = u32;
/// XCB Render picture identifier (`xcb_render_picture_t`).
pub type XcbRenderPicture = u32;
/// XCB Render picture format identifier (`xcb_render_pictformat_t`).
pub type XcbRenderPictFormat = u32;
/// XCB visual identifier (`xcb_visualid_t`).
pub type XcbVisualId = u32;
/// XCB atom identifier (`xcb_atom_t`).
pub type XcbAtom = u32;

/// Null X11 resource identifier (`XCB_NONE`).
pub const XCB_NONE: u32 = 0;
/// Null X11 atom (`XCB_ATOM_NONE`).
pub const XCB_ATOM_NONE: XcbAtom = 0;
/// Standard X11 `CARDINAL` property type atom (`XCB_ATOM_CARDINAL`).
pub const XCB_ATOM_CARDINAL: XcbAtom = 6;
/// Replace existing property value (`XCB_PROP_MODE_REPLACE`).
pub const XCB_PROP_MODE_REPLACE: u8 = 0;
/// Manual composite redirection mode (`XCB_COMPOSITE_REDIRECT_MANUAL`).
pub const XCB_COMPOSITE_REDIRECT_MANUAL: u8 = 1;
/// EWMH property requesting the window manager bypass compositing for the client.
pub const NET_WM_BYPASS_COMPOSITOR_NAME: &str = "_NET_WM_BYPASS_COMPOSITOR";

/// Safe pure-Rust representation of `qt_intf_t*` interface context & diagnostics.
#[derive(Debug, Clone, Default)]
pub struct QtIntfHandle {
    pub id: u64,
    pub logs: Vec<String>,
}

impl QtIntfHandle {
    pub fn new(id: u64) -> Self {
        Self { id, logs: Vec::new() }
    }

    pub fn msg_info(&mut self, msg: impl Into<String>) {
        self.logs.push(format!("info: {}", msg.into()));
    }

    pub fn msg_warn(&mut self, msg: impl Into<String>) {
        self.logs.push(format!("warn: {}", msg.into()));
    }
}

/// Owned X11 resource XID wrapper mirroring `PixmapPtr` / `PicturePtr`
/// (`X11Resource` in `compositor_x11_utils.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct X11ResourceId {
    xid: u32,
}

impl X11ResourceId {
    pub const fn new(xid: u32) -> Self {
        Self { xid }
    }

    pub const fn get(&self) -> u32 {
        self.xid
    }

    pub const fn is_valid(&self) -> bool {
        self.xid != XCB_NONE
    }

    pub fn replace(&mut self, new_xid: u32) -> u32 {
        let prev = self.xid;
        self.xid = new_xid;
        prev
    }

    pub fn take(&mut self) -> u32 {
        self.replace(XCB_NONE)
    }
}

/// Alias mirroring upstream `PixmapPtr`.
pub type PixmapPtr = X11ResourceId;
/// Alias mirroring upstream `PicturePtr`.
pub type PicturePtr = X11ResourceId;

/// X11/XComposite/XRender connection operations required by [`CompositorX11RenderClient`].
pub trait X11RenderBackend {
    /// Queries the visual ID of `wid` (`xcb_get_window_attributes`).
    fn get_window_visual(&self, wid: XcbWindow) -> VlcResult<XcbVisualId>;

    /// Resolves the XRender picture format for `visual` (`findVisualFormat`).
    fn find_visual_format(&self, visual: XcbVisualId) -> VlcResult<XcbRenderPictFormat>;

    /// Redirects `wid` to off-screen storage (`xcb_composite_redirect_window_checked`).
    fn composite_redirect_window(&mut self, wid: XcbWindow, update: u8) -> VlcResult<()>;

    /// Interns an X11 atom by name (`getInternAtom`).
    fn intern_atom(&mut self, name: &str) -> XcbAtom;

    /// Replaces a 32-bit `CARDINAL` property on `wid` (`xcb_change_property`).
    fn change_property_u32(
        &mut self,
        mode: u8,
        wid: XcbWindow,
        property: XcbAtom,
        prop_type: XcbAtom,
        value: u32,
    ) -> VlcResult<()>;

    /// Allocates a fresh X11 XID (`xcb_generate_id`).
    fn generate_id(&mut self) -> VlcResult<u32>;

    /// Binds `pixmap` to the off-screen backing store of `wid`
    /// (`xcb_composite_name_window_pixmap_checked`).
    fn composite_name_window_pixmap(&mut self, wid: XcbWindow, pixmap: XcbPixmap) -> VlcResult<()>;

    /// Releases an allocated pixmap (`xcb_free_pixmap`).
    fn free_pixmap(&mut self, pixmap: XcbPixmap);

    /// Creates an XRender `Picture` from `pixmap` and `format`
    /// (`xcb_render_create_picture_checked`).
    fn render_create_picture(
        &mut self,
        picture: XcbRenderPicture,
        pixmap: XcbPixmap,
        format: XcbRenderPictFormat,
    ) -> VlcResult<()>;

    /// Releases an allocated XRender `Picture` (`xcb_render_free_picture`).
    fn render_free_picture(&mut self, picture: XcbRenderPicture);
}

/// Deterministic in-memory X11/XComposite/XRender state model implementing [`X11RenderBackend`].
#[derive(Debug, Clone)]
pub struct InMemoryX11Backend {
    next_xid: u32,
    next_atom: XcbAtom,
    windows: HashMap<XcbWindow, XcbVisualId>,
    visual_formats: HashMap<XcbVisualId, XcbRenderPictFormat>,
    redirected: HashMap<XcbWindow, u8>,
    atoms: HashMap<String, XcbAtom>,
    properties: BTreeMap<(XcbWindow, XcbAtom), (XcbAtom, u32)>,
    pixmaps: HashMap<XcbPixmap, XcbWindow>,
    pictures: HashMap<XcbRenderPicture, (XcbPixmap, XcbRenderPictFormat)>,
    fail_redirect: bool,
    fail_name_pixmap: bool,
    fail_create_picture: bool,
}

impl Default for InMemoryX11Backend {
    fn default() -> Self {
        Self::new()
    }
}

impl InMemoryX11Backend {
    pub fn new() -> Self {
        Self {
            next_xid: 0x0020_0001,
            next_atom: 100,
            windows: HashMap::new(),
            visual_formats: HashMap::new(),
            redirected: HashMap::new(),
            atoms: HashMap::new(),
            properties: BTreeMap::new(),
            pixmaps: HashMap::new(),
            pictures: HashMap::new(),
            fail_redirect: false,
            fail_name_pixmap: false,
            fail_create_picture: false,
        }
    }

    pub fn register_window(&mut self, wid: XcbWindow, visual: XcbVisualId, format: XcbRenderPictFormat) {
        self.windows.insert(wid, visual);
        self.visual_formats.insert(visual, format);
    }

    pub fn set_fail_redirect(&mut self, fail: bool) {
        self.fail_redirect = fail;
    }

    pub fn set_fail_name_pixmap(&mut self, fail: bool) {
        self.fail_name_pixmap = fail;
    }

    pub fn set_fail_create_picture(&mut self, fail: bool) {
        self.fail_create_picture = fail;
    }

    pub fn active_pixmap_count(&self) -> usize {
        self.pixmaps.len()
    }

    pub fn active_picture_count(&self) -> usize {
        self.pictures.len()
    }

    pub fn redirected_mode(&self, wid: XcbWindow) -> Option<u8> {
        self.redirected.get(&wid).copied()
    }

    pub fn window_property(&self, wid: XcbWindow, name: &str) -> Option<(XcbAtom, u32)> {
        let atom = self.atoms.get(name).copied()?;
        self.properties.get(&(wid, atom)).copied()
    }
}

impl X11RenderBackend for InMemoryX11Backend {
    fn get_window_visual(&self, wid: XcbWindow) -> VlcResult<XcbVisualId> {
        self.windows
            .get(&wid)
            .copied()
            .ok_or_else(|| VlcError::NotFound(format!("window 0x{wid:x} not found")))
    }

    fn find_visual_format(&self, visual: XcbVisualId) -> VlcResult<XcbRenderPictFormat> {
        self.visual_formats
            .get(&visual)
            .copied()
            .ok_or_else(|| VlcError::NotFound(format!("visual format for 0x{visual:x} not found")))
    }

    fn composite_redirect_window(&mut self, wid: XcbWindow, update: u8) -> VlcResult<()> {
        if self.fail_redirect {
            return Err(VlcError::Generic(format!(
                "can't redirect window 0x{wid:x}"
            )));
        }
        if !self.windows.contains_key(&wid) {
            return Err(VlcError::NotFound(format!("window 0x{wid:x} not found")));
        }
        self.redirected.insert(wid, update);
        Ok(())
    }

    fn intern_atom(&mut self, name: &str) -> XcbAtom {
        if let Some(&atom) = self.atoms.get(name) {
            return atom;
        }
        let atom = self.next_atom;
        self.next_atom = self.next_atom.saturating_add(1);
        self.atoms.insert(name.to_string(), atom);
        atom
    }

    fn change_property_u32(
        &mut self,
        _mode: u8,
        wid: XcbWindow,
        property: XcbAtom,
        prop_type: XcbAtom,
        value: u32,
    ) -> VlcResult<()> {
        if property == XCB_ATOM_NONE {
            return Err(VlcError::InvalidArg("cannot change XCB_ATOM_NONE".into()));
        }
        self.properties.insert((wid, property), (prop_type, value));
        Ok(())
    }

    fn generate_id(&mut self) -> VlcResult<u32> {
        let id = self.next_xid;
        if id == XCB_NONE {
            return Err(VlcError::Generic("XID space exhausted".into()));
        }
        self.next_xid = self.next_xid.wrapping_add(1);
        if self.next_xid == XCB_NONE {
            self.next_xid = 1;
        }
        Ok(id)
    }

    fn composite_name_window_pixmap(&mut self, wid: XcbWindow, pixmap: XcbPixmap) -> VlcResult<()> {
        if self.fail_name_pixmap {
            return Err(VlcError::Generic("can't create name window pixmap".into()));
        }
        if !self.redirected.contains_key(&wid) {
            return Err(VlcError::Generic(format!(
                "window 0x{wid:x} is not redirected"
            )));
        }
        self.pixmaps.insert(pixmap, wid);
        Ok(())
    }

    fn free_pixmap(&mut self, pixmap: XcbPixmap) {
        if pixmap != XCB_NONE {
            self.pixmaps.remove(&pixmap);
        }
    }

    fn render_create_picture(
        &mut self,
        picture: XcbRenderPicture,
        pixmap: XcbPixmap,
        format: XcbRenderPictFormat,
    ) -> VlcResult<()> {
        if self.fail_create_picture {
            return Err(VlcError::Generic("can't create name window picture".into()));
        }
        if !self.pixmaps.contains_key(&pixmap) {
            return Err(VlcError::NotFound(format!("pixmap 0x{pixmap:x} not found")));
        }
        self.pictures.insert(picture, (pixmap, format));
        Ok(())
    }

    fn render_free_picture(&mut self, picture: XcbRenderPicture) {
        if picture != XCB_NONE {
            self.pictures.remove(&picture);
        }
    }
}

/// Pure-Rust port of `vlc::CompositorX11RenderClient`.
///
/// Redirects an X11 client window for manual compositing, lazily binds a
/// named-window pixmap and XRender picture, and releases both X11 resources
/// on `reset_pixmap` or `Drop`.
pub struct CompositorX11RenderClient {
    intf: QtIntfHandle,
    conn: Arc<Mutex<dyn X11RenderBackend + Send>>,
    wid: XcbWindow,
    pixmap: PixmapPtr,
    picture: PicturePtr,
    format: XcbRenderPictFormat,
}

impl CompositorX11RenderClient {
    /// Constructs a new `CompositorX11RenderClient` for `wid`, resolving its
    /// visual format, enabling `XCB_COMPOSITE_REDIRECT_MANUAL`, and setting
    /// `_NET_WM_BYPASS_COMPOSITOR = 1`.
    pub fn new(
        mut intf: QtIntfHandle,
        conn: Arc<Mutex<dyn X11RenderBackend + Send>>,
        wid: XcbWindow,
    ) -> VlcResult<Self> {
        if wid == XCB_NONE {
            return Err(VlcError::InvalidArg("window XID must not be 0".into()));
        }

        let format = {
            let mut backend = conn.lock().unwrap_or_else(|e| e.into_inner());
            let visual = match backend.get_window_visual(wid) {
                Ok(v) => v,
                Err(err) => {
                    intf.msg_info("can't get window attr");
                    return Err(err);
                }
            };

            let fmt = match backend.find_visual_format(visual) {
                Ok(f) => f,
                Err(err) => {
                    intf.msg_info("can't find visual format");
                    return Err(err);
                }
            };

            if let Err(err) = backend.composite_redirect_window(wid, XCB_COMPOSITE_REDIRECT_MANUAL) {
                intf.msg_warn(format!("can't redirect window 0x{wid:x}: {err}"));
                return Err(err);
            }

            let bypass_atom = backend.intern_atom(NET_WM_BYPASS_COMPOSITOR_NAME);
            if bypass_atom != XCB_ATOM_NONE {
                backend.change_property_u32(
                    XCB_PROP_MODE_REPLACE,
                    wid,
                    bypass_atom,
                    XCB_ATOM_CARDINAL,
                    1,
                )?;
            }

            fmt
        };

        Ok(Self {
            intf,
            conn,
            wid,
            pixmap: PixmapPtr::default(),
            picture: PicturePtr::default(),
            format,
        })
    }

    /// Mirrors `CompositorX11RenderClient::getWindowXid() const`.
    pub fn get_window_xid(&self) -> XcbDrawable {
        self.wid
    }

    /// Returns the resolved XRender picture format for the client window.
    pub fn format(&self) -> XcbRenderPictFormat {
        self.format
    }

    /// Returns the current backing pixmap XID, or `XCB_NONE` if unallocated.
    pub fn pixmap_xid(&self) -> XcbPixmap {
        self.pixmap.get()
    }

    /// Returns the current XRender picture XID, or `XCB_NONE` if unallocated.
    pub fn picture_xid(&self) -> XcbRenderPicture {
        self.picture.get()
    }

    /// Returns a reference to the `QtIntfHandle` diagnostic state.
    pub fn intf(&self) -> &QtIntfHandle {
        &self.intf
    }

    /// Mirrors `CompositorX11RenderClient::createPicture()`.
    pub fn create_picture(&mut self) -> VlcResult<()> {
        let mut backend = self.conn.lock().unwrap_or_else(|e| e.into_inner());

        let new_pixmap = backend.generate_id()?;
        let old_pixmap = self.pixmap.replace(new_pixmap);
        if old_pixmap != XCB_NONE {
            backend.free_pixmap(old_pixmap);
        }

        if let Err(err) = backend.composite_name_window_pixmap(self.wid, self.pixmap.get()) {
            self.intf.msg_warn("can't create name window pixmap");
            let px = self.pixmap.take();
            if px != XCB_NONE {
                backend.free_pixmap(px);
            }
            return Err(err);
        }

        let new_picture = backend.generate_id()?;
        let old_picture = self.picture.replace(new_picture);
        if old_picture != XCB_NONE {
            backend.render_free_picture(old_picture);
        }

        if let Err(err) =
            backend.render_create_picture(self.picture.get(), self.pixmap.get(), self.format)
        {
            self.intf.msg_warn("can't create name window picture");
            let px = self.pixmap.take();
            if px != XCB_NONE {
                backend.free_pixmap(px);
            }
            let pic = self.picture.take();
            if pic != XCB_NONE {
                backend.render_free_picture(pic);
            }
            return Err(err);
        }

        Ok(())
    }

    /// Mirrors `CompositorX11RenderClient::getPicture()`, lazily creating the
    /// named-window pixmap and XRender picture when none is active.
    pub fn get_picture(&mut self) -> VlcResult<XcbRenderPicture> {
        if !self.picture.is_valid() {
            self.create_picture()?;
        }
        Ok(self.picture.get())
    }

    /// Mirrors the `CompositorX11RenderClient::resetPixmap()` Qt slot.
    pub fn reset_pixmap(&mut self) {
        let px = self.pixmap.take();
        let pic = self.picture.take();
        if px == XCB_NONE && pic == XCB_NONE {
            return;
        }
        let mut backend = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        if px != XCB_NONE {
            backend.free_pixmap(px);
        }
        if pic != XCB_NONE {
            backend.render_free_picture(pic);
        }
    }
}

impl Drop for CompositorX11RenderClient {
    fn drop(&mut self) {
        self.reset_pixmap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_backend_with_window(wid: XcbWindow, visual: XcbVisualId, fmt: XcbRenderPictFormat) -> Arc<Mutex<InMemoryX11Backend>> {
        let mut backend = InMemoryX11Backend::new();
        backend.register_window(wid, visual, fmt);
        Arc::new(Mutex::new(backend))
    }

    #[test]
    fn constructor_redirects_window_and_sets_bypass_compositor() {
        let wid = 0x1001;
        let backend = make_backend_with_window(wid, 0x21, 0x33);
        let client = CompositorX11RenderClient::new(QtIntfHandle::new(1), backend.clone(), wid)
            .expect("client construction should succeed");

        assert_eq!(client.get_window_xid(), wid);
        assert_eq!(client.format(), 0x33);
        assert_eq!(client.pixmap_xid(), XCB_NONE);
        assert_eq!(client.picture_xid(), XCB_NONE);

        let guard = backend.lock().unwrap();
        assert_eq!(guard.redirected_mode(wid), Some(XCB_COMPOSITE_REDIRECT_MANUAL));
        assert_eq!(
            guard.window_property(wid, NET_WM_BYPASS_COMPOSITOR_NAME),
            Some((XCB_ATOM_CARDINAL, 1))
        );
    }

    #[test]
    fn get_picture_lazily_creates_caches_resets_and_drops() {
        let wid = 0x2002;
        let backend = make_backend_with_window(wid, 0x22, 0x44);

        {
            let mut client =
                CompositorX11RenderClient::new(QtIntfHandle::new(2), backend.clone(), wid)
                    .expect("client construction should succeed");

            let pic1 = client.get_picture().expect("first get_picture succeeds");
            assert_ne!(pic1, XCB_NONE);
            assert_ne!(client.pixmap_xid(), XCB_NONE);

            // Second call returns cached picture without allocating a new one.
            let pic2 = client.get_picture().expect("cached get_picture succeeds");
            assert_eq!(pic1, pic2);
            {
                let guard = backend.lock().unwrap();
                assert_eq!(guard.active_pixmap_count(), 1);
                assert_eq!(guard.active_picture_count(), 1);
            }

            // reset_pixmap releases both resources.
            client.reset_pixmap();
            assert_eq!(client.pixmap_xid(), XCB_NONE);
            assert_eq!(client.picture_xid(), XCB_NONE);
            {
                let guard = backend.lock().unwrap();
                assert_eq!(guard.active_pixmap_count(), 0);
                assert_eq!(guard.active_picture_count(), 0);
            }

            // Recreate and verify Drop releases them.
            let pic3 = client.get_picture().expect("recreated get_picture succeeds");
            assert_ne!(pic3, XCB_NONE);
            assert_ne!(pic3, pic1);
        }

        let guard = backend.lock().unwrap();
        assert_eq!(guard.active_pixmap_count(), 0);
        assert_eq!(guard.active_picture_count(), 0);
    }

    #[test]
    fn create_picture_cleans_up_on_backend_failure() {
        let wid = 0x3003;
        let backend = make_backend_with_window(wid, 0x23, 0x55);
        let mut client =
            CompositorX11RenderClient::new(QtIntfHandle::new(3), backend.clone(), wid)
                .expect("client construction should succeed");

        backend.lock().unwrap().set_fail_name_pixmap(true);
        assert!(client.create_picture().is_err());
        assert_eq!(client.pixmap_xid(), XCB_NONE);
        assert_eq!(client.picture_xid(), XCB_NONE);
        assert_eq!(backend.lock().unwrap().active_pixmap_count(), 0);

        backend.lock().unwrap().set_fail_name_pixmap(false);
        backend.lock().unwrap().set_fail_create_picture(true);
        assert!(client.get_picture().is_err());
        assert_eq!(client.pixmap_xid(), XCB_NONE);
        assert_eq!(client.picture_xid(), XCB_NONE);
        assert_eq!(backend.lock().unwrap().active_pixmap_count(), 0);
        assert_eq!(backend.lock().unwrap().active_picture_count(), 0);
    }

    #[test]
    fn constructor_rejects_zero_wid_and_missing_window() {
        let backend = Arc::new(Mutex::new(InMemoryX11Backend::new()));
        let err_zero = CompositorX11RenderClient::new(QtIntfHandle::new(4), backend.clone(), XCB_NONE);
        assert!(matches!(err_zero, Err(VlcError::InvalidArg(_))));

        let err_missing = CompositorX11RenderClient::new(QtIntfHandle::new(5), backend, 0x9999);
        assert!(matches!(err_missing, Err(VlcError::NotFound(_))));
    }
}
