//! Pure-Rust port of `videolan/vlc` `modules/services_discovery/xcb_apps.c`.
//!
//! Original C module:
//! - File: `modules/services_discovery/xcb_apps.c` (~375 LOC)
//! - Copyright © 2009 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Discovers X11 application windows (`_NET_CLIENT_LIST` / `_NET_WM_NAME`)
//! and the whole desktop (`screen://`) for VLC services discovery, tracking
//! `PropertyNotify` updates on the X11 root window.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, VecDeque};

use crate::prelude::*;

/// XCB atom identifier (`xcb_atom_t` / `Atom`).
pub type XcbAtom = u32;

/// XCB window identifier (`xcb_window_t`).
pub type XcbWindow = u32;

/// Module shortname (`set_shortname`).
pub const MODULE_SHORTNAME: &str = "Screen capture";
/// Module description (`set_description`).
pub const MODULE_DESCRIPTION: &str = "Screen capture";
/// Module capability (`set_capability`).
pub const MODULE_CAPABILITY: &str = "services_discovery";
/// Module priority score (`set_capability`).
pub const MODULE_SCORE: i32 = 0;
/// Module shortcuts (`add_shortcut`).
pub const MODULE_SHORTCUTS: &[&str] = &["apps", "screen"];

/// Probe submodule name (`vlc_sd_probe_Add`).
pub const PROBE_NAME: &str = "xcb_apps";
/// Probe submodule description.
pub const PROBE_DESCRIPTION: &str = "Screen capture";
/// Config variable for X11 display (`var_InheritString(obj, "x11-display")`).
pub const CFG_X11_DISPLAY: &str = "x11-display";
/// Worker thread name (`vlc_thread_set_name("vlc-xcb-servis")`).
pub const THREAD_NAME: &str = "vlc-xcb-servis";

/// Desktop capture MRL (`AddDesktop`).
pub const DESKTOP_MRL: &str = "screen://";
/// Desktop capture display title (`AddDesktop`).
pub const DESKTOP_TITLE: &str = "Desktop";
/// Applications root node title (`Open`).
pub const APPS_ROOT_TITLE: &str = "Applications";
/// Empty URI used for virtual node items (`INPUT_ITEM_URI_NOP`).
pub const INPUT_ITEM_URI_NOP: &str = "";
/// Indefinite duration sentinel (`INPUT_DURATION_INDEFINITE`).
pub const INPUT_DURATION_INDEFINITE: VlcTick = -1;

/// Predefined X11 atom `XA_WINDOW` from `X11/Xatom.h`.
pub const XA_WINDOW: XcbAtom = 33;
/// `XCB_CW_EVENT_MASK` window attribute bit.
pub const XCB_CW_EVENT_MASK: u32 = 1 << 11;
/// `XCB_EVENT_MASK_PROPERTY_CHANGE` event mask bit.
pub const XCB_EVENT_MASK_PROPERTY_CHANGE: u32 = 1 << 22;
/// `XCB_PROPERTY_NOTIFY` event opcode.
pub const XCB_PROPERTY_NOTIFY: u8 = 28;
/// Mask for XCB `response_type` (`ev->response_type & 0x7F`).
pub const XCB_EVENT_RESPONSE_TYPE_MASK: u8 = 0x7F;

/// EWMH atom name for root window client list.
pub const ATOM_NET_CLIENT_LIST: &str = "_NET_CLIENT_LIST";
/// EWMH atom name for UTF-8 window title.
pub const ATOM_NET_WM_NAME: &str = "_NET_WM_NAME";

/// Maximum 32-bit length requested for `_NET_WM_NAME` in `AddApp`.
pub const MAX_WM_NAME_LONG_LEN: u32 = 1023;
/// Maximum 32-bit length requested for `_NET_CLIENT_LIST` in `UpdateApps`.
pub const MAX_CLIENT_LIST_LONG_LEN: u32 = 1024;

/// VLC module subcategory (`SUBCAT_PLAYLIST_SD`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Subcategory {
    PlaylistSd,
}

/// VLC services discovery probe category (`SD_CAT_DEVICES`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SdCategory {
    Devices,
}

/// Result returned by `vlc_sd_probe_Open`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ProbeStatus {
    Added {
        name: &'static str,
        description: &'static str,
        category: SdCategory,
    },
    Continue,
}

