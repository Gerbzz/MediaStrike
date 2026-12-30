//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/win32/win32_dragdrop.cpp`
//! (and its interface header `modules/gui/skins2/win32/win32_dragdrop.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! Implements the Win32 skins2 `IDropTarget` drag-and-drop handler in safe pure
//! Rust, supporting `IUnknown` reference counting, `FORMATETC` / `TYMED_HGLOBAL`
//! clipboard format negotiation (`CFSTR_INETURLW` > `CF_HDROP` > `CF_TEXT`),
//! `DROPFILES` / UTF-16 / ANSI payload decoding, and skins2 drag event
//! dispatching (`EvtDragEnter`, `EvtDragOver`, `EvtDragLeave`, `EvtDragDrop`).

#[allow(unused_imports)]
use crate::prelude::*;

use std::sync::atomic::{AtomicU32, Ordering};

/// Standard COM `HRESULT` success code (`S_OK`).
pub const S_OK: i32 = 0;
/// Standard COM `HRESULT` failure for unsupported interface (`E_NOINTERFACE`).
pub const E_NOINTERFACE: i32 = -2147467262_i32; // 0x80004002
/// Standard COM `HRESULT` generic failure (`E_FAIL`).
pub const E_FAIL: i32 = -2147467259_i32; // 0x80004005

/// Win32 `DATADIR_GET` enumeration direction.
pub const DATADIR_GET: u32 = 1;
/// Win32 `DVASPECT_CONTENT` aspect flag.
pub const DVASPECT_CONTENT: u32 = 1;
/// Win32 `TYMED_HGLOBAL` storage medium flag.
pub const TYMED_HGLOBAL: u32 = 1;

/// Win32 standard ANSI text clipboard format (`CF_TEXT`).
pub const CF_TEXT: u32 = 1;
/// Win32 shell file drop list clipboard format (`CF_HDROP`).
pub const CF_HDROP: u32 = 15;
/// Clipboard format name passed to `RegisterClipboardFormat` for Unicode URLs.
pub const CFSTR_INETURLW: &str = "UniformResourceLocatorW";
/// Default registered clipboard format ID used when no OS clipboard registry is attached.
pub const DEFAULT_CF_INETURLW: u32 = 0xC000;

/// Win32 `DROPEFFECT_NONE`.
pub const DROPEFFECT_NONE: u32 = 0;
/// Win32 `DROPEFFECT_COPY`.
pub const DROPEFFECT_COPY: u32 = 1;
/// Win32 `DROPEFFECT_MOVE`.
pub const DROPEFFECT_MOVE: u32 = 2;
/// Win32 `DROPEFFECT_LINK`.
pub const DROPEFFECT_LINK: u32 = 4;

/// Format name constants matching upstream `preferred[]`.
pub const FORMAT_NAME_INETURLW: &str = "CFSTR_INETURLW";
pub const FORMAT_NAME_HDROP: &str = "CF_HDROP";
pub const FORMAT_NAME_TEXT: &str = "CF_TEXT";

/// COM interface identifier (`GUID` / `IID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

/// `IID_IUnknown` (`{00000000-0000-0000-C000-000000000046}`).
pub const IID_IUNKNOWN: Guid = Guid {
    data1: 0x0000_0000,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

/// `IID_IDropTarget` (`{00000122-0000-0000-C000-000000000046}`).
pub const IID_IDROP_TARGET: Guid = Guid {
    data1: 0x0000_0122,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

/// Win32 `POINTL` screen coordinate pair.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub struct PointL {
    pub x: i32,
    pub y: i32,
}

impl PointL {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// Win32 `FORMATETC` descriptor for clipboard / drag-and-drop data negotiation.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct FormatEtc {
    pub cf_format: u32,
    pub dw_aspect: u32,
    pub lindex: i32,
    pub tymed: u32,
}

impl FormatEtc {
    /// Builds a `FORMATETC` with `DVASPECT_CONTENT`, `lindex = -1`, and `TYMED_HGLOBAL`,
    /// matching upstream `Win32DragDrop::DragEnter` and `Win32DragDrop::Drop`.
    pub const fn hglobal(cf_format: u32) -> Self {
        Self {
            cf_format,
            dw_aspect: DVASPECT_CONTENT,
            lindex: -1,
            tymed: TYMED_HGLOBAL,
        }
    }
}

/// Selected drag-and-drop format (`m_format` in upstream C++).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct DropFormat {
    pub format: u32,
    pub name: &'static str,
}

