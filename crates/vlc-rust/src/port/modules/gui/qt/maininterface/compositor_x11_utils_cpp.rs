//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/compositor_x11_utils.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/maininterface/compositor_x11_utils.cpp`
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Provides X11 / XCB compositor utility queries and window-input helpers:
//! - X11 extension probing (`query_extension`)
//! - XRender visual-to-pictformat discovery (`find_visual_format`)
//! - Interned atom lookup (`get_intern_atom`)
//! - XFixes input-shape click-through transparency (`set_transparent_for_mouse_event`)
//! - EWMH `_NET_WM_CM_S<n>` compositor detection (`wm_screen_has_compositor`)
//! - EWMH `_NET_SUPPORTING_WM_CHECK` & chunked `_NET_SUPPORTED` verification (`wm_net_support`)

use std::collections::{BTreeMap, HashMap};

use crate::prelude::*;

/// X11 atom identifier (`xcb_atom_t`).
pub type XcbAtom = u32;
/// X11 window identifier (`xcb_window_t`).
pub type XcbWindow = u32;
/// X11 visual identifier (`xcb_visualid_t`).
pub type XcbVisualId = u32;
/// XRender picture format identifier (`xcb_render_pictformat_t`).
pub type XcbRenderPictFormat = u32;
/// XFixes region identifier (`xcb_xfixes_region_t`).
pub type XcbXfixesRegion = u32;

/// Null X11 atom (`XCB_ATOM_NONE`).
pub const XCB_ATOM_NONE: XcbAtom = 0;
/// Built-in X11 `ATOM` property type (`XCB_ATOM_ATOM`).
pub const XCB_ATOM_ATOM: XcbAtom = 4;
/// Null X11 window (`XCB_WINDOW_NONE`).
pub const XCB_WINDOW_NONE: XcbWindow = 0;
/// XShape input shape kind (`XCB_SHAPE_SK_INPUT`).
pub const XCB_SHAPE_SK_INPUT: u8 = 2;

/// EWMH compositor manager selection prefix (`_NET_WM_CM_S`).
pub const NET_WM_CM_PREFIX: &str = "_NET_WM_CM_S";
/// EWMH supported-atoms root property name (`_NET_SUPPORTED`).
pub const NET_SUPPORTED_ATOM: &str = "_NET_SUPPORTED";
/// EWMH supporting-WM-check property name (`_NET_SUPPORTING_WM_CHECK`).
pub const NET_SUPPORTING_WM_CHECK_ATOM: &str = "_NET_SUPPORTING_WM_CHECK";

/// Number of 32-bit units fetched per `_NET_SUPPORTED` chunk (upstream: `1024`).
pub const NET_SUPPORTED_CHUNK_LONGS: u32 = 1024;
/// Number of 32-bit units fetched for single-window property lookup (upstream: `4096`).
pub const WINDOW_PROPERTY_CHUNK_LONGS: u32 = 4096;

/// X11 rectangle (`xcb_rectangle_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct XcbRectangle {
    pub x: i16,
    pub y: i16,
    pub width: u16,
    pub height: u16,
}

/// Reply payload for `xcb_query_extension`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct XcbExtensionInfo {
    pub present: bool,
    pub first_event: u8,
    pub first_error: u8,
}

/// XRender visual entry (`xcb_render_pictvisual_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct XcbRenderPictVisual {
    pub visual: XcbVisualId,
    pub format: XcbRenderPictFormat,
}

/// XRender depth bucket (`xcb_render_pictdepth_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct XcbRenderPictDepth {
    pub depth: u8,
    pub visuals: Vec<XcbRenderPictVisual>,
}

/// XRender screen bucket (`xcb_render_pictscreen_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct XcbRenderPictScreen {
    pub depths: Vec<XcbRenderPictDepth>,
}

/// Reply payload for `xcb_get_property`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct XcbPropertyReply {
    pub prop_type: XcbAtom,
    pub format: u8,
    pub bytes_after: u32,
    pub value: Vec<u8>,
}

/// Abstract XCB connection interface for pure-Rust X11/EWMH compositor utilities.
pub trait XcbConnection {
    /// Queries whether an X11 extension is available and returns its base event/error codes.
    fn query_extension(&mut self, name: &str) -> VlcResult<XcbExtensionInfo>;