/// Input item type (`input_item_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InputItemType {
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Stream,
    Playlist,
    Node,
}

/// Discovered playlist/input item (`input_item_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItem {
    pub id: u64,
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub item_type: InputItemType,
    pub local: bool,
}

/// Services discovery event emitted to the playlist/UI layer.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SdEvent {
    ItemAdded {
        item: InputItem,
        parent_id: Option<u64>,
    },
    ItemRemoved {
        item_id: u64,
    },
}

/// Error dialog shown to the user (`vlc_dialog_display_error`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DialogError {
    pub title: String,
    pub message: String,
}

/// Host state for `services_discovery_t` items, logs, and error dialogs.
#[derive(Debug, Default)]
pub struct ServicesDiscoveryHost {
    pub description: String,
    next_item_id: u64,
    items: BTreeMap<u64, InputItem>,
    parents: BTreeMap<u64, Option<u64>>,
    events: Vec<SdEvent>,
    errors: Vec<String>,
    dialogs: Vec<DialogError>,
}

impl ServicesDiscoveryHost {
    /// Creates a new host with the given discovery description.
    pub fn new(description: impl Into<String>) -> Self {
        Self {
            description: description.into(),
            next_item_id: 1,
            items: BTreeMap::new(),
            parents: BTreeMap::new(),
            events: Vec::new(),
            errors: Vec::new(),
            dialogs: Vec::new(),
        }
    }

    fn alloc_item(
        &mut self,
        uri: impl Into<String>,
        name: impl Into<String>,
        duration: VlcTick,
        item_type: InputItemType,
        local: bool,
    ) -> InputItem {
        let id = self.next_item_id;
        self.next_item_id += 1;
        InputItem {
            id,
            uri: uri.into(),
            name: name.into(),
            duration,
            item_type,
            local,
        }
    }

    /// Mirrors `input_item_NewCard` + `services_discovery_AddItem`.
    pub fn add_card(&mut self, uri: impl Into<String>, name: impl Into<String>) -> InputItem {
        let item = self.alloc_item(uri, name, INPUT_DURATION_INDEFINITE, InputItemType::Card, true);
        self.add_item(item.clone(), None);
        item
    }

    /// Mirrors `input_item_NewExt`.
    pub fn new_ext(
        &mut self,
        uri: impl Into<String>,
        name: impl Into<String>,
        duration: VlcTick,
        item_type: InputItemType,
        local: bool,
    ) -> InputItem {
        self.alloc_item(uri, name, duration, item_type, local)
    }

    /// Registers an item at top-level or under `parent_id`.
    pub fn add_item(&mut self, item: InputItem, parent_id: Option<u64>) {
        let id = item.id;
        self.items.insert(id, item.clone());
        self.parents.insert(id, parent_id);
        self.events.push(SdEvent::ItemAdded { item, parent_id });
    }

    /// Mirrors `services_discovery_RemoveItem`.
    pub fn remove_item(&mut self, item_id: u64) -> Option<InputItem> {
        let removed = self.items.remove(&item_id);
        if removed.is_some() {
            self.parents.remove(&item_id);
            self.events.push(SdEvent::ItemRemoved { item_id });
        }
        removed
    }

    /// Records a `msg_Err` diagnostic.
    pub fn msg_err(&mut self, msg: impl Into<String>) {
        self.errors.push(msg.into());
    }

    /// Records a `vlc_dialog_display_error` dialog.
    pub fn display_error(&mut self, title: impl Into<String>, message: impl Into<String>) {
        self.dialogs.push(DialogError {
            title: title.into(),
            message: message.into(),
        });
    }

    /// Returns all currently active items indexed by item ID.
    pub fn items(&self) -> &BTreeMap<u64, InputItem> {
        &self.items
    }

    /// Returns all items parented under `parent_id`.
    pub fn children_of(&self, parent_id: Option<u64>) -> Vec<&InputItem> {
        self.items
            .values()
            .filter(|item| self.parents.get(&item.id).copied().flatten() == parent_id)
            .collect()
    }

    /// Returns the recorded `SdEvent` stream.
    pub fn events(&self) -> &[SdEvent] {
        &self.events
    }

    /// Returns recorded `msg_Err` messages.
    pub fn errors(&self) -> &[String] {
        &self.errors
    }

