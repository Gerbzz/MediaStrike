//! Pure-Rust port of `videolan/vlc` `modules/access/dvb/dvb.h`.
//!
//! Upstream file: `modules/access/dvb/dvb.h` (functions and types to control a DVB card
//! under Linux with v4l2 / Linux DVB API).
//!
//! Provenance: Ported from `videolan/vlc`, licensed under the GNU Lesser General Public
//! License v2.1 or later (LGPL-2.1-or-later).

use std::collections::HashMap;

use crate::prelude::*;

/// Maximum number of concurrent demux filters (`MAX_DEMUX`).
pub const MAX_DEMUX: usize = 256;

/// Size of an MPEG-2 Transport Stream packet in bytes (`TS_PACKET_SIZE`).
pub const TS_PACKET_SIZE: usize = 188;

/// Maximum valid 13-bit MPEG-TS Packet Identifier (`0x1FFF`).
pub const MAX_TS_PID: i32 = 0x1FFF;

/// Base demux PES filter type for Video stream 0 (`VIDEO0_TYPE`).
pub const VIDEO0_TYPE: i32 = 1;
/// Base demux PES filter type for Audio stream 0 (`AUDIO0_TYPE`).
pub const AUDIO0_TYPE: i32 = 2;
/// Base demux PES filter type for Teletext stream 0 (`TELETEXT0_TYPE`).
pub const TELETEXT0_TYPE: i32 = 3;
/// Base demux PES filter type for Subtitle stream 0 (`SUBTITLE0_TYPE`).
pub const SUBTITLE0_TYPE: i32 = 4;
/// Base demux PES filter type for PCR stream 0 (`PCR0_TYPE`).
pub const PCR0_TYPE: i32 = 5;
/// Stride between consecutive stream filter groups (`TYPE_INTERVAL`).
pub const TYPE_INTERVAL: i32 = 5;
/// Demux filter type for other / section / raw TS PIDs (`OTHER_TYPE`).
pub const OTHER_TYPE: i32 = 21;

/// Number of indexed stream slots before `OTHER_TYPE` (`(OTHER_TYPE - 1) / TYPE_INTERVAL`).
const MAX_INDEXED_SLOTS: usize = ((OTHER_TYPE - 1) / TYPE_INTERVAL) as usize;

/// Typed representation of the DVB demux PES filter categories defined in `dvb.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DvbPesType {
    /// Video elementary stream (`VIDEO0_TYPE` + `index * TYPE_INTERVAL`).
    Video,
    /// Audio elementary stream (`AUDIO0_TYPE` + `index * TYPE_INTERVAL`).
    Audio,
    /// Teletext elementary stream (`TELETEXT0_TYPE` + `index * TYPE_INTERVAL`).
    Teletext,
    /// Subtitle elementary stream (`SUBTITLE0_TYPE` + `index * TYPE_INTERVAL`).
    Subtitle,
    /// Program Clock Reference (`PCR0_TYPE` + `index * TYPE_INTERVAL`).
    Pcr,
    /// Generic / other stream (`OTHER_TYPE`).
    Other,
}

impl DvbPesType {
    /// Returns the base raw type constant (`VIDEO0_TYPE` .. `OTHER_TYPE`).
    pub const fn base_raw(self) -> i32 {
        match self {
            Self::Video => VIDEO0_TYPE,
            Self::Audio => AUDIO0_TYPE,
            Self::Teletext => TELETEXT0_TYPE,
            Self::Subtitle => SUBTITLE0_TYPE,
            Self::Pcr => PCR0_TYPE,
            Self::Other => OTHER_TYPE,
        }
    }

    /// Encodes a `(DvbPesType, stream_index)` pair into the raw `i_type` integer.
    pub fn to_raw(self, index: usize) -> VlcResult<i32> {
        match self {
            Self::Other => {
                if index == 0 {
                    Ok(OTHER_TYPE)
                } else {
                    Err(VlcError::InvalidArg(format!(
                        "OTHER_TYPE does not support stream index {index}"
                    )))
                }
            }
            _ => {
                if index >= MAX_INDEXED_SLOTS {
                    return Err(VlcError::InvalidArg(format!(
                        "stream index {index} exceeds maximum {MAX_INDEXED_SLOTS}"
                    )));
                }
                Ok(self.base_raw() + (index as i32) * TYPE_INTERVAL)
            }
        }
    }

