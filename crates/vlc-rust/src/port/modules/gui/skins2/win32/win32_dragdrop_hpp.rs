//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/win32/win32_dragdrop.hpp`.
//!
//! Upstream source: `modules/gui/skins2/win32/win32_dragdrop.hpp`
//! Copyright (C) 2003 the VideoLAN team
//! Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//!
//! License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC provenance).

use std::sync::atomic::{AtomicI32, Ordering};

use crate::prelude::*;

/// Win32 COM `HRESULT` status codes used by `IUnknown` and `IDropTarget`.
pub type HResult = i32;

/// Operation completed successfully (`S_OK`).
pub const S_OK: HResult = 0;
/// No such interface supported (`E_NOINTERFACE`).
pub const E_NOINTERFACE: HResult = 0x8000_4002_u32 as i32;
/// Unspecified failure (`E_FAIL`).
pub const E_FAIL: HResult = 0x8000_4005_u32 as i32;
/// One or more arguments are invalid (`E_INVALIDARG`).
pub const E_INVALIDARG: HResult = 0x8007_0057_u32 as i32;

/// Clipboard / drag-and-drop `DROPEFFECT` bitmask values.
pub const DROPEFFECT_NONE: u32 = 0;
pub const DROPEFFECT_COPY: u32 = 1;
pub const DROPEFFECT_MOVE: u32 = 2;
pub const DROPEFFECT_LINK: u32 = 4;
pub const DROPEFFECT_SCROLL: u32 = 0x8000_0000;

/// Standard Win32 clipboard format identifiers (`CF_*`).
pub const CF_TEXT: u32 = 1;
pub const CF_HDROP: u32 = 15;
/// Registered clipboard format ID used to represent `CFSTR_INETURLW` (`"UniformResourceLocatorW"`).
pub const CF_INETURLW_DEFAULT: u32 = 0xC001;
/// Clipboard format name for wide-character Internet URLs (`CFSTR_INETURLW`).
pub const CFSTR_INETURLW_NAME: &str = "UniformResourceLocatorW";

/// OLE `TYMED` storage medium flags.
pub const TYMED_HGLOBAL: u32 = 1;
/// OLE `DVASPECT` aspect flags.
pub const DVASPECT_CONTENT: u32 = 1;
/// OLE `DATADIR` enumeration direction flags.
pub const DATADIR_GET: u32 = 1;

/// Win32 `POINTL` screen coordinate pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PointL {
    pub x: i32,
    pub y: i32,
}

impl PointL {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// Pure-Rust representation of a COM `GUID` / `IID` (`REFIID`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InterfaceId {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl InterfaceId {
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }
}

/// `IID_IUnknown` (`{00000000-0000-0000-C000-000000000046}`).
pub const IID_IUNKNOWN: InterfaceId = InterfaceId::new(
    0x0000_0000,
    0x0000,
    0x0000,
    [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
);

/// `IID_IDropTarget` (`{00000122-0000-0000-C000-000000000046}`).
pub const IID_IDROP_TARGET: InterfaceId = InterfaceId::new(
    0x0000_0122,
    0x0000,
    0x0000,
    [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
);

/// Pure-Rust equivalent of Win32 `FORMATETC`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatEtc {
    pub cf_format: u32,
    pub dw_aspect: u32,
    pub lindex: i32,
    pub tymed: u32,
}

impl FormatEtc {
    /// Creates a `FORMATETC` descriptor targeting `TYMED_HGLOBAL` content.
    pub const fn hglobal(cf_format: u32) -> Self {
        Self {
            cf_format,
            dw_aspect: DVASPECT_CONTENT,
            lindex: -1,
            tymed: TYMED_HGLOBAL,
        }
    }
}

/// Format descriptor mirroring `Win32DragDrop::m_format` (`UINT format; const char* name;`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DragDropFormat {
    pub format: u32,
    pub name: Option<&'static str>,
}