/// Safe representation of an `STGMEDIUM` `TYMED_HGLOBAL` payload returned by `IDataObject::GetData`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum DropPayload {
    /// `CFSTR_INETURLW`: UTF-16 code units (typically NUL-terminated).
    InetUrlW(Vec<u16>),
    /// `CF_HDROP`: decoded list of UTF-16 wide file paths (analogous to `DragQueryFileW`).
    HDropWide(Vec<Vec<u16>>),
    /// `CF_HDROP`: raw Win32 `DROPFILES` `HGLOBAL` memory block.
    HDropRaw(Vec<u8>),
    /// `CF_TEXT`: ANSI / single-byte NUL-terminated string bytes.
    AnsiText(Vec<u8>),
}

/// Skins2 drag-and-drop event emitted to `GenericWindow::processEvent`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum DragEvent {
    /// `EvtDragEnter` (`"drag:enter"`).
    Enter,
    /// `EvtDragOver` (`"drag:over"`).
    Over { x: i32, y: i32 },
    /// `EvtDragLeave` (`"drag:leave"`).
    Leave,
    /// `EvtDragDrop` (`"drag:drop"`).
    Drop {
        x: i32,
        y: i32,
        files: Vec<String>,
    },
}

impl DragEvent {
    /// Matches `EvtDrag*::getAsString()` from `modules/gui/skins2/events/evt_dragndrop.hpp`.
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Enter => "drag:enter",
            Self::Over { .. } => "drag:over",
            Self::Leave => "drag:leave",
            Self::Drop { .. } => "drag:drop",
        }
    }
}

/// Safe abstraction of `GenericWindow::processEvent(EvtDrag*)`.
pub trait DragDropTargetWindow {
    fn process_drag_event(&mut self, event: DragEvent);
}

/// Simple recording window sink useful for headless integration and tests.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct RecordingWindow {
    pub events: Vec<DragEvent>,
}

impl DragDropTargetWindow for RecordingWindow {
    fn process_drag_event(&mut self, event: DragEvent) {
        self.events.push(event);
    }
}

/// Safe abstraction of Win32 COM `IDataObject` (`LPDATAOBJECT`).
pub trait DataObject {
    /// Mirrors `IDataObject::EnumFormatEtc(direction, &pEnum)`.
    fn enum_format_etc(&self, direction: u32) -> Result<Vec<FormatEtc>, i32>;

    /// Mirrors `IDataObject::QueryGetData(&fmtetc)`, returning `S_OK` if supported.
    fn query_get_data(&self, fmt: &FormatEtc) -> i32;

    /// Mirrors `IDataObject::GetData(&fmtetc, &medium)`.
    fn get_data(&self, fmt: &FormatEtc) -> Result<DropPayload, i32>;
}

/// Converts a UTF-16 slice (stopping at the first NUL code unit, matching `rWide.c_str()`)
/// into a UTF-8 `String`, mirroring `sFromWide` / `FromWide`.
pub fn from_wide(wide: &[u16]) -> String {
    let len = wide.iter().position(|&c| c == 0).unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..len])
}

/// Converts an ANSI/ASCII/UTF-8 byte slice (stopping at the first NUL byte) into a `String`,
/// mirroring `(char*)GlobalLock(...)` conversion for `CF_TEXT`.
pub fn from_ansi(bytes: &[u8]) -> String {
    let len = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    match std::str::from_utf8(&bytes[..len]) {
        Ok(s) => s.to_owned(),
        Err(_) => bytes[..len].iter().map(|&b| b as char).collect(),
    }
}

