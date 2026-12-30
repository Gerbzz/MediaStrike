//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/x11/x11_dragdrop.cpp`
//! (and its companion header `modules/gui/skins2/x11/x11_dragdrop.hpp`).
//!
//! Upstream copyright & license:
//! Copyright (C) 2003 the VideoLAN team
//! Authors: Cyril Deguet, Olivier Teulière
//! Licensed under the GNU General Public License as published by the Free
//! Software Foundation; either version 2 of the License, or (at your option)
//! any later version (`GPL-2.0-or-later`).

use crate::prelude::*;
use std::collections::HashMap;

/// X11 `Window` identifier.
pub type Window = u64;

/// X11 `Atom` identifier.
pub type Atom = u64;

/// X11 `Time` timestamp.
pub type Time = u64;

/// X11 `ClientMessage` 5-element `long` payload (`X11DragDrop::ldata_t`).
pub type LData = [i64; 5];

/// X11 `None` sentinel atom / resource ID.
pub const NONE_ATOM: Atom = 0;

/// X11 predefined `XA_ATOM` property type.
pub const XA_ATOM: Atom = 4;

/// X11 `AnyPropertyType` sentinel.
pub const ANY_PROPERTY_TYPE: Atom = 0;

/// X11 `ClientMessage` event type identifier.
pub const CLIENT_MESSAGE: i32 = 33;

/// Maximum 32-bit length passed to `XGetWindowProperty` in `x11_dragdrop.cpp`.
pub const XDND_MAX_PROP_LENGTH: u64 = 65_536;

/// Well-known X11 / XDND atom names used by `X11DragDrop`.
pub const ATOM_XDND_TYPE_LIST: &str = "XdndTypeList";
pub const ATOM_XDND_ACTION_COPY: &str = "XdndActionCopy";
pub const ATOM_XDND_STATUS: &str = "XdndStatus";
pub const ATOM_XDND_SELECTION: &str = "XdndSelection";
pub const ATOM_XDND_FINISHED: &str = "XdndFinished";
pub const ATOM_VLC_SELECTION: &str = "VLC_SELECTION";

/// Accepted drag-and-drop MIME/target formats sorted by preference.
pub const PREFERRED_FORMATS: [&str; 5] = [
    "text/uri-list",
    "text/plain;charset=utf-8",
    "text/plain",
    "UTF8_STRING",
    "STRING",
];

/// Pure-Rust representation of an X11 `XClientMessageEvent`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XClientMessageEvent {
    pub event_type: i32,
    pub window: Window,
    pub message_type: Atom,
    pub format: i32,
    pub data: LData,
}

impl XClientMessageEvent {
    pub const fn new_32(window: Window, message_type: Atom, data: LData) -> Self {
        Self {
            event_type: CLIENT_MESSAGE,
            window,
            message_type,
            format: 32,
            data,
        }
    }
}

/// Drag-and-drop events forwarded to `GenericWindow::processEvent`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DragDropEvent {
    DragEnter,
    DragOver { x: i32, y: i32 },
    DragLeave,
    DragDrop { x: i32, y: i32, files: Vec<String> },
}

/// Sink receiving skins2 drag-and-drop events (analogous to `GenericWindow`).
pub trait DragDropEventSink {
    fn process_event(&mut self, event: DragDropEvent);
}

/// Simple event sink that records emitted `DragDropEvent`s in order.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct RecordingEventSink {
    pub events: Vec<DragDropEvent>,
}

impl RecordingEventSink {
    pub fn new() -> Self {
        Self::default()
    }
}

impl DragDropEventSink for RecordingEventSink {
    fn process_event(&mut self, event: DragDropEvent) {
        self.events.push(event);
    }
}

/// Abstraction over the X11 display / Xlib primitives used by `X11DragDrop`.
pub trait X11DndBackend {
    fn intern_atom(&mut self, name: &str, only_if_exists: bool) -> Atom;
    fn get_atom_name(&self, atom: Atom) -> Option<String>;
    fn get_window_property_atoms(
        &self,
        window: Window,
        property: Atom,
        long_offset: u64,
        long_length: u64,
        delete: bool,
        req_type: Atom,
    ) -> VlcResult<Vec<Atom>>;
    fn get_window_property_bytes(
        &mut self,
        window: Window,
        property: Atom,
        long_offset: u64,
        long_length: u64,
        delete: bool,
        req_type: Atom,
    ) -> VlcResult<Option<Vec<u8>>>;
    fn send_client_message(
        &mut self,
        window: Window,
        propagate: bool,
        event_mask: i64,
        event: &XClientMessageEvent,
    );
    fn convert_selection(
        &mut self,
        selection: Atom,
        target: Atom,
        property: Atom,
        requestor: Window,
        time: Time,
    );
}