    /// Decodes a raw `i_type` integer into `(DvbPesType, stream_index)`.
    pub fn from_raw(raw: i32) -> VlcResult<(Self, usize)> {
        if raw == OTHER_TYPE {
            return Ok((Self::Other, 0));
        }
        if raw < VIDEO0_TYPE || raw >= OTHER_TYPE {
            return Err(VlcError::InvalidArg(format!("invalid DVB filter type: {raw}")));
        }
        let zero_based = raw - VIDEO0_TYPE;
        let index = (zero_based / TYPE_INTERVAL) as usize;
        let kind = match (zero_based % TYPE_INTERVAL) + VIDEO0_TYPE {
            VIDEO0_TYPE => Self::Video,
            AUDIO0_TYPE => Self::Audio,
            TELETEXT0_TYPE => Self::Teletext,
            SUBTITLE0_TYPE => Self::Subtitle,
            PCR0_TYPE => Self::Pcr,
            _ => unreachable!("modulo TYPE_INTERVAL is always in 1..=5"),
        };
        Ok((kind, index))
    }
}

/// Validates that `pid` is within the 13-bit MPEG-TS PID range (`0..=0x1FFF`).
pub fn validate_ts_pid(pid: i32) -> VlcResult<u16> {
    if !(0..=MAX_TS_PID).contains(&pid) {
        return Err(VlcError::InvalidArg(format!(
            "PID {pid} out of MPEG-TS range 0..={MAX_TS_PID}"
        )));
    }
    Ok(pid as u16)
}

/// Handle representing an active DVB demux PID filter (`demux_handle_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct DemuxHandle {
    /// MPEG-TS PID assigned to this filter.
    pub i_pid: i32,
    /// File descriptor / handle returned by the demux device (`-1` if closed).
    pub i_handle: i32,
    /// Demux PES filter type (`VIDEO0_TYPE`, `AUDIO0_TYPE`, ..., `OTHER_TYPE`).
    pub i_type: i32,
}

impl Default for DemuxHandle {
    fn default() -> Self {
        Self {
            i_pid: -1,
            i_handle: -1,
            i_type: 0,
        }
    }
}

impl DemuxHandle {
    /// Creates a validated `DemuxHandle`.
    pub fn new(i_pid: i32, i_handle: i32, i_type: i32) -> VlcResult<Self> {
        validate_ts_pid(i_pid)?;
        let _ = DvbPesType::from_raw(i_type)?;
        if i_handle < 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid demux handle: {i_handle}"
            )));
        }
        Ok(Self {
            i_pid,
            i_handle,
            i_type,
        })
    }

    /// Returns `true` when this handle refers to an open demux filter slot.
    pub const fn is_active(&self) -> bool {
        self.i_handle >= 0 && self.i_pid >= 0 && self.i_pid <= MAX_TS_PID
    }

    /// Decodes `self.i_type` into a typed `(DvbPesType, stream_index)` pair.
    pub fn pes_type(&self) -> VlcResult<(DvbPesType, usize)> {
        DvbPesType::from_raw(self.i_type)
    }
}

/// Fixed-capacity demux filter table bounded by `MAX_DEMUX` (`256`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct DemuxFilterTable {
    handles: Vec<DemuxHandle>,
}

impl DemuxFilterTable {
    /// Creates an empty demux filter table.
    pub fn new() -> Self {
        Self {
            handles: Vec::new(),
        }
    }

    /// Returns the number of active filters.
    pub fn len(&self) -> usize {
        self.handles.len()
    }

    /// Returns `true` if no demux filters are currently registered.
    pub fn is_empty(&self) -> bool {
        self.handles.is_empty()
    }

    /// Registers a new demux filter, enforcing `MAX_DEMUX` and uniqueness by handle.
    pub fn insert(&mut self, handle: DemuxHandle) -> VlcResult<()> {
        if !handle.is_active() {
            return Err(VlcError::InvalidArg("cannot insert inactive demux handle".into()));
        }
        if self.handles.len() >= MAX_DEMUX {
            return Err(VlcError::Generic(format!(
                "maximum number of demux filters ({MAX_DEMUX}) reached"
            )));
        }
        if self.handles.iter().any(|h| h.i_handle == handle.i_handle) {
            return Err(VlcError::InvalidArg(format!(
                "duplicate demux handle {}",
                handle.i_handle
            )));
        }
        self.handles.push(handle);
        Ok(())
    }