/// Parses a raw Win32 `DROPFILES` `HGLOBAL` buffer into a list of file paths.
///
/// Layout of Win32 `DROPFILES` (20 bytes):
/// - `0..4`: `pFiles` (`u32` LE byte offset to the file list)
/// - `4..8`: `pt.x` (`i32` LE)
/// - `8..12`: `pt.y` (`i32` LE)
/// - `12..16`: `fNC` (`u32` LE)
/// - `16..20`: `fWide` (`u32` LE; non-zero = UTF-16LE, zero = ANSI)
///
/// The file list is double-NUL-terminated (`\0\0` in ANSI or `0x0000 0x0000` in UTF-16LE).
pub fn parse_hdrop_bytes(raw: &[u8]) -> VlcResult<Vec<String>> {
    const DROPFILES_HEADER_LEN: usize = 20;
    if raw.len() < DROPFILES_HEADER_LEN {
        return Err(VlcError::InvalidArg(
            "CF_HDROP buffer smaller than 20-byte DROPFILES header".to_owned(),
        ));
    }

    let p_files = u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]) as usize;
    let f_wide = u32::from_le_bytes([raw[16], raw[17], raw[18], raw[19]]) != 0;

    if p_files < DROPFILES_HEADER_LEN || p_files > raw.len() {
        return Err(VlcError::InvalidArg(format!(
            "invalid DROPFILES.pFiles offset {p_files} for buffer length {}",
            raw.len()
        )));
    }

    let list_bytes = &raw[p_files..];
    let mut files = Vec::new();

    if f_wide {
        let mut units = Vec::with_capacity(list_bytes.len() / 2);
        for chunk in list_bytes.chunks_exact(2) {
            units.push(u16::from_le_bytes([chunk[0], chunk[1]]));
        }
        let mut start = 0;
        while start < units.len() {
            let rel_end = units[start..].iter().position(|&c| c == 0);
            match rel_end {
                Some(0) => break, // double NUL terminates list
                Some(len) => {
                    files.push(String::from_utf16_lossy(&units[start..start + len]));
                    start += len + 1;
                }
                None => {
                    files.push(String::from_utf16_lossy(&units[start..]));
                    break;
                }
            }
        }
    } else {
        let mut start = 0;
        while start < list_bytes.len() {
            let rel_end = list_bytes[start..].iter().position(|&b| b == 0);
            match rel_end {
                Some(0) => break, // double NUL terminates list
                Some(len) => {
                    files.push(from_ansi(&list_bytes[start..start + len]));
                    start += len + 1;
                }
                None => {
                    files.push(from_ansi(&list_bytes[start..]));
                    break;
                }
            }
        }
    }

    Ok(files)
}

/// Pure-Rust port of `Win32DragDrop` (`modules/gui/skins2/win32/win32_dragdrop.cpp`).
pub struct Win32DragDrop<W: DragDropTargetWindow> {
    references: AtomicU32,
    window: W,
    format: Option<DropFormat>,
    cf_inet_url_w: u32,
    debug_logs: Vec<String>,
}

impl<W: DragDropTargetWindow> Win32DragDrop<W> {
    /// Constructs a new `Win32DragDrop` with `m_references = 1`, `m_format = None`,
    /// and the default `CFSTR_INETURLW` format ID (`DEFAULT_CF_INETURLW`).
    pub fn new(window: W) -> Self {
        Self::with_inet_url_format(window, DEFAULT_CF_INETURLW)
    }