/// Recorded `XConvertSelection` request for verification and headless use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectionConversionRequest {
    pub selection: Atom,
    pub target: Atom,
    pub property: Atom,
    pub requestor: Window,
    pub time: Time,
}

/// In-memory pure-Rust X11 XDND backend modeling atoms, window properties,
/// outgoing client messages, and selection conversions.
#[derive(Debug, Clone)]
pub struct InMemoryX11DndBackend {
    next_atom: Atom,
    atoms_by_name: HashMap<String, Atom>,
    names_by_atom: HashMap<Atom, String>,
    atom_props: HashMap<(Window, Atom), Vec<Atom>>,
    byte_props: HashMap<(Window, Atom), Vec<u8>>,
    pub sent_messages: Vec<(Window, bool, i64, XClientMessageEvent)>,
    pub selection_requests: Vec<SelectionConversionRequest>,
}

impl Default for InMemoryX11DndBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl InMemoryX11DndBackend {
    pub fn new() -> Self {
        Self {
            next_atom: 100,
            atoms_by_name: HashMap::new(),
            names_by_atom: HashMap::new(),
            atom_props: HashMap::new(),
            byte_props: HashMap::new(),
            sent_messages: Vec::new(),
            selection_requests: Vec::new(),
        }
    }

    pub fn set_window_property_atoms(&mut self, window: Window, property: Atom, atoms: Vec<Atom>) {
        self.atom_props.insert((window, property), atoms);
    }

    pub fn set_window_property_bytes(&mut self, window: Window, property: Atom, bytes: Vec<u8>) {
        self.byte_props.insert((window, property), bytes);
    }
}

impl X11DndBackend for InMemoryX11DndBackend {
    fn intern_atom(&mut self, name: &str, only_if_exists: bool) -> Atom {
        if let Some(&atom) = self.atoms_by_name.get(name) {
            return atom;
        }
        if only_if_exists {
            return NONE_ATOM;
        }
        let atom = self.next_atom;
        self.next_atom = self.next_atom.saturating_add(1);
        self.atoms_by_name.insert(name.to_owned(), atom);
        self.names_by_atom.insert(atom, name.to_owned());
        atom
    }

    fn get_atom_name(&self, atom: Atom) -> Option<String> {
        self.names_by_atom.get(&atom).cloned()
    }

    fn get_window_property_atoms(
        &self,
        window: Window,
        property: Atom,
        _long_offset: u64,
        _long_length: u64,
        _delete: bool,
        _req_type: Atom,
    ) -> VlcResult<Vec<Atom>> {
        self.atom_props
            .get(&(window, property))
            .cloned()
            .ok_or_else(|| {
                VlcError::NotFound(format!(
                    "atom property {property} not found on window {window}"
                ))
            })
    }

    fn get_window_property_bytes(
        &mut self,
        window: Window,
        property: Atom,
        _long_offset: u64,
        _long_length: u64,
        delete: bool,
        _req_type: Atom,
    ) -> VlcResult<Option<Vec<u8>>> {
        let data = if delete {
            self.byte_props.remove(&(window, property))
        } else {
            self.byte_props.get(&(window, property)).cloned()
        };
        Ok(data)
    }

    fn send_client_message(
        &mut self,
        window: Window,
        propagate: bool,
        event_mask: i64,
        event: &XClientMessageEvent,
    ) {
        self.sent_messages
            .push((window, propagate, event_mask, event.clone()));
    }

    fn convert_selection(
        &mut self,
        selection: Atom,
        target: Atom,
        property: Atom,
        requestor: Window,
        time: Time,
    ) {
        self.selection_requests.push(SelectionConversionRequest {
            selection,
            target,
            property,
            requestor,
            time,
        });
    }
}

