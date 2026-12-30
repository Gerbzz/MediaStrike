//! Pure-Rust port of `videolan/vlc` header `modules/access/dtv/en50221.h`
//! (EN 50221 Common Interface / CAM public interface).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/access/dtv/en50221.h`
//! - Copyright (C) 1998-2010 VLC authors and VideoLAN
//! - Authors: Johan Bilien <jobi@via.ecp.fr>, Jean-Paul Saman,
//!   Christopher Ross <chris@tebibyte.org>, Christophe Massiot <massiot@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   also compatible with GPL-2.0-or-later in MediaStrike.

use std::fmt;

use crate::prelude::*;

/// Standard VLC numeric success code (`VLC_SUCCESS`).
pub const VLC_SUCCESS: i32 = 0;

/// Standard VLC numeric generic error code (`VLC_EGENERIC`).
pub const VLC_EGENERIC: i32 = -1;

/// Maximum number of concurrent CA PMT programs tracked by a CAM session.
pub const EN50221_MAX_PROGRAMS: usize = 24;

/// Two-level stringification helper mirroring `#define UGLY_KLUDGE(z) #z`.
#[allow(unused_macros)]
macro_rules! ugly_kludge {
    ($z:tt) => {
        stringify!($z)
    };
}

/// Two-level token stringification macro mirroring `#define STRINGIFY(z) UGLY_KLUDGE(z)`.
#[allow(unused_macros)]
macro_rules! stringify_macro {
    ($z:tt) => {
        ugly_kludge!($z)
    };
}

/// Lightweight parent VLC object descriptor mirroring `vlc_object_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcObjectRef {
    pub object_name: String,
    pub verbose: bool,
}

impl VlcObjectRef {
    /// Creates a new object reference with the given name.
    pub fn new(object_name: impl Into<String>) -> Self {
        Self {
            object_name: object_name.into(),
            verbose: false,
        }
    }
}

/// Elementary stream entry within a CA PMT (`en50221_capmt_es_info_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct En50221CapmtEsInfo {
    pub stream_type: u8,
    pub es_pid: u16,
    pub descriptors: Vec<u8>,
}

impl En50221CapmtEsInfo {
    /// Creates a new elementary stream CA PMT entry.
    pub fn new(stream_type: u8, es_pid: u16) -> Self {
        Self {
            stream_type,
            es_pid,
            descriptors: Vec::new(),
        }
    }

    /// Appends a CA descriptor (`tag = 0x09`) payload to this elementary stream.
    pub fn add_ca_descriptor(&mut self, data: &[u8]) -> VlcResult<()> {
        append_ca_descriptor(&mut self.descriptors, data)
    }
}

/// Conditional Access Program Map Table descriptor (`struct en50221_capmt_info_s` /
/// `en50221_capmt_info_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct En50221CapmtInfo {
    pub version: u8,
    pub program_number: u16,
    pub program_descriptors: Vec<u8>,
    pub es: Vec<En50221CapmtEsInfo>,
}

/// C-compatible type alias for [`En50221CapmtInfo`].
#[allow(non_camel_case_types)]
pub type en50221_capmt_info_t = En50221CapmtInfo;

impl En50221CapmtInfo {
    /// Creates a new CA PMT descriptor for the given table version and program number.
    pub fn new(version: u8, program_number: u16) -> Self {
        Self {
            version,
            program_number,
            program_descriptors: Vec::new(),
            es: Vec::new(),
        }
    }

    /// Appends a program-level CA descriptor (`tag = 0x09`) payload.
    pub fn add_ca_descriptor(&mut self, data: &[u8]) -> VlcResult<()> {
        append_ca_descriptor(&mut self.program_descriptors, data)
    }

    /// Appends an elementary stream entry and returns a mutable reference to it.
    pub fn add_es(&mut self, stream_type: u8, es_pid: u16) -> &mut En50221CapmtEsInfo {
        self.es.push(En50221CapmtEsInfo::new(stream_type, es_pid));
        let idx = self.es.len() - 1;
        &mut self.es[idx]
    }
}

fn append_ca_descriptor(target: &mut Vec<u8>, data: &[u8]) -> VlcResult<()> {
    let len = u8::try_from(data.len()).map_err(|_| {
        VlcError::InvalidArg("CA descriptor payload exceeds 255 bytes".to_string())
    })?;
    target.reserve(2 + data.len());
    target.push(0x09);
    target.push(len);
    target.extend_from_slice(data);
    Ok(())
}

/// Lifecycle state of an EN 50221 CAM handle.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CamState {
    Initialized,
    Polling,
    Closed,
}

impl fmt::Display for CamState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Initialized => write!(f, "initialized"),
            Self::Polling => write!(f, "polling"),
            Self::Closed => write!(f, "closed"),
        }
    }
}

/// EN 50221 Conditional Access Module instance (`struct cam` / `cam_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cam {
    object_name: String,
    fd: i32,
    state: CamState,
    poll_count: u64,
    capmts: Vec<En50221CapmtInfo>,
}