    /// Returns recorded error dialogs.
    pub fn dialogs(&self) -> &[DialogError] {
        &self.dialogs
    }
}

/// XCB screen descriptor (`xcb_screen_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct XcbScreen {
    pub root: XcbWindow,
}

/// XCB property reply payload (`xcb_get_property_reply_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XcbPropertyReply {
    pub prop_type: XcbAtom,
    pub format: u8,
    pub value: Vec<u8>,
}

/// XCB `PropertyNotify` event (`xcb_property_notify_event_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct XcbPropertyNotifyEvent {
    pub response_type: u8,
    pub window: XcbWindow,
    pub atom: XcbAtom,
    pub state: u8,
}

/// Event yielded by `xcb_poll_for_event`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum XcbEvent {
    PropertyNotify(XcbPropertyNotifyEvent),
    Other { response_type: u8 },
}

/// Safe abstraction over the XCB client connection used by `xcb_apps.c`.
pub trait XcbConnection {
    fn has_error(&self) -> bool;
    fn roots(&self) -> &[XcbScreen];
    fn change_window_attributes(
        &mut self,
        window: XcbWindow,
        value_mask: u32,
        values: &[u32],
    ) -> VlcResult<()>;
    fn intern_atom(&mut self, only_if_exists: bool, name: &str) -> XcbAtom;
    fn get_property(
        &self,
        delete: bool,
        window: XcbWindow,
        property: XcbAtom,
        prop_type: XcbAtom,
        long_offset: u32,
        long_length: u32,
    ) -> Option<XcbPropertyReply>;
    fn poll_for_event(&mut self) -> Option<XcbEvent>;
    fn disconnect(&mut self);
}

#[derive(Debug, Clone)]
struct StoredProperty {
    prop_type: XcbAtom,
    format: u8,
    value: Vec<u8>,
}

/// In-memory XCB server/connection state for deterministic testing and simulation.
#[derive(Debug, Default)]
pub struct MockXcbConnection {
    pub error: bool,
    pub disconnected: bool,
    pub screens: Vec<XcbScreen>,
    atoms: HashMap<String, XcbAtom>,
    next_atom: XcbAtom,
    properties: HashMap<(XcbWindow, XcbAtom), StoredProperty>,
    pub event_masks: HashMap<XcbWindow, u32>,
    events: VecDeque<XcbEvent>,
}

impl MockXcbConnection {
    /// Creates a healthy connection with a single root window.
    pub fn with_root(root: XcbWindow) -> Self {
        Self::with_screens(vec![XcbScreen { root }])
    }

    /// Creates a healthy connection with the given X11 screens.
    pub fn with_screens(screens: Vec<XcbScreen>) -> Self {
        Self {
            error: false,
            disconnected: false,
            screens,
            atoms: HashMap::new(),
            next_atom: 100,
            properties: HashMap::new(),
            event_masks: HashMap::new(),
            events: VecDeque::new(),
        }
    }

    /// Pre-registers an atom name or returns its existing ID.
    pub fn define_atom(&mut self, name: impl Into<String>) -> XcbAtom {
        let name = name.into();
        if let Some(&atom) = self.atoms.get(&name) {
            return atom;
        }
        let atom = self.next_atom;
        self.next_atom += 1;
        self.atoms.insert(name, atom);
        atom
    }

    /// Sets a window property (`XcbWindow`, `XcbAtom`).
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
            StoredProperty {
                prop_type,
                format,
                value,
            },
        );
    }

    /// Removes a window property.
    pub fn delete_property(&mut self, window: XcbWindow, property: XcbAtom) {
        self.properties.remove(&(window, property));
    }

    /// Enqueues an XCB event to be returned by `poll_for_event`.
    pub fn push_event(&mut self, event: XcbEvent) {
        self.events.push_back(event);
    }
}

impl XcbConnection for MockXcbConnection {
    fn has_error(&self) -> bool {
        self.error
    }

    fn roots(&self) -> &[XcbScreen] {
        &self.screens
    }

    fn change_window_attributes(
        &mut self,
        window: XcbWindow,
        value_mask: u32,
        values: &[u32],
    ) -> VlcResult<()> {
        if self.error || self.disconnected {
            return Err(VlcError::Io("XCB connection unavailable".to_string()));
        }
        if (value_mask & XCB_CW_EVENT_MASK) != 0 {
            if let Some(&mask) = values.first() {
                self.event_masks.insert(window, mask);
            }
        }
        Ok(())
    }