    /// Removes and returns the filter matching `i_handle`, if present.
    pub fn remove_by_handle(&mut self, i_handle: i32) -> Option<DemuxHandle> {
        let pos = self.handles.iter().position(|h| h.i_handle == i_handle)?;
        Some(self.handles.swap_remove(pos))
    }

    /// Finds an active filter by MPEG-TS PID.
    pub fn find_by_pid(&self, i_pid: i32) -> Option<&DemuxHandle> {
        self.handles.iter().find(|h| h.i_pid == i_pid)
    }

    /// Returns a slice of all active demux handles.
    pub fn as_slice(&self) -> &[DemuxHandle] {
        &self.handles
    }
}

/// Forward-declared opaque frontend descriptor (`frontend_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Frontend {
    /// Frontend hardware/driver name.
    pub name: String,
    /// Minimum supported tuning frequency in Hz.
    pub frequency_min_hz: u64,
    /// Maximum supported tuning frequency in Hz.
    pub frequency_max_hz: u64,
    /// Tuning step size in Hz.
    pub frequency_step_hz: u64,
    /// Additional driver capabilities and parameters.
    pub properties: HashMap<String, VlcValue>,
}

impl Frontend {
    /// Creates a named `Frontend` state descriptor.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }
}

/// Signal statistics reported by the DVB frontend (`frontend_statistic_t`).
///
/// Note: upstream `dvb.h` spells the signal strength field `i_signal_strenth`.
/// This port uses idiomatic `i_signal_strength` and provides `signal_strenth()`
/// compatibility helpers.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub struct FrontendStatistic {
    /// Signal-to-Noise Ratio (`i_snr`).
    pub i_snr: i32,
    /// Bit Error Ratio (`i_ber`).
    pub i_ber: i32,
    /// Signal strength (`i_signal_strenth` in upstream `dvb.h`).
    pub i_signal_strength: i32,
}

impl FrontendStatistic {
    /// Constructs a `FrontendStatistic` reading.
    pub const fn new(i_snr: i32, i_ber: i32, i_signal_strength: i32) -> Self {
        Self {
            i_snr,
            i_ber,
            i_signal_strength,
        }
    }

    /// Returns `i_signal_strength`, matching the upstream `i_signal_strenth` name.
    pub const fn i_signal_strenth(&self) -> i32 {
        self.i_signal_strength
    }
}

/// Tuner lock and carrier status flags (`frontend_status_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub struct FrontendStatus {
    /// Frontend detects RF signal (`b_has_signal`).
    pub b_has_signal: bool,
    /// Frontend detects carrier (`b_has_carrier`).
    pub b_has_carrier: bool,
    /// Frontend achieved demodulator lock (`b_has_lock`).
    pub b_has_lock: bool,
}

impl FrontendStatus {
    /// Returns `true` when signal, carrier, and demodulator lock are all present.
    pub const fn is_locked(&self) -> bool {
        self.b_has_signal && self.b_has_carrier && self.b_has_lock
    }

    /// Returns `true` if any frontend status flag is asserted.
    pub const fn has_any_activity(&self) -> bool {
        self.b_has_signal || self.b_has_carrier || self.b_has_lock
    }
}

/// Forward-declared DVB channel scan state (`struct scan_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scan {
    /// Scan metadata and state flags.
    pub meta: VlcMeta,
}

/// Forward-declared scan tuning parameters (`struct scan_parameter_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScanParameter {
    /// Center frequency in Hz (if populated).
    pub frequency_hz: u64,
    /// Channel bandwidth in Hz.
    pub bandwidth_hz: u32,
    /// Symbol rate in symbols/sec (for DVB-S/C).
    pub symbol_rate: u32,
    /// Extended scan attributes keyed by VLC parameter name.
    pub properties: HashMap<String, VlcValue>,
}

/// DVB access module device state (`dvb_sys_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct DvbSys {
    /// DVR / transport stream read handle (`i_handle`, `-1` when closed).
    pub i_handle: i32,
    /// Frontend device handle (`i_frontend_handle`, `-1` when closed).
    pub i_frontend_handle: i32,
    /// Optional frontend descriptor (`p_frontend`).
    pub p_frontend: Option<Frontend>,
}