impl DragDropFormat {
    pub const fn empty() -> Self {
        Self {
            format: 0,
            name: None,
        }
    }

    pub const fn new(format: u32, name: &'static str) -> Self {
        Self {
            format,
            name: Some(name),
        }
    }

    pub const fn is_valid(self) -> bool {
        self.format != 0 && self.name.is_some()
    }
}

/// Extracted payload returned by a `DropDataObject` (`STGMEDIUM` / `HGLOBAL` contents).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DropPayload {
    /// Single URL string (`CFSTR_INETURLW`).
    InetUrl(String),
    /// List of dropped filesystem paths (`CF_HDROP`).
    FileDrop(Vec<String>),
    /// Plain ANSI/UTF-8 text item (`CF_TEXT`).
    Text(String),
}

impl DropPayload {
    /// Converts the payload into the list of media URIs/paths passed to `EvtDragDrop`.
    pub fn into_items(self) -> Vec<String> {
        match self {
            Self::InetUrl(url) => vec![url],
            Self::FileDrop(files) => files,
            Self::Text(text) => vec![text],
        }
    }
}

/// Safe abstraction over COM `IDataObject` (`LPDATAOBJECT`).
pub trait DropDataObject {
    /// Enumerates offered formats for the given direction (typically `DATADIR_GET`).
    fn enum_format_etc(&self, direction: u32) -> Result<Vec<FormatEtc>, HResult>;

    /// Queries whether the data object can render the requested `FormatEtc`.
    fn query_get_data(&self, format_etc: &FormatEtc) -> HResult;

    /// Retrieves the data payload corresponding to `format_etc`.
    fn get_data(&self, format_etc: &FormatEtc) -> Result<DropPayload, HResult>;
}

/// Drag-and-drop events forwarded to the associated `GenericWindow` (`m_pWin`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkinDragDropEvent {
    DragEnter {
        timestamp: VlcTick,
    },
    DragOver {
        x: i32,
        y: i32,
        timestamp: VlcTick,
    },
    DragLeave {
        timestamp: VlcTick,
    },
    Drop {
        x: i32,
        y: i32,
        items: Vec<String>,
        timestamp: VlcTick,
    },
}

/// Receiver trait representing `GenericWindow* m_pWin` event processing.
pub trait GenericWindowSink {
    fn process_drag_event(&mut self, event: SkinDragDropEvent);
}

/// Simple in-memory `GenericWindowSink` useful for headless testing and inspection.
#[derive(Debug, Default)]
pub struct RecordingWindowSink {
    pub events: Vec<SkinDragDropEvent>,
}

impl RecordingWindowSink {
    pub fn new() -> Self {
        Self::default()
    }
}

impl GenericWindowSink for RecordingWindowSink {
    fn process_drag_event(&mut self, event: SkinDragDropEvent) {
        self.events.push(event);
    }
}

/// COM `IUnknown` contract declared on `Win32DragDrop`.
pub trait IUnknown {
    fn query_interface(&self, riid: InterfaceId) -> Result<InterfaceId, HResult>;
    fn add_ref(&self) -> u32;
    fn release(&self) -> u32;
}

/// COM `IDropTarget` contract declared on `Win32DragDrop`.
pub trait IDropTarget: IUnknown {
    fn drag_enter(
        &mut self,
        data_obj: &dyn DropDataObject,
        key_state: u32,
        pt: PointL,
    ) -> Result<u32, HResult>;

    fn drag_over(&mut self, key_state: u32, pt: PointL) -> Result<u32, HResult>;

    fn drag_leave(&mut self) -> Result<(), HResult>;

    fn on_drop(
        &mut self,
        data_obj: &dyn DropDataObject,
        key_state: u32,
        pt: PointL,
    ) -> Result<u32, HResult>;
}