    /// Queries all XRender screens, depths, and visual-to-pictformat mappings.
    fn query_pict_formats(&mut self) -> VlcResult<Vec<XcbRenderPictScreen>>;

    /// Interns or looks up an X11 atom by name.
    fn intern_atom(&mut self, only_if_exists: bool, name: &str) -> VlcResult<XcbAtom>;

    /// Allocates a fresh X11 resource XID (`xcb_generate_id`).
    fn generate_id(&mut self) -> u32;

    /// Creates an XFixes region from a slice of rectangles (`xcb_xfixes_create_region`).
    fn xfixes_create_region(
        &mut self,
        region: XcbXfixesRegion,
        rectangles: &[XcbRectangle],
    ) -> VlcResult<()>;

    /// Applies an XFixes region to a window shape kind (`xcb_xfixes_set_window_shape_region`).
    fn xfixes_set_window_shape_region(
        &mut self,
        window: XcbWindow,
        dest_kind: u8,
        x_offset: i16,
        y_offset: i16,
        region: XcbXfixesRegion,
    ) -> VlcResult<()>;

    /// Destroys an XFixes region (`xcb_xfixes_destroy_region`).
    fn xfixes_destroy_region(&mut self, region: XcbXfixesRegion) -> VlcResult<()>;

    /// Queries the owner window for an X11 selection atom (`xcb_get_selection_owner`).
    fn get_selection_owner(&mut self, selection: XcbAtom) -> VlcResult<XcbWindow>;

    /// Reads a slice of a window property (`xcb_get_property`).
    ///
    /// `long_offset` and `long_length` are measured in 32-bit units, matching the X11 protocol.
    fn get_property(
        &mut self,
        delete: bool,
        window: XcbWindow,
        property: XcbAtom,
        prop_type: XcbAtom,
        long_offset: u32,
        long_length: u32,
    ) -> VlcResult<Option<XcbPropertyReply>>;
}

/// Probes an X11 extension by name, optionally writing its `first_event` and `first_error`.
///
/// Mirrors `vlc::queryExtension`.
pub fn query_extension(
    conn: &mut dyn XcbConnection,
    name: &str,
    first_event_out: Option<&mut u8>,
    first_error_out: Option<&mut u8>,
) -> bool {
    let Ok(reply) = conn.query_extension(name) else {
        return false;
    };
    if !reply.present {
        return false;
    }

    if let Some(out) = first_event_out {
        *out = reply.first_event;
    }
    if let Some(out) = first_error_out {
        *out = reply.first_error;
    }
    true
}

/// Finds the XRender `pictformat` and bit `depth` associated with `visual`.
///
/// Mirrors `vlc::findVisualFormat`.
pub fn find_visual_format(
    conn: &mut dyn XcbConnection,
    visual: XcbVisualId,
    format_out: Option<&mut XcbRenderPictFormat>,
    depth_out: Option<&mut u8>,
) -> bool {
    let Ok(screens) = conn.query_pict_formats() else {
        return false;
    };

    for pict_screen in screens {
        for pict_depth in pict_screen.depths {
            for pict_visual in pict_depth.visuals {
                if pict_visual.visual == visual {
                    if let Some(out) = format_out {
                        *out = pict_visual.format;
                    }
                    if let Some(out) = depth_out {
                        *out = pict_depth.depth;
                    }
                    return true;
                }
            }
        }
    }

    false
}

/// Looks up an existing X11 atom by name (`only_if_exists = true`), returning `0` on miss/error.
///
/// Mirrors `vlc::getInternAtom`.
pub fn get_intern_atom(conn: &mut dyn XcbConnection, atom_name: &str) -> XcbAtom {
    conn.intern_atom(true, atom_name).unwrap_or(XCB_ATOM_NONE)
}

/// Makes `window` transparent to pointer/mouse input by assigning an empty XFixes input region.
///
/// Mirrors `vlc::setTransparentForMouseEvent`.
pub fn set_transparent_for_mouse_event(
    conn: &mut dyn XcbConnection,
    window: XcbWindow,
) -> VlcResult<()> {
    let region = conn.generate_id();
    conn.xfixes_create_region(region, &[])?;
    let shape_result =
        conn.xfixes_set_window_shape_region(window, XCB_SHAPE_SK_INPUT, 0, 0, region);
    let destroy_result = conn.xfixes_destroy_region(region);
    shape_result?;
    destroy_result
}