impl Default for DvbSys {
    fn default() -> Self {
        Self::new()
    }
}

impl DvbSys {
    /// Creates a closed `DvbSys` handle set.
    pub const fn new() -> Self {
        Self {
            i_handle: -1,
            i_frontend_handle: -1,
            p_frontend: None,
        }
    }

    /// Returns `true` if the DVR stream handle is open.
    pub const fn is_dvr_open(&self) -> bool {
        self.i_handle >= 0
    }

    /// Returns `true` if the frontend handle is open.
    pub const fn is_frontend_open(&self) -> bool {
        self.i_frontend_handle >= 0
    }
}

/// Lightweight pure-Rust representation of `vlc_object_t` configuration variables
/// passed to the DVB module functions.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DvbObject {
    vars: HashMap<String, VlcValue>,
    pub meta: VlcMeta,
}

impl DvbObject {
    /// Creates an empty `DvbObject`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets a named variable on the object.
    pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    /// Retrieves a named variable from the object.
    pub fn get_var(&self, name: &str) -> Option<&VlcValue> {
        self.vars.get(name)
    }

    /// Reads an integer variable if present and typed as `VlcValue::Int`.
    pub fn get_integer(&self, name: &str) -> VlcResult<i64> {
        match self.vars.get(name) {
            Some(VlcValue::Int(v)) => Ok(*v),
            Some(_) => Err(VlcError::BadVar),
            None => Err(VlcError::NoVar),
        }
    }

    /// Reads a boolean variable if present and typed as `VlcValue::Bool`.
    pub fn get_bool(&self, name: &str) -> VlcResult<bool> {
        match self.vars.get(name) {
            Some(VlcValue::Bool(v)) => Ok(*v),
            Some(_) => Err(VlcError::BadVar),
            None => Err(VlcError::NoVar),
        }
    }

    /// Reads a string variable if present and typed as `VlcValue::String`.
    pub fn get_string(&self, name: &str) -> VlcResult<&str> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) => Ok(s.as_str()),
            Some(_) => Err(VlcError::BadVar),
            None => Err(VlcError::NoVar),
        }
    }
}

/// C-style compatibility type aliases matching `dvb.h`.
pub type demux_handle_t = DemuxHandle;
pub type frontend_t = Frontend;
pub type frontend_statistic_t = FrontendStatistic;
pub type frontend_status_t = FrontendStatus;
pub type dvb_sys_t = DvbSys;
pub type scan_t = Scan;
pub type scan_parameter_t = ScanParameter;

/// Backend contract mirroring all function prototypes declared in `modules/access/dvb/dvb.h`.
pub trait DvbBackend {
    /// Opens the DVB frontend device (`FrontendOpen`).
    fn frontend_open(
        &mut self,
        obj: &mut DvbObject,
        sys: &mut DvbSys,
        device: &str,
    ) -> VlcResult<()>;

    /// Polls frontend events (`FrontendPoll`).
    fn frontend_poll(&mut self, obj: &mut DvbObject, sys: &mut DvbSys);

    /// Applies tuning parameters from `obj` to the frontend (`FrontendSet`).
    fn frontend_set(&mut self, obj: &mut DvbObject, sys: &mut DvbSys) -> VlcResult<()>;

    /// Closes the DVB frontend device (`FrontendClose`).
    fn frontend_close(&mut self, obj: &mut DvbObject, sys: &mut DvbSys);

    /// Queries frontend signal statistics (`FrontendGetStatistic`).
    fn frontend_get_statistic(&mut self, sys: &DvbSys) -> VlcResult<FrontendStatistic>;

    /// Queries frontend lock/carrier/signal status (`FrontendGetStatus`).
    fn frontend_get_status(&mut self, sys: &DvbSys) -> FrontendStatus;

    /// Populates scan parameters from the active frontend (`FrontendFillScanParameter`).
    fn frontend_fill_scan_parameter(
        &mut self,
        obj: &mut DvbObject,
        sys: &DvbSys,
        param: &mut ScanParameter,
    ) -> VlcResult<()>;