/// C-compatible type alias for [`Cam`].
#[allow(non_camel_case_types)]
pub type cam_t = Cam;

impl Cam {
    /// Initializes a CAM instance for the provided VLC object and file descriptor.
    ///
    /// Mirrors `en50221_Init(vlc_object_t *, int fd)`.
    pub fn init(obj: &VlcObjectRef, fd: i32) -> VlcResult<Self> {
        if fd < 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid CAM file descriptor: {fd}"
            )));
        }
        Ok(Self {
            object_name: obj.object_name.clone(),
            fd,
            state: CamState::Initialized,
            poll_count: 0,
            capmts: Vec::new(),
        })
    }

    /// Returns the underlying device descriptor associated with this CAM.
    pub const fn fd(&self) -> i32 {
        self.fd
    }

    /// Returns the current CAM lifecycle state.
    pub const fn state(&self) -> CamState {
        self.state
    }

    /// Returns the number of completed poll cycles.
    pub const fn poll_count(&self) -> u64 {
        self.poll_count
    }

    /// Returns the active CA PMT entries currently registered on this CAM.
    pub fn capmts(&self) -> &[En50221CapmtInfo] {
        &self.capmts
    }

    /// Performs one non-blocking CAM poll step.
    ///
    /// Mirrors `en50221_Poll(cam_t *)`.
    pub fn poll(&mut self) {
        if self.state == CamState::Closed {
            return;
        }
        self.state = CamState::Polling;
        self.poll_count = self.poll_count.saturating_add(1);
    }

    /// Registers or updates a CA PMT entry on this CAM.
    ///
    /// Returns [`VlcError::InvalidArg`] if the CAM is already closed or if the
    /// program table has reached [`EN50221_MAX_PROGRAMS`] for a new program.
    pub fn set_capmt_checked(&mut self, info: &En50221CapmtInfo) -> VlcResult<()> {
        if self.state == CamState::Closed {
            return Err(VlcError::InvalidArg("CAM is closed".to_string()));
        }
        if let Some(existing) = self
            .capmts
            .iter_mut()
            .find(|entry| entry.program_number == info.program_number)
        {
            *existing = info.clone();
            return Ok(());
        }
        if self.capmts.len() >= EN50221_MAX_PROGRAMS {
            return Err(VlcError::Generic(format!(
                "maximum CA PMT program limit ({EN50221_MAX_PROGRAMS}) reached"
            )));
        }
        self.capmts.push(info.clone());
        Ok(())
    }

    /// Registers or updates a CA PMT entry, returning [`VLC_SUCCESS`] or [`VLC_EGENERIC`].
    ///
    /// Mirrors `en50221_SetCAPMT(cam_t *, const en50221_capmt_info_t *)`.
    pub fn set_capmt(&mut self, info: &En50221CapmtInfo) -> i32 {
        match self.set_capmt_checked(info) {
            Ok(()) => VLC_SUCCESS,
            Err(_) => VLC_EGENERIC,
        }
    }

    /// Formats a status summary string for the CAM, optionally filtered by `req`.
    ///
    /// Mirrors `en50221_Status(cam_t *, char *req)`.
    pub fn status(&self, req: Option<&str>) -> String {
        let query = req.map(str::trim).unwrap_or("");
        match query {
            "capmt" => {
                if self.capmts.is_empty() {
                    return "CAM CA PMT: none\n".to_string();
                }
                let mut out = String::from("CAM CA PMT programs:\n");
                for entry in &self.capmts {
                    out.push_str(&format!(
                        "  program={} version={} es_count={} desc_bytes={}\n",
                        entry.program_number,
                        entry.version,
                        entry.es.len(),
                        entry.program_descriptors.len()
                    ));
                }
                out
            }
            "macro" => format!("STRINGIFY={}\n", stringify_macro!(en50221)),
            _ => format!(
                "CAM object='{}' fd={} state={} polls={} programs={}\n",
                self.object_name,
                self.fd,
                self.state,
                self.poll_count,
                self.capmts.len()
            ),
        }
    }

    /// Closes the CAM session and clears registered CA PMT entries.
    ///
    /// Mirrors `en50221_End(cam_t *)`.
    pub fn end(&mut self) {
        self.state = CamState::Closed;
        self.capmts.clear();
        self.fd = -1;
    }
}

/// Initializes a CAM instance (`en50221_Init`).
#[allow(non_snake_case)]
pub fn en50221_Init(obj: &VlcObjectRef, fd: i32) -> VlcResult<Cam> {
    Cam::init(obj, fd)
}

/// Idiomatic Rust alias for [`en50221_Init`].
pub fn en50221_init(obj: &VlcObjectRef, fd: i32) -> VlcResult<Cam> {
    Cam::init(obj, fd)
}

/// Polls a CAM instance (`en50221_Poll`).
#[allow(non_snake_case)]
pub fn en50221_Poll(cam: &mut Cam) {
    cam.poll();
}