    fn intern_atom(&mut self, only_if_exists: bool, name: &str) -> XcbAtom {
        if let Some(&atom) = self.atoms.get(name) {
            return atom;
        }
        if only_if_exists {
            return 0;
        }
        self.define_atom(name)
    }

    fn get_property(
        &self,
        _delete: bool,
        window: XcbWindow,
        property: XcbAtom,
        prop_type: XcbAtom,
        long_offset: u32,
        long_length: u32,
    ) -> Option<XcbPropertyReply> {
        if self.error || self.disconnected || property == 0 {
            return None;
        }
        let stored = self.properties.get(&(window, property))?;
        if prop_type != 0 && stored.prop_type != prop_type {
            return Some(XcbPropertyReply {
                prop_type: stored.prop_type,
                format: 0,
                value: Vec::new(),
            });
        }
        let start = (long_offset as usize).saturating_mul(4);
        if start >= stored.value.len() {
            return Some(XcbPropertyReply {
                prop_type: stored.prop_type,
                format: stored.format,
                value: Vec::new(),
            });
        }
        let max_bytes = (long_length as usize).saturating_mul(4);
        let end = start.saturating_add(max_bytes).min(stored.value.len());
        Some(XcbPropertyReply {
            prop_type: stored.prop_type,
            format: stored.format,
            value: stored.value[start..end].to_vec(),
        })
    }

    fn poll_for_event(&mut self) -> Option<XcbEvent> {
        if self.error || self.disconnected {
            return None;
        }
        self.events.pop_front()
    }

    fn disconnect(&mut self) {
        self.disconnected = true;
    }
}

/// Discovered application window entry (`struct app`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AppEntry {
    pub xid: XcbWindow,
    pub item: InputItem,
}

/// Services discovery state machine for `xcb_apps.c` (`services_discovery_sys_t`).
#[derive(Debug)]
pub struct XcbAppsDiscovery<C: XcbConnection> {
    conn: C,
    net_client_list: XcbAtom,
    net_wm_name: XcbAtom,
    root_window: XcbWindow,
    apps: BTreeMap<XcbWindow, AppEntry>,
    apps_root: Option<InputItem>,
    host: ServicesDiscoveryHost,
    closed: bool,
}

impl<C: XcbConnection> XcbAppsDiscovery<C> {
    /// Mirrors `vlc_sd_probe_Open`.
    ///
    /// Connects to the X11 display; if no connection error occurred, registers
    /// `"xcb_apps"` under `SdCategory::Devices`, otherwise returns `ProbeStatus::Continue`.
    pub fn probe<F>(display: Option<&str>, connect: F) -> ProbeStatus
    where
        F: FnOnce(Option<&str>) -> Option<C>,
    {
        let Some(mut conn) = connect(display) else {
            return ProbeStatus::Continue;
        };
        if conn.has_error() {
            return ProbeStatus::Continue;
        }
        conn.disconnect();
        ProbeStatus::Added {
            name: PROBE_NAME,
            description: PROBE_DESCRIPTION,
            category: SdCategory::Devices,
        }
    }

    /// Mirrors `Open(vlc_object_t *)`.
    pub fn open(mut conn: C, screen_num: i32) -> VlcResult<Self> {
        if conn.has_error() {
            return Err(VlcError::Generic("XCB connection error".to_string()));
        }

        let root_window = if screen_num >= 0 {
            conn.roots().get(screen_num as usize).map(|scr| scr.root)
        } else {
            None
        };

        let mut host = ServicesDiscoveryHost::new(MODULE_DESCRIPTION);
        let Some(root_window) = root_window else {
            host.msg_err("bad X11 screen number");
            conn.disconnect();
            return Err(VlcError::Generic("bad X11 screen number".to_string()));
        };

        // Add a permanent item for the entire desktop.
        add_desktop(&mut host);

        if let Err(err) = conn.change_window_attributes(
            root_window,
            XCB_CW_EVENT_MASK,
            &[XCB_EVENT_MASK_PROPERTY_CHANGE],
        ) {
            conn.disconnect();
            return Err(err);
        }

        let net_client_list = conn.intern_atom(true, ATOM_NET_CLIENT_LIST);
        let net_wm_name = conn.intern_atom(false, ATOM_NET_WM_NAME);
        if net_client_list == 0 {
            host.display_error(
                MODULE_DESCRIPTION,
                "Your window manager does not provide a list of applications.",
            );
            host.msg_err("client list not supported (_NET_CLIENT_LIST absent)");
        }

        let apps_root = host.new_ext(
            INPUT_ITEM_URI_NOP,
            APPS_ROOT_TITLE,
            INPUT_DURATION_INDEFINITE,
            InputItemType::Node,
            true,
        );
        host.add_item(apps_root.clone(), None);

        let mut discovery = Self {
            conn,
            net_client_list,
            net_wm_name,
            root_window,
            apps: BTreeMap::new(),
            apps_root: Some(apps_root),
            host,
            closed: false,
        };
        discovery.update_apps();
        Ok(discovery)
    }