/// Parses an XDND selection buffer (e.g. `text/uri-list`) into URI strings,
/// preserving the filtering logic from `X11DragDrop::dndSelectionNotify`:
/// splits on `\r\n` / `\n`, skips empty entries, and keeps entries containing `"://"`.
pub fn parse_uri_list_bytes(raw: &[u8]) -> Vec<String> {
    let nul_pos = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    let text = String::from_utf8_lossy(&raw[..nul_pos]);
    parse_uri_list_str(&text)
}

/// Parses a UTF-8 XDND selection string into URI entries containing `"://"`.
pub fn parse_uri_list_str(text: &str) -> Vec<String> {
    let mut files = Vec::new();
    for raw_line in text.split('\n') {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        if !line.is_empty() && line.contains("://") {
            files.push(line.to_owned());
        }
    }
    files
}

/// X11 XDND protocol handler for a VLC skins2 window (`X11DragDrop`).
#[derive(Debug, Clone)]
pub struct X11DragDrop {
    wnd: Window,
    play_on_drop: bool,
    target: Atom,
    x_pos: i32,
    y_pos: i32,
    debug_logs: Vec<String>,
}

impl X11DragDrop {
    /// Creates a new `X11DragDrop` handler bound to `win`.
    pub fn new(win: Window, play_on_drop: bool) -> Self {
        Self {
            wnd: win,
            play_on_drop,
            target: NONE_ATOM,
            x_pos: -1,
            y_pos: -1,
            debug_logs: Vec::new(),
        }
    }

    pub fn window(&self) -> Window {
        self.wnd
    }

    pub fn play_on_drop(&self) -> bool {
        self.play_on_drop
    }

    pub fn target(&self) -> Atom {
        self.target
    }

    pub fn x_pos(&self) -> i32 {
        self.x_pos
    }

    pub fn y_pos(&self) -> i32 {
        self.y_pos
    }

    pub fn debug_logs(&self) -> &[String] {
        &self.debug_logs
    }

    /// Handles `XdndEnter` (`X11DragDrop::dndEnter`).
    pub fn dnd_enter(
        &mut self,
        backend: &mut dyn X11DndBackend,
        sink: &mut dyn DragDropEventSink,
        data: LData,
    ) -> VlcResult<()> {
        let src = data[0] as Window;
        let _version = data[1] >> 24;
        self.x_pos = -1;
        self.y_pos = -1;

        let mut data_types = Vec::new();
        if (data[1] & 1) != 0 {
            let type_list_atom = backend.intern_atom(ATOM_XDND_TYPE_LIST, false);
            let atom_list = match backend.get_window_property_atoms(
                src,
                type_list_atom,
                0,
                XDND_MAX_PROP_LENGTH,
                false,
                XA_ATOM,
            ) {
                Ok(atoms) => atoms,
                Err(_) => return Ok(()),
            };
            for atom in atom_list {
                if let Some(name) = backend.get_atom_name(atom) {
                    data_types.push(name);
                }
            }
        } else {
            for &raw_atom in &data[2..5] {
                if raw_atom as Atom != NONE_ATOM {
                    if let Some(name) = backend.get_atom_name(raw_atom as Atom) {
                        data_types.push(name);
                    }
                }
            }
        }

        for dt in &data_types {
            self.debug_logs.push(format!("D&D data type: {dt}"));
        }

        self.target = NONE_ATOM;
        for preferred in PREFERRED_FORMATS {
            if let Some(matched) = data_types.iter().find(|dt| dt.as_str() == preferred) {
                self.target = backend.intern_atom(matched, false);
                self.debug_logs.push(format!("Selected type: {matched}"));
                break;
            }
        }

        sink.process_event(DragDropEvent::DragEnter);
        Ok(())
    }

    /// Handles `XdndPosition` (`X11DragDrop::dndPosition`).
    pub fn dnd_position(
        &mut self,
        backend: &mut dyn X11DndBackend,
        sink: &mut dyn DragDropEventSink,
        data: LData,
    ) {
        let src = data[0] as Window;
        self.x_pos = (data[2] >> 16) as i32;
        self.y_pos = (data[2] & 0xffff) as i32;
        let _time = data[3] as Time;
        let _action = data[4] as Atom;

        let action_atom = backend.intern_atom(ATOM_XDND_ACTION_COPY, false);
        let type_atom = backend.intern_atom(ATOM_XDND_STATUS, false);

        let accept = if self.target != NONE_ATOM { 1 } else { 0 };
        let event = XClientMessageEvent::new_32(
            src,
            type_atom,
            [self.wnd as i64, accept, 0, 0, action_atom as i64],
        );

        backend.send_client_message(src, false, 0, &event);
        sink.process_event(DragDropEvent::DragOver {
            x: self.x_pos,
            y: self.y_pos,
        });
    }