/// Pure-Rust port of `Win32DragDrop` (`class Win32DragDrop: public SkinObject, public IDropTarget`).
pub struct Win32DragDrop<W: GenericWindowSink = RecordingWindowSink> {
    /// Owning interface identifier (`intf_thread_t *pIntf` in `SkinObject`).
    intf_id: u64,
    /// Internal COM reference counter (`LONG m_references`, initialized to 1).
    references: AtomicI32,
    /// Associated skin window (`GenericWindow* m_pWin`).
    window: W,
    /// Selected clipboard format for the active drag-and-drop sequence (`m_format`).
    format: DragDropFormat,
    /// Clipboard format ID registered for `CFSTR_INETURLW`.
    inet_url_format_id: u32,
}

impl<W: GenericWindowSink> Win32DragDrop<W> {
    /// Constructs a new `Win32DragDrop` target (`Win32DragDrop( intf_thread_t *pIntf, GenericWindow* pWin )`).
    pub fn new(intf_id: u64, window: W) -> Self {
        Self::with_inet_url_format(intf_id, window, CF_INETURLW_DEFAULT)
    }

    /// Constructs a `Win32DragDrop` instance with an explicit registered `CFSTR_INETURLW` format ID.
    pub fn with_inet_url_format(intf_id: u64, window: W, inet_url_format_id: u32) -> Self {
        Self {
            intf_id,
            references: AtomicI32::new(1),
            window,
            format: DragDropFormat::empty(),
            inet_url_format_id,
        }
    }

    /// Returns the associated `intf_thread_t` identifier (`SkinObject::getIntf()`).
    pub const fn intf_id(&self) -> u64 {
        self.intf_id
    }

    /// Returns the current COM reference count.
    pub fn ref_count(&self) -> i32 {
        self.references.load(Ordering::Acquire)
    }

    /// Returns the currently negotiated drag-and-drop format (`m_format`).
    pub const fn current_format(&self) -> DragDropFormat {
        self.format
    }

    /// Returns a shared reference to the associated window sink (`m_pWin`).
    pub const fn window(&self) -> &W {
        &self.window
    }

    /// Returns a mutable reference to the associated window sink (`m_pWin`).
    pub fn window_mut(&mut self) -> &mut W {
        &mut self.window
    }

    /// Converts an `HResult`-returning operation into a standard `VlcResult`.
    pub fn hresult_to_vlc(hr: HResult) -> VlcResult<()> {
        match hr {
            S_OK => Ok(()),
            E_NOINTERFACE => Err(VlcError::Unsupported(
                "COM interface not supported (E_NOINTERFACE)".to_owned(),
            )),
            E_INVALIDARG => Err(VlcError::InvalidArg(
                "invalid drag-and-drop argument (E_INVALIDARG)".to_owned(),
            )),
            other => Err(VlcError::Generic(format!(
                "Win32 drag-and-drop COM error 0x{:08x}",
                other as u32
            ))),
        }
    }

    fn preferred_formats(&self) -> [DragDropFormat; 3] {
        [
            DragDropFormat::new(self.inet_url_format_id, "CFSTR_INETURLW"),
            DragDropFormat::new(CF_HDROP, "CF_HDROP"),
            DragDropFormat::new(CF_TEXT, "CF_TEXT"),
        ]
    }
}

impl<W: GenericWindowSink> IUnknown for Win32DragDrop<W> {
    fn query_interface(&self, riid: InterfaceId) -> Result<InterfaceId, HResult> {
        if riid == IID_IUNKNOWN || riid == IID_IDROP_TARGET {
            self.add_ref();
            Ok(riid)
        } else {
            Err(E_NOINTERFACE)
        }
    }

    fn add_ref(&self) -> u32 {
        let prev = self.references.fetch_add(1, Ordering::AcqRel);
        (prev + 1).max(0) as u32
    }

    fn release(&self) -> u32 {
        let prev = self.references.fetch_sub(1, Ordering::AcqRel);
        (prev - 1).max(0) as u32
    }
}