    /// Constructs a new `Win32DragDrop` with an explicit clipboard format ID for
    /// `CFSTR_INETURLW` (corresponding to `RegisterClipboardFormat(CFSTR_INETURLW)`).
    pub fn with_inet_url_format(window: W, cf_inet_url_w: u32) -> Self {
        Self {
            references: AtomicU32::new(1),
            window,
            format: None,
            cf_inet_url_w,
            debug_logs: Vec::new(),
        }
    }

    /// Returns a reference to the target window.
    pub fn window(&self) -> &W {
        &self.window
    }

    /// Returns a mutable reference to the target window.
    pub fn window_mut(&mut self) -> &mut W {
        &mut self.window
    }

    /// Consumes `Win32DragDrop` and returns the inner window.
    pub fn into_window(self) -> W {
        self.window
    }

    /// Returns the current COM reference count (`m_references`).
    pub fn ref_count(&self) -> u32 {
        self.references.load(Ordering::SeqCst)
    }

    /// Returns the currently negotiated clipboard format (`m_format`).
    pub fn selected_format(&self) -> Option<DropFormat> {
        self.format
    }

    /// Returns debug log lines emitted during format negotiation (`msg_Dbg`).
    pub fn debug_logs(&self) -> &[String] {
        &self.debug_logs
    }

    /// Mirrors `Win32DragDrop::QueryInterface(REFIID iid, void **ppv)`.
    ///
    /// Succeeds with the updated reference count if `iid` is `IID_IUNKNOWN` or
    /// `IID_IDROP_TARGET`; otherwise returns `Err(E_NOINTERFACE)`.
    pub fn query_interface(&self, iid: &Guid) -> Result<u32, i32> {
        if *iid == IID_IUNKNOWN || *iid == IID_IDROP_TARGET {
            Ok(self.add_ref())
        } else {
            Err(E_NOINTERFACE)
        }
    }

    /// Mirrors `Win32DragDrop::AddRef()`, returning the incremented reference count.
    pub fn add_ref(&self) -> u32 {
        self.references.fetch_add(1, Ordering::SeqCst).saturating_add(1)
    }

    /// Mirrors `Win32DragDrop::Release()`, decrementing the reference count and
    /// returning the new count (`0` when the last reference is released).
    pub fn release(&self) -> u32 {
        let prev = self.references.load(Ordering::SeqCst);
        if prev == 0 {
            return 0;
        }
        let mut current = prev;
        loop {
            let next = current - 1;
            match self.references.compare_exchange_weak(
                current,
                next,
                Ordering::SeqCst,
                Ordering::SeqCst,
            ) {
                Ok(_) => return next,
                Err(actual) => {
                    if actual == 0 {
                        return 0;
                    }
                    current = actual;
                }
            }
        }
    }

    /// Mirrors `Win32DragDrop::DragEnter(pDataObj, grfKeyState, pt, pdwEffect)`.
    pub fn drag_enter(
        &mut self,
        data_obj: &dyn DataObject,
        _grf_key_state: u32,
        _pt: PointL,
        pdw_effect: &mut u32,
    ) -> i32 {
        // Enumerate all data formats of TYMED_HGLOBAL medium type offered by the source.
        let mut formats = Vec::new();
        if let Ok(enumerated) = data_obj.enum_format_etc(DATADIR_GET) {
            for fe in enumerated {
                if fe.tymed == TYMED_HGLOBAL {
                    formats.push(fe.cf_format);
                }
            }
        }

        // Preferred formats sorted by priority order.
        let preferred = [
            DropFormat {
                format: self.cf_inet_url_w,
                name: FORMAT_NAME_INETURLW,
            },
            DropFormat {
                format: CF_HDROP,
                name: FORMAT_NAME_HDROP,
            },
            DropFormat {
                format: CF_TEXT,
                name: FORMAT_NAME_TEXT,
            },
        ];

        // Select the highest-priority format offered by the source.
        self.format = None;
        for candidate in preferred {
            if candidate.format != 0 && formats.contains(&candidate.format) {
                self.format = Some(candidate);
                self.debug_logs.push(format!(
                    "drag&drop selected format: {}",
                    candidate.name
                ));
                break;
            }
        }

        // Verify the drag source can provide the selected format.
        let selected_cf = self.format.map_or(0, |f| f.format);
        let fmtetc = FormatEtc::hglobal(selected_cf);
        if selected_cf != 0 && data_obj.query_get_data(&fmtetc) == S_OK {
            *pdw_effect = DROPEFFECT_COPY;
        } else {
            *pdw_effect = DROPEFFECT_NONE;
        }

        // Transmit DragEnter event.
        self.window.process_drag_event(DragEvent::Enter);
        S_OK
    }