    /// Handles `XdndLeave` (`X11DragDrop::dndLeave`).
    pub fn dnd_leave(&mut self, sink: &mut dyn DragDropEventSink, _data: LData) {
        self.target = NONE_ATOM;
        sink.process_event(DragDropEvent::DragLeave);
    }

    /// Handles `XdndDrop` (`X11DragDrop::dndDrop`).
    pub fn dnd_drop(&mut self, backend: &mut dyn X11DndBackend, data: LData) {
        let src = data[0] as Window;
        let time = data[2] as Time;

        let selection_atom = backend.intern_atom(ATOM_XDND_SELECTION, false);
        let prop_atom = backend.intern_atom(ATOM_VLC_SELECTION, false);
        backend.convert_selection(selection_atom, self.target, prop_atom, self.wnd, time);

        let action_atom = backend.intern_atom(ATOM_XDND_ACTION_COPY, false);
        let type_atom = backend.intern_atom(ATOM_XDND_FINISHED, false);
        let event = XClientMessageEvent::new_32(
            src,
            type_atom,
            [self.wnd as i64, 1, action_atom as i64, 0, 0],
        );
        backend.send_client_message(src, false, 0, &event);
    }

    /// Handles `SelectionNotify` (`X11DragDrop::dndSelectionNotify`).
    pub fn dnd_selection_notify(
        &mut self,
        backend: &mut dyn X11DndBackend,
        sink: &mut dyn DragDropEventSink,
    ) -> VlcResult<()> {
        let prop_atom = backend.intern_atom(ATOM_VLC_SELECTION, false);
        let buffer = backend.get_window_property_bytes(
            self.wnd,
            prop_atom,
            0,
            XDND_MAX_PROP_LENGTH,
            true,
            ANY_PROPERTY_TYPE,
        )?;

        if let Some(bytes) = buffer {
            let files = parse_uri_list_bytes(&bytes);
            let nul_pos = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
            let raw_text = String::from_utf8_lossy(&bytes[..nul_pos]);
            self.debug_logs
                .push(format!("buffer received: {raw_text}"));

            sink.process_event(DragDropEvent::DragDrop {
                x: self.x_pos,
                y: self.y_pos,
                files,
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_type_negotiation_prefers_uri_list_and_resets_coords() {
        let mut backend = InMemoryX11DndBackend::new();
        let mut sink = RecordingEventSink::new();
        let atom_plain = backend.intern_atom("text/plain", false);
        let atom_uri = backend.intern_atom("text/uri-list", false);
        let atom_utf8 = backend.intern_atom("UTF8_STRING", false);

        let mut dnd = X11DragDrop::new(0x1234, true);
        let src_win: Window = 0x9999;
        // bit 0 == 0 -> up to 3 inline atoms in data[2..5]
        let enter_data: LData = [
            src_win as i64,
            5 << 24,
            atom_plain as i64,
            atom_utf8 as i64,
            atom_uri as i64,
        ];

        dnd.dnd_enter(&mut backend, &mut sink, enter_data).unwrap();
        assert_eq!(dnd.target(), atom_uri);
        assert_eq!(dnd.x_pos(), -1);
        assert_eq!(dnd.y_pos(), -1);
        assert_eq!(sink.events, vec![DragDropEvent::DragEnter]);
    }

    #[test]
    fn extended_type_list_and_unsupported_types_reject_in_position() {
        let mut backend = InMemoryX11DndBackend::new();
        let mut sink = RecordingEventSink::new();
        let type_list_atom = backend.intern_atom(ATOM_XDND_TYPE_LIST, false);
        let atom_png = backend.intern_atom("image/png", false);
        let atom_html = backend.intern_atom("text/html", false);

        let src_win: Window = 0x2000;
        backend.set_window_property_atoms(src_win, type_list_atom, vec![atom_png, atom_html]);

        let mut dnd = X11DragDrop::new(0x1000, false);
        let enter_data: LData = [src_win as i64, (5 << 24) | 1, 0, 0, 0];
        dnd.dnd_enter(&mut backend, &mut sink, enter_data).unwrap();
        assert_eq!(dnd.target(), NONE_ATOM);

        let packed_xy = (320i64 << 16) | 240i64;
        dnd.dnd_position(&mut backend, &mut sink, [src_win as i64, 0, packed_xy, 42, 0]);

        assert_eq!(dnd.x_pos(), 320);
        assert_eq!(dnd.y_pos(), 240);
        assert_eq!(backend.sent_messages.len(), 1);
        let (target_win, propagate, mask, msg) = &backend.sent_messages[0];
        assert_eq!(*target_win, src_win);
        assert!(!propagate);
        assert_eq!(*mask, 0);
        assert_eq!(msg.data[0], 0x1000);
        assert_eq!(msg.data[1], 0); // rejected because m_target == None
        assert_eq!(
            sink.events,
            vec![
                DragDropEvent::DragEnter,
                DragDropEvent::DragOver { x: 320, y: 240 },
            ]
        );
    }

    #[test]
    fn full_drop_and_selection_notify_parses_uris_and_deletes_property() {
        let mut backend = InMemoryX11DndBackend::new();
        let mut sink = RecordingEventSink::new();
        let atom_uri = backend.intern_atom("text/uri-list", false);
        let prop_atom = backend.intern_atom(ATOM_VLC_SELECTION, false);
        let src_win: Window = 0x5555;
        let dst_win: Window = 0x7777;

        let mut dnd = X11DragDrop::new(dst_win, true);
        dnd.dnd_enter(
            &mut backend,
            &mut sink,
            [src_win as i64, 5 << 24, atom_uri as i64, 0, 0],
        )
        .unwrap();
        dnd.dnd_position(
            &mut backend,
            &mut sink,
            [src_win as i64, 0, (100 << 16) | 200, 10, 0],
        );
        dnd.dnd_drop(&mut backend, [src_win as i64, 0, 12345, 0, 0]);

        assert_eq!(backend.selection_requests.len(), 1);
        assert_eq!(backend.selection_requests[0].target, atom_uri);
        assert_eq!(backend.selection_requests[0].property, prop_atom);
        assert_eq!(backend.selection_requests[0].requestor, dst_win);
        assert_eq!(backend.selection_requests[0].time, 12345);

        let finish_msg = &backend.sent_messages[1].3;
        assert_eq!(finish_msg.data[0], dst_win as i64);
        assert_eq!(finish_msg.data[1], 1);

        backend.set_window_property_bytes(
            dst_win,
            prop_atom,
            b"file:///media/a.mp4\r\nignored-no-scheme\r\nhttp://localhost/b.mkv\n\0".to_vec(),
        );
        dnd.dnd_selection_notify(&mut backend, &mut sink).unwrap();

        assert_eq!(
            sink.events.last(),
            Some(&DragDropEvent::DragDrop {
                x: 100,
                y: 200,
                files: vec![
                    "file:///media/a.mp4".to_owned(),
                    "http://localhost/b.mkv".to_owned(),
                ],
            })
        );

        // Property must be deleted on read (`delete = true` in XGetWindowProperty).
        let second_read = backend
            .get_window_property_bytes(dst_win, prop_atom, 0, XDND_MAX_PROP_LENGTH, false, 0)
            .unwrap();
        assert_eq!(second_read, None);
    }

    #[test]
    fn leave_clears_target_and_emits_drag_leave() {
        let mut backend = InMemoryX11DndBackend::new();
        let mut sink = RecordingEventSink::new();
        let atom_str = backend.intern_atom("STRING", false);
        let mut dnd = X11DragDrop::new(0x42, false);

        dnd.dnd_enter(
            &mut backend,
            &mut sink,
            [0x11, 5 << 24, atom_str as i64, 0, 0],
        )
        .unwrap();
        assert_eq!(dnd.target(), atom_str);

        dnd.dnd_leave(&mut sink, [0; 5]);
        assert_eq!(dnd.target(), NONE_ATOM);
        assert_eq!(
            sink.events,
            vec![DragDropEvent::DragEnter, DragDropEvent::DragLeave]
        );
    }
}