impl<W: GenericWindowSink> IDropTarget for Win32DragDrop<W> {
    fn drag_enter(
        &mut self,
        data_obj: &dyn DropDataObject,
        _key_state: u32,
        _pt: PointL,
    ) -> Result<u32, HResult> {
        let mut offered_hglobal_formats = Vec::new();
        if let Ok(entries) = data_obj.enum_format_etc(DATADIR_GET) {
            for fe in entries {
                if (fe.tymed & TYMED_HGLOBAL) != 0 {
                    offered_hglobal_formats.push(fe.cf_format);
                }
            }
        }

        self.format = DragDropFormat::empty();
        for candidate in self.preferred_formats() {
            if offered_hglobal_formats.contains(&candidate.format) {
                self.format = candidate;
                break;
            }
        }

        let fmtetc = FormatEtc::hglobal(self.format.format);
        let effect = if self.format.is_valid() && data_obj.query_get_data(&fmtetc) == S_OK {
            DROPEFFECT_COPY
        } else {
            DROPEFFECT_NONE
        };

        self.window.process_drag_event(SkinDragDropEvent::DragEnter {
            timestamp: VLC_TICK_INVALID,
        });

        Ok(effect)
    }

    fn drag_over(&mut self, _key_state: u32, pt: PointL) -> Result<u32, HResult> {
        self.window.process_drag_event(SkinDragDropEvent::DragOver {
            x: pt.x,
            y: pt.y,
            timestamp: VLC_TICK_INVALID,
        });
        Ok(DROPEFFECT_COPY)
    }

    fn drag_leave(&mut self) -> Result<(), HResult> {
        self.window.process_drag_event(SkinDragDropEvent::DragLeave {
            timestamp: VLC_TICK_INVALID,
        });
        Ok(())
    }