/// Returns `true` if a compositing manager currently owns `_NET_WM_CM_S<screen>`.
///
/// Mirrors `vlc::wmScreenHasCompositor`.
pub fn wm_screen_has_compositor(conn: &mut dyn XcbConnection, screen: i32) -> bool {
    let prop_name = format!("{NET_WM_CM_PREFIX}{screen}");
    let atom = get_intern_atom(conn, &prop_name);
    if atom == XCB_ATOM_NONE {
        return false;
    }

    match conn.get_selection_owner(atom) {
        Ok(owner) => owner != XCB_WINDOW_NONE,
        Err(_) => false,
    }
}

/// Retrieves the full list of `_NET_SUPPORTED` atoms advertised on `root_window`.
///
/// Mirrors `getNetSupportedList`.
pub fn get_net_supported_list(
    conn: &mut dyn XcbConnection,
    root_window: XcbWindow,
) -> Vec<XcbAtom> {
    let mut net_supported_list = Vec::new();

    let net_supported_atom = get_intern_atom(conn, NET_SUPPORTED_ATOM);
    if net_supported_atom == XCB_ATOM_NONE {
        return net_supported_list;
    }

    let atom_size = std::mem::size_of::<XcbAtom>();
    let mut offset: u32 = 0;

    loop {
        let Ok(Some(reply)) = conn.get_property(
            false,
            root_window,
            net_supported_atom,
            XCB_ATOM_ATOM,
            offset,
            NET_SUPPORTED_CHUNK_LONGS,
        ) else {
            break;
        };

        if reply.prop_type != XCB_ATOM_ATOM || reply.format != 32 {
            break;
        }

        let count = reply.value.len() / atom_size;
        if count == 0 {
            break;
        }

        for chunk in reply.value.chunks_exact(atom_size) {
            let bytes = [chunk[0], chunk[1], chunk[2], chunk[3]];
            net_supported_list.push(XcbAtom::from_ne_bytes(bytes));
        }

        offset = offset.saturating_add(count as u32);
        if reply.bytes_after == 0 {
            break;
        }
    }

    net_supported_list
}

/// Reads the first `XcbWindow` value from a window property, returning `0` if absent or empty.
///
/// Mirrors `getWindowProperty`.
pub fn get_window_property(
    conn: &mut dyn XcbConnection,
    window: XcbWindow,
    atom: XcbAtom,
) -> XcbWindow {
    let Ok(Some(reply)) = conn.get_property(
        false,
        window,
        atom,
        XCB_ATOM_NONE,
        0,
        WINDOW_PROPERTY_CHUNK_LONGS,
    ) else {
        return XCB_WINDOW_NONE;
    };

    let win_size = std::mem::size_of::<XcbWindow>();
    if reply.value.len() < win_size {
        return XCB_WINDOW_NONE;
    }

    XcbWindow::from_ne_bytes([
        reply.value[0],
        reply.value[1],
        reply.value[2],
        reply.value[3],
    ])
}

/// Verifies EWMH `_NET_SUPPORTING_WM_CHECK` self-reference on `root_window`.
///
/// Mirrors `supportWMCheck`.
pub fn support_wm_check(conn: &mut dyn XcbConnection, root_window: XcbWindow) -> bool {
    if root_window == XCB_WINDOW_NONE {
        return false;
    }

    let atom = get_intern_atom(conn, NET_SUPPORTING_WM_CHECK_ATOM);
    if atom == XCB_ATOM_NONE {
        return false;
    }

    let wm_window = get_window_property(conn, root_window, atom);
    if wm_window == XCB_WINDOW_NONE {
        return false;
    }

    let wm_window_prop = get_window_property(conn, wm_window, atom);
    wm_window == wm_window_prop
}