    /// Mirrors `UpdateApps(services_discovery_t *)`.
    ///
    /// Diffs `_NET_CLIENT_LIST` against previously tracked windows: retains
    /// existing entries, adds newly discovered windows under `apps_root`, and
    /// removes windows no longer present.
    pub fn update_apps(&mut self) {
        if self.closed {
            return;
        }
        let Some(reply) = self.conn.get_property(
            false,
            self.root_window,
            self.net_client_list,
            XA_WINDOW,
            0,
            MAX_CLIENT_LIST_LONG_LEN,
        ) else {
            return;
        };

        let window_ids = parse_window_list(&reply.value);
        let mut old_apps = std::mem::take(&mut self.apps);
        let mut new_apps = BTreeMap::new();
        let parent_id = self.apps_root.as_ref().map(|root| root.id);

        for id in window_ids {
            if let Some(existing) = old_apps.remove(&id) {
                new_apps.insert(id, existing);
                continue;
            }
            if new_apps.contains_key(&id) {
                // Guard against buggy window managers emitting duplicate XIDs.
                continue;
            }
            let app = add_app(&self.conn, self.net_wm_name, &mut self.host, parent_id, id);
            new_apps.insert(id, app);
        }

        for (_, stale) in old_apps {
            self.host.remove_item(stale.item.id);
        }
        self.apps = new_apps;
    }

    /// Processes a single XCB event, mirroring the event dispatch in `Run`.
    pub fn handle_event(&mut self, event: XcbEvent) {
        if self.closed {
            return;
        }
        if let XcbEvent::PropertyNotify(pn) = event {
            if (pn.response_type & XCB_EVENT_RESPONSE_TYPE_MASK) == XCB_PROPERTY_NOTIFY
                && pn.atom == self.net_client_list
            {
                self.update_apps();
            }
        }
    }

    /// Drains all currently queued events from the XCB connection (`Run` inner loop).
    pub fn process_pending_events(&mut self) -> usize {
        let mut count = 0;
        while !self.closed && !self.conn.has_error() {
            let Some(ev) = self.conn.poll_for_event() else {
                break;
            };
            self.handle_event(ev);
            count += 1;
        }
        count
    }

    /// Mirrors `Close(vlc_object_t *)`, removing all tracked apps and disconnecting.
    pub fn close(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        self.conn.disconnect();
        let old_apps = std::mem::take(&mut self.apps);
        for (_, app) in old_apps {
            self.host.remove_item(app.item.id);
        }
        if let Some(root) = self.apps_root.take() {
            self.host.remove_item(root.id);
        }
    }

    /// Returns a reference to the services discovery host.
    pub fn host(&self) -> &ServicesDiscoveryHost {
        &self.host
    }

    /// Returns tracked application windows keyed by X11 window ID.
    pub fn apps(&self) -> &BTreeMap<XcbWindow, AppEntry> {
        &self.apps
    }

    /// Returns the `"Applications"` root node item if open.
    pub fn apps_root(&self) -> Option<&InputItem> {
        self.apps_root.as_ref()
    }

    /// Returns the selected X11 root window ID.
    pub fn root_window(&self) -> XcbWindow {
        self.root_window
    }

    /// Returns the interned `_NET_CLIENT_LIST` atom (or `0` if unsupported).
    pub fn net_client_list(&self) -> XcbAtom {
        self.net_client_list
    }