    /// Mirrors `Win32DragDrop::DragOver(grfKeyState, pt, pdwEffect)`.
    pub fn drag_over(
        &mut self,
        _grf_key_state: u32,
        pt: PointL,
        pdw_effect: &mut u32,
    ) -> i32 {
        self.window
            .process_drag_event(DragEvent::Over { x: pt.x, y: pt.y });
        *pdw_effect = DROPEFFECT_COPY;
        S_OK
    }

    /// Mirrors `Win32DragDrop::DragLeave()`.
    pub fn drag_leave(&mut self) -> i32 {
        self.window.process_drag_event(DragEvent::Leave);
        S_OK
    }

    /// Mirrors `Win32DragDrop::Drop(pDataObj, grfKeyState, pt, pdwEffect)`.
    ///
    /// Named `on_drop` to avoid colliding with `std::ops::Drop::drop`.
    pub fn on_drop(
        &mut self,
        data_obj: &dyn DataObject,
        _grf_key_state: u32,
        pt: PointL,
        pdw_effect: &mut u32,
    ) -> i32 {
        let Some(selected) = self.format else {
            *pdw_effect = DROPEFFECT_NONE;
            return S_OK;
        };

        let fmtetc = FormatEtc::hglobal(selected.format);
        let Ok(payload) = data_obj.get_data(&fmtetc) else {
            *pdw_effect = DROPEFFECT_NONE;
            return S_OK;
        };

        let files = match Self::extract_files(selected, payload) {
            Ok(list) => list,
            Err(_) => {
                *pdw_effect = DROPEFFECT_NONE;
                return S_OK;
            }
        };

        self.window.process_drag_event(DragEvent::Drop {
            x: pt.x,
            y: pt.y,
            files,
        });
        *pdw_effect = DROPEFFECT_COPY;
        S_OK
    }

