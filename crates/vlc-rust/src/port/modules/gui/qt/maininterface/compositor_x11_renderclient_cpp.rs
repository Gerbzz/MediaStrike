//! Pure-Rust port of `modules/gui/qt/maininterface/compositor_x11_renderclient.cpp`.
//!
//! Upstream provenance: `videolan/vlc` (`modules/gui/qt/maininterface/compositor_x11_renderclient.cpp`
//! and `compositor_x11_renderclient.hpp`), Copyright (C) 2021 VLC authors and VideoLAN,
//! licensed under GPL-2.0-or-later / LGPL-2.1-or-later.
//!
//! Provides [`CompositorX11RenderClient`], which redirects an X11 child/client window for
//! manual compositing via the XComposite extension, sets `_NET_WM_BYPASS_COMPOSITOR`,
//! and manages the lifetime of the backing XCB pixmap and XRender picture.

use std::fmt;

use crate::prelude::*;

/// X11 window property atom name disabling desktop compositor redirection for the window.
pub const NET_WM_BYPASS_COMPOSITOR_NAME: &str = "_NET_WM_BYPASS_COMPOSITOR";

/// Value written to `_NET_WM_BYPASS_COMPOSITOR` (`1` = bypass compositor).
pub const NET_WM_BYPASS_COMPOSITOR_ENABLE: u32 = 1;

/// Null XCB atom sentinel (`XCB_ATOM_NONE`).
pub const XCB_ATOM_NONE: XcbAtom = 0;

/// Built-in XCB `CARDINAL` property type atom (`XCB_ATOM_CARDINAL`).
pub const XCB_ATOM_CARDINAL: XcbAtom = 6;

/// XCB property replacement mode (`XCB_PROP_MODE_REPLACE`).
pub const XCB_PROP_MODE_REPLACE: u8 = 0;

/// XComposite manual redirection mode (`XCB_COMPOSITE_REDIRECT_MANUAL`).
pub const XCB_COMPOSITE_REDIRECT_MANUAL: u8 = 1;

/// XCB window identifier (`xcb_window_t`).
pub type XcbWindow = u32;

/// XCB drawable identifier (`xcb_drawable_t`).
pub type XcbDrawable = u32;

/// XCB pixmap identifier (`xcb_pixmap_t`).
pub type XcbPixmap = u32;

/// XCB visual identifier (`xcb_visualid_t`).
pub type XcbVisualId = u32;

/// XCB atom identifier (`xcb_atom_t`).
pub type XcbAtom = u32;

/// XRender picture identifier (`xcb_render_picture_t`).
pub type XcbRenderPicture = u32;

/// XRender picture format identifier (`xcb_render_pictformat_t`).
pub type XcbRenderPictFormat = u32;

/// Mirrors `xcb_generic_error_t` fields logged by `CompositorX11RenderClient`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XcbError {
    pub major_code: u8,
    pub minor_code: u16,
    pub error_code: u8,
    pub message: String,
}

impl XcbError {
    pub fn new(
        major_code: u8,
        minor_code: u16,
        error_code: u8,
        message: impl Into<String>,
    ) -> Self {
        Self {
            major_code,
            minor_code,
            error_code,
            message: message.into(),
        }
    }
}

impl fmt::Display for XcbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.message.is_empty() {
            write!(f, "{}.{} : {}", self.major_code, self.minor_code, self.error_code)
        } else {
            write!(
                f,
                "{}.{} : {} ({})",
                self.major_code, self.minor_code, self.error_code, self.message
            )
        }
    }
}

impl std::error::Error for XcbError {}

impl From<XcbError> for VlcError {
    fn from(err: XcbError) -> Self {
        VlcError::Generic(err.to_string())
    }
}

/// Subset of `xcb_get_window_attributes_reply_t` needed by `CompositorX11RenderClient`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct XcbWindowAttributes {
    pub visual: XcbVisualId,
}

/// Diagnostic log level corresponding to VLC `msg_Info` and `msg_Warn`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Info,
    Warn,
}