    /// Returns the interned `_NET_WM_NAME` atom.
    pub fn net_wm_name(&self) -> XcbAtom {
        self.net_wm_name
    }

    /// Returns whether `close` has been called.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Returns a reference to the underlying XCB connection.
    pub fn connection(&self) -> &C {
        &self.conn
    }

    /// Returns a mutable reference to the underlying XCB connection.
    pub fn connection_mut(&mut self) -> &mut C {
        &mut self.conn
    }
}

impl<C: XcbConnection> Drop for XcbAppsDiscovery<C> {
    fn drop(&mut self) {
        self.close();
    }
}

/// Mirrors `AddDesktop(services_discovery_t *)`.
fn add_desktop(host: &mut ServicesDiscoveryHost) {
    host.add_card(DESKTOP_MRL, DESKTOP_TITLE);
}

/// Mirrors `AddApp(services_discovery_t *, xcb_window_t)`.
fn add_app<C: XcbConnection>(
    conn: &C,
    net_wm_name: XcbAtom,
    host: &mut ServicesDiscoveryHost,
    parent_id: Option<u64>,
    xid: XcbWindow,
) -> AppEntry {
    let mrl = format_window_mrl(xid);
    let name = conn
        .get_property(false, xid, net_wm_name, 0, 0, MAX_WM_NAME_LONG_LEN)
        .map(|reply| ensure_utf8(&reply.value))
        .unwrap_or_else(|| mrl.clone());

    let item = host.new_ext(
        mrl,
        name,
        INPUT_DURATION_INDEFINITE,
        InputItemType::Card,
        true,
    );
    host.add_item(item.clone(), parent_id);
    AppEntry { xid, item }
}

/// Formats an X11 window MRL (`"window://0x%x"`).
pub fn format_window_mrl(xid: XcbWindow) -> String {
    format!("window://0x{xid:x}")
}

/// Mirrors VLC's `strndup` + `EnsureUTF8` sanitization for `_NET_WM_NAME` bytes.
///
/// Stops at the first NUL byte (`0x00`) and replaces invalid UTF-8 bytes with `'?'`.
pub fn ensure_utf8(raw: &[u8]) -> String {
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    let mut bytes = &raw[..end];
    let mut out = String::with_capacity(bytes.len());

    while !bytes.is_empty() {
        match std::str::from_utf8(bytes) {
            Ok(valid) => {
                out.push_str(valid);
                break;
            }
            Err(err) => {
                let valid_len = err.valid_up_to();
                if valid_len > 0 {
                    if let Ok(valid) = std::str::from_utf8(&bytes[..valid_len]) {
                        out.push_str(valid);
                    }
                }
                let bad_len = err.error_len().unwrap_or(bytes.len() - valid_len);
                for _ in 0..bad_len {
                    out.push('?');
                }
                bytes = &bytes[valid_len + bad_len..];
            }
        }
    }
    out
}