    fn extract_files(selected: DropFormat, payload: DropPayload) -> VlcResult<Vec<String>> {
        if selected.name == FORMAT_NAME_INETURLW {
            return match payload {
                DropPayload::InetUrlW(wide) => Ok(vec![from_wide(&wide)]),
                _ => Err(VlcError::InvalidArg(
                    "expected UTF-16 payload for CFSTR_INETURLW".to_owned(),
                )),
            };
        }

        if selected.format == CF_HDROP {
            return match payload {
                DropPayload::HDropWide(paths) => {
                    Ok(paths.into_iter().map(|w| from_wide(&w)).collect())
                }
                DropPayload::HDropRaw(raw) => parse_hdrop_bytes(&raw),
                _ => Err(VlcError::InvalidArg(
                    "expected HDROP payload for CF_HDROP".to_owned(),
                )),
            };
        }

        if selected.format == CF_TEXT {
            return match payload {
                DropPayload::AnsiText(bytes) => Ok(vec![from_ansi(&bytes)]),
                _ => Err(VlcError::InvalidArg(
                    "expected ANSI byte payload for CF_TEXT".to_owned(),
                )),
            };
        }

        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockDataObject {
        formats: Vec<FormatEtc>,
        query_status: i32,
        payload: Option<DropPayload>,
    }

    impl DataObject for MockDataObject {
        fn enum_format_etc(&self, direction: u32) -> Result<Vec<FormatEtc>, i32> {
            if direction == DATADIR_GET {
                Ok(self.formats.clone())
            } else {
                Err(E_FAIL)
            }
        }

        fn query_get_data(&self, fmt: &FormatEtc) -> i32 {
            if self.query_status != S_OK {
                return self.query_status;
            }
            if self.formats.iter().any(|f| {
                f.cf_format == fmt.cf_format && (f.tymed & fmt.tymed) != 0
            }) {
                S_OK
            } else {
                E_FAIL
            }
        }

        fn get_data(&self, fmt: &FormatEtc) -> Result<DropPayload, i32> {
            if self.query_get_data(fmt) != S_OK {
                return Err(E_FAIL);
            }
            self.payload.clone().ok_or(E_FAIL)
        }
    }

    #[test]
    fn test_com_refcount_and_query_interface() {
        let dd = Win32DragDrop::new(RecordingWindow::default());
        assert_eq!(dd.ref_count(), 1);
        assert_eq!(dd.query_interface(&IID_IUNKNOWN), Ok(2));
        assert_eq!(dd.query_interface(&IID_IDROP_TARGET), Ok(3));
        assert_eq!(dd.ref_count(), 3);

        let unknown_iid = Guid {
            data1: 0x1234_5678,
            data2: 0,
            data3: 0,
            data4: [0; 8],
        };
        assert_eq!(dd.query_interface(&unknown_iid), Err(E_NOINTERFACE));
        assert_eq!(dd.ref_count(), 3);

        assert_eq!(dd.release(), 2);
        assert_eq!(dd.release(), 1);
        assert_eq!(dd.release(), 0);
        assert_eq!(dd.release(), 0);
    }

    #[test]
    fn test_drag_enter_format_priority_and_query_fallback() {
        let mut dd = Win32DragDrop::new(RecordingWindow::default());
        let data_obj = MockDataObject {
            formats: vec![
                // Non-HGLOBAL should be ignored even if it is CFSTR_INETURLW
                FormatEtc {
                    cf_format: DEFAULT_CF_INETURLW,
                    dw_aspect: DVASPECT_CONTENT,
                    lindex: -1,
                    tymed: 2, // TYMED_FILE
                },
                FormatEtc::hglobal(CF_TEXT),
                FormatEtc::hglobal(CF_HDROP),
            ],
            query_status: S_OK,
            payload: None,
        };

        let mut effect = DROPEFFECT_NONE;
        let hr = dd.drag_enter(&data_obj, 0, PointL::new(10, 20), &mut effect);
        assert_eq!(hr, S_OK);
        assert_eq!(effect, DROPEFFECT_COPY);
        assert_eq!(
            dd.selected_format(),
            Some(DropFormat {
                format: CF_HDROP,
                name: FORMAT_NAME_HDROP,
            })
        );
        assert_eq!(dd.debug_logs(), &["drag&drop selected format: CF_HDROP"]);
        assert_eq!(dd.window().events, vec![DragEvent::Enter]);

        // If QueryGetData fails, effect must be DROPEFFECT_NONE.
        let failing_query = MockDataObject {
            formats: vec![FormatEtc::hglobal(CF_TEXT)],
            query_status: E_FAIL,
            payload: None,
        };
        let mut effect2 = DROPEFFECT_COPY;
        assert_eq!(
            dd.drag_enter(&failing_query, 0, PointL::default(), &mut effect2),
            S_OK
        );
        assert_eq!(effect2, DROPEFFECT_NONE);
    }

    #[test]
    fn test_drag_over_leave_and_drop_inet_url_and_text() {
        let mut dd = Win32DragDrop::with_inet_url_format(RecordingWindow::default(), 0xC123);
        let url_wide: Vec<u16> = "https://videolan.org/vlc\0extra"
            .encode_utf16()
            .collect();
        let url_obj = MockDataObject {
            formats: vec![
                FormatEtc::hglobal(CF_HDROP),
                FormatEtc::hglobal(0xC123),
            ],
            query_status: S_OK,
            payload: Some(DropPayload::InetUrlW(url_wide)),
        };

        let mut effect = 0;
        assert_eq!(dd.drag_enter(&url_obj, 0, PointL::new(0, 0), &mut effect), S_OK);
        assert_eq!(effect, DROPEFFECT_COPY);

        effect = 0;
        assert_eq!(dd.drag_over(0, PointL::new(120, 45), &mut effect), S_OK);
        assert_eq!(effect, DROPEFFECT_COPY);

        effect = 0;
        assert_eq!(dd.on_drop(&url_obj, 0, PointL::new(125, 50), &mut effect), S_OK);
        assert_eq!(effect, DROPEFFECT_COPY);

        assert_eq!(dd.drag_leave(), S_OK);

        assert_eq!(
            dd.window().events,
            vec![
                DragEvent::Enter,
                DragEvent::Over { x: 120, y: 45 },
                DragEvent::Drop {
                    x: 125,
                    y: 50,
                    files: vec!["https://videolan.org/vlc".to_owned()],
                },
                DragEvent::Leave,
            ]
        );
        assert_eq!(dd.window().events[2].as_str(), "drag:drop");

        // CF_TEXT drop with GetData failure returns S_OK + DROPEFFECT_NONE
        let mut dd_text = Win32DragDrop::new(RecordingWindow::default());
        let text_obj = MockDataObject {
            formats: vec![FormatEtc::hglobal(CF_TEXT)],
            query_status: S_OK,
            payload: None,
        };
        assert_eq!(dd_text.drag_enter(&text_obj, 0, PointL::default(), &mut effect), S_OK);
        assert_eq!(dd_text.on_drop(&text_obj, 0, PointL::default(), &mut effect), S_OK);
        assert_eq!(effect, DROPEFFECT_NONE);
        assert_eq!(dd_text.window().events, vec![DragEvent::Enter]);
    }

    #[test]
    fn test_drop_hdrop_wide_and_raw_dropfiles_parsing() {
        // Build a valid 20-byte DROPFILES header with fWide = 1 and two UTF-16LE paths.
        let mut raw = Vec::new();
        raw.extend_from_slice(&20u32.to_le_bytes()); // pFiles
        raw.extend_from_slice(&0i32.to_le_bytes()); // pt.x
        raw.extend_from_slice(&0i32.to_le_bytes()); // pt.y
        raw.extend_from_slice(&0u32.to_le_bytes()); // fNC
        raw.extend_from_slice(&1u32.to_le_bytes()); // fWide = TRUE
        for unit in "C:\\Media\\clip1.mkv\0D:\\Audio\\track2.flac\0\0".encode_utf16() {
            raw.extend_from_slice(&unit.to_le_bytes());
        }

        let mut dd = Win32DragDrop::new(RecordingWindow::default());
        let hdrop_obj = MockDataObject {
            formats: vec![FormatEtc::hglobal(CF_HDROP)],
            query_status: S_OK,
            payload: Some(DropPayload::HDropRaw(raw)),
        };

        let mut effect = 0;
        assert_eq!(dd.drag_enter(&hdrop_obj, 0, PointL::default(), &mut effect), S_OK);
        assert_eq!(dd.on_drop(&hdrop_obj, 0, PointL::new(3, 4), &mut effect), S_OK);
        assert_eq!(effect, DROPEFFECT_COPY);
        assert_eq!(
            dd.window().events,
            vec![
                DragEvent::Enter,
                DragEvent::Drop {
                    x: 3,
                    y: 4,
                    files: vec![
                        "C:\\Media\\clip1.mkv".to_owned(),
                        "D:\\Audio\\track2.flac".to_owned(),
                    ],
                },
            ]
        );

        // Truncated header returns InvalidArg error.
        assert!(parse_hdrop_bytes(&[0u8; 10]).is_err());
    }
}