/// Recorded VLC diagnostic message emitted during client initialization or picture creation.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RenderClientLog {
    pub level: LogLevel,
    pub message: String,
}

/// Abstraction over an XCB connection and `compositor_x11_utils` helpers.
pub trait X11RenderBackend {
    /// Equivalent to `xcb_get_window_attributes` + `xcb_get_window_attributes_reply`.
    fn get_window_attributes(&mut self, wid: XcbWindow) -> Result<XcbWindowAttributes, XcbError>;

    /// Equivalent to `vlc::findVisualFormat(conn, visual, &format, nullptr)`.
    fn find_visual_format(&mut self, visual: XcbVisualId) -> Option<(XcbRenderPictFormat, u8)>;

    /// Equivalent to `xcb_composite_redirect_window_checked(conn, wid, XCB_COMPOSITE_REDIRECT_MANUAL)`.
    fn composite_redirect_window_manual(&mut self, wid: XcbWindow) -> Result<(), XcbError>;

    /// Equivalent to `vlc::getInternAtom(conn, atomName)`.
    fn get_intern_atom(&mut self, name: &str) -> XcbAtom;

    /// Equivalent to `xcb_change_property(conn, mode, wid, property, type, format, len, data)`.
    fn change_property_u32(
        &mut self,
        mode: u8,
        wid: XcbWindow,
        property: XcbAtom,
        prop_type: XcbAtom,
        format: u8,
        data: &[u32],
    );

    /// Equivalent to `xcb_generate_id(conn)`.
    fn generate_id(&mut self) -> u32;

    /// Equivalent to `xcb_composite_name_window_pixmap_checked(conn, wid, pixmap)`.
    fn composite_name_window_pixmap(
        &mut self,
        wid: XcbWindow,
        pixmap: XcbPixmap,
    ) -> Result<(), XcbError>;

    /// Equivalent to `xcb_render_create_picture_checked(conn, picture, drawable, format, 0, nullptr)`.
    fn render_create_picture(
        &mut self,
        picture: XcbRenderPicture,
        drawable: XcbDrawable,
        format: XcbRenderPictFormat,
    ) -> Result<(), XcbError>;

    /// Equivalent to `xcb_free_pixmap(conn, pixmap)`.
    fn free_pixmap(&mut self, pixmap: XcbPixmap);

    /// Equivalent to `xcb_render_free_picture(conn, picture)`.
    fn render_free_picture(&mut self, picture: XcbRenderPicture);
}

impl<T: X11RenderBackend + ?Sized> X11RenderBackend for &mut T {
    fn get_window_attributes(&mut self, wid: XcbWindow) -> Result<XcbWindowAttributes, XcbError> {
        (**self).get_window_attributes(wid)
    }

    fn find_visual_format(&mut self, visual: XcbVisualId) -> Option<(XcbRenderPictFormat, u8)> {
        (**self).find_visual_format(visual)
    }

    fn composite_redirect_window_manual(&mut self, wid: XcbWindow) -> Result<(), XcbError> {
        (**self).composite_redirect_window_manual(wid)
    }

    fn get_intern_atom(&mut self, name: &str) -> XcbAtom {
        (**self).get_intern_atom(name)
    }

    fn change_property_u32(
        &mut self,
        mode: u8,
        wid: XcbWindow,
        property: XcbAtom,
        prop_type: XcbAtom,
        format: u8,
        data: &[u32],
    ) {
        (**self).change_property_u32(mode, wid, property, prop_type, format, data);
    }

    fn generate_id(&mut self) -> u32 {
        (**self).generate_id()
    }

    fn composite_name_window_pixmap(
        &mut self,
        wid: XcbWindow,
        pixmap: XcbPixmap,
    ) -> Result<(), XcbError> {
        (**self).composite_name_window_pixmap(wid, pixmap)
    }