    /// Configures a demux PID filter and returns its handle (`DMXSetFilter`).
    fn dmx_set_filter(
        &mut self,
        obj: &mut DvbObject,
        i_pid: i32,
        i_type: i32,
    ) -> VlcResult<i32>;

    /// Tears down a demux PID filter by handle (`DMXUnsetFilter`).
    fn dmx_unset_filter(&mut self, obj: &mut DvbObject, i_fd: i32) -> VlcResult<()>;

    /// Opens the DVR stream device (`DVROpen`).
    fn dvr_open(&mut self, obj: &mut DvbObject, sys: &mut DvbSys) -> VlcResult<()>;

    /// Closes the DVR stream device (`DVRClose`).
    fn dvr_close(&mut self, obj: &mut DvbObject, sys: &mut DvbSys);
}

/// Opens the DVB frontend after validating `device` and ensuring it is not already open.
pub fn FrontendOpen<B: DvbBackend>(
    backend: &mut B,
    obj: &mut DvbObject,
    sys: &mut DvbSys,
    device: &str,
) -> VlcResult<()> {
    if device.trim().is_empty() {
        return Err(VlcError::InvalidArg("DVB device path must not be empty".into()));
    }
    if sys.is_frontend_open() {
        return Err(VlcError::InvalidArg("DVB frontend is already open".into()));
    }
    backend.frontend_open(obj, sys, device)
}

/// Polls the DVB frontend when open.
pub fn FrontendPoll<B: DvbBackend>(backend: &mut B, obj: &mut DvbObject, sys: &mut DvbSys) {
    if sys.is_frontend_open() {
        backend.frontend_poll(obj, sys);
    }
}

/// Tunes the DVB frontend if it is open.
pub fn FrontendSet<B: DvbBackend>(
    backend: &mut B,
    obj: &mut DvbObject,
    sys: &mut DvbSys,
) -> VlcResult<()> {
    if !sys.is_frontend_open() {
        return Err(VlcError::InvalidArg("DVB frontend is not open".into()));
    }
    backend.frontend_set(obj, sys)
}

/// Closes the DVB frontend and clears its handle/descriptor.
pub fn FrontendClose<B: DvbBackend>(backend: &mut B, obj: &mut DvbObject, sys: &mut DvbSys) {
    if sys.is_frontend_open() || sys.p_frontend.is_some() {
        backend.frontend_close(obj, sys);
        sys.i_frontend_handle = -1;
        sys.p_frontend = None;
    }
}

/// Queries signal statistics from an open DVB frontend.
pub fn FrontendGetStatistic<B: DvbBackend>(
    backend: &mut B,
    sys: &DvbSys,
) -> VlcResult<FrontendStatistic> {
    if !sys.is_frontend_open() {
        return Err(VlcError::InvalidArg("DVB frontend is not open".into()));
    }
    backend.frontend_get_statistic(sys)
}

/// Queries lock/carrier/signal status from the DVB frontend.
pub fn FrontendGetStatus<B: DvbBackend>(backend: &mut B, sys: &DvbSys) -> FrontendStatus {
    if !sys.is_frontend_open() {
        return FrontendStatus::default();
    }
    backend.frontend_get_status(sys)
}

/// Fills `ScanParameter` from an open DVB frontend.
pub fn FrontendFillScanParameter<B: DvbBackend>(
    backend: &mut B,
    obj: &mut DvbObject,
    sys: &DvbSys,
    param: &mut ScanParameter,
) -> VlcResult<()> {
    if !sys.is_frontend_open() {
        return Err(VlcError::InvalidArg("DVB frontend is not open".into()));
    }
    backend.frontend_fill_scan_parameter(obj, sys, param)
}

/// Sets a demux filter after validating `i_pid` and `i_type`.
pub fn DMXSetFilter<B: DvbBackend>(
    backend: &mut B,
    obj: &mut DvbObject,
    i_pid: i32,
    i_type: i32,
) -> VlcResult<i32> {
    validate_ts_pid(i_pid)?;
    let _ = DvbPesType::from_raw(i_type)?;
    backend.dmx_set_filter(obj, i_pid, i_type)
}

/// Unsets a demux filter after validating `i_fd`.
pub fn DMXUnsetFilter<B: DvbBackend>(
    backend: &mut B,
    obj: &mut DvbObject,
    i_fd: i32,
) -> VlcResult<()> {
    if i_fd < 0 {
        return Err(VlcError::InvalidArg(format!("invalid demux fd: {i_fd}")));
    }
    backend.dmx_unset_filter(obj, i_fd)
}