/// Returns `true` if `root_window` passes `_NET_SUPPORTING_WM_CHECK` and lists `atom` in `_NET_SUPPORTED`.
///
/// Mirrors `vlc::wmNetSupport`.
pub fn wm_net_support(
    conn: &mut dyn XcbConnection,
    root_window: XcbWindow,
    atom: XcbAtom,
) -> bool {
    if !support_wm_check(conn, root_window) {
        return false;
    }

    let net_supported = get_net_supported_list(conn, root_window);
    net_supported.contains(&atom)
}

/// Encodes a slice of 32-bit X11 values (`XcbAtom` / `XcbWindow`) into native-endian bytes.
pub fn encode_u32_property_values(values: &[u32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(values.len() * std::mem::size_of::<u32>());
    for &v in values {
        out.extend_from_slice(&v.to_ne_bytes());
    }
    out
}

/// Recorded XFixes region lifecycle state inside [`InMemoryXcbConnection`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InMemoryRegionRecord {
    pub rectangles: Vec<XcbRectangle>,
    pub destroyed: bool,
}

/// Recorded window input-shape assignment inside [`InMemoryXcbConnection`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct InMemoryWindowShape {
    pub dest_kind: u8,
    pub x_offset: i16,
    pub y_offset: i16,
    pub region: XcbXfixesRegion,
}

/// Pure-Rust in-memory XCB connection model for deterministic testing and software simulation.
#[derive(Debug, Clone)]
pub struct InMemoryXcbConnection {
    next_xid: u32,
    next_atom: XcbAtom,
    pub extensions: HashMap<String, XcbExtensionInfo>,
    pub pict_screens: Vec<XcbRenderPictScreen>,
    pub atoms: HashMap<String, XcbAtom>,
    pub selection_owners: HashMap<XcbAtom, XcbWindow>,
    pub properties: HashMap<(XcbWindow, XcbAtom), XcbPropertyReply>,
    pub regions: BTreeMap<XcbXfixesRegion, InMemoryRegionRecord>,
    pub window_shapes: HashMap<XcbWindow, InMemoryWindowShape>,
}

impl Default for InMemoryXcbConnection {
    fn default() -> Self {
        Self::new()
    }
}

impl InMemoryXcbConnection {
    /// Creates an empty in-memory XCB connection with XID allocation starting at `1`.
    pub fn new() -> Self {
        Self {
            next_xid: 1,
            next_atom: 100,
            extensions: HashMap::new(),
            pict_screens: Vec::new(),
            atoms: HashMap::new(),
            selection_owners: HashMap::new(),
            properties: HashMap::new(),
            regions: BTreeMap::new(),
            window_shapes: HashMap::new(),
        }
    }

    /// Registers or returns an atom ID for `name`.
    pub fn register_atom(&mut self, name: impl Into<String>) -> XcbAtom {
        let key = name.into();
        if let Some(&existing) = self.atoms.get(&key) {
            return existing;
        }
        let atom = self.next_atom;
        self.next_atom = self.next_atom.saturating_add(1);
        self.atoms.insert(key, atom);
        atom
    }

    /// Sets a raw property on `(window, property)`.
    pub fn set_property(
        &mut self,
        window: XcbWindow,
        property: XcbAtom,
        prop_type: XcbAtom,
        format: u8,
        value: Vec<u8>,
    ) {
        self.properties.insert(
            (window, property),
            XcbPropertyReply {
                prop_type,
                format,
                bytes_after: 0,
                value,
            },
        );
    }
}

impl XcbConnection for InMemoryXcbConnection {
    fn query_extension(&mut self, name: &str) -> VlcResult<XcbExtensionInfo> {
        Ok(self.extensions.get(name).copied().unwrap_or_default())
    }

    fn query_pict_formats(&mut self) -> VlcResult<Vec<XcbRenderPictScreen>> {
        Ok(self.pict_screens.clone())
    }

    fn intern_atom(&mut self, only_if_exists: bool, name: &str) -> VlcResult<XcbAtom> {
        if let Some(&atom) = self.atoms.get(name) {
            return Ok(atom);
        }
        if only_if_exists {
            return Ok(XCB_ATOM_NONE);
        }
        Ok(self.register_atom(name))
    }

    fn generate_id(&mut self) -> u32 {
        let id = self.next_xid;
        self.next_xid = self.next_xid.saturating_add(1);
        id
    }