    fn on_drop(
        &mut self,
        data_obj: &dyn DropDataObject,
        _key_state: u32,
        pt: PointL,
    ) -> Result<u32, HResult> {
        let fmtetc = FormatEtc::hglobal(self.format.format);
        let payload = match data_obj.get_data(&fmtetc) {
            Ok(data) => data,
            Err(_) => return Ok(DROPEFFECT_NONE),
        };

        let items = match (self.format.name, payload) {
            (Some("CFSTR_INETURLW"), DropPayload::InetUrl(url)) => vec![url],
            (_, DropPayload::FileDrop(files)) if self.format.format == CF_HDROP => files,
            (_, DropPayload::Text(text)) if self.format.format == CF_TEXT => vec![text],
            (_, other) => other.into_items(),
        };

        self.window.process_drag_event(SkinDragDropEvent::Drop {
            x: pt.x,
            y: pt.y,
            items,
            timestamp: VLC_TICK_INVALID,
        });

        Ok(DROPEFFECT_COPY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockDataObject {
        formats: Vec<FormatEtc>,
        payload: Option<(u32, DropPayload)>,
    }

    impl DropDataObject for MockDataObject {
        fn enum_format_etc(&self, direction: u32) -> Result<Vec<FormatEtc>, HResult> {
            if direction != DATADIR_GET {
                return Err(E_INVALIDARG);
            }
            Ok(self.formats.clone())
        }

        fn query_get_data(&self, format_etc: &FormatEtc) -> HResult {
            let found = self.formats.iter().any(|f| {
                f.cf_format == format_etc.cf_format && (f.tymed & format_etc.tymed) != 0
            });
            if found { S_OK } else { E_FAIL }
        }

        fn get_data(&self, format_etc: &FormatEtc) -> Result<DropPayload, HResult> {
            match &self.payload {
                Some((fmt, payload)) if *fmt == format_etc.cf_format => Ok(payload.clone()),
                _ => Err(E_FAIL),
            }
        }
    }

    #[test]
    fn iunknown_refcounting_and_query_interface() {
        let target = Win32DragDrop::new(42, RecordingWindowSink::new());
        assert_eq!(target.ref_count(), 1);
        assert_eq!(target.intf_id(), 42);

        assert_eq!(target.query_interface(IID_IDROP_TARGET), Ok(IID_IDROP_TARGET));
        assert_eq!(target.ref_count(), 2);

        assert_eq!(target.query_interface(IID_IUNKNOWN), Ok(IID_IUNKNOWN));
        assert_eq!(target.ref_count(), 3);

        let unknown_iid = InterfaceId::new(0x1234_5678, 0, 0, [0; 8]);
        assert_eq!(target.query_interface(unknown_iid), Err(E_NOINTERFACE));
        assert_eq!(target.ref_count(), 3);

        assert_eq!(target.release(), 2);
        assert_eq!(target.release(), 1);
        assert_eq!(target.release(), 0);
    }

    #[test]
    fn drag_enter_selects_preferred_format_and_drops_items() {
        let mut target = Win32DragDrop::new(7, RecordingWindowSink::new());
        let data_obj = MockDataObject {
            formats: vec![
                FormatEtc::hglobal(CF_TEXT),
                FormatEtc::hglobal(CF_HDROP),
                FormatEtc::hglobal(CF_INETURLW_DEFAULT),
            ],
            payload: Some((
                CF_INETURLW_DEFAULT,
                DropPayload::InetUrl("https://www.videolan.org/".to_owned()),
            )),
        };

        let effect = target
            .drag_enter(&data_obj, 0, PointL::new(10, 20))
            .expect("drag_enter should succeed");
        assert_eq!(effect, DROPEFFECT_COPY);
        assert_eq!(
            target.current_format(),
            DragDropFormat::new(CF_INETURLW_DEFAULT, "CFSTR_INETURLW")
        );

        let over_effect = target
            .drag_over(0, PointL::new(15, 25))
            .expect("drag_over should succeed");
        assert_eq!(over_effect, DROPEFFECT_COPY);

        let drop_effect = target
            .on_drop(&data_obj, 0, PointL::new(15, 25))
            .expect("drop should succeed");
        assert_eq!(drop_effect, DROPEFFECT_COPY);

        assert_eq!(
            target.window().events,
            vec![
                SkinDragDropEvent::DragEnter {
                    timestamp: VLC_TICK_INVALID
                },
                SkinDragDropEvent::DragOver {
                    x: 15,
                    y: 25,
                    timestamp: VLC_TICK_INVALID
                },
                SkinDragDropEvent::Drop {
                    x: 15,
                    y: 25,
                    items: vec!["https://www.videolan.org/".to_owned()],
                    timestamp: VLC_TICK_INVALID
                },
            ]
        );
    }

    #[test]
    fn drag_enter_returns_none_for_unsupported_format_and_handles_leave() {
        let mut target = Win32DragDrop::new(9, RecordingWindowSink::new());
        let unsupported = MockDataObject {
            formats: vec![FormatEtc {
                cf_format: 9999,
                dw_aspect: DVASPECT_CONTENT,
                lindex: -1,
                tymed: TYMED_HGLOBAL,
            }],
            payload: None,
        };

        let effect = target
            .drag_enter(&unsupported, 0, PointL::default())
            .expect("drag_enter should succeed even when format is unsupported");
        assert_eq!(effect, DROPEFFECT_NONE);
        assert!(!target.current_format().is_valid());

        assert_eq!(target.drag_leave(), Ok(()));
        assert_eq!(
            target.on_drop(&unsupported, 0, PointL::default()),
            Ok(DROPEFFECT_NONE)
        );
        assert!(Win32DragDrop::<RecordingWindowSink>::hresult_to_vlc(S_OK).is_ok());
        assert!(Win32DragDrop::<RecordingWindowSink>::hresult_to_vlc(E_NOINTERFACE).is_err());
    }
}