    fn render_create_picture(
        &mut self,
        picture: XcbRenderPicture,
        drawable: XcbDrawable,
        format: XcbRenderPictFormat,
    ) -> Result<(), XcbError> {
        (**self).render_create_picture(picture, drawable, format)
    }

    fn free_pixmap(&mut self, pixmap: XcbPixmap) {
        (**self).free_pixmap(pixmap);
    }

    fn render_free_picture(&mut self, picture: XcbRenderPicture) {
        (**self).render_free_picture(picture);
    }
}

/// Manages manual XComposite redirection and XRender picture backing for an X11 window.
///
/// Mirrors `vlc::CompositorX11RenderClient` in
/// `modules/gui/qt/maininterface/compositor_x11_renderclient.cpp`.
pub struct CompositorX11RenderClient<B: X11RenderBackend> {
    backend: B,
    wid: XcbWindow,
    pixmap: XcbPixmap,
    picture: XcbRenderPicture,
    format: XcbRenderPictFormat,
    initialized: bool,
    last_error: Option<VlcError>,
    logs: Vec<RenderClientLog>,
}

impl<B: X11RenderBackend> CompositorX11RenderClient<B> {
    /// Constructs a render client for `wid`, resolving its visual format, enabling
    /// manual composite redirection, and setting `_NET_WM_BYPASS_COMPOSITOR = 1` if available.
    ///
    /// Matches upstream constructor behavior: initialization failures log a VLC diagnostic
    /// and return early without panicking.
    pub fn new(backend: B, wid: XcbWindow) -> Self {
        let mut client = Self {
            backend,
            wid,
            pixmap: 0,
            picture: 0,
            format: 0,
            initialized: false,
            last_error: None,
            logs: Vec::new(),
        };
        client.initialize();
        client
    }

    fn initialize(&mut self) {
        let attr_reply = match self.backend.get_window_attributes(self.wid) {
            Ok(attr) => attr,
            Err(err) => {
                self.push_log(LogLevel::Info, "can't get window attr");
                self.last_error = Some(err.into());
                return;
            }
        };

        let visual = attr_reply.visual;
        let Some((format, _depth)) = self.backend.find_visual_format(visual) else {
            self.push_log(LogLevel::Info, "can't find visual format");
            self.last_error = Some(VlcError::NotFound(format!(
                "visual format for visual 0x{visual:x}"
            )));
            return;
        };
        self.format = format;

        if let Err(err) = self.backend.composite_redirect_window_manual(self.wid) {
            let msg = format!(
                " can't redirect window {}.{} : {}",
                err.major_code, err.minor_code, err.error_code
            );
            self.push_log(LogLevel::Warn, msg);
            self.last_error = Some(err.into());
            return;
        }

        let bypass_atom = self.backend.get_intern_atom(NET_WM_BYPASS_COMPOSITOR_NAME);
        if bypass_atom != XCB_ATOM_NONE {
            let val = [NET_WM_BYPASS_COMPOSITOR_ENABLE];
            self.backend.change_property_u32(
                XCB_PROP_MODE_REPLACE,
                self.wid,
                bypass_atom,
                XCB_ATOM_CARDINAL,
                32,
                &val,
            );
        }

        self.initialized = true;
    }

    fn push_log(&mut self, level: LogLevel, message: impl Into<String>) {
        self.logs.push(RenderClientLog {
            level,
            message: message.into(),
        });
    }

    fn reset_pixmap_id(&mut self, new_val: XcbPixmap) {
        if self.pixmap != 0 {
            self.backend.free_pixmap(self.pixmap);
        }
        self.pixmap = new_val;
    }

    fn reset_picture_id(&mut self, new_val: XcbRenderPicture) {
        if self.picture != 0 {
            self.backend.render_free_picture(self.picture);
        }
        self.picture = new_val;
    }

    /// Returns the managed X11 window drawable XID (`getWindowXid`).
    pub fn get_window_xid(&self) -> XcbDrawable {
        self.wid
    }

    /// Returns the resolved XRender picture format, or `0` if initialization failed early.
    pub fn format(&self) -> XcbRenderPictFormat {
        self.format
    }