    fn xfixes_create_region(
        &mut self,
        region: XcbXfixesRegion,
        rectangles: &[XcbRectangle],
    ) -> VlcResult<()> {
        if region == 0 {
            return Err(VlcError::InvalidArg("region XID must be non-zero".into()));
        }
        self.regions.insert(
            region,
            InMemoryRegionRecord {
                rectangles: rectangles.to_vec(),
                destroyed: false,
            },
        );
        Ok(())
    }

    fn xfixes_set_window_shape_region(
        &mut self,
        window: XcbWindow,
        dest_kind: u8,
        x_offset: i16,
        y_offset: i16,
        region: XcbXfixesRegion,
    ) -> VlcResult<()> {
        if window == XCB_WINDOW_NONE {
            return Err(VlcError::InvalidArg("window XID must be non-zero".into()));
        }
        match self.regions.get(&region) {
            Some(rec) if !rec.destroyed => {
                self.window_shapes.insert(
                    window,
                    InMemoryWindowShape {
                        dest_kind,
                        x_offset,
                        y_offset,
                        region,
                    },
                );
                Ok(())
            }
            _ => Err(VlcError::NotFound(format!("active region {region}"))),
        }
    }

    fn xfixes_destroy_region(&mut self, region: XcbXfixesRegion) -> VlcResult<()> {
        let Some(rec) = self.regions.get_mut(&region) else {
            return Err(VlcError::NotFound(format!("region {region}")));
        };
        if rec.destroyed {
            return Err(VlcError::InvalidArg(format!("region {region} already destroyed")));
        }
        rec.destroyed = true;
        Ok(())
    }

    fn get_selection_owner(&mut self, selection: XcbAtom) -> VlcResult<XcbWindow> {
        Ok(self
            .selection_owners
            .get(&selection)
            .copied()
            .unwrap_or(XCB_WINDOW_NONE))
    }