/// Idiomatic Rust alias for [`en50221_Poll`].
pub fn en50221_poll(cam: &mut Cam) {
    cam.poll();
}

/// Sets or updates a CA PMT on a CAM instance (`en50221_SetCAPMT`).
#[allow(non_snake_case)]
pub fn en50221_SetCAPMT(cam: &mut Cam, info: &En50221CapmtInfo) -> i32 {
    cam.set_capmt(info)
}

/// Idiomatic Rust alias for [`en50221_SetCAPMT`].
pub fn en50221_set_capmt(cam: &mut Cam, info: &En50221CapmtInfo) -> i32 {
    cam.set_capmt(info)
}

/// Returns a CAM status string (`en50221_Status`).
#[allow(non_snake_case)]
pub fn en50221_Status(cam: &Cam, req: Option<&str>) -> String {
    cam.status(req)
}

/// Idiomatic Rust alias for [`en50221_Status`].
pub fn en50221_status(cam: &Cam, req: Option<&str>) -> String {
    cam.status(req)
}

/// Tears down a CAM instance (`en50221_End`).
#[allow(non_snake_case)]
pub fn en50221_End(cam: &mut Cam) {
    cam.end();
}

/// Idiomatic Rust alias for [`en50221_End`].
pub fn en50221_end(cam: &mut Cam) {
    cam.end();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_validates_fd_and_lifecycle_transitions() {
        let obj = VlcObjectRef::new("dtv-cam");
        assert!(matches!(
            en50221_Init(&obj, -1),
            Err(VlcError::InvalidArg(_))
        ));

        let mut cam = en50221_Init(&obj, 7).expect("valid fd should initialize CAM");
        assert_eq!(cam.fd(), 7);
        assert_eq!(cam.state(), CamState::Initialized);
        assert_eq!(cam.poll_count(), 0);

        en50221_Poll(&mut cam);
        assert_eq!(cam.state(), CamState::Polling);
        assert_eq!(cam.poll_count(), 1);

        en50221_End(&mut cam);
        assert_eq!(cam.state(), CamState::Closed);
        assert_eq!(cam.fd(), -1);
        en50221_Poll(&mut cam);
        assert_eq!(cam.poll_count(), 1);
    }

    #[test]
    fn set_capmt_updates_existing_program_and_rejects_when_closed() {
        let obj = VlcObjectRef::new("dtv-cam");
        let mut cam = en50221_init(&obj, 3).expect("init");

        let mut pmt1 = En50221CapmtInfo::new(1, 101);
        pmt1.add_ca_descriptor(&[0x01, 0x02]).expect("ca desc");
        pmt1.add_es(0x1b, 0x0100)
            .add_ca_descriptor(&[0x03, 0x04])
            .expect("es ca desc");
        assert_eq!(en50221_SetCAPMT(&mut cam, &pmt1), VLC_SUCCESS);
        assert_eq!(cam.capmts().len(), 1);

        let pmt1_v2 = En50221CapmtInfo::new(2, 101);
        assert_eq!(en50221_SetCAPMT(&mut cam, &pmt1_v2), VLC_SUCCESS);
        assert_eq!(cam.capmts().len(), 1);
        assert_eq!(cam.capmts()[0].version, 2);

        en50221_End(&mut cam);
        assert_eq!(en50221_SetCAPMT(&mut cam, &pmt1_v2), VLC_EGENERIC);
    }

    #[test]
    fn status_formats_summary_capmt_and_stringify_macro() {
        let obj = VlcObjectRef::new("ca0");
        let mut cam = en50221_init(&obj, 5).expect("init");
        let pmt = En50221CapmtInfo::new(4, 2002);
        assert_eq!(en50221_set_capmt(&mut cam, &pmt), VLC_SUCCESS);

        let summary = en50221_Status(&cam, None);
        assert!(summary.contains("object='ca0'"));
        assert!(summary.contains("fd=5"));
        assert!(summary.contains("programs=1"));

        let capmt_view = en50221_status(&cam, Some("capmt"));
        assert!(capmt_view.contains("program=2002 version=4"));

        let macro_view = en50221_status(&cam, Some("macro"));
        assert_eq!(macro_view, "STRINGIFY=en50221\n");
    }

    #[test]
    fn capmt_enforces_program_limit() {
        let obj = VlcObjectRef::new("ca-limit");
        let mut cam = en50221_init(&obj, 9).expect("init");

        for prog in 1..=(EN50221_MAX_PROGRAMS as u16) {
            let pmt = En50221CapmtInfo::new(1, prog);
            assert_eq!(en50221_SetCAPMT(&mut cam, &pmt), VLC_SUCCESS);
        }
        assert_eq!(cam.capmts().len(), EN50221_MAX_PROGRAMS);

        let overflow = En50221CapmtInfo::new(1, 9999);
        assert_eq!(en50221_SetCAPMT(&mut cam, &overflow), VLC_EGENERIC);
    }
}