/// Parses a `_NET_CLIENT_LIST` `XA_WINDOW` byte buffer (`len / 4` little-endian `u32`s).
pub fn parse_window_list(bytes: &[u8]) -> Vec<XcbWindow> {
    bytes
        .chunks_exact(4)
        .map(|chunk| u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
        .collect()
}

/// Encodes a slice of `XcbWindow` IDs into a `_NET_CLIENT_LIST` property buffer.
pub fn encode_window_list(windows: &[XcbWindow]) -> Vec<u8> {
    let mut out = Vec::with_capacity(windows.len() * 4);
    for &w in windows {
        out.extend_from_slice(&w.to_le_bytes());
    }
    out
}

/// Mirrors `cmpapp(const void *, const void *)` window ID comparator.
pub fn cmp_app_window(a: XcbWindow, b: XcbWindow) -> Ordering {
    a.cmp(&b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_and_open_error_cases() {
        let err_probe = XcbAppsDiscovery::probe(Some(":99"), |_| {
            let mut conn = MockXcbConnection::with_root(1);
            conn.error = true;
            Some(conn)
        });
        assert_eq!(err_probe, ProbeStatus::Continue);

        let ok_probe = XcbAppsDiscovery::probe(Some(":0"), |_| Some(MockXcbConnection::with_root(1)));
        assert_eq!(
            ok_probe,
            ProbeStatus::Added {
                name: "xcb_apps",
                description: "Screen capture",
                category: SdCategory::Devices,
            }
        );

        let bad_screen = XcbAppsDiscovery::open(MockXcbConnection::with_root(1), 2);
        assert!(matches!(bad_screen, Err(VlcError::Generic(_))));
    }

    #[test]
    fn open_without_net_client_list_emits_dialog_and_desktop() {
        let conn = MockXcbConnection::with_root(0x100);
        let sd = XcbAppsDiscovery::open(conn, 0).expect("open should succeed without _NET_CLIENT_LIST");

        assert_eq!(sd.net_client_list(), 0);
        assert_ne!(sd.net_wm_name(), 0);
        assert_eq!(sd.host().dialogs().len(), 1);
        assert_eq!(sd.host().errors().len(), 1);
        assert_eq!(
            sd.connection().event_masks.get(&0x100),
            Some(&XCB_EVENT_MASK_PROPERTY_CHANGE)
        );

        let top_level = sd.host().children_of(None);
        assert_eq!(top_level.len(), 2);
        assert!(top_level.iter().any(|i| i.uri == "screen://" && i.name == "Desktop"));
        assert!(top_level.iter().any(|i| i.name == "Applications" && i.item_type == InputItemType::Node));
    }

    #[test]
    fn update_apps_diffs_adds_keeps_dedups_and_removes() {
        let root = 0x42;
        let mut conn = MockXcbConnection::with_root(root);
        let ncl = conn.define_atom(ATOM_NET_CLIENT_LIST);
        let nwn = conn.define_atom(ATOM_NET_WM_NAME);

        conn.set_property(
            root,
            ncl,
            XA_WINDOW,
            32,
            encode_window_list(&[0x10, 0x20, 0x10]),
        );
        conn.set_property(0x10, nwn, 0, 8, b"Terminal\0ignored".to_vec());
        // 0x20 intentionally lacks _NET_WM_NAME so it falls back to its MRL.

        let mut sd = XcbAppsDiscovery::open(conn, 0).expect("open");
        assert_eq!(sd.apps().len(), 2);
        assert_eq!(sd.apps()[&0x10].item.uri, "window://0x10");
        assert_eq!(sd.apps()[&0x10].item.name, "Terminal");
        assert_eq!(sd.apps()[&0x20].item.uri, "window://0x20");
        assert_eq!(sd.apps()[&0x20].item.name, "window://0x20");

        let keep_id = sd.apps()[&0x10].item.id;

        // Replace 0x20 with 0x30 via PropertyNotify (with SendEvent high bit 0x80 set).
        sd.connection_mut()
            .set_property(root, ncl, XA_WINDOW, 32, encode_window_list(&[0x10, 0x30]));
        sd.connection_mut()
            .set_property(0x30, nwn, 0, 8, vec![b'B', 0xFF, b'x']);
        sd.connection_mut().push_event(XcbEvent::PropertyNotify(
            XcbPropertyNotifyEvent {
                response_type: XCB_PROPERTY_NOTIFY | 0x80,
                window: root,
                atom: ncl,
                state: 0,
            },
        ));

        let processed = sd.process_pending_events();
        assert_eq!(processed, 1);
        assert_eq!(sd.apps().len(), 2);
        assert_eq!(sd.apps()[&0x10].item.id, keep_id);
        assert!(!sd.apps().contains_key(&0x20));
        assert_eq!(sd.apps()[&0x30].item.name, "B?x");

        sd.close();
        assert!(sd.is_closed());
        assert!(sd.apps().is_empty());
        assert!(sd.host().items().values().all(|i| i.uri == DESKTOP_MRL));
    }

    #[test]
    fn helpers_parse_and_sanitize_correctly() {
        assert_eq!(format_window_mrl(0x1a2b), "window://0x1a2b");
        assert_eq!(ensure_utf8(b"hello \xC3\xA9!\0tail"), "hello \u{00e9}!");
        assert_eq!(ensure_utf8(b"bad\x80\xFEend"), "bad??end");
        assert_eq!(parse_window_list(&[1, 0, 0, 0, 2, 0, 0, 0, 99]), vec![1, 2]);
        assert_eq!(cmp_app_window(5, 10), Ordering::Less);
    }
}