    fn get_property(
        &mut self,
        delete: bool,
        window: XcbWindow,
        property: XcbAtom,
        prop_type: XcbAtom,
        long_offset: u32,
        long_length: u32,
    ) -> VlcResult<Option<XcbPropertyReply>> {
        let Some(stored) = self.properties.get(&(window, property)).cloned() else {
            return Ok(None);
        };

        if prop_type != XCB_ATOM_NONE && stored.prop_type != prop_type {
            return Ok(Some(XcbPropertyReply {
                prop_type: stored.prop_type,
                format: stored.format,
                bytes_after: stored.value.len() as u32,
                value: Vec::new(),
            }));
        }

        let start_byte = (long_offset as usize).saturating_mul(4);
        if start_byte >= stored.value.len() {
            return Ok(Some(XcbPropertyReply {
                prop_type: stored.prop_type,
                format: stored.format,
                bytes_after: 0,
                value: Vec::new(),
            }));
        }

        let max_bytes = (long_length as usize).saturating_mul(4);
        let end_byte = start_byte.saturating_add(max_bytes).min(stored.value.len());
        let slice = stored.value[start_byte..end_byte].to_vec();
        let bytes_after = (stored.value.len() - end_byte) as u32;

        if delete && bytes_after == 0 {
            self.properties.remove(&(window, property));
        }

        Ok(Some(XcbPropertyReply {
            prop_type: stored.prop_type,
            format: stored.format,
            bytes_after,
            value: slice,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_extension_and_intern_atom() {
        let mut conn = InMemoryXcbConnection::new();
        conn.extensions.insert(
            "XFIXES".into(),
            XcbExtensionInfo {
                present: true,
                first_event: 87,
                first_error: 140,
            },
        );
        conn.extensions.insert(
            "MISSING".into(),
            XcbExtensionInfo {
                present: false,
                first_event: 1,
                first_error: 2,
            },
        );

        let mut ev = 0;
        let mut err = 0;
        assert!(query_extension(&mut conn, "XFIXES", Some(&mut ev), Some(&mut err)));
        assert_eq!((ev, err), (87, 140));
        assert!(!query_extension(&mut conn, "MISSING", None, None));
        assert!(!query_extension(&mut conn, "UNKNOWN", None, None));

        assert_eq!(get_intern_atom(&mut conn, "_NET_SUPPORTED"), XCB_ATOM_NONE);
        let atom = conn.register_atom("_NET_SUPPORTED");
        assert_eq!(get_intern_atom(&mut conn, "_NET_SUPPORTED"), atom);
    }

    #[test]
    fn find_visual_format_matches_across_screens_and_depths() {
        let mut conn = InMemoryXcbConnection::new();
        conn.pict_screens = vec![
            XcbRenderPictScreen {
                depths: vec![XcbRenderPictDepth {
                    depth: 24,
                    visuals: vec![XcbRenderPictVisual {
                        visual: 0x21,
                        format: 0x101,
                    }],
                }],
            },
            XcbRenderPictScreen {
                depths: vec![XcbRenderPictDepth {
                    depth: 32,
                    visuals: vec![XcbRenderPictVisual {
                        visual: 0x45,
                        format: 0x202,
                    }],
                }],
            },
        ];

        let mut fmt = 0;
        let mut depth = 0;
        assert!(find_visual_format(
            &mut conn,
            0x45,
            Some(&mut fmt),
            Some(&mut depth)
        ));
        assert_eq!(fmt, 0x202);
        assert_eq!(depth, 32);

        assert!(!find_visual_format(&mut conn, 0x999, None, None));
    }

    #[test]
    fn set_transparent_for_mouse_event_creates_applies_and_destroys_region() {
        let mut conn = InMemoryXcbConnection::new();
        let window: XcbWindow = 0x1234;

        set_transparent_for_mouse_event(&mut conn, window).expect("shape update succeeds");

        let shape = conn.window_shapes.get(&window).copied().expect("shape set");
        assert_eq!(shape.dest_kind, XCB_SHAPE_SK_INPUT);
        assert_eq!((shape.x_offset, shape.y_offset), (0, 0));

        let region = conn.regions.get(&shape.region).expect("region recorded");
        assert!(region.rectangles.is_empty());
        assert!(region.destroyed);
    }

    #[test]
    fn wm_screen_has_compositor_checks_cm_selection_owner() {
        let mut conn = InMemoryXcbConnection::new();
        assert!(!wm_screen_has_compositor(&mut conn, 0));

        let cm_atom = conn.register_atom("_NET_WM_CM_S2");
        assert!(!wm_screen_has_compositor(&mut conn, 2));

        conn.selection_owners.insert(cm_atom, 0x777);
        assert!(wm_screen_has_compositor(&mut conn, 2));
    }

    #[test]
    fn wm_net_support_verifies_check_and_paginates_net_supported() {
        let mut conn = InMemoryXcbConnection::new();
        let root: XcbWindow = 0x10;
        let wm_win: XcbWindow = 0x20;

        let check_atom = conn.register_atom(NET_SUPPORTING_WM_CHECK_ATOM);
        let supported_atom = conn.register_atom(NET_SUPPORTED_ATOM);
        let target_atom = conn.register_atom("_NET_WM_STATE_ABOVE");
        let missing_atom = conn.register_atom("_NET_WM_STATE_FULLSCREEN");

        // Mismatched WM check must fail.
        conn.set_property(
            root,
            check_atom,
            XCB_ATOM_NONE,
            32,
            encode_u32_property_values(&[wm_win]),
        );
        conn.set_property(
            wm_win,
            check_atom,
            XCB_ATOM_NONE,
            32,
            encode_u32_property_values(&[0x99]),
        );
        assert!(!wm_net_support(&mut conn, root, target_atom));

        // Fix WM self-reference check and populate >1024 atoms to force chunked pagination.
        conn.set_property(
            wm_win,
            check_atom,
            XCB_ATOM_NONE,
            32,
            encode_u32_property_values(&[wm_win]),
        );
        let mut atoms: Vec<XcbAtom> = (1000..2500).collect();
        atoms.push(target_atom);
        conn.set_property(
            root,
            supported_atom,
            XCB_ATOM_ATOM,
            32,
            encode_u32_property_values(&atoms),
        );

        assert!(wm_net_support(&mut conn, root, target_atom));
        assert!(!wm_net_support(&mut conn, root, missing_atom));
        assert!(!wm_net_support(&mut conn, XCB_WINDOW_NONE, target_atom));
    }
}