    /// Returns the current backing pixmap XID (`0` if none).
    pub fn pixmap_xid(&self) -> XcbPixmap {
        self.pixmap
    }

    /// Returns `true` when window attributes, visual format, and manual redirection succeeded.
    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Returns the most recent error captured by initialization or picture creation, if any.
    pub fn last_error(&self) -> Option<&VlcError> {
        self.last_error.as_ref()
    }

    /// Returns diagnostic log entries emitted during client lifecycle operations.
    pub fn logs(&self) -> &[RenderClientLog] {
        &self.logs
    }

    /// Provides read-only access to the underlying X11 backend.
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Provides mutable access to the underlying X11 backend.
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Allocates a named window pixmap and creates its XRender picture (`createPicture`).
    ///
    /// On failure, frees any partially created pixmap/picture and records a warning log.
    pub fn create_picture(&mut self) {
        let _ = self.try_create_picture();
    }

    /// Fallible variant of [`Self::create_picture`] returning a [`VlcResult`] for Rust callers.
    pub fn try_create_picture(&mut self) -> VlcResult<XcbRenderPicture> {
        let new_pixmap = self.backend.generate_id();
        self.reset_pixmap_id(new_pixmap);

        if let Err(err) = self
            .backend
            .composite_name_window_pixmap(self.wid, self.pixmap)
        {
            self.push_log(LogLevel::Warn, "can't create name window pixmap");
            self.reset_pixmap_id(0);
            let vlc_err: VlcError = err.into();
            self.last_error = Some(vlc_err.clone());
            return Err(vlc_err);
        }

        let new_picture = self.backend.generate_id();
        self.reset_picture_id(new_picture);

        if let Err(err) =
            self.backend
                .render_create_picture(self.picture, self.pixmap, self.format)
        {
            self.push_log(LogLevel::Warn, "can't create name window picture");
            self.reset_pixmap_id(0);
            self.reset_picture_id(0);
            let vlc_err: VlcError = err.into();
            self.last_error = Some(vlc_err.clone());
            return Err(vlc_err);
        }

        Ok(self.picture)
    }

    /// Returns the XRender picture XID, creating it lazily if not yet allocated (`getPicture`).
    pub fn get_picture(&mut self) -> XcbRenderPicture {
        if self.picture == 0 {
            self.create_picture();
        }
        self.picture
    }

    /// Releases the backing pixmap and XRender picture (`resetPixmap`).
    pub fn reset_pixmap(&mut self) {
        self.reset_pixmap_id(0);
        self.reset_picture_id(0);
    }
}