/// Opens the DVR stream device when not already open.
pub fn DVROpen<B: DvbBackend>(
    backend: &mut B,
    obj: &mut DvbObject,
    sys: &mut DvbSys,
) -> VlcResult<()> {
    if sys.is_dvr_open() {
        return Err(VlcError::InvalidArg("DVB DVR device is already open".into()));
    }
    backend.dvr_open(obj, sys)
}

/// Closes the DVR stream device and resets `i_handle`.
pub fn DVRClose<B: DvbBackend>(backend: &mut B, obj: &mut DvbObject, sys: &mut DvbSys) {
    if sys.is_dvr_open() {
        backend.dvr_close(obj, sys);
        sys.i_handle = -1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockDvbBackend {
        filters: DemuxFilterTable,
        next_fd: i32,
        tuned_freq: u64,
        poll_count: usize,
    }

    impl DvbBackend for MockDvbBackend {
        fn frontend_open(
            &mut self,
            _obj: &mut DvbObject,
            sys: &mut DvbSys,
            device: &str,
        ) -> VlcResult<()> {
            sys.i_frontend_handle = 10;
            sys.p_frontend = Some(Frontend::new(device));
            Ok(())
        }

        fn frontend_poll(&mut self, _obj: &mut DvbObject, _sys: &mut DvbSys) {
            self.poll_count += 1;
        }

        fn frontend_set(&mut self, obj: &mut DvbObject, _sys: &mut DvbSys) -> VlcResult<()> {
            let freq = obj.get_integer("dvb-frequency")?;
            if freq <= 0 {
                return Err(VlcError::InvalidArg("frequency must be positive".into()));
            }
            self.tuned_freq = freq as u64;
            Ok(())
        }

        fn frontend_close(&mut self, _obj: &mut DvbObject, sys: &mut DvbSys) {
            sys.i_frontend_handle = -1;
            sys.p_frontend = None;
        }

        fn frontend_get_statistic(&mut self, _sys: &DvbSys) -> VlcResult<FrontendStatistic> {
            Ok(FrontendStatistic::new(240, 0, 512))
        }

        fn frontend_get_status(&mut self, _sys: &DvbSys) -> FrontendStatus {
            FrontendStatus {
                b_has_signal: true,
                b_has_carrier: true,
                b_has_lock: self.tuned_freq > 0,
            }
        }

        fn frontend_fill_scan_parameter(
            &mut self,
            _obj: &mut DvbObject,
            _sys: &DvbSys,
            param: &mut ScanParameter,
        ) -> VlcResult<()> {
            param.frequency_hz = self.tuned_freq;
            param.bandwidth_hz = 8_000_000;
            Ok(())
        }

        fn dmx_set_filter(
            &mut self,
            _obj: &mut DvbObject,
            i_pid: i32,
            i_type: i32,
        ) -> VlcResult<i32> {
            let fd = 100 + self.next_fd;
            self.next_fd += 1;
            let handle = DemuxHandle::new(i_pid, fd, i_type)?;
            self.filters.insert(handle)?;
            Ok(fd)
        }

        fn dmx_unset_filter(&mut self, _obj: &mut DvbObject, i_fd: i32) -> VlcResult<()> {
            self.filters
                .remove_by_handle(i_fd)
                .map(|_| ())
                .ok_or_else(|| VlcError::NotFound(format!("demux fd {i_fd}")))
        }

        fn dvr_open(&mut self, _obj: &mut DvbObject, sys: &mut DvbSys) -> VlcResult<()> {
            sys.i_handle = 20;
            Ok(())
        }

        fn dvr_close(&mut self, _obj: &mut DvbObject, sys: &mut DvbSys) {
            sys.i_handle = -1;
        }
    }

    #[test]
    fn constants_and_pes_type_mapping() {
        assert_eq!(MAX_DEMUX, 256);
        assert_eq!(TS_PACKET_SIZE, 188);
        assert_eq!(OTHER_TYPE, 21);

        assert_eq!(DvbPesType::Video.to_raw(0).unwrap(), VIDEO0_TYPE);
        assert_eq!(DvbPesType::Audio.to_raw(1).unwrap(), AUDIO0_TYPE + TYPE_INTERVAL);
        assert_eq!(DvbPesType::Pcr.to_raw(3).unwrap(), PCR0_TYPE + 3 * TYPE_INTERVAL);
        assert_eq!(DvbPesType::Other.to_raw(0).unwrap(), OTHER_TYPE);

        assert_eq!(DvbPesType::from_raw(1).unwrap(), (DvbPesType::Video, 0));
        assert_eq!(DvbPesType::from_raw(9).unwrap(), (DvbPesType::Subtitle, 1));
        assert_eq!(DvbPesType::from_raw(21).unwrap(), (DvbPesType::Other, 0));
        assert!(DvbPesType::from_raw(0).is_err());
        assert!(DvbPesType::from_raw(22).is_err());
        assert!(DvbPesType::Other.to_raw(1).is_err());
    }

    #[test]
    fn demux_handle_and_table_limits() {
        assert!(DemuxHandle::new(-1, 1, VIDEO0_TYPE).is_err());
        assert!(DemuxHandle::new(MAX_TS_PID + 1, 1, VIDEO0_TYPE).is_err());
        assert!(DemuxHandle::new(0x100, -1, VIDEO0_TYPE).is_err());

        let mut table = DemuxFilterTable::new();
        for idx in 0..MAX_DEMUX {
            let h = DemuxHandle::new(idx as i32, idx as i32, OTHER_TYPE).unwrap();
            assert!(h.is_active());
            assert_eq!(h.pes_type().unwrap(), (DvbPesType::Other, 0));
            table.insert(h).unwrap();
        }
        assert_eq!(table.len(), MAX_DEMUX);
        let overflow = DemuxHandle::new(500, 999, OTHER_TYPE).unwrap();
        assert!(table.insert(overflow).is_err());
        assert!(table.find_by_pid(42).is_some());
        assert!(table.remove_by_handle(42).is_some());
        assert_eq!(table.len(), MAX_DEMUX - 1);
    }

    #[test]
    fn frontend_and_dvr_lifecycle_contracts() {
        let mut backend = MockDvbBackend::default();
        let mut obj = DvbObject::new();
        let mut sys = DvbSys::new();

        assert!(FrontendOpen(&mut backend, &mut obj, &mut sys, " ").is_err());
        assert!(FrontendSet(&mut backend, &mut obj, &mut sys).is_err());
        assert!(!FrontendGetStatus(&mut backend, &sys).has_any_activity());

        FrontendOpen(&mut backend, &mut obj, &mut sys, "/dev/dvb/adapter0/frontend0").unwrap();
        assert!(sys.is_frontend_open());
        assert!(FrontendOpen(&mut backend, &mut obj, &mut sys, "/dev/dvb/adapter0/frontend0").is_err());

        obj.set_var("dvb-frequency", VlcValue::Int(666_000_000));
        FrontendSet(&mut backend, &mut obj, &mut sys).unwrap();
        FrontendPoll(&mut backend, &mut obj, &mut sys);
        assert_eq!(backend.poll_count, 1);

        let status = FrontendGetStatus(&mut backend, &sys);
        assert!(status.is_locked());
        let stat = FrontendGetStatistic(&mut backend, &sys).unwrap();
        assert_eq!(stat.i_signal_strenth(), 512);

        let mut scan_param = ScanParameter::default();
        FrontendFillScanParameter(&mut backend, &mut obj, &mut sys, &mut scan_param).unwrap();
        assert_eq!(scan_param.frequency_hz, 666_000_000);

        let fd = DMXSetFilter(&mut backend, &mut obj, 0x0100, VIDEO0_TYPE).unwrap();
        DMXUnsetFilter(&mut backend, &mut obj, fd).unwrap();
        assert!(DMXUnsetFilter(&mut backend, &mut obj, -1).is_err());

        DVROpen(&mut backend, &mut obj, &mut sys).unwrap();
        assert!(sys.is_dvr_open());
        DVRClose(&mut backend, &mut obj, &mut sys);
        assert!(!sys.is_dvr_open());

        FrontendClose(&mut backend, &mut obj, &mut sys);
        assert!(!sys.is_frontend_open());
        assert!(sys.p_frontend.is_none());
    }
}