impl<B: X11RenderBackend> Drop for CompositorX11RenderClient<B> {
    fn drop(&mut self) {
        self.reset_pixmap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Debug, Clone, Eq, PartialEq)]
    struct PropertyWrite {
        mode: u8,
        wid: XcbWindow,
        property: XcbAtom,
        prop_type: XcbAtom,
        format: u8,
        data: Vec<u32>,
    }

    #[derive(Debug, Default)]
    struct MockX11Backend {
        next_id: u32,
        window_attrs: HashMap<XcbWindow, Result<XcbWindowAttributes, XcbError>>,
        visual_formats: HashMap<XcbVisualId, (XcbRenderPictFormat, u8)>,
        redirect_results: HashMap<XcbWindow, Result<(), XcbError>>,
        atoms: HashMap<String, XcbAtom>,
        redirected_windows: Vec<XcbWindow>,
        property_writes: Vec<PropertyWrite>,
        name_pixmap_error: Option<XcbError>,
        create_picture_error: Option<XcbError>,
        created_pixmaps: Vec<(XcbWindow, XcbPixmap)>,
        created_pictures: Vec<(XcbRenderPicture, XcbDrawable, XcbRenderPictFormat)>,
        freed_pixmaps: Vec<XcbPixmap>,
        freed_pictures: Vec<XcbRenderPicture>,
    }

    impl MockX11Backend {
        fn with_valid_window(wid: XcbWindow, visual: XcbVisualId, format: XcbRenderPictFormat) -> Self {
            let mut backend = Self {
                next_id: 100,
                ..Self::default()
            };
            backend
                .window_attrs
                .insert(wid, Ok(XcbWindowAttributes { visual }));
            backend.visual_formats.insert(visual, (format, 32));
            backend.redirect_results.insert(wid, Ok(()));
            backend
                .atoms
                .insert(NET_WM_BYPASS_COMPOSITOR_NAME.to_string(), 42);
            backend
        }
    }

    impl X11RenderBackend for MockX11Backend {
        fn get_window_attributes(&mut self, wid: XcbWindow) -> Result<XcbWindowAttributes, XcbError> {
            self.window_attrs
                .get(&wid)
                .cloned()
                .unwrap_or_else(|| Err(XcbError::new(1, 0, 3, "BadWindow")))
        }

        fn find_visual_format(&mut self, visual: XcbVisualId) -> Option<(XcbRenderPictFormat, u8)> {
            self.visual_formats.get(&visual).copied()
        }

        fn composite_redirect_window_manual(&mut self, wid: XcbWindow) -> Result<(), XcbError> {
            match self.redirect_results.get(&wid).cloned() {
                Some(Ok(())) | None => {
                    self.redirected_windows.push(wid);
                    Ok(())
                }
                Some(Err(e)) => Err(e),
            }
        }

        fn get_intern_atom(&mut self, name: &str) -> XcbAtom {
            self.atoms.get(name).copied().unwrap_or(XCB_ATOM_NONE)
        }

        fn change_property_u32(
            &mut self,
            mode: u8,
            wid: XcbWindow,
            property: XcbAtom,
            prop_type: XcbAtom,
            format: u8,
            data: &[u32],
        ) {
            self.property_writes.push(PropertyWrite {
                mode,
                wid,
                property,
                prop_type,
                format,
                data: data.to_vec(),
            });
        }

        fn generate_id(&mut self) -> u32 {
            self.next_id += 1;
            self.next_id
        }

        fn composite_name_window_pixmap(
            &mut self,
            wid: XcbWindow,
            pixmap: XcbPixmap,
        ) -> Result<(), XcbError> {
            if let Some(err) = &self.name_pixmap_error {
                return Err(err.clone());
            }
            self.created_pixmaps.push((wid, pixmap));
            Ok(())
        }

        fn render_create_picture(
            &mut self,
            picture: XcbRenderPicture,
            drawable: XcbDrawable,
            format: XcbRenderPictFormat,
        ) -> Result<(), XcbError> {
            if let Some(err) = &self.create_picture_error {
                return Err(err.clone());
            }
            self.created_pictures.push((picture, drawable, format));
            Ok(())
        }

        fn free_pixmap(&mut self, pixmap: XcbPixmap) {
            self.freed_pixmaps.push(pixmap);
        }

        fn render_free_picture(&mut self, picture: XcbRenderPicture) {
            self.freed_pictures.push(picture);
        }
    }

    #[test]
    fn init_redirects_window_sets_bypass_and_lazily_creates_picture() {
        let mut backend = MockX11Backend::with_valid_window(0x1234, 0x21, 0x99);
        {
            let mut client = CompositorX11RenderClient::new(&mut backend, 0x1234);
            assert!(client.is_initialized());
            assert_eq!(client.get_window_xid(), 0x1234);
            assert_eq!(client.format(), 0x99);
            assert!(client.logs().is_empty());

            let pic1 = client.get_picture();
            assert_eq!(pic1, 102);
            assert_eq!(client.pixmap_xid(), 101);
            // Calling get_picture again reuses the existing picture without recreating.
            assert_eq!(client.get_picture(), 102);

            client.reset_pixmap();
            assert_eq!(client.pixmap_xid(), 0);
            assert_eq!(client.get_picture(), 104);
        }

        assert_eq!(backend.redirected_windows, vec![0x1234]);
        assert_eq!(
            backend.property_writes,
            vec![PropertyWrite {
                mode: XCB_PROP_MODE_REPLACE,
                wid: 0x1234,
                property: 42,
                prop_type: XCB_ATOM_CARDINAL,
                format: 32,
                data: vec![1],
            }]
        );
        assert_eq!(backend.created_pixmaps, vec![(0x1234, 101), (0x1234, 103)]);
        assert_eq!(
            backend.created_pictures,
            vec![(102, 101, 0x99), (104, 103, 0x99)]
        );
        // Both first (reset_pixmap) and second (Drop) pixmap/picture pairs were freed.
        assert_eq!(backend.freed_pixmaps, vec![101, 103]);
        assert_eq!(backend.freed_pictures, vec![102, 104]);
    }

    #[test]
    fn init_handles_attr_visual_and_redirect_errors_gracefully() {
        let mut attr_fail_backend = MockX11Backend::default();
        let c1 = CompositorX11RenderClient::new(&mut attr_fail_backend, 7);
        assert!(!c1.is_initialized());
        assert_eq!(
            c1.logs(),
            &[RenderClientLog {
                level: LogLevel::Info,
                message: "can't get window attr".to_string(),
            }]
        );
        drop(c1);

        let mut no_visual_backend = MockX11Backend::with_valid_window(8, 0x55, 0x99);
        no_visual_backend.visual_formats.clear();
        let c2 = CompositorX11RenderClient::new(&mut no_visual_backend, 8);
        assert!(!c2.is_initialized());
        assert_eq!(
            c2.logs(),
            &[RenderClientLog {
                level: LogLevel::Info,
                message: "can't find visual format".to_string(),
            }]
        );
        drop(c2);

        let mut redirect_fail_backend = MockX11Backend::with_valid_window(9, 0x55, 0x99);
        redirect_fail_backend
            .redirect_results
            .insert(9, Err(XcbError::new(142, 1, 10, "BadAccess")));
        let c3 = CompositorX11RenderClient::new(&mut redirect_fail_backend, 9);
        assert!(!c3.is_initialized());
        assert_eq!(
            c3.logs(),
            &[RenderClientLog {
                level: LogLevel::Warn,
                message: " can't redirect window 142.1 : 10".to_string(),
            }]
        );
        drop(c3);
        assert!(redirect_fail_backend.property_writes.is_empty());
    }

    #[test]
    fn create_picture_cleans_up_on_pixmap_or_picture_failure() {
        let mut backend = MockX11Backend::with_valid_window(0xabc, 0x1, 0x2);
        backend.name_pixmap_error = Some(XcbError::new(142, 6, 9, "BadDrawable"));
        {
            let mut client = CompositorX11RenderClient::new(&mut backend, 0xabc);
            assert_eq!(client.get_picture(), 0);
            assert_eq!(client.pixmap_xid(), 0);
            assert_eq!(
                client.logs().last().unwrap(),
                &RenderClientLog {
                    level: LogLevel::Warn,
                    message: "can't create name window pixmap".to_string(),
                }
            );
        }
        assert_eq!(backend.freed_pixmaps, vec![101]);
        assert!(backend.freed_pictures.is_empty());

        let mut backend2 = MockX11Backend::with_valid_window(0xdef, 0x1, 0x2);
        backend2.create_picture_error = Some(XcbError::new(139, 4, 2, "BadValue"));
        {
            let mut client = CompositorX11RenderClient::new(&mut backend2, 0xdef);
            assert!(client.try_create_picture().is_err());
            assert_eq!(client.pixmap_xid(), 0);
            assert_eq!(
                client.logs().last().unwrap(),
                &RenderClientLog {
                    level: LogLevel::Warn,
                    message: "can't create name window picture".to_string(),
                }
            );
        }
        assert_eq!(backend2.freed_pixmaps, vec![101]);
        assert_eq!(backend2.freed_pictures, vec![102]);
    }
}
